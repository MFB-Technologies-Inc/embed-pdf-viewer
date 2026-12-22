//! Port of `packages/engine/core/test/sync/checkpoint.test.ts`.
//!
//! Upstream's buffer identity and `subarray` isolation asserts
//! (checkpoint.test.ts:141-145) are JavaScript object identity; a
//! [`SyncResources`] owns its bytes, so only the order and the bytes are
//! ported.

use std::path::Path;
use std::rc::Rc;

use indexmap::indexmap;
use serde_json::{Value, json};

use crate::error::{EngineError, EngineErrorCode};
use crate::features::transfer::bundle::resource_id_of;
use crate::features::transfer::limits::DEFAULT_BUNDLE_LIMITS;
use crate::identity::PageRef;
use crate::sync::answer::{SyncAnswerInput, plan_sync_answer};
use crate::sync::checkpoint::{
    PositionedSyncSubmission, SyncCheckpoint, SyncCheckpointScope, sync_checkpoint_of,
};
use crate::sync::codec::{change_envelope, json_text};
use crate::sync::plan::SyncWrite;
use crate::sync::read_checkpoint::{
    CheckedSyncCheckpoint, SyncCheckpointContext, plan_sync_checkpoint, read_sync_checkpoint,
};
use crate::sync::state::{
    SyncDocumentView, SyncOrdering, SyncServerState, SyncShown, SyncUnansweredWrite,
    empty_sync_state, highest_seen_of,
};
use crate::sync::{
    SyncAnswerRows, SyncBase, SyncChange, SyncRecord, SyncResources, SyncRevision, SyncSubmission,
    SyncTransferOptions, encode_sync_key, parse_sync_change, stringify_sync_change,
};

/// The submission of a published server example (`fixture`).
fn fixture(name: &str) -> SyncSubmission {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../packages/engine/core/fixtures/sync")
        .join(format!("{name}.json"));
    let text =
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    let input: Value = serde_json::from_str(&text).unwrap();
    let submission = &input["input"]["submission"];
    let change =
        parse_sync_change(&json_text(&submission["change"]), SyncTransferOptions::default())
            .unwrap();
    SyncSubmission { submission_id: submission["submissionId"].as_str().unwrap().into(), change }
}

fn creation() -> SyncSubmission {
    fixture("creation")
}

fn attachment() -> SyncSubmission {
    fixture("resource-reuse")
}

fn base() -> SyncBase {
    creation().change.base
}

fn row() -> SyncRecord {
    creation().change.records[0].clone()
}

fn key() -> String {
    encode_sync_key(row().key().unwrap())
}

fn has_page(page: PageRef) -> bool {
    page.object_number().get() == 3
}

fn came_with_file(_: &str) -> bool {
    false
}

/// `context`, for writer `ann` on the creation example's file.
fn context_of(base: SyncBase, user_id: &str) -> SyncCheckpointContext<'static> {
    SyncCheckpointContext {
        scope: SyncCheckpointScope { base, user_id: user_id.into() },
        has_page: &has_page,
        came_with_file: &came_with_file,
    }
}

fn context() -> SyncCheckpointContext<'static> {
    context_of(base(), "ann")
}

/// `document`: a document that shows nothing and has no file annotations.
struct Empty;

impl SyncDocumentView for Empty {
    fn shown_of(&self, _: &str) -> Option<SyncShown> {
        None
    }
    fn linked_to(&self, _: &str) -> Vec<String> {
        Vec::new()
    }
    fn came_with_file(&self, _: &str) -> bool {
        false
    }
    fn file_of(&self, _: &str) -> Option<SyncShown> {
        None
    }
}

fn revise(n: f64, contents: &str) -> SyncRecord {
    let row = row();
    let mut data = row.data().cloned().unwrap();
    data.insert("contents".into(), json!(contents));
    row.with("rev", SyncRevision { n, session: "writer".into() }.to_value())
        .with("data", Value::Object(data))
}

