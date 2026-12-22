//! Who may open a document with storage, and what opening one does to the
//! slot (`sync-recovery.test.ts`), plus the main-thread half of
//! `sync-restore.test.ts` (map-engine §4.2): senders hear of restored work,
//! and a failed restore leaves the slot and the document as they must be.

mod common;

use std::cell::Cell;
use std::rc::Rc;

use common::kernel::{Kernel, code, hello_world, reason, same_json, upstream_fixture};
use common::memory_storage::{FileStorage, Store, TempDir, gate};
use epdf_kernel::engine::{DocumentHandle, Engine};
use epdf_kernel::{Promise, Unsubscribe};
use epdf_viewer_host::host_table::HostTable;
use epdf_viewer_host::native_engine::{NativeEngine, sync_recovery};
use epdf_viewer_host::sync_storage::{
    RecoveryState, StorageBackend, StorageDecision, StorageTimeouts, register_storage,
};
use serde_json::{Value, json};

fn engine(k: &Kernel) -> Rc<NativeEngine> {
    k.engine(json!({ "userId": "ann" }), Some(vec!["*".into()]))
}

/// `options` with `storage`: server order, as `ann`, every right.
fn with_storage(storage: Rc<dyn StorageBackend>) -> Value {
    json!({ "sync": "server", "scope": ["*"], "syncStorage": register_storage(storage) })
}

fn first_page(k: &Kernel, doc: &Rc<dyn DocumentHandle>) -> u32 {
    let pages = k.wait(&doc.call("pages.list", None, vec![]));
    pages["pages"][0]["ref"]["objectNumber"].as_u64().unwrap() as u32
}

fn create(doc: &Rc<dyn DocumentHandle>, page: u32) -> Promise<Value> {
    let square =
        json!({ "subtype": "square", "box": { "x": 10, "y": 15, "width": 50, "height": 25 } });
    doc.call("page.annotations.create", Some(page), vec![square, json!({})])
}

fn pending(k: &Kernel, doc: &Rc<dyn DocumentHandle>) -> Vec<Value> {
    k.wait(&doc.call("sync.pending", None, vec![])).as_array().cloned().unwrap_or_default()
}

fn sender(doc: &Rc<dyn DocumentHandle>) -> (Rc<Cell<usize>>, Unsubscribe) {
    let count = Rc::new(Cell::new(0));
    let bump = count.clone();
    let off = doc.on_sync_pending(Rc::new(move || bump.set(bump.get() + 1))).unwrap();
    (count, off)
}

fn close(k: &Kernel, doc: &Rc<dyn DocumentHandle>) {
    k.wait(&doc.call("close", None, vec![]));
}

fn refuse(entry: &Value) -> Value {
    let none: Vec<Value> =
        entry["change"]["records"].as_array().unwrap().iter().map(|r| r["key"].clone()).collect();
    json!({ "format": "embedpdf/sync-answer", "version": 1, "base": entry["change"]["base"],
            "submissionId": entry["submissionId"], "records": [], "none": none, "resources": {} })
}

