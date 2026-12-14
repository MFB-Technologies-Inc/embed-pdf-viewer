//! A popup's link to its note through undo and redo, and the undos #1239
//! fixed (`runChangeConformance.ts` at upstream `5c27704b47`, #1235 and
//! #1239).
//!
//! A deleted popup comes back with its link to the note it shows, or not at
//! all: when that note changed since the delete, or has another popup by
//! then, linking it again would write over what the note holds now, so the
//! whole step is left alone. Putting the link back writes only the note's
//! `/Popup` and the `/Open` the popup shares, never the rest of the note.
//! The cases' document and state are `undo_looks.rs`'s: `CHANGE_FIXTURE_PDF`,
//! and `stateOf` over the members these ops touch (pages, annotations, form,
//! and every appearance each page draws).

use epdf_engine::host::Host;
use serde_json::{Value, json};

/// `CHANGE_FIXTURE_PDF`: two pages; the first holds annotations and the
/// merged text field and widget `name` (9), the second is empty.
fn fixture() -> Vec<u8> {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [9 0 R] /DA (/Helv 0 Tf 0 g) \
         /DR << /Font << /Helv << /Type /Font /Subtype /Type1 /BaseFont /Helvetica >> >> >> >> >>",
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Contents 10 0 R /Resources << >> \
         /Annots [5 0 R 6 0 R 7 0 R 8 0 R 9 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Contents 10 0 R /Resources << >> >>",
        "<< /Type /Annot /Subtype /Square /Rect [20 200 80 260] /C [0 0 1] /T (Ann) /P 3 0 R >>",
        "<< /Type /Annot /Subtype /Text /Rect [120 220 140 240] /Contents (Note) /T (Ann) \
         /Popup 7 0 R /P 3 0 R >>",
        "<< /Type /Annot /Subtype /Popup /Rect [150 180 250 240] /Parent 6 0 R /P 3 0 R >>",
        "<< /Type /Annot /Subtype /Text /Rect [120 220 140 240] /Contents (Reply) /T (Bea) \
         /IRT 6 0 R /P 3 0 R >>",
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /V (Ann) /Rect [20 20 180 44] \
         /P 3 0 R >>",
        "<< /Length 0 >>\nstream\n\nendstream",
    ];
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for (i, object) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend(format!("{} 0 obj\n{object}\nendobj\n", i + 1).as_bytes());
    }
    let xref = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes());
    for offset in offsets {
        out.extend(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    out
}

const FIRST: u32 = 3;
const SECOND: u32 = 4;

fn page(object_number: u32) -> Value {
    json!({ "kind": "objectNumber", "objectNumber": object_number })
}

/// One session on the fixture, opened as `LocalEngine` opens a document.
struct Doc {
    host: Host,
    job: u64,
    /// The next object number of the range the open reserved.
    next: u64,
}

impl Doc {
    fn open() -> Self {
        let mut doc = Doc { host: Host::new(), job: 1, next: 0 };
        let (answer, _) = doc.send(
            json!({ "kind": "open.fatMem", "effect": "open", "scope": ["*"],
                "reserveObjectNumbers": 64 }),
            vec![fixture()],
        );
        assert!(answer.get("error").is_none(), "{answer}");
        doc.next = answer["result"]["objectNumbers"]["first"].as_u64().expect("a reserved range");
        doc
    }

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

    fn ok(&mut self, request: Value) -> (Value, Vec<Vec<u8>>) {
        let shown = request.to_string();
        let (mut answer, payloads) = self.send(request, Vec::new());
        assert!(answer.get("error").is_none(), "{shown}: {answer}");
        (answer["result"].take(), payloads)
    }

    /// `doc.apply(change)`, which must apply: the `ChangeResult`.
    fn apply(&mut self, change: Value) -> Value {
        let op_id = format!("op-{}", self.job + 1);
        let (mut result, _) =
            self.ok(json!({ "kind": "document.apply", "opId": op_id, "change": change }));
        result["result"].take()
    }

    fn page_order(&mut self) -> Vec<u64> {
        self.ok(json!({ "kind": "pages.list" })).0["pages"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["ref"]["objectNumber"].as_u64().unwrap())
            .collect()
    }

    /// What the document holds (`factsOf`, the members these ops touch): its
    /// pages, each page's annotations, and its form.
    fn facts(&mut self) -> Value {
        let (pages, _) = self.ok(json!({ "kind": "pages.list" }));
        let annotations: Vec<Value> = pages["pages"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| self.ok(json!({ "kind": "annotations.list", "page": p["ref"] })).0)
            .collect();
        let (form, _) = self.ok(json!({ "kind": "forms.list" }));
        json!({ "pages": pages, "annotations": annotations, "fields": form["fields"],
            "widgets": form["widgets"], "calculationOrder": form["calculationOrder"] })
    }

    /// Every appearance a page draws for `family` (`annotations` or
    /// `widgets`), one line each, sorted (`appearanceLines`).
    fn lines(&mut self, page_ref: &Value, family: &str) -> Vec<String> {
        let (result, payloads) = self.ok(json!({ "kind": "annotations.renderAppearances",
            "page": page_ref, "family": family,
            "options": { "viewport": { "kind": "scale", "scale": 1 } } }));
        let mut lines: Vec<String> = result["result"]["appearances"]
            .as_array()
            .unwrap()
            .iter()
            .map(|appearance| {
                let raster = &appearance["raster"];
                let (width, height, stride) = (
                    raster["width"].as_u64().unwrap() as usize,
                    raster["height"].as_u64().unwrap() as usize,
                    raster["stride"].as_u64().unwrap() as usize,
                );
                let data = &payloads[raster["data"]["payload"].as_u64().unwrap() as usize];
                let rgba: Vec<u8> = (0..height)
                    .flat_map(|y| data[y * stride..y * stride + width * 4].iter().copied())
                    .collect();
                let reference = &appearance["ref"];
                format!(
                    "{}:{} {} {} {width}x{height} {}",
                    reference["page"]["objectNumber"],
                    reference["objectNumber"],
                    appearance["mode"].as_str().unwrap(),
                    appearance["state"].as_str().unwrap_or("-"),
                    digest_of(&rgba)
                )
            })
            .collect();
        lines.sort();
        lines
    }

    /// How every page looks (`looksOf`): its annotations' and its form's
    /// appearance lines.
    fn looks(&mut self) -> Value {
        let (pages, _) = self.ok(json!({ "kind": "pages.list" }));
        let refs: Vec<Value> =
            pages["pages"].as_array().unwrap().iter().map(|p| p["ref"].clone()).collect();
        Value::Array(
            refs.iter()
                .map(|page_ref| {
                    json!({ "annotations": self.lines(page_ref, "annotations"),
                        "form": self.lines(page_ref, "widgets") })
                })
                .collect(),
        )
    }

    /// `stateOf`: what the document holds and what it draws.
    fn state(&mut self) -> Value {
        json!({ "facts": self.facts(), "looks": self.looks() })
    }
}

/// A number that changes with `bytes` (FNV-1a, 32 bits), in hex (`digestOf`).
fn digest_of(bytes: &[u8]) -> String {
    let mut hash: u32 = 0x811c_9dc5;
    for byte in bytes {
        hash = (hash ^ u32::from(*byte)).wrapping_mul(0x0100_0193);
    }
    format!("{hash:08x}")
}

fn name() -> Value {
    json!({ "kind": "fqn", "name": "name" })
}

impl Doc {
    /// `doc.objectNumbers.take()`: the next number of the range the open
    /// reserved.
    fn take(&mut self) -> u64 {
        let number = self.next;
        self.next += 1;
        number
    }

    /// `doc.apply(change)`, which must apply: the whole answer (`result`,
    /// `events`).
    fn apply_answer(&mut self, change: Value) -> Value {
        let op_id = format!("op-{}", self.job + 1);
        self.ok(json!({ "kind": "document.apply", "opId": op_id, "change": change })).0
    }

    /// `popupsOf`: the popups on the first page, and the one Ann's note
    /// links to.
    fn popups(&mut self) -> Value {
        let (list, _) = self.ok(json!({ "kind": "annotations.list", "page": page(FIRST) }));
        let annotations = list["annotations"].as_array().unwrap();
        let note = annotations.iter().find(|a| a["ref"] == at(6));
        let popups: Vec<Value> = annotations
            .iter()
            .filter(|a| a["subtype"] == "popup")
            .map(|a| a["ref"].clone())
            .collect();
        json!({ "popups": popups, "linked": note.map(|n| n["popup"].clone()) })
    }

    /// The colour `reference` reads (`colorOf`).
    fn color_of(&mut self, reference: &Value) -> Value {
        let (list, _) = self.ok(json!({ "kind": "annotations.list", "page": page(FIRST) }));
        list["annotations"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["ref"] == *reference)
            .map(|a| a["color"].clone())
            .unwrap_or(Value::Null)
    }

    fn widgets(&mut self) -> Value {
        self.ok(json!({ "kind": "forms.list" })).0["widgets"].take()
    }
}

/// `at(objectNumber)`: an annotation on the first page.
fn at(object_number: u64) -> Value {
    json!({ "kind": "objectNumber", "page": page(FIRST), "objectNumber": object_number })
}

const FILE_SQUARE: u64 = 5;
const FILE_NOTE: u64 = 6;
const FILE_POPUP: u64 = 7;
const FILE_WIDGET: u64 = 9;

/// `popupOp`: a popup for Ann's note, made at `object_number`.
fn popup_op(object_number: u64) -> Value {
    json!({ "type": "annotations.create", "page": page(FIRST),
        "data": { "subtype": "popup", "rect": { "x": 150, "y": 180, "width": 40, "height": 30 },
            "parent": at(FILE_NOTE) },
        "objectNumber": object_number })
}

/// `noteChange`: Ann's note gets new contents.
fn note_change() -> Value {
    json!({ "type": "annotations.update", "ref": at(FILE_NOTE), "patch": { "contents": "Changed" } })
}

fn delete_popup() -> Value {
    json!({ "ops": [{ "type": "annotations.delete", "ref": at(FILE_POPUP) }] })
}

fn undo_of(done: &Value) -> Value {
    json!({ "undoOf": done["meta"]["opId"] })
}

/// `itemOfType`: the item of `kind`, applied or left alone.
fn item_of_type<'a>(result: &'a Value, kind: &str) -> &'a Value {
    result["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| match item["type"].as_str() {
            Some("skipped") => item["op"] == kind,
            _ => item["type"] == kind,
        })
        .unwrap_or_else(|| panic!("no {kind} item: {result}"))
}

