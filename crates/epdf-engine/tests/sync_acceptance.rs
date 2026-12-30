//! Cases every `doc.sync` has to answer, wherever it keeps its tables
//! (`packages/engine/main/test/sync-acceptance.test.ts`): a listener added
//! after edits, a file opened with a saved layer, a local write that meets
//! an apply, and a stamp replaced right after its write.
//!
//! Upstream's "a local write that meets an apply" asks for both writes in
//! one turn; a host answers each call before the next, so each order runs
//! as the queue would run it. Upstream's queued abort of an apply is the
//! main thread's queue, which a host does not have: that step is left out.

mod common;

use common::sync_network::*;
use epdf_engine::error::EngineErrorCode;
use epdf_engine::features::sync::client::{SyncApplyOptions, SyncChangeInput};
use epdf_engine::features::transfer::limits::DEFAULT_BUNDLE_LIMITS;
use epdf_engine::sync::types::{SyncChange, SyncDrop, SyncDropReason, SyncRecord, SyncSnapshot};
use serde_json::{Value, json};

struct Fixture {
    engine: Engine,
    file: SyncFile,
}

fn fixture() -> Fixture {
    let engine = Engine::default();
    let file = sync_file(&engine);
    Fixture { engine, file }
}

impl Fixture {
    fn copy(&self, label: &str, user: &str) -> Doc {
        self.engine.open_copy(label, &self.file.bytes, user)
    }
}

fn rev_n(record: Option<&SyncRecord>) -> Option<u64> {
    record.and_then(|r| r.rev()).map(|rev| rev.n as u64)
}

#[test]
fn the_editor_a_live_peer_and_a_reopened_snapshot_restore_the_same_reply() {
    let f = fixture();
    let page = &f.file.page;
    let mut editor = f.copy("editor", "editor");
    let mut peer = f.copy("peer", "peer");
    let mut restored = f.copy("restored", "restored");
    let mut other = f.copy("other", "other");
    let sent = editor.listen();
    let note = editor.ref_at(page, &f.file.note);
    let child = editor.ref_at(page, &f.file.reply);
    editor.update(&child, json!({ "contents": "old" })).unwrap();
    editor
        .apply(json!({ "ops": [
            { "type": "annotations.update", "ref": child, "patch": { "contents": "edited" } },
            { "type": "annotations.delete", "ref": note },
        ] }))
        .unwrap();
    let saved = editor.snapshot().unwrap();
    let sent1 = sent.borrow()[1].clone();
    assert_eq!(
        json_of(record_at(&saved.records, &f.file.reply)),
        json_of(record_at(&sent1.records, &f.file.reply))
    );
    peer.apply_change(&sent1).unwrap();
    restored.apply_snapshot(&saved).unwrap();
    for contents in ["first", "newer"] {
        let at = other.ref_at(page, &f.file.note);
        other.update(&at, json!({ "contents": contents })).unwrap();
    }
    let newer = other.snapshot().unwrap();
    let sent0 = sent.borrow()[0].clone();
    for doc in [&mut editor, &mut peer, &mut restored] {
        doc.apply_snapshot(&newer).unwrap();
        assert_eq!(doc.apply_change(&sent0).unwrap().superseded.len(), 1);
        assert_eq!(doc.contents_at(page, &f.file.reply), Some(json!("edited")));
    }
    expect_same(&mut [&mut editor, &mut peer, &mut restored], page, "parent returned");
}

