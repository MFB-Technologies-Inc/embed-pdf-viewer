//! The security store limit (#1280): a store holding more than 2,000
//! entries of one kind is refused before any entry is decoded, and a write
//! that would leave more than that is refused before anything is written.
//! Ports the three limit cases of
//! `packages/engine/main/test/signature-validation-info.test.ts`, each
//! through `Host::call` as the TypeScript test goes through the engine.

use epdf_engine::host::Host;
use serde_json::{Value, json};

/// `withStore`: a one-page PDF whose security store holds each entry in a
/// stream of its own, named in the list `key`.
fn with_store(entries: &[Vec<u8>], key: &str) -> Vec<u8> {
    let first = 4;
    let references: Vec<String> =
        (0..entries.len()).map(|i| format!("{} 0 R", first + i)).collect();
    let mut bodies: Vec<Vec<Vec<u8>>> = vec![
        vec![
            format!(
                "<< /Type /Catalog /Pages 2 0 R /DSS << /{key} [{}] >> >>",
                references.join(" ")
            )
            .into_bytes(),
        ],
        vec![b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec()],
        vec![b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] >>".to_vec()],
    ];
    for data in entries {
        bodies.push(vec![
            format!("<< /Length {} >>\nstream\n", data.len()).into_bytes(),
            data.clone(),
            b"\nendstream".to_vec(),
        ]);
    }
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for (i, parts) in bodies.iter().enumerate() {
        offsets.push(out.len());
        out.extend(format!("{} 0 obj\n", i + 1).into_bytes());
        for part in parts {
            out.extend_from_slice(part);
        }
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", bodies.len() + 1).into_bytes());
    for offset in offsets {
        out.extend(format!("{offset:010} 00000 n \n").into_bytes());
    }
    out.extend(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            bodies.len() + 1
        )
        .into_bytes(),
    );
    out
}

/// `entryAt`: a six-byte DER object that differs for each index below
/// 65,536.
fn entry_at(index: usize) -> Vec<u8> {
    vec![0x30, 0x04, 0x04, 0x02, (index >> 8) as u8, (index & 0xff) as u8]
}

/// One open document on its own host.
struct Doc {
    host: Host,
    job: u64,
}

impl Doc {
    fn open(bytes: Vec<u8>) -> Self {
        let mut doc = Doc { host: Host::new(), job: 0 };
        let opened = doc.send(json!({ "kind": "open.fatMem", "password": null }), vec![bytes]);
        assert!(opened.0.is_ok(), "the store would not open: {:?}", opened.0);
        doc
    }

    /// The request's `result` or its `error`, and the reply's payloads.
    fn send(
        &mut self,
        mut request: Value,
        payloads: Vec<Vec<u8>>,
    ) -> (Result<Value, Value>, Vec<Vec<u8>>) {
        self.job += 1;
        request["jobId"] = json!(self.job);
        request["docId"] = json!("store");
        let response = self.host.call_filled(&request.to_string(), payloads);
        let mut envelope: Value = serde_json::from_str(&response.json).expect("JSON");
        let outcome = match envelope.get_mut("error") {
            Some(error) => Err(error.take()),
            None => Ok(envelope["result"].take()),
        };
        (outcome, response.payloads)
    }

    /// `getValidationInfo`: each kind's entries.
    fn validation_info(&mut self) -> Result<Value, Value> {
        let (outcome, payloads) =
            self.send(json!({ "kind": "signatures.validationInfo" }), Vec::new());
        outcome.map(|result| {
            let mut lists = serde_json::Map::new();
            for kind in ["certificates", "ocspResponses", "crls"] {
                let entries = result[kind]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|entry| json!(payloads[entry["payload"].as_u64().unwrap() as usize]))
                    .collect();
                lists.insert(kind.into(), Value::Array(entries));
            }
            Value::Object(lists)
        })
    }

    /// `addValidationInfo`: its `added` counts.
    fn add(&mut self, input: &[(&str, Vec<Vec<u8>>)]) -> Result<Value, Value> {
        let mut request = json!({ "kind": "signatures.addValidationInfo", "opId": format!("op-{}", self.job + 1) });
        let mut payloads = Vec::new();
        for (kind, entries) in input {
            let refs: Vec<Value> = entries
                .iter()
                .map(|entry| {
                    payloads.push(entry.clone());
                    json!({ "payload": payloads.len() - 1 })
                })
                .collect();
            request[*kind] = Value::Array(refs);
        }
        self.send(request, payloads).0.map(|result| result["result"]["added"].clone())
    }

    fn counts(&mut self) -> Value {
        let info = self.validation_info().expect("the store reads");
        json!({
            "certificates": info["certificates"].as_array().unwrap().len(),
            "ocspResponses": info["ocspResponses"].as_array().unwrap().len(),
            "crls": info["crls"].as_array().unwrap().len(),
        })
    }
}

