//! A candidate's digest is no longer reproducible (upstream #1212): every
//! signing's revision holds 16 new random bytes, the second half of the
//! trailer's `/ID`. Ports `runCandidateDigestTests` of
//! `packages/engine/core/src/conformance/runSignatureConformance.ts`: what it
//! compares, and only that. The new half comes from the runtime's save
//! (PDFium), as it does for the TypeScript engine over the same runtime.

use epdf_engine::host::Host;
use serde_json::{Value, json};

mod common;
use common::{
    sig_call, sig_call_bytes, sig_call_with_payload, sig_list, sig_open_fixture_with, sig_prepare,
};

const FIX: &str = "packages/engine/main/test/fixtures";
/// A DER `SEQUENCE`: what a completion takes as a CMS, without judging it.
const PLACEHOLDER_CMS: [u8; 8] = [0x30, 0x06, 0x02, 0x01, 0x01, 0x02, 0x01, 0x02];
/// RC4 (user password `âge`) has no IV: without a new `/ID` half, two
/// candidates of it are the same bytes.
const ENCRYPTED: &str = "encrypted_hello_world_r3.pdf";
const PASSWORD: &str = "\u{e2}ge";
const UNSIGNED: &str = "unsigned_sigfield.pdf";

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn signature_input() -> Value {
    json!({
        "field": { "kind": "fqn", "name": "sig" },
        "subFilter": "ETSI.CAdES.detached",
        "digest": "sha256",
        "signer": { "reason": "conformance", "signedAt": "2026-12-03T12:00:00Z" },
    })
}

fn timestamp_input() -> Value {
    json!({ "kind": "timestamp", "digest": "sha256" })
}

/// `name` opened with every permission (`EVERY_PERMISSION`), as the
/// conformance suite opens it.
fn open(host: &mut Host, name: &str, password: Option<&str>) -> String {
    let extra = match password {
        Some(password) => json!({ "password": password, "scope": ["*"] }),
        None => json!({ "scope": ["*"] }),
    };
    sig_open_fixture_with(host, &format!("{FIX}/{name}"), extra)
}

/// Prepares `input` twice in one session, cancelling each, and answers both
/// digests.
fn two_digests(host: &mut Host, doc: &str, input: &Value) -> Vec<String> {
    (0..2)
        .map(|_| {
            let (prepared, digest) = sig_prepare(
                host,
                json!({ "kind": "signatures.prepare", "docId": doc, "input": input }),
            );
            let cancelled = sig_call(
                host,
                json!({ "kind": "signatures.cancel", "docId": doc, "signingId": prepared["signingId"] }),
            );
            assert_eq!(cancelled["result"]["status"], "cancelled", "{cancelled}");
            hex(&digest)
        })
        .collect()
}

/// Signs a fresh session of `name` with the placeholder CMS and answers the
/// signed file, as `doc.download()` writes it (incremental).
fn signed(name: &str, input: Value, password: Option<&str>) -> Vec<u8> {
    let mut host = Host::new();
    let doc = open(&mut host, name, password);
    let (prepared, _) = sig_prepare(
        &mut host,
        json!({ "kind": "signatures.prepare", "docId": doc, "input": input }),
    );
    let completed = sig_call_with_payload(
        &mut host,
        json!({ "kind": "signatures.complete", "docId": doc,
            "input": { "signingId": prepared["signingId"], "expectedVersion": prepared["expectedVersion"] } }),
        PLACEHOLDER_CMS.to_vec(),
    );
    assert_eq!(completed["result"]["status"], "completed", "{completed}");
    sig_call_bytes(
        &mut host,
        json!({ "kind": "document.saveBuffer", "docId": doc, "mode": "incremental" }),
    )
}

