//! A host whose id source fails: the call that wanted a fresh id answers
//! the source's error, as TypeScript's `generateUuidV7` throws a catchable
//! error where `crypto.getRandomValues` fails, and the host serves the next
//! call. Before, `SystemIdSource` panicked (`getrandom::fill(..).expect(..)`).

mod common;

use std::cell::Cell;
use std::rc::Rc;

use common::{call, call_err, open_fixture, page_ref};
use epdf_engine::error::{EngineError, EngineErrorCode};
use epdf_engine::host::Host;
use epdf_engine::ids::{IdSource, SeededIdSource};
use serde_json::{Value, json};

/// A document with annotations of every kind, to create one in.
const RICH: &str = "tooling/engine-conformance/fixtures/annotation_kinds.pdf";

/// A seeded source that fails while `failing` is set.
#[derive(Debug)]
struct Switchable {
    failing: Rc<Cell<bool>>,
    seeded: SeededIdSource,
}

impl IdSource for Switchable {
    fn fill_random(&self, bytes: &mut [u8; 16]) -> Result<(), EngineError> {
        if self.failing.get() {
            return Err(EngineError::with_message(
                EngineErrorCode::Unknown,
                "the test's id source has no entropy",
            ));
        }
        self.seeded.fill_random(bytes)
    }
}

/// An `annotations.create` of a square on `page`, with no name, so the
/// create draws one.
fn square(page: &Value) -> Value {
    json!({ "kind": "annotations.create", "docId": "d", "page": page,
            "draft": { "subtype": "square",
                       "box": { "x": 10.0, "y": 10.0, "width": 40.0, "height": 40.0 } } })
}

/// How many annotations `page` holds.
fn listed(host: &mut Host, page: &Value) -> usize {
    let list = call(host, json!({ "kind": "annotations.list", "docId": "d", "pages": [page] }));
    list["annotations"].as_array().map_or(0, Vec::len)
}

/// A create whose name cannot be drawn answers the source's error and
/// writes nothing; once the source draws again, the same create lands.
#[test]
fn a_failing_id_source_fails_the_call_and_the_host_goes_on() {
    let failing = Rc::new(Cell::new(false));
    let mut host = Host::new().with_determinism(
        Box::new(epdf_engine::clock::SystemClock),
        Box::new(Switchable { failing: failing.clone(), seeded: SeededIdSource::new(3) }),
    );
    let (_, pon) = open_fixture(&mut host, RICH);
    let page = page_ref(pon);
    let before = listed(&mut host, &page);

    failing.set(true);
    // A create left without a name draws a fresh UUIDv7 for its `/NM`.
    let error = call_err(&mut host, square(&page));
    assert_eq!(error["code"], json!("Unknown"), "{error}");
    assert!(
        error["message"]
            .as_str()
            .is_some_and(|m| m.contains("the test's id source has no entropy")),
        "{error}"
    );
    // Nothing was written, and what needs no fresh id still answers.
    assert_eq!(listed(&mut host, &page), before);

    failing.set(false);
    let created = call(&mut host, square(&page));
    assert_eq!(created["event"]["type"], json!("annotations.created"), "{created}");
    assert_eq!(listed(&mut host, &page), before + 1);
}

/// A document with one unsigned signature field (object 6).
const SIGNING: &str = "packages/engine/main/test/fixtures/unsigned_sigfield.pdf";

/// A seeded source that answers `left` more draws, when set, then fails.
#[derive(Debug)]
struct Budgeted {
    left: Rc<Cell<Option<u32>>>,
    seeded: SeededIdSource,
}

impl IdSource for Budgeted {
    fn fill_random(&self, bytes: &mut [u8; 16]) -> Result<(), EngineError> {
        match self.left.get() {
            Some(0) => {
                return Err(EngineError::with_message(
                    EngineErrorCode::Unknown,
                    "the test's id source has no entropy",
                ));
            }
            Some(n) => self.left.set(Some(n - 1)),
            None => {}
        }
        self.seeded.fill_random(bytes)
    }
}

