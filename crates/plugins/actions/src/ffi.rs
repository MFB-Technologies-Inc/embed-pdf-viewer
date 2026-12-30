//! The actions plugin through uniffi: the engine's action trees as opaque
//! objects, the plugin's decisions as typed records, one document handle,
//! and the application ports as foreign traits (`ports`). JavaScript runs in
//! a foreign `ScriptEngine` behind a Rust sandbox (`sandbox`).
//!
//! Only the application members cross. The host members (commit sinks, the
//! submit resolver, script realms, script surfacing, the page-state report)
//! are for sibling plugins, which are Rust crates in the same kernel.

pub mod ports;
pub mod sandbox;

use std::hash::{Hash, Hasher};
use std::rc::Rc;
use std::sync::Arc;

use epdf_acrojs as acrojs;
use epdf_ffi::{KernelBound, KernelPost, PageRef, Subscription, ViewerError};
use epdf_kernel::Error;
use epdf_kernel::error::{code, plugin_error};
use epdf_kernel::store::Unsubscribe;
use serde_json::{Value, json};

use crate::ActionsCapability;
use crate::contract::{
    self as plugin, ActionDiagnostic, ActionDiagnosticCode, ActionNodeStatus, ActionOrigin,
    ActionPolicy, ActionPolicyPatch, ActionResultStatus, ActionTriggerEvent, DocumentTriggerEvent,
    PageEventKind, PdfAnnotationEventKind, PdfFieldEventKind,
};

fn invalid(message: String) -> Error {
    plugin_error(code::INVALID_INPUT, "actions", message, None, None)
}

fn parse(json: &str, what: &str) -> Result<Value, Error> {
    serde_json::from_str(json).map_err(|e| invalid(format!("{what} is not JSON: {e}")))
}

/// `PdfActionTree`: `{root, incomplete, warnings}` as the
/// engine extracted it. Echoed back exactly; never reshaped here.
#[derive(Debug, PartialEq, uniffi::Object)]
pub struct PdfActionTree(pub(crate) Value);

#[uniffi::export]
impl PdfActionTree {
    /// Read an action tree from its JSON. Fails with `invalid-input` when it isn't JSON.
    #[uniffi::constructor]
    pub fn from_json(json: String) -> Result<Arc<Self>, ViewerError> {
        Ok(Arc::new(PdfActionTree(parse(&json, "an action tree")?)))
    }

    /// The tree as JSON, exactly as the engine extracted it.
    pub fn json(&self) -> String {
        self.0.to_string()
    }

    /// The root node's `type` (`goto`, `uri`, `javascript`, ...).
    pub fn root_type(&self) -> Option<String> {
        self.0.get("root")?.get("type")?.as_str().map(str::to_string)
    }

    /// `true` when the engine couldn't read the whole tree. An incomplete tree is refused, not run.
    pub fn is_incomplete(&self) -> bool {
        self.0.get("incomplete").and_then(Value::as_bool).unwrap_or(false)
    }
}

impl PdfActionTree {
    pub(crate) fn wrap(value: &Value) -> Arc<Self> {
        Arc::new(PdfActionTree(value.clone()))
    }
}

/// One `PdfActionNode`, as an executor receives it.
#[derive(Debug, PartialEq, uniffi::Object)]
pub struct PdfActionNode(pub(crate) Value);

#[uniffi::export]
impl PdfActionNode {
    /// Read a node from its JSON. Fails with `invalid-input` when it isn't JSON.
    #[uniffi::constructor]
    pub fn from_json(json: String) -> Result<Arc<Self>, ViewerError> {
        Ok(Arc::new(PdfActionNode(parse(&json, "an action node")?)))
    }

    /// The node as JSON.
    pub fn json(&self) -> String {
        self.0.to_string()
    }

    /// The node's type, such as `goto`, `uri` or `javascript`.
    pub fn node_type(&self) -> String {
        self.0.get("type").and_then(Value::as_str).unwrap_or_default().to_string()
    }
}

