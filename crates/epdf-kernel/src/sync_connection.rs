//! Annotation sync for an open document (`packages/core/main/src/sync-connection.ts`): how an
//! app connects the engine's `doc.sync` to its own transport, once per open document.
//! [`client_sync`] and [`server_sync`] build the `sync` open option. The kernel waits for setup
//! before creating document plugins. On close, it stops subscriptions, waits for outstanding
//! sends, aborts the connection and runs cleanup.

use std::cell::{Cell, RefCell};
use std::fmt;
use std::rc::Rc;

use serde_json::Value;

use crate::engine::{DocumentHandle, EngineCall, SyncOrder};
use crate::error::{Error, plugin_error};
use crate::rt::{self, Promise};
use crate::signal::AbortSignal;
use crate::store::{Report, Unsubscribe};

/// `SyncCleanup`: ends what `connect` started, such as leaving a room or closing a socket.
/// `Ok(None)` is a plain return, `Ok(Some(p))` a returned promise, `Err` a throw.
pub type SyncCleanup = Rc<dyn Fn() -> Result<Option<Promise<()>>, Error>>;

/// What `connect` returned: `SyncCleanup | void` at once, or a promise of one.
pub enum Connected {
    /// A plain return: the document opens without waiting.
    Now(Option<SyncCleanup>),
    /// A returned promise: the document stays loading until it resolves.
    Later(Promise<Option<SyncCleanup>>),
}

/// `SyncConnect<Sync>`: connects the app's transport before the viewer creates document plugins.
/// The document stays loading until the callback returns or its promise resolves, so wait only
/// for the initial setup. A promise that waits for a message loop to end, or for the document to
/// open (`documents.onOpened`, a document plugin), never resolves. Throwing (`Err`) or rejecting
/// fails the open. The viewer runs any returned cleanup once when the connection ends.
pub type SyncConnect<Sync> = Rc<dyn Fn(SyncDocument<Sync>) -> Result<Connected, Error>>;

/// `SyncDocument<Sync>`: the open document a connection is for.
#[derive(Clone)]
pub struct SyncDocument<Sync> {
    /// The document's id, as `documents.list()` gives it.
    pub id: String,
    /// Aborts when setup fails or is cancelled. On a normal close, the viewer lets outgoing
    /// handlers finish first, up to the close deadline, then aborts before running cleanup.
    pub signal: AbortSignal,
    /// The engine's `doc.sync` of this document: the same members, the same answers and the
    /// same errors. What a handler given to it returns is waited for when the document closes,
    /// and a handler that fails is reported to the kernel's `report`.
    pub sync: Sync,
}

/// A handler as `doc.sync.onChange` takes it: the `SyncChange` as JSON. A returned promise is
/// waited for when the document closes.
pub type SyncChangeHandler = Rc<dyn Fn(&Value) -> Result<Option<Promise<()>>, Error>>;
/// A handler as `doc.sync.onPending` takes it. A returned promise is waited for when the
/// document closes.
pub type SyncPendingHandler = Rc<dyn Fn() -> Result<Option<Promise<()>>, Error>>;

/// A connection: an order with the app's `connect`. `ClientSyncConnection` and
/// `ServerSyncConnection` in the TypeScript; `Sync` is the view `connect` gets. Each
/// [`client_sync`] or [`server_sync`] call is a connection of its own, as each object is in
/// the TypeScript, whatever function it was given.
pub struct SyncConnection<Sync>(Rc<ConnectOf<Sync>>);

enum ConnectOf<Sync> {
    Given(SyncConnect<Sync>),
    /// `createSyncFollower`'s getter: the `connect` is read when a document starts to open.
    Latest(Rc<dyn Fn() -> SyncConnect<Sync>>),
}

impl<Sync> Clone for SyncConnection<Sync> {
    fn clone(&self) -> Self {
        SyncConnection(self.0.clone())
    }
}

