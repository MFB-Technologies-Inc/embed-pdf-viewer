//! The change ops and reads upstream added after 074a190c9:
//! `vectors/changes/*.json` replayed through `Host::call`.
//!
//! Regenerate the vectors, deliberately, with:
//!   pnpm --filter @embedpdf/tooling-engine-conformance run changes
//!
//! A group whose fixture a suite builds in memory carries it as hex, a case
//! may name the scope and identity it opens with, and a fixture of its own
//! (`fixtureHex`), and bytes inside a recorded request (`{ "$hex" }`) go as
//! payloads. A save whose answer is `{ "$savedFacts" }` is compared by what
//! the runner reads of the file ([`saved_facts_of`]), not byte for byte.
//!
//! Each case is a list of steps against a freshly opened fixture, and each
//! step records the worker requests one call of the TypeScript API sent,
//! with the worker's answer to each. This sends the same requests in order
//! and compares each answer: the result (the worker's payload without its
//! `tag`, as the `Host` answers it) or the refusal's code. The answers are
//! masked as the generator masks them: a name a copy made up (a UUIDv7) is
//! `"<uuid>"`, and a timestamp the clock wrote (any after 2025; the
//! fixtures' are from 2024) is `"<now>"`.

mod common;

use common::replay::Replay;
use serde::Deserialize;
use serde_json::{Map, Value, json};

const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct VectorFile {
    schema_version: u32,
    kind: String,
    fixture: String,
    /// A fixture a conformance suite builds in memory, as hex.
    #[serde(default)]
    fixture_hex: Option<String>,
    cases: Vec<Case>,
}

#[derive(Debug, Deserialize)]
struct Case {
    name: String,
    covers: String,
    /// The scope and identity the case opens its fixture with.
    #[serde(default)]
    open: Option<Value>,
    /// A fixture of the case's own, as hex, in place of the file's.
    #[serde(default, rename = "fixtureHex")]
    fixture_hex: Option<String>,
    steps: Vec<Step>,
}

#[derive(Debug, Deserialize)]
struct Step {
    exchanges: Vec<Exchange>,
    /// What the change published (`changeEvents` over its answer), for a
    /// `doc.apply` step.
    #[serde(default)]
    events: Option<Value>,
}

#[derive(Debug, Deserialize)]
struct Exchange {
    request: Value,
    answer: Value,
    /// How many distinct names the answer's `<uuid>` masks stand for.
    #[serde(default)]
    uuids: Option<usize>,
}

/// The distinct made-up names in `value`, before they are masked.
fn distinct_uuids(value: &Value, found: &mut std::collections::BTreeSet<String>) {
    match value {
        Value::String(s) if is_uuid_v7(s) => {
            found.insert(s.clone());
        }
        Value::Array(items) => items.iter().for_each(|v| distinct_uuids(v, found)),
        Value::Object(fields) => fields.values().for_each(|v| distinct_uuids(v, found)),
        _ => {}
    }
}

/// An event the `Host` published, as `changeEvents` reads it: without the
/// `origin` the host stamps on it.
fn event_init(event: &Value) -> Value {
    let mut event = event.clone();
    if let Some(fields) = event.as_object_mut() {
        fields.remove("origin");
    }
    event
}

fn load(file: &str, kind: &str) -> VectorFile {
    let path = test_support::corpus::vectors_dir("changes").join(file);
    let text =
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    let vectors: VectorFile = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{file}: {e}"));
    assert_eq!(vectors.schema_version, SCHEMA_VERSION, "{file}: vector envelope moved");
    assert_eq!(vectors.kind, kind, "{file}");
    vectors
}

fn is_uuid_v7(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 36
        && [8, 13, 18, 23].iter().all(|&i| b[i] == b'-')
        && b.iter().enumerate().all(|(i, c)| {
            [8, 13, 18, 23].contains(&i) || c.is_ascii_digit() || (b'a'..=b'f').contains(c)
        })
        && b[14] == b'7'
        && matches!(b[19], b'8' | b'9' | b'a' | b'b')
}

