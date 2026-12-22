//! The viewer's own `sync` and `annotationNamePrefix`, from
//! `packages/core/main/test/viewer-sync-settings.test.ts`: what every
//! document opens with unless it says otherwise, as `identity` and `scope`
//! are. A change reaches the documents opened after it.
//!
//! The cases here use orders and prefixes only. The connection cases
//! (`clientSync`, `serverSync`, the follower) come with the sync connection.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use epdf_kernel::{
    Error, Kernel, KernelOptions, OpenOptions, OpenSource, Promise, ViewerSync,
    engine::{DocumentHandle, DocumentSecurity, Engine, EngineCall},
    event_hook::EventHookSource,
    rt,
    store::Unsubscribe,
};
use serde_json::{Value, json};

struct Security;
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
        json!({ "state": "none" })
    }
    fn unlock(&self, _: Value) -> EngineCall<Value> {
        Promise::resolved(Value::Null)
    }
}

/// `makeHandle(id)`: a document with no pages that answers at once.
struct Doc(String, EventHookSource<Value>);
impl DocumentHandle for Doc {
    fn id(&self) -> String {
        self.0.clone()
    }
    fn capabilities(&self) -> Value {
        json!({})
    }
    fn security(&self) -> Rc<dyn DocumentSecurity> {
        Rc::new(Security)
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
        self.1.on(move |event| {
            listener(event);
            Ok(())
        })
    }
}

/// The engine of `boot()`: opens each input by its id, and records what
/// each open was given (`open.mock.calls`). `fail_next` is
/// `open.mockRejectedValueOnce(..)`.
#[derive(Default)]
struct RecordingEngine {
    options: RefCell<Vec<Value>>,
    fail_next: Cell<bool>,
}
impl Engine for RecordingEngine {
    fn open(&self, input: Value, options: Option<Value>) -> EngineCall<Rc<dyn DocumentHandle>> {
        self.options.borrow_mut().push(options.unwrap_or(Value::Null));
        if self.fail_next.replace(false) {
            return Promise::rejected(Error::new("the download failed"));
        }
        let id = input["id"].as_str().unwrap_or_default().to_owned();
        Promise::resolved(Rc::new(Doc(id, EventHookSource::new(None))) as Rc<dyn DocumentHandle>)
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
