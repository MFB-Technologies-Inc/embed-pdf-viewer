//! Upstream `packages/core/signature/test/claims.test.ts` (#1285): facts a
//! key holder states, through a whole signing over this engine: in the file,
//! and out of it again. `epdf-signature-core` signs and validates over a
//! document handle that sends the wire requests of
//! `LocalDocumentSignaturesService` to a [`Host`].

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use epdf_engine::host::Host;
use epdf_kernel::Error;
use epdf_kernel::bytes::Bytes;
use epdf_kernel::engine::{DocumentHandle, DocumentSecurity, EngineCall};
use epdf_kernel::rt::{self, Promise};
use epdf_kernel::store::Unsubscribe;
use epdf_signature_core::cms::BuildInput;
use epdf_signature_core::harness::test_raw_signer;
use epdf_signature_core::signers::{CryptoKey, CryptoKeyPair, WebCrypto};
use epdf_signature_core::timestamp::BuildTimestampTokenInput;
use epdf_signature_core::{
    AfterPrepare, ClaimedAttribute, CmsSignRequest, CmsSigner, Digest, EMAIL_ADDRESS_OID, Profile,
    RawSigner, SignerPort, TimestampOptions, TrustPort, ValidateOptions, build_detached_cms,
    build_timestamp_token, claimed_bytes, claimed_bytes_of, claimed_email_address, claimed_text,
    claimed_text_of, sign_after_prepare, validate_signatures,
};
use serde_json::{Map, Value, json};

const DEPARTMENT: &str = "2.25.329800735698586629295641978511506172918";
const RECORD: &str = "2.25.268013497524874630210986470583029481552";
const EMAIL: &str = "marcus@example.com";
/// 2026-01-15T00:00:00Z, when the fixture certificates hold.
const NOW: f64 = 1_768_435_200_000.0;

// ── a document handle over the wire ──────────────────────────────────────────

/// `value` with each `{ $bytes }` moved to `payloads`.
fn to_payloads(value: &mut Value, payloads: &mut Vec<Vec<u8>>) {
    if let Some(bytes) = Bytes::from_json(value) {
        *value = json!({ "payload": payloads.len() });
        payloads.push(bytes.0);
        return;
    }
    match value {
        Value::Array(items) => items.iter_mut().for_each(|item| to_payloads(item, payloads)),
        Value::Object(members) => members.values_mut().for_each(|m| to_payloads(m, payloads)),
        _ => {}
    }
}

/// `value` with each `{ payload }` as the bytes it names.
fn from_payloads(value: &mut Value, payloads: &[Vec<u8>]) {
    if let Some(index) = value.get("payload").and_then(Value::as_u64) {
        *value = Bytes(payloads[index as usize].clone()).to_json();
        return;
    }
    match value {
        Value::Array(items) => items.iter_mut().for_each(|item| from_payloads(item, payloads)),
        Value::Object(members) => members.values_mut().for_each(|m| from_payloads(m, payloads)),
        _ => {}
    }
}

/// One open document on a host of its own. `calls` lists the paths asked.
struct Doc {
    host: RefCell<Host>,
    calls: RefCell<Vec<String>>,
    ops: Cell<u32>,
}

impl Doc {
    fn open(bytes: Vec<u8>) -> Rc<Doc> {
        let mut host = Host::new();
        let request =
            json!({ "kind": "open.fatMem", "jobId": 1, "docId": "claims", "scope": ["*"] });
        let response = host.call_filled(&request.to_string(), vec![bytes]);
        let envelope: Value = serde_json::from_str(&response.json).unwrap();
        assert!(envelope.get("error").is_none(), "open failed: {envelope}");
        Rc::new(Doc { host: RefCell::new(host), calls: RefCell::default(), ops: Cell::new(0) })
    }

    fn unsigned() -> Rc<Doc> {
        Doc::open(test_support::fixture("packages/engine/main/test/fixtures/unsigned_sigfield.pdf"))
    }

    fn send(&self, mut request: Value) -> Result<(Value, Vec<Vec<u8>>), Error> {
        let mut payloads = Vec::new();
        to_payloads(&mut request, &mut payloads);
        self.ops.set(self.ops.get() + 1);
        request["jobId"] = json!(self.ops.get());
        request["docId"] = json!("claims");
        let response = self.host.borrow_mut().call_filled(&request.to_string(), payloads);
        let mut envelope: Value = serde_json::from_str(&response.json).unwrap();
        if let Some(error) = envelope.get("error") {
            let text = |key: &str| error[key].as_str().unwrap_or_default().to_string();
            return Err(Error::engine(text("code"), text("message")));
        }
        let mut result = envelope["result"].take();
        from_payloads(&mut result, &response.payloads);
        Ok((result, response.payloads))
    }

