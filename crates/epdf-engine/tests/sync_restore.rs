//! Restoring a stored generation as a document opens
//! (`packages/engine/main/test/sync-restore.test.ts`), and the worker's
//! checks of who may recover (`sync-recovery.test.ts`).
//!
//! Upstream runs each case on wasm and on native, some through a worker;
//! there is one engine here, and the open's storage is the test: it saves
//! the generation the engine counts and restores it with `sync.restore`.
//! A device's state is what each annotation shows by key, the page's
//! stacking order by key, the queue, the confirmed records, and the hash of
//! the page rendered at 0.6 (upstream's `pixels`).

mod common;

use std::cell::Cell;
use std::rc::Rc;

use common::sync_network::*;
use common::sync_storage::*;
use epdf_engine::error::EngineErrorCode;
use epdf_engine::sync::stringify_sync_change;
use epdf_engine::sync::types::{SyncAnswer, SyncChange, SyncSubmission};
use serde_json::{Value, json};

const ENCRYPTED: &str = "packages/engine/main/test/fixtures/encrypted.pdf";
const CERTIFIED: &str =
    "packages/engine/main/test/fixtures/signature-long-term/ours-certified-p1-b-t.pdf";

fn rect() -> Value {
    json!({ "x": 25, "y": 30, "width": 65, "height": 45 })
}

/// `{ ...refuse(entry), records: entry.change.records, none: [] }`.
fn accept(entry: &SyncSubmission) -> SyncAnswer {
    SyncAnswer { records: entry.change.records.clone(), none: Vec::new(), ..refuse(entry) }
}

/// What a restart must keep (`state`).
#[derive(Debug, PartialEq)]
struct State {
    annotations: Value,
    order: Vec<String>,
    pending: Vec<(String, String)>,
    confirmed: Value,
    pixels: String,
}

fn state(doc: &mut Doc, page: &Value) -> State {
    let annotations = serde_json::to_value(doc.annotations_by_key(page)).unwrap();
    let order = doc.list(page).iter().map(|shown| doc.key_text(&shown["ref"])).collect();
    let (pending, confirmed) = (fingerprints(doc), confirmed(doc));
    State { annotations, order, pending, confirmed, pixels: pixels(doc, page) }
}

/// The SHA-256 of `page` rendered at 0.6 (`pixels`): what an appearance
/// draws, which the annotation list does not carry.
fn pixels(doc: &mut Doc, page: &Value) -> String {
    let request = json!({ "kind": "pages.render", "page": page,
        "options": { "viewport": { "kind": "scale", "scale": 0.6 } } });
    let (_, payloads) = doc.raw(request, Vec::new()).expect("render");
    pdfium::sha256(&payloads[0]).expect("sha256").iter().map(|b| format!("{b:02x}")).collect()
}

fn fingerprints(doc: &mut Doc) -> Vec<(String, String)> {
    doc.pending()
        .expect("pending")
        .iter()
        .map(|entry| {
            let change = stringify_sync_change(&entry.change, Default::default()).unwrap();
            (entry.submission_id.clone(), change)
        })
        .collect()
}

fn confirmed(doc: &mut Doc) -> Value {
    sorted_snapshot(&doc.snapshot().expect("snapshot"))
}

/// `save()`: the generation the engine counts for `ann`.
fn save(doc: &Doc) -> Generation {
    full_checkpoint(doc, "ann", "generation")
}

/// `open(source, checkpoint, userId, scope, password)` with storage that
/// loads `checkpoint`.
fn open(
    engine: &Engine,
    source: Source<'_>,
    checkpoint: Option<&Generation>,
    user_id: &str,
    scope: &[&str],
    password: Option<&str>,
) -> Result<Doc, epdf_engine::error::EngineError> {
    open_as(engine, fresh_id("restore"), source, checkpoint, user_id, scope, password)
}

fn open_as(
    engine: &Engine,
    id: String,
    source: Source<'_>,
    checkpoint: Option<&Generation>,
    user_id: &str,
    scope: &[&str],
    password: Option<&str>,
) -> Result<Doc, epdf_engine::error::EngineError> {
    let options = OpenOptions {
        scope: Some(scope.iter().map(|s| s.to_string()).collect()),
        ..server_writer(user_id)
    };
    let extra = match password {
        Some(password) => json!({ "password": password }),
        None => json!({}),
    };
    open_stored_with(engine, id, source, &options, checkpoint, extra).map(|(doc, _, _)| doc)
}

