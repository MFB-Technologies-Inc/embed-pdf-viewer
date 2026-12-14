//! `doc.sync` with no server, on real engines: devices that each set their
//! own `n` and receive one another's changes in any order, some of them
//! twice, end with the same annotations and the same records
//! (`packages/engine/main/test/sync-real-engines.test.ts`).
//!
//! A failing random run names its seed: `SYNC_REAL_SEED=<seed>` runs that
//! one again, `SYNC_REAL_RUNS=<count>` runs a batch of new ones.
//!
//! A handler that throws, upstream, is reported as an uncaught exception;
//! a Rust handler that panics is caught, its panic printed by the hook.

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::sync_network::*;
use epdf_engine::error::EngineErrorCode;
use epdf_engine::features::sync::client::{SyncApplyOptions, SyncChangeInput};
use epdf_engine::sync::encode_sync_key;
use epdf_engine::sync::types::{SyncChange, SyncSnapshot};
use serde_json::{Value, json};

const FIXED_SEEDS: [u32; 8] = [1, 2, 3, 4, 5, 6, 7, 8];

fn seeds_to_run() -> Vec<u32> {
    if let Ok(one) = std::env::var("SYNC_REAL_SEED") {
        return vec![one.parse().expect("a seed")];
    }
    let runs: usize =
        std::env::var("SYNC_REAL_RUNS").ok().and_then(|n| n.parse().ok()).unwrap_or(0);
    let mut seeds = FIXED_SEEDS.to_vec();
    let clock =
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
            as u32;
    let mut random = Random::new(clock);
    seeds.extend((0..runs).map(|_| (random.next() * 2f64.powi(31)) as u32));
    seeds
}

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
    fn open_copy(&self, user: &str, bytes: Option<&[u8]>) -> Doc {
        let bytes = bytes.unwrap_or(&self.file.bytes);
        Doc::opened(&self.engine, "sync-real", Source::Bytes(bytes), user, user)
    }

    fn network(&self, devices: usize) -> SyncNetwork {
        SyncNetwork::open(
            &self.engine,
            &self.file.bytes,
            &self.file.page,
            devices,
            Delivery::Trusted,
        )
    }
}

fn keys_of(change: Option<&SyncChange>) -> Vec<String> {
    change
        .map(|change| change.records.iter().map(|r| encode_sync_key(r.key().unwrap())).collect())
        .unwrap_or_default()
}

/// `toMatchObject`, a number by its value.
fn assert_matches(actual: &Value, expected: &Value, label: &str) {
    match (actual, expected) {
        (Value::Object(actual), Value::Object(expected)) => {
            for (field, value) in expected {
                assert_matches(
                    actual.get(field).unwrap_or(&Value::Null),
                    value,
                    &format!("{label}.{field}"),
                );
            }
        }
        _ => assert_semantic_eq(actual, expected, label),
    }
}

fn shown_matches(doc: &mut Doc, page: &Value, key: &str, expected: Value) {
    let shown = doc.shown_at(page, key).unwrap_or_else(|| panic!("nothing shows under {key}"));
    assert_matches(&shown, &expected, key);
}

fn op_id(result: &Value) -> String {
    result["meta"]["opId"].as_str().expect("an op id").to_owned()
}

fn left_alone(result: &Value) {
    let items = result["items"].as_array().expect("items");
    assert_eq!(items.len(), 1, "{result}");
    assert_eq!(items[0]["type"], "skipped", "{result}");
    assert_eq!(items[0]["op"], "annotations.restore", "{result}");
}

fn restored(result: &Value) {
    let items = result["items"].as_array().expect("items");
    assert_eq!(items.len(), 1, "{result}");
    assert_eq!(items[0]["type"], "annotations.restore", "{result}");
}

fn square_at(x: f64, y: f64) -> Value {
    json!({ "subtype": "square", "rect": { "x": x, "y": y, "width": 40, "height": 40 } })
}

/// What a device's file holds, as an incremental save writes it, the second
/// half of its `/ID` left out.
fn bytes_of(doc: &mut Doc) -> String {
    let bytes = doc.download();
    let text: String = bytes.iter().map(|&b| b as char).collect();
    let id = regex::Regex::new(r"(/ID\s*\[\s*<[0-9A-Fa-f]*>\s*)<[0-9A-Fa-f]*>").unwrap();
    id.replace_all(&text, "${1}<>").into_owned()
}

fn popup_for(note: &Value) -> Value {
    json!({ "subtype": "popup", "rect": { "x": 300, "y": 300, "width": 120, "height": 60 }, "parent": note })
}

// ── doc.sync: the table from open ───────────────────────────────────────

#[test]
fn each_annotations_key_is_its_name_where_the_name_is_its_own_on_its_page_else_its_place_in_the_file()
 {
    let f = fixture();
    let page = f.file.page["objectNumber"].clone();
    let mut doc = f.open_copy("user", None);
    assert_eq!(f.file.note, format!("named:{page}:file-note"));
    assert_eq!(f.file.reply, format!("named:{page}:file-reply"));
    assert!(f.file.square.starts_with("base:"));
    assert!(f.file.note_popup.starts_with("base:"));
    for key in [&f.file.note, &f.file.note_popup, &f.file.reply, &f.file.square] {
        let reference = doc.ref_of(&decode(key)).unwrap().expect("a ref");
        assert_eq!(&doc.key_text(&reference), key);
    }
}

#[test]
fn a_new_name_keeps_the_key_and_the_record_carries_the_name() {
    let f = fixture();
    let note = f.file.note.clone();
    let mut net = f.network(2);
    let (_, changes) = net.edit(0, |doc, page| {
        let reference = doc.ref_at(page, &note);
        doc.update(&reference, json!({ "nm": "renamed" })).unwrap()
    });
    assert_eq!(keys_of(changes.first()), vec![note.clone()]);
    assert_eq!(changes[0].records[0].data().unwrap()["nm"], "renamed");
    let page = f.file.page.clone();
    let reference = net.devices[0].ref_at(&page, &note);
    assert_eq!(net.devices[0].key_text(&reference), note);
    net.deliver_all(&mut Random::new(1), 0.0);
    net.expect_converged("");
}

// ── doc.sync: onChange ──────────────────────────────────────────────────