/// An `AnnotationRef` or `FormFieldRef`, as the engine wrote it.
#[derive(Debug, PartialEq, uniffi::Object)]
pub struct PdfObjectRef(pub(crate) Value);

#[uniffi::export]
impl PdfObjectRef {
    /// Read a ref from its JSON. Fails with `invalid-input` when it isn't JSON.
    #[uniffi::constructor]
    pub fn from_json(json: String) -> Result<Arc<Self>, ViewerError> {
        Ok(Arc::new(PdfObjectRef(parse(&json, "an object ref")?)))
    }

    /// The ref as JSON.
    pub fn json(&self) -> String {
        self.0.to_string()
    }
}

impl PdfObjectRef {
    fn wrap(value: &Value) -> Arc<Self> {
        Arc::new(PdfObjectRef(value.clone()))
    }

    /// The annotation ref, on `page` when its JSON names no page: the
    /// plugin reads the page from the ref, whose type requires one.
    fn on_page(&self, page: PageRef) -> Value {
        let mut reference = self.0.clone();
        if let Value::Object(members) = &mut reference
            && members.get("page").is_none_or(Value::is_null)
        {
            let page = json!({ "kind": "objectNumber", "objectNumber": page.page_object_number });
            members.insert("page".into(), page);
        }
        reference
    }
}

/// Who initiated a dispatch. Provenance only: policy never reads it.
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum ActionSource {
    /// A form field's widget: `field` and `annotation`, on `page`.
    Widget {
        /// The field.
        field: Arc<PdfObjectRef>,
        /// The widget annotation.
        annotation: Arc<PdfObjectRef>,
        /// The page the widget is on.
        page: PageRef,
    },
    /// A link annotation. Both members are absent for a link with no annotation behind it.
    Link {
        /// The link annotation. Absent when there's none.
        annotation: Option<Arc<PdfObjectRef>>,
        /// The page. Absent when there's none.
        page: Option<PageRef>,
    },
    /// An outline item the user followed (its `OutlineItemRef`).
    Outline {
        /// The outline item.
        item: Arc<PdfObjectRef>,
    },
    /// An annotation's own event.
    Annotation {
        /// The annotation.
        annotation: Arc<PdfObjectRef>,
        /// The page the annotation is on.
        page: PageRef,
    },
    /// A page's open or close actions.
    Page {
        /// The page whose open or close actions run.
        page: PageRef,
    },
    /// The document's own actions, such as the open sequence.
    Document,
    /// Your code.
    Api,
}

impl From<&plugin::ActionSource> for ActionSource {
    fn from(source: &plugin::ActionSource) -> Self {
        match source {
            plugin::ActionSource::Widget { field, annotation, page } => ActionSource::Widget {
                field: PdfObjectRef::wrap(field),
                annotation: PdfObjectRef::wrap(annotation),
                page: (*page).into(),
            },
            plugin::ActionSource::Link { annotation, page } => ActionSource::Link {
                annotation: annotation.as_ref().map(PdfObjectRef::wrap),
                page: page.map(PageRef::from),
            },
            plugin::ActionSource::Outline { item } => {
                ActionSource::Outline { item: PdfObjectRef::wrap(item) }
            }
            plugin::ActionSource::Annotation { annotation, page } => ActionSource::Annotation {
                annotation: PdfObjectRef::wrap(annotation),
                page: (*page).into(),
            },
            plugin::ActionSource::Page { page } => ActionSource::Page { page: (*page).into() },
            plugin::ActionSource::Document => ActionSource::Document,
            plugin::ActionSource::Api => ActionSource::Api,
        }
    }
}

impl From<ActionSource> for plugin::ActionSource {
    fn from(source: ActionSource) -> Self {
        match source {
            ActionSource::Widget { field, annotation, page } => plugin::ActionSource::Widget {
                field: field.0.clone(),
                annotation: annotation.0.clone(),
                page: page.into(),
            },
            ActionSource::Link { annotation, page } => plugin::ActionSource::Link {
                annotation: annotation.map(|a| a.0.clone()),
                page: page.map(Into::into),
            },
            ActionSource::Outline { item } => {
                plugin::ActionSource::Outline { item: item.0.clone() }
            }
            ActionSource::Annotation { annotation, page } => plugin::ActionSource::Annotation {
                annotation: annotation.0.clone(),
                page: page.into(),
            },
            ActionSource::Page { page } => plugin::ActionSource::Page { page: page.into() },
            ActionSource::Document => plugin::ActionSource::Document,
            ActionSource::Api => plugin::ActionSource::Api,
        }
    }
}

