//! Port of `packages/engine/core/test/sync/plan.test.ts`.

use std::rc::Rc;

use indexmap::IndexMap;
use serde_json::{Value, json};

use super::devices::{
    NetworkOptions, Random, SimDevice, SimFile, SyncNetwork, expected_of, latest_of, page_b,
    page_json, random_edit,
};
use super::support::{
    SELF_ONLY, as_author, keys_of, last_writes, popup_of, reasons_of, record, reply_to,
};
use crate::auth::scope::permission_flags::permission_flags_of;
use crate::error::EngineErrorCode;
use crate::features::transfer::limits::DEFAULT_BUNDLE_LIMITS;
use crate::sync::SyncDropReason::{self, *};
use crate::sync::decode_sync_key;
use crate::sync::plan::{SyncApplyInput, commit_sync_plan, plan_sync_apply};
use crate::sync::rights::{Identity, SyncAuthor, SyncAuthorContext};
use crate::sync::state::SyncUnansweredWrite;
use crate::sync::state::{SyncServerState, SyncState};
use crate::sync::{SyncRecord, SyncRevision};

const NOTE: &str = "named:3:file-note";
const NOTE_POPUP: &str = "base:3:obj:11";
const REPLY: &str = "named:3:file-reply";

fn no_owner() -> Value {
    json!({ "author": null, "userId": null, "createdBy": null, "groupId": null })
}

fn text(fields: Value) -> Option<Value> {
    let mut data = json!({ "subtype": "text" });
    for (field, value) in fields.as_object().unwrap() {
        data[field] = value.clone();
    }
    Some(data)
}

fn contents_of(on: &SimDevice, key: &str) -> Value {
    on.annotation_at(key).expect("shown")["contents"].clone()
}

fn waiting_keys(on: &SimDevice) -> Vec<String> {
    let mut keys: Vec<String> = on.state.waiting.keys().cloned().collect();
    keys.sort();
    keys
}

// ts: packages/engine/core/test/sync/plan.test.ts:68
#[test]
fn applies_a_later_record_and_leaves_an_equal_or_earlier_one_superseded() {
    let mut on = SimDevice::me();
    let two = || record(NOTE, (2.0, "b"), text(json!({ "contents": "two" })));
    assert_eq!(on.receive(&[two()], None).applied.len(), 1);
    let again = on.receive(
        &[
            two(),
            record(NOTE, (2.0, "a"), text(json!({ "contents": "earlier" }))),
            record(NOTE, (1.0, "z"), text(json!({ "contents": "earlier" }))),
        ],
        None,
    );
    assert_eq!(again.superseded.len(), 3);
    assert!(on.plans.last().unwrap().writes.is_empty());
    assert_eq!(contents_of(&on, NOTE), json!("two"));
}

// ts: packages/engine/core/test/sync/plan.test.ts:83
#[test]
fn drops_what_is_not_valid_with_its_reason_and_throws_for_none_of_it() {
    let a = "named:3:a";
    let square = |rev: (f64, &str)| record(a, rev, Some(json!({})));
    let with = |fields: Value| record(a, (1.0, "s"), Some(fields));
    let cases: Vec<(SyncRecord, SyncDropReason)> = vec![
        (square((0.0, "s")), InvalidRevision),
        (square((1.5, "s")), InvalidRevision),
        (square((9_007_199_254_740_992.0, "s")), InvalidRevision),
        (square((1.0, "")), InvalidRevision),
        (square((1.0, "s")).with("key", json!({ "kind": "named", "name": "a" })), InvalidKey),
        (record("base:3:obj:99", (1.0, "s"), Some(json!({}))), InvalidKey),
        (with(json!({ "page": page_json(page_b()) })), InvalidKey),
        (record(a, (1.0, "s"), reply_to("named:7:file-square")), InvalidLink),
        (record(a, (1.0, "s"), reply_to(a)), InvalidLink),
        (
            with(
                json!({ "subtype": "text", "reply": { "to": decode_sync_key(NOTE).unwrap().to_value(), "type": "other" } }),
            ),
            InvalidLink,
        ),
        (with(json!({ "subtype": "popup", "parent": null })), InvalidLink),
        (with(json!({ "subtype": "widget" })), UnsupportedKind),
        (with(json!({ "subtype": "unsupported" })), UnsupportedKind),
        (with(json!({ "subtype": 7 })), UnsupportedKind),
        (square((1.0, "s")).with("type", json!("form")), UnsupportedKind),
        (square((1.0, "s")).with("owner", no_owner()), InvalidOwner),
        (record(a, (1.0, "s"), None).with("owner", json!({ "userId": "x" })), InvalidOwner),
    ];
    let mut on = SimDevice::me();
    let records: Vec<SyncRecord> = cases.iter().map(|(item, _)| item.clone()).collect();
    let result = on.receive(&records, None);
    let expected: Vec<SyncDropReason> = cases.iter().map(|(_, reason)| *reason).collect();
    assert_eq!(reasons_of(&result), expected);
    assert!(result.applied.is_empty());
    assert!(on.plans.last().unwrap().writes.is_empty());
}

