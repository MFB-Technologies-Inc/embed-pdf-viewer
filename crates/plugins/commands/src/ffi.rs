//! The commands plugin through uniffi: typed records, one workspace handle,
//! one event enum, and Swift-defined commands through `CommandRunner`.
//!
//! A definition's closures are built only for the hooks Swift lists, so an
//! unlisted hook keeps the plugin's default and never crosses the boundary.
//!
//! Migrated by hand to the Task 13.29 contract, compiled and tested since
//! Task 13.33: reads that throw in the TypeScript answer
//! `Result`, reads hand out `Rc`s (copied here), `panel` carries `focus`,
//! and `match_stroke` answers the command with its refusal. Not exposed
//! yet: families, `requires`/`allowed`, a signal on
//! `execute`, and the scoped view.

use std::rc::Rc;
use std::sync::Arc;

use epdf_ffi::{
    ForeignSettle, HostError, HostFailure, KernelBound, KernelPost, PluginErrorInfo,
    RegistrationHandle, Subscription, ViewerError,
};
use epdf_kernel::Error;
use epdf_kernel::error::{code, plugin_error};
use epdf_kernel::rt::Promise;
use epdf_kernel::store::Unsubscribe;
use epdf_ui_core::shortcuts::KeyStroke;
use serde_json::Value;

use crate::contract::{
    CommandCtx, CommandDef, CommandExecutedEvent, CommandExecutionFailedEvent, CommandRefusal,
    CommandsConfig, Derivation, ExecuteOptions, ExecuteResult, IconAccent, MatchStrokeOptions,
    MenuTarget, Panel, RefusalReason, RegisterCommandOptions, RejectReason, ResolvedCommand,
    Shortcut, ShortcutBinding, ShortcutMatch,
};
use crate::controller::CommandsCapability;

fn invalid(message: String) -> Error {
    plugin_error(code::INVALID_INPUT, "commands", message, None, None)
}

/// Which of a command's hooks its runner implements.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum CommandHook {
    /// `run`: the verb. Without it, the command routes to its menu, panel or
    /// modal.
    Run,
    /// `enabled`: whether the command can run now.
    Enabled,
    /// `active`: whether the command is on now, as a pressed toggle.
    Active,
    /// `visible`: whether to show the command now.
    Visible,
    /// `iconAccent`: colors that go with the command's icon now.
    IconAccent,
    /// `locked`: whether a setting the command changes is held by something else.
    Locked,
}

/// Who holds the setting a native command changes and its translated sentence key.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct CommandSettingLock {
    /// Who holds the setting, for logs.
    pub by: String,
    /// A translation key for a sentence that says why the setting is held. When absent, it uses a
    /// generic sentence.
    #[uniffi(default = None)]
    pub reason_key: Option<String>,
}

/// A shell surface the command toggles, optionally exclusive within a tag;
/// with `focus`, opening it asks for the cursor.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct CommandPanel {
    /// The shell surface's id.
    pub id: String,
    /// An exclusivity tag: opening the panel closes other open surfaces with the same tag. Absent
    /// when it has none.
    #[uniffi(default = None)]
    pub exclusive: Option<String>,
    /// `true` moves the cursor into the panel when it opens. When absent, it doesn't.
    #[uniffi(default = None)]
    pub focus: Option<bool>,
}

/// What a hook sees.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct CommandContext {
    /// The command being asked about.
    pub command_id: String,
    /// The target document: explicit, else the active one, else `None`.
    pub document_id: Option<String>,
    /// The caller's arguments as JSON, when it gave any.
    pub args_json: Option<String>,
    /// The current appState setting as JSON, including the undefined marker by default.
    pub app_state_json: String,
}

fn context(command_id: &str, ctx: &CommandCtx) -> CommandContext {
    CommandContext {
        command_id: command_id.to_string(),
        document_id: ctx.document_id().map(str::to_string),
        args_json: ctx.args().map(Value::to_string),
        app_state_json: ctx.app_state_text().to_string(),
    }
}

