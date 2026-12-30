//! The viewer's own `sync` and `annotationNamePrefix`, from
//! `packages/core/main/test/viewer-sync-settings.test.ts`: what every
//! document opens with unless it says otherwise, as `identity` and `scope`
//! are. A change reaches the documents opened after it.
//!
//! Not here, and why: describe `a connection` (`:209`) checks at compile
//! time what the `SyncDocument<ClientSyncView>` and
//! `SyncDocument<ServerSyncView>` types already split; of describe `a sync
//! that follows a prop`, `:226`, `:239` and `:349` test `createSyncFollower`
//! itself, which stays TypeScript, and `:313` is the browser bridge's. The
//! follower cases kept here model it with [`SyncConnection::following`].

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use epdf_kernel::{
    ClientSyncView, Connected, Error, Kernel, KernelOptions, OpenOptions, OpenSource, Promise,
    SyncConnect, SyncConnection, SyncDocument, ViewerSync, client_sync,
    clock::TimerClock,
    engine::{DocumentHandle, DocumentSecurity, Engine, EngineCall, SyncOrder},
    event_hook::EventHookSource,
    rt, server_sync,
    store::Unsubscribe,
};
use serde_json::{Value, json};

struct Security(Cell<bool>);
impl DocumentSecurity for Security {
    fn allows(&self, _: &str) -> bool {
        true
    }
    fn allows_field(&self, _: &str, _: &Value) -> bool {
        true
    }
    fn allows_annotation_create(&self) -> bool {
        true
    }
    fn allows_annotation_mutation(&self, _: &str, _: &Value) -> bool {
        true
    }
    fn allows_annotation_group_assignment(&self, _: &str) -> bool {
        true
    }
    fn effective_scope(&self) -> Vec<String> {
        vec![]
    }
    fn identity(&self) -> Value {
        Value::Null
    }
    fn current(&self) -> Value {
        Value::Null
    }
    fn password_prompt(&self) -> Value {
        if self.0.get() {
            json!({ "state": "required", "hint": null, "incorrect": false })
        } else {
            json!({ "state": "none" })
        }
    }
    fn unlock(&self, _: Value) -> EngineCall<Value> {
        self.0.set(false);
        Promise::resolved(json!({}))
    }
}

/// `makeHandle(id)`: a document with no pages that answers at once. With
/// `synced`, `syncedDocument(id)`: a local engine's document that tracks
/// records in client order.
type Handlers = Rc<RefCell<Vec<Rc<dyn Fn(&Value)>>>>;

struct Doc {
    id: String,
    events: EventHookSource<Value>,
    synced: bool,
    security: Rc<Security>,
    handlers: Handlers,
}
impl Doc {
    fn new(id: &str, synced: bool) -> Rc<Doc> {
        Rc::new(Doc {
            id: id.into(),
            events: EventHookSource::new(None),
            synced,
            security: Rc::new(Security(Cell::new(false))),
            handlers: Rc::default(),
        })
    }
    fn listening(&self) -> usize {
        self.handlers.borrow().len()
    }
}
fn synced(id: &str) -> Rc<Doc> {
    Doc::new(id, true)
}
impl DocumentHandle for Doc {
    fn id(&self) -> String {
        self.id.clone()
    }
    fn is_local(&self) -> bool {
        self.synced
    }
    fn sync_order(&self) -> Option<SyncOrder> {
        self.synced.then_some(SyncOrder::Client)
    }
    fn on_sync_change(&self, listener: Rc<dyn Fn(&Value)>) -> Result<Unsubscribe, Error> {
        if !self.handlers.borrow().iter().any(|held| Rc::ptr_eq(held, &listener)) {
            self.handlers.borrow_mut().push(listener.clone());
        }
        let handlers = Rc::downgrade(&self.handlers);
        Ok(Unsubscribe::new(move || {
            if let Some(handlers) = handlers.upgrade() {
                handlers.borrow_mut().retain(|held| !Rc::ptr_eq(held, &listener));
            }
        }))
    }
    fn capabilities(&self) -> Value {
        json!({})
    }
    fn security(&self) -> Rc<dyn DocumentSecurity> {
        self.security.clone()
    }
    fn has(&self, _: &str) -> bool {
        false
    }
    fn call(&self, path: &str, _: Option<u32>, _: Vec<Value>) -> EngineCall<Value> {
        match path {
            "pages.list" => Promise::resolved(json!({ "pageCount": 0, "pages": [], "labels": [] })),
            "close" => Promise::resolved(Value::Null),
            _ => Promise::rejected(Error::engine("NotImplemented", path)),
        }
    }
    fn page_index(&self, _: u32) -> Result<u32, Error> {
        Err(Error::engine("NotFound", "page"))
    }
    fn subscribe(&self, listener: Rc<dyn Fn(&Value)>) -> Unsubscribe {
        self.events.on(move |event| {
            listener(event);
            Ok(())
        })
    }
}

