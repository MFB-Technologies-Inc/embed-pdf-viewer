//! Port of `packages/engine/core/test/sync/gate.test.ts`.
//!
//! The sync gate with no server: devices that each set their own `n` and
//! receive one another's records in any order, some of them twice, end with
//! the same annotations and the same waiting records, and with what the
//! records alone say they should.
//!
//! A failing random run names its seed: `SYNC_GATE_SEED=<seed>` runs that
//! one again, `SYNC_GATE_RUNS=<count>` runs a batch of new ones. The random
//! numbers are upstream's mulberry32 drawn in upstream's order, so a seed is
//! the same run in both.

use std::collections::HashSet;
use std::rc::Rc;

use serde_json::{Value, json};

use super::devices::{
    CreateSpec, DeliveryOdds, Message, MessageKind, NetworkOptions, Random, SimAnnotation,
    SimChange, SimDevice, SyncNetwork, differences, disagreements, disagreements_among,
    file_annotations, page_a, page_b, random_name, random_run, ref_key, truthy, with_seed,
};
use crate::auth::scope::permission_flags::permission_flags_of;
use crate::sync::rights::{Identity, SyncAuthor, SyncAuthorContext};
use crate::sync::{SyncDropReason, SyncKey, SyncRecord};

/// Upstream's fixed seeds for the gate with no server.
const FIXED_SEEDS: [u32; 30] = [
    1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 42, 99, 1234, 4321,
    65535, 20261206, 31337, 271828, 314159, 8675309,
];

/// The seeds to run (`seedsToRun`): `SYNC_GATE_SEED` alone, or the fixed
/// seeds and `SYNC_GATE_RUNS` new ones.
pub(super) fn seeds_to_run(fixed: &[u32]) -> Vec<u32> {
    if let Some(one) = std::env::var("SYNC_GATE_SEED").ok().filter(|one| !one.is_empty()) {
        return vec![one.trim().parse().expect("SYNC_GATE_SEED is a whole number")];
    }
    let runs: usize =
        std::env::var("SYNC_GATE_RUNS").ok().and_then(|runs| runs.trim().parse().ok()).unwrap_or(0);
    let mut seeds = fixed.to_vec();
    for _ in 0..runs {
        use std::hash::{BuildHasher, Hasher};
        let entropy = std::collections::hash_map::RandomState::new().build_hasher().finish();
        seeds.push((entropy % (1 << 31)) as u32);
    }
    if runs > 0 {
        eprintln!("sync gate seeds: {seeds:?}");
    }
    seeds
}

const NOTE: &str = "named:3:file-note";
const NOTE_POPUP: &str = "base:3:obj:11";
const REPLY: &str = "named:3:file-reply";
const SQUARE: &str = "base:3:obj:12";

/// Messages from device `from` first, then the rest oldest first
/// (`firstFrom`).
pub(super) fn first_from(from: usize) -> impl FnMut(&[Message]) -> usize {
    move |messages| {
        messages
            .iter()
            .position(|message| matches!(message.kind, MessageKind::Records { from: sender, .. } if sender == from))
            .unwrap_or(0)
    }
}

fn key_of(change: &SimChange) -> String {
    change.records[0].key_text().unwrap().to_owned()
}

fn field(device: &SimDevice, key: &str, name: &str) -> Option<Value> {
    device.annotation_at(key).map(|annotation| annotation.get(name).cloned().unwrap_or(Value::Null))
}

fn shown(device: &SimDevice, key: &str) -> bool {
    device.annotation_at(key).is_some()
}

fn contents(device: &SimDevice, key: &str) -> Option<Value> {
    field(device, key, "contents")
}

fn square() -> CreateSpec {
    CreateSpec { subtype: Some("square".into()), ..CreateSpec::default() }
}

fn text() -> CreateSpec {
    CreateSpec { subtype: Some("text".into()), ..CreateSpec::default() }
}

fn reply_to(key: &str) -> CreateSpec {
    CreateSpec { reply_to: Some(key.into()), ..CreateSpec::default() }
}

fn popup_of(key: &str) -> CreateSpec {
    CreateSpec { popup_of: Some(key.into()), ..CreateSpec::default() }
}

fn repeat(odds: f64) -> DeliveryOdds {
    DeliveryOdds { repeat: odds, refuse: 0.0 }
}

fn waiting_keys(device: &SimDevice) -> Vec<String> {
    device.state.waiting.keys().cloned().collect()
}

// ts: packages/engine/core/test/sync/gate.test.ts:61
#[test]
fn no_server_ends_every_device_the_same_after_random_edits_delivered_in_any_order_some_twice() {
    for seed in seeds_to_run(&FIXED_SEEDS) {
        with_seed(seed, |random| {
            let mut network = SyncNetwork::with_devices(2 + random.int(3));
            let edits = 40 + random.int(60);
            random_run(&mut network, random, edits, repeat(0.25));
            network.expect_converged();
        });
    }
}

// ts: packages/engine/core/test/sync/gate.test.ts:71
#[test]
fn two_devices_change_one_annotation_the_later_revision_stands_on_both() {
    let mut network = SyncNetwork::with_devices(2);
    network.edit(0, |device| device.update(NOTE, vec![("contents", json!("from a"))]));
    network.edit(1, |device| device.update(NOTE, vec![("contents", json!("from b"))]));
    network.deliver_all(&mut Random::new(1), DeliveryOdds::default());
    network.expect_converged();
    // Both wrote n = 1; the greater session stands.
    assert_eq!(contents(&network.devices[0], NOTE), Some(json!("from b")));
    assert_eq!(contents(&network.devices[1], NOTE), Some(json!("from b")));
}

// ts: packages/engine/core/test/sync/gate.test.ts:83
#[test]
fn an_edit_against_a_delete_whichever_is_later_stands_on_every_device_in_either_order() {
    for (editor, deleter) in [(0, 1), (1, 0)] {
        for seed in [1, 2, 3, 4] {
            with_seed(seed, |random| {
                let mut network = SyncNetwork::with_devices(3);
                network.edit(editor, |device| {
                    device.update(NOTE, vec![("contents", json!("edited"))])
                });
                network.edit(deleter, |device| device.delete(NOTE));
                network.deliver_all(random, repeat(0.3));
                network.expect_converged();
                let shown: Vec<Option<Value>> =
                    network.devices.iter().map(|device| contents(device, NOTE)).collect();
                // Both are n = 1; session s1 is later than s0.
                let expected = if editor == 1 { Some(json!("edited")) } else { None };
                assert_eq!(shown, vec![expected; 3]);
            });
        }
    }
}

// ts: packages/engine/core/test/sync/gate.test.ts:105
#[test]
fn a_reply_that_arrives_before_its_comment_waits_for_it_then_shows() {
    let mut network = SyncNetwork::with_devices(2);
    let comment = network
        .edit(0, |device| device.create(CreateSpec { named: Some(true), ..text() }))
        .unwrap();
    let comment_key = key_of(&comment);
    let reply = network.edit(0, |device| device.create(reply_to(&comment_key))).unwrap();
    let reply_key = key_of(&reply);

    let (first, second) = (network.pending[0].clone(), network.pending[1].clone());
    let early = network.deliver(&second, false, false).unwrap();
    let waiting: Vec<&str> =
        early.waiting.iter().map(|record| record.key_text().unwrap()).collect();
    assert_eq!(waiting, vec![reply_key.as_str()]);
    assert!(!shown(&network.devices[1], &reply_key));
    let late = network.deliver(&first, false, false).unwrap();
    let applied: Vec<&str> = late.applied.iter().map(|record| record.key_text().unwrap()).collect();
    assert_eq!(applied, vec![comment_key.as_str()]);
    assert!(shown(&network.devices[1], &reply_key));
    network.expect_converged();
}

