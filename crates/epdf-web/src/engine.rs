//! The kernel's `Engine` and `DocumentHandle` over a JavaScript engine
//! bridge: `createEngineBridge(engine)` from
//! `packages/core-wasm/src/engine-bridge.ts`, which forwards to
//! `@embedpdf/engine`.
//!
//! The envelope is the one `epdf_kernel::engine` defines, and the bridge
//! speaks it in canonical JSON text both ways, so this side only moves
//! strings: arguments out, results and events back. A rejection arrives as
//! the canonical `{"$error": ...}`, which [`runtime::from_js`] reads back to
//! an `Error`; one named `PermissionDenied` gets its class back the way the
//! conformance fake gives it (`fake_engine::engine_error`), since the kernel
//! maps engine refusals by class.
//!
//! Synchronous reads (`capabilities`, the security selectors, `page(ref)`)
//! call the bridge each time rather than caching: `security.current` changes
//! after an unlock. A read that throws (the document is gone) answers the
//! refusing default: nothing allowed, no identity, no prompt.

use std::rc::Rc;

use epdf_kernel::engine::{
    Answer, CallFacts, DocumentHandle, DocumentSecurity, Engine, EngineCall, ObjectNumbersLost,
    SyncOrder,
};
use epdf_kernel::store::Unsubscribe;
use epdf_kernel::{Error, Promise};
use plugin_conformance::fake_engine::engine_error;
use serde_json::{Value, json};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;

use crate::runtime::{self, js_to_error, value_to_js};

#[wasm_bindgen]
extern "C" {
    /// The object `createEngineBridge` returns.
    #[derive(Clone)]
    pub type EngineBridge;

    #[wasm_bindgen(method, catch)]
    fn open(
        this: &EngineBridge,
        input: &str,
        options: Option<String>,
    ) -> Result<js_sys::Promise, JsValue>;
    #[wasm_bindgen(method, catch)]
    fn call(
        this: &EngineBridge,
        doc: &str,
        path: &str,
        pon: Option<u32>,
        args: &str,
    ) -> Result<js_sys::Promise, JsValue>;
    #[wasm_bindgen(method, catch)]
    fn has(this: &EngineBridge, doc: &str, member: &str) -> Result<bool, JsValue>;
    #[wasm_bindgen(method, catch)]
    fn capabilities(this: &EngineBridge, doc: &str) -> Result<String, JsValue>;
    #[wasm_bindgen(method, catch)]
    fn security(
        this: &EngineBridge,
        doc: &str,
        member: &str,
        args: &str,
    ) -> Result<String, JsValue>;
    #[wasm_bindgen(method, catch, js_name = pageIndex)]
    fn page_index(this: &EngineBridge, doc: &str, pon: u32) -> Result<f64, JsValue>;
    #[wasm_bindgen(method, catch, js_name = lastServerSequence)]
    fn last_server_sequence(this: &EngineBridge, doc: &str) -> Result<Option<String>, JsValue>;
    #[wasm_bindgen(method, catch)]
    fn subscribe(
        this: &EngineBridge,
        doc: &str,
        listener: &Closure<dyn FnMut(String)>,
    ) -> Result<js_sys::Function, JsValue>;
    #[wasm_bindgen(method, catch, js_name = canOpenFiles)]
    fn can_open_files(this: &EngineBridge) -> Result<bool, JsValue>;
    #[wasm_bindgen(method, catch, js_name = isLocal)]
    fn is_local(this: &EngineBridge) -> Result<bool, JsValue>;
    #[wasm_bindgen(method, catch, js_name = isLocalDocument)]
    fn is_local_document(this: &EngineBridge, doc: &str) -> Result<bool, JsValue>;
    #[wasm_bindgen(method, catch, js_name = heldObjectNumbers)]
    fn held_object_numbers(this: &EngineBridge, doc: &str) -> Result<f64, JsValue>;
    #[wasm_bindgen(method, catch, js_name = takeObjectNumber)]
    fn take_object_number(this: &EngineBridge, doc: &str) -> Result<Option<f64>, JsValue>;
    #[wasm_bindgen(method, catch, js_name = onLostObjectNumbers)]
    fn on_lost_object_numbers(
        this: &EngineBridge,
        doc: &str,
        listener: &Closure<dyn FnMut(String)>,
    ) -> Result<js_sys::Function, JsValue>;
    #[wasm_bindgen(method, catch, js_name = onSyncChange)]
    fn on_sync_change(
        this: &EngineBridge,
        doc: &str,
        listener: &Closure<dyn FnMut(String)>,
    ) -> Result<js_sys::Function, JsValue>;
    #[wasm_bindgen(method, catch, js_name = syncOrder)]
    fn sync_order(this: &EngineBridge, doc: &str) -> Result<Option<String>, JsValue>;
    #[wasm_bindgen(method, catch, js_name = onSyncPending)]
    fn on_sync_pending(
        this: &EngineBridge,
        doc: &str,
        listener: &Closure<dyn FnMut()>,
    ) -> Result<js_sys::Function, JsValue>;
    #[wasm_bindgen(method, catch, js_name = syncRecovery)]
    fn sync_recovery(this: &EngineBridge, doc: &str) -> Result<String, JsValue>;
    #[wasm_bindgen(method, catch, js_name = onSyncFailure)]
    fn on_sync_failure(
        this: &EngineBridge,
        doc: &str,
        listener: &Closure<dyn FnMut(String)>,
    ) -> Result<js_sys::Function, JsValue>;
    #[wasm_bindgen(method, catch, js_name = callWith)]
    fn call_with(
        this: &EngineBridge,
        doc: &str,
        facts: &str,
        path: &str,
        pon: Option<u32>,
        args: &str,
    ) -> Result<js_sys::Promise, JsValue>;
    #[wasm_bindgen(method, catch)]
    fn destroy(this: &EngineBridge) -> Result<js_sys::Promise, JsValue>;
}

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = console, js_name = error)]
    fn console_error(message: &str);
}

