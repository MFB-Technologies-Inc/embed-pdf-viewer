//! `runAnnotationAttributionConformance.ts` cases the 2026-12-14 catch-up
//! brought (upstream `5c27704b47`, #1239): a popup created for a note that
//! changes the note's `/Open` edits the note, so it needs the rights an
//! update of the note needs, and stamps its creator as the note's last
//! editor. One that leaves `/Open` as it was only links the two.
//!
//! The document is the authoring fixture `annotation-attribution.test.ts`
//! opens, `measure-acrobat-imperial.pdf`; each session continues the last
//! one's document from its saved bytes, as `openAs(…, from)` does with
//! `download()`.

use epdf_engine::host::Host;
use serde_json::{Value, json};

const AUTHORING: &str = "packages/engine/main/test/fixtures/measure-acrobat-imperial.pdf";

/// `SCOPE` and `READ`.
const READ: &[&str] =
    &["doc.open", "doc.render", "doc.download", "doc.annotate.modify", "doc.annotate.read"];

/// `ALICE` and `BOB` as `open.fatMem` takes an identity
/// (`IdentityClaims`, snake_case): only the name and the ids reach an
/// annotation.
fn alice() -> Value {
    json!({ "user_id": "alice", "display_name": "Alice Author", "group_id": "legal" })
}

fn bob() -> Value {
    json!({ "user_id": "bob", "display_name": "Bob Builder", "group_id": "ops" })
}

/// One session's document, opened from bytes with a scope and an identity.
struct Doc {
    host: Host,
    job: u64,
}

impl Doc {
    fn open(identity: Value, scope: &[&str], bytes: Vec<u8>) -> Self {
        let mut doc = Doc { host: Host::new(), job: 1 };
        let (answer, _) = doc.send(
            json!({ "kind": "open.fatMem", "effect": "open", "scope": scope,
                "identity": identity, "reserveObjectNumbers": 64 }),
            vec![bytes],
        );
        assert!(answer.get("error").is_none(), "{answer}");
        doc
    }

    /// `openAs(engine, session, from)`: this document's saved bytes, opened
    /// as `identity`.
    fn continue_as(&mut self, identity: Value, scope: &[&str]) -> Self {
        let (answer, mut payloads) =
            self.send(json!({ "kind": "document.saveBuffer", "mode": "incremental" }), Vec::new());
        assert!(answer.get("error").is_none(), "{answer}");
        Doc::open(identity, scope, payloads.remove(0))
    }

    /// The request as the client sends it: its envelope filled in, the
    /// session's authority with it ([`Host::call_filled`]).
    fn send(&mut self, mut request: Value, payloads: Vec<Vec<u8>>) -> (Value, Vec<Vec<u8>>) {
        self.job += 1;
        request["jobId"] = json!(self.job);
        request["docId"] = json!("d");
        if request.get("effect").is_none() {
            let kind = request["kind"].as_str().unwrap().to_owned();
            request["effect"] =
                json!(epdf_engine::host::RequestEffect::of(&kind).expect("a kind").as_str());
        }
        let response = self.host.call_filled(&request.to_string(), payloads);
        (serde_json::from_str(&response.json).unwrap(), response.payloads)
    }

    fn ok(&mut self, request: Value) -> Value {
        let shown = request.to_string();
        let (mut answer, _) = self.send(request, Vec::new());
        assert!(answer.get("error").is_none(), "{shown}: {answer}");
        answer["result"].take()
    }

    /// `firstPage`: the first page the annotation listing names.
    fn first_page(&mut self) -> Value {
        self.ok(json!({ "kind": "pages.list" }))["pages"][0]["ref"].take()
    }

    fn create(&mut self, page: &Value, draft: Value) -> Result<Value, Value> {
        let op_id = format!("create-{}", self.job + 1);
        let (mut answer, _) = self.send(
            json!({ "kind": "annotations.create", "opId": op_id, "page": page, "draft": draft }),
            Vec::new(),
        );
        match answer.get_mut("error") {
            Some(error) => Err(error.take()),
            None => Ok(answer["result"]["result"].take()),
        }
    }

    fn list(&mut self, page: &Value) -> Vec<Value> {
        self.ok(json!({ "kind": "annotations.list", "page": page }))["annotations"]
            .as_array()
            .unwrap()
            .clone()
    }