impl<Sync: 'static> SyncConnection<Sync> {
    fn given(connect: SyncConnect<Sync>) -> Self {
        SyncConnection(Rc::new(ConnectOf::Given(connect)))
    }

    /// A connection whose `connect` is whatever `latest` answers when a document starts to
    /// open, as the one `createSyncFollower()` answers with. A document keeps the `connect` it
    /// reads then ([`sync_at_open`]), so what `latest` answers later is for the documents
    /// opened later.
    pub fn following(latest: impl Fn() -> SyncConnect<Sync> + 'static) -> Self {
        SyncConnection(Rc::new(ConnectOf::Latest(Rc::new(latest))))
    }

    /// `connection.connect`.
    pub fn connect(&self) -> SyncConnect<Sync> {
        match &*self.0 {
            ConnectOf::Given(connect) => connect.clone(),
            ConnectOf::Latest(latest) => latest(),
        }
    }

    /// `a === b`: the same connection.
    pub fn same(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }

    fn key(&self) -> *const () {
        Rc::as_ptr(&self.0) as *const ()
    }
}

/// `ClientSyncConnection`: a document opened with `sync: 'client'`, and how the app connects it.
pub type ClientSyncConnection = SyncConnection<ClientSyncView>;
/// `ServerSyncConnection`: a document opened with `sync: 'server'`, and how the app connects it.
pub type ServerSyncConnection = SyncConnection<ServerSyncView>;

/// `clientSync(connect)`: open with `sync: 'client'`, and connect each open document with
/// `connect`.
pub fn client_sync(
    connect: impl Fn(SyncDocument<ClientSyncView>) -> Result<Connected, Error> + 'static,
) -> ClientSyncConnection {
    SyncConnection::given(Rc::new(connect))
}

/// `serverSync(connect)`: open with `sync: 'server'`, and connect each open document with
/// `connect`.
pub fn server_sync(
    connect: impl Fn(SyncDocument<ServerSyncView>) -> Result<Connected, Error> + 'static,
) -> ServerSyncConnection {
    SyncConnection::given(Rc::new(connect))
}

/// `ViewerSync`: the `sync` option of an open, the engine's order alone, an order with the
/// app's connection ([`client_sync`], [`server_sync`]), or `null` for none.
/// `'client' | 'server' | ClientSyncConnection | ServerSyncConnection | null` in the TypeScript.
#[derive(Clone)]
pub enum ViewerSync {
    /// `null`: no sync. A document's own turns the viewer's off.
    None,
    /// `'client'`: each device orders its own edits.
    Client,
    /// `'server'`: a server orders every edit.
    Server,
    /// `clientSync(connect)`: client order, connected by the app.
    ClientConnection(ClientSyncConnection),
    /// `serverSync(connect)`: server order, connected by the app.
    ServerConnection(ServerSyncConnection),
}

/// Orders by value, connections by identity (`Object.is`).
impl PartialEq for ViewerSync {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (ViewerSync::None, ViewerSync::None)
            | (ViewerSync::Client, ViewerSync::Client)
            | (ViewerSync::Server, ViewerSync::Server) => true,
            (ViewerSync::ClientConnection(a), ViewerSync::ClientConnection(b)) => a.same(b),
            (ViewerSync::ServerConnection(a), ViewerSync::ServerConnection(b)) => a.same(b),
            _ => false,
        }
    }
}

impl fmt::Debug for ViewerSync {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ViewerSync::None => f.write_str("None"),
            ViewerSync::Client => f.write_str("Client"),
            ViewerSync::Server => f.write_str("Server"),
            ViewerSync::ClientConnection(c) => write!(f, "ClientConnection({:p})", c.key()),
            ViewerSync::ServerConnection(c) => write!(f, "ServerConnection({:p})", c.key()),
        }
    }
}

impl ViewerSync {
    /// The TypeScript value of `sync`: `null`, `"client"` or `"server"`; `None` for any other.
    pub fn from_json(value: &Value) -> Option<ViewerSync> {
        match value {
            Value::Null => Some(ViewerSync::None),
            Value::String(order) if order == "client" => Some(ViewerSync::Client),
            Value::String(order) if order == "server" => Some(ViewerSync::Server),
            _ => None,
        }
    }