/// What `page_index` answers for a page the engine does not index. The
/// local engine's `page(ref)` never throws and reports `pageIndex: -1`
/// (display order lives on `pages.list()`); every plugin caller only asks
/// whether the call succeeded.
pub const UNINDEXED: u32 = u32::MAX;

fn refused(error: Error) -> Error {
    engine_error(&error.to_canonical())
}

fn args_json(args: &[Value]) -> String {
    serde_json::to_string(args).expect("a JSON value prints")
}

/// `doc.with(facts)`'s facts as the bridge takes them.
fn facts_json(facts: &CallFacts) -> Result<String, Error> {
    serde_json::to_string(facts)
        .map_err(|error| Error::new(format!("[engine-bridge] call facts do not encode: {error}")))
}

/// Hand every `$host` in `value` back through `release_host`, nested ones
/// included. A `$hostBytes` carries no `$host` and goes with its image.
fn release_hosts(value: &Value) {
    match value {
        Value::Array(items) => items.iter().for_each(release_hosts),
        Value::Object(members) => {
            if members.contains_key("$host") {
                epdf_kernel::bytes::release_host(value);
            }
            members.values().for_each(release_hosts);
        }
        _ => {}
    }
}

/// A bridge call as an engine call: the answer's JSON text parsed, a
/// rejection mapped by [`refused`], and the bridge promise's `abort` wired
/// to [`Promise::abort`]. An abort rejects at once with `AbortError`, as
/// `AbortablePromise.abort` does, and the bridge's own later rejection is
/// dropped. A later answer is dropped too, and nothing ever sees it, so its
/// `$host` values are released rather than left in the bridge's table.
fn engine_call(started: Result<js_sys::Promise, JsValue>) -> EngineCall<Value> {
    engine_call_with(started, parse_answer)
}

fn parse_answer(text: &str) -> Result<Value, Error> {
    serde_json::from_str(text)
        .map_err(|e| Error::new(format!("[engine-bridge] malformed answer: {e}")))
}

/// [`engine_call`] with the answer's text read by `read`.
fn engine_call_with<T: Clone + 'static>(
    started: Result<js_sys::Promise, JsValue>,
    read: impl FnOnce(&str) -> Result<T, Error> + 'static,
) -> EngineCall<T> {
    engine_call_late(started, read, release_hosts)
}

