//! Race a call against the caller's signal, the plugin instance's lifetime,
//! or both (`cancellable.ts`). Caller cancellation is distinct from an
//! instance being closed: the first rejects `operation-cancelled`, the
//! second `instance-closed`.
use crate::{
    Promise,
    error::{Error, plugin_error, to_plugin_error},
    rt::{self, Resolver},
    signal::AbortSignal,
};
use serde_json::Value;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// `ctx.cancellable(signal, task)`: race an engine call against the caller's
/// signal. See [`race`].
pub fn cancellable<T: Clone + 'static>(
    capability: &str,
    signal: Option<AbortSignal>,
    task: Promise<T>,
) -> Promise<T> {
    race(capability, signal, task, None)
}

/// One race: what it waits for and whom it listens to, until it is over.
struct Race<T> {
    /// Once it stopped or its task settled, the race is over: a second stop,
    /// such as the caller's cancel right after the close in one turn, would
    /// abort the task twice.
    over: Cell<bool>,
    resolver: Resolver<T>,
    abort: Option<Rc<dyn Fn(Option<Value>)>>,
    capability: String,
    signal: Option<AbortSignal>,
    lifetime: Option<AbortSignal>,
    /// The listeners on `signal` and `lifetime`, removed when it is over.
    listening: RefCell<(Option<u64>, Option<u64>)>,
}

impl<T: Clone + 'static> Race<T> {
    fn detach(&self) {
        self.over.set(true);
        let (on_cancel, on_close) = self.listening.take();
        if let (Some(signal), Some(id)) = (&self.signal, on_cancel) {
            signal.remove(id);
        }
        if let (Some(lifetime), Some(id)) = (&self.lifetime, on_close) {
            lifetime.remove(id);
        }
    }

    fn stop(&self, reason: Option<Value>, error: Error) {
        if self.over.get() {
            return;
        }
        self.detach();
        if let Some(abort) = &self.abort {
            abort(reason);
        }
        self.resolver.reject(error);
    }

    fn cancelled(&self, reason: Option<Value>) -> Error {
        plugin_error("operation-cancelled", &self.capability, "operation cancelled", reason, None)
    }

    fn on_cancel(&self) {
        let reason = self.signal.as_ref().and_then(AbortSignal::reason_value);
        self.stop(reason.clone(), self.cancelled(reason));
    }

    fn on_close(&self) {
        let reason = self.lifetime.as_ref().and_then(AbortSignal::reason_value);
        let error = plugin_error(
            "instance-closed",
            &self.capability,
            "the instance closed during the call",
            reason.clone(),
            None,
        );
        self.stop(reason, error);
    }
}

/// `cancellable(capability, signal, task, lifetime)`: race `task` against
/// the caller's `signal`, the instance's `lifetime`, or both.
/// `ctx.cancellable` gives the caller's signal, `ctx.whileOpen` the
/// lifetime. When the caller's signal fires, the task is aborted, so the
/// worker or the server stops working on it, and the returned promise
/// rejects `operation-cancelled` at once instead of waiting for the engine
/// to notice. When the lifetime ends, the same happens with
/// `instance-closed`. A signal that fires after the task settled changes
/// nothing.
///
/// The returned promise carries an `abort` member too, which stops it the
/// way a cancel does. So one race nested in another,
/// `cancellable(signal, while_open(task))`, passes a cancel through: the
/// inner race lets go of the lifetime then, instead of listening to it
/// until the task settles, and the task is aborted if it can be.
pub fn race<T: Clone + 'static>(
    capability: &str,
    signal: Option<AbortSignal>,
    task: Promise<T>,
    lifetime: Option<AbortSignal>,
) -> Promise<T> {
    if signal.is_none() && lifetime.is_none() {
        return task;
    }
    let (result, resolver) = Promise::pending();
    let race = Rc::new(Race {
        over: Cell::new(false),
        resolver,
        abort: task.abort_handle(),
        capability: capability.to_string(),
        signal,
        lifetime,
        listening: RefCell::new((None, None)),
    });
    if race.lifetime.as_ref().is_some_and(AbortSignal::aborted) {
        race.on_close();
    } else if race.signal.as_ref().is_some_and(AbortSignal::aborted) {
        race.on_cancel();
    } else {
        let on_cancel = race.signal.as_ref().map(|signal| {
            let race = race.clone();
            signal.on_abort(Rc::new(move |_| race.on_cancel()))
        });
        let on_close = race.lifetime.as_ref().map(|lifetime| {
            let race = race.clone();
            lifetime.on_abort(Rc::new(move |_| race.on_close()))
        });
        *race.listening.borrow_mut() = (on_cancel, on_close);
    }
    // Listened to even after a stop: settling a settled promise changes
    // nothing, and the call's late rejection is then never left unhandled.
    let settling = race.clone();
    rt::spawn(async move {
        let answer = task.reaction().await;
        settling.detach();
        let capability = settling.capability.clone();
        settling.resolver.settle(answer.map_err(|e| to_plugin_error(&capability, &e)));
    });
    // Held weakly: the promise keeps its abort until it settles, and the
    // race holds the promise's resolver.
    let weak = Rc::downgrade(&race);
    result.with_abort_member(move |reason| {
        if let Some(race) = weak.upgrade() {
            let error = race.cancelled(reason.clone());
            race.stop(reason, error);
        }
    })
}
