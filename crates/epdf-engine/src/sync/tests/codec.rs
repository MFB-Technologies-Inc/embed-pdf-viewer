//! Port of `packages/engine/core/test/sync/codec.test.ts`.

use serde_json::{Value, json};

use crate::error::{EngineError, EngineErrorCode};
use crate::features::transfer::bundle::resource_id_of;
use crate::features::transfer::limits::{BundleLimits, DEFAULT_BUNDLE_LIMITS};
use crate::sync::codec::{assert_sync_input, json_text};
use crate::sync::{
    SyncAnswer, SyncBase, SyncChange, SyncKey, SyncRecord, SyncResources, SyncTransferOptions,
    parse_sync_answer, parse_sync_change, stringify_sync_answer, stringify_sync_change,
};

const DRAWING: [u8; 5] = [1, 2, 3, 4, 5];

fn page() -> Value {
    json!({ "kind": "objectNumber", "objectNumber": 3 })
}

fn drawing_id() -> String {
    resource_id_of(&DRAWING).unwrap()
}

fn stamp() -> SyncRecord {
    SyncRecord::from_value(json!({
        "type": "annotation",
        "key": { "kind": "named", "page": page(), "name": "stamp" },
        "rev": { "n": 3, "session": "s" },
        "data": { "subtype": "stamp", "page": page(), "nm": "stamp", "reply": null, "contents": "approved" },
        "resources": { "appearance": drawing_id() },
    }))
}

fn deleted() -> SyncRecord {
    SyncRecord::from_value(json!({
        "type": "annotation",
        "key": { "kind": "base", "ref": { "kind": "baseIndex", "page": page(), "baseIndex": 0 } },
        "rev": { "n": 1, "session": "s" },
        "data": null,
        "owner": { "author": "Ann", "userId": "ann", "createdBy": "ann", "groupId": null },
        "resources": {},
    }))
}

fn resources() -> SyncResources {
    SyncResources::from([(drawing_id(), DRAWING.to_vec())])
}

fn base() -> SyncBase {
    SyncBase { sha256: "a".repeat(64), size_bytes: 1000, layer_sha256: None }
}

fn change() -> SyncChange {
    SyncChange::new(base(), "op-1".into(), vec![stamp(), deleted()], resources())
}

fn defaults() -> SyncTransferOptions {
    SyncTransferOptions::default()
}

fn with_limits(edit: impl FnOnce(&mut BundleLimits)) -> SyncTransferOptions {
    let mut limits = DEFAULT_BUNDLE_LIMITS;
    edit(&mut limits);
    SyncTransferOptions { limits: Some(limits) }
}

/// The JSON of a change with `edit` made to it.
fn edited(edit: impl FnOnce(&mut Value)) -> String {
    let mut value: Value =
        serde_json::from_str(&stringify_sync_change(&change(), defaults()).unwrap()).unwrap();
    edit(&mut value);
    json_text(&value)
}

#[track_caller]
fn assert_invalid<T: std::fmt::Debug>(result: Result<T, EngineError>) {
    let error = result.expect_err("refused");
    assert_eq!(error.code, EngineErrorCode::InvalidArg, "{error:?}");
}

#[track_caller]
fn assert_too_large<T: std::fmt::Debug>(result: Result<T, EngineError>, limit: &str) {
    let error = result.expect_err("refused");
    assert_eq!(error.code, EngineErrorCode::PayloadTooLarge, "{error:?}");
    let details = error.details.as_ref().expect("details");
    assert_eq!(details["limit"], json!(limit), "{error:?}");
}

/// The change without its bytes, as an author's in-memory input.
fn input_of(change: &SyncChange) -> Value {
    crate::sync::codec::change_envelope(change)
}