fn reopen(engine: &Engine, bytes: &[u8], saved: &Generation) -> Doc {
    open(engine, Source::Bytes(bytes), Some(saved), "ann", &["*"], None).expect("reopen")
}

/// A plain copy of `bytes`, as a reader opens a download.
fn plain(engine: &Engine, bytes: &[u8]) -> Doc {
    engine.open("plain", Source::Bytes(bytes), &OpenOptions::default()).expect("open")
}

/// A counter of `onPending` calls, and its handler.
fn sender() -> (Rc<Cell<u32>>, epdf_engine::features::sync::client::SyncPendingHandler) {
    let calls = Rc::new(Cell::new(0));
    let counted = calls.clone();
    (calls, Box::new(move || counted.set(counted.get() + 1)))
}

#[test]
// ts: packages/engine/main/test/sync-restore.test.ts:82
fn the_first_read_restores_an_out_of_order_answer_with_no_synthetic_edits_then_a_late_answer_wins()
{
    let engine = Engine::default();
    let bytes = test_support::fixture(HELLO);
    let mut doc = open(&engine, Source::Bytes(&bytes), None, "ann", &["*"], None).expect("open");
    let page = doc.first_page();
    let created = doc
        .create(&page, json!({ "subtype": "square", "rect": rect(), "contents": "A" }))
        .expect("create");
    doc.update(&created["annotation"]["ref"], json!({ "contents": "B" })).expect("update");
    let pending = doc.pending().expect("pending");
    let [first, second] = &pending[..] else { panic!("two submissions") };
    let row = &second.change.records[0];
    let mut data = row.data_value().expect("data").clone();
    data["contents"] = json!("C");
    let remote = row.with("rev", json!({ "n": 7, "session": "remote" })).with("data", data);
    doc.apply_change(&SyncChange::new(
        first.change.base.clone(),
        "remote".into(),
        vec![remote],
        Default::default(),
    ))
    .expect("apply");
    doc.answer(&accept(second)).expect("accept second");
    let expected = state(&mut doc, &page);
    let saved = save(&doc);
    doc.close();

    let mut again = reopen(&engine, &bytes, &saved);
    let (pending, handler) = sender();
    again.on_pending(handler).expect("onPending");
    assert_eq!(state(&mut again, &page), expected);
    assert_eq!(again.list(&page)[0]["contents"], "B");
    // The restore publishes no change.
    assert!(again.events.borrow().is_empty());
    assert_eq!(pending.get(), 1);
    assert_eq!(save(&again), saved);
    let undo = again.undo(created["meta"]["opId"].as_str().expect("an op id"));
    assert_eq!(undo.expect_err("no undo").code, EngineErrorCode::UndoUnavailable);
    assert_eq!(again.answer(&accept(first)).expect("accept first"), SyncAnswerStatus::Settled);
    let shown = again.list(&page).remove(0);
    assert_eq!(shown["contents"], "C");
    again.update(&shown["ref"], json!({ "contents": "D" })).expect("D");
    let next = again.pending().expect("pending").remove(0);
    let rev = next.change.records[0].rev().expect("a rev");
    assert_eq!(rev.n, 8.0);
    assert_ne!(rev.session, row.rev().expect("a rev").session);
    let mut downloaded = plain(&engine, &again.download());
    assert_eq!(downloaded.list(&page)[0]["contents"], "D");
    assert_eq!(pixels(&mut downloaded, &page), pixels(&mut again, &page));
}

#[test]
// ts: packages/engine/main/test/sync-restore.test.ts:134
fn two_restarts_keep_both_the_visible_replacement_and_the_bytes_needed_for_the_original_retry() {
    let engine = Engine::default();
    let bytes = test_support::fixture(HELLO);
    let mut doc = open(&engine, Source::Bytes(&bytes), None, "ann", &["*"], None).expect("open");
    let page = doc.first_page();
    let annotation = doc
        .create_with(
            &page,
            json!({ "subtype": "file-attachment", "rect": icon_rect(150.0, 150.0), "file": { "name": "A.bin" } }),
            &[("file", &[5, 4, 3])],
            None,
        )
        .expect("create")["annotation"]
        .clone();
    doc.update_with(
        &annotation["ref"],
        json!({ "file": { "name": "B.bin" } }),
        &[("file", &[7, 9, 8])],
    )
    .expect("update");
    let pending = doc.pending().expect("pending");
    let [one, two] = &pending[..] else { panic!("two submissions") };
    doc.answer(&refuse(two)).expect("refuse two");
    let expected = state(&mut doc, &page);
    let file = two.change.records[0].resources()["file"].as_str().expect("a file").to_owned();
    for _ in 0..2 {
        let saved = save(&doc);
        doc.close();
        doc = reopen(&engine, &bytes, &saved);
        assert_eq!(state(&mut doc, &page), expected);
        assert_eq!(doc.export_resources()[&file], [7, 9, 8]);
        assert_eq!(save(&doc), saved);
    }
    assert_eq!(doc.answer(&refuse(one)).expect("refuse one"), SyncAnswerStatus::Settled);
    assert_eq!(doc.answer(&refuse(one)).expect("again"), SyncAnswerStatus::Ignored);
    assert!(doc.list(&page).is_empty());
}

