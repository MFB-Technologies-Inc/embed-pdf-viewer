//! `kernel.ts`: assemble a kernel from an engine and plugins.
//!
//! The structure follows the TypeScript function for function, including
//! where it awaits, because the vectors record the order things happen in
//! and an extra or missing turn reorders two documents opening at once.
//!
//!   plan_plugins       validate dependencies, order them
//!   resolve            workspace singletons, or per-document instances built lazily
//!   document lifecycle one Session per document: transactional open
//!                      (publish last), one idempotent close for every phase
//!   start / destroy    an explicit status machine; destroy closes everything
//!
//! The kernel closes every handle it opened. It never destroys the engine:
//! the caller handed that in.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::sync::LazyLock;

use serde_json::Value;

use crate::action::{Action, CoreAction};
use crate::app_functions::{
    AppFunction, AppFunctionName, AppFunctions, FunctionHandles, ViewerFunctions, printer_now,
};
use crate::cancellable::cancellable;
use crate::engine::{DocumentHandle, Engine, EngineCall};
use crate::error::{Error, to_plugin_error};
use crate::event_hook::EventHookSource;
use crate::fetch::{HostFetch, fetch_url_source, is_url_source};
use crate::geometry::PageRef;
use crate::plan::{PluginPlan, plan_plugins};
use crate::platform::{
    HostPlatform, PLATFORM, PlatformCapability, SaveFile, SaveFileContext, SaveFileKind,
    SaveOutcome, SavedFile, hand_over,
};
use crate::plugin::{
    AnyPlugin, ConnectFn, ControllerContext, EffectContext, PluginContext, PluginDef, Services,
    SessionView, slice_key,
};
use crate::print::{
    HostPrinter, PRINT_HIGH, PRINT_PDF, PRINT_STANDARD, PreparedPrint, PrintOptions, PrintProgress,
    PrintQuality, PrintSheet, StageOptions, StagedPrint,
};
use crate::rt::{self, Promise};
use crate::save::{
    HandOver, MadeFiles, SaveFollowUp, SaveOptions, pdf_name_of, run_save_follow_ups,
};
use crate::scope::{Scope, cancelled, is_cancelled};
use crate::shared_by_key::SharedByKey;
use crate::signal::AbortSignal;
use crate::store::{Report, SliceLease, Store, Unsubscribe};
use crate::sync_connection::{
    OpenSyncConnection, ViewerSync, connect_sync, sync_at_open, sync_order_of, tracks_sync,
};
use crate::token::{AnyToken, Token};
use crate::types::*;

/// How long the close of a document that tracks annotation records waits, in
/// all, for its edits to be finished and for the app's sync handlers and
/// cleanup.
const SYNC_CLOSE_WAIT_MS: f64 = 10_000.0;

/// The built-in token for the document registry.
pub static DOCUMENTS: LazyLock<Token<Documents>> = LazyLock::new(|| Token::new("documents"));

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KernelStatus {
    Created,
    Starting,
    Started,
    Failed,
    Destroying,
    Destroyed,
}

impl KernelStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            KernelStatus::Created => "created",
            KernelStatus::Starting => "starting",
            KernelStatus::Started => "started",
            KernelStatus::Failed => "failed",
            KernelStatus::Destroying => "destroying",
            KernelStatus::Destroyed => "destroyed",
        }
    }
}

/// A session's phase:
///
///   opening: resolving the source, waiting for the id's previous document to close,
///            opening the engine document or connecting sync
///   locked:  parked on a password; the scope already owns handle.close
///   bringup: creating document state and connecting plugins before publication
///   ready:   committed; the only phase adapters resolve capabilities in
///   error:   open failed after the slot was reserved; resources disposed
///   closing: close() won; unpublished, joining the operation, disposing; another
///            document may take the id
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Opening,
    Locked,
    Bringup,
    Ready,
    Error,
    Closing,
}

/// What `documents.open()` accepts: an input, or a thunk producing one under
/// the loading tab. The thunk gets the session's cancellation signal.
#[derive(Clone)]
pub enum OpenSource {
    Input(Value),
    Thunk(Rc<dyn Fn(AbortSignal) -> Result<Promise<Value>, Error>>),
}

/// `OpenDocumentOptions`: `activate`, `name` and `sync` are the kernel's;
/// the rest go to the engine as they are.
#[derive(Clone, Debug, Default)]
pub struct OpenOptions {
    pub activate: Option<bool>,
    pub name: Option<String>,
    /// `sync`: how the document's annotation changes are tracked as records.
    /// Left out (`None`), the document takes the viewer's `sync`
    /// (`kernel.get_settings()["sync"]`); `Some(ViewerSync::None)` is `null`,
    /// for none, even when the viewer has one. The local engine only. The
    /// engine gets the order. A `sync` member of `engine` is the document's
    /// own too, as the TypeScript object gives it; this one wins over it.
    pub sync: Option<ViewerSync>,
    /// Everything else, as a JSON object (password, scope, identity, ...).
    pub engine: serde_json::Map<String, Value>,
}

impl OpenOptions {
    /// Split a TypeScript options object into the kernel's three members and
    /// the engine's rest. A `sync` that is no order stays in `engine`.
    pub fn from_json(value: &Value) -> Self {
        let mut engine = value.as_object().cloned().unwrap_or_default();
        // An `undefined` member is no member once the engine reads it.
        engine.retain(|_, member| !crate::is_undefined(member));
        // `shift_remove`: the engine reads the rest in the order given.
        let activate = engine.shift_remove("activate").and_then(|v| v.as_bool());
        let name = engine.shift_remove("name").and_then(|v| v.as_str().map(str::to_string));
        let sync = engine.get("sync").and_then(ViewerSync::from_json);
        if sync.is_some() {
            engine.shift_remove("sync");
        }
        // The engine's open takes no signal.
        engine.shift_remove("signal");
        OpenOptions { activate, name, sync, engine }
    }
}

/// One boot document for `openAll`.
pub struct InitialDocument {
    pub source: OpenSource,
    pub active: bool,
    pub options: OpenOptions,
}

pub struct KernelOptions {
    pub report: Option<Report>,
    /// Observe every plugin dispatch, with its slice key, before the reducer
    /// runs. For devtools and the conformance harness.
    pub on_dispatch: Option<Rc<dyn Fn(&str, &dyn Action)>>,
    /// Once a session finishes closing, drop its capabilities and connectors
    /// so nothing keeps their context (and the session) alive past the
    /// close. On by default: each context holds its session, so with this
    /// off a closed session and its capabilities keep each other alive past
    /// the kernel.
    pub release_closed_sessions: bool,
    /// The host's print dialog: where `documents.print()` sends the pages.
    /// Without one, nothing prints (`can_print()` is false).
    pub printer: Option<Rc<dyn HostPrinter>>,
    /// How a `{ kind: 'url' }` source downloads (`createKernel`'s `fetch`),
    /// called with the URL and the document's cancel signal, and again on
    /// `retry()`. Without one, a URL source fails `unsupported`: a native
    /// kernel has no global `fetch` to fall back on.
    pub fetch: Option<Rc<dyn HostFetch>>,
    /// The host's way out of the viewer: which addresses a document may open, and how it opens
    /// one, saves a file, asks the user for one and shows a message. Without one no address
    /// opens, no message shows, and nobody saves or picks files except the app's own functions.
    pub platform: Option<Rc<dyn HostPlatform>>,
    /// The app's own functions, registered with the viewer's settings (`createKernel({ settings:
    /// { openUri } })`). One given here replaces that member of the registered settings.
    pub app_functions: AppFunctions,
}

impl Default for KernelOptions {
    fn default() -> Self {
        KernelOptions {
            report: None,
            on_dispatch: None,
            release_closed_sessions: true,
            printer: None,
            fetch: None,
            platform: None,
            app_functions: AppFunctions::default(),
        }
    }
}

// ── sessions ──────────────────────────────────────────────────────────────────

/// The `$host` values in an open source and its engine options: what the
/// host kept on its side instead of inlining (the PDF's bytes, an object the
/// engine calls, such as a native `syncStorage`). Handed back to the host
/// once no session records the open any more: a close drops its session's
/// record, and a failed tab's `retry()` carries the same hold to the next
/// session, which opens with the same values.
struct HostHold(Vec<Value>);

impl HostHold {
    fn of(input: &OpenSource, options: &OpenOptions) -> Option<Rc<HostHold>> {
        let mut held = Vec::new();
        if let OpenSource::Input(value) = input {
            collect_hosts(value, &mut held);
        }
        options.engine.values().for_each(|value| collect_hosts(value, &mut held));
        (!held.is_empty()).then(|| Rc::new(HostHold(held)))
    }

    fn of_value(value: &Value) -> Option<Rc<HostHold>> {
        let mut held = Vec::new();
        collect_hosts(value, &mut held);
        (!held.is_empty()).then(|| Rc::new(HostHold(held)))
    }
}

impl Drop for HostHold {
    fn drop(&mut self) {
        self.0.iter().for_each(crate::bytes::release_host);
    }
}

fn collect_hosts(value: &Value, out: &mut Vec<Value>) {
    match value {
        Value::Array(items) => items.iter().for_each(|item| collect_hosts(item, out)),
        Value::Object(members) => {
            if members.contains_key("$host") {
                out.push(value.clone());
            }
            members.values().for_each(|member| collect_hosts(member, out));
        }
        _ => {}
    }
}

/// What `open()` was called with, so a failed tab can `retry()`.
type Recorded = (OpenSource, OpenOptions, Option<Rc<HostHold>>);

struct Session {
    /// `handingOver`: the save whose file is with who saves it, until that ended.
    handing_over: RefCell<Option<Rc<HandOver>>>,
    change_count: Cell<u64>,
    /// Engine events the document had since it came up, of any type.
    engine_events: Cell<u64>,
    /// Unlocks that succeeded through the session's handle, which every
    /// handle the kernel hands out for the document is or wraps.
    unlocks: Rc<Cell<u64>>,
    settle_flushes: Rc<RefCell<Vec<crate::settle::SettleFlush>>>,
    download_wraps: Rc<RefCell<Vec<crate::settle::DownloadWrap>>>,
    save_follow_ups: Rc<RefCell<Vec<SaveFollowUp>>>,
    print_wraps: Rc<RefCell<Vec<crate::settle::PrintWrap>>>,
    /// `changesSeen`: changes the document had since it opened, on any
    /// engine; a prepared print that saw fewer is prepared again.
    changes_seen: Cell<u64>,
    burst: RefCell<Option<(String, crate::store::StoreHold)>>,
    changes: crate::changes::DocumentChanges,
    /// The document's pages as the user sees them: the engine's, with the
    /// pending page changes on top.
    page_view: crate::page_view::PageView,
    mirror_starts: RefCell<Vec<(String, Rc<dyn Fn()>)>>,
    constructing: RefCell<Vec<*const PluginDef>>,
    id: RefCell<String>,
    instance_id: String,
    name: RefCell<Option<String>>,
    source: RefCell<Option<Recorded>>,
    /// The hold on what a thunk source produced, which a retry produces
    /// afresh.
    produced: RefCell<Option<Rc<HostHold>>>,
    /// The recorded source's hold, kept once the document is ready and the
    /// source itself is dropped: the engine may still read the host's bytes.
    held: RefCell<Option<Rc<HostHold>>>,
    phase: Cell<Phase>,
    /// `waitsFor`: the document that had this id before, until its close has
    /// finished (`claim_id`).
    waits_for: RefCell<Option<Rc<Session>>>,
    handle: RefCell<Option<Rc<dyn DocumentHandle>>>,
    staged_meta: RefCell<Option<Rc<DocumentMeta>>>,
    scope: Scope,
    operation: RefCell<Option<Promise<Value>>>,
    engine_op: RefCell<Option<Rc<dyn Fn(Option<Value>)>>>,
    cancel: AbortSignal,
    capabilities: RefCell<Vec<(*const PluginDef, Rc<dyn Any>)>>,
    /// The `connect` halves of `create`, run in the effects phase.
    connectors: RefCell<Vec<(*const PluginDef, ConnectFn)>>,
    leases: RefCell<Vec<(*const PluginDef, SliceLease)>>,
    closing: RefCell<Option<Promise<()>>>,
    /// The `sync` the document opened with (`syncAtOpen(syncOf(options))`):
    /// its connection, if any, is the one it connects with once open.
    sync: RefCell<Option<ViewerSync>>,
    /// `finishing`: the edits being finished before the close, once
    /// `finish_edits` started them.
    finishing: RefCell<Option<Promise<()>>>,
    /// `closeWait`: what ends the close's waits, and what stops its timer.
    close_wait: RefCell<Option<(AbortSignal, crate::clock::Cancel)>>,
}

impl SessionView for Session {
    fn on_settle(&self, flush: crate::settle::SettleFlush) -> Unsubscribe {
        if !self.settle_flushes.borrow().iter().any(|f| Rc::ptr_eq(f, &flush)) {
            self.settle_flushes.borrow_mut().push(flush.clone());
        }
        let weak = Rc::downgrade(&self.settle_flushes);
        Unsubscribe::new(move || {
            if let Some(flushes) = weak.upgrade() {
                flushes.borrow_mut().retain(|f| !Rc::ptr_eq(f, &flush));
            }
        })
    }
    fn around_download(&self, wrap: crate::settle::DownloadWrap) -> Unsubscribe {
        register(&self.download_wraps, wrap)
    }
    fn after_save(&self, run: SaveFollowUp) -> Unsubscribe {
        register(&self.save_follow_ups, run)
    }
    fn around_print(&self, wrap: crate::settle::PrintWrap) -> Unsubscribe {
        register(&self.print_wraps, wrap)
    }

    fn changes(&self) -> crate::changes::DocumentChanges {
        self.changes.clone()
    }
    fn page_view(&self) -> crate::page_view::PageView {
        self.page_view.clone()
    }
    fn add_mirror(&self, id: &str, start: Rc<dyn Fn()>) {
        self.mirror_starts.borrow_mut().push((id.into(), start));
    }
    fn id(&self) -> String {
        self.id.borrow().clone()
    }
    fn instance_id(&self) -> String {
        self.instance_id.clone()
    }
    fn engine_events(&self) -> u64 {
        self.engine_events.get()
    }
    fn unlocks(&self) -> u64 {
        self.unlocks.get()
    }
    fn handle(&self) -> Option<Rc<dyn DocumentHandle>> {
        self.handle.borrow().clone()
    }
    fn staged_meta(&self) -> Option<Rc<DocumentMeta>> {
        self.staged_meta.borrow().clone()
    }
    fn scope(&self) -> Scope {
        self.scope.clone()
    }
    fn lease(&self, plugin: &PluginDef) -> Option<SliceLease> {
        let key = plugin as *const PluginDef;
        self.leases.borrow().iter().find(|(p, _)| *p == key).map(|(_, l)| l.clone())
    }
    fn closing(&self) -> bool {
        self.phase.get() == Phase::Closing
    }
}

/// Push `run` and return what removes it again (the first equal one).
fn register<F: ?Sized + 'static>(runs: &Rc<RefCell<Vec<Rc<F>>>>, run: Rc<F>) -> Unsubscribe {
    runs.borrow_mut().push(run.clone());
    let weak = Rc::downgrade(runs);
    Unsubscribe::new(move || {
        if let Some(runs) = weak.upgrade() {
            let index = runs.borrow().iter().position(|r| Rc::ptr_eq(r, &run));
            if let Some(index) = index {
                runs.borrow_mut().remove(index);
            }
        }
    })
}

/// Insertion-ordered sessions, as a JavaScript `Map` iterates.
#[derive(Default)]
struct Sessions(Vec<(String, Rc<Session>)>);

impl Sessions {
    fn get(&self, id: &str) -> Option<Rc<Session>> {
        self.0.iter().find(|(k, _)| k == id).map(|(_, s)| s.clone())
    }
    fn set(&mut self, id: String, session: Rc<Session>) {
        match self.0.iter_mut().find(|(k, _)| *k == id) {
            Some(entry) => entry.1 = session,
            None => self.0.push((id, session)),
        }
    }
    fn delete(&mut self, id: &str) {
        self.0.retain(|(k, _)| k != id);
    }
    fn values(&self) -> Vec<Rc<Session>> {
        self.0.iter().map(|(_, s)| s.clone()).collect()
    }
}

// ── the kernel ────────────────────────────────────────────────────────────────

/// `scopedViews`: how one workspace capability looks from inside a document's
/// scope, with a view for each id somebody asked for, open or not.
struct ScopedView {
    token: AnyToken,
    in_scope: crate::plugin::InScopeFn,
    by_document: SharedByKey<String, dyn Any>,
}

impl ScopedView {
    /// `declareView(token, inScope)`.
    fn new(token: AnyToken, in_scope: crate::plugin::InScopeFn) -> Self {
        ScopedView { token, in_scope, by_document: SharedByKey::default() }
    }

    /// Every view there is. The documents and the platform are built in, so
    /// theirs are declared here; plugins declare theirs (`PluginDef::in_scope`).
    fn declared(plan: &PluginPlan) -> Vec<ScopedView> {
        let documents: crate::plugin::InScopeFn =
            Rc::new(|capability, document_id| match capability.downcast_ref::<Documents>() {
                Some(documents) => Rc::new(documents.in_scope(document_id)),
                None => capability.clone(),
            });
        let platform: crate::plugin::InScopeFn = Rc::new(|capability, document_id| {
            match capability.downcast_ref::<PlatformCapability>() {
                Some(platform) => Rc::new(platform.for_document(document_id)),
                None => capability.clone(),
            }
        });
        let mut views = vec![
            ScopedView::new(DOCUMENTS.any().clone(), documents),
            ScopedView::new(PLATFORM.any().clone(), platform),
        ];
        for plugin in plan.ordered.iter().filter(|p| p.scope != PluginScope::Document) {
            if let (Some(token), Some(in_scope)) = (&plugin.token, &plugin.in_scope) {
                views.push(ScopedView::new(token.clone(), in_scope.clone()));
            }
        }
        views
    }
}

