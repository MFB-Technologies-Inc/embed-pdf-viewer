//! Each writer's waiting allowance, computed after links settle
//! (`core/src/sync/waiting.ts`).
//!
//! Where upstream keys a map by a record object, this keys it by the
//! [`Rec`]'s pointer: the plan's records are the ones the planner made or
//! was given, and they live as long as the plan.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use indexmap::{IndexMap, IndexSet};
use serde_json::Value;

use super::codec::manifest_bytes_of;
use super::plan::SyncPlan;
use super::record_checks::{sync_links_of, truthy};
use super::state::{Rec, SyncDocumentView, SyncState, SyncUnconfirmedRecord, WaitingUsage};
use crate::error::EngineError;
use crate::features::transfer::limits::BundleLimits;

/// Per authenticated writer on one document, independent of the size of
/// one transfer (`WAITING_LIMITS`).
pub(crate) const WAITING_LIMITS: WaitingUsage = WaitingUsage {
    items: 10_000,
    manifest_bytes: 16 * 1024 * 1024,
    resources: 2_000,
    bundle_bytes: 50 * 1024 * 1024,
};

/// `EMPTY`.
const EMPTY: WaitingUsage =
    WaitingUsage { items: 0, manifest_bytes: 0, resources: 0, bundle_bytes: 0 };

impl WaitingUsage {
    /// The waiting fields of `limits`, as `accountForWaiting` reads a
    /// `BundleLimits` passed for its `WaitingUsage`.
    pub(crate) fn from_bundle(limits: &BundleLimits) -> Self {
        let field = |value: u64| i64::try_from(value).unwrap_or(i64::MAX);
        Self {
            items: field(limits.items),
            manifest_bytes: field(limits.manifest_bytes),
            resources: field(limits.resources),
            bundle_bytes: field(limits.bundle_bytes),
        }
    }

    /// The four fields, in upstream's `Object.keys(EMPTY)` order.
    fn fields(&self) -> [i64; 4] {
        [self.items, self.manifest_bytes, self.resources, self.bundle_bytes]
    }
}

/// What a plan changes in the three derived client tables
/// (`WaitingChanges`): a `false` entry clears a key, a usage with no items
/// clears a writer, a zero count clears a reference.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct WaitingChanges {
    pub unresolved: IndexMap<String, bool>,
    pub usage: IndexMap<String, WaitingUsage>,
    pub references: IndexMap<String, i64>,
}

fn ptr(record: &Rec) -> usize {
    Rc::as_ptr(record) as usize
}

/// The last editor a record names: its truthy `data.modifiedBy`.
fn writer_of(record: Option<&Rec>) -> Option<String> {
    let data = record?.data()?;
    let writer = data.get("modifiedBy");
    if !truthy(writer) {
        return None;
    }
    Some(match writer {
        Some(Value::String(text)) => text.clone(),
        Some(other) => other.to_string(),
        None => return None,
    })
}

/// Revisit only changed links and their waiting descendants
/// (`unresolvedOf`). A known deletion, a shown target or another writer's
/// established row ends a path. Peel off rows whose paths all end there.
/// Missing links and same-writer cycles remain.
fn unresolved_of(
    state: &SyncState,
    document: &dyn SyncDocumentView,
    plan: &SyncPlan,
) -> IndexMap<String, bool> {
    let waiting = |key: &str| -> Option<Rec> {
        match plan.waiting.get(key) {
            Some(record) => record.clone(),
            None => state.waiting.get(key).cloned(),
        }
    };
    let children = |key: &str| -> Vec<String> {
        plan.waiting_by_link
            .get(key)
            .or_else(|| state.waiting_by_link.get(key))
            .map(|children| children.iter().cloned().collect())
            .unwrap_or_default()
    };
    // A JavaScript `Set` visits what is added while it is iterated.
    let mut affected: IndexSet<String> =
        plan.waiting.keys().chain(plan.accepted.keys()).cloned().collect();
    let mut at = 0;
    while at < affected.len() {
        let key = affected[at].clone();
        for child in children(&key) {
            affected.insert(child);
        }
        at += 1;
    }

    let mut counts: IndexMap<String, i64> = IndexMap::new();
    let mut resolved: Vec<String> = Vec::new();
    let mut changes: IndexMap<String, bool> = IndexMap::new();
    for key in &affected {
        let row = waiting(key);
        let Some(writer) = writer_of(row.as_ref()) else {
            if state.unresolved.contains_key(key) {
                changes.insert(key.clone(), false);
            }
            continue;
        };
        let data = row.as_ref().and_then(|row| row.data()).expect("a writer's row has data");
        let links: IndexSet<String> = sync_links_of(data).into_iter().collect();
        let mut count = 0;
        for link in &links {
            let target = match plan.accepted.get(link) {
                Some(record) => record.is_some(),
                None => state.records.contains_key(link),
            };
            // A missing link, or one that waits on the same writer's
            // unsettled row.
            let missing = !target && !document.came_with_file(link);
            let same_writer = || {
                writer_of(waiting(link).as_ref()).as_deref() == Some(writer.as_str())
                    && (affected.contains(link) || state.unresolved.contains_key(link))
            };
            if missing || same_writer() {
                count += 1;
            }
        }
        counts.insert(key.clone(), count);
        if count == 0 {
            resolved.push(key.clone());
        }
    }
    let mut at = 0;
    while at < resolved.len() {
        let key = resolved[at].clone();
        for child in children(&key) {
            let Some(count) = counts.get(&child).copied() else { continue };
            if writer_of(waiting(&child).as_ref()) != writer_of(waiting(&key).as_ref()) {
                continue;
            }
            let count = count - 1;
            counts.insert(child.clone(), count);
            if count == 0 {
                resolved.push(child);
            }
        }
        at += 1;
    }
    for (key, count) in counts {
        if state.unresolved.contains_key(&key) != (count > 0) {
            changes.insert(key, count > 0);
        }
    }
    changes
}

