//! Port of `packages/engine/core/test/sync/waiting.test.ts`.
//!
//! Upstream counts planning passes with `vi.spyOn(SyncPlanner.prototype,
//! ...)`; here [`spy::on_planner`] counts the calls on the test's thread.
//! Upstream's `r === independent` is the record's key here: the inputs are
//! copied into the planner, and that key is the only one of its kind in the
//! batch.

use std::collections::HashSet;
use std::rc::Rc;

use indexmap::IndexMap;
use serde_json::{Value, json};

use super::devices::{Random, SimDevice, SimFile, page_a, page_json, with_seed};
use crate::auth::scope::permission_flags::permission_flags_of;
use crate::error::EngineErrorCode;
use crate::features::transfer::limits::{BundleLimits, DEFAULT_BUNDLE_LIMITS};
use crate::sync::codec::manifest_bytes_of;
use crate::sync::plan::{SyncApplyInput, commit_sync_plan, plan_sync_apply, spy};
use crate::sync::record_checks::sync_links_of;
use crate::sync::rights::{
    Identity, SyncAuthor, SyncAuthorContext, SyncRightsVerdict, check_sync_record,
};
use crate::sync::state::{Rec, SyncState};
use crate::sync::{
    SyncApplyResult, SyncDrop, SyncDropReason, SyncRecord, decode_sync_key, encode_sync_key,
};

fn key(name: &str) -> Value {
    decode_sync_key(&format!("named:3:{name}")).unwrap().to_value()
}

fn row(name: &str, parent: Option<&str>, n: u32) -> SyncRecord {
    let reply = parent.map_or(Value::Null, |parent| json!({ "to": key(parent), "type": "reply" }));
    SyncRecord::from_value(json!({
        "type": "annotation",
        "key": key(name),
        "rev": { "n": n, "session": "session" },
        "data": {
            "subtype": "text",
            "page": page_json(page_a()),
            "nm": name,
            "contents": "é",
            "modifiedBy": "forged",
            "reply": reply,
        },
        "resources": {},
    }))
}

/// `record` with `field` of its data set to `value`.
fn with_data(record: SyncRecord, field: &str, value: Value) -> SyncRecord {
    let mut data = record.data().cloned().unwrap();
    data.insert(field.to_owned(), value);
    record.with("data", Value::Object(data))
}

fn deleted(name: &str, n: u32) -> SyncRecord {
    row(name, None, n).with("data", Value::Null)
}

fn writer(user_id: &str, name_prefix: Option<&str>) -> SyncAuthorContext {
    SyncAuthorContext {
        author: SyncAuthor {
            identity: Identity { user_id: Some(user_id.into()), ..Identity::default() },
            scope: vec!["*".into()],
            name_prefix: name_prefix.map(Into::into),
        },
        permission_flags: permission_flags_of(None),
        protection: None,
    }
}

/// `writer` with `scope`.
fn scoped(author: SyncAuthorContext, scope: &[&str]) -> SyncAuthorContext {
    let mut author = author;
    author.author.scope = scope.iter().map(|scope| scope.to_string()).collect();
    author
}

fn ana() -> SyncAuthorContext {
    writer("Ana", None)
}

fn ben() -> SyncAuthorContext {
    writer("Ben", None)
}

fn carol() -> SyncAuthorContext {
    writer("Carol", None)
}

/// `record`, dropped for `reason` as sent by `author_id`.
fn drop_of(record: SyncRecord, reason: SyncDropReason, author_id: &str) -> SyncDrop {
    SyncDrop { record, reason, author_id: Some(author_id.into()) }
}

/// `full(authorId, record)`.
fn full(author_id: &str, record: &SyncRecord) -> Vec<SyncDrop> {
    fulls(author_id, std::slice::from_ref(record))
}

/// `full(authorId, ...records)`.
fn fulls(author_id: &str, records: &[SyncRecord]) -> Vec<SyncDrop> {
    let full =
        |record: &SyncRecord| drop_of(record.clone(), SyncDropReason::WaitingFull, author_id);
    records.iter().map(full).collect()
}

fn first() -> String {
    format!("sha256-{}", "a".repeat(64))
}

fn second() -> String {
    format!("sha256-{}", "b".repeat(64))
}

fn file(name: &str, id: &str, n: u32) -> SyncRecord {
    row(name, Some("later"), n).with("resources", json!({ "file": id }))
}

/// What `checkSyncRecord(record, null, author)` stamps `record` as.
fn stamped(record: &SyncRecord, author: &SyncAuthorContext) -> SyncRecord {
    match check_sync_record(record, None, author).unwrap() {
        SyncRightsVerdict::Allowed { record } => record,
        other => panic!("expected a checked row: {other:?}"),
    }
}

fn size(value: &Value) -> u64 {
    manifest_bytes_of(value)
}

struct Receiver {
    device: SimDevice,
    limits: BundleLimits,
}

/// A receiving device whose buffers have known sizes, within
/// `DEFAULT_BUNDLE_LIMITS` as `edit` leaves them (`receiver`).
fn receiver_with(edit: impl FnOnce(&mut BundleLimits)) -> Receiver {
    let mut device =
        SimDevice::new("receiver", Rc::new(SimFile::new(Some(Vec::new()))), false, None, None);
    let first = first();
    device.resource_bytes = Some(Box::new(move |id| Some(if id == first { 1000 } else { 2000 })));
    let mut limits = DEFAULT_BUNDLE_LIMITS;
    edit(&mut limits);
    Receiver { device, limits }
}

/// `receiver()`: two items.
fn receiver() -> Receiver {
    receiver_with(|limits| limits.items = 2)
}

impl Receiver {
    fn send(
        &mut self,
        author: Option<&SyncAuthorContext>,
        records: &[SyncRecord],
    ) -> SyncApplyResult {
        self.device
            .try_receive(records, author, Some(self.limits))
            .unwrap_or_else(|error| panic!("an apply failed: {error:?}"))
    }