/// What an executor knows about why its action runs.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ActionContext {
    /// Why the dispatch happened.
    pub origin: ActionOrigin,
    /// What started it.
    pub source: ActionSource,
    /// Which event fired.
    pub event: ActionTriggerEvent,
}

impl From<&plugin::ActionContext> for ActionContext {
    fn from(ctx: &plugin::ActionContext) -> Self {
        ActionContext { origin: ctx.origin, source: (&ctx.source).into(), event: ctx.event.clone() }
    }
}

impl From<ActionContext> for plugin::ActionContext {
    fn from(ctx: ActionContext) -> Self {
        plugin::ActionContext { origin: ctx.origin, source: ctx.source.into(), event: ctx.event }
    }
}

/// What `execute_named` overrides.
#[derive(Clone, Debug, Default, PartialEq, uniffi::Record)]
pub struct PartialActionContext {
    /// The origin to use. Absent means user.
    #[uniffi(default = None)]
    pub origin: Option<ActionOrigin>,
    /// The source to use. Absent means your code.
    #[uniffi(default = None)]
    pub source: Option<ActionSource>,
    /// The event to use. Absent means a click.
    #[uniffi(default = None)]
    pub event: Option<ActionTriggerEvent>,
}

impl From<PartialActionContext> for plugin::PartialActionContext {
    fn from(ctx: PartialActionContext) -> Self {
        plugin::PartialActionContext {
            origin: ctx.origin,
            source: ctx.source.map(Into::into),
            event: ctx.event,
        }
    }
}

/// What a feed reports. The dispatcher resolves the trees and derives the
/// origin; `source` can't change it.
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum ActionTrigger {
    /// A click on an annotation: runs its click actions.
    Activate {
        /// The annotation.
        annotation: Arc<PdfObjectRef>,
        /// The page the annotation is on.
        page: PageRef,
        /// What started it. When absent, it's derived from the annotation.
        source: Option<ActionSource>,
    },
    /// One of an annotation's own events.
    Annotation {
        /// The event.
        event: PdfAnnotationEventKind,
        /// The annotation.
        annotation: Arc<PdfObjectRef>,
        /// The page the annotation is on.
        page: PageRef,
        /// What started it. When absent, it's derived from the annotation.
        source: Option<ActionSource>,
    },
    /// A page event: runs the page's actions for it.
    Page {
        /// The event.
        event: PageEventKind,
        /// The page the event happened on.
        page: PageRef,
    },
    /// A document event: runs the document's actions for it.
    Document {
        /// The event.
        event: DocumentTriggerEvent,
    },
}

impl From<ActionTrigger> for plugin::ActionTrigger {
    fn from(trigger: ActionTrigger) -> Self {
        match trigger {
            ActionTrigger::Activate { annotation, page, source } => {
                plugin::ActionTrigger::Activate {
                    annotation: annotation.on_page(page),
                    page: page.into(),
                    source: source.map(Into::into),
                }
            }
            ActionTrigger::Annotation { event, annotation, page, source } => {
                plugin::ActionTrigger::Annotation {
                    event,
                    annotation: annotation.on_page(page),
                    page: page.into(),
                    source: source.map(Into::into),
                }
            }
            ActionTrigger::Page { event, page } => {
                plugin::ActionTrigger::Page { event, page: page.into() }
            }
            ActionTrigger::Document { event } => plugin::ActionTrigger::Document { event },
        }
    }
}

/// The /A click tree or one /AA key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum ActionAnnotationTreeEvent {
    /// The click tree (`/A`).
    Activate,
    /// The tree for one of the annotation's own events.
    Event { kind: PdfAnnotationEventKind },
}

