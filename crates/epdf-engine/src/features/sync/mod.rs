//! The engine side of annotation sync
//! (`packages/engine/services/src/features/sync/`): the tracker kept beside
//! a document opened with sync, the records it keeps, the document as sync
//! reads it, and the writes a plan makes. The planners and the record
//! format are the sync core's ([`crate::sync`]). The client
//! ([`client::LocalDocumentSync`]) is public, a native app's `doc.sync`; the
//! watch is public because a create names it in its services.

pub(crate) mod checkpoint_writer;
pub mod client;
pub(crate) mod journal;
pub(crate) mod original;
pub(crate) mod pages_written_by;
#[cfg(feature = "call-count")]
#[doc(hidden)]
pub mod probe;
pub(crate) mod read_page_keys;
pub(crate) mod record_store;
pub(crate) mod session_view;
pub(crate) mod submissions;
pub(crate) mod tracker;
pub mod watch;
pub(crate) mod write_plan;

#[cfg(test)]
mod tests;

pub(crate) use pages_written_by::pages_written_by;
pub(crate) use tracker::{LayerHashSource, SyncTracker};
pub use watch::AnnotationWriteWatch;
