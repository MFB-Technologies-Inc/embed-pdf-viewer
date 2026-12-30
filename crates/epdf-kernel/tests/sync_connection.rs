//! A document opened with a sync connection, from
//! `packages/core/main/test/sync-connection.test.ts`: the kernel calls
//! `connect` once with the engine's `doc.sync`, and before the document
//! closes it finishes the edits already made and waits for what the app's
//! handlers returned.
//!
//! `rejects an invalid JavaScript callback result during open` (`:208`) is
//! not here: a typed `SyncCleanup` cannot be anything but a function. It
//! belongs to the browser bridge, where the connect is JavaScript.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

use epdf_kernel::{
    ClientSyncView, Connected, Error, Kernel, KernelOptions, KernelStatus, OpenOptions, OpenSource,
    Promise, ServerSyncView, SyncCleanup, SyncDocument, ViewerSync,
    action::CoreAction,
    changes::{ChangeQueue, StagedChange},
    client_sync, define,
    engine::{DocumentHandle, DocumentSecurity, Engine, EngineCall, SyncOrder},
    event_hook::EventHookSource,
    plugin::{AnyPlugin, ControllerContext},
    rt, server_sync,
    signal::AbortSignal,
    store::Unsubscribe,
    token::Token,
    types::DocStatus,
};
use serde_json::{Value, json};

/// `CHANGE` and `SNAPSHOT`.
fn records() -> Value {
    json!({ "records": [] })
}

struct Security {
    locked: Cell<bool>,
}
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
        if self.locked.get() {
            json!({ "state": "required", "hint": null, "incorrect": false })
        } else {
            json!({ "state": "none" })
        }
    }
    fn unlock(&self, _: Value) -> EngineCall<Value> {
        self.locked.set(false);
        Promise::resolved(json!({}))
    }
}

type Handlers<T> = Rc<RefCell<Vec<Rc<T>>>>;

/// What a stubbed engine call answers with, when a test gives one.
type Answer = Rc<dyn Fn() -> Promise<Value>>;

/// `syncedDocument(id, order)`, or `makeHandle(id)` with no order: a local
/// engine's document that tracks records, and the writes a test makes in it.
struct Document {
    id: String,
    local: bool,
    order: Option<SyncOrder>,
    security: Rc<Security>,
    events: EventHookSource<Value>,
    change_handlers: Handlers<dyn Fn(&Value)>,
    pending_handlers: Handlers<dyn Fn()>,
    /// `close`: how many times, and what it answers (`mockImplementation`).
    closes: Cell<u32>,
    on_close: RefCell<Option<Answer>>,
    /// The change queue's `apply`.
    on_apply: RefCell<Option<Answer>>,
    applies: Cell<u32>,
    /// The engine refuses a subscription to the sync stream.
    refuses: Cell<bool>,
}

impl Document {
    fn new(id: &str, local: bool, order: Option<SyncOrder>) -> Rc<Document> {
        Rc::new(Document {
            id: id.into(),
            local,
            order,
            security: Rc::new(Security { locked: Cell::new(false) }),
            events: EventHookSource::new(None),
            change_handlers: Rc::default(),
            pending_handlers: Rc::default(),
            closes: Cell::new(0),
            on_close: RefCell::default(),
            on_apply: RefCell::default(),
            applies: Cell::new(0),
            refuses: Cell::new(false),
        })
    }
    /// The engine hands a local write's records to the handlers listening.
    fn write(&self) {
        let handlers = self.change_handlers.borrow().clone();
        for handler in handlers {
            handler(&records());
        }
    }
    /// The engine says a submission is pending.
    fn hint(&self) {
        let handlers = self.pending_handlers.borrow().clone();
        for handler in handlers {
            handler();
        }
    }
    fn listening(&self) -> usize {
        self.change_handlers.borrow().len() + self.pending_handlers.borrow().len()
    }
    /// `emit(event)` on the document's event stream.
    fn emit(&self, event: Value) {
        self.events.emit(&event);
    }
}

fn synced(id: &str, order: SyncOrder) -> Rc<Document> {
    Document::new(id, true, Some(order))
}

/// `makeHandle(id)`: a document of an engine without `doc.sync`.
fn plain(id: &str) -> Rc<Document> {
    Document::new(id, false, None)
}

/// A `Set` of handlers: the same function added twice is one, and the stop
/// ends it.
fn add<T: ?Sized + 'static>(handlers: &Handlers<T>, handler: Rc<T>) -> Unsubscribe {
    if !handlers.borrow().iter().any(|held| Rc::ptr_eq(held, &handler)) {
        handlers.borrow_mut().push(handler.clone());
    }
    let handlers = Rc::downgrade(handlers);
    Unsubscribe::new(move || {
        if let Some(handlers) = handlers.upgrade() {
            handlers.borrow_mut().retain(|held| !Rc::ptr_eq(held, &handler));
        }
    })
}

impl DocumentHandle for Document {
    fn id(&self) -> String {
        self.id.clone()
    }
    fn is_local(&self) -> bool {
        self.local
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
            "close" => {
                self.closes.set(self.closes.get() + 1);
                let answer = self.on_close.borrow().clone();
                answer.map_or_else(|| Promise::resolved(Value::Null), |answer| answer())
            }
            "apply" => {
                self.applies.set(self.applies.get() + 1);
                let answer = self.on_apply.borrow().clone();
                answer.map_or_else(|| Promise::resolved(json!({})), |answer| answer())
            }
            "sync.snapshot" => Promise::resolved(records()),
            "sync.keyOf" | "sync.refOf" => Promise::resolved(Value::Null),
            "sync.apply" => Promise::rejected(Error::new("the engine refused the records")),
            "sync.pending" => Promise::resolved(json!([])),
            "sync.answer" => Promise::resolved(json!("settled")),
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
    fn sync_order(&self) -> Option<SyncOrder> {
        self.order
    }
    fn on_sync_change(&self, listener: Rc<dyn Fn(&Value)>) -> Result<Unsubscribe, Error> {
        if self.refuses.get() {
            return Err(Error::new("the engine refused the subscription"));
        }
        Ok(add(&self.change_handlers, listener))
    }
    fn on_sync_pending(&self, listener: Rc<dyn Fn()>) -> Result<Unsubscribe, Error> {
        if self.refuses.get() {
            return Err(Error::new("the engine refused the subscription"));
        }
        Ok(add(&self.pending_handlers, listener))
    }
    fn sync_recovery(&self) -> Value {
        Value::Null
    }
}

/// `immediateEngine(handles)` with `open` spied on: opens each input by its
/// id, a document it doesn't know as `makeHandle(id)`.
#[derive(Default)]
struct ImmediateEngine {
    documents: RefCell<Vec<Rc<Document>>>,
    options: RefCell<Vec<Value>>,
}
impl Engine for ImmediateEngine {
    fn open(&self, input: Value, options: Option<Value>) -> EngineCall<Rc<dyn DocumentHandle>> {
        self.options.borrow_mut().push(options.unwrap_or(Value::Null));
        let id = input["id"].as_str().unwrap_or("doc").to_owned();
        let known = self.documents.borrow().iter().find(|d| d.id == id).cloned();
        let document = known.unwrap_or_else(|| plain(&id));
        Promise::resolved(document as Rc<dyn DocumentHandle>)
    }
    fn destroy(&self) -> EngineCall<()> {
        Promise::resolved(())
    }
}

type Reported = Rc<RefCell<Vec<Error>>>;

/// `boot(handles, plugins)`: the kernel, its engine, and what it reported.
fn boot(
    documents: &[&Rc<Document>],
    plugins: Vec<AnyPlugin>,
) -> (Kernel, Rc<ImmediateEngine>, Reported) {
    rt::reset();
    let engine = Rc::new(ImmediateEngine::default());
    engine.documents.borrow_mut().extend(documents.iter().map(|d| Rc::clone(d)));
    let reported: Reported = Rc::default();
    let report = reported.clone();
    let kernel = Kernel::new(
        engine.clone(),
        plugins,
        KernelOptions {
            report: Some(Rc::new(move |error| report.borrow_mut().push(error.clone()))),
            ..KernelOptions::default()
        },
    )
    .unwrap();
    (kernel, engine, reported)
}

/// What the kernel reported, as `code: message` lines.
fn lines_of(reported: &Reported) -> Vec<String> {
    reported
        .borrow()
        .iter()
        .map(|error| match error.code() {
            Some(code) => format!("{code}: {}", error.message),
            None => error.message.clone(),
        })
        .collect()
}

/// `bytesInput(id)`.
fn bytes_input(id: &str) -> OpenSource {
    OpenSource::Input(json!({ "kind": "bytes", "id": id }))
}

fn with_sync(sync: ViewerSync) -> OpenOptions {
    OpenOptions { sync: Some(sync), ..OpenOptions::default() }
}

fn client(
    connect: impl Fn(SyncDocument<ClientSyncView>) -> Result<Connected, Error> + 'static,
) -> ViewerSync {
    ViewerSync::ClientConnection(client_sync(connect))
}

fn server(
    connect: impl Fn(SyncDocument<ServerSyncView>) -> Result<Connected, Error> + 'static,
) -> ViewerSync {
    ViewerSync::ServerConnection(server_sync(connect))
}

/// `await tick()`: every turn that is ready runs. Timers wait for
/// `rt::advance`, as the TypeScript's `manualClock` does.
fn tick() {
    rt::run_until_stalled();
}

/// `await promise`, for a promise the test expects to settle by now.
fn run<T: Clone + 'static>(promise: &Promise<T>) -> Result<T, Error> {
    rt::run_until_stalled();
    promise.peek().expect("settled")
}

