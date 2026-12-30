//! A document opened under the id of one that is still closing, from
//! `packages/core/main/test/reopen-closing-id.test.ts`. The rest of that
//! file is replayed from `vectors/kernel/reopen.json.zst`
//! (`crates/plugin-conformance/tests/kernel.rs`); here is what no vector can
//! carry, and the two cases of a document closed while it loads.
//!
//! `shows no late passphrase request on the new one` (`:344`) has no Rust
//! side: the kernel here opens no grant.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use epdf_kernel::{
    DocumentIdChanged, Error, Kernel, KernelOptions, OpenOptions, OpenSource, Promise,
    engine::{DocumentHandle, DocumentSecurity, Engine, EngineCall},
    fetch::{FetchFn, FetchResponse, FetchedBytes, HostFetch},
    rt::{self, Resolver},
    store::Unsubscribe,
    types::DocStatus,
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
        Promise::resolved(json!({}))
    }
}

/// `makeHandle(id)`.
struct Document {
    id: String,
    closed: Cell<bool>,
}
impl DocumentHandle for Document {
    fn id(&self) -> String {
        self.id.clone()
    }
    fn is_local(&self) -> bool {
        false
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
            "close" => {
                self.closed.set(true);
                Promise::resolved(Value::Null)
            }
            _ => Promise::rejected(Error::engine("NotImplemented", path)),
        }
    }
    fn page_index(&self, _: u32) -> Result<u32, Error> {
        Err(Error::engine("NotFound", "page"))
    }
    fn subscribe(&self, _: Rc<dyn Fn(&Value)>) -> Unsubscribe {
        Unsubscribe::noop()
    }
}

/// `strictEngine`: opens each input by its id, and refuses an id until its
/// document has closed, as the real one does. The first `failures` opens
/// fail; the first `stalls` never answer.
#[derive(Default)]
struct TestEngine {
    failures: Cell<u32>,
    stalls: Cell<u32>,
    stalled: RefCell<Vec<Resolver<Rc<dyn DocumentHandle>>>>,
    opened: RefCell<Vec<Weak<Document>>>,
}
impl Engine for TestEngine {
    fn open(&self, input: Value, _: Option<Value>) -> EngineCall<Rc<dyn DocumentHandle>> {
        if self.failures.get() > 0 {
            self.failures.set(self.failures.get() - 1);
            return Promise::rejected(Error::new("not a PDF"));
        }
        if self.stalls.get() > 0 {
            self.stalls.set(self.stalls.get() - 1);
            let (open, resolver) = Promise::pending();
            self.stalled.borrow_mut().push(resolver);
            return open;
        }
        let id = input["id"].as_str().unwrap_or("engine-id").to_owned();
        let has = |document: Rc<Document>| document.id == id && !document.closed.get();
        if self.opened.borrow().iter().filter_map(Weak::upgrade).any(has) {
            return Promise::rejected(Error::new(format!("the engine still has \"{id}\"")));
        }
        let document = Rc::new(Document { id, closed: Cell::new(false) });
        self.opened.borrow_mut().push(Rc::downgrade(&document));
        Promise::resolved(document as Rc<dyn DocumentHandle>)
    }
    fn destroy(&self) -> EngineCall<()> {
        Promise::resolved(())
    }
}

fn boot(fetch: Option<Rc<dyn HostFetch>>) -> (Kernel, Rc<TestEngine>) {
    rt::reset();
    let engine = Rc::new(TestEngine::default());
    let options = KernelOptions {
        report: Some(Rc::new(|error| panic!("unexpected report: {error}"))),
        fetch,
        ..KernelOptions::default()
    };
    (Kernel::new(engine.clone(), vec![], options).unwrap(), engine)
}

fn run<T: Clone + 'static>(promise: &Promise<T>) -> Result<T, Error> {
    rt::run_until_stalled();
    promise.peek().expect("settled")
}

