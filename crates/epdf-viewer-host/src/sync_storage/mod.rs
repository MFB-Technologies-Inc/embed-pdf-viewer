//! Offline storage for a server-ordered document: upstream's main-thread
//! half of recovery (`packages/engine/main/src/worker/StorageBinding.ts`,
//! `CheckpointWriter.ts`, `storage/storageTimeouts.ts`), on the kernel
//! thread beside [`crate::native_engine`].
//!
//! The engine worker never calls storage. It answers the base an open
//! restores onto (`recoveryBase`), restores the checkpoint the binding
//! loaded (`sync.restore`), and attaches what each committed write changed
//! (`checkpoint`). Here the binding acquires the slot, loads, restores,
//! claims, and stores each change before the write's caller hears of it.
//!
//! The two storage traits are the app's contract on this thread
//! ([`StorageBackend`], [`StorageSession`]). Upstream calls them
//! `SyncStorage` and `SyncStorageSession`; those names belong to the
//! foreign traits a native app implements, which answer through
//! completions from any thread and are adapted to these.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use epdf_engine::sync as engine_sync;
use epdf_kernel::signal::AbortSignal;
use epdf_kernel::{Error, Promise};
use serde_json::{Map, Value, json};

pub mod binding;
pub mod checkpoint_writer;
pub mod conformance;
pub mod foreign;
pub(crate) mod gate;
pub mod timeouts;

pub use binding::{FailureOutcome, RecoveryState, StorageBinding, SyncRecovery};
pub use timeouts::{StorageTimeouts, storage_timeouts};

/// An app's store for one document's server-ordered sync, bound to a
/// workspace and document (`SyncStorage`). The engine supplies the opening
/// version and the authenticated user.
pub trait StorageBackend {
    /// `acquire(scope, signal)`: an exclusive reservation of the slot for
    /// `scope`, or `None` when another editor holds it. Never take it away
    /// from a live writer.
    fn acquire(
        &self,
        scope: engine_sync::SyncCheckpointScope,
        signal: AbortSignal,
    ) -> Promise<Option<Rc<dyn StorageSession>>>;

    /// `requireExisting`: refuse an absent slot when the app knows a
    /// generation should exist.
    fn require_existing(&self) -> bool {
        false
    }

    /// `storageTimeoutMs`, `workerTimeoutMs` and `retryDecisionTimeoutMs`,
    /// checked when the document opens.
    fn timeouts(&self) -> StorageTimeouts {
        StorageTimeouts::default()
    }
}

/// An exclusive reservation for one writer on one exact PDF and layer
/// (`SyncStorageSession`).
pub trait StorageSession {
    /// `load(signal)`: one consistent generation, or `None` only for an
    /// absent slot. Leaves it untouched.
    fn load(&self, signal: AbortSignal) -> Promise<Option<engine_sync::SyncCheckpoint>>;

    /// `commit(batch, signal)`: compare the version and the expected
    /// generation atomically. A batch with no changes claims the validated
    /// slot; for edits check the owner too. A retry of an installed
    /// generation is [`StorageDecision::Stored`]. `Aborted` means this
    /// attempt definitely installed nothing. Fence late calls after
    /// release. Preserve insertion order and apply resource changes
    /// atomically.
    fn commit(
        &self,
        batch: engine_sync::SyncStorageBatch,
        signal: AbortSignal,
    ) -> Promise<StorageDecision>;

    /// `release()`: give the reservation back, synchronously, including on
    /// failed or cancelled opens. An `Err` is upstream's throwing `release`.
    fn release(&self) -> Result<(), Error>;
}

/// What a commit did (`'stored' | 'stale' | 'aborted'`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StorageDecision {
    /// The generation is installed, by this attempt or an earlier one.
    Stored,
    /// Another generation, owner or version holds the slot.
    Stale,
    /// This attempt definitely installed nothing.
    Aborted,
}

/// `new EngineError(Conflict, 'sync: ' + reason, { details: { reason } })`
/// (`StorageBinding.unavailable`).
pub(crate) fn unavailable(reason: &str) -> Error {
    Error::engine("Conflict", format!("sync: {reason}"))
        .with("details", json!({ "reason": reason }))
}

