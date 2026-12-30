//! What an apply does (`core/src/sync/plan.ts`): which records the document
//! shows, which wait, and the writes that get it there. An annotation is in
//! the document only while what it links to is: a reply waits for its
//! parent, a popup for the annotation it shows, and a delete takes what
//! links to the deleted annotation with it, to wait for it. So devices that
//! hold the same records show the same annotations, in whatever order the
//! records came.
//!
//! Nothing here touches a document: it is read through a
//! [`SyncDocumentView`], with the writes so far kept on top, and the writes
//! are returned for an engine to make, with the state after them.
//!
//! Where upstream compares records with `===`, this compares the [`Rec`]s
//! by pointer: a record is the one given, or the one stamped for it.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use indexmap::{IndexMap, IndexSet};
use serde_json::Value;

use super::key::{decode_sync_key, encode_sync_key};
use super::ordering::{SyncOrder, order_for};
use super::owner::sync_owner_of;
use super::record_checks::{problem_of, sync_links_of, truthy};
use super::revision::{compare_sync_revisions, file_revision, is_later_revision, utf16_cmp};
use super::rights::{SyncAuthorContext, SyncRightsVerdict, assert_sync_author, check_sync_record};
use super::state::{
    Rec, SyncDocumentView, SyncServerState, SyncShown, SyncState, SyncUnconfirmedRecord,
};
use super::types::{
    SyncAnnotation, SyncApplyResult, SyncDrop, SyncDropReason, SyncExisting, SyncKey, SyncRecord,
    SyncRevision,
};
use super::waiting::{WaitingChanges, account_for_waiting};
use crate::error::{EngineError, EngineErrorCode};
use crate::features::annotation::write::appearance::semantic_equal;
use crate::features::transfer::limits::{BundleLimits, DEFAULT_BUNDLE_LIMITS};

/// One write a plan asks of the engine (`SyncWrite`). None is a local
/// change: each restores the record's attribution, keeps no undo, and is
/// published as another session's.
///
/// `Create`, `Update`: the record's state, under its key; its `/NM` is the
/// record's `nm`. `Revert`: the annotation as the file as opened holds it.
/// `Remove`: the annotation and what links to it (`members`, the annotation
/// first), which the engine deletes with it today. They wait.
#[derive(Debug, Clone)]
pub(crate) enum SyncWrite {
    Create(Rec),
    Update(Rec),
    Revert(Rec),
    Remove { key: SyncKey, members: Vec<SyncKey> },
}

/// `create`, `update` or `revert`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ShowType {
    Create,
    Update,
    Revert,
}

/// The server state a plan leaves (`SyncPlan.pending`).
#[derive(Debug, Clone)]
pub(crate) struct SyncPending {
    pub server: Option<SyncServerState>,
}

/// The records behind a plan's `result.waiting` and `result.dropped`, as
/// the planner holds them (no counterpart upstream, whose result holds the
/// records themselves): the waiting allowance and the pass loop compare
/// them by pointer, where upstream compares objects.
#[derive(Debug, Clone, Default)]
pub(crate) struct PlanOutcomes {
    pub waiting: Vec<Rec>,
    pub dropped: Vec<PlanDrop>,
}

/// A drop, its record as the planner holds it.
#[derive(Debug, Clone)]
pub(crate) struct PlanDrop {
    pub record: Rec,
    pub reason: SyncDropReason,
    pub author_id: Option<String>,
}

impl PlanDrop {
    fn to_sync(&self) -> SyncDrop {
        SyncDrop {
            record: (*self.record).clone(),
            reason: self.reason,
            author_id: self.author_id.clone(),
        }
    }
}

/// The writes of one apply, in order, and the state once they are made
/// (`SyncPlan`).
#[derive(Debug, Clone)]
pub(crate) struct SyncPlan {
    pub writes: Vec<SyncWrite>,
    /// Final records to install, including stamped writes and waiting
    /// children. A `None` entry forgets a refused creation. A delete is a
    /// record with null data.
    pub accepted: IndexMap<String, Option<Rec>>,
    /// Changed waiting keys only. `None` releases a key.
    pub waiting: IndexMap<String, Option<Rec>>,
    /// An empty set releases a link.
    pub waiting_by_link: IndexMap<String, IndexSet<String>>,
    /// Changed candidates only. An empty list clears the key.
    pub unconfirmed: IndexMap<String, Vec<SyncUnconfirmedRecord>>,
    /// What the plan changes in the derived waiting tables; `None` where no
    /// allowance was worked out (an answer, a server order).
    pub capacity: Option<WaitingChanges>,
    pub pending: SyncPending,
    pub result: SyncApplyResult,
    /// The records behind `result`, by identity.
    pub outcomes: PlanOutcomes,
}