fn named_key(name: &str) -> Value {
    json!({ "kind": "named", "page": row().data().unwrap()["page"], "name": name })
}

/// `change` with `records` instead.
fn with_records(change: &SyncChange, records: Vec<SyncRecord>) -> SyncChange {
    SyncChange { records, ..change.clone() }
}

fn no_bytes(_: &[&SyncRecord]) -> Result<SyncResources, EngineError> {
    Ok(SyncResources::new())
}

fn saved() -> SyncCheckpoint {
    let first = revise(1.0, "first");
    let second = revise(2.0, "second");
    let visible = revise(3.0, "visible");
    let confirmed = revise(9.0, "confirmed");
    let key = key();
    let mut state = empty_sync_state(SyncOrdering::Server);
    state.records.insert(key.clone(), Rc::new(visible));
    state.server = Some(SyncServerState {
        kept_aside: indexmap! { key.clone() => Rc::new(confirmed) },
        unanswered: indexmap! { key => vec![
            SyncUnansweredWrite { submission_id: "a".into(), rev: first.rev().unwrap().clone() },
            SyncUnansweredWrite { submission_id: "b".into(), rev: second.rev().unwrap().clone() },
        ] },
    });
    let change = creation().change;
    let submissions: Vec<PositionedSyncSubmission> = [first, second]
        .into_iter()
        .enumerate()
        .map(|(i, record)| PositionedSyncSubmission {
            position: i as u64 * 5,
            submission: SyncSubmission {
                submission_id: if i > 0 { "b" } else { "a" }.into(),
                change: with_records(&change, vec![record]),
            },
        })
        .collect();
    sync_checkpoint_of(&context().scope, "generation", &state, &submissions, &mut no_bytes, None)
        .unwrap()
}

/// `{ ...copy, ...fields }`: the checkpoint as storage reads it, without
/// its bytes, with `fields` replaced.
fn spread(copy: &SyncCheckpoint, fields: Value) -> Value {
    let mut value = copy.to_value();
    for (field, field_value) in fields.as_object().unwrap() {
        value[field] = field_value.clone();
    }
    value
}

fn read(input: &Value, resources: &SyncResources) -> Result<CheckedSyncCheckpoint, EngineError> {
    read_sync_checkpoint(input, Some(resources), &context())
}

fn read_copy(copy: &SyncCheckpoint) -> Result<CheckedSyncCheckpoint, EngineError> {
    read(&copy.to_value(), &copy.resources)
}

fn records_value(records: &[SyncRecord]) -> Value {
    Value::Array(records.iter().map(|record| record.as_value().clone()).collect())
}

fn contents_of(record: &SyncRecord) -> Value {
    record.data().unwrap()["contents"].clone()
}

fn expect_err(result: Result<CheckedSyncCheckpoint, EngineError>) -> EngineError {
    match result {
        Err(error) => error,
        Ok(_) => panic!("expected the checkpoint to be refused"),
    }
}

// ts: packages/engine/core/test/sync/checkpoint.test.ts:87
#[test]
fn keeps_visible_confirmed_and_submitted_values_separate_through_late_answers() {
    let key = key();
    let restored = read_copy(&saved()).unwrap();
    assert_eq!(contents_of(&restored.effective[0]), json!("visible"));
    let op_ids: Vec<&str> =
        restored.pending.iter().map(|entry| entry.submission.change.op_id.as_str()).collect();
    assert_eq!(op_ids, ["edit", "edit"]);
    let ids: Vec<&str> =
        restored.server.unanswered[&key].iter().map(|entry| entry.submission_id.as_str()).collect();
    assert_eq!(ids, ["a", "b"]);
    let mut state = empty_sync_state(SyncOrdering::Client);
    state.records.insert(key.clone(), restored.effective[0].clone());
    state.server = Some(restored.server.clone());
    assert_eq!(highest_seen_of(&state, &key), 9.0);
    let keys = [row().key().unwrap().clone()];
    let answer = || SyncAnswerRows { records: &[], none: &keys };
    let plan = plan_sync_answer(SyncAnswerInput {
        state: &state,
        document: &Empty,
        keys: &keys,
        submission_id: "b",
        answer: answer(),
        limits: None,
    })
    .unwrap();
    assert!(plan.writes.is_empty());
    let mut next = state.clone();
    next.server = plan.pending.server.clone();
    let last = plan_sync_answer(SyncAnswerInput {
        state: &next,
        document: &Empty,
        keys: &keys,
        submission_id: "a",
        answer: answer(),
        limits: None,
    })
    .unwrap();
    let accepted = last.accepted[&key].as_ref().unwrap();
    assert_eq!(contents_of(accepted), json!("confirmed"));
    let server = last.pending.server.unwrap();
    assert_eq!(server.unanswered.len(), 0);
    assert_eq!(server.kept_aside.len(), 0);
}