#[test]
fn a_new_attached_reply_sent_with_a_parent_delete_survives_transfer_undo_and_redo() {
    let f = fixture();
    let page = &f.file.page;
    let mut doc = f.copy("new-reply", "editor");
    let sent = doc.listen();
    let note = doc.ref_at(page, &f.file.note);
    let file = vec![1u8, 2, 3, 4];
    let (result, _) = doc
        .raw(
            json!({ "kind": "document.apply", "change": { "ops": [
                { "type": "annotations.create", "page": page, "data": {
                    "subtype": "file-attachment", "rect": icon_rect(10.0, 10.0),
                    "file": { "name": "example.bin" }, "reply": { "to": note } },
                  "resources": { "file": { "payload": 0 } } },
                { "type": "annotations.delete", "ref": note },
            ] } }),
            vec![file.clone()],
        )
        .unwrap();
    let op_id = result["result"]["meta"]["opId"].as_str().unwrap().to_owned();
    let saved = doc.snapshot().unwrap();
    assert_eq!(saved.resources.values().cloned().collect::<Vec<_>>(), vec![file]);
    assert_eq!(saved.resources, sent.borrow()[0].resources);
    let child = saved
        .records
        .iter()
        .find(|r| r.data().is_some_and(|d| d["subtype"] == "file-attachment"))
        .unwrap()
        .clone();
    let child_key = epdf_engine::sync::encode_sync_key(child.key().unwrap());
    assert_eq!(child.data().unwrap()["reply"]["to"], decode(&f.file.note).to_value());
    let undo = doc.undo(&op_id).unwrap();
    assert!(record_at(&doc.snapshot().unwrap().records, &child_key).unwrap().data().is_none());
    doc.undo(undo["meta"]["opId"].as_str().unwrap()).unwrap();
    let redone = doc.snapshot().unwrap();
    assert_eq!(record_at(&redone.records, &child_key).unwrap().data(), child.data());
    assert_eq!(redone.resources, saved.resources);
}

#[test]
fn undo_and_redo_of_the_batch_keep_the_reply_at_the_revision_of_the_last_write() {
    let f = fixture();
    let page = &f.file.page;
    let mut doc = f.copy("undo-batch", "editor");
    let original = doc.contents_at(page, &f.file.reply);
    let reply = doc.ref_at(page, &f.file.reply);
    let note = doc.ref_at(page, &f.file.note);
    let changed = doc
        .apply(json!({ "ops": [
            { "type": "annotations.update", "ref": reply, "patch": { "contents": "edited" } },
            { "type": "annotations.delete", "ref": note },
        ] }))
        .unwrap();
    let undo = doc.undo(changed["meta"]["opId"].as_str().unwrap()).unwrap();
    assert_eq!(doc.contents_at(page, &f.file.reply), original);
    doc.undo(undo["meta"]["opId"].as_str().unwrap()).unwrap();
    assert_eq!(doc.shown_at(page, &f.file.reply), None);
    let snapshot = doc.snapshot().unwrap();
    let record = record_at(&snapshot.records, &f.file.reply).unwrap();
    assert_eq!(rev_n(Some(record)), Some(3));
    assert_eq!(record.data().unwrap()["contents"], "edited");
}