#[test]
fn each_local_writes_records_once_its_events_are_published_stop_ends_them() {
    let f = fixture();
    let page = f.file.page.clone();
    let mut doc = f.open_copy("user", None);
    let seen: Rc<RefCell<Vec<String>>> = Rc::default();
    let changes: Rc<RefCell<Vec<SyncChange>>> = Rc::default();
    let (heard, into) = (seen.clone(), changes.clone());
    let id = doc
        .on_change(Box::new(move |change| {
            heard.borrow_mut().push("change".into());
            into.borrow_mut().push(change.clone());
        }))
        .unwrap();
    // The events reach the document's listeners as the call publishes
    // them: before the change.
    let events_before = doc.events.borrow().len();
    let made = doc.create(&page, square_at(200.0, 200.0)).unwrap();
    let published: Vec<String> = doc.events.borrow()[events_before..]
        .iter()
        .filter(|event| event.get("origin").is_some())
        .map(|event| format!("event:{}", event["type"].as_str().unwrap()))
        .collect();
    assert_eq!(published, vec!["event:annotations.created"]);
    assert_eq!(*seen.borrow(), vec!["change"]);
    let change = changes.borrow()[0].clone();
    assert!(!change.op_id.is_empty());
    assert_eq!(serde_json::to_value(&change.base).unwrap(), doc.version());
    assert_eq!(keys_of(Some(&change)), vec![doc.key_text(&made["annotation"]["ref"])]);
    assert_eq!(change.records[0].rev().unwrap().n, 1.0);

    doc.sync.off(id);
    doc.update(&made["annotation"]["ref"], json!({ "contents": "after stop" })).unwrap();
    assert_eq!(changes.borrow().len(), 1);
}

#[test]
fn a_handler_that_fails_is_reported_the_write_stands_and_the_other_handlers_get_the_change() {
    let f = fixture();
    let page = f.file.page.clone();
    let mut doc = f.open_copy("user", None);
    doc.on_change(Box::new(|_| panic!("handler failed"))).unwrap();
    doc.on_change(Box::new(|_| panic!("another handler failed"))).unwrap();
    let got: Rc<RefCell<Vec<SyncChange>>> = Rc::default();
    let into = got.clone();
    doc.on_change(Box::new(move |change| into.borrow_mut().push(change.clone()))).unwrap();
    let made = doc.create(&page, square_at(200.0, 200.0)).unwrap();
    assert_eq!(got.borrow().len(), 1);
    let key = doc_key(&mut doc, &made);
    assert!(doc.shown_at(&page, &key).is_some());
}

fn doc_key(doc: &mut Doc, made: &Value) -> String {
    doc.key_text(&made["annotation"]["ref"])
}

#[test]
fn a_write_sync_has_nothing_to_send_for_sends_nothing() {
    let f = fixture();
    let mut doc = f.open_copy("user", None);
    let changes = doc.listen();
    doc.call(json!({ "kind": "metadata.update", "patch": { "title": "Not an annotation" } }))
        .unwrap();
    assert!(changes.borrow().is_empty());
}

// ── doc.sync: apply ─────────────────────────────────────────────────────

#[test]
fn applied_records_fire_the_usual_events_as_the_writers_session_and_keep_no_undo() {
    let f = fixture();
    let page = f.file.page.clone();
    let mut net = f.network(2);
    let (_, changes) = net.edit(0, |doc, page| doc.create(page, square_at(200.0, 200.0)).unwrap());
    let change = changes[0].clone();
    let before = net.devices[1].events.borrow().len();
    net.deliver_all(&mut Random::new(1), 0.0);
    let created: Vec<Value> = net.devices[1].events.borrow()[before..]
        .iter()
        .filter(|event| event["type"] == "annotations.created")
        .cloned()
        .collect();
    assert_eq!(created.len(), 1);
    assert_matches(
        &created[0]["origin"],
        &json!({ "kind": "remote", "sessionId": change.records[0].rev().unwrap().session,
            "serverSequence": null, "transaction": { "id": change.op_id, "index": 0, "count": 1 } }),
        "origin",
    );
    // The records are a's: b has no undo of them.
    assert!(net.devices[1].undo(&change.op_id).is_err());

    // An origin the app gives names who made them.
    let key = keys_of(Some(&change))[0].clone();
    let (_, update) = net.edit(0, |doc, page| {
        let reference = doc.ref_at(page, &key);
        doc.update(&reference, json!({ "contents": "moved on" })).unwrap()
    });
    let before = net.devices[1].events.borrow().len();
    let options = SyncApplyOptions {
        origin: Some(
            json!({ "sessionId": "server-session", "at": "2026-12-07T10:00:00.000Z", "serverSequence": 7 }),
        ),
        ..SyncApplyOptions::default()
    };
    net.devices[1].apply_input(&SyncChangeInput::Change(update[0].clone()), &options).unwrap();
    let events = net.devices[1].events.borrow()[before..].to_vec();
    let updated =
        events.iter().find(|event| event["type"] == "annotations.updated").expect("an update");
    assert_matches(
        &updated["origin"],
        &json!({ "kind": "remote", "sessionId": "server-session", "at": "2026-12-07T10:00:00.000Z", "serverSequence": 7 }),
        "origin",
    );
    let _ = page;
}

#[test]
fn a_change_that_names_bytes_it_does_not_carry_is_refused_before_anything_runs() {
    let f = fixture();
    let page = f.file.page.clone();
    let mut doc = f.open_copy("user", None);
    let mut source = f.open_copy("user", None);
    source
        .create_with(
            &page,
            json!({ "subtype": "stamp", "rect": { "x": 100, "y": 500, "width": 160, "height": 80 }, "name": "Approved" }),
            &[("appearance", &tiny_png())],
            None,
        )
        .unwrap();
    let saved = source.snapshot().unwrap();
    let refused =
        doc.apply_snapshot(&SyncSnapshot { resources: Default::default(), ..saved }).unwrap_err();
    assert_eq!(refused.code, EngineErrorCode::InvalidArg);
    assert_eq!(refused.details.unwrap()["field"], "resources");
}

/// `saved` with its circle's data one no write can make.
fn broken_circle(saved: &SyncSnapshot) -> SyncSnapshot {
    let records = saved
        .records
        .iter()
        .map(|record| match record.data() {
            Some(data) if data["subtype"] == "circle" => {
                let mut data = data.clone();
                // `Number.NaN` has no JSON form: a height that is no number.
                data.insert("rect".into(), json!({ "x": 0, "y": 0, "width": -5, "height": null }));
                record.with("data", Value::Object(data))
            }
            _ => record.clone(),
        })
        .collect();
    SyncSnapshot { records, ..saved.clone() }
}

