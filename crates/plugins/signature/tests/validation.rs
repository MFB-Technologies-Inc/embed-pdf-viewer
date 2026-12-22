//! Validation's two kinds of judgement and a document closed during one
//! (upstream #1211), from `packages/plugin/signature/test/sync/validation.test.ts`
//! and `packages/plugin/signature/test/read/judging.test.ts`. The validator
//! is replaced (`harness::replace_validator`, the tests' `vi.mock`), so a
//! test decides when each judgement ends and what it finds: the plugin's
//! own, where a newer one wins whatever order they end in, and the ones a
//! caller asks for, which run side by side and end only when their caller
//! cancels or the document closes. Neither publishes once the document
//! closed.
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
use epdf_plugin_signature::harness::{replace_validator, validate_now};
use epdf_plugin_signature::*;
use plugin_conformance::fake_engine::{AsEngine, FakeEngine};
use plugin_conformance::load;
use serde_json::{Value, json};

thread_local! {
    /// The judgements started, in order; each ends when the test settles it.
    static JUDGEMENTS: RefCell<Vec<Resolver<Value>>> = const { RefCell::new(Vec::new()) };
}

fn judgements() -> usize {
    JUDGEMENTS.with(|j| j.borrow().len())
}

fn judgement(n: usize) -> Resolver<Value> {
    JUDGEMENTS.with(|j| j.borrow()[n].clone())
}

/// A verdict on the signature at `index`, told apart from another by its
/// summary.
fn verdicts_at(summary: &str, index: u64) -> Value {
    json!([{
        "summary": summary,
        "signature": { "index": index, "field": { "kind": "fqn", "name": "sig" } },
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
        replace_validator(Some(Rc::new(|_, _| {
            let (judging, judge) = Promise::<Value>::pending();
            JUDGEMENTS.with(|j| j.borrow_mut().push(judge));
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
        let heard = published.clone();
        let _ = signature.on_validated(move |event| {
            heard.borrow_mut().push(event.verdicts.clone());
            Ok(())
        });
        assert_eq!(judgements(), 0, "the load starts no judgement");
        Rig { kernel, signature, reported, logged, published }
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
