//! Port of `packages/engine/core/test/sync/codec.test.ts`.

use serde_json::{Map, Value, json};

use crate::error::{EngineError, EngineErrorCode};
use crate::features::transfer::bundle::resource_id_of;
use crate::features::transfer::codec::{from_base64, to_base64};
use crate::features::transfer::limits::{BundleLimits, DEFAULT_BUNDLE_LIMITS};
use crate::sync::codec::{
    SyncInputCheck, assert_sync_answer, assert_sync_input, json_text, manifest_bytes_of,
};
use crate::sync::{
    SyncAnswer, SyncBase, SyncChange, SyncKey, SyncRecord, SyncResources, SyncSnapshot,
    SyncTransferOptions, parse_sync_answer, parse_sync_change, parse_sync_snapshot,
    split_sync_snapshot, stringify_sync_answer, stringify_sync_change, stringify_sync_snapshot,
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

fn snapshot_of(records: Vec<SyncRecord>, resources: SyncResources) -> SyncSnapshot {
    SyncSnapshot { base: base(), records, resources }
}

fn defaults() -> SyncTransferOptions {
    SyncTransferOptions::default()
}

fn with_limits(edit: impl FnOnce(&mut BundleLimits)) -> SyncTransferOptions {
    let mut limits = DEFAULT_BUNDLE_LIMITS;
    edit(&mut limits);
    SyncTransferOptions { limits: Some(limits) }
}

/// The limits with the one named `limit` set to `max`.
fn limit_at(limit: &str, max: u64) -> BundleLimits {
    let mut limits = DEFAULT_BUNDLE_LIMITS;
    match limit {
        "items" => limits.items = max,
        "resources" => limits.resources = max,
        "manifestBytes" => limits.manifest_bytes = max,
        "resourceBytes" => limits.resource_bytes = max,
        "bundleBytes" => limits.bundle_bytes = max,
        _ => unreachable!("{limit}"),
    }
    limits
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

/// Refused as a version this build doesn't read: `details` exactly
/// `{ reason: 'unsupported-version', expected: 1, received: 2 }`.
#[track_caller]
fn assert_unsupported_version<T: std::fmt::Debug>(result: Result<T, EngineError>) {
    let error = result.expect_err("refused");
    assert_eq!(error.code, EngineErrorCode::InvalidArg, "{error:?}");
    assert_eq!(
        error.details,
        Some(json!({ "reason": "unsupported-version", "expected": 1, "received": 2 })),
        "{error:?}"
    );
}

/// The change without its bytes, as an author's in-memory input.
fn input_of(change: &SyncChange) -> Value {
    crate::sync::codec::change_envelope(change)
}

/// A snapshot without its bytes, as an in-memory input.
fn snapshot_input_of(snapshot: &SyncSnapshot) -> Value {
    json!({
        "base": serde_json::to_value(&snapshot.base).unwrap(),
        "records": snapshot.records.iter().map(SyncRecord::as_value).collect::<Vec<_>>(),
    })
}

fn values_of(records: &[SyncRecord]) -> Vec<Value> {
    records.iter().map(|record| record.as_value().clone()).collect()
}

// ts: packages/engine/core/test/sync/codec.test.ts:70
#[test]
fn assert_sync_input_bounds_a_trusted_transfer_while_leaving_individual_record_decisions_to_the_planner()
 {
    let mut input = input_of(&change());
    input["records"][0]["type"] = json!("unknown");
    input["records"] = json!([input["records"][0].clone()]);
    assert!(assert_sync_input(&input, Some(&resources()), SyncInputCheck::Envelope).is_ok());
    let chunk = vec![0u8; 1024 * 1024];
    let many: SyncResources =
        (0..51).map(|n| (format!("sha256-{n:064x}"), chunk.clone())).collect();
    assert_too_large(
        assert_sync_input(&input_of(&change()), Some(&many), SyncInputCheck::Envelope),
        "bundleBytes",
    );
}

// ts: packages/engine/core/test/sync/codec.test.ts:83
#[test]
fn assert_sync_input_identifies_an_unsupported_version_before_checking_version_specific_fields() {
    // A typed change has no field `extra`; the version alone is enough.
    let mut future = change();
    future.version = 2;
    assert_unsupported_version(stringify_sync_change(&future, defaults()));
    let text = json!({ "format": "embedpdf/sync", "version": 2, "extra": true });
    assert_unsupported_version(parse_sync_change(&json_text(&text), defaults()));
    let mut answer =
        SyncAnswer::new(base(), "submission".into(), vec![], vec![], SyncResources::new());
    answer.version = 2;
    assert_unsupported_version(stringify_sync_answer(&answer, defaults()));
    let text = json!({ "format": "embedpdf/sync-answer", "version": 2, "extra": true });
    assert_unsupported_version(parse_sync_answer(&json_text(&text), defaults()));
}

// ts: packages/engine/core/test/sync/codec.test.ts:96
#[test]
fn assert_sync_input_checks_both_in_memory_formats_and_refuses_a_partial_change_envelope() {
    let input = input_of(&change());
    let snapshot = json!({ "base": input["base"], "records": input["records"] });
    let bytes = resources();
    let manifest = SyncInputCheck::Manifest;
    assert!(assert_sync_input(&input, Some(&bytes), manifest).is_ok());
    assert!(assert_sync_input(&snapshot, Some(&bytes), manifest).is_ok());
    let mut missing_version = snapshot.clone();
    missing_version["opId"] = json!("missing-version");
    assert_invalid(assert_sync_input(&missing_version, Some(&bytes), manifest));
    assert_invalid(assert_sync_input(&snapshot, Some(&SyncResources::new()), manifest));
    let mut bad_base = snapshot.clone();
    bad_base["base"]["sha256"] = json!("bad");
    assert_invalid(assert_sync_input(&bad_base, Some(&bytes), manifest));
    let mut many = snapshot.clone();
    many["records"] =
        Value::Array(vec![input["records"][0].clone(); DEFAULT_BUNDLE_LIMITS.items as usize + 1]);
    assert_too_large(assert_sync_input(&many, Some(&bytes), manifest), "items");
}

// ts: packages/engine/core/test/sync/codec.test.ts:113
#[test]
fn stringify_and_parse_change_give_back_the_change_its_bytes_included() {
    let original = change();
    let text = stringify_sync_change(&original, defaults()).unwrap();
    assert_eq!(parse_sync_change(&text, defaults()).unwrap(), original);
}

// ts: packages/engine/core/test/sync/codec.test.ts:118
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

// ts: packages/engine/core/test/sync/codec.test.ts:127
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

// ts: packages/engine/core/test/sync/codec.test.ts:161
#[test]
fn stringify_and_parse_change_refuse_a_resource_whose_bytes_do_not_match_its_id_or_are_not_base64()
{
    let id = drawing_id();
    let wrong = edited(|value| value["resources"][&id] = json!("AAAA"));
    assert_invalid(parse_sync_change(&wrong, defaults()));
    let not_base64 = edited(|value| value["resources"][&id] = json!("***"));
    assert_invalid(parse_sync_change(&not_base64, defaults()));
}

// ts: packages/engine/core/test/sync/codec.test.ts:174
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

// ts: packages/engine/core/test/sync/codec.test.ts:199
#[test]
fn stringify_and_parse_change_write_no_change_that_a_parse_would_refuse_for_its_limits_or_shape() {
    let original = change();
    assert_too_large(stringify_sync_change(&original, with_limits(|l| l.items = 1)), "items");
    let mut bare = original.clone();
    bare.resources = SyncResources::new();
    assert_invalid(stringify_sync_change(&bare, defaults()));
}

// ts: packages/engine/core/test/sync/codec.test.ts:209
#[test]
fn split_sync_snapshot_keeps_an_empty_snapshot_and_validates_the_whole_input() {
    let empty = snapshot_of(vec![], SyncResources::new());
    assert_eq!(split_sync_snapshot(&empty, defaults()).unwrap(), vec![empty.clone()]);
    assert_invalid(split_sync_snapshot(&snapshot_of(vec![], resources()), defaults()));
    let SyncChange { records, .. } = change();
    assert_invalid(split_sync_snapshot(&snapshot_of(records, SyncResources::new()), defaults()));
    // Upstream's `{ ...empty, opId: 'wrong' }` has no typed form here.
}

/// The stamp under a named key `name`, with `nm` the same.
fn stamp_named(name: &str) -> SyncRecord {
    let mut value = stamp().as_value().clone();
    value["key"] = json!({ "kind": "named", "page": page(), "name": name });
    value["data"]["nm"] = json!(name);
    SyncRecord::from_value(value)
}

// ts: packages/engine/core/test/sync/codec.test.ts:218
#[test]
fn split_sync_snapshot_packs_exactly_to_the_utf_8_limit_including_commas_and_counts_a_shared_file_once_per_part()
 {
    let rows: Vec<SyncRecord> = ["π", "雪", "🌍"].into_iter().map(stamp_named).collect();
    let first = rows[..2].to_vec();
    let size = manifest_bytes_of(&json!({ "records": values_of(&first), "none": [] }));
    let input = snapshot_of(rows.clone(), resources());
    let bounds: [fn(&mut BundleLimits, u64); 3] = [
        |l, _| l.items = 2,
        |l, size| l.manifest_bytes = size,
        |l, size| l.bundle_bytes = size + DRAWING.len() as u64,
    ];
    for bound in bounds {
        let options = with_limits(|l| bound(l, size));
        let parts = split_sync_snapshot(&input, options).unwrap();
        let records: Vec<Vec<SyncRecord>> = parts.iter().map(|p| p.records.clone()).collect();
        assert_eq!(records, vec![first.clone(), rows[2..].to_vec()]);
        for part in &parts {
            assert_eq!(part.base, base());
            assert_eq!(part.resources.values().next().unwrap(), &DRAWING.to_vec());
            let text = stringify_sync_snapshot(part, options).unwrap();
            assert_eq!(&parse_sync_snapshot(&text, options).unwrap(), part);
        }
    }
    let options = with_limits(|l| l.manifest_bytes = size - 1);
    assert_eq!(split_sync_snapshot(&input, options).unwrap().len(), 3);
}

// ts: packages/engine/core/test/sync/codec.test.ts:249
#[test]
fn split_sync_snapshot_restarts_the_resource_set_at_each_boundary_and_omits_unused_files() {
    let SyncChange { records, resources, .. } = change();
    let other = vec![9u8];
    let id = resource_id_of(&other).unwrap();
    let mut next = records[0].as_value().clone();
    next["resources"] = json!({ "appearance": id });
    let next = SyncRecord::from_value(next);
    let mut all = resources.clone();
    all.insert(id.clone(), other.clone());
    let mut every = records.clone();
    every.push(next.clone());
    let parts =
        split_sync_snapshot(&snapshot_of(every, all), with_limits(|l| l.resources = 1)).unwrap();
    assert_eq!(
        parts,
        vec![
            snapshot_of(records, resources),
            snapshot_of(vec![next], SyncResources::from([(id, other)])),
        ]
    );
}

// ts: packages/engine/core/test/sync/codec.test.ts:265
#[test]
fn split_sync_snapshot_fails_before_returning_parts_when_a_row_alone_exceeds_each_limit() {
    for limit in ["items", "resources", "manifestBytes", "resourceBytes", "bundleBytes"] {
        let SyncChange { mut records, resources, .. } = change();
        records.reverse();
        let options = SyncTransferOptions { limits: Some(limit_at(limit, 0)) };
        assert_too_large(split_sync_snapshot(&snapshot_of(records, resources), options), limit);
    }
}

// ts: packages/engine/core/test/sync/codec.test.ts:278
#[test]
fn stringify_and_parse_snapshot_round_trips_an_empty_snapshot_and_a_saved_layer_with_shared_bytes_and_a_deletion()
 {
    let empty = snapshot_of(vec![], SyncResources::new());
    let text = stringify_sync_snapshot(&empty, defaults()).unwrap();
    assert_eq!(parse_sync_snapshot(&text, defaults()).unwrap(), empty);
    let second = stamp_named("second");
    let mut layered = base();
    layered.layer_sha256 = Some("b".repeat(64));
    let snapshot = SyncSnapshot {
        base: layered,
        records: vec![stamp(), second, deleted()],
        resources: resources(),
    };
    let text = stringify_sync_snapshot(&snapshot, defaults()).unwrap();
    let mut encoded = Map::new();
    encoded.insert(drawing_id(), json!("AQIDBAU="));
    assert_eq!(
        serde_json::from_str::<Value>(&text).unwrap(),
        json!({
            "format": "embedpdf/sync-snapshot",
            "version": 1,
            "base": serde_json::to_value(&snapshot.base).unwrap(),
            "records": values_of(&snapshot.records),
            "resources": encoded,
        })
    );
    let parsed = parse_sync_snapshot(&text, defaults()).unwrap();
    assert_eq!(parsed, snapshot);
    assert!(
        assert_sync_input(
            &snapshot_input_of(&parsed),
            Some(&parsed.resources),
            SyncInputCheck::Manifest
        )
        .is_ok()
    );
    // Upstream's field list and fresh byte arrays are what a typed snapshot
    // gives by construction.
}

// ts: packages/engine/core/test/sync/codec.test.ts:307
#[test]
fn stringify_and_parse_snapshot_reports_an_unsupported_version_before_reading_records_or_resources()
{
    let future = json!({
        "format": "embedpdf/sync-snapshot",
        "version": 2,
        "base": serde_json::to_value(base()).unwrap(),
        "records": [{ "type": "form-value" }],
    });
    let mut with_resources = future.clone();
    with_resources["resources"] = json!({});
    let mut extra = future;
    extra["extra"] = json!(true);
    for message in [with_resources, extra] {
        assert_unsupported_version(parse_sync_snapshot(&json_text(&message), defaults()));
    }
}

// ts: packages/engine/core/test/sync/codec.test.ts:326
#[test]
fn stringify_and_parse_snapshot_requires_a_valid_snapshot_header_only_in_json() {
    let format = "embedpdf/sync-snapshot";
    let headers = [
        json!({}),
        json!({ "format": format }),
        json!({ "version": 1 }),
        json!({ "format": "embedpdf/sync-answer", "version": 1 }),
        json!({ "format": format, "version": null }),
        json!({ "format": format, "version": "1" }),
        json!({ "format": format, "version": 1.5 }),
    ];
    for header in headers {
        let mut value = header.clone();
        value["base"] = serde_json::to_value(base()).unwrap();
        value["records"] = json!([]);
        value["resources"] = json!({});
        let error = parse_sync_snapshot(&json_text(&value), defaults()).unwrap_err();
        assert_eq!(error.code, EngineErrorCode::InvalidArg, "{header}: {error:?}");
        assert!(error.details.as_ref().is_none_or(|d| d.get("reason").is_none()), "{error:?}");
    }
    // A typed snapshot carries no header, so upstream's
    // `stringifySyncSnapshot(tagged)` has no form here.
    let tagged = json!({
        "format": format,
        "version": 1,
        "base": serde_json::to_value(base()).unwrap(),
        "records": [],
    });
    let none = SyncResources::new();
    assert_invalid(assert_sync_input(&tagged, Some(&none), SyncInputCheck::Manifest));
    let mut unknown_format = tagged;
    unknown_format["format"] = json!("other");
    let error =
        assert_sync_input(&unknown_format, Some(&none), SyncInputCheck::Manifest).unwrap_err();
    assert!(error.message.contains("sync change: unknown format"), "{error:?}");
}

// ts: packages/engine/core/test/sync/codec.test.ts:350
#[test]
fn stringify_and_parse_snapshot_requires_exactly_the_named_bytes_and_keeps_change_and_answer_fields_out()
 {
    let original = change();
    let snapshot = snapshot_of(original.records.clone(), original.resources.clone());
    let text = stringify_sync_snapshot(&snapshot, defaults()).unwrap();
    let json: Value = serde_json::from_str(&text).unwrap();
    let mut invalid_base = serde_json::to_value(base()).unwrap();
    invalid_base["sha256"] = json!("invalid");
    let mut keyless = original.records[0].as_value().clone();
    keyless["key"] = Value::Null;
    let edits = [
        ("resources", json!({})),
        ("records", json!([])),
        ("opId", json!("op-1")),
        ("submissionId", json!("sub-1")),
        ("none", json!([])),
        ("base", invalid_base.clone()),
        ("records", json!([keyless.clone()])),
    ];
    for (field, edit) in edits {
        let mut value = json.clone();
        value[field] = edit;
        assert_invalid(parse_sync_snapshot(&json_text(&value), defaults()));
    }
    // The edits a typed snapshot can carry; `opId`, `submissionId` and
    // `none` it cannot.
    let typed = [
        snapshot_of(snapshot.records.clone(), SyncResources::new()),
        snapshot_of(vec![], snapshot.resources.clone()),
        SyncSnapshot {
            base: serde_json::from_value(json!({ "sha256": "invalid", "sizeBytes": 1000 }))
                .unwrap(),
            ..snapshot.clone()
        },
        snapshot_of(vec![SyncRecord::from_value(keyless)], snapshot.resources.clone()),
    ];
    for edited in typed {
        assert_invalid(stringify_sync_snapshot(&edited, defaults()));
    }
    let change_text = stringify_sync_change(&original, defaults()).unwrap();
    assert_invalid(parse_sync_snapshot(&change_text, defaults()));
    // `stringifySyncSnapshot(original)` passes a change for a snapshot,
    // which the types here rule out.
    assert_invalid(parse_sync_snapshot("bad json", defaults()));
}

// ts: packages/engine/core/test/sync/codec.test.ts:374
#[test]
fn stringify_and_parse_snapshot_checks_resource_encoding_and_content_against_the_hash() {
    let SyncChange { records, resources, .. } = change();
    let id = drawing_id();
    let text = stringify_sync_snapshot(&snapshot_of(records, resources), defaults()).unwrap();
    let mut json: Value = serde_json::from_str(&text).unwrap();
    for wrong in [json!("***"), json!("AAAA"), json!([1, 2, 3, 4, 5])] {
        json["resources"][&id] = wrong;
        assert_invalid(parse_sync_snapshot(&json_text(&json), defaults()));
    }
    // Upstream's last line hands stringify base64 for bytes, which the
    // types here rule out.
}

// ts: packages/engine/core/test/sync/codec.test.ts:385
#[test]
fn stringify_and_parse_snapshot_checks_each_limit_on_both_sides_of_the_transfer() {
    for limit in ["items", "resources", "manifestBytes", "resourceBytes", "bundleBytes"] {
        let SyncChange { records, resources, .. } = change();
        let snapshot = snapshot_of(records, resources);
        let text = stringify_sync_snapshot(&snapshot, defaults()).unwrap();
        let options = SyncTransferOptions { limits: Some(limit_at(limit, 0)) };
        assert_too_large(stringify_sync_snapshot(&snapshot, options), limit);
        assert_too_large(parse_sync_snapshot(&text, options), limit);
    }
}

fn named(name: &str) -> SyncKey {
    SyncKey::from_value(&json!({ "kind": "named", "page": page(), "name": name })).unwrap()
}

/// The answers' envelope: `submission-1` on a file version with a saved
/// layer.
fn answer_of(records: Vec<SyncRecord>, none: Vec<SyncKey>, resources: SyncResources) -> SyncAnswer {
    let base =
        SyncBase { sha256: "a".repeat(64), size_bytes: 1000, layer_sha256: Some("b".repeat(64)) };
    SyncAnswer::new(base, "submission-1".into(), records, none, resources)
}

/// An answer as JSON, written without any check, so a malformed one can be
/// read.
fn answer_json(answer: &SyncAnswer) -> Value {
    let encoded: Map<String, Value> = answer
        .resources
        .iter()
        .map(|(id, bytes)| (id.clone(), Value::String(to_base64(bytes))))
        .collect();
    json!({
        "format": answer.format,
        "version": answer.version,
        "base": serde_json::to_value(&answer.base).unwrap(),
        "submissionId": answer.submission_id,
        "records": values_of(&answer.records),
        "none": answer.none.iter().map(SyncKey::to_value).collect::<Vec<_>>(),
        "resources": encoded,
    })
}

/// The typed answer a JSON answer stands for, if it has one: none without
/// a base or resources.
fn typed_answer(value: &Value) -> Option<SyncAnswer> {
    let base = serde_json::from_value(value.get("base")?.clone()).ok()?;
    let resources = value
        .get("resources")?
        .as_object()?
        .iter()
        .map(|(id, text)| (id.clone(), from_base64(text.as_str().unwrap()).unwrap()))
        .collect();
    Some(SyncAnswer {
        format: value["format"].as_str()?.to_owned(),
        version: value["version"].as_u64()? as u32,
        base,
        submission_id: value["submissionId"].as_str()?.to_owned(),
        records: value["records"].as_array()?.iter().cloned().map(SyncRecord::from_value).collect(),
        none: value["none"]
            .as_array()?
            .iter()
            .map(|key| SyncKey::from_value(key).unwrap())
            .collect(),
        resources,
    })
}

// ts: packages/engine/core/test/sync/codec.test.ts:406
#[test]
fn stringify_and_parse_answer_verifies_supplied_bytes_and_leaves_resolution_of_references_to_the_pending_submission()
 {
    let SyncChange { records, resources, .. } = change();
    let answer = answer_of(records, vec![named("gone")], resources.clone());
    let text = stringify_sync_answer(&answer, defaults()).unwrap();
    assert_eq!(parse_sync_answer(&text, defaults()).unwrap(), answer);
    let reference = SyncAnswer { resources: SyncResources::new(), ..answer.clone() };
    let text = stringify_sync_answer(&reference, defaults()).unwrap();
    assert_eq!(parse_sync_answer(&text, defaults()).unwrap(), reference);
    assert_invalid(assert_sync_answer(
        &reference,
        &DEFAULT_BUNDLE_LIMITS,
        Some(&SyncResources::new()),
    ));
    assert!(assert_sync_answer(&reference, &DEFAULT_BUNDLE_LIMITS, Some(&resources)).is_ok());
    assert_too_large(
        assert_sync_answer(
            &reference,
            &limit_at("resourceBytes", DRAWING.len() as u64 - 1),
            Some(&resources),
        ),
        "resourceBytes",
    );
    let mut corrupt: Value =
        serde_json::from_str(&stringify_sync_answer(&answer, defaults()).unwrap()).unwrap();
    corrupt["resources"][&drawing_id()] = json!("AAAA");
    assert_invalid(parse_sync_answer(&json_text(&corrupt), defaults()));
}

// ts: packages/engine/core/test/sync/codec.test.ts:431
#[test]
fn stringify_and_parse_answer_requires_a_valid_base_id_and_distinct_results_in_both_direct_calls_and_json()
 {
    let records = values_of(&change().records);
    let key = records[0]["key"].clone();
    let valid = answer_json(&answer_of(change().records, vec![], SyncResources::new()));
    // Each case below is refused for its edit alone.
    assert!(parse_sync_answer(&json_text(&valid), defaults()).is_ok());
    let with = |field: &str, value: Value| {
        let mut record = records[0].clone();
        record[field] = value;
        json!([record])
    };
    let mut invalid_rev = records[0].clone();
    invalid_rev["rev"] = json!({ "n": 0, "session": "s" });
    let mut deletion = records[1].clone();
    deletion["resources"] = records[0]["resources"].clone();
    let mut unknown = records[0].clone();
    unknown["data"]["subtype"] = json!("unknown");
    let cases: Vec<(&str, Option<Value>)> = vec![
        ("format", Some(json!("other"))),
        ("version", Some(json!(2))),
        ("submissionId", Some(json!(""))),
        // `{ base: undefined }` and `{ resources: undefined }`: JSON only.
        ("base", None),
        ("resources", None),
        ("none", Some(json!([key]))),
        ("records-none", Some(json!([key, key]))),
        ("records", Some(json!([records[0], records[0]]))),
        ("records", Some(json!([invalid_rev]))),
        ("records", Some(json!([deletion]))),
        ("records", Some(with("resources", json!({})))),
        (
            "records",
            Some(with("resources", json!({ "file": records[0]["resources"]["appearance"] }))),
        ),
        ("records", Some(json!([unknown]))),
    ];
    for (field, edit) in cases {
        let mut answer = valid.clone();
        match (field, edit) {
            ("records-none", Some(none)) => {
                answer["records"] = json!([]);
                answer["none"] = none;
            }
            (field, Some(value)) => answer[field] = value,
            (field, None) => {
                answer.as_object_mut().unwrap().remove(field);
            }
        }
        if let Some(typed) = typed_answer(&answer) {
            assert_invalid(assert_sync_answer(&typed, &DEFAULT_BUNDLE_LIMITS, None));
        }
        let result = parse_sync_answer(&json_text(&answer), defaults());
        assert!(result.is_err(), "{answer}");
        assert_invalid(result);
    }
}

// ts: packages/engine/core/test/sync/codec.test.ts:456
#[test]
fn stringify_and_parse_answer_refuses_invalid_keys_and_counts_none_toward_the_items_limit() {
    let answer = answer_json(&answer_of(vec![], vec![], SyncResources::new()));
    let mut text_key = answer.clone();
    text_key["none"] = json!(["named:3:x"]);
    assert_invalid(parse_sync_answer(&json_text(&text_key), defaults()));
    let mut two = answer;
    two["none"] = json!([named("a").to_value(), named("b").to_value()]);
    assert_too_large(parse_sync_answer(&json_text(&two), with_limits(|l| l.items = 1)), "items");
}

/// Upstream passes the parse error as the `cause` of its `InvalidArg`, and
/// `EngineError.toJSON` leaves the cause out, so the serialized error is the
/// code and the message alone, for each of the three readers.
// ts: packages/engine/core/src/sync/codec.ts:283
// ts: packages/engine/core/src/errors/EngineError.ts:37
#[test]
fn a_text_that_is_not_json_is_refused_with_no_details() {
    let wire = |result: Result<(), EngineError>| result.unwrap_err().to_wire();
    assert_eq!(
        wire(parse_sync_change("{", defaults()).map(drop)),
        json!({ "code": "InvalidArg", "message": "the text is not a sync change" })
    );
    assert_eq!(
        wire(parse_sync_snapshot("{", defaults()).map(drop)),
        json!({ "code": "InvalidArg", "message": "the text is not a sync snapshot" })
    );
    assert_eq!(
        wire(parse_sync_answer("{", defaults()).map(drop)),
        json!({ "code": "InvalidArg", "message": "the text is not a sync answer" })
    );
}
