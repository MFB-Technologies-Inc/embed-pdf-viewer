//! Server ordering through the public handle
//! (`packages/engine/main/test/sync-server.test.ts`), refusals included.
//! The `onPending` sender cases come with the viewer's sender.
//!
//! Upstream runs each case inline and through a worker; a host is both
//! here. Upstream's `agree` also compares rendered pixels; here two
//! devices agree on their records and on what each annotation shows, and a
//! copy of the download shows what the device does.

mod common;

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use common::sync_network::*;
use epdf_engine::auth::scope::permission_flags::permission_flags_of;
use epdf_engine::cancel::CancelToken;
use epdf_engine::error::EngineErrorCode;
use epdf_engine::identity::{PageObjectNumber, PageRef};
use epdf_engine::sync::reconcile::{
    SyncReconcileInput, SyncReconcileResult, reconcile_sync_change,
};
use epdf_engine::sync::rights::SyncAuthorContext;
use epdf_engine::sync::types::{
    SyncAnswer, SyncRecord, SyncResources, SyncSnapshot, SyncSubmission,
};
use epdf_engine::sync::{
    encode_sync_key, parse_sync_answer, parse_sync_change, parse_sync_snapshot,
    stringify_sync_answer, stringify_sync_change, stringify_sync_snapshot,
};
use serde_json::{Value, json};

fn rect() -> Value {
    json!({ "x": 20, "y": 30, "width": 60, "height": 40 })
}

fn circle() -> Value {
    json!({ "subtype": "circle", "rect": rect(), "contents": "early" })
}

struct Fixture {
    ann: Engine,
    bob: Engine,
    file: SyncFile,
}

fn fixture() -> Fixture {
    let ann = Engine::default();
    let bob = Engine::default();
    let file = sync_file_turned(&ann, 90);
    Fixture { ann, bob, file }
}

impl Fixture {
    /// `on.open(bytes, { sync: 'server', scope: ['*'], identity, ...options })`.
    fn open_with(&self, on: &Engine, scope: Option<Vec<&str>>, bytes: &[u8]) -> Doc {
        let user = if std::ptr::eq(on, &self.ann) { "ann" } else { "bob" };
        let options = OpenOptions {
            sync: Some(SyncOrder::Server),
            user_id: Some(user.into()),
            scope: Some(scope.unwrap_or(vec!["*"]).into_iter().map(str::to_owned).collect()),
            ..OpenOptions::default()
        };
        on.open("server", Source::Bytes(bytes), &options).expect("open")
    }

    fn open(&self, on: &Engine) -> Doc {
        self.open_with(on, None, &self.file.bytes)
    }

    /// Both devices settled everything and show the same thing; a copy of
    /// the first's download shows what it does (`agree`).
    fn agree(&self, a: &mut Doc, b: &mut Doc) {
        for doc in [&mut *a, &mut *b] {
            assert!(doc.pending().unwrap().is_empty(), "a submission waits");
        }
        // A whole number and its float alike: a row a test built carries
        // the one, the same row read back the other.
        assert_semantic_eq(
            &sorted_snapshot(&a.snapshot().unwrap()),
            &sorted_snapshot(&b.snapshot().unwrap()),
            "the two devices' records",
        );
        let page = &self.file.page;
        let shown = Value::Object(a.annotations_by_key(page).into_iter().collect());
        let theirs = Value::Object(b.annotations_by_key(page).into_iter().collect());
        assert_semantic_eq(&theirs, &shown, "the other device");
        let mut copy = self.open_with(&self.ann, None, &a.download());
        let copied = Value::Object(copy.annotations_by_key(page).into_iter().collect());
        assert_semantic_eq(&copied, &shown, "a copy of the download");
    }
}

/// One room. The first request for an id decides the rows and all retries
/// repeat that decision (`Room`).
#[derive(Default)]
struct Room {
    rows: HashMap<String, SyncRecord>,
    answers: HashMap<String, SyncAnswer>,
}

impl Room {
    fn submit(&mut self, submission: &SyncSubmission, accept: bool) -> SyncAnswer {
        if let Some(saved) = self.answers.get(&submission.submission_id) {
            return saved.clone();
        }
        let mut records = Vec::new();
        let mut none = Vec::new();
        for row in &submission.change.records {
            let key = encode_sync_key(row.key().unwrap());
            let previous = self.rows.get(&key);
            if accept {
                let n = previous.and_then(|p| p.rev()).map_or(0.0, |rev| rev.n) + 1.0;
                let mut confirmed = row.as_value().clone();
                confirmed["rev"]["n"] = json!(n);
                let confirmed = SyncRecord::from_value(confirmed);
                self.rows.insert(key, confirmed.clone());
                records.push(confirmed);
            } else if let Some(previous) = previous {
                records.push(previous.clone());
            } else {
                none.push(row.key().unwrap().clone());
            }
        }
        let mut answer = refuse(submission);
        answer.records = records;
        answer.none = none;
        self.answers.insert(submission.submission_id.clone(), answer.clone());
        answer
    }
}