#[test]
// ts: packages/engine/main/test/sync-restore.test.ts:170
fn a_refused_attachment_replacement_restores_the_confirmed_file_dates_after_restart() {
    let engine = Engine::default();
    let bytes = test_support::fixture(HELLO);
    let mut doc = open(&engine, Source::Bytes(&bytes), None, "ann", &["*"], None).expect("open");
    let page = doc.first_page();
    let annotation = doc
        .create_with(
            &page,
            json!({ "subtype": "file-attachment", "rect": icon_rect(150.0, 150.0), "file": { "name": "one.bin" } }),
            &[("file", &[5, 4, 3])],
            None,
        )
        .expect("create")["annotation"]
        .clone();
    let first = doc.pending().expect("pending").remove(0);
    let record = &first.change.records[0];
    let mut data = record.data_value().expect("data").clone();
    assert_eq!(data["subtype"], "file-attachment");
    let dates =
        json!({ "createdAt": "2020-05-04T03:02:01Z", "modifiedAt": "2021-06-05T04:03:02Z" });
    for (field, value) in dates.as_object().unwrap() {
        data["file"][field] = value.clone();
    }
    let confirmed = record.with("rev", json!({ "n": 2, "session": "remote" })).with("data", data);
    doc.answer(&SyncAnswer { records: vec![confirmed], ..accept(&first) }).expect("answer");
    let shown = doc.list(&page).remove(0);
    for (field, value) in dates.as_object().unwrap() {
        assert_eq!(&shown["file"][field], value);
    }
    let before = state(&mut doc, &page);
    doc.update_with(
        &annotation["ref"],
        json!({ "file": { "name": "two.bin" } }),
        &[("file", &[7, 9, 8])],
    )
    .expect("update");
    let edit = doc.pending().expect("pending").remove(0);
    let saved = save(&doc);
    doc.close();
    let mut again = reopen(&engine, &bytes, &saved);
    again.answer(&refuse(&edit)).expect("refuse");
    assert_eq!(state(&mut again, &page), before);
    let mut copy = plain(&engine, &again.download());
    let shown = copy.list(&page).remove(0);
    for (field, value) in dates.as_object().unwrap() {
        assert_eq!(&shown["file"][field], value);
    }
}

/// `a %s restores the file note, popup and reply after two refusals`.
fn restores_the_file_note_popup_and_reply_after_two_refusals(saved_layer: bool) {
    let engine = Engine::default();
    let file = sync_file_turned(&engine, 90);
    let layer = saved_layer.then(|| {
        let mut maker = engine
            .open(
                "maker",
                Source::Layer { base: &file.bytes, layer: None },
                &OpenOptions { scope: Some(vec!["*".into()]), ..OpenOptions::default() },
            )
            .expect("maker");
        maker
            .create(
                &file.page,
                json!({ "subtype": "circle", "rect": rect(), "contents": "in layer" }),
            )
            .expect("circle");
        maker.download_layer()
    });
    let input = || match &layer {
        Some(layer) => Source::Layer { base: &file.bytes, layer: Some(layer) },
        None => Source::Bytes(&file.bytes),
    };
    let mut doc = open(&engine, input(), None, "ann", &["*"], None).expect("open");
    let before = state(&mut doc, &file.page);
    let note = doc.ref_of(&decode(&file.note)).expect("refOf").expect("the note");
    doc.update(&note, json!({ "contents": "local" })).expect("update");
    doc.delete(&note).expect("delete");
    let deleted = state(&mut doc, &file.page);
    let saved = save(&doc);
    doc.close();
    if saved_layer {
        let fresh = open(
            &engine,
            Source::Layer { base: &file.bytes, layer: None },
            Some(&saved),
            "ann",
            &["*"],
            None,
        );
        let error = fresh.err().expect("another version");
        assert_eq!(error.code, EngineErrorCode::Conflict);
        assert_eq!(error.details.expect("details")["reason"], "other-version");
    }
    let mut again = open(&engine, input(), Some(&saved), "ann", &["*"], None).expect("reopen");
    assert_eq!(state(&mut again, &file.page), deleted);
    for entry in again.pending().expect("pending").iter().rev() {
        again.answer(&refuse(entry)).expect("refuse");
    }
    assert_eq!(state(&mut again, &file.page), before);
    let mut copy = plain(&engine, &again.download());
    assert_eq!(pixels(&mut copy, &file.page), before.pixels);
}

