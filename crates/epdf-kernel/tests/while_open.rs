//! `ctx.whileOpen` and `ctx.isOpen()` (upstream #1211), from
//! `packages/core/main/test/cancellable.test.ts` ("ctx.whileOpen") and
//! `packages/core/main/test/plugin-context.test.ts` ("create() controller
//! hook"): a wait the instance's close ends, for work that isn't the
//! engine's, and whether the instance is still open, false from the first
//! step of its close on.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use epdf_kernel::{
    ControllerContext, Error, Kernel, KernelOptions, OpenOptions, OpenSource, Promise,
    action::CoreAction,
    define,
    engine::{DocumentHandle, DocumentSecurity, Engine, EngineCall},
    event_hook::EventHookSource,
    rt,
    signal::AbortSignal,
    store::Unsubscribe,
    token::Token,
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

/// `immediateEngine()`: a document with no pages that answers at once.
struct Doc(EventHookSource<Value>);
impl DocumentHandle for Doc {
    fn id(&self) -> String {
        "d".into()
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
        self.0.on(move |event| {
            listener(event);
            Ok(())
        })
    }
}
struct ImmediateEngine;
impl Engine for ImmediateEngine {
    fn open(&self, _: Value, _: Option<Value>) -> EngineCall<Rc<dyn DocumentHandle>> {
        Promise::resolved(Rc::new(Doc(EventHookSource::new(None))) as Rc<dyn DocumentHandle>)
    }
    fn destroy(&self) -> EngineCall<()> {
        Promise::resolved(())
    }
}

fn run<T: Clone + 'static>(promise: &Promise<T>) -> Result<T, Error> {
    rt::run_until_stalled();
    promise.peek().expect("settled")
}

fn failure<T: Clone + 'static>(promise: &Promise<T>) -> Error {
    match promise.peek().expect("settled") {
        Ok(_) => panic!("expected a rejection"),
        Err(error) => error,
    }
}

/// `expect.objectContaining({ code, capability: 'probe' })`.
fn assert_probe_error(error: &Error, code: &str) {
    assert_eq!(error.plugin_code(), Some(code), "{error:?}");
    assert_eq!(error.member("capability"), Some(&json!("probe")), "{error:?}");
}

/// `workspaceContext()`: a started kernel and its workspace plugin's
/// controller context.
fn workspace_context() -> (Kernel, ControllerContext) {
    rt::reset();
    let token = Token::<ControllerContext>::new("probe");
    let plugin = define::<Value, CoreAction>("probe")
        .create(&token, |ctx| Ok((ctx.cx.clone(), None)))
        .build();
    let kernel =
        Kernel::new(Rc::new(ImmediateEngine), vec![plugin], KernelOptions::default()).unwrap();
    run(&kernel.start()).unwrap();
    let ctx = kernel.capability(&token, None).unwrap();
    (kernel, ctx)
}

/// `engineCall()`: an `AbortablePromise` the test settles, counting its
/// aborts. Its abort rejects it, as an engine call's does.
fn engine_call() -> (Promise<f64>, epdf_kernel::rt::Resolver<f64>, Rc<Cell<u32>>) {
    let (task, settle) = Promise::<f64>::pending();
    let aborted = Rc::new(Cell::new(0));
    let (count, reject) = (aborted.clone(), settle.clone());
    let task = task.with_abort(move |reason| {
        count.set(count.get() + 1);
        reject.reject(Error::abort(reason));
    });
    (task, settle, aborted)
}

/// A task that never settles and counts what aborts it: a plain promise
/// with an `abort` member (`Object.assign(new Promise(() => {}), { abort })`).
fn never_settling() -> (Promise<f64>, Rc<Cell<u32>>) {
    let (task, settle) = Promise::<f64>::pending();
    // Held by the abort, so the promise is never abandoned.
    let held = RefCell::new(Some(settle));
    let aborted = Rc::new(Cell::new(0));
    let count = aborted.clone();
    let task = task.with_abort_member(move |_| {
        let _ = &held;
        count.set(count.get() + 1);
    });
    (task, aborted)
}

// ── ctx.whileOpen (cancellable.test.ts) ──────────────────────────────────────

#[test]
fn while_open_settles_as_the_task_does_while_the_instance_is_open() {
    let (kernel, ctx) = workspace_context();
    let (resolving, resolve, _) = engine_call();
    let (failing, fail, _) = engine_call();
    let running = [ctx.while_open(resolving), ctx.while_open(failing)];
    resolve.resolve(42.0);
    fail.reject(Error::engine("NotFound", "gone"));
    assert_eq!(run(&running[0]).unwrap(), 42.0);
    rt::run_until_stalled();
    assert_probe_error(&failure(&running[1]), "not-found");
    run(&kernel.destroy()).unwrap();
}

#[test]
fn while_open_the_close_rejects_instance_closed_at_once_and_aborts_the_task() {
    let (kernel, ctx) = workspace_context();
    let (call, resolve, aborted) = engine_call();
    // An app's callback that never answers: the close can't abort it, only
    // stop waiting for it.
    let (callback, _answer) = Promise::<f64>::pending();
    let running = [ctx.while_open(call), ctx.while_open(callback)];
    let destroying = kernel.destroy();
    for waiting in &running {
        assert_probe_error(&failure(waiting), "instance-closed");
    }
    assert_eq!(aborted.get(), 1);
    resolve.resolve(42.0); // a late value goes nowhere
    run(&destroying).unwrap();
    for waiting in &running {
        assert_probe_error(&failure(waiting), "instance-closed");
    }
}