    fn download(&self) -> Vec<u8> {
        let request = json!({ "kind": "document.saveBuffer", "mode": "incremental" });
        self.send(request).unwrap().1.remove(0)
    }

    fn answer(&self, path: &str, mut args: Vec<Value>) -> Result<Value, Error> {
        let mut arg = |at: usize| args.get_mut(at).map_or(Value::Null, Value::take);
        let op = format!("op-{}", self.ops.get());
        let first_payload = |request: Value| {
            self.send(request).map(|(_, mut payloads)| Bytes(payloads.remove(0)).to_json())
        };
        let member =
            |request: Value, name: &str| self.send(request).map(|(mut r, _)| r[name].take());
        match path {
            "signatures.list" => member(json!({ "kind": "signatures.list" }), "snapshot"),
            "signatures.getContents" => {
                first_payload(json!({ "kind": "signatures.contents", "ref": arg(0) }))
            }
            "signatures.getDigest" => first_payload(
                json!({ "kind": "signatures.digest", "ref": arg(0), "algorithm": arg(1) }),
            ),
            "signatures.analyze" => {
                member(json!({ "kind": "signatures.analyze", "input": arg(0) }), "analysis")
            }
            "signatures.prepare" => {
                member(json!({ "kind": "signatures.prepare", "input": arg(0) }), "result")
            }
            "signatures.cancel" => {
                member(json!({ "kind": "signatures.cancel", "signingId": arg(0) }), "result")
            }
            "signatures.complete" => {
                // The CMS is payload 0, beside the input.
                let mut input = arg(0);
                let cms = input.as_object_mut().unwrap().remove("cms").unwrap();
                let mut payloads = vec![Bytes::from_json(&cms).unwrap().0];
                let mut request = json!({ "kind": "signatures.complete", "opId": op, "jobId": 1,
                    "docId": "claims", "input": input });
                to_payloads(&mut request, &mut payloads);
                let response = self.host.borrow_mut().call_filled(&request.to_string(), payloads);
                let mut envelope: Value = serde_json::from_str(&response.json).unwrap();
                assert!(envelope.get("error").is_none(), "complete failed: {envelope}");
                Ok(envelope["result"]["result"].take())
            }
            "signatures.getValidationInfo" => {
                self.send(json!({ "kind": "signatures.validationInfo" })).map(|(r, _)| r)
            }
            "signatures.addValidationInfo" => {
                let mut request = arg(0);
                request["kind"] = json!("signatures.addValidationInfo");
                request["opId"] = json!(op);
                member(request, "result")
            }
            other => Err(Error::new(format!("unexpected {other}"))),
        }
    }
}

impl DocumentHandle for Doc {
    fn id(&self) -> String {
        "claims".into()
    }
    fn capabilities(&self) -> Value {
        json!({})
    }
    fn security(&self) -> Rc<dyn DocumentSecurity> {
        unimplemented!("signing and validating read no security")
    }
    fn has(&self, _: &str) -> bool {
        true
    }
    fn call(&self, path: &str, _: Option<u32>, args: Vec<Value>) -> EngineCall<Value> {
        self.calls.borrow_mut().push(path.into());
        match self.answer(path, args) {
            Ok(value) => Promise::resolved(value),
            Err(error) => Promise::rejected(error),
        }
    }
    fn page_index(&self, _: u32) -> Result<u32, Error> {
        Ok(0)
    }
    fn subscribe(&self, _: Rc<dyn Fn(&Value)>) -> Unsubscribe {
        Unsubscribe::new(|| {})
    }
}

// ── keys, trust and the signing ──────────────────────────────────────────────

fn fixture(section: &str, name: &str) -> Vec<u8> {
    thread_local! {
        static FIXTURES: Value = serde_json::from_slice(&test_support::fixture(
            "tooling/plugin-conformance/fixtures/signature/fixtures.json",
        ))
        .unwrap();
    }
    let text = FIXTURES.with(|fixtures| match &fixtures[section][name] {
        Value::String(text) => text.clone(),
        key => key["pkcs8"].as_str().expect("a fixture").to_string(),
    });
    Bytes::from_json(&json!({ "$bytes": text })).unwrap().0
}

/// The fixture leaf's key, stating `claims`.
fn stating(claims: Vec<ClaimedAttribute>) -> RawSigner {
    let chain = vec![fixture("certs", "leaf"), fixture("certs", "inter")];
    RawSigner { claimed_attributes: claims, ..test_raw_signer(&fixture("keys", "leaf"), chain) }
}