// ts: packages/engine/main/test/sync-acceptance.test.ts:246
#[test]
fn each_writer_can_retain_a_file_even_when_another_writer_has_filled_their_byte_limit() {
    let f = fixture();
    let page = &f.file.page;
    let mut from = f.copy("from", "from");
    let mut to = f.copy("to", "to");
    let mut restored = f.copy("restored", "restored");
    let sent = from.listen();
    let note = json!({ "subtype": "text", "rect": icon_rect(10.0, 10.0) });
    let parent = from.create(page, note).unwrap()["annotation"]["ref"].clone();
    for byte in [1u8, 2] {
        from.create_with(
            page,
            json!({ "subtype": "file-attachment", "rect": icon_rect(10.0, 50.0),
                "file": { "name": format!("{byte}.bin") }, "reply": { "to": parent } }),
            &[("file", &vec![byte; 9 * 1024])],
            None,
        )
        .unwrap();
    }
    let sent = sent.borrow().clone();
    let [parent, first, second] = &sent[..] else { panic!("three changes: {}", sent.len()) };
    let mut limits = serde_json::to_value(DEFAULT_BUNDLE_LIMITS).unwrap();
    limits["bundleBytes"] = json!(16 * 1024);
    let limited = |author: Option<&str>| SyncApplyOptions {
        author: author.map(|user| json!({ "identity": { "userId": user }, "scope": ["*"] })),
        limits: Some(limits.clone()),
        ..SyncApplyOptions::default()
    };
    let change = |change: &SyncChange| SyncChangeInput::Change(change.clone());
    let full = vec![SyncDrop {
        record: second.records[0].clone(),
        reason: SyncDropReason::WaitingFull,
        author_id: Some("from".into()),
    }];
    let waits = to.apply_input(&change(first), &limited(Some("from"))).unwrap();
    assert_eq!(waits.waiting.len(), 1);
    let before = to.snapshot().unwrap();
    assert_eq!(to.apply_input(&change(second), &limited(Some("from"))).unwrap().dropped, full);
    assert_eq!(to.snapshot().unwrap(), before);
    let waits = to.apply_input(&change(second), &limited(Some("other"))).unwrap();
    assert_eq!(waits.waiting.len(), 1);
    let together = from.snapshot().unwrap().resources;
    assert_eq!(together.len(), 2);
    assert_eq!(to.snapshot().unwrap().resources, together);
    // A trusted reload can span transfers. It recovers the first writer's
    // allowance from the stamped row, even before its parent arrives.
    restored.apply_input(&SyncChangeInput::Snapshot(before), &limited(None)).unwrap();
    let refused = restored.apply_input(&change(second), &limited(Some("from"))).unwrap();
    assert_eq!(refused.dropped, full);
    let waits = restored.apply_input(&change(second), &limited(None)).unwrap();
    assert_eq!(waits.waiting.len(), 1);
    assert_eq!(restored.snapshot().unwrap().resources, together);
    for target in [&mut to, &mut restored] {
        target.apply_change(parent).unwrap();
        for reply in [first, second] {
            assert!(target.ref_of(reply.records[0].key().unwrap()).unwrap().is_some());
        }
        assert_eq!(target.snapshot().unwrap().resources, together);
    }
}

