//! Offline storage of a server-ordered document through the native engine
//! (`sync-storage.test.ts`, the `V:` rows of map-engine §4.2): every write
//! is stored before its caller, its events or a sender hear of it, a
//! failed store is retried with the exact batch, and the reopen restores
//! what storage holds before the first read.

mod common;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use common::kernel::{Kernel, code, hello_world, outcome, reason, same_json};
use common::memory_storage::{Store, gate};
use epdf_kernel::engine::{CallFacts, DocumentHandle, Engine};
use epdf_kernel::types::DocStatus;
use epdf_kernel::{KernelOptions, OpenOptions, OpenSource, Promise, Unsubscribe};
use epdf_viewer_host::host_table::HostTable;
use epdf_viewer_host::native_engine::{NativeEngine, intercept_replies, sync_recovery};
use epdf_viewer_host::sync_storage::{
    FailureOutcome, RecoveryState, StorageDecision, StorageTimeouts, SyncRecovery, register_storage,
};
use serde_json::{Value, json};

/// `square`.
fn square() -> Value {
    json!({ "subtype": "square", "box": { "x": 12, "y": 34, "width": 60, "height": 40 },
            "contents": "local" })
}

/// `accept(entry)`: the server takes the submission as it is.
fn accept(entry: &Value) -> Value {
    json!({
        "format": "embedpdf/sync-answer", "version": 1,
        "base": entry["change"]["base"], "submissionId": entry["submissionId"],
        "records": entry["change"]["records"], "none": [], "resources": {},
    })
}

fn deadlines(storage: f64, worker: f64, retry: f64) -> StorageTimeouts {
    StorageTimeouts {
        storage_timeout_ms: storage,
        worker_timeout_ms: worker,
        retry_decision_timeout_ms: retry,
    }
}

/// `device(...)`: one engine, its store, and document `a` opened with it.
struct Device {
    k: Kernel,
    engine: Rc<NativeEngine>,
    store: Rc<Store>,
    doc: Rc<dyn DocumentHandle>,
    page: u32,
}

fn device(timeouts: StorageTimeouts) -> Device {
    let k = Kernel::new();
    let engine = k.engine(json!({ "userId": "ann" }), Some(vec!["*".into()]));
    let store = Store::new().with_timeouts(timeouts);
    let doc = k.wait(&open_stored(&k, &engine, &store));
    let pages = k.wait(&doc.call("pages.list", None, vec![]));
    let page = pages["pages"][0]["ref"]["objectNumber"].as_u64().unwrap() as u32;
    Device { k, engine, store, doc, page }
}

fn open_stored(
    k: &Kernel,
    engine: &NativeEngine,
    store: &Rc<Store>,
) -> Promise<Rc<dyn DocumentHandle>> {
    let options = json!({ "sync": "server", "scope": ["*"],
                          "syncStorage": register_storage(store.storage()) });
    k.open(engine, hello_world(), options)
}

impl Device {
    fn reopen(&self) -> Rc<dyn DocumentHandle> {
        self.k.wait(&open_stored(&self.k, &self.engine, &self.store))
    }

    /// `open(id)`: the same file, server-ordered, with no storage.
    fn open(&self) -> Rc<dyn DocumentHandle> {
        let options = json!({ "sync": "server", "scope": ["*"] });
        self.k.wait(&self.k.open(&self.engine, hello_world(), options))
    }

    fn create(&self, doc: &Rc<dyn DocumentHandle>) -> Promise<Value> {
        self.create_with(doc, json!({}))
    }

    fn create_with(&self, doc: &Rc<dyn DocumentHandle>, options: Value) -> Promise<Value> {
        doc.call("page.annotations.create", Some(self.page), vec![square(), options])
    }

    fn pending(&self, doc: &Rc<dyn DocumentHandle>) -> Vec<Value> {
        let pending = self.k.wait(&doc.call("sync.pending", None, vec![]));
        pending.as_array().cloned().unwrap_or_default()
    }

    fn listed(&self, doc: &Rc<dyn DocumentHandle>) -> usize {
        let listed = self.k.wait(&doc.call("page.annotations.list", Some(self.page), vec![]));
        listed["annotations"].as_array().map_or(0, Vec::len)
    }

    fn writer(&self) -> SyncRecovery {
        sync_recovery(&self.doc.id()).expect("a storage-backed document")
    }

    fn answer(&self, doc: &Rc<dyn DocumentHandle>, answer: Value) -> Value {
        self.k.wait(&doc.call("sync.answer", None, vec![answer]))
    }
}

/// A counter and the subscription that bumps it.
fn sender(doc: &Rc<dyn DocumentHandle>) -> (Rc<Cell<usize>>, Unsubscribe) {
    let count = Rc::new(Cell::new(0));
    let bump = count.clone();
    let off = doc.on_sync_pending(Rc::new(move || bump.set(bump.get() + 1))).unwrap();
    (count, off)
}

fn events(doc: &Rc<dyn DocumentHandle>) -> (Rc<Cell<usize>>, Unsubscribe) {
    let count = Rc::new(Cell::new(0));
    let bump = count.clone();
    let off = doc.subscribe(Rc::new(move |_| bump.set(bump.get() + 1)));
    (count, off)
}

/// Whether `promise` has settled.
fn settled<T: Clone + 'static>(promise: &Promise<T>) -> bool {
    promise.peek().is_some()
}

fn assert_recovery_required(error: &epdf_kernel::Error, expected: Option<&str>) {
    assert_eq!(code(error), "Conflict", "{error:?}");
    assert_eq!(reason(error).as_deref(), Some("recovery-required"), "{error:?}");
    if let Some(expected) = expected {
        assert_eq!(outcome(error).as_deref(), Some(expected), "{error:?}");
    }
}

#[test]
fn a_stale_commit_leaves_the_document_as_it_was_and_moves_recovery_to_retrying() {
    // Review Focus 2: a stale answer drops the batch, so nothing is left to
    // retry, and the write is refused before anyone hears of it.
    let d = device(StorageTimeouts::default());
    let (sent, _off) = sender(&d.doc);
    let (seen, _events) = events(&d.doc);
    let writer = d.writer();
    d.store.answer_once(StorageDecision::Stale);
    let writing = d.create(&d.doc);
    d.k.run();
    let error = d.k.refusal(&writing);
    assert_recovery_required(&error, Some("stale"));
    assert_eq!(writer.state(), RecoveryState::Reopen);
    assert!(!writer.can_retry());
    assert!(!writer.can_download_copy());
    assert_eq!(sent.get(), 0);
    assert_eq!(seen.get(), 0);
    assert_eq!(d.store.rows.borrow().pending.len(), 0);
    // A retry would rewrite a slot another writer holds.
    let retry = writer.retry();
    assert_eq!(reason(&d.k.refusal(&retry)).as_deref(), Some("no-storage-retry"));
    let error = d.k.refusal(&d.doc.call("pages.list", None, vec![]));
    assert_recovery_required(&error, Some("stale"));
}

#[test]
fn a_storage_timeout_fails_the_write_and_retry_stores_the_same_batch() {
    // Review Focus 2: a commit that does not answer in time is `unknown`;
    // the automatic retry times out too, and the user's retry stores the
    // very batch the first attempt sent.
    let d = device(deadlines(40.0, 120_000.0, 300_000.0));
    let writer = d.writer();
    let (failed, notice) = gate();
    let heard = Rc::new(RefCell::new(Vec::new()));
    let told = heard.clone();
    let notice = RefCell::new(Some(notice));
    let _off = writer.on_failure(Rc::new(move |outcome| {
        told.borrow_mut().push(outcome);
        if let Some(notice) = notice.borrow_mut().take() {
            notice.resolve(());
        }
    }));
    d.store.hang_once();
    d.store.hang_once();
    let writing = d.create(&d.doc);
    d.k.until(|| d.store.attempts.borrow().len() == 1);
    d.k.advance(40.0);
    assert_eq!(writer.state(), RecoveryState::Retrying);
    d.k.until(|| d.store.attempts.borrow().len() == 2);
    d.k.advance(40.0);
    d.k.wait(&failed);
    assert_eq!(*heard.borrow(), [FailureOutcome::Unknown]);
    assert_eq!(writer.state(), RecoveryState::Failed);
    assert!(writer.can_retry());
    assert!(!settled(&writing));
    d.k.wait(&writer.retry());
    let created = d.k.wait(&writing);
    assert!(created["annotation"]["ref"].is_object(), "{created}");
    assert_eq!(writer.state(), RecoveryState::Active);
    let attempts = d.store.attempts.borrow();
    assert_eq!(attempts.len(), 3);
    assert!(attempts.iter().all(|attempt| *attempt == attempts[0]));
    assert_eq!(d.store.rows.borrow().pending.len(), 1);
}

