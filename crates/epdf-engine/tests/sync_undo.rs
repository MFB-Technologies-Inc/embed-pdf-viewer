//! Undo on devices that sync, delivered checked and trusted
//! (`packages/engine/main/test/sync-undo.test.ts`). The file's page is
//! turned 90 degrees, as upstream's is.

mod common;

use common::sync_network::*;
use epdf_engine::sync::encode_sync_key;
use epdf_engine::sync::types::SyncKey;
use serde_json::{Value, json};

const ALICE: usize = 0;
const BOB: usize = 1;
const CAROL: usize = 2;

fn square() -> Value {
    json!({ "subtype": "square", "rect": { "x": 50, "y": 50, "width": 80, "height": 40 }, "contents": "Before" })
}

fn moved() -> Value {
    json!({ "rect": { "x": 200, "y": 50, "width": 80, "height": 40 } })
}

/// `toMatchObject`: every field of `expected` is in `actual`, equal (a
/// number by its value).
fn assert_matches(actual: &Value, expected: &Value) {
    for (field, value) in expected.as_object().unwrap() {
        let shown = actual.get(field).unwrap_or(&Value::Null);
        assert_semantic_eq(shown, value, &format!("{field} of {actual}"));
    }
}

struct Undo {
    net: SyncNetwork,
}

impl Undo {
    fn open(devices: usize, mode: Delivery) -> Self {
        let engine = Engine::default();
        let file = sync_file_turned(&engine, 90);
        Self { net: SyncNetwork::open(&engine, &file.bytes, &file.page, devices, mode) }
    }

    /// Deliver one edit in order. A checked receiver verifies the sender,
    /// including on undo (`send`).
    fn send(&mut self, index: usize, write: impl FnOnce(&mut Doc, &Value) -> Value) -> Value {
        let (result, changes) = self.net.edit(index, write);
        assert_eq!(changes.len(), 1, "{result}");
        assert_eq!(self.net.pending.borrow().len(), self.net.devices.len() - 1);
        for message in self.net.take_pending() {
            let applied = self.net.deliver_message(&message).expect("deliver");
            assert_eq!(applied.applied, changes[0].records);
        }
        result
    }

    fn undo(&mut self, index: usize, op_id: &Value) -> Value {
        let op_id = op_id.as_str().expect("an op id").to_owned();
        self.send(index, move |doc, _| doc.undo(&op_id).expect("undo"))
    }

    fn expect_skipped(&mut self, op_id: &Value) {
        let op_id = op_id.as_str().unwrap().to_owned();
        let (result, changes) = self.net.edit(ALICE, move |doc, _| doc.undo(&op_id).expect("undo"));
        assert_eq!(result["items"][0]["type"], "skipped", "{result}");
        assert!(changes.is_empty());
    }

    fn key_of(&mut self, index: usize, reference: &Value) -> SyncKey {
        self.net.devices[index].key_of(reference).unwrap().expect("a key")
    }

    fn ref_of(&mut self, index: usize, key: &SyncKey) -> Value {
        self.net.devices[index].ref_of(key).unwrap().expect("a ref")
    }

    fn shown_all(&mut self, key: &SyncKey) -> Vec<Option<Value>> {
        let text = encode_sync_key(key);
        (0..self.net.devices.len()).map(|index| self.net.shown(index, &text)).collect()
    }

    /// `createSquare`.
    fn create_square(&mut self) -> (Value, Value, Value, SyncKey) {
        let created = self.send(ALICE, |doc, page| doc.create(page, square()).expect("create"));
        let reference = created["annotation"]["ref"].clone();
        let key = self.key_of(ALICE, &reference);
        let peer = self.ref_of(BOB, &key);
        (created, reference, peer, key)
    }
}

const MODES: [Delivery; 2] = [Delivery::Checked, Delivery::Trusted];

