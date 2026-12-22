//! A signature that completes puts the session on new bytes: the signed
//! file. Its sync starts over there, as on a copy opened on that file: the
//! same keys, the same file version, nothing written since, and the records
//! of the file before are refused. The signing reads no key of the bytes it
//! leaves (`packages/engine/main/test/sync-after-signature.test.ts`).
//! Upstream watches `readPageKeys` with `vi.mock`; here the engine's
//! `call-count` probe counts the reads.

mod common;

use common::sync_network::*;
use common::sync_storage::*;
use epdf_engine::error::EngineErrorCode;
use epdf_engine::features::sync::probe;
use epdf_engine::sync::encode_sync_key;
use epdf_engine::sync::types::SyncChange;
use serde_json::{Value, json};

/// Stands in for a signer's CMS: the engine checks its place and size, not
/// who signed.
const FAKE_CMS: [u8; 5] = [0x30, 3, 2, 1, 1];

struct Fixture {
    engine: Engine,
    /// The sync file, with a signature field no one signed.
    file: Vec<u8>,
    page: Value,
}

fn fixture() -> Fixture {
    let engine = Engine::default();
    let made = sync_file(&engine);
    let mut doc = engine.open_copy("sync-after-signature-file", &made.bytes, "author");
    doc.call(json!({ "kind": "forms.createField", "draft": { "kind": "signature", "name": "sig",
        "widgets": [{ "page": made.page, "rect": { "x": 50, "y": 500, "width": 200, "height": 70 } }] } }))
        .expect("the signature field");
    let file = doc.download();
    doc.close();
    probe::reset();
    Fixture { engine, file, page: made.page }
}

impl Fixture {
    fn copy(&self, label: &str, user: &str) -> Doc {
        self.engine.open_copy(label, &self.file, user)
    }
}

/// Sign the file's signature field: the session moves to the signed bytes.
fn sign(doc: &mut Doc) {
    let prepared = doc
        .call(json!({ "kind": "signatures.prepare", "input": { "field": { "kind": "fqn", "name": "sig" } } }))
        .expect("prepare");
    let prepared = &prepared["result"];
    let (completed, _) = doc
        .raw(
            json!({ "kind": "signatures.complete", "input": { "signingId": prepared["signingId"],
                "expectedVersion": prepared["expectedVersion"] } }),
            vec![FAKE_CMS.to_vec()],
        )
        .expect("complete");
    assert_eq!(completed["result"]["status"], "completed", "{completed}");
}

fn find(doc: &mut Doc, page: &Value, test: impl Fn(&Value) -> bool) -> Value {
    doc.list(page)
        .into_iter()
        .find(|a| test(a))
        .expect("the document lacks an annotation the test names")["ref"]
        .clone()
}

fn note_of(doc: &mut Doc, page: &Value) -> Value {
    find(doc, page, |a| a["nm"] == "file-note")
}

fn circle_of(doc: &mut Doc, page: &Value) -> Value {
    find(doc, page, |a| a["subtype"] == "circle")
}

fn contents_at(doc: &mut Doc, page: &Value, key: &str) -> Value {
    doc.shown_at(page, key).map(|shown| shown["contents"].clone()).unwrap_or(Value::Null)
}

fn kind_of(key: &str) -> Value {
    decode(key).to_value()["kind"].clone()
}

fn empty_at(doc: &mut Doc, version: &Value) {
    let snapshot = doc.snapshot().unwrap();
    assert_eq!(serde_json::to_value(&snapshot.base).unwrap(), *version);
    assert!(snapshot.records.is_empty());
    assert!(snapshot.resources.is_empty());
}

