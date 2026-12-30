//! `afterPrepare` of `sign()` (#1187): the `afterPrepare` describe of
//! `packages/core/signature/test/sign.test.ts`. The TypeScript runs it on
//! the engine; this crate links none, so the document is a scripted one
//! that keeps the engine's rule the tests rely on: from the prepare until
//! the signing completes or is cancelled, a change is refused with
//! `SigningPending`.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use epdf_kernel::Error;
use epdf_kernel::bytes::Bytes;
use epdf_kernel::engine::{DocumentHandle, DocumentSecurity, EngineCall};
use epdf_kernel::rt::{self, Promise};
use epdf_kernel::store::Unsubscribe;
use epdf_signature_core::cms::{RawAlgorithm, RawSigner};
use epdf_signature_core::{
    AfterPrepare, Digest, SignerPort, TimestampOptions, sign_after_prepare, sign_with,
};
use rsa::pkcs8::DecodePrivateKey as _;
use rsa::{Pkcs1v15Sign, PrivateKey};
use serde_json::{Map, Value, json};

fn fixture(section: &str, name: &str, part: Option<&str>) -> Vec<u8> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../tooling/plugin-conformance/fixtures/signature/fixtures.json"
    );
    let json: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let value = match part {
        Some(part) => &json[section][name][part],
        None => &json[section][name],
    };
    STANDARD.decode(value.as_str().unwrap()).unwrap()
}

/// `counting()`: a raw key over the fixture leaf that counts how often it signs.
fn counting(signed: Rc<Cell<u32>>) -> SignerPort {
    SignerPort::Raw(RawSigner {
        certificate_chain: vec![fixture("certs", "leaf", None)],
        algorithm: RawAlgorithm::RsaPkcs1,
        hash: Digest::Sha256,
        claimed_attributes: Vec::new(),
        sign: Rc::new(move |data: Vec<u8>| {
            signed.set(signed.get() + 1);
            let key = PrivateKey::from_pkcs8_der(&fixture("keys", "leaf", Some("pkcs8"))).unwrap();
            let hash = Digest::Sha256.hash(&data);
            Promise::resolved(key.sign(Pkcs1v15Sign::new::<sha2::Sha256>(), &hash).unwrap())
        }),
    })
}

fn block_on<T: 'static>(future: impl std::future::Future<Output = T> + 'static) -> T {
    let out: Rc<RefCell<Option<T>>> = Rc::default();
    let slot = out.clone();
    rt::spawn(async move {
        *slot.borrow_mut() = Some(future.await);
    });
    rt::run_until_stalled();
    out.borrow_mut().take().expect("the future settled")
}

const DIGEST: [u8; 32] = [7; 32];

/// The unsigned document with a text field `note` that reads `as checked`,
/// and one signature field.
#[derive(Default)]
struct Doc {
    note: RefCell<String>,
    pending: Cell<bool>,
    signed: Cell<bool>,
    prepares: Cell<u32>,
    cancels: Cell<u32>,
}

impl DocumentHandle for Doc {
    fn id(&self) -> String {
        "after-prepare".into()
    }
    fn capabilities(&self) -> Value {
        json!({})
    }
    fn security(&self) -> Rc<dyn DocumentSecurity> {
        unimplemented!("sign reads no security")
    }
    fn has(&self, _: &str) -> bool {
        true
    }
    fn call(&self, path: &str, _: Option<u32>, args: Vec<Value>) -> EngineCall<Value> {
        let pending =
            || Promise::rejected(Error::engine("SigningPending", "a signing is prepared"));
        match path {
            "signatures.prepare" if self.pending.get() => pending(),
            "signatures.prepare" => {
                self.pending.set(true);
                self.prepares.set(self.prepares.get() + 1);
                Promise::resolved(json!({
                    "signingId": format!("signing-{}", self.prepares.get()),
                    "digest": Bytes(DIGEST.to_vec()).to_json(),
                    "algorithm": "sha256",
                    "contentsSizeBytes": 8192,
                    "subFilter": "ETSI.CAdES.detached",
                    "expectedVersion": { "baseSha256": "base", "editsVersion": 1 },
                }))
            }
            "signatures.complete" => {
                self.pending.set(false);
                self.signed.set(true);
                Promise::resolved(json!({ "status": "completed", "signature": { "signed": true } }))
            }
            "signatures.cancel" => {
                self.pending.set(false);
                self.cancels.set(self.cancels.get() + 1);
                Promise::resolved(json!({ "status": "cancelled" }))
            }
            "forms.setValue" if self.pending.get() => pending(),
            "forms.setValue" => {
                *self.note.borrow_mut() = args[1]["value"].as_str().unwrap_or_default().to_owned();
                Promise::resolved(json!({}))
            }
            "forms.list" => Promise::resolved(
                json!({ "fields": [{ "name": "note", "kind": "text", "value": *self.note.borrow() }] }),
            ),
            other => Promise::rejected(Error::new(format!("unexpected {other}"))),
        }
    }
    fn page_index(&self, _: u32) -> Result<u32, Error> {
        Ok(0)
    }
    fn subscribe(&self, _: Rc<dyn Fn(&Value)>) -> Unsubscribe {
        Unsubscribe::new(|| {})
    }
}