fn undoing_a_move_leaves_the_creator_free_to_undo_the_creation(mode: Delivery) {
    let mut t = Undo::open(2, mode);
    let (created, _, peer, key) = t.create_square();
    let moved = t.send(BOB, |doc, _| doc.update(&peer, moved()).expect("move"));
    t.undo(BOB, &moved["meta"]["opId"]);
    // Bob restores the exact original. Only a checked receiver credits Bob
    // for the undo.
    let shown = t.shown_all(&key);
    let (received, local) = (shown[0].clone().unwrap(), shown[1].clone().unwrap());
    let at = &created["annotation"]["modifiedAt"];
    assert_matches(&local, &json!({ "modifiedBy": "user-0", "modifiedAt": at }));
    let by = if mode == Delivery::Checked { "user-1" } else { "user-0" };
    assert_matches(&received, &json!({ "modifiedBy": by, "modifiedAt": at }));
    let removed = t.undo(ALICE, &created["meta"]["opId"]);
    assert_eq!(removed["items"][0]["type"], "annotations.delete");
    assert_eq!(t.shown_all(&key), vec![None, None]);
}

#[test]
fn undo_with_checked_delivery_undoing_a_move_leaves_the_creator_free_to_undo_the_creation() {
    undoing_a_move_leaves_the_creator_free_to_undo_the_creation(Delivery::Checked);
}

#[test]
fn undo_with_trusted_delivery_undoing_a_move_leaves_the_creator_free_to_undo_the_creation() {
    undoing_a_move_leaves_the_creator_free_to_undo_the_creation(Delivery::Trusted);
}

#[test]
fn undo_of_create_keeps_a_peer_edit() {
    for mode in MODES {
        for patch in [moved(), json!({ "contents": "Keep" })] {
            let mut t = Undo::open(2, mode);
            let (created, _, peer, key) = t.create_square();
            let sent = patch.clone();
            t.send(BOB, move |doc, _| doc.update(&peer, sent).expect("update"));
            t.expect_skipped(&created["meta"]["opId"]);
            for row in t.shown_all(&key) {
                assert_matches(&row.expect("shown"), &patch);
            }
        }
    }
}

#[test]
fn a_change_to_the_modification_date_alone_still_prevents_removal() {
    for mode in MODES {
        let mut t = Undo::open(2, mode);
        let (created, _, _, key) = t.create_square();
        let snapshot = t.net.devices[BOB].snapshot().unwrap();
        let record = &snapshot.records[0];
        let modified_at = "2018-01-01T10:00:00Z";
        let mut data = record.data().cloned().unwrap();
        data.insert("modifiedAt".into(), json!(modified_at));
        let dated = record
            .with("rev", json!({ "n": record.rev().unwrap().n + 1.0, "session": "remote" }))
            .with("data", Value::Object(data));
        let mut change = snapshot.clone();
        change.records = vec![dated.clone()];
        let options = match mode {
            Delivery::Checked => epdf_engine::features::sync::client::SyncApplyOptions {
                author: Some(json!({ "identity": { "userId": "user-0" }, "scope": ["*"] })),
                ..Default::default()
            },
            Delivery::Trusted => Default::default(),
        };
        let received = t.net.devices[ALICE]
            .apply_input(
                &epdf_engine::features::sync::client::SyncChangeInput::Snapshot(change),
                &options,
            )
            .unwrap();
        assert_eq!(received.applied, vec![dated]);
        t.expect_skipped(&created["meta"]["opId"]);
        assert_matches(
            t.shown_all(&key)[0].as_ref().unwrap(),
            &json!({ "modifiedAt": modified_at }),
        );
    }
}

#[test]
fn undo_of_create_keeps_a_reply_even_after_its_author_undoes_a_move() {
    for mode in MODES {
        let mut t = Undo::open(2, mode);
        let (created, _, peer, key) = t.create_square();
        let to = peer.clone();
        t.send(BOB, move |doc, page| {
            doc.create(
                page,
                json!({ "subtype": "text", "rect": icon_rect(100.0, 100.0), "contents": "Reply",
                "reply": { "to": to } }),
            )
            .expect("reply")
        });
        let moved = t.send(BOB, |doc, _| doc.update(&peer, moved()).expect("move"));
        t.undo(BOB, &moved["meta"]["opId"]);
        t.expect_skipped(&created["meta"]["opId"]);
        for row in t.shown_all(&key) {
            assert_matches(&row.unwrap(), &json!({ "contents": "Before" }));
        }
        let page = t.net.page.clone();
        for doc in &mut t.net.devices {
            assert!(doc.list(&page).iter().any(|a| a["contents"] == "Reply"));
        }
    }
}

