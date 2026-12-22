//! Server-order offline checkpoints (`core/src/sync/checkpoint.ts`): one
//! complete generation of a writer's sync state, as local storage keeps it.
//! The types are public, as upstream exports them from the package root;
//! the functions read the engine's state and are its own (`/runtime`).

use indexmap::IndexMap;
use serde::Serialize;
use serde_json::{Map, Value};

use super::codec::{base_value, change_envelope, manifest_bytes_of};
use super::state::SyncState;
use super::types::{ResourceId, SyncBase, SyncRecord, SyncResources, SyncSubmission};
use crate::error::{EngineError, EngineErrorCode};

/// `SYNC_CHECKPOINT_FORMAT`.
pub const SYNC_CHECKPOINT_FORMAT: &str = "embedpdf/sync-checkpoint";
/// `SYNC_CHECKPOINT_VERSION`.
pub const SYNC_CHECKPOINT_VERSION: u32 = 1;
/// The most submissions a checkpoint holds pending (`MAX_SYNC_SUBMISSIONS`).
pub(crate) const MAX_SYNC_SUBMISSIONS: usize = 1000;

/// The file, layer and writer a checkpoint belongs to
/// (`SyncCheckpointScope`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncCheckpointScope {
    pub base: SyncBase,
    pub user_id: String,
}

/// What names one generation (`SyncCheckpointHeader`): its scope, format,
/// version and generation id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncCheckpointHeader {
    /// [`SYNC_CHECKPOINT_FORMAT`].
    pub format: String,
    /// [`SYNC_CHECKPOINT_VERSION`].
    pub version: u32,
    pub base: SyncBase,
    pub user_id: String,
    pub generation: String,
}

/// What one commit changes in storage (`SyncCheckpointChanges`). Apply each
/// list in order. A `None` value removes the entry, a row with null data is
/// a deletion.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SyncCheckpointChanges {
    pub effective: IndexMap<String, Option<SyncRecord>>,
    pub kept_aside: IndexMap<String, Option<SyncRecord>>,
    pub pending: IndexMap<String, Option<StoredSyncSubmission>>,
    pub resources: SyncResources,
    pub released: Vec<ResourceId>,
}

/// A submission and its place in the queue (`PositionedSyncSubmission`).
/// Its place survives removals and retries, even when two edits reuse an
/// operation id.
#[derive(Debug, Clone, PartialEq)]
pub struct PositionedSyncSubmission {
    /// A JavaScript safe integer.
    pub position: u64,
    pub submission: SyncSubmission,
}

/// A submission as storage keeps it (`StoredSyncSubmission`): its change
/// with the ids of its resources in place of the bytes, in the order of the
/// original request, even for shared bytes.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredSyncSubmission {
    pub position: u64,
    pub submission_id: String,
    /// `{ format, version, base, opId, records, resources }`, with
    /// `resources` the list of ids.
    pub change: Value,
}

/// One complete generation in local storage (`SyncCheckpoint`). Effective
/// rows keep insertion order across updates. An answer can leave the
/// visible row different from both the pending and the confirmed row.
/// Waiting indexes, file originals and local undo history do not belong in
/// storage.
#[derive(Debug, Clone, PartialEq)]
pub struct SyncCheckpoint {
    /// [`SYNC_CHECKPOINT_FORMAT`].
    pub format: String,
    /// [`SYNC_CHECKPOINT_VERSION`].
    pub version: u32,
    pub base: SyncBase,
    pub user_id: String,
    pub generation: String,
    pub effective: Vec<SyncRecord>,
    pub kept_aside: Vec<SyncRecord>,
    pub pending: Vec<StoredSyncSubmission>,
    pub resources: SyncResources,
}

impl SyncCheckpoint {
    /// Its [`SyncCheckpointHeader`].
    pub fn header(&self) -> SyncCheckpointHeader {
        SyncCheckpointHeader {
            format: self.format.clone(),
            version: self.version,
            base: self.base.clone(),
            user_id: self.user_id.clone(),
            generation: self.generation.clone(),
        }
    }