    fn standing(&self, name: &str) -> Option<Rec> {
        self.device.state.records.get(&format!("named:3:{name}")).cloned()
    }

    fn standing_n(&self, name: &str) -> Option<f64> {
        self.standing(name).and_then(|record| record.rev().map(|rev| rev.n))
    }

    fn standing_field(&self, name: &str, field: &str) -> Value {
        self.standing(name)
            .and_then(|record| record.data().and_then(|data| data.get(field).cloned()))
            .unwrap_or(Value::Null)
    }
}

fn names(prefix: &str, count: usize) -> Vec<String> {
    (0..count).map(|i| format!("{prefix}{i}")).collect()
}

// ts: packages/engine/core/test/sync/waiting.test.ts:61
#[test]
fn refuses_hidden_replacements_together_and_still_shows_the_child_of_a_refused_move() {
    let mut on = receiver_with(|limits| limits.manifest_bytes = 1);
    let names = names("reply-", 64);
    let mut records = vec![row("gone", None, 1), row("visible", None, 1)];
    records.extend(names.iter().map(|name| row(name, Some("gone"), 1)));
    on.send(Some(&ana()), &records);
    on.send(Some(&ana()), &[deleted("gone", 2)]);
    let edits: Vec<SyncRecord> = names
        .iter()
        .enumerate()
        .map(|(i, name)| {
            let parent = if i > 0 { names[i - 1].as_str() } else { "gone" };
            with_data(row(name, Some(parent), 2), "contents", json!("larger"))
        })
        .collect();
    let moved = row("visible", Some(names.last().unwrap()), 2);
    let child = row("child", Some("visible"), 1);
    let independent = row("independent", None, 1);
    let spy = spy::on_planner();
    let mut batch = vec![independent.clone()];
    batch.extend(edits.iter().cloned());
    batch.extend([moved.clone(), child.clone()]);
    let result = on.send(Some(&ana()), &batch);
    assert_eq!(result.applied, vec![independent.clone(), child]);
    let mut refused = edits.clone();
    refused.push(moved);
    assert_eq!(result.dropped, fulls("Ana", &refused));
    assert_eq!(on.device.state.waiting.len(), names.len());
    assert_eq!(on.standing_n("visible"), Some(1.0));
    assert_eq!(on.standing_n("reply-63"), Some(1.0));
    let calls = spy.received();
    let independent_key = independent.key_text().unwrap();
    assert!(calls.iter().filter(|key| *key == independent_key).count() <= 3);
}

/// `refuses all candidate revisions together without replaying the batch
/// (reverse %s)`.
fn refuses_all_candidate_revisions_together(reverse: bool) {
    let mut on = receiver_with(|limits| limits.manifest_bytes = 1);
    let mut edits: Vec<SyncRecord> = (0..64)
        .map(|i| {
            let parent = if reverse { format!("missing-{i}") } else { "missing".into() };
            row("one", Some(&parent), i + 2)
        })
        .collect();
    if reverse {
        edits.reverse();
    }
    let usable = row("one", None, 1);
    let independent = row("other", None, 1);
    let spy = spy::on_planner();
    let mut batch = vec![independent.clone()];
    batch.extend(edits.iter().cloned());
    batch.push(usable.clone());
    let result = on.send(Some(&ana()), &batch);
    let mut refused = edits.clone();
    refused.push(usable);
    assert_eq!(result.dropped, fulls("Ana", &refused));
    assert_eq!(result.applied, vec![independent]);
    assert!(on.standing("one").is_none());
    assert!(spy.received().len() <= 4 * edits.len());
}

// ts: packages/engine/core/test/sync/waiting.test.ts:87
#[test]
fn refuses_all_candidate_revisions_together_without_replaying_the_batch_reverse_false() {
    refuses_all_candidate_revisions_together(false);
}

// ts: packages/engine/core/test/sync/waiting.test.ts:87
#[test]
fn refuses_all_candidate_revisions_together_without_replaying_the_batch_reverse_true() {
    refuses_all_candidate_revisions_together(true);
}

/// `settles a writer's repeated edits at capacity in two passes (%s)`.
fn settles_repeated_edits_in_two_passes(shape: &str) {
    let mut on = receiver_with(|limits| limits.manifest_bytes = 1);
    let names = names("reply-", 256);
    let mut records = vec![row("gone", None, 1)];
    records.extend(names.iter().map(|name| row(name, Some("gone"), 1)));
    on.send(Some(&ana()), &records);
    on.send(Some(&ana()), &[deleted("gone", 2)]);
    let message: Vec<SyncRecord> = (0..names.len())
        .map(|i| {
            let width = match shape {
                "two keys" => 2,
                "ten keys" => 10,
                _ => names.len(),
            };
            let index = if shape == "two revisions per link" { i / 2 } else { i % width };
            let chain = shape == "chain" || shape == "two revisions per link";
            let parent = if chain && index > 0 { names[index - 1].as_str() } else { "gone" };
            let edit = row(&names[index], Some(parent), i as u32 + 2);
            with_data(edit, "contents", json!("larger"))
        })
        .collect();
    let spy = spy::on_planner();
    let result = on.send(Some(&ana()), &message);
    assert_eq!(spy.finished(), 2);
    assert_eq!(result.dropped, fulls("Ana", &message));
    assert!(result.applied.is_empty());
    assert_eq!(on.standing_n(&names[0]), Some(1.0));
}

// ts: packages/engine/core/test/sync/waiting.test.ts:110
#[test]
fn settles_a_writers_repeated_edits_at_capacity_in_two_passes_flat() {
    settles_repeated_edits_in_two_passes("flat");
}