#[test]
fn a_reopen_restores_the_checkpoint_before_the_first_read() {
    // Review Focus 2: the reopen's first read already sees the stored
    // annotation and submission; nothing was written to the file.
    let d = device(StorageTimeouts::default());
    d.k.wait(&d.create(&d.doc));
    let pending = d.pending(&d.doc);
    assert_eq!(pending.len(), 1);
    d.k.wait(&d.doc.call("close", None, vec![]));
    assert_eq!(d.writer().state(), RecoveryState::Closed);
    let again = d.reopen();
    assert_eq!(d.listed(&again), 1);
    assert_eq!(d.pending(&again), pending);
    let recovery = sync_recovery(&again.id()).unwrap();
    assert_eq!(recovery.state(), RecoveryState::Active);
    // The reopen claimed the slot with a new owner, expecting what it read.
    let claims = d.store.claims.borrow();
    assert_eq!(claims.len(), 2);
    assert_ne!(claims[0].owner, claims[1].owner);
    assert_eq!(claims[1].expected, Some(d.store.attempts.borrow()[0].generation.clone()));
}

/// `documents.open()` of a kernel, with `store` as the document's storage.
fn open_in(kernel: &epdf_kernel::Kernel, store: &Rc<Store>, id: Option<&str>) -> Promise<Value> {
    let mut input = json!({ "$host": HostTable::put(hello_world()) });
    if let Some(id) = id {
        input["id"] = id.into();
    }
    let options = json!({ "sync": "server", "scope": ["*"],
                          "syncStorage": register_storage(store.storage()) });
    kernel.documents().open(OpenSource::Input(input), OpenOptions::from_json(&options))
}

#[test]
fn a_document_opened_again_under_a_closing_id_waits_for_the_slot() {
    // The kernel gives the new document its tab at once, and asks the engine
    // for it only when the close has stored the last write and released the
    // slot (`waitForClose`, `packages/core/main/src/kernel.ts`).
    let k = Kernel::new();
    let engine = k.engine(json!({ "userId": "ann" }), Some(vec!["*".into()]));
    let store = Store::new();
    let options = KernelOptions {
        report: Some(Rc::new(|error| panic!("unexpected report: {error}"))),
        ..KernelOptions::default()
    };
    let kernel = epdf_kernel::Kernel::new(engine, vec![], options).unwrap();
    let documents = kernel.documents();
    let opened = k.wait(&open_in(&kernel, &store, None));
    let id = opened["document"]["id"].as_str().unwrap().to_owned();
    let handle = kernel.document_handle(&id).unwrap();
    let pages = k.wait(&handle.call("pages.list", None, vec![]));
    let page = pages["pages"][0]["ref"]["objectNumber"].as_u64().unwrap() as u32;
    let (started, store_it) = store.block();
    let writing = handle.call("page.annotations.create", Some(page), vec![square(), json!({})]);
    k.wait(&started);
    let released_before_acquire = Rc::new(Cell::new(None));
    let (seen, slot) = (released_before_acquire.clone(), Rc::downgrade(&store));
    store.acquire_once.borrow_mut().push_back(Box::new(move |_| {
        seen.set(slot.upgrade().map(|store| store.releases.get()));
        Promise::resolved(true)
    }));

    let closing = documents.close(&id);
    let reopened = open_in(&kernel, &store, Some(&id));
    k.idle();
    assert_eq!(documents.get(&id).unwrap().status, DocStatus::Loading);
    assert_eq!(store.acquired.borrow().len(), 1, "the slot is still the closing document's");

    store_it.resolve(());
    k.wait(&closing);
    let again = k.wait(&reopened);
    assert_eq!(released_before_acquire.get(), Some(1));
    // It opens with what the closed one stored last.
    let again = kernel.document_handle(again["document"]["id"].as_str().unwrap()).unwrap();
    let listed = k.wait(&again.call("page.annotations.list", Some(page), vec![]));
    assert_eq!(listed["annotations"].as_array().map(Vec::len), Some(1));
    drop(writing);
    k.wait(&kernel.destroy());
}

#[test]
fn a_document_opens_again_after_a_close_that_could_not_store_its_last_write() {
    // The engine refuses such a close with `recovery-required`. The kernel
    // reports that and ends the close all the same, so the id is free again
    // for the open that waits for it, and for the one after that.
    let k = Kernel::new();
    let engine = k.engine(json!({ "userId": "ann" }), Some(vec!["*".into()]));
    let store = Store::new();
    let reports: Rc<RefCell<Vec<epdf_kernel::Error>>> = Rc::default();
    let reported = reports.clone();
    let options = KernelOptions {
        report: Some(Rc::new(move |error| reported.borrow_mut().push(error.clone()))),
        ..KernelOptions::default()
    };
    let kernel = epdf_kernel::Kernel::new(engine, vec![], options).unwrap();
    let documents = kernel.documents();
    let opened = k.wait(&open_in(&kernel, &store, None));
    let id = opened["document"]["id"].as_str().unwrap().to_owned();
    let handle = kernel.document_handle(&id).unwrap();
    let pages = k.wait(&handle.call("pages.list", None, vec![]));
    let page = pages["pages"][0]["ref"]["objectNumber"].as_u64().unwrap() as u32;
    let (failed, notice) = gate();
    let notice = RefCell::new(Some(notice));
    let _off = sync_recovery(&id).unwrap().on_failure(Rc::new(move |_| {
        if let Some(notice) = notice.borrow_mut().take() {
            notice.resolve(());
        }
    }));
    store.commit_always.set(Some(StorageDecision::Aborted));
    let writing = handle.call("page.annotations.create", Some(page), vec![square(), json!({})]);
    k.wait(&failed);

    let released_before_acquire = Rc::new(Cell::new(None));
    let (seen, slot) = (released_before_acquire.clone(), Rc::downgrade(&store));
    store.acquire_once.borrow_mut().push_back(Box::new(move |_| {
        seen.set(slot.upgrade().map(|store| store.releases.get()));
        Promise::resolved(true)
    }));
    let closing = documents.close(&id);
    let reopened = open_in(&kernel, &store, Some(&id));
    assert_eq!(documents.get(&id).unwrap().status, DocStatus::Loading);
    k.wait(&closing);
    assert_recovery_required(&k.refusal(&writing), Some("aborted"));
    let refused = reports.borrow_mut().drain(..).collect::<Vec<_>>();
    assert_eq!(refused.len(), 1, "{refused:?}");
    assert_recovery_required(&refused[0], Some("aborted"));

    // Nothing of the lost write is there, and the slot takes writes again.
    // The engine names each document it opens, so each has an id of its own.
    store.commit_always.set(None);
    let handle_of = |opened: Value| {
        let id = opened["document"]["id"].as_str().unwrap().to_owned();
        (kernel.document_handle(&id).unwrap(), id)
    };
    let listed = |handle: &Rc<dyn DocumentHandle>| {
        let listed = k.wait(&handle.call("page.annotations.list", Some(page), vec![]));
        listed["annotations"].as_array().map(Vec::len)
    };
    let (again, next) = handle_of(k.wait(&reopened));
    assert_eq!(released_before_acquire.get(), Some(1), "the failed close released the slot");
    assert_eq!(listed(&again), Some(0));
    k.wait(&again.call("page.annotations.create", Some(page), vec![square(), json!({})]));
    k.wait(&documents.close(&next));
    let (last, _) = handle_of(k.wait(&open_in(&kernel, &store, Some(&id))));
    assert_eq!(listed(&last), Some(1));
    drop((again, last));
    k.wait(&kernel.destroy());
    assert!(reports.borrow().is_empty(), "{:?}", reports.borrow());
}

#[test]
fn a_late_commit_after_release_is_fenced() {
    // Review Focus 2: a commit that answers after the deadline cannot
    // install over the claim of the writer that reopened meanwhile.
    let d = device(deadlines(40.0, 120_000.0, 300_000.0));
    let (finish, release) = gate();
    let late = Rc::new(RefCell::new(None));
    let (store, seen) = (d.store.clone(), late.clone());
    d.store.commit_once.borrow_mut().push_back(Box::new(move |batch, signal| {
        Promise::spawn(async move {
            finish.await?;
            *seen.borrow_mut() = Some((signal.aborted(), store.install(&batch)));
            Ok(StorageDecision::Stale)
        })
    }));
    d.store.hang_once();
    let writing = d.create(&d.doc);
    d.k.until(|| d.store.attempts.borrow().len() == 1);
    d.k.advance(40.0);
    d.k.until(|| d.store.attempts.borrow().len() == 2);
    d.k.advance(40.0);
    assert_recovery_required(&d.k.refusal(&writing), Some("unknown"));
    let closing = d.doc.call("close", None, vec![]);
    assert_recovery_required(&d.k.refusal(&closing), Some("unknown"));
    // Another writer claims the slot.
    let again = d.reopen();
    let claimed = d.store.generation.borrow().clone();
    release.resolve(());
    d.k.run();
    assert_eq!(*late.borrow(), Some((true, StorageDecision::Stale)));
    assert_eq!(*d.store.generation.borrow(), claimed);
    assert_eq!(d.store.rows.borrow().pending.len(), 0);
    assert_eq!(d.pending(&again).len(), 0);
}