// ts: packages/engine/core/test/sync/plan.test.ts:122
#[test]
fn refuses_a_call_with_more_records_than_the_items_limit_before_it_changes_anything() {
    let on = SimDevice::me();
    let records = [
        record("named:3:a", (1.0, "s"), Some(json!({}))),
        record("named:3:b", (1.0, "s"), Some(json!({}))),
    ];
    let mut limits = DEFAULT_BUNDLE_LIMITS;
    limits.items = 1;
    let error = plan_sync_apply(SyncApplyInput {
        state: &on.state,
        records: &records,
        document: &on,
        author: None,
        limits: Some(limits),
    })
    .expect_err("refused");
    assert_eq!(error.code, EngineErrorCode::PayloadTooLarge);
}

/// `keeps every trusted %s row across transfers at the waiting limit`, for
/// one order.
fn keeps_every_trusted_row_across_transfers_at_the_waiting_limit(answered: bool) {
    let on = SimDevice::new("me", Rc::new(SimFile::new(None)), answered, None, None);
    let mut limits = DEFAULT_BUNDLE_LIMITS;
    limits.items = 2;
    let parent = record("named:3:missing", (1.0, "s"), Some(json!({})));
    let children: Vec<SyncRecord> = ["a", "b", "c"]
        .iter()
        .map(|name| record(&format!("named:3:{name}"), (1.0, "s"), reply_to("named:3:missing")))
        .collect();
    let other = record("named:3:other", (1.0, "s"), Some(json!({})));
    let mut state = on.state.clone();
    let mut deliver = |records: &[SyncRecord]| {
        let plan = plan_sync_apply(SyncApplyInput {
            state: &state,
            records,
            document: &on,
            author: None,
            limits: Some(limits),
        })
        .unwrap();
        commit_sync_plan(&mut state, &plan);
        assert!(plan.result.dropped.is_empty());
        (plan, state.clone())
    };
    assert_eq!(deliver(&children[..2]).0.result.waiting.len(), 2);
    let (second, state) = deliver(&[other.clone(), children[2].clone()]);
    assert_eq!(second.result.applied, vec![other]);
    assert_eq!(second.result.waiting, vec![children[2].clone()]);
    assert_eq!(state.waiting.len(), 3);
    let (last, state) = deliver(&[parent]);
    assert_eq!(last.writes.len(), 4);
    assert!(state.waiting.is_empty());
    assert!(state.waiting_by_link.is_empty());
    assert_eq!(state.records.len(), 5);
}

// ts: packages/engine/core/test/sync/plan.test.ts:135
#[test]
fn keeps_every_trusted_client_row_across_transfers_at_the_waiting_limit() {
    keeps_every_trusted_row_across_transfers_at_the_waiting_limit(false);
}