// ts: packages/engine/main/test/sync-recovery.test.ts:48
#[test]
fn a_node_file_restores_offline_across_runtimes_and_isolates_the_same_document_by_account_and_layer()
 {
    // One runtime natively, and the first document closes where upstream
    // destroys its engine: one kernel thread holds one viewer engine.
    let k = Kernel::new();
    let engine = engine(&k);
    let directory = TempDir::new("node-file");
    let open = |user: &str| {
        let mut options = with_storage(FileStorage::on_disk(&directory.0));
        options["identity"] = json!({ "userId": user });
        k.open(&engine, hello_world(), options)
    };
    let first = k.wait(&open("ann"));
    let page = first_page(&k, &first);
    let recovery = sync_recovery(&first.id()).unwrap();
    assert_eq!(recovery.state(), RecoveryState::Active);
    assert_eq!(reason(&k.refusal(&open("ann"))).as_deref(), Some("storage-busy"));
    let other = k.wait(&open("bob"));
    assert!(pending(&k, &other).is_empty());
    close(&k, &other);
    k.wait(&create(&first, page));
    let waiting = pending(&k, &first);
    let layer = k.wait(&first.call("downloadLayer", None, vec![]));
    let layer = HostTable::take(layer["$hostBytes"].as_u64().unwrap()).unwrap();
    close(&k, &first);
    assert_eq!(recovery.state(), RecoveryState::Closed);
    let input = json!({ "$host": HostTable::put(hello_world()),
                        "layer": { "$host": HostTable::put(layer) } });
    let overlay =
        k.wait(&engine.open(input, Some(with_storage(FileStorage::on_disk(&directory.0)))));
    assert!(pending(&k, &overlay).is_empty());
    close(&k, &overlay);
    let again = k.wait(&open("ann"));
    let (wake, _off) = sender(&again);
    k.run();
    assert_eq!(wake.get(), 1);
    assert!(same_json(&json!(pending(&k, &again)), &json!(waiting)));
    k.wait(&again.call("sync.answer", None, vec![refuse(&waiting[0])]));
    close(&k, &again);
    let third = k.wait(&open("ann"));
    assert!(pending(&k, &third).is_empty());
    let listed = k.wait(&third.call("page.annotations.list", Some(page), vec![]));
    assert_eq!(listed["annotations"], json!([]));
    close(&k, &third);
}

// ts: packages/engine/main/test/sync-recovery.test.ts:104
#[test]
fn only_an_identified_server_writer_with_current_access_can_touch_the_store() {
    let k = Kernel::new();
    let engine = k.engine(json!({}), Some(vec!["*".into()]));
    let store = Store::new();
    let open = |options: Value| {
        let mut options = options;
        options["syncStorage"] = register_storage(store.storage());
        k.open(&engine, hello_world(), options)
    };
    let ann = json!({ "userId": "ann" });
    for invalid in [
        json!({}),
        json!({ "sync": "server" }),
        json!({ "sync": "client", "identity": ann, "scope": ["*"] }),
        json!({ "sync": "server", "identity": { "userId": "  " }, "scope": ["*"] }),
    ] {
        let error = k.refusal(&open(invalid));
        assert_eq!(code(&error), "InvalidArg");
        assert_eq!(error.message, "syncStorage requires server order and identity.userId");
    }
    let refused =
        k.refusal(&open(json!({ "sync": "server", "identity": ann, "scope": ["doc.open"] })));
    assert_eq!(code(&refused), "Forbidden", "{refused:?}");
    assert!(store.acquired.borrow().is_empty());
    let ordinary = k.wait(&k.open(
        &engine,
        hello_world(),
        json!({ "sync": "server", "identity": ann, "scope": ["*"] }),
    ));
    assert!(sync_recovery(&ordinary.id()).is_none());
    assert_eq!(ordinary.sync_recovery(), Value::Null);
    close(&k, &ordinary);
    let doc = k.wait(&open(json!({ "sync": "server", "identity": ann, "scope": ["*"] })));
    let snapshot = k.wait(&doc.call("sync.snapshot", None, vec![]));
    let acquired = store.acquired.borrow()[0].clone();
    assert_eq!(acquired.user_id, "ann");
    assert_eq!(serde_json::to_value(&acquired.base).unwrap(), snapshot["base"]);
    assert_eq!(doc.sync_recovery()["state"], "active");
    close(&k, &doc);
    assert_eq!(store.releases.get(), 1);
}

// ts: packages/engine/main/test/sync-recovery.test.ts:133
#[test]
fn recovery_deadlines_are_validated_before_acquiring_a_slot() {
    let k = Kernel::new();
    let engine = engine(&k);
    let store = Store::new();
    for field in 0..3 {
        for ms in [0.0, -1.0, 0.1, f64::INFINITY, 2_147_483_648.0] {
            let mut bad = StorageTimeouts::default();
            match field {
                0 => bad.storage_timeout_ms = ms,
                1 => bad.worker_timeout_ms = ms,
                _ => bad.retry_decision_timeout_ms = ms,
            }
            store.timeouts.set(bad);
            let error = k.refusal(&k.open(&engine, hello_world(), with_storage(store.storage())));
            assert_eq!(code(&error), "InvalidArg");
            assert_eq!(error.message, "sync: invalid recovery timeout");
        }
    }
    assert!(store.acquired.borrow().is_empty());
}

