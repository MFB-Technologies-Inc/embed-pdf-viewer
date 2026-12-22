//! The state after a local change (`core/src/sync/local.ts`).

use indexmap::IndexSet;

use super::key::encode_sync_key;
use super::plan::{Placement, SyncPlan, SyncPlanner};
use super::record_checks::sync_links_of;
use super::records::SyncLocalChange;
use super::state::{SyncDocumentView, SyncState};
use super::waiting::account_for_waiting;
use crate::error::EngineError;
use crate::features::transfer::limits::BundleLimits;
use std::rc::Rc;

/// A local change to plan (`SyncLocalChangeInput`).
pub(crate) struct SyncLocalChangeInput<'a> {
    pub state: &'a SyncState,
    /// What [`super::records::records_of`] made of the change.
    pub change: &'a SyncLocalChange,
    /// Stable on retry. Only server submissions enter the unanswered
    /// index.
    pub submission_id: Option<&'a str>,
    /// The document after the change, its new keys included.
    pub document: &'a dyn SyncDocumentView,
    /// Declared, as upstream's is; the plan reads no limits.
    #[cfg_attr(test, allow(dead_code))]
    pub limits: Option<BundleLimits>,
}

/// The state after a local change, and the writes that bring the document
/// in line with every device's (`planLocalChange`): what a delete took with
/// the annotation it named waits for it; what an undo brought back with the
/// annotation it named shows what stands for it, which may be newer,
/// deleted, or waiting; and what waited for an annotation the change made is
/// shown.
pub(crate) fn plan_local_change(input: SyncLocalChangeInput<'_>) -> Result<SyncPlan, EngineError> {
    let mut planner = SyncPlanner::new(input.state, input.document, None);
    // The batch can write a child before deleting its parent. Only untouched
    // children inherit their previous revision. The others have their own
    // final record.
    let removed_keys: IndexSet<String> =
        input.change.removed.iter().map(|removed| encode_sync_key(&removed.key)).collect();
    let written: IndexSet<String> = input
        .change
        .records
        .iter()
        .filter_map(|record| record.key().map(encode_sync_key))
        .collect();
    for removed in &input.change.removed {
        let key = encode_sync_key(&removed.key);
        if written.contains(&key) {
            continue;
        }
        let Some(record) = planner.as_it_stands(&key, &removed.data, &removed.resources) else {
            continue;
        };
        planner.wait(&key, record);
    }
    for record in &input.change.records {
        let Some(key) = record.key().map(encode_sync_key) else { continue };
        let record = Rc::new(record.clone());
        planner.accepted.insert(key.clone(), Some(record.clone()));
        planner.unwait(&key);
        let rev = record.rev().cloned().unwrap_or_else(super::revision::file_revision);
        let previous = input.state.records.get(&key);
        planner.order.submit(&key, input.submission_id, &rev, previous)?;
        let data = record.data().filter(|_| !record.is_delete()).cloned();
        if let Some(data) = &data {
            if removed_keys.contains(&key) && !planner.overlay.is_shown(&key) {
                planner.wait(&key, record.clone());
            } else if planner.overlay.is_shown(&key) {
                // An undo can bring an annotation back under a parent that
                // has gone since.
                match planner.placement_of(&key, data) {
                    Placement::Waits => {
                        planner.remove(&key);
                        planner.wait(&key, record.clone());
                    }
                    Placement::Holder(Some(holder)) => planner.displace(&holder),
                    Placement::Holder(None) => {}
                }
            }
        }
        planner.enqueue(&key);
        // A popup in a new place may stand behind one that waits for it.
        for link in data.as_ref().map(sync_links_of).unwrap_or_default() {
            planner.enqueue(&link);
        }
    }
    for link in &input.change.unlinked {
        planner.enqueue(&encode_sync_key(link));
    }
    for restored in &input.change.restored {
        let key = encode_sync_key(restored);
        if planner.overlay.is_shown(&key) {
            planner.reconcile(&key);
        }
        planner.enqueue(&key);
    }
    let (plan, _) =
        account_for_waiting(input.state, input.document, planner.finish()?, None, None)?;
    Ok(plan)
}
