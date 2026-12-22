//! The document's outstanding server submissions, apart from the history of
//! local operation ids
//! (`packages/engine/services/src/features/sync/internal/SyncSubmissions.ts`).
//!
//! Upstream's entries hold views on the tracker's byte buffers; here each
//! submission owns a copy of the bytes it names, so a later write or a
//! caller cannot change what a retry sends.

use serde_json::json;

use super::journal::JournaledMap;
use crate::error::{EngineError, EngineErrorCode};
use crate::ids::IdSource;
use crate::sync::checkpoint::{
    MAX_SYNC_SUBMISSIONS, PositionedSyncSubmission, sync_submission_bytes_of,
};
use crate::sync::codec::{SyncInputCheck, assert_sync_input, change_envelope};
use crate::sync::types::{SyncBase, SyncChange, SyncRecord, SyncResources, SyncSubmission};

/// One submission, its place in the queue and the size of its request
/// (`PositionedSyncSubmission & { manifestBytes }`).
#[derive(Debug, Clone)]
pub(crate) struct SubmissionEntry {
    pub positioned: PositionedSyncSubmission,
    /// What its request takes in the pending budget, its bytes apart.
    pub manifest_bytes: u64,
}

/// The submissions a server has not answered yet, by id (`SyncSubmissions`).
/// A removal taken back puts the entry back at the end of the map; its
/// position, not its place in the map, keeps the commit order.
#[derive(Debug, Clone, Default)]
pub(crate) struct SyncSubmissions {
    entries: JournaledMap<String, SubmissionEntry>,
    /// The position the next submission takes. Not journaled, as upstream's
    /// isn't: a rolled-back add burns a position, and positions need only
    /// increase.
    next_position: u64,
}

impl SyncSubmissions {
    /// How many submissions wait (`size`).
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Keep the exact rows of this write as a new submission, under a fresh
    /// id (`add`). Answers the id. Refused with `pending-full` when the
    /// queue holds [`MAX_SYNC_SUBMISSIONS`] already, and as
    /// `assertSyncInput` refuses an invalid change.
    pub fn add(
        &mut self,
        op_id: &str,
        base: SyncBase,
        records: &[SyncRecord],
        resources: SyncResources,
        ids: &dyn IdSource,
    ) -> Result<String, EngineError> {
        if self.len() >= MAX_SYNC_SUBMISSIONS {
            return Err(pending_full(
                "submissions",
                MAX_SYNC_SUBMISSIONS as u64,
                self.len() as u64 + 1,
            ));
        }
        let submission_id = ids.next_uuid_v4()?;
        let change = SyncChange::new(base, op_id.to_owned(), records.to_vec(), resources);
        assert_sync_input(
            &change_envelope(&change),
            Some(&change.resources),
            SyncInputCheck::Manifest,
        )?;
        self.insert(PositionedSyncSubmission {
            position: self.next_position,
            submission: SyncSubmission { submission_id: submission_id.clone(), change },
        });
        Ok(submission_id)
    }

    /// Install a validated queue in a fresh session without allocating
    /// replacement ids (`load`).
    #[allow(dead_code)] // CU-C4d restores a queue from a checkpoint.
    pub fn load(&mut self, pending: Vec<PositionedSyncSubmission>) -> Result<(), EngineError> {
        if self.len() > 0 {
            return Err(EngineError::with_message(
                EngineErrorCode::Unknown,
                "sync: pending queue already populated",
            ));
        }
        if pending.len() > MAX_SYNC_SUBMISSIONS {
            return Err(pending_full(
                "submissions",
                MAX_SYNC_SUBMISSIONS as u64,
                pending.len() as u64,
            ));
        }
        for entry in pending {
            self.insert(entry);
        }
        Ok(())
    }

    fn insert(&mut self, positioned: PositionedSyncSubmission) {
        let manifest_bytes = sync_submission_bytes_of(&positioned.submission);
        self.next_position = positioned.position + 1;
        let id = positioned.submission.submission_id.clone();
        self.entries.set(id, SubmissionEntry { positioned, manifest_bytes });
    }

    /// Each submission the open run touched, before and after
    /// (`changes`).
    #[allow(dead_code)] // CU-C4d's checkpoint writer reads it.
    pub fn changes(
        &self,
    ) -> impl Iterator<Item = (&String, Option<&SubmissionEntry>, Option<&SubmissionEntry>)> {
        self.entries.changes()
    }