/// A host-defined command's hooks. Called on the kernel thread. Resolution caches
/// each implemented derive hook's answer and the `icon_accent` answer per command
/// and document until the store changes. Availability checks, including execution,
/// can ask the enabled, visible and lock hooks again within the same store revision.
/// Answer from state the implementation already has. Absent derive hooks retain
/// the command resolution defaults. A throwing derive hook answers false, and a
/// throwing `icon_accent` hook answers no accent. `run` returns at once and answers
/// through `completion`, from any thread.
#[uniffi::export(with_foreign)]
pub trait CommandRunner: Send + Sync {
    /// Runs the command. Return at once and answer through `completion`, from any thread.
    fn run(&self, context: CommandContext, completion: Arc<CommandCompletion>);
    /// `hook` is `Enabled`, `Active` or `Visible`.
    fn derive(&self, context: CommandContext, hook: CommandHook) -> Result<bool, HostError>;
    /// The colors that go with the command's icon now. Absent when there's none.
    fn icon_accent(&self, context: CommandContext) -> Result<Option<IconAccent>, HostError>;
    /// A failed check counts as unlocked, like a TypeScript callback that throws.
    fn locked(&self, context: CommandContext) -> Result<Option<CommandSettingLock>, HostError>;
}

/// The answer to one `CommandRunner::run`. The first call wins; dropping it
/// unanswered fails the command with `operation-failed`.
#[derive(uniffi::Object)]
pub struct CommandCompletion {
    settle: ForeignSettle<Value>,
}

#[uniffi::export]
impl CommandCompletion {
    /// Reports that the command finished.
    pub fn finish(&self) {
        self.settle.settle(|| Ok(Value::Null));
    }

    /// Fails the command with `detail` as its message, code `operation-failed`.
    pub fn fail(&self, detail: String) {
        self.settle.settle(move || Err(Error::new(detail).with("code", code::OPERATION_FAILED)));
    }

    /// Fail with the thrown error's name and code: the command's
    /// `execute` rejects with that code, and `ExecutionFailed` reports it.
    pub fn fail_with(&self, failure: HostFailure) {
        self.settle.fail(failure, "commands");
    }
}

/// A command as Swift defines it.
#[derive(Clone, uniffi::Record)]
pub struct CommandDefinition {
    /// Convention: `domain:verb`.
    pub id: String,
    /// Resolved through i18n when it's installed, else shown as is.
    pub label_key: String,
    /// The icon's name. Absent when it has none.
    #[uniffi(default = None)]
    pub icon: Option<String>,
    /// `Mod+K` style.
    #[uniffi(default = [])]
    pub shortcuts: Vec<String>,
    /// A disabled category hides its commands everywhere.
    #[uniffi(default = [])]
    pub categories: Vec<String>,
    /// A menu the command opens. Absent when it opens none.
    #[uniffi(default = None)]
    pub menu: Option<String>,
    /// A panel the command toggles. Absent when it toggles none.
    #[uniffi(default = None)]
    pub panel: Option<CommandPanel>,
    /// A dialog the command opens, by its shell surface id. Absent when it opens none.
    #[uniffi(default = None)]
    pub modal: Option<String>,
    /// Your implementation of the command's hooks. Absent for a command that only opens its menu,
    /// panel or dialog.
    #[uniffi(default = None)]
    pub runner: Option<Arc<dyn CommandRunner>>,
    /// The hooks `runner` implements. Empty exactly when `runner` is `None`.
    #[uniffi(default = [])]
    pub hooks: Vec<CommandHook>,
}