// ts: packages/engine/core/test/sync/gate.test.ts:122
#[test]
fn a_reply_against_a_delete_of_its_comment_waits_on_every_device_and_an_undo_of_the_delete_brings_both_back()
 {
    for seed in [1, 2, 3, 4, 5] {
        with_seed(seed, |random| {
            let mut network = SyncNetwork::with_devices(3);
            let comment = network.edit(0, |device| device.create(text())).unwrap();
            let comment_key = key_of(&comment);
            network.deliver_all(random, DeliveryOdds::default());
            network.edit(0, |device| device.delete(&comment_key));
            let reply = network.edit(1, |device| device.create(reply_to(&comment_key))).unwrap();
            let reply_key = key_of(&reply);
            network.deliver_all(random, repeat(0.3));
            network.expect_converged();
            for device in &network.devices {
                assert!(!shown(device, &comment_key));
                assert!(waiting_keys(device).contains(&reply_key));
            }

            network.edit(0, |device| device.undo());
            network.deliver_all(random, repeat(0.3));
            network.expect_converged();
            for device in &network.devices {
                assert!(shown(device, &comment_key));
                assert!(shown(device, &reply_key));
            }
        });
    }
}

// ts: packages/engine/core/test/sync/gate.test.ts:150
#[test]
fn an_undo_of_a_delete_brings_back_what_went_with_it_as_it_stands_now() {
    let mut network = SyncNetwork::with_devices(2);
    network.edit(0, |device| device.delete(NOTE));
    network.deliver_all(&mut Random::new(1), DeliveryOdds::default());
    // The reply and the popup wait for the note; one is changed while it
    // waits.
    network.edit(1, |device| device.create(popup_of("named:7:file-square")));
    network.deliver_all(&mut Random::new(1), DeliveryOdds::default());
    network.edit(0, |device| device.undo());
    network.deliver_all(&mut Random::new(2), DeliveryOdds::default());
    network.expect_converged();
    for device in &network.devices {
        assert!(shown(device, NOTE));
        assert!(shown(device, REPLY));
        assert!(shown(device, NOTE_POPUP));
    }
}

// ts: packages/engine/core/test/sync/gate.test.ts:167
#[test]
fn two_popups_for_one_annotation_the_one_whose_key_sorts_first_shows_the_other_waits() {
    for seed in [1, 2, 3] {
        with_seed(seed, |random| {
            let mut network = SyncNetwork::with_devices(3);
            let made = network.edit(0, |device| device.create(square())).unwrap();
            let square_key = key_of(&made);
            network.deliver_all(random, DeliveryOdds::default());
            let popups: Vec<String> = [0, 1]
                .into_iter()
                .map(|index| {
                    let made = network
                        .edit(index, |device| {
                            device.create(CreateSpec { named: Some(true), ..popup_of(&square_key) })
                        })
                        .unwrap();
                    key_of(&made)
                })
                .collect();
            network.deliver_all(random, repeat(0.3));
            network.expect_converged();
            let mut sorted = popups.clone();
            sorted.sort();
            let (winner, loser) = (&sorted[0], &sorted[1]);
            for device in &network.devices {
                assert!(shown(device, winner));
                assert!(!shown(device, loser));
                assert!(waiting_keys(device).contains(loser));
            }

            // Once the shown one is deleted, the other takes its place.
            network.edit(2, |device| device.delete(winner));
            network.deliver_all(random, repeat(0.3));
            network.expect_converged();
            for device in &network.devices {
                assert!(shown(device, loser));
            }
        });
    }
}

// ts: packages/engine/core/test/sync/gate.test.ts:198
#[test]
fn a_popup_that_came_with_the_file_stands_before_one_made_since_whatever_their_keys() {
    let file: Vec<SimAnnotation> = file_annotations()
        .into_iter()
        .map(|mut annotation| {
            if annotation["subtype"] == json!("popup") {
                annotation.insert("nm".into(), json!("zzz-file-popup"));
            }
            annotation
        })
        .collect();
    let file_popup = "named:3:zzz-file-popup";
    let mut network = SyncNetwork::new(NetworkOptions {
        devices: 3,
        file: Some(file),
        ..NetworkOptions::default()
    });
    // s0 deletes the file's popup and makes another; s2, which hasn't seen
    // the delete, changes the file's popup later.
    network.edit(0, |device| device.delete(file_popup));
    let made = network.edit(0, |device| device.create(popup_of(NOTE))).unwrap();
    let made_key = key_of(&made);
    assert!(made_key.as_str() < file_popup);
    network.edit(2, |device| device.update(file_popup, vec![("contents", json!("kept"))]));
    network.deliver_all(&mut Random::new(3), repeat(0.3));
    network.expect_converged();
    for device in &network.devices {
        assert_eq!(contents(device, file_popup), Some(json!("kept")));
        assert!(!shown(device, &made_key));
    }
}

// ts: packages/engine/core/test/sync/gate.test.ts:219
#[test]
fn an_undo_of_a_popups_delete_comes_back_with_its_link_to_the_note_or_not_at_all() {
    type Write = fn(&mut SimDevice) -> Option<SimChange>;
    let since: [(&str, Write); 2] = [
        ("changed", |device| device.update(NOTE, vec![("contents", json!("changed"))])),
        ("another popup", |device| device.create(popup_of(NOTE))),
    ];
    // On another device: a change on the device that undoes is its last
    // step, which its undo takes back first.
    for (what, write) in since {
        let mut network = SyncNetwork::with_devices(2);
        network.edit(0, |device| device.delete(NOTE_POPUP));
        network.deliver_all(&mut Random::new(1), DeliveryOdds::default());
        network.edit(1, write);
        network.deliver_all(&mut Random::new(2), DeliveryOdds::default());
        assert!(network.edit(0, |device| device.undo()).is_none(), "{what}");
        network.deliver_all(&mut Random::new(3), DeliveryOdds::default());
        network.expect_converged();
        for device in &network.devices {
            assert!(!shown(device, NOTE_POPUP), "{what}");
            let no_popup = field(device, NOTE, "popup") == Some(Value::Null);
            assert_eq!(no_popup, what == "changed", "{what}");
        }
    }
    // The note as the delete left it: the popup comes back linked, on every
    // device.
    let mut network = SyncNetwork::with_devices(2);
    network.edit(0, |device| device.delete(NOTE_POPUP));
    network.deliver_all(&mut Random::new(1), DeliveryOdds::default());
    assert!(network.edit(0, |device| device.undo()).is_some());
    network.deliver_all(&mut Random::new(2), DeliveryOdds::default());
    network.expect_converged();
    for device in &network.devices {
        assert_eq!(field(device, NOTE, "popup"), field(device, NOTE_POPUP, "ref"));
    }
}