// ts: packages/engine/main/test/sync-storage.test.ts:309
#[test]
fn an_answer_with_no_pdf_writes_waits_for_storage_and_a_duplicate_changes_nothing() {
    let d = device(StorageTimeouts::default());
    d.k.wait(&d.create(&d.doc));
    let entry = d.pending(&d.doc).remove(0);
    let (started, release) = d.store.block();
    let settling = d.doc.call("sync.answer", None, vec![accept(&entry)]);
    d.k.wait(&started);
    let draining = d.doc.call("sync.pending", None, vec![]);
    d.k.idle();
    assert!(!settled(&settling));
    assert!(!settled(&draining));
    assert_eq!(d.store.rows.borrow().pending.len(), 1);
    release.resolve(());
    assert_eq!(d.k.wait(&settling), json!("settled"));
    assert_eq!(d.k.wait(&draining), json!([]));
    assert_eq!(d.answer(&d.doc, accept(&entry)), json!("ignored"));
    assert_eq!(d.store.attempts.borrow().len(), 2);
    d.k.wait(&d.doc.call("close", None, vec![]));
    let again = d.reopen();
    assert!(d.pending(&again).is_empty());
    let snapshot = d.k.wait(&again.call("sync.snapshot", None, vec![]));
    assert!(same_json(&snapshot["records"], &entry["change"]["records"]));
}

// ts: packages/engine/main/test/sync-storage.test.ts:422
#[test]
fn one_automatic_retry_resumes_the_original_edit_after_lost_reply() {
    one_automatic_retry_resumes_the_original_edit(false);
}

// ts: packages/engine/main/test/sync-storage.test.ts:422
#[test]
fn one_automatic_retry_resumes_the_original_edit_after_aborted() {
    one_automatic_retry_resumes_the_original_edit(true);
}

fn one_automatic_retry_resumes_the_original_edit(aborted: bool) {
    let d = device(StorageTimeouts::default());
    let writer = d.writer();
    let (sent, _off) = sender(&d.doc);
    let (seen, _events) = events(&d.doc);
    let failed = Rc::new(Cell::new(0));
    let bump = failed.clone();
    let _listen = writer.on_failure(Rc::new(move |_| bump.set(bump.get() + 1)));
    let store = d.store.clone();
    d.store.commit_once.borrow_mut().push_back(Box::new(move |batch, _| {
        if aborted {
            return Promise::resolved(StorageDecision::Aborted);
        }
        store.install(&batch);
        Promise::rejected(epdf_kernel::Error::new("lost reply"))
    }));
    d.k.wait(&d.create_with(&d.doc, json!({ "opId": "original" })));
    d.k.run();
    assert_eq!(writer.state(), RecoveryState::Active);
    assert!(!writer.can_retry());
    assert_eq!(failed.get(), 0);
    {
        let attempts = d.store.attempts.borrow();
        assert_eq!(attempts.len(), 2);
        assert_eq!(attempts[0], attempts[1]);
    }
    assert_eq!(sent.get(), 1);
    assert!(seen.get() > 0);
    assert_eq!(d.listed(&d.doc), 1);
    assert_eq!(d.pending(&d.doc).len(), 1);
    assert_eq!(d.store.rows.borrow().changes.len(), 1);
    d.k.wait(&d.create(&d.doc));
    let attempts = d.store.attempts.borrow();
    assert_eq!(attempts[2].expected, Some(attempts[0].generation.clone()));
}

// ts: packages/engine/main/test/sync-storage.test.ts:458
#[test]
fn a_user_retry_releases_the_original_result_events_reads_and_sender_once_across_views() {
    let d = device(StorageTimeouts::default());
    let writer = d.writer();
    let (observed, notice) = gate();
    let heard = Rc::new(RefCell::new(Vec::new()));
    let (told, notice) = (heard.clone(), RefCell::new(Some(notice)));
    let off = writer.on_failure(Rc::new(move |outcome| {
        told.borrow_mut().push(outcome);
        if let Some(notice) = notice.borrow_mut().take() {
            notice.resolve(());
        }
    }));
    let (seen, _events) = events(&d.doc);
    let (sent, _sender) = sender(&d.doc);
    d.store.commit_always.set(Some(StorageDecision::Aborted));
    let writing = d.create_with(&d.doc, json!({ "opId": "wait-for-user" }));
    let waiting = [d.doc.call("download", None, vec![]), d.doc.call("sync.pending", None, vec![])];
    d.k.wait(&observed);
    assert_eq!(*heard.borrow(), [FailureOutcome::Aborted]);
    assert_eq!(writer.state(), RecoveryState::Failed);
    assert!(!writer.can_download_copy());
    let error = d.k.refusal(&writer.download_copy());
    assert_eq!(reason(&error).as_deref(), Some("no-recovery-copy"));
    assert!(writer.can_retry());
    assert_eq!(d.store.attempts.borrow().len(), 2);
    let other = d.open();
    d.k.wait(&other.call("pages.list", None, vec![]));
    assert!(!settled(&writing) && waiting.iter().all(|w| !settled(w)));
    assert_eq!(seen.get(), 0);
    assert_eq!(sent.get(), 0);
    d.store.commit_always.set(None);
    let (started, release) = d.store.block();
    let retry = writer.retry();
    d.k.wait(&started);
    assert_eq!(writer.state(), RecoveryState::Retrying);
    assert!(!writer.can_retry());
    let again = writer.retry();
    assert_eq!(reason(&d.k.refusal(&again)).as_deref(), Some("no-storage-retry"));
    release.resolve(());
    d.k.wait(&retry);
    d.k.wait(&writing);
    for each in &waiting {
        d.k.wait(each);
    }
    d.k.run();
    assert_eq!(writer.state(), RecoveryState::Active);
    assert_eq!(sent.get(), 1);
    let events_once = seen.get();
    assert!(events_once > 0);
    {
        let attempts = d.store.attempts.borrow();
        assert_eq!(attempts.len(), 3);
        assert!(attempts.iter().all(|attempt| *attempt == attempts[0]));
    }
    assert_eq!(d.store.rows.borrow().pending.len(), 1);
    assert_eq!(d.pending(&d.doc).len(), 1);
    assert_eq!(d.listed(&d.doc), 1);
    d.k.wait(&d.create(&d.doc));
    d.k.run();
    assert_eq!(seen.get(), events_once * 2);
    assert_eq!(sent.get(), 2);
    off.call();
    d.store.commit_always.set(Some(StorageDecision::Aborted));
    assert_recovery_required(&d.k.refusal(&d.create(&d.doc)), None);
    assert_eq!(heard.borrow().len(), 1);
    assert_eq!(writer.state(), RecoveryState::Reopen);
    assert_recovery_required(&d.k.refusal(&d.doc.call("close", None, vec![])), None);
}

// ts: packages/engine/main/test/sync-storage.test.ts:645
#[test]
fn a_pending_recovery_decision_is_bounded_by_close() {
    a_pending_recovery_decision_is_bounded_by("close");
}

// ts: packages/engine/main/test/sync-storage.test.ts:645
#[test]
fn a_pending_recovery_decision_is_bounded_by_shutdown() {
    a_pending_recovery_decision_is_bounded_by("shutdown");
}

// ts: packages/engine/main/test/sync-storage.test.ts:645
#[test]
fn a_pending_recovery_decision_is_bounded_by_expiry() {
    a_pending_recovery_decision_is_bounded_by("expiry");
}

// ts: packages/engine/main/test/sync-storage.test.ts:645
#[test]
fn a_pending_recovery_decision_is_bounded_by_failed_retry() {
    a_pending_recovery_decision_is_bounded_by("failed retry");
}