// ts: packages/engine/core/test/sync/plan.test.ts:135
#[test]
fn keeps_every_trusted_server_row_across_transfers_at_the_waiting_limit() {
    keeps_every_trusted_row_across_transfers_at_the_waiting_limit(true);
}

/// An author with every right and only a user id (the tests' inline
/// author).
fn writer_named(user_id: &str) -> SyncAuthorContext {
    SyncAuthorContext {
        author: SyncAuthor {
            identity: Identity { user_id: Some(user_id.into()), ..Identity::default() },
            scope: vec!["*".into()],
            name_prefix: None,
        },
        permission_flags: permission_flags_of(None),
        protection: None,
    }
}

// ts: packages/engine/core/test/sync/plan.test.ts:166
#[test]
fn places_each_checked_early_reply_directly_after_its_parent_within_a_transfer() {
    let mut on = SimDevice::me();
    let author = writer_named("Ann");
    let records: Vec<SyncRecord> = ["a", "b"]
        .iter()
        .flat_map(|name| {
            [
                record(
                    &format!("named:3:{name}-reply"),
                    (1.0, "s"),
                    reply_to(&format!("named:3:{name}")),
                ),
                record(&format!("named:3:{name}"), (1.0, "s"), Some(json!({}))),
            ]
        })
        .collect();
    assert_eq!(on.receive(&records, Some(&author)).applied, records);
    assert_eq!(
        last_writes(&on),
        vec![
            vec!["create", "named:3:a"],
            vec!["create", "named:3:a-reply"],
            vec!["create", "named:3:b"],
            vec!["create", "named:3:b-reply"],
        ]
    );
}

// ts: packages/engine/core/test/sync/plan.test.ts:186
#[test]
fn drops_a_checked_input_that_exceeds_the_waiting_limits_as_waiting_full() {
    let on = SimDevice::me();
    let author = writer_named("writer");
    let mut state: SyncState = on.state.clone();
    let mut limits = DEFAULT_BUNDLE_LIMITS;
    limits.items = 3;
    let mut reasons = Vec::new();
    for name in ["a", "b", "c", "d"] {
        let records = [record(&format!("named:3:{name}"), (1.0, "s"), reply_to("named:3:absent"))];
        let plan = plan_sync_apply(SyncApplyInput {
            state: &state,
            records: &records,
            document: &on,
            author: Some(&author),
            limits: Some(limits),
        })
        .unwrap();
        commit_sync_plan(&mut state, &plan);
        reasons.extend(reasons_of(&plan.result));
    }
    assert_eq!(state.waiting.len(), 3);
    assert_eq!(reasons, vec![WaitingFull]);

    let mut tight = DEFAULT_BUNDLE_LIMITS;
    tight.manifest_bytes = 200;
    let mut big_data = reply_to("named:3:absent").unwrap();
    big_data["contents"] = json!("x".repeat(300));
    let records = [record("named:3:big", (1.0, "s"), Some(big_data))];
    let big = plan_sync_apply(SyncApplyInput {
        state: &on.state,
        records: &records,
        document: &on,
        author: Some(&author),
        limits: Some(tight),
    })
    .unwrap();
    assert_eq!(reasons_of(&big.result), vec![WaitingFull]);
}

// ts: packages/engine/core/test/sync/plan.test.ts:227
#[test]
fn makes_an_annotation_whose_record_has_no_name_under_its_key_and_finds_it_by_the_key_after() {
    let mut on = SimDevice::me();
    on.receive(
        &[record("named:3:k", (1.0, "s"), Some(json!({ "nm": null, "contents": "one" })))],
        None,
    );
    assert_eq!(on.annotation_at("named:3:k").unwrap()["nm"], Value::Null);
    on.receive(
        &[record("named:3:k", (2.0, "s"), Some(json!({ "nm": null, "contents": "two" })))],
        None,
    );
    assert_eq!(last_writes(&on), vec![vec!["update", "named:3:k"]]);
    assert_eq!(contents_of(&on, "named:3:k"), json!("two"));
}