struct Inner {
    viewer_settings: crate::settings::Settings,
    /// The connections the viewer's `sync` setting names, by handle.
    sync_connections: crate::sync_connection::SyncConnections,
    /// The app's functions the viewer's settings name, by handle.
    function_handles: Rc<FunctionHandles>,
    /// The same functions, as the settings have them now.
    app_functions: ViewerFunctions,
    /// The viewer's own platform, which names no document.
    platform: PlatformCapability,
    this: Weak<Inner>,
    engine: Rc<dyn Engine>,
    clock: Rc<dyn crate::clock::HostClock>,
    store: Rc<Store>,
    plan: PluginPlan,
    settings: RefCell<std::collections::HashMap<String, crate::settings::Settings>>,
    document_plugins: Vec<AnyPlugin>,
    workspace_capabilities: RefCell<Vec<(AnyToken, Rc<dyn Any>)>>,
    scoped_views: Vec<ScopedView>,
    workspace_leases: RefCell<Vec<(*const PluginDef, SliceLease)>>,
    workspace_connectors: RefCell<Vec<(*const PluginDef, ConnectFn)>>,
    workspace_cancel: AbortSignal,
    workspace_scope: Scope,
    events: LifecycleEvents,
    sessions: RefCell<Sessions>,
    /// `lastSaves`: the last save of each document id that began, settled once it ended. The next
    /// one waits for it. Kept by id, since an upload goes on when its document closes, and the
    /// app may store the one that opens under the same id in the same place.
    last_saves: RefCell<std::collections::HashMap<String, Promise<()>>>,
    instance_counter: Cell<u64>,
    status: Cell<KernelStatus>,
    start_promise: RefCell<Option<Promise<()>>>,
    destroy_promise: RefCell<Option<Promise<()>>>,
    ticket: Cell<u64>,
    report: Report,
    on_dispatch: Option<Rc<dyn Fn(&str, &dyn Action)>>,
    release_closed_sessions: bool,
    printer: Option<Rc<dyn HostPrinter>>,
    fetch: Option<Rc<dyn HostFetch>>,
    /// `announcedActiveId`: the active document as `active_changed` last
    /// gave it.
    announced_active_id: RefCell<Option<String>>,
    is_writing_core: Cell<bool>,
}

/// `isWritingCore` while a core write runs, put back when it ends.
struct WritingCore<'a> {
    flag: &'a Cell<bool>,
    is_nested: bool,
}

impl<'a> WritingCore<'a> {
    fn enter(flag: &'a Cell<bool>) -> Self {
        WritingCore { flag, is_nested: flag.replace(true) }
    }
}

impl Drop for WritingCore<'_> {
    fn drop(&mut self) {
        self.flag.set(self.is_nested);
    }
}

/// The kernel's lifecycle events, disposed at destroy.
#[derive(Clone)]
pub struct LifecycleEvents {
    pub opened: EventHookSource<Value>,
    pub open_failed: EventHookSource<Value>,
    pub locked: EventHookSource<Value>,
    pub closed: EventHookSource<Value>,
    pub id_changed: EventHookSource<DocumentIdChanged>,
    pub active_changed: EventHookSource<Value>,
    pub pages_changed: EventHookSource<Value>,
    pub unsaved_changes_changed: EventHookSource<Value>,
}

impl LifecycleEvents {
    fn new(report: &Report) -> Self {
        let hook = || EventHookSource::new(Some(report.clone()));
        LifecycleEvents {
            opened: hook(),
            open_failed: hook(),
            locked: hook(),
            closed: hook(),
            id_changed: EventHookSource::new(Some(report.clone())),
            active_changed: hook(),
            pages_changed: hook(),
            unsaved_changes_changed: hook(),
        }
    }

    fn dispose(&self) {
        for hook in [
            &self.opened,
            &self.open_failed,
            &self.locked,
            &self.closed,
            &self.active_changed,
            &self.pages_changed,
            &self.unsaved_changes_changed,
        ] {
            hook.dispose();
        }
        self.id_changed.dispose();
    }
}

/// The kernel. Cloning shares it.
#[derive(Clone)]
pub struct Kernel(Rc<Inner>);

/// The document registry capability (`DocumentsCapability`).
///
/// Seen from inside one document's scope (`documentsInScope`), every call
/// whose document is optional uses that document instead of the active one.
#[derive(Clone)]
pub struct Documents {
    inner: Weak<Inner>,
    scope: Option<Rc<str>>,
}

fn core_action(kind: &'static str) -> CoreAction {
    CoreAction { kind }
}

fn is_abort_like(error: &Error) -> bool {
    error.is_abort()
}

/// `pageMetaOf(meta, view)`: `meta` with the pages a page view shows; its
/// revision moves when the pages do. The same `meta` when nothing moved.
fn page_meta_of(meta: &Rc<DocumentMeta>, view: &crate::page_view::View) -> Rc<DocumentMeta> {
    if Rc::ptr_eq(&meta.pages, &view.pages)
        && Rc::ptr_eq(&meta.page_labels, &view.labels)
        && Rc::ptr_eq(&meta.pending_pages, &view.pending)
    {
        return meta.clone();
    }
    let moved = !Rc::ptr_eq(&meta.pages, &view.pages);
    Rc::new(DocumentMeta {
        page_count: view.pages.as_array().map_or(0, |pages| pages.len() as u32),
        pages: view.pages.clone(),
        page_labels: view.labels.clone(),
        pending_pages: view.pending.clone(),
        pages_sequence: if moved { meta.pages_sequence + 1 } else { meta.pages_sequence },
        ..(**meta).clone()
    })
}

fn id_of_input(input: &Value) -> Option<String> {
    input.get("id").and_then(Value::as_str).map(str::to_string)
}

impl Inner {
    fn services(&self) -> Weak<dyn Services> {
        let weak: Weak<Inner> = self.this.clone();
        weak as Weak<dyn Services>
    }

    /// Every core write goes through here so an active-tab change is observed
    /// exactly once.
    fn set_core(&self, patch: impl FnOnce(&mut CoreState), action: &dyn Action) {
        self.set_core_then(patch, action, || ());
    }

    /// `setCore(patch, written)`: also when `written` or a subscriber changes
    /// the active tab again, the outermost write says it once, at the end.
    /// `written` runs once the state has changed, before the store's
    /// subscribers read it.
    fn set_core_then(
        &self,
        patch: impl FnOnce(&mut CoreState),
        action: &dyn Action,
        written: impl FnOnce(),
    ) {
        let writing = WritingCore::enter(&self.is_writing_core);
        self.store.set_core_then(patch, action, written);
        let is_nested = writing.is_nested;
        drop(writing);
        if is_nested {
            return;
        }
        let active = self.store.core().active_id.clone();
        if active == *self.announced_active_id.borrow() {
            return;
        }
        let previous = self.announced_active_id.replace(active.clone());
        self.events.active_changed.emit(&serde_json::json!({
            "documentId": active,
            "previousDocumentId": previous,
        }));
    }

    fn guard_usable(&self, what: &str) -> Result<(), Error> {
        match self.status.get() {
            s @ (KernelStatus::Failed | KernelStatus::Destroying | KernelStatus::Destroyed) => {
                Err(Error::new(format!("[kernel] {what} on a {} kernel", s.as_str())))
            }
            _ => Ok(()),
        }
    }

    fn checkpoint(session: &Session) -> Result<(), Error> {
        if session.cancel.aborted() {
            return Err(cancelled(&format!("closed while opening: {}", session.id())));
        }
        Ok(())
    }

    fn create_session(&self, id: String, name: Option<String>) -> Rc<Session> {
        self.instance_counter.set(self.instance_counter.get() + 1);
        let session = Rc::new_cyclic(|weak: &Weak<Session>| {
            let w = weak.clone();
            let store = Rc::downgrade(&self.store);
            // What the queue stages shows in the page list before anything
            // else hears of it.
            let (kernel, shown) = (self.this.clone(), weak.clone());
            let changes = crate::changes::DocumentChanges::new(
                Rc::new(move |change, options| match w.upgrade().and_then(|s| s.handle()) {
                    Some(handle) => handle.call("apply", None, vec![change, options]),
                    None => Promise::rejected(crate::error::plugin_error(
                        "not-ready",
                        "documents",
                        "the document has not opened yet",
                        None,
                        None,
                    )),
                }),
                Rc::new(move || {
                    if let (Some(kernel), Some(session)) = (kernel.upgrade(), shown.upgrade()) {
                        kernel.refresh_pages(&session);
                    }
                    if let Some(store) = store.upgrade() {
                        store.notify();
                    }
                }),
                self.report.clone(),
            );
            let page_view = crate::page_view::PageView::new(changes.clone(), self.report.clone());
            Session {
                page_view,
                handing_over: RefCell::default(),
                change_count: Cell::new(0),
                engine_events: Cell::new(0),
                unlocks: Rc::default(),
                settle_flushes: Rc::default(),
                download_wraps: Rc::default(),
                save_follow_ups: Rc::default(),
                print_wraps: Rc::default(),
                changes_seen: Cell::new(0),
                burst: RefCell::new(None),
                changes,
                mirror_starts: RefCell::new(Vec::new()),
                constructing: RefCell::new(Vec::new()),
                instance_id: format!("{id}#{}", self.instance_counter.get()),
                id: RefCell::new(id),
                name: RefCell::new(name),
                source: RefCell::new(None),
                produced: RefCell::new(None),
                held: RefCell::new(None),
                phase: Cell::new(Phase::Opening),
                waits_for: RefCell::new(None),
                handle: RefCell::new(None),
                staged_meta: RefCell::new(None),
                scope: Scope::new(self.report.clone()),
                operation: RefCell::new(None),
                engine_op: RefCell::new(None),
                cancel: AbortSignal::new(),
                capabilities: RefCell::new(Vec::new()),
                connectors: RefCell::new(Vec::new()),
                leases: RefCell::new(Vec::new()),
                closing: RefCell::new(None),
                sync: RefCell::new(None),
                finishing: RefCell::new(None),
                close_wait: RefCell::new(None),
            }
        });
        let weak = Rc::downgrade(&session);
        let reserve = weak.clone();
        session.changes.set_object_numbers(
            Rc::new(move || {
                weak.upgrade()
                    .and_then(|s| s.handle())
                    .ok_or_else(|| Error::new("document not ready"))?
                    .take_object_number()
            }),
            Rc::new(move |count| match reserve.upgrade().and_then(|s| s.handle()) {
                Some(h) => h.reserve_object_number_count(count),
                None => Promise::rejected(Error::new("document not ready")),
            }),
        );
        let changes = session.changes.clone();
        session.scope.defer_fn(move || changes.close());
        let close_wait = Rc::downgrade(&session);
        session.scope.defer_fn(move || {
            let wait = close_wait.upgrade().and_then(|s| s.close_wait.borrow_mut().take());
            if let Some((_, cancel)) = wait {
                cancel.call();
            }
        });
        session
    }

    /// `closeWaitOf(session)`: the signal that ends what this document's
    /// close waits for; its time runs from the first call.
    fn close_wait_of(session: &Session, clock: &Rc<dyn crate::clock::HostClock>) -> AbortSignal {
        if let Some((signal, _)) = &*session.close_wait.borrow() {
            return signal.clone();
        }
        let ended = AbortSignal::new();
        let end = ended.clone();
        // `ended.abort()` takes no reason: the platform's `AbortError`.
        let cancel =
            clock.after(SYNC_CLOSE_WAIT_MS, Box::new(move || end.abort(Error::dom_abort())));
        *session.close_wait.borrow_mut() = Some((ended.clone(), cancel));
        ended
    }

    /// `finishEdits(session)`: a document that tracks annotation records
    /// finishes the edits already made before it closes, as a download does:
    /// what its plugins hold back is sent and the engine's answers are
    /// awaited, so each edit reaches the document's sync handlers. Start the
    /// flushes while the tab is still there, then take it away before
    /// yielding to the caller. The plugins keep their leases until their
    /// queues and the writes those queues sent have finished.
    fn finish_edits(&self, session: &Rc<Session>) -> Option<Promise<()>> {
        if let Some(finishing) = session.finishing.borrow().clone() {
            return Some(finishing);
        }
        if session.phase.get() != Phase::Ready
            || !session.handle().is_some_and(|handle| tracks_sync(&*handle))
        {
            return None;
        }
        let changes = session.changes.clone();
        let queue_flush: crate::settle::SettleFlush = Rc::new(move |_| Ok(Some(changes.settle())));
        let mut flushes = vec![queue_flush];
        flushes.extend(session.settle_flushes.borrow().iter().cloned());
        let changes = session.changes.clone();
        let settled = crate::settle::settle(
            flushes,
            vec![Self::close_wait_of(session, &self.clock)],
            self.report.clone(),
            Some(Rc::new(move || changes.finish())),
        );
        let (report, id) = (self.report.clone(), session.id());
        // `.catch(() => report(...))`
        let finishing = Promise::spawn(async move {
            if settled.await.is_err() {
                report(&crate::error::plugin_error(
                    "operation-failed",
                    "documents",
                    format!("\"{id}\" closed before its edits were finished"),
                    None,
                    None,
                ));
            }
            Ok(())
        });
        *session.finishing.borrow_mut() = Some(finishing.clone());
        session.changes.stop_input();
        let published = self.store.core().documents.get(&session.id()).cloned();
        if let Some(meta) = published {
            *session.staged_meta.borrow_mut() = Some(meta);
        }
        session.phase.set(Phase::Closing);
        self.unpublish_slot(&session.id());
        Some(finishing)
    }

    /// `finishingOf(session)`: the edits being finished under the session's
    /// id, its own or those of the one it waits for.
    fn finishing_of(&self, session: &Rc<Session>) -> Option<Promise<()>> {
        self.finish_edits(session).or_else(|| {
            let holder = session.waits_for.borrow().clone();
            holder.and_then(|holder| self.finishing_of(&holder))
        })
    }

    /// `claimId(session, id)`: give the session its id. An open document
    /// keeps its own, so a second one is refused. One that is closing gives
    /// it up: the session has its tab at once, and the engine opens its
    /// document when that close has finished (`wait_for_close`).
    fn claim_id(&self, session: &Rc<Session>, id: &str) -> Result<(), Error> {
        let holder = self.sessions.borrow().get(id);
        if holder.as_ref().is_some_and(|holder| holder.phase.get() != Phase::Closing) {
            return Err(crate::error::plugin_error(
                "conflict",
                "documents",
                format!("document already open: {id}"),
                None,
                None,
            ));
        }
        self.sessions.borrow_mut().set(id.to_string(), session.clone());
        let Some(holder) = holder else { return Ok(()) };
        *session.waits_for.borrow_mut() = Some(holder.clone());
        // Let go of the holder as soon as it has closed: its bytes are free
        // to go.
        let waiting = Rc::downgrade(session);
        let closing = self.close_session(&holder).map(move |()| {
            let closed = waiting.upgrade().and_then(|s| s.waits_for.borrow_mut().take());
            drop(closed);
            Ok(())
        });
        // The session's own close ends after that one, so the next to take
        // the id waits for both.
        session.scope.defer(Box::new(move || Ok(Some(closing))));
        Ok(())
    }

    /// `if (session.waitsFor) await waitForClose(session, session.waitsFor)`:
    /// wait for the close of the document that had the id. Closing the
    /// session ends the wait at once.
    async fn wait_for_close(&self, session: &Rc<Session>) -> Result<(), Error> {
        let holder = session.waits_for.borrow().clone();
        let Some(holder) = holder else { return Ok(()) };
        let closing = self.close_session(&holder);
        // Only the close is awaited: the holder's bytes go when it ends.
        drop(holder);
        rt::returned(Self::engine_call(session, closing, None)).await
    }

    /// `hasId(session)`: whether the session has its id. Another document
    /// can take that of a closing one.
    fn has_id(&self, session: &Session) -> bool {
        self.sessions
            .borrow()
            .get(&session.id())
            .is_some_and(|current| std::ptr::eq(Rc::as_ptr(&current), session))
    }

    /// `publishedOf(session)`: the session's document as the store shows it;
    /// `None` until it's ready, and once it closed, also when its id is
    /// another document's by then. An answer that arrives late goes through
    /// this, never to whatever has the id.
    fn published_of(&self, session: &Session) -> Option<Rc<DocumentMeta>> {
        if !self.has_id(session) {
            return None;
        }
        self.store.core().documents.get(&session.id()).cloned()
    }

    /// `openedResult(session)`: what `open()` and `retry()` resolve, the
    /// document as its tab shows it, ready or locked.
    fn opened_result(&self, session: &Session) -> Result<Value, Error> {
        let id = session.id();
        let core = self.store.core();
        let document = core
            .documents
            .get(&id)
            .map(|meta| DocInfo::from_meta(meta))
            .or_else(|| core.pending.get(&id).map(DocInfo::from_pending))
            .filter(|_| self.has_id(session))
            .ok_or_else(|| {
                crate::error::plugin_error(
                    "instance-closed",
                    "documents",
                    format!("{id} was closed"),
                    None,
                    None,
                )
            })?;
        Ok(serde_json::json!({ "document": document }))
    }

