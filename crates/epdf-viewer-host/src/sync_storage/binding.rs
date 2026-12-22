//! One storage-backed document's binding to its storage
//! (`packages/engine/main/src/worker/StorageBinding.ts`): an open holds a
//! reservation while it validates, only a verified checkpoint may claim the
//! slot, and every committed write is stored before its caller hears of it.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use epdf_engine::ids::IdSource;
use epdf_engine::sync as engine_sync;
use epdf_kernel::signal::AbortSignal;
use epdf_kernel::{Error, Promise, Unsubscribe, rt};

use super::checkpoint_writer::{CheckpointWriter, StorageFailure};
use super::{
    StorageBackend, StorageDecision, StorageSession, StorageTimeouts, is_engine_or_abort,
    storage_timeouts, unavailable,
};

/// Where a storage-backed document stands (`SyncRecovery['state']`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoveryState {
    /// The open, or the unlock, has not claimed the slot yet.
    Opening,
    /// Every write is stored before it resolves.
    Active,
    /// A failed write is being stored again.
    Retrying,
    /// A failed write waits for `retry()`.
    Failed,
    /// The original call rejected, or the base changed: the handle needs a
    /// reopen.
    Reopen,
    /// The document closed.
    Closed,
}

impl RecoveryState {
    /// Its upstream name.
    pub fn as_str(self) -> &'static str {
        match self {
            RecoveryState::Opening => "opening",
            RecoveryState::Active => "active",
            RecoveryState::Retrying => "retrying",
            RecoveryState::Failed => "failed",
            RecoveryState::Reopen => "reopen",
            RecoveryState::Closed => "closed",
        }
    }
}

/// What an `onFailure` handler is told (`'aborted' | 'unknown'`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailureOutcome {
    Aborted,
    Unknown,
}

type FailureListener = Rc<dyn Fn(FailureOutcome)>;
/// `resume(attempt)`: the retry's promise, or `None` to give up.
type Resume = Box<dyn FnOnce(Option<Promise<()>>)>;

/// `StorageBinding`.
pub struct StorageBinding {
    storage: Rc<dyn StorageBackend>,
    user_id: String,
    timeouts: StorageTimeouts,
    session: RefCell<Option<Rc<dyn StorageSession>>>,
    writer: RefCell<Option<Rc<CheckpointWriter>>>,
    stopped: RefCell<Option<Error>>,
    release_error: RefCell<Option<Error>>,
    retrying: RefCell<Option<Promise<()>>>,
    listeners: RefCell<Vec<(u64, FailureListener)>>,
    next_listener: Cell<u64>,
    resume: RefCell<Option<Resume>>,
    closing: Cell<bool>,
    phase: Cell<RecoveryState>,
    inside: Cell<bool>,
    copying: Cell<bool>,
    /// The store a committed write waits for, until it settles: what a
    /// shutdown waits for (`job.saving`).
    saving: RefCell<Option<Promise<()>>>,
}

impl StorageBinding {
    /// A binding of `storage` for `user_id`. The storage's deadlines are
    /// checked now (`storageTimeouts`), before any slot is acquired.
    pub fn new(storage: Rc<dyn StorageBackend>, user_id: String) -> Result<StorageBinding, Error> {
        let timeouts = storage_timeouts(storage.timeouts())?;
        Ok(StorageBinding {
            storage,
            user_id,
            timeouts,
            session: RefCell::new(None),
            writer: RefCell::new(None),
            stopped: RefCell::new(None),
            release_error: RefCell::new(None),
            retrying: RefCell::new(None),
            listeners: RefCell::new(Vec::new()),
            next_listener: Cell::new(0),
            resume: RefCell::new(None),
            closing: Cell::new(false),
            phase: Cell::new(RecoveryState::Opening),
            inside: Cell::new(false),
            copying: Cell::new(false),
            saving: RefCell::new(None),
        })
    }

    /// The checked deadlines.
    pub fn timeouts(&self) -> StorageTimeouts {
        self.timeouts
    }

    /// `state`.
    pub fn state(&self) -> RecoveryState {
        self.phase.get()
    }