// ts: packages/engine/core/test/sync/checkpoint.test.ts:116
#[test]
fn preserves_the_original_request_including_resource_order_and_shares_one_detached_copy_per_hash() {
    let attachment = attachment().change;
    let file = attachment.records[0].clone();
    let next = vec![9u8, 8, 7];
    let id = resource_id_of(&next).unwrap();
    let other = file.with("key", named_key("other")).with("resources", json!({ "file": id }));
    let records = vec![file.clone(), other];
    let mut resources = SyncResources::new();
    resources.insert(id.clone(), next.clone());
    resources.extend(attachment.resources.clone());
    let change =
        SyncChange { records: records.clone(), resources: resources.clone(), ..attachment.clone() };
    let mut state = empty_sync_state(SyncOrdering::Server);
    for record in &records {
        state.records.insert(encode_sync_key(record.key().unwrap()), Rc::new(record.clone()));
    }
    let submissions = [PositionedSyncSubmission {
        position: 7,
        submission: SyncSubmission { submission_id: "a".into(), change: change.clone() },
    }];
    let copy = sync_checkpoint_of(
        &context().scope,
        "one",
        &state,
        &submissions,
        &mut |_| Ok(resources.clone()),
        None,
    )
    .unwrap();
    let restored = read_copy(&copy).unwrap();
    let options = SyncTransferOptions::default;
    assert_eq!(
        stringify_sync_change(&restored.pending[0].submission.change, options()).unwrap(),
        stringify_sync_change(&change, options()).unwrap(),
    );
    assert_eq!(restored.pending[0].submission.change.resources[&id], restored.resources[&id]);
    assert_eq!(restored.resources[&id], next);
    assert_eq!(restored.pending[0].position, 7);
    let missing = read(&copy.to_value(), &attachment.resources);
    assert!(expect_err(missing).message.contains("missing"));
    // Upstream changes the caller's buffer after the copy.
    let mut changed = resources.clone();
    changed[&id][0] = 0;
    assert!(expect_err(read(&copy.to_value(), &changed)).message.contains("hash"));
    let unreferenced = read(&saved().to_value(), &attachment.resources);
    assert!(expect_err(unreferenced).message.contains("unreferenced"));
}

// ts: packages/engine/core/test/sync/checkpoint.test.ts:157
#[test]
fn omits_file_revisions_and_accepts_more_confirmed_rows_than_one_legal_transfer() {
    let file = row().with("rev", json!({ "n": 0, "session": "" }));
    let mut state = empty_sync_state(SyncOrdering::Server);
    state.records.insert(key(), Rc::new(file));
    let copy =
        sync_checkpoint_of(&context().scope, "one", &state, &[], &mut no_bytes, None).unwrap();
    assert!(copy.effective.is_empty());
    let effective: Vec<SyncRecord> = (0..=DEFAULT_BUNDLE_LIMITS.items)
        .map(|i| row().with("key", named_key(&format!("shape{i}"))).with("data", Value::Null))
        .collect();
    let checked =
        read(&spread(&copy, json!({ "effective": records_value(&effective) })), &copy.resources)
            .unwrap();
    assert_eq!(plan_sync_checkpoint(&checked, &Empty).unwrap().accepted.len(), effective.len());
}

