//! Port of `packages/engine/main/test/sync-record-store.test.ts`.
//!
//! Upstream's journal is a separate `MapJournal`; here the store keeps its
//! own logs ([`SyncRecordStore::begin`], [`SyncRecordStore::take_back`]).
//! Upstream's `toBe` (the same object) is [`Rc::ptr_eq`] where the store
//! holds an `Rc`, and equality where a plan's result holds a copy.

use std::rc::Rc;

use serde_json::{Value, json};

use crate::auth::scope::permission_flags::permission_flags_of;
use crate::features::sync::record_store::SyncRecordStore;
use crate::features::transfer::limits::DEFAULT_BUNDLE_LIMITS;
use crate::sync::plan::{SyncApplyInput, SyncPlan, SyncWrite, plan_sync_apply};
use crate::sync::rights::{Identity, SyncAuthor, SyncAuthorContext};
use crate::sync::state::{SyncDocumentView, SyncShown};
use crate::sync::{SyncDropReason, SyncRecord, decode_sync_key, encode_sync_key};

/// A document that shows nothing (`empty`).
struct Empty;

impl SyncDocumentView for Empty {
    fn shown_of(&self, _key: &str) -> Option<SyncShown> {
        None
    }

    fn linked_to(&self, _key: &str) -> Vec<String> {
        Vec::new()
    }

    fn came_with_file(&self, _key: &str) -> bool {
        false
    }

    fn file_of(&self, _key: &str) -> Option<SyncShown> {
        None
    }
}

fn editor() -> SyncAuthorContext {
    SyncAuthorContext {
        author: SyncAuthor {
            identity: Identity {
                user_id: Some("editor".into()),
                display_name: Some("Editor".into()),
                ..Identity::default()
            },
            scope: vec!["*".into()],
            name_prefix: None,
        },
        permission_flags: permission_flags_of(None),
        protection: None,
    }
}

fn key_json(key: &str) -> Value {
    decode_sync_key(key).unwrap().to_value()
}

fn note(name: &str, n: u32) -> SyncRecord {
    SyncRecord::from_value(json!({
        "type": "annotation",
        "key": key_json(&format!("named:3:{name}")),
        "rev": { "n": n, "session": "source" },
        "data": { "subtype": "text", "nm": name, "userId": "submitted", "contents": name, "reply": null },
        "resources": {},
    }))
}

fn reply_of(record: SyncRecord, to: &SyncRecord) -> SyncRecord {
    let mut data = record.data().cloned().unwrap();
    data.insert("reply".into(), json!({ "to": to.key().unwrap().to_value(), "type": "reply" }));
    record.with("data", Value::Object(data))
}

fn plan(
    store: &SyncRecordStore,
    records: &[SyncRecord],
    author: Option<&SyncAuthorContext>,
) -> SyncPlan {
    plan_sync_apply(SyncApplyInput {
        state: &store.state,
        records,
        document: &Empty,
        author,
        limits: None,
    })
    .unwrap()
}

fn userid(record: &SyncRecord) -> Value {
    record.data().and_then(|d| d.get("userId").cloned()).unwrap_or(Value::Null)
}

#[test]
fn the_store_keeps_the_checked_write_while_the_public_result_identifies_the_submitted_record() {
    let mut store = SyncRecordStore::default();
    let input = note("new", 1);
    let editor = editor();
    let plan = plan(&store, std::slice::from_ref(&input), Some(&editor));
    let SyncWrite::Create(write) = &plan.writes[0] else { panic!("expected a create") };
    assert_eq!(userid(write), "editor");
    assert_eq!(plan.result.applied[0], input);
    let write = write.clone();
    store.commit(&plan);
    let records: Vec<&Rc<SyncRecord>> = store.records().collect();
    assert_eq!(records.len(), 1);
    assert!(Rc::ptr_eq(records[0], &write));
    assert_eq!(userid(store.get(&encode_sync_key(input.key().unwrap())).unwrap()), "editor");
}

