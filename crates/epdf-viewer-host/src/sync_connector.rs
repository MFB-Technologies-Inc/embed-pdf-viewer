//! The viewer-level `sync` (`ViewerSettings.sync`, `packages/core/main/src/viewer-settings.ts`)
//! and the per-document connection a native app makes with it (`clientSync`/`serverSync`,
//! `packages/core/main/src/sync-connection.ts`). A [`SyncConnector`] is the foreign side of the
//! kernel's `SyncConnect`: its completion and signal cross threads, as `DocumentFetcher`'s do.

use std::cell::{Cell, RefCell};
use std::fmt;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use epdf_ffi::{ForeignSettle, HostError, HostFailure, KernelPost, ViewerError};
use epdf_kernel::engine::DocumentHandle;
use epdf_kernel::error::plugin_error;
use epdf_kernel::sync_connection::{
    ClientSyncView, Connected, ServerSyncView, SyncCleanup, SyncDocument, ViewerSync, client_sync,
    server_sync,
};
use epdf_kernel::{Error, Promise};

use crate::api::ViewerDelegate;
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
/// any thread. Throwing from either is the same as answering `fail_with`.
#[uniffi::export(with_foreign)]
pub trait SyncConnector: Send + Sync {
    /// Connect `document_id` before the viewer creates its plugins, so before any write. Its
    /// `sync_*` members answer from now on. The document stays loading until `completion`
    /// answers, so wait only for the initial setup: a connection that waits for the document to
    /// open never finishes. `fail_with`, a throw, or dropping the completion unanswered fails the
    /// open with `operation-failed` (`initial sync of "<id>" failed`).
    ///
    /// Send client-order changes from a `subscribe_sync_sends` listener: the close waits for each
    /// send it has not answered, up to its deadline, before `signal` aborts, so the transport can
    /// close on abort. A `subscribe_sync` or `subscribe_sync_pending` listener is not waited for:
    /// keep the transport open until `end` for what it sends.
    fn connect(
        &self,
        document_id: String,
        completion: Arc<SyncConnectCompletion>,
        signal: Arc<SyncConnectSignal>,
    ) -> Result<(), HostError>;

    /// End what `connect` started, such as leaving a room or closing a socket (`SyncCleanup`).
    /// Called once, after a `connect` that finished, when the document closes or its open is
    /// rolled back; also when `connect` finishes after the close began. The close waits for
    /// `completion` up to its deadline (10 seconds for the whole close), and the `sync_*` members
    /// answer for the document until then, except for an `end` that comes because `connect`
    /// finished after the close began: the document is gone by then, and they answer `not-found`
    /// or `not-ready`. A failure or a throw is reported (`the sync cleanup of "<id>" failed`), and
    /// the document closes anyway.
    fn end(
        &self,
        document_id: String,
        completion: Arc<SyncConnectCompletion>,
    ) -> Result<(), HostError>;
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
    /// The connection's signal aborted. Called once; don't block. A throw is reported to
    /// `ViewerDelegate.report`.
    fn on_abort(&self) -> Result<(), HostError>;
}

/// Whether a connection is over (`SyncDocument.signal`). It aborts when setup fails or is
/// cancelled, and on close once the last edits have reached the document's listeners and every
/// `subscribe_sync_sends` send has been answered (or the close deadline passed), just before
/// `end`. It does not wait for what a `subscribe_sync` or `subscribe_sync_pending` listener sends.
#[derive(uniffi::Object)]
pub struct SyncConnectSignal {
    document_id: String,
    state: Mutex<SignalState>,
    delegate: Arc<dyn ViewerDelegate>,
    post: KernelPost,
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