fn counts(certificates: u32, ocsp_responses: u32, crls: u32) -> Value {
    json!({ "certificates": certificates, "ocspResponses": ocsp_responses, "crls": crls })
}

// ts: packages/engine/main/test/signature-validation-info.test.ts:105
#[test]
fn a_store_past_the_limit_refuses_reads_and_writes() {
    for (key, kind) in [("Certs", "certificates"), ("OCSPs", "ocspResponses"), ("CRLs", "crls")] {
        let entries: Vec<Vec<u8>> = (0..2001).map(entry_at).collect();
        let mut doc = Doc::open(with_store(&entries, key));
        let details = json!({ "limit": kind, "max": 2000, "value": 2001 });

        let read = doc.validation_info().expect_err(&format!("{key}: the read is refused"));
        assert_eq!(read["code"], "PayloadTooLarge", "{key}: {read}");
        assert_eq!(read["details"], details, "{key}");

        let write = doc
            .add(&[(kind, vec![entry_at(2000)])])
            .expect_err(&format!("{key}: the write is refused"));
        assert_eq!(write["code"], "PayloadTooLarge", "{key}: {write}");
        assert_eq!(write["details"], details, "{key}");
    }
}

// ts: packages/engine/main/test/signature-validation-info.test.ts:126
#[test]
fn only_new_entries_count_toward_the_limit_and_a_refused_batch_writes_nothing() {
    let entries: Vec<Vec<u8>> = (0..1999).map(entry_at).collect();
    let mut doc = Doc::open(with_store(&entries, "CRLs"));
    let last = entry_at(1999);
    let extra = entry_at(2000);

    let refused = doc
        .add(&[("certificates", vec![entry_at(0)]), ("crls", vec![last.clone(), extra.clone()])])
        .expect_err("the batch is refused");
    assert_eq!(refused["code"], "PayloadTooLarge", "{refused}");
    assert_eq!(refused["details"], json!({ "limit": "crls", "max": 2000, "value": 2001 }));
    assert_eq!(doc.counts(), counts(0, 0, 1999), "a refused batch writes nothing");

    let batch = [("crls", vec![last.clone(), last.clone(), entry_at(0)])];
    assert_eq!(doc.add(&batch).expect("the first add"), counts(0, 0, 1));
    assert_eq!(doc.add(&batch).expect("the second add"), counts(0, 0, 0));

    let refused = doc.add(&[("crls", vec![extra])]).expect_err("past the limit");
    assert_eq!(refused["code"], "PayloadTooLarge", "{refused}");

    let store = doc.validation_info().expect("the store reads");
    let crls = store["crls"].as_array().unwrap();
    assert_eq!(crls.len(), 2000);
    assert_eq!(crls[1999], json!(last));
}

// ts: packages/engine/main/test/signature-validation-info.test.ts:152
#[test]
fn a_store_of_exactly_2000_entries_is_read_whole() {
    // The first is larger than the buffer a read starts with.
    let large: Vec<u8> = (0..100_000).map(|i| (i & 0xff) as u8).collect();
    let entry = |i: usize| {
        if i == 0 { large.clone() } else { vec![0x04, 0x02, (i >> 8) as u8, (i & 0xff) as u8] }
    };
    let entries: Vec<Vec<u8>> = (0..2000).map(entry).collect();
    let mut doc = Doc::open(with_store(&entries, "Certs"));

    let store = doc.validation_info().expect("the store reads");
    let certificates = store["certificates"].as_array().unwrap();
    assert_eq!(certificates.len(), 2000);
    assert!(certificates[0] == json!(large), "the first entry reads whole");
    assert_eq!(certificates[1999], json!(entry(1999)));
}
