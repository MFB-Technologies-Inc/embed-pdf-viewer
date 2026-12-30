//! What the viewer asks the app to do outside it, through `ViewerHost::set_platform`: who gets a
//! link, a save, a pick and a message, what each way of answering does, and what the viewer keeps
//! once a call ended, however it ended.

use std::sync::{Arc, Mutex, OnceLock, Weak, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use epdf_ffi::{CancelToken, HostError, HostFailure, PageLinkTarget, PageRef, Point, ViewerError};
use epdf_plugin_actions::ffi::ports::{
    ActionAlertOptions, ActionUiHandler, ActionUiSupport, ActionUriOptions,
};
use epdf_plugin_actions::ffi::sandbox::{
    ActionsJavaScriptConfig, ScriptEngine, ScriptEngineFactory, ScriptEvaluation,
};
use epdf_plugin_actions::ffi::{ActionContext, ActionSource, ActionsConfig, PdfActionTree};
use epdf_plugin_actions::{
    ActionNodeStatus, ActionOrigin, ActionTriggerEvent, ActionUiContext, OpenSequence,
};
use epdf_plugin_annotation::ffi::AnnotationHandle;
use epdf_plugin_commands::ffi::CommandExecuteResult;
use epdf_plugin_link::ffi::{LinkActivation, LinkEvent, LinkEventListener, LinkInput};
use epdf_plugin_metadata::ffi::MetadataPatch;
use epdf_plugin_outline::ffi::{OutlineCreateOptions, OutlineItemInput};
use epdf_viewer_host::{
    DocumentEvent, DocumentEventListener, PickFileCompletion, PickFileKind, PickFileRequest,
    SaveFileCompletion, SaveFileContext, SaveFileKind, SaveMode, SaveOutcome,
    StandardCommandCompletion, StandardCommandList, StandardCommandsPlatform, ViewerConfig,
    ViewerDelegate, ViewerFile, ViewerHost, ViewerPlatform, ViewerPlatformSupport,
};
use futures::FutureExt;
use futures::executor::block_on;

mod common;

type OnSave = dyn Fn(ViewerFile, SaveFileContext, Arc<SaveFileCompletion>) -> Result<(), HostError>
    + Send
    + Sync;
type OnPick =
    dyn Fn(PickFileRequest, Arc<PickFileCompletion>) -> Result<(), HostError> + Send + Sync;

/// A message shown: its text, its title and its document.
type Shown = (String, Option<String>, Option<String>);

/// An app: it does what it `supports`, and notes what it was asked.
struct App {
    supports: Result<ViewerPlatformSupport, HostError>,
    opened: Mutex<Vec<(String, Option<String>)>>,
    alerts: Mutex<Vec<Shown>>,
    /// What `open_uri` and `alert` throw.
    throws: Option<&'static str>,
    on_save: Box<OnSave>,
    on_pick: Box<OnPick>,
}

impl Default for App {
    fn default() -> Self {
        App {
            supports: Ok(ViewerPlatformSupport::default()),
            opened: Mutex::default(),
            alerts: Mutex::default(),
            throws: None,
            on_save: Box::new(|_, _, _| panic!("asked to save")),
            on_pick: Box::new(|_, _| panic!("asked for a file")),
        }
    }
}

impl App {
    fn saves(
        on_save: impl Fn(ViewerFile, SaveFileContext, Arc<SaveFileCompletion>) -> Result<(), HostError>
        + Send
        + Sync
        + 'static,
    ) -> Arc<Self> {
        Arc::new(App {
            supports: Ok(ViewerPlatformSupport { save_file: true, ..Default::default() }),
            on_save: Box::new(on_save),
            ..Default::default()
        })
    }
    fn picks(
        on_pick: impl Fn(PickFileRequest, Arc<PickFileCompletion>) -> Result<(), HostError>
        + Send
        + Sync
        + 'static,
    ) -> Arc<Self> {
        Arc::new(App {
            supports: Ok(ViewerPlatformSupport { pick_file: true, ..Default::default() }),
            on_pick: Box::new(on_pick),
            ..Default::default()
        })
    }
    fn opens() -> Arc<Self> {
        Arc::new(App {
            supports: Ok(ViewerPlatformSupport { open_uri: true, ..Default::default() }),
            ..Default::default()
        })
    }
    fn returned(&self) -> Result<(), HostError> {
        self.throws.map_or(Ok(()), |detail| Err(thrown(detail)))
    }
}

impl ViewerPlatform for App {
    fn support(&self) -> Result<ViewerPlatformSupport, HostError> {
        match &self.supports {
            Ok(support) => Ok(*support),
            Err(HostError::Failed { detail }) => Err(thrown(detail)),
        }
    }
    fn open_uri(&self, address: String, document_id: Option<String>) -> Result<(), HostError> {
        self.opened.lock().unwrap().push((address, document_id));
        self.returned()
    }
    fn save_file(
        &self,
        file: ViewerFile,
        context: SaveFileContext,
        completion: Arc<SaveFileCompletion>,
    ) -> Result<(), HostError> {
        (self.on_save)(file, context, completion)
    }
    fn pick_file(
        &self,
        request: PickFileRequest,
        completion: Arc<PickFileCompletion>,
    ) -> Result<(), HostError> {
        (self.on_pick)(request, completion)
    }
    fn alert(
        &self,
        message: String,
        title: Option<String>,
        document_id: Option<String>,
    ) -> Result<(), HostError> {
        self.alerts.lock().unwrap().push((message, title, document_id));
        self.returned()
    }
}

/// An app's old handler for the commands.
#[derive(Default)]
struct OldHandler {
    saved: Mutex<Vec<(Vec<u8>, String, String)>>,
    copied: Mutex<u32>,
    /// What every member throws.
    throws: Mutex<Option<&'static str>>,
}

impl OldHandler {
    fn returned(&self) -> Result<(), HostError> {
        self.throws.lock().unwrap().map_or(Ok(()), |detail| Err(thrown(detail)))
    }
}

impl StandardCommandsPlatform for OldHandler {
    fn save_file(
        &self,
        bytes: Vec<u8>,
        file_name: String,
        content_type: String,
    ) -> Result<(), HostError> {
        self.returned()?;
        self.saved.lock().unwrap().push((bytes, file_name, content_type));
        Ok(())
    }
    fn copy_text(
        &self,
        _: String,
        completion: Arc<StandardCommandCompletion>,
    ) -> Result<(), HostError> {
        self.returned()?;
        completion.finish();
        Ok(())
    }
    fn copy_image(
        &self,
        _: Vec<u8>,
        completion: Arc<StandardCommandCompletion>,
    ) -> Result<(), HostError> {
        self.returned()?;
        *self.copied.lock().unwrap() += 1;
        completion.finish();
        Ok(())
    }
}

/// A delegate that keeps what the viewer reports.
#[derive(Default)]
struct Reports(Mutex<Vec<String>>);

impl ViewerDelegate for Reports {
    fn state_changed(&self, _: u64) {}
    fn report(&self, error: ViewerError) {
        self.0.lock().unwrap().push(format!("{error:?}"));
    }
}

fn thrown(detail: &str) -> HostError {
    HostError::Failed { detail: detail.into() }
}

fn failure(code: Option<&str>) -> HostFailure {
    HostFailure {
        name: "IOException".into(),
        code: code.map(Into::into),
        detail: "the disk is full".into(),
    }
}

fn code_of(error: &ViewerError) -> &str {
    match error {
        ViewerError::Kernel { code: Some(code), .. } => code,
        other => panic!("{other:?}"),
    }
}

/// Wait for what another thread does.
fn until(what: &str, done: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !done() {
        assert!(Instant::now() < deadline, "{what} never happened");
        thread::sleep(Duration::from_millis(2));
    }
}

fn actions_config(javascript: Option<ActionsJavaScriptConfig>) -> ActionsConfig {
    ActionsConfig {
        policy: None,
        triggers: None,
        open_sequence: Some(OpenSequence::Off),
        javascript,
        utc_offset_minutes: None,
    }
}

/// Every plugin the tests ask, without actions, whose place a plain link takes then.
fn config() -> ViewerConfig {
    ViewerConfig {
        metadata: true,
        interaction: true,
        annotation: Some(String::new()),
        link: true,
        outline: true,
        commands: true,
        standard_commands: Some(vec![StandardCommandList::Document]),
        ..Default::default()
    }
}

struct Rig {
    host: Arc<ViewerHost>,
    doc: String,
    page: PageRef,
    reports: Arc<Reports>,
}

/// `features.pdf`, open. Its first page has a link to a website at (100, 145).
fn rig(config: ViewerConfig) -> Rig {
    let reports = Arc::new(Reports::default());
    let host = ViewerHost::new(config, reports.clone()).unwrap();
    block_on(host.start()).unwrap();
    let bytes = test_support::fixture(test_support::FEATURES);
    let doc = block_on(host.open_document(bytes, common::options())).unwrap().id;
    let page = block_on(host.pages(doc.clone())).unwrap()[0].page;
    let rig = Rig { host, doc, page, reports };
    // Links and stamps are read from the annotations.
    block_on(rig.annotations().refresh(CancelToken::new())).unwrap();
    rig
}

impl Rig {
    fn set(&self, platform: &Arc<App>) {
        self.host.set_platform(Some(platform.clone())).unwrap();
    }
    fn change(&self, title: &str) {
        let metadata = block_on(self.host.metadata(self.doc.clone())).unwrap();
        let patch = MetadataPatch { title: Some(title.into()), ..Default::default() };
        block_on(metadata.update(patch, CancelToken::new())).unwrap();
        assert!(self.unsaved());
    }
    fn unsaved(&self) -> bool {
        block_on(self.host.has_unsaved_changes(self.doc.clone())).unwrap()
    }
    fn held(&self) -> usize {
        block_on(self.host.host_table_entries()).unwrap()
    }
    fn save(&self) -> Result<SaveOutcome, ViewerError> {
        let mode = SaveMode::Incremental;
        block_on(self.host.save_document(self.doc.clone(), mode, CancelToken::new()))
    }
    /// A save that runs on a thread of its own, and where its answer comes.
    fn saving(&self) -> mpsc::Receiver<Result<SaveOutcome, ViewerError>> {
        let (answer, answered) = mpsc::channel();
        let (host, doc) = (self.host.clone(), self.doc.clone());
        thread::spawn(move || {
            let mode = SaveMode::Incremental;
            let _ = answer.send(block_on(host.save_document(doc, mode, CancelToken::new())));
        });
        answered
    }
    fn command(&self, id: &str) -> Result<CommandExecuteResult, ViewerError> {
        let commands = block_on(self.host.commands()).unwrap();
        block_on(commands.execute(id.into(), Some(self.doc.clone()), None))
    }
    fn follow_link(&self) -> LinkActivation {
        let link = block_on(self.host.link(self.doc.clone())).unwrap();
        block_on(link.ensure_loaded(self.page)).unwrap();
        block_on(link.activate_at(self.page, Point { x: 100.0, y: 145.0 })).unwrap().unwrap()
    }
    fn annotations(&self) -> Arc<AnnotationHandle> {
        block_on(self.host.annotation(self.doc.clone())).unwrap()
    }
    /// Click with the stamp tool; whether it took the click.
    fn stamp(&self) -> bool {
        let interaction = block_on(self.host.interaction(self.doc.clone())).unwrap();
        block_on(interaction.activate_tool("stamp".into())).unwrap();
        let at = Point { x: 40.0, y: 60.0 };
        block_on(self.annotations().drafts().request_stamp_at(self.page, at, None)).unwrap()
    }
    fn stamps(&self) -> usize {
        let list = block_on(self.annotations().list(None)).unwrap();
        list.iter().filter(|annotation| annotation.subtype == "stamp").count()
    }
}

const TARGET: &str = "https://example.invalid/target";

fn recv<T>(from: &mpsc::Receiver<T>) -> T {
    from.recv_timeout(Duration::from_secs(10)).expect("it comes")
}

/// A channel whose sending half a foreign callback can hold.
fn channel<T: Send + 'static>() -> (Arc<Mutex<mpsc::Sender<T>>>, mpsc::Receiver<T>) {
    let (sender, receiver) = mpsc::channel();
    (Arc::new(Mutex::new(sender)), receiver)
}