/// Install a plan in the state (`commitSyncPlan`). The waiting index points
/// at the records installed.
pub(crate) fn commit_sync_plan(state: &mut SyncState, plan: &SyncPlan) {
    for (key, record) in &plan.accepted {
        match record {
            Some(record) => {
                state.records.insert(key.clone(), record.clone());
            }
            None => {
                state.records.shift_remove(key);
            }
        }
    }
    for (key, record) in &plan.waiting {
        match (record, state.records.get(key)) {
            (Some(_), Some(installed)) => {
                state.waiting.insert(key.clone(), installed.clone());
            }
            _ => {
                state.waiting.shift_remove(key);
            }
        }
    }
    for (key, links) in &plan.waiting_by_link {
        if links.is_empty() {
            state.waiting_by_link.shift_remove(key);
        } else {
            state.waiting_by_link.insert(key.clone(), links.clone());
        }
    }
    for (key, candidates) in &plan.unconfirmed {
        if candidates.is_empty() {
            state.unconfirmed.shift_remove(key);
        } else {
            state.unconfirmed.insert(key.clone(), candidates.clone());
        }
    }
    if let Some(capacity) = &plan.capacity {
        for (key, missing) in &capacity.unresolved {
            if *missing {
                state.unresolved.insert(key.clone(), true);
            } else {
                state.unresolved.shift_remove(key);
            }
        }
        for (key, usage) in &capacity.usage {
            if usage.items != 0 {
                state.waiting_usage.insert(key.clone(), *usage);
            } else {
                state.waiting_usage.shift_remove(key);
            }
        }
        for (key, count) in &capacity.references {
            if *count != 0 {
                state.waiting_references.insert(key.clone(), *count);
            } else {
                state.waiting_references.shift_remove(key);
            }
        }
    }
    state.server = plan.pending.server.clone();
}

/// What to apply (`SyncApplyInput`).
pub(crate) struct SyncApplyInput<'a> {
    pub state: &'a SyncState,
    pub records: &'a [SyncRecord],
    pub document: &'a dyn SyncDocumentView,
    /// Check each record as this author's write; the author needs a user
    /// id. `None`: the records are trusted.
    pub author: Option<&'a SyncAuthorContext>,
    pub limits: Option<BundleLimits>,
}

/// Plan applying `records` from elsewhere (`planSyncApply`). A record
/// replaces what the device has for its key only when it is later; it is
/// then shown when what it links to is, and waits otherwise. An annotation
/// has one popup: one that came with the file stands before any other, then
/// the one whose key string sorts first, and the others wait. Records for an
/// annotation with an unanswered local write are kept aside.
///
/// `PayloadTooLarge` when there are more records than `limits.items` or
/// settling dependent refusals would exceed the planning limit. A checked
/// input with no room to wait is dropped as `waiting-full`. An invalid or
/// unauthorized record is dropped with a reason. An author without a user
/// id is refused with `InvalidArg`.
///
/// Each input is wrapped in an [`Rc`] once and the same `Rc` is given to
/// every pass, so a record keeps its identity across passes as upstream's
/// input objects do.
pub(crate) fn plan_sync_apply(input: SyncApplyInput<'_>) -> Result<SyncPlan, EngineError> {
    let limits = input.limits.unwrap_or(DEFAULT_BUNDLE_LIMITS);
    let count = input.records.len() as u64;
    if count > limits.items {
        return Err(EngineError::with_message(
            EngineErrorCode::PayloadTooLarge,
            format!("the sync change is past its items limit: {count} > {}", limits.items),
        )
        .with_details(
            serde_json::json!({ "limit": "items", "max": limits.items, "value": count }),
        ));
    }
    if let Some(author) = input.author {
        assert_sync_author(author)?;
    }
    let inputs: Vec<Rec> = input.records.iter().map(|record| Rc::new(record.clone())).collect();
    let mut refused: IndexSet<String> = IndexSet::new();
    let mut dropped: IndexMap<usize, PlanDrop> = IndexMap::new();
    let checked: Option<HashSet<usize>> = input.author.map(|_| inputs.iter().map(ptr).collect());
    for _pass in 1..=MAX_PLANNING_PASSES {
        let mut planner = SyncPlanner::new(input.state, input.document, None);
        let mut deferred_checks: IndexSet<String> = IndexSet::new();
        for record in &inputs {
            if dropped.contains_key(&ptr(record)) {
                continue;
            }
            planner.receive(record.clone(), input.author, Some(&refused))?;
            // A reply takes its place as soon as its parent appears, even
            // when the same rows arrive in one transfer or during checkpoint
            // replay.
            planner.release(Some(&mut deferred_checks))?;
        }
        // A held edit still needs the final owner, not a transient revision.
        for key in &deferred_checks {
            planner.enqueue(key);
        }
        let (mut plan, excess) = account_for_waiting(
            input.state,
            input.document,
            planner.finish()?,
            checked.as_ref(),
            input.limits,
        )?;
        let Some(checked) = checked.as_ref().filter(|_| !excess.is_empty()) else {
            if dropped.is_empty() {
                return Ok(plan);
            }
            let earlier: Vec<PlanDrop> = dropped.into_values().collect();
            let mut result_dropped: Vec<SyncDrop> = earlier.iter().map(PlanDrop::to_sync).collect();
            result_dropped.append(&mut plan.result.dropped);
            plan.result.dropped = result_dropped;
            let mut outcomes = earlier;
            outcomes.append(&mut plan.outcomes.dropped);
            plan.outcomes.dropped = outcomes;
            return Ok(plan);
        };

        // Only the latest eligible revision of a key can stand for this
        // transfer. Keep the reasons for rejected inputs. Earlier calls'
        // held records must still be checked against the owner that
        // survives the next pass.
        for drop in &plan.outcomes.dropped {
            if checked.contains(&ptr(&drop.record)) {
                dropped.insert(ptr(&drop.record), drop.clone());
            }
        }
        for row in independent_refusals(&input, &plan, &excess) {
            refused.insert(row.key_text().unwrap_or_default().to_owned());
        }
    }

    Err(EngineError::with_message(
        EngineErrorCode::PayloadTooLarge,
        "sync: too many dependent refusals, send smaller batches",
    )
    .with_details(serde_json::json!({
        "reason": "sync-too-complex",
        "limit": "planningPasses",
        "max": MAX_PLANNING_PASSES,
        "value": MAX_PLANNING_PASSES + 1,
    })))
}

