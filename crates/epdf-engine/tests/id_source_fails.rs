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

fn square(page: &Value) -> Value {
    json!({ "kind": "annotations.create", "docId": "d", "page": page,
            "draft": { "subtype": "square",
                       "box": { "x": 10.0, "y": 10.0, "width": 40.0, "height": 40.0 } } })
}

fn listed(host: &mut Host, page: &Value) -> usize {
    let list = call(host, json!({ "kind": "annotations.list", "docId": "d", "pages": [page] }));
    list["annotations"].as_array().map_or(0, Vec::len)
}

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
