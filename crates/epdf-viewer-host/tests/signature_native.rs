//! Signing as a native app does it, over PDFium: the facts a key's holder states beside the key,
//! and a signature with no field of its own.

use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use epdf_ffi::{CancelToken, ViewerError};
use epdf_plugin_signature::ffi::{
    SignatureClaimedAttribute, SignatureClaimsProvider, SignatureConfig, SignatureFinishOptions,
    SignatureFinishResult, SignatureHandle, SignatureIntegrity, SignatureMark,
    SignaturePrepareInput, SignatureSignInput, SignatureSummary, SignatureValidateRequest,
    SignatureVerdict, claimed_bytes, claimed_bytes_of, claimed_email_address,
    claimed_email_address_oid, claimed_text, claimed_text_of,
};
use epdf_viewer_host::{ViewerConfig, ViewerHost};
use futures::executor::block_on;

mod common;

const FIXTURES: &str = "packages/engine/main/test/fixtures";
const DEPARTMENT: &str = "2.25.329800735698586629295641978511506172918";

fn host(scope: Option<Vec<String>>) -> Arc<ViewerHost> {
    let config = ViewerConfig {
        scope,
        interaction: true,
        annotation: Some(Default::default()),
        form: Some(Default::default()),
        signature: Some(SignatureConfig::default()),
        ..Default::default()
    };
    let host = ViewerHost::new(config, Arc::new(common::NullDelegate)).unwrap();
    block_on(host.start()).unwrap();
    host
}

/// `name` open, its signatures read.
fn open(host: &ViewerHost, name: &str) -> Arc<SignatureHandle> {
    let bytes = test_support::fixture(&format!("{FIXTURES}/{name}"));
    let doc = block_on(host.open_document(bytes, common::options())).unwrap().id;
    let s = block_on(host.signature(doc)).unwrap();
    block_on(s.refresh(CancelToken::new())).unwrap();
    s
}

fn signer() -> Arc<common::TestSigner> {
    Arc::new(common::TestSigner::load(false))
}

/// Everything left out: the document itself is signed.
fn no_field() -> SignatureSignInput {
    SignatureSignInput {
        field: None,
        mark: None,
        signer: None,
        certify: None,
        lock: None,
        timestamp_authority: None,
        contents_size_bytes: None,
    }
}

fn prepare_no_field() -> SignaturePrepareInput {
    SignaturePrepareInput {
        field: None,
        mark: None,
        signer: None,
        certify: None,
        lock: None,
        sub_filter: None,
        digest: None,
        timestamp_authority: None,
        contents_size_bytes: None,
    }
}

fn in_first_field(s: &SignatureHandle) -> SignatureSignInput {
    let field = block_on(s.unsigned_fields()).unwrap()[0].field.clone();
    SignatureSignInput { field: Some(field), ..no_field() }
}

fn verdicts(s: &SignatureHandle) -> Vec<SignatureVerdict> {
    block_on(s.validate(SignatureValidateRequest::default(), CancelToken::new())).unwrap()
}

fn code_of(error: &ViewerError) -> &str {
    match error {
        ViewerError::Kernel { code: Some(code), .. } => code,
        other => panic!("{other:?}"),
    }
}

/// An app's claims: an answer it can change, and how often it was asked.
#[derive(Default)]
struct Claims {
    states: Mutex<Vec<SignatureClaimedAttribute>>,
    asked: Mutex<u32>,
    throws: bool,
}

impl Claims {
    fn email(address: &str) -> Arc<Self> {
        let claims = Arc::new(Claims::default());
        claims.state(address);
        claims
    }
    fn state(&self, address: &str) {
        *self.states.lock().unwrap() = vec![claimed_email_address(address.into()).unwrap()];
    }
}

impl SignatureClaimsProvider for Claims {
    fn claimed_attributes(&self) -> Result<Vec<SignatureClaimedAttribute>, ViewerError> {
        *self.asked.lock().unwrap() += 1;
        if self.throws {
            return Err(ViewerError::Kernel {
                name: "DirectoryError".into(),
                code: Some("permission-denied".into()),
                detail: "no directory".into(),
            });
        }
        Ok(self.states.lock().unwrap().clone())
    }
}

fn emails(verdict: &SignatureVerdict) -> Vec<Option<String>> {
    verdict.claimed_attributes.iter().cloned().map(claimed_text_of).collect()
}

// ── claims ────────────────────────────────────────────────────────────────────

