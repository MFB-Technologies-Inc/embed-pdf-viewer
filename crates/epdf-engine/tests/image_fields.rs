//! A push button's `takesImage` (`runImageFieldConformance.ts`, #1177):
//! what `vectors/changes/image-fields.json` doesn't record. A create and an
//! update through a save and a reopen, and what the saved file holds; an
//! export imported into a blank page with form design alone and with every
//! right; and the signed page, where a field a signature locked keeps its
//! press and one it left open is judged as any change of the design. The
//! single-session answers are the vector's, replayed by `change_ops.rs`.
//!
//! The fixtures are the generator's: `IMAGE_FIELD_PDF` as the vector's
//! `fixtureHex`, `IMAGE_FIELD_SIGNED_PDF` and `BLANK_PDF` as its
//! `fixtures.signed` and `fixtures.blank`.

use epdf_engine::host::Host;
use serde_json::{Map, Value, json};

fn unhex(text: &str) -> Vec<u8> {
    (0..text.len()).step_by(2).map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap()).collect()
}

fn vectors() -> Value {
    let path = test_support::corpus::vectors_dir("changes").join("image-fields.json");
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// `IMAGE_FIELD_PDF`.
fn fixture() -> Vec<u8> {
    let vectors = vectors();
    assert_eq!(vectors["fixture"], "IMAGE_FIELD_PDF");
    unhex(vectors["fixtureHex"].as_str().unwrap())
}

/// `IMAGE_FIELD_SIGNED_PDF`.
fn signed_fixture() -> Vec<u8> {
    unhex(vectors()["fixtures"]["signed"].as_str().unwrap())
}

/// The runner's `BLANK_PDF`: a page with no form.
fn blank_fixture() -> Vec<u8> {
    unhex(vectors()["fixtures"]["blank"].as_str().unwrap())
}

/// What each push button of the fixture reads (`FIXTURE_FACTS`).
fn fixture_facts() -> Map<String, Value> {
    json!({
        "Image10_af_image": true, "on_mouse_up": true, "spaced_script": true,
        "other_events": true, "logo": false, "submit_icon": false, "other_script": false,
        "more_statements": false, "chained": false, "both_events": false,
        "mixed_boxes": false, "two_boxes": true, "plain_button": false,
    })
    .as_object()
    .unwrap()
    .clone()
}

fn with(mut base: Map<String, Value>, more: Value) -> Map<String, Value> {
    for (key, value) in more.as_object().unwrap() {
        base.insert(key.clone(), value.clone());
    }
    base
}

/// The press an image field's widget reads (`IMPORT_PRESS`).
fn import_press() -> Value {
    json!({ "activate": { "root": { "type": "javascript", "subtype": "JavaScript",
        "script": "event.target.buttonImportIcon();", "next": [] },
        "incomplete": false, "warnings": [] } })
}

/// `IMAGE_FIELD_TOKENS`.
fn scope(token: &str) -> Vec<&'static str> {
    match token {
        "everything" => vec!["*"],
        "designer" => {
            vec!["doc.open", "doc.render", "doc.download", "doc.forms.read", "doc.forms.modify"]
        }
        "reader" => vec!["doc.open", "doc.render", "doc.forms.read"],
        other => panic!("no token {other}"),
    }
}

fn fqn(name: &str) -> Value {
    json!({ "kind": "fqn", "name": name })
}

/// A free box in the right column.
fn free_box(row: u32) -> Value {
    json!({ "x": 300, "y": 40 + row * 40, "width": 90, "height": 30 })
}

/// The fixture's one page.
fn page() -> Value {
    json!({ "kind": "objectNumber", "objectNumber": 3 })
}

/// One session on a copy of a file.
struct Doc {
    host: Host,
    job: u64,
}

