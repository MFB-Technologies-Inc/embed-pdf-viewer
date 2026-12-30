//! What a signature took away is refused `ProtectedDocument`, naming the
//! signature, for every kind of change and for its undo and redo: the first
//! check of upstream's `authorizeCapability`
//! (`packages/engine/core/src/auth/scope/authority.ts`). A capability the
//! caller never had is still `Forbidden`.
//!
//! Each kind runs as a server sends it (`document.applyChanges`), under an
//! authority that names the protection, on `form_page_import.pdf`: pages 3
//! and 4; `person.name` (6, widget 7), `person.email` (8, calculated), the
//! radio group `plan` (10, widgets 11 and 19), the check box `agree` (12)
//! and `hidden` (14); a note (16) on page 3.

use epdf_engine::host::Host;
use serde_json::{Value, json};

const FORM: &str = "packages/engine/main/test/fixtures/form_page_import.pdf";
const DOC: &str = "protected";

struct Doc {
    host: Host,
    ops: u32,
}

/// One change's outcome: its record, or its refusal.
type Outcome = Result<Value, Value>;

impl Doc {
    fn open() -> Self {
        let mut doc = Self { host: Host::new(), ops: 0 };
        doc.send(json!({ "kind": "open.fatMem" }), vec![test_support::fixture(FORM)]);
        doc
    }

    fn send(&mut self, mut request: Value, payloads: Vec<Vec<u8>>) -> (Value, Vec<Vec<u8>>) {
        request["jobId"] = json!(1);
        request["docId"] = json!(DOC);
        let response = self.host.call_filled(&request.to_string(), payloads);
        let mut envelope: Value = serde_json::from_str(&response.json).expect("JSON");
        assert!(envelope.get("error").is_none(), "{request}: {envelope}");
        (envelope["result"].take(), response.payloads)
    }

    /// The change `entry` (its `change`, and the `record` an undo runs)
    /// under `authority`, and the mutation sequence after it.
    fn change(&mut self, authority: &Value, mut entry: Value, bytes: &[Vec<u8>]) -> (Outcome, u64) {
        self.ops += 1;
        entry["opId"] = json!(format!("op-{}", self.ops));
        entry["authority"] = authority.clone();
        let request = json!({ "kind": "document.applyChanges", "changes": [entry] });
        let (mut answer, _) = self.send(request, bytes.to_vec());
        let sequence = answer["mutationSequence"].as_u64().expect("a sequence");
        let outcome = &mut answer["outcomes"][0];
        let outcome = match outcome["status"].as_str() {
            Some("applied") => Ok(outcome["record"].take()),
            _ => Err(outcome["error"].take()),
        };
        (outcome, sequence)
    }

    /// The document's mutation sequence, as a request with no change says it.
    fn sequence(&mut self) -> u64 {
        let request = json!({ "kind": "document.applyChanges", "changes": [] });
        self.send(request, Vec::new()).0["mutationSequence"].as_u64().expect("a sequence")
    }

    /// `change` that must apply.
    fn applied(&mut self, authority: &Value, entry: Value, bytes: &[Vec<u8>]) -> Value {
        let (outcome, _) = self.change(authority, entry.clone(), bytes);
        let record = outcome.unwrap_or_else(|error| panic!("{entry}: {error}"));
        assert!(record["steps"].is_array(), "{entry} wrote nothing: {record}");
        record
    }
}

/// `*`, or nothing checked at all (`grants: null`).
fn grants(checked: bool) -> Value {
    let flags = json!({ "print": true, "modifyContents": true, "copy": true,
        "modifyAnnotations": true, "fillForms": true, "copyForAccessibility": true,
        "assemble": true, "printHighQuality": true });
    if checked { json!({ "scope": ["*"], "permissionFlags": flags }) } else { Value::Null }
}

/// A certification that allows no changes: it takes away every capability a
/// signature can.
fn no_changes() -> Value {
    json!({ "enforced": "lta", "judged": "lta",
        "certification": { "signatureIndex": 0, "permission": 1 },
        "fieldLocks": [], "policyVersion": 9 })
}

fn authority(checked: bool, protection: Value) -> Value {
    json!({ "identity": {}, "grants": grants(checked), "protection": protection })
}

fn number(n: u32) -> Value {
    json!({ "kind": "objectNumber", "objectNumber": n })
}