/// [`engine_call_with`], with `late` run on an answer that lands after an
/// abort already settled the call, in place of releasing its `$host`s.
fn engine_call_late<T: Clone + 'static>(
    started: Result<js_sys::Promise, JsValue>,
    read: impl FnOnce(&str) -> Result<T, Error> + 'static,
    late: impl FnOnce(&Value) + 'static,
) -> EngineCall<T> {
    let js = match started {
        Ok(js) => js,
        Err(thrown) => return Promise::rejected(refused(js_to_error(&thrown))),
    };
    let abort = js_sys::Reflect::get(&js, &JsValue::from_str("abort"))
        .ok()
        .and_then(|abort| abort.dyn_into::<js_sys::Function>().ok());
    let (promise, resolver) = Promise::<T>::pending();
    let settle = resolver.clone();
    runtime::from_js(js.clone()).on_settle(move |result| {
        // Only the abort below settles the promise before this does.
        if settle.promise().is_settled() {
            if let Ok(Value::String(text)) = result
                && let Ok(answer) = serde_json::from_str::<Value>(text)
            {
                late(&answer);
            }
            return;
        }
        settle.settle(match result {
            Ok(Value::String(text)) => read(text),
            Ok(other) => {
                Err(Error::new(format!("[engine-bridge] answer is not JSON text: {other}")))
            }
            Err(error) => Err(refused(error.clone())),
        })
    });
    let Some(abort) = abort else { return promise };
    promise.with_abort(move |reason| {
        // The kernel's promise may have already settled from `on_settle`
        // above by the time the abort handle runs; do not call the bridge's
        // `abort` (or reject a second time) once the race is decided.
        if resolver.promise().is_settled() {
            return;
        }
        let why = reason.as_ref().map_or(JsValue::UNDEFINED, value_to_js);
        let _ = abort.call1(&js, &why);
        resolver.reject(Error::abort(reason));
    })
}

/// `engine.open` and `engine.destroy` through the bridge.
pub struct JsEngine {
    bridge: EngineBridge,
}

impl JsEngine {
    pub fn new(bridge: EngineBridge) -> JsEngine {
        JsEngine { bridge }
    }
}

/// `is_local` is the bridge's `isLocalEngine(engine)`; a bridge that throws
/// answers `false`, as a cloud engine would.
impl Engine for JsEngine {
    fn open(&self, input: Value, options: Option<Value>) -> EngineCall<Rc<dyn DocumentHandle>> {
        // An open the abort beat by a microtask (the bridge's promise had
        // already resolved, so its abort did nothing) still opened the
        // document in the engine, and its id reaches nobody: close it here.
        let closer = self.bridge.clone();
        let raw = engine_call_late(
            self.bridge.open(&input.to_string(), options.as_ref().map(Value::to_string)),
            parse_answer,
            move |answer| {
                if let Value::String(id) = answer {
                    // Nobody waits on this close. Through `engine_call`, so
                    // a refusal is observed rather than left unhandled.
                    drop(engine_call(closer.call(id, "close", None, "[]")));
                }
            },
        );
        let abort = raw.abort_handle();
        let (promise, resolver) = Promise::<Rc<dyn DocumentHandle>>::pending();
        let bridge = self.bridge.clone();
        raw.on_settle(move |result| {
            resolver.settle(result.clone().and_then(|id| match id {
                Value::String(id) => {
                    Ok(Rc::new(JsDocumentHandle { bridge, id }) as Rc<dyn DocumentHandle>)
                }
                other => Err(Error::new(format!("[engine-bridge] open answered {other}"))),
            }))
        });
        match abort {
            Some(abort) => promise.with_abort(move |reason| abort(reason)),
            None => promise,
        }
    }

    fn destroy(&self) -> EngineCall<()> {
        engine_call(self.bridge.destroy()).map(|_| Ok(()))
    }

    fn is_local(&self) -> bool {
        self.bridge.is_local().unwrap_or(false)
    }

    fn can_open_files(&self) -> bool {
        self.bridge.can_open_files().unwrap_or(true)
    }
}

/// One opened document, by the id the bridge keys it under.
pub struct JsDocumentHandle {
    bridge: EngineBridge,
    id: String,
}

/// A live `events.subscribe` or `objectNumbers.onLost` registration.
/// Dropping it unsubscribes, so the closure is never called after it is
/// freed.
struct Subscription<F: ?Sized = dyn FnMut(String)> {
    off: js_sys::Function,
    _listener: Closure<F>,
}

impl<F: ?Sized> Drop for Subscription<F> {
    fn drop(&mut self) {
        let _ = self.off.call0(&JsValue::UNDEFINED);
    }
}