#[test]
fn an_apply_that_fails_after_a_delete_leaves_the_key_shown_a_later_change_of_it_is_in_the_snapshot()
{
    let f = fixture();
    let page = f.file.page.clone();
    let square = f.file.square.clone();
    let mut doc = f.open_copy("user", None);
    let mut source = f.open_copy("user", None);
    let reference = source.ref_at(&page, &square);
    source.delete(&reference).unwrap();
    source.create(&page, json!({ "subtype": "circle", "rect": { "x": 300, "y": 200, "width": 40, "height": 40 } })).unwrap();
    let saved = source.snapshot().unwrap();
    // The delete comes first; the circle after it is not one any write can make.
    let kinds: Vec<Value> = saved
        .records
        .iter()
        .map(|r| r.data().map_or(Value::Null, |d| d["subtype"].clone()))
        .collect();
    assert_eq!(kinds, vec![Value::Null, json!("circle")]);
    assert!(doc.apply_snapshot(&broken_circle(&saved)).is_err());
    assert!(doc.shown_at(&page, &square).is_some());
    // The square is back with the dropped job, and its key with it.
    let reference = doc.ref_at(&page, &square);
    doc.update(&reference, json!({ "contents": "after" })).unwrap();
    let rows: Vec<Value> = doc
        .snapshot()
        .unwrap()
        .records
        .iter()
        .map(|r| {
            json!([
                encode_sync_key(r.key().unwrap()),
                r.data().map_or(Value::Null, |d| d["contents"].clone())
            ])
        })
        .collect();
    assert_eq!(rows, vec![json!([square, "after"])]);
}

#[test]
fn an_apply_that_fails_partway_leaves_the_document_and_its_records_as_they_were() {
    let f = fixture();
    let page = f.file.page.clone();
    let mut doc = f.open_copy("user", None);
    let mut source = f.open_copy("user", None);
    source.create(&page, square_at(200.0, 200.0)).unwrap();
    source.create(&page, json!({ "subtype": "circle", "rect": { "x": 300, "y": 200, "width": 40, "height": 40 } })).unwrap();
    let saved = source.snapshot().unwrap();
    let shown = doc.annotations_by_key(&page);
    let before = sorted_snapshot(&doc.snapshot().unwrap());
    assert!(doc.apply_snapshot(&broken_circle(&saved)).is_err());
    assert_eq!(doc.annotations_by_key(&page), shown);
    assert_eq!(sorted_snapshot(&doc.snapshot().unwrap()), before);
    // And the same rows, whole, apply as they would have.
    doc.apply_snapshot(&saved).unwrap();
    assert_eq!(doc.annotations_by_key(&page), source.annotations_by_key(&page));
}

// ── doc.sync with no server, on real engines ────────────────────────────

#[test]
fn a_mixed_batch_keeps_one_final_value_per_key_through_undo_and_redo_on_each_rotation() {
    for rotation in [0u32, 90, 180, 270] {
        let engine = Engine::default();
        let file = sync_file_turned(&engine, rotation);
        let mut net = SyncNetwork::open(&engine, &file.bytes, &file.page, 2, Delivery::Trusted);
        let mut random = Random::new(rotation);
        let page = file.page.clone();
        let square = net.devices[0].ref_at(&page, &file.square);
        let reply = net.devices[0].ref_at(&page, &file.reply);
        let before = net.devices[0].annotations_by_key(&page);
        let (batch, changes) =
            net.edit(0, |doc, page| mixed_batch(doc, page, &square, &reply, "final").unwrap());
        assert_eq!(changes.len(), 1, "{rotation}");
        let records = &changes[0].records;
        assert_eq!(records.len(), 3, "{rotation}");
        let at =
            |key: &str| records.iter().find(|r| encode_sync_key(r.key().unwrap()) == key).unwrap();
        assert_eq!(at(&file.square).rev().unwrap().n, 1.0);
        assert_eq!(at(&file.square).data().unwrap()["contents"], "final");
        assert!(at(&file.reply).data().is_none());
        assert!(
            records.iter().any(|r| r.data().is_some_and(|d| d["contents"] == "created in batch"))
        );
        let after = net.devices[0].annotations_by_key(&page);
        net.deliver_all(&mut random, 0.25);
        net.expect_converged(&format!("{rotation}:"));
        let (undo, _) = net.edit(0, |doc, _| doc.undo(&op_id(&batch)).unwrap());
        net.deliver_all(&mut random, 0.25);
        assert_eq!(net.devices[0].annotations_by_key(&page), before, "{rotation}");
        net.expect_converged(&format!("{rotation}, undone:"));
        net.edit(0, |doc, _| doc.undo(&op_id(&undo)).unwrap());
        net.deliver_all(&mut random, 0.25);
        assert_eq!(net.devices[0].annotations_by_key(&page), after, "{rotation}");
        net.expect_converged(&format!("{rotation}, redone:"));
    }
}

#[test]
fn ends_every_device_the_same_after_random_edits_delivered_in_any_order_some_twice() {
    let engine = Engine::default();
    let files: Vec<SyncFile> =
        [0, 90, 180, 270].into_iter().map(|r| sync_file_turned(&engine, r)).collect();
    for seed in seeds_to_run() {
        let mut random = Random::new(seed);
        let file = &files[seed as usize % files.len()];
        let page = file.page.clone();
        let count = 2 + random.int(3);
        let mut net = SyncNetwork::open(&engine, &file.bytes, &page, count, Delivery::Trusted);
        let mut undoable: Vec<Vec<String>> = vec![Vec::new(); count];
        let edits = 20 + random.int(20);
        let boundary = random.int(edits);
        let mut reopened =
            Doc::opened(&engine, "sync-real-snapshot", Source::Bytes(&file.bytes), "user", "user");
        let observed = random.int(count);
        let delivered: Rc<RefCell<Vec<SyncChange>>> = Rc::default();
        for step in 0..edits {
            let index = random.int(count);
            net.edit(index, |doc, page| random_edit(doc, page, &mut random, &mut undoable[index]));
            if step == boundary {
                let snapshot = net.devices[observed].snapshot().unwrap();
                reopened.apply_snapshot(&snapshot).unwrap();
                reopened.expect_visible_records(&page);
                // Messages still queued for this device and all later local
                // changes also reach its reopened copy, in a different order.
                delivered.borrow_mut().extend(
                    net.pending
                        .borrow()
                        .iter()
                        .filter(|m| m.to == observed)
                        .map(|m| m.change.clone()),
                );
                for device in &mut net.devices {
                    let into = delivered.clone();
                    device
                        .on_change(Box::new(move |change| into.borrow_mut().push(change.clone())))
                        .unwrap();
                }
            }
            while !net.pending.borrow().is_empty() && random.chance(0.5) {
                let at = random.int(net.pending.borrow().len());
                let again = random.chance(0.25);
                net.deliver(at, again).unwrap_or_else(|e| panic!("seed {seed}: {e:?}"));
            }
        }
        net.deliver_all(&mut random, 0.25);
        net.expect_converged(&format!("seed {seed}:"));
        let delivered: Vec<SyncChange> = delivered.borrow().iter().rev().cloned().collect();
        for change in delivered {
            reopened.apply_change(&change).unwrap_or_else(|e| panic!("seed {seed}: {e:?}"));
            reopened.expect_visible_records(&page);
        }
        let live = &mut net.devices[observed];
        let saved = live.snapshot().unwrap();
        let restored = reopened.snapshot().unwrap();
        assert_semantic_eq(
            &sorted_snapshot(&restored),
            &sorted_snapshot(&saved),
            &format!("seed {seed}"),
        );
        assert_eq!(restored.resources, saved.resources, "seed {seed}");
        let (live_shown, reopened_shown) =
            (live.annotations_by_key(&page), reopened.annotations_by_key(&page));
        assert_semantic_eq(
            &serde_json::to_value(&reopened_shown).unwrap(),
            &serde_json::to_value(&live_shown).unwrap(),
            &format!("seed {seed}"),
        );
    }
}

