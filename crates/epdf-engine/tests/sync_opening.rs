//! A locked document keeps its sync choice through unlock
//! (`packages/engine/main/test/opening.test.ts:38`). `encrypted.pdf` is
//! PDFium's: user password `1234`, owner password `5678`.

mod common;

use common::sync_network::*;
use serde_json::json;

const ENCRYPTED: &str = "packages/engine/main/test/fixtures/encrypted.pdf";

#[test]
fn a_locked_document_keeps_its_sync_choice_through_unlock() {
    for sync in [false, true] {
        let engine = Engine::default();
        let bytes = test_support::fixture(ENCRYPTED);
        let options = OpenOptions { sync, scope: Some(vec!["*".into()]), ..OpenOptions::default() };
        let mut doc = engine.open("locked", Source::Bytes(&bytes), &options).expect("open");
        doc.call(json!({ "kind": "document.checkPasswordPermissions", "password": "5678" }))
            .expect("unlock");
        if sync {
            assert!(doc.snapshot().unwrap().records.is_empty());
        } else {
            let disabled = doc.snapshot().unwrap_err();
            assert_eq!(disabled.details.unwrap()["reason"], "sync-disabled");
        }
    }
}