// ts: packages/engine/core/test/sync/gate.test.ts:255
#[test]
fn a_note_opened_while_its_popup_is_moved_keeps_both_the_flag_is_in_the_notes_record_only() {
    for seed in [1, 2, 3] {
        with_seed(seed, |random| {
            let mut network = SyncNetwork::with_devices(3);
            let opened = network.edit(0, |device| device.set_open(NOTE, true)).unwrap();
            let keys: Vec<&str> =
                opened.records.iter().map(|record| record.key_text().unwrap()).collect();
            assert_eq!(keys, vec![NOTE]);
            let rect = json!({ "x": 300, "y": 300, "width": 20, "height": 10 });
            let moved = network
                .edit(1, |device| device.update(NOTE_POPUP, vec![("rect", rect.clone())]))
                .unwrap();
            assert!(!moved.records[0].data().unwrap().contains_key("open"));
            network.deliver_all(random, repeat(0.3));
            network.expect_converged();
            for device in &network.devices {
                assert_eq!(field(device, NOTE, "open"), Some(json!(true)));
                assert_eq!(field(device, NOTE_POPUP, "open"), Some(json!(true)));
                assert_eq!(field(device, NOTE_POPUP, "rect"), Some(rect.clone()));
            }
        });
    }
}

// ts: packages/engine/core/test/sync/gate.test.ts:281
#[test]
fn a_removed_name_keeps_its_key_the_record_has_no_name_and_every_device_finds_the_annotation_by_its_key()
 {
    let mut network = SyncNetwork::with_devices(3);
    let made = network
        .edit(0, |device| device.create(CreateSpec { named: Some(true), ..square() }))
        .unwrap();
    let key = key_of(&made);
    // s2 hears of it only once its name is gone.
    network.deliver_to_oldest_first(1);
    network.pending.retain(|message| !matches!(message.kind, MessageKind::Records { to: 2, .. }));
    let removed = network.edit(0, |device| device.remove_name(&key)).unwrap();
    assert_eq!(key_of(&removed), key);
    assert_eq!(removed.records[0].data().unwrap()["nm"], Value::Null);
    network.deliver_all(&mut Random::new(4), DeliveryOdds::default());
    network.edit(2, |device| device.update(&key, vec![("contents", json!("still found"))]));
    network.deliver_all(&mut Random::new(5), DeliveryOdds::default());
    network.expect_converged();
    for device in &network.devices {
        assert_eq!(field(device, &key, "nm"), Some(Value::Null));
        assert_eq!(contents(device, &key), Some(json!("still found")));
    }
}

// ts: packages/engine/core/test/sync/gate.test.ts:303
#[test]
fn a_new_name_is_a_change_under_the_same_key_the_annotation_keeps_its_popup_and_its_reply_on_every_device()
 {
    let mut network = SyncNetwork::with_devices(2);
    let renamed = network.edit(0, |device| device.rename(NOTE, Some("new-name".into()))).unwrap();
    let keys: Vec<&str> = renamed.records.iter().map(|record| record.key_text().unwrap()).collect();
    assert_eq!(keys, vec![NOTE]);
    network.deliver_all(&mut Random::new(6), DeliveryOdds::default());
    network.expect_converged();
    for device in &network.devices {
        assert_eq!(field(device, NOTE, "nm"), Some(json!("new-name")));
        assert_eq!(field(device, NOTE_POPUP, "parent"), field(device, NOTE, "ref"));
        let reply_to = device.annotation_at(REPLY).unwrap()["reply"]["to"].clone();
        assert_eq!(Some(reply_to), field(device, NOTE, "ref"));
    }
}

// ts: packages/engine/core/test/sync/gate.test.ts:316
#[test]
fn a_name_changed_while_a_reply_to_the_annotation_is_made_elsewhere_the_reply_shows_on_every_device_in_either_order()
 {
    for first in [0, 1] {
        let mut network = SyncNetwork::with_devices(3);
        network.edit(0, |device| device.rename(NOTE, Some("new-name".into())));
        let reply = network.edit(1, |device| device.create(reply_to(NOTE))).unwrap();
        let reply_key = key_of(&reply);
        network.deliver_to(2, first_from(first));
        network.deliver_all(&mut Random::new(20 + first as u32), DeliveryOdds::default());
        network.expect_converged();
        for device in &network.devices {
            let note = device.annotation_at(NOTE).unwrap();
            assert_eq!(note["nm"], json!("new-name"));
            assert_eq!(device.annotation_at(&reply_key).unwrap()["reply"]["to"], note["ref"]);
        }
    }
}

// ts: packages/engine/core/test/sync/gate.test.ts:333
#[test]
fn two_devices_that_give_two_annotations_one_name_by_a_new_name_both_keep_it_each_under_its_own_key()
 {
    let mut network = SyncNetwork::with_devices(3);
    network.edit(0, |device| device.rename(NOTE, Some("one-name".into())));
    network.edit(1, |device| device.rename(SQUARE, Some("one-name".into())));
    network.deliver_all(&mut Random::new(22), DeliveryOdds::default());
    network.expect_converged();
    for device in &network.devices {
        assert_eq!(field(device, NOTE, "nm"), Some(json!("one-name")));
        assert_eq!(field(device, SQUARE, "nm"), Some(json!("one-name")));
    }
    // A local write still refuses a name another annotation on the page
    // has.
    assert!(network.devices[2].rename(REPLY, Some("one-name".into())).is_none());
    assert!(
        network.devices[2].create(CreateSpec { nm: Some("one-name".into()), ..square() }).is_none()
    );
}

// ts: packages/engine/core/test/sync/gate.test.ts:348
#[test]
fn two_devices_that_give_two_annotations_one_name_by_a_create_both_keep_it_each_under_a_key_the_engine_minted()
 {
    let mut network = SyncNetwork::with_devices(3);
    let made = network
        .edit(0, |device| device.create(CreateSpec { nm: Some("same".into()), ..square() }))
        .unwrap();
    let circle = network
        .edit(1, |device| {
            device.create(CreateSpec {
                subtype: Some("circle".into()),
                nm: Some("same".into()),
                ..CreateSpec::default()
            })
        })
        .unwrap();
    let keys = [key_of(&made), key_of(&circle)];
    assert_eq!(keys, ["named:3:s0-1", "named:3:s1-1"]);
    network.deliver_all(&mut Random::new(26), DeliveryOdds::default());
    network.expect_converged();
    for device in &network.devices {
        let names: Vec<Option<Value>> = keys.iter().map(|key| field(device, key, "nm")).collect();
        assert_eq!(names, vec![Some(json!("same")), Some(json!("same"))]);
    }
    assert!(
        network.devices[2].create(CreateSpec { nm: Some("same".into()), ..square() }).is_none()
    );
}

// ts: packages/engine/core/test/sync/gate.test.ts:362
#[test]
fn a_note_and_a_square_made_with_one_name_at_the_same_moment_both_are_kept_and_the_notes_popup_ends_the_same()
 {
    let mut network = SyncNetwork::with_devices(2);
    let note = network
        .edit(0, |device| device.create(CreateSpec { nm: Some("same".into()), ..text() }))
        .unwrap();
    let note_key = key_of(&note);
    network.edit(0, |device| device.set_open(&note_key, true));
    network
        .edit(0, |device| device.create(CreateSpec { named: Some(false), ..popup_of(&note_key) }));
    let made = network
        .edit(1, |device| device.create(CreateSpec { nm: Some("same".into()), ..square() }))
        .unwrap();
    network.deliver_all(&mut Random::new(27), DeliveryOdds::default());
    network.expect_converged();
    for device in &network.devices {
        let shown = device.annotation_at(&note_key).unwrap();
        assert_eq!(shown["subtype"], json!("text"));
        assert_eq!(device.annotations[&ref_key(&shown["popup"])]["open"], json!(true));
        assert_eq!(field(device, &key_of(&made), "nm"), Some(json!("same")));
    }
}