// ts: packages/engine/core/test/sync/waiting.test.ts:110
#[test]
fn settles_a_writers_repeated_edits_at_capacity_in_two_passes_chain() {
    settles_repeated_edits_in_two_passes("chain");
}

// ts: packages/engine/core/test/sync/waiting.test.ts:110
#[test]
fn settles_a_writers_repeated_edits_at_capacity_in_two_passes_two_revisions_per_link() {
    settles_repeated_edits_in_two_passes("two revisions per link");
}

// ts: packages/engine/core/test/sync/waiting.test.ts:110
#[test]
fn settles_a_writers_repeated_edits_at_capacity_in_two_passes_two_keys() {
    settles_repeated_edits_in_two_passes("two keys");
}

// ts: packages/engine/core/test/sync/waiting.test.ts:110
#[test]
fn settles_a_writers_repeated_edits_at_capacity_in_two_passes_ten_keys() {
    settles_repeated_edits_in_two_passes("ten keys");
}

/// `preserves invalid, denied and stale outcomes for a refused key (reverse
/// %s)`.
fn preserves_outcomes_for_a_refused_key(reverse: bool) {
    let mut on = receiver_with(|limits| limits.items = 5);
    let reviewer =
        scoped(writer("Ana", Some("a:")), &["annotations:create:self", "annotations:update:self"]);
    let prior = row("a:note", None, 1);
    on.send(Some(&ana()), std::slice::from_ref(&prior));
    let held: Vec<SyncRecord> =
        (0..5).map(|i| row(&format!("held-{i}"), Some("later"), 1)).collect();
    on.send(Some(&ana()), &held);
    let invalid = row("a:note", None, 0);
    let denied = deleted("a:note", 2);
    let moved = row("a:note", Some("absent"), 3);
    let child = row("a:reply", Some("a:note"), 1);
    let mut records =
        vec![prior.clone(), invalid.clone(), denied.clone(), moved.clone(), child.clone()];
    if reverse {
        records.reverse();
    }
    let result = on.send(Some(&reviewer), &records);
    assert_eq!(result.dropped.len(), 3);
    let mut expected = vec![
        drop_of(invalid, SyncDropReason::InvalidRevision, "Ana"),
        drop_of(denied, SyncDropReason::PermissionDenied, "Ana"),
    ];
    expected.extend(full("Ana", &moved));
    for drop in &expected {
        assert!(result.dropped.contains(drop), "missing {drop:?}");
    }
    assert_eq!(result.superseded, vec![prior]);
    assert_eq!(result.applied, vec![child]);
    assert_eq!(on.standing_n("a:note"), Some(1.0));
}

// ts: packages/engine/core/test/sync/waiting.test.ts:137
#[test]
fn preserves_invalid_denied_and_stale_outcomes_for_a_refused_key_reverse_false() {
    preserves_outcomes_for_a_refused_key(false);
}

// ts: packages/engine/core/test/sync/waiting.test.ts:137
#[test]
fn preserves_invalid_denied_and_stale_outcomes_for_a_refused_key_reverse_true() {
    preserves_outcomes_for_a_refused_key(true);
}

// ts: packages/engine/core/test/sync/waiting.test.ts:169
#[test]
fn rechecks_held_ownership_only_when_the_owner_survives_the_refusal() {
    let mut on = receiver_with(|limits| limits.items = 3);
    let edit = row("b:note", None, 2);
    let restricted = scoped(writer("Ana", Some("a:")), &["annotations:update:self"]);
    assert_eq!(on.send(Some(&restricted), std::slice::from_ref(&edit)).waiting, vec![edit.clone()]);
    on.send(
        Some(&ben()),
        &[
            row("one", Some("missing"), 1),
            row("two", Some("missing"), 1),
            row("three", Some("missing"), 1),
        ],
    );
    let moved = row("b:note", Some("missing"), 1);
    let early = on.send(Some(&ben()), std::slice::from_ref(&moved));
    assert_eq!(early.dropped, full("Ben", &moved));
    assert_eq!(on.device.state.unconfirmed.len(), 1);
    assert_eq!(
        on.send(Some(&ben()), &[row("b:note", None, 1)]).dropped,
        vec![drop_of(edit, SyncDropReason::PermissionDenied, "Ana")]
    );
    assert_eq!(on.device.state.unconfirmed.len(), 0);
}

// ts: packages/engine/core/test/sync/waiting.test.ts:189
#[test]
fn settles_seven_dependent_refusals_and_commits_nothing_when_an_eighth_needs_another_pass() {
    let mut on = receiver_with(|limits| limits.items = 9);
    let names = names("note-", 8);
    let mut deletes = vec![deleted("gone", 2)];
    deletes.extend(names.iter().map(|name| deleted(name, 2)));
    on.send(Some(&ana()), &deletes);
    let waits: Vec<SyncRecord> =
        (0..9).map(|i| row(&format!("wait-{i}"), Some("missing"), 1)).collect();
    on.send(Some(&ana()), &waits);
    let chain: Vec<SyncRecord> = names
        .iter()
        .enumerate()
        .map(|(i, name)| {
            let parent = if i > 0 { names[i - 1].as_str() } else { "gone" };
            row(name, Some(parent), 3)
        })
        .collect();
    let visible = row("independent", None, 1);
    let before: SyncState = on.device.state.clone();
    let mut batch = vec![visible.clone()];
    batch.extend(chain.iter().cloned());
    let error =
        on.device.try_receive(&batch, Some(&ana()), Some(on.limits)).expect_err("too many passes");
    assert_eq!(error.code, EngineErrorCode::PayloadTooLarge);
    assert_eq!(
        error.details,
        Some(
            json!({ "reason": "sync-too-complex", "limit": "planningPasses", "max": 8, "value": 9 })
        )
    );
    assert_eq!(on.device.state, before);
    assert!(on.device.shown_keys().is_empty());
    let shorter = &chain[..7];
    let mut batch = vec![visible.clone()];
    batch.extend(shorter.iter().cloned());
    let result = on.send(Some(&ana()), &batch);
    assert_eq!(result.applied, vec![visible]);
    assert_eq!(result.dropped, fulls("Ana", shorter));
}

