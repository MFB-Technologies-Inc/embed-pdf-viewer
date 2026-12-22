//! Reading remote edits (`packages/engine/main/test/sync-remote-reads.test.ts`):
//! applying another writer's updates reads only the annotation each one
//! compares against, never the whole page again after each write.
//!
//! Upstream spies on `RawAnnotationReader.listOne`; here [`probe`] counts
//! each whole-page list. Upstream runs on wasm and native; one engine is
//! both here.

mod common;

use common::sync_network::*;
use epdf_engine::features::sync::client::{SyncApplyOptions, SyncChangeInput};
use epdf_engine::features::sync::probe;
use epdf_engine::sync::types::{SyncChange, SyncResources};
use serde_json::{Value, json};

/// The writer whose rows the target checks (`author`).
fn author() -> Value {
    json!({
        "identity": { "userId": "author", "displayName": "Author" },
        "namePrefix": "author:",
        "scope": ["annotations:create:self", "annotations:update:self", "annotations:delete:self"],
    })
}

fn open(engine: &Engine, bytes: &[u8]) -> Doc {
    let options = OpenOptions {
        sync: Some(SyncOrder::Client),
        user_id: Some("author".into()),
        display_name: Some("Author".into()),
        prefix: Some("author:".into()),
        ..OpenOptions::default()
    };
    engine.open("remote-reads", Source::Bytes(bytes), &options).expect("open")
}

fn updates_never_rescan_the_page_after_each_write(delivery: &str) {
    let engine = Engine::default();
    let file = sync_file_turned(&engine, 90);
    let page = file.page.clone();
    let mut source = open(&engine, &file.bytes);
    let mut target = open(&engine, &file.bytes);
    let mut refs = Vec::new();
    for index in 0..6 {
        let created = source
            .create(
                &page,
                json!({
                    "subtype": "square",
                    "rect": { "x": 30 * index, "y": 150, "width": 20, "height": 20 },
                }),
            )
            .expect("create");
        refs.push(created["annotation"]["ref"].clone());
    }
    let initial = source.snapshot().unwrap();
    let options = SyncApplyOptions { author: Some(author()), ..SyncApplyOptions::default() };
    target.apply_input(&SyncChangeInput::Snapshot(initial.clone()), &options).unwrap();
    let changes = source.listen();
    for reference in &refs {
        source.update(reference, json!({ "contents": "first" })).unwrap();
    }
    for reference in &refs {
        source.update(reference, json!({ "contents": "second" })).unwrap();
    }
    let changes: Vec<SyncChange> = changes.borrow().clone();
    assert_eq!(changes.len(), 12);

    let seen = target.events.borrow().len();
    let inputs: Vec<SyncChangeInput> = if delivery == "individual" {
        changes.into_iter().map(SyncChangeInput::Change).collect()
    } else {
        let records = changes.iter().flat_map(|change| change.records.clone()).collect();
        vec![SyncChangeInput::Snapshot(epdf_engine::sync::types::SyncSnapshot {
            base: initial.base.clone(),
            records,
            resources: SyncResources::default(),
        })]
    };
    probe::reset();
    for input in &inputs {
        assert!(target.apply_input(input, &options).unwrap().dropped.is_empty(), "{delivery}");
    }
    // Planning several updates can share a list. After a write invalidates
    // it, the next update needs just the annotation it compares against.
    let lists = probe::page_lists();
    assert!(lists <= if delivery == "individual" { 0 } else { 1 }, "{delivery}: {lists} lists");
    let updates: Vec<Value> = target.events.borrow()[seen..]
        .iter()
        .filter(|event| event["type"] == "annotations.updated")
        .map(|event| event["annotation"]["contents"].clone())
        .collect();
    let expected: Vec<Value> =
        refs.iter().map(|_| json!("first")).chain(refs.iter().map(|_| json!("second"))).collect();
    assert_eq!(updates, expected, "{delivery}");
    assert_eq!(target.annotations_by_key(&page), source.annotations_by_key(&page), "{delivery}");
    assert_eq!(
        sorted_snapshot(&target.snapshot().unwrap()),
        sorted_snapshot(&source.snapshot().unwrap()),
        "{delivery}"
    );
}

#[test]
fn individual_updates_never_rescan_the_page_after_each_write() {
    // ts: packages/engine/main/test/sync-remote-reads.test.ts:49
    updates_never_rescan_the_page_after_each_write("individual");
}

#[test]
fn combined_updates_never_rescan_the_page_after_each_write() {
    // ts: packages/engine/main/test/sync-remote-reads.test.ts:49
    updates_never_rescan_the_page_after_each_write("combined");
}
