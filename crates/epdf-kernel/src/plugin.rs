//! `PluginDef`, the contexts a plugin receives, and the typed layer plugin
//! crates write against.
//!
//! The kernel works with the erased [`PluginDef`]: state is `Rc<dyn Any>`,
//! actions are `&dyn Action`, capabilities are `Rc<dyn Any>`. A plugin crate
//! uses [`define`] and gets [`Ctx`] and [`EffectCtx`], typed over its own
//! state and action, with the downcasts done once, here.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::marker::PhantomData;
use std::rc::{Rc, Weak};

use serde::Serialize;
use serde_json::Value;

use crate::action::Action;
use crate::engine::{DocumentHandle, Engine};
use crate::error::{Error, code, plugin_error};
use crate::event_hook::EventHookSource;
use crate::geometry::{PageArg, PageRef, PageSpace, PdfEdges};
use crate::guarded::{GuardedLifetime, guard_handle};
use crate::lanes::LatestLane;
use crate::rt::{self, Promise};
use crate::scope::{Scope, Teardown};
use crate::serial_queue::SerialQueue;
use crate::signal::AbortSignal;
use crate::store::{
    Report, SliceJson, SliceLease, SliceReducer, SliceState, SliceText, Store, Unsubscribe,
};
use crate::token::{AnyToken, Token};
use crate::types::{CoreState, DocumentMeta, PluginScope};

pub type CapabilityFn = Rc<dyn Fn(PluginContext) -> Result<Rc<dyn Any>, Error>>;
/// `init`: `Ok(None)` is a synchronous init (still one turn, as `await
/// undefined` is), `Ok(Some)` one to await, `Err` a synchronous throw.
pub type InitFn = Rc<dyn Fn(PluginContext) -> Result<Option<Promise<()>>, Error>>;
pub type EffectsFn = Rc<dyn Fn(EffectContext) -> Result<(), Error>>;
/// A `connect` half: runs once every dependency is constructed. A throw
/// fails the open (document) or the start (workspace).
pub type ConnectFn = Rc<dyn Fn() -> Result<(), Error>>;
/// What `create` returns: the instance's api and, optionally, its connect.
pub struct Created {
    pub api: Rc<dyn Any>,
    pub connect: Option<ConnectFn>,
}
/// `create`: the controller hook, run once per instance.
pub type CreateFn = Rc<dyn Fn(ControllerContext) -> Result<Created, Error>>;
/// `inScope`: a workspace capability as a document's scope sees it.
pub type InScopeFn = Rc<dyn Fn(&Rc<dyn Any>, &str) -> Rc<dyn Any>>;

pub struct PluginDef {
    pub settings: Option<crate::settings::SettingsDeclaration>,
    pub id: String,
    pub token: Option<AnyToken>,
    pub scope: PluginScope,
    pub requires: Vec<AnyToken>,
    pub optional: Vec<AnyToken>,
    pub initial_state: Rc<dyn Fn() -> SliceState>,
    pub reducer: SliceReducer,
    pub to_json: SliceJson,
    /// The slice's text written directly (`PluginBuilder::slice_text`).
    pub to_text: Option<SliceText>,
    pub capability: Option<CapabilityFn>,
    pub init: Option<InitFn>,
    pub effects: Option<EffectsFn>,
    /// The v3 controller hook. A plugin declares either `create` or
    /// `capability` and `effects`.
    pub create: Option<CreateFn>,
    /// `resolvesAnyCapability`: the development guard lets the plugin
    /// resolve tokens it did not declare.
    pub resolves_any_capability: bool,
    /// `inScope`, for a workspace plugin: its capability as a document's
    /// scope sees it.
    pub in_scope: Option<InScopeFn>,
}

pub type AnyPlugin = Rc<PluginDef>;

// ── what a context needs from the kernel ──────────────────────────────────────

pub(crate) trait Services {
    fn clock(&self) -> Rc<dyn crate::clock::HostClock>;
    fn settings(&self, plugin_id: &str) -> Option<crate::settings::Settings>;
    fn engine(&self) -> Rc<dyn Engine>;
    fn store(&self) -> Rc<Store>;
    fn workspace_scope(&self) -> Scope;
    fn workspace_lease(&self, plugin: &PluginDef) -> Option<SliceLease>;
    fn report(&self) -> Report;
    fn resolve(&self, token: &AnyToken, document_id: Option<&str>) -> Result<Rc<dyn Any>, Error>;
    fn try_resolve_internal(
        &self,
        token: &AnyToken,
        document_id: Option<&str>,
    ) -> Result<Option<Rc<dyn Any>>, Error>;
    fn document_handle(&self, document_id: Option<&str>) -> Option<Rc<dyn DocumentHandle>>;
    fn observe_dispatch(&self, slice: &str, action: &dyn Action);
}

/// The slice of a document session a context needs.
pub(crate) trait SessionView {
    /// Add a flush the document runs before anything reads its whole file,
    /// and before a document that tracks annotation records closes.
    fn on_settle(&self, flush: crate::settle::SettleFlush) -> Unsubscribe;
    fn around_download(&self, wrap: crate::settle::DownloadWrap) -> Unsubscribe;
    fn after_save(&self, run: crate::save::SaveFollowUp) -> Unsubscribe;
    fn around_print(&self, wrap: crate::settle::PrintWrap) -> Unsubscribe;
    fn changes(&self) -> crate::changes::DocumentChanges;
    fn page_view(&self) -> crate::page_view::PageView;
    fn add_mirror(&self, plugin_id: &str, start: Rc<dyn Fn()>);
    fn id(&self) -> String;
    /// Unique per open; a reopened id gets a new one.
    fn instance_id(&self) -> String;
    /// How many engine events the document had, counted before any
    /// plugin's own listener hears the event.
    fn engine_events(&self) -> u64;
    /// How many unlocks of the document succeeded. An unlock can upgrade an
    /// open document's rights (the owner password) with no event.
    fn unlocks(&self) -> u64;
    fn handle(&self) -> Option<Rc<dyn DocumentHandle>>;
    fn staged_meta(&self) -> Option<Rc<DocumentMeta>>;
    fn scope(&self) -> Scope;
    fn lease(&self, plugin: &PluginDef) -> Option<SliceLease>;
    /// Whether the session's phase is `closing`: from the first step of
    /// its close on.
    fn closing(&self) -> bool;
}

pub fn slice_key(plugin_id: &str, document_id: Option<&str>) -> String {
    match document_id {
        Some(document_id) => format!("{plugin_id}::{document_id}"),
        None => plugin_id.to_string(),
    }
}

/// `PluginContext`. Cheap to clone. The document id and handle are
/// snapshots taken when the kernel built the context, as in TypeScript: a
/// workspace capability built before any document opened sees no handle.
///
/// State goes through the instance's [`SliceLease`]: once the instance
/// closes, a dispatch is dropped (and reported, once per context) and a read
/// answers the last state.
#[derive(Clone)]
pub struct PluginContext {
    services: Weak<dyn Services>,
    plugin_id: Rc<str>,
    key: Rc<str>,
    document_id: Option<Rc<str>>,
    doc: Option<Rc<dyn DocumentHandle>>,
    session: Option<Rc<dyn SessionView>>,
    lease: SliceLease,
    declared: Rc<Vec<AnyToken>>,
    resolves_any: bool,
    reported_closed: Rc<Cell<bool>>,
}

fn gone() -> Error {
    Error::new("[kernel] used after the kernel was dropped")
}

/// The tokens a plugin may resolve: its `requires` and `optional`, its own
/// token, and the built-in ones.
fn declared_tokens(plugin: &PluginDef) -> Vec<AnyToken> {
    let mut declared: Vec<AnyToken> = crate::plan::built_in_tokens().into_iter().cloned().collect();
    declared.extend(plugin.requires.iter().cloned());
    declared.extend(plugin.optional.iter().cloned());
    if let Some(token) = &plugin.token {
        declared.push(token.clone());
    }
    declared
}