#[test]
fn two_devices_change_one_annotation_the_later_revision_stands_on_both() {
    let f = fixture();
    let page = f.file.page.clone();
    let note = f.file.note.clone();
    let mut net = f.network(2);
    for (index, contents) in [(0, "from a"), (1, "from b")] {
        net.edit(index, |doc, page| {
            let reference = doc.ref_at(page, &note);
            doc.update(&reference, json!({ "contents": contents })).unwrap()
        });
    }
    let sessions: Vec<String> = net
        .sent
        .iter()
        .map(|sent| sent.borrow()[0].records[0].rev().unwrap().session.clone())
        .collect();
    net.deliver_all(&mut Random::new(1), 0.0);
    net.expect_converged("");
    // Both wrote n = 1: the greater session stands.
    let later = if sessions[0] > sessions[1] { "from a" } else { "from b" };
    assert_eq!(net.devices[0].shown_at(&page, &note).unwrap()["contents"], later);
}

#[test]
fn an_edit_against_a_delete_whichever_is_later_stands_on_every_device_in_either_order() {
    let f = fixture();
    let page = f.file.page.clone();
    let square = f.file.square.clone();
    for seed in [1, 2, 3, 4] {
        let mut net = f.network(3);
        net.edit(0, |doc, page| {
            let reference = doc.ref_at(page, &square);
            doc.update(&reference, json!({ "contents": "edited" })).unwrap()
        });
        net.edit(1, |doc, page| {
            let reference = doc.ref_at(page, &square);
            doc.delete(&reference).unwrap()
        });
        let edit = net.sent[0].borrow()[0].records[0].rev().unwrap().session.clone();
        let remove = net.sent[1].borrow()[0].records[0].rev().unwrap().session.clone();
        net.deliver_all(&mut Random::new(seed), 0.3);
        net.expect_converged(&format!("seed {seed}:"));
        let shown = net.devices[0].shown_at(&page, &square);
        let contents = shown.map_or(Value::Null, |shown| shown["contents"].clone());
        assert_eq!(
            contents,
            if edit > remove { json!("edited") } else { Value::Null },
            "seed {seed}"
        );
    }
}

#[test]
fn a_reply_that_arrives_before_its_comment_waits_for_it_then_shows() {
    let f = fixture();
    let page = f.file.page.clone();
    let mut net = f.network(2);
    let (comment, comment_changes) = net.edit(0, |doc, page| {
        doc.create(
            page,
            json!({ "subtype": "text", "rect": icon_rect(100.0, 100.0), "contents": "comment" }),
        )
        .unwrap()
    });
    let (_, reply_changes) = net.edit(0, |doc, page| {
        doc.create(
            page,
            json!({ "subtype": "text", "rect": icon_rect(100.0, 100.0), "contents": "reply",
            "reply": { "to": comment["annotation"]["ref"] } }),
        )
        .unwrap()
    });
    let reply_keys = keys_of(reply_changes.first());
    let comment_keys = keys_of(comment_changes.first());
    let pending = net.take_pending();
    let early = net.deliver_message(&pending[1]).unwrap();
    let waiting: Vec<String> =
        early.waiting.iter().map(|r| encode_sync_key(r.key().unwrap())).collect();
    assert_eq!(waiting, reply_keys);
    assert!(net.devices[1].shown_at(&page, &reply_keys[0]).is_none());
    // Waiting records are in the snapshot.
    let in_snapshot: Vec<String> = net.devices[1]
        .snapshot()
        .unwrap()
        .records
        .iter()
        .map(|r| encode_sync_key(r.key().unwrap()))
        .collect();
    assert_eq!(in_snapshot, reply_keys);
    let late = net.deliver_message(&pending[0]).unwrap();
    let applied: Vec<String> =
        late.applied.iter().map(|r| encode_sync_key(r.key().unwrap())).collect();
    assert_eq!(applied, comment_keys);
    shown_matches(
        &mut net.devices[1],
        &page,
        &reply_keys[0],
        json!({ "contents": "reply", "reply": { "to": { "key": comment_keys[0] } } }),
    );
    net.expect_converged("");
}

