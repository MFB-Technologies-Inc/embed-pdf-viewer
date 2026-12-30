//! Server-ordered storage a native app supplies (`OpenDocumentOptions.sync_storage`), through
//! the foreign traits, each answered from a thread of its own as a Swift, Kotlin or .NET host
//! answers. Whatever the host does with a completion (answers twice, drops it, throws, never
//! answers, or answers with a value that does not decode), no edit is reported done without a
//! stored answer.

mod common;

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use common::{NullDelegate, options};
use epdf_ffi::{CancelToken, HostError, ViewerError};
use epdf_viewer_host::sync::{
    SyncFailureListener, SyncFailureOutcome, SyncIdentity, SyncRecoveryState,
};
use epdf_viewer_host::sync_storage::foreign::{
    StoredSyncSubmission, SyncCheckpoint, SyncCheckpointEntry, SyncCheckpointScope,
    SyncCommitOutcome, SyncResource, SyncStorage, SyncStorageAcquireCompletion, SyncStorageBatch,
    SyncStorageCancellation, SyncStorageCommitCompletion, SyncStorageConfig,
    SyncStorageLoadCompletion, SyncStorageOptions, SyncStorageSession,
};
use epdf_viewer_host::{OpenDocumentOptions, OpenSync, ViewerConfig, ViewerHost};
use futures::executor::block_on;
use serde_json::json;

/// How the host answers one kind of call.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Mode {
    /// Answers from another thread.
    Answer,
    /// Answers twice from another thread: the answer, then a contradicting one.
    Twice,
    /// Drops the completion on another thread without answering.
    Drop,
    /// The method throws.
    Throw,
    /// Keeps the completion and never answers.
    Hold,
    /// Answers once the call is cancelled, from another thread.
    AfterCancel,
    /// Commit only: answers through the C ABI with a `SyncCommitOutcome` that does not exist,
    /// as a foreign enum out of range would, then drops the completion.
    Garbage,
    /// Commit only: answers `Stored` through the same C ABI path as `Garbage`, with a valid
    /// discriminant.
    AbiStored,
    /// Acquire only: answers `busy`.
    Busy,
    /// Commit only: answers `Aborted`.
    Aborted,
}

/// One row table of the slot, in insertion order (`ReadonlyMap`).
#[derive(Clone)]
struct Ordered<T>(Vec<(String, T)>);

impl<T> Default for Ordered<T> {
    fn default() -> Self {
        Ordered(Vec::new())
    }
}

impl<T: Clone> Ordered<T> {
    fn apply(&mut self, key: String, value: Option<T>) {
        match (self.0.iter().position(|(k, _)| *k == key), value) {
            (Some(at), Some(value)) => self.0[at].1 = value,
            (None, Some(value)) => self.0.push((key, value)),
            (Some(at), None) => {
                self.0.remove(at);
            }
            (None, None) => {}
        }
    }

    fn values(&self) -> Vec<T> {
        self.0.iter().map(|(_, value)| value.clone()).collect()
    }
}

/// The slot, as a host would keep it.
#[derive(Clone, Default)]
struct Slot {
    version: u32,
    owner: String,
    generation: String,
    effective: Ordered<epdf_viewer_host::sync::SyncRecord>,
    kept_aside: Ordered<epdf_viewer_host::sync::SyncRecord>,
    pending: Ordered<StoredSyncSubmission>,
    resources: Ordered<Vec<u8>>,
}

/// What the host saw and holds.
#[derive(Default)]
struct Shared {
    slot: Option<Slot>,
    scope: Option<SyncCheckpointScope>,
    /// The reservation that holds the slot, and the last one handed out.
    holder: Option<u64>,
    reservations: u64,
    acquire: Option<Mode>,
    load: Option<Mode>,
    commit: Option<Mode>,
    acquires: usize,
    releases: usize,
    commits: Vec<SyncStorageBatch>,
    kept: Vec<Arc<SyncStorageCommitCompletion>>,
    garbage: Vec<i8>,
}

/// A host storage whose calls are answered from other threads.
#[derive(Clone, Default)]
struct ThreadStorage(Arc<Mutex<Shared>>);

impl ThreadStorage {
    fn with<T>(&self, f: impl FnOnce(&mut Shared) -> T) -> T {
        f(&mut self.0.lock().unwrap())
    }

    fn config(&self, options: SyncStorageOptions) -> Arc<SyncStorageConfig> {
        SyncStorageConfig::new(Arc::new(self.clone()), options)
    }

    fn releases(&self) -> usize {
        self.with(|s| s.releases)
    }