/// Random octets that are all the same: the authority asks for a serial
/// number, and nothing else here asks for anything.
struct OnlyRandom;

impl WebCrypto for OnlyRandom {
    fn generate_key(&self, _: Value, _: bool, _: Vec<String>) -> Promise<CryptoKeyPair> {
        unreachable!()
    }
    fn sign(&self, _: Value, _: &CryptoKey, _: Vec<u8>) -> Promise<Vec<u8>> {
        unreachable!()
    }
    fn export_jwk(&self, _: &CryptoKey) -> Promise<Value> {
        unreachable!()
    }
    fn get_random_values(&self, buffer: &mut [u8]) -> Result<(), Error> {
        buffer.fill(0x5a);
        Ok(())
    }
}

/// A key that answers with a finished CMS.
fn service(sign: impl Fn(CmsSignRequest) -> Promise<Vec<u8>> + 'static) -> CmsSigner {
    CmsSigner {
        sign: Rc::new(sign),
        hash: None,
        max_cms_bytes: None,
        claimed_attributes: Vec::new(),
    }
}

/// A timestamp authority over the fixture authority's key.
fn timestamp_authority() -> CmsSigner {
    service(|request| {
        let authority = test_raw_signer(&fixture("keys", "tsa"), vec![fixture("certs", "tsa")]);
        Promise::spawn(async move {
            let (digest, hash) = (request.digest, Digest::Sha256);
            let input = BuildTimestampTokenInput { digest, hash, authority, gen_time: None };
            build_timestamp_token(&OnlyRandom, input).await
        })
    })
}

struct Anchors;

impl TrustPort for Anchors {
    fn anchors(&self) -> Promise<Vec<Vec<u8>>> {
        Promise::resolved(vec![fixture("certs", "root"), fixture("certs", "tsa")])
    }
    fn has_qualification(&self) -> bool {
        false
    }
}

fn block_on<T: 'static>(future: impl Future<Output = T> + 'static) -> T {
    let out: Rc<RefCell<Option<T>>> = Rc::default();
    let slot = out.clone();
    rt::spawn(async move {
        *slot.borrow_mut() = Some(future.await);
    });
    rt::run_until_stalled();
    out.borrow_mut().take().expect("the future settled")
}

fn set_clock() {
    rt::reset();
    rt::advance(NOW);
}

fn field() -> Map<String, Value> {
    json!({ "field": { "kind": "fqn", "name": "sig" } }).as_object().unwrap().clone()
}

fn sign(
    doc: &Rc<Doc>,
    input: Map<String, Value>,
    key: SignerPort,
    timestamp_authority: Option<CmsSigner>,
    after_prepare: Option<AfterPrepare>,
) -> Result<Value, Error> {
    let options = TimestampOptions { timestamp_authority, timestamp_trust: None };
    block_on(sign_after_prepare(doc.clone(), input, key, options, after_prepare))
}

fn validate(doc: &Rc<Doc>) -> Vec<Value> {
    let options = ValidateOptions { trust: Some(Rc::new(Anchors)), ..Default::default() };
    let verdicts = block_on(validate_signatures(doc.clone(), options)).unwrap();
    verdicts.as_array().unwrap().clone()
}

/// The claims a verdict carries.
fn claims_of(verdict: &Value) -> Vec<ClaimedAttribute> {
    assert_eq!(verdict["cms"]["claimedAttributesProblem"], Value::Null);
    let claims = verdict["cms"]["claimedAttributes"].as_array().expect("claims");
    claims
        .iter()
        .map(|claim| ClaimedAttribute {
            oid: claim["oid"].as_str().unwrap().into(),
            values: claim["values"]
                .as_array()
                .unwrap()
                .iter()
                .map(|value| Bytes::from_json(value).unwrap().0)
                .collect(),
        })
        .collect()
}

fn facts() -> Vec<ClaimedAttribute> {
    vec![
        claimed_email_address(EMAIL).unwrap(),
        claimed_text(DEPARTMENT, "Finance").unwrap(),
        claimed_bytes(RECORD, &[7; 32]).unwrap(),
    ]
}

fn address(email: &str) -> Vec<ClaimedAttribute> {
    vec![claimed_email_address(email).unwrap()]
}

// ── facts stated inside a signature ──────────────────────────────────────────

