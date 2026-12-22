//! The storage a native app supplies (`SyncStorage`,
//! `packages/engine/core/src/sync/storage.ts`) as foreign traits, and their
//! adapter to the kernel-thread traits the binding calls
//! ([`super::StorageBackend`], [`super::StorageSession`]).
//!
//! Each storage call is a method that returns at once and answers through a
//! completion object from any thread, as `DocumentFetcher` does. Whatever
//! the host does with a completion, no committed edit is published without
//! a stored answer:
//!
//! - the first answer wins; later ones do nothing (a second reservation
//!   offered after the first answer is released at once);
//! - a completion dropped unanswered fails the call;
//! - a method that throws fails the call;
//! - a host that never answers runs into the storage deadline;
//! - an answer that does not decode (an out-of-range `SyncCommitOutcome`
//!   from a foreign enum) never reaches the completion, so the call ends as
//!   a dropped or unanswered one.
//!
//! A failed or unanswered load or claim fails the open
//! (`storage-unavailable`, `storage-timeout`). A failed or unanswered
//! commit of an edit says nothing about which generation is durable: the
//! writer stops with outcome `unknown` and the document needs recovery
//! (`CheckpointWriter.persist`), exactly as upstream treats a commit whose
//! answer is none of `'stored' | 'stale' | 'aborted'`.
//!
//! Ordered maps cross as lists, in their order, and rows as the engine's
//! JSON text (`SyncRecord.json`).

use std::fmt;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use epdf_engine::sync as engine_sync;
use epdf_ffi::{ForeignSettle, HostError, HostFailure, KernelPost};
use epdf_kernel::signal::AbortSignal;
use epdf_kernel::{Error, Promise};
use serde_json::Value;

use super::{StorageBackend, StorageDecision, StorageSession, StorageTimeouts};
use crate::sync::{SyncBase, SyncRecord};

/// Who a storage slot belongs to (`SyncCheckpointScope`): one exact file and
/// saved layer, for one user.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct SyncCheckpointScope {
    /// The file as opened, with its saved layer when it has one.
    pub base: SyncBase,
    /// The user the document was opened for (`identity.userId`).
    pub user_id: String,
}

/// How a document uses its storage (`SyncStorage`'s optional members). Each
/// deadline is a whole number of milliseconds from 1 to 2,147,483,647, else
/// the open fails with `invalid-input` before any slot is acquired.
#[derive(Clone, Debug, Default, PartialEq, Eq, uniffi::Record)]
pub struct SyncStorageOptions {
    /// Refuse an absent slot (`missing-checkpoint`) when the app knows a generation should exist
    /// (`requireExisting`).
    #[uniffi(default = false)]
    pub require_existing: bool,
    /// The deadline of each storage call, each retry included (`storageTimeoutMs`). Absent for
    /// 30 seconds.
    #[uniffi(default = None)]
    pub storage_timeout_ms: Option<u32>,
    /// The deadline of each worker write, unlock check, restore or recovery copy
    /// (`workerTimeoutMs`). Absent for 120 seconds.
    #[uniffi(default = None)]
    pub worker_timeout_ms: Option<u32>,
    /// How long a failed write waits for `syncRecoveryRetry` after the failure listeners heard of
    /// it (`retryDecisionTimeoutMs`). Absent for 5 minutes.
    #[uniffi(default = None)]
    pub retry_decision_timeout_ms: Option<u32>,
}

/// One row of an effective or kept-aside table, by its key: the record, or absent to remove the
/// row.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct SyncCheckpointEntry {
    /// The row's key, in the engine's text form of a `SyncKey`.
    pub key: String,
    /// The row, or absent to remove it.
    pub record: Option<SyncRecord>,
}

/// A local change waiting for its server answer, and its place in the queue
/// (`StoredSyncSubmission`).
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct StoredSyncSubmission {
    /// Its place in the queue. It survives removals and retries.
    pub position: u64,
    /// The id the server's answer names.
    pub submission_id: String,
    /// The change as storage keeps it: the engine's JSON, with the ids of its resources in place
    /// of their bytes. Store it as it is.
    pub change_json: String,
}

/// One entry of the waiting submissions, by submission id: the submission, or absent to remove
/// it.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct SyncStoredSubmissionEntry {
    /// The submission id.
    pub key: String,
    /// The submission, or absent to remove it.
    pub submission: Option<StoredSyncSubmission>,
}

