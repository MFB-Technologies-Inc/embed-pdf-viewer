//! What each committed job changes in a storage-backed document's
//! checkpoint
//! (`packages/engine/services/src/features/sync/internal/SyncCheckpointWriter.ts`).
//!
//! Only a document with storage counts the resources in its complete
//! checkpoint. The tracker's separate byte cache can let go of a visible
//! attachment as soon as the PDF can supply it.

use indexmap::{IndexMap, IndexSet};
use serde_json::Value;

use super::journal::JournaledMap;
use super::record_store::SyncRecordStore;
use crate::error::{EngineError, EngineErrorCode};
#[cfg(feature = "call-count")]
use crate::sync::checkpoint::{SyncCheckpoint, SyncCheckpointScope, sync_checkpoint_of};
use crate::sync::checkpoint::{SyncCheckpointChanges, stored_sync_submission_of};
use crate::sync::state::{Rec, SyncServerState};
use crate::sync::types::{SyncRecord, SyncResources};

/// The bytes the rows name, each once (`ReadBytes`).
pub(crate) type ReadBytes<'a> =
    &'a mut dyn FnMut(&[&SyncRecord]) -> Result<SyncResources, EngineError>;

/// Counts the resources of the checkpoint's rows and keeps the order of its
/// effective rows (`SyncCheckpointWriter`).
#[derive(Debug)]
pub(crate) struct SyncCheckpointWriter {
    /// How many of the checkpoint's rows name each resource. Journaled with
    /// the tracker's tables: a dropped job puts the counts back with the
    /// rows.
    references: JournaledMap<String, i64>,
    /// The effective keys in stored order. A rollback can put a deleted row
    /// back at the end of the live map; only committed changes move keys
    /// here.
    order: IndexSet<String>,
}

/// Whether `row` stands at a revision of its own: a file revision (`n` of
/// 0) is no checkpoint row.
fn stands(row: &Rec) -> bool {
    row.rev().is_some_and(|rev| rev.n != 0.0)
}

/// The resource ids `row` names.
fn ids_of(row: &SyncRecord) -> Vec<String> {
    row.resources()
        .values()
        .filter_map(Value::as_str)
        .filter(|id| !id.is_empty())
        .map(str::to_owned)
        .collect()
}

impl SyncCheckpointWriter {
    /// Start counting on the clean or restored state of `store`. `Unknown`
    /// without server ordering (upstream throws a plain `Error`).
    pub fn new(store: &SyncRecordStore) -> Result<Self, EngineError> {
        let (Some(server), Some(submissions)) = (&store.state.server, &store.submissions) else {
            return Err(EngineError::with_message(
                EngineErrorCode::Unknown,
                "sync: a checkpoint requires server ordering",
            ));
        };
        let mut writer = Self { references: JournaledMap::default(), order: IndexSet::new() };
        for (key, row) in &store.state.records {
            if !stands(row) {
                continue;
            }
            writer.order.insert(key.clone());
            writer.count(row, 1);
        }
        for row in server.kept_aside.values() {
            writer.count(row, 1);
        }
        for positioned in submissions.ordered() {
            for row in &positioned.submission.change.records {
                writer.count(row, 1);
            }
        }
        Ok(writer)
    }

    /// The complete generation `generation` of `store` (`full`). Only the
    /// `call-count` probes read it, as upstream's tests do.
    #[cfg(feature = "call-count")]
    pub fn full(
        &self,
        scope: &SyncCheckpointScope,
        generation: &str,
        store: &SyncRecordStore,
        bytes_of: ReadBytes<'_>,
    ) -> Result<SyncCheckpoint, EngineError> {
        let ordered: Vec<_> = store
            .submissions
            .as_ref()
            .map(|queue| queue.ordered().into_iter().cloned().collect())
            .unwrap_or_default();
        let order: Vec<String> = self.order.iter().cloned().collect();
        sync_checkpoint_of(scope, generation, &store.state, &ordered, bytes_of, Some(&order))
    }

    /// Where each stored effective key stands, pending deletes included,
    /// even when there was no PDF object to capture at open (`positions`).
    pub fn positions(&self) -> IndexMap<String, usize> {
        self.order.iter().enumerate().map(|(at, key)| (key.clone(), at)).collect()
    }

    /// A job's changes were committed (`committed`).
    pub fn committed(&mut self, changes: &SyncCheckpointChanges) {
        for (key, row) in &changes.effective {
            if row.is_some() {
                self.order.insert(key.clone());
            } else {
                self.order.shift_remove(key);
            }
        }
    }