// ts: packages/engine/main/test/sync-recovery.test.ts:156
#[test]
fn recovery_keeps_the_file_permissions_and_explicit_overrides_on_native() {
    let k = Kernel::new();
    let engine = k.engine(json!({ "userId": "ann" }), None);
    let pdf = upstream_fixture("uscis-i-140-protected.pdf");
    let open = |scope: Option<Value>| {
        let mut options =
            json!({ "sync": "server", "syncStorage": register_storage(Store::new().storage()) });
        if let Some(scope) = scope {
            options["scope"] = scope;
        }
        k.open(&engine, pdf.clone(), options)
    };
    let doc = k.wait(&open(None));
    let page = first_page(&k, &doc);
    assert!(doc.security().allows("doc.annotate.modify"));
    assert!(!doc.security().allows("doc.text.copy"));
    let rotate = doc.call(
        "pages.rotate",
        None,
        vec![json!([{ "kind": "objectNumber", "objectNumber": page }]), json!(90)],
    );
    assert_eq!(code(&k.refusal(&rotate)), "Forbidden");
    close(&k, &doc);
    let admin = k.wait(&open(Some(json!(["*"]))));
    let rotate = admin.call(
        "pages.rotate",
        None,
        vec![json!([{ "kind": "objectNumber", "objectNumber": page }]), json!(90)],
    );
    k.wait(&rotate);
    k.settle(&admin.call("close", None, vec![])).ok();
}

// ts: packages/engine/main/test/sync-recovery.test.ts:186
#[test]
fn a_file_denying_comments_refuses_recovery_before_storage_at_open() {
    a_file_denying_comments_refuses_recovery_before_storage(true);
}

// ts: packages/engine/main/test/sync-recovery.test.ts:186
#[test]
fn a_file_denying_comments_refuses_recovery_before_storage_at_unlock() {
    a_file_denying_comments_refuses_recovery_before_storage(false);
}

fn a_file_denying_comments_refuses_recovery_before_storage(at_open: bool) {
    let k = Kernel::new();
    let engine = k.engine(json!({ "userId": "ann" }), None);
    let store = Store::new();
    let mut options = json!({ "sync": "server", "syncStorage": register_storage(store.storage()) });
    if at_open {
        options["password"] = json!("1234");
    }
    let opening = k.open(&engine, upstream_fixture("encrypted.pdf"), options);
    let denied = if at_open {
        k.refusal(&opening)
    } else {
        let doc = k.wait(&opening);
        k.refusal(&doc.security().unlock(json!({ "password": "1234" })))
    };
    assert_eq!(code(&denied), "Forbidden", "{denied:?}");
    assert!(store.acquired.borrow().is_empty());
}

// ts: packages/engine/main/test/sync-recovery.test.ts:207
#[test]
fn password_retries_leave_storage_untouched_until_access_is_known_then_reads_wait_for_the_claim() {
    let k = Kernel::new();
    let engine = engine(&k);
    let store = Store::new();
    let doc =
        k.wait(&k.open(&engine, upstream_fixture("encrypted.pdf"), with_storage(store.storage())));
    let recovery = sync_recovery(&doc.id()).unwrap();
    assert_eq!(recovery.state(), RecoveryState::Opening);
    let wrong = doc.security().unlock(json!({ "password": "invalid" }));
    assert_eq!(code(&k.refusal(&wrong)), "DocPasswordIncorrect");
    assert!(store.acquired.borrow().is_empty());
    let (started, start) = gate();
    let (claim, resume) = gate();
    let start = std::cell::RefCell::new(Some(start));
    store.commit_once.borrow_mut().push_back(Box::new(move |_, _| {
        if let Some(start) = start.borrow_mut().take() {
            start.resolve(());
        }
        Promise::spawn(async move {
            claim.await?;
            Ok(StorageDecision::Stored)
        })
    }));
    let unlocking = doc.security().unlock(json!({ "password": "5678" }));
    k.wait(&started);
    let reading = doc.call("pages.list", None, vec![]);
    k.idle();
    assert!(reading.peek().is_none());
    resume.resolve(());
    k.wait(&unlocking);
    k.wait(&reading);
    assert_eq!(recovery.state(), RecoveryState::Active);
    close(&k, &doc);
    assert_eq!(store.releases.get(), 1);
}