/// Where a tree lives, for `action_tree`. Annotation and field sources read
/// `page.annotations.list` and `forms.list` (plans 05 and 06 map them).
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum ActionTreeSource {
    /// An annotation's tree.
    Annotation {
        /// The annotation.
        annotation: Arc<PdfObjectRef>,
        /// The page the annotation is on.
        page: PageRef,
        /// Which tree. Absent means the click tree.
        event: Option<ActionAnnotationTreeEvent>,
    },
    /// A form field's script for one event.
    Field {
        /// The field.
        field: Arc<PdfObjectRef>,
        /// The event.
        event: PdfFieldEventKind,
    },
    /// A page's tree.
    Page {
        /// The page whose tree it is.
        page: PageRef,
        /// The event. Absent means open.
        event: Option<PageEventKind>,
    },
    /// The document's tree.
    Document {
        /// The event. Absent means open.
        event: Option<DocumentTriggerEvent>,
    },
    /// An outline item's /A.
    Outline {
        /// The outline item.
        item: Arc<PdfObjectRef>,
    },
}

impl From<ActionTreeSource> for plugin::ActionTreeSource {
    fn from(source: ActionTreeSource) -> Self {
        match source {
            ActionTreeSource::Annotation { annotation, page, event } => {
                plugin::ActionTreeSource::Annotation {
                    annotation: annotation.on_page(page),
                    page: page.into(),
                    event: event.map(|e| match e {
                        ActionAnnotationTreeEvent::Activate => {
                            plugin::AnnotationTreeEvent::Activate(plugin::ActivateTag::Activate)
                        }
                        ActionAnnotationTreeEvent::Event { kind } => {
                            plugin::AnnotationTreeEvent::Event(kind)
                        }
                    }),
                }
            }
            ActionTreeSource::Field { field, event } => {
                plugin::ActionTreeSource::Field { field: field.0.clone(), event }
            }
            ActionTreeSource::Page { page, event } => {
                plugin::ActionTreeSource::Page { page: page.into(), event }
            }
            ActionTreeSource::Document { event } => plugin::ActionTreeSource::Document { event },
            ActionTreeSource::Outline { item } => {
                plugin::ActionTreeSource::Outline { item: item.0.clone() }
            }
        }
    }
}

/// What happened to one action in a tree.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ActionNodeResult {
    /// Child indexes from the root: `[]` is the root, `[0]` its first `/Next`.
    pub path: Vec<u32>,
    /// The action's type, such as `goto`.
    pub node_type: String,
    /// What happened to it.
    pub status: ActionNodeStatus,
    /// More about what happened. Absent when there's nothing more.
    pub detail: Option<String>,
}

impl From<&plugin::ActionNodeResult> for ActionNodeResult {
    fn from(node: &plugin::ActionNodeResult) -> Self {
        ActionNodeResult {
            path: node.path.iter().map(|i| u32::try_from(*i).unwrap_or(u32::MAX)).collect(),
            node_type: node.node_type.clone(),
            status: node.status,
            detail: node.detail.clone(),
        }
    }
}

/// How one action tree's run went.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ActionDispatchResult {
    /// How it went overall.
    pub status: ActionResultStatus,
    /// What happened to each action, in run order.
    pub nodes: Vec<ActionNodeResult>,
    /// What the run noticed.
    pub diagnostics: Vec<ActionDiagnostic>,
}

impl From<&plugin::ActionDispatchResult> for ActionDispatchResult {
    fn from(result: &plugin::ActionDispatchResult) -> Self {
        ActionDispatchResult {
            status: result.status,
            nodes: result.nodes.iter().map(Into::into).collect(),
            diagnostics: result.diagnostics.clone(),
        }
    }
}

/// One tree's run inside a trigger.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ActionStepResult {
    /// What started this tree.
    pub source: ActionSource,
    /// The tree.
    pub tree: Arc<PdfActionTree>,
    /// How it went.
    pub result: ActionDispatchResult,
}

