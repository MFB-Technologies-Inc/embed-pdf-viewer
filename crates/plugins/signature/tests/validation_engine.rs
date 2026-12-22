//! Upstream `packages/plugin/signature/test/validation.integration.test.ts`
//! (#1211), cases 1 and 2, with the real `validate_signatures`: no validator
//! is replaced. The document is the `validation-info-added` vector's
//! timestamped long-term signature, every read of it with an intact chain,
//! so the plugin's own judgement after the load reads the CMS and asks the
//! trust port for its anchors. The port holds that answer back; the document
//! closes while the judgement waits for it. Nothing reaches the kernel's
//! report, nothing is published or logged, and the anchors answering after
//! the close change nothing. A `validate()` the close overtakes rejects
//! `instance-closed` (case 3).
//!
//! Upstream `packages/plugin/signature/test/signature.test.ts`'s two
//! `validation data` cases on reading (#1282) run over the
//! `validation-revocation-opt-in` vector's document: the same signature,
//! in a file that holds no validation data, so its signer's revocation is
//! found only through a source the check may ask.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use epdf_kernel::error::code;
use epdf_kernel::rt::{Promise, Resolver};
use epdf_kernel::{AnyPlugin, Error, Kernel, KernelOptions, OpenOptions, OpenSource, rt};
use epdf_plugin_signature::*;
use epdf_signature_core::trust::TrustPort;
use epdf_signature_core::{RevocationRequest, RevocationSource};
use plugin_conformance::fake_engine::{AsEngine, FakeEngine};
use plugin_conformance::load;
use serde_json::{Value, json};

/// A trust port whose `anchors()` answers when the test says.
#[derive(Default)]
struct HeldTrust(RefCell<Vec<Resolver<Vec<Vec<u8>>>>>);

impl TrustPort for HeldTrust {
    fn has_qualification(&self) -> bool {
        false
    }

    fn anchors(&self) -> Promise<Vec<Vec<u8>>> {
        let (held, answer) = Promise::pending();
        self.0.borrow_mut().push(answer);
        held
    }
}

fn case() -> Value {
    load("plugins/signature.json")["cases"]
        .as_array()
        .expect("cases")
        .iter()
        .find(|c| c["name"] == "validation-info-added")
        .expect("the case")
        .clone()
}

/// The case's engine with every `signatures.list` reading the chain intact.
fn engine() -> Value {
    let mut engine = case()["engine"].clone();
    for response in engine["documents"]["a"]["responses"].as_array_mut().expect("responses") {
        if response["path"] == "signatures.list" {
            response["value"]["chainValid"] = json!(true);
            response.as_object_mut().expect("a response").remove("times");
        }
    }
    engine
}

/// The anchors the case trusts: its root and its timestamp authority.
fn anchors() -> Vec<Vec<u8>> {
    let plugins = case()["plugins"].clone();
    let signature =
        plugins.as_array().unwrap().iter().find(|p| p["factory"] == "signature").cloned();
    signature.expect("the signature plugin")["config"]["trust"]["anchors"]["resolves"]
        .as_array()
        .expect("anchors")
        .iter()
        .map(|b| STANDARD.decode(b["$bytes"].as_str().unwrap()).unwrap())
        .collect()
}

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

/// Run every timer that is due within `ms`, and every step that can run.
fn wait(ms: f64) {
    rt::run_until_stalled();
    rt::advance(ms);
    rt::run_until_stalled();
}

struct Rig {
    kernel: Kernel,
    signature: SignatureCapability,
    trust: Rc<HeldTrust>,
    reported: Rc<RefCell<Vec<Error>>>,
    logged: Rc<RefCell<Vec<String>>>,
    published: Rc<RefCell<usize>>,
    fake: Rc<FakeEngine>,
}

impl Rig {
    fn open() -> Rig {
        let trust = Rc::new(HeldTrust::default());
        let config = SignatureConfig {
            trust: Some(Some(trust.clone() as Rc<dyn TrustPort>)),
            ..Default::default()
        };
        Rig::open_with(config, engine(), trust)
    }

