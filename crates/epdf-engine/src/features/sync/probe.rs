//! What tests watch of the two steps a write takes before it runs
//! (`vi.mock` of `pagesWrittenBy` and `readPageKeys` in upstream's
//! `sync-opt-in.test.ts`): how often each ran on this thread, and a fault
//! each can be made to give once; and how often a layer was hashed (its
//! `digest` watched in `sync-layer-file.test.ts`); how often a page's
//! annotations were listed (`RawAnnotationReader.listOne` spied on in
//! `sync-refusal.test.ts` and `sync-remote-reads.test.ts`); and the size the
//! submissions retain, made to answer once (`SyncSubmissions.retain`
//! mocked in `sync-refusal.test.ts`); and what each restore answered before
//! its commit (`SyncTracker.prototype.restore` spied on in
//! `sync-restore.test.ts`). Compiled only with the `call-count` feature.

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
    static PAGE_LISTS: Cell<u64> = const { Cell::new(0) };
    static RETAIN_ONCE: Cell<Option<u64>> = const { Cell::new(None) };
    static RESTORES: RefCell<Vec<bool>> = const { RefCell::new(Vec::new()) };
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
    PAGE_LISTS.with(|n| n.set(0));
    RETAIN_ONCE.with(|once| once.set(None));
    RESTORES.with(|restores| restores.borrow_mut().clear());
}

/// Whether each restore on this thread wrote the PDF, as it answered
/// before its commit (`restore.apply(this, args)`), in order.
pub fn restores() -> Vec<bool> {
    RESTORES.with(|restores| restores.borrow().clone())
}

/// A restore's answer, before its commit: whether it wrote.
pub(crate) fn restored(changed: bool) {
    RESTORES.with(|restores| restores.borrow_mut().push(changed));
}

/// How many times a page's annotations were listed whole
/// (`RawAnnotationReader.listOne.mock.calls.length`).
pub fn page_lists() -> u64 {
    PAGE_LISTS.with(Cell::get)
}

/// What a server refusal of one key would put back, as a test sees it
/// (`SyncOriginal`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldOriginal {
    /// The file's own dictionary is kept.
    pub file: bool,
    /// The page entry a delete removed, as captured; `None` when no delete
    /// removed it.
    pub removed: Option<Vec<u8>>,
    /// Which order of the page the delete shares, by identity: two deletes
    /// of one page share one.
    pub positions: Option<usize>,
}

impl HeldOriginal {
    pub(crate) fn of(original: &super::original::SyncOriginal) -> Self {
        Self {
            file: original.file.is_some(),
            removed: original.removed.as_ref().map(|removed| removed.capture.clone()),
            positions: original
                .removed
                .as_ref()
                .map(|removed| std::rc::Rc::as_ptr(&removed.positions) as usize),
        }
    }
}

/// A page's annotations listed whole: counted.
pub(crate) fn page_listed() {
    PAGE_LISTS.with(|n| n.set(n.get() + 1));
}

/// The next time the submissions count what they retain, they answer
/// `bytes` (`vi.spyOn(SyncSubmissions.prototype, 'retain')
/// .mockReturnValueOnce(bytes)`). The ids they name are still kept.
pub fn retain_answers_once(bytes: u64) {
    RETAIN_ONCE.with(|once| once.set(Some(bytes)));
}

/// What the submissions retain, unless a test armed another answer.
pub(crate) fn retained(bytes: u64) -> u64 {
    RETAIN_ONCE.with(|once| once.take()).unwrap_or(bytes)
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