// ── saving ────────────────────────────────────────────────────────────────────

#[test]
fn a_document_is_saved_once_the_app_says_so() {
    let rig = rig(config());
    let (asked, asks) = channel();
    rig.set(&App::saves(move |file, context, completion| {
        asked.lock().unwrap().send((file, context, completion)).unwrap();
        Ok(())
    }));
    rig.change("One");
    let answered = rig.saving();
    let (file, context, completion) = recv(&asks);
    assert!(file.bytes.starts_with(b"%PDF"));
    assert_eq!(
        (file.name.as_str(), file.content_type.as_str()),
        ("document.pdf", "application/pdf")
    );
    assert_eq!(context.document_id.as_deref(), Some(rig.doc.as_str()));
    assert_eq!(context.kind, SaveFileKind::Document);
    // The app has the file, and the viewer holds nothing of it. Nothing is saved yet.
    assert_eq!(rig.held(), 0);
    assert!(rig.unsaved());
    assert!(answered.try_recv().is_err());
    thread::spawn(move || completion.saved()).join().unwrap();
    assert_eq!(recv(&answered).unwrap(), SaveOutcome::Saved);
    assert!(!rig.unsaved());
}

/// What each way to end a save without storing the file comes to. The document keeps its
/// changes, nothing keeps the bytes, and the next save runs.
#[test]
fn a_save_that_stored_nothing_leaves_the_document_unsaved_and_the_next_save_runs() {
    type Ends = fn(Arc<SaveFileCompletion>) -> Result<(), HostError>;
    let cases: [(&str, Ends, Result<SaveOutcome, &str>); 6] = [
        (
            "cancelled",
            |c| {
                c.cancelled();
                Ok(())
            },
            Ok(SaveOutcome::Cancelled),
        ),
        (
            "failed as cancelled",
            |c| {
                c.fail_with(failure(Some("operation-cancelled")));
                Ok(())
            },
            Ok(SaveOutcome::Cancelled),
        ),
        (
            "failed",
            |c| {
                c.fail_with(failure(None));
                Ok(())
            },
            Err("operation-failed"),
        ),
        (
            "failed with a code",
            |c| {
                c.fail_with(failure(Some("permission-denied")));
                Ok(())
            },
            Err("permission-denied"),
        ),
        ("threw", |_| Err(thrown("the disk is full")), Err("operation-failed")),
        ("dropped", |_| Ok(()), Err("operation-failed")),
    ];
    let rig = rig(config());
    rig.change("One");
    for (what, ends, expected) in cases {
        rig.set(&App::saves(move |_, _, completion| ends(completion)));
        let outcome = rig.save();
        match (&outcome, expected) {
            (Ok(outcome), Ok(expected)) => assert_eq!(*outcome, expected, "{what}"),
            (Err(error), Err(expected)) => assert_eq!(code_of(error), expected, "{what}"),
            _ => panic!("{what}: {outcome:?}"),
        }
        if ["failed", "threw"].contains(&what) {
            assert!(format!("{outcome:?}").contains("the disk is full"), "{outcome:?}");
        }
        assert!(rig.unsaved(), "{what}");
        assert_eq!(rig.held(), 0, "{what}");
    }
    rig.set(&App::saves(|_, _, completion| {
        completion.saved();
        Ok(())
    }));
    assert_eq!(rig.save().unwrap(), SaveOutcome::Saved);
    assert!(!rig.unsaved());
}