#[test]
// ts: packages/engine/main/test/sync-restore.test.ts:213
fn a_rotated_restores_the_file_note_popup_and_reply_after_two_refusals() {
    restores_the_file_note_popup_and_reply_after_two_refusals(false);
}

#[test]
// ts: packages/engine/main/test/sync-restore.test.ts:213
fn a_saved_layer_restores_the_file_note_popup_and_reply_after_two_refusals() {
    restores_the_file_note_popup_and_reply_after_two_refusals(true);
}

#[test]
// ts: packages/engine/main/test/sync-restore.test.ts:262
fn a_file_edit_undone_before_closing_can_still_be_refused_after_reopening() {
    let engine = Engine::default();
    let file = sync_file(&engine);
    let mut doc =
        open(&engine, Source::Bytes(&file.bytes), None, "ann", &["*"], None).expect("open");
    let before = state(&mut doc, &file.page);
    let note = doc.ref_of(&decode(&file.note)).expect("refOf").expect("the note");
    let updated = doc.update(&note, json!({ "contents": "later" })).expect("update");
    doc.undo(updated["meta"]["opId"].as_str().expect("an op id")).expect("undo");
    let saved = save(&doc);
    doc.close();
    let mut again = reopen(&engine, &file.bytes, &saved);
    let queue = again.pending().expect("pending");
    assert_eq!(queue.len(), 2);
    for entry in queue.iter().rev() {
        again.answer(&refuse(entry)).expect("refuse");
    }
    assert_eq!(state(&mut again, &file.page), before);
}

/// `an inline annotation regains its file key and appearance after a
/// refused delete`, on a page whose one annotation is `annotation`, with
/// `rest` the file's objects after the page.
fn regains_its_file_key_and_appearance(annotation: &str, rest: &[&str]) {
    let engine = Engine::default();
    let page_object =
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [{annotation}] >>");
    let mut objects =
        vec!["<< /Type /Catalog /Pages 2 0 R >>", "<< /Type /Pages /Count 1 /Kids [3 0 R] >>"];
    objects.push(&page_object);
    objects.extend_from_slice(rest);
    let bytes = mini_pdf(&objects);
    let mut doc = open(&engine, Source::Bytes(&bytes), None, "ann", &["*"], None).expect("open");
    let page = doc.first_page();
    let before = state(&mut doc, &page);
    let shown = doc.list(&page).remove(0);
    doc.delete(&shown["ref"]).expect("delete");
    let saved = save(&doc);
    doc.close();
    let mut again = reopen(&engine, &bytes, &saved);
    assert!(again.list(&page).is_empty());
    let deletion = again.pending().expect("pending").remove(0);
    again.answer(&refuse(&deletion)).expect("refuse");
    assert_eq!(state(&mut again, &page), before);
}

#[test]
// ts: packages/engine/main/test/sync-restore.test.ts:283
fn an_inline_annotation_regains_its_file_key_and_appearance_after_a_refused_delete() {
    regains_its_file_key_and_appearance(
        "<< /Type /Annot /Subtype /Square /Rect [100 100 150 150] /C [0 0 1] >>",
        &[],
    );
}

/// Not upstream's. Its file's square has no appearance stream, and PDFium
/// draws one regenerated from the dictionary exactly as it draws the
/// original, so its pixel hash cannot tell a re-imported original from a
/// regenerated one. Here the square's own appearance (a red fill) differs
/// from what its dictionary (a blue border) generates, so a restore that
/// regenerates instead of re-importing changes the hash.
#[test]
fn an_inline_annotation_with_its_own_appearance_regains_it_after_a_refused_delete() {
    regains_its_file_key_and_appearance(
        "<< /Type /Annot /Subtype /Square /Rect [100 100 150 150] /C [0 0 1] /AP << /N 4 0 R >> >>",
        &[
            "<< /Type /XObject /Subtype /Form /BBox [0 0 50 50] /Length 26 >>\nstream\n1 0 0 rg 0 0 50 50 re f\nendstream",
        ],
    );
}

