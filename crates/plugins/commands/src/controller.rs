//! `controller.ts`: the commands (from the settings, added while the app
//! runs, and from families), resolution for a document (derivations over
//! live state, safe to throw, asked once per store change), the one way to
//! run a command, what the
//! session may run, and the host-only keystroke matcher. Turning commands
//! off is `turning_off.rs`.
//!
//! Definitions hold functions, so the commands added while the app runs
//! are a map outside state; every change to it calls `ctx.notify()` so
//! readers read again.
//!
//! The TypeScript's `memo` and `sharedByKey` reads are ported as caches that
//! compare their inputs as the TypeScript's `Object.is` does: an `Rc` by its
//! address (the cache holds it, or a `Weak` to it, so its address is never
//! reused), a string or a boolean by value. What a document's reads answered
//! is kept only while the document is open: a capability a derivation looked
//! up belongs to the document's plugins, and a registered command's functions
//! may capture anything. For any other id an answer lives as long as somebody
//! holds it.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::{Rc, Weak};

use epdf_kernel::cancellable::cancellable;
use epdf_kernel::error::{code, plugin_error, to_plugin_error};
use epdf_kernel::event_hook::EventHookSource;
use epdf_kernel::rt::{self, Promise};
use epdf_kernel::settings::InstanceSettings;
use epdf_kernel::signal::AbortSignal;
use epdf_kernel::store::Unsubscribe;
use epdf_kernel::{Controller, DOCUMENTS, Error};
use epdf_plugin_shell::{OpenSurfaceOptions, SHELL};
use epdf_ui_core::js::trim;
use epdf_ui_core::shortcuts::{KeyStroke, ShortcutOptions, match_shortcut};
use serde_json::Value;

use crate::availability::{
    Translate, is_turned_off, label_of, label_params_of, locked_key_of, locked_message,
    not_allowed_key_of, not_allowed_message, params_json, params_through_json, refusal_of,
    translate_of,
};
use crate::contract::{
    AccentDerivation, CommandCtx, CommandDef, CommandExecutedEvent, CommandExecutionFailedEvent,
    CommandFamily, CommandItem, CommandRefusal, CommandsConfig, CommandsSettings,
    CommandsSettingsChanged, Derivation, ExecuteOptions, ExecuteResult, IconAccent,
    MatchStrokeOptions, MenuTarget, NotAllowedMode, Panel, RegisterCommandOptions, RejectReason,
    ResolvedCommand, ShortcutBinding, ShortcutMatch,
};
use crate::registry::{
    CommandRegistry, ConfiguredCommands, RegisteredCommand, configured_commands, registered_command,
};
use crate::settings::CommandTable;

/// The context the controller receives: the plugin has no slice.
pub type CommandsContext = Controller<Value, Value>;

/// `panelTarget`: a string panel is `{id}`, an object panel is itself.
fn panel_target(def: &CommandDef) -> Option<(&str, Option<&str>, Option<bool>)> {
    match def.panel.as_ref()? {
        Panel::Id(id) => Some((id, None, None)),
        Panel::Target { id, exclusive, focus } => Some((id, exclusive.as_deref(), *focus)),
    }
}

/// A `menu` or `modal` id as a condition: absent and empty are both falsy.
/// `pressableOf`: a toggle has an `active` of its own, or opens a panel. A
/// menu's button says it's expanded instead.
fn pressable_of(def: &CommandDef) -> bool {
    truthy(&def.menu).is_none() && (def.active.is_some() || def.panel.is_some())
}

fn truthy(value: &Option<String>) -> Option<&str> {
    value.as_deref().filter(|v| !v.is_empty())
}

/// `derive`: without a derivation the command is what `absent` says; one
/// that throws (it needs a document and none is open, say) says no, so the
/// button renders disabled, not pressed or hidden instead of breaking.
fn derive(f: Option<&Derivation>, c: &CommandCtx, absent: bool) -> bool {
    match f {
        None => absent,
        Some(f) => f(c).unwrap_or(false),
    }
}

/// `deriveAccent`: a throw means no accent.
fn derive_accent(f: Option<&AccentDerivation>, c: &CommandCtx) -> Option<IconAccent> {
    f.and_then(|f| f(c).ok().flatten())
}

/// `Answers`: what one command's derivations answer for a document, as
/// values a memo can compare: the translate function and its
/// label's `labelParams` (as JSON, so equal values compare equal), the
/// accent colors, the enabled/active/visible flags, and the keys of the
/// sentences that say why it's disabled: the scope doesn't allow it (when it
/// shows disabled for that), or a lock holds its setting. The label and the
/// sentences are translated from these, only when one of them changes.
struct Answers {
    translate: Translate,
    /// `JSON.stringify(labelParams)`, with the params it was made from.
    label_params: Option<(String, epdf_plugin_i18n::Params)>,
    accent_primary: Option<String>,
    accent_secondary: Option<String>,
    enabled: bool,
    active: bool,
    visible: bool,
    not_allowed_key: Option<String>,
    locked_key: Option<String>,
}

/// A map by document: `None` is the active one, and an empty string is an id
/// as any other. A lookup borrows the id.
struct ByDocument<V> {
    active: V,
    named: HashMap<String, V>,
}

impl<V: Default> Default for ByDocument<V> {
    fn default() -> Self {
        ByDocument { active: V::default(), named: HashMap::new() }
    }
}

impl<V> ByDocument<V> {
    fn get(&self, document_id: Option<&str>) -> Option<&V> {
        match document_id {
            None => Some(&self.active),
            Some(id) => self.named.get(id),
        }
    }

    fn get_mut(&mut self, document_id: Option<&str>) -> Option<&mut V> {
        match document_id {
            None => Some(&mut self.active),
            Some(id) => self.named.get_mut(id),
        }
    }
}

/// A value its readers share while one of them holds it, as a `WeakRef`
/// does, and that is kept here too while its document is open.
struct Held<T> {
    shared: Weak<T>,
    kept: Option<Rc<T>>,
}

impl<T> Held<T> {
    fn new(value: &Rc<T>, keep: bool) -> Self {
        Held { shared: Rc::downgrade(value), kept: keep.then(|| value.clone()) }
    }