#[test]
fn a_save_callback_that_throws_leaves_the_document_unsaved_and_the_next_save_runs() {
    let rig = rig(config());
    let first = Mutex::new(true);
    rig.set(&App::saves(move |_, _, completion| {
        if std::mem::take(&mut *first.lock().unwrap()) {
            return Err(thrown("no such folder"));
        }
        completion.saved();
        Ok(())
    }));
    rig.change("One");
    // Both at once: the second waits for the first, and runs once that failed.
    let (first, second) = (rig.saving(), rig.saving());
    let mut answers = [recv(&first), recv(&second)];
    answers.sort_by_key(|answer| answer.is_ok());
    assert!(format!("{:?}", answers[0]).contains("no such folder"), "{answers:?}");
    assert_eq!(*answers[1].as_ref().unwrap(), SaveOutcome::Saved);
    assert!(!rig.unsaved());
}

/// The first answer counts, whichever way the callback ends after it.
#[test]
fn a_second_answer_to_a_save_does_nothing() {
    let rig = rig(config());
    rig.change("One");
    rig.set(&App::saves(|_, _, completion| {
        completion.cancelled();
        completion.saved();
        completion.fail_with(failure(None));
        Ok(())
    }));
    assert_eq!(rig.save().unwrap(), SaveOutcome::Cancelled);
    assert!(rig.unsaved());
    rig.set(&App::saves(|_, _, completion| {
        completion.saved();
        completion.cancelled();
        Err(thrown("too late"))
    }));
    assert_eq!(rig.save().unwrap(), SaveOutcome::Saved);
    assert!(!rig.unsaved());
}

/// A callback that calls the viewer back, and waits for its answers, holds nothing up.
#[test]
fn a_save_callback_can_read_the_document() {
    let rig = rig(config());
    let viewer = Arc::new(OnceLock::<(Weak<ViewerHost>, String)>::new());
    viewer.set((Arc::downgrade(&rig.host), rig.doc.clone())).unwrap();
    let (read, reads) = channel();
    let app = App::saves(move |_, _, completion| {
        let (host, doc) = viewer.get().unwrap();
        let host = host.upgrade().unwrap();
        let pages = block_on(host.pages(doc.clone())).unwrap().len();
        let bytes =
            block_on(host.save(doc.clone(), SaveMode::Incremental, CancelToken::new())).unwrap();
        read.lock().unwrap().send((pages, bytes)).unwrap();
        completion.saved();
        Ok(())
    });
    rig.set(&app);
    rig.change("One");
    let answered = rig.saving();
    let (pages, bytes) = recv(&reads);
    assert!(pages > 0 && bytes.starts_with(b"%PDF"));
    assert_eq!(recv(&answered).unwrap(), SaveOutcome::Saved);
    assert!(!rig.unsaved());
}

/// The app that has the file ends the save, whatever platform the viewer has by then.
#[test]
fn a_platform_replaced_or_removed_during_a_save_still_ends_it() {
    let rig = rig(config());
    for next in [true, false] {
        let (asked, asks) = channel();
        rig.set(&App::saves(move |_, _, completion| {
            asked.lock().unwrap().send(completion).unwrap();
            Ok(())
        }));
        rig.change(if next { "One" } else { "Two" });
        let answered = rig.saving();
        let completion = recv(&asks);
        if next {
            rig.set(&App::saves(|_, _, completion| {
                completion.cancelled();
                Ok(())
            }));
        } else {
            rig.host.set_platform(None).unwrap();
        }
        assert!(rig.unsaved());
        assert!(answered.try_recv().is_err());
        completion.saved();
        assert_eq!(recv(&answered).unwrap(), SaveOutcome::Saved);
        assert!(!rig.unsaved());
        // The next save is the new platform's, or nobody's.
        match rig.save() {
            Ok(outcome) => assert!(next && outcome == SaveOutcome::Cancelled),
            Err(error) => assert!(!next && code_of(&error) == "unsupported", "{error:?}"),
        }
    }
}

#[test]
fn a_save_is_cancelled_until_the_app_has_the_file() {
    let rig = rig(config());
    let (asked, asks) = channel();
    rig.set(&App::saves(move |_, _, completion| {
        asked.lock().unwrap().send(completion).unwrap();
        Ok(())
    }));
    rig.change("One");
    let save = |cancel: &Arc<CancelToken>| {
        rig.host.save_document(rig.doc.clone(), SaveMode::Incremental, cancel.clone())
    };
    let early = CancelToken::new();
    early.cancel();
    assert_eq!(code_of(&block_on(save(&early)).unwrap_err()), "operation-cancelled");
    assert!(asks.try_recv().is_err());
    let late = CancelToken::new();
    let outcome = thread::scope(|scope| {
        let saving = scope.spawn(|| block_on(save(&late)));
        let completion = recv(&asks);
        late.cancel();
        assert!(rig.unsaved());
        completion.saved();
        saving.join().unwrap()
    });
    assert_eq!(outcome.unwrap(), SaveOutcome::Saved);
    assert!(!rig.unsaved());
}

