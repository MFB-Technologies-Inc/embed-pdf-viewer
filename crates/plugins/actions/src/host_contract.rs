//! `host-contract.ts`: what sibling plugins (stage, annotation, link, form,
//! stamp) need to register commit sinks, the submit resolver, script realms
//! and the page-state report. The same runtime object as the public lens:
//! these types are the arguments and results of the host members on
//! [`crate::ActionsCapability`].

use std::rc::Rc;

use epdf_acrojs::{
    ScriptBudget, ScriptDiagnostic, ScriptExecutionError, ScriptHost, ScriptTransaction,
    ScriptUiEffect,
};
use epdf_kernel::Error;
use epdf_kernel::engine::DocumentHandle;
use epdf_kernel::geometry::PageRef;
use epdf_kernel::rt::Promise;
use epdf_kernel::signal::AbortSignal;
use epdf_kernel::types::DocumentMeta;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::contract::{
    ActionContext, ActionDiagnostic, ActionOrigin, ActionSource, ActionSubmitRequest,
    ActionTriggerEvent, FormEffect, FormSnapshot, ScriptPhase, SubmitIntent, page_ref_json,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PageStateCause {
    User,
    Programmatic,
}

/// Stage's page-truth report, the one door into the lifecycle coordinator.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PageStateReport {
    #[serde(with = "page_ref_json::nullable")]
    pub current_page: Option<PageRef>,
    #[serde(with = "page_ref_json::list")]
    pub visible_pages: Vec<PageRef>,
    /// False until layout exists; unplaced reports are ignored.
    pub placed: bool,
    pub cause: PageStateCause,
}

// ── who asked ─────────────────────────────────────────────────────────────────

/// `StartedBy`: what set a script going. What the script asks for (a message,
/// a submit, a print, another page) counts for it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartedBy {
    pub origin: ActionOrigin,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<ActionSource>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event: Option<ActionTriggerEvent>,
    /// What it may do with the view and the cursor; `None`: move them, as a
    /// click does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view: Option<StartedView>,
}

impl StartedBy {
    /// Started from `origin`, with nothing else known.
    pub fn origin(origin: ActionOrigin) -> Self {
        StartedBy { origin, source: None, event: None, view: None }
    }
}

impl From<ActionContext> for StartedBy {
    fn from(context: ActionContext) -> Self {
        StartedBy {
            origin: context.origin,
            source: Some(context.source),
            event: Some(context.event),
            view: None,
        }
    }
}

/// `HostActionContext`: an action's context, with what the action may do with
/// the view.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HostActionContext {
    #[serde(flatten)]
    pub context: ActionContext,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view: Option<StartedView>,
}

impl std::ops::Deref for HostActionContext {
    type Target = ActionContext;

    fn deref(&self) -> &ActionContext {
        &self.context
    }
}

impl From<ActionContext> for HostActionContext {
    fn from(context: ActionContext) -> Self {
        HostActionContext { context, view: None }
    }
}

impl From<HostActionContext> for StartedBy {
    fn from(HostActionContext { context, view }: HostActionContext) -> Self {
        StartedBy { view, ..context.into() }
    }
}

/// `DispatchOptions`: how a sibling plugin reports a trigger.
#[derive(Clone, Default)]
pub struct DispatchOptions {
    /// Stops the trigger, as in [`ActionsCapability::dispatch`](crate::ActionsCapability::dispatch).
    pub signal: Option<AbortSignal>,
    /// What set the trigger going, when a script did: a script that moves the
    /// cursor fires the focus actions of a field. It can take the user out of
    /// a trigger, never put them in one.
    pub started_by: Option<StartedBy>,
}

/// `StartedBy['view']`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StartedView {
    /// The document opens and says where its view starts, until the app or
    /// the user chose a place.
    Opening,
    /// Neither moves: it runs by itself while someone may be reading.
    Stays,
}

// ── owner commit sinks ────────────────────────────────────────────────────────