/// `appliedOfType`: the applied item of `kind`.
fn applied_of_type<'a>(result: &'a Value, kind: &str) -> &'a Value {
    let item = item_of_type(result, kind);
    assert_ne!(item["type"], "skipped", "{kind} was left alone: {result}");
    item
}

/// "an edited annotation from the file comes back with its edits"
#[test]
fn an_edited_annotation_from_the_file_comes_back_with_its_edits() {
    let mut doc = Doc::open();
    doc.apply(json!({ "ops": [{ "type": "annotations.update", "ref": at(FILE_SQUARE),
        "patch": { "color": "#e11d48" } }] }));
    let deleted =
        doc.apply(json!({ "ops": [{ "type": "annotations.delete", "ref": at(FILE_SQUARE) }] }));
    doc.apply(undo_of(&deleted));
    assert_eq!(doc.color_of(&at(FILE_SQUARE)), "#e11d48");
}

/// "a popup comes back linked to its note when the note is as the delete
/// left it"
#[test]
fn a_popup_comes_back_linked_to_its_note_when_the_note_is_as_the_delete_left_it() {
    let mut doc = Doc::open();
    let before = doc.state();
    let deleted = doc.apply(delete_popup());
    assert_eq!(doc.popups(), json!({ "popups": [], "linked": null }));

    let undo = doc.apply(undo_of(&deleted));
    let restored = applied_of_type(&undo, "annotations.restore");
    let refs: Vec<&Value> =
        restored["annotations"].as_array().unwrap().iter().map(|a| &a["ref"]).collect();
    assert_eq!(refs, [&at(FILE_POPUP)]);
    assert_eq!(doc.popups(), json!({ "popups": [at(FILE_POPUP)], "linked": at(FILE_POPUP) }));
    assert_eq!(doc.state(), before);
}

