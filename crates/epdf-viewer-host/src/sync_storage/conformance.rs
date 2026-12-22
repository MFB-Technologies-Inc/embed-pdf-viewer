//! What every storage must do, run against an adapter directly
//! (`packages/engine/core/src/conformance/runSyncStorageConformance.ts`):
//! retries, replacement order and the handoff between writers.
//!
//! Each case panics at its first broken expectation. They run on the
//! calling thread's kernel runtime: the storage must answer there, as an
//! adapter on this thread does, or through promises the runtime settles.
//! A timer the storage arms is run by advancing the virtual clock.

use std::rc::Rc;

use epdf_engine::sync as engine_sync;
use epdf_kernel::signal::AbortSignal;
use epdf_kernel::{Promise, rt};
use serde_json::{Value, json};

use super::{StorageBackend, StorageDecision, StorageSession};

/// The account the cases bind to (`scope.userId`).
pub const CONFORMANCE_USER: &str = "ann";

/// `scope`: user `ann` on a 2,048-byte file whose hash is 64 `a`s.
fn scope() -> engine_sync::SyncCheckpointScope {
    engine_sync::SyncCheckpointScope {
        base: engine_sync::SyncBase {
            sha256: "a".repeat(64),
            size_bytes: 2048,
            layer_sha256: None,
        },
        user_id: CONFORMANCE_USER.to_owned(),
    }
}

/// `claim`: owner `writer`, nothing expected, generation `g1`.
fn claim() -> engine_sync::SyncStorageBatch {
    engine_sync::SyncStorageBatch {
        version: engine_sync::SYNC_CHECKPOINT_VERSION,
        owner: "writer".into(),
        expected: None,
        generation: "g1".into(),
        changes: None,
    }
}

/// `{ ...claim, owner, expected, generation, changes }`.
fn batch(
    owner: &str,
    expected: &str,
    generation: &str,
    changes: Option<engine_sync::SyncCheckpointChanges>,
) -> engine_sync::SyncStorageBatch {
    engine_sync::SyncStorageBatch {
        owner: owner.into(),
        expected: Some(expected.into()),
        generation: generation.into(),
        changes,
        ..claim()
    }
}

/// `deletion(name)`: a deleted annotation `name` on page 3, by `ann`.
fn deletion(name: &str) -> engine_sync::SyncRecord {
    engine_sync::SyncRecord::from_value(json!({
        "type": "annotation",
        "key": { "kind": "named", "page": { "kind": "objectNumber", "objectNumber": 3 }, "name": name },
        "rev": { "n": 1, "session": "writer" },
        "data": null,
        "owner": { "userId": CONFORMANCE_USER, "author": null, "groupId": null, "createdBy": null },
        "resources": {},
    }))
}

/// `submission(id, position, row)`.
fn submission(
    id: &str,
    position: u64,
    row: &engine_sync::SyncRecord,
) -> engine_sync::StoredSyncSubmission {
    let base = scope().base;
    engine_sync::StoredSyncSubmission {
        position,
        submission_id: id.into(),
        change: json!({
            "format": engine_sync::SYNC_CHANGE_FORMAT,
            "version": engine_sync::SYNC_CHANGE_VERSION,
            "base": { "sha256": base.sha256, "sizeBytes": base.size_bytes },
            "opId": id,
            "records": [row.as_value()],
            "resources": [],
        }),
    }
}

/// The promise's value, running the runtime until it settles. Panics when
/// it cannot settle any more, or settles with an error.
fn wait<T: Clone + 'static>(promise: Promise<T>, what: &str) -> T {
    loop {
        rt::run_until_stalled();
        if let Some(result) = promise.peek() {
            return result.unwrap_or_else(|error| panic!("{what} failed: {error:?}"));
        }
        match rt::next_deadline() {
            Some(deadline) => rt::advance((deadline - rt::now()).max(0.0)),
            None => panic!("{what} never answered"),
        }
    }
}

fn reserve(storage: &Rc<dyn StorageBackend>) -> Rc<dyn StorageSession> {
    wait(storage.acquire(scope(), AbortSignal::new()), "acquire")
        .expect("an exclusive storage session")
}

fn load(session: &Rc<dyn StorageSession>) -> Option<engine_sync::SyncCheckpoint> {
    wait(session.load(AbortSignal::new()), "load")
}

fn commit(
    session: &Rc<dyn StorageSession>,
    batch: &engine_sync::SyncStorageBatch,
) -> StorageDecision {
    wait(session.commit(batch.clone(), AbortSignal::new()), "commit")
}

fn release(session: &Rc<dyn StorageSession>) {
    session.release().expect("release");
}

/// `exclusive claim, idempotent retry, stale generation and owner`.
pub fn exclusive_claim_idempotent_retry_stale_generation_and_owner(
    make: &dyn Fn(&str, &str) -> Rc<dyn StorageBackend>,
) {
    let store = make("claims", CONFORMANCE_USER);
    let first = reserve(&store);
    assert_eq!(load(&first), None, "a new slot is absent");
    let other = wait(store.acquire(scope(), AbortSignal::new()), "a second acquire");
    if let Some(other) = &other {
        release(other);
    }
    assert!(other.is_none(), "a second writer must not acquire a held slot");
    assert_eq!(commit(&first, &claim()), StorageDecision::Stored);
    assert_eq!(commit(&first, &claim()), StorageDecision::Stored, "a repeated claim is stored");
    let stale = engine_sync::SyncStorageBatch { generation: "stale".into(), ..claim() };
    assert_eq!(commit(&first, &stale), StorageDecision::Stale);
    release(&first);

    let next = reserve(&store);
    assert_eq!(load(&next).map(|checkpoint| checkpoint.generation), Some("g1".into()));
    assert_eq!(commit(&next, &batch("next", "g1", "g2", None)), StorageDecision::Stored);
    let stale = batch("writer", "g2", "g3", Some(Default::default()));
    assert_eq!(commit(&next, &stale), StorageDecision::Stale, "an edit by another owner");
    assert_eq!(load(&next).map(|checkpoint| checkpoint.generation), Some("g2".into()));
    release(&next);
}