#[test]
// ts: packages/engine/main/test/sync-restore.test.ts:306
fn unlock_restores_once_after_a_wrong_password_and_wakes_an_existing_sender() {
    let engine = Engine::default();
    let bytes = test_support::fixture(ENCRYPTED);
    let mut doc =
        open(&engine, Source::Bytes(&bytes), None, "ann", &["*"], Some("5678")).expect("open");
    let page = doc.first_page();
    doc.create(&page, json!({ "subtype": "square", "rect": rect() })).expect("create");
    let before = state(&mut doc, &page);
    let saved = save(&doc);
    doc.close();
    let mut again = reopen(&engine, &bytes, &saved);
    // Upstream's sender listens before the unlock; a locked document here
    // refuses the listener (the main half's part, with the viewer's
    // sender). The worker's part: one restore, at the right unlock, that
    // answers the waiting submission.
    let wrong = unlock_stored(&mut again, "incorrect", None, Some(&saved));
    assert_eq!(wrong.expect_err("wrong").code, EngineErrorCode::DocPasswordIncorrect);
    let user = unlock_stored(&mut again, "1234", Some("owner"), Some(&saved));
    assert_eq!(user.expect_err("not the owner's").code, EngineErrorCode::DocPasswordIncorrect);
    let locked = again.call(json!({ "kind": "pages.list" }));
    assert_eq!(locked.expect_err("locked").code, EngineErrorCode::DocPasswordRequired);
    let (_, restored) =
        unlock_stored(&mut again, "5678", Some("owner"), Some(&saved)).expect("unlock");
    assert_eq!(restored, Some(true));
    let again_restored = restore(&mut again, Some(&saved));
    assert_eq!(again_restored.expect_err("once").message, "sync: no restore requested");
    assert_eq!(state(&mut again, &page), before);
    let (late, handler) = sender();
    again.on_pending(handler).expect("onPending");
    assert_eq!(late.get(), 1);
    let first = again.pending().expect("pending").remove(0);
    again.answer(&accept(&first)).expect("accept");
    assert!(again.pending().expect("pending").is_empty());
}

#[test]
// ts: packages/engine/main/test/sync-restore.test.ts:342
fn a_failed_restore_leaves_the_same_id_reusable_and_the_saved_generation_intact() {
    let engine = Engine::default();
    let bytes = test_support::fixture(HELLO);
    let same = || "same".to_owned();
    let open_same = |checkpoint: Option<&Generation>, user: &str, scope: &[&str], bytes: &[u8]| {
        open_as(&engine, same(), Source::Bytes(bytes), checkpoint, user, scope, None)
    };
    let mut doc = open_same(None, "ann", &["*"], &bytes).expect("open");
    let page = doc.first_page();
    doc.create(&page, json!({ "subtype": "square", "rect": rect() })).expect("create");
    let before = state(&mut doc, &page);
    let saved = save(&doc);
    let copy = saved.clone();
    doc.close();
    drop(doc);
    let code = |opened: Result<Doc, epdf_engine::error::EngineError>| {
        let error = opened.err().expect("refused");
        (error.code, error.details.map(|details| details["reason"].clone()))
    };
    assert_eq!(
        code(open_same(Some(&saved), "other", &["*"], &bytes)).0,
        EngineErrorCode::Forbidden
    );
    assert_eq!(
        code(open_same(Some(&saved), "ann", &["doc.open"], &bytes)).0,
        EngineErrorCode::Forbidden
    );
    let mut newer = saved.clone();
    newer.0["version"] = json!(2);
    assert_eq!(
        code(open_same(Some(&newer), "ann", &["*"], &bytes)),
        (EngineErrorCode::InvalidArg, Some(json!("unsupported-version")))
    );
    let mut extra = saved.clone();
    let mut row = saved.0["effective"][0].clone();
    row["unknown"] = json!(true);
    extra.0["effective"] = json!([row]);
    let error = open_same(Some(&extra), "ann", &["*"], &bytes).err().expect("refused");
    assert_eq!(error.code, EngineErrorCode::InvalidArg);
    assert_eq!(error.details.expect("details")["reason"], "invalid-checkpoint");
    assert!(error.message.contains("unknown field"), "{}", error.message);
    let mut twice = saved.clone();
    let stored = saved.0["pending"].as_array().unwrap();
    twice.0["pending"] = json!([stored.clone(), stored.clone()].concat());
    assert_eq!(
        code(open_same(Some(&twice), "ann", &["*"], &bytes)),
        (EngineErrorCode::InvalidArg, Some(json!("invalid-checkpoint")))
    );
    let mut longer = bytes.clone();
    longer.push(10);
    assert_eq!(
        code(open_same(Some(&saved), "ann", &["*"], &longer)),
        (EngineErrorCode::Conflict, Some(json!("other-version")))
    );
    // Upstream throws from inside the restore once it wrote; here the
    // restore's commit fails after its writes.
    let options = server_writer("ann");
    let (mut failing, answer) = engine
        .open_with(
            same(),
            Source::Bytes(&bytes),
            &options,
            json!({ "recovery": recovery_of(&options) }),
        )
        .expect("open");
    assert!(answer.get("recoveryBase").is_some());
    fail_next_commit(&failing);
    epdf_engine::features::sync::probe::reset();
    assert!(restore(&mut failing, Some(&saved)).is_err());
    // The failure came after the restore wrote, as upstream's injected one
    // does (`expect(restore.apply(this, args)).toBe(true)`).
    assert_eq!(epdf_engine::features::sync::probe::restores(), [true]);
    drop(failing);
    assert_eq!(saved, copy);
    let mut again = open_same(Some(&saved), "ann", &["*"], &bytes).expect("reopen");
    assert_eq!(state(&mut again, &page), before);
}

