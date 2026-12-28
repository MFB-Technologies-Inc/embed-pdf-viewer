#![cfg(feature = "uniffi")]

//! The stamp handle over the test kernel. Its fake engine opens no library
//! bytes, so these pin the handle's own behaviour: listing, unknown ids,
//! arming errors, events and persistence over a fake store. The host tests
//! and the Swift tests cover import over real PDFium.
//!
//! Migrated by hand in Task 13.24.

use std::sync::{Arc, Mutex};

use epdf_ffi::{CancelToken, HostError, KernelThread, PageRef, Point, ViewerError};
use epdf_plugin_annotation::annotation_plugin;
use epdf_plugin_interaction::{InteractionConfig, interaction_plugin};
use epdf_plugin_stamp::ffi::{
    StampAddAssetInput, StampEvent, StampEventListener, StampHandle, StampLibraryStore,
    StoredStampLibrary,
};
use epdf_plugin_stamp::{LocalEngine, STAMP, StampAssetEngine, StampConfig, stamp_plugin};
use futures::executor::block_on;
use plugin_conformance::fake_engine::{AsEngine, FakeEngine};
use plugin_conformance::test_kernel::{Reply, TestKernel, TestSpec, one_document};
use serde_json::{Value, json};

#[derive(Default)]
struct Events(Mutex<Vec<StampEvent>>);

impl StampEventListener for Events {
    fn on_event(&self, event: StampEvent) {
        self.0.lock().unwrap().push(event);
    }
}

#[derive(Default)]
struct Store(Mutex<Vec<StoredStampLibrary>>);

impl StampLibraryStore for Store {
    fn list(&self) -> Result<Vec<StoredStampLibrary>, HostError> {
        Ok(self.0.lock().unwrap().clone())
    }
    fn put(&self, id: String, bytes: Vec<u8>) -> Result<(), HostError> {
        let mut rows = self.0.lock().unwrap();
        rows.retain(|r| r.id != id);
        rows.push(StoredStampLibrary { id, bytes });
        Ok(())
    }
    fn delete(&self, id: String) -> Result<(), HostError> {
        self.0.lock().unwrap().retain(|r| r.id != id);
        Ok(())
    }
}

/// A store whose `list` throws, as a Swift store reading a bad directory would.
struct BrokenStore;

impl StampLibraryStore for BrokenStore {
    fn list(&self) -> Result<Vec<StoredStampLibrary>, HostError> {
        Err(HostError::Failed { detail: "no disk".into() })
    }
    fn put(&self, _: String, _: Vec<u8>) -> Result<(), HostError> {
        Ok(())
    }
    fn delete(&self, _: String) -> Result<(), HostError> {
        Ok(())
    }
}

fn handle() -> (KernelThread<TestKernel>, Arc<StampHandle>, String) {
    let thread = KernelThread::spawn(|_| {
        TestKernel::open(vec![stamp_plugin(StampConfig::default())], one_document())
    })
    .unwrap();
    let post = thread.post();
    let (handle, document_id) = block_on(thread.call(move |k| {
        let cap = k.kernel.capability(&STAMP, None).unwrap();
        (StampHandle::new(cap, post), k.document_id.clone())
    }))
    .unwrap();
    (thread, handle, document_id)
}

fn code(error: &ViewerError) -> Option<&str> {
    match error {
        ViewerError::Kernel { code, .. } => code.as_deref(),
        ViewerError::Closed => None,
    }
}

#[test]
fn a_fresh_workspace_has_no_libraries() {
    let (_thread, stamp, _) = handle();
    assert!(block_on(stamp.libraries(None)).unwrap().is_empty());
    assert!(block_on(stamp.assets(None)).unwrap().is_empty());
    assert!(block_on(stamp.can_import()).unwrap());
}

#[test]
fn unknown_ids_read_as_none() {
    let (_thread, stamp, _) = handle();
    assert!(block_on(stamp.library("nope".into())).unwrap().is_none());
    assert!(block_on(stamp.asset("nope".into())).unwrap().is_none());
    assert!(block_on(stamp.asset_preview("nope".into())).unwrap().is_none());
    assert!(block_on(stamp.read_asset_bytes("nope".into())).unwrap().is_none());
}

#[test]
fn arming_an_unknown_asset_is_refused() {
    let (_thread, stamp, document_id) = handle();
    let error =
        block_on(stamp.arm_asset(document_id.clone(), "nope".into(), None, CancelToken::new()))
            .unwrap_err();
    assert_eq!(code(&error), Some("not-found"), "{error:?}");
    assert!(block_on(stamp.armed_asset(document_id)).unwrap().is_none());
}

#[test]
fn importing_non_pdf_bytes_is_refused() {
    let (_thread, stamp, _) = handle();
    let png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
    let error =
        block_on(stamp.import_library(png, Default::default(), CancelToken::new())).unwrap_err();
    assert_eq!(code(&error), Some("invalid-input"), "{error:?}");
    assert!(block_on(stamp.libraries(None)).unwrap().is_empty());
}

