//! `ViewerConfig.sync` with a `SyncConnector`: the viewer-level sync a native
//! app sets once, and the per-document connection the kernel makes with it
//! (`clientSync`/`serverSync`, `packages/core/main/src/sync-connection.ts`).

mod common;

use std::future::Future;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::{NullDelegate, options};
use epdf_ffi::{CancelToken, HostFailure, ViewerError};
use epdf_viewer_host::sync::{SyncChange, SyncChangeListener, SyncKey, SyncOrder};
use epdf_viewer_host::{
    DocumentStatus, OpenDocumentOptions, OpenSync, SyncConnectAbortListener, SyncConnectCompletion,
    SyncConnectSignal, SyncConnector, ViewerConfig, ViewerHost, ViewerSyncConfig,
};
use futures::executor::block_on;
use serde_json::json;

/// What happened, in order, across the connector, its signal and the listener.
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

    /// Wait, up to five seconds, until an entry starts with `prefix`.
    fn wait_for(&self, prefix: &str) {
        let start = Instant::now();
        while self.count(prefix) == 0 {
            assert!(start.elapsed() < Duration::from_secs(5), "no {prefix}: {:?}", self.entries());
            std::thread::sleep(Duration::from_millis(5));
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
}

struct Aborted(Arc<Log>);

impl SyncConnectAbortListener for Aborted {
    fn on_abort(&self) {
        self.0.push("abort");
    }
}

struct Connector {
    log: Arc<Log>,
    connect: Answer,
    end: Answer,
    held: Mutex<Vec<Arc<SyncConnectCompletion>>>,
}

impl Connector {
    fn new(log: &Arc<Log>, connect: Answer, end: Answer) -> Arc<Self> {
        Arc::new(Connector { log: log.clone(), connect, end, held: Mutex::default() })
    }

    fn answer(&self, answer: Answer, completion: Arc<SyncConnectCompletion>) {
        match answer {
            Answer::Finish => completion.finish(),
            Answer::Hold => self.held.lock().unwrap().push(completion),
            Answer::Fail => completion.fail_with(HostFailure {
                name: "Error".into(),
                code: None,
                detail: "the room is full".into(),
            }),
        }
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
    ) {
        assert!(!signal.is_aborted());
        self.log.push(format!("connect {document_id}"));
        signal.on_abort(Arc::new(Aborted(self.log.clone())));
        self.answer(self.connect, completion);
    }

    fn end(&self, document_id: String, completion: Arc<SyncConnectCompletion>) {
        self.log.push(format!("end {document_id}"));
        self.answer(self.end, completion);
    }
}

struct Changes(Arc<Log>);

impl SyncChangeListener for Changes {
    fn on_change(&self, _change: SyncChange) {
        self.0.push("change");
    }

    fn on_end(&self) {}
}

fn host(order: SyncOrder, connector: Option<Arc<Connector>>) -> Arc<ViewerHost> {
    let config = ViewerConfig {
        interaction: true,
        annotation: Some(String::new()),
        sync: Some(ViewerSyncConfig {
            order,
            connector: connector.map(|c| c as Arc<dyn SyncConnector>),
        }),
        ..Default::default()
    };
    let host = ViewerHost::new(config, Arc::new(NullDelegate)).unwrap();
    block_on(host.start()).unwrap();
    host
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

#[test]
fn connects_once_with_its_id_before_its_plugins_are_created() {
    let log = Arc::new(Log::default());
    let connector = Connector::new(&log, Answer::Hold, Answer::Finish);
    let host = host(SyncOrder::Client, Some(connector.clone()));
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
    let host = host(SyncOrder::Server, Some(connector));
    let connected = open(&host, None).unwrap();
    let off = open(&host, Some(OpenSync::Off)).unwrap();

    assert_eq!(block_on(host.sync_order(connected.clone())).unwrap(), Some(SyncOrder::Server));
    assert_eq!(block_on(host.sync_order(off)).unwrap(), None);
    assert_eq!(log.entries(), vec![format!("connect {connected}")]);
}

#[test]
fn a_failing_connect_fails_the_open() {
    let log = Arc::new(Log::default());
    let connector = Connector::new(&log, Answer::Fail, Answer::Finish);
    let host = host(SyncOrder::Client, Some(connector));
    let (code, detail) = kernel_error(open(&host, None).unwrap_err());
    let id = log.entries()[0].strip_prefix("connect ").unwrap().to_owned();

    assert_eq!(code.as_deref(), Some("operation-failed"));
    assert!(detail.contains(&format!("initial sync of \"{id}\" failed")), "{detail}");
    // Never connected: the signal aborts and `end` is not called.
    log.wait_for("abort");
    assert_eq!(log.entries(), vec![format!("connect {id}"), "abort".to_owned()]);
    let (code, _) = kernel_error(block_on(host.sync_order(id)).unwrap_err());
    assert_eq!(code.as_deref(), Some("not-ready"), "the failed tab has no document");
}

#[test]
fn a_close_mid_send_waits_then_aborts_then_ends_once() {
    let log = Arc::new(Log::default());
    let connector = Connector::new(&log, Answer::Finish, Answer::Hold);
    let host = host(SyncOrder::Client, Some(connector.clone()));
    let id = open(&host, None).unwrap();
    let listener = Arc::new(Changes(log.clone()));
    let _subscription = block_on(host.subscribe_sync(id.clone(), listener)).unwrap();

    // Start a write, then close before its change has been sent.
    let mut drawing = Box::pin(draw(&host, &id));
    let mut context = std::task::Context::from_waker(futures::task::noop_waker_ref());
    assert!(drawing.as_mut().poll(&mut context).is_pending());
    let closing = {
        let (host, id) = (host.clone(), id.clone());
        std::thread::spawn(move || block_on(host.close_document(id)))
    };
    log.wait_for("end ");
    std::thread::sleep(Duration::from_millis(50));
    assert!(!closing.is_finished(), "the close waits for `end` to answer");
    assert_eq!(
        log.entries(),
        vec![format!("connect {id}"), "change".into(), "abort".into(), format!("end {id}")]
    );

    // `end` may read the document a last time, until it answers.
    assert_eq!(block_on(host.sync_order(id.clone())).unwrap(), Some(SyncOrder::Client));
    connector.take_held().finish();
    closing.join().unwrap().unwrap();
    let (code, _) = kernel_error(block_on(host.sync_order(id.clone())).unwrap_err());
    assert_eq!(code.as_deref(), Some("not-found"));
    let _ = block_on(drawing);
    let _ = block_on(host.close_document(id.clone()));
    assert_eq!(log.count("end "), 1, "{:?}", log.entries());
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
    let host = ViewerHost::new(config, Arc::new(NullDelegate)).unwrap();
    block_on(host.start()).unwrap();
    let doc = open(&host, None).unwrap();
    let square = block_on(draw(&host, &doc)).unwrap();
    let Some(SyncKey::Named { name, .. }) = block_on(host.sync_key_of(doc, square)).unwrap() else {
        panic!("a named key");
    };
    assert!(name.starts_with("alice:") && name.len() > "alice:".len(), "{name}");
}