    /// Call `listener` once, on the viewer's thread, when the signal aborts; when it already
    /// has, as soon as the viewer's thread gets to it. Not called if the viewer is gone.
    pub fn on_abort(self: Arc<Self>, listener: Arc<dyn SyncConnectAbortListener>) {
        let mut state = self.state.lock().unwrap();
        if state.aborted {
            drop(state);
            // Off the caller's thread: a throw reaches `ViewerDelegate.report`, which is called
            // on the viewer's thread only.
            let post = self.post.clone();
            post(Box::new(move || self.tell(&listener)));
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
        for listener in &listeners {
            self.tell(listener);
        }
    }

    fn tell(&self, listener: &Arc<dyn SyncConnectAbortListener>) {
        if let Err(error) = listener.on_abort() {
            let cause = Error::from(error).to_canonical();
            let id = &self.document_id;
            let message = format!("a sync abort listener of \"{id}\" failed");
            let error = plugin_error("operation-failed", "documents", message, Some(cause), None);
            self.delegate.report(ViewerError::from(error));
        }
    }
}

/// A connection the viewer's connector made: the document id, the engine's document, and the
/// client-order view `subscribe_sync_sends` listens through.
struct Held {
    id: String,
    doc: Rc<dyn DocumentHandle>,
    client: Option<ClientSyncView>,
}

/// The connections the viewer's connector holds: from `connect` until the open fails, `end`
/// answers or the document's close finishes. The kernel has no document for an id until its
/// connection is set up, nor after its close begins, so the `sync_*` members find these here.
/// On the kernel thread.
#[derive(Clone, Default)]
pub(crate) struct Connecting(Rc<RefCell<Vec<Held>>>);

impl Connecting {
    /// The engine's document a connection of `document_id` holds.
    pub fn get(&self, document_id: &str) -> Option<Rc<dyn DocumentHandle>> {
        self.0.borrow().iter().find(|held| held.id == document_id).map(|held| held.doc.clone())
    }

    /// The client-order view of the connection of `document_id`, when it has one.
    pub fn client(&self, document_id: &str) -> Option<ClientSyncView> {
        self.0.borrow().iter().find(|held| held.id == document_id).and_then(|h| h.client.clone())
    }

    fn insert(&self, held: Held) {
        let mut entries = self.0.borrow_mut();
        // A retry opens the same id again; the newest connection answers for it.
        entries.retain(|old| old.id != held.id);
        entries.push(held);
    }

    /// Forget `doc`, but not a later connection of the same id.
    fn remove(&self, document_id: &str, doc: &Rc<dyn DocumentHandle>) {
        self.0.borrow_mut().retain(|held| !(held.id == document_id && Rc::ptr_eq(&held.doc, doc)));
    }

    /// The close of `document_id` finished: whatever `end` still holds, its connection is over.
    /// Another document may have the id by then, but it connects only once this close is done
    /// (the kernel's `claim_id`), so an entry under the id is never its own.
    pub fn closed(&self, document_id: &str) {
        self.0.borrow_mut().retain(|held| held.id != document_id);
    }
}

/// A connection's view of `doc.sync`, as far as the connector needs it.
trait View: 'static {
    fn document(&self) -> &Rc<dyn DocumentHandle>;
    fn client(&self) -> Option<ClientSyncView>;
}

impl View for ClientSyncView {
    fn document(&self) -> &Rc<dyn DocumentHandle> {
        ClientSyncView::document(self)
    }
    fn client(&self) -> Option<ClientSyncView> {
        Some(self.clone())
    }
}

impl View for ServerSyncView {
    fn document(&self) -> &Rc<dyn DocumentHandle> {
        ServerSyncView::document(self)
    }
    fn client(&self) -> Option<ClientSyncView> {
        None
    }
}

/// What the connector adapter needs from the session.
pub(crate) struct ConnectorHost {
    pub post: KernelPost,
    pub connecting: Connecting,
    pub delegate: Arc<dyn ViewerDelegate>,
}

