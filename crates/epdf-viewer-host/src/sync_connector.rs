//! The viewer-level `sync` (`ViewerSettings.sync`, `packages/core/main/src/viewer-settings.ts`)
//! and the per-document connection a native app makes with it (`clientSync`/`serverSync`,
//! `packages/core/main/src/sync-connection.ts`). A [`SyncConnector`] is the foreign side of the
//! kernel's `SyncConnect`: its completion and signal cross threads, as `DocumentFetcher`'s do.

use std::cell::{Cell, RefCell};
use std::fmt;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use epdf_ffi::{ForeignSettle, HostFailure, KernelPost};
use epdf_kernel::Promise;
use epdf_kernel::engine::DocumentHandle;
use epdf_kernel::sync_connection::{
    ClientSyncView, Connected, ServerSyncView, SyncCleanup, SyncDocument, ViewerSync, client_sync,
    server_sync,
};

use crate::sync::SyncOrder;

/// The viewer's annotation sync (`ViewerSettings.sync`): every document opened without its own
/// `OpenDocumentOptions.sync` keeps sync in `order`, and `connector`, when given, connects each
/// one to the app's transport. Fixed when the host is created, like `scope`.
#[derive(uniffi::Record)]
pub struct ViewerSyncConfig {
    /// Who orders the records of each document (`'client'` or `'server'`).
    pub order: SyncOrder,
    /// Connects each document opened in `order` (`clientSync(connect)`, `serverSync(connect)`).
    /// A document opened in the other order, or with `OpenSync::Off`, is not connected. Absent
    /// keeps the order alone (`sync: 'client'`), and the app calls the `sync_*` members itself.
    #[uniffi(default = None)]
    pub connector: Option<Arc<dyn SyncConnector>>,
}

impl fmt::Debug for ViewerSyncConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ViewerSyncConfig")
            .field("order", &self.order)
            .field("connector", &self.connector.as_ref().map(|_| "SyncConnector"))
            .finish()
    }
}

/// Connects one open document's annotation sync to the app's transport (`SyncConnect`). Both
/// calls come on the viewer's thread and must return at once; answer the completion later, from
/// any thread.
#[uniffi::export(with_foreign)]
pub trait SyncConnector: Send + Sync {
    /// Connect `document_id` before the viewer creates its plugins, so before any write. Its
    /// `sync_*` members answer from now on. The document stays loading until `completion`
    /// answers, so wait only for the initial setup: a connection that waits for the document to
    /// open never finishes. `fail_with`, or dropping the completion unanswered, fails the open
    /// with `operation-failed` (`initial sync of "<id>" failed`). `signal` aborts when setup
    /// fails or is cancelled, and on close once the last edits have reached the document's
    /// listeners, just before `end`.
    fn connect(
        &self,
        document_id: String,
        completion: Arc<SyncConnectCompletion>,
        signal: Arc<SyncConnectSignal>,
    );

    /// End what `connect` started, such as leaving a room or closing a socket (`SyncCleanup`).
    /// Called once, after a `connect` that finished, when the document closes or its open is
    /// rolled back; also when `connect` finishes after the close began. The close waits for
    /// `completion` up to its deadline (10 seconds for the whole close), so send what is left
    /// first. A failure is reported (`the sync cleanup of "<id>" failed`), and the document
    /// closes anyway.
    fn end(&self, document_id: String, completion: Arc<SyncConnectCompletion>);
}

/// The answer to one `connect` or `end` call. The first answer wins; later ones do nothing.
#[derive(uniffi::Object)]
pub struct SyncConnectCompletion {
    settle: ForeignSettle<()>,
}

#[uniffi::export]
impl SyncConnectCompletion {
    /// The setup, or the ending, is done.
    pub fn finish(&self) {
        self.settle.settle(|| Ok(()));
    }

    /// It failed, with your error's name, code and message.
    pub fn fail_with(&self, failure: HostFailure) {
        self.settle.fail(failure, "documents");
    }
}

/// Told when a connection is over (`SyncDocument.signal`).
#[uniffi::export(with_foreign)]
pub trait SyncConnectAbortListener: Send + Sync {
    /// The connection's signal aborted. Called once, on the viewer's thread; don't block.
    fn on_abort(&self);
}

/// Whether a connection is over (`SyncDocument.signal`): aborted when setup fails or is
/// cancelled, and on close once the last edits are sent, before `end`.
#[derive(uniffi::Object)]
pub struct SyncConnectSignal {
    state: Mutex<SignalState>,
}

#[derive(Default)]
struct SignalState {
    aborted: bool,
    listeners: Vec<Arc<dyn SyncConnectAbortListener>>,
}

#[uniffi::export]
impl SyncConnectSignal {
    /// Whether the signal has aborted.
    pub fn is_aborted(&self) -> bool {
        self.state.lock().unwrap().aborted
    }

    /// Call `listener` once when the signal aborts: at once, on the calling thread, when it
    /// already has.
    pub fn on_abort(&self, listener: Arc<dyn SyncConnectAbortListener>) {
        let mut state = self.state.lock().unwrap();
        if state.aborted {
            drop(state);
            listener.on_abort();
        } else {
            state.listeners.push(listener);
        }
    }
}