// ts: packages/engine/core/test/sync/gate.test.ts:379
#[test]
fn a_create_with_a_name_the_app_picked_gets_a_key_the_engine_minted_and_one_with_a_name_the_engine_minted_is_keyed_by_it()
 {
    let mut network = SyncNetwork::with_devices(2);
    let picked = network
        .edit(0, |device| device.create(CreateSpec { nm: Some("picked".into()), ..square() }))
        .unwrap();
    assert_eq!(
        picked.records[0].key(),
        Some(&SyncKey::Named { page: page_a(), name: "s0-1".into() })
    );
    assert_eq!(picked.records[0].data().unwrap()["nm"], json!("picked"));
    let minted = network.edit(0, |device| device.create(square())).unwrap();
    assert_eq!(
        minted.records[0].key(),
        Some(&SyncKey::Named { page: page_a(), name: "s0-2".into() })
    );
    assert_eq!(minted.records[0].data().unwrap()["nm"], json!("s0-2"));
    network.deliver_all(&mut Random::new(28), DeliveryOdds::default());
    network.expect_converged();
    assert_eq!(field(&network.devices[1], "named:3:s0-1", "nm"), Some(json!("picked")));
}

// ts: packages/engine/core/test/sync/gate.test.ts:392
#[test]
fn a_create_with_the_name_of_a_deleted_key_gets_a_key_of_its_own_and_the_deleted_key_stays_deleted()
{
    let mut network = SyncNetwork::with_devices(2);
    network.edit(0, |device| device.delete(REPLY));
    network.deliver_all(&mut Random::new(23), DeliveryOdds::default());
    let made = network
        .edit(1, |device| device.create(CreateSpec { nm: Some("file-reply".into()), ..square() }))
        .unwrap();
    let key = key_of(&made);
    assert_ne!(key, REPLY);
    assert_eq!(made.records[0].data().unwrap()["nm"], json!("file-reply"));
    network.deliver_all(&mut Random::new(23), DeliveryOdds::default());
    network.expect_converged();
    for device in &network.devices {
        assert!(!shown(device, REPLY));
        assert!(device.snapshot()["deleted"].get(REPLY).is_some());
        assert_eq!(field(device, &key, "nm"), Some(json!("file-reply")));
    }
}

// ts: packages/engine/core/test/sync/gate.test.ts:411
#[test]
fn an_undo_of_a_new_name_is_a_change_back_under_the_same_key_and_keeps_what_was_linked_to_it_since()
{
    let mut network = SyncNetwork::with_devices(3);
    network.edit(0, |device| device.rename(NOTE, Some("new-name".into())));
    network.deliver_all(&mut Random::new(24), DeliveryOdds::default());
    let reply = network.edit(1, |device| device.create(reply_to(NOTE))).unwrap();
    let reply_key = key_of(&reply);
    // The engine's undo of an update is an update back: the old name, under
    // the same key.
    let undone = network.edit(0, |device| device.rename(NOTE, Some("file-note".into()))).unwrap();
    let keys: Vec<&str> = undone.records.iter().map(|record| record.key_text().unwrap()).collect();
    assert_eq!(keys, vec![NOTE]);
    network.deliver_all(&mut Random::new(25), DeliveryOdds::default());
    network.expect_converged();
    for device in &network.devices {
        let note = device.annotation_at(NOTE).unwrap();
        assert_eq!(note["nm"], json!("file-note"));
        assert_eq!(device.annotation_at(&reply_key).unwrap()["reply"]["to"], note["ref"]);
    }
}

// --- the sync gate with authors

const SELF_ONLY: [&str; 3] =
    ["doc.annotate.modify", "annotations:update:self", "annotations:delete:self"];

fn context_of(
    user_id: Option<&str>,
    display_name: &str,
    scope: &[&str],
    name_prefix: Option<&str>,
) -> SyncAuthorContext {
    SyncAuthorContext {
        author: SyncAuthor {
            identity: Identity {
                user_id: user_id.map(str::to_owned),
                display_name: Some(display_name.into()),
                ..Identity::default()
            },
            scope: scope.iter().map(|scope| scope.to_string()).collect(),
            name_prefix: name_prefix.map(str::to_owned),
        },
        permission_flags: permission_flags_of(None),
        protection: None,
    }
}

fn ben() -> SyncAuthorContext {
    context_of(Some("ben"), "Ben", &SELF_ONLY, Some("ben-"))
}
fn mallory() -> SyncAuthorContext {
    context_of(Some("mallory"), "Mallory", &SELF_ONLY, Some("mal-"))
}
fn admin() -> SyncAuthorContext {
    context_of(Some("admin"), "Admin", &["*"], Some("adm-"))
}
fn rita() -> SyncAuthorContext {
    context_of(Some("rita"), "Rita", &SELF_ONLY, Some("rita-"))
}
fn ron() -> SyncAuthorContext {
    context_of(Some("ron"), "Ron", &SELF_ONLY, Some("ron-"))
}
fn kiosk() -> SyncAuthorContext {
    context_of(None, "Kiosk", &["*"], Some("kiosk-"))
}

fn bens_owner() -> Value {
    json!({ "author": "Ben", "userId": "ben", "createdBy": "ben", "groupId": null })
}

fn prefixes(prefixes: &[&str]) -> Vec<Option<String>> {
    prefixes.iter().map(|prefix| Some(prefix.to_string())).collect()
}

/// Ben, Mallory, an admin, and two readers. Mallory's device mints Ben's
/// names, as an attacker's would.
fn network() -> SyncNetwork {
    SyncNetwork::new(NetworkOptions {
        devices: 5,
        authors: [ben(), mallory(), admin(), rita(), ron()].into_iter().map(Some).collect(),
        prefixes: prefixes(&["ben-", "ben-", "adm-", "rita-", "ron-"]),
        ..NetworkOptions::default()
    })
}

const BEN_KEY: &str = "named:3:ben-1";

fn honest(net: &SyncNetwork) -> Vec<&SimDevice> {
    [0, 2, 3, 4].into_iter().map(|index| &net.devices[index]).collect()
}

#[track_caller]
fn expect_honest_agree(net: &SyncNetwork) {
    let problems = disagreements_among(&honest(net));
    assert!(problems.is_empty(), "{problems:#?}");
}

fn dropped_on(device: &SimDevice) -> Vec<SyncDropReason> {
    device
        .plans
        .iter()
        .flat_map(|plan| plan.result.dropped.iter().map(|drop| drop.reason))
        .collect()
}

// ts: packages/engine/core/test/sync/gate.test.ts:471
#[test]
fn a_record_under_another_authors_name_that_arrives_before_the_original_waits_then_is_dropped() {
    let mut net = network();
    let forged = net.edit(1, |device| device.create(square())).unwrap();
    assert_eq!(key_of(&forged), BEN_KEY);
    net.deliver_to_oldest_first(3);
    assert!(!shown(&net.devices[3], BEN_KEY));
    assert_eq!(net.devices[3].state.unconfirmed.get(BEN_KEY).map(Vec::len), Some(1));

    net.edit(0, |device| device.create(square()));
    net.deliver_all(&mut Random::new(7), DeliveryOdds::default());
    for device in honest(&net) {
        assert_eq!(field(device, BEN_KEY, "userId"), Some(json!("ben")));
        assert_eq!(device.state.unconfirmed.len(), 0);
    }
    expect_honest_agree(&net);
}