fn on_page(page: u32, n: u32) -> Value {
    json!({ "kind": "objectNumber", "page": number(page), "objectNumber": n })
}

/// Hold `op`, its undo and its redo to the refusal, once with every grant
/// and once with none to check; `setup` runs first.
fn refused_and_taken_back_nowhere(
    setup: &[Value],
    op: impl Fn(&mut Doc) -> (Value, Vec<Vec<u8>>),
    capability: &str,
) {
    let message = format!(
        "the document is signed: certification signature 0 (permission 1) forbids '{capability}'"
    );
    for checked in [true, false] {
        let free = authority(checked, Value::Null);
        let signed = authority(checked, no_changes());
        let mut doc = Doc::open();
        if !setup.is_empty() {
            doc.applied(&free, json!({ "change": { "ops": setup } }), &[]);
        }
        let (op, bytes) = op(&mut doc);
        let kind = &op["type"];
        let mut run = json!({ "change": { "ops": [op] } });
        let mut sequence = doc.sequence();
        for what in ["op", "undo", "redo"] {
            let bytes: &[Vec<u8>] = if what == "op" { &bytes } else { &[] };
            let (outcome, after) = doc.change(&signed, run.clone(), bytes);
            let error = outcome.expect_err(&format!("{kind} {what}, grants {checked}"));
            assert_eq!(error["code"], "ProtectedDocument", "{kind} {what} {checked}: {error}");
            assert_eq!(error["message"], json!(message), "{kind} {what} {checked}");
            assert_eq!(after, sequence, "{kind} {what} {checked}: a refusal wrote");
            let record = doc.applied(&free, run, bytes);
            sequence = doc.sequence();
            run = json!({ "change": { "undoOf": "earlier" }, "record": record });
        }
    }
}

/// One op with nothing to set up before it.
fn refuses(op: Value, capability: &str) {
    refuses_after(&[], op, capability);
}

fn refuses_after(setup: &[Value], op: Value, capability: &str) {
    refused_and_taken_back_nowhere(setup, |_| (op.clone(), Vec::new()), capability);
}

#[test]
fn a_metadata_change_of_a_signed_document_names_the_signature() {
    let capability = "doc.metadata.modify";
    refuses(json!({ "type": "metadata.update", "patch": { "title": "x" } }), capability);
    refuses(json!({ "type": "metadata.updateCustom", "patch": { "project": "x" } }), capability);
}

#[test]
fn an_attachment_change_of_a_signed_document_names_the_signature() {
    let capability = "doc.attachments.modify";
    let create = json!({ "type": "attachments.create", "file": { "name": "a.txt" },
        "resources": { "file": { "payload": 0 } } });
    refused_and_taken_back_nowhere(&[], |_| (create.clone(), vec![b"bytes".to_vec()]), capability);
    let delete = |doc: &mut Doc| {
        let free = authority(true, Value::Null);
        doc.applied(&free, json!({ "change": { "ops": [create] } }), &[b"bytes".to_vec()]);
        let (listed, _) = doc.send(json!({ "kind": "attachments.list" }), Vec::new());
        let reference = listed["attachments"][0]["ref"].clone();
        (json!({ "type": "attachments.delete", "ref": reference }), Vec::new())
    };
    refused_and_taken_back_nowhere(&[], delete, capability);
}

#[test]
fn an_outline_change_of_a_signed_document_names_the_signature() {
    let capability = "doc.outline.modify";
    let create = json!({ "type": "outline.create", "parent": null, "data": { "title": "item" } });
    refuses(create.clone(), capability);
    let of_the_first = |op: Value| {
        let of_the_first = |doc: &mut Doc| {
            let free = authority(true, Value::Null);
            doc.applied(&free, json!({ "change": { "ops": [create, create] } }), &[]);
            let (outline, _) = doc.send(json!({ "kind": "outline.read" }), Vec::new());
            let first = outline["outline"]["items"][0]["ref"].clone();
            assert!(first.is_object(), "{outline}");
            let mut op = op.clone();
            if op["type"] == "outline.move" {
                op["refs"] = json!([first]);
            } else {
                op["ref"] = first;
            }
            (op, Vec::new())
        };
        refused_and_taken_back_nowhere(&[], of_the_first, capability);
    };
    of_the_first(json!({ "type": "outline.update", "patch": { "title": "x" } }));
    of_the_first(json!({ "type": "outline.move", "parent": null, "position": "end" }));
    of_the_first(json!({ "type": "outline.delete" }));
}

