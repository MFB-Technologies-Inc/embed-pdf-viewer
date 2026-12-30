//! `documents.save()` (`saveDocument` in `packages/core/main/src/kernel.ts`), where the replayed
//! cases of `kernel/save.json` can't look: who gives a file's bytes back to the host, what an
//! app's `save_file` may wait for, and what stays once a save ended.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;

use epdf_kernel::action::CoreAction;
use epdf_kernel::engine::{DocumentHandle, DocumentSecurity, Engine, EngineCall};
use epdf_kernel::event_hook::EventHookSource;
use epdf_kernel::platform::{SaveFile, SaveFileKind, SaveOutcome};
use epdf_kernel::plugin::Controller;
use epdf_kernel::rt;
use epdf_kernel::save::SaveOptions;
use epdf_kernel::signal::AbortSignal;
use epdf_kernel::store::Unsubscribe;
use epdf_kernel::{
    AnyPlugin, AppFunctionName, AppFunctions, DOCUMENTS, Error, Kernel, KernelOptions, OpenOptions,
    OpenSource, Promise, Token, define,
};
use serde_json::{Value, json};

type Log = Rc<RefCell<Vec<String>>>;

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
        json!({ "locked": false })
    }
    fn password_prompt(&self) -> Value {
        json!({ "state": "none" })
    }
    fn unlock(&self, _: Value) -> EngineCall<Value> {
        Promise::resolved(self.current())
    }
}

/// A local document whose nth file is `{"$host": n}`, or the next of `answers`.
struct Doc {
    id: String,
    reads: Cell<u32>,
    answers: RefCell<VecDeque<Promise<Value>>>,
    events: EventHookSource<Value>,
}

impl Doc {
    fn edit(&self) {
        self.events.emit(&json!({ "type": "metadata.updated", "origin": { "kind": "local" } }));
    }
}