/// What the wait for an answer outlasts: cancelling the save, another platform, none, and the
/// document closed. A save that waits can be cancelled, and closing cancels it. The bytes can
/// still be had. Letting go of the completion ends the wait. A
/// document opened again has an id of its own, and nothing to wait for.
#[test]
fn only_an_answer_lets_the_next_save_of_a_document_run() {
    let rig = rig(config());
    let (asked, asks) = channel();
    let keeps = App::saves(move |_, _, completion| {
        asked.lock().unwrap().send(completion).unwrap();
        Ok(())
    });
    rig.set(&keeps);
    rig.change("One");
    let save = |doc: &str, cancel: &Arc<CancelToken>| {
        let (answer, answered) = mpsc::channel();
        let (host, doc, cancel) = (rig.host.clone(), doc.to_owned(), cancel.clone());
        thread::spawn(move || {
            let _ = answer.send(block_on(host.save_document(doc, SaveMode::Incremental, cancel)));
        });
        answered
    };
    let cancels = [CancelToken::new(), CancelToken::new()];
    let first = save(&rig.doc, &cancels[0]);
    let kept = recv(&asks);
    let second = save(&rig.doc, &cancels[1]);
    for cancel in &cancels {
        cancel.cancel();
    }
    assert_eq!(code_of(&recv(&second).unwrap_err()), "operation-cancelled");
    // Polled here, so that it is on its way before the document closes.
    let mode = SaveMode::Incremental;
    let mut waits = Box::pin(rig.host.save_document(rig.doc.clone(), mode, CancelToken::new()));
    assert!((&mut waits).now_or_never().is_none());
    rig.set(&keeps);
    rig.host.set_platform(None).unwrap();
    rig.set(&keeps);
    let bytes = rig.host.save(rig.doc.clone(), SaveMode::Incremental, CancelToken::new());
    assert!(block_on(bytes).unwrap().starts_with(b"%PDF"));
    assert!(rig.unsaved());
    block_on(rig.host.close_document(rig.doc.clone())).unwrap();
    assert_eq!(code_of(&block_on(waits).unwrap_err()), "operation-cancelled");
    let bytes = test_support::fixture(test_support::FEATURES);
    let again = block_on(rig.host.open_document(bytes, common::options())).unwrap().id;
    assert_ne!(again, rig.doc);
    let third = save(&again, &CancelToken::new());
    recv(&asks).saved();
    assert_eq!(recv(&third).unwrap(), SaveOutcome::Saved);
    assert!(first.try_recv().is_err());
    drop(kept);
    assert_eq!(code_of(&recv(&first).unwrap_err()), "operation-failed");
}

/// Closing the document while the app has its file takes the file from nobody.
#[test]
fn a_document_closed_during_a_save_is_still_saved() {
    let rig = rig(config());
    let (asked, asks) = channel();
    rig.set(&App::saves(move |_, _, completion| {
        asked.lock().unwrap().send(completion).unwrap();
        Ok(())
    }));
    rig.change("One");
    let answered = rig.saving();
    let completion = recv(&asks);
    block_on(rig.host.close_document(rig.doc.clone())).unwrap();
    assert!(answered.try_recv().is_err());
    completion.saved();
    assert_eq!(recv(&answered).unwrap(), SaveOutcome::Saved);
    assert_eq!(rig.held(), 0);
}