// Normal deliveries need one pass, and an independent refusal needs a
// second. Leave room for dependent moves without allowing a pass per input
// record.
const MAX_PLANNING_PASSES: u32 = 8;

/// Restore a parent first only if it can change the placement or allowance
/// of a child (`independentRefusals`). Reverting a chain of hidden edits to
/// equally hidden replies does neither. A previous link that the batch
/// changes may itself become visible.
fn independent_refusals(input: &SyncApplyInput<'_>, plan: &SyncPlan, excess: &[Rec]) -> Vec<Rec> {
    let (state, document) = (input.state, input.document);
    let mut changed: IndexSet<String> = IndexSet::new();
    let mut stable: IndexSet<String> = IndexSet::new();
    let missing = |key: &str| -> bool {
        plan.capacity
            .as_ref()
            .and_then(|capacity| capacity.unresolved.get(key).copied())
            .unwrap_or_else(|| state.unresolved.contains_key(key))
    };
    let modified_by = |record: Option<&Rec>| -> Option<Value> {
        record.and_then(|record| record.data()).and_then(|data| data.get("modifiedBy")).cloned()
    };
    for row in excess {
        let key = row.key_text().unwrap_or_default().to_owned();
        if let Some(prior) = state.waiting.get(&key) {
            let data = prior.data().expect("a waiting record has data");
            let standing = plan.waiting.get(&key).cloned().flatten();
            if data.get("subtype").and_then(Value::as_str) == Some("popup")
                || (missing(&key)
                    && data.get("modifiedBy").cloned() != modified_by(standing.as_ref()))
                || state.unresolved.contains_key(&key) != missing(&key)
            {
                changed.insert(key);
            } else {
                stable.insert(key);
            }
        } else if state.records.contains_key(&key)
            || document.came_with_file(&key)
            || !missing(&key)
        {
            changed.insert(key);
        }
    }
    // Follow the old links through the replies that would be restored. An
    // old target edited elsewhere in the batch can release an entire thread.
    let mut affected: IndexSet<String> = IndexSet::new();
    for key in &stable {
        let data = state.waiting[key].data().expect("a waiting record has data");
        for parent in sync_links_of(data) {
            if !stable.contains(&parent)
                && (plan.accepted.contains_key(&parent) || plan.waiting.contains_key(&parent))
            {
                affected.insert(key.clone());
            }
        }
    }
    // JavaScript sets visit what is added while they are iterated.
    let mut at = 0;
    while at < affected.len() {
        let key = affected[at].clone();
        changed.insert(key.clone());
        for child in state.waiting_by_link.get(&key).into_iter().flatten() {
            if stable.contains(child) {
                affected.insert(child.clone());
            }
        }
        at += 1;
    }
    let mut at = 0;
    while at < changed.len() {
        let key = changed[at].clone();
        let children = plan.waiting_by_link.get(&key).or_else(|| state.waiting_by_link.get(&key));
        for child in children.into_iter().flatten() {
            changed.insert(child.clone());
        }
        at += 1;
    }
    let roots: Vec<Rec> = excess
        .iter()
        .filter(|row| {
            row.data()
                .filter(|_| !row.is_delete())
                .is_none_or(|data| !sync_links_of(data).iter().any(|link| changed.contains(link)))
        })
        .cloned()
        .collect();
    if roots.is_empty() { excess.to_vec() } else { roots }
}

/// Whether a record can be shown, and which shown popup it would take the
/// place of (`Placement`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Placement {
    /// `WAITS`: it can't be shown yet.
    Waits,
    Holder(Option<String>),
}

/// The document as the writes so far leave it: the view, with what they
/// showed and removed on top (`DocumentOverlay`).
pub(crate) struct DocumentOverlay<'a> {
    view: &'a dyn SyncDocumentView,
    changed: IndexMap<String, Option<Rc<SyncShown>>>,
    /// By link target, the keys the writes showed that link to it.
    children: IndexMap<String, IndexSet<String>>,
}

impl<'a> DocumentOverlay<'a> {
    fn new(view: &'a dyn SyncDocumentView) -> Self {
        Self { view, changed: IndexMap::new(), children: IndexMap::new() }
    }

    pub fn shown_of(&self, key: &str) -> Option<Rc<SyncShown>> {
        match self.changed.get(key) {
            Some(shown) => shown.clone(),
            None => self.view.shown_of(key).map(Rc::new),
        }
    }