impl SyncConnectSignal {
    fn abort(&self) {
        let listeners = {
            let mut state = self.state.lock().unwrap();
            state.aborted = true;
            std::mem::take(&mut state.listeners)
        };
        for listener in listeners {
            listener.on_abort();
        }
    }
}

/// The documents a connector holds before the kernel hands them out: from `connect` until the
/// open fails or `end` answers. The kernel has no document for an id until its connection is
/// set up, so the `sync_*` members find these here. On the kernel thread.
#[derive(Clone, Default)]
pub(crate) struct Connecting(Rc<RefCell<Vec<Held>>>);

/// A document id, and the engine's document its connection holds.
type Held = (String, Rc<dyn DocumentHandle>);

impl Connecting {
    /// The engine's document a connection of `document_id` holds.
    pub fn get(&self, document_id: &str) -> Option<Rc<dyn DocumentHandle>> {
        self.0.borrow().iter().find(|(id, _)| id == document_id).map(|(_, doc)| doc.clone())
    }

    fn insert(&self, document_id: &str, doc: &Rc<dyn DocumentHandle>) {
        let mut entries = self.0.borrow_mut();
        // A retry opens the same id again; the newest connection answers for it.
        entries.retain(|(id, _)| id != document_id);
        entries.push((document_id.to_owned(), doc.clone()));
    }

    /// Forget `doc`, but not a later connection of the same id.
    fn remove(&self, document_id: &str, doc: &Rc<dyn DocumentHandle>) {
        self.0.borrow_mut().retain(|(id, held)| !(id == document_id && Rc::ptr_eq(held, doc)));
    }
}

/// A connection's view of `doc.sync`, as far as the connector needs it.
trait View: 'static {
    fn document(&self) -> &Rc<dyn DocumentHandle>;
}

impl View for ClientSyncView {
    fn document(&self) -> &Rc<dyn DocumentHandle> {
        ClientSyncView::document(self)
    }
}

impl View for ServerSyncView {
    fn document(&self) -> &Rc<dyn DocumentHandle> {
        ServerSyncView::document(self)
    }
}

/// The kernel's `sync` of a `ViewerSyncConfig`: the order alone, or the order with a connection
/// that calls `connector`. On the kernel thread.
pub(crate) fn viewer_sync(
    config: ViewerSyncConfig,
    post: KernelPost,
    connecting: Connecting,
) -> ViewerSync {
    match (config.order, config.connector) {
        (SyncOrder::Client, None) => ViewerSync::Client,
        (SyncOrder::Server, None) => ViewerSync::Server,
        (SyncOrder::Client, Some(connector)) => {
            ViewerSync::ClientConnection(client_sync(connect_with(connector, post, connecting)))
        }
        (SyncOrder::Server, Some(connector)) => {
            ViewerSync::ServerConnection(server_sync(connect_with(connector, post, connecting)))
        }
    }
}

/// A completion and the promise it settles, on the kernel thread.
fn completion(post: &KernelPost, what: &'static str) -> (Arc<SyncConnectCompletion>, Promise<()>) {
    let (promise, resolver) = Promise::pending();
    let settle = ForeignSettle::new(resolver, post.clone(), what);
    (Arc::new(SyncConnectCompletion { settle }), promise)
}

/// `SyncConnect` over `connector`. The foreign side reaches the document's `doc.sync` through
/// `ViewerHost`'s `sync_*` members by id, so it gets the id alone.
fn connect_with<V: View>(
    connector: Arc<dyn SyncConnector>,
    post: KernelPost,
    connecting: Connecting,
) -> impl Fn(SyncDocument<V>) -> Result<Connected, epdf_kernel::Error> + 'static {
    move |document: SyncDocument<V>| {
        let SyncDocument { id, signal: lifetime, sync } = document;
        let doc = sync.document().clone();
        connecting.insert(&id, &doc);
        let connected = Rc::new(Cell::new(false));
        let signal = Arc::new(SyncConnectSignal { state: Mutex::default() });
        {
            let (signal, connected, connecting) =
                (signal.clone(), connected.clone(), connecting.clone());
            let (id, doc) = (id.clone(), doc.clone());
            // The registration goes with the document's signal.
            let _ = lifetime.on_abort(Rc::new(move |_| {
                // A connection that never finished has no `end` to wait for.
                if !connected.get() {
                    connecting.remove(&id, &doc);
                }
                signal.abort();
            }));
        }
        let (answer, ready) = completion(&post, "a SyncConnector connect completion");
        connector.connect(id.clone(), answer, signal);

        let (connector, post, connecting) = (connector.clone(), post.clone(), connecting.clone());
        let cleanup: SyncCleanup = Rc::new(move || {
            let (answer, ended) = completion(&post, "a SyncConnector end completion");
            connector.end(id.clone(), answer);
            // `end` may read the document a last time, until it answers.
            let (connecting, id, doc) = (connecting.clone(), id.clone(), doc.clone());
            ended.on_settle(move |_| connecting.remove(&id, &doc));
            Ok(Some(ended))
        });
        Ok(Connected::Later(ready.map(move |()| {
            connected.set(true);
            Ok(Some(cleanup))
        })))
    }
}