/// "a popup links back to its note after an edit to the note is undone"
#[test]
fn a_popup_links_back_to_its_note_after_an_edit_to_the_note_is_undone() {
    let mut doc = Doc::open();
    let deleted = doc.apply(delete_popup());
    let edited = doc.apply(json!({ "ops": [note_change()] }));
    doc.apply(undo_of(&edited));
    let restored = doc.apply(undo_of(&deleted));
    applied_of_type(&restored, "annotations.restore");
    assert_eq!(doc.popups(), json!({ "popups": [at(FILE_POPUP)], "linked": at(FILE_POPUP) }));
}

/// "a hidden field becomes visible after undoing its widget color and then
/// its display"
#[test]
fn a_hidden_field_becomes_visible_after_undoing_its_widget_color_and_then_its_display() {
    let mut doc = Doc::open();
    let before = doc.widgets();
    let hidden = doc.apply(
        json!({ "ops": [{ "type": "forms.setDisplay", "field": name(), "display": "hidden" }] }),
    );
    let colored = doc.apply(json!({ "ops": [{ "type": "forms.updateWidget",
        "widget": at(FILE_WIDGET), "patch": { "color": "#e11d48" } }] }));
    doc.apply(undo_of(&colored));
    let restored = doc.apply(undo_of(&hidden));
    applied_of_type(&restored, "forms.setDisplay");
    assert_eq!(doc.widgets(), before);
}