#[test]
fn a_restored_annotation_can_be_deleted_again_after_a_peer_undoes_a_move() {
    for mode in MODES {
        let mut t = Undo::open(2, mode);
        let (_, reference, _, key) = t.create_square();
        let deleted = t.send(ALICE, |doc, _| doc.delete(&reference).expect("delete"));
        let restored = t.undo(ALICE, &deleted["meta"]["opId"]);
        let peer = t.ref_of(BOB, &key);
        let moved = t.send(BOB, |doc, _| doc.update(&peer, moved()).expect("move"));
        t.undo(BOB, &moved["meta"]["opId"]);
        let redone = t.undo(ALICE, &restored["meta"]["opId"]);
        assert_eq!(redone["items"][0]["type"], "annotations.delete");
        assert_eq!(t.shown_all(&key), vec![None, None]);
    }
}

#[test]
fn an_earlier_update_undoes_from_the_saved_appearance_after_a_peer_undoes_a_move() {
    for mode in MODES {
        let mut t = Undo::open(2, mode);
        let (_, reference, peer, key) = t.create_square();
        let edited = t.send(ALICE, |doc, _| {
            doc.update(&reference, json!({ "contents": "After" })).expect("edit")
        });
        let moved = t.send(BOB, |doc, _| doc.update(&peer, moved()).expect("move"));
        t.undo(BOB, &moved["meta"]["opId"]);
        let reverted = t.undo(ALICE, &edited["meta"]["opId"]);
        assert_eq!(reverted["items"][0]["type"], "annotations.update");
        assert_eq!(reverted["items"][0]["appearance"]["action"], "restored", "{reverted}");
        for row in t.shown_all(&key) {
            assert_matches(&row.unwrap(), &json!({ "contents": "Before" }));
        }
    }
}

#[test]
fn the_creator_can_undo_their_own_move_and_creation_in_succession() {
    for mode in MODES {
        let mut t = Undo::open(2, mode);
        let (created, reference, _, key) = t.create_square();
        let moved = t.send(ALICE, |doc, _| doc.update(&reference, moved()).expect("move"));
        t.undo(ALICE, &moved["meta"]["opId"]);
        t.undo(ALICE, &created["meta"]["opId"]);
        assert_eq!(t.shown_all(&key), vec![None, None]);
    }
}

// ── popup undo ──────────────────────────────────────────────────────────

struct Note {
    key: SyncKey,
}

impl Undo {
    fn create_note(&mut self, contents: &str, open: Option<bool>) -> Note {
        let mut data =
            json!({ "subtype": "text", "rect": icon_rect(100.0, 100.0), "contents": contents });
        if let Some(open) = open {
            data["open"] = json!(open);
        }
        let made = self.send(ALICE, move |doc, page| doc.create(page, data).expect("note"));
        let key = self.key_of(ALICE, &made["annotation"]["ref"]);
        Note { key }
    }

    fn note_ref(&mut self, note: &Note, device: usize) -> Value {
        self.ref_of(device, &note.key)
    }

    fn note_shown(&mut self, note: &Note, device: usize) -> Option<Value> {
        let text = encode_sync_key(&note.key);
        self.net.shown(device, &text)
    }

    fn create_popup(&mut self, note: &Note, open: bool) -> SyncKey {
        let parent = self.note_ref(note, ALICE);
        let made = self.send(ALICE, move |doc, page| {
            doc.create(page, json!({ "subtype": "popup", "rect": { "x": 150, "y": 120, "width": 100, "height": 70 },
                "parent": parent, "open": open }))
                .expect("popup")
        });
        self.key_of(ALICE, &made["annotation"]["ref"])
    }