    /// `syncOrderOf(sync)`: the engine's `sync` open option, the order alone.
    pub fn order(&self) -> Value {
        match self {
            ViewerSync::None => Value::Null,
            ViewerSync::Client | ViewerSync::ClientConnection(_) => "client".into(),
            ViewerSync::Server | ViewerSync::ServerConnection(_) => "server".into(),
        }
    }

    /// `syncConnectionOf(sync)`: whether this carries a connection, not a plain order or none.
    pub fn is_connection(&self) -> bool {
        matches!(self, ViewerSync::ClientConnection(_) | ViewerSync::ServerConnection(_))
    }

    /// The identity of a connection, for the kernel's settings table.
    pub(crate) fn connection_key(&self) -> Option<*const ()> {
        match self {
            ViewerSync::ClientConnection(c) => Some(c.key()),
            ViewerSync::ServerConnection(c) => Some(c.key()),
            _ => None,
        }
    }
}

/// `syncOrderOf(sync)` of a `sync` as JSON carries it: a connection gives its `order`; any other
/// value goes to the engine as it is, which answers one it doesn't know. `None` is `undefined`:
/// a connection without an order.
pub(crate) fn sync_order_of(sync: &Value) -> Option<Value> {
    match sync {
        Value::Object(connection) => connection.get("order").cloned(),
        other => Some(other.clone()),
    }
}

/// `syncAtOpen(sync)`: `sync` as a document keeps it from the moment it starts to open. A
/// connection's `connect` is read here, once: the document is connected by it when it is open,
/// after a download or a password too, whatever the app gives meanwhile. So who a document acts
/// for and how it is connected are of one moment.
pub fn sync_at_open(sync: Option<ViewerSync>) -> Option<ViewerSync> {
    match sync {
        Some(ViewerSync::ClientConnection(c)) => {
            Some(ViewerSync::ClientConnection(SyncConnection::given(c.connect())))
        }
        Some(ViewerSync::ServerConnection(c)) => {
            Some(ViewerSync::ServerConnection(SyncConnection::given(c.connect())))
        }
        other => other,
    }
}

/// `tracksSync(doc)`: whether `doc` tracks annotation records, a local engine's document
/// opened with `sync`.
pub(crate) fn tracks_sync(doc: &dyn DocumentHandle) -> bool {
    doc.is_local() && doc.sync_order().is_some()
}

/// The watched form of each app function a live subscription was given, with how many live
/// subscriptions share it. The TypeScript keeps forms in a `WeakMap` keyed by the handler, so a
/// form goes once the app drops its handler. Rust has no weak map, so a form goes when the last
/// subscription that uses it stops, and while one lives the same handler gets the same form.
struct Forms<H: ?Sized, F: ?Sized>(RefCell<Vec<(Rc<H>, Rc<F>, usize)>>);

impl<H: ?Sized, F: ?Sized> Default for Forms<H, F> {
    fn default() -> Self {
        Forms(RefCell::new(Vec::new()))
    }
}

impl<H: ?Sized, F: ?Sized> Forms<H, F> {
    /// The form of `handler`, held once more: the form it has, or `make`'s.
    fn hold(&self, handler: &Rc<H>, make: impl FnOnce() -> Rc<F>) -> Rc<F> {
        if let Some((_, form, holds)) =
            self.0.borrow_mut().iter_mut().find(|(each, _, _)| Rc::ptr_eq(each, handler))
        {
            *holds += 1;
            return form.clone();
        }
        let form = make();
        self.0.borrow_mut().push((handler.clone(), form.clone(), 1));
        form
    }