fn two_replies_keep_their_shared_bytes_through_two_snapshots(subtype: &str) {
    let f = fixture();
    let page = &f.file.page;
    let mut from = f.copy("from", "from");
    let mut to = f.copy("to", "to");
    let parent = from
        .create(
            page,
            json!({ "subtype": "text", "contents": "parent", "rect": icon_rect(10.0, 10.0) }),
        )
        .unwrap();
    let reply = json!({ "to": parent["annotation"]["ref"] });
    let drawing = make_png(8, 4, [255, 0, 0, 255]);
    for x in [50.0, 100.0] {
        if subtype == "stamp" {
            from.create_with(
                page,
                json!({ "subtype": subtype, "reply": reply,
                    "rect": { "x": x, "y": 50, "width": 160, "height": 80 }, "name": "Approved" }),
                &[("appearance", &drawing)],
                None,
            )
            .unwrap();
        } else {
            from.create_with(
                page,
                json!({ "subtype": subtype, "reply": reply, "rect": icon_rect(x, 50.0),
                    "file": { "name": "shared.bin" } }),
                &[("file", &[5, 4, 3])],
                None,
            )
            .unwrap();
        }
    }
    let snap = from.snapshot().unwrap();
    let children: Vec<SyncRecord> = snap
        .records
        .iter()
        .filter(|r| r.data().is_some_and(|d| d["subtype"] == subtype))
        .cloned()
        .collect();
    let note = snap
        .records
        .iter()
        .find(|r| r.data().is_some_and(|d| d["subtype"] == "text"))
        .unwrap()
        .clone();
    assert_eq!(children.len(), 2);
    let resources = snap.resources.clone();
    let with = |records: Vec<SyncRecord>,
                resources: Option<&epdf_engine::sync::types::SyncResources>| {
        SyncChangeInput::Snapshot(SyncSnapshot {
            base: snap.base.clone(),
            records,
            resources: resources.cloned().unwrap_or_default(),
        })
    };
    let mut limits =
        serde_json::to_value(epdf_engine::features::transfer::limits::DEFAULT_BUNDLE_LIMITS)
            .unwrap();
    limits["resourceBytes"] = json!(1);
    let limited = SyncApplyOptions { limits: Some(limits), ..SyncApplyOptions::default() };
    let refused = to.apply_input(&with(children.clone(), Some(&resources)), &limited).unwrap_err();
    assert_eq!(refused.code, EngineErrorCode::PayloadTooLarge);
    assert_eq!(refused.details.as_ref().unwrap()["limit"], "resourceBytes");
    assert!(to.snapshot().unwrap().records.is_empty());
    assert_eq!(resources.len(), 1);
    let waiting = to
        .apply_input(&with(children.clone(), Some(&resources)), &SyncApplyOptions::default())
        .unwrap();
    assert_eq!(waiting.waiting.len(), 2);
    for _ in 0..2 {
        let saved = to.snapshot().unwrap();
        assert_eq!(saved.resources, resources);
        for (id, bytes) in &saved.resources {
            assert_eq!(&resource_id(bytes), id);
        }
    }
    let remove = |record: &SyncRecord| {
        let mut value = record.as_value().clone();
        value["rev"]["n"] = json!(2);
        value["data"] = Value::Null;
        value["resources"] = json!({});
        SyncRecord::from_value(value)
    };
    let plain = SyncApplyOptions::default();
    to.apply_input(&with(vec![remove(&children[0])], None), &plain).unwrap();
    assert_eq!(to.snapshot().unwrap().resources, resources);
    to.apply_input(&with(vec![note.clone()], None), &plain).unwrap();
    assert_eq!(to.list(page).iter().filter(|a| a["subtype"] == subtype).count(), 1);
    let exported = to.export_resources();
    for (id, bytes) in &resources {
        assert_eq!(exported.get(id), Some(bytes));
    }
    // A later job's limit does not include visible resources already in the
    // PDF.
    to.apply_input(&with(vec![note.clone()], None), &limited).unwrap();
    // Visible records keep the same resource identity as waiting ones.
    // Neither the caller's buffer nor an older row can replace its bytes.
    let mut copy = to.snapshot().unwrap().resources;
    for bytes in copy.values_mut() {
        bytes.fill(0);
    }
    to.apply_input(&with(children.clone(), Some(&copy)), &plain).unwrap();
    assert_eq!(to.snapshot().unwrap().resources, resources);
    to.apply_input(&with(vec![remove(&children[1])], None), &plain).unwrap();
    assert!(to.snapshot().unwrap().resources.is_empty());
}

#[test]
fn two_stamp_replies_keep_their_shared_bytes_through_two_snapshots() {
    two_replies_keep_their_shared_bytes_through_two_snapshots("stamp");
}

#[test]
fn two_file_attachment_replies_keep_their_shared_bytes_through_two_snapshots() {
    two_replies_keep_their_shared_bytes_through_two_snapshots("file-attachment");
}

fn a_to_b_and_back_before_the_first_listener(older_first: bool) {
    let f = fixture();
    let page = &f.file.page;
    let mut late = f.copy("a-b-a-late", "late");
    let mut other = f.copy("a-b-a-other", "other");
    let other_sent = other.listen();
    let note = late.ref_at(page, &f.file.note);
    late.update(&note, json!({ "contents": "B" })).unwrap();
    late.update(&note, json!({ "contents": "note" })).unwrap();
    let theirs = other.ref_at(page, &f.file.note);
    other.update(&theirs, json!({ "contents": "B" })).unwrap();
    let first = other_sent.borrow()[0].clone();
    assert_eq!(rev_n(record_at(&first.records, &f.file.note)), Some(1));

    late.listen();
    let snapshot = late.snapshot().unwrap();
    // Restoring the original value still advances the revision.
    assert_eq!(
        record_at(&snapshot.records, &f.file.note).unwrap().data().unwrap()["contents"],
        "note"
    );
    assert_eq!(rev_n(record_at(&snapshot.records, &f.file.note)), Some(2));

    let older = if older_first {
        let older = late.apply_change(&first).unwrap();
        other.apply_snapshot(&snapshot).unwrap();
        older
    } else {
        other.apply_snapshot(&snapshot).unwrap();
        late.apply_change(&first).unwrap()
    };
    assert_eq!(older.superseded.len(), 1);
    expect_same(&mut [&mut late, &mut other], page, "a-b-a");
    assert_eq!(late.contents_at(page, &f.file.note), Some(json!("note")));
}