// ts: packages/engine/core/test/sync/gate.test.ts:488
#[test]
fn a_create_with_a_name_the_app_picked_gets_a_key_under_the_authors_prefix_and_is_applied_as_theirs_at_once()
 {
    let mut net = network();
    let made = net
        .edit(0, |device| device.create(CreateSpec { nm: Some("picked".into()), ..square() }))
        .unwrap();
    assert_eq!(key_of(&made), BEN_KEY);
    for index in [2, 3, 4] {
        net.deliver_to_oldest_first(index);
    }
    for device in honest(&net) {
        assert_eq!(field(device, BEN_KEY, "nm"), Some(json!("picked")));
        assert_eq!(field(device, BEN_KEY, "userId"), Some(json!("ben")));
        assert_eq!(device.state.unconfirmed.len(), 0);
    }
    expect_honest_agree(&net);
}

// ts: packages/engine/core/test/sync/gate.test.ts:502
#[test]
fn a_record_under_another_authors_name_that_arrives_after_the_original_is_dropped() {
    let mut net = network();
    net.edit(0, |device| device.create(square()));
    net.deliver_all(&mut Random::new(8), DeliveryOdds::default());
    net.edit(1, |device| device.update(BEN_KEY, vec![("contents", json!("mallory was here"))]));
    net.edit(1, |device| device.delete(BEN_KEY));
    for index in [0, 2, 3, 4] {
        net.deliver_to_oldest_first(index);
    }
    for device in honest(&net) {
        assert_eq!(contents(device, BEN_KEY), Some(json!("s0 made it")));
        assert_eq!(
            dropped_on(device),
            vec![SyncDropReason::PermissionDenied, SyncDropReason::PermissionDenied]
        );
    }
}

// ts: packages/engine/core/test/sync/gate.test.ts:515
#[test]
fn an_admins_change_that_arrives_before_the_annotation_it_changes_waits_for_it_then_is_applied_as_the_admins()
 {
    let mut net = network();
    net.edit(0, |device| device.create(square()));
    net.deliver_to_oldest_first(2);
    net.edit(2, |device| device.update(BEN_KEY, vec![("contents", json!("moderated"))]));
    net.deliver_to(3, first_from(2));
    net.deliver_all(&mut Random::new(9), DeliveryOdds::default());
    for device in honest(&net) {
        assert_eq!(contents(device, BEN_KEY), Some(json!("moderated")));
        assert_eq!(field(device, BEN_KEY, "userId"), Some(json!("ben")));
        assert_eq!(field(device, BEN_KEY, "modifiedBy"), Some(json!("admin")));
    }
    expect_honest_agree(&net);
}

// ts: packages/engine/core/test/sync/gate.test.ts:531
#[test]
fn an_admins_change_later_than_the_authors_delete_brings_the_annotation_back_on_every_device_in_either_order()
 {
    let mut net = network();
    net.edit(0, |device| device.create(square()));
    net.deliver_all(&mut Random::new(10), DeliveryOdds::default());
    let deleted = net.edit(0, |device| device.delete(BEN_KEY)).unwrap();
    assert_eq!(deleted.records[0].field("owner"), Some(&bens_owner()));
    net.edit(2, |device| device.update(BEN_KEY, vec![("contents", json!("moderated"))]));
    // Rita has the delete first, Ron the admin's change.
    net.deliver_to(3, first_from(0));
    net.deliver_to(4, first_from(2));
    net.deliver_all(&mut Random::new(10), DeliveryOdds::default());
    for device in honest(&net) {
        assert_eq!(contents(device, BEN_KEY), Some(json!("moderated")));
        let who: Vec<Option<Value>> = ["userId", "author", "modifiedBy"]
            .into_iter()
            .map(|name| field(device, BEN_KEY, name))
            .collect();
        assert_eq!(who, vec![Some(json!("ben")), Some(json!("Ben")), Some(json!("admin"))]);
    }
    expect_honest_agree(&net);
}

// ts: packages/engine/core/test/sync/gate.test.ts:554
#[test]
fn a_reviewers_record_later_than_the_authors_delete_is_dropped_on_every_device_in_either_order() {
    let mut net = network();
    net.edit(0, |device| device.create(square()));
    net.deliver_all(&mut Random::new(11), DeliveryOdds::default());
    net.edit(0, |device| device.delete(BEN_KEY));
    net.edit(1, |device| device.update(BEN_KEY, vec![("contents", json!("mallory was here"))]));
    net.deliver_to(3, first_from(0));
    net.deliver_to(4, first_from(1));
    net.deliver_all(&mut Random::new(11), DeliveryOdds::default());
    for device in honest(&net) {
        assert!(!shown(device, BEN_KEY));
        assert_eq!(device.state.unconfirmed.len(), 0);
        assert_eq!(device.snapshot()["deleted"][BEN_KEY], bens_owner());
        assert!(dropped_on(device).contains(&SyncDropReason::PermissionDenied));
    }
    expect_honest_agree(&net);
}

// ts: packages/engine/core/test/sync/gate.test.ts:572
#[test]
fn checks_a_record_held_for_a_key_again_once_the_key_has_a_delete_with_an_owner() {
    let mut net = network();
    net.edit(0, |device| device.create(square()));
    net.deliver_to_oldest_first(2);
    net.edit(0, |device| device.delete(BEN_KEY));
    net.edit(2, |device| device.update(BEN_KEY, vec![("contents", json!("moderated"))]));
    // Rita gets the admin's change first: a key she has never seen, under
    // Ben's name, so it is held. Ben's delete then gives the key its owner.
    net.deliver_to(3, first_from(2));
    let rita = &net.devices[3];
    assert_eq!(contents(rita, BEN_KEY), Some(json!("moderated")));
    assert_eq!(rita.state.unconfirmed.len(), 0);
    net.deliver_all(&mut Random::new(12), DeliveryOdds::default());
    for device in honest(&net) {
        assert_eq!(contents(device, BEN_KEY), Some(json!("moderated")));
    }
    expect_honest_agree(&net);
}

// ts: packages/engine/core/test/sync/gate.test.ts:591
#[test]
fn keeps_the_owner_of_a_delete_loaded_from_rows() {
    let mut net = network();
    net.edit(0, |device| device.create(square()));
    let row = net.edit(0, |device| device.delete(BEN_KEY)).unwrap().records[0].clone();
    let made = net.sent[0].data().unwrap().clone();
    let later = |session: &str, contents: &str| -> SyncRecord {
        let mut data = made.clone();
        data.insert("contents".into(), json!(contents));
        SyncRecord::from_value(json!({
            "type": "annotation",
            "key": row.key().unwrap().to_value(),
            "rev": { "n": row.rev().unwrap().n + 1.0, "session": session },
            "data": data,
            "resources": {},
        }))
    };

    let mut loaded = SimDevice::new("loader", Rc::clone(&net.file), false, None, None);
    loaded.receive(std::slice::from_ref(&row), None);
    assert_eq!(loaded.snapshot()["deleted"][BEN_KEY], bens_owner());
    assert_eq!(
        loaded.receive(&[later("s1", "mallory was here")], Some(&mallory())).dropped.len(),
        1
    );
    assert!(!shown(&loaded, BEN_KEY));
    loaded.receive(&[later("s2", "moderated")], Some(&admin()));
    let back: Vec<Option<Value>> = ["contents", "userId", "modifiedBy"]
        .into_iter()
        .map(|name| field(&loaded, BEN_KEY, name))
        .collect();
    assert_eq!(back, vec![Some(json!("moderated")), Some(json!("ben")), Some(json!("admin"))]);
}

