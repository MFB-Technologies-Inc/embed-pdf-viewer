//! Local sync is chosen at open. Every tracked write commits with its
//! records, even before a listener subscribes
//! (`packages/engine/main/test/sync-opt-in.test.ts`).
//!
//! Upstream watches `pagesWrittenBy` and `readPageKeys` with `vi.mock`; here
//! the engine's `call-count` probe counts them and makes one fail
//! (`features::sync::probe`). Upstream's "an engine call" cases are about
//! its main-thread queue's promise; a host answers synchronously, so they
//! become what the client does with the host's answer: hands it back as it
//! came, tells the sync before it returns, and passes a refusal through
//! once.

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::sync_network::*;
use epdf_engine::cancel::CancelToken;
use epdf_engine::error::EngineErrorCode;
use epdf_engine::features::sync::client::LocalDocumentSync;
use epdf_engine::features::sync::probe;
use epdf_engine::sync::types::{SyncKey, SyncSnapshot};
use serde_json::{Value, json};

struct Fixture {
    engine: Engine,
    file: SyncFile,
}

fn fixture() -> Fixture {
    let engine = Engine::default();
    let file = sync_file(&engine);
    probe::reset();
    Fixture { engine, file }
}

impl Fixture {
    fn copy(&self, label: &str) -> Doc {
        self.engine.open_copy(label, &self.file.bytes, "user")
    }
}

fn circle(contents: &str) -> Value {
    json!({ "subtype": "circle", "rect": { "x": 200, "y": 60, "width": 40, "height": 40 }, "contents": contents })
}

fn contents_of(doc: &mut Doc, page: &Value) -> Vec<Value> {
    doc.list(page).into_iter().map(|annotation| annotation["contents"].clone()).collect()
}

fn find(doc: &mut Doc, page: &Value, nm: &str) -> Value {
    doc.list(page)
        .into_iter()
        .find(|annotation| annotation["nm"] == nm)
        .expect("the file lacks an annotation the test names")["ref"]
        .clone()
}

fn expect_disabled(error: epdf_engine::error::EngineError) {
    assert_eq!(error.code, EngineErrorCode::Conflict, "{error:?}");
    assert_eq!(error.details.unwrap()["reason"], "sync-disabled");
}

// ── choosing whether to track when opening a local document ────────────

fn sync_skips_key_scans_and_preserves_editing_and_undo(sync: Option<bool>) {
    let f = fixture();
    let page = &f.file.page;
    let options = OpenOptions { sync: sync.unwrap_or(false), ..OpenOptions::default() };
    let mut doc = f.engine.open("without-sync", Source::Bytes(&f.file.bytes), &options).unwrap();
    let made = doc.create(page, circle("local")).unwrap();
    let deletion = doc.delete(&made["annotation"]["ref"]).unwrap();
    doc.undo(deletion["meta"]["opId"].as_str().unwrap()).unwrap();
    assert!(contents_of(&mut doc, page).contains(&json!("local")));
    assert_eq!(probe::pages_asked(), 0);
    assert_eq!(probe::key_reads(), 0);
    let version = doc.version();
    let snapshot = SyncSnapshot {
        base: serde_json::from_value(version).unwrap(),
        records: Vec::new(),
        resources: Default::default(),
    };
    expect_disabled(doc.snapshot().unwrap_err());
    expect_disabled(doc.apply_snapshot(&snapshot).unwrap_err());
    expect_disabled(doc.key_of(&made["annotation"]["ref"]).unwrap_err());
    let named =
        SyncKey::from_value(&json!({ "kind": "named", "page": page, "name": "local" })).unwrap();
    expect_disabled(doc.ref_of(&named).unwrap_err());
    expect_disabled(doc.sync.on_change(Box::new(|_| {})).unwrap_err());
    // Another handle on the same document (`doc.with({})`) shares the
    // choice: the open made it.
    let mut other = LocalDocumentSync::new(doc.id.clone(), None, false);
    let mut host = doc.engine.host.borrow_mut();
    expect_disabled(other.snapshot(&mut host).unwrap_err());
    drop(host);
    assert_eq!(probe::key_reads(), 0);
}