    /// One hold of `handler`'s form let go of; the last one drops the form.
    fn release(&self, handler: &Rc<H>) {
        let mut forms = self.0.borrow_mut();
        let Some(at) = forms.iter().position(|(each, _, _)| Rc::ptr_eq(each, handler)) else {
            return;
        };
        forms[at].2 -= 1;
        if forms[at].2 == 0 {
            let gone = forms.swap_remove(at);
            drop(forms);
            // The form can hold what the app's handler captured: dropped outside the borrow.
            drop(gone);
        }
    }
}

/// What one connection shares with the views it hands out: what its handlers returned, the
/// watched form of each app function, and the subscriptions the app has not stopped itself.
struct Watch {
    document_id: String,
    report: Report,
    /// What the handlers returned that has not settled yet.
    running: RefCell<Vec<(u64, Promise<()>)>>,
    /// The engine tells handlers apart by function, so each app function has one watched form.
    change_forms: Forms<dyn Fn(&Value) -> Result<Option<Promise<()>>, Error>, dyn Fn(&Value)>,
    pending_forms: Forms<dyn Fn() -> Result<Option<Promise<()>>, Error>, dyn Fn()>,
    /// The subscriptions the app has not stopped itself. Each stop lets go of its form too.
    stops: RefCell<Vec<(u64, Unsubscribe)>>,
    stopped: Cell<bool>,
    next: Cell<u64>,
}

impl Watch {
    fn next_id(&self) -> u64 {
        let id = self.next.get();
        self.next.set(id + 1);
        id
    }

    /// `failed(what)(cause)`.
    fn failed(&self, what: &str, cause: &Error) {
        (self.report)(&plugin_error(
            "operation-failed",
            "documents",
            format!("{what} of \"{}\" failed", self.document_id),
            Some(cause.to_canonical()),
            None,
        ));
    }

    /// `closedWhile(what)`.
    fn closed_while(&self, what: &str) {
        (self.report)(&plugin_error(
            "operation-failed",
            "documents",
            format!("\"{}\" closed while {what}", self.document_id),
            None,
            None,
        ));
    }

    /// The body of a watched form: a throw is reported, a returned promise is waited for at
    /// close and its rejection reported. Nothing is told to the engine.
    fn watch(self: &Rc<Self>, returned: Result<Option<Promise<()>>, Error>) {
        let returned = match returned {
            Err(error) => return self.failed("a sync handler", &error),
            Ok(None) => return,
            Ok(Some(returned)) => returned,
        };
        let id = self.next_id();
        let watch = Rc::downgrade(self);
        // `Promise.resolve(returned).catch(failed).finally(() => running.delete(settled))`
        let settled = Promise::spawn(async move {
            let failure = returned.reaction().await.err();
            if let (Some(error), Some(watch)) = (&failure, watch.upgrade()) {
                watch.failed("a sync handler", error);
            }
            rt::tick().await;
            if let Some(watch) = watch.upgrade() {
                watch.running.borrow_mut().retain(|(each, _)| *each != id);
            }
            // `.finally` settles through `Promise.resolve(onFinally()).then(..)`.
            rt::tick().await;
            rt::tick().await;
            Ok(())
        });
        self.running.borrow_mut().push((id, settled));
    }

    /// `watched(handler)` of an `onChange` handler, held for one subscription.
    fn hold_change_form(self: &Rc<Self>, handler: &SyncChangeHandler) -> Rc<dyn Fn(&Value)> {
        self.change_forms.hold(handler, || {
            let watch = Rc::downgrade(self);
            let app = handler.clone();
            Rc::new(move |change: &Value| {
                let returned = app(change);
                if let Some(watch) = watch.upgrade() {
                    watch.watch(returned);
                }
            })
        })
    }

    /// `watched(handler)` of an `onPending` handler, held for one subscription.
    fn hold_pending_form(self: &Rc<Self>, handler: &SyncPendingHandler) -> Rc<dyn Fn()> {
        self.pending_forms.hold(handler, || {
            let watch = Rc::downgrade(self);
            let app = handler.clone();
            Rc::new(move || {
                let returned = app();
                if let Some(watch) = watch.upgrade() {
                    watch.watch(returned);
                }
            })
        })
    }