/// An ISO 8601 timestamp from 2025 on, which only the clock writes here.
fn is_clock_timestamp(s: &str) -> bool {
    let b = s.as_bytes();
    let shaped = b.len() >= 20
        && b[4] == b'-'
        && b[7] == b'-'
        && b[10] == b'T'
        && b[13] == b':'
        && b[16] == b':'
        && b[..4].iter().all(u8::is_ascii_digit);
    shaped && s[..4].parse::<u32>().is_ok_and(|year| year >= 2025)
}

fn mask(value: &Value) -> Value {
    match value {
        Value::String(s) if is_uuid_v7(s) => json!("<uuid>"),
        Value::String(s) if is_clock_timestamp(s) => json!("<now>"),
        Value::Array(items) => Value::Array(items.iter().map(mask).collect()),
        Value::Object(fields) => Value::Object(
            fields
                .iter()
                .map(|(k, v)| match k.as_str() {
                    "jobId" => (k.clone(), json!("<job>")),
                    "docId" => (k.clone(), json!("<doc>")),
                    _ => (k.clone(), mask(v)),
                })
                .collect(),
        ),
        _ => value.clone(),
    }
}

/// The worker's payload as the `Host` answers it: without its `tag`, and a
/// read whose one field is its `snapshot` or `list` as that value, when the
/// `Host` answers the value itself (`pages.list`, `annotations.list`).
fn expected_result(resolve: &Value, actual: &Value) -> Value {
    let mut payload: Map<String, Value> = resolve.as_object().cloned().unwrap_or_default();
    payload.remove("tag");
    for wrapper in ["snapshot", "list"] {
        if payload.len() == 1 && payload.contains_key(wrapper) && actual.get(wrapper).is_none() {
            return payload.remove(wrapper).unwrap();
        }
    }
    Value::Object(payload)
}

/// What the `Host` adds to `document.apply`'s answer beside the worker's
/// payload: the events it publishes and the mutation sequence, the events
/// envelope this port keeps (not part of the TypeScript worker's answer). A
/// single verb (`forms.createField`, `forms.updateField`) carries its one
/// event as `event`.
const HOST_ONLY: [&str; 3] = ["events", "event", "mutationSequence"];

/// The paths where `actual` and `expected` differ, up to `limit`.
fn differences(actual: &Value, expected: &Value, at: &str, out: &mut Vec<String>, limit: usize) {
    if out.len() >= limit || actual == expected {
        return;
    }
    match (actual, expected) {
        (Value::Object(a), Value::Object(e)) => {
            for key in a.keys().chain(e.keys().filter(|k| !a.contains_key(*k))) {
                let path = format!("{at}/{key}");
                match (a.get(key), e.get(key)) {
                    (Some(x), Some(y)) => differences(x, y, &path, out, limit),
                    (Some(x), None) => out.push(format!("{path}: only in Rust: {x}")),
                    (None, Some(y)) => out.push(format!("{path}: missing, expected {y}")),
                    (None, None) => {}
                }
            }
        }
        (Value::Array(a), Value::Array(e)) if a.len() == e.len() => {
            for (i, (x, y)) in a.iter().zip(e).enumerate() {
                differences(x, y, &format!("{at}/{i}"), out, limit);
            }
        }
        _ => out.push(format!("{at}: {actual} expected {expected}")),
    }
}

/// The fixture opened as `LocalEngine` opens a document: with the first 64
/// object numbers reserved for the session (`OBJECT_NUMBER_POOL_SIZE`), which
/// is where a create's next free number starts and which numbers a copy may
/// be given.
fn open(vectors: &VectorFile, case: &Case, doc_id: &str) -> Replay {
    let mut host = epdf_engine::host::Host::new();
    let bytes = match (&case.fixture_hex, &vectors.fixture_hex) {
        (Some(hex), _) | (None, Some(hex)) => unhex(hex),
        (None, None) => test_support::fixture(&vectors.fixture),
    };
    let mut request = json!({ "kind": "open.fatMem", "effect": "open", "jobId": 1,
        "docId": doc_id, "password": null, "reserveObjectNumbers": 64 });
    if let Some(open) = &case.open {
        for key in ["scope", "identity"] {
            if let Some(value) = open.get(key) {
                request[key] = value.clone();
            }
        }
    }
    let response = host.call_filled(&request.to_string(), vec![bytes]);
    let envelope: Value = serde_json::from_str(&response.json).expect("the open answers JSON");
    assert!(envelope.get("error").is_none(), "{} would not open: {envelope}", vectors.fixture);
    Replay::adopt(host, doc_id)
}

