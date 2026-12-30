use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use epdf_ffi::PageRef;
use epdf_ffi::{CancelToken, ResourceStatus, ViewerError};
use epdf_plugin_actions::ffi::sandbox::{
    ActionsJavaScriptConfig, ScriptEngine, ScriptEngineFactory, ScriptEvaluation,
};
use epdf_plugin_actions::ffi::{ActionTreeSource, ActionTrigger};
use epdf_plugin_actions::{ActionNodeStatus, DocumentTriggerEvent, OpenSequence};
use epdf_plugin_commands::ffi::{CommandDefinition, CommandExecuteResult, CommandPanel};
use epdf_plugin_i18n::ffi::{I18nConfig, LocalePack};
use epdf_plugin_metadata::ffi::MetadataPatch;
use epdf_plugin_page_edit::ffi::{PageEditBlankOptions, PageEditPlacement, PageEditTurn};
use epdf_plugin_render::ffi::{RenderConfig, RenderPageOptions, RenderPixelFormat};
use epdf_plugin_search::ffi::{SearchConfig, SearchQuery, SearchResultStatus, SearchStatus};
use epdf_plugin_shell::ffi::ShellOpenOptions;
use epdf_viewer_host::{
    DocumentEvent, DocumentEventListener, DocumentStatus, OpenDocumentOptions, SaveMode,
    ViewerConfig, ViewerDelegate, ViewerHost,
};
use futures::FutureExt;
use futures::executor::block_on;

#[derive(Default)]
struct Delegate;
impl ViewerDelegate for Delegate {
    fn state_changed(&self, _revision: u64) {}
    fn report(&self, _error: ViewerError) {}
}

#[derive(Default)]
struct Events(Mutex<Vec<String>>);
impl DocumentEventListener for Events {
    fn on_event(&self, event: DocumentEvent) {
        self.0.lock().unwrap().push(format!("{event:?}"));
    }
}

fn options() -> OpenDocumentOptions {
    OpenDocumentOptions {
        name: None,
        password: None,
        activate: true,
        sync: None,
        annotation_name_prefix: None,
        sync_storage: None,
    }
}

fn started() -> Arc<ViewerHost> {
    let host = ViewerHost::new(ViewerConfig::default(), Arc::new(Delegate)).unwrap();
    block_on(host.start()).unwrap();
    host
}

#[test]
fn a_document_opens_and_lists_its_pages() {
    let host = started();
    let doc = block_on(host.open_document(test_support::fixture(test_support::REPORT), options()))
        .unwrap();
    assert_eq!(doc.page_count, 14);
    assert_eq!(block_on(host.pages(doc.id)).unwrap().len(), 14);
}

#[test]
fn a_locked_document_opens_as_a_locked_tab() {
    let host = started();
    let doc =
        block_on(host.open_document(test_support::fixture(test_support::ENCRYPTED), options()))
            .unwrap();
    assert_eq!(doc.status, DocumentStatus::Locked, "{doc:?}");
}

#[test]
fn the_password_reaches_the_engine() {
    let host = started();
    let options = OpenDocumentOptions { password: Some("hôtel".into()), ..options() };
    let doc = block_on(host.open_document(test_support::fixture(test_support::ENCRYPTED), options));
    let doc = doc.unwrap();
    assert!(doc.page_count > 0, "{doc:?}");
}

#[test]
fn a_failed_open_lists_its_tab_as_failed_with_the_reason() {
    let host = started();
    // Bytes that are not a PDF fail the open.
    let _ = block_on(host.open_document(b"not a pdf".to_vec(), options())).unwrap_err();
    let documents = block_on(host.documents()).unwrap();
    let [tab] = documents.as_slice() else { panic!("{documents:?}") };
    assert_eq!(tab.status, DocumentStatus::Failed, "{tab:?}");
    let error = tab.error.as_ref().expect("a failed tab without its error");
    assert_eq!(error.capability, "documents", "{error:?}");
    // The engine's words, as the TypeScript's tab says them: bytes open
    // through a memory base (`WorkerHost.openBytesAsLayer`), whose
    // `baseOpenError` says "failed to open base document", and
    // `toPluginError` passes `EngineError.message` on with no code in front.
    assert_eq!(error.message, "failed to open base document", "{error:?}");
}

/// A wrong password parks the document as a locked tab whose prompt says
/// the password was wrong (`LocalEngine.openResult` marks it rejected): it
/// does not fail the open.
#[test]
fn a_wrong_password_parks_the_document_as_a_locked_tab() {
    let host = started();
    let events = Arc::new(Recorded::default());
    let _subscription = host.subscribe_documents(events.clone());
    let wrong = OpenDocumentOptions { password: Some("nope".into()), ..options() };
    let doc = block_on(host.open_document(test_support::fixture(test_support::ENCRYPTED), wrong))
        .unwrap();
    assert_eq!(doc.status, DocumentStatus::Locked, "{doc:?}");
    let locked = events.0.lock().unwrap().clone();
    assert!(
        locked.contains(&DocumentEvent::Locked {
            document_id: doc.id.clone(),
            password_provided: true
        }),
        "{locked:?}"
    );
    // The right password opens it.
    block_on(host.unlock_document(doc.id.clone(), "hôtel".into())).unwrap();
    assert!(!block_on(host.pages(doc.id)).unwrap().is_empty());
}

#[test]
fn an_open_document_lists_as_ready_without_an_error() {
    let host = started();
    block_on(host.open_document(test_support::fixture(test_support::REPORT), options())).unwrap();
    let documents = block_on(host.documents()).unwrap();
    let [tab] = documents.as_slice() else { panic!("{documents:?}") };
    assert_eq!(tab.status, DocumentStatus::Ready, "{tab:?}");
    assert_eq!(tab.error, None);
}

#[test]
fn opening_and_closing_are_observed() {
    let host = started();
    let events = Arc::new(Events::default());
    let _subscription = host.subscribe_documents(events.clone());
    let doc = block_on(host.open_document(test_support::fixture(test_support::REPORT), options()))
        .unwrap();
    block_on(host.close_document(doc.id)).unwrap();
    let seen = events.0.lock().unwrap().join("\n");
    assert!(seen.contains("Opened"), "{seen}");
    assert!(seen.contains("Closed"), "{seen}");
}

/// Every document event, as sent.
#[derive(Default)]
struct Recorded(Mutex<Vec<DocumentEvent>>);
impl DocumentEventListener for Recorded {
    fn on_event(&self, event: DocumentEvent) {
        self.0.lock().unwrap().push(event);
    }
}

#[test]
fn a_failed_open_announces_the_tabs_error_with_its_code() {
    let host = started();
    let events = Arc::new(Recorded::default());
    let _subscription = host.subscribe_documents(events.clone());
    let _ = block_on(host.open_document(b"not a pdf".to_vec(), options())).unwrap_err();
    let tab = block_on(host.documents()).unwrap().remove(0);
    let failed = events.0.lock().unwrap().iter().find_map(|event| match event {
        DocumentEvent::OpenFailed { document_id, error } => {
            Some((document_id.clone(), error.clone()))
        }
        _ => None,
    });
    let (document_id, error) = failed.expect("no OpenFailed event");
    assert_eq!(document_id, tab.id);
    assert_eq!(Some(&error), tab.error.as_ref());
    assert_eq!(error.code, "operation-failed", "{error:?}");
    assert_eq!(error.capability, "documents");
    assert_eq!(error.message, "failed to open base document", "{error:?}");
}

#[test]
fn a_locked_open_says_whether_a_password_was_given() {
    let host = started();
    let events = Arc::new(Recorded::default());
    let _subscription = host.subscribe_documents(events.clone());
    let doc =
        block_on(host.open_document(test_support::fixture(test_support::ENCRYPTED), options()))
            .unwrap();
    let locked = events.0.lock().unwrap().clone();
    assert!(
        locked.contains(&DocumentEvent::Locked { document_id: doc.id, password_provided: false }),
        "{locked:?}"
    );
}

fn kernel_code(error: &ViewerError) -> Option<&str> {
    match error {
        ViewerError::Kernel { code, .. } => code.as_deref(),
        ViewerError::Closed => None,
    }
}

#[test]
fn a_wrong_password_is_permission_denied_with_the_engines_message() {
    let host = started();
    let locked =
        block_on(host.open_document(test_support::fixture(test_support::ENCRYPTED), options()))
            .unwrap();
    let error = block_on(host.unlock_document(locked.id.clone(), "nope".into())).unwrap_err();
    assert_eq!(kernel_code(&error), Some("permission-denied"), "{error:?}");
    // `DocPasswordIncorrect` maps to `permission-denied`, and the message is
    // the engine's own words, as `toPluginError` passes them on (no code in
    // front since Task 14.3).
    assert!(
        matches!(&error, ViewerError::Kernel { detail, .. } if detail == "incorrect document password"),
        "{error:?}"
    );
    // The tab stays locked, its prompt now saying the password was wrong.
    let tab = block_on(host.documents()).unwrap().into_iter().find(|d| d.id == locked.id).unwrap();
    assert_eq!(tab.status, DocumentStatus::Locked);
}