/// One annotation-effect commit entry. `page` is absent for a bare Hide
/// object-number target; the sink resolves it from its model.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnnotCommitEntry {
    pub annot_object_number: f64,
    #[serde(default, skip_serializing_if = "Option::is_none", with = "page_ref_json::option")]
    pub page: Option<PageRef>,
    pub patch: Value,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AnnotCommitStatus {
    Applied,
    Failed,
    Skipped,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnnotCommitResultEntry {
    pub annot_object_number: f64,
    pub status: AnnotCommitStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AnnotCommitResult {
    pub results: Vec<AnnotCommitResultEntry>,
}

/// Invoked from inside a serialized dispatch; a sink never enqueues and never
/// acquires the script host.
pub type AnnotCommitSink =
    Rc<dyn Fn(Vec<AnnotCommitEntry>) -> Result<Promise<AnnotCommitResult>, Error>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FormCommitStatus {
    Applied,
    Failed,
}

/// What the form plugin's commit did: `applied`, the effects are one change
/// on its way (shown at once; the engine's refusal comes through the change
/// queue); `failed`, none of them is.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FormCommitSinkResult {
    pub status: FormCommitStatus,
    /// Why the change couldn't be made, when it couldn't.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// The form plugin's document commit: a script run's form effects, written
/// as one change. What the calculations of the change ask for counts for what
/// started the script, so a script a page started never submits the form as
/// the user.
pub type FormCommitSink =
    Rc<dyn Fn(Vec<FormEffect>, &StartedBy) -> Result<Promise<FormCommitSinkResult>, Error>>;

/// The form as the user sees it: the form plugin's fields and widgets with
/// this session's pending fills, or `None` before it has read the form.
/// Scripts and dispatch read it instead of the engine.
pub type FormReader = Rc<dyn Fn() -> Option<Rc<FormSnapshot>>>;

// ── script results ────────────────────────────────────────────────────────────

/// Which realm produced a script result. `document` is this document's own
/// realm; `detached` a realm minted for a document that is not displayed,
/// which has no document surface.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ScriptRealmKind {
    #[default]
    Document,
    Detached,
}

/// What a script transaction surfaced besides document effects, and what set
/// the script going.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScriptSurfaceResult {
    pub ui_effects: Vec<ScriptUiEffect>,
    pub diagnostics: Vec<ScriptDiagnostic>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<ScriptExecutionError>,
    /// What set the script going. `onScriptFailed` and diagnostics carry its
    /// `source`.
    #[serde(flatten)]
    pub started_by: StartedBy,
    /// `boot`: the document's own scripts, which started with this one.
    pub phase: ScriptPhase,
    /// Absent reads as `document`: only `detached` changes the routing.
    #[serde(default)]
    pub realm: ScriptRealmKind,
}

/// A UI effect tagged with the phase that produced it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PhasedUiEffect {
    #[serde(flatten)]
    pub effect: ScriptUiEffect,
    pub phase: ScriptPhase,
}

/// A K/V/C/F transaction's result as the form controller reports it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScriptCommitSurface {
    pub ui_effects: Vec<PhasedUiEffect>,
    pub diagnostics: Vec<ScriptDiagnostic>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<ScriptExecutionError>,
}

/// `surfaceScriptCommit`'s second argument, `StartedBy & { realm }`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ScriptCommitContext {
    #[serde(flatten)]
    pub started_by: StartedBy,
    pub realm: ScriptRealmKind,
}

// ── script realms ─────────────────────────────────────────────────────────────

/// `ScriptDocument`: what a script realm reads of the document it runs for,
/// `Pick<DocumentMeta, 'name' | 'pageCount' | 'pages'>`.
#[derive(Clone, Debug, PartialEq)]
pub struct ScriptDocument {
    pub name: Option<String>,
    pub page_count: u32,
    pub pages: Rc<Value>,
}

impl From<DocumentMeta> for ScriptDocument {
    fn from(meta: DocumentMeta) -> Self {
        ScriptDocument { name: meta.name, page_count: meta.page_count, pages: meta.pages }
    }
}

