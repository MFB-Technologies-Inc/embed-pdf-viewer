//! Save and load, from end to end, on a real engine: everything a session
//! changed, stored as rows and applied to the file as it was opened, gives
//! the same annotations. The edits come before any sync call: the table is
//! kept from the moment the document opens
//! (`packages/engine/main/test/sync-save-load.test.ts`).

mod common;

use common::sync_network::*;
use epdf_engine::error::EngineErrorCode;
use epdf_engine::sync::encode_sync_key;
use epdf_engine::sync::types::{SyncRecord, SyncSnapshot};
use serde_json::{Value, json};

struct Fixture {
    engine: Engine,
    /// The file an app stores: two comments, one with a reply and a popup.
    original: Vec<u8>,
    page: Value,
}

fn fixture() -> Fixture {
    let engine = Engine::default();
    let hello = test_support::fixture(HELLO);
    let mut doc = Doc::opened(&engine, "sync-save-load", Source::Bytes(&hello), "alice", "Alice");
    let page = doc.first_page();
    let answered = doc
        .create(
            &page,
            json!({ "subtype": "text", "rect": icon_rect(300.0, 300.0), "contents": "answered" }),
        )
        .unwrap();
    doc.create(
        &page,
        json!({ "subtype": "popup", "rect": { "x": 330, "y": 300, "width": 150, "height": 80 },
        "parent": answered["annotation"]["ref"] }),
    )
    .unwrap();
    doc.create(
        &page,
        json!({ "subtype": "text", "rect": icon_rect(300.0, 300.0), "contents": "reply",
        "reply": { "to": answered["annotation"]["ref"] } }),
    )
    .unwrap();
    doc.create(
        &page,
        json!({ "subtype": "text", "rect": icon_rect(100.0, 300.0), "contents": "other" }),
    )
    .unwrap();
    let original = doc.download();
    doc.close();
    Fixture { engine, original, page }
}

impl Fixture {
    fn open(&self, bytes: &[u8]) -> Doc {
        Doc::opened(&self.engine, "sync-save-load", Source::Bytes(bytes), "alice", "Alice")
    }
}

fn with_contents(annotations: &[Value], contents: &str) -> Value {
    annotations
        .iter()
        .find(|annotation| annotation["contents"] == contents)
        .unwrap_or_else(|| panic!("no annotation says {contents:?}"))
        .clone()
}

/// A snapshot as an app stores it and reads it back: JSON rows, the bytes
/// kept apart (`rowsOf`).
fn rows_of(snapshot: &SyncSnapshot) -> SyncSnapshot {
    let text = serde_json::to_string(
        &snapshot.records.iter().map(|r| r.as_value().clone()).collect::<Vec<_>>(),
    )
    .unwrap();
    let rows: Vec<Value> = serde_json::from_str(&text).unwrap();
    SyncSnapshot {
        base: snapshot.base.clone(),
        records: rows.into_iter().map(SyncRecord::from_value).collect(),
        resources: snapshot.resources.clone(),
    }
}

/// The drawing of each stamp, as an export carries it.
fn stamp_drawings(doc: &mut Doc) -> Vec<Vec<u8>> {
    let mut drawings: Vec<Vec<u8>> = doc.export_resources().into_values().collect();
    drawings.sort_by_key(Vec::len);
    drawings
}

#[test]
fn a_snapshot_applied_to_the_file_as_it_was_opened_gives_the_same_annotations() {
    let f = fixture();
    let page = &f.page;
    let mut a = f.open(&f.original);
    let from_file = a.list(page);
    let answered = with_contents(&from_file, "answered");
    let other = with_contents(&from_file, "other");

    // Edits, before any sync call.
    let stamp = a
        .create_with(
            page,
            json!({ "subtype": "stamp", "rect": { "x": 100, "y": 500, "width": 160, "height": 80 }, "name": "Approved" }),
            &[("appearance", &make_png(8, 4, [255, 0, 0, 255]))],
            None,
        )
        .unwrap();
    let unnamed = a
        .create(page, json!({ "subtype": "square", "rect": { "x": 60, "y": 60, "width": 80, "height": 40 }, "nm": null }))
        .unwrap();
    assert_eq!(unnamed["annotation"]["nm"], Value::Null);
    a.update(&answered["ref"], json!({ "nm": "renamed-comment" })).unwrap();
    a.delete(&other["ref"]).unwrap();

    let saved = a.snapshot().unwrap();
    assert_eq!(serde_json::to_value(&saved.base).unwrap(), a.version());
    // One row per key the session changed: the stamp, the square, the
    // renamed comment, the delete.
    let mut changed: Vec<String> = [
        &stamp["annotation"]["ref"],
        &unnamed["annotation"]["ref"],
        &answered["ref"],
        &other["ref"],
    ]
    .into_iter()
    .map(|reference| a.key_text(reference))
    .collect();
    changed.sort();
    let mut keys: Vec<String> =
        saved.records.iter().map(|r| encode_sync_key(r.key().unwrap())).collect();
    keys.sort();
    assert_eq!(keys, changed);
    let removed_key = a.key_text(&other["ref"]);
    assert!(record_at(&saved.records, &removed_key).unwrap().data().is_none());
    // The stamp's drawing travels beside the rows, once.
    let stamp_record =
        saved.records.iter().find(|r| r.data().is_some_and(|d| d["subtype"] == "stamp")).unwrap();
    let appearance = stamp_record.resources()["appearance"].as_str().unwrap().to_owned();
    assert_eq!(saved.resources.keys().cloned().collect::<Vec<_>>(), vec![appearance]);

    // Stored as rows, and loaded on the file as it was opened.
    let stored = rows_of(&saved);
    let mut b = f.open(&f.original);
    let result = b.apply_snapshot(&stored).unwrap();
    assert!(result.dropped.is_empty());
    assert!(result.waiting.is_empty());
    assert_eq!(result.applied.len(), 4);

    assert_eq!(b.annotations_by_key(page), a.annotations_by_key(page));
    // The stamp's drawing included.
    assert_eq!(stamp_drawings(&mut b), stamp_drawings(&mut a));
    // And everything that differs from the file is the same rows again.
    assert_eq!(sorted_snapshot(&b.snapshot().unwrap()), sorted_snapshot(&saved));
}

#[test]
fn the_same_rows_applied_to_another_file_are_refused_and_nothing_is_applied() {
    let f = fixture();
    let page = &f.page;
    let mut a = f.open(&f.original);
    a.create(
        page,
        json!({ "subtype": "square", "rect": { "x": 60, "y": 60, "width": 80, "height": 40 } }),
    )
    .unwrap();
    let saved = a.snapshot().unwrap();
    a.close();

    let hello = test_support::fixture(HELLO);
    let mut other = f.open(&hello);
    let before = other.list(page);
    let refused = other.apply_snapshot(&rows_of(&saved)).unwrap_err();
    assert_eq!(refused.code, EngineErrorCode::Conflict);
    assert_eq!(refused.details.unwrap()["reason"], "other-version");
    assert_eq!(other.list(page), before);
}
