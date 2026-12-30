#![cfg(feature = "uniffi")]
//! Migrated by hand to the Task 13.25 plugin: the engine's current ref
//! spelling, the
//! `cancelPending` and per-field `can_sign`/`can_fill` verbs, and
//! `SignatureEvent::InvalidationPredicted`.

use std::future::Future;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use epdf_ffi::{
    CancelToken, FormFieldRef, KernelThread, PageRef, Point, ResourceStatus, ViewerError,
};
use epdf_plugin_annotation::annotation_plugin;
use epdf_plugin_form::form_plugin;
use epdf_plugin_interaction::{InteractionConfig, interaction_plugin};
use epdf_plugin_signature::ffi::{
    SignatureCoverage, SignatureEvent, SignatureEventListener, SignatureHandle, SignatureMode,
    SignatureModificationLevel, SignatureModificationsBasis, SignatureSummary,
    SignatureValidateRequest,
};
use epdf_plugin_signature::{SIGNATURE, SignatureConfig, signature_plugin};
use epdf_plugin_stamp::{LocalEngine, STAMP, StampAssetEngine, StampConfig, stamp_plugin};
use futures::executor::block_on;
use plugin_conformance::fake_engine::{AsEngine, FakeEngine};
use plugin_conformance::test_kernel::{Reply, TestKernel, TestSpec, settle};
use serde_json::{Value, json};

#[derive(Default)]
struct Events(Mutex<Vec<SignatureEvent>>, AtomicUsize);

impl SignatureEventListener for Events {
    fn on_event(&self, event: SignatureEvent) {
        self.0.lock().unwrap().push(event);
    }
    fn on_end(&self) {
        self.1.fetch_add(1, Ordering::SeqCst);
    }
}

fn field(n: u32) -> Value {
    json!({ "kind": "objectNumber", "objectNumber": n })
}

fn page() -> Value {
    json!({ "kind": "objectNumber", "objectNumber": 1 })
}

/// One signed field (12) over revision 0 of two, one unsigned (14).
fn snapshot() -> Value {
    let signer = json!({ "name": "Ana", "reason": null, "location": null, "contactInfo": null,
                         "signedAt": "2026-09-01T12:00:00Z" });
    let base = |n: u32, signed: bool| {
        json!({
            "index": if n == 12 { 0 } else { 1 }, "field": field(n), "fieldName": format!("Sig{n}"),
            "widget": { "ref": { "kind": "objectNumber", "page": page(), "objectNumber": n + 1 },
                        "objectNumber": n + 1, "page": page() },
            "signed": signed, "kind": "signature",
            "filter": if signed { json!("Adobe.PPKLite") } else { Value::Null },
            "subFilter": if signed { json!("ETSI.CAdES.detached") } else { Value::Null },
            "byteRange": if signed { json!([0, 100, 200, 50]) } else { Value::Null },
            "contentsSizeBytes": if signed { 8192 } else { 0 },
            "coverage": if signed { json!("whole-revision") } else { Value::Null },
            "revisionIndex": if signed { json!(0) } else { Value::Null },
            "signer": signer, "docMdp": null, "catalogCertification": false,
            "fieldMdp": null, "lock": null, "seedValue": null
        })
    };
    json!({
        "chainValid": true,
        "revisions": [
            { "index": 0, "end": 250, "xrefOffset": 180, "signatureIndex": 0 },
            { "index": 1, "end": 400, "xrefOffset": 330, "signatureIndex": null }
        ],
        "signatures": [base(12, true), base(14, false)],
        "protection": { "enforced": null, "judged": "annotate", "certification": null,
                        "fieldLocks": [], "policyVersion": 5 }
    })
}

fn analysis() -> Value {
    json!({ "mode": "authoritative", "policyVersion": 5,
            "basis": { "version": { "sha256": "x", "sizeBytes": 400 }, "editsVersion": 0, "source": "persisted" },
            "since": { "revisionIndex": 0, "signatureIndex": 0 }, "until": { "revisionIndex": 1 },
            "restrictions": [],
            "current": { "verdict": "permitted", "complete": true, "findings": [], "method": "net-state",
                         "primary": { "rule": "annotation", "verdict": "permitted", "objectNumber": 9 } },
            "later": { "revisionCount": 1, "undoneObjectNumbers": [] },
            "verdict": "permitted", "steps": [] })
}

fn spec() -> TestSpec {
    spec_listing(snapshot())
}

/// The form's one signature field, 14 (widget 15), as `forms.list` answers
/// it.
fn form_field_14() -> Value {
    json!({
        "ref": field(14), "name": "Sig14", "origin": "acroform", "readOnly": false,
        "required": false, "noExport": false, "alternateName": null, "mappingName": null,
        "valueEntry": { "kind": "none" }, "defaultValueEntry": { "kind": "none" },
        "groupId": null, "createdBy": null, "createdAt": null, "filledBy": null,
        "filledByName": null, "filledAt": null, "importedBy": null,
        "widgets": [{ "ref": { "kind": "objectNumber", "page": page(), "objectNumber": 15 },
                      "objectNumber": 15, "page": page() }],
        "family": "signature"
    })
}

/// `spec()`, with `signatures.list` answering `listed`.
fn spec_listing(listed: Value) -> TestSpec {
    spec_with(listed, json!("*"))
}

/// `spec_listing`, the session granted `allows` (`"*"` for everything).
fn spec_with(listed: Value, allows: Value) -> TestSpec {
    let bx = json!({ "left": 0, "bottom": 0, "right": 600, "top": 800 });
    TestSpec::new(json!({
        "documents": { "a": {
            "id": "a",
            "pages": [{ "index": 0, "ref": page(), "label": null,
                        "size": { "width": 600, "height": 800 }, "rotation": 0, "userUnit": 1,
                        "boxes": { "media": bx, "crop": bx } }],
            "security": { "allows": allows },
            "services": ["signatures"]
        } }
    }))
    .respond("signatures.list", move |_| Ok(Reply::value(listed.clone())))
    .respond("signatures.contents", |_| Ok(Reply::value(json!({ "$bytes": "MAA=" }))))
    .respond("signatures.digest", |_| Ok(Reply::value(json!({ "$bytes": "AA==" }))))
    .respond("signatures.analyze", |_| Ok(Reply::value(analysis())))
    // Every validation reads the document validation data first (upstream 67ed292a6).
    .respond("signatures.getValidationInfo", |_| {
        Ok(Reply::value(json!({ "certificates": [], "ocspResponses": [], "crls": [] })))
    })
    .respond("signatures.downloadRevision", |_| Ok(Reply::value(json!({ "$bytes": "JVBERi0=" }))))
    .respond("forms.list", |_| {
        Ok(Reply::value(json!({ "formKind": "acroform", "needsAppearances": false,
                                "calculationOrder": [], "fields": [form_field_14()] })))
    })
}

/// A kernel with interaction, form and signature, built on the kernel
/// thread (the plugin's config and the spec hold `Rc`s).
fn handle_with(
    config: impl FnOnce() -> SignatureConfig + Send + 'static,
    spec: impl FnOnce() -> TestSpec + Send + 'static,
) -> (KernelThread<TestKernel>, Arc<SignatureHandle>) {
    let thread = KernelThread::spawn(move |_| {
        TestKernel::open(
            vec![
                interaction_plugin(InteractionConfig::default()),
                form_plugin(None),
                signature_plugin(config()),
            ],
            spec(),
        )
    })
    .unwrap();
    let post = thread.post();
    let handle = block_on(
        thread.call(move |k| SignatureHandle::new(k.capability(&SIGNATURE).unwrap(), post)),
    )
    .unwrap();
    (thread, handle)
}

fn handle() -> (KernelThread<TestKernel>, Arc<SignatureHandle>) {
    handle_with(SignatureConfig::default, spec)
}

fn code(error: &ViewerError) -> Option<&str> {
    match error {
        ViewerError::Kernel { code, .. } => code.as_deref(),
        ViewerError::Closed => None,
    }
}

#[test]
fn refresh_decodes_the_snapshot() {
    let (_thread, s) = handle();
    let snapshot = block_on(s.refresh(CancelToken::new())).unwrap().unwrap();
    assert!(snapshot.chain_valid);
    assert_eq!(snapshot.revisions.len(), 2);
    assert_eq!(snapshot.protection.judged, Some(SignatureModificationLevel::Annotate));
    assert_eq!(block_on(s.status()).unwrap(), ResourceStatus::Ready);
    let signed = block_on(s.signatures()).unwrap();
    assert_eq!(signed.len(), 1);
    assert_eq!(signed[0].coverage, Some(SignatureCoverage::WholeRevision));
    assert_eq!(signed[0].signer.name.as_deref(), Some("Ana"));
    assert_eq!(signed[0].byte_range, Some(vec![0, 100, 200, 50]));
    let widget = signed[0].widget.clone().unwrap();
    assert_eq!(widget.annot_object_number, 13);
    assert!(widget.annotation.is_some());
    assert_eq!(block_on(s.unsigned_fields()).unwrap().len(), 1);
    let one =
        block_on(s.signature(FormFieldRef::ObjectNumber { field_object_number: 14 })).unwrap();
    assert_eq!(one.map(|s| s.signed), Some(false));
    assert!(block_on(s.snapshot()).unwrap().is_some());
}

/// `SignatureHandle::reveal` by each kind of ref, over the document of the `signature-reveal`
/// vectors: `Sig1` is on page 2, and `Sig2` has no size.
#[test]
fn reveal_takes_the_stage_to_the_field() {
    use epdf_plugin_stage::{STAGE, StagePluginOptions, stage_plugin};
    let thread = KernelThread::spawn(|_| {
        let engine =
            plugin_conformance::load("plugins/signature-reveal.json")["cases"][0]["engine"].clone();
        let kernel = TestKernel::open(
            vec![
                interaction_plugin(InteractionConfig::default()),
                form_plugin(None),
                stage_plugin(StagePluginOptions::default()),
                signature_plugin(SignatureConfig::default()),
            ],
            TestSpec::new(engine),
        )?;
        let size = serde_json::from_value(json!({ "width": 300, "height": 200 })).unwrap();
        kernel.capability(&STAGE)?.set_viewport_size(size)?;
        epdf_kernel::rt::run_until_stalled();
        Ok(kernel)
    })
    .unwrap();
    let post = thread.post();
    let s = block_on(
        thread.call(move |k| SignatureHandle::new(k.capability(&SIGNATURE).unwrap(), post)),
    )
    .unwrap();
    // The page it ends on, from the first one.
    let after_reveal = |field: FormFieldRef| {
        block_on(thread.call(|k| {
            k.capability(&STAGE).unwrap().go_to_page(0, None);
            epdf_kernel::rt::advance(1000.0);
        }))
        .unwrap();
        block_on(s.reveal(field)).unwrap();
        block_on(thread.call(|k| {
            epdf_kernel::rt::advance(1000.0);
            k.capability(&STAGE).unwrap().get_current_page()
        }))
        .unwrap()
    };
    let by_number = |field_object_number| FormFieldRef::ObjectNumber { field_object_number };
    let second = after_reveal(by_number(1));
    assert_ne!(second, after_reveal(by_number(2)), "a field of no size");
    assert_eq!(second, after_reveal(FormFieldRef::Fqn { name: "Sig1".into() }));
}

#[test]
fn a_snapshot_the_record_cannot_hold_is_invalid_state() {
    let bad = || spec_listing(json!({ "chainValid": "yes" }));
    let (_thread, s) = handle_with(SignatureConfig::default, bad);
    let error = block_on(s.refresh(CancelToken::new())).unwrap_err();
    assert_eq!(code(&error), Some("invalid-state"), "{error:?}");
}

