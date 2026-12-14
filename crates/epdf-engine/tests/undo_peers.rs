//! Undo across peers (the 2026-12-14 catch-up's Review Focus 3, upstream
//! #1239's `undoComparison.ts`).
//!
//! A peer that applies someone's undo credits the sender as the
//! annotation's last editor, and the sender restores the earlier one. That
//! difference alone, `modifiedBy` and its `/EMBD_Metadata/UpdatedBy`, must
//! leave the same undo available on both devices: the guards compare an
//! annotation without it (`IGNORED_ANNOTATION_KEYS`, and the canonical
//! export's `skip_metadata_strings`). Any other change a peer made, its
//! modification date included, or a reply still under the annotation,
//! refuses the undo, as upstream's `sync-undo.test.ts` has it.
//!
//! These cases need no sync: the peer's write is made on the session's
//! document directly, between two of its changes, as a sync apply would
//! land it.

use epdf_engine::host::Host;
use epdf_engine::session::registry::SessionKey;
use serde_json::{Value, json};

const FIXTURE: &str = "tooling/engine-conformance/fixtures/rich_metadata.pdf";
const DOC: &str = "d";

/// A peer's write to an annotation's dictionary.
type PeerEdit = fn(&pdfium::Annotation<'_>);

/// One session on the fixture, as Alice.
struct Doc {
    host: Host,
    job: u64,
    page: Value,
}

impl Doc {
    fn open() -> Self {
        let mut doc = Doc { host: Host::new(), job: 1, page: Value::Null };
        let (answer, _) = doc.send(json!({ "kind": "open.fatMem", "effect": "open",
            "scope": ["*"], "identity": { "user_id": "alice", "display_name": "Alice" } }));
        assert!(answer.get("error").is_none(), "{answer}");
        doc.page = doc.ok(json!({ "kind": "pages.list" }))["pages"][0]["ref"].take();
        doc
    }

    fn send(&mut self, mut request: Value) -> (Value, Vec<Vec<u8>>) {
        self.job += 1;
        request["jobId"] = json!(self.job);
        request["docId"] = json!(DOC);
        if request.get("effect").is_none() {
            let kind = request["kind"].as_str().unwrap().to_owned();
            request["effect"] =
                json!(epdf_engine::host::RequestEffect::of(&kind).expect("a kind").as_str());
        }
        let payloads = if request["kind"] == "open.fatMem" {
            vec![test_support::fixture(FIXTURE)]
        } else {
            Vec::new()
        };
        let response = self.host.call_filled(&request.to_string(), payloads);
        (serde_json::from_str(&response.json).unwrap(), response.payloads)
    }

    fn ok(&mut self, request: Value) -> Value {
        let shown = request.to_string();
        let (mut answer, _) = self.send(request);
        assert!(answer.get("error").is_none(), "{shown}: {answer}");
        answer["result"].take()
    }

    /// `doc.apply(change)`, which must apply: the `ChangeResult`.
    fn apply(&mut self, change: Value) -> Value {
        let op_id = format!("op-{}", self.job + 1);
        self.ok(json!({ "kind": "document.apply", "opId": op_id, "change": change }))["result"]
            .take()
    }

    fn undo(&mut self, done: &Value) -> Value {
        self.apply(json!({ "undoOf": done["meta"]["opId"] }))
    }

    fn create(&mut self, data: Value) -> (Value, Value) {
        let page = self.page.clone();
        let done = self.apply(
            json!({ "ops": [{ "type": "annotations.create", "page": page, "data": data }] }),
        );
        let reference = done["items"][0]["annotation"]["ref"].clone();
        (done, reference)
    }

    fn annotations(&mut self) -> Vec<Value> {
        let page = self.page.clone();
        self.ok(json!({ "kind": "annotations.list", "page": page }))["annotations"]
            .as_array()
            .unwrap()
            .clone()
    }

    fn read(&mut self, reference: &Value) -> Option<Value> {
        self.annotations().into_iter().find(|a| a["ref"] == *reference)
    }

    /// A peer's write, landed on the session's document between two of its
    /// changes: `write` on the annotation `reference` names.
    fn peer_writes(&mut self, reference: &Value, write: impl FnOnce(&pdfium::Annotation<'_>)) {
        let number = reference["objectNumber"].as_u64().unwrap() as u32;
        let session = self.host.sessions().session(&SessionKey::document(DOC)).expect("open");
        let document = session.document().expect("a document").document();
        let count = document.raw_annotation_count(0).expect("a count");
        let annotation = (0..count)
            .filter_map(|i| document.raw_annotation(0, i))
            .find(|a| a.object_number() == number)
            .expect("the annotation");
        write(&annotation);
    }
}

/// A peer credits Bob as the last editor, and changes nothing else.
fn bob_is_the_last_editor(annotation: &pdfium::Annotation<'_>) {
    assert!(annotation.set_embed_metadata_string("UpdatedBy", "bob").unwrap());
}

fn square_draft() -> Value {
    json!({ "subtype": "square", "rect": { "x": 50, "y": 50, "width": 80, "height": 40 },
        "contents": "Before" })
}

fn item_type(result: &Value) -> &str {
    result["items"][0]["type"].as_str().unwrap()
}

/// The undo of a create, of an update and of a popup's delete each apply
/// when the annotation they guard differs only in its last editor.
#[test]
fn an_undo_whose_annotation_differs_only_in_its_last_editor_still_applies() {
    // The create's undo compares the annotation by value.
    let mut doc = Doc::open();
    let (created, square) = doc.create(square_draft());
    doc.peer_writes(&square, bob_is_the_last_editor);
    assert_eq!(doc.read(&square).unwrap()["modifiedBy"], "bob");
    let removed = doc.undo(&created);
    assert_eq!(item_type(&removed), "annotations.delete", "{removed}");
    assert_eq!(doc.read(&square), None);

    // The update's undo compares the dictionary's canonical bytes.
    let mut doc = Doc::open();
    let (_, square) = doc.create(square_draft());
    let edited = doc.apply(json!({ "ops": [{ "type": "annotations.update", "ref": square,
        "patch": { "contents": "After" } }] }));
    doc.peer_writes(&square, bob_is_the_last_editor);
    let reverted = doc.undo(&edited);
    assert_eq!(item_type(&reverted), "annotations.update", "{reverted}");
    assert_eq!(reverted["items"][0]["appearance"]["action"], "restored", "{reverted}");
    assert_eq!(doc.read(&square).unwrap()["contents"], "Before");

    // A popup's delete guards the note it unlinked: the restore links it
    // again and leaves the note's last editor as the peer left it.
    let mut doc = Doc::open();
    let (_, note) = doc.create(json!({ "subtype": "text",
        "rect": { "x": 100, "y": 100, "width": 20, "height": 20 }, "contents": "Note" }));
    let (_, popup) = doc.create(json!({ "subtype": "popup",
        "rect": { "x": 150, "y": 120, "width": 100, "height": 70 }, "parent": note }));
    let deleted = doc.apply(json!({ "ops": [{ "type": "annotations.delete", "ref": popup }] }));
    doc.peer_writes(&note, bob_is_the_last_editor);
    let restored = doc.undo(&deleted);
    assert_eq!(item_type(&restored), "annotations.restore", "{restored}");
    let after = doc.read(&note).unwrap();
    assert_eq!(after["popup"], popup, "{after}");
    assert_eq!(after["modifiedBy"], "bob", "{after}");
}

/// A peer's real edit refuses the undo: its contents, or its modification
/// date alone ("a change to the modification date alone still prevents
/// removal").
#[test]
fn an_undo_whose_annotation_a_peer_edited_is_refused() {
    let edits: [(&str, PeerEdit); 2] = [
        ("contents", |a| assert!(a.set_string_value("Contents", "Keep").unwrap())),
        ("modification date", |a| assert!(a.set_string_value("M", "D:20180101100000Z").unwrap())),
    ];
    for (what, edit) in edits {
        let mut doc = Doc::open();
        let (created, square) = doc.create(square_draft());
        doc.peer_writes(&square, edit);
        let before = doc.read(&square).unwrap();
        let undo = doc.undo(&created);
        assert_eq!(item_type(&undo), "skipped", "{what}: {undo}");
        assert_eq!(doc.read(&square), Some(before), "{what}");
    }
}

/// "undo of create keeps a reply": a reply still under the annotation
/// refuses the undo of its create, and both stay.
#[test]
fn an_undo_of_a_create_that_still_has_a_reply_under_it_is_refused() {
    let mut doc = Doc::open();
    let (created, square) = doc.create(square_draft());
    let (_, reply) = doc.create(json!({ "subtype": "text",
        "rect": { "x": 100, "y": 100, "width": 20, "height": 20 }, "contents": "Reply",
        "reply": { "to": square } }));
    doc.peer_writes(&square, bob_is_the_last_editor);
    let undo = doc.undo(&created);
    assert_eq!(item_type(&undo), "skipped", "{undo}");
    assert_eq!(doc.read(&square).unwrap()["contents"], "Before");
    assert_eq!(doc.read(&reply).unwrap()["contents"], "Reply");
}
