//! `runSyncStorageConformance` over the test storages
//! (`sync-storage-conformance.test.ts`, which runs it over the Node file
//! adapter): the file adapter on disk, and the same adapter in memory.

mod common;

use common::memory_storage::{FileStorage, TempDir};
use epdf_viewer_host::sync_storage::conformance::run_sync_storage_conformance;

// ts: packages/engine/main/test/sync-storage-conformance.test.ts:17
#[test]
fn a_file_storage_conforms() {
    let directories = std::cell::RefCell::new(Vec::new());
    run_sync_storage_conformance(|label, _user| {
        let directory = TempDir::new(label);
        let storage = FileStorage::on_disk(&directory.0);
        directories.borrow_mut().push(directory);
        storage
    });
}

#[test]
fn an_in_memory_storage_conforms() {
    run_sync_storage_conformance(|_, _| FileStorage::in_memory());
}

/// The runner refuses a storage that hands one slot to two writers: the
/// test storages above pass because they conform, not because nothing is
/// checked.
#[test]
#[should_panic(expected = "a second writer must not acquire a held slot")]
fn a_storage_that_shares_its_slot_does_not_conform() {
    run_sync_storage_conformance(|_, _| common::memory_storage::Store::new().storage());
}