/// `a %s checkpoint or claim leaves the slot reusable`.
fn a_checkpoint_or_claim_leaves_the_slot_reusable(failure: &str) {
    let k = Kernel::new();
    let engine = engine(&k);
    let store = Store::new();
    store.timeouts.set(StorageTimeouts {
        storage_timeout_ms: if failure == "timeout" { 60.0 } else { 5000.0 },
        ..StorageTimeouts::default()
    });
    store.require_existing.set(failure == "missing");
    let expected = match failure {
        "missing" => "missing-checkpoint",
        "newer" => "unsupported-version",
        "rejected" | "aborted" => "storage-unavailable",
        "stale" => "stale-checkpoint",
        _ => "storage-timeout",
    };
    match failure {
        "newer" => {
            let mut newer = store.read(&some_scope()).unwrap_or_else(empty_checkpoint);
            newer.version = 9;
            store
                .load_once
                .borrow_mut()
                .push_back(Box::new(move || Promise::resolved(Some(newer))));
        }
        "rejected" => store
            .load_once
            .borrow_mut()
            .push_back(Box::new(|| Promise::rejected(epdf_kernel::Error::new("disk")))),
        "stale" => store.answer_once(StorageDecision::Stale),
        "aborted" => store.answer_once(StorageDecision::Aborted),
        "timeout" => store.load_once.borrow_mut().push_back(Box::new(|| Promise::pending().0)),
        _ => {}
    }
    let opening = k.open(&engine, hello_world(), with_storage(store.storage()));
    if failure == "timeout" {
        k.until(|| store.loads.get() == 1);
        k.advance(60.0);
    }
    let error = k.refusal(&opening);
    assert_eq!(reason(&error).as_deref(), Some(expected), "{error:?}");
    assert_eq!(store.releases.get(), 1);
    let claims = store.claims.borrow().len();
    assert_eq!(claims, usize::from(failure == "stale" || failure == "aborted"));
    store.require_existing.set(false);
    let doc = k.wait(&k.open(&engine, hello_world(), with_storage(store.storage())));
    close(&k, &doc);
    assert_eq!(store.releases.get(), 2);
}

fn some_scope() -> epdf_engine::sync::SyncCheckpointScope {
    epdf_engine::sync::SyncCheckpointScope {
        base: common::memory_storage::some_base(),
        user_id: "ann".into(),
    }
}

fn empty_checkpoint() -> epdf_engine::sync::SyncCheckpoint {
    epdf_engine::sync::SyncCheckpoint {
        format: epdf_engine::sync::SYNC_CHECKPOINT_FORMAT.into(),
        version: 1,
        base: common::memory_storage::some_base(),
        user_id: "ann".into(),
        generation: "g".into(),
        effective: Vec::new(),
        kept_aside: Vec::new(),
        pending: Vec::new(),
        resources: Default::default(),
    }
}

// ts: packages/engine/main/test/sync-recovery.test.ts:241
#[test]
fn a_missing_checkpoint_or_claim_leaves_the_slot_reusable() {
    a_checkpoint_or_claim_leaves_the_slot_reusable("missing");
}

// ts: packages/engine/main/test/sync-recovery.test.ts:241
#[test]
fn a_newer_checkpoint_or_claim_leaves_the_slot_reusable() {
    a_checkpoint_or_claim_leaves_the_slot_reusable("newer");
}

