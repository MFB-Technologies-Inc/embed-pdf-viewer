//! A document tracking from open needs the same records before and after
//! the first listener. A handler gets only the writes asked for after it
//! joined (`packages/engine/main/test/sync-listener-timing.test.ts`).
//!
//! A failing random run names its seed: `SYNC_REAL_SEED=<seed>` runs that
//! one again, `SYNC_REAL_RUNS=<count>` runs a batch of new ones.
//!
//! Upstream spies on `RawAnnotationReader.listOne`; here PDFium's own
//! counters say whether a snapshot read an annotation or loaded a page. A
//! host answers each call before the next, so upstream's write "still
//! running" when the handler is added is a write asked for before it.

mod common;

use std::collections::HashMap;

use common::sync_network::*;
use epdf_engine::sync::encode_sync_key;
use pdfium::call_count::{self, Call};
use serde_json::{Value, json};

const FIXED_SEEDS: [u32; 4] = [1, 2, 3, 4];

fn seeds_to_run() -> Vec<u32> {
    if let Ok(one) = std::env::var("SYNC_REAL_SEED") {
        return vec![one.parse().expect("a seed")];
    }
    let runs: usize =
        std::env::var("SYNC_REAL_RUNS").ok().and_then(|n| n.parse().ok()).unwrap_or(0);
    let mut seeds = FIXED_SEEDS.to_vec();
    let mut state =
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
            as u32;
    for _ in 0..runs {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        seeds.push(state >> 1);
    }
    seeds
}

struct Fixture {
    engine: Engine,
    /// The document with no listener runs on a separate engine.
    second: Engine,
    file: SyncFile,
}

fn fixture() -> Fixture {
    let engine = Engine::default();
    let file = sync_file(&engine);
    Fixture { engine, second: Engine::default(), file }
}

impl Fixture {
    fn copy(&self, label: &str) -> Doc {
        self.engine.open_copy(label, &self.file.bytes, "user")
    }

    fn copy_on_second(&self, label: &str) -> Doc {
        self.second.open_copy(label, &self.file.bytes, "user")
    }
}

fn contents_of(changes: &[epdf_engine::sync::types::SyncChange]) -> Vec<Vec<Value>> {
    changes
        .iter()
        .map(|change| {
            change
                .records
                .iter()
                .map(|r| r.data().and_then(|d| d.get("contents").cloned()).unwrap_or(Value::Null))
                .collect()
        })
        .collect()
}

/// `toMatchObject`, a number by its value.
fn assert_matches(actual: &Value, expected: &Value) {
    for (field, value) in expected.as_object().unwrap() {
        let shown = actual.get(field).unwrap_or(&Value::Null);
        if value.is_object() && shown.is_object() {
            assert_matches(shown, value);
        } else {
            assert_semantic_eq(shown, value, &format!("{field} of {actual}"));
        }
    }
}

// ── tracking from open ──────────────────────────────────────────────────

#[test]
fn snapshots_read_committed_records_without_scanning_the_pdf_before_or_after_a_listener() {
    let f = fixture();
    let page = &f.file.page;
    let mut doc = f.copy("quiet");
    let square = doc.ref_at(page, &f.file.square);
    doc.update(&square, json!({ "contents": "one" })).unwrap();
    let parent =
        doc.create(page, json!({ "subtype": "text", "rect": icon_rect(100.0, 100.0) })).unwrap();
    doc.create(page, json!({ "subtype": "text", "rect": icon_rect(100.0, 120.0), "reply": { "to": parent["annotation"]["ref"] } }))
        .unwrap();
    call_count::reset();
    let first = doc.snapshot().unwrap();
    assert_eq!(first.records.len(), 3);
    assert_eq!(call_count::get(Call::GetAnnotRaw), 0);
    assert_eq!(call_count::get(Call::LoadPage), 0);
    // A handler added and taken away again.
    let id = doc.on_change(Box::new(|_| {})).unwrap();
    doc.sync.off(id);
    doc.update(&square, json!({ "contents": "two" })).unwrap();
    call_count::reset();
    let later = doc.snapshot().unwrap();
    let square_record =
        later.records.iter().find(|r| r.data().is_some_and(|d| d["subtype"] == "square")).unwrap();
    assert_eq!(square_record.data().unwrap()["contents"], "two");
    assert_eq!(call_count::get(Call::GetAnnotRaw), 0);
    assert_eq!(call_count::get(Call::LoadPage), 0);
}