/// Writes that leave the signer's table unlike a fresh one: a circle whose
/// key is a name only the records hold, the file's note written three
/// times, the file's square deleted. What `signer` sent for them.
fn edit_before_signing(
    signer: &mut Doc,
    page: &Value,
) -> std::rc::Rc<std::cell::RefCell<Vec<SyncChange>>> {
    let sent = signer.listen();
    signer
        .create(page, json!({ "subtype": "circle", "rect": { "x": 200, "y": 200, "width": 30, "height": 30 }, "nm": null }))
        .unwrap();
    for contents in ["one", "two", "three"] {
        let note = note_of(signer, page);
        signer.update(&note, json!({ "contents": contents })).unwrap();
    }
    let square = find(signer, page, |a| a["subtype"] == "square");
    signer.delete(&square).unwrap();
    assert_eq!(sent.borrow().len(), 5);
    sent
}

fn expect_other_version(error: epdf_engine::error::EngineError) {
    assert_eq!(error.code, EngineErrorCode::Conflict, "{error:?}");
    assert_eq!(error.details.unwrap()["reason"], "other-version");
}

#[test]
// ts: packages/engine/main/test/sync-after-signature.test.ts:170
fn signing_releases_storage_for_the_old_base_the_signed_file_needs_a_fresh_open() {
    let f = fixture();
    let options = OpenOptions { scope: None, ..server_writer("ann") };
    let (mut doc, _, _) =
        open_stored(&f.engine, "stored", Source::Bytes(&f.file), &options, None).unwrap();
    sign(&mut doc);
    // The worker's part: the signing ends the claim (`checkpoint: null`),
    // which the main half answers by releasing storage (`reopen`), and the
    // session's sync waits for a fresh open.
    let checkpoints = doc.sync.take_checkpoints();
    let (last, _) = checkpoints.last().expect("the signing's checkpoint");
    assert_eq!(*last, Value::Null);
    let error = doc.snapshot().unwrap_err();
    assert_eq!(error.details.unwrap()["reason"], "needs-new-base");
}

#[test]
// ts: packages/engine/main/test/sync-after-signature.test.ts:203
fn signing_waits_for_submissions_respects_cancellation_and_preserves_retries_on_the_signed_base() {
    let f = fixture();
    let options = OpenOptions { sync: Some(SyncOrder::Server), ..as_user("ann") };
    let mut doc = f.engine.open("waits", Source::Bytes(&f.file), &options).unwrap();
    let page = &f.page;
    let original = doc.version();
    let named = note_of(&mut doc, page);
    let edit = |doc: &mut Doc| doc.update(&named, json!({ "contents": "pending" })).unwrap();
    edit(&mut doc);
    let answer = refuse(&doc.pending().unwrap()[0]);
    let prepare = |doc: &mut Doc| {
        doc.call(json!({ "kind": "signatures.prepare", "input": { "field": { "kind": "fqn", "name": "sig" } } }))
            .map(|prepared| prepared["result"].clone())
    };
    let error = prepare(&mut doc).unwrap_err();
    assert_eq!(error.code, EngineErrorCode::Conflict);
    assert_eq!(error.details.unwrap()["reason"], "pending-submissions");
    assert_eq!(doc.version(), original);
    doc.answer(&answer).unwrap();
    let first = prepare(&mut doc).unwrap();
    doc.call(json!({ "kind": "signatures.cancel", "signingId": first["signingId"] })).unwrap();
    let prepared = prepare(&mut doc).unwrap();
    let complete = |doc: &mut Doc| {
        let (completed, _) = doc
            .raw(
                json!({ "kind": "signatures.complete", "input": { "signingId": prepared["signingId"],
                    "expectedVersion": prepared["expectedVersion"] } }),
                vec![FAKE_CMS.to_vec()],
            )
            .unwrap();
        completed["result"]["status"].clone()
    };
    assert_eq!(complete(&mut doc), "completed");
    expect_other_version(doc.answer(&answer).unwrap_err());
    let signed = doc.version();
    assert_ne!(signed, original);
    assert_eq!(serde_json::to_value(doc.snapshot().unwrap().base).unwrap(), signed);
    edit(&mut doc);
    assert_eq!(complete(&mut doc), "already-completed");
    let pending = doc.pending().unwrap();
    assert_eq!(pending.len(), 1);
    assert_eq!(serde_json::to_value(&pending[0].change.base).unwrap(), signed);
    doc.answer(&refuse(&pending[0])).unwrap();
}