// ts: packages/engine/main/test/sync-recovery.test.ts:241
#[test]
fn a_rejected_checkpoint_or_claim_leaves_the_slot_reusable() {
    a_checkpoint_or_claim_leaves_the_slot_reusable("rejected");
}

// ts: packages/engine/main/test/sync-recovery.test.ts:241
#[test]
fn a_stale_checkpoint_or_claim_leaves_the_slot_reusable() {
    a_checkpoint_or_claim_leaves_the_slot_reusable("stale");
}

// ts: packages/engine/main/test/sync-recovery.test.ts:241
#[test]
fn a_aborted_checkpoint_or_claim_leaves_the_slot_reusable() {
    a_checkpoint_or_claim_leaves_the_slot_reusable("aborted");
}

// ts: packages/engine/main/test/sync-recovery.test.ts:241
#[test]
fn a_timeout_checkpoint_or_claim_leaves_the_slot_reusable() {
    a_checkpoint_or_claim_leaves_the_slot_reusable("timeout");
}

/// `a late acquisition after %s releases its lock without a read`.
fn a_late_acquisition_releases_its_lock_without_a_read(outcome: &str) {
    let k = Kernel::new();
    let engine = engine(&k);
    let store = Store::new();
    store.timeouts.set(StorageTimeouts {
        storage_timeout_ms: if outcome == "timeout" { 45.0 } else { 5000.0 },
        ..StorageTimeouts::default()
    });
    let (entered, enter) = gate();
    let (late, resume) = gate();
    store.acquire_once.borrow_mut().push_back(Box::new(move |_| {
        enter.resolve(());
        Promise::spawn(async move {
            late.await?;
            Ok(true)
        })
    }));
    let opening = k.open(&engine, hello_world(), with_storage(store.storage()));
    k.wait(&entered);
    let destroyed = match outcome {
        "abort" => {
            opening.abort(None);
            None
        }
        "shutdown" => Some(engine.destroy()),
        _ => {
            k.advance(45.0);
            None
        }
    };
    let error = k.refusal(&opening);
    if outcome == "timeout" {
        assert_eq!(reason(&error).as_deref(), Some("storage-timeout"));
    } else {
        assert!(error.is_abort(), "{error:?}");
    }
    if let Some(destroyed) = destroyed {
        k.settle(&destroyed).ok();
    }
    resume.resolve(());
    k.idle();
    assert_eq!(store.releases.get(), 1);
    assert_eq!(store.loads.get(), 0);
}

// ts: packages/engine/main/test/sync-recovery.test.ts:280
#[test]
fn a_late_acquisition_after_abort_releases_its_lock_without_a_read() {
    a_late_acquisition_releases_its_lock_without_a_read("abort");
}

// ts: packages/engine/main/test/sync-recovery.test.ts:280
#[test]
fn a_late_acquisition_after_shutdown_releases_its_lock_without_a_read() {
    a_late_acquisition_releases_its_lock_without_a_read("shutdown");
}

// ts: packages/engine/main/test/sync-recovery.test.ts:280
#[test]
fn a_late_acquisition_after_timeout_releases_its_lock_without_a_read() {
    a_late_acquisition_releases_its_lock_without_a_read("timeout");
}

// ts: packages/engine/main/test/sync-recovery.test.ts:310
#[test]
fn closing_a_document_waits_for_an_in_flight_storage_retry_before_releasing_the_slot() {
    let k = Kernel::new();
    let engine = engine(&k);
    let store = Store::new();
    let doc = k.wait(&k.open(&engine, hello_world(), with_storage(store.storage())));
    let recovery = sync_recovery(&doc.id()).unwrap();
    let page = first_page(&k, &doc);
    store.answer_once(StorageDecision::Aborted);
    store.answer_once(StorageDecision::Aborted);
    let error = k.refusal(&create(&doc, page));
    assert_eq!(common::kernel::outcome(&error).as_deref(), Some("aborted"));
    assert!(recovery.can_retry());
    let (wait, resume) = gate();
    store.commit_once.borrow_mut().push_back(Box::new(move |_, _| {
        Promise::spawn(async move {
            wait.await?;
            Ok(StorageDecision::Stored)
        })
    }));
    let retry = recovery.retry();
    let closing = doc.call("close", None, vec![]);
    k.idle();
    assert_eq!(store.releases.get(), 0);
    resume.resolve(());
    k.wait(&retry);
    k.wait(&closing);
    assert_eq!(store.releases.get(), 1);
    assert_eq!(recovery.state(), RecoveryState::Closed);
    assert_eq!(code(&k.refusal(&recovery.retry())), "Conflict");
}