#[test]
fn a_checked_waiting_reply_keeps_its_links_owner_and_resource_when_its_parent_arrives() {
    let mut store = SyncRecordStore::default();
    let parent = note("parent", 1);
    let reply = note("child", 1)
        .with(
            "data",
            json!({ "subtype": "stamp", "nm": "stamp", "reply": { "to": parent.key().unwrap().to_value(), "type": "reply" } }),
        )
        .with("resources", json!({ "appearance": format!("sha256-{}", "a".repeat(64)) }));
    let key = encode_sync_key(reply.key().unwrap());
    let editor = editor();
    let held = plan(&store, std::slice::from_ref(&reply), Some(&editor));
    assert_eq!(held.result.waiting[0], reply);
    assert!(held.writes.is_empty());
    store.commit(&held);
    let stored = store.get(&key).unwrap().clone();
    assert_eq!(userid(&stored), "editor");
    assert_eq!(stored.data().unwrap()["reply"], reply.data().unwrap()["reply"]);
    assert_eq!(stored.resources(), reply.resources());
    assert!(Rc::ptr_eq(store.state.waiting.get(&key).unwrap(), &stored));
    let release = plan(&store, std::slice::from_ref(&parent), None);
    match release.writes.last() {
        Some(SyncWrite::Create(record)) => assert!(Rc::ptr_eq(record, &stored)),
        other => panic!("expected the reply's create last: {other:?}"),
    }
    assert!(!release.accepted.contains_key(&key));
    store.commit(&release);
    assert!(store.state.waiting.is_empty());
    assert!(Rc::ptr_eq(store.get(&key).unwrap(), &stored));
}

#[test]
fn a_later_checked_deletion_keeps_the_resolved_owner_and_replaces_earlier_writes_to_the_key() {
    let mut store = SyncRecordStore::default();
    let first = note("same", 1);
    let removed = note("same", 2).with("data", Value::Null).with(
        "owner",
        json!({ "author": null, "userId": "submitted", "createdBy": null, "groupId": null }),
    );
    let editor = editor();
    let plan_both = plan(&store, &[first.clone(), removed.clone()], Some(&editor));
    assert_eq!(plan_both.result.superseded, vec![first]);
    assert_eq!(plan_both.result.applied[0], removed);
    assert_eq!(plan_both.accepted.len(), 1);
    store.commit(&plan_both);
    let records: Vec<&Rc<SyncRecord>> = store.records().collect();
    assert_eq!(records.len(), 1);
    assert!(records[0].data().is_none());
    let owner = records[0].as_value()["owner"].clone();
    assert_eq!(owner["userId"], "editor");
    assert_eq!(owner["createdBy"], "editor");
    let duplicate = plan(&store, std::slice::from_ref(&removed), None);
    assert!(duplicate.accepted.is_empty());
    assert_eq!(duplicate.result.superseded, vec![removed]);
}

#[test]
fn a_checked_record_without_room_to_wait_is_reported_only_as_a_drop_of_the_submitted_input() {
    let mut store = SyncRecordStore::default();
    let reply = reply_of(note("child", 1), &note("parent", 1));
    let editor = editor();
    let mut limits = DEFAULT_BUNDLE_LIMITS;
    limits.manifest_bytes = 1;
    let plan = plan_sync_apply(SyncApplyInput {
        state: &store.state,
        records: std::slice::from_ref(&reply),
        document: &Empty,
        author: Some(&editor),
        limits: Some(limits),
    })
    .unwrap();
    assert_eq!(plan.result.dropped.len(), 1);
    assert_eq!(plan.result.dropped[0].record, reply);
    assert_eq!(plan.result.dropped[0].reason, SyncDropReason::WaitingFull);
    assert_eq!(plan.result.dropped[0].author_id.as_deref(), Some("editor"));
    assert!(plan.result.superseded.is_empty());
    assert!(plan.accepted.is_empty());
    store.commit(&plan);
    assert_eq!(store.records().count(), 0);
}

