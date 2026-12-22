//! Restarts between a submission and its answer
//! (`packages/engine/main/test/sync-reconnect.test.ts`).
//!
//! Upstream keeps each writer's generation in a file
//! (`fileSyncStorage`); here each writer's store is the batches its
//! documents committed, replayed by [`CheckpointRows`], and a restart is a
//! close and an open that restores them.

mod common;

use std::cell::RefCell;
use std::collections::HashMap;

use common::sync_network::*;
use common::sync_storage::*;
use epdf_engine::auth::scope::permission_flags::permission_flags_of;
use epdf_engine::identity::{PageObjectNumber, PageRef};
use epdf_engine::sync::reconcile::{SyncReconcileInput, reconcile_sync_change};
use epdf_engine::sync::rights::SyncAuthorContext;
use epdf_engine::sync::types::{SyncAnswer, SyncSnapshot, SyncSubmission};
use epdf_engine::sync::{
    parse_sync_answer, parse_sync_change, stringify_sync_answer, stringify_sync_change,
};
use serde_json::{Value, json};
use test_support::checkpoint_rows::CheckpointRows;

/// A room with one annotation (`room`). Each accepted change replaces its
/// only confirmed row; a submission sent again gets its first answer.
struct Room {
    page: Value,
    current: SyncSnapshot,
    answers: HashMap<String, (String, String, String)>,
}

impl Room {
    fn new(page: &Value, initial: SyncSnapshot) -> Self {
        Self { page: page.clone(), current: initial, answers: HashMap::new() }
    }

    fn snapshot(&self) -> SyncSnapshot {
        self.current.clone()
    }

    fn submit(&mut self, writer: &str, submission: &SyncSubmission, allowed: bool) -> SyncAnswer {
        let body = stringify_sync_change(&submission.change, Default::default()).unwrap();
        if let Some((previous_writer, previous_body, response)) =
            self.answers.get(&submission.submission_id)
        {
            assert_eq!(writer, previous_writer);
            assert_eq!(&body, previous_body);
            return parse_sync_answer(response, Default::default()).unwrap();
        }
        let page = self.page["objectNumber"].as_u64().unwrap() as u32;
        let scope: &[&str] = if allowed { &["*"] } else { &[] };
        let context: SyncAuthorContext = serde_json::from_value(json!({
            "author": { "identity": { "userId": writer }, "scope": scope },
            "permissionFlags": serde_json::to_value(permission_flags_of(Some(-1))).unwrap(),
            "protection": null,
        }))
        .unwrap();
        let change = parse_sync_change(&body, Default::default()).unwrap();
        let result = reconcile_sync_change(&SyncReconcileInput {
            context,
            submission: SyncSubmission { submission_id: submission.submission_id.clone(), change },
            current: self.current.clone(),
            pages: vec![PageRef::ObjectNumber {
                object_number: PageObjectNumber::new(page).unwrap(),
            }],
            originals: Vec::new(),
        })
        .unwrap();
        if !result.stored.records.is_empty() {
            self.current = result.stored;
        }
        let response = stringify_sync_answer(&result.answer, Default::default()).unwrap();
        self.answers
            .insert(submission.submission_id.clone(), (writer.into(), body, response.clone()));
        parse_sync_answer(&response, Default::default()).unwrap()
    }
}

/// One engine, and each writer's store (`devices`): a document opens
/// under its writer's id and restores what that writer's store holds.
#[derive(Default)]
struct Devices {
    engine: Engine,
    stores: RefCell<HashMap<String, (CheckpointRows, Option<Value>)>>,
}

impl Devices {
    fn open(&self, user: &str) -> Doc {
        let saved = self
            .stores
            .borrow()
            .get(user)
            .and_then(|(rows, header)| header.as_ref().map(|header| rows.read(header)));
        let bytes = test_support::fixture(HELLO);
        let (doc, _, _) = open_stored_with(
            &self.engine,
            user.into(),
            Source::Bytes(&bytes),
            &server_writer(user),
            saved.as_ref(),
            json!({}),
        )
        .expect("open");
        let mut stores = self.stores.borrow_mut();
        let (_, header) = stores.entry(user.into()).or_default();
        header.get_or_insert_with(|| full_checkpoint(&doc, user, "generation").0);
        doc
    }

    /// Close `doc`, its writer's store holding every batch it committed.
    fn close(&self, user: &str, mut doc: Doc) {
        let mut stores = self.stores.borrow_mut();
        let (rows, _) = stores.get_mut(user).expect("opened");
        commit_into(&mut doc, rows);
        doc.close();
    }
}