#[test]
// ts: packages/engine/main/test/sync-restore.test.ts:389
fn the_competing_popup_waits_across_a_restart_and_takes_the_link_when_the_winner_goes() {
    let engine = Engine::default();
    let bytes = test_support::fixture(HELLO);
    let mut doc = open(&engine, Source::Bytes(&bytes), None, "ann", &["*"], None).expect("open");
    let page = doc.first_page();
    let note = doc
        .create(
            &page,
            json!({ "subtype": "text", "rect": icon_rect(150.0, 150.0), "contents": "note" }),
        )
        .expect("note");
    doc.create(
        &page,
        json!({ "subtype": "popup", "rect": rect(), "parent": note["annotation"]["ref"], "nm": "first" }),
    )
    .expect("popup");
    let pending = doc.pending().expect("pending");
    let [parent, popup] = &pending[..] else { panic!("two submissions") };
    doc.answer(&accept(parent)).expect("parent");
    doc.answer(&accept(popup)).expect("popup");
    let row = &popup.change.records[0];
    let mut data = row.data_value().expect("data").clone();
    data["nm"] = json!("second");
    let other = row
        .with("key", json!({ "kind": "named", "page": page, "name": "second" }))
        .with("rev", json!({ "n": 7, "session": "remote" }))
        .with("data", data);
    let incoming = |records| {
        SyncChange::new(popup.change.base.clone(), "remote".into(), records, Default::default())
    };
    let applied = doc.apply_change(&incoming(vec![other.clone()])).expect("apply");
    assert_eq!(applied.waiting.len(), 1);
    let before = state(&mut doc, &page);
    let saved = save(&doc);
    doc.close();
    let mut again = reopen(&engine, &bytes, &saved);
    assert_eq!(state(&mut again, &page), before);
    let (sent, handler) = sender();
    again.on_pending(handler).expect("onPending");
    assert_eq!(again.ref_of(other.key().unwrap()).expect("refOf"), None);
    assert_eq!(sent.get(), 0);
    let gone = row
        .with("rev", json!({ "n": 8, "session": "remote" }))
        .with("data", Value::Null)
        .with("resources", json!({}));
    again.apply_change(&incoming(vec![gone])).expect("apply");
    assert_eq!(again.ref_of(row.key().unwrap()).expect("refOf"), None);
    let replacement = again.ref_of(other.key().unwrap()).expect("refOf").expect("shown");
    let listed = again.list(&page);
    assert_eq!(listed.iter().filter(|shown| shown["subtype"] == "popup").count(), 1);
    let text = listed.iter().find(|shown| shown["subtype"] == "text").expect("the note");
    assert_eq!(text["popup"], replacement);
}

