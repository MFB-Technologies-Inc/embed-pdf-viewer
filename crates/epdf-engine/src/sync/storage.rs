//! What storage publishes (`core/src/sync/storage.ts`). Only the batch is
//! here: the storage session, the storage and recovery handles are the
//! host's contract (promises and abort signals) and belong with the host's
//! storage binding.

use super::checkpoint::SyncCheckpointChanges;

/// One atomic publication (`SyncStorageBatch`). Only a claim can create a
/// slot or replace its owner.
///
/// A claim has no `changes` and expects the generation it validated, or
/// `None` for an absent slot. An edit has `changes` and always expects a
/// generation.
#[derive(Debug, Clone, PartialEq)]
pub struct SyncStorageBatch {
    /// [`super::checkpoint::SYNC_CHECKPOINT_VERSION`].
    pub version: u32,
    pub owner: String,
    pub generation: String,
    pub expected: Option<String>,
    pub changes: Option<SyncCheckpointChanges>,
}