/// Broadcasts contain only confirmed rows and the bytes needed by another
/// device (`rowsOf`).
fn rows_of(answer: &SyncAnswer, resources: SyncResources) -> SyncSnapshot {
    SyncSnapshot { base: answer.base.clone(), records: answer.records.clone(), resources }
}

/// The `sync.answer` request `answer` makes, and its payloads.
fn answer_request(answer: &SyncAnswer) -> (Value, Vec<Vec<u8>>) {
    let text = stringify_sync_answer(answer, Default::default()).unwrap();
    let mut value: Value = serde_json::from_str(&text).unwrap();
    let mut payloads = Vec::new();
    let mut named = serde_json::Map::new();
    for (id, bytes) in &answer.resources {
        named.insert(id.clone(), json!({ "payload": payloads.len() }));
        payloads.push(bytes.clone());
    }
    value["resources"] = Value::Object(named);
    (json!({ "kind": "sync.answer", "opId": fresh_id("answer"), "answer": value }), payloads)
}

/// What the reference backend decides `submission` against: the file's
/// page, every permission, and `ann` with `scope` (`context`).
fn reconcile(
    f: &Fixture,
    submission: &SyncSubmission,
    current: &SyncSnapshot,
    scope: &[&str],
    originals: Value,
) -> SyncReconcileResult {
    let page = f.file.page["objectNumber"].as_u64().unwrap() as u32;
    let context: SyncAuthorContext = serde_json::from_value(json!({
        "author": { "identity": { "userId": "ann" }, "scope": scope },
        "permissionFlags": serde_json::to_value(permission_flags_of(Some(-1))).unwrap(),
        "protection": null,
    }))
    .unwrap();
    reconcile_sync_change(&SyncReconcileInput {
        context,
        submission: submission.clone(),
        current: current.clone(),
        pages: vec![PageRef::ObjectNumber { object_number: PageObjectNumber::new(page).unwrap() }],
        originals: serde_json::from_value(originals).unwrap(),
    })
    .unwrap()
}

/// A snapshot through its text, as a backend sends it.
fn through_text(snapshot: &SyncSnapshot) -> SyncSnapshot {
    let text = stringify_sync_snapshot(snapshot, Default::default()).unwrap();
    parse_sync_snapshot(&text, Default::default()).unwrap()
}

/// An answer through its text, as a backend sends it.
fn answer_through_text(answer: &SyncAnswer) -> SyncAnswer {
    let text = stringify_sync_answer(answer, Default::default()).unwrap();
    parse_sync_answer(&text, Default::default()).unwrap()
}