fn a_pending_recovery_decision_is_bounded_by(end: &str) {
    let retry_ms = if end == "expiry" { 100.0 } else { 5000.0 };
    let d = device(deadlines(30_000.0, 120_000.0, retry_ms));
    let writer = d.writer();
    let (notified, notice) = gate();
    let heard = Rc::new(RefCell::new(Vec::new()));
    let (told, notice) = (heard.clone(), RefCell::new(Some(notice)));
    let _off = writer.on_failure(Rc::new(move |outcome| {
        told.borrow_mut().push(outcome);
        if let Some(notice) = notice.borrow_mut().take() {
            notice.resolve(());
        }
    }));
    let throwing = || -> common::memory_storage::CommitHook {
        Box::new(|_, _| Promise::rejected(epdf_kernel::Error::new("reply lost")))
    };
    for _ in 0..3 {
        d.store.commit_once.borrow_mut().push_back(throwing());
    }
    let writing = d.create(&d.doc);
    d.k.wait(&notified);
    assert_eq!(*heard.borrow(), [FailureOutcome::Unknown]);
    if end == "failed retry" {
        assert_recovery_required(&d.k.refusal(&writer.retry()), None);
    }
    if end == "expiry" {
        d.k.advance(100.0);
    }
    if end == "expiry" || end == "failed retry" {
        assert!(settled(&writing));
        assert_eq!(writer.state(), RecoveryState::Reopen);
        assert!(writer.can_retry());
    }
    let ending = if end == "shutdown" {
        d.engine.destroy()
    } else {
        d.doc.call("close", None, vec![]).map(|_| Ok(()))
    };
    let error = d.k.refusal(&writing);
    assert_eq!(reason(&error).as_deref(), Some("recovery-required"));
    assert_eq!(outcome(&error).as_deref(), Some("unknown"));
    assert_recovery_required(&d.k.refusal(&ending), None);
    assert_eq!(writer.state(), RecoveryState::Closed);
    assert!(!writer.can_retry());
    assert_eq!(heard.borrow().len(), 1);
    assert_eq!(d.store.attempts.borrow().len(), if end == "failed retry" { 3 } else { 2 });
}

// ts: packages/engine/main/test/sync-storage.test.ts:680
#[test]
fn aborting_the_caller_during_the_recovery_decision_does_not_cancel_persistence() {
    let d = device(StorageTimeouts::default());
    let writer = d.writer();
    let (sent, _off) = sender(&d.doc);
    let (notified, notice) = gate();
    let notice = RefCell::new(Some(notice));
    let _listen = writer.on_failure(Rc::new(move |_| {
        if let Some(notice) = notice.borrow_mut().take() {
            notice.resolve(());
        }
    }));
    d.store.commit_always.set(Some(StorageDecision::Aborted));
    let writing = d.create(&d.doc);
    d.k.wait(&notified);
    writing.abort(None);
    assert!(d.k.refusal(&writing).is_abort());
    assert_eq!(sent.get(), 0);
    d.store.commit_always.set(None);
    d.k.wait(&writer.retry());
    assert_eq!(d.pending(&d.doc).len(), 1);
    d.k.run();
    assert_eq!(sent.get(), 1);
    assert_eq!(writer.state(), RecoveryState::Active);
}

// ts: packages/engine/main/test/sync-storage.test.ts:704
#[test]
fn a_lost_storage_reply_can_be_retried_idempotently_without_overwriting_a_newer_writer() {
    let d = device(StorageTimeouts::default());
    let writer = d.writer();
    let lost = |store: &Rc<Store>| -> common::memory_storage::CommitHook {
        let store = store.clone();
        Box::new(move |batch, _| {
            store.install(&batch);
            Promise::rejected(epdf_kernel::Error::new("reply lost"))
        })
    };
    d.store.commit_once.borrow_mut().push_back(lost(&d.store));
    d.store.commit_once.borrow_mut().push_back(lost(&d.store));
    let error = d.k.refusal(&d.create(&d.doc));
    assert_eq!(outcome(&error).as_deref(), Some("unknown"));
    d.store.answer_once(StorageDecision::Aborted);
    let error = d.k.refusal(&writer.retry());
    assert_eq!(outcome(&error).as_deref(), Some("unknown"));
    d.k.wait(&writer.retry());
    assert_eq!(d.store.rows.borrow().changes.len(), 1);
    {
        let attempts = d.store.attempts.borrow();
        assert_eq!(attempts.len(), 4);
        assert!(attempts.iter().all(|attempt| *attempt == attempts[0]));
    }
    assert_eq!(writer.state(), RecoveryState::Reopen);
    d.k.wait(&d.doc.call("close", None, vec![]));
    let again = d.reopen();
    assert_eq!(d.pending(&again).len(), 1);
}

// ts: packages/engine/main/test/sync-storage.test.ts:729
#[test]
fn a_timeout_is_bounded_and_a_late_commit_loses_to_the_new_claim() {
    let d = device(deadlines(40.0, 120_000.0, 300_000.0));
    let writer = d.writer();
    let (finish, release) = gate();
    let late = Rc::new(RefCell::new(Vec::new()));
    for _ in 0..2 {
        let (finish, store, seen) = (finish.clone(), d.store.clone(), late.clone());
        d.store.commit_once.borrow_mut().push_back(Box::new(move |batch, signal| {
            Promise::spawn(async move {
                finish.await?;
                seen.borrow_mut().push((signal.aborted(), store.install(&batch)));
                Ok(StorageDecision::Stale)
            })
        }));
    }
    let writing = d.create(&d.doc);
    d.k.until(|| d.store.attempts.borrow().len() == 1);
    d.k.advance(40.0);
    d.k.until(|| d.store.attempts.borrow().len() == 2);
    d.k.advance(40.0);
    assert_eq!(outcome(&d.k.refusal(&writing)).as_deref(), Some("unknown"));
    *d.store.owner.borrow_mut() = "two".into();
    *d.store.generation.borrow_mut() = "new".into();
    let error = d.k.refusal(&writer.retry());
    assert_eq!(outcome(&error).as_deref(), Some("stale"));
    assert!(!writer.can_download_copy());
    let error = d.k.refusal(&writer.download_copy());
    assert_eq!(reason(&error).as_deref(), Some("no-recovery-copy"));
    assert!(!writer.can_retry());
    let error = d.k.refusal(&d.doc.call("download", None, vec![]));
    assert_recovery_required(&error, Some("stale"));
    release.resolve(());
    d.k.run();
    assert_eq!(*late.borrow(), [(true, StorageDecision::Stale), (true, StorageDecision::Stale)]);
    assert_eq!(*d.store.generation.borrow(), "new");
    assert_eq!(d.store.rows.borrow().pending.len(), 0);
    assert_recovery_required(&d.k.refusal(&d.doc.call("close", None, vec![])), None);
}

// ts: packages/engine/main/test/sync-storage.test.ts:766
#[test]
fn shutdown_waits_for_a_sent_write_and_reports_storage_failure() {
    let d = device(StorageTimeouts::default());
    let (started, start) = gate();
    let (finish, release) = gate();
    let (start, finish) = (RefCell::new(Some(start)), finish.clone());
    let hook = move || -> common::memory_storage::CommitHook {
        let (start, finish) = (start.borrow_mut().take(), finish.clone());
        Box::new(move |_, _| {
            if let Some(start) = start {
                start.resolve(());
            }
            Promise::spawn(async move {
                finish.await?;
                Ok(StorageDecision::Aborted)
            })
        })
    };
    d.store.commit_once.borrow_mut().push_back(hook());
    d.store.commit_once.borrow_mut().push_back(hook());
    let writing = d.create(&d.doc);
    d.k.wait(&started);
    let shutdown = d.engine.destroy();
    let second = d.engine.destroy();
    d.k.idle();
    assert!(!settled(&shutdown) && !settled(&second));
    release.resolve(());
    assert_recovery_required(&d.k.refusal(&writing), None);
    assert_recovery_required(&d.k.refusal(&shutdown), None);
    assert_recovery_required(&d.k.refusal(&second), None);
    assert_eq!(d.store.rows.borrow().pending.len(), 0);
}

// ts: packages/engine/main/test/sync-storage.test.ts:1179
#[test]
fn a_post_commit_failure_never_exposes_the_changed_pdf_to_a_reader_or_sender() {
    // The worker committed, then failed: it answers `recovery-required`
    // (`outcome: 'worker'`) with no checkpoint. Natively the worker's
    // failure is made by changing its reply (the `E:` half,
    // `crates/epdf-engine/tests`, checks the worker's own answer).
    let d = device(StorageTimeouts::default());
    let (sent, _off) = sender(&d.doc);
    let (seen, _events) = events(&d.doc);
    intercept_replies(Some(Rc::new(|mut reply| {
        if reply.kind() == "annotations.create" {
            let envelope = reply.envelope().unwrap();
            *envelope = json!({ "error": { "code": "Unknown", "message": "after commit",
                "details": { "reason": "recovery-required", "outcome": "worker" } } });
        }
        Some(reply)
    })));
    let error = d.k.refusal(&d.create(&d.doc));
    intercept_replies(None);
    assert_eq!(reason(&error).as_deref(), Some("recovery-required"));
    assert_eq!(outcome(&error).as_deref(), Some("worker"));
    assert_eq!(d.writer().state(), RecoveryState::Reopen);
    let error = d.k.refusal(&d.doc.call("sync.pending", None, vec![]));
    assert_recovery_required(&error, Some("worker"));
    let error = d.k.refusal(&d.doc.call("download", None, vec![]));
    assert_recovery_required(&error, Some("worker"));
    let error = d.k.refusal(&d.writer().download_copy());
    assert_eq!(reason(&error).as_deref(), Some("no-recovery-copy"));
    d.k.run();
    assert_eq!(sent.get(), 0);
    assert_eq!(seen.get(), 0);
    assert!(d.store.attempts.borrow().is_empty());
    assert_recovery_required(&d.k.refusal(&d.doc.call("close", None, vec![])), None);
}