    fn open_with(config: SignatureConfig, engine: Value, trust: Rc<HeldTrust>) -> Rig {
        rt::reset();
        // The case's clock: the certificates are valid from 2026-01-14.
        rt::advance(1_768_435_200_000.0);
        let logged = Rc::new(RefCell::new(Vec::new()));
        let log = logged.clone();
        epdf_plugin_signature::console::set_sink(Some(Rc::new(move |message, _| {
            log.borrow_mut().push(message.to_string())
        })));
        let plugins: Vec<AnyPlugin> = vec![
            epdf_plugin_interaction::interaction_plugin(Default::default()),
            epdf_plugin_form::form_plugin(None),
            signature_plugin(config),
        ];
        let reported = Rc::new(RefCell::new(Vec::new()));
        let report = reported.clone();
        let options = KernelOptions {
            report: Some(Rc::new(move |error: &Error| report.borrow_mut().push(error.clone()))),
            ..Default::default()
        };
        let fake = FakeEngine::new(engine);
        let kernel =
            Kernel::new(Rc::new(AsEngine(fake.clone())), plugins, options).expect("kernel");
        settle(&kernel.start()).expect("start");
        let opened = kernel.documents().open(
            OpenSource::Input(json!({ "kind": "bytes", "id": "a", "bytes": { "$bytes": "" } })),
            OpenOptions::default(),
        );
        settle(&opened).expect("open");
        let signature = kernel.capability(&SIGNATURE, Some("a")).expect("signature");
        let published = Rc::new(RefCell::new(0));
        let heard = published.clone();
        let _ = signature.on_validated(move |_| {
            *heard.borrow_mut() += 1;
            Ok(())
        });
        Rig { kernel, signature, trust, reported, logged, published, fake }
    }

    fn asked(&self) -> usize {
        self.trust.0.borrow().len()
    }

    /// The anchors answer every question, also the ones each answer leads
    /// to (a judgement asks once per certificate path it builds).
    fn answer(&self) {
        let mut answered = 0;
        while answered < self.asked() {
            let held = self.trust.0.borrow()[answered].clone();
            held.resolve(anchors());
            answered += 1;
            rt::run_until_stalled();
        }
    }

    fn assert_quiet(&self, when: &str) {
        let reported: Vec<String> =
            self.reported.borrow().iter().map(|e| e.message.clone()).collect();
        assert_eq!(reported, Vec::<String>::new(), "nothing reported {when}");
        assert_eq!(self.logged.borrow().clone(), Vec::<String>::new(), "nothing logged {when}");
        assert_eq!(*self.published.borrow(), 0, "no onValidated {when}");
    }
}

#[test]
fn the_plugins_own_judgement_waiting_for_the_anchors_reports_nothing_when_the_document_closes() {
    let rig = Rig::open();
    wait(400.0);
    assert!(rig.asked() > 0, "the load's judgement reads the CMS and asks for the anchors");
    assert!(rig.signature.list_verdicts().is_none(), "nothing judged yet");

    settle(&rig.kernel.documents().close("a")).expect("close");
    rig.assert_quiet("at the close");

    rig.answer();
    wait(1000.0);
    rig.assert_quiet("once the anchors answer");
}

#[test]
fn a_validate_the_close_overtakes_rejects_instance_closed_and_reports_nothing() {
    let rig = Rig::open();
    wait(400.0);
    let asked = rig.asked();
    let validating = rig.signature.validate(Default::default());
    rt::run_until_stalled();
    assert!(rig.asked() > asked, "validate() asks for the anchors too");

    let closing = rig.kernel.documents().close("a");
    let rejected = settle(&validating).expect_err("validate() rejects");
    assert!(rejected.is_plugin_error(Some(code::INSTANCE_CLOSED)), "{rejected:?}");
    settle(&closing).expect("close");
    rig.assert_quiet("at the close");

    rig.answer();
    wait(1000.0);
    rig.assert_quiet("once the anchors answer");
}