// ts: packages/engine/core/test/sync/plan.test.ts:236
#[test]
fn applies_a_record_whose_name_is_not_its_keys_for_a_named_key_and_a_base_key() {
    let mut on = SimDevice::me();
    let result = on.receive(
        &[
            record(NOTE, (1.0, "x"), text(json!({ "nm": "another-name", "open": false }))),
            record("base:3:obj:12", (1.0, "x"), Some(json!({ "nm": "given" }))),
            record("named:3:made", (1.0, "x"), Some(json!({ "nm": "not-made" }))),
        ],
        None,
    );
    assert!(result.dropped.is_empty());
    assert_eq!(result.applied.len(), 3);
    assert_eq!(on.annotation_at(NOTE).unwrap()["nm"], json!("another-name"));
    assert!(on.annotation_at(REPLY).is_some());
    assert_eq!(on.annotation_at("base:3:obj:12").unwrap()["nm"], json!("given"));
    assert_eq!(on.annotation_at("named:3:made").unwrap()["nm"], json!("not-made"));
}

// ts: packages/engine/core/test/sync/plan.test.ts:251
#[test]
fn removes_a_deleted_annotation_with_what_links_to_it_which_waits_for_it_and_comes_back_with_it() {
    let mut on = SimDevice::me();
    let result = on.receive(&[record(NOTE, (1.0, "x"), None)], None);
    assert_eq!(result.applied.len(), 1);
    assert_eq!(last_writes(&on), vec![vec!["remove", NOTE, NOTE_POPUP, REPLY]]);
    assert_eq!(waiting_keys(&on), vec![NOTE_POPUP, REPLY]);
    assert_eq!(
        on.state.waiting[REPLY].rev(),
        Some(&SyncRevision { n: 0.0, session: String::new() })
    );

    // A reply's own record replaces its waiting copy while it waits.
    let mut changed = reply_to(NOTE).unwrap();
    changed["contents"] = json!("changed while away");
    on.receive(&[record(REPLY, (1.0, "y"), Some(changed))], None);
    assert_eq!(on.state.waiting[REPLY].rev(), Some(&SyncRevision { n: 1.0, session: "y".into() }));

    on.receive(
        &[record(NOTE, (2.0, "x"), text(json!({ "nm": "file-note", "open": false })))],
        None,
    );
    let writes: Vec<Vec<String>> =
        last_writes(&on).into_iter().map(|write| write.into_iter().take(2).collect()).collect();
    assert_eq!(
        writes,
        vec![vec!["create", NOTE], vec!["create", NOTE_POPUP], vec!["create", REPLY]]
    );
    assert_eq!(contents_of(&on, REPLY), json!("changed while away"));
    assert_eq!(on.state.waiting.len(), 0);
}

// ts: packages/engine/core/test/sync/plan.test.ts:273
#[test]
fn shows_no_annotations_that_link_in_a_circle_they_wait() {
    let mut on = SimDevice::me();
    // The note would reply to its own reply.
    let mut data = reply_to(REPLY).unwrap();
    data["nm"] = json!("file-note");
    let result = on.receive(&[record(NOTE, (1.0, "x"), Some(data))], None);
    assert_eq!(keys_of(&result.waiting), vec![NOTE]);
    assert!(on.annotation_at(NOTE).is_none());
    assert!(on.annotation_at(REPLY).is_none());
    assert_eq!(waiting_keys(&on), vec![NOTE_POPUP, NOTE, REPLY]);

    let mut pair = SimDevice::me();
    pair.receive(
        &[
            record("named:3:a", (1.0, "x"), reply_to("named:3:b")),
            record("named:3:b", (1.0, "x"), reply_to("named:3:a")),
        ],
        None,
    );
    assert!(pair.annotation_at("named:3:a").is_none());
    assert!(pair.annotation_at("named:3:b").is_none());
}