#[test]
fn the_reference_backend_restores_confirmed_attachment_bytes_and_dates_on_a_refused_replacement() {
    // ts: packages/engine/main/test/sync-server.test.ts:130
    let f = fixture();
    let mut a = f.open(&f.ann);
    let mut b = f.open(&f.bob);
    let page = f.file.page.clone();
    let current = b.snapshot().unwrap();
    let made = a
        .create_with(
            &page,
            json!({ "subtype": "file-attachment", "rect": icon_rect(150.0, 150.0), "file": { "name": "one.bin" } }),
            &[("file", &[5, 4, 3])],
            None,
        )
        .unwrap();
    let submission = a.pending().unwrap().remove(0);
    let initial = reconcile(&f, &submission, &current, &["*"], json!([]));
    assert!(initial.answer.resources.is_empty());
    assert_eq!(initial.stored.resources, submission.change.resources);
    b.apply_snapshot(&through_text(&initial.stored)).unwrap();
    assert_eq!(a.answer(&answer_through_text(&initial.answer)).unwrap(), SyncAnswerStatus::Settled);
    f.agree(&mut a, &mut b);

    // A confirmed file can predate the current session. Its dates include
    // their own offsets.
    let row = initial.stored.records[0].clone();
    assert_eq!(row.data().unwrap()["subtype"], "file-attachment", "expected file");
    let dates = json!({
        "createdAt": "2020-05-04T03:02:01-07:00",
        "modifiedAt": "2021-06-05T04:03:02+01:00",
    });
    let mut value = row.as_value().clone();
    value["rev"] = json!({ "n": row.rev().unwrap().n as u64 + 1, "session": "remote" });
    for (field, date) in dates.as_object().unwrap() {
        value["data"]["file"][field] = date.clone();
    }
    let confirmed =
        SyncSnapshot { records: vec![SyncRecord::from_value(value)], ..initial.stored.clone() };
    a.apply_snapshot(&confirmed).unwrap();
    b.apply_snapshot(&confirmed).unwrap();

    a.update_with(
        &made["annotation"]["ref"],
        json!({ "file": { "name": "two.bin" } }),
        &[("file", &[1, 2, 3])],
    )
    .unwrap();
    let replacement = a.pending().unwrap().remove(0);
    let refused = reconcile(&f, &replacement, &confirmed, &[], json!([]));
    assert!(refused.stored.records.is_empty());
    assert_eq!(refused.answer.resources, submission.change.resources);
    assert_eq!(a.answer(&answer_through_text(&refused.answer)).unwrap(), SyncAnswerStatus::Settled);
    let attachment = |doc: &mut Doc| {
        doc.list(&page).into_iter().find(|item| item["subtype"] == "file-attachment").unwrap()
    };
    let file = attachment(&mut a)["file"].clone();
    assert_eq!(
        (file["createdAt"].clone(), file["modifiedAt"].clone()),
        (dates["createdAt"].clone(), dates["modifiedAt"].clone())
    );
    f.agree(&mut a, &mut b);
    let mut copy = f.open_with(&f.ann, None, &a.download());
    let file = attachment(&mut copy)["file"].clone();
    assert_eq!(
        (file["createdAt"].clone(), file["modifiedAt"].clone()),
        (dates["createdAt"].clone(), dates["modifiedAt"].clone())
    );
}

#[test]
fn a_server_refusal_of_a_note_edit_also_rolls_back_its_new_popup() {
    // ts: packages/engine/main/test/sync-server.test.ts:205
    let f = fixture();
    let mut a = f.open(&f.ann);
    let mut b = f.open(&f.bob);
    let page = f.file.page.clone();
    let note_key = decode(&f.file.note);
    let popup_key = decode(&f.file.note_popup);
    let note = a.ref_of(&note_key).unwrap().unwrap();
    let owner =
        json!({ "author": "Author", "userId": "author", "createdBy": "author", "groupId": null });
    let originals = json!([
        { "key": note_key.to_value(), "owner": owner },
        { "key": popup_key.to_value(), "owner": owner, "links": [note_key.to_value()] },
    ]);
    let popup = a.ref_of(&popup_key).unwrap().unwrap();
    a.delete(&popup).unwrap();
    let deletion = a.pending().unwrap().remove(0);
    let current = b.snapshot().unwrap();
    let first = reconcile(&f, &deletion, &current, &["*"], originals.clone());
    b.apply_snapshot(&first.stored).unwrap();
    a.answer(&first.answer).unwrap();

    a.create(&page, json!({ "subtype": "popup", "rect": rect(), "open": true, "parent": note }))
        .unwrap();
    let creation = a.pending().unwrap().remove(0);
    let result = reconcile(
        &f,
        &creation,
        &first.stored,
        &["doc.annotate.modify", "annotations:update:self"],
        originals,
    );
    assert!(result.stored.records.is_empty());
    let mut reasons: Vec<Value> =
        result.refused.iter().map(|r| serde_json::to_value(r.reason).unwrap()).collect();
    reasons.sort_by_key(|reason| reason.to_string());
    assert_eq!(reasons, vec![json!("linked-refusal"), json!("permission-denied")]);
    assert_eq!(a.answer(&result.answer).unwrap(), SyncAnswerStatus::Settled);
    f.agree(&mut a, &mut b);
}