#[test]
fn an_unconfigured_library_write_is_refused_before_open() {
    let (_thread, stamp, _) = handle();
    // No asset engine is configured and the test kernel's engine reports no
    // local brand (`Engine::is_local`), so creating a library's blank PDF is
    // refused before any open; nothing is created.
    let error =
        block_on(stamp.create_library("Mine".into(), Default::default(), CancelToken::new()))
            .unwrap_err();
    assert_eq!(code(&error), Some("unsupported"), "{error:?}");
    assert!(block_on(stamp.libraries(None)).unwrap().is_empty());
}

#[test]
fn an_engine_that_cannot_export_appearances_answers_unsupported() {
    // The fake engine lists every `page.annotations.*` member, so it stands
    // in for one that has none by refusing the export; the host test
    // `create_asset_from_annotations_is_unsupported_natively` covers the
    // native engine, where the member is absent.
    let spec = json!({ "documents": { "a": { "id": "a", "security": { "allows": "*" },
        "services": [],
        "pages": [{ "index": 0, "ref": { "kind": "objectNumber", "objectNumber": 1 },
            "label": null, "size": { "width": 600, "height": 800 }, "rotation": 0 }] } } });
    let thread = KernelThread::spawn(move |_| {
        let spec = TestSpec::new(spec).respond_page("page.annotations.exportAppearance", |_, _| {
            Err(epdf_kernel::Error::engine("NotImplemented", "no appearance export"))
        });
        TestKernel::open(vec![stamp_plugin(StampConfig::default())], spec)
    })
    .unwrap();
    let post = thread.post();
    let (stamp, document_id) = block_on(thread.call(move |k| {
        (StampHandle::new(k.kernel.capability(&STAMP, None).unwrap(), post), k.document_id.clone())
    }))
    .unwrap();
    let error = block_on(stamp.create_asset_from_annotations(
        document_id,
        PageRef { page_object_number: 1 },
        Vec::new(),
        StampAddAssetInput::default(),
        CancelToken::new(),
    ))
    .unwrap_err();
    assert_eq!(code(&error), Some("unsupported"), "{error:?}");
}

#[test]
fn a_cancelled_import_answers_operation_cancelled() {
    let (_thread, stamp, _) = handle();
    let token = CancelToken::new();
    token.cancel();
    let error =
        block_on(stamp.import_library(b"%PDF".to_vec(), Default::default(), token)).unwrap_err();
    assert_eq!(code(&error), Some("operation-cancelled"), "{error:?}");
}

#[test]
fn restore_reads_nothing_from_an_empty_store() {
    let (_thread, stamp, _) = handle();
    let restored = block_on(stamp.restore(Arc::new(Store::default()), CancelToken::new())).unwrap();
    assert!(restored.is_empty());
}