/// Upstream changes the objects a result, an event and a snapshot hand
/// out; a Rust caller holds its own copies, so changing them is the same
/// test: the store keeps what it had.
#[test]
fn the_application_cannot_mutate_the_store_through_a_result_event_or_snapshot() {
    let f = fixture();
    let page = &f.file.page;
    let mut source = f.copy("source-owned");
    let mut peer = f.copy("peer-owned");
    let events = source.listen();
    let mut created = source
        .create(
            page,
            json!({ "subtype": "text", "rect": icon_rect(10.0, 10.0), "contents": "original" }),
        )
        .unwrap();
    let expected = source.snapshot().unwrap();
    let mut payload = source.snapshot().unwrap();
    let mut result = peer.apply_snapshot(&payload).unwrap();
    let key = expected.records[0].key().unwrap().clone();
    let reference = peer.ref_of(&key).unwrap();
    let mut returned = source.key_of(&created["annotation"]["ref"]).unwrap().unwrap().to_value();
    returned["name"] = json!("lookup");
    let mut looked_up = peer.ref_of(&key).unwrap().unwrap();
    looked_up["objectNumber"] = json!(-1);
    let mut event = events.borrow()[0].records[0].as_value().clone();
    event["key"]["name"] = json!("event");
    let mut input = payload.records[0].as_value().clone();
    input["key"]["name"] = json!("input");
    payload.records[0] = epdf_engine::sync::types::SyncRecord::from_value(input);
    assert_eq!(source.key_of(&created["annotation"]["ref"]).unwrap(), Some(key.clone()));
    assert_eq!(peer.ref_of(&key).unwrap(), reference);
    assert_eq!(peer.key_of(reference.as_ref().unwrap()).unwrap(), Some(key.clone()));
    created["annotation"]["contents"] = json!("caller");
    event["data"]["contents"] = json!("event");
    result.applied[0] = result.applied[0].with("rev", json!({ "n": 1000, "session": "x" }));
    assert_eq!(source.snapshot().unwrap(), expected);
    source.update(&created["annotation"]["ref"], json!({ "contents": "next" })).unwrap();
    let mut updated = events.borrow()[1].records[0].as_value().clone();
    updated["key"]["name"] = json!("updated");
    assert_eq!(source.key_of(&created["annotation"]["ref"]).unwrap(), Some(key));
    assert_eq!(peer.snapshot().unwrap(), expected);
    assert!(peer.list(page).iter().any(|annotation| annotation["contents"] == "original"));
}

#[test]
fn a_delete_and_undo_before_the_first_listener_preserve_the_reply_and_popup_records() {
    let f = fixture();
    let page = &f.file.page;
    let mut quiet = f.copy("records");
    let circle = quiet
        .create(page, json!({ "subtype": "circle", "rect": { "x": 200, "y": 200, "width": 30, "height": 30 } }))
        .unwrap();
    assert_eq!(quiet.snapshot().unwrap().records.len(), 1);
    let comment = quiet
        .create(
            page,
            json!({ "subtype": "text", "rect": icon_rect(100.0, 100.0), "contents": "comment" }),
        )
        .unwrap();
    assert_eq!(quiet.snapshot().unwrap().records.len(), 2);
    quiet
        .create(
            page,
            json!({ "subtype": "text", "rect": icon_rect(100.0, 100.0), "contents": "reply",
            "reply": { "to": comment["annotation"]["ref"] } }),
        )
        .unwrap();
    quiet
        .create(
            page,
            json!({ "subtype": "popup", "rect": { "x": 130, "y": 100, "width": 120, "height": 60 },
            "parent": comment["annotation"]["ref"] }),
        )
        .unwrap();
    let removed = quiet.delete(&circle["annotation"]["ref"]).unwrap();
    quiet.undo(removed["meta"]["opId"].as_str().unwrap()).unwrap();
    assert_eq!(quiet.snapshot().unwrap().records.len(), 4);
}

#[test]
fn a_delete_before_the_first_sync_call_keeps_what_went_with_it_a_record_that_stands_over_the_delete_brings_the_files_reply_and_popup_back()
 {
    let f = fixture();
    let page = &f.file.page;
    let mut quiet = f.copy("deleted-note");
    let mut source = f.copy("deleted-note-source");
    let note = quiet.ref_at(page, &f.file.note);
    quiet.delete(&note).unwrap();
    assert_eq!(quiet.shown_at(page, &f.file.reply), None);
    // Two changes: n = 2 stands over the delete's n = 1.
    for contents in ["later", "later still"] {
        let at = source.ref_at(page, &f.file.note);
        source.update(&at, json!({ "contents": contents })).unwrap();
    }
    let snapshot = source.snapshot().unwrap();
    let result = quiet.apply_snapshot(&snapshot).unwrap();
    let applied: Vec<String> =
        result.applied.iter().map(|r| encode_sync_key(r.key().unwrap())).collect();
    assert_eq!(applied, vec![f.file.note.clone()]);
    assert_matches(
        &quiet.shown_at(page, &f.file.note).unwrap(),
        &json!({ "contents": "later still" }),
    );
    assert_matches(
        &quiet.shown_at(page, &f.file.reply).unwrap(),
        &json!({ "contents": "reply", "reply": { "to": { "key": f.file.note } } }),
    );
    assert_matches(
        &quiet.shown_at(page, &f.file.note_popup).unwrap(),
        &json!({ "parent": { "key": f.file.note } }),
    );
    assert_eq!(quiet.annotations_by_key(page), source.annotations_by_key(page));
}