/// Upstream also makes every table throw when it is iterated; Rust has no
/// such spy, so this checks what the plan touched and what stayed the same
/// object.
#[test]
fn editing_one_key_never_enumerates_the_standing_records_or_unrelated_waiting_links() {
    let mut store = SyncRecordStore::default();
    let parent = note("missing", 1);
    let records: Vec<SyncRecord> = (0..100)
        .map(|i| {
            let record = note(&i.to_string(), 1);
            if i % 2 == 1 { reply_of(record, &parent) } else { record }
        })
        .collect();
    let first = plan(&store, &records, None);
    store.commit(&first);
    let unchanged = store.get("named:3:8").unwrap().clone();
    let parent_key = encode_sync_key(parent.key().unwrap());
    let links = store.state.waiting_by_link.get(&parent_key).cloned().unwrap();
    assert_eq!(links.len(), 50);
    let next = plan(&store, &[note("0", 2)], None);
    assert_eq!(next.accepted.len(), 1);
    assert!(next.waiting_by_link.is_empty());
    store.commit(&next);
    assert_eq!(store.get("named:3:0").unwrap().rev().unwrap().n, 2.0);
    assert!(Rc::ptr_eq(store.get("named:3:8").unwrap(), &unchanged));
    assert_eq!(store.state.waiting_by_link.get(&parent_key), Some(&links));
}

#[test]
fn a_failed_transaction_restores_waiting_links_record_identities_and_shared_resource_counts() {
    let mut store = SyncRecordStore::default();
    let parent = note("missing", 1);
    let id = format!("sha256-{}", "c".repeat(64));
    let replies: Vec<SyncRecord> = [note("a", 1), note("b", 1)]
        .into_iter()
        .map(|r| reply_of(r, &parent).with("resources", json!({ "appearance": id })))
        .collect();
    let editor = editor();
    let held = plan(&store, &replies, Some(&editor));
    store.commit(&held);
    let usage = store.state.waiting_usage.clone();
    let references = store.state.waiting_references.clone();
    assert_eq!(references.values().copied().collect::<Vec<_>>(), vec![2, 2]);
    let first = store.get("named:3:a").unwrap().clone();
    store.begin();
    let second = plan(&store, &[note("a", 2)], None);
    store.commit(&second);
    assert_eq!(store.waiting_resources().cloned().collect::<Vec<_>>(), vec![id.clone()]);
    let release = plan(&store, std::slice::from_ref(&parent), None);
    store.commit(&release);
    assert_eq!(store.waiting_resources().count(), 0);
    assert!(store.state.waiting_by_link.is_empty());
    assert!(store.state.waiting_usage.is_empty());
    assert!(store.state.waiting_references.is_empty());
    assert!(store.state.unresolved.is_empty());
    store.take_back();
    assert!(Rc::ptr_eq(store.get("named:3:a").unwrap(), &first));
    let parent_key = encode_sync_key(parent.key().unwrap());
    assert!(store.get(&parent_key).is_none());
    assert_eq!(store.state.waiting.len(), 2);
    assert_eq!(store.state.waiting_usage, usage);
    assert_eq!(store.state.waiting_references, references);
    assert_eq!(store.state.unresolved.len(), 2);
    assert_eq!(store.state.waiting_by_link.get(&parent_key).map(|links| links.len()), Some(2));
    assert_eq!(store.waiting_resources().cloned().collect::<Vec<_>>(), vec![id]);
    let again = plan(&store, std::slice::from_ref(&parent), None);
    store.commit(&again);
    assert!(store.state.waiting.is_empty());
    assert_eq!(store.waiting_resources().count(), 0);
}

#[test]
fn a_deferred_author_check_keeps_its_own_copy_of_the_input_and_identity() {
    let mut store = SyncRecordStore::default();
    let incoming = note("outside", 2);
    let mut author = editor();
    author.author.name_prefix = Some("local-".into());
    author.author.identity = Identity { user_id: Some("moderator".into()), ..Identity::default() };
    let held = plan(&store, std::slice::from_ref(&incoming), Some(&author));
    assert_eq!(held.result.waiting[0], incoming);
    assert!(held.accepted.is_empty());
    store.commit(&held);
    assert_eq!(store.state.unconfirmed.get("named:3:outside").map(Vec::len), Some(1));
    // Rust values are the caller's to change without reaching the store:
    // changing them shows the store kept copies.
    author.author.identity.user_id = Some("changed".into());
    let _changed = incoming.with("data", json!({ "contents": "changed" }));
    let release = plan(&store, &[note("outside", 1)], None);
    store.commit(&release);
    assert!(store.state.unconfirmed.is_empty());
    let data = store.get("named:3:outside").unwrap().data().cloned().unwrap();
    assert_eq!(data["contents"], "outside");
    assert_eq!(data["modifiedBy"], "moderator");
}