#[test]
fn the_latest_confirmed_edit_wins_over_reordered_answers_retries_and_a_lost_response() {
    // ts: packages/engine/main/test/sync-server.test.ts:329
    let f = fixture();
    let mut a = f.open(&f.ann);
    let mut b = f.open(&f.bob);
    let mut room = Room::default();
    let key = decode(&f.file.note);
    let reference = a.ref_of(&key).unwrap().unwrap();
    let other = b.ref_of(&key).unwrap().unwrap();
    a.update(&reference, json!({ "contents": "A" })).unwrap();
    a.update(&reference, json!({ "contents": "B" })).unwrap();
    let pending = a.pending().unwrap();
    let (first, second) = (&pending[0], &pending[1]);
    let original = room.submit(first, true);
    let next = room.submit(second, true);
    assert!(a.snapshot().unwrap().records.is_empty());
    b.apply_snapshot(&rows_of(&next, SyncResources::new())).unwrap();
    b.update(&other, json!({ "contents": "C" })).unwrap();
    let third = b.pending().unwrap().remove(0);
    let broadcast = room.submit(&third, true);
    a.apply_snapshot(&rows_of(&broadcast, SyncResources::new())).unwrap();
    assert_eq!(a.snapshot().unwrap().records[0].data().unwrap()["contents"], "C");
    let shown = a.list(&f.file.page);
    let note = shown.iter().find(|row| row["nm"] == "file-note").unwrap();
    assert_eq!(note["contents"], "B");
    assert_eq!(b.answer(&broadcast).unwrap(), SyncAnswerStatus::Settled);
    a.answer(&next).unwrap();
    assert_eq!(a.pending().unwrap(), vec![first.clone()]);
    let retry = room.submit(first, false);
    assert_eq!(retry, original);
    let seen = a.events.borrow().len();
    let text = stringify_sync_answer(&retry, Default::default()).unwrap();
    let parsed = parse_sync_answer(&text, Default::default()).unwrap();
    assert_eq!(a.answer(&parsed).unwrap(), SyncAnswerStatus::Settled);
    assert_eq!(a.answer(&original).unwrap(), SyncAnswerStatus::Ignored);
    let origins: Vec<Value> = a.events.borrow()[seen..]
        .iter()
        .filter(|event| event.get("origin").is_some())
        .map(|event| event["origin"]["kind"].clone())
        .collect();
    assert_eq!(origins, vec![json!("remote")]);
    f.agree(&mut a, &mut b);
}

#[test]
fn persisted_submissions_survive_close_for_delivery_while_a_snapshot_holds_confirmed_rows_only() {
    // ts: packages/engine/main/test/sync-server.test.ts:367
    let f = fixture();
    let mut doc = f.open(&f.ann);
    doc.create(&f.file.page, circle()).unwrap();
    let submission = doc.pending().unwrap().remove(0);
    let id = submission.submission_id.clone();
    let saved = stringify_sync_change(&submission.change, Default::default()).unwrap();
    assert!(doc.snapshot().unwrap().records.is_empty());
    doc.close();
    assert_eq!(code_of(&doc.pending().unwrap_err()), EngineErrorCode::DocNotOpen);
    assert!(doc.on_pending(Box::new(|| {})).is_err());
    let mut room = Room::default();
    let change = parse_sync_change(&saved, Default::default()).unwrap();
    let answer = room.submit(&SyncSubmission { submission_id: id, change }, true);
    assert_eq!(code_of(&doc.answer(&answer).unwrap_err()), EngineErrorCode::DocNotOpen);
    let mut fresh = f.open(&f.ann);
    let mut other = f.open(&f.bob);
    assert_eq!(fresh.answer(&answer).unwrap(), SyncAnswerStatus::Ignored);
    fresh.apply_snapshot(&rows_of(&answer, SyncResources::new())).unwrap();
    other.apply_snapshot(&rows_of(&answer, SyncResources::new())).unwrap();
    assert_eq!(fresh.snapshot().unwrap().records[0].data().unwrap()["contents"], "early");
    f.agree(&mut fresh, &mut other);
}

