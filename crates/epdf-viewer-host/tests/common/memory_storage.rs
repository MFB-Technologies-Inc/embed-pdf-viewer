//! Test storages on the kernel thread: `MemoryStorage`, upstream's `Store`
//! and its in-memory adapter (`sync-storage.test.ts`) with the mock hooks
//! of `sync-recovery.test.ts`'s `store()`, and `FileStorage`, upstream's
//! `fileSyncStorage`. Both replay batches through `test_support`'s
//! `CheckpointRows`.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Mutex;

use epdf_engine::sync::{
    SYNC_CHECKPOINT_FORMAT, SyncBase, SyncCheckpoint, SyncCheckpointChanges, SyncCheckpointScope,
    SyncRecord, SyncStorageBatch,
};
use epdf_kernel::rt::{self, Resolver};
use epdf_kernel::signal::AbortSignal;
use epdf_kernel::{Error, Promise};
use epdf_viewer_host::sync_storage::{
    StorageBackend, StorageDecision, StorageSession, StorageTimeouts, stored_submission_of,
};
use serde_json::{Map, Value, json};
use test_support::checkpoint_rows::{CheckpointBatch, CheckpointRows};

/// `gate()`: a promise and what resolves it.
pub fn gate() -> (Promise<()>, Resolver<()>) {
    Promise::pending()
}

/// The changes of a batch as `CheckpointRows` commits them.
fn rows<'a>(
    table: impl Iterator<Item = (&'a String, &'a Option<SyncRecord>)>,
) -> Vec<(String, Option<Value>)> {
    table.map(|(key, row)| (key.clone(), row.as_ref().map(|r| r.as_value().clone()))).collect()
}

pub fn rows_batch(changes: &SyncCheckpointChanges) -> CheckpointBatch {
    CheckpointBatch {
        effective: rows(changes.effective.iter()),
        kept_aside: rows(changes.kept_aside.iter()),
        pending: changes
            .pending
            .iter()
            .map(|(id, stored)| {
                (
                    id.clone(),
                    stored.as_ref().map(|s| serde_json::to_value(s).expect("a submission")),
                )
            })
            .collect(),
        resources: changes.resources.iter().map(|(id, b)| (id.clone(), b.clone())).collect(),
        released: changes.released.clone(),
    }
}

/// The checkpoint `CheckpointRows::read` answers, typed.
pub fn checkpoint_of(value: &Value, bytes: &BTreeMap<String, Vec<u8>>) -> SyncCheckpoint {
    let rows = |name: &str| -> Vec<SyncRecord> {
        value[name].as_array().expect(name).iter().cloned().map(SyncRecord::from_value).collect()
    };
    SyncCheckpoint {
        format: value["format"].as_str().expect("format").to_owned(),
        version: value["version"].as_u64().expect("version") as u32,
        base: serde_json::from_value(value["base"].clone()).expect("base"),
        user_id: value["userId"].as_str().expect("userId").to_owned(),
        generation: value["generation"].as_str().expect("generation").to_owned(),
        effective: rows("effective"),
        kept_aside: rows("keptAside"),
        pending: value["pending"]
            .as_array()
            .expect("pending")
            .iter()
            .map(|stored| stored_submission_of(stored).expect("a stored submission"))
            .collect(),
        resources: bytes.iter().map(|(id, b)| (id.clone(), b.clone())).collect(),
    }
}

fn header(scope: &SyncCheckpointScope, version: u32, generation: &str) -> Value {
    json!({
        "format": SYNC_CHECKPOINT_FORMAT,
        "version": version,
        "base": serde_json::to_value(&scope.base).expect("a base"),
        "userId": scope.user_id,
        "generation": generation,
    })
}

pub type CommitHook = Box<dyn FnOnce(SyncStorageBatch, AbortSignal) -> Promise<StorageDecision>>;
type Load = Box<dyn FnOnce() -> Promise<Option<SyncCheckpoint>>>;
type Acquire = Box<dyn FnOnce(AbortSignal) -> Promise<bool>>;

/// The store never sees a live document. Its only authority is the
/// current claim (`Store`).
pub struct Store {
    pub rows: RefCell<CheckpointRows>,
    pub owner: RefCell<String>,
    pub version: Cell<u32>,
    pub generation: RefCell<String>,
    /// Every commit of changes, as asked for (`attempts`).
    pub attempts: RefCell<Vec<SyncStorageBatch>>,
    /// Every claim, as asked for.
    pub claims: RefCell<Vec<SyncStorageBatch>>,
    /// Every scope acquired.
    pub acquired: RefCell<Vec<SyncCheckpointScope>>,
    pub loads: Cell<usize>,
    pub releases: Cell<usize>,
    /// The next commits' answers, one each (`mockImplementationOnce`).
    pub commit_once: RefCell<VecDeque<CommitHook>>,
    /// Every commit's answer once the once-answers are used
    /// (`mockResolvedValue`); `None` installs it.
    pub commit_always: Cell<Option<StorageDecision>>,
    pub load_once: RefCell<VecDeque<Load>>,
    /// The next acquires: each waits for its promise, then hands out the
    /// session if it answers `true`.
    pub acquire_once: RefCell<VecDeque<Acquire>>,
    /// How many releases fail from now (`release` throwing).
    pub failing_releases: Cell<usize>,
    pub timeouts: Cell<StorageTimeouts>,
    pub require_existing: Cell<bool>,
}