    fn get(&self) -> Option<Rc<T>> {
        self.shared.upgrade()
    }

    fn is_held(&self) -> bool {
        self.shared.strong_count() > 0
    }
}

/// One command as a document shows it.
struct CommandReads {
    /// What it was read from. Weak, so a removed command goes with whatever
    /// its functions captured.
    entry: Weak<RegisteredCommand>,
    /// `answersById`: its answers, asked at most once per store change.
    asked: u64,
    answers: Answers,
    /// Built again only when the answers changed.
    resolved: Held<ResolvedCommand>,
    /// `resolved` as JSON text.
    #[cfg(feature = "harness")]
    text: Option<Rc<str>>,
}

/// What was read for one document.
#[derive(Default)]
struct DocumentReads {
    /// The context the derivations read, the same until the store changes.
    /// It holds the capabilities they looked up, so it goes when the document
    /// closes.
    context: Option<(u64, Held<CommandCtx>)>,
    commands: HashMap<String, CommandReads>,
    ids: Option<(IdsInputs, Held<Vec<String>>)>,
    list: Option<Held<Vec<Rc<ResolvedCommand>>>>,
}

impl DocumentReads {
    /// Whether anything it answered is still held.
    fn is_held(&self) -> bool {
        self.ids.as_ref().is_some_and(|(_, ids)| ids.is_held())
            || self.list.as_ref().is_some_and(Held::is_held)
            || self.commands.values().any(|command| command.resolved.is_held())
    }

    /// Keep nothing: from here on an answer lives while somebody holds it.
    fn let_go(&mut self) {
        self.context = None;
        self.list.iter_mut().for_each(|list| list.kept = None);
        self.ids.iter_mut().for_each(|(_, ids)| ids.kept = None);
        self.commands.values_mut().for_each(|command| command.resolved.kept = None);
    }
}

/// `availabilityOf`'s answer.
struct Availability {
    enabled: bool,
    visible: bool,
    not_allowed_key: Option<String>,
    locked_key: Option<String>,
}

fn same_translate(a: &Translate, b: &Translate) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => Rc::ptr_eq(a, b),
        _ => false,
    }
}

impl Answers {
    /// `sameInputs`, for one entry: the translate function by identity, the
    /// rest by value.
    fn same(&self, other: &Answers) -> bool {
        same_translate(&self.translate, &other.translate)
            && self.label_params.as_ref().map(|(json, _)| json)
                == other.label_params.as_ref().map(|(json, _)| json)
            && self.accent_primary == other.accent_primary
            && self.accent_secondary == other.accent_secondary
            && self.enabled == other.enabled
            && self.active == other.active
            && self.visible == other.visible
            && self.not_allowed_key == other.not_allowed_key
            && self.locked_key == other.locked_key
    }

    /// The memo's compute: the resolved command, label and sentences
    /// translated.
    fn resolved(&self, entry: &RegisteredCommand) -> Rc<ResolvedCommand> {
        let def = &entry.def;
        let params = self.label_params.as_ref().map(|(_, params)| params);
        let label = label_of(def, params, &self.translate);
        let disabled_reason = match (&self.not_allowed_key, &self.locked_key) {
            (Some(key), _) => Some(not_allowed_message(key, &label, &self.translate)),
            (None, Some(key)) => Some(locked_message(key, &label, &self.translate)),
            (None, None) => None,
        };
        let icon_accent = match (&self.accent_primary, &self.accent_secondary) {
            (None, None) => None,
            (primary, secondary) => {
                Some(IconAccent { primary: primary.clone(), secondary: secondary.clone() })
            }
        };
        Rc::new(ResolvedCommand {
            id: def.id.clone(),
            label,
            icon: def.icon.clone(),
            icon_accent,
            shortcuts: entry.shortcuts.clone(),
            menu: def.menu.clone(),
            enabled: self.enabled,
            active: self.active,
            pressable: pressable_of(def),
            visible: self.visible,
            categories: def.categories.clone().unwrap_or_default(),
            disabled_reason,
        })
    }
}

/// Which commands are defined: how often one was added or removed while the
/// app runs, and the configured ones, by identity.
#[derive(Clone)]
struct DefinedInputs {
    registered_version: u64,
    configured: Weak<ConfiguredCommands>,
}

impl DefinedInputs {
    fn same(&self, other: &DefinedInputs) -> bool {
        self.registered_version == other.registered_version
            && Weak::ptr_eq(&self.configured, &other.configured)
    }
}

/// `idsByDocument`'s inputs: the defined commands, and each family's names
/// by identity.
struct IdsInputs {
    defined: DefinedInputs,
    names: Vec<Rc<Vec<String>>>,
}

impl IdsInputs {
    fn same(&self, other: &IdsInputs) -> bool {
        self.defined.same(&other.defined)
            && self.names.len() == other.names.len()
            && self.names.iter().zip(&other.names).all(|(a, b)| Rc::ptr_eq(a, b))
    }
}

type ConfiguredMemo = (Rc<Vec<CommandItem>>, Rc<ConfiguredCommands>);
type DefinedMemo = (DefinedInputs, Vec<Weak<RegisteredCommand>>);
type FamilyMemo = (Weak<CommandFamily>, Vec<(String, Rc<RegisteredCommand>)>);
type ShortcutsMemo = (DefinedInputs, Rc<Vec<ShortcutBinding>>);

struct Inner {
    cx: CommandsContext,
    /// `ctx.settings()`: the instance's view of the registration's store.
    settings: InstanceSettings,
    /// The registration's definitions, which the store's JSON names by
    /// handle.
    table: Rc<CommandTable>,
    /// The last settings JSON decoded, and what it decoded to.
    decoded: RefCell<Option<(Rc<Value>, Rc<CommandsSettings>)>>,
    /// Commands added while the app runs, in the order they were added.
    registered: RefCell<CommandRegistry>,
    /// Bumped on every change to `registered`.
    registered_version: Cell<u64>,
    configured: RefCell<Option<ConfiguredMemo>>,
    defined: RefCell<Option<DefinedMemo>>,
    /// A family's command for one name, made once so it keeps its
    /// identity. It goes with the family, as the TypeScript's `WeakMap` has
    /// it.
    family_commands: RefCell<Vec<FamilyMemo>>,
    /// What was read for each document.
    reads: RefCell<ByDocument<DocumentReads>>,
    shortcuts: RefCell<Option<ShortcutsMemo>>,
    /// `NO_NAMES`.
    no_names: Rc<Vec<String>>,
    executed: EventHookSource<CommandExecutedEvent>,
    execution_failed: EventHookSource<CommandExecutionFailedEvent>,
}

