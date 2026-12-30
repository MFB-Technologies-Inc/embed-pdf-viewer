//! Flush deferred document work before reading its file.
use crate::{Error, Promise, error::plugin_error, signal::AbortSignal, store::Report};
use std::rc::Rc;

pub type SettleFlush = Rc<dyn Fn(AbortSignal) -> Result<Option<Promise<()>>, Error>>;
/// What a wrap runs inside itself: a read of the file, or a print.
pub type WrappedRun<T> = Rc<dyn Fn() -> Promise<T>>;
/// Something of the document's own that runs around a run: it gets the run
/// and returns its promise (`DownloadWrap`, `PrintWrap` in `context.ts`).
pub type Wrap<T> = Rc<dyn Fn(WrappedRun<T>) -> Result<Promise<T>, Error>>;
pub type DownloadRead = WrappedRun<serde_json::Value>;
/// `DownloadWrap`: what runs around each read of the document's file. The flag is upstream's
/// `saving`: the file still has to be saved once it is read, so what belongs after that goes in
/// [`PluginContext::after_save`](crate::plugin::PluginContext::after_save).
pub type DownloadWrap = Rc<dyn Fn(DownloadRead, bool) -> Result<Promise<serde_json::Value>, Error>>;
/// `PrintWrap`: what runs around each print of the document.
pub type PrintRun = WrappedRun<()>;
pub type PrintWrap = Wrap<()>;

/// Flush failures are reported after all flushes finish. Caller or document
/// cancellation stops waiting immediately; flushes receive the combined signal.
/// At close, `finish` waits for any writes the flushes started under the same
/// deadline: it runs after the flushes, unless a signal has fired by then.
///
/// `stop.abort()` takes no reason in `settle.ts`, so the flushes' signal
/// carries the platform's: a `DOMException` named `AbortError`.
pub fn settle(
    flushes: Vec<SettleFlush>,
    signals: Vec<AbortSignal>,
    report: Report,
    finish: Option<Rc<dyn Fn() -> Promise<()>>>,
) -> Promise<()> {
    let stop = AbortSignal::new();
    let mut listeners = Vec::new();
    for signal in signals {
        if signal.aborted() {
            stop.abort(Error::dom_abort());
        } else {
            let abort = stop.clone();
            let id = signal.on_abort(Rc::new(move |_| abort.abort(Error::dom_abort())));
            listeners.push((signal, id));
        }
    }
    let running: Vec<_> = flushes
        .into_iter()
        .map(|flush| match flush(stop.clone()) {
            Ok(Some(p)) => p,
            Ok(None) => Promise::resolved(()),
            Err(e) => Promise::rejected(e),
        })
        .collect();
    let stopped = stop.clone();
    let work = Promise::spawn(async move {
        let mut errors = Vec::new();
        for pending in running {
            if let Err(error) = pending.await {
                errors.push(error);
            }
        }
        for error in errors {
            report(&error);
        }
        if let Some(finish) = finish
            && !stopped.aborted()
        {
            finish().await?;
        }
        Ok(())
    });
    let (aborted, reject) = Promise::pending();
    let abort: Rc<dyn Fn(&Error)> = Rc::new(move |_| {
        reject.reject(plugin_error(
            "operation-cancelled",
            "documents",
            "settling was cancelled",
            None,
            None,
        ))
    });
    let registration = if stop.aborted() {
        abort(&stop.reason().unwrap());
        None
    } else {
        Some(stop.on_abort(abort))
    };
    let race = Promise::race(vec![work, aborted]);
    Promise::spawn(async move {
        let result = race.await;
        for (signal, id) in listeners {
            signal.remove(id);
        }
        if let Some(id) = registration {
            stop.remove(id);
        }
        result
    })
}

/// `runWrapped`: first registered wraps outermost, as in `context.ts`.
pub fn run_wrapped<T: Clone + 'static>(wraps: Vec<Wrap<T>>, read: WrappedRun<T>) -> Promise<T> {
    let mut run = read;
    for wrap in wraps.into_iter().rev() {
        let next = run;
        run = Rc::new(move || match wrap(next.clone()) {
            Ok(p) => p,
            Err(e) => Promise::rejected(e),
        });
    }
    run()
}

