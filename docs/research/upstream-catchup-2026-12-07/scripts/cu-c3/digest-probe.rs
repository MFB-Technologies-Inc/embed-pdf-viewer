//! CU-C3 (2026-12-07) probe, not a test of the branch: copied into
//! `crates/epdf-engine/tests/` for one run and removed. Asks the Rust engine the three questions of
//! upstream's `runCandidateDigestTests` (`runSignatureConformance.ts`, #1212): do two candidates
//! of the same inputs differ, also for an encrypted file, and does a signed revision's `/ID` get a
//! new second half while an encrypted file keeps its first. Prints what it finds and asserts
//! nothing, so one run answers all three.

use epdf_engine::host::Host;
use serde_json::{Value, json};

mod common;
use common::{sig_call, sig_call_bytes, sig_call_with_payload, sig_list, sig_open_fixture_with, sig_prepare};

const FIX: &str = "packages/engine/main/test/fixtures";
const PLACEHOLDER_CMS: [u8; 8] = [0x30, 0x06, 0x02, 0x01, 0x01, 0x02, 0x01, 0x02];
const PASSWORD: &str = "\u{e2}ge";

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn signature_input(field: &Value) -> Value {
    json!({ "field": field, "subFilter": "ETSI.CAdES.detached", "digest": "sha256",
        "signer": { "reason": "conformance", "signedAt": "2026-12-03T12:00:00Z" } })
}

fn timestamp_input() -> Value {
    json!({ "kind": "timestamp", "digest": "sha256" })
}

fn open(host: &mut Host, name: &str, password: Option<&str>) -> String {
    let extra = match password {
        Some(p) => json!({ "password": p }),
        None => json!({}),
    };
    sig_open_fixture_with(host, &format!("{FIX}/{name}"), extra)
}

fn field_of(host: &mut Host, doc: &str) -> Value {
    sig_list(host, json!({ "kind": "signatures.list", "docId": doc }))["signatures"][0]["field"].clone()
}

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
            println!("  cancel: {cancelled}");
            hex(&digest)
        })
        .collect()
}

/// The newest trailer's `/ID` as lowercase hex: (permanent, changing).
fn last_id(bytes: &[u8]) -> Option<(String, String)> {
    let text: String = bytes.iter().map(|&b| b as char).collect();
    let mut found = None;
    let mut from = 0;
    while let Some(at) = text[from..].find("/ID") {
        let start = from + at;
        let rest = &text[start + 3..];
        let parts: Vec<&str> = rest.split('<').skip(1).take(2).map(|p| p.split('>').next().unwrap_or("")).collect();
        if parts.len() == 2 && rest.trim_start().starts_with('[') {
            let clean = |s: &str| s.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_lowercase();
            found = Some((clean(parts[0]), clean(parts[1])));
        }
        from = start + 3;
    }
    found
}

fn signed(name: &str, password: Option<&str>, timestamp: bool) -> Vec<u8> {
    let mut host = Host::new();
    let doc = open(&mut host, name, password);
    let input = if timestamp { timestamp_input() } else { signature_input(&field_of(&mut host, &doc)) };
    let (prepared, _) =
        sig_prepare(&mut host, json!({ "kind": "signatures.prepare", "docId": doc, "input": input }));
    let completed = sig_call_with_payload(
        &mut host,
        json!({ "kind": "signatures.complete", "docId": doc,
            "input": { "signingId": prepared["signingId"], "expectedVersion": prepared["expectedVersion"] } }),
        PLACEHOLDER_CMS.to_vec(),
    );
    println!("  complete status: {}", completed["result"]["status"]);
    sig_call_bytes(&mut host, json!({ "kind": "document.saveBuffer", "docId": doc, "mode": "incremental" }))
}

#[test]
fn cu_c3_candidate_digest_probe() {
    println!("PROBE 1: two candidates from the same inputs and signing time");
    let mut host = Host::new();
    let doc = open(&mut host, "unsigned_sigfield.pdf", None);
    let field = field_of(&mut host, &doc);
    let sig = two_digests(&mut host, &doc, &signature_input(&field));
    println!("  signature digests differ: {} ({} / {})", sig[0] != sig[1], sig[0], sig[1]);
    let stamp = two_digests(&mut host, &doc, &timestamp_input());
    println!("  timestamp digests differ: {} ({} / {})", stamp[0] != stamp[1], stamp[0], stamp[1]);

    println!("PROBE 2: two candidates of an encrypted file");
    let mut host = Host::new();
    let doc = open(&mut host, "encrypted_hello_world_r3.pdf", Some(PASSWORD));
    let enc = two_digests(&mut host, &doc, &timestamp_input());
    println!("  encrypted timestamp digests differ: {} ({} / {})", enc[0] != enc[1], enc[0], enc[1]);

    println!("PROBE 3: a signed revision's /ID");
    let a = last_id(&signed("unsigned_sigfield.pdf", None, false));
    let b = last_id(&signed("unsigned_sigfield.pdf", None, false));
    println!("  plain: {a:?} / {b:?}");
    if let (Some(a), Some(b)) = (&a, &b) {
        println!("  plain changing halves 32 hex: {} {}; differ: {}", a.1.len() == 32, b.1.len() == 32, a.1 != b.1);
    }
    let base_bytes = std::fs::read(test_support::workspace_root().join(format!("{FIX}/encrypted_hello_world_r3.pdf"))).unwrap();
    let base = last_id(&base_bytes);
    let ea = last_id(&signed("encrypted_hello_world_r3.pdf", Some(PASSWORD), true));
    let eb = last_id(&signed("encrypted_hello_world_r3.pdf", Some(PASSWORD), true));
    println!("  encrypted base: {base:?}");
    println!("  encrypted: {ea:?} / {eb:?}");
    if let (Some(base), Some(ea), Some(eb)) = (&base, &ea, &eb) {
        println!(
            "  encrypted permanent kept: {} {}; changing new: {}; changing differ: {}",
            ea.0 == base.0, eb.0 == base.0, ea.1 != base.1, ea.1 != eb.1
        );
    }
}