/// What `runFormRepeatConformance.ts` reads of a saved file
/// (`savedArrayOf`, `savedValuesListOf`), for every object its text holds,
/// by its last version: an array object's refs and those of them the file
/// has no object for, and a dictionary's list of values (`/Opt`). The
/// generator's `savedFactsOf`, which records the TypeScript save's.
fn saved_facts_of(bytes: &[u8]) -> Value {
    let text: String = bytes.iter().map(|b| char::from(*b)).collect();
    let digits_before = |at: usize| -> Option<(usize, u64)> {
        let head = &text[..at];
        let start = head.trim_end_matches(|c: char| c.is_ascii_digit()).len();
        (start < at).then(|| (start, head[start..].parse().unwrap_or(u64::MAX)))
    };
    // `(\d+) 0 obj`: every object the file has.
    let mut present = std::collections::BTreeSet::new();
    for (at, _) in text.match_indices(" 0 obj") {
        if let Some((_, number)) = digits_before(at) {
            present.insert(number);
        }
    }
    // `(?:^|\s)(\d+) 0 obj([\s\S]*?)endobj`: each object's last version.
    let mut last: std::collections::BTreeMap<u64, &str> = std::collections::BTreeMap::new();
    let mut from = 0;
    while let Some(found) = text[from..].find(" 0 obj") {
        let at = from + found;
        let body_start = at + " 0 obj".len();
        let starts = digits_before(at).filter(|(start, _)| {
            *start == 0 || text[..*start].chars().next_back().is_some_and(char::is_whitespace)
        });
        match (starts, text[body_start..].find("endobj")) {
            (Some((_, number)), Some(end)) => {
                last.insert(number, &text[body_start..body_start + end]);
                from = body_start + end + "endobj".len();
            }
            _ => from = body_start,
        }
    }
    let refs_in = |inner: &str| -> Vec<u64> {
        let mut refs = Vec::new();
        for (at, _) in inner.match_indices(" 0 R") {
            let head = &inner[..at];
            let start = head.trim_end_matches(|c: char| c.is_ascii_digit()).len();
            if start < at {
                refs.push(head[start..].parse().unwrap_or(u64::MAX));
            }
        }
        refs
    };
    let mut arrays = Map::new();
    let mut lists = Map::new();
    for (number, body) in &last {
        if let Some(rest) = body.trim_start().strip_prefix('[')
            && let Some(end) = rest.find(']')
        {
            let refs = refs_in(&rest[..end]);
            let missing: Vec<u64> = refs.iter().copied().filter(|r| !present.contains(r)).collect();
            arrays.insert(number.to_string(), json!({ "refs": refs, "missing": missing }));
        }
        if let Some(at) = body.find("/Opt") {
            let rest = body[at + "/Opt".len()..].trim_start();
            if let Some(rest) = rest.strip_prefix('[')
                && let Some(end) = rest.find(']')
            {
                lists.insert(number.to_string(), json!(values_list_entries(&rest[..end])));
            }
        }
    }
    json!({ "arrays": arrays, "valuesLists": lists })
}

/// The entries of a list of values, each as written between its
/// parentheses or angle brackets.
fn values_list_entries(list: &str) -> Vec<String> {
    let chars: Vec<char> = list.chars().collect();
    let mut entries = Vec::new();
    let mut at = 0;
    while at < chars.len() {
        match chars[at] {
            '(' => {
                let mut entry = String::new();
                at += 1;
                while at < chars.len() && chars[at] != ')' {
                    if chars[at] == '(' {
                        break;
                    }
                    if chars[at] == '\\' && at + 1 < chars.len() {
                        entry.push(chars[at]);
                        at += 1;
                    }
                    entry.push(chars[at]);
                    at += 1;
                }
                if chars.get(at) == Some(&')') {
                    entries.push(entry);
                }
                at += 1;
            }
            '<' => {
                let end = chars[at..].iter().position(|c| *c == '>').map(|e| at + e);
                if let Some(end) = end {
                    entries.push(chars[at + 1..end].iter().collect());
                    at = end + 1;
                } else {
                    at += 1;
                }
            }
            _ => at += 1,
        }
    }
    entries
}