/// Hold the first reply of `kind`, letting every other through: the hold
/// answers it once released (`holdNextSave`, and the delayed transports).
fn hold_next(
    kind: &'static str,
) -> Rc<RefCell<Option<epdf_viewer_host::native_engine::HeldReply>>> {
    let held = Rc::new(RefCell::new(None));
    let (keep, taken) = (held.clone(), Rc::new(Cell::new(false)));
    intercept_replies(Some(Rc::new(move |reply| {
        if !taken.get() && reply.kind() == kind {
            taken.set(true);
            *keep.borrow_mut() = Some(reply);
            return None;
        }
        Some(reply)
    })));
    held
}

/// Let a held reply go on, as if it arrived now.
fn release_held(held: &Rc<RefCell<Option<epdf_viewer_host::native_engine::HeldReply>>>) {
    if let Some(reply) = held.borrow_mut().take() {
        reply.deliver();
    }
}

// ts: packages/engine/main/test/sync-storage.test.ts:824
#[test]
fn a_timed_out_restore_leaves_the_previous_generation_available_for_a_slower_reopen() {
    let d = device(StorageTimeouts::default());
    d.k.wait(&d.create(&d.doc));
    let pending = d.pending(&d.doc);
    d.k.wait(&d.doc.call("close", None, vec![]));
    let previous = d.store.generation.borrow().clone();
    let held = hold_next("sync.restore");
    d.store.timeouts.set(deadlines(30_000.0, 20.0, 300_000.0));
    let reopening = open_stored(&d.k, &d.engine, &d.store);
    d.k.until(|| held.borrow().is_some());
    d.k.advance(20.0);
    let error = d.k.refusal(&reopening);
    assert_eq!(reason(&error).as_deref(), Some("restore-timeout"));
    assert_eq!(*d.store.generation.borrow(), previous);
    // The late answer is dropped whole.
    release_held(&held);
    intercept_replies(None);
    d.k.idle();
    d.store.timeouts.set(deadlines(20.0, 1000.0, 300_000.0));
    let again = d.reopen();
    assert!(same_json(&json!(d.pending(&again)), &json!(pending)));
    assert_ne!(*d.store.generation.borrow(), previous);
    d.k.wait(&again.call("close", None, vec![]));
}

// ts: packages/engine/main/test/sync-storage.test.ts:857
#[test]
fn a_short_storage_timeout_does_not_end_a_metadata_write_first_sync_or_user_decision() {
    let d = device(deadlines(15.0, 2000.0, 2000.0));
    let writer = d.writer();
    let source = d.open();
    d.k.wait(&d.create(&source));
    let submission = d.pending(&source).remove(0);
    d.answer(&source, accept(&submission));
    // Each reply arrives 60 ms late, past the storage deadline.
    let delayed = Rc::new(RefCell::new(Vec::new()));
    let keep = delayed.clone();
    intercept_replies(Some(Rc::new(move |reply| {
        if matches!(reply.kind(), "metadata.update" | "sync.apply") {
            keep.borrow_mut().push(reply);
            return None;
        }
        Some(reply)
    })));
    let titled = d.doc.call("metadata.update", None, vec![json!({ "title": "Local title" })]);
    d.k.until(|| delayed.borrow().len() == 1);
    d.k.advance(60.0);
    release_one(&delayed);
    d.k.wait(&titled);
    let snapshot = d.k.wait(&source.call("sync.snapshot", None, vec![]));
    let applied = d.doc.call("sync.apply", None, vec![snapshot]);
    d.k.until(|| delayed.borrow().len() == 1);
    d.k.advance(60.0);
    release_one(&delayed);
    d.k.wait(&applied);
    intercept_replies(None);
    let metadata = d.k.wait(&d.doc.call("metadata.get", None, vec![]));
    assert_eq!(metadata["title"], "Local title");
    assert_eq!(d.listed(&d.doc), 1);

    let (notified, notice) = gate();
    let notice = RefCell::new(Some(notice));
    let _off = writer.on_failure(Rc::new(move |_| {
        if let Some(notice) = notice.borrow_mut().take() {
            notice.resolve(());
        }
    }));
    d.store.commit_always.set(Some(StorageDecision::Aborted));
    let writing = d.create(&d.doc);
    d.k.wait(&notified);
    d.k.advance(60.0);
    assert_eq!(writer.state(), RecoveryState::Failed);
    d.store.commit_always.set(None);
    d.k.wait(&writer.retry());
    d.k.wait(&writing);
    assert_eq!(writer.state(), RecoveryState::Active);
    assert_eq!(d.pending(&d.doc).len(), 1);
    assert_eq!(d.listed(&d.doc), 2);
}

fn release_one(delayed: &Rc<RefCell<Vec<epdf_viewer_host::native_engine::HeldReply>>>) {
    let reply = delayed.borrow_mut().remove(0);
    reply.deliver();
}

// ts: packages/engine/main/test/sync-storage.test.ts:975
#[test]
fn a_recovery_copy_excludes_storage_retry_until_the_worker_replies_or_times_out_abort() {
    a_recovery_copy_excludes_storage_retry(false);
}

// ts: packages/engine/main/test/sync-storage.test.ts:975
#[test]
fn a_recovery_copy_excludes_storage_retry_until_the_worker_replies_or_times_out_timeout() {
    a_recovery_copy_excludes_storage_retry(true);
}

fn a_recovery_copy_excludes_storage_retry(timeout: bool) {
    let worker_ms = if timeout { 100.0 } else { 5000.0 };
    let d = device(deadlines(30_000.0, worker_ms, 300_000.0));
    let writer = d.writer();
    d.store.commit_always.set(Some(StorageDecision::Aborted));
    assert_recovery_required(&d.k.refusal(&d.create(&d.doc)), None);
    let held = hold_next("document.saveBuffer");
    let copy = writer.download_copy();
    d.k.until(|| held.borrow().is_some());
    assert!(!writer.can_download_copy());
    assert!(!writer.can_retry());
    assert_eq!(reason(&d.k.refusal(&writer.retry())).as_deref(), Some("no-storage-retry"));
    if timeout {
        d.k.advance(100.0);
        assert_eq!(reason(&d.k.refusal(&copy)).as_deref(), Some("recovery-copy-timeout"));
        assert!(writer.can_retry());
    } else {
        copy.abort(None);
        assert!(d.k.refusal(&copy).is_abort());
        assert!(!writer.can_retry());
    }
    release_held(&held);
    intercept_replies(None);
    d.k.run();
    assert!(writer.can_retry());
    assert!(writer.can_download_copy());
    assert_eq!(d.store.attempts.borrow().len(), 2);
    d.store.commit_always.set(None);
    d.k.wait(&writer.retry());
    d.k.wait(&d.doc.call("close", None, vec![]));
}

// ts: packages/engine/main/test/sync-storage.test.ts:1015
#[test]
fn a_late_worker_response_cannot_publish_a_timed_out_edit_or_hold_a_second_document() {
    let d = device(deadlines(30_000.0, 100.0, 300_000.0));
    let b = d.open();
    let (changed, _off) = events(&d.doc);
    let held = hold_next("annotations.create");
    let write = d.create(&d.doc);
    let read = b.call("pages.list", None, vec![]);
    d.k.until(|| held.borrow().is_some());
    d.k.advance(100.0);
    let error = d.k.refusal(&write);
    assert_eq!(reason(&error).as_deref(), Some("recovery-required"));
    assert_eq!(outcome(&error).as_deref(), Some("worker"));
    assert!(!d.k.wait(&read)["pages"].as_array().unwrap().is_empty());
    let recovery = d.writer();
    assert!(!recovery.can_download_copy());
    let error = d.k.refusal(&recovery.download_copy());
    assert_eq!(reason(&error).as_deref(), Some("no-recovery-copy"));
    release_held(&held);
    intercept_replies(None);
    d.k.run();
    assert_recovery_required(&d.k.refusal(&d.doc.call("sync.pending", None, vec![])), None);
    assert!(d.store.attempts.borrow().is_empty());
    assert_eq!(changed.get(), 0);
    assert_recovery_required(&d.k.refusal(&d.doc.call("close", None, vec![])), None);
}

// ts: packages/engine/main/test/sync-storage.test.ts:1080
#[test]
fn a_transport_failure_cannot_publish_an_unstored_submission_missing_batch() {
    let d = device(StorageTimeouts::default());
    let (sent, _off) = sender(&d.doc);
    intercept_replies(Some(Rc::new(|mut reply| {
        if let Some(envelope) = reply.envelope().and_then(Value::as_object_mut) {
            envelope.remove("checkpoint");
        }
        Some(reply)
    })));
    assert_recovery_required(&d.k.refusal(&d.create(&d.doc)), None);
    intercept_replies(None);
    assert_recovery_required(&d.k.refusal(&d.doc.call("sync.pending", None, vec![])), None);
    assert!(d.store.attempts.borrow().is_empty());
    d.k.run();
    assert_eq!(sent.get(), 0);
    let b = d.open();
    d.k.wait(&b.call("close", None, vec![]));
    assert_recovery_required(&d.k.refusal(&d.doc.call("close", None, vec![])), None);
}