    /// `commit`: compare version, expected generation and owner, then apply in order. A late
    /// call of a released reservation is fenced.
    fn store(&self, reservation: u64, batch: &SyncStorageBatch) -> SyncCommitOutcome {
        self.with(|s| {
            if s.holder != Some(reservation) {
                return SyncCommitOutcome::Stale;
            }
            if let Some(slot) = &s.slot {
                if slot.version != batch.version {
                    return SyncCommitOutcome::Stale;
                }
                if slot.generation == batch.generation && slot.owner == batch.owner {
                    return SyncCommitOutcome::Stored;
                }
            }
            if s.slot.as_ref().map(|slot| slot.generation.clone()) != batch.expected {
                return SyncCommitOutcome::Stale;
            }
            let Some(changes) = &batch.changes else {
                let mut slot = s.slot.clone().unwrap_or_default();
                slot.version = batch.version;
                slot.owner = batch.owner.clone();
                slot.generation = batch.generation.clone();
                s.slot = Some(slot);
                return SyncCommitOutcome::Stored;
            };
            let slot = s.slot.as_mut().expect("an update of a claimed slot");
            if slot.owner != batch.owner {
                return SyncCommitOutcome::Stale;
            }
            for SyncCheckpointEntry { key, record } in &changes.effective {
                slot.effective.apply(key.clone(), record.clone());
            }
            for SyncCheckpointEntry { key, record } in &changes.kept_aside {
                slot.kept_aside.apply(key.clone(), record.clone());
            }
            for entry in &changes.pending {
                slot.pending.apply(entry.key.clone(), entry.submission.clone());
            }
            for SyncResource { id, bytes } in &changes.resources {
                slot.resources.apply(id.clone(), Some(bytes.clone()));
            }
            for id in &changes.released {
                slot.resources.apply(id.clone(), None);
            }
            slot.generation = batch.generation.clone();
            SyncCommitOutcome::Stored
        })
    }

    fn checkpoint(&self) -> Option<SyncCheckpoint> {
        self.with(|s| {
            let (slot, scope) = (s.slot.clone()?, s.scope.clone()?);
            Some(SyncCheckpoint {
                format: "embedpdf/sync-checkpoint".into(),
                version: slot.version,
                base: scope.base,
                user_id: scope.user_id,
                generation: slot.generation,
                effective: slot.effective.values(),
                kept_aside: slot.kept_aside.values(),
                pending: slot.pending.values(),
                resources: slot
                    .resources
                    .0
                    .into_iter()
                    .map(|(id, bytes)| SyncResource { id, bytes })
                    .collect(),
            })
        })
    }
}

/// Records each cancel, and may run an answer when it comes.
struct Cancel {
    on_cancel: Mutex<Option<Box<dyn FnOnce() + Send>>>,
    cancels: Arc<AtomicUsize>,
}

impl Cancel {
    fn new(on_cancel: Option<Box<dyn FnOnce() + Send>>) -> Arc<Cancel> {
        Arc::new(Cancel { on_cancel: Mutex::new(on_cancel), cancels: Default::default() })
    }
}

impl SyncStorageCancellation for Cancel {
    fn cancel(&self) {
        self.cancels.fetch_add(1, Ordering::SeqCst);
        if let Some(answer) = self.on_cancel.lock().unwrap().take() {
            thread::spawn(answer);
        }
    }
}

fn thrown() -> HostError {
    HostError::Failed { detail: "the disk went away".into() }
}

/// The reservation `ThreadStorage` hands out.
struct Session {
    storage: ThreadStorage,
    reservation: u64,
}

impl SyncStorageSession for Session {
    fn load(
        &self,
        completion: Arc<SyncStorageLoadCompletion>,
    ) -> Result<Arc<dyn SyncStorageCancellation>, HostError> {
        let checkpoint = self.storage.checkpoint();
        match self.storage.with(|s| s.load).unwrap_or(Mode::Answer) {
            Mode::Throw => return Err(thrown()),
            Mode::Drop => {
                thread::spawn(move || drop(completion));
            }
            _ => {
                thread::spawn(move || completion.loaded(checkpoint));
            }
        }
        Ok(Cancel::new(None))
    }

    fn commit(
        &self,
        batch: SyncStorageBatch,
        completion: Arc<SyncStorageCommitCompletion>,
    ) -> Result<Arc<dyn SyncStorageCancellation>, HostError> {
        // A claim is always answered: these tests break edits.
        let mode = match batch.changes {
            None => Mode::Answer,
            Some(_) => self.storage.with(|s| s.commit).unwrap_or(Mode::Answer),
        };
        self.storage.with(|s| s.commits.push(batch.clone()));
        let (storage, reservation) = (self.storage.clone(), self.reservation);
        match mode {
            Mode::Throw => return Err(thrown()),
            Mode::Answer => {
                thread::spawn(move || completion.committed(storage.store(reservation, &batch)));
            }
            Mode::Twice => {
                thread::spawn(move || {
                    completion.committed(storage.store(reservation, &batch));
                    completion.committed(SyncCommitOutcome::Stale);
                    completion.committed(SyncCommitOutcome::Aborted);
                });
            }
            Mode::Aborted => {
                thread::spawn(move || completion.committed(SyncCommitOutcome::Aborted));
            }
            Mode::Drop => {
                thread::spawn(move || drop(completion));
            }
            Mode::Hold => self.storage.with(|s| s.kept.push(completion)),
            Mode::Garbage => {
                thread::spawn(move || {
                    let code = commit_outcome_out_of_range(&completion);
                    storage.with(|s| s.garbage.push(code));
                    drop(completion);
                });
            }
            Mode::AbiStored => {
                thread::spawn(move || {
                    let decided = storage.store(reservation, &batch);
                    assert_eq!(decided, SyncCommitOutcome::Stored);
                    let code = commit_outcome_through_the_abi(&completion, 1);
                    storage.with(|s| s.garbage.push(code));
                });
            }
            Mode::AfterCancel | Mode::Busy => unreachable!("not a commit mode"),
        }
        Ok(Cancel::new(None))
    }