/// What one waiting record costs its writer (`Charge`).
#[derive(Debug, Clone)]
struct Charge {
    writer: String,
    record: Rec,
    manifest: i64,
    unresolved: bool,
}

/// A charge and the one it replaces (`Replacement`).
#[derive(Debug, Clone)]
struct Replacement {
    prior: Option<Charge>,
    next: Charge,
}

/// Each writer's usage (`Usage`). One buffer counts once in each writer's
/// total and once in their unresolved subset.
struct Usage<'a> {
    state: &'a SyncState,
    document: &'a dyn SyncDocumentView,
    usage: IndexMap<String, WaitingUsage>,
    references: IndexMap<String, i64>,
}

impl<'a> Usage<'a> {
    fn new(state: &'a SyncState, document: &'a dyn SyncDocumentView) -> Self {
        Self { state, document, usage: IndexMap::new(), references: IndexMap::new() }
    }

    fn get(&self, name: &str) -> WaitingUsage {
        self.usage
            .get(name)
            .or_else(|| self.state.waiting_usage.get(name))
            .copied()
            .unwrap_or(EMPTY)
    }

    fn change(&mut self, charge: Option<&Charge>, delta: i64) {
        let Some(charge) = charge else { return };
        self.count(&format!("all:{}", charge.writer), charge, delta);
        if charge.unresolved {
            self.count(&format!("missing:{}", charge.writer), charge, delta);
        }
    }

    fn count(&mut self, name: &str, charge: &Charge, delta: i64) {
        let current = self.get(name);
        let WaitingUsage { mut resources, mut bundle_bytes, .. } = current;
        for id in charge.record.resources().values() {
            if !truthy(Some(id)) {
                continue;
            }
            let id = match id {
                Value::String(text) => text.clone(),
                other => other.to_string(),
            };
            let key = format!("{id}:{name}");
            let before = self
                .references
                .get(&key)
                .or_else(|| self.state.waiting_references.get(&key))
                .copied()
                .unwrap_or(0);
            let after = before + delta;
            self.references.insert(key, after);
            if before == 0 || after == 0 {
                resources += delta;
                let bytes = self.document.resource_bytes_of(&id).unwrap_or(0);
                bundle_bytes += delta * i64::try_from(bytes).unwrap_or(i64::MAX);
            }
        }
        self.usage.insert(
            name.to_owned(),
            WaitingUsage {
                items: current.items + delta,
                manifest_bytes: current.manifest_bytes + delta * charge.manifest,
                resources,
                bundle_bytes: bundle_bytes + delta * charge.manifest,
            },
        );
    }

    /// Apply `changes` if they fit (`admit`). A trusted load can start above
    /// any limit. Only growth needs space.
    fn admit(&mut self, changes: &[&Replacement], limits: &WaitingUsage) -> bool {
        let mut before: IndexMap<String, WaitingUsage> = IndexMap::new();
        for Replacement { next, .. } in changes.iter().copied() {
            let group = if next.unresolved { "missing:" } else { "all:" };
            let name = format!("{group}{}", next.writer);
            let usage = self.get(&name);
            before.insert(name, usage);
        }
        for Replacement { prior, next } in changes.iter().copied() {
            self.change(prior.as_ref(), -1);
            self.change(Some(next), 1);
        }
        for (name, previous) in &before {
            let after = self.get(name).fields();
            let (limits, previous) = (limits.fields(), previous.fields());
            if (0..4).any(|field| after[field] > limits[field] && after[field] > previous[field]) {
                for Replacement { prior, next } in changes.iter().copied() {
                    self.change(Some(next), -1);
                    self.change(prior.as_ref(), 1);
                }
                return false;
            }
        }
        true
    }
}