/// Bytes a stored row names, by their id (`sha256-…`).
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct SyncResource {
    /// The id the rows name.
    pub id: String,
    /// The bytes.
    pub bytes: Vec<u8>,
}

/// What one committed write changed (`SyncCheckpointChanges`). Apply each list in order, all of
/// it or none.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct SyncCheckpointChanges {
    /// Rows the document shows.
    pub effective: Vec<SyncCheckpointEntry>,
    /// Confirmed rows kept aside while a local edit of the same key waits.
    pub kept_aside: Vec<SyncCheckpointEntry>,
    /// Waiting submissions.
    pub pending: Vec<SyncStoredSubmissionEntry>,
    /// Bytes to add.
    pub resources: Vec<SyncResource>,
    /// Ids of bytes no row names any more.
    pub released: Vec<String>,
}

/// One complete generation, as `load` answers it (`SyncCheckpoint`). Keep each list in the order
/// it was written.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct SyncCheckpoint {
    /// `embedpdf/sync-checkpoint`.
    pub format: String,
    /// The version of the batches that wrote it (`SyncStorageBatch.version`).
    pub version: u32,
    /// The file it belongs to.
    pub base: SyncBase,
    /// The user it belongs to.
    pub user_id: String,
    /// The generation installed last.
    pub generation: String,
    /// Rows the document shows, in insertion order.
    pub effective: Vec<SyncRecord>,
    /// Confirmed rows kept aside, in insertion order.
    pub kept_aside: Vec<SyncRecord>,
    /// Waiting submissions, in insertion order.
    pub pending: Vec<StoredSyncSubmission>,
    /// The bytes the rows and submissions name.
    pub resources: Vec<SyncResource>,
}

/// One atomic publication (`SyncStorageBatch`). Without `changes` it claims the slot for a new
/// `owner`; with them it updates the slot `owner` holds.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct SyncStorageBatch {
    /// The checkpoint version. A slot written with another version is `Stale`.
    pub version: u32,
    /// The writer the slot belongs to after this batch.
    pub owner: String,
    /// The generation this batch installs.
    pub generation: String,
    /// The generation the slot must hold now; absent for an absent slot.
    pub expected: Option<String>,
    /// What changed, or absent for a claim.
    pub changes: Option<SyncCheckpointChanges>,
}

/// What a commit did (`'stored' | 'stale' | 'aborted'`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum SyncCommitOutcome {
    /// The generation is installed, by this attempt or an earlier one.
    Stored,
    /// Another generation, owner or version holds the slot.
    Stale,
    /// This attempt definitely installed nothing.
    Aborted,
}

impl From<SyncCommitOutcome> for StorageDecision {
    fn from(outcome: SyncCommitOutcome) -> Self {
        match outcome {
            SyncCommitOutcome::Stored => StorageDecision::Stored,
            SyncCommitOutcome::Stale => StorageDecision::Stale,
            SyncCommitOutcome::Aborted => StorageDecision::Aborted,
        }
    }
}

/// An app's store for server-ordered documents (`SyncStorage`). Its methods are called on the
/// viewer's own thread: return at once and answer through the completion from any thread.
#[uniffi::export(with_foreign)]
pub trait SyncStorage: Send + Sync {
    /// Reserve the slot of `scope` for one writer: answer `acquired`, or `busy` when another
    /// editor holds it. Never take a slot away from a live writer. Return what cancels the
    /// request; after a cancel, any answer may still come.
    fn acquire(
        &self,
        scope: SyncCheckpointScope,
        completion: Arc<SyncStorageAcquireCompletion>,
    ) -> Result<Arc<dyn SyncStorageCancellation>, HostError>;
}

/// An exclusive reservation for one writer on one exact file and layer (`SyncStorageSession`).
#[uniffi::export(with_foreign)]
pub trait SyncStorageSession: Send + Sync {
    /// Answer one consistent generation, or none only for an absent slot. Leave the slot
    /// untouched.
    fn load(
        &self,
        completion: Arc<SyncStorageLoadCompletion>,
    ) -> Result<Arc<dyn SyncStorageCancellation>, HostError>;