    fn release(&self) -> Result<(), HostError> {
        self.storage.with(|s| {
            s.releases += 1;
            if s.holder == Some(self.reservation) {
                s.holder = None;
            }
        });
        Ok(())
    }
}

impl SyncStorage for ThreadStorage {
    fn acquire(
        &self,
        scope: SyncCheckpointScope,
        completion: Arc<SyncStorageAcquireCompletion>,
    ) -> Result<Arc<dyn SyncStorageCancellation>, HostError> {
        let mode = self.with(|s| {
            s.acquires += 1;
            s.scope = Some(scope);
            s.acquire.unwrap_or(Mode::Answer)
        });
        let storage = self.clone();
        let reserve = move |completion: Arc<SyncStorageAcquireCompletion>| {
            let reservation = storage.with(|s| {
                s.reservations += 1;
                s.holder.get_or_insert(s.reservations);
                s.reservations
            });
            completion.acquired(Arc::new(Session { storage: storage.clone(), reservation }));
        };
        match mode {
            Mode::Throw => Err(thrown()),
            Mode::AfterCancel => {
                let answer: Box<dyn FnOnce() + Send> = Box::new(move || reserve(completion));
                Ok(Cancel::new(Some(answer)))
            }
            Mode::Twice => {
                thread::spawn(move || {
                    reserve(completion.clone());
                    reserve(completion);
                });
                Ok(Cancel::new(None))
            }
            Mode::Drop => {
                thread::spawn(move || drop(completion));
                Ok(Cancel::new(None))
            }
            Mode::Busy => {
                thread::spawn(move || completion.busy());
                Ok(Cancel::new(None))
            }
            _ => {
                thread::spawn(move || reserve(completion));
                Ok(Cancel::new(None))
            }
        }
    }
}

unsafe extern "C" {
    /// The scaffolding a foreign `committed(outcome)` call goes through.
    fn uniffi_epdf_viewer_host_fn_method_syncstoragecommitcompletion_committed(
        completion: u64,
        outcome: uniffi::RustBuffer,
        status: &mut uniffi::RustCallStatus,
    );
}

/// `committed(outcome)` with an outcome no `SyncCommitOutcome` has, as a foreign enum out of
/// range lowers it (variant 9 of 3). Answers the call status code: the call is refused before it
/// reaches the completion.
fn commit_outcome_out_of_range(completion: &Arc<SyncStorageCommitCompletion>) -> i8 {
    commit_outcome_through_the_abi(completion, 9)
}

/// `committed(outcome)` through the C ABI as a foreign binding calls it: the completion's handle
/// (a strong reference the call consumes) and the outcome lowered as UniFFI lowers an enum, its
/// 1-based variant as a big-endian `i32`. Answers the call status code.
fn commit_outcome_through_the_abi(
    completion: &Arc<SyncStorageCommitCompletion>,
    variant: i32,
) -> i8 {
    let handle = Arc::into_raw(completion.clone()) as u64;
    let outcome = uniffi::RustBuffer::from_vec(variant.to_be_bytes().to_vec());
    let mut status = uniffi::RustCallStatus::default();
    unsafe {
        uniffi_epdf_viewer_host_fn_method_syncstoragecommitcompletion_committed(
            handle,
            outcome,
            &mut status,
        );
    }
    status.code as i8
}

fn host() -> Arc<ViewerHost> {
    let config = ViewerConfig {
        identity: Some(SyncIdentity {
            user_id: "reviewer".into(),
            display_name: None,
            group_id: None,
            groups: Vec::new(),
        }),
        interaction: true,
        annotation: Some(String::new()),
        ..Default::default()
    };
    let host = ViewerHost::new(config, Arc::new(NullDelegate)).unwrap();
    block_on(host.start()).unwrap();
    host
}

fn quick() -> SyncStorageOptions {
    SyncStorageOptions { storage_timeout_ms: Some(200), ..Default::default() }
}

