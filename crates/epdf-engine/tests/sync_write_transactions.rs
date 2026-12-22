//! A failed write on a document that syncs leaves its records, its base and
//! its waiting resources as they were
//! (`packages/engine/main/test/write-transactions.test.ts:201`, `:257`).
//! Upstream forces the failure by making `EPDFLayer_IsInTransaction` throw;
//! here the session arms the same point
//! ([`DocumentSession::force_commit_failure`], as `write_transactions.rs`
//! does). Upstream runs each case on the wasm and the native runtime; this
//! engine has one.

mod common;

use common::sync_network::*;
use epdf_engine::cancel::CancelToken;
use epdf_engine::session::document::CommitFailure;
use epdf_engine::session::registry::SessionKey;
use serde_json::{Value, json};

const HELLO: &str = "packages/engine/main/test/fixtures/hello_world.pdf";

fn rect(x: f64) -> Value {
    json!({ "x": x, "y": 40, "width": 40, "height": 30 })
}

fn open(engine: &Engine) -> (Doc, Value) {
    let bytes = test_support::fixture(HELLO);
    let options = OpenOptions {
        sync: Some(SyncOrder::Client),
        scope: Some(vec!["*".into()]),
        ..OpenOptions::default()
    };
    let mut doc = engine.open("tx", Source::Bytes(&bytes), &options).expect("open");
    let first = doc.first_page();
    (doc, first)
}

/// Arm the commit check of `doc`'s next write to fail.
fn arm(doc: &Doc) {
    let host = doc.engine.host.borrow();
    host.sessions()
        .session(&SessionKey::document(&doc.id))
        .expect("the session")
        .force_commit_failure(CommitFailure::InTransactionCheck);
}

/// Whether the armed failure fired.
fn fired(doc: &Doc) -> bool {
    let host = doc.engine.host.borrow();
    host.sessions()
        .session(&SessionKey::document(&doc.id))
        .expect("the session")
        .pending_commit_failure()
        .is_none()
}

// ts: packages/engine/main/test/write-transactions.test.ts:201
#[test]
fn a_failed_batch_before_the_first_sync_call_preserves_earlier_records_and_can_retry() {
    let engine = Engine::default();
    let (mut doc, first) = open(&engine);
    let note = doc
        .create(&first, json!({ "subtype": "text", "rect": rect(10.0), "contents": "before" }))
        .unwrap()["annotation"]["ref"]
        .clone();
    let before = doc.list(&first);
    let batch = |doc: &mut Doc| {
        doc.raw(
            json!({ "kind": "document.apply", "change": { "ops": [
                { "type": "annotations.update", "ref": note, "patch": { "contents": "after" } },
                { "type": "annotations.create", "page": first, "data": {
                    "subtype": "file-attachment", "rect": rect(50.0), "file": { "name": "child.bin" },
                    "reply": { "to": note } },
                  "resources": { "file": { "payload": 0 } } },
                { "type": "annotations.delete", "ref": note },
            ] }, "opId": "retry-batch" }),
            vec![vec![0, 1, 2, 3]],
        )
    };
    arm(&doc);
    assert!(batch(&mut doc).is_err());
    assert!(fired(&doc));
    assert_eq!(doc.list(&first), before);
    let snapshot = doc.snapshot().unwrap();
    assert_eq!(snapshot.records.len(), 1);
    assert_eq!(snapshot.records[0].rev().unwrap().n, 1.0);
    assert_eq!(snapshot.records[0].data().unwrap()["contents"], "before");
    assert!(snapshot.resources.is_empty());
    assert_eq!(doc.ref_of(snapshot.records[0].key().unwrap()).unwrap(), Some(note.clone()));

    batch(&mut doc).unwrap();
    let retried = doc.snapshot().unwrap();
    assert_eq!(retried.records.len(), 2);
    assert!(retried.records.iter().any(|record| record.key() == snapshot.records[0].key()
        && record.rev().unwrap().n == 2.0
        && record.data().is_none()));
    assert_eq!(retried.resources.values().cloned().collect::<Vec<_>>(), vec![vec![0u8, 1, 2, 3]]);
}

// ts: packages/engine/main/test/write-transactions.test.ts:257
#[test]
fn a_failed_structural_commit_preserves_the_sync_base_and_waiting_resources() {
    let engine = Engine::default();
    let (mut doc, first) = open(&engine);
    let note =
        doc.create(&first, json!({ "subtype": "text", "rect": rect(10.0) })).unwrap()["annotation"]
            ["ref"]
            .clone();
    doc.create_with(
        &first,
        json!({ "subtype": "file-attachment", "rect": rect(50.0), "file": { "name": "note.bin" }, "reply": { "to": note } }),
        &[("file", &[0, 1, 2, 3])],
        None,
    )
    .unwrap();
    doc.delete(&note).unwrap();
    let saved = doc.snapshot().unwrap();
    assert_eq!(saved.resources.len(), 1);
    let insert = json!({ "kind": "document.apply", "change": { "ops": [
        { "type": "pages.insertBlank", "spec": { "size": { "width": 200, "height": 200 } } },
    ] } });
    arm(&doc);
    assert!(doc.call(insert.clone()).is_err());
    assert!(fired(&doc));
    assert_eq!(doc.snapshot().unwrap(), saved);
    let cancel = CancelToken::never();
    cancel.cancel();
    assert!(doc.raw_cancel(insert, Vec::new(), &cancel).is_err());
    assert_eq!(doc.snapshot().unwrap(), saved);
}