/// A prepare or cancel whose notice `opId` cannot be drawn changes nothing,
/// as TypeScript's `LocalDocumentSignaturesService` mints the `opId` before
/// it sends either call (`packages/engine/main/src/document/LocalDocumentSignaturesService.ts`).
/// Before, the host drew it after the work: the prepare parked its candidate
/// and the cancel discarded it, then the call failed.
#[test]
fn a_signing_whose_notice_id_cannot_be_drawn_changes_nothing() {
    let left = Rc::new(Cell::new(None));
    let mut host = Host::new().with_determinism(
        Box::new(epdf_engine::clock::SystemClock),
        Box::new(Budgeted { left: left.clone(), seeded: SeededIdSource::new(5) }),
    );
    let (doc, _) = open_fixture(&mut host, SIGNING);
    let field = call(&mut host, json!({ "kind": "signatures.list", "docId": doc }))["snapshot"]
        ["signatures"][0]["field"]
        .clone();
    let prepare =
        json!({ "kind": "signatures.prepare", "docId": doc, "input": { "field": field } });

    // One draw, then none: the prepare needs two (its `signingId`, its notice).
    left.set(Some(1));
    let error = call_err(&mut host, prepare.clone());
    assert_eq!(error["code"], json!("Unknown"), "{error}");
    left.set(None);
    // Nothing was parked: the next prepare is not refused as pending.
    let prepared = call(&mut host, prepare);
    let signing_id = prepared["result"]["signingId"].clone();
    assert!(signing_id.is_string(), "{prepared}");

    let cancel = json!({ "kind": "signatures.cancel", "docId": doc, "signingId": signing_id });
    left.set(Some(0));
    let error = call_err(&mut host, cancel.clone());
    assert_eq!(error["code"], json!("Unknown"), "{error}");
    left.set(None);
    // The candidate is still parked: the next cancel discards it.
    let cancelled = call(&mut host, cancel);
    assert_eq!(cancelled["result"]["status"], json!("cancelled"), "{cancelled}");
}

/// A prepare or cancel the gate refuses draws no id, as TypeScript's
/// `LocalDocumentSignaturesService` gates before it mints the `opId`: with
/// one draw left, the refusal leaves it; with none, the refusal is still
/// the answer, not the source's error.
#[test]
fn a_refused_signing_draws_no_id() {
    let left = Rc::new(Cell::new(None));
    let mut host = Host::new().with_determinism(
        Box::new(epdf_engine::clock::SystemClock),
        Box::new(Budgeted { left: left.clone(), seeded: SeededIdSource::new(7) }),
    );
    // A document whose handle may open it and nothing more, and one whose
    // handle may sign but not certify.
    open_scoped(&mut host, "ro", json!(["doc.open"]));
    open_scoped(&mut host, "signer", json!(["doc.open", "doc.sign"]));
    let field = json!({ "kind": "objectNumber", "objectNumber": 6 });
    let mut refused = Vec::new();
    for doc in ["closed", "ro"] {
        refused.push(
            json!({ "kind": "signatures.prepare", "docId": doc, "input": { "field": field } }),
        );
        refused.push(json!({ "kind": "signatures.prepare", "docId": doc, "input": {} }));
        refused.push(json!({ "kind": "signatures.cancel", "docId": doc, "signingId": "s" }));
    }
    refused.push(json!({ "kind": "signatures.prepare", "docId": "signer",
                         "input": { "field": field, "certify": { "permission": 2 } } }));
    for request in refused {
        left.set(Some(1));
        let refusal = call_err(&mut host, request.clone());
        assert_ne!(refusal["code"], json!("Unknown"), "{request}: {refusal}");
        if request["docId"] == "closed" {
            assert_eq!(refusal["code"], json!("DocNotOpen"), "{request}: {refusal}");
        }
        if request["docId"] == "signer" {
            assert!(refusal.to_string().contains("doc.sign.certify"), "{request}: {refusal}");
        }
        assert_eq!(left.get(), Some(1), "{request} drew an id");
        left.set(Some(0));
        let error = call_err(&mut host, request.clone());
        assert_eq!(error, refusal, "{request}");
    }
}