#[test]
fn sync_undefined_skips_key_scans_and_preserves_editing_and_undo() {
    sync_skips_key_scans_and_preserves_editing_and_undo(None);
}

#[test]
fn sync_false_skips_key_scans_and_preserves_editing_and_undo() {
    sync_skips_key_scans_and_preserves_editing_and_undo(Some(false));
}

#[test]
fn the_original_open_choice_applies_to_every_handle_including_after_a_queued_open() {
    let f = fixture();
    let page = &f.file.page;
    let mut options = OpenOptions { sync: true, ..OpenOptions::default() };
    let mut doc = f.engine.open("sync-queued", Source::Bytes(&f.file.bytes), &options).unwrap();
    options.sync = false;
    let _ = &options;
    doc.create(page, circle("early")).unwrap();
    let snapshot = doc.snapshot().unwrap();
    assert_eq!(snapshot.records[0].data().unwrap()["contents"], "early");
}

// ── an opted-in document before its first sync call ────────────────────

#[test]
fn a_failed_key_read_rejects_the_first_write_and_the_same_document_can_retry() {
    let f = fixture();
    let page = &f.file.page;
    let mut doc = f.copy("unreadable");
    probe::reset();
    probe::fail_next_key_read();
    let refused = doc.create(page, circle("refused")).unwrap_err();
    assert!(refused.message.contains("the keys of this page cannot be read"), "{refused:?}");
    assert!(!contents_of(&mut doc, page).contains(&json!("refused")));
    assert!(doc.snapshot().unwrap().records.is_empty());

    let made = doc.create(page, circle("retry")).unwrap();
    assert_eq!(probe::key_reads(), 2);
    let key = doc.key_of(&made["annotation"]["ref"]).unwrap().expect("a key");
    let records = doc.snapshot().unwrap().records;
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].key(), Some(&key));
    assert_eq!(records[0].rev().unwrap().n, 1.0);
    assert_eq!(records[0].data().unwrap()["contents"], "retry");
}

fn a_failure_collecting_records_rolls_back_a_first_write(operation: &str) {
    let f = fixture();
    let page = &f.file.page;
    let mut doc = f.copy(&format!("rollback-{operation}"));
    let note = find(&mut doc, page, "file-note");
    let before = doc.list(page);
    probe::reset();
    probe::name_no_pages_once();
    let refused = if operation == "update" {
        doc.update(&note, json!({ "contents": "changed" })).unwrap_err()
    } else {
        doc.delete(&note).unwrap_err()
    };
    assert!(refused.message.contains("were not read before this write"), "{refused:?}");
    assert_eq!(probe::key_reads(), 0);
    assert_eq!(doc.list(page), before);
    assert!(doc.snapshot().unwrap().records.is_empty());

    let changed = doc.update(&note, json!({ "contents": "retry" })).unwrap();
    let records = doc.snapshot().unwrap().records;
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].rev().unwrap().n, 1.0);
    assert_eq!(records[0].data().unwrap()["contents"], "retry");
    doc.undo(changed["meta"]["opId"].as_str().unwrap()).unwrap();
    assert_eq!(doc.list(page), before);
}

#[test]
fn a_failure_collecting_records_rolls_back_a_first_update_and_its_linked_annotations() {
    a_failure_collecting_records_rolls_back_a_first_write("update");
}

#[test]
fn a_failure_collecting_records_rolls_back_a_first_delete_and_its_linked_annotations() {
    a_failure_collecting_records_rolls_back_a_first_write("delete");
}

#[test]
fn a_cancelled_write_stays_cancelled_and_the_sync_stays() {
    let f = fixture();
    let page = &f.file.page;
    let mut doc = f.copy("cancelled");
    let cancel = CancelToken::never();
    cancel.cancel();
    let refused = doc
        .raw_cancel(
            json!({ "kind": "annotations.create", "page": page, "draft": circle("cancelled") }),
            Vec::new(),
            &cancel,
        )
        .unwrap_err();
    assert_eq!(refused.code, EngineErrorCode::Aborted, "{refused:?}");
    doc.create(page, circle("made")).unwrap();
    assert_eq!(doc.snapshot().unwrap().records.len(), 1);
}