/// What a realm is minted for. `doc` is the document the scripts operate on;
/// `document()` the metadata scripts observe; `boot_sources()` the
/// name-tree programs, fetched lazily once per realm build (`Err` is a
/// synchronous throw).
#[derive(Clone)]
pub struct ScriptRealmTarget {
    pub doc: Rc<dyn DocumentHandle>,
    pub document: Rc<dyn Fn() -> Option<ScriptDocument>>,
    pub boot_sources: Rc<dyn Fn() -> Result<Promise<Vec<String>>, Error>>,
}

/// The realm transaction port plus the budget consumers apply as their
/// transaction aggregate.
#[derive(Clone)]
pub struct ScriptRealmPort {
    pub(crate) host: ScriptHost,
    /// What this document adds to every transaction in the realm.
    pub(crate) wrap: Rc<dyn Fn(ScriptTransaction) -> ScriptTransaction>,
    pub budget: ScriptBudget,
}

impl ScriptRealmPort {
    /// The body must prefetch, run, commit through the sinks and reconcile
    /// before its promise settles. `Err` is a synchronous throw.
    pub fn transaction<T: Clone + 'static>(
        &self,
        body: impl FnOnce(ScriptTransaction) -> Result<Promise<T>, Error> + 'static,
    ) -> Promise<T> {
        let wrap = self.wrap.clone();
        self.host.transaction(move |transaction| body(wrap(transaction)))
    }
}

/// A detached realm: the caller owns its lifetime.
#[derive(Clone)]
pub struct DetachedScriptRealm {
    pub port: ScriptRealmPort,
}

impl DetachedScriptRealm {
    pub fn transaction<T: Clone + 'static>(
        &self,
        body: impl FnOnce(ScriptTransaction) -> Result<Promise<T>, Error> + 'static,
    ) -> Promise<T> {
        self.port.transaction(body)
    }

    pub fn budget(&self) -> &ScriptBudget {
        &self.port.budget
    }

    pub fn destroy(&self) {
        self.port.host.destroy();
    }
}

/// A realm of this document's with a sandbox of its own: the caller owns its
/// lifetime.
#[derive(Clone)]
pub struct ScratchScriptRealm {
    pub port: ScriptRealmPort,
}

impl ScratchScriptRealm {
    pub fn transaction<T: Clone + 'static>(
        &self,
        body: impl FnOnce(ScriptTransaction) -> Result<Promise<T>, Error> + 'static,
    ) -> Promise<T> {
        self.port.transaction(body)
    }

    pub fn budget(&self) -> &ScriptBudget {
        &self.port.budget
    }

    pub fn destroy(&self) {
        self.port.host.destroy();
    }
}

/// The form plugin's dataset resolver. `diagnose` is the per-entry
/// observability channel.
pub type SubmitResolver = Rc<
    dyn Fn(
        &SubmitIntent,
        &ActionContext,
        Rc<dyn Fn(ActionDiagnostic)>,
    ) -> Result<Promise<ActionSubmitRequest>, Error>,
>;

/// `SubmitAnnouncer`: tells the form's listeners about a submit. False when
/// nobody listens.
pub type SubmitAnnouncer = Rc<dyn Fn(&ActionSubmitRequest) -> bool>;

/// `PageNavigator`: goes to the page a script asks for, zero-based and
/// unchecked. False, and it stays, when what started the script may not move
/// the view (its `view`).
pub type PageNavigator = Rc<dyn Fn(f64, &StartedBy) -> bool>;

/// `FormFocusRules`: how a script puts the cursor in a field.
#[derive(Clone)]
pub struct FormFocusRules {
    /// `mayMoveView`: whether a field that isn't in view may be brought into
    /// it, the `goto` rule. Asked only for such a field, since a `report`
    /// rule then says that it stopped the script.
    pub may_move_view: Rc<dyn Fn() -> bool>,
}

/// `FormFocus`: puts the cursor in the field with this full name, as a
/// script's `field.setFocus()` asks. False when the cursor stays where it is.
pub type FormFocus = Rc<dyn Fn(&str, &StartedBy, &FormFocusRules) -> bool>;