impl CommandDefinition {
    /// On the kernel thread.
    pub fn into_def(self, post: KernelPost) -> Result<CommandDef, Error> {
        let CommandDefinition {
            id,
            label_key,
            icon,
            shortcuts,
            categories,
            menu,
            panel,
            modal,
            runner,
            hooks,
        } = self;
        let runner = match (runner, hooks.is_empty()) {
            (None, true) => None,
            (Some(runner), false) => Some(runner),
            (None, false) => {
                return Err(invalid(format!(
                    "command '{id}' lists hooks {hooks:?} but has no runner"
                )));
            }
            (Some(_), true) => {
                return Err(invalid(format!("command '{id}' has a runner but lists no hooks")));
            }
        };
        let mut def = CommandDef::new(id.clone(), label_key);
        def.icon = icon;
        def.shortcut = match shortcuts.len() {
            0 => None,
            1 => Some(Shortcut::One(shortcuts.into_iter().next().expect("one shortcut"))),
            _ => Some(Shortcut::Many(shortcuts)),
        };
        def.categories = (!categories.is_empty()).then_some(categories);
        def.menu = menu;
        def.panel = panel.map(|p| match (p.exclusive, p.focus) {
            (None, None) => Panel::Id(p.id),
            (exclusive, focus) => Panel::Target { id: p.id, exclusive, focus },
        });
        def.modal = modal;
        let Some(runner) = runner else { return Ok(def) };
        let derivation = |hook: CommandHook| -> Option<Derivation> {
            hooks.contains(&hook).then(|| {
                let (runner, id) = (runner.clone(), id.clone());
                Rc::new(move |ctx: &CommandCtx| {
                    runner.derive(context(&id, ctx), hook).map_err(Error::from)
                }) as Derivation
            })
        };
        def.enabled = derivation(CommandHook::Enabled);
        def.active = derivation(CommandHook::Active);
        def.visible = derivation(CommandHook::Visible);
        if hooks.contains(&CommandHook::IconAccent) {
            let (runner, id) = (runner.clone(), id.clone());
            def.icon_accent = Some(Rc::new(move |ctx: &CommandCtx| {
                runner.icon_accent(context(&id, ctx)).map_err(Error::from)
            }));
        }
        if hooks.contains(&CommandHook::Locked) {
            let (runner, id) = (runner.clone(), id.clone());
            def.locked = Some(Rc::new(move |ctx| {
                runner
                    .locked(context(&id, ctx))
                    .map(|lock| {
                        lock.map(|lock| epdf_kernel::settings::SettingLock {
                            by: lock.by,
                            reason_key: lock.reason_key,
                        })
                    })
                    .map_err(Error::from)
            }));
        }
        if hooks.contains(&CommandHook::Run) {
            let (runner, id) = (runner.clone(), id.clone());
            def.run = Some(Rc::new(move |ctx: &CommandCtx| {
                let (promise, resolver) = Promise::pending();
                let completion = Arc::new(CommandCompletion {
                    settle: ForeignSettle::new(
                        resolver,
                        post.clone(),
                        "a CommandRunner completion",
                    ),
                });
                runner.run(context(&id, ctx), completion);
                Ok(Some(promise))
            }));
        }
        Ok(def)
    }
}

/// Why `execute` didn't run a command.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum CommandRejectReason {
    /// No command has that id.
    NotFound,
    /// The command is disabled now.
    Disabled,
    /// The command is hidden now.
    Hidden,
}

/// What `execute` did.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum CommandExecuteResult {
    /// The command ran.
    Executed,
    /// The command didn't run, and `reason` says why.
    Rejected { reason: CommandRejectReason },
}

impl From<ExecuteResult> for CommandExecuteResult {
    fn from(result: ExecuteResult) -> Self {
        match result {
            ExecuteResult::Executed => CommandExecuteResult::Executed,
            ExecuteResult::Rejected { reason } => CommandExecuteResult::Rejected {
                reason: match reason {
                    RejectReason::NotFound => CommandRejectReason::NotFound,
                    RejectReason::Disabled => CommandRejectReason::Disabled,
                    RejectReason::Hidden => CommandRejectReason::Hidden,
                },
            },
        }
    }
}

/// A keyboard shortcut and the command it runs.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct CommandShortcutBinding {
    /// The command's id.
    pub command_id: String,
    /// The shortcut, `Mod+K` style.
    pub shortcut: String,
}

impl From<ShortcutBinding> for CommandShortcutBinding {
    fn from(binding: ShortcutBinding) -> Self {
        CommandShortcutBinding { command_id: binding.command_id, shortcut: binding.shortcut }
    }
}

/// The menu a command opens.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct CommandMenuTarget {
    /// The menu's id. Absent when the command opens no menu.
    pub menu: Option<String>,
}

impl From<MenuTarget> for CommandMenuTarget {
    fn from(target: MenuTarget) -> Self {
        CommandMenuTarget { menu: target.menu }
    }
}

/// A key press, as `matchStroke` reads it.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct CommandKeyStroke {
    /// The key's value, as a key event reports it (`k`, `Enter`).
    pub key: String,
    /// The physical key's code, such as `KeyK`. Absent when you don't have it.
    #[uniffi(default = None)]
    pub code: Option<String>,
    /// Control is held.
    #[uniffi(default = false)]
    pub ctrl: bool,
    /// Command (Meta) is held.
    #[uniffi(default = false)]
    pub meta: bool,
    /// Option (Alt) is held.
    #[uniffi(default = false)]
    pub alt: bool,
    /// Shift is held.
    #[uniffi(default = false)]
    pub shift: bool,
}

