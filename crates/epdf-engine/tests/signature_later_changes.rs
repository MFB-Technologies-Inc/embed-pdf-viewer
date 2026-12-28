//! The `signature-later-changes/` files (545c9f8c4): each adds one thing after a signature, and
//! `observations.json` holds what Acrobat says of every signature in it. The port of
//! `acrobat-later-changes.test.ts`, on the analysis alone: the cryptography is not the engine's.

use std::collections::BTreeMap;

use epdf_engine::host::Host;
use serde_json::{Value, json};

mod common;
use common::{sig_call, sig_list, sig_open_fixture};

const LATER_CHANGES: &str = "packages/engine/main/test/fixtures/signature-later-changes";

fn hex(digest: [u8; 32]) -> String {
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn what_may_follow_a_signature_as_acrobat_judges_it() {
    let dir = test_support::workspace_root().join(LATER_CHANGES);
    let observations: Value =
        serde_json::from_slice(&std::fs::read(dir.join("observations.json")).unwrap()).unwrap();
    let cases = observations["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 21);
    let mut problems = Vec::new();
    for case in cases {
        let file = case["file"].as_str().unwrap();
        let bytes = std::fs::read(dir.join(file)).unwrap();
        assert_eq!(
            json!(hex(pdfium::sha256(&bytes).unwrap())),
            case["sha256"],
            "{file}: not the observed bytes"
        );
        let mut host = Host::new();
        let (doc, _) = sig_open_fixture(&mut host, &format!("{LATER_CHANGES}/{file}"));
        let listed = sig_list(&mut host, json!({ "kind": "signatures.list", "docId": doc }));
        let mut read = BTreeMap::new();
        let mut why = Vec::new();
        for signature in listed["signatures"].as_array().unwrap() {
            if signature["signed"] != json!(true) {
                continue;
            }
            let analysis = sig_call(
                &mut host,
                json!({ "kind": "signatures.analyze", "docId": doc,
                        "input": { "since": { "signatureIndex": signature["index"] },
                                   "until": "persisted" } }),
            )["analysis"]
                .take();
            let verdict = analysis["verdict"].as_str().unwrap();
            let shown =
                if matches!(verdict, "unchanged" | "permitted") { "valid" } else { verdict };
            read.insert(signature["fieldName"].as_str().unwrap().to_string(), shown.to_string());
            why.push(analysis["steps"].to_string());
        }
        // Acrobat's `signatureValidate()`: 4 is valid and trusted, 2 is invalid.
        let expected: BTreeMap<String, String> = case["signatures"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| {
                let shown = if s["status"] == json!(4) { "valid" } else { "forbidden" };
                (s["field"].as_str().unwrap().to_string(), shown.to_string())
            })
            .collect();
        if read != expected {
            problems.push(format!("{file}: read {read:?}, Acrobat {expected:?}"));
            if std::env::var_os("DUMP_ANALYSIS").is_some() {
                problems.extend(why);
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