    /// `listen(subscribe)`: once the connection stopped, a stop that does nothing. `subscribe`
    /// holds the handler's form and answers the engine's stop with what lets go of the form;
    /// the stop runs both once, whether the app or the close calls it first.
    fn listen(
        self: &Rc<Self>,
        subscribe: impl FnOnce() -> (Result<Unsubscribe, Error>, Box<dyn FnOnce()>),
    ) -> Result<Unsubscribe, Error> {
        if self.stopped.get() {
            return Ok(Unsubscribe::noop());
        }
        let (stop_engine, release) = subscribe();
        let stop_engine = match stop_engine {
            Ok(stop_engine) => stop_engine,
            Err(error) => {
                release();
                return Err(error);
            }
        };
        let stop = Unsubscribe::new(move || {
            stop_engine.call();
            release();
        });
        let id = self.next_id();
        self.stops.borrow_mut().push((id, stop.clone()));
        let watch = Rc::downgrade(self);
        Ok(Unsubscribe::new(move || {
            if let Some(watch) = watch.upgrade() {
                watch.stops.borrow_mut().retain(|(each, _)| *each != id);
            }
            stop.call();
        }))
    }

    /// `finishHandlers()`: a handler started by a handler is waited for too.
    fn finish_handlers(self: &Rc<Self>) -> Promise<()> {
        let watch = self.clone();
        Promise::spawn(async move {
            loop {
                let running: Vec<Promise<()>> =
                    watch.running.borrow().iter().map(|(_, p)| p.clone()).collect();
                if running.is_empty() {
                    return Ok(());
                }
                crate::kernel::all_settled(running).await;
            }
        })
    }
}

/// `doc.sync` of a client-order document as a connection hands it to the app
/// (`ClientDocumentSync`): every member but `on_change` is the engine's own.
#[derive(Clone)]
pub struct ClientSyncView {
    doc: Rc<dyn DocumentHandle>,
    watch: Rc<Watch>,
}

/// `doc.sync` of a server-order document as a connection hands it to the app
/// (`ServerDocumentSync`): every member but `on_pending` is the engine's own.
#[derive(Clone)]
pub struct ServerSyncView {
    doc: Rc<dyn DocumentHandle>,
    watch: Rc<Watch>,
}

fn apply_args(change: Value, options: Option<Value>) -> Vec<Value> {
    let mut args = vec![change];
    args.extend(options);
    args
}

impl ClientSyncView {
    /// `'client'`.
    pub fn order(&self) -> SyncOrder {
        SyncOrder::Client
    }
    /// The engine's document this view forwards to: for a host whose app reaches `doc.sync` by
    /// document id while the connection sets up, before the kernel hands the document out.
    pub fn document(&self) -> &Rc<dyn DocumentHandle> {
        &self.doc
    }
    /// `snapshot()`.
    pub fn snapshot(&self) -> EngineCall<Value> {
        self.doc.call("sync.snapshot", None, Vec::new())
    }
    /// `keyOf(ref)`.
    pub fn key_of(&self, annotation: Value) -> EngineCall<Value> {
        self.doc.call("sync.keyOf", None, vec![annotation])
    }
    /// `refOf(key)`.
    pub fn ref_of(&self, key: Value) -> EngineCall<Value> {
        self.doc.call("sync.refOf", None, vec![key])
    }
    /// `apply(change, options)`.
    pub fn apply(&self, change: Value, options: Option<Value>) -> EngineCall<Value> {
        self.doc.call("sync.apply", None, apply_args(change, options))
    }
    /// `onChange(handler)`: the engine's subscription, through the handler's watched form.
    /// Answers the stop; `Err` is the engine's refusal. The same handler given twice is one
    /// handler to the engine.
    pub fn on_change(&self, handler: SyncChangeHandler) -> Result<Unsubscribe, Error> {
        let doc = self.doc.clone();
        let watch = self.watch.clone();
        self.watch.listen(move || {
            let stop = doc.on_sync_change(watch.hold_change_form(&handler));
            let watch = Rc::downgrade(&watch);
            let release = move || {
                if let Some(watch) = watch.upgrade() {
                    watch.change_forms.release(&handler);
                }
            };
            (stop, Box::new(release))
        })
    }
}