/// `CommandsHostCapability`: the public `CommandsCapability` plus the host
/// lens (`match_stroke`, `get_menu_target`). Cheap to clone; clones share
/// the registry. [`in_scope`](Self::in_scope) gives the view a document's
/// scope sees.
#[derive(Clone)]
pub struct CommandsCapability {
    inner: Rc<Inner>,
    /// The document in scope (`inScope`): what a call that leaves out the
    /// document is for.
    scope: Option<Rc<str>>,
}

/// A [`CommandsCapability`] that doesn't keep the registry alive. Rust
/// only: a definition's closures live in the registry, so one that holds
/// the capability itself forms an `Rc` cycle no garbage collector reclaims.
/// Hold this instead, or resolve `COMMANDS` through the `CommandCtx`.
#[derive(Clone)]
pub struct WeakCommandsCapability {
    inner: Weak<Inner>,
    scope: Option<Rc<str>>,
}

impl WeakCommandsCapability {
    /// The capability, while anything else still holds it.
    pub fn upgrade(&self) -> Option<CommandsCapability> {
        self.inner.upgrade().map(|inner| CommandsCapability { inner, scope: self.scope.clone() })
    }
}

impl CommandsCapability {
    /// A handle for a definition's closures; see [`WeakCommandsCapability`].
    pub fn downgrade(&self) -> WeakCommandsCapability {
        WeakCommandsCapability { inner: Rc::downgrade(&self.inner), scope: self.scope.clone() }
    }

    /// `inScope(commands, documentId)`: the capability as a document's
    /// scope sees it. A call that leaves out the document is for that one:
    /// `resolve_command`, `list_commands`, `search_commands`, `execute`,
    /// `can_execute` and `get_refusal`.
    pub fn in_scope(&self, document_id: &str) -> CommandsCapability {
        CommandsCapability { inner: self.inner.clone(), scope: Some(document_id.into()) }
    }

    /// The document a call is for: the one it names, else the one in scope.
    fn target<'a>(&'a self, document_id: Option<&'a str>) -> Option<&'a str> {
        document_id.or(self.scope.as_deref())
    }

    // ── settings ──

    /// `settings.get()`, decoded once per settings value.
    pub(crate) fn current_settings(&self) -> Rc<CommandsSettings> {
        self.settings_of(self.inner.settings.get())
    }

    fn settings_of(&self, json: Rc<Value>) -> Rc<CommandsSettings> {
        let mut decoded = self.inner.decoded.borrow_mut();
        if let Some((cached, settings)) = &*decoded
            && Rc::ptr_eq(cached, &json)
        {
            return settings.clone();
        }
        let previous = decoded.as_ref().map(|(json, settings)| (json.as_ref(), settings.as_ref()));
        let cx = self.inner.cx.clone();
        let settings = Rc::new(
            self.inner.table.decode(&json, previous, &move |error| cx.report_error(&error)),
        );
        *decoded = Some((json, settings.clone()));
        settings
    }

    /// The workspace lifetime used by retained native settings handles.
    #[cfg(feature = "uniffi")]
    pub(crate) fn lifetime(&self) -> &epdf_kernel::signal::AbortSignal {
        self.inner.cx.lifetime()
    }

    /// `getSettings()`: the settings in effect, the same `Rc` until a setting changes.
    pub fn get_settings(&self) -> Rc<CommandsSettings> {
        self.current_settings()
    }

    /// `updateSettings(changes)`: merge `changes` into the settings. Fires
    /// `on_settings_changed` once when a setting changed.
    pub fn update_settings(&self, changes: &CommandsConfig) {
        self.inner.settings.store.update_settings(&self.inner.table.encode(changes));
        self.inner.table.release_unnamed(&self.inner.settings.store);
    }

    /// How many definitions the registration's table holds (M37's guard).
    #[doc(hidden)]
    pub fn retained_commands(&self) -> usize {
        self.inner.table.retained()
    }

    /// How many documents, open or not, something is kept for.
    #[doc(hidden)]
    pub fn retained_documents(&self) -> usize {
        self.inner.reads.borrow().named.len()
    }

    /// How many families' commands are kept.
    #[doc(hidden)]
    pub fn retained_families(&self) -> usize {
        self.inner.family_commands.borrow().len()
    }

    /// `resetSettings()`: back to what the app registered.
    pub fn reset_settings(&self) {
        self.inner.settings.store.reset_settings();
        self.inner.table.release_unnamed(&self.inner.settings.store);
    }

    /// `onSettingsChanged(listener)`.
    pub fn on_settings_changed(
        &self,
        listener: impl Fn(&CommandsSettingsChanged) -> Result<(), Error> + 'static,
    ) -> Unsubscribe {
        let this = self.downgrade();
        self.inner.settings.events.on(move |event| {
            let Some(this) = this.upgrade() else { return Ok(()) };
            listener(&CommandsSettingsChanged {
                settings: this.settings_of(event.settings.clone()),
                changed_keys: event.changed.clone(),
            })
        })
    }

    // ── the commands ──

    /// `commandContext`: capabilities for the command's document, the one
    /// named, else the active one. Reading the active one throws on a
    /// destroyed kernel.
    fn command_context(
        &self,
        document_id: Option<&str>,
        args: Option<Value>,
        signal: Option<AbortSignal>,
    ) -> Result<CommandCtx, Error> {
        let ctx = self.inner.cx.plugin_context();
        let target = match document_id {
            Some(id) => Some(id.to_string()),
            None => ctx.get(&DOCUMENTS)?.get_active_id(),
        };
        let app_state = self.current_settings().app_state.clone();
        Ok(CommandCtx {
            document_id: target,
            app_state,
            args,
            signal,
            ctx: ctx.clone(),
            found: None,
            printed: Rc::default(),
            app_state_text: Rc::default(),
        })
    }