#[test]
fn without_anchors_a_good_signature_is_at_best_valid_untrusted() {
    let (_thread, s) = handle();
    block_on(s.refresh(CancelToken::new())).unwrap();
    let verdicts =
        block_on(s.validate(SignatureValidateRequest::default(), CancelToken::new())).unwrap();
    assert_eq!(verdicts.len(), 1);
    // The fake CMS is not a real signature, so this one is indeterminate or
    // invalid; it is never `Valid` without anchors.
    assert_ne!(verdicts[0].summary, SignatureSummary::Valid);
    assert_eq!(verdicts[0].modifications.basis, SignatureModificationsBasis::Persisted);
    assert_eq!(block_on(s.verdicts()).unwrap().map(|v| v.len()), Some(1));
    let field = FormFieldRef::ObjectNumber { field_object_number: 12 };
    assert!(block_on(s.verdict(field)).unwrap().is_some());
}

#[test]
fn analyze_changes_decodes_the_analysis() {
    let (_thread, s) = handle();
    block_on(s.refresh(CancelToken::new())).unwrap();
    let analysis =
        block_on(s.analyze_changes(0, SignatureModificationsBasis::Persisted, CancelToken::new()))
            .unwrap();
    assert_eq!(analysis.later_revisions, 1);
    assert_eq!(analysis.primary.unwrap().object_number, 9);
}

#[test]
fn mode_defaults_to_visual_without_a_key() {
    // Filling granted, signing not: `canSign` and `canFill` read the
    // session's grants for the form's field 14 (`services/authority.ts`).
    // A mark in a signature field is its signer's to place, so `canFill`
    // asks what signing asks (upstream ceeb36bae).
    let grants =
        || spec_with(snapshot(), json!(["doc.forms.read", "doc.forms.fill", "doc.download"]));
    let (_thread, s) = handle_with(SignatureConfig::default, grants);
    assert_eq!(block_on(s.mode()).unwrap(), SignatureMode::Visual);
    let field = FormFieldRef::ObjectNumber { field_object_number: 14 };
    assert!(!block_on(s.can_sign(field.clone())).unwrap());
    assert!(!block_on(s.can_fill(field)).unwrap());
    assert!(!block_on(s.can_certify()).unwrap());
    assert!(!block_on(s.is_busy()).unwrap());
    assert_eq!(block_on(s.pending()).unwrap(), None);
}

#[test]
fn set_target_is_observed() {
    let (_thread, s) = handle();
    let events = Arc::new(Events::default());
    let _sub = s.subscribe(events.clone());
    block_on(s.refresh(CancelToken::new())).unwrap();
    let unsigned = block_on(s.unsigned_fields()).unwrap();
    block_on(s.set_target(Some(unsigned[0].field.clone()))).unwrap();
    assert_eq!(block_on(s.target()).unwrap(), Some(unsigned[0].field.clone()));
    block_on(s.request_inspection(unsigned[0].field.clone())).unwrap();
    let seen = events.0.lock().unwrap();
    assert!(
        seen.iter().any(|e| matches!(e, SignatureEvent::TargetChanged { field: Some(_) })),
        "{seen:?}"
    );
    assert!(
        seen.iter().any(|e| matches!(e, SignatureEvent::InspectionRequested { .. })),
        "{seen:?}"
    );
}

#[test]
fn read_revision_answers_bytes() {
    let (_thread, s) = handle();
    block_on(s.refresh(CancelToken::new())).unwrap();
    let field = block_on(s.signatures()).unwrap()[0].field.clone();
    let bytes = block_on(s.read_revision(field, CancelToken::new())).unwrap();
    assert!(bytes.starts_with(b"%PDF-"));
}

#[test]
fn a_closed_documents_capability_refuses_with_instance_closed() {
    let (thread, s) = handle();
    block_on(thread.call(|k| k.close())).unwrap().unwrap();
    for error in [
        block_on(s.snapshot()).map(|_| ()).unwrap_err(),
        block_on(s.status()).map(|_| ()).unwrap_err(),
        block_on(s.refresh(CancelToken::new())).map(|_| ()).unwrap_err(),
    ] {
        assert_eq!(code(&error), Some("instance-closed"), "{error:?}");
    }
}

#[test]
fn closing_the_document_ends_its_subscriptions() {
    let (thread, s) = handle();
    let events = Arc::new(Events::default());
    let _sub = s.subscribe(events.clone());
    block_on(thread.call(|k| k.close())).unwrap().unwrap();
    assert_eq!(events.1.load(Ordering::SeqCst), 1);
}

// ── signing (Task 8) ─────────────────────────────────────────────────────────

use epdf_plugin_signature::ffi::{
    SignatureDigest, SignatureKeyAlgorithm, SignatureMark, SignaturePlaceTarget,
    SignatureSignCompletion, SignatureSignInput, SignatureSigner, SignatureSignerInput,
};
use rsa::pkcs8::DecodePrivateKey;
use rsa::{Pkcs1v15Sign, PrivateKey};
use sha2::Digest as _;

const KEYS: &str = "packages/engine/main/test/fixtures/signature-compat/keys";

fn repo_file(path: &str) -> Vec<u8> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    std::fs::read(root.join(path)).unwrap()
}

fn pem_body(pem: &[u8]) -> Vec<u8> {
    use base64::Engine as _;
    let body: String =
        String::from_utf8_lossy(pem).lines().filter(|l| !l.starts_with("-----")).collect();
    base64::engine::general_purpose::STANDARD.decode(body).unwrap()
}

struct TestSigner {
    key: PrivateKey,
    chain: Vec<Vec<u8>>,
    fail: bool,
}

impl TestSigner {
    fn load(fail: bool) -> Self {
        let key = PrivateKey::from_pkcs8_der(&pem_body(&repo_file(&format!(
            "{KEYS}/TEST-ONLY-private-key.pem"
        ))))
        .unwrap();
        let cert = pem_body(&repo_file(&format!("{KEYS}/TEST-ONLY-signer.pem")));
        TestSigner { key, chain: vec![cert], fail }
    }
}

impl SignatureSigner for TestSigner {
    fn certificate_chain(&self) -> Result<Vec<Vec<u8>>, ViewerError> {
        Ok(self.chain.clone())
    }
    fn algorithm(&self) -> SignatureKeyAlgorithm {
        SignatureKeyAlgorithm::RsaPkcs1
    }
    fn digest(&self) -> SignatureDigest {
        SignatureDigest::Sha256
    }
    fn sign(&self, message: Vec<u8>, completion: Arc<SignatureSignCompletion>) {
        if self.fail {
            return completion.fail_with(epdf_ffi::HostFailure {
                name: "UserCancelled".into(),
                code: Some("operation-cancelled".into()),
                detail: "the user cancelled".into(),
            });
        }
        completion.finish(
            self.key
                .sign(Pkcs1v15Sign::new::<sha2::Sha256>(), &sha2::Sha256::digest(&message))
                .unwrap(),
        )
    }
}

/// The unsigned field (14), signed.
fn signed_14() -> Value {
    let mut s = snapshot()["signatures"][1].clone();
    s["signed"] = json!(true);
    s["coverage"] = json!("whole-revision");
    s["revisionIndex"] = json!(1);
    s["byteRange"] = json!([0, 300, 400, 100]);
    s
}

thread_local! {
    /// The input `signatures.prepare` was last sent, on the kernel thread.
    static PREPARE_INPUT: std::cell::RefCell<Value> = const { std::cell::RefCell::new(Value::Null) };
}

/// [`sealing_spec`], and a parked signing can be cancelled.
fn signing_spec(cms: Arc<Mutex<Option<Value>>>) -> TestSpec {
    sealing_spec(cms)
        // A cancel that discards the parked candidate publishes its notice,
        // as the engine's host does; the mirror clears `pending` on it
        // (`model.ts:145-146`).
        .respond("signatures.cancel", |args| {
            let signing_id = args.first().cloned().unwrap_or(Value::Null);
            let event = json!({
                "type": "signatures.cancelled", "signingId": signing_id, "origin": origin()
            });
            Ok(Reply { value: json!({ "status": "cancelled" }), events: vec![event] })
        })
}

/// `spec()` plus prepare and complete responders that record the CMS.
fn sealing_spec(cms: Arc<Mutex<Option<Value>>>) -> TestSpec {
    spec()
        .respond("signatures.prepare", |args| {
            PREPARE_INPUT.with(|p| *p.borrow_mut() = args.first().cloned().unwrap_or(Value::Null));
            let prepared = json!({
                "signingId": "s1", "digest": { "$bytes": "AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8=" },
                "algorithm": "sha256", "byteRange": [0, 100, 200, 50], "contentsSizeBytes": 8192,
                "subFilter": "ETSI.CAdES.detached",
                "expectedVersion": { "baseSha256": "x", "editsVersion": 0 }, "expiresAt": null
            });
            // The engine publishes the parked signing before it answers;
            // the plugin's mirror folds it (`model.ts:143-144`).
            let mut event = prepared.clone();
            event["type"] = json!("signatures.prepared");
            event["field"] = field(14);
            event["origin"] = origin();
            Ok(Reply { value: prepared, events: vec![event] })
        })
        .respond("signatures.complete", move |args| {
            *cms.lock().unwrap() = args.first().and_then(|a| a.get("cms")).cloned();
            let completed = json!({
                "status": "completed", "signature": signed_14(),
                "version": { "sha256": "y", "sizeBytes": 500 },
                "previous": { "baseSha256": "x", "editsVersion": 0 },
                "protection": snapshot()["protection"].clone(),
                "meta": { "affectedPages": [], "cacheDelta": null, "opId": "s1", "undoable": false }
            });
            // The completion clears the parked signing and fires `onSigned`
            // through the mirror (`model.ts:147-148`, `sync/signatures.ts:69-75`).
            let mut event = completed.clone();
            event["type"] = json!("signatures.completed");
            event["signingId"] = json!("s1");
            event["origin"] = origin();
            Ok(Reply { value: completed, events: vec![event] })
        })
}

/// A local session's event origin.
fn origin() -> Value {
    json!({ "kind": "local", "sessionId": "s1",
        "subject": null, "at": "1970-01-01T00:00:00.000Z", "serverSequence": null })
}

/// A fill staged as one change (#1187): `doc.apply` with the op
/// `forms.setSignatureAppearance`, answered as the engine answers it.
fn mark_applied(args: &[Value]) -> Reply {
    let op = &args[0]["ops"][0];
    assert_eq!(op["type"], "forms.setSignatureAppearance", "a fill is the appearance op");
    let field = form_field_14();
    let op_id = args[1]["opId"].clone();
    let meta = json!({ "affectedPages": [], "cacheDelta": null, "opId": op_id, "undoable": true,
        "changedFields": [field["ref"]], "changedWidgets": field["widgets"], "redrawnWidgets": field["widgets"] });
    Reply {
        value: json!({ "items": [{ "type": "forms.setSignatureAppearance", "field": field,
                                   "widgets": [], "meta": meta }], "meta": meta }),
        events: vec![],
    }
}

fn unsigned_input(s: &SignatureHandle) -> SignatureSignInput {
    block_on(s.refresh(CancelToken::new())).unwrap();
    let field = block_on(s.unsigned_fields()).unwrap()[0].field.clone();
    SignatureSignInput {
        field: Some(field),
        mark: None,
        signer: None,
        certify: None,
        lock: None,
        timestamp_authority: None,
        contents_size_bytes: None,
    }
}

