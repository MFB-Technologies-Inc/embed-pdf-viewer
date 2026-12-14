//! `annotation-import.test.ts`'s "one create" cases (upstream `5c27704b47`),
//! whose `annotations.create` requests carry the `authority` #1239 made
//! required in place of the optional `actor`
//! (`AnnotationsCreateWorkerRequest`, `worker-protocol.ts:550-551`): the
//! creator's identity and grants, which also decide whether a popup may
//! change its note's `/Open`.
//!
//! As in `annotation_transfer.rs`, the halves that make a PDFium call fail
//! through a `Proxy` over the runtime's functions are not ported: the Rust
//! binding has no seam to fail a call from a test, and the rollback they pin
//! is the change transaction's, which `document_apply.rs` covers. What
//! follows each failure, a create that holds, is here.

use epdf_engine::host::Host;
use serde_json::{Value, json};

const HELLO_WORLD: &str = "packages/engine/main/test/fixtures/hello_world.pdf";
/// `fixtures.weak`: a note written inline in its page's `/Annots`.
const WEAK: &str = "examples/engine-runtime-demo/public/annotations.pdf";

/// What `LocalPageAnnotationsService` sends for a session opened with no
/// identity and no scope: `{ identity: {}, grants: null }`.
fn anyone() -> Value {
    json!({ "identity": {}, "grants": null })
}

/// `permissionFlags` of a file that forbids nothing.
fn all_allowed() -> Value {
    json!({ "print": true, "modifyContents": true, "copy": true, "modifyAnnotations": true,
        "fillForms": true, "copyForAccessibility": true, "assemble": true,
        "printHighQuality": true })
}

fn page_box(x: f64, y: f64, width: f64, height: f64) -> Value {
    json!({ "x": x, "y": y, "width": width, "height": height })
}

fn icon_rect(x: f64, y: f64) -> Value {
    page_box(x, y, 20.0, 20.0)
}

/// `openWorker`: the document `relative` as `d`.
fn open(relative: &str) -> Host {
    let mut host = Host::new();
    let response = host.call_filled(
        &json!({ "kind": "open.fatMem", "docId": "d" }).to_string(),
        vec![test_support::fixture(relative)],
    );
    let envelope: Value = serde_json::from_str(&response.json).unwrap();
    assert!(envelope.get("error").is_none(), "{envelope}");
    host
}

/// `worker.send`: the request as the client sends it, its `authority`
/// included, the rest of its envelope filled in.
fn send(host: &mut Host, mut request: Value) -> (Result<Value, Value>, Vec<Vec<u8>>) {
    request["docId"] = json!("d");
    let response = host.call_filled(&request.to_string(), Vec::new());
    let mut envelope: Value = serde_json::from_str(&response.json).unwrap();
    let answer = match envelope.get_mut("error") {
        Some(error) => Err(error.take()),
        None => Ok(envelope["result"].take()),
    };
    (answer, response.payloads)
}

fn ok(host: &mut Host, request: Value) -> Value {
    let shown = request.to_string();
    send(host, request).0.unwrap_or_else(|e| panic!("{shown}: {e}"))
}

/// The `annotations.create` of `draft` on `page`, as #1239 sends it.
fn create(page: &Value, draft: Value) -> Value {
    json!({ "kind": "annotations.create", "authority": anyone(), "page": page, "draft": draft })
}

fn first_page(host: &mut Host) -> Value {
    ok(host, json!({ "kind": "pages.list" }))["pages"][0]["ref"].take()
}

/// `withNote`: a note on the first page of `hello_world.pdf`. Upstream opens
/// `fixtures.authoring`, which `annotation-import.test.ts:28` resolves to
/// `fixtures/hello_world.pdf` (other test files give that name another file).
fn with_note() -> (Host, Value, Value) {
    let mut host = open(HELLO_WORLD);
    let page = first_page(&mut host);
    let note = json!({ "subtype": "text", "rect": icon_rect(300.0, 300.0) });
    let created = ok(&mut host, create(&page, note));
    let note = created["result"]["annotation"]["ref"].clone();
    (host, page, note)
}

fn save(host: &mut Host, mode: &str) -> String {
    let (answer, mut payloads) = send(host, json!({ "kind": "document.saveBuffer", "mode": mode }));
    answer.expect("the save");
    String::from_utf8_lossy(&payloads.remove(0)).into_owned()
}

fn loads(host: &Host) -> u64 {
    host.sessions().residency().borrow().counts().loads
}

