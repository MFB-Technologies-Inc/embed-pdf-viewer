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

use std::collections::HashMap;
use std::rc::Rc;

use indexmap::{IndexMap, IndexSet};
use serde_json::Value;

use super::codec::manifest_bytes_of;
use super::key::{decode_sync_key, encode_sync_key, is_sync_key, page_of_sync_key};
use super::ordering::{SyncOrder, order_for};
use super::owner::{is_sync_owner, sync_owner_of};
use super::revision::{
    compare_sync_revisions, file_revision, is_later_revision, is_valid_sync_revision, utf16_cmp,
};
use super::rights::{SyncAuthorContext, SyncRightsVerdict, assert_sync_author, check_sync_record};
use super::state::{
    Rec, SyncDocumentView, SyncServerState, SyncShown, SyncState, SyncUnansweredWrite,
    SyncUnconfirmedRecord,
};
use super::types::{
    SyncAnnotation, SyncApplyResult, SyncDrop, SyncDropReason, SyncExisting, SyncKey, SyncRecord,
    SyncRevision,
};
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

/// The counts and the server state a plan leaves (`SyncPlan.pending`).
#[derive(Debug, Clone)]
pub(crate) struct SyncPending {
    pub waiting_count: i64,
    pub server: Option<SyncServerState>,
    pub waiting_bytes: i64,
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
    pub pending: SyncPending,
    pub result: SyncApplyResult,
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
    state.waiting_count = plan.pending.waiting_count;
    state.server = plan.pending.server.clone();
    state.waiting_bytes = plan.pending.waiting_bytes;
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
/// removing an annotation would lose a child already accepted. A new record
/// with no room to wait is dropped as `waiting-full`. An invalid or
/// unauthorized record is dropped with a reason. An author without a user
/// id is refused with `InvalidArg`.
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
    let mut planner = SyncPlanner::new(input.state, input.document, limits, None);
    for record in input.records {
        planner.receive(Rc::new(record.clone()), input.author)?;
    }
    planner.finish()
}

/// Whether a record can be shown, and which shown popup it would take the
/// place of (`Placement`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Placement {
    /// `WAITS`: it can't be shown yet.
    Waits,
    Holder(Option<String>),
}

/// JavaScript's truthiness of an optional JSON value.
fn truthy(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::Bool(flag)) => *flag,
        Some(Value::Number(number)) => number.as_f64().is_some_and(|n| n != 0.0 && !n.is_nan()),
        Some(Value::String(text)) => !text.is_empty(),
        Some(_) => true,
    }
}

/// The keys `data` links to: what it replies to, and the annotation a popup
/// shows (`syncLinksOf`).
pub(crate) fn sync_links_of(data: &SyncAnnotation) -> Vec<String> {
    let mut links = Vec::new();
    if truthy(data.get("reply"))
        && let Some(to) =
            data.get("reply").and_then(|reply| reply.get("to")).and_then(SyncKey::from_value)
    {
        links.push(encode_sync_key(&to));
    }
    if data.get("subtype").and_then(Value::as_str) == Some("popup")
        && truthy(data.get("parent"))
        && let Some(parent) = data.get("parent").and_then(SyncKey::from_value)
    {
        links.push(encode_sync_key(&parent));
    }
    links
}

/// `pageRefsEqual(value, page)` for a value that may be no page ref.
fn page_equals(value: &Value, page: crate::identity::PageRef) -> bool {
    value.get("kind").and_then(Value::as_str) == Some("objectNumber")
        && value.get("objectNumber").and_then(Value::as_f64)
            == Some(f64::from(page.object_number().get()))
}