/// `row` replying to the creation example's row, under `name`.
fn reply(name: &str, to: &Value) -> SyncRecord {
    let row = row();
    let mut data = row.data().cloned().unwrap();
    data.insert("reply".into(), json!({ "type": "reply", "to": to }));
    row.with("key", named_key(name)).with("data", Value::Object(data))
}

/// `{ ...saved(), effective, pending: [], keptAside: [] }`.
fn only_effective(effective: &[SyncRecord]) -> Value {
    spread(
        &saved(),
        json!({ "effective": records_value(effective), "pending": [], "keptAside": [] }),
    )
}

// ts: packages/engine/core/test/sync/checkpoint.test.ts:176
#[test]
fn restores_children_saved_before_their_parent_even_when_temporary_waits_exceed_a_transfer() {
    let parent = row().key().unwrap().to_value();
    let mut effective: Vec<SyncRecord> =
        (0..=DEFAULT_BUNDLE_LIMITS.items).map(|i| reply(&format!("child-{i}"), &parent)).collect();
    let children = effective.len();
    effective.push(row());
    let checked = read(&only_effective(&effective), &SyncResources::new()).unwrap();
    let plan = plan_sync_checkpoint(&checked, &Empty).unwrap();
    assert_eq!(plan.writes.len(), children + 1);
    assert!(plan.waiting.values().all(Option::is_none));
    assert!(plan.waiting_by_link.values().all(|keys| keys.is_empty()));
}

// ts: packages/engine/core/test/sync/checkpoint.test.ts:192
#[test]
fn releases_each_saved_reply_before_moving_to_the_next_independent_thread() {
    let effective: Vec<SyncRecord> = [1, 2, 3]
        .into_iter()
        .flat_map(|i| {
            let parent = row().with("key", named_key(&format!("parent-{i}")));
            let child = reply(&format!("reply-{i}"), &named_key(&format!("parent-{i}")));
            [child, parent]
        })
        .collect();
    let checked = read(&only_effective(&effective), &SyncResources::new()).unwrap();
    let plan = plan_sync_checkpoint(&checked, &Empty).unwrap();
    let created: Vec<Value> = plan
        .writes
        .iter()
        .map(|write| match write {
            SyncWrite::Create(record) => record.key().unwrap().to_value(),
            _ => Value::Bool(false),
        })
        .collect();
    let expected: Vec<Value> = [1, 2, 3]
        .into_iter()
        .flat_map(|i| [named_key(&format!("parent-{i}")), named_key(&format!("reply-{i}"))])
        .collect();
    assert_eq!(created, expected);
    let accepted: Vec<&String> = plan.accepted.keys().collect();
    let keys: Vec<String> =
        effective.iter().map(|record| encode_sync_key(record.key().unwrap())).collect();
    assert_eq!(accepted, keys.iter().collect::<Vec<_>>());
}

// ts: packages/engine/core/test/sync/checkpoint.test.ts:216
#[test]
fn counts_shared_bytes_once_for_pending_writes_and_allows_a_larger_confirmed_history() {
    let attachment = attachment().change;
    let mut blobs = [vec![0u8; 26 * 1024 * 1024], vec![0u8; 26 * 1024 * 1024]];
    blobs[1][0] = 1;
    let ids: Vec<String> = blobs.iter().map(|bytes| resource_id_of(bytes).unwrap()).collect();
    let resources: SyncResources = ids.iter().cloned().zip(blobs).collect();
    let effective: Vec<SyncRecord> = ids
        .iter()
        .enumerate()
        .map(|(i, id)| {
            attachment.records[0]
                .with("key", named_key(&format!("large-{i}")))
                .with("resources", json!({ "file": id }))
        })
        .collect();
    let copy = only_effective(&effective);
    assert_eq!(read(&copy, &resources).unwrap().effective.len(), 2);
    let pending: Vec<Value> = effective
        .iter()
        .enumerate()
        .map(|(position, record)| {
            let mut change = change_envelope(&with_records(&attachment, vec![record.clone()]));
            change["resources"] = json!([ids[position]]);
            json!({ "submissionId": format!("large-{position}"), "position": position, "change": change })
        })
        .collect();
    let mut too_large = copy.clone();
    too_large["pending"] = json!(pending);
    let error = expect_err(read(&too_large, &resources));
    assert_eq!(error.code, EngineErrorCode::PayloadTooLarge);
    let mut second = pending[0].clone();
    second["position"] = json!(1);
    second["submissionId"] = json!("second");
    let mut repeated = copy.clone();
    repeated["pending"] = json!([pending[0], second]);
    assert_eq!(read(&repeated, &resources).unwrap().pending.len(), 2);
}

