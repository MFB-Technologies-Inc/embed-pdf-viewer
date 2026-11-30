//! A field a signed signature locked (`runFieldLocksConformance.ts`, #1168,
//! #1180): what `vectors/changes/field-locks.json` doesn't record. A signing
//! of a locked signature field is refused whatever the policy; after a
//! signing in the same session the read follows its lock; and where the
//! signatures are judged but not enforced (`signedDocumentPolicy:
//! 'permit'`), a fill goes through while the read still names the lock.
//! What `doc.security.allowsField()` answers is `epdf-viewer-host`'s
//! (`native_engine.rs`). The reads and fills of one session are the
//! vector's, replayed by `change_ops.rs`.

use epdf_engine::host::Host;
use serde_json::{Value, json};

/// A DER `SEQUENCE`: what a completion takes as a CMS, without judging it.
const PLACEHOLDER_CMS: [u8; 8] = [0x30, 0x06, 0x02, 0x01, 0x01, 0x02, 0x01, 0x02];

fn unhex(text: &str) -> Vec<u8> {
    (0..text.len()).step_by(2).map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap()).collect()
}

/// `FIELD_LOCKS_PDF`, as the change vectors record it: `signed` seals the
/// page and locks `text` and `open_sig`, by its FieldMDP and its own
/// `/Lock`; neither is marked read-only. `free` and `free_sig` are locked
/// by nothing.
fn field_locks_pdf() -> Vec<u8> {
    let path = test_support::corpus::vectors_dir("changes").join("field-locks.json");
    let vectors: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert_eq!(vectors["fixture"], "FIELD_LOCKS_PDF");
    unhex(vectors["fixtureHex"].as_str().unwrap())
}

/// `pdfOf`: a PDF of `objects`, numbered from 1.
fn pdf_of(objects: &[&str]) -> Vec<u8> {
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for (i, object) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend(format!("{} 0 obj\n{object}\nendobj\n", i + 1).as_bytes());
    }
    let xref = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes());
    for offset in offsets {
        out.extend(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    out
}

/// `UNSIGNED_PDF`: the same page, unsigned: nothing locks anything.
fn unsigned_pdf() -> Vec<u8> {
    pdf_of(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R 5 0 R] /DA (/Helv 10 Tf 0 g) \
         /DR << /Font << /Helv << /Type /Font /Subtype /Type1 /BaseFont /Helvetica >> >> >> >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Contents 6 0 R /Resources << >> \
         /Annots [4 0 R 5 0 R] >>",
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (text) /Rect [20 340 180 360] /F 4 /P 3 0 R >>",
        "<< /Type /Annot /Subtype /Widget /FT /Sig /T (sig) /Rect [20 20 140 60] /F 4 /P 3 0 R >>",
        "<< /Length 0 >>\nstream\n\nendstream",
    ])
}

fn fqn(name: &str) -> Value {
    json!({ "kind": "fqn", "name": name })
}

/// `BY_THE_SEAL`.
fn by_the_seal() -> Value {
    json!({ "signatureIndex": 0, "source": "fieldmdp" })
}

struct Doc {
    host: Host,
    job: u64,
}

impl Doc {
    fn open(bytes: Vec<u8>, extra: Value) -> Self {
        let mut doc = Doc { host: Host::new(), job: 1 };
        let mut request = json!({ "kind": "open.fatMem", "effect": "open", "scope": ["*"],
            "identity": {}, "reserveObjectNumbers": 64 });
        for (key, value) in extra.as_object().unwrap() {
            request[key] = value.clone();
        }
        let (answer, _) = doc.send(request, vec![bytes]);
        assert!(answer.get("error").is_none(), "{answer}");
        doc
    }

    fn send(&mut self, mut request: Value, payloads: Vec<Vec<u8>>) -> (Value, Vec<Vec<u8>>) {
        self.job += 1;
        request["jobId"] = json!(self.job);
        request["docId"] = json!("d");
        if request.get("effect").is_none() {
            let kind = request["kind"].as_str().unwrap().to_owned();
            request["effect"] =
                json!(epdf_engine::host::RequestEffect::of(&kind).expect("a kind").as_str());
        }
        if request.get("opId").is_none() && request["effect"] == "write" {
            request["opId"] = json!(format!("op-{}", self.job));
        }
        let response = self.host.call_filled(&request.to_string(), payloads);
        (serde_json::from_str(&response.json).unwrap(), response.payloads)
    }

    /// `'resolved'`, or the code the request was refused with.
    fn outcome(&mut self, request: Value, payloads: Vec<Vec<u8>>) -> (String, Value) {
        let (answer, _) = self.send(request, payloads);
        match answer.get("error") {
            Some(error) => (error["code"].as_str().unwrap_or("?").to_owned(), Value::Null),
            None => ("resolved".into(), answer["result"].clone()),
        }
    }

    fn field(&mut self, name: &str) -> Value {
        let (_, list) = self.outcome(json!({ "kind": "forms.list" }), Vec::new());
        list["fields"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["name"] == name)
            .cloned()
            .unwrap_or_else(|| panic!("no field '{name}'"))
    }

    fn fill(&mut self, name: &str) -> String {
        self.outcome(
            json!({ "kind": "forms.setValue", "ref": fqn(name), "value": { "value": "x" } }),
            Vec::new(),
        )
        .0
    }

    /// Prepare, then complete with a placeholder CMS: `'resolved'`, or the
    /// code the first refusal names.
    fn sign(&mut self, name: &str, lock: Option<Value>) -> String {
        let mut input = json!({ "field": fqn(name) });
        if let Some(lock) = lock {
            input["lock"] = lock;
        }
        let (prepared, result) =
            self.outcome(json!({ "kind": "signatures.prepare", "input": input }), Vec::new());
        if prepared != "resolved" {
            return prepared;
        }
        let result = &result["result"];
        self.outcome(
            json!({ "kind": "signatures.complete", "input": { "signingId": result["signingId"],
                "expectedVersion": result["expectedVersion"] } }),
            vec![PLACEHOLDER_CMS.to_vec()],
        )
        .0
    }
}

#[test]
fn a_signing_of_a_locked_signature_field_is_refused() {
    let mut doc = Doc::open(field_locks_pdf(), json!({}));
    assert_eq!(doc.field("open_sig")["lockedBy"], by_the_seal());
    assert_eq!(doc.sign("open_sig", None), "SignatureRefused");
    assert_eq!(doc.fill("text"), "ProtectedDocument");
    assert_eq!(doc.fill("free"), "resolved");
}

#[test]
fn after_a_signing_the_read_follows_its_lock() {
    let mut doc = Doc::open(unsigned_pdf(), json!({}));
    assert_eq!(doc.field("text")["lockedBy"], Value::Null);
    assert_eq!(
        doc.sign("sig", Some(json!({ "action": "include", "fields": ["text"] }))),
        "resolved"
    );
    let after = doc.field("text");
    assert_eq!(after["lockedBy"], by_the_seal());
    // Our signing marks the field read-only too.
    assert_eq!(after["readOnly"], true);
    assert_eq!(doc.fill("text"), "ProtectedDocument");
}

#[test]
fn where_signatures_are_judged_but_not_enforced_a_fill_goes_through_and_a_signing_does_not() {
    let mut doc = Doc::open(field_locks_pdf(), json!({ "signedDocumentPolicy": "permit" }));
    // The read still names the lock: a validator judges a change to the field.
    assert_eq!(doc.field("text")["lockedBy"], by_the_seal());
    assert_eq!(doc.fill("text"), "resolved");
    assert_eq!(doc.sign("open_sig", None), "SignatureRefused");
}