/// How a trigger went.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ActionTriggerResult {
    /// How it went overall.
    pub status: ActionResultStatus,
    /// One entry per tree the trigger ran.
    pub steps: Vec<ActionStepResult>,
    /// Diagnostics about the trigger itself, such as a disabled family. Each tree's own are in its
    /// `result`.
    pub diagnostics: Vec<ActionDiagnostic>,
}

impl From<&plugin::ActionTriggerResult> for ActionTriggerResult {
    fn from(result: &plugin::ActionTriggerResult) -> Self {
        ActionTriggerResult {
            status: result.status,
            steps: result
                .steps
                .iter()
                .map(|step| ActionStepResult {
                    source: (&step.source).into(),
                    tree: PdfActionTree::wrap(&step.tree),
                    result: (&step.result).into(),
                })
                .collect(),
            diagnostics: result.diagnostics.clone(),
        }
    }
}

/// One tree ran, whatever started it.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ActionExecutedEvent {
    /// The tree.
    pub tree: Arc<PdfActionTree>,
    /// How it went.
    pub result: ActionDispatchResult,
    /// What started it.
    pub source: ActionSource,
}

/// An action was blocked, reported or couldn't run. `action` and `source`
/// are `None` for a diagnostic about no one action.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ActionDiagnosticReported {
    /// What the diagnostic is about.
    pub code: ActionDiagnosticCode,
    /// The action's type. Absent for a diagnostic about no one action.
    pub action: Option<String>,
    /// What started the action. Absent for a diagnostic about no one action.
    pub source: Option<ActionSource>,
}

/// The document-open sequence ran. It runs once per document.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct OpenSequenceCompleted {
    /// How it went.
    pub result: ActionTriggerResult,
}

/// What a script diagnostic is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum ScriptDiagnosticCode {
    /// A script tried to reach the network.
    BlockedNetwork,
    /// A script used something the viewer doesn't support.
    UnsupportedApi,
    /// A script set a value the field can't take.
    InvalidFieldValue,
    /// A script threw, and it was turned into a warning so filling the form still works.
    ScriptError,
    /// A UI effect of a script was withheld for lack of permission, such as a print request.
    UiEffectSuppressed,
}

/// A script was stopped from doing something, or used something the viewer doesn't support.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ScriptDiagnostic {
    /// What it's about.
    pub code: ScriptDiagnosticCode,
    /// A message for logs, not for display.
    pub message: String,
}

impl From<&acrojs::ScriptDiagnostic> for ScriptDiagnostic {
    fn from(diagnostic: &acrojs::ScriptDiagnostic) -> Self {
        use acrojs::ScriptDiagnosticCode as C;
        ScriptDiagnostic {
            code: match diagnostic.code {
                C::BlockedNetwork => ScriptDiagnosticCode::BlockedNetwork,
                C::UnsupportedApi => ScriptDiagnosticCode::UnsupportedApi,
                C::InvalidFieldValue => ScriptDiagnosticCode::InvalidFieldValue,
                C::ScriptError => ScriptDiagnosticCode::ScriptError,
                C::UiEffectSuppressed => ScriptDiagnosticCode::UiEffectSuppressed,
            },
            message: diagnostic.message.clone(),
        }
    }
}

/// How a script failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum ScriptErrorKind {
    /// It threw.
    Exception,
    /// It ran past its budget: time, memory, stack, effects or output.
    Budget,
    /// Its output couldn't be read.
    InvalidOutput,
}

impl From<acrojs::ScriptExecutionErrorKind> for ScriptErrorKind {
    fn from(kind: acrojs::ScriptExecutionErrorKind) -> Self {
        match kind {
            acrojs::ScriptExecutionErrorKind::Exception => ScriptErrorKind::Exception,
            acrojs::ScriptExecutionErrorKind::Budget => ScriptErrorKind::Budget,
            acrojs::ScriptExecutionErrorKind::InvalidOutput => ScriptErrorKind::InvalidOutput,
        }
    }
}

/// A script failure.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ScriptExecutionError {
    /// How it failed.
    pub kind: ScriptErrorKind,
    /// The error message.
    pub message: String,
    /// The stack trace. Absent when there's none.
    pub stack: Option<String>,
}