    pub fn is_shown(&self, key: &str) -> bool {
        match self.changed.get(key) {
            Some(shown) => shown.is_some(),
            None => self.view.is_shown(key),
        }
    }

    fn show(&mut self, key: &str, shown: SyncShown) {
        for link in sync_links_of(&shown.data) {
            self.children.entry(link).or_default().insert(key.to_owned());
        }
        self.changed.insert(key.to_owned(), Some(Rc::new(shown)));
    }

    fn remove(&mut self, key: &str) {
        self.changed.insert(key.to_owned(), None);
    }

    /// The shown annotations that link to `key`, by key string, sorted.
    fn linked_to(&self, key: &str) -> Vec<String> {
        let mut found: IndexSet<String> = IndexSet::new();
        let written = self.children.get(key).into_iter().flatten().cloned();
        for child in self.view.linked_to(key).into_iter().chain(written) {
            if let Some(shown) = self.shown_of(&child)
                && sync_links_of(&shown.data).iter().any(|link| link == key)
            {
                found.insert(child);
            }
        }
        let mut found: Vec<String> = found.into_iter().collect();
        found.sort_by(|left, right| utf16_cmp(left, right));
        found
    }

    /// The shown popup that shows `parent`, other than `except`.
    fn popup_of(&self, parent: &str, except: &str) -> Option<String> {
        for child in self.linked_to(parent) {
            let Some(shown) = self.shown_of(&child) else { continue };
            let data = &shown.data;
            if child == except
                || data.get("subtype").and_then(Value::as_str) != Some("popup")
                || !truthy(data.get("parent"))
            {
                continue;
            }
            if data.get("parent").and_then(SyncKey::from_value).map(|key| encode_sync_key(&key))
                == Some(parent.to_owned())
            {
                return Some(child);
            }
        }
        None
    }
}

fn ptr(record: &Rec) -> usize {
    Rc::as_ptr(record) as usize
}

/// The working state of one apply (`SyncPlanner`): changes to standing
/// records, the document under the writes so far, and what happened to each
/// record. A local change and an answer are worked out on it too.
pub(crate) struct SyncPlanner<'a> {
    state: &'a SyncState,
    pub document: &'a dyn SyncDocumentView,
    pub order: SyncOrder<'a>,
    pub accepted: IndexMap<String, Option<Rec>>,
    waiting: IndexMap<String, Option<Rec>>,
    unconfirmed: IndexMap<String, Vec<SyncUnconfirmedRecord>>,
    pub overlay: DocumentOverlay<'a>,
    writes: Vec<SyncWrite>,
    /// By link target, the waiting records that link to it.
    waiters: IndexMap<String, IndexSet<String>>,
    /// Keys whose waiting and unconfirmed records may now be shown or
    /// checked.
    queue: IndexSet<String>,
    /// The records this plan was given, and the unconfirmed records of
    /// earlier plans it checked, by identity, in order.
    received: IndexMap<usize, Rec>,
    /// Each received record that was checked, and the record it stands as
    /// once its author is stamped.
    stamped: HashMap<usize, Rec>,
    dropped: Vec<PlanDrop>,
}

impl<'a> SyncPlanner<'a> {
    pub fn new(
        state: &'a SyncState,
        document: &'a dyn SyncDocumentView,
        order: Option<SyncOrder<'a>>,
    ) -> Self {
        Self {
            state,
            document,
            order: order.unwrap_or_else(|| order_for(state.server.as_ref())),
            accepted: IndexMap::new(),
            waiting: IndexMap::new(),
            unconfirmed: IndexMap::new(),
            overlay: DocumentOverlay::new(document),
            writes: Vec::new(),
            waiters: IndexMap::new(),
            queue: IndexSet::new(),
            received: IndexMap::new(),
            stamped: HashMap::new(),
            dropped: Vec::new(),
        }
    }

    fn unconfirmed_of(&self, key: &str) -> Option<&Vec<SyncUnconfirmedRecord>> {
        self.unconfirmed.get(key).or_else(|| self.state.unconfirmed.get(key))
    }

    fn waiting_of(&self, key: &str) -> Option<Rec> {
        match self.waiting.get(key) {
            Some(record) => record.clone(),
            None => self.state.waiting.get(key).cloned(),
        }
    }

    fn record_of(&self, key: &str) -> Option<Rec> {
        match self.accepted.get(key) {
            Some(record) => record.clone(),
            None => self.state.records.get(key).cloned(),
        }
    }

    /// The revision of what stands for `key`: its record, the file's state,
    /// or nothing (`standingOf`).
    pub fn standing_of(&self, key: &str) -> Option<SyncRevision> {
        if let Some(rev) = self.record_of(key).and_then(|record| record.rev().cloned()) {
            return Some(rev);
        }
        self.document.came_with_file(key).then(file_revision)
    }