// ts: packages/engine/core/test/sync/waiting.test.ts:212
#[test]
fn does_not_substitute_a_smaller_revision_from_the_same_transfer() {
    let small = row("one", Some("missing"), 1);
    let checked = stamped(&small, &ana());
    let mut on = receiver_with(|limits| limits.manifest_bytes = size(checked.as_value()));
    let larger: Vec<SyncRecord> = [2, 3]
        .iter()
        .map(|n| with_data(row("one", Some("missing"), *n), "contents", json!("longer")))
        .collect();
    let mut batch = larger.clone();
    batch.push(small.clone());
    let result = on.send(Some(&ana()), &batch);
    assert!(result.waiting.is_empty());
    assert_eq!(result.dropped, fulls("Ana", &batch));
    assert!(on.standing("one").is_none());
}

// ts: packages/engine/core/test/sync/waiting.test.ts:228
#[test]
fn leaves_room_for_an_independent_wait_when_the_latest_revision_cannot_fit() {
    let small = row("one", Some("missing"), 1);
    let checked = stamped(&small, &ana());
    let mut on = receiver_with(|limits| limits.manifest_bytes = size(checked.as_value()));
    let other = row("two", Some("missing"), 1);
    let large = with_data(row("one", Some("missing"), 2), "contents", json!("larger"));
    let result = on.send(Some(&ana()), &[small.clone(), other.clone(), large.clone()]);
    assert_eq!(result.waiting, vec![other]);
    assert_eq!(result.dropped, fulls("Ana", &[small, large]));
}

// ts: packages/engine/core/test/sync/waiting.test.ts:241
/// Upstream runs this only with `EPDF_SYNC_BENCH_LIMITS` set; so does this.
#[test]
fn releases_a_full_chain_and_leaves_its_usage_unchanged_on_an_unrelated_write() {
    if std::env::var_os("EPDF_SYNC_BENCH_LIMITS").is_none() {
        return;
    }
    let mut on = receiver();
    let plan = |on: &Receiver, author: &SyncAuthorContext, records: &[SyncRecord]| {
        plan_sync_apply(SyncApplyInput {
            state: &on.device.state,
            records,
            document: &on.device,
            author: Some(author),
            limits: None,
        })
        .unwrap()
    };
    let count = DEFAULT_BUNDLE_LIMITS.items as usize;
    let chain = |prefix: &str| -> Vec<SyncRecord> {
        (0..count)
            .map(|i| {
                let parent = if i > 0 { format!("{prefix}{}", i - 1) } else { "parent".into() };
                row(&format!("{prefix}{i}"), Some(&parent), 1)
            })
            .collect()
    };
    let first = plan(&on, &ana(), &chain("a"));
    assert_eq!(first.result.waiting.len(), count);
    commit_sync_plan(&mut on.device.state, &first);
    let overflow = plan(&on, &ana(), &chain("b"));
    assert_eq!(overflow.result.dropped.len(), count);
    assert!(overflow.result.dropped.iter().all(|drop| drop.reason == SyncDropReason::WaitingFull));
    commit_sync_plan(&mut on.device.state, &overflow);
    let other = plan(&on, &carol(), &[row("reply", Some("parent"), 1)]);
    commit_sync_plan(&mut on.device.state, &other);
    assert_eq!(on.device.state.waiting.len(), count + 1);
    let unrelated = plan(&on, &ben(), &[row("independent", None, 1)]);
    assert_eq!(unrelated.capacity.as_ref().map_or(0, |capacity| capacity.usage.len()), 0);
    let released = plan(&on, &ben(), &[row("parent", None, 1)]);
    assert_eq!(released.writes.len(), count + 2);
    commit_sync_plan(&mut on.device.state, &released);
    assert!(on.device.state.waiting.is_empty());
    assert!(on.device.state.waiting_usage.is_empty());
    assert!(on.device.state.unresolved.is_empty());
}

// ts: packages/engine/core/test/sync/waiting.test.ts:273
#[test]
fn lets_two_writers_fill_their_own_allowance_and_a_third_reply_early_hide_and_return() {
    let mut on = receiver();
    for author in [ana(), ben()] {
        let prefix = author.author.identity.user_id.clone().unwrap();
        let records = [
            row(&format!("{prefix}1"), Some("later"), 1),
            row(&format!("{prefix}2"), Some("later"), 1),
        ];
        assert_eq!(on.send(Some(&author), &records).waiting.len(), 2);
        let extra = row(&format!("{prefix}3"), Some("later"), 1);
        assert_eq!(
            on.send(Some(&author), std::slice::from_ref(&extra)).dropped,
            full(&prefix, &extra)
        );
    }
    let reply = row("reply", Some("parent"), 1);
    assert_eq!(on.send(Some(&carol()), std::slice::from_ref(&reply)).waiting, vec![reply]);
    on.send(Some(&ben()), &[row("parent", None, 1)]);
    assert!(on.device.shown_keys().contains(&"named:3:reply".to_owned()));
    on.send(Some(&ben()), &[deleted("parent", 2)]);
    assert!(on.device.shown_keys().is_empty());
    on.send(Some(&ben()), &[row("parent", None, 3)]);
    on.send(Some(&ana()), &[row("later", None, 1)]);
    assert_eq!(on.device.shown_keys().len(), 7);
    assert!(on.device.state.waiting_usage.is_empty());
}