#[test]
fn a_reply_against_a_delete_of_its_comment_waits_on_every_device_and_an_undo_of_the_delete_brings_both_back()
 {
    let f = fixture();
    let page = f.file.page.clone();
    let (note, reply, note_popup) =
        (f.file.note.clone(), f.file.reply.clone(), f.file.note_popup.clone());
    for seed in [1u32, 2, 3] {
        let mut net = f.network(3);
        let (removed, _) = net.edit(0, |doc, page| {
            let reference = doc.ref_at(page, &note);
            doc.delete(&reference).unwrap()
        });
        let (_, late) = net.edit(1, |doc, page| {
            let parent = doc.ref_at(page, &note);
            doc.create(page, json!({ "subtype": "text", "rect": icon_rect(300.0, 300.0), "contents": "late reply",
                "reply": { "to": parent } }))
            .unwrap()
        });
        let reply_key = keys_of(late.first())[0].clone();
        net.deliver_all(&mut Random::new(seed), 0.3);
        net.expect_converged(&format!("seed {seed}, deleted:"));
        for device in &mut net.devices {
            assert!(device.shown_at(&page, &note).is_none());
            assert!(device.shown_at(&page, &reply_key).is_none());
        }
        net.edit(0, |doc, _| doc.undo(&op_id(&removed)).unwrap());
        net.deliver_all(&mut Random::new(seed + 10), 0.3);
        net.expect_converged(&format!("seed {seed}, undone:"));
        for device in &mut net.devices {
            shown_matches(device, &page, &note, json!({ "contents": "note" }));
            shown_matches(device, &page, &reply, json!({ "contents": "reply" }));
            shown_matches(device, &page, &note_popup, json!({ "parent": { "key": note } }));
            shown_matches(
                device,
                &page,
                &reply_key,
                json!({ "contents": "late reply", "reply": { "to": { "key": note } } }),
            );
        }
    }
}

#[test]
fn popup_creation_with_trusted_and_checked_delivery() {
    let f = fixture();
    let page = f.file.page.clone();
    for mode in [Delivery::Trusted, Delivery::Checked] {
        for (before, requested) in
            [(false, Some(true)), (true, Some(false)), (false, Some(false)), (true, None)]
        {
            let label = format!("{mode:?}, note open {before}, popup open {requested:?}");
            let mut net = SyncNetwork::open(&f.engine, &f.file.bytes, &page, 2, mode);
            let (_, notes) = net.edit(0, |doc, page| {
                doc.create(
                    page,
                    json!({ "subtype": "text", "rect": icon_rect(100.0, 100.0), "open": before }),
                )
                .unwrap()
            });
            let note = keys_of(notes.first())[0].clone();
            net.deliver_all(&mut Random::new(1), 0.0);
            let (_, changes) = net.edit(1, |doc, page| {
                let parent = doc.ref_at(page, &note);
                let mut draft = json!({ "subtype": "popup", "rect": { "x": 200, "y": 200, "width": 120, "height": 60 },
                    "parent": parent });
                if let Some(requested) = requested {
                    draft["open"] = json!(requested);
                }
                doc.create(page, draft).unwrap()
            });
            let popup = keys_of(changes.first())[0].clone();
            let open = requested.unwrap_or(before);
            let expected = if open == before {
                vec![popup.clone()]
            } else {
                vec![popup.clone(), note.clone()]
            };
            assert_eq!(keys_of(changes.first()), expected, "{label}");
            assert!(changes[0].records[0].data().unwrap().get("open").is_none(), "{label}");
            net.deliver_all(&mut Random::new(2), 0.0);
            net.expect_converged(&label);
            for device in &mut net.devices {
                let modified_by = if open == before { "user-0" } else { "user-1" };
                shown_matches(
                    device,
                    &page,
                    &note,
                    json!({ "open": open, "userId": "user-0", "modifiedBy": modified_by }),
                );
                shown_matches(device, &page, &popup, json!({ "open": open }));
            }
        }
    }
}

#[test]
fn opening_a_popup_attributes_its_note_to_the_opener_and_undo_restores_the_exact_attribution() {
    let f = fixture();
    let page = f.file.page.clone();
    let (note, note_popup) = (f.file.note.clone(), f.file.note_popup.clone());
    let mut net = f.network(2);
    let before = net.devices[0].shown_at(&page, &note);
    let (result, _) = net.edit(0, |doc, page| {
        let reference = doc.ref_at(page, &note_popup);
        doc.update(&reference, json!({ "open": true })).unwrap()
    });
    net.deliver_all(&mut Random::new(5), 0.0);
    net.expect_converged("");
    shown_matches(
        &mut net.devices[0],
        &page,
        &note,
        json!({ "modifiedBy": "user-0", "open": true }),
    );
    net.edit(0, |doc, _| doc.undo(&op_id(&result)).unwrap());
    net.deliver_all(&mut Random::new(8), 0.0);
    net.expect_converged("");
    assert_eq!(net.devices[0].shown_at(&page, &note), before);
}

#[test]
fn a_note_opened_while_its_popup_is_moved_keeps_both_the_flag_is_in_the_notes_record_only() {
    let f = fixture();
    let page = f.file.page.clone();
    let (note, note_popup) = (f.file.note.clone(), f.file.note_popup.clone());
    for seed in [1u32, 2] {
        let mut net = f.network(2);
        net.edit(0, |doc, page| {
            let reference = doc.ref_at(page, &note);
            doc.update(&reference, json!({ "open": true })).unwrap()
        });
        net.edit(1, |doc, page| {
            let reference = doc.ref_at(page, &note_popup);
            doc.update(
                &reference,
                json!({ "rect": { "x": 400, "y": 400, "width": 150, "height": 80 } }),
            )
            .unwrap()
        });
        net.deliver_all(&mut Random::new(seed), 0.0);
        net.expect_converged(&format!("seed {seed}:"));
        shown_matches(&mut net.devices[0], &page, &note, json!({ "open": true }));
        shown_matches(
            &mut net.devices[0],
            &page,
            &note_popup,
            json!({ "open": true, "rect": { "x": 400, "y": 400, "width": 150, "height": 80 } }),
        );
    }
}

#[test]
fn a_removed_name_keeps_its_key_the_record_has_no_name_and_every_device_finds_the_annotation_by_its_key()
 {
    let f = fixture();
    let page = f.file.page.clone();
    let note = f.file.note.clone();
    let mut net = f.network(2);
    let (_, changes) = net.edit(0, |doc, page| {
        let reference = doc.ref_at(page, &note);
        doc.update(&reference, json!({ "nm": null })).unwrap()
    });
    assert_eq!(changes[0].records[0].data().unwrap()["nm"], Value::Null);
    net.deliver_all(&mut Random::new(1), 0.0);
    net.expect_converged("");
    shown_matches(&mut net.devices[1], &page, &note, json!({ "nm": null, "contents": "note" }));
    // A later change still finds it.
    net.edit(1, |doc, page| {
        let reference = doc.ref_at(page, &note);
        doc.update(&reference, json!({ "contents": "still here" })).unwrap()
    });
    net.deliver_all(&mut Random::new(2), 0.0);
    net.expect_converged("");
    shown_matches(
        &mut net.devices[0],
        &page,
        &note,
        json!({ "nm": null, "contents": "still here" }),
    );
}