fn status(kernel: &Kernel, id: &str) -> Option<DocStatus> {
    kernel.documents().get(id).map(|info| info.status)
}

#[derive(Clone, Default)]
struct Log(Rc<RefCell<Vec<String>>>);
impl Log {
    fn push(&self, line: impl Into<String>) {
        self.0.borrow_mut().push(line.into());
    }
    fn lines(&self) -> Vec<String> {
        self.0.borrow().clone()
    }
    fn clear(&self) {
        self.0.borrow_mut().clear();
    }
}

#[derive(Clone)]
struct Holder;
static HOLDER: LazyLock<Token<Holder>> = LazyLock::new(|| Token::new("holder"));

/// What a flush finishes with: `finish()` in the TypeScript, called inside
/// the flush; `None` is a plain return.
type Finish = Rc<dyn Fn() -> Option<Promise<()>>>;

/// `holderPlugin(log, finish)`: a document plugin that holds an edit back
/// until it is asked to finish, as typed text is.
fn holder_plugin(log: &Log, finish: Option<Finish>) -> AnyPlugin {
    let log = log.clone();
    define::<Value, CoreAction>("holder")
        .document_scoped()
        .create(&HOLDER, move |ctx| {
            log.push("plugin created");
            let (flushing, finish) = (log.clone(), finish.clone());
            ctx.on_settle(Rc::new(move |_| {
                flushing.push("plugin finishes");
                let finished = finish.as_ref().and_then(|finish| finish());
                Ok(Some(Promise::spawn(async move {
                    match finished {
                        Some(finished) => finished.await,
                        None => {
                            rt::tick().await;
                            Ok(())
                        }
                    }
                })))
            }))?;
            let torn = log.clone();
            ctx.defer(Box::new(move || {
                torn.push("plugin torn down");
                Ok(None)
            }));
            Ok((Holder, None))
        })
        .build()
}

fn connected_now(cleanup: Option<SyncCleanup>) -> Result<Connected, Error> {
    Ok(Connected::Now(cleanup))
}

fn cleanup_logging(log: &Log, line: &'static str) -> SyncCleanup {
    let log = log.clone();
    Rc::new(move || {
        log.push(line);
        Ok(None)
    })
}

fn counter() -> (Rc<Cell<u32>>, Rc<dyn Fn()>) {
    let count = Rc::new(Cell::new(0));
    let bump = count.clone();
    (count, Rc::new(move || bump.set(bump.get() + 1)))
}

fn opened_count(kernel: &Kernel) -> (Rc<Cell<u32>>, Unsubscribe) {
    let (count, bump) = counter();
    let off = kernel.documents().events().unwrap().opened.on(move |_| {
        bump();
        Ok(())
    });
    (count, off)
}

fn failed_count(kernel: &Kernel) -> (Rc<Cell<u32>>, Unsubscribe) {
    let (count, bump) = counter();
    let off = kernel.documents().events().unwrap().open_failed.on(move |_| {
        bump();
        Ok(())
    });
    (count, off)
}

fn code_of<T: Clone + 'static>(promise: &Promise<T>) -> Option<String> {
    promise.peek()?.err()?.code().map(str::to_owned)
}

mod initial_annotation_sync {
    use super::*;

    // ts: packages/core/main/test/sync-connection.test.ts:139
    #[test]
    fn keeps_the_tab_loading_and_its_plugins_unavailable_until_the_initial_changes_arrive() {
        let log = Log::default();
        let document = synced("a", SyncOrder::Client);
        let (kernel, _, _) = boot(&[&document], vec![holder_plugin(&log, None)]);
        let (ready, ready_resolve) = Promise::<()>::pending();
        let (cleanups, cleanup) = counter();
        let (opened, _off) = opened_count(&kernel);
        let writes = log.clone();
        let opening = kernel.documents().open(
            bytes_input("a"),
            with_sync(client(move |document| {
                let writes = writes.clone();
                document.sync.on_change(Rc::new(move |_| {
                    writes.push("write");
                    Ok(None)
                }))?;
                let (ready, cleanup) = (ready.clone(), cleanup.clone());
                Ok(Connected::Later(Promise::spawn(async move {
                    ready.await?;
                    let cleanup: SyncCleanup = Rc::new(move || {
                        cleanup();
                        Ok(None)
                    });
                    Ok(Some(cleanup))
                })))
            })),
        );
        tick();
        rt::advance(180_000.0);
        assert_eq!(status(&kernel, "a"), Some(DocStatus::Loading));
        assert!(kernel.try_capability(&HOLDER, Some("a")).unwrap().is_none());
        let refused = kernel.capability(&HOLDER, Some("a")).err().unwrap();
        assert!(refused.message.contains("loading"), "{}", refused.message);
        assert_eq!(document.listening(), 1);
        assert_eq!(opened.get(), 0);
        assert_eq!(log.lines(), Vec::<String>::new());

        ready_resolve.resolve(());
        run(&opening).unwrap();
        assert_eq!(opened.get(), 1);
        assert_eq!(status(&kernel, "a"), Some(DocStatus::Ready));
        document.write();
        assert_eq!(log.lines(), ["plugin created", "write"]);
        assert_eq!(cleanups.get(), 0);
        run(&kernel.destroy()).unwrap();
        assert_eq!(cleanups.get(), 1);
    }

    // ts: packages/core/main/test/sync-connection.test.ts:174
    #[test]
    fn delivers_the_first_edit_to_a_handler_registered_after_an_await() {
        for order in [SyncOrder::Client, SyncOrder::Server] {
            let document = synced("a", order);
            let (kernel, _, _) = boot(&[&document], vec![]);
            let (joined, join) = Promise::<()>::pending();
            let (sent, send) = counter();
            let edit = {
                let document = document.clone();
                move || match order {
                    SyncOrder::Client => document.write(),
                    SyncOrder::Server => document.hint(),
                }
            };
            let on_opened = edit.clone();
            let _off = kernel.documents().events().unwrap().opened.on(move |_| {
                on_opened();
                Ok(())
            });
            let connection = match order {
                SyncOrder::Client => client(move |document| {
                    let (joined, send) = (joined.clone(), send.clone());
                    Ok(Connected::Later(Promise::spawn(async move {
                        joined.await?;
                        let stop = document.sync.on_change(Rc::new(move |_| {
                            send();
                            Ok(None)
                        }))?;
                        let cleanup: SyncCleanup = Rc::new(move || {
                            stop.call();
                            Ok(None)
                        });
                        Ok(Some(cleanup))
                    })))
                }),
                SyncOrder::Server => server(move |document| {
                    let (joined, send) = (joined.clone(), send.clone());
                    Ok(Connected::Later(Promise::spawn(async move {
                        joined.await?;
                        let stop = document.sync.on_pending(Rc::new(move || {
                            send();
                            Ok(None)
                        }))?;
                        let cleanup: SyncCleanup = Rc::new(move || {
                            stop.call();
                            Ok(None)
                        });
                        Ok(Some(cleanup))
                    })))
                }),
            };

            let opening = kernel.documents().open(bytes_input("a"), with_sync(connection));
            tick();
            assert_eq!(status(&kernel, "a"), Some(DocStatus::Loading));
            assert_eq!(document.listening(), 0);
            join.resolve(());
            run(&opening).unwrap();
            assert_eq!(sent.get(), 1, "{order:?}");
            edit();
            assert_eq!(sent.get(), 2, "{order:?}");
            run(&kernel.destroy()).unwrap();
            assert_eq!(document.listening(), 0);
        }
    }

    // ts: packages/core/main/test/sync-connection.test.ts:224
    #[test]
    fn keeps_the_other_tab_responsive_while_a_server_connection_waits_after_a_burst() {
        let document = synced("a", SyncOrder::Server);
        let (kernel, _, _) = boot(&[&document], vec![]);
        let (ready, ready_resolve) = Promise::<()>::pending();
        let (pending, pend) = counter();
        let opening = kernel.documents().open(
            bytes_input("a"),
            with_sync(server(move |document| {
                let pend = pend.clone();
                document.sync.on_pending(Rc::new(move || {
                    pend();
                    Ok(None)
                }))?;
                Ok(Connected::Later(ready.convert(|_| Ok(None))))
            })),
        );
        tick();
        document.hint();
        assert_eq!(pending.get(), 1);
        for index in [0, 1] {
            document.emit(json!({
                "type": "annotations.created",
                "origin": { "kind": "remote", "transaction": { "id": "batch", "count": 2, "index": index } },
            }));
        }
        let (heard, hear) = counter();
        let _off = kernel.subscribe(Rc::new(move || {
            hear();
            Ok(())
        }));
        run(&kernel.documents().open(bytes_input("b"), OpenOptions::default())).unwrap();
        assert!(heard.get() > 0);
        assert_eq!(status(&kernel, "a"), Some(DocStatus::Loading));
        ready_resolve.resolve(());
        run(&opening).unwrap();
        assert!(kernel.documents().get("a").unwrap().has_unsaved_changes);
        assert_eq!(kernel.documents().get_active_id().as_deref(), Some("b"));
        run(&kernel.destroy()).unwrap();
    }