    fn count(&mut self, row: &SyncRecord, delta: i64) {
        for id in ids_of(row) {
            let n = self.references.get(&id).copied().unwrap_or(0) + delta;
            if n != 0 {
                self.references.set(id, n);
            } else {
                self.references.delete(&id);
            }
        }
    }

    /// The job's changes, prepared once before it commits (`changes`).
    /// `before` is the server state as the job found it. A rollback puts
    /// the counts back along with the rows. `None` when the job changed no
    /// row the checkpoint holds.
    pub fn changes(
        &mut self,
        before: Option<&SyncServerState>,
        store: &SyncRecordStore,
        bytes_of: ReadBytes<'_>,
    ) -> Result<Option<SyncCheckpointChanges>, EngineError> {
        let (Some(server), Some(submissions)) = (&store.state.server, &store.submissions) else {
            return Ok(None);
        };
        let mut effective: IndexMap<String, Option<SyncRecord>> = IndexMap::new();
        let mut kept_aside: IndexMap<String, Option<SyncRecord>> = IndexMap::new();
        let mut pending = IndexMap::new();
        let mut sources: IndexMap<String, Rec> = IndexMap::new();
        let mut add = |writer: &mut Self, row: &Rec| {
            writer.count(row, 1);
            for id in ids_of(row) {
                sources.insert(id, row.clone());
            }
        };
        for (key, old, after) in store.record_changes() {
            let was = old.filter(|row| stands(row));
            let now = after.filter(|row| stands(row));
            let same = match (was, now) {
                (Some(was), Some(now)) => std::rc::Rc::ptr_eq(was, now),
                (None, None) => true,
                _ => false,
            };
            if same {
                continue;
            }
            if let Some(was) = was {
                self.count(was, -1);
            }
            if let Some(now) = now {
                add(self, now);
            }
            effective.insert(key.clone(), now.map(|row| SyncRecord::clone(row)));
        }
        // Confirmations are bounded by the outstanding queue. Upstream
        // compares a copy-on-write map by identity first; each entry here,
        // by the identity of its row.
        if let Some(previous) = before.map(|before| &before.kept_aside) {
            let current = &server.kept_aside;
            for (key, old) in previous {
                if current.get(key).is_some_and(|row| std::rc::Rc::ptr_eq(row, old)) {
                    continue;
                }
                self.count(old, -1);
                kept_aside.insert(key.clone(), None);
            }
            for (key, row) in current {
                if previous.get(key).is_some_and(|old| std::rc::Rc::ptr_eq(old, row)) {
                    continue;
                }
                add(self, row);
                kept_aside.insert(key.clone(), Some(SyncRecord::clone(row)));
            }
        }
        for (key, old, after) in submissions.changes() {
            let old = old.map(|entry| &entry.positioned);
            let after = after.map(|entry| &entry.positioned);
            if old == after {
                continue;
            }
            if let Some(old) = old {
                for row in &old.submission.change.records {
                    self.count(row, -1);
                }
            }
            if let Some(after) = after {
                for row in &after.submission.change.records {
                    add(self, &std::rc::Rc::new(row.clone()));
                }
            }
            pending.insert(key.clone(), after.map(stored_sync_submission_of));
        }
        if effective.is_empty() && kept_aside.is_empty() && pending.is_empty() {
            return Ok(None);
        }

        let mut released = Vec::new();
        let mut read: Vec<Rec> = Vec::new();
        for (id, old, after) in self.references.changes() {
            match (old, after) {
                (Some(_), None) => {
                    released.push(id.clone());
                    sources.shift_remove(id);
                }
                (None, Some(_)) => {
                    if let Some(row) = sources.get(id)
                        && !read.iter().any(|known| std::rc::Rc::ptr_eq(known, row))
                    {
                        read.push(row.clone());
                    }
                }
                _ => {
                    sources.shift_remove(id);
                }
            }
        }
        let mut resources = SyncResources::new();
        if !read.is_empty() {
            let rows: Vec<&SyncRecord> = read.iter().map(|row| &**row).collect();
            let bytes = bytes_of(&rows)?;
            for id in sources.keys() {
                let found = bytes.get(id).ok_or_else(|| {
                    EngineError::with_message(
                        EngineErrorCode::Unknown,
                        format!("sync: missing retained resource {id}"),
                    )
                })?;
                resources.insert(id.clone(), found.clone());
            }
        }
        Ok(Some(SyncCheckpointChanges { effective, kept_aside, pending, resources, released }))
    }

    pub fn begin(&mut self) {
        self.references.begin();
    }

    pub fn keep(&mut self) {
        self.references.keep();
    }

    pub fn take_back(&mut self) {
        self.references.take_back();
    }
}