    /// `registeredChanged`.
    fn registered_changed(&self) {
        let inner = &self.inner;
        inner.registered_version.set(inner.registered_version.get() + 1);
        self.let_removed_commands_go();
        inner.cx.notify();
    }

    /// Forget what was read of commands that are gone, and the commands of
    /// families that are.
    fn let_removed_commands_go(&self) {
        let families = {
            let mut families = self.inner.family_commands.borrow_mut();
            let (kept, gone) =
                families.drain(..).partition(|(family, _)| family.strong_count() > 0);
            *families = kept;
            let gone: Vec<FamilyMemo> = gone;
            gone
        };
        drop(families);
        let reads = &mut *self.inner.reads.borrow_mut();
        for reads in std::iter::once(&mut reads.active).chain(reads.named.values_mut()) {
            reads.commands.retain(|_, command| command.entry.strong_count() > 0);
        }
    }

    /// `configured`: the commands the settings define, rebuilt when the
    /// setting changes. A list with an unparsable shortcut throws on every
    /// read.
    fn configured(&self) -> Result<Rc<ConfiguredCommands>, Error> {
        let items = self.current_settings().commands.clone();
        if let Some((held, configured)) = &*self.inner.configured.borrow()
            && Rc::ptr_eq(held, &items)
        {
            return Ok(configured.clone());
        }
        let configured = Rc::new(configured_commands(&items)?);
        let replaced = self.inner.configured.borrow_mut().replace((items, configured.clone()));
        drop(replaced);
        self.let_removed_commands_go();
        Ok(configured)
    }

    /// `familyCommand`: a family's command for one name, made once.
    fn family_command(&self, family: &Rc<CommandFamily>, name: &str) -> Rc<RegisteredCommand> {
        let cached = self.inner.family_commands.borrow().iter().find_map(|(f, by_name)| {
            std::ptr::eq(f.as_ptr(), Rc::as_ptr(family))
                .then(|| by_name.iter().find(|(n, _)| n == name).map(|(_, e)| e.clone()))
                .flatten()
        });
        if let Some(entry) = cached {
            return entry;
        }
        let mut def = (family.command)(name);
        def.id = format!("{}{name}", family.prefix);
        def.shortcut = None;
        let entry = Rc::new(RegisteredCommand {
            def: Rc::new(def),
            shortcuts: Vec::new(),
            parsed: Vec::new(),
        });
        let mut families = self.inner.family_commands.borrow_mut();
        match families.iter_mut().find(|(f, _)| std::ptr::eq(f.as_ptr(), Rc::as_ptr(family))) {
            Some((_, by_name)) => match by_name.iter_mut().find(|(n, _)| n == name) {
                Some(slot) => slot.1 = entry.clone(),
                None => by_name.push((name.to_string(), entry.clone())),
            },
            None => families.push((Rc::downgrade(family), vec![(name.to_string(), entry.clone())])),
        }
        entry
    }

    /// `entryOf`: one added while the app runs, else the settings', else a
    /// family's.
    fn entry_of(&self, id: &str) -> Result<Option<Rc<RegisteredCommand>>, Error> {
        let configured = self.configured()?;
        let registered = self.inner.registered.borrow().get(id);
        if let Some(entry) = registered.or_else(|| configured.commands.get(id)) {
            return Ok(Some(entry));
        }
        let family = configured.families.iter().find(|family| {
            id.starts_with(family.prefix.as_str()) && id.len() > family.prefix.len()
        });
        Ok(family.map(|family| self.family_command(family, &id[family.prefix.len()..])))
    }

    /// `definedCommands`: every command with its own definition (not a
    /// family's), each id once, the settings' first. The memo holds them
    /// weakly: the registry and the settings are what keeps a command.
    fn defined_commands(&self) -> Result<(DefinedInputs, Vec<Rc<RegisteredCommand>>), Error> {
        let configured = self.configured()?;
        let inputs = DefinedInputs {
            registered_version: self.inner.registered_version.get(),
            configured: Rc::downgrade(&configured),
        };
        if let Some((held, defined)) = &*self.inner.defined.borrow()
            && held.same(&inputs)
            && let Some(defined) = defined.iter().map(Weak::upgrade).collect()
        {
            return Ok((inputs, defined));
        }
        let mut entries = CommandRegistry::new();
        for entry in configured.commands.values() {
            entries.set(entry.def.id.clone(), entry.clone());
        }
        for entry in self.inner.registered.borrow().values() {
            entries.set(entry.def.id.clone(), entry.clone());
        }
        let defined = entries.values().cloned().collect::<Vec<_>>();
        *self.inner.defined.borrow_mut() =
            Some((inputs.clone(), defined.iter().map(Rc::downgrade).collect()));
        Ok((inputs, defined))
    }

    /// `namesOf`: a family's names, none when it throws.
    fn names_of(&self, family: &CommandFamily, context: &CommandCtx) -> Rc<Vec<String>> {
        (family.names)(context).unwrap_or_else(|_| self.inner.no_names.clone())
    }

    /// Whether what is read for a document is kept while nobody holds it: for
    /// the active one and for one that is open.
    fn keeps(&self, document_id: Option<&str>) -> bool {
        document_id.is_none_or(|id| {
            self.inner.cx.plugin_context().core().order.iter().any(|open| open == id)
        })
    }

    /// `write` what was read for a document. Asking about an id nobody asked
    /// about before forgets the ids that aren't open and nobody holds an
    /// answer for.
    fn write_reads<R>(
        &self,
        document_id: Option<&str>,
        write: impl FnOnce(&mut DocumentReads) -> R,
    ) -> R {
        let new = self.inner.reads.borrow().get(document_id).is_none();
        if let Some(id) = document_id.filter(|_| new) {
            let order = self.inner.cx.plugin_context().core().order.clone();
            let reads = &mut *self.inner.reads.borrow_mut();
            reads.named.retain(|id, reads| order.contains(id) || reads.is_held());
            reads.named.insert(id.to_string(), DocumentReads::default());
        }
        let mut reads = self.inner.reads.borrow_mut();
        write(reads.get_mut(document_id).expect("just there"))
    }