// ts: packages/engine/core/test/sync/checkpoint.test.ts:240
#[test]
fn checks_the_version_before_any_version_specific_fields_and_requires_the_opening_file_layer_and_writer()
 {
    let copy = saved();
    let error = expect_err(read(&json!({ "format": copy.format, "version": 2 }), &copy.resources));
    assert_eq!(error.code, EngineErrorCode::InvalidArg);
    assert_eq!(
        error.details,
        Some(json!({ "reason": "unsupported-version", "expected": 1, "received": 2 }))
    );
    let bob = context_of(base(), "bob");
    let error = read_sync_checkpoint(&copy.to_value(), Some(&copy.resources), &bob);
    assert_eq!(expect_err(error).code, EngineErrorCode::Forbidden);
    let others = [
        SyncBase { sha256: "a".repeat(64), ..base() },
        SyncBase { layer_sha256: Some("b".repeat(64)), ..base() },
        SyncBase { size_bytes: 2, ..base() },
    ];
    for other in others {
        let context = context_of(other, "ann");
        let error = read_sync_checkpoint(&copy.to_value(), Some(&copy.resources), &context);
        assert_eq!(expect_err(error).code, EngineErrorCode::Conflict);
    }
    let no_page = SyncCheckpointContext { has_page: &|_| false, ..context() };
    let error = read_sync_checkpoint(&copy.to_value(), Some(&copy.resources), &no_page);
    assert!(expect_err(error).message.contains("page"));
}

/// `isRecord(input.resources)` (`readCheckpoint.ts:110`): a stored
/// checkpoint's `resources` field may be left out, since its bytes come
/// beside it, but one that is there must be a record.
#[test]
fn a_resources_field_that_is_not_a_record_is_refused_as_invalid_tables() {
    let copy = saved();
    for bad in [json!([]), json!("file"), json!(null), json!(1)] {
        let error = expect_err(read(&spread(&copy, json!({ "resources": bad })), &copy.resources));
        assert_eq!(error.code, EngineErrorCode::InvalidArg, "{bad}: {}", error.message);
        assert!(error.message.ends_with("invalid tables"), "{bad}: {}", error.message);
    }
    read(&spread(&copy, json!({ "resources": {} })), &copy.resources).expect("a record is read");
}

/// `pending(change)`: the first pending submission with `change` spread
/// over its change.
fn pending_with(copy: &SyncCheckpoint, change: Value) -> Value {
    let mut first = serde_json::to_value(&copy.pending[0]).unwrap();
    for (field, value) in change.as_object().unwrap() {
        first["change"][field] = value.clone();
    }
    first
}