#[test]
fn the_signer_and_a_copy_opened_on_the_signed_file_name_every_annotation_alike_with_nothing_written_since()
 {
    let f = fixture();
    let page = &f.page;
    let mut signer = f.copy("signer", "signer");
    edit_before_signing(&mut signer, page);
    let circle = circle_of(&mut signer, page);
    let circle_before = signer.key_text(&circle);
    assert_eq!(kind_of(&circle_before), "named");
    assert_eq!(signer.snapshot().unwrap().records.len(), 3);

    sign(&mut signer);
    let signed = signer.download();
    let mut fresh = f.engine.open_copy("fresh", &signed, "fresh");

    let version = fresh.version();
    assert_eq!(signer.version(), version);
    empty_at(&mut signer, &version);
    empty_at(&mut fresh, &version);
    // The circle has no name in the signed file: both know it by its ref
    // there.
    let circle = circle_of(&mut signer, page);
    let circle_now = signer.key_text(&circle);
    assert_eq!(kind_of(&circle_now), "base");
    let theirs = circle_of(&mut fresh, page);
    assert_eq!(circle_now, fresh.key_text(&theirs));
    expect_same(&mut [&mut signer, &mut fresh], page, "after the signature");
}

#[test]
fn a_write_on_either_reaches_the_other_whatever_was_written_before_the_signature() {
    let f = fixture();
    let page = &f.page;
    let mut signer = f.copy("signer", "signer");
    let from_signer = edit_before_signing(&mut signer, page);
    sign(&mut signer);
    let signed = signer.download();
    let mut fresh = f.engine.open_copy("fresh", &signed, "fresh");
    let from_fresh = fresh.listen();
    let before = from_signer.borrow().len();

    // The note's first record on the signed file: the signer wrote it three
    // times before, on the file that is gone.
    let note = note_of(&mut fresh, page);
    let note_key = fresh.key_text(&note);
    fresh.update(&note, json!({ "contents": "from fresh" })).unwrap();
    let change = from_fresh.borrow()[0].clone();
    let from_note = signer.apply_change(&change).unwrap();
    let applied: Vec<String> =
        from_note.applied.iter().map(|r| encode_sync_key(r.key().unwrap())).collect();
    assert_eq!(applied, vec![note_key.clone()]);
    assert_eq!(contents_at(&mut signer, page, &note_key), "from fresh");

    // The circle the signer made before, written on the signed file.
    let circle = circle_of(&mut signer, page);
    let circle_key = signer.key_text(&circle);
    signer.update(&circle, json!({ "contents": "from the signer" })).unwrap();
    assert_eq!(from_signer.borrow().len(), before + 1);
    let last = from_signer.borrow().last().unwrap().clone();
    assert_eq!(serde_json::to_value(&last.base).unwrap(), fresh.version());
    let from_circle = fresh.apply_change(&last).unwrap();
    let applied: Vec<String> =
        from_circle.applied.iter().map(|r| encode_sync_key(r.key().unwrap())).collect();
    assert_eq!(applied, vec![circle_key.clone()]);
    assert_eq!(contents_at(&mut fresh, page, &circle_key), "from the signer");
    assert_eq!(fresh.list(page).iter().filter(|a| a["subtype"] == "circle").count(), 1);

    expect_same(&mut [&mut signer, &mut fresh], page, "after a write on each");
}