/// The same document left open: the judgement the anchors let go publishes
/// its verdicts. Without this, the two tests above would pass for a
/// judgement that never got that far.
#[test]
fn left_open_the_judgement_publishes_once_the_anchors_answer() {
    let rig = Rig::open();
    wait(400.0);
    assert!(rig.asked() > 0);
    rig.answer();
    wait(1000.0);
    assert_eq!(*rig.published.borrow(), 1, "one onValidated");
    assert!(rig.signature.list_verdicts().is_some());
    let reported: Vec<String> = rig.reported.borrow().iter().map(|e| e.message.clone()).collect();
    assert_eq!(reported, Vec::<String>::new());
}

// ── validation lookups the app opts into (#1282) ─────────────────────────────

/// The `validation-revocation-opt-in` case: the long-term signature in a
/// file with no validation data.
fn unstored_case() -> Value {
    load("plugins/signature.json")["cases"]
        .as_array()
        .expect("cases")
        .iter()
        .find(|c| c["name"] == "validation-revocation-opt-in")
        .expect("the case")
        .clone()
}

/// Its engine with every `signatures.list` reading the chain intact.
fn unstored_engine() -> Value {
    let mut engine = unstored_case()["engine"].clone();
    for response in engine["documents"]["a"]["responses"].as_array_mut().expect("responses") {
        if response["path"] == "signatures.list" {
            response["value"]["chainValid"] = json!(true);
            response.as_object_mut().expect("a response").remove("times");
        }
    }
    engine
}

/// The case's signature config member `path`, as bytes.
fn unstored_bytes(path: &[&str]) -> Value {
    let plugins = unstored_case()["plugins"].clone();
    let signature =
        plugins.as_array().unwrap().iter().find(|p| p["factory"] == "signature").cloned();
    let mut value = signature.expect("the signature plugin")["config"].clone();
    for key in path {
        value = value[*key].clone();
    }
    value
}

fn decoded(value: &Value) -> Vec<u8> {
    STANDARD.decode(value["$bytes"].as_str().expect("$bytes")).unwrap()
}

/// A trust port that answers its anchors at once.
struct Anchors(Vec<Vec<u8>>);

impl TrustPort for Anchors {
    fn has_qualification(&self) -> bool {
        false
    }

    fn anchors(&self) -> Promise<Vec<Vec<u8>>> {
        Promise::resolved(self.0.clone())
    }
}

fn case_trust() -> Rc<dyn TrustPort> {
    let anchors = unstored_bytes(&["trust", "anchors", "resolves"]);
    Rc::new(Anchors(anchors.as_array().expect("anchors").iter().map(decoded).collect()))
}

/// A revocation source that counts what it is asked and answers the
/// authority's OCSP answer for the signer, or that nobody answers.
struct Counted {
    answer: Option<Vec<u8>>,
    asked: Cell<usize>,
}

impl Counted {
    fn answering() -> Rc<Counted> {
        let answer = decoded(&unstored_bytes(&["revocation", "answer", "resolves"]));
        Rc::new(Counted { answer: Some(answer), asked: Cell::new(0) })
    }

    /// The authority's answer once it withdrew the signer, a minute before
    /// the day: the bytes the case's `revoked.fetch` step answers.
    fn withdrawn() -> Rc<Counted> {
        let case = unstored_case();
        let answer = case["steps"]
            .as_array()
            .expect("steps")
            .iter()
            .find_map(|step| {
                let fetch = &step["args"][0]["validationRevocation"]["fetch"];
                (fetch["$fn"] == "revoked.fetch").then(|| decoded(&fetch["resolves"]))
            })
            .expect("the revoked.fetch step");
        Rc::new(Counted { answer: Some(answer), asked: Cell::new(0) })
    }

    fn silent() -> Rc<Counted> {
        Rc::new(Counted { answer: None, asked: Cell::new(0) })
    }
}