/// The document-level members the bridge forwards one for one: `is_local`
/// (`isLocalDocument`), the object-number pool (`held_object_numbers`,
/// `take_object_number`, `on_lost_object_numbers`) and `call_with`
/// (`doc.with(facts)` then the call). `reserve_object_numbers` stays the
/// trait default, a `call` of `objectNumbers.reserve`. A bridge member that
/// throws answers what the trait default would, or a rejection, never a
/// panic.
impl DocumentHandle for JsDocumentHandle {
    fn id(&self) -> String {
        self.id.clone()
    }

    fn capabilities(&self) -> Value {
        self.bridge
            .capabilities(&self.id)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_else(|| json!({}))
    }

    fn security(&self) -> Rc<dyn DocumentSecurity> {
        Rc::new(JsSecurity { bridge: self.bridge.clone(), doc: self.id.clone() })
    }

    fn has(&self, member: &str) -> bool {
        self.bridge.has(&self.id, member).unwrap_or(false)
    }

    fn call(&self, path: &str, pon: Option<u32>, args: Vec<Value>) -> EngineCall<Value> {
        engine_call(self.bridge.call(&self.id, path, pon, &args_json(&args)))
    }

    fn call_with(
        &self,
        facts: &CallFacts,
        path: &str,
        pon: Option<u32>,
        args: Vec<Value>,
    ) -> EngineCall<Value> {
        let facts = match facts_json(facts) {
            Ok(facts) => facts,
            Err(error) => return Promise::rejected(error),
        };
        engine_call(self.bridge.call_with(&self.id, &facts, path, pon, &args_json(&args)))
    }

    fn call_answer(&self, path: &str, pon: Option<u32>, args: Vec<Value>) -> EngineCall<Answer> {
        engine_call_with(self.bridge.call(&self.id, path, pon, &args_json(&args)), |text| {
            Ok(Answer::Text(text.into()))
        })
    }

    fn call_answer_with(
        &self,
        facts: &CallFacts,
        path: &str,
        pon: Option<u32>,
        args: Vec<Value>,
    ) -> EngineCall<Answer> {
        let facts = match facts_json(facts) {
            Ok(facts) => facts,
            Err(error) => return Promise::rejected(error),
        };
        engine_call_with(
            self.bridge.call_with(&self.id, &facts, path, pon, &args_json(&args)),
            |text| Ok(Answer::Text(text.into())),
        )
    }

    fn is_local(&self) -> bool {
        self.bridge.is_local_document(&self.id).unwrap_or(false)
    }

    fn held_object_numbers(&self) -> usize {
        match self.bridge.held_object_numbers(&self.id) {
            Ok(held) if held.is_finite() && held >= 0.0 => held as usize,
            _ => 0,
        }
    }

    /// `objectNumbers.take()`: a held number, or `None` when the pool is
    /// empty. A throw is the call's error, as `take` throws in TypeScript.
    fn take_object_number(&self) -> Result<Option<u32>, Error> {
        let taken = self
            .bridge
            .take_object_number(&self.id)
            .map_err(|thrown| refused(js_to_error(&thrown)))?;
        match taken {
            None => Ok(None),
            Some(number)
                if number.fract() == 0.0 && (0.0..=f64::from(u32::MAX)).contains(&number) =>
            {
                Ok(Some(number as u32))
            }
            Some(other) => {
                Err(Error::new(format!("[engine-bridge] object number {other} is not a u32")))
            }
        }
    }

    fn on_lost_object_numbers(&self, listener: Rc<dyn Fn(&ObjectNumbersLost)>) -> Unsubscribe {
        // A loss is a JavaScript entry into the kernel, so it runs as an
        // `entry` like an event does.
        let closure = Closure::<dyn FnMut(String)>::new(move |text: String| {
            runtime::entry(|| match serde_json::from_str::<ObjectNumbersLost>(&text) {
                Ok(lost) => listener(&lost),
                Err(error) => console_error(&format!(
                    "[engine-bridge] malformed lost object numbers {text:?}: {error}"
                )),
            })
        });
        match self.bridge.on_lost_object_numbers(&self.id, &closure) {
            Ok(off) => {
                let subscription = Subscription { off, _listener: closure };
                Unsubscribe::new(move || drop(subscription))
            }
            Err(thrown) => {
                console_error(&format!(
                    "[engine-bridge] onLostObjectNumbers failed: {}",
                    js_to_error(&thrown)
                ));
                Unsubscribe::noop()
            }
        }
    }

