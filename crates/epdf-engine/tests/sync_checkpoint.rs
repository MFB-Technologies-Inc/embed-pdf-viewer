//! Each committed sync write's checkpoint batch
//! (`packages/engine/main/test/sync-checkpoint.test.ts`): a store that
//! only sees the batches holds the generation the engine counts, and a
//! document restored from it holds the same queue and records.
//!
//! Upstream runs each case on wasm and on native; there is one engine
//! here. Upstream's `check` rebuilds a bare record store from the stored
//! generation; here a second copy of the file opens and restores it, which
//! checks the same queue and records through the wire, and what upstream
//! reads from the rebuilt store's state is read from the restored copy's
//! generation and what it shows.

mod common;

use std::collections::BTreeMap;

use common::sync_network::*;
use common::sync_storage::*;
use epdf_engine::sync::stringify_sync_change;
use epdf_engine::sync::types::{SyncAnswer, SyncChange, SyncRecord, SyncSubmission};
use serde_json::{Value, json};
use test_support::checkpoint_rows::CheckpointRows;

/// `open(prefer)`: `ann` on a server-ordered copy of hello_world, its
/// storage the batches alone.
struct Stored {
    engine: Engine,
    bytes: Vec<u8>,
    doc: Doc,
    page: Value,
    rows: CheckpointRows,
    initial: Generation,
}

fn open() -> Stored {
    let engine = Engine::default();
    let bytes = test_support::fixture(HELLO);
    let (mut doc, _, _) =
        open_stored(&engine, "checkpoint", Source::Bytes(&bytes), &server_writer("ann"), None)
            .expect("open");
    let page = doc.first_page();
    let initial = full_checkpoint(&doc, "ann", "start");
    Stored { engine, bytes, doc, page, rows: CheckpointRows::default(), initial }
}

impl Stored {
    /// `check()`: the batches add up to the generation the engine counts,
    /// and a copy restored from them holds the same queue and records.
    /// Answers the copy.
    fn check(&mut self) -> Doc {
        commit_into(&mut self.doc, &mut self.rows);
        let saved = self.rows.read(&self.initial.0);
        let full = full_checkpoint(&self.doc, "ann", "start");
        assert_eq!(saved, full);
        let (mut copy, _, _) = open_stored(
            &self.engine,
            "copy",
            Source::Bytes(&self.bytes),
            &server_writer("ann"),
            Some(&saved),
        )
        .expect("reload");
        assert_eq!(full_checkpoint(&copy, "ann", "start"), full);
        let fingerprint = |submission: &SyncSubmission| {
            (
                submission.submission_id.clone(),
                stringify_sync_change(&submission.change, Default::default()).unwrap(),
            )
        };
        assert_eq!(
            copy.pending().expect("pending").iter().map(fingerprint).collect::<Vec<_>>(),
            self.doc.pending().expect("pending").iter().map(fingerprint).collect::<Vec<_>>(),
        );
        assert_eq!(records_of(&mut copy), records_of(&mut self.doc));
        copy
    }

    /// Close the document and open the file again from what the rows hold
    /// (`reopen`); the rows go on taking the new document's batches.
    fn reopen(&mut self) {
        commit_into(&mut self.doc, &mut self.rows);
        self.doc.close();
        let saved = self.rows.read(&self.initial.0);
        let (doc, _, _) = open_stored(
            &self.engine,
            "again",
            Source::Bytes(&self.bytes),
            &server_writer("ann"),
            Some(&saved),
        )
        .expect("reopen");
        self.doc = doc;
    }

    /// Every batch committed so far, into the rows.
    fn drain(&mut self) {
        commit_into(&mut self.doc, &mut self.rows);
    }

    /// A plain server-ordered copy of the file, with no storage.
    fn plain(&self, label: &str) -> Doc {
        let options = server_writer("ann");
        self.engine.open(label, Source::Bytes(&self.bytes), &options).expect("open")
    }