impl Store {
    pub fn new() -> Rc<Store> {
        Rc::new(Store {
            rows: RefCell::new(CheckpointRows::default()),
            owner: RefCell::new("one".into()),
            version: Cell::new(1),
            generation: RefCell::new("start".into()),
            attempts: RefCell::new(Vec::new()),
            claims: RefCell::new(Vec::new()),
            acquired: RefCell::new(Vec::new()),
            loads: Cell::new(0),
            releases: Cell::new(0),
            commit_once: RefCell::new(VecDeque::new()),
            commit_always: Cell::new(None),
            load_once: RefCell::new(VecDeque::new()),
            acquire_once: RefCell::new(VecDeque::new()),
            failing_releases: Cell::new(0),
            timeouts: Cell::new(StorageTimeouts::default()),
            require_existing: Cell::new(false),
        })
    }

    /// With `timeouts` as its deadlines.
    pub fn with_timeouts(self: Rc<Self>, timeouts: StorageTimeouts) -> Rc<Self> {
        self.timeouts.set(timeouts);
        self
    }

    /// `install(batch)`.
    pub fn install(&self, batch: &SyncStorageBatch) -> StorageDecision {
        if self.version.get() != batch.version || *self.owner.borrow() != batch.owner {
            return StorageDecision::Stale;
        }
        if *self.generation.borrow() == batch.generation {
            return StorageDecision::Stored;
        }
        if Some(self.generation.borrow().clone()) != batch.expected {
            return StorageDecision::Stale;
        }
        if let Some(changes) = &batch.changes {
            self.rows.borrow_mut().commit(rows_batch(changes));
        }
        *self.generation.borrow_mut() = batch.generation.clone();
        StorageDecision::Stored
    }

    /// `block()`: the next commit waits until released, then installs.
    /// Answers when it started, and what releases it.
    pub fn block(self: &Rc<Self>) -> (Promise<()>, Resolver<()>) {
        let (started, start) = gate();
        let (finish, release) = gate();
        let store = self.clone();
        self.commit_once.borrow_mut().push_back(Box::new(move |batch, _| {
            start.resolve(());
            Promise::spawn(async move {
                finish.await?;
                Ok(store.install(&batch))
            })
        }));
        (started, release)
    }

    /// The next commit answers `decision` without installing anything.
    pub fn answer_once(&self, decision: StorageDecision) {
        self.commit_once.borrow_mut().push_back(Box::new(move |_, _| Promise::resolved(decision)));
    }

    /// The next commit never answers.
    pub fn hang_once(&self) {
        self.commit_once.borrow_mut().push_back(Box::new(|_, _| Promise::pending().0));
    }

    /// The generation stored now, as `load` reads it.
    pub fn read(&self, scope: &SyncCheckpointScope) -> Option<SyncCheckpoint> {
        if *self.generation.borrow() == "start" {
            return None;
        }
        let header = header(scope, self.version.get(), &self.generation.borrow());
        let (value, bytes) = self.rows.borrow().read(&header);
        Some(checkpoint_of(&value, &bytes))
    }

    /// The storage the engine opens with.
    pub fn storage(self: &Rc<Self>) -> Rc<dyn StorageBackend> {
        Rc::new(MemoryStorage(self.clone()))
    }
}

/// The in-memory adapter over a [`Store`].
pub struct MemoryStorage(pub Rc<Store>);

impl StorageBackend for MemoryStorage {
    fn acquire(
        &self,
        scope: SyncCheckpointScope,
        signal: AbortSignal,
    ) -> Promise<Option<Rc<dyn StorageSession>>> {
        let store = self.0.clone();
        store.acquired.borrow_mut().push(scope.clone());
        let session: Rc<dyn StorageSession> =
            Rc::new(MemorySession { store: store.clone(), scope });
        let once = store.acquire_once.borrow_mut().pop_front();
        match once {
            None => Promise::resolved(Some(session)),
            Some(wait) => {
                let waited = wait(signal);
                Promise::spawn(async move { Ok(waited.await?.then_some(session)) })
            }
        }
    }

