//! What a server refusal puts back
//! (`packages/engine/main/test/sync-refusal.test.ts`): an edit, a delete, a
//! batch, a popup's link and open flag, a page's order, and the bytes the
//! file came with, as they were before the refused write.
//!
//! Upstream drives the tracker and the change applier inside a job of its
//! own; here every write goes through the document's handle, opened in
//! server order on a fresh layer as upstream opens it. Where upstream throws
//! inside a job after the work, a forced commit failure or a cancel at the
//! job's last check rolls it back here. Upstream reads `originalOf`, spies
//! on `RawAnnotationReader.listOne` and mocks `SyncSubmissions.retain`; here
//! the session's `sync_original_of` and [`probe`] stand in. Upstream runs
//! each case on wasm and native; one engine is both here.

mod common;

use common::sync_network::*;
use epdf_engine::cancel::CancelToken;
use epdf_engine::error::{EngineError, EngineErrorCode};
use epdf_engine::features::sync::client::{SyncApplyOptions, SyncChangeInput};
use epdf_engine::features::sync::probe::{self, HeldOriginal};
use epdf_engine::features::transfer::limits::DEFAULT_BUNDLE_LIMITS;
use epdf_engine::session::document::{CommitFailure, DocumentSession};
use epdf_engine::session::registry::SessionKey;
use epdf_engine::sync::encode_sync_key;
use epdf_engine::sync::types::{
    SyncAnswer, SyncApplyResult, SyncRecord, SyncResources, SyncSnapshot, SyncSubmission,
};
use serde_json::{Value, json};

/// `DEFAULT_BUNDLE_LIMITS.bundleBytes`.
const BUNDLE_BYTES: u64 = DEFAULT_BUNDLE_LIMITS.bundle_bytes;

const NOTE: &str = "/Type /Annot /Subtype /Text /Rect [20 20 40 40] /Contents (base) /MyApp (keep)";
const OTHER: &str = "<< /Type /Annot /Subtype /Text /Rect [60 60 80 80] /Contents (other) >>";
const APPEARANCE: &str = "<< /Type /XObject /Subtype /Form /BBox [0 0 20 20] /Resources <<>> /Length 23 >>\nstream\n0 0 1 rg 0 0 20 20 re f\nendstream";

/// The page every case writes to: object 3, turned 90 degrees, with a note
/// whose appearance is object 6 and another annotation after it
/// (`fixture`).
fn fixture_with(inline: bool, extra: &str, child: &str) -> Vec<u8> {
    let members = if inline { format!("<< {NOTE} >> {OTHER}") } else { "4 0 R 5 0 R".to_owned() };
    let page = format!(
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Rotate 90 /Resources <<>> /Annots [{members}] >>"
    );
    let note = format!("<< {NOTE} /NM (n) /AP << /N 6 0 R >> {extra} >>");
    mini_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
        &page,
        &note,
        child,
        APPEARANCE,
    ])
}

fn fixture() -> Vec<u8> {
    fixture_with(false, "", OTHER)
}

/// The note with a popup, object 5 (`linked`).
fn linked() -> Vec<u8> {
    fixture_with(
        false,
        "/Popup 5 0 R",
        "<< /Type /Annot /Subtype /Popup /Parent 4 0 R /Rect [60 60 160 160] /NM (popup) >>",
    )
}

/// A reply to the note with a private field.
fn with_reply() -> Vec<u8> {
    fixture_with(
        false,
        "",
        "<< /Type /Annot /Subtype /Text /IRT 4 0 R /Rect [60 60 80 80] /MyApp (child) >>",
    )
}

fn update(reference: &Value, contents: &str) -> Value {
    json!({ "type": "annotations.update", "ref": reference, "patch": { "contents": contents } })
}

fn remove(reference: &Value) -> Value {
    json!({ "type": "annotations.delete", "ref": reference })
}

fn latin1(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| b as char).collect()
}

/// One document open on a layer over `base`, as upstream's `open` opens it.
struct Room {
    engine: Engine,
    base: Vec<u8>,
}

impl Room {
    fn new(base: Vec<u8>) -> Self {
        Self { engine: Engine::default(), base }
    }

    /// `open(bytes, layer)`: server order, as `ann`.
    fn open(&self, layer: Option<&[u8]>) -> R {
        let options = OpenOptions {
            sync: Some(SyncOrder::Server),
            user_id: Some("ann".into()),
            display_name: Some("Ann".into()),
            ..OpenOptions::default()
        };
        let mut doc = self
            .engine
            .open("refusal", Source::Layer { base: &self.base, layer }, &options)
            .expect("open");
        let page = doc.first_page();
        R { doc, page }
    }
}

struct R {
    doc: Doc,
    page: Value,
}

/// A write the server has not answered (`write`'s result).
struct Written {
    op_id: String,
    sent: SyncSubmission,
}

impl Written {
    fn records(&self) -> Vec<SyncRecord> {
        self.sent.change.records.clone()
    }

    fn keys(&self) -> Vec<String> {
        self.sent.change.records.iter().map(|row| encode_sync_key(row.key().unwrap())).collect()
    }

    /// The answer to this submission with `records`; with none, a refusal
    /// of every key (`answer`).
    fn answer(&self, records: Vec<SyncRecord>) -> SyncAnswer {
        let mut answer = refuse(&self.sent);
        if !records.is_empty() {
            answer.none.clear();
        }
        answer.records = records;
        answer
    }
}

impl R {
    fn list(&mut self) -> Vec<Value> {
        let page = self.page.clone();
        self.doc.list(&page)
    }

    fn with_session<T>(&self, run: impl FnOnce(&DocumentSession) -> T) -> T {
        let host = self.doc.engine.host.borrow();
        let key = match &self.doc.layer_name {
            Some(layer) => SessionKey::layer(self.doc.id.clone(), layer.clone()),
            None => SessionKey::document(self.doc.id.clone()),
        };
        run(host.sessions().session(&key).expect("the session"))
    }

    /// `exportDict(…, num, ['AP', 'FS'])`, the base read first (`raw`).
    fn raw(&self, object_number: u64) -> Vec<u8> {
        self.with_session(|session| session.raw_dict(object_number as u32)).expect("a dictionary")
    }

    /// `tracker.originalOf(key)`.
    fn original_of(&self, key: &str) -> Option<HeldOriginal> {
        self.with_session(|session| session.sync_original_of(key))
    }

    /// The layer as an artifact (`save`).
    fn save(&mut self) -> Vec<u8> {
        self.doc.download_layer()
    }

    fn pending(&mut self) -> Vec<SyncSubmission> {
        self.doc.pending().expect("pending")
    }