    fn create(&mut self, data: Value) -> Value {
        let page = self.page.clone();
        self.doc.create(&page, data).expect("create")["annotation"].clone()
    }

    fn create_result(&mut self, data: Value) -> Result<Value, epdf_engine::error::EngineError> {
        let page = self.page.clone();
        self.doc.create(&page, data)
    }

    fn list(&mut self) -> Vec<Value> {
        let page = self.page.clone();
        self.doc.list(&page)
    }
}

fn records_of(doc: &mut Doc) -> Vec<Value> {
    doc.snapshot().expect("snapshot").records.iter().map(|row| row.as_value().clone()).collect()
}

/// A generation's pending submissions: `(position, submissionId)`.
fn positions(generation: &Generation) -> Vec<(u64, String)> {
    generation.0["pending"]
        .as_array()
        .expect("pending")
        .iter()
        .map(|stored| {
            let id = stored["submissionId"].as_str().expect("an id").to_owned();
            (stored["position"].as_u64().expect("a position"), id)
        })
        .collect()
}

/// `{ ...refuse(entry), records, none: [] }`.
fn accept(entry: &SyncSubmission, records: Vec<SyncRecord>) -> SyncAnswer {
    SyncAnswer { records, none: Vec::new(), ..refuse(entry) }
}

fn rect() -> Value {
    json!({ "x": 10, "y": 30, "width": 40, "height": 50 })
}

fn file_of(record: &SyncRecord) -> String {
    record.resources()["file"].as_str().expect("a file").to_owned()
}

#[test]
// ts: packages/engine/main/test/sync-checkpoint.test.ts:107
fn a_recovered_queue_can_accept_another_write_and_settle_an_older_answer_first() {
    let mut stored = open();
    let first = stored.create(json!({ "subtype": "square", "rect": rect(), "contents": "one" }));
    stored.doc.update(&first["ref"], json!({ "contents": "two" })).expect("two");
    stored.doc.update(&first["ref"], json!({ "contents": "three" })).expect("three");
    let pending = stored.doc.pending().expect("pending");
    let [a, b, c] = &pending[..] else { panic!("three submissions") };
    stored.doc.answer(&refuse(b)).expect("refuse b");
    let mut recovered = stored.check();
    let generation = full_checkpoint(&recovered, "ann", "start");
    assert_eq!(positions(&generation).iter().map(|(at, _)| *at).collect::<Vec<_>>(), [0, 2]);
    // Upstream queues a later row for the same key on the rebuilt store;
    // the restored copy writes it.
    let key = encode(&a.change.records[0]);
    let reference = recovered.ref_of(&decode(&key)).expect("refOf").expect("shown");
    recovered.update(&reference, json!({ "contents": "four" })).expect("four");
    let pending = recovered.pending().expect("pending");
    let generation = full_checkpoint(&recovered, "ann", "start");
    assert_eq!(positions(&generation).iter().map(|(at, _)| *at).collect::<Vec<_>>(), [0, 2, 3]);
    let ids: Vec<&str> = pending.iter().map(|entry| entry.submission_id.as_str()).collect();
    assert_eq!(ids[..2], [a.submission_id.as_str(), c.submission_id.as_str()]);
    assert_eq!(ids.len(), 3);
    let next = pending[2].submission_id.clone();
    // An older acceptance writes nothing: the newer local row stays shown,
    // and the server's row is kept aside.
    let status = recovered.answer(&accept(a, a.change.records.clone())).expect("accept a");
    assert_eq!(status, SyncAnswerStatus::Settled);
    let page = recovered.first_page();
    assert_eq!(recovered.contents_at(&page, &key), Some(json!("four")));
    let generation = full_checkpoint(&recovered, "ann", "start");
    assert_eq!(
        positions(&generation).into_iter().map(|(_, id)| id).collect::<Vec<_>>(),
        [c.submission_id.clone(), next]
    );
    assert_eq!(generation.0["keptAside"], json!([a.change.records[0].as_value()]));
}

