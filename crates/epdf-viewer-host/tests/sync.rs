//! `doc.sync` through the native surface (`ViewerHost::sync_*`,
//! `subscribe_sync`): the checks every wrapper makes (CU-C8), plus
//! the codec round trip and the key lookups.

mod common;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use common::{NullDelegate, options};
use epdf_ffi::{CancelToken, ViewerError};
use epdf_plugin_page_edit::ffi::PageEditTurn;
use epdf_viewer_host::sync::{
    SyncAnswer, SyncAnswerOutcome, SyncApplyOptions, SyncAuthor, SyncChange, SyncChangeListener,
    SyncDropReason, SyncIdentity, SyncKey, SyncOrder, SyncPendingListener, SyncRecord,
    SyncSubmission, parse_sync_answer, parse_sync_change, parse_sync_snapshot, split_sync_snapshot,
    stringify_sync_answer, stringify_sync_change, stringify_sync_snapshot,
};
use epdf_viewer_host::{OpenDocumentOptions, OpenSync, ViewerConfig, ViewerHost};
use futures::executor::block_on;
use serde_json::{Value, json};

fn host() -> Arc<ViewerHost> {
    let config = ViewerConfig {
        interaction: true,
        annotation: Some(String::new()),
        page_edit: true,
        ..Default::default()
    };
    let host = ViewerHost::new(config, Arc::new(NullDelegate)).unwrap();
    block_on(host.start()).unwrap();
    host
}

fn open(host: &ViewerHost, sync: bool) -> String {
    let bytes = test_support::fixture(test_support::REPORT);
    let sync = sync.then_some(OpenSync::Client);
    block_on(host.open_document(bytes, OpenDocumentOptions { sync, ..options() })).unwrap().id
}

/// The changes a listener got, and how often it was told of the end.
#[derive(Default)]
struct Changes(Mutex<Vec<SyncChange>>, AtomicUsize);

impl Changes {
    fn ends(&self) -> usize {
        self.1.load(Ordering::SeqCst)
    }
}

impl SyncChangeListener for Changes {
    fn on_change(&self, change: SyncChange) {
        self.0.lock().unwrap().push(change);
    }

    fn on_end(&self) {
        self.1.fetch_add(1, Ordering::SeqCst);
    }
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

/// A square on the first page of `doc`, made through the annotation plugin.
fn draw(host: &ViewerHost, doc: &str) -> epdf_ffi::AnnotationRef {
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
    .unwrap()
}

/// The change a square drawn on `doc` sends.
fn change_of_a_square(host: &ViewerHost, doc: &str) -> (SyncChange, epdf_ffi::AnnotationRef) {
    let changes = Arc::new(Changes::default());
    let subscription = block_on(host.subscribe_sync(doc.to_owned(), changes.clone())).unwrap();
    let square = draw(host, doc);
    subscription.cancel();
    let mut sent = changes.0.lock().unwrap().clone();
    assert_eq!(sent.len(), 1, "one write, one change");
    (sent.remove(0), square)
}

#[test]
fn opt_in_off_answers_sync_disabled() {
    let host = host();
    let doc = open(&host, false);
    let refused = block_on(host.sync_snapshot(doc.clone(), CancelToken::new())).unwrap_err();
    assert_eq!(code(refused).as_deref(), Some("sync-disabled"));
    let listener = Arc::new(Changes::default());
    let Err(refused) = block_on(host.subscribe_sync(doc, listener)) else {
        panic!("a listener on a document without sync");
    };
    assert_eq!(code(refused).as_deref(), Some("sync-disabled"));
}

#[test]
fn a_record_from_one_document_applied_to_a_second_copy_shows_the_annotation() {
    let host = host();
    let (first, second) = (open(&host, true), open(&host, true));
    let (change, square) = change_of_a_square(&host, &first);
    assert_eq!(change.records.len(), 1);
    let key = block_on(host.sync_key_of(first.clone(), square)).unwrap().expect("a key");
    assert_eq!(change.records[0].key.as_ref(), Some(&key));
    assert_eq!(block_on(host.sync_ref_of(second.clone(), key.clone())).unwrap(), None);
    // As the app moves it: through the text form.
    let moved = parse_sync_change(stringify_sync_change(change).unwrap()).unwrap();
    let result = block_on(host.sync_apply(
        second.clone(),
        moved,
        SyncApplyOptions::default(),
        CancelToken::new(),
    ))
    .unwrap();
    assert_eq!(result.applied.len(), 1, "{result:?}");
    assert!(result.dropped.is_empty());
    let shown = block_on(host.sync_ref_of(second.clone(), key)).unwrap().expect("shown");
    let listed = block_on(block_on(host.annotation(second.clone())).unwrap().list(None)).unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].annotation_ref, shown);
    let snapshot = block_on(host.sync_snapshot(second, CancelToken::new())).unwrap();
    assert_eq!(snapshot.records.len(), 1);
}