#[test]
fn the_records_of_the_file_before_the_signature_are_refused_by_the_signer_too() {
    let f = fixture();
    let page = &f.page;
    let mut signer = f.copy("signer", "signer");
    let mut other = f.copy("other", "other");
    let from_other = other.listen();
    let note = note_of(&mut other, page);
    other.update(&note, json!({ "contents": "from other" })).unwrap();
    let from_signer = edit_before_signing(&mut signer, page);
    let snapshot_before = signer.snapshot().unwrap();

    sign(&mut signer);
    let signed = signer.download();
    let mut fresh = f.engine.open_copy("fresh", &signed, "fresh");
    let other_change = from_other.borrow()[0].clone();
    let signer_change = from_signer.borrow()[0].clone();
    for doc in [&mut signer, &mut fresh] {
        expect_other_version(doc.apply_change(&other_change).unwrap_err());
        expect_other_version(doc.apply_change(&signer_change).unwrap_err());
        expect_other_version(doc.apply_snapshot(&snapshot_before).unwrap_err());
    }
    // Nothing was applied on either.
    expect_same(&mut [&mut signer, &mut fresh], page, "after the refusals");
    // And the signed file's records, by a copy of the file before.
    let note = note_of(&mut signer, page);
    signer.update(&note, json!({ "contents": "signed" })).unwrap();
    let last = from_signer.borrow().last().unwrap().clone();
    expect_other_version(other.apply_change(&last).unwrap_err());
    let note = note_of(&mut other, page);
    let key = other.key_text(&note);
    assert_eq!(contents_at(&mut other, page, &key), "from other");
}

#[test]
fn a_file_opened_with_a_saved_layer_then_signed_the_signed_file_holds_the_layer_and_its_version_names_no_layer()
 {
    let f = fixture();
    let page = &f.page;
    let mut maker = f
        .engine
        .open("layer-maker", Source::Layer { base: &f.file, layer: None }, &as_user("maker"))
        .unwrap();
    maker
        .create(page, json!({ "subtype": "text", "rect": icon_rect(100.0, 100.0), "contents": "from the layer", "nm": "layer-note" }))
        .unwrap();
    let layer = maker.download_layer();
    maker.close();

    let mut signer = f
        .engine
        .open(
            "layered-signer",
            Source::Layer { base: &f.file, layer: Some(&layer) },
            &as_user("signer"),
        )
        .unwrap();
    let hash = resource_id(&layer).trim_start_matches("sha256-").to_owned();
    let mut expected = signer.version();
    expected["layerSha256"] = json!(hash);
    assert_eq!(serde_json::to_value(&signer.snapshot().unwrap().base).unwrap(), expected);

    sign(&mut signer);
    let signed = signer.download();
    let mut fresh = f.engine.open_copy("fresh", &signed, "fresh");
    let base = serde_json::to_value(&signer.snapshot().unwrap().base).unwrap();
    assert_eq!(base, fresh.version());
    assert!(base.get("layerSha256").is_none(), "{base}");

    let sent = signer.listen();
    let layer_note = find(&mut signer, page, |a| a["nm"] == "layer-note");
    signer.update(&layer_note, json!({ "contents": "after the signature" })).unwrap();
    let change = sent.borrow()[0].clone();
    assert_eq!(fresh.apply_change(&change).unwrap().applied.len(), 1);
    expect_same(&mut [&mut signer, &mut fresh], page, "after a write on the signed file");
}

#[test]
fn the_signing_reads_no_pages_keys_and_the_next_need_reads_them_from_the_signed_file() {
    let f = fixture();
    let page = &f.page;
    // Signing before the first lookup leaves the page keys unread.
    let mut quiet = f.copy("quiet", "quiet");
    sign(&mut quiet);
    let note = note_of(&mut quiet, page);
    quiet.update(&note, json!({ "contents": "signed" })).unwrap();
    assert_eq!(probe::key_reads(), 1);
    quiet.close();

    // A document whose pages were read: read again, once, after the
    // signature.
    let mut read = f.copy("read", "read");
    let note = note_of(&mut read, page);
    read.key_of(&note).unwrap();
    probe::reset();
    sign(&mut read);
    assert_eq!(probe::key_reads(), 0);
    let note = note_of(&mut read, page);
    let key = read.key_of(&note).unwrap().unwrap().to_value();
    assert_eq!(key["kind"], "named");
    assert_eq!(key["name"], "file-note");
    // Any annotation of the page: a second lookup on a page already read.
    let any = find(&mut read, page, |_| true);
    read.key_of(&any).unwrap();
    assert_eq!(probe::key_reads(), 1);
}
