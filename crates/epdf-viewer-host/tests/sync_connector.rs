//! `ViewerConfig.sync` with a `SyncConnector`: the viewer-level sync a native
//! app sets once, and the per-document connection the kernel makes with it
//! (`clientSync`/`serverSync`, `packages/core/main/src/sync-connection.ts`).

mod common;

use std::future::Future;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::options;
use epdf_ffi::{CancelToken, HostError, HostFailure, ViewerError};
use epdf_viewer_host::sync::{
    SyncChange, SyncChangeListener, SyncKey, SyncOrder, SyncSendCompletion, SyncSendListener,
};
use epdf_viewer_host::{
    DocumentStatus, OpenDocumentOptions, OpenSync, SyncConnectAbortListener, SyncConnectCompletion,
    SyncConnectSignal, SyncConnector, ViewerConfig, ViewerDelegate, ViewerHost, ViewerSyncConfig,
};
use futures::executor::block_on;
use serde_json::json;

/// What happened, in order, across the connector, its signal, the listeners
/// and the viewer's reports.
#[derive(Default)]
struct Log(Mutex<Vec<String>>);

impl Log {
    fn push(&self, entry: impl Into<String>) {
        self.0.lock().unwrap().push(entry.into());
    }

    fn entries(&self) -> Vec<String> {
        self.0.lock().unwrap().clone()
    }

    fn count(&self, prefix: &str) -> usize {
        self.entries().iter().filter(|e| e.starts_with(prefix)).count()
    }