    /// `readBack`.
    fn read_back(&mut self, page: &Value, reference: &Value) -> Value {
        self.list(page)
            .into_iter()
            .find(|a| a["ref"] == *reference)
            .unwrap_or_else(|| panic!("annotation {reference} is gone"))
    }

    /// `findByNm`.
    fn find_by_nm(&mut self, page: &Value, nm: &str) -> Value {
        self.list(page)
            .into_iter()
            .find(|a| a["nm"] == nm)
            .unwrap_or_else(|| panic!("no annotation named {nm}"))
    }
}

/// `expectRefused`: a refusal from the permission check (`Forbidden`, with
/// the grant it needed in `details.required`), naming `required`.
fn expect_refused(answer: Result<Value, Value>, required: &str) {
    let error = answer.expect_err("the write was not refused");
    assert_eq!(error["code"], "Forbidden", "{error}");
    assert!(error["details"]["required"].is_string(), "{error}");
    assert!(error["message"].as_str().unwrap().contains(required), "{error}");
}

/// "a new popup can change the open flag only on an editable note"
#[test]
fn a_new_popup_can_change_the_open_flag_only_on_an_editable_note() {
    let mut alice_doc = Doc::open(alice(), READ, test_support::fixture(AUTHORING));
    let page = alice_doc.first_page();
    let nm = "attribution-popup-parent";
    let note = json!({ "subtype": "text", "rect": { "x": 40, "y": 40, "width": 20, "height": 20 },
        "nm": nm, "open": false });
    alice_doc.create(&page, note).expect("alice's note");
    let scope: Vec<&str> = READ.iter().copied().chain(["annotations:update:self"]).collect();
    let mut other = alice_doc.continue_as(bob(), &scope);
    let page = other.first_page();
    let note = other.find_by_nm(&page, nm);
    assert_eq!(note["modifiedBy"], "alice", "{note}");
    let popup = |open: bool| {
        json!({ "subtype": "popup", "rect": { "x": 100, "y": 120, "width": 120, "height": 60 },
            "parent": note["ref"], "open": open })
    };

    let refused = other.create(&page, popup(true));
    expect_refused(refused, "annotations:update");
    assert_eq!(other.read_back(&page, &note["ref"]), note);

    let created = other.create(&page, popup(false)).expect("a popup that leaves the note closed");
    let after = other.read_back(&page, &note["ref"]);
    assert_eq!(after["open"], false, "{after}");
    assert_eq!(after["popup"], created["annotation"]["ref"], "{after}");
    assert_eq!(after["modifiedBy"], "alice", "{after}");
}

/// The allowed side of the same rule: a creator who may update the note
/// opens it through a new popup, and the note names that creator as its
/// last editor (`syncNoteOpen`).
#[test]
fn a_new_popup_that_opens_an_editable_note_stamps_its_creator_on_the_note() {
    let mut alice_doc = Doc::open(alice(), READ, test_support::fixture(AUTHORING));
    let page = alice_doc.first_page();
    let nm = "attribution-popup-opens";
    let note = json!({ "subtype": "text", "rect": { "x": 40, "y": 40, "width": 20, "height": 20 },
        "nm": nm, "open": false });
    alice_doc.create(&page, note).expect("alice's note");
    let scope: Vec<&str> = READ.iter().copied().chain(["annotations:update:all"]).collect();
    let mut other = alice_doc.continue_as(bob(), &scope);
    let page = other.first_page();
    let note = other.find_by_nm(&page, nm);
    assert_eq!(note["modifiedBy"], "alice", "{note}");

    let popup = json!({ "subtype": "popup",
        "rect": { "x": 100, "y": 120, "width": 120, "height": 60 },
        "parent": note["ref"], "open": true });
    let created = other.create(&page, popup).expect("a popup bob may open the note with");
    let after = other.read_back(&page, &note["ref"]);
    assert_eq!(after["open"], true, "{after}");
    assert_eq!(after["popup"], created["annotation"]["ref"], "{after}");
    assert_eq!(after["modifiedBy"], "bob", "{after}");
    assert_eq!(after["userId"], "alice", "{after}");
}