    /// `engineCall`: await an engine or network call under the session's
    /// cancellation, retaining it so close() can abort it, and racing the
    /// cancellation so close()'s join never blocks on a call that cannot be
    /// aborted. A result that lands after the close won goes to
    /// `on_late_result`, through the session scope.
    async fn engine_call<T: Clone + 'static>(
        session: &Rc<Session>,
        call: EngineCall<T>,
        on_late_result: Option<Rc<dyn Fn(T) -> Result<Option<Promise<()>>, Error>>>,
    ) -> Result<T, Error> {
        *session.engine_op.borrow_mut() = call.abort_handle();
        let (cancellation, cancel) = Promise::<T>::pending();
        let what = format!("closed while opening: {}", session.id());
        let listener = {
            let cancel = cancel.clone();
            let what = what.clone();
            Rc::new(move |_: &Error| cancel.reject(cancelled(&what)))
        };
        let registration = if session.cancel.aborted() {
            listener(&cancelled(&what));
            None
        } else {
            Some(session.cancel.on_abort(listener))
        };
        let result = Promise::race(vec![call.clone(), cancellation]).await;
        if let Err(error) = &result
            && is_cancelled(error)
        {
            let scope = session.scope.clone();
            let on_late = on_late_result.clone();
            rt::spawn(async move {
                // `void call.then(...)`: a reaction, not an await.
                if let Ok(value) = call.reaction().await
                    && let Some(on_late) = on_late
                {
                    scope.defer(Box::new(move || on_late(value)));
                }
            });
        }
        if let Some(id) = registration {
            session.cancel.remove(id);
        }
        *session.engine_op.borrow_mut() = None;
        result
    }

    /// One transition at a time per session.
    fn begin_operation(
        &self,
        session: &Rc<Session>,
        run: impl std::future::Future<Output = Result<Value, Error>> + 'static,
    ) -> Result<Promise<Value>, Error> {
        if session.operation.borrow().is_some() {
            return Err(Error::new(format!(
                "[documents] \"{}\" already has an active transition",
                session.id()
            )));
        }
        let (operation, resolver) = Promise::pending();
        let s = session.clone();
        let op = operation.clone();
        rt::spawn(async move {
            let result = run.await;
            // `.finally(() => { if (session.operation === operation) session.operation = null })`
            // runs one turn after `run` settles. `.finally` then settles its
            // promise through `Promise.resolve(onFinally()).then(() => value)`,
            // which the returned promise adopts: one turn for that `.then`
            // and one for the adoption's reaction, so it settles on the third.
            rt::tick().await;
            let current = s.operation.borrow().clone();
            if let Some(current) = current
                && current.same(&op)
            {
                *s.operation.borrow_mut() = None;
            }
            rt::tick().await;
            rt::tick().await;
            resolver.settle(result);
        });
        *session.operation.borrow_mut() = Some(operation.clone());
        Ok(operation)
    }

    /// Atomic ticket to real-id reconciliation: the sessions map, the store
    /// slot, order position, and activation all move together, or not at all.
    fn rekey_session(&self, session: &Rc<Session>, next_id: &str) -> Result<(), Error> {
        let previous_id = session.id();
        if previous_id == next_id {
            return Ok(());
        }
        let core = self.store.core();
        self.claim_id(session, next_id)?;
        self.sessions.borrow_mut().delete(&previous_id);
        *session.id.borrow_mut() = next_id.to_string();
        if let Some(slot) = core.pending.get(&previous_id).cloned() {
            let next = next_id.to_string();
            let changed = DocumentIdChanged {
                document_id: next.clone(),
                previous_document_id: previous_id.clone(),
            };
            self.set_core_then(
                |core| {
                    core.pending.shift_remove(&previous_id);
                    core.pending.insert(next.clone(), PendingMeta { id: next.clone(), ..slot });
                    for id in core.order.iter_mut() {
                        if *id == previous_id {
                            *id = next.clone();
                        }
                    }
                    if core.active_id.as_deref() == Some(previous_id.as_str()) {
                        core.active_id = Some(next.clone());
                    }
                },
                &core_action(CORE_ORDER_CHANGED),
                // First of all, so whoever keeps the id has the new one when
                // anything reads again.
                || self.events.id_changed.emit(&changed),
            );
            Self::checkpoint(session)?; // a listener may have closed it
        }
        Ok(())
    }

    fn close_session(&self, session: &Rc<Session>) -> Promise<()> {
        if let Some(closing) = session.closing.borrow().clone() {
            return closing;
        }
        // Taking the tab away can itself ask for a close. Publish the shared
        // wait first.
        let (closing, join) = Promise::pending();
        *session.closing.borrow_mut() = Some(closing.clone());
        let this = self.this.upgrade().expect("kernel");
        // `join(disposeSession(session))`: resolving with a promise adopts it.
        adopt(Promise::spawn(Self::dispose_session(this, session.clone())))
            .on_settle(move |result| join.settle(result.clone()));
        closing
    }

    /// `disposeSession(session)`: finish the edits of a document that tracks
    /// annotation records, or take its tab away at once, then the close.
    async fn dispose_session(this: Rc<Inner>, s: Rc<Session>) -> Result<(), Error> {
        let finishing = this.finish_edits(&s);
        if let Some(finishing) = finishing {
            let _ = finishing.await;
        } else {
            s.phase.set(Phase::Closing);
            this.unpublish_slot(&s.id());
        }
        // Write authority ends now.
        let leases: Vec<SliceLease> = s.leases.borrow().iter().map(|(_, l)| l.clone()).collect();
        for lease in leases {
            lease.revoke();
        }
        let reason = cancelled(&format!("closed while opening: {}", s.id()));
        s.burst.borrow_mut().take();
        s.mirror_starts.borrow_mut().clear();
        // The change queue closes in the scope's teardown (`create`'s
        // defer), as TS closes it: after the plugins' event sources are
        // disposed, so no listener hears the refusals.
        s.cancel.abort(reason.clone());
        let engine_op = s.engine_op.borrow().clone();
        if let Some(abort) = engine_op {
            abort(Some(reason.to_canonical()));
        }
        let operation = s.operation.borrow().clone();
        if let Some(operation) = operation {
            // `await session.operation?.catch(...)`: the handler runs in
            // the `.catch` reaction, one turn after the operation
            // settles, and the await resumes a turn after that.
            if let Err(error) = operation.await
                && !is_cancelled(&error)
                && !is_abort_like(&error)
            {
                (this.report)(&error);
            }
            rt::tick().await;
        } else {
            // `await session.operation?.catch(...)` on null is `await undefined`.
            rt::tick().await;
        }
        let _ = s.scope.dispose().await;
        let id = s.id();
        if this.has_id(&s) {
            this.sessions.borrow_mut().delete(&id);
        }
        this.events.closed.emit(&serde_json::json!({ "documentId": id }));
        // Nothing retries a closed session, and something may hold it
        // long after: its source goes now, and with it the host's bytes
        // unless a `retry()` took them on to the next session.
        drop(s.source.borrow_mut().take());
        drop(s.produced.borrow_mut().take());
        drop(s.held.borrow_mut().take());
        // Each capability's context holds this session, so while the
        // session holds the capabilities (and their connects) the two
        // keep each other alive past the close, and past the kernel.
        // Nothing resolves a closing session's capabilities again, so
        // dropping them here is safe. A caller can opt out and rely on
        // Weak-guarded deferred work going quiet on its own instead.
        if this.release_closed_sessions {
            let capabilities = std::mem::take(&mut *s.capabilities.borrow_mut());
            let connectors = std::mem::take(&mut *s.connectors.borrow_mut());
            drop((capabilities, connectors));
        }
        Ok(())
    }

    // ── store projection ──────────────────────────────────────────────────────

    fn next_active_document(core: &CoreState, removed: &str) -> Option<String> {
        if core.active_id.as_deref() != Some(removed) {
            return core.active_id.clone();
        }
        let index = core.order.iter().position(|id| id == removed).map(|i| i as i64).unwrap_or(-1);
        let remaining: Vec<&String> = core.order.iter().filter(|id| *id != removed).collect();
        if remaining.is_empty() {
            return None;
        }
        let at = (index - 1).max(0) as usize;
        Some(remaining.get(at).copied().unwrap_or(remaining[0]).clone())
    }

    fn publish_pending_slot(&self, session: &Session, activate: bool) {
        let id = session.id();
        let name = session.name.borrow().clone();
        self.set_core(
            |core| {
                core.pending.insert(
                    id.clone(),
                    PendingMeta {
                        id: id.clone(),
                        name,
                        status: PendingStatus::Loading,
                        password_provided: None,
                        error: None,
                    },
                );
                if !core.order.contains(&id) {
                    core.order.push(id.clone());
                }
                if activate || core.active_id.is_none() {
                    core.active_id = Some(id.clone());
                }
            },
            &core_action(CORE_DOCUMENT_OPENING),
        );
    }

    fn publish_locked(&self, session: &Session, password_provided: bool) {
        let id = session.id();
        let name = session.name.borrow().clone();
        self.set_core(
            |core| {
                core.pending.insert(
                    id.clone(),
                    PendingMeta {
                        id: id.clone(),
                        name,
                        status: PendingStatus::Locked,
                        password_provided: Some(password_provided),
                        error: None,
                    },
                );
            },
            &core_action(CORE_DOCUMENT_LOCKED),
        );
        self.events.locked.emit(&serde_json::json!({
            "documentId": session.id(),
            "passwordProvided": password_provided,
        }));
    }

    fn publish_error(&self, session: &Session, error: Error) {
        let id = session.id();
        let name = session.name.borrow().clone();
        let info = to_plugin_error("documents", &error).plugin_error_info();
        self.set_core(
            |core| {
                core.pending.insert(
                    id.clone(),
                    PendingMeta {
                        id: id.clone(),
                        name,
                        status: PendingStatus::Error,
                        password_provided: None,
                        error: Some(error),
                    },
                );
            },
            &core_action(CORE_DOCUMENT_OPEN_FAILED),
        );
        self.events
            .open_failed
            .emit(&serde_json::json!({ "documentId": session.id(), "error": info }));
    }

    fn unpublish_slot(&self, id: &str) {
        let core = self.store.core();
        if !core.pending.contains_key(id) && !core.documents.contains_key(id) {
            return;
        }
        let next_active = Self::next_active_document(&core, id);
        self.set_core(
            |core| {
                core.pending.shift_remove(id);
                core.documents.shift_remove(id);
                core.order.retain(|other| other != id);
                core.active_id = next_active;
            },
            &core_action(CORE_DOCUMENT_REMOVED),
        );
    }

    fn commit_ready(&self, session: &Session) {
        session.phase.set(Phase::Ready);
        // Only a failed open retries, so a ready document needs its source
        // no longer (inline `$bytes` can be the whole PDF). Its host hold
        // stays until close.
        let recorded = session.source.borrow_mut().take();
        if let Some((_, _, hold)) = recorded {
            *session.held.borrow_mut() = hold;
        }
        self.refresh_view(session);
        let meta = page_meta_of(
            &session.staged_meta().expect("staged meta"),
            &session.page_view.current(),
        );
        let id = session.id();
        // The event tells of what is published here: a store subscriber may
        // rename or close the document in this very write.
        let published = meta.clone();
        self.set_core(
            |core| {
                core.documents.insert(id.clone(), published);
                core.pending.shift_remove(&id);
            },
            &core_action(CORE_DOCUMENT_ADDED),
        );
        self.events.opened.emit(&serde_json::json!({
            "documentId": id,
            "info": serde_json::to_value(DocInfo::from_meta(&meta)).unwrap_or(Value::Null),
        }));
    }

    /// `session.pageView.refresh()` where nothing reads the new view: a
    /// failure is reported.
    fn refresh_view(&self, session: &Session) -> Option<crate::page_view::View> {
        match session.page_view.refresh() {
            Ok(view) => view,
            Err(error) => {
                (self.report)(&error);
                None
            }
        }
    }

    /// `refreshPages(session)`: show the document's pages as its page view
    /// has them now, after each of the engine's events, and each time a
    /// change is staged or answered. `pagesChanged` tells when the pages
    /// moved, not when only which of them the engine has did.
    fn refresh_pages(&self, session: &Session) {
        let Some(view) = self.refresh_view(session) else { return };
        let id = session.id();
        // Not published yet (commitReady publishes the view), or closed.
        let Some(existing) = self.published_of(session) else { return };
        let updated = page_meta_of(&existing, &view);
        if Rc::ptr_eq(&updated, &existing) {
            return;
        }
        let moved = !Rc::ptr_eq(&updated.pages, &existing.pages);
        let (pages_sequence, pages) = (updated.pages_sequence, updated.pages.clone());
        self.set_core(
            |core| {
                core.documents.insert(id.clone(), updated);
            },
            &core_action(CORE_DOCUMENT_PAGES_UPDATED),
        );
        if !moved {
            return;
        }
        self.events.pages_changed.emit(&serde_json::json!({
            "documentId": id,
            "pagesSequence": pages_sequence,
            "pages": pages,
        }));
    }

    fn set_unsaved_changes(&self, session: &Session, dirty: bool) {
        let id = session.id();
        let Some(meta) = self.published_of(session) else {
            if let Some(meta) = session.staged_meta.borrow_mut().as_mut()
                && meta.has_unsaved_changes != dirty
            {
                Rc::make_mut(meta).has_unsaved_changes = dirty;
            }
            return;
        };
        if meta.has_unsaved_changes == dirty {
            return;
        }
        self.set_core(
            |core| {
                if let Some(meta) = core.documents.get_mut(&id) {
                    Rc::make_mut(meta).has_unsaved_changes = dirty;
                }
            },
            &core_action("@@core/document-changed"),
        );
        self.events
            .unsaved_changes_changed
            .emit(&serde_json::json!({"documentId":id,"hasUnsavedChanges":dirty}));
    }

    /// `readySession(documentId, verb)`, with its handle: refused `not-ready` without an open
    /// document.
    fn ready_session(
        &self,
        id: Option<&str>,
        verb: &str,
    ) -> Result<(Rc<Session>, Rc<dyn DocumentHandle>), Error> {
        self.session_of(id)
            .filter(|s| matches!(s.phase.get(), Phase::Bringup | Phase::Ready))
            .and_then(|session| session.handle().map(|handle| (session, handle)))
            .ok_or_else(|| no_open_document(verb))
    }

    /// `readFile`: read the document's file, with everything the user sees. Let it settle (what
    /// its plugins held back is sent and answered), then read it inside every `around_download`
    /// wrap (the document's own save actions). The change count is the one the bytes have: while
    /// it's still the document's, nothing changed since.
    async fn read_file(
        self: Rc<Self>,
        session: Rc<Session>,
        signal: Option<AbortSignal>,
        verb: &'static str,
        read: impl Fn() -> EngineCall<Value> + 'static,
        saving: bool,
        made: MadeFiles,
    ) -> Result<(Value, Option<u64>), Error> {
        self.settle_session(&session, signal.as_ref()).await?;
        // Keep the captured instance, never resolve the active tab again.
        if !self.has_id(&session) || !matches!(session.phase.get(), Phase::Bringup | Phase::Ready) {
            return Err(no_open_document(verb));
        }
        let changes_read = Rc::new(Cell::new(None));
        let (read_session, stamp) = (session.clone(), changes_read.clone());
        let read: crate::settle::DownloadRead = Rc::new(move || {
            if signal.as_ref().is_some_and(AbortSignal::aborted) {
                return Promise::rejected(crate::error::plugin_error(
                    "operation-cancelled",
                    "documents",
                    "operation cancelled",
                    None,
                    None,
                ));
            }
            stamp.set(Some(read_session.change_count.get()));
            // Only the caller cancels a read that runs: closing the document lets it end, and
            // its late answer changes nothing.
            cancellable("documents", signal.clone(), made.making(read()))
        });
        let wraps = session.download_wraps.borrow().clone();
        let bytes = crate::settle::read_wrapped(wraps, read, saving).await?;
        Ok((bytes, changes_read.get()))
    }

    /// `downloadFile`: read the document's file for whoever asked for its bytes, refused without
    /// `doc.download`. A read that saw every change the document had clears `hasUnsavedChanges`;
    /// a change during the read, or after it (a did-save script), keeps it.
    ///
    /// An app may read the file again inside its `save_file`, to store only its layer, and
    /// nothing tells that read from one elsewhere. So every read during a save is part of it:
    /// whether its changes are saved, and the document's did-save action, wait for the end of the
    /// save. Taking one that isn't for part of it says "unsaved" a while longer; the other way
    /// around, changes whose upload fails would count as saved.
    fn download_file(
        &self,
        id: Option<&str>,
        mode: Option<Value>,
        layer: bool,
        signal: Option<AbortSignal>,
    ) -> Promise<Value> {
        let verb = if layer { "downloadLayer" } else { "download" };
        let (session, handle) = match self.ready_session(id, verb) {
            Ok(ready) => ready,
            Err(error) => return Promise::rejected(error),
        };
        if let Err(error) = may_download(&handle, verb) {
            return Promise::rejected(error);
        }
        if layer && (!handle.is_local() || !handle.has("downloadLayer")) {
            return Promise::rejected(crate::error::plugin_error(
                "unsupported",
                "documents",
                "only the local engine gives a layer to download",
                None,
                None,
            ));
        }
        let this = self.this.upgrade().expect("kernel");
        document_errors(Promise::spawn(async move {
            let save = session.handing_over.borrow().clone();
            let made = MadeFiles::default();
            let read = move || {
                if layer {
                    handle.call("downloadLayer", None, vec![])
                } else {
                    read_pdf(&handle, &mode)
                }
            };
            let reading = this.clone().read_file(
                session.clone(),
                signal,
                verb,
                read,
                save.is_some(),
                made.clone(),
            );
            let (bytes, changes_read) =
                rt::returned(reading).await.inspect_err(|_| made.give_back())?;
            match save.filter(|save| !save.worked.get()) {
                Some(save) => save.changes_read.set(save.changes_read.get().max(changes_read)),
                None if changes_read == Some(session.change_count.get()) => {
                    this.set_unsaved_changes(&session, false);
                }
                None => {}
            }
            Ok(bytes)
        }))
    }

    /// `saveDocument`: read the document's file, give it to who saves it, and only once that
    /// worked run what follows a save (the document's did-save action) and clear
    /// `hasUnsavedChanges`. The hand-over is outside every `around_download` wrap: an upload
    /// takes its time, and the document's links and buttons wait for whatever runs in one.
    ///
    /// One save of a document id at a time, also when the document closed and opened again in
    /// between: an older file never lands on a newer one. Until the file is handed over, the
    /// signal and closing the document stop the save; after that it is the saver's, and runs to
    /// its end.
    fn save_document(&self, id: Option<&str>, options: SaveOptions) -> Promise<SaveOutcome> {
        let SaveOptions { mode, signal, save_file } = options;
        let (session, handle) = match self.ready_session(id, "save") {
            Ok(ready) => ready,
            Err(error) => return Promise::rejected(error),
        };
        if let Err(error) = may_download(&handle, "save") {
            return Promise::rejected(error);
        }
        let this = self.this.upgrade().expect("kernel");
        // Who saves it, asked again once the file is there: the app may have changed its own.
        let platform = self.platform.clone();
        let saver = move || save_file.clone().map_or_else(|| platform.saver(), Ok);
        if let Err(error) = saver() {
            return Promise::rejected(error);
        }
        let (before, ended) = self.take_save_turn(&session.id());
        document_errors(Promise::spawn(async move {
            let saved = async {
                until_stopped(&signal, &session, before).await?;
                let made = MadeFiles::default();
                let reading = Promise::spawn(this.clone().read_file(
                    session.clone(),
                    signal.clone(),
                    "save",
                    move || read_pdf(&handle, &mode),
                    true,
                    made.clone(),
                ));
                let read = until_stopped(&signal, &session, reading).await;
                let ready = read.and_then(|read| Ok((read, saver()?)));
                let ((bytes, changes_read), save_it) = ready.inspect_err(|_| made.give_back())?;
                drop(made);
                this.hand_file_over(&session, bytes, changes_read, save_it).await
            }
            .await;
            ended.resolve(());
            saved
        }))
    }

    /// The part of [`save_document`](Self::save_document) nothing stops: from the hand-over on,
    /// the file is the saver's.
    async fn hand_file_over(
        &self,
        session: &Rc<Session>,
        bytes: Value,
        changes_read: Option<u64>,
        save_it: SaveFile,
    ) -> Result<SaveOutcome, Error> {
        let file = SavedFile {
            name: pdf_name_of(session.name.borrow().as_deref()),
            content_type: "application/pdf".into(),
            bytes,
        };
        let context =
            SaveFileContext { document_id: Some(session.id()), kind: SaveFileKind::DOCUMENT };
        let save =
            Rc::new(HandOver { changes_read: Cell::new(changes_read), worked: Cell::new(false) });
        *session.handing_over.borrow_mut() = Some(save.clone());
        let result = hand_over(&save_it, file, &context).await;
        save.worked.set(result == Ok(SaveOutcome::Saved));
        *session.handing_over.borrow_mut() = None;
        if save.worked.get() && !session.cancel.aborted() {
            let follow_ups = session.save_follow_ups.borrow().clone();
            let (lifetime, report) = (session.cancel.clone(), self.report.clone());
            rt::returned(run_save_follow_ups(follow_ups, lifetime, report)).await;
            if save.changes_read.get() == Some(session.change_count.get()) {
                self.set_unsaved_changes(session, false);
            }
        }
        result
    }

    /// Line up a save of document `id`: what it waits for, and what says it ended. The next one
    /// waits for both, so one that is stopped while it waits doesn't let the next one pass.
    fn take_save_turn(&self, id: &str) -> (Promise<()>, rt::Resolver<()>) {
        let before =
            self.last_saves.borrow().get(id).cloned().unwrap_or_else(|| Promise::resolved(()));
        let (this_save, ended) = Promise::<()>::pending();
        let earlier = before.clone();
        let last = Promise::spawn(async move {
            earlier.reaction().await?;
            rt::tick().await;
            this_save.reaction().await
        });
        self.last_saves.borrow_mut().insert(id.to_owned(), last.clone());
        let (this, id) = (self.this.clone(), id.to_owned());
        rt::spawn(async move {
            let _ = last.reaction().await;
            let Some(this) = this.upgrade() else { return };
            let mut saves = this.last_saves.borrow_mut();
            if saves.get(&id).is_some_and(|newest| newest.same(&last)) {
                saves.remove(&id);
            }
        });
        (before, ended)
    }

    /// `settle(session.settleFlushes, [signal, session.signal], report)`:
    /// what the document's plugins held back is sent and answered first.
    fn settle_session(&self, session: &Rc<Session>, signal: Option<&AbortSignal>) -> Promise<()> {
        let changes = session.changes.clone();
        let queue_flush: crate::settle::SettleFlush = Rc::new(move |_| Ok(Some(changes.settle())));
        let mut flushes = vec![queue_flush];
        flushes.extend(session.settle_flushes.borrow().iter().cloned());
        let mut signals = vec![session.cancel.clone()];
        if let Some(signal) = signal {
            signals.push(signal.clone());
        }
        crate::settle::settle(flushes, signals, self.report.clone(), None)
    }

    // ── printing ──────────────────────────────────────────────────────────────

    /// `allowsOn(documentId, permission)`: `sessionAllows` on the document's
    /// handle, false without one.
    fn allows_on(&self, document_id: Option<&str>, permission: &str) -> bool {
        self.document_handle_of(document_id).is_some_and(|handle| {
            let security = handle.security();
            if permission == "annotations:create" {
                security.allows_annotation_create()
            } else {
                security.allows(permission)
            }
        })
    }

    /// Write the viewer's settings, then drop what the app gave them and none names any more.
    fn write_settings(&self, write: impl FnOnce(&crate::settings::Settings)) {
        let settings = &self.viewer_settings;
        self.sync_connections
            .write(settings, || self.function_handles.write(settings, || write(settings)));
    }

    /// `currentPrinter`: where prints go now, the app's printer, else the host's.
    fn current_printer(&self) -> Option<Rc<dyn HostPrinter>> {
        self.app_functions.printer().or_else(|| self.printer.clone())
    }

    /// How a URL source downloads now: the app's way, else the host's.
    fn current_fetch(&self) -> Option<Rc<dyn HostFetch>> {
        self.app_functions.fetch().or_else(|| self.fetch.clone())
    }

    /// `canPrintOn`: a printer, and `doc.print`.
    fn can_print_on(&self, document_id: Option<&str>) -> bool {
        self.current_printer().is_some() && self.allows_on(document_id, "doc.print")
    }

    /// `printQualityOf`: the PDF copy with `doc.print.high`, a right to keep
    /// the copy and a printer that prints a PDF; else pictures, at the
    /// resolution `doc.print.high` or `doc.print` allows.
    fn print_quality_of(&self, document_id: Option<&str>) -> Option<PrintQuality> {
        if !self.can_print_on(document_id) {
            return None;
        }
        if !self.allows_on(document_id, "doc.print.high") {
            return Some(PRINT_STANDARD);
        }
        let may_keep_copy = self.allows_on(document_id, "doc.download")
            || self.allows_on(document_id, "doc.download.flattened");
        let prints_pdf = self.current_printer().is_some_and(|printer| printer.prints_pdf());
        Some(if may_keep_copy && prints_pdf { PRINT_PDF } else { PRINT_HIGH })
    }

    /// `printPagesOf`: the pages a print asks for, in its order; every page
    /// when it names none.
    fn print_pages_of(
        &self,
        session: &Session,
        pages: Option<&[PageRef]>,
    ) -> Result<Vec<Value>, Error> {
        let all = self
            .store
            .core()
            .documents
            .get(&session.id())
            .and_then(|meta| meta.pages.as_array().cloned())
            .unwrap_or_default();
        let Some(pages) = pages else { return Ok(all) };
        if pages.is_empty() {
            return Err(crate::error::plugin_error(
                "invalid-input",
                "documents",
                "a print needs at least one page",
                None,
                None,
            ));
        }
        let mut found: Vec<Value> = Vec::with_capacity(pages.len());
        let mut indexes: Vec<usize> = Vec::with_capacity(pages.len());
        for page in pages {
            let Some(index) = all.iter().position(|info| page.names(info)) else {
                return Err(crate::error::plugin_error(
                    "not-found",
                    "documents",
                    format!("page {} is not in this document", page.page_object_number),
                    None,
                    None,
                ));
            };
            indexes.push(index);
            found.push(all[index].clone());
        }
        let mut unique = indexes.clone();
        unique.sort_unstable();
        unique.dedup();
        if unique.len() != indexes.len() {
            return Err(crate::error::plugin_error(
                "invalid-input",
                "documents",
                "a print names a page twice",
                None,
                None,
            ));
        }
        Ok(found)
    }

    /// `printLayersOf`: the annotations as the options ask, by default when
    /// the user may read them; the form fields whenever the user may read
    /// the form.
    fn print_layers_of(&self, document_id: &str, options: &PrintOptions) -> Value {
        let id = Some(document_id);
        serde_json::json!({
            "includeAnnotations": options
                .include_annotations
                .unwrap_or_else(|| self.allows_on(id, "doc.annotate.read")),
            "includeFormFields": self.allows_on(id, "doc.forms.read"),
        })
    }

    /// `stagePrint`: once the document settled, make the pages as they print
    /// and hand them to the printer. The pages are looked up again each
    /// time, so one deleted meanwhile refuses `not-found`.
    fn stage_print(
        self: &Rc<Self>,
        session: &Rc<Session>,
        printer: &Rc<dyn HostPrinter>,
        quality: PrintQuality,
        options: PrintOptions,
    ) -> Promise<Rc<crate::print::Staged>> {
        let this = self.clone();
        let session = session.clone();
        let printer = printer.clone();
        let settled = self.settle_session(&session, options.signal.as_ref());
        Promise::spawn(async move {
            settled.await?;
            let Some(handle) = this.document_handle_of(Some(&session.id())) else {
                return Err(crate::error::plugin_error(
                    "not-ready",
                    "documents",
                    "no open document to print",
                    None,
                    None,
                ));
            };
            let changes_seen = session.changes_seen.get();
            let pages = this.print_pages_of(&session, options.pages.as_deref())?;
            let layers = this.print_layers_of(&session.id(), &options);
            let name = session.name.borrow().clone().unwrap_or_else(|| "document".into());
            let job = PrintJob { handle, pages, layers, name, options };
            job.progress(0)?;
            let staged = match quality {
                PrintQuality::Images { dpi } => stage_pictures(&job, &printer, dpi).await?,
                PrintQuality::Pdf => match stage_pdf_copy(&job, &printer).await {
                    Ok(staged) => staged,
                    // A printer can turn the PDF copy down: the same pages
                    // print as pictures. Not when the user cancelled.
                    Err(error) => {
                        let signal = job.options.signal.as_ref();
                        if signal.is_some_and(AbortSignal::aborted) || is_cancel(&error) {
                            return Err(error);
                        }
                        let PrintQuality::Images { dpi } = PRINT_HIGH else { unreachable!() };
                        let staged = stage_pictures(&job, &printer, dpi).await?;
                        return Ok(Rc::new(crate::print::Staged {
                            staged,
                            quality: PRINT_HIGH,
                            changes_seen,
                        }));
                    }
                },
            };
            Ok(Rc::new(crate::print::Staged { staged, quality, changes_seen }))
        })
    }

    /// `preparePrint`: refused before anything runs without `doc.print` or a
    /// printer, or for pages the document doesn't have. Its `print()` runs
    /// inside every `aroundPrint` wrap, and prepares again first when the
    /// document changed since.
    fn prepare_print(
        self: &Rc<Self>,
        document_id: Option<&str>,
        options: PrintOptions,
    ) -> Promise<PreparedPrint> {
        let Some(session) = self
            .session_of(document_id)
            .filter(|s| self.document_handle_of(Some(&s.id())).is_some())
        else {
            return Promise::rejected(crate::error::plugin_error(
                "not-ready",
                "documents",
                "no open document to preparePrint",
                None,
                None,
            ));
        };
        let id = session.id();
        if !self.allows_on(Some(&id), "doc.print") {
            return Promise::rejected(
                crate::error::plugin_error(
                    "permission-denied",
                    "documents",
                    "documents.preparePrint requires doc.print",
                    None,
                    None,
                )
                .with("permission", "doc.print"),
            );
        }
        let quality = self.print_quality_of(Some(&id));
        let (Some(printer), Some(quality)) = (self.current_printer().map(printer_now), quality)
        else {
            return Promise::rejected(crate::error::plugin_error(
                "unsupported",
                "documents",
                "nobody prints: pass createKernel({ printer }), such as browserPrinter() from @embedpdf/web",
                None,
                None,
            ));
        };
        let page_count = match self.print_pages_of(&session, options.pages.as_deref()) {
            Ok(pages) => pages.len(),
            Err(error) => return Promise::rejected(error),
        };
        let staging = self.stage_print(&session, &printer, quality, options.clone());
        let needs_tap = printer.needs_tap();
        let this = self.clone();
        document_errors(Promise::spawn(async move {
            let first = staging.await?;
            let current = Rc::new(RefCell::new(crate::print::Staged {
                staged: first.staged.clone(),
                quality: first.quality,
                changes_seen: first.changes_seen,
            }));
            let disposed = Rc::new(Cell::new(false));
            {
                let (current, disposed) = (current.clone(), disposed.clone());
                session.scope.defer_fn(move || crate::print::dispose_staged(&disposed, &current));
            }
            let print = {
                let (current, disposed) = (current.clone(), disposed.clone());
                let this = Rc::downgrade(&this);
                let session = Rc::downgrade(&session);
                Rc::new(move |signal: Option<AbortSignal>| -> Promise<()> {
                    if disposed.get() {
                        return Promise::rejected(crate::error::plugin_error(
                            "invalid-input",
                            "documents",
                            "this print was disposed",
                            None,
                            None,
                        ));
                    }
                    let (Some(this), Some(session)) = (this.upgrade(), session.upgrade()) else {
                        return Promise::rejected(crate::error::plugin_error(
                            "not-ready",
                            "documents",
                            "no open document to print",
                            None,
                            None,
                        ));
                    };
                    let restage = Restage {
                        this: this.clone(),
                        session: session.clone(),
                        printer: printer.clone(),
                        options: options.clone(),
                        current: current.clone(),
                    };
                    let run: crate::settle::PrintRun = Rc::new(move || {
                        let restage = restage.clone();
                        let signal = signal.clone();
                        Promise::spawn(async move {
                            let seen = restage.current.borrow().changes_seen;
                            if restage.session.changes_seen.get() != seen {
                                restage.run(quality, signal.clone()).await?;
                            }
                            if let Some(signal) = signal.as_ref().filter(|s| s.aborted()) {
                                return Err(crate::error::plugin_error(
                                    "operation-cancelled",
                                    "documents",
                                    "print cancelled",
                                    signal.reason_value(),
                                    None,
                                ));
                            }
                            let staged = restage.current.borrow().staged.clone();
                            if let Err(error) = rt::returned(open_dialog(staged)).await {
                                if restage.current.borrow().quality != PrintQuality::Pdf {
                                    return Err(error);
                                }
                                restage.run(PRINT_HIGH, signal).await?;
                                let staged = restage.current.borrow().staged.clone();
                                rt::returned(open_dialog(staged)).await?;
                            }
                            Ok(())
                        })
                    });
                    let wraps = session.print_wraps.borrow().clone();
                    document_errors(crate::settle::run_wrapped(wraps, run))
                })
            };
            Ok(PreparedPrint { current, disposed, page_count, needs_tap, print })
        }))
    }

    /// `documents.print()`: prepare a print and print it, disposed after.
    fn print_document(
        self: &Rc<Self>,
        document_id: Option<&str>,
        options: PrintOptions,
    ) -> Promise<()> {
        let signal = options.signal.clone();
        let prepared = self.prepare_print(document_id, options);
        Promise::spawn(async move {
            let prepared = prepared.await?;
            let printed = prepared.print(signal).await;
            prepared.dispose();
            printed
        })
    }

    // ── capability resolution ─────────────────────────────────────────────────

    fn session_of(&self, document_id: Option<&str>) -> Option<Rc<Session>> {
        let id = match document_id {
            Some(id) => id.to_string(),
            None => self.store.core().active_id.clone()?,
        };
        self.sessions.borrow().get(&id)
    }

    /// `workspaceViewOf`: a workspace capability as a document's scope sees
    /// it, the view its plugin declares (`inScope`), the same object on every
    /// call while anyone holds it. The scope keeps to its document, open or
    /// not: one that isn't has no pages, and its calls refuse. Only without a
    /// document is it the capability itself, which follows the active one.
    fn workspace_view_of(
        &self,
        token: &AnyToken,
        capability: Rc<dyn Any>,
        document_id: Option<&str>,
    ) -> Rc<dyn Any> {
        let Some(id) = document_id else { return capability };
        // PERF: the typed lookups (`Kernel::capability`, `ctx.get`) keep a
        // clone and drop the view, so each of them builds one again: three
        // small allocations. A caller that asks on every frame can hold what
        // it got, or the `Rc` of `capability_any`.
        match self.scoped_views.iter().find(|view| view.token == *token) {
            Some(view) => view.by_document.get(id, |id| (view.in_scope)(&capability, id)),
            None => capability,
        }
    }

    fn workspace_capability(&self, token: &AnyToken) -> Option<Rc<dyn Any>> {
        self.workspace_capabilities
            .borrow()
            .iter()
            .find(|(t, _)| t == token)
            .map(|(_, c)| c.clone())
    }

    fn build_document_capability(
        &self,
        plugin: &AnyPlugin,
        session: &Rc<Session>,
    ) -> Result<Rc<dyn Any>, Error> {
        let key = Rc::as_ptr(plugin);
        if let Some((_, capability)) = session.capabilities.borrow().iter().find(|(p, _)| *p == key)
        {
            return Ok(capability.clone());
        }
        let view = Some(session.clone() as Rc<dyn SessionView>);
        let capability = match &plugin.create {
            Some(create) => {
                let cx = ControllerContext::new(
                    self.services(),
                    plugin,
                    view,
                    session.cancel.clone(),
                    session.scope.clone(),
                )?;
                if session.constructing.borrow().contains(&key) {
                    return Err(Error::new(format!(
                        "[kernel] plugin {} is still being created",
                        plugin.id
                    )));
                }
                session.constructing.borrow_mut().push(key);
                let created = create(cx);
                session.constructing.borrow_mut().retain(|p| *p != key);
                let created = created?;
                if let Some(connect) = created.connect {
                    session.connectors.borrow_mut().push((key, connect));
                }
                created.api
            }
            None => {
                let ctx = PluginContext::new(self.services(), plugin, view)?;
                (plugin.capability.as_ref().expect("provider has a capability"))(ctx)?
            }
        };
        session.capabilities.borrow_mut().push((key, capability.clone()));
        Ok(capability)
    }

    fn resolve_capability(
        &self,
        token: &AnyToken,
        document_id: Option<&str>,
    ) -> Result<Rc<dyn Any>, Error> {
        self.guard_usable(&format!("capability(\"{}\")", token.name()))?;
        if let Some(capability) = self.workspace_capability(token) {
            return Ok(self.workspace_view_of(token, capability, document_id));
        }
        let Some(provider) = self.plan.provider_of(token).cloned() else {
            return Err(Error::new(format!("No capability \"{}\".", token.name())));
        };
        let id = document_id.map(str::to_string).or_else(|| self.store.core().active_id.clone());
        // `if (!id)`: an empty id never names a document here.
        let Some(id) = id.filter(|id| !id.is_empty()) else {
            return Err(Error::new(format!(
                "Capability \"{}\" requires an active document.",
                token.name()
            )));
        };
        let Some(session) = self.sessions.borrow().get(&id) else {
            return Err(Error::new(format!(
                "Capability \"{}\" unavailable: no document \"{id}\".",
                token.name()
            )));
        };
        match session.phase.get() {
            Phase::Bringup | Phase::Ready => self.build_document_capability(&provider, &session),
            phase => {
                let shown = match phase {
                    Phase::Opening => "loading",
                    Phase::Locked => "locked",
                    Phase::Error => "error",
                    Phase::Closing => "closing",
                    _ => unreachable!(),
                };
                Err(Error::new(format!(
                    "Capability \"{}\" unavailable: document \"{id}\" is {shown}.",
                    token.name()
                )))
            }
        }
    }

    fn try_resolve(
        &self,
        token: &AnyToken,
        document_id: Option<&str>,
        bringup_counts: bool,
    ) -> Result<Option<Rc<dyn Any>>, Error> {
        if matches!(self.status.get(), KernelStatus::Destroying | KernelStatus::Destroyed) {
            return Ok(None);
        }
        if let Some(capability) = self.workspace_capability(token) {
            return Ok(Some(self.workspace_view_of(token, capability, document_id)));
        }
        let Some(provider) = self.plan.provider_of(token).cloned() else { return Ok(None) };
        let Some(session) = self.session_of(document_id) else { return Ok(None) };
        let usable = match session.phase.get() {
            Phase::Ready => true,
            Phase::Bringup => bringup_counts,
            _ => false,
        };
        if !usable {
            return Ok(None);
        }
        self.build_document_capability(&provider, &session).map(Some)
    }

    fn document_handle_of(&self, document_id: Option<&str>) -> Option<Rc<dyn DocumentHandle>> {
        let session = self.session_of(document_id)?;
        match session.phase.get() {
            Phase::Bringup | Phase::Ready => session.handle(),
            _ => None,
        }
    }

    // ── document lifecycle ────────────────────────────────────────────────────

    fn next_ticket(&self) -> String {
        self.ticket.set(self.ticket.get() + 1);
        format!("pending:{}", self.ticket.get())
    }

    /// Slices, event subscription, plugin inits and effect setup: every
    /// release deferred into the session scope, every await followed by a
    /// checkpoint. Entirely pre-commit.
    async fn bring_up(this: Rc<Inner>, session: Rc<Session>, snapshot: Value) -> Result<(), Error> {
        // A connection can spend time fetching history. Even strict
        // capability lookups must wait until the document's plugins can
        // safely be constructed.
        session.phase.set(Phase::Opening);
        let handle = session.handle().expect("handle");
        let mut render_policy = continuous_render_policy();
        if handle.has("render") {
            // `(await handle.render?.getPolicy()) ?? CONTINUOUS_RENDER_POLICY`, best-effort
            if let Ok(policy) = handle.call("render.getPolicy", None, Vec::new()).await
                && !policy.is_null()
                && !crate::is_undefined(&policy)
            {
                render_policy = policy;
            }
        } else {
            rt::tick().await; // `await undefined`
        }
        Self::checkpoint(&session)?;
        let page_count = snapshot.get("pageCount").and_then(Value::as_u64).unwrap_or(0) as u32;
        session.page_view.set_engine_pages(&snapshot);
        // `session.pageView.refresh()` throws out of bringUp, as there.
        session.page_view.refresh()?;
        let view = session.page_view.current();
        *session.staged_meta.borrow_mut() = Some(Rc::new(DocumentMeta {
            id: session.id(),
            instance_id: session.instance_id.clone(),
            name: session.name.borrow().clone(),
            page_count,
            has_unsaved_changes: false,
            pages: view.pages,
            page_labels: view.labels,
            pending_pages: crate::page_view::no_pending_pages(),
            pages_sequence: 0,
            render_policy,
        }));

        let burst = Rc::downgrade(&session);
        session.scope.defer_fn(move || {
            if let Some(session) = burst.upgrade() {
                session.burst.borrow_mut().take();
            }
        });
        let weak = Rc::downgrade(&this);
        let s = Rc::downgrade(&session);
        // How many events carried the engine's pages, and how many reads of them started.
        let layouts_seen = Rc::new(Cell::new(0u64));
        let page_reads = Rc::new(Cell::new(0u64));
        // The stream skipped events, a page change maybe among them: read the
        // pages again. A page event that arrives meanwhile carries pages at
        // least as new, and only the last read counts.
        let read_pages_again = {
            let (weak, s) = (weak.clone(), s.clone());
            let (layouts_seen, page_reads) = (layouts_seen.clone(), page_reads.clone());
            move || {
                let (Some(this), Some(session)) = (weak.upgrade(), s.upgrade()) else { return };
                let Some(handle) = session.handle() else { return };
                let seen = layouts_seen.get();
                page_reads.set(page_reads.get() + 1);
                let read = page_reads.get();
                let list = handle.call("pages.list", None, Vec::new());
                let (layouts_seen, page_reads) = (layouts_seen.clone(), page_reads.clone());
                rt::spawn(async move {
                    match list.await {
                        Ok(snapshot) => {
                            if session.cancel.aborted()
                                || layouts_seen.get() != seen
                                || page_reads.get() != read
                            {
                                return;
                            }
                            session.page_view.set_engine_pages(&snapshot);
                            this.refresh_pages(&session);
                        }
                        Err(error) => {
                            if !session.cancel.aborted() {
                                (this.report)(&error);
                            }
                        }
                    }
                });
            }
        };
        let unsubscribe = handle.subscribe(Rc::new(move |event: &Value| {
            let (Some(this), Some(session)) = (weak.upgrade(), s.upgrade()) else { return };
            session.engine_events.set(session.engine_events.get() + 1);
            // Until plugins subscribe, only the staged document changes. A
            // burst must never hold notifications for other tabs while the
            // app waits for its next message.
            if session.phase.get() != Phase::Opening {
                let tx = event.pointer("/origin/transaction");
                let id = tx.and_then(|t| t["id"].as_str());
                let old = if session
                    .burst
                    .borrow()
                    .as_ref()
                    .is_some_and(|(open, _)| Some(open.as_str()) != id)
                {
                    session.burst.borrow_mut().take()
                } else {
                    None
                };
                drop(old);
                if session.burst.borrow().is_none()
                    && tx.is_some_and(|t| {
                        t["index"] == 0 && t["count"].as_u64().is_some_and(|n| n > 1)
                    })
                    && let Some(id) = id
                {
                    *session.burst.borrow_mut() = Some((id.into(), this.store.hold()));
                }
            }
            let changes_document = !matches!(
                event["type"].as_str(),
                Some(
                    "stream.desynced"
                        | "document.versioned"
                        | "signatures.prepared"
                        | "signatures.cancelled"
                )
            );
            if changes_document {
                session.changes_seen.set(session.changes_seen.get() + 1);
                if session.handle().is_some_and(|h| h.is_local()) {
                    session.change_count.set(session.change_count.get() + 1);
                    this.set_unsaved_changes(&session, true);
                }
            }
            // Page mutation events (rotate, move, delete, insert, restore)
            // carry the engine's pages, the same list pages.list() returns,
            // so they replace the engine's pages whole; the page view
            // replays the pending changes on top. Own and remote
            // (collaborator) mutations arrive alike.
            // When the stream skipped events (`stream.desynced`), the list is read again.
            if let Some(layout) = crate::page_view::layout_from_event(event) {
                layouts_seen.set(layouts_seen.get() + 1);
                session.page_view.set_engine_pages(layout);
            }
            if event["type"] == "stream.desynced" {
                read_pages_again();
            }
            session.page_view.fold(event);
            this.refresh_pages(&session);
        }));
        session.scope.defer_fn(move || unsubscribe.call());

        // The app's sync connection starts before any plugin exists, so
        // before any write, and ends after every plugin is torn down and
        // before the engine's document closes.
        let connection = session.sync.borrow().clone().filter(ViewerSync::is_connection);
        let connected = connection.and_then(|connection| {
            connect_sync(&connection, &handle, &session.id(), this.report.clone())
        });
        if let Some(connected) = connected {
            let connected = Rc::new(connected);
            let ready = connected.ready.clone();
            // Setup may resolve after cancellation wins the race. Only a
            // published document enters `finish_edits` and needs its last
            // sends to finish before the connection ends.
            let (ending, clock, s) = (connected, this.clock.clone(), Rc::downgrade(&session));
            session.scope.defer(Box::new(move || {
                let Some(session) = s.upgrade() else { return Ok(None) };
                let deadline = Self::close_wait_of(&session, &clock);
                let finishing = session.finishing.borrow().is_some();
                Ok(Some(OpenSyncConnection::end(&ending, &deadline, finishing)))
            }));
            if let Some(ready) = ready {
                // Unlock leaves the password prompt in the slot until the
                // document opens.
                let locked = this
                    .store
                    .core()
                    .pending
                    .get(&session.id())
                    .is_some_and(|slot| slot.status == PendingStatus::Locked);
                if locked {
                    this.publish_pending_slot(&session, false);
                }
                if let Err(cause) = rt::returned(Self::engine_call(&session, ready, None)).await {
                    // Only the session can cancel the open. An app's own
                    // AbortError fails it.
                    Self::checkpoint(&session)?;
                    return Err(crate::error::plugin_error(
                        "operation-failed",
                        "documents",
                        format!("initial sync of \"{}\" failed", session.id()),
                        Some(cause.to_canonical()),
                        None,
                    ));
                }
            }
            Self::checkpoint(&session)?;
        }
        session.phase.set(Phase::Bringup);

        for plugin in &this.document_plugins {
            // The lease is the write authority for this instance's slice.
            let lease = this.store.lease_with_text(
                &slice_key(&plugin.id, Some(&session.id())),
                plugin.reducer.clone(),
                (plugin.initial_state)(),
                plugin.to_json.clone(),
                plugin.to_text.clone(),
                Some(session.instance_id.clone()),
            );
            session.leases.borrow_mut().push((Rc::as_ptr(plugin), lease.clone()));
            session.scope.defer_fn(move || lease.revoke()); // LIFO: reverse dependency order
        }
        for plugin in &this.document_plugins {
            if plugin.create.is_some() {
                continue;
            }
            if let Some(init) = &plugin.init {
                let ctx = PluginContext::new(
                    this.services(),
                    plugin,
                    Some(session.clone() as Rc<dyn SessionView>),
                )?;
                match init(ctx)? {
                    Some(promise) => promise.await?,
                    None => rt::tick().await,
                }
            } else {
                rt::tick().await; // `await plugin.init?.(...)` on a plugin without one
            }
            Self::checkpoint(&session)?;
        }
        let hold = this.store.hold();
        for plugin in &this.document_plugins {
            if let Some(effects) = &plugin.effects {
                let ctx = PluginContext::new(
                    this.services(),
                    plugin,
                    Some(session.clone() as Rc<dyn SessionView>),
                )?;
                effects(EffectContext { ctx })?;
            }
            if plugin.create.is_some() {
                // Cheap eager construction, in dependency order.
                this.build_document_capability(plugin, &session)?;
                let key = Rc::as_ptr(plugin);
                let connect = session
                    .connectors
                    .borrow()
                    .iter()
                    .find(|(p, _)| *p == key)
                    .map(|(_, c)| c.clone());
                if let Some(connect) = connect {
                    connect()?;
                }
                let starts: Vec<_> = session
                    .mirror_starts
                    .borrow()
                    .iter()
                    .filter(|(id, _)| id == &plugin.id)
                    .map(|(_, f)| f.clone())
                    .collect();
                for start in starts {
                    start();
                }
            }
        }
        drop(hold);
        let weak = Rc::downgrade(&session);
        let off = handle.subscribe(Rc::new(move |event| {
            if let Some(session) = weak.upgrade()
                && let Some(id) = crate::mirror::last_event_of(event)
            {
                let close = session.burst.borrow().as_ref().is_some_and(|(open, _)| open == id);
                if close {
                    let held = session.burst.borrow_mut().take();
                    drop(held);
                }
            }
        }));
        session.scope.defer_fn(move || off.call());
        Self::checkpoint(&session)
    }

    /// `openDocument`: `slot_id` is a failed document's tab, which `retry`
    /// opens again in place.
    fn open_document(
        &self,
        input: OpenSource,
        options: OpenOptions,
        hold: Option<Rc<HostHold>>,
        slot_id: Option<String>,
        signal: Option<AbortSignal>,
    ) -> Promise<Value> {
        // Before anything can refuse the open: the host gets back what the
        // source names when its hold drops.
        let hold = hold.or_else(|| HostHold::of(&input, &options));
        if signal.as_ref().is_some_and(AbortSignal::aborted) {
            return Promise::rejected(crate::error::plugin_error(
                "operation-cancelled",
                "documents",
                "the open was cancelled",
                None,
                None,
            ));
        }
        // An async function: its synchronous throws are rejections, and the
        // operation it returns is adopted.
        let (session, done) = match self.reserve_and_open_as(input, options, hold, slot_id) {
            Ok(reserved) => reserved,
            Err(error) => {
                return Promise::rejected(crate::error::to_plugin_error("documents", &error));
            }
        };
        let (this, opened_session) = (self.this.upgrade().expect("kernel"), session.clone());
        // `openedResult(await done)`: read when the caller hears of it, so a
        // document closed by then is refused.
        let opened =
            document_errors(adopt(done).convert(move |_| this.opened_result(&opened_session)));
        // Cancelling closes the document while it opens; once it's open, the
        // signal is spent.
        if let Some(signal) = signal {
            let inner = self.this.upgrade().expect("kernel");
            let registration = signal.on_abort(Rc::new(move |_| {
                inner.close_session(&session);
            }));
            opened.on_settle(move |_| signal.remove(registration));
        }
        opened
    }

    /// Reserve the tab slot synchronously and start the open; the slot id at
    /// once, and the open's promise.
    fn reserve_and_open(
        &self,
        input: OpenSource,
        options: OpenOptions,
        hold: Option<Rc<HostHold>>,
    ) -> Result<(Rc<Session>, Promise<Value>), Error> {
        self.reserve_and_open_as(input, options, hold, None)
    }

    /// `syncOf(options)`: the `sync` a document opens with, its own, else
    /// the viewer's. A document's `null` is its own answer (no sync), so
    /// only a `sync` left out takes the viewer's. `None` when neither names
    /// one. As JSON: the viewer's may be a connection.
    fn sync_of(&self, own: Option<Value>) -> Option<Value> {
        own.or_else(|| {
            let viewer = self.viewer_settings.get();
            viewer.get("sync").filter(|v| !v.is_null() && !crate::is_undefined(v)).cloned()
        })
    }

    /// `syncOf(options)` as the kernel connects it: the document's own
    /// `sync`, else the viewer's, a connection read from the settings'
    /// table. A `sync` member of the engine options that is no order (a
    /// host's own object) is the document's own and connects nothing.
    fn connection_of(
        &self,
        own: Option<&ViewerSync>,
        member: Option<&Value>,
    ) -> Option<ViewerSync> {
        if let Some(own) = own {
            return Some(own.clone());
        }
        if let Some(member) = member {
            return ViewerSync::from_json(member);
        }
        let viewer = self.viewer_settings.get();
        viewer.get("sync").and_then(|sync| self.sync_connections.of_json(sync))
    }

    /// `engineOptionsOf(options)`: the engine's open options for a
    /// document, its own, and the viewer's `scope`, `identity`,
    /// `annotationNamePrefix` and `sync` where it has none. A document's own
    /// replace the viewer's, never merge. Of `sync` the engine gets the
    /// order; the connection is the kernel's to make. The viewer's come
    /// after the document's own members, in the order the spread puts them.
    fn engine_options_of(
        &self,
        sync: Option<&ViewerSync>,
        mut engine_options: serde_json::Map<String, Value>,
    ) -> serde_json::Map<String, Value> {
        let member = engine_options.shift_remove("sync").filter(|v| !crate::is_undefined(v));
        let own_sync = sync.map(ViewerSync::order).or(member);
        if let Some(order) = self.sync_of(own_sync).as_ref().and_then(sync_order_of) {
            engine_options.insert("sync".into(), order);
        }
        let viewer = self.viewer_settings.get();
        for key in ["annotationNamePrefix", "scope", "identity"] {
            if engine_options.get(key).is_none_or(|v| v.is_null() || crate::is_undefined(v))
                && let Some(value) =
                    viewer.get(key).filter(|v| !v.is_null() && !crate::is_undefined(v))
            {
                engine_options.insert(key.into(), value.clone());
            }
        }
        engine_options
    }

    fn reserve_and_open_as(
        &self,
        input: OpenSource,
        options: OpenOptions,
        hold: Option<Rc<HostHold>>,
        reuse_id: Option<String>,
    ) -> Result<(Rc<Session>, Promise<Value>), Error> {
        self.guard_usable("documents.open()")?;
        let hold = hold.or_else(|| HostHold::of(&input, &options));
        let recorded = (input.clone(), options.clone(), hold);
        let member = options.engine.get("sync").filter(|v| !crate::is_undefined(v));
        let sync = sync_at_open(self.connection_of(options.sync.as_ref(), member));
        let engine_options = self.engine_options_of(options.sync.as_ref(), options.engine);
        let OpenOptions { activate, name, .. } = options;
        let requested_id = reuse_id.clone().unwrap_or_else(|| match &input {
            OpenSource::Thunk(_) => self.next_ticket(),
            OpenSource::Input(value) => id_of_input(value).unwrap_or_else(|| self.next_ticket()),
        });
        let session = self.create_session(requested_id.clone(), name);
        // A retry takes the id of the failed session, which keeps it until
        // nothing refuses the retry.
        if let Some(reuse_id) = &reuse_id {
            self.sessions.borrow_mut().delete(reuse_id);
        }
        self.claim_id(&session, &requested_id)?;
        *session.source.borrow_mut() = Some(recorded);
        *session.sync.borrow_mut() = sync;
        self.publish_pending_slot(&session, activate.unwrap_or(true));

        let this = self.this.upgrade().expect("kernel");
        let s = session.clone();
        let run = async move {
            let result = Self::open_steps(this.clone(), s.clone(), input, engine_options).await;
            match result {
                Ok(()) => Ok(Value::Null),
                Err(error) => {
                    if is_cancelled(&error) {
                        return Err(error);
                    }
                    if s.phase.get() == Phase::Closing || is_abort_like(&error) {
                        return Err(cancelled(&format!("closed while opening: {}", s.id())));
                    }
                    // A download can fail before the last close has finished,
                    // and a retry opens at once.
                    this.wait_for_close(&s).await?;
                    let _ = s.scope.dispose().await;
                    // A close that won during the rollback owns the tab: the
                    // open turns into its cancellation (`reserveAndOpen`).
                    Self::checkpoint(&s)?;
                    s.phase.set(Phase::Error);
                    this.publish_error(&s, error.clone());
                    Err(error)
                }
            }
        };
        let done = self.begin_operation(&session, run)?;
        Ok((session, done))
    }

    async fn open_steps(
        this: Rc<Inner>,
        session: Rc<Session>,
        input: OpenSource,
        engine_options: serde_json::Map<String, Value>,
    ) -> Result<(), Error> {
        let mut source = match input {
            OpenSource::Thunk(thunk) => {
                // A synchronous throw skips `engineCall`: it leaves
                // `input(signal)` before there is a promise to race.
                let produced = thunk(session.cancel.clone())?;
                let on_late: Rc<dyn Fn(Value) -> Result<Option<Promise<()>>, Error>> =
                    Rc::new(|late| {
                        drop(HostHold::of_value(&late));
                        Ok(None)
                    });
                let value =
                    rt::returned(Self::engine_call(&session, produced, Some(on_late))).await?;
                *session.produced.borrow_mut() = HostHold::of_value(&value);
                value
            }
            OpenSource::Input(value) => value,
        };
        // As for the options: an `undefined` member is no member.
        if let Value::Object(members) = &mut source {
            members.retain(|_, member| !crate::is_undefined(member));
        }
        Self::checkpoint(&session)?;
        // A URL is downloaded here, under the loading tab; closing the tab
        // stops the download.
        if is_url_source(&source) {
            let download = fetch_url_source(&source, session.cancel.clone(), this.current_fetch());
            // A file that lands after close() won goes back to its host.
            let on_late: Rc<dyn Fn(Value) -> Result<Option<Promise<()>>, Error>> =
                Rc::new(|late: Value| {
                    drop(HostHold::of_value(&late));
                    Ok(None)
                });
            source = rt::returned(Self::engine_call(&session, download, Some(on_late))).await?;
            *session.produced.borrow_mut() = HostHold::of_value(&source);
            Self::checkpoint(&session)?;
        }
        if let Some(source_id) = id_of_input(&source) {
            this.rekey_session(&session, &source_id)?;
        }
        this.wait_for_close(&session).await?;
        Self::checkpoint(&session)?;

        let on_late: Rc<dyn Fn(Rc<dyn DocumentHandle>) -> Result<Option<Promise<()>>, Error>> =
            Rc::new(|late: Rc<dyn DocumentHandle>| Ok(Some(close_handle(&late))));
        let options_value = Value::Object(engine_options.clone());
        let handle = rt::returned(Self::engine_call(
            &session,
            this.engine.open(source.clone(), Some(options_value)),
            Some(on_late),
        ))
        .await?;
        let handle = crate::unlock_count::counting_unlocks(handle, session.unlocks.clone());
        *session.handle.borrow_mut() = Some(handle.clone());
        {
            let handle = handle.clone();
            session.scope.defer(Box::new(move || Ok(Some(close_handle(&handle)))));
        }
        Self::checkpoint(&session)?;
        if handle.id() != session.id() {
            this.rekey_session(&session, &handle.id())?;
        }
        this.wait_for_close(&session).await?;
        Self::checkpoint(&session)?;

        let prompt = handle.security().password_prompt();
        if prompt.get("state").and_then(Value::as_str) == Some("required") {
            let password_provided =
                prompt.get("incorrect").and_then(Value::as_bool).unwrap_or(false);
            session.phase.set(Phase::Locked);
            this.publish_locked(&session, password_provided);
            return Ok(());
        }

        let snapshot = rt::returned(Self::engine_call(
            &session,
            handle.call("pages.list", None, Vec::new()),
            None,
        ))
        .await?;
        Self::checkpoint(&session)?;
        rt::returned(Self::bring_up(this.clone(), session.clone(), snapshot)).await?;
        Self::checkpoint(&session)?;
        this.commit_ready(&session);
        Ok(())
    }

    fn unlock_document(&self, id: &str, password: String) -> Promise<()> {
        match self.unlock_document_sync(id, password, None) {
            Ok(promise) => promise,
            Err(error) => Promise::rejected(error),
        }
    }

    fn unlock_document_sync(
        &self,
        id: &str,
        password: String,
        signal: Option<AbortSignal>,
    ) -> Result<Promise<()>, Error> {
        self.guard_usable("documents.unlock()")?;
        let session = self.sessions.borrow().get(id);
        let session = match session {
            Some(s) if s.phase.get() == Phase::Locked && s.handle().is_some() => s,
            _ => {
                return Err(crate::error::plugin_error(
                    "invalid-input",
                    "documents",
                    format!("document is not locked: {id}"),
                    None,
                    None,
                ));
            }
        };
        let handle = session.handle().expect("handle");
        let this = self.this.upgrade().expect("kernel");
        let s = session.clone();
        let run = async move {
            let unlock = crate::cancellable::cancellable(
                "documents",
                signal,
                handle.security().unlock(serde_json::json!({ "password": password })),
            );
            if let Err(error) = rt::returned(Self::engine_call(&s, unlock, None)).await {
                if s.phase.get() == Phase::Closing || is_abort_like(&error) {
                    return Err(cancelled(&format!("closed while opening: {}", s.id())));
                }
                return Err(error);
            }
            Self::checkpoint(&s)?;
            let steps = async {
                let snapshot = rt::returned(Self::engine_call(
                    &s,
                    handle.call("pages.list", None, Vec::new()),
                    None,
                ))
                .await?;
                Self::checkpoint(&s)?;
                rt::returned(Self::bring_up(this.clone(), s.clone(), snapshot)).await?;
                Self::checkpoint(&s)?;
                this.commit_ready(&s);
                Ok::<(), Error>(())
            };
            if let Err(error) = steps.await {
                if is_cancelled(&error) {
                    return Err(error);
                }
                if s.phase.get() == Phase::Closing || is_abort_like(&error) {
                    return Err(cancelled(&format!("closed while opening: {}", s.id())));
                }
                let _ = s.scope.dispose().await;
                // As in the open (`unlockDocument`).
                Self::checkpoint(&s)?;
                s.phase.set(Phase::Error);
                this.publish_error(&s, error.clone());
                return Err(error);
            }
            Ok(Value::Null)
        };
        let operation = self.begin_operation(&session, run)?;
        // `return beginOperation(...)` from an async function adopts the
        // operation. It is still pending here, so the adoption settles one
        // turn after it does, which is what `.then` costs as well.
        Ok(Promise::spawn(async move {
            let result = operation
                .reaction()
                .await
                .map_err(|e| crate::error::to_plugin_error("documents", &e));
            rt::tick().await;
            result.map(|_| ())
        }))
    }

    fn close_document(&self, id: &str) -> Promise<()> {
        let session = self.sessions.borrow().get(id);
        match session {
            None => Promise::spawn(async { Ok(()) }),
            Some(session) => {
                let closing = self.close_session(&session);
                // `await session.close()` inside an async function.
                Promise::spawn(async move { closing.await })
            }
        }
    }

    fn reorder(&self, next: Vec<String>) {
        self.set_core(|core| core.order = next, &core_action(CORE_ORDER_CHANGED));
    }
}