    fn snapshot(&mut self) -> SyncSnapshot {
        self.doc.snapshot().expect("snapshot")
    }

    fn records(&mut self) -> Vec<SyncRecord> {
        self.snapshot().records
    }

    /// `ops` in one change, its payloads beside: the change's result.
    fn try_apply(
        &mut self,
        ops: Vec<Value>,
        payloads: Vec<Vec<u8>>,
        op_id: Option<&str>,
    ) -> Result<Value, EngineError> {
        let mut request =
            json!({ "kind": "document.apply", "change": { "ops": ops }, "actor": self.doc.actor });
        if let Some(op_id) = op_id {
            request["opId"] = json!(op_id);
        }
        Ok(self.doc.raw(request, payloads)?.0["result"].clone())
    }

    /// One write and the submission it queued (`write`).
    fn write_with(
        &mut self,
        ops: Vec<Value>,
        payloads: Vec<Vec<u8>>,
        op_id: Option<&str>,
    ) -> Written {
        let result = self.try_apply(ops, payloads, op_id).expect("the write");
        self.written(result["meta"]["opId"].as_str().unwrap_or_default())
    }

    fn write(&mut self, ops: Vec<Value>) -> Written {
        self.write_with(ops, Vec::new(), None)
    }

    /// The undo of `op_id`, and the submission it queued (`write(record)`).
    fn write_undo(&mut self, op_id: &str) -> Written {
        let result = self.doc.undo(op_id).expect("the undo");
        self.written(result["meta"]["opId"].as_str().unwrap_or_default())
    }

    fn written(&mut self, op_id: &str) -> Written {
        let sent = self.pending().pop().expect("a submission");
        Written { op_id: op_id.to_owned(), sent }
    }

    /// `settle(answer)`: the reply, with `status` and `written`.
    fn try_settle(&mut self, answer: &SyncAnswer) -> Result<Value, EngineError> {
        self.try_settle_with(answer, &CancelToken::never())
    }

    fn try_settle_with(
        &mut self,
        answer: &SyncAnswer,
        cancel: &CancelToken,
    ) -> Result<Value, EngineError> {
        let (request, payloads) = answer_request(answer);
        Ok(self.doc.raw_cancel(request, payloads, cancel)?.0)
    }

    fn settle(&mut self, answer: &SyncAnswer) -> Value {
        self.try_settle(answer).expect("the answer")
    }

    /// `refuse()`: what the refusal wrote, by type.
    fn refuse(&mut self, written: &Written) -> Vec<String> {
        types_of(&self.settle(&written.answer(Vec::new())))
    }

    /// `tracker.apply(records, resources, limits)` in a job of its own.
    fn try_apply_rows(
        &mut self,
        records: Vec<SyncRecord>,
        resources: SyncResources,
        limits: Option<Value>,
    ) -> Result<SyncApplyResult, EngineError> {
        let base = self.snapshot().base;
        let input = SyncChangeInput::Snapshot(SyncSnapshot { base, records, resources });
        let options = SyncApplyOptions { limits, ..SyncApplyOptions::default() };
        self.doc.apply_input(&input, &options)
    }

    fn apply_rows(&mut self, records: Vec<SyncRecord>) {
        self.try_apply_rows(records, SyncResources::default(), None).expect("the apply");
    }

    fn key_text(&mut self, reference: &Value) -> String {
        self.doc.key_text(reference)
    }

    fn fail_next_commit(&self) {
        self.with_session(|session| {
            session.force_commit_failure(CommitFailure::InTransactionCheck)
        });
    }

    /// The run failed at the commit [`Self::fail_next_commit`] armed, after
    /// all of its work, as upstream's job throws after its run.
    #[track_caller]
    fn failed_at_commit<T: std::fmt::Debug>(&self, run: Result<T, EngineError>) {
        let error = run.expect_err("the commit fails");
        assert_eq!(error.message, "the layer transaction is no longer open", "{error:?}");
        assert_eq!(self.with_session(|session| session.pending_commit_failure()), None);
    }
}

/// The `sync.answer` request `answer` makes, and its payloads: as it is,
/// unchecked, so a bad answer reaches the worker.
fn answer_request(answer: &SyncAnswer) -> (Value, Vec<Vec<u8>>) {
    let mut value = json!({
        "format": answer.format,
        "version": answer.version,
        "base": answer.base,
        "submissionId": answer.submission_id,
        "records": answer.records.iter().map(|row| row.as_value().clone()).collect::<Vec<_>>(),
        "none": answer.none.iter().map(|key| key.to_value()).collect::<Vec<_>>(),
    });
    let mut payloads = Vec::new();
    let mut named = serde_json::Map::new();
    for (id, bytes) in &answer.resources {
        named.insert(id.clone(), json!({ "payload": payloads.len() }));
        payloads.push(bytes.clone());
    }
    value["resources"] = Value::Object(named);
    (json!({ "kind": "sync.answer", "opId": fresh_id("answer"), "answer": value }), payloads)
}

/// The type of each change an answer wrote.
fn types_of(reply: &Value) -> Vec<String> {
    reply["written"]
        .as_array()
        .map(|written| {
            written
                .iter()
                .map(|entry| entry["item"]["type"].as_str().unwrap_or_default().to_owned())
                .collect()
        })
        .unwrap_or_default()
}

/// Records equal as JSON, a whole number and its float alike.
#[track_caller]
fn assert_rows(actual: &[SyncRecord], expected: &[SyncRecord]) {
    let rows = |records: &[SyncRecord]| {
        Value::Array(records.iter().map(|row| row.as_value().clone()).collect())
    };
    assert_semantic_eq(&rows(actual), &rows(expected), "records");
}

fn record_with(record: &SyncRecord, edit: impl FnOnce(&mut Value)) -> SyncRecord {
    let mut value = record.as_value().clone();
    edit(&mut value);
    SyncRecord::from_value(value)
}

/// Run `run` cancelled at its first check, then its second, until it
/// answers; each cancelled run must leave `state` as it was. The answer.
fn cancelled_at_every_check<T>(
    r: &mut R,
    state: impl Fn(&mut R) -> Value,
    mut run: impl FnMut(&mut R, &CancelToken) -> Result<T, EngineError>,
) -> T {
    let before = state(r);
    for check in 1.. {
        let cancel = CancelToken::cancelled_at_check(check);
        match run(r, &cancel) {
            Ok(answer) => {
                assert!(check > 1, "never cancelled");
                return answer;
            }
            Err(error) => {
                assert_eq!(error.code, EngineErrorCode::Aborted, "check {check}: {error:?}");
                assert_eq!(state(r), before, "cancelled at check {check}");
            }
        }
    }
    unreachable!()
}