/// A random edit within what `context` allows (`editWithin`): an admin
/// changes anything, anyone else only their own annotations, a new name, an
/// undo and a redo included. The numbers are drawn in upstream's order.
fn edit_within(
    device: &mut SimDevice,
    context: &SyncAuthorContext,
    random: &mut Random,
) -> Option<SimChange> {
    let identity = &context.author.identity;
    let everything = context.author.scope.iter().any(|scope| scope == "*");
    let shown = device.shown_keys();
    let choice = random.int(100);
    if choice < 20 {
        let subtype = random.pick(&["square", "text"]).to_owned();
        let page = random.pick(&[page_a(), page_b()]);
        return device.create(CreateSpec {
            subtype: Some(subtype),
            page: Some(page),
            ..CreateSpec::default()
        });
    }
    if choice < 32 {
        let parents: Vec<String> = shown
            .iter()
            .filter(|key| device.annotation_at(key).unwrap()["subtype"] != json!("popup"))
            .cloned()
            .collect();
        if parents.is_empty() {
            return None;
        }
        let parent = random.pick(&parents);
        return device.create(reply_to(&parent));
    }
    if choice < 38 {
        return device.undo();
    }
    if choice < 42 {
        return device.redo();
    }
    let theirs: Vec<String> = if everything {
        shown
    } else {
        shown
            .into_iter()
            .filter(|key| {
                device.annotation_at(key).unwrap().get("userId").and_then(Value::as_str)
                    == identity.user_id.as_deref()
            })
            .collect()
    };
    if theirs.is_empty() {
        return None;
    }
    let key = random.pick(&theirs);
    if choice < 48 {
        let note = device.annotation_at(&key).unwrap().clone();
        if note["subtype"] == json!("text") && !truthy(note.get("popup")) {
            return device.create(popup_of(&key));
        }
        // Only open a shared flag when allowed to write both records.
        if everything && note["subtype"] == json!("popup") {
            return device.set_open(&key, !truthy(note.get("open")));
        }
    }
    if choice < 62 {
        let contents = format!("{} wrote {}", device.session, random.int(1000));
        return device.update(&key, vec![("contents", json!(contents))]);
    }
    if choice < 77 {
        if random.chance(0.2) {
            return device.remove_name(&key);
        }
        return if random.chance(0.4) {
            let nm = random_name(device, random);
            device.rename(&key, Some(nm))
        } else {
            device.rename(&key, None)
        };
    }
    device.delete(&key)
}

// ts: packages/engine/core/test/sync/gate.test.ts:661
#[test]
fn ends_every_device_the_same_after_random_edits_each_within_its_authors_rights_delivered_in_any_order()
 {
    let people = [ben(), admin(), rita(), ron()];
    for seed in seeds_to_run(&FIXED_SEEDS) {
        with_seed(seed, |random| {
            let mut net = SyncNetwork::new(NetworkOptions {
                devices: people.len(),
                authors: people.iter().cloned().map(Some).collect(),
                prefixes: prefixes(&["ben-", "adm-", "rita-", "ron-"]),
                ..NetworkOptions::default()
            });
            let mut step = 30 + random.int(40);
            while step > 0 {
                let index = random.int(people.len());
                net.edit(index, |device| edit_within(device, &people[index], random));
                let mut count = random.int(4);
                while count > 0 && !net.pending.is_empty() {
                    net.deliver_one(random, repeat(0.25));
                    count -= 1;
                }
                step -= 1;
            }
            net.deliver_all(random, repeat(0.25));
            let problems = disagreements(&net.devices);
            assert!(problems.is_empty(), "{problems:#?}");
        });
    }
}

// ts: packages/engine/core/test/sync/gate.test.ts:683
#[test]
fn a_change_checked_as_an_author_with_no_user_id_is_refused_and_nothing_changes() {
    let mut net = SyncNetwork::new(NetworkOptions {
        devices: 2,
        authors: vec![Some(kiosk()), Some(rita())],
        prefixes: prefixes(&["kiosk-", "rita-"]),
        ..NetworkOptions::default()
    });
    net.edit(0, |device| device.create(square()));
    let before = net.devices[1].snapshot();
    let outcome =
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| net.deliver_to_oldest_first(1)));
    let message = outcome
        .expect_err("refused")
        .downcast::<String>()
        .map(|message| *message)
        .unwrap_or_default();
    assert!(message.contains("InvalidArg"), "{message}");
    assert_eq!(net.devices[1].snapshot(), before);
}

// ts: packages/engine/core/test/sync/gate.test.ts:697
#[test]
fn an_admins_new_name_for_bens_annotation_keeps_it_bens_on_every_device_changed_by_the_admin() {
    let mut net = network();
    net.edit(0, |device| device.create(square()));
    net.deliver_all(&mut Random::new(14), DeliveryOdds::default());
    let renamed = net.edit(2, |device| device.rename(BEN_KEY, None)).unwrap();
    let keys: Vec<&str> = renamed.records.iter().map(|record| record.key_text().unwrap()).collect();
    assert_eq!(keys, vec![BEN_KEY]);
    net.deliver_all(&mut Random::new(14), DeliveryOdds::default());
    for device in honest(&net) {
        let who: Vec<Option<Value>> = ["nm", "author", "userId", "modifiedBy"]
            .into_iter()
            .map(|name| field(device, BEN_KEY, name))
            .collect();
        assert_eq!(
            who,
            vec![
                Some(json!("adm-1")),
                Some(json!("Ben")),
                Some(json!("ben")),
                Some(json!("admin"))
            ]
        );
    }
    expect_honest_agree(&net);
}

// ts: packages/engine/core/test/sync/gate.test.ts:716
#[test]
fn a_new_name_for_bens_comment_keeps_ritas_reply_with_it_on_every_device() {
    let mut net = network();
    net.edit(0, |device| device.create(text()));
    net.deliver_all(&mut Random::new(15), DeliveryOdds::default());
    net.edit(3, |device| device.create(reply_to(BEN_KEY)));
    net.deliver_all(&mut Random::new(15), DeliveryOdds::default());
    net.edit(0, |device| device.rename(BEN_KEY, None));
    net.deliver_all(&mut Random::new(15), DeliveryOdds::default());
    let reply = "named:3:rita-1";
    for device in honest(&net) {
        let comment = device.annotation_at(BEN_KEY).unwrap();
        assert_eq!(comment["nm"], json!("ben-2"));
        assert_eq!(device.annotation_at(reply).unwrap()["reply"]["to"], comment["ref"]);
    }
    expect_honest_agree(&net);
}

/// The keys the latest plan on `device` writes, a remove included
/// (`writtenBy`).
fn written_by(device: &SimDevice) -> Vec<String> {
    super::support::last_writes(device).into_iter().map(|write| write[1].clone()).collect()
}