#[test]
// ts: packages/engine/main/test/sync-restore.test.ts:446
fn a_parked_open_rechecks_the_writer_at_unlock_and_cannot_expose_the_pdf_on_failure() {
    let engine = Engine::default();
    let bytes = test_support::fixture(ENCRYPTED);
    let locked = || "locked".to_owned();
    let mut doc =
        open_as(&engine, locked(), Source::Bytes(&bytes), None, "ann", &["*"], Some("5678"))
            .expect("open");
    let page = doc.first_page();
    doc.create(&page, json!({ "subtype": "square", "rect": rect() })).expect("create");
    let saved = save(&doc);
    doc.close();
    drop(doc);
    let mut denied =
        open_as(&engine, locked(), Source::Bytes(&bytes), Some(&saved), "other", &["*"], None)
            .expect("parked");
    // The unlock checks the writer again; this one's grants pass, and the
    // stored generation, another writer's, cannot restore. Upstream's main
    // half then stops the handle (`DocNotOpen`); here the opener closes it.
    let unlocked = unlock_stored(&mut denied, "5678", None, Some(&saved));
    assert_eq!(unlocked.expect_err("another writer").code, EngineErrorCode::Forbidden);
    denied.close();
    drop(denied);
    let mut again = open_as(
        &engine,
        locked(),
        Source::Bytes(&bytes),
        Some(&saved),
        "ann",
        &["*"],
        Some("5678"),
    )
    .expect("reopen");
    assert_eq!(again.pending().expect("pending").len(), 1);
}

#[test]
// ts: packages/engine/main/test/sync-restore.test.ts:468
fn certification_blocks_recovery_even_under_the_wildcard_grant() {
    let engine = Engine::default();
    let bytes = test_support::fixture(CERTIFIED);
    let opened = open(&engine, Source::Bytes(&bytes), None, "ann", &["*"], None);
    assert_eq!(opened.err().expect("protected").code, EngineErrorCode::ProtectedDocument);
}

/// `a refused %s deletion restores the stack of overlapping confirmed
/// squares`.
fn a_refused_deletion_restores_the_stack(kind: &str) {
    let engine = Engine::default();
    let bytes = test_support::fixture(HELLO);
    let mut doc = open(&engine, Source::Bytes(&bytes), None, "ann", &["*"], None).expect("open");
    let page = doc.first_page();
    let square = |doc: &mut Doc, x: f64, color: &str| {
        let rect = json!({ "x": x, "y": 30, "width": 65, "height": 45 });
        doc.create(&page, json!({ "subtype": "square", "rect": rect, "interiorColor": color }))
            .expect("square")["annotation"]["ref"]
            .clone()
    };
    let bottom = square(&mut doc, 25.0, "#ff0000");
    let middle = square(&mut doc, 42.0, "#00ff00");
    let top = square(&mut doc, 59.0, "#0000ff");
    for entry in doc.pending().expect("pending").iter().rev() {
        doc.answer(&accept(entry)).expect("accept");
    }
    let before = state(&mut doc, &page);
    if kind == "single" {
        doc.delete(&bottom).expect("delete");
    } else {
        let first = if kind == "batch" { &bottom } else { &top };
        doc.apply(json!({ "ops": [
            { "type": "annotations.delete", "ref": first },
            { "type": "annotations.delete", "ref": middle },
        ] }))
        .expect("delete");
    }
    let deletion = doc.pending().expect("pending").remove(0);
    let saved = save(&doc);
    doc.close();
    let mut again = reopen(&engine, &bytes, &saved);
    again.answer(&refuse(&deletion)).expect("refuse");
    assert_eq!(state(&mut again, &page), before);
    let mut copy = plain(&engine, &again.download());
    assert_eq!(pixels(&mut copy, &page), before.pixels);
}

#[test]
// ts: packages/engine/main/test/sync-restore.test.ts:479
fn a_refused_single_deletion_restores_the_stack_of_overlapping_confirmed_squares() {
    a_refused_deletion_restores_the_stack("single");
}

#[test]
// ts: packages/engine/main/test/sync-restore.test.ts:479
fn a_refused_batch_deletion_restores_the_stack_of_overlapping_confirmed_squares() {
    a_refused_deletion_restores_the_stack("batch");
}

#[test]
// ts: packages/engine/main/test/sync-restore.test.ts:479
fn a_refused_reverse_top_pair_deletion_restores_the_stack_of_overlapping_confirmed_squares() {
    a_refused_deletion_restores_the_stack("reverse top pair");
}

#[test]
// ts: packages/engine/main/test/sync-restore.test.ts:532
fn native_recovery_also_works_with_a_file_backed_layer() {
    let engine = Engine::default();
    let base = test_support::fixture_path(HELLO);
    let base = base.to_str().expect("a path");
    let input = || Source::LayerFiles { base, layer: None };
    let mut doc = open(&engine, input(), None, "ann", &["*"], None).expect("open");
    let page = doc.first_page();
    doc.create(&page, json!({ "subtype": "circle", "rect": rect() })).expect("create");
    let before = state(&mut doc, &page);
    let saved = save(&doc);
    doc.close();
    let mut again = open(&engine, input(), Some(&saved), "ann", &["*"], None).expect("reopen");
    assert_eq!(state(&mut again, &page), before);
}