fn restores_a_refused_action_and_keeps_an_independent_edit(source: &str, action: &str) {
    let room = Room::new(fixture_with(source == "inline", "", OTHER));
    let mut doc = room.open(None);
    if source == "layer" {
        let first = doc.list()[0]["ref"].clone();
        doc.write(vec![update(&first, "saved")]);
        let saved = doc.save();
        doc = room.open(Some(&saved));
    }
    let listed = doc.list();
    let (first, second) = (listed[0].clone(), listed[1].clone());
    let before = (source != "inline").then(|| doc.raw(4));
    let edit = action.contains("edit").then(|| doc.write(vec![update(&first["ref"], "pending")]));
    doc.write(vec![update(&second["ref"], "separate")]);
    let other = doc.list()[1].clone();
    let deletion = action.contains("delete").then(|| doc.write(vec![remove(&first["ref"])]));
    if let (Some(edit), Some(_)) = (&edit, &deletion) {
        assert_eq!(doc.refuse(edit), Vec::<String>::new(), "{source} {action}");
    }
    let written = doc.refuse(deletion.as_ref().or(edit.as_ref()).unwrap());
    let expected = if deletion.is_some() { "annotations.restore" } else { "annotations.update" };
    assert_eq!(written, vec![expected], "{source} {action}");
    assert_eq!(doc.list(), vec![first.clone(), other.clone()], "{source} {action}");
    if let Some(before) = before {
        assert_eq!(doc.raw(4), before, "{source} {action}");
    }
    let saved = doc.save();
    assert_eq!(room.open(Some(&saved)).list(), vec![first, other], "{source} {action}");
    assert_eq!(doc.records(), Vec::<SyncRecord>::new(), "{source} {action}");
    assert_eq!(doc.pending().len(), 1, "{source} {action}");
}

#[test]
fn file_restores_a_refused_edit_and_keeps_an_independent_edit() {
    // ts: packages/engine/main/test/sync-refusal.test.ts:152
    restores_a_refused_action_and_keeps_an_independent_edit("file", "edit");
}

#[test]
fn file_restores_a_refused_delete_and_keeps_an_independent_edit() {
    // ts: packages/engine/main/test/sync-refusal.test.ts:152
    restores_a_refused_action_and_keeps_an_independent_edit("file", "delete");
}

#[test]
fn file_restores_a_refused_edit_delete_and_keeps_an_independent_edit() {
    // ts: packages/engine/main/test/sync-refusal.test.ts:152
    restores_a_refused_action_and_keeps_an_independent_edit("file", "edit-delete");
}

#[test]
fn layer_restores_a_refused_edit_and_keeps_an_independent_edit() {
    // ts: packages/engine/main/test/sync-refusal.test.ts:152
    restores_a_refused_action_and_keeps_an_independent_edit("layer", "edit");
}

#[test]
fn layer_restores_a_refused_delete_and_keeps_an_independent_edit() {
    // ts: packages/engine/main/test/sync-refusal.test.ts:152
    restores_a_refused_action_and_keeps_an_independent_edit("layer", "delete");
}

#[test]
fn layer_restores_a_refused_edit_delete_and_keeps_an_independent_edit() {
    // ts: packages/engine/main/test/sync-refusal.test.ts:152
    restores_a_refused_action_and_keeps_an_independent_edit("layer", "edit-delete");
}

#[test]
fn inline_restores_a_refused_edit_and_keeps_an_independent_edit() {
    // ts: packages/engine/main/test/sync-refusal.test.ts:152
    restores_a_refused_action_and_keeps_an_independent_edit("inline", "edit");
}

#[test]
fn inline_restores_a_refused_delete_and_keeps_an_independent_edit() {
    // ts: packages/engine/main/test/sync-refusal.test.ts:152
    restores_a_refused_action_and_keeps_an_independent_edit("inline", "delete");
}

#[test]
fn inline_restores_a_refused_edit_delete_and_keeps_an_independent_edit() {
    // ts: packages/engine/main/test/sync-refusal.test.ts:152
    restores_a_refused_action_and_keeps_an_independent_edit("inline", "edit-delete");
}

#[test]
fn a_refused_creation_leaves_no_original_or_tombstone() {
    // ts: packages/engine/main/test/sync-refusal.test.ts:181
    let room = Room::new(fixture());
    let mut doc = room.open(None);
    let before = doc.list();
    let page = doc.page.clone();
    let create = doc.write(vec![json!({
        "type": "annotations.create",
        "page": page,
        "data": { "subtype": "text", "rect": { "x": 10, "y": 40, "width": 20, "height": 20 }, "contents": "new" },
    })]);
    assert_eq!(doc.original_of(&create.keys()[0]), None);
    doc.refuse(&create);
    assert_eq!(doc.list(), before);
    assert_eq!(doc.records(), Vec::<SyncRecord>::new());
}

#[test]
fn editing_and_confirming_a_single_note_need_no_full_annotation_list() {
    // ts: packages/engine/main/test/sync-refusal.test.ts:201
    let room = Room::new(fixture());
    let mut doc = room.open(None);
    let reference = doc.list()[0]["ref"].clone();
    probe::reset();
    let edit = doc.write(vec![update(&reference, "edit")]);
    doc.settle(&edit.answer(edit.records()));
    assert_eq!(probe::page_lists(), 0);
}

#[test]
fn an_over_budget_transaction_rolls_back_without_losing_an_earlier_capture() {
    // ts: packages/engine/main/test/sync-refusal.test.ts:214
    let room = Room::new(fixture());
    let mut doc = room.open(None);
    let before = doc.list();
    let edit = doc.write(vec![update(&before[0]["ref"], "one")]);
    let key = edit.keys()[0].clone();
    let original = doc.original_of(&key);
    assert!(original.is_some());
    // The submissions alone fit exactly. The pending file original tips the
    // edit over.
    probe::retain_answers_once(BUNDLE_BYTES);
    let refused = doc.try_apply(vec![update(&before[0]["ref"], "two")], Vec::new(), None);
    let refused = refused.unwrap_err();
    assert_eq!(refused.details.as_ref().unwrap()["reason"], "pending-full", "{refused:?}");
    assert_eq!(doc.list()[0]["contents"], "one");
    assert_eq!(doc.pending().len(), 1);
    assert_eq!(doc.original_of(&key), original);
    doc.refuse(&edit);
    assert_eq!(doc.list(), before);
    assert_eq!(doc.original_of(&key), None);
}