fn open(
    host: &ViewerHost,
    storage: &ThreadStorage,
    options_: SyncStorageOptions,
) -> Result<String, ViewerError> {
    let bytes = test_support::fixture(test_support::REPORT);
    let options = OpenDocumentOptions {
        sync: Some(OpenSync::Server),
        sync_storage: Some(storage.config(options_)),
        ..options()
    };
    block_on(host.open_document(bytes, options)).map(|info| info.id)
}

fn code(error: ViewerError) -> Option<String> {
    match error {
        ViewerError::Kernel { code, detail, .. } => {
            eprintln!("refused: {code:?} {detail}");
            code
        }
        ViewerError::Closed => None,
    }
}

/// A square on the first page of `doc`.
fn draw(host: &ViewerHost, doc: &str) -> Result<epdf_ffi::AnnotationRef, ViewerError> {
    let annotation = block_on(host.annotation(doc.to_owned())).unwrap();
    let page = block_on(host.pages(doc.to_owned())).unwrap()[0].page;
    block_on(annotation.create(
        page,
        json!({"subtype":"square","box":{"x":30,"y":60,"width":40,"height":20}}).to_string(),
        None,
        None,
        None,
        CancelToken::new(),
    ))
}

fn state(host: &ViewerHost, doc: &str) -> SyncRecoveryState {
    block_on(host.sync_recovery(doc.to_owned())).unwrap().expect("a recovery").state
}

/// Wait up to a few seconds for `done`, polling.
fn until(done: impl Fn() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < Duration::from_secs(10), "timed out");
        thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn an_edit_is_stored_from_another_thread_and_restored_when_the_document_opens_again() {
    let host = host();
    let storage = ThreadStorage::default();
    let doc = open(&host, &storage, SyncStorageOptions::default()).unwrap();
    assert_eq!(state(&host, &doc), SyncRecoveryState::Active);
    let scope = storage.with(|s| s.scope.clone()).unwrap();
    assert_eq!(scope.user_id, "reviewer");
    assert_eq!(scope.base.sha256.len(), 64);

    draw(&host, &doc).unwrap();
    let commits = storage.with(|s| s.commits.clone());
    assert_eq!(commits.len(), 2, "the claim, then the edit");
    assert!(commits[0].changes.is_none() && commits[0].expected.is_none());
    assert_eq!(commits[0].version, 1);
    let edit = &commits[1];
    assert_eq!(edit.owner, commits[0].owner);
    assert_eq!(edit.expected.as_ref(), Some(&commits[0].generation));
    let changes = edit.changes.as_ref().expect("the edit's changes");
    assert_eq!(changes.effective.len(), 1);
    let row = changes.effective[0].record.as_ref().expect("a row");
    assert!(!row.deleted && row.key.is_some());
    assert!(row.json.contains("\"square\""), "{}", row.json);
    assert_eq!(changes.pending.len(), 1);
    let waiting = changes.pending[0].submission.as_ref().expect("a submission");
    assert_eq!(changes.pending[0].key, waiting.submission_id);
    let change: serde_json::Value = serde_json::from_str(&waiting.change_json).unwrap();
    assert_eq!(change["records"].as_array().map(Vec::len), Some(1));
    assert_eq!(change["resources"], json!([]), "the ids of its bytes, of which it has none");

    block_on(host.close_document(doc.clone())).unwrap();
    assert_eq!(storage.releases(), 1);

    let again = open(&host, &storage, SyncStorageOptions::default()).unwrap();
    let pending = block_on(host.sync_pending(again.clone(), CancelToken::new())).unwrap();
    assert_eq!(pending.len(), 1, "the waiting submission came back");
    assert_eq!(pending[0].submission_id, waiting.submission_id);
    let annotation = block_on(host.annotation(again.clone())).unwrap();
    assert_eq!(block_on(annotation.list(None)).unwrap().len(), 1, "the square came back");
    let reclaimed = storage.with(|s| s.commits[2].clone());
    assert_eq!(reclaimed.expected.as_ref(), Some(&edit.generation), "claims what it loaded");
}

#[test]
fn a_load_completion_dropped_unanswered_fails_the_open_and_releases_the_slot() {
    let host = host();
    let storage = ThreadStorage::default();
    storage.with(|s| s.load = Some(Mode::Drop));
    let refused = open(&host, &storage, quick()).unwrap_err();
    assert_eq!(code(refused).as_deref(), Some("storage-unavailable"));
    until(|| storage.releases() == 1);
    assert_eq!(storage.with(|s| s.commits.len()), 0, "nothing claimed");
}

#[test]
fn an_acquire_completion_dropped_unanswered_fails_the_open() {
    let host = host();
    let storage = ThreadStorage::default();
    storage.with(|s| s.acquire = Some(Mode::Drop));
    let refused = open(&host, &storage, quick()).unwrap_err();
    assert_eq!(code(refused).as_deref(), Some("storage-unavailable"));
}