    /// `key`'s annotation as it stands, to wait while it is out of the
    /// document: under the revision of what stands for it (`asItStands`).
    /// `None` when its delete stands, or nothing does, as for a create the
    /// server refused: then it goes.
    pub fn as_it_stands(
        &self,
        key: &str,
        data: &SyncAnnotation,
        resources: &super::types::SyncResourceRoles,
    ) -> Option<Rec> {
        if let Some(stored) = self.record_of(key) {
            return (!stored.is_delete()).then_some(stored);
        }
        if !self.document.came_with_file(key) {
            return None;
        }
        let key = decode_sync_key(key)?;
        Some(Rc::new(SyncRecord::new(
            &key,
            &file_revision(),
            Some(data.clone()),
            resources.clone(),
        )))
    }

    /// What the device knows of the annotation `key` names: whose the
    /// annotation there is, shown or waiting, or the owner its delete kept
    /// (`existingOf`).
    pub fn existing_of(&self, key: &str) -> Option<SyncExisting> {
        if let Some(shown) = self.overlay.shown_of(key) {
            return Some(SyncExisting { owner: sync_owner_of(&shown.data) });
        }
        if let Some(waiting) = self.waiting_of(key)
            && let Some(data) = waiting.data()
        {
            return Some(SyncExisting { owner: sync_owner_of(data) });
        }
        self.record_of(key).and_then(|record| record.owner()).map(|owner| SyncExisting { owner })
    }

    /// An incoming record: dropped, kept aside, superseded, held for its
    /// author, or accepted (`receive`). A key in `refused` has no room to
    /// wait: a checked record for it is dropped as `waiting-full`.
    pub fn receive(
        &mut self,
        record: Rec,
        author: Option<&SyncAuthorContext>,
        refused: Option<&IndexSet<String>>,
    ) -> Result<(), EngineError> {
        #[cfg(test)]
        spy::received(&record);
        self.received.entry(ptr(&record)).or_insert_with(|| record.clone());
        if let Some(problem) = problem_of(&record, &|key| self.document.came_with_file(key)) {
            let author_id = author.and_then(|author| author.author.identity.user_id.clone());
            self.dropped.push(PlanDrop { record, reason: problem, author_id });
            return Ok(());
        }
        let key = record.key_text().unwrap_or_default().to_owned();
        let full = refused.is_some_and(|refused| refused.contains(&key));
        self.consider(&key, record, author, full)
    }

    /// `consider`: the order decides whether the record can take a place;
    /// the author is checked only for a record that could still stand or be
    /// kept aside.
    fn consider(
        &mut self,
        key: &str,
        record: Rec,
        author: Option<&SyncAuthorContext>,
        full: bool,
    ) -> Result<(), EngineError> {
        let effective = if self.order.is_unanswered(key) {
            if let Some(row) = self.checked(key, &record, author, full)? {
                self.order.hold(key, row);
            }
            None
        } else {
            let standing = self.standing_of(key);
            match record.rev() {
                Some(rev) if is_later_revision(rev, standing.as_ref()) => {
                    self.checked(key, &record, author, full)?
                }
                _ => None,
            }
        };
        if let Some(effective) = effective {
            self.accept(key, effective);
        }
        Ok(())
    }

    fn checked(
        &mut self,
        key: &str,
        record: &Rec,
        author: Option<&SyncAuthorContext>,
        full: bool,
    ) -> Result<Option<Rec>, EngineError> {
        match author {
            Some(author) => self.check(key, record, author, full),
            None => Ok(Some(record.clone())),
        }
    }

    /// `record` as its author may write it, or `None` when it is dropped or
    /// waits for its annotation (`check`). With `full`, a record that could
    /// stand is dropped as `waiting-full`.
    fn check(
        &mut self,
        key: &str,
        record: &Rec,
        author: &SyncAuthorContext,
        full: bool,
    ) -> Result<Option<Rec>, EngineError> {
        let existing = self.existing_of(key);
        let verdict = check_sync_record(record, existing.as_ref(), author)?;
        // A newer row may have superseded this revision before its first
        // check.
        if full || matches!(verdict, SyncRightsVerdict::Refused { .. }) {
            let reason = match verdict {
                SyncRightsVerdict::Refused { reason } => reason,
                _ => SyncDropReason::WaitingFull,
            };
            let author_id = author.author.identity.user_id.clone();
            self.dropped.push(PlanDrop { record: record.clone(), reason, author_id });
            return Ok(None);
        }
        match verdict {
            SyncRightsVerdict::Refused { .. } => unreachable!("dropped above"),
            SyncRightsVerdict::Unconfirmed => {
                self.hold_unconfirmed(key, record.clone(), author);
                Ok(None)
            }
            SyncRightsVerdict::Allowed { record: stamped } => {
                let stamped = Rc::new(stamped);
                self.stamped.insert(ptr(record), stamped.clone());
                Ok(Some(stamped))
            }
        }
    }