    /// The submissions in commit order (`ordered`).
    pub fn ordered(&self) -> Vec<&PositionedSyncSubmission> {
        let mut ordered: Vec<&PositionedSyncSubmission> =
            self.entries.values().map(|entry| &entry.positioned).collect();
        ordered.sort_by_key(|entry| entry.position);
        ordered
    }

    /// A copy of every submission, in commit order (`pending`).
    pub fn pending(&self) -> Vec<SyncSubmission> {
        self.ordered().into_iter().map(|entry| entry.submission.clone()).collect()
    }

    /// The change submitted as `submission_id` (`get`).
    pub fn get(&self, submission_id: &str) -> Option<&SyncChange> {
        self.entries.get(&submission_id.to_owned()).map(|entry| &entry.positioned.submission.change)
    }

    /// The submission is answered (`remove`).
    pub fn remove(&mut self, submission_id: &str) {
        self.entries.delete(&submission_id.to_owned());
    }

    /// Add the ids of every submission's bytes to `named` and answer the
    /// size of their requests alone (`retain`).
    pub fn retain(&self, named: &mut indexmap::IndexSet<String>) -> u64 {
        let mut bytes = 0;
        for entry in self.entries.values() {
            bytes += entry.manifest_bytes;
            named.extend(entry.positioned.submission.change.resources.keys().cloned());
        }
        #[cfg(feature = "call-count")]
        let bytes = super::probe::retained(bytes);
        bytes
    }

    /// The tracker's job opens: each entry's first change is noted.
    pub fn begin(&mut self) {
        self.entries.begin();
    }

    /// The job's changes stand.
    pub fn keep(&mut self) {
        self.entries.keep();
    }

    /// Put back every entry the job changed.
    pub fn take_back(&mut self) {
        self.entries.take_back();
    }
}

/// The queue or its bytes have no room for another edit (`pendingFull`).
pub(crate) fn pending_full(limit: &'static str, max: u64, used: u64) -> EngineError {
    EngineError::with_message(EngineErrorCode::Conflict, "sync: no room for another pending edit")
        .with_details(json!({ "reason": "pending-full", "limit": limit, "max": max, "used": used }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::SeededIdSource;

    fn base() -> SyncBase {
        SyncBase { sha256: "a".repeat(64), size_bytes: 10, layer_sha256: None }
    }

    fn row(name: &str) -> SyncRecord {
        SyncRecord::from_value(json!({
            "type": "annotation",
            "key": { "kind": "named", "page": { "kind": "objectNumber", "objectNumber": 3 }, "name": name },
            "rev": { "n": 1, "session": "s" },
            "data": null,
            "owner": { "author": "Ann", "userId": "ann", "createdBy": "ann", "groupId": null },
            "resources": {}
        }))
    }

    #[test]
    fn a_removal_taken_back_keeps_its_commit_position() {
        let ids = SeededIdSource::new(7);
        let mut queue = SyncSubmissions::default();
        let first = queue.add("a", base(), &[row("a")], SyncResources::new(), &ids).unwrap();
        let second = queue.add("b", base(), &[row("b")], SyncResources::new(), &ids).unwrap();
        queue.begin();
        queue.remove(&first);
        queue.take_back();
        let order: Vec<&str> =
            queue.ordered().iter().map(|entry| entry.submission.submission_id.as_str()).collect();
        assert_eq!(order, [first.as_str(), second.as_str()]);
    }

    #[test]
    fn a_full_queue_refuses_another_submission() {
        let ids = SeededIdSource::new(7);
        let mut queue = SyncSubmissions::default();
        for n in 0..MAX_SYNC_SUBMISSIONS {
            queue.add(&n.to_string(), base(), &[row("a")], SyncResources::new(), &ids).unwrap();
        }
        let refused =
            queue.add("over", base(), &[row("a")], SyncResources::new(), &ids).unwrap_err();
        assert_eq!(refused.code, EngineErrorCode::Conflict);
        assert_eq!(refused.message, "sync: no room for another pending edit");
        assert_eq!(
            refused.details.unwrap(),
            json!({ "reason": "pending-full", "limit": "submissions", "max": 1000, "used": 1001 })
        );
    }
}