    /// Compare `batch.version` and `batch.expected` with the slot atomically. A batch without
    /// changes claims the slot; for one with changes check the owner too. A retry of an installed
    /// generation is `Stored`. `Aborted` means this attempt definitely installed nothing. Refuse
    /// late calls after `release`. Keep each list's order and apply the resources with the rows,
    /// all or none.
    fn commit(
        &self,
        batch: SyncStorageBatch,
        completion: Arc<SyncStorageCommitCompletion>,
    ) -> Result<Arc<dyn SyncStorageCancellation>, HostError>;

    /// Give the reservation back, at once, including after a failed or cancelled open. A throw is
    /// reported when the document closes (`storage-release-failed`).
    fn release(&self) -> Result<(), HostError>;
}

/// Cancels one storage call. Don't block; the call's answer may still come and is then ignored,
/// except a reservation, which is released.
#[uniffi::export(with_foreign)]
pub trait SyncStorageCancellation: Send + Sync {
    /// Stop the call.
    fn cancel(&self);
}

/// The answer to `acquire`. The first answer wins.
#[derive(uniffi::Object)]
pub struct SyncStorageAcquireCompletion {
    settle: ForeignSettle<Option<Rc<dyn StorageSession>>>,
    answered: AtomicBool,
    post: KernelPost,
}

#[uniffi::export]
impl SyncStorageAcquireCompletion {
    /// The slot is reserved for this writer. A reservation that comes after the call was
    /// answered, cancelled or timed out is released at once.
    pub fn acquired(&self, session: Arc<dyn SyncStorageSession>) {
        let post = self.post.clone();
        let reserved = session.clone();
        let made = move || {
            let session = ForeignSession { foreign: reserved, post };
            Ok(Some(Rc::new(session) as Rc<dyn StorageSession>))
        };
        if !self.answer(made) {
            let _ = session.release();
        }
    }

    /// Another editor holds the slot (`storage-busy`).
    pub fn busy(&self) {
        self.answer(|| Ok(None));
    }

    /// The reservation failed: the open fails with `storage-unavailable`.
    pub fn fail_with(&self, failure: HostFailure) {
        self.answer(move || Err(failure.into_error("sync")));
    }
}

impl SyncStorageAcquireCompletion {
    /// Answer once: whether this was the answer.
    fn answer(
        &self,
        make: impl FnOnce() -> Result<Option<Rc<dyn StorageSession>>, Error> + Send + 'static,
    ) -> bool {
        if self.answered.swap(true, Ordering::SeqCst) {
            return false;
        }
        self.settle.settle(make);
        true
    }
}

/// The answer to `load`. The first answer wins.
#[derive(uniffi::Object)]
pub struct SyncStorageLoadCompletion {
    settle: ForeignSettle<Option<engine_sync::SyncCheckpoint>>,
}

#[uniffi::export]
impl SyncStorageLoadCompletion {
    /// The slot's generation, or absent for an absent slot.
    pub fn loaded(&self, checkpoint: Option<SyncCheckpoint>) {
        self.settle.settle(move || Ok(checkpoint.map(engine_checkpoint)));
    }

    /// The read failed: the open fails with `storage-unavailable`.
    pub fn fail_with(&self, failure: HostFailure) {
        self.settle.fail(failure, "sync");
    }
}

/// The answer to `commit`. The first answer wins.
#[derive(uniffi::Object)]
pub struct SyncStorageCommitCompletion {
    settle: ForeignSettle<StorageDecision>,
}

#[uniffi::export]
impl SyncStorageCommitCompletion {
    /// What the commit did.
    pub fn committed(&self, outcome: SyncCommitOutcome) {
        self.settle.settle(move || Ok(outcome.into()));
    }

    /// The commit failed without a decision: for an edit, either generation may be durable, and
    /// the document needs recovery (outcome `unknown`).
    pub fn fail_with(&self, failure: HostFailure) {
        self.settle.fail(failure, "sync");
    }
}

/// A storage and its options, as an open takes them (`OpenInput.syncStorage`).
#[derive(uniffi::Object)]
pub struct SyncStorageConfig {
    storage: Arc<dyn SyncStorage>,
    options: SyncStorageOptions,
}

#[uniffi::export]
impl SyncStorageConfig {
    /// `storage` with `options`. Its deadlines are checked when a document opens with it.
    #[uniffi::constructor]
    pub fn new(storage: Arc<dyn SyncStorage>, options: SyncStorageOptions) -> Arc<Self> {
        Arc::new(SyncStorageConfig { storage, options })
    }
}