    /// Wait, up to `limit`, until an entry starts with `prefix`.
    fn wait_for_within(&self, prefix: &str, limit: Duration) {
        let start = Instant::now();
        while self.count(prefix) == 0 {
            assert!(start.elapsed() < limit, "no {prefix}: {:?}", self.entries());
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn wait_for(&self, prefix: &str) {
        self.wait_for_within(prefix, Duration::from_secs(5));
    }

    /// The entries that are not reports.
    fn events(&self) -> Vec<String> {
        self.entries().into_iter().filter(|e| !e.starts_with("report ")).collect()
    }
}

/// Logs each report as `report <detail>`.
struct Reports(Arc<Log>);

impl ViewerDelegate for Reports {
    fn state_changed(&self, _revision: u64) {}
    fn report(&self, error: ViewerError) {
        if let ViewerError::Kernel { detail, .. } = error {
            self.0.push(format!("report {detail}"));
        }
    }
}

/// How the connector answers a call.
#[derive(Clone, Copy)]
enum Answer {
    /// Answer `finish` at once.
    Finish,
    /// Keep the completion for the test to answer.
    Hold,
    /// Answer `fail_with` at once.
    Fail,
    /// Throw.
    Throw,
}

fn thrown() -> HostError {
    HostError::Failed { detail: "the app threw".into() }
}

struct Aborted {
    log: Arc<Log>,
    throws: bool,
}

impl SyncConnectAbortListener for Aborted {
    fn on_abort(&self) -> Result<(), HostError> {
        self.log.push("abort");
        if self.throws { Err(thrown()) } else { Ok(()) }
    }
}

struct Connector {
    log: Arc<Log>,
    connect: Answer,
    end: Answer,
    abort_throws: bool,
    held: Mutex<Vec<Arc<SyncConnectCompletion>>>,
}

impl Connector {
    fn new(log: &Arc<Log>, connect: Answer, end: Answer) -> Arc<Self> {
        Arc::new(Connector {
            log: log.clone(),
            connect,
            end,
            abort_throws: false,
            held: Mutex::default(),
        })
    }

    fn answer(
        &self,
        answer: Answer,
        completion: Arc<SyncConnectCompletion>,
    ) -> Result<(), HostError> {
        match answer {
            Answer::Finish => completion.finish(),
            Answer::Hold => self.held.lock().unwrap().push(completion),
            Answer::Fail => completion.fail_with(HostFailure {
                name: "Error".into(),
                code: None,
                detail: "the room is full".into(),
            }),
            Answer::Throw => return Err(thrown()),
        }
        Ok(())
    }

    /// The oldest completion the test holds.
    fn take_held(&self) -> Arc<SyncConnectCompletion> {
        self.held.lock().unwrap().remove(0)
    }
}

impl SyncConnector for Connector {
    fn connect(
        &self,
        document_id: String,
        completion: Arc<SyncConnectCompletion>,
        signal: Arc<SyncConnectSignal>,
    ) -> Result<(), HostError> {
        assert!(!signal.is_aborted());
        self.log.push(format!("connect {document_id}"));
        signal
            .clone()
            .on_abort(Arc::new(Aborted { log: self.log.clone(), throws: self.abort_throws }));
        self.answer(self.connect, completion)
    }

    fn end(
        &self,
        document_id: String,
        completion: Arc<SyncConnectCompletion>,
    ) -> Result<(), HostError> {
        self.log.push(format!("end {document_id}"));
        self.answer(self.end, completion)
    }
}

struct Changes(Arc<Log>);

impl SyncChangeListener for Changes {
    fn on_change(&self, _change: SyncChange) {
        self.0.push("change");
    }

    fn on_end(&self) {}
}

/// Logs `send`, then answers as `answer` says.
struct Sends {
    log: Arc<Log>,
    answer: Answer,
    held: Mutex<Vec<Arc<SyncSendCompletion>>>,
}

impl Sends {
    fn new(log: &Arc<Log>, answer: Answer) -> Arc<Self> {
        Arc::new(Sends { log: log.clone(), answer, held: Mutex::default() })
    }

    fn take_held(&self) -> Arc<SyncSendCompletion> {
        self.held.lock().unwrap().remove(0)
    }
}

impl SyncSendListener for Sends {
    fn on_change(
        &self,
        _change: SyncChange,
        sent: Arc<SyncSendCompletion>,
    ) -> Result<(), HostError> {
        self.log.push("send");
        match self.answer {
            Answer::Finish => sent.finish(),
            Answer::Hold => self.held.lock().unwrap().push(sent),
            Answer::Fail => sent.fail_with(HostFailure {
                name: "Error".into(),
                code: None,
                detail: "offline".into(),
            }),
            Answer::Throw => return Err(thrown()),
        }
        Ok(())
    }

    fn on_end(&self) -> Result<(), HostError> {
        Ok(())
    }
}

fn host_with(
    order: SyncOrder,
    connector: Option<Arc<Connector>>,
    log: &Arc<Log>,
) -> Arc<ViewerHost> {
    let config = ViewerConfig {
        interaction: true,
        annotation: Some(String::new()),
        sync: Some(ViewerSyncConfig {
            order,
            connector: connector.map(|c| c as Arc<dyn SyncConnector>),
        }),
        ..Default::default()
    };
    let host = ViewerHost::new(config, Arc::new(Reports(log.clone()))).unwrap();
    block_on(host.start()).unwrap();
    host
}

fn host(order: SyncOrder, connector: Arc<Connector>) -> Arc<ViewerHost> {
    let log = connector.log.clone();
    host_with(order, Some(connector), &log)
}

fn open(host: &ViewerHost, sync: Option<OpenSync>) -> Result<String, ViewerError> {
    let bytes = test_support::fixture(test_support::REPORT);
    block_on(host.open_document(bytes, OpenDocumentOptions { sync, ..options() })).map(|d| d.id)
}

fn kernel_error(error: ViewerError) -> (Option<String>, String) {
    match error {
        ViewerError::Kernel { code, detail, .. } => (code, detail),
        ViewerError::Closed => panic!("the host closed"),
    }
}

/// The create call of a square on the first page of `doc`, not yet awaited.
fn draw(
    host: &ViewerHost,
    doc: &str,
) -> impl Future<Output = Result<epdf_ffi::AnnotationRef, ViewerError>> {
    let annotation = block_on(host.annotation(doc.to_owned())).unwrap();
    let page = block_on(host.pages(doc.to_owned())).unwrap()[0].page;
    async move {
        annotation
            .create(
                page,
                json!({"subtype":"square","box":{"x":30,"y":60,"width":40,"height":20}})
                    .to_string(),
                None,
                None,
                None,
                CancelToken::new(),
            )
            .await
    }
}

/// Close `id` on a thread of its own.
fn close_in_background(
    host: &Arc<ViewerHost>,
    id: &str,
) -> std::thread::JoinHandle<Result<(), ViewerError>> {
    let (host, id) = (host.clone(), id.to_owned());
    std::thread::spawn(move || block_on(host.close_document(id)))
}

#[test]
fn connects_once_with_its_id_before_its_plugins_are_created() {
    let log = Arc::new(Log::default());
    let connector = Connector::new(&log, Answer::Hold, Answer::Finish);
    let host = host(SyncOrder::Client, connector.clone());
    let opening = {
        let host = host.clone();
        std::thread::spawn(move || open(&host, None))
    };
    log.wait_for("connect ");
    let id = log.entries()[0].strip_prefix("connect ").unwrap().to_owned();

    // The tab is loading and its plugins don't exist yet, but its `doc.sync` answers.
    let tabs = block_on(host.documents()).unwrap();
    assert_eq!(tabs.len(), 1);
    assert_eq!((tabs[0].id.as_str(), tabs[0].status), (id.as_str(), DocumentStatus::Loading));
    assert!(block_on(host.annotation(id.clone())).is_err(), "no annotation plugin yet");
    assert_eq!(block_on(host.sync_order(id.clone())).unwrap(), Some(SyncOrder::Client));
    let listener = Arc::new(Changes(log.clone()));
    let _subscription = block_on(host.subscribe_sync(id.clone(), listener)).unwrap();
    let sends = Sends::new(&log, Answer::Finish);
    let _sends = block_on(host.subscribe_sync_sends(id.clone(), sends)).unwrap();
    assert!(!opening.is_finished(), "the open waits for the connection");

    connector.take_held().finish();
    assert_eq!(opening.join().unwrap().unwrap(), id);
    assert!(block_on(host.annotation(id.clone())).is_ok());
    assert_eq!(log.entries(), vec![format!("connect {id}")]);
}

#[test]
fn connects_a_server_order_document_and_leaves_one_opened_without_sync() {
    let log = Arc::new(Log::default());
    let connector = Connector::new(&log, Answer::Finish, Answer::Finish);
    let host = host(SyncOrder::Server, connector);
    let connected = open(&host, None).unwrap();
    let off = open(&host, Some(OpenSync::Off)).unwrap();

    assert_eq!(block_on(host.sync_order(connected.clone())).unwrap(), Some(SyncOrder::Server));
    assert_eq!(block_on(host.sync_order(off)).unwrap(), None);
    assert_eq!(log.entries(), vec![format!("connect {connected}")]);
}

#[test]
fn a_failing_connect_fails_the_open() {
    for answer in [Answer::Fail, Answer::Throw] {
        let log = Arc::new(Log::default());
        let connector = Connector::new(&log, answer, Answer::Finish);
        let host = host(SyncOrder::Client, connector);
        let (code, detail) = kernel_error(open(&host, None).unwrap_err());
        let id = log.entries()[0].strip_prefix("connect ").unwrap().to_owned();

        assert_eq!(code.as_deref(), Some("operation-failed"));
        assert!(detail.contains(&format!("initial sync of \"{id}\" failed")), "{detail}");
        // Never connected: the signal aborts and `end` is not called.
        log.wait_for("abort");
        assert_eq!(log.events(), vec![format!("connect {id}"), "abort".to_owned()]);
        let (code, _) = kernel_error(block_on(host.sync_order(id)).unwrap_err());
        assert_eq!(code.as_deref(), Some("not-ready"), "the failed tab has no document");
    }
}

#[test]
fn a_close_mid_send_waits_then_aborts_then_ends_once() {
    let log = Arc::new(Log::default());
    let connector = Connector::new(&log, Answer::Finish, Answer::Hold);
    let host = host(SyncOrder::Client, connector.clone());
    let id = open(&host, None).unwrap();
    let listener = Arc::new(Changes(log.clone()));
    let _subscription = block_on(host.subscribe_sync(id.clone(), listener)).unwrap();

    // Start a write, then close before its change has been sent.
    let mut drawing = Box::pin(draw(&host, &id));
    let mut context = std::task::Context::from_waker(futures::task::noop_waker_ref());
    assert!(drawing.as_mut().poll(&mut context).is_pending());
    let closing = close_in_background(&host, &id);
    log.wait_for("end ");
    // A second close while the first waits for `end` shares it.
    let again = close_in_background(&host, &id);
    std::thread::sleep(Duration::from_millis(50));
    assert!(!closing.is_finished(), "the close waits for `end` to answer");
    assert!(!again.is_finished(), "so does the second close");
    assert_eq!(
        log.entries(),
        vec![format!("connect {id}"), "change".into(), "abort".into(), format!("end {id}")]
    );

    // `end` may read the document a last time, until it answers.
    assert_eq!(block_on(host.sync_order(id.clone())).unwrap(), Some(SyncOrder::Client));
    connector.take_held().finish();
    closing.join().unwrap().unwrap();
    again.join().unwrap().unwrap();
    let (code, _) = kernel_error(block_on(host.sync_order(id.clone())).unwrap_err());
    assert_eq!(code.as_deref(), Some("not-found"));
    let _ = block_on(drawing);
    assert_eq!(log.count("end "), 1, "{:?}", log.entries());
}

#[test]
fn the_abort_waits_for_a_send_in_flight() {
    let log = Arc::new(Log::default());
    let connector = Connector::new(&log, Answer::Finish, Answer::Finish);
    let host = host(SyncOrder::Client, connector);
    let id = open(&host, None).unwrap();
    let sends = Sends::new(&log, Answer::Hold);
    let _subscription = block_on(host.subscribe_sync_sends(id.clone(), sends.clone())).unwrap();
    block_on(draw(&host, &id)).unwrap();
    assert_eq!(log.events(), vec![format!("connect {id}"), "send".into()]);

    let closing = close_in_background(&host, &id);
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(log.count("abort"), 0, "the abort waits for the send: {:?}", log.entries());
    assert!(!closing.is_finished());

    sends.take_held().finish();
    closing.join().unwrap().unwrap();
    assert_eq!(
        log.entries(),
        vec![format!("connect {id}"), "send".into(), "abort".into(), format!("end {id}")]
    );
}

#[test]
fn a_send_unanswered_by_the_deadline_still_closes_and_forgets_the_document() {
    let log = Arc::new(Log::default());
    // `end` is never answered either: the close stops waiting at its deadline.
    let connector = Connector::new(&log, Answer::Finish, Answer::Hold);
    let host = host(SyncOrder::Client, connector.clone());
    let id = open(&host, None).unwrap();
    let sends = Sends::new(&log, Answer::Hold);
    let _subscription = block_on(host.subscribe_sync_sends(id.clone(), sends.clone())).unwrap();
    block_on(draw(&host, &id)).unwrap();

    let started = Instant::now();
    let closing = close_in_background(&host, &id);
    log.wait_for_within("abort", Duration::from_secs(15));
    assert!(started.elapsed() >= Duration::from_secs(9), "{:?}", started.elapsed());
    closing.join().unwrap().unwrap();

    assert_eq!(
        log.events(),
        vec![format!("connect {id}"), "send".into(), "abort".into(), format!("end {id}")]
    );
    let still_running = format!("\"{id}\" closed while a sync handler was still running");
    assert_eq!(log.count(&format!("report {still_running}")), 1, "{:?}", log.entries());
    // The close is over: the id is gone, though `end` holds its completion.
    let (code, _) = kernel_error(block_on(host.sync_order(id.clone())).unwrap_err());
    assert_eq!(code.as_deref(), Some("not-found"));
    sends.take_held().finish();
    connector.take_held().finish();
}

#[test]
fn a_close_during_setup_aborts_then_ends_once_setup_finishes() {
    let log = Arc::new(Log::default());
    let connector = Connector::new(&log, Answer::Hold, Answer::Finish);
    let host = host(SyncOrder::Client, connector.clone());
    let opening = {
        let host = host.clone();
        std::thread::spawn(move || open(&host, None))
    };
    log.wait_for("connect ");
    let id = log.entries()[0].strip_prefix("connect ").unwrap().to_owned();
    block_on(host.close_document(id.clone())).unwrap();
    assert!(opening.join().unwrap().is_err(), "the open is cancelled");
    log.wait_for("abort");

    connector.take_held().finish();
    log.wait_for("end ");
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(log.events(), vec![format!("connect {id}"), "abort".into(), format!("end {id}")]);
}

#[test]
fn a_throw_from_the_app_is_reported_and_the_document_still_closes() {
    let log = Arc::new(Log::default());
    let connector = Arc::new(Connector {
        log: log.clone(),
        connect: Answer::Finish,
        end: Answer::Throw,
        abort_throws: true,
        held: Mutex::default(),
    });
    let host = host(SyncOrder::Client, connector);
    let id = open(&host, None).unwrap();
    let sends = Sends::new(&log, Answer::Throw);
    let _subscription = block_on(host.subscribe_sync_sends(id.clone(), sends)).unwrap();
    block_on(draw(&host, &id)).unwrap();
    block_on(host.close_document(id.clone())).unwrap();

    assert_eq!(
        log.events(),
        vec![format!("connect {id}"), "send".into(), "abort".into(), format!("end {id}")]
    );
    for report in [
        format!("a sync handler of \"{id}\" failed"),
        format!("a sync abort listener of \"{id}\" failed"),
        format!("the sync cleanup of \"{id}\" failed"),
    ] {
        assert_eq!(log.count(&format!("report {report}")), 1, "{report}: {:?}", log.entries());
    }
}

#[test]
fn the_viewers_name_prefix_starts_the_name_of_an_annotation_a_document_makes() {
    let config = ViewerConfig {
        interaction: true,
        annotation: Some(String::new()),
        sync: Some(ViewerSyncConfig { order: SyncOrder::Client, connector: None }),
        annotation_name_prefix: Some("alice:".into()),
        ..Default::default()
    };
    let host = ViewerHost::new(config, Arc::new(common::NullDelegate)).unwrap();
    block_on(host.start()).unwrap();
    let doc = open(&host, None).unwrap();
    let square = block_on(draw(&host, &doc)).unwrap();
    let Some(SyncKey::Named { name, .. }) = block_on(host.sync_key_of(doc, square)).unwrap() else {
        panic!("a named key");
    };
    assert!(name.starts_with("alice:") && name.len() > "alice:".len(), "{name}");
}

/// A connector that subscribes its sends inside `connect`, as a wrapper does, and keeps its
/// signal for the test.
struct SendingConnector {
    log: Arc<Log>,
    host: Mutex<std::sync::Weak<ViewerHost>>,
    sends: Arc<Sends>,
    subscription: Arc<Mutex<Option<Arc<epdf_ffi::Subscription>>>>,
    signal: Mutex<Option<Arc<SyncConnectSignal>>>,
}

impl SyncConnector for SendingConnector {
    fn connect(
        &self,
        document_id: String,
        completion: Arc<SyncConnectCompletion>,
        signal: Arc<SyncConnectSignal>,
    ) -> Result<(), HostError> {
        self.log.push(format!("connect {document_id}"));
        signal.clone().on_abort(Arc::new(Aborted { log: self.log.clone(), throws: false }));
        *self.signal.lock().unwrap() = Some(signal);
        // `connect` runs on the viewer's thread: subscribe from another, then finish.
        let host = self.host.lock().unwrap().upgrade().unwrap();
        let (sends, slot) = (self.sends.clone(), self.subscription.clone());
        std::thread::spawn(move || {
            let subscription = block_on(host.subscribe_sync_sends(document_id, sends)).unwrap();
            *slot.lock().unwrap() = Some(subscription);
            completion.finish();
        });
        Ok(())
    }

    fn end(
        &self,
        document_id: String,
        completion: Arc<SyncConnectCompletion>,
    ) -> Result<(), HostError> {
        self.log.push(format!("end {document_id}"));
        completion.finish();
        Ok(())
    }
}

/// Logs the thread it was called on.
struct AbortedOn(Arc<Log>, Mutex<Option<std::thread::ThreadId>>);

impl SyncConnectAbortListener for AbortedOn {
    fn on_abort(&self) -> Result<(), HostError> {
        *self.1.lock().unwrap() = Some(std::thread::current().id());
        self.0.push("late abort");
        Ok(())
    }
}

#[test]
fn a_send_listener_subscribed_inside_connect_holds_the_close() {
    let log = Arc::new(Log::default());
    let connector = Arc::new(SendingConnector {
        log: log.clone(),
        host: Mutex::default(),
        sends: Sends::new(&log, Answer::Hold),
        subscription: Arc::default(),
        signal: Mutex::default(),
    });
    let config = ViewerConfig {
        interaction: true,
        annotation: Some(String::new()),
        sync: Some(ViewerSyncConfig {
            order: SyncOrder::Client,
            connector: Some(connector.clone() as Arc<dyn SyncConnector>),
        }),
        ..Default::default()
    };
    let host = ViewerHost::new(config, Arc::new(Reports(log.clone()))).unwrap();
    *connector.host.lock().unwrap() = Arc::downgrade(&host);
    block_on(host.start()).unwrap();
    let id = open(&host, None).unwrap();
    block_on(draw(&host, &id)).unwrap();
    assert_eq!(log.events(), vec![format!("connect {id}"), "send".into()]);

    let closing = close_in_background(&host, &id);
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(log.count("abort"), 0, "the abort waits for the send: {:?}", log.entries());
    connector.sends.take_held().finish();
    closing.join().unwrap().unwrap();
    assert_eq!(
        log.events(),
        vec![format!("connect {id}"), "send".into(), "abort".into(), format!("end {id}")]
    );

    // A listener added after the abort is still told, on the viewer's thread, not the caller's.
    let signal = connector.signal.lock().unwrap().clone().unwrap();
    let late = Arc::new(AbortedOn(log.clone(), Mutex::default()));
    signal.on_abort(late.clone());
    log.wait_for("late abort");
    let called_on = late.1.lock().unwrap().unwrap();
    assert_ne!(called_on, std::thread::current().id());
}