// ts: packages/engine/main/test/sync-recovery.test.ts:339
#[test]
fn release_failures_report_an_error_without_stranding_another_open_of_the_same_id() {
    let k = Kernel::new();
    let engine = engine(&k);
    let store = Store::new();
    store.failing_releases.set(1);
    let doc = k.wait(&k.open(&engine, hello_world(), with_storage(store.storage())));
    let error = k.refusal(&doc.call("close", None, vec![]));
    assert_eq!(reason(&error).as_deref(), Some("storage-release-failed"));
    let other =
        k.wait(&k.open(&engine, hello_world(), json!({ "sync": "server", "scope": ["*"] })));
    close(&k, &other);
}

// ts: packages/engine/main/test/sync-recovery.test.ts:353
#[test]
fn a_recovery_copy_preserves_the_signed_revisions_and_both_approval_signatures() {
    let k = Kernel::new();
    let engine = engine(&k);
    let store = Store::new();
    let original = upstream_fixture("signed_two_approvals.pdf");
    let doc = k.wait(&k.open(&engine, original.clone(), with_storage(store.storage())));
    let page = first_page(&k, &doc);
    store.commit_always.set(Some(StorageDecision::Aborted));
    let error = k.refusal(&create(&doc, page));
    assert_eq!(common::kernel::outcome(&error).as_deref(), Some("aborted"));
    let copy = k.wait(&sync_recovery(&doc.id()).unwrap().download_copy());
    assert_eq!(&copy[..original.len()], &original[..]);
    let reopened = k.wait(&k.open(&engine, copy, json!({ "scope": ["*"] })));
    let signatures = k.wait(&reopened.call("signatures.list", None, vec![]));
    assert_eq!(signatures["signatures"].as_array().map(Vec::len), Some(2), "{signatures}");
    let error = k.refusal(&doc.call("close", None, vec![]));
    assert_eq!(reason(&error).as_deref(), Some("recovery-required"));
}

// ts: packages/engine/main/test/sync-recovery.test.ts:377
#[test]
fn a_change_of_base_releases_the_old_claim_and_recovery_waits_for_reopen() {
    let k = Kernel::new();
    let engine = engine(&k);
    let store = Store::new();
    let doc = k.wait(&k.open(&engine, hello_world(), with_storage(store.storage())));
    let recovery = sync_recovery(&doc.id()).unwrap();
    let blank = json!({ "size": { "width": 150, "height": 150 } });
    k.wait(&doc.call("pages.insertBlank", None, vec![blank]));
    assert_eq!(recovery.state(), RecoveryState::Reopen);
    assert!(!recovery.can_download_copy());
    let error = k.refusal(&recovery.download_copy());
    assert_eq!(reason(&error).as_deref(), Some("no-recovery-copy"));
    let saved = k.wait(&doc.call("download", None, vec![]));
    assert!(!HostTable::take(saved["$hostBytes"].as_u64().unwrap()).unwrap().is_empty());
    assert_eq!(store.releases.get(), 1);
    let error = k.refusal(&doc.call("sync.snapshot", None, vec![]));
    assert_eq!(reason(&error).as_deref(), Some("needs-new-base"));
    close(&k, &doc);
    assert_eq!(store.releases.get(), 1);
}

