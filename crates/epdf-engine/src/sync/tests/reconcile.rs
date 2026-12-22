//! Port of `packages/engine/core/test/sync/reconcile.test.ts`, with the
//! runner for the published server examples in
//! `packages/engine/core/fixtures/sync/`. The fixtures are read from the
//! package tree, as `error.rs` reads `EngineErrorCode.ts`, so an upstream
//! sync updates them in place.
//!
//! Upstream's `expect(input).toEqual(original)` holds by construction here:
//! the reconciler borrows its input. Of `detaches the owner of a deletion
//! from the original index` only the owner's value is ported; the rest is
//! JavaScript object identity.

use std::path::Path;

use serde_json::{Value, json};

use super::devices::SimServer;
use crate::auth::scope::permission_flags::permission_flags_of;
use crate::error::{EngineError, EngineErrorCode};
use crate::identity::PageRef;
use crate::sync::codec::json_text;
use crate::sync::reconcile::{
    SyncOriginal, SyncReconcileInput, SyncReconcileResult, SyncRefusalReason, reconcile_sync_change,
};
use crate::sync::rights::SyncAuthorContext;
use crate::sync::{
    SyncKey, SyncOwner, SyncRecord, SyncSubmission, SyncTransferOptions, parse_sync_answer,
    parse_sync_change, parse_sync_snapshot, stringify_sync_answer, stringify_sync_snapshot,
};

fn defaults() -> SyncTransferOptions {
    SyncTransferOptions::default()
}

fn fixture(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../packages/engine/core/fixtures/sync")
        .join(format!("{name}.json"));
    let text =
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    serde_json::from_str(&text).unwrap()
}

/// The example's input, its change and snapshot parsed as a server would
/// (`example`).
fn example(name: &str) -> SyncReconcileInput {
    let input = &fixture(name)["input"];
    let submission = &input["submission"];
    let change = parse_sync_change(&json_text(&submission["change"]), defaults()).unwrap();
    let current = parse_sync_snapshot(&json_text(&input["current"]), defaults()).unwrap();
    let context: SyncAuthorContext = serde_json::from_value(json!({
        "author": input["author"],
        "permissionFlags": input["permissionFlags"],
        "protection": input["protection"],
    }))
    .unwrap();
    SyncReconcileInput {
        context,
        submission: SyncSubmission {
            submission_id: submission["submissionId"].as_str().unwrap().to_owned(),
            change,
        },
        current,
        pages: serde_json::from_value(input["pages"].clone()).unwrap(),
        originals: serde_json::from_value(input["originals"].clone()).unwrap(),
    }
}

/// `input` submitting `records` instead (`submitting`).
fn submitting(input: &SyncReconcileInput, records: &[SyncRecord]) -> SyncReconcileInput {
    let mut input = input.clone();
    input.submission.change.records = records.to_vec();
    input
}

/// `row` as the annotation `name` on its page, replying to `parent`
/// (`named`).
fn named(row: &SyncRecord, name: &str, parent: Option<&SyncKey>) -> SyncRecord {
    let mut data = row.data().cloned().unwrap();
    let key = json!({ "kind": "named", "page": data["page"], "name": name });
    data.insert("nm".into(), json!(name));
    let reply = parent.map_or(Value::Null, |to| json!({ "to": to.to_value(), "type": "reply" }));
    data.insert("reply".into(), reply);
    row.with("key", key).with("data", Value::Object(data))
}

fn first_record(input: &SyncReconcileInput) -> SyncRecord {
    input.submission.change.records[0].clone()
}

fn key_of(record: &SyncRecord) -> SyncKey {
    record.key().unwrap().clone()
}

fn assert_code(result: Result<SyncReconcileResult, EngineError>, code: EngineErrorCode) {
    match result {
        Err(error) => assert_eq!(error.code, code, "{}", error.message),
        Ok(result) => panic!("expected {code:?}, got {:?}", result.refused),
    }
}

fn reasons(result: &SyncReconcileResult) -> Vec<SyncRefusalReason> {
    result.refused.iter().map(|refusal| refusal.reason).collect()
}