// ts: packages/engine/core/test/sync/codec.test.ts:66
#[test]
fn assert_sync_input_checks_both_in_memory_formats_and_refuses_a_partial_change_envelope() {
    let input = input_of(&change());
    let snapshot = json!({ "base": input["base"], "records": input["records"] });
    let bytes = resources();
    assert!(assert_sync_input(&input, Some(&bytes)).is_ok());
    assert!(assert_sync_input(&snapshot, Some(&bytes)).is_ok());
    let mut missing_version = snapshot.clone();
    missing_version["opId"] = json!("missing-version");
    assert_invalid(assert_sync_input(&missing_version, Some(&bytes)));
    assert_invalid(assert_sync_input(&snapshot, Some(&SyncResources::new())));
    let mut bad_base = snapshot.clone();
    bad_base["base"]["sha256"] = json!("bad");
    assert_invalid(assert_sync_input(&bad_base, Some(&bytes)));
    let mut many = snapshot.clone();
    many["records"] =
        Value::Array(vec![input["records"][0].clone(); DEFAULT_BUNDLE_LIMITS.items as usize + 1]);
    assert_too_large(assert_sync_input(&many, Some(&bytes)), "items");
}

// ts: packages/engine/core/test/sync/codec.test.ts:83
#[test]
fn stringify_and_parse_change_give_back_the_change_its_bytes_included() {
    let original = change();
    let text = stringify_sync_change(&original, defaults()).unwrap();
    assert_eq!(parse_sync_change(&text, defaults()).unwrap(), original);
}

// ts: packages/engine/core/test/sync/codec.test.ts:88
#[test]
fn stringify_and_parse_change_give_back_the_saved_layer_of_a_file_version_when_it_has_one() {
    let mut layered = change();
    layered.base.layer_sha256 = Some("b".repeat(64));
    let text = stringify_sync_change(&layered, defaults()).unwrap();
    assert_eq!(parse_sync_change(&text, defaults()).unwrap(), layered);
    let plain = stringify_sync_change(&change(), defaults()).unwrap();
    assert_eq!(parse_sync_change(&plain, defaults()).unwrap().base.layer_sha256, None);
    assert!(!plain.contains("layerSha256"));
}

type Edit = fn(&mut Value);

// ts: packages/engine/core/test/sync/codec.test.ts:97
#[test]
fn stringify_and_parse_change_refuse_text_that_is_no_change_of_this_format() {
    let cases: Vec<Edit> = vec![
        |value| value["format"] = json!("other"),
        |value| value["version"] = json!(2),
        |value| value["extra"] = json!(true),
        |value| value["base"] = json!({ "sha256": "nope", "sizeBytes": 1 }),
        |value| value["base"] = json!({ "sha256": "a".repeat(64), "sizeBytes": -1 }),
        |value| value["base"]["layerSha256"] = json!("nope"),
        |value| value["base"]["layerSha256"] = Value::Null,
        |value| value["base"]["layer"] = json!("b".repeat(64)),
        |value| value["opId"] = json!(""),
        |value| value["records"] = json!({}),
        |value| value["records"][0]["extra"] = json!(1),
        |value| value["records"][0]["type"] = json!("form-value"),
        |value| value["records"][0]["key"] = json!("named:3:stamp"),
        |value| value["records"][0]["rev"] = json!({ "n": "3", "session": "s" }),
        |value| value["records"][0]["rev"] = json!({ "n": 3 }),
        |value| value["records"][0]["data"] = json!({ "contents": "no subtype" }),
        |value| {
            let id = value["records"][0]["resources"]["appearance"].clone();
            value["records"][0]["resources"] = json!({ "sound": id });
        },
        |value| value["records"][0]["resources"] = json!({ "appearance": "sha256-nope" }),
        |value| {
            value["records"][1]["resources"] =
                json!({ "appearance": format!("sha256-{}", "b".repeat(64)) })
        },
        |value| value["records"][0]["resources"] = json!({}),
        |value| value["resources"] = json!({ "not-an-id": "AQID" }),
        |value| value["records"][0]["owner"] = value["records"][1]["owner"].clone(),
        |value| value["records"][1]["owner"] = json!({ "userId": "ann" }),
        |value| value["records"][1]["owner"]["extra"] = json!(1),
        |value| value["records"][1]["owner"]["groupId"] = json!(7),
    ];
    for (index, edit) in cases.into_iter().enumerate() {
        let text = edited(edit);
        let result = parse_sync_change(&text, defaults());
        assert!(result.is_err(), "case {index}: {text}");
        assert_invalid(result);
    }
    assert_invalid(parse_sync_change("not json", defaults()));
    assert_invalid(parse_sync_change("[]", defaults()));
}