/// Why `record` can't be applied, or `None` (`problemOf`). A link is to an
/// annotation on the same page and never to itself: replies and popups are
/// on their parent's page (ISO 32000-2 §12.5.6.2).
pub(crate) fn problem_of(
    record: &SyncRecord,
    document: &dyn SyncDocumentView,
) -> Option<SyncDropReason> {
    if record.record_type() != Some("annotation") {
        return Some(SyncDropReason::UnsupportedKind);
    }
    if !record.field("rev").is_some_and(is_valid_sync_revision) {
        return Some(SyncDropReason::InvalidRevision);
    }
    let Some(key) = record.key() else { return Some(SyncDropReason::InvalidKey) };
    if let Some(owner) = record.field("owner")
        && (!record.is_delete() || !is_sync_owner(owner))
    {
        return Some(SyncDropReason::InvalidOwner);
    }
    let key_text = encode_sync_key(key);
    if matches!(key, SyncKey::Base { .. }) && !document.came_with_file(&key_text) {
        return Some(SyncDropReason::InvalidKey);
    }
    if record.is_delete() {
        return None;
    }
    let Some(annotation) = record.data() else { return Some(SyncDropReason::UnsupportedKind) };
    let Some(subtype) = annotation.get("subtype").and_then(Value::as_str) else {
        return Some(SyncDropReason::UnsupportedKind);
    };
    if subtype == "widget" || subtype == "unsupported" {
        return Some(SyncDropReason::UnsupportedKind);
    }
    let page = page_of_sync_key(key);
    if let Some(data_page) = annotation.get("page")
        && truthy(Some(data_page))
        && !page_equals(data_page, page)
    {
        return Some(SyncDropReason::InvalidKey);
    }
    let is_link = |to: Option<&Value>| {
        to.filter(|to| is_sync_key(to))
            .and_then(SyncKey::from_value)
            .is_some_and(|to| page_of_sync_key(&to) == page && encode_sync_key(&to) != key_text)
    };
    if let Some(reply) = annotation.get("reply").filter(|reply| !reply.is_null()) {
        if !reply.is_object() || !is_link(reply.get("to")) {
            return Some(SyncDropReason::InvalidLink);
        }
        let reply_type = reply.get("type").and_then(Value::as_str);
        if reply_type != Some("reply") && reply_type != Some("group") {
            return Some(SyncDropReason::InvalidLink);
        }
    }
    if subtype == "popup" && !is_link(annotation.get("parent")) {
        return Some(SyncDropReason::InvalidLink);
    }
    None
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
    limits: BundleLimits,
    pub order: SyncOrder<'a>,
    pub accepted: IndexMap<String, Option<Rec>>,
    waiting: IndexMap<String, Option<Rec>>,
    unconfirmed: IndexMap<String, Vec<SyncUnconfirmedRecord>>,
    pub overlay: DocumentOverlay<'a>,
    waiting_bytes: i64,
    waiting_count: i64,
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
    dropped: Vec<(Rec, SyncDropReason)>,
    bytes: HashMap<usize, (Rec, i64)>,
}

