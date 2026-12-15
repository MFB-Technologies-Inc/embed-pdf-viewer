//! Review focus 4, rollback: a write on a document that syncs that is
//! cancelled at any check before it answers leaves the document, its keys
//! and its records as they were, and the same write applies afterwards.
//! The undo of a popup's create writes the note too, whose `/Popup` it
//! takes off: its rollback is covered as well.

mod common;

use common::sync_network::*;
use epdf_engine::cancel::CancelToken;
use epdf_engine::error::{EngineError, EngineErrorCode};
use epdf_engine::features::sync::client::{SyncApplyOptions, SyncChangeInput};
use serde_json::{Value, json};

/// What a refused write must leave as it was.
#[derive(Debug, PartialEq)]
struct State {
    shown: Value,
    listed: Vec<Value>,
    records: Value,
}

fn state(doc: &mut Doc, page: &Value) -> State {
    State {
        shown: serde_json::to_value(doc.annotations_by_key(page)).unwrap(),
        listed: doc.list(page),
        records: sorted_snapshot(&doc.snapshot().unwrap()),
    }
}

/// Run `write` cancelled at its first check, then its second, and so on:
/// each refusal must leave `doc` as it was, until one runs to its end.
/// How many cancels it took.
fn cancel_at_every_check(
    doc: &mut Doc,
    page: &Value,
    mut write: impl FnMut(&mut Doc, &CancelToken) -> Result<Value, EngineError>,
) -> (u32, Value) {
    let before = state(doc, page);
    for check in 1..10_000 {
        let cancel = CancelToken::cancelled_at_check(check);
        match write(doc, &cancel) {
            Ok(answer) => return (check, answer),
            Err(error) => {
                assert_eq!(error.code, EngineErrorCode::Aborted, "check {check}: {error:?}");
                assert_eq!(state(doc, page), before, "cancelled at check {check}");
            }
        }
    }
    panic!("the write never ran to its end");
}

#[test]
fn a_sync_apply_cancelled_at_any_check_leaves_the_document_its_keys_and_records_as_they_were() {
    let engine = Engine::default();
    let file = sync_file(&engine);
    let page = file.page.clone();
    let mut source = engine.open_copy("source", &file.bytes, "user");
    // One change: a popup that opens its note, a delete of the reply, an
    // edit of the square and a new circle.
    let sent = source.listen();
    let note = source.ref_at(&page, &file.note);
    let reply = source.ref_at(&page, &file.reply);
    let square = source.ref_at(&page, &file.square);
    let popup = source.ref_at(&page, &file.note_popup);
    source.delete(&popup).unwrap();
    source
        .apply(json!({ "ops": [
            { "type": "annotations.create", "page": page, "data": { "subtype": "popup",
                "rect": { "x": 200, "y": 200, "width": 120, "height": 60 }, "parent": note, "open": true } },
            { "type": "annotations.delete", "ref": reply },
            { "type": "annotations.update", "ref": square, "patch": { "contents": "edited" } },
            { "type": "annotations.create", "page": page, "data": { "subtype": "circle",
                "rect": { "x": 300, "y": 100, "width": 40, "height": 40 } } },
        ] }))
        .unwrap();
    let changes = sent.borrow().clone();
    assert_eq!(changes.len(), 2);

    let mut doc = engine.open_copy("target", &file.bytes, "user");
    doc.apply_change(&changes[0]).unwrap();
    let (checks, _) = cancel_at_every_check(&mut doc, &page, |doc, cancel| {
        let options = SyncApplyOptions { cancel: cancel.clone(), ..SyncApplyOptions::default() };
        doc.apply_input(&SyncChangeInput::Change(changes[1].clone()), &options)
            .map(|r| json!(r.applied.len()))
    });
    assert!(checks > 1, "the apply was never cancelled partway");
    assert_eq!(doc.annotations_by_key(&page), source.annotations_by_key(&page));
    assert_eq!(
        sorted_snapshot(&doc.snapshot().unwrap()),
        sorted_snapshot(&source.snapshot().unwrap())
    );
}

#[test]
fn a_local_write_cancelled_at_any_check_sends_nothing_and_leaves_the_records_as_they_were() {
    let engine = Engine::default();
    let file = sync_file(&engine);
    let page = file.page.clone();
    let mut doc = engine.open_copy("local", &file.bytes, "user");
    let sent = doc.listen();
    let note = doc.ref_at(&page, &file.note);
    // The delete of the note takes its popup and its reply with it.
    let (checks, _) = cancel_at_every_check(&mut doc, &page, |doc, cancel| {
        doc.raw_cancel(json!({ "kind": "annotations.delete", "ref": note }), Vec::new(), cancel)
            .map(|(answer, _)| answer)
    });
    assert!(checks > 1, "the delete was never cancelled partway");
    assert_eq!(sent.borrow().len(), 1, "only the delete that ran sent its records");
    assert!(doc.shown_at(&page, &file.note).is_none());
}

#[test]
fn the_undo_of_a_popups_create_cancelled_at_any_check_keeps_the_note_and_its_popup_link() {
    let engine = Engine::default();
    let file = sync_file(&engine);
    let page = file.page.clone();
    let mut doc = engine.open_copy("undo-popup", &file.bytes, "user");
    let sent = doc.listen();
    let note = doc
        .create(&page, json!({ "subtype": "text", "rect": icon_rect(100.0, 100.0), "contents": "question", "open": false }))
        .unwrap()["annotation"]["ref"]
        .clone();
    let note_key = doc.key_text(&note);
    let before_popup = doc.shown_at(&page, &note_key).unwrap();
    let created = doc
        .create(
            &page,
            json!({ "subtype": "popup", "rect": { "x": 300, "y": 300, "width": 120, "height": 60 },
            "parent": note, "open": true }),
        )
        .unwrap();
    let op_id = created["meta"]["opId"].as_str().unwrap().to_owned();
    let popup_key = doc.key_text(&created["annotation"]["ref"]);
    let sent_before = sent.borrow().len();
    let (checks, undo) = cancel_at_every_check(&mut doc, &page, |doc, cancel| {
        doc.raw_cancel(
            json!({ "kind": "document.apply", "change": { "undoOf": op_id } }),
            Vec::new(),
            cancel,
        )
        .map(|(answer, _)| answer)
    });
    assert!(checks > 1, "the undo was never cancelled partway");
    assert_eq!(undo["result"]["items"][0]["type"], "annotations.delete", "{undo}");
    // The note has no popup again and is open as the popup's create left
    // it, and one change went out for the undo that ran.
    let mut left = before_popup;
    left["open"] = json!(true);
    assert_eq!(doc.shown_at(&page, &note_key), Some(left));
    assert!(doc.shown_at(&page, &popup_key).is_none());
    assert_eq!(sent.borrow().len(), sent_before + 1);
}