// `sync-recovery.test.ts`: the worker's half of who may recover.

#[test]
// ts: packages/engine/main/test/sync-recovery.test.ts:104
fn only_an_identified_server_writer_with_current_access_can_touch_the_store() {
    let engine = Engine::default();
    let bytes = test_support::fixture(HELLO);
    let open_with = |options: &OpenOptions, recovery: Value| {
        engine
            .open_with(
                fresh_id("recovery"),
                Source::Bytes(&bytes),
                options,
                json!({ "recovery": recovery }),
            )
            .map(|(_, answer)| answer)
    };
    let writer = server_writer("ann");
    let ann = recovery_of(&writer);
    let client = OpenOptions { sync: Some(SyncOrder::Client), ..writer.clone() };
    for (options, recovery) in [
        (&client, ann.clone()),
        (&writer, json!({ "userId": "  ", "scope": ["*"] })),
        (&writer, json!({ "userId": 7, "scope": ["*"] })),
        (&writer, json!({ "userId": "ann" })),
    ] {
        let error = open_with(options, recovery).expect_err("refused");
        assert_eq!(error.code, EngineErrorCode::InvalidArg);
        assert_eq!(error.message, "sync: recovery requires an identified server writer");
    }
    let narrow = open_with(&writer, json!({ "userId": "ann", "scope": ["doc.open"] }));
    let error = narrow.expect_err("refused");
    assert_eq!(error.code, EngineErrorCode::Forbidden);
    // An open that asks for no recovery has no base to restore onto, and
    // nothing to restore.
    let (mut ordinary, answer) = engine
        .open_with(fresh_id("ordinary"), Source::Bytes(&bytes), &writer, json!({}))
        .expect("open");
    assert!(answer.get("recoveryBase").is_none());
    let unasked = restore(&mut ordinary, None).expect_err("no restore asked for");
    assert_eq!(unasked.code, EngineErrorCode::Conflict);
    assert_eq!(unasked.message, "sync: no restore requested");
    let (mut doc, answer, _) =
        open_stored(&engine, "recovery", Source::Bytes(&bytes), &writer, None).expect("open");
    let base = serde_json::to_value(doc.snapshot().expect("snapshot").base).unwrap();
    assert_eq!(answer["recoveryBase"], base);
    // One restore per open.
    assert_eq!(restore(&mut doc, None).expect_err("once").message, "sync: no restore requested");
}

/// `a file denying comments refuses recovery before storage at %s`.
fn a_file_denying_comments_refuses_recovery(at_open: bool) {
    let engine = Engine::default();
    let bytes = test_support::fixture(ENCRYPTED);
    let options = OpenOptions { scope: None, ..server_writer("ann") };
    let password = if at_open { json!({ "password": "1234" }) } else { json!({}) };
    let mut extra = password;
    // The opener sends the scope it opens with: here the default one.
    let scope = epdf_engine::session::authority::DEFAULT_LOCAL_SCOPE;
    extra["recovery"] = json!({ "userId": "ann", "scope": scope });
    let opened = engine.open_with(fresh_id("denying"), Source::Bytes(&bytes), &options, extra);
    let error = if at_open {
        opened.err().expect("refused")
    } else {
        let (mut doc, answer) = opened.expect("parked");
        assert!(answer.get("recoveryBase").is_none());
        let error = unlock_stored(&mut doc, "1234", None, None).expect_err("refused");
        // A failed recovery at unlock leaves no readable session.
        let listed = doc.call(json!({ "kind": "pages.list" }));
        assert_eq!(listed.expect_err("disposed").code, EngineErrorCode::DocNotOpen);
        error
    };
    assert_eq!(error.code, EngineErrorCode::Forbidden);
}

#[test]
// ts: packages/engine/main/test/sync-recovery.test.ts:186
fn a_file_denying_comments_refuses_recovery_before_storage_at_open() {
    a_file_denying_comments_refuses_recovery(true);
}

#[test]
// ts: packages/engine/main/test/sync-recovery.test.ts:186
fn a_file_denying_comments_refuses_recovery_before_storage_at_unlock() {
    a_file_denying_comments_refuses_recovery(false);
}