fn with_document() -> Rc<Doc> {
    let doc = Doc::default();
    *doc.note.borrow_mut() = "as checked".into();
    Rc::new(doc)
}

fn field_input() -> Map<String, Value> {
    json!({ "field": { "kind": "fqn", "name": "Signature1" } }).as_object().unwrap().clone()
}

fn note() -> Value {
    json!({ "kind": "fqn", "name": "note" })
}

async fn note_of(doc: &Rc<Doc>) -> Value {
    let list = doc.call("forms.list", None, vec![]).await.unwrap();
    list["fields"][0]["value"].clone()
}

fn outcome(result: Result<Value, Error>) -> Value {
    match result {
        Ok(_) => json!("written"),
        Err(error) => json!(error.code()),
    }
}

#[test]
fn after_prepare_runs_between_the_prepare_and_the_key_the_document_takes_no_change_by_then() {
    let doc = with_document();
    let signed = Rc::new(Cell::new(0));
    let seen: Rc<RefCell<Vec<Value>>> = Rc::default();
    let after_prepare: AfterPrepare = {
        let (doc, signed, seen) = (doc.clone(), signed.clone(), seen.clone());
        Rc::new(move |prepared: Value| {
            let (doc, signed, seen) = (doc.clone(), signed.clone(), seen.clone());
            Promise::spawn(async move {
                let id = prepared["signingId"].as_str().unwrap_or_default().to_owned();
                seen.borrow_mut().extend([json!(!id.is_empty()), json!(signed.get())]);
                // What is read now is what the signature covers, and nothing changes it.
                let read = note_of(&doc).await;
                seen.borrow_mut().push(read);
                let write = doc
                    .call("forms.setValue", None, vec![note(), json!({ "value": "too late" })])
                    .await;
                seen.borrow_mut().push(outcome(write));
                let read = note_of(&doc).await;
                seen.borrow_mut().push(read);
                Ok(())
            })
        })
    };
    let handle: Rc<dyn DocumentHandle> = doc.clone();
    let result = block_on(sign_after_prepare(
        handle,
        field_input(),
        counting(signed.clone()),
        TimestampOptions::default(),
        Some(after_prepare),
    ))
    .unwrap();
    assert_eq!(
        *seen.borrow(),
        [json!(true), json!(0), json!("as checked"), json!("SigningPending"), json!("as checked")]
    );
    assert_eq!(signed.get(), 1);
    assert_eq!(result["signature"]["signed"], json!(true));
}

#[test]
fn after_prepare_that_rejects_stops_the_signing_the_key_signs_nothing_and_nothing_is_pending() {
    let doc = with_document();
    let signed = Rc::new(Cell::new(0));
    let after_prepare: AfterPrepare =
        Rc::new(|_| Promise::rejected(Error::new("not what was checked")));
    let handle: Rc<dyn DocumentHandle> = doc.clone();
    let error = block_on(sign_after_prepare(
        handle.clone(),
        field_input(),
        counting(signed.clone()),
        TimestampOptions::default(),
        Some(after_prepare),
    ))
    .unwrap_err();
    assert_eq!(error.message, "not what was checked");
    assert_eq!(signed.get(), 0);
    assert!(!doc.signed.get());
    // The candidate was cancelled: the document takes changes again, and the same field signs.
    assert_eq!(doc.cancels.get(), 1);
    let doc2 = doc.clone();
    let write = block_on(async move {
        doc2.call("forms.setValue", None, vec![note(), json!({ "value": "changed after" })]).await
    });
    assert_eq!(outcome(write), json!("written"));
    block_on(sign_with(
        handle,
        field_input(),
        counting(signed.clone()),
        TimestampOptions::default(),
    ))
    .unwrap();
    assert!(doc.signed.get());
    assert_eq!(signed.get(), 1);
}

#[test]
fn without_after_prepare_nothing_changes() {
    let doc = with_document();
    let signed = Rc::new(Cell::new(0));
    let handle: Rc<dyn DocumentHandle> = doc.clone();
    let result = block_on(sign_after_prepare(
        handle,
        field_input(),
        counting(signed.clone()),
        TimestampOptions::default(),
        None,
    ))
    .unwrap();
    assert_eq!(result["signature"]["signed"], json!(true));
    assert_eq!((doc.prepares.get(), doc.cancels.get(), signed.get()), (1, 0, 1));
}