    /// `canRetry`: a failed write's exact batch can be stored again, even
    /// after the original call rejected.
    pub fn can_retry(&self) -> bool {
        !self.closing.get()
            && !self.copying.get()
            && (self.resume.borrow().is_some() || self.stopped.borrow().is_some())
            && self.writer.borrow().as_ref().is_some_and(|writer| writer.can_retry())
    }

    /// `canDownloadCopy`: only in `reopen` after a stop whose outcome left
    /// the local PDF unpublished (`aborted`, `unknown`, or none). Once
    /// stopped, only a successful late retry clears the storage failure;
    /// the local fields may still need saving after it.
    pub fn can_download_copy(&self) -> bool {
        if self.closing.get()
            || self.copying.get()
            || self.phase.get() != RecoveryState::Reopen
            || self.stopped.borrow().is_none()
        {
            return false;
        }
        let writer = self.writer.borrow();
        let Some(writer) = writer.as_ref() else { return false };
        matches!(
            writer.outcome(),
            None | Some(StorageFailure::Aborted) | Some(StorageFailure::Unknown)
        )
    }

    /// `beginCopy()`: exclude retries until the worker finishes the copy,
    /// even when its caller stops waiting. The function ends it.
    pub fn begin_copy(self: &Rc<Self>) -> Box<dyn FnOnce()> {
        self.copying.set(true);
        let binding = self.clone();
        Box::new(move || binding.copying.set(false))
    }

    /// `callingStore`: the storage is being called now.
    pub fn calling_store(&self) -> bool {
        self.inside.get() || self.writer.borrow().as_ref().is_some_and(|w| w.calling_store())
    }

    /// `failure`: what every later call of the document is refused with,
    /// once the binding stopped. Once the original call rejected, a late
    /// retry may have lost the claim; even a successful retry cannot
    /// republish the original answer.
    pub fn failure(&self) -> Option<Error> {
        let stopped = self.stopped.borrow().clone()?;
        Some(self.writer.borrow().as_ref().and_then(|writer| writer.failure()).unwrap_or(stopped))
    }

    /// `stop()`: the handle needs a reopen. Answers why, the first reason
    /// kept.
    pub fn stop(&self) -> Error {
        self.phase.set(RecoveryState::Reopen);
        if let Some(stopped) = self.stopped.borrow().clone() {
            return stopped;
        }
        let stopped = match self.writer.borrow().as_ref() {
            Some(writer) => writer.stop(),
            None => unavailable("recovery-required"),
        };
        *self.stopped.borrow_mut() = Some(stopped.clone());
        stopped
    }

    /// `write(changes)`: store a committed job's changes. One failure gets
    /// one automatic retry; when that fails too, a write with `onFailure`
    /// listeners waits for the user's `retry()` (`waitForRetry`).
    pub fn write(self: &Rc<Self>, changes: engine_sync::SyncCheckpointChanges) -> Promise<()> {
        let writer = self.writer.borrow().clone();
        let writer = match writer {
            Some(writer) if self.phase.get() == RecoveryState::Active => writer,
            _ => return Promise::rejected(self.stop()),
        };
        let binding = self.clone();
        let written = writer.write(changes);
        let saving = Promise::spawn(async move {
            let Err(error) = written.await else { return Ok(()) };
            if !writer.can_retry() {
                return Err(error);
            }
            binding.phase.set(RecoveryState::Retrying);
            if let Err(failure) = writer.retry().await {
                let outcome = match writer.outcome() {
                    Some(StorageFailure::Aborted) => Some(FailureOutcome::Aborted),
                    Some(StorageFailure::Unknown) => Some(FailureOutcome::Unknown),
                    _ => None,
                };
                match outcome {
                    Some(outcome)
                        if !binding.closing.get() && !binding.listeners.borrow().is_empty() =>
                    {
                        binding.wait_for_retry(outcome, failure).await?;
                    }
                    _ => return Err(failure),
                }
            }
            binding.phase.set(RecoveryState::Active);
            Ok(())
        });
        *self.saving.borrow_mut() = Some(saving.clone());
        saving
    }