/// Open the signing fixture as `doc` with the handle's `scope`.
fn open_scoped(host: &mut Host, doc: &str, scope: Value) {
    let opened = host.call_filled(
        &json!({ "kind": "open.fatMem", "jobId": 1, "docId": doc, "effect": "open",
                 "scope": scope })
        .to_string(),
        vec![test_support::fixture(SIGNING)],
    );
    let opened: Value = serde_json::from_str(&opened.json).unwrap();
    assert!(opened.get("error").is_none(), "{opened}");
}

/// A malformed prepare or cancel the gate lets through draws its `opId`
/// before the request is read, as TypeScript's main thread mints it before
/// the worker parses the request: with one draw left, the call fails on the
/// request and the draw is spent; with none, it fails with the source's
/// error.
#[test]
fn a_malformed_signing_the_gate_lets_through_draws_its_id_first() {
    let left = Rc::new(Cell::new(None));
    let mut host = Host::new().with_determinism(
        Box::new(epdf_engine::clock::SystemClock),
        Box::new(Budgeted { left: left.clone(), seeded: SeededIdSource::new(9) }),
    );
    let (doc, _) = open_fixture(&mut host, SIGNING);
    let malformed = [
        json!({ "kind": "signatures.prepare", "docId": doc, "input": { "field": 42 } }),
        json!({ "kind": "signatures.cancel", "docId": doc, "signingId": 42 }),
    ];
    for request in malformed {
        left.set(Some(1));
        let error = call_err(&mut host, request.clone());
        assert_ne!(error["code"], json!("Unknown"), "{request}: {error}");
        assert_eq!(left.get(), Some(0), "{request} drew no id");
        let error = call_err(&mut host, request.clone());
        assert_eq!(error["code"], json!("Unknown"), "{request}: {error}");
        assert!(
            error["message"]
                .as_str()
                .is_some_and(|m| m.contains("the test's id source has no entropy")),
            "{request}: {error}"
        );
    }
}

/// A prepare with no `input` is refused before the gate and the draw, as
/// TypeScript's `prepare` throws reading `input.field` before it mints.
#[test]
fn a_prepare_without_input_draws_no_id() {
    let left = Rc::new(Cell::new(None));
    let mut host = Host::new().with_determinism(
        Box::new(epdf_engine::clock::SystemClock),
        Box::new(Budgeted { left: left.clone(), seeded: SeededIdSource::new(11) }),
    );
    let (doc, _) = open_fixture(&mut host, SIGNING);
    for request in [
        json!({ "kind": "signatures.prepare", "docId": doc }),
        json!({ "kind": "signatures.prepare", "docId": doc, "input": null }),
    ] {
        left.set(Some(1));
        let error = call_err(&mut host, request.clone());
        assert_eq!(error["code"], json!("WireFormat"), "{request}: {error}");
        assert_eq!(left.get(), Some(1), "{request} drew an id");
    }
}

