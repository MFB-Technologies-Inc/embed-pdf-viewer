//! Port of `packages/engine/core/test/sync/answer.test.ts`.

use std::rc::Rc;

use serde_json::{Value, json};

use super::devices::{CreateSpec, SimDevice, SimFile};
use super::support::{answer_of, last_writes};
use crate::error::EngineErrorCode;
use crate::sync::answer::{SyncAnswerInput, answered_record_of, plan_sync_answer};
use crate::sync::{SyncAnswer, SyncKey, SyncRecord, decode_sync_key};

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

fn answer(records: Vec<SyncRecord>, none: Vec<SyncKey>) -> SyncAnswer {
    answer_of(records, none)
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

// ts: packages/engine/core/test/sync/answer.test.ts:27
#[test]
fn keeps_peer_state_free_of_server_queues_and_rejects_a_server_answer() {
    let mut peer = SimDevice::new("me", Rc::new(SimFile::new(None)), false, None, None);
    let local = update(&mut peer, "local");
    assert!(peer.state.server.is_none());
    let error = plan_sync_answer(SyncAnswerInput {
        state: &peer.state,
        submission_id: &local.op_id,
        keys: &[note_key()],
        answer: &answer(vec![row(7.0, "remote")], vec![]),
        document: &peer,
        limits: None,
    })
    .expect_err("refused");
    assert_eq!(error.code, EngineErrorCode::InvalidArg);
    assert_eq!(stored_contents(&peer), json!("local"));
}

// ts: packages/engine/core/test/sync/answer.test.ts:43
#[test]
fn installs_a_confirmed_row_even_when_it_shares_the_local_provisional_revision() {
    let mut device = answered();
    let local = update(&mut device, "pending");
    let confirmed = row(1.0, "server edit");
    assert_eq!(local.records[0].rev(), confirmed.rev());
    device.answer(&local.op_id, &answer(vec![confirmed.clone()], vec![]));
    assert_eq!(*device.state.records[NOTE], confirmed);
    assert_eq!(contents(&device, NOTE), Some(json!("server edit")));
    assert_eq!(device.state.server.as_ref().unwrap().unanswered.len(), 0);
}

// ts: packages/engine/core/test/sync/answer.test.ts:54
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
    device.answer(&local.op_id, &answer(vec![row(4.0, "older")], vec![]));
    assert_eq!(stored_contents(&device), json!("confirmed"));
}

// ts: packages/engine/core/test/sync/answer.test.ts:65
#[test]
fn keeps_the_newest_confirmed_row_across_pending_edits_with_older_answers() {
    let mut device = answered();
    let confirmed = row(9.0, "last confirmed");
    device.receive(std::slice::from_ref(&confirmed), None);
    let first = update(&mut device, "first edit");
    let second = update(&mut device, "second edit");
    device.answer(&second.op_id, &answer(vec![row(8.0, "stale")], vec![]));
    assert_eq!(contents(&device, NOTE), Some(json!("second edit")));
    device.answer(&first.op_id, &answer(vec![], vec![note_key()]));
    assert_eq!(contents(&device, NOTE), Some(json!("last confirmed")));
    assert_eq!(*device.state.records[NOTE], confirmed);
    assert_eq!(device.state.server.as_ref().unwrap().kept_aside.len(), 0);
}

// ts: packages/engine/core/test/sync/answer.test.ts:79
#[test]
fn refuses_an_answer_that_leaves_a_key_of_the_change_out_or_holds_a_record_that_is_not_valid() {
    let mut device = answered();
    let change = update(&mut device, "mine");
    let keys = [note_key()];
    let plan = |answer: &SyncAnswer| {
        plan_sync_answer(SyncAnswerInput {
            state: &device.state,
            submission_id: &change.op_id,
            keys: &keys,
            answer,
            document: &device,
            limits: None,
        })
    };
    let error = plan(&answer(vec![], vec![])).expect_err("refused");
    assert_eq!(error.code, EngineErrorCode::InvalidArg);
    let invalid = row(1.0, "x").with("rev", json!({ "n": 0, "session": "" }));
    let error = plan(&answer(vec![invalid], vec![])).expect_err("refused");
    assert_eq!(error.code, EngineErrorCode::InvalidArg);
}

// ts: packages/engine/core/test/sync/answer.test.ts:99
#[test]
fn removes_an_annotation_the_change_made_when_the_server_has_no_row_for_it() {
    let mut device = answered();
    let change = device
        .create(CreateSpec { subtype: Some("square".into()), ..CreateSpec::default() })
        .expect("made");
    let key = change.records[0].key().unwrap().clone();
    let text = change.records[0].key_text().unwrap().to_owned();
    device.answer(&change.op_id, &answer(vec![], vec![key]));
    assert!(device.annotation_at(&text).is_none());
    assert!(!device.state.records.contains_key(&text));
}

// ts: packages/engine/core/test/sync/answer.test.ts:108
#[test]
fn puts_an_annotation_from_the_file_back_as_the_file_has_it_when_the_server_has_no_row_for_it() {
    let mut device = answered();
    let change = update(&mut device, "refused");
    device.answer(&change.op_id, &answer(vec![], vec![note_key()]));
    let types: Vec<String> =
        last_writes(&device).into_iter().map(|write| write[0].clone()).collect();
    assert_eq!(types, vec!["revert"]);
    assert_eq!(contents(&device, NOTE), Some(json!("from the file")));
}

// ts: packages/engine/core/test/sync/answer.test.ts:116
#[test]
fn shows_the_server_row_whose_n_is_the_servers_own() {
    let mut device = answered();
    let change = update(&mut device, "mine");
    device.answer(&change.op_id, &answer(vec![row(7.0, "stored")], vec![]));
    assert_eq!(contents(&device, NOTE), Some(json!("stored")));
    assert_eq!(device.state.records[NOTE].rev().unwrap().n, 7.0);
}

// ts: packages/engine/core/test/sync/answer.test.ts:124
#[test]
fn changes_nothing_when_an_answer_arrives_a_second_time() {
    let mut device = answered();
    let first = update(&mut device, "one");
    let second = update(&mut device, "two");
    device.answer(&first.op_id, &answer(vec![row(1.0, "one")], vec![]));
    device.answer(&second.op_id, &answer(vec![row(2.0, "two")], vec![]));
    let again = plan_sync_answer(SyncAnswerInput {
        state: &device.state,
        submission_id: &first.op_id,
        keys: &[note_key()],
        answer: &answer(vec![row(1.0, "one")], vec![]),
        document: &device,
        limits: None,
    })
    .unwrap();
    assert!(again.writes.is_empty());
    assert_eq!(again.accepted.len(), 0);
    assert_eq!(device.state.records[NOTE].rev().unwrap().n, 2.0);
}

// ts: packages/engine/core/test/sync/answer.test.ts:144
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