/// `readWrapped`: `read` inside every download wrap, for a save (`saving`) or as the whole of a
/// download.
pub fn read_wrapped(
    wraps: Vec<DownloadWrap>,
    read: DownloadRead,
    saving: bool,
) -> Promise<serde_json::Value> {
    let wraps = wraps
        .into_iter()
        .map(|wrap| -> Wrap<serde_json::Value> { Rc::new(move |read| wrap(read, saving)) })
        .collect();
    run_wrapped(wraps, read)
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use super::*;
    use crate::rt;

    /// `stop.abort()` with no reason (`settle.ts:28`): a flush's signal
    /// reads the platform's `AbortError`, whether the caller's signal fired
    /// before the settle or during it.
    #[test]
    fn a_flush_sees_the_platform_abort_reason() {
        for before in [true, false] {
            rt::reset();
            let seen: Rc<RefCell<Option<AbortSignal>>> = Rc::default();
            let keep = seen.clone();
            let (never, _hold) = Promise::<()>::pending();
            let flush: SettleFlush = Rc::new(move |signal| {
                *keep.borrow_mut() = Some(signal);
                Ok(Some(never.clone()))
            });
            let caller = AbortSignal::new();
            if before {
                caller.abort(Error::new("caller"));
            }
            let settled = settle(vec![flush], vec![caller.clone()], Rc::new(|_| {}), None);
            if !before {
                caller.abort(Error::new("caller"));
            }
            rt::run_until_stalled();
            let signal = seen.borrow().clone().expect("the flush ran");
            let reason = signal.reason().expect("aborted");
            assert_eq!(
                (reason.name.as_str(), reason.message.as_str()),
                ("AbortError", "This operation was aborted")
            );
            assert_eq!(settled.peek().unwrap().unwrap_err().message, "settling was cancelled");
        }
    }

    /// `if (finish && !stop.signal.aborted) await finish();` (`settle.ts:41`):
    /// the finish runs once every flush settled and their failures are
    /// reported, and the settle waits for it.
    #[test]
    fn finish_runs_after_the_flushes_and_their_reports_and_is_waited_for() {
        rt::reset();
        let log: Rc<RefCell<Vec<&'static str>>> = Rc::default();
        let (flushed, flush_done) = Promise::<()>::pending();
        let flush: SettleFlush = Rc::new(move |_| Ok(Some(flushed.clone())));
        let failing: SettleFlush = Rc::new(|_| Err(Error::new("flush failed")));
        let (finished, finish_done) = Promise::<()>::pending();
        let (finish_log, report_log) = (log.clone(), log.clone());
        let finish: Rc<dyn Fn() -> Promise<()>> = Rc::new(move || {
            finish_log.borrow_mut().push("finish");
            finished.clone()
        });
        let settled = settle(
            vec![flush, failing],
            vec![AbortSignal::new()],
            Rc::new(move |_| report_log.borrow_mut().push("report")),
            Some(finish),
        );
        rt::run_until_stalled();
        assert!(log.borrow().is_empty(), "the finish waits for every flush");
        flush_done.resolve(());
        rt::run_until_stalled();
        assert_eq!(*log.borrow(), vec!["report", "finish"]);
        assert!(!settled.is_settled(), "the settle waits for the finish");
        finish_done.resolve(());
        rt::run_until_stalled();
        assert!(settled.peek().unwrap().is_ok());
    }

    /// A finish that fails fails the settle; the kernel's close reports it.
    #[test]
    fn a_failed_finish_rejects_the_settle() {
        rt::reset();
        let finish: Rc<dyn Fn() -> Promise<()>> =
            Rc::new(|| Promise::rejected(Error::new("finish failed")));
        let settled = settle(vec![], vec![], Rc::new(|_| {}), Some(finish));
        rt::run_until_stalled();
        assert_eq!(settled.peek().unwrap().unwrap_err().message, "finish failed");
    }

    /// A deadline that fires while the flushes run leaves the finish unrun
    /// and the settle cancelled.
    #[test]
    fn a_signal_that_fires_during_the_flushes_skips_the_finish() {
        rt::reset();
        let ran = Rc::new(Cell::new(false));
        let seen = ran.clone();
        let (flushed, flush_done) = Promise::<()>::pending();
        let flush: SettleFlush = Rc::new(move |_| Ok(Some(flushed.clone())));
        let finish: Rc<dyn Fn() -> Promise<()>> = Rc::new(move || {
            seen.set(true);
            Promise::resolved(())
        });
        let deadline = AbortSignal::new();
        let settled = settle(vec![flush], vec![deadline.clone()], Rc::new(|_| {}), Some(finish));
        deadline.abort(Error::dom_abort());
        flush_done.resolve(());
        rt::run_until_stalled();
        assert!(!ran.get());
        assert_eq!(settled.peek().unwrap().unwrap_err().message, "settling was cancelled");
    }
}