fn a_server_delete_keeps_attachments_outside_the_pending_budget(source: &str) {
    let room = Room::new(fixture());
    let mut seed = room.open(None);
    let page = seed.page.clone();
    let parent = seed.list()[0]["ref"].clone();
    for byte in [1u8, 2] {
        let child = seed.write_with(
            vec![json!({
                "type": "annotations.create",
                "page": page,
                "data": {
                    "subtype": "file-attachment",
                    "rect": { "x": 10, "y": 40, "width": 20, "height": 20 },
                    "file": { "name": format!("{byte}.bin") },
                    "reply": { "to": parent },
                },
                "resources": { "file": { "payload": 0 } },
            })],
            vec![vec![byte; 9 * 1024]],
            None,
        );
        seed.settle(&child.answer(child.records()));
    }
    let mut doc = if source == "file" {
        let saved = seed.save();
        room.open(Some(&saved))
    } else {
        seed
    };
    let before = doc.list();
    let attachments: Vec<Value> = before[2..].iter().map(|a| a["ref"].clone()).collect();
    assert_eq!(attachments.len(), 2);
    let keys: Vec<String> = attachments.iter().map(|r| doc.key_text(r)).collect();
    let edit = doc.write(vec![update(&before[0]["ref"], "restored")]);
    let root = edit.records()[0].clone();
    doc.refuse(&edit);
    let mut limits = serde_json::to_value(DEFAULT_BUNDLE_LIMITS).unwrap();
    limits["bundleBytes"] = json!(16 * 1024);
    limits["resources"] = json!(1);
    let limits = Some(limits);
    let snapshot = doc.snapshot();
    assert!(doc.pending().is_empty());
    // Roll back after the native removals and their captures, then retry
    // the identical confirmed revision against the restored layer.
    let deleted = record_with(&root, |row| row["data"] = Value::Null);
    doc.fail_next_commit();
    let failed =
        doc.try_apply_rows(vec![deleted.clone()], SyncResources::default(), limits.clone());
    doc.failed_at_commit(failed);
    assert_eq!(doc.list(), before);
    for key in &keys {
        assert_eq!(doc.original_of(key), None, "{source}");
    }
    assert_eq!(doc.snapshot(), snapshot);
    doc.try_apply_rows(vec![deleted], SyncResources::default(), limits.clone()).unwrap();
    assert_eq!(doc.list().len(), 1);
    assert!(doc.pending().is_empty());
    let held: Vec<HeldOriginal> = keys.iter().map(|key| doc.original_of(key).unwrap()).collect();
    assert!(held.iter().all(|original| original.removed.is_some()), "{held:?}");
    assert_eq!(held[0].positions, held[1].positions);
    // Only the two children wait. The server already confirmed the parent
    // delete.
    assert_eq!(doc.original_of(&encode_sync_key(root.key().unwrap())), None);
    assert_eq!(doc.snapshot().resources, snapshot.resources);

    // Leave room for the edit and its original, but not the hidden files.
    probe::retain_answers_once(BUNDLE_BYTES - 4096);
    doc.write(vec![update(&before[1]["ref"], "unrelated")]);
    assert_eq!(doc.pending().len(), 1);
    let n = root.rev().unwrap().n;
    let newer = record_with(&root, |row| row["rev"]["n"] = json!(n + 1.0));
    doc.try_apply_rows(vec![newer], SyncResources::default(), limits).unwrap();
    for key in &keys {
        assert_eq!(doc.original_of(key), None, "{source}");
    }
    let restored = doc.doc.ref_of(root.key().unwrap()).unwrap();
    assert!(restored.is_some());
    let expected: Vec<Value> = before[2..]
        .iter()
        .map(|child| {
            let mut child = child.clone();
            child["reply"] = json!({ "type": "reply", "to": restored });
            child
        })
        .collect();
    assert_eq!(doc.list()[2..].to_vec(), expected);
    assert_eq!(doc.snapshot().resources, snapshot.resources);
}

#[test]
fn a_server_delete_keeps_confirmed_attachments_outside_the_pending_budget() {
    // ts: packages/engine/main/test/sync-refusal.test.ts:240
    a_server_delete_keeps_attachments_outside_the_pending_budget("confirmed");
}

#[test]
fn a_server_delete_keeps_file_attachments_outside_the_pending_budget() {
    // ts: packages/engine/main/test/sync-refusal.test.ts:240
    a_server_delete_keeps_attachments_outside_the_pending_budget("file");
}

#[test]
fn dropping_a_local_edit_discards_its_capture_with_the_pdf_write() {
    // ts: packages/engine/main/test/sync-refusal.test.ts:321
    let room = Room::new(fixture());
    let mut doc = room.open(None);
    let before = doc.list();
    let key = doc.key_text(&before[0]["ref"]);
    doc.fail_next_commit();
    let failed = doc.try_apply(vec![update(&before[0]["ref"], "cancel")], Vec::new(), None);
    doc.failed_at_commit(failed);
    assert_eq!(doc.list(), before);
    assert_eq!(doc.original_of(&key), None);
    assert_eq!(doc.records(), Vec::<SyncRecord>::new());
    assert!(doc.pending().is_empty());
}

#[test]
fn a_refused_import_removes_the_new_thread_and_leaves_the_existing_one_alone() {
    // ts: packages/engine/main/test/sync-refusal.test.ts:344
    let room = Room::new(linked());
    let mut doc = room.open(None);
    let before = doc.list();
    let (bundle, payloads) = doc.doc.export(None);
    let request = json!({
        "kind": "annotations.import",
        "bundle": bundle,
        "attribution": "stamp",
        "actor": doc.doc.actor,
    });
    doc.doc.raw(request, payloads).expect("the import");
    let imported = doc.written("");
    assert_eq!(doc.list().len(), 4);
    doc.refuse(&imported);
    assert_eq!(doc.list(), before);
    assert_eq!(doc.records(), Vec::<SyncRecord>::new());
}

#[test]
fn a_refused_batch_puts_back_the_first_version_without_the_undo_record() {
    // ts: packages/engine/main/test/sync-refusal.test.ts:366
    let room = Room::new(fixture());
    let mut doc = room.open(None);
    let before = doc.list();
    let reference = before[0]["ref"].clone();
    let batch =
        doc.write(vec![update(&reference, "one"), update(&reference, "two"), remove(&reference)]);
    doc.refuse(&batch);
    assert_eq!(doc.list(), before);
    assert_eq!(doc.records(), Vec::<SyncRecord>::new());
}