impl fmt::Debug for SyncStorageConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SyncStorageConfig").field("options", &self.options).finish_non_exhaustive()
    }
}

impl SyncStorageConfig {
    /// The storage on the kernel thread, as an open's `syncStorage` names it.
    pub(crate) fn backend(&self, post: KernelPost) -> Rc<dyn StorageBackend> {
        Rc::new(ForeignStorage {
            foreign: self.storage.clone(),
            options: self.options.clone(),
            post,
        })
    }
}

/// What a completion does when its call is cancelled or never started.
trait Completion: Send + Sync + 'static {
    /// Fail the call with `error`, unless it was answered.
    fn fail_now(&self, error: Error);
}

impl Completion for SyncStorageAcquireCompletion {
    fn fail_now(&self, error: Error) {
        self.answer(move || Err(error));
    }
}

impl Completion for SyncStorageLoadCompletion {
    fn fail_now(&self, error: Error) {
        self.settle.settle(move || Err(error));
    }
}

impl Completion for SyncStorageCommitCompletion {
    fn fail_now(&self, error: Error) {
        self.settle.settle(move || Err(error));
    }
}

/// The call's promise once the foreign method returned `called`: a throw
/// fails it, and `signal` cancels it, as `NativeFetch` does. The completion
/// is held weakly, so one the host drops still rejects.
fn started<T: Clone + 'static, C: Completion>(
    promise: Promise<T>,
    signal: AbortSignal,
    completion: &Arc<C>,
    called: Result<Arc<dyn SyncStorageCancellation>, HostError>,
) -> Promise<T> {
    let cancellation = match called {
        Ok(cancellation) => cancellation,
        Err(error) => {
            completion.fail_now(error.into());
            return promise;
        }
    };
    let weak = Arc::downgrade(completion);
    let registration = signal.on_abort(Rc::new(move |reason| {
        cancellation.cancel();
        if let Some(completion) = weak.upgrade() {
            completion.fail_now(reason.clone());
        }
    }));
    promise.on_settle(move |_| signal.remove(registration));
    promise
}

/// [`StorageBackend`] over the app's [`SyncStorage`].
struct ForeignStorage {
    foreign: Arc<dyn SyncStorage>,
    options: SyncStorageOptions,
    post: KernelPost,
}

impl StorageBackend for ForeignStorage {
    fn acquire(
        &self,
        scope: engine_sync::SyncCheckpointScope,
        signal: AbortSignal,
    ) -> Promise<Option<Rc<dyn StorageSession>>> {
        if let Some(reason) = signal.reason() {
            return Promise::rejected(reason);
        }
        let (promise, resolver) = Promise::pending();
        let completion = Arc::new(SyncStorageAcquireCompletion {
            settle: ForeignSettle::new(
                resolver,
                self.post.clone(),
                "a SyncStorage acquire completion",
            ),
            answered: AtomicBool::new(false),
            post: self.post.clone(),
        });
        let scope = SyncCheckpointScope { base: base_out(&scope.base), user_id: scope.user_id };
        let called = self.foreign.acquire(scope, completion.clone());
        started(promise, signal, &completion, called)
    }

    fn require_existing(&self) -> bool {
        self.options.require_existing
    }

    fn timeouts(&self) -> StorageTimeouts {
        let or = |ms: Option<u32>, default: f64| ms.map_or(default, f64::from);
        let defaults = StorageTimeouts::default();
        StorageTimeouts {
            storage_timeout_ms: or(self.options.storage_timeout_ms, defaults.storage_timeout_ms),
            worker_timeout_ms: or(self.options.worker_timeout_ms, defaults.worker_timeout_ms),
            retry_decision_timeout_ms: or(
                self.options.retry_decision_timeout_ms,
                defaults.retry_decision_timeout_ms,
            ),
        }
    }
}

/// [`StorageSession`] over the app's [`SyncStorageSession`].
struct ForeignSession {
    foreign: Arc<dyn SyncStorageSession>,
    post: KernelPost,
}

impl StorageSession for ForeignSession {
    fn load(&self, signal: AbortSignal) -> Promise<Option<engine_sync::SyncCheckpoint>> {
        if let Some(reason) = signal.reason() {
            return Promise::rejected(reason);
        }
        let (promise, resolver) = Promise::pending();
        let completion = Arc::new(SyncStorageLoadCompletion {
            settle: ForeignSettle::new(
                resolver,
                self.post.clone(),
                "a SyncStorage load completion",
            ),
        });
        let called = self.foreign.load(completion.clone());
        started(promise, signal, &completion, called)
    }