#[test]
fn a_to_b_and_back_before_the_first_listener_then_an_older_b_the_older_record_first() {
    a_to_b_and_back_before_the_first_listener(true);
}

#[test]
fn a_to_b_and_back_before_the_first_listener_then_an_older_b_the_snapshot_first() {
    a_to_b_and_back_before_the_first_listener(false);
}

#[test]
fn a_create_and_its_delete_before_the_first_listener_no_change_ever_names_the_key() {
    let f = fixture();
    let page = &f.file.page;
    let mut late = f.copy("create-delete", "late");
    let circle = late
        .create(page, json!({ "subtype": "circle", "rect": { "x": 200, "y": 200, "width": 30, "height": 30 } }))
        .unwrap();
    // A key this engine minted: no other device can make one like it.
    let key = late.key_text(&circle["annotation"]["ref"]);
    let decoded = decode(&key).to_value();
    assert_eq!(decoded["kind"], "named");
    assert_eq!(decoded["name"], circle["annotation"]["nm"]);
    late.delete(&circle["annotation"]["ref"]).unwrap();

    let sent = late.listen();
    let snapshot = late.snapshot().unwrap();
    // A snapshot includes the tombstone even when no handler saw the create.
    let tombstone = record_at(&snapshot.records, &key).unwrap();
    assert!(tombstone.data().is_none());
    assert_eq!(rev_n(Some(tombstone)), Some(2));

    let mut other = f.copy("create-delete-other", "other");
    other.apply_snapshot(&snapshot).unwrap();
    assert_eq!(other.shown_at(page, &key), None);
    expect_same(&mut [&mut late, &mut other], page, "after the snapshot");
    assert!(sent.borrow().is_empty());
}

#[test]
fn a_snapshot_taken_between_a_create_and_its_delete_the_delete_reaches_whoever_got_the_create() {
    let f = fixture();
    let page = &f.file.page;
    let mut late = f.copy("snapshot-between", "late");
    let mut other = f.copy("snapshot-between-other", "other");
    let circle = late
        .create(page, json!({ "subtype": "circle", "rect": { "x": 200, "y": 200, "width": 30, "height": 30 } }))
        .unwrap();
    let key = late.key_text(&circle["annotation"]["ref"]);
    let first = late.snapshot().unwrap();
    other.apply_snapshot(&first).unwrap();
    assert!(other.shown_at(page, &key).is_some());

    late.delete(&circle["annotation"]["ref"]).unwrap();
    let second = late.snapshot().unwrap();
    other.apply_snapshot(&second).unwrap();
    assert_eq!(other.shown_at(page, &key), None);
    // The older create, again, brings nothing back.
    let again = other.apply_snapshot(&first).unwrap();
    assert!(again.applied.is_empty());
    assert_eq!(other.shown_at(page, &key), None);
    expect_same(&mut [&mut late, &mut other], page, "after both snapshots");
}

// ── a file opened with a saved layer ────────────────────────────────────

/// The file's edits saved as a layer: a circle made there, and the note
/// given a new name.
fn saved_layer(f: &Fixture) -> Vec<u8> {
    let page = &f.file.page;
    let mut doc = f
        .engine
        .open("layer-maker", Source::Layer { base: &f.file.bytes, layer: None }, &as_user("maker"))
        .unwrap();
    doc.create(
        page,
        json!({ "subtype": "circle",
        "rect": { "x": 200, "y": 200, "width": 30, "height": 30 }, "nm": "layer-circle" }),
    )
    .unwrap();
    let note = doc.ref_at(page, &f.file.note);
    doc.update(&note, json!({ "nm": "renamed-note" })).unwrap();
    let layer = doc.download_layer();
    doc.close();
    layer
}