#[test]
// ts: packages/engine/main/test/sync-checkpoint.test.ts:164
fn a_batch_with_one_accepted_creation_and_one_refusal_restores_only_the_accepted_row() {
    let mut stored = open();
    let page = stored.page.clone();
    stored
        .doc
        .apply(json!({ "ops": [
            {
                "type": "annotations.create",
                "page": page,
                "data": { "subtype": "square", "rect": rect(), "contents": "accepted" },
            },
            {
                "type": "annotations.create",
                "page": page,
                "data": { "subtype": "square", "rect": rect(), "contents": "refused" },
            },
        ] }))
        .expect("apply");
    let pending = stored.doc.pending().expect("pending");
    let [entry] = &pending[..] else { panic!("one submission") };
    let [accepted, refused] = &entry.change.records[..] else { panic!("two records") };
    let mut before = stored.check();
    // `before.state.server.unanswered.size`: the keys the restored copy's
    // queue waits on an answer for.
    let unanswered: std::collections::BTreeSet<String> = before
        .pending()
        .expect("pending")
        .iter()
        .flat_map(|waiting| waiting.change.records.iter().map(encode))
        .collect();
    assert_eq!(unanswered.len(), 2);
    let answer = SyncAnswer {
        records: vec![accepted.clone()],
        none: vec![refused.key().expect("a key").clone()],
        ..refuse(entry)
    };
    stored.doc.answer(&answer).expect("answer");
    let mut after = stored.check();
    assert!(positions(&full_checkpoint(&after, "ann", "start")).is_empty());
    assert_eq!(records_of(&mut after), [accepted.as_value().clone()]);
    assert_eq!(stored.list().len(), 1);
}

#[test]
// ts: packages/engine/main/test/sync-checkpoint.test.ts:195
fn a_rolled_back_refusal_preserves_the_relative_order_of_overlapping_creations() {
    let mut stored = open();
    stored.create(json!({ "subtype": "square", "rect": rect(), "contents": "bottom" }));
    stored.create(json!({ "subtype": "square", "rect": rect(), "contents": "top" }));
    let first = stored.doc.pending().expect("pending").remove(0);
    stored.check();
    fail_next_commit(&stored.doc);
    assert!(stored.doc.answer(&refuse(&first)).is_err());
    stored.check();
    assert_eq!(stored.doc.answer(&refuse(&first)).expect("refuse"), SyncAnswerStatus::Settled);
    stored.check();
}

#[test]
// ts: packages/engine/main/test/sync-checkpoint.test.ts:212
fn a_later_refused_attachment_stays_visible_while_an_older_submission_waits() {
    let mut stored = open();
    let page = stored.page.clone();
    let file: &[u8] = &[5, 4, 3];
    let annotation = stored
        .doc
        .create_with(
            &page,
            json!({
                "subtype": "file-attachment",
                "rect": icon_rect(150.0, 150.0),
                "file": { "name": "one.bin" },
            }),
            &[("file", file)],
            None,
        )
        .expect("create")["annotation"]
        .clone();
    stored.check();
    let a = stored.doc.pending().expect("pending").remove(0);
    let replacement = |doc: &mut Doc| {
        doc.update_with(
            &annotation["ref"],
            json!({ "file": { "name": "two.bin" } }),
            &[("file", &[9, 8, 7])],
        )
    };
    fail_next_commit(&stored.doc);
    assert!(replacement(&mut stored.doc).is_err());
    stored.check();
    replacement(&mut stored.doc).expect("replace");
    stored.check();
    let b = stored.doc.pending().expect("pending").remove(1);
    let old_id = file_of(&a.change.records[0]);
    let new_id = file_of(&b.change.records[0]);
    let last = stored.rows.changes.last().expect("a batch");
    assert_eq!(last.resources.keys().collect::<Vec<_>>(), [&new_id]);
    stored.doc.answer(&refuse(&b)).expect("refuse b");
    stored.check();
    assert!(stored.rows.changes.last().expect("a batch").effective.is_empty());
    assert_eq!(stored.rows.resources[&old_id], file);
    assert_eq!(stored.rows.resources[&new_id], [9, 8, 7]);
    let size = stored.rows.changes.len();
    assert_eq!(stored.doc.answer(&refuse(&b)).expect("again"), SyncAnswerStatus::Ignored);
    commit_into(&mut stored.doc, &mut stored.rows);
    assert_eq!(stored.rows.changes.len(), size);
    stored.doc.answer(&refuse(&a)).expect("refuse a");
    stored.check();
    let mut released = stored.rows.changes.last().expect("a batch").released.clone();
    released.sort();
    let mut expected = vec![old_id, new_id];
    expected.sort();
    assert_eq!(released, expected);
    assert_eq!(stored.rows.resources, BTreeMap::new());
}