impl PluginContext {
    /// `createPluginContext`. Fails when the instance holds no lease yet:
    /// a document capability resolved before bring-up acquired its slices.
    pub(crate) fn new(
        services: Weak<dyn Services>,
        plugin: &PluginDef,
        session: Option<Rc<dyn SessionView>>,
    ) -> Result<Self, Error> {
        let document_id = session.as_ref().map(|s| Rc::<str>::from(s.id()));
        let live = services.upgrade().ok_or_else(gone)?;
        let lease = match &session {
            Some(session) => session.lease(plugin),
            None => live.workspace_lease(plugin),
        };
        let Some(lease) = lease else {
            return Err(Error::new(format!(
                "[kernel] no state lease for plugin \"{}\" ({})",
                plugin.id,
                document_id.as_deref().unwrap_or("workspace")
            )));
        };
        let doc = match &session {
            Some(session) => session.handle(),
            None => live.document_handle(None),
        };
        Ok(PluginContext {
            key: slice_key(&plugin.id, document_id.as_deref()).into(),
            plugin_id: plugin.id.as_str().into(),
            services,
            document_id,
            doc,
            session,
            lease,
            declared: Rc::new(declared_tokens(plugin)),
            resolves_any: plugin.resolves_any_capability,
            reported_closed: Rc::new(Cell::new(false)),
        })
    }

    /// The development guard: resolving a token the plugin did not declare
    /// is refused. The Rust kernel always runs it, as the vectors were
    /// generated in development.
    fn guard(&self, token: &AnyToken) -> Result<(), Error> {
        if self.resolves_any || self.declared.contains(token) {
            return Ok(());
        }
        Err(Error::new(format!(
            "[kernel] plugin \"{}\" resolved capability \"{}\" without declaring it; \
             add the token to its `requires` or `optional` list.",
            self.plugin_id,
            token.name()
        )))
    }

    fn services(&self) -> Option<Rc<dyn Services>> {
        self.services.upgrade()
    }

    pub fn id(&self) -> &str {
        &self.plugin_id
    }

    pub fn slice_key(&self) -> &str {
        &self.key
    }

    pub fn engine(&self) -> Option<Rc<dyn Engine>> {
        self.services().map(|s| s.engine())
    }

    /// The bound document (document-scoped plugins only).
    pub fn document_id(&self) -> Option<&str> {
        self.document_id.as_deref()
    }

    /// `ctx.doc`.
    pub fn doc(&self) -> Option<Rc<dyn DocumentHandle>> {
        self.doc.clone()
    }

    /// `ctx.documentHandle(id?)`.
    pub fn document_handle(&self, document_id: Option<&str>) -> Option<Rc<dyn DocumentHandle>> {
        let services = self.services()?;
        match (document_id, &self.session) {
            (Some(id), _) => services.document_handle(Some(id)),
            (None, Some(session)) => session.handle(),
            (None, None) => services.document_handle(None),
        }
    }

    /// `ctx.getState()`, erased: the lease's state, the last one once the
    /// instance closed. Always `Some`; the option is for the typed layer.
    pub fn state_any(&self) -> Option<SliceState> {
        Some(self.lease.read())
    }

    /// The instance's lease.
    pub fn lease(&self) -> &SliceLease {
        &self.lease
    }

    pub fn dispatch_any(&self, action: &dyn Action) {
        let Some(services) = self.services() else { return };
        services.observe_dispatch(&self.key, action);
        if self.lease.commit(action) || self.reported_closed.get() {
            return;
        }
        // Reported once per context: a retained callback dispatching into a
        // closed instance is a bug worth surfacing, not a storm worth logging.
        self.reported_closed.set(true);
        (services.report())(&plugin_error(
            code::INSTANCE_CLOSED,
            &self.plugin_id,
            format!(
                "dispatch of \"{}\" after the instance closed ({}); dropped",
                action.action_type(),
                self.lease.instance_id()
            ),
            None,
            None,
        ));
    }

    pub fn subscribe(&self, listener: Rc<crate::store::ChangeListener>) -> Unsubscribe {
        match self.services() {
            Some(services) => services.store().subscribe(listener),
            None => Unsubscribe::noop(),
        }
    }

    pub fn core(&self) -> Rc<CoreState> {
        match self.services() {
            Some(services) => services.store().core(),
            None => Rc::new(CoreState::default()),
        }
    }

    /// `ctx.document()`: the bound document's meta (staged during bring-up),
    /// or for a workspace plugin the active document's.
    pub fn document(&self) -> Option<DocumentMeta> {
        self.document_rc().map(|meta| (*meta).clone())
    }

    /// [`document`](Self::document) as the core holds it: the same `Rc`
    /// while the document's record is unchanged, so a memo can compare it
    /// by identity as the TypeScript compares `ctx.document()`.
    pub fn document_rc(&self) -> Option<Rc<DocumentMeta>> {
        let core = self.core();
        match &self.session {
            Some(session) => {
                core.documents.get(&session.id()).cloned().or_else(|| session.staged_meta())
            }
            None => core.active_id.as_ref().and_then(|id| core.documents.get(id).cloned()),
        }
    }

    pub fn get_any(&self, token: &AnyToken) -> Result<Rc<dyn Any>, Error> {
        self.guard(token)?;
        self.services().ok_or_else(gone)?.resolve(token, self.document_id())
    }

    pub fn for_document_any(
        &self,
        token: &AnyToken,
        document_id: &str,
    ) -> Result<Rc<dyn Any>, Error> {
        self.guard(token)?;
        self.services().ok_or_else(gone)?.resolve(token, Some(document_id))
    }

    pub fn try_get_any(&self, token: &AnyToken) -> Result<Option<Rc<dyn Any>>, Error> {
        self.guard(token)?;
        match self.services() {
            Some(services) => services.try_resolve_internal(token, self.document_id()),
            None => Ok(None),
        }
    }

    /// `ctx.tryForDocument`: `forDocument` for an optional dependency.
    pub fn try_for_document_any(
        &self,
        token: &AnyToken,
        document_id: &str,
    ) -> Result<Option<Rc<dyn Any>>, Error> {
        self.guard(token)?;
        match self.services() {
            Some(services) => services.try_resolve_internal(token, Some(document_id)),
            None => Ok(None),
        }
    }

    pub fn try_for_document<C: Clone + 'static>(
        &self,
        token: &Token<C>,
        document_id: &str,
    ) -> Result<Option<C>, Error> {
        match self.try_for_document_any(token.any(), document_id)? {
            Some(any) => downcast(any, token.name()).map(Some),
            None => Ok(None),
        }
    }

    pub fn get<C: Clone + 'static>(&self, token: &Token<C>) -> Result<C, Error> {
        downcast(self.get_any(token.any())?, token.name())
    }

    pub fn for_document<C: Clone + 'static>(
        &self,
        token: &Token<C>,
        document_id: &str,
    ) -> Result<C, Error> {
        downcast(self.for_document_any(token.any(), document_id)?, token.name())
    }

    /// `ctx.tryGet`: `None` for no provider or no bring-up/ready document. A
    /// capability constructor that throws is a bug and is returned as `Err`.
    pub fn try_get<C: Clone + 'static>(&self, token: &Token<C>) -> Result<Option<C>, Error> {
        match self.try_get_any(token.any())? {
            Some(any) => downcast(any, token.name()).map(Some),
            None => Ok(None),
        }
    }

    /// `ctx.cleanup(fn)`: document-scoped teardowns run when the document
    /// closes, workspace ones when the kernel is destroyed.
    pub fn cleanup(&self, teardown: Teardown) {
        let scope = match &self.session {
            Some(session) => Some(session.scope()),
            None => self.services().map(|s| s.workspace_scope()),
        };
        if let Some(scope) = scope {
            scope.defer(teardown);
        }
    }

    pub fn cleanup_fn(&self, teardown: impl FnOnce() + 'static) {
        self.cleanup(Box::new(move || {
            teardown();
            Ok(None)
        }));
    }

    fn own_scope(&self) -> Option<Scope> {
        match &self.session {
            Some(session) => Some(session.scope()),
            None => self.services().map(|s| s.workspace_scope()),
        }
    }
}

