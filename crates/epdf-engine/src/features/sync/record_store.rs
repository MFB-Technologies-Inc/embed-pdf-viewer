//! The records a document's sync keeps
//! (`packages/engine/services/src/features/sync/internal/SyncRecordStore.ts`).
//!
//! Only changed entries join the worker's transaction: a commit notes, for
//! each key the plan touches, what the tables held before, and a dropped
//! job puts exactly those entries back. The tracker puts the server state
//! back.

use indexmap::{IndexMap, IndexSet};

use super::checkpoint_writer::SyncCheckpointWriter;
use super::journal::{JournaledMap, MapLog};
use super::original::SyncOriginal;
use super::submissions::SyncSubmissions;
use crate::error::EngineError;
use crate::sync::plan::{SyncPlan, commit_sync_plan};
use crate::sync::revision::file_revision;
use crate::sync::state::{
    Rec, SyncOrdering, SyncState, SyncUnconfirmedRecord, WaitingUsage, empty_sync_state,
};
use crate::sync::types::{ResourceId, SyncRecord};

/// The tables of [`SyncState`] and the count of waiting records naming each
/// buffer (`SyncRecordStore`). Shared bytes count once.
#[derive(Debug)]
pub(crate) struct SyncRecordStore {
    pub state: SyncState,
    /// How many waiting or unconfirmed records name each buffer.
    references: IndexMap<ResourceId, i64>,
    /// Server order only: the edits the server has not answered
    /// (`submissions`).
    pub submissions: Option<SyncSubmissions>,
    /// Server order only: what a refusal puts back, by key string
    /// (`originals`).
    pub originals: Option<JournaledMap<String, SyncOriginal>>,
    open: bool,
    records_log: MapLog<String, Rec>,
    waiting_log: MapLog<String, Rec>,
    links_log: MapLog<String, IndexSet<String>>,
    unconfirmed_log: MapLog<String, Vec<SyncUnconfirmedRecord>>,
    unresolved_log: MapLog<String, bool>,
    usage_log: MapLog<String, WaitingUsage>,
    waiting_references_log: MapLog<String, i64>,
    references_log: MapLog<ResourceId, i64>,
}

impl Default for SyncRecordStore {
    fn default() -> Self {
        Self::new(SyncOrdering::Client)
    }
}

impl SyncRecordStore {
    /// The tables of a document that opened in `order`: server order keeps
    /// its submissions too.
    pub fn new(order: SyncOrdering) -> Self {
        Self {
            state: empty_sync_state(order),
            references: IndexMap::new(),
            submissions: (order == SyncOrdering::Server).then(SyncSubmissions::default),
            originals: (order == SyncOrdering::Server).then(JournaledMap::default),
            open: false,
            records_log: MapLog::default(),
            waiting_log: MapLog::default(),
            links_log: MapLog::default(),
            unconfirmed_log: MapLog::default(),
            unresolved_log: MapLog::default(),
            usage_log: MapLog::default(),
            waiting_references_log: MapLog::default(),
            references_log: MapLog::default(),
        }
    }

    /// The record standing for `key`, if one does.
    pub fn get(&self, key: &str) -> Option<&Rec> {
        self.state.records.get(key)
    }

    /// The records that differ from the file, each as confirmed: in server
    /// order a key with an unanswered edit gives the row kept aside for it,
    /// or none, even while the user sees the newer local edit. What stands
    /// at the file's own revision is left out (`records`).
    pub fn records(&self) -> impl Iterator<Item = &Rec> {
        let file = file_revision().n;
        let server = self.state.server.as_ref();
        self.state
            .records
            .iter()
            .filter_map(move |(key, record)| match server {
                Some(server) if server.unanswered.contains_key(key) => server.kept_aside.get(key),
                _ => Some(record),
            })
            .filter(move |record| record.rev().is_none_or(|rev| rev.n != file))
    }

    /// Each record the open job touched, before the job and now, in
    /// first-write order (`journal.changesOf(state.records)`).
    pub fn record_changes(&self) -> impl Iterator<Item = (&String, Option<&Rec>, Option<&Rec>)> {
        self.records_log.changes(&self.state.records)
    }

