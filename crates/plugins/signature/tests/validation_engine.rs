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

use std::cell::RefCell;
use std::rc::Rc;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use epdf_kernel::error::code;
use epdf_kernel::rt::{Promise, Resolver};
use epdf_kernel::{AnyPlugin, Error, Kernel, KernelOptions, OpenOptions, OpenSource, rt};
use epdf_plugin_signature::*;
use epdf_signature_core::trust::TrustPort;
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
}

impl Rig {
    fn open() -> Rig {
        rt::reset();
        // The case's clock: the certificates are valid from 2026-01-14.
        rt::advance(1_768_435_200_000.0);
        let logged = Rc::new(RefCell::new(Vec::new()));
        let log = logged.clone();
        epdf_plugin_signature::console::set_sink(Some(Rc::new(move |message, _| {
            log.borrow_mut().push(message.to_string())
        })));
        let trust = Rc::new(HeldTrust::default());
        let plugins: Vec<AnyPlugin> = vec![
            epdf_plugin_interaction::interaction_plugin(Default::default()),
            epdf_plugin_form::form_plugin(None),
            signature_plugin(SignatureConfig {
                trust: Some(Some(trust.clone() as Rc<dyn TrustPort>)),
                ..Default::default()
            }),
        ];
        let reported = Rc::new(RefCell::new(Vec::new()));
        let report = reported.clone();
        let options = KernelOptions {
            report: Some(Rc::new(move |error: &Error| report.borrow_mut().push(error.clone()))),
            ..Default::default()
        };
        let fake = FakeEngine::new(engine());
        let kernel = Kernel::new(Rc::new(AsEngine(fake)), plugins, options).expect("kernel");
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
        Rig { kernel, signature, trust, reported, logged, published }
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