impl RevocationSource for Counted {
    fn fetch(&self, _request: RevocationRequest) -> Promise<Vec<u8>> {
        self.asked.set(self.asked.get() + 1);
        match &self.answer {
            Some(answer) => Promise::resolved(answer.clone()),
            None => Promise::rejected(Error::new("nobody answers")),
        }
    }
}

/// The first verdict of a `validate()`.
fn check(rig: &Rig) -> Value {
    let verdicts = settle(&rig.signature.validate(Default::default())).expect("validate");
    verdicts[0].clone()
}

/// The case's document, on the long-term day `Rig::open_with` sets, when
/// the certificates and the OCSP answer hold.
fn open_unstored(config: SignatureConfig) -> Rig {
    Rig::open_with(config, unstored_engine(), Rc::new(HeldTrust::default()))
}

#[test]
fn checks_a_signed_file_on_open_when_the_app_provides_a_validation_source() {
    // ts: packages/plugin/signature/test/signature.test.ts:2240
    let reading = Counted::answering();
    let rig = open_unstored(SignatureConfig {
        trust: Some(Some(case_trust())),
        validation_revocation: Some(Some(reading.clone() as Rc<dyn RevocationSource>)),
        ..Default::default()
    });
    // Upstream waits for `onValidated`; here the load's own check has
    // published by the time `open` settles, before the rig subscribes.
    wait(400.0);
    let verdicts = rig.signature.list_verdicts().expect("judged on open");
    assert_eq!(verdicts[0]["summary"], "valid", "{}", verdicts[0]);
    assert_eq!(verdicts[0]["revocation"], "good");
    assert!(reading.asked.get() > 0);
    assert!(!rig.signature.can_add_validation_info());
}

#[test]
fn uses_only_the_opt_in_validation_source_for_a_signed_file_and_leaves_the_file_untouched() {
    // ts: packages/plugin/signature/test/signature.test.ts:2254
    let signing = Counted::answering();
    let reading = Counted::answering();
    let rig = open_unstored(SignatureConfig {
        trust: Some(Some(case_trust())),
        revocation: Some(Some(signing.clone() as Rc<dyn RevocationSource>)),
        ..Default::default()
    });
    wait(400.0);
    assert_eq!(check(&rig)["revocation"], "unknown");
    assert_eq!(signing.asked.get(), 0, "the signing source is never asked");

    rig.signature.update_settings(&SignatureConfig {
        validation_revocation: Some(Some(reading.clone() as Rc<dyn RevocationSource>)),
        revocation: Some(None),
        ..Default::default()
    });
    assert!(!rig.signature.can_add_validation_info());
    let verdict = check(&rig);
    assert_eq!(verdict["revocation"], "good", "{verdict}");
    assert!(reading.asked.get() > 0);
    assert_eq!(signing.asked.get(), 0);

    rig.signature.update_settings(&SignatureConfig {
        validation_revocation: Some(Some(Counted::silent() as Rc<dyn RevocationSource>)),
        ..Default::default()
    });
    assert_eq!(check(&rig)["revocation"], "unknown");
    let withdrawn = Counted::withdrawn();
    rig.signature.update_settings(&SignatureConfig {
        validation_revocation: Some(Some(withdrawn.clone() as Rc<dyn RevocationSource>)),
        ..Default::default()
    });
    let verdict = check(&rig);
    assert_eq!(verdict["revocation"], "revoked", "{verdict}");
    assert_eq!(verdict["summary"], "invalid");
    assert!(withdrawn.asked.get() > 0);
    rig.signature.update_settings(&SignatureConfig {
        validation_revocation: Some(None),
        ..Default::default()
    });
    assert_eq!(check(&rig)["revocation"], "unknown");
    wait(1000.0);

    let written: Vec<Value> = rig
        .fake
        .log_since(0)
        .into_iter()
        .filter(|call| call["path"] == "signatures.addValidationInfo")
        .collect();
    assert_eq!(written, Vec::<Value>::new(), "nothing is written to the file");
}