#[test]
fn a_page_change_of_a_signed_document_names_the_signature() {
    let capability = "doc.pages.assemble";
    let pages = json!([number(3)]);
    refuses(json!({ "type": "pages.rotate", "pages": pages, "rotation": 90 }), capability);
    refuses(json!({ "type": "pages.reorder", "pages": pages, "position": "end" }), capability);
    refuses(json!({ "type": "pages.delete", "pages": pages }), capability);
    refuses(json!({ "type": "pages.copy", "pages": pages }), capability);
    let size = json!({ "size": { "width": 300, "height": 400 } });
    refuses(json!({ "type": "pages.insertBlank", "spec": size }), capability);
    let insert = json!({ "type": "pages.insert", "source": { "payload": 0 } });
    refused_and_taken_back_nowhere(
        &[],
        |_| (insert.clone(), vec![test_support::fixture(FORM)]),
        capability,
    );
}

#[test]
fn an_annotation_change_of_a_signed_document_names_the_signature() {
    let capability = "doc.annotate.modify";
    let note = json!({ "type": "annotations.create", "page": number(3),
        "data": { "subtype": "text", "contents": "x",
            "rect": { "x": 20, "y": 20, "width": 20, "height": 20 } } });
    let measure = json!({ "subtype": "rectilinear", "ratio": "1 in = 2 m",
        "x": [{ "unit": "m", "conversion": 0.25, "precision": 100 }],
        "distance": [{ "unit": "m", "conversion": 1, "precision": 100 }],
        "area": [{ "unit": "m2", "conversion": 1, "precision": 100 }] });
    refuses(note.clone(), capability);
    refuses(
        json!({ "type": "annotations.update", "ref": on_page(3, 16),
            "patch": { "contents": "x" } }),
        capability,
    );
    refuses(json!({ "type": "annotations.delete", "ref": on_page(3, 16) }), capability);
    refuses(json!({ "type": "annotations.copy", "refs": [on_page(3, 16)] }), capability);
    refuses_after(
        &[note],
        json!({ "type": "annotations.reorder", "page": number(3), "refs": [on_page(3, 16)],
            "position": "end" }),
        capability,
    );
    refuses(
        json!({ "type": "pages.setScale", "pages": [number(3)], "measure": measure }),
        capability,
    );
}

#[test]
fn a_form_design_change_of_a_signed_document_names_the_signature() {
    let capability = "doc.forms.modify";
    let name = number(6);
    let place = json!({ "page": number(3),
        "rect": { "x": 20, "y": 200, "width": 60, "height": 20 } });
    let script = json!({ "type": "javascript", "script": "event.value = 1;" });
    refuses(
        json!({ "type": "forms.create",
            "draft": { "kind": "text", "name": "new", "widgets": [place] } }),
        capability,
    );
    refuses(
        json!({ "type": "forms.update", "field": name, "patch": { "required": true } }),
        capability,
    );
    refuses(json!({ "type": "forms.delete", "field": name }), capability);
    refuses(json!({ "type": "forms.copy", "fields": [name] }), capability);
    for shape in ["boxes", "fields"] {
        refuses(
            json!({ "type": "forms.repeat", "field": name, "pages": "all", "as": shape }),
            capability,
        );
    }
    refuses(json!({ "type": "forms.addWidget", "field": name, "placement": place }), capability);
    refuses(
        json!({ "type": "forms.removeWidget", "field": number(10), "widget": on_page(3, 11) }),
        capability,
    );
    refuses(json!({ "type": "forms.deleteWidget", "widget": on_page(3, 11) }), capability);
    refuses(
        json!({ "type": "forms.updateWidget", "widget": on_page(3, 7),
            "patch": { "rect": { "x": 30, "y": 30, "width": 60, "height": 20 } } }),
        capability,
    );
    refuses(
        json!({ "type": "forms.reorderWidgets", "page": number(3), "widgets": [on_page(3, 7)],
            "position": "end" }),
        capability,
    );
    refuses_after(
        &[json!({ "type": "forms.create",
            "draft": { "kind": "text", "name": "total", "actions": { "calculate": script } } })],
        json!({ "type": "forms.reorderCalculations", "fields": [number(8)],
            "position": "end" }),
        capability,
    );
}