#[test]
fn a_throwing_acquire_or_load_fails_the_open() {
    let host = host();
    let storage = ThreadStorage::default();
    storage.with(|s| s.acquire = Some(Mode::Throw));
    assert_eq!(
        code(open(&host, &storage, quick()).unwrap_err()).as_deref(),
        Some("storage-unavailable")
    );
    storage.with(|s| {
        s.acquire = None;
        s.load = Some(Mode::Throw);
    });
    assert_eq!(
        code(open(&host, &storage, quick()).unwrap_err()).as_deref(),
        Some("storage-unavailable")
    );
    until(|| storage.releases() == 1);
}

#[test]
fn a_reservation_answered_after_the_cancel_loses_and_is_released() {
    let host = host();
    let storage = ThreadStorage::default();
    storage.with(|s| s.acquire = Some(Mode::AfterCancel));
    let refused = open(&host, &storage, quick()).unwrap_err();
    assert_eq!(code(refused).as_deref(), Some("storage-timeout"));
    // The host answers once it hears of the cancel: the late reservation goes straight back.
    until(|| storage.releases() == 1);
    assert_eq!(storage.with(|s| (s.holder, s.commits.len())), (None, 0));
}

#[test]
fn the_first_reservation_wins_and_a_second_one_is_released() {
    let host = host();
    let storage = ThreadStorage::default();
    storage.with(|s| s.acquire = Some(Mode::Twice));
    let doc = open(&host, &storage, quick()).unwrap();
    assert_eq!(state(&host, &doc), SyncRecoveryState::Active);
    until(|| storage.releases() == 1);
    // The first reservation claimed the slot and keeps storing.
    draw(&host, &doc).unwrap();
    assert_eq!(storage.checkpoint().unwrap().effective.len(), 1);
}

#[test]
fn a_commit_answered_twice_keeps_its_first_answer() {
    let host = host();
    let storage = ThreadStorage::default();
    let doc = open(&host, &storage, quick()).unwrap();
    storage.with(|s| s.commit = Some(Mode::Twice));
    draw(&host, &doc).unwrap();
    assert_eq!(state(&host, &doc), SyncRecoveryState::Active);
    // Stored once; the later `stale` and `aborted` changed nothing.
    draw(&host, &doc).unwrap();
    assert_eq!(storage.with(|s| s.commits.len()), 3);
}

/// An edit that fails to store, without a failure listener: its refusal's code.
fn refused_edit(host: &ViewerHost, doc: &str) -> Option<String> {
    code(draw(host, doc).unwrap_err())
}

/// A document that stopped on a commit whose outcome is unknown: the edit was refused, the exact
/// update can be stored again (a `stale` slot could not), and every later call is refused.
fn assert_fenced(host: &ViewerHost, doc: &str, storage: &ThreadStorage) {
    let status = block_on(host.sync_recovery(doc.to_owned())).unwrap().unwrap();
    assert_eq!(status.state, SyncRecoveryState::Reopen);
    assert!(status.can_retry && status.can_download_copy, "{status:?}");
    assert!(storage.checkpoint().unwrap().pending.is_empty(), "nothing reached the slot");
    let later = block_on(host.sync_pending(doc.to_owned(), CancelToken::new())).unwrap_err();
    assert_eq!(code(later).as_deref(), Some("recovery-required"));
}

/// With a failure listener: what it hears when every commit of an edit answers as `mode`, and
/// that a retry once the storage answers again resumes the same edit.
fn outcome_heard(mode: Mode) -> SyncFailureOutcome {
    let host = host();
    let storage = ThreadStorage::default();
    let doc = open(&host, &storage, quick()).unwrap();
    let failures = Arc::new(Failures::default());
    let (told, heard) = mpsc::channel();
    *failures.2.lock().unwrap() = Some(told);
    let _subscription =
        block_on(host.subscribe_sync_failures(doc.clone(), failures.clone())).unwrap();
    storage.with(|s| s.commit = Some(mode));
    let edit = {
        let (host, doc) = (host.clone(), doc.clone());
        thread::spawn(move || draw(&host, &doc))
    };
    heard.recv_timeout(Duration::from_secs(10)).expect("the listener heard of the failure");
    assert_eq!(state(&host, &doc), SyncRecoveryState::Failed, "{mode:?}");
    storage.with(|s| s.commit = None);
    block_on(host.sync_recovery_retry(doc.clone(), CancelToken::new())).unwrap();
    edit.join().unwrap().expect("the same edit resumed once stored");
    assert_eq!(storage.checkpoint().unwrap().pending.len(), 1, "{mode:?}");
    let outcomes = failures.0.lock().unwrap().clone();
    assert_eq!(outcomes.len(), 1, "{mode:?}");
    outcomes[0]
}