pub fn downcast<C: Clone + 'static>(any: Rc<dyn Any>, name: &str) -> Result<C, Error> {
    any.downcast_ref::<C>().cloned().ok_or_else(|| {
        Error::new(format!("[kernel] capability \"{name}\" is not the type its token names"))
    })
}

/// `EffectContext`: a plugin context plus `watch` and `onAction`, whose
/// subscriptions the owning scope releases.
#[derive(Clone)]
pub struct EffectContext {
    pub ctx: PluginContext,
}

impl std::ops::Deref for EffectContext {
    type Target = PluginContext;
    fn deref(&self) -> &PluginContext {
        &self.ctx
    }
}

impl EffectContext {
    /// The effects-era `watch`, which the TypeScript no longer has (its one
    /// member is `ctx.watch` on the controller context, which
    /// [`ControllerContext::watch`] is). It runs the same [`watch_store`]; it
    /// keeps its `(select, is_equal, handler)` order and infallible `select`
    /// because the conformance probe calls it (`plugin-conformance`
    /// `probe.rs`, `watchActive`).
    pub fn watch<R: Clone + 'static>(
        &self,
        select: impl Fn() -> R + 'static,
        is_equal: impl Fn(&R, &R) -> bool + 'static,
        handler: impl Fn(&R, &R) -> Result<(), Error> + 'static,
    ) -> Unsubscribe {
        let Ok(unsubscribe) = watch_store(&self.ctx, move || Ok(select()), handler, is_equal)
        else {
            unreachable!("an infallible select")
        };
        if let Some(scope) = self.ctx.own_scope() {
            let release = unsubscribe.clone();
            scope.defer_fn(move || release.call());
        }
        unsubscribe
    }

    /// `ctx.onAction(type, handler)`.
    pub fn on_action(
        &self,
        action_type: &str,
        handler: impl Fn(&dyn Action) -> Result<(), Error> + 'static,
    ) -> Unsubscribe {
        let unsubscribe = match self.ctx.services() {
            Some(services) => services.store().subscribe_action_of(action_type, Rc::new(handler)),
            None => Unsubscribe::noop(),
        };
        if let Some(scope) = self.ctx.own_scope() {
            let release = unsubscribe.clone();
            scope.defer_fn(move || release.call());
        }
        unsubscribe
    }
}

// ── the controller context (`controller.ts`) ─────────────────────────────────

/// The context a plugin's `create` receives: the plugin context plus the
/// members the v3 authoring pattern needs. Everything here is bound to one
/// instance's lifetime, so a controller written as plain async code is
/// lifetime-safe by construction. Cheap to clone.
#[derive(Clone)]
pub struct ControllerContext(Rc<ControllerInner>);

struct ControllerInner {
    ctx: PluginContext,
    services: Weak<dyn Services>,
    instance_id: String,
    capability: String,
    lifetime: AbortSignal,
    scope: Scope,
    session: Option<Rc<dyn SessionView>>,
    guarded: RefCell<Option<Rc<dyn DocumentHandle>>>,
    queues: RefCell<HashMap<String, SerialQueue>>,
    lanes: RefCell<HashMap<String, LatestLane>>,
    /// The rows of a page list by object number, the first row of each, for
    /// the page list it was built from.
    page_index: RefCell<Option<(Rc<Value>, HashMap<u32, usize>)>>,
    permissions: RefCell<PermissionMemo>,
    clock: crate::clock::PluginClock,
    /// `runningFlushes`: how many of this instance's settle flushes are
    /// running. While one is, its change queues still stage after the tab
    /// has gone.
    running_flushes: Rc<Cell<u32>>,
}

/// The security service's answers, by `(member, args)`, for one
/// [`PermissionStamp`]. TypeScript asks the service on every check; an
/// answer is kept only while nothing it reads can have changed.
///
/// That rests on an invariant of the engine (the
/// [`DocumentSecurity`](crate::engine::DocumentSecurity) docs): its answers
/// change only with a store write, a document event or an unlock, the
/// counters the stamp reads. An engine that changes rights without any of
/// them is answered from here until one moves, where TypeScript would see
/// the change at once. The bundled engines keep the invariant; a cloud
/// engine is unverified, and the divergence is accepted and pinned by
/// `allows_keeps_an_answer_changed_without_an_event`.
#[derive(Default)]
struct PermissionMemo {
    stamp: Option<PermissionStamp>,
    answers: HashMap<(String, String), bool>,
}

/// What a permission answer reads, as counters: the store's change count,
/// its core revision, the document's engine events, which carry what the
/// engine changes without a store write (a signing's new protection), and
/// its successful unlocks, which change the rights with neither.
#[derive(Clone, Copy, PartialEq, Eq)]
struct PermissionStamp {
    store_changes: u64,
    core_revision: u64,
    engine_events: u64,
    unlocks: u64,
}

impl std::ops::Deref for ControllerContext {
    type Target = PluginContext;
    fn deref(&self) -> &PluginContext {
        &self.0.ctx
    }
}

impl ControllerContext {
    /// `createControllerContext(services, plugin, session, lifetime, scope)`.
    pub(crate) fn new(
        services: Weak<dyn Services>,
        plugin: &PluginDef,
        session: Option<Rc<dyn SessionView>>,
        lifetime: AbortSignal,
        scope: Scope,
    ) -> Result<Self, Error> {
        let ctx = PluginContext::new(services.clone(), plugin, session.clone())?;
        let instance_id = match &session {
            Some(session) => session.instance_id(),
            None => format!("workspace:{}", plugin.id),
        };
        Ok(ControllerContext(Rc::new(ControllerInner {
            ctx,
            services: services.clone(),
            instance_id,
            capability: plugin.id.clone(),
            clock: crate::clock::PluginClock::new(
                services.upgrade().ok_or_else(gone)?.clock(),
                lifetime.clone(),
            ),
            lifetime,
            scope,
            session,
            guarded: RefCell::new(None),
            queues: RefCell::new(HashMap::new()),
            lanes: RefCell::new(HashMap::new()),
            page_index: RefCell::new(None),
            permissions: RefCell::default(),
            running_flushes: Rc::default(),
        })))
    }

    pub fn plugin_context(&self) -> &PluginContext {
        &self.0.ctx
    }

    /// Unique per open of this document; `workspace:<id>` for a workspace plugin.
    pub fn instance_id(&self) -> &str {
        &self.0.instance_id
    }

    /// The instance lifetime: aborted when the document closes, or for a
    /// workspace plugin when the kernel is destroyed.
    pub fn lifetime(&self) -> &AbortSignal {
        &self.0.lifetime
    }

    /// `ctx.isOpen()`: whether this instance is still open, false from the
    /// moment its document starts closing (for a workspace plugin, the
    /// kernel being destroyed), also inside the store subscribers the
    /// close's own steps call. From then on a state write is dropped and
    /// reported. A verb asks it right before it writes state or fires an
    /// event where the close can have come since its last check: a store
    /// subscriber can close the document while a state write runs, before
    /// the event that follows it.
    ///
    /// A document's close marks the session closing, hides the document,
    /// revokes the state lease and only then aborts the lifetime, telling
    /// the store's subscribers of each step as it happens. The kernel's
    /// destroy aborts the lifetime first for a workspace plugin.
    pub fn is_open(&self) -> bool {
        !self.0.lifetime.aborted()
            && self.0.ctx.lease.live()
            && !self.0.session.as_ref().is_some_and(|session| session.closing())
    }

