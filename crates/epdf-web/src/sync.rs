//! The viewer's annotation sync connection when the app is JavaScript
//! (`clientSync(connect)`, `serverSync(connect)` of `@embedpdf/core`).
//!
//! A connection crosses as `{"order": "client" | "server", "pin": {"$fn":
//! "js:<id>"}}` (`syncSetting` in `packages/core-wasm/src/sync.ts`). The pin
//! is one JavaScript function per connection object, so the same object
//! crosses under the same name while the kernel holds it, and the kernel's
//! settings see the same connection (`Object.is`), not a change. Called with
//! nothing, the pin answers the connection's `connect` as it reads at that
//! moment (`syncAtOpen`), wrapped so that it takes the document as
//! [`document`] describes it.
//!
//! The kernel runs the connection (`epdf_kernel::sync_connection`): it waits
//! for `connect` before the document's plugins exist, and at close for what
//! the handlers given to the view returned, then aborts and cleans up. The
//! view the app gets is the kernel's: each member is a ref, which the
//! wrapper turns back into a function.

use std::cell::RefCell;
use std::rc::Rc;

use epdf_kernel::signal::AbortSignal;
use epdf_kernel::sync_connection::{
    ClientSyncView, Connected, ServerSyncView, SyncCleanup, SyncConnect, SyncConnection,
    SyncDocument, ViewerSync,
};
use epdf_kernel::{Error, Promise, is_undefined, undefined};
use plugin_conformance::{Answer, Callback, Harness, Outcome};
use serde_json::{Value, json};

use crate::engine::{EngineBridge, on_sync_failure};

/// A connection as it crosses: its order and its pin.
fn pinned(value: &Value) -> Option<(&str, &Value)> {
    let object = value.as_object()?;
    let pin = object.get("pin")?;
    pin.get("$fn")?.as_str()?;
    match object.get("order")?.as_str()? {
        order @ ("client" | "server") => Some((order, pin)),
        _ => None,
    }
}

/// How a connection describes one document to its `connect`.
type Describe<V> = Rc<dyn Fn(&Harness, SyncDocument<V>) -> Value>;

/// The connections JavaScript has given this kernel, by pin name, so that
/// the same object is the same connection each time it crosses.
#[derive(Default)]
pub struct JsConnections {
    entries: RefCell<Vec<(String, ViewerSync)>>,
}

impl JsConnections {
    /// The connection `value` names, the one already made for its pin if
    /// there is one; `None` for a value that is no connection.
    pub fn of(&self, value: &Value, h: &Harness, bridge: &EngineBridge) -> Option<ViewerSync> {
        let (order, pin) = pinned(value)?;
        let name = pin["$fn"].as_str().unwrap_or_default().to_string();
        if let Some((_, sync)) = self.entries.borrow().iter().find(|(n, _)| *n == name) {
            return Some(sync.clone());
        }
        let sync = connection(order, h.callback(pin), h, bridge);
        self.entries.borrow_mut().push((name, sync.clone()));
        Some(sync)
    }

    /// Let go of every connection `keep` does not name, and with it of its
    /// pin. A document that opened with one keeps the `connect` it read.
    pub fn keep_only(&self, keep: &[Option<ViewerSync>]) {
        let gone: Vec<_> = self
            .entries
            .borrow_mut()
            .extract_if(.., |(_, sync)| !keep.iter().any(|kept| kept.as_ref() == Some(&*sync)))
            .collect();
        drop(gone);
    }

    /// How many connections are held, for `debug_counts`.
    pub fn count(&self) -> usize {
        self.entries.borrow().len()
    }
}

/// The connection a document's own open options name (`documents.open(source,
/// { sync: clientSync(connect) })`), made for that open alone: the kernel
/// holds it while the document is open, and its pin goes with it.
pub fn document_connection(
    value: &Value,
    h: &Harness,
    bridge: &EngineBridge,
) -> Option<ViewerSync> {
    let (order, pin) = pinned(value)?;
    Some(connection(order, h.callback(pin), h, bridge))
}

/// A `SyncConnect` that refuses: what a pin that answered no function
/// connects with.
fn refusing<V: 'static>(error: Error) -> SyncConnect<V> {
    Rc::new(move |_| Err(error.clone()))
}

