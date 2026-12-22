//! Validation's two kinds of judgement and a document closed during one
//! (upstream #1211), from `packages/plugin/signature/test/sync/validation.test.ts`
//! and `packages/plugin/signature/test/read/judging.test.ts`. The validator
//! is replaced (`harness::replace_validator`, the tests' `vi.mock`), so a
//! test decides when each judgement ends and what it finds: the plugin's
//! own, where a newer one wins whatever order they end in, and the ones a
//! caller asks for, which run side by side and end only when their caller
//! cancels or the document closes. Neither publishes once the document
//! closed, nor once the document or `trust` changed after it started.
//!
//! The TypeScript drives `createValidation` over a test context and closes
//! it with `ctx.destroy()`; here the whole plugin runs on a kernel over the
//! fake engine, with nothing signed so the load starts no judgement, and
//! the close is `documents.close()`. The kernel's reports are checked too:
//! a write after the close would be one.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use epdf_kernel::error::code;
use epdf_kernel::rt::{Promise, Resolver};
use epdf_kernel::signal::AbortSignal;
use epdf_kernel::{AnyPlugin, Error, Kernel, KernelOptions, OpenOptions, OpenSource, rt};
use epdf_plugin_signature::harness::{replace_validator, revalidate_soon, validate_now};
use epdf_plugin_signature::*;
use epdf_signature_core::trust::TrustPort;
use epdf_signature_core::{RevocationRequest, RevocationSource};
use plugin_conformance::fake_engine::{AsEngine, FakeEngine};
use plugin_conformance::load;
use serde_json::{Value, json};

/// One judgement started: how the test ends it, and the validation lookups
/// it was given.
struct Judgement {
    judge: Resolver<Value>,
    revocation: Option<Rc<dyn RevocationSource>>,
}

thread_local! {
    /// The judgements started, in order; each ends when the test settles it.
    static JUDGEMENTS: RefCell<Vec<Judgement>> = const { RefCell::new(Vec::new()) };
}

fn judgements() -> usize {
    JUDGEMENTS.with(|j| j.borrow().len())
}

fn judgement(n: usize) -> Resolver<Value> {
    JUDGEMENTS.with(|j| j.borrow()[n].judge.clone())
}

/// The validation lookups judgement `n` was given.
fn revocation_of(n: usize) -> Option<Rc<dyn RevocationSource>> {
    JUDGEMENTS.with(|j| j.borrow()[n].revocation.clone())
}

/// `judgements.shift()`: take the first judgement out of the list.
fn shift() -> Resolver<Value> {
    JUDGEMENTS.with(|j| j.borrow_mut().remove(0).judge)
}

/// A verdict on the signature at `index`, told apart from another by its
/// summary.
fn verdicts_at(summary: &str, index: u64) -> Value {
    json!([{
        "summary": summary,
        "persistedSummary": summary,
        "invalidationPredicted": false,
        "shownSummary": summary,
        "signature": { "index": index, "revisionIndex": 1, "field": { "kind": "fqn", "name": "sig" } },
        "modifications": { "verdict": "unchanged", "basis": "working-copy", "detail": null },
    }])
}

fn verdicts(summary: &str) -> Value {
    verdicts_at(summary, 0)
}

/// Let every promise step that can run, run.
fn flush() {
    rt::run_until_stalled();
}

/// A kernel over the fake engine with document `a` open: Sig2 unsigned, so
/// the load starts no judgement.
struct Rig {
    kernel: Kernel,
    signature: SignatureCapability,
    reported: Rc<RefCell<Vec<Error>>>,
    logged: Rc<RefCell<Vec<String>>>,
    published: Rc<RefCell<Vec<Value>>>,
    /// The whole document's verdict each `onValidated` carried.
    published_documents: Rc<RefCell<Vec<Value>>>,
}

fn plugins() -> Vec<AnyPlugin> {
    vec![
        epdf_plugin_interaction::interaction_plugin(Default::default()),
        epdf_plugin_form::form_plugin(None),
        signature_plugin(SignatureConfig::default()),
    ]
}