#[test]
fn a_cancelled_settlement_leaves_the_edit_and_its_capture_available_to_retry() {
    // ts: packages/engine/main/test/sync-refusal.test.ts:375
    let room = Room::new(fixture());
    let mut doc = room.open(None);
    let before = doc.list();
    let edit = doc.write(vec![update(&before[0]["ref"], "one")]);
    let refusal = edit.answer(Vec::new());
    let state = |doc: &mut R| json!([doc.list(), doc.pending().len()]);
    doc.fail_next_commit();
    let failed = doc.try_settle(&refusal);
    doc.failed_at_commit(failed);
    assert_eq!(doc.list()[0]["contents"], "one");
    cancelled_at_every_check(&mut doc, state, |doc, cancel| doc.try_settle_with(&refusal, cancel));
    assert_eq!(doc.list(), before);
}

#[test]
fn the_first_edit_undone_before_either_answer_needs_no_extra_write() {
    // ts: packages/engine/main/test/sync-refusal.test.ts:390
    let room = Room::new(fixture());
    let mut doc = room.open(None);
    let before = doc.list();
    let edit = doc.write(vec![update(&before[0]["ref"], "one")]);
    let undo = doc.write_undo(&edit.op_id);
    assert_eq!(doc.refuse(&undo), Vec::<String>::new());
    assert_eq!(doc.refuse(&edit), Vec::<String>::new());
    assert_eq!(doc.list(), before);
}

#[test]
fn a_confirmed_row_held_behind_two_edits_wins_even_after_both_are_refused() {
    // ts: packages/engine/main/test/sync-refusal.test.ts:400
    let room = Room::new(fixture());
    let mut doc = room.open(None);
    let reference = doc.list()[0]["ref"].clone();
    let first = doc.write(vec![update(&reference, "one")]);
    let second = doc.write(vec![update(&reference, "two")]);
    let confirmed = record_with(&first.records()[0], |row| {
        row["rev"] = json!({ "n": 9, "session": "remote" });
        row["data"]["contents"] = json!("confirmed");
    });
    doc.apply_rows(vec![confirmed.clone()]);
    assert_eq!(doc.refuse(&second), Vec::<String>::new());
    assert_eq!(doc.list()[0]["contents"], "two");
    doc.refuse(&first);
    assert_eq!(doc.list()[0]["contents"], "confirmed");
    assert_rows(&doc.records(), &[confirmed]);
}

#[test]
fn a_refused_popup_creation_rolls_back_the_shared_open_flag_on_an_existing_note() {
    // ts: packages/engine/main/test/sync-refusal.test.ts:419
    let room = Room::new(fixture());
    let mut doc = room.open(None);
    let before = doc.list();
    let page = doc.page.clone();
    let popup = doc.write(vec![json!({
        "type": "annotations.create",
        "page": page,
        "data": {
            "subtype": "popup",
            "rect": { "x": 100, "y": 100, "width": 80, "height": 80 },
            "parent": before[0]["ref"],
            "open": true,
        },
    })]);
    assert_eq!(popup.keys().len(), 2);
    doc.refuse(&popup);
    assert_eq!(doc.list(), before);
}

#[test]
fn a_restored_popup_takes_the_current_open_flag_and_leaves_its_parent_edit_alone() {
    // ts: packages/engine/main/test/sync-refusal.test.ts:439
    let room = Room::new(linked());
    let mut doc = room.open(None);
    let listed = doc.list();
    let (parent, popup) = (listed[0].clone(), listed[1].clone());
    let deletion = doc.write(vec![remove(&popup["ref"])]);
    doc.write(vec![json!({
        "type": "annotations.update",
        "ref": parent["ref"],
        "patch": { "contents": "separate", "open": true },
    })]);
    doc.refuse(&deletion);
    let listed = doc.list();
    assert_eq!(listed[0]["contents"], "separate");
    assert_eq!(listed[0]["open"], true);
    assert_eq!(listed[0]["popup"], popup["ref"]);
    assert_eq!(listed[0]["modifiedBy"], "ann");
    assert_eq!(listed[1]["open"], true);
    assert_eq!(listed[1]["parent"], parent["ref"]);
}

#[test]
fn two_refused_deletes_keep_page_order_when_their_answers_arrive_in_submission_order() {
    // ts: packages/engine/main/test/sync-refusal.test.ts:456
    let room = Room::new(fixture());
    let mut doc = room.open(None);
    let before = doc.list();
    let first = doc.write(vec![remove(&before[0]["ref"])]);
    let second = doc.write(vec![remove(&before[1]["ref"])]);
    doc.refuse(&first);
    doc.refuse(&second);
    assert_eq!(doc.list(), before);
}

#[test]
fn restoring_a_reply_after_its_parent_returns_preserves_its_private_fields_and_link() {
    // ts: packages/engine/main/test/sync-refusal.test.ts:466
    let room = Room::new(with_reply());
    let mut doc = room.open(None);
    let before = doc.list();
    let edit = doc.write(vec![update(&before[1]["ref"], "pending")]);
    let deletion = doc.write(vec![remove(&before[0]["ref"])]);
    let key = edit.keys()[0].clone();
    let capture = doc.original_of(&key).unwrap().removed;
    assert!(capture.is_some());
    assert_eq!(doc.refuse(&edit), Vec::<String>::new());
    assert_eq!(doc.original_of(&key).unwrap().removed, capture);
    doc.refuse(&deletion);
    assert_eq!(doc.original_of(&key), None);
    assert_eq!(doc.list(), before);
    assert!(latin1(&doc.raw(5)).contains("/MyApp(child)"));
    let saved = doc.save();
    assert_eq!(room.open(Some(&saved)).list(), before);
}

/// A stamp with an 8 by 4 red drawing (`stamp`): its op and payloads.
fn stamp(page: &Value) -> (Vec<Value>, Vec<Vec<u8>>) {
    (
        vec![json!({
            "type": "annotations.create",
            "page": page,
            "data": {
                "subtype": "stamp",
                "rect": { "x": 10, "y": 80, "width": 80, "height": 40 },
                "name": "Approved",
            },
            "resources": { "appearance": { "payload": 0 } },
        })],
        vec![make_png(8, 4, [255, 0, 0, 255])],
    )
}

/// A new blue drawing for the stamp `reference` names (`replaceStamp`).
fn replace_stamp(reference: &Value) -> (Vec<Value>, Vec<Vec<u8>>) {
    (
        vec![json!({
            "type": "annotations.update",
            "ref": reference,
            "patch": {},
            "resources": { "appearance": { "payload": 0 } },
        })],
        vec![make_png(8, 4, [0, 0, 255, 255])],
    )
}