    // ts: packages/core/main/test/sync-connection.test.ts:257
    #[test]
    fn rolls_back_an_initial_sync_failure_and_starts_a_fresh_connection_on_retry() {
        let document = synced("a", SyncOrder::Client);
        let (kernel, _, _) = boot(&[&document], vec![]);
        let signals: Rc<RefCell<Vec<AbortSignal>>> = Rc::default();
        let (cleanups, cleanup) = counter();
        let (failed, _off) = failed_count(&kernel);
        // An app's network timeout may look like cancellation even when the
        // tab is still open.
        let cause = Error::named("AbortError", "fetch failed");
        let seen = signals.clone();
        let rejection = cause.clone();
        let opening = kernel.documents().open(
            bytes_input("a"),
            with_sync(client(move |document| {
                seen.borrow_mut().push(document.signal.clone());
                document.sync.on_change(Rc::new(|_| Ok(None)))?;
                let cleanup = cleanup.clone();
                document.signal.on_abort(Rc::new(move |_| cleanup()));
                if seen.borrow().len() == 1 {
                    return Ok(Connected::Later(Promise::rejected(rejection.clone())));
                }
                connected_now(None)
            })),
        );
        let error = run(&opening).unwrap_err();
        assert_eq!(error.code(), Some("operation-failed"));
        assert_eq!(error.message, "initial sync of \"a\" failed");
        assert_eq!(error.members.get("cause"), Some(&cause.to_canonical()));
        assert_eq!(status(&kernel, "a"), Some(DocStatus::Error));
        assert_eq!(failed.get(), 1);
        assert!(signals.borrow()[0].aborted());
        assert_eq!(cleanups.get(), 1);
        assert_eq!(document.closes.get(), 1);
        assert_eq!(document.listening(), 0);

        run(&kernel.documents().retry("a")).unwrap();
        assert_eq!(status(&kernel, "a"), Some(DocStatus::Ready));
        assert!(!signals.borrow()[1].aborted());
        run(&kernel.destroy()).unwrap();
        assert!(signals.borrow()[1].aborted());
        assert_eq!(cleanups.get(), 2);
    }

    // ts: packages/core/main/test/sync-connection.test.ts:290
    #[test]
    fn cancels_a_server_connection_even_if_setup_finishes_while_close_is_in_progress() {
        let document = synced("a", SyncOrder::Server);
        let (kernel, _, reported) = boot(&[&document], vec![]);
        let (joined, join) = Promise::<()>::pending();
        let (released, release) = counter();
        let (started, start) = counter();
        let opening = kernel.documents().open(
            bytes_input("a"),
            with_sync(server(move |document| {
                let (signal, start) = (document.signal.clone(), start.clone());
                document.sync.on_pending(Rc::new(move || {
                    start();
                    let (until, resolve) = Promise::<()>::pending();
                    signal.on_abort(Rc::new(move |_| resolve.resolve(())));
                    Ok(Some(until))
                }))?;
                let (joined, release) = (joined.clone(), release.clone());
                Ok(Connected::Later(Promise::spawn(async move {
                    joined.await?;
                    let cleanup: SyncCleanup = Rc::new(move || {
                        release();
                        Ok(None)
                    });
                    Ok(Some(cleanup))
                })))
            })),
        );
        tick();
        document.hint();
        assert_eq!(started.get(), 1);
        let closing = kernel.documents().close("a");
        join.resolve(());
        run(&closing).unwrap();
        assert_eq!(code_of(&opening).as_deref(), Some("operation-cancelled"));
        assert_eq!(released.get(), 1);
        assert_eq!(document.listening(), 0);
        assert_eq!(lines_of(&reported), Vec::<String>::new());
        run(&kernel.destroy()).unwrap();
    }

    // ts: packages/core/main/test/sync-connection.test.ts:323
    #[test]
    fn ignores_a_late_setup_failure_after_a_new_document_takes_the_same_id() {
        let document = synced("a", SyncOrder::Client);
        let (kernel, _, reported) = boot(&[&document], vec![]);
        let (joined, join) = Promise::<()>::pending();
        let (failed, _off) = failed_count(&kernel);
        let opening = kernel.documents().open(
            bytes_input("a"),
            with_sync(client(move |document| {
                let joined = joined.clone();
                Ok(Connected::Later(Promise::spawn(async move {
                    joined.await?;
                    document.sync.on_change(Rc::new(|_| Ok(None)))?;
                    Err(Error::new("stale connection"))
                })))
            })),
        );
        tick();
        run(&kernel.documents().close("a")).unwrap();
        assert_eq!(code_of(&opening).as_deref(), Some("operation-cancelled"));
        run(&kernel.documents().open(bytes_input("a"), OpenOptions::default())).unwrap();
        join.resolve(());
        tick();
        assert_eq!(document.listening(), 0);
        assert_eq!(status(&kernel, "a"), Some(DocStatus::Ready));
        assert_eq!(failed.get(), 0);
        assert_eq!(lines_of(&reported), Vec::<String>::new());
        run(&kernel.destroy()).unwrap();
    }

    // ts: packages/core/main/test/sync-connection.test.ts:350
    #[test]
    fn does_not_restore_an_error_tab_if_close_wins_during_cleanup_of_a_failed_sync() {
        let document = synced("a", SyncOrder::Client);
        let (kernel, _, _) = boot(&[&document], vec![]);
        let (cleaning, cleaning_resolve) = Promise::<()>::pending();
        let (finish, finish_resolve) = Promise::<Value>::pending();
        let (failed, _off) = failed_count(&kernel);
        *document.on_close.borrow_mut() = Some(Rc::new(move || {
            cleaning_resolve.resolve(());
            finish.clone()
        }));
        let opening = kernel.documents().open(
            bytes_input("a"),
            with_sync(client(|_| {
                Ok(Connected::Later(Promise::rejected(Error::new("unavailable"))))
            })),
        );
        run(&cleaning).unwrap();
        let closing = kernel.documents().close("a");
        finish_resolve.resolve(Value::Null);
        run(&closing).unwrap();
        assert_eq!(code_of(&opening).as_deref(), Some("operation-cancelled"));
        assert!(kernel.documents().get("a").is_none());
        assert_eq!(failed.get(), 0);
        run(&kernel.destroy()).unwrap();
    }

    // ts: packages/core/main/test/sync-connection.test.ts:374
    #[test]
    fn cancels_a_stalled_initial_sync_on() {
        for action in ["close", "destroy", "abort"] {
            let document = synced("a", SyncOrder::Client);
            let (kernel, _, reported) = boot(&[&document], vec![]);
            let request = AbortSignal::new();
            let (aborted, abort) = counter();
            let (opened, _off) = opened_count(&kernel);
            let opening = kernel.documents().open_with_signal(
                bytes_input("a"),
                with_sync(client(move |document| {
                    let (stalled, reject) = Promise::<Option<SyncCleanup>>::pending();
                    let abort = abort.clone();
                    document.signal.on_abort(Rc::new(move |_| {
                        abort();
                        reject.reject(Error::new("cancelled"));
                    }));
                    Ok(Connected::Later(stalled))
                })),
                request.clone(),
            );
            tick();
            if action == "abort" {
                request.abort(Error::dom_abort());
            }
            if action == "destroy" {
                run(&kernel.destroy()).unwrap();
            } else {
                run(&kernel.documents().close("a")).unwrap();
            }
            assert_eq!(code_of(&opening).as_deref(), Some("operation-cancelled"), "{action}");
            assert_eq!(aborted.get(), 1, "{action}");
            assert_eq!(document.closes.get(), 1, "{action}");
            assert_eq!(opened.get(), 0, "{action}");
            if action != "destroy" {
                run(&kernel.documents().open(bytes_input("a"), OpenOptions::default())).unwrap();
            }
            tick();
            assert_eq!(lines_of(&reported), Vec::<String>::new(), "{action}");
            if action != "destroy" {
                assert_eq!(status(&kernel, "a"), Some(DocStatus::Ready));
                assert_eq!(opened.get(), 1);
                run(&kernel.destroy()).unwrap();
            }
        }
    }
}

mod a_document_opened_with_a_sync_connection {
    use super::*;

    // ts: packages/core/main/test/sync-connection.test.ts:414
    #[test]
    fn connects_once_with_its_id_and_its_doc_sync_before_its_plugins_are_created() {
        let log = Log::default();
        let document = synced("d", SyncOrder::Client);
        let (kernel, engine, _) = boot(&[&document], vec![holder_plugin(&log, None)]);
        let (connects, count) = counter();
        let connecting = log.clone();

        run(&kernel.documents().open(
            bytes_input("d"),
            with_sync(client(move |document| {
                count();
                connecting.push(format!(
                    "connect {} {}",
                    document.id,
                    document.sync.order().as_str()
                ));
                connected_now(None)
            })),
        ))
        .unwrap();

        assert_eq!(log.lines(), ["connect d client", "plugin created"]);
        assert_eq!(connects.get(), 1);
        // The engine takes the order alone.
        assert_eq!(engine.options.borrow()[0], json!({ "sync": "client" }));
    }