#[test]
fn signing_hands_the_engine_a_cms_from_the_foreign_signer() {
    let cms = Arc::new(Mutex::new(None));
    let seen = cms.clone();
    let (_thread, s) = handle_with(SignatureConfig::default, move || signing_spec(seen));
    let events = Arc::new(Events::default());
    let _sub = s.subscribe(events.clone());
    let input = unsigned_input(&s);
    let done =
        block_on(s.sign(input, Some(Arc::new(TestSigner::load(false))), CancelToken::new(), None))
            .unwrap();
    assert!(done.signature.signed);
    let cms = cms.lock().unwrap().clone().unwrap();
    let der = epdf_kernel::bytes::Bytes::from_json(&cms).unwrap().0;
    assert_eq!(der[0], 0x30);
    assert_eq!(block_on(s.pending()).unwrap(), None);
    assert!(events.0.lock().unwrap().iter().any(|e| matches!(e, SignatureEvent::Signed { .. })));
}

#[test]
fn a_throwing_signer_leaves_nothing_pending() {
    let (_thread, s) = handle_with(SignatureConfig::default, || signing_spec(Arc::default()));
    let input = unsigned_input(&s);
    let error =
        block_on(s.sign(input, Some(Arc::new(TestSigner::load(true))), CancelToken::new(), None))
            .unwrap_err();
    assert_eq!(code(&error), Some("operation-cancelled"), "{error:?}");
    assert_eq!(block_on(s.pending()).unwrap(), None);
    assert!(!block_on(s.is_busy()).unwrap());
}

#[test]
fn signing_without_a_signer_is_invalid_input() {
    let (_thread, s) = handle();
    let input = unsigned_input(&s);
    let error = block_on(s.sign(input, None, CancelToken::new(), None)).unwrap_err();
    assert_eq!(code(&error), Some("invalid-input"), "{error:?}");
}

#[test]
fn a_two_phase_signing_parks_and_a_refused_cms_leaves_it_parked() {
    let (thread, s) = handle_with(SignatureConfig::default, || signing_spec(Arc::default()));
    let input = unsigned_input(&s);
    let prepared = block_on(s.prepare_signature(
        epdf_plugin_signature::ffi::SignaturePrepareInput {
            field: input.field.clone(),
            mark: None,
            signer: Some(SignatureSignerInput {
                name: Some("Ada".into()),
                reason: Some("Approved".into()),
                ..Default::default()
            }),
            certify: None,
            lock: None,
            sub_filter: None,
            digest: Some(SignatureDigest::Sha256),
            timestamp_authority: None,
            contents_size_bytes: None,
        },
        CancelToken::new(),
    ))
    .unwrap();
    assert_eq!(prepared.digest.len(), 32);
    // The signer's facts go to the engine as the input's `signer`.
    let sent = block_on(thread.call(|_| PREPARE_INPUT.with(|p| p.borrow().clone()))).unwrap();
    assert_eq!(sent["signer"], json!({ "name": "Ada", "reason": "Approved" }), "{sent}");
    assert_eq!(block_on(s.pending()).unwrap().map(|p| p.signing_id), Some("s1".to_string()));
    // The CMS is checked against what was prepared before anything is
    // written (upstream b08c0075d): one that is not SignedData is refused,
    // and the signing stays prepared.
    let error =
        block_on(s.complete_signature("s1".into(), vec![0x30, 0], CancelToken::new())).unwrap_err();
    assert_eq!(code(&error), Some("operation-failed"), "{error:?}");
    assert_eq!(block_on(s.pending()).unwrap().map(|p| p.signing_id), Some("s1".to_string()));
}

#[test]
fn a_visual_fill_reaches_the_engine() {
    let filled = Arc::new(Mutex::new(false));
    let saw = filled.clone();
    let (_thread, s) = handle_with(SignatureConfig::default, move || {
        spec().respond("apply", move |args| {
            *saw.lock().unwrap() = true;
            Ok(mark_applied(args))
        })
    });
    let input = unsigned_input(&s);
    let artwork = repo_file("packages/engine/main/test/fixtures/signature_artwork.pdf");
    block_on(s.fill_field(
        input.field.unwrap(),
        SignatureMark::Source { bytes: artwork },
        CancelToken::new(),
    ))
    .unwrap();
    assert!(*filled.lock().unwrap());
}

#[test]
fn placing_a_mark_in_visual_mode_fills_the_field() {
    let (_thread, s) = handle_with(SignatureConfig::default, || {
        spec().respond("apply", |args| Ok(mark_applied(args)))
    });
    let input = unsigned_input(&s);
    let artwork = repo_file("packages/engine/main/test/fixtures/signature_artwork.pdf");
    let result = block_on(s.place_mark(
        SignatureMark::Source { bytes: artwork },
        SignaturePlaceTarget::Field { field: input.field.clone().unwrap() },
        CancelToken::new(),
    ))
    .unwrap();
    assert_eq!(
        result,
        epdf_plugin_signature::ffi::SignaturePlaceResult::Filled { field: input.field.unwrap() }
    );
}

// ── D-1: the foreign transport ──────────────────────────────────────────────

use epdf_plugin_signature::ffi::{
    SignatureCallAuthority, SignatureRevocationRoute, SignatureSettingsPatch,
    SignatureTimestampAuthority, SignatureTransport, SignatureTransportCompletion,
    SignatureTransportHeader, SignatureTransportRequest, SignatureTransportSlot, SlotTransport,
};

/// What a recorded transport answers, in order.
enum Canned {
    Replied(u16, Vec<u8>),
    TimedOut,
    TooLarge,
    Failed(&'static str),
    /// The completion is dropped unanswered.
    Dropped,
}

/// A host transport that answers recorded replies from another thread and
/// keeps every request.
#[derive(Default)]
struct Recorded {
    replies: Mutex<std::collections::VecDeque<Canned>>,
    sent: Mutex<Vec<SignatureTransportRequest>>,
}

impl Recorded {
    fn new(replies: Vec<Canned>) -> Arc<Self> {
        Arc::new(Recorded { replies: Mutex::new(replies.into()), sent: Mutex::default() })
    }
    fn sent(&self) -> Vec<SignatureTransportRequest> {
        self.sent.lock().unwrap().clone()
    }
}

impl SignatureTransport for Recorded {
    fn post(
        &self,
        request: SignatureTransportRequest,
        completion: Arc<SignatureTransportCompletion>,
    ) {
        self.sent.lock().unwrap().push(request);
        let reply = self.replies.lock().unwrap().pop_front();
        std::thread::spawn(move || match reply {
            Some(Canned::Replied(status, body)) => completion.replied(status, body),
            Some(Canned::TimedOut) => completion.timed_out(),
            Some(Canned::TooLarge) => completion.too_large(),
            Some(Canned::Failed(message)) => completion.failed(message.into()),
            Some(Canned::Dropped) | None => drop(completion),
        });
    }
}

/// Fetch `request` through a revocation route over `slot`, on the kernel
/// thread, and wait for the answer here.
fn fetch_through(
    slot: SignatureTransportSlot,
    route: SignatureRevocationRoute,
) -> Result<Vec<u8>, ViewerError> {
    let thread = KernelThread::spawn(|_| Ok(())).unwrap();
    let post = thread.post();
    let (pending, reply) = epdf_ffi::PromiseSlot::pending(post.clone(), |bytes: Vec<u8>| bytes);
    block_on(thread.call(move |_| {
        let transport = std::rc::Rc::new(SlotTransport { slot, post });
        let source = route.source(transport);
        pending.start(Ok(source.fetch(epdf_signature_core::RevocationRequest::Crl {
            url: "http://crl.example/a.crl".into(),
        })));
    }))
    .unwrap();
    block_on(reply)
}

fn route() -> SignatureRevocationRoute {
    SignatureRevocationRoute {
        url: "https://app.example/revocation".into(),
        headers: vec![SignatureTransportHeader { name: "x-session".into(), value: "t".into() }],
        timeout_ms: None,
        retries: Some(0),
        max_reply_bytes: None,
    }
}

fn detail(error: &ViewerError) -> &str {
    match error {
        ViewerError::Kernel { detail, .. } => detail,
        ViewerError::Closed => "closed",
    }
}

#[test]
fn a_revocation_route_round_trips_a_recorded_reply_through_the_foreign_transport() {
    let host = Recorded::new(vec![Canned::Replied(200, vec![0x30, 0x03, 1, 2, 3])]);
    let slot: SignatureTransportSlot = Arc::new(Mutex::new(Some(host.clone())));
    assert_eq!(fetch_through(slot, route()).unwrap(), vec![0x30, 0x03, 1, 2, 3]);
    let sent = host.sent();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].url, "https://app.example/revocation");
    assert_eq!(sent[0].content_type, "application/json");
    assert_eq!(sent[0].headers, route().headers);
    assert_eq!(sent[0].timeout_ms, 10_000);
    assert_eq!(sent[0].max_reply_bytes, 2 * 1024 * 1024);
    let body: Value = serde_json::from_slice(&sent[0].body).unwrap();
    assert_eq!(body, json!({ "kind": "crl", "url": "http://crl.example/a.crl" }));
}

#[test]
fn each_outcome_the_foreign_transport_gives_reads_as_the_client_reads_it() {
    let cases = [
        (Canned::TimedOut, "no reply within 10000 ms"),
        (Canned::TooLarge, "the reply broke off: it is over 2097152 bytes"),
        // A body over the limit is no answer, however much the host read.
        (
            Canned::Replied(200, vec![0; 2 * 1024 * 1024 + 1]),
            "the reply broke off: it is over 2097152 bytes",
        ),
        (Canned::Failed("the name did not resolve"), "the name did not resolve"),
        (Canned::Dropped, "a SignatureTransport completion was dropped without an answer"),
    ];
    for (canned, why) in cases {
        let slot: SignatureTransportSlot = Arc::new(Mutex::new(Some(Recorded::new(vec![canned]))));
        let error = fetch_through(slot, route()).unwrap_err();
        assert_eq!(
            detail(&error),
            format!(
                "http://crl.example/a.crl did not answer through https://app.example/revocation: {why}"
            ),
            "{error:?}"
        );
    }
    let error = fetch_through(SignatureTransportSlot::default(), route()).unwrap_err();
    assert!(detail(&error).ends_with("no transport: set one on the viewer first"), "{error:?}");
}

/// A kernel with interaction, form and the host's signature plugin over
/// `transport`, and its handle.
fn host_handle(
    config: epdf_plugin_signature::ffi::SignatureConfig,
    transport: Option<Arc<dyn SignatureTransport>>,
    spec: impl FnOnce() -> TestSpec + Send + 'static,
) -> (KernelThread<TestKernel>, Arc<SignatureHandle>) {
    host_handle_trusting(config, transport, None, spec)
}

/// A trust a host set that names no anchors: a `trust` setting all the same.
struct NoAnchors;

impl epdf_plugin_signature::ffi::SignatureTrust for NoAnchors {
    fn anchors(&self) -> Result<Vec<Vec<u8>>, ViewerError> {
        Ok(vec![])
    }
}