/// JSON as upstream compares it: written as `JSON.stringify` writes it,
/// then read back.
fn as_json(value: &impl serde::Serialize) -> Value {
    serde_json::from_str(&json_text(&serde_json::to_value(value).unwrap())).unwrap()
}

/// `the published server examples` `%s`.
fn reconciles_the_published_example(name: &str) {
    let input = example(name);
    let original = input.clone();
    let SyncReconcileResult { stored, answer, refused } = reconcile_sync_change(&input).unwrap();
    let broadcast = stringify_sync_snapshot(&stored, defaults()).unwrap();
    assert_eq!(parse_sync_snapshot(&broadcast, defaults()).unwrap(), stored);
    let answered = stringify_sync_answer(&answer, defaults()).unwrap();
    let expected = &fixture(name)["expected"];
    assert_eq!(serde_json::from_str::<Value>(&broadcast).unwrap(), expected["stored"]);
    assert_eq!(serde_json::from_str::<Value>(&answered).unwrap(), expected["answer"]);
    assert_eq!(as_json(&refused), expected["refused"]);
    assert_eq!(input, original);
    assert_eq!(parse_sync_answer(&answered, defaults()).unwrap(), answer);
}

// ts: packages/engine/core/test/sync/reconcile.test.ts:47
#[test]
fn creation() {
    reconciles_the_published_example("creation");
}

// ts: packages/engine/core/test/sync/reconcile.test.ts:47
#[test]
fn concurrent_edits() {
    reconciles_the_published_example("concurrent-edits");
}

// ts: packages/engine/core/test/sync/reconcile.test.ts:47
#[test]
fn tombstone() {
    reconciles_the_published_example("tombstone");
}

// ts: packages/engine/core/test/sync/reconcile.test.ts:47
#[test]
fn refused_file_edit() {
    reconciles_the_published_example("refused-file-edit");
}

// ts: packages/engine/core/test/sync/reconcile.test.ts:47
#[test]
fn dependent_keys() {
    reconciles_the_published_example("dependent-keys");
}

// ts: packages/engine/core/test/sync/reconcile.test.ts:47
#[test]
fn mixed_outcomes() {
    reconciles_the_published_example("mixed-outcomes");
}

// ts: packages/engine/core/test/sync/reconcile.test.ts:47
#[test]
fn resource_reuse() {
    reconciles_the_published_example("resource-reuse");
}