    /// `ctx.whileOpen(task)`: wait for `task` while the instance is open.
    /// When it closes, the task is aborted (if it can be) and the returned
    /// promise rejects `instance-closed` at once. For work a verb waits for
    /// that isn't the engine's, such as an app's callback or a network
    /// check: an engine call through [`doc`](Self::doc) ends at the close
    /// already. An instance already closed rejects straight away. In
    /// `cancellable(signal, while_open(task))`, the caller's cancel reaches
    /// the task too.
    pub fn while_open<T: Clone + 'static>(&self, task: Promise<T>) -> Promise<T> {
        crate::cancellable::race(&self.0.capability, None, task, Some(self.0.lifetime.clone()))
    }

    fn report(&self) -> Report {
        match self.0.services.upgrade() {
            Some(services) => services.report(),
            None => Rc::new(|_: &Error| {}),
        }
    }

    /// Hand an error to the kernel's report. The TypeScript context has no
    /// such member; a Rust plugin uses it for a failure only its typed
    /// boundary can have (a member that does not decode), which the
    /// TypeScript would carry on with.
    pub fn report_error(&self, error: &Error) {
        (self.report())(error);
    }

    /// `ctx.doc`: the guarded handle. A workspace plugin has no bound
    /// document; reading it there is an error, as is a session without a
    /// handle yet.
    pub fn doc(&self) -> Result<Rc<dyn DocumentHandle>, Error> {
        let Some(session) = &self.0.session else {
            return Err(Error::new(format!(
                "[kernel] workspace plugin \"{}\" has no bound document; use ctx.forDocument(token, documentId).",
                self.0.capability
            )));
        };
        let Some(handle) = session.handle() else {
            return Err(plugin_error(
                code::NOT_READY,
                &self.0.capability,
                format!("document {} has no engine handle yet", session.id()),
                None,
                None,
            ));
        };
        let mut guarded = self.0.guarded.borrow_mut();
        Ok(guarded
            .get_or_insert_with(|| {
                guard_handle(
                    handle,
                    GuardedLifetime {
                        signal: self.0.lifetime.clone(),
                        instance_id: self.0.instance_id.clone(),
                    },
                    &self.0.capability,
                )
            })
            .clone())
    }

    pub fn clock(&self) -> crate::clock::PluginClock {
        self.0.clock.clone()
    }

    /// The stamp a permission answer is kept under, or `None` when there
    /// is nothing to key it on: a workspace context, a gone kernel, or a
    /// closed instance, whose engine document may already be gone.
    fn permission_stamp(&self) -> Option<PermissionStamp> {
        if self.0.lifetime.aborted() {
            return None;
        }
        let session = self.0.session.as_ref()?;
        let store = self.0.services.upgrade()?.store();
        Some(PermissionStamp {
            store_changes: store.change_count(),
            core_revision: store.core_revision(),
            engine_events: session.engine_events(),
            unlocks: session.unlocks(),
        })
    }

    /// `ask` of the bound document's security service, answered from the
    /// memo while the stamp it was asked at holds. A failed read answers
    /// `false` and is not kept, so the next check asks again.
    fn permission(
        &self,
        member: &str,
        args: String,
        ask: impl FnOnce(&dyn crate::engine::DocumentSecurity) -> Option<bool>,
    ) -> bool {
        let Ok(doc) = self.doc() else { return false };
        let Some(stamp) = self.permission_stamp() else {
            return ask(&*doc.security()).unwrap_or(false);
        };
        let key = (member.to_string(), args);
        {
            let mut memo = self.0.permissions.borrow_mut();
            if memo.stamp != Some(stamp) {
                memo.answers.clear();
                memo.stamp = Some(stamp);
            }
            if let Some(&answer) = memo.answers.get(&key) {
                return answer;
            }
        }
        let Some(answer) = ask(&*doc.security()) else { return false };
        // The question crossed into the engine; keep the answer only if
        // nothing moved meanwhile.
        if self.permission_stamp() == Some(stamp) {
            self.0.permissions.borrow_mut().answers.insert(key, answer);
        }
        answer
    }

    pub fn allows(&self, permission: &str) -> bool {
        self.permission("allows", permission.to_string(), |security| {
            if permission == "annotations:create" {
                security.try_allows_annotation_create()
            } else {
                security.try_allows(permission)
            }
        })
    }
    pub fn assert_allowed(&self, permission: &str, operation: &str) -> Result<(), Error> {
        if self.allows(permission) {
            Ok(())
        } else {
            Err(plugin_error(
                "permission-denied",
                &self.0.capability,
                format!("{operation} requires {permission}"),
                None,
                None,
            )
            .with("permission", permission))
        }
    }
    /// `allowsField(action, field)`: whether the session may fill in or sign
    /// this form field (`AssignedField`: its `assignment`, else its
    /// `groupId`, and its `name`, by which a signed signature's lock covers
    /// it). The field goes to the engine as it is, so pass the whole field.
    pub fn allows_field(&self, action: &str, field: &Value) -> bool {
        self.permission("allowsField", format!("{action} {field}"), |security| {
            security.try_allows_field(action, field)
        })
    }
    pub fn assert_allowed_field(
        &self,
        action: &str,
        field: &Value,
        operation: &str,
    ) -> Result<(), Error> {
        if self.allows_field(action, field) {
            return Ok(());
        }
        // `field.assignment ?? assignmentOfGroup(field.groupId)`: a field
        // anyone fills in, like one in no group, names the broad permission.
        let group = match field.get("assignment").filter(|a| a.is_object()) {
            Some(assignment) => (assignment["kind"].as_str() == Some("group"))
                .then(|| assignment["groupId"].as_str())
                .flatten(),
            None => field["groupId"].as_str(),
        };
        let permission = if let Some(group) = group {
            format!("fields:{action}:group={group}")
        } else if action == "fill" {
            "doc.forms.fill".into()
        } else {
            "doc.sign".into()
        };
        Err(plugin_error(
            "permission-denied",
            &self.0.capability,
            format!("{operation} requires {permission}"),
            None,
            None,
        )
        .with("permission", permission))
    }

    pub fn notify(&self) {
        if self.0.ctx.lease.live()
            && let Some(s) = self.0.services.upgrade()
        {
            s.store().notify();
        }
    }

    /// `storeChangeCount()`: how many times the store changed (a state
    /// write anywhere, a `notify()`), counted when the change happens, also
    /// while the change stream is held. The input of a read whose answer
    /// comes from functions it can't name the inputs of, such as a command's
    /// `enabled`: it asks them again only after this moved.
    pub fn store_change_count(&self) -> u64 {
        self.0.services.upgrade().map_or(0, |s| s.store().change_count())
    }

    pub fn settings(&self) -> Result<crate::settings::InstanceSettings, Error> {
        self.0
            .services
            .upgrade()
            .and_then(|s| s.settings(&self.0.capability))
            .map(|s| s.for_instance(&self.0.scope))
            .ok_or_else(|| {
                Error::new(format!(
                    "[kernel] plugin \"{}\" declares no settings",
                    self.0.capability
                ))
            })
    }

    /// `ctx.onSettle(flush)`: register what this plugin holds back from
    /// the engine, such as text typed a moment ago or the writes in its
    /// write queue. Before anything reads the whole document
    /// (`documents.download()`, `downloadLayer()`), and before a document
    /// that tracks annotation records closes, the kernel calls every
    /// plugin's `flush` and waits for it: send what's held back, and resolve
    /// once the engine has it. Document-scoped plugins only; unregistered
    /// when the instance closes. The rules are in
    /// `docs/conventions/state-and-sync.md`.
    pub fn on_settle(&self, flush: crate::settle::SettleFlush) -> Result<(), Error> {
        let session = self
            .0
            .session
            .as_ref()
            .ok_or_else(|| Error::new("[kernel] workspace plugin has no document to settle"))?;
        // Only a plugin still finishing its own edits may stage writes after the tab leaves.
        self.listen(session.on_settle(counted_flush(flush, self.0.running_flushes.clone())));
        Ok(())
    }

    /// `ctx.aroundDownload(wrap)`: run `wrap` around each read of the document's file
    /// (`documents.download()`, `download_layer()`, `save()`); first registered runs outermost.
    /// Its flag is true for a save, where the file still has to be saved once it is read: what
    /// belongs after that goes in [`after_save`](Self::after_save). Removed with the instance.
    pub fn around_download(&self, wrap: crate::settle::DownloadWrap) -> Result<(), Error> {
        let session =
            self.0.session.as_ref().ok_or_else(|| {
                Error::new("[kernel] workspace plugin has no document to download")
            })?;
        self.listen(session.around_download(wrap));
        Ok(())
    }

    /// `ctx.afterSave(run)`: run something of the document's own after a save that worked
    /// (`documents.save()`): the app has stored the file, or the host has it. The save waits for
    /// it, so it never waits for a save of the same document itself. When it changes the
    /// document, `hasUnsavedChanges` stays true. The first registered runs last. Not called when
    /// the save failed or was cancelled, or once the document closed. Document-scoped plugins
    /// only; removed with the instance.
    pub fn after_save(&self, run: crate::save::SaveFollowUp) -> Result<(), Error> {
        let session = self.0.session.as_ref().ok_or_else(|| {
            Error::new(format!(
                "[kernel] workspace plugin \"{}\" has no document to save; ctx.afterSave() is for document-scoped plugins.",
                self.0.capability
            ))
        })?;
        self.listen(session.after_save(run));
        Ok(())
    }

    /// `ctx.aroundPrint(wrap)`: run `wrap` around each print of the
    /// document (`documents.print()`, a prepared print's `print()`); first
    /// registered runs outermost. Removed with the instance.
    pub fn around_print(&self, wrap: crate::settle::PrintWrap) -> Result<(), Error> {
        let session = self
            .0
            .session
            .as_ref()
            .ok_or_else(|| Error::new("[kernel] workspace plugin has no document to print"))?;
        self.listen(session.around_print(wrap));
        Ok(())
    }

    /// `ctx.changes`: the document's change queue as this plugin uses it.
    /// A fresh queue per call (TS keeps one per context); every queue of the
    /// instance reads the same running-flush count.
    pub fn changes(&self) -> Result<crate::changes::ChangeQueue, Error> {
        self.0
            .session
            .as_ref()
            .map(|s| {
                s.changes().for_plugin(&self.0.capability, Some(flushing(&self.0.running_flushes)))
            })
            .ok_or_else(|| Error::new("[kernel] workspace plugin has no document changes"))
    }

    fn mirror_environment(&self) -> Result<crate::mirror::MirrorEnvironment, Error> {
        let doc = self.doc()?;
        let session = self.0.session.as_ref().ok_or_else(gone)?;
        let services = self.0.services.upgrade().ok_or_else(gone)?;
        let store = services.store();
        let prefix = self.0.ctx.slice_key().to_string();
        let scope = self.0.scope.clone();
        let lifetime = self.0.lifetime.clone();
        let instance = self.0.instance_id.clone();
        let notify = self.clone();
        // `onDocumentEvent`: each mirror subscribes to the guarded handle
        // itself (context.ts:216), unsubscribed with the instance.
        let events = crate::event_hook::EventHookSource::new(Some(services.report()));
        let feed = events.clone();
        self.listen(doc.subscribe(Rc::new(move |event| feed.emit(event))));
        Ok(crate::mirror::MirrorEnvironment {
            doc: Some(doc),
            lifetime: lifetime.clone(),
            changes: session.changes(),
            pages: session.page_view(),
            events,
            cell: Rc::new(move |name, initial| {
                let lease = store.lease_with_text(
                    &format!("{prefix}/{name}"),
                    Rc::new(|_, _| None),
                    Rc::new(initial),
                    Rc::new(crate::mirror::cell_json),
                    Some(Rc::new(crate::mirror::cell_text)),
                    Some(instance.clone()),
                );
                let revoke = lease.clone();
                scope.defer_fn(move || revoke.revoke());
                if lifetime.aborted() {
                    lease.revoke();
                }
                lease
            }),
            notify: Rc::new(move || notify.notify()),
            report: services.report(),
        })
    }

    pub fn mirror(&self, spec: crate::mirror::MirrorSpec) -> Result<crate::mirror::Mirror, Error> {
        let mirror = crate::mirror::Mirror::new(spec, self.mirror_environment()?);
        let start = mirror.clone();
        self.0
            .session
            .as_ref()
            .unwrap()
            .add_mirror(&self.0.capability, Rc::new(move || start.start()));
        Ok(mirror)
    }

    pub fn page_mirror<T: Clone + 'static>(
        &self,
        spec: crate::page_mirror::PageMirrorSpec<T>,
    ) -> Result<crate::page_mirror::PageMirror<T>, Error> {
        Ok(crate::page_mirror::PageMirror::new(spec, self.mirror_environment()?))
    }

    /// `ctx.events.source()`: a capability event, disposed with the instance.
    pub fn event_source<T: 'static>(&self) -> EventHookSource<T> {
        let hook = EventHookSource::new(Some(self.report()));
        let dispose = hook.clone();
        self.0.scope.defer_fn(move || dispose.dispose());
        hook
    }

    /// `ctx.listen(source, listener)`: the caller subscribes and hands over
    /// the unsubscribe, which the instance runs when it closes.
    pub fn listen(&self, unsubscribe: Unsubscribe) {
        self.0.scope.defer_fn(move || unsubscribe.call());
    }

    /// `ctx.watch(select, handler, isEqual)` (`context.ts`): run `handler(next,
    /// previous)` after any store change that moves `select()`. `select` runs
    /// once now; the subscription goes when the instance closes, or earlier
    /// through the returned unsubscribe.
    ///
    /// The TypeScript's default `isEqual` is `Object.is`; a Rust caller passes
    /// the comparison that is `Object.is` for its value: `==` for a string or
    /// a number, `Rc::ptr_eq` for a value held by reference.
    pub fn watch<R: Clone + 'static>(
        &self,
        select: impl Fn() -> Result<R, Error> + 'static,
        handler: impl Fn(&R, &R) -> Result<(), Error> + 'static,
        is_equal: impl Fn(&R, &R) -> bool + 'static,
    ) -> Result<Unsubscribe, Error> {
        let unsubscribe = watch_store(self, select, handler, is_equal)?;
        self.listen(unsubscribe.clone());
        Ok(unsubscribe)
    }

    /// `ctx.waitFor(predicate, {signal})`: resolves when the predicate holds,
    /// checked now and on every store change; rejects `operation-cancelled`
    /// on the signal, `instance-closed` at close, or with what the predicate
    /// threw.
    pub fn wait_for(
        &self,
        predicate: impl Fn() -> Result<bool, Error> + 'static,
        signal: Option<AbortSignal>,
    ) -> Promise<()> {
        let (promise, resolver) = Promise::<()>::pending();
        let done = Rc::new(Cell::new(false));
        let unsubscribe: Rc<RefCell<Option<Unsubscribe>>> = Rc::default();
        let registrations: Rc<RefCell<(Option<u64>, Option<u64>)>> = Rc::default();
        let lifetime = self.0.lifetime.clone();
        let capability = self.0.capability.clone();
        let finish: Rc<dyn Fn(Result<(), Error>)> = {
            let (done, unsubscribe, registrations) =
                (done.clone(), unsubscribe.clone(), registrations.clone());
            let (lifetime, signal) = (lifetime.clone(), signal.clone());
            Rc::new(move |outcome| {
                if done.get() {
                    return;
                }
                done.set(true);
                if let Some(off) = unsubscribe.borrow_mut().take() {
                    off.call();
                }
                let (on_close, on_cancel) = *registrations.borrow();
                if let Some(id) = on_close {
                    lifetime.remove(id);
                }
                if let (Some(signal), Some(id)) = (&signal, on_cancel) {
                    signal.remove(id);
                }
                resolver.settle(outcome);
            })
        };
        let on_close = {
            let (finish, capability) = (finish.clone(), capability.clone());
            move || {
                finish(Err(plugin_error(
                    code::INSTANCE_CLOSED,
                    &capability,
                    "closed while waiting",
                    None,
                    None,
                )))
            }
        };
        let on_cancel = {
            let (finish, capability) = (finish.clone(), capability.clone());
            move || {
                finish(Err(plugin_error(
                    code::OPERATION_CANCELLED,
                    &capability,
                    "cancelled while waiting",
                    None,
                    None,
                )))
            }
        };
        let predicate = Rc::new(predicate);
        let check: Rc<dyn Fn()> = {
            let finish = finish.clone();
            Rc::new(move || match predicate() {
                Err(error) => finish(Err(error)),
                Ok(true) => finish(Ok(())),
                Ok(false) => {}
            })
        };
        let listener = check.clone();
        *unsubscribe.borrow_mut() = Some(self.0.ctx.subscribe(Rc::new(move || {
            listener();
            Ok(())
        })));
        if lifetime.aborted() {
            on_close();
            return promise;
        }
        if signal.as_ref().is_some_and(AbortSignal::aborted) {
            on_cancel();
            return promise;
        }
        let close_id = lifetime.on_abort(Rc::new(move |_| on_close()));
        let cancel_id = signal.as_ref().map(|s| s.on_abort(Rc::new(move |_| on_cancel())));
        *registrations.borrow_mut() = (Some(close_id), cancel_id);
        check();
        promise
    }

    /// `ctx.serialQueue(key)`: one queue per key, per instance.
    pub fn serial_queue(&self, key: &str) -> SerialQueue {
        self.0
            .queues
            .borrow_mut()
            .entry(key.to_string())
            .or_insert_with(|| SerialQueue::for_capability(&self.0.capability))
            .clone()
    }

    /// `ctx.latest(key)`: one lane per key, per instance.
    pub fn latest(&self, key: &str) -> LatestLane {
        self.0
            .lanes
            .borrow_mut()
            .entry(key.to_string())
            .or_insert_with(|| LatestLane::new(self.0.lifetime.clone(), &self.0.capability, key))
            .clone()
    }

    /// `ctx.acquire(get, dispose)`: a resource whose disposal the instance
    /// owns. One that lands after close is disposed and not returned.
    pub fn acquire<R: Clone + 'static>(
        &self,
        get: impl FnOnce(AbortSignal) -> Result<Promise<R>, Error> + 'static,
        dispose: Rc<dyn Fn(R) -> Result<Option<Promise<()>>, Error>>,
    ) -> Promise<R> {
        let lifetime = self.0.lifetime.clone();
        let scope = self.0.scope.clone();
        let capability = self.0.capability.clone();
        Promise::spawn(async move {
            let value = get(lifetime.clone())?.await?;
            if lifetime.aborted() {
                match dispose(value)? {
                    None => rt::tick().await,
                    Some(disposal) => disposal.await?,
                }
                return Err(plugin_error(
                    code::INSTANCE_CLOSED,
                    &capability,
                    "closed while acquiring a resource",
                    None,
                    None,
                ));
            }
            let held = value.clone();
            scope.defer(Box::new(move || dispose(held)));
            Ok(value)
        })
    }

    fn meta(&self) -> Option<Rc<DocumentMeta>> {
        let session = self.0.session.as_ref()?;
        let core = self.0.ctx.core();
        core.documents.get(&session.id()).cloned().or_else(|| session.staged_meta())
    }

    /// The row of `meta.pages` a ref names: the first, when two rows share
    /// its object number. The rows are indexed once per page list, so a
    /// lookup costs no scan while the list stays the same `Rc`.
    pub fn page_by_ref<'a>(&self, meta: &'a DocumentMeta, page: PageRef) -> Option<&'a Value> {
        let rows = meta.pages.as_array()?;
        let mut cached = self.0.page_index.borrow_mut();
        let index = match &*cached {
            Some((pages, index)) if Rc::ptr_eq(pages, &meta.pages) => index,
            _ => {
                let mut index = HashMap::new();
                for (at, row) in rows.iter().enumerate() {
                    if let Some(found) = row.get("ref").and_then(PageRef::from_json) {
                        index.entry(found.page_object_number).or_insert(at);
                    }
                }
                &cached.insert((meta.pages.clone(), index)).1
            }
        };
        rows.get(*index.get(&page.page_object_number)?)
    }

    fn row_by_ref(&self, page: PageRef) -> Option<Value> {
        let meta = self.meta()?;
        self.page_by_ref(&meta, page).cloned()
    }

    /// `findPage(pages, page)`: the page a ref names, or the one at a
    /// zero-based index (`pages[page] ?? null`).
    fn find_page(&self, page: PageArg) -> Option<Value> {
        match page {
            PageArg::Ref(page) => self.row_by_ref(page),
            PageArg::Index(index) => {
                let meta = self.meta()?;
                let pages = meta.pages.as_array()?;
                (index.fract() == 0.0 && index >= 0.0 && index < pages.len() as f64)
                    .then(|| pages[index as usize].clone())
            }
        }
    }

    /// `ctx.pageOf(page)`: the page a `PageRef` or a zero-based index names,
    /// or `not-found` when neither names a page of this document.
    pub fn page_of(&self, page: impl Into<PageArg>) -> Result<Value, Error> {
        let page = page.into();
        if let Some(found) = self.find_page(page) {
            return Ok(found);
        }
        match page {
            PageArg::Ref(page) => Err(self.not_in_document(page)),
            PageArg::Index(index) => Err(plugin_error(
                code::NOT_FOUND,
                &self.0.capability,
                format!("there is no page {} in this document", crate::js::number_to_string(index)),
                None,
                None,
            )),
        }
    }

    fn not_in_document(&self, page: PageRef) -> Error {
        plugin_error(
            code::NOT_FOUND,
            &self.0.capability,
            format!("page {} is not in this document", page.page_object_number),
            None,
            None,
        )
    }

    /// `ctx.geometry.tryForPage(ref)`: the page's space, or `None` for a
    /// page this document does not have.
    pub fn try_for_page(&self, page: PageRef) -> Option<PageSpace> {
        let meta = self.meta()?;
        let layout = self.page_by_ref(&meta, page)?;
        let crop: PdfEdges =
            serde_json::from_value(layout.get("boxes")?.get("crop")?.clone()).ok()?;
        Some(PageSpace::new(crop))
    }

    /// `ctx.geometry.forPage(ref)`: `not-found` for a foreign ref.
    pub fn for_page(&self, page: PageRef) -> Result<PageSpace, Error> {
        self.try_for_page(page).ok_or_else(|| self.not_in_document(page))
    }

    /// `ctx.assertPageRef(ref)`.
    pub fn assert_page_ref(&self, page: PageRef) -> Result<(), Error> {
        match self.meta().and_then(|meta| self.page_by_ref(&meta, page).map(|_| ())) {
            Some(()) => Ok(()),
            None => Err(self.not_in_document(page)),
        }
    }

    /// `ctx.getPage(page)`: the page a `PageRef` or a zero-based index
    /// names, or `None` when it names no page of this document. What reads
    /// use: a page deleted mid-render reads as no page.
    pub fn get_page(&self, page: impl Into<PageArg>) -> Option<Value> {
        self.find_page(page.into())
    }

    /// `ctx.cleanup(fn)` on the instance scope.
    pub fn defer(&self, teardown: Teardown) {
        self.0.scope.defer(teardown);
    }
}