/// "loads no page, for any kind"
#[test]
fn one_create_loads_no_page_for_any_kind() {
    let (mut host, page, note) = with_note();
    let before = loads(&host);
    let rect = page_box(300.0, 300.0, 20.0, 20.0);
    let box_ = page_box(40.0, 40.0, 100.0, 60.0);
    let quad = json!({ "upperLeft": { "x": 40, "y": 40 }, "upperRight": { "x": 140, "y": 40 },
        "lowerLeft": { "x": 40, "y": 60 }, "lowerRight": { "x": 140, "y": 60 } });
    let vertices = json!([{ "x": 50, "y": 90 }, { "x": 130, "y": 90 }, { "x": 90, "y": 50 }]);
    let drafts = [
        json!({ "subtype": "highlight", "quadPoints": [quad] }),
        json!({ "subtype": "square", "box": box_ }),
        json!({ "subtype": "circle", "box": box_ }),
        json!({ "subtype": "polygon", "rect": box_, "vertices": vertices }),
        json!({ "subtype": "line", "rect": box_,
            "linePoints": { "start": { "x": 50, "y": 90 }, "end": { "x": 130, "y": 50 } } }),
        json!({ "subtype": "ink", "rect": box_, "inkList": [vertices] }),
        json!({ "subtype": "free-text", "box": box_, "intent": "free-text",
            "fontFamily": "helvetica", "fontSize": 12, "textAlign": "left", "contents": "One" }),
        json!({ "subtype": "caret", "box": box_ }),
        json!({ "subtype": "text", "rect": icon_rect(40.0, 40.0) }),
        json!({ "subtype": "redact", "rect": box_, "quadPoints": [quad] }),
        json!({ "subtype": "popup", "rect": rect, "parent": note }),
        json!({ "subtype": "text", "rect": icon_rect(300.0, 300.0), "reply": { "to": note } }),
        json!({ "subtype": "link", "rect": rect,
            "target": { "kind": "goto", "destination": { "kind": "fit", "page": page } } }),
    ];
    assert!(drafts.len() > 10);
    for draft in drafts {
        let subtype = draft["subtype"].clone();
        let (answer, _) = send(&mut host, create(&page, draft));
        assert!(answer.is_ok(), "{subtype}: {answer:?}");
    }
    assert_eq!(loads(&host), before);
    // The count sees a load when one happens: a draw loads the page.
    ok(
        &mut host,
        json!({ "kind": "pages.render", "page": page,
        "options": { "viewport": { "kind": "scale", "scale": 1 } } }),
    );
    assert!(loads(&host) > before);
}

/// "that fails after linking to a note leaves the note as it was": the
/// create that holds finds the note free.
#[test]
fn one_create_that_holds_links_a_popup_to_the_note() {
    let (mut host, page, note) = with_note();
    let rect = page_box(300.0, 300.0, 20.0, 20.0);
    ok(&mut host, create(&page, json!({ "subtype": "popup", "rect": rect, "parent": note })));
    let saved = save(&mut host, "rewrite");
    assert!(
        saved.split("/Popup ").skip(1).any(|rest| {
            let mut words = rest.split_whitespace();
            words.next().is_some_and(|n| n.parse::<u32>().is_ok())
                && words.next() == Some("0")
                && words.next().is_some_and(|r| r.starts_with('R'))
        }),
        "no /Popup N 0 R in the saved file"
    );
}

/// "a reply to an inline note that fails leaves the note inline": a reply
/// that holds links to the note under the name it had.
#[test]
fn a_reply_to_an_inline_note_links_to_it_under_the_name_it_had() {
    let mut host = open(WEAK);
    let list = ok(&mut host, json!({ "kind": "annotations.list" }));
    let weak = list["annotations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["ref"]["kind"] == "baseIndex" && a["subtype"] != "popup")
        .expect("an inline note")["ref"]
        .clone();
    let reply =
        json!({ "subtype": "text", "rect": icon_rect(10.0, 30.0), "reply": { "to": weak } });
    let held = ok(&mut host, create(&weak["page"], reply));
    let result = &held["result"];
    assert_eq!(result["meta"]["changedRefs"].as_array().unwrap().len(), 1, "{result}");
    assert_eq!(result["annotation"]["reply"]["to"], weak, "{result}");
}

/// The request names its `authority`: one without is malformed, as for
/// every kind that takes one.
#[test]
fn a_create_without_an_authority_is_refused_as_malformed() {
    let mut host = open(HELLO_WORLD);
    let page = first_page(&mut host);
    let request = json!({ "kind": "annotations.create", "docId": "d", "jobId": 9,
        "effect": "write", "opId": "no-authority", "page": page,
        "draft": { "subtype": "text", "rect": icon_rect(40.0, 40.0) } });
    let response = host.call(&request.to_string(), Vec::new());
    let envelope: Value = serde_json::from_str(&response.json).unwrap();
    assert_eq!(envelope["error"]["code"], "WireFormat", "{envelope}");
}

/// The create is checked against the grants its authority carries, and
/// stamped with its identity.
#[test]
fn a_create_is_checked_against_its_authoritys_grants_and_stamped_with_its_identity() {
    let mut host = open(HELLO_WORLD);
    let page = first_page(&mut host);
    let draft = json!({ "subtype": "square", "box": page_box(40.0, 40.0, 100.0, 60.0) });
    let reader = json!({ "identity": { "userId": "bob", "displayName": "Bob" },
        "grants": { "scope": ["doc.open", "doc.annotate.read"], "permissionFlags": all_allowed() } });
    let request = json!({ "kind": "annotations.create", "authority": reader, "page": page,
        "draft": draft });
    let (refused, _) = send(&mut host, request);
    let error = refused.expect_err("a reader may not create");
    assert_eq!(error["code"], "Forbidden", "{error}");

    let writer = json!({ "identity": { "userId": "ann", "displayName": "Ann", "groupId": "ops" },
        "grants": null });
    let request = json!({ "kind": "annotations.create", "authority": writer, "page": page,
        "draft": draft });
    let created = ok(&mut host, request);
    let annotation = &created["result"]["annotation"];
    assert_eq!(annotation["author"], "Ann", "{annotation}");
    assert_eq!(annotation["userId"], "ann", "{annotation}");
    assert_eq!(annotation["groupId"], "ops", "{annotation}");
}