// ts: packages/engine/core/test/sync/plan.test.ts:291
#[test]
fn gives_an_annotation_one_popup_the_files_first_then_the_one_whose_key_sorts_first() {
    let mut on = SimDevice::me();
    let late = on.receive(&[record("named:3:a", (1.0, "x"), popup_of(NOTE))], None);
    assert_eq!(keys_of(&late.waiting), vec!["named:3:a"]);

    on.receive(&[record(NOTE_POPUP, (1.0, "x"), None)], None);
    assert!(on.annotation_at("named:3:a").is_some());

    on.receive(&[record("named:3:0", (1.0, "x"), popup_of(NOTE))], None);
    assert_eq!(last_writes(&on), vec![vec!["remove", "named:3:a"], vec!["create", "named:3:0"]]);
    assert!(on.state.waiting.contains_key("named:3:a"));
}

// ts: packages/engine/core/test/sync/plan.test.ts:307
#[test]
fn keeps_aside_what_arrives_for_an_annotation_with_an_unanswered_write_the_latest_of_it() {
    let on = SimDevice::me();
    let mut state = on.state.clone();
    state.server = Some(SyncServerState {
        kept_aside: IndexMap::new(),
        unanswered: IndexMap::from([(
            NOTE.to_owned(),
            vec![SyncUnansweredWrite {
                submission_id: "op".into(),
                rev: SyncRevision { n: 1.0, session: "me".into() },
            }],
        )]),
    });
    let records = [
        record(NOTE, (3.0, "x"), text(json!({ "contents": "three" }))),
        record(NOTE, (2.0, "x"), text(json!({ "contents": "two" }))),
    ];
    let plan = plan_sync_apply(SyncApplyInput {
        state: &state,
        records: &records,
        document: &on,
        author: None,
        limits: None,
    })
    .unwrap();
    assert!(plan.writes.is_empty());
    assert_eq!(keys_of(&plan.result.kept_aside), vec![NOTE]);
    assert_eq!(plan.result.superseded.len(), 1);
    assert_eq!(plan.pending.server.as_ref().unwrap().kept_aside[NOTE].rev().unwrap().n, 3.0);
}

/// Upstream shuffles with `sort(() => random.next() - 0.5)`, whose order is
/// V8's sort's. This shuffles with Fisher-Yates on the same numbers: the
/// test asks for any order of the parts, so each run still applies the
/// snapshot in a random order, but not upstream's.
fn shuffled(items: &[SyncRecord], random: &mut Random) -> Vec<SyncRecord> {
    let mut items = items.to_vec();
    for at in (1..items.len()).rev() {
        let other = random.int(at + 1);
        items.swap(at, other);
    }
    items
}

// ts: packages/engine/core/test/sync/plan.test.ts:330
#[test]
fn ends_the_same_when_a_snapshot_is_applied_in_parts_in_any_order_of_the_parts() {
    let mut random = Random::new(77);
    let mut network = SyncNetwork::new(NetworkOptions { devices: 2, ..NetworkOptions::default() });
    for edit in 0..60 {
        network.edit(edit % 2, |author| random_edit(author, &mut random));
        if !network.pending.is_empty() {
            network.deliver_one(&mut random, Default::default());
        }
    }
    let snapshot: Vec<SyncRecord> = latest_of(&network.sent).into_values().collect();
    let expected = expected_of(&latest_of(&snapshot), &network.file);
    for _ in 0..10 {
        let mut order = shuffled(&snapshot, &mut random);
        let mut on = SimDevice::new("reader", Rc::clone(&network.file), false, None, None);
        while !order.is_empty() {
            let count = (1 + random.int(5)).min(order.len());
            let part: Vec<SyncRecord> = order.drain(..count).collect();
            on.receive(&part, None);
        }
        assert_eq!(on.snapshot(), expected);
    }
}

fn owner() -> Value {
    json!({ "author": "Ann", "userId": "ann", "createdBy": "ann", "groupId": null })
}