    /// A document closed, or its id became another one: nothing here keeps
    /// what its plugins gave the commands.
    fn forget_document(&self, document_id: &str) {
        // Dropped once the maps are free again: a capability that goes may
        // take code along that reads commands.
        let _gone = {
            let reads = &mut *self.inner.reads.borrow_mut();
            let active = reads.active.context.take();
            let mut named = reads.named.remove(document_id);
            let context = named.as_mut().and_then(|named| named.context.take());
            if let Some(mut named) = named {
                named.let_go();
                if named.is_held() {
                    reads.named.insert(document_id.to_string(), named);
                }
            }
            (active, context)
        };
    }

    /// `contextByDocument`: the context a document's derivations read
    /// (`None` is the active one), the same until the store changes. It
    /// keeps the capabilities it finds, which stay the same objects until
    /// then. A caller that asks several commands holds it meanwhile: for a
    /// document that isn't open nothing else does.
    fn context_by_document(&self, document_id: Option<&str>) -> Result<Rc<CommandCtx>, Error> {
        let count = self.inner.cx.store_change_count();
        if let Some((held, context)) =
            self.inner.reads.borrow().get(document_id).and_then(|reads| reads.context.as_ref())
            && *held == count
            && let Some(context) = context.get()
        {
            return Ok(context);
        }
        let context = Rc::new(CommandCtx {
            found: Some(Rc::default()),
            ..self.command_context(document_id, None, None)?
        });
        let held = Held::new(&context, self.keeps(document_id));
        let replaced = self.write_reads(document_id, |reads| reads.context.replace((count, held)));
        drop(replaced);
        Ok(context)
    }

    /// `activeOf`: whether a command shows as pressed, its `active`, else
    /// while what it opens is open.
    fn active_of(def: &CommandDef, context: &CommandCtx) -> bool {
        if let Some(active) = &def.active {
            return derive(Some(active), context, false);
        }
        let Some(shell) = context.try_get(&SHELL) else { return false };
        if let Some(menu) = truthy(&def.menu) {
            shell.is_menu_open(menu)
        } else if let Some((panel, _, _)) = panel_target(def) {
            shell.is_open(panel)
        } else if let Some(modal) = truthy(&def.modal) {
            shell.is_open(modal)
        } else {
            false
        }
    }

    /// `availabilityOf`: whether a command can run and whether it shows, as
    /// its derivations answer now, with the keys of the sentences that say
    /// why it's disabled. Turned off hides it; not allowed hides it, or
    /// disables it with the reason; a lock on the setting it changes
    /// disables it with the lock's reason, whatever `notAllowed` says.
    fn availability_of(&self, def: &CommandDef, context: &CommandCtx) -> Availability {
        let settings = self.current_settings();
        let turned_off = is_turned_off(def, &settings);
        let not_allowed = if turned_off { None } else { not_allowed_key_of(def, context) };
        let shown_when_not_allowed = settings.not_allowed == NotAllowedMode::Disable;
        let locked_key =
            if turned_off || not_allowed.is_some() { None } else { locked_key_of(def, context) };
        let ruled_out = turned_off || not_allowed.is_some() || locked_key.is_some();
        let enabled = !ruled_out && derive(def.enabled.as_ref(), context, true);
        let visible = !turned_off
            && (not_allowed.is_none() || shown_when_not_allowed)
            && derive(def.visible.as_ref(), context, true);
        Availability {
            enabled,
            visible,
            not_allowed_key: if shown_when_not_allowed { not_allowed } else { None },
            locked_key,
        }
    }

    /// `answersOf`: what a command's derivations answer for a document now.
    fn answers_of(&self, def: &CommandDef, context: &CommandCtx) -> Answers {
        let Availability { enabled, visible, not_allowed_key, locked_key } =
            self.availability_of(def, context);
        let label_params = label_params_of(def, context)
            .map(|params| (params_json(&params), params_through_json(&params)));
        let translate = translate_of(context);
        let accent = derive_accent(def.icon_accent.as_ref(), context);
        let active = Self::active_of(def, context);
        let (accent_primary, accent_secondary) = match accent {
            Some(accent) => (accent.primary, accent.secondary),
            None => (None, None),
        };
        Answers {
            translate,
            label_params,
            accent_primary,
            accent_secondary,
            enabled,
            active,
            visible,
            not_allowed_key,
            locked_key,
        }
    }

    /// `documentResolution(documentId)(id)`: one document's command as
    /// buttons show it (`None` is the active one). Its answers are asked at
    /// most once per store change however many readers ask, and its resolved
    /// object is built again, label and sentences translated, only when one
    /// of them changed.
    fn resolve_in(
        &self,
        document_id: Option<&str>,
        id: &str,
    ) -> Result<Option<Rc<ResolvedCommand>>, Error> {
        let count = self.inner.cx.store_change_count();
        if let Some(command) =
            self.inner.reads.borrow().get(document_id).and_then(|reads| reads.commands.get(id))
            && command.asked == count
            && command.entry.strong_count() > 0
            && let Some(resolved) = command.resolved.get()
        {
            return Ok(Some(resolved));
        }
        let Some(entry) = self.entry_of(id)? else { return Ok(None) };
        let answers = self.answers_of(&entry.def, &*self.context_by_document(document_id)?);
        let from = Rc::downgrade(&entry);
        let same = self
            .inner
            .reads
            .borrow()
            .get(document_id)
            .and_then(|reads| reads.commands.get(id))
            .filter(|held| Weak::ptr_eq(&held.entry, &from) && held.answers.same(&answers))
            .and_then(|held| held.resolved.get());
        let keep = self.keeps(document_id);
        if let Some(resolved) = same {
            self.write_reads(document_id, |reads| {
                if let Some(command) = reads.commands.get_mut(id) {
                    command.asked = count;
                    command.resolved = Held::new(&resolved, keep);
                }
            });
            return Ok(Some(resolved));
        }
        let resolved = answers.resolved(&entry);
        let command = CommandReads {
            entry: from,
            asked: count,
            answers,
            resolved: Held::new(&resolved, keep),
            #[cfg(feature = "harness")]
            text: None,
        };
        self.write_reads(document_id, |reads| reads.commands.insert(id.to_string(), command));
        Ok(Some(resolved))
    }