    // ts: packages/core/main/test/sync-connection.test.ts:428
    #[test]
    fn hands_each_local_write_to_the_handler_connect_subscribed() {
        let document = synced("d", SyncOrder::Client);
        let (kernel, _, _) = boot(&[&document], vec![]);
        let received: Rc<RefCell<Vec<Value>>> = Rc::default();
        let receive = received.clone();

        run(&kernel.documents().open(
            bytes_input("d"),
            with_sync(client(move |document| {
                let receive = receive.clone();
                document.sync.on_change(Rc::new(move |change| {
                    receive.borrow_mut().push(change.clone());
                    Ok(None)
                }))?;
                connected_now(None)
            })),
        ))
        .unwrap();
        document.write();

        assert_eq!(*received.borrow(), vec![records()]);
    }

    // ts: packages/core/main/test/sync-connection.test.ts:443
    #[test]
    fn answers_with_the_engines_own_values_and_errors() {
        let document = synced("d", SyncOrder::Client);
        let (kernel, _, _) = boot(&[&document], vec![]);
        let view: Rc<RefCell<Option<ClientSyncView>>> = Rc::default();
        let keep = view.clone();

        run(&kernel.documents().open(
            bytes_input("d"),
            with_sync(client(move |document| {
                *keep.borrow_mut() = Some(document.sync);
                connected_now(None)
            })),
        ))
        .unwrap();

        let view = view.borrow().clone().unwrap();
        assert_eq!(run(&view.snapshot()).unwrap(), records());
        let refused = run(&view.apply(records(), None)).unwrap_err();
        assert_eq!(refused.message, "the engine refused the records");
    }

    // ts: packages/core/main/test/sync-connection.test.ts:456
    #[test]
    fn gives_a_server_order_document_the_server_members() {
        let document = synced("d", SyncOrder::Server);
        let (kernel, engine, _) = boot(&[&document], vec![]);
        let hints: Rc<RefCell<Vec<&'static str>>> = Rc::default();
        let hinted = hints.clone();

        run(&kernel.documents().open(
            bytes_input("d"),
            with_sync(server(move |document| {
                let (hinted, sync) = (hinted.clone(), document.sync.clone());
                document.sync.on_pending(Rc::new(move || {
                    hinted.borrow_mut().push(sync.order().as_str());
                    Ok(None)
                }))?;
                assert_eq!(document.sync.recovery(), Value::Null);
                connected_now(None)
            })),
        ))
        .unwrap();
        document.hint();

        assert_eq!(*hints.borrow(), ["server"]);
        assert_eq!(engine.options.borrow()[0], json!({ "sync": "server" }));
    }

    // ts: packages/core/main/test/sync-connection.test.ts:473
    #[test]
    fn connects_each_document_and_connects_again_when_one_is_opened_again() {
        let first = synced("a", SyncOrder::Client);
        let second = synced("b", SyncOrder::Client);
        let (kernel, _, _) = boot(&[&first, &second], vec![]);
        let connected = Log::default();
        let connecting = connected.clone();
        let sync = client(move |document| {
            connecting.push(document.id);
            connected_now(None)
        });

        run(&kernel.documents().open(bytes_input("a"), with_sync(sync.clone()))).unwrap();
        run(&kernel.documents().open(bytes_input("b"), with_sync(sync.clone()))).unwrap();
        run(&kernel.documents().close("a")).unwrap();
        run(&kernel.documents().open(bytes_input("a"), with_sync(sync))).unwrap();

        assert_eq!(connected.lines(), ["a", "b", "a"]);
    }

    // ts: packages/core/main/test/documents-events.test.ts:144
    #[test]
    fn emits_locked_when_a_document_parks_on_a_password() {
        let document = synced("l", SyncOrder::Client);
        document.security.locked.set(true);
        let (kernel, _, _) = boot(&[&document], vec![]);
        let locked: Rc<RefCell<Vec<Value>>> = Rc::default();
        let heard = locked.clone();
        let _off = kernel.documents().events().unwrap().locked.on(move |event| {
            heard.borrow_mut().push(event.clone());
            Ok(())
        });
        run(&kernel.documents().open(bytes_input("l"), OpenOptions::default())).unwrap();
        assert_eq!(*locked.borrow(), [json!({ "documentId": "l", "passwordProvided": false })]);
        assert_eq!(status(&kernel, "l"), Some(DocStatus::Locked));
        run(&kernel.destroy()).unwrap();
    }

    // ts: packages/core/main/test/sync-connection.test.ts:488
    #[test]
    fn connects_a_locked_document_once_it_is_unlocked() {
        let document = synced("d", SyncOrder::Client);
        document.security.locked.set(true);
        let (kernel, _, _) = boot(&[&document], vec![]);
        let (ready, ready_resolve) = Promise::<()>::pending();
        let (connects, count) = counter();
        run(&kernel.documents().open(
            bytes_input("d"),
            with_sync(client(move |_| {
                count();
                Ok(Connected::Later(ready.convert(|_| Ok(None))))
            })),
        ))
        .unwrap();
        assert_eq!(connects.get(), 0);
        let unlocking = kernel.documents().unlock("d", "secret");
        tick();
        assert_eq!(connects.get(), 1);
        assert_eq!(status(&kernel, "d"), Some(DocStatus::Loading));
        ready_resolve.resolve(());
        run(&unlocking).unwrap();
        assert_eq!(status(&kernel, "d"), Some(DocStatus::Ready));
        run(&kernel.destroy()).unwrap();
    }

    // ts: packages/core/main/test/sync-connection.test.ts:520
    #[test]
    fn fails_the_open_once_when_connect() {
        for failure in ["throws", "rejects"] {
            let document = synced("d", SyncOrder::Client);
            let (kernel, _, reported) = boot(&[&document], vec![]);
            let cause = Error::new("no room");
            let thrown = cause.clone();
            let opening = kernel.documents().open(
                bytes_input("d"),
                with_sync(client(move |_| {
                    if failure == "throws" {
                        return Err(thrown.clone());
                    }
                    Ok(Connected::Later(Promise::rejected(thrown.clone())))
                })),
            );

            let error = run(&opening).unwrap_err();
            assert_eq!(error.code(), Some("operation-failed"), "{failure}");
            assert_eq!(error.members.get("cause"), Some(&cause.to_canonical()), "{failure}");
            assert_eq!(status(&kernel, "d"), Some(DocStatus::Error));
            assert_eq!(lines_of(&reported), Vec::<String>::new());
            run(&kernel.destroy()).unwrap();
        }
    }

    // ts: packages/core/main/test/sync-connection.test.ts:537
    #[test]
    fn reports_a_handler_that_throws_or_rejects_with_the_document_and_tells_the_engine_nothing() {
        let document = synced("d", SyncOrder::Client);
        let (kernel, _, reported) = boot(&[&document], vec![]);
        let attempt = Rc::new(Cell::new(0));

        run(&kernel.documents().open(
            bytes_input("d"),
            with_sync(client(move |document| {
                let attempt = attempt.clone();
                document.sync.on_change(Rc::new(move |_| {
                    attempt.set(attempt.get() + 1);
                    if attempt.get() == 1 {
                        return Err(Error::new("offline"));
                    }
                    Ok(Some(Promise::rejected(Error::new("offline"))))
                }))?;
                connected_now(None)
            })),
        ))
        .unwrap();
        document.write();
        document.write();
        tick();

        assert_eq!(
            lines_of(&reported),
            [
                "operation-failed: a sync handler of \"d\" failed",
                "operation-failed: a sync handler of \"d\" failed",
            ]
        );
    }

    // ts: packages/core/main/test/sync-connection.test.ts:561
    #[test]
    fn counts_a_handler_added_twice_as_one_as_the_engine_does() {
        let document = synced("d", SyncOrder::Client);
        let (kernel, _, _) = boot(&[&document], vec![]);
        let (calls, call) = counter();
        let handler: epdf_kernel::sync_connection::SyncChangeHandler = Rc::new(move |_| {
            call();
            Ok(None)
        });

        run(&kernel.documents().open(
            bytes_input("d"),
            with_sync(client(move |document| {
                document.sync.on_change(handler.clone())?;
                document.sync.on_change(handler.clone())?;
                connected_now(None)
            })),
        ))
        .unwrap();
        document.write();

        assert_eq!(calls.get(), 1);
    }

    // ts: packages/core/main/test/sync-connection.test.ts:577
    #[test]
    fn stops_a_handler_with_the_function_on_change_returned() {
        let document = synced("d", SyncOrder::Client);
        let (kernel, _, _) = boot(&[&document], vec![]);
        let (calls, call) = counter();
        let stop: Rc<RefCell<Option<Unsubscribe>>> = Rc::default();
        let keep = stop.clone();

        run(&kernel.documents().open(
            bytes_input("d"),
            with_sync(client(move |document| {
                let call = call.clone();
                *keep.borrow_mut() = Some(document.sync.on_change(Rc::new(move |_| {
                    call();
                    Ok(None)
                }))?);
                connected_now(None)
            })),
        ))
        .unwrap();
        stop.borrow().as_ref().unwrap().call();
        document.write();

        assert_eq!(calls.get(), 0);
        assert_eq!(document.listening(), 0);
    }