impl Services for Inner {
    fn clock(&self) -> Rc<dyn crate::clock::HostClock> {
        self.clock.clone()
    }
    fn settings(&self, id: &str) -> Option<crate::settings::Settings> {
        self.settings.borrow().get(id).cloned()
    }
    fn engine(&self) -> Rc<dyn Engine> {
        self.engine.clone()
    }
    fn store(&self) -> Rc<Store> {
        self.store.clone()
    }
    fn workspace_scope(&self) -> Scope {
        self.workspace_scope.clone()
    }
    fn workspace_lease(&self, plugin: &PluginDef) -> Option<SliceLease> {
        let key = plugin as *const PluginDef;
        self.workspace_leases.borrow().iter().find(|(p, _)| *p == key).map(|(_, l)| l.clone())
    }
    fn report(&self) -> Report {
        self.report.clone()
    }
    fn resolve(&self, token: &AnyToken, document_id: Option<&str>) -> Result<Rc<dyn Any>, Error> {
        self.resolve_capability(token, document_id)
    }
    fn try_resolve_internal(
        &self,
        token: &AnyToken,
        document_id: Option<&str>,
    ) -> Result<Option<Rc<dyn Any>>, Error> {
        self.try_resolve(token, document_id, true)
    }
    fn document_handle(&self, document_id: Option<&str>) -> Option<Rc<dyn DocumentHandle>> {
        self.document_handle_of(document_id)
    }
    fn observe_dispatch(&self, slice: &str, action: &dyn Action) {
        if let Some(observe) = &self.on_dispatch {
            observe(slice, action);
        }
    }
}