    /// Make `record` what stands for `key`, whatever stood before: shown
    /// when it can be, waiting otherwise (`accept`). Only checked inputs
    /// compete for room. Confirmed rows and children hidden by a delete
    /// already belong to the document, even when they arrive before their
    /// parent.
    pub fn accept(&mut self, key: &str, record: Rec) {
        let shown = self.overlay.is_shown(key);
        let Some(data) = record.data().filter(|_| !record.is_delete()).cloned() else {
            self.accepted.insert(key.to_owned(), Some(record));
            self.unwait(key);
            if shown {
                self.remove(key);
            }
            // Records held for the key are now checked against its owner.
            self.enqueue(key);
            return;
        };
        let placement = self.placement_of(key, &data);
        let Placement::Holder(holder) = placement else {
            self.accepted.insert(key.to_owned(), Some(record.clone()));
            if shown {
                self.remove(key);
            }
            self.wait(key, record);
            return;
        };
        self.accepted.insert(key.to_owned(), Some(record.clone()));
        self.unwait(key);
        let show_type = if shown { ShowType::Update } else { ShowType::Create };
        self.show(key, record, holder, show_type);
    }

    /// Bring a shown annotation in line with what stands for its key, after
    /// a local write put it back (`reconcile`): what waits for it, or its
    /// delete, or nothing, where a server refused the write that made it.
    /// When the document shows what waits for it already, there is nothing
    /// to write.
    pub fn reconcile(&mut self, key: &str) {
        if let Some(record) = self.waiting_of(key) {
            let data = record.data().cloned().unwrap_or_default();
            let Placement::Holder(holder) = self.placement_of(key, &data) else {
                self.remove(key);
                return;
            };
            self.unwait(key);
            if !self.shows_already(key, &record) {
                self.show(key, record, holder, ShowType::Update);
            } else if let Some(holder) = holder {
                self.displace(&holder);
            }
        } else if self.record_of(key).is_some_and(|record| record.is_delete())
            || self.standing_of(key).is_none()
        {
            self.remove(key);
        }
    }

    /// Whether the document shows `record`'s data and resources under
    /// `key`, equal as the engine judges a write that changes nothing.
    fn shows_already(&self, key: &str, record: &Rec) -> bool {
        let Some(shown) = self.overlay.shown_of(key) else { return false };
        let data = Value::Object(shown.data.clone());
        let resources = Value::Object(shown.resources.clone());
        semantic_equal(Some(&data), record.data_value())
            && semantic_equal(Some(&resources), record.field("resources"))
    }

    /// Whether `data` under `key` can be shown, and which shown popup it
    /// takes the place of (`placementOf`).
    pub fn placement_of(&self, key: &str, data: &SyncAnnotation) -> Placement {
        let shown = self.overlay.is_shown(key);
        for link in sync_links_of(data) {
            if !self.overlay.is_shown(&link) {
                return Placement::Waits;
            }
            // Shown annotations never link in a circle: a reply to its own
            // reply waits.
            if shown && self.leads_to(&link, key) {
                return Placement::Waits;
            }
        }
        let parent = data.get("parent").and_then(SyncKey::from_value);
        let Some(parent) = parent.filter(|_| {
            data.get("subtype").and_then(Value::as_str) == Some("popup")
                && truthy(data.get("parent"))
        }) else {
            return Placement::Holder(None);
        };
        let holder = self.overlay.popup_of(&encode_sync_key(&parent), key);
        if let Some(holder) = &holder
            && !self.beats(key, holder)
        {
            return Placement::Waits;
        }
        Placement::Holder(holder)
    }

    /// Whether following links up from `start` through shown annotations
    /// reaches `target`.
    fn leads_to(&self, start: &str, target: &str) -> bool {
        let mut seen = std::collections::HashSet::new();
        let mut pending = vec![start.to_owned()];
        while let Some(key) = pending.pop() {
            if key == target {
                return true;
            }
            if !seen.insert(key.clone()) {
                continue;
            }
            if let Some(shown) = self.overlay.shown_of(&key) {
                pending.extend(sync_links_of(&shown.data));
            }
        }
        false
    }

    /// Whether popup `key` stands before popup `holder`: one that came with
    /// the file first, then the key string.
    fn beats(&self, key: &str, holder: &str) -> bool {
        let from_file = self.document.came_with_file(key);
        if from_file != self.document.came_with_file(holder) {
            return from_file;
        }
        utf16_cmp(key, holder) == std::cmp::Ordering::Less
    }

    fn show(&mut self, key: &str, record: Rec, holder: Option<String>, show_type: ShowType) {
        if let Some(holder) = holder {
            self.displace(&holder);
        }
        let previous = self.overlay.shown_of(key);
        let shown = SyncShown {
            data: record.data().cloned().unwrap_or_default(),
            resources: record.resources(),
        };
        // A file child can wait while its parent is missing. In server order
        // the layer still has its original capture when it comes back.
        let restore = self.state.server.is_some()
            && record.rev().is_some_and(|rev| rev.n == file_revision().n);
        let show_type = if restore { ShowType::Revert } else { show_type };
        self.writes.push(match show_type {
            ShowType::Create => SyncWrite::Create(record),
            ShowType::Update => SyncWrite::Update(record),
            ShowType::Revert => SyncWrite::Revert(record),
        });
        self.overlay.show(key, shown);
        // A popup that showed another annotation leaves its place there to
        // another.
        for link in previous.map(|previous| sync_links_of(&previous.data)).unwrap_or_default() {
            self.enqueue(&link);
        }
        self.enqueue(key);
    }