// ts: packages/engine/core/test/sync/plan.test.ts:351
#[test]
fn keeps_the_owner_a_trusted_delete_names() {
    let mut on = SimDevice::me();
    on.receive(&[record(NOTE, (1.0, "x"), None).with("owner", owner())], None);
    let stored = &on.state.records[NOTE];
    assert_eq!(stored.field("rev"), Some(&json!({ "n": 1, "session": "x" })));
    assert_eq!(stored.field("data"), Some(&Value::Null));
    assert_eq!(stored.field("owner"), Some(&owner()));
    on.receive(&[record("named:3:none", (1.0, "x"), None)], None);
    let stored = &on.state.records["named:3:none"];
    assert_eq!(stored.field("rev"), Some(&json!({ "n": 1, "session": "x" })));
    assert_eq!(stored.field("data"), Some(&Value::Null));
}

// ts: packages/engine/core/test/sync/plan.test.ts:366
#[test]
fn takes_the_owner_of_a_delete_applied_as_an_author_from_what_is_there_not_from_the_record() {
    let mut on = SimDevice::me();
    let admin = SyncAuthorContext {
        author: SyncAuthor {
            identity: Identity {
                user_id: Some("admin".into()),
                display_name: Some("Admin".into()),
                ..Identity::default()
            },
            scope: vec!["*".into()],
            name_prefix: None,
        },
        permission_flags: permission_flags_of(None),
        protection: None,
    };
    on.receive(&[record(NOTE, (1.0, "x"), None).with("owner", owner())], Some(&admin));
    assert_eq!(on.state.records[NOTE].field("owner"), Some(&no_owner()));
}

fn bens(rev: (f64, &str)) -> SyncRecord {
    record(
        "named:3:bens",
        rev,
        Some(
            json!({ "userId": "ben", "author": "ben", "createdBy": "ben", "modifiedBy": "ben", "contents": "ben" }),
        ),
    )
}

// ts: packages/engine/core/test/sync/plan.test.ts:400
#[test]
fn applies_an_admins_delete_of_someone_elses_annotation() {
    let mut on = SimDevice::me();
    on.receive(&[bens((1.0, "b"))], Some(&as_author("ben", &SELF_ONLY)));
    let result =
        on.receive(&[record("named:3:bens", (2.0, "a"), None)], Some(&as_author("admin", &["*"])));
    assert_eq!(result.applied.len(), 1);
    assert!(on.annotation_at("named:3:bens").is_none());
}

// ts: packages/engine/core/test/sync/plan.test.ts:408
#[test]
fn drops_a_self_authors_change_to_someone_elses_annotation() {
    let mut on = SimDevice::me();
    on.receive(&[bens((1.0, "b"))], Some(&as_author("ben", &SELF_ONLY)));
    let result = on.receive(
        &[
            record("named:3:bens", (2.0, "m"), Some(json!({ "contents": "mallory" }))),
            record("named:3:bens", (3.0, "m"), None),
        ],
        Some(&as_author("mallory", &SELF_ONLY)),
    );
    assert_eq!(reasons_of(&result), vec![PermissionDenied, PermissionDenied]);
    assert_eq!(contents_of(&on, "named:3:bens"), json!("ben"));
}

// ts: packages/engine/core/test/sync/plan.test.ts:425
#[test]
fn stamps_what_an_author_writes_as_their_own_write_would_be() {
    let mut on = SimDevice::me();
    on.receive(
        &[record(
            "named:3:new",
            (1.0, "b"),
            Some(json!({ "userId": "someone else", "author": "forged" })),
        )],
        Some(&as_author("ben", &SELF_ONLY)),
    );
    let made = on.annotation_at("named:3:new").unwrap();
    let fields = |annotation: &serde_json::Map<String, Value>, names: &[&str]| -> Vec<Value> {
        names.iter().map(|name| annotation.get(*name).cloned().unwrap_or(Value::Null)).collect()
    };
    assert_eq!(
        fields(made, &["userId", "author", "createdBy", "modifiedBy", "importedBy"]),
        vec![json!("ben"), json!("ben"), json!("ben"), json!("ben"), Value::Null]
    );
    assert_eq!(made.get("importedBy"), Some(&Value::Null));
    on.receive(
        &[record(
            "named:3:new",
            (2.0, "a"),
            Some(json!({ "contents": "moderated", "userId": "admin" })),
        )],
        Some(&as_author("admin", &["*"])),
    );
    let moderated = on.annotation_at("named:3:new").unwrap();
    assert_eq!(
        fields(moderated, &["userId", "createdBy", "modifiedBy"]),
        vec![json!("ben"), json!("ben"), json!("admin")]
    );
}