impl Kernel {
    /// The engine handle of document `document_id`, while it is opening or
    /// open (`ctx.documentHandle(id)`); `None` for any other.
    pub fn document_handle(&self, document_id: &str) -> Option<Rc<dyn DocumentHandle>> {
        self.0.document_handle_of(Some(document_id))
    }

    pub fn settings_of(&self, token: &AnyToken) -> Result<crate::settings::Settings, Error> {
        let plugin = self
            .0
            .plan
            .ordered
            .iter()
            .find(|p| p.token.as_ref() == Some(token))
            .ok_or_else(|| Error::new("[kernel] unknown settings token"))?;
        self.0
            .settings
            .borrow()
            .get(&plugin.id)
            .cloned()
            .ok_or_else(|| Error::new("[kernel] plugin declares no settings"))
    }

    /// `createKernel`. Fails where the TypeScript throws: a bad plugin list,
    /// or a workspace capability whose constructor throws.
    pub fn new(
        engine: Rc<dyn Engine>,
        plugins: Vec<AnyPlugin>,
        options: KernelOptions,
    ) -> Result<Kernel, Error> {
        Self::new_with_clock(engine, plugins, options, Rc::new(crate::clock::TimerClock))
    }

    pub fn new_with_clock(
        engine: Rc<dyn Engine>,
        plugins: Vec<AnyPlugin>,
        options: KernelOptions,
        clock: Rc<dyn crate::clock::HostClock>,
    ) -> Result<Kernel, Error> {
        Self::new_with_clock_and_settings(engine, plugins, options, clock, None)
    }