/// "the undo of a popup delete is skipped when its note changed since:
/// nothing is written"
#[test]
fn the_undo_of_a_popup_delete_is_skipped_when_its_note_changed_since() {
    // The note changed, or has another popup by then: either way, linking
    // the popup again would write over what the note holds now.
    for changed in [true, false] {
        let since = if changed { "changed" } else { "another popup" };
        let mut doc = Doc::open();
        let other = doc.take();
        let deleted = doc.apply(delete_popup());
        doc.apply(json!({ "ops": [if changed { note_change() } else { popup_op(other) }] }));
        let before = doc.state();

        let answer = doc.apply_answer(undo_of(&deleted));
        let undo = &answer["result"];
        assert_eq!(item_of_type(undo, "annotations.restore")["type"], "skipped", "{since}: {undo}");
        let written: Vec<&Value> = answer["events"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| e["type"].as_str().unwrap().starts_with("annotations."))
            .collect();
        assert!(written.is_empty(), "{since}: {written:?}");
        assert_eq!(doc.state(), before, "{since}");
        let expected = if changed {
            json!({ "popups": [], "linked": null })
        } else {
            json!({ "popups": [at(other)], "linked": at(other) })
        };
        assert_eq!(doc.popups(), expected, "{since}");
    }
}

/// "the redo of a popup's create is skipped when its note changed since; as
/// the undo left it, the popup comes back linked"
#[test]
fn the_redo_of_a_popups_create_is_skipped_when_its_note_changed_since() {
    for changed in [true, false] {
        let mut doc = Doc::open();
        let popup = doc.take();
        doc.apply(delete_popup());
        let created = doc.apply(json!({ "ops": [popup_op(popup)] }));
        let after_create = doc.state();
        let undo = doc.apply(undo_of(&created));
        if changed {
            doc.apply(json!({ "ops": [note_change()] }));
        }
        let before = doc.state();

        let redo = doc.apply(undo_of(&undo));
        let restore = item_of_type(&redo, "annotations.restore");
        assert_eq!(restore["type"] == "skipped", changed, "changed {changed}: {redo}");
        if changed {
            assert_eq!(doc.state(), before);
            assert_eq!(doc.popups(), json!({ "popups": [], "linked": null }));
        } else {
            assert_eq!(doc.state(), after_create);
            assert_eq!(doc.popups(), json!({ "popups": [at(popup)], "linked": at(popup) }));
        }
    }
}

/// The `:1358` case with a popup that opens its note: the undo puts the
/// note's `/Open` back (the fork's `restore_parent`, CU-C4-D5), and the
/// redo's guard must be the note as the undo left it, so the redo applies
/// when nothing changed since.
#[test]
fn the_redo_of_a_popups_create_that_opened_its_note_applies_when_nothing_changed_since() {
    let mut doc = Doc::open();
    let popup = doc.take();
    doc.apply(delete_popup());
    let mut create = popup_op(popup);
    create["data"]["open"] = json!(true);
    let created = doc.apply(json!({ "ops": [create] }));
    let after_create = doc.state();
    let undo = doc.apply(undo_of(&created));

    let redo = doc.apply(undo_of(&undo));
    let restore = item_of_type(&redo, "annotations.restore");
    assert_ne!(restore["type"], "skipped", "{redo}");
    assert_eq!(doc.state(), after_create);
    assert_eq!(doc.popups(), json!({ "popups": [at(popup)], "linked": at(popup) }));
}

/// "redo deletes a restored page after a second edit to its note is undone"
#[test]
fn redo_deletes_a_restored_page_after_a_second_edit_to_its_note_is_undone() {
    let mut doc = Doc::open();
    // The page digest must already include the note when the page is
    // deleted.
    doc.ok(json!({ "kind": "annotations.update", "opId": "first-edit", "ref": at(FILE_NOTE),
        "patch": { "contents": "First edit" } }));
    let deleted = doc.apply(json!({ "ops": [{ "type": "pages.delete", "pages": [page(FIRST)] }] }));
    let restored = doc.apply(undo_of(&deleted));
    let edited = doc.apply(json!({ "ops": [note_change()] }));
    doc.apply(undo_of(&edited));
    let redo = doc.apply(undo_of(&restored));
    assert_eq!(applied_of_type(&redo, "pages.delete")["pages"], json!([page(FIRST)]));
    assert_eq!(doc.page_order(), [u64::from(SECOND)]);
}
