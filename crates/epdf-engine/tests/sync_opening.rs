//! A locked document keeps its sync choice through unlock
//! (`packages/engine/main/test/opening.test.ts:38`). `encrypted.pdf` is
//! PDFium's: user password `1234`, owner password `5678`.

mod common;

use common::sync_network::*;
use serde_json::json;

const ENCRYPTED: &str = "packages/engine/main/test/fixtures/encrypted.pdf";

/// `engine.open(encrypted, { scope: ['*'], sync })`, unlocked with the
/// owner password.
fn keeps_its_sync_choice_through_unlock(sync: Option<SyncOrder>) {
    let engine = Engine::default();
    let bytes = test_support::fixture(ENCRYPTED);
    let options = OpenOptions { sync, scope: Some(vec!["*".into()]), ..OpenOptions::default() };
    let mut doc = engine.open("locked", Source::Bytes(&bytes), &options).expect("open");
    doc.call(json!({ "kind": "document.checkPasswordPermissions", "password": "5678" }))
        .expect("unlock");
    assert_eq!(doc.sync.order(), sync);
    if sync == Some(SyncOrder::Server) {
        assert!(doc.pending().unwrap().is_empty());
    }
    if sync.is_some() {
        assert!(doc.snapshot().unwrap().records.is_empty());
    } else {
        let disabled = doc.snapshot().unwrap_err();
        assert_eq!(disabled.details.unwrap()["reason"], "sync-disabled");
    }
}

#[test]
fn a_locked_document_keeps_its_sync_choice_undefined_through_unlock() {
    // ts: packages/engine/main/test/opening.test.ts:39
    keeps_its_sync_choice_through_unlock(None);
}

/// The open option has no `undefined` apart from `null` here: both are
/// `None`, and the open sends no `sync`.
#[test]
fn a_locked_document_keeps_its_sync_choice_null_through_unlock() {
    // ts: packages/engine/main/test/opening.test.ts:39
    keeps_its_sync_choice_through_unlock(
        SyncOrder::from_option(Some(&serde_json::Value::Null)).unwrap(),
    );
}

#[test]
fn a_locked_document_keeps_its_sync_choice_client_through_unlock() {
    // ts: packages/engine/main/test/opening.test.ts:39
    keeps_its_sync_choice_through_unlock(Some(SyncOrder::Client));
}

#[test]
fn a_locked_document_keeps_its_sync_choice_server_through_unlock() {
    // ts: packages/engine/main/test/opening.test.ts:39
    keeps_its_sync_choice_through_unlock(Some(SyncOrder::Server));
}