    /// The checkpoint as JSON without its bytes, which stay in
    /// [`Self::resources`]: what the engine's checkpoint reader takes
    /// beside them.
    pub fn to_value(&self) -> Value {
        let rows = |records: &[SyncRecord]| {
            Value::Array(records.iter().map(|record| record.as_value().clone()).collect())
        };
        let mut map = Map::new();
        map.insert("format".into(), Value::String(self.format.clone()));
        map.insert("version".into(), Value::from(self.version));
        map.insert("base".into(), base_value(&self.base));
        map.insert("userId".into(), Value::String(self.user_id.clone()));
        map.insert("generation".into(), Value::String(self.generation.clone()));
        map.insert("effective".into(), rows(&self.effective));
        map.insert("keptAside".into(), rows(&self.kept_aside));
        map.insert(
            "pending".into(),
            serde_json::to_value(&self.pending).expect("a stored submission serializes to JSON"),
        );
        Value::Object(map)
    }
}

/// `change` as storage keeps it: its envelope, then the ids of its
/// resources in insertion order.
fn stored_change_of(change: &super::types::SyncChange) -> Value {
    let mut value = change_envelope(change);
    if let Value::Object(map) = &mut value {
        let ids = change.resources.keys().cloned().map(Value::String).collect();
        map.insert("resources".into(), Value::Array(ids));
    }
    value
}

/// A positioned submission as storage keeps it (`storedSyncSubmissionOf`).
pub(crate) fn stored_sync_submission_of(entry: &PositionedSyncSubmission) -> StoredSyncSubmission {
    StoredSyncSubmission {
        position: entry.position,
        submission_id: entry.submission.submission_id.clone(),
        change: stored_change_of(&entry.submission.change),
    }
}

/// The bytes a submission's request takes in the pending budget
/// (`syncSubmissionBytesOf`). The budget counts the request once and its
/// resource bytes separately by hash.
pub(crate) fn sync_submission_bytes_of(submission: &SyncSubmission) -> u64 {
    let mut map = Map::new();
    map.insert("submissionId".into(), Value::String(submission.submission_id.clone()));
    map.insert("change".into(), stored_change_of(&submission.change));
    manifest_bytes_of(&Value::Object(map))
}

/// One generation of `state`, read at the same instant as `submissions`
/// (`syncCheckpointOf`). `bytes_of` gives the bytes the rows name; the
/// caller can resolve visible resources from the PDF. `order` is the order
/// of the effective rows, by default that of `state.records`. File
/// revisions (`n` of 0) are left out. `Unknown` without server ordering.
pub(crate) fn sync_checkpoint_of(
    scope: &SyncCheckpointScope,
    generation: &str,
    state: &SyncState,
    submissions: &[PositionedSyncSubmission],
    bytes_of: &mut dyn FnMut(&[&SyncRecord]) -> Result<SyncResources, EngineError>,
    order: Option<&[String]>,
) -> Result<SyncCheckpoint, EngineError> {
    let Some(server) = &state.server else {
        return Err(EngineError::with_message(
            EngineErrorCode::Unknown,
            "sync: a checkpoint requires server ordering",
        ));
    };
    let keys: Vec<&String> = match order {
        Some(order) => order.iter().collect(),
        None => state.records.keys().collect(),
    };
    let mut effective = Vec::new();
    for key in keys {
        let Some(row) = state.records.get(key) else {
            return Err(EngineError::with_message(
                EngineErrorCode::Unknown,
                format!("sync: a checkpoint orders {key}, which has no record"),
            ));
        };
        if row.rev().is_some_and(|rev| rev.n > 0.0) {
            effective.push(SyncRecord::clone(row));
        }
    }
    let kept_aside: Vec<SyncRecord> =
        server.kept_aside.values().map(|row| SyncRecord::clone(row)).collect();
    let pending: Vec<StoredSyncSubmission> =
        submissions.iter().map(stored_sync_submission_of).collect();
    let named: Vec<&SyncRecord> = effective
        .iter()
        .chain(&kept_aside)
        .chain(submissions.iter().flat_map(|entry| &entry.submission.change.records))
        .collect();
    let resources = bytes_of(&named)?;
    Ok(SyncCheckpoint {
        format: SYNC_CHECKPOINT_FORMAT.to_owned(),
        version: SYNC_CHECKPOINT_VERSION,
        base: scope.base.clone(),
        user_id: scope.user_id.clone(),
        generation: generation.to_owned(),
        effective,
        kept_aside,
        pending,
        resources,
    })
}