#[test]
fn pages_of_an_unknown_document_are_not_found() {
    let host = started();
    let error = block_on(host.pages("nope".into())).unwrap_err();
    match &error {
        ViewerError::Kernel { name, code, .. } => {
            assert_eq!((name.as_str(), code.as_deref()), ("PluginError", Some("not-found")));
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_capability_refusal_says_why_in_the_plugin_vocabulary() {
    let host = with(ViewerConfig { metadata: true, ..Default::default() });
    let unknown = block_on(host.metadata("nope".into())).map(|_| ()).unwrap_err();
    assert_eq!(kernel_code(&unknown), Some("not-found"), "{unknown:?}");
    let locked =
        block_on(host.open_document(test_support::fixture(test_support::ENCRYPTED), options()))
            .unwrap();
    let error = block_on(host.metadata(locked.id.clone())).map(|_| ()).unwrap_err();
    assert_eq!(kernel_code(&error), Some("not-ready"), "{error:?}");
    let error = block_on(host.search(locked.id)).map(|_| ()).unwrap_err();
    assert_eq!(kernel_code(&error), Some("unsupported"), "{error:?}");
    block_on(host.destroy()).unwrap();
    let error = block_on(host.metadata("nope".into())).map(|_| ()).unwrap_err();
    assert_eq!(kernel_code(&error), Some("instance-closed"), "{error:?}");
}

#[test]
fn save_answers_the_whole_file_in_either_mode_and_it_reopens() {
    let host = started();
    let doc = block_on(host.open_document(test_support::fixture(test_support::REPORT), options()))
        .unwrap();
    for mode in [SaveMode::Incremental, SaveMode::Rewrite] {
        let bytes = block_on(host.save(doc.id.clone(), mode, CancelToken::new())).unwrap();
        assert!(bytes.starts_with(b"%PDF"), "{mode:?}");
        let again = block_on(host.open_document(bytes, options())).unwrap();
        assert_eq!(again.page_count, 14, "{mode:?}");
    }
    assert_eq!(block_on(host.host_table_entries()).unwrap(), 0, "a save left its bytes behind");
}

#[test]
fn an_incremental_save_keeps_the_original_bytes_as_its_prefix() {
    let host = started();
    let original = test_support::fixture(test_support::REPORT);
    let doc = block_on(host.open_document(original.clone(), options())).unwrap();
    let bytes = block_on(host.save(doc.id, SaveMode::Incremental, CancelToken::new())).unwrap();
    assert!(bytes.starts_with(&original), "an incremental save rewrote the original bytes");
}

#[test]
fn save_cancels_when_its_token_is_cancelled() {
    let host = started();
    let doc = block_on(host.open_document(test_support::fixture(test_support::REPORT), options()))
        .unwrap();
    let token = CancelToken::new();
    token.cancel();
    let error = block_on(host.save(doc.id.clone(), SaveMode::Rewrite, token)).unwrap_err();
    assert_eq!(kernel_code(&error), Some("operation-cancelled"), "{error:?}");
    // The host still saves afterwards.
    assert!(block_on(host.save(doc.id, SaveMode::Rewrite, CancelToken::new())).is_ok());
}

#[test]
fn a_signed_document_refuses_a_rewrite_save_but_not_an_incremental_one() {
    let host = started();
    let signed =
        test_support::fixture("packages/engine/main/test/fixtures/signed_two_approvals.pdf");
    let doc = block_on(host.open_document(signed.clone(), options())).unwrap();
    let error =
        block_on(host.save(doc.id.clone(), SaveMode::Rewrite, CancelToken::new())).unwrap_err();
    assert_eq!(kernel_code(&error), Some("permission-denied"), "{error:?}");
    let bytes = block_on(host.save(doc.id, SaveMode::Incremental, CancelToken::new())).unwrap();
    assert!(bytes.starts_with(&signed));
}

#[test]
fn saving_an_unknown_document_fails() {
    let host = started();
    let error =
        block_on(host.save("nope".into(), SaveMode::Incremental, CancelToken::new())).unwrap_err();
    // `readySession(id, 'download')` (`kernel.ts:683-689`).
    assert_eq!(kernel_code(&error), Some("not-ready"), "{error:?}");
    assert!(format!("{error:?}").contains("no open document to download"), "{error:?}");
}

#[test]
fn a_call_after_shutdown_is_closed() {
    let host = started();
    host.shutdown();
    assert!(matches!(block_on(host.documents()), Err(ViewerError::Closed)));
}

#[test]
fn dropping_the_host_joins_both_threads() {
    let host = started();
    let weak = Arc::downgrade(&host);
    let engine = block_on(host.engine_thread_witness()).unwrap();
    assert!(engine.upgrade().is_some());
    drop(host);
    assert!(weak.upgrade().is_none());
    // KernelThread::drop joins the kernel thread, whose Session::drop joins
    // the engine's client thread once it has closed PDFium. A hang here is
    // also a failure.
    assert!(engine.upgrade().is_none(), "the engine thread outlived its host");
}

/// Holds the host and lets it go from the kernel thread, once the test has
/// let go of its own reference.
struct Releasing {
    host: Mutex<Option<Arc<ViewerHost>>>,
    go: Mutex<mpsc::Receiver<()>>,
    released: Mutex<Option<mpsc::Sender<()>>>,
}
impl ViewerDelegate for Releasing {
    fn state_changed(&self, _revision: u64) {
        let Some(host) = self.host.lock().unwrap().take() else { return };
        let _ = self.go.lock().unwrap().recv_timeout(Duration::from_secs(5));
        drop(host);
        if let Some(tx) = self.released.lock().unwrap().take() {
            let _ = tx.send(());
        }
    }
    fn report(&self, _error: ViewerError) {}
}

#[test]
fn a_delegate_that_drops_the_last_host_on_the_kernel_thread_does_not_deadlock() {
    let (go_tx, go) = mpsc::channel();
    let (released_tx, released) = mpsc::channel();
    let delegate = Arc::new(Releasing {
        host: Mutex::new(None),
        go: Mutex::new(go),
        released: Mutex::new(Some(released_tx)),
    });
    let host = ViewerHost::new(ViewerConfig::default(), delegate.clone()).unwrap();
    let weak = Arc::downgrade(&host);
    *delegate.host.lock().unwrap() = Some(host.clone());
    // One poll posts the open. Its first store change blocks the kernel
    // thread in `state_changed` until this test has dropped its reference.
    let opening = host.open_document(test_support::fixture(test_support::REPORT), options());
    assert!(opening.now_or_never().is_none());
    drop(host);
    go_tx.send(()).unwrap();
    released.recv_timeout(Duration::from_secs(5)).expect("the delegate panicked or hung");
    assert!(weak.upgrade().is_none());
    // The loop exits after that job and drops the session, which holds the
    // delegate.
    let deadline = Instant::now() + Duration::from_secs(5);
    while Arc::strong_count(&delegate) > 1 {
        assert!(Instant::now() < deadline, "the kernel thread never dropped its session");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn with_metadata() -> Arc<ViewerHost> {
    let host =
        ViewerHost::new(ViewerConfig { metadata: true, ..Default::default() }, Arc::new(Delegate))
            .unwrap();
    block_on(host.start()).unwrap();
    host
}

#[test]
fn the_metadata_plugin_reads_and_updates_through_the_native_engine() {
    let host = with_metadata();
    let doc = block_on(host.open_document(test_support::fixture(test_support::REPORT), options()))
        .unwrap();
    let metadata = block_on(host.metadata(doc.id)).unwrap();
    block_on(metadata.refresh(CancelToken::new())).unwrap();
    assert_eq!(block_on(metadata.status()).unwrap(), ResourceStatus::Ready);
    assert!(block_on(metadata.snapshot()).unwrap().is_some());
    let patch = MetadataPatch { title: Some("Renamed".into()), ..Default::default() };
    let updated = block_on(metadata.update(patch, CancelToken::new())).unwrap();
    assert_eq!(updated.title.as_deref(), Some("Renamed"));
    let snapshot = block_on(metadata.snapshot()).unwrap().unwrap();
    assert_eq!(snapshot.title.as_deref(), Some("Renamed"));
}

#[test]
fn without_its_flag_the_metadata_plugin_is_not_installed() {
    let host = started();
    let doc = block_on(host.open_document(test_support::fixture(test_support::REPORT), options()))
        .unwrap();
    assert!(block_on(host.metadata(doc.id)).is_err());
}

fn with_search() -> Arc<ViewerHost> {
    let config = ViewerConfig { search: Some(SearchConfig::default()), ..Default::default() };
    let host = ViewerHost::new(config, Arc::new(Delegate)).unwrap();
    block_on(host.start()).unwrap();
    host
}

#[test]
fn the_search_plugin_finds_hits_through_the_native_engine() {
    let host = with_search();
    let doc = block_on(host.open_document(test_support::fixture(test_support::REPORT), options()))
        .unwrap();
    let pages = block_on(host.pages(doc.id.clone())).unwrap();
    let search = block_on(host.search(doc.id)).unwrap();
    // A start page goes out as a `PageRef` and has to reach the host as its
    // object number.
    let query = SearchQuery { text: "Report".into(), ..Default::default() };
    let result = block_on(search.search(query, Some(pages[1].page), CancelToken::new())).unwrap();
    assert_eq!(result.status, SearchResultStatus::Complete);
    assert!(result.hit_count > 0, "{result:?}");
    assert_eq!(block_on(search.status()).unwrap(), SearchStatus::Complete);
    let hit = block_on(search.active_hit()).unwrap().unwrap();
    let page = pages.iter().find(|p| p.page == hit.page).expect("the hit's page is listed");
    assert_eq!(hit.page_index, page.index);
    assert!(hit.bounds.is_some() && hit.snippet.is_some(), "{hit:?}");
    let the = SearchQuery { text: "the".into(), ..Default::default() };
    let all = block_on(search.find_all(the, None, CancelToken::new())).unwrap();
    assert!(all.len() > 1);
}

#[test]
fn without_its_config_the_search_plugin_is_not_installed() {
    let host = started();
    let doc = block_on(host.open_document(test_support::fixture(test_support::REPORT), options()))
        .unwrap();
    assert!(block_on(host.search(doc.id)).is_err());
}

fn with_render() -> Arc<ViewerHost> {
    let config = ViewerConfig { render: Some(RenderConfig::default()), ..Default::default() };
    let host = ViewerHost::new(config, Arc::new(Delegate)).unwrap();
    block_on(host.start()).unwrap();
    host
}

#[test]
fn the_render_plugin_renders_rgba_through_the_native_engine() {
    let host = with_render();
    let doc = block_on(host.open_document(test_support::fixture(test_support::COLORS), options()))
        .unwrap();
    let page = block_on(host.pages(doc.id.clone())).unwrap().remove(0);
    let render = block_on(host.render(doc.id)).unwrap();
    assert!(block_on(render.can_render()).unwrap());
    let options = RenderPageOptions { scale: Some(1.0), ..Default::default() };
    let image = block_on(render.render_page(page.page, options, CancelToken::new())).unwrap();
    assert_eq!(f64::from(image.width), page.width.round());
    assert_eq!(f64::from(image.height), page.height.round());
    assert!(image.stride >= image.width * 4);
    assert_eq!(image.pixels.len(), (image.stride * image.height) as usize);
    assert_eq!(image.format, RenderPixelFormat::Rgba8);
    // Channel order: the fixture is an 80 by 20 point page of four 20-point
    // squares, red, green, blue and (0.2, 0.4, 0.6), so a red and blue swap
    // shows in the first square.
    assert_eq!((image.width, image.height), (80, 20));
    let pixel = |x: usize| {
        let at = 10 * image.stride as usize + x * 4;
        image.pixels[at..at + 4].to_vec()
    };
    assert_eq!(pixel(10), [255, 0, 0, 255]);
    assert_eq!(pixel(30), [0, 255, 0, 255]);
    assert_eq!(pixel(50), [0, 0, 255, 255]);
    assert_eq!(pixel(70), [51, 102, 153, 255]);
}

#[test]
fn a_closed_documents_pixels_go_with_its_render_handle() {
    let host = with_render();
    let doc = block_on(host.open_document(test_support::fixture(test_support::COLORS), options()))
        .unwrap();
    let page = block_on(host.pages(doc.id.clone())).unwrap()[0].page;
    let render = block_on(host.render(doc.id.clone())).unwrap();
    let options = RenderPageOptions { scale: Some(0.5), ..Default::default() };
    block_on(render.render_page(page, options, CancelToken::new())).unwrap();
    // The raster store keeps the image, and the host table its pixels.
    assert_eq!(block_on(host.host_table_entries()).unwrap(), 1);
    block_on(host.close_document(doc.id)).unwrap();
    assert_eq!(block_on(host.host_table_entries()).unwrap(), 1);
    drop(render);
    let deadline = Instant::now() + Duration::from_secs(5);
    while block_on(host.host_table_entries()).unwrap() != 0 {
        assert!(Instant::now() < deadline, "the closed document's pixels were never released");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn shutting_down_with_a_rendered_image_held_does_not_abort() {
    // The kernel thread's slab still holds the render capability when the
    // thread exits, and dropping it releases the raster store's pixels while
    // thread locals are being torn down.
    let host = with_render();
    let doc = block_on(host.open_document(test_support::fixture(test_support::COLORS), options()))
        .unwrap();
    let page = block_on(host.pages(doc.id.clone())).unwrap()[0].page;
    let render = block_on(host.render(doc.id)).unwrap();
    let options = RenderPageOptions { scale: Some(0.25), ..Default::default() };
    let image = block_on(render.render_page(page, options, CancelToken::new())).unwrap();
    block_on(host.destroy()).unwrap();
    host.shutdown();
    drop(render);
    assert!(!image.pixels.is_empty());
}

#[test]
fn without_its_config_the_render_plugin_is_not_installed() {
    let host = started();
    let doc = block_on(host.open_document(test_support::fixture(test_support::COLORS), options()))
        .unwrap();
    assert!(block_on(host.render(doc.id)).is_err());
}

#[test]
fn the_features_fixture_opens() {
    let host = started();
    let doc =
        block_on(host.open_document(test_support::fixture(test_support::FEATURES), options()))
            .unwrap();
    assert_eq!(doc.page_count, 3);
}

use epdf_ffi::{HostError, Modifiers, Point, PointerPageHit, PointerPhase, PointerSample};
use epdf_plugin_interaction::ffi::{InteractionHandler, InteractionTool};

#[derive(Default)]
struct Reports(Mutex<Vec<String>>);
impl ViewerDelegate for Reports {
    fn state_changed(&self, _revision: u64) {}
    fn report(&self, error: ViewerError) {
        self.0.lock().unwrap().push(format!("{error}"));
    }
}

struct Throws;
impl InteractionHandler for Throws {
    fn enabled_for(&self, _tool: InteractionTool) -> bool {
        true
    }
    fn on_down(&self, _sample: PointerSample) -> Result<bool, HostError> {
        Err(HostError::Failed { detail: "swift threw".into() })
    }
    fn on_move(&self, _sample: PointerSample) {}
    fn on_up(&self, _sample: PointerSample) {}
    fn on_cancel(&self, _sample: PointerSample) {}
    fn on_hover(&self, _sample: PointerSample) {}
    fn claims_touch(&self, _sample: PointerSample) -> bool {
        false
    }
}

fn with_interaction(delegate: Arc<dyn ViewerDelegate>) -> Arc<ViewerHost> {
    let config = ViewerConfig { interaction: true, ..Default::default() };
    let host = ViewerHost::new(config, delegate).unwrap();
    block_on(host.start()).unwrap();
    host
}

#[test]
fn the_interaction_plugin_switches_tools_through_the_host() {
    let host = with_interaction(Arc::new(Delegate));
    let doc = block_on(host.open_document(test_support::fixture(test_support::REPORT), options()))
        .unwrap();
    let interaction = block_on(host.interaction(doc.id)).unwrap();
    assert_eq!(block_on(interaction.active_tool_id()).unwrap(), "pointer");
    block_on(interaction.activate_tool("pan".into())).unwrap();
    assert_eq!(block_on(interaction.active_tool_id()).unwrap(), "pan");
}

#[test]
fn a_foreign_handlers_error_reaches_the_delegate() {
    let reports = Arc::new(Reports::default());
    let host = with_interaction(reports.clone());
    let doc = block_on(host.open_document(test_support::fixture(test_support::REPORT), options()))
        .unwrap();
    let pages = block_on(host.pages(doc.id.clone())).unwrap();
    let interaction = block_on(host.interaction(doc.id)).unwrap();
    let _registration =
        block_on(interaction.register_handler("throws".into(), 1.0, None, Arc::new(Throws)))
            .unwrap();
    interaction.dispatch_pointer(PointerSample {
        phase: PointerPhase::Down,
        viewport: Point { x: 10.0, y: 10.0 },
        page: Some(PointerPageHit {
            page: pages[0].page,
            point: Point { x: 10.0, y: 10.0 },
            scale: None,
            rotation: None,
            zoom: None,
        }),
        modifiers: Modifiers::default(),
        click_count: None,
        pointer_type: None,
        gesture: None,
        source: None,
    });
    // Any reply after the fire means the dispatch has run.
    block_on(interaction.cursor()).unwrap();
    let reports = reports.0.lock().unwrap();
    assert!(
        reports.iter().any(|r| r.contains("HostError") && r.contains("swift threw")),
        "{reports:?}"
    );
}

#[test]
fn without_its_flag_the_interaction_plugin_is_not_installed() {
    let host = started();
    let doc = block_on(host.open_document(test_support::fixture(test_support::REPORT), options()))
        .unwrap();
    assert!(block_on(host.interaction(doc.id)).is_err());
}

#[test]
fn without_its_config_the_feedback_plugin_is_not_installed() {
    let host = started();
    assert!(block_on(host.feedback()).is_err());
}

use epdf_ffi::Size as FfiSize;
use epdf_plugin_stage::ffi::{StageConfig, StageGoToOptions, StageScrollBehavior};

fn with(config: ViewerConfig) -> Arc<ViewerHost> {
    let host = ViewerHost::new(config, Arc::new(Delegate)).unwrap();
    block_on(host.start()).unwrap();
    host
}

#[test]
fn the_stage_plugin_lays_out_and_navigates_through_the_host() {
    let host = with(ViewerConfig { stage: Some(StageConfig::default()), ..Default::default() });
    let doc = block_on(host.open_document(test_support::fixture(test_support::REPORT), options()))
        .unwrap();
    let stage = block_on(host.stage(doc.id)).unwrap();
    block_on(stage.set_viewport_size(FfiSize { width: 390.0, height: 844.0 })).unwrap();
    assert!(!block_on(stage.visible_pages()).unwrap().is_empty());
    let instant =
        StageGoToOptions { behavior: Some(StageScrollBehavior::Instant), ..Default::default() };
    block_on(stage.go_to_page_index(5, Some(instant))).unwrap();
    assert_eq!(block_on(stage.current_page_index()).unwrap(), 5);
}

#[test]
fn revealing_the_active_hit_moves_the_stage() {
    let host = with(ViewerConfig {
        stage: Some(StageConfig::default()),
        search: Some(SearchConfig::default()),
        ..Default::default()
    });
    let doc = block_on(host.open_document(test_support::fixture(test_support::REPORT), options()))
        .unwrap();
    let stage = block_on(host.stage(doc.id.clone())).unwrap();
    block_on(stage.set_viewport_size(FfiSize { width: 390.0, height: 844.0 })).unwrap();
    let search = block_on(host.search(doc.id)).unwrap();
    let query = SearchQuery { text: "the".into(), ..Default::default() };
    block_on(search.search(query, None, CancelToken::new())).unwrap();
    let before = block_on(stage.camera()).unwrap();
    let mut moved = false;
    // Walk hits until one is off screen; revealing it must move the camera.
    for _ in 0..50 {
        // The host's clock has frames, so a smooth reveal moves over them:
        // ask for an instant one.
        let instant = epdf_plugin_search::ffi::SearchRevealOptions {
            anchor: None,
            behavior: Some(epdf_plugin_search::ffi::SearchScrollBehavior::Instant),
        };
        let hit = block_on(search.next_hit(Some(instant))).unwrap().unwrap();
        let after = block_on(stage.camera()).unwrap();
        if after != before {
            assert!(block_on(stage.is_page_visible(hit.page)).unwrap());
            moved = true;
            break;
        }
    }
    assert!(moved, "no hit moved the stage");
}

#[test]
fn a_pan_tool_drag_scrolls_the_stage() {
    use epdf_ffi::{Modifiers, Point, PointerKind, PointerPageHit, PointerPhase, PointerSample};
    let host = with(ViewerConfig {
        stage: Some(StageConfig::default()),
        interaction: true,
        ..Default::default()
    });
    let doc = block_on(host.open_document(test_support::fixture(test_support::REPORT), options()))
        .unwrap();
    let pages = block_on(host.pages(doc.id.clone())).unwrap();
    let stage = block_on(host.stage(doc.id.clone())).unwrap();
    block_on(stage.set_viewport_size(FfiSize { width: 390.0, height: 844.0 })).unwrap();
    let interaction = block_on(host.interaction(doc.id)).unwrap();
    block_on(interaction.activate_tool("pan".into())).unwrap();
    // The surface binding's job on the web (`<Stage>` registers it when it
    // forwards samples to the hub); a native reader asks for it.
    let _scroll = block_on(stage.register_scroll_handler(None)).unwrap();
    let lens = block_on(stage.lens_id()).unwrap();
    let at = |phase, y: f64| PointerSample {
        phase,
        viewport: Point { x: 200.0, y },
        page: Some(PointerPageHit {
            page: pages[0].page,
            point: Point { x: 100.0, y },
            scale: None,
            rotation: None,
            zoom: None,
        }),
        modifiers: Modifiers::default(),
        click_count: None,
        pointer_type: Some(PointerKind::Touch),
        gesture: None,
        source: Some(lens.clone()),
    };
    let before = block_on(stage.camera()).unwrap();
    interaction.dispatch_pointer(at(PointerPhase::Down, 600.0));
    interaction.dispatch_pointer(at(PointerPhase::Move, 400.0));
    interaction.dispatch_pointer(at(PointerPhase::Up, 400.0));
    let after = block_on(stage.camera()).unwrap();
    assert!(after.y != before.y, "{before:?} -> {after:?}");
}

#[test]
fn a_fling_in_flight_at_close_stops_without_a_report() {
    let reports = Arc::new(Reports(Mutex::default()));
    let host = ViewerHost::new(
        ViewerConfig { stage: Some(StageConfig::default()), ..Default::default() },
        reports.clone(),
    )
    .unwrap();
    block_on(host.start()).unwrap();
    let doc = block_on(host.open_document(test_support::fixture(test_support::REPORT), options()))
        .unwrap();
    let stage = block_on(host.stage(doc.id.clone())).unwrap();
    block_on(stage.set_viewport_size(FfiSize { width: 390.0, height: 844.0 })).unwrap();
    block_on(stage.fling(0.0, -4000.0)).unwrap();
    assert!(block_on(stage.is_moving()).unwrap());
    block_on(host.close_document(doc.id)).unwrap();
    // A few frames' worth of the kernel's 16 ms timer.
    std::thread::sleep(Duration::from_millis(200));
    block_on(host.documents()).unwrap();
    assert!(reports.0.lock().unwrap().is_empty(), "{:?}", reports.0.lock().unwrap());
}

#[test]
fn a_scroll_handler_without_the_interaction_plugin_is_unsupported() {
    let host = with(ViewerConfig { stage: Some(StageConfig::default()), ..Default::default() });
    let doc = block_on(host.open_document(test_support::fixture(test_support::REPORT), options()))
        .unwrap();
    let stage = block_on(host.stage(doc.id)).unwrap();
    match block_on(stage.register_scroll_handler(None)).map(|_| ()).unwrap_err() {
        ViewerError::Kernel { code, .. } => assert_eq!(code.as_deref(), Some("unsupported")),
        other => panic!("{other:?}"),
    }
}

#[test]
fn without_its_config_the_stage_plugin_is_not_installed() {
    let host = started();
    let doc = block_on(host.open_document(test_support::fixture(test_support::REPORT), options()))
        .unwrap();
    assert!(block_on(host.stage(doc.id)).is_err());
}

use epdf_ffi::{
    Modifiers as SelModifiers, Point as SelPoint, PointerGesture, PointerKind as SelKind,
    PointerPageHit as SelHit, PointerPhase as SelPhase, PointerSample as SelSample,
    Rect as SelRect,
};
use epdf_plugin_interaction::ffi::{
    FeedbackConfig, FeedbackImpactWeight, FeedbackNotifyKind, InteractionEvent,
    InteractionEventListener, PlatformFeedback,
};
use epdf_plugin_selection::ffi::SelectionHandle;

fn with_selection(feedback: Option<Arc<FeedbackConfig>>) -> Arc<ViewerHost> {
    let config =
        ViewerConfig { interaction: true, selection: true, feedback, ..Default::default() };
    let host = ViewerHost::new(config, Arc::new(Delegate)).unwrap();
    block_on(host.start()).unwrap();
    host
}

/// A text rect on page 0 of the report, found through selection itself.
fn text_rect(selection: &SelectionHandle, page: epdf_ffi::PageRef) -> SelRect {
    block_on(selection.ensure_loaded(page)).unwrap();
    block_on(selection.select_page(page)).unwrap();
    let rect = block_on(selection.rects(page)).unwrap()[0];
    block_on(selection.clear()).unwrap();
    rect
}

fn touch(phase: SelPhase, page: epdf_ffi::PageRef, point: SelPoint) -> SelSample {
    SelSample {
        phase,
        // Viewport points equal page points: a 1:1 view, enough to clear the drag threshold.
        viewport: point,
        page: Some(SelHit { page, point, scale: None, rotation: None, zoom: None }),
        modifiers: SelModifiers::default(),
        click_count: None,
        pointer_type: Some(SelKind::Touch),
        gesture: None,
        source: None,
    }
}

#[test]
fn a_plugin_without_its_requirement_fails_to_build() {
    let config = ViewerConfig { selection: true, ..Default::default() };
    let error = ViewerHost::new(config, Arc::new(Delegate)).err().unwrap();
    let ViewerError::Kernel { detail, .. } = error else { panic!("{error:?}") };
    assert!(detail.contains("requires capability \"interaction\""), "{detail}");
}

#[test]
fn the_selection_plugin_selects_and_reads_through_the_host() {
    let host = with_selection(None);
    let doc = block_on(host.open_document(test_support::fixture(test_support::REPORT), options()))
        .unwrap();
    let pages = block_on(host.pages(doc.id.clone())).unwrap();
    let selection = block_on(host.selection(doc.id)).unwrap();
    block_on(selection.select_page(pages[0].page)).unwrap();
    let text = block_on(selection.read_text(CancelToken::new())).unwrap();
    // report.pdf opens with the title "Trace-based Just-in-Time Type
    // Specialization for Dynamic Languages".
    assert!(text.contains("Dynamic"), "{text:?}");
}

#[test]
fn a_pointer_drag_over_text_selects_it() {
    let host = with_selection(None);
    let doc = block_on(host.open_document(test_support::fixture(test_support::REPORT), options()))
        .unwrap();
    let page = block_on(host.pages(doc.id.clone())).unwrap()[0].page;
    let selection = block_on(host.selection(doc.id.clone())).unwrap();
    let interaction = block_on(host.interaction(doc.id)).unwrap();
    let rect = text_rect(&selection, page);
    let y = rect.y + rect.height / 2.0;
    interaction.dispatch_pointer(touch(SelPhase::Down, page, SelPoint { x: rect.x + 1.0, y }));
    interaction.dispatch_pointer(touch(
        SelPhase::Move,
        page,
        SelPoint { x: rect.x + rect.width - 1.0, y },
    ));
    interaction.dispatch_pointer(touch(
        SelPhase::Up,
        page,
        SelPoint { x: rect.x + rect.width - 1.0, y },
    ));
    assert!(block_on(selection.has_selection()).unwrap());
    assert!(!block_on(selection.read_text(CancelToken::new())).unwrap().is_empty());
}

#[test]
fn a_drag_that_starts_off_text_selects_nothing() {
    let host = with_selection(None);
    let doc = block_on(host.open_document(test_support::fixture(test_support::REPORT), options()))
        .unwrap();
    let page = block_on(host.pages(doc.id.clone())).unwrap()[0].page;
    let selection = block_on(host.selection(doc.id.clone())).unwrap();
    let interaction = block_on(host.interaction(doc.id)).unwrap();
    block_on(selection.ensure_loaded(page)).unwrap();
    // The page's top-left corner: inside the page, outside any text.
    let corner = SelPoint { x: 1.0, y: 1.0 };
    assert!(!block_on(selection.is_over_text(page, corner)).unwrap());
    let gestures = Arc::new(Gestures::default());
    let _sub = interaction.subscribe(gestures.clone());
    interaction.dispatch_pointer(touch(SelPhase::Down, page, corner));
    interaction.dispatch_pointer(touch(SelPhase::Move, page, SelPoint { x: 300.0, y: 300.0 }));
    interaction.dispatch_pointer(touch(SelPhase::Up, page, SelPoint { x: 300.0, y: 300.0 }));
    assert!(!block_on(selection.has_selection()).unwrap());
    // No handler captured the drag, so a lower one (stage's pan) would get
    // it. A press on text, as a control, is captured.
    assert!(gestures.0.lock().unwrap().is_empty(), "{:?}", gestures.0.lock().unwrap());
    let rect = text_rect(&selection, page);
    let on_text = SelPoint { x: rect.x + 1.0, y: rect.y + rect.height / 2.0 };
    interaction.dispatch_pointer(touch(SelPhase::Down, page, on_text));
    block_on(selection.has_selection()).unwrap();
    assert_eq!(gestures.0.lock().unwrap().len(), 1);
}

/// The handlers that captured a gesture, in order.
#[derive(Default)]
struct Gestures(Mutex<Vec<String>>);
impl InteractionEventListener for Gestures {
    fn on_event(&self, event: InteractionEvent) {
        if let InteractionEvent::GestureStarted { event } = event {
            self.0.lock().unwrap().push(event.tool_id);
        }
    }
    fn on_end(&self) {}
}

#[derive(Default)]
struct Ticks(Mutex<Vec<String>>);
impl PlatformFeedback for Ticks {
    fn selection(&self) {
        self.0.lock().unwrap().push("selection".into());
    }
    fn impact(&self, _weight: Option<FeedbackImpactWeight>) {}
    fn notify(&self, _kind: FeedbackNotifyKind) {}
}

#[test]
fn a_long_press_on_a_word_ticks_the_feedback() {
    let ticks = Arc::new(Ticks::default());
    let host = with_selection(Some(FeedbackConfig::new(ticks.clone())));
    let doc = block_on(host.open_document(test_support::fixture(test_support::REPORT), options()))
        .unwrap();
    let page = block_on(host.pages(doc.id.clone())).unwrap()[0].page;
    let selection = block_on(host.selection(doc.id.clone())).unwrap();
    let interaction = block_on(host.interaction(doc.id)).unwrap();
    let rect = text_rect(&selection, page);
    let mut press =
        touch(SelPhase::Down, page, SelPoint { x: rect.x + 2.0, y: rect.y + rect.height / 2.0 });
    press.click_count = Some(2);
    press.gesture = Some(PointerGesture::LongPress);
    interaction.dispatch_pointer(press.clone());
    press.phase = SelPhase::Up;
    interaction.dispatch_pointer(press);
    assert!(block_on(selection.has_selection()).unwrap());
    assert_eq!(*ticks.0.lock().unwrap(), ["selection"]);
}

#[test]
fn without_its_flag_the_selection_plugin_is_not_installed() {
    let host = with_interaction(Arc::new(Delegate));
    let doc = block_on(host.open_document(test_support::fixture(test_support::REPORT), options()))
        .unwrap();
    assert!(block_on(host.selection(doc.id)).is_err());
}

use epdf_ffi::PdfLinkTarget as HostTarget;
use epdf_plugin_link::ffi::{LinkActivation, LinkInput};

fn with_links(stage: bool) -> Arc<ViewerHost> {
    let config = ViewerConfig {
        interaction: true,
        link: true,
        stage: stage.then(epdf_plugin_stage::ffi::StageConfig::default),
        ..Default::default()
    };
    let host = ViewerHost::new(config, Arc::new(Delegate)).unwrap();
    block_on(host.start()).unwrap();
    host
}

#[test]
fn the_link_plugin_lists_and_activates_links_through_the_host() {
    let host = with_links(false);
    let doc =
        block_on(host.open_document(test_support::fixture(test_support::FEATURES), options()))
            .unwrap();
    let pages = block_on(host.pages(doc.id.clone())).unwrap();
    let link = block_on(host.link(doc.id)).unwrap();
    block_on(link.ensure_loaded(pages[0].page)).unwrap();
    let links = block_on(link.links(pages[0].page)).unwrap();
    assert_eq!(links.len(), 2, "{links:?}");
    let external = links
        .iter()
        .find(|l| {
            let target: serde_json::Value = serde_json::from_str(&l.target_json).unwrap();
            matches!(HostTarget::from_json(&target), Ok(HostTarget::Uri { .. }))
        })
        .unwrap();
    let activation =
        block_on(link.activate(LinkInput::Link { page: pages[0].page, id: external.id.clone() }))
            .unwrap();
    assert_eq!(activation, LinkActivation::Uri { uri: "https://example.invalid/target".into() });
}

#[test]
fn activating_a_goto_link_moves_the_stage() {
    let host = with_links(true);
    let doc =
        block_on(host.open_document(test_support::fixture(test_support::FEATURES), options()))
            .unwrap();
    let pages = block_on(host.pages(doc.id.clone())).unwrap();
    let stage = block_on(host.stage(doc.id.clone())).unwrap();
    block_on(stage.set_viewport_size(epdf_ffi::Size { width: 390.0, height: 300.0 })).unwrap();
    let link = block_on(host.link(doc.id)).unwrap();
    block_on(link.ensure_loaded(pages[0].page)).unwrap();
    assert_eq!(block_on(stage.current_page_index()).unwrap(), 0);
    // Inside the internal link: x 40..320, y 70..100 in page space.
    let activation =
        block_on(link.activate_at(pages[0].page, epdf_ffi::Point { x: 100.0, y: 85.0 })).unwrap();
    assert_eq!(activation, Some(LinkActivation::Revealed));
    assert_eq!(block_on(stage.current_page_index()).unwrap(), 2);
}

#[test]
fn a_tap_on_a_link_activates_it() {
    use epdf_ffi::{Modifiers, Point, PointerKind, PointerPageHit, PointerPhase, PointerSample};
    use epdf_plugin_link::ffi::{LinkEvent, LinkEventListener};
    #[derive(Default)]
    struct Seen(Mutex<Vec<LinkEvent>>);
    impl LinkEventListener for Seen {
        fn on_event(&self, event: LinkEvent) {
            self.0.lock().unwrap().push(event);
        }
        fn on_end(&self) {}
    }
    let host = with_links(false);
    let doc =
        block_on(host.open_document(test_support::fixture(test_support::FEATURES), options()))
            .unwrap();
    let page = block_on(host.pages(doc.id.clone())).unwrap()[0].page;
    let link = block_on(host.link(doc.id.clone())).unwrap();
    let interaction = block_on(host.interaction(doc.id)).unwrap();
    block_on(link.ensure_loaded(page)).unwrap();
    let seen = Arc::new(Seen::default());
    let _sub = link.subscribe(seen.clone());
    // The web's link layer takes the click on its anchors; a native reader
    // asks for the handler that takes it from the hub.
    let _tap = block_on(link.register_tap_handler()).unwrap();
    // Inside the external link: x 40..360, y 130..160.
    let at = |phase| PointerSample {
        phase,
        viewport: Point { x: 100.0, y: 145.0 },
        page: Some(PointerPageHit {
            page,
            point: Point { x: 100.0, y: 145.0 },
            scale: None,
            rotation: None,
            zoom: None,
        }),
        modifiers: Modifiers::default(),
        click_count: Some(1),
        pointer_type: Some(PointerKind::Touch),
        gesture: None,
        source: None,
    };
    interaction.dispatch_pointer(at(PointerPhase::Down));
    interaction.dispatch_pointer(at(PointerPhase::Up));
    block_on(link.is_loaded(page)).unwrap();
    let seen = seen.0.lock().unwrap();
    assert!(seen.iter().any(|e| matches!(e, LinkEvent::Activated { event }
        if matches!(&event.activation, LinkActivation::Uri { uri } if uri == "https://example.invalid/target"))),
        "{seen:?}");
}

/// `15-actions.md` (Cross-plugin tests) gives this one to plan 04. Both of
/// `features.pdf`'s links carry an `/A` tree, so with actions installed an
/// activation hands the tree to actions, and the internal link's `GoTo`
/// still moves the stage, through the executor the stage registers.
#[test]
fn with_actions_a_link_dispatches_its_action_tree() {
    let config = ViewerConfig {
        interaction: true,
        link: true,
        stage: Some(epdf_plugin_stage::ffi::StageConfig::default()),
        actions: Some(epdf_plugin_actions::ffi::ActionsConfig {
            policy: None,
            triggers: None,
            open_sequence: Some(OpenSequence::Off),
            javascript: None,
            utc_offset_minutes: None,
        }),
        ..Default::default()
    };
    let host = ViewerHost::new(config, Arc::new(Delegate)).unwrap();
    block_on(host.start()).unwrap();
    let doc =
        block_on(host.open_document(test_support::fixture(test_support::FEATURES), options()))
            .unwrap();
    let pages = block_on(host.pages(doc.id.clone())).unwrap();
    let stage = block_on(host.stage(doc.id.clone())).unwrap();
    block_on(stage.set_viewport_size(epdf_ffi::Size { width: 390.0, height: 300.0 })).unwrap();
    let link = block_on(host.link(doc.id)).unwrap();
    block_on(link.ensure_loaded(pages[0].page)).unwrap();
    let links = block_on(link.links(pages[0].page)).unwrap();
    assert!(links.iter().all(|l| l.has_action), "{links:?}");
    assert_eq!(block_on(stage.current_page_index()).unwrap(), 0);
    let activation =
        block_on(link.activate_at(pages[0].page, epdf_ffi::Point { x: 100.0, y: 85.0 })).unwrap();
    assert_eq!(activation, Some(LinkActivation::Dispatched));
    // The dispatch runs on the document's serial queue; a later call on the
    // kernel thread lets it settle.
    let deadline = Instant::now() + Duration::from_secs(5);
    while block_on(stage.current_page_index()).unwrap() != 2 {
        assert!(Instant::now() < deadline, "the GoTo never moved the stage");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn without_its_flag_the_link_plugin_is_not_installed() {
    let host = with_interaction(Arc::new(Delegate));
    let doc =
        block_on(host.open_document(test_support::fixture(test_support::FEATURES), options()))
            .unwrap();
    assert!(block_on(host.link(doc.id)).is_err());
}

const ANNOTATED: &str = "tooling/engine-conformance/fixtures/annotation_kinds.pdf";

fn with_annotation() -> Arc<ViewerHost> {
    let config =
        ViewerConfig { interaction: true, annotation: Some(String::new()), ..Default::default() };
    let host = ViewerHost::new(config, Arc::new(Delegate)).unwrap();
    block_on(host.start()).unwrap();
    host
}

#[test]
fn the_annotation_plugin_hydrates_through_the_native_engine() {
    let host = with_annotation();
    let doc = block_on(host.open_document(test_support::fixture(ANNOTATED), options())).unwrap();
    let annotations = block_on(host.annotation(doc.id)).unwrap();
    block_on(annotations.refresh(CancelToken::new())).unwrap();
    let all = block_on(annotations.list(None)).unwrap();
    assert!(!all.is_empty(), "annotation_kinds.pdf has annotations");
}

#[test]
fn an_annotation_read_back_updates_through_the_native_engine() {
    let host = with_annotation();
    let doc = block_on(host.open_document(test_support::fixture(ANNOTATED), options())).unwrap();
    let annotations = block_on(host.annotation(doc.id)).unwrap();
    block_on(annotations.refresh(CancelToken::new())).unwrap();
    let first = block_on(annotations.list(None)).unwrap().remove(0);
    block_on(annotations.update(
        first.annotation_ref.clone(),
        serde_json::json!({ "contents": "Edited from Rust" }).to_string(),
        None,
        CancelToken::new(),
    ))
    .unwrap();
    let again = block_on(annotations.get(first.annotation_ref)).unwrap().unwrap();
    assert_eq!(again.contents.as_deref(), Some("Edited from Rust"));
}

#[test]
fn a_square_created_on_report_is_listed() {
    let host = with_annotation();
    let doc = block_on(host.open_document(test_support::fixture(test_support::REPORT), options()))
        .unwrap();
    let pages = block_on(host.pages(doc.id.clone())).unwrap();
    let annotations = block_on(host.annotation(doc.id)).unwrap();
    block_on(annotations.refresh(CancelToken::new())).unwrap();
    let created = block_on(
        annotations.create(
            pages[0].page,
            serde_json::json!({
                "subtype": "square", "box": { "x": 72, "y": 72, "width": 100, "height": 50 }
            })
            .to_string(),
            None,
            None,
            None,
            CancelToken::new(),
        ),
    )
    .unwrap();
    assert!(block_on(annotations.get(created)).unwrap().is_some());
}

#[test]
fn annotation_without_interaction_fails_to_build() {
    let config =
        ViewerConfig { interaction: false, annotation: Some(String::new()), ..Default::default() };
    let error = ViewerHost::new(config, Arc::new(Delegate)).err().expect("no interaction plugin");
    assert!(format!("{error}").contains("interaction"), "{error}");
}

#[test]
fn without_its_config_the_annotation_plugin_is_not_installed() {
    let host = started();
    let doc = block_on(host.open_document(test_support::fixture(test_support::REPORT), options()))
        .unwrap();
    assert!(block_on(host.annotation(doc.id)).is_err());
}

#[test]
fn a_reply_lands_through_the_native_engine() {
    let host = with_annotation();
    let doc = block_on(host.open_document(test_support::fixture(test_support::REPORT), options()))
        .unwrap();
    let pages = block_on(host.pages(doc.id.clone())).unwrap();
    let annotations = block_on(host.annotation(doc.id)).unwrap();
    block_on(annotations.refresh(CancelToken::new())).unwrap();
    let root = block_on(
        annotations.create(
            pages[0].page,
            serde_json::json!({
                "subtype": "square", "box": { "x": 72, "y": 72, "width": 100, "height": 50 }
            })
            .to_string(),
            None,
            None,
            None,
            CancelToken::new(),
        ),
    )
    .unwrap();
    let reply =
        block_on(annotations.threads().reply(root.clone(), "Agreed".into(), CancelToken::new()))
            .unwrap();
    // The reply's `reply.to` reaches the host as the ref it parses, and the
    // reply reads back threaded under its root.
    let read = block_on(annotations.get(reply)).unwrap().unwrap();
    assert_eq!(read.subtype, "text");
    assert_eq!(read.contents.as_deref(), Some("Agreed"));
    assert_eq!(read.in_reply_to, Some(root));
}

/// A measured line (`intent: line-dimension` with its `measure`) is
/// created through the native engine, and a caption-only update changes
/// its caption and keeps the measurement.
#[test]
fn a_measured_lines_caption_updates_through_the_native_engine() {
    let host = with_annotation();
    let doc = block_on(host.open_document(test_support::fixture(test_support::REPORT), options()))
        .unwrap();
    let pages = block_on(host.pages(doc.id.clone())).unwrap();
    let annotations = block_on(host.annotation(doc.id)).unwrap();
    block_on(annotations.refresh(CancelToken::new())).unwrap();
    let fields = serde_json::json!({
        "subtype": "line", "intent": "line-dimension",
        "linePoints": { "start": { "x": 100, "y": 100 }, "end": { "x": 244, "y": 100 } },
        "measure": {
            "subtype": "rectilinear", "ratio": "1:1",
            "x": [{ "unit": "m", "conversion": 0.00035277777351439, "precision": 100 }],
            "distance": [{ "unit": "m", "conversion": 1, "precision": 100 }],
            "area": [{ "unit": "m²", "conversion": 1, "precision": 100 }]
        },
        "captionEnabled": true, "captionPosition": "inline"
    });
    let created = block_on(annotations.create(
        pages[0].page,
        fields.to_string(),
        None,
        None,
        None,
        CancelToken::new(),
    ))
    .unwrap();
    let read = block_on(annotations.get(created.clone())).unwrap().unwrap();
    let record: serde_json::Value = serde_json::from_str(&read.fields_json).unwrap();
    assert_eq!(record["measure"]["subtype"], "rectilinear", "{record}");
    assert_eq!(record["captionPosition"], "inline");
    block_on(annotations.update(
        created.clone(),
        serde_json::json!({ "captionPosition": "top" }).to_string(),
        None,
        CancelToken::new(),
    ))
    .unwrap();
    let again = block_on(annotations.get(created)).unwrap().unwrap();
    let record: serde_json::Value = serde_json::from_str(&again.fields_json).unwrap();
    assert_eq!(record["captionPosition"], "top", "{record}");
    assert_eq!(record["measure"]["subtype"], "rectilinear", "{record}");
}

/// Deleting a thread deletes its first comment and its replies, all or
/// none (`comments.deleteThread`).
#[test]
fn a_thread_deletes_with_its_replies_through_the_native_engine() {
    let host = with_annotation();
    let doc = block_on(host.open_document(test_support::fixture(test_support::REPORT), options()))
        .unwrap();
    let pages = block_on(host.pages(doc.id.clone())).unwrap();
    let annotations = block_on(host.annotation(doc.id)).unwrap();
    block_on(annotations.refresh(CancelToken::new())).unwrap();
    let root = block_on(
        annotations.create(
            pages[0].page,
            serde_json::json!({
                "subtype": "square", "box": { "x": 72, "y": 72, "width": 100, "height": 50 }
            })
            .to_string(),
            None,
            None,
            None,
            CancelToken::new(),
        ),
    )
    .unwrap();
    let threads = annotations.threads();
    let reply = block_on(threads.reply(root.clone(), "Agreed".into(), CancelToken::new())).unwrap();
    let result = block_on(threads.delete_thread(root.clone(), CancelToken::new())).unwrap();
    assert!(result.failed.is_empty(), "{result:?}");
    assert!(result.deleted.contains(&root) && result.deleted.contains(&reply), "{result:?}");
    assert!(block_on(annotations.get(root)).unwrap().is_none());
    assert!(block_on(annotations.get(reply)).unwrap().is_none());
}

use epdf_plugin_form::ffi::{
    FormConfig, FormFieldDetail, FormKind, FormValidation, FormValueInput,
};

fn text_value(text: &str) -> FormValueInput {
    FormValueInput::Value { value: Some(text.into()) }
}

const FORM: &str = "tooling/engine-conformance/fixtures/form_fields.pdf";

fn with_form() -> Arc<ViewerHost> {
    let config = ViewerConfig {
        interaction: true,
        annotation: Some(String::new()),
        form: Some(FormConfig { validation: Some(FormValidation::None) }),
        ..Default::default()
    };
    let host = ViewerHost::new(config, Arc::new(Delegate)).unwrap();
    block_on(host.start()).unwrap();
    host
}

#[test]
fn the_fixtures_fields_list_with_widget_refs() {
    let host = with_form();
    let doc = block_on(host.open_document(test_support::fixture(FORM), options())).unwrap();
    let form = block_on(host.form(doc.id)).unwrap();
    block_on(form.refresh(CancelToken::new())).unwrap();
    let fields = block_on(form.fields(None)).unwrap();
    assert!(!fields.is_empty());
    assert!(fields.iter().flat_map(|f| &f.widgets).all(|w| w.annotation_ref.is_some()));
}

#[test]
fn a_text_field_fills_through_the_native_engine() {
    let host = with_form();
    let doc = block_on(host.open_document(test_support::fixture(FORM), options())).unwrap();
    let form = block_on(host.form(doc.id)).unwrap();
    block_on(form.refresh(CancelToken::new())).unwrap();
    let text = block_on(form.fields(None))
        .unwrap()
        .into_iter()
        .find(|f| matches!(f.detail, FormFieldDetail::Text { .. }) && !f.read_only)
        .expect("form_fields.pdf has a writable text field");
    block_on(form.set_value(text.field_ref.clone(), text_value("Filled"), CancelToken::new()))
        .unwrap();
    let again = block_on(form.field(text.field_ref)).unwrap().unwrap();
    assert!(matches!(again.detail, FormFieldDetail::Text { value, .. } if value == "Filled"));
}

#[test]
fn a_checkbox_is_checked_by_its_on_state() {
    let host = with_form();
    let doc = block_on(host.open_document(test_support::fixture(FORM), options())).unwrap();
    let form = block_on(host.form(doc.id)).unwrap();
    block_on(form.refresh(CancelToken::new())).unwrap();
    let field = block_on(form.fields(None))
        .unwrap()
        .into_iter()
        .find(|f| matches!(f.detail, FormFieldDetail::Checkbox { .. }) && !f.read_only)
        .expect("form_fields.pdf has a writable checkbox");
    let on_state = field.widgets[0].toggle.as_ref().unwrap().on_state.clone();
    // The fixture's box starts checked; clear it so checking it is a change.
    let cleared = block_on(form.set_value(
        field.field_ref.clone(),
        FormValueInput::Checked { checked: false },
        CancelToken::new(),
    ))
    .unwrap();
    assert_eq!(cleared.status, epdf_plugin_form::ffi::FormSetValueStatus::Applied);
    let off = block_on(form.field(field.field_ref.clone())).unwrap().unwrap();
    assert_eq!(off.widgets[0].toggle.as_ref().map(|t| t.checked), Some(false), "{off:?}");
    let checked = block_on(form.set_value(
        field.field_ref.clone(),
        FormValueInput::Checked { checked: true },
        CancelToken::new(),
    ))
    .unwrap();
    assert_eq!(checked.status, epdf_plugin_form::ffi::FormSetValueStatus::Applied);
    let read = block_on(form.field(field.field_ref)).unwrap().unwrap();
    assert!(matches!(read.detail, FormFieldDetail::Checkbox { checked: true, .. }), "{read:?}");
    // Checked means the widget shows its own on state, the one it had.
    let toggle = read.widgets[0].toggle.as_ref().expect("a checkbox widget without its toggle");
    assert_eq!((toggle.on_state.as_str(), toggle.checked), (on_state.as_str(), true));
}

#[test]
fn a_reset_restores_the_default_through_the_native_engine() {
    let reports = Arc::new(Reports::default());
    let config = ViewerConfig {
        interaction: true,
        form: Some(FormConfig { validation: Some(FormValidation::None) }),
        ..Default::default()
    };
    let host = ViewerHost::new(config, reports.clone()).unwrap();
    block_on(host.start()).unwrap();
    let doc = block_on(host.open_document(test_support::fixture(FORM), options())).unwrap();
    let form = block_on(host.form(doc.id)).unwrap();
    block_on(form.refresh(CancelToken::new())).unwrap();
    let text = block_on(form.fields(None))
        .unwrap()
        .into_iter()
        .find(|f| matches!(f.detail, FormFieldDetail::Text { .. }) && !f.read_only)
        .unwrap();
    block_on(form.set_value(text.field_ref.clone(), text_value("Changed"), CancelToken::new()))
        .unwrap();
    block_on(form.reset(Some(vec![text.field_ref.clone()]), CancelToken::new())).unwrap();
    let read = block_on(form.field(text.field_ref)).unwrap().unwrap();
    let FormFieldDetail::Text { value, default_value, .. } = read.detail else { unreachable!() };
    assert_eq!(value, default_value);
    assert_eq!(*reports.0.lock().unwrap(), Vec::<String>::new());
}

/// A form's values out of one copy and into a fresh one by full name
/// (`exportValues`, `importValues`), and its fields as a bundle
/// (`forms.export` and `forms.import`, which replaced FDF upstream in
/// 7f0b73a3c) copied into another document.
#[test]
fn a_form_bundle_export_fills_a_fresh_copy() {
    let host = with_form();
    let bytes = test_support::fixture(FORM);
    let first = block_on(host.open_document(bytes.clone(), options())).unwrap();
    let form = block_on(host.form(first.id)).unwrap();
    block_on(form.refresh(CancelToken::new())).unwrap();
    let text = block_on(form.fields(None))
        .unwrap()
        .into_iter()
        .find(|f| matches!(f.detail, FormFieldDetail::Text { .. }) && !f.read_only)
        .unwrap();
    block_on(form.set_value(text.field_ref.clone(), text_value("Round trip"), CancelToken::new()))
        .unwrap();
    let values = block_on(form.export_values()).unwrap();
    let export = block_on(form.export(None, CancelToken::new())).unwrap();
    let bundle: serde_json::Value = serde_json::from_str(&export).expect("a bundle");
    assert_eq!(bundle["format"], "embedpdf/form");
    assert!(bundle["fields"].as_array().is_some_and(|f| !f.is_empty()), "{bundle}");
    let second = block_on(host.open_document(bytes.clone(), options())).unwrap();
    let fresh = block_on(host.form(second.id)).unwrap();
    block_on(fresh.refresh(CancelToken::new())).unwrap();
    // The text field's value, by its full name. (The whole export would
    // also name `inline.direct`, a field with no object number. Its write
    // resolves the field again by the number the read found, 0, and is
    // refused `NotFound` ("form field not found: object 0"), failing the
    // batch: the TypeScript engine answers the same (`formChanges.ts`
    // `writeValue`, the `direct-field-refused` vector).)
    let values: serde_json::Value = serde_json::from_str(&values).unwrap();
    let one = serde_json::json!({ text.name.clone(): values[&text.name].clone() });
    assert_eq!(one[&text.name], "Round trip");
    let result = block_on(fresh.import_values(one.to_string(), CancelToken::new())).unwrap();
    assert!(result.failed.is_empty(), "{result:?}");
    let imported = block_on(fresh.field(text.field_ref)).unwrap().unwrap();
    assert!(
        matches!(imported.detail, FormFieldDetail::Text { value, .. } if value == "Round trip")
    );
    // The bundle's fields copy into a document without a form, page by
    // page position (`BundleImportPages`, `transfer/bundle.ts:37-40`).
    let blank =
        block_on(host.open_document(test_support::fixture(test_support::REPORT), options()))
            .unwrap();
    let blank_form = block_on(host.form(blank.id)).unwrap();
    block_on(blank_form.refresh(CancelToken::new())).unwrap();
    let before = block_on(blank_form.fields(None)).unwrap().len();
    let options = serde_json::json!({ "attribution": "stamp", "pages": "by-position" }).to_string();
    let result = block_on(blank_form.import(export, options, CancelToken::new())).unwrap();
    assert!(!result.fields.is_empty(), "{}", result.dropped_json);
    assert_eq!(block_on(blank_form.fields(None)).unwrap().len(), before + result.fields.len());
}

#[test]
fn a_document_without_a_form_lists_no_fields() {
    let host = with_form();
    let doc = block_on(host.open_document(test_support::fixture(test_support::REPORT), options()))
        .unwrap();
    let form = block_on(host.form(doc.id)).unwrap();
    block_on(form.refresh(CancelToken::new())).unwrap();
    assert!(block_on(form.fields(None)).unwrap().is_empty());
    assert_eq!(block_on(form.snapshot()).unwrap().map(|s| s.form_kind), Some(FormKind::None));
}

/// A field the form creates has its widget, by annotation ref; the widget
/// is the form's, not an annotation record: "Form fields' widgets aren't
/// annotation records: they come with the form" (`sync/records.ts:5-6`).
#[test]
fn a_created_fields_widget_comes_with_the_form_not_the_annotations() {
    let host = with_form();
    let doc = block_on(host.open_document(test_support::fixture(test_support::REPORT), options()))
        .unwrap();
    let page = block_on(host.pages(doc.id.clone())).unwrap()[0].page;
    let form = block_on(host.form(doc.id.clone())).unwrap();
    let annotations = block_on(host.annotation(doc.id)).unwrap();
    block_on(form.refresh(CancelToken::new())).unwrap();
    block_on(annotations.refresh(CancelToken::new())).unwrap();
    let created = block_on(form.create(
        epdf_plugin_form::ffi::FormCreateFieldInput {
            family: epdf_ffi::FormFieldFamily::Text,
            page,
            bounds: epdf_ffi::Rect { x: 72.0, y: 72.0, width: 200.0, height: 24.0 },
            name: "added".into(),
            options: None,
            export_value: None,
            purpose: None,
            format: None,
            group_id: None,
            assignment: None,
            placeholder: None,
            takes_image: None,
            layout: None,
        },
        CancelToken::new(),
    ))
    .unwrap();
    let widget =
        created.widgets.iter().find_map(|w| w.annotation_ref.clone()).expect("the widget's ref");
    let field = block_on(form.field(created.field_ref)).unwrap().expect("the created field");
    assert!(field.widgets.iter().any(|w| w.annotation_ref.as_ref() == Some(&widget)));
    block_on(annotations.refresh(CancelToken::new())).unwrap();
    assert!(block_on(annotations.get(widget)).unwrap().is_none());
}

#[test]
fn without_its_config_the_form_plugin_is_not_installed() {
    let host = started();
    let doc = block_on(host.open_document(test_support::fixture(test_support::REPORT), options()))
        .unwrap();
    assert!(block_on(host.form(doc.id)).is_err());
}

use epdf_plugin_redaction::ffi::{RedactionConfig, RedactionPageStatus};

fn with_redaction() -> Arc<ViewerHost> {
    let config = ViewerConfig {
        interaction: true,
        annotation: Some(String::new()),
        search: Some(SearchConfig::default()),
        redaction: Some(RedactionConfig::default()),
        ..Default::default()
    };
    let host = ViewerHost::new(config, Arc::new(Delegate)).unwrap();
    block_on(host.start()).unwrap();
    host
}

#[test]
fn a_native_viewer_can_apply() {
    let host = with_redaction();
    let doc = block_on(host.open_document(test_support::fixture(test_support::REPORT), options()))
        .unwrap();
    let redaction = block_on(host.redaction(doc.id)).unwrap();
    assert!(block_on(redaction.can_apply()).unwrap());
    assert!(block_on(redaction.can_mark()).unwrap());
}

#[test]
fn applying_a_page_removes_its_marked_text() {
    let host = with_redaction();
    let doc = block_on(host.open_document(test_support::fixture(test_support::REPORT), options()))
        .unwrap();
    let search = block_on(host.search(doc.id.clone())).unwrap();
    let annotations = block_on(host.annotation(doc.id.clone())).unwrap();
    let redaction = block_on(host.redaction(doc.id)).unwrap();
    block_on(annotations.refresh(CancelToken::new())).unwrap();
    let query = || SearchQuery { text: "Report".into(), ..Default::default() };
    let before = block_on(search.find_all(query(), None, CancelToken::new())).unwrap();
    assert!(!before.is_empty(), "report.pdf contains \"Report\"");
    let page = before[0].page;
    let marks =
        block_on(redaction.mark_matches(query(), Some(vec![page]), CancelToken::new())).unwrap();
    assert!(!marks.is_empty());
    assert_eq!(block_on(redaction.pending(Some(page))).unwrap().len(), marks.len());
    let result = block_on(redaction.apply_pages(vec![page], CancelToken::new())).unwrap();
    assert_eq!(result.results[0].page, page);
    assert_eq!(result.results[0].status, RedactionPageStatus::Applied);
    let after = block_on(search.find_all(query(), None, CancelToken::new())).unwrap();
    assert!(after.iter().all(|hit| hit.page != page), "{after:?}");
    assert!(block_on(redaction.pending(Some(page))).unwrap().is_empty());
}

/// `LocalDocumentRedactionService.apply` asserts `doc.pages.modify`,
/// `doc.annotate.modify` and `doc.redact`, in that order. Without any one of
/// them every apply is refused, and the marks and the text stay.
#[test]
fn applying_without_any_one_of_its_capabilities_is_refused_and_changes_nothing() {
    const NEEDED: [&str; 3] = ["doc.pages.modify", "doc.annotate.modify", "doc.redact"];
    for missing in NEEDED {
        let scope = ["doc.open", "doc.annotate.read", "doc.text.search", "doc.text.copy"]
            .into_iter()
            .chain(["annotations:create:all"])
            .chain(NEEDED.into_iter().filter(|c| *c != missing));
        let config = ViewerConfig {
            scope: Some(scope.map(str::to_owned).collect()),
            interaction: true,
            annotation: Some(String::new()),
            search: Some(SearchConfig::default()),
            redaction: Some(RedactionConfig::default()),
            ..Default::default()
        };
        let host = ViewerHost::new(config, Arc::new(Delegate)).unwrap();
        block_on(host.start()).unwrap();
        let doc =
            block_on(host.open_document(test_support::fixture(test_support::REPORT), options()))
                .unwrap();
        let search = block_on(host.search(doc.id.clone())).unwrap();
        let annotations = block_on(host.annotation(doc.id.clone())).unwrap();
        let redaction = block_on(host.redaction(doc.id)).unwrap();
        block_on(annotations.refresh(CancelToken::new())).unwrap();
        let query = || SearchQuery { text: "Report".into(), ..Default::default() };
        let hits = || block_on(search.find_all(query(), None, CancelToken::new())).unwrap().len();
        let before = hits();
        assert!(before > 0, "report.pdf contains \"Report\"");
        let marks =
            block_on(redaction.mark_matches(query(), None, CancelToken::new())).expect(missing);
        let page = marks[0].page;
        let refs: Vec<_> = marks.iter().map(|mark| mark.annotation_ref.clone()).collect();
        assert!(!block_on(redaction.can_apply()).unwrap(), "{missing}");
        for (call, outcome) in [
            ("apply", block_on(redaction.apply(refs, CancelToken::new()))),
            ("apply_pages", block_on(redaction.apply_pages(vec![page], CancelToken::new()))),
            ("apply_all", block_on(redaction.apply_all(CancelToken::new()))),
        ] {
            let Err(error) = outcome else { panic!("{call} went through without {missing}") };
            assert_eq!(kernel_code(&error), Some("permission-denied"), "{call}: {error:?}");
            assert!(kernel_detail(&error).contains(missing), "{call}: {error:?}");
        }
        block_on(annotations.refresh(CancelToken::new())).unwrap();
        assert_eq!(block_on(redaction.pending(None)).unwrap().len(), marks.len(), "{missing}");
        assert_eq!(hits(), before, "{missing}");
    }
}

/// A mark made before the document was certified (P=1) is there after, but
/// applying it is `ProtectedDocument`, whatever the scope grants.
#[test]
fn applying_a_mark_in_a_document_certified_since_is_refused() {
    let host = ViewerHost::new(
        ViewerConfig {
            interaction: true,
            annotation: Some(String::new()),
            search: Some(SearchConfig::default()),
            redaction: Some(RedactionConfig::default()),
            form: Some(Default::default()),
            signature: Some(SignatureConfig { allow_certify: Some(true), ..Default::default() }),
            ..Default::default()
        },
        Arc::new(Delegate),
    )
    .unwrap();
    block_on(host.start()).unwrap();
    host.set_signature_signer(Some(Arc::new(common::TestSigner::load(false))), None);
    let doc = open_signing(&host, "unsigned_sigfield.pdf");
    let page = block_on(host.pages(doc.clone())).unwrap()[0].page;
    let annotations = block_on(host.annotation(doc.clone())).unwrap();
    let redaction = block_on(host.redaction(doc.clone())).unwrap();
    block_on(annotations.refresh(CancelToken::new())).unwrap();
    let mark = block_on(redaction.mark_page(page, CancelToken::new())).unwrap();
    assert!(block_on(redaction.can_apply()).unwrap());

    let s = block_on(host.signature(doc)).unwrap();
    block_on(s.refresh(CancelToken::new())).unwrap();
    let field = block_on(s.unsigned_fields()).unwrap()[0].field.clone();
    let input = SignatureSignInput { certify: Some(1), ..sign_input(field) };
    block_on(s.sign(input, None, CancelToken::new(), None)).unwrap();

    for (call, outcome) in [
        ("apply", block_on(redaction.apply(vec![mark.annotation_ref.clone()], CancelToken::new()))),
        ("apply_pages", block_on(redaction.apply_pages(vec![page], CancelToken::new()))),
        ("apply_all", block_on(redaction.apply_all(CancelToken::new()))),
    ] {
        let Err(error) = outcome else { panic!("{call} went through") };
        // `toPluginError` codes `ProtectedDocument` `permission-denied`; the
        // message is `describeProtection`'s.
        assert_eq!(kernel_code(&error), Some("permission-denied"), "{call}: {error:?}");
        assert!(kernel_detail(&error).contains("certif"), "{call}: {error:?}");
    }
    block_on(annotations.refresh(CancelToken::new())).unwrap();
    assert_eq!(block_on(redaction.pending(None)).unwrap().len(), 1);
    let checked = block_on(s.signatures()).unwrap();
    assert!(checked.iter().any(|info| info.signed));
}

#[test]
fn without_its_config_the_redaction_plugin_is_not_installed() {
    let host = started();
    let doc = block_on(host.open_document(test_support::fixture(test_support::REPORT), options()))
        .unwrap();
    assert!(block_on(host.redaction(doc.id)).is_err());
}

use epdf_plugin_measurement::ffi::{
    MeasurementConfig, MeasurementPageTarget, MeasurementReading, MeasurementScaleChangeOptions,
    MeasurementScaleSource,
};

fn with_measurement() -> Arc<ViewerHost> {
    let config = ViewerConfig {
        interaction: true,
        annotation: Some(String::new()),
        measurement: Some(MeasurementConfig::default()),
        ..Default::default()
    };
    let host = ViewerHost::new(config, Arc::new(Delegate)).unwrap();
    block_on(host.start()).unwrap();
    host
}

#[test]
fn a_measurement_scale_persists_through_the_native_engine() {
    let host = with_measurement();
    let doc = block_on(host.open_document(test_support::fixture(test_support::REPORT), options()))
        .unwrap();
    let page = block_on(host.pages(doc.id.clone())).unwrap()[0].page;
    let m = block_on(host.measurement(doc.id.clone())).unwrap();
    block_on(m.ensure_loaded(page, CancelToken::new())).unwrap();
    let before = block_on(m.page_scale(page)).unwrap();
    assert!(before.persistent, "the native engine answers page.measure");
    assert_eq!(before.source, MeasurementScaleSource::Default);
    let preset = block_on(m.presets()).unwrap()[0].id.clone();
    let reports = block_on(m.set_preset(
        MeasurementPageTarget::Page { page },
        preset,
        MeasurementScaleChangeOptions::default(),
        CancelToken::new(),
    ))
    .unwrap();
    assert_eq!(reports.len(), 1);
    assert_eq!(block_on(m.page_scale(page)).unwrap().source, MeasurementScaleSource::Owned);
    let reading = block_on(m.measure_distance(
        page,
        epdf_ffi::Point { x: 0.0, y: 0.0 },
        epdf_ffi::Point { x: 72.0, y: 0.0 },
    ))
    .unwrap();
    assert!(matches!(reading, MeasurementReading::Value { .. }), "{reading:?}");
}

#[test]
fn a_foreign_scale_is_read_and_kept_through_the_native_engine() {
    let host = with_measurement();
    let doc =
        block_on(host.open_document(
            test_support::fixture(test_support::MEASURE_FOREIGN_VIEWPORT),
            options(),
        ))
        .unwrap();
    let page = block_on(host.pages(doc.id.clone())).unwrap()[0].page;
    let m = block_on(host.measurement(doc.id.clone())).unwrap();
    block_on(m.ensure_loaded(page, CancelToken::new())).unwrap();
    let foreign = block_on(m.page_scale(page)).unwrap();
    assert_eq!(foreign.source, MeasurementScaleSource::Foreign);
    assert_eq!(foreign.measure.unwrap().ratio.as_deref(), Some("1 in = 1 m"));
    let preset = block_on(m.presets()).unwrap()[0].id.clone();
    block_on(m.set_preset(
        MeasurementPageTarget::Page { page },
        preset,
        MeasurementScaleChangeOptions::default(),
        CancelToken::new(),
    ))
    .unwrap();
    assert_eq!(block_on(m.page_scale(page)).unwrap().source, MeasurementScaleSource::Owned);
    block_on(m.clear_scale(
        MeasurementPageTarget::Page { page },
        MeasurementScaleChangeOptions::default(),
        CancelToken::new(),
    ))
    .unwrap();
    assert_eq!(block_on(m.page_scale(page)).unwrap().source, MeasurementScaleSource::Foreign);
}

#[test]
fn without_its_config_the_measurement_plugin_is_not_installed() {
    let host = with_annotation();
    let doc = block_on(host.open_document(test_support::fixture(test_support::REPORT), options()))
        .unwrap();
    assert!(block_on(host.measurement(doc.id)).is_err());
}

use epdf_plugin_stamp::ffi::{StampAddAssetInput, StampAssetFilter, StampConfig};

fn with_stamp() -> Arc<ViewerHost> {
    let config = ViewerConfig {
        interaction: true,
        annotation: Some(String::new()),
        stamp: Some(StampConfig::default()),
        ..Default::default()
    };
    let host = ViewerHost::new(config, Arc::new(Delegate)).unwrap();
    block_on(host.start()).unwrap();
    host
}

fn stamps_pdf() -> Vec<u8> {
    std::fs::read(test_support::workspace_root().join("packages/default-stamps/en/stamps.pdf"))
        .unwrap()
}

/// A store in memory, for persistence over a real engine.
#[derive(Default)]
struct MemoryStampStore(Mutex<Vec<epdf_plugin_stamp::ffi::StoredStampLibrary>>);

impl epdf_plugin_stamp::ffi::StampLibraryStore for MemoryStampStore {
    fn list(&self) -> Result<Vec<epdf_plugin_stamp::ffi::StoredStampLibrary>, epdf_ffi::HostError> {
        Ok(self.0.lock().unwrap().clone())
    }
    fn put(&self, id: String, bytes: Vec<u8>) -> Result<(), epdf_ffi::HostError> {
        let mut rows = self.0.lock().unwrap();
        rows.retain(|r| r.id != id);
        rows.push(epdf_plugin_stamp::ffi::StoredStampLibrary { id, bytes });
        Ok(())
    }
    fn delete(&self, id: String) -> Result<(), epdf_ffi::HostError> {
        self.0.lock().unwrap().retain(|r| r.id != id);
        Ok(())
    }
}

/// Wait up to two seconds for `store` to hold `rows` libraries.
fn stored(store: &MemoryStampStore, rows: usize) -> usize {
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        let n = store.0.lock().unwrap().len();
        if n == rows || Instant::now() > deadline {
            return n;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn a_dropped_persist_registration_keeps_writing_until_unregistered() {
    let host = with_stamp();
    let stamp = block_on(host.stamp()).unwrap();
    let store = Arc::new(MemoryStampStore::default());
    let registration = block_on(stamp.persist(store.clone(), Vec::new())).unwrap();
    let unregister = {
        let registration = registration.clone();
        move || registration.unregister()
    };
    // The bug this pins: the old `StampPersistence` stopped when dropped.
    drop(registration);
    block_on(stamp.import_library(stamps_pdf(), Default::default(), CancelToken::new())).unwrap();
    assert_eq!(stored(&store, 1), 1, "a dropped registration stopped persisting");
    unregister();
    block_on(stamp.import_library(stamps_pdf(), Default::default(), CancelToken::new())).unwrap();
    assert_eq!(block_on(stamp.libraries(None)).unwrap().len(), 2);
    assert_eq!(stored(&store, 2), 1, "an unregistered persist kept writing");
}

#[test]
fn a_stamp_library_imports_and_places_over_pdfium() {
    let host = with_stamp();
    let stamp = block_on(host.stamp()).unwrap();
    let library =
        block_on(stamp.import_library(stamps_pdf(), Default::default(), CancelToken::new()))
            .unwrap();
    let filter = StampAssetFilter { library_id: Some(library.clone()), ..Default::default() };
    let assets = block_on(stamp.assets(Some(filter))).unwrap();
    assert!(!assets.is_empty());
    assert_eq!(block_on(stamp.library(library)).unwrap().unwrap().asset_ids.len(), assets.len());
    let preview = block_on(stamp.asset_preview(assets[0].id.clone())).unwrap().unwrap();
    assert_eq!(preview.mime_type.as_deref(), Some("image/png"));
    assert!(preview.bytes.unwrap().starts_with(b"\x89PNG"));
    let doc = block_on(host.open_document(test_support::fixture(test_support::REPORT), options()))
        .unwrap();
    let page = block_on(host.pages(doc.id.clone())).unwrap()[0].page;
    let at = epdf_ffi::Point { x: 100.0, y: 100.0 };
    let placed = block_on(stamp.place_asset(
        doc.id.clone(),
        assets[0].id.clone(),
        page,
        at,
        None,
        None,
        CancelToken::new(),
    ))
    .unwrap();
    let annotations = block_on(host.annotation(doc.id)).unwrap();
    assert!(block_on(annotations.get(placed)).unwrap().is_some());
}

#[test]
fn a_plain_pdf_imports_one_asset_per_page() {
    let host = with_stamp();
    let stamp = block_on(host.stamp()).unwrap();
    let report = test_support::fixture(test_support::REPORT);
    let library =
        block_on(stamp.import_library(report, Default::default(), CancelToken::new())).unwrap();
    let filter = StampAssetFilter { library_id: Some(library), ..Default::default() };
    let assets = block_on(stamp.assets(Some(filter))).unwrap();
    // report.pdf has 14 pages (`a_document_opens_and_lists_its_pages`).
    assert_eq!(assets.len(), 14);
    assert_eq!((assets[0].name.as_str(), assets[0].label.as_str()), ("Stamp1", "Stamp1"));
}

#[test]
fn a_library_pdf_whose_flags_forbid_copying_and_changing_still_imports() {
    // The asset engine opens library bytes with every permission, as
    // upstream's does (`asset-engine.ts`, `{ scope: ['*'] }`): the file's
    // flags are no reason to refuse an import. The USCIS Form I-140 allows
    // neither copying nor changing pages.
    let host = with_stamp();
    let stamp = block_on(host.stamp()).unwrap();
    let restricted =
        test_support::fixture("packages/engine/main/test/fixtures/uscis-i-140-protected.pdf");
    let library =
        block_on(stamp.import_library(restricted, Default::default(), CancelToken::new())).unwrap();
    let filter = StampAssetFilter { library_id: Some(library), ..Default::default() };
    assert!(!block_on(stamp.assets(Some(filter))).unwrap().is_empty());
}

#[test]
fn importing_bytes_that_are_not_a_pdf_is_invalid_input() {
    let host = with_stamp();
    let stamp = block_on(host.stamp()).unwrap();
    let png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
    let error =
        block_on(stamp.import_library(png, Default::default(), CancelToken::new())).unwrap_err();
    match error {
        // The engine's `InvalidArg`, as `toPluginError` codes it.
        ViewerError::Kernel { code, .. } => assert_eq!(code.as_deref(), Some("invalid-input")),
        other => panic!("{other:?}"),
    }
    assert!(block_on(stamp.libraries(None)).unwrap().is_empty());
}

#[test]
fn a_library_created_natively_takes_a_pdf_asset() {
    let host = with_stamp();
    let stamp = block_on(host.stamp()).unwrap();
    let library =
        block_on(stamp.create_library("Mine".into(), Default::default(), CancelToken::new()))
            .unwrap();
    let input = StampAddAssetInput {
        library_id: Some(library.clone()),
        label: Some("Colors".into()),
        source: Some(test_support::fixture(test_support::COLORS)),
        ..Default::default()
    };
    let asset = block_on(stamp.create_asset(input, CancelToken::new())).unwrap();
    assert!(block_on(stamp.read_asset_bytes(asset)).unwrap().unwrap().starts_with(b"%PDF"));
    let exported = block_on(stamp.export_library(library, CancelToken::new())).unwrap();
    assert!(exported.starts_with(b"%PDF"));
}

/// A raster asset is flattened into its page (`pages.flatten`) by the asset
/// engine, whose documents hold every permission: the viewer's own scope is
/// no reason to refuse it.
#[test]
fn a_raster_asset_is_flattened_whatever_the_viewers_scope() {
    let config = ViewerConfig {
        scope: Some(vec!["doc.open".into()]),
        interaction: true,
        annotation: Some(String::new()),
        stamp: Some(StampConfig::default()),
        ..Default::default()
    };
    let host = ViewerHost::new(config, Arc::new(Delegate)).unwrap();
    block_on(host.start()).unwrap();
    let stamp = block_on(host.stamp()).unwrap();
    let library =
        block_on(stamp.create_library("Mine".into(), Default::default(), CancelToken::new()))
            .unwrap();
    let input = StampAddAssetInput {
        library_id: Some(library),
        label: Some("Raster".into()),
        source: Some(test_support::fixture("tooling/engine-conformance/fixtures/tiny.png")),
        ..Default::default()
    };
    let asset = block_on(stamp.create_asset(input, CancelToken::new())).unwrap();
    assert!(block_on(stamp.read_asset_bytes(asset)).unwrap().unwrap().starts_with(b"%PDF"));
}

#[test]
fn an_authored_mark_is_exported_through_the_native_engine() {
    // Ink and text marks are drawn as annotations and exported through
    // `page.annotations.exportAppearance` (`write/assets.ts:223`).
    let host = with_stamp();
    let stamp = block_on(host.stamp()).unwrap();
    let library =
        block_on(stamp.create_library("Mine".into(), Default::default(), CancelToken::new()))
            .unwrap();
    let stroke = vec![epdf_ffi::Point { x: 0.0, y: 0.0 }, epdf_ffi::Point { x: 40.0, y: 20.0 }];
    let input = StampAddAssetInput {
        library_id: Some(library),
        mark: Some(epdf_plugin_stamp::ffi::StampMark::Ink {
            strokes: vec![stroke],
            color: None,
            stroke_width: None,
        }),
        ..Default::default()
    };
    let asset = block_on(stamp.create_asset(input, CancelToken::new())).unwrap();
    assert!(block_on(stamp.read_asset_bytes(asset)).unwrap().unwrap().starts_with(b"%PDF"));
}

/// No annotations to copy: the engine's export refuses an empty list.
#[test]
fn create_asset_from_no_annotations_is_invalid_input() {
    let host = with_stamp();
    let stamp = block_on(host.stamp()).unwrap();
    let doc = block_on(host.open_document(test_support::fixture(test_support::REPORT), options()))
        .unwrap();
    let page = block_on(host.pages(doc.id.clone())).unwrap()[0].page;
    let error = block_on(stamp.create_asset_from_annotations(
        doc.id,
        page,
        Vec::new(),
        StampAddAssetInput::default(),
        CancelToken::new(),
    ))
    .unwrap_err();
    match error {
        ViewerError::Kernel { code, .. } => assert_eq!(code.as_deref(), Some("invalid-input")),
        other => panic!("{other:?}"),
    }
}

#[test]
fn dropping_the_host_mid_import_joins_the_asset_engine_thread() {
    let host = with_stamp();
    let stamp = block_on(host.stamp()).unwrap();
    // The asset engine starts on the first open.
    block_on(stamp.import_library(stamps_pdf(), Default::default(), CancelToken::new())).unwrap();
    let assets = block_on(host.asset_engine_thread_witness()).unwrap().unwrap();
    assert!(assets.upgrade().is_some());
    // Started (the job is posted on the first poll) and never finished.
    let mut importing =
        Box::pin(stamp.import_library(stamps_pdf(), Default::default(), CancelToken::new()));
    assert!((&mut importing).now_or_never().is_none());
    drop(host);
    assert!(assets.upgrade().is_none(), "the asset engine thread outlived its host");
    drop(importing);
}

#[test]
fn placing_into_a_closed_document_fails_and_clears_its_arming() {
    let host = with_stamp();
    let stamp = block_on(host.stamp()).unwrap();
    let library =
        block_on(stamp.import_library(stamps_pdf(), Default::default(), CancelToken::new()))
            .unwrap();
    let filter = StampAssetFilter { library_id: Some(library), ..Default::default() };
    let asset = block_on(stamp.assets(Some(filter))).unwrap()[0].id.clone();
    let doc = block_on(host.open_document(test_support::fixture(test_support::REPORT), options()))
        .unwrap();
    let page = block_on(host.pages(doc.id.clone())).unwrap()[0].page;
    block_on(stamp.arm_asset(doc.id.clone(), asset.clone(), None, CancelToken::new())).unwrap();
    assert!(block_on(stamp.armed_asset(doc.id.clone())).unwrap().is_some());
    block_on(host.close_document(doc.id.clone())).unwrap();
    let at = epdf_ffi::Point { x: 10.0, y: 10.0 };
    let error = block_on(stamp.place_asset(
        doc.id.clone(),
        asset,
        page,
        at,
        None,
        None,
        CancelToken::new(),
    ))
    .unwrap_err();
    match error {
        // `assertMayPlace` (`canPlace`, `read/catalog.ts:45-49`): a document
        // the kernel no longer has has no annotation plugin to create in.
        ViewerError::Kernel { name, code, detail } => {
            assert_eq!(
                (name.as_str(), code.as_deref()),
                ("PluginError", Some("permission-denied"))
            );
            assert!(detail.contains("annotations:create"), "{detail}");
        }
        other => panic!("{other:?}"),
    }
    assert!(block_on(stamp.armed_asset(doc.id)).unwrap().is_none());
}

#[test]
fn a_library_edit_leaves_an_open_documents_pages_alone() {
    // The asset engine shares the kernel thread with the viewer's engine; its
    // documents must not be mistaken for the viewer's.
    let host = with_stamp();
    let stamp = block_on(host.stamp()).unwrap();
    // Two open documents, so the import and the delete (each opening a
    // library document of its own) both have a viewer document to collide with.
    let _first =
        block_on(host.open_document(test_support::fixture(test_support::COLORS), options()))
            .unwrap();
    let doc = block_on(host.open_document(test_support::fixture(test_support::REPORT), options()))
        .unwrap();
    let before = block_on(host.pages(doc.id.clone())).unwrap();
    let library =
        block_on(stamp.import_library(stamps_pdf(), Default::default(), CancelToken::new()))
            .unwrap();
    let filter = StampAssetFilter { library_id: Some(library), ..Default::default() };
    let asset = block_on(stamp.assets(Some(filter))).unwrap()[0].id.clone();
    block_on(stamp.delete_asset(asset, CancelToken::new())).unwrap();
    assert_eq!(block_on(host.pages(doc.id)).unwrap(), before);
}

#[test]
fn without_its_config_the_stamp_plugin_is_not_installed() {
    let host = started();
    assert!(block_on(host.stamp()).is_err());
}

fn with_page_edit() -> Arc<ViewerHost> {
    let config = ViewerConfig {
        page_edit: true,
        render: Some(RenderConfig::default()),
        ..Default::default()
    };
    let host = ViewerHost::new(config, Arc::new(Delegate)).unwrap();
    block_on(host.start()).unwrap();
    host
}

#[test]
fn rotating_twice_reads_the_rotation_the_first_edit_left() {
    let host = with_page_edit();
    let doc = block_on(host.open_document(test_support::fixture(test_support::REPORT), options()))
        .unwrap();
    let edit = block_on(host.page_edit(doc.id.clone())).unwrap();
    let first = block_on(host.pages(doc.id.clone())).unwrap()[0].page;
    block_on(edit.rotate_by(vec![first], PageEditTurn::Clockwise, CancelToken::new())).unwrap();
    let layout =
        block_on(edit.rotate_by(vec![first], PageEditTurn::Clockwise, CancelToken::new())).unwrap();
    assert_eq!(layout.pages[0].rotation, 180);
    assert_eq!(block_on(host.pages(doc.id)).unwrap()[0].rotation, 180);
}

#[test]
fn an_inserted_blank_page_renders() {
    let host = with_page_edit();
    let doc = block_on(host.open_document(test_support::fixture(test_support::REPORT), options()))
        .unwrap();
    let edit = block_on(host.page_edit(doc.id.clone())).unwrap();
    let first = block_on(host.pages(doc.id.clone())).unwrap()[0].page;
    let options = PageEditBlankOptions {
        placement: Some(PageEditPlacement::After { page: first }),
        ..Default::default()
    };
    let insertion = block_on(edit.insert_blank(options, CancelToken::new())).unwrap();
    assert_eq!(insertion.pages.len(), 15);
    assert_eq!(insertion.pages[1].page, insertion.inserted[0]);
    let render = block_on(host.render(doc.id)).unwrap();
    let image = block_on(render.render_page(
        insertion.inserted[0],
        RenderPageOptions::default(),
        CancelToken::new(),
    ))
    .unwrap();
    assert!(image.width > 0 && image.height > 0);
}

#[test]
fn extracting_and_duplicating_leave_nothing_in_the_host_table() {
    let host = with_page_edit();
    let doc = block_on(host.open_document(test_support::fixture(test_support::REPORT), options()))
        .unwrap();
    let edit = block_on(host.page_edit(doc.id.clone())).unwrap();
    let before = block_on(host.host_table_entries()).unwrap();
    let pages: Vec<PageRef> =
        block_on(host.pages(doc.id.clone())).unwrap().iter().take(2).map(|p| p.page).collect();
    let pdf = block_on(edit.extract(pages.clone(), CancelToken::new())).unwrap();
    assert!(pdf.starts_with(b"%PDF"));
    let insertion = block_on(edit.duplicate(pages, None, CancelToken::new())).unwrap();
    assert_eq!(insertion.inserted.len(), 2);
    assert_eq!(block_on(host.host_table_entries()).unwrap(), before);
}

#[test]
fn a_subset_of_another_pdf_inserts_through_a_second_open() {
    let host = with_page_edit();
    let doc = block_on(host.open_document(test_support::fixture(test_support::REPORT), options()))
        .unwrap();
    let edit = block_on(host.page_edit(doc.id.clone())).unwrap();
    let options = epdf_plugin_page_edit::ffi::PageEditBytesOptions {
        page_indexes: Some(vec![0]),
        placement: Some(PageEditPlacement::Start),
    };
    let insertion = block_on(edit.insert_from_bytes(
        test_support::fixture(test_support::REPORT),
        options,
        CancelToken::new(),
    ))
    .unwrap();
    assert_eq!(insertion.inserted.len(), 1);
    assert_eq!(insertion.pages[0].page, insertion.inserted[0]);
}

#[test]
fn bytes_that_are_not_a_pdf_are_refused() {
    let host = with_page_edit();
    let doc = block_on(host.open_document(test_support::fixture(test_support::REPORT), options()))
        .unwrap();
    let edit = block_on(host.page_edit(doc.id.clone())).unwrap();
    let error = block_on(edit.insert_from_bytes(
        b"not a pdf".to_vec(),
        Default::default(),
        CancelToken::new(),
    ))
    .unwrap_err();
    // `MalformedPdf`, as `PagesInserter.insert` refuses a source it can't
    // open (`runPageInsertConformance`): `invalid-input` with its words.
    assert_eq!(kernel_code(&error), Some("invalid-input"), "{error:?}");
    assert!(
        matches!(&error, ViewerError::Kernel { detail, .. }
            if detail == "pages.insert source PDF could not be opened"),
        "{error:?}"
    );
    assert_eq!(block_on(host.pages(doc.id)).unwrap().len(), 14);
}

#[test]
fn without_its_flag_the_page_edit_plugin_is_not_installed() {
    let host = started();
    let doc = block_on(host.open_document(test_support::fixture(test_support::REPORT), options()))
        .unwrap();
    assert!(block_on(host.page_edit(doc.id)).is_err());
}

#[test]
fn a_duplicate_with_an_unknown_anchor_leaves_nothing_in_the_host_table() {
    let host = with_page_edit();
    let doc = block_on(host.open_document(test_support::fixture(test_support::REPORT), options()))
        .unwrap();
    let edit = block_on(host.page_edit(doc.id.clone())).unwrap();
    let before = block_on(host.host_table_entries()).unwrap();
    let first = block_on(host.pages(doc.id.clone())).unwrap()[0].page;
    let unknown = PageEditPlacement::After { page: PageRef { page_object_number: 9999 } };
    assert!(block_on(edit.duplicate(vec![first], Some(unknown), CancelToken::new())).is_err());
    assert_eq!(block_on(host.host_table_entries()).unwrap(), before);
}

fn with_view_manager() -> Arc<ViewerHost> {
    let config = ViewerConfig { view_manager: true, ..Default::default() };
    let host = ViewerHost::new(config, Arc::new(Delegate)).unwrap();
    block_on(host.start()).unwrap();
    host
}

#[test]
fn the_first_open_creates_the_default_pane() {
    let host = with_view_manager();
    let vm = block_on(host.view_manager()).unwrap();
    assert!(block_on(vm.panes()).unwrap().is_empty(), "no pane before a document opens");
    let doc = block_on(host.open_document(test_support::fixture(test_support::REPORT), options()))
        .unwrap();
    let panes = block_on(vm.panes()).unwrap();
    assert_eq!(panes.len(), 1);
    assert_eq!(panes[0].id, "pane-1");
    assert_eq!(panes[0].document_ids, [doc.id.as_str()]);
    assert_eq!(block_on(vm.focused_pane_id()).unwrap().as_deref(), Some("pane-1"));
}

#[test]
fn a_second_document_splits_into_its_own_pane() {
    let host = with_view_manager();
    let vm = block_on(host.view_manager()).unwrap();
    let report =
        block_on(host.open_document(test_support::fixture(test_support::REPORT), options()))
            .unwrap();
    let colors =
        block_on(host.open_document(test_support::fixture(test_support::COLORS), options()))
            .unwrap();
    let pane = block_on(vm.split_pane(colors.id.clone(), None)).unwrap();
    assert_eq!(block_on(vm.pane_of_document(colors.id.clone())).unwrap(), Some(pane.clone()));
    assert_eq!(
        block_on(vm.pane_of_document(report.id.clone())).unwrap().as_deref(),
        Some("pane-1")
    );
    // `from` names the pane to split beside: the report splits out of
    // `pane-1` into a third pane, focused.
    let third = block_on(vm.split_pane(report.id.clone(), Some("pane-1".into()))).unwrap();
    assert_ne!(third, pane);
    assert_eq!(block_on(vm.pane_of_document(report.id)).unwrap(), Some(third));
}

#[test]
fn without_its_flag_the_view_manager_is_not_installed() {
    let host = started();
    assert!(block_on(host.view_manager()).is_err());
}

fn with_shell() -> Arc<ViewerHost> {
    let config = ViewerConfig { shell: true, ..Default::default() };
    let host = ViewerHost::new(config, Arc::new(Delegate)).unwrap();
    block_on(host.start()).unwrap();
    host
}

#[test]
fn each_document_keeps_its_own_shell() {
    let host = with_shell();
    let report =
        block_on(host.open_document(test_support::fixture(test_support::REPORT), options()))
            .unwrap();
    let colors =
        block_on(host.open_document(test_support::fixture(test_support::COLORS), options()))
            .unwrap();
    let first = block_on(host.shell(report.id.clone())).unwrap();
    let second = block_on(host.shell(colors.id)).unwrap();
    let options = ShellOpenOptions {
        exclusive: None,
        focus: false,
        props_json: Some(r#"{"tab":"outline"}"#.into()),
    };
    block_on(first.open_surface("sidebar".into(), Some(options))).unwrap();
    assert!(block_on(first.is_open("sidebar".into())).unwrap());
    assert!(!block_on(second.is_open("sidebar".into())).unwrap());
    block_on(host.close_document(report.id)).unwrap();
    assert!(block_on(second.open_surfaces()).unwrap().is_empty());
}

#[test]
fn without_its_flag_the_shell_plugin_is_not_installed() {
    let host = started();
    let doc = block_on(host.open_document(test_support::fixture(test_support::REPORT), options()))
        .unwrap();
    assert!(block_on(host.shell(doc.id)).is_err());
}

fn en_pack() -> LocalePack {
    LocalePack {
        code: "en".into(),
        name: "English".into(),
        dir: None,
        translations: [("hello".to_string(), "Hello".to_string())].into(),
    }
}

#[test]
fn the_i18n_plugin_translates_before_any_document_opens() {
    let config = ViewerConfig {
        i18n: Some(I18nConfig {
            locale: None,
            fallback_locale: None,
            locales: vec![en_pack()],
            lazy_locales: vec![],
            loader: None,
        }),
        ..ViewerConfig::default()
    };
    let host = ViewerHost::new(config, Arc::new(Delegate)).unwrap();
    block_on(host.start()).unwrap();
    let i18n = block_on(host.i18n()).unwrap();
    assert_eq!(block_on(i18n.t("hello".into(), Default::default(), None)).unwrap(), "Hello");
}

#[test]
fn without_its_config_the_i18n_plugin_is_not_installed() {
    let host = started();
    assert!(block_on(host.i18n()).is_err());
}

#[test]
fn lazy_locales_without_a_loader_fail_to_build() {
    let config = ViewerConfig {
        i18n: Some(I18nConfig {
            locale: None,
            fallback_locale: None,
            locales: vec![en_pack()],
            lazy_locales: vec!["es".into()],
            loader: None,
        }),
        ..ViewerConfig::default()
    };
    let error = ViewerHost::new(config, Arc::new(Delegate)).err().unwrap();
    assert!(
        matches!(&error, ViewerError::Kernel { code: Some(code), .. } if code == "invalid-input"),
        "{error:?}"
    );
}

fn routing_command(id: &str, label_key: &str) -> CommandDefinition {
    CommandDefinition {
        id: id.into(),
        label_key: label_key.into(),
        icon: None,
        shortcuts: vec![],
        categories: vec![],
        menu: None,
        panel: None,
        modal: None,
        runner: None,
        hooks: vec![],
    }
}

#[test]
fn the_commands_plugin_registers_and_resolves() {
    let config = ViewerConfig { commands: true, ..ViewerConfig::default() };
    let host = ViewerHost::new(config, Arc::new(Delegate)).unwrap();
    block_on(host.start()).unwrap();
    let commands = block_on(host.commands()).unwrap();
    block_on(commands.register_command(routing_command("zoom:in", "commands.zoomIn"), false))
        .unwrap();
    let resolved = block_on(commands.resolve_command("zoom:in".into(), None)).unwrap().unwrap();
    // No i18n: the label is the key.
    assert_eq!(resolved.label, "commands.zoomIn");
    let result = block_on(commands.execute("zoom:in".into(), None, None)).unwrap();
    assert_eq!(result, CommandExecuteResult::Executed);
}

#[test]
fn without_its_flag_the_commands_plugin_is_not_installed() {
    let host = started();
    assert!(block_on(host.commands()).is_err());
}

#[test]
fn a_command_label_resolves_through_i18n() {
    let pack = LocalePack {
        code: "en".into(),
        name: "English".into(),
        dir: None,
        translations: [("commands.zoomIn".to_string(), "Zoom in".to_string())].into(),
    };
    let config = ViewerConfig {
        commands: true,
        i18n: Some(I18nConfig {
            locale: None,
            fallback_locale: None,
            locales: vec![pack],
            lazy_locales: vec![],
            loader: None,
        }),
        ..ViewerConfig::default()
    };
    let host = ViewerHost::new(config, Arc::new(Delegate)).unwrap();
    block_on(host.start()).unwrap();
    let commands = block_on(host.commands()).unwrap();
    block_on(commands.register_command(routing_command("zoom:in", "commands.zoomIn"), false))
        .unwrap();
    let resolved = block_on(commands.resolve_command("zoom:in".into(), None)).unwrap().unwrap();
    assert_eq!(resolved.label, "Zoom in");
}

#[test]
fn a_panel_command_toggles_the_shell_surface() {
    let config = ViewerConfig { commands: true, shell: true, ..ViewerConfig::default() };
    let host = ViewerHost::new(config, Arc::new(Delegate)).unwrap();
    block_on(host.start()).unwrap();
    let doc = block_on(host.open_document(test_support::fixture(test_support::REPORT), options()))
        .unwrap();
    let commands = block_on(host.commands()).unwrap();
    let mut toggle = routing_command("panel:search", "commands.search");
    toggle.panel = Some(CommandPanel { id: "search".into(), exclusive: None, focus: None });
    block_on(commands.register_command(toggle, false)).unwrap();
    block_on(commands.execute("panel:search".into(), Some(doc.id.clone()), None)).unwrap();
    let shell = block_on(host.shell(doc.id)).unwrap();
    assert!(block_on(shell.is_open("search".into())).unwrap());
}

const DOCUMENT_ACTIONS: &str = "tooling/engine-conformance/fixtures/document_actions.pdf";

fn with_actions() -> Arc<ViewerHost> {
    let config = ViewerConfig {
        actions: Some(epdf_plugin_actions::ffi::ActionsConfig {
            policy: None,
            triggers: None,
            open_sequence: Some(OpenSequence::Off),
            javascript: None,
            utc_offset_minutes: None,
        }),
        ..ViewerConfig::default()
    };
    let host = ViewerHost::new(config, Arc::new(Delegate)).unwrap();
    block_on(host.start()).unwrap();
    host
}

/// An app's handler for a document's UI that only opens websites and prints.
#[derive(Default)]
struct Websites(Mutex<Vec<String>>);

impl epdf_plugin_actions::ffi::ports::ActionUiHandler for Websites {
    fn open_uri(
        &self,
        uri: String,
        _: epdf_plugin_actions::ffi::ports::ActionUriOptions,
    ) -> Result<(), HostError> {
        self.0.lock().unwrap().push(uri);
        Ok(())
    }
    fn print(&self, _: Option<epdf_plugin_actions::ActionUiContext>) -> Result<(), HostError> {
        Ok(())
    }
    fn alert(
        &self,
        _: String,
        _: epdf_plugin_actions::ffi::ports::ActionAlertOptions,
    ) -> Result<(), HostError> {
        unreachable!("not implemented by this handler")
    }
    fn goto_page(&self, _: f64, _: epdf_plugin_actions::ActionUiContext) -> Result<(), HostError> {
        unreachable!("not implemented by this handler")
    }
}

/// The app sets this handler and nothing else: links open, and none that
/// must not.
#[test]
fn an_app_with_only_the_ui_handler_opens_websites() {
    let host = with_actions();
    let doc =
        block_on(host.open_document(test_support::fixture(DOCUMENT_ACTIONS), options())).unwrap();
    let actions = block_on(host.actions(doc.id)).unwrap();
    let app = Arc::new(Websites::default());
    let support = epdf_plugin_actions::ffi::ports::ActionUiSupport {
        alert: false,
        goto_page: false,
        open_uri: true,
    };
    let _ui = block_on(actions.set_ui_adapter(Some(app.clone()), support)).unwrap();
    let open = |uri: &str| {
        let tree = serde_json::json!({
            "root": { "type": "uri", "subtype": "URI", "uri": uri, "isMap": false, "next": [] },
            "incomplete": false, "warnings": [],
        });
        let tree = epdf_plugin_actions::ffi::PdfActionTree::from_json(tree.to_string()).unwrap();
        let context = epdf_plugin_actions::ffi::ActionContext {
            origin: epdf_plugin_actions::ActionOrigin::User,
            source: epdf_plugin_actions::ffi::ActionSource::Api,
            event: epdf_plugin_actions::ActionTriggerEvent::Activate,
        };
        block_on(actions.execute(tree, context)).unwrap().nodes[0].status
    };
    let statuses = ["https://a.test/x", "www.a.test", "javascript:alert(1)", "/x"].map(open);
    assert_eq!(*app.0.lock().unwrap(), ["https://a.test/x", "https://www.a.test"]);
    assert_eq!(
        statuses,
        [
            ActionNodeStatus::Executed,
            ActionNodeStatus::Executed,
            ActionNodeStatus::Blocked,
            ActionNodeStatus::Blocked
        ]
    );
}

#[test]
fn the_actions_plugin_reads_the_catalog_through_the_native_engine() {
    let host = with_actions();
    let doc =
        block_on(host.open_document(test_support::fixture(DOCUMENT_ACTIONS), options())).unwrap();
    let actions = block_on(host.actions(doc.id)).unwrap();
    let open = block_on(actions.action_tree(ActionTreeSource::Document { event: None })).unwrap();
    assert_eq!(open.and_then(|t| t.root_type()).as_deref(), Some("javascript"));
    assert!(!block_on(actions.is_scripting_enabled()).unwrap());
    // Scripting is off, so the will-close script is recognized and inert.
    let result = block_on(
        actions.dispatch(ActionTrigger::Document { event: DocumentTriggerEvent::WillClose }),
    )
    .unwrap();
    assert_eq!(result.steps.len(), 1);
    assert_eq!(result.steps[0].result.nodes[0].status, ActionNodeStatus::Inert);
}

#[test]
fn without_its_config_the_actions_plugin_is_not_installed() {
    let host = started();
    let doc = block_on(host.open_document(test_support::fixture(test_support::REPORT), options()))
        .unwrap();
    assert!(block_on(host.actions(doc.id)).is_err());
}

struct ProbeOnly;

impl ScriptEngine for ProbeOnly {
    fn evaluate(&self, _program: String, _limit: u32) -> ScriptEvaluation {
        ScriptEvaluation::Value { json: "\"function\"".into() }
    }
    fn dispose(&self) {}
}

impl ScriptEngineFactory for ProbeOnly {
    fn create(&self) -> Result<Arc<dyn ScriptEngine>, epdf_ffi::HostError> {
        Ok(Arc::new(ProbeOnly))
    }
}

#[test]
fn an_engine_turns_scripting_on() {
    let config = ViewerConfig {
        actions: Some(epdf_plugin_actions::ffi::ActionsConfig {
            policy: None,
            triggers: None,
            open_sequence: Some(OpenSequence::Off),
            javascript: Some(ActionsJavaScriptConfig {
                enabled: true,
                engine: Some(Arc::new(ProbeOnly)),
                budget: None,
                max_script_nodes_per_dispatch: None,
            }),
            utc_offset_minutes: None,
        }),
        ..ViewerConfig::default()
    };
    let host = ViewerHost::new(config, Arc::new(Delegate)).unwrap();
    block_on(host.start()).unwrap();
    let doc =
        block_on(host.open_document(test_support::fixture(DOCUMENT_ACTIONS), options())).unwrap();
    let actions = block_on(host.actions(doc.id)).unwrap();
    assert!(block_on(actions.is_scripting_enabled()).unwrap());
}

/// Plan 15's cross-plugin test with the stage, which merged after it: the
/// stage registers the `NextPage` verb with actions.
#[test]
fn executing_a_named_next_page_action_moves_the_stage() {
    let config = ViewerConfig {
        stage: Some(StageConfig::default()),
        actions: Some(epdf_plugin_actions::ffi::ActionsConfig {
            policy: None,
            triggers: None,
            open_sequence: Some(OpenSequence::Off),
            javascript: None,
            utc_offset_minutes: None,
        }),
        ..ViewerConfig::default()
    };
    let host = ViewerHost::new(config, Arc::new(Delegate)).unwrap();
    block_on(host.start()).unwrap();
    let doc = block_on(host.open_document(test_support::fixture(test_support::REPORT), options()))
        .unwrap();
    let stage = block_on(host.stage(doc.id.clone())).unwrap();
    block_on(stage.set_viewport_size(FfiSize { width: 390.0, height: 844.0 })).unwrap();
    assert_eq!(block_on(stage.current_page_index()).unwrap(), 0);
    let actions = block_on(host.actions(doc.id)).unwrap();
    let result = block_on(actions.execute_named("NextPage".into(), None)).unwrap();
    assert_eq!(result.nodes[0].status, ActionNodeStatus::Executed, "{result:?}");
    assert_eq!(block_on(stage.current_page_index()).unwrap(), 1);
}

// ── 16 signature ───────────────────────────────────────────────────────────

mod common;

use epdf_plugin_page_edit::ffi::PageEditTurn as SignatureTestTurn;
use epdf_plugin_signature::ffi::{
    SignatureConfig, SignatureIntegrity, SignatureMark, SignatureMode, SignatureModificationsBasis,
    SignatureModificationsVerdict, SignaturePlaceResult, SignaturePlaceTarget, SignatureSignInput,
    SignatureSummary, SignatureTrustStatus, SignatureValidateRequest,
};

const SIGNING: &str = "packages/engine/main/test/fixtures";

fn signature_host_with(scope: Option<Vec<String>>) -> Arc<ViewerHost> {
    let host = ViewerHost::new(
        ViewerConfig {
            scope,
            interaction: true,
            annotation: Some(Default::default()),
            form: Some(Default::default()),
            page_edit: true,
            signature: Some(SignatureConfig::default()),
            ..Default::default()
        },
        Arc::new(Delegate),
    )
    .unwrap();
    block_on(host.start()).unwrap();
    host
}

fn signature_host() -> Arc<ViewerHost> {
    signature_host_with(None)
}

fn open_signing(host: &ViewerHost, name: &str) -> String {
    let bytes = test_support::fixture(&format!("{SIGNING}/{name}"));
    block_on(host.open_document(bytes, options())).unwrap().id
}

/// `SignFieldInput` with its mark (`contract.ts:108-111`: a sign takes
/// one, and it is the appearance).
fn sign_input(field: epdf_ffi::FormFieldRef) -> SignatureSignInput {
    let artwork = test_support::fixture(&format!("{SIGNING}/signature_artwork.pdf"));
    SignatureSignInput {
        field: Some(field),
        mark: Some(epdf_plugin_signature::ffi::SignatureMark::Source { bytes: artwork }),
        signer: None,
        certify: None,
        lock: None,
        timestamp_authority: None,
        contents_size_bytes: None,
    }
}

#[test]
fn a_document_signs_and_validates_over_pdfium() {
    let host = signature_host();
    host.set_signature_signer(Some(Arc::new(common::TestSigner::load(false))), None);
    let doc = open_signing(&host, "unsigned_sigfield.pdf");
    let s = block_on(host.signature(doc)).unwrap();
    block_on(s.refresh(CancelToken::new())).unwrap();
    let field = block_on(s.unsigned_fields()).unwrap()[0].field.clone();
    let done = block_on(s.sign(sign_input(field.clone()), None, CancelToken::new(), None)).unwrap();
    assert!(done.signature.signed);
    assert_eq!(block_on(s.pending()).unwrap(), None);
    let verdict =
        block_on(s.validate_field(field, SignatureValidateRequest::default(), CancelToken::new()))
            .unwrap();
    assert_eq!(verdict.integrity, SignatureIntegrity::Valid, "{verdict:?}");
    assert_eq!(verdict.summary, SignatureSummary::ValidUntrusted, "{verdict:?}");
    assert!(verdict.signature.signer.name.is_some());
}

/// `finish` through uniffi (D-2): a field with no mark is `Incomplete`, with
/// the field missing and nothing signed; once a mark is drawn in it,
/// `finish` seals it, and `can_finish` goes from true to false.
#[test]
fn finish_lists_a_markless_field_then_seals_it_over_pdfium() {
    use epdf_plugin_signature::ffi::{SignatureFinishOptions, SignatureFinishResult};
    let host = signature_host();
    host.set_signature_signer(Some(Arc::new(common::TestSigner::load(false))), None);
    let doc = open_signing(&host, "unsigned_sigfield.pdf");
    let s = block_on(host.signature(doc)).unwrap();
    block_on(s.refresh(CancelToken::new())).unwrap();
    assert!(block_on(s.can_finish()).unwrap());
    let field = block_on(s.unsigned_fields()).unwrap()[0].field.clone();
    let options = SignatureFinishOptions {
        field: None,
        signer: None,
        certify: None,
        lock: None,
        timestamp_authority: None,
        contents_size_bytes: None,
    };
    match block_on(s.finish(options.clone(), None, CancelToken::new(), None)).unwrap() {
        SignatureFinishResult::Incomplete { missing, invalid } => {
            assert!(invalid.is_empty(), "{invalid:?}");
            assert_eq!(missing.len(), 1, "{missing:?}");
            assert_eq!(missing[0].field_ref, field);
        }
        other => panic!("expected incomplete, got {other:?}"),
    }
    assert_eq!(block_on(s.pending()).unwrap(), None);
    assert!(block_on(s.signatures()).unwrap().iter().all(|info| !info.signed));
    let artwork = test_support::fixture(&format!("{SIGNING}/signature_artwork.pdf"));
    block_on(s.fill_field(
        field.clone(),
        SignatureMark::Source { bytes: artwork },
        CancelToken::new(),
    ))
    .unwrap();
    match block_on(s.finish(options, None, CancelToken::new(), None)).unwrap() {
        SignatureFinishResult::Signed { field: signed, result } => {
            assert_eq!(signed, field);
            assert!(result.signature.signed);
        }
        other => panic!("expected signed, got {other:?}"),
    }
    assert!(!block_on(s.can_finish()).unwrap());
}

/// `finish` checks the form first: a required text field left empty is
/// `Incomplete` with that field missing; filled, and with a mark drawn,
/// the same call signs.
#[test]
fn finish_lists_a_required_empty_field_then_signs_once_it_is_filled() {
    use epdf_ffi::FormFieldFamily;
    use epdf_plugin_form::ffi::{FormCreateFieldInput, FormFieldPatch};
    use epdf_plugin_signature::ffi::{SignatureFinishOptions, SignatureFinishResult};
    let host = signature_host();
    host.set_signature_signer(Some(Arc::new(common::TestSigner::load(false))), None);
    let doc = open_signing(&host, "unsigned_sigfield.pdf");
    let s = block_on(host.signature(doc.clone())).unwrap();
    let form = block_on(host.form(doc.clone())).unwrap();
    block_on(s.refresh(CancelToken::new())).unwrap();
    block_on(form.refresh(CancelToken::new())).unwrap();
    let page = block_on(host.pages(doc)).unwrap()[0].page;
    let email = block_on(form.create(
        FormCreateFieldInput {
            family: FormFieldFamily::Text,
            name: "email".into(),
            page,
            bounds: epdf_ffi::Rect { x: 40.0, y: 60.0, width: 160.0, height: 24.0 },
            options: None,
            export_value: None,
            purpose: None,
            format: None,
            group_id: None,
            assignment: None,
            placeholder: None,
            takes_image: None,
            layout: None,
        },
        CancelToken::new(),
    ))
    .unwrap();
    block_on(form.update(
        email.field_ref.clone(),
        FormFieldPatch { required: Some(true), ..Default::default() },
        CancelToken::new(),
    ))
    .unwrap();
    let field = block_on(s.unsigned_fields()).unwrap()[0].field.clone();
    let artwork = test_support::fixture(&format!("{SIGNING}/signature_artwork.pdf"));
    block_on(s.fill_field(
        field.clone(),
        SignatureMark::Source { bytes: artwork },
        CancelToken::new(),
    ))
    .unwrap();
    let options = SignatureFinishOptions {
        field: Some(field.clone()),
        signer: None,
        certify: None,
        lock: None,
        timestamp_authority: None,
        contents_size_bytes: None,
    };
    match block_on(s.finish(options.clone(), None, CancelToken::new(), None)).unwrap() {
        SignatureFinishResult::Incomplete { missing, .. } => {
            let names: Vec<_> = missing.iter().map(|f| f.name.as_str()).collect();
            assert_eq!(names, ["email"], "{missing:?}");
        }
        other => panic!("expected incomplete, got {other:?}"),
    }
    assert!(block_on(s.can_finish()).unwrap());
    block_on(form.set_value(
        email.field_ref,
        FormValueInput::Value { value: Some("dana@example.com".into()) },
        CancelToken::new(),
    ))
    .unwrap();
    match block_on(s.finish(options, None, CancelToken::new(), None)).unwrap() {
        SignatureFinishResult::Signed { field: signed, result } => {
            assert_eq!(signed, field);
            assert!(result.signature.signed);
        }
        other => panic!("expected signed, got {other:?}"),
    }
}

#[test]
fn the_test_certificate_as_an_anchor_is_trusted() {
    let host = signature_host();
    host.set_signature_signer(Some(Arc::new(common::TestSigner::load(false))), None);
    host.set_signature_trust(Some(Arc::new(common::TestAnchors)));
    let doc = open_signing(&host, "unsigned_sigfield.pdf");
    let s = block_on(host.signature(doc)).unwrap();
    block_on(s.refresh(CancelToken::new())).unwrap();
    let field = block_on(s.unsigned_fields()).unwrap()[0].field.clone();
    block_on(s.sign(sign_input(field.clone()), None, CancelToken::new(), None)).unwrap();
    let verdict =
        block_on(s.validate_field(field, SignatureValidateRequest::default(), CancelToken::new()))
            .unwrap();
    assert_eq!(verdict.trust, SignatureTrustStatus::Trusted, "{verdict:?}");
    assert_eq!(verdict.summary, SignatureSummary::Valid, "{verdict:?}");
}

#[test]
fn without_anchors_a_good_signature_is_valid_untrusted() {
    let host = signature_host();
    let doc = open_signing(&host, "signed_two_approvals.pdf");
    let s = block_on(host.signature(doc)).unwrap();
    block_on(s.refresh(CancelToken::new())).unwrap();
    let verdicts =
        block_on(s.validate(SignatureValidateRequest::default(), CancelToken::new())).unwrap();
    assert_eq!(verdicts.len(), 2);
    assert!(verdicts.iter().all(|v| v.summary != SignatureSummary::Valid), "{verdicts:?}");
}

/// Trust anchors that, once armed, hold the kernel thread inside the
/// plugin's judgement until the test releases them, so a close the test
/// sends meanwhile lands while the judgement is under way. The first armed
/// call also installs a console sink on the kernel thread, recording what
/// the plugin reports to `console.error`.
struct GateAnchors {
    armed: std::sync::atomic::AtomicBool,
    entered: Mutex<mpsc::Sender<()>>,
    release: Mutex<mpsc::Receiver<()>>,
    console: Arc<Mutex<Vec<String>>>,
}

impl epdf_plugin_signature::ffi::SignatureTrust for GateAnchors {
    fn anchors(&self) -> Result<Vec<Vec<u8>>, ViewerError> {
        if self.armed.swap(false, std::sync::atomic::Ordering::SeqCst) {
            let console = self.console.clone();
            epdf_plugin_signature::console::set_sink(Some(std::rc::Rc::new(
                move |message: &str, error: &epdf_kernel::Error| {
                    console.lock().unwrap().push(format!("{message} {error:?}"));
                },
            )));
            self.entered.lock().unwrap().send(()).unwrap();
            self.release.lock().unwrap().recv_timeout(Duration::from_secs(10)).unwrap();
        }
        Ok(Vec::new())
    }
}

/// What a signature listener heard: each event's debug text, then `end`.
#[derive(Default)]
struct SignatureEvents(Mutex<Vec<String>>);
impl epdf_plugin_signature::ffi::SignatureEventListener for SignatureEvents {
    fn on_event(&self, event: epdf_plugin_signature::ffi::SignatureEvent) {
        self.0.lock().unwrap().push(format!("{event:?}"));
    }
    fn on_end(&self) {
        self.0.lock().unwrap().push("end".into());
    }
}

/// A signed document with its signatures judged once and a listener on
/// them, over a host whose anchors are a disarmed [`GateAnchors`]: the
/// handle, the document, the gate's two ends, the events, the console and
/// the delegate's reports.
struct ClosingDuringValidation {
    host: Arc<ViewerHost>,
    doc: String,
    signatures: Arc<epdf_plugin_signature::ffi::SignatureHandle>,
    gate: Arc<GateAnchors>,
    entered: mpsc::Receiver<()>,
    release: mpsc::Sender<()>,
    events: Arc<SignatureEvents>,
    reports: Arc<Reports>,
    _subscription: Arc<epdf_ffi::Subscription>,
}

impl ClosingDuringValidation {
    fn new() -> Self {
        let reports = Arc::new(Reports::default());
        let host = ViewerHost::new(
            ViewerConfig {
                interaction: true,
                annotation: Some(Default::default()),
                form: Some(Default::default()),
                page_edit: true,
                signature: Some(SignatureConfig::default()),
                ..Default::default()
            },
            reports.clone(),
        )
        .unwrap();
        block_on(host.start()).unwrap();
        let (entered_tx, entered) = mpsc::channel();
        let (release, release_rx) = mpsc::channel();
        let gate = Arc::new(GateAnchors {
            armed: false.into(),
            entered: Mutex::new(entered_tx),
            release: Mutex::new(release_rx),
            console: Arc::default(),
        });
        host.set_signature_trust(Some(gate.clone()));
        let doc = open_signing(&host, "signed_two_approvals.pdf");
        let signatures = block_on(host.signature(doc.clone())).unwrap();
        block_on(signatures.refresh(CancelToken::new())).unwrap();
        // Judged once, disarmed: the load's own judgement has settled too.
        block_on(signatures.validate(SignatureValidateRequest::default(), CancelToken::new()))
            .unwrap();
        let events = Arc::new(SignatureEvents::default());
        let _subscription = signatures.subscribe(events.clone());
        // Any reply after the subscription means it is in place.
        block_on(signatures.pending()).unwrap();
        ClosingDuringValidation {
            host,
            doc,
            signatures,
            gate,
            entered,
            release,
            events,
            reports,
            _subscription,
        }
    }

    /// Arm the gate. `start` begins a judgement; once it holds the kernel
    /// thread in the anchors, the document's close is sent and, after it had
    /// time to queue behind the judgement, the anchors answer.
    fn close_during(&self, start: impl FnOnce()) {
        self.gate.armed.store(true, std::sync::atomic::Ordering::SeqCst);
        start();
        self.entered.recv_timeout(Duration::from_secs(10)).expect("the judgement asks for anchors");
        let closing = {
            let host = self.host.clone();
            let doc = self.doc.clone();
            std::thread::spawn(move || block_on(host.close_document(doc)))
        };
        // The close is queued on the kernel thread the anchors hold.
        std::thread::sleep(Duration::from_millis(300));
        self.release.send(()).unwrap();
        closing.join().unwrap().unwrap();
    }

    /// The document closed and its event stream ended, nothing went to
    /// `console.error` or the delegate, and the host serves the next call.
    /// Whether a judgement publishes after the close cannot be seen here:
    /// the stream ends with the document (CU-FX-D3).
    fn assert_closed_and_unreported(&self) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while !self.events.0.lock().unwrap().iter().any(|e| e == "end") {
            assert!(Instant::now() < deadline, "the event stream never ended");
            std::thread::sleep(Duration::from_millis(10));
        }
        // A call on the kernel thread: whatever the close left queued there
        // ran before it answers.
        let documents = block_on(self.host.documents()).unwrap();
        assert!(documents.iter().all(|d| d.id != self.doc), "{documents:?}");
        assert!(self.gate.console.lock().unwrap().is_empty(), "{:?}", self.gate.console);
        assert!(self.reports.0.lock().unwrap().is_empty(), "{:?}", self.reports.0);
    }
}

/// #1211 over the layer the Kotlin, .NET and Swift viewers share: the
/// plugin's own judgement after an edit, overtaken by the document's close
/// while it waits for the anchors, reports nothing to `console.error` or the
/// delegate.
#[test]
fn a_judgement_overtaken_by_the_close_reports_nothing() {
    let run = ClosingDuringValidation::new();
    let page = block_on(run.host.pages(run.doc.clone())).unwrap()[0].page;
    let annotations = block_on(run.host.annotation(run.doc.clone())).unwrap();
    run.close_during(|| {
        // An edit of a signed document's working copy re-judges it once the
        // edits pause.
        block_on(
            annotations.create(
                page,
                serde_json::json!({
                    "subtype": "square", "box": { "x": 72, "y": 72, "width": 100, "height": 50 }
                })
                .to_string(),
                None,
                None,
                None,
                CancelToken::new(),
            ),
        )
        .unwrap();
    });
    run.assert_closed_and_unreported();
}

/// The same for `validate()`: it rejects `instance-closed`, and nothing is
/// reported.
#[test]
fn a_validate_overtaken_by_the_close_rejects_instance_closed() {
    let run = ClosingDuringValidation::new();
    let mut validating = None;
    run.close_during(|| {
        let s = run.signatures.clone();
        validating = Some(std::thread::spawn(move || {
            block_on(s.validate(SignatureValidateRequest::default(), CancelToken::new()))
        }));
    });
    let error = validating.unwrap().join().unwrap().unwrap_err();
    assert_eq!(kernel_code(&error), Some("instance-closed"), "{error:?}");
    run.assert_closed_and_unreported();
}

#[test]
fn a_changed_document_validates_invalid() {
    let host = signature_host();
    let doc = open_signing(&host, "signed_two_approvals.pdf");
    let page = block_on(host.pages(doc.clone())).unwrap()[0].page;
    let edit = block_on(host.page_edit(doc.clone())).unwrap();
    block_on(edit.rotate_by(vec![page], SignatureTestTurn::Clockwise, CancelToken::new())).unwrap();
    let s = block_on(host.signature(doc)).unwrap();
    block_on(s.refresh(CancelToken::new())).unwrap();
    let request = SignatureValidateRequest {
        validation_time: None,
        until: Some(SignatureModificationsBasis::WorkingCopy),
    };
    let verdicts = block_on(s.validate(request, CancelToken::new())).unwrap();
    assert!(
        verdicts
            .iter()
            .any(|v| v.modifications.verdict == SignatureModificationsVerdict::Forbidden),
        "{verdicts:?}"
    );
    assert!(verdicts.iter().all(|v| v.summary != SignatureSummary::Valid));
    assert!(verdicts.iter().any(|v| v.summary == SignatureSummary::Invalid));
}

#[test]
fn a_throwing_signer_leaves_nothing_pending_over_pdfium() {
    let host = signature_host();
    host.set_signature_signer(Some(Arc::new(common::TestSigner::load(true))), None);
    let doc = open_signing(&host, "unsigned_sigfield.pdf");
    let s = block_on(host.signature(doc)).unwrap();
    block_on(s.refresh(CancelToken::new())).unwrap();
    let field = block_on(s.unsigned_fields()).unwrap()[0].field.clone();
    let error = block_on(s.sign(sign_input(field), None, CancelToken::new(), None)).unwrap_err();
    assert!(format!("{error:?}").contains("operation-cancelled"), "{error:?}");
    assert_eq!(block_on(s.pending()).unwrap(), None);
    // The document is not left read-only: another signing can prepare.
    assert_eq!(block_on(s.unsigned_fields()).unwrap().len(), 1);
}

#[test]
fn a_pending_signature_does_not_block_the_kernel_thread() {
    let host = signature_host();
    let (held, signing) = mpsc::channel();
    host.set_signature_signer(
        Some(Arc::new(common::HeldSigner { signer: common::TestSigner::load(false), held })),
        None,
    );
    let doc = open_signing(&host, "unsigned_sigfield.pdf");
    let s = block_on(host.signature(doc.clone())).unwrap();
    block_on(s.refresh(CancelToken::new())).unwrap();
    let field = block_on(s.unsigned_fields()).unwrap()[0].field.clone();
    let signed = {
        let s = s.clone();
        std::thread::spawn(move || {
            block_on(s.sign(sign_input(field), None, CancelToken::new(), None))
        })
    };
    let (message, completion) = signing.recv_timeout(Duration::from_secs(5)).unwrap();
    // The signer has not answered, and the kernel still serves other calls.
    assert_eq!(block_on(host.pages(doc)).unwrap().len(), 1);
    assert!(!signed.is_finished(), "the signing finished without its signature");
    let signature = common::TestSigner::load(false).raw_signature(&message);
    std::thread::spawn(move || completion.finish(signature)).join().unwrap();
    let done = signed.join().unwrap().unwrap();
    assert!(done.signature.signed);
    assert_eq!(block_on(s.pending()).unwrap(), None);
}

/// A `finish` cancelled while the signer is held (a PIN prompt) rejects
/// `operation-cancelled` and seals nothing, even when the signer answers
/// after the cancel.
#[test]
fn a_finish_cancelled_while_the_signer_is_held_seals_nothing() {
    use epdf_plugin_signature::ffi::SignatureFinishOptions;
    let host = signature_host();
    let (held, signing) = mpsc::channel();
    host.set_signature_signer(
        Some(Arc::new(common::HeldSigner { signer: common::TestSigner::load(false), held })),
        None,
    );
    let doc = open_signing(&host, "unsigned_sigfield.pdf");
    let s = block_on(host.signature(doc)).unwrap();
    block_on(s.refresh(CancelToken::new())).unwrap();
    let field = block_on(s.unsigned_fields()).unwrap()[0].field.clone();
    let artwork = test_support::fixture(&format!("{SIGNING}/signature_artwork.pdf"));
    block_on(s.fill_field(field, SignatureMark::Source { bytes: artwork }, CancelToken::new()))
        .unwrap();
    let cancel = CancelToken::new();
    let finished = {
        let (s, cancel) = (s.clone(), cancel.clone());
        let options = SignatureFinishOptions {
            field: None,
            signer: None,
            certify: None,
            lock: None,
            timestamp_authority: None,
            contents_size_bytes: None,
        };
        std::thread::spawn(move || block_on(s.finish(options, None, cancel, None)))
    };
    let (message, completion) = signing.recv_timeout(Duration::from_secs(5)).unwrap();
    cancel.cancel();
    let signature = common::TestSigner::load(false).raw_signature(&message);
    std::thread::spawn(move || completion.finish(signature)).join().unwrap();
    let error = finished.join().unwrap().unwrap_err();
    assert!(format!("{error:?}").contains("operation-cancelled"), "{error:?}");
    block_on(s.refresh(CancelToken::new())).unwrap();
    assert!(block_on(s.signatures()).unwrap().iter().all(|info| !info.signed));
    assert_eq!(block_on(s.pending()).unwrap(), None);
    assert!(block_on(s.can_finish()).unwrap());
}

#[test]
fn a_signer_completion_dropped_unanswered_fails_the_signing() {
    let host = signature_host();
    let (held, signing) = mpsc::channel();
    host.set_signature_signer(
        Some(Arc::new(common::HeldSigner { signer: common::TestSigner::load(false), held })),
        None,
    );
    let doc = open_signing(&host, "unsigned_sigfield.pdf");
    let s = block_on(host.signature(doc)).unwrap();
    block_on(s.refresh(CancelToken::new())).unwrap();
    let field = block_on(s.unsigned_fields()).unwrap()[0].field.clone();
    let signed = {
        let s = s.clone();
        std::thread::spawn(move || {
            block_on(s.sign(sign_input(field), None, CancelToken::new(), None))
        })
    };
    drop(signing.recv_timeout(Duration::from_secs(5)).unwrap());
    let error = signed.join().unwrap().unwrap_err();
    assert!(format!("{error:?}").contains("operation-failed"), "{error:?}");
    assert_eq!(block_on(s.pending()).unwrap(), None);
}

/// `canSign(field)` and `canFill(field)` (`contract.ts:362-367`) are the
/// field's permissions, whatever signer the host set; the host's key is a
/// function over its signer slot, so the mode is `sign`
/// (`services/authority.ts`, `key` set).
#[test]
fn can_sign_and_can_fill_follow_the_fields_permissions() {
    let host = signature_host();
    let doc = open_signing(&host, "unsigned_sigfield.pdf");
    let s = block_on(host.signature(doc)).unwrap();
    block_on(s.refresh(CancelToken::new())).unwrap();
    let field = block_on(s.unsigned_fields()).unwrap()[0].field.clone();
    assert!(block_on(s.can_sign(field.clone())).unwrap());
    assert!(block_on(s.can_fill(field.clone())).unwrap());
    assert_eq!(block_on(s.mode()).unwrap(), SignatureMode::Sign);
    host.set_signature_signer(Some(Arc::new(common::TestSigner::load(false))), None);
    assert!(block_on(s.can_sign(field.clone())).unwrap());
    host.set_signature_signer(None, None);
    assert!(block_on(s.can_sign(field)).unwrap());
}

#[test]
fn a_narrow_scope_cannot_sign_or_fill() {
    let host = signature_host_with(Some(vec![
        "doc.open".into(),
        "doc.render".into(),
        "doc.forms.read".into(),
    ]));
    host.set_signature_signer(Some(Arc::new(common::TestSigner::load(false))), None);
    let doc = open_signing(&host, "unsigned_sigfield.pdf");
    let s = block_on(host.signature(doc)).unwrap();
    block_on(s.refresh(CancelToken::new())).unwrap();
    // The scope reads the form, so the field is there: only the field
    // gate (`NativeSecurity::allows_field`) can refuse it.
    let field = block_on(s.unsigned_fields()).unwrap()[0].field.clone();
    assert!(!block_on(s.can_sign(field.clone())).unwrap());
    assert!(!block_on(s.can_fill(field)).unwrap());

    // The same scope with the write permissions may do both.
    let host = signature_host_with(Some(vec![
        "doc.open".into(),
        "doc.render".into(),
        "doc.forms.read".into(),
        "doc.forms.fill".into(),
        "doc.sign".into(),
    ]));
    host.set_signature_signer(Some(Arc::new(common::TestSigner::load(false))), None);
    let doc = open_signing(&host, "unsigned_sigfield.pdf");
    let s = block_on(host.signature(doc)).unwrap();
    block_on(s.refresh(CancelToken::new())).unwrap();
    let field = block_on(s.unsigned_fields()).unwrap()[0].field.clone();
    assert!(block_on(s.can_sign(field.clone())).unwrap());
    assert!(block_on(s.can_fill(field)).unwrap());
}

#[test]
fn a_visual_fill_needs_no_signer() {
    let host = signature_host();
    let doc = open_signing(&host, "unsigned_sigfield.pdf");
    let s = block_on(host.signature(doc)).unwrap();
    block_on(s.refresh(CancelToken::new())).unwrap();
    let field = block_on(s.unsigned_fields()).unwrap()[0].field.clone();
    let artwork = test_support::fixture(&format!("{SIGNING}/signature_artwork.pdf"));
    block_on(s.fill_field(field, SignatureMark::Source { bytes: artwork }, CancelToken::new()))
        .unwrap();
}

#[test]
fn a_free_mark_is_a_stamp_annotation() {
    let host = signature_host();
    let doc = open_signing(&host, "unsigned_sigfield.pdf");
    let page = block_on(host.pages(doc.clone())).unwrap()[0].page;
    let s = block_on(host.signature(doc)).unwrap();
    let artwork = test_support::fixture(&format!("{SIGNING}/signature_artwork.pdf"));
    let target = SignaturePlaceTarget::Free {
        page,
        at: epdf_ffi::Point { x: 100.0, y: 100.0 },
        target_width: None,
        rotation: None,
    };
    let result = block_on(s.place_mark(
        SignatureMark::Source { bytes: artwork },
        target,
        CancelToken::new(),
    ))
    .unwrap();
    assert!(matches!(result, SignaturePlaceResult::Placed { .. }), "{result:?}");
}

#[test]
fn signature_without_form_fails_to_build() {
    let built = ViewerHost::new(
        ViewerConfig { signature: Some(SignatureConfig::default()), ..Default::default() },
        Arc::new(Delegate),
    );
    assert!(built.is_err());
}

#[test]
fn a_certified_document_refuses_edits_natively() {
    let host = signature_host();
    let doc = open_signing(&host, "signed_certified.pdf");
    // P=2: form fill and signing only, whatever the scope grants.
    let edit = block_on(host.page_edit(doc.clone())).unwrap();
    assert!(!block_on(edit.can_edit()).unwrap());
    let annotations = block_on(host.annotation(doc.clone())).unwrap();
    assert!(!block_on(annotations.can_create()).unwrap());
    let s = block_on(host.signature(doc)).unwrap();
    block_on(s.refresh(CancelToken::new())).unwrap();
    let field = block_on(s.unsigned_fields())
        .unwrap()
        .first()
        .map(|f| f.field.clone())
        .or_else(|| block_on(s.signatures()).unwrap().first().map(|f| f.field.clone()))
        .expect("a signature field");
    assert!(block_on(s.can_fill(field)).unwrap());
}

#[test]
fn a_certification_signed_here_protects_the_document() {
    let host = ViewerHost::new(
        ViewerConfig {
            interaction: true,
            form: Some(Default::default()),
            page_edit: true,
            signature: Some(SignatureConfig { allow_certify: Some(true), ..Default::default() }),
            ..Default::default()
        },
        Arc::new(Delegate),
    )
    .unwrap();
    block_on(host.start()).unwrap();
    host.set_signature_signer(Some(Arc::new(common::TestSigner::load(false))), None);
    let doc = open_signing(&host, "unsigned_sigfield.pdf");
    let edit = block_on(host.page_edit(doc.clone())).unwrap();
    assert!(block_on(edit.can_edit()).unwrap());
    let s = block_on(host.signature(doc)).unwrap();
    block_on(s.refresh(CancelToken::new())).unwrap();
    let field = block_on(s.unsigned_fields()).unwrap()[0].field.clone();
    let input = SignatureSignInput { certify: Some(1), ..sign_input(field) };
    block_on(s.sign(input, None, CancelToken::new(), None)).unwrap();
    assert!(!block_on(edit.can_edit()).unwrap());
}

/// With the `visual` mode (`SignatureConfig.mode`), placing a mark fills
/// the field and needs no signer. The host's key is a function over its
/// signer slot, so without the setting the mode is `sign`
/// (`authority.ts` `getMode`: `key` set).
#[test]
fn placing_a_mark_in_visual_mode_fills_the_field_without_a_signer() {
    let host = ViewerHost::new(
        ViewerConfig {
            interaction: true,
            annotation: Some(Default::default()),
            form: Some(Default::default()),
            signature: Some(SignatureConfig {
                mode: Some(SignatureMode::Visual),
                ..SignatureConfig::default()
            }),
            ..Default::default()
        },
        Arc::new(Delegate),
    )
    .unwrap();
    block_on(host.start()).unwrap();
    let doc = open_signing(&host, "unsigned_sigfield.pdf");
    let s = block_on(host.signature(doc)).unwrap();
    block_on(s.refresh(CancelToken::new())).unwrap();
    assert_eq!(block_on(s.mode()).unwrap(), SignatureMode::Visual);
    let field = block_on(s.unsigned_fields()).unwrap()[0].field.clone();
    let artwork = test_support::fixture(&format!("{SIGNING}/signature_artwork.pdf"));
    let result = block_on(s.place_mark(
        SignatureMark::Source { bytes: artwork },
        SignaturePlaceTarget::Field { field: field.clone() },
        CancelToken::new(),
    ))
    .unwrap();
    assert_eq!(result, SignaturePlaceResult::Filled { field });
}

#[test]
fn a_narrow_scope_cannot_read_a_revision() {
    let host = signature_host_with(Some(vec![
        "doc.open".into(),
        "doc.render".into(),
        "doc.forms.read".into(),
    ]));
    let doc = open_signing(&host, "signed_two_approvals.pdf");
    let s = block_on(host.signature(doc)).unwrap();
    block_on(s.refresh(CancelToken::new())).unwrap();
    let field = block_on(s.signatures()).unwrap()[0].field.clone();
    assert!(block_on(s.read_revision(field, CancelToken::new())).is_err());
}

// 17 close-out.

/// Every `ViewerConfig` field set at once: the plugins install together,
/// a document opens, and each plugin's handle resolves for it.
#[test]
fn every_plugin_builds_together() {
    let ticks = Arc::new(Ticks::default());
    let config = ViewerConfig {
        scope: None,
        identity: None,
        sync: Some(epdf_viewer_host::ViewerSyncConfig {
            order: epdf_viewer_host::sync::SyncOrder::Client,
            connector: None,
        }),
        annotation_name_prefix: Some("viewer:".into()),
        metadata: true,
        search: Some(SearchConfig::default()),
        render: Some(RenderConfig::default()),
        interaction: true,
        feedback: Some(FeedbackConfig::new(ticks)),
        stage: Some(StageConfig::default()),
        selection: true,
        link: true,
        annotation: Some(String::new()),
        form: Some(FormConfig { validation: Some(FormValidation::None) }),
        redaction: Some(RedactionConfig::default()),
        measurement: Some(MeasurementConfig::default()),
        stamp: Some(StampConfig::default()),
        page_edit: true,
        view_manager: true,
        shell: true,
        i18n: Some(I18nConfig {
            locale: None,
            fallback_locale: None,
            locales: vec![en_pack()],
            lazy_locales: vec![],
            loader: None,
        }),
        commands: true,
        standard_commands: Some(epdf_viewer_host::StandardCommandList::ALL.to_vec()),
        actions: Some(epdf_plugin_actions::ffi::ActionsConfig {
            policy: None,
            triggers: None,
            open_sequence: Some(OpenSequence::Off),
            javascript: None,
            utc_offset_minutes: None,
        }),
        signature: Some(SignatureConfig::default()),
        history: true,
        outline: true,
        attachment: true,
    };
    let host = ViewerHost::new(config, Arc::new(Delegate)).unwrap();
    block_on(host.start()).unwrap();
    let bytes = test_support::fixture(&format!("{SIGNING}/unsigned_sigfield.pdf"));
    let doc = block_on(host.open_document(bytes, options())).unwrap().id;
    assert!(!block_on(host.pages(doc.clone())).unwrap().is_empty());
    block_on(host.metadata(doc.clone())).unwrap();
    block_on(host.search(doc.clone())).unwrap();
    block_on(host.render(doc.clone())).unwrap();
    block_on(host.interaction(doc.clone())).unwrap();
    block_on(host.feedback()).unwrap();
    block_on(host.stage(doc.clone())).unwrap();
    block_on(host.selection(doc.clone())).unwrap();
    block_on(host.link(doc.clone())).unwrap();
    block_on(host.annotation(doc.clone())).unwrap();
    block_on(host.form(doc.clone())).unwrap();
    block_on(host.redaction(doc.clone())).unwrap();
    block_on(host.measurement(doc.clone())).unwrap();
    block_on(host.stamp()).unwrap();
    block_on(host.page_edit(doc.clone())).unwrap();
    block_on(host.view_manager()).unwrap();
    block_on(host.shell(doc.clone())).unwrap();
    block_on(host.i18n()).unwrap();
    block_on(host.commands()).unwrap();
    block_on(host.actions(doc.clone())).unwrap();
    let s = block_on(host.signature(doc.clone())).unwrap();
    block_on(s.refresh(CancelToken::new())).unwrap();
    assert!(!block_on(s.unsigned_fields()).unwrap().is_empty());
    block_on(host.close_document(doc)).unwrap();
}

// ── D-1: the host's transport ──────────────────────────────────────────────

/// A host transport that answers recorded replies and keeps every request.
#[derive(Default)]
struct RecordedTransport {
    replies: Mutex<std::collections::VecDeque<(u16, Vec<u8>)>>,
    sent: Mutex<Vec<epdf_plugin_signature::ffi::SignatureTransportRequest>>,
}

impl epdf_plugin_signature::ffi::SignatureTransport for RecordedTransport {
    fn post(
        &self,
        request: epdf_plugin_signature::ffi::SignatureTransportRequest,
        completion: Arc<epdf_plugin_signature::ffi::SignatureTransportCompletion>,
    ) {
        self.sent.lock().unwrap().push(request);
        match self.replies.lock().unwrap().pop_front() {
            Some((status, body)) => {
                std::thread::spawn(move || completion.replied(status, body));
            }
            None => completion.failed("no recorded reply is left".into()),
        }
    }
}

fn kernel_detail(error: &ViewerError) -> String {
    match error {
        ViewerError::Kernel { detail, .. } => detail.clone(),
        ViewerError::Closed => "closed".into(),
    }
}

fn timestamped_host() -> Arc<ViewerHost> {
    let host = ViewerHost::new(
        ViewerConfig {
            interaction: true,
            annotation: Some(Default::default()),
            form: Some(Default::default()),
            signature: Some(SignatureConfig {
                timestamp_authority: Some(
                    epdf_plugin_signature::ffi::SignatureTimestampAuthority {
                        url: "https://tsa.example/stamp".into(),
                        hash: None,
                        policy: None,
                        headers: vec![],
                        timeout_ms: None,
                        retries: Some(0),
                        max_cms_bytes: None,
                    },
                ),
                ..Default::default()
            }),
            ..Default::default()
        },
        Arc::new(Delegate),
    )
    .unwrap();
    block_on(host.start()).unwrap();
    host.set_signature_signer(Some(Arc::new(common::TestSigner::load(false))), None);
    host
}

#[test]
fn the_timestamp_authority_setting_posts_through_the_hosts_transport() {
    let host = timestamped_host();
    let transport = Arc::new(RecordedTransport::default());
    transport.replies.lock().unwrap().push_back((500, b"down".to_vec()));
    host.set_signature_transport(Some(transport.clone()));
    let doc = open_signing(&host, "unsigned_sigfield.pdf");
    let s = block_on(host.signature(doc)).unwrap();
    block_on(s.refresh(CancelToken::new())).unwrap();
    let field = block_on(s.unsigned_fields()).unwrap()[0].field.clone();
    let error = block_on(s.sign(sign_input(field), None, CancelToken::new(), None)).unwrap_err();
    assert!(
        kernel_detail(&error).contains(
            "the timestamp authority at https://tsa.example/stamp did not answer: HTTP 500"
        ),
        "{error:?}"
    );
    let sent = transport.sent.lock().unwrap().clone();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].content_type, "application/timestamp-query");
    assert_eq!(sent[0].max_reply_bytes, 1024 * 1024);
    // The signing is given up: nothing sealed, nothing pending.
    assert!(block_on(s.signatures()).unwrap().is_empty());
    assert_eq!(block_on(s.pending()).unwrap(), None);
}

#[test]
fn without_a_transport_the_authority_gets_no_reply() {
    let host = timestamped_host();
    let doc = open_signing(&host, "unsigned_sigfield.pdf");
    let s = block_on(host.signature(doc)).unwrap();
    block_on(s.refresh(CancelToken::new())).unwrap();
    let field = block_on(s.unsigned_fields()).unwrap()[0].field.clone();
    let error = block_on(s.sign(sign_input(field), None, CancelToken::new(), None)).unwrap_err();
    assert!(
        kernel_detail(&error).contains("no transport: set one on the viewer first"),
        "{error:?}"
    );
}

#[test]
fn a_seal_with_a_revocation_route_reports_its_validation_data() {
    let host = ViewerHost::new(
        ViewerConfig {
            interaction: true,
            annotation: Some(Default::default()),
            form: Some(Default::default()),
            signature: Some(SignatureConfig {
                revocation: Some(epdf_plugin_signature::ffi::SignatureRevocationRoute {
                    url: "https://app.example/revocation".into(),
                    headers: vec![],
                    timeout_ms: None,
                    retries: Some(0),
                    max_reply_bytes: None,
                }),
                ..Default::default()
            }),
            ..Default::default()
        },
        Arc::new(Delegate),
    )
    .unwrap();
    block_on(host.start()).unwrap();
    host.set_signature_signer(Some(Arc::new(common::TestSigner::load(false))), None);
    host.set_signature_trust(Some(Arc::new(common::TestAnchors)));
    let transport = Arc::new(RecordedTransport::default());
    host.set_signature_transport(Some(transport.clone()));
    let doc = open_signing(&host, "unsigned_sigfield.pdf");
    let s = block_on(host.signature(doc)).unwrap();
    block_on(s.refresh(CancelToken::new())).unwrap();
    assert!(block_on(s.can_add_validation_info()).unwrap());
    let field = block_on(s.unsigned_fields()).unwrap()[0].field.clone();
    let done = block_on(s.sign(sign_input(field), None, CancelToken::new(), None)).unwrap();
    // Sealed either way; the follow-up's failure is in the result.
    assert!(done.signature.signed);
    let failure = done.validation_info_error.expect("the follow-up failed");
    assert!(failure.detail.contains("has no timestamp you trust"), "{failure:?}");
    assert_eq!(done.validation_info, None);
    assert!(transport.sent.lock().unwrap().is_empty());
}

/// An empty trust slot is no `trust` setting, as upstream's `trust: null`:
/// `canAddValidationInfo` is false and `addValidationInfo` refuses with
/// `invalid-input` (`services/authority.ts`, `write/validation-info.ts`).
#[test]
fn an_empty_trust_slot_is_no_trust_setting() {
    let host = ViewerHost::new(
        ViewerConfig {
            interaction: true,
            annotation: Some(Default::default()),
            form: Some(Default::default()),
            signature: Some(SignatureConfig {
                revocation: Some(epdf_plugin_signature::ffi::SignatureRevocationRoute {
                    url: "https://app.example/revocation".into(),
                    headers: vec![],
                    timeout_ms: None,
                    retries: Some(0),
                    max_reply_bytes: None,
                }),
                ..Default::default()
            }),
            ..Default::default()
        },
        Arc::new(Delegate),
    )
    .unwrap();
    block_on(host.start()).unwrap();
    let transport = Arc::new(RecordedTransport::default());
    host.set_signature_transport(Some(transport.clone()));
    let doc = open_signing(&host, "unsigned_sigfield.pdf");
    let s = block_on(host.signature(doc)).unwrap();
    block_on(s.refresh(CancelToken::new())).unwrap();
    assert!(!block_on(s.can_add_validation_info()).unwrap());
    let error = block_on(s.add_validation_info(None, CancelToken::new())).unwrap_err();
    match &error {
        ViewerError::Kernel { code, detail, .. } => {
            assert_eq!(code.as_deref(), Some("invalid-input"), "{error:?}");
            assert_eq!(
                detail,
                "adding validation data needs the `revocation` and `trust` settings"
            );
        }
        ViewerError::Closed => panic!("closed"),
    }
    // Anchors in the slot are the setting; an emptied slot is none again.
    host.set_signature_trust(Some(Arc::new(common::TestAnchors)));
    assert!(block_on(s.can_add_validation_info()).unwrap());
    host.set_signature_trust(None);
    assert!(!block_on(s.can_add_validation_info()).unwrap());
    assert!(transport.sent.lock().unwrap().is_empty());
}

// ── the standard commands (#1091, #1089) ──────────────────────────────────

#[derive(Default)]
struct CommandsPlatform {
    saved: Mutex<Vec<(Vec<u8>, String, String)>>,
    copied: Mutex<Vec<String>>,
}

impl epdf_viewer_host::StandardCommandsPlatform for CommandsPlatform {
    fn save_file(
        &self,
        bytes: Vec<u8>,
        file_name: String,
        content_type: String,
    ) -> Result<(), epdf_ffi::HostError> {
        self.saved.lock().unwrap().push((bytes, file_name, content_type));
        Ok(())
    }
    fn copy_text(
        &self,
        text: String,
        completion: Arc<epdf_viewer_host::StandardCommandCompletion>,
    ) -> Result<(), epdf_ffi::HostError> {
        self.copied.lock().unwrap().push(text);
        completion.finish();
        Ok(())
    }
    fn copy_image(
        &self,
        _png: Vec<u8>,
        completion: Arc<epdf_viewer_host::StandardCommandCompletion>,
    ) -> Result<(), epdf_ffi::HostError> {
        completion.finish();
        Ok(())
    }
}

fn standard_commands_host(lists: Vec<epdf_viewer_host::StandardCommandList>) -> Arc<ViewerHost> {
    let config = ViewerConfig {
        interaction: true,
        history: true,
        selection: true,
        commands: true,
        standard_commands: Some(lists),
        ..ViewerConfig::default()
    };
    let host = ViewerHost::new(config, Arc::new(Delegate)).unwrap();
    block_on(host.start()).unwrap();
    host
}

#[test]
fn the_standard_commands_join_the_owners_lists_in_upstreams_order() {
    use epdf_viewer_host::StandardCommandList as L;
    // Named out of order: the join keeps upstream's.
    let host = standard_commands_host(vec![L::Document, L::History, L::Selection, L::Render]);
    let commands = block_on(host.commands()).unwrap();
    let ids = block_on(commands.command_ids()).unwrap();
    let at =
        |id: &str| ids.iter().position(|i| i == id).unwrap_or_else(|| panic!("{id} in {ids:?}"));
    assert!(at("selection:copy") < at("history:undo"));
    assert!(at("history:undo") < at("history:redo"));
    assert!(at("history:redo") < at("snapshot:save"));
    assert!(at("snapshot:save") < at("document:download"));
    assert!(at("document:download") < at("document:print"));
    assert!(!ids.iter().any(|id| id == "annotation:delete"), "{ids:?}");
    let undo = block_on(commands.command("history:undo".into())).unwrap().unwrap();
    assert_eq!(undo.label_key.as_deref(), Some("commands.history.undo"));
}

#[test]
fn document_download_hands_the_platform_the_file() {
    let host = standard_commands_host(vec![epdf_viewer_host::StandardCommandList::Document]);
    let platform = Arc::new(CommandsPlatform::default());
    host.set_commands_platform(Some(platform.clone()), true);
    let doc = open_signing(&host, "unsigned_sigfield.pdf");
    let commands = block_on(host.commands()).unwrap();
    let result = block_on(commands.execute("document:download".into(), Some(doc), None)).unwrap();
    assert_eq!(result, CommandExecuteResult::Executed);
    let saved = platform.saved.lock().unwrap();
    assert_eq!(saved.len(), 1);
    assert!(saved[0].0.starts_with(b"%PDF"), "{:?}", &saved[0].0[..8.min(saved[0].0.len())]);
    assert_eq!(saved[0].2, "application/pdf");
    assert!(saved[0].1.ends_with(".pdf"), "{}", saved[0].1);
}

/// What the command hands over is what `save` answers, under the document's name, and the host's
/// table is empty again.
#[test]
fn document_download_gives_the_platform_set_last_what_save_answers() {
    let config = ViewerConfig {
        metadata: true,
        commands: true,
        standard_commands: Some(vec![epdf_viewer_host::StandardCommandList::Document]),
        ..ViewerConfig::default()
    };
    let host = ViewerHost::new(config, Arc::new(Delegate)).unwrap();
    block_on(host.start()).unwrap();
    let platform = Arc::new(CommandsPlatform::default());
    host.set_commands_platform(Some(platform.clone()), true);
    let doc = open_signing(&host, "unsigned_sigfield.pdf");
    block_on(host.rename_document(doc.clone(), "Contract".into())).unwrap();
    let commands = block_on(host.commands()).unwrap();
    let execute =
        || block_on(commands.execute("document:download".into(), Some(doc.clone()), None));
    let download = || execute().unwrap();
    let unsaved = || block_on(host.has_unsaved_changes(doc.clone())).unwrap();
    let metadata = block_on(host.metadata(doc.clone())).unwrap();
    let change = |title: &str| {
        let patch = MetadataPatch { title: Some(title.into()), ..Default::default() };
        block_on(metadata.update(patch, CancelToken::new())).unwrap();
        assert!(unsaved());
    };

    assert_eq!(download(), CommandExecuteResult::Executed);
    let expected =
        block_on(host.save(doc.clone(), SaveMode::Incremental, CancelToken::new())).unwrap();
    {
        let saved = platform.saved.lock().unwrap();
        let (bytes, name, content_type) = &saved[0];
        assert!(*bytes == expected, "the bytes `save` answers");
        assert_eq!((name.as_str(), content_type.as_str()), ("Contract.pdf", "application/pdf"));
    }
    assert_eq!(block_on(host.host_table_entries()).unwrap(), 0);

    // Another platform gets the next one.
    let next = Arc::new(CommandsPlatform::default());
    host.set_commands_platform(Some(next.clone()), true);
    change("First");
    assert_eq!(download(), CommandExecuteResult::Executed);
    assert!(!unsaved());

    // With none nobody saves files, so the command fails and the change stays unsaved. It still
    // shows as enabled, as upstream: only the document and the permissions decide that.
    host.set_commands_platform(None, true);
    change("Second");
    let can = block_on(commands.can_execute("document:download".into(), Some(doc.clone())));
    assert!(can.unwrap());
    let error = execute().unwrap_err();
    assert_eq!(kernel_code(&error), Some("unsupported"), "{error:?}");
    assert!(unsaved());
    assert_eq!(platform.saved.lock().unwrap().len(), 1);
    assert_eq!(next.saved.lock().unwrap().len(), 1);
    assert_eq!(block_on(host.host_table_entries()).unwrap(), 0);
}

#[test]
fn document_download_is_off_once_its_document_has_closed() {
    let host = standard_commands_host(vec![epdf_viewer_host::StandardCommandList::Document]);
    let platform = Arc::new(CommandsPlatform::default());
    host.set_commands_platform(Some(platform.clone()), true);
    let doc = open_signing(&host, "unsigned_sigfield.pdf");
    let commands = block_on(host.commands()).unwrap();
    let can = || block_on(commands.can_execute("document:download".into(), Some(doc.clone())));
    assert!(can().unwrap());
    block_on(host.close_document(doc.clone())).unwrap();
    assert!(!can().unwrap());
    let ran = block_on(commands.execute("document:download".into(), Some(doc.clone()), None));
    assert!(matches!(ran, Ok(CommandExecuteResult::Rejected { .. })), "{ran:?}");
    assert!(platform.saved.lock().unwrap().is_empty());
}

#[test]
fn selection_copy_with_nothing_selected_is_rejected() {
    let host = standard_commands_host(vec![epdf_viewer_host::StandardCommandList::Selection]);
    let doc = open_signing(&host, "unsigned_sigfield.pdf");
    let commands = block_on(host.commands()).unwrap();
    // Nothing is selected, so the command is not enabled and never reaches
    // the platform either way.
    let result = block_on(commands.execute("selection:copy".into(), Some(doc), None)).unwrap();
    assert!(matches!(result, CommandExecuteResult::Rejected { .. }), "{result:?}");
}

// ── D-1 (2026-12-07): the signature's room ─────────────────────────────────

/// `common::TestSigner`, counting the times it is asked to sign.
struct CountingSigner {
    inner: common::TestSigner,
    calls: Arc<std::sync::atomic::AtomicUsize>,
}

impl CountingSigner {
    fn new() -> (Arc<Self>, Arc<std::sync::atomic::AtomicUsize>) {
        let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        (
            Arc::new(CountingSigner {
                inner: common::TestSigner::load(false),
                calls: calls.clone(),
            }),
            calls,
        )
    }
}

impl epdf_plugin_signature::ffi::SignatureSigner for CountingSigner {
    fn certificate_chain(&self) -> Result<Vec<Vec<u8>>, ViewerError> {
        self.inner.certificate_chain()
    }
    fn algorithm(&self) -> epdf_plugin_signature::ffi::SignatureKeyAlgorithm {
        self.inner.algorithm()
    }
    fn digest(&self) -> epdf_plugin_signature::ffi::SignatureDigest {
        self.inner.digest()
    }
    fn sign(
        &self,
        message: Vec<u8>,
        completion: Arc<epdf_plugin_signature::ffi::SignatureSignCompletion>,
    ) {
        self.calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        self.inner.sign(message, completion)
    }
}

/// An open `unsigned_sigfield.pdf`, its signature handle and its field.
fn unsigned_field(
    host: &ViewerHost,
) -> (Arc<epdf_plugin_signature::ffi::SignatureHandle>, epdf_ffi::FormFieldRef) {
    let doc = open_signing(host, "unsigned_sigfield.pdf");
    let s = block_on(host.signature(doc)).unwrap();
    block_on(s.refresh(CancelToken::new())).unwrap();
    let field = block_on(s.unsigned_fields()).unwrap()[0].field.clone();
    (s, field)
}

/// The room a sealed signature's `/Contents` holds in the file, in bytes:
/// the gap its byte range leaves, without the two brackets, as hex digits.
/// (`contents_size_bytes` on the signature is the CMS it holds, not the room.)
fn room_of(info: &epdf_plugin_signature::ffi::SignatureInfo) -> u64 {
    let range = info.byte_range.as_ref().expect("a sealed signature has a byte range");
    (range[2] - range[0] - range[1] - 2) / 2
}

/// A room of 32768 asked of `sign`, `prepare_signature` and `finish` is the
/// room the file holds (#1207): the gap the signed signature's byte range
/// leaves, and the prepared signing's `contents_size_bytes`.
#[test]
fn a_room_asked_for_reaches_the_file_over_pdfium() {
    use epdf_plugin_signature::ffi::{
        SignatureFinishOptions, SignatureFinishResult, SignaturePrepareInput,
    };
    let host = signature_host();
    host.set_signature_signer(Some(Arc::new(common::TestSigner::load(false))), None);

    let (s, field) = unsigned_field(&host);
    let input = SignatureSignInput { contents_size_bytes: Some(32768), ..sign_input(field) };
    let done = block_on(s.sign(input, None, CancelToken::new(), None)).unwrap();
    assert!(done.signature.signed);
    assert_eq!(room_of(&done.signature), 32768);

    let (s, field) = unsigned_field(&host);
    let prepared = block_on(s.prepare_signature(
        SignaturePrepareInput {
            field: Some(field.clone()),
            mark: sign_input(field).mark,
            signer: None,
            certify: None,
            lock: None,
            sub_filter: None,
            digest: None,
            timestamp_authority: None,
            contents_size_bytes: Some(32768),
        },
        CancelToken::new(),
    ))
    .unwrap();
    assert_eq!(prepared.contents_size_bytes, 32768);
    block_on(s.cancel_pending(CancelToken::new())).unwrap();

    let (s, field) = unsigned_field(&host);
    block_on(s.fill_field(field.clone(), sign_input(field).mark.unwrap(), CancelToken::new()))
        .unwrap();
    let options = SignatureFinishOptions {
        field: None,
        signer: None,
        certify: None,
        lock: None,
        timestamp_authority: None,
        contents_size_bytes: Some(32768),
    };
    match block_on(s.finish(options, None, CancelToken::new(), None)).unwrap() {
        SignatureFinishResult::Signed { result, .. } => {
            assert_eq!(room_of(&result.signature), 32768)
        }
        other => panic!("expected signed, got {other:?}"),
    }
}

/// A room the key's signature can't fit (128), or one past 4 MiB, is
/// refused before the key is asked to sign, with upstream's text, by `sign`,
/// `prepare_signature` and `finish` alike; nothing is sealed or left pending.
/// A prepare measures no key, so its 128 is the engine's range refusal.
#[test]
fn a_room_out_of_range_is_refused_before_the_key_signs_over_pdfium() {
    use epdf_plugin_signature::ffi::{SignatureFinishOptions, SignaturePrepareInput};
    /// The engine's refusal of a room outside its range.
    const RANGE: &str = "contentsSize must be an integer in [256, 4194304]";
    let host = signature_host();
    let (signer, calls) = CountingSigner::new();
    host.set_signature_signer(Some(signer), None);
    for (room, text) in
        [(128, "and 128 were asked for: pass `contentsSizeBytes: 4096`"), (5 * 1024 * 1024, RANGE)]
    {
        let (s, field) = unsigned_field(&host);
        let input =
            SignatureSignInput { contents_size_bytes: Some(room), ..sign_input(field.clone()) };
        let refused = [
            ("sign", block_on(s.sign(input, None, CancelToken::new(), None)).map(|_| ())),
            (
                "prepare",
                block_on(s.prepare_signature(
                    SignaturePrepareInput {
                        field: Some(field.clone()),
                        mark: sign_input(field.clone()).mark,
                        signer: None,
                        certify: None,
                        lock: None,
                        sub_filter: None,
                        digest: None,
                        timestamp_authority: None,
                        contents_size_bytes: Some(room),
                    },
                    CancelToken::new(),
                ))
                .map(|_| ()),
            ),
            ("finish", {
                let mark = sign_input(field.clone()).mark.unwrap();
                block_on(s.fill_field(field.clone(), mark, CancelToken::new())).unwrap();
                let options = SignatureFinishOptions {
                    field: None,
                    signer: None,
                    certify: None,
                    lock: None,
                    timestamp_authority: None,
                    contents_size_bytes: Some(room),
                };
                block_on(s.finish(options, None, CancelToken::new(), None)).map(|_| ())
            }),
        ];
        for (call, outcome) in refused {
            let error = outcome.expect_err(call);
            let text = if call == "prepare" { RANGE } else { text };
            assert!(kernel_detail(&error).contains(text), "{call} {room}: {error:?}");
            assert_eq!(kernel_code(&error), Some("operation-failed"), "{call} {room}: {error:?}");
            assert_eq!(block_on(s.pending()).unwrap(), None, "{call} {room}");
            assert!(block_on(s.signatures()).unwrap().iter().all(|info| !info.signed));
        }
    }
    assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
}

/// An authority's `max_cms_bytes` reaches the room's reckoning: one past 4
/// MiB is refused as upstream refuses it, before the key signs and before
/// the authority is asked.
#[test]
fn an_authoritys_max_cms_bytes_out_of_range_is_refused_before_the_key_signs() {
    use epdf_plugin_signature::ffi::{SignatureCallAuthority, SignatureTimestampAuthority};
    let host = signature_host();
    let (signer, calls) = CountingSigner::new();
    host.set_signature_signer(Some(signer), None);
    let transport = Arc::new(RecordedTransport::default());
    host.set_signature_transport(Some(transport.clone()));
    let (s, field) = unsigned_field(&host);
    let authority = SignatureTimestampAuthority {
        url: "https://tsa.example/stamp".into(),
        hash: None,
        policy: None,
        headers: vec![],
        timeout_ms: None,
        retries: Some(0),
        max_cms_bytes: Some(5 * 1024 * 1024),
    };
    let input = SignatureSignInput {
        timestamp_authority: Some(SignatureCallAuthority::Http { authority }),
        ..sign_input(field)
    };
    let error = block_on(s.sign(input, None, CancelToken::new(), None)).unwrap_err();
    assert!(
        kernel_detail(&error)
            .contains("maxCmsBytes must be a whole number of bytes from 1 to 4194304"),
        "{error:?}"
    );
    assert_eq!(kernel_code(&error), Some("invalid-input"), "{error:?}");
    assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
    assert!(transport.sent.lock().unwrap().is_empty());
}

// ── trust set on the host (CU-SC7) ─────────────────────────────────────────

/// What a signature listener heard, as values.
#[derive(Default)]
struct HeardSignatureEvents(Mutex<Vec<epdf_plugin_signature::ffi::SignatureEvent>>);
impl epdf_plugin_signature::ffi::SignatureEventListener for HeardSignatureEvents {
    fn on_event(&self, event: epdf_plugin_signature::ffi::SignatureEvent) {
        self.0.lock().unwrap().push(event);
    }
    fn on_end(&self) {}
}

impl HeardSignatureEvents {
    /// The verdicts of the first `Validated` event, waited for up to ten
    /// seconds.
    fn validated(&self) -> Vec<epdf_plugin_signature::ffi::SignatureVerdict> {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let found = self.0.lock().unwrap().iter().find_map(|event| match event {
                epdf_plugin_signature::ffi::SignatureEvent::Validated { verdicts, .. } => {
                    Some(verdicts.clone())
                }
                _ => None,
            });
            if let Some(verdicts) = found {
                return verdicts;
            }
            assert!(Instant::now() < deadline, "no Validated event arrived");
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

/// A field signed with the TEST-ONLY key, judged once with no trust,
/// settled, and a listener on its signatures from then on.
fn judged_without_trust(
    host: &ViewerHost,
) -> (
    Arc<epdf_plugin_signature::ffi::SignatureHandle>,
    Arc<HeardSignatureEvents>,
    Arc<epdf_ffi::Subscription>,
) {
    host.set_signature_signer(Some(Arc::new(common::TestSigner::load(false))), None);
    let doc = open_signing(host, "unsigned_sigfield.pdf");
    let s = block_on(host.signature(doc)).unwrap();
    block_on(s.refresh(CancelToken::new())).unwrap();
    let field = block_on(s.unsigned_fields()).unwrap()[0].field.clone();
    block_on(s.sign(sign_input(field), None, CancelToken::new(), None)).unwrap();
    let verdicts =
        block_on(s.validate(SignatureValidateRequest::default(), CancelToken::new())).unwrap();
    assert!(verdicts.iter().all(|v| v.trust != SignatureTrustStatus::Trusted), "{verdicts:?}");
    let deadline = Instant::now() + Duration::from_secs(10);
    while block_on(s.has_pending_verdicts()).unwrap() {
        assert!(Instant::now() < deadline, "the first check never settled");
        std::thread::sleep(Duration::from_millis(10));
    }
    let events = Arc::new(HeardSignatureEvents::default());
    let subscription = s.subscribe(events.clone());
    // Any reply after the subscription means it is in place.
    block_on(s.pending()).unwrap();
    (s, events, subscription)
}

/// Upstream's recheck on a trust change (`sync/validation.ts:188`) over the
/// host's setter: the held verdicts go pending at once, and the check that
/// follows trusts the fixture's signer through the source the host set.
#[test]
fn setting_signature_trust_marks_verdicts_pending_and_checks_again() {
    let host = signature_host();
    let (s, events, _subscription) = judged_without_trust(&host);
    host.set_signature_trust(Some(Arc::new(common::TestAnchors)));
    assert!(block_on(s.has_pending_verdicts()).unwrap(), "the held verdicts are out of date");
    let verdicts = events.validated();
    let verdict = &verdicts[0];
    assert_eq!(verdict.trust, SignatureTrustStatus::Trusted, "{verdict:?}");
    assert_eq!(verdict.summary, SignatureSummary::Valid, "{verdict:?}");
    assert!(
        matches!(
            &verdict.trusted_through,
            Some(epdf_plugin_signature::ffi::SignatureTrustSource::App { name }) if !name.is_empty()
        ),
        "{verdict:?}"
    );
}

/// The timestamp trust decides only which authorities may timestamp what
/// the viewer seals, so setting it checks nothing again: upstream rechecks
/// on `trust` and `validationRevocation` alone (`sync/validation.ts:188`).
/// The setting is in place for the next call, and clearing it hands the
/// authorities back to `trust`.
#[test]
fn setting_timestamp_trust_takes_effect_without_checking_again() {
    use epdf_plugin_signature::ffi::{SignatureTrustedCertificate, trusted_certificates};
    let host = signature_host();
    let (s, events, _subscription) = judged_without_trust(&host);
    assert!(!block_on(s.settings()).unwrap().has_timestamp_trust);
    let port = trusted_certificates(vec![SignatureTrustedCertificate {
        certificate: common::pem_der("TEST-ONLY-signer.pem"),
        uses: Some(vec![epdf_plugin_signature::ffi::SignatureTrustUse::Timestamps]),
        signers: None,
        name: None,
    }])
    .unwrap();
    host.set_signature_timestamp_trust(Some(port));
    assert!(block_on(s.settings()).unwrap().has_timestamp_trust);
    assert!(!block_on(s.has_pending_verdicts()).unwrap(), "the verdicts stay current");
    host.set_signature_timestamp_trust(None);
    assert!(!block_on(s.settings()).unwrap().has_timestamp_trust);
    // A round trip after both changes: nothing was checked meanwhile.
    block_on(s.pending()).unwrap();
    assert!(
        !events.0.lock().unwrap().iter().any(|event| matches!(
            event,
            epdf_plugin_signature::ffi::SignatureEvent::Validated { .. }
        )),
        "no check followed"
    );
}

/// `trustedCertificates` and `combineTrust` over the host: each entry vouches
/// only for its uses, and the verdict names the entry that vouched for the
/// signer. A certificate that can't be read fails with upstream's
/// words.
#[test]
fn trusted_certificates_names_the_source_that_vouches() {
    use epdf_plugin_signature::ffi::{
        SignatureTrustSource, SignatureTrustUse, SignatureTrustedCertificate, combine_trust,
        trusted_certificates,
    };
    let entry = |uses: SignatureTrustUse, name: &str| {
        trusted_certificates(vec![SignatureTrustedCertificate {
            certificate: common::pem_der("TEST-ONLY-signer.pem"),
            uses: Some(vec![uses]),
            signers: None,
            name: Some(name.into()),
        }])
        .unwrap()
    };
    let host = signature_host();
    let (s, events, _subscription) = judged_without_trust(&host);
    host.set_signature_trust_port(Some(combine_trust(vec![
        entry(SignatureTrustUse::Timestamps, "Our timestamps"),
        entry(SignatureTrustUse::Signatures, "Our signers"),
    ])));
    assert!(block_on(s.has_pending_verdicts()).unwrap());
    let verdicts = events.validated();
    assert_eq!(verdicts[0].trust, SignatureTrustStatus::Trusted, "{verdicts:?}");
    assert_eq!(
        verdicts[0].trusted_through,
        Some(SignatureTrustSource::App { name: "Our signers".into() })
    );

    let error = trusted_certificates(vec![
        SignatureTrustedCertificate {
            certificate: common::pem_der("TEST-ONLY-signer.pem"),
            uses: None,
            signers: None,
            name: None,
        },
        SignatureTrustedCertificate {
            certificate: vec![1, 2, 3],
            uses: None,
            signers: None,
            name: None,
        },
    ])
    .err()
    .expect("an entry without a certificate");
    match &error {
        ViewerError::Kernel { name, code, detail } => {
            // Upstream's `EngineError` with the code `InvalidArg`, which the
            // host's error carries as `invalid-input`.
            assert_eq!(name, "EngineError", "{error:?}");
            assert_eq!(code.as_deref(), Some("invalid-input"), "{error:?}");
            assert!(
                detail.starts_with(
                    "trustedCertificates(): entry 1 holds no certificate that can be read: "
                ),
                "{error:?}"
            );
        }
        ViewerError::Closed => panic!("{error:?}"),
    }
}

/// A host's provider, asked from the kernel thread and answering from its
/// own: it hears what is judged, when, and with which certificate, and the
/// source it names is the one the verdict names.
#[test]
fn a_foreign_trust_provider_is_asked_with_the_request() {
    use epdf_plugin_signature::ffi::{
        SignatureTrustAnchor, SignatureTrustAnswer, SignatureTrustCompletion,
        SignatureTrustProvider, SignatureTrustRequest, SignatureTrustSource, SignatureTrustUse,
        SignatureValidationTimeKind, foreign_trust,
    };
    struct Provider(Mutex<Vec<SignatureTrustRequest>>);
    impl SignatureTrustProvider for Provider {
        fn trust_anchors(
            &self,
            request: SignatureTrustRequest,
            completion: Arc<SignatureTrustCompletion>,
        ) {
            self.0.lock().unwrap().push(request);
            std::thread::spawn(move || {
                completion.finish(SignatureTrustAnswer {
                    anchors: vec![SignatureTrustAnchor {
                        certificate: common::pem_der("TEST-ONLY-signer.pem"),
                        uses: vec![SignatureTrustUse::Signatures],
                        source: SignatureTrustSource::Other { name: "The host's store".into() },
                        signers: None,
                        policies: None,
                        policies_on: None,
                        periods: None,
                    }],
                    missing: vec![],
                    candidates: vec![],
                    restrictions: vec![],
                })
            });
        }
    }
    let host = signature_host();
    let (_s, events, _subscription) = judged_without_trust(&host);
    let provider = Arc::new(Provider(Mutex::default()));
    host.set_signature_trust_port(Some(foreign_trust(provider.clone())));
    let verdicts = events.validated();
    assert_eq!(verdicts[0].trust, SignatureTrustStatus::Trusted, "{verdicts:?}");
    assert_eq!(
        verdicts[0].trusted_through,
        Some(SignatureTrustSource::Other { name: "The host's store".into() })
    );
    let asked = provider.0.lock().unwrap().clone();
    let request = &asked[0];
    assert_eq!(request.use_, SignatureTrustUse::Signatures);
    assert_eq!(request.at_kind, SignatureValidationTimeKind::Now);
    assert_eq!(request.certificate, common::pem_der("TEST-ONLY-signer.pem"));
    assert!(!request.at.is_empty());
}

/// A provider whose first ask holds the kernel thread inside
/// `trust_anchors` until the test releases it, then vouches for the
/// TEST-ONLY certificate.
struct HeldProvider {
    armed: std::sync::atomic::AtomicBool,
    entered: Mutex<mpsc::Sender<()>>,
    release: Mutex<mpsc::Receiver<()>>,
}

impl epdf_plugin_signature::ffi::SignatureTrustProvider for HeldProvider {
    fn trust_anchors(
        &self,
        _request: epdf_plugin_signature::ffi::SignatureTrustRequest,
        completion: Arc<epdf_plugin_signature::ffi::SignatureTrustCompletion>,
    ) {
        use epdf_plugin_signature::ffi::{
            SignatureTrustAnchor, SignatureTrustAnswer, SignatureTrustSource, SignatureTrustUse,
        };
        if self.armed.swap(false, std::sync::atomic::Ordering::SeqCst) {
            self.entered.lock().unwrap().send(()).unwrap();
            self.release.lock().unwrap().recv_timeout(Duration::from_secs(10)).unwrap();
        }
        completion.finish(SignatureTrustAnswer {
            anchors: vec![SignatureTrustAnchor {
                certificate: common::pem_der("TEST-ONLY-signer.pem"),
                uses: vec![SignatureTrustUse::Signatures],
                source: SignatureTrustSource::Other { name: "The held provider".into() },
                signers: None,
                policies: None,
                policies_on: None,
                periods: None,
            }],
            missing: vec![],
            candidates: vec![],
            restrictions: vec![],
        });
    }
}

/// Trust set from another thread while a check is inside the provider's
/// `trust_anchors`: the check's probe and answer still come from one value
/// (a debug build asserts they agree, on the kernel thread), and the check
/// that follows judges by the trust set last.
#[test]
fn trust_set_while_a_check_asks_the_provider_keeps_the_check_on_one_value() {
    use epdf_plugin_signature::ffi::{SignatureTrustSource, foreign_trust};
    let host = signature_host();
    let (s, _events, _subscription) = judged_without_trust(&host);
    let (entered_tx, entered) = mpsc::channel();
    let (release, release_rx) = mpsc::channel();
    let provider = Arc::new(HeldProvider {
        armed: true.into(),
        entered: Mutex::new(entered_tx),
        release: Mutex::new(release_rx),
    });
    host.set_signature_trust_port(Some(foreign_trust(provider)));
    entered.recv_timeout(Duration::from_secs(10)).expect("the recheck asks the provider");
    // The kernel thread is inside `trust_anchors`; the trait's trust is set
    // from here meanwhile.
    host.set_signature_trust(Some(Arc::new(common::TestAnchors)));
    release.send(()).unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    let verdicts = loop {
        // A kernel thread that panicked answers `Closed` here.
        if !block_on(s.has_pending_verdicts()).unwrap() {
            break block_on(s.verdicts()).unwrap().expect("verdicts");
        }
        assert!(Instant::now() < deadline, "the checks never settled");
        std::thread::sleep(Duration::from_millis(10));
    };
    assert_eq!(verdicts[0].trust, SignatureTrustStatus::Trusted, "{verdicts:?}");
    assert!(
        matches!(&verdicts[0].trusted_through, Some(SignatureTrustSource::App { name }) if !name.is_empty()),
        "the trust set last decides: {verdicts:?}"
    );
}

// ── what an abort leaves behind ────────────────────────────────────────────

/// Opens and signings aborted at each moment of their call, on the engine
/// itself: what the worker made for a caller that is gone is given back
/// (`WorkerQueue.giveBack`).
mod abandoned {
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::time::Duration;

    use epdf_kernel::Promise;
    use epdf_kernel::engine::DocumentHandle;
    use epdf_viewer_host::native_engine::{HeldReply, NativeEngine, intercept_replies};
    use epdf_viewer_host::sync_storage::register_storage;
    use serde_json::{Value, json};

    use super::common::kernel::{Kernel, code, hello_world, reason, upstream_fixture};
    use super::common::memory_storage::Store;

    type Doc = Rc<dyn DocumentHandle>;

    /// The replies as they arrive, and the one kept back.
    #[derive(Clone, Default)]
    struct Replies {
        /// Each reply read: its kind, and whether it was a refusal.
        read: Rc<RefCell<Vec<(String, bool)>>>,
        held: Rc<RefCell<Option<HeldReply>>>,
    }

    impl Replies {
        /// Note every reply of this thread from now on, and keep the first
        /// of `kind` back.
        fn holding(kind: &'static str) -> Replies {
            let replies = Replies::default();
            let (this, armed) = (replies.clone(), std::cell::Cell::new(true));
            intercept_replies(Some(Rc::new(move |mut reply| {
                if reply.kind() == kind && armed.replace(false) {
                    *this.held.borrow_mut() = Some(reply);
                    return None;
                }
                this.note(&mut reply);
                Some(reply)
            })));
            replies
        }

        fn note(&self, reply: &mut HeldReply) {
            let kind = reply.kind().to_owned();
            let refused = reply.envelope().is_none_or(|envelope| envelope.get("error").is_some());
            self.read.borrow_mut().push((kind, refused));
        }

        fn wait(&self, k: &Kernel) {
            k.until(|| self.held.borrow().is_some());
        }

        /// Let the held reply go on, changed by `change`.
        fn deliver_with(&self, change: impl FnOnce(&mut Value)) {
            let mut reply = self.held.borrow_mut().take().expect("a held reply");
            change(reply.envelope().expect("a reply that reads"));
            self.note(&mut reply);
            reply.deliver();
        }

        fn deliver(&self) {
            self.deliver_with(|_| {});
        }

        /// The kinds answered, none of them a refusal.
        fn answered(&self) -> Vec<String> {
            let read = self.read.borrow();
            assert!(read.iter().all(|(_, refused)| !refused), "{read:?}");
            read.iter().map(|(kind, _)| kind.clone()).collect()
        }
    }

    fn kernel() -> (Kernel, Rc<NativeEngine>) {
        let k = Kernel::new();
        let engine = k.engine(json!({ "userId": "ann" }), Some(vec!["*".into()]));
        (k, engine)
    }

    /// `unsigned_sigfield.pdf`, its sync kept in a storage when `stored`.
    fn signing_doc(k: &Kernel, engine: &NativeEngine, stored: bool) -> Doc {
        let options = if stored {
            json!({ "sync": "server", "syncStorage": register_storage(Store::new().storage()) })
        } else {
            json!({})
        };
        k.wait(&k.open(engine, upstream_fixture("unsigned_sigfield.pdf"), options))
    }

    fn prepare(doc: &Doc) -> Promise<Value> {
        let field = json!({ "kind": "fqn", "name": "sig" });
        doc.call("signatures.prepare", None, vec![json!({ "field": field })])
    }

    fn cancel(doc: &Doc, signing: &Value) -> Promise<Value> {
        doc.call("signatures.cancel", None, vec![signing.clone()])
    }

    /// A write: refused `SigningPending` while a signing is pending.
    fn write(doc: &Doc, value: &str) -> Promise<Value> {
        doc.call("metadata.update", None, vec![json!({ "title": value })])
    }

    /// Each signing event as `prepared <id>` or `cancelled <id>`, and every
    /// other event's type.
    fn heard(doc: &Doc) -> Rc<RefCell<Vec<String>>> {
        let seen = Rc::new(RefCell::new(Vec::new()));
        let log = seen.clone();
        // Listens for as long as the document lives.
        std::mem::forget(doc.subscribe(Rc::new(move |event| {
            let kind = event["type"].as_str().unwrap_or_default();
            log.borrow_mut().push(match event["signingId"].as_str() {
                Some(id) => format!("{} {id}", kind.trim_start_matches("signatures.")),
                None => kind.to_owned(),
            });
        })));
        seen
    }

    fn open_plain(k: &Kernel, engine: &NativeEngine) -> Promise<Doc> {
        k.open(engine, hello_world(), json!({}))
    }

    /// `doc-1` is free on the worker of `k`'s engine: another engine opens
    /// it.
    fn assert_first_id_is_free(k: &Kernel) {
        let twin = k.twin(json!({ "userId": "ann" }), Some(vec!["*".into()]));
        let doc = k.wait(&open_plain(k, &twin));
        assert_eq!(doc.id(), "doc-1");
        let pages = k.wait(&doc.call("pages.list", None, vec![]));
        assert_eq!(pages["pages"].as_array().map(Vec::len), Some(1));
        k.wait(&doc.call("close", None, vec![]));
    }

    #[test]
    fn a_prepare_aborted_after_the_worker_answered_leaves_no_signing_pending() {
        for stored in [false, true] {
            let (k, engine) = kernel();
            let doc = signing_doc(&k, &engine, stored);
            let seen = heard(&doc);
            let replies = Replies::holding("signatures.prepare");
            let left = prepare(&doc);
            replies.wait(&k);
            left.abort(Some(json!("left")));
            assert!(k.refusal(&left).is_abort());
            replies.deliver();
            let again = k.wait(&prepare(&doc));
            // The abandoned signing is told of, as a cancelled write is, and
            // so is its end.
            let first = seen.borrow()[0].trim_start_matches("prepared ").to_owned();
            let second = again["signingId"].as_str().unwrap();
            assert_eq!(
                *seen.borrow(),
                [
                    format!("prepared {first}"),
                    format!("cancelled {first}"),
                    format!("prepared {second}")
                ],
                "stored: {stored}"
            );
            k.wait(&cancel(&doc, &again["signingId"]));
            k.wait(&doc.call("close", None, vec![]));
        }
    }

    // ts: packages/engine/main/test/worker-queue.test.ts:176
    #[test]
    fn cancels_the_signing_of_an_aborted_prepare_before_a_write_asked_after_it() {
        for stored in [false, true] {
            let (k, engine) = kernel();
            let doc = signing_doc(&k, &engine, stored);
            let replies = Replies::holding("signatures.prepare");
            let left = prepare(&doc);
            // Both asked for before the prepare is answered.
            let write = write(&doc, "after");
            let again = prepare(&doc);
            replies.wait(&k);
            left.abort(Some(json!("left")));
            replies.deliver();
            k.wait(&write);
            let again = k.wait(&again);
            assert_eq!(
                replies.answered(),
                [
                    "signatures.prepare",
                    "signatures.cancel",
                    "metadata.update",
                    "signatures.prepare"
                ],
                "stored: {stored}"
            );
            k.wait(&cancel(&doc, &again["signingId"]));
            k.wait(&doc.call("close", None, vec![]));
        }
    }

    #[test]
    fn a_prepare_aborted_while_it_waits_behind_a_write_never_runs() {
        let (k, engine) = kernel();
        let doc = signing_doc(&k, &engine, true);
        let seen = heard(&doc);
        let replies = Replies::holding("metadata.update");
        let first = write(&doc, "first");
        let left = prepare(&doc);
        let after = write(&doc, "after");
        replies.wait(&k);
        left.abort(Some(json!("left")));
        assert!(k.refusal(&left).is_abort());
        replies.deliver();
        k.wait(&first);
        k.wait(&after);
        k.idle();
        assert_eq!(replies.answered(), ["metadata.update", "metadata.update"]);
        assert_eq!(*seen.borrow(), ["metadata.updated", "metadata.updated"]);
        let again = k.wait(&prepare(&doc));
        k.wait(&cancel(&doc, &again["signingId"]));
        k.wait(&doc.call("close", None, vec![]));
    }

    /// A stopped document refuses every call but a close and a recovery
    /// copy, and still takes a signing back.
    #[test]
    fn a_signing_is_given_back_on_a_document_that_stopped() {
        let (k, engine) = kernel();
        let doc = signing_doc(&k, &engine, true);
        let replies = Replies::holding("signatures.prepare");
        let left = prepare(&doc);
        replies.wait(&k);
        left.abort(None);
        // No real answer both hands out a signing and stops the document.
        // This one does, so the cancel meets a stopped binding.
        replies.deliver_with(|envelope| {
            envelope["error"] = json!({ "code": "Conflict", "message": "stopped",
                "details": { "reason": "recovery-required" } });
        });
        let refused = k.refusal(&write(&doc, "after"));
        assert_eq!(reason(&refused).as_deref(), Some("recovery-required"), "{refused:?}");
        k.idle();
        assert_eq!(
            *replies.read.borrow(),
            [("signatures.prepare".to_owned(), true), ("signatures.cancel".to_owned(), false)]
        );
    }

    // ts: packages/engine/main/test/signing-aborted.test.ts:16
    #[test]
    fn a_prepare_aborted_at_any_moment_is_aborted_whole_or_hands_its_signing_over() {
        let (k, engine) = kernel();
        let doc = signing_doc(&k, &engine, false);
        let seen = heard(&doc);
        let mut handed_over = Vec::new();
        let mut aborted = 0;
        for turn in 0..=20u32 {
            let left = prepare(&doc);
            if turn == 20 {
                k.until(|| left.peek().is_some());
            } else if turn > 0 {
                std::thread::sleep(Duration::from_micros(100) * turn);
                k.run();
            }
            left.abort(Some(json!("left")));
            match k.settle(&left) {
                Ok(prepared) => {
                    handed_over.push(prepared["signingId"].as_str().unwrap().to_owned());
                    k.wait(&cancel(&doc, &prepared["signingId"]));
                }
                Err(error) => {
                    assert!(error.is_abort(), "{error:?}");
                    aborted += 1;
                }
            }
            k.wait(&write(&doc, &format!("after {turn}")));
        }
        assert!(aborted > 0);
        assert!(!handed_over.is_empty());
        // Upstream announces only the signings it hands over. Here each one
        // the worker prepared is announced, and its end right after it.
        let seen: Vec<String> =
            seen.borrow().iter().filter(|event| event.contains(' ')).cloned().collect();
        let mut announced = Vec::new();
        for pair in seen.chunks(2) {
            let id = pair[0].strip_prefix("prepared ").expect("a signing").to_owned();
            assert_eq!(pair[1], format!("cancelled {id}"));
            announced.push(id);
        }
        assert!(handed_over.iter().all(|id| announced.contains(id)), "{seen:?}");
        k.wait(&doc.call("close", None, vec![]));
    }

    // ts: packages/engine/main/test/signing-events.test.ts:16
    #[test]
    fn a_signing_is_announced_in_its_turn_behind_reads() {
        for reads in [0, 1, 2, 8] {
            let (k, engine) = kernel();
            let doc = signing_doc(&k, &engine, false);
            let seen = heard(&doc);
            let read = || (0..reads).for_each(|_| drop(doc.call("pages.list", None, vec![])));
            let answered = || {
                let (call, log) = (prepare(&doc), seen.clone());
                call.clone().on_settle(move |prepared| {
                    let id = prepared.as_ref().unwrap()["signingId"].as_str().unwrap().to_owned();
                    log.borrow_mut().push(format!("answered {id}"));
                });
                call
            };
            read();
            let title = doc.call("metadata.update", None, vec![json!({ "title": "Signed" })]);
            let first = k.wait(&answered())["signingId"].clone();
            k.wait(&title);
            read();
            let ended = cancel(&doc, &first);
            let second = k.wait(&answered())["signingId"].clone();
            k.wait(&ended);
            let (first, second_id) = (first.as_str().unwrap(), second.as_str().unwrap());
            assert_eq!(
                *seen.borrow(),
                [
                    "metadata.updated".to_owned(),
                    format!("prepared {first}"),
                    format!("answered {first}"),
                    format!("cancelled {first}"),
                    format!("prepared {second_id}"),
                    format!("answered {second_id}"),
                ],
                "behind {reads} reads"
            );
            k.wait(&cancel(&doc, &second));
            k.wait(&doc.call("close", None, vec![]));
        }
    }

    // ts: packages/engine/main/test/signing-events.test.ts:56
    #[test]
    fn a_document_closed_after_prepare_has_no_more_signing_events_to_deliver() {
        let (k, engine) = kernel();
        let doc = signing_doc(&k, &engine, false);
        let seen = heard(&doc);
        let pending = prepare(&doc);
        k.wait(&doc.call("close", None, vec![]));
        seen.borrow_mut().push("closed".into());
        let prepared = k.wait(&pending);
        k.idle();
        let id = prepared["signingId"].as_str().unwrap();
        assert_eq!(*seen.borrow(), [format!("prepared {id}"), "closed".to_owned()]);
    }

    #[test]
    fn an_abort_right_after_the_answer_of_a_prepare_changes_nothing() {
        let (k, engine) = kernel();
        let doc = signing_doc(&k, &engine, false);
        let replies = Replies::holding("signatures.prepare");
        let call = prepare(&doc);
        replies.wait(&k);
        replies.deliver();
        call.abort(Some(json!("late")));
        let prepared = k.wait(&call);
        k.idle();
        assert_eq!(replies.answered(), ["signatures.prepare"]);
        assert_eq!(k.wait(&cancel(&doc, &prepared["signingId"]))["status"], "cancelled");
    }

    #[test]
    fn an_open_aborted_after_the_worker_answered_closes_its_document() {
        for stored in [false, true] {
            let (k, engine) = kernel();
            let replies = Replies::holding("open.fatMem");
            let options = if stored {
                json!({ "sync": "server",
                        "syncStorage": register_storage(Store::new().storage()) })
            } else {
                json!({})
            };
            let left = k.open(&engine, hello_world(), options);
            replies.wait(&k);
            left.abort(Some(json!("left")));
            assert!(k.settle(&left).err().expect("aborted").is_abort());
            replies.deliver();
            k.idle();
            assert_eq!(replies.answered(), ["open.fatMem", "close"], "stored: {stored}");
            assert_first_id_is_free(&k);
        }
    }

    // ts: packages/engine/main/test/opening.test.ts:297
    #[test]
    fn opening_again_before_the_worker_answers_the_aborted_open() {
        let (k, engine) = kernel();
        let left = open_plain(&k, &engine);
        left.abort(Some(json!("left")));
        let again = open_plain(&k, &engine);
        assert!(k.settle(&left).err().expect("aborted").is_abort());
        let doc = k.wait(&again);
        let pages = k.wait(&doc.call("pages.list", None, vec![]));
        assert_eq!(pages["pages"].as_array().map(Vec::len), Some(1));
        k.wait(&doc.call("close", None, vec![]));
        assert_first_id_is_free(&k);
    }

    // ts: packages/engine/main/test/opening.test.ts:313
    #[test]
    fn an_open_aborted_around_the_workers_answer_is_aborted_or_hands_its_document_over() {
        let mut outcomes = std::collections::BTreeSet::new();
        for turn in 0..=10u32 {
            let (k, engine) = kernel();
            let left = open_plain(&k, &engine);
            if turn == 10 {
                k.until(|| left.peek().is_some());
            } else if turn > 0 {
                std::thread::sleep(Duration::from_micros(300) * turn);
                k.run();
            }
            left.abort(Some(json!("left")));
            match k.settle(&left) {
                Ok(doc) => {
                    k.wait(&doc.call("close", None, vec![]));
                    outcomes.insert("handed over");
                }
                Err(error) => {
                    assert!(error.is_abort(), "{error:?}");
                    k.idle();
                    outcomes.insert("aborted");
                }
            }
            assert_first_id_is_free(&k);
        }
        assert_eq!(outcomes.into_iter().collect::<Vec<_>>(), ["aborted", "handed over"]);
    }

    // ts: packages/engine/main/test/opening.test.ts:341
    #[test]
    fn an_open_refused_once_the_file_is_read_leaves_its_id_free() {
        let k = Kernel::new();
        let scope = Some(vec!["doc.open".into(), "annotations:delete:self".into()]);
        let engine = k.engine(Value::Null, scope);
        let refused = k.settle(&open_plain(&k, &engine)).err().expect("refused");
        assert_eq!(code(&refused), "InvalidArg");
        assert_eq!(
            refused.message,
            "scope \"annotations:delete:self\" requires an identity (userId and/or groups)"
        );
        k.idle();
        assert_first_id_is_free(&k);
    }

    // ts: packages/engine/main/test/worker-queue.test.ts:222
    #[test]
    fn closes_a_document_whose_answer_could_not_be_taken() {
        let (k, engine) = kernel();
        let replies = Replies::holding("open.fatMem");
        let refused = open_plain(&k, &engine);
        replies.wait(&k);
        replies.deliver_with(|envelope| {
            envelope["result"]["objectNumbers"] = json!({ "start": "x" });
        });
        assert_eq!(code(&k.settle(&refused).err().expect("refused")), "WireFormat");
        k.idle();
        assert_eq!(replies.answered(), ["open.fatMem", "close"]);
        assert_first_id_is_free(&k);
    }
}

/// Cancelled at any moment, a two-phase signing leaves no signing pending
/// that nobody has the id of.
// ts: packages/plugin/signature/test/signature.test.ts:916
#[test]
fn a_cancelled_two_phase_signing_leaves_the_document_editable() {
    use epdf_plugin_signature::ffi::SignaturePrepareInput;
    let host = signature_host();
    let (s, field) = unsigned_field(&host);
    for turn in 0..12u64 {
        let input = SignaturePrepareInput {
            field: Some(field.clone()),
            mark: None,
            signer: None,
            certify: None,
            lock: None,
            sub_filter: None,
            digest: None,
            timestamp_authority: None,
            contents_size_bytes: None,
        };
        let cancel = CancelToken::new();
        let (signing, token) = (s.clone(), cancel.clone());
        let pending = std::thread::spawn(move || block_on(signing.prepare_signature(input, token)));
        std::thread::sleep(Duration::from_micros(500 * turn));
        cancel.cancel();
        match pending.join().unwrap() {
            Ok(_) => {
                block_on(s.cancel_pending(CancelToken::new())).unwrap();
            }
            Err(error) => {
                assert_eq!(kernel_code(&error), Some("operation-cancelled"), "{error:?}")
            }
        }
        // Refused with `SigningPending` while a signing is pending.
        let mark = sign_input(field.clone()).mark.unwrap();
        block_on(s.fill_field(field.clone(), mark, CancelToken::new())).unwrap();
        assert!(block_on(s.pending()).unwrap().is_none());
    }
}

/// A stamp tool with no picker of the app's lets the click through, before one is set and after it
/// is taken away: this host has no file dialog of its own.
#[test]
fn a_tool_that_needs_a_file_declines_the_click_without_a_picker() {
    use epdf_ffi::Point;
    use epdf_plugin_annotation::ffi::{
        AnnotationFilePicker, AnnotationFilePromptRequest, AnnotationPickedFile,
    };
    struct Cancels;
    impl AnnotationFilePicker for Cancels {
        // What `#[async_trait]` makes of `async fn pick`.
        fn pick<'a, 'b>(
            &'a self,
            _: AnnotationFilePromptRequest,
        ) -> std::pin::Pin<Box<dyn Future<Output = Option<AnnotationPickedFile>> + Send + 'b>>
        where
            'a: 'b,
            Self: 'b,
        {
            Box::pin(async { None })
        }
    }
    let host = ViewerHost::new(
        ViewerConfig { interaction: true, annotation: Some("{}".into()), ..Default::default() },
        Arc::new(common::NullDelegate),
    )
    .unwrap();
    block_on(host.start()).unwrap();
    let doc = block_on(
        host.open_document(test_support::fixture(test_support::COLORS), common::options()),
    )
    .unwrap();
    let page = block_on(host.pages(doc.id.clone())).unwrap()[0].page;
    let interaction = block_on(host.interaction(doc.id.clone())).unwrap();
    block_on(interaction.activate_tool("stamp".into())).unwrap();
    let annotations = block_on(host.annotation(doc.id.clone())).unwrap();
    let click = || {
        let at = Point { x: 20.0, y: 20.0 };
        block_on(annotations.drafts().request_stamp_at(page, at, None)).unwrap()
    };

    assert!(!click());
    block_on(annotations.set_file_picker(Some(Arc::new(Cancels)))).unwrap();
    assert!(click());
    block_on(annotations.set_file_picker(None)).unwrap();
    assert!(!click());
}