/// The kernel's `sync` of a `ViewerSyncConfig`: the order alone, or the order with a connection
/// that calls `connector`. On the kernel thread.
pub(crate) fn viewer_sync(config: ViewerSyncConfig, host: ConnectorHost) -> ViewerSync {
    let host = Rc::new(host);
    match (config.order, config.connector) {
        (SyncOrder::Client, None) => ViewerSync::Client,
        (SyncOrder::Server, None) => ViewerSync::Server,
        (SyncOrder::Client, Some(connector)) => {
            ViewerSync::ClientConnection(client_sync(connect_with(connector, host)))
        }
        (SyncOrder::Server, Some(connector)) => {
            ViewerSync::ServerConnection(server_sync(connect_with(connector, host)))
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
    host: Rc<ConnectorHost>,
) -> impl Fn(SyncDocument<V>) -> Result<Connected, Error> + 'static {
    move |document: SyncDocument<V>| {
        let SyncDocument { id, signal: lifetime, sync } = document;
        let doc = sync.document().clone();
        host.connecting.insert(Held { id: id.clone(), doc: doc.clone(), client: sync.client() });
        let connected = Rc::new(Cell::new(false));
        let signal = Arc::new(SyncConnectSignal {
            document_id: id.clone(),
            state: Mutex::default(),
            delegate: host.delegate.clone(),
            post: host.post.clone(),
        });
        {
            let (signal, connected, host) = (signal.clone(), connected.clone(), host.clone());
            let (id, doc) = (id.clone(), doc.clone());
            // The registration goes with the document's signal.
            let _ = lifetime.on_abort(Rc::new(move |_| {
                // A connection that never finished has no `end` to wait for.
                if !connected.get() {
                    host.connecting.remove(&id, &doc);
                }
                signal.abort();
            }));
        }
        let (answer, ready) = completion(&host.post, "a SyncConnector connect completion");
        // A throw fails the open, as a synchronous throw of `connect` does.
        connector.connect(id.clone(), answer, signal).map_err(Error::from)?;

        let (connector, host) = (connector.clone(), host.clone());
        let cleanup: SyncCleanup = Rc::new(move || {
            let (answer, ended) = completion(&host.post, "a SyncConnector end completion");
            if let Err(error) = connector.end(id.clone(), answer) {
                host.connecting.remove(&id, &doc);
                return Err(error.into());
            }
            // `end` may read the document a last time, until it answers.
            let (connecting, id, doc) = (host.connecting.clone(), id.clone(), doc.clone());
            ended.on_settle(move |_| connecting.remove(&id, &doc));
            Ok(Some(ended))
        });
        Ok(Connected::Later(ready.map(move |()| {
            connected.set(true);
            Ok(Some(cleanup))
        })))
    }
}

#[cfg(test)]
mod tests {
    use epdf_kernel::Unsubscribe;
    use epdf_kernel::engine::{DocumentSecurity, EngineCall};
    use serde_json::Value;

    use super::*;

    /// A handle nothing calls.
    struct Unused;
    impl DocumentHandle for Unused {
        fn id(&self) -> String {
            unreachable!()
        }
        fn is_local(&self) -> bool {
            unreachable!()
        }
        fn capabilities(&self) -> Value {
            unreachable!()
        }
        fn security(&self) -> Rc<dyn DocumentSecurity> {
            unreachable!()
        }
        fn has(&self, _: &str) -> bool {
            unreachable!()
        }
        fn call(&self, _: &str, _: Option<u32>, _: Vec<Value>) -> EngineCall<Value> {
            unreachable!()
        }
        fn page_index(&self, _: u32) -> Result<u32, Error> {
            unreachable!()
        }
        fn subscribe(&self, _: Rc<dyn Fn(&Value)>) -> Unsubscribe {
            unreachable!()
        }
    }

    /// `end` may never answer. A document opened again under the id while the
    /// first one closed already has its tab when that close finishes, and must
    /// not be answered by the old connection. Going by the id is safe: that
    /// document connects only once the close is done, which
    /// `finishes_the_edits_before_a_document_opened_again_under_the_id_connects`
    /// shows (`crates/epdf-kernel/tests/sync_connection.rs`).
    #[test]
    fn a_finished_close_forgets_its_connection_and_no_other() {
        let connecting = Connecting::default();
        for id in ["a", "b"] {
            connecting.insert(Held { id: id.into(), doc: Rc::new(Unused), client: None });
        }
        connecting.closed("a");
        assert!(connecting.get("a").is_none());
        assert!(connecting.get("b").is_some());
    }
}