// ── what a handler gets ─────────────────────────────────────────────────

#[test]
fn each_write_asked_for_after_on_change_returned_one_asked_for_before_is_not_sent_and_the_snapshot_has_it()
 {
    let f = fixture();
    let page = &f.file.page;
    let mut doc = f.copy("asked-before");
    let square = doc.ref_at(page, &f.file.square);
    let circle = doc
        .create(
            page,
            json!({ "subtype": "circle", "rect": { "x": 200, "y": 200, "width": 30, "height": 30 },
            "contents": "asked before" }),
        )
        .unwrap();
    let got = doc.listen();
    doc.update(&square, json!({ "contents": "asked after" })).unwrap();
    assert_eq!(contents_of(&got.borrow()), vec![vec![json!("asked after")]]);
    let records = doc.snapshot().unwrap().records;
    let listed: Vec<(String, Value)> = records
        .iter()
        .map(|r| {
            (
                encode_sync_key(r.key().unwrap()),
                r.data().map(|d| d["contents"].clone()).unwrap_or(Value::Null),
            )
        })
        .collect();
    let circle_key = doc.key_text(&circle["annotation"]["ref"]);
    assert_eq!(
        listed,
        vec![(circle_key, json!("asked before")), (f.file.square.clone(), json!("asked after"))]
    );
}

#[test]
fn a_handler_added_later_gets_the_writes_asked_for_from_then_on_one_added_before_gets_them_all() {
    let f = fixture();
    let page = &f.file.page;
    let mut doc = f.copy("two-handlers");
    let square = doc.ref_at(page, &f.file.square);
    let first = doc.listen();
    doc.update(&square, json!({ "contents": "one" })).unwrap();
    let later = doc.listen();
    doc.update(&square, json!({ "contents": "two" })).unwrap();
    assert_eq!(contents_of(&first.borrow()), vec![vec![json!("one")], vec![json!("two")]]);
    assert_eq!(contents_of(&later.borrow()), vec![vec![json!("two")]]);
}

// ── tracking without a listener ─────────────────────────────────────────

/// What two documents that made the same writes must agree on: the records
/// of their snapshot, in its order, and the annotations they show. The ids
/// each mints for itself are named by where they first appear, and the
/// moments of its writes left out (`sameAsHeard`).
fn same_as_heard(doc: &mut Doc, page: &Value) -> Value {
    let snapshot = doc.snapshot().unwrap();
    let mut resources: Vec<&String> = snapshot.resources.keys().collect();
    resources.sort();
    let shown = Value::Object(doc.annotations_by_key(page).into_iter().collect());
    let mut value = json!({
        "records": snapshot.records.iter().map(|r| r.as_value().clone()).collect::<Vec<_>>(),
        "resources": resources,
        "shown": shown,
    });
    let date = regex::Regex::new(r"^(D:)?\d{4}-?\d{2}-?\d{2}(T|\d)").unwrap();
    fn dates(value: &mut Value, date: &regex::Regex) {
        match value {
            Value::String(text) if date.is_match(text) => *value = json!("a date"),
            Value::Array(items) => items.iter_mut().for_each(|item| dates(item, date)),
            Value::Object(map) => map.values_mut().for_each(|item| dates(item, date)),
            _ => {}
        }
    }
    dates(&mut value, &date);
    let uuid =
        regex::Regex::new(r"[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}").unwrap();
    let text = serde_json::to_string(&value).unwrap();
    let mut ids: HashMap<String, String> = HashMap::new();
    let named = uuid.replace_all(&text, |found: &regex::Captures| {
        let next = ids.len() + 1;
        ids.entry(found[0].to_owned()).or_insert_with(|| format!("id-{next}")).clone()
    });
    serde_json::from_str(&named).unwrap()
}