#[test]
fn an_author_without_rights_is_refused() {
    let host = host();
    let (first, second) = (open(&host, true), open(&host, true));
    let (change, _) = change_of_a_square(&host, &first);
    let reader = SyncAuthor {
        identity: SyncIdentity {
            user_id: "reader".into(),
            display_name: None,
            group_id: None,
            groups: vec![],
        },
        scope: vec!["annotations:update:self".into()],
        name_prefix: None,
    };
    let options = SyncApplyOptions { author: Some(reader), origin: None };
    let result =
        block_on(host.sync_apply(second.clone(), change, options, CancelToken::new())).unwrap();
    assert!(result.applied.is_empty(), "{result:?}");
    assert_eq!(result.dropped.len(), 1);
    assert_eq!(result.dropped[0].reason, SyncDropReason::PermissionDenied);
    assert_eq!(result.dropped[0].author_id.as_deref(), Some("reader"));
    let listed = block_on(block_on(host.annotation(second)).unwrap().list(None)).unwrap();
    assert!(listed.is_empty());
}

#[test]
fn a_drop_of_trusted_input_names_no_author() {
    let host = host();
    let (first, second) = (open(&host, true), open(&host, true));
    let (mut change, _) = change_of_a_square(&host, &first);
    let mut record: Value = serde_json::from_str(&change.records[0].json).unwrap();
    record["rev"]["n"] = json!(0);
    change.records[0].json = record.to_string();
    let options = SyncApplyOptions::default();
    let result = block_on(host.sync_apply(second, change, options, CancelToken::new())).unwrap();
    assert_eq!(result.dropped.len(), 1, "{result:?}");
    assert_eq!(result.dropped[0].reason, SyncDropReason::InvalidRevision);
    assert_eq!(result.dropped[0].author_id, None);
}

/// The changes of writes before the close arrive, then the end, once.
#[test]
fn a_listener_ends_when_its_document_closes() {
    let host = host();
    let (closing, other) = (open(&host, true), open(&host, true));
    let (ended, live, cancelled) =
        (Arc::new(Changes::default()), Arc::new(Changes::default()), Arc::new(Changes::default()));
    let subscription = block_on(host.subscribe_sync(closing.clone(), ended.clone())).unwrap();
    let _live = block_on(host.subscribe_sync(other.clone(), live.clone())).unwrap();
    block_on(host.subscribe_sync(closing.clone(), cancelled.clone())).unwrap().cancel();
    draw(&host, &closing);
    block_on(host.close_document(closing)).unwrap();
    assert_eq!((ended.0.lock().unwrap().len(), ended.ends()), (1, 1));
    assert_eq!(cancelled.ends(), 0, "a cancelled listener hears nothing more");
    subscription.cancel();
    draw(&host, &other);
    assert_eq!((live.0.lock().unwrap().len(), live.ends()), (1, 0), "the other goes on");
    assert_eq!(ended.ends(), 1);
}

#[test]
fn a_snapshot_applied_to_a_second_copy_shows_the_annotation() {
    let host = host();
    let (first, second) = (open(&host, true), open(&host, true));
    let square = draw(&host, &first);
    let key = block_on(host.sync_key_of(first.clone(), square)).unwrap().expect("a key");
    let snapshot = block_on(host.sync_snapshot(first, CancelToken::new())).unwrap();
    let result = block_on(host.sync_apply_snapshot(
        second.clone(),
        snapshot,
        SyncApplyOptions::default(),
        CancelToken::new(),
    ))
    .unwrap();
    assert_eq!(result.applied.len(), 1, "{result:?}");
    assert!(block_on(host.sync_ref_of(second, key)).unwrap().is_some());
}

