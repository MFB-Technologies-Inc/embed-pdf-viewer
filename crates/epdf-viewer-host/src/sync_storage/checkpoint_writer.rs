//! One claim's writer (`packages/engine/main/src/worker/CheckpointWriter.ts`):
//! keeps each detached update until the claim stores it or loses
//! ownership. A storage retry never repeats the PDF operation.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use epdf_engine::ids::IdSource;
use epdf_engine::sync as engine_sync;
use epdf_kernel::signal::AbortSignal;
use epdf_kernel::{Error, Promise, rt};
use serde_json::json;

use super::{StorageDecision, StorageSession};

/// Why a writer stopped (`Failure`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StorageFailure {
    /// Another generation, owner or version holds the slot.
    Stale,
    /// The last attempt definitely installed nothing.
    Aborted,
    /// No answer, a throw or a timeout: either generation may be durable.
    Unknown,
    /// The worker's answer is missing or uncertain.
    Worker,
}

impl StorageFailure {
    /// Its name in `details.outcome`.
    pub fn as_str(self) -> &'static str {
        match self {
            StorageFailure::Stale => "stale",
            StorageFailure::Aborted => "aborted",
            StorageFailure::Unknown => "unknown",
            StorageFailure::Worker => "worker",
        }
    }
}

/// `recoveryRequired(outcome)`: `Conflict` "sync: recovery required before
/// using this document again", details `{ reason: 'recovery-required',
/// outcome }`.
pub fn recovery_required(outcome: StorageFailure) -> Error {
    Error::engine("Conflict", "sync: recovery required before using this document again")
        .with("details", json!({ "reason": "recovery-required", "outcome": outcome.as_str() }))
}

/// One atomic update of an already claimed document, base and writer
/// (`CheckpointBatch`): a [`engine_sync::SyncStorageBatch`] with changes.
pub type CheckpointBatch = engine_sync::SyncStorageBatch;

/// `CheckpointWriter`.
pub struct CheckpointWriter {
    store: Rc<dyn StorageSession>,
    owner: String,
    generation: RefCell<String>,
    storage_timeout_ms: f64,
    outstanding: RefCell<Option<CheckpointBatch>>,
    stopped: Cell<Option<StorageFailure>>,
    saving: Cell<bool>,
    inside: Cell<bool>,
}

impl CheckpointWriter {
    /// A writer for the claim `owner` installed as `generation`. Both must
    /// be named: `InvalidArg` "sync: invalid checkpoint claim".
    pub fn new(
        store: Rc<dyn StorageSession>,
        owner: String,
        generation: String,
        storage_timeout_ms: f64,
    ) -> Result<CheckpointWriter, Error> {
        if owner.is_empty() || generation.is_empty() {
            return Err(Error::engine("InvalidArg", "sync: invalid checkpoint claim"));
        }
        Ok(CheckpointWriter {
            store,
            owner,
            generation: RefCell::new(generation),
            storage_timeout_ms,
            outstanding: RefCell::new(None),
            stopped: Cell::new(None),
            saving: Cell::new(false),
            inside: Cell::new(false),
        })
    }

    /// `canRetry`: a batch waits, the writer stopped, and no attempt runs.
    pub fn can_retry(&self) -> bool {
        self.outstanding.borrow().is_some() && self.stopped.get().is_some() && !self.saving.get()
    }

    /// `outcome`: why the writer stopped, if it did.
    pub fn outcome(&self) -> Option<StorageFailure> {
        self.stopped.get()
    }

    /// `failure`: the error a stopped writer answers with.
    pub fn failure(&self) -> Option<Error> {
        self.stopped.get().map(recovery_required)
    }

    /// `callingStore`: the adapter is being called now. A direct call from
    /// it into the document would wait on itself; an asynchronous cycle
    /// times out.
    pub fn calling_store(&self) -> bool {
        self.inside.get()
    }

    /// `stop()`: the writer stops, for a worker failure unless it already
    /// had a reason, and answers why.
    pub fn stop(&self) -> Error {
        let outcome = self.stopped.get().unwrap_or(StorageFailure::Worker);
        self.stopped.set(Some(outcome));
        recovery_required(outcome)
    }

    /// `write(changes)`: store one committed job's changes as the next
    /// generation. A stopped writer, or one with a batch still waiting,
    /// refuses.
    pub fn write(self: &Rc<Self>, changes: engine_sync::SyncCheckpointChanges) -> Promise<()> {
        if let Some(outcome) = self.stopped.get() {
            return Promise::rejected(recovery_required(outcome));
        }
        if self.outstanding.borrow().is_some() {
            return Promise::rejected(self.stop());
        }
        let generation = match epdf_engine::ids::SystemIdSource.next_uuid_v4() {
            Ok(generation) => generation,
            Err(error) => return Promise::rejected(crate::native_engine::engine_refusal(error)),
        };
        let batch = CheckpointBatch {
            version: engine_sync::SYNC_CHECKPOINT_VERSION,
            owner: self.owner.clone(),
            expected: Some(self.generation.borrow().clone()),
            generation,
            changes: Some(changes),
        };
        *self.outstanding.borrow_mut() = Some(batch.clone());
        self.persist(batch)
    }

    /// `retry()`: store the waiting batch again, exactly as it was.
    pub fn retry(self: &Rc<Self>) -> Promise<()> {
        let batch = self.outstanding.borrow().clone();
        match batch {
            Some(batch) if self.stopped.get().is_some() && !self.saving.get() => {
                self.persist(batch)
            }
            _ => Promise::rejected(Error::engine(
                "Conflict",
                "sync: no checkpoint available for retry",
            )),
        }
    }

    /// `persist(batch)`: one commit, raced against the storage deadline. A
    /// throw or a lost reply says nothing about which generation is
    /// durable.
    fn persist(self: &Rc<Self>, batch: CheckpointBatch) -> Promise<()> {
        self.saving.set(true);
        let controller = AbortSignal::new();
        // `None` is `'unknown'`.
        let (decided, decide) = Promise::<Option<StorageDecision>>::pending();
        let (timeout, aborting) = (decide.clone(), controller.clone());
        let timer = rt::set_timeout(self.storage_timeout_ms, move || {
            timeout.resolve(None);
            aborting.abort(Error::dom_abort());
        });
        // An adapter may keep its input, change it, or answer after a
        // timeout: it gets its own copy.
        self.inside.set(true);
        let committed = self.store.commit(batch.clone(), controller);
        self.inside.set(false);
        committed.on_settle(move |result| decide.resolve(result.as_ref().ok().copied()));
        let writer = self.clone();
        Promise::spawn(async move {
            let decision = decided.await.ok().flatten();
            rt::clear_timer(timer);
            writer.inside.set(false);
            writer.saving.set(false);
            if decision == Some(StorageDecision::Stored) {
                *writer.generation.borrow_mut() = batch.generation;
                writer.stopped.set(None);
                *writer.outstanding.borrow_mut() = None;
                return Ok(());
            }
            if decision == Some(StorageDecision::Stale) {
                *writer.outstanding.borrow_mut() = None;
            }
            // A definite abort of a retry cannot disprove a previous commit.
            let outcome = match decision {
                Some(StorageDecision::Stale) => StorageFailure::Stale,
                Some(StorageDecision::Aborted)
                    if writer.stopped.get() != Some(StorageFailure::Unknown) =>
                {
                    StorageFailure::Aborted
                }
                _ => StorageFailure::Unknown,
            };
            writer.stopped.set(Some(outcome));
            Err(recovery_required(outcome))
        })
    }
}