/// `bytesInput(id)`, with its bytes on the host's side.
fn bytes_input(id: &str, host: u32) -> OpenSource {
    OpenSource::Input(json!({ "kind": "bytes", "id": id, "bytes": { "$host": host } }))
}

fn named(name: &str) -> OpenOptions {
    OpenOptions { name: Some(name.into()), ..OpenOptions::default() }
}

fn status(kernel: &Kernel, id: &str) -> Option<DocStatus> {
    kernel.documents().get(id).map(|info| info.status)
}

/// What the kernel gave back to the host, until it is dropped.
struct Released(Rc<RefCell<Vec<Value>>>);
impl Released {
    fn watch() -> Released {
        let released: Rc<RefCell<Vec<Value>>> = Rc::default();
        let record = released.clone();
        epdf_kernel::bytes::set_host_releaser(Some(Rc::new(move |value: &Value| {
            record.borrow_mut().push(value.clone())
        })));
        Released(released)
    }
    fn values(&self) -> Vec<Value> {
        self.0.borrow().clone()
    }
}
impl Drop for Released {
    fn drop(&mut self) {
        epdf_kernel::bytes::set_host_releaser(None);
    }
}

type Opening = Rc<RefCell<Option<Promise<Value>>>>;

/// Once a document opens: `then`, a single time.
fn once_opened(kernel: &Kernel, then: impl FnOnce() + 'static) -> Unsubscribe {
    let then = Cell::new(Some(then));
    kernel.documents().events().unwrap().opened.on(move |_| {
        if let Some(then) = then.take() {
            then();
        }
        Ok(())
    })
}

/// Opens `a`, whose engine open is in flight and never answers.
fn loading() -> (Kernel, Rc<TestEngine>, Promise<Value>) {
    let (kernel, engine) = boot(None);
    engine.stalls.set(1);
    let first = kernel.documents().open(bytes_input("a", 1), OpenOptions::default());
    rt::run_until_stalled();
    assert_eq!(engine.stalled.borrow().len(), 1);
    assert_eq!(status(&kernel, "a"), Some(DocStatus::Loading));
    (kernel, engine, first)
}

// ts: packages/core/main/test/reopen-closing-id.test.ts:85
#[test]
fn opens_it_after_a_loading_document_without_waiting_for_its_close() {
    let (kernel, engine, first) = loading();

    let closing = kernel.documents().close("a");
    let reopened = kernel.documents().open(bytes_input("a", 2), OpenOptions::default());
    assert_eq!(kernel.documents().get_order(), ["a"]);
    assert_eq!(status(&kernel, "a"), Some(DocStatus::Loading));

    let opened = run(&reopened).unwrap();
    assert_eq!(opened["document"]["id"], "a");
    assert_eq!(opened["document"]["status"], "ready");
    run(&closing).unwrap();
    assert_eq!(run(&first).unwrap_err().code(), Some("operation-cancelled"));
    assert_eq!(kernel.documents().get_order(), ["a"]);
    assert_eq!(status(&kernel, "a"), Some(DocStatus::Ready));
    assert_eq!(engine.stalled.borrow().len(), 1, "the first open never answered");
}

// ts: packages/core/main/test/reopen-closing-id.test.ts:103
#[test]
fn opens_it_after_a_loading_document_whose_close_was_awaited() {
    let (kernel, _engine, _first) = loading();

    run(&kernel.documents().close("a")).unwrap();
    run(&kernel.documents().open(bytes_input("a", 2), OpenOptions::default())).unwrap();
    assert_eq!(kernel.documents().get_order(), ["a"]);
    assert_eq!(status(&kernel, "a"), Some(DocStatus::Ready));
}