#[test]
fn a_commit_answer_that_is_not_a_decision_fences_the_document() {
    let host = host();
    let storage = ThreadStorage::default();
    let doc = open(&host, &storage, quick()).unwrap();
    storage.with(|s| s.commit = Some(Mode::Garbage));
    assert_eq!(refused_edit(&host, &doc).as_deref(), Some("recovery-required"));
    let refusals = storage.with(|s| s.garbage.clone());
    assert_eq!(refusals.len(), 2, "the edit and its automatic retry");
    assert!(refusals.iter().all(|code| *code != 0), "the answer never reached the completion");
    assert_fenced(&host, &doc, &storage);
    assert_eq!(outcome_heard(Mode::Garbage), SyncFailureOutcome::Unknown);
}

#[test]
fn a_valid_outcome_through_the_same_abi_path_is_stored() {
    let host = host();
    let storage = ThreadStorage::default();
    let doc = open(&host, &storage, SyncStorageOptions::default()).unwrap();
    storage.with(|s| s.commit = Some(Mode::AbiStored));
    draw(&host, &doc).unwrap();
    // The host's thread notes the call's status after the call, which may already have let the
    // edit resolve.
    until(|| storage.with(|s| !s.garbage.is_empty()));
    assert_eq!(storage.with(|s| s.garbage.clone()), [0], "the call succeeded");
    assert_eq!(state(&host, &doc), SyncRecoveryState::Active);
    assert_eq!(storage.checkpoint().unwrap().pending.len(), 1);
}

#[test]
fn a_dropped_or_unanswered_commit_needs_recovery_with_an_unknown_outcome() {
    for mode in [Mode::Drop, Mode::Hold] {
        let host = host();
        let storage = ThreadStorage::default();
        let doc = open(&host, &storage, quick()).unwrap();
        storage.with(|s| s.commit = Some(mode));
        assert_eq!(refused_edit(&host, &doc).as_deref(), Some("recovery-required"), "{mode:?}");
        assert_fenced(&host, &doc, &storage);
        // A late answer to a held commit changes nothing.
        for kept in storage.with(|s| std::mem::take(&mut s.kept)) {
            kept.committed(SyncCommitOutcome::Stored);
        }
        assert_eq!(state(&host, &doc), SyncRecoveryState::Reopen, "{mode:?}");
        assert_eq!(outcome_heard(mode), SyncFailureOutcome::Unknown, "{mode:?}");
    }
}

#[test]
fn an_aborted_commit_is_heard_as_aborted() {
    assert_eq!(outcome_heard(Mode::Aborted), SyncFailureOutcome::Aborted);
}

#[test]
fn a_throwing_commit_needs_recovery_and_retry_stores_the_same_update() {
    let host = host();
    let storage = ThreadStorage::default();
    let doc = open(&host, &storage, quick()).unwrap();
    storage.with(|s| s.commit = Some(Mode::Throw));
    assert_eq!(refused_edit(&host, &doc).as_deref(), Some("recovery-required"));
    let status = block_on(host.sync_recovery(doc.clone())).unwrap().unwrap();
    assert_eq!(status.state, SyncRecoveryState::Reopen);
    assert!(status.can_retry && status.can_download_copy, "{status:?}");
    // The document refuses every later call until it is opened again.
    let later = block_on(host.sync_pending(doc.clone(), CancelToken::new())).unwrap_err();
    assert_eq!(code(later).as_deref(), Some("recovery-required"));

    let copy = block_on(host.sync_recovery_download_copy(doc.clone(), CancelToken::new())).unwrap();
    assert!(copy.starts_with(b"%PDF"), "a PDF");

    storage.with(|s| s.commit = None);
    block_on(host.sync_recovery_retry(doc.clone(), CancelToken::new())).unwrap();
    let commits = storage.with(|s| s.commits.clone());
    let (first, last) = (&commits[1], commits.last().unwrap());
    assert_eq!(first, last, "the exact update, stored again");
    assert!(commits.len() >= 3, "the edit, its automatic retry, and the user's");
    assert!(storage.checkpoint().unwrap().pending.len() == 1, "the edit's submission is kept");
    assert_eq!(state(&host, &doc), SyncRecoveryState::Reopen, "the edit stays refused");
}

/// What a failure listener heard.
#[derive(Default)]
struct Failures(Mutex<Vec<SyncFailureOutcome>>, AtomicUsize, Mutex<Option<mpsc::Sender<()>>>);

impl SyncFailureListener for Failures {
    fn on_failure(&self, outcome: SyncFailureOutcome) {
        self.0.lock().unwrap().push(outcome);
        if let Some(told) = self.2.lock().unwrap().as_ref() {
            let _ = told.send(());
        }
    }

    fn on_end(&self) {
        self.1.fetch_add(1, Ordering::SeqCst);
    }
}

