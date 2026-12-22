//! Port of `packages/engine/core/test/sync/local.test.ts`.

use std::rc::Rc;

use serde_json::{Map, Value, json};

use super::devices::{CreateSpec, SimDevice, page_a, page_json};
use super::support::last_writes;
use crate::error::EngineError;
use crate::features::transfer::limits::DEFAULT_BUNDLE_LIMITS;
use crate::sync::local::{SyncLocalChangeInput, plan_local_change};
use crate::sync::plan::{SyncPlan, commit_sync_plan};
use crate::sync::records::{SyncLocalChange, SyncRemoved};
use crate::sync::state::{SyncDocumentView, SyncOrdering, SyncShown, SyncState, empty_sync_state};
use crate::sync::{SyncRecord, SyncRevision, decode_sync_key};

const NOTE: &str = "named:3:file-note";
const NOTE_POPUP: &str = "base:3:obj:11";
const REPLY: &str = "named:3:file-reply";

fn key_json(key: &str) -> Value {
    decode_sync_key(key).unwrap().to_value()
}

/// A popup of `key` named `name` (`popupOf`).
fn popup_of(key: &str, name: &str, n: f64) -> SyncRecord {
    SyncRecord::from_value(json!({
        "type": "annotation",
        "key": key_json(&format!("named:3:{name}")),
        "rev": SyncRevision { n, session: "other".into() }.to_value(),
        "data": { "subtype": "popup", "page": page_json(page_a()), "nm": name, "reply": null, "parent": key_json(key), "contents": "" },
        "resources": {},
    }))
}

/// A stamp named `name` replying to `parent` (`reply`).
fn reply(name: &str, parent: &str) -> SyncRecord {
    popup_of(parent, name, 1.0)
        .with(
            "data",
            json!({ "subtype": "stamp", "page": page_json(page_a()), "nm": name, "contents": "edited", "reply": { "to": key_json(parent), "type": "reply" } }),
        )
        .with("resources", json!({ "appearance": format!("sha256-{}", "a".repeat(64)) }))
}

fn tombstone_of(record: &SyncRecord) -> SyncRecord {
    record.with("data", Value::Null).with("resources", json!({}))
}

fn deleted() -> SyncRecord {
    tombstone_of(&reply("file-note", NOTE))
}

/// A document that shows nothing, and came with the note and its reply.
struct Bare;

impl SyncDocumentView for Bare {
    fn shown_of(&self, _key: &str) -> Option<SyncShown> {
        None
    }

    fn linked_to(&self, _key: &str) -> Vec<String> {
        Vec::new()
    }

    fn came_with_file(&self, key: &str) -> bool {
        key == NOTE || key == REPLY
    }

    fn file_of(&self, _key: &str) -> Option<SyncShown> {
        None
    }
}

fn batch(
    records: &[SyncRecord],
    removed: &[SyncRecord],
    items: u64,
) -> Result<SyncPlan, EngineError> {
    let mut limits = DEFAULT_BUNDLE_LIMITS;
    limits.items = items;
    let change = SyncLocalChange {
        records: records.to_vec(),
        removed: removed
            .iter()
            .map(|record| SyncRemoved {
                key: record.key().unwrap().clone(),
                data: record.data().unwrap().clone(),
                resources: record.resources(),
            })
            .collect(),
        ..SyncLocalChange::default()
    };
    plan_local_change(SyncLocalChangeInput {
        state: &empty_sync_state(SyncOrdering::Client),
        change: &change,
        submission_id: None,
        document: &Bare,
        limits: Some(limits),
    })
}

fn committed(plan: &SyncPlan) -> SyncState {
    let mut state = empty_sync_state(SyncOrdering::Client);
    commit_sync_plan(&mut state, plan);
    state
}

fn waiting_keys(on: &SimDevice) -> Vec<String> {
    let mut keys: Vec<String> = on.state.waiting.keys().cloned().collect();
    keys.sort();
    keys
}

fn deletion(key: &str) -> SyncRecord {
    SyncRecord::from_value(json!({
        "type": "annotation", "key": key_json(key), "rev": { "n": 1, "session": "other" },
        "data": null, "resources": {},
    }))
}

// ts: packages/engine/core/test/sync/local.test.ts:62
#[test]
fn retains_the_final_revision_link_and_bytes_of_each_child_removed_with_its_parent() {
    let edited = reply("file-reply", NOTE);
    let created = reply("new-reply", REPLY);
    let popup = popup_of(REPLY, "new-popup", 1.0);
    let children = [edited, created, popup];
    let mut records = children.to_vec();
    records.push(deleted());
    let state = committed(&batch(&records, &children, 10).unwrap());
    for record in &children {
        let key = record.key_text().unwrap();
        assert_eq!(state.waiting.get(key).map(|waiting| (**waiting).clone()), Some(record.clone()));
        assert!(Rc::ptr_eq(&state.records[key], &state.waiting[key]));
    }
    assert!(state.records[NOTE].is_delete());
}