    fn require_existing(&self) -> bool {
        self.0.require_existing.get()
    }

    fn timeouts(&self) -> StorageTimeouts {
        self.0.timeouts.get()
    }
}

struct MemorySession {
    store: Rc<Store>,
    scope: SyncCheckpointScope,
}

impl StorageSession for MemorySession {
    fn load(&self, _signal: AbortSignal) -> Promise<Option<SyncCheckpoint>> {
        self.store.loads.set(self.store.loads.get() + 1);
        let once = self.store.load_once.borrow_mut().pop_front();
        match once {
            Some(load) => load(),
            None => Promise::resolved(self.store.read(&self.scope)),
        }
    }

    fn commit(&self, batch: SyncStorageBatch, signal: AbortSignal) -> Promise<StorageDecision> {
        let store = &self.store;
        let once = store.commit_once.borrow_mut().pop_front();
        if batch.changes.is_none() && once.is_none() {
            store.claims.borrow_mut().push(batch.clone());
            *store.owner.borrow_mut() = batch.owner.clone();
            *store.generation.borrow_mut() = batch.generation;
            return Promise::resolved(StorageDecision::Stored);
        }
        if batch.changes.is_some() {
            store.attempts.borrow_mut().push(batch.clone());
        } else {
            store.claims.borrow_mut().push(batch.clone());
        }
        match (once, store.commit_always.get()) {
            (Some(commit), _) => commit(batch, signal),
            (None, Some(decision)) => Promise::resolved(decision),
            (None, None) => Promise::resolved(store.install(&batch)),
        }
    }

    fn release(&self) -> Result<(), Error> {
        let store = &self.store;
        store.releases.set(store.releases.get() + 1);
        if store.failing_releases.get() > 0 {
            store.failing_releases.set(store.failing_releases.get() - 1);
            return Err(Error::new("failed release"));
        }
        Ok(())
    }
}

/// Slots reserved by every `FileStorage` of the process (`reservations`).
static RESERVATIONS: Mutex<Option<HashSet<PathBuf>>> = Mutex::new(None);

/// Files kept in memory instead of on disk, by path.
type MemoryFiles = Rc<RefCell<std::collections::HashMap<PathBuf, String>>>;

/// A single-process file adapter (`fileSyncStorage`): the rows rebuilt from
/// a log in an atomically replaced file, one file per user, PDF and layer.
/// [`FileStorage::in_memory`] keeps the same files in memory: the
/// conforming in-memory storage.
pub struct FileStorage {
    directory: PathBuf,
    memory: Option<MemoryFiles>,
}

impl FileStorage {
    pub fn on_disk(directory: &Path) -> Rc<dyn StorageBackend> {
        Rc::new(FileStorage { directory: directory.to_owned(), memory: None })
    }

    /// The same adapter over files that live in memory.
    pub fn in_memory() -> Rc<dyn StorageBackend> {
        let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Rc::new(FileStorage {
            directory: PathBuf::from(format!("/memory/{}-{n}", std::process::id())),
            memory: Some(Rc::default()),
        })
    }
}

impl StorageBackend for FileStorage {
    fn acquire(
        &self,
        scope: SyncCheckpointScope,
        _signal: AbortSignal,
    ) -> Promise<Option<Rc<dyn StorageSession>>> {
        let base = &scope.base;
        let name = format!(
            "{}-{}-{}-{}",
            scope.user_id.replace(|c: char| !c.is_ascii_alphanumeric(), "_"),
            base.sha256,
            base.size_bytes,
            base.layer_sha256.as_deref().unwrap_or("none"),
        );
        let file = self.directory.join(name);
        let mut reservations = RESERVATIONS.lock().unwrap();
        let reservations = reservations.get_or_insert_with(HashSet::new);
        if !reservations.insert(file.clone()) {
            return Promise::resolved(None);
        }
        let memory = self.memory.clone();
        Promise::resolved(Some(Rc::new(FileSession {
            file,
            scope,
            active: Cell::new(true),
            memory,
        })))
    }
}

struct FileSession {
    file: PathBuf,
    scope: SyncCheckpointScope,
    active: Cell<bool>,
    memory: Option<MemoryFiles>,
}

impl FileSession {
    /// What the file holds: the header's version and generation, the
    /// owner, and every batch of changes in order.
    fn read_file(&self) -> Option<Value> {
        let text = match &self.memory {
            Some(files) => files.borrow().get(&self.file)?.clone().into_bytes(),
            None => std::fs::read(&self.file).ok()?,
        };
        Some(serde_json::from_slice(&text).expect("a storage file"))
    }