    fn edit_and_undo(&mut self, note: &Note) {
        let target = self.note_ref(note, CAROL);
        let edited = self.send(CAROL, move |doc, _| {
            doc.update(&target, json!({ "contents": "Temporary" })).expect("edit")
        });
        self.undo(CAROL, &edited["meta"]["opId"]);
        let by = if self.net.mode == Delivery::Checked { "user-2" } else { "user-0" };
        assert_matches(&self.note_shown(note, BOB).unwrap(), &json!({ "modifiedBy": by }));
    }

    fn last_sent_keys(&self, device: usize) -> Vec<SyncKey> {
        let sent = self.net.sent[device].borrow();
        sent.last().unwrap().records.iter().map(|record| record.key().unwrap().clone()).collect()
    }
}

fn with_popup(shown: &Value, popup: Value) -> Value {
    let mut shown = shown.clone();
    shown["popup"] = popup;
    shown
}

#[test]
fn restoring_a_popup_restores_only_the_link_and_sends_no_edit_to_the_note() {
    for mode in MODES {
        let mut t = Undo::open(3, mode);
        let note = t.create_note("First", None);
        let popup = t.create_popup(&note, false);
        let on_bob = t.ref_of(BOB, &popup);
        let deleted = t.send(BOB, move |doc, _| doc.delete(&on_bob).expect("delete"));
        t.edit_and_undo(&note);
        let before = t.note_shown(&note, BOB).unwrap();
        let restored = t.undo(BOB, &deleted["meta"]["opId"]);
        assert_eq!(restored["items"][0]["type"], "annotations.restore");
        assert_eq!(t.last_sent_keys(BOB), vec![popup.clone()]);
        let link = json!({ "key": encode_sync_key(&popup) });
        assert_eq!(t.note_shown(&note, BOB).unwrap(), with_popup(&before, link.clone()));
        let redo = t.undo(BOB, &restored["meta"]["opId"]);
        assert_eq!(t.note_shown(&note, BOB).unwrap(), before);
        t.undo(BOB, &redo["meta"]["opId"]);
        for device in [ALICE, BOB, CAROL] {
            assert_matches(&t.note_shown(&note, device).unwrap(), &json!({ "popup": link }));
        }
    }
}

#[test]
fn undo_and_redo_of_a_popup_move_keep_both_editors() {
    for mode in MODES {
        for (from, to) in [(false, Some(false)), (true, None), (false, Some(true))] {
            let mut t = Undo::open(3, mode);
            let first = t.create_note("First", Some(from));
            let second = t.create_note("Second", to);
            let popup = t.create_popup(&first, from);
            let on_bob = t.ref_of(BOB, &popup);
            let second_on_bob = t.note_ref(&second, BOB);
            let moved = t.send(BOB, move |doc, _| {
                doc.update(&on_bob, json!({ "parent": second_on_bob })).expect("move")
            });
            t.edit_and_undo(&first);
            t.edit_and_undo(&second);
            let before = [t.note_shown(&first, BOB).unwrap(), t.note_shown(&second, BOB).unwrap()];
            let restored = t.undo(BOB, &moved["meta"]["opId"]);
            let link = json!({ "key": encode_sync_key(&popup) });
            assert_eq!(t.note_shown(&first, BOB).unwrap(), with_popup(&before[0], link));
            let open = to.unwrap_or(false);
            let keys = t.last_sent_keys(BOB);
            if from == open {
                assert_eq!(keys, vec![popup.clone()]);
            } else {
                assert_eq!(keys, vec![popup.clone(), second.key.clone()]);
            }
            let mut expected = with_popup(&before[1], Value::Null);
            expected["open"] = json!(open);
            assert_eq!(t.note_shown(&second, BOB).unwrap(), expected);
            for device in [ALICE, BOB, CAROL] {
                assert_matches(
                    &t.note_shown(&second, device).unwrap(),
                    &json!({ "popup": null, "open": open }),
                );
            }
            t.undo(BOB, &restored["meta"]["opId"]);
            assert_eq!(
                [t.note_shown(&first, BOB).unwrap(), t.note_shown(&second, BOB).unwrap()],
                before
            );
        }
    }
}