/// The engine of `boot()`: opens each input by its id, and records what
/// each open was given (`open.mock.calls`). `fail_next` is
/// `open.mockRejectedValueOnce(..)`; an open waits for `gate` when one is
/// set. `documents` are the `handles` it opens by id.
#[derive(Default)]
struct RecordingEngine {
    options: RefCell<Vec<Value>>,
    fail_next: Cell<bool>,
    documents: RefCell<Vec<Rc<Doc>>>,
    gate: RefCell<Option<Promise<()>>>,
}
impl Engine for RecordingEngine {
    fn open(&self, input: Value, options: Option<Value>) -> EngineCall<Rc<dyn DocumentHandle>> {
        self.options.borrow_mut().push(options.unwrap_or(Value::Null));
        if self.fail_next.replace(false) {
            return Promise::rejected(Error::new("the download failed"));
        }
        let id = input["id"].as_str().unwrap_or_default().to_owned();
        let known = self.documents.borrow().iter().find(|d| d.id == id).cloned();
        let document = known.unwrap_or_else(|| Doc::new(&id, false)) as Rc<dyn DocumentHandle>;
        match self.gate.borrow().clone() {
            None => Promise::resolved(document),
            Some(gate) => Promise::spawn(async move {
                gate.await?;
                Ok(document)
            }),
        }
    }
    fn destroy(&self) -> EngineCall<()> {
        Promise::resolved(())
    }
}

/// `boot(settings)`: a started kernel with the viewer's settings, and its
/// engine to read the open options from (`optionsOf()`).
fn boot(settings: Option<Value>) -> (Kernel, Rc<RecordingEngine>) {
    rt::reset();
    let engine = Rc::new(RecordingEngine::default());
    let kernel = Kernel::new_with_viewer_settings(
        engine.clone(),
        vec![],
        KernelOptions::default(),
        settings,
    )
    .unwrap();
    run(&kernel.start()).unwrap();
    (kernel, engine)
}

/// `boot(settings, handles)` for a viewer whose `sync` is a connection
/// (`createKernel({ settings: { sync } })`).
fn boot_with_sync(
    settings: Option<Value>,
    sync: ViewerSync,
    documents: &[&Rc<Doc>],
) -> (Kernel, Rc<RecordingEngine>) {
    rt::reset();
    let engine = Rc::new(RecordingEngine::default());
    engine.documents.borrow_mut().extend(documents.iter().map(|d| Rc::clone(d)));
    let kernel = Kernel::new_with_viewer_sync(
        engine.clone(),
        vec![],
        KernelOptions::default(),
        Rc::new(TimerClock),
        settings,
        Some(sync),
    )
    .unwrap();
    run(&kernel.start()).unwrap();
    (kernel, engine)
}