/// A controller context typed over the plugin's state and action.
pub struct Controller<S, A> {
    pub cx: ControllerContext,
    _types: PhantomData<fn() -> (S, A)>,
}

impl<S, A> Clone for Controller<S, A> {
    fn clone(&self) -> Self {
        Controller { cx: self.cx.clone(), _types: PhantomData }
    }
}

impl<S, A> std::ops::Deref for Controller<S, A> {
    type Target = ControllerContext;
    fn deref(&self) -> &ControllerContext {
        &self.cx
    }
}

impl<S: 'static, A: Action> Controller<S, A> {
    pub fn new(cx: ControllerContext) -> Self {
        Controller { cx, _types: PhantomData }
    }

    /// `ctx.getState()`.
    pub fn state(&self) -> Rc<S> {
        self.cx
            .state_any()
            .and_then(|s| s.downcast::<S>().ok())
            .unwrap_or_else(|| panic!("[{}] state is not the type its plugin names", self.cx.id()))
    }

    /// Apply a pure session transition without dispatching a reducer action.
    pub fn update_state(&self, transition: impl FnOnce(Rc<S>) -> Rc<S>) -> bool {
        self.cx.lease().write(transition(self.state()))
    }

    pub fn on_state_change(
        &self,
        listener: impl Fn(Rc<S>, Rc<S>) -> Result<(), Error> + 'static,
    ) -> Unsubscribe {
        let off = self.cx.lease().on_change(move |change| {
            let next = change
                .next
                .clone()
                .downcast::<S>()
                .map_err(|_| Error::new("state type changed"))?;
            let previous = change
                .previous
                .clone()
                .downcast::<S>()
                .map_err(|_| Error::new("state type changed"))?;
            listener(next, previous)
        });
        self.cx.listen(off.clone());
        off
    }

    pub fn dispatch(&self, action: A) {
        self.cx.dispatch_any(&action);
    }
}