impl Rig {
    fn open() -> Rig {
        rt::reset();
        JUDGEMENTS.with(|j| j.borrow_mut().clear());
        replace_validator(Some(Rc::new(|_, options| {
            let (judging, judge) = Promise::<Value>::pending();
            let revocation = options.revocation.clone();
            JUDGEMENTS.with(|j| j.borrow_mut().push(Judgement { judge, revocation }));
            judging
        })));
        let logged = Rc::new(RefCell::new(Vec::new()));
        let log = logged.clone();
        epdf_plugin_signature::console::set_sink(Some(Rc::new(move |message, _| {
            log.borrow_mut().push(message.to_string())
        })));
        let engine = load("plugins/signature.json")["cases"]
            .as_array()
            .expect("cases")
            .iter()
            .find(|c| c["name"] == "nothing-signed-reads")
            .expect("the case")["engine"]
            .clone();
        let reported = Rc::new(RefCell::new(Vec::new()));
        let report = reported.clone();
        let options = KernelOptions {
            report: Some(Rc::new(move |error: &Error| report.borrow_mut().push(error.clone()))),
            ..Default::default()
        };
        let fake = FakeEngine::new(engine);
        let kernel = Kernel::new(Rc::new(AsEngine(fake)), plugins(), options).expect("kernel");
        settle(&kernel.start()).expect("start");
        let opened = kernel.documents().open(
            OpenSource::Input(json!({ "kind": "bytes", "id": "a", "bytes": { "$bytes": "" } })),
            OpenOptions::default(),
        );
        settle(&opened).expect("open");
        let signature = kernel.capability(&SIGNATURE, Some("a")).expect("signature");
        let published = Rc::new(RefCell::new(Vec::new()));
        let published_documents = Rc::new(RefCell::new(Vec::new()));
        let (heard, heard_documents) = (published.clone(), published_documents.clone());
        let _ = signature.on_validated(move |event| {
            heard.borrow_mut().push(event.verdicts.clone());
            heard_documents.borrow_mut().push(event.document_verdict.clone());
            Ok(())
        });
        assert_eq!(judgements(), 0, "the load starts no judgement");
        Rig { kernel, signature, reported, logged, published, published_documents }
    }

    /// Start the close; `documents.close('a')`.
    fn close(&self) -> Promise<()> {
        self.kernel.documents().close("a")
    }

    /// Close the document from a store subscriber once the verdicts land.
    fn close_as_the_verdicts_land(&self) {
        let (kernel, signature) = (self.kernel.clone(), self.signature.clone());
        let closed = Cell::new(false);
        let _ = self.kernel.subscribe(Rc::new(move || {
            if !closed.get() && signature.list_verdicts().is_some() {
                closed.set(true);
                let _ = kernel.documents().close("a");
            }
            Ok(())
        }));
    }

    fn state_verdicts(&self) -> Option<Value> {
        self.signature.list_verdicts().map(|v| (*v).clone())
    }

    fn published(&self) -> Vec<Value> {
        self.published.borrow().clone()
    }

    fn published_documents(&self) -> Vec<Value> {
        self.published_documents.borrow().clone()
    }

    /// `ctx.state.get().verdictsPending`.
    fn pending(&self) -> bool {
        self.signature.has_pending_verdicts()
    }

    /// `ctx.state.get().validationFailed`.
    fn failed(&self) -> bool {
        self.signature.has_validation_failed()
    }

    /// `ctx.state.get().documentVerdict`.
    fn document_verdict(&self) -> Option<Value> {
        self.signature.get_document_verdict().map(|v| (*v).clone())
    }

    /// `ctx.state.onChange(listener)`: `listener` runs after every store
    /// change.
    fn on_state_change(&self, listener: impl Fn() + 'static) {
        let _ = self.kernel.subscribe(Rc::new(move || {
            listener();
            Ok(())
        }));
    }

    /// `ctx.settings().api.updateSettings(changes)`.
    fn update_settings(&self, changes: SignatureConfig) {
        self.signature.update_settings(&changes);
    }

    fn assert_quiet(&self) {
        assert!(self.logged.borrow().is_empty(), "logged: {:?}", self.logged.borrow());
        assert!(self.reported.borrow().is_empty(), "reported: {:?}", self.reported.borrow());
    }

    fn validate(&self, options: SignatureValidateOptions) -> Promise<Rc<Value>> {
        self.signature.validate(options)
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        replace_validator(None);
        epdf_plugin_signature::console::set_sink(None);
    }
}

/// Run the runtime, firing timers as they come due, until `promise` settles.
fn settle<T: Clone + 'static>(promise: &Promise<T>) -> Result<T, Error> {
    loop {
        rt::run_until_stalled();
        if let Some(result) = promise.peek() {
            return result;
        }
        match rt::next_deadline() {
            Some(deadline) => rt::advance((deadline - rt::now()).max(0.0)),
            None => panic!("the promise can never settle"),
        }
    }
}