// ts: packages/engine/core/test/sync/checkpoint.test.ts:263
#[test]
fn names_malformed_checkpoint_data_from_shared_validators_and_preserves_specific_reasons() {
    let copy = saved();
    let pending = |change: Value| json!({ "pending": [pending_with(&copy, change)] });
    let unexpected = row().with("unknown", json!(true)).as_value().clone();
    let base = serde_json::to_value(base()).unwrap();
    let mut extra_base = base.clone();
    extra_base["unexpected"] = json!(true);
    for bad in [
        json!({ "version": null }),
        json!({ "base": extra_base }),
        json!({ "effective": [unexpected] }),
        json!({ "keptAside": [unexpected] }),
        pending(json!({ "records": [unexpected] })),
        pending(json!({ "version": null })),
    ] {
        let error = expect_err(read(&spread(&copy, bad.clone()), &copy.resources));
        assert_eq!(error.code, EngineErrorCode::InvalidArg, "{bad}: {}", error.message);
        assert_eq!(error.details.as_ref().unwrap()["reason"], "invalid-checkpoint", "{bad}");
    }
    let error = expect_err(read(&spread(&copy, pending(json!({ "version": 2 }))), &copy.resources));
    assert_eq!(error.code, EngineErrorCode::InvalidArg);
    assert_eq!(
        error.details,
        Some(json!({ "reason": "unsupported-version", "expected": 1, "received": 2 }))
    );
    let mut larger = base.clone();
    larger["sizeBytes"] = json!(base["sizeBytes"].as_u64().unwrap() + 1);
    let error =
        expect_err(read(&spread(&copy, pending(json!({ "base": larger }))), &copy.resources));
    assert_eq!(error.code, EngineErrorCode::Conflict);
    assert_eq!(error.details.as_ref().unwrap()["reason"], "other-version");
}

// ts: packages/engine/core/test/sync/checkpoint.test.ts:304
#[test]
fn rejects_inconsistent_indexes_and_malformed_rows_even_when_hidden_behind_a_newer_edit() {
    let copy = saved();
    let a = serde_json::to_value(&copy.pending[0]).unwrap();
    let b = serde_json::to_value(&copy.pending[1]).unwrap();
    let pending = |change: Value| json!({ "pending": [pending_with(&copy, change), b] });
    let row = row();
    let with_data = |field: &str, value: Value| {
        let mut data = row.data().cloned().unwrap();
        data.insert(field.into(), value);
        row.with("data", Value::Object(data)).as_value().clone()
    };
    let with = |entry: &Value, field: &str, value: Value| {
        let mut entry = entry.clone();
        entry[field] = value;
        entry
    };
    let row_value = row.as_value().clone();
    let base = serde_json::to_value(base()).unwrap();
    let mut small = base.clone();
    small["sizeBytes"] = json!(1);
    let many: Vec<Value> = (0..1001)
        .map(|i| with(&with(&a, "position", json!(i)), "submissionId", json!(i.to_string())))
        .collect();
    let invalid = [
        json!({ "format": "other" }),
        json!({ "generation": "" }),
        json!({ "pending": [] }),
        json!({ "effective": [] }),
        json!({ "effective": [row_value, row_value] }),
        json!({ "keptAside": [row_value, row_value] }),
        json!({ "effective": [revise(1.0, "old").as_value()] }),
        json!({ "pending": [b, a] }),
        json!({ "pending": [a, with(&b, "position", json!(0))] }),
        json!({ "pending": [a, with(&b, "submissionId", json!("a"))] }),
        json!({ "pending": many }),
        json!({ "keptAside": [with_data("rect", Value::Null)] }),
        pending(json!({ "base": small })),
        pending(json!({ "version": 2 })),
        pending(json!({ "records": [] })),
        pending(json!({ "records": [row_value, row_value] })),
        pending(
            json!({ "records": [row.with("rev", json!({ "n": 0, "session": "writer" })).as_value()] }),
        ),
        pending(
            json!({ "records": [with_data("reply", json!({ "to": row.key().unwrap().to_value(), "type": "reply" }))] }),
        ),
        pending(json!({ "records": [with_data("subtype", json!("widget"))] })),
        pending(json!({ "records": [with_data("rect", Value::Null)] })),
        pending(
            json!({ "records": [row.with("resources", json!({ "file": "wrong" })).as_value()] }),
        ),
    ];
    for bad in invalid {
        assert!(read(&spread(&copy, bad.clone()), &copy.resources).is_err(), "{bad}");
    }
}