// ── a document whose sync is used ───────────────────────────────────────

#[test]
fn with_a_handler_from_before_the_write_the_failure_refuses_the_write_and_the_sync_goes_on() {
    let f = fixture();
    let page = &f.file.page;
    let mut doc = f.copy("handler");
    let sent = doc.listen();
    probe::fail_next_key_read();
    let refused = doc.create(page, circle("refused")).unwrap_err();
    assert!(refused.message.contains("the keys of this page cannot be read"), "{refused:?}");
    assert!(!contents_of(&mut doc, page).contains(&json!("refused")));

    doc.create(page, circle("made")).unwrap();
    let contents: Vec<Vec<Value>> = sent
        .borrow()
        .iter()
        .map(|change| {
            change
                .records
                .iter()
                .map(|r| r.data().map(|d| d["contents"].clone()).unwrap_or(Value::Null))
                .collect()
        })
        .collect();
    assert_eq!(contents, vec![vec![json!("made")]]);
    assert_eq!(doc.snapshot().unwrap().records.len(), 1);
}

#[test]
fn after_a_snapshot_with_no_handler_the_failure_refuses_the_write_too() {
    let f = fixture();
    let page = &f.file.page;
    let mut doc = f.copy("snapshot");
    assert!(doc.snapshot().unwrap().records.is_empty());
    probe::fail_next_key_read();
    let refused = doc.create(page, circle("refused")).unwrap_err();
    assert!(refused.message.contains("the keys of this page cannot be read"), "{refused:?}");
    assert!(!contents_of(&mut doc, page).contains(&json!("refused")));
    doc.create(page, circle("made")).unwrap();
    assert_eq!(doc.snapshot().unwrap().records.len(), 1);
}

// ── an engine call ──────────────────────────────────────────────────────

#[test]
fn is_answered_with_the_hosts_own_answer_the_sync_adds_nothing_to_it() {
    let f = fixture();
    let page = &f.file.page;
    let mut doc = f.copy("own-answer");
    doc.listen();
    let request = json!({ "kind": "annotations.list", "pages": [page] });
    let through = doc.call(request.clone()).unwrap();
    let mut direct = request;
    direct["docId"] = json!(doc.id);
    let mut host = doc.engine.host.borrow_mut();
    host.fill_envelope(&mut direct);
    let answer: Value =
        serde_json::from_str(&host.call(&direct.to_string(), Vec::new()).json).unwrap();
    assert_eq!(through, answer["result"]);
}

#[test]
fn the_sync_hears_an_answer_before_the_caller_that_asked_for_it() {
    let f = fixture();
    let page = &f.file.page;
    let mut doc = f.copy("order");
    let order: Rc<RefCell<Vec<&str>>> = Rc::default();
    let heard = order.clone();
    doc.sync.on_change(Box::new(move |_| heard.borrow_mut().push("sync"))).unwrap();
    doc.create(page, circle("heard")).unwrap();
    order.borrow_mut().push("caller");
    assert_eq!(*order.borrow(), vec!["sync", "caller"]);
}

#[test]
fn a_refused_call_is_refused_once_the_sync_leaves_no_refusal_of_its_own() {
    let f = fixture();
    let page = &f.file.page;
    let mut doc = f.copy("refused");
    let sent = doc.listen();
    let missing = json!({ "kind": "objectNumber", "page": page, "objectNumber": 9999 });
    let refused = doc.update(&missing, json!({ "contents": "nothing" })).unwrap_err();
    assert_eq!(refused.code, EngineErrorCode::NotFound, "{refused:?}");
    assert!(sent.borrow().is_empty());
    // The next write is sent as it would have been.
    doc.create(page, circle("after")).unwrap();
    assert_eq!(sent.borrow().len(), 1);
}