// ts: packages/engine/core/test/sync/waiting.test.ts:295
#[test]
fn uses_the_editor_across_sessions_prefixes_and_forged_labels_preserving_the_original_owner() {
    let mut on = receiver_with(|limits| limits.items = 1);
    on.send(Some(&ben()), &[row("owned", None, 1)]);
    on.send(Some(&ana()), &[row("owned", Some("lost"), 2)]);
    assert_eq!(on.standing_field("owned", "userId"), json!("Ben"));
    assert_eq!(on.standing_field("owned", "modifiedBy"), json!("Ana"));
    let extra =
        row("new:extra", Some("lost"), 1).with("rev", json!({ "n": 1, "session": "another" }));
    assert_eq!(
        on.send(Some(&writer("Ana", Some("new:"))), std::slice::from_ref(&extra)).dropped,
        full("Ana", &extra)
    );
    assert_eq!(on.send(Some(&ben()), std::slice::from_ref(&extra)).waiting, vec![extra]);
    on.send(Some(&ana()), &[deleted("owned", 3)]);
    assert_eq!(on.send(Some(&ana()), &[row("other", Some("absent"), 1)]).waiting.len(), 1);
}

// ts: packages/engine/core/test/sync/waiting.test.ts:307
#[test]
fn charges_only_final_waits_in_input_order_and_releases_space_in_the_same_call() {
    let mut on = receiver_with(|limits| limits.items = 3);
    on.send(
        Some(&ana()),
        &[row("a", Some("later"), 1), row("b", Some("later"), 1), row("c", Some("later"), 1)],
    );
    for reversed in [true, false] {
        let parent = row(&format!("p{reversed}"), None, 1);
        let child = row(&format!("r{reversed}"), Some(&format!("p{reversed}")), 1);
        let extra = row(&format!("x{reversed}"), Some("lost"), 1);
        let ordered = if reversed { vec![child, parent] } else { vec![parent, child] };
        let mut batch = ordered.clone();
        batch.push(extra.clone());
        let result = on.send(Some(&ana()), &batch);
        assert_eq!(result.applied, ordered);
        assert_eq!(result.dropped, full("Ana", &extra));
    }
    let within = row("within", Some("lost"), 1);
    let over = row("over", Some("lost"), 1);
    let result = on.send(Some(&ana()), &[within.clone(), over.clone(), deleted("b", 2)]);
    assert_eq!(result.waiting, vec![within]);
    assert_eq!(result.dropped, full("Ana", &over));
    assert!(on.standing("over").is_none());
    on.send(Some(&ana()), &[row("lost", None, 1)]);
    assert_eq!(on.send(Some(&ana()), std::slice::from_ref(&over)).applied, vec![over]);
}

// ts: packages/engine/core/test/sync/waiting.test.ts:330
#[test]
fn restores_a_refused_parent_revision_before_deciding_whether_its_child_needs_to_wait() {
    let mut on = receiver();
    on.send(Some(&ana()), &[row("a", Some("missing"), 1), row("b", Some("missing"), 1)]);
    on.send(Some(&ben()), &[row("parent", None, 1)]);
    let moved = row("parent", Some("lost"), 2);
    let child = row("child", Some("parent"), 1);
    let result = on.send(Some(&ana()), &[moved.clone(), child.clone()]);
    assert_eq!(result.applied, vec![child]);
    assert_eq!(result.dropped, full("Ana", &moved));
    assert_eq!(on.standing_n("parent"), Some(1.0));
    assert_eq!(on.device.shown_keys(), vec!["named:3:child", "named:3:parent"]);
}

// ts: packages/engine/core/test/sync/waiting.test.ts:341
#[test]
fn keeps_updates_to_an_existing_child_when_the_parent_move_is_refused() {
    let mut on = receiver();
    on.send(Some(&ana()), &[row("a", Some("missing"), 1), row("b", Some("missing"), 1)]);
    on.send(Some(&ben()), &[row("parent", None, 1), row("child", Some("parent"), 1)]);
    let moved = row("parent", Some("lost"), 2);
    let edit = row("child", Some("parent"), 2);
    let result = on.send(Some(&ana()), &[edit.clone(), moved.clone()]);
    assert_eq!(result.applied, vec![edit]);
    assert_eq!(result.dropped, full("Ana", &moved));
    assert_eq!(on.standing_n("child"), Some(2.0));
}

// ts: packages/engine/core/test/sync/waiting.test.ts:351
#[test]
fn keeps_hidden_replies_across_deletion_and_trusted_replay_including_when_a_parent_arrives_last() {
    let mut live = receiver();
    live.send(Some(&ben()), &[row("parent", None, 1)]);
    live.send(Some(&carol()), &[row("one", Some("parent"), 1), row("two", Some("one"), 1)]);
    live.send(Some(&ben()), &[deleted("parent", 2)]);
    let mut cold = receiver();
    let records: Vec<SyncRecord> =
        live.device.state.records.values().rev().map(|record| (**record).clone()).collect();
    for record in &records {
        cold.send(None, std::slice::from_ref(record));
    }
    for on in [&mut live, &mut cold] {
        let behind_delete = row("hidden", Some("parent"), 1);
        assert_eq!(
            on.send(Some(&carol()), std::slice::from_ref(&behind_delete)).dropped,
            full("Carol", &behind_delete)
        );
        let pair = [row("a", Some("absent"), 1), row("b", Some("a"), 1)];
        assert_eq!(on.send(Some(&carol()), &pair).waiting.len(), 2);
        let extra = row("extra", Some("b"), 1);
        assert_eq!(
            on.send(Some(&carol()), std::slice::from_ref(&extra)).dropped,
            full("Carol", &extra)
        );
        on.send(Some(&ben()), &[row("parent", None, 3)]);
        assert_eq!(
            on.send(Some(&carol()), std::slice::from_ref(&behind_delete)).applied,
            vec![behind_delete]
        );
        assert_eq!(on.device.state.unresolved.len(), 2);
    }
    assert_eq!(cold.device.state.waiting_usage, live.device.state.waiting_usage);
}

