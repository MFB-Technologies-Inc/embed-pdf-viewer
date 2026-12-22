//! The saved layer a document was opened with is part of the file its
//! records belong to, whether the layer came as bytes or as a file on disk.
//! Its hash is worked out once, when a sync job or a write a handler
//! listens to first needs it: local edits alone never hash the layer
//! (`packages/engine/main/test/sync-layer-file.test.ts`). Upstream watches
//! its digest functions with `vi.mock`; here the engine's `call-count`
//! probe counts the hashes (`features::sync::probe`). A native host always
//! opens a file from disk, so nothing is skipped.

mod common;

use std::path::PathBuf;

use common::sync_network::*;
use epdf_engine::features::sync::probe;
use serde_json::{Value, json};

struct Fixture {
    engine: Engine,
    dir: PathBuf,
    base_path: String,
    layer_path: String,
    base: Vec<u8>,
    layer: Vec<u8>,
    page: Value,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn fixture(label: &str) -> Fixture {
    let engine = Engine::default();
    let dir =
        std::env::temp_dir().join(format!("epdf-sync-layer-file-{label}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let base_path = dir.join("base.pdf").to_string_lossy().into_owned();
    let layer_path = dir.join("layer.bin").to_string_lossy().into_owned();
    let file = sync_file(&engine);
    std::fs::write(&base_path, &file.bytes).unwrap();
    // The layer: a circle made over the file.
    let mut maker = engine
        .open("maker", Source::LayerFiles { base: &base_path, layer: None }, &as_user("maker"))
        .unwrap();
    maker
        .create(&file.page, json!({ "subtype": "circle", "rect": { "x": 200, "y": 200, "width": 30, "height": 30 }, "nm": "layer-circle" }))
        .unwrap();
    let layer = maker.download_layer();
    maker.close();
    std::fs::write(&layer_path, &layer).unwrap();
    probe::reset();
    Fixture { engine, dir, base_path, layer_path, base: file.bytes, layer, page: file.page }
}

impl Fixture {
    /// The file and its layer, both read from disk.
    fn on_files(&self, label: &str) -> Doc {
        let source = Source::LayerFiles { base: &self.base_path, layer: Some(&self.layer_path) };
        self.engine.open(label, source, &as_user(label)).unwrap()
    }

    /// The same file and layer, both as bytes.
    fn on_bytes(&self, label: &str) -> Doc {
        let source = Source::Layer { base: &self.base, layer: Some(&self.layer) };
        self.engine.open(label, source, &as_user(label)).unwrap()
    }
}

#[test]
// ts: packages/engine/main/test/sync-layer-file.test.ts:110
fn a_late_server_answer_names_the_exact_layer_across_disk_and_memory_opens() {
    let f = fixture("late-answer");
    let options = OpenOptions { sync: Some(SyncOrder::Server), ..as_user("writer") };
    let open = |label: &str, source: Source<'_>| f.engine.open(label, source, &options).unwrap();
    let mut from_disk =
        open("from-disk", Source::LayerFiles { base: &f.base_path, layer: Some(&f.layer_path) });
    let mut from_bytes = open("from-bytes", Source::Layer { base: &f.base, layer: Some(&f.layer) });
    let mut other = open("other", Source::Layer { base: &f.base, layer: None });
    from_disk
        .create(
            &f.page,
            json!({ "subtype": "circle", "rect": { "x": 12, "y": 14, "width": 25, "height": 25 } }),
        )
        .unwrap();
    let answer = refuse(&from_disk.pending().unwrap()[0]);
    let layer_sha256: String =
        pdfium::sha256(&f.layer).unwrap().iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(answer.base.layer_sha256.as_deref(), Some(layer_sha256.as_str()));
    assert_eq!(from_bytes.answer(&answer).unwrap(), SyncAnswerStatus::Ignored);
    let error = other.answer(&answer).unwrap_err();
    assert_eq!(error.details.unwrap()["reason"], "other-version");
    assert_eq!(from_disk.answer(&answer).unwrap(), SyncAnswerStatus::Settled);
    assert_eq!(from_disk.annotations_by_key(&f.page), from_bytes.annotations_by_key(&f.page));
}

/// Found without `doc.sync`: a lookup there is a use of the sync.
fn find(doc: &mut Doc, page: &Value, nm: &str) -> Value {
    doc.list(page)
        .into_iter()
        .find(|annotation| annotation["nm"] == nm)
        .expect("the document lacks an annotation the test names")["ref"]
        .clone()
}

#[test]
fn a_layer_file_and_the_same_layer_as_bytes_are_one_file_each_names_the_layer_by_its_hash_once_and_takes_the_others_records()
 {
    let f = fixture("one-file");
    let page = &f.page;
    let mut on_files = f.on_files("files");
    let mut on_bytes = f.on_bytes("bytes");
    let hash = resource_id(&f.layer).trim_start_matches("sha256-").to_owned();
    let from_files = on_files.listen();
    let from_bytes = on_bytes.listen();

    let mut base = on_files.version();
    base["layerSha256"] = json!(hash);
    assert_eq!(on_bytes.version(), on_files.version());
    assert_eq!(serde_json::to_value(&on_files.snapshot().unwrap().base).unwrap(), base);
    assert_eq!(serde_json::to_value(&on_bytes.snapshot().unwrap().base).unwrap(), base);

    let circle = find(&mut on_files, page, "layer-circle");
    on_files.update(&circle, json!({ "contents": "from the files" })).unwrap();
    let note = find(&mut on_bytes, page, "file-note");
    on_bytes.update(&note, json!({ "contents": "from the bytes" })).unwrap();
    let files_change = from_files.borrow()[0].clone();
    let bytes_change = from_bytes.borrow()[0].clone();
    assert_eq!(serde_json::to_value(&files_change.base).unwrap(), base);
    assert_eq!(serde_json::to_value(&bytes_change.base).unwrap(), base);
    assert_eq!(on_bytes.apply_change(&files_change).unwrap().applied.len(), 1);
    assert_eq!(on_files.apply_change(&bytes_change).unwrap().applied.len(), 1);

    assert_eq!(on_bytes.annotations_by_key(page), on_files.annotations_by_key(page));
    assert_eq!(
        sorted_snapshot(&on_bytes.snapshot().unwrap()),
        sorted_snapshot(&on_files.snapshot().unwrap())
    );
    // Each layer was hashed once, for all of the above.
    assert_eq!(probe::layer_files_hashed(), 1);
    assert_eq!(probe::layer_bytes_hashed(), 1);
}

#[test]
fn tracking_local_writes_without_exchanging_records_skips_the_layer_hash() {
    let f = fixture("quiet");
    let page = &f.page;
    for files in [true, false] {
        let mut doc = if files { f.on_files("quiet") } else { f.on_bytes("quiet") };
        // A delete keeps its records also before the first listener, so
        // what it took can come back; its undo and a plain update follow.
        let circle = find(&mut doc, page, "layer-circle");
        let deleted = doc.delete(&circle).unwrap();
        doc.undo(deleted["meta"]["opId"].as_str().unwrap()).unwrap();
        let note = find(&mut doc, page, "file-note");
        doc.update(&note, json!({ "contents": "changed" })).unwrap();
        assert_eq!(probe::layer_files_hashed(), 0);
        assert_eq!(probe::layer_bytes_hashed(), 0);
    }
}

#[test]
fn a_write_asked_for_while_no_handler_listens_names_no_file_the_next_one_a_handler_gets_does() {
    let f = fixture("late");
    let page = &f.page;
    let mut doc = f.on_files("late");
    let circle = find(&mut doc, page, "layer-circle");
    let deleted = doc.delete(&circle).unwrap();
    assert_eq!(probe::layer_files_hashed(), 0);

    let sent = doc.listen();
    doc.undo(deleted["meta"]["opId"].as_str().unwrap()).unwrap();
    assert_eq!(sent.borrow().len(), 1);
    let hash = resource_id(&f.layer).trim_start_matches("sha256-").to_owned();
    assert_eq!(sent.borrow()[0].base.layer_sha256.as_deref(), Some(hash.as_str()));
    assert_eq!(probe::layer_files_hashed(), 1);
}