#[test]
fn a_name_changed_while_a_reply_to_the_annotation_is_made_elsewhere_the_reply_shows_on_every_device_in_either_order()
 {
    let f = fixture();
    let page = f.file.page.clone();
    let note = f.file.note.clone();
    for seed in [1u32, 2, 3] {
        let mut net = f.network(2);
        net.edit(0, |doc, page| {
            let reference = doc.ref_at(page, &note);
            doc.update(&reference, json!({ "nm": "new-name" })).unwrap()
        });
        let (_, reply) = net.edit(1, |doc, page| {
            let parent = doc.ref_at(page, &note);
            doc.create(page, json!({ "subtype": "text", "rect": icon_rect(300.0, 300.0), "contents": "another reply",
                "reply": { "to": parent } }))
            .unwrap()
        });
        let reply_key = keys_of(reply.first())[0].clone();
        net.deliver_all(&mut Random::new(seed), 0.3);
        net.expect_converged(&format!("seed {seed}:"));
        for device in &mut net.devices {
            shown_matches(device, &page, &reply_key, json!({ "reply": { "to": { "key": note } } }));
            shown_matches(device, &page, &note, json!({ "nm": "new-name" }));
        }
    }
}

#[test]
fn two_devices_that_give_two_annotations_one_name_both_keep_it_each_under_its_own_key() {
    let f = fixture();
    let page = f.file.page.clone();
    let square = f.file.square.clone();
    let mut net = f.network(2);
    net.edit(0, |doc, page| {
        let reference = doc.ref_at(page, &square);
        doc.update(&reference, json!({ "nm": "shared" })).unwrap()
    });
    let (_, created) = net.edit(1, |doc, page| {
        doc.create(page, json!({ "subtype": "circle", "rect": { "x": 300, "y": 100, "width": 40, "height": 40 }, "nm": "shared" }))
            .unwrap()
    });
    // A create with a name the app picked gets a key the engine minted.
    let circle = keys_of(created.first())[0].clone();
    assert_ne!(circle, format!("named:{}:shared", page["objectNumber"]));
    net.deliver_all(&mut Random::new(1), 0.3);
    net.expect_converged("");
    for device in &mut net.devices {
        shown_matches(device, &page, &square, json!({ "nm": "shared" }));
        shown_matches(device, &page, &circle, json!({ "nm": "shared", "subtype": "circle" }));
    }
}

#[test]
fn every_kind_a_create_makes_reaches_another_device_as_it_is_its_file_and_its_drawing_included() {
    let f = fixture();
    let mut net = f.network(2);
    for (data, resources) in creatables() {
        net.edit(0, |doc, page| {
            let resources: Vec<(&str, &[u8])> =
                resources.iter().map(|(role, bytes)| (*role, bytes.as_slice())).collect();
            doc.create_with(page, data.clone(), &resources, None).unwrap()
        });
    }
    net.deliver_all(&mut Random::new(1), 0.2);
    net.expect_converged("");
    let theirs = net.devices[1].export_resources();
    assert!(theirs.len() > 1);
    assert_eq!(theirs, net.devices[0].export_resources());
}

#[test]
fn a_create_with_a_name_the_engine_minted_is_keyed_by_it() {
    let f = fixture();
    let page = f.file.page.clone();
    let mut net = f.network(2);
    let (result, changes) =
        net.edit(0, |doc, page| doc.create(page, square_at(300.0, 100.0)).unwrap());
    let nm = result["annotation"]["nm"].as_str().unwrap();
    assert_eq!(keys_of(changes.first()), vec![format!("named:{}:{nm}", page["objectNumber"])]);
    net.deliver_all(&mut Random::new(1), 0.0);
    net.expect_converged("");
}

// A step that would put an annotation back is left alone when sync made
// that annotation again since, as another object: it is back already, in
// the later state another device gave it.

/// Deliver to device 1 each change device 0 sent, in order.
fn deliver_sent_to_one(net: &mut SyncNetwork) {
    let sent = net.sent[0].borrow().clone();
    for change in sent {
        let at = net
            .pending
            .borrow()
            .iter()
            .position(|m| m.to == 1 && m.change.op_id == change.op_id)
            .expect("a waiting message");
        net.deliver(at, false).unwrap();
    }
}

#[test]
fn an_undo_of_a_delete_that_sync_made_again_since_is_left_alone_one_annotation_per_key() {
    let f = fixture();
    let page = f.file.page.clone();
    let square = f.file.square.clone();
    let mut net = f.network(2);
    // 1. Ben deletes the file's square: his record, n = 1, says deleted.
    let (removed, _) = net.edit(1, |doc, page| {
        let reference = doc.ref_at(page, &square);
        doc.delete(&reference).unwrap()
    });
    let count_after_delete = net.devices[1].list(&page).len();
    // 2. Ann, who has not seen the delete, moves it twice: n = 1, then n = 2.
    for x in [300, 320] {
        net.edit(0, |doc, page| {
            let reference = doc.ref_at(page, &square);
            doc.update(
                &reference,
                json!({ "rect": { "x": x, "y": 300, "width": 80, "height": 40 } }),
            )
            .unwrap()
        });
    }
    // 3. Ben gets Ann's moves: n = 2 stands over his delete, and sync makes
    //    the square again, as a new object.
    deliver_sent_to_one(&mut net);
    shown_matches(&mut net.devices[1], &page, &square, json!({ "rect": { "x": 320 } }));
    let made_again = net.devices[1].ref_at(&page, &square);
    // 4. Ben undoes his delete: the step is left alone, and sends nothing.
    let sent_before = net.sent[1].borrow().len();
    let (undo, changes) = net.edit(1, |doc, _| doc.undo(&op_id(&removed)).unwrap());
    left_alone(&undo);
    assert!(changes.is_empty());
    assert_eq!(net.sent[1].borrow().len(), sent_before);
    assert_eq!(net.devices[1].list(&page).len(), count_after_delete + 1);
    assert_eq!(net.devices[1].ref_at(&page, &square), made_again);
    // 5. Everything else arrives: one square, as Ann left it, on both.
    net.deliver_all(&mut Random::new(1), 0.0);
    for device in &mut net.devices {
        assert_eq!(device.list(&page).iter().filter(|a| a["subtype"] == "square").count(), 1);
        shown_matches(device, &page, &square, json!({ "rect": { "x": 320 } }));
    }
    net.expect_converged("");
}