/// `clientSync(connect)`, for a connect that returns nothing.
fn client(connect: impl Fn(SyncDocument<ClientSyncView>) + 'static) -> ViewerSync {
    ViewerSync::ClientConnection(client_sync(move |document| {
        connect(document);
        Ok(Connected::Now(None))
    }))
}

fn counter() -> (Rc<Cell<u32>>, Rc<dyn Fn()>) {
    let count = Rc::new(Cell::new(0));
    let bump = count.clone();
    (count, Rc::new(move || bump.set(bump.get() + 1)))
}

/// What each `onSettingsChanged` event named as changed.
fn changed_keys(kernel: &Kernel) -> (Rc<RefCell<Vec<Vec<String>>>>, Unsubscribe) {
    let changes: Rc<RefCell<Vec<Vec<String>>>> = Rc::default();
    let keep = changes.clone();
    let off = kernel.on_settings_changed().on(move |event| {
        keep.borrow_mut().push(event.changed.clone());
        Ok(())
    });
    (changes, off)
}

/// `bytesInput(id)`.
fn bytes_input(id: &str) -> OpenSource {
    OpenSource::Input(json!({ "id": id }))
}

fn run<T: Clone + 'static>(promise: &Promise<T>) -> Result<T, Error> {
    rt::run_until_stalled();
    promise.peek().expect("settled")
}

/// `optionsOf()`, compared with key order.
fn options_of(engine: &RecordingEngine) -> String {
    Value::Array(engine.options.borrow().clone()).to_string()
}

mod the_viewers_sync {
    use super::*;

    // ts: packages/core/main/test/viewer-sync-settings.test.ts:47
    #[test]
    fn is_none_when_the_app_gives_none_and_the_engine_is_told_nothing() {
        let (kernel, engine) = boot(None);

        run(&kernel.documents().open(bytes_input("a"), OpenOptions::default())).unwrap();

        assert_eq!(kernel.get_settings()["sync"], Value::Null);
        assert_eq!(options_of(&engine), "[{}]");
        assert!(engine.options.borrow()[0].get("sync").is_none());
    }

