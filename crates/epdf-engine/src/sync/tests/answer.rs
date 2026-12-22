//! Port of `packages/engine/core/test/sync/answer.test.ts`.

use std::rc::Rc;

use serde_json::{Value, json};

use super::devices::{CreateSpec, SimDevice, SimFile};
use super::support::last_writes;
use crate::error::EngineErrorCode;
use crate::features::transfer::limits::{BundleLimits, DEFAULT_BUNDLE_LIMITS};
use crate::sync::answer::{SyncAnswerInput, answered_record_of, plan_sync_answer};
use crate::sync::plan::SyncWrite;
use crate::sync::state::{SyncDocumentView, SyncShown};
use crate::sync::{SyncAnswerRows, SyncKey, SyncRecord, decode_sync_key};

const NOTE: &str = "named:3:file-note";

fn note_key() -> SyncKey {
    decode_sync_key(NOTE).unwrap()
}

fn row(n: f64, contents: &str) -> SyncRecord {
    SyncRecord::from_value(json!({
        "type": "annotation",
        "key": note_key().to_value(),
        "rev": crate::sync::SyncRevision { n, session: "me".into() }.to_value(),
        "data": {
            "subtype": "text", "page": { "kind": "objectNumber", "objectNumber": 3 }, "nm": "file-note",
            "reply": null, "open": false, "contents": contents,
        },
        "resources": {},
    }))
}

fn answered() -> SimDevice {
    SimDevice::new("me", Rc::new(SimFile::new(None)), true, None, None)
}

/// `{ records, none }`.
fn rows<'a>(records: &'a [SyncRecord], none: &'a [SyncKey]) -> SyncAnswerRows<'a> {
    SyncAnswerRows { records, none }
}

fn contents(device: &SimDevice, key: &str) -> Option<Value> {
    device.annotation_at(key).map(|annotation| annotation["contents"].clone())
}

fn stored_contents(device: &SimDevice) -> Value {
    device.state.records[NOTE].data().unwrap()["contents"].clone()
}

fn update(device: &mut SimDevice, text: &str) -> super::devices::SimChange {
    device.update(NOTE, vec![("contents", json!(text))]).expect("an update")
}

/// The device's view, with a file that must not be read
/// (`{ ...device.view, fileOf: () => { throw } }`).
struct FileUnread<'a>(&'a SimDevice);

impl SyncDocumentView for FileUnread<'_> {
    fn shown_of(&self, key: &str) -> Option<SyncShown> {
        self.0.shown_of(key)
    }

    fn linked_to(&self, key: &str) -> Vec<String> {
        self.0.linked_to(key)
    }

    fn came_with_file(&self, key: &str) -> bool {
        self.0.came_with_file(key)
    }

    fn file_of(&self, _key: &str) -> Option<SyncShown> {
        panic!("unexpected file read")
    }

    fn resource_bytes_of(&self, id: &str) -> Option<u64> {
        self.0.resource_bytes_of(id)
    }
}

// ts: packages/engine/core/test/sync/answer.test.ts:28
#[test]
fn settles_a_correction_that_hides_more_children_than_one_transfer_can_hold() {
    let mut device = answered();
    let local = update(&mut device, "pending");
    let deletion = row(2.0, "").with("data", Value::Null);
    let keys = [deletion.key().unwrap().clone()];
    let plan = plan_sync_answer(SyncAnswerInput {
        state: &device.state,
        submission_id: &local.op_id,
        keys: &keys,
        answer: rows(std::slice::from_ref(&deletion), &[]),
        document: &device,
        limits: Some(BundleLimits { items: 1, ..DEFAULT_BUNDLE_LIMITS }),
    })
    .unwrap();
    assert_eq!(plan.pending.server.as_ref().unwrap().unanswered.len(), 0);
    assert_eq!(plan.waiting.values().filter(|record| record.is_some()).count(), 2);
    assert_eq!(plan.accepted.get(NOTE).cloned().flatten().as_deref(), Some(&deletion));
}

// ts: packages/engine/core/test/sync/answer.test.ts:45
#[test]
fn keeps_client_state_free_of_server_queues_and_rejects_a_server_answer() {
    let mut client = SimDevice::new("me", Rc::new(SimFile::new(None)), false, None, None);
    let local = update(&mut client, "local");
    assert!(client.state.server.is_none());
    let error = plan_sync_answer(SyncAnswerInput {
        state: &client.state,
        submission_id: &local.op_id,
        keys: &[note_key()],
        answer: rows(&[row(7.0, "remote")], &[]),
        document: &client,
        limits: None,
    })
    .expect_err("refused");
    assert_eq!(error.code, EngineErrorCode::InvalidArg);
    assert_eq!(stored_contents(&client), json!("local"));
}