fn host_handle_trusting(
    config: epdf_plugin_signature::ffi::SignatureConfig,
    transport: Option<Arc<dyn SignatureTransport>>,
    trust: Option<Arc<dyn epdf_plugin_signature::ffi::SignatureTrust>>,
    spec: impl FnOnce() -> TestSpec + Send + 'static,
) -> (KernelThread<TestKernel>, Arc<SignatureHandle>) {
    let trust = Arc::new(Mutex::new(trust.map(epdf_plugin_signature::ffi::TrustSlotValue::Legacy)));
    let slot: SignatureTransportSlot = Arc::new(Mutex::new(transport));
    let plugin_slot = slot.clone();
    let thread = KernelThread::spawn(move |post| {
        TestKernel::open(
            vec![
                interaction_plugin(InteractionConfig::default()),
                form_plugin(None),
                epdf_plugin_signature::ffi::host_plugin(
                    config,
                    Arc::default(),
                    trust,
                    plugin_slot,
                    post,
                ),
            ],
            spec(),
        )
    })
    .unwrap();
    let post = thread.post();
    let handle = block_on(thread.call(move |k| {
        SignatureHandle::with_transport(k.capability(&SIGNATURE).unwrap(), post, slot)
    }))
    .unwrap();
    (thread, handle)
}

fn authority() -> SignatureTimestampAuthority {
    SignatureTimestampAuthority {
        url: "https://tsa.example/stamp".into(),
        hash: None,
        policy: None,
        headers: vec![SignatureTransportHeader { name: "x-api-key".into(), value: "k".into() }],
        timeout_ms: Some(5_000),
        retries: Some(1),
        max_cms_bytes: None,
    }
}

fn prepare_request(s: &SignatureHandle) -> epdf_plugin_signature::ffi::SignaturePrepareInput {
    epdf_plugin_signature::ffi::SignaturePrepareInput {
        field: unsigned_input(s).field,
        mark: None,
        signer: None,
        certify: None,
        lock: None,
        sub_filter: None,
        digest: Some(SignatureDigest::Sha256),
        timestamp_authority: None,
        contents_size_bytes: None,
    }
}

/// Holds the kernel thread in a job until the sender is dropped, so what
/// the test posts meanwhile runs in the order it posted it.
fn hold(thread: &KernelThread<TestKernel>) -> std::sync::mpsc::Sender<()> {
    let (release, held) = std::sync::mpsc::channel::<()>();
    let (running, started) = std::sync::mpsc::channel();
    thread.post()(Box::new(move || {
        let _ = running.send(());
        let _ = held.recv();
    }));
    started.recv().unwrap();
    release
}

/// The error of `call`, whose token is cancelled by the job right behind the
/// one that starts it.
fn cancelled_right_behind<F: Future<Output = Result<(), ViewerError>>>(
    thread: &KernelThread<TestKernel>,
    call: impl FnOnce(Arc<CancelToken>) -> F + Send + 'static,
) -> ViewerError {
    let token = CancelToken::new();
    let release = hold(thread);
    let (asked, posted) = std::sync::mpsc::channel();
    let calling = std::thread::spawn({
        let token = token.clone();
        move || {
            let mut call = Box::pin(call(token));
            // The first poll posts the call's job.
            let mut cx = std::task::Context::from_waker(futures::task::noop_waker_ref());
            assert!(call.as_mut().poll(&mut cx).is_pending());
            asked.send(()).unwrap();
            block_on(call)
        }
    });
    posted.recv().unwrap();
    let cancelling = thread.call(move |_| token.cancel());
    drop(release);
    block_on(cancelling).unwrap();
    calling.join().unwrap().unwrap_err()
}

/// A CMS that completes what the fake engine prepared. It prepares the same
/// digest each time, so what `sign` hands it fits every signing.
fn cms_of_the_prepared_digest() -> Vec<u8> {
    let sealed = Arc::new(Mutex::new(None));
    let seen = sealed.clone();
    let (_thread, s) = handle_with(SignatureConfig::default, move || signing_spec(seen));
    let input = unsigned_input(&s);
    block_on(s.sign(input, Some(Arc::new(TestSigner::load(false))), CancelToken::new(), None))
        .unwrap();
    let cms = sealed.lock().unwrap().take().unwrap();
    epdf_kernel::bytes::Bytes::from_json(&cms).unwrap().0
}

/// A cancel right behind the call: the call has run as far as it goes
/// without waiting, and the seal can't be taken back once it is sent.
#[test]
fn a_completion_cancelled_right_behind_its_call_seals_nothing_and_stays_parked() {
    let cms = cms_of_the_prepared_digest();
    let sealed = Arc::new(Mutex::new(None));
    let seen = sealed.clone();
    let (thread, s) = handle_with(SignatureConfig::default, move || signing_spec(seen));
    block_on(s.prepare_signature(prepare_request(&s), CancelToken::new())).unwrap();
    let error = cancelled_right_behind(&thread, {
        let (s, cms) = (s.clone(), cms.clone());
        move |token| async move { s.complete_signature("s1".into(), cms, token).await.map(|_| ()) }
    });
    assert_eq!(code(&error), Some("operation-cancelled"), "{error:?}");
    assert!(sealed.lock().unwrap().is_none(), "the engine was asked to seal");
    assert_eq!(block_on(s.pending()).unwrap().map(|p| p.signing_id), Some("s1".to_string()));
    assert!(!block_on(s.is_busy()).unwrap());
    // It can be completed later.
    let done = block_on(s.complete_signature("s1".into(), cms, CancelToken::new())).unwrap();
    assert!(done.signature.signed);
    assert_eq!(block_on(s.pending()).unwrap(), None);
}

#[test]
fn a_signing_cancelled_right_behind_its_call_prepares_nothing() {
    let sealed = Arc::new(Mutex::new(None));
    let seen = sealed.clone();
    let (thread, s) = handle_with(SignatureConfig::default, move || signing_spec(seen));
    let input = unsigned_input(&s);
    let error = cancelled_right_behind(&thread, {
        let s = s.clone();
        move |token| async move {
            s.sign(input, Some(Arc::new(TestSigner::load(false))), token, None).await.map(|_| ())
        }
    });
    assert_eq!(code(&error), Some("operation-cancelled"), "{error:?}");
    let sent = block_on(thread.call(|_| PREPARE_INPUT.with(|p| p.borrow().clone()))).unwrap();
    assert_eq!(sent, Value::Null);
    assert!(sealed.lock().unwrap().is_none(), "the engine was asked to seal");
    assert_eq!(block_on(s.pending()).unwrap(), None);
}

#[test]
fn a_prepare_cancelled_right_behind_its_call_parks_nothing() {
    let (thread, s) = handle_with(SignatureConfig::default, || signing_spec(Arc::default()));
    let input = prepare_request(&s);
    let error = cancelled_right_behind(&thread, {
        let s = s.clone();
        move |token| async move { s.prepare_signature(input, token).await.map(|_| ()) }
    });
    assert_eq!(code(&error), Some("operation-cancelled"), "{error:?}");
    assert_eq!(prepare_input(&thread), Value::Null, "the engine was asked to prepare");
    assert_eq!(block_on(s.pending()).unwrap(), None);
    assert!(!block_on(s.is_busy()).unwrap());
}

fn artwork() -> SignatureMark {
    SignatureMark::Source {
        bytes: repo_file("packages/engine/main/test/fixtures/signature_artwork.pdf"),
    }
}

/// `spec()` that takes marks, and how many changes it was sent.
fn counting_marks() -> (Arc<AtomicUsize>, impl FnOnce() -> TestSpec + Send + 'static) {
    let sent = Arc::new(AtomicUsize::new(0));
    let counts = sent.clone();
    let spec = move || {
        spec().respond("apply", move |args| {
            counts.fetch_add(1, Ordering::SeqCst);
            Ok(mark_applied(args))
        })
    };
    (sent, spec)
}

#[test]
fn a_fill_cancelled_right_behind_its_call_stages_nothing() {
    let (sent, spec) = counting_marks();
    let (thread, s) = handle_with(SignatureConfig::default, spec);
    let field = unsigned_input(&s).field.unwrap();
    let error = cancelled_right_behind(&thread, {
        let (s, field) = (s.clone(), field.clone());
        move |token| async move { s.fill_field(field, artwork(), token).await }
    });
    assert_eq!(code(&error), Some("operation-cancelled"), "{error:?}");
    assert_eq!(sent.load(Ordering::SeqCst), 0);
    assert!(!block_on(s.is_busy()).unwrap());
    block_on(s.fill_field(field, artwork(), CancelToken::new())).unwrap();
    assert_eq!(sent.load(Ordering::SeqCst), 1);
}

#[test]
fn a_place_cancelled_right_behind_its_call_stages_nothing() {
    let (sent, spec) = counting_marks();
    let (thread, s) = handle_with(SignatureConfig::default, spec);
    let field = unsigned_input(&s).field.unwrap();
    let error = cancelled_right_behind(&thread, {
        let s = s.clone();
        let target = SignaturePlaceTarget::Field { field };
        move |token| async move { s.place_mark(artwork(), target, token).await.map(|_| ()) }
    });
    assert_eq!(code(&error), Some("operation-cancelled"), "{error:?}");
    assert_eq!(sent.load(Ordering::SeqCst), 0);
    assert!(!block_on(s.is_busy()).unwrap());
}

/// The stamp `doc.apply` places, answered as the engine answers it.
fn stamp_placed(args: &[Value]) -> Reply {
    let op = &args[0]["ops"][0];
    assert_eq!(op["type"], "annotations.create", "a free placement is a stamp");
    assert_eq!(op["data"]["subtype"], "stamp");
    let made =
        json!({ "kind": "objectNumber", "page": page(), "objectNumber": op["objectNumber"] });
    let meta = json!({ "affectedPages": [page()], "cacheDelta": null, "opId": args[1]["opId"],
                       "undoable": true, "changed": [made] });
    let bx = json!({ "x": 100, "y": 100, "width": 100, "height": 100 });
    let stamp = json!({
        "subtype": "stamp", "ref": made, "page": page(), "hasAppearance": true,
        "appearanceState": null, "nm": null, "rect": bx, "contents": null, "subject": null,
        "blendMode": "normal", "invisible": false, "hidden": false, "print": true,
        "noZoom": false, "noRotate": false, "noView": false, "readOnly": false, "locked": false,
        "toggleNoView": false, "lockedContents": false, "reply": null, "popup": null,
        "groupId": null, "author": null, "createdAt": null, "modifiedAt": null, "userId": null,
        "createdBy": null, "modifiedBy": null, "importedBy": null, "actions": null,
        "name": null, "box": bx, "rotation": null
    });
    Reply::value(json!({ "items": [{ "type": "annotations.create", "page": page(),
                                     "annotation": stamp, "meta": meta }], "meta": meta }))
}

/// The engine the stamp plugin reads its libraries with: any PDF is a
/// library of one page.
fn asset_engine() -> StampAssetEngine {
    let bx = json!({ "x": 0, "y": 0, "width": 200, "height": 100 });
    let pages = json!([{ "index": 0, "ref": { "kind": "objectNumber", "objectNumber": 100 },
        "label": null, "size": { "width": 200, "height": 100 }, "rotation": 0, "userUnit": 1,
        "tabOrder": null, "pdfCropBox": { "left": 0, "bottom": 0, "right": 200, "top": 100 },
        "boxes": { "media": bx, "crop": bx, "bleed": bx, "trim": bx, "art": bx } }]);
    let meta = json!({ "affectedPages": [], "cacheDelta": null, "opId": "w", "undoable": true });
    let listing = json!({ "pageCount": 1, "pages": pages, "namedPages": [] });
    let info = json!({ "pieceInfo": { "entries": {}, "modifiedAt": null }, "meta": meta });
    let bytes = |text: &str| epdf_kernel::bytes::Bytes(text.as_bytes().to_vec()).to_json();
    let responses = json!([
        { "path": "pages.list", "value": listing },
        { "path": "metadata.get", "value": { "title": null } },
        { "path": "metadata.update", "value": { "metadata": { "title": "x" }, "meta": meta } },
        { "path": "pieceInfo.get", "value": null },
        { "path": "pieceInfo.update", "value": info },
        { "path": "page.pieceInfo.get", "value": null },
        { "path": "page.pieceInfo.update", "value": info },
        { "path": "pages.setName", "value": { "layout": listing, "meta": meta } },
        { "path": "pages.extract", "value": bytes("%PDF-page") },
        { "path": "page.render.image", "value": { "contentType": "image/png",
            "source": { "kind": "bytes", "bytes": bytes("png") } } },
        { "path": "download", "value": bytes("%PDF-library") },
    ]);
    let engine = FakeEngine::new(json!({
        "documents": { "library": { "local": true, "pages": pages, "responses": responses } },
        "defaultDocument": "library", "responses": []
    }));
    StampAssetEngine::Engine(LocalEngine::new(Rc::new(AsEngine(engine))))
}