impl R {
    fn write_pair(&mut self, (ops, payloads): (Vec<Value>, Vec<Vec<u8>>)) -> Written {
        self.write_with(ops, payloads, None)
    }
}

#[test]
fn an_answer_settles_one_submission_even_when_a_local_operation_id_is_reused() {
    // ts: packages/engine/main/test/sync-refusal.test.ts:505
    let room = Room::new(fixture());
    let mut doc = room.open(None);
    let reference = doc.list()[0]["ref"].clone();
    // The handle refuses an operation id reused for another change
    // (`IdempotencyKeyReused`), as upstream's `WorkerHost` does too: only
    // upstream's direct tracker call can reuse one. Each write here takes an
    // id of its own, and the answers still settle by submission alone.
    let first = doc.write_with(vec![update(&reference, "one")], Vec::new(), Some("same-1"));
    let second = doc.write_with(vec![update(&reference, "two")], Vec::new(), Some("same-2"));
    assert_ne!(first.sent.submission_id, second.sent.submission_id);
    let op_ids: Vec<String> = doc.pending().iter().map(|s| s.change.op_id.clone()).collect();
    assert_eq!(op_ids, vec!["same-1", "same-2"]);
    assert_eq!(doc.records(), Vec::<SyncRecord>::new());
    let answer = second.answer(second.records());
    let settled = doc.settle(&answer);
    assert_eq!((settled["status"].clone(), types_of(&settled)), (json!("settled"), vec![]));
    let again = doc.settle(&answer);
    assert_eq!((again["status"].clone(), types_of(&again)), (json!("ignored"), vec![]));
    assert_rows(&doc.records(), &second.records());
    let ids: Vec<String> = doc.pending().iter().map(|s| s.submission_id.clone()).collect();
    assert_eq!(ids, vec![first.sent.submission_id.clone()]);
    assert_eq!(doc.refuse(&first), Vec::<String>::new());
    assert!(doc.pending().is_empty());
    assert_eq!(doc.list()[0]["contents"], "two");
    let third = doc.write_with(vec![update(&reference, "three")], Vec::new(), Some("same-3"));
    assert_eq!(doc.settle(&answer)["status"], "ignored");
    assert_eq!(doc.pending()[0].submission_id, third.sent.submission_id);
    assert_rows(&doc.records(), &second.records());
}

#[test]
fn a_cancelled_middle_answer_keeps_the_original_delivery_order_and_every_byte() {
    // ts: packages/engine/main/test/sync-refusal.test.ts:527
    let room = Room::new(fixture());
    let mut doc = room.open(None);
    let reference = doc.list()[0]["ref"].clone();
    doc.write(vec![update(&reference, "one")]);
    let second = doc.write(vec![update(&reference, "two")]);
    doc.write(vec![update(&reference, "three")]);
    let before = doc.pending();
    let answer = second.answer(second.records());
    let state = |doc: &mut R| {
        json!([
            format!("{:?}", doc.pending()),
            format!("{:?}", doc.records()),
            doc.list()[0]["contents"],
        ])
    };
    let expected = state(&mut doc);
    assert_eq!(expected[2], "three");
    // The whole answer runs, then its job is dropped.
    doc.fail_next_commit();
    let failed = doc.try_settle(&answer);
    doc.failed_at_commit(failed);
    assert_eq!(doc.pending(), before);
    assert_eq!(state(&mut doc), expected);
    // And dropped at each check on the way.
    let mut cancels = 0;
    for check in 1.. {
        let cancel = CancelToken::cancelled_at_check(check);
        match doc.try_settle_with(&answer, &cancel) {
            Ok(_) => break,
            Err(error) => {
                assert_eq!(error.code, EngineErrorCode::Aborted, "{error:?}");
                assert_eq!(doc.pending(), before, "cancelled at check {check}");
                assert_eq!(state(&mut doc), expected, "cancelled at check {check}");
                cancels += 1;
            }
        }
    }
    assert!(cancels > 0, "never cancelled");
}

#[test]
fn a_corrupt_deferred_row_a_wrong_base_or_a_partial_decision_cannot_settle_a_batch() {
    // ts: packages/engine/main/test/sync-refusal.test.ts:545
    let room = Room::new(fixture());
    let mut doc = room.open(None);
    let listed = doc.list();
    let (a, b) = (listed[0]["ref"].clone(), listed[1]["ref"].clone());
    let first = doc.write(vec![update(&a, "one"), update(&b, "other")]);
    doc.write(vec![update(&a, "two")]);
    let before = doc.pending();
    let visible = doc.list();
    let answer = first.answer(first.records());
    let records = first.records();
    let (row, other) = (records[0].clone(), records[1].clone());
    let invalid = record_with(&row, |row| row["data"]["rect"] = json!("bad"));
    let looped = record_with(&row, |row| {
        row["data"]["reply"] = json!({ "type": "reply", "to": row["key"].clone() });
    });
    for bad in [
        vec![row.clone()],
        vec![row.clone(), row.clone()],
        vec![other.clone(), invalid],
        vec![looped, other.clone()],
    ] {
        let mut wrong = answer.clone();
        wrong.records = bad;
        assert!(doc.try_settle(&wrong).is_err());
        assert_eq!(doc.pending(), before);
        assert_eq!(doc.list(), visible);
        assert_eq!(doc.records(), Vec::<SyncRecord>::new());
    }
    let mut wrong = answer.clone();
    wrong.base.layer_sha256 = Some("c".repeat(64));
    assert_eq!(doc.try_settle(&wrong).unwrap_err().code, EngineErrorCode::Conflict);
    assert_eq!(doc.settle(&answer)["status"], "settled");
    assert_eq!(doc.try_settle(&wrong).unwrap_err().code, EngineErrorCode::Conflict);
    assert_rows(&doc.records(), &first.records());
}

#[test]
fn a_server_correction_at_the_provisional_revision_takes_effect_and_is_not_echoed() {
    // ts: packages/engine/main/test/sync-refusal.test.ts:579
    let room = Room::new(fixture());
    let mut doc = room.open(None);
    let reference = doc.list()[0]["ref"].clone();
    let edit = doc.write(vec![update(&reference, "pending")]);
    let confirmed =
        record_with(&edit.records()[0], |row| row["data"]["contents"] = json!("corrected"));
    let result = doc.settle(&edit.answer(vec![confirmed.clone()]));
    assert_eq!(types_of(&result), vec!["annotations.update"]);
    assert_eq!(doc.list()[0]["contents"], "corrected");
    assert!(doc.pending().is_empty());
    assert_rows(&doc.records(), &[confirmed]);
}