impl From<&acrojs::ScriptExecutionError> for ScriptExecutionError {
    fn from(error: &acrojs::ScriptExecutionError) -> Self {
        ScriptExecutionError {
            kind: error.kind.into(),
            message: error.message.clone(),
            stack: error.stack.clone(),
        }
    }
}

/// A script threw. `source` is `None` for a script no action started.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ScriptFailed {
    /// The failure.
    pub error: ScriptExecutionError,
    /// What started the script. Absent for a script no action started, such as a field's keystroke
    /// script.
    pub source: Option<ActionSource>,
}

/// Something the actions plugin did.
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum ActionsEvent {
    /// Every executed tree: dispatch-driven, verb-driven and lifecycle-driven.
    Executed {
        /// The tree that ran.
        event: ActionExecutedEvent,
    },
    /// An action was blocked, reported or couldn't run.
    DiagnosticReported {
        /// The diagnostic.
        event: ActionDiagnosticReported,
    },
    /// A script was stopped from doing something, or used something unsupported.
    ScriptDiagnosticReported {
        /// The diagnostic.
        event: ScriptDiagnostic,
    },
    /// A script threw.
    ScriptFailed {
        /// The failure.
        event: ScriptFailed,
    },
    /// The document-open sequence ran.
    OpenSequenceCompleted {
        /// How it went.
        event: OpenSequenceCompleted,
    },
}

/// Receives the actions plugin's events for one document. Called on the viewer's thread: return
/// quickly.
#[uniffi::export(with_foreign)]
pub trait ActionsEventListener: Send + Sync {
    /// An event happened.
    fn on_event(&self, event: ActionsEvent);
    /// The document closed: no event follows. Called once, and at once for a
    /// subscription made after the close.
    fn on_end(&self);
}

/// The capability, if its document is still open.
fn open(cap: &ActionsCapability) -> Result<&ActionsCapability, Error> {
    if cap.lifetime().aborted() {
        return Err(plugin_error(
            code::INSTANCE_CLOSED,
            "actions",
            "the document this capability belongs to is closed",
            None,
            None,
        ));
    }
    Ok(cap)
}

/// `null` and `undefined` both mean "no tree here".
fn tree_or_none(value: Value) -> Option<Arc<PdfActionTree>> {
    (!value.is_null() && !epdf_kernel::is_undefined(&value)).then(|| Arc::new(PdfActionTree(value)))
}

/// The actions plugin for one open document: run action trees, dispatch triggers and query what may
/// run. Calls fail with `instance-closed` once the document is closed.
#[derive(uniffi::Object)]
pub struct ActionsHandle {
    pub(crate) cap: KernelBound<ActionsCapability>,
    pub(crate) post: KernelPost,
}

impl ActionsHandle {
    /// On the kernel thread.
    pub fn new(cap: ActionsCapability, post: KernelPost) -> Arc<Self> {
        Arc::new(ActionsHandle { cap: KernelBound::new(cap, post.clone()), post })
    }
}

#[uniffi::export]
impl ActionsHandle {
    /// The `policy` setting, for every document of the registration.
    pub async fn policy(&self) -> Result<ActionPolicy, ViewerError> {
        self.cap.call(|c| Ok(open(c)?.get_settings().policy)).await
    }

    /// Change the `policy` setting row-wise: a row names only the origins it
    /// changes. Reaches every open document.
    pub async fn update_policy(&self, patch: ActionPolicyPatch) -> Result<(), ViewerError> {
        self.cap
            .call(move |c| {
                open(c)?.update_settings(&plugin::ActionsSettingsPatch {
                    policy: Some(patch),
                    ..Default::default()
                });
                Ok(())
            })
            .await
    }

    /// True when the `javascript.enabled` setting was on as the document
    /// opened: a script realm exists. Without an engine every script run
    /// fails.
    pub async fn is_scripting_enabled(&self) -> Result<bool, ViewerError> {
        self.cap.call(|c| Ok(open(c)?.is_scripting_enabled())).await
    }

