//! Annotation sync: the record format devices exchange, and how each device
//! applies records so that devices holding the same records show the same
//! annotations (`packages/engine/core/src/sync/`). One file per upstream
//! file.
//!
//! What upstream exports from the package root is public here: the types,
//! keys, owners, revisions, the JSON codec and [`check_sync_record`]. The
//! planners and the state tables are the engine's own (upstream's
//! `/runtime` entry) and stay `pub(crate)`: none of these compiles outside
//! the crate.
//!
//! ```compile_fail,E0603
//! let _ = epdf_engine::sync::plan::plan_sync_apply;
//! ```
//!
//! ```compile_fail,E0603
//! let _ = epdf_engine::sync::answer::plan_sync_answer;
//! ```
//!
//! ```compile_fail,E0603
//! let _ = epdf_engine::sync::local::plan_local_change;
//! ```
//!
//! ```compile_fail,E0603
//! let _ = epdf_engine::sync::records::records_of;
//! ```
//!
//! ```compile_fail,E0603
//! let _ = epdf_engine::sync::state::empty_sync_state;
//! ```
//!
//! ```compile_fail,E0603
//! let _ = epdf_engine::sync::checkpoint::sync_checkpoint_of;
//! ```
//!
//! ```compile_fail,E0603
//! let _ = epdf_engine::sync::read_checkpoint::read_sync_checkpoint;
//! ```

// The engine's sync feature (`features::sync`) calls the planners and the
// state; the answer planner and the ordering are the server's, which no
// engine path calls yet.
#![cfg_attr(not(test), allow(dead_code))]

pub(crate) mod answer;
pub(crate) mod answer_keys;
pub mod checkpoint;
pub mod codec;
pub(crate) mod draft;
pub mod key;
pub(crate) mod local;
pub(crate) mod ordering;
pub mod owner;
pub(crate) mod plan;
pub(crate) mod read_checkpoint;
pub mod reconcile;
pub(crate) mod record_checks;
pub(crate) mod records;
pub mod revision;
pub mod rights;
pub(crate) mod state;
pub mod storage;
pub mod types;
pub(crate) mod waiting;

#[cfg(test)]
mod tests;

/// An annotation as a record carries it (`syncAnnotationOf`), for tests
/// that check records against an independent read.
#[doc(hidden)]
pub fn project_sync_annotation(
    annotation: &types::SyncAnnotation,
    key_of: &dyn Fn(&crate::identity::AnnotationRef) -> Option<types::SyncKey>,
    annotation_of: &dyn Fn(&crate::identity::AnnotationRef) -> Option<types::SyncAnnotation>,
) -> types::SyncAnnotation {
    records::sync_annotation_of(annotation, key_of, annotation_of)
}

pub use checkpoint::{
    MAX_SYNC_SUBMISSIONS, SYNC_CHECKPOINT_FORMAT, SYNC_CHECKPOINT_VERSION, StoredSyncSubmission,
    SyncCheckpoint, SyncCheckpointChanges, SyncCheckpointHeader, SyncCheckpointScope,
};
pub use codec::{
    SyncTransferOptions, parse_sync_answer, parse_sync_change, parse_sync_snapshot,
    split_sync_snapshot, stringify_sync_answer, stringify_sync_change, stringify_sync_snapshot,
};
pub use key::{decode_sync_key, encode_sync_key, is_sync_key, page_of_sync_key};
pub use owner::{is_sync_owner, sync_owner_of};
pub use reconcile::{
    SyncOriginal, SyncReconcileInput, SyncReconcileResult, SyncRefusal, SyncRefusalReason,
    reconcile_sync_change,
};
pub use revision::{
    compare_sync_revisions, file_revision, is_later_revision, is_valid_sync_revision,
    later_revision, next_sync_revision,
};
pub use rights::{SyncAuthor, SyncAuthorContext, SyncRightsVerdict, check_sync_record};
pub use storage::SyncStorageBatch;
pub use types::{
    ResourceId, SYNC_ANSWER_FORMAT, SYNC_ANSWER_VERSION, SYNC_CHANGE_FORMAT, SYNC_CHANGE_VERSION,
    SyncAnnotation, SyncAnswer, SyncAnswerRows, SyncApplyResult, SyncBase, SyncChange, SyncDrop,
    SyncDropReason, SyncExisting, SyncKey, SyncOwner, SyncRecord, SyncReply, SyncResourceRoles,
    SyncResources, SyncRevision, SyncSnapshot, SyncSubmission,
};