    /// Take `key` out of the document with everything that links to it, as
    /// a delete does (`remove`). What goes with it waits, as it stands,
    /// unless its own delete stands or nothing stands for it.
    pub fn remove(&mut self, key: &str) {
        self.take_out(key, false);
    }

    /// Take a shown popup out of its place for another: it waits too, as it
    /// stands (`displace`).
    pub fn displace(&mut self, key: &str) {
        self.take_out(key, true);
    }

    fn take_out(&mut self, key: &str, key_waits: bool) {
        let members = self.closure_of(key);
        self.writes.push(SyncWrite::Remove {
            key: decode_sync_key(key).expect("a shown annotation's key decodes"),
            members: members.iter().filter_map(|member| decode_sync_key(member)).collect(),
        });
        let waiting = if key_waits { &members[..] } else { &members[1..] };
        for member in waiting {
            let Some(shown) = self.overlay.shown_of(member) else { continue };
            let Some(standing) = self.as_it_stands(member, &shown.data, &shown.resources) else {
                continue;
            };
            self.wait(member, standing);
        }
        for member in &members {
            let shown = self.overlay.shown_of(member);
            self.overlay.remove(member);
            for link in shown.map(|shown| sync_links_of(&shown.data)).unwrap_or_default() {
                self.enqueue(&link);
            }
        }
    }

    /// `key` and every shown annotation that links to it, directly or
    /// through another, `key` first (`closureOf`). An explicit stack, the
    /// children pushed last first, gives the pre-order a recursion would.
    fn closure_of(&self, key: &str) -> Vec<String> {
        let mut members = Vec::new();
        let mut seen = HashSet::new();
        let mut stack = vec![key.to_owned()];
        while let Some(member) = stack.pop() {
            if !seen.insert(member.clone()) {
                continue;
            }
            let children = self.overlay.linked_to(&member);
            members.push(member);
            stack.extend(children.into_iter().rev());
        }
        members
    }

    /// `wait`.
    pub fn wait(&mut self, key: &str, record: Rec) {
        self.unwait(key);
        if self.record_of(key).is_none() {
            self.accepted.insert(key.to_owned(), Some(record.clone()));
        }
        for link in record.data().map(sync_links_of).unwrap_or_default() {
            self.waiters_of(&link).insert(key.to_owned());
        }
        self.waiting.insert(key.to_owned(), Some(record));
        self.enqueue(key);
    }

    /// `unwait`.
    pub fn unwait(&mut self, key: &str) {
        let Some(record) = self.waiting_of(key) else { return };
        self.waiting.insert(key.to_owned(), None);
        for link in record.data().map(sync_links_of).unwrap_or_default() {
            self.waiters_of(&link).shift_remove(key);
        }
    }

    /// Copy only the link set that this transaction changes.
    fn waiters_of(&mut self, link: &str) -> &mut IndexSet<String> {
        let state = self.state;
        self.waiters
            .entry(link.to_owned())
            .or_insert_with(|| state.waiting_by_link.get(link).cloned().unwrap_or_default())
    }

    /// Keep `record` until the annotation it changes is there
    /// (`holdUnconfirmed`). The same revision from the same user is a repeat
    /// and takes no second place, whatever rights or name it is sent with. A
    /// revision doesn't prove who sent it, so another user's change with it
    /// waits too, and each is checked on its own.
    fn hold_unconfirmed(&mut self, key: &str, record: Rec, author: &SyncAuthorContext) {
        let held = self.unconfirmed_of(key).cloned().unwrap_or_default();
        let repeats = |entry: &SyncUnconfirmedRecord| {
            let same_revision = match (entry.record.rev(), record.rev()) {
                (Some(left), Some(right)) => compare_sync_revisions(left, right).is_eq(),
                _ => false,
            };
            same_revision && entry.author.author.identity.user_id == author.author.identity.user_id
        };
        if held.iter().any(repeats) {
            return;
        }
        let mut candidates = held;
        candidates.push(SyncUnconfirmedRecord { record, author: author.clone() });
        self.unconfirmed.insert(key.to_owned(), candidates);
    }

    pub fn enqueue(&mut self, key: &str) {
        self.queue.insert(key.to_owned());
    }

    /// Show ready replies and check held records until nothing more changes
    /// (`release`). During a transfer, collect the ownership checks for the
    /// end of the batch in `deferred_checks`. The queue is taken from its
    /// front, so keys enqueued while releasing their parents are visited
    /// too, as a JavaScript `Set` iterator visits them.
    pub fn release(
        &mut self,
        mut deferred_checks: Option<&mut IndexSet<String>>,
    ) -> Result<(), EngineError> {
        while let Some(key) = self.queue.shift_remove_index(0) {
            match deferred_checks.as_deref_mut() {
                None => self.check_unconfirmed(&key)?,
                Some(deferred) => {
                    if self.unconfirmed_of(&key).is_some_and(|held| !held.is_empty()) {
                        deferred.insert(key.clone());
                    }
                }
            }
            let waiters = self.waiters.get(&key).or_else(|| self.state.waiting_by_link.get(&key));
            let mut waiters: Vec<String> = waiters.into_iter().flatten().cloned().collect();
            waiters.sort_by(|left, right| utf16_cmp(left, right));
            for waiter in waiters {
                let Some(record) = self.waiting_of(&waiter) else { continue };
                let data = record.data().cloned().unwrap_or_default();
                if !sync_links_of(&data).contains(&key) {
                    continue;
                }
                let Placement::Holder(holder) = self.placement_of(&waiter, &data) else {
                    continue;
                };
                self.unwait(&waiter);
                self.show(&waiter, record, holder, ShowType::Create);
            }
        }
        Ok(())
    }