#[test]
// ts: packages/engine/main/test/sync-reconnect.test.ts:80
fn replay_of_a_lost_acceptance_after_two_restarts_preserves_a_newer_broadcast() {
    let devices = Devices::default();
    let mut ann = devices.open("ann");
    let page = ann.first_page();
    let mut server = Room::new(&page, ann.snapshot().expect("snapshot"));
    let rect = json!({ "x": 20, "y": 30, "width": 60, "height": 40 });
    ann.create(&page, json!({ "subtype": "square", "rect": rect, "contents": "first" }))
        .expect("create");
    let first = ann.pending().expect("pending").remove(0);
    let lost = server.submit("ann", &first, true);
    devices.close("ann", ann);

    let mut bob = devices.open("bob");
    bob.apply_snapshot(&server.snapshot()).expect("apply");
    let note = bob.list(&page).remove(0);
    bob.update(&note["ref"], json!({ "contents": "second" })).expect("update");
    let edit = bob.pending().expect("pending").remove(0);
    let accepted = server.submit("bob", &edit, true);
    assert_eq!(bob.answer(&accepted).expect("answer"), SyncAnswerStatus::Settled);
    assert_eq!(server.snapshot().records[0].rev().expect("a rev").n, 2.0);

    let mut offline = devices.open("ann");
    assert_eq!(offline.list(&page)[0]["contents"], "first");
    offline.apply_snapshot(&server.snapshot()).expect("apply");
    assert_eq!(offline.list(&page)[0]["contents"], "first");
    devices.close("ann", offline);

    let mut online = devices.open("ann");
    let retry = online.pending().expect("pending").remove(0);
    assert_eq!(retry.submission_id, first.submission_id);
    let repeated = server.submit("ann", &retry, true);
    assert_eq!(repeated, lost);
    assert_eq!(online.answer(&repeated).expect("answer"), SyncAnswerStatus::Settled);
    assert_eq!(online.answer(&lost).expect("again"), SyncAnswerStatus::Ignored);
    devices.close("ann", online);

    let mut again = devices.open("ann");
    assert!(again.pending().expect("pending").is_empty());
    assert_eq!(
        sorted_snapshot(&again.snapshot().expect("snapshot")),
        sorted_snapshot(&server.snapshot())
    );
    assert_eq!(again.annotations_by_key(&page), bob.annotations_by_key(&page));
    let shown = again.list(&page);
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0]["contents"], "second");
}

#[test]
// ts: packages/engine/main/test/sync-reconnect.test.ts:134
fn a_lost_refusal_stays_refused_after_access_returns_and_the_original_attachment_survives_offline()
{
    let devices = Devices::default();
    let mut ann = devices.open("ann");
    let page = ann.first_page();
    let mut server = Room::new(&page, ann.snapshot().expect("snapshot"));
    let annotation = ann
        .create_with(
            &page,
            json!({ "subtype": "file-attachment", "rect": icon_rect(150.0, 150.0), "file": { "name": "one.bin" } }),
            &[("file", &[5, 4, 3])],
            None,
        )
        .expect("create")["annotation"]
        .clone();
    let create = ann.pending().expect("pending").remove(0);
    let answer = server.submit("ann", &create, true);
    ann.answer(&answer).expect("answer");
    ann.update_with(
        &annotation["ref"],
        json!({ "file": { "name": "two.bin" } }),
        &[("file", &[1, 2, 3])],
    )
    .expect("update");
    let replacement = ann.pending().expect("pending").remove(0);
    let lost = server.submit("ann", &replacement, false);
    assert_eq!(lost.resources, create.change.resources);
    devices.close("ann", ann);

    let mut online = devices.open("ann");
    let retry = online.pending().expect("pending").remove(0);
    assert_eq!(retry.submission_id, replacement.submission_id);
    let response = server.submit("ann", &retry, true);
    assert_eq!(response, lost);
    assert_eq!(online.answer(&response).expect("answer"), SyncAnswerStatus::Settled);
    devices.close("ann", online);

    let mut offline = devices.open("ann");
    assert!(offline.pending().expect("pending").is_empty());
    assert_eq!(
        sorted_snapshot(&offline.snapshot().expect("snapshot")),
        sorted_snapshot(&server.snapshot())
    );
    let shown = offline.list(&page);
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0]["file"]["name"], "one.bin");
}
