public import EmbedPDFBindings

/// The commands plugin's live settings: the categories and commands turned
/// off, how a command the permission scope doesn't allow shows
/// (`notAllowed`), and the app state every hook receives, as JSON.
public typealias CommandsSettings = EmbedPDFBindings.CommandsSettings
/// A partial ``CommandsSettings`` for `CommandsCapability.updateSettings(_:)`.
/// A `nil` field leaves that setting as it is.
public typealias CommandsSettingsPatch = EmbedPDFBindings.CommandsSettingsPatch
/// How a command the permission scope doesn't allow shows: `.hide`, the
/// default, or `.disable`, which shows it disabled with its reason in
/// ``ResolvedCommand``'s `disabledReason`.
public typealias NotAllowedMode = EmbedPDFBindings.NotAllowedMode
import Foundation

/// A command you register: its `id` (by convention `domain:verb`), a
/// `labelKey` translated through i18n when that's installed and shown as is
/// otherwise, an optional icon, shortcuts in `Mod+K` style, and categories.
///
/// A command either runs, through its `runner`, or routes: it opens its
/// `menu`, toggles its `panel`, or opens its `modal`. `hooks` must list
/// exactly the hooks `runner` implements, and be empty when there's no
/// runner. ``CommandHandler`` builds both for you through
/// `init(id:labelKey:icon:shortcuts:categories:menu:panel:modal:handler:)`.
public typealias CommandDefinition = EmbedPDFBindings.CommandDefinition
/// A hook a ``CommandRunner`` implements: `.run`, `.enabled`, `.active`,
/// `.visible`, `.iconAccent` or `.locked`. A hook the definition doesn't list
/// keeps the plugin's default.
public typealias CommandHook = EmbedPDFBindings.CommandHook
/// Who holds the setting a command changes (`by`), and an optional
/// translation key (`reasonKey`) for the sentence that says why. A locked
/// command shows disabled and reports a `.locked` refusal.
public typealias CommandSettingLock = EmbedPDFBindings.CommandSettingLock
/// The shell surface a command toggles: its `id`, an optional `exclusive`
/// tag, and `focus`, which asks for the cursor when it opens.
public typealias CommandPanel = EmbedPDFBindings.CommandPanel
/// What every hook receives: the `commandId`, the target `documentId` (the
/// one the caller named, else the active one, else `nil`), the caller's
/// `argsJson`, and the current `appStateJson`.
public typealias CommandContext = EmbedPDFBindings.CommandContext
/// The hooks of a command you define. ``CommandHandler`` implements it from
/// closures.
///
/// Every method is called on the viewer's kernel thread. `derive`,
/// `iconAccent` and `locked` run often, such as when a command is resolved
/// after a store change, so answer them from state you already have. A
/// `derive` that throws answers `false`, an `iconAccent` that throws answers
/// no accent, and a `locked` that throws counts as unlocked. `run` returns at
/// once and answers through its ``CommandCompletion``, from any thread.
public typealias CommandRunner = EmbedPDFBindings.CommandRunner
/// The answer to one `run`: call `finish()`, or `fail(_:)` with the error.
///
/// The first call wins. Dropping it unanswered fails the command with
/// ``PDFError/Code/operationFailed``.
public typealias CommandCompletion = EmbedPDFBindings.CommandCompletion
/// A registered definition without its runner: what `command(_:)` returns.
/// `hasRunner` says whether it has hooks of its own.
public typealias CommandSummary = EmbedPDFBindings.CommandSummary
/// A command as a button shows it right now, with every hook answered.
///
/// `label` is translated. `pressable` marks a toggle, shown pressed while
/// `active`. It requires an `active` hook or a panel and excludes menus.
/// `disabledReason` can explain a lock or a scope denial with `notAllowed`
/// set to `.disable`.
public typealias ResolvedCommand = EmbedPDFBindings.ResolvedCommand
/// Up to two colors that go with a command's icon, as `#rrggbb`:
/// `primary` for the mark (a stroke, the markup or the text color) and
/// `secondary` for the fill.
public typealias IconAccent = EmbedPDFBindings.IconAccent
/// What `execute` did: `.executed` once the command's run finished, or
/// `.rejected` with why it didn't run.
public typealias CommandExecuteResult = EmbedPDFBindings.CommandExecuteResult
/// Why `execute` didn't run a command: it's unknown (`.notFound`),
/// disabled, or hidden.
public typealias CommandRejectReason = EmbedPDFBindings.CommandRejectReason
/// One shortcut, in `Mod+K` style, and the command it runs.
public typealias CommandShortcutBinding = EmbedPDFBindings.CommandShortcutBinding
/// The menu a command opens, `nil` for a command that opens none.
public typealias CommandMenuTarget = EmbedPDFBindings.CommandMenuTarget
/// A key press for `matchStroke(_:isMac:inTextField:)`: the `key` and,
/// optionally, the physical `code`, with the Control, Command (`meta`),
/// Option (`alt`) and Shift modifiers.
public typealias CommandKeyStroke = EmbedPDFBindings.CommandKeyStroke
/// The command a key press matched, with its refusal when it won't run.
public typealias CommandShortcutMatch = EmbedPDFBindings.CommandShortcutMatch
/// Why a command won't run whatever the moment, and a message that says so.
public typealias CommandRefusalInfo = EmbedPDFBindings.CommandRefusalInfo
/// Why a command won't run: it's turned off (`.turnedOff`), the permission
/// scope doesn't allow it (`.notAllowed`), or the setting it changes is
/// locked (`.locked`).
public typealias CommandRefusalReason = EmbedPDFBindings.CommandRefusalReason
/// What ``CommandsCapability/events`` delivers: `.executed` after a command
/// ran, and `.executionFailed` when its run threw.
public typealias CommandsEvent = EmbedPDFBindings.CommandsEvent
/// A command ran: its id, the document it ran for, and its args as JSON.
public typealias CommandExecuted = EmbedPDFBindings.CommandExecuted
/// A command's run failed: its id, the document it ran for, and the error,
/// with its code.
public typealias CommandExecutionFailure = EmbedPDFBindings.CommandExecutionFailure
/// One owner's standard command list, for `ViewerConfig.standardCommands`.
/// The commands plugin joins the named lists in upstream's order: stage,
/// interaction, selection, annotation, history, render, document. The
/// <doc:Commands> article lists each one's command ids.
public typealias StandardCommandList = EmbedPDFBindings.StandardCommandList
/// The clipboard and a file for the user: what the standard commands need
/// from the app.
///
/// Every member is called on the viewer's kernel thread. Return at once, and
/// never wait there for a call to the viewer, which would never end. Throw
/// `HostError.Failed(detail:)` to fail the command with that text.
///
/// Returning from `saveFile(bytes:fileName:contentType:)` counts as saved. When
/// it throws, the command fails and the document keeps its unsaved changes. For
/// a save that takes long, or that the user may cancel, use a
/// ``ViewerFileSaver``, and set this platform with
/// `setCommandsPlatform(_:savesFiles:)` and `savesFiles: false`.
public typealias StandardCommandsPlatform = EmbedPDFBindings.StandardCommandsPlatform
/// The answer to one copy from a ``StandardCommandsPlatform``: call
/// `finish()`, or `fail(_:)` with the error.
///
/// The first call wins. Dropping it unanswered fails the command with
/// ``PDFError/Code/operationFailed``.
public typealias StandardCommandCompletion = EmbedPDFBindings.StandardCommandCompletion