// ts: packages/engine/core/test/sync/answer.test.ts:61
#[test]
fn installs_a_confirmed_row_even_when_it_shares_the_local_provisional_revision() {
    let mut device = answered();
    let local = update(&mut device, "pending");
    let confirmed = row(1.0, "server edit");
    assert_eq!(local.records[0].rev(), confirmed.rev());
    device.answer(&local.op_id, rows(std::slice::from_ref(&confirmed), &[]));
    assert_eq!(*device.state.records[NOTE], confirmed);
    assert_eq!(contents(&device, NOTE), Some(json!("server edit")));
    assert_eq!(device.state.server.as_ref().unwrap().unanswered.len(), 0);
}

// ts: packages/engine/core/test/sync/answer.test.ts:72
/// Upstream checks the state keeps a copy apart from the caller's object.
/// Here the planner owns what it is given; the caller's record is changed
/// after the apply as upstream's test changes it, and the state is not.
#[test]
fn keeps_its_own_copy_of_a_confirmed_row_while_the_local_write_awaits_an_answer() {
    let mut device = answered();
    let local = update(&mut device, "local");
    let mut confirmed = row(7.0, "confirmed");
    let result = device.receive(std::slice::from_ref(&confirmed), None);
    assert_eq!(result.kept_aside[0], confirmed);
    let mut data = confirmed.data().unwrap().clone();
    data.insert("contents".into(), json!("changed by caller"));
    confirmed = confirmed.with("data", Value::Object(data));
    assert_eq!(confirmed.data().unwrap()["contents"], json!("changed by caller"));
    device.answer(&local.op_id, rows(&[row(4.0, "older")], &[]));
    assert_eq!(stored_contents(&device), json!("confirmed"));
}

// ts: packages/engine/core/test/sync/answer.test.ts:83
#[test]
fn keeps_the_newest_confirmed_row_across_pending_edits_with_older_answers() {
    let mut device = answered();
    let confirmed = row(9.0, "last confirmed");
    device.receive(std::slice::from_ref(&confirmed), None);
    let first = update(&mut device, "first edit");
    let second = update(&mut device, "second edit");
    device.answer(&second.op_id, rows(&[row(8.0, "stale")], &[]));
    assert_eq!(contents(&device, NOTE), Some(json!("second edit")));
    device.answer(&first.op_id, rows(&[], &[note_key()]));
    assert_eq!(contents(&device, NOTE), Some(json!("last confirmed")));
    assert_eq!(*device.state.records[NOTE], confirmed);
    assert_eq!(device.state.server.as_ref().unwrap().kept_aside.len(), 0);
}

// ts: packages/engine/core/test/sync/answer.test.ts:97
#[test]
fn refuses_an_answer_that_leaves_a_key_of_the_change_out_or_holds_a_record_that_is_not_valid() {
    let mut device = answered();
    let change = update(&mut device, "mine");
    let keys = [note_key()];
    let plan = |answer: SyncAnswerRows<'_>| {
        plan_sync_answer(SyncAnswerInput {
            state: &device.state,
            submission_id: &change.op_id,
            keys: &keys,
            answer,
            document: &device,
            limits: None,
        })
    };
    let error = plan(rows(&[], &[])).expect_err("refused");
    assert_eq!(error.code, EngineErrorCode::InvalidArg);
    let invalid = row(1.0, "x").with("rev", json!({ "n": 0, "session": "" }));
    let error = plan(rows(&[invalid], &[])).expect_err("refused");
    assert_eq!(error.code, EngineErrorCode::InvalidArg);
}

// ts: packages/engine/core/test/sync/answer.test.ts:117
#[test]
fn rejects_repeated_extra_and_conflicting_answers_before_consuming_any_key() {
    let mut device = answered();
    let local = update(&mut device, "pending");
    let key = note_key();
    let other = decode_sync_key("named:3:extra").unwrap();
    let stored = row(2.0, "server");
    let answers: [(Vec<SyncRecord>, Vec<SyncKey>); 5] = [
        (vec![stored.clone(), stored.clone()], vec![]),
        (vec![stored.clone()], vec![key.clone()]),
        (vec![], vec![key.clone(), key.clone()]),
        (vec![stored.clone()], vec![other.clone()]),
        (vec![], vec![other.clone()]),
    ];
    for (records, none) in &answers {
        let error = plan_sync_answer(SyncAnswerInput {
            state: &device.state,
            submission_id: &local.op_id,
            keys: std::slice::from_ref(&key),
            answer: rows(records, none),
            document: &device,
            limits: None,
        })
        .expect_err("refused");
        assert_eq!(error.code, EngineErrorCode::InvalidArg);
    }
    assert_eq!(device.state.server.as_ref().unwrap().unanswered.len(), 1);
}

