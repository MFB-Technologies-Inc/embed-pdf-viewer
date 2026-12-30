//! The per-document line a storage-backed document's calls wait in
//! (`jobOrder.ts`'s `waitsForReads`, as `WorkerQueue` keeps it for a
//! document with a writer). The worker answers in the order it is sent, so
//! the line only decides when a call is sent:
//!
//! - a mutation (and the restore and the unlock check) waits for every call
//!   of its document sent before it, and every later call of the document
//!   waits for it, until its checkpoint is stored, its caller has its
//!   answer and the line hears it [`finish`]ed;
//! - a close waits for every call sent before it;
//! - a read goes when no mutation of its document is out.
//!
//! A document without storage has no line: its calls go to the worker as
//! they are asked for. Preparing a signing opens a [`brief`](open_brief_line)
//! one, which only a prepare and the cancel that gives its signing back hold
//! (`native_engine`'s `GiveBack`). Calls join it while one of those is out
//! or waits, and it ends when the calls that joined are done.

use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};

use epdf_engine::cancel::CancelToken;

/// A call waiting for its turn: `send` sends it, answering whether it went
/// (a call aborted or refused while it waited does not).
struct Parked {
    id: u64,
    barrier: bool,
    /// Its caller stopped waiting: it leaves the line without holding
    /// anything back.
    cancel: CancelToken,
    send: Box<dyn FnOnce() -> bool>,
}

#[derive(Default)]
struct Line {
    /// Sent and not finished: each call's id, and whether it holds the
    /// line.
    out: Vec<(u64, bool)>,
    parked: VecDeque<Parked>,
    /// Opened for a prepare on a document without storage.
    brief: bool,
}

thread_local! {
    static LINES: RefCell<HashMap<String, Line>> = RefCell::new(HashMap::new());
}

/// Whether a call of `doc` asked for now goes in its line. A brief line
/// nothing holds takes no more: the worker answers in the order it is sent.
pub(crate) fn lined(doc: &str) -> bool {
    LINES.with(|lines| {
        lines.borrow().get(doc).is_some_and(|line| {
            !line.brief || !line.parked.is_empty() || line.out.iter().any(|(_, barrier)| *barrier)
        })
    })
}

/// Whether `doc`'s line is a brief one.
pub(crate) fn is_brief(doc: &str) -> bool {
    LINES.with(|lines| lines.borrow().get(doc).is_some_and(|line| line.brief))
}

/// `doc`'s calls wait in a line from now on.
pub(crate) fn open_line(doc: &str) {
    LINES.with(|lines| {
        lines.borrow_mut().entry(doc.to_owned()).or_default().brief = false;
    });
}

/// `doc` has a line for the prepare about to be sent: its own, or a brief
/// one.
pub(crate) fn open_brief_line(doc: &str) {
    LINES.with(|lines| {
        let brief = || Line { brief: true, ..Line::default() };
        lines.borrow_mut().entry(doc.to_owned()).or_insert_with(brief);
    });
}

/// `doc`'s calls stop waiting once none waits or is out.
pub(crate) fn close_line(doc: &str) {
    LINES.with(|lines| {
        let mut lines = lines.borrow_mut();
        if lines.get(doc).is_some_and(|line| line.out.is_empty() && line.parked.is_empty()) {
            lines.remove(doc);
        }
    });
}

/// Put call `id` of `doc` in line; it is sent now if its turn has come.
/// `barrier` holds the line as a mutation does; a close passes `barrier`
/// too, since it waits for everything before it.
pub(crate) fn enqueue(
    doc: &str,
    id: u64,
    barrier: bool,
    cancel: CancelToken,
    send: Box<dyn FnOnce() -> bool>,
) {
    LINES.with(|lines| {
        let mut lines = lines.borrow_mut();
        let line = lines.entry(doc.to_owned()).or_default();
        line.parked.push_back(Parked { id, barrier, cancel, send });
    });
    pump(doc);
}

/// Call `id` of `doc` was sent outside the line (the restore an open or
/// unlock inserts ahead of what waits), holding it until it finishes.
pub(crate) fn sent_ahead(doc: &str, id: u64) {
    LINES.with(|lines| {
        if let Some(line) = lines.borrow_mut().get_mut(doc) {
            line.out.push((id, true));
        }
    });
}

/// Call `id` of `doc` is done: what waited for it may go.
pub(crate) fn finish(doc: &str, id: u64) {
    let known = LINES.with(|lines| {
        let mut lines = lines.borrow_mut();
        let Some(line) = lines.get_mut(doc) else { return false };
        line.out.retain(|(each, _)| *each != id);
        true
    });
    if known {
        pump(doc);
    }
}