#[test]
// ts: packages/engine/main/test/sync-checkpoint.test.ts:258
fn one_blob_survives_repeated_writes_broadcasts_and_out_of_order_settlement() {
    let mut stored = open();
    let page = stored.page.clone();
    let annotation = stored
        .doc
        .create_with(
            &page,
            json!({
                "subtype": "file-attachment",
                "rect": icon_rect(150.0, 150.0),
                "file": { "name": "note.bin" },
            }),
            &[("file", &[1, 2, 3])],
            None,
        )
        .expect("create")["annotation"]
        .clone();
    for i in 0..5 {
        stored
            .doc
            .update(&annotation["ref"], json!({ "contents": i.to_string() }))
            .expect("update");
        stored.check();
        assert!(stored.rows.changes.last().expect("a batch").resources.is_empty());
    }
    let pending = stored.doc.pending().expect("pending");
    let change = &pending[0].change;
    let confirmed = change.records[0].with("rev", json!({ "n": 21, "session": "remote" }));
    stored
        .doc
        .apply_change(&SyncChange::new(
            change.base.clone(),
            "remote-op".into(),
            vec![confirmed.clone()],
            change.resources.clone(),
        ))
        .expect("apply");
    stored.check();
    assert_eq!(stored.rows.held.len(), 1);
    assert!(stored.rows.changes.last().expect("a batch").effective.is_empty());
    for entry in pending.iter().rev() {
        stored.doc.answer(&refuse(entry)).expect("refuse");
        stored.check();
    }
    assert!(stored.rows.held.is_empty());
    let effective: Vec<&Value> = stored.rows.effective.iter().map(|(_, row)| row).collect();
    assert_eq!(effective, [confirmed.as_value()]);
    let named: usize = stored.rows.changes.iter().map(|batch| batch.resources.len()).sum();
    assert_eq!(named, 1);
    let released: usize = stored.rows.changes.iter().map(|batch| batch.released.len()).sum();
    assert_eq!(released, 0);
}

#[test]
// ts: packages/engine/main/test/sync-checkpoint.test.ts:294
fn a_hidden_reply_its_deleted_parent_and_a_restored_parent_rebuild_the_same_waiting_index() {
    let mut stored = open();
    let annotation =
        stored.create(json!({ "subtype": "text", "rect": rect(), "contents": "parent" }));
    stored.create(json!({
        "subtype": "text",
        "rect": icon_rect(150.0, 150.0),
        "contents": "child",
        "reply": { "to": annotation["ref"] },
    }));
    for entry in stored.doc.pending().expect("pending") {
        stored.doc.answer(&accept(&entry, entry.change.records.clone())).expect("accept");
    }
    stored.check();
    stored.doc.delete(&annotation["ref"]).expect("delete");
    // Upstream reads the rebuilt waiting index; the restored copy hides the
    // waiting reply as the document does.
    let mut deleted = stored.check();
    let page = stored.page.clone();
    assert_eq!(deleted.list(&page).len(), stored.list().len());
    assert!(stored.list().is_empty());
    assert_eq!(stored.rows.effective.len(), 2);
    let removal = stored.doc.pending().expect("pending").remove(0);
    stored.doc.answer(&refuse(&removal)).expect("refuse");
    let mut restored = stored.check();
    assert_eq!(restored.list(&page).len(), 2);
    assert_eq!(stored.list().len(), 2);
}