/// A kernel that places marks anywhere on a page, its session granted
/// `allows`, and how many changes its engine was sent.
fn placing(allows: Value) -> (KernelThread<TestKernel>, Arc<SignatureHandle>, Arc<AtomicUsize>) {
    let sent = Arc::new(AtomicUsize::new(0));
    let counts = sent.clone();
    let thread = KernelThread::spawn(move |_| {
        let mut spec = spec_with(snapshot(), allows);
        spec.engine["documents"]["a"]["objectNumbers"] = json!([20, 21, 22, 23]);
        TestKernel::open(
            vec![
                interaction_plugin(InteractionConfig::default()),
                annotation_plugin(None),
                form_plugin(None),
                stamp_plugin(StampConfig {
                    asset_engine: Some(Some(asset_engine())),
                    ..Default::default()
                }),
                signature_plugin(SignatureConfig::default()),
            ],
            spec.respond("annotations.list", |_| Ok(Reply::value(json!({ "annotations": [] }))))
                .respond("apply", move |args| {
                    counts.fetch_add(1, Ordering::SeqCst);
                    Ok(stamp_placed(args))
                }),
        )
    })
    .unwrap();
    let post = thread.post();
    let handle = block_on(
        thread.call(move |k| SignatureHandle::new(k.capability(&SIGNATURE).unwrap(), post)),
    )
    .unwrap();
    (thread, handle, sent)
}

/// The middle of page `n`.
fn free_on(n: u32) -> SignaturePlaceTarget {
    SignaturePlaceTarget::Free {
        page: PageRef { page_object_number: n },
        at: Point { x: 300.0, y: 400.0 },
        target_width: None,
        rotation: None,
    }
}

/// The stamp plugin's one asset, imported.
fn imported_asset(thread: &KernelThread<TestKernel>) -> SignatureMark {
    let asset_id = block_on(thread.call(|k| {
        let stamp = k.kernel.capability(&STAMP, None).unwrap();
        let pdf = epdf_kernel::bytes::Bytes(b"%PDF-1.7\n".to_vec()).to_json();
        settle(&stamp.import_library(pdf, Default::default())).unwrap();
        stamp.list_assets(None)[0].id.clone()
    }))
    .unwrap();
    SignatureMark::Asset { asset_id }
}

/// `mark` placed anywhere but in a field is a stamp.
fn a_free_place_heard_right_behind(
    thread: &KernelThread<TestKernel>,
    s: &Arc<SignatureHandle>,
    sent: &AtomicUsize,
    mark: SignatureMark,
) {
    let error = cancelled_right_behind(thread, {
        let (s, mark) = (s.clone(), mark.clone());
        move |token| async move { s.place_mark(mark, free_on(1), token).await.map(|_| ()) }
    });
    assert_eq!(code(&error), Some("operation-cancelled"), "{error:?}");
    assert_eq!(sent.load(Ordering::SeqCst), 0);
    block_on(s.place_mark(mark, free_on(1), CancelToken::new())).unwrap();
    assert_eq!(sent.load(Ordering::SeqCst), 1);
}

#[test]
fn a_free_place_cancelled_right_behind_its_call_places_no_stamp() {
    let (thread, s, sent) = placing(json!("*"));
    a_free_place_heard_right_behind(&thread, &s, &sent, artwork());
}

#[test]
fn a_free_place_of_an_asset_cancelled_right_behind_its_call_places_no_stamp() {
    let (thread, s, sent) = placing(json!("*"));
    let asset = imported_asset(&thread);
    a_free_place_heard_right_behind(&thread, &s, &sent, asset);
}

/// The right to annotate and the page are checked before the call awaits
/// anything, so the caller is told of those, cancelled or not.
#[test]
fn a_refused_free_place_stays_refused_when_cancelled_right_behind_its_call() {
    for (allows, page, refusal) in
        [(json!(["doc.forms.read"]), 1, "permission-denied"), (json!("*"), 99, "not-found")]
    {
        let (thread, s, sent) = placing(allows);
        let error = cancelled_right_behind(&thread, move |token| async move {
            s.place_mark(artwork(), free_on(page), token).await.map(|_| ())
        });
        assert_eq!(code(&error), Some(refusal), "{error:?}");
        assert_eq!(sent.load(Ordering::SeqCst), 0);
    }
}

/// `spec`, whose engine holds each call to `path` until the test answers it.
fn holding(path: &str, mut spec: TestSpec) -> TestSpec {
    spec.engine["documents"]["a"]["responses"] = json!([{ "path": path, "defer": "held" }]);
    spec
}

/// The error of `call`, whose token is cancelled while the engine holds its
/// call to `path`. The engine then gives `answer`, and the log of the
/// engine's calls from the held one on comes back too: an `abort` entry is a
/// held call told to stop.
fn cancelled_while_held<F: Future<Output = Result<(), ViewerError>>>(
    thread: &KernelThread<TestKernel>,
    path: &'static str,
    answer: impl FnOnce(&[Value]) -> Value + Send + 'static,
    call: impl FnOnce(Arc<CancelToken>) -> F,
) -> (ViewerError, Vec<Value>) {
    let from = block_on(thread.call(|k| k.engine.log_len())).unwrap();
    let token = CancelToken::new();
    let mut call = Box::pin(call(token.clone()));
    let mut cx = std::task::Context::from_waker(futures::task::noop_waker_ref());
    assert!(call.as_mut().poll(&mut cx).is_pending());
    // A call that gives its turn up is a few jobs long.
    let held = (0..100).any(|_| {
        block_on(thread.call(move |k| k.engine.log_since(from).iter().any(|e| e["path"] == path)))
            .unwrap()
    });
    assert!(held, "{path} was never called");
    token.cancel();
    let log = block_on(thread.call(move |k| {
        let log = k.engine.log_since(from);
        let sent = log.iter().find(|e| e["path"] == path).unwrap();
        let answer = answer(sent["args"].as_array().unwrap());
        assert!(k.engine.settle("held", Ok(answer)));
        log
    }))
    .unwrap();
    (block_on(call).unwrap_err(), log)
}

/// The appearance the one change in `log` writes. The change wasn't told to
/// stop: the engine writes it.
fn appearance_written(log: &[Value]) -> Value {
    assert_eq!(log.len(), 1, "{log:?}");
    let op = &log[0]["args"][0]["ops"][0];
    assert_eq!(op["type"], "forms.setSignatureAppearance");
    op["appearance"].clone()
}

/// As upstream: what is staged lands, and the caller sees its cancel.
#[test]
fn a_fill_cancelled_after_its_change_is_staged_keeps_the_change() {
    let (thread, s) = handle_with(SignatureConfig::default, || holding("apply", spec()));
    let field = unsigned_input(&s).field.unwrap();
    let (error, log) = cancelled_while_held(
        &thread,
        "apply",
        |args| mark_applied(args).value,
        |token| s.fill_field(field, artwork(), token),
    );
    assert_eq!(code(&error), Some("operation-cancelled"), "{error:?}");
    assert_eq!(appearance_written(&log), artwork_json());
    assert!(!block_on(s.is_busy()).unwrap());
}

fn artwork_json() -> Value {
    let SignatureMark::Source { bytes } = artwork() else { unreachable!() };
    epdf_kernel::bytes::Bytes(bytes).to_json()
}

/// A clear has nothing to read first, so it stages its change in the call,
/// as upstream's does: a cancel that finds it running keeps the change.
#[test]
fn a_clear_cancelled_after_its_change_is_staged_keeps_the_change() {
    let (thread, s) = handle_with(SignatureConfig::default, || holding("apply", spec()));
    let field = unsigned_input(&s).field.unwrap();
    let (error, log) = cancelled_while_held(
        &thread,
        "apply",
        |args| mark_applied(args).value,
        |token| s.clear_field(field, token),
    );
    assert_eq!(code(&error), Some("operation-cancelled"), "{error:?}");
    assert_eq!(appearance_written(&log), Value::Null);
    assert!(!block_on(s.is_busy()).unwrap());
}

/// `cancelPending` asks the engine in the call, as upstream's does. A cancel
/// stops what the engine hasn't begun, and the signing can be completed.
#[test]
fn a_cancel_pending_cancelled_while_the_engine_holds_it_leaves_it_parked() {
    let cms = cms_of_the_prepared_digest();
    let (thread, s) = handle_with(SignatureConfig::default, || {
        holding("signatures.cancel", sealing_spec(Arc::default()))
    });
    block_on(s.prepare_signature(prepare_request(&s), CancelToken::new())).unwrap();
    let (error, log) = cancelled_while_held(
        &thread,
        "signatures.cancel",
        |_| json!({ "status": "cancelled" }),
        |token| s.cancel_pending(token),
    );
    assert_eq!(code(&error), Some("operation-cancelled"), "{error:?}");
    assert!(log.iter().any(|e| e.get("abort").is_some()), "never told to stop: {log:?}");
    assert_eq!(block_on(s.pending()).unwrap().map(|p| p.signing_id), Some("s1".to_string()));
    let done = block_on(s.complete_signature("s1".into(), cms, CancelToken::new())).unwrap();
    assert!(done.signature.signed);
    assert_eq!(block_on(s.pending()).unwrap(), None);
}

#[test]
fn adding_validation_info_cancelled_right_behind_its_call_asks_for_nothing() {
    let config = epdf_plugin_signature::ffi::SignatureConfig {
        revocation: Some(route()),
        ..Default::default()
    };
    let asked = Arc::new(AtomicUsize::new(0));
    let counts = asked.clone();
    let (thread, s) = host_handle_trusting(
        config,
        Some(Recorded::new(vec![])),
        Some(Arc::new(NoAnchors)),
        move || {
            spec().respond("signatures.addValidationInfo", move |_| {
                counts.fetch_add(1, Ordering::SeqCst);
                Ok(Reply::value(
                    json!({ "added": { "certificates": 0, "ocspResponses": 0, "crls": 0 } }),
                ))
            })
        },
    );
    block_on(s.refresh(CancelToken::new())).unwrap();
    let error = cancelled_right_behind(&thread, {
        let s = s.clone();
        move |token| async move { s.add_validation_info(None, token).await.map(|_| ()) }
    });
    assert_eq!(code(&error), Some("operation-cancelled"), "{error:?}");
    assert_eq!(asked.load(Ordering::SeqCst), 0);
}