/// Every call of `doc` still waiting, taken out of line: for a shutdown,
/// which refuses them.
pub(crate) fn take_parked(doc: &str) -> Vec<u64> {
    LINES.with(|lines| {
        let mut lines = lines.borrow_mut();
        let Some(line) = lines.get_mut(doc) else { return Vec::new() };
        std::mem::take(&mut line.parked).into_iter().map(|parked| parked.id).collect()
    })
}

/// The calls of `doc` sent and not finished.
pub(crate) fn out(doc: &str) -> Vec<u64> {
    LINES.with(|lines| {
        lines
            .borrow()
            .get(doc)
            .map_or_else(Vec::new, |line| line.out.iter().map(|(id, _)| *id).collect())
    })
}

/// Every document with a line.
pub(crate) fn documents() -> Vec<String> {
    LINES.with(|lines| lines.borrow().keys().cloned().collect())
}

/// Send what may go now, in line order. A call whose caller stopped
/// waiting leaves first, wherever it waits (`onAbort` of a job not sent).
fn pump(doc: &str) {
    loop {
        let gone: Vec<Parked> = LINES.with(|lines| {
            let mut lines = lines.borrow_mut();
            let Some(line) = lines.get_mut(doc) else { return Vec::new() };
            let (gone, kept): (Vec<Parked>, Vec<Parked>) =
                std::mem::take(&mut line.parked).into_iter().partition(|p| p.cancel.is_cancelled());
            line.parked = kept.into();
            gone
        });
        for parked in gone {
            (parked.send)();
        }
        let next = LINES.with(|lines| {
            let mut lines = lines.borrow_mut();
            let line = lines.get_mut(doc)?;
            let front = line.parked.front()?;
            let held = line.out.iter().any(|(_, barrier)| *barrier);
            if held || (front.barrier && !line.out.is_empty()) {
                return None;
            }
            line.parked.pop_front()
        });
        let Some(parked) = next else { return };
        // Sent outside the borrow: sending can refuse it, which settles its
        // caller, and nothing it runs may find the line borrowed.
        if (parked.send)() {
            LINES.with(|lines| {
                if let Some(line) = lines.borrow_mut().get_mut(doc) {
                    line.out.push((parked.id, parked.barrier));
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::rc::Rc;

    fn sender(log: &Rc<RefCell<Vec<u64>>>, id: u64) -> Box<dyn FnOnce() -> bool> {
        let log = log.clone();
        Box::new(move || {
            log.borrow_mut().push(id);
            true
        })
    }

    #[test]
    fn a_mutation_waits_for_reads_before_it_and_holds_back_what_follows() {
        let doc = "gate-order";
        open_line(doc);
        let log = Rc::new(RefCell::new(Vec::new()));
        let never = CancelToken::never;
        enqueue(doc, 1, false, never(), sender(&log, 1));
        enqueue(doc, 2, false, never(), sender(&log, 2));
        enqueue(doc, 3, true, never(), sender(&log, 3));
        enqueue(doc, 4, false, never(), sender(&log, 4));
        assert_eq!(*log.borrow(), [1, 2]);
        finish(doc, 1);
        assert_eq!(*log.borrow(), [1, 2]);
        finish(doc, 2);
        assert_eq!(*log.borrow(), [1, 2, 3]);
        finish(doc, 3);
        assert_eq!(*log.borrow(), [1, 2, 3, 4]);
        finish(doc, 4);
        close_line(doc);
        assert!(!lined(doc));
    }

    #[test]
    fn a_brief_line_takes_calls_only_while_something_holds_it() {
        let doc = "gate-brief";
        open_brief_line(doc);
        let log = Rc::new(RefCell::new(Vec::new()));
        let never = CancelToken::never;
        enqueue(doc, 1, true, never(), sender(&log, 1));
        assert!(lined(doc));
        enqueue(doc, 2, false, never(), sender(&log, 2));
        // The cancel that gives the signing back goes ahead of what waits.
        sent_ahead(doc, 3);
        finish(doc, 1);
        assert_eq!(*log.borrow(), [1]);
        assert!(lined(doc));
        finish(doc, 3);
        assert_eq!(*log.borrow(), [1, 2]);
        // Call 2 is still out, and a call asked for now goes past the line.
        assert!(is_brief(doc) && !lined(doc));
        finish(doc, 2);
        close_line(doc);
        assert!(!is_brief(doc));
    }

    #[test]
    fn a_call_refused_as_it_is_sent_holds_nothing_back() {
        let doc = "gate-refused";
        open_line(doc);
        let log = Rc::new(RefCell::new(Vec::new()));
        enqueue(doc, 1, true, CancelToken::never(), Box::new(|| false));
        enqueue(doc, 2, false, CancelToken::never(), sender(&log, 2));
        assert_eq!(*log.borrow(), [2]);
        finish(doc, 2);
        close_line(doc);
    }
}