/// A `CommandRunner` from closures. `enabled`, `active`, `visible` and
/// `iconAccent` run on the viewer's kernel thread, and often: answer from
/// state you already have, and never wait on the main actor there.
///
/// The viewer keeps a registered handler until you call `unregister()` or
/// destroy the viewer; closing a document doesn't release it. A handler
/// whose closures hold a capability or the `PDFViewer` keeps the viewer
/// alive until then, as a closure that captures its owner does.
public final class CommandHandler: CommandRunner, Sendable {
  let runBody: (@Sendable (CommandContext) async throws -> Void)?
  let enabled: (@Sendable (CommandContext) -> Bool)?
  let active: (@Sendable (CommandContext) -> Bool)?
  let visible: (@Sendable (CommandContext) -> Bool)?
  let accent: (@Sendable (CommandContext) -> IconAccent?)?
  let lock: (@Sendable (CommandContext) -> CommandSettingLock?)?

  /// A handler with the hooks you pass. A hook you leave `nil` isn't listed
  /// in ``hooks``, so the plugin keeps its default: enabled, not active,
  /// visible, no accent and unlocked.
  ///
  /// - Parameters:
  ///   - run: The command's work. It runs in a new `Task`, so it can await.
  ///     A throw fails the command, keeping a ``PDFError``'s code; a
  ///     `CancellationError` fails it with
  ///     ``PDFError/Code/operationCancelled``.
  ///   - enabled: Whether the command can run now.
  ///   - active: Whether a toggle shows pressed.
  ///   - visible: Whether the command shows at all.
  ///   - iconAccent: The colors that go with its icon.
  ///   - locked: The lock on the setting it changes, or `nil` when it's free.
  public init(
    run: (@Sendable (CommandContext) async throws -> Void)? = nil,
    enabled: (@Sendable (CommandContext) -> Bool)? = nil,
    active: (@Sendable (CommandContext) -> Bool)? = nil,
    visible: (@Sendable (CommandContext) -> Bool)? = nil,
    iconAccent: (@Sendable (CommandContext) -> IconAccent?)? = nil,
    locked: (@Sendable (CommandContext) -> CommandSettingLock?)? = nil
  ) {
    self.runBody = run
    self.enabled = enabled
    self.active = active
    self.visible = visible
    self.accent = iconAccent
    self.lock = locked
  }