    /// `idsByDocument`: every command's id for a document (`None` is the
    /// active one): the defined ones in the order they were added, then
    /// each family's names that no defined command took.
    fn ids_by_document(&self, document_id: Option<&str>) -> Result<Rc<Vec<String>>, Error> {
        let configured = self.configured()?;
        let context = self.context_by_document(document_id)?;
        let (defined_inputs, defined) = self.defined_commands()?;
        let inputs = IdsInputs {
            defined: defined_inputs,
            names: configured.families.iter().map(|f| self.names_of(f, &context)).collect(),
        };
        if let Some((held, ids)) =
            self.inner.reads.borrow().get(document_id).and_then(|reads| reads.ids.as_ref())
            && held.same(&inputs)
            && let Some(ids) = ids.get()
        {
            return Ok(ids);
        }
        let mut ids: Vec<String> = defined.iter().map(|e| e.def.id.clone()).collect();
        let mut taken: std::collections::HashSet<String> = ids.iter().cloned().collect();
        for (family, names) in configured.families.iter().zip(&inputs.names) {
            for name in names.iter() {
                let id = format!("{}{name}", family.prefix);
                if taken.insert(id.clone()) {
                    ids.push(id);
                }
            }
        }
        let ids = Rc::new(ids);
        let held = Held::new(&ids, self.keeps(document_id));
        self.write_reads(document_id, |reads| reads.ids = Some((inputs, held)));
        Ok(ids)
    }

    /// `commandsByDocument`: every command resolved for a document, the
    /// same `Rc` while every one of them is.
    fn commands_by_document(
        &self,
        document_id: Option<&str>,
    ) -> Result<Rc<Vec<Rc<ResolvedCommand>>>, Error> {
        self.configured()?;
        // One context for the whole walk, so the commands share what they
        // look up.
        let _context = self.context_by_document(document_id)?;
        let ids = self.ids_by_document(document_id)?;
        let mut commands = Vec::with_capacity(ids.len());
        for id in ids.iter() {
            commands.extend(self.resolve_in(document_id, id)?);
        }
        if let Some(list) = self
            .inner
            .reads
            .borrow()
            .get(document_id)
            .and_then(|reads| reads.list.as_ref())
            .and_then(Held::get)
            && list.len() == commands.len()
            && list.iter().zip(&commands).all(|(a, b)| Rc::ptr_eq(a, b))
        {
            return Ok(list);
        }
        let list = Rc::new(commands);
        let held = Held::new(&list, self.keeps(document_id));
        self.write_reads(document_id, |reads| reads.list = Some(held));
        Ok(list)
    }

    /// `registerCommand`: add a command while the app runs, and get a
    /// function that removes it. A taken id errs `conflict` unless
    /// `replace`; an unparsable shortcut errs before anything is
    /// registered. The remover removes this registration only: a later
    /// replacement is not its to remove. It holds the registry and its
    /// entry weakly, so a remover the definition's own closures hold
    /// doesn't keep either alive.
    pub fn register_command(
        &self,
        def: impl Into<Rc<CommandDef>>,
        options: RegisterCommandOptions,
    ) -> Result<Rc<dyn Fn()>, Error> {
        let def = def.into();
        let taken =
            self.inner.registered.borrow().has(&def.id) || self.configured()?.commands.has(&def.id);
        if taken && !options.replace {
            return Err(plugin_error(
                code::CONFLICT,
                "commands",
                format!("duplicate command '{}'", def.id),
                None,
                None,
            ));
        }
        let id = def.id.clone();
        let entry = registered_command(def)?;
        self.inner.registered.borrow_mut().set(id.clone(), entry.clone());
        self.registered_changed();
        let this = self.downgrade();
        let entry = Rc::downgrade(&entry);
        Ok(Rc::new(move || {
            let Some(this) = this.upgrade() else { return };
            let ours = this
                .inner
                .registered
                .borrow()
                .get(&id)
                .is_some_and(|current| Weak::ptr_eq(&Rc::downgrade(&current), &entry));
            if !ours {
                return;
            }
            this.inner.registered.borrow_mut().delete(&id);
            this.registered_changed();
        }))
    }

    /// `registerCommands`: `register_command` for each definition, in
    /// order; the function removes all of them. A failure stops there, with
    /// the earlier ones registered and no remover for them, as in the
    /// TypeScript.
    pub fn register_commands(
        &self,
        defs: impl IntoIterator<Item = Rc<CommandDef>>,
        options: RegisterCommandOptions,
    ) -> Result<Rc<dyn Fn()>, Error> {
        let removers = defs
            .into_iter()
            .map(|def| self.register_command(def, options))
            .collect::<Result<Vec<_>, Error>>()?;
        Ok(Rc::new(move || removers.iter().for_each(|remove| remove())))
    }

    /// `hasCommand`: with a family, every id that starts with its prefix
    /// does.
    pub fn has_command(&self, id: &str) -> Result<bool, Error> {
        Ok(self.entry_of(id)?.is_some())
    }

    /// `getCommand`: a command as you defined it.
    pub fn get_command(&self, id: &str) -> Result<Option<Rc<CommandDef>>, Error> {
        Ok(self.entry_of(id)?.map(|entry| entry.def.clone()))
    }

    /// `listCommandIds`: every command's id for the active document, in the
    /// order they were added. The same `Rc` until one changes.
    pub fn list_command_ids(&self) -> Result<Rc<Vec<String>>, Error> {
        self.ids_by_document(None)
    }

    // ── what a button shows ──