impl Doc {
    fn open(token: &str, bytes: Vec<u8>) -> Self {
        let mut doc = Doc { host: Host::new(), job: 1 };
        let (answer, _) = doc.send(
            json!({ "kind": "open.fatMem", "effect": "open", "scope": scope(token),
                "identity": {}, "reserveObjectNumbers": 64 }),
            vec![bytes],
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
        if request.get("opId").is_none() && request["effect"] == "write" {
            request["opId"] = json!(format!("op-{}", self.job));
        }
        let response = self.host.call_filled(&request.to_string(), payloads);
        (serde_json::from_str(&response.json).unwrap(), response.payloads)
    }

    fn call(&mut self, request: Value) -> Result<Value, Value> {
        let (mut answer, _) = self.send(request, Vec::new());
        match answer.get_mut("error") {
            Some(error) => Err(error.take()),
            None => Ok(answer["result"].take()),
        }
    }

    fn ok(&mut self, request: Value) -> Value {
        let shown = request.to_string();
        self.call(request).unwrap_or_else(|e| panic!("{shown}: {e}"))
    }

    /// `download()`: the file as this session leaves it.
    fn download(&mut self) -> Vec<u8> {
        let (answer, mut payloads) =
            self.send(json!({ "kind": "document.saveBuffer", "mode": "incremental" }), Vec::new());
        assert!(answer.get("error").is_none(), "{answer}");
        payloads.remove(0)
    }

    /// Every push button's fact, by the field's name (`factsOf`).
    fn facts(&mut self) -> Map<String, Value> {
        let form = self.ok(json!({ "kind": "forms.list" }));
        form["fields"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|f| f["kind"] == "pushbutton")
            .map(|f| (f["name"].as_str().unwrap().to_owned(), f["takesImage"].clone()))
            .collect()
    }

    /// Each widget's actions of field `name`, in the field's order (`pressesOf`).
    fn presses(&mut self, name: &str) -> Vec<Value> {
        let form = self.ok(json!({ "kind": "forms.list" }));
        let field = form["fields"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["name"] == name)
            .unwrap_or_else(|| panic!("no field '{name}'"))
            .clone();
        field["widgets"]
            .as_array()
            .unwrap()
            .iter()
            .map(|widget| {
                let row = form["widgets"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|row| row["ref"] == widget["ref"])
                    .unwrap_or_else(|| panic!("no row for a widget of '{name}'"));
                row["actions"].clone()
            })
            .collect()
    }

    fn create(&mut self, draft: Value) -> Value {
        self.ok(json!({ "kind": "forms.createField", "draft": draft }))["result"]["field"].clone()
    }

    fn update(&mut self, name: &str, patch: Value) -> Result<Value, Value> {
        self.call(json!({ "kind": "forms.updateField", "ref": fqn(name), "patch": patch }))
    }

    fn apply_update(&mut self, name: &str, patch: Value) -> Result<Value, Value> {
        self.call(json!({ "kind": "document.apply", "change": { "ops": [
            { "type": "forms.update", "field": fqn(name), "patch": patch }] } }))
    }
}

/// Every object of a saved file by its number, the last one written winning
/// (`objectsOf`).
fn objects_of(pdf: &[u8]) -> std::collections::HashMap<u32, String> {
    let text: String = pdf.iter().map(|b| char::from(*b)).collect();
    let pattern = regex::Regex::new(r"(\d+) 0 obj\s*([\s\S]*?)\s*endobj").unwrap();
    pattern
        .captures_iter(&text)
        .map(|c| (c[1].parse().unwrap(), c[2].to_owned()))
        .collect::<Vec<_>>()
        .into_iter()
        .collect()
}

#[test]
fn a_create_writes_the_script_on_every_widget_and_it_survives_a_save() {
    let mut doc = Doc::open("designer", fixture());
    let photo = doc.create(json!({ "kind": "pushbutton", "name": "photo", "takesImage": true,
        "widgets": [{ "page": page(), "box": free_box(0), "layout": "image" },
            { "page": page(), "box": free_box(1), "layout": "image" }] }));
    assert_eq!((&photo["hasImage"], &photo["takesImage"]), (&json!(false), &json!(true)));
    assert_eq!(doc.presses("photo"), [import_press(), import_press()]);
    let numbers: Vec<u32> = photo["widgets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w["objectNumber"].as_u64().unwrap() as u32)
        .collect();
    // Left out or `false`, a button is a button.
    for (name, takes_image) in [("plain_1", None), ("plain_2", Some(false))] {
        let mut draft = json!({ "kind": "pushbutton", "name": name,
            "widgets": [{ "page": page(), "box": free_box(2), "layout": "image" }] });
        if let Some(takes_image) = takes_image {
            draft["takesImage"] = json!(takes_image);
        }
        assert_eq!(doc.create(draft)["takesImage"], false, "{name}");
        assert_eq!(doc.presses(name), [Value::Null], "{name}");
    }
    let saved = doc.download();

    let mut reader = Doc::open("reader", saved.clone());
    assert_eq!(
        Value::Object(reader.facts()),
        Value::Object(with(
            fixture_facts(),
            json!({ "photo": true, "plain_1": false, "plain_2": false })
        ))
    );
    assert_eq!(reader.presses("photo"), [import_press(), import_press()]);
    // In the file: each widget's `/A` is one JavaScript action with the
    // script Acrobat writes, and nothing else.
    let objects = objects_of(&saved);
    let action = regex::Regex::new(r"/A (\d+) 0 R").unwrap();
    for number in numbers {
        let widget = objects.get(&number).unwrap_or_else(|| panic!("no object {number}"));
        let at: u32 =
            action.captures(widget).unwrap_or_else(|| panic!("{widget}"))[1].parse().unwrap();
        let dictionary: String =
            objects.get(&at).unwrap().chars().filter(|c| !c.is_whitespace()).collect();
        assert!(dictionary.contains("/S/JavaScript"), "{dictionary}");
        assert!(dictionary.contains(r"/JS(event.target.buttonImportIcon\(\);)"), "{dictionary}");
        assert!(!dictionary.contains("/Next"), "{dictionary}");
        assert!(!widget.contains("/AA"), "{widget}");
    }
}

#[test]
fn an_update_and_its_false_survive_a_save() {
    let mut doc = Doc::open("designer", fixture());
    for name in ["plain_button", "logo", "mixed_boxes"] {
        doc.update(name, json!({ "takesImage": true })).unwrap();
    }
    let saved = doc.download();
    let mut reader = Doc::open("reader", saved);
    assert_eq!(
        Value::Object(reader.facts()),
        Value::Object(with(
            fixture_facts(),
            json!({ "plain_button": true, "logo": true, "mixed_boxes": true })
        ))
    );

    let mut doc = Doc::open("designer", fixture());
    for name in [
        "Image10_af_image",
        "on_mouse_up",
        "spaced_script",
        "two_boxes",
        "other_events",
        "submit_icon",
        "other_script",
        "more_statements",
        "chained",
        "both_events",
        "mixed_boxes",
    ] {
        doc.update(name, json!({ "takesImage": false })).unwrap();
    }
    let saved = doc.download();
    let mut reader = Doc::open("reader", saved);
    assert!(reader.facts().values().all(|fact| fact == false), "{:?}", reader.facts());
}

#[test]
fn an_export_carries_the_fact_and_an_import_makes_an_image_field_without_the_right() {
    let names = ["Image10_af_image", "on_mouse_up", "two_boxes", "logo", "mixed_boxes"];
    let expected = json!({ "Image10_af_image": true, "on_mouse_up": true, "two_boxes": true,
        "logo": false, "mixed_boxes": false });
    let mut designer = Doc::open("designer", fixture());
    let fields: Vec<Value> = names.iter().map(|name| fqn(name)).collect();
    let (answer, payloads) = designer
        .send(json!({ "kind": "forms.export", "selection": { "fields": fields } }), Vec::new());
    assert!(answer.get("error").is_none(), "{answer}");
    let bundle = answer["result"]["bundle"].clone();
    let exported: Map<String, Value> = bundle["fields"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| {
            (row["data"]["name"].as_str().unwrap().to_owned(), row["data"]["takesImage"].clone())
        })
        .collect();
    assert_eq!(Value::Object(exported), expected);

    let import = |token: &str, attribution: &str, may_script: bool| -> (Doc, Value) {
        let mut doc = Doc::open(token, blank_fixture());
        let (answer, _) = doc.send(
            json!({ "kind": "forms.import", "bundle": bundle, "attribution": attribution,
                "values": true, "mayScript": may_script }),
            payloads.clone(),
        );
        assert!(answer.get("error").is_none(), "{answer}");
        let result = answer["result"]["result"].clone();
        (doc, result)
    };
    let facts_of = |result: &Value| -> Value {
        Value::Object(
            result["fields"]
                .as_array()
                .unwrap()
                .iter()
                .map(|f| (f["name"].as_str().unwrap().to_owned(), f["takesImage"].clone()))
                .collect(),
        )
    };

    // Form design alone: the one script that is no fact, on a button with a
    // widget without it, is left out and listed; the script is written once
    // on each widget, as its activation action.
    let (mut doc, result) = import("designer", "stamp", false);
    assert_eq!(facts_of(&result), expected);
    let dropped: Vec<(Value, Value)> = result["dropped"]
        .as_array()
        .unwrap()
        .iter()
        .map(|drop| (drop["field"].clone(), drop["reason"].clone()))
        .collect();
    assert_eq!(dropped, [(json!("actions.activate"), json!("script-not-allowed"))]);
    assert_eq!(doc.presses("Image10_af_image"), [import_press()]);
    assert_eq!(doc.presses("on_mouse_up"), [import_press()]);
    assert_eq!(doc.presses("two_boxes"), [import_press(), import_press()]);
    assert_eq!(doc.presses("mixed_boxes"), [Value::Null, Value::Null]);
    let saved = doc.download();
    let mut reader = Doc::open("reader", saved);
    assert_eq!(Value::Object(reader.facts()), expected);

    // With the right, each press comes along as it stands, and reads the same.
    let (mut doc, result) = import("everything", "restore", true);
    assert_eq!(result["dropped"], json!([]));
    assert_eq!(facts_of(&result), expected);
    let on_mouse_up = doc.presses("on_mouse_up");
    let events: Vec<&String> = on_mouse_up[0].as_object().unwrap().keys().collect();
    assert_eq!(events, ["mouseUp"]);
    assert_eq!(doc.presses("mixed_boxes"), [import_press(), Value::Null]);
}

#[test]
fn a_field_a_signature_locked_keeps_what_it_has_and_an_open_one_is_written() {
    let mut doc = Doc::open("everything", signed_fixture());
    let facts = json!({ "locked_image": true, "locked_button": false, "open_image": true,
        "open_button": false });
    assert_eq!(Value::Object(doc.facts()), facts);
    for (name, takes_image) in [
        ("locked_image", false),
        ("locked_image", true),
        ("locked_button", true),
        ("locked_button", false),
    ] {
        let patch = json!({ "takesImage": takes_image });
        let refused = doc.update(name, patch.clone()).unwrap_err();
        assert_eq!(refused["code"], "ProtectedDocument", "{name} {patch}: {refused}");
        let refused = doc.apply_update(name, patch.clone()).unwrap_err();
        assert_eq!(refused["code"], "ProtectedDocument", "{name} {patch}: {refused}");
    }
    let refused = doc
        .call(json!({ "kind": "forms.addWidget", "ref": fqn("locked_image"),
            "placement": { "page": page(), "box": free_box(0) } }))
        .unwrap_err();
    assert_eq!(refused["code"], "ProtectedDocument", "{refused}");
    let open_image = doc.update("open_image", json!({ "takesImage": false })).unwrap();
    assert_eq!(open_image["result"]["field"]["takesImage"], false, "{open_image}");
    let open_button = doc.update("open_button", json!({ "takesImage": true })).unwrap();
    assert_eq!(open_button["result"]["field"]["takesImage"], true, "{open_button}");
    assert_eq!(
        Value::Object(doc.facts()),
        json!({ "locked_image": true, "locked_button": false, "open_image": false,
            "open_button": true })
    );
}

#[test]
fn on_a_field_a_signature_covers_and_leaves_open_it_is_judged_as_any_change_of_the_design() {
    // What the signature makes of field `open_button` after `patch`.
    let judged = |patch: Value| -> Value {
        let mut doc = Doc::open("everything", signed_fixture());
        doc.update("open_button", patch).unwrap();
        doc.ok(json!({ "kind": "signatures.analyze", "input": {
            "since": { "signatureIndex": 0 }, "until": "working-copy" } }))["analysis"]["verdict"]
            .clone()
    };
    let fact = judged(json!({ "takesImage": true }));
    assert_eq!(fact, judged(json!({ "purpose": "photo" })));
    assert_eq!(fact, "forbidden");
}