    fn page_index(&self, pon: u32) -> Result<u32, Error> {
        let index = self
            .bridge
            .page_index(&self.id, pon)
            .map_err(|thrown| refused(js_to_error(&thrown)))?;
        Ok(if index >= 0.0 { index as u32 } else { UNINDEXED })
    }

    fn subscribe(&self, listener: Rc<dyn Fn(&Value)>) -> Unsubscribe {
        // An event is a JavaScript entry into the kernel, so it runs as an
        // `entry` like an export does.
        let closure = Closure::<dyn FnMut(String)>::new(move |text: String| {
            runtime::entry(|| match serde_json::from_str::<Value>(&text) {
                Ok(event) => listener(&event),
                Err(error) => {
                    console_error(&format!("[engine-bridge] malformed event {text:?}: {error}"))
                }
            })
        });
        match self.bridge.subscribe(&self.id, &closure) {
            Ok(off) => {
                let subscription = Subscription { off, _listener: closure };
                Unsubscribe::new(move || drop(subscription))
            }
            Err(thrown) => {
                console_error(&format!(
                    "[engine-bridge] subscribe failed: {}",
                    js_to_error(&thrown)
                ));
                Unsubscribe::noop()
            }
        }
    }

    fn last_server_sequence(&self) -> Option<String> {
        self.bridge.last_server_sequence(&self.id).ok().flatten()
    }

    /// `doc.sync.onChange(handler)`, through the bridge's `onSyncChange`:
    /// each change as canonical JSON text, its resources as `{"$bytes"}`.
    /// What `onChange` throws (sync off, a scope without the rights) is the
    /// refusal.
    fn on_sync_change(&self, listener: Rc<dyn Fn(&Value)>) -> Result<Unsubscribe, Error> {
        // A change is a JavaScript entry into the kernel, as an event is.
        let closure = Closure::<dyn FnMut(String)>::new(move |text: String| {
            runtime::entry(|| match serde_json::from_str::<Value>(&text) {
                Ok(change) => listener(&change),
                Err(error) => console_error(&format!(
                    "[engine-bridge] malformed sync change {text:?}: {error}"
                )),
            })
        });
        let off = self
            .bridge
            .on_sync_change(&self.id, &closure)
            .map_err(|thrown| refused(js_to_error(&thrown)))?;
        let subscription = Subscription { off, _listener: closure };
        Ok(Unsubscribe::new(move || drop(subscription)))
    }

    /// `doc.sync.order`, through the bridge's `syncOrder`. A bridge that
    /// throws (the document is gone) answers none, as a document without
    /// sync does.
    fn sync_order(&self) -> Option<SyncOrder> {
        match self.bridge.sync_order(&self.id).ok().flatten().as_deref() {
            Some("client") => Some(SyncOrder::Client),
            Some("server") => Some(SyncOrder::Server),
            _ => None,
        }
    }

    /// `doc.sync.onPending(handler)`, through the bridge's `onSyncPending`.
    /// What `onPending` throws (sync off, client order) is the refusal.
    fn on_sync_pending(&self, listener: Rc<dyn Fn()>) -> Result<Unsubscribe, Error> {
        // A hint to read `pending()` is a JavaScript entry into the kernel.
        let closure = Closure::<dyn FnMut()>::new(move || runtime::entry(|| listener()));
        let off = self
            .bridge
            .on_sync_pending(&self.id, &closure)
            .map_err(|thrown| refused(js_to_error(&thrown)))?;
        let subscription = Subscription { off, _listener: closure };
        Ok(Unsubscribe::new(move || drop(subscription)))
    }

    /// `doc.sync.recovery`'s readable members (`state`, `canRetry`,
    /// `canDownloadCopy`) as JSON, read live through the bridge's
    /// `syncRecovery`: `null` for none, and when the bridge threw.
    fn sync_recovery(&self) -> Value {
        self.bridge
            .sync_recovery(&self.id)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or(Value::Null)
    }