#[test]
fn a_claim_is_written_and_read_as_its_kind() {
    let email = claimed_email_address("ada@example.com".into()).unwrap();
    assert_eq!(email.oid, claimed_email_address_oid());
    assert_eq!(email.oid, "1.2.840.113549.1.9.1");
    assert_eq!(claimed_text_of(email.clone()).as_deref(), Some("ada@example.com"));
    assert_eq!(claimed_bytes_of(email), None);
    let text = claimed_text(DEPARTMENT.into(), "Zoë 😀".into()).unwrap();
    assert_eq!(claimed_text_of(text).as_deref(), Some("Zoë 😀"));
    let bytes = claimed_bytes(DEPARTMENT.into(), vec![7; 32]).unwrap();
    assert_eq!(claimed_bytes_of(bytes.clone()), Some(vec![7; 32]));
    assert_eq!(claimed_text_of(bytes), None);
    for refused in [
        claimed_email_address("".into()),
        claimed_email_address("zoë@example.com".into()),
        claimed_text("not an oid".into(), "x".into()),
        claimed_text(DEPARTMENT.into(), "".into()),
        claimed_bytes(DEPARTMENT.into(), vec![]),
    ] {
        assert_eq!(code_of(&refused.unwrap_err()), "invalid-input");
    }
}

/// The claims are what the app answered as the signing started. The key signs later, and what the
/// app says by then is another signature's.
#[test]
fn the_claims_read_at_the_start_are_the_ones_signed() {
    let host = host(None);
    let (held, holds) = mpsc::channel();
    let signer = Arc::new(common::HeldSigner { signer: common::TestSigner::load(false), held });
    for own in [false, true] {
        let claims = Claims::email("ada@example.com");
        let s = open(&host, "unsigned_sigfield.pdf");
        let input = in_first_field(&s);
        let (per_call, stated) = if own {
            host.set_signature_signer(None, None);
            (Some(signer.clone() as _), Some(claims.clone() as _))
        } else {
            host.set_signature_signer(Some(signer.clone()), Some(claims.clone()));
            (None, None)
        };
        let signing = {
            let s = s.clone();
            std::thread::spawn(move || {
                block_on(s.sign(input, per_call, CancelToken::new(), stated))
            })
        };
        let (message, completion) = holds.recv_timeout(Duration::from_secs(10)).unwrap();
        claims.state("grace@example.com");
        completion.finish(signer.signer.raw_signature(&message));
        signing.join().unwrap().unwrap();
        assert_eq!(*claims.asked.lock().unwrap(), 1);
        let verdict = &verdicts(&s)[0];
        assert_eq!(verdict.integrity, SignatureIntegrity::Valid);
        assert_eq!(verdict.summary, SignatureSummary::ValidUntrusted);
        assert_eq!(emails(verdict), [Some("ada@example.com".to_owned())], "per call: {own}");
        assert_eq!(verdict.claimed_attributes[0].oid, claimed_email_address_oid());
        assert_eq!(verdict.claimed_attributes_problem, None);
    }
}

#[test]
fn finish_states_the_claims_and_a_signer_without_any_states_none() {
    let host = host(None);
    let finish = |claims: Option<Arc<dyn SignatureClaimsProvider>>| {
        let s = open(&host, "unsigned_sigfield.pdf");
        let field = block_on(s.unsigned_fields()).unwrap()[0].field.clone();
        let mark = test_support::fixture(&format!("{FIXTURES}/signature_artwork.pdf"));
        let mark = SignatureMark::Source { bytes: mark };
        block_on(s.fill_field(field, mark, CancelToken::new())).unwrap();
        let options = SignatureFinishOptions {
            field: None,
            signer: None,
            certify: None,
            lock: None,
            timestamp_authority: None,
            contents_size_bytes: None,
        };
        let done = s.finish(options, Some(signer()), CancelToken::new(), claims);
        assert!(matches!(block_on(done).unwrap(), SignatureFinishResult::Signed { .. }));
        emails(&verdicts(&s)[0])
    };
    assert_eq!(finish(Some(Claims::email("ada@example.com"))), [Some("ada@example.com".into())]);
    assert!(finish(None).is_empty());

    // The viewer's claims went with the signer they came with.
    host.set_signature_signer(Some(signer()), Some(Claims::email("ada@example.com")));
    host.set_signature_signer(Some(signer()), None);
    let s = open(&host, "unsigned_sigfield.pdf");
    block_on(s.sign(in_first_field(&s), None, CancelToken::new(), None)).unwrap();
    assert!(verdicts(&s)[0].claimed_attributes.is_empty());
}