#[test]
// ts: packages/engine/main/test/sync-checkpoint.test.ts:327
fn reloading_after_each_transition_matches_an_uninterrupted_history() {
    let mut stored = open();
    let refs: Vec<Value> = (0..3)
        .map(|i| {
            let rect = json!({ "x": 10 + i * 50, "y": 30, "width": 40, "height": 50 });
            stored.create(json!({ "subtype": "square", "rect": rect }))["ref"].clone()
        })
        .collect();
    let mut seed: u32 = 937;
    let mut choose = |n: usize| {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        seed as usize % n
    };
    for step in 0..40u64 {
        let pending = stored.doc.pending().expect("pending");
        if step < 3 || pending.is_empty() || choose(3) == 0 {
            let reference = &refs[choose(refs.len())];
            stored.doc.update(reference, json!({ "contents": step.to_string() })).expect("update");
        } else {
            let entry = &pending[choose(pending.len())];
            let change = &entry.change;
            let confirmed: Vec<SyncRecord> = change
                .records
                .iter()
                .map(|record| record.with("rev", json!({ "n": 100 + step, "session": "remote" })))
                .collect();
            if step % 4 == 0 {
                let remote = SyncChange::new(
                    change.base.clone(),
                    format!("remote-{step}"),
                    confirmed,
                    change.resources.clone(),
                );
                stored.doc.apply_change(&remote).expect("apply");
            } else if step % 4 == 1 && step > 10 {
                stored.doc.answer(&refuse(entry)).expect("refuse");
            } else {
                stored.doc.answer(&accept(entry, confirmed)).expect("accept");
            }
        }
        stored.check();
    }
}

fn encode(record: &SyncRecord) -> String {
    epdf_engine::sync::encode_sync_key(record.key().expect("a key"))
}

// `sync-storage.test.ts`: the worker's part of publishing a checkpoint.

fn square() -> Value {
    json!({ "subtype": "square", "rect": { "x": 12, "y": 34, "width": 60, "height": 40 }, "contents": "local" })
}

fn fingerprints(doc: &mut Doc) -> Vec<(String, String)> {
    doc.pending()
        .expect("pending")
        .iter()
        .map(|entry| {
            let change = stringify_sync_change(&entry.change, Default::default()).unwrap();
            (entry.submission_id.clone(), change)
        })
        .collect()
}

fn snapshot_of(doc: &mut Doc) -> Value {
    let snapshot = doc.snapshot().expect("snapshot");
    let resources: BTreeMap<String, Vec<u8>> = snapshot.resources.clone().into_iter().collect();
    json!({
        "base": serde_json::to_value(&snapshot.base).unwrap(),
        "records": snapshot.records.iter().map(|row| row.as_value().clone()).collect::<Vec<_>>(),
        "resources": resources,
    })
}

fn names(doc: &mut Doc, page: &Value) -> Vec<Value> {
    doc.list(page).iter().map(|shown| shown["nm"].clone()).collect()
}

fn named(page: &Value, name: &str) -> Value {
    json!({ "kind": "named", "page": page, "name": name })
}