    /// `resolveCommand`: a command as a button shows it, or `None` for an
    /// unknown id. The same `Rc` while nothing about it changed. Its
    /// derivations are asked at most once per store change.
    pub fn resolve_command(
        &self,
        id: &str,
        document_id: Option<&str>,
    ) -> Result<Option<Rc<ResolvedCommand>>, Error> {
        self.resolve_in(self.target(document_id), id)
    }

    /// [`resolve_command`](Self::resolve_command) as JSON text, `null` for
    /// an unknown id: printed again only when the resolved command is a new
    /// one. What the conformance adapter answers `resolveCommand` with.
    #[cfg(feature = "harness")]
    pub fn resolve_command_text(
        &self,
        id: &str,
        document_id: Option<&str>,
    ) -> Result<Rc<str>, Error> {
        let document_id = self.target(document_id);
        let Some(resolved) = self.resolve_in(document_id, id)? else { return Ok("null".into()) };
        Ok(self.write_reads(document_id, |reads| {
            let print = || plugin_conformance::TextMemo::default().get_or_print(&resolved);
            match reads.commands.get_mut(id) {
                Some(command) => command.text.get_or_insert_with(print).clone(),
                None => print(),
            }
        }))
    }

    /// `listCommands`: every command, resolved, in the order they were
    /// added. The same `Rc` while nothing changed. A derivation that
    /// removes a command ahead of the walk makes it skip that one, and one
    /// it registers is not visited.
    pub fn list_commands(
        &self,
        document_id: Option<&str>,
    ) -> Result<Rc<Vec<Rc<ResolvedCommand>>>, Error> {
        self.commands_by_document(self.target(document_id))
    }

    /// `searchCommands`: the visible commands whose lowercased label
    /// contains the trimmed, lowercased query, or whose id does.
    pub fn search_commands(
        &self,
        query: &str,
        document_id: Option<&str>,
    ) -> Result<Vec<Rc<ResolvedCommand>>, Error> {
        let needle = trim(query).to_lowercase();
        Ok(self
            .list_commands(document_id)?
            .iter()
            .filter(|command| {
                command.visible
                    && (needle.is_empty()
                        || command.label.to_lowercase().contains(&needle)
                        || command.id.contains(&needle))
            })
            .cloned()
            .collect())
    }

    /// `listShortcuts`: every shortcut with its command. The same `Rc`
    /// until the commands change.
    pub fn list_shortcuts(&self) -> Result<Rc<Vec<ShortcutBinding>>, Error> {
        let (inputs, defined) = self.defined_commands()?;
        if let Some((held, list)) = &*self.inner.shortcuts.borrow()
            && held.same(&inputs)
        {
            return Ok(list.clone());
        }
        let list = Rc::new(
            defined
                .iter()
                .flat_map(|entry| {
                    entry.shortcuts.iter().map(|shortcut| ShortcutBinding {
                        command_id: entry.def.id.clone(),
                        shortcut: shortcut.clone(),
                    })
                })
                .collect::<Vec<_>>(),
        );
        *self.inner.shortcuts.borrow_mut() = Some((inputs, list.clone()));
        Ok(list)
    }

    // ── running them ──

    /// `runCommand`: what running a command does, its `run`, or opening
    /// what it opens.
    fn run_command(def: Rc<CommandDef>, context: CommandCtx) -> Promise<()> {
        Promise::spawn(async move {
            if let Some(run) = &def.run {
                match run(&context)? {
                    // `await undefined`.
                    None => rt::tick().await,
                    Some(pending) => {
                        pending.await?;
                    }
                }
                return Ok(());
            }
            let Some(shell) = context.try_get(&SHELL) else { return Ok(()) };
            if let Some(menu) = truthy(&def.menu) {
                shell.toggle_menu(menu);
            } else if let Some((panel, exclusive, focus)) = panel_target(&def) {
                let options = OpenSurfaceOptions {
                    exclusive: exclusive.map(str::to_string),
                    props: None,
                    focus: focus.unwrap_or(false),
                };
                shell.toggle(panel, Some(options));
            } else if let Some(modal) = truthy(&def.modal) {
                let options = OpenSurfaceOptions {
                    exclusive: Some("modal".into()),
                    props: None,
                    focus: false,
                };
                shell.toggle(modal, Some(options));
            }
            Ok(())
        })
    }

    /// `execute`: run a command. Resolves `Executed` once its `run` has,
    /// firing `on_executed`, or `Rejected` for a command that is unknown,
    /// hidden or disabled. A `run` that throws or rejects fires
    /// `on_execution_failed` and rejects with its `PluginError`; the signal
    /// rejects `operation-cancelled`.
    pub fn execute(&self, id: &str, options: ExecuteOptions) -> Promise<ExecuteResult> {
        let this = self.clone();
        let id = id.to_string();
        let ExecuteOptions { document_id, args, signal } = options;
        let document_id = document_id.or_else(|| self.scope.as_deref().map(str::to_string));
        Promise::spawn(async move {
            if signal.as_ref().is_some_and(AbortSignal::aborted) {
                return Err(plugin_error(
                    code::OPERATION_CANCELLED,
                    "commands",
                    "operation cancelled",
                    None,
                    None,
                ));
            }
            let Some(entry) = this.entry_of(&id)? else {
                return Ok(ExecuteResult::Rejected { reason: RejectReason::NotFound });
            };
            // Asked at this moment, not as of the last store change: a run
            // goes by what the command answers now, also when something
            // outside the viewer changed it since.
            let now = this
                .availability_of(&entry.def, &*this.context_by_document(document_id.as_deref())?);
            if !now.visible {
                return Ok(ExecuteResult::Rejected { reason: RejectReason::Hidden });
            }
            if !now.enabled {
                return Ok(ExecuteResult::Rejected { reason: RejectReason::Disabled });
            }
            let context =
                this.command_context(document_id.as_deref(), args.clone(), signal.clone())?;
            let task = Self::run_command(entry.def.clone(), context.clone());
            // A run may change what the commands read outside the viewer
            // (your app's state): every button asks its command again, so the
            // one just pressed shows what it did, whether it ran or failed.
            let ran = cancellable("commands", signal.clone(), task).await;
            if let Err(error) = ran {
                // The caller cancelling isn't the command failing.
                if signal.as_ref().is_some_and(AbortSignal::aborted)
                    && error.is_plugin_error(Some(code::OPERATION_CANCELLED))
                {
                    this.inner.cx.notify();
                    return Err(error);
                }
                let failure = to_plugin_error("commands", &error);
                this.inner.execution_failed.emit(&CommandExecutionFailedEvent {
                    command_id: id,
                    document_id: context.document_id.clone(),
                    error: failure.plugin_error_info(),
                });
                this.inner.cx.notify();
                return Err(failure);
            }
            this.inner.cx.notify();
            this.inner.executed.emit(&CommandExecutedEvent {
                command_id: id,
                document_id: context.document_id.clone(),
                args,
            });
            Ok(ExecuteResult::Executed)
        })
    }

