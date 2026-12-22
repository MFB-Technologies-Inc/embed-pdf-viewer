//! Port of `packages/engine/core/test/sync/gateServer.test.ts`.
//!
//! The sync gate with a server: the server sets each row's `n`, answers
//! every change with its rows for that change's keys, refusing some, and
//! forwards what it stores. Answers and forwarded records arrive in any
//! order, some records twice, and every device ends as the server's rows
//! are.
//!
//! A failing random run names its seed: `SYNC_GATE_SEED=<seed>` runs that
//! one again, `SYNC_GATE_RUNS=<count>` runs a batch of new ones.

use serde_json::{Value, json};

use super::devices::{
    CreateSpec, DeliveryOdds, MessageKind, NetworkOptions, Random, SyncNetwork, random_run,
    with_seed,
};
use super::gate::seeds_to_run;

/// Upstream's fixed seeds for the gate with a server.
const FIXED_SEEDS: [u32; 31] = [
    1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 42, 99, 1234, 4321,
    65535, 20261206, 31337, 271828, 314159, 8675309, 989769984,
];

const NOTE: &str = "named:3:file-note";
const REPLY: &str = "named:3:file-reply";

fn served(devices: usize) -> SyncNetwork {
    SyncNetwork::new(NetworkOptions { devices, server: true, ..NetworkOptions::default() })
}

fn contents(network: &SyncNetwork, device: usize, key: &str) -> Option<Value> {
    network.devices[device].annotation_at(key).map(|annotation| annotation["contents"].clone())
}

fn key_of(change: &super::devices::SimChange) -> String {
    change.records[0].key_text().unwrap().to_owned()
}

fn reply_to(key: &str) -> CreateSpec {
    CreateSpec { reply_to: Some(key.into()), ..CreateSpec::default() }
}

fn made(subtype: &str) -> CreateSpec {
    CreateSpec { subtype: Some(subtype.into()), ..CreateSpec::default() }
}

// ts: packages/engine/core/test/sync/gateServer.test.ts:33
#[test]
fn ends_every_device_as_the_servers_rows_are_after_random_edits_refusals_and_answers_in_any_order()
{
    for seed in seeds_to_run(&FIXED_SEEDS) {
        with_seed(seed, |random| {
            let mut network = served(2 + random.int(3));
            let edits = 40 + random.int(60);
            random_run(&mut network, random, edits, DeliveryOdds { repeat: 0.25, refuse: 0.15 });
            network.expect_converged();
        });
    }
}

// ts: packages/engine/core/test/sync/gateServer.test.ts:43
#[test]
fn two_devices_change_one_annotation_every_device_ends_on_the_last_one_stored() {
    for seed in [1, 2, 3, 4, 5, 6] {
        with_seed(seed, |random| {
            let mut network = served(3);
            network.edit(0, |device| device.update(NOTE, vec![("contents", json!("from s0"))]));
            network.edit(1, |device| device.update(NOTE, vec![("contents", json!("from s1"))]));
            network.deliver_all(random, DeliveryOdds { repeat: 0.3, refuse: 0.0 });
            network.expect_converged();
            let last = network.server.as_ref().unwrap().rows[NOTE].clone();
            assert_eq!(last.rev().unwrap().n, 2.0);
            for device in 0..3 {
                assert_eq!(
                    contents(&network, device, NOTE).as_ref(),
                    last.data().unwrap().get("contents")
                );
            }
        });
    }
}

// ts: packages/engine/core/test/sync/gateServer.test.ts:60
#[test]
fn an_edit_that_is_refused_and_then_changed_again_ends_on_the_change_whichever_answer_comes_first()
{
    for in_order in [true, false] {
        let mut network = served(2);
        let refused = network
            .edit(0, |device| device.update(NOTE, vec![("contents", json!("refused"))]))
            .unwrap();
        network.edit(0, |device| device.update(NOTE, vec![("contents", json!("changed again"))]));
        network.deliver_to_server(|op_id| op_id == refused.op_id);
        let mut answers: Vec<_> = network
            .pending
            .iter()
            .filter(|message| matches!(message.kind, MessageKind::Answer { .. }))
            .cloned()
            .collect();
        if !in_order {
            answers.reverse();
        }
        let first = network.deliver(&answers[0], false, false).unwrap();
        // Only a stored row is held aside. A refusal with no row leaves the
        // original in the document's capture until the last answer.
        assert_eq!(first.kept_aside.len(), 0);
        assert_eq!(contents(&network, 0, NOTE), Some(json!("changed again")));
        let kept = network.devices[0].state.server.as_ref().unwrap().kept_aside.get(NOTE).cloned();
        assert_eq!(
            kept.and_then(|row| row.data().map(|data| data["contents"].clone())),
            (!in_order).then(|| json!("changed again")),
        );
        network.deliver(&answers[1], false, false);
        network.deliver_all(&mut Random::new(1), DeliveryOdds::default());
        network.expect_converged();
        for device in 0..2 {
            assert_eq!(contents(&network, device, NOTE), Some(json!("changed again")));
        }
    }
}