/// Whether `error` is one upstream rethrows as it is from a storage call
/// (`error instanceof EngineError || error instanceof AbortError`): an
/// engine error, a permission refusal or an abort. Anything else the app
/// threw reads as `storage-unavailable`.
pub(crate) fn is_engine_or_abort(error: &Error) -> bool {
    error.is_abort() || error.name == "EngineError" || error.name == "PermissionDenied"
}

/// The last handle given out, and each storage not taken yet by its handle.
type Storages = (u64, HashMap<u64, Rc<dyn StorageBackend>>);

thread_local! {
    /// Storages handed to an open, by the handle its options name.
    static STORAGES: RefCell<Storages> = RefCell::new((0, HashMap::new()));
}

/// Hold `storage` for one open on this thread: the value to put in the
/// open's options as `syncStorage` (`{"$host": "syncStorage", "$storage": n}`).
/// Each engine open of the tab, a retry included, builds its own binding over
/// it, as upstream builds a new `StorageBinding` from the same object. As a
/// `$host` value the kernel holds it with the open's record and hands it back
/// through the host releaser when the tab closes ([`release_storage`]).
pub fn register_storage(storage: Rc<dyn StorageBackend>) -> Value {
    let id = STORAGES.with(|s| {
        let mut s = s.borrow_mut();
        s.0 += 1;
        let id = s.0;
        s.1.insert(id, storage);
        id
    });
    json!({ "$host": "syncStorage", "$storage": id })
}

/// The storage `handle` names: `None` for a handle that names none, or one
/// already let go of.
pub(crate) fn storage_of(handle: &Value) -> Option<Rc<dyn StorageBackend>> {
    let id = handle.get("$storage").and_then(Value::as_u64)?;
    STORAGES.with(|s| s.borrow().1.get(&id).cloned())
}

/// Let go of the storage a released `$host` value names, if it names one.
/// What the host releaser calls for a closed tab's options.
pub fn release_storage(handle: &Value) {
    if let Some(id) = handle.get("$storage").and_then(Value::as_u64) {
        let _ = STORAGES.try_with(|s| s.borrow_mut().1.remove(&id));
    }
}

/// How many storages an open or a tab holds, on this thread.
pub fn registered_storages() -> usize {
    STORAGES.with(|s| s.borrow().1.len())
}

fn malformed(message: impl Into<String>) -> Error {
    Error::engine("WireFormat", message.into())
}

/// The `checkpoint` of a reply envelope (decisions.md CU-C4d-D1) as the
/// changes it spells: ordered `[key, value]` pairs, `null` removing an
/// entry, each resource the payload its id names, taken out of `payloads`.
pub(crate) fn changes_of_wire(
    wire: &Value,
    payloads: &mut [Vec<u8>],
) -> Result<engine_sync::SyncCheckpointChanges, Error> {
    let pairs = |name: &str| -> Result<Vec<(String, Option<Value>)>, Error> {
        let list = wire
            .get(name)
            .and_then(Value::as_array)
            .ok_or_else(|| malformed(format!("checkpoint.{name} is not a list")))?;
        list.iter()
            .map(|pair| {
                let key = pair.get(0).and_then(Value::as_str);
                match (key, pair.get(1)) {
                    (Some(key), Some(value)) => {
                        Ok((key.to_owned(), Some(value.clone()).filter(|v| !v.is_null())))
                    }
                    _ => Err(malformed(format!("checkpoint.{name} has an entry that is not one"))),
                }
            })
            .collect()
    };
    let rows = |name: &str| -> Result<_, Error> {
        Ok(pairs(name)?
            .into_iter()
            .map(|(key, row)| (key, row.map(engine_sync::SyncRecord::from_value)))
            .collect())
    };
    let pending = pairs("pending")?
        .into_iter()
        .map(|(id, stored)| {
            Ok((id, stored.map(|stored| stored_submission_of(&stored)).transpose()?))
        })
        .collect::<Result<_, Error>>()?;
    let mut resources = engine_sync::SyncResources::default();
    let named = wire
        .get("resources")
        .and_then(Value::as_object)
        .ok_or_else(|| malformed("checkpoint.resources is not a map"))?;
    for (id, named) in named {
        let bytes = named
            .get("payload")
            .and_then(Value::as_u64)
            .and_then(|index| payloads.get_mut(index as usize))
            .ok_or_else(|| malformed(format!("checkpoint resource {id} names no payload")))?;
        resources.insert(id.clone(), std::mem::take(bytes));
    }
    let released = wire
        .get("released")
        .and_then(Value::as_array)
        .ok_or_else(|| malformed("checkpoint.released is not a list"))?
        .iter()
        .map(|id| id.as_str().map(str::to_owned).ok_or_else(|| malformed("a released id")))
        .collect::<Result<_, Error>>()?;
    Ok(engine_sync::SyncCheckpointChanges {
        effective: rows("effective")?,
        kept_aside: rows("keptAside")?,
        pending,
        resources,
        released,
    })
}