// ── the typed layer ───────────────────────────────────────────────────────────

/// A plugin context typed over the plugin's state `S` and action `A`.
pub struct Ctx<S, A> {
    pub ctx: PluginContext,
    _types: PhantomData<fn() -> (S, A)>,
}

impl<S, A> Clone for Ctx<S, A> {
    fn clone(&self) -> Self {
        Ctx { ctx: self.ctx.clone(), _types: PhantomData }
    }
}

impl<S, A> std::ops::Deref for Ctx<S, A> {
    type Target = PluginContext;
    fn deref(&self) -> &PluginContext {
        &self.ctx
    }
}

impl<S: 'static, A: Action> Ctx<S, A> {
    pub fn new(ctx: PluginContext) -> Self {
        Ctx { ctx, _types: PhantomData }
    }

    /// `ctx.getState()`. `None` only after the slice was removed.
    pub fn try_state(&self) -> Option<Rc<S>> {
        self.ctx.state_any()?.downcast::<S>().ok()
    }

    /// `ctx.getState()`, for the (common) code that runs only while the
    /// slice exists. Panics otherwise, which in TypeScript is reading a
    /// member of `undefined`.
    pub fn state(&self) -> Rc<S> {
        self.try_state()
            .unwrap_or_else(|| panic!("[{}] state read after its slice was removed", self.ctx.id()))
    }

    pub fn dispatch(&self, action: A) {
        self.ctx.dispatch_any(&action);
    }
}

