//! What a document's sync remembers besides the document itself
//! (`core/src/sync/state.ts`).

use std::rc::Rc;

use indexmap::{IndexMap, IndexSet};

use super::rights::SyncAuthorContext;
use super::types::{SyncAnnotation, SyncRecord, SyncResourceRoles, SyncRevision};

/// A record as the state and the planner hold it: shared, and compared by
/// identity where upstream compares objects with `===`.
pub(crate) type Rec = Rc<SyncRecord>;

/// What a writer's waiting records take, in the limits' terms
/// (`WaitingUsage`): the `items`, `manifestBytes`, `resources` and
/// `bundleBytes` of a [`crate::features::transfer::limits::BundleLimits`].
/// Signed, as a change is applied and taken back through zero.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct WaitingUsage {
    pub items: i64,
    pub manifest_bytes: i64,
    pub resources: i64,
    pub bundle_bytes: i64,
}

/// A local write whose server hasn't answered yet (`SyncUnansweredWrite`).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SyncUnansweredWrite {
    pub submission_id: String,
    /// What the device sent; never compared with incoming records.
    pub rev: SyncRevision,
}

/// What a document whose server decides the order keeps (`SyncServerState`).
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct SyncServerState {
    /// Pending local changes by key in submission order.
    pub unanswered: IndexMap<String, Vec<SyncUnansweredWrite>>,
    /// Highest confirmed row received while a key has outstanding changes.
    pub kept_aside: IndexMap<String, Rec>,
}

/// A record its author may not create, waiting for its annotation to be
/// there, and who it is checked as (`SyncUnconfirmedRecord`).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SyncUnconfirmedRecord {
    pub record: Rec,
    pub author: SyncAuthorContext,
}

/// What a document's sync remembers, by key string (`SyncState`). Kept from
/// the moment the document opens:
///
/// `records`: the effective record for each changed key, shown, waiting or
/// deleted; a key not listed stands as the file has it. `waiting`: records
/// that stand for their key but are not in the document. `unconfirmed`:
/// records an author may not create, waiting for the annotation they
/// change. `server`: only documents awaiting server decisions keep pending
/// writes.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct SyncState {
    pub records: IndexMap<String, Rec>,
    pub waiting: IndexMap<String, Rec>,
    /// The waiting keys that can move when their parent or target changes.
    pub waiting_by_link: IndexMap<String, IndexSet<String>>,
    pub unconfirmed: IndexMap<String, Vec<SyncUnconfirmedRecord>>,
    /// Derived client indexes. A writer's unresolved work is a subset of
    /// all their waits: the waiting keys with a missing link
    /// (`unresolved`), each writer's usage by `all:<writer>` and
    /// `missing:<writer>` (`waitingUsage`), and how many of those records
    /// name each buffer, by `<id>:<usage name>` (`waitingReferences`).
    pub unresolved: IndexMap<String, bool>,
    pub waiting_usage: IndexMap<String, WaitingUsage>,
    pub waiting_references: IndexMap<String, i64>,
    pub server: Option<SyncServerState>,
}

/// Who decides the order of a document's records.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SyncOrdering {
    /// Each device sets its own `n` (`'client'`).
    Client,
    /// A server sets `n` and answers every change.
    Server,
}

/// The state of a document as it opened: nothing changed yet
/// (`emptySyncState`).
pub(crate) fn empty_sync_state(order: SyncOrdering) -> SyncState {
    SyncState {
        server: (order == SyncOrdering::Server).then(SyncServerState::default),
        ..SyncState::default()
    }
}

/// The highest `n` the device has seen for `key`: standing, waiting, kept
/// aside or its own unanswered writes; 0 for the file's state
/// (`highestSeenOf`). Unconfirmed records are left out: nothing has checked
/// them yet.
pub(crate) fn highest_seen_of(state: &SyncState, key: &str) -> f64 {
    let rev_n = |record: &Rec| record.rev().map_or(0.0, |rev| rev.n);
    let mut highest = state.records.get(key).map_or(0.0, rev_n);
    let Some(server) = &state.server else { return highest };
    highest = js_max(highest, server.kept_aside.get(key).map_or(0.0, rev_n));
    for write in server.unanswered.get(key).into_iter().flatten() {
        highest = js_max(highest, write.rev.n);
    }
    highest
}

/// `Math.max` of two: NaN when either is.
fn js_max(left: f64, right: f64) -> f64 {
    if left.is_nan() || right.is_nan() { f64::NAN } else { left.max(right) }
}

/// An annotation the document shows, as a record would carry it
/// (`SyncShown`).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SyncShown {
    pub data: SyncAnnotation,
    pub resources: SyncResourceRoles,
}

/// The document as sync reads it, by key string (`SyncDocumentView`). Only
/// what is in the document now: an apply keeps its own writes on top.
pub(crate) trait SyncDocumentView {
    /// The annotation the document shows under `key`, linked by keys;
    /// `None` when it shows none.
    fn shown_of(&self, key: &str) -> Option<SyncShown>;
    /// Whether the document shows an annotation under `key`.
    fn is_shown(&self, key: &str) -> bool {
        self.shown_of(key).is_some()
    }
    /// The keys of the annotations the document shows whose `reply.to`, or
    /// popup `parent`, is `key`.
    fn linked_to(&self, key: &str) -> Vec<String>;
    /// Whether the file as opened holds an annotation under `key`.
    fn came_with_file(&self, key: &str) -> bool;
    /// The annotation under `key` as the file as opened holds it; `None`
    /// when it holds none.
    fn file_of(&self, key: &str) -> Option<SyncShown>;
    /// The length of a retained or incoming buffer, when the engine holds
    /// resource bytes (`resourceBytesOf`); `None` when it holds none for
    /// `id`.
    fn resource_bytes_of(&self, _id: &str) -> Option<u64> {
        None
    }
}
