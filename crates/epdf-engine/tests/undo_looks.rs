//! An undo puts back what a page draws, not only what it holds
//! (`runChangeConformance.ts`, #1184, #1185).
//!
//! #1184 made the change runner's round trips compare a document's state as
//! its facts and its looks: every appearance each page draws for its
//! annotations and for its form, a line each (`appearanceLines`: whose it
//! is, its mode and state, its size and a digest of its pixels). A field's
//! value back under the drawing of the value it had after would read right
//! and look wrong. The five round trips #1184 added are here, each over a
//! widget that holds an appearance already, drawn by an earlier value; on
//! runtime #135 (fork merge `571ae44f4`) a redraw writes a new stream, so the
//! undo must bring the old one back. #1185's test is the last: drawing a
//! page for the first time after its delete was undone is a read, and
//! leaves the undo's undo to delete it.
//!
//! The fixture is `CHANGE_FIXTURE_PDF`, as `page_copy.rs` builds it.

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
}

impl Doc {
    fn open() -> Self {
        let mut doc = Doc { host: Host::new(), job: 1 };
        let (answer, _) = doc.send(
            json!({ "kind": "open.fatMem", "effect": "open", "scope": ["*"],
                "reserveObjectNumbers": 64 }),
            vec![fixture()],
        );
        assert!(answer.get("error").is_none(), "{answer}");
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

/// `FILLED_IN`: the name field filled in, which draws its widget.
fn filled_in() -> Value {
    json!({ "type": "forms.setValue", "field": name(), "value": { "value": "Bea" } })
}

/// `CITY_DROPDOWN`: a dropdown named `city`, on the empty page.
fn city_dropdown() -> Value {
    json!({ "type": "forms.create", "draft": { "kind": "combobox", "name": "city",
        "options": [{ "label": "Oslo", "value": "oslo" }, { "label": "Rome", "value": "rome" }],
        "widgets": [{ "page": page(SECOND), "rect": { "x": 20, "y": 160, "width": 120,
            "height": 24 } }] } })
}

fn item_types(result: &Value) -> Vec<String> {
    result["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["type"].as_str().unwrap_or_default().to_owned())
        .collect()
}

/// `MORE_ROUND_TRIPS`' rows #1184 added: a widget that holds an appearance
/// already, drawn by an earlier value; each op draws it again, and its undo
/// brings back the drawing it had, its undo's undo the one the op drew.
#[test]
fn an_undo_brings_back_the_drawing_a_widget_had() {
    let city = json!({ "kind": "fqn", "name": "city" });
    let trips: [(&str, &str, Vec<Value>, Value); 5] = [
        (
            "forms.setValue",
            "a second value, over the first one's drawing",
            vec![filled_in()],
            json!({ "type": "forms.setValue", "field": name(), "value": { "value": "Cyrus" } }),
        ),
        (
            "forms.setAppearanceText",
            "a shown text, over a value's drawing",
            vec![filled_in()],
            json!({ "type": "forms.setAppearanceText", "field": name(), "text": "BEA" }),
        ),
        (
            "forms.reset",
            "a field emptied, over its value's drawing",
            vec![filled_in()],
            json!({ "type": "forms.reset", "fields": [name()] }),
        ),
        (
            "forms.updateWidget",
            "a new look, over a value's drawing",
            vec![filled_in()],
            json!({ "type": "forms.updateWidget",
                "widget": { "kind": "objectNumber", "page": page(FIRST), "objectNumber": 9 },
                "patch": { "interiorColor": "#ffd500", "color": "#e11d48" } }),
        ),
        (
            "forms.setValue",
            "a dropdown's second choice, over the first one's drawing",
            vec![
                city_dropdown(),
                json!({ "type": "forms.setValue", "field": city, "value": { "value": "oslo" } }),
            ],
            json!({ "type": "forms.setValue", "field": city, "value": { "value": "rome" } }),
        ),
    ];
    for (kind, does, setup, op) in trips {
        let what = format!("{kind}: {does}");
        let mut doc = Doc::open();
        doc.apply(json!({ "ops": setup }));
        let before = doc.state();

        let applied = doc.apply(json!({ "ops": [op] }));
        assert_eq!(applied["meta"]["undoable"], true, "{what}");
        assert_eq!(item_types(&applied), [kind], "{what}");
        let after = doc.state();
        assert_ne!(after, before, "{what}");
        assert_ne!(after["looks"], before["looks"], "{what}: the op drew nothing new");

        let undo = doc.apply(json!({ "undoOf": applied["meta"]["opId"] }));
        assert_eq!(undo["meta"]["undoable"], true, "{what}");
        assert!(
            undo["items"]
                .as_array()
                .unwrap()
                .iter()
                .all(|item| item.get("skipped").is_none() && item["type"] != "skipped"),
            "{what}: {undo}"
        );
        assert_eq!(doc.state(), before, "{what}: the undo");

        doc.apply(json!({ "undoOf": undo["meta"]["opId"] }));
        assert_eq!(doc.state(), after, "{what}: the undo's undo");
    }
}

/// `ROUND_TRIPS['forms.repeat']` (#1190): the name field on the empty page.
/// It is stored as one object with its widget, so the new widget splits it;
/// the undo puts it back whole where its widget stood, and the undo's undo
/// splits it again, as the facts and the looks both show.
#[test]
fn a_repeat_undoes_to_the_state_before_and_redoes_to_the_state_after() {
    let mut doc = Doc::open();
    let before = doc.state();

    let applied = doc.apply(json!({ "ops": [{ "type": "forms.repeat", "field": name(),
        "pages": [page(SECOND)] }] }));
    assert_eq!(applied["meta"]["undoable"], true, "{applied}");
    assert_eq!(item_types(&applied), ["forms.repeat"]);
    let after = doc.state();
    assert_ne!(after, before);

    let undo = doc.apply(json!({ "undoOf": applied["meta"]["opId"] }));
    assert_eq!(undo["meta"]["undoable"], true, "{undo}");
    assert!(
        undo["items"]
            .as_array()
            .unwrap()
            .iter()
            .all(|item| item.get("skipped").is_none() && item["type"] != "skipped"),
        "{undo}"
    );
    assert_eq!(doc.state(), before, "the undo");

    doc.apply(json!({ "undoOf": undo["meta"]["opId"] }));
    assert_eq!(doc.state(), after, "the undo's undo");
}

/// #1185: nothing drew the first page before its delete; after the undo
/// brings it back, its square, notes and field are drawn from memory for the
/// first time. That is a read, so the page is still as the undo left it, and
/// the undo's undo deletes it again.
#[test]
fn reading_a_pages_drawings_after_its_delete_was_undone_leaves_the_undos_undo_to_delete_it() {
    let mut doc = Doc::open();
    let deleted = doc.apply(json!({ "ops": [{ "type": "pages.delete", "pages": [page(FIRST)] }] }));
    let undo = doc.apply(json!({ "undoOf": deleted["meta"]["opId"] }));
    assert_eq!(doc.page_order(), [u64::from(FIRST), u64::from(SECOND)]);

    let looks = doc.looks();
    let drawn = &looks[0];
    assert!(
        !drawn["annotations"].as_array().unwrap().is_empty()
            && !drawn["form"].as_array().unwrap().is_empty(),
        "{looks}"
    );

    let redo = doc.apply(json!({ "undoOf": undo["meta"]["opId"] }));
    assert_eq!(item_types(&redo), ["pages.delete"], "{redo}");
    assert_eq!(doc.page_order(), [u64::from(SECOND)]);
}
