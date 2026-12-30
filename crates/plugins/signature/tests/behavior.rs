//! The behaviour Task 13.25 pins beyond the printed traces, against
//! `packages/plugin/signature/src/{write/*,sync/signatures,services/*,tools/armed-mark}.ts`.
//!
//! The first group replays vector cases through the Rust adapter and names
//! the facts each one carries: a free placement that falls back to the
//! stamp plugin creates annotation 60 and settles, an imported signatures
//! library's mark reaches a field as a sign request, a refused fill and a
//! failed signer clean up after themselves, and an annotation hit keeps its
//! precedence over the armed mark. The second drives the capability
//! directly for what no vector reaches: the settings, a signal, an engine
//! that disowns a parked signing, and the fold's handling of a cancellation
//! for another signing.

use std::rc::Rc;

use epdf_kernel::error::code;
use epdf_kernel::geometry::PageRef;
use epdf_kernel::rt::Promise;
use epdf_kernel::signal::AbortSignal;
use epdf_kernel::{AnyPlugin, Error, Kernel, KernelOptions, OpenOptions, OpenSource, rt};
use epdf_plugin_annotation::harness::Annotation;
use epdf_plugin_form::harness::Form;
use epdf_plugin_interaction::harness::Interaction;
use epdf_plugin_signature::harness::{Signature, replace_validator};
use epdf_plugin_signature::*;
use epdf_plugin_stage::{
    RevealOptions, STAGE, ScrollBehaviorKind, StageCapability, StagePluginOptions, stage_plugin,
};
use epdf_plugin_stamp::harness::Stamp;
use epdf_signature_core::{CmsSignRequest, CmsSigner, SignerPort};
use plugin_conformance::fake_engine::{AsEngine, FakeEngine};
use plugin_conformance::{Registry, compare_trace, load, scenario};
use serde_json::{Value, json};

const SUITE: &str = "plugins/signature.json";

fn registry() -> Registry {
    Registry::new().with(Interaction).with(Annotation).with(Form).with(Stamp).with(Signature)
}

fn case(name: &str) -> Value {
    load(SUITE)["cases"]
        .as_array()
        .expect("cases")
        .iter()
        .find(|c| c["name"] == name)
        .unwrap_or_else(|| panic!("no case {name}"))
        .clone()
}

/// The Rust trace of a vector case, which must also match the TypeScript's.
fn replay(name: &str) -> Vec<Value> {
    let case = case(name);
    let run = scenario::run_case(&case, &registry());
    let expected = case["trace"].as_array().cloned().unwrap_or_default();
    assert_eq!(compare_trace(&expected, &run.trace), None, "{name} replays as the TypeScript does");
    run.trace
}

/// What the promise a step returned settled with, wherever it settled.
fn settled_of(trace: &[Value], step: usize) -> Value {
    let id = trace[step]["outcome"]["promise"].clone();
    trace
        .iter()
        .flat_map(|s| s["settled"].as_array().cloned().unwrap_or_default())
        .find(|s| s["promise"] == id)
        .unwrap_or_else(|| panic!("step {step}'s promise never settled"))
}

fn paths(step: &Value) -> Vec<String> {
    step["engine"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|e| e["path"].as_str().unwrap_or_default().to_string())
        .collect()
}

fn callbacks(step: &Value) -> Vec<String> {
    step["callbacks"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| c["fn"].as_str().unwrap_or_default().to_string())
        .collect()
}

#[test]
fn a_free_asset_placement_falls_back_to_the_stamp_plugin_and_settles() {
    let trace = replay("place-by-mode-visual");
    // `placeMark({assetId}, at)`: the stamp plugin places it, annotation 60.
    let placed = settled_of(&trace, 5);
    assert_eq!(placed["resolved"]["status"], "placed");
    assert_eq!(placed["resolved"]["annotation"]["objectNumber"], 60);
    assert_eq!(paths(&trace[5]), ["apply"]);
    // Bytes go through the annotation plugin, the next number.
    assert_eq!(settled_of(&trace, 6)["resolved"]["annotation"]["objectNumber"], 61);
}

#[test]
fn an_armed_mark_off_a_field_stays_a_stamp_creating_annotation_60() {
    let trace = replay("an-armed-mark-over-a-field");
    // The press over an empty page area: the annotation plugin's placement.
    let apply = &trace[12]["engine"][0];
    assert_eq!(apply["path"], "apply");
    let op = &apply["args"][0]["ops"][0];
    assert_eq!(
        (op["type"].as_str(), op["objectNumber"].as_u64()),
        (Some("annotations.create"), Some(60))
    );
    assert_eq!(op["data"]["name"], "Stamp1");
    assert!(callbacks(&trace[12]).is_empty(), "no sign request off a field");
}

#[test]
fn an_imported_mark_reaches_the_field_as_a_sign_request() {
    let trace = replay("an-armed-mark-over-a-field");
    assert_eq!(settled_of(&trace, 3)["resolved"]["library"]["kind"], "signatures");
    let request = &trace[17]["callbacks"][0];
    assert_eq!(request["fn"], "SignRequested");
    assert_eq!(request["args"][0]["mark"], json!({ "assetId": "stamp-lib-0-1:Stamp1" }));
    assert_eq!(request["args"][0]["field"], json!({ "kind": "objectNumber", "objectNumber": 2 }));
    assert!(paths(&trace[17]).is_empty(), "mode ask places nothing");
}