impl From<CommandKeyStroke> for KeyStroke {
    fn from(stroke: CommandKeyStroke) -> Self {
        KeyStroke {
            key: stroke.key,
            code: stroke.code,
            ctrl_key: stroke.ctrl,
            meta_key: stroke.meta,
            alt_key: stroke.alt,
            shift_key: stroke.shift,
        }
    }
}

/// Why a command won't run whatever the moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum CommandRefusalReason {
    /// Your app turned the command off, by its id or one of its categories.
    TurnedOff,
    /// The session isn't allowed to run it.
    NotAllowed,
    /// A setting it changes is held by something else.
    Locked,
}

/// Why a command won't run, whatever the moment.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct CommandRefusalInfo {
    /// The kind of refusal.
    pub reason: CommandRefusalReason,
    /// A sentence for the user, translated when the i18n plugin is installed.
    pub message: String,
}

impl From<CommandRefusal> for CommandRefusalInfo {
    fn from(refusal: CommandRefusal) -> Self {
        CommandRefusalInfo {
            reason: match refusal.reason {
                RefusalReason::TurnedOff => CommandRefusalReason::TurnedOff,
                RefusalReason::NotAllowed => CommandRefusalReason::NotAllowed,
                RefusalReason::Locked => CommandRefusalReason::Locked,
            },
            message: refusal.message,
        }
    }
}

/// The command a keystroke names, and why it won't run when it's refused.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct CommandShortcutMatch {
    /// The command's id.
    pub command_id: String,
    /// Why it won't run. Absent when it may run.
    pub refusal: Option<CommandRefusalInfo>,
}

impl From<ShortcutMatch> for CommandShortcutMatch {
    fn from(found: ShortcutMatch) -> Self {
        CommandShortcutMatch {
            command_id: found.command_id,
            refusal: found.refusal.map(CommandRefusalInfo::from),
        }
    }
}

/// A registered definition, without its runner.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct CommandSummary {
    /// The command's id.
    pub id: String,
    /// The label as given. Absent when the command has a translation key instead.
    pub label: Option<String>,
    /// The label's translation key. Absent when it has a plain label.
    pub label_key: Option<String>,
    /// The icon's name. Absent when it has none.
    pub icon: Option<String>,
    /// Its keyboard shortcuts, `Mod+K` style.
    pub shortcuts: Vec<String>,
    /// The categories it belongs to.
    pub categories: Vec<String>,
    /// The menu it opens. Absent when it opens none.
    pub menu: Option<String>,
    /// The panel it toggles. Absent when it toggles none.
    pub panel: Option<CommandPanel>,
    /// The dialog it opens. Absent when it opens none.
    pub modal: Option<String>,
    /// Whether it has code that runs, rather than only opening a menu, panel or dialog.
    pub has_runner: bool,
}

impl From<CommandDef> for CommandSummary {
    fn from(def: CommandDef) -> Self {
        CommandSummary {
            id: def.id,
            label: def.label,
            label_key: def.label_key,
            icon: def.icon,
            shortcuts: match def.shortcut {
                None => vec![],
                Some(Shortcut::One(s)) => vec![s],
                Some(Shortcut::Many(list)) => list,
            },
            categories: def.categories.unwrap_or_default(),
            menu: def.menu,
            panel: def.panel.map(|panel| match panel {
                Panel::Id(id) => CommandPanel { id, exclusive: None, focus: None },
                Panel::Target { id, exclusive, focus } => CommandPanel { id, exclusive, focus },
            }),
            modal: def.modal,
            has_runner: def.run.is_some()
                || def.enabled.is_some()
                || def.active.is_some()
                || def.visible.is_some()
                || def.icon_accent.is_some(),
        }
    }
}

/// A command ran.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct CommandExecuted {
    /// The command's id.
    pub command_id: String,
    /// The document it ran for. Absent when there was none.
    pub document_id: Option<String>,
    /// The arguments it was given, as JSON. Absent when it had none.
    pub args_json: Option<String>,
}