/// The caller's `opId` names the notice and nothing is drawn for it, as
/// `opIdFor(options)` takes the caller's; one that is not an `opId` is
/// refused once the gate let the call through, before the work.
#[test]
fn a_signing_with_the_callers_op_id_draws_none_for_it() {
    let left = Rc::new(Cell::new(None));
    let mut host = Host::new().with_determinism(
        Box::new(epdf_engine::clock::SystemClock),
        Box::new(Budgeted { left: left.clone(), seeded: SeededIdSource::new(13) }),
    );
    let (doc, _) = open_fixture(&mut host, SIGNING);
    let field = json!({ "kind": "objectNumber", "objectNumber": 6 });
    let send = |host: &mut Host, request: Value| -> Value {
        let response = host.call_filled(&request.to_string(), Vec::new());
        serde_json::from_str(&response.json).unwrap()
    };

    // An `opId` that is not one: refused, nothing drawn, nothing parked.
    left.set(Some(0));
    let refused = send(
        &mut host,
        json!({ "kind": "signatures.prepare", "jobId": 2, "docId": doc,
        "opId": "", "input": { "field": field } }),
    );
    assert_eq!(refused["error"]["code"], json!("InvalidArg"), "{refused}");

    // The prepare draws its `signingId` only.
    left.set(Some(1));
    let prepared = send(
        &mut host,
        json!({ "kind": "signatures.prepare", "jobId": 3, "docId": doc,
        "opId": "op-prepare", "input": { "field": field } }),
    );
    assert!(prepared.get("error").is_none(), "{prepared}");
    assert_eq!(left.get(), Some(0));
    assert_eq!(prepared["event"]["origin"]["transaction"]["id"], json!("op-prepare"), "{prepared}");
    let signing_id = prepared["result"]["result"]["signingId"].clone();

    // The cancel draws nothing.
    let cancelled = send(
        &mut host,
        json!({ "kind": "signatures.cancel", "jobId": 4, "docId": doc,
        "opId": "op-cancel", "signingId": signing_id }),
    );
    assert!(cancelled.get("error").is_none(), "{cancelled}");
    assert_eq!(cancelled["result"]["result"]["status"], json!("cancelled"), "{cancelled}");
    assert_eq!(
        cancelled["event"]["origin"]["transaction"]["id"],
        json!("op-cancel"),
        "{cancelled}"
    );
}

/// The caller's `opId` is checked where `opIdFor(options)` checks it: after
/// the gate. A refused prepare or cancel answers its refusal whatever
/// `opId` it was given, and draws nothing; one the gate lets through
/// refuses an `opId` that is not one (`InvalidArg`) before the work; a
/// number is its JavaScript string, as `OP_ID.test` reads it; a `null`
/// `opId` is no `opId`, so a fresh one is drawn and names the notice.
#[test]
fn a_callers_op_id_is_checked_after_the_gate() {
    let left = Rc::new(Cell::new(None));
    let mut host = Host::new().with_determinism(
        Box::new(epdf_engine::clock::SystemClock),
        Box::new(Budgeted { left: left.clone(), seeded: SeededIdSource::new(17) }),
    );
    let (doc, _) = open_fixture(&mut host, SIGNING);
    open_scoped(&mut host, "ro", json!(["doc.open"]));
    let field = json!({ "kind": "objectNumber", "objectNumber": 6 });
    let send = |host: &mut Host, mut request: Value| -> Value {
        request["jobId"] = json!(5);
        let response = host.call_filled(&request.to_string(), Vec::new());
        serde_json::from_str(&response.json).unwrap()
    };
    let prepare = |doc: &str, op_id: Value| {
        json!({ "kind": "signatures.prepare", "docId": doc, "opId": op_id,
                "input": { "field": field } })
    };
    let cancel = |doc: &str, op_id: Value| json!({ "kind": "signatures.cancel", "docId": doc, "opId": op_id, "signingId": "s" });

    for op_id in [json!(""), json!({})] {
        for (request, refusal) in [
            (prepare("closed", op_id.clone()), "DocNotOpen"),
            (cancel("closed", op_id.clone()), "DocNotOpen"),
            (prepare("ro", op_id.clone()), "Forbidden"),
            (cancel("ro", op_id.clone()), "Forbidden"),
        ] {
            left.set(Some(1));
            let answer = send(&mut host, request.clone());
            let code = answer["error"]["code"].as_str().unwrap_or_default();
            assert!(
                code == refusal || answer["error"].to_string().contains(refusal),
                "{request}: {answer}"
            );
            assert_eq!(left.get(), Some(1), "{request} drew an id");
        }
        // Let through: the `opId` itself is refused, before the work.
        for request in [prepare(&doc, op_id.clone()), cancel(&doc, op_id.clone())] {
            left.set(Some(1));
            let answer = send(&mut host, request.clone());
            assert_eq!(answer["error"]["code"], json!("InvalidArg"), "{request}: {answer}");
            assert_eq!(left.get(), Some(1), "{request} drew an id");
        }
    }

    // A number passes `OP_ID.test` as `String(42)`, and names the notice.
    left.set(Some(1));
    let prepared = send(&mut host, prepare(&doc, json!(42)));
    assert!(prepared.get("error").is_none(), "{prepared}");
    assert_eq!(left.get(), Some(0), "only the signingId is drawn");
    assert_eq!(prepared["event"]["origin"]["transaction"]["id"], json!("42"), "{prepared}");
    let signing_id = prepared["result"]["result"]["signingId"].clone();
    let mut cancelled = cancel(&doc, json!(43));
    cancelled["signingId"] = signing_id;
    let cancelled = send(&mut host, cancelled);
    assert_eq!(cancelled["event"]["origin"]["transaction"]["id"], json!("43"), "{cancelled}");

    // `null`: a fresh `opId` names the notice, and the `signingId` after it.
    left.set(Some(2));
    let prepared = send(&mut host, prepare(&doc, Value::Null));
    assert!(prepared.get("error").is_none(), "{prepared}");
    assert_eq!(left.get(), Some(0));
    let notice = prepared["event"]["origin"]["transaction"]["id"].as_str().unwrap_or_default();
    assert_eq!(notice.len(), 36, "{prepared}");
    left.set(None);
}