fn resolved<T: Clone + 'static>(promise: &Promise<T>) -> T {
    flush();
    promise.peek().expect("settled").expect("resolved")
}

fn rejected<T: Clone + 'static>(promise: &Promise<T>) -> Error {
    flush();
    match promise.peek().expect("settled") {
        Ok(_) => panic!("expected a rejection"),
        Err(error) => error,
    }
}

// ── the plugin's own judgements ──────────────────────────────────────────────

#[test]
fn own_judgements_keep_the_newer_verdicts_when_the_older_judgement_ends_last() {
    let rig = Rig::open();
    validate_now(&rig.signature);
    flush();
    validate_now(&rig.signature);
    flush();
    assert_eq!(judgements(), 2);

    judgement(1).resolve(verdicts("valid"));
    flush();
    judgement(0).resolve(verdicts("invalid"));
    flush();

    assert_eq!(rig.state_verdicts(), Some(verdicts("valid")));
    assert_eq!(rig.published(), [verdicts("valid")]);
    rig.assert_quiet();
}

#[test]
fn own_judgements_publish_nothing_and_log_nothing_when_the_document_closes_first() {
    let rig = Rig::open();
    validate_now(&rig.signature);
    flush();
    settle(&rig.close()).expect("closed");
    judgement(0).resolve(verdicts("valid"));
    flush();

    assert_eq!(rig.state_verdicts(), None);
    assert!(rig.published().is_empty());
    rig.assert_quiet();
}

#[test]
fn own_judgements_fire_no_on_validated_when_a_state_listener_closes_the_document_as_the_verdicts_land()
 {
    let rig = Rig::open();
    rig.close_as_the_verdicts_land();
    validate_now(&rig.signature);
    flush();
    judgement(0).resolve(verdicts("valid"));
    flush();

    assert_eq!(rig.state_verdicts(), Some(verdicts("valid")));
    assert!(rig.published().is_empty(), "{:?}", rig.published());
    rig.assert_quiet();
}

#[test]
fn own_judgements_log_a_judgement_that_failed() {
    let rig = Rig::open();
    validate_now(&rig.signature);
    flush();
    judgement(0).reject(Error::new("the validator broke"));
    flush();

    assert_eq!(*rig.logged.borrow(), ["[signature] validation failed:"]);
    assert_eq!(rig.state_verdicts(), None);
}

// ── the judgements a caller asks for ─────────────────────────────────────────

#[test]
fn asked_judgements_resolve_with_their_own_verdicts_and_publish_them_whatever_the_plugins_own_do_meanwhile()
 {
    let rig = Rig::open();
    let asked = rig.validate(SignatureValidateOptions::default());
    flush();
    validate_now(&rig.signature);
    flush();
    assert_eq!(judgements(), 2);

    judgement(1).resolve(verdicts("valid"));
    flush();
    judgement(0).resolve(verdicts("invalid"));

    assert_eq!(*resolved(&asked), verdicts("invalid"));
    assert_eq!(rig.published(), [verdicts("valid"), verdicts("invalid")]);
}

#[test]
fn asked_judgements_run_side_by_side_each_resolving_with_its_own_verdicts() {
    let rig = Rig::open();
    let first = rig.validate(SignatureValidateOptions::default());
    flush();
    let second = rig.validate(SignatureValidateOptions {
        until: Some("persisted".into()),
        ..Default::default()
    });
    flush();
    assert_eq!(judgements(), 2);

    judgement(1).resolve(verdicts("valid"));
    assert_eq!(*resolved(&second), verdicts("valid"));
    judgement(0).resolve(verdicts("invalid"));
    assert_eq!(*resolved(&first), verdicts("invalid"));

    assert_eq!(rig.published(), [verdicts("valid"), verdicts("invalid")]);
}

#[test]
fn asked_judgements_reject_instance_closed_at_once_and_publish_nothing_when_the_document_closes_first()
 {
    let rig = Rig::open();
    let asked = rig.validate(SignatureValidateOptions::default());
    flush();
    settle(&rig.close()).expect("closed");

    // The judgement is still running: the close doesn't wait for it.
    let error = rejected(&asked);
    assert!(error.is_plugin_error(Some(code::INSTANCE_CLOSED)), "{error:?}");
    judgement(0).resolve(verdicts("valid"));
    flush();
    assert_eq!(rig.state_verdicts(), None);
    assert!(rig.published().is_empty());
    rig.assert_quiet();
}