// ts: packages/engine/core/test/sync/gateServer.test.ts:82
#[test]
fn a_refusal_that_arrives_after_a_newer_record_shows_the_newer_record() {
    let mut network = served(2);
    let refused = network
        .edit(0, |device| device.update(NOTE, vec![("contents", json!("refused"))]))
        .unwrap();
    network.edit(1, |device| device.update(NOTE, vec![("contents", json!("newer"))]));
    network.deliver_to_server(|op_id| op_id == refused.op_id);

    // s1's stored row reaches s0 before s0's answer: kept aside, s0's own
    // write still shown.
    let forward = network
        .pending
        .iter()
        .find(|message| matches!(message.kind, MessageKind::Records { to: 0, .. }))
        .cloned()
        .unwrap();
    let kept = network.deliver(&forward, false, false).unwrap();
    let kept: Vec<Value> =
        kept.kept_aside.iter().map(|record| record.data().unwrap()["contents"].clone()).collect();
    assert_eq!(kept, vec![json!("newer")]);
    assert_eq!(contents(&network, 0, NOTE), Some(json!("refused")));

    network.deliver_all(&mut Random::new(2), DeliveryOdds::default());
    network.expect_converged();
    for device in 0..2 {
        assert_eq!(contents(&network, device, NOTE), Some(json!("newer")));
    }
}

// ts: packages/engine/core/test/sync/gateServer.test.ts:101
#[test]
fn a_refused_create_is_removed_from_the_device_that_made_it() {
    let mut network = served(2);
    let change = network.edit(0, |device| device.create(made("square"))).unwrap();
    let key = key_of(&change);
    assert!(network.devices[0].annotation_at(&key).is_some());
    network.deliver_to_server(|_| true);
    network.deliver_all(&mut Random::new(3), DeliveryOdds::default());
    network.expect_converged();
    for device in &network.devices {
        assert!(device.annotation_at(&key).is_none());
    }
    assert!(!network.server.as_ref().unwrap().rows.contains_key(&key));
}

// ts: packages/engine/core/test/sync/gateServer.test.ts:113
#[test]
fn a_reply_the_server_refused_stays_gone_when_an_undo_brings_back_its_comment_whose_own_parent_is_deleted_elsewhere_since()
 {
    let mut network = served(2);
    let reply = network.edit(0, |on| on.create(reply_to(REPLY))).unwrap();
    let reply_key = key_of(&reply);
    // The delete takes the reply with it, and it waits; then the server
    // refuses the reply.
    network.edit(0, |on| on.delete(REPLY));
    assert!(network.devices[0].state.waiting.contains_key(&reply_key));
    network.deliver_to_server(|op_id| op_id == reply.op_id);
    network.deliver_all(&mut Random::new(7), DeliveryOdds::default());
    assert!(!network.devices[0].state.waiting.contains_key(&reply_key));
    // The comment's own parent is deleted elsewhere, and then the delete is
    // undone: the comment waits for its parent, and the reply goes, as
    // nothing stands for it.
    network.edit(1, |on| on.delete(NOTE));
    network.deliver_all(&mut Random::new(8), DeliveryOdds::default());
    network.edit(0, |on| on.undo());
    assert!(network.devices[0].state.waiting.contains_key(REPLY));
    network.deliver_all(&mut Random::new(9), DeliveryOdds::default());
    network.expect_converged();
    for each in &network.devices {
        assert!(each.annotation_at(&reply_key).is_none());
        assert!(!each.state.records.contains_key(&reply_key));
        assert!(!each.state.waiting.contains_key(&reply_key));
        assert!(!each.state.server.as_ref().unwrap().kept_aside.contains_key(&reply_key));
    }
}

// ts: packages/engine/core/test/sync/gateServer.test.ts:140
#[test]
fn a_refused_delete_of_a_comment_with_replies_brings_the_comment_and_its_replies_back() {
    let mut network = served(2);
    let comment = network.edit(0, |device| device.create(made("text"))).unwrap();
    let comment_key = key_of(&comment);
    let reply = network.edit(1, |device| device.create(reply_to(NOTE))).unwrap();
    network.deliver_all(&mut Random::new(4), DeliveryOdds::default());
    let reply_to_comment = network.edit(1, |device| device.create(reply_to(&comment_key))).unwrap();
    network.deliver_all(&mut Random::new(5), DeliveryOdds::default());

    let deleted = network.edit(0, |device| device.delete(&comment_key)).unwrap();
    assert!(network.devices[0].annotation_at(&comment_key).is_none());
    network.edit(0, |device| device.delete(NOTE));
    network.deliver_to_server(|_| true);
    network.deliver_all(&mut Random::new(6), DeliveryOdds::default());
    network.expect_converged();
    for device in &network.devices {
        assert!(device.annotation_at(&comment_key).is_some());
        assert!(device.annotation_at(&key_of(&reply_to_comment)).is_some());
        assert!(device.annotation_at(NOTE).is_some());
        assert!(device.annotation_at(&key_of(&reply)).is_some());
        assert_eq!(device.state.waiting.len(), 0);
    }
    let data: Vec<Option<&Value>> =
        deleted.records.iter().map(|record| record.data_value()).collect();
    assert_eq!(data, vec![Some(&Value::Null)]);
}