/// `lastFileIdentifier`: the newest trailer's `/ID` as lowercase hex,
/// (permanent, changing).
fn last_file_identifier(bytes: &[u8]) -> Option<(String, String)> {
    let text: String = bytes.iter().map(|&b| b as char).collect();
    let mut found = None;
    let mut from = 0;
    while let Some(at) = text[from..].find("/ID") {
        let start = from + at + 3;
        found = file_identifier_at(&text[start..]).or(found);
        from = start;
    }
    found
}

/// `\s*\[\s*<hex>\s*<hex>\s*\]` at the start of `text`.
fn file_identifier_at(text: &str) -> Option<(String, String)> {
    let hex_string = |text: &str| -> Option<(String, usize)> {
        let rest = text.trim_start();
        let skipped = text.len() - rest.len();
        let body = rest.strip_prefix('<')?;
        let end = body.find('>')?;
        let value = &body[..end];
        if !value.chars().all(|c| c.is_ascii_hexdigit() || c.is_whitespace()) {
            return None;
        }
        let clean = value.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_lowercase();
        Some((clean, skipped + 1 + end + 1))
    };
    let rest = text.trim_start().strip_prefix('[')?;
    let (permanent, used) = hex_string(rest)?;
    let rest = &rest[used..];
    let (changing, used) = hex_string(rest)?;
    rest[used..].trim_start().starts_with(']').then_some((permanent, changing))
}

fn is_hex_32(text: &str) -> bool {
    text.len() == 32 && text.chars().all(|c| c.is_ascii_hexdigit())
}

#[test]
fn two_candidates_from_the_same_inputs_and_signing_time_differ() {
    let mut host = Host::new();
    let doc = open(&mut host, UNSIGNED, None);
    let signatures = two_digests(&mut host, &doc, &signature_input());
    assert_ne!(signatures[0], signatures[1]);
    let stamps = two_digests(&mut host, &doc, &timestamp_input());
    assert_ne!(stamps[0], stamps[1]);
}

#[test]
fn two_candidates_of_an_encrypted_file_differ_too() {
    let mut host = Host::new();
    let doc = open(&mut host, ENCRYPTED, Some(PASSWORD));
    let digests = two_digests(&mut host, &doc, &timestamp_input());
    assert_ne!(digests[0], digests[1]);
}

#[test]
fn a_signed_revision_gets_a_new_second_half_of_its_id_and_an_encrypted_file_keeps_its_first() {
    let first = last_file_identifier(&signed(UNSIGNED, signature_input(), None)).unwrap();
    let second = last_file_identifier(&signed(UNSIGNED, signature_input(), None)).unwrap();
    assert!(is_hex_32(&first.1), "{first:?}");
    assert!(is_hex_32(&second.1), "{second:?}");
    assert_ne!(first.1, second.1);

    let original =
        std::fs::read(test_support::workspace_root().join(format!("{FIX}/{ENCRYPTED}"))).unwrap();
    let base = last_file_identifier(&original).unwrap();
    let files = [
        signed(ENCRYPTED, timestamp_input(), Some(PASSWORD)),
        signed(ENCRYPTED, timestamp_input(), Some(PASSWORD)),
    ];
    let a = last_file_identifier(&files[0]).unwrap();
    let b = last_file_identifier(&files[1]).unwrap();
    assert_eq!(a.0, base.0);
    assert_eq!(b.0, base.0);
    assert_ne!(a.1, base.1);
    assert_ne!(a.1, b.1);

    // The file key comes from the first half: the signed file opens with its
    // password.
    let mut host = Host::new();
    let doc = "encrypted-stamped";
    sig_call_with_payload(
        &mut host,
        json!({ "kind": "open.fatMem", "docId": doc, "password": PASSWORD }),
        files[0].clone(),
    );
    let pages = sig_call(&mut host, json!({ "kind": "pages.list", "docId": doc }));
    assert!(pages["pageCount"].as_u64().is_some_and(|n| n >= 1), "{pages}");
    let list = sig_list(&mut host, json!({ "kind": "signatures.list", "docId": doc }));
    assert_eq!(list["signatures"].as_array().map(Vec::len), Some(1), "{list}");
}