#[test]
fn asked_judgements_fire_no_on_validated_when_a_state_listener_closes_the_document_as_the_verdicts_land()
 {
    let rig = Rig::open();
    rig.close_as_the_verdicts_land();
    let asked = rig.validate(SignatureValidateOptions::default());
    flush();
    judgement(0).resolve(verdicts("valid"));

    // Published before the close: the call has its verdicts, and no
    // listener hears of them.
    assert_eq!(*resolved(&asked), verdicts("valid"));
    assert_eq!(rig.state_verdicts(), Some(verdicts("valid")));
    assert!(rig.published().is_empty(), "{:?}", rig.published());
}

#[test]
fn asked_judgements_resolve_with_their_verdicts_when_an_on_validated_listener_closes_the_document()
{
    let rig = Rig::open();
    let kernel = rig.kernel.clone();
    let _ = rig.signature.on_validated(move |_| {
        let _ = kernel.documents().close("a");
        Ok(())
    });
    let asked = rig.validate(SignatureValidateOptions::default());
    flush();
    judgement(0).resolve(verdicts("valid"));

    assert_eq!(*resolved(&asked), verdicts("valid"));
    assert_eq!(rig.published(), [verdicts("valid")]);
}

#[test]
fn asked_judgements_reject_operation_cancelled_at_once_when_their_caller_cancels_also_while_another_runs()
 {
    let rig = Rig::open();
    let running = rig.validate(SignatureValidateOptions::default());
    flush();
    let signal = AbortSignal::new();
    let asked = rig
        .validate(SignatureValidateOptions { signal: Some(signal.clone()), ..Default::default() });
    flush();
    assert_eq!(judgements(), 2);
    signal.abort(Error::new("stop"));

    let error = rejected(&asked);
    assert!(error.is_plugin_error(Some(code::OPERATION_CANCELLED)), "{error:?}");
    judgement(1).resolve(verdicts("invalid"));
    judgement(0).resolve(verdicts("valid"));
    assert_eq!(*resolved(&running), verdicts("valid"));
    assert_eq!(rig.published(), [verdicts("valid")]);
}

// ── read/judging.test.ts ─────────────────────────────────────────────────────

#[test]
fn validate_field_resolves_its_own_checks_verdict_when_another_check_publishes_as_it_ends() {
    let rig = Rig::open();
    let sig = json!({ "kind": "fqn", "name": "Sig2" });
    let snapshot = rig.signature.get_snapshot().expect("a snapshot");
    let index = snapshot["signatures"][0]["index"].as_u64().expect("an index");

    let field = rig.signature.validate_field(
        sig.clone(),
        SignatureValidateOptions { until: Some("persisted".into()), ..Default::default() },
    );
    flush();
    let other = rig.validate(SignatureValidateOptions::default());
    flush();
    assert_eq!(judgements(), 2);
    // Both end in the same turn, the field's first: the other check's
    // verdicts are published last.
    judgement(0).resolve(verdicts_at("valid", index));
    judgement(1).resolve(verdicts_at("invalid", index));

    assert_eq!(resolved(&field)["summary"], "valid");
    resolved(&other);
    assert_eq!(rig.signature.get_verdict(&sig).expect("a verdict")["summary"], "invalid");
}

// ── settings ─────────────────────────────────────────────────────────────────

// ts: packages/plugin/signature/test/sync/validation.test.ts:99
#[test]
fn a_complete_settings_object_can_omit_timestamp_trust_and_validation_lookups() {
    let rig = Rig::open();
    // Every member the settings had before the two lookups arrived.
    rig.signature.update_settings(&SignatureConfig {
        signing_key: Some(None),
        mode: Some(None),
        timestamp_authority: Some(None),
        revocation: Some(None),
        document_timestamp: Some(false),
        trust: Some(None),
        allow_certify: Some(false),
        ..Default::default()
    });
    let settings = rig.signature.get_settings();
    assert!(settings.timestamp_trust.is_none());
    assert!(settings.validation_revocation.is_none());
    let printed = rig.signature.settings_json();
    assert_eq!(printed["timestampTrust"], Value::Null);
    assert_eq!(printed["validationRevocation"], Value::Null);
    assert!(
        printed.get("timestampTrust").is_some() && printed.get("validationRevocation").is_some()
    );
    rig.assert_quiet();
}

// ── validation lookups ───────────────────────────────────────────────────────

/// `{ anchors: async () => [...] }`: a trust port with the anchors given and
/// none of the optional members.
struct Anchors(Vec<Vec<u8>>);