impl DocumentHandle for Doc {
    fn id(&self) -> String {
        self.id.clone()
    }
    fn capabilities(&self) -> Value {
        json!({})
    }
    fn security(&self) -> Rc<dyn DocumentSecurity> {
        Rc::new(Security)
    }
    fn is_local(&self) -> bool {
        true
    }
    fn has(&self, member: &str) -> bool {
        member == "downloadLayer"
    }
    fn call(&self, path: &str, _: Option<u32>, _: Vec<Value>) -> EngineCall<Value> {
        match path {
            "pages.list" => Promise::resolved(json!({ "pageCount": 0, "pages": [], "labels": [] })),
            "download" | "downloadLayer" => {
                self.reads.set(self.reads.get() + 1);
                let nth = Promise::resolved(json!({ "$host": self.reads.get() }));
                self.answers.borrow_mut().pop_front().unwrap_or(nth)
            }
            _ => Promise::resolved(Value::Null),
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

#[derive(Default)]
struct TestEngine(RefCell<Vec<Rc<Doc>>>);
impl TestEngine {
    /// The document opened last with `id`.
    fn doc(&self, id: &str) -> Rc<Doc> {
        self.0.borrow().iter().rev().find(|doc| doc.id == id).cloned().expect("an open document")
    }
}
impl Engine for TestEngine {
    fn open(&self, input: Value, _: Option<Value>) -> EngineCall<Rc<dyn DocumentHandle>> {
        let doc = Rc::new(Doc {
            id: input["id"].as_str().unwrap().to_owned(),
            reads: Cell::new(0),
            answers: RefCell::default(),
            events: EventHookSource::new(None),
        });
        self.0.borrow_mut().push(doc.clone());
        Promise::resolved(doc as Rc<dyn DocumentHandle>)
    }
    fn destroy(&self) -> EngineCall<()> {
        Promise::resolved(())
    }
}

struct Rig {
    kernel: Kernel,
    engine: Rc<TestEngine>,
    released: Rc<RefCell<Vec<Value>>>,
}

impl Drop for Rig {
    fn drop(&mut self) {
        epdf_kernel::bytes::set_host_releaser(None);
    }
}

/// A started kernel with document `a` open, and no host platform.
fn boot(save_file: Option<SaveFile>, plugins: Vec<AnyPlugin>) -> Rig {
    rt::reset();
    let released: Rc<RefCell<Vec<Value>>> = Rc::default();
    let record = released.clone();
    epdf_kernel::bytes::set_host_releaser(Some(Rc::new(move |value: &Value| {
        record.borrow_mut().push(value.clone())
    })));
    let engine = Rc::new(TestEngine::default());
    let options = KernelOptions {
        report: Some(Rc::new(|error| panic!("unexpected report: {error}"))),
        app_functions: AppFunctions { save_file, ..AppFunctions::default() },
        ..KernelOptions::default()
    };
    let kernel = Kernel::new(engine.clone(), plugins, options).unwrap();
    run(kernel.start()).unwrap();
    open(&kernel, "a");
    Rig { kernel, engine, released }
}

fn open(kernel: &Kernel, id: &str) {
    run(kernel.documents().open(OpenSource::Input(json!({ "id": id })), OpenOptions::default()))
        .unwrap();
}

fn run<T: Clone + 'static>(promise: Promise<T>) -> Result<T, Error> {
    rt::run_until_stalled();
    promise.peek().expect("it settles")
}

fn take(log: &Log) -> Vec<String> {
    std::mem::take(&mut *log.borrow_mut())
}

/// A save function that logs the file it gets and answers `answer`.
fn answering(log: &Log, answer: Promise<()>) -> SaveFile {
    let log = log.clone();
    Rc::new(move |file, _| {
        log.borrow_mut().push(format!("save {} {}", file.name, file.bytes));
        answer.clone()
    })
}

fn controller() -> (AnyPlugin, Token<Controller<Value, CoreAction>>) {
    let token = Token::new("p");
    let plugin = define::<Value, CoreAction>("p")
        .document_scoped()
        .initial_state(|| json!({}))
        .create(&token, |ctx| Ok((ctx, None)))
        .build();
    (plugin, token)
}

// ts: packages/core/main/test/testing.test.ts:93
#[test]
fn saves_inside_what_a_plugin_wrapped_around_the_read_and_runs_what_follows_a_save() {
    let log = Log::default();
    let (plugin, token) = controller();
    let rig = boot(Some(answering(&log, Promise::resolved(()))), vec![plugin]);
    let ctx = rig.kernel.capability(&token, Some("a")).unwrap();
    let wrapped = log.clone();
    ctx.around_download(Rc::new(move |read, saving| {
        let what = if saving { "saving" } else { "downloading" };
        wrapped.borrow_mut().push(format!("before, {what}"));
        Ok(read())
    }))
    .unwrap();
    for name in ["first", "last"] {
        let log = log.clone();
        ctx.after_save(Rc::new(move || {
            log.borrow_mut().push(format!("after, {name}"));
            Ok(None)
        }))
        .unwrap();
    }
    let documents = rig.kernel.documents();

    assert_eq!(run(documents.save(None, SaveOptions::default())), Ok(SaveOutcome::Saved));
    let saved = r#"save document.pdf {"$host":1}"#;
    assert_eq!(take(&log), ["before, saving", saved, "after, last", "after, first"]);

    let offline = answering(&log, Promise::rejected(Error::new("offline")));
    let options = SaveOptions { save_file: Some(offline), ..SaveOptions::default() };
    assert_eq!(run(documents.save(None, options)).unwrap_err().message, "offline");
    assert_eq!(take(&log), ["before, saving", r#"save document.pdf {"$host":2}"#]);

    // What a plugin registered goes with its document.
    run(documents.close("a")).unwrap();
    open(&rig.kernel, "a");
    run(documents.save(None, SaveOptions::default())).unwrap();
    assert_eq!(take(&log), [saved]);
}

#[test]
fn what_follows_a_save_is_for_a_plugin_with_a_document() {
    let token = Token::<Controller<Value, CoreAction>>::new("p");
    let plugin = define::<Value, CoreAction>("p")
        .initial_state(|| json!({}))
        .create(&token, |ctx| Ok((ctx, None)))
        .build();
    let rig = boot(None, vec![plugin]);
    let ctx = rig.kernel.capability(&token, None).unwrap();
    assert_eq!(
        ctx.after_save(Rc::new(|| Ok(None))).unwrap_err().message,
        "[kernel] workspace plugin \"p\" has no document to save; ctx.afterSave() is for document-scoped plugins."
    );
}

// ── a file's bytes ────────────────────────────────────────────────────────────

/// What stops a save or a download once its file is being made.
enum Stop {
    Signal,
    Close,
    SaverGone,
}

/// Start a read, stop it, and only then let the engine answer it with `{"$host": 7}`. The error
/// and what went back to the host.
fn stopped(
    stop: Stop,
    start: impl FnOnce(&Kernel, AbortSignal) -> Promise<Value>,
) -> (Option<String>, Vec<Value>) {
    let rig = boot(Some(Rc::new(|_, _| unreachable!("nothing is handed over"))), vec![]);
    let (answer, made) = Promise::pending();
    rig.engine.doc("a").answers.borrow_mut().push_back(answer);
    let signal = AbortSignal::new();
    let reading = start(&rig.kernel, signal.clone());
    rt::run_until_stalled();
    match stop {
        Stop::Signal => signal.abort(Error::dom_abort()),
        Stop::Close => run(rig.kernel.documents().close("a")).unwrap(),
        Stop::SaverGone => rig.kernel.set_app_function(AppFunctionName::SaveFile, None),
    }
    rt::run_until_stalled();
    made.resolve(json!({ "$host": 7 }));
    let code = run(reading).unwrap_err().code().map(str::to_owned);
    let released = rig.released.borrow().clone();
    (code, released)
}

#[test]
fn a_file_nobody_takes_goes_back_to_the_host() {
    let save = |kernel: &Kernel, signal| {
        let options = SaveOptions { signal: Some(signal), ..SaveOptions::default() };
        kernel.documents().save(Some("a"), options).convert(|end| Ok(json!(end.as_str())))
    };
    let released = vec![json!({ "$host": 7 })];
    let cancelled = Some("operation-cancelled".to_owned());
    assert_eq!(stopped(Stop::Signal, save), (cancelled.clone(), released.clone()));
    assert_eq!(stopped(Stop::Close, save), (cancelled.clone(), released.clone()));
    assert_eq!(stopped(Stop::SaverGone, save), (Some("unsupported".into()), released.clone()));
    let download = |kernel: &Kernel, signal| {
        kernel.documents().download_with_signal(Some("a"), None, Some(signal))
    };
    assert_eq!(stopped(Stop::Signal, download), (cancelled, released));
}

/// The file is made, and something around the read then holds it or fails.
#[test]
fn a_file_that_stays_inside_a_wrap_goes_back_to_the_host() {
    for fails in [true, false] {
        let log = Log::default();
        let (plugin, token) = controller();
        let rig = boot(Some(answering(&log, Promise::resolved(()))), vec![plugin]);
        let ctx = rig.kernel.capability(&token, Some("a")).unwrap();
        let (held, let_go) = Promise::<()>::pending();
        ctx.around_download(Rc::new(move |read, _| {
            let held = held.clone();
            Ok(Promise::spawn(async move {
                let bytes = read().await?;
                held.await?;
                Ok(bytes)
            }))
        }))
        .unwrap();
        let signal = AbortSignal::new();
        let options = SaveOptions { signal: Some(signal.clone()), ..SaveOptions::default() };
        let saving = rig.kernel.documents().save(Some("a"), options);
        rt::run_until_stalled();
        assert!(rig.released.borrow().is_empty());
        if fails {
            let_go.reject(Error::new("the wrap failed"));
        } else {
            signal.abort(Error::dom_abort());
            rt::run_until_stalled();
            let_go.resolve(());
        }
        run(saving).unwrap_err();
        assert_eq!(*rig.released.borrow(), [json!({ "$host": 1 })], "fails: {fails}");
        assert!(log.borrow().is_empty(), "nothing is handed over");
    }
}

/// Whoever takes the file gives the bytes back, also when the save fails. The kernel giving them
/// back too would be twice.
#[test]
fn a_file_that_was_handed_over_is_the_savers_to_give_back() {
    let log = Log::default();
    let rig = boot(None, vec![]);
    let documents = rig.kernel.documents();
    let answers = [
        Promise::resolved(()),
        Promise::rejected(Error::dom_abort()),
        Promise::rejected(Error::new("the disk is full")),
    ];
    for answer in answers {
        let options =
            SaveOptions { save_file: Some(answering(&log, answer)), ..SaveOptions::default() };
        let _ = run(documents.save(None, options));
    }
    assert_eq!(log.borrow().len(), 3);
    assert_eq!(run(documents.download(None, None)), Ok(json!({ "$host": 4 })));
    assert!(rig.released.borrow().is_empty(), "{:?}", rig.released.borrow());
}

// ── what a save function may wait for ─────────────────────────────────────────

#[test]
fn a_save_file_may_read_save_another_document_and_close_its_own() {
    let given: Rc<RefCell<Option<epdf_kernel::Documents>>> = Rc::default();
    let log = Log::default();
    let (documents, said) = (given.clone(), log.clone());
    let save_file: SaveFile = Rc::new(move |_, context| {
        assert_eq!(context.kind, SaveFileKind::DOCUMENT);
        let id = context.document_id.clone().unwrap();
        said.borrow_mut().push(id.clone());
        if id == "b" {
            return Promise::resolved(());
        }
        let (documents, said) = (documents.borrow().clone().unwrap(), said.clone());
        Promise::spawn(async move {
            documents.download(Some("a"), None).await?;
            documents.download_layer(Some("a")).await?;
            documents.save(Some("b"), SaveOptions::default()).await?;
            documents.close("a").await?;
            said.borrow_mut().push("closed a".into());
            Ok(())
        })
    });
    let rig = boot(Some(save_file), vec![]);
    open(&rig.kernel, "b");
    *given.borrow_mut() = Some(rig.kernel.documents());

    let saved = run(rig.kernel.documents().save(Some("a"), SaveOptions::default()));
    assert_eq!(saved, Ok(SaveOutcome::Saved));
    assert_eq!(take(&log), ["a", "b", "closed a"]);
}

/// The file has the document as it was when the engine began to write it.
#[test]
fn a_change_while_the_file_is_made_stays_unsaved() {
    let log = Log::default();
    let rig = boot(Some(answering(&log, Promise::resolved(()))), vec![]);
    let doc = rig.engine.doc("a");
    let unsaved = || rig.kernel.documents().get("a").unwrap().has_unsaved_changes;
    doc.edit();
    let (answer, made) = Promise::pending();
    doc.answers.borrow_mut().push_back(answer);
    let saving = rig.kernel.documents().save(Some("a"), SaveOptions::default());
    rt::run_until_stalled();
    assert_eq!(doc.reads.get(), 1, "the engine writes the file");

    doc.edit();
    made.resolve(json!({ "$host": 1 }));
    assert_eq!(run(saving), Ok(SaveOutcome::Saved));
    assert!(unsaved(), "the change came after the read began");

    run(rig.kernel.documents().save(Some("a"), SaveOptions::default())).unwrap();
    assert!(!unsaved());
}

#[test]
fn a_save_in_a_documents_scope_is_of_that_document() {
    let log = Log::default();
    let rig = boot(Some(answering(&log, Promise::resolved(()))), vec![]);
    open(&rig.kernel, "b");
    rig.kernel.documents().rename("a", "Contract.PDF");
    rig.engine.doc("a").edit();
    rig.engine.doc("b").edit();

    let in_a = rig.kernel.capability(&DOCUMENTS, Some("a")).unwrap();
    run(in_a.save(None, SaveOptions::default())).unwrap();

    assert_eq!(take(&log), [r#"save Contract.PDF {"$host":1}"#]);
    let unsaved = |id| rig.kernel.documents().get(id).unwrap().has_unsaved_changes;
    assert!(!unsaved("a") && unsaved("b"));
}

/// A save function, the caller's signal and the document's turn all go once the save ended,
/// however it ended.
#[test]
fn nothing_keeps_a_save_once_it_ended() {
    let rig = boot(None, vec![]);
    let documents = rig.kernel.documents();
    let answers = [Promise::resolved(()), Promise::rejected(Error::new("offline"))];
    for answer in answers {
        let save_file: SaveFile = Rc::new(move |_, _| answer.clone());
        let signal = AbortSignal::new();
        let options = SaveOptions {
            save_file: Some(save_file.clone()),
            signal: Some(signal.clone()),
            ..SaveOptions::default()
        };
        let first = documents.save(None, options.clone());
        let second = documents.save(None, options);
        let _ = run(first);
        let _ = run(second);
        assert_eq!(Rc::strong_count(&save_file), 1);
        assert_eq!(signal.listener_count(), 0);
    }
}