    /// The store a committed write waits for, if one runs.
    pub(crate) fn saving(&self) -> Option<Promise<()>> {
        self.saving.borrow().clone().filter(|saving| !saving.is_settled())
    }

    /// `waitForRetry(outcome, failure)`: the write's caller keeps waiting,
    /// and its answer is published only if the user's retry stores it
    /// within `retryDecisionTimeoutMs`. Each listener hears of the failure
    /// on a later turn, if the wait still runs and it still listens.
    fn wait_for_retry(self: &Rc<Self>, outcome: FailureOutcome, failure: Error) -> Promise<()> {
        self.phase.set(RecoveryState::Failed);
        let (waited, resolver) = Promise::<()>::pending();
        let expired = Rc::downgrade(self);
        let timer = rt::set_timeout(self.timeouts.retry_decision_timeout_ms, move || {
            if let Some(binding) = expired.upgrade() {
                binding.resume_with(None);
            }
        });
        *self.resume.borrow_mut() = Some(Box::new(move |attempt: Option<Promise<()>>| {
            rt::clear_timer(timer);
            match attempt {
                Some(attempt) => attempt.on_settle(move |result| resolver.settle(result.clone())),
                None => resolver.reject(failure),
            }
        }));
        let listeners: Vec<(u64, FailureListener)> = self.listeners.borrow().clone();
        for (id, listener) in listeners {
            let binding = Rc::downgrade(self);
            rt::spawn(async move {
                rt::tick().await;
                let Some(binding) = binding.upgrade() else { return };
                let waiting = binding.resume.borrow().is_some();
                let listening = binding.listeners.borrow().iter().any(|(each, _)| *each == id);
                if waiting && listening {
                    // A handler that fails is reported by the panic hook.
                    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        listener(outcome)
                    }));
                }
            });
        }
        waited
    }

    /// Run the waiting `resume`, if any: it clears itself.
    fn resume_with(&self, attempt: Option<Promise<()>>) {
        let resume = self.resume.borrow_mut().take();
        if let Some(resume) = resume {
            resume(attempt);
        }
    }

    /// `onFailure(handler)`: subscribe before editing to keep a write
    /// pending after its automatic retry fails. A closing binding takes no
    /// new listener.
    pub fn on_failure(self: &Rc<Self>, handler: Rc<dyn Fn(FailureOutcome)>) -> Unsubscribe {
        let id = self.next_listener.get();
        self.next_listener.set(id + 1);
        if !self.closing.get() {
            self.listeners.borrow_mut().push((id, handler));
        }
        let binding = Rc::downgrade(self);
        Unsubscribe::new(move || {
            if let Some(binding) = binding.upgrade() {
                binding.listeners.borrow_mut().retain(|(each, _)| *each != id);
            }
        })
    }

    /// `retry()`: store the failed batch again without replaying the edit.
    /// In `failed` a success resumes the document; in `reopen` it only
    /// saves the batch, since the original call already rejected.
    pub fn retry(self: &Rc<Self>) -> Promise<()> {
        let writer = self.writer.borrow().clone();
        let writer = match writer {
            Some(writer) if self.can_retry() && self.retrying.borrow().is_none() => writer,
            _ => return Promise::rejected(unavailable("no-storage-retry")),
        };
        let resumes = self.resume.borrow().is_some();
        self.phase.set(RecoveryState::Retrying);
        let attempt = writer.retry();
        *self.retrying.borrow_mut() = Some(attempt.clone());
        if resumes {
            self.resume_with(Some(attempt.clone()));
        }
        let binding = self.clone();
        Promise::spawn(async move {
            let result = attempt.await;
            binding.phase.set(match (&result, resumes) {
                (Ok(()), true) => RecoveryState::Active,
                _ => RecoveryState::Reopen,
            });
            *binding.retrying.borrow_mut() = None;
            result
        })
    }

    /// `beginClose()`: closing cancels a user decision, never a storage
    /// attempt already running.
    pub fn begin_close(&self) {
        self.closing.set(true);
        self.listeners.borrow_mut().clear();
        self.resume_with(None);
    }

    /// `open(base, cancelled, restore)`: acquire the slot for the opening
    /// base, load its generation, restore it through `restore` (which
    /// answers whether a submission waits), then claim the slot with a new
    /// owner. Answers what `restore` answered.
    pub fn open(
        self: &Rc<Self>,
        base: engine_sync::SyncBase,
        cancelled: AbortSignal,
        restore: impl FnOnce(Option<engine_sync::SyncCheckpoint>) -> Promise<bool> + 'static,
    ) -> Promise<bool> {
        let binding = self.clone();
        Promise::spawn(async move {
            let scope = engine_sync::SyncCheckpointScope { base, user_id: binding.user_id.clone() };
            let storage = binding.storage.clone();
            let session = binding
                .wait(&cancelled, move |signal| {
                    let acquired = storage.acquire(scope, signal.clone());
                    // Give a late reservation back, even if its provider
                    // ignored the cancellation.
                    Promise::spawn(async move {
                        let session = acquired.await?;
                        if signal.aborted() {
                            if let Some(session) = &session {
                                let _ = session.release();
                            }
                            return Err(Error::abort(None));
                        }
                        Ok(session)
                    })
                })
                .await?;
            let Some(session) = session else { return Err(unavailable("storage-busy")) };
            *binding.session.borrow_mut() = Some(session.clone());
            let loader = session.clone();
            let checkpoint = binding.wait(&cancelled, move |signal| loader.load(signal)).await?;
            if checkpoint.is_none() && binding.storage.require_existing() {
                return Err(unavailable("missing-checkpoint"));
            }
            let expected = checkpoint.as_ref().map(|checkpoint| checkpoint.generation.clone());
            let pending = restore(checkpoint).await?;
            let uuid = || {
                epdf_engine::ids::SystemIdSource
                    .next_uuid_v4()
                    .map_err(crate::native_engine::engine_refusal)
            };
            let (owner, generation) = (uuid()?, uuid()?);
            let claim = engine_sync::SyncStorageBatch {
                version: engine_sync::SYNC_CHECKPOINT_VERSION,
                owner: owner.clone(),
                expected,
                generation: generation.clone(),
                changes: None,
            };
            let claimer = session.clone();
            let decision =
                binding.wait(&cancelled, move |signal| claimer.commit(claim, signal)).await?;
            match decision {
                StorageDecision::Stored => {}
                StorageDecision::Stale => return Err(unavailable("stale-checkpoint")),
                StorageDecision::Aborted => return Err(unavailable("storage-unavailable")),
            }
            let writer = CheckpointWriter::new(
                session,
                owner,
                generation,
                binding.timeouts.storage_timeout_ms,
            )?;
            *binding.writer.borrow_mut() = Some(Rc::new(writer));
            binding.phase.set(RecoveryState::Active);
            Ok(pending)
        })
    }

    /// `wait(cancelled, action)`: one storage call under its own deadline
    /// (`storage-timeout`) and the open's cancellation. Anything the app
    /// throws that is not an engine error or an abort reads as
    /// `storage-unavailable`.
    fn wait<T: Clone + 'static>(
        self: &Rc<Self>,
        cancelled: &AbortSignal,
        action: impl FnOnce(AbortSignal) -> Promise<T>,
    ) -> Promise<T> {
        if cancelled.aborted() {
            return Promise::rejected(Error::abort(cancelled.reason_value()));
        }
        let controller = AbortSignal::new();
        let deadline = {
            let controller = controller.clone();
            rt::set_timeout(self.timeouts.storage_timeout_ms, move || {
                controller.abort(Error::dom_abort())
            })
        };
        let forward = {
            let controller = controller.clone();
            cancelled.on_abort(Rc::new(move |_| controller.abort(Error::dom_abort())))
        };
        let (raced, resolver) = Promise::<T>::pending();
        {
            let (resolver, cancelled) = (resolver.clone(), cancelled.clone());
            controller.on_abort(Rc::new(move |_| {
                resolver.reject(if cancelled.aborted() {
                    Error::abort(cancelled.reason_value())
                } else {
                    unavailable("storage-timeout")
                })
            }));
        }
        self.inside.set(true);
        let result = action(controller);
        self.inside.set(false);
        result.on_settle(move |result| resolver.settle(result.clone()));
        let (binding, cancelled) = (self.clone(), cancelled.clone());
        Promise::spawn(async move {
            let outcome = raced.await;
            binding.inside.set(false);
            rt::clear_timer(deadline);
            cancelled.remove(forward);
            outcome.map_err(|error| {
                if is_engine_or_abort(&error) { error } else { unavailable("storage-unavailable") }
            })
        })
    }

    /// `abandon()`: a failed restore keeps its document inaccessible until
    /// its handle closes (`DocNotOpen` "sync: restore failed").
    pub fn abandon(&self) {
        *self.stopped.borrow_mut() = Some(Error::engine("DocNotOpen", "sync: restore failed"));
        self.release(RecoveryState::Closed);
    }

    /// `release(phase)`: give the slot back. A throwing `release` becomes
    /// `storage-release-failed`, reported at close: a broken adapter must
    /// not strand the queue or hide a committed change of base.
    pub fn release(&self, phase: RecoveryState) {
        self.begin_close();
        self.phase.set(phase);
        let session = self.session.borrow_mut().take();
        self.writer.borrow_mut().take();
        if let Some(session) = session
            && session.release().is_err()
        {
            *self.release_error.borrow_mut() = Some(unavailable("storage-release-failed"));
        }
    }

    /// `close()`: wait for a retry already running, then release the slot.
    /// Rejects with the writer's failure or the release's.
    pub fn close(self: &Rc<Self>) -> Promise<()> {
        let binding = self.clone();
        Promise::spawn(async move {
            let retrying = binding.retrying.borrow().clone();
            if let Some(retrying) = retrying {
                let _ = retrying.await;
            }
            let error = binding.writer.borrow().as_ref().and_then(|writer| writer.failure());
            binding.release(RecoveryState::Closed);
            match error.or_else(|| binding.release_error.borrow().clone()) {
                Some(error) => Err(error),
                None => Ok(()),
            }
        })
    }
}