/// A numeric `opId` is the string `OP_ID.test` reads it as: `String(n)`,
/// JavaScript's shortest round-trip digits, plain from 1e-7 to 1e21 and
/// scientific outside it. Every finite number is 1 to 255 visible ASCII
/// characters, so none is refused. `NaN` and the infinities, which
/// TypeScript also lets through, cannot be written in JSON.
#[test]
fn a_numeric_op_id_names_the_notice_as_its_javascript_string() {
    let mut host = Host::new();
    let (doc, _) = open_fixture(&mut host, SIGNING);
    let field = json!({ "kind": "objectNumber", "objectNumber": 6 });
    let send = |host: &mut Host, request: &str| -> Value {
        serde_json::from_str(&host.call_filled(request, Vec::new()).json).unwrap()
    };
    // As JSON text: `serde_json` would print `-0.0` and `1e21` its own way.
    for (number, string) in [
        ("-1", "-1"),
        ("1.5", "1.5"),
        ("-0.0", "0"),
        ("1e21", "1e+21"),
        ("1.5e-7", "1.5e-7"),
        ("0.000001", "0.000001"),
        ("100000000000000000000", "100000000000000000000"),
        ("9007199254740993", "9007199254740992"),
        ("18446744073709551615", "18446744073709552000"),
        ("-9223372036854775808", "-9223372036854776000"),
    ] {
        let prepare = format!(
            r#"{{"kind":"signatures.prepare","jobId":5,"docId":"{doc}","opId":{number},"input":{{"field":{field}}}}}"#
        );
        let prepared = send(&mut host, &prepare);
        assert_eq!(
            prepared["event"]["origin"]["transaction"]["id"],
            json!(string),
            "{number}: {prepared}"
        );
        let signing_id = &prepared["result"]["result"]["signingId"];
        let cancel = format!(
            r#"{{"kind":"signatures.cancel","jobId":6,"docId":"{doc}","opId":{number},"signingId":{signing_id}}}"#
        );
        let cancelled = send(&mut host, &cancel);
        assert_eq!(
            cancelled["event"]["origin"]["transaction"]["id"],
            json!(string),
            "{number}: {cancelled}"
        );
    }
}