    /// Run one tree as one transaction on the document's serial queue.
    pub async fn execute(
        &self,
        tree: Arc<PdfActionTree>,
        context: ActionContext,
    ) -> Result<ActionDispatchResult, ViewerError> {
        self.cap
            .call_promise(
                move |c| Ok(open(c)?.execute(tree.0.clone(), context.into(), None)),
                |result: plugin::ActionDispatchResult| ActionDispatchResult::from(&result),
            )
            .await
    }

    /// Whether the root would be allowed (or handed to the adapter) now.
    pub async fn can_execute(
        &self,
        tree: Arc<PdfActionTree>,
        context: ActionContext,
    ) -> Result<bool, ViewerError> {
        self.cap.call(move |c| Ok(open(c)?.can_execute(&tree.0, &context.into()))).await
    }

    /// A Named verb (`NextPage`, `Print`, ...) as a one-node tree.
    pub async fn execute_named(
        &self,
        name: String,
        context: Option<PartialActionContext>,
    ) -> Result<ActionDispatchResult, ViewerError> {
        self.cap
            .call_promise(
                move |c| Ok(open(c)?.execute_named(&name, context.map(Into::into), None)),
                |result: plugin::ActionDispatchResult| ActionDispatchResult::from(&result),
            )
            .await
    }

    /// Whether the policy would run this Named verb from `context`. `Print` also needs the right to
    /// print.
    pub async fn can_execute_named(
        &self,
        name: String,
        context: Option<PartialActionContext>,
    ) -> Result<bool, ViewerError> {
        self.cap.call(move |c| Ok(open(c)?.can_execute_named(&name, context.map(Into::into)))).await
    }

    /// `None` when the source has no tree for that event.
    pub async fn action_tree(
        &self,
        source: ActionTreeSource,
    ) -> Result<Option<Arc<PdfActionTree>>, ViewerError> {
        self.cap
            .call_promise(move |c| Ok(open(c)?.read_action_tree(source.into(), None)), tree_or_none)
            .await
    }

    /// Resolve the trigger's trees and run each; a failed step never skips
    /// its siblings.
    pub async fn dispatch(
        &self,
        trigger: ActionTrigger,
    ) -> Result<ActionTriggerResult, ViewerError> {
        self.cap
            .call_promise(
                move |c| Ok(open(c)?.dispatch(trigger.into(), None)),
                |result: plugin::ActionTriggerResult| ActionTriggerResult::from(&result),
            )
            .await
    }

    /// Whether the trigger's family is enabled in the `triggers` setting.
    pub async fn can_dispatch(&self, trigger: ActionTrigger) -> Result<bool, ViewerError> {
        self.cap.call(move |c| Ok(open(c)?.can_dispatch(&trigger.into()))).await
    }

    /// The will-close trigger: call before closing the document.
    pub async fn prepare_close(&self) -> Result<ActionTriggerResult, ViewerError> {
        self.cap
            .call_promise(
                |c| Ok(open(c)?.prepare_close(None)),
                |result: plugin::ActionTriggerResult| ActionTriggerResult::from(&result),
            )
            .await
    }