    // ts: packages/core/main/test/viewer-sync-settings.test.ts:57
    #[test]
    fn opens_every_document_that_names_no_sync_of_its_own() {
        let (kernel, engine) = boot(Some(json!({ "sync": "client" })));

        run(&kernel.documents().open(bytes_input("a"), OpenOptions::default())).unwrap();
        let left_out = OpenOptions::from_json(&json!({ "sync": epdf_kernel::undefined() }));
        run(&kernel.documents().open(bytes_input("b"), left_out)).unwrap();

        assert_eq!(options_of(&engine), r#"[{"sync":"client"},{"sync":"client"}]"#);
    }

    // ts: packages/core/main/test/viewer-sync-settings.test.ts:66
    #[test]
    fn is_replaced_by_a_documents_own_and_turned_off_by_a_documents_null() {
        let (kernel, engine) = boot(Some(json!({ "sync": "client" })));

        let server = OpenOptions { sync: Some(ViewerSync::Server), ..OpenOptions::default() };
        run(&kernel.documents().open(bytes_input("a"), server)).unwrap();
        // The TypeScript object `{ sync: null }`, as a host's JSON gives it.
        let off = OpenOptions::from_json(&json!({ "sync": null }));
        assert_eq!(off.sync, Some(ViewerSync::None));
        run(&kernel.documents().open(bytes_input("b"), off)).unwrap();

        assert_eq!(options_of(&engine), r#"[{"sync":"server"},{"sync":null}]"#);
    }

    // ts: packages/core/main/test/viewer-sync-settings.test.ts:75
    #[test]
    fn connects_every_document_it_opens_each_with_its_own_id() {
        let (first, second) = (synced("a"), synced("b"));
        let connected: Rc<RefCell<Vec<String>>> = Rc::default();
        let connecting = connected.clone();
        let (kernel, engine) = boot_with_sync(
            None,
            client(move |document| connecting.borrow_mut().push(document.id)),
            &[&first, &second],
        );

        run(&kernel.documents().open(bytes_input("a"), OpenOptions::default())).unwrap();
        run(&kernel.documents().open(bytes_input("b"), OpenOptions::default())).unwrap();

        assert_eq!(*connected.borrow(), ["a", "b"]);
        // The engine takes the order alone.
        assert_eq!(options_of(&engine), r#"[{"sync":"client"},{"sync":"client"}]"#);
    }

    // ts: packages/core/main/test/viewer-sync-settings.test.ts:92
    #[test]
    fn leaves_a_document_with_a_connection_of_its_own_or_with_null_to_that_documents_choice() {
        let first = synced("a");
        let (viewer_connects, viewer_connect) = counter();
        let (own_connects, own_connect) = counter();
        let (kernel, _) = boot_with_sync(None, client(move |_| viewer_connect()), &[&first]);

        let own =
            OpenOptions { sync: Some(client(move |_| own_connect())), ..OpenOptions::default() };
        run(&kernel.documents().open(bytes_input("a"), own)).unwrap();
        let off = OpenOptions { sync: Some(ViewerSync::None), ..OpenOptions::default() };
        run(&kernel.documents().open(bytes_input("b"), off)).unwrap();

        assert_eq!(own_connects.get(), 1);
        assert_eq!(viewer_connects.get(), 0);
    }

    // ts: packages/core/main/test/viewer-sync-settings.test.ts:105
    #[test]
    fn reaches_the_documents_opened_after_a_change_open_ones_keep_their_connection() {
        let (first, second, third) = (synced("a"), synced("b"), synced("c"));
        let before: Rc<RefCell<Vec<String>>> = Rc::default();
        let after: Rc<RefCell<Vec<String>>> = Rc::default();
        let (cleaned_up, clean_up) = counter();
        let connecting = before.clone();
        let viewer = ViewerSync::ClientConnection(client_sync(move |document| {
            connecting.borrow_mut().push(document.id.clone());
            document.sync.on_change(Rc::new(|_| Ok(None)))?;
            let clean_up = clean_up.clone();
            Ok(Connected::Now(Some(Rc::new(move || {
                clean_up();
                Ok(None)
            }))))
        }));
        let (kernel, engine) = boot_with_sync(None, viewer, &[&first, &second, &third]);

        run(&kernel.documents().open(bytes_input("a"), OpenOptions::default())).unwrap();
        let connecting = after.clone();
        kernel.set_viewer_sync(&client(move |document| connecting.borrow_mut().push(document.id)));

        // The open document is not connected again, and its handler still listens.
        assert_eq!(*before.borrow(), ["a"]);
        assert!(after.borrow().is_empty());
        assert_eq!(cleaned_up.get(), 0);
        assert_eq!(first.listening(), 1);

        run(&kernel.documents().open(bytes_input("b"), OpenOptions::default())).unwrap();
        assert_eq!(*after.borrow(), ["b"]);

        kernel.update_settings(&json!({ "sync": null }));
        run(&kernel.documents().open(bytes_input("c"), OpenOptions::default())).unwrap();
        assert_eq!(*after.borrow(), ["b"]);
        assert_eq!(options_of(&engine), r#"[{"sync":"client"},{"sync":"client"},{}]"#);
        assert_eq!(first.listening(), 1);
    }

    // ts: packages/core/main/test/viewer-sync-settings.test.ts:142
    #[test]
    fn is_replaced_whole_a_connection_an_order_or_none_never_a_mix_of_two() {
        let (kernel, _) = boot_with_sync(None, client(|_| {}), &[]);
        let server = ViewerSync::ServerConnection(server_sync(|_| Ok(Connected::Now(None))));

        kernel.update_settings(&json!({ "sync": "server" }));
        assert_eq!(kernel.get_settings()["sync"], "server");
        assert_eq!(kernel.viewer_sync(), Some(ViewerSync::Server));
        kernel.set_viewer_sync(&server);
        assert_eq!(kernel.viewer_sync(), Some(server));
        kernel.update_settings(&json!({ "sync": null }));
        assert_eq!(kernel.get_settings()["sync"], Value::Null);
        assert_eq!(kernel.viewer_sync(), Some(ViewerSync::None));
    }

    // ts: packages/core/main/test/viewer-sync-settings.test.ts:154
    #[test]
    fn changes_when_the_connection_is_another_one_and_not_when_it_is_the_same_one() {
        let connection = client(|_| {});
        let (kernel, _) = boot_with_sync(None, connection.clone(), &[]);
        let (changes, _off) = changed_keys(&kernel);

        kernel.set_viewer_sync(&connection);
        assert!(changes.borrow().is_empty());

        kernel.set_viewer_sync(&client(|_| {}));
        assert_eq!(*changes.borrow(), [["sync"]]);
    }

    /// The table holds a connection only while the settings name it, as the
    /// TypeScript store holds the object only while a value does. Rust-only:
    /// the table is the port's.
    // ts: packages/core/main/test/viewer-sync-settings.test.ts:154
    #[test]
    fn lets_go_of_a_connection_the_settings_no_longer_name() {
        let held = Rc::new(());
        let watched = Rc::downgrade(&held);
        let (kernel, _) = boot_with_sync(None, client(|_| {}), &[]);

        kernel.set_viewer_sync(&client(move |_| {
            let _ = &held;
        }));
        assert!(watched.upgrade().is_some());
        kernel.set_viewer_sync(&ViewerSync::Client);
        assert!(watched.upgrade().is_none(), "the replaced connection was dropped");
        // The registered one stays for `reset_settings`.
        kernel.reset_settings();
        assert!(matches!(kernel.viewer_sync(), Some(ViewerSync::ClientConnection(_))));
    }

    // ts: packages/core/main/test/viewer-sync-settings.test.ts:168
    #[test]
    fn connects_a_locked_document_with_the_sync_it_was_opened_with_whatever_the_viewer_has_by_then()
    {
        let document = synced("d");
        document.security.0.set(true);
        let (opened, open) = counter();
        let (later, late) = counter();
        let (kernel, _) = boot_with_sync(None, client(move |_| open()), &[&document]);

        run(&kernel.documents().open(bytes_input("d"), OpenOptions::default())).unwrap();
        kernel.set_viewer_sync(&client(move |_| late()));
        run(&kernel.documents().unlock("d", "secret")).unwrap();

        assert_eq!(opened.get(), 1);
        assert_eq!(later.get(), 0);
    }

    // ts: packages/core/main/test/viewer-sync-settings.test.ts:197
    #[test]
    fn opens_a_failed_document_again_with_the_sync_the_viewer_has_then() {
        let (kernel, engine) = boot(Some(json!({ "sync": "client" })));
        engine.fail_next.set(true);

        let _ = run(&kernel.documents().open(bytes_input("a"), OpenOptions::default()));
        kernel.update_settings(&json!({ "sync": "server" }));
        run(&kernel.documents().retry("a")).unwrap();

        assert_eq!(options_of(&engine), r#"[{"sync":"client"},{"sync":"server"}]"#);
    }
}

/// `createSyncFollower()`, as far as the kernel sees it: one connection for
/// as long as the viewer lives, whose `connect` is the latest one given.
struct Follower {
    connection: ViewerSync,
    latest: Rc<RefCell<SyncConnect<ClientSyncView>>>,
}
impl Follower {
    fn new(connect: impl Fn() + 'static) -> Follower {
        let latest: Rc<RefCell<SyncConnect<ClientSyncView>>> =
            Rc::new(RefCell::new(Self::connect_of(connect)));
        let reads = latest.clone();
        let connection =
            ViewerSync::ClientConnection(SyncConnection::following(move || reads.borrow().clone()));
        Follower { connection, latest }
    }
    fn connect_of(connect: impl Fn() + 'static) -> SyncConnect<ClientSyncView> {
        Rc::new(move |_| {
            connect();
            Ok(Connected::Now(None))
        })
    }
    /// `follow(clientSync(connect))`: the same connection, with `connect`.
    fn follow(&self, connect: impl Fn() + 'static) -> ViewerSync {
        *self.latest.borrow_mut() = Self::connect_of(connect);
        self.connection.clone()
    }
}

mod a_sync_that_follows_a_prop {
    use super::*;

    // ts: packages/core/main/test/viewer-sync-settings.test.ts:248
    #[test]
    fn connects_a_document_with_the_connect_given_as_it_started_to_open_whatever_came_while_it_opened()
     {
        let document = synced("a");
        let (opened, finish_open) = Promise::<()>::pending();
        let (started, start) = counter();
        let (later, late) = counter();
        let follow = Follower::new(move || start());
        let (kernel, engine) = boot_with_sync(
            Some(json!({ "identity": { "userId": "alice" } })),
            follow.connection.clone(),
            &[&document],
        );
        *engine.gate.borrow_mut() = Some(opened);

        let opening = kernel.documents().open(bytes_input("a"), OpenOptions::default());
        let sync = kernel.sync_setting(&follow.follow(move || late()));
        kernel.update_settings(&json!({ "identity": { "userId": "bob" }, "sync": sync }));
        finish_open.resolve(());
        run(&opening).unwrap();

        // Who the document acts for and how it is connected are of one moment.
        assert_eq!(options_of(&engine), r#"[{"sync":"client","identity":{"userId":"alice"}}]"#);
        assert_eq!(started.get(), 1);
        assert_eq!(later.get(), 0);
    }

    // ts: packages/core/main/test/viewer-sync-settings.test.ts:283
    #[test]
    fn connects_a_locked_document_with_the_connect_given_as_it_started_to_open() {
        let document = synced("d");
        document.security.0.set(true);
        let (started, start) = counter();
        let (later, late) = counter();
        let follow = Follower::new(move || start());
        let (kernel, _) = boot_with_sync(None, follow.connection.clone(), &[&document]);

        run(&kernel.documents().open(bytes_input("d"), OpenOptions::default())).unwrap();
        kernel.set_viewer_sync(&follow.follow(move || late()));
        run(&kernel.documents().unlock("d", "secret")).unwrap();

        assert_eq!(started.get(), 1);
        assert_eq!(later.get(), 0);
    }

    /// The kernel half: each change of order, or to an order or none, is a
    /// change of the setting.
    // ts: packages/core/main/test/viewer-sync-settings.test.ts:336
    #[test]
    fn changes_the_setting_when_the_order_changes_or_the_prop_becomes_an_order_or_none() {
        let client = Follower::new(|| {});
        let server = ViewerSync::ServerConnection(SyncConnection::following(|| {
            Rc::new(|_| Ok(Connected::Now(None)))
        }));
        let (kernel, _) = boot_with_sync(None, client.connection.clone(), &[]);
        let (changes, _off) = changed_keys(&kernel);

        kernel.set_viewer_sync(&server);
        kernel.set_viewer_sync(&ViewerSync::Server);
        kernel.set_viewer_sync(&ViewerSync::None);

        assert_eq!(changes.borrow().len(), 3);
    }
}

mod the_viewers_annotation_name_prefix {
    use super::*;

    // ts: packages/core/main/test/viewer-sync-settings.test.ts:368
    #[test]
    fn is_none_when_the_app_gives_none_and_the_engine_is_told_nothing() {
        let (kernel, engine) = boot(None);

        run(&kernel.documents().open(bytes_input("a"), OpenOptions::default())).unwrap();

        assert_eq!(kernel.get_settings()["annotationNamePrefix"], Value::Null);
        assert_eq!(options_of(&engine), "[{}]");
    }

    // ts: packages/core/main/test/viewer-sync-settings.test.ts:377
    #[test]
    fn opens_every_document_unless_it_has_its_own_which_replaces_the_viewers() {
        let (kernel, engine) = boot(Some(json!({ "annotationNamePrefix": "dana:" })));

        run(&kernel.documents().open(bytes_input("a"), OpenOptions::default())).unwrap();
        let own = OpenOptions::from_json(&json!({ "annotationNamePrefix": "sam:" }));
        run(&kernel.documents().open(bytes_input("b"), own)).unwrap();

        assert_eq!(
            options_of(&engine),
            r#"[{"annotationNamePrefix":"dana:"},{"annotationNamePrefix":"sam:"}]"#
        );
    }

    // ts: packages/core/main/test/viewer-sync-settings.test.ts:389
    #[test]
    fn reaches_the_documents_opened_after_a_change() {
        let (kernel, engine) = boot(Some(json!({ "annotationNamePrefix": "dana:" })));

        kernel.update_settings(&json!({ "annotationNamePrefix": "sam:" }));
        run(&kernel.documents().open(bytes_input("a"), OpenOptions::default())).unwrap();
        kernel.update_settings(&json!({ "annotationNamePrefix": null }));
        run(&kernel.documents().open(bytes_input("b"), OpenOptions::default())).unwrap();

        assert_eq!(options_of(&engine), r#"[{"annotationNamePrefix":"sam:"},{}]"#);
    }
}

/// `viewerSettingsOf({})` is `VIEWER_DEFAULTS`: the Rust counterpart is the
/// kernel's default settings, in `VIEWER_DEFAULTS`' key order, which the
/// vectors print.
// ts: packages/core/main/test/viewer-sync-settings.test.ts:402
#[test]
fn takes_sync_and_the_name_prefix_as_given_and_none_when_they_are_left_out() {
    let (kernel, _) = boot(None);

    assert_eq!(
        kernel.get_settings().to_string(),
        json!({
            "identity": null,
            "scope": null,
            "sync": null,
            "annotationNamePrefix": null,
            "openUri": null,
            "saveFile": null,
            "pickFile": null,
            "alert": null,
            "printer": null,
            "fetch": null,
            "accent": "#3858e9",
            "page": { "background": "#ffffff", "shadow": "0 6px 18px rgb(0 0 0 / 0.18)" },
        })
        .to_string()
    );

    let (kernel, _) = boot(Some(json!({ "sync": "client", "annotationNamePrefix": "dana:" })));
    assert_eq!(kernel.get_settings()["sync"], "client");
    assert_eq!(kernel.get_settings()["annotationNamePrefix"], "dana:");
}

/// A document's own options keep their order, and the viewer's come after
/// them as `engineOptionsOf`'s spread puts them: `sync`, then
/// `annotationNamePrefix`, `scope` and `identity`. A member the document
/// gives as null takes the viewer's in its place. Rust-only: the TypeScript
/// compares with `toEqual`, which ignores order; the vectors don't.
// ts: packages/core/main/src/kernel.ts:1607
#[test]
fn the_engine_options_put_the_viewers_after_the_documents_own() {
    let (kernel, engine) = boot(Some(json!({
        "identity": { "userId": "dana" },
        "scope": ["*"],
        "sync": "client",
        "annotationNamePrefix": "dana:",
    })));

    let own = OpenOptions::from_json(&json!({
        "name": "A",
        "password": "secret",
        "scope": null,
        "activate": false,
        "sync": "server",
    }));
    run(&kernel.documents().open(bytes_input("a"), own)).unwrap();

    assert_eq!(
        options_of(&engine),
        r#"[{"password":"secret","scope":["*"],"sync":"server","annotationNamePrefix":"dana:","identity":{"userId":"dana"}}]"#
    );
}