/// The `connect` the pin answers now, as the kernel calls it.
fn read_connect<V: 'static>(pin: &Callback, h: &Harness, describe: Describe<V>) -> SyncConnect<V> {
    let spec = match pin.call(Vec::new()) {
        Answer::Returns(spec) if spec.get("$fn").is_some() => spec,
        Answer::Throws(error) => return refusing(error),
        _ => {
            return refusing(Error::named(
                "TypeError",
                "[core-wasm] a sync connection's connect is not a function",
            ));
        }
    };
    let connect = h.callback(&spec);
    let h = h.clone();
    Rc::new(move |doc: SyncDocument<V>| connected(&h, connect.call(vec![describe(&h, doc)])))
}

/// The connection of `order` whose pin is `pin`. Each open reads its
/// `connect` afresh, as a connection of `createSyncFollower` does.
fn connection(order: &str, pin: Callback, h: &Harness, bridge: &EngineBridge) -> ViewerSync {
    let h = h.clone();
    if order == "client" {
        let describe: Describe<ClientSyncView> =
            Rc::new(|h, doc| document(h, doc.id, &doc.signal, client_view(h, &doc.sync)));
        ViewerSync::ClientConnection(SyncConnection::following(move || {
            read_connect(&pin, &h, describe.clone())
        }))
    } else {
        let bridge = bridge.clone();
        let describe: Describe<ServerSyncView> = Rc::new(move |h, doc| {
            document(h, doc.id, &doc.signal, server_view(h, &bridge, &doc.sync))
        });
        ViewerSync::ServerConnection(SyncConnection::following(move || {
            read_connect(&pin, &h, describe.clone())
        }))
    }
}

/// What `connect` answered: a cleanup, nothing, or a promise of either. The
/// wrapper has refused anything else already (`A sync connection must return
/// a cleanup function or nothing`), so here what is no function is nothing.
fn connected(h: &Harness, answer: Answer) -> Result<Connected, Error> {
    match answer {
        Answer::Returns(value) => Ok(Connected::Now(cleanup_of(h, &value))),
        Answer::Throws(error) => Err(error),
        Answer::Promise(promise) => {
            let h = h.clone();
            Ok(Connected::Later(promise.map(move |value| Ok(cleanup_of(&h, &value)))))
        }
    }
}

fn cleanup_of(h: &Harness, value: &Value) -> Option<SyncCleanup> {
    value.get("$fn")?;
    let cleanup = h.callback(value);
    Some(Rc::new(move || unit(cleanup.call(Vec::new()))))
}

/// An app function's answer as the kernel's handlers give it: a throw, a
/// promise to wait for, or nothing.
fn unit(answer: Answer) -> Result<Option<Promise<()>>, Error> {
    match answer {
        Answer::Returns(_) => Ok(None),
        Answer::Throws(error) => Err(error),
        Answer::Promise(promise) => Ok(Some(promise.map(|_| Ok(())))),
    }
}

/// The `$fn` a ref was called with first, as a callback.
fn callback_arg(h: &Harness, args: &[Value]) -> Option<Callback> {
    args.first().filter(|spec| spec.get("$fn").is_some()).map(|spec| h.callback(spec))
}

fn first(args: &[Value]) -> Value {
    args.first().cloned().unwrap_or_else(undefined)
}

/// `apply(change, options)`'s options: left out when the caller gave none.
fn second(args: &[Value]) -> Option<Value> {
    args.get(1).filter(|options| !is_undefined(options)).cloned()
}

/// A stop function the app calls, as a ref.
fn stop_ref(h: &Harness, stop: epdf_kernel::Unsubscribe) -> Value {
    h.register_fn(Rc::new(move |_| {
        stop.call();
        Outcome::undefined()
    }))
}

/// A subscription's answer: the stop as a ref, or the engine's refusal.
fn subscribed(h: &Harness, result: Result<epdf_kernel::Unsubscribe, Error>) -> Outcome {
    match result {
        Ok(stop) => Outcome::Returned(stop_ref(h, stop)),
        Err(error) => Outcome::Threw(error),
    }
}