impl TrustPort for Anchors {
    fn anchors(&self) -> Promise<Vec<Vec<u8>>> {
        Promise::resolved(self.0.clone())
    }

    fn has_qualification(&self) -> bool {
        false
    }
}

/// `{ fetch: vi.fn(async () => new Uint8Array()) }`: counts its calls.
struct CountingSource(Cell<usize>);

impl RevocationSource for CountingSource {
    fn fetch(&self, _: RevocationRequest) -> Promise<Vec<u8>> {
        self.0.set(self.0.get() + 1);
        Promise::resolved(Vec::new())
    }
}

// ts: packages/plugin/signature/test/sync/validation.test.ts:114
#[test]
fn rechecks_when_validation_lookups_change_and_drops_a_late_answer_after_opt_out() {
    let rig = Rig::open();
    validate_now(&rig.signature);
    flush();
    judgement(0).resolve(verdicts("valid-untrusted"));
    flush();
    let source = Rc::new(CountingSource(Cell::new(0)));
    let lookups: Rc<dyn RevocationSource> = source.clone();
    rig.update_settings(SignatureConfig {
        revocation: Some(Some(lookups.clone())),
        ..Default::default()
    });
    flush();
    assert_eq!(judgements(), 1);
    let trust: Rc<dyn TrustPort> = Rc::new(Anchors(Vec::new()));
    rig.update_settings(SignatureConfig {
        trust: Some(Some(trust)),
        validation_revocation: Some(Some(lookups)),
        ..Default::default()
    });
    flush();
    assert!(rig.pending());
    rig.update_settings(SignatureConfig {
        validation_revocation: Some(None),
        ..Default::default()
    });
    flush();
    assert_eq!(judgements(), 3);
    assert!(revocation_of(2).is_none());
    let late = revocation_of(1)
        .expect("lookups for the second check")
        .fetch(RevocationRequest::Crl { url: "https://issuer.example/list".into() });
    let error = rejected(&late);
    assert_eq!(error.message, "signature validation settings changed or the check ended");
    assert_eq!(source.0.get(), 0);
    judgement(2).resolve(verdicts("valid-untrusted"));
    flush();
    judgement(1).resolve(verdicts("valid"));
    flush();
    assert_eq!(rig.published(), [verdicts("valid-untrusted"), verdicts("valid-untrusted")]);
}

// ── the whole document's verdict ─────────────────────────────────────────────

// ts: packages/plugin/signature/test/sync/validation.test.ts:196
#[test]
fn the_whole_documents_verdict_is_made_from_the_verdicts_published_with_them_and_sent_with_on_validated()
 {
    let rig = Rig::open();
    assert_eq!(rig.document_verdict(), None);
    validate_now(&rig.signature);
    flush();
    let judged = verdicts("indeterminate");
    judgement(0).resolve(judged.clone());
    flush();

    let document = rig.document_verdict().expect("a document verdict");
    assert_eq!(document["summary"], "indeterminate");
    assert_eq!(document["shownSummary"], "indeterminate");
    assert_eq!(document["decidedBy"], judged[0]);
    assert_eq!(document["coverage"]["last"], judged[0]);
    assert_eq!(rig.published_documents(), [document]);
}

// ts: packages/plugin/signature/test/sync/validation.test.ts:214
#[test]
fn the_whole_documents_verdict_is_null_for_a_document_with_nothing_signed() {
    let rig = Rig::open();
    validate_now(&rig.signature);
    flush();
    judgement(0).resolve(json!([]));
    flush();

    assert_eq!(rig.state_verdicts(), Some(json!([])));
    assert_eq!(rig.document_verdict(), None);
    assert_eq!(rig.published_documents(), [Value::Null]);
}

// ts: packages/plugin/signature/test/sync/validation.test.ts:225
#[test]
fn the_whole_documents_verdict_follows_the_newer_verdicts_when_the_older_judgement_ends_last() {
    let rig = Rig::open();
    validate_now(&rig.signature);
    flush();
    validate_now(&rig.signature);
    flush();
    judgement(1).resolve(verdicts("valid"));
    flush();
    judgement(0).resolve(verdicts("invalid"));
    flush();

    assert_eq!(rig.document_verdict().expect("a document verdict")["summary"], "valid");
    let summaries: Vec<Value> =
        rig.published_documents().iter().map(|d| d["summary"].clone()).collect();
    assert_eq!(summaries, [json!("valid")]);
}

// ── the judgements a caller asks for, against pending edits ──────────────────