/// A popup's create that opened or closed its note, undone: the undo deletes
/// the popup and takes `/Popup` off the note, and leaves the note's `/Open`
/// as the create set it, so it has no note edit to send. Every device shows
/// the same note, and each one's records say what its file says. The redo
/// brings the popup back on every device.
#[test]
fn undoing_a_popups_create_that_changed_its_notes_open_leaves_the_devices_the_same() {
    for mode in MODES {
        for (note_open, popup_open) in [(None, true), (Some(false), true), (Some(true), false)] {
            let label = format!("{mode:?}, note {note_open:?}, popup {popup_open}");
            let mut t = Undo::open(2, mode);
            let note_key = t.create_note("question", note_open).key;
            let note_ref = t.ref_of(ALICE, &note_key);
            let popup = json!({ "subtype": "popup", "rect": { "x": 300, "y": 300, "width": 120, "height": 60 },
                "parent": note_ref, "open": popup_open });
            let popup = t.send(ALICE, |doc, page| doc.create(page, popup).expect("popup"));
            let popup_key = t.key_of(ALICE, &popup["annotation"]["ref"]);

            let undo = t.undo(ALICE, &popup["meta"]["opId"]);
            assert_eq!(undo["items"][0]["type"], "annotations.delete", "{label}: {undo}");
            assert_eq!(t.shown_all(&popup_key), vec![None, None], "{label}");
            for (device, shown) in t.shown_all(&note_key).into_iter().enumerate() {
                let shown = shown.expect("the note stays");
                assert_eq!(shown["open"], json!(popup_open), "{label}, device {device}");
                assert_eq!(shown["popup"], Value::Null, "{label}, device {device}");
            }
            t.net.expect_converged(&label);
            let page = t.net.page.clone();
            for doc in &mut t.net.devices {
                let records = doc.snapshot().expect("snapshot").records;
                let record =
                    record_at(&records, &encode_sync_key(&note_key)).expect("the note's record");
                assert_eq!(record.data().expect("data")["open"], json!(popup_open), "{label}");
                doc.expect_visible_records(&page);
            }

            let redo = t.undo(ALICE, &undo["meta"]["opId"]);
            assert_eq!(redo["items"][0]["type"], "annotations.restore", "{label}: {redo}");
            for shown in t.shown_all(&note_key) {
                let shown = shown.expect("the note");
                assert_eq!(shown["open"], json!(popup_open), "{label}");
                assert_ne!(shown["popup"], Value::Null, "{label}");
            }
            t.net.expect_converged(&label);
        }
    }
}

/// A peer closes the note after the undo of the popup's create that opened
/// it: the note is no longer as the undo left it, so the redo is left alone
/// and the peer's edit stays on both devices.
#[test]
fn the_redo_of_a_popups_create_leaves_a_peers_open_edit_alone() {
    for mode in MODES {
        let mut t = Undo::open(2, mode);
        let note = t.create_note("question", Some(false));
        let parent = t.note_ref(&note, ALICE);
        let popup = json!({ "subtype": "popup", "rect": { "x": 300, "y": 300, "width": 120, "height": 60 },
            "parent": parent, "open": true });
        let popup = t.send(ALICE, |doc, page| doc.create(page, popup).expect("popup"));
        let undo = t.undo(ALICE, &popup["meta"]["opId"]);
        let peer = t.note_ref(&note, BOB);
        assert_eq!(t.note_shown(&note, BOB).expect("the note")["open"], json!(true), "{mode:?}");
        t.send(BOB, move |doc, _| doc.update(&peer, json!({ "open": false })).expect("close"));
        t.expect_skipped(&undo["meta"]["opId"]);
        for device in [ALICE, BOB] {
            let shown = t.note_shown(&note, device).expect("the note");
            assert_eq!(shown["open"], json!(false), "{mode:?}");
            assert_eq!(shown["popup"], Value::Null, "{mode:?}");
        }
        t.net.expect_converged("after the redo");
    }
}