impl ServerSyncView {
    /// `'server'`.
    pub fn order(&self) -> SyncOrder {
        SyncOrder::Server
    }
    /// The engine's document this view forwards to: for a host whose app reaches `doc.sync` by
    /// document id while the connection sets up, before the kernel hands the document out.
    pub fn document(&self) -> &Rc<dyn DocumentHandle> {
        &self.doc
    }
    /// `recovery`, read from the engine each time.
    pub fn recovery(&self) -> Value {
        self.doc.sync_recovery()
    }
    /// `snapshot()`.
    pub fn snapshot(&self) -> EngineCall<Value> {
        self.doc.call("sync.snapshot", None, Vec::new())
    }
    /// `keyOf(ref)`.
    pub fn key_of(&self, annotation: Value) -> EngineCall<Value> {
        self.doc.call("sync.keyOf", None, vec![annotation])
    }
    /// `refOf(key)`.
    pub fn ref_of(&self, key: Value) -> EngineCall<Value> {
        self.doc.call("sync.refOf", None, vec![key])
    }
    /// `apply(change, options)`.
    pub fn apply(&self, change: Value, options: Option<Value>) -> EngineCall<Value> {
        self.doc.call("sync.apply", None, apply_args(change, options))
    }
    /// `onPending(handler)`: the engine's subscription, through the handler's watched form.
    /// Answers the stop; `Err` is the engine's refusal.
    pub fn on_pending(&self, handler: SyncPendingHandler) -> Result<Unsubscribe, Error> {
        let doc = self.doc.clone();
        let watch = self.watch.clone();
        self.watch.listen(move || {
            let stop = doc.on_sync_pending(watch.hold_pending_form(&handler));
            let watch = Rc::downgrade(&watch);
            let release = move || {
                if let Some(watch) = watch.upgrade() {
                    watch.pending_forms.release(&handler);
                }
            };
            (stop, Box::new(release))
        })
    }
    /// `pending()`.
    pub fn pending(&self) -> EngineCall<Value> {
        self.doc.call("sync.pending", None, Vec::new())
    }
    /// `answer(answer)`.
    pub fn answer(&self, answer: Value) -> EngineCall<Value> {
        self.doc.call("sync.answer", None, vec![answer])
    }
}

/// `OpenSyncConnection`: one open document's connection, from `connect` to the end of its
/// close.
pub(crate) struct OpenSyncConnection {
    /// The initial changes to await before creating plugins, or `None` to open immediately.
    pub ready: Option<Promise<()>>,
    watch: Rc<Watch>,
    lifetime: AbortSignal,
    cleanup: Rc<RefCell<Option<SyncCleanup>>>,
    connected: Rc<Cell<bool>>,
    ending: RefCell<Option<Promise<()>>>,
}

impl OpenSyncConnection {
    /// `runCleanup()`: the cleanup, awaited, its failure reported.
    fn run_cleanup(watch: Rc<Watch>, cleanup: Option<SyncCleanup>) -> Promise<()> {
        Promise::spawn(async move {
            match cleanup.map(|cleanup| cleanup()) {
                // `await cleanup?.()` of nothing, or of a plain return.
                None | Some(Ok(None)) => rt::tick().await,
                Some(Ok(Some(cleaned))) => {
                    if let Err(error) = cleaned.await {
                        watch.failed("the sync cleanup", &error);
                    }
                }
                Some(Err(error)) => watch.failed("the sync cleanup", &error),
            }
            Ok(())
        })
    }

