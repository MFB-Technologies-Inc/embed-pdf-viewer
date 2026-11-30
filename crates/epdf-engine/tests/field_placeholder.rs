//! A field's placeholder (`runFieldPlaceholderConformance.ts`, #1173): what
//! `vectors/changes/field-placeholder.json` doesn't record. A save and a
//! reopen after a create, an update, a write in any language and a fill;
//! an export and an import with form design alone; and the signed page,
//! where a field a signature locked takes no placeholder and one it left
//! open is judged as a purpose is. The single-session answers are the
//! vector's, replayed by `change_ops.rs`.
//!
//! The fixtures are the generator's: `FIELD_PLACEHOLDER_PDF` as the
//! vector's `fixtureHex`, `FIELD_PLACEHOLDER_SIGNED_PDF` as its
//! `fixtures.signed`.

use epdf_engine::host::Host;
use serde_json::{Map, Value, json};

const HEBREW: &str = "\u{5e9}\u{5dd} \u{5de}\u{5dc}\u{5d0}";
const EMOJI: &str = "\u{1f642}";

fn unhex(text: &str) -> Vec<u8> {
    (0..text.len()).step_by(2).map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap()).collect()
}

fn vectors() -> Value {
    let path = test_support::corpus::vectors_dir("changes").join("field-placeholder.json");
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// `FIELD_PLACEHOLDER_PDF`.
fn fixture() -> Vec<u8> {
    let vectors = vectors();
    assert_eq!(vectors["fixture"], "FIELD_PLACEHOLDER_PDF");
    unhex(vectors["fixtureHex"].as_str().unwrap())
}

/// `FIELD_PLACEHOLDER_SIGNED_PDF`.
fn signed_fixture() -> Vec<u8> {
    unhex(vectors()["fixtures"]["signed"].as_str().unwrap())
}

/// The placeholder each field of the fixture reads (`FIXTURE_PLACEHOLDERS`).
fn fixture_placeholders() -> Map<String, Value> {
    json!({
        "iban": "NL12 ABCD 0123 4567 89", "email": "name@example.com", "plain": null,
        "spaced": null, "hebrew": HEBREW, "choice": "Pick a day", "sign_here": "Sign here",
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

/// `FIELD_PLACEHOLDER_TOKENS`.
fn scope(token: &str) -> Vec<&'static str> {
    match token {
        "everything" => vec!["*"],
        "designer" => vec!["doc.open", "doc.render", "doc.download", "doc.forms.modify"],
        "filler" => vec!["doc.open", "doc.render", "doc.download", "doc.forms.fill"],
        "reader" => vec!["doc.open", "doc.render", "doc.forms.read"],
        other => panic!("no token {other}"),
    }
}

fn fqn(name: &str) -> Value {
    json!({ "kind": "fqn", "name": name })
}

fn placed(row: u32) -> Value {
    json!([{ "page": { "kind": "objectNumber", "objectNumber": 3 },
        "rect": { "x": 40, "y": 40 + row * 30, "width": 200, "height": 24 } }])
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

    fn fields(&mut self) -> Vec<Value> {
        self.ok(json!({ "kind": "forms.list" }))["fields"].as_array().unwrap().clone()
    }

    fn field(&mut self, name: &str) -> Value {
        self.fields()
            .into_iter()
            .find(|f| f["name"] == name)
            .unwrap_or_else(|| panic!("no field '{name}'"))
    }

    /// Every field's placeholder, by the field's name.
    fn placeholders(&mut self) -> Map<String, Value> {
        self.fields()
            .into_iter()
            .map(|f| (f["name"].as_str().unwrap().to_owned(), f["placeholder"].clone()))
            .collect()
    }

    fn create(&mut self, draft: Value) -> Value {
        self.ok(json!({ "kind": "forms.createField", "draft": draft }))["result"]["field"].clone()
    }

    fn update(&mut self, name: &str, patch: Value) -> Result<Value, Value> {
        self.call(json!({ "kind": "document.apply", "change": { "ops": [
            { "type": "forms.update", "field": fqn(name), "patch": patch }] } }))
    }

    fn set_value(&mut self, name: &str, value: &str) {
        self.ok(json!({ "kind": "forms.setValue", "ref": fqn(name),
            "value": { "value": value } }));
    }
}

#[test]
fn a_create_names_a_placeholder_on_every_kind_and_it_survives_a_save() {
    let expected = json!({
        "made_text": "e.g. NL12 ABCD 0123 4567 89", "made_checkbox": "Tick to agree",
        "made_radio": "Pick one", "made_dropdown": "Pick a day", "made_list": "Pick any",
        "made_button": "Your initials", "made_signature": "Sign here",
        "made_plain": null, "made_none": null,
    });
    let mut doc = Doc::open("designer", fixture());
    for (row, (kind, name)) in [
        ("text", "made_text"),
        ("checkbox", "made_checkbox"),
        ("radio", "made_radio"),
        ("combobox", "made_dropdown"),
        ("listbox", "made_list"),
        ("pushbutton", "made_button"),
        ("signature", "made_signature"),
        ("text", "made_plain"),
        ("text", "made_none"),
    ]
    .into_iter()
    .enumerate()
    {
        let mut widgets = placed(row as u32);
        if kind == "radio" {
            widgets[0]["exportValue"] = json!("one");
        }
        let mut draft = json!({ "kind": kind, "name": name, "widgets": widgets });
        if name != "made_plain" {
            draft["placeholder"] = expected[name].clone();
        }
        let made = doc.create(draft);
        assert_eq!(made["placeholder"], expected[name], "{name}");
    }
    let saved = doc.download();
    let mut reader = Doc::open("reader", saved);
    let want = with(fixture_placeholders(), expected);
    assert_eq!(reader.placeholders(), want);
}

#[test]
fn an_update_sets_a_placeholder_and_null_takes_it_away_through_a_save() {
    let mut doc = Doc::open("designer", fixture());
    doc.update("plain", json!({ "placeholder": "Your answer" })).unwrap();
    doc.update("plain", json!({ "placeholder": "One line" })).unwrap();
    doc.update("plain", json!({ "required": true })).unwrap();
    doc.update("iban", json!({ "placeholder": null })).unwrap();
    doc.update("email", json!({ "purpose": "work-email" })).unwrap();
    doc.update("email", json!({ "placeholder": "you@work.example" })).unwrap();
    for name in ["sign_here", "choice"] {
        doc.update(name, json!({ "placeholder": "Changed" })).unwrap();
    }
    let saved = doc.download();
    let mut reader = Doc::open("reader", saved);
    let want = with(
        fixture_placeholders(),
        json!({ "plain": "One line", "iban": null, "email": "you@work.example",
            "sign_here": "Changed", "choice": "Changed" }),
    );
    assert_eq!(reader.placeholders(), want);
    let email = reader.field("email");
    assert_eq!(
        (&email["purpose"], &email["placeholder"]),
        (&json!("work-email"), &json!("you@work.example"))
    );
}

#[test]
fn text_in_any_language_survives_a_write_a_save_and_a_reopen() {
    let longest = format!("{EMOJI}{HEBREW}").repeat(32);
    assert_eq!(longest.encode_utf16().count(), 256);
    let texts = [
        ("made_hebrew", HEBREW.to_owned()),
        ("made_emoji", format!("{EMOJI} {EMOJI}")),
        ("made_longest", longest),
        ("made_latin", "p".repeat(256)),
        ("made_mixed", format!("e.g. {HEBREW} ({EMOJI}) \u{65e5}\u{4ed8} caf\u{e9}")),
        ("made_syntax", "a(b)\\c <d> [e] /f %g".to_owned()),
        ("made_lines", "two\nlines".to_owned()),
        ("made_control", "a\u{1}b".to_owned()),
    ];
    let mut doc = Doc::open("designer", fixture());
    for (row, (name, placeholder)) in texts.iter().enumerate() {
        if row % 2 == 0 {
            doc.create(json!({ "kind": "text", "name": name, "placeholder": placeholder,
                "widgets": placed(row as u32) }));
        } else {
            doc.create(json!({ "kind": "text", "name": name, "widgets": placed(row as u32) }));
            doc.update(name, json!({ "placeholder": placeholder })).unwrap();
        }
        assert_eq!(doc.field(name)["placeholder"], json!(placeholder), "{name}");
    }
    // The fixture's own, stored by another writer, goes through a write unchanged.
    doc.update("hebrew", json!({ "required": true })).unwrap();
    let saved = doc.download();
    let mut reader = Doc::open("reader", saved);
    let mut want = fixture_placeholders();
    for (name, placeholder) in &texts {
        want.insert((*name).to_owned(), json!(placeholder));
    }
    assert_eq!(reader.placeholders(), want);
}

#[test]
fn a_fill_leaves_the_placeholder_through_a_save() {
    let mut doc = Doc::open("filler", fixture());
    doc.set_value("email", "dana@example.com");
    doc.set_value("email", "");
    doc.set_value("hebrew", "Dana");
    let saved = doc.download();
    let mut reader = Doc::open("reader", saved);
    assert_eq!(reader.placeholders(), fixture_placeholders());
    assert_eq!(reader.field("hebrew")["value"], "Dana");
    assert_eq!(reader.field("email")["value"], "");
}

#[test]
fn an_export_and_an_import_keep_a_placeholder_with_form_design_alone() {
    let mut everything = Doc::open("everything", fixture());
    everything.update("plain", json!({ "placeholder": format!("{EMOJI} {HEBREW}") })).unwrap();
    let export = |doc: &mut Doc, names: &[&str]| -> Value {
        let fields: Vec<Value> = names.iter().map(|name| fqn(name)).collect();
        doc.ok(json!({ "kind": "forms.export", "selection": { "fields": fields } }))["bundle"]
            .clone()
    };
    let ungrouped = export(&mut everything, &["plain", "spaced", "sign_here"]);
    // With a field in a group the designer may not assign, for the restore below.
    let all = export(&mut everything, &["iban", "plain", "spaced", "sign_here"]);
    // A bundle's field is the field as a read returns it.
    let carried: Vec<(Value, Value)> = all["fields"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| (row["data"]["name"].clone(), row["data"]["placeholder"].clone()))
        .collect();
    assert_eq!(
        carried,
        [
            (json!("iban"), json!("NL12 ABCD 0123 4567 89")),
            (json!("plain"), json!(format!("{EMOJI} {HEBREW}"))),
            (json!("spaced"), Value::Null),
            (json!("sign_here"), json!("Sign here")),
        ]
    );
    for field in everything.fields() {
        everything.ok(json!({ "kind": "document.apply",
            "change": { "ops": [{ "type": "forms.delete", "field": field["ref"] }] } }));
    }
    let blank = everything.download();
    let expected =
        json!({ "plain": format!("{EMOJI} {HEBREW}"), "spaced": null, "sign_here": "Sign here" });

    let import = |bundle: &Value, attribution: &str| {
        json!({ "kind": "forms.import", "bundle": bundle, "attribution": attribution,
            "values": true, "mayScript": false })
    };
    let mut designer = Doc::open("designer", blank.clone());
    let imported = designer.ok(import(&ungrouped, "stamp"));
    let made: Map<String, Value> = imported["result"]["fields"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| (f["name"].as_str().unwrap().to_owned(), f["placeholder"].clone()))
        .collect();
    assert_eq!(Value::Object(made), expected);
    assert_eq!(imported["result"]["dropped"], json!([]));
    let saved = designer.download();
    let mut reader = Doc::open("reader", saved);
    assert_eq!(Value::Object(reader.placeholders()), expected);

    let mut restorer = Doc::open("everything", blank);
    let restored = restorer.ok(import(&all, "restore"));
    let iban = restored["result"]["fields"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["name"] == "iban")
        .unwrap()
        .clone();
    assert_eq!(
        (&iban["placeholder"], &iban["groupId"]),
        (&json!("NL12 ABCD 0123 4567 89"), &json!("attendee"))
    );
}

#[test]
fn a_field_a_signature_locked_takes_no_placeholder_as_it_takes_no_purpose() {
    let mut doc = Doc::open("everything", signed_fixture());
    assert_eq!(
        Value::Object(doc.placeholders()),
        json!({ "signed": null, "locked": "Full name", "open": "name@example.com" })
    );
    for patch in [
        json!({ "placeholder": "Changed" }),
        json!({ "placeholder": null }),
        json!({ "purpose": "changed" }),
        json!({ "purpose": null }),
    ] {
        let refused = doc.update("locked", patch.clone()).unwrap_err();
        assert_eq!(refused["code"], "ProtectedDocument", "{patch}: {refused}");
        let refused = doc
            .call(json!({ "kind": "forms.updateField", "ref": fqn("locked"), "patch": patch }))
            .unwrap_err();
        assert_eq!(refused["code"], "ProtectedDocument", "{patch}: {refused}");
    }
    let locked = doc.field("locked");
    assert_eq!((&locked["purpose"], &locked["placeholder"]), (&json!("name"), &json!("Full name")));
}

#[test]
fn on_a_field_a_signature_covers_and_leaves_open_it_is_judged_as_a_purpose_is() {
    // What the signature makes of the field `open` after `patch`: the verdict
    // and the rules behind it.
    let judged = |patch: Value| -> (Value, Vec<String>) {
        let mut doc = Doc::open("everything", signed_fixture());
        let field =
            doc.update("open", patch.clone()).unwrap()["result"]["items"][0]["field"].clone();
        for (key, value) in patch.as_object().unwrap() {
            assert_eq!(&field[key], value, "{field}");
        }
        let analysis = doc.ok(json!({ "kind": "signatures.analyze", "input": {
            "since": { "signatureIndex": 0 }, "until": "working-copy" } }))["analysis"]
            .clone();
        let mut findings: Vec<String> = analysis["current"]["findings"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| format!("{}: {}", f["rule"].as_str().unwrap(), f["verdict"].as_str().unwrap()))
            .collect();
        findings.sort();
        (analysis["verdict"].clone(), findings)
    };
    let placeholder = judged(json!({ "placeholder": "Changed" }));
    let purpose = judged(json!({ "purpose": "changed" }));
    assert_eq!(placeholder, purpose);
    // Both are a change of the form's design after the signature: not a fill.
    assert_eq!(placeholder.0, "forbidden");
}