#[test]
fn a_calls_timestamp_authority_asks_through_the_foreign_transport() {
    let host = Recorded::new(vec![Canned::Replied(503, b"busy".to_vec()), Canned::TimedOut]);
    let (_thread, s) =
        host_handle(Default::default(), Some(host.clone()), || signing_spec(Arc::default()));
    let input = SignatureSignInput {
        timestamp_authority: Some(SignatureCallAuthority::Http { authority: authority() }),
        ..unsigned_input(&s)
    };
    let error =
        block_on(s.sign(input, Some(Arc::new(TestSigner::load(false))), CancelToken::new(), None))
            .unwrap_err();
    assert!(
        detail(&error).contains("the timestamp authority at https://tsa.example/stamp did not answer: no reply within 5000 ms"),
        "{error:?}"
    );
    let sent = host.sent();
    // One retry after the 503.
    assert_eq!(sent.len(), 2);
    for request in &sent {
        assert_eq!(request.url, "https://tsa.example/stamp");
        assert_eq!(request.content_type, "application/timestamp-query");
        assert_eq!(request.headers, authority().headers);
        assert_eq!(request.timeout_ms, 5_000);
        assert_eq!(request.max_reply_bytes, 1024 * 1024);
        // A TimeStampReq with upstream's nonce: INTEGER, 8 octets, the first
        // `01xxxxxx`.
        assert_eq!(request.body[0], 0x30);
        assert!(
            request.body.windows(3).any(|w| w[0] == 0x02 && w[1] == 0x08 && w[2] & 0xc0 == 0x40),
            "{:02x?}",
            request.body
        );
    }
    assert_eq!(sent[0].body, sent[1].body);
    assert_eq!(block_on(s.pending()).unwrap(), None);
}

#[test]
fn a_call_without_an_authority_does_not_ask_the_settings_one() {
    let host = Recorded::new(vec![]);
    let config = epdf_plugin_signature::ffi::SignatureConfig {
        timestamp_authority: Some(authority()),
        ..Default::default()
    };
    let (_thread, s) = host_handle(config, Some(host.clone()), || signing_spec(Arc::default()));
    let input = SignatureSignInput {
        timestamp_authority: Some(SignatureCallAuthority::Without),
        ..unsigned_input(&s)
    };
    let done =
        block_on(s.sign(input, Some(Arc::new(TestSigner::load(false))), CancelToken::new(), None))
            .unwrap();
    assert!(done.signature.signed);
    assert!(host.sent().is_empty());
    // No `revocation` setting: nothing was asked for after the seal.
    assert_eq!(done.validation_info, None);
    assert_eq!(done.validation_info_error, None);
}

#[test]
fn the_new_settings_cross_and_gate_add_validation_info() {
    let (_thread, s) = host_handle(Default::default(), None, spec);
    let settings = block_on(s.settings()).unwrap();
    assert!(!settings.has_timestamp_authority && !settings.has_revocation);
    assert!(!settings.document_timestamp);
    assert!(!block_on(s.can_add_validation_info()).unwrap());
    let error = block_on(s.add_validation_info(None, CancelToken::new())).unwrap_err();
    assert_eq!(code(&error), Some("invalid-input"), "{error:?}");
    block_on(s.update_settings(SignatureSettingsPatch {
        timestamp_authority: Some(authority()),
        revocation: Some(route()),
        document_timestamp: Some(true),
        ..Default::default()
    }))
    .unwrap();
    let settings = block_on(s.settings()).unwrap();
    assert!(settings.has_timestamp_authority && settings.has_revocation);
    assert!(settings.document_timestamp);
    // The host plugin's trust is its slot, and the slot is empty: no
    // `trust` setting, as upstream's `trust: null`.
    assert!(!block_on(s.can_add_validation_info()).unwrap());
    let error = block_on(s.add_validation_info(None, CancelToken::new())).unwrap_err();
    assert_eq!(code(&error), Some("invalid-input"), "{error:?}");
    assert_eq!(
        detail(&error),
        "adding validation data needs the `revocation` and `trust` settings"
    );
    block_on(
        s.update_settings(SignatureSettingsPatch { clear_revocation: true, ..Default::default() }),
    )
    .unwrap();
    assert!(!block_on(s.settings()).unwrap().has_revocation);
    assert!(!block_on(s.can_add_validation_info()).unwrap());
}

#[test]
fn add_validation_info_reaches_the_plugin_and_refuses_as_it_does() {
    let config = epdf_plugin_signature::ffi::SignatureConfig {
        revocation: Some(route()),
        ..Default::default()
    };
    let host = Recorded::new(vec![]);
    let (_thread, s) =
        host_handle_trusting(config, Some(host.clone()), Some(Arc::new(NoAnchors)), || {
            // The engine refuses nothing for the probe the client sends first.
            spec().respond("signatures.addValidationInfo", |_| {
                Ok(Reply::value(
                    json!({ "added": { "certificates": 0, "ocspResponses": 0, "crls": 0 } }),
                ))
            })
        });
    block_on(s.refresh(CancelToken::new())).unwrap();
    // All or nothing: the fake signature has no trusted timestamp, so no
    // time is proven to ask about, and nothing is fetched or stored.
    let error = block_on(s.add_validation_info(
        Some(FormFieldRef::ObjectNumber { field_object_number: 12 }),
        CancelToken::new(),
    ))
    .unwrap_err();
    assert_eq!(code(&error), Some("operation-failed"), "{error:?}");
    assert!(detail(&error).contains("has no timestamp you trust"), "{error:?}");
    assert!(host.sent().is_empty());
}

#[test]
fn a_verdict_carries_revocation_timestamp_and_long_term() {
    let (_thread, s) = handle();
    block_on(s.refresh(CancelToken::new())).unwrap();
    let request = SignatureValidateRequest {
        validation_time: Some(
            epdf_plugin_signature::ffi::SignatureRequestedTime::EarliestTimestamp,
        ),
        until: None,
    };
    let verdicts = block_on(s.validate(request, CancelToken::new())).unwrap();
    let verdict = &verdicts[0];
    assert_eq!(verdict.revocation, epdf_plugin_signature::ffi::SignatureRevocationStatus::Unknown);
    assert_eq!(verdict.timestamp, None);
    assert!(!verdict.long_term.enabled);
    let now = SignatureValidateRequest {
        validation_time: Some(epdf_plugin_signature::ffi::SignatureRequestedTime::Now),
        until: None,
    };
    let verdicts = block_on(s.validate(now, CancelToken::new())).unwrap();
    assert_eq!(
        verdicts[0].validation_time,
        epdf_plugin_signature::ffi::SignatureValidationTime::Now
    );
}

// ── D-1 (2026-12-07): the room through the records ──────────────────────────

/// What the last `signatures.prepare` was sent, read on the kernel thread.
fn prepare_input(thread: &KernelThread<TestKernel>) -> Value {
    block_on(thread.call(|_| PREPARE_INPUT.with(|p| p.borrow().clone()))).unwrap()
}

/// `sign` and `prepare_signature` put the record's `contents_size_bytes` on
/// the engine's prepare as `contentsSizeBytes` (#1207); left out, the engine
/// takes its default.
#[test]
fn the_records_room_reaches_the_engines_prepare() {
    let (thread, s) = handle_with(SignatureConfig::default, || signing_spec(Arc::default()));
    let input = SignatureSignInput { contents_size_bytes: Some(32768), ..unsigned_input(&s) };
    let field = input.field.clone();
    block_on(s.sign(input, Some(Arc::new(TestSigner::load(false))), CancelToken::new(), None))
        .unwrap();
    assert_eq!(prepare_input(&thread)["contentsSizeBytes"].as_f64(), Some(32768.0));

    let (thread, s) = handle_with(SignatureConfig::default, || signing_spec(Arc::default()));
    block_on(s.refresh(CancelToken::new())).unwrap();
    let prepare = |contents_size_bytes| epdf_plugin_signature::ffi::SignaturePrepareInput {
        field: field.clone(),
        mark: None,
        signer: None,
        certify: None,
        lock: None,
        sub_filter: None,
        digest: None,
        timestamp_authority: None,
        contents_size_bytes,
    };
    block_on(s.prepare_signature(prepare(Some(32768)), CancelToken::new())).unwrap();
    assert_eq!(prepare_input(&thread)["contentsSizeBytes"].as_f64(), Some(32768.0));
    block_on(s.cancel_pending(CancelToken::new())).unwrap();
    block_on(s.prepare_signature(prepare(None), CancelToken::new())).unwrap();
    assert_eq!(prepare_input(&thread).get("contentsSizeBytes"), None, "{}", prepare_input(&thread));
}

/// A call's authority with `max_cms_bytes` sizes the room `sign` prepares:
/// the key's measured CMS, plus 20000 for the token, plus 64, rounded up to
/// 4096 (`room.ts:79-85`). Without it the token gets 10240, and the room is
/// the 16384 least.
#[test]
fn an_authoritys_max_cms_bytes_sizes_the_room_sign_prepares() {
    for (max_cms_bytes, room) in [(None, 16384), (Some(20000), 24576)] {
        let host = Recorded::new(vec![Canned::Failed("down")]);
        let (thread, s) =
            host_handle(Default::default(), Some(host), || signing_spec(Arc::default()));
        let authority =
            SignatureTimestampAuthority { max_cms_bytes, retries: Some(0), ..authority() };
        let input = SignatureSignInput {
            timestamp_authority: Some(SignatureCallAuthority::Http { authority }),
            ..unsigned_input(&s)
        };
        // The token is asked for after the key signed, and the authority is down.
        block_on(s.sign(input, Some(Arc::new(TestSigner::load(false))), CancelToken::new(), None))
            .unwrap_err();
        assert_eq!(
            prepare_input(&thread)["contentsSizeBytes"].as_f64(),
            Some(room as f64),
            "max_cms_bytes {max_cms_bytes:?}"
        );
    }
}

// ── CU-SC6: trust sources, qualification and the document verdict ─────────

use epdf_kernel::rt::Promise;
use epdf_plugin_signature::ffi::{
    SignatureQualificationWarning, SignatureQualifiedStatus, SignatureTrustGapReason,
    SignatureTrustProblem, SignatureTrustSource, SignatureTrustSourceGap, SignatureTrustStatus,
};
use epdf_signature_core::anchors::{
    GapReason, TrustAnchor, TrustAnchors, TrustRequest, TrustSource, TrustSourceGap, TrustUse,
};
use epdf_signature_core::qualification::{QualificationRequest, QualificationUse};

/// The `validation-info-added` vector: a timestamped signature over a real
/// chain, every read of it with an intact chain.
fn trusted_case() -> Value {
    plugin_conformance::load("plugins/signature.json")["cases"]
        .as_array()
        .expect("cases")
        .iter()
        .find(|c| c["name"] == "validation-info-added")
        .expect("the case")
        .clone()
}

fn trusted_engine() -> Value {
    let mut engine = trusted_case()["engine"].clone();
    for response in engine["documents"]["a"]["responses"].as_array_mut().expect("responses") {
        if response["path"] == "signatures.list" {
            response["value"]["chainValid"] = json!(true);
            response.as_object_mut().expect("a response").remove("times");
        }
    }
    engine
}

/// The case's anchors: its root and its timestamp authority.
fn trusted_anchors() -> Vec<Vec<u8>> {
    use base64::Engine as _;
    let plugins = trusted_case()["plugins"].clone();
    let signature =
        plugins.as_array().unwrap().iter().find(|p| p["factory"] == "signature").cloned();
    signature.expect("the signature plugin")["config"]["trust"]["anchors"]["resolves"]
        .as_array()
        .expect("anchors")
        .iter()
        .map(|b| {
            base64::engine::general_purpose::STANDARD.decode(b["$bytes"].as_str().unwrap()).unwrap()
        })
        .collect()
}