fn a_refused_delete_preserves_the_ref_stacking_and_earlier_undo_of_a_confirmed_square(
    source: &str,
) {
    let f = fixture();
    let mut a = f.open(&f.ann);
    let mut b = f.open(&f.bob);
    let page = f.file.page.clone();
    let mut room = Room::default();
    let confirm = |a: &mut Doc, b: &mut Doc, room: &mut Room| {
        let answer = room.submit(&a.pending().unwrap()[0], true);
        a.answer(&answer).unwrap();
        b.apply_snapshot(&rows_of(&answer, SyncResources::new())).unwrap();
    };
    let earlier = if source == "created" {
        a.create(&page, json!({ "subtype": "square", "rect": rect(), "interiorColor": "#ff0000" }))
            .unwrap()
    } else {
        let square = a.ref_of(&decode(&f.file.square)).unwrap().unwrap();
        a.update(&square, json!({ "interiorColor": "#ff0000" })).unwrap()
    };
    let reference = earlier["annotation"]["ref"].clone();
    let bounds = earlier["annotation"]["rect"].clone();
    let key = a.key_of(&reference).unwrap().unwrap();
    confirm(&mut a, &mut b, &mut room);
    a.create(&page, json!({ "subtype": "square", "rect": bounds, "interiorColor": "#0000ff" }))
        .unwrap();
    confirm(&mut a, &mut b, &mut room);
    let before = a.list(&page);
    a.delete(&reference).unwrap();
    let refusal = room.submit(&a.pending().unwrap()[0], false);
    a.answer(&refusal).unwrap();

    assert_eq!(a.ref_of(&key).unwrap(), Some(reference.clone()), "{source}");
    assert_eq!(a.list(&page), before, "{source}");
    f.agree(&mut a, &mut b);
    let undo = a.undo(earlier["meta"]["opId"].as_str().unwrap()).unwrap();
    let expected = if source == "created" { "annotations.delete" } else { "annotations.update" };
    assert_eq!(undo["items"][0]["type"], expected, "{source}: {undo}");
    assert_eq!(a.pending().unwrap().len(), 1, "{source}");
}

#[test]
fn a_refused_delete_preserves_the_ref_stacking_and_earlier_undo_of_a_confirmed_created_square() {
    // ts: packages/engine/main/test/sync-server.test.ts:391
    a_refused_delete_preserves_the_ref_stacking_and_earlier_undo_of_a_confirmed_square("created");
}

#[test]
fn a_refused_delete_preserves_the_ref_stacking_and_earlier_undo_of_a_confirmed_edited_square() {
    // ts: packages/engine/main/test/sync-server.test.ts:391
    a_refused_delete_preserves_the_ref_stacking_and_earlier_undo_of_a_confirmed_square("edited");
}

#[test]
fn a_refused_update_followed_by_a_refused_delete_restores_the_confirmed_values() {
    // ts: packages/engine/main/test/sync-server.test.ts:430
    let f = fixture();
    let mut a = f.open(&f.ann);
    let mut b = f.open(&f.bob);
    let mut room = Room::default();
    let made = a.create(&f.file.page, circle()).unwrap();
    let reference = made["annotation"]["ref"].clone();
    let first = room.submit(&a.pending().unwrap()[0], true);
    a.answer(&first).unwrap();
    b.apply_snapshot(&rows_of(&first, SyncResources::new())).unwrap();
    a.update(&reference, json!({ "contents": "unconfirmed" })).unwrap();
    a.delete(&reference).unwrap();
    let pending = a.pending().unwrap();
    let (update, deletion) = (&pending[0], &pending[1]);
    let key = first.records[0].key().unwrap().clone();
    a.answer(&room.submit(deletion, false)).unwrap();
    assert_eq!(a.ref_of(&key).unwrap(), None);
    a.answer(&room.submit(update, false)).unwrap();
    assert_eq!(a.ref_of(&key).unwrap(), Some(reference));
    f.agree(&mut a, &mut b);
}

#[test]
fn a_newer_confirmed_edit_wins_while_a_refused_delete_keeps_its_place() {
    // ts: packages/engine/main/test/sync-server.test.ts:450
    let f = fixture();
    let mut a = f.open(&f.ann);
    let mut b = f.open(&f.bob);
    let mut room = Room::default();
    let made = a.create(&f.file.page, circle()).unwrap();
    let reference = made["annotation"]["ref"].clone();
    let first = room.submit(&a.pending().unwrap()[0], true);
    a.answer(&first).unwrap();
    b.apply_snapshot(&rows_of(&first, SyncResources::new())).unwrap();
    let key = first.records[0].key().unwrap().clone();
    a.delete(&reference).unwrap();
    let refusal = room.submit(&a.pending().unwrap()[0], false);
    let theirs = b.ref_of(&key).unwrap().unwrap();
    b.update(&theirs, json!({ "contents": "later" })).unwrap();
    let later = room.submit(&b.pending().unwrap()[0], true);
    b.answer(&later).unwrap();
    a.apply_snapshot(&rows_of(&later, SyncResources::new())).unwrap();
    a.answer(&refusal).unwrap();
    assert_eq!(a.ref_of(&key).unwrap(), Some(reference));
    f.agree(&mut a, &mut b);
}