    fn check_unconfirmed(&mut self, key: &str) -> Result<(), EngineError> {
        let Some(held) = self.unconfirmed_of(key).filter(|held| !held.is_empty()).cloned() else {
            return Ok(());
        };
        if self.existing_of(key).is_none() {
            return Ok(());
        }
        self.unconfirmed.insert(key.to_owned(), Vec::new());
        let mut ordered = held;
        // Equal revisions stay in the order they arrived, so the first
        // allowed one stands.
        ordered.sort_by(|left, right| match (left.record.rev(), right.record.rev()) {
            (Some(left), Some(right)) => compare_sync_revisions(left, right),
            _ => std::cmp::Ordering::Equal,
        });
        for SyncUnconfirmedRecord { record, author } in ordered {
            self.received.entry(ptr(&record)).or_insert_with(|| record.clone());
            self.consider(key, record, Some(&author), false)?;
        }
        Ok(())
    }

    /// Show what can now be shown, and return the writes, the state and
    /// what became of each record (`finish`).
    pub fn finish(mut self) -> Result<SyncPlan, EngineError> {
        #[cfg(test)]
        spy::finished();
        self.release(None)?;
        let pending = SyncPending { server: self.order.finish() };
        let (result, outcomes) = self.result_of();
        Ok(SyncPlan {
            writes: self.writes,
            accepted: self.accepted,
            waiting: self.waiting,
            waiting_by_link: self.waiters,
            unconfirmed: self.unconfirmed,
            capacity: None,
            pending,
            result,
            outcomes,
        })
    }

    fn result_of(&self) -> (SyncApplyResult, PlanOutcomes) {
        let dropped: std::collections::HashSet<usize> =
            self.dropped.iter().map(|drop| ptr(&drop.record)).collect();
        let mut result = SyncApplyResult::default();
        let mut outcomes = PlanOutcomes::default();
        let same =
            |left: Option<&Rec>, right: &Rec| left.is_some_and(|left| Rc::ptr_eq(left, right));
        for record in self.received.values() {
            let effective = self.stamped.get(&ptr(record)).unwrap_or(record);
            if dropped.contains(&ptr(record)) {
                continue;
            }
            let key = record.key_text().unwrap_or_default();
            let held = self
                .unconfirmed_of(key)
                .is_some_and(|held| held.iter().any(|entry| Rc::ptr_eq(&entry.record, record)));
            let list = if held {
                outcomes.waiting.push(record.clone());
                &mut result.waiting
            } else if self.order.kept(key, effective) {
                &mut result.kept_aside
            } else if !same(self.accepted.get(key).and_then(Option::as_ref), effective) {
                &mut result.superseded
            } else if same(self.waiting_of(key).as_ref(), effective) {
                outcomes.waiting.push(record.clone());
                &mut result.waiting
            } else {
                &mut result.applied
            };
            list.push((**record).clone());
        }
        result.dropped = self.dropped.iter().map(PlanDrop::to_sync).collect();
        outcomes.dropped = self.dropped.clone();
        (result, outcomes)
    }
}

/// Counts of planner calls, for the tests that count passes the way
/// upstream spies on `SyncPlanner.prototype.receive` and `finish`. Off until
/// a test turns it on, on its own thread.
#[cfg(test)]
pub(crate) mod spy {
    use std::cell::RefCell;

    use super::Rec;

    #[derive(Debug, Default)]
    struct Calls {
        on: bool,
        received: Vec<String>,
        finished: usize,
    }

    thread_local! {
        static CALLS: RefCell<Calls> = RefCell::new(Calls::default());
    }

    pub(super) fn received(record: &Rec) {
        CALLS.with_borrow_mut(|calls| {
            if calls.on {
                calls.received.push(record.key_text().unwrap_or_default().to_owned());
            }
        });
    }

    pub(super) fn finished() {
        CALLS.with_borrow_mut(|calls| {
            if calls.on {
                calls.finished += 1;
            }
        });
    }

    /// Counting on this thread until it is dropped.
    pub(crate) struct PlannerSpy;

    pub(crate) fn on_planner() -> PlannerSpy {
        CALLS.with_borrow_mut(|calls| *calls = Calls { on: true, ..Calls::default() });
        PlannerSpy
    }

    impl PlannerSpy {
        /// The key of each record `receive` was given, in call order.
        pub fn received(&self) -> Vec<String> {
            CALLS.with_borrow(|calls| calls.received.clone())
        }

        /// How many times `finish` ran.
        pub fn finished(&self) -> usize {
            CALLS.with_borrow(|calls| calls.finished)
        }
    }

    impl Drop for PlannerSpy {
        fn drop(&mut self) {
            CALLS.with_borrow_mut(|calls| *calls = Calls::default());
        }
    }
}