    /// `canExecute`: it exists, and is enabled and visible as its
    /// derivations answer now.
    pub fn can_execute(&self, id: &str, document_id: Option<&str>) -> Result<bool, Error> {
        let Some(entry) = self.entry_of(id)? else { return Ok(false) };
        let context = self.context_by_document(self.target(document_id))?;
        let now = self.availability_of(&entry.def, &context);
        Ok(now.enabled && now.visible)
    }

    /// `getRefusal`: why a command won't run whatever the moment; `None`
    /// when it may run (or only can't right now), and for an unknown id.
    pub fn get_refusal(
        &self,
        id: &str,
        document_id: Option<&str>,
    ) -> Result<Option<CommandRefusal>, Error> {
        let Some(entry) = self.entry_of(id)? else { return Ok(None) };
        let context = self.context_by_document(self.target(document_id))?;
        Ok(refusal_of(&entry.def, &context, &self.current_settings()))
    }

    // ── events ──

    /// `onExecuted`: a command ran.
    pub fn on_executed(
        &self,
        listener: impl Fn(&CommandExecutedEvent) -> Result<(), Error> + 'static,
    ) -> Unsubscribe {
        self.inner.executed.on(listener)
    }

    /// `onExecutionFailed`: a command's `run` threw.
    pub fn on_execution_failed(
        &self,
        listener: impl Fn(&CommandExecutionFailedEvent) -> Result<(), Error> + 'static,
    ) -> Unsubscribe {
        self.inner.execution_failed.on(listener)
    }

    // ── host lens ──

    /// `matchStroke`: the command whose shortcut a keystroke matches, for
    /// the active document. Of several with the same keys, one that can run
    /// now wins, then one that isn't refused (it only can't run right now);
    /// a refused one counts only while its `visible` says it would show.
    /// With `in_text_field`, only a command whose
    /// `shortcut_in_text_fields` says so matches.
    pub fn match_stroke(
        &self,
        stroke: &KeyStroke,
        options: MatchStrokeOptions,
    ) -> Result<Option<ShortcutMatch>, Error> {
        let platform = ShortcutOptions { is_mac: options.is_mac };
        let mut waiting = None;
        let mut refused = None;
        for entry in self.defined_commands()?.1.iter() {
            let def = &entry.def;
            if options.in_text_field && def.shortcut_in_text_fields != Some(true) {
                continue;
            }
            if !entry.parsed.iter().any(|shortcut| match_shortcut(shortcut, stroke, platform)) {
                continue;
            }
            let context = self.context_by_document(None)?;
            let refusal = refusal_of(def, &context, &self.current_settings());
            let visible = derive(def.visible.as_ref(), &context, true);
            let Some(refusal) = refusal else {
                // Commands that share keys take turns: Escape cancels a
                // drawing while there is one, and lets a snapshot go while
                // there is one.
                let matched = ShortcutMatch { command_id: def.id.clone(), refusal: None };
                if visible && derive(def.enabled.as_ref(), &context, true) {
                    return Ok(Some(matched));
                }
                waiting.get_or_insert(matched);
                continue;
            };
            // A refused command takes its keys only where it would show.
            if !visible {
                continue;
            }
            if refused.is_none() {
                refused =
                    Some(ShortcutMatch { command_id: def.id.clone(), refusal: Some(refusal) });
            }
        }
        Ok(waiting.or(refused))
    }

    /// `getMenuTarget`: the menu a command opens, for the "More" menu's
    /// nested menus; `None` for an unknown id.
    pub fn get_menu_target(&self, id: &str) -> Result<Option<MenuTarget>, Error> {
        Ok(self.entry_of(id)?.map(|entry| MenuTarget { menu: entry.def.menu.clone() }))
    }
}

/// `createCommandsController(ctx)`: reads the settings through the
/// registration's table and returns the api; the plugin has no `connect`.
/// Rust only: it hears a document close, to let go of what it read there,
/// which the TypeScript leaves to the garbage collector.
pub fn create_commands_controller(
    cx: CommandsContext,
    table: Rc<CommandTable>,
) -> Result<CommandsCapability, Error> {
    let settings = cx.settings()?;
    let executed = cx.event_source();
    let execution_failed = cx.event_source();
    let documents = cx.plugin_context().get(&DOCUMENTS)?;
    let commands = CommandsCapability {
        inner: Rc::new(Inner {
            cx: cx.clone(),
            settings,
            table,
            decoded: RefCell::new(None),
            registered: RefCell::new(CommandRegistry::new()),
            registered_version: Cell::new(0),
            configured: RefCell::new(None),
            defined: RefCell::new(None),
            family_commands: RefCell::new(Vec::new()),
            reads: RefCell::default(),
            shortcuts: RefCell::new(None),
            no_names: Rc::new(Vec::new()),
            executed,
            execution_failed,
        }),
        scope: None,
    };
    let weak = commands.downgrade();
    let forget = move |document_id: &str| {
        if let Some(commands) = weak.upgrade() {
            commands.forget_document(document_id);
        }
    };
    if let Some(events) = documents.events() {
        let closed = forget.clone();
        cx.listen(events.closed.on(move |event| {
            closed(event["documentId"].as_str().unwrap_or_default());
            Ok(())
        }));
    }
    cx.listen(documents.on_id_changed().on(move |event| {
        forget(&event.previous_document_id);
        Ok(())
    }));
    Ok(commands)
}
