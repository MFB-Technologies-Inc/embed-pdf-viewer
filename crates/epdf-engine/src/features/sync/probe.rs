//! What tests watch of the two steps a write takes before it runs
//! (`vi.mock` of `pagesWrittenBy` and `readPageKeys` in upstream's
//! `sync-opt-in.test.ts`): how often each ran on this thread, and a fault
//! each can be made to give once. Compiled only with the `call-count`
//! feature.

use std::cell::Cell;

thread_local! {
    static KEY_READS: Cell<u64> = const { Cell::new(0) };
    static PAGES_ASKED: Cell<u64> = const { Cell::new(0) };
    static FAIL_KEY_READ: Cell<bool> = const { Cell::new(false) };
    static NAME_NO_PAGES: Cell<bool> = const { Cell::new(false) };
}

/// Zeroes both counters and disarms both faults on this thread.
pub fn reset() {
    KEY_READS.with(|n| n.set(0));
    PAGES_ASKED.with(|n| n.set(0));
    FAIL_KEY_READ.with(|f| f.set(false));
    NAME_NO_PAGES.with(|f| f.set(false));
}

/// How many pages' keys were read.
pub fn key_reads() -> u64 {
    KEY_READS.with(Cell::get)
}

/// How many times a write asked which pages it writes.
pub fn pages_asked() -> u64 {
    PAGES_ASKED.with(Cell::get)
}

/// The next read of a page's keys fails, as on a page the engine can't
/// read them from.
pub fn fail_next_key_read() {
    FAIL_KEY_READ.with(|f| f.set(true));
}

/// The next write names none of the pages it changes, as a write kind
/// listed wrongly would.
pub fn name_no_pages_once() {
    NAME_NO_PAGES.with(|f| f.set(true));
}

/// A read of a page's keys: counted, and refused when armed.
pub(crate) fn key_read() -> Result<(), crate::error::EngineError> {
    KEY_READS.with(|n| n.set(n.get() + 1));
    if FAIL_KEY_READ.with(|f| f.replace(false)) {
        return Err(crate::error::EngineError::with_message(
            crate::error::EngineErrorCode::Unknown,
            "the keys of this page cannot be read",
        ));
    }
    Ok(())
}

/// A write asking which pages it writes: counted; `true` when it is to
/// name none.
pub(crate) fn pages_asked_names_none() -> bool {
    PAGES_ASKED.with(|n| n.set(n.get() + 1));
    NAME_NO_PAGES.with(|f| f.replace(false))
}