/// A `StoredSyncSubmission` from its JSON.
pub fn stored_submission_of(value: &Value) -> Result<engine_sync::StoredSyncSubmission, Error> {
    let position = value.get("position").and_then(Value::as_u64);
    let id = value.get("submissionId").and_then(Value::as_str);
    match (position, id, value.get("change")) {
        (Some(position), Some(id), Some(change)) => Ok(engine_sync::StoredSyncSubmission {
            position,
            submission_id: id.to_owned(),
            change: change.clone(),
        }),
        _ => Err(malformed("a stored submission is not one")),
    }
}

/// The `sync.restore` request's `checkpoint`, `null` for none, with the
/// checkpoint's bytes as payloads named by id (decisions.md CU-C4d-D1).
pub(crate) fn restore_checkpoint(
    checkpoint: Option<&engine_sync::SyncCheckpoint>,
) -> (Value, Vec<Vec<u8>>) {
    let Some(checkpoint) = checkpoint else { return (Value::Null, Vec::new()) };
    let mut value = checkpoint.to_value();
    let mut named = Map::new();
    let mut payloads = Vec::new();
    for (id, bytes) in &checkpoint.resources {
        named.insert(id.clone(), json!({ "payload": payloads.len() }));
        payloads.push(bytes.clone());
    }
    value["resources"] = Value::Object(named);
    (value, payloads)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wire_checkpoint_reads_as_its_changes_in_order_with_its_bytes() {
        let row = json!({ "type": "annotation", "key": { "kind": "named", "page": { "objectNumber": 3 }, "name": "z" },
            "rev": { "n": 1, "session": "s" }, "data": null, "owner": null, "resources": {} });
        let stored = json!({ "position": 4, "submissionId": "a",
            "change": { "format": "embedpdf/sync-change", "version": 1, "records": [], "resources": [] } });
        let wire = json!({
            "effective": [["named:3:z", row], ["named:3:a", null]],
            "keptAside": [],
            "pending": [["a", stored], ["b", null]],
            "resources": { "sha256-x": { "payload": 1 } },
            "released": ["sha256-y"],
        });
        let mut payloads = vec![b"result".to_vec(), b"abc".to_vec()];
        let changes = changes_of_wire(&wire, &mut payloads).unwrap();
        let keys: Vec<&String> = changes.effective.keys().collect();
        assert_eq!(keys, ["named:3:z", "named:3:a"]);
        assert!(changes.effective["named:3:a"].is_none());
        assert_eq!(changes.pending["a"].as_ref().unwrap().position, 4);
        assert!(changes.pending["b"].is_none());
        assert_eq!(changes.resources["sha256-x"], b"abc");
        assert_eq!(changes.released, ["sha256-y"]);
        assert_eq!(payloads[0], b"result");
    }

    #[test]
    fn a_checkpoint_that_does_not_read_is_a_wire_format_error() {
        let error = changes_of_wire(&json!({ "effective": 3 }), &mut []).unwrap_err();
        assert_eq!(error.code(), Some("WireFormat"));
        let named = json!({ "effective": [], "keptAside": [], "pending": [],
            "resources": { "sha256-x": { "payload": 9 } }, "released": [] });
        assert_eq!(changes_of_wire(&named, &mut []).unwrap_err().code(), Some("WireFormat"));
    }
}