// ts: packages/engine/core/test/sync/waiting.test.ts:372
#[test]
fn stops_at_another_writer_follows_same_writer_cycles_and_clears_the_chain_when_it_resolves() {
    let mut on = receiver();
    let unresolved = |on: &Receiver| on.device.state.unresolved.keys().cloned().collect::<Vec<_>>();
    on.send(Some(&ben()), &[row("b", None, 1)]);
    on.send(Some(&carol()), &[row("one", Some("b"), 1), row("two", Some("one"), 1)]);
    on.send(Some(&ben()), &[row("b", Some("missing"), 2)]);
    assert_eq!(unresolved(&on), vec!["named:3:b"]);
    assert_eq!(
        on.send(Some(&carol()), &[row("a", Some("c"), 1), row("c", Some("a"), 1)]).waiting.len(),
        2
    );
    let extra = row("extra", Some("missing"), 1);
    assert_eq!(
        on.send(Some(&carol()), std::slice::from_ref(&extra)).dropped,
        full("Carol", &extra)
    );
    on.send(Some(&ana()), &[row("c", Some("a"), 2)]);
    assert_eq!(unresolved(&on), vec!["named:3:b"]);
    assert_eq!(on.send(Some(&carol()), std::slice::from_ref(&extra)).waiting, vec![extra]);
    on.send(Some(&ana()), &[row("c", None, 3), row("missing", None, 1)]);
    assert!(on.device.state.waiting_usage.is_empty());
}

// ts: packages/engine/core/test/sync/waiting.test.ts:388
#[test]
fn lets_a_popup_displace_an_existing_one_and_follows_either_link_of_a_waiting_popup() {
    let mut on = receiver_with(|limits| limits.items = 1);
    let popup = |name: &str, reply_to: Option<&str>| {
        let base = with_data(row(name, reply_to, 1), "subtype", json!("popup"));
        with_data(base, "parent", key("parent"))
    };
    on.send(Some(&ben()), &[row("parent", None, 1)]);
    on.send(Some(&ana()), &[popup("z", None)]);
    on.send(Some(&ana()), &[row("early", Some("missing"), 1)]);
    assert_eq!(on.send(Some(&ben()), &[popup("a", None)]).applied.len(), 1);
    assert_eq!(on.device.state.waiting.len(), 2);
    assert_eq!(on.device.state.unresolved.len(), 1);
    let behind = popup("zz", None);
    assert_eq!(on.send(Some(&ana()), std::slice::from_ref(&behind)).dropped, full("Ana", &behind));
    let linked = popup("y", Some("unknown"));
    assert_eq!(on.send(Some(&carol()), std::slice::from_ref(&linked)).waiting, vec![linked]);
    assert!(on.device.state.unresolved.contains_key("named:3:y"));
    on.send(Some(&ben()), &[deleted("unknown", 2)]);
    assert!(!on.device.state.unresolved.contains_key("named:3:y"));
    assert!(on.device.state.waiting.contains_key("named:3:y"));
    assert_eq!(on.send(Some(&carol()), &[row("another", Some("missing"), 1)]).waiting.len(), 1);
}

// ts: packages/engine/core/test/sync/waiting.test.ts:414
#[test]
fn leaves_trusted_rows_without_a_last_editor_unattributed_even_if_they_have_an_owner() {
    let mut on = receiver_with(|limits| limits.items = 1);
    let incoming = row("old", Some("missing"), 1);
    let incoming =
        with_data(with_data(incoming, "userId", json!("Ana")), "modifiedBy", Value::Null);
    on.send(None, &[incoming]);
    assert!(on.device.state.waiting_usage.is_empty());
    assert_eq!(on.send(Some(&ana()), &[row("new", Some("missing"), 1)]).waiting.len(), 1);
    assert_eq!(on.device.state.waiting.len(), 2);
}

// ts: packages/engine/core/test/sync/waiting.test.ts:423
#[test]
fn checks_a_held_edit_against_the_final_owner_in_a_batch() {
    let mut on = receiver();
    let candidate = row("b:note", None, 3);
    let editor = writer("Ana", Some("a:"));
    assert_eq!(
        on.send(Some(&editor), std::slice::from_ref(&candidate)).waiting,
        vec![candidate.clone()]
    );
    let owned = |user_id: &str, rev: u32| {
        let note = with_data(row("b:note", None, rev), "userId", json!(user_id));
        with_data(note, "createdBy", json!(user_id))
    };
    on.send(None, &[owned("Ana", 1), owned("Ben", 2)]);
    assert_eq!(on.standing_field("b:note", "userId"), json!("Ben"));
    assert_eq!(on.standing_field("b:note", "modifiedBy"), json!("Ana"));
    assert_eq!(on.standing_n("b:note"), Some(3.0));
}

// ts: packages/engine/core/test/sync/waiting.test.ts:437
#[test]
fn holds_a_candidate_once_checks_it_against_its_real_owner_and_moves_its_charge_once() {
    let mut on = receiver_with(|limits| limits.items = 1);
    let editor = writer("Ana", Some("a:"));
    let candidate = row("b:note", Some("absent"), 2);
    assert_eq!(
        on.send(Some(&editor), std::slice::from_ref(&candidate)).waiting,
        vec![candidate.clone()]
    );
    // Upstream sends a structured clone; every input is copied here anyway.
    assert_eq!(on.send(Some(&editor), std::slice::from_ref(&candidate)).superseded.len(), 1);
    let extra = row("a:extra", Some("later"), 1);
    assert_eq!(on.send(Some(&editor), std::slice::from_ref(&extra)).dropped, full("Ana", &extra));
    on.send(Some(&ben()), &[row("b:note", None, 1)]);
    assert_eq!(on.standing_field("b:note", "userId"), json!("Ben"));
    assert_eq!(on.standing_field("b:note", "modifiedBy"), json!("Ana"));
    assert!(on.device.state.unconfirmed.is_empty());
    assert_eq!(on.send(Some(&editor), std::slice::from_ref(&extra)).dropped, full("Ana", &extra));
    on.send(Some(&ben()), &[row("absent", None, 1)]);
    assert_eq!(on.send(Some(&editor), std::slice::from_ref(&extra)).waiting, vec![extra]);
}