#[test]
fn a_store_that_throws_fails_the_restore_with_its_error() {
    let (_thread, stamp, _) = handle();
    let error = block_on(stamp.restore(Arc::new(BrokenStore), CancelToken::new())).unwrap_err();
    match error {
        ViewerError::Kernel { name, code, detail } => {
            assert_eq!((name.as_str(), code.as_deref()), ("HostError", Some("operation-failed")));
            assert!(detail.contains("no disk"), "{detail}");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn persist_returns_a_registration_that_unregisters_once() {
    let (thread, stamp, _) = handle();
    let registration = block_on(stamp.persist(Arc::new(Store::default()), Vec::new())).unwrap();
    registration.unregister();
    registration.unregister();
    block_on(thread.call(|_| ())).unwrap();
}

#[test]
fn subscribe_and_cancel_do_not_leak() {
    let (thread, stamp, _) = handle();
    let events = Arc::new(Events::default());
    let subscription = stamp.subscribe(events.clone());
    subscription.cancel();
    block_on(thread.call(|_| ())).unwrap();
    assert!(events.0.lock().unwrap().is_empty());
    assert_eq!(Arc::strong_count(&events), 1, "the listener was released");
}

fn page_layout(index: u32, number: u32) -> Value {
    let whole = json!({ "x": 0, "y": 0, "width": 600, "height": 800 });
    json!({
        "index": index, "ref": { "kind": "objectNumber", "objectNumber": number }, "label": null,
        "size": { "width": 600, "height": 800 }, "rotation": 0, "userUnit": 1, "tabOrder": null,
        "pdfCropBox": { "left": 0, "bottom": 0, "right": 600, "top": 800 },
        "boxes": { "media": whole, "crop": whole, "bleed": whole, "trim": whole, "art": whole }
    })
}

/// The engine that opens the stamp library: a PDF of one page, one stamp.
fn library_engine() -> StampAssetEngine {
    let pages = vec![page_layout(0, 100)];
    let listing = json!({ "pageCount": 1, "pages": pages, "namedPages": [] });
    let bytes = |text: &str| epdf_kernel::bytes::Bytes(text.as_bytes().to_vec()).to_json();
    let fake = FakeEngine::new(json!({
        "defaultDocument": "lib",
        "documents": { "lib": { "local": true, "pages": pages, "responses": [
            { "path": "pages.list", "value": listing },
            { "path": "metadata.get", "value": { "title": "Library" } },
            { "path": "pieceInfo.get", "value": null },
            { "path": "pieceInfo.update", "value": {} },
            { "path": "page.pieceInfo.get", "value": null },
            { "path": "page.pieceInfo.update", "value": {} },
            { "path": "pages.setName", "value": { "layout": listing } },
            { "path": "pages.extract", "value": bytes("%PDF-page") },
            { "path": "page.render.image", "value": { "contentType": "image/png",
                "source": { "kind": "bytes", "bytes": bytes("png") } } },
            { "path": "download", "value": bytes("%PDF-library") },
        ] } }
    }));
    StampAssetEngine::Engine(LocalEngine::new(std::rc::Rc::new(AsEngine(fake))))
}

/// A three-page document. Every stamp written to it lands, and `written` hears its page.
fn three_pages(written: impl Fn(u64) + 'static) -> TestSpec {
    TestSpec::new(json!({ "documents": { "a": {
        "id": "a", "security": { "allows": "*" }, "objectNumbers": [10, 11, 12],
        "pages": [page_layout(0, 1), page_layout(1, 2), page_layout(2, 3)]
    } } }))
    .respond("annotations.list", |_| Ok(Reply::value(json!({ "annotations": [] }))))
    .respond("apply", move |args| {
        let meta = json!({ "affectedPages": [], "cacheDelta": null, "opId": "w", "undoable": true });
        let mut items = Vec::new();
        for op in args[0]["ops"].as_array().into_iter().flatten() {
            written(op["page"]["objectNumber"].as_f64().unwrap() as u64);
            items.push(json!({ "type": op["type"], "page": op["page"], "meta": meta, "annotation": {
                "ref": { "kind": "objectNumber", "page": op["page"], "objectNumber": op["objectNumber"] },
                "page": op["page"], "subtype": "stamp", "flags": [],
                "rect": { "x": 0, "y": 0, "width": 200, "height": 100 }
            } }));
        }
        Ok(Reply::value(json!({ "items": items, "meta": meta })))
    })
}

/// Places a stamp on all three pages, `token` cancelled while the first is written when
/// `cancel`. The answer, and the pages written.
fn place_on_three_pages(cancel: bool) -> (Result<usize, ViewerError>, Vec<u64>) {
    let token = CancelToken::new();
    let written: Arc<Mutex<Vec<u64>>> = Arc::default();
    let (log, cancelled) = (written.clone(), token.clone());
    let thread = KernelThread::spawn(move |_| {
        let config =
            StampConfig { asset_engine: Some(Some(library_engine())), ..Default::default() };
        TestKernel::open(
            vec![
                interaction_plugin(InteractionConfig::default()),
                annotation_plugin(None),
                stamp_plugin(config),
            ],
            three_pages(move |page| {
                log.lock().unwrap().push(page);
                if cancel {
                    cancelled.cancel();
                }
            }),
        )
    })
    .unwrap();
    let post = thread.post();
    let (stamp, document_id) = block_on(thread.call(move |k| {
        (StampHandle::new(k.kernel.capability(&STAMP, None).unwrap(), post), k.document_id.clone())
    }))
    .unwrap();
    block_on(stamp.import_library(b"%PDF-1.7\n".to_vec(), Default::default(), CancelToken::new()))
        .unwrap();
    let asset = block_on(stamp.assets(None)).unwrap().remove(0).id;
    let center = Point { x: 100.0, y: 100.0 };
    let placed =
        block_on(stamp.place_asset_on_pages(document_id, asset, None, center, None, None, token));
    // The kernel thread's queue is in order: whatever the call left running is done by now.
    for _ in 0..20 {
        block_on(thread.call(|_| ())).unwrap();
    }
    let written = written.lock().unwrap().clone();
    (placed.map(|batch| batch.applied.len()), written)
}

#[test]
fn placing_on_pages_stamps_every_page() {
    let (placed, written) = place_on_three_pages(false);
    assert_eq!(placed.unwrap(), 3);
    assert_eq!(written, [1, 2, 3]);
}

#[test]
fn a_cancel_stops_placing_on_the_pages_that_are_left() {
    // placement.ts placeAssetOnPages: "A cancel stops the whole batch: what
    // was placed stays placed", and the call rejects `operation-cancelled`.
    let (placed, written) = place_on_three_pages(true);
    assert_eq!(written, [1], "the pages after the cancel are not stamped");
    assert_eq!(code(&placed.unwrap_err()), Some("operation-cancelled"));
}
