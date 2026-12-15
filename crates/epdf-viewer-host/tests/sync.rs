//! `doc.sync` through the native surface (`ViewerHost::sync_*`,
//! `subscribe_sync`): the three checks every wrapper makes (CU-C8), plus
//! the codec round trip and the key lookups.

mod common;

use std::sync::{Arc, Mutex};

use common::{NullDelegate, options};
use epdf_ffi::{CancelToken, ViewerError};
use epdf_viewer_host::sync::{
    SyncApplyOptions, SyncAuthor, SyncChange, SyncChangeListener, SyncDropReason, SyncIdentity,
    parse_sync_change, stringify_sync_change,
};
use epdf_viewer_host::{OpenDocumentOptions, ViewerConfig, ViewerHost};
use futures::executor::block_on;
use serde_json::json;

fn host() -> Arc<ViewerHost> {
    let config =
        ViewerConfig { interaction: true, annotation: Some(String::new()), ..Default::default() };
    let host = ViewerHost::new(config, Arc::new(NullDelegate)).unwrap();
    block_on(host.start()).unwrap();
    host
}

fn open(host: &ViewerHost, sync: bool) -> String {
    let bytes = test_support::fixture(test_support::REPORT);
    block_on(host.open_document(bytes, OpenDocumentOptions { sync, ..options() })).unwrap().id
}

#[derive(Default)]
struct Changes(Mutex<Vec<SyncChange>>);

impl SyncChangeListener for Changes {
    fn on_change(&self, change: SyncChange) {
        self.0.lock().unwrap().push(change);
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
    let listed = block_on(block_on(host.annotation(second)).unwrap().list(None)).unwrap();
    assert!(listed.is_empty());
}