#[test]
fn a_refused_update_restores_raw_popup_links_undo_does_not_remove_a_later_change() {
    // ts: packages/engine/main/test/sync-server.test.ts:472
    let f = fixture();
    let mut a = f.open(&f.ann);
    let mut b = f.open(&f.bob);
    let page = f.file.page.clone();
    let before = a.annotations_by_key(&page);
    let note_key = decode(&f.file.note);
    let note = a.ref_of(&note_key).unwrap().unwrap();
    let edit = a.update(&note, json!({ "contents": "refused" })).unwrap();
    let refusal = refuse(&a.pending().unwrap()[0]);
    a.answer(&refusal).unwrap();
    assert_eq!(a.annotations_by_key(&page), before);
    let mut room = Room::default();
    let theirs = b.ref_of(&note_key).unwrap().unwrap();
    b.update(&theirs, json!({ "contents": "accepted" })).unwrap();
    let update = room.submit(&b.pending().unwrap()[0], true);
    b.answer(&update).unwrap();
    a.apply_snapshot(&rows_of(&update, SyncResources::new())).unwrap();
    let undo = a.undo(edit["meta"]["opId"].as_str().unwrap()).unwrap();
    assert_eq!(undo["items"][0]["type"], "skipped", "{undo}");
    let deletion = a.delete(&note).unwrap();
    assert!(deletion["meta"]["opId"].as_str().is_some_and(|id| !id.is_empty()));
    let pending = a.pending().unwrap().remove(0);
    assert!(
        pending
            .change
            .records
            .iter()
            .any(|row| row.key() == Some(&note_key) && row.data().is_none()),
        "{:?}",
        pending.change.records
    );
    a.answer(&room.submit(&pending, false)).unwrap();
    f.agree(&mut a, &mut b);
}

#[test]
fn an_open_popup_and_a_reply_both_return_to_the_original_note_when_refused() {
    // ts: packages/engine/main/test/sync-server.test.ts:501
    let f = fixture();
    let mut a = f.open(&f.ann);
    let mut b = f.open(&f.bob);
    let page = f.file.page.clone();
    let note = a.ref_of(&decode(&f.file.note)).unwrap().unwrap();
    let popup = a.ref_of(&decode(&f.file.note_popup)).unwrap().unwrap();
    a.delete(&popup).unwrap();
    let mut room = Room::default();
    let deletion = room.submit(&a.pending().unwrap()[0], true);
    a.answer(&deletion).unwrap();
    b.apply_snapshot(&rows_of(&deletion, SyncResources::new())).unwrap();
    a.create(&page, json!({ "subtype": "popup", "rect": rect(), "open": true, "parent": note }))
        .unwrap();
    let pending = a.pending().unwrap().remove(0);
    assert_eq!(pending.change.records.len(), 2);
    let mut partial = refuse(&pending);
    partial.none = vec![pending.change.records[0].key().unwrap().clone()];
    assert_eq!(a.answer(&partial).unwrap_err().code, EngineErrorCode::InvalidArg);
    a.answer(&refuse(&pending)).unwrap();
    a.create(
        &page,
        json!({ "subtype": "text", "rect": icon_rect(150.0, 150.0), "reply": { "to": note }, "contents": "not allowed" }),
    )
    .unwrap();
    let reply = a.pending().unwrap().remove(0);
    a.answer(&refuse(&reply)).unwrap();
    f.agree(&mut a, &mut b);
}

/// Upstream also checks that the answer is copied before it is delivered,
/// so a caller that changes it afterwards changes nothing; a borrowed
/// answer can't change while the call runs.
#[test]
fn a_replay_queues_nothing_and_answer_input_is_captured_before_delivery() {
    // ts: packages/engine/main/test/sync-server.test.ts:530
    let f = fixture();
    let mut a = f.open(&f.ann);
    let notified = Rc::new(RefCell::new(0));
    let heard = notified.clone();
    let stop = a.on_pending(Box::new(move || *heard.borrow_mut() += 1)).unwrap();
    let create =
        json!({ "ops": [{ "type": "annotations.create", "page": f.file.page, "data": circle() }] });
    for _ in 0..2 {
        a.call(json!({ "kind": "document.apply", "opId": "stable", "change": create })).unwrap();
    }
    assert_eq!(*notified.borrow(), 1);
    let pending = a.pending().unwrap();
    assert_eq!(pending.len(), 1);
    assert_eq!(a.answer(&refuse(&pending[0])).unwrap(), SyncAnswerStatus::Settled);
    a.sync.off(stop);
    assert!(a.pending().unwrap().is_empty());
}