fn a_service() -> Value {
    json!({ "kind": "eu-trusted-list", "name": "A service", "country": "DE",
            "provider": "A provider", "service": "A service",
            "serviceType": "http://uri.etsi.org/TrstSvc/Svctype/CA/QC",
            "publisherChecked": true, "issuedAt": "2026-01-01T00:00:00.000Z",
            "refreshedAt": "2026-01-02T00:00:00.000Z" })
}

/// A port of the case's anchors, each from the app, with a list that has
/// run out beside them, and an EU list's qualification answers.
struct Listed(Vec<Vec<u8>>);

impl epdf_signature_core::trust::TrustPort for Listed {
    fn anchors(&self) -> Promise<Vec<Vec<u8>>> {
        Promise::resolved(Vec::new())
    }

    fn trust_anchors(&self, _request: &TrustRequest) -> Option<Promise<TrustAnchors>> {
        let anchors = self
            .0
            .iter()
            .map(|certificate| TrustAnchor {
                certificate: certificate.clone(),
                uses: vec![TrustUse::Signatures, TrustUse::Certification, TrustUse::Timestamps],
                source: TrustSource::App { name: "The app".into() },
                signers: None,
                policies: None,
                policies_on: None,
                periods: None,
            })
            .collect();
        let gap = TrustSourceGap {
            source: TrustSource::TrustList { name: "A list".into(), list: "eu/DE".into() },
            reason: GapReason::OutOfDate,
            detail: Some("ran out".into()),
        };
        Some(Promise::resolved(TrustAnchors::new(anchors, vec![gap])))
    }

    fn has_trust_anchors(&self) -> bool {
        true
    }

    fn qualification(&self, request: &QualificationRequest) -> Option<Promise<Value>> {
        let at = |at: &str| {
            json!({ "at": at, "forSignatures": "qualified",
                    "forSeals": "not-qualified", "forWebsites": "not-qualified" })
        };
        let answer = match request.r#use {
            QualificationUse::Signatures => json!({
                "use": "signatures",
                "certificate": {
                    "forSignatures": "qualified", "forSeals": "not-qualified",
                    "forWebsites": "not-qualified", "whenJudged": at(&request.at),
                    "whenIssued": at("2026-01-14T00:00:00.000Z"), "services": [a_service()]
                },
                "device": "qualified", "problem": null,
                "warnings": ["several-types", "a-later-warning"], "gaps": []
            }),
            QualificationUse::Timestamps => json!({
                "use": "timestamps", "authority": "qualified",
                "whenJudged": { "at": request.at, "authority": "qualified" },
                "whenStamped": { "at": request.stamped_at, "authority": "qualified" },
                "services": [a_service()], "problem": null, "warnings": [], "gaps": []
            }),
        };
        Some(Promise::resolved(answer))
    }

    fn has_qualification(&self) -> bool {
        true
    }
}

/// The trusted case under `Listed`. The kernel thread's clock is the
/// wall clock, inside the case's certificates' dates (from 2026-01-14).
fn listed_handle() -> (KernelThread<TestKernel>, Arc<SignatureHandle>) {
    let anchors = trusted_anchors();
    let engine = trusted_engine();
    handle_with(
        move || SignatureConfig {
            trust: Some(Some(Rc::new(Listed(anchors)))),
            ..Default::default()
        },
        move || TestSpec::new(engine),
    )
}

#[test]
fn a_verdict_carries_its_trust_source_gaps_and_path() {
    let anchors = trusted_anchors();
    let (_thread, s) = listed_handle();
    let verdicts =
        block_on(s.validate(SignatureValidateRequest::default(), CancelToken::new())).unwrap();
    let verdict = &verdicts[0];
    let app = SignatureTrustSource::App { name: "The app".into() };
    let gap = SignatureTrustSourceGap {
        source: SignatureTrustSource::TrustList { name: "A list".into(), list: "eu/DE".into() },
        reason: SignatureTrustGapReason::OutOfDate,
        detail: Some("ran out".into()),
    };
    assert_eq!(verdict.trust, SignatureTrustStatus::Trusted, "{verdict:?}");
    assert_eq!(verdict.trust_problem, None);
    assert_eq!(verdict.trusted_through, Some(app.clone()));
    assert_eq!(verdict.trust_gaps, vec![gap.clone()]);
    let path = verdict.path.clone().expect("a trusted signer has a path");
    assert!(path.len() >= 2, "the signer's certificate, then the anchor");
    assert!(anchors.contains(path.last().unwrap()));
    assert!(verdict.signer_name.is_some());
    assert_eq!(verdict.persisted_summary, verdict.summary);
    assert_eq!(verdict.shown_summary, verdict.summary);
    assert!(!verdict.invalidation_predicted);

    let qualification = verdict.qualification.clone().expect("an EU list answered");
    assert_eq!(qualification.certificate.for_signatures, SignatureQualifiedStatus::Qualified);
    assert_eq!(qualification.device, Some(SignatureQualifiedStatus::Qualified));
    let service = &qualification.certificate.services[0];
    assert!(
        matches!(service, SignatureTrustSource::EuTrustedList { country, publisher_checked: true, .. } if country == "DE"),
        "{service:?}"
    );
    // A warning this version doesn't know reads as `Other`.
    assert_eq!(
        qualification.warnings,
        vec![SignatureQualificationWarning::SeveralTypes, SignatureQualificationWarning::Other]
    );

    let timestamp = verdict.timestamp.clone().expect("the signature carries a timestamp");
    assert_eq!(timestamp.trust, SignatureTrustStatus::Trusted, "{timestamp:?}");
    assert_eq!(timestamp.trust_problem, None);
    assert_eq!(timestamp.trusted_through, Some(app));
    assert_eq!(timestamp.trust_gaps, vec![gap]);
    assert!(anchors.contains(timestamp.path.clone().expect("a path").last().unwrap()));
    let stamped = timestamp.qualification.expect("an EU list answered for the authority");
    assert_eq!(stamped.authority, SignatureQualifiedStatus::Qualified);
    assert_eq!(Some(&stamped.when_stamped.at), timestamp.stamped_at.as_ref());
}

#[test]
fn an_unknown_trust_source_kind_reads_as_other() {
    let read = |value: Value| serde_json::from_value::<SignatureTrustSource>(value).unwrap();
    assert_eq!(
        read(json!({ "kind": "a-later-kind", "name": "A source", "extra": 1 })),
        SignatureTrustSource::Other { name: "A source".into() }
    );
    // A known kind without the members it needs is another source too.
    assert_eq!(
        read(json!({ "kind": "trust-list", "name": "A list" })),
        SignatureTrustSource::Other { name: "A list".into() }
    );
    assert_eq!(
        read(json!({ "kind": "adobe-eu", "name": "A copy", "country": null,
                     "publisherChecked": false, "issuedAt": "a", "refreshedAt": "b" })),
        SignatureTrustSource::AdobeEu {
            name: "A copy".into(),
            country: None,
            publisher_checked: false,
            issued_at: "a".into(),
            refreshed_at: "b".into(),
        }
    );
    assert!(matches!(read(a_service()), SignatureTrustSource::EuTrustedList { .. }));
    let gap: SignatureTrustSourceGap = serde_json::from_value(json!({
        "source": { "kind": "a-later-kind", "name": "A source" },
        "reason": "a-later-reason", "detail": null
    }))
    .unwrap();
    assert_eq!(gap.reason, SignatureTrustGapReason::Other);
    assert_eq!(gap.source, SignatureTrustSource::Other { name: "A source".into() });
    let problem: SignatureTrustProblem = serde_json::from_value(json!("a-later-problem")).unwrap();
    assert_eq!(problem, SignatureTrustProblem::Other);
}

#[test]
fn the_document_verdict_reads_through_the_handle() {
    let (_thread, s) = handle();
    block_on(s.refresh(CancelToken::new())).unwrap();
    let verdicts =
        block_on(s.validate(SignatureValidateRequest::default(), CancelToken::new())).unwrap();
    let document = block_on(s.document_verdict()).unwrap().expect("one signature");
    assert_eq!(document.decided_by, verdicts[0]);
    assert_eq!(document.coverage.last, verdicts[0]);
    assert_eq!(document.summary, verdicts[0].summary);
    assert_eq!(document.persisted_summary, verdicts[0].persisted_summary);
    assert_eq!(document.shown_summary, verdicts[0].shown_summary);
    assert!(!document.invalidation_predicted);
    assert_eq!(document.certification, None);
    assert!(!block_on(s.has_pending_verdicts()).unwrap());
    assert!(!block_on(s.has_validation_failed()).unwrap());
}

#[test]
fn validated_carries_the_document_verdict() {
    let (_thread, s) = handle();
    let events = Arc::new(Events::default());
    let _sub = s.subscribe(events.clone());
    block_on(s.refresh(CancelToken::new())).unwrap();
    let verdicts =
        block_on(s.validate(SignatureValidateRequest::default(), CancelToken::new())).unwrap();
    let heard = events.0.lock().unwrap().clone();
    let (published, document) = heard
        .iter()
        .rev()
        .find_map(|event| match event {
            SignatureEvent::Validated { verdicts, document_verdict } => {
                Some((verdicts.clone(), document_verdict.clone()))
            }
            _ => None,
        })
        .expect("a Validated event");
    assert_eq!(published, verdicts);
    let document = document.expect("one signature");
    assert_eq!(document.decided_by, verdicts[0]);
    assert_eq!(Some(document), block_on(s.document_verdict()).unwrap());
}

// ── CU-SC7: trust a host sets in its slots ──────────────────────────────────

use epdf_plugin_signature::ffi::{
    HostSlots, SignatureTrustAnchor, SignatureTrustAnswer, SignatureTrustCompletion,
    SignatureTrustPort, SignatureTrustProvider, SignatureTrustRequest, SignatureTrustUse,
    SignatureValidationTimeKind, TrustSlotValue, foreign_trust, host_registration,
};
use epdf_signature_core::anchors::{AtKind, TrustCheck};

/// The trusted case, its trust and timestamp trust in a host's slots as the
/// host set them.
fn slot_handle(
    trust: Option<TrustSlotValue>,
    timestamp_trust: Option<TrustSlotValue>,
) -> (KernelThread<TestKernel>, Arc<SignatureHandle>) {
    let slots = HostSlots {
        trust: Arc::new(Mutex::new(trust)),
        timestamp_trust: Arc::new(Mutex::new(timestamp_trust)),
        ..Default::default()
    };
    let engine = trusted_engine();
    let thread = KernelThread::spawn(move |post| {
        let (plugin, _trust) = host_registration(Default::default(), slots, post);
        TestKernel::open(
            vec![interaction_plugin(InteractionConfig::default()), form_plugin(None), plugin],
            TestSpec::new(engine),
        )
    })
    .unwrap();
    let post = thread.post();
    let handle = block_on(
        thread.call(move |k| SignatureHandle::new(k.capability(&SIGNATURE).unwrap(), post)),
    )
    .unwrap();
    (thread, handle)
}

/// A host's provider: records each request and answers from another
/// thread, with `answer`, or fails with "offline" when there is none.
struct Provider {
    asked: Mutex<Vec<SignatureTrustRequest>>,
    answer: Option<SignatureTrustAnswer>,
}

impl Provider {
    fn answering(answer: Option<SignatureTrustAnswer>) -> Arc<Provider> {
        Arc::new(Provider { asked: Mutex::default(), answer })
    }
}