    /// The listener is registered on the kernel thread after this returns.
    /// It gets `on_end` when the document closes (at once if it already has).
    pub fn subscribe(&self, listener: Arc<dyn ActionsEventListener>) -> Arc<Subscription> {
        let (subscription, slot) = Subscription::pending(self.post.clone());
        self.cap.fire(move |c| {
            let ending = listener.clone();
            slot.fill_until_end(
                c.lifetime(),
                || {
                    let hooks: Vec<Unsubscribe> = vec![
                        {
                            let l = listener.clone();
                            c.on_executed(move |e| {
                                l.on_event(ActionsEvent::Executed {
                                    event: ActionExecutedEvent {
                                        tree: PdfActionTree::wrap(&e.tree),
                                        result: (&e.result).into(),
                                        source: (&e.source).into(),
                                    },
                                });
                                Ok(())
                            })
                        },
                        {
                            let l = listener.clone();
                            c.on_diagnostic_reported(move |e| {
                                l.on_event(ActionsEvent::DiagnosticReported {
                                    event: ActionDiagnosticReported {
                                        code: e.code,
                                        action: e.action.clone(),
                                        source: e.source.as_ref().map(Into::into),
                                    },
                                });
                                Ok(())
                            })
                        },
                        {
                            let l = listener.clone();
                            c.on_script_diagnostic_reported(move |e| {
                                l.on_event(ActionsEvent::ScriptDiagnosticReported {
                                    event: e.into(),
                                });
                                Ok(())
                            })
                        },
                        {
                            let l = listener.clone();
                            c.on_script_failed(move |e| {
                                l.on_event(ActionsEvent::ScriptFailed {
                                    event: ScriptFailed {
                                        error: (&e.error).into(),
                                        source: e.source.as_ref().map(Into::into),
                                    },
                                });
                                Ok(())
                            })
                        },
                        {
                            let l = listener.clone();
                            c.on_open_sequence_completed(move |e| {
                                l.on_event(ActionsEvent::OpenSequenceCompleted {
                                    event: OpenSequenceCompleted { result: (&e.result).into() },
                                });
                                Ok(())
                            })
                        },
                    ];
                    Unsubscribe::new(move || hooks.iter().for_each(Unsubscribe::call))
                },
                move || ending.on_end(),
            );
        });
        subscription
    }
}

/// `actionsPlugin(config)` as Swift configures it.
///
/// `Eq` and `Hash` are exported for the reason `ActionsJavaScriptConfig`
/// gives: `ViewerConfig` holds this record and needs Swift `Equatable`.
#[derive(Clone, Debug, Default, uniffi::Record)]
#[uniffi::export(Eq, Hash)]
pub struct ActionsConfig {
    /// Row-wise overrides of the default policy.
    #[uniffi(default = None)]
    pub policy: Option<ActionPolicyPatch>,
    /// Trigger-family gates, default all on.
    #[uniffi(default = None)]
    pub triggers: Option<TriggerGates>,
    /// When the document-open sequence fires. Default `auto`: when the stage
    /// first shows a page of the document, when a UI adapter installs or on
    /// the first user dispatch, whichever comes first.
    #[uniffi(default = None)]
    pub open_sequence: Option<OpenSequence>,
    /// PDF JavaScript. `None` leaves scripting off; `enabled` without an
    /// engine gives the document a realm whose every run fails.
    #[uniffi(default = None)]
    pub javascript: Option<sandbox::ActionsJavaScriptConfig>,
    /// Local minus UTC, in minutes, for script dates. Fixed for the
    /// viewer's lifetime. Default zero.
    #[uniffi(default = None)]
    pub utc_offset_minutes: Option<i32>,
}

impl PartialEq for ActionsConfig {
    fn eq(&self, other: &Self) -> bool {
        self.policy == other.policy
            && self.triggers == other.triggers
            && self.open_sequence == other.open_sequence
            && self.javascript == other.javascript
            && self.utc_offset_minutes == other.utc_offset_minutes
    }
}

impl Eq for ActionsConfig {}

/// Hashes a subset of what `eq` compares, which keeps equal configs equal
/// in hash without `Hash` on the policy records.
impl Hash for ActionsConfig {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.open_sequence.as_ref().map(std::mem::discriminant).hash(state);
        self.javascript.hash(state);
        self.utc_offset_minutes.hash(state);
    }
}

impl ActionsConfig {
    /// The plugin's config. A throwing observer is reported through the
    /// kernel, as every capability event's is.
    pub fn into_plugin_config(self) -> crate::ActionsConfig {
        let offset = self.utc_offset_minutes;
        crate::ActionsConfig {
            policy: self.policy,
            triggers: self.triggers,
            open_sequence: self.open_sequence,
            javascript: self.javascript.map(|js| crate::JavaScriptConfig {
                host_utc_offset_minutes: offset.map(|minutes| {
                    Rc::new(move |_now: f64| f64::from(minutes)) as Rc<dyn Fn(f64) -> f64>
                }),
                ..crate::JavaScriptConfig::from(js)
            }),
        }
    }
}

mod settings;
pub use settings::*;