#[test]
// ts: packages/engine/main/test/sync-storage.test.ts:157
fn three_child_first_transfers_retain_files_stack_and_outstanding_decisions_across_reopen() {
    let mut stored = open();
    let page = stored.page.clone();
    let mut seed = stored.plain("seed");
    seed.create(&page, square()).expect("square");
    seed.create_with(
        &page,
        json!({ "subtype": "file-attachment", "rect": icon_rect(20.0, 40.0), "file": { "name": "early.bin" } }),
        &[("file", &[6, 8, 10])],
        None,
    )
    .expect("file");
    let queued = seed.pending().expect("pending");
    let [parent, child] = &queued[..] else { panic!("two submissions") };
    let base = parent.change.base.clone();
    let resources = child.change.resources.clone();
    let pair = |n: u32| -> (SyncRecord, SyncRecord) {
        let note = &parent.change.records[0];
        let file = &child.change.records[0];
        let name = format!("parent-{n}");
        let reply = format!("reply-{n}");
        let mut file_data = file.data_value().unwrap().clone();
        file_data["nm"] = json!(reply);
        file_data["reply"] = json!({ "to": named(&page, &name), "type": "reply" });
        let mut note_data = note.data_value().unwrap().clone();
        note_data["nm"] = json!(name);
        (
            file.with("key", named(&page, &reply)).with("data", file_data),
            note.with("key", named(&page, &name)).with("data", note_data),
        )
    };
    let change = |records: Vec<SyncRecord>, resources| {
        SyncChange::new(base.clone(), "remote".into(), records, resources)
    };
    for i in 0..3 {
        let (file, note) = pair(i);
        let applied = stored.doc.apply_change(&change(vec![file.clone()], resources.clone()));
        assert_eq!(applied.expect("apply").waiting, [file]);
        stored.doc.apply_change(&change(vec![note], Default::default())).expect("apply");
    }
    let before = names(&mut stored.doc, &page);
    let confirmed = stored.doc.snapshot().expect("snapshot");
    let expected: Vec<Value> =
        ["parent-0", "reply-0", "parent-1", "reply-1", "parent-2", "reply-2"]
            .iter()
            .map(|name| json!(name))
            .collect();
    assert_eq!(before, expected);
    let mut single = stored.plain("one-transfer");
    single.apply_snapshot(&confirmed).expect("apply");
    assert_eq!(names(&mut single, &page), before);
    let options = OpenOptions { sync: Some(SyncOrder::Client), ..server_writer("ann") };
    let mut client =
        stored.engine.open("one-client-transfer", Source::Bytes(&stored.bytes), &options).unwrap();
    client.apply_snapshot(&confirmed).expect("apply");
    assert_eq!(names(&mut client, &page), before);
    stored.drain();
    let keys: Vec<&String> = stored.rows.effective.iter().map(|(key, _)| key).collect();
    let confirmed_keys: Vec<String> = confirmed.records.iter().map(encode).collect();
    assert_eq!(keys, confirmed_keys.iter().collect::<Vec<_>>());
    let confirmed_value = snapshot_of(&mut stored.doc);
    stored.reopen();
    assert_eq!(snapshot_of(&mut stored.doc), confirmed_value);
    assert_eq!(names(&mut stored.doc, &page), before);
    let key = |name: &str| {
        decode(&epdf_engine::sync::encode_sync_key(
            &epdf_engine::sync::types::SyncKey::from_value(&named(&page, name)).unwrap(),
        ))
    };
    let parent_1 = stored.doc.ref_of(&key("parent-1")).expect("refOf").expect("shown");
    stored.doc.delete(&parent_1).expect("delete");
    let parent_0 = stored.doc.ref_of(&key("parent-0")).expect("refOf").expect("shown");
    stored.doc.update(&parent_0, json!({ "contents": "pending" })).expect("update");
    let queue = stored.doc.pending().expect("pending");
    let queued_prints = fingerprints(&mut stored.doc);
    let [deletion, edit] = &queue[..] else { panic!("two submissions") };
    let (file, note) = pair(3);
    let incoming = pair(0).1;
    let mut newer_data = incoming.data_value().unwrap().clone();
    newer_data["contents"] = json!("server");
    let newer =
        incoming.with("rev", json!({ "session": "server", "n": 9 })).with("data", newer_data);
    let mixed = stored
        .doc
        .apply_change(&change(vec![newer.clone(), file.clone()], resources.clone()))
        .expect("apply");
    assert_eq!(mixed.kept_aside, [newer]);
    assert_eq!(mixed.waiting, [file]);
    stored.drain();
    assert_eq!(stored.rows.resources.len(), 1);
    let partial = snapshot_of(&mut stored.doc);
    stored.reopen();
    assert_eq!(fingerprints(&mut stored.doc), queued_prints);
    assert_eq!(snapshot_of(&mut stored.doc), partial);
    assert_eq!(stored.doc.ref_of(&key("reply-1")).expect("refOf"), None);
    assert_eq!(
        stored.doc.answer(&accept(edit, edit.change.records.clone())).unwrap(),
        SyncAnswerStatus::Settled
    );
    assert_eq!(stored.doc.answer(&refuse(deletion)).unwrap(), SyncAnswerStatus::Settled);
    stored.drain();
    let settled = stored.rows.changes.len();
    assert_eq!(stored.doc.answer(&refuse(deletion)).unwrap(), SyncAnswerStatus::Ignored);
    stored.drain();
    assert_eq!(stored.rows.changes.len(), settled);
    assert_eq!(names(&mut stored.doc, &page), before);
    stored.doc.apply_change(&change(vec![note], Default::default())).expect("apply");
    assert!(stored.doc.pending().expect("pending").is_empty());
    let held: BTreeMap<String, Vec<u8>> =
        stored.doc.snapshot().expect("snapshot").resources.into_iter().collect();
    assert_eq!(held, resources.clone().into_iter().collect::<BTreeMap<_, _>>());
    let shown = stored.list();
    let by_name = |name: &str| shown.iter().find(|a| a["nm"] == name).cloned();
    assert_eq!(by_name("parent-0").expect("parent-0")["contents"], "server");
    for i in 0..4 {
        let reply = by_name(&format!("reply-{i}")).expect("a reply");
        let parent = stored.doc.ref_of(&key(&format!("parent-{i}"))).expect("refOf");
        assert_eq!(Some(reply["reply"]["to"].clone()), parent);
    }
}