fn open_with_layer(f: &Fixture, label: &str, user: &str, layer: &[u8]) -> Doc {
    f.engine
        .open(label, Source::Layer { base: &f.file.bytes, layer: Some(layer) }, &as_user(user))
        .unwrap()
}

#[test]
fn the_keys_and_the_snapshot_start_from_the_file_and_its_layer_as_opened() {
    let f = fixture();
    let page = &f.file.page;
    let layer = saved_layer(&f);
    let mut a = open_with_layer(&f, "layer-a", "a", &layer);
    let mut b = open_with_layer(&f, "layer-b", "b", &layer);

    // Nothing differs from the file as opened: the layer is part of it.
    assert!(a.snapshot().unwrap().records.is_empty());
    let circle = a.ref_named(page, "layer-circle");
    let circle_key = a.key_text(&circle);
    let renamed = a.ref_named(page, "renamed-note");
    let note_key = a.key_text(&renamed);
    assert_eq!(
        decode(&circle_key).to_value(),
        json!({ "kind": "named", "page": page, "name": "layer-circle" })
    );
    assert_eq!(
        decode(&note_key).to_value(),
        json!({ "kind": "named", "page": page, "name": "renamed-note" })
    );
    assert_ne!(note_key, f.file.note);
    assert_eq!(b.annotations_by_key(page), a.annotations_by_key(page));

    // A write on one reaches the other by those keys.
    let a_sent = a.listen();
    b.listen();
    a.update(&circle, json!({ "contents": "from a" })).unwrap();
    a.update(&renamed, json!({ "contents": "from a" })).unwrap();
    for change in a_sent.borrow().iter() {
        b.apply_change(change).unwrap();
    }
    assert_eq!(b.contents_at(page, &circle_key), Some(json!("from a")));
    assert_eq!(b.contents_at(page, &note_key), Some(json!("from a")));
    expect_same(&mut [&mut a, &mut b], page, "after the writes");
}

#[test]
fn a_copy_opened_without_the_layer_refuses_the_records_of_a_copy_opened_with_it_and_the_other_way_round()
 {
    let f = fixture();
    let page = &f.file.page;
    let layer = saved_layer(&f);
    let mut layered = open_with_layer(&f, "with-layer", "layered", &layer);
    let mut plain = f.copy("without-layer", "plain");
    assert_eq!(plain.version(), layered.version());

    let from_layered = layered.listen();
    let from_plain = plain.listen();
    let renamed = layered.ref_named(page, "renamed-note");
    layered.update(&renamed, json!({ "contents": "from the layer" })).unwrap();
    let note = plain.ref_at(page, &f.file.note);
    plain.update(&note, json!({ "contents": "from the plain copy" })).unwrap();
    let hash = resource_id(&layer).trim_start_matches("sha256-").to_owned();
    let layered_change = from_layered.borrow()[0].clone();
    let plain_change = from_plain.borrow()[0].clone();
    let mut expected = layered.version();
    expected["layerSha256"] = json!(hash);
    assert_eq!(serde_json::to_value(&layered_change.base).unwrap(), expected);
    assert_eq!(serde_json::to_value(&plain_change.base).unwrap(), plain.version());
    assert_eq!(layered.snapshot().unwrap().base, layered_change.base);

    let other_version = |error: epdf_engine::error::EngineError| {
        assert_eq!(error.code, EngineErrorCode::Conflict);
        assert_eq!(error.details.unwrap()["reason"], "other-version");
    };
    other_version(plain.apply_change(&layered_change).unwrap_err());
    other_version(layered.apply_change(&plain_change).unwrap_err());
    let snapshot = layered.snapshot().unwrap();
    other_version(plain.apply_snapshot(&snapshot).unwrap_err());
    // Nothing was applied on either.
    assert_eq!(plain.contents_at(page, &f.file.note), Some(json!("from the plain copy")));
    let notes: Vec<Value> = plain
        .list(page)
        .into_iter()
        .filter(|a| a["subtype"] == "text" && a.get("reply").is_none_or(Value::is_null))
        .map(|a| a["nm"].clone())
        .collect();
    assert_eq!(notes, vec![json!("file-note")]);
}