    // ts: packages/core/main/test/sync-connection.test.ts:593
    #[test]
    fn opens_a_document_of_an_engine_without_doc_sync_and_does_not_connect_it() {
        let document = plain("d");
        let (kernel, engine, reported) = boot(&[&document], vec![]);
        let (connects, count) = counter();

        run(&kernel.documents().open(
            bytes_input("d"),
            with_sync(client(move |_| {
                count();
                connected_now(None)
            })),
        ))
        .unwrap();

        let statuses: Vec<DocStatus> =
            kernel.documents().list().into_iter().map(|info| info.status).collect();
        assert_eq!(statuses, [DocStatus::Ready]);
        assert_eq!(connects.get(), 0);
        // The engine is told the order, and says itself that it does not use it.
        assert_eq!(engine.options.borrow()[0], json!({ "sync": "client" }));
        assert_eq!(lines_of(&reported), Vec::<String>::new());
    }

    // ts: packages/core/main/test/sync-connection.test.ts:606
    #[test]
    fn takes_the_plain_order_as_before_and_null_for_none() {
        let document = synced("d", SyncOrder::Client);
        let other = plain("e");
        let (kernel, engine, _) = boot(&[&document, &other], vec![]);

        run(&kernel.documents().open(bytes_input("d"), with_sync(ViewerSync::Client))).unwrap();
        run(&kernel.documents().open(bytes_input("e"), with_sync(ViewerSync::None))).unwrap();

        assert_eq!(
            Value::Array(engine.options.borrow().clone()),
            json!([{ "sync": "client" }, { "sync": null }])
        );
    }

    /// `sync: true` was the order before there were two. The kernel passes
    /// it through as the document's own, as it passes any value it doesn't
    /// know, and the engine refuses it (`LocalEngine.ts:163-167`).
    // ts: packages/engine/main/src/LocalEngine.ts:163
    #[test]
    fn passes_sync_true_through_to_the_engine_which_refuses_it() {
        rt::reset();
        let engine = Rc::new(RefusingEngine::default());
        let kernel = Kernel::new(engine.clone(), vec![], KernelOptions::default()).unwrap();
        let opening = kernel
            .documents()
            .open(bytes_input("d"), OpenOptions::from_json(&json!({ "sync": true })));

        let error = run(&opening).unwrap_err();
        assert_eq!(engine.options.borrow()[0], json!({ "sync": true }));
        assert_eq!(error.code(), Some("invalid-input"));
        assert_eq!(error.message, SYNC_TRUE_REFUSAL);
        assert_eq!(status(&kernel, "d"), Some(DocStatus::Error));
    }
}

/// `LocalEngine.open`'s refusal of an order it doesn't know.
const SYNC_TRUE_REFUSAL: &str = "sync must be 'client', 'server' or null when specified";

/// An engine that checks `sync` as `LocalEngine.open` does
/// (`packages/engine/main/src/LocalEngine.ts:163-167`).
#[derive(Default)]
struct RefusingEngine {
    options: RefCell<Vec<Value>>,
}
impl Engine for RefusingEngine {
    fn open(&self, input: Value, options: Option<Value>) -> EngineCall<Rc<dyn DocumentHandle>> {
        let options = options.unwrap_or(Value::Null);
        self.options.borrow_mut().push(options.clone());
        match options.get("sync") {
            None | Some(Value::Null) => {}
            Some(Value::String(order)) if order == "client" || order == "server" => {}
            Some(_) => return Promise::rejected(Error::engine("InvalidArg", SYNC_TRUE_REFUSAL)),
        }
        Promise::resolved(plain(input["id"].as_str().unwrap_or("doc")) as Rc<dyn DocumentHandle>)
    }
    fn destroy(&self) -> EngineCall<()> {
        Promise::resolved(())
    }
}

/// The editor and holder plugins of `:618`, and what the test drives
/// through them.
struct Editors {
    plugins: Vec<AnyPlugin>,
    holder: Rc<RefCell<Option<ControllerContext>>>,
    other: Rc<RefCell<Option<ChangeQueue>>>,
}

#[derive(Clone)]
struct Editor;
static EDITOR: LazyLock<Token<Editor>> = LazyLock::new(|| Token::new("editor"));

fn editors(flush: Promise<()>, answer: Promise<Value>) -> Editors {
    let (holder, other): (Rc<RefCell<Option<ControllerContext>>>, Rc<RefCell<_>>) =
        (Rc::default(), Rc::default());
    let keep_other = other.clone();
    let editor = define::<Value, CoreAction>("editor")
        .document_scoped()
        .create(&EDITOR, move |ctx| {
            *keep_other.borrow_mut() = Some(ctx.changes()?);
            ctx.on_settle(Rc::new(|_| Ok(None)))?;
            Ok((Editor, None))
        })
        .build();
    let keep_holder = holder.clone();
    let holding = define::<Value, CoreAction>("holder")
        .document_scoped()
        .create(&HOLDER, move |ctx| {
            *keep_holder.borrow_mut() = Some(ctx.cx.clone());
            let (cx, flush, answer) = (ctx.cx.clone(), flush.clone(), answer.clone());
            ctx.on_settle(Rc::new(move |_| {
                let (cx, flush, answer) = (cx.clone(), flush.clone(), answer.clone());
                Ok(Some(Promise::spawn(async move {
                    flush.await?;
                    // A write queue finishes the edit it already had.
                    let send = Rc::new(move |_| answer.clone());
                    cx.changes()?.stage(StagedChange::verb(
                        json!({ "key": "finish" }),
                        send,
                        None,
                        true,
                    ))?;
                    Ok(())
                })))
            }))?;
            Ok((Holder, None))
        })
        .build();
    Editors { plugins: vec![editor, holding], holder, other }
}

fn instance_closed<T>(result: Result<T, Error>) -> bool {
    result.err().is_some_and(|error| error.code() == Some("instance-closed"))
}

mod closing_a_document_with_annotation_sync {
    use super::*;

    // ts: packages/core/main/test/sync-connection.test.ts:618
    #[test]
    fn withdraws_the_tab_during_while_finishing_earlier_edits() {
        for how in ["close", "destroy"] {
            let document = synced("d", SyncOrder::Client);
            let (flush, flush_resolve) = Promise::<()>::pending();
            let (answer, answer_resolve) = Promise::<Value>::pending();
            let writes = Rc::downgrade(&document);
            *document.on_apply.borrow_mut() = Some(Rc::new(move || {
                if let Some(document) = writes.upgrade() {
                    document.write();
                }
                Promise::resolved(json!({}))
            }));
            let Editors { plugins, holder, other } = editors(flush, answer);
            let (kernel, _, reported) = boot(&[&document], plugins);
            let (handled, handle) = counter();
            run(&kernel.documents().open(
                bytes_input("d"),
                with_sync(client(move |document| {
                    let handle = handle.clone();
                    document.sync.on_change(Rc::new(move |_| {
                        handle();
                        Ok(None)
                    }))?;
                    connected_now(None)
                })),
            ))
            .unwrap();
            let plugin = holder.borrow().clone().unwrap();
            let other = other.borrow().clone().unwrap();
            let label = json!({ "key": "typing" });
            let changes = plugin.changes().unwrap();
            let held = changes.hold(label.clone(), None).unwrap();
            held.set(
                vec![json!({ "type": "metadata.update", "patch": { "title": "before" } })],
                vec![],
            )
            .unwrap();
            let empty = changes.hold(label.clone(), None).unwrap();
            let closing =
                if how == "close" { kernel.documents().close("d") } else { kernel.destroy() };

            assert!(kernel.documents().list().is_empty(), "{how}");
            assert!(kernel.try_capability(&HOLDER, Some("d")).unwrap().is_none());
            assert!(!plugin.is_open());
            assert!(!empty.open());
            assert!(instance_closed(changes.hold(label.clone(), None)));
            assert!(instance_closed(changes.group(label.clone(), || Ok(()))));
            let late =
                StagedChange::verb(label.clone(), Rc::new(|_| Promise::pending().0), None, true);
            assert!(instance_closed(other.stage(late.clone())));
            run(&held.change().unwrap().result()).unwrap();
            assert_eq!(document.applies.get(), 1);
            assert_eq!(handled.get(), 1);

            flush_resolve.resolve(());
            tick();
            assert_eq!(document.closes.get(), 0, "{how}");
            assert!(changes.has_pending());
            assert!(instance_closed(changes.stage(late)));
            answer_resolve.resolve(json!({}));
            run(&closing).unwrap();
            assert_eq!(document.closes.get(), 1, "{how}");
            assert_eq!(lines_of(&reported), Vec::<String>::new(), "{how}");
        }
    }