#[test]
fn a_confirmed_deletion_is_in_the_snapshot_behind_a_visible_undo() {
    // ts: packages/engine/main/test/sync-refusal.test.ts:591
    let room = Room::new(fixture());
    let mut doc = room.open(None);
    let reference = doc.list()[0]["ref"].clone();
    let deletion = doc.write(vec![remove(&reference)]);
    let undo = doc.write_undo(&deletion.op_id);
    assert_eq!(types_of(&doc.settle(&deletion.answer(deletion.records()))), Vec::<String>::new());
    assert_eq!(doc.list().len(), 2);
    assert_rows(&doc.records(), &deletion.records());
    doc.refuse(&undo);
    assert_eq!(doc.list().len(), 1);
    assert!(doc.pending().is_empty());
}

#[test]
fn a_broadcast_is_confirmed_while_the_submission_stays_pending() {
    // ts: packages/engine/main/test/sync-refusal.test.ts:603
    let room = Room::new(fixture());
    let mut doc = room.open(None);
    let reference = doc.list()[0]["ref"].clone();
    let edit = doc.write(vec![update(&reference, "one")]);
    doc.apply_rows(edit.records());
    assert_eq!(doc.pending().len(), 1);
    assert_rows(&doc.records(), &edit.records());
    assert_eq!(doc.refuse(&edit), Vec::<String>::new());
    assert_eq!(doc.list()[0]["contents"], "one");
}

#[test]
fn pending_copies_can_be_transferred_without_losing_the_drawing_needed_for_an_older_answer() {
    // ts: packages/engine/main/test/sync-refusal.test.ts:613
    let room = Room::new(fixture());
    let mut doc = room.open(None);
    let page = doc.page.clone();
    let first = doc.write_pair(stamp(&page));
    let stamped = doc.list()[2]["ref"].clone();
    let second = doc.write_pair(replace_stamp(&stamped));
    // A copy a caller takes is its own: emptying it leaves the queue's.
    let mut copy = doc.pending();
    for bytes in copy[0].change.resources.values_mut() {
        bytes.clear();
    }
    assert!(copy[0].change.resources.values().all(Vec::is_empty));
    assert_eq!(doc.pending()[0].change, first.sent.change);
    let answer = first.answer(first.records());
    assert_eq!(types_of(&doc.settle(&answer)), Vec::<String>::new());
    let confirmed = doc.snapshot();
    assert_rows(&confirmed.records, &first.records());
    assert_eq!(confirmed.resources, first.sent.change.resources);
    doc.refuse(&second);
    assert!(doc.pending().is_empty());
    assert_eq!(doc.snapshot(), confirmed);
    assert_eq!(doc.settle(&answer)["status"], "ignored");
}

#[test]
fn answers_cannot_borrow_a_different_submissions_bytes_or_supply_a_bad_hash() {
    // ts: packages/engine/main/test/sync-refusal.test.ts:633
    let room = Room::new(fixture());
    let mut doc = room.open(None);
    let page = doc.page.clone();
    let first = doc.write_pair(stamp(&page));
    let stamped = doc.list()[2]["ref"].clone();
    let second = doc.write_pair(replace_stamp(&stamped));
    let answer = second.answer(first.records());
    let id = first.sent.change.resources.keys().next().unwrap().clone();
    assert_eq!(doc.try_settle(&answer).unwrap_err().code, EngineErrorCode::InvalidArg);
    let mut bad = answer.clone();
    bad.resources = [(id, vec![0u8])].into_iter().collect();
    assert_eq!(doc.try_settle(&bad).unwrap_err().code, EngineErrorCode::InvalidArg);
    let applied = doc.try_apply_rows(first.records(), SyncResources::default(), None);
    assert_eq!(applied.unwrap_err().code, EngineErrorCode::InvalidArg);
    assert_eq!(doc.pending().len(), 2);
    let mut borrowed = answer.clone();
    borrowed.resources = first.sent.change.resources.clone();
    assert_eq!(doc.settle(&borrowed)["status"], "settled");
    doc.refuse(&first);
    assert_rows(&doc.records(), &first.records());
}

#[test]
fn a_full_queue_rolls_back_the_edit_and_accepts_the_same_edit_once_a_slot_opens() {
    // ts: packages/engine/main/test/sync-refusal.test.ts:652
    let room = Room::new(fixture());
    let mut doc = room.open(None);
    let reference = doc.list()[0]["ref"].clone();
    let first = doc.write(vec![update(&reference, "0")]);
    for n in 1..1000 {
        doc.try_apply(vec![update(&reference, &n.to_string())], Vec::new(), None).unwrap();
    }
    let refused = doc.try_apply(vec![update(&reference, "retry")], Vec::new(), None).unwrap_err();
    assert_eq!(refused.code, EngineErrorCode::Conflict);
    let details = refused.details.unwrap();
    assert_eq!(details["reason"], "pending-full");
    assert_eq!(details["limit"], "submissions");
    assert_eq!(details["max"], 1000);
    assert_eq!(details["used"], 1001);
    assert_eq!(doc.list()[0]["contents"], "999");
    assert_eq!(doc.pending().len(), 1000);
    doc.refuse(&first);
    doc.try_apply(vec![update(&reference, "retry")], Vec::new(), None).unwrap();
    assert_eq!(doc.pending().len(), 1000);
    assert_eq!(doc.list()[0]["contents"], "retry");
}

#[test]
fn a_refused_replacement_restores_the_last_confirmed_stamp_with_its_drawing() {
    // ts: packages/engine/main/test/sync-refusal.test.ts:681
    let room = Room::new(fixture());
    let mut source = room.open(None);
    let page = source.page.clone();
    let sent = source.write_pair(stamp(&page));
    let mut doc = room.open(None);
    doc.try_apply_rows(sent.records(), sent.sent.change.resources.clone(), None).unwrap();
    let before = doc.snapshot();
    let stamped = doc.list()[2]["ref"].clone();
    let pending = doc.write_pair(replace_stamp(&stamped));
    assert_ne!(pending.records()[0].resources(), before.records[0].resources());
    doc.refuse(&pending);
    assert_eq!(doc.snapshot(), before);
    let saved = doc.save();
    assert_eq!(room.open(Some(&saved)).list(), doc.list());
}