// ts: packages/engine/core/test/sync/local.test.ts:76
#[test]
fn keeps_an_accepted_child_at_capacity_unless_the_child_was_explicitly_deleted() {
    let edited = reply("file-reply", NOTE);
    let tombstone = tombstone_of(&edited);
    let state = committed(
        &batch(&[tombstone.clone(), deleted()], std::slice::from_ref(&edited), 0).unwrap(),
    );
    assert_eq!(state.waiting.len(), 0);
    assert!(state.records[REPLY].is_delete());
    assert_eq!(state.records[REPLY].rev(), tombstone.rev());
    let kept =
        committed(&batch(&[edited.clone(), deleted()], std::slice::from_ref(&edited), 0).unwrap());
    assert_eq!(kept.waiting.get(REPLY).map(|waiting| (**waiting).clone()), Some(edited));
}

// ts: packages/engine/core/test/sync/local.test.ts:86
#[test]
fn lets_what_a_delete_took_with_it_wait_for_it_as_it_stands() {
    let mut on = SimDevice::me();
    on.delete(NOTE);
    assert_eq!(waiting_keys(&on), vec![NOTE_POPUP, REPLY]);
    let stored = &on.state.records[NOTE];
    assert_eq!(stored.field("rev"), Some(&json!({ "n": 1, "session": "me" })));
    assert_eq!(stored.field("data"), Some(&Value::Null));
    assert_eq!(
        stored.field("owner"),
        Some(&json!({ "author": null, "userId": null, "createdBy": null, "groupId": null }))
    );
}

// ts: packages/engine/core/test/sync/local.test.ts:97
#[test]
fn puts_back_what_an_undo_brought_back_as_it_stands_now_deleted_elsewhere_since_it_goes_again() {
    let mut on = SimDevice::me();
    on.delete(NOTE);
    on.receive(&[deletion(REPLY)], None);
    on.undo();
    assert!(on.annotation_at(NOTE).is_some());
    assert!(on.annotation_at(NOTE_POPUP).is_some());
    assert!(on.annotation_at(REPLY).is_none());
}

// ts: packages/engine/core/test/sync/local.test.ts:115
#[test]
fn writes_what_an_undo_brought_back_only_where_what_stands_for_it_differs_from_what_came_back() {
    let mut on = SimDevice::me();
    on.delete(NOTE);
    let waiting = on.state.waiting[REPLY].clone();
    let mut data: Map<String, Value> = waiting.data().unwrap().clone();
    data.insert("contents".into(), json!("later"));
    let later = waiting
        .with("rev", json!({ "n": 1, "session": "other" }))
        .with("data", Value::Object(data));
    on.receive(&[later], None);
    on.undo();
    let written: Vec<String> = last_writes(&on).into_iter().map(|write| write[1].clone()).collect();
    assert_eq!(written, vec![REPLY]);
    assert_eq!(on.annotation_at(REPLY).unwrap()["contents"], json!("later"));
    assert!(on.annotation_at(NOTE_POPUP).is_some());
}

// ts: packages/engine/core/test/sync/local.test.ts:131
#[test]
fn lets_an_annotation_an_undo_brought_back_wait_when_what_it_links_to_has_gone_since() {
    let mut on = SimDevice::me();
    on.delete(REPLY);
    on.receive(&[deletion(NOTE)], None);
    let change = on.undo().expect("an undo");
    let keys: Vec<&str> = change.records.iter().map(|record| record.key_text().unwrap()).collect();
    assert_eq!(keys, vec![REPLY]);
    assert!(on.annotation_at(REPLY).is_none());
    assert_eq!(on.state.waiting[REPLY].rev(), change.records[0].rev());
}

// ts: packages/engine/core/test/sync/local.test.ts:149
#[test]
fn gives_the_place_of_a_deleted_popup_to_one_that_waits_for_it() {
    let mut on = SimDevice::me();
    on.receive(&[popup_of(NOTE, "waiting", 1.0)], None);
    assert!(on.annotation_at("named:3:waiting").is_none());
    on.delete(NOTE_POPUP);
    assert!(on.annotation_at("named:3:waiting").is_some());
}

// ts: packages/engine/core/test/sync/local.test.ts:157
#[test]
fn keeps_the_place_of_a_popup_given_a_new_name_which_sorts_after_a_waiting_one_its_key_stays() {
    let mut on = SimDevice::me();
    on.delete(NOTE_POPUP);
    on.create(CreateSpec {
        popup_of: Some(NOTE.into()),
        named: Some(true),
        ..CreateSpec::default()
    });
    let mine = "named:3:me-1";
    on.receive(&[popup_of(NOTE, "n-other", 1.0)], None);
    assert!(on.annotation_at(mine).is_some());
    assert!(on.state.waiting.contains_key("named:3:n-other"));
    on.rename(mine, Some("z-renamed".into()));
    assert_eq!(on.annotation_at(mine).unwrap()["nm"], json!("z-renamed"));
    assert!(on.state.waiting.contains_key("named:3:n-other"));
}

// ts: packages/engine/core/test/sync/local.test.ts:170
#[test]
fn counts_each_local_update_to_the_same_key_once() {
    let mut on = SimDevice::me();
    let square = "named:7:file-square";
    on.update(square, vec![("contents", json!("changed"))]);
    on.update(square, vec![("contents", json!("again"))]);
    assert_eq!(
        on.state.records[square].rev(),
        Some(&SyncRevision { n: 2.0, session: "me".into() })
    );
    assert!(on.state.records[square].data().is_some());
}