// ts: packages/engine/core/test/sync/plan.test.ts:451
#[test]
fn refuses_every_record_in_a_document_whose_signatures_forbid_annotating() {
    let mut on = SimDevice::me();
    let mut admin = as_author("admin", &["*"]);
    admin.protection = Some(
        serde_json::from_value(json!({
            "enforced": "fill", "judged": "fill", "certification": null, "fieldLocks": [], "policyVersion": 1
        }))
        .unwrap(),
    );
    let result = on.receive(&[record("named:3:a", (1.0, "s"), Some(json!({})))], Some(&admin));
    assert_eq!(reasons_of(&result), vec![ProtectedDocument]);
}

// ts: packages/engine/core/test/sync/plan.test.ts:464
#[test]
fn refuses_an_author_with_no_user_id_with_invalid_arg_once_before_any_record_is_looked_at() {
    let on = SimDevice::me();
    let kiosk = SyncAuthorContext {
        author: SyncAuthor {
            identity: Identity { display_name: Some("Kiosk".into()), ..Identity::default() },
            scope: vec!["*".into()],
            name_prefix: None,
        },
        permission_flags: permission_flags_of(None),
        protection: None,
    };
    // Not a drop per record: an invalid record, and no record at all, throw
    // the same.
    let batches = [
        vec![
            record("named:3:a", (1.0, "s"), Some(json!({}))),
            record("base:9:obj:1", (1.0, "s"), Some(json!({}))),
        ],
        vec![],
    ];
    for records in batches {
        let error = plan_sync_apply(SyncApplyInput {
            state: &on.state,
            records: &records,
            document: &on,
            author: Some(&kiosk),
            limits: None,
        })
        .expect_err("refused");
        assert_eq!(error.code, EngineErrorCode::InvalidArg);
    }
}

const HELD: &str = "named:3:ben:note";

const MODERATOR: [&str; 5] = [
    "annotations:create:self",
    "annotations:update:self",
    "annotations:delete:self",
    "annotations:update:all",
    "annotations:delete:all",
];

/// `as(userId, scope)` of the waiting changes: no display name, and the
/// names it makes start with its user id.
fn sender(user_id: &str, scope: &[&str]) -> SyncAuthorContext {
    let mut author = as_author(user_id, scope);
    author.author.identity.display_name = None;
    author.author.name_prefix = Some(format!("{user_id}:"));
    author
}

/// `as(userId, selfOnly)`.
fn reviewer(user_id: &str) -> SyncAuthorContext {
    sender(user_id, &MODERATOR[..3])
}

fn moderator(user_id: &str) -> SyncAuthorContext {
    sender(user_id, &MODERATOR)
}

type Sent = (SyncAuthorContext, SyncRecord);

/// `message(author, n, session, contents)`: `None` deletes the note.
fn message(author: SyncAuthorContext, rev: (f64, &str), contents: Option<&str>) -> Sent {
    (author, record(HELD, rev, contents.map(|contents| json!({ "contents": contents }))))
}

fn bens_note() -> Sent {
    message(reviewer("ben"), (1.0, "ben"), Some("original"))
}

/// The contents of the note once the messages have arrived in this order;
/// `None` when it isn't there.
fn after(messages: &[&Sent]) -> Option<Value> {
    let mut on = SimDevice::me();
    for (author, record) in messages {
        on.receive(std::slice::from_ref(record), Some(author));
    }
    assert!(on.state.unconfirmed.is_empty());
    on.annotation_at(HELD).map(|annotation| annotation["contents"].clone())
}