/// `updates keep insertion order, removals append on reinsertion and
/// submissions keep their positions`.
pub fn updates_keep_insertion_order_removals_append_on_reinsertion_and_submissions_keep_their_positions(
    make: &dyn Fn(&str, &str) -> Rc<dyn StorageBackend>,
) {
    let store = make("order", CONFORMANCE_USER);
    let (z, a) = (deletion("z"), deletion("a"));
    let mut new_z = z.as_value().clone();
    new_z["rev"]["n"] = json!(2);
    let new_z = engine_sync::SyncRecord::from_value(new_z);
    let (zk, ak) = (z.key_text().unwrap().to_owned(), a.key_text().unwrap().to_owned());
    let (first, second) = (submission("z", 3, &z), submission("a", 7, &a));
    let id = "sha256-ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    let mut resources = engine_sync::SyncResources::default();
    resources.insert(id.into(), vec![97, 98, 99]);
    let mut initial = engine_sync::SyncCheckpointChanges::default();
    initial.effective.insert(zk.clone(), Some(z.clone()));
    initial.effective.insert(ak.clone(), Some(a.clone()));
    initial.pending.insert("z".into(), Some(first.clone()));
    initial.pending.insert("a".into(), Some(second.clone()));
    initial.resources = resources.clone();
    let initial = batch("writer", "g1", "g2", Some(initial));

    let session = reserve(&store);
    assert_eq!(commit(&session, &claim()), StorageDecision::Stored);
    assert_eq!(commit(&session, &initial), StorageDecision::Stored);
    assert_eq!(commit(&session, &initial), StorageDecision::Stored, "a retried batch is stored");
    let mut replaced = engine_sync::SyncCheckpointChanges::default();
    replaced.effective.insert(zk.clone(), Some(new_z.clone()));
    replaced.kept_aside.insert(zk.clone(), Some(z.clone()));
    assert_eq!(
        commit(&session, &batch("writer", "g2", "g3", Some(replaced))),
        StorageDecision::Stored
    );
    release(&session);

    let reopened = reserve(&store);
    let expected = engine_sync::SyncCheckpoint {
        format: engine_sync::SYNC_CHECKPOINT_FORMAT.into(),
        version: engine_sync::SYNC_CHECKPOINT_VERSION,
        base: scope().base,
        user_id: CONFORMANCE_USER.into(),
        generation: "g3".into(),
        effective: vec![new_z, a.clone()],
        kept_aside: vec![z.clone()],
        pending: vec![first, second.clone()],
        resources,
    };
    assert_eq!(load(&reopened), Some(expected));
    assert_eq!(commit(&reopened, &batch("resumed", "g3", "g4", None)), StorageDecision::Stored);
    let mut removed = engine_sync::SyncCheckpointChanges::default();
    removed.effective.insert(zk.clone(), None);
    removed.kept_aside.insert(zk.clone(), None);
    removed.pending.insert("z".into(), None);
    removed.released = vec![id.into()];
    assert_eq!(
        commit(&reopened, &batch("resumed", "g4", "g5", Some(removed))),
        StorageDecision::Stored
    );
    let mut back = engine_sync::SyncCheckpointChanges::default();
    back.effective.insert(zk, Some(z.clone()));
    assert_eq!(
        commit(&reopened, &batch("resumed", "g5", "g6", Some(back))),
        StorageDecision::Stored
    );
    let loaded = load(&reopened).expect("a stored generation");
    assert_eq!(loaded.generation, "g6");
    assert_eq!(loaded.effective, vec![a, z], "a removed key comes back last");
    assert_eq!(loaded.kept_aside, Vec::new());
    assert_eq!(loaded.pending, vec![second]);
    assert!(loaded.resources.is_empty(), "a released resource is gone");
    release(&reopened);
}

/// Both cases, each with a fresh store from `make(test_id, user_id)`
/// (`runSyncStorageConformance`).
pub fn run_sync_storage_conformance(make: impl Fn(&str, &str) -> Rc<dyn StorageBackend>) {
    exclusive_claim_idempotent_retry_stale_generation_and_owner(&make);
    updates_keep_insertion_order_removals_append_on_reinsertion_and_submissions_keep_their_positions(
        &make,
    );
}

/// What a checkpoint holds, as JSON a test can compare: the checkpoint's
/// own form, with its bytes as arrays.
pub fn checkpoint_json(checkpoint: &engine_sync::SyncCheckpoint) -> Value {
    let mut value = checkpoint.to_value();
    value["resources"] = checkpoint
        .resources
        .iter()
        .map(|(id, bytes)| (id.clone(), json!(bytes)))
        .collect::<serde_json::Map<_, _>>()
        .into();
    value
}