fn unhex(text: &str) -> Vec<u8> {
    (0..text.len()).step_by(2).map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap()).collect()
}

/// `recorded` with each `{ "$hex": ... }` in it as a payload the request
/// names `{ "payload": n }`, as `wirePack`'s transfer list sends bytes.
fn with_payloads(recorded: &Value) -> (Value, Vec<Vec<u8>>) {
    fn walk(value: &mut Value, payloads: &mut Vec<Vec<u8>>) {
        match value {
            Value::Object(map) if map.len() == 1 && map.contains_key("$hex") => {
                let bytes = unhex(map["$hex"].as_str().expect("hex"));
                *value = json!({ "payload": payloads.len() });
                payloads.push(bytes);
            }
            Value::Object(map) => map.values_mut().for_each(|v| walk(v, payloads)),
            Value::Array(items) => items.iter_mut().for_each(|v| walk(v, payloads)),
            _ => {}
        }
    }
    let mut request = recorded.clone();
    let mut payloads = Vec::new();
    walk(&mut request, &mut payloads);
    (request, payloads)
}

fn replay_file(file: &str, kind: &str, cases: usize) {
    let vectors = load(file, kind);
    assert_eq!(vectors.cases.len(), cases, "{file}: the case list moved");
    let mut failures = Vec::new();
    for case in &vectors.cases {
        let mut replay = open(&vectors, case, &format!("changes:{}", case.name));
        'steps: for (s, step) in case.steps.iter().enumerate() {
            let mut published: Option<Value> = None;
            for exchange in &step.exchanges {
                let what = format!("{} step {s} {}", case.name, exchange.request["kind"]);
                let (request, payloads) = with_payloads(&exchange.request);
                if let Some(facts) = exchange.answer.pointer("/resolve/bytes/$savedFacts") {
                    let answer = replay.send(&request, payloads);
                    let actual = match (answer.outcome, answer.payloads.first()) {
                        (Ok(_), Some(bytes)) => saved_facts_of(bytes),
                        (outcome, _) => json!({ "refused": format!("{outcome:?}") }),
                    };
                    if actual != *facts {
                        failures.push(format!(
                            "{what}: the saved file reads {actual}, expected {facts}; {}",
                            case.covers
                        ));
                        break 'steps;
                    }
                    continue;
                }
                let answer = replay.send(&request, payloads).outcome;
                match (exchange.answer.get("resolve"), exchange.answer.get("reject")) {
                    (Some(resolve), None) => match answer {
                        Ok(mut actual) => {
                            if let Some(fields) = actual.as_object_mut() {
                                if let Some(events) = fields.get("events") {
                                    published = Some(events.clone());
                                }
                                for key in HOST_ONLY {
                                    fields.remove(key);
                                }
                            }
                            if let Some(expected) = exchange.uuids {
                                let mut found = std::collections::BTreeSet::new();
                                distinct_uuids(&actual, &mut found);
                                if found.len() != expected {
                                    failures.push(format!(
                                        "{what}: {} distinct made-up names, expected {expected}",
                                        found.len()
                                    ));
                                    break 'steps;
                                }
                            }
                            let actual = test_support::canonical_numbers(&mask(&actual));
                            let expected =
                                test_support::canonical_numbers(&expected_result(resolve, &actual));
                            if actual != expected {
                                let mut found = Vec::new();
                                differences(&actual, &expected, "", &mut found, 8);
                                failures.push(format!(
                                    "{what}: {}\n    {}",
                                    case.covers,
                                    found.join("\n    ")
                                ));
                                break 'steps;
                            }
                        }
                        Err(error) => {
                            failures.push(format!("{what}: refused {error}; {}", case.covers));
                            break 'steps;
                        }
                    },
                    (None, Some(code)) => match answer {
                        Err(error) if error["code"] == *code => {}
                        Err(error) => {
                            failures.push(format!("{what}: refused {error}, expected {code}"));
                            break 'steps;
                        }
                        Ok(actual) => {
                            failures.push(format!("{what}: answered {actual}, expected {code}"));
                            break 'steps;
                        }
                    },
                    _ => panic!("{what}: records neither a resolve nor a reject"),
                }
            }
            if let Some(expected) = &step.events {
                let actual = Value::Array(
                    published
                        .as_ref()
                        .and_then(Value::as_array)
                        .map(|events| events.iter().map(event_init).collect())
                        .unwrap_or_default(),
                );
                let actual = test_support::canonical_numbers(&mask(&actual));
                let expected = test_support::canonical_numbers(expected);
                if actual != expected {
                    let mut found = Vec::new();
                    differences(&actual, &expected, "/events", &mut found, 8);
                    failures.push(format!(
                        "{} step {s} events: {}\n    {}",
                        case.name,
                        case.covers,
                        found.join("\n    ")
                    ));
                    break 'steps;
                }
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {cases} cases differ:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// `form-repeat.json`: every test of `runFormRepeatConformance.ts` as the
/// worker saw it, a session for each document a test opens (#1190): a field
/// repeated on more pages as boxes or as fields, one undo and redo across
/// every page, a split field back where its widget stands, a list of values
/// (`/Opt`) kept in step, and the refusals.
#[test]
fn a_field_repeats_on_more_pages() {
    replay_file("form-repeat.json", "forms.repeat", 20);
}

#[test]
fn the_layout_carries_each_pages_viewports() {
    replay_file("viewports.json", "pages.list.viewports", 1);
}

#[test]
fn a_scale_is_a_change() {
    replay_file("scale.json", "document.apply.pages.setScale", 10);
}

#[test]
fn an_update_renames() {
    replay_file("rename.json", "document.apply.annotations.rename", 7);
}

#[test]
fn annotations_copy() {
    replay_file("annotation-copy.json", "document.apply.annotations.copy", 12);
}

#[test]
fn forms_copy() {
    replay_file("form-copy.json", "document.apply.forms.copy", 9);
}

#[test]
fn a_widget_update_renames() {
    replay_file("widget-rename.json", "document.apply.forms.updateWidget.rename", 3);
}

#[test]
fn a_fields_purpose_and_format() {
    replay_file("field-purpose-format.json", "forms.purposeAndFormat", 25);
}

#[test]
fn a_new_field_is_in_no_group_unless_named() {
    replay_file("field-groups.json", "forms.fieldGroups", 9);
}

#[test]
fn a_signature_mark_is_an_image_or_a_pdf_or_none() {
    replay_file("signature-mark.json", "forms.signatureMark", 8);
}

#[test]
fn a_mark_turns_with_its_widget() {
    replay_file("widget-rotation.json", "forms.widgetRotation.mark", 2);
}

/// `anyone-fields.json`: the tests of `runAnyoneFieldsConformance.ts` one
/// session runs (b45d916cb, 4c911282d, #1166, #1171): who fills a field in,
/// by `assignment` or the `groupId` shorthand; the signings, hand-ons and
/// imports are in `anyone_fields.rs`.
#[test]
fn a_field_anyone_fills_in() {
    replay_file("anyone-fields.json", "forms.anyoneFields", 18);
}

/// `field-placeholder.json`: the tests of `runFieldPlaceholderConformance.ts`
/// one session runs (#1173); a save and a reopen, an export and an import,
/// and a signed page are in `field_placeholder.rs`.
#[test]
fn a_field_has_a_placeholder() {
    replay_file("field-placeholder.json", "forms.placeholder", 11);
}

/// `field-locks.json`: the reads and fills of `runFieldLocksConformance.ts`
/// (#1168, #1180); the signings and a session that only judges signatures
/// are in `field_locks.rs`.
#[test]
fn a_field_names_the_signature_that_locked_it() {
    replay_file("field-locks.json", "forms.fieldLocks", 2);
}

/// `picture-buttons.json`: the tests of `runPictureButtonConformance.ts`
/// one session runs whose outcome crosses the worker boundary (7d5691a5a,
/// bfbaac1f2); what a widget draws, what a save holds, a signing's lock and
/// an export carried elsewhere are in `picture_buttons.rs`.
#[test]
fn a_push_button_holds_a_picture() {
    replay_file("picture-buttons.json", "forms.pictureButtons", 19);
}

/// `image-fields.json`: the tests of `runImageFieldConformance.ts` one
/// session runs (#1177): a push button's `takesImage`, read from its
/// widgets' press and written as Acrobat's import-icon script. A save and a
/// reopen, an export imported elsewhere and the signed page are in
/// `image_fields.rs`.
#[test]
fn a_push_button_takes_an_image() {
    replay_file("image-fields.json", "forms.imageFields", 17);
}

/// `form-prediction.json`: every test of `runFormPredictionConformance.ts`
/// as the worker saw it, a fresh document each (#1177): the writes a
/// prediction is held to, and the reads it is compared with.
#[test]
fn a_form_write_reads_back_as_the_prediction_has_it() {
    replay_file("form-prediction.json", "forms.prediction", 183);
}

/// `kinds.json`: the version each change kind arrived in, which kinds an
/// older or newer side lacks, and `lacksWhatArrivedIn` itself (a4805a492).
#[test]
fn every_change_kind_has_the_version_it_arrived_in() {
    use epdf_engine::features::changes::kinds::{
        API_VERSION, BUTTON_IMAGE_AND_LAYOUT_SINCE, CHANGE_KIND_SINCE, CHANGE_KINDS,
        FIELD_ASSIGNMENT_SINCE, FIELD_PLACEHOLDER_SINCE, FIELD_PURPOSE_AND_FORMAT_SINCE,
        MARK_IMAGE_OR_NONE_SINCE, VALIDATION_INFO_SINCE, change_kind_since,
        change_kinds_unknown_to, lacks_what_arrived_in,
    };
    let path = test_support::corpus::vectors_dir("changes").join("kinds.json");
    let text = std::fs::read_to_string(&path).expect("kinds.json");
    let vectors: Value = serde_json::from_str(&text).expect("kinds.json");
    assert_eq!(vectors["schemaVersion"], json!(SCHEMA_VERSION));
    assert_eq!(vectors["kind"], json!("wire.changeKinds"));
    assert_eq!(vectors["apiVersion"], json!(API_VERSION), "the API version moved");
    assert_eq!(vectors["validationInfoSince"], json!(VALIDATION_INFO_SINCE));
    assert_eq!(vectors["markImageOrNoneSince"], json!(MARK_IMAGE_OR_NONE_SINCE));
    assert_eq!(vectors["fieldPurposeAndFormatSince"], json!(FIELD_PURPOSE_AND_FORMAT_SINCE));
    assert_eq!(vectors["fieldAssignmentSince"], json!(FIELD_ASSIGNMENT_SINCE));
    assert_eq!(vectors["fieldPlaceholderSince"], json!(FIELD_PLACEHOLDER_SINCE));
    assert_eq!(vectors["buttonImageAndLayoutSince"], json!(BUTTON_IMAGE_AND_LAYOUT_SINCE));

    let since = vectors["since"].as_object().expect("since");
    let kinds: Vec<&str> = since.keys().map(String::as_str).collect();
    let mut ours = CHANGE_KINDS.to_vec();
    let mut theirs = kinds.clone();
    ours.sort_unstable();
    theirs.sort_unstable();
    assert_eq!(ours, theirs, "the change kinds moved");
    for (kind, version) in since {
        assert_eq!(change_kind_since(kind), version, "{kind}");
    }
    let rows: Map<String, Value> =
        CHANGE_KIND_SINCE.iter().map(|(kind, since)| ((*kind).to_owned(), json!(since))).collect();
    assert_eq!(Value::Object(rows), vectors["rows"]);

    // The kinds are asked in the vector's order, and answered in it.
    let asked: Vec<&str> =
        vectors["asked"].as_array().expect("asked").iter().map(|k| k.as_str().unwrap()).collect();
    let mut declared: Vec<&str> = asked.clone();
    declared.pop();
    assert_eq!(CHANGE_KINDS, declared.as_slice(), "the kinds are not in the wire schema's order");
    for row in vectors["unknownTo"].as_array().expect("unknownTo") {
        let version = row["version"].as_str();
        let unknown = change_kinds_unknown_to(version, asked.iter().copied());
        let expected: Vec<&str> =
            row["unknown"].as_array().unwrap().iter().map(|k| k.as_str().unwrap()).collect();
        assert_eq!(unknown, expected, "unknown to {version:?}");
    }
    for row in vectors["lacks"].as_array().expect("lacks") {
        let (version, since) = (row["version"].as_str(), row["since"].as_str());
        assert_eq!(
            json!(lacks_what_arrived_in(version, since)),
            row["lacks"],
            "{version:?} lacks {since:?}"
        );
    }
}