// ts: packages/plugin/signature/test/sync/validation.test.ts:271
#[test]
fn asked_judgements_a_failed_saved_file_check_leaves_the_pending_working_copy_check_alone() {
    let rig = Rig::open();
    revalidate_soon(&rig.signature);
    let saved = rig.validate(SignatureValidateOptions {
        until: Some("persisted".into()),
        ..Default::default()
    });
    flush();
    judgement(0).reject(Error::new("could not check the opened file"));
    assert_eq!(rejected(&saved).message, "could not check the opened file");
    assert!(!rig.failed());
    assert!(rig.pending());
    assert!(rig.published().is_empty());
}

// ts: packages/plugin/signature/test/sync/validation.test.ts:281
#[test]
fn asked_judgements_a_saved_file_check_cannot_settle_a_pending_edit_or_clear_its_failure() {
    let rig = Rig::open();
    revalidate_soon(&rig.signature);
    let saved = rig.validate(SignatureValidateOptions {
        until: Some("persisted".into()),
        ..Default::default()
    });
    flush();
    judgement(0).resolve(verdicts("valid"));
    assert_eq!(*resolved(&saved), verdicts("valid"));
    assert!(rig.pending());
    assert_eq!(rig.document_verdict(), None);

    validate_now(&rig.signature);
    flush();
    judgement(1).reject(Error::new("check failed"));
    flush();
    assert!(rig.failed());

    let second = rig.validate(SignatureValidateOptions {
        until: Some("persisted".into()),
        ..Default::default()
    });
    flush();
    judgement(2).resolve(verdicts("valid"));
    resolved(&second);
    assert!(rig.failed());
    assert!(rig.pending());
    assert!(rig.published().is_empty());
}

// ── edits ────────────────────────────────────────────────────────────────────

// ts: packages/plugin/signature/test/sync/validation.test.ts:356
#[test]
fn a_manual_check_started_before_an_edit_cannot_replace_the_result_after_it() {
    let rig = Rig::open();
    let manual = rig.validate(SignatureValidateOptions::default());
    flush();
    revalidate_soon(&rig.signature);
    rt::advance(300.0);
    flush();
    assert_eq!(judgements(), 2);
    judgement(1).resolve(verdicts("invalid"));
    flush();
    assert_eq!(rig.state_verdicts(), Some(verdicts("invalid")));
    judgement(0).resolve(verdicts("valid"));
    assert_eq!(*resolved(&manual), verdicts("valid"));
    assert_eq!(rig.state_verdicts(), Some(verdicts("invalid")));
    assert_eq!(rig.published(), [verdicts("invalid")]);
}

// ts: packages/plugin/signature/test/sync/validation.test.ts:372
#[test]
fn hides_old_verdicts_and_ignores_an_older_check_while_edits_are_still_arriving() {
    let rig = Rig::open();
    validate_now(&rig.signature);
    flush();
    judgement(0).resolve(verdicts("valid"));
    flush();
    let earlier = rig.validate(SignatureValidateOptions::default());
    flush();
    revalidate_soon(&rig.signature);
    assert!(rig.pending());
    rt::advance(200.0);
    revalidate_soon(&rig.signature);
    judgement(1).resolve(verdicts("valid"));
    resolved(&earlier);
    rt::advance(200.0);
    flush();
    assert_eq!(judgements(), 2);
    assert_eq!(rig.published().len(), 1);
    assert!(rig.pending());
    rt::advance(100.0);
    flush();
    judgement(2).reject(Error::new("check interrupted"));
    flush();
    assert!(rig.pending());
    assert!(rig.failed());
    let retry = rig.validate(SignatureValidateOptions::default());
    flush();
    judgement(3).resolve(verdicts("invalid"));
    resolved(&retry);
    assert!(!rig.pending());
    assert!(!rig.failed());
    assert_eq!(rig.published(), [verdicts("valid"), verdicts("invalid")]);
}

// ts: packages/plugin/signature/test/sync/validation.test.ts:403
#[test]
fn a_late_failure_from_before_an_edit_cannot_mark_a_newer_result_as_failed() {
    let rig = Rig::open();
    let earlier = rig.validate(SignatureValidateOptions::default());
    flush();
    revalidate_soon(&rig.signature);
    rt::advance(300.0);
    flush();
    judgement(1).resolve(verdicts("invalid"));
    flush();
    judgement(0).reject(Error::new("earlier check failed"));
    assert_eq!(rejected(&earlier).message, "earlier check failed");
    assert_eq!(rig.state_verdicts(), Some(verdicts("invalid")));
    assert!(!rig.pending());
    assert!(!rig.failed());
    assert_eq!(rig.published(), [verdicts("invalid")]);
}