#[test]
fn the_name_prefix_starts_the_name_of_an_annotation_the_document_makes() {
    let host = host();
    let bytes = test_support::fixture(test_support::REPORT);
    let options = OpenDocumentOptions {
        sync: Some(OpenSync::Client),
        annotation_name_prefix: Some("alice:".into()),
        ..options()
    };
    let doc = block_on(host.open_document(bytes, options)).unwrap().id;
    let square = draw(&host, &doc);
    let Some(SyncKey::Named { name, .. }) = block_on(host.sync_key_of(doc, square)).unwrap() else {
        panic!("a named key");
    };
    assert!(name.starts_with("alice:") && name.len() > "alice:".len(), "{name}");
}

#[test]
fn a_change_of_another_file_and_a_document_whose_pages_changed_are_refused() {
    let host = host();
    let (first, turned) = (open(&host, true), open(&host, true));
    let bytes = test_support::fixture(test_support::COLORS);
    let other =
        block_on(host.open_document(
            bytes,
            OpenDocumentOptions { sync: Some(OpenSync::Client), ..options() },
        ))
        .unwrap()
        .id;
    let (change, _) = change_of_a_square(&host, &first);
    let apply = |doc: &str| {
        let options = SyncApplyOptions::default();
        block_on(host.sync_apply(doc.to_owned(), change.clone(), options, CancelToken::new()))
            .unwrap_err()
    };
    assert_eq!(code(apply(&other)).as_deref(), Some("other-version"));
    let page = block_on(host.pages(turned.clone())).unwrap()[0].page;
    let edit = block_on(host.page_edit(turned.clone())).unwrap();
    block_on(edit.rotate_by(vec![page], PageEditTurn::Clockwise, CancelToken::new())).unwrap();
    assert_eq!(code(apply(&turned)).as_deref(), Some("needs-new-base"));
}

fn open_in(host: &ViewerHost, order: Option<OpenSync>) -> String {
    let bytes = test_support::fixture(test_support::REPORT);
    block_on(host.open_document(bytes, OpenDocumentOptions { sync: order, ..options() }))
        .unwrap()
        .id
}

/// How often a pending listener heard of a submission, and of the end.
#[derive(Default)]
struct Hints(AtomicUsize, AtomicUsize);

impl SyncPendingListener for Hints {
    fn on_pending(&self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }

    fn on_end(&self) {
        self.1.fetch_add(1, Ordering::SeqCst);
    }
}

/// The server's answer that confirms every record of `submission` as sent.
fn confirm(submission: &SyncSubmission) -> SyncAnswer {
    SyncAnswer {
        base: submission.change.base.clone(),
        submission_id: submission.submission_id.clone(),
        records: submission.change.records.clone(),
        none: Vec::new(),
        resources: submission.change.resources.clone(),
    }
}

/// A record's JSON with every number as a float: a record read back from
/// text spells `30` where the engine wrote `30.0`.
fn read(record: &SyncRecord) -> serde_json::Value {
    fn floats(value: &mut serde_json::Value) {
        match value {
            serde_json::Value::Number(n) => *value = json!(n.as_f64().unwrap()),
            serde_json::Value::Array(items) => items.iter_mut().for_each(floats),
            serde_json::Value::Object(map) => map.values_mut().for_each(floats),
            _ => {}
        }
    }
    let mut value = serde_json::from_str(&record.json).unwrap();
    floats(&mut value);
    value
}

fn reads(records: &[SyncRecord]) -> Vec<serde_json::Value> {
    records.iter().map(read).collect()
}

/// An answer to nothing, for calls refused before it is read.
fn an_empty_answer() -> SyncAnswer {
    SyncAnswer {
        base: epdf_viewer_host::sync::SyncBase {
            sha256: "0".repeat(64),
            size_bytes: 1,
            layer_sha256: None,
        },
        submission_id: "nothing".into(),
        records: Vec::new(),
        none: Vec::new(),
        resources: Default::default(),
    }
}