    /// Replace the file whole.
    fn write_file(&self, data: &Value) {
        match &self.memory {
            Some(files) => {
                files.borrow_mut().insert(self.file.clone(), data.to_string());
            }
            None => {
                let next = self.file.with_extension("next");
                std::fs::write(&next, data.to_string()).expect("write the next generation");
                std::fs::rename(&next, &self.file).expect("replace the generation");
            }
        }
    }
}

fn changes_json(changes: &SyncCheckpointChanges) -> Value {
    let batch = rows_batch(changes);
    let pairs = |table: &[(String, Option<Value>)]| {
        Value::Array(table.iter().map(|(k, v)| json!([k, v])).collect())
    };
    let resources: Map<String, Value> =
        batch.resources.iter().map(|(id, bytes)| (id.clone(), json!(bytes))).collect();
    json!({
        "effective": pairs(&batch.effective),
        "keptAside": pairs(&batch.kept_aside),
        "pending": pairs(&batch.pending),
        "resources": resources,
        "released": batch.released,
    })
}

fn batch_json(value: &Value) -> CheckpointBatch {
    let pairs = |name: &str| -> Vec<(String, Option<Value>)> {
        value[name]
            .as_array()
            .expect(name)
            .iter()
            .map(|pair| {
                let row = pair[1].clone();
                (pair[0].as_str().expect("a key").to_owned(), (!row.is_null()).then_some(row))
            })
            .collect()
    };
    CheckpointBatch {
        effective: pairs("effective"),
        kept_aside: pairs("keptAside"),
        pending: pairs("pending"),
        resources: value["resources"]
            .as_object()
            .expect("resources")
            .iter()
            .map(|(id, bytes)| (id.clone(), serde_json::from_value(bytes.clone()).expect("bytes")))
            .collect(),
        released: serde_json::from_value(value["released"].clone()).expect("released"),
    }
}

impl StorageSession for FileSession {
    fn load(&self, _signal: AbortSignal) -> Promise<Option<SyncCheckpoint>> {
        let Some(saved) = self.read_file() else { return Promise::resolved(None) };
        let mut rows = CheckpointRows::default();
        for changes in saved["log"].as_array().expect("log") {
            rows.commit(batch_json(changes));
        }
        let version = saved["version"].as_u64().expect("version") as u32;
        let header =
            header(&self.scope, version, saved["generation"].as_str().expect("generation"));
        let (value, bytes) = rows.read(&header);
        Promise::resolved(Some(checkpoint_of(&value, &bytes)))
    }

    fn commit(&self, batch: SyncStorageBatch, signal: AbortSignal) -> Promise<StorageDecision> {
        if !self.active.get() || signal.aborted() {
            return Promise::resolved(StorageDecision::Aborted);
        }
        let previous = self.read_file();
        let field =
            |name: &str| previous.as_ref().and_then(|p| p[name].as_str()).map(str::to_owned);
        if let Some(previous) = &previous
            && previous["version"].as_u64() != Some(u64::from(batch.version))
        {
            return Promise::resolved(StorageDecision::Stale);
        }
        if batch.changes.is_some() && field("owner").as_deref() != Some(batch.owner.as_str()) {
            return Promise::resolved(StorageDecision::Stale);
        }
        if field("owner").as_deref() == Some(batch.owner.as_str())
            && field("generation").as_deref() == Some(batch.generation.as_str())
        {
            return Promise::resolved(StorageDecision::Stored);
        }
        if field("generation") != batch.expected {
            return Promise::resolved(StorageDecision::Stale);
        }
        let mut log =
            previous.as_ref().map_or_else(Vec::new, |p| p["log"].as_array().unwrap().clone());
        if let Some(changes) = &batch.changes {
            log.push(changes_json(changes));
        }
        let data = json!({
            "version": batch.version,
            "generation": batch.generation,
            "owner": batch.owner,
            "log": log,
        });
        self.write_file(&data);
        Promise::resolved(StorageDecision::Stored)
    }

    fn release(&self) -> Result<(), Error> {
        if self.active.replace(false) {
            RESERVATIONS.lock().unwrap().get_or_insert_with(HashSet::new).remove(&self.file);
        }
        Ok(())
    }
}

/// A fresh directory for a test's files, removed when dropped.
pub struct TempDir(pub PathBuf);

impl TempDir {
    pub fn new(label: &str) -> TempDir {
        let path = std::env::temp_dir().join(format!(
            "epdf-sync-storage-{label}-{}-{}",
            std::process::id(),
            rt::now() as u64 + COUNTER.fetch_add(1, std::sync::atomic::Ordering::SeqCst),
        ));
        std::fs::create_dir_all(&path).expect("a temp directory");
        TempDir(path)
    }
}

static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A base no real file has, for a storage driven without an engine.
pub fn some_base() -> SyncBase {
    SyncBase { sha256: "b".repeat(64), size_bytes: 1, layer_sha256: None }
}