#[test]
// ts: packages/engine/main/test/sync-storage.test.ts:309
fn an_answer_with_no_pdf_writes_waits_for_storage_and_a_duplicate_changes_nothing() {
    let mut stored = open();
    stored.create(square());
    let entry = stored.doc.pending().expect("pending").remove(0);
    stored.drain();
    let before = stored.rows.changes.len();
    // The worker's part: the settlement writes no PDF and still commits a
    // batch, which storage keeps before the answer resolves.
    let status = stored.doc.answer(&accept(&entry, entry.change.records.clone())).unwrap();
    assert_eq!(status, SyncAnswerStatus::Settled);
    stored.drain();
    assert_eq!(stored.rows.changes.len(), before + 1);
    assert!(stored.rows.pending.is_empty());
    assert!(stored.doc.pending().expect("pending").is_empty());
    let duplicate = stored.doc.answer(&accept(&entry, entry.change.records.clone())).unwrap();
    assert_eq!(duplicate, SyncAnswerStatus::Ignored);
    stored.drain();
    assert_eq!(stored.rows.changes.len(), before + 1);
    stored.reopen();
    assert!(stored.doc.pending().expect("pending").is_empty());
    assert_eq!(records_of(&mut stored.doc), [entry.change.records[0].as_value().clone()]);
}