// ts: packages/engine/core/test/sync/waiting.test.ts:453
#[test]
fn bounds_retained_author_grants_and_releases_a_refused_candidate_without_charging_its_owner() {
    let candidate = row("b:note", Some("missing"), 2);
    let editor = scoped(writer("Ana", Some("a:")), &["annotations:update:self"]);
    let mut tight = receiver_with(|limits| limits.manifest_bytes = size(candidate.as_value()));
    assert_eq!(
        tight.send(Some(&editor), std::slice::from_ref(&candidate)).dropped,
        full("Ana", &candidate)
    );
    let mut on = receiver_with(|limits| limits.items = 1);
    on.send(Some(&editor), std::slice::from_ref(&candidate));
    assert_eq!(
        on.send(Some(&ben()), &[row("b:note", None, 1)]).dropped,
        vec![drop_of(candidate, SyncDropReason::PermissionDenied, "Ana")]
    );
    assert!(on.device.state.waiting_usage.is_empty());
}

// ts: packages/engine/core/test/sync/waiting.test.ts:469
#[test]
fn allows_equal_costs_and_reductions_while_a_trusted_load_is_above_the_limit() {
    let mut on = receiver_with(|limits| {
        limits.items = 1;
        limits.manifest_bytes = 1;
    });
    for name in ["one", "two"] {
        let checked = stamped(&row(name, Some("later"), 1), &ana());
        on.send(None, &[checked]);
    }
    let same = row("one", Some("later"), 2);
    assert_eq!(on.send(Some(&ana()), std::slice::from_ref(&same)).waiting, vec![same.clone()]);
    let larger = with_data(row("one", Some("later"), 3), "contents", json!("éé"));
    assert_eq!(on.send(Some(&ana()), std::slice::from_ref(&larger)).dropped, full("Ana", &larger));
    assert_eq!(on.standing_n("one"), Some(2.0));
    on.send(Some(&ana()), &[deleted("one", 4)]);
    assert!(on.standing("one").unwrap().is_delete());
}

// ts: packages/engine/core/test/sync/waiting.test.ts:485
#[test]
fn uses_the_stamped_utf_8_size_and_includes_each_distinct_file_once_per_writer() {
    let record = file("a", &first(), 1);
    let checked = stamped(&record, &ana());
    let size = size(checked.as_value());
    let exact = move |limits: &mut BundleLimits| {
        limits.manifest_bytes = size;
        limits.bundle_bytes = size + 1000;
    };
    assert_eq!(
        receiver_with(exact).send(Some(&ana()), std::slice::from_ref(&record)).waiting,
        vec![record.clone()]
    );
    for field in ["manifestBytes", "bundleBytes"] {
        let mut on = receiver_with(|limits| {
            exact(limits);
            match field {
                "manifestBytes" => limits.manifest_bytes -= 1,
                _ => limits.bundle_bytes -= 1,
            }
        });
        assert_eq!(
            on.send(Some(&ana()), std::slice::from_ref(&record)).dropped,
            full("Ana", &record)
        );
    }
    let mut on = receiver_with(|limits| {
        limits.resources = 1;
        limits.bundle_bytes = 2 * size + 1000;
    });
    assert_eq!(on.send(Some(&ana()), &[record.clone(), file("b", &first(), 1)]).waiting.len(), 2);
    assert_eq!(on.send(Some(&ben()), &[file("c", &first(), 1)]).waiting.len(), 1);
    let replacement = file("a", &second(), 2);
    assert_eq!(
        on.send(Some(&ana()), std::slice::from_ref(&replacement)).dropped,
        full("Ana", &replacement)
    );
    assert_eq!(on.standing("a").unwrap().resources(), record.resources());
    on.send(Some(&ana()), &[deleted("b", 2)]);
    assert_eq!(
        on.send(Some(&ana()), std::slice::from_ref(&replacement)).dropped,
        full("Ana", &replacement)
    );
    on.send(Some(&ben()), &[row("later", None, 1)]);
    assert!(on.device.state.waiting_references.is_empty());
}

// ts: packages/engine/core/test/sync/waiting.test.ts:509
#[test]
fn releases_the_last_hash_and_allows_a_different_file_while_another_writer_keeps_the_first() {
    let mut on = receiver_with(|limits| limits.resources = 1);
    on.send(Some(&ana()), &[file("a", &first(), 1), file("b", &first(), 1)]);
    on.send(Some(&ben()), &[file("c", &first(), 1)]);
    let replacement = file("a", &second(), 2);
    assert_eq!(
        on.send(Some(&ana()), std::slice::from_ref(&replacement)).dropped,
        full("Ana", &replacement)
    );
    on.send(Some(&ana()), &[deleted("b", 2)]);
    assert_eq!(
        on.send(Some(&ana()), std::slice::from_ref(&replacement)).waiting,
        vec![replacement]
    );
    assert_eq!(on.device.state.waiting_references.len(), 4);
}