    // ts: packages/core/main/test/sync-connection.test.ts:692
    #[test]
    fn finishes_the_edits_its_plugins_hold_while_the_document_is_still_there_then_closes() {
        let log = Log::default();
        let document = synced("d", SyncOrder::Client);
        let closes = log.clone();
        *document.on_close.borrow_mut() = Some(Rc::new(move || {
            closes.push("engine closes");
            Promise::resolved(Value::Null)
        }));
        let listed: Rc<RefCell<Option<Kernel>>> = Rc::default();
        let (lists, writes, logs) = (listed.clone(), Rc::downgrade(&document), log.clone());
        let finish: Finish = Rc::new(move || {
            let count = lists.borrow().as_ref().map_or(0, |kernel| kernel.documents().list().len());
            logs.push(format!("listed: {count}"));
            if let Some(document) = writes.upgrade() {
                document.write();
            }
            None
        });
        let (kernel, _, _) = boot(&[&document], vec![holder_plugin(&log, Some(finish))]);
        *listed.borrow_mut() = Some(kernel.clone());
        let (handling, cleaning) = (log.clone(), log.clone());
        run(&kernel.documents().open(
            bytes_input("d"),
            with_sync(client(move |document| {
                let handling = handling.clone();
                document.sync.on_change(Rc::new(move |_| {
                    handling.push("handler");
                    Ok(None)
                }))?;
                connected_now(Some(cleanup_logging(&cleaning, "cleanup")))
            })),
        ))
        .unwrap();
        log.clear();

        run(&kernel.documents().close("d")).unwrap();

        assert_eq!(
            log.lines(),
            [
                "plugin finishes",
                "listed: 1",
                "handler",
                "plugin torn down",
                "cleanup",
                "engine closes"
            ]
        );
        listed.borrow_mut().take();
    }

    // ts: packages/core/main/test/sync-connection.test.ts:722
    #[test]
    fn waits_for_what_a_handler_returned_after_the_tab_left_before_the_cleanup() {
        let log = Log::default();
        let document = synced("d", SyncOrder::Client);
        let closes = log.clone();
        *document.on_close.borrow_mut() = Some(Rc::new(move || {
            closes.push("engine closes");
            Promise::resolved(Value::Null)
        }));
        let writes = Rc::downgrade(&document);
        let finish: Finish = Rc::new(move || {
            if let Some(document) = writes.upgrade() {
                document.write();
            }
            None
        });
        let (kernel, _, _) = boot(&[&document], vec![holder_plugin(&log, Some(finish))]);
        let (sent, send_done) = Promise::<()>::pending();
        let connecting = log.clone();
        run(&kernel.documents().open(
            bytes_input("d"),
            with_sync(client(move |document| {
                let aborts = connecting.clone();
                document.signal.on_abort(Rc::new(move |_| aborts.push("abort")));
                let (sending, sent, sync) =
                    (connecting.clone(), sent.clone(), document.sync.clone());
                document.sync.on_change(Rc::new(move |_| {
                    sending.push("send starts");
                    let (sending, sent, sync) = (sending.clone(), sent.clone(), sync.clone());
                    Ok(Some(Promise::spawn(async move {
                        sent.await?;
                        sync.on_change(Rc::new(|_| Ok(None)))?;
                        sending.push("send done");
                        Ok(())
                    })))
                }))?;
                connected_now(Some(cleanup_logging(&connecting, "cleanup")))
            })),
        ))
        .unwrap();
        log.clear();

        let closing = kernel.documents().close("d");
        tick();
        assert_eq!(log.lines(), ["plugin finishes", "send starts", "plugin torn down"]);
        assert!(kernel.documents().list().is_empty());

        send_done.resolve(());
        run(&closing).unwrap();
        assert_eq!(log.lines()[3..], ["send done", "abort", "cleanup", "engine closes"]);
        assert_eq!(document.listening(), 0);
        run(&kernel.destroy()).unwrap();
    }

    // ts: packages/core/main/test/sync-connection.test.ts:754
    #[test]
    fn lets_the_cleanup_read_the_document_a_last_time() {
        let log = Log::default();
        let document = synced("d", SyncOrder::Client);
        let closes = log.clone();
        *document.on_close.borrow_mut() = Some(Rc::new(move || {
            closes.push("engine closes");
            Promise::resolved(Value::Null)
        }));
        let (kernel, _, _) = boot(&[&document], vec![]);
        let reading = log.clone();
        run(&kernel.documents().open(
            bytes_input("d"),
            with_sync(client(move |document| {
                let (reading, sync) = (reading.clone(), document.sync.clone());
                let cleanup: SyncCleanup = Rc::new(move || {
                    let (reading, snapshot) = (reading.clone(), sync.snapshot());
                    Ok(Some(Promise::spawn(async move {
                        let same = snapshot.await? == records();
                        reading.push(format!("snapshot: {same}"));
                        Ok(())
                    })))
                });
                connected_now(Some(cleanup))
            })),
        ))
        .unwrap();

        run(&kernel.documents().close("d")).unwrap();

        assert_eq!(log.lines(), ["snapshot: true", "engine closes"]);
    }

    // ts: packages/core/main/test/sync-connection.test.ts:770
    #[test]
    fn stops_every_handler_still_listening() {
        let document = synced("d", SyncOrder::Client);
        let (kernel, _, _) = boot(&[&document], vec![]);
        run(&kernel.documents().open(
            bytes_input("d"),
            with_sync(client(|document| {
                document.sync.on_change(Rc::new(|_| Ok(None)))?;
                connected_now(None)
            })),
        ))
        .unwrap();
        assert_eq!(document.listening(), 1);

        run(&kernel.documents().close("d")).unwrap();

        assert_eq!(document.listening(), 0);
    }

    // ts: packages/core/main/test/sync-connection.test.ts:783
    #[test]
    fn waits_for_a_pending_handler_of_a_server_order_document_too() {
        let log = Log::default();
        let document = synced("d", SyncOrder::Server);
        let hints = Rc::downgrade(&document);
        let finish: Finish = Rc::new(move || {
            if let Some(document) = hints.upgrade() {
                document.hint();
            }
            None
        });
        let (kernel, _, _) = boot(&[&document], vec![holder_plugin(&log, Some(finish))]);
        let (sent, send_done) = Promise::<()>::pending();
        let connecting = log.clone();
        run(&kernel.documents().open(
            bytes_input("d"),
            with_sync(server(move |document| {
                let aborts = connecting.clone();
                document.signal.on_abort(Rc::new(move |_| aborts.push("abort")));
                let (sending, sent) = (connecting.clone(), sent.clone());
                document.sync.on_pending(Rc::new(move || {
                    let (sending, sent) = (sending.clone(), sent.clone());
                    Ok(Some(Promise::spawn(async move {
                        sent.await?;
                        sending.push("sent");
                        Ok(())
                    })))
                }))?;
                connected_now(None)
            })),
        ))
        .unwrap();

        let closing = kernel.documents().close("d");
        tick();
        assert!(!closing.is_settled());

        send_done.resolve(());
        run(&closing).unwrap();
        let lines = log.lines();
        assert_eq!(lines[lines.len() - 2..], ["sent", "abort"]);
        run(&kernel.destroy()).unwrap();
    }

    // ts: packages/core/main/test/sync-connection.test.ts:810
    #[test]
    fn stops_waiting_for_a_handler_after_10_seconds_reports_it_and_still_cleans_up() {
        let log = Log::default();
        let document = synced("d", SyncOrder::Client);
        let writes = Rc::downgrade(&document);
        let finish: Finish = Rc::new(move || {
            if let Some(document) = writes.upgrade() {
                document.write();
            }
            None
        });
        let (kernel, _, reported) = boot(&[&document], vec![holder_plugin(&log, Some(finish))]);
        let connecting = log.clone();
        run(&kernel.documents().open(
            bytes_input("d"),
            with_sync(client(move |document| {
                let aborts = connecting.clone();
                document.signal.on_abort(Rc::new(move |_| aborts.push("abort")));
                document.sync.on_change(Rc::new(|_| Ok(Some(Promise::pending().0))))?;
                connected_now(Some(cleanup_logging(&connecting, "cleanup")))
            })),
        ))
        .unwrap();

        let closing = kernel.documents().close("d");
        tick();
        rt::advance(9_999.0);
        tick();
        assert!(!closing.is_settled());

        assert!(!log.lines().contains(&"abort".to_owned()));
        rt::advance(1.0);
        run(&closing).unwrap();
        let lines = log.lines();
        assert_eq!(lines[lines.len() - 2..], ["abort", "cleanup"]);
        assert_eq!(document.closes.get(), 1);
        assert_eq!(
            lines_of(&reported),
            ["operation-failed: \"d\" closed while a sync handler was still running"]
        );
    }

    // ts: packages/core/main/test/sync-connection.test.ts:841
    #[test]
    fn stops_waiting_for_edits_after_10_seconds_reports_it_and_closes() {
        let log = Log::default();
        let document = synced("d", SyncOrder::Client);
        let finish: Finish = Rc::new(|| Some(Promise::pending().0));
        let (kernel, _, reported) = boot(&[&document], vec![holder_plugin(&log, Some(finish))]);
        run(&kernel.documents().open(bytes_input("d"), with_sync(ViewerSync::Client))).unwrap();

        let closing = kernel.documents().close("d");
        tick();
        assert!(kernel.documents().list().is_empty());
        assert_eq!(document.closes.get(), 0);

        rt::advance(10_000.0);
        run(&closing).unwrap();
        assert!(kernel.documents().list().is_empty());
        assert_eq!(document.closes.get(), 1);
        assert_eq!(
            lines_of(&reported),
            ["operation-failed: \"d\" closed before its edits were finished"]
        );
    }

