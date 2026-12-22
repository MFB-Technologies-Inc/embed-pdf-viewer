//! Server ordering through the public handle
//! (`packages/engine/main/test/sync-server.test.ts`): the cases that settle
//! without a refusal putting back what the file came with. The refusal
//! cases come with refusal restore (CU-C4c); the `onPending` sender cases
//! with the viewer's sender.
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
use epdf_engine::cancel::CancelToken;
use epdf_engine::error::EngineErrorCode;
use epdf_engine::sync::types::{
    SyncAnswer, SyncRecord, SyncResources, SyncSnapshot, SyncSubmission,
};
use epdf_engine::sync::{
    encode_sync_key, parse_sync_answer, parse_sync_change, stringify_sync_answer,
    stringify_sync_change,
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
        assert_eq!(
            sorted_snapshot(&a.snapshot().unwrap()),
            sorted_snapshot(&b.snapshot().unwrap())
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