#[test]
fn a_redo_of_a_create_that_sync_made_again_since_is_left_alone_one_annotation_per_key() {
    let f = fixture();
    let page = f.file.page.clone();
    let mut net = f.network(2);
    // 1. Ben creates a square, and Ann gets it.
    let (created, changes) =
        net.edit(1, |doc, page| doc.create(page, square_at(300.0, 100.0)).unwrap());
    let key = keys_of(changes.first())[0].clone();
    net.deliver_all(&mut Random::new(1), 0.0);
    // 2. Ben undoes the create: his record, n = 2, says deleted.
    let (undo, _) = net.edit(1, |doc, _| doc.undo(&op_id(&created)).unwrap());
    assert!(net.devices[1].shown_at(&page, &key).is_none());
    // 3. Ann, who has not seen the undo, moves the square twice: n = 2, then n = 3.
    for x in [100, 120] {
        net.edit(0, |doc, page| {
            let reference = doc.ref_at(page, &key);
            doc.update(
                &reference,
                json!({ "rect": { "x": x, "y": 100, "width": 40, "height": 40 } }),
            )
            .unwrap()
        });
    }
    // 4. Ben gets Ann's moves: n = 3 stands over his undo, and sync makes the
    //    square again, as a new object.
    deliver_sent_to_one(&mut net);
    shown_matches(&mut net.devices[1], &page, &key, json!({ "rect": { "x": 120 } }));
    let made_again = net.devices[1].ref_at(&page, &key);
    assert_ne!(made_again, created["annotation"]["ref"]);
    // 5. Ben redoes the create: the step is left alone, and sends nothing.
    let (redo, changes) = net.edit(1, |doc, _| doc.undo(&op_id(&undo)).unwrap());
    left_alone(&redo);
    assert!(changes.is_empty());
    assert_eq!(net.devices[1].ref_at(&page, &key), made_again);
    // 6. Everything else arrives: one square, as Ann left it, on both.
    net.deliver_all(&mut Random::new(2), 0.0);
    let nm = created["annotation"]["nm"].clone();
    for device in &mut net.devices {
        let squares =
            device.list(&page).iter().filter(|a| a["subtype"] == "square" && a["nm"] == nm).count();
        assert_eq!(squares, 1);
        shown_matches(device, &page, &key, json!({ "rect": { "x": 120 } }));
    }
    net.expect_converged("");
}

#[test]
fn an_undo_puts_back_exactly_what_was_there_and_every_device_follows_it() {
    let f = fixture();
    let page = f.file.page.clone();
    let note = f.file.note.clone();
    let mut net = f.network(2);
    let before = net.devices[0].shown_at(&page, &note);
    let (changed, _) = net.edit(0, |doc, page| {
        let reference = doc.ref_at(page, &note);
        doc.update(&reference, json!({ "contents": "changed", "color": "#00ff00" })).unwrap()
    });
    net.deliver_all(&mut Random::new(1), 0.0);
    net.edit(0, |doc, _| doc.undo(&op_id(&changed)).unwrap());
    assert_eq!(net.devices[0].shown_at(&page, &note), before);
    net.deliver_all(&mut Random::new(2), 0.0);
    net.expect_converged("");
    // And a redo puts back the change.
    let undo = net.sent[0].borrow().last().unwrap().op_id.clone();
    net.edit(0, |doc, _| doc.undo(&undo).unwrap());
    net.deliver_all(&mut Random::new(3), 0.0);
    net.expect_converged("");
    shown_matches(
        &mut net.devices[0],
        &page,
        &note,
        json!({ "contents": "changed", "color": "#00ff00" }),
    );
}

// ── doc.sync: a popup comes back with its link to its note, or not at all ──

#[test]
fn the_redo_of_a_popups_create_after_its_note_changed_is_left_alone() {
    let f = fixture();
    let page = f.file.page.clone();
    // The note changes on the device that redoes, then on another device.
    for changed_by in [0usize, 1] {
        let mut net = f.network(2);
        let (note, _) = net.edit(0, |doc, page| {
            doc.create(page, json!({ "subtype": "text", "rect": icon_rect(100.0, 100.0), "contents": "question" })).unwrap()
        });
        let note_key = net.devices[0].key_text(&note["annotation"]["ref"]);
        let (created, _) = net
            .edit(0, |doc, page| doc.create(page, popup_for(&note["annotation"]["ref"])).unwrap());
        let popup_key = net.devices[0].key_text(&created["annotation"]["ref"]);
        net.deliver_all(&mut Random::new(1), 0.0);
        let (undo, _) = net.edit(0, |doc, _| doc.undo(&op_id(&created)).unwrap());
        net.deliver_all(&mut Random::new(2), 0.0);
        net.edit(changed_by, |doc, page| {
            let reference = doc.ref_at(page, &note_key);
            doc.update(&reference, json!({ "contents": "question, changed" })).unwrap()
        });
        net.deliver_all(&mut Random::new(3), 0.0);

        let bytes = bytes_of(&mut net.devices[0]);
        let sent = net.sent[0].borrow().len();
        let (redo, changes) = net.edit(0, |doc, _| doc.undo(&op_id(&undo)).unwrap());
        left_alone(&redo);
        assert!(changes.is_empty());
        assert_eq!(net.sent[0].borrow().len(), sent);
        assert_eq!(bytes_of(&mut net.devices[0]), bytes, "changed by {changed_by}");

        net.deliver_all(&mut Random::new(4), 0.0);
        net.expect_converged(&format!("changed by {changed_by}:"));
        for device in &mut net.devices {
            assert!(device.shown_at(&page, &popup_key).is_none());
            shown_matches(
                device,
                &page,
                &note_key,
                json!({ "contents": "question, changed", "popup": null }),
            );
        }
    }
}