/// What a recovery copy needs from its document (`recoveryFor(copy)`).
pub trait RecoveryCopy {
    /// Whether the document is open and its handle may download.
    fn allowed(&self) -> bool;
    /// `downloadBuffer(…, 'incremental', true)`: the local PDF, unsaved
    /// fields and possibly unconfirmed edits included.
    fn download(&self) -> Promise<Vec<u8>>;
}

/// `SyncRecovery`: one per document, shared by every view of it.
#[derive(Clone)]
pub struct SyncRecovery {
    binding: Rc<StorageBinding>,
    copy: Rc<dyn RecoveryCopy>,
}

impl SyncRecovery {
    pub(crate) fn new(binding: Rc<StorageBinding>, copy: Rc<dyn RecoveryCopy>) -> SyncRecovery {
        SyncRecovery { binding, copy }
    }

    /// `state`.
    pub fn state(&self) -> RecoveryState {
        self.binding.state()
    }

    /// `canRetry`.
    pub fn can_retry(&self) -> bool {
        self.binding.can_retry()
    }

    /// `canDownloadCopy`: the binding allows a copy and this handle may
    /// download.
    pub fn can_download_copy(&self) -> bool {
        self.binding.can_download_copy() && self.copy.allowed()
    }

    /// `downloadCopy()`: the local PDF, as a separate file. It neither
    /// retries storage nor publishes the rejected operation.
    pub fn download_copy(&self) -> Promise<Vec<u8>> {
        self.copy.download()
    }

    /// `onFailure(handler)`.
    pub fn on_failure(&self, handler: Rc<dyn Fn(FailureOutcome)>) -> Unsubscribe {
        self.binding.on_failure(handler)
    }

    /// `retry()`.
    pub fn retry(&self) -> Promise<()> {
        self.binding.retry()
    }

    /// Whether `other` is the same document's recovery.
    pub fn same(&self, other: &SyncRecovery) -> bool {
        Rc::ptr_eq(&self.binding, &other.binding)
    }
}