/// The body of `ctx.watch` (`context.ts:305-315`), shared by every kernel
/// `watch`: `select` runs once now; after a store change that moves it by
/// `is_equal(previous, next)`, `previous` becomes `next` and then
/// `handler(next, previous)` runs. The caller defers the returned
/// unsubscribe to its scope.
fn watch_store<R: Clone + 'static>(
    ctx: &PluginContext,
    select: impl Fn() -> Result<R, Error> + 'static,
    handler: impl Fn(&R, &R) -> Result<(), Error> + 'static,
    is_equal: impl Fn(&R, &R) -> bool + 'static,
) -> Result<Unsubscribe, Error> {
    let previous = RefCell::new(select()?);
    Ok(ctx.subscribe(Rc::new(move || {
        let next = select()?;
        if is_equal(&previous.borrow(), &next) {
            return Ok(());
        }
        let prior = previous.replace(next.clone());
        handler(&next, &prior)
    })))
}

/// An effect context typed over the plugin's state and action.
pub struct EffectCtx<S, A> {
    pub fx: EffectContext,
    pub ctx: Ctx<S, A>,
}

impl<S, A> Clone for EffectCtx<S, A> {
    fn clone(&self) -> Self {
        EffectCtx { fx: self.fx.clone(), ctx: self.ctx.clone() }
    }
}

impl<S, A> std::ops::Deref for EffectCtx<S, A> {
    type Target = Ctx<S, A>;
    fn deref(&self) -> &Ctx<S, A> {
        &self.ctx
    }
}

impl<S: 'static, A: Action> EffectCtx<S, A> {
    /// [`EffectContext::watch`], typed.
    pub fn watch<R: Clone + 'static>(
        &self,
        select: impl Fn() -> R + 'static,
        is_equal: impl Fn(&R, &R) -> bool + 'static,
        handler: impl Fn(&R, &R) -> Result<(), Error> + 'static,
    ) -> Unsubscribe {
        self.fx.watch(select, is_equal, handler)
    }

    pub fn on_action(
        &self,
        action_type: &str,
        handler: impl Fn(&dyn Action) -> Result<(), Error> + 'static,
    ) -> Unsubscribe {
        self.fx.on_action(action_type, handler)
    }
}

type TypedReducer<S, A> = Rc<dyn Fn(&S, &A) -> Option<S>>;

/// `definePlugin`, typed. `S` is the slice state, `A` the action union.
pub struct PluginBuilder<S, A> {
    id: String,
    token: Option<AnyToken>,
    scope: PluginScope,
    requires: Vec<AnyToken>,
    optional: Vec<AnyToken>,
    initial_state: Option<Rc<dyn Fn() -> S>>,
    reduce: Option<TypedReducer<S, A>>,
    slice_text: Option<Rc<dyn Fn(&S) -> String>>,
    capability: Option<CapabilityFn>,
    init: Option<InitFn>,
    effects: Option<EffectsFn>,
    create: Option<CreateFn>,
    settings: Option<crate::settings::SettingsDeclaration>,
    resolves_any_capability: bool,
    in_scope: Option<InScopeFn>,
}

pub fn define<S, A>(id: impl Into<String>) -> PluginBuilder<S, A> {
    PluginBuilder {
        id: id.into(),
        token: None,
        scope: PluginScope::Workspace,
        requires: Vec::new(),
        optional: Vec::new(),
        initial_state: None,
        reduce: None,
        slice_text: None,
        capability: None,
        init: None,
        effects: None,
        create: None,
        settings: None,
        resolves_any_capability: false,
        in_scope: None,
    }
}