/// Account after links settle, including local and trusted visibility
/// changes (`accountForWaiting`). Only new checked waits compete for room.
/// Existing candidates that were just checked against their owner have
/// already paid for their place.
///
/// `checked` holds the pointers of the inputs checked as an author's;
/// `limits` falls back to [`WAITING_LIMITS`]. Returns the plan with its
/// `capacity`, and the checked inputs with no room (`excess`). A server
/// order keeps no allowance.
pub(crate) fn account_for_waiting(
    state: &SyncState,
    document: &dyn SyncDocumentView,
    mut plan: SyncPlan,
    checked: Option<&HashSet<usize>>,
    limits: Option<BundleLimits>,
) -> Result<(SyncPlan, Vec<Rec>), EngineError> {
    if state.server.is_some() {
        return Ok((plan, Vec::new()));
    }
    let limits = limits.as_ref().map_or(WAITING_LIMITS, WaitingUsage::from_bundle);
    let unresolved = unresolved_of(state, document, &plan);
    let mut costs = Usage::new(state, document);
    let mut candidates: HashMap<usize, Replacement> = HashMap::new();
    let submitted: Vec<Rec> = plan
        .outcomes
        .waiting
        .iter()
        .filter(|record| checked.is_some_and(|checked| checked.contains(&ptr(record))))
        .cloned()
        .collect();
    // By the pointer of what stands for the key, the input behind it.
    let mut originals: HashMap<usize, Rec> = HashMap::new();
    for record in &submitted {
        let key = record.key_text().unwrap_or_default();
        let standing = plan.waiting.get(key).cloned().flatten();
        originals.insert(ptr(standing.as_ref().unwrap_or(record)), record.clone());
    }

    let charge = |record: Option<Rec>, missing: bool| -> Option<Charge> {
        let writer = writer_of(record.as_ref())?;
        let record = record?;
        let manifest = manifest_size(&record);
        Some(Charge { writer, record, manifest, unresolved: missing })
    };

    let keys: IndexSet<String> = plan.waiting.keys().chain(unresolved.keys()).cloned().collect();
    for key in &keys {
        let prior = charge(state.waiting.get(key).cloned(), state.unresolved.contains_key(key));
        let row = match plan.waiting.get(key) {
            Some(record) => record.clone(),
            None => state.waiting.get(key).cloned(),
        };
        let missing =
            unresolved.get(key).copied().unwrap_or_else(|| state.unresolved.contains_key(key));
        let next = charge(row, missing);
        let original = next.as_ref().and_then(|next| originals.get(&ptr(&next.record)));
        match (next, original) {
            (Some(next), Some(original)) => {
                candidates.insert(ptr(original), Replacement { prior, next });
            }
            (next, _) => {
                costs.change(prior.as_ref(), -1);
                costs.change(next.as_ref(), 1);
            }
        }
    }

    // Budget the full retained identity and grants even when a batch shares
    // them. Upstream caches the size per author object; a clone here is its
    // own object, so the cache only saves work within one list.
    let mut contexts: HashMap<usize, i64> = HashMap::new();
    let mut held = |entry: &SyncUnconfirmedRecord| -> Charge {
        let address = std::ptr::from_ref(&entry.author) as usize;
        let bytes =
            *contexts.entry(address).or_insert_with(|| size_of_value(&entry.author.to_value()));
        Charge {
            // An author is asserted to have a user id before it is held.
            writer: entry.author.author.identity.user_id.clone().unwrap_or_default(),
            record: entry.record.clone(),
            manifest: manifest_size(&entry.record) + bytes,
            unresolved: true,
        }
    };
    for (key, entries) in &plan.unconfirmed {
        for entry in state.unconfirmed.get(key).into_iter().flatten() {
            let charge = held(entry);
            costs.change(Some(&charge), -1);
        }
        for entry in entries {
            let next = held(entry);
            if originals.contains_key(&ptr(&entry.record)) {
                candidates.insert(ptr(&entry.record), Replacement { prior: None, next });
            } else {
                costs.change(Some(&next), 1);
            }
        }
    }

    // Two replacements may exchange the final references to different files.
    // Test their net effect first. If the batch cannot fit, use submission
    // order.
    let changes: Vec<&Replacement> = submitted
        .iter()
        .map(|record| candidates.get(&ptr(record)).expect("each submitted wait has a charge"))
        .collect();
    let excess = if !changes.is_empty() && !costs.admit(&changes, &limits) {
        submitted
            .iter()
            .zip(&changes)
            .filter(|(_, change)| !costs.admit(&[change], &limits))
            .map(|(record, _)| record.clone())
            .collect()
    } else {
        Vec::new()
    };
    plan.capacity =
        Some(WaitingChanges { unresolved, usage: costs.usage, references: costs.references });
    Ok((plan, excess))
}

/// `manifestBytesOf(record)`: its UTF-8 JSON size, as upstream writes it.
fn manifest_size(record: &Rec) -> i64 {
    size_of_value(record.as_value())
}

fn size_of_value(value: &Value) -> i64 {
    i64::try_from(manifest_bytes_of(value)).unwrap_or(i64::MAX)
}