/// `applies a moderator's %s in every order, though someone else sends its
/// revision`.
fn applies_a_moderators_change_in_every_order(contents: Option<&str>) {
    let note = &bens_note();
    let real = &message(moderator("carol"), (2.0, "carol"), contents);
    let copy = &message(reviewer("mallory"), (2.0, "carol"), Some("forged"));
    for (at, order) in [
        [note, real, copy],
        [note, copy, real],
        [real, note, copy],
        [copy, note, real],
        [real, copy, note],
        [copy, real, note],
    ]
    .iter()
    .enumerate()
    {
        assert_eq!(after(order), contents.map(|contents| json!(contents)), "order {at}");
    }
}

// ts: packages/engine/core/test/sync/plan.test.ts:515
#[test]
fn applies_a_moderators_edit_in_every_order_though_someone_else_sends_its_revision() {
    applies_a_moderators_change_in_every_order(Some("moderated"));
}

// ts: packages/engine/core/test/sync/plan.test.ts:515
#[test]
fn applies_a_moderators_delete_in_every_order_though_someone_else_sends_its_revision() {
    applies_a_moderators_change_in_every_order(None);
}

// ts: packages/engine/core/test/sync/plan.test.ts:536
#[test]
fn keeps_the_first_of_two_allowed_changes_with_one_revision_also_when_they_waited() {
    let note = &bens_note();
    let carols = &message(moderator("carol"), (2.0, "same"), Some("from carol"));
    let danas = &message(moderator("dana"), (2.0, "same"), Some("from dana"));
    assert_eq!(after(&[note, carols, danas]), Some(json!("from carol")));
    assert_eq!(after(&[carols, danas, note]), Some(json!("from carol")));
    assert_eq!(after(&[note, danas, carols]), Some(json!("from dana")));
    assert_eq!(after(&[danas, carols, note]), Some(json!("from dana")));
}

/// `counts a waiting change once when its author sends it again with %s`.
fn counts_a_waiting_change_once(changed: impl FnOnce(&mut SyncAuthor)) {
    let mut on = SimDevice::me();
    let (author, removal) = message(moderator("carol"), (2.0, "carol"), None);
    let removal = [removal];
    assert_eq!(on.receive(&removal, Some(&author)).waiting, removal);
    let usage = on.state.waiting_usage.clone();
    let mut context = author;
    changed(&mut context.author);
    assert_eq!(on.receive(&removal, Some(&context)).superseded, removal);
    assert_eq!(on.state.unconfirmed[HELD].len(), 1);
    assert_eq!(on.state.waiting_usage, usage);
}

// ts: packages/engine/core/test/sync/plan.test.ts:545
#[test]
fn counts_a_waiting_change_once_when_its_author_sends_it_again_with_its_permissions_in_another_order()
 {
    counts_a_waiting_change_once(|author| author.scope.reverse());
}

// ts: packages/engine/core/test/sync/plan.test.ts:545
#[test]
fn counts_a_waiting_change_once_when_its_author_sends_it_again_with_one_more_permission() {
    counts_a_waiting_change_once(|author| author.scope.push("annotations:set-group:all".into()));
}

// ts: packages/engine/core/test/sync/plan.test.ts:545
#[test]
fn counts_a_waiting_change_once_when_its_author_sends_it_again_with_a_new_display_name() {
    counts_a_waiting_change_once(|author| author.identity.display_name = Some("Carol".into()));
}

// ts: packages/engine/core/test/sync/plan.test.ts:561
#[test]
fn checks_a_waiting_change_with_the_rights_it_came_with_and_a_later_one_with_its_own() {
    let note = &bens_note();
    let before = &message(reviewer("carol"), (2.0, "carol"), Some("moderated"));
    let promoted = &(moderator("carol"), before.1.clone());
    assert_eq!(after(&[before, promoted, note]), Some(json!("original")));
    assert_eq!(after(&[before, promoted, note, promoted]), Some(json!("moderated")));
}