// ts: packages/engine/main/test/sync-storage.test.ts:1117
#[test]
fn the_adapter_cannot_call_its_own_document_or_close_it_while_committing() {
    let d = device(StorageTimeouts::default());
    let errors = Rc::new(RefCell::new(Vec::new()));
    let (doc, store, seen) = (d.doc.clone(), d.store.clone(), errors.clone());
    d.store.commit_once.borrow_mut().push_back(Box::new(move |batch, _| {
        for call in [doc.call("pages.list", None, vec![]), doc.call("close", None, vec![])] {
            if let Some(Err(error)) = call.peek() {
                seen.borrow_mut().push(error);
            }
        }
        Promise::resolved(store.install(&batch))
    }));
    d.k.wait(&d.create(&d.doc));
    let errors = errors.borrow();
    assert_eq!(errors.len(), 2);
    assert!(errors.iter().all(|error| code(error) == "Conflict"), "{errors:?}");
    assert_eq!(errors[0].message, "sync: storage cannot call its own document");
    assert_eq!(errors[1].message, "sync: storage cannot close its own document");
    assert_eq!(d.listed(&d.doc), 1);
}

// ts: packages/engine/main/test/sync-storage.test.ts:1135
#[test]
fn multiple_hosts_and_concurrent_readers_stay_isolated_during_a_native_storage_wait() {
    // One kernel thread holds one viewer engine, so the second host is a
    // second storage-backed document of the same engine, with its own store.
    let a = device(StorageTimeouts::default());
    let b_store = Store::new();
    let b = a.k.wait(&open_stored(&a.k, &a.engine, &b_store));
    let (started, release) = a.store.block();
    let writing = a.create(&a.doc);
    a.k.wait(&started);
    let reads = [
        a.doc.call("pages.list", None, vec![]),
        a.doc.call("sync.pending", None, vec![]),
        a.doc.call("download", None, vec![]),
    ];
    a.k.wait(&a.create(&b));
    assert_eq!(a.pending(&b).len(), 1);
    assert!(reads.iter().all(|read| !settled(read)));
    release.resolve(());
    a.k.wait(&writing);
    for read in &reads {
        a.k.wait(read);
    }
}

// ts: packages/engine/main/test/sync-storage.test.ts:1159
#[test]
fn changing_the_storage_version_fences_the_previous_owner_even_when_the_generation_matches() {
    let d = device(StorageTimeouts::default());
    let writer = d.writer();
    d.store.version.set(2);
    assert_eq!(outcome(&d.k.refusal(&d.create(&d.doc))).as_deref(), Some("stale"));
    assert_eq!(code(&d.k.refusal(&writer.retry())), "Conflict");
    assert!(!writer.can_download_copy());
    let error = d.k.refusal(&writer.download_copy());
    assert_eq!(reason(&error).as_deref(), Some("no-recovery-copy"));
    assert!(d.store.rows.borrow().changes.is_empty());
    assert_eq!(d.store.attempts.borrow().len(), 1);
    assert_eq!(writer.state(), RecoveryState::Reopen);
    assert!(!writer.can_retry());
    assert_recovery_required(&d.k.refusal(&d.doc.call("close", None, vec![])), None);
}

// ts: packages/engine/main/test/sync-storage.test.ts:595
#[test]
fn a_definite_abort_pauses_all_views_retry_stores_the_exact_batch_even_after_transfer() {
    let d = device(StorageTimeouts::default());
    let writer = d.writer();
    let (sent, _off) = sender(&d.doc);
    let (seen, _events) = events(&d.doc);
    d.store.commit_always.set(Some(StorageDecision::Aborted));
    let failed = d.create(&d.doc);
    let read = d.doc.call("download", None, vec![]);
    let waiting = d.doc.call("sync.pending", None, vec![]);
    for job in [&failed, &read, &waiting] {
        assert_recovery_required(&d.k.refusal(job), Some("aborted"));
    }
    assert_eq!(seen.get(), 0);
    assert_eq!(sent.get(), 0);
    assert_eq!(d.store.rows.borrow().pending.len(), 0);
    assert_recovery_required(&d.k.refusal(&d.create(&d.doc)), None);
    let other = d.open();
    assert!(
        !d.k.wait(&other.call("pages.list", None, vec![]))["pages"].as_array().unwrap().is_empty()
    );
    d.store.commit_always.set(None);
    d.k.wait(&writer.retry());
    {
        let attempts = d.store.attempts.borrow();
        assert_eq!(attempts.len(), 3);
        assert!(attempts.iter().all(|attempt| *attempt == attempts[0]));
    }
    assert_eq!(writer.state(), RecoveryState::Reopen);
    d.k.wait(&d.doc.call("close", None, vec![]));
    let again = d.reopen();
    let one = d.pending(&again).remove(0);
    let stored: Vec<String> =
        d.store.rows.borrow().pending.iter().map(|(id, _)| id.clone()).collect();
    assert_eq!(one["submissionId"].as_str(), Some(stored[0].as_str()));
    assert_eq!(stored.len(), 1);
}

// ts: packages/engine/main/test/sync-storage.test.ts:263
#[test]
fn shared_views_and_senders_wait_a_second_document_renders_and_writes() {
    let d = device(StorageTimeouts::default());
    let (started, release) = d.store.block();
    let other = d.open();
    let (seen, _events) = events(&d.doc);
    let (sent, _off) = sender(&d.doc);
    let published = Rc::new(Cell::new(0));
    let writing = d.create(&d.doc);
    d.k.wait(&started);
    // `doc.with({ view: 'second' })`: the native handle carries the view's
    // facts and ranks nothing by them, so the second view shares the line.
    let view = second_view();
    let waiting = [
        d.doc.call_with(&view, "pages.list", None, vec![]),
        d.doc.call_with(&view, "page.annotations.list", Some(d.page), vec![]),
        d.doc.call_with(&view, "download", None, vec![]),
        d.doc.call_with(&view, "sync.pending", None, vec![]),
        d.doc.call_with(&view, "sync.snapshot", None, vec![]),
    ];
    let second = d.create(&d.doc);
    d.k.wait(&d.create(&other));
    assert_eq!(d.pending(&other).len(), 1);
    assert_eq!(d.store.attempts.borrow().len(), 1);
    for job in waiting.iter().chain([&writing, &second]) {
        if settled(job) {
            published.set(published.get() + 1);
        }
    }
    assert_eq!(published.get(), 0);
    assert_eq!(seen.get(), 0);
    assert_eq!(sent.get(), 0);
    release.resolve(());
    for job in waiting.iter().chain([&writing, &second]) {
        d.k.wait(job);
    }
    d.k.run();
    assert_eq!(sent.get(), 2);
    assert!(seen.get() > 0);
    assert_eq!(d.store.rows.borrow().pending.len(), 2);
    let attempts = d.store.attempts.borrow();
    assert_eq!(attempts[1].expected, Some(attempts[0].generation.clone()));
}

// ts: packages/engine/main/test/sync-storage.test.ts:382
#[test]
fn an_aborted_caller_never_sends_early_a_runtime_write_and_close_keep_their_place() {
    // Native has no engine-wide `fonts.clear`; the read of another
    // document stands for the work that must not wait.
    let d = device(StorageTimeouts::default());
    let (started, release) = d.store.block();
    let other = d.open();
    let (sent, _off) = sender(&d.doc);
    let writing = d.create(&d.doc);
    d.k.wait(&started);
    writing.abort(None);
    assert!(d.k.refusal(&writing).is_abort());
    let reading = other.call("pages.list", None, vec![]);
    d.k.wait(&reading);
    assert_eq!(sent.get(), 0);
    release.resolve(());
    d.k.idle();
    assert_eq!(sent.get(), 1);
    assert_eq!(d.pending(&d.doc).len(), 1);
    let (closing_started, closing) = d.store.block();
    let next = d.create(&d.doc);
    d.k.wait(&closing_started);
    let close = d.doc.call("close", None, vec![]);
    let again = d.doc.call("close", None, vec![]);
    d.k.idle();
    assert!(!settled(&close) && !settled(&again));
    closing.resolve(());
    d.k.wait(&next);
    d.k.wait(&close);
    d.k.wait(&again);
    assert_eq!(d.store.rows.borrow().pending.len(), 2);
}