/// Upstream also zeroes the bytes a caller got from `pending()` and finds
/// the next read unchanged; bytes handed back here are the caller's own
/// copy.
#[test]
fn replacing_an_attachment_keeps_the_original_bytes_until_their_own_answer_arrives() {
    // ts: packages/engine/main/test/sync-server.test.ts:552
    let f = fixture();
    let mut a = f.open(&f.ann);
    let mut b = f.open(&f.bob);
    let original: &[u8] = &[9, 7, 5];
    let replacement: &[u8] = &[6, 4, 2];
    let made = a
        .create_with(
            &f.file.page,
            json!({ "subtype": "file-attachment", "rect": icon_rect(150.0, 150.0), "file": { "name": "example.bin" } }),
            &[("file", original)],
            None,
        )
        .unwrap();
    a.update_with(
        &made["annotation"]["ref"],
        json!({ "file": { "name": "updated.bin" } }),
        &[("file", replacement)],
    )
    .unwrap();
    let pending = a.pending().unwrap();
    let (first, second) = (&pending[0], &pending[1]);
    let mut room = Room::default();
    let initial = room.submit(first, true);
    let last = room.submit(second, true);
    let bytes = |resources: &SyncResources| resources.values().cloned().collect::<Vec<_>>();
    assert_eq!(bytes(&first.change.resources), vec![original.to_vec()]);
    assert_eq!(bytes(&second.change.resources), vec![replacement.to_vec()]);
    b.apply_snapshot(&rows_of(&initial, first.change.resources.clone())).unwrap();
    b.apply_snapshot(&rows_of(&last, second.change.resources.clone())).unwrap();
    assert_eq!(bytes(&a.pending().unwrap()[0].change.resources), vec![original.to_vec()]);
    a.answer(&initial).unwrap();
    assert_eq!(bytes(&a.snapshot().unwrap().resources), vec![original.to_vec()]);
    a.answer(&last).unwrap();
    f.agree(&mut a, &mut b);
}

#[test]
fn unknown_protocol_versions_cannot_apply_a_broadcast_or_settle_a_submission() {
    // ts: packages/engine/main/test/sync-server.test.ts:584
    let f = fixture();
    let mut a = f.open(&f.ann);
    let mut b = f.open(&f.bob);
    a.create(&f.file.page, circle()).unwrap();
    let pending = a.pending().unwrap();
    let unsupported = |error: epdf_engine::error::EngineError| {
        assert_eq!(error.code, EngineErrorCode::InvalidArg, "{error:?}");
        let details = error.details.unwrap();
        assert_eq!(details["reason"], "unsupported-version");
        assert_eq!(details["expected"], 1);
        assert_eq!(details["received"], 2);
    };
    let mut future = pending[0].change.clone();
    future.version = 2;
    unsupported(b.apply_change(&future).unwrap_err());
    assert!(b.snapshot().unwrap().records.is_empty());
    let answer = refuse(&pending[0]);
    let mut later = answer.clone();
    later.version = 2;
    unsupported(a.answer(&later).unwrap_err());
    assert_eq!(a.pending().unwrap(), pending);
    a.answer(&answer).unwrap();
    f.agree(&mut a, &mut b);
}

#[test]
fn malformed_checked_and_cancelled_responses_leave_the_whole_submission_available_for_retry() {
    // ts: packages/engine/main/test/sync-server.test.ts:604
    let f = fixture();
    let mut doc = f.open(&f.ann);
    doc.create(&f.file.page, circle()).unwrap();
    let pending = doc.pending().unwrap();
    let answer = refuse(&pending[0]);
    let mut nothing = answer.clone();
    nothing.none.clear();
    assert_eq!(code_of(&doc.answer(&nothing).unwrap_err()), EngineErrorCode::InvalidArg);
    let checked = epdf_engine::features::sync::client::SyncApplyOptions {
        author: Some(json!({})),
        ..Default::default()
    };
    let refused = doc
        .apply_input(
            &epdf_engine::features::sync::client::SyncChangeInput::Change(
                pending[0].change.clone(),
            ),
            &checked,
        )
        .unwrap_err();
    assert_eq!(refused.code, EngineErrorCode::InvalidArg, "{refused:?}");
    assert_eq!(refused.message, "sync: server rows must be authoritative");
    let cancel = CancelToken::never();
    cancel.cancel();
    let (request, payloads) = answer_request(&answer);
    assert!(doc.raw_cancel(request, payloads, &cancel).is_err());
    assert_eq!(doc.pending().unwrap(), pending);
    doc.answer(&answer).unwrap();
    assert!(doc.pending().unwrap().is_empty());
}