#[test]
fn a_failure_listener_keeps_the_edit_waiting_until_retry_stores_it() {
    let host = host();
    let storage = ThreadStorage::default();
    let doc = open(&host, &storage, quick()).unwrap();
    let failures = Arc::new(Failures::default());
    let (told, heard) = mpsc::channel();
    *failures.2.lock().unwrap() = Some(told);
    let subscription =
        block_on(host.subscribe_sync_failures(doc.clone(), failures.clone())).unwrap();
    storage.with(|s| s.commit = Some(Mode::Aborted));
    let edit = {
        let (host, doc) = (host.clone(), doc.clone());
        thread::spawn(move || draw(&host, &doc))
    };
    heard.recv_timeout(Duration::from_secs(10)).expect("the listener heard of the failure");
    assert_eq!(*failures.0.lock().unwrap(), [SyncFailureOutcome::Aborted]);
    assert_eq!(state(&host, &doc), SyncRecoveryState::Failed);
    storage.with(|s| s.commit = None);
    block_on(host.sync_recovery_retry(doc.clone(), CancelToken::new())).unwrap();
    edit.join().unwrap().expect("the edit resumed once retry stored it");
    assert_eq!(state(&host, &doc), SyncRecoveryState::Active);
    assert_eq!(storage.checkpoint().unwrap().effective.len(), 1);

    block_on(host.close_document(doc)).unwrap();
    until(|| failures.1.load(Ordering::SeqCst) == 1);
    subscription.cancel();
    assert_eq!(failures.1.load(Ordering::SeqCst), 1, "on_end once");
}

#[test]
fn a_document_without_storage_has_no_recovery_to_call() {
    let host = host();
    let bytes = test_support::fixture(test_support::REPORT);
    let doc =
        block_on(host.open_document(
            bytes,
            OpenDocumentOptions { sync: Some(OpenSync::Server), ..options() },
        ))
        .unwrap()
        .id;
    assert_eq!(block_on(host.sync_recovery(doc.clone())).unwrap(), None);
    let retry = block_on(host.sync_recovery_retry(doc.clone(), CancelToken::new())).unwrap_err();
    assert_eq!(code(retry).as_deref(), Some("unsupported"));
    let copy =
        block_on(host.sync_recovery_download_copy(doc.clone(), CancelToken::new())).unwrap_err();
    assert_eq!(code(copy).as_deref(), Some("unsupported"));
    let Err(listen) = block_on(host.subscribe_sync_failures(doc, Arc::new(Failures::default())))
    else {
        panic!("a failure listener on a document without storage");
    };
    assert_eq!(code(listen).as_deref(), Some("unsupported"));
}

#[test]
fn storage_options_are_checked_before_any_slot_is_acquired() {
    let host = host();
    let storage = ThreadStorage::default();
    for options in [
        SyncStorageOptions { storage_timeout_ms: Some(0), ..Default::default() },
        SyncStorageOptions { worker_timeout_ms: Some(0), ..Default::default() },
        SyncStorageOptions { retry_decision_timeout_ms: Some(u32::MAX), ..Default::default() },
    ] {
        let refused = open(&host, &storage, options.clone()).unwrap_err();
        assert_eq!(code(refused).as_deref(), Some("invalid-input"), "{options:?}");
    }
    assert_eq!(storage.with(|s| s.acquires), 0);

    let required = SyncStorageOptions { require_existing: true, ..quick() };
    let refused = open(&host, &storage, required).unwrap_err();
    assert_eq!(code(refused).as_deref(), Some("missing-checkpoint"));
    until(|| storage.releases() == 1);
}

#[test]
fn storage_needs_server_order() {
    let host = host();
    let storage = ThreadStorage::default();
    let bytes = test_support::fixture(test_support::REPORT);
    let options = OpenDocumentOptions {
        sync: Some(OpenSync::Client),
        sync_storage: Some(storage.config(SyncStorageOptions::default())),
        ..options()
    };
    let refused = block_on(host.open_document(bytes, options)).unwrap_err();
    assert_eq!(code(refused).as_deref(), Some("invalid-input"));
    assert_eq!(storage.with(|s| s.acquires), 0);
}

#[test]
fn a_commit_outcome_converts_to_each_decision() {
    use epdf_viewer_host::sync_storage::StorageDecision;
    let cases = HashMap::from([
        ("stored", (SyncCommitOutcome::Stored, StorageDecision::Stored)),
        ("stale", (SyncCommitOutcome::Stale, StorageDecision::Stale)),
        ("aborted", (SyncCommitOutcome::Aborted, StorageDecision::Aborted)),
    ]);
    for (name, (outcome, decision)) in cases {
        assert_eq!(StorageDecision::from(outcome), decision, "{name}");
    }
}