// ts: packages/engine/main/test/sync-opt-in.test.ts:111
#[test]
fn invalid_sync_option_fails_before_opening() {
    use epdf_ffi::KernelThread;
    use epdf_kernel::bytes::Bytes;
    use epdf_kernel::engine::Engine;
    use epdf_viewer_host::engine_worker::EngineWorker;
    use epdf_viewer_host::native_engine::NativeEngine;

    let worker = EngineWorker::spawn();
    let thread =
        KernelThread::spawn(move |post| Ok(NativeEngine::new(worker, post, None))).unwrap();
    for sync in [json!(true), json!(false), json!("peer"), json!(""), json!(1)] {
        let refused = block_on(thread.call(move |engine: &mut NativeEngine| {
            let (tx, rx) = futures::channel::oneshot::channel();
            let bytes = test_support::fixture(test_support::REPORT);
            let input = json!({ "kind": "bytes", "bytes": Bytes(bytes).to_json() });
            engine.open(input, Some(json!({ "sync": sync }))).on_settle(move |opened| {
                let _ = tx.send(
                    opened.as_ref().err().map(|e| (e.code().map(str::to_owned), e.message.clone())),
                );
            });
            rx
        }))
        .unwrap();
        let (code, message) = block_on(refused).unwrap().expect("refused");
        assert_eq!(code.as_deref(), Some("InvalidArg"));
        assert_eq!(message, "sync must be 'client', 'server' or null when specified");
    }
}

// ts: packages/engine/main/test/sync-opt-in.test.ts:193
#[test]
fn javascript_calls_outside_the_chosen_order_report_a_sync_conflict() {
    let host = host();
    for (order, expected) in [
        (OpenSync::Off, None),
        (OpenSync::Client, Some(SyncOrder::Client)),
        (OpenSync::Server, Some(SyncOrder::Server)),
    ] {
        let doc = open_in(&host, Some(order));
        assert_eq!(block_on(host.sync_order(doc.clone())).unwrap(), expected);
        let conflict = |wanted: &str| match expected {
            None => "sync-disabled".to_owned(),
            Some(_) => {
                assert_ne!(
                    Some(wanted),
                    expected.map(|o| if o == SyncOrder::Client { "client" } else { "server" })
                );
                "wrong-sync-order".to_owned()
            }
        };
        if expected != Some(SyncOrder::Client) {
            let Err(refused) =
                block_on(host.subscribe_sync(doc.clone(), Arc::new(Changes::default())))
            else {
                panic!("onChange outside client order");
            };
            assert_eq!(code(refused), Some(conflict("client")));
        }
        if expected != Some(SyncOrder::Server) {
            let Err(refused) =
                block_on(host.subscribe_sync_pending(doc.clone(), Arc::new(Hints::default())))
            else {
                panic!("onPending outside server order");
            };
            assert_eq!(code(refused), Some(conflict("server")));
            let refused = block_on(host.sync_pending(doc.clone(), CancelToken::new())).unwrap_err();
            assert_eq!(code(refused), Some(conflict("server")));
            let refused =
                block_on(host.sync_answer(doc.clone(), an_empty_answer(), CancelToken::new()))
                    .unwrap_err();
            assert_eq!(code(refused), Some(conflict("server")));
        }
        block_on(host.close_document(doc)).unwrap();
    }
}

/// An open that leaves `sync` out keeps none while the viewer has no
/// setting of its own.
#[test]
fn an_open_without_an_order_keeps_no_sync() {
    let host = host();
    let doc = open_in(&host, None);
    assert_eq!(block_on(host.sync_order(doc.clone())).unwrap(), None);
    let refused = block_on(host.sync_snapshot(doc, CancelToken::new())).unwrap_err();
    assert_eq!(code(refused).as_deref(), Some("sync-disabled"));
}