/// Upstream's test authority also answers for revocation, and its verdict
/// is `longTerm.enabled`. Here the stored data is the certificates.
// ts: packages/core/signature/test/claims.test.ts:86
#[test]
fn come_back_from_a_signature_with_a_timestamp_long_term_data_and_a_document_timestamp() {
    set_clock();
    let doc = Doc::unsigned();
    sign(&doc, field(), SignerPort::Raw(stating(facts())), Some(timestamp_authority()), None)
        .unwrap();
    let certificates = ["inter", "root"].map(|name| Bytes(fixture("certs", name)).to_json());
    doc.answer("signatures.addValidationInfo", vec![json!({ "certificates": certificates })])
        .unwrap();
    let timestamp = json!({ "kind": "timestamp" }).as_object().unwrap().clone();
    sign(&doc, timestamp, SignerPort::Cms(timestamp_authority()), None, None).unwrap();

    let verdicts = validate(&Doc::open(doc.download()));
    assert_eq!(verdicts.len(), 2);
    assert_eq!(verdicts[0]["summary"], "valid", "{}", verdicts[0]);
    assert_eq!(verdicts[0]["timestamp"]["trust"], "trusted", "{}", verdicts[0]["timestamp"]);
    let claims = claims_of(&verdicts[0]);
    assert_eq!(claims, facts());
    assert_eq!(claims[0].oid, EMAIL_ADDRESS_OID);
    assert_eq!(claimed_text_of(&claims[0]).as_deref(), Some(EMAIL));
    assert_eq!(claimed_bytes_of(&claims[2]), Some(vec![7; 32]));
    assert_eq!(verdicts[1]["summary"], "valid", "{}", verdicts[1]);
    assert_eq!(claims_of(&verdicts[1]), []);
}

// ts: packages/core/signature/test/claims.test.ts:104
#[test]
fn make_the_signature_invalid_when_one_is_changed_in_the_file() {
    set_clock();
    let doc = Doc::unsigned();
    sign(&doc, field(), SignerPort::Raw(stating(facts())), None, None).unwrap();
    let mut signed = doc.download();
    assert_eq!(validate(&Doc::open(signed.clone()))[0]["summary"], "valid");
    // `/Contents` is written in hex: change the first letter of the address,
    // `m`, to `n`.
    let written: String = EMAIL.bytes().map(|b| format!("{b:02x}")).collect();
    let at = signed
        .windows(written.len())
        .position(|w| w.eq_ignore_ascii_case(written.as_bytes()))
        .expect("the address in the file");
    signed[at + 1] = b'e';
    let verdict = validate(&Doc::open(signed)).remove(0);
    assert_eq!(verdict["summary"], "invalid", "{verdict}");
    // What is claimed is read all the same, so only the verdict tells.
    assert_eq!(claimed_text_of(&claims_of(&verdict)[0]).as_deref(), Some("narcus@example.com"));
}

// ts: packages/core/signature/test/claims.test.ts:120
#[test]
fn are_counted_in_the_room_reserved() {
    set_clock();
    let doc = Doc::unsigned();
    let key = stating(vec![claimed_bytes(RECORD, &[1; 20_000]).unwrap()]);
    let answer = sign(&doc, field(), SignerPort::Raw(key), None, None).unwrap();
    assert_eq!(answer["signature"]["signed"], true, "{answer}");
    let verdict = validate(&doc).remove(0);
    assert_eq!(verdict["summary"], "valid", "{verdict}");
    assert_eq!(claimed_bytes_of(&claims_of(&verdict)[0]), Some(vec![1; 20_000]));
}

// ts: packages/core/signature/test/claims.test.ts:131
#[test]
fn are_refused_before_anything_is_prepared_and_before_the_key_is_asked() {
    set_clock();
    let doc = Doc::unsigned();
    let asked = Rc::new(Cell::new(0));
    let count = asked.clone();
    let key_signs: Rc<dyn Fn(Vec<u8>) -> Promise<Vec<u8>>> = Rc::new(move |_| {
        count.set(count.get() + 1);
        Promise::resolved(Vec::new())
    });
    let refused = |key: SignerPort, input: Map<String, Value>| {
        let error = sign(&doc, input, key, None, None).unwrap_err();
        assert_eq!(error.code(), Some("InvalidArg"), "{error:?}");
        let field = error.member("details").unwrap()["field"].as_str().unwrap().to_string();
        assert!(field.starts_with("claimedAttributes"), "{field}");
    };
    let claim = claimed_text(DEPARTMENT, "Finance").unwrap();
    let raw = |claims| RawSigner { sign: key_signs.clone(), ..stating(claims) };
    refused(SignerPort::Raw(raw(vec![claim.clone(), claim.clone()])), field());
    let mut pkcs7 = field();
    pkcs7.insert("subFilter".into(), json!("adbe.pkcs7.detached"));
    refused(SignerPort::Raw(raw(vec![claim.clone()])), pkcs7);
    // A service returns a finished signature: nothing could be added to it.
    let sign_digest = key_signs.clone();
    let remote = service(move |request| sign_digest(request.digest));
    refused(SignerPort::Cms(CmsSigner { claimed_attributes: vec![claim], ..remote }), field());

    assert_eq!(asked.get(), 0);
    assert_eq!(doc.calls.borrow().clone(), Vec::<String>::new());
    let snapshot = doc.answer("signatures.list", Vec::new()).unwrap();
    assert_eq!(snapshot["signatures"][0]["signed"], false);
}