/// A write whose reply does not read: the worker may have committed it,
/// so the binding is fenced (`WorkerQueue.ts:417-421`, `:719-720` at
/// 401af2f8db), the caller hears `recovery-required` and nothing is stored.
fn a_write_whose_reply_does_not_read_fences_the_binding(garble: fn(&mut Value)) {
    let d = device(StorageTimeouts::default());
    let (sent, _off) = sender(&d.doc);
    intercept_replies(Some(Rc::new(move |mut reply| {
        if reply.kind() == "annotations.create" {
            match reply.envelope() {
                Some(envelope) if envelope.get("checkpoint").is_some() => garble(envelope),
                _ => {}
            }
        }
        Some(reply)
    })));
    let error = d.k.refusal(&d.create(&d.doc));
    intercept_replies(None);
    assert_recovery_required(&error, None);
    assert_eq!(d.writer().state(), RecoveryState::Reopen);
    assert_recovery_required(&d.k.refusal(&d.doc.call("sync.pending", None, vec![])), None);
    assert_recovery_required(&d.k.refusal(&d.create(&d.doc)), None);
    d.k.run();
    assert_eq!(sent.get(), 0);
    assert!(d.store.attempts.borrow().is_empty());
}

// Review fix (CU-C5b I2): a checkpoint that does not decode.
#[test]
fn a_committed_write_whose_checkpoint_does_not_decode_fences_the_binding() {
    a_write_whose_reply_does_not_read_fences_the_binding(|envelope| {
        envelope["checkpoint"] = json!({ "effective": 3 });
    });
}

// Review fix (CU-C5b I2): an envelope that does not parse.
#[test]
fn a_committed_write_whose_envelope_does_not_parse_fences_the_binding() {
    let d = device(StorageTimeouts::default());
    intercept_replies(Some(Rc::new(|mut reply| {
        if reply.kind() == "annotations.create" {
            reply.garble();
        }
        Some(reply)
    })));
    let error = d.k.refusal(&d.create(&d.doc));
    intercept_replies(None);
    assert_recovery_required(&error, None);
    assert_eq!(d.writer().state(), RecoveryState::Reopen);
    assert_recovery_required(&d.k.refusal(&d.create(&d.doc)), None);
    assert!(d.store.attempts.borrow().is_empty());
}

/// `iconRect(x, y)`.
fn icon_rect(x: f64, y: f64) -> Value {
    json!({ "x": x, "y": y, "width": 20.0, "height": 20.0 })
}

/// `refuse(entry)`: the server takes none of the submission.
fn refuse(entry: &Value) -> Value {
    let none: Vec<Value> =
        entry["change"]["records"].as_array().unwrap().iter().map(|r| r["key"].clone()).collect();
    json!({ "format": "embedpdf/sync-answer", "version": 1, "base": entry["change"]["base"],
            "submissionId": entry["submissionId"], "records": [], "none": none,
            "resources": {} })
}

impl Device {
    fn call(&self, doc: &Rc<dyn DocumentHandle>, path: &str, args: Vec<Value>) -> Value {
        self.k.wait(&doc.call(path, None, args))
    }

    /// The names of the page's annotations, in order (`order`).
    fn order(&self, doc: &Rc<dyn DocumentHandle>) -> Vec<Value> {
        self.shown(doc).iter().map(|shown| shown["nm"].clone()).collect()
    }

    fn shown(&self, doc: &Rc<dyn DocumentHandle>) -> Vec<Value> {
        let listed = self.k.wait(&doc.call("page.annotations.list", Some(self.page), vec![]));
        listed["annotations"].as_array().cloned().unwrap_or_default()
    }

    fn ref_of(&self, doc: &Rc<dyn DocumentHandle>, key: &Value) -> Value {
        self.call(doc, "sync.refOf", vec![key.clone()])
    }

    fn apply(&self, doc: &Rc<dyn DocumentHandle>, op: Value) -> Value {
        self.call(doc, "apply", vec![json!({ "ops": [op] }), json!({})])
    }
}

// ts: packages/engine/main/test/sync-storage.test.ts:157
#[test]
fn three_child_first_transfers_retain_files_stack_and_outstanding_decisions_across_reopen() {
    let d = device(StorageTimeouts::default());
    let seed = d.open();
    d.k.wait(&d.create(&seed));
    let file = json!({ "subtype": "file-attachment", "rect": icon_rect(20.0, 40.0),
                       "file": { "name": "early.bin" } });
    let bytes = epdf_kernel::bytes::Bytes(vec![6, 8, 10]).to_json();
    d.k.wait(&seed.call(
        "page.annotations.create",
        Some(d.page),
        vec![file, json!({ "resources": { "file": bytes } })],
    ));
    let queued = d.pending(&seed);
    let [parent, child] = &queued[..] else { panic!("two submissions: {queued:?}") };
    let base = parent["change"]["base"].clone();
    let resources = child["change"]["resources"].clone();
    let page_of_key = parent["change"]["records"][0]["key"]["page"].clone();
    let key = |name: &str| json!({ "kind": "named", "page": page_of_key, "name": name });
    let pair = |n: u32| -> (Value, Value) {
        let mut note = parent["change"]["records"][0].clone();
        let mut file = child["change"]["records"][0].clone();
        let (name, reply) = (format!("parent-{n}"), format!("reply-{n}"));
        file["key"] = key(&reply);
        file["data"]["nm"] = json!(reply);
        file["data"]["reply"] = json!({ "to": key(&name), "type": "reply" });
        note["key"] = key(&name);
        note["data"]["nm"] = json!(name);
        (file, note)
    };
    let change = |records: Vec<Value>, resources: &Value| json!({ "base": base, "records": records, "resources": resources });
    for i in 0..3 {
        let (file, note) = pair(i);
        let applied = d.call(&d.doc, "sync.apply", vec![change(vec![file.clone()], &resources)]);
        assert!(same_json(&applied["waiting"], &json!([file])), "{applied}");
        d.call(&d.doc, "sync.apply", vec![change(vec![note], &json!({}))]);
    }
    let before = d.order(&d.doc);
    let confirmed = d.call(&d.doc, "sync.snapshot", vec![]);
    let names: Vec<Value> = ["parent-0", "reply-0", "parent-1", "reply-1", "parent-2", "reply-2"]
        .iter()
        .map(|name| json!(name))
        .collect();
    assert_eq!(before, names);
    let single = d.open();
    d.call(&single, "sync.apply", vec![confirmed.clone()]);
    assert_eq!(d.order(&single), before);
    d.k.wait(&single.call("close", None, vec![]));
    let options = json!({ "sync": "client", "scope": ["*"] });
    let client = d.k.wait(&d.k.open(&d.engine, hello_world(), options));
    d.call(&client, "sync.apply", vec![confirmed.clone()]);
    assert_eq!(d.order(&client), before);
    d.k.wait(&client.call("close", None, vec![]));
    let encode = |record: &Value| {
        epdf_engine::sync::encode_sync_key(
            &epdf_engine::sync::types::SyncKey::from_value(&record["key"]).expect("a key"),
        )
    };
    let effective: Vec<String> =
        d.store.rows.borrow().effective.iter().map(|(key, _)| key.clone()).collect();
    let confirmed_keys: Vec<String> =
        confirmed["records"].as_array().unwrap().iter().map(encode).collect();
    assert_eq!(effective, confirmed_keys);
    let original = d.store.generation.borrow().clone();
    d.k.wait(&d.doc.call("close", None, vec![]));
    let again = d.reopen();
    assert_ne!(*d.store.generation.borrow(), original);
    assert!(same_json(&d.call(&again, "sync.snapshot", vec![]), &confirmed));
    assert_eq!(d.order(&again), before);
    let parent_1 = d.ref_of(&again, &key("parent-1"));
    d.apply(&again, json!({ "type": "annotations.delete", "ref": parent_1 }));
    let parent_0 = d.ref_of(&again, &key("parent-0"));
    d.apply(
        &again,
        json!({ "type": "annotations.update", "ref": parent_0, "patch": { "contents": "pending" } }),
    );
    let queue = d.pending(&again);
    let [deletion, edit] = &queue[..] else { panic!("two submissions: {queue:?}") };
    let (file, note) = pair(3);
    let mut newer = pair(0).1;
    newer["rev"] = json!({ "session": "server", "n": 9 });
    newer["data"]["contents"] = json!("server");
    let mixed =
        d.call(&again, "sync.apply", vec![change(vec![newer.clone(), file.clone()], &resources)]);
    assert!(same_json(&mixed["keptAside"], &json!([newer])), "{mixed}");
    assert!(same_json(&mixed["waiting"], &json!([file])), "{mixed}");
    assert_eq!(d.store.rows.borrow().resources.len(), 1);
    let partial = d.call(&again, "sync.snapshot", vec![]);
    d.k.wait(&again.call("close", None, vec![]));
    let last = d.reopen();
    assert!(same_json(&json!(d.pending(&last)), &json!(queue)));
    assert!(same_json(&d.call(&last, "sync.snapshot", vec![]), &partial));
    assert!(d.ref_of(&last, &key("reply-1")).is_null());
    assert_eq!(d.answer(&last, accept(edit)), "settled");
    assert_eq!(d.answer(&last, refuse(deletion)), "settled");
    let settled = d.store.generation.borrow().clone();
    assert_eq!(d.answer(&last, refuse(deletion)), "ignored");
    assert_eq!(*d.store.generation.borrow(), settled);
    assert_eq!(d.order(&last), before);
    d.call(&last, "sync.apply", vec![change(vec![note], &json!({}))]);
    assert!(d.pending(&last).is_empty());
    let snapshot = d.call(&last, "sync.snapshot", vec![]);
    assert!(same_json(&snapshot["resources"], &resources), "{snapshot}");
    let shown = d.shown(&last);
    let by_name = |name: &str| shown.iter().find(|a| a["nm"] == name).cloned();
    assert_eq!(by_name("parent-0").expect("parent-0")["contents"], "server");
    for i in 0..4 {
        let reply = by_name(&format!("reply-{i}")).expect("a reply");
        let parent = d.ref_of(&last, &key(&format!("parent-{i}")));
        assert!(same_json(&reply["reply"]["to"], &parent), "{reply} {parent}");
    }
}