// ts: packages/engine/main/test/sync-restore.test.ts:82
#[test]
fn the_first_read_restores_an_out_of_order_answer_and_a_sender_from_another_view_hears_of_it() {
    // The main-thread half: what the reopen restored wakes a sender that
    // listens after the open, once, on a later turn, and no event tells of
    // the restore (the record outcome is `E: sync_restore.rs`).
    let k = Kernel::new();
    let engine = engine(&k);
    let store = Store::new();
    let doc = k.wait(&k.open(&engine, hello_world(), with_storage(store.storage())));
    let page = first_page(&k, &doc);
    k.wait(&create(&doc, page));
    close(&k, &doc);
    let again = k.wait(&k.open(&engine, hello_world(), with_storage(store.storage())));
    let changes = Rc::new(Cell::new(0));
    let bump = changes.clone();
    let _events = again.subscribe(Rc::new(move |_| bump.set(bump.get() + 1)));
    let (heard, _off) = sender(&again);
    assert_eq!(heard.get(), 0);
    k.run();
    assert_eq!(heard.get(), 1);
    assert_eq!(changes.get(), 0);
    assert_eq!(pending(&k, &again).len(), 1);
}

/// A checkpoint `ann` stored for an encrypted file, and its store.
fn stored_encrypted(k: &Kernel, engine: &NativeEngine) -> Rc<Store> {
    let store = Store::new();
    let mut options = with_storage(store.storage());
    options["password"] = json!("5678");
    let doc = k.wait(&k.open(engine, upstream_fixture("encrypted.pdf"), options));
    let page = first_page(k, &doc);
    k.wait(&create(&doc, page));
    close(k, &doc);
    store
}

// ts: packages/engine/main/test/sync-restore.test.ts:306
#[test]
fn unlock_restores_once_after_a_wrong_password_and_wakes_an_existing_sender() {
    let k = Kernel::new();
    let engine = engine(&k);
    let store = stored_encrypted(&k, &engine);
    let again =
        k.wait(&k.open(&engine, upstream_fixture("encrypted.pdf"), with_storage(store.storage())));
    // A sender may listen before the unlock: the restore's work wakes it.
    let heard = Rc::new(Cell::new(0));
    let bump = heard.clone();
    let _listened = again.on_sync_pending(Rc::new(move || bump.set(bump.get() + 1))).unwrap();
    let wrong = again.security().unlock(json!({ "password": "incorrect" }));
    assert_eq!(code(&k.refusal(&wrong)), "DocPasswordIncorrect");
    let owner = again.security().unlock(json!({ "password": "1234", "mode": "owner" }));
    assert_eq!(code(&k.refusal(&owner)), "DocPasswordIncorrect");
    assert_eq!(heard.get(), 0);
    assert_eq!(store.claims.borrow().len(), 1);
    k.wait(&again.security().unlock(json!({ "password": "5678", "mode": "owner" })));
    let (late, _off) = sender(&again);
    k.run();
    assert_eq!(heard.get(), 1);
    assert_eq!(late.get(), 1);
    assert_eq!(store.claims.borrow().len(), 2, "one restore, one claim");
    let entry = pending(&k, &again).remove(0);
    let accept = json!({ "format": "embedpdf/sync-answer", "version": 1,
        "base": entry["change"]["base"], "submissionId": entry["submissionId"],
        "records": entry["change"]["records"], "none": [], "resources": {} });
    k.wait(&again.call("sync.answer", None, vec![accept]));
    assert!(pending(&k, &again).is_empty());
}

// ts: packages/engine/main/test/sync-restore.test.ts:342
#[test]
fn a_failed_restore_leaves_the_same_id_reusable_and_the_saved_generation_intact() {
    let k = Kernel::new();
    let engine = engine(&k);
    let store = Store::new();
    let doc = k.wait(&k.open(&engine, hello_world(), with_storage(store.storage())));
    let page = first_page(&k, &doc);
    k.wait(&create(&doc, page));
    close(&k, &doc);
    let saved = store.generation.borrow().clone();
    let mut options = with_storage(store.storage());
    options["identity"] = json!({ "userId": "other" });
    let scope = store.acquired.borrow()[0].clone();
    let ann = store.read(&scope).unwrap();
    store.load_once.borrow_mut().push_back(Box::new(move || Promise::resolved(Some(ann))));
    let error = k.refusal(&k.open(&engine, hello_world(), options));
    assert_eq!(code(&error), "Forbidden", "{error:?}");
    assert_eq!(*store.generation.borrow(), saved);
    assert_eq!(store.releases.get(), 2);
    let again = k.wait(&k.open(&engine, hello_world(), with_storage(store.storage())));
    assert_eq!(pending(&k, &again).len(), 1);
}