/// The document `connect` is given: `{id, aborted, onAbort, sync}`. The
/// wrapper makes the `AbortSignal` from `aborted` and `onAbort`, which calls
/// the function it is given once the connection's signal aborts.
fn document(h: &Harness, id: String, signal: &AbortSignal, sync: Value) -> Value {
    let aborted = signal.aborted();
    let signal = signal.clone();
    let harness = h.clone();
    let on_abort = h.register_fn(Rc::new(move |args: Vec<Value>| {
        let Some(listener) = callback_arg(&harness, &args) else {
            return Outcome::undefined();
        };
        if signal.aborted() {
            let _ = listener.call(Vec::new());
        } else {
            signal.on_abort(Rc::new(move |_| {
                let _ = listener.call(Vec::new());
            }));
        }
        Outcome::undefined()
    }));
    json!({ "id": id, "aborted": aborted, "onAbort": on_abort, "sync": sync })
}

/// The view's members both orders share: `snapshot`, `keyOf`, `refOf`,
/// `apply`, each the engine's own.
macro_rules! shared_members {
    ($h:expr, $view:expr) => {{
        let h: &Harness = $h;
        let (a, b, c, d) = ($view.clone(), $view.clone(), $view.clone(), $view.clone());
        json!({
            "snapshot": h.register_fn(Rc::new(move |_| Outcome::Promise(a.snapshot()))),
            "keyOf": h.register_fn(Rc::new(move |args| Outcome::Promise(b.key_of(first(&args))))),
            "refOf": h.register_fn(Rc::new(move |args| Outcome::Promise(c.ref_of(first(&args))))),
            "apply": h.register_fn(Rc::new(move |args| {
                Outcome::Promise(d.apply(first(&args), second(&args)))
            })),
        })
    }};
}

/// `ClientDocumentSync` of a connection, as refs.
fn client_view(h: &Harness, view: &ClientSyncView) -> Value {
    let mut members = shared_members!(h, view);
    let (harness, view) = (h.clone(), view.clone());
    members["order"] = json!("client");
    members["onChange"] = h.register_fn(Rc::new(move |args| {
        let Some(handler) = callback_arg(&harness, &args) else {
            return Outcome::Threw(Error::named("TypeError", "onChange needs a function"));
        };
        let handler = Rc::new(move |change: &Value| unit(handler.call(vec![change.clone()])));
        subscribed(&harness, view.on_change(handler))
    }));
    members
}

/// `ServerDocumentSync` of a connection, as refs. `recovery` answers the
/// readable members of the engine's, or `null`; the wrapper makes the object.
fn server_view(h: &Harness, bridge: &EngineBridge, view: &ServerSyncView) -> Value {
    let mut members = shared_members!(h, view);
    members["order"] = json!("server");
    let ref_with = |f: Rc<dyn Fn(Vec<Value>) -> Outcome>| h.register_fn(f);
    let (harness, v) = (h.clone(), view.clone());
    members["onPending"] = ref_with(Rc::new(move |args| {
        let Some(handler) = callback_arg(&harness, &args) else {
            return Outcome::Threw(Error::named("TypeError", "onPending needs a function"));
        };
        let handler = Rc::new(move || unit(handler.call(Vec::new())));
        subscribed(&harness, v.on_pending(handler))
    }));
    let v = view.clone();
    members["pending"] = ref_with(Rc::new(move |_| Outcome::Promise(v.pending())));
    let v = view.clone();
    members["answer"] = ref_with(Rc::new(move |args| Outcome::Promise(v.answer(first(&args)))));
    let v = view.clone();
    members["recovery"] = ref_with(Rc::new(move |_| Outcome::Returned(v.recovery())));
    let v = view.clone();
    members["retry"] = ref_with(Rc::new(move |_| {
        Outcome::Promise(v.document().call("sync.recovery.retry", None, Vec::new()))
    }));
    let v = view.clone();
    members["downloadCopy"] = ref_with(Rc::new(move |_| {
        Outcome::Promise(v.document().call("sync.recovery.downloadCopy", None, Vec::new()))
    }));
    let (harness, v, bridge) = (h.clone(), view.clone(), bridge.clone());
    members["onFailure"] = ref_with(Rc::new(move |args| {
        let Some(handler) = callback_arg(&harness, &args) else {
            return Outcome::Threw(Error::named("TypeError", "onFailure needs a function"));
        };
        let listener = Rc::new(move |outcome: &str| {
            let _ = handler.call(vec![json!(outcome)]);
        });
        subscribed(&harness, on_sync_failure(&bridge, &v.document().id(), listener))
    }));
    members
}