    pub fn new_with_viewer_settings(
        engine: Rc<dyn Engine>,
        plugins: Vec<AnyPlugin>,
        options: KernelOptions,
        registered: Option<Value>,
    ) -> Result<Kernel, Error> {
        Self::new_with_clock_and_settings(
            engine,
            plugins,
            options,
            Rc::new(crate::clock::TimerClock),
            registered,
        )
    }

    pub fn get_settings(&self) -> Rc<Value> {
        self.0.viewer_settings.get()
    }
    /// The viewer settings' [`revision`](crate::settings::Settings::revision).
    pub fn settings_revision(&self) -> u64 {
        self.0.viewer_settings.revision()
    }
    pub fn update_settings(&self, changes: &Value) {
        self.0.write_settings(|settings| settings.update_settings(changes));
    }
    pub fn reset_settings(&self) {
        self.0.write_settings(|settings| settings.reset_settings());
    }
    /// The viewer's `sync` as the settings JSON holds it, to give in an
    /// [`update_settings`](Self::update_settings) change: an order or `null`
    /// as it is, a connection as `{"order", "$syncConnection"}`. The same
    /// connection is always the same value.
    pub fn sync_setting(&self, sync: &ViewerSync) -> Value {
        self.0.sync_connections.to_json(sync)
    }
    /// `updateSettings({ sync })`.
    pub fn set_viewer_sync(&self, sync: &ViewerSync) {
        self.update_settings(&serde_json::json!({ "sync": self.sync_setting(sync) }));
    }
    /// `getSettings().sync`, typed: `None` for a value the host stored that
    /// is neither an order, `null`, nor a connection given here.
    pub fn viewer_sync(&self) -> Option<ViewerSync> {
        let settings = self.0.viewer_settings.get();
        settings.get("sync").and_then(|sync| self.0.sync_connections.of_json(sync))
    }
    /// One of the app's functions as the settings JSON holds it, for an
    /// [`update_settings`](Self::update_settings) change that gives functions and other settings
    /// at once, under the function's [`name`](AppFunction::name). Null is the viewer's own way.
    /// Write the value in the very next change: any other write lets the function go. To give one
    /// function, use [`set_app_function`](Self::set_app_function).
    pub fn app_function_setting(&self, function: &AppFunction) -> Value {
        self.0.function_handles.to_json(function)
    }
    /// Give the viewer one of the app's functions, or none for the viewer's own way. The others
    /// stay. A function that goes in another setting than `name` changes nothing and is reported.
    pub fn set_app_function(&self, name: AppFunctionName, function: Option<AppFunction>) {
        if let Some(other) = function.as_ref().map(AppFunction::name).filter(|given| *given != name)
        {
            let message = format!("{} is no function for {}", other.as_str(), name.as_str());
            (self.0.report)(&crate::error::plugin_error(
                crate::error::code::INVALID_INPUT,
                "platform",
                message,
                None,
                None,
            ));
            return;
        }
        let setting = function.map_or(Value::Null, |given| self.app_function_setting(&given));
        self.update_settings(&serde_json::json!({ name.as_str(): setting }));
    }
    /// Give the viewer the app's functions, all of them at once: one left out goes back to the
    /// viewer's own way. The ones it has already change nothing.
    pub fn set_app_functions(&self, functions: &AppFunctions) {
        self.update_settings(&Value::Object(self.0.function_handles.all_to_json(functions)));
    }
    /// The app's functions as the settings have them now.
    pub fn app_functions(&self) -> AppFunctions {
        self.0.app_functions.all()
    }
    pub fn on_settings_changed(&self) -> EventHookSource<crate::settings::SettingsChanged> {
        self.0.viewer_settings.on_settings_changed()
    }

    pub fn new_with_clock_and_settings(
        engine: Rc<dyn Engine>,
        plugins: Vec<AnyPlugin>,
        options: KernelOptions,
        clock: Rc<dyn crate::clock::HostClock>,
        registered: Option<Value>,
    ) -> Result<Kernel, Error> {
        Self::new_with_viewer_sync(engine, plugins, options, clock, registered, None)
    }