// ts: packages/engine/core/test/sync/codec.test.ts:131
#[test]
fn stringify_and_parse_change_refuse_a_resource_whose_bytes_do_not_match_its_id_or_are_not_base64()
{
    let id = drawing_id();
    let wrong = edited(|value| value["resources"][&id] = json!("AAAA"));
    assert_invalid(parse_sync_change(&wrong, defaults()));
    let not_base64 = edited(|value| value["resources"][&id] = json!("***"));
    assert_invalid(parse_sync_change(&not_base64, defaults()));
}

// ts: packages/engine/core/test/sync/codec.test.ts:144
#[test]
fn stringify_and_parse_change_refuse_a_change_past_each_limit_before_decoding_anything() {
    let text = stringify_sync_change(&change(), defaults()).unwrap();
    assert_too_large(parse_sync_change(&text, with_limits(|l| l.items = 1)), "items");
    assert_too_large(parse_sync_change(&text, with_limits(|l| l.resources = 0)), "resources");
    assert_too_large(
        parse_sync_change(&text, with_limits(|l| l.manifest_bytes = 50)),
        "manifestBytes",
    );
    assert_too_large(
        parse_sync_change(&text, with_limits(|l| l.resource_bytes = 4)),
        "resourceBytes",
    );
    assert_too_large(
        parse_sync_change(&text, with_limits(|l| l.bundle_bytes = 300)),
        "bundleBytes",
    );
    // Too long to be within the limits: refused before it is parsed.
    let long = "x".repeat(2000);
    assert_too_large(
        parse_sync_change(
            &long,
            with_limits(|l| {
                l.bundle_bytes = 100;
                l.resources = 0;
            }),
        ),
        "bundleBytes",
    );
}

// ts: packages/engine/core/test/sync/codec.test.ts:169
#[test]
fn stringify_and_parse_change_write_no_change_that_a_parse_would_refuse_for_its_limits_or_shape() {
    let original = change();
    assert_too_large(stringify_sync_change(&original, with_limits(|l| l.items = 1)), "items");
    let mut bare = original.clone();
    bare.resources = SyncResources::new();
    assert_invalid(stringify_sync_change(&bare, defaults()));
}

fn named(name: &str) -> SyncKey {
    SyncKey::from_value(&json!({ "kind": "named", "page": page(), "name": name })).unwrap()
}

/// What an answer's text carries until the codec writes its envelope.
fn rows_of(answer: SyncAnswer) -> (Vec<SyncRecord>, Vec<SyncKey>, SyncResources) {
    (answer.records, answer.none, answer.resources)
}

// ts: packages/engine/core/test/sync/codec.test.ts:179
#[test]
fn stringify_and_parse_answer_give_back_the_answer_with_or_without_resources() {
    let SyncChange { records, resources, .. } = change();
    let answer = SyncAnswer::new(
        base(),
        "submission".into(),
        records.clone(),
        vec![named("gone")],
        resources,
    );
    let text = stringify_sync_answer(&answer, defaults()).unwrap();
    assert_eq!(rows_of(parse_sync_answer(&text, defaults()).unwrap()), rows_of(answer));
    let bare = json_text(&json!({ "records": [records[1].as_value()], "none": [] }));
    assert_eq!(
        rows_of(parse_sync_answer(&bare, defaults()).unwrap()),
        (vec![records[1].clone()], vec![], SyncResources::new())
    );
}

// ts: packages/engine/core/test/sync/codec.test.ts:187
#[test]
fn stringify_and_parse_answer_refuse_a_none_that_is_no_key_and_count_it_toward_the_items_limit() {
    let text = json_text(&json!({ "records": [], "none": ["named:3:x"] }));
    assert_invalid(parse_sync_answer(&text, defaults()));
    let none = json!([named("a").to_value(), named("b").to_value()]);
    let text = json_text(&json!({ "records": [], "none": none }));
    assert_too_large(parse_sync_answer(&text, with_limits(|l| l.items = 1)), "items");
}