#[test]
fn a_saved_stamp_keeps_its_original_drawing_after_a_replacement_is_refused() {
    // ts: packages/engine/main/test/sync-refusal.test.ts:698
    let room = Room::new(fixture());
    let mut seed = room.open(None);
    let page = seed.page.clone();
    seed.write_pair(stamp(&page));
    let saved = seed.save();
    let mut doc = room.open(Some(&saved));
    let before = doc.list();
    let stamped = before[2]["ref"].clone();
    assert_eq!(stamped["kind"], "objectNumber", "expected an indirect stamp");
    let number = stamped["objectNumber"].as_u64().unwrap();
    let raw = doc.raw(number);
    let replacement = doc.write_pair(replace_stamp(&stamped));
    doc.refuse(&replacement);
    assert_eq!(doc.raw(number), raw);
    assert_eq!(doc.list(), before);
    let saved = doc.save();
    assert_eq!(room.open(Some(&saved)).list(), before);
}

#[test]
fn a_provisional_reply_comes_back_before_its_own_answer_under_its_original_ref() {
    // ts: packages/engine/main/test/sync-refusal.test.ts:713
    let room = Room::new(with_reply());
    let mut doc = room.open(None);
    let before = doc.list();
    let edit = doc.write(vec![update(&before[1]["ref"], "pending")]);
    let deletion = doc.write(vec![remove(&before[0]["ref"])]);
    doc.refuse(&deletion);
    let listed = doc.list();
    assert_eq!(listed[1]["ref"], before[1]["ref"]);
    assert_eq!(listed[1]["contents"], "pending");
    doc.refuse(&edit);
    assert_eq!(doc.list(), before);
    assert!(latin1(&doc.raw(5)).contains("/MyApp(child)"));
}

#[test]
fn a_refused_move_relinks_both_parents_without_changing_their_attribution() {
    // ts: packages/engine/main/test/sync-refusal.test.ts:730
    let note = format!("<< {NOTE} /Popup 5 0 R >>");
    let room = Room::new(mini_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources <<>> /Annots [4 0 R 5 0 R 6 0 R] >>",
        &note,
        "<< /Type /Annot /Subtype /Popup /Parent 4 0 R /Rect [60 60 160 160] /NM (popup) >>",
        OTHER,
    ]));
    let mut doc = room.open(None);
    let before = doc.list();
    let moved = doc.write(vec![json!({
        "type": "annotations.update",
        "ref": before[1]["ref"],
        "patch": { "parent": before[2]["ref"] },
    })]);
    doc.write(vec![update(&before[0]["ref"], "unrelated")]);
    doc.refuse(&moved);
    let listed = doc.list();
    assert_eq!(listed[0]["popup"], before[1]["ref"]);
    assert_eq!(listed[0]["contents"], "unrelated");
    assert_eq!(listed[0]["modifiedBy"], "ann");
    assert_eq!(listed[1..].to_vec(), before[1..].to_vec());
}

#[test]
fn restoring_one_delete_respects_the_order_chosen_before_the_delete() {
    // ts: packages/engine/main/test/sync-refusal.test.ts:754
    let room = Room::new(fixture());
    let mut doc = room.open(None);
    let page = doc.page.clone();
    let reference = doc.list()[1]["ref"].clone();
    doc.try_apply(
        vec![json!({
            "type": "annotations.reorder",
            "page": page,
            "refs": [reference],
            "position": "start",
        })],
        Vec::new(),
        None,
    )
    .unwrap();
    let before = doc.list();
    let deletion = doc.write(vec![remove(&reference)]);
    doc.refuse(&deletion);
    assert_eq!(doc.list(), before);
}

#[test]
fn refusing_a_deletion_of_a_saved_attachment_restores_its_original_bytes() {
    // ts: packages/engine/main/test/sync-refusal.test.ts:771
    let room = Room::new(fixture());
    let mut seed = room.open(None);
    let page = seed.page.clone();
    seed.write_with(
        vec![json!({
            "type": "annotations.create",
            "page": page,
            "data": {
                "subtype": "file-attachment",
                "rect": { "x": 10, "y": 40, "width": 20, "height": 20 },
                "file": { "name": "example.bin" },
            },
            "resources": { "file": { "payload": 0 } },
        })],
        vec![vec![0, 5, 8, 7]],
        None,
    );
    let saved = seed.save();
    let mut doc = room.open(Some(&saved));
    let before = doc.list();
    let attachment = before[2]["ref"].clone();
    assert_eq!(attachment["kind"], "objectNumber", "expected an indirect attachment");
    let number = attachment["objectNumber"].as_u64().unwrap();
    let captured = doc.raw(number);
    let deletion = doc.write(vec![remove(&attachment)]);
    doc.refuse(&deletion);
    assert_eq!(doc.raw(number), captured);
    let saved = doc.save();
    assert_eq!(room.open(Some(&saved)).list(), before);
}

#[test]
fn a_refused_edit_on_a_shared_appearance_preserves_the_other_annotation() {
    // ts: packages/engine/main/test/sync-refusal.test.ts:796
    let room = Room::new(fixture_with(
        false,
        "",
        "<< /Type /Annot /Subtype /Text /Rect [60 60 80 80] /Contents (other) /AP << /N 6 0 R >> >>",
    ));
    let mut doc = room.open(None);
    let before = doc.list();
    let first = doc.write(vec![update(&before[0]["ref"], "pending")]);
    doc.write(vec![update(&before[1]["ref"], "independent")]);
    let other = doc.raw(5);
    doc.refuse(&first);
    assert_eq!(doc.list()[0], before[0]);
    assert_eq!(doc.raw(5), other);
}

#[test]
fn refusing_an_edit_never_brings_back_a_separately_deleted_popup_link() {
    // ts: packages/engine/main/test/sync-refusal.test.ts:813
    let room = Room::new(linked());
    let mut doc = room.open(None);
    let listed = doc.list();
    let (parent, popup) = (listed[0].clone(), listed[1].clone());
    let edit = doc.write(vec![update(&parent["ref"], "pending")]);
    doc.write(vec![remove(&popup["ref"])]);
    doc.refuse(&edit);
    assert!(!latin1(&doc.raw(4)).contains("/Popup"));
    assert_eq!(doc.list()[0]["contents"], "base");
    let saved = doc.save();
    let shown = doc.list();
    assert_eq!(room.open(Some(&saved)).list(), shown);
}

#[test]
fn refusing_a_parent_delete_restores_its_original_popup_under_its_own_key() {
    // ts: packages/engine/main/test/sync-refusal.test.ts:825
    let room = Room::new(linked());
    let mut doc = room.open(None);
    let before = doc.list();
    let raw = doc.raw(5);
    let deletion = doc.write(vec![remove(&before[0]["ref"])]);
    doc.refuse(&deletion);
    assert_eq!(doc.list(), before);
    assert_eq!(doc.raw(5), raw);
    assert_eq!(doc.records(), Vec::<SyncRecord>::new());
}