#[test]
fn the_undo_of_a_popups_delete_after_its_note_changed_is_left_alone() {
    let f = fixture();
    let page = f.file.page.clone();
    let (note, note_popup) = (f.file.note.clone(), f.file.note_popup.clone());
    for changed_by in [0usize, 1] {
        let mut net = f.network(2);
        let (removed, _) = net.edit(0, |doc, page| {
            let reference = doc.ref_at(page, &note_popup);
            doc.delete(&reference).unwrap()
        });
        net.deliver_all(&mut Random::new(1), 0.0);
        net.edit(changed_by, |doc, page| {
            let reference = doc.ref_at(page, &note);
            doc.update(&reference, json!({ "contents": "note, changed" })).unwrap()
        });
        net.deliver_all(&mut Random::new(2), 0.0);

        let bytes = bytes_of(&mut net.devices[0]);
        let sent = net.sent[0].borrow().len();
        let (undo, changes) = net.edit(0, |doc, _| doc.undo(&op_id(&removed)).unwrap());
        left_alone(&undo);
        assert!(changes.is_empty());
        assert_eq!(net.sent[0].borrow().len(), sent);
        assert_eq!(bytes_of(&mut net.devices[0]), bytes, "changed by {changed_by}");

        net.deliver_all(&mut Random::new(3), 0.0);
        net.expect_converged(&format!("changed by {changed_by}:"));
        for device in &mut net.devices {
            assert!(device.shown_at(&page, &note_popup).is_none());
            shown_matches(
                device,
                &page,
                &note,
                json!({ "contents": "note, changed", "popup": null }),
            );
        }
    }
}

#[test]
fn the_undo_of_a_popups_delete_when_its_note_has_another_popup_by_then_is_left_alone() {
    let f = fixture();
    let page = f.file.page.clone();
    let (note, note_popup) = (f.file.note.clone(), f.file.note_popup.clone());
    // The other popup is made on the device that undoes, then on another device.
    for made_by in [0usize, 1] {
        let mut net = f.network(2);
        let (removed, _) = net.edit(0, |doc, page| {
            let reference = doc.ref_at(page, &note_popup);
            doc.delete(&reference).unwrap()
        });
        net.deliver_all(&mut Random::new(1), 0.0);
        let (other, _) = net.edit(made_by, |doc, page| {
            let parent = doc.ref_at(page, &note);
            doc.create(page, popup_for(&parent)).unwrap()
        });
        let other_key = net.devices[made_by].key_text(&other["annotation"]["ref"]);
        net.deliver_all(&mut Random::new(2), 0.0);

        let bytes = bytes_of(&mut net.devices[0]);
        let (undo, changes) = net.edit(0, |doc, _| doc.undo(&op_id(&removed)).unwrap());
        left_alone(&undo);
        assert!(changes.is_empty());
        assert_eq!(bytes_of(&mut net.devices[0]), bytes, "made by {made_by}");

        net.deliver_all(&mut Random::new(3), 0.0);
        net.expect_converged(&format!("made by {made_by}:"));
        for device in &mut net.devices {
            assert_eq!(device.list(&page).iter().filter(|a| a["subtype"] == "popup").count(), 1);
            assert!(device.shown_at(&page, &note_popup).is_none());
            shown_matches(device, &page, &other_key, json!({ "parent": { "key": note } }));
            shown_matches(device, &page, &note, json!({ "popup": { "key": other_key } }));
        }
    }
}

#[test]
fn with_the_note_as_the_delete_left_it_the_popup_comes_back_linked_on_every_device_the_bytes_as_before()
 {
    let f = fixture();
    let page = f.file.page.clone();
    let (note, note_popup) = (f.file.note.clone(), f.file.note_popup.clone());
    let mut net = f.network(2);
    // The undo of the file popup's delete.
    let before_delete = bytes_of(&mut net.devices[0]);
    let (removed, _) = net.edit(0, |doc, page| {
        let reference = doc.ref_at(page, &note_popup);
        doc.delete(&reference).unwrap()
    });
    net.deliver_all(&mut Random::new(1), 0.0);
    let (undo, _) = net.edit(0, |doc, _| doc.undo(&op_id(&removed)).unwrap());
    restored(&undo);
    assert_eq!(bytes_of(&mut net.devices[0]), before_delete);
    net.deliver_all(&mut Random::new(2), 0.0);
    net.expect_converged("undo of the delete:");
    for device in &mut net.devices {
        shown_matches(device, &page, &note_popup, json!({ "parent": { "key": note } }));
        shown_matches(device, &page, &note, json!({ "popup": { "key": note_popup } }));
    }

    // The redo of a popup's create, for a note of its own.
    let (question, _) = net.edit(0, |doc, page| {
        doc.create(
            page,
            json!({ "subtype": "text", "rect": icon_rect(100.0, 100.0), "contents": "question" }),
        )
        .unwrap()
    });
    let note_key = net.devices[0].key_text(&question["annotation"]["ref"]);
    let (created, _) = net
        .edit(0, |doc, page| doc.create(page, popup_for(&question["annotation"]["ref"])).unwrap());
    let popup_key = net.devices[0].key_text(&created["annotation"]["ref"]);
    let after_create = bytes_of(&mut net.devices[0]);
    net.deliver_all(&mut Random::new(3), 0.0);
    let (undo_create, _) = net.edit(0, |doc, _| doc.undo(&op_id(&created)).unwrap());
    net.deliver_all(&mut Random::new(4), 0.0);
    let (redo, _) = net.edit(0, |doc, _| doc.undo(&op_id(&undo_create)).unwrap());
    restored(&redo);
    assert_eq!(bytes_of(&mut net.devices[0]), after_create);
    net.deliver_all(&mut Random::new(5), 0.0);
    net.expect_converged("redo of the create:");
    for device in &mut net.devices {
        shown_matches(device, &page, &popup_key, json!({ "parent": { "key": note_key } }));
        shown_matches(device, &page, &note_key, json!({ "popup": { "key": popup_key } }));
    }
}

#[test]
fn the_undo_of_a_delete_of_the_note_itself_brings_it_back_with_its_popup_and_its_reply_linked_the_bytes_as_before()
 {
    let f = fixture();
    let page = f.file.page.clone();
    let (note, note_popup, reply) =
        (f.file.note.clone(), f.file.note_popup.clone(), f.file.reply.clone());
    let mut net = f.network(2);
    let before = bytes_of(&mut net.devices[0]);
    let (removed, _) = net.edit(0, |doc, page| {
        let reference = doc.ref_at(page, &note);
        doc.delete(&reference).unwrap()
    });
    net.deliver_all(&mut Random::new(1), 0.0);
    let (undo, _) = net.edit(0, |doc, _| doc.undo(&op_id(&removed)).unwrap());
    restored(&undo);
    assert_eq!(bytes_of(&mut net.devices[0]), before);
    net.deliver_all(&mut Random::new(2), 0.0);
    net.expect_converged("");
    for device in &mut net.devices {
        shown_matches(device, &page, &note, json!({ "popup": { "key": note_popup } }));
        shown_matches(device, &page, &note_popup, json!({ "parent": { "key": note } }));
        shown_matches(device, &page, &reply, json!({ "reply": { "to": { "key": note } } }));
    }
}