    /// Start counting the checkpoint on the clean or restored state, before
    /// the next write transaction (`trackCheckpoints`).
    pub fn track_checkpoints(&self) -> Result<SyncCheckpointWriter, EngineError> {
        SyncCheckpointWriter::new(self)
    }

    /// The buffers a waiting or unconfirmed record names (`waitingResources`).
    pub fn waiting_resources(&self) -> impl Iterator<Item = &ResourceId> {
        self.references.keys()
    }

    /// A job's transaction opens: each entry's first change is noted.
    pub fn begin(&mut self) {
        self.forget();
        self.open = true;
        if let Some(submissions) = &mut self.submissions {
            submissions.begin();
        }
        if let Some(originals) = &mut self.originals {
            originals.begin();
        }
    }

    /// The job's changes stand.
    pub fn keep(&mut self) {
        self.forget();
        if let Some(submissions) = &mut self.submissions {
            submissions.keep();
        }
        if let Some(originals) = &mut self.originals {
            originals.keep();
        }
    }

    /// Put back every entry the job changed. The server state is the
    /// caller's.
    pub fn take_back(&mut self) {
        self.records_log.take_back(&mut self.state.records);
        self.waiting_log.take_back(&mut self.state.waiting);
        self.links_log.take_back(&mut self.state.waiting_by_link);
        self.unconfirmed_log.take_back(&mut self.state.unconfirmed);
        self.unresolved_log.take_back(&mut self.state.unresolved);
        self.usage_log.take_back(&mut self.state.waiting_usage);
        self.waiting_references_log.take_back(&mut self.state.waiting_references);
        self.references_log.take_back(&mut self.references);
        if let Some(submissions) = &mut self.submissions {
            submissions.take_back();
        }
        if let Some(originals) = &mut self.originals {
            originals.take_back();
        }
        self.open = false;
    }

    fn forget(&mut self) {
        self.records_log.clear();
        self.waiting_log.clear();
        self.links_log.clear();
        self.unconfirmed_log.clear();
        self.unresolved_log.clear();
        self.usage_log.clear();
        self.waiting_references_log.clear();
        self.references_log.clear();
        self.open = false;
    }

    /// Install `plan`, counting the buffers of the waiting records it adds
    /// and drops (`commit`).
    pub fn commit(&mut self, plan: &SyncPlan) {
        for (key, next) in &plan.waiting {
            if let Some(previous) = self.state.waiting.get(key).cloned() {
                self.count(&previous, -1);
            }
            if let Some(next) = next {
                self.count(next, 1);
            }
        }
        for (key, held) in &plan.unconfirmed {
            let before: Vec<Rec> = self
                .state
                .unconfirmed
                .get(key)
                .map(|held| held.iter().map(|candidate| candidate.record.clone()).collect())
                .unwrap_or_default();
            for record in &before {
                self.count(record, -1);
            }
            for candidate in held {
                self.count(&candidate.record, 1);
            }
        }
        if self.open {
            for key in plan.accepted.keys() {
                self.records_log.note(&self.state.records, key);
            }
            for key in plan.waiting.keys() {
                self.waiting_log.note(&self.state.waiting, key);
            }
            for key in plan.waiting_by_link.keys() {
                self.links_log.note(&self.state.waiting_by_link, key);
            }
            for key in plan.unconfirmed.keys() {
                self.unconfirmed_log.note(&self.state.unconfirmed, key);
            }
            if let Some(capacity) = &plan.capacity {
                for key in capacity.unresolved.keys() {
                    self.unresolved_log.note(&self.state.unresolved, key);
                }
                for key in capacity.usage.keys() {
                    self.usage_log.note(&self.state.waiting_usage, key);
                }
                for key in capacity.references.keys() {
                    self.waiting_references_log.note(&self.state.waiting_references, key);
                }
            }
        }
        commit_sync_plan(&mut self.state, plan);
    }

    fn count(&mut self, record: &SyncRecord, delta: i64) {
        for id in record.resources().values().filter_map(|id| id.as_str()) {
            let id = id.to_owned();
            if self.open {
                self.references_log.note(&self.references, &id);
            }
            let n = self.references.get(&id).copied().unwrap_or(0) + delta;
            if n != 0 {
                self.references.insert(id, n);
            } else {
                self.references.shift_remove(&id);
            }
        }
    }
}