/// A signing takes its key by value, so what the app does to its own copy
/// can't reach it. Upstream copies what it is given.
// ts: packages/core/signature/test/claims.test.ts:152
#[test]
fn are_the_ones_given_when_the_signing_started_whatever_happens_to_them_after() {
    type Change = fn(&mut Vec<ClaimedAttribute>);
    let changes: [(&str, Change); 5] = [
        ("another list", |claims| *claims = address("bob@example.com")),
        ("another claim in the list", |claims| claims[0] = address("bob@example.com").remove(0)),
        ("other bytes in a value", |claims| {
            claims[0].values[0][2..7].copy_from_slice(b"mallo");
        }),
        ("an empty list", Vec::clear),
        ("a claim that cannot be written", |claims| {
            claims[0] = ClaimedAttribute { oid: "x".into(), values: Vec::new() };
        }),
    ];
    let alice = || address("alice@example.com");
    for (what, change) in changes {
        set_clock();
        let doc = Doc::unsigned();
        let key = Rc::new(RefCell::new(stating(alice())));
        let given = SignerPort::Raw(key.borrow().clone());
        let changed = key.clone();
        let once_prepared: AfterPrepare = Rc::new(move |_| {
            change(&mut changed.borrow_mut().claimed_attributes);
            Promise::resolved(())
        });
        sign(&doc, field(), given, None, Some(once_prepared)).unwrap();
        assert_ne!(key.borrow().claimed_attributes, alice(), "{what}");
        assert_eq!(claims_of(&validate(&doc)[0]), alice(), "{what}, once prepared");
    }
}

// ts: packages/core/signature/test/claims.test.ts:192
#[test]
fn do_not_mix_when_one_key_signs_two_documents_at_once() {
    set_clock();
    let emails = ["alice@example.com", "bob@example.com", "carol@example.com"];
    let mut key = stating(Vec::new());
    // Every signing is prepared before any key signs.
    let held: Rc<RefCell<Vec<rt::Resolver<()>>>> = Rc::default();
    let docs: Vec<Rc<Doc>> = emails
        .iter()
        .map(|email| {
            let doc = Doc::unsigned();
            key.claimed_attributes = address(email);
            let holding = held.clone();
            let hold: AfterPrepare = Rc::new(move |_| {
                let (promise, resolver) = Promise::pending();
                holding.borrow_mut().push(resolver);
                promise
            });
            let options = TimestampOptions::default();
            let port = SignerPort::Raw(key.clone());
            let signing = sign_after_prepare(doc.clone(), field(), port, options, Some(hold));
            rt::spawn(async move {
                signing.await.expect("the signing completes");
            });
            rt::run_until_stalled();
            doc
        })
        .collect();
    assert_eq!(held.borrow().len(), emails.len());
    for resolver in held.borrow_mut().drain(..).rev() {
        resolver.resolve(());
    }
    rt::run_until_stalled();
    for (doc, email) in docs.iter().zip(emails) {
        assert_eq!(claims_of(&validate(doc)[0]), address(email));
    }
}

// ts: packages/core/signature/test/claims.test.ts:205
#[test]
fn can_be_stated_by_a_server_that_builds_the_signature_from_the_digest_alone() {
    set_clock();
    let on_the_server = service(|request| {
        Promise::spawn(build_detached_cms(BuildInput {
            digest: request.digest,
            hash: Digest::Sha256,
            profile: Profile::CadesB,
            signer: stating(facts()),
            signing_time: None,
        }))
    });
    let doc = Doc::unsigned();
    sign(&doc, field(), SignerPort::Cms(on_the_server), Some(timestamp_authority()), None).unwrap();
    let verdict = validate(&doc).remove(0);
    assert_eq!(verdict["summary"], "valid", "{verdict}");
    assert_eq!(claims_of(&verdict), facts());
}