    /// `doc.setWorkingSet(view, pages)`, through the bridge's `call`: a
    /// hint nobody waits on. A refusal is observed rather than left
    /// unhandled.
    fn set_working_set(&self, view: &str, pages: Value) {
        let args = args_json(&[Value::String(view.to_string()), pages]);
        drop(engine_call(self.bridge.call(&self.id, "setWorkingSet", None, &args)));
    }
}

/// `doc.sync.recovery.onFailure(handler)` on the bridge's document `doc`
/// (an engine handle's id): `listener` gets each outcome, `"aborted"` or
/// `"unknown"`, until the answer is called. The kernel's engine contract has
/// no such member: only a browser host reaches it, through its own bridge.
/// What `onFailure` throws (no recovery) is the refusal.
pub fn on_sync_failure(
    bridge: &EngineBridge,
    doc: &str,
    listener: Rc<dyn Fn(&str)>,
) -> Result<Unsubscribe, Error> {
    let closure = Closure::<dyn FnMut(String)>::new(move |outcome: String| {
        runtime::entry(|| listener(&outcome))
    });
    let off =
        bridge.on_sync_failure(doc, &closure).map_err(|thrown| refused(js_to_error(&thrown)))?;
    let subscription = Subscription { off, _listener: closure };
    Ok(Unsubscribe::new(move || drop(subscription)))
}

/// `doc.security`, read live through the bridge.
struct JsSecurity {
    bridge: EngineBridge,
    doc: String,
}

impl JsSecurity {
    fn read(&self, member: &str, args: &[Value]) -> Option<Value> {
        let text = self.bridge.security(&self.doc, member, &args_json(args)).ok()?;
        serde_json::from_str(&text).ok()
    }

    /// A boolean read, or `None` when the bridge threw or answered
    /// something else.
    fn try_check(&self, member: &str, args: &[Value]) -> Option<bool> {
        self.read(member, args).and_then(|v| v.as_bool())
    }

    fn check(&self, member: &str, args: &[Value]) -> bool {
        self.try_check(member, args).unwrap_or(false)
    }
}

impl DocumentSecurity for JsSecurity {
    fn allows(&self, capability: &str) -> bool {
        self.check("allows", &[json!(capability)])
    }

    fn allows_field(&self, action: &str, target: &Value) -> bool {
        self.check("allowsField", &[json!(action), target.clone()])
    }

    fn allows_annotation_create(&self) -> bool {
        self.check("allowsAnnotationCreate", &[])
    }

    fn try_allows(&self, capability: &str) -> Option<bool> {
        self.try_check("allows", &[json!(capability)])
    }

    fn try_allows_field(&self, action: &str, target: &Value) -> Option<bool> {
        self.try_check("allowsField", &[json!(action), target.clone()])
    }

    fn try_allows_annotation_create(&self) -> Option<bool> {
        self.try_check("allowsAnnotationCreate", &[])
    }

    fn allows_annotation_mutation(&self, action: &str, target: &Value) -> bool {
        self.check("allowsAnnotationMutation", &[json!(action), target.clone()])
    }

    fn allows_annotation_group_assignment(&self, group_id: &str) -> bool {
        self.check("allowsAnnotationGroupAssignment", &[json!(group_id)])
    }

    fn effective_scope(&self) -> Vec<String> {
        self.read("effectiveScope", &[])
            .and_then(|v| v.as_array().cloned())
            .map(|a| a.iter().filter_map(|s| s.as_str().map(str::to_string)).collect())
            .unwrap_or_default()
    }

    fn identity(&self) -> Value {
        self.read("identity", &[]).unwrap_or(Value::Null)
    }

    /// `fieldRights()`, as the JS security service answers; none when the
    /// bridge threw.
    fn field_rights(&self) -> Value {
        self.read("fieldRights", &[]).unwrap_or_else(|| {
            let none = json!({ "all": false, "groups": [] });
            json!({ "fill": none, "sign": none, "setGroup": none })
        })
    }

    fn current(&self) -> Value {
        self.read("current", &[]).unwrap_or(Value::Null)
    }

    fn password_prompt(&self) -> Value {
        self.read("passwordPrompt", &[]).unwrap_or_else(|| json!({ "state": "none" }))
    }

    fn unlock(&self, input: Value) -> EngineCall<Value> {
        engine_call(self.bridge.call(&self.doc, "security.unlock", None, &args_json(&[input])))
    }
}