#[test]
fn a_fill_of_a_signed_document_names_the_signature() {
    let capability = "doc.forms.fill";
    let name = number(6);
    let filled = json!({ "type": "forms.setValue", "field": name, "value": { "value": "x" } });
    refuses(filled.clone(), capability);
    refuses(json!({ "type": "forms.setDisplay", "field": name, "display": "hidden" }), capability);
    refuses(
        json!({ "type": "forms.setAppearanceText", "field": name, "text": "shown" }),
        capability,
    );
    refuses_after(&[filled], json!({ "type": "forms.reset", "fields": [name] }), capability);
}

#[test]
fn a_mark_on_a_signature_field_of_a_signed_document_names_the_signature() {
    let field = json!({ "type": "forms.create",
        "draft": { "kind": "signature", "name": "sig", "widgets": [{ "page": number(3),
            "rect": { "x": 20, "y": 200, "width": 120, "height": 40 } }] } });
    let mark = json!({ "type": "forms.setSignatureAppearance",
        "field": { "kind": "fqn", "name": "sig" }, "appearance": { "payload": 0 } });
    let artwork = "packages/engine/main/test/fixtures/signature_artwork.pdf";
    refused_and_taken_back_nowhere(
        &[field],
        |_| (mark.clone(), vec![test_support::fixture(artwork)]),
        "doc.sign",
    );
}

/// The whole document's bundle (`export`) as an import `op` takes it, with
/// `changed` applied since, so the import has something to write.
fn import_of(
    export: &str,
    op: Value,
    changed: Value,
) -> impl Fn(&mut Doc) -> (Value, Vec<Vec<u8>>) {
    move |doc| {
        let request = json!({ "kind": export, "selection": {} });
        let (mut exported, bytes) = doc.send(request, Vec::new());
        let free = authority(true, Value::Null);
        doc.applied(&free, json!({ "change": { "ops": [changed] } }), &[]);
        let mut op = op.clone();
        op["bundle"] = exported["bundle"].take();
        (op, bytes)
    }
}

#[test]
fn an_import_into_a_signed_document_names_the_signature() {
    for attribution in ["stamp", "restore"] {
        let refuses_import = |export: &str, op: &str, changed: Value, capability: &str| {
            let op = json!({ "type": op, "attribution": attribution });
            refused_and_taken_back_nowhere(&[], import_of(export, op, changed), capability);
        };
        refuses_import(
            "annotations.export",
            "annotations.import",
            json!({ "type": "annotations.delete", "ref": on_page(3, 16) }),
            "doc.annotate.modify",
        );
        refuses_import(
            "forms.export",
            "forms.import",
            json!({ "type": "forms.delete", "field": number(6) }),
            "doc.forms.modify",
        );
        refuses_import(
            "forms.export",
            "forms.importValues",
            json!({ "type": "forms.setValue", "field": number(6), "value": { "value": "x" } }),
            "doc.forms.fill",
        );
    }
}

#[test]
fn a_capability_the_caller_never_had_is_still_forbidden() {
    let reader = |protection: Value| {
        let mut authority = authority(true, protection);
        authority["grants"]["scope"] = json!(["doc.open"]);
        authority
    };
    let title = json!({ "change": { "ops": [
        { "type": "metadata.update", "patch": { "title": "x" } }] } });
    let mut doc = Doc::open();
    let refused = doc.change(&reader(Value::Null), title.clone(), &[]).0.unwrap_err();
    assert_eq!(refused["code"], "Forbidden", "{refused}");
    // What the signature forbids is said first, whoever asks.
    let refused = doc.change(&reader(no_changes()), title.clone(), &[]).0.unwrap_err();
    assert_eq!(refused["code"], "ProtectedDocument", "{refused}");
    // A certification that allows filling in leaves the metadata alone.
    let mut fill = no_changes();
    fill["enforced"] = json!("fill");
    fill["judged"] = json!("fill");
    fill["certification"]["permission"] = json!(2);
    let refused = doc.change(&reader(fill.clone()), title.clone(), &[]).0.unwrap_err();
    assert_eq!(refused["code"], "Forbidden", "{refused}");
    doc.applied(&authority(true, fill), title, &[]);
}