/// Server order through the native surface: an edit waits as a
/// submission, its listener hears of it, and the server's answer settles
/// it once.
#[test]
fn a_server_answer_settles_the_submission_an_edit_left_waiting() {
    let host = host();
    let doc = open_in(&host, Some(OpenSync::Server));
    let hints = Arc::new(Hints::default());
    let live = block_on(host.subscribe_sync_pending(doc.clone(), hints.clone())).unwrap();
    assert!(block_on(host.sync_pending(doc.clone(), CancelToken::new())).unwrap().is_empty());
    draw(&host, &doc);
    assert_eq!(hints.0.load(Ordering::SeqCst), 1, "the commit woke the listener");
    let pending = block_on(host.sync_pending(doc.clone(), CancelToken::new())).unwrap();
    assert_eq!(pending.len(), 1, "{pending:?}");
    assert_eq!(pending[0].change.records.len(), 1);
    // A listener added while it waits hears of it on a later turn.
    let late = Arc::new(Hints::default());
    let _late = block_on(host.subscribe_sync_pending(doc.clone(), late.clone())).unwrap();
    block_on(host.sync_order(doc.clone())).unwrap();
    assert_eq!(late.0.load(Ordering::SeqCst), 1);
    // The answer crosses as text and back.
    let sent = confirm(&pending[0]);
    let answer = parse_sync_answer(stringify_sync_answer(sent.clone()).unwrap()).unwrap();
    assert_eq!(
        (&answer.base, &answer.submission_id, &answer.none, &answer.resources),
        (&sent.base, &sent.submission_id, &sent.none, &sent.resources)
    );
    assert_eq!(reads(&answer.records), reads(&sent.records));
    let settled = block_on(host.sync_answer(doc.clone(), answer.clone(), CancelToken::new()));
    assert_eq!(settled.unwrap(), SyncAnswerOutcome::Settled);
    let again = block_on(host.sync_answer(doc.clone(), answer, CancelToken::new()));
    assert_eq!(again.unwrap(), SyncAnswerOutcome::Ignored);
    assert!(block_on(host.sync_pending(doc.clone(), CancelToken::new())).unwrap().is_empty());
    // In server order the snapshot holds the confirmed rows.
    let snapshot = block_on(host.sync_snapshot(doc.clone(), CancelToken::new())).unwrap();
    assert_eq!(snapshot.records.len(), 1);
    // The listener ends with the document, once; one cancelled hears nothing.
    block_on(host.subscribe_sync_pending(doc.clone(), Arc::new(Hints::default())))
        .unwrap()
        .cancel();
    block_on(host.close_document(doc)).unwrap();
    assert_eq!(hints.1.load(Ordering::SeqCst), 1);
    live.cancel();
    assert_eq!(hints.1.load(Ordering::SeqCst), 1);
}

/// A server's rows are the record: an apply checked as an author is
/// refused in server order (`LocalDocumentSync.apply`).
#[test]
fn a_server_ordered_apply_refuses_an_author() {
    let host = host();
    let first = open(&host, true);
    let (change, _) = change_of_a_square(&host, &first);
    let doc = open_in(&host, Some(OpenSync::Server));
    let author = SyncAuthor {
        identity: SyncIdentity {
            user_id: "bob".into(),
            display_name: None,
            group_id: None,
            groups: Vec::new(),
        },
        scope: vec!["*".into()],
        name_prefix: None,
    };
    let options = SyncApplyOptions { author: Some(author), origin: None };
    let refused = block_on(host.sync_apply(doc, change, options, CancelToken::new())).unwrap_err();
    let ViewerError::Kernel { code, detail, .. } = refused else { panic!("closed") };
    assert_eq!(code.as_deref(), Some("invalid-input"));
    assert_eq!(detail, "sync: server rows must be authoritative");
}

/// A snapshot crosses as text, and splits into parts that each apply.
#[test]
fn a_snapshot_crosses_as_text_and_splits_into_parts() {
    let host = host();
    let doc = open(&host, true);
    draw(&host, &doc);
    let snapshot = block_on(host.sync_snapshot(doc, CancelToken::new())).unwrap();
    let text = stringify_sync_snapshot(snapshot.clone()).unwrap();
    let parsed = parse_sync_snapshot(text).unwrap();
    assert_eq!((&parsed.base, &parsed.resources), (&snapshot.base, &snapshot.resources));
    assert_eq!(reads(&parsed.records), reads(&snapshot.records));
    let parts = split_sync_snapshot(snapshot.clone()).unwrap();
    assert_eq!(parts, vec![snapshot]);
    let refused = parse_sync_snapshot("{}".into()).unwrap_err();
    assert_eq!(code(refused).as_deref(), Some("invalid-input"));
}