#[test]
fn while_open_an_instance_already_closed_rejects_at_once() {
    let (kernel, ctx) = workspace_context();
    run(&kernel.destroy()).unwrap();
    let (call, _resolve, aborted) = engine_call();
    let waiting = ctx.while_open(call);
    assert_probe_error(&failure(&waiting), "instance-closed");
    assert_eq!(aborted.get(), 1);
}

#[test]
fn while_open_nested_in_cancellable_the_callers_cancel_reaches_the_task_and_lets_go_of_the_close() {
    let (kernel, ctx) = workspace_context();
    let (task, aborted) = never_settling();
    let signal = AbortSignal::new();
    let listeners = ctx.lifetime().listener_count();
    let running =
        epdf_kernel::cancellable::cancellable("probe", Some(signal.clone()), ctx.while_open(task));
    assert_eq!(ctx.lifetime().listener_count(), listeners + 1);
    signal.abort(Error::new("stop"));
    rt::run_until_stalled();
    assert_probe_error(&failure(&running), "operation-cancelled");
    assert_eq!(aborted.get(), 1);
    // The inner wait no longer listens for the close: the close doesn't
    // reach the task again.
    assert_eq!(ctx.lifetime().listener_count(), listeners, "the inner wait let go of the lifetime");
    run(&kernel.destroy()).unwrap();
    assert_eq!(aborted.get(), 1);
}

#[test]
fn while_open_nested_in_cancellable_a_close_and_a_cancel_in_one_turn_abort_the_task_once() {
    for order in [["close", "cancel"], ["cancel", "close"]] {
        let (kernel, ctx) = workspace_context();
        let (task, aborted) = never_settling();
        let signal = AbortSignal::new();
        let running = epdf_kernel::cancellable::cancellable(
            "probe",
            Some(signal.clone()),
            ctx.while_open(task),
        );
        let mut destroying = None;
        for step in order {
            if step == "close" {
                destroying = Some(kernel.destroy());
            } else {
                signal.abort(Error::new("stop"));
            }
        }
        rt::run_until_stalled();
        let error = failure(&running);
        assert_eq!(error.member("capability"), Some(&json!("probe")), "{order:?}: {error:?}");
        assert_eq!(aborted.get(), 1, "{order:?}");
        run(&destroying.unwrap()).unwrap();
    }
}

// ── ctx.isOpen() (plugin-context.test.ts) ────────────────────────────────────

#[derive(Clone, Default, serde::Serialize)]
struct Count {
    count: u32,
}

#[test]
fn is_open_is_false_from_the_moment_the_close_starts_also_to_the_subscribers_it_tells() {
    rt::reset();
    let token = Token::<epdf_kernel::Controller<Count, CoreAction>>::new("probe");
    let plugin = define::<Count, CoreAction>("probe")
        .document_scoped()
        .initial_state(Count::default)
        .create(&token, |ctx| Ok((ctx, None)))
        .build();
    let reported = Rc::new(RefCell::new(Vec::<Error>::new()));
    let sink = reported.clone();
    let options = KernelOptions {
        report: Some(Rc::new(move |error| sink.borrow_mut().push(error.clone()))),
        ..Default::default()
    };
    let kernel = Kernel::new(Rc::new(ImmediateEngine), vec![plugin], options).unwrap();
    run(&kernel.start()).unwrap();
    let input = OpenSource::Input(json!({ "kind": "bytes", "id": "d" }));
    run(&kernel.documents().open(input, OpenOptions::default())).unwrap();
    let ctx = kernel.capability(&token, Some("d")).unwrap();
    assert!(ctx.is_open());
    // The close's own steps (the document hidden, the state lease revoked)
    // tell the store's subscribers as they happen, before the close is
    // through.
    let heard = Rc::new(RefCell::new(Vec::<bool>::new()));
    let close_started = Rc::new(Cell::new(false));
    let (listening, started, asked) = (heard.clone(), close_started.clone(), ctx.clone());
    let _off = kernel.subscribe(Rc::new(move || {
        if started.get() {
            listening.borrow_mut().push(asked.is_open());
        }
        Ok(())
    }));

    close_started.set(true);
    let closing = kernel.documents().close("d");
    assert!(heard.borrow().len() >= 2, "{:?}", heard.borrow());
    assert!(!heard.borrow().contains(&true), "{:?}", heard.borrow());
    assert!(!ctx.is_open());
    // The write it warns of: dropped and reported.
    ctx.update_state(|state| Rc::new(Count { count: state.count + 1 }));
    {
        let reported = reported.borrow();
        assert_eq!(reported.len(), 1, "{reported:?}");
        assert_eq!(reported[0].plugin_code(), Some("instance-closed"));
        assert!(reported[0].message.contains("dropped"), "{:?}", reported[0].message);
    }
    run(&closing).unwrap();
    assert!(!ctx.is_open());
    run(&kernel.destroy()).unwrap();
}

#[test]
fn a_workspace_controllers_is_open_ends_when_the_kernel_is_destroyed() {
    let (kernel, ctx) = workspace_context();
    assert!(ctx.is_open());
    let destroying = kernel.destroy();
    assert!(!ctx.is_open());
    run(&destroying).unwrap();
    assert!(!ctx.is_open());
}

#[test]
fn cancellable_without_a_signal_returns_the_call_as_it_is() {
    let (kernel, _ctx) = workspace_context();
    let (call, resolve, _) = engine_call();
    assert!(epdf_kernel::cancellable::cancellable("probe", None, call.clone()).same(&call));
    resolve.resolve(1.0);
    run(&kernel.destroy()).unwrap();
}