  /// The hooks this handler implements, for `CommandDefinition.hooks`.
  public var hooks: [CommandHook] {
    var hooks: [CommandHook] = []
    if runBody != nil { hooks.append(.run) }
    if enabled != nil { hooks.append(.enabled) }
    if active != nil { hooks.append(.active) }
    if visible != nil { hooks.append(.visible) }
    if accent != nil { hooks.append(.iconAccent) }
    if lock != nil { hooks.append(.locked) }
    return hooks
  }

  /// Runs `run` in a new `Task` and answers `completion` when it returns or
  /// throws. Without a `run` closure it finishes at once.
  public func run(context: CommandContext, completion: CommandCompletion) {
    guard let runBody else {
      completion.finish()
      return
    }
    Task {
      do {
        try await runBody(context)
        completion.finish()
      } catch {
        completion.fail(error)
      }
    }
  }

  /// Answers `.enabled`, `.active` or `.visible` from its closure, or the
  /// default when there's none: enabled, not active, visible.
  public func derive(context: CommandContext, hook: CommandHook) throws -> Bool {
    switch hook {
    case .enabled: enabled?(context) ?? true
    case .active: active?(context) ?? false
    case .visible: visible?(context) ?? true
    case .run, .iconAccent, .locked: true
    }
  }

  /// The `locked` closure's answer, or `nil` without one.
  public func locked(context: CommandContext) throws -> CommandSettingLock? {
    lock?(context)
  }

  /// The `iconAccent` closure's answer, or `nil` without one.
  public func iconAccent(context: CommandContext) throws -> IconAccent? {
    accent?(context)
  }
}

extension CommandCompletion {
  /// Fail the command with `error`, keeping its code (see
  /// `HostFailure.init(_:)`): `execute` throws it and `.executionFailed`
  /// reports it.
  public func fail(_ error: any Error) {
    failWith(failure: HostFailure(error))
  }
}

extension CommandDefinition {
  /// A definition whose hooks come from `handler`. A routing command
  /// (menu, panel or modal, no handler) uses the generated initializer.
  /// `handler` has no default so the two never compete for the same call.
  public init(
    id: String,
    labelKey: String,
    icon: String? = nil,
    shortcuts: [String] = [],
    categories: [String] = [],
    menu: String? = nil,
    panel: CommandPanel? = nil,
    modal: String? = nil,
    handler: CommandHandler
  ) {
    self.init(
      id: id, labelKey: labelKey, icon: icon, shortcuts: shortcuts, categories: categories,
      menu: menu, panel: panel, modal: modal, runner: handler, hooks: handler.hooks
    )
  }
}

/// The workspace command registry. Get it with `PDFViewer.commands()`; the
/// viewer needs `ViewerConfig(commands: true)`.
public struct CommandsCapability: Sendable {