    /// [`new_with_clock_and_settings`](Self::new_with_clock_and_settings),
    /// with the viewer's `sync` registered too (`createKernel({ settings:
    /// { sync } })`), which may be a connection. It replaces a `sync` member
    /// of `registered`.
    pub fn new_with_viewer_sync(
        engine: Rc<dyn Engine>,
        plugins: Vec<AnyPlugin>,
        options: KernelOptions,
        clock: Rc<dyn crate::clock::HostClock>,
        registered: Option<Value>,
        sync: Option<ViewerSync>,
    ) -> Result<Kernel, Error> {
        let sync_connections = crate::sync_connection::SyncConnections::default();
        let registered = match sync {
            None => registered,
            Some(sync) => {
                let mut registered = registered.unwrap_or_else(|| serde_json::json!({}));
                if let Some(members) = registered.as_object_mut() {
                    members.insert("sync".into(), sync_connections.to_json(&sync));
                }
                Some(registered)
            }
        };
        let function_handles = Rc::new(FunctionHandles::default());
        let mut given = function_handles.all_to_json(&options.app_functions);
        given.retain(|_, function| !function.is_null());
        let registered = if given.is_empty() {
            registered
        } else {
            let mut registered = registered.unwrap_or_else(|| serde_json::json!({}));
            if let Some(members) = registered.as_object_mut() {
                members.extend(given);
            }
            Some(registered)
        };
        let report = options
            .report
            .unwrap_or_else(|| Rc::new(|error: &Error| eprintln!("[kernel] {error}")));
        let store = Store::new(report.clone());
        let plan = plan_plugins(&plugins)?;
        let document_plugins =
            plan.ordered.iter().filter(|p| p.scope == PluginScope::Document).cloned().collect();
        let scoped_views = ScopedView::declared(&plan);
        let workspace_scope = Scope::new(report.clone());
        let events = LifecycleEvents::new(&report);
        {
            let events = events.clone();
            workspace_scope.defer_fn(move || events.dispose());
        }
        let weak_store = Rc::downgrade(&store);
        let viewer_settings = crate::settings::Settings::new(
            crate::settings::SettingsDeclaration {
                defaults: serde_json::json!({"identity":null,"scope":null,"sync":null,"annotationNamePrefix":null,"openUri":null,"saveFile":null,"pickFile":null,"alert":null,"printer":null,"fetch":null,"accent":"#3858e9","page":{"background":"#ffffff","shadow":"0 6px 18px rgb(0 0 0 / 0.18)"}}),
                registered,
                whole: ["identity", "sync"]
                    .into_iter()
                    .chain(AppFunctionName::ALL.map(AppFunctionName::as_str))
                    .map(str::to_owned)
                    .collect(),
            },
            Rc::new(move || {
                if let Some(store) = weak_store.upgrade() {
                    store.notify();
                }
            }),
            report.clone(),
        );
        let dispose_viewer = viewer_settings.clone();
        workspace_scope.defer_fn(move || dispose_viewer.dispose());
        let app_functions = ViewerFunctions::new(viewer_settings.clone(), function_handles.clone());
        let platform =
            PlatformCapability::new(options.platform, app_functions.clone(), report.clone());
        let release_closed_sessions = options.release_closed_sessions;
        let inner = Rc::new_cyclic(|this| Inner {
            this: this.clone(),
            viewer_settings,
            sync_connections,
            function_handles,
            app_functions,
            platform,
            engine,
            clock,
            store,
            plan,
            settings: RefCell::new(std::collections::HashMap::new()),
            document_plugins,
            workspace_capabilities: RefCell::new(Vec::new()),
            scoped_views,
            workspace_leases: RefCell::new(Vec::new()),
            workspace_connectors: RefCell::new(Vec::new()),
            workspace_cancel: AbortSignal::new(),
            workspace_scope,
            events,
            sessions: RefCell::new(Sessions::default()),
            last_saves: RefCell::default(),
            instance_counter: Cell::new(0),
            status: Cell::new(KernelStatus::Created),
            start_promise: RefCell::new(None),
            destroy_promise: RefCell::new(None),
            ticket: Cell::new(0),
            report,
            on_dispatch: options.on_dispatch,
            release_closed_sessions,
            printer: options.printer,
            fetch: options.fetch,
            announced_active_id: RefCell::new(None),
            is_writing_core: Cell::new(false),
        });
        let documents: Rc<dyn Any> =
            Rc::new(Documents { inner: Rc::downgrade(&inner), scope: None });
        inner.workspace_capabilities.borrow_mut().push((DOCUMENTS.any().clone(), documents));
        inner
            .workspace_capabilities
            .borrow_mut()
            .push((PLATFORM.any().clone(), Rc::new(inner.platform.clone())));

        for plugin in &inner.plan.ordered {
            if let Some(declaration) = &plugin.settings {
                let store = Rc::downgrade(&inner.store);
                let settings = crate::settings::Settings::new(
                    declaration.clone(),
                    Rc::new(move || {
                        if let Some(store) = store.upgrade() {
                            store.notify();
                        }
                    }),
                    inner.report.clone(),
                );

                inner.settings.borrow_mut().insert(plugin.id.clone(), settings);
            }
            if plugin.scope != PluginScope::Document {
                let lease = inner.store.lease_with_text(
                    &plugin.id,
                    plugin.reducer.clone(),
                    (plugin.initial_state)(),
                    plugin.to_json.clone(),
                    plugin.to_text.clone(),
                    None,
                );
                inner.workspace_leases.borrow_mut().push((Rc::as_ptr(plugin), lease));
            }
        }
        let stores = inner.settings.borrow().values().cloned().collect::<Vec<_>>();
        inner.workspace_scope.defer_fn(move || {
            for settings in stores {
                settings.dispose();
            }
        });
        for plugin in &inner.plan.ordered {
            if plugin.scope == PluginScope::Document {
                continue;
            }
            if let Some(create) = &plugin.create {
                let cx = ControllerContext::new(
                    inner.services(),
                    plugin,
                    None,
                    inner.workspace_cancel.clone(),
                    inner.workspace_scope.clone(),
                )?;
                let created = create(cx)?;
                if let Some(token) = &plugin.token {
                    inner.workspace_capabilities.borrow_mut().push((token.clone(), created.api));
                }
                if let Some(connect) = created.connect {
                    inner.workspace_connectors.borrow_mut().push((Rc::as_ptr(plugin), connect));
                }
            } else if let (Some(token), Some(capability)) = (&plugin.token, &plugin.capability) {
                let ctx = PluginContext::new(inner.services(), plugin, None)?;
                let built = capability(ctx)?;
                inner.workspace_capabilities.borrow_mut().push((token.clone(), built));
            }
        }
        Ok(Kernel(inner))
    }

    pub fn engine(&self) -> Rc<dyn Engine> {
        self.0.engine.clone()
    }

    pub fn documents(&self) -> Documents {
        Documents { inner: Rc::downgrade(&self.0), scope: None }
    }

    pub fn status(&self) -> KernelStatus {
        self.0.status.get()
    }

    /// Whether a plugin in this kernel's config provides `token`, for a
    /// document or the workspace.
    pub fn provides(&self, token: &AnyToken) -> bool {
        self.0.workspace_capability(token).is_some() || self.0.plan.provider_of(token).is_some()
    }

    /// `kernel.capability(token, documentId?)`.
    pub fn capability_any(
        &self,
        token: &AnyToken,
        document_id: Option<&str>,
    ) -> Result<Rc<dyn Any>, Error> {
        self.0.resolve_capability(token, document_id)
    }

    /// `kernel.tryCapability(token, documentId?)`: ready documents only.
    pub fn try_capability_any(
        &self,
        token: &AnyToken,
        document_id: Option<&str>,
    ) -> Result<Option<Rc<dyn Any>>, Error> {
        self.0.try_resolve(token, document_id, false)
    }

    pub fn capability<C: Clone + 'static>(
        &self,
        token: &Token<C>,
        document_id: Option<&str>,
    ) -> Result<C, Error> {
        crate::plugin::downcast(self.capability_any(token.any(), document_id)?, token.name())
    }

    pub fn try_capability<C: Clone + 'static>(
        &self,
        token: &Token<C>,
        document_id: Option<&str>,
    ) -> Result<Option<C>, Error> {
        match self.try_capability_any(token.any(), document_id)? {
            Some(any) => crate::plugin::downcast(any, token.name()).map(Some),
            None => Ok(None),
        }
    }

    pub fn scope_of(&self, token: &AnyToken) -> PluginScope {
        self.0.plan.scope_of(token)
    }

    pub fn subscribe(&self, listener: Rc<crate::store::ChangeListener>) -> Unsubscribe {
        self.0.store.subscribe(listener)
    }

    pub fn store(&self) -> Rc<Store> {
        self.0.store.clone()
    }

    /// `getState()` as canonical JSON.
    pub fn state_json(&self) -> Value {
        self.0.store.state_json()
    }

    /// `getState()` as canonical JSON text, cached per store revision.
    pub fn state_text(&self) -> Rc<str> {
        self.0.store.state_text()
    }

    /// Moves whenever [`state_json`](Self::state_json) could change.
    pub fn state_revision(&self) -> u64 {
        self.0.store.revision()
    }

    /// Moves whenever core changes: a document opened, closed, became ready
    /// or active.
    pub fn core_revision(&self) -> u64 {
        self.0.store.core_revision()
    }

    /// A revision for core and for each slice (`Store::revisions_json`).
    pub fn state_revisions(&self) -> String {
        self.0.store.revisions_json()
    }

    /// `getState().core` as canonical JSON text.
    pub fn core_text(&self) -> Rc<str> {
        self.0.store.core_text()
    }

    /// `getState().plugins[key]` as canonical JSON text.
    pub fn slice_text(&self, key: &str) -> Option<Rc<str>> {
        self.0.store.slice_text(key)
    }

    pub fn core(&self) -> Rc<CoreState> {
        self.0.store.core()
    }

    /// Idempotent: a second call joins the first.
    pub fn start(&self) -> Promise<()> {
        let inner = &self.0;
        if let s @ (KernelStatus::Destroying | KernelStatus::Destroyed | KernelStatus::Failed) =
            inner.status.get()
        {
            return Promise::rejected(Error::new(format!(
                "[kernel] start() on a {} kernel",
                s.as_str()
            )));
        }
        if let Some(start) = inner.start_promise.borrow().clone() {
            return start;
        }
        let this = inner.clone();
        let start = Promise::spawn(async move {
            this.status.set(KernelStatus::Starting);
            let result: Result<(), Error> = async {
                for plugin in this.plan.ordered.clone() {
                    if this.status.get() != KernelStatus::Starting {
                        return Ok(());
                    }
                    if plugin.scope != PluginScope::Document {
                        match &plugin.init {
                            Some(init) => {
                                let ctx = PluginContext::new(this.services(), &plugin, None)?;
                                match init(ctx)? {
                                    Some(promise) => promise.await?,
                                    None => rt::tick().await,
                                }
                            }
                            None => rt::tick().await,
                        }
                    }
                }
                if this.status.get() != KernelStatus::Starting {
                    return Ok(());
                }
                for plugin in this.plan.ordered.clone() {
                    if plugin.scope == PluginScope::Document {
                        continue;
                    }
                    if let Some(effects) = &plugin.effects {
                        let ctx = PluginContext::new(this.services(), &plugin, None)?;
                        effects(EffectContext { ctx })?;
                    }
                    let key = Rc::as_ptr(&plugin);
                    let connect = this
                        .workspace_connectors
                        .borrow()
                        .iter()
                        .find(|(p, _)| *p == key)
                        .map(|(_, c)| c.clone());
                    if let Some(connect) = connect {
                        connect()?;
                    }
                }
                this.status.set(KernelStatus::Started);
                Ok(())
            }
            .await;
            if let Err(error) = result {
                this.status.set(KernelStatus::Failed);
                let _ = this.workspace_scope.dispose().await;
                this.workspace_capabilities.borrow_mut().clear();
                return Err(error);
            }
            Ok(())
        });
        *inner.start_promise.borrow_mut() = Some(start.clone());
        start
    }

    /// Idempotent: every call returns the same promise. Never rejects.
    pub fn destroy(&self) -> Promise<()> {
        let inner = &self.0;
        if let Some(destroy) = inner.destroy_promise.borrow().clone() {
            return destroy;
        }
        let this = inner.clone();
        let destroy = Promise::spawn(async move {
            // Documents that track annotation records finish their edits
            // while the kernel is whole. Without one, nothing is awaited
            // before the status changes.
            let sessions = this.sessions.borrow().values();
            let finishing: Vec<Promise<()>> =
                sessions.iter().filter_map(|session| this.finishing_of(session)).collect();
            if !finishing.is_empty() {
                all_settled(finishing).await;
            }
            let was_failed = this.status.get() == KernelStatus::Failed;
            this.status.set(KernelStatus::Destroying); // an in-flight start exits at its next check
            this.workspace_cancel.abort(cancelled("kernel destroyed"));
            let start = this.start_promise.borrow().clone();
            match start {
                Some(start) => {
                    // `await startPromise?.catch(...)`: the `.catch` reaction,
                    // then the await's own turn.
                    if let Err(error) = start.await
                        && !is_cancelled(&error)
                        && !was_failed
                    {
                        (this.report)(&error);
                    }
                    rt::tick().await;
                }
                None => rt::tick().await,
            }
            let sessions = this.sessions.borrow().values();
            let closes: Vec<Promise<()>> = sessions.iter().map(|s| this.close_session(s)).collect();
            all_settled(closes).await;
            this.sessions.borrow_mut().0.clear();
            let _ = this.workspace_scope.dispose().await;
            this.workspace_capabilities.borrow_mut().clear();
            this.store.destroy();
            this.status.set(KernelStatus::Destroyed);
            Ok(())
        });
        *inner.destroy_promise.borrow_mut() = Some(destroy.clone());
        destroy
    }
}

/// `handle.close()` as a teardown returns it: the engine's
/// `AbortablePromise` itself, which the scope's `await` adopts, not a
/// `.then` of it.
fn close_handle(handle: &Rc<dyn DocumentHandle>) -> Promise<()> {
    handle.call("close", None, Vec::new()).convert(|_| Ok(()))
}

/// `return promise` from an `async` function: the function's own promise
/// adopts it, through a resolve-thenable job that registers one turn after
/// the return, then the reaction one turn after `promise` settles.
pub(crate) fn adopt<T: Clone + 'static>(promise: Promise<T>) -> Promise<T> {
    Promise::spawn(async move {
        rt::tick().await;
        promise.reaction().await
    })
}

/// `Promise.allSettled`, awaited: settles one turn after the last input.
pub(crate) async fn all_settled(promises: Vec<Promise<()>>) {
    let (all, resolver) = Promise::<()>::pending();
    let remaining = Rc::new(Cell::new(promises.len()));
    if promises.is_empty() {
        resolver.resolve(());
    }
    for promise in promises {
        let remaining = remaining.clone();
        let resolver = resolver.clone();
        promise.on_settle(move |_| {
            let remaining = remaining.clone();
            let resolver = resolver.clone();
            rt::spawn(async move {
                rt::tick().await;
                remaining.set(remaining.get() - 1);
                if remaining.get() == 0 {
                    resolver.resolve(());
                }
            });
        });
    }
    let _ = all.await;
}

/// `PrintJob`: one print being staged.
struct PrintJob {
    handle: Rc<dyn DocumentHandle>,
    pages: Vec<Value>,
    layers: Value,
    name: String,
    options: PrintOptions,
}

impl PrintJob {
    fn progress(&self, pages_rendered: usize) -> Result<(), Error> {
        let Some(on_progress) = &self.options.on_progress else { return Ok(()) };
        on_progress(PrintProgress { pages_rendered, page_count: self.pages.len() })
    }

    fn stage_options(&self) -> StageOptions {
        StageOptions { name: self.name.clone(), signal: self.options.signal.clone() }
    }

    fn with_layers(&self, mut options: Value) -> Value {
        if let (Some(target), Some(layers)) = (options.as_object_mut(), self.layers.as_object()) {
            for (key, value) in layers {
                target.insert(key.clone(), value.clone());
            }
        }
        options
    }
}

fn page_ref_of(page: &Value) -> Value {
    page.get("ref").cloned().unwrap_or(Value::Null)
}

/// `stagePdfCopy`: the PDF copy of the pages as they print.
async fn stage_pdf_copy(
    job: &PrintJob,
    printer: &Rc<dyn HostPrinter>,
) -> Result<Rc<dyn StagedPrint>, Error> {
    if !printer.prints_pdf() {
        return Err(crate::error::plugin_error(
            "unsupported",
            "documents",
            "this printer prints no PDF",
            None,
            None,
        ));
    }
    let refs = Value::Array(job.pages.iter().map(page_ref_of).collect());
    let options = job.with_layers(serde_json::json!({ "flatten": { "usage": "print" } }));
    let pdf = crate::cancellable::cancellable(
        "documents",
        job.options.signal.clone(),
        job.handle.call("pages.extract", None, vec![refs, options]),
    )
    .await?;
    let staged = printer.stage_pdf(pdf, job.stage_options()).await?;
    job.progress(job.pages.len())?;
    Ok(staged)
}

/// `stagePictures`: a picture of each page, drawn by the print rules at
/// `dpi`. The TypeScript awaits the image's `blob()` as one more turn; the
/// engine here answers the PNG itself. A picture the host holds is the
/// printer's from `stage()` on, which hands it back; one that no printer gets,
/// as a later page failed or the print was cancelled, goes back here.
async fn stage_pictures(
    job: &PrintJob,
    printer: &Rc<dyn HostPrinter>,
    dpi: crate::print::PrintDpi,
) -> Result<Rc<dyn StagedPrint>, Error> {
    let mut sheets = UnstagedSheets(Vec::with_capacity(job.pages.len()));
    for page in &job.pages {
        let pon = PageRef::from_json(&page_ref_of(page)).map(|r| r.page_object_number);
        let options = job.with_layers(serde_json::json!({
            "usage": "print",
            "viewport": { "kind": "dpi", "dpi": dpi },
            "format": "png",
        }));
        // One that arrives when the print is over goes back as well.
        let drawn = MadeFiles::default();
        let image = crate::cancellable::cancellable(
            "documents",
            job.options.signal.clone(),
            drawn.making(job.handle.call("page.render.image", pon, vec![options])),
        )
        .await
        .inspect_err(|_| drawn.give_back())?;
        let size = |axis: &str| page.get("size").and_then(|s| s.get(axis)).and_then(Value::as_f64);
        sheets.0.push(PrintSheet {
            image,
            width_pt: size("width").unwrap_or(0.0),
            height_pt: size("height").unwrap_or(0.0),
        });
        job.progress(sheets.0.len())?;
    }
    printer.stage(std::mem::take(&mut sheets.0), job.stage_options()).await
}

/// Pictures drawn for a printer that does not have them yet.
struct UnstagedSheets(Vec<PrintSheet>);

impl Drop for UnstagedSheets {
    fn drop(&mut self) {
        self.0.iter().for_each(|sheet| crate::bytes::release_host(&sheet.image));
    }
}

/// `restage(as, signal)`: stage the print again, as `quality`, in place of
/// what was staged.
#[derive(Clone)]
struct Restage {
    this: Rc<Inner>,
    session: Rc<Session>,
    printer: Rc<dyn HostPrinter>,
    options: PrintOptions,
    current: Rc<RefCell<crate::print::Staged>>,
}

impl Restage {
    async fn run(&self, quality: PrintQuality, signal: Option<AbortSignal>) -> Result<(), Error> {
        let options = PrintOptions {
            pages: self.options.pages.clone(),
            include_annotations: self.options.include_annotations,
            on_progress: None,
            signal,
        };
        let fresh = self.this.stage_print(&self.session, &self.printer, quality, options).await?;
        let previous = self.current.borrow().staged.clone();
        previous.dispose();
        *self.current.borrow_mut() = crate::print::Staged {
            staged: fresh.staged.clone(),
            quality: fresh.quality,
            changes_seen: fresh.changes_seen,
        };
        Ok(())
    }
}

fn no_open_document(verb: &str) -> Error {
    let message = format!("no open document to {verb}");
    crate::error::plugin_error("not-ready", "documents", message, None, None)
}

/// Whether the user may take the document's file: refused without `doc.download`.
fn may_download(handle: &Rc<dyn DocumentHandle>, verb: &str) -> Result<(), Error> {
    if handle.security().allows("doc.download") {
        return Ok(());
    }
    let message = format!("documents.{verb} requires doc.download");
    Err(crate::error::plugin_error("permission-denied", "documents", message, None, None)
        .with("permission", "doc.download"))
}

/// `readPdf(mode)`: the PDF as the engine writes it, with every change.
fn read_pdf(handle: &Rc<dyn DocumentHandle>, mode: &Option<Value>) -> EngineCall<Value> {
    let options =
        mode.as_ref().map_or_else(crate::undefined, |mode| serde_json::json!({ "mode": mode }));
    handle.call("download", None, vec![options])
}

/// `untilStopped(task)` of a save: `task`, given up when the caller cancels or the document
/// closes.
fn until_stopped<T: Clone + 'static>(
    signal: &Option<AbortSignal>,
    session: &Session,
    task: Promise<T>,
) -> Promise<T> {
    let while_open = cancellable("documents", Some(session.cancel.clone()), task);
    cancellable("documents", signal.clone(), while_open)
}