#[test]
fn a_busy_slot_fails_the_open_and_a_retry_opens_with_a_fresh_binding_over_the_same_storage() {
    let host = host();
    let storage = ThreadStorage::default();
    storage.with(|s| s.acquire = Some(Mode::Busy));
    let refused = open(&host, &storage, quick()).unwrap_err();
    assert_eq!(code(refused).as_deref(), Some("storage-busy"));
    let tab = block_on(host.documents()).unwrap().remove(0);
    assert_eq!(tab.status, epdf_viewer_host::DocumentStatus::Failed);

    storage.with(|s| s.acquire = None);
    let retried = block_on(host.retry_document(tab.id.clone())).unwrap();
    assert_eq!(storage.with(|s| s.acquires), 2, "the retry acquired again");
    assert_eq!(state(&host, &retried.id), SyncRecoveryState::Active);
    draw(&host, &retried.id).unwrap();
    assert_eq!(storage.checkpoint().unwrap().effective.len(), 1, "stored through the retry");
}

/// Wait until only the test holds `storage`: the viewer let go of it.
fn let_go(storage: &ThreadStorage) {
    until(|| Arc::strong_count(&storage.0) == 1);
}

#[test]
fn the_viewer_lets_go_of_a_storage_once_its_tab_closes() {
    let host = host();
    // A failed open's tab keeps it for a retry, until the tab closes.
    let storage = ThreadStorage::default();
    storage.with(|s| s.acquire = Some(Mode::Busy));
    open(&host, &storage, quick()).unwrap_err();
    let tab = block_on(host.documents()).unwrap().remove(0);
    thread::sleep(Duration::from_millis(20));
    assert!(Arc::strong_count(&storage.0) > 1, "kept while the failed tab can retry");
    block_on(host.close_document(tab.id)).unwrap();
    let_go(&storage);

    // An open document keeps it until it closes.
    let storage = ThreadStorage::default();
    let doc = open(&host, &storage, quick()).unwrap();
    draw(&host, &doc).unwrap();
    block_on(host.close_document(doc)).unwrap();
    let_go(&storage);
}

/// Serves the report fixture for any URL, from another thread.
struct Serve;

impl epdf_viewer_host::DocumentFetcher for Serve {
    fn fetch(
        &self,
        _url: String,
        completion: Arc<epdf_viewer_host::DocumentFetchCompletion>,
    ) -> Arc<dyn epdf_viewer_host::DocumentFetchCancellation> {
        thread::spawn(move || {
            completion.finish(200, test_support::fixture(test_support::REPORT));
        });
        Arc::new(NoCancel)
    }
}

struct NoCancel;

impl epdf_viewer_host::DocumentFetchCancellation for NoCancel {
    fn cancel(&self) {}
}

#[test]
fn a_url_open_takes_its_storage_and_retries_with_it() {
    let config = ViewerConfig {
        identity: Some(SyncIdentity {
            user_id: "reviewer".into(),
            display_name: None,
            group_id: None,
            groups: Vec::new(),
        }),
        interaction: true,
        annotation: Some(String::new()),
        ..Default::default()
    };
    let host =
        ViewerHost::new_with_fetcher(config, Arc::new(NullDelegate), Arc::new(Serve)).unwrap();
    block_on(host.start()).unwrap();
    let storage = ThreadStorage::default();
    storage.with(|s| s.acquire = Some(Mode::Busy));
    let options = || OpenDocumentOptions {
        sync: Some(OpenSync::Server),
        sync_storage: Some(storage.config(quick())),
        ..options()
    };
    let refused = block_on(host.open_url(
        "https://example.test/report.pdf".into(),
        options(),
        CancelToken::new(),
    ))
    .unwrap_err();
    assert_eq!(code(refused).as_deref(), Some("storage-busy"));
    let tab = block_on(host.documents()).unwrap().remove(0);
    storage.with(|s| s.acquire = None);
    let doc = block_on(host.retry_document(tab.id)).unwrap().id;
    assert_eq!(state(&host, &doc), SyncRecoveryState::Active);
    draw(&host, &doc).unwrap();
    assert_eq!(storage.checkpoint().unwrap().effective.len(), 1);
}

#[test]
fn a_layer_open_takes_its_storage_for_the_file_and_its_layer() {
    let host = host();
    let plain =
        block_on(host.open_document(test_support::fixture(test_support::REPORT), options()))
            .unwrap()
            .id;
    let layer = block_on(host.save_layer(plain.clone(), CancelToken::new())).unwrap();
    block_on(host.close_document(plain)).unwrap();

    let storage = ThreadStorage::default();
    let options = OpenDocumentOptions {
        sync: Some(OpenSync::Server),
        sync_storage: Some(storage.config(quick())),
        ..options()
    };
    let doc = block_on(host.open_layer_document(
        test_support::fixture(test_support::REPORT),
        layer,
        options,
        CancelToken::new(),
    ))
    .unwrap()
    .id;
    let scope = storage.with(|s| s.scope.clone()).unwrap();
    assert!(scope.base.layer_sha256.is_some(), "the slot is the file's and its layer's");
    assert_eq!(state(&host, &doc), SyncRecoveryState::Active);
    draw(&host, &doc).unwrap();
    assert_eq!(storage.checkpoint().unwrap().effective.len(), 1);
}