// ts: packages/engine/core/test/sync/answer.test.ts:143
#[test]
fn removes_an_annotation_the_change_made_when_the_server_has_no_row_for_it() {
    let mut device = answered();
    let change = device
        .create(CreateSpec { subtype: Some("square".into()), ..CreateSpec::default() })
        .expect("made");
    let key = change.records[0].key().unwrap().clone();
    let text = change.records[0].key_text().unwrap().to_owned();
    device.answer(&change.op_id, rows(&[], &[key]));
    assert!(device.annotation_at(&text).is_none());
    assert!(!device.state.records.contains_key(&text));
}

// ts: packages/engine/core/test/sync/answer.test.ts:152
#[test]
fn puts_an_annotation_from_the_file_back_as_the_file_has_it_when_the_server_has_no_row_for_it() {
    let mut device = answered();
    let change = update(&mut device, "refused");
    device.answer(&change.op_id, rows(&[], &[note_key()]));
    let types: Vec<String> =
        last_writes(&device).into_iter().map(|write| write[0].clone()).collect();
    assert_eq!(types, vec!["revert"]);
    assert_eq!(contents(&device, NOTE), Some(json!("from the file")));
}

// ts: packages/engine/core/test/sync/answer.test.ts:160
#[test]
fn shows_the_server_row_whose_n_is_the_servers_own() {
    let mut device = answered();
    let change = update(&mut device, "mine");
    device.answer(&change.op_id, rows(&[row(7.0, "stored")], &[]));
    assert_eq!(contents(&device, NOTE), Some(json!("stored")));
    assert_eq!(device.state.records[NOTE].rev().unwrap().n, 7.0);
}

// ts: packages/engine/core/test/sync/answer.test.ts:168
#[test]
fn reads_the_file_only_if_no_outstanding_edit_or_confirmed_row_can_win() {
    let mut device = answered();
    let first = update(&mut device, "first");
    let second = update(&mut device, "second");
    let keys = [note_key()];
    let refuse = |device: &SimDevice, submission_id: &str| {
        plan_sync_answer(SyncAnswerInput {
            state: &device.state,
            submission_id,
            keys: &keys,
            answer: rows(&[], &keys),
            document: &FileUnread(device),
            limits: None,
        })
        .unwrap()
    };
    assert!(refuse(&device, &first.op_id).writes.is_empty());
    device.answer(&first.op_id, rows(&[], &keys));
    device.receive(&[row(4.0, "confirmed")], None);
    let writes = refuse(&device, &second.op_id).writes;
    assert_eq!(writes.len(), 1);
    match &writes[0] {
        SyncWrite::Update(record) => assert_eq!(**record, row(4.0, "confirmed")),
        other => panic!("an update, not {other:?}"),
    }
}

// ts: packages/engine/core/test/sync/answer.test.ts:192
#[test]
fn changes_nothing_when_an_answer_arrives_a_second_time() {
    let mut device = answered();
    let first = update(&mut device, "one");
    let second = update(&mut device, "two");
    device.answer(&first.op_id, rows(&[row(1.0, "one")], &[]));
    device.answer(&second.op_id, rows(&[row(2.0, "two")], &[]));
    let again = plan_sync_answer(SyncAnswerInput {
        state: &device.state,
        submission_id: &first.op_id,
        keys: &[note_key()],
        answer: rows(&[row(1.0, "one")], &[]),
        document: &device,
        limits: None,
    })
    .unwrap();
    assert!(again.writes.is_empty());
    assert_eq!(again.accepted.len(), 0);
    assert_eq!(device.state.records[NOTE].rev().unwrap().n, 2.0);
}

// ts: packages/engine/core/test/sync/answer.test.ts:212
#[test]
fn answered_record_of_is_the_later_of_the_answer_and_what_was_kept_aside() {
    let contents_of = |record: Option<&SyncRecord>| {
        record.map(|record| record.data().unwrap()["contents"].clone())
    };
    let (row2, row3, aside2, aside3) =
        (row(2.0, "row"), row(3.0, "row"), row(2.0, "aside"), row(3.0, "aside"));
    assert_eq!(contents_of(answered_record_of(Some(&row2), Some(&aside3))), Some(json!("aside")));
    assert_eq!(contents_of(answered_record_of(Some(&row3), Some(&aside2))), Some(json!("row")));
    assert_eq!(contents_of(answered_record_of(None, Some(&aside2))), Some(json!("aside")));
    assert_eq!(contents_of(answered_record_of(Some(&row2), None)), Some(json!("row")));
    assert_eq!(answered_record_of(None, None), None);
}