  /// Current settings shared by every document using this plugin registration.
  public func settings() async throws(PDFError) -> CommandsSettings {
    try await bridged { try await handle.settings() }
  }

  /// Merge the supplied fields. Clear flags remove nullable values; omission preserves them.
  public func updateSettings(_ patch: CommandsSettingsPatch) async throws(PDFError) {
    try await bridged { try await handle.updateSettings(patch: patch) }
  }

  /// Restore the values supplied at registration, preserving registered host resources.
  public func resetSettings() async throws(PDFError) {
    try await bridged { try await handle.resetSettings() }
  }

  let handle: CommandsHandle
  let viewer: PDFViewer

  /// Throws `conflict` for a duplicate id unless `replace`. Dropping the
  /// registration keeps the command; `unregister()` removes it. The viewer
  /// holds the definition's handler until then (see `CommandHandler`).
  public func register(_ definition: CommandDefinition, replace: Bool = false)
    async throws(PDFError) -> Registration
  {
    Registration(handle: try await bridged { try await handle.registerCommand(definition: definition, replace: replace) })
  }

  /// Registers several commands, in order, under one registration.
  ///
  /// The binding converts all definitions before registering any. A failure
  /// during registration leaves earlier commands registered.
  /// `unregister()` removes each command only while it's still the one
  /// registered under its id.
  ///
  /// - Throws: ``PDFError/Code/conflict`` for an id that's taken unless
  ///   `replace`, ``PDFError/Code/invalidInput`` for a definition whose
  ///   `hooks` don't match its `runner`, or a ``PDFError`` for a shortcut
  ///   that doesn't parse.
  public func register(_ definitions: [CommandDefinition], replace: Bool = false)
    async throws(PDFError) -> Registration
  {
    Registration(handle: try await bridged { try await handle.registerCommands(definitions: definitions, replace: replace) })
  }

  /// Replace the app's JSON state whole. Every command hook receives the
  /// current value in `CommandContext.appStateJson`. Invalid UTF-8 or JSON
  /// throws `invalid-input` without changing the previous state.
  /// The reserved `{"$undefined":true}` marker leaves state unchanged; `null` replaces it.
  public func setAppState(_ appState: Data) async throws(PDFError) {
    guard let json = String(bytes: appState, encoding: .utf8) else {
      throw PDFError(name: "EncodingError", code: .invalidInput, detail: "appState is not valid UTF-8")
    }
    try await bridged { try await handle.setAppStateJson(appStateJson: json) }
  }

  /// Whether a command with this id is registered. It's also `true` for any
  /// longer id under a family's prefix.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the viewer is destroyed.
  public func hasCommand(_ id: String) async throws(PDFError) -> Bool {
    try await bridged { try await handle.hasCommand(id: id) }
  }

  /// The registered definition, without its runner, or `nil` for an unknown
  /// id.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the viewer is destroyed.
  public func command(_ id: String) async throws(PDFError) -> CommandSummary? {
    try await bridged { try await handle.command(id: id) }
  }

  /// Every command's id for the active document: the defined ones in the
  /// order they were added, then each family's names that no defined
  /// command took.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the viewer is destroyed.
  public func commandIds() async throws(PDFError) -> [String] {
    try await bridged { try await handle.commandIds() }
  }

  /// The command as a button shows it now, or `nil` for an unknown id.
  /// Its hooks are asked at most once per store change by this call; a call with nothing
  /// changed returns what they last answered.
  ///
  /// - Parameters:
  ///   - id: The id to resolve, either a defined command's or a family
  ///     prefix followed by a name.
  ///   - document: The document the command's hooks see. `nil` uses the
  ///     active document.
  /// - Throws: ``PDFError/Code/instanceClosed`` when the viewer is destroyed.
  public func resolve(_ id: String, document: DocumentInfo? = nil) async throws(PDFError) -> ResolvedCommand? {
    try await bridged { try await handle.resolveCommand(id: id, documentId: document?.id) }
  }

  /// Every command, resolved, in the order they were registered.
  ///
  /// - Parameter document: The document the command's hooks see. `nil` uses
  ///   the active document.
  /// - Throws: ``PDFError/Code/instanceClosed`` when the viewer is destroyed.
  public func commands(document: DocumentInfo? = nil) async throws(PDFError) -> [ResolvedCommand] {
    try await bridged { try await handle.commands(documentId: document?.id) }
  }