#[test]
fn an_armed_mark_over_a_widget_never_lands_as_a_stamp() {
    let trace = replay("an-armed-mark-over-a-field");
    // Over the signed field and the field with a value (steps 5 to 8) the
    // signature handler consumes the press. Over the text field (steps 9
    // and 10) it declines, and the press still places no stamp: a widget
    // hit outranks placement (`annotation-edit`, 100, over
    // `annotation-place`, 95). The vector does not record the selection the
    // edit handler makes, so this pins only that nothing is placed or asked.
    for (step, entry) in trace.iter().enumerate().take(11).skip(5) {
        assert!(paths(entry).is_empty(), "step {step} placed nothing");
        assert!(callbacks(entry).is_empty(), "step {step} asked nothing");
    }
    // The press over an empty area after a re-arm does place (step 12), so
    // the quiet presses above were not a dead tool.
    assert_eq!(paths(&trace[12]), ["apply"]);
}

#[test]
fn a_refused_fill_and_a_failed_signer_clean_up() {
    let fills = replay("fill-and-clear");
    for (step, code) in [(16, "conflict"), (17, "conflict"), (18, "not-found")] {
        let refused = settled_of(&fills, step);
        assert_eq!(refused["rejected"]["$error"]["code"], code, "step {step}");
        assert!(paths(&fills[step]).is_empty(), "step {step} wrote nothing");
    }
    // The fill after the refusals still lands: the busy bracket closed. It
    // is one change on the queue (#1187), so the engine sees an `apply`.
    assert_eq!(paths(&fills[19]), ["apply"]);
    assert_eq!(fills[19]["engine"][0]["args"][0]["ops"][0]["type"], "forms.setSignatureAppearance");

    let signing = replay("sign-with-a-raw-signer");
    for step in 3..=5 {
        assert_eq!(paths(&signing[step]), ["signatures.prepare", "signatures.cancel"]);
        assert!(settled_of(&signing, step)["rejected"].is_object(), "step {step}");
    }
    let landing = replay("a-mark-that-fails-to-land");
    assert_eq!(landing[4]["callbacks"][0]["fn"], "console.error");
    assert_eq!(landing[4]["callbacks"][0]["args"][1]["$error"]["code"], "unsupported");
}

// ── direct ────────────────────────────────────────────────────────────────────

/// A vector case's engine, for a kernel driven from the test.
fn engine_of(name: &str) -> Value {
    case(name)["engine"].clone()
}

fn plugins(config: SignatureConfig) -> Vec<AnyPlugin> {
    vec![
        epdf_plugin_interaction::interaction_plugin(Default::default()),
        epdf_plugin_form::form_plugin(None),
        signature_plugin(config),
    ]
}

fn cms_key(on_sign: impl Fn() + 'static) -> SigningKey {
    // The CMS the vectors' signer answers, which passes the completion gate
    // against their prepared digest.
    let spec =
        case("sign-one-shot")["plugins"][2]["config"]["signer"]["answer"]["resolves"].clone();
    let cms = epdf_kernel::bytes::Bytes::from_json(&spec).expect("cms bytes").0;
    SigningKey::port(SignerPort::Cms(CmsSigner {
        sign: Rc::new(move |_: CmsSignRequest| {
            on_sign();
            Promise::resolved(cms.clone())
        }),
        hash: None,
        max_cms_bytes: None,
        claimed_attributes: Vec::new(),
    }))
}

fn field(n: u32) -> Value {
    json!({ "kind": "objectNumber", "objectNumber": n })
}

fn mark() -> Mark {
    Mark::Source { source: case("sign-one-shot")["steps"][5]["args"][0]["mark"]["source"].clone() }
}

/// A kernel over the fake engine with document `a` open.
struct Rig {
    // Held for the instance's lifetime; dropped with the rig.
    _kernel: Kernel,
    fake: Rc<FakeEngine>,
    signature: SignatureCapability,
}

impl Rig {
    fn open(config: SignatureConfig, engine: Value) -> Rig {
        Rig::open_at(config, engine, 0.0)
    }

    /// [`Rig::open`] with the clock moved `at` ms on after the start, as a
    /// vector's `advance` step does.
    fn open_at(config: SignatureConfig, engine: Value, at: f64) -> Rig {
        rt::reset();
        let fake = FakeEngine::new(engine);
        let kernel =
            Kernel::new(Rc::new(AsEngine(fake.clone())), plugins(config), KernelOptions::default())
                .expect("kernel");
        settle(&kernel.start()).expect("start");
        rt::advance(at);
        let opened = kernel.documents().open(
            OpenSource::Input(json!({ "kind": "bytes", "id": "a", "bytes": { "$bytes": "" } })),
            OpenOptions::default(),
        );
        let answer = settle(&opened).expect("open");
        let id = answer["document"]["id"].as_str().expect("document id").to_string();
        let signature = kernel.capability(&SIGNATURE, Some(&id)).expect("signature");
        Rig { _kernel: kernel, fake, signature }
    }

    fn mark(&self) -> usize {
        self.fake.log_len()
    }

    fn logged(&self, from: usize) -> Vec<String> {
        self.fake
            .log_since(from)
            .iter()
            .map(|e| e["path"].as_str().unwrap_or_default().to_string())
            .collect()
    }