impl From<&CommandExecutedEvent> for CommandExecuted {
    fn from(event: &CommandExecutedEvent) -> Self {
        CommandExecuted {
            command_id: event.command_id.clone(),
            document_id: event.document_id.clone(),
            args_json: event.args.as_ref().map(Value::to_string),
        }
    }
}

/// A command failed while running.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct CommandExecutionFailure {
    /// The command's id.
    pub command_id: String,
    /// The document it ran for. Absent when there was none.
    pub document_id: Option<String>,
    /// Why it failed.
    pub error: PluginErrorInfo,
}

impl TryFrom<&CommandExecutionFailedEvent> for CommandExecutionFailure {
    type Error = Error;

    fn try_from(event: &CommandExecutionFailedEvent) -> Result<Self, Error> {
        let field = |key: &str| {
            event.error.get(key).and_then(Value::as_str).map(str::to_string).ok_or_else(|| {
                Error::named("InvalidState", format!("[commands] failure without \"{key}\""))
                    .with("code", "invalid-state")
            })
        };
        Ok(CommandExecutionFailure {
            command_id: event.command_id.clone(),
            document_id: event.document_id.clone(),
            error: PluginErrorInfo {
                code: field("code")?,
                message: field("message")?,
                capability: field("capability")?,
                permission: event
                    .error
                    .get("permission")
                    .and_then(Value::as_str)
                    .map(str::to_string),
            },
        })
    }
}

/// Something the commands plugin reports.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum CommandsEvent {
    /// A command ran.
    Executed { event: CommandExecuted },
    /// A command failed while running.
    ExecutionFailed { event: CommandExecutionFailure },
}

/// Workspace events: the stream lasts as long as the viewer.
#[uniffi::export(with_foreign)]
pub trait CommandsEventListener: Send + Sync {
    /// One event happened.
    fn on_event(&self, event: CommandsEvent);
}

// A `register_command` or `register_commands` call answers with an
// `epdf_ffi::RegistrationHandle` (umbrella Task 0c). Dropping it keeps the
// commands; `unregister` removes them, each only while it is still the
// definition registered under its id.

fn args(args_json: Option<String>) -> Result<Option<Value>, Error> {
    args_json
        .map(|json| {
            serde_json::from_str(&json)
                .map_err(|e| invalid(format!("command args are not JSON: {e}")))
        })
        .transpose()
}

/// The viewer's commands: what each does, how it shows, running them, and turning them off. Shared
/// by every document.
#[derive(uniffi::Object)]
pub struct CommandsHandle {
    cap: KernelBound<CommandsCapability>,
    post: KernelPost,
}

impl CommandsHandle {
    /// On the kernel thread.
    pub fn new(cap: CommandsCapability, post: KernelPost) -> Arc<Self> {
        Arc::new(CommandsHandle { cap: KernelBound::new(cap, post.clone()), post })
    }
}

#[uniffi::export]
impl CommandsHandle {
    /// Replace the appState setting whole, preserving all other settings.
    /// The reserved {"$undefined":true} marker leaves it unchanged; null replaces it.
    /// Invalid JSON leaves the state and its notifications unchanged.
    pub async fn set_app_state_json(&self, app_state_json: String) -> Result<(), ViewerError> {
        self.cap
            .call(move |c| {
                let app_state = serde_json::from_str(&app_state_json)
                    .map_err(|error| invalid(format!("appState is not JSON: {error}")))?;
                c.update_settings(&CommandsConfig {
                    app_state: Some(app_state),
                    ..Default::default()
                });
                Ok(())
            })
            .await
    }

    /// A duplicate id throws `conflict` unless `replace`; an unparsable
    /// shortcut throws too.
    pub async fn register_command(
        &self,
        definition: CommandDefinition,
        replace: bool,
    ) -> Result<Arc<RegistrationHandle>, ViewerError> {
        let post = self.post.clone();
        self.cap
            .call(move |c| {
                let def = Rc::new(definition.into_def(post.clone())?);
                let remove = c.register_command(def, RegisterCommandOptions { replace })?;
                Ok(RegistrationHandle::new(post, move || remove()))
            })
            .await
    }