    /// `end(deadline, finishSends)`: only an open document finishes sends. Cancelling setup
    /// releases the transport even if a handler is waiting for the connection. Cleanup runs
    /// even after the deadline. Every call answers the first call's promise.
    pub fn end(&self, deadline: &AbortSignal, finish_sends: bool) -> Promise<()> {
        if let Some(ending) = self.ending.borrow().clone() {
            return ending;
        }
        let watch = self.watch.clone();
        let lifetime = self.lifetime.clone();
        let cleanup = self.cleanup.clone();
        let connected = self.connected.clone();
        let ready = self.ready.clone();
        let deadline = deadline.clone();
        let ending = Promise::spawn(async move {
            // Nothing new is listened for. The engine still hands over a write asked for before.
            watch.stopped.set(true);
            let stops = std::mem::take(&mut *watch.stops.borrow_mut());
            for (_, stop) in stops {
                stop.call();
            }
            if !connected.get() {
                // Setup can ignore cancellation. Release anything it eventually returns without
                // holding the tab open. The open already owns any rejection.
                lifetime.abort(Error::dom_abort());
                if let Some(ready) = ready {
                    // `void ready?.then(runCleanup, () => {})`
                    rt::spawn(async move {
                        if ready.reaction().await.is_ok() {
                            let cleanup = cleanup.borrow().clone();
                            let _ = Self::run_cleanup(watch, cleanup).await;
                        }
                    });
                }
                return Ok(());
            }

            if finish_sends
                && !watch.running.borrow().is_empty()
                && !before(&deadline, watch.finish_handlers()).await?
            {
                watch.closed_while("a sync handler was still running");
            }

            // An app may close the transport on abort. Keep it alive for the last sends.
            lifetime.abort(Error::dom_abort());
            let cleaned = Self::run_cleanup(watch.clone(), cleanup.borrow().clone());
            if !deadline.aborted() && !before(&deadline, cleaned).await? {
                watch.closed_while("its sync cleanup was still running");
            }
            Ok(())
        });
        *self.ending.borrow_mut() = Some(ending.clone());
        ending
    }
}

/// `connectSync({ connection, doc, documentId, report })`: connect `doc` as `connection` says,
/// when it tracks records in that order. `None` when it does not: a document of an engine
/// without `doc.sync` opens unconnected, and that engine says so.
pub(crate) fn connect_sync(
    connection: &ViewerSync,
    doc: &Rc<dyn DocumentHandle>,
    document_id: &str,
    report: Report,
) -> Option<OpenSyncConnection> {
    let order = if doc.is_local() { doc.sync_order() } else { None };
    let lifetime = AbortSignal::new();
    let watch = Rc::new(Watch {
        document_id: document_id.to_string(),
        report,
        running: RefCell::new(Vec::new()),
        change_forms: Forms::default(),
        pending_forms: Forms::default(),
        stops: RefCell::new(Vec::new()),
        stopped: Cell::new(false),
        next: Cell::new(0),
    });
    let id = document_id.to_string();
    let signal = lifetime.clone();
    let connect: Box<dyn FnOnce() -> Result<Connected, Error>> = match connection {
        ViewerSync::ClientConnection(connection) => {
            if order != Some(SyncOrder::Client) {
                return None;
            }
            let connect = connection.connect();
            let sync = ClientSyncView { doc: doc.clone(), watch: watch.clone() };
            Box::new(move || connect(SyncDocument { id, signal, sync }))
        }
        ViewerSync::ServerConnection(connection) => {
            if order != Some(SyncOrder::Server) {
                return None;
            }
            let connect = connection.connect();
            let sync = ServerSyncView { doc: doc.clone(), watch: watch.clone() };
            Box::new(move || connect(SyncDocument { id, signal, sync }))
        }
        _ => return None,
    };

    let cleanup: Rc<RefCell<Option<SyncCleanup>>> = Rc::default();
    let connected = Rc::new(Cell::new(false));
    // `accept(result)`. The TypeScript's refusal of a result that is no function cannot
    // happen to a typed `SyncCleanup`.
    let accept = {
        let (cleanup, connected) = (cleanup.clone(), connected.clone());
        move |result: Option<SyncCleanup>| {
            *cleanup.borrow_mut() = result;
            connected.set(true);
        }
    };

    // Keep synchronous setup in the opening call. Both kinds of failure go through the
    // kernel's open rollback, which owns the connection even when setup throws.
    let ready = match connect() {
        Ok(Connected::Now(result)) => {
            accept(result);
            None
        }
        // `Promise.resolve(result).then(accept)`
        Ok(Connected::Later(result)) => Some(result.map(move |result| {
            accept(result);
            Ok(())
        })),
        Err(error) => Some(Promise::rejected(error)),
    };
    Some(OpenSyncConnection {
        ready,
        watch,
        lifetime,
        cleanup,
        connected,
        ending: RefCell::new(None),
    })
}

