//! Adversarial probes for the revision analysis, through the wire. Ports one
//! case of `packages/engine/main/test/signature-adversarial.test.ts`: a
//! document timestamp's own revision as evidence when a later update adds
//! validation data (#1282, policy version 8). The other cases of that file
//! are not ported.

use epdf_engine::host::Host;
use serde_json::{Value, json};

mod common;
use common::mini_pdf::{WholeRevisionKind, append, append_whole_revision_signature, pdf};
use common::{sig_call, sig_call_bytes, sig_call_with_payload, sig_prepare};

/// A DER sequence; the analysis never verifies cryptography.
const FAKE_CMS: [u8; 5] = [0x30, 3, 2, 1, 1];

// Fixture builders: catalog 1, pages 2, page 3, AcroForm 10, signature field 30.

const CATALOG: &str = "/Type /Catalog /Pages 2 0 R /AcroForm 10 0 R";
const SIG_FIELD: &str =
    "<< /Type /Annot /Subtype /Widget /FT /Sig /T (sig) /Rect [10 10 100 40] /P 3 0 R >>";

fn refs(numbers: &[u32]) -> String {
    numbers.iter().map(|n| format!("{n} 0 R")).collect::<Vec<_>>().join(" ")
}

/// `page`.
fn page(annots: &[u32]) -> String {
    format!(
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 800] /Annots [{}] /Resources <<>> >>",
        refs(annots)
    )
}

/// `acroForm`.
fn acro_form(fields: &[u32]) -> String {
    format!("<< /Fields [{}] >>", refs(fields))
}

/// `document`: catalog 1 and pages 2 with `objects`, listed ascending from 3.
fn document(objects: &[(u32, &str)]) -> Vec<u8> {
    let catalog = format!("<< {CATALOG} >>");
    let mut all = vec![(1, catalog.as_str()), (2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>")];
    all.extend_from_slice(objects);
    pdf(&all, "")
}

/// `open`: `bytes` on a host of their own, with every capability.
fn open(bytes: Vec<u8>) -> (Host, String) {
    let mut host = Host::new();
    let request = json!({ "kind": "open.fatMem", "jobId": 1, "docId": "adversarial",
        "scope": ["*"] });
    let response = host.call_filled(&request.to_string(), vec![bytes]);
    let envelope: Value = serde_json::from_str(&response.json).unwrap();
    assert!(envelope.get("error").is_none(), "open failed: {envelope}");
    (host, "adversarial".into())
}

/// `doc.download()`.
fn download(host: &mut Host, doc: &str) -> Vec<u8> {
    sig_call_bytes(
        host,
        json!({ "kind": "document.saveBuffer", "docId": doc, "mode": "incremental" }),
    )
}

/// `sign`: sign field `sig` with `FAKE_CMS` and answer the sealed bytes.
fn sign(bytes: Vec<u8>) -> Vec<u8> {
    let (mut host, doc) = open(bytes);
    let (prepared, _) = sig_prepare(
        &mut host,
        json!({ "kind": "signatures.prepare", "docId": doc,
            "input": { "field": { "kind": "fqn", "name": "sig" } } }),
    );
    sig_call_with_payload(
        &mut host,
        json!({ "kind": "signatures.complete", "docId": doc,
            "input": { "signingId": prepared["signingId"],
                "expectedVersion": prepared["expectedVersion"] } }),
        FAKE_CMS.to_vec(),
    );
    download(&mut host, &doc)
}

/// `analyze`, since signature 0.
fn analyze(bytes: Vec<u8>) -> Value {
    let (mut host, doc) = open(bytes);
    sig_call(
        &mut host,
        json!({ "kind": "signatures.analyze", "docId": doc,
            "input": { "since": { "signatureIndex": 0 } } }),
    )["analysis"]
        .take()
}

// ts: packages/engine/main/test/signature-adversarial.test.ts:362
#[test]
fn adding_revocation_data_after_a_document_timestamp_preserves_the_original_signature() {
    let page_30 = page(&[30]);
    let form_30 = acro_form(&[30]);
    let signed = sign(document(&[(3, page_30.as_str()), (10, form_30.as_str()), (30, SIG_FIELD)]));
    let catalog = format!("<< {CATALOG} /Extensions 93 0 R /DSS 94 0 R >>");
    let page_30_91 = page(&[30, 91]);
    let stamped = append_whole_revision_signature(
        &signed,
        92,
        &[
            (1, catalog.as_str()),
            (3, page_30_91.as_str()),
            (10, "<< /Fields [30 0 R 91 0 R] /SigFlags 3 >>"),
            (
                91,
                "<< /Type /Annot /Subtype /Widget /FT /Sig /T (stamp) /Rect [0 0 0 0] /F 132 /P 3 0 R /V 92 0 R >>",
            ),
            (93, "<< /ESIC << /BaseVersion /1.7 /ExtensionLevel 1 >> >>"),
            (94, "<< /Certs [] >>"),
        ],
        WholeRevisionKind::Timestamp,
    );
    let analysis = analyze(stamped.clone());
    assert_eq!(analysis["verdict"], json!("permitted"), "{analysis}");

    let (mut host, doc) = open(stamped.clone());
    sig_call_with_payload(
        &mut host,
        json!({ "kind": "signatures.addValidationInfo", "docId": doc, "opId": "dss",
            "crls": [{ "payload": 0 }] }),
        FAKE_CMS.to_vec(),
    );
    let saved = download(&mut host, &doc);
    assert!(saved.starts_with(&stamped), "the save rewrote the stamped revision");
    let analysis = analyze(saved.clone());
    assert_eq!(analysis["since"]["revisionIndex"], json!(1), "{analysis}");
    assert_eq!(analysis["until"]["revisionIndex"], json!(3), "{analysis}");
    assert_eq!(analysis["verdict"], json!("permitted"), "{analysis}");

    let rotated = page_30_91.replace("/Resources", "/Rotate 90 /Resources");
    let edited = append(&saved, &[(3, rotated.as_str())], "");
    let analysis = analyze(edited);
    assert_eq!(analysis["verdict"], json!("forbidden"), "{analysis}");
}