  /// The visible commands whose label or id contains the query, for a
  /// command palette. The query is trimmed and compared lowercased.
  ///
  /// - Parameters:
  ///   - query: The text to look for.
  ///   - document: The document the command's hooks see. `nil` uses the
  ///     active document.
  /// - Throws: ``PDFError/Code/instanceClosed`` when the viewer is destroyed.
  public func search(_ query: String, document: DocumentInfo? = nil) async throws(PDFError) -> [ResolvedCommand] {
    try await bridged { try await handle.searchCommands(query: query, documentId: document?.id) }
  }

  /// Every shortcut with the command it runs.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the viewer is destroyed.
  public func shortcuts() async throws(PDFError) -> [CommandShortcutBinding] {
    try await bridged { try await handle.shortcuts() }
  }

  /// `args` is JSON, handed back to the command's `run` and to the
  /// `executed` event. Throws `invalid-input` when it isn't valid UTF-8
  /// JSON. Cancelling the task doesn't cancel the command.
  public func execute(_ id: String, document: DocumentInfo? = nil, args: Data? = nil)
    async throws(PDFError) -> CommandExecuteResult
  {
    // `String(decoding:)` would replace bad bytes with U+FFFD and pass
    // whatever JSON that leaves; `String(bytes:encoding:)` refuses them.
    var json: String?
    if let args {
      guard let text = String(bytes: args, encoding: .utf8) else {
        throw PDFError(name: "EncodingError", code: .invalidInput, detail: "args are not valid UTF-8")
      }
      json = text
    }
    return try await bridged { try await handle.execute(id: id, documentId: document?.id, argsJson: json) }
  }

  /// Whether the command exists and is enabled and visible, as its hooks
  /// answer now.
  ///
  /// - Parameters:
  ///   - id: The id to check, either a defined command's or a family
  ///     prefix followed by a name.
  ///   - document: The document the command's hooks see. `nil` uses the
  ///     active document.
  /// - Throws: ``PDFError/Code/instanceClosed`` when the viewer is destroyed.
  public func canExecute(_ id: String, document: DocumentInfo? = nil) async throws(PDFError) -> Bool {
    try await bridged { try await handle.canExecute(id: id, documentId: document?.id) }
  }

  /// The categories turned off.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the viewer is destroyed.
  public func disabledCategories() async throws(PDFError) -> [String] {
    try await bridged { try await handle.disabledCategories() }
  }

  /// The commands turned off one by one, by id. Commands off through a
  /// category aren't listed.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the viewer is destroyed.
  public func disabledCommands() async throws(PDFError) -> [String] {
    try await bridged { try await handle.disabledCommands() }
  }

  /// Whether the command is turned off, by its id or through one of its
  /// categories. An id no command has is off when the list names it.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the viewer is destroyed.
  public func isCommandDisabled(_ id: String) async throws(PDFError) -> Bool {
    try await bridged { try await handle.isCommandDisabled(id: id) }
  }

  /// Turns a command off by id, hiding it everywhere.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the viewer is destroyed.
  public func disableCommand(_ id: String) async throws(PDFError) {
    try await bridged { try await handle.disableCommand(id: id) }
  }

  /// Takes a command off the disabled list. It stays off while one of its
  /// categories is.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the viewer is destroyed.
  public func enableCommand(_ id: String) async throws(PDFError) {
    try await bridged { try await handle.enableCommand(id: id) }
  }

  /// Replaces the list of commands turned off one by one.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the viewer is destroyed.
  public func setDisabledCommands(_ ids: [String]) async throws(PDFError) {
    try await bridged { try await handle.setDisabledCommands(ids: ids) }
  }

  /// Why a command permanently refuses; nil for unknown or temporarily disabled commands.
  public func refusal(_ id: String, document: DocumentInfo? = nil) async throws(PDFError) -> CommandRefusalInfo? {
    try await bridged { try await handle.refusal(id: id, documentId: document?.id) }
  }

  /// Whether the category is turned off, itself or through a category it's
  /// under: `annotations` turns off `annotations.highlight`.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the viewer is destroyed.
  public func isCategoryDisabled(_ category: String) async throws(PDFError) -> Bool {
    try await bridged { try await handle.isCategoryDisabled(category: category) }
  }