/// A platform can be there before the viewer starts, and one set twice asks once per link.
#[test]
fn a_platform_set_before_the_start_is_there_for_the_first_document() {
    let host = ViewerHost::new(config(), Arc::new(common::NullDelegate)).unwrap();
    let app = App::opens();
    host.set_platform(Some(app.clone())).unwrap();
    host.set_platform(Some(app.clone())).unwrap();
    block_on(host.start()).unwrap();
    let bytes = test_support::fixture(test_support::FEATURES);
    let doc = block_on(host.open_document(bytes, common::options())).unwrap().id;
    let link = block_on(host.link(doc)).unwrap();
    let target = LinkInput::Target { target_json: r#"{"kind":"uri","uri":"www.a.test"}"#.into() };
    let opened = block_on(link.activate(target)).unwrap();
    assert_eq!(opened, LinkActivation::OpenedUri { address: "www.a.test".into() });
    until("the address", || !app.opened.lock().unwrap().is_empty());
    host.shutdown();
    assert_eq!(app.opened.lock().unwrap().len(), 1);
}

/// The viewer goes away while the app still has a file: the call ends, and the answer that comes
/// after it finds nobody.
#[test]
fn a_viewer_shut_down_during_a_save_answers_closed() {
    let rig = rig(config());
    let (asked, asks) = channel();
    rig.set(&App::saves(move |_, _, completion| {
        asked.lock().unwrap().send(completion).unwrap();
        Ok(())
    }));
    let answered = rig.saving();
    let completion = recv(&asks);
    rig.host.shutdown();
    assert!(matches!(recv(&answered), Err(ViewerError::Closed)));
    completion.saved();
}

/// Nobody saves files: the refusal comes before a file is made, says what to set on the viewer,
/// and the changes stay unsaved.
#[test]
fn a_save_that_nobody_does_says_what_to_set_and_leaves_the_document_unsaved() {
    let rig = rig(config());
    rig.change("One");
    // One that does everything else is nobody here either.
    let other = ViewerPlatformSupport {
        open_uri: true,
        pick_file: true,
        alert: true,
        ..Default::default()
    };
    for platform in [None, Some(App { supports: Ok(other), ..Default::default() })] {
        rig.host
            .set_platform(platform.map(|app| Arc::new(app) as Arc<dyn ViewerPlatform>))
            .unwrap();
        for error in [rig.save().unwrap_err(), rig.command("document:download").unwrap_err()] {
            assert_eq!(code_of(&error), "unsupported");
            let text = format!("{error:?}");
            assert!(text.contains("viewer platform") && !text.contains("createKernel"), "{text}");
        }
        assert!(rig.unsaved());
        assert_eq!(rig.held(), 0);
    }
}

/// An app that set only the handler for the commands: it gets every save, and one it returns from
/// counts as saved.
#[test]
fn an_app_with_only_the_commands_platform_saves_as_it_did() {
    let rig = rig(config());
    let old = Arc::new(OldHandler::default());
    rig.host.set_commands_platform(Some(old.clone()), true);
    rig.change("One");
    assert_eq!(rig.command("document:download").unwrap(), CommandExecuteResult::Executed);
    assert!(!rig.unsaved());
    rig.change("Two");
    assert_eq!(rig.save().unwrap(), SaveOutcome::Saved);
    assert!(!rig.unsaved());
    let saved = old.saved.lock().unwrap();
    assert_eq!(saved.len(), 2);
    for (bytes, name, content_type) in saved.iter() {
        assert!(bytes.starts_with(b"%PDF"));
        assert_eq!((name.as_str(), content_type.as_str()), ("document.pdf", "application/pdf"));
    }
    assert_eq!(rig.held(), 0);
}

/// With both, a command goes to the handler made for commands, and `save_document` to the
/// platform. A handler that is there for the clipboard alone says so, and the platform gets both.
#[test]
fn the_commands_platform_goes_first_for_commands_unless_it_saves_no_files() {
    let rig = rig(ViewerConfig {
        render: Some(Default::default()),
        standard_commands: Some(vec![StandardCommandList::Document, StandardCommandList::Render]),
        ..config()
    });
    let old = Arc::new(OldHandler::default());
    let kinds = Arc::new(Mutex::new(Vec::new()));
    let seen = kinds.clone();
    rig.set(&App::saves(move |file, context, completion| {
        assert!(context.document_id.is_some());
        seen.lock().unwrap().push((context.kind, file.content_type));
        completion.saved();
        Ok(())
    }));
    snapshot(&rig);
    let run = |id| assert_eq!(rig.command(id).unwrap(), CommandExecuteResult::Executed, "{id}");
    let saved_by_old = || old.saved.lock().unwrap().len();

    rig.host.set_commands_platform(Some(old.clone()), true);
    run("document:download");
    run("snapshot:save");
    assert_eq!((saved_by_old(), kinds.lock().unwrap().len()), (2, 0));
    rig.save().unwrap();
    assert_eq!((saved_by_old(), kinds.lock().unwrap().len()), (2, 1));

    rig.host.set_commands_platform(Some(old.clone()), false);
    kinds.lock().unwrap().clear();
    run("document:download");
    run("snapshot:save");
    run("snapshot:copy");
    assert_eq!((saved_by_old(), *old.copied.lock().unwrap()), (2, 1));
    let expected =
        [(SaveFileKind::Document, "application/pdf"), (SaveFileKind::Snapshot, "image/png")]
            .map(|(kind, content_type)| (kind, content_type.to_owned()));
    assert_eq!(*kinds.lock().unwrap(), expected);

    // Nobody saves files then, once the platform is gone.
    rig.host.set_platform(None).unwrap();
    for error in [rig.save().unwrap_err(), rig.command("document:download").unwrap_err()] {
        assert_eq!(code_of(&error), "unsupported");
    }
    assert_eq!(saved_by_old(), 2);
}

/// What the old handler throws is what the command and the save fail with. The document stays
/// unsaved, nothing keeps the bytes, and the viewer goes on.
#[test]
fn a_commands_platform_that_throws_fails_the_command_and_saves_nothing() {
    let rig = rig(ViewerConfig {
        render: Some(Default::default()),
        selection: true,
        standard_commands: Some(vec![
            StandardCommandList::Document,
            StandardCommandList::Render,
            StandardCommandList::Selection,
        ]),
        ..config()
    });
    let old = Arc::new(OldHandler::default());
    rig.host.set_commands_platform(Some(old.clone()), true);
    let selection = block_on(rig.host.selection(rig.doc.clone())).unwrap();
    block_on(selection.select_all()).unwrap();
    snapshot(&rig);
    rig.change("One");
    let held = rig.held();
    *old.throws.lock().unwrap() = Some("the disk is full");
    let refused = [
        ("save_document", rig.save().map(|_| ())),
        ("document:download", rig.command("document:download").map(|_| ())),
        ("snapshot:save", rig.command("snapshot:save").map(|_| ())),
        ("snapshot:copy", rig.command("snapshot:copy").map(|_| ())),
        ("selection:copy", rig.command("selection:copy").map(|_| ())),
    ];
    for (what, refused) in refused {
        let error = refused.expect_err(what);
        assert_eq!(code_of(&error), "operation-failed", "{what}");
        assert!(format!("{error:?}").contains("the disk is full"), "{what}: {error:?}");
    }
    assert!(rig.unsaved());
    assert_eq!(rig.held(), held, "more than the snapshot is held");
    *old.throws.lock().unwrap() = None;
    assert_eq!(rig.save().unwrap(), SaveOutcome::Saved);
    assert!(!rig.unsaved());
}

/// The commands platform is gone once the file is made. The platform is there to save it.
#[test]
fn a_download_whose_commands_platform_went_away_goes_to_the_platform() {
    let rig = rig(config());
    let (asked, asks) = channel();
    rig.set(&App::saves(move |_, context, completion| {
        asked.lock().unwrap().send((context, completion)).unwrap();
        Ok(())
    }));
    let old = Arc::new(OldHandler::default());
    for cancels in [false, true] {
        rig.change(if cancels { "Two" } else { "One" });
        rig.host.set_commands_platform(Some(old.clone()), true);
        let first = rig.saving();
        let (_, answer) = recv(&asks);
        // The download waits for the save before it, and has chosen the commands platform.
        let commands = block_on(rig.host.commands()).unwrap();
        let mut download =
            Box::pin(commands.execute("document:download".into(), Some(rig.doc.clone()), None));
        assert!((&mut download).now_or_never().is_none());
        assert!(rig.unsaved());
        rig.host.set_commands_platform(None, true);
        answer.cancelled();
        assert_eq!(recv(&first).unwrap(), SaveOutcome::Cancelled);
        let downloaded = thread::scope(|scope| {
            let downloading = scope.spawn(move || block_on(download).map(|_| ()));
            let (context, answer) = recv(&asks);
            assert_eq!(context.kind, SaveFileKind::Document);
            assert_eq!(context.document_id.as_deref(), Some(rig.doc.as_str()));
            if cancels {
                answer.cancelled()
            } else {
                answer.saved()
            }
            downloading.join().unwrap()
        });
        downloaded.unwrap();
        assert_eq!((rig.unsaved(), rig.held()), (cancels, 0));
    }
    assert!(old.saved.lock().unwrap().is_empty());
}

/// Take a snapshot of a part of the page.
fn snapshot(rig: &Rig) {
    use epdf_ffi::{Modifiers, PointerPageHit, PointerPhase, PointerSample};
    let interaction = block_on(rig.host.interaction(rig.doc.clone())).unwrap();
    block_on(interaction.activate_tool("snapshot".into())).unwrap();
    for (phase, x) in [(PointerPhase::Down, 20.0), (PointerPhase::Up, 60.0)] {
        let point = Point { x, y: x };
        interaction.dispatch_pointer(PointerSample {
            phase,
            viewport: point,
            page: Some(PointerPageHit {
                page: rig.page,
                point,
                scale: Some(1.0),
                rotation: Some(0.0),
                zoom: None,
            }),
            modifiers: Modifiers::default(),
            click_count: None,
            pointer_type: None,
            gesture: None,
            source: None,
        });
    }
}

// ── links ─────────────────────────────────────────────────────────────────────

/// What an app hears of a document's links.
#[derive(Default)]
struct Activations(Mutex<Vec<LinkActivation>>);

impl LinkEventListener for Activations {
    fn on_event(&self, event: LinkEvent) {
        if let LinkEvent::Activated { event } = event {
            self.0.lock().unwrap().push(event.activation);
        }
    }
    fn on_end(&self) {}
}

fn outline_entry(rig: &Rig, uri: &str) -> LinkActivation {
    let outline = block_on(rig.host.outline(rig.doc.clone())).unwrap();
    block_on(outline.ensure_loaded(CancelToken::new())).unwrap();
    let target = Some(PageLinkTarget::Uri { uri: uri.into() });
    let input = OutlineItemInput { title: Some("Site".into()), target, ..Default::default() };
    let made = outline.create(input, OutlineCreateOptions::default(), CancelToken::new());
    let item = block_on(made).unwrap().item_ref;
    block_on(outline.activate(item)).unwrap()
}

/// A link and an outline entry reach the app once. Neither the answer nor the event says `Uri`,
/// which an app opens itself.
#[test]
fn a_link_and_an_outline_entry_are_opened_exactly_once() {
    // The outline asks the link plugin, and does without it.
    for link in [true, false] {
        let rig = rig(ViewerConfig { link, ..config() });
        let app = App::opens();
        rig.set(&app);
        let here = Some(rig.doc.clone());
        let mut opened = Vec::new();
        let heard = Arc::new(Activations::default());
        if link {
            let handle = block_on(rig.host.link(rig.doc.clone())).unwrap();
            let _subscription = handle.subscribe(heard.clone());
            assert_eq!(rig.follow_link(), LinkActivation::OpenedUri { address: TARGET.into() });
            opened.push((TARGET.to_owned(), here.clone()));
            let asked = LinkInput::Target {
                target_json: r#"{"kind":"uri","uri":"javascript:alert(1)"}"#.into(),
            };
            let refused = block_on(handle.activate(asked)).unwrap();
            assert!(matches!(refused, LinkActivation::Reported { .. }), "{refused:?}");
            assert_eq!(
                heard.0.lock().unwrap()[0],
                LinkActivation::OpenedUri { address: TARGET.into() }
            );
        }
        assert_eq!(
            outline_entry(&rig, "www.a.test"),
            LinkActivation::OpenedUri { address: "www.a.test".into() }
        );
        // As the platform gets it: absolute.
        opened.push(("https://www.a.test".to_owned(), here));
        until("the last address", || app.opened.lock().unwrap().len() >= opened.len());
        rig.host.shutdown();
        assert_eq!(*app.opened.lock().unwrap(), opened, "link plugin: {link}");
        assert!(rig.reports.0.lock().unwrap().is_empty());
    }
}

fn run_action(rig: &Rig, root: serde_json::Value) -> ActionNodeStatus {
    let actions = block_on(rig.host.actions(rig.doc.clone())).unwrap();
    let tree = serde_json::json!({ "root": root, "incomplete": false, "warnings": [] });
    let context = ActionContext {
        origin: ActionOrigin::User,
        source: ActionSource::Api,
        event: ActionTriggerEvent::Activate,
    };
    let tree = PdfActionTree::from_json(tree.to_string()).unwrap();
    block_on(actions.execute(tree, context)).unwrap().nodes[0].status
}

fn uri_action(uri: &str) -> serde_json::Value {
    serde_json::json!({ "type": "uri", "subtype": "URI", "uri": uri, "isMap": false, "next": [] })
}

/// With the actions plugin, a link hands it its action, which opens the address. Every address a
/// document may write is absolute by the time the app gets it, and the others never reach it.
#[test]
fn an_action_opens_an_absolute_address_exactly_once() {
    let rig = rig(ViewerConfig { actions: Some(actions_config(None)), ..config() });
    let app = App::opens();
    rig.set(&app);
    assert_eq!(rig.follow_link(), LinkActivation::Dispatched);
    let written = [
        ("http://a.test/x?q=1", Some("http://a.test/x?q=1")),
        ("mailto:someone@a.test", Some("mailto:someone@a.test")),
        ("tel:+15551234567", Some("tel:+15551234567")),
        ("//a.test/x", Some("https://a.test/x")),
        ("www.a.test", Some("https://www.a.test")),
        ("/path?q=1", None),
        ("a.test/x", None),
        ("page2.html", None),
        ("javascript:alert(1)", None),
        ("file:///etc/passwd", None),
        ("data:text/html,x", None),
    ];
    for (uri, address) in written {
        let expected =
            if address.is_some() { ActionNodeStatus::Executed } else { ActionNodeStatus::Blocked };
        assert_eq!(run_action(&rig, uri_action(uri)), expected, "{uri}");
    }
    let expected: Vec<_> = std::iter::once(TARGET)
        .chain(written.iter().filter_map(|(_, address)| *address))
        .map(|address| (address.to_owned(), Some(rig.doc.clone())))
        .collect();
    until("the last address", || app.opened.lock().unwrap().len() >= expected.len());
    rig.host.shutdown();
    assert_eq!(*app.opened.lock().unwrap(), expected);
}

/// A document's own handler for its actions. It notes what it was asked.
#[derive(Default)]
struct Ui {
    opened: Mutex<Vec<String>>,
    printed: Mutex<u32>,
}

impl ActionUiHandler for Ui {
    fn open_uri(&self, uri: String, _: ActionUriOptions) -> Result<(), HostError> {
        self.opened.lock().unwrap().push(uri);
        Ok(())
    }
    fn print(&self, _: Option<ActionUiContext>) -> Result<(), HostError> {
        *self.printed.lock().unwrap() += 1;
        Ok(())
    }
    fn alert(&self, _: String, _: ActionAlertOptions) -> Result<(), HostError> {
        Ok(())
    }
    fn goto_page(&self, _: f64, _: ActionUiContext) -> Result<(), HostError> {
        Ok(())
    }
}

/// With a handler for the document's actions beside the platform, one of them gets each address:
/// the handler when it opens addresses, and the platform when it doesn't.
#[test]
fn an_action_handler_and_a_platform_open_each_address_once() {
    for handler_opens in [true, false] {
        let rig = rig(ViewerConfig { actions: Some(actions_config(None)), ..config() });
        let (app, ui) = (App::opens(), Arc::new(Ui::default()));
        rig.set(&app);
        let actions = block_on(rig.host.actions(rig.doc.clone())).unwrap();
        let support = ActionUiSupport { alert: true, goto_page: true, open_uri: handler_opens };
        let _ui = block_on(actions.set_ui_adapter(Some(ui.clone()), support)).unwrap();
        assert_eq!(rig.follow_link(), LinkActivation::Dispatched);
        assert_eq!(run_action(&rig, uri_action("www.a.test")), ActionNodeStatus::Executed);
        let print = serde_json::json!({
            "type": "named", "subtype": "Named", "name": "Print", "next": [],
        });
        assert_eq!(run_action(&rig, print), ActionNodeStatus::Executed);
        rig.host.shutdown();
        let by_app: Vec<_> =
            app.opened.lock().unwrap().iter().map(|(address, _)| address.clone()).collect();
        let by_ui = ui.opened.lock().unwrap().clone();
        let both = [TARGET.to_owned(), "https://www.a.test".to_owned()];
        let (gets, idle) = if handler_opens { (by_ui, by_app) } else { (by_app, by_ui) };
        assert_eq!((gets.as_slice(), idle.len()), (both.as_slice(), 0), "handler: {handler_opens}");
        assert_eq!(*ui.printed.lock().unwrap(), 1);
    }
}

/// An app whose `open_uri` returns only once it's told to.
struct Slow {
    opened: Mutex<Vec<String>>,
    goes_on: Mutex<mpsc::Receiver<()>>,
}

impl ViewerPlatform for Slow {
    fn support(&self) -> Result<ViewerPlatformSupport, HostError> {
        Ok(ViewerPlatformSupport { open_uri: true, ..Default::default() })
    }
    fn open_uri(&self, address: String, _: Option<String>) -> Result<(), HostError> {
        self.opened.lock().unwrap().push(address);
        let _ = self.goes_on.lock().unwrap().recv();
        Ok(())
    }
    fn save_file(
        &self,
        _: ViewerFile,
        _: SaveFileContext,
        _: Arc<SaveFileCompletion>,
    ) -> Result<(), HostError> {
        unreachable!()
    }
    fn pick_file(&self, _: PickFileRequest, _: Arc<PickFileCompletion>) -> Result<(), HostError> {
        unreachable!()
    }
    fn alert(&self, _: String, _: Option<String>, _: Option<String>) -> Result<(), HostError> {
        unreachable!()
    }
}

/// What still waits its turn when the platform or the viewer goes away never reaches the app. The
/// viewer says so for each, when it is still there to.
#[test]
fn a_platform_gets_nothing_that_waited_once_it_is_gone() {
    for shuts_down in [false, true] {
        let rig = rig(ViewerConfig { actions: Some(actions_config(None)), ..config() });
        let (go_on, goes_on) = mpsc::channel();
        let app = Arc::new(Slow { opened: Mutex::default(), goes_on: Mutex::new(goes_on) });
        rig.host.set_platform(Some(app.clone())).unwrap();
        for uri in ["https://a.test/1", "https://a.test/2", "https://a.test/3"] {
            assert_eq!(run_action(&rig, uri_action(uri)), ActionNodeStatus::Executed);
        }
        until("the first address", || app.opened.lock().unwrap().len() == 1);
        if shuts_down {
            rig.host.shutdown();
        } else {
            rig.host.set_platform(None).unwrap();
            block_on(rig.host.pages(rig.doc.clone())).unwrap();
        }
        drop(go_on);
        until("the last use of the app", || Arc::strong_count(&app) == 1);
        assert_eq!(*app.opened.lock().unwrap(), ["https://a.test/1"], "shut down: {shuts_down}");
        if !shuts_down {
            until("the reports", || rig.reports.0.lock().unwrap().len() >= 2);
            rig.host.shutdown();
            let reports = rig.reports.0.lock().unwrap();
            assert_eq!(reports.len(), 2, "{reports:?}");
        }
    }
}

/// Without a platform, and with one that opens nothing, an app opens a link itself, and a save
/// goes to the handler it set for commands.
#[test]
fn without_a_platform_links_and_downloads_go_where_they_went_before() {
    let rig = rig(config());
    let old = Arc::new(OldHandler::default());
    rig.host.set_commands_platform(Some(old.clone()), true);
    let everything =
        ViewerPlatformSupport { open_uri: true, save_file: true, pick_file: true, alert: true };
    let gone = Arc::new(App { supports: Ok(everything), ..Default::default() });
    let nothing = Arc::new(App::default());
    for (at, platform) in [None, Some(nothing.clone()), Some(gone.clone())].into_iter().enumerate()
    {
        if let Some(platform) = &platform {
            rig.set(platform);
        }
        if at == 2 {
            rig.host.set_platform(None).unwrap();
        }
        assert_eq!(rig.follow_link(), LinkActivation::Uri { uri: TARGET.into() });
        assert_eq!(
            outline_entry(&rig, "www.a.test"),
            LinkActivation::Uri { uri: "www.a.test".into() }
        );
        rig.change(["One", "Two", "Three"][at]);
        rig.command("document:download").unwrap();
        assert!(!rig.unsaved());
        assert_eq!(old.saved.lock().unwrap().len(), at + 1);
        assert!(!rig.stamp(), "the click goes on");
    }
    assert!(gone.opened.lock().unwrap().is_empty() && nothing.opened.lock().unwrap().is_empty());
    assert!(rig.reports.0.lock().unwrap().is_empty());
}

/// Resetting the viewer's settings is about how it looks. The app's platform stays.
#[test]
fn resetting_the_settings_keeps_the_platform() {
    let rig = rig(config());
    let app = App::opens();
    rig.set(&app);
    block_on(rig.host.reset_viewer_settings()).unwrap();
    assert_eq!(rig.follow_link(), LinkActivation::OpenedUri { address: TARGET.into() });
    rig.host.set_platform(None).unwrap();
    block_on(rig.host.reset_viewer_settings()).unwrap();
    assert_eq!(rig.follow_link(), LinkActivation::Uri { uri: TARGET.into() });
}

// ── what goes wrong in the app ────────────────────────────────────────────────

/// A script engine whose every script says `app.alert('Hello')`.
struct Alerts;

impl ScriptEngine for Alerts {
    fn evaluate(&self, program: String, _: u32) -> ScriptEvaluation {
        if program.contains("typeof globalThis.__acrojsRun") {
            return ScriptEvaluation::Value { json: "\"function\"".into() };
        }
        let mut output = serde_json::json!({
            "event": { "rc": true, "value": null, "change": "", "selStart": 0, "selEnd": 0 },
            "formEffects": [], "annotEffects": [], "uiEffects": [], "diagnostics": [],
        });
        if program.contains("say hello") {
            output["uiEffects"] = serde_json::json!([
                { "type": "alert", "message": "Hello", "icon": 0, "title": "Form" }
            ]);
        }
        ScriptEvaluation::Value { json: output.to_string() }
    }
    fn dispose(&self) {}
}

impl ScriptEngineFactory for Alerts {
    fn create(&self) -> Result<Arc<dyn ScriptEngine>, HostError> {
        Ok(Arc::new(Alerts))
    }
}

fn with_scripts() -> ViewerConfig {
    let javascript = ActionsJavaScriptConfig {
        enabled: true,
        engine: Some(Arc::new(Alerts)),
        budget: None,
        max_script_nodes_per_dispatch: None,
    };
    ViewerConfig { actions: Some(actions_config(Some(javascript))), ..config() }
}

fn say_hello(rig: &Rig) -> ActionNodeStatus {
    run_action(
        rig,
        serde_json::json!({
            "type": "javascript", "subtype": "JavaScript", "script": "say hello", "next": [],
        }),
    )
}

#[test]
fn an_open_uri_or_alert_callback_that_throws_leaves_the_kernel_running() {
    let rig = rig(with_scripts());
    let supports = Ok(ViewerPlatformSupport { open_uri: true, alert: true, ..Default::default() });
    let app = Arc::new(App { supports, throws: Some("no window"), ..Default::default() });
    rig.set(&app);
    for _ in 0..2 {
        assert_eq!(run_action(&rig, uri_action("https://a.test")), ActionNodeStatus::Executed);
        assert_eq!(say_hello(&rig), ActionNodeStatus::Executed);
    }
    until("the last report", || rig.reports.0.lock().unwrap().len() >= 4);
    assert!(!block_on(rig.host.pages(rig.doc.clone())).unwrap().is_empty());
    rig.host.shutdown();
    let mut reports = rig.reports.0.lock().unwrap().clone();
    reports.sort();
    assert_eq!(reports.len(), 4, "{reports:?}");
    for (report, name) in reports.iter().zip(["alert", "alert", "openUri", "openUri"]) {
        assert!(report.contains(&format!("{name} failed")), "{report}");
        assert!(report.contains("operation-failed"), "{report}");
    }
    let hello = ("Hello".to_owned(), Some("Form".to_owned()), Some(rig.doc.clone()));
    assert_eq!(*app.alerts.lock().unwrap(), [hello.clone(), hello]);
}

/// `support` runs on the caller's thread, so what it throws is the caller's, and the platform
/// before it stays.
#[test]
fn a_platform_that_cannot_say_what_it_supports_is_not_set() {
    let rig = rig(config());
    let app = App::opens();
    rig.set(&app);
    let broken = Arc::new(App { supports: Err(thrown("not ready")), ..Default::default() });
    let error = rig.host.set_platform(Some(broken)).unwrap_err();
    assert!(format!("{error:?}").contains("not ready"), "{error:?}");
    assert_eq!(rig.follow_link(), LinkActivation::OpenedUri { address: TARGET.into() });
}

// ── picking a file ────────────────────────────────────────────────────────────

fn png() -> ViewerFile {
    ViewerFile {
        name: "tiny.png".into(),
        content_type: "image/png".into(),
        bytes: test_support::fixture("tooling/engine-conformance/fixtures/tiny.png"),
    }
}

/// The click-then-pick tools ask the platform. The viewer reads the file and lets the bytes go.
#[test]
fn a_picked_file_is_placed_where_the_user_clicked() {
    let rig = rig(config());
    let (asked, asks) = channel();
    rig.set(&App::picks(move |request, completion| {
        asked.lock().unwrap().send((request, completion)).unwrap();
        Ok(())
    }));
    assert!(rig.stamp());
    let (request, completion) = recv(&asks);
    assert_eq!(request.document_id.as_deref(), Some(rig.doc.as_str()));
    assert_eq!(request.kind, PickFileKind::Stamp);
    let tool = request.tool.unwrap();
    assert_eq!((tool.id.as_str(), tool.page), ("stamp", rig.page));
    assert_eq!(tool.point, Point { x: 40.0, y: 60.0 });
    assert_eq!(rig.stamps(), 0);
    thread::spawn(move || {
        completion.picked(png());
        completion.picked(png());
        completion.cancelled();
    })
    .join()
    .unwrap();
    until("the stamp", || rig.stamps() > 0);
    assert_eq!((rig.stamps(), rig.held()), (1, 0));
}

/// Nothing is placed for a pick that gave no file, and nothing keeps one that nobody wants any
/// more. The viewer goes on either way.
#[test]
fn a_pick_nobody_can_use_places_nothing_and_keeps_nothing() {
    type Ends = fn(Arc<PickFileCompletion>) -> Result<(), HostError>;
    let cases: [(&str, Ends); 4] = [
        ("cancelled", |c| {
            c.cancelled();
            Ok(())
        }),
        ("failed", |c| {
            c.fail_with(failure(None));
            Ok(())
        }),
        ("threw", |_| Err(thrown("no dialog"))),
        ("dropped", |_| Ok(())),
    ];
    let rig = rig(config());
    for (what, ends) in cases {
        let (asked, asks) = channel();
        rig.set(&App::picks(move |_, completion| {
            asked.lock().unwrap().send(Arc::downgrade(&completion)).unwrap();
            ends(completion)
        }));
        assert!(rig.stamp(), "{what}");
        // The viewer lets go of the completion after it took what the callback returned.
        let completion = recv(&asks);
        until("the end of the pick", || completion.strong_count() == 0);
        assert_eq!((rig.stamps(), rig.held()), (0, 0), "{what}");
    }
    // The user went on to another tool, or closed the document, before the file came.
    for closes in [false, true] {
        let (asked, asks) = channel();
        rig.set(&App::picks(move |_, completion| {
            asked.lock().unwrap().send(completion).unwrap();
            Ok(())
        }));
        assert!(rig.stamp());
        let completion = recv(&asks);
        if closes {
            block_on(rig.host.close_document(rig.doc.clone())).unwrap();
        } else {
            let interaction = block_on(rig.host.interaction(rig.doc.clone())).unwrap();
            block_on(interaction.activate_tool("pointer".into())).unwrap();
        }
        completion.picked(png());
        if !closes {
            assert_eq!(rig.stamps(), 0);
        }
        assert_eq!(rig.held(), 0, "closed: {closes}");
    }
}

// ── ids ───────────────────────────────────────────────────────────────────────

#[test]
fn a_document_that_gets_its_own_id_says_so_before_it_opens() {
    struct Events(Mutex<mpsc::Sender<DocumentEvent>>);
    impl DocumentEventListener for Events {
        fn on_event(&self, event: DocumentEvent) {
            let _ = self.0.lock().unwrap().send(event);
        }
    }
    let host = ViewerHost::new(ViewerConfig::default(), Arc::new(common::NullDelegate)).unwrap();
    block_on(host.start()).unwrap();
    let (sender, events) = mpsc::channel();
    let _subscription = host.subscribe_documents(Arc::new(Events(Mutex::new(sender))));
    let bytes = test_support::fixture(test_support::FEATURES);
    let doc = block_on(host.open_document(bytes, common::options())).unwrap().id;
    let mut changed = None;
    loop {
        match recv(&events) {
            DocumentEvent::IdChanged { document_id, previous_document_id } => {
                assert_ne!(document_id, previous_document_id);
                assert!(changed.replace(document_id).is_none());
            }
            DocumentEvent::Opened { document } => {
                assert_eq!(document.id, doc);
                break;
            }
            _ => {}
        }
    }
    assert_eq!(changed, Some(doc));
}