impl<S: Serialize + 'static, A: Action> PluginBuilder<S, A> {
    pub fn settings(mut self, declaration: crate::settings::SettingsDeclaration) -> Self {
        self.settings = Some(declaration);
        self
    }

    pub fn scope(mut self, scope: PluginScope) -> Self {
        self.scope = scope;
        self
    }

    pub fn document_scoped(self) -> Self {
        self.scope(PluginScope::Document)
    }

    /// `resolvesAnyCapability: true`.
    pub fn resolves_any_capability(mut self) -> Self {
        self.resolves_any_capability = true;
        self
    }

    /// `inScope(api, documentId)`: this capability as seen from inside a
    /// document's scope, where calls that leave out the document use
    /// `document_id` instead of the active one. Workspace plugins only. The
    /// kernel hands out the view whenever that document is named, open or
    /// not. It is the same one while anyone holds it, and a typed lookup holds
    /// only its own clone, so a view keeps no state of its own.
    pub fn in_scope<C: 'static>(mut self, view: impl Fn(&C, &str) -> C + 'static) -> Self {
        self.in_scope = Some(Rc::new(move |api: &Rc<dyn Any>, document_id: &str| {
            match api.downcast_ref::<C>() {
                Some(api) => Rc::new(view(api, document_id)) as Rc<dyn Any>,
                None => {
                    debug_assert!(false, "inScope declared for a capability of another type");
                    api.clone()
                }
            }
        }));
        self
    }

    pub fn requires(mut self, token: &AnyToken) -> Self {
        self.requires.push(token.clone());
        self
    }

    pub fn optional(mut self, token: &AnyToken) -> Self {
        self.optional.push(token.clone());
        self
    }

    pub fn initial_state(mut self, initial: impl Fn() -> S + 'static) -> Self {
        self.initial_state = Some(Rc::new(initial));
        self
    }

    /// The pure reducer. `None` is `return state`.
    /// Write the slice's JSON text directly. It must be byte for byte what
    /// `js::to_value(state).to_string()` gives; the store uses it in place
    /// of building the whole value.
    pub fn slice_text(mut self, text: impl Fn(&S) -> String + 'static) -> Self {
        self.slice_text = Some(Rc::new(text));
        self
    }

    pub fn reduce(mut self, reduce: impl Fn(&S, &A) -> Option<S> + 'static) -> Self {
        self.reduce = Some(Rc::new(reduce));
        self
    }

    /// The token and the capability built for it.
    pub fn capability<C: 'static>(
        mut self,
        token: &Token<C>,
        build: impl Fn(Ctx<S, A>) -> Result<C, Error> + 'static,
    ) -> Self {
        self.token = Some(token.any().clone());
        self.capability =
            Some(Rc::new(move |ctx| build(Ctx::new(ctx)).map(|c| Rc::new(c) as Rc<dyn Any>)));
        self
    }

    /// The token and the v3 controller built for it: `build` returns the api
    /// and, optionally, the `connect` half.
    pub fn create<C: 'static>(
        mut self,
        token: &Token<C>,
        build: impl Fn(Controller<S, A>) -> Result<(C, Option<ConnectFn>), Error> + 'static,
    ) -> Self {
        self.token = Some(token.any().clone());
        self.create = Some(Rc::new(move |cx| {
            let (api, connect) = build(Controller::new(cx))?;
            Ok(Created { api: Rc::new(api), connect })
        }));
        self
    }

    pub fn init(
        mut self,
        init: impl Fn(Ctx<S, A>) -> Result<Option<Promise<()>>, Error> + 'static,
    ) -> Self {
        self.init = Some(Rc::new(move |ctx| init(Ctx::new(ctx))));
        self
    }

    pub fn effects(
        mut self,
        effects: impl Fn(EffectCtx<S, A>) -> Result<(), Error> + 'static,
    ) -> Self {
        self.effects = Some(Rc::new(move |fx: EffectContext| {
            let ctx = Ctx::new(fx.ctx.clone());
            effects(EffectCtx { fx, ctx })
        }));
        self
    }

    /// Panics for a reducer without an [`initial_state`](Self::initial_state)
    /// (unless the state is a JSON [`Value`]): the slice would start as
    /// `{}`, which is not an `S`, so the reducer could never run.
    pub fn build(self) -> AnyPlugin {
        assert!(
            self.reduce.is_none()
                || self.initial_state.is_some()
                || std::any::TypeId::of::<S>() == std::any::TypeId::of::<Value>(),
            "[{}] a plugin with a reducer needs an initial_state",
            self.id
        );
        let initial_state: Rc<dyn Fn() -> SliceState> = match self.initial_state {
            Some(initial) => Rc::new(move || Rc::new(initial()) as SliceState),
            // `plugin.initialState ?? {}`
            None => Rc::new(|| Rc::new(Value::Object(Default::default())) as SliceState),
        };
        let reducer: SliceReducer = match self.reduce {
            Some(reduce) => Rc::new(move |state: &SliceState, action: &dyn Action| {
                let state = state.downcast_ref::<S>()?;
                let action = action.downcast::<A>()?;
                reduce(state, action).map(|next| Rc::new(next) as SliceState)
            }),
            None => Rc::new(|_: &SliceState, _: &dyn Action| None),
        };
        let to_json: SliceJson = Rc::new(|state: &dyn Any| {
            if let Some(state) = state.downcast_ref::<S>() {
                crate::js::to_value(state)
            } else if let Some(value) = state.downcast_ref::<Value>() {
                value.clone()
            } else {
                Value::Null
            }
        });
        let to_text: Option<SliceText> = self.slice_text.map(|text| {
            Rc::new(move |state: &dyn Any| state.downcast_ref::<S>().map(|state| text(state)))
                as SliceText
        });
        Rc::new(PluginDef {
            settings: self.settings,
            id: self.id,
            token: self.token,
            scope: self.scope,
            requires: self.requires,
            optional: self.optional,
            initial_state,
            reducer,
            to_json,
            to_text,
            capability: self.capability,
            init: self.init,
            effects: self.effects,
            create: self.create,
            resolves_any_capability: self.resolves_any_capability,
            in_scope: self.in_scope,
        })
    }
}

/// `() => runningFlushes > 0`: whether one of the instance's settle flushes
/// is running.
fn flushing(running: &Rc<Cell<u32>>) -> crate::changes::Flushing {
    let running = running.clone();
    Rc::new(move || running.get() > 0)
}

/// The `run` that `onSettle` registers in place of `flush` (`context.ts`):
/// counts the flush as running from its call until what it returned has
/// settled, at once for one that returned nothing or failed.
fn counted_flush(
    flush: crate::settle::SettleFlush,
    running: Rc<Cell<u32>>,
) -> crate::settle::SettleFlush {
    Rc::new(move |signal| {
        running.set(running.get() + 1);
        match flush(signal) {
            Ok(Some(pending)) => {
                let running = running.clone();
                Ok(Some(Promise::spawn(async move {
                    let result = pending.await;
                    running.set(running.get() - 1);
                    result
                })))
            }
            other => {
                running.set(running.get() - 1);
                other
            }
        }
    })
}

#[cfg(test)]
mod tests {
    //! The running-flush count (map-kernel §2.5; `context.ts:210`, `:394`,
    //! `:411-421`).
    use super::*;
    use crate::changes::{DocumentChanges, StagedChange};

    fn changes() -> DocumentChanges {
        rt::reset();
        DocumentChanges::new(
            Rc::new(|_, _| Promise::pending().0),
            Rc::new(|| {}),
            Rc::new(|e| panic!("unexpected report: {e}")),
        )
    }

    fn stage(queue: &crate::changes::ChangeQueue) -> Result<(), Error> {
        queue
            .stage(StagedChange::ops(
                serde_json::json!({ "key": "write" }),
                vec![serde_json::json!({ "type": "metadata.set" })],
            ))
            .map(drop)
    }

    #[test]
    fn a_plugin_stages_after_the_tab_left_only_while_its_own_flush_runs() {
        let changes = changes();
        let running = Rc::new(Cell::new(0));
        let queue = changes.for_plugin("writer", Some(flushing(&running)));
        let (written, write) = Promise::<()>::pending();
        let flush: crate::settle::SettleFlush = Rc::new(move |_| Ok(Some(written.clone())));
        let run = counted_flush(flush, running.clone());
        changes.stop_input();

        assert!(stage(&queue).is_err(), "no flush runs yet");
        let pending = run(AbortSignal::new()).unwrap().unwrap();
        assert_eq!(running.get(), 1);
        stage(&queue).expect("its flush runs");
        write.resolve(());
        rt::run_until_stalled();
        assert!(pending.peek().unwrap().is_ok());
        assert_eq!(running.get(), 0);
        assert_eq!(stage(&queue).unwrap_err().code(), Some("instance-closed"));
    }

    #[test]
    fn a_flush_counts_as_running_only_while_it_runs_whatever_it_returns() {
        rt::reset();
        let running = Rc::new(Cell::new(0));
        let seen = Rc::new(Cell::new(0));
        let (inside, count) = (seen.clone(), running.clone());
        let none: crate::settle::SettleFlush = Rc::new(move |_| {
            inside.set(count.get());
            Ok(None)
        });
        assert!(counted_flush(none, running.clone())(AbortSignal::new()).unwrap().is_none());
        assert_eq!((seen.get(), running.get()), (1, 0));

        let thrown: crate::settle::SettleFlush = Rc::new(|_| Err(Error::new("flush failed")));
        let error =
            counted_flush(thrown, running.clone())(AbortSignal::new()).err().expect("a throw");
        assert_eq!((error.message.as_str(), running.get()), ("flush failed", 0));

        let failing: crate::settle::SettleFlush =
            Rc::new(|_| Ok(Some(Promise::rejected(Error::new("write failed")))));
        let pending = counted_flush(failing, running.clone())(AbortSignal::new()).unwrap().unwrap();
        rt::run_until_stalled();
        assert_eq!(pending.peek().unwrap().unwrap_err().message, "write failed");
        assert_eq!(running.get(), 0);
    }
}