// ts: packages/core/main/test/reopen-closing-id.test.ts:331
//
// The TypeScript retries a document whose grant asks for a passphrase. The
// retry of a failed document answers through the same `openedResult`.
#[test]
fn never_answers_its_own_retry_with_the_new_one() {
    let (kernel, engine) = boot(None);
    engine.failures.set(1);
    run(&kernel.documents().open(bytes_input("a", 1), named("first"))).unwrap_err();
    let reopened: Opening = Rc::default();
    let (opening, documents) = (reopened.clone(), kernel.documents());
    let _off = once_opened(&kernel, move || {
        documents.close("a").ignore();
        *opening.borrow_mut() = Some(documents.open(bytes_input("a", 2), named("second")));
    });

    let retried = kernel.documents().retry("a");
    assert_eq!(run(&retried).unwrap_err().code(), Some("instance-closed"));
    let reopened = reopened.borrow().clone().expect("opened again");
    assert_eq!(run(&reopened).unwrap()["document"]["name"], "second");
}

// ts: packages/core/main/test/reopen-closing-id.test.ts:385
#[test]
fn is_freed_from_memory_while_the_new_one_is_open() {
    let released = Released::watch();
    let (kernel, engine) = boot(None);
    run(&kernel.documents().open(bytes_input("a", 1), OpenOptions::default())).unwrap();

    kernel.documents().close("a").ignore();
    run(&kernel.documents().open(bytes_input("a", 2), OpenOptions::default())).unwrap();

    assert_eq!(released.values(), [json!({ "$host": 1 })]);
    let opened: Vec<bool> =
        engine.opened.borrow().iter().map(|document| document.upgrade().is_some()).collect();
    assert_eq!(opened, [false, true]);
    assert_eq!(status(&kernel, "a"), Some(DocStatus::Ready));
}

struct Forbidden;
impl FetchResponse for Forbidden {
    fn ok(&self) -> bool {
        false
    }
    fn status(&self) -> f64 {
        403.0
    }
    fn array_buffer(&self) -> Promise<FetchedBytes> {
        unreachable!("a refused download has no file")
    }
}

// ts: packages/core/main/test/reopen-closing-id.test.ts:423
#[test]
fn frees_the_closed_document_while_the_download_still_runs() {
    let released = Released::watch();
    let (response, answer) = Promise::<Rc<dyn FetchResponse>>::pending();
    let fetch = FetchFn(Rc::new(move |_, _| response.clone()));
    let (kernel, engine) = boot(Some(Rc::new(fetch)));
    run(&kernel.documents().open(bytes_input("a", 1), OpenOptions::default())).unwrap();
    let closing = kernel.documents().close("a");
    let url = OpenSource::Input(json!({ "kind": "url", "id": "a", "url": "/a.pdf" }));
    let reopened = kernel.documents().open(url, OpenOptions::default());

    run(&closing).unwrap();
    assert_eq!(released.values(), [json!({ "$host": 1 })]);
    assert!(engine.opened.borrow()[0].upgrade().is_none());
    assert_eq!(status(&kernel, "a"), Some(DocStatus::Loading));

    answer.resolve(Rc::new(Forbidden));
    assert_eq!(run(&reopened).unwrap_err().code(), Some("permission-denied"));
    assert_eq!(status(&kernel, "a"), Some(DocStatus::Error));
}

/// The typed event, and a hook nobody can hear once the kernel is gone.
#[test]
fn on_id_changed_names_both_ids_and_is_inert_without_a_kernel() {
    let (kernel, _) = boot(None);
    let documents = kernel.documents();
    let heard: Rc<RefCell<Vec<DocumentIdChanged>>> = Rc::default();
    let log = heard.clone();
    let _off = documents.on_id_changed().on(move |event| {
        log.borrow_mut().push(event.clone());
        Ok(())
    });
    run(&documents.open(OpenSource::Input(json!({ "kind": "bytes" })), OpenOptions::default()))
        .unwrap();
    let changed = DocumentIdChanged {
        document_id: "engine-id".into(),
        previous_document_id: "pending:1".into(),
    };
    assert_eq!(*heard.borrow(), [changed]);

    run(&kernel.destroy()).unwrap();
    drop(kernel);
    let gone = documents.on_id_changed();
    gone.on(|_| Ok(())).call();
    assert!(!gone.has_listeners());
}