// ts: packages/engine/core/test/sync/waiting.test.ts:520
#[test]
fn can_replace_all_references_to_one_file_in_a_batch_at_the_distinct_file_limit() {
    let mut on = receiver_with(|limits| limits.resources = 1);
    on.send(Some(&ana()), &[file("a", &first(), 1), file("b", &first(), 1)]);
    let replacements = [file("a", &second(), 2), file("b", &second(), 2)];
    assert_eq!(on.send(Some(&ana()), &replacements).waiting, replacements.to_vec());
}

/// What a retained grant of `author` weighs: upstream's
/// `manifestBytesOf(author)` of the test's writer objects (the UTF-8
/// length of `JSON.stringify(author)`), so the count is checked against
/// upstream and not against the engine's own serializer.
fn grant_bytes(author: &SyncAuthorContext) -> u64 {
    match author.author.identity.user_id.as_deref() {
        Some("Ana" | "Ben") => 275,
        Some("Carol") => 259,
        Some("Dave") => 350,
        other => panic!("no upstream size for {other:?}"),
    }
}

// ts: packages/engine/core/test/sync/waiting.test.ts:527
#[test]
fn rebuilds_the_same_counts_from_current_records_after_moves_deletions_and_mixed_deliveries() {
    let reviewer = scoped(
        writer("Dave", Some("d:")),
        &["annotations:create:self", "annotations:update:self", "annotations:delete:self"],
    );
    let authors = [
        Some(writer("Ana", Some("a:"))),
        Some(writer("Ben", Some("b:"))),
        Some(carol()),
        Some(reviewer),
        None,
    ];
    let name_of = |i: usize| format!("{}{i}", ["a:", "b:", "d:", "other:"][i % 4]);
    for seed in [17, 81, 247, 288, 457, 816] {
        with_seed(seed, |random: &mut Random| {
            let mut on = receiver_with(|limits| {
                limits.items = 4;
                limits.resources = 1;
            });
            for n in 1..=120u32 {
                let length = 1 + random.int(4);
                let batch: Vec<SyncRecord> = (0..length)
                    .map(|_| {
                        let index = random.int(12);
                        let name = name_of(index);
                        let rev = n * 4 + random.int(4) as u32;
                        if random.chance(0.2) {
                            return deleted(&name, rev);
                        }
                        let parent =
                            random.chance(0.75).then(|| name_of((index + 1 + random.int(14)) % 15));
                        let next = row(&name, parent.as_deref(), rev);
                        if random.chance(0.5) {
                            return next;
                        }
                        let id = random.pick(&[first(), second()]);
                        next.with("resources", json!({ "file": id }))
                    })
                    .collect();
                let before = on.device.state.records.clone();
                let author = random.pick(&authors);
                let result = on.send(author.as_ref(), &batch);
                for SyncDrop { record, reason, .. } in &result.dropped {
                    if *reason != SyncDropReason::WaitingFull {
                        continue;
                    }
                    let key = encode_sync_key(record.key().unwrap());
                    assert_eq!(on.device.state.records.get(&key), before.get(&key));
                }
                let state = &on.device.state;
                // Deliberately walk each path from scratch, independent of
                // the reverse index.
                fn missing(state: &SyncState, key: &str, id: &str, path: &[String]) -> bool {
                    if path.iter().any(|seen| seen == key) {
                        return true;
                    }
                    if !state.records.contains_key(key) {
                        return true;
                    }
                    let Some(data) = state.waiting.get(key).and_then(|record| record.data()) else {
                        return false;
                    };
                    let mut next = path.to_vec();
                    next.push(key.to_owned());
                    data.get("modifiedBy").and_then(Value::as_str) == Some(id)
                        && sync_links_of(data).iter().any(|link| missing(state, link, id, &next))
                }
                let mut groups: IndexMap<String, Vec<SyncRecord>> = IndexMap::new();
                for (k, r) in &state.waiting {
                    let Some(id) = r
                        .data()
                        .and_then(|data| data.get("modifiedBy"))
                        .and_then(Value::as_str)
                        .filter(|id| !id.is_empty())
                    else {
                        continue;
                    };
                    let open = missing(state, k, id, &[]);
                    assert_eq!(state.unresolved.contains_key(k), open);
                    let names: &[&str] = if open { &["all:", "missing:"] } else { &["all:"] };
                    for group in names {
                        groups.entry(format!("{group}{id}")).or_default().push((**r).clone());
                    }
                }
                let mut grants: IndexMap<String, u64> = IndexMap::new();
                for held in state.unconfirmed.values() {
                    for entry in held {
                        for group in ["all:", "missing:"] {
                            let name = format!(
                                "{group}{}",
                                entry.author.author.identity.user_id.as_deref().unwrap()
                            );
                            groups.entry(name.clone()).or_default().push((*entry.record).clone());
                            *grants.entry(name).or_default() += grant_bytes(&entry.author);
                        }
                    }
                }
                assert_eq!(state.waiting_usage.len(), groups.len());
                for (group, rows) in &groups {
                    let resources: HashSet<String> = rows
                        .iter()
                        .flat_map(|r| r.resources().values().cloned().collect::<Vec<_>>())
                        .map(|id| id.as_str().unwrap_or_default().to_owned())
                        .collect();
                    let manifest_bytes = rows.iter().map(|r| size(r.as_value())).sum::<u64>()
                        + grants.get(group).copied().unwrap_or(0);
                    let bundle_bytes = manifest_bytes
                        + if resources.contains(&first()) { 1000 } else { 0 }
                        + if resources.contains(&second()) { 2000 } else { 0 };
                    let usage = state.waiting_usage.get(group).copied().unwrap_or_default();
                    assert_eq!(
                        (usage.items, usage.manifest_bytes, usage.bundle_bytes, usage.resources),
                        (
                            rows.len() as i64,
                            manifest_bytes as i64,
                            bundle_bytes as i64,
                            resources.len() as i64
                        ),
                        "usage of {group}"
                    );
                }
            }
        });
    }
}