#[test]
fn a_copy_opened_with_another_layer_refuses_them_too() {
    let f = fixture();
    let page = &f.file.page;
    let layer = saved_layer(&f);
    let mut layered = open_with_layer(&f, "one-layer", "one", &layer);
    // The same edits made again are another layer: its circle is another
    // object.
    let second = saved_layer(&f);
    let mut other = open_with_layer(&f, "other-layer", "other", &second);
    let sent = layered.listen();
    let circle = layered.ref_named(page, "layer-circle");
    layered.update(&circle, json!({ "contents": "from one layer" })).unwrap();
    let change = sent.borrow()[0].clone();
    assert_ne!(change.base.layer_sha256, other.snapshot().unwrap().base.layer_sha256);
    let error = other.apply_change(&change).unwrap_err();
    assert_eq!(error.code, EngineErrorCode::Conflict);
    assert_eq!(error.details.unwrap()["reason"], "other-version");
}

// ── a local write that meets an apply ───────────────────────────────────

fn a_new_reply_from_elsewhere_and_a_local_delete(delete_first: bool) {
    let f = fixture();
    let page = &f.file.page;
    let mut here = f.copy("new-reply-here", "here");
    let mut there = f.copy("new-reply-there", "there");
    let here_sent = here.listen();
    let there_sent = there.listen();
    let square = there.ref_at(page, &f.file.square);
    let reply = there
        .create(
            page,
            json!({ "subtype": "text", "rect": icon_rect(60.0, 60.0), "contents": "reply",
            "reply": { "to": square } }),
        )
        .unwrap();
    let reply_key = there.key_text(&reply["annotation"]["ref"]);
    let square = here.ref_at(page, &f.file.square);
    let change = there_sent.borrow()[0].clone();
    let result = if delete_first {
        here.delete(&square).unwrap();
        here.apply_change(&change).unwrap()
    } else {
        let result = here.apply_change(&change).unwrap();
        here.delete(&square).unwrap();
        result
    };
    // After the delete, the reply waits for what it answers; before it, the
    // reply is made and the delete takes it.
    assert_eq!(result.waiting.len(), usize::from(delete_first));
    assert_eq!(result.applied.len(), usize::from(!delete_first));
    assert_eq!(here.shown_at(page, &f.file.square), None);
    assert_eq!(here.shown_at(page, &reply_key), None);
    for change in here_sent.borrow().clone() {
        there.apply_change(&change).unwrap();
    }
    assert_eq!(there.shown_at(page, &reply_key), None);
    expect_same(&mut [&mut here, &mut there], page, "new reply");
}

#[test]
fn a_new_reply_from_elsewhere_and_a_local_delete_of_what_it_answers_the_delete_first() {
    a_new_reply_from_elsewhere_and_a_local_delete(true);
}

#[test]
fn a_new_reply_from_elsewhere_and_a_local_delete_of_what_it_answers_the_apply_first() {
    a_new_reply_from_elsewhere_and_a_local_delete(false);
}

fn a_change_to_a_reply_and_a_local_delete(delete_first: bool) {
    let f = fixture();
    let page = &f.file.page;
    let mut here = f.copy("changed-reply-here", "here");
    let mut there = f.copy("changed-reply-there", "there");
    let here_sent = here.listen();
    let there_sent = there.listen();
    let reply = there.ref_at(page, &f.file.reply);
    there.update(&reply, json!({ "contents": "changed there" })).unwrap();
    let note = here.ref_at(page, &f.file.note);
    let change = there_sent.borrow()[0].clone();
    let result = if delete_first {
        here.delete(&note).unwrap();
        here.apply_change(&change).unwrap()
    } else {
        let result = here.apply_change(&change).unwrap();
        here.delete(&note).unwrap();
        result
    };
    assert_eq!(result.waiting.len(), usize::from(delete_first));
    assert_eq!(result.applied.len(), usize::from(!delete_first));
    assert_eq!(here.shown_at(page, &f.file.note), None);
    assert_eq!(here.shown_at(page, &f.file.reply), None);
    for change in here_sent.borrow().clone() {
        there.apply_change(&change).unwrap();
    }
    assert_eq!(there.shown_at(page, &f.file.reply), None);
    expect_same(&mut [&mut here, &mut there], page, "changed reply");
}