impl<'a> SyncPlanner<'a> {
    pub fn new(
        state: &'a SyncState,
        document: &'a dyn SyncDocumentView,
        limits: BundleLimits,
        order: Option<SyncOrder<'a>>,
    ) -> Self {
        Self {
            state,
            document,
            limits,
            order: order.unwrap_or_else(|| order_for(state.server.as_ref())),
            accepted: IndexMap::new(),
            waiting: IndexMap::new(),
            unconfirmed: IndexMap::new(),
            overlay: DocumentOverlay::new(document),
            waiting_bytes: state.waiting_bytes,
            waiting_count: state.waiting_count,
            writes: Vec::new(),
            waiters: IndexMap::new(),
            queue: IndexSet::new(),
            received: IndexMap::new(),
            stamped: HashMap::new(),
            dropped: Vec::new(),
            bytes: HashMap::new(),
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
    /// author, or accepted (`receive`).
    pub fn receive(
        &mut self,
        record: Rec,
        author: Option<&SyncAuthorContext>,
    ) -> Result<(), EngineError> {
        self.received.entry(ptr(&record)).or_insert_with(|| record.clone());
        if let Some(problem) = problem_of(&record, self.document) {
            self.dropped.push((record, problem));
            return Ok(());
        }
        let key = record.key_text().unwrap_or_default().to_owned();
        self.consider(&key, record, author)
    }

    /// `consider`: the order decides whether the record can take a place;
    /// the author is checked only for a record that could still stand or be
    /// kept aside.
    fn consider(
        &mut self,
        key: &str,
        record: Rec,
        author: Option<&SyncAuthorContext>,
    ) -> Result<(), EngineError> {
        let effective = if self.order.is_unanswered(key) {
            if let Some(row) = self.checked(key, &record, author)? {
                self.order.hold(key, row);
            }
            None
        } else {
            let standing = self.standing_of(key);
            match record.rev() {
                Some(rev) if is_later_revision(rev, standing.as_ref()) => {
                    self.checked(key, &record, author)?
                }
                _ => None,
            }
        };
        if let Some(effective) = effective {
            self.accept(key, effective, Some(&record))?;
        }
        Ok(())
    }

    fn checked(
        &mut self,
        key: &str,
        record: &Rec,
        author: Option<&SyncAuthorContext>,
    ) -> Result<Option<Rec>, EngineError> {
        match author {
            Some(author) => self.check(key, record, author),
            None => Ok(Some(record.clone())),
        }
    }

    /// `record` as its author may write it, or `None` when it is dropped or
    /// waits for its annotation (`check`).
    fn check(
        &mut self,
        key: &str,
        record: &Rec,
        author: &SyncAuthorContext,
    ) -> Result<Option<Rec>, EngineError> {
        let existing = self.existing_of(key);
        match check_sync_record(record, existing.as_ref(), author)? {
            SyncRightsVerdict::Refused { reason } => {
                self.dropped.push((record.clone(), reason));
                Ok(None)
            }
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
    /// when it can be, waiting otherwise (`accept`). Only a new incoming
    /// record may be dropped at capacity. Recovery of a file row uses
    /// revision zero.
    pub fn accept(
        &mut self,
        key: &str,
        record: Rec,
        submitted: Option<&Rec>,
    ) -> Result<(), EngineError> {
        let shown = self.overlay.is_shown(key);
        let Some(data) = record.data().filter(|_| !record.is_delete()).cloned() else {
            self.accepted.insert(key.to_owned(), Some(record));
            self.unwait(key);
            if shown {
                self.remove(key)?;
            }
            // Records held for the key are now checked against its owner.
            self.enqueue(key);
            return Ok(());
        };
        let placement = self.placement_of(key, &data);
        let Placement::Holder(holder) = placement else {
            if let Some(submitted) = submitted
                && !self.has_room_to_wait(key, &record)
            {
                self.dropped.push((submitted.clone(), SyncDropReason::WaitingFull));
                return Ok(());
            }
            self.accepted.insert(key.to_owned(), Some(record.clone()));
            if shown {
                self.remove(key)?;
            }
            return self.wait(key, record);
        };
        self.accepted.insert(key.to_owned(), Some(record.clone()));
        self.unwait(key);
        let show_type = if record.rev().is_some_and(|rev| rev.n == file_revision().n) {
            ShowType::Revert
        } else if shown {
            ShowType::Update
        } else {
            ShowType::Create
        };
        self.show(key, record, holder, show_type)
    }

    /// Bring a shown annotation in line with what stands for its key, after
    /// a local write put it back (`reconcile`): what waits for it, or its
    /// delete, or nothing, where a server refused the write that made it.
    /// When the document shows what waits for it already, there is nothing
    /// to write.
    pub fn reconcile(&mut self, key: &str) -> Result<(), EngineError> {
        if let Some(record) = self.waiting_of(key) {
            let data = record.data().cloned().unwrap_or_default();
            let Placement::Holder(holder) = self.placement_of(key, &data) else {
                return self.remove(key);
            };
            self.unwait(key);
            if !self.shows_already(key, &record) {
                self.show(key, record, holder, ShowType::Update)?;
            } else if let Some(holder) = holder {
                self.displace(&holder)?;
            }
        } else if self.record_of(key).is_some_and(|record| record.is_delete())
            || self.standing_of(key).is_none()
        {
            self.remove(key)?;
        }
        Ok(())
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

    fn show(
        &mut self,
        key: &str,
        record: Rec,
        holder: Option<String>,
        show_type: ShowType,
    ) -> Result<(), EngineError> {
        if let Some(holder) = holder {
            self.displace(&holder)?;
        }
        let previous = self.overlay.shown_of(key);
        let shown = SyncShown {
            data: record.data().cloned().unwrap_or_default(),
            resources: record.resources(),
        };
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
        Ok(())
    }

    /// Take `key` out of the document with everything that links to it, as
    /// a delete does (`remove`). What goes with it waits, as it stands,
    /// unless its own delete stands or nothing stands for it.
    pub fn remove(&mut self, key: &str) -> Result<(), EngineError> {
        self.take_out(key, false)
    }

    /// Take a shown popup out of its place for another: it waits too, as it
    /// stands (`displace`).
    pub fn displace(&mut self, key: &str) -> Result<(), EngineError> {
        self.take_out(key, true)
    }

    fn take_out(&mut self, key: &str, key_waits: bool) -> Result<(), EngineError> {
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
            self.wait(member, standing)?;
        }
        for member in &members {
            let shown = self.overlay.shown_of(member);
            self.overlay.remove(member);
            for link in shown.map(|shown| sync_links_of(&shown.data)).unwrap_or_default() {
                self.enqueue(&link);
            }
        }
        Ok(())
    }

    /// `key` and every shown annotation that links to it, directly or
    /// through another, `key` first.
    fn closure_of(&self, key: &str) -> Vec<String> {
        fn visit(
            overlay: &DocumentOverlay<'_>,
            member: &str,
            seen: &mut std::collections::HashSet<String>,
            members: &mut Vec<String>,
        ) {
            if !seen.insert(member.to_owned()) {
                return;
            }
            members.push(member.to_owned());
            for child in overlay.linked_to(member) {
                visit(overlay, &child, seen, members);
            }
        }
        let mut members = Vec::new();
        visit(&self.overlay, key, &mut std::collections::HashSet::new(), &mut members);
        members
    }

    /// Whether one more record, or this one in place of the key's, stays
    /// within the limits (`hasRoomToWait`).
    pub fn has_room_to_wait(&mut self, key: &str, record: &Rec) -> bool {
        let replacing = self.waiting_of(key);
        let count = self.waiting_count + i64::from(replacing.is_none());
        let replaced = replacing.map_or(0, |replacing| self.bytes_of(&replacing));
        let bytes = self.waiting_bytes - replaced + self.bytes_of(record);
        count as u64 <= self.limits.items && bytes as u64 <= self.limits.manifest_bytes
    }

    /// `wait`: an incoming record can be refused before acceptance; once it
    /// stands, a delete that cannot retain it fails as a whole.
    pub fn wait(&mut self, key: &str, record: Rec) -> Result<(), EngineError> {
        if !self.has_room_to_wait(key, &record) {
            return Err(EngineError::with_message(
                EngineErrorCode::PayloadTooLarge,
                "sync: no room to retain a removed annotation",
            )
            .with_details(serde_json::json!({ "reason": "waiting-full" })));
        }
        self.unwait(key);
        if self.record_of(key).is_none() {
            self.accepted.insert(key.to_owned(), Some(record.clone()));
        }
        self.waiting_count += 1;
        self.waiting_bytes += self.bytes_of(&record);
        for link in record.data().map(sync_links_of).unwrap_or_default() {
            self.waiters_of(&link).insert(key.to_owned());
        }
        self.waiting.insert(key.to_owned(), Some(record));
        self.enqueue(key);
        Ok(())
    }

    /// `unwait`.
    pub fn unwait(&mut self, key: &str) {
        let Some(record) = self.waiting_of(key) else { return };
        self.waiting.insert(key.to_owned(), None);
        for link in record.data().map(sync_links_of).unwrap_or_default() {
            self.waiters_of(&link).shift_remove(key);
        }
        self.waiting_count -= 1;
        self.waiting_bytes -= self.bytes_of(&record);
    }

    /// Copy only the link set that this transaction changes.
    fn waiters_of(&mut self, link: &str) -> &mut IndexSet<String> {
        let state = self.state;
        self.waiters
            .entry(link.to_owned())
            .or_insert_with(|| state.waiting_by_link.get(link).cloned().unwrap_or_default())
    }

    fn hold_unconfirmed(&mut self, key: &str, record: Rec, author: &SyncAuthorContext) {
        let held = self.unconfirmed_of(key).cloned().unwrap_or_default();
        let same = |entry: &SyncUnconfirmedRecord| match (entry.record.rev(), record.rev()) {
            (Some(left), Some(right)) => left.n == right.n && left.session == right.session,
            _ => false,
        };
        if held.iter().any(same) {
            return;
        }
        let bytes = self.bytes_of(&record);
        if (self.waiting_count + 1) as u64 > self.limits.items
            || (self.waiting_bytes + bytes) as u64 > self.limits.manifest_bytes
        {
            self.dropped.push((record, SyncDropReason::WaitingFull));
            return;
        }
        let mut candidates = held;
        candidates.push(SyncUnconfirmedRecord { record, author: author.clone() });
        self.unconfirmed.insert(key.to_owned(), candidates);
        self.waiting_count += 1;
        self.waiting_bytes += bytes;
    }

    pub fn enqueue(&mut self, key: &str) {
        self.queue.insert(key.to_owned());
    }

    /// Show every waiting record that can now be shown, and check every
    /// unconfirmed record whose annotation is now there, until nothing more
    /// changes (`release`).
    fn release(&mut self) -> Result<(), EngineError> {
        while let Some(key) = self.queue.shift_remove_index(0) {
            self.check_unconfirmed(&key)?;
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
                self.show(&waiter, record, holder, ShowType::Create)?;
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
        for entry in &held {
            self.waiting_count -= 1;
            self.waiting_bytes -= self.bytes_of(&entry.record);
        }
        let mut ordered = held;
        // Held candidates have distinct revisions, so the order is total.
        ordered.sort_by(|left, right| match (left.record.rev(), right.record.rev()) {
            (Some(left), Some(right)) => compare_sync_revisions(left, right),
            _ => std::cmp::Ordering::Equal,
        });
        for SyncUnconfirmedRecord { record, author } in ordered {
            self.received.entry(ptr(&record)).or_insert_with(|| record.clone());
            self.consider(key, record, Some(&author))?;
        }
        Ok(())
    }

    fn bytes_of(&mut self, record: &Rec) -> i64 {
        if let Some((_, size)) = self.bytes.get(&ptr(record)) {
            return *size;
        }
        let size = manifest_bytes_of(record.as_value()) as i64;
        self.bytes.insert(ptr(record), (record.clone(), size));
        size
    }

    /// Show what can now be shown, and return the writes, the state and
    /// what became of each record (`finish`).
    pub fn finish(mut self) -> Result<SyncPlan, EngineError> {
        self.release()?;
        let server = self.order.finish();
        let pending = SyncPending {
            waiting_count: self.waiting_count,
            server,
            waiting_bytes: self.waiting_bytes,
        };
        let result = self.result_of();
        Ok(SyncPlan {
            writes: self.writes,
            accepted: self.accepted,
            waiting: self.waiting,
            waiting_by_link: self.waiters,
            unconfirmed: self.unconfirmed,
            pending,
            result,
        })
    }

    fn result_of(&self) -> SyncApplyResult {
        let dropped: std::collections::HashSet<usize> =
            self.dropped.iter().map(|(record, _)| ptr(record)).collect();
        let mut result = SyncApplyResult::default();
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
                &mut result.waiting
            } else if self.order.kept(key, effective) {
                &mut result.kept_aside
            } else if !same(self.accepted.get(key).and_then(Option::as_ref), effective) {
                &mut result.superseded
            } else if same(self.waiting_of(key).as_ref(), effective) {
                &mut result.waiting
            } else {
                &mut result.applied
            };
            list.push((**record).clone());
        }
        result.dropped = self
            .dropped
            .iter()
            .map(|(record, reason)| SyncDrop { record: (**record).clone(), reason: *reason })
            .collect();
        result
    }
}

/// `SyncUnansweredWrite` for a local write to a key.
pub(crate) fn unanswered_write(submission_id: &str, rev: &SyncRevision) -> SyncUnansweredWrite {
    SyncUnansweredWrite { submission_id: submission_id.to_owned(), rev: rev.clone() }
}