/// `before(deadline, work)`: true once `work` settles; false when `deadline` aborts first.
fn before(deadline: &AbortSignal, work: Promise<()>) -> Promise<bool> {
    if deadline.aborted() {
        return Promise::resolved(false);
    }
    let (answer, resolver) = Promise::pending();
    let late = resolver.clone();
    let listener = deadline.on_abort(Rc::new(move |_| late.resolve(false)));
    let deadline = deadline.clone();
    // `void work.finally(() => { ...; resolve(true) })`
    rt::spawn(async move {
        let _ = work.reaction().await;
        deadline.remove(listener);
        resolver.resolve(true);
    });
    answer
}

/// The member that names a connection in the kernel's JSON settings.
const CONNECTION_HANDLE: &str = "$syncConnection";

/// The viewer's connections, by handle. The kernel keeps its settings as one JSON value, so a
/// connection is stored as `{"order": "client", "$syncConnection": n}` into this table, as a
/// plugin stores a loader (`crates/plugins/i18n/src/settings.rs`). The same connection reads
/// back as the same value, so giving the viewer the connection it has changes nothing, as the
/// TypeScript's `Object.is` decides; another connection is a change of `sync`.
#[derive(Default)]
pub(crate) struct SyncConnections {
    entries: RefCell<Vec<(u64, ViewerSync)>>,
    next: Cell<u64>,
    write_depth: Cell<usize>,
}

impl SyncConnections {
    /// `sync` as the settings hold it: an order or `null` as it is, a connection by handle.
    pub fn to_json(&self, sync: &ViewerSync) -> Value {
        let Some(key) = sync.connection_key() else { return sync.order() };
        let found = self
            .entries
            .borrow()
            .iter()
            .find(|(_, held)| held.connection_key() == Some(key))
            .map(|(n, _)| *n);
        let n = found.unwrap_or_else(|| {
            let n = self.next.get();
            self.next.set(n + 1);
            self.entries.borrow_mut().push((n, sync.clone()));
            n
        });
        serde_json::json!({ "order": sync.order(), CONNECTION_HANDLE: n })
    }

    /// The `sync` a settings value holds: `None` for one that is neither an order, `null`,
    /// nor a connection of this table.
    pub fn of_json(&self, value: &Value) -> Option<ViewerSync> {
        if let Some(n) = value.get(CONNECTION_HANDLE).and_then(Value::as_u64) {
            return self.entries.borrow().iter().find(|(m, _)| *m == n).map(|(_, s)| s.clone());
        }
        ViewerSync::from_json(value)
    }

    /// Run a settings write, then drop the connections neither the registered settings nor the
    /// current ones name. A write that a settings listener makes inside another waits for the
    /// outer one, so every listener of the outer event can still read its connection.
    pub fn write(&self, settings: &crate::settings::Settings, write: impl FnOnce()) {
        self.write_depth.set(self.write_depth.get() + 1);
        write();
        let depth = self.write_depth.get() - 1;
        self.write_depth.set(depth);
        if depth == 0 {
            let named = settings.named_handles(CONNECTION_HANDLE);
            // Dropping a connection can release what its `connect` holds.
            let removed: Vec<_> =
                self.entries.borrow_mut().extract_if(.., |(n, _)| !named.contains(n)).collect();
            drop(removed);
        }
    }
}