// ts: packages/engine/core/test/sync/reconcile.test.ts:70
#[test]
fn rejects_every_malformed_answer() {
    let fixture = fixture("malformed-answers");
    let cases = fixture["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 4);
    assert_eq!(fixture["expected"], json!({ "code": "InvalidArg" }));
    for case in cases {
        let error = parse_sync_answer(&json_text(case), defaults()).unwrap_err();
        assert_eq!(error.code, EngineErrorCode::InvalidArg, "{}", error.message);
    }
}

// ts: packages/engine/core/test/sync/reconcile.test.ts:79
#[test]
fn agrees_with_the_independent_server_on_interleaved_writes_deletes_restores_and_refusals() {
    let input = example("creation");
    let mut model = SimServer::default();
    let first =
        SyncRecord::from_value(fixture("creation")["expected"]["stored"]["records"][0].clone());
    let owner = json!({ "author": "Ann", "userId": "ann", "createdBy": "ann", "groupId": null });
    for step in 0..72u32 {
        let row = named(&first, &format!("shape-{}", step % 5), None);
        let row = if step % 3 == 0 {
            row.with("data", Value::Null).with("owner", owner.clone())
        } else {
            let mut data = row.data().cloned().unwrap();
            data.insert("contents".into(), json!(step.to_string()));
            row.with("data", Value::Object(data))
        };
        let rev = json!({ "n": 200 - step, "session": format!("device-{}", step % 2) });
        let records = vec![row.with("rev", rev)];
        let refuse = step % 4 == 0;
        let mut current = input.current.clone();
        current.records = model.rows.values().cloned().collect();
        let (expected_answer, expected_stored) = model.take(&records, refuse);
        let mut request = submitting(&input, &records);
        request.current = current;
        request.context.author.scope = if refuse { vec![] } else { vec!["*".into()] };
        request.submission.submission_id = step.to_string();
        let result = reconcile_sync_change(&request).unwrap();
        assert_eq!(result.stored.records, expected_stored, "step {step}");
        assert_eq!(result.answer.records, expected_answer.records, "step {step}");
        assert_eq!(result.answer.none, expected_answer.none, "step {step}");
        assert_eq!(result.refused.len(), usize::from(refuse), "step {step}");
    }
}

// ts: packages/engine/core/test/sync/reconcile.test.ts:106
#[test]
fn checks_a_restoration_against_the_owner_kept_by_the_server_including_after_a_delete() {
    let stored = reconcile_sync_change(&example("tombstone")).unwrap().stored;
    let input = example("refused-file-edit");
    let mut restore = input.clone();
    restore.originals = vec![];
    restore.current = stored.clone();
    let result = reconcile_sync_change(&restore).unwrap();
    assert!(result.stored.records.is_empty());
    assert_eq!(result.answer.records, stored.records);
    assert_eq!(result.refused[0].reason, SyncRefusalReason::PermissionDenied);
    let missing = stored.records[0].without("owner");
    let mut request = input.clone();
    request.current = stored.clone();
    request.current.records = vec![missing];
    assert_code(reconcile_sync_change(&request), EngineErrorCode::InvalidArg);
}

// ts: packages/engine/core/test/sync/reconcile.test.ts:119
#[test]
fn uses_the_pdf_flags_when_the_scope_grants_what_the_file_allows() {
    let mut input = example("creation");
    input.context.author.scope = vec!["pdf.permissions".into()];
    let accepted = reconcile_sync_change(&input).unwrap();
    assert_eq!(accepted.stored.records.len(), 1);
    let mut denied = input.clone();
    denied.context.permission_flags = permission_flags_of(None);
    let denied = reconcile_sync_change(&denied).unwrap();
    assert_eq!(denied.refused[0].reason, SyncRefusalReason::PermissionDenied);
}

// ts: packages/engine/core/test/sync/reconcile.test.ts:132
#[test]
fn detaches_the_owner_of_a_deletion_from_the_original_index() {
    let input = example("refused-file-edit");
    let original = input.originals[0].clone();
    let mut request = submitting(&input, &[first_record(&input).with("data", Value::Null)]);
    request.context.author.scope = vec!["*".into()];
    let result = reconcile_sync_change(&request).unwrap();
    let deleted = &result.stored.records[0];
    assert_eq!(deleted.owner(), Some(original.owner));
}

// ts: packages/engine/core/test/sync/reconcile.test.ts:145
#[test]
fn respects_signature_protection_and_name_reservations() {
    let input = example("creation");
    let mut protected_file = input.clone();
    protected_file.context.protection = Some(
        serde_json::from_value(json!({
            "enforced": "fill",
            "judged": "fill",
            "certification": null,
            "fieldLocks": [],
            "policyVersion": 1,
        }))
        .unwrap(),
    );
    let result = reconcile_sync_change(&protected_file).unwrap();
    assert_eq!(result.refused[0].reason, SyncRefusalReason::ProtectedDocument);
    let mut reserved = input.clone();
    reserved.context.author.name_prefix = Some("own-".into());
    let result = reconcile_sync_change(&reserved).unwrap();
    assert_eq!(result.refused[0].reason, SyncRefusalReason::NamePrefix);
}

// ts: packages/engine/core/test/sync/reconcile.test.ts:165
#[test]
fn decides_a_chain_together_in_either_order_and_keeps_unrelated_rows() {
    let input = example("refused-file-edit");
    let parent = first_record(&input);
    let child = named(&parent, "child", Some(&key_of(&parent)));
    let leaf = named(&parent, "leaf", Some(&key_of(&child)));
    let unrelated = named(&parent, "independent", None);
    for rows in [
        [parent.clone(), child.clone(), leaf.clone()],
        [leaf.clone(), child.clone(), parent.clone()],
    ] {
        let mut records = rows.to_vec();
        records.push(unrelated.clone());
        let result = reconcile_sync_change(&submitting(&input, &records)).unwrap();
        let stored: Vec<SyncKey> = result.stored.records.iter().map(key_of).collect();
        assert_eq!(stored, vec![key_of(&unrelated)]);
        assert_eq!(result.answer.none, rows.iter().map(key_of).collect::<Vec<_>>());
        let linked = reasons(&result)
            .into_iter()
            .filter(|reason| *reason == SyncRefusalReason::LinkedRefusal)
            .count();
        assert_eq!(linked, 2);
    }
}

// ts: packages/engine/core/test/sync/reconcile.test.ts:184
#[test]
fn propagates_a_refusal_from_a_child_to_its_parent_including_a_removed_link() {
    let input = example("refused-file-edit");
    let child = first_record(&input);
    let parent = named(&child, "new", None);
    let mut data = child.data().cloned().unwrap();
    let owner = serde_json::to_value(&input.originals[0].owner).unwrap();
    for (field, value) in owner.as_object().unwrap() {
        data.insert(field.clone(), value.clone());
    }
    data.insert("reply".into(), json!({ "type": "reply", "to": key_of(&parent).to_value() }));
    let linked = child.with("data", Value::Object(data));
    let result = reconcile_sync_change(&submitting(&input, &[parent.clone(), linked.clone()]));
    assert_eq!(result.unwrap().refused[0].reason, SyncRefusalReason::LinkedRefusal);
    let deletion = child.with("data", Value::Null);
    let mut request = submitting(&input, &[parent.clone(), deletion]);
    request.current.records = vec![linked.clone(), parent.clone()];
    let removed = reconcile_sync_change(&request).unwrap();
    assert!(removed.stored.records.is_empty());
    assert_eq!(removed.answer.records, vec![parent, linked]);
}

// ts: packages/engine/core/test/sync/reconcile.test.ts:205
#[test]
fn distinguishes_a_missing_parent_from_a_tombstone_that_may_come_back() {
    let input = example("creation");
    let parent = first_record(&input);
    let child = named(&parent, "child", Some(&key_of(&parent)));
    let missing = reconcile_sync_change(&submitting(&input, std::slice::from_ref(&child)));
    assert_eq!(missing.unwrap().refused[0].reason, SyncRefusalReason::MissingParent);
    let stored = reconcile_sync_change(&example("tombstone")).unwrap().stored;
    let mut request = submitting(&input, std::slice::from_ref(&child));
    request.current = stored;
    let waiting = reconcile_sync_change(&request).unwrap();
    assert_eq!(waiting.stored.records[0].key(), child.key());
}

// ts: packages/engine/core/test/sync/reconcile.test.ts:216
#[test]
fn rejects_a_cycle_even_through_a_confirmed_or_original_row() {
    let input = example("creation");
    let row = first_record(&input);
    let child = named(&row, "child", Some(&key_of(&row)));
    let parent = named(&row, "shape", Some(&key_of(&child)));
    let original = SyncOriginal {
        key: key_of(&child),
        owner: SyncOwner::default(),
        links: Some(vec![key_of(&parent)]),
    };
    let through_current = {
        let mut request = submitting(&input, std::slice::from_ref(&parent));
        request.current.records = vec![child.clone()];
        request
    };
    let through_original = {
        let mut request = submitting(&input, std::slice::from_ref(&parent));
        request.originals = vec![original];
        request
    };
    for attempt in
        [submitting(&input, &[parent.clone(), child.clone()]), through_current, through_original]
    {
        assert_code(reconcile_sync_change(&attempt), EngineErrorCode::InvalidArg);
    }
}

// ts: packages/engine/core/test/sync/reconcile.test.ts:234
#[test]
fn returns_only_needed_confirmed_bytes_and_verifies_both_sources() {
    let mut file = example("resource-reuse");
    let mut stored = reconcile_sync_change(&file).unwrap().stored;
    let row = stored.records[0].clone();
    let mut denied = example("creation");
    denied.context.author.scope = vec![];
    denied.current = stored.clone();
    let deletion = row.with("data", Value::Null).with("resources", json!({}));
    let result = reconcile_sync_change(&submitting(&denied, std::slice::from_ref(&deletion)));
    let result = result.unwrap();
    assert_eq!(result.answer.resources, stored.resources);
    assert!(result.stored.resources.is_empty());
    let mut same = denied.clone();
    same.submission = file.submission.clone();
    assert!(reconcile_sync_change(&same).unwrap().answer.resources.is_empty());
    stored.resources[0][0] ^= 1;
    denied.current = stored;
    assert_code(
        reconcile_sync_change(&submitting(&denied, &[deletion])),
        EngineErrorCode::InvalidArg,
    );
    assert_eq!(result.answer.resources, file.submission.change.resources);
    file.submission.change.resources[0][0] ^= 1;
    assert_code(reconcile_sync_change(&file), EngineErrorCode::InvalidArg);
}

// ts: packages/engine/core/test/sync/reconcile.test.ts:255
#[test]
fn rejects_another_base_or_layer_and_refuses_to_reuse_an_exhausted_revision() {
    let input = example("concurrent-edits");
    let current = &input.current;
    let mut bases = [current.base.clone(), current.base.clone(), current.base.clone()];
    bases[0].size_bytes = 2;
    bases[1].sha256 = "0".repeat(64);
    bases[2].layer_sha256 = Some("a".repeat(64));
    for base in bases {
        let mut request = input.clone();
        request.current.base = base;
        let error = reconcile_sync_change(&request).unwrap_err();
        assert_eq!(error.code, EngineErrorCode::Conflict);
        assert_eq!(error.details.unwrap()["reason"], "other-version");
    }
    let last = current.records[0]
        .with("rev", json!({ "n": 9_007_199_254_740_991_u64, "session": "last" }));
    let mut request = input.clone();
    request.current.records = vec![last];
    assert_code(reconcile_sync_change(&request), EngineErrorCode::Conflict);
}

// ts: packages/engine/core/test/sync/reconcile.test.ts:276
#[test]
fn rejects_a_malformed_batch_before_returning_any_rows() {
    let input = example("creation");
    let row = first_record(&input);
    let extra = named(&row, "independent", None);
    let with_data = |field: &str, value: Value| {
        let mut data = row.data().cloned().unwrap();
        data.insert(field.into(), value);
        row.with("data", Value::Object(data))
    };
    let page = serde_json::to_value(input.pages[0]).unwrap();
    let invalid = [
        vec![row.clone(), row.clone()],
        vec![row.with("rev", json!({ "n": 0, "session": "a" }))],
        vec![row.with(
            "key",
            json!({ "kind": "base", "ref": { "kind": "baseIndex", "page": page, "baseIndex": 2 } }),
        )],
        vec![with_data("rect", Value::Null)],
        vec![with_data("reply", json!({ "type": "reply", "to": key_of(&row).to_value() }))],
        vec![with_data("subtype", json!("widget"))],
    ];
    for rows in invalid {
        let mut records = vec![extra.clone()];
        records.extend(rows);
        assert_code(
            reconcile_sync_change(&submitting(&input, &records)),
            EngineErrorCode::InvalidArg,
        );
    }
    let mut no_pages = input.clone();
    no_pages.pages = Vec::<PageRef>::new();
    assert_code(reconcile_sync_change(&no_pages), EngineErrorCode::InvalidArg);
}

// ts: packages/engine/core/src/sync/reconcile.ts:144
#[test]
fn refuses_a_current_row_whose_owner_field_is_not_text() {
    let input = example("creation");
    let row = first_record(&input);
    let mut data = row.data().cloned().unwrap();
    data.insert("author".into(), json!(5));
    let current =
        row.with("rev", json!({ "n": 1, "session": "server" })).with("data", Value::Object(data));
    let mut request = input.clone();
    request.current.records = vec![current];
    let key = crate::sync::encode_sync_key(&key_of(&row));
    let error = reconcile_sync_change(&request).unwrap_err();
    assert_eq!(error.code, EngineErrorCode::InvalidArg);
    assert_eq!(error.message, format!("sync reconciliation: missing owner for {key}"));
}
