//! What tests watch of the two steps a write takes before it runs
//! (`vi.mock` of `pagesWrittenBy` and `readPageKeys` in upstream's
//! `sync-opt-in.test.ts`): how often each ran on this thread, and a fault
//! each can be made to give once; and how often a layer was hashed (its
//! `digest` watched in `sync-layer-file.test.ts`). Compiled only with the `call-count`
//! feature.

use std::cell::{Cell, RefCell};

thread_local! {
    static KEY_READS: Cell<u64> = const { Cell::new(0) };
    static PAGES_ASKED: Cell<u64> = const { Cell::new(0) };
    static FAIL_KEY_READ: Cell<bool> = const { Cell::new(false) };
    static NAME_NO_PAGES: Cell<bool> = const { Cell::new(false) };
    static LAYER_BYTES_HASHED: Cell<u64> = const { Cell::new(0) };
    static LAYER_FILES_HASHED: Cell<u64> = const { Cell::new(0) };
    static ASKED: RefCell<Vec<(String, Option<String>)>> = const { RefCell::new(Vec::new()) };
    static PAGES_READ: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
}

/// Zeroes both counters and disarms both faults on this thread.
pub fn reset() {
    KEY_READS.with(|n| n.set(0));
    PAGES_ASKED.with(|n| n.set(0));
    FAIL_KEY_READ.with(|f| f.set(false));
    NAME_NO_PAGES.with(|f| f.set(false));
    LAYER_BYTES_HASHED.with(|n| n.set(0));
    LAYER_FILES_HASHED.with(|n| n.set(0));
    ASKED.with(|asked| asked.borrow_mut().clear());
    PAGES_READ.with(|read| read.borrow_mut().clear());
}

/// Each write that asked which pages it writes, in order: its kind and its
/// `opId` (`pagesWrittenBy.mock.calls`).
pub fn asked() -> Vec<(String, Option<String>)> {
    ASKED.with(|asked| asked.borrow().clone())
}

/// The object number of each page whose keys were read, in order
/// (`readPageKeys.mock.calls`).
pub fn pages_read() -> Vec<u64> {
    PAGES_READ.with(|read| read.borrow().clone())
}

/// The object numbers of the pages a write of `request` reads the keys of
/// before it runs, in order: `None` for every page (`pagesWrittenBy`).
pub fn pages_written_by(request: &serde_json::Value) -> Option<Vec<u32>> {
    let kind = request["kind"].as_str().unwrap_or_default();
    match super::pages_written_by::pages_written_by(kind, request) {
        super::pages_written_by::WrittenPages::Every => None,
        super::pages_written_by::WrittenPages::Pages(pages) => {
            Some(pages.into_iter().map(|page| page.get()).collect())
        }
    }
}

/// How often a layer opened as bytes was hashed (`sha256HexOf` of the
/// layer's bytes).
pub fn layer_bytes_hashed() -> u64 {
    LAYER_BYTES_HASHED.with(Cell::get)
}

/// How often a layer opened as a file was hashed (`sha256HexOfFile`).
pub fn layer_files_hashed() -> u64 {
    LAYER_FILES_HASHED.with(Cell::get)
}

/// A layer hashed: from a file, or from its bytes.
pub(crate) fn layer_hashed(file: bool) {
    let counter = if file { &LAYER_FILES_HASHED } else { &LAYER_BYTES_HASHED };
    counter.with(|n| n.set(n.get() + 1));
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
pub(crate) fn key_read(page: u64) -> Result<(), crate::error::EngineError> {
    KEY_READS.with(|n| n.set(n.get() + 1));
    PAGES_READ.with(|read| read.borrow_mut().push(page));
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
pub(crate) fn pages_asked_names_none(kind: &str, request: &serde_json::Value) -> bool {
    PAGES_ASKED.with(|n| n.set(n.get() + 1));
    let op_id = request.get("opId").and_then(serde_json::Value::as_str).map(str::to_owned);
    ASKED.with(|asked| asked.borrow_mut().push((kind.to_owned(), op_id)));
    NAME_NO_PAGES.with(|f| f.replace(false))
}