    fn commit(
        &self,
        batch: engine_sync::SyncStorageBatch,
        signal: AbortSignal,
    ) -> Promise<StorageDecision> {
        if let Some(reason) = signal.reason() {
            return Promise::rejected(reason);
        }
        let (promise, resolver) = Promise::pending();
        let completion = Arc::new(SyncStorageCommitCompletion {
            settle: ForeignSettle::new(
                resolver,
                self.post.clone(),
                "a SyncStorage commit completion",
            ),
        });
        let called = self.foreign.commit(batch_out(batch), completion.clone());
        started(promise, signal, &completion, called)
    }

    fn release(&self) -> Result<(), Error> {
        self.foreign.release().map_err(Error::from)
    }
}

fn base_out(base: &engine_sync::SyncBase) -> SyncBase {
    SyncBase {
        sha256: base.sha256.clone(),
        size_bytes: base.size_bytes,
        layer_sha256: base.layer_sha256.clone(),
    }
}

fn base_in(base: SyncBase) -> engine_sync::SyncBase {
    engine_sync::SyncBase {
        sha256: base.sha256,
        size_bytes: base.size_bytes,
        layer_sha256: base.layer_sha256,
    }
}

/// JSON text as a value. Text that is not JSON stays text, for the
/// worker's checkpoint reader to refuse (`invalid-checkpoint`).
fn json_in(text: String) -> Value {
    serde_json::from_str(&text).unwrap_or(Value::String(text))
}

fn record_in(record: SyncRecord) -> engine_sync::SyncRecord {
    engine_sync::SyncRecord::from_value(json_in(record.json))
}

fn stored_out(stored: engine_sync::StoredSyncSubmission) -> StoredSyncSubmission {
    StoredSyncSubmission {
        position: stored.position,
        submission_id: stored.submission_id,
        change_json: stored.change.to_string(),
    }
}

fn stored_in(stored: StoredSyncSubmission) -> engine_sync::StoredSyncSubmission {
    engine_sync::StoredSyncSubmission {
        position: stored.position,
        submission_id: stored.submission_id,
        change: json_in(stored.change_json),
    }
}

fn resources_out(resources: engine_sync::SyncResources) -> Vec<SyncResource> {
    resources.into_iter().map(|(id, bytes)| SyncResource { id, bytes }).collect()
}

fn rows_out(
    table: impl IntoIterator<Item = (String, Option<engine_sync::SyncRecord>)>,
) -> Vec<SyncCheckpointEntry> {
    table
        .into_iter()
        .map(|(key, row)| SyncCheckpointEntry {
            key,
            record: row.map(|row| crate::sync::record_out(row.as_value())),
        })
        .collect()
}

fn changes_out(changes: engine_sync::SyncCheckpointChanges) -> SyncCheckpointChanges {
    SyncCheckpointChanges {
        effective: rows_out(changes.effective),
        kept_aside: rows_out(changes.kept_aside),
        pending: changes
            .pending
            .into_iter()
            .map(|(key, stored)| SyncStoredSubmissionEntry {
                key,
                submission: stored.map(stored_out),
            })
            .collect(),
        resources: resources_out(changes.resources),
        released: changes.released,
    }
}

fn batch_out(batch: engine_sync::SyncStorageBatch) -> SyncStorageBatch {
    SyncStorageBatch {
        version: batch.version,
        owner: batch.owner,
        generation: batch.generation,
        expected: batch.expected,
        changes: batch.changes.map(changes_out),
    }
}

fn engine_checkpoint(checkpoint: SyncCheckpoint) -> engine_sync::SyncCheckpoint {
    engine_sync::SyncCheckpoint {
        format: checkpoint.format,
        version: checkpoint.version,
        base: base_in(checkpoint.base),
        user_id: checkpoint.user_id,
        generation: checkpoint.generation,
        effective: checkpoint.effective.into_iter().map(record_in).collect(),
        kept_aside: checkpoint.kept_aside.into_iter().map(record_in).collect(),
        pending: checkpoint.pending.into_iter().map(stored_in).collect(),
        resources: checkpoint
            .resources
            .into_iter()
            .map(|resource| (resource.id, resource.bytes))
            .collect(),
    }
}