/// Ben's comment with Rita's reply, on every device.
fn thread(net: &mut SyncNetwork, seed: u32) -> String {
    let comment = net.edit(0, |device| device.create(text())).unwrap();
    net.deliver_all(&mut Random::new(seed), DeliveryOdds::default());
    let reply = net.edit(3, |device| device.create(reply_to(&key_of(&comment)))).unwrap();
    net.deliver_all(&mut Random::new(seed), DeliveryOdds::default());
    key_of(&reply)
}

// ts: packages/engine/core/test/sync/gate.test.ts:750
#[test]
fn on_the_device_that_undid_sync_has_nothing_to_write_for_ritas_reply_when_what_came_back_is_what_stands_for_it()
 {
    let mut net = network();
    let reply_key = thread(&mut net, 23);
    net.edit(2, |device| device.delete(BEN_KEY));
    net.deliver_all(&mut Random::new(23), DeliveryOdds::default());
    net.edit(2, |device| device.undo());
    assert!(!written_by(&net.devices[2]).contains(&reply_key));
    net.deliver_all(&mut Random::new(23), DeliveryOdds::default());
    expect_honest_agree(&net);
}

// ts: packages/engine/core/test/sync/gate.test.ts:761
#[test]
fn ritas_change_to_her_reply_while_bens_comment_is_deleted_stands_after_the_admins_undo_in_either_order()
 {
    for undo_first in [true, false] {
        let mut net = network();
        let reply_key = thread(&mut net, 22);
        net.edit(2, |device| device.delete(BEN_KEY));
        // Rita hasn't heard of the delete when she changes her reply.
        let changed = net
            .edit(3, |device| device.update(&reply_key, vec![("contents", json!("later"))]))
            .unwrap();
        if undo_first {
            net.edit(2, |device| device.undo());
        } else {
            net.deliver_to_oldest_first(2);
            net.edit(2, |device| device.undo());
            // What came back is older than what stands for the reply: sync
            // writes that.
            assert!(written_by(&net.devices[2]).contains(&reply_key));
        }
        net.deliver_all(&mut Random::new(22), DeliveryOdds::default());
        expect_honest_agree(&net);
        // Ben's, the admin's, Rita's and Ron's: the admin's undo put back who
        // had changed it.
        let who: Vec<Option<Value>> =
            honest(&net).iter().map(|device| field(device, BEN_KEY, "modifiedBy")).collect();
        assert_eq!(
            who,
            vec![
                Some(json!("admin")),
                Some(json!("ben")),
                Some(json!("admin")),
                Some(json!("admin"))
            ]
        );
        for device in honest(&net) {
            let reply: Vec<Option<Value>> = ["contents", "modifiedBy", "modifiedAt"]
                .into_iter()
                .map(|name| field(device, &reply_key, name))
                .collect();
            let modified_at = changed.records[0].data().unwrap()["modifiedAt"].clone();
            assert_eq!(reply, vec![Some(json!("later")), Some(json!("rita")), Some(modified_at)]);
        }
    }
}

// ts: packages/engine/core/test/sync/gate.test.ts:796
#[test]
fn an_admin_who_opens_the_popup_of_bens_note_the_note_ends_the_same_on_every_device_the_admins_own_included()
 {
    let mut net = network();
    net.edit(0, |device| device.create(text()));
    let popup = net.edit(0, |device| device.create(popup_of(BEN_KEY))).unwrap();
    let popup_key = key_of(&popup);
    net.deliver_all(&mut Random::new(24), DeliveryOdds::default());
    let opened = net.edit(2, |device| device.set_open(&popup_key, true)).unwrap();
    let mut keys: Vec<String> =
        opened.records.iter().map(|record| record.key_text().unwrap().to_owned()).collect();
    keys.sort();
    let mut expected = vec![BEN_KEY.to_owned(), popup_key.clone()];
    expected.sort();
    assert_eq!(keys, expected);
    net.deliver_all(&mut Random::new(24), DeliveryOdds::default());
    let who: Vec<Option<Value>> =
        honest(&net).iter().map(|device| field(device, BEN_KEY, "modifiedBy")).collect();
    assert_eq!(who, vec![Some(json!("admin")); 4]);
    expect_honest_agree(&net);
}

// ts: packages/engine/core/test/sync/gate.test.ts:816
#[test]
fn a_redo_after_an_admins_undo_of_an_update_to_bens_annotation_ends_the_same_on_every_device() {
    let mut net = network();
    net.edit(0, |device| device.create(square()));
    net.deliver_all(&mut Random::new(20), DeliveryOdds::default());
    let moderated = net
        .edit(2, |device| device.update(BEN_KEY, vec![("contents", json!("moderated"))]))
        .unwrap();
    net.edit(2, |device| device.undo());
    // Ben changes it between the undo and the redo; Rita has the redo first.
    net.deliver_to_oldest_first(0);
    net.edit(0, |device| {
        device.update(BEN_KEY, vec![("rect", json!({ "x": 1, "y": 1, "width": 5, "height": 5 }))])
    });
    let redone = net.edit(2, |device| device.redo()).unwrap();
    let keys: Vec<&str> = redone.records.iter().map(|record| record.key_text().unwrap()).collect();
    assert_eq!(keys, vec![BEN_KEY]);
    net.deliver_to(3, first_from(2));
    net.deliver_all(&mut Random::new(20), DeliveryOdds::default());
    for device in honest(&net) {
        let who: Vec<Option<Value>> = ["contents", "userId", "modifiedBy"]
            .into_iter()
            .map(|name| field(device, BEN_KEY, name))
            .collect();
        assert_eq!(who, vec![Some(json!("moderated")), Some(json!("ben")), Some(json!("admin"))]);
        assert_eq!(
            field(device, BEN_KEY, "modifiedAt"),
            Some(moderated.records[0].data().unwrap()["modifiedAt"].clone())
        );
    }
    expect_honest_agree(&net);
}

// --- an undo puts back exactly what was there, as the engine does

const MODERATOR: [&str; 3] =
    ["doc.annotate.modify", "annotations:update:all", "annotations:delete:all"];
const NOTE_KEY: &str = "named:3:alice-1";

/// Alice, and Ben and Rita, who may change anyone's annotations, with
/// Alice's note on every device.
fn with_alices_note(seed: u32) -> SyncNetwork {
    let mut net = SyncNetwork::new(NetworkOptions {
        devices: 3,
        authors: vec![
            Some(context_of(Some("alice"), "Alice", &SELF_ONLY, Some("alice-"))),
            Some(context_of(Some("ben"), "Ben", &MODERATOR, Some("ben-"))),
            Some(context_of(Some("rita"), "Rita", &MODERATOR, Some("rita-"))),
        ],
        prefixes: prefixes(&["alice-", "ben-", "rita-"]),
        ..NetworkOptions::default()
    });
    net.edit(0, |device| device.create(text()));
    net.deliver_all(&mut Random::new(seed), DeliveryOdds::default());
    net
}

/// Who last changed `key` on Alice's, Ben's and Rita's devices.
fn modified_by_on(net: &SyncNetwork, key: &str) -> Vec<Option<Value>> {
    net.devices.iter().map(|device| field(device, key, "modifiedBy")).collect()
}

fn names(names: &[&str]) -> Vec<Option<Value>> {
    names.iter().map(|name| Some(json!(name))).collect()
}