#[test]
// ts: packages/engine/main/test/sync-storage.test.ts:337
fn undo_redo_import_held_broadcasts_and_refusals_survive_a_restart_replay_is_free() {
    let mut stored = open();
    let page = stored.page.clone();
    let change =
        json!({ "ops": [{ "type": "annotations.create", "page": page, "data": square() }] });
    let create = |doc: &mut Doc| {
        doc.raw(json!({ "kind": "document.apply", "change": change, "opId": "create" }), Vec::new())
            .expect("create")
            .0["result"]
            .clone()
    };
    let first = create(&mut stored.doc);
    create(&mut stored.doc);
    stored.drain();
    assert_eq!(stored.rows.changes.len(), 1);
    let undo = stored.doc.undo(first["meta"]["opId"].as_str().unwrap()).expect("undo");
    stored.doc.undo(undo["meta"]["opId"].as_str().unwrap()).expect("redo");
    let mut other = stored.plain("source");
    other.create(&page, json!({ "subtype": "square", "rect": { "x": 12, "y": 34, "width": 60, "height": 40 }, "contents": "imported" }))
        .expect("create");
    let bundle = other.export(None);
    stored.doc.import(bundle, "restore").expect("import");
    stored.drain();
    assert_eq!(stored.rows.pending.len(), 4);
    let queue = stored.doc.pending().expect("pending");
    let row = &queue[0].change.records[0];
    let mut data = row.data_value().unwrap().clone();
    data["contents"] = json!("remote");
    let incoming = row.with("rev", json!({ "session": "server", "n": 10 })).with("data", data);
    stored
        .doc
        .apply_change(&SyncChange::new(
            queue[0].change.base.clone(),
            "remote".into(),
            vec![incoming],
            Default::default(),
        ))
        .expect("apply");
    stored.drain();
    assert_eq!(stored.rows.held.len(), 1);
    stored.doc.answer(&refuse(&queue[2])).expect("refuse");
    let pending = fingerprints(&mut stored.doc);
    let expected = snapshot_of(&mut stored.doc);
    assert_eq!(stored.list().len(), 2);
    stored.reopen();
    assert_eq!(fingerprints(&mut stored.doc), pending);
    assert_eq!(snapshot_of(&mut stored.doc), expected);
    stored.doc.answer(&refuse(&queue[1])).expect("refuse");
    stored.doc.answer(&accept(&queue[0], queue[0].change.records.clone())).expect("accept");
    assert!(stored.list().iter().any(|shown| shown["contents"] == "remote"));
}

#[test]
// ts: packages/engine/main/test/sync-storage.test.ts:793
fn a_native_rollback_publishes_nothing_and_retrying_the_same_operation_stores_one_submission() {
    let mut stored = open();
    let page = stored.page.clone();
    let sent = std::rc::Rc::new(std::cell::Cell::new(0));
    let counted = sent.clone();
    stored.doc.on_pending(Box::new(move || counted.set(counted.get() + 1))).expect("onPending");
    let create = |doc: &mut Doc| {
        doc.raw(
            json!({ "kind": "annotations.create", "page": page, "draft": square(), "opId": "retry-after-rollback" }),
            Vec::new(),
        )
        .map(|(result, _)| result["result"].clone())
    };
    fail_next_commit(&stored.doc);
    assert!(create(&mut stored.doc).is_err());
    stored.drain();
    assert!(stored.rows.changes.is_empty());
    assert!(stored.doc.pending().expect("pending").is_empty());
    assert!(stored.list().is_empty());
    assert_eq!(sent.get(), 0);
    assert!(stored.doc.events.borrow().is_empty());

    let created = create(&mut stored.doc).expect("create");
    let pending = fingerprints(&mut stored.doc);
    assert_eq!(pending.len(), 1);
    assert_eq!(create(&mut stored.doc).expect("again"), created);
    assert_eq!(fingerprints(&mut stored.doc), pending);
    stored.drain();
    assert_eq!(stored.rows.changes.len(), 1);
    assert_eq!(stored.rows.pending.len(), 1);
    assert_eq!(stored.list(), [created["annotation"].clone()]);
}

#[test]
// ts: packages/engine/main/test/sync-storage.test.ts:1179
fn a_post_commit_failure_never_exposes_the_changed_pdf_to_a_reader_or_sender() {
    let mut stored = open();
    // The worker's part: a failure once the native commit kept the write
    // tells the main half that only recovery can go on.
    fail_commit_at(&stored.doc, epdf_engine::session::document::CommitFailure::Commit);
    let error = stored.create_result(square()).expect_err("after the commit");
    assert_eq!(error.details, Some(json!({ "reason": "recovery-required", "outcome": "worker" })));
    stored.drain();
    assert!(stored.rows.changes.is_empty());
}