    fn emit(&self, event: &Value) {
        self.fake.emit("a", event).expect("emit");
        rt::run_until_stalled();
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

fn failure<T: Clone + 'static>(promise: &Promise<T>) -> Error {
    match settle(promise) {
        Ok(_) => panic!("expected a rejection"),
        Err(error) => error,
    }
}

#[test]
fn a_settings_change_applies_at_once_and_replaces_the_key_whole() {
    let rig = Rig::open(SignatureConfig::default(), engine_of("nothing-signed-reads"));
    let signature = &rig.signature;
    assert_eq!(signature.get_mode(), SignatureMode::Visual);
    let key = cms_key(|| {});
    signature.update_settings(&SignatureConfig {
        signing_key: Some(Some(key.clone())),
        ..Default::default()
    });
    assert_eq!(signature.get_mode(), SignatureMode::Sign, "a key makes sign the default");
    assert!(
        signature.get_settings().signing_key.is_some_and(|k| k.same(&key)),
        "the same port reads back"
    );
    signature.update_settings(&SignatureConfig {
        mode: Some(Some(SignatureMode::Ask)),
        ..Default::default()
    });
    assert_eq!(signature.get_mode(), SignatureMode::Ask);
    let other = cms_key(|| {});
    signature.update_settings(&SignatureConfig {
        signing_key: Some(Some(other.clone())),
        ..Default::default()
    });
    assert!(signature.get_settings().signing_key.is_some_and(|k| k.same(&other) && !k.same(&key)));
    // A port rebuilt from the same parts is another key here (identity, a
    // Rust-only divergence: the TypeScript's `sameValue` would call a
    // rebuilt CMS port no change). The setting changes and reads back as the
    // new port.
    let changes = Rc::new(std::cell::Cell::new(0));
    let heard = changes.clone();
    let off = signature.on_settings_changed(move |event| {
        assert_eq!(event.changed, ["signingKey"]);
        heard.set(heard.get() + 1);
        Ok(())
    });
    let SigningKey::Port(port) = &other else { panic!("a port") };
    let rebuilt = SigningKey::port((**port).clone());
    signature.update_settings(&SignatureConfig {
        signing_key: Some(Some(rebuilt.clone())),
        ..Default::default()
    });
    assert_eq!(changes.get(), 1);
    assert!(
        signature.get_settings().signing_key.is_some_and(|k| k.same(&rebuilt) && !k.same(&other))
    );
    // The same key again changes nothing.
    signature.update_settings(&SignatureConfig {
        signing_key: Some(Some(rebuilt.clone())),
        ..Default::default()
    });
    assert_eq!(changes.get(), 1);
    off.call();
    signature.reset_settings();
    assert!(signature.get_settings().signing_key.is_none());
    assert_eq!(signature.get_mode(), SignatureMode::Visual);
}

#[test]
fn a_signal_that_fires_before_the_seal_leaves_nothing_signed() {
    let signal = AbortSignal::new();
    let aborting = signal.clone();
    let config = SignatureConfig {
        signing_key: Some(Some(cms_key(move || aborting.abort(Error::new("stop"))))),
        ..Default::default()
    };
    let rig = Rig::open(config, engine_of("sign-one-shot"));
    let signature = &rig.signature;
    let from = rig.mark();
    let options = OperationOptions { signal: Some(signal.clone()) };
    let error = failure(&signature.sign(SignFieldInput::new(field(2), mark()), options));
    assert!(error.is_plugin_error(Some(code::OPERATION_CANCELLED)), "{error:?}");
    let calls = rig.logged(from);
    assert!(calls.contains(&"signatures.prepare".to_string()), "{calls:?}");
    assert!(
        calls.contains(&"signatures.cancel".to_string()),
        "the candidate is given up: {calls:?}"
    );
    assert!(!calls.contains(&"signatures.complete".to_string()), "nothing sealed: {calls:?}");
    assert!(!signature.is_busy());

    // Already aborted: refused before anything starts.
    let from = rig.mark();
    let options = OperationOptions { signal: Some(signal) };
    let error = failure(&signature.sign(SignFieldInput::new(field(2), mark()), options));
    assert!(error.is_plugin_error(Some(code::OPERATION_CANCELLED)));
    assert!(rig.logged(from).is_empty());
}

/// `engine` with its `signatures.prepare` answer held until `label` settles.
fn with_prepare_deferred(mut engine: Value, label: &str) -> Value {
    for response in engine["documents"]["a"]["responses"].as_array_mut().expect("responses") {
        if response["path"] == "signatures.prepare" {
            response["defer"] = json!(label);
        }
    }
    engine
}

#[test]
fn a_signal_that_fires_while_the_engine_prepares_stops_before_the_key_signs() {
    // #1187: once the engine has prepared, `afterPrepare` looks at the
    // signal first (`write/sign.ts`); a signing cancelled while it was
    // prepared is given up there, and the key is never asked to sign.
    let signed = Rc::new(std::cell::Cell::new(false));
    let saw = signed.clone();
    let config = SignatureConfig {
        signing_key: Some(Some(cms_key(move || saw.set(true)))),
        ..Default::default()
    };
    let rig = Rig::open(config, with_prepare_deferred(engine_of("sign-one-shot"), "prep"));
    let signal = AbortSignal::new();
    let from = rig.mark();
    let options = OperationOptions { signal: Some(signal.clone()) };
    let signing = rig.signature.sign(SignFieldInput::new(field(2), mark()), options);
    rt::run_until_stalled();
    assert!(rig.logged(from).contains(&"signatures.prepare".to_string()));
    signal.abort(Error::new("stop"));
    let prepared = case("sign-one-shot")["engine"]["documents"]["a"]["responses"]
        .as_array()
        .expect("responses")
        .iter()
        .find(|r| r["path"] == "signatures.prepare")
        .expect("a prepare answer")["value"]
        .clone();
    assert!(rig.fake.settle("prep", Ok(prepared)));
    let error = failure(&signing);
    assert!(error.is_plugin_error(Some(code::OPERATION_CANCELLED)), "{error:?}");
    let calls = rig.logged(from);
    assert!(calls.contains(&"signatures.cancel".to_string()), "given up: {calls:?}");
    assert!(!calls.contains(&"signatures.complete".to_string()), "nothing sealed: {calls:?}");
    assert!(!signed.get(), "the key signs nothing");
    assert!(!rig.signature.is_busy());
}

#[test]
fn a_fill_cancelled_while_its_mark_is_read_stages_nothing() {
    // #1187: `setAppearance` asks the signal once the mark's bytes are read,
    // before it stages the change (`write/fill.ts`).
    let rig = Rig::open(SignatureConfig::default(), engine_of("the-sign-here-target"));
    let signal = AbortSignal::new();
    let from = rig.mark();
    let options = OperationOptions { signal: Some(signal.clone()) };
    let filling = rig.signature.fill_field(field(2), mark(), options);
    signal.abort(Error::new("stop"));
    let error = failure(&filling);
    assert!(error.is_plugin_error(Some(code::OPERATION_CANCELLED)), "{error:?}");
    assert_eq!(error.message, "cancelled");
    assert!(!rig.logged(from).contains(&"apply".to_string()), "nothing staged");
    assert!(!rig.signature.is_busy());
}

#[test]
fn finish_with_a_signal_that_already_fired_leaves_everything_as_it_was() {
    let config = SignatureConfig { signing_key: Some(Some(cms_key(|| {}))), ..Default::default() };
    let rig = Rig::open(config, engine_of("sign-one-shot"));
    let signal = AbortSignal::new();
    signal.abort(Error::new("stop"));
    let from = rig.mark();
    let options = SignatureFinishOptions { signal: Some(signal), ..Default::default() };
    let error = failure(&rig.signature.finish(options));
    assert!(error.is_plugin_error(Some(code::OPERATION_CANCELLED)), "{error:?}");
    assert!(rig.logged(from).is_empty());
    assert!(!rig.signature.is_busy());
}

fn prepared_event(signing_id: &str) -> Value {
    json!({
        "type": "signatures.prepared",
        "signingId": signing_id,
        "field": field(2),
        "origin": { "kind": "local", "sessionId": "s1",
            "subject": null, "at": "1970-01-01T00:00:00.000Z", "serverSequence": null },
    })
}

#[test]
fn a_parked_signing_the_engine_disowns_is_reloaded_away() {
    let mut engine = engine_of("a-parked-signing-from-elsewhere");
    engine["documents"]["a"]["responses"]
        .as_array_mut()
        .expect("responses")
        .insert(0, json!({ "path": "signatures.cancel", "value": { "status": "unknown" } }));
    let rig = Rig::open(SignatureConfig::default(), engine);
    let signature = &rig.signature;
    rig.emit(&prepared_event("remote-1"));
    assert_eq!(signature.get_pending().map(|p| p.signing_id).as_deref(), Some("remote-1"));
    let from = rig.mark();
    settle(&signature.cancel_pending(OperationOptions::default())).expect("cancel");
    // No event will clear it: the mirror reads the signatures again, and the
    // reload drops the signing the engine disowned (then, Sig1 being signed,
    // judges the snapshot it loaded).
    assert_eq!(rig.logged(from)[..2], ["signatures.cancel", "signatures.list"]);
    assert_eq!(signature.get_pending(), None);
}

#[test]
fn a_cancellation_clears_the_parked_signing_whatever_its_id() {
    // `foldSignatureEvent` clears `pending` on any `signatures.cancelled`,
    // without comparing `signingId` (model.ts:145-146): the Rust fold does
    // the same, as the TypeScript is the oracle.
    let rig = Rig::open(SignatureConfig::default(), engine_of("document-events"));
    let signature = &rig.signature;
    rig.emit(&prepared_event("s-1"));
    assert!(signature.get_pending().is_some());
    let mut cancelled = prepared_event("s-2");
    cancelled["type"] = json!("signatures.cancelled");
    rig.emit(&cancelled);
    assert_eq!(signature.get_pending(), None);
}

#[test]
fn revision_reads_need_doc_download() {
    let mut engine = engine_of("revisions-and-analysis");
    engine["documents"]["a"]["security"] = json!({ "allows": ["doc.sign", "doc.forms.fill"] });
    let rig = Rig::open(SignatureConfig::default(), engine);
    let signature = &rig.signature;
    assert!(!signature.can_read_revision());
    let from = rig.mark();
    let error = failure(
        &signature.read_revision(json!({ "revisionIndex": 0 }), OperationOptions::default()),
    );
    assert!(error.is_plugin_error(Some(code::PERMISSION_DENIED)), "{error:?}");
    assert!(rig.logged(from).is_empty());
}

#[test]
fn signer_rows_split_each_signatures_library_by_role() {
    use epdf_plugin_stamp::{StampAsset, StampLibrary};
    let library = |id: &str, kind: &str| {
        serde_json::from_value::<StampLibrary>(
            json!({ "id": id, "name": id.to_uppercase(), "kind": kind, "assetIds": [] }),
        )
        .expect("library")
    };
    let asset = |library: &str, name: &str| {
        serde_json::from_value::<StampAsset>(json!({
            "id": format!("{library}:{name}"),
            "libraryId": library,
            "kind": "stamp",
            "name": name,
            "label": name,
            "size": { "width": 10, "height": 5 },
            "page": { "kind": "objectNumber", "objectNumber": 1 },
        }))
        .expect("asset")
    };
    let libraries =
        vec![library("a", "signatures"), library("b", "stamps"), library("c", "signatures")];
    let assets = vec![
        asset("a", "signature"),
        asset("a", "initials"),
        asset("a", "second"),
        asset("b", "signature"),
    ];
    let rows = signer_rows_of(&libraries, &assets);
    assert_eq!(rows.len(), 2);
    assert_eq!((rows[0].library_id.as_str(), rows[0].name.as_str()), ("a", "A"));
    let names: Vec<&str> = rows[0].signatures.iter().map(|a| a.name.as_str()).collect();
    assert_eq!(names, ["signature", "second"]);
    assert_eq!(rows[0].initials.as_ref().map(|a| a.name.as_str()), Some("initials"));
    assert!(rows[1].signatures.is_empty() && rows[1].initials.is_none());
}

/// M37: the registration's port table keeps only the ports the registered
/// and current settings name, as the TypeScript store holds them; a key a
/// change replaced is released.
#[test]
fn a_replaced_key_is_released_from_the_port_table() {
    let rig = Rig::open(SignatureConfig::default(), engine_of("nothing-signed-reads"));
    let signature = &rig.signature;
    for _ in 0..50 {
        let key = cms_key(|| {});
        signature.update_settings(&SignatureConfig {
            signing_key: Some(Some(key)),
            ..Default::default()
        });
    }
    assert_eq!(signature.retained_ports(), 1, "only the current key");
    let kept = signature.get_settings().signing_key.expect("a key");
    signature.update_settings(&SignatureConfig { signing_key: Some(None), ..Default::default() });
    assert_eq!(signature.retained_ports(), 0);
    signature.update_settings(&SignatureConfig {
        signing_key: Some(Some(kept.clone())),
        ..Default::default()
    });
    assert!(
        signature.get_settings().signing_key.is_some_and(|k| k.same(&kept)),
        "set again, it reads back"
    );
    signature.reset_settings();
    assert!(signature.get_settings().signing_key.is_none());
}

/// M37's count covers both ports: a trust port the settings name is held
/// beside the key.
#[test]
fn the_port_table_counts_the_trust_port_beside_the_key() {
    struct NoAnchors;
    impl epdf_signature_core::trust::TrustPort for NoAnchors {
        fn has_qualification(&self) -> bool {
            false
        }

        fn anchors(&self) -> Promise<Vec<Vec<u8>>> {
            Promise::resolved(Vec::new())
        }
    }
    let rig = Rig::open(SignatureConfig::default(), engine_of("nothing-signed-reads"));
    rig.signature.update_settings(&SignatureConfig {
        signing_key: Some(Some(cms_key(|| {}))),
        trust: Some(Some(Rc::new(NoAnchors))),
        ..Default::default()
    });
    assert_eq!(rig.signature.retained_ports(), 2, "the key and the trust port");
}

/// M37: a reset drops the current key the store no longer holds, as the
/// TypeScript store lets the replaced value go.
#[test]
fn a_reset_releases_the_key_it_replaced() {
    let rig = Rig::open(SignatureConfig::default(), engine_of("nothing-signed-reads"));
    let signature = &rig.signature;
    signature.update_settings(&SignatureConfig {
        signing_key: Some(Some(cms_key(|| {}))),
        ..Default::default()
    });
    assert_eq!(signature.retained_ports(), 1);
    signature.reset_settings();
    assert_eq!(signature.retained_ports(), 0, "nothing registered, nothing kept");
}

/// The adapter prints the memoized reads once per answer: the same text
/// `Rc` until the read answers anew, byte for byte what the answer prints
/// as through a `Value`.
#[test]
fn signature_list_printed_once_per_change() {
    use plugin_conformance::{Harness, Outcome};
    let rig = Rig::open(SignatureConfig::default(), engine_of("reads-over-the-snapshot"));
    let s = &rig.signature;
    let h = Harness::new(vec![Rc::new(Signature)], std::collections::HashMap::new());
    let any: Rc<dyn std::any::Any> = Rc::new(s.clone());
    let printed = |method: &str| match h.call(&any, method, Vec::new()) {
        Outcome::Text(text) => text,
        _ => panic!("{method} answers as printed text"),
    };
    let signatures = s.list_signatures();
    assert!(!signatures.is_empty());
    let reads = [
        ("listSignatures", Value::Array((*signatures).clone()).to_string()),
        ("listUnsignedFields", Value::Array((*s.list_unsigned_fields()).clone()).to_string()),
        ("getSettings", s.settings_json().to_string()),
    ];
    for (method, bytes) in &reads {
        let first = printed(method);
        assert_eq!(&*first, bytes.as_str(), "{method} prints what it answers");
        assert!(Rc::ptr_eq(&first, &printed(method)), "{method} prints once");
    }

    // A settings change is a new answer, printed again.
    let before = printed("getSettings");
    s.update_settings(&SignatureConfig {
        mode: Some(Some(SignatureMode::Visual)),
        ..Default::default()
    });
    let after = printed("getSettings");
    assert!(!Rc::ptr_eq(&before, &after));
    assert_eq!(&*after, s.settings_json().to_string());
}

/// `timestampTrust()`: the `timestampTrust` setting when there is one, else
/// `trust`. A port that stands for no setting (a host's empty slot) is no
/// `timestampTrust`, so `trust` answers.
#[test]
fn timestamp_trust_falls_back_to_trust() {
    struct Anchors(bool);
    impl epdf_signature_core::trust::TrustPort for Anchors {
        fn has_qualification(&self) -> bool {
            false
        }

        fn anchors(&self) -> Promise<Vec<Vec<u8>>> {
            Promise::resolved(Vec::new())
        }

        fn is_set(&self) -> bool {
            self.0
        }
    }
    type Port = Rc<dyn epdf_signature_core::trust::TrustPort>;
    let same = |a: Option<Port>, b: &Port| a.is_some_and(|a| Rc::ptr_eq(&a, b));
    let rig = Rig::open(SignatureConfig::default(), engine_of("nothing-signed-reads"));
    let signature = &rig.signature;
    assert!(signature.timestamp_trust().is_none(), "nothing set, no one may timestamp");

    let trust: Port = Rc::new(Anchors(true));
    signature.update_settings(&SignatureConfig {
        trust: Some(Some(trust.clone())),
        ..Default::default()
    });
    assert!(same(signature.timestamp_trust(), &trust), "trust answers without its own");

    let own: Port = Rc::new(Anchors(true));
    signature.update_settings(&SignatureConfig {
        timestamp_trust: Some(Some(own.clone())),
        ..Default::default()
    });
    assert!(same(signature.timestamp_trust(), &own), "its own setting wins");
    assert!(same(signature.get_settings().trust, &trust), "trust itself is unchanged");

    let empty: Port = Rc::new(Anchors(false));
    signature.update_settings(&SignatureConfig {
        timestamp_trust: Some(Some(empty)),
        ..Default::default()
    });
    assert!(same(signature.timestamp_trust(), &trust), "an empty slot is no setting");

    signature
        .update_settings(&SignatureConfig { timestamp_trust: Some(None), ..Default::default() });
    assert!(same(signature.timestamp_trust(), &trust));
    signature.update_settings(&SignatureConfig { trust: Some(None), ..Default::default() });
    assert!(signature.timestamp_trust().is_none());
}

/// The port table counts the two lookups beside `trust` and `revocation`:
/// a port the settings name under either is held, one named under both is
/// held once, and one no setting names any more is released.
#[test]
fn the_port_table_counts_timestamp_trust_and_validation_lookups() {
    struct NoAnchors;
    impl epdf_signature_core::trust::TrustPort for NoAnchors {
        fn has_qualification(&self) -> bool {
            false
        }

        fn anchors(&self) -> Promise<Vec<Vec<u8>>> {
            Promise::resolved(Vec::new())
        }
    }
    struct NoAnswers;
    impl epdf_signature_core::RevocationSource for NoAnswers {
        fn fetch(&self, _: epdf_signature_core::RevocationRequest) -> Promise<Vec<u8>> {
            Promise::resolved(Vec::new())
        }
    }
    let rig = Rig::open(SignatureConfig::default(), engine_of("nothing-signed-reads"));
    let signature = &rig.signature;
    let source: Rc<dyn epdf_signature_core::RevocationSource> = Rc::new(NoAnswers);
    signature.update_settings(&SignatureConfig {
        timestamp_trust: Some(Some(Rc::new(NoAnchors))),
        validation_revocation: Some(Some(source.clone())),
        ..Default::default()
    });
    assert_eq!(signature.retained_ports(), 2, "the timestamp trust and the lookups");
    assert!(
        signature.get_settings().validation_revocation.is_some_and(|s| Rc::ptr_eq(&s, &source))
    );
    assert!(signature.get_settings().revocation.is_none(), "revocation is its own setting");
    signature.update_settings(&SignatureConfig {
        revocation: Some(Some(source.clone())),
        ..Default::default()
    });
    assert_eq!(signature.retained_ports(), 2, "one source under both names is one port");
    signature.update_settings(&SignatureConfig {
        timestamp_trust: Some(None),
        validation_revocation: Some(None),
        ..Default::default()
    });
    assert_eq!(signature.retained_ports(), 1, "only revocation still names a port");
    signature.reset_settings();
    assert_eq!(signature.retained_ports(), 0);
}

/// `addValidationInfo`'s document timestamp is judged by `timestampTrust()`,
/// as a seal's is (`validation-info.ts:107`), not by `trust`. The fixture's
/// signature carries a timestamp from the same authority, so `trust` must
/// vouch for it for the answers to be added at all; `timestampTrust` then
/// decides the document timestamp on its own: one that vouches is asked
/// and the timestamp installed, one that names only the root refuses it.
#[test]
fn a_document_timestamp_from_add_validation_info_is_judged_by_timestamp_trust() {
    struct Anchors(Vec<Vec<u8>>, Rc<std::cell::Cell<usize>>);
    impl epdf_signature_core::trust::TrustPort for Anchors {
        fn has_qualification(&self) -> bool {
            false
        }

        fn anchors(&self) -> Promise<Vec<Vec<u8>>> {
            self.1.set(self.1.get() + 1);
            Promise::resolved(self.0.clone())
        }
    }
    struct Answers(Vec<u8>);
    impl epdf_signature_core::RevocationSource for Answers {
        fn fetch(&self, _: epdf_signature_core::RevocationRequest) -> Promise<Vec<u8>> {
            Promise::resolved(self.0.clone())
        }
    }
    let bytes = |v: &Value| epdf_kernel::bytes::Bytes::from_json(v).expect("bytes").0;
    // A document timestamp the core's vectors complete with the root and the
    // authority's certificate as anchors, and refuse with the root alone.
    let long_term = load("core/signature-long-term.json")["cases"]
        .as_array()
        .expect("cases")
        .iter()
        .find(|c| c["name"] == "complete-signature")
        .expect("the case")
        .clone();
    let stamped = long_term["steps"]
        .as_array()
        .expect("steps")
        .iter()
        .find(|s| {
            s["args"][1]["prepared"]["subFilter"] == "ETSI.RFC3161"
                && s["args"][1]["timestampTrust"]["anchors"]["resolves"]
                    .as_array()
                    .is_some_and(|a| a.len() == 2)
        })
        .expect("the trusted document timestamp")["args"][1]
        .clone();
    let anchors: Vec<Vec<u8>> = stamped["timestampTrust"]["anchors"]["resolves"]
        .as_array()
        .expect("anchors")
        .iter()
        .map(bytes)
        .collect();
    let token = bytes(&stamped["cms"]);

    let source = case("validation-info-and-a-failed-document-timestamp");
    let ocsp = bytes(&source["plugins"][2]["config"]["revocation"]["answer"]["resolves"]);
    let mut engine = source["engine"].clone();
    let responses = engine["documents"]["a"]["responses"].as_array_mut().expect("responses");
    for response in responses.iter_mut() {
        if response["path"] == "signatures.prepare" {
            response["value"] = stamped["prepared"].clone();
        }
    }
    responses.push(json!({
        "path": "signatures.complete",
        "value": { "status": "completed", "signature": { "index": 1, "fieldName": "Stamp1" } },
    }));

    // `trust` vouches for the authority in both runs; only the
    // `timestampTrust` port differs.
    let run = |stamp_anchors: Vec<Vec<u8>>| {
        let asked = Rc::new(std::cell::Cell::new(0));
        let token = token.clone();
        let authority = CmsSigner {
            sign: Rc::new(move |_: CmsSignRequest| Promise::resolved(token.clone())),
            hash: None,
            max_cms_bytes: None,
            claimed_attributes: Vec::new(),
        };
        let unseen = Rc::new(std::cell::Cell::new(0));
        let config = SignatureConfig {
            trust: Some(Some(Rc::new(Anchors(anchors.clone(), unseen)))),
            timestamp_trust: Some(Some(Rc::new(Anchors(stamp_anchors, asked.clone())))),
            revocation: Some(Some(Rc::new(Answers(ocsp.clone())))),
            timestamp_authority: Some(Some(authority)),
            document_timestamp: Some(true),
            ..Default::default()
        };
        // The vector's clock, at which the certificates' dates hold.
        let at = source["steps"][1]["ms"].as_f64().expect("the advance");
        let rig = Rig::open_at(config, engine.clone(), at);
        let mark = rig.mark();
        let field = json!({ "kind": "fqn", "name": "Sig1" });
        let added = settle(&rig.signature.add_validation_info(Some(field), Default::default()));
        (added, asked.get(), rig.logged(mark))
    };

    let (added, asked, logged) = run(anchors.clone());
    let added = added.expect("the timestamp is installed");
    assert_ne!(added["documentTimestamp"], Value::Null, "{added}");
    assert!(logged.iter().any(|p| p == "signatures.complete"), "{logged:?}");
    assert!(asked > 0, "timestampTrust judged the document timestamp");

    let (refused, asked, logged) = run(vec![anchors[0].clone()]);
    let error = refused.expect_err("timestampTrust doesn't vouch for the authority");
    assert!(error.message.contains("isn't trusted"), "{error:?}");
    assert!(asked > 0);
    assert!(!logged.iter().any(|p| p == "signatures.complete"), "{logged:?}");
}

/// A signature already invalid in the loaded file draws no warning, neither
/// at its first verdict, which already counts an unsaved edit, nor after an
/// edit the signature forbids: the file was invalid before it. The
/// TypeScript changes a signed byte of a real file; here the validator is
/// replaced and answers what the real one does for that file.
// ts: packages/plugin/signature/test/signature.test.ts:2113
#[test]
fn does_not_warn_about_a_signature_that_is_invalid_in_the_loaded_file() {
    use std::cell::{Cell, RefCell};
    let verdict = |modifications: &str| {
        json!([{
            "summary": "invalid",
            "persistedSummary": "invalid",
            "invalidationPredicted": false,
            "shownSummary": "invalid",
            "integrity": "invalid",
            "signature": { "index": 0, "revisionIndex": 1, "field": field(1) },
            "modifications": { "verdict": modifications, "basis": "working-copy", "detail": null },
        }])
    };
    let answer = Rc::new(RefCell::new(verdict("permitted")));
    let answering = answer.clone();
    replace_validator(Some(Rc::new(move |_, _| Promise::resolved(answering.borrow().clone()))));

    let rig =
        Rig::open(SignatureConfig::default(), engine_of("validate-and-the-invalidation-edge"));
    let signature = &rig.signature;
    let warnings = Rc::new(Cell::new(0));
    let warned = warnings.clone();
    let _ = signature.on_invalidation_predicted(move |_| {
        warned.set(warned.get() + 1);
        Ok(())
    });
    settle(&signature.validate(Default::default())).expect("validated");
    let judged = signature.list_verdicts().expect("verdicts");
    assert_eq!(judged[0]["summary"], "invalid");
    assert_eq!(judged[0]["persistedSummary"], "invalid");
    assert_eq!(judged[0]["invalidationPredicted"], false);
    assert_eq!(judged[0]["modifications"]["verdict"], "permitted");

    // Nor does an edit the signature forbids: the file was invalid before it.
    *answer.borrow_mut() = verdict("forbidden");
    rig.emit(&json!({ "type": "annotations.created", "pageIndex": 0 }));
    rt::advance(700.0);
    rt::run_until_stalled();
    let judged = signature.list_verdicts().expect("verdicts");
    assert_eq!(judged[0]["summary"], "invalid");
    assert_eq!(judged[0]["invalidationPredicted"], false);
    assert_eq!(judged[0]["modifications"]["verdict"], "forbidden");
    assert_eq!(warnings.get(), 0);
    replace_validator(None);
}

// ── reveal ────────────────────────────────────────────────────────────────────

/// The vector's document: `Sig1`'s box is on page 2, `Sig2`'s has no size, and `Sig4` has none.
/// Here `Sig1` also shows on page 1, and page 2 is turned by `rotation`.
fn reveal_engine(rotation: u32) -> Value {
    let mut engine = load("plugins/signature-reveal.json")["cases"][0]["engine"].clone();
    let document = &mut engine["documents"]["a"];
    document["pages"][1]["rotation"] = json!(rotation);
    let page = json!({ "kind": "objectNumber", "objectNumber": 1 });
    let second = json!({ "kind": "objectNumber", "page": page, "objectNumber": 105 });
    for response in document["responses"].as_array_mut().expect("responses") {
        if response["path"] != "forms.list" {
            continue;
        }
        let forms = &mut response["value"];
        let mut row = forms["widgets"][0].clone();
        (row["ref"], row["page"]) = (second.clone(), page.clone());
        row["rect"] = json!({ "x": 10, "y": 20, "width": 160, "height": 24 });
        forms["widgets"].as_array_mut().expect("widgets").push(row);
        let widget = json!({ "ref": second, "objectNumber": 105, "page": page });
        forms["fields"][0]["widgets"].as_array_mut().expect("widgets").push(widget);
    }
    engine
}

struct Revealing {
    _kernel: Kernel,
    signature: SignatureCapability,
    stage: StageCapability,
}

fn revealing(rotation: u32) -> Revealing {
    let rig = before_the_layout(rotation);
    rig.lay_out();
    rig
}

impl Revealing {
    /// What the view does once it knows its size.
    fn lay_out(&self) {
        let size = json!({ "width": 300, "height": 200 });
        let size = serde_json::from_value(size).expect("a size");
        self.stage.set_viewport_size(size).expect("a viewport");
        rt::run_until_stalled();
    }
}

/// [`revealing`] for a view that hasn't said its size yet.
fn before_the_layout(rotation: u32) -> Revealing {
    rt::reset();
    let mut options = StagePluginOptions::default();
    options.config.settings.view_units_per_point = Some(1.0);
    options.config.settings.scroll_behavior = Some(ScrollBehaviorKind::Instant);
    let mut plugins = plugins(SignatureConfig::default());
    plugins.push(stage_plugin(options));
    let engine = Rc::new(AsEngine(FakeEngine::new(reveal_engine(rotation))));
    let clock = Rc::new(scenario::ScenarioClock { frames: true });
    let kernel =
        Kernel::new_with_clock(engine, plugins, KernelOptions::default(), clock).expect("kernel");
    settle(&kernel.start()).expect("start");
    let input = json!({ "kind": "bytes", "id": "a", "bytes": { "$bytes": "" } });
    settle(&kernel.documents().open(OpenSource::Input(input), OpenOptions::default()))
        .expect("open");
    let signature = kernel.capability(&SIGNATURE, Some("a")).expect("signature");
    let stage = kernel.capability(&STAGE, Some("a")).expect("stage");
    Revealing { _kernel: kernel, signature, stage }
}

/// A box on a page as a widget's ref names it.
fn widget(page: u32, n: u32) -> Value {
    let page = json!({ "kind": "objectNumber", "objectNumber": page });
    json!({ "ref": { "kind": "objectNumber", "page": page, "objectNumber": n },
            "objectNumber": n, "page": page })
}

// ts: packages/plugin/signature/test/reveal.integration.test.ts:78
#[test]
fn takes_the_stage_to_the_fields_box_named_by_its_name_its_ref_or_its_box() {
    for rotation in [0, 90, 180, 270] {
        let rig = revealing(rotation);
        let (signature, stage) = (&rig.signature, &rig.stage);
        // The field shows twice: however it is named, the box that goes is its signature's.
        let named =
            [json!({ "kind": "fqn", "name": "Sig1" }), field(1), widget(2, 101), widget(1, 105)];
        for field in named {
            stage.go_to_page(0, None);
            rt::advance(1000.0);
            let away = stage.get_camera();
            signature.reveal(&field);
            // Smooth, whatever the stage's own scroll behavior is.
            assert!(stage.is_moving(), "{rotation} {field}");
            rt::advance(1000.0);
            assert!(!stage.is_moving() && stage.get_camera() != away, "{rotation} {field}");
            let (page, arrived) = (PageRef::new(2), stage.get_camera());
            let options: RevealOptions = serde_json::from_value(json!({
                "rect": { "x": 100, "y": 168, "width": 160, "height": 24 },
                "align": { "x": "center", "y": 0.35 },
            }))
            .expect("options");
            assert!(stage.is_in_view(page, options.rect.expect("a rect")), "{rotation} {field}");
            stage.reveal(page, Some(options));
            rt::advance(1000.0);
            assert_eq!(stage.get_camera(), arrived, "{rotation} {field}");
        }
    }
}

/// A field asked for before the view has a size: the view opens on it.
#[test]
fn a_field_asked_for_before_the_first_layout_is_where_the_view_opens() {
    let there = revealing(0);
    there.signature.reveal(&field(1));
    rt::advance(1000.0);
    let there = there.stage.get_camera();

    let first = revealing(0).stage.get_camera();
    let rig = before_the_layout(0);
    rig.signature.reveal(&field(1));
    rt::run_until_stalled();
    rig.lay_out();
    rt::advance(1000.0);
    assert_eq!(rig.stage.get_camera(), there);
    assert_ne!(there, first);
}

// ts: packages/plugin/signature/test/reveal.integration.test.ts:97
#[test]
fn leaves_the_stage_alone_for_a_field_that_shows_nowhere_and_for_none() {
    let rig = revealing(0);
    let camera = rig.stage.get_camera();
    for shows_nowhere in [field(2), field(4), json!({ "kind": "fqn", "name": "no such field" })] {
        rig.signature.reveal(&shows_nowhere);
        assert!(!rig.stage.is_moving(), "{shows_nowhere}");
    }
    assert!(rig.signature.get_signature(&field(2)).is_some());
    assert_eq!(rig.stage.get_camera(), camera);
}

// ts: packages/plugin/signature/test/reveal.integration.test.ts:108
#[test]
fn does_nothing_without_the_stage_plugin() {
    let rig = Rig::open(SignatureConfig::default(), reveal_engine(0));
    assert!(rig.signature.get_signature(&field(1)).is_some());
    rig.signature.reveal(&field(1));
}