#[test]
fn keeps_the_same_records_with_and_without_a_listener_from_open() {
    let f = fixture();
    let page = &f.file.page;
    for seed in seeds_to_run() {
        let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            // One with a handler from open, one with none, each on its own
            // engine.
            let mut heard = f.copy("heard");
            heard.listen();
            let mut quiet = f.copy_on_second("quiet");
            let mut source = f.copy("source");
            let mut docs = [heard, quiet];
            // The same write on both, one after the other: what each
            // returned.
            let both = |docs: &mut [Doc; 2],
                        write: &mut dyn FnMut(&mut Doc, usize) -> Value|
             -> Vec<Value> {
                let mut out = Vec::new();
                for (index, doc) in docs.iter_mut().enumerate() {
                    out.push(write(doc, index));
                    doc.expect_visible_records(page);
                }
                out
            };
            // A create the engine names and one the app names, an update, a
            // new /NM, a stamp and its update, a delete, its undo and its
            // redo, a change of the file's square, and a delete that takes
            // a reply and a popup with it.
            let made = both(&mut docs, &mut |doc, _| {
                doc.create(page, json!({ "subtype": "square", "rect": { "x": 200, "y": 200, "width": 30, "height": 30 } })).unwrap()
            });
            let named = both(&mut docs, &mut |doc, _| {
                doc.create(page, json!({ "subtype": "circle", "rect": { "x": 250, "y": 200, "width": 30, "height": 30 }, "nm": "app-picked" }))
                    .unwrap()
            });
            both(&mut docs, &mut |doc, i| {
                doc.update(&made[i]["annotation"]["ref"], json!({ "contents": "changed" })).unwrap()
            });
            both(&mut docs, &mut |doc, i| {
                doc.update(&made[i]["annotation"]["ref"], json!({ "nm": "renamed" })).unwrap()
            });
            let stamps = both(&mut docs, &mut |doc, _| {
                doc.create_with(
                    page,
                    json!({ "subtype": "stamp", "rect": { "x": 100, "y": 500, "width": 160, "height": 80 }, "name": "Approved" }),
                    &[("appearance", &tiny_png())],
                    None,
                )
                .unwrap()
            });
            both(&mut docs, &mut |doc, i| {
                doc.update(&stamps[i]["annotation"]["ref"], json!({ "contents": "stamped" }))
                    .unwrap()
            });
            let removed =
                both(&mut docs, &mut |doc, i| doc.delete(&named[i]["annotation"]["ref"]).unwrap());
            let undone = both(&mut docs, &mut |doc, i| {
                doc.undo(removed[i]["meta"]["opId"].as_str().unwrap()).unwrap()
            });
            both(&mut docs, &mut |doc, i| {
                doc.undo(undone[i]["meta"]["opId"].as_str().unwrap()).unwrap()
            });
            both(&mut docs, &mut |doc, _| {
                let square = doc.ref_at(page, &f.file.square);
                doc.update(&square, json!({ "contents": "square" })).unwrap()
            });
            both(&mut docs, &mut |doc, _| {
                let note = doc.ref_at(page, &f.file.note);
                doc.delete(&note).unwrap()
            });

            // Random writes, the same on both.
            let mut randoms = [Random::new(seed), Random::new(seed)];
            let mut undoable: [Vec<String>; 2] = [Vec::new(), Vec::new()];
            let mut random_writes = |docs: &mut [Doc; 2], count: usize| {
                for _ in 0..count {
                    both(docs, &mut |doc, i| {
                        random_edit(doc, page, &mut randoms[i], &mut undoable[i]);
                        Value::Null
                    });
                }
            };
            random_writes(&mut docs, 15);
            let [heard, quiet] = &mut docs;
            assert_eq!(same_as_heard(quiet, page), same_as_heard(heard, page));

            // Records from elsewhere, later than anything both wrote for
            // their keys: the note's two changes stand over its delete, and
            // bring what went with it back.
            for contents in ["elsewhere", "elsewhere again"] {
                let note = source.ref_at(page, &f.file.note);
                source.update(&note, json!({ "contents": contents })).unwrap();
            }
            let reply = source.ref_at(page, &f.file.reply);
            source.update(&reply, json!({ "contents": "reply elsewhere" })).unwrap();
            let circle = source
                .create(page, json!({ "subtype": "circle", "rect": { "x": 400, "y": 400, "width": 30, "height": 30 } }))
                .unwrap();
            source
                .create(page, json!({ "subtype": "text", "rect": icon_rect(400.0, 400.0), "contents": "reply to a circle",
                    "reply": { "to": circle["annotation"]["ref"] } }))
                .unwrap();
            let saved = source.snapshot().unwrap();
            both(&mut docs, &mut |doc, _| {
                doc.apply_snapshot(&saved).unwrap();
                Value::Null
            });
            let quiet_reply = docs[1].shown_at(page, &f.file.reply).unwrap();
            assert_matches(&quiet_reply, &json!({ "contents": "reply elsewhere" }));

            random_writes(&mut docs, 10);
            let [heard, quiet] = &mut docs;
            assert_eq!(same_as_heard(quiet, page), same_as_heard(heard, page));
        }));
        if let Err(error) = run {
            let message = error
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| error.downcast_ref::<&str>().map(|s| (*s).to_owned()))
                .unwrap_or_default();
            panic!("seed {seed}: {message}");
        }
    }
}