// ts: packages/engine/main/test/sync-restore.test.ts:446
#[test]
fn a_parked_open_rechecks_the_writer_at_unlock_and_cannot_expose_the_pdf_on_failure() {
    let k = Kernel::new();
    let engine = engine(&k);
    let store = stored_encrypted(&k, &engine);
    let scope = store.acquired.borrow()[0].clone();
    let ann = store.read(&scope).unwrap();
    store.load_once.borrow_mut().push_back(Box::new(move || Promise::resolved(Some(ann))));
    let mut options = with_storage(store.storage());
    options["identity"] = json!({ "userId": "other" });
    let denied = k.wait(&k.open(&engine, upstream_fixture("encrypted.pdf"), options));
    let error = k.refusal(&denied.security().unlock(json!({ "password": "5678" })));
    assert_eq!(code(&error), "Forbidden", "{error:?}");
    let error = k.refusal(&denied.call("pages.list", None, vec![]));
    assert_eq!(code(&error), "DocNotOpen");
    assert_eq!(error.message, "sync: restore failed");
    k.settle(&denied.call("close", None, vec![])).ok();
    let mut options = with_storage(store.storage());
    options["password"] = json!("5678");
    let again = k.wait(&k.open(&engine, upstream_fixture("encrypted.pdf"), options));
    assert_eq!(pending(&k, &again).len(), 1);
}

// `LocalDocumentSync.apply` checks `assertIncoming` before it reads its
// input (packages/engine/main/src/document/LocalDocumentSync.ts:354 at
// 401af2f8db): a handle that may not take another person's edits hears
// so, whatever it sent.
#[test]
fn apply_refuses_a_handle_without_the_incoming_rights_before_reading_its_input() {
    let k = Kernel::new();
    let scope = ["doc.open", "doc.annotate.read", "doc.download"].map(String::from).to_vec();
    let engine = k.engine(json!({ "userId": "ann" }), Some(scope));
    for order in ["server", "client"] {
        let doc = k.wait(&k.open(&engine, hello_world(), json!({ "sync": order })));
        let error = k.refusal(&doc.call("sync.apply", None, vec![json!({ "not": "a change" })]));
        assert_eq!(code(&error), "Forbidden", "{order}: {error:?}");
        close(&k, &doc);
    }
}

// Review fix (CU-C5b I1): an unlock refused while a second one waits in
// line lets go of its own check only; the second resolves and later calls
// run. The wait is bounded: `idle` returns once nothing arrives for a while.
#[test]
fn two_unlocks_in_one_turn_wrong_then_right_both_settle_and_later_calls_run() {
    let k = Kernel::new();
    let engine = engine(&k);
    let store = Store::new();
    let doc =
        k.wait(&k.open(&engine, upstream_fixture("encrypted.pdf"), with_storage(store.storage())));
    let wrong = doc.security().unlock(json!({ "password": "invalid" }));
    let right = doc.security().unlock(json!({ "password": "5678" }));
    k.idle();
    let refused = wrong.peek().expect("the wrong unlock settled");
    assert_eq!(code(&refused.unwrap_err()), "DocPasswordIncorrect");
    assert!(right.peek().expect("the right unlock settled").is_ok());
    let reading = doc.call("pages.list", None, vec![]);
    k.idle();
    assert!(reading.peek().expect("a later read ran").is_ok());
    assert_eq!(sync_recovery(&doc.id()).unwrap().state(), RecoveryState::Active);
    close(&k, &doc);
    assert_eq!(store.releases.get(), 1);
}