// ts: packages/engine/main/test/sync-storage.test.ts:337
#[test]
fn undo_redo_import_held_broadcasts_and_refusals_survive_a_restart_replay_is_free() {
    let d = device(StorageTimeouts::default());
    let pages = d.call(&d.doc, "pages.list", vec![]);
    let page = pages["pages"][0]["ref"].clone();
    let change =
        json!({ "ops": [{ "type": "annotations.create", "page": page, "data": square() }] });
    let create = || d.call(&d.doc, "apply", vec![change.clone(), json!({ "opId": "create" })]);
    let first = create();
    create();
    assert_eq!(d.store.attempts.borrow().len(), 1);
    let undo = d.call(&d.doc, "apply", vec![json!({ "undoOf": first["meta"]["opId"] }), json!({})]);
    d.call(&d.doc, "apply", vec![json!({ "undoOf": undo["meta"]["opId"] }), json!({})]);
    let other = d.open();
    let mut imported = square();
    imported["contents"] = json!("imported");
    d.k.wait(&other.call("page.annotations.create", Some(d.page), vec![imported, json!({})]));
    let bundle = d.call(&other, "annotations.export", vec![]);
    d.call(&d.doc, "annotations.import", vec![bundle, json!({ "attribution": "restore" })]);
    assert_eq!(d.store.rows.borrow().pending.len(), 4);
    let queue = d.pending(&d.doc);
    let mut row = queue[0]["change"]["records"][0].clone();
    row["rev"] = json!({ "session": "server", "n": 10 });
    row["data"]["contents"] = json!("remote");
    let incoming = json!({ "base": queue[0]["change"]["base"], "resources": {}, "records": [row] });
    d.call(&d.doc, "sync.apply", vec![incoming]);
    assert_eq!(d.store.rows.borrow().held.len(), 1);
    d.answer(&d.doc, refuse(&queue[2]));
    let pending = d.pending(&d.doc);
    let expected = d.call(&d.doc, "sync.snapshot", vec![]);
    assert_eq!(d.listed(&d.doc), 2);
    d.k.wait(&d.doc.call("close", None, vec![]));
    let again = d.reopen();
    assert!(same_json(&json!(d.pending(&again)), &json!(pending)));
    assert!(same_json(&d.call(&again, "sync.snapshot", vec![]), &expected));
    d.answer(&again, refuse(&queue[1]));
    d.answer(&again, accept(&queue[0]));
    assert!(d.shown(&again).iter().any(|shown| shown["contents"] == "remote"));
}

/// `{ view: 'second' }`.
fn second_view() -> CallFacts {
    CallFacts { view: Some("second".into()), ..CallFacts::default() }
}

/// `a separate copy saves ...` with `outcome`: every commit of the write
/// answers `aborted`, or stores the batch and then throws (`unknown`).
fn a_separate_copy_saves_local_fields_and_the_rejected_edit(outcome: &str) {
    let d = device(StorageTimeouts::default());
    let writer = d.writer();
    assert!(!writer.can_download_copy());
    assert_eq!(reason(&d.k.refusal(&writer.download_copy())).as_deref(), Some("no-recovery-copy"));
    let field = json!({ "kind": "fqn", "name": "shipTo" });
    let page = d.call(&d.doc, "pages.list", vec![])["pages"][0]["ref"].clone();
    d.apply(&d.doc, json!({ "type": "forms.create", "draft": { "kind": "text", "name": "shipTo",
        "widgets": [{ "page": page, "rect": { "x": 50, "y": 110, "width": 150, "height": 28 } }] } }));
    d.apply(
        &d.doc,
        json!({ "type": "forms.setValue", "field": field, "value": { "value": "Haifa" } }),
    );
    d.call(&d.doc, "metadata.update", vec![json!({ "title": "Offline title" })]);

    let (seen, _events) = events(&d.doc);
    let (sent, _off) = sender(&d.doc);
    if outcome == "aborted" {
        d.store.commit_always.set(Some(StorageDecision::Aborted));
    } else {
        for _ in 0..2 {
            let store = d.store.clone();
            d.store.commit_once.borrow_mut().push_back(Box::new(move |batch, _| {
                store.install(&batch);
                Promise::rejected(epdf_kernel::Error::new("lost reply"))
            }));
        }
    }
    let view = second_view();
    let failed = d.create(&d.doc);
    let queued = d.doc.call_with(&view, "download", None, vec![]);
    let error = d.k.refusal(&failed);
    assert_eq!(common::kernel::outcome(&error).as_deref(), Some(outcome), "{error:?}");
    assert_recovery_required(&d.k.refusal(&queued), None);
    assert!(writer.can_download_copy());
    let bytes = d.k.wait(&writer.download_copy());
    let copy = d.k.wait(&d.k.open(&d.engine, bytes, json!({ "scope": ["*"] })));
    let copy_page = d.call(&copy, "pages.list", vec![])["pages"][0]["ref"]["objectNumber"]
        .as_u64()
        .unwrap() as u32;
    assert_eq!(d.call(&copy, "metadata.get", vec![])["title"], "Offline title");
    let fields = d.call(&copy, "forms.list", vec![]);
    let ship_to = fields["fields"].as_array().unwrap().iter().find(|f| f["name"] == "shipTo");
    assert_eq!(ship_to.expect("the field")["value"], "Haifa", "{fields}");
    let listed = d.k.wait(&copy.call("page.annotations.list", Some(copy_page), vec![]));
    assert!(
        listed["annotations"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a["subtype"] == "square" && a["contents"] == "local"),
        "{listed}"
    );
    d.k.wait(&copy.call("close", None, vec![]));
    assert_recovery_required(&d.k.refusal(&d.doc.call("downloadLayer", None, vec![])), None);
    assert_recovery_required(&d.k.refusal(&d.doc.call("sync.pending", None, vec![])), None);
    let blocked = d.doc.call("metadata.update", None, vec![json!({ "title": "blocked" })]);
    assert_recovery_required(&d.k.refusal(&blocked), None);
    assert_eq!(d.store.attempts.borrow().len(), 2);
    assert_eq!(sent.get(), 0);
    assert_eq!(seen.get(), 0);

    d.store.commit_always.set(None);
    let (started, release) = d.store.block();
    let retry = writer.retry();
    d.k.wait(&started);
    assert!(!writer.can_download_copy());
    assert_eq!(reason(&d.k.refusal(&writer.download_copy())).as_deref(), Some("no-recovery-copy"));
    release.resolve(());
    d.k.wait(&retry);
    {
        let attempts = d.store.attempts.borrow();
        assert_eq!(attempts.len(), 3);
        assert!(attempts.iter().all(|attempt| *attempt == attempts[0]));
    }
    assert!(writer.can_download_copy());
    assert!(!d.k.wait(&writer.download_copy()).is_empty());
    assert_recovery_required(&d.k.refusal(&d.doc.call("download", None, vec![])), None);
    d.k.wait(&d.doc.call("close", None, vec![]));
    assert!(!writer.can_download_copy());
    assert_eq!(code(&d.k.refusal(&writer.download_copy())), "DocNotOpen");
    let again = d.reopen();
    assert_eq!(d.pending(&again).len(), 1);
    assert_ne!(d.call(&again, "metadata.get", vec![])["title"], "Offline title");
}

// ts: packages/engine/main/test/sync-storage.test.ts:520
#[test]
fn a_separate_copy_saves_local_fields_and_the_rejected_edit_without_publishing_it_aborted() {
    a_separate_copy_saves_local_fields_and_the_rejected_edit("aborted");
}

// ts: packages/engine/main/test/sync-storage.test.ts:520
#[test]
fn a_separate_copy_saves_local_fields_and_the_rejected_edit_without_publishing_it_unknown() {
    a_separate_copy_saves_local_fields_and_the_rejected_edit("unknown");
}