  /// Turns a category off, with every category under it, hiding its
  /// commands everywhere.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the viewer is destroyed.
  public func disableCategory(_ category: String) async throws(PDFError) {
    try await bridged { try await handle.disableCategory(category: category) }
  }

  /// Takes a category off the disabled list.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the viewer is destroyed.
  public func enableCategory(_ category: String) async throws(PDFError) {
    try await bridged { try await handle.enableCategory(category: category) }
  }

  /// Replaces the list of categories turned off.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the viewer is destroyed.
  public func setDisabledCategories(_ categories: [String]) async throws(PDFError) {
    try await bridged { try await handle.setDisabledCategories(categories: categories) }
  }

  /// The command whose shortcut the stroke matches, for the active
  /// document: one that may run wins; a refused one counts only while it
  /// would show, and comes with its refusal. `inTextField` is whether focus
  /// is in a text field.
  public func matchStroke(_ stroke: CommandKeyStroke, isMac: Bool, inTextField: Bool = false)
    async throws(PDFError) -> CommandShortcutMatch?
  {
    try await bridged { try await handle.matchStroke(stroke: stroke, isMac: isMac, inTextField: inTextField) }
  }

  /// The menu a command opens, for nesting menus, or `nil` for an unknown id.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the viewer is destroyed.
  public func menuTarget(_ id: String) async throws(PDFError) -> CommandMenuTarget? {
    try await bridged { try await handle.menuTarget(id: id) }
  }

  /// Finishes when the viewer is destroyed. Each read is a new subscription.
  public var events: AsyncStream<CommandsEvent> {
    viewer.registry.stream { handle.subscribe(listener: $0) }
  }
}

extension EventRelay: CommandsEventListener where Event == CommandsEvent {
  func onEvent(event: CommandsEvent) {
    continuation.yield(event)
  }
}

extension StandardCommandCompletion {
  /// Fail the copy with `error`, keeping its code (see `HostFailure.init(_:)`).
  public func fail(_ error: any Error) {
    failWith(failure: HostFailure(error))
  }
}

extension PDFViewer {
  /// The workspace's command registry: one capability for every document.
  ///
  /// - Throws: ``PDFError/Code/unsupported`` when `ViewerConfig.commands`
  ///   isn't set, or ``PDFError/Code/instanceClosed`` when the viewer is
  ///   destroyed.
  public func commands() async throws(PDFError) -> CommandsCapability {
    let handle = try await bridged { try await host.commands() }
    return CommandsCapability(handle: handle, viewer: self)
  }

  /// The clipboard and file parts of the standard commands
  /// (`ViewerConfig.standardCommands`). Read when a command runs; with
  /// `nil`, a copy fails with `invalid-input`. `document:download` and
  /// `snapshot:save` then go to the ``ViewerFileSaver`` set with
  /// ``setPlatform(_:)``, and fail with `unsupported` when there's none either.
  ///
  /// With both set, those two commands save through this one, and
  /// ``saveDocument(_:mode:)`` through the ``ViewerFileSaver``. To send them all
  /// there, use ``setCommandsPlatform(_:savesFiles:)`` with `savesFiles: false`.
  public func setCommandsPlatform(_ platform: (any StandardCommandsPlatform)?) {
    setCommandsPlatform(platform, savesFiles: true)
  }

  /// ``setCommandsPlatform(_:)`` for a platform that may be there for the
  /// clipboard alone.
  ///
  /// - Parameters:
  ///   - platform: The commands platform, or `nil` to take it away.
  ///   - savesFiles: Whether its `saveFile(bytes:fileName:contentType:)` gets
  ///     the files of `document:download` and `snapshot:save`, ahead of a
  ///     ``ViewerFileSaver``. With `false` it's never called, and the
  ///     ``ViewerFileSaver`` set with ``setPlatform(_:)`` gets them.
  @_disfavoredOverload  // `viewer.setCommandsPlatform` without labels stays the method above.
  public func setCommandsPlatform(_ platform: (any StandardCommandsPlatform)?, savesFiles: Bool) {
    host.setCommandsPlatform(platform: platform, savesFiles: savesFiles)
  }
}