/// Every sync reason crosses as its code, from `doc.sync` and from a
/// plugin's write alike (`toPluginError` keeps it only in `details`).
#[test]
fn every_sync_reason_crosses_as_its_code() {
    use epdf_ffi::error::SYNC_REASONS;
    use epdf_kernel::error::to_plugin_error;
    for reason in [
        "wrong-sync-order",
        "pending-submissions",
        "recovery-required",
        "storage-unavailable",
        "storage-timeout",
        "storage-busy",
        "storage-release-failed",
        "no-storage-retry",
        "no-recovery-copy",
        "recovery-copy-timeout",
        "restore-timeout",
        "missing-checkpoint",
        "invalid-checkpoint",
        "mixed-base-change",
        "sync-too-complex",
        "pending-full",
        "stale-checkpoint",
    ] {
        assert!(SYNC_REASONS.contains(&reason), "{reason}");
        let refused = epdf_kernel::Error::engine("Conflict", format!("sync: {reason}"))
            .with("details", json!({ "reason": reason }));
        assert_eq!(code(ViewerError::from(refused.clone())).as_deref(), Some(reason));
        let plugin = to_plugin_error("page-edit", &refused);
        assert_eq!(plugin.code(), Some("operation-failed"), "the plugin surface as upstream");
        assert_eq!(code(ViewerError::from(plugin)).as_deref(), Some(reason));
    }
    // A reason that isn't a sync refusal's stays what `toPluginError` makes it.
    let other = epdf_kernel::Error::engine("InvalidArg", "not cloneable")
        .with("details", json!({ "reason": "not-cloneable" }));
    assert_eq!(code(ViewerError::from(other)).as_deref(), Some("invalid-input"));
}

/// A page edit refused while a submission waits keeps its reason through
/// the page-edit plugin (map-wrappers §1.5).
#[test]
fn a_page_edit_while_a_submission_waits_is_refused_with_pending_submissions() {
    let host = host();
    let doc = open_in(&host, Some(OpenSync::Server));
    draw(&host, &doc);
    let page = block_on(host.pages(doc.clone())).unwrap()[0].page;
    let edit = block_on(host.page_edit(doc)).unwrap();
    let refused = block_on(edit.rotate_by(vec![page], PageEditTurn::Clockwise, CancelToken::new()))
        .unwrap_err();
    assert_eq!(code(refused).as_deref(), Some("pending-submissions"));
}

/// `ViewerConfig.identity` (P-1): every document opens as it, so what it
/// makes is attributed to it, and a scope that names `:self` applies to it.
#[test]
fn the_viewer_identity_attributes_what_a_document_makes() {
    let config = ViewerConfig {
        interaction: true,
        annotation: Some(String::new()),
        identity: Some(SyncIdentity {
            user_id: "alice".into(),
            display_name: Some("Alice".into()),
            group_id: None,
            groups: Vec::new(),
        }),
        ..Default::default()
    };
    let host = ViewerHost::new(config, Arc::new(NullDelegate)).unwrap();
    block_on(host.start()).unwrap();
    let doc = open(&host, true);
    draw(&host, &doc);
    let snapshot = block_on(host.sync_snapshot(doc, CancelToken::new())).unwrap();
    let record: serde_json::Value = serde_json::from_str(&snapshot.records[0].json).unwrap();
    assert_eq!(record["data"]["userId"], "alice", "{record}");
    assert_eq!(record["data"]["author"], "Alice", "{record}");
}

/// A server's rows are checked whole before they go to the worker, author
/// or not (`LocalDocumentSync.apply`: `assertSyncInput(change)`). A change
/// carrying bytes no record names is refused as the change it is; the worker's
/// own check would refuse it later, as a snapshot of its rows.
#[test]
fn a_server_ordered_apply_checks_the_whole_change() {
    let host = host();
    let first = open(&host, true);
    let (mut change, _) = change_of_a_square(&host, &first);
    let id = format!("sha256-{}", "0".repeat(64));
    change.resources.insert(id.clone(), b"bytes no record names".to_vec());
    let refused = block_on(host.sync_apply(
        open_in(&host, Some(OpenSync::Server)),
        change,
        SyncApplyOptions::default(),
        CancelToken::new(),
    ))
    .unwrap_err();
    let ViewerError::Kernel { code, detail, .. } = refused else { panic!("closed") };
    assert_eq!(code.as_deref(), Some("invalid-input"), "{detail}");
    assert_eq!(detail, format!("sync change: resource {id} is named by no record"));
}