    /// In order; a failure stops there, with the earlier ones registered.
    pub async fn register_commands(
        &self,
        definitions: Vec<CommandDefinition>,
        replace: bool,
    ) -> Result<Arc<RegistrationHandle>, ViewerError> {
        let post = self.post.clone();
        self.cap
            .call(move |c| {
                let defs = definitions
                    .into_iter()
                    .map(|d| d.into_def(post.clone()).map(Rc::new))
                    .collect::<Result<Vec<_>, _>>()?;
                let remove = c.register_commands(defs, RegisterCommandOptions { replace })?;
                Ok(RegistrationHandle::new(post, move || remove()))
            })
            .await
    }

    /// Whether a command with this id is registered.
    pub async fn has_command(&self, id: String) -> Result<bool, ViewerError> {
        self.cap.call(move |c| c.has_command(&id)).await
    }

    /// A registered command, without its code. Absent when there's no such command.
    pub async fn command(&self, id: String) -> Result<Option<CommandSummary>, ViewerError> {
        self.cap
            .call(move |c| Ok(c.get_command(&id)?.map(|def| CommandSummary::from((*def).clone()))))
            .await
    }

    /// The ids of every registered command.
    pub async fn command_ids(&self) -> Result<Vec<String>, ViewerError> {
        self.cap.call(|c| Ok((*c.list_command_ids()?).clone())).await
    }

    /// Resolves a command for display. This and `commands` can reuse derived answers until the
    /// store changes. Availability checks and execution can call the derivations again.
    pub async fn resolve_command(
        &self,
        id: String,
        document_id: Option<String>,
    ) -> Result<Option<ResolvedCommand>, ViewerError> {
        self.cap
            .call(move |c| {
                Ok(c.resolve_command(&id, document_id.as_deref())?.map(|r| (*r).clone()))
            })
            .await
    }

    /// Every command as a button shows it, for a document (without one, the active one).
    pub async fn commands(
        &self,
        document_id: Option<String>,
    ) -> Result<Vec<ResolvedCommand>, ViewerError> {
        self.cap
            .call(move |c| {
                Ok(c.list_commands(document_id.as_deref())?.iter().map(|r| (**r).clone()).collect())
            })
            .await
    }

    /// Visible commands whose label or id contains the trimmed, lowercased
    /// query.
    pub async fn search_commands(
        &self,
        query: String,
        document_id: Option<String>,
    ) -> Result<Vec<ResolvedCommand>, ViewerError> {
        self.cap
            .call(move |c| {
                Ok(c.search_commands(&query, document_id.as_deref())?
                    .iter()
                    .map(|r| (**r).clone())
                    .collect())
            })
            .await
    }

    /// Every keyboard shortcut and the command it runs.
    pub async fn shortcuts(&self) -> Result<Vec<CommandShortcutBinding>, ViewerError> {
        self.cap
            .call(|c| {
                Ok(c.list_shortcuts()?.iter().cloned().map(CommandShortcutBinding::from).collect())
            })
            .await
    }

    /// `args_json` that isn't JSON throws `invalid-input` before anything
    /// runs.
    pub async fn execute(
        &self,
        id: String,
        document_id: Option<String>,
        args_json: Option<String>,
    ) -> Result<CommandExecuteResult, ViewerError> {
        self.cap
            .call_promise(
                move |c| {
                    let options =
                        ExecuteOptions { document_id, args: args(args_json)?, signal: None };
                    Ok(c.execute(&id, options))
                },
                CommandExecuteResult::from,
            )
            .await
    }

    /// Whether the command exists and is enabled and visible now, for a document (without one, the
    /// active one).
    pub async fn can_execute(
        &self,
        id: String,
        document_id: Option<String>,
    ) -> Result<bool, ViewerError> {
        self.cap.call(move |c| c.can_execute(&id, document_id.as_deref())).await
    }

    /// The categories your app turned off.
    pub async fn disabled_categories(&self) -> Result<Vec<String>, ViewerError> {
        self.cap.call(|c| Ok((*c.get_disabled_categories()).clone())).await
    }

    /// The commands your app turned off, by id.
    pub async fn disabled_commands(&self) -> Result<Vec<String>, ViewerError> {
        self.cap.call(|c| Ok((*settings::open_settings(c)?.get_disabled_commands()).clone())).await
    }