    // ts: packages/core/main/test/sync-connection.test.ts:863
    #[test]
    fn gives_the_whole_close_10_seconds_not_each_wait() {
        let log = Log::default();
        let document = synced("d", SyncOrder::Client);
        let (held, held_resolve) = Promise::<()>::pending();
        let writes = Rc::downgrade(&document);
        let finish: Finish = Rc::new(move || {
            if let Some(document) = writes.upgrade() {
                document.write();
            }
            Some(held.clone())
        });
        let (kernel, _, _) = boot(&[&document], vec![holder_plugin(&log, Some(finish))]);
        run(&kernel.documents().open(
            bytes_input("d"),
            with_sync(client(|document| {
                document.sync.on_change(Rc::new(|_| Ok(Some(Promise::pending().0))))?;
                connected_now(None)
            })),
        ))
        .unwrap();

        let closing = kernel.documents().close("d");
        tick();
        rt::advance(6_000.0);
        held_resolve.resolve(());
        tick();
        assert!(!closing.is_settled());

        rt::advance(4_000.0);
        run(&closing).unwrap();
    }

    // ts: packages/core/main/test/sync-connection.test.ts:890
    #[test]
    fn runs_a_cleanup_that_connect_returns_after_the_close() {
        let log = Log::default();
        let document = synced("d", SyncOrder::Client);
        let (kernel, _, reported) = boot(&[&document], vec![]);
        let (joined, join) = Promise::<Option<SyncCleanup>>::pending();
        let opening = kernel.documents().open(
            bytes_input("d"),
            with_sync(client(move |_| Ok(Connected::Later(joined.clone())))),
        );
        tick();
        let closing = kernel.documents().close("d");
        run(&closing).unwrap();
        assert_eq!(code_of(&opening).as_deref(), Some("operation-cancelled"));
        assert_eq!(log.lines(), Vec::<String>::new());
        assert_eq!(lines_of(&reported), Vec::<String>::new());

        join.resolve(Some(cleanup_logging(&log, "cleanup")));
        tick();
        assert_eq!(log.lines(), ["cleanup"]);
        run(&kernel.destroy()).unwrap();
    }

    // ts: packages/core/main/test/sync-connection.test.ts:912
    #[test]
    fn stops_waiting_for_a_cleanup_after_10_seconds_reports_it_and_closes() {
        let document = synced("d", SyncOrder::Client);
        let (kernel, _, reported) = boot(&[&document], vec![]);
        run(&kernel.documents().open(
            bytes_input("d"),
            with_sync(client(|_| connected_now(Some(Rc::new(|| Ok(Some(Promise::pending().0))))))),
        ))
        .unwrap();

        let closing = kernel.documents().close("d");
        tick();
        rt::advance(10_000.0);
        run(&closing).unwrap();

        assert_eq!(document.closes.get(), 1);
        assert_eq!(
            lines_of(&reported),
            ["operation-failed: \"d\" closed while its sync cleanup was still running"]
        );
    }

    // ts: packages/core/main/test/sync-connection.test.ts:930
    #[test]
    fn reports_a_cleanup_that_fails_and_closes() {
        let document = synced("d", SyncOrder::Client);
        let (kernel, _, reported) = boot(&[&document], vec![]);
        run(&kernel.documents().open(
            bytes_input("d"),
            with_sync(client(|_| connected_now(Some(Rc::new(|| Err(Error::new("already left"))))))),
        ))
        .unwrap();

        run(&kernel.documents().close("d")).unwrap();

        assert_eq!(document.closes.get(), 1);
        assert_eq!(lines_of(&reported), ["operation-failed: the sync cleanup of \"d\" failed"]);
    }

    // ts: packages/core/main/test/sync-connection.test.ts:945
    #[test]
    fn shares_the_close_with_a_listener_that_closes_the_document_as_its_tab_leaves() {
        let document = synced("d", SyncOrder::Client);
        let (flush, flush_resolve) = Promise::<()>::pending();
        let finish: Finish = Rc::new(move || Some(flush.clone()));
        let (kernel, _, _) = boot(&[&document], vec![holder_plugin(&Log::default(), Some(finish))]);
        run(&kernel.documents().open(bytes_input("d"), with_sync(ViewerSync::Client))).unwrap();
        let events = kernel.documents().events().unwrap();
        let (closed, close) = counter();
        let _off_closed = events.closed.on(move |_| {
            close();
            Ok(())
        });
        let again: Rc<RefCell<Option<Promise<()>>>> = Rc::default();
        let (closes_again, documents) = (again.clone(), kernel.documents());
        let _off_active = events.active_changed.on(move |_| {
            *closes_again.borrow_mut() = Some(documents.close("d"));
            Ok(())
        });

        let closing = kernel.documents().close("d");
        let again = again.borrow().clone().expect("the listener closed the document again");
        assert_eq!(closed.get(), 0);
        flush_resolve.resolve(());
        run(&closing).unwrap();
        run(&again).unwrap();
        assert_eq!(closed.get(), 1);
        assert_eq!(document.closes.get(), 1);
    }

    // ts: packages/core/main/test/sync-connection.test.ts:966
    #[test]
    fn finishes_the_edits_before_a_document_opened_again_under_the_id_connects() {
        let log = Log::default();
        let (flush, flush_resolve) = Promise::<()>::pending();
        let finish: Finish = Rc::new(move || Some(flush.clone()));
        let document = synced("d", SyncOrder::Client);
        let (kernel, engine, _) = boot(&[&document], vec![holder_plugin(&log, Some(finish))]);
        let connecting = log.clone();
        let sync = client(move |_| {
            connecting.push("connected");
            connected_now(Some(cleanup_logging(&connecting, "cleanup")))
        });
        run(&kernel.documents().open(bytes_input("d"), with_sync(sync.clone()))).unwrap();
        log.clear();

        kernel.documents().close("d").ignore();
        let reopened = kernel.documents().open(bytes_input("d"), with_sync(sync));
        tick();
        assert_eq!(status(&kernel, "d"), Some(DocStatus::Loading));
        assert_eq!(engine.options.borrow().len(), 1);

        flush_resolve.resolve(());
        run(&reopened).unwrap();
        assert_eq!(
            log.lines(),
            ["plugin finishes", "plugin torn down", "cleanup", "connected", "plugin created"]
        );
        run(&kernel.destroy()).unwrap();
    }

    // ts: packages/core/main/test/sync-connection.test.ts:996
    #[test]
    fn destroy_lets_it_finish_its_edits_when_another_document_waits_for_its_id() {
        let (flush, flush_resolve) = Promise::<()>::pending();
        let finish: Finish = Rc::new(move || Some(flush.clone()));
        let document = synced("d", SyncOrder::Client);
        let plugin = holder_plugin(&Log::default(), Some(finish));
        let (kernel, engine, _) = boot(&[&document], vec![plugin]);
        let opened = kernel.documents().open(bytes_input("d"), with_sync(ViewerSync::Client));
        run(&opened).unwrap();

        kernel.documents().close("d").ignore();
        let reopened = kernel.documents().open(bytes_input("d"), with_sync(ViewerSync::Client));
        let destroyed = kernel.destroy();
        tick();
        // The plugin's last writes still need the kernel whole.
        assert_ne!(kernel.status(), KernelStatus::Destroying);

        flush_resolve.resolve(());
        run(&destroyed).unwrap();
        assert_eq!(code_of(&reopened).as_deref(), Some("operation-cancelled"));
        assert_eq!(engine.options.borrow().len(), 1);
        assert_eq!(document.closes.get(), 1);
    }

    // ts: packages/core/main/test/sync-connection.test.ts:1016
    #[test]
    fn cleans_up_once_when_the_document_is_closed_twice() {
        let document = synced("d", SyncOrder::Client);
        let (kernel, _, _) = boot(&[&document], vec![]);
        let (cleanups, count) = counter();
        let cleanup: SyncCleanup = Rc::new(move || {
            count();
            Ok(None)
        });
        run(&kernel.documents().open(
            bytes_input("d"),
            with_sync(client(move |_| connected_now(Some(cleanup.clone())))),
        ))
        .unwrap();

        let (first, second) = (kernel.documents().close("d"), kernel.documents().close("d"));
        run(&first).unwrap();
        run(&second).unwrap();

        assert_eq!(cleanups.get(), 1);
    }

    // ts: packages/core/main/test/sync-connection.test.ts:1027
    #[test]
    fn finishes_the_edits_of_a_document_opened_with_the_plain_order() {
        let log = Log::default();
        let document = synced("d", SyncOrder::Client);
        let (kernel, _, _) = boot(&[&document], vec![holder_plugin(&log, None)]);
        run(&kernel.documents().open(bytes_input("d"), with_sync(ViewerSync::Client))).unwrap();
        log.clear();

        run(&kernel.documents().close("d")).unwrap();

        assert_eq!(log.lines(), ["plugin finishes", "plugin torn down"]);
    }