/// `isCancel`: whether `error` says that the user, or the caller's signal, cancelled.
fn is_cancel(error: &Error) -> bool {
    crate::error::plugin_code_of(error) == "operation-cancelled"
}

/// `openDialog`: open the printer's dialog with what it staged. A user who closes the dialog ends
/// the print, whether the printer says so (an `AbortError`) or, as a browser, can't tell.
async fn open_dialog(staged: Rc<dyn StagedPrint>) -> Result<(), Error> {
    match staged.print().await {
        Err(error) if !is_cancel(&error) => Err(error),
        _ => Ok(()),
    }
}

fn document_errors<T: Clone + 'static>(task: Promise<T>) -> Promise<T> {
    let (out, resolver) = Promise::pending();
    task.on_settle(move |result| {
        resolver.settle(result.clone().map_err(|e| crate::error::to_plugin_error("documents", &e)))
    });
    out
}

impl Documents {
    fn inner(&self) -> Result<Rc<Inner>, Error> {
        self.inner.upgrade().ok_or_else(|| Error::new("[kernel] used after the kernel was dropped"))
    }

    /// `documentsInScope(documents, documentId)`: the registry as seen from
    /// inside one document's scope.
    pub fn in_scope(&self, document_id: &str) -> Documents {
        Documents { inner: self.inner.clone(), scope: Some(Rc::from(document_id)) }
    }

    /// The document a call with an optional id acts on: `id`, else the one
    /// in scope, else (`None`) the active one.
    fn scoped<'a>(&'a self, id: Option<&'a str>) -> Option<&'a str> {
        id.or(self.scope.as_deref())
    }

    pub fn open_with_signal(
        &self,
        input: OpenSource,
        options: OpenOptions,
        signal: AbortSignal,
    ) -> Promise<Value> {
        match self.inner() {
            Ok(inner) => inner.open_document(input, options, None, None, Some(signal)),
            Err(error) => Promise::rejected(error),
        }
    }

    /// [`unlock`](Self::unlock) with the caller's signal: TS has one
    /// `unlockDocument` taking it as an option, so the errors and the turn
    /// the promise settles on are the same.
    pub fn unlock_with_signal(&self, id: &str, password: &str, signal: AbortSignal) -> Promise<()> {
        match self
            .inner()
            .and_then(|inner| inner.unlock_document_sync(id, password.into(), Some(signal)))
        {
            Ok(promise) => promise,
            Err(error) => Promise::rejected(error),
        }
    }

    /// `open(source, options?)`: open a document and make it the active one
    /// (unless `activate` is false). Its tab exists at once; the promise
    /// settles once it is ready, or locked with a password. `conflict` when a
    /// document with its id is open. While one with its id is still closing,
    /// it is `loading` until that close has finished.
    pub fn open(&self, input: OpenSource, options: OpenOptions) -> Promise<Value> {
        match self.inner() {
            Ok(inner) => inner.open_document(input, options, None, None, None),
            Err(error) => Promise::rejected(error),
        }
    }

    /// Re-run a failed open with the same source and options.
    pub fn retry(&self, id: &str) -> Promise<Value> {
        self.retry_with_signal(id, None)
    }

    /// [`retry`](Self::retry) with the caller's signal. One that had fired
    /// before the call leaves the failed document its tab and its id.
    pub fn retry_with_signal(&self, id: &str, signal: Option<AbortSignal>) -> Promise<Value> {
        let inner = match self.inner() {
            Ok(inner) => inner,
            Err(error) => return Promise::rejected(error),
        };
        let id = id.to_string();
        Promise::spawn(async move {
            let session = inner.sessions.borrow().get(&id);
            let recorded = session.as_ref().and_then(|s| {
                (s.phase.get() == Phase::Error).then(|| s.source.borrow().clone()).flatten()
            });
            let Some((source, options, hold)) = recorded else {
                return Err(crate::error::plugin_error(
                    "invalid-input",
                    "documents",
                    format!("{id} didn't fail to open; nothing to retry"),
                    None,
                    None,
                ));
            };
            // In its own tab, which keeps its id and place. The failed session
            // holds nothing (its scope was released when it failed), so the
            // new one takes its id without closing it: the tab never closes.
            let mut options = options;
            options.activate = Some(false);
            let reopened = inner.open_document(source, options, hold, Some(id), signal);
            // `return openDocument(...)` from an async function adopts it.
            rt::tick().await;
            reopened.reaction().await
        })
    }

    /// Change the tab name.
    pub fn rename(&self, id: &str, name: &str) {
        let Ok(inner) = self.inner() else { return };
        let core = inner.store.core();
        let (id, name) = (id.to_string(), name.to_string());
        if core.documents.contains_key(&id) {
            let (i, n) = (id.clone(), name.clone());
            inner.set_core(
                move |core| {
                    if let Some(meta) = core.documents.get_mut(&i) {
                        Rc::make_mut(meta).name = Some(n);
                    }
                },
                &core_action(CORE_DOCUMENT_RENAMED),
            );
        } else if core.pending.contains_key(&id) {
            let (i, n) = (id.clone(), name.clone());
            inner.set_core(
                move |core| {
                    if let Some(meta) = core.pending.get_mut(&i) {
                        meta.name = Some(n);
                    }
                },
                &core_action(CORE_DOCUMENT_RENAMED),
            );
        }
        let session = inner.sessions.borrow().get(&id);
        if let Some(session) = session {
            *session.name.borrow_mut() = Some(name);
        }
    }

    /// Fire every open without awaiting; exactly one activation, decided
    /// now. The reserved ids, in order: a thunk's ticket, and for a refused
    /// reservation the id it asked for. [`on_id_changed`](Self::on_id_changed)
    /// says when one changes.
    pub fn open_all(&self, docs: Vec<InitialDocument>) -> Result<Vec<String>, Error> {
        let inner = self.inner()?;
        inner.guard_usable("documents.openAll()")?;
        let active_index = docs.iter().position(|d| d.active).unwrap_or(0);
        let mut ids = Vec::new();
        for (index, doc) in docs.into_iter().enumerate() {
            let mut options = doc.options;
            options.activate = Some(index == active_index);
            let asked = match &doc.source {
                OpenSource::Thunk(_) => String::new(),
                OpenSource::Input(value) => id_of_input(value).unwrap_or_default(),
            };
            match inner.reserve_and_open(doc.source, options, None) {
                Ok((session, done)) => {
                    done.ignore();
                    ids.push(session.id());
                }
                Err(_) => ids.push(asked),
            }
        }
        Ok(ids)
    }

    pub fn unlock(&self, id: &str, password: &str) -> Promise<()> {
        match self.inner() {
            Ok(inner) => inner.unlock_document(id, password.to_string()),
            Err(error) => Promise::rejected(error),
        }
    }

    /// Close a document and free its memory; the next one becomes active.
    /// Closing one still opening cancels it. Its id can be opened again at
    /// once.
    pub fn close(&self, id: &str) -> Promise<()> {
        match self.inner() {
            Ok(inner) => inner.close_document(id),
            Err(error) => Promise::rejected(error),
        }
    }

    pub fn close_all(&self) -> Promise<()> {
        let Ok(inner) = self.inner() else { return Promise::resolved(()) };
        Promise::spawn(async move {
            let order = inner.store.core().order.clone();
            for id in order {
                inner.close_document(&id).await?;
            }
            Ok(())
        })
    }

    pub fn set_active(&self, id: &str) {
        let Ok(inner) = self.inner() else { return };
        let core = inner.store.core();
        if core.documents.contains_key(id) || core.pending.contains_key(id) {
            let id = id.to_string();
            inner.set_core(|core| core.active_id = Some(id), &core_action(CORE_ACTIVE_CHANGED));
        }
    }

    pub fn get_active_id(&self) -> Option<String> {
        self.inner().ok()?.store.core().active_id.clone()
    }

    pub fn get_active(&self) -> Option<DocInfo> {
        let id = self.get_active_id()?;
        self.get(&id)
    }

    pub fn list(&self) -> Vec<DocInfo> {
        let Ok(inner) = self.inner() else { return Vec::new() };
        let core = inner.store.core();
        core.order
            .iter()
            .filter_map(|id| match core.documents.get(id) {
                Some(meta) => Some(DocInfo::from_meta(meta)),
                None => core.pending.get(id).map(DocInfo::from_pending),
            })
            .collect()
    }

    pub fn get(&self, id: &str) -> Option<DocInfo> {
        let core = self.inner().ok()?.store.core();
        match core.documents.get(id) {
            Some(meta) => Some(DocInfo::from_meta(meta)),
            None => core.pending.get(id).map(DocInfo::from_pending),
        }
    }

    pub fn has(&self, id: &str) -> bool {
        self.inner().is_ok_and(|inner| {
            let core = inner.store.core();
            core.documents.contains_key(id) || core.pending.contains_key(id)
        })
    }

    /// `canOpenFiles()`: whether `open` can open a file from the user's
    /// computer, the engine's answer.
    pub fn can_open_files(&self) -> bool {
        self.inner().is_ok_and(|inner| inner.engine.can_open_files())
    }

    pub fn get_count(&self) -> usize {
        self.inner().map(|inner| inner.store.core().order.len()).unwrap_or(0)
    }

    pub fn get_order(&self) -> Vec<String> {
        self.inner().map(|inner| inner.store.core().order.clone()).unwrap_or_default()
    }

    /// Reorder every tab at once; `ids` must be a permutation of the order.
    pub fn set_order(&self, ids: &[String]) -> Result<(), Error> {
        let inner = self.inner()?;
        let current = inner.store.core().order.clone();
        let mut a = ids.to_vec();
        let mut b = current.clone();
        a.sort();
        b.sort();
        if ids.len() != current.len() || a != b {
            return Err(crate::error::plugin_error(
                "invalid-input",
                "documents",
                "setOrder() needs a permutation of the current order",
                None,
                None,
            ));
        }
        inner.reorder(ids.to_vec());
        Ok(())
    }

    pub fn move_to(&self, id: &str, to_index: i64) {
        let Ok(inner) = self.inner() else { return };
        let core = inner.store.core();
        if !core.documents.contains_key(id) && !core.pending.contains_key(id) {
            return;
        }
        let mut without: Vec<String> = core.order.iter().filter(|x| *x != id).cloned().collect();
        let clamped = to_index.clamp(0, without.len() as i64) as usize;
        without.insert(clamped, id.to_string());
        inner.reorder(without);
    }

    pub fn swap(&self, a: &str, b: &str) {
        let Ok(inner) = self.inner() else { return };
        let core = inner.store.core();
        let (Some(index_a), Some(index_b)) =
            (core.order.iter().position(|x| x == a), core.order.iter().position(|x| x == b))
        else {
            return;
        };
        let mut next = core.order.clone();
        next[index_a] = b.to_string();
        next[index_b] = a.to_string();
        inner.reorder(next);
    }

    /// `download(id?, options)`: the document's file with every change, once deferred plugin work
    /// and held changes have settled, read inside every `around_download` wrap. Afterwards
    /// `hasUnsavedChanges` is false, unless something changed meanwhile. During a
    /// [`save`](Self::save) of the document that waits for its end, as the read is part of it.
    pub fn download(&self, id: Option<&str>, mode: Option<Value>) -> Promise<Value> {
        self.download_with_signal(id, mode, None)
    }
    pub fn download_with_signal(
        &self,
        id: Option<&str>,
        mode: Option<Value>,
        signal: Option<AbortSignal>,
    ) -> Promise<Value> {
        match self.inner() {
            Ok(inner) => inner.download_file(self.scoped(id), mode, false, signal),
            Err(e) => Promise::rejected(to_plugin_error("documents", &e)),
        }
    }
    pub fn download_layer(&self, id: Option<&str>) -> Promise<Value> {
        self.download_layer_with_signal(id, None)
    }
    pub fn download_layer_with_signal(
        &self,
        id: Option<&str>,
        signal: Option<AbortSignal>,
    ) -> Promise<Value> {
        match self.inner() {
            Ok(inner) => inner.download_file(self.scoped(id), None, true, signal),
            Err(e) => Promise::rejected(to_plugin_error("documents", &e)),
        }
    }

    /// `save(id?, options)`: make the PDF with every change, as [`download`](Self::download) does,
    /// and give it to the app's `save_file`, or to the host's. This is what the
    /// `document:download` command does.
    ///
    /// Resolves [`SaveOutcome::Saved`] once the file is stored, or once the host has it where a
    /// host can't say more. Then the document's own did-save action runs, and
    /// `hasUnsavedChanges` is false, unless something changed since the file was made. Resolves
    /// [`SaveOutcome::Cancelled`] when `save_file` rejects with an `AbortError`, and rejects when
    /// it fails: the changes are still unsaved then.
    ///
    /// One save of a document runs at a time, also when it closed and opened again meanwhile with
    /// the same id: a second one waits, and then saves the newest changes. So a `save_file` never
    /// waits for a `save()` of the same document. It may read the document again: a read during a
    /// save is part of it, wherever it's called, and what it read counts as saved once this save
    /// worked. The signal stops a save until `save_file` has the file; from then on it goes on,
    /// also when the document closes. Rejects as `download` does, and `unsupported` when nobody
    /// saves files.
    pub fn save(&self, id: Option<&str>, options: SaveOptions) -> Promise<SaveOutcome> {
        match self.inner() {
            Ok(inner) => inner.save_document(self.scoped(id), options),
            Err(e) => Promise::rejected(to_plugin_error("documents", &e)),
        }
    }

    fn meta_of(&self, id: Option<&str>) -> Option<Rc<DocumentMeta>> {
        let core = self.inner().ok()?.store.core();
        let id = match self.scoped(id) {
            Some(id) => id.to_string(),
            None => core.active_id.clone()?,
        };
        core.documents.get(&id).cloned()
    }

    fn pages_of(&self, id: Option<&str>) -> Option<Rc<Value>> {
        self.meta_of(id).map(|meta| meta.pages.clone())
    }

    /// The page registry of a document, the active one by default: the list
    /// the core holds, the same `Rc` until the document's pages change.
    pub fn list_pages(&self, id: Option<&str>) -> Rc<Value> {
        self.pages_of(id)
            .filter(|pages| pages.is_array())
            .unwrap_or_else(|| Rc::new(Value::Array(Vec::new())))
    }

    pub fn get_page(&self, page: PageRef, id: Option<&str>) -> Option<Value> {
        self.pages_of(id)?.as_array()?.iter().find(|p| page.names(p)).cloned()
    }

    pub fn get_page_at(&self, index: i64, id: Option<&str>) -> Option<Value> {
        let pages = self.pages_of(id)?;
        usize::try_from(index).ok().and_then(|i| pages.as_array()?.get(i).cloned())
    }

    pub fn get_page_index(&self, page: PageRef, id: Option<&str>) -> i64 {
        self.pages_of(id)
            .and_then(|pages| pages.as_array()?.iter().position(|p| page.names(p)))
            .map_or(-1, |i| i as i64)
    }

    pub fn get_revision(&self, id: Option<&str>) -> i64 {
        self.meta_of(id).map_or(-1, |meta| meta.pages_sequence as i64)
    }

    /// The permissions.md chrome exception: print and download.
    pub fn allows(&self, capability: &str, id: Option<&str>) -> bool {
        self.inner().is_ok_and(|inner| inner.allows_on(self.scoped(id), capability))
    }

    /// `canDownload(id?)`: `doc.download`.
    pub fn can_download(&self, id: Option<&str>) -> bool {
        self.allows("doc.download", id)
    }

    /// `getDocument(id?)`: the document's fields (the one in scope, else the
    /// active one, without an id), or `None` when it isn't open.
    pub fn get_document(&self, id: Option<&str>) -> Option<DocInfo> {
        match self.scoped(id) {
            Some(id) => self.get(id),
            None => self.get_active(),
        }
    }

    // ── printing ──────────────────────────────────────────────────────────────

    /// `preparePrint(id?, options)`: wait for changes still on their way,
    /// make the pages as they print, and stage them with the printer.
    pub fn prepare_print(&self, id: Option<&str>, options: PrintOptions) -> Promise<PreparedPrint> {
        match self.inner() {
            Ok(inner) => inner.prepare_print(self.scoped(id), options),
            Err(e) => Promise::rejected(to_plugin_error("documents", &e)),
        }
    }

    /// `print(id?, options)`: `preparePrint()`, then its `print()`, disposed
    /// after.
    pub fn print(&self, id: Option<&str>, options: PrintOptions) -> Promise<()> {
        match self.inner() {
            Ok(inner) => inner.print_document(self.scoped(id), options),
            Err(e) => Promise::rejected(to_plugin_error("documents", &e)),
        }
    }

    /// `getPrintQuality(id?)`: how a print would come out, or `None` when the
    /// document can't be printed.
    pub fn get_print_quality(&self, id: Option<&str>) -> Option<PrintQuality> {
        self.inner().ok().and_then(|inner| inner.print_quality_of(self.scoped(id)))
    }

    /// `canPrint(id?)`: `doc.print`, and the host gave a printer.
    pub fn can_print(&self, id: Option<&str>) -> bool {
        self.inner().is_ok_and(|inner| inner.can_print_on(self.scoped(id)))
    }

    /// `onIdChanged`: a document got its own id while it opens, in place of
    /// the temporary one its tab started with: its source is a function, or
    /// names no id. A retry of a failed document can do this too. Every method
    /// answers to the new id already, and the event comes before anything
    /// reads the documents again. Inert once the kernel is gone.
    pub fn on_id_changed(&self) -> EventHookSource<DocumentIdChanged> {
        self.events().map_or_else(
            || {
                let gone = EventHookSource::new(None);
                gone.dispose();
                gone
            },
            |events| events.id_changed,
        )
    }

    /// The lifecycle events: `onOpened`, `onOpenFailed`, `onLocked`,
    /// `onClosed`, `onActiveChanged`, `onPagesChanged`. Payloads are the
    /// TypeScript's, as JSON.
    pub fn events(&self) -> Option<LifecycleEvents> {
        self.inner().ok().map(|inner| inner.events.clone())
    }
}