fn without_an_edit_cannot_leave_a_stranded_submission(missing: &str) {
    let f = fixture();
    let scope: Vec<&str> = [
        "doc.open",
        "doc.annotate.modify",
        "doc.annotate.read",
        "doc.annotate.import",
        "doc.download",
    ]
    .into_iter()
    .filter(|capability| *capability != missing)
    .collect();
    let mut doc = f.open_with(&f.ann, Some(scope), &f.file.bytes);
    let before = doc.list(&f.file.page);
    let refused = doc.create(&f.file.page, circle()).unwrap_err();
    assert_eq!(refused.code, EngineErrorCode::Forbidden, "{missing}: {refused:?}");
    assert_eq!(doc.list(&f.file.page), before, "{missing}");
    if missing == "doc.download" {
        assert!(doc.on_pending(Box::new(|| {})).is_err());
        assert_eq!(code_of(&doc.pending().unwrap_err()), EngineErrorCode::Forbidden);
    } else {
        assert!(doc.pending().unwrap().is_empty());
        let base = serde_json::from_value(doc.version()).unwrap();
        let malformed =
            SyncAnswer::new(base, String::new(), Vec::new(), Vec::new(), SyncResources::new());
        assert_eq!(code_of(&doc.answer(&malformed).unwrap_err()), EngineErrorCode::Forbidden);
    }
}

#[test]
fn without_doc_annotate_import_an_edit_cannot_leave_a_stranded_submission() {
    // ts: packages/engine/main/test/sync-server.test.ts:627
    without_an_edit_cannot_leave_a_stranded_submission("doc.annotate.import");
}

#[test]
fn without_doc_download_an_edit_cannot_leave_a_stranded_submission() {
    // ts: packages/engine/main/test/sync-server.test.ts:627
    without_an_edit_cannot_leave_a_stranded_submission("doc.download");
}

/// Server rows are checked whole even without an author, where a client's
/// own snapshot is checked only as an envelope: an extra resource no record
/// names passes in client order and is refused in server order
/// (`LocalDocumentSync.apply`'s `author || table.order === 'server'`). Not
/// an upstream case.
#[test]
fn server_rows_are_checked_whole_where_a_client_snapshot_is_checked_as_an_envelope() {
    let f = fixture();
    let bytes = vec![1u8, 2, 3];
    let id = epdf_engine::features::transfer::bundle::resource_id_of(&bytes).unwrap();
    for order in [SyncOrder::Client, SyncOrder::Server] {
        let options = OpenOptions {
            sync: Some(order),
            scope: Some(vec!["*".into()]),
            ..OpenOptions::default()
        };
        let mut doc = f.ann.open("checked", Source::Bytes(&f.file.bytes), &options).unwrap();
        let mut resources = SyncResources::new();
        resources.insert(id.clone(), bytes.clone());
        let snapshot = SyncSnapshot {
            base: serde_json::from_value(doc.version()).unwrap(),
            records: Vec::new(),
            resources,
        };
        let applied = doc.apply_snapshot(&snapshot);
        match order {
            SyncOrder::Client => assert!(applied.is_ok(), "{applied:?}"),
            SyncOrder::Server => {
                let refused = applied.unwrap_err();
                assert_eq!(refused.code, EngineErrorCode::InvalidArg, "{refused:?}");
                assert!(refused.message.contains("is named by no record"), "{refused:?}");
            }
        }
    }
}

/// The client checks server rows whole before it asks the host
/// (`LocalDocumentSync.apply`'s `assertSyncInput(change)` for
/// `table.order === 'server'`), so a snapshot with a resource no record
/// names is refused as malformed even when it names another file. Without
/// that check the host's base check would answer first, with
/// `other-version`. Not an upstream case.
#[test]
fn a_server_snapshot_is_checked_whole_before_the_host_checks_its_base() {
    let f = fixture();
    let mut doc = f.open(&f.ann);
    let bytes = vec![1u8, 2, 3];
    let id = epdf_engine::features::transfer::bundle::resource_id_of(&bytes).unwrap();
    let mut resources = SyncResources::new();
    resources.insert(id, bytes);
    let other_file = epdf_engine::sync::types::SyncBase {
        sha256: "b".repeat(64),
        size_bytes: 1,
        layer_sha256: None,
    };
    let snapshot = SyncSnapshot { base: other_file, records: Vec::new(), resources };
    let refused = doc.apply_snapshot(&snapshot).unwrap_err();
    assert_eq!(refused.code, EngineErrorCode::InvalidArg, "{refused:?}");
    assert!(refused.message.contains("is named by no record"), "{refused:?}");
}