    // ts: packages/core/main/test/sync-connection.test.ts:1039
    #[test]
    fn finishes_the_edits_of_every_synced_document_before_the_kernel_is_destroyed() {
        #[derive(Clone)]
        struct Workspace;
        static WORKSPACE: LazyLock<Token<Workspace>> = LazyLock::new(|| Token::new("workspace"));

        let log = Log::default();
        let document = synced("d", SyncOrder::Client);
        let workspace_open: Rc<RefCell<Option<ControllerContext>>> = Rc::default();
        let (keep, torn) = (workspace_open.clone(), log.clone());
        let workspace = define::<Value, CoreAction>("workspace")
            .create(&WORKSPACE, move |ctx| {
                *keep.borrow_mut() = Some(ctx.cx.clone());
                let torn = torn.clone();
                ctx.defer(Box::new(move || {
                    torn.push("workspace torn down");
                    Ok(None)
                }));
                Ok((Workspace, None))
            })
            .build();
        let (asks, logs, writes) = (workspace_open.clone(), log.clone(), Rc::downgrade(&document));
        let finish: Finish = Rc::new(move || {
            let open = asks.borrow().as_ref().is_some_and(|ctx| ctx.is_open());
            logs.push(format!("workspace open: {open}"));
            if let Some(document) = writes.upgrade() {
                document.write();
            }
            None
        });
        let (kernel, _, _) = boot(&[&document], vec![workspace, holder_plugin(&log, Some(finish))]);
        run(&kernel.start()).unwrap();
        let handling = log.clone();
        run(&kernel.documents().open(
            bytes_input("d"),
            with_sync(client(move |document| {
                let handling = handling.clone();
                document.sync.on_change(Rc::new(move |_| {
                    handling.push("handler");
                    Ok(None)
                }))?;
                connected_now(None)
            })),
        ))
        .unwrap();
        log.clear();

        run(&kernel.destroy()).unwrap();

        assert_eq!(
            log.lines(),
            [
                "plugin finishes",
                "workspace open: true",
                "handler",
                "plugin torn down",
                "workspace torn down"
            ]
        );
        workspace_open.borrow_mut().take();
    }
}

mod closing_a_document_without_annotation_sync {
    use super::*;

    // ts: packages/core/main/test/sync-connection.test.ts:1077
    #[test]
    fn takes_the_tab_away_at_once_and_asks_no_plugin_to_finish() {
        let log = Log::default();
        let document = plain("d");
        let (kernel, _, _) = boot(&[&document], vec![holder_plugin(&log, None)]);
        run(&kernel.documents().open(bytes_input("d"), OpenOptions::default())).unwrap();
        log.clear();

        let closing = kernel.documents().close("d");
        assert!(kernel.documents().list().is_empty());
        run(&closing).unwrap();

        assert_eq!(log.lines(), ["plugin torn down"]);
    }

    // ts: packages/core/main/test/sync-connection.test.ts:1090
    #[test]
    fn closes_a_local_document_that_tracks_nothing_in_the_same_way() {
        let log = Log::default();
        let document = Document::new("d", true, None);
        let (kernel, _, _) = boot(&[&document], vec![holder_plugin(&log, None)]);
        run(&kernel.documents().open(bytes_input("d"), OpenOptions::default())).unwrap();
        log.clear();

        let closing = kernel.documents().close("d");
        assert!(kernel.documents().list().is_empty());
        run(&closing).unwrap();

        assert_eq!(log.lines(), ["plugin torn down"]);
    }
}

/// Not ported: upstream keeps each handler's watched form in a `WeakMap`
/// keyed by the handler (`packages/core/main/src/sync-connection.ts:196-216`),
/// so a form goes once the app drops its handler. The kernel has no weak
/// map, so it lets go of a form when the form's last subscription stops. A
/// handler's strong count says whether the kernel still holds it.
mod a_handler_whose_subscription_stops {
    use super::*;
    use epdf_kernel::sync_connection::{SyncChangeHandler, SyncPendingHandler};

    const TIMES: usize = 50;

    fn client_view(kernel: &Kernel) -> ClientSyncView {
        let view: Rc<RefCell<Option<ClientSyncView>>> = Rc::default();
        let keep = view.clone();
        run(&kernel.documents().open(
            bytes_input("d"),
            with_sync(client(move |document| {
                *keep.borrow_mut() = Some(document.sync);
                connected_now(None)
            })),
        ))
        .unwrap();
        view.borrow().clone().unwrap()
    }

    fn server_view(kernel: &Kernel) -> ServerSyncView {
        let view: Rc<RefCell<Option<ServerSyncView>>> = Rc::default();
        let keep = view.clone();
        run(&kernel.documents().open(
            bytes_input("d"),
            with_sync(server(move |document| {
                *keep.borrow_mut() = Some(document.sync);
                connected_now(None)
            })),
        ))
        .unwrap();
        view.borrow().clone().unwrap()
    }

    fn change_handler() -> SyncChangeHandler {
        Rc::new(|_| Ok(None))
    }

    fn pending_handler() -> SyncPendingHandler {
        Rc::new(|| Ok(None))
    }

    #[test]
    fn lets_go_of_each_change_handler_it_stops_while_the_document_stays_open() {
        let document = synced("d", SyncOrder::Client);
        let (kernel, _, _) = boot(&[&document], vec![]);
        let view = client_view(&kernel);

        for _ in 0..TIMES {
            let handler = change_handler();
            let stop = view.on_change(handler.clone()).unwrap();
            assert_eq!(document.listening(), 1);
            stop.call();
            assert_eq!(Rc::strong_count(&handler), 1);
        }
        // The same handler, subscribed and stopped again and again.
        let handler = change_handler();
        for _ in 0..TIMES {
            view.on_change(handler.clone()).unwrap().call();
            assert_eq!(Rc::strong_count(&handler), 1);
        }
        assert_eq!(document.listening(), 0);
        assert_eq!(status(&kernel, "d"), Some(DocStatus::Ready));
    }

    #[test]
    fn lets_go_of_each_pending_handler_it_stops_while_the_document_stays_open() {
        let document = synced("d", SyncOrder::Server);
        let (kernel, _, _) = boot(&[&document], vec![]);
        let view = server_view(&kernel);

        for _ in 0..TIMES {
            let handler = pending_handler();
            let stop = view.on_pending(handler.clone()).unwrap();
            assert_eq!(document.listening(), 1);
            stop.call();
            assert_eq!(Rc::strong_count(&handler), 1);
        }
        let handler = pending_handler();
        for _ in 0..TIMES {
            view.on_pending(handler.clone()).unwrap().call();
            assert_eq!(Rc::strong_count(&handler), 1);
        }
        assert_eq!(document.listening(), 0);
        assert_eq!(status(&kernel, "d"), Some(DocStatus::Ready));
    }

    #[test]
    fn keeps_one_form_for_a_handler_while_either_of_its_subscriptions_lives() {
        let document = synced("d", SyncOrder::Client);
        let (kernel, _, _) = boot(&[&document], vec![]);
        let view = client_view(&kernel);
        let handler = change_handler();

        let first = view.on_change(handler.clone()).unwrap();
        let second = view.on_change(handler.clone()).unwrap();
        assert_eq!(document.listening(), 1);
        let form = document.change_handlers.borrow()[0].clone();
        // The engine's set lets go of the form at the first stop; the kernel
        // keeps it for the subscription still live.
        first.call();
        assert!(Rc::strong_count(&handler) > 1);
        let third = view.on_change(handler.clone()).unwrap();
        assert!(Rc::ptr_eq(&document.change_handlers.borrow()[0], &form));
        drop(form);

        second.call();
        assert!(Rc::strong_count(&handler) > 1);
        third.call();
        assert_eq!(Rc::strong_count(&handler), 1);
    }

    #[test]
    fn lets_go_of_a_handler_the_engine_refused() {
        let document = synced("d", SyncOrder::Client);
        let (kernel, _, _) = boot(&[&document], vec![]);
        let view = client_view(&kernel);
        document.refuses.set(true);
        let handler = change_handler();

        for _ in 0..TIMES {
            assert!(view.on_change(handler.clone()).is_err());
            assert_eq!(Rc::strong_count(&handler), 1);
        }
    }

    #[test]
    fn lets_go_of_a_handler_given_after_the_document_closed() {
        let document = synced("d", SyncOrder::Client);
        let (kernel, _, _) = boot(&[&document], vec![]);
        let view = client_view(&kernel);
        run(&kernel.documents().close("d")).unwrap();
        let handler = change_handler();

        view.on_change(handler.clone()).unwrap().call();

        assert_eq!(document.listening(), 0);
        assert_eq!(Rc::strong_count(&handler), 1);
    }

    #[test]
    fn lets_go_of_the_handlers_the_app_never_stopped_when_the_document_closes() {
        let document = synced("d", SyncOrder::Server);
        let (kernel, _, _) = boot(&[&document], vec![]);
        let view = server_view(&kernel);
        let handler = pending_handler();
        let stop = view.on_pending(handler.clone()).unwrap();

        run(&kernel.documents().close("d")).unwrap();

        assert_eq!(document.listening(), 0);
        assert_eq!(Rc::strong_count(&handler), 1);
        // Stopping it afterwards is fine.
        stop.call();
        assert_eq!(Rc::strong_count(&handler), 1);
    }
}