// ── a change of trust ────────────────────────────────────────────────────────

/// `another`: the trust a change of trust moves to, one port for the whole
/// case as the TypeScript's `describe`-level constant is.
fn another() -> Rc<dyn TrustPort> {
    Rc::new(Anchors(vec![vec![1]]))
}

/// `changeTrust()`.
fn change_trust(signature: &SignatureCapability, another: &Rc<dyn TrustPort>) {
    signature.update_settings(&SignatureConfig {
        trust: Some(Some(another.clone())),
        ..Default::default()
    });
}

/// `judged()`: verdicts published before the change, under the first
/// `trust`.
fn judged(rig: &Rig) {
    validate_now(&rig.signature);
    flush();
    shift().resolve(verdicts("valid-untrusted"));
    flush();
    assert_eq!(rig.state_verdicts(), Some(verdicts("valid-untrusted")));
    rig.published.borrow_mut().clear();
    rig.published_documents.borrow_mut().clear();
}

// ts: packages/plugin/signature/test/sync/validation.test.ts:436
#[test]
fn a_change_of_trust_does_not_schedule_a_second_check_when_a_pending_edit_triggers_a_change_of_trust()
 {
    let rig = Rig::open();
    let another = another();
    judged(&rig);
    let signature = rig.signature.clone();
    let trust = another.clone();
    rig.on_state_change(move || {
        if signature.has_pending_verdicts() {
            change_trust(&signature, &trust);
        }
    });
    revalidate_soon(&rig.signature);
    flush();
    assert_eq!(judgements(), 1);
    judgement(0).resolve(verdicts("invalid"));
    flush();
    rt::advance(300.0);
    flush();
    assert_eq!(judgements(), 1);
    assert_eq!(rig.published(), [verdicts("invalid")]);
}

// ts: packages/plugin/signature/test/sync/validation.test.ts:452
#[test]
fn a_change_of_trust_marks_the_verdicts_pending_at_once_and_judges_again() {
    let rig = Rig::open();
    let another = another();
    judged(&rig);
    change_trust(&rig.signature, &another);
    assert!(rig.pending());
    flush();
    assert_eq!(judgements(), 1);

    judgement(0).resolve(verdicts("valid"));
    flush();
    assert!(!rig.pending());
    assert_eq!(rig.state_verdicts(), Some(verdicts("valid")));
    assert_eq!(rig.published(), [verdicts("valid")]);
}

// ts: packages/plugin/signature/test/sync/validation.test.ts:466
#[test]
fn a_change_of_trust_a_check_asked_for_by_hand_that_ends_late_resolves_and_publishes_nothing() {
    let rig = Rig::open();
    let another = another();
    judged(&rig);
    let asked = rig.validate(SignatureValidateOptions::default());
    flush();
    change_trust(&rig.signature, &another);
    flush();
    assert_eq!(judgements(), 2);

    judgement(0).resolve(verdicts("invalid"));
    assert_eq!(*resolved(&asked), verdicts("invalid"));
    // The old verdicts stay, still marked as pending.
    assert_eq!(rig.state_verdicts(), Some(verdicts("valid-untrusted")));
    assert!(rig.pending());
    assert!(rig.published().is_empty());

    judgement(1).resolve(verdicts("valid"));
    flush();
    assert_eq!(rig.state_verdicts(), Some(verdicts("valid")));
    assert!(!rig.pending());
    assert_eq!(rig.published(), [verdicts("valid")]);
}

// ts: packages/plugin/signature/test/sync/validation.test.ts:488
#[test]
fn a_change_of_trust_marks_a_replacement_pending_even_when_the_first_check_failed() {
    let rig = Rig::open();
    let another = another();
    validate_now(&rig.signature);
    flush();
    judgement(0).reject(Error::new("interrupted"));
    flush();
    assert_eq!(rig.state_verdicts(), None);
    assert!(rig.failed());
    change_trust(&rig.signature, &another);
    assert_eq!(rig.state_verdicts(), None);
    assert!(rig.pending());
    assert!(!rig.failed());
    flush();
    judgement(1).resolve(verdicts("valid"));
    flush();
    assert!(!rig.pending());
    assert_eq!(rig.published(), [verdicts("valid")]);
}