#[test]
fn a_change_from_elsewhere_to_a_reply_and_a_local_delete_of_what_it_answers_the_delete_first() {
    a_change_to_a_reply_and_a_local_delete(true);
}

#[test]
fn a_change_from_elsewhere_to_a_reply_and_a_local_delete_of_what_it_answers_the_apply_first() {
    a_change_to_a_reply_and_a_local_delete(false);
}

// ── a stamp replaced right after its write ──────────────────────────────

/// Each resource a change names, with bytes whose hash is its id.
fn expect_bytes_for(change: &epdf_engine::sync::types::SyncChange) {
    for record in &change.records {
        for resource in record.resources().values().filter_map(Value::as_str) {
            let bytes =
                change.resources.get(resource).unwrap_or_else(|| panic!("the bytes of {resource}"));
            assert_eq!(resource_id(bytes), resource);
        }
    }
}

fn the_change_of_the_create_carries_the_first_drawing(replaced: bool) {
    let f = fixture();
    let page = &f.file.page;
    let red = make_png(8, 4, [255, 0, 0, 255]);
    let blue = make_png(8, 4, [0, 0, 255, 255]);
    let mut here = f.copy("stamp-here", "here");
    let mut there = f.copy("stamp-there", "there");
    let here_sent = here.listen();
    let range = here.call(json!({ "kind": "objectNumbers.reserve", "count": 1 })).unwrap();
    let object_number = range["range"]["first"].as_u64().unwrap();
    let reference = json!({ "kind": "objectNumber", "page": page, "objectNumber": object_number });
    here.create_with(
        page,
        json!({ "subtype": "stamp", "rect": { "x": 100, "y": 500, "width": 160, "height": 80 }, "name": "Approved" }),
        &[("appearance", &red)],
        Some(object_number),
    )
    .unwrap();
    if replaced {
        here.update_with(&reference, json!({}), &[("appearance", &blue)]).unwrap();
    } else {
        here.delete(&reference).unwrap();
    }
    assert_eq!(here_sent.borrow().len(), 2);
    let made = here_sent.borrow()[0].clone();
    let after = here_sent.borrow()[1].clone();
    expect_bytes_for(&made);
    expect_bytes_for(&after);
    let key = epdf_engine::sync::encode_sync_key(made.records[0].key().unwrap());

    // The create alone shows the first drawing elsewhere.
    there.apply_change(&made).unwrap();
    assert!(there.shown_at(page, &key).is_some());
    let first: Vec<Vec<u8>> = there.export_resources().into_values().collect();
    assert_eq!(first.len(), 1);
    assert_eq!(&first[0], made.resources.values().next().unwrap());

    there.apply_change(&after).unwrap();
    if replaced {
        let second: Vec<Vec<u8>> = there.export_resources().into_values().collect();
        assert_eq!(second.len(), 1);
        assert_ne!(second[0], first[0]);
    } else {
        assert_eq!(there.shown_at(page, &key), None);
    }
    expect_same(&mut [&mut here, &mut there], page, "stamp");
}

#[test]
fn the_change_of_the_create_carries_the_first_drawing_when_the_stamp_is_replaced_before_the_create_answers()
 {
    the_change_of_the_create_carries_the_first_drawing(true);
}

#[test]
fn the_change_of_the_create_carries_the_first_drawing_when_the_stamp_is_deleted_before_the_create_answers()
 {
    the_change_of_the_create_carries_the_first_drawing(false);
}