    /// Whether the command is turned off, by its id or through one of its categories.
    pub async fn is_command_disabled(&self, id: String) -> Result<bool, ViewerError> {
        self.cap.call(move |c| settings::open_settings(c)?.is_command_disabled(&id)).await
    }

    /// Turns a command off: it's hidden everywhere.
    pub async fn disable_command(&self, id: String) -> Result<(), ViewerError> {
        self.cap
            .call(move |c| {
                settings::open_settings(c)?.disable_command(&id);
                Ok(())
            })
            .await
    }

    /// Turns a command back on.
    pub async fn enable_command(&self, id: String) -> Result<(), ViewerError> {
        self.cap
            .call(move |c| {
                settings::open_settings(c)?.enable_command(&id);
                Ok(())
            })
            .await
    }

    /// Turns off exactly these commands, by id, and turns the rest back on.
    pub async fn set_disabled_commands(&self, ids: Vec<String>) -> Result<(), ViewerError> {
        self.cap
            .call(move |c| {
                settings::open_settings(c)?.set_disabled_commands(&ids);
                Ok(())
            })
            .await
    }

    /// A permanent refusal, or none for an unknown or temporarily disabled command.
    pub async fn refusal(
        &self,
        id: String,
        document_id: Option<String>,
    ) -> Result<Option<CommandRefusalInfo>, ViewerError> {
        self.cap
            .call(move |c| {
                Ok(settings::open_settings(c)?
                    .get_refusal(&id, document_id.as_deref())?
                    .map(Into::into))
            })
            .await
    }

    /// Whether your app turned this category off.
    pub async fn is_category_disabled(&self, category: String) -> Result<bool, ViewerError> {
        self.cap.call(move |c| Ok(c.is_category_disabled(&category))).await
    }

    /// Turns a category off: its commands are hidden everywhere.
    pub async fn disable_category(&self, category: String) -> Result<(), ViewerError> {
        self.cap
            .call(move |c| {
                c.disable_category(&category);
                Ok(())
            })
            .await
    }

    /// Turns a category back on.
    pub async fn enable_category(&self, category: String) -> Result<(), ViewerError> {
        self.cap
            .call(move |c| {
                c.enable_category(&category);
                Ok(())
            })
            .await
    }

    /// Turns off exactly these categories, and turns the rest back on.
    pub async fn set_disabled_categories(
        &self,
        categories: Vec<String>,
    ) -> Result<(), ViewerError> {
        self.cap
            .call(move |c| {
                c.set_disabled_categories(&categories);
                Ok(())
            })
            .await
    }

    /// The command whose shortcut the stroke matches, for the active
    /// document: one that may run wins; a refused one counts only while it
    /// would show, and comes with its refusal.
    pub async fn match_stroke(
        &self,
        stroke: CommandKeyStroke,
        is_mac: bool,
        in_text_field: bool,
    ) -> Result<Option<CommandShortcutMatch>, ViewerError> {
        self.cap
            .call(move |c| {
                let options = MatchStrokeOptions { is_mac, in_text_field };
                Ok(c.match_stroke(&stroke.into(), options)?.map(CommandShortcutMatch::from))
            })
            .await
    }

    /// The menu a command opens. Absent for an unknown id.
    pub async fn menu_target(&self, id: String) -> Result<Option<CommandMenuTarget>, ViewerError> {
        self.cap.call(move |c| Ok(c.get_menu_target(&id)?.map(CommandMenuTarget::from))).await
    }

    /// The listener is registered on the kernel thread after this returns;
    /// a cancel before then still takes effect.
    pub fn subscribe(&self, listener: Arc<dyn CommandsEventListener>) -> Arc<Subscription> {
        let (subscription, slot) = Subscription::pending(self.post.clone());
        self.cap.fire(move |c| {
            let executed = {
                let listener = listener.clone();
                c.on_executed(move |event| {
                    listener.on_event(CommandsEvent::Executed { event: event.into() });
                    Ok(())
                })
            };
            let failed = c.on_execution_failed(move |event| {
                let event = CommandExecutionFailure::try_from(event)?;
                listener.on_event(CommandsEvent::ExecutionFailed { event });
                Ok(())
            });
            slot.fill(Unsubscribe::new(move || {
                executed.call();
                failed.call();
            }));
        });
        subscription
    }
}

mod settings;
pub use settings::*;