/// Every device holds exactly the same, `modifiedBy` included.
#[track_caller]
fn expect_identical(net: &SyncNetwork) {
    let snapshots: Vec<Value> = net.devices.iter().map(SimDevice::snapshot).collect();
    for other in &snapshots[1..] {
        assert_eq!(differences(&snapshots[0], other), Vec::<String>::new());
    }
}

// ts: packages/engine/core/test/sync/gate.test.ts:868
#[test]
fn bens_undo_of_his_update_to_alices_note_bens_device_says_alice_the_others_say_ben_until_rita_changes_it()
 {
    let mut net = with_alices_note(30);
    let made = net.devices[0].annotation_at(NOTE_KEY).unwrap().clone();
    net.edit(1, |device| device.update(NOTE_KEY, vec![("contents", json!("moderated"))]));
    net.deliver_all(&mut Random::new(30), DeliveryOdds::default());
    assert_eq!(modified_by_on(&net, NOTE_KEY), names(&["ben", "ben", "ben"]));

    let undone = net.edit(1, |device| device.undo()).unwrap();
    // The undo sends what it put back: Alice's text, date and label.
    let data = undone.records[0].data().unwrap();
    assert_eq!(
        (data.get("contents"), data.get("modifiedBy"), data.get("modifiedAt")),
        (Some(&json!("s0 made it")), Some(&json!("alice")), made.get("modifiedAt"))
    );
    net.deliver_all(&mut Random::new(30), DeliveryOdds::default());
    // Alice's and Rita's devices check the record as Ben's write.
    assert_eq!(modified_by_on(&net, NOTE_KEY), names(&["ben", "alice", "ben"]));
    for device in &net.devices {
        assert_eq!(contents(device, NOTE_KEY), Some(json!("s0 made it")));
        assert_eq!(field(device, NOTE_KEY, "modifiedAt"), made.get("modifiedAt").cloned());
    }
    assert_eq!(net.devices[1].own_undo_keys(), HashSet::from([NOTE_KEY.to_owned()]));
    assert_eq!(disagreements(&net.devices), Vec::<String>::new());

    net.edit(2, |device| device.update(NOTE_KEY, vec![("contents", json!("reviewed"))]));
    net.deliver_all(&mut Random::new(30), DeliveryOdds::default());
    assert_eq!(modified_by_on(&net, NOTE_KEY), names(&["rita", "rita", "rita"]));
    assert_eq!(net.devices[1].own_undo_keys().len(), 0);
    expect_identical(&net);
}

// ts: packages/engine/core/test/sync/gate.test.ts:901
#[test]
fn bens_undo_of_his_delete_of_alices_note_with_ritas_reply_the_reply_is_as_it_was_the_note_differs_on_bens_device_in_modified_by_only()
 {
    use crate::sync::state::SyncDocumentView;
    let mut net = with_alices_note(31);
    let reply = net.edit(2, |device| device.create(reply_to(NOTE_KEY))).unwrap();
    let reply_key = key_of(&reply);
    net.deliver_all(&mut Random::new(31), DeliveryOdds::default());
    let before = net.devices[2].shown_of(&reply_key).unwrap().data;

    net.edit(1, |device| device.delete(NOTE_KEY));
    net.deliver_all(&mut Random::new(31), DeliveryOdds::default());
    let undone = net.edit(1, |device| device.undo()).unwrap();
    let keys: Vec<&str> = undone.records.iter().map(|record| record.key_text().unwrap()).collect();
    assert_eq!(keys, vec![NOTE_KEY]);
    net.deliver_all(&mut Random::new(31), DeliveryOdds::default());

    assert_eq!(modified_by_on(&net, NOTE_KEY), names(&["ben", "alice", "ben"]));
    for device in &net.devices {
        assert_eq!(device.shown_of(&reply_key).unwrap().data, before);
    }
    let snapshots: Vec<Value> = net.devices.iter().map(SimDevice::snapshot).collect();
    let (alices, bens, ritas) = (&snapshots[0], &snapshots[1], &snapshots[2]);
    assert_eq!(differences(alices, ritas), Vec::<String>::new());
    let on_bens = differences(bens, ritas);
    assert_eq!(on_bens.len(), 1);
    assert!(on_bens[0].starts_with(&format!("shown {NOTE_KEY}: ")), "{}", on_bens[0]);
    assert_eq!(disagreements(&net.devices), Vec::<String>::new());
}

// ts: packages/engine/core/test/sync/gate.test.ts:924
#[test]
fn a_redo_after_bens_undo_writes_his_change_again_and_every_device_says_ben() {
    let mut net = with_alices_note(32);
    let moderated = net
        .edit(1, |device| device.update(NOTE_KEY, vec![("contents", json!("moderated"))]))
        .unwrap();
    net.deliver_all(&mut Random::new(32), DeliveryOdds::default());
    net.edit(1, |device| device.undo());
    net.deliver_all(&mut Random::new(32), DeliveryOdds::default());
    let redone = net.edit(1, |device| device.redo()).unwrap();
    let data = redone.records[0].data().unwrap();
    assert_eq!(
        (data.get("contents"), data.get("modifiedBy"), data.get("modifiedAt")),
        (
            Some(&json!("moderated")),
            Some(&json!("ben")),
            moderated.records[0].data().unwrap().get("modifiedAt")
        )
    );
    net.deliver_all(&mut Random::new(32), DeliveryOdds::default());
    assert_eq!(modified_by_on(&net, NOTE_KEY), names(&["ben", "ben", "ben"]));
    expect_identical(&net);

    // A delete, undone and done again, is gone on every device, as Alice's.
    net.edit(1, |device| device.delete(NOTE_KEY));
    net.edit(1, |device| device.undo());
    net.edit(1, |device| device.redo());
    net.deliver_all(&mut Random::new(32), DeliveryOdds::default());
    for device in &net.devices {
        assert!(!shown(device, NOTE_KEY));
        assert_eq!(device.snapshot()["deleted"][NOTE_KEY]["userId"], json!("alice"));
    }
    expect_identical(&net);
}

// ts: packages/engine/core/test/sync/gate.test.ts:955
#[test]
fn without_a_name_prefix_a_reviewers_record_later_than_the_authors_delete_is_dropped_on_every_device_in_either_order()
 {
    let authors = [ben(), mallory(), rita(), ron()]
        .into_iter()
        .map(|mut context| {
            context.author.name_prefix = None;
            Some(context)
        })
        .collect();
    let mut net =
        SyncNetwork::new(NetworkOptions { devices: 4, authors, ..NetworkOptions::default() });
    let made = net.edit(0, |device| device.create(square())).unwrap();
    let key = key_of(&made);
    net.deliver_all(&mut Random::new(13), DeliveryOdds::default());
    net.edit(0, |device| device.delete(&key));
    net.edit(1, |device| device.update(&key, vec![("contents", json!("mallory was here"))]));
    net.deliver_to(2, first_from(0));
    net.deliver_to(3, first_from(1));
    net.deliver_all(&mut Random::new(13), DeliveryOdds::default());
    for index in [0, 2, 3] {
        let device = &net.devices[index];
        assert!(!shown(device, &key));
        assert!(dropped_on(device).contains(&SyncDropReason::PermissionDenied));
    }
    assert_eq!(net.devices[2].snapshot(), net.devices[3].snapshot());
}