// ts: packages/plugin/signature/test/sync/validation.test.ts:507
#[test]
fn a_change_of_trust_marks_a_replacement_pending_when_the_first_check_is_still_running() {
    let rig = Rig::open();
    let another = another();
    validate_now(&rig.signature);
    flush();
    change_trust(&rig.signature, &another);
    assert!(rig.pending());
    flush();
    assert_eq!(judgements(), 2);

    judgement(0).resolve(verdicts("invalid"));
    flush();
    assert_eq!(rig.state_verdicts(), None);
    judgement(1).resolve(verdicts("valid"));
    flush();
    assert_eq!(rig.published(), [verdicts("valid")]);
}

// ts: packages/plugin/signature/test/sync/validation.test.ts:523
#[test]
fn a_change_of_trust_replaces_a_first_manual_check_if_trust_changes_while_it_runs() {
    let rig = Rig::open();
    let another = another();
    let asked = rig.validate(SignatureValidateOptions::default());
    flush();
    change_trust(&rig.signature, &another);
    flush();
    judgement(0).resolve(verdicts("valid"));
    resolved(&asked);
    assert!(rig.published().is_empty());
    assert_eq!(judgements(), 2);
    judgement(1).resolve(verdicts("valid-untrusted"));
    flush();
    assert_eq!(rig.published(), [verdicts("valid-untrusted")]);
}

// ts: packages/plugin/signature/test/sync/validation.test.ts:537
#[test]
fn a_change_of_trust_does_not_emit_an_old_verdict_when_a_state_listener_changes_trust_as_it_lands()
{
    let rig = Rig::open();
    let another = another();
    let changed = Cell::new(false);
    let signature = rig.signature.clone();
    let trust = another.clone();
    // The first change of the signature state is the verdicts landing.
    rig.on_state_change(move || {
        if changed.get() || signature.list_verdicts().is_none() {
            return;
        }
        changed.set(true);
        change_trust(&signature, &trust);
    });
    validate_now(&rig.signature);
    flush();
    judgement(0).resolve(verdicts("valid"));
    flush();
    assert!(rig.pending());
    assert!(rig.published().is_empty());
    judgement(1).resolve(verdicts("valid-untrusted"));
    flush();
    assert!(!rig.pending());
    assert_eq!(rig.published(), [verdicts("valid-untrusted")]);
}

// ts: packages/plugin/signature/test/sync/validation.test.ts:556
#[test]
fn a_change_of_trust_with_nothing_judged_and_nothing_running_judges_nothing() {
    let rig = Rig::open();
    let another = another();
    change_trust(&rig.signature, &another);
    flush();
    assert_eq!(judgements(), 0);
    assert!(!rig.pending());
}

// ts: packages/plugin/signature/test/sync/validation.test.ts:563
#[test]
fn a_change_of_trust_another_setting_judges_nothing_again() {
    let rig = Rig::open();
    let another = another();
    judged(&rig);
    rig.update_settings(SignatureConfig {
        timestamp_trust: Some(Some(another)),
        allow_certify: Some(true),
        ..Default::default()
    });
    flush();
    assert_eq!(judgements(), 0);
    assert!(!rig.pending());
}

// ts: packages/plugin/signature/test/sync/validation.test.ts:571
#[test]
fn a_change_of_trust_ignores_a_late_failure_under_superseded_trust() {
    let rig = Rig::open();
    let another = another();
    judged(&rig);
    let asked = rig.validate(SignatureValidateOptions::default());
    flush();
    change_trust(&rig.signature, &another);
    flush();
    judgement(0).reject(Error::new("failed"));
    assert_eq!(rejected(&asked).message, "failed");
    assert!(!rig.failed());
    assert!(rig.pending());
    judgement(1).resolve(verdicts("valid"));
    flush();
    assert_eq!(rig.published(), [verdicts("valid")]);
}

// ts: packages/plugin/signature/test/sync/validation.test.ts:586
#[test]
fn a_change_of_trust_a_failure_leaves_old_verdicts_pending_until_a_successful_retry() {
    let rig = Rig::open();
    let another = another();
    judged(&rig);
    change_trust(&rig.signature, &another);
    flush();
    judgement(0).reject(Error::new("the validator broke"));
    flush();
    assert!(rig.pending());
    assert!(rig.failed());
    assert_eq!(*rig.logged.borrow(), ["[signature] validation failed:"]);
    let retry = rig.validate(SignatureValidateOptions::default());
    flush();
    judgement(1).resolve(verdicts("valid"));
    resolved(&retry);
    assert!(!rig.failed());
    assert!(!rig.pending());
    assert_eq!(rig.published(), [verdicts("valid")]);
}