impl SignatureTrustProvider for Provider {
    fn trust_anchors(
        &self,
        request: SignatureTrustRequest,
        completion: Arc<SignatureTrustCompletion>,
    ) {
        self.asked.lock().unwrap().push(request);
        let answer = self.answer.clone();
        std::thread::spawn(move || match answer {
            Some(answer) => completion.finish(answer),
            None => completion.fail("offline".into()),
        });
    }
}

/// The case's anchors, each for every use, from a provider, beside a list
/// that has run out.
fn provided_answer() -> (SignatureTrustAnswer, SignatureTrustSourceGap) {
    let gap = SignatureTrustSourceGap {
        source: SignatureTrustSource::TrustList { name: "A list".into(), list: "eu/DE".into() },
        reason: SignatureTrustGapReason::OutOfDate,
        detail: Some("ran out".into()),
    };
    let anchors = trusted_anchors()
        .into_iter()
        .map(|certificate| SignatureTrustAnchor {
            certificate,
            uses: vec![
                SignatureTrustUse::Signatures,
                SignatureTrustUse::Certification,
                SignatureTrustUse::Timestamps,
            ],
            source: SignatureTrustSource::App { name: "A provider".into() },
            signers: None,
            policies: None,
            policies_on: None,
            periods: None,
        })
        .collect();
    let answer = SignatureTrustAnswer {
        anchors,
        missing: vec![gap.clone()],
        candidates: vec![],
        restrictions: vec![],
    };
    (answer, gap)
}

/// The case's anchors through the older trait.
struct LegacyAnchors(Vec<Vec<u8>>);

impl epdf_plugin_signature::ffi::SignatureTrust for LegacyAnchors {
    fn anchors(&self) -> Result<Vec<Vec<u8>>, ViewerError> {
        Ok(self.0.clone())
    }
}

/// A port with `trustAnchors` and `qualification`, set in the slot: the
/// slot forwards both, so the host's anchors, its gap and its qualification
/// answers reach the verdict and the timestamp's.
#[test]
fn a_host_qualification_answer_and_anchors_reach_a_verdict_through_the_slot() {
    let anchors = trusted_anchors();
    let port = SignatureTrustPort::from_builder(Arc::new(move || {
        Rc::new(Listed(anchors.clone())) as Rc<dyn epdf_signature_core::trust::TrustPort>
    }));
    let (_thread, s) = slot_handle(Some(TrustSlotValue::Port(port)), None);
    let verdicts =
        block_on(s.validate(SignatureValidateRequest::default(), CancelToken::new())).unwrap();
    let verdict = &verdicts[0];
    assert_eq!(verdict.trust, SignatureTrustStatus::Trusted, "{verdict:?}");
    assert_eq!(verdict.trusted_through, Some(SignatureTrustSource::App { name: "The app".into() }));
    assert_eq!(verdict.trust_gaps.len(), 1, "{verdict:?}");
    let qualification = verdict.qualification.clone().expect("the host's port answered");
    assert_eq!(qualification.certificate.for_signatures, SignatureQualifiedStatus::Qualified);
    let timestamp = verdict.timestamp.clone().expect("the signature carries a timestamp");
    assert_eq!(timestamp.trust, SignatureTrustStatus::Trusted, "{timestamp:?}");
    assert!(timestamp.qualification.is_some(), "the host's port answered for the authority");
}

/// A provider through the slot: asked for the signer and for its
/// timestamp's authority within one check, and its anchors and gap reach
/// the verdict. It has no `qualification`, so the verdict carries none.
#[test]
fn a_providers_anchors_reach_a_verdict_through_the_slot() {
    let (answer, gap) = provided_answer();
    let provider = Provider::answering(Some(answer));
    let port = foreign_trust(provider.clone());
    let (_thread, s) = slot_handle(Some(TrustSlotValue::Port(port)), None);
    let verdicts =
        block_on(s.validate(SignatureValidateRequest::default(), CancelToken::new())).unwrap();
    let verdict = &verdicts[0];
    let source = SignatureTrustSource::App { name: "A provider".into() };
    assert_eq!(verdict.trust, SignatureTrustStatus::Trusted, "{verdict:?}");
    assert_eq!(verdict.trusted_through, Some(source.clone()));
    assert_eq!(verdict.trust_gaps, vec![gap.clone()]);
    assert_eq!(verdict.qualification, None);
    let timestamp = verdict.timestamp.clone().expect("the signature carries a timestamp");
    assert_eq!(timestamp.trusted_through, Some(source));
    assert_eq!(timestamp.trust_gaps, vec![gap]);
    assert_eq!(timestamp.qualification, None);

    let asked = provider.asked.lock().unwrap().clone();
    // The check on open and the one `validate` starts each ask for the
    // authority and the signer under one `check` of their own.
    let checks: Vec<_> = asked.iter().map(|request| (request.use_, request.check)).collect();
    for (_, check) in &checks {
        let uses: Vec<_> = checks.iter().filter(|(_, c)| c == check).map(|(u, _)| *u).collect();
        assert!(uses.contains(&SignatureTrustUse::Signatures), "{checks:?}");
        assert!(uses.contains(&SignatureTrustUse::Timestamps), "{checks:?}");
    }
    assert!(checks.iter().any(|(_, c)| *c != checks[0].1), "a new check, a new number");
    let signer = asked.iter().find(|r| r.use_ == SignatureTrustUse::Signatures).unwrap();
    assert!(!signer.certificate.is_empty());
    assert_eq!(signer.at_kind, SignatureValidationTimeKind::Timestamp, "{signer:?}");
}

/// A provider that fails is a source that couldn't answer: a gap named
/// after the member, and nothing vouches.
#[test]
fn a_provider_that_fails_is_a_gap() {
    let (_thread, s) =
        slot_handle(Some(TrustSlotValue::Port(foreign_trust(Provider::answering(None)))), None);
    let verdicts =
        block_on(s.validate(SignatureValidateRequest::default(), CancelToken::new())).unwrap();
    let verdict = &verdicts[0];
    assert_ne!(verdict.trust, SignatureTrustStatus::Trusted, "{verdict:?}");
    assert_eq!(verdict.trust_problem, Some(SignatureTrustProblem::SourceUnavailable));
    assert_eq!(
        verdict.trust_gaps,
        vec![SignatureTrustSourceGap {
            source: SignatureTrustSource::App { name: "trustAnchors()".into() },
            reason: SignatureTrustGapReason::NotLoaded,
            detail: Some("offline".into()),
        }]
    );
}

/// The older trait, in the slot or as a port: every anchor for every use,
/// from the app under its certificate's name, and no qualification.
#[test]
fn the_older_trust_reaches_a_verdict_through_the_slot_and_as_a_port() {
    for value in [
        TrustSlotValue::Legacy(Arc::new(LegacyAnchors(trusted_anchors()))),
        TrustSlotValue::Port(SignatureTrustPort::from_trust(Arc::new(LegacyAnchors(
            trusted_anchors(),
        )))),
    ] {
        let (_thread, s) = slot_handle(Some(value), None);
        let verdicts =
            block_on(s.validate(SignatureValidateRequest::default(), CancelToken::new())).unwrap();
        let verdict = &verdicts[0];
        assert_eq!(verdict.trust, SignatureTrustStatus::Trusted, "{verdict:?}");
        assert!(
            matches!(&verdict.trusted_through, Some(SignatureTrustSource::App { name }) if !name.is_empty()),
            "{verdict:?}"
        );
        assert!(verdict.trust_gaps.is_empty());
        assert_eq!(verdict.qualification, None);
    }
}

/// The timestamp slot is the `timestampTrust` setting: while empty the
/// authorities of what the plugin seals are judged by `trust`; once set,
/// by the port in it, and `has_timestamp_trust` says so.
#[test]
fn the_timestamp_slot_is_the_timestamp_trust_setting() {
    let trusted = Provider::answering(None);
    let stamps = Provider::answering(None);
    let timestamp_slot: epdf_plugin_signature::ffi::ports::SignatureTrustSlot = Arc::default();
    let slots = HostSlots {
        trust: Arc::new(Mutex::new(Some(TrustSlotValue::Port(foreign_trust(trusted.clone()))))),
        timestamp_trust: timestamp_slot.clone(),
        ..Default::default()
    };
    let thread = KernelThread::spawn(move |post| {
        let (plugin, _trust) = host_registration(Default::default(), slots, post);
        TestKernel::open(
            vec![interaction_plugin(InteractionConfig::default()), form_plugin(None), plugin],
            spec(),
        )
    })
    .unwrap();
    let post = thread.post();
    let s = block_on(
        thread.call(move |k| SignatureHandle::new(k.capability(&SIGNATURE).unwrap(), post)),
    )
    .unwrap();
    // Ask the port `timestampTrust()` gives, as a seal does.
    let ask = || {
        block_on(thread.call(|k| {
            let port = k.capability(&SIGNATURE).unwrap().timestamp_trust().expect("a port");
            let request = TrustRequest {
                r#use: TrustUse::Timestamps,
                at: "2026-06-01T00:00:00.000Z".into(),
                at_kind: AtKind::Now,
                check: TrustCheck::new(),
                certificate: vec![1],
                candidates: vec![],
            };
            drop(port.trust_anchors(&request));
        }))
        .unwrap()
    };
    assert!(!block_on(s.settings()).unwrap().has_timestamp_trust);
    ask();
    assert_eq!(trusted.asked.lock().unwrap().len(), 1, "trust answers while the slot is empty");
    *timestamp_slot.lock().unwrap() = Some(TrustSlotValue::Port(foreign_trust(stamps.clone())));
    assert!(block_on(s.settings()).unwrap().has_timestamp_trust);
    ask();
    assert_eq!(trusted.asked.lock().unwrap().len(), 1);
    let asked = stamps.asked.lock().unwrap().clone();
    assert_eq!(asked.len(), 1, "the timestamp slot's port answers once set");
    assert_eq!(asked[0].use_, SignatureTrustUse::Timestamps);
    assert_eq!(asked[0].at_kind, SignatureValidationTimeKind::Now);
}

/// What every trust change registers: a port pinned to the value the slot
/// held when it was made. A later write to the slot changes neither its
/// answers nor its probes, so a check or a seal that holds it judges
/// against one value.
#[test]
fn a_pinned_slot_port_answers_from_the_value_it_was_made_with() {
    use epdf_plugin_signature::ffi::ports::SlotTrust;
    use epdf_signature_core::trust::TrustPort;
    let provider = Provider::answering(None);
    let slot: epdf_plugin_signature::ffi::ports::SignatureTrustSlot =
        Arc::new(Mutex::new(Some(TrustSlotValue::Port(foreign_trust(provider.clone())))));
    let (thread, _s) = slot_handle(None, None);
    let post = thread.post();
    block_on(thread.call(move |_| {
        let pinned = SlotTrust::pinned(&slot, &post);
        let live = SlotTrust::new(slot.clone(), post.clone());
        *slot.lock().unwrap() = Some(TrustSlotValue::Legacy(Arc::new(LegacyAnchors(vec![]))));
        assert!(pinned.has_trust_anchors(), "still the provider");
        assert!(!live.has_trust_anchors(), "a live port reads the slot");
        let request = TrustRequest {
            r#use: TrustUse::Signatures,
            at: "2026-06-01T00:00:00.000Z".into(),
            at_kind: AtKind::Now,
            check: TrustCheck::new(),
            certificate: vec![1],
            candidates: vec![],
        };
        assert!(pinned.trust_anchors(&request).is_some());
        *slot.lock().unwrap() = None;
        assert!(pinned.is_set(), "pinned to a set value");
        assert!(!live.is_set());
    }))
    .unwrap();
    assert_eq!(provider.asked.lock().unwrap().len(), 1);
}