/// Claims that can't be had or written end the signing before the key is asked, and leave nothing
/// pending.
#[test]
fn claims_that_cannot_be_stated_end_the_signing_before_the_key_signs() {
    let host = host(None);
    let (held, holds) = mpsc::channel();
    let signer = Arc::new(common::HeldSigner { signer: common::TestSigner::load(false), held });
    let twice = Claims::default();
    let email = claimed_email_address("ada@example.com".into()).unwrap();
    *twice.states.lock().unwrap() = vec![email.clone(), email.clone()];
    let broken = Claims::default();
    *broken.states.lock().unwrap() =
        vec![SignatureClaimedAttribute { oid: email.oid, values: vec![vec![0x0c, 9, 1]] }];
    let s = open(&host, "unsigned_sigfield.pdf");
    let cases = [
        (Claims { throws: true, ..Default::default() }, "permission-denied"),
        (twice, "invalid-input"),
        (broken, "invalid-input"),
    ];
    for (claims, code) in cases {
        let signing = s.sign(
            in_first_field(&s),
            Some(signer.clone()),
            CancelToken::new(),
            Some(Arc::new(claims)),
        );
        assert_eq!(code_of(&block_on(signing).unwrap_err()), code);
        assert_eq!(block_on(s.pending()).unwrap(), None);
    }
    // Claims are their signer's: with none for the call, whose would they be?
    host.set_signature_signer(Some(signer.clone()), None);
    let claims = Claims::email("ada@example.com");
    let alone = s.sign(in_first_field(&s), None, CancelToken::new(), Some(claims));
    assert_eq!(code_of(&block_on(alone).unwrap_err()), "invalid-input");
    assert!(holds.try_recv().is_err(), "the key was asked");
}

// ── no field ──────────────────────────────────────────────────────────────────

#[test]
fn a_document_is_signed_with_no_field_of_its_own() {
    let host = host(None);
    let s = open(&host, "hello_world.pdf");
    assert!(block_on(s.unsigned_fields()).unwrap().is_empty());
    let signing = s.sign(no_field(), Some(signer()), CancelToken::new(), None);
    let done = block_on(signing).unwrap();
    assert!(done.signature.signed);
    let verdicts = verdicts(&s);
    assert_eq!(verdicts.len(), 1);
    assert_eq!(verdicts[0].signature.field, done.signature.field);
    assert_eq!(verdicts[0].summary, SignatureSummary::ValidUntrusted);
}

#[test]
fn a_prepared_signing_with_no_field_names_the_one_made() {
    let host = host(None);
    let s = open(&host, "hello_world.pdf");
    let prepared = block_on(s.prepare_signature(prepare_no_field(), CancelToken::new())).unwrap();
    let made = prepared.field.expect("the field that was made");
    let pending = block_on(s.pending()).unwrap().expect("a parked signing");
    assert_eq!((pending.signing_id, pending.field), (prepared.signing_id, made));
    block_on(s.cancel_pending(CancelToken::new())).unwrap();
    assert!(block_on(s.unsigned_fields()).unwrap().is_empty(), "the field went with it");

    // One you named isn't made.
    let s = open(&host, "unsigned_sigfield.pdf");
    let field = in_first_field(&s).field;
    let input = SignaturePrepareInput { field, ..prepare_no_field() };
    assert_eq!(block_on(s.prepare_signature(input, CancelToken::new())).unwrap().field, None);
}

/// It is the document's signature, not a field group's, and it shows nowhere.
#[test]
fn a_signing_with_no_field_needs_doc_sign_and_takes_no_mark() {
    let everyone = host(None);
    let (held, holds) = mpsc::channel();
    let signer = Arc::new(common::HeldSigner { signer: common::TestSigner::load(false), held });
    let s = open(&everyone, "hello_world.pdf");
    let artwork = test_support::fixture(&format!("{FIXTURES}/signature_artwork.pdf"));
    let marked =
        SignatureSignInput { mark: Some(SignatureMark::Source { bytes: artwork }), ..no_field() };
    let error =
        block_on(s.sign(marked, Some(signer.clone()), CancelToken::new(), None)).unwrap_err();
    assert!(format!("{error:?}").contains("carries no appearance"), "{error:?}");
    assert_eq!(block_on(s.pending()).unwrap(), None);

    let scope =
        ["doc.open", "doc.render", "doc.forms.read", "fields:sign:group=buyer"].map(String::from);
    let narrow = host(Some(scope.to_vec()));
    let s = open(&narrow, "hello_world.pdf");
    for error in [
        block_on(s.sign(no_field(), Some(signer.clone()), CancelToken::new(), None)).unwrap_err(),
        block_on(s.prepare_signature(prepare_no_field(), CancelToken::new())).unwrap_err(),
    ] {
        assert_eq!(code_of(&error), "permission-denied", "{error:?}");
    }
    assert!(holds.try_recv().is_err(), "the key was asked");
}
