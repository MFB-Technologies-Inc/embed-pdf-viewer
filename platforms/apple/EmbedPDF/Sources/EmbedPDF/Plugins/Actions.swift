public import EmbedPDFBindings

/// The actions plugin's live settings, shared by every document: the
/// rules per kind of action and origin (`policy`), which trigger families
/// run (`triggers`), when a document's opening actions run
/// (`openSequence`), and JavaScript.
public typealias ActionsSettings = EmbedPDFBindings.ActionsSettings
/// A partial ``ActionsSettings`` for
/// `ActionsCapability.updateSettings(_:)`. A `nil` member leaves that
/// setting as it is; policy rows merge origin by origin.
///
/// `policy`, `triggers` and the script identity apply to the next action.
/// `openSequence` applies to documents whose opening actions haven't run
/// yet, and `javascript.enabled` to documents opened after the change.
public typealias ActionsSettingsPatch = EmbedPDFBindings.ActionsSettingsPatch
/// The JavaScript settings: whether the document's scripts run
/// (`enabled`), and who scripts think the user is on top of the
/// document's user (`identity`, `nil` for the document's user alone).
public typealias ActionsJavaScriptSettings = EmbedPDFBindings.ActionsJavaScriptSettings
/// A change to the JavaScript settings. `enabled` reaches documents
/// opened after it, since a document's script realm starts when it opens.
/// `identity` replaces the identity whole, and `clearIdentity` goes back to
/// the document's user.
public typealias ActionsJavaScriptSettingsPatch = EmbedPDFBindings.ActionsJavaScriptSettingsPatch
/// The script identity as the settings read it back: the fields you gave
/// (`.value(identity:)`), or `.registeredProvider` for an identity a
/// function supplies. Reading the settings never calls that function.
public typealias ActionsScriptIdentitySetting = EmbedPDFBindings.ActionsScriptIdentitySetting
/// Who scripts think the user is (`identity.name` and its siblings in
/// PDF JavaScript's `identity`): name, login name, corporation and email. A `nil`
/// field keeps what the document's user says.
public typealias ActionsScriptIdentity = EmbedPDFBindings.ActionsScriptIdentity
/// Which document, page and annotation triggers run. Explicit activation
/// bypasses these settings. Pointer release uses the annotation setting.
public typealias ActionTriggers = EmbedPDFBindings.ActionTriggers
import Foundation

/// Installs the actions plugin: `ViewerConfig(actions: ActionsConfig())`.
///
/// Every member is optional: row-wise changes to the default policy, the
/// trigger gates (all on by default), when the opening actions run
/// (`.auto` by default), JavaScript (`nil` leaves scripting off), and the
/// local time zone's offset from UTC in minutes, for script dates (`nil` is
/// zero). Use `ActionsConfig.forCurrentTimeZone(policy:triggers:openSequence:javascript:)`
/// to fill in the offset.
public typealias ActionsConfig = EmbedPDFBindings.ActionsConfig
/// Turns PDF JavaScript on: `ActionsJavaScriptConfig(enabled: true,
/// engine: JavaScriptCoreEngineFactory())`.
///
/// `budget` limits each script run, and `maxScriptNodesPerDispatch` caps
/// how many JavaScript actions one dispatch runs (`nil` is 16).
///
/// > Important: There's no default engine. With `enabled` and no `engine`,
/// > the document gets a realm, but every script run fails.
public typealias ActionsJavaScriptConfig = EmbedPDFBindings.ActionsJavaScriptConfig
/// The limits of one script run: time in milliseconds, memory and stack in
/// bytes, the number of effects, and the output size in bytes.
///
/// > Note: ``JavaScriptCoreEngineFactory`` enforces only
/// > `maxExecutionMs`. Its memory and stack limits are JavaScriptCore's
/// > own.
public typealias ActionsScriptBudget = EmbedPDFBindings.ActionsScriptBudget
/// The rules, one ``ActionPolicyRow`` per kind of action: go to a page,
/// viewer actions (`named`), show or hide a field, reset a form,
/// JavaScript, open a website (`uri`), print, submit a form, and show a
/// script's message (`alert`).
///
/// > Note: Handlers of yours aren't always bound by a row. An
/// > ``ActionUiHandler`` gets every alert and page change a script asks for, and
/// > every print. The `alert` row decides for the ``ViewerAlertPresenter``, and
/// > the `goto` row for the stage.
public typealias ActionPolicy = EmbedPDFBindings.ActionPolicy
/// One kind of action's rule for each way it can start: a click by the
/// user, the pointer moving over something (`hover`), or the document
/// opening or closing (`lifecycle`).
public typealias ActionPolicyRow = EmbedPDFBindings.ActionPolicyRow
/// Row-wise changes to the policy. A `nil` row is left alone, and a row
/// changes only the origins it names.
public typealias ActionPolicyPatch = EmbedPDFBindings.ActionPolicyPatch
/// The origins one ``ActionPolicyPatch`` row changes; a `nil` origin keeps
/// its rule.
public typealias PartialActionPolicyRow = EmbedPDFBindings.PartialActionPolicyRow
/// What the policy does with an action: run it (`.allow`, and `.adapter`,
/// which does the same), don't run it and report it in the events (`.report`),
/// or don't run it (`.block`). An address, a print and a submit run by going to
/// your app.
public typealias ActionPolicyDecision = EmbedPDFBindings.ActionPolicyDecision
/// A change to the trigger gates: only the families you name change.
public typealias TriggerGates = EmbedPDFBindings.TriggerGates
/// When a document's opening actions run: `.auto` waits for the first
/// sign that someone is looking, which is the stage showing a page, a UI
/// handler installed or a first user dispatch, whichever comes first;
/// `.headless` runs them as the document opens, for an app without a
/// stage; `.off` never runs them.
///
/// The page your app or the user chose by then stays, and so does a place you
/// restored: the opening's own page change does nothing then.
public typealias OpenSequence = EmbedPDFBindings.OpenSequence
/// An action tree as the engine read it from the PDF: `{root, incomplete,
/// warnings}` as JSON. It's passed back exactly as read, never reshaped.
///
/// `rootType()` is the root node's type (`goto`, `uri`, `javascript` and
/// so on), and `isIncomplete()` says part of the tree couldn't be read.
public typealias PdfActionTree = EmbedPDFBindings.PdfActionTree
/// One node of an action tree, as an ``ActionExecutor`` receives it: its
/// engine JSON, and its type in `nodeType()`.
public typealias PdfActionNode = EmbedPDFBindings.PdfActionNode
/// An annotation ref or a form field ref, or an outline item's ref, as the
/// engine wrote it, as JSON.
public typealias PdfObjectRef = EmbedPDFBindings.PdfObjectRef
/// Why actions run, the axis the policy is keyed on: a click by the user
/// (`.user`), the pointer moving over something (`.hover`), or the
/// document or a page opening or closing (`.lifecycle`).
public typealias ActionOrigin = EmbedPDFBindings.ActionOrigin
/// What started a dispatch: a widget, a link, an outline item, another
/// annotation, a page, the document's opening, or your code (`.api`).
/// It's provenance only: the policy never reads it.
public typealias ActionSource = EmbedPDFBindings.ActionSource
/// The context actions run in: why (`origin`), what started them
/// (`source`), and which event it was.
public typealias ActionContext = EmbedPDFBindings.ActionContext
/// What `ActionsCapability.executeNamed(_:context:)` overrides in its
/// default context, a click from your code: `origin` `.user`, `source`
/// `.api`, `event` `.activate`. A `nil` member keeps the default.
public typealias PartialActionContext = EmbedPDFBindings.PartialActionContext
/// Which event fired: a click (`.activate`), an annotation's pointer or
/// focus event, a page event, or a document event.
public typealias ActionTriggerEvent = EmbedPDFBindings.ActionTriggerEvent
/// Something that happened, for `ActionsCapability.dispatch(_:)` to find
/// and run the actions behind: a click on an annotation, an annotation's
/// pointer or focus event, a page event, or a document event.
///
/// The dispatcher finds the trees and works out the origin itself. A
/// `source` you pass is a hint and can't change the origin.
public typealias ActionTrigger = EmbedPDFBindings.ActionTrigger
/// Where an action tree lives, for `ActionsCapability.actionTree(for:)`:
/// an annotation (its click tree unless you name an event), a form field's
/// keystroke, format, validate or calculate script, a page (`open` unless
/// you name an event), the document (`open` unless you name an event), or
/// an outline item.
public typealias ActionTreeSource = EmbedPDFBindings.ActionTreeSource
/// Which of an annotation's trees to read: its click tree (`/A`,
/// `.activate`), or one of its `/AA` events.
public typealias ActionAnnotationTreeEvent = EmbedPDFBindings.ActionAnnotationTreeEvent
/// A document event: `open`, and the catalog's will- and did- save and
/// print events, and will-close.
public typealias DocumentTriggerEvent = EmbedPDFBindings.DocumentTriggerEvent
/// An annotation's six `/AA` pointer and focus events: the pointer
/// entering and leaving, a press going down and coming up, and focus and
/// blur.
public typealias PdfAnnotationEventKind = EmbedPDFBindings.PdfAnnotationEventKind
/// A page event: the page opening or closing, or coming into view or
/// leaving it.
public typealias PageEventKind = EmbedPDFBindings.PageEventKind
/// A form field's four `/AA` scripts: keystroke, format, validate and
/// calculate.
public typealias PdfFieldEventKind = EmbedPDFBindings.PdfFieldEventKind
/// What happened to one node of a tree: it ran (`.executed`), the policy
/// stopped it (`.blocked`), no executor runs its type (`.noExecutor`), it
/// was recognized and deliberately not acted on (`.inert`), it failed, or
/// an earlier failure in the same tree skipped it (`.skipped`).
public typealias ActionNodeStatus = EmbedPDFBindings.ActionNodeStatus
/// One node's outcome: where it sits in the tree (`path`, child indexes
/// from the root, so `[]` is the root and `[0]` its first `/Next`), its
/// type, its status, and a sentence of detail.
public typealias ActionNodeResult = EmbedPDFBindings.ActionNodeResult
/// How a tree or a trigger went as a whole: a node ran and none failed or
/// was skipped (`.executed`), a node failed or was skipped (`.partial`),
/// no node ran, failed or was skipped (`.inert`), the whole tree was
/// refused, such as an incomplete one (`.refused`), or it was cancelled
/// before its next node (`.cancelled`).
public typealias ActionResultStatus = EmbedPDFBindings.ActionResultStatus
/// What running one tree did: its status, each node's outcome, and the
/// diagnostics it reported.
///
/// > Note: Document changes aren't rolled back. `.partial` says an
/// > earlier write stayed when a later node failed.
public typealias ActionDispatchResult = EmbedPDFBindings.ActionDispatchResult
/// One tree a trigger ran: what started it, the tree, and its result.
public typealias ActionStepResult = EmbedPDFBindings.ActionStepResult
/// What `ActionsCapability.dispatch(_:)` resolves: the overall status,
/// each tree it ran, and the diagnostics. A failed step never skips the
/// steps after it.
public typealias ActionTriggerResult = EmbedPDFBindings.ActionTriggerResult
/// A problem a run reported instead of throwing: a code you can match on,
/// and a message for people.
public typealias ActionDiagnostic = EmbedPDFBindings.ActionDiagnostic
/// What an ``ActionDiagnostic`` is about, such as an incomplete tree, an
/// action the policy blocked, no executor or no UI handler for an action,
/// a target that couldn't be resolved, a trigger family turned off, or a
/// submit with nowhere to go.
public typealias ActionDiagnosticCode = EmbedPDFBindings.ActionDiagnosticCode
/// The document's opening actions ran, once per document, with what the
/// trigger resolved.
public typealias OpenSequenceCompleted = EmbedPDFBindings.OpenSequenceCompleted
/// A script was stopped from doing something, such as reaching the
/// network, or used something the viewer doesn't support: a code and a
/// message.
public typealias ScriptDiagnostic = EmbedPDFBindings.ScriptDiagnostic
/// Why a ``ScriptDiagnostic`` was reported: a network call blocked, an
/// unsupported API, a field value refused, a script error, or a UI effect
/// suppressed, such as a page change after the user chose a page.
public typealias ScriptDiagnosticCode = EmbedPDFBindings.ScriptDiagnosticCode
/// A script that failed: the kind of failure, its message, and its stack
/// when the engine gave one.
public typealias ScriptExecutionError = EmbedPDFBindings.ScriptExecutionError
/// How a script failed: it threw (`.exception`), it ran past its budget
/// (`.budget`), or the script engine itself failed or answered with
/// something that couldn't be read (`.invalidOutput`).
public typealias ScriptErrorKind = EmbedPDFBindings.ScriptErrorKind
/// Something the actions plugin reports, from `ActionsCapability.events`:
/// a tree ran (`.executed`, whatever started it), an action was blocked,
/// reported or couldn't run (`.diagnosticReported`), a script was stopped
/// or used something unsupported (`.scriptDiagnosticReported`), a script
/// threw (`.scriptFailed`), or the opening actions ran
/// (`.openSequenceCompleted`).
public typealias ActionsEvent = EmbedPDFBindings.ActionsEvent
/// Runs one type of action node in place of the built-in one, registered
/// with `ActionsCapability.registerExecutor(for:_:)`. It gets the node and
/// its context, never the tree or the capability.
///
/// > Important: `execute` is called on the viewer's kernel thread. Return
/// > at once and answer through the completion, from any thread, once the
/// > work is done. Never wait on the kernel thread.
public typealias ActionExecutor = EmbedPDFBindings.ActionExecutor
/// The answer to one ``ActionExecutor`` call: `executed()`, `inert(reason:)`
/// for a node recognized and deliberately not acted on, or
/// `failed(error:)`. The first answer wins.
public typealias ActionExecutorCompletion = EmbedPDFBindings.ActionExecutorCompletion
/// The UI a document's actions reach: opening a website or an email
/// address, printing, a script's alert, and a script's page change.
/// Install one with `ActionsCapability.setUIHandler(_:support:)`. For
/// addresses and alerts alone you don't need one: a ``ViewerURIOpener`` and a
/// ``ViewerAlertPresenter`` serve every document of the viewer.
///
/// `print` gets each print a script asks for, whatever the policy's `print` row
/// says, also one nobody asked for. A person asked for it when `context.origin`
/// and `context.phase` are both `.user`. No context means the document's own
/// Print action, which the `print` row already let through: print it. An
/// `alert` too has a person behind it only when both are `.user`.
///
/// Each member is called on the viewer's kernel thread and must return at
/// once: arrange the UI on the main actor and return. A throw goes into the
/// dispatch that asked, as that action's failure.
///
/// > Important: `openUri` gets a whole address that passed the scheme
/// > allowlist (http, https, mailto, tel), `https://www.example.com` where the
/// > PDF says `www.example.com`. The document supplied the address. Treat it
/// > as untrusted. Show the destination and ask the user before opening it.
public typealias ActionUiHandler = EmbedPDFBindings.ActionUiHandler
/// Which optional members your ``ActionUiHandler`` implements: `alert`,
/// `gotoPage` and `openUri`, all `true` by default. What a handler leaves out
/// goes to the one installed before it, and then the viewer's own way: a page
/// change to the stage, and an address or an alert to the platform set with
/// `PDFViewer.setPlatform(_:)`.
///
/// > Important: Say `openUri: false` in a handler that is there for something
/// > else, such as `print`. It would take every address otherwise, and your
/// > ``ViewerURIOpener`` would get none.
public typealias ActionUiSupport = EmbedPDFBindings.ActionUiSupport
/// The origin and script phase a UI request from a script carries.
public typealias ActionUiContext = EmbedPDFBindings.ActionUiContext
/// The options of an ``ActionUiHandler`` `openUri` call: whether the
/// link is an image map (`isMap`), and the action's origin.
public typealias ActionUriOptions = EmbedPDFBindings.ActionUriOptions
/// The options of a script's alert: its origin and phase, the
/// `app.alert` icon number, and its title.
public typealias ActionAlertOptions = EmbedPDFBindings.ActionAlertOptions
/// When a script asked for UI: while the document-level scripts ran as the
/// document's script realm started (`.boot`), or in the run that followed
/// (`.user`).
public typealias ScriptPhase = EmbedPDFBindings.ScriptPhase
/// Takes a form's submitted values after the stream receives them, if
/// anyone listens. Set it with `ActionsCapability.setSubmitHandler(_:)`.
/// The viewer never sends the values anywhere itself.
///
/// `submit` is called on the viewer's kernel thread. Return to accept: the
/// network call is yours to start elsewhere, and its outcome yours to
/// report. Throw to fail the action.
public typealias ActionSubmitHandler = EmbedPDFBindings.ActionSubmitHandler
/// What a Submit action sends: the address the PDF names, the method, the
/// format and character set, the values by field name, and the origin and
/// event that started it.
public typealias ActionSubmitRequest = EmbedPDFBindings.ActionSubmitRequest
/// One submitted field: its full name and its value.
public typealias FormSubmissionEntry = EmbedPDFBindings.FormSubmissionEntry
/// A submitted value: text, a list of a multi-select field's choices, or
/// the field's name alone (`.nameOnly`).
public typealias FormSubmissionValue = EmbedPDFBindings.FormSubmissionValue
/// A document verb `ActionsCapability.runDocumentVerb(_:operation:)` wraps
/// in the document's will- and did- actions: `.save` or `.print`.
public typealias DocumentVerb = EmbedPDFBindings.DocumentVerb

extension PdfActionTree {
  /// A tree in the engine's shape: `{root, incomplete, warningFlags, warnings}`.
  public static func decode(json: String) throws(PDFError) -> PdfActionTree {
    do {
      return try PdfActionTree.fromJson(json: json)
    } catch {
      throw PDFError(error)
    }
  }
}

extension ActionsConfig {
  /// The config with `utcOffsetMinutes` set from the current time zone. The
  /// offset is fixed for the viewer's lifetime.
  public static func forCurrentTimeZone(
    policy: ActionPolicyPatch? = nil,
    triggers: TriggerGates? = nil,
    openSequence: OpenSequence? = nil,
    javascript: ActionsJavaScriptConfig? = nil
  ) -> ActionsConfig {
    ActionsConfig(
      policy: policy, triggers: triggers, openSequence: openSequence, javascript: javascript,
      utcOffsetMinutes: Int32(TimeZone.current.secondsFromGMT() / 60)
    )
  }
}

extension DocumentVerbCompletion {
  /// Fail the verb with `error`, keeping its code (see `HostFailure.init(_:)`).
  public func fail(_ error: any Error) {
    failWith(failure: HostFailure(error))
  }
}

final class ClosureDocumentVerb: DocumentVerbOperation, Sendable {
  let body: @Sendable () async throws -> Void

  init(_ body: @escaping @Sendable () async throws -> Void) {
    self.body = body
  }

  func run(completion: DocumentVerbCompletion) {
    let body = body
    Task {
      do {
        try await body()
        completion.finish()
      } catch {
        completion.fail(error)
      }
    }
  }
}

/// A document's PDF actions: policy, the dispatcher and its ports. Get one
/// with `PDFViewer.actions(for:)`; the viewer needs
/// `ViewerConfig(actions: ActionsConfig())`. It keeps the viewer alive.
/// After its document closes, every call throws `instance-closed`. No call
/// is cancellable: a dispatch is a transaction on the document's queue.
public struct ActionsCapability: Sendable {

  /// Current settings shared by every document using this plugin registration.
  public func settings() async throws(PDFError) -> ActionsSettings {
    try await bridged { try await handle.settings() }
  }

  /// Merge the supplied fields. Clear flags remove nullable values; omission preserves them.
  public func updateSettings(_ patch: ActionsSettingsPatch) async throws(PDFError) {
    try await bridged { try await handle.updateSettings(patch: patch) }
  }

  /// Restore the values supplied at registration, preserving registered host resources.
  public func resetSettings() async throws(PDFError) {
    try await bridged { try await handle.resetSettings() }
  }

  let handle: ActionsHandle
  let viewer: PDFViewer

  /// The rules per kind of action and origin, the `policy` setting shared
  /// by every document.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func policy() async throws(PDFError) -> ActionPolicy {
    try await bridged { try await handle.policy() }
  }

  /// Changes the rules row by row, for every open document. The next
  /// action is judged by the new rules.
  ///
  /// Allow lifecycle scripts after the user trusts the document.
  ///
  /// @Snippet(path: "EmbedPDF/Snippets/Reference/ViewerExamples", slice: "actionPolicy")
  ///
  /// - Parameter patch: The rows to change. A row changes only the origins
  ///   it names.
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func updatePolicy(_ patch: ActionPolicyPatch) async throws(PDFError) {
    try await bridged { try await handle.updatePolicy(patch: patch) }
  }

  /// Whether this document has a script realm: JavaScript was on when the
  /// document opened.
  ///
  /// It answers for the document as it opened, so turning JavaScript on
  /// later doesn't change it. With no engine configured, the realm exists
  /// but every script run fails.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func isScriptingEnabled() async throws(PDFError) -> Bool {
    try await bridged { try await handle.isScriptingEnabled() }
  }

  /// Runs an action tree you already have, such as one from
  /// `actionTree(for:)`, under the rules, as one transaction on the
  /// document's queue.
  ///
  /// A node that fails, or that the rules stop, is reported in the result,
  /// not thrown. A `.user` origin counts as the first sign of a person, so
  /// it can start an `.auto` open sequence first.
  ///
  /// - Parameters:
  ///   - tree: The tree to run.
  ///   - context: Why it runs, what started it, and which event it was.
  ///     The origin picks the policy column.
  /// - Returns: The overall status, each node's outcome, and the
  ///   diagnostics.
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func execute(_ tree: PdfActionTree, context: ActionContext) async throws(PDFError) -> ActionDispatchResult {
    try await bridged { try await handle.execute(tree: tree, context: context) }
  }

  /// Whether the rules would run this tree's root node now: the tree is
  /// complete, and the policy for the root's type and the context's origin
  /// is `.allow` or `.adapter`.
  ///
  /// It looks at the root only: a node further down can still be blocked.
  ///
  /// - Parameters:
  ///   - tree: The tree to ask about.
  ///   - context: The context it would run in.
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func canExecute(_ tree: PdfActionTree, context: ActionContext) async throws(PDFError) -> Bool {
    try await bridged { try await handle.canExecute(tree: tree, context: context) }
  }

  /// Runs a viewer action by its name, such as `NextPage`, `PrevPage`,
  /// `FirstPage`, `LastPage` or `Print`, as a click from your code. It
  /// follows the same rules as a click.
  ///
  /// Move to the next page with a named action.
  ///
  /// @Snippet(path: "EmbedPDF/Snippets/Reference/ViewerExamples", slice: "nextPage")
  ///
  /// - Parameters:
  ///   - name: The Named action's name.
  ///   - context: What to change in the default context, a click from
  ///     your code. `nil` keeps it.
  /// - Returns: The status, the node's outcome and the diagnostics. A name
  ///   the viewer doesn't run is reported there, not thrown.
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func executeNamed(_ name: String, context: PartialActionContext? = nil)
    async throws(PDFError) -> ActionDispatchResult
  {
    try await bridged { try await handle.executeNamed(name: name, context: context) }
  }

  /// Reads the action tree behind a link or button, a form field, a page,
  /// the document or an outline item, without running it.
  ///
  /// It's the raw tree from the PDF: rules that apply only when an action
  /// runs, such as a click tree hiding the mouse-up one, aren't applied.
  ///
  /// - Parameter source: Where the tree lives, and which event's tree.
  /// - Returns: The tree, or `nil` when the source has none for that event.
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is
  ///   closed, or the engine's error when the annotation, the form, the
  ///   outline or the document's actions can't be read.
  public func actionTree(for source: ActionTreeSource) async throws(PDFError) -> PdfActionTree? {
    try await bridged { try await handle.actionTree(source: source) }
  }

  /// Whether the rules would run this viewer action from `context`.
  /// `Print` also needs the `doc.print` permission.
  ///
  /// - Parameters:
  ///   - name: The Named action's name, such as `NextPage`.
  ///   - context: What to change in the default context, a click from
  ///     your code.
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func canExecuteNamed(_ name: String, context: PartialActionContext? = nil) async throws(PDFError) -> Bool {
    try await bridged { try await handle.canExecuteNamed(name: name, context: context) }
  }

  /// Reports that something happened, such as a click on a link or a page
  /// opening, and runs the actions behind it. The viewer does this for its
  /// own clicks and pages; call it for events your own views see.
  ///
  /// Dispatches run in the order you call them. A trigger whose trees
  /// can't be read comes back `.refused` with a `triggerFailed`
  /// diagnostic, and a failed step never skips the steps after it.
  ///
  /// - Parameter trigger: What happened, and where.
  /// - Returns: The overall status and each tree it ran.
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is
  ///   closed. Problems with the actions come back in the result.
  public func dispatch(_ trigger: ActionTrigger) async throws(PDFError) -> ActionTriggerResult {
    try await bridged { try await handle.dispatch(trigger: trigger) }
  }

  /// Whether the trigger's family, document, page or annotation, is on in
  /// the `triggers` setting. It doesn't look at the trees or the policy.
  ///
  /// - Parameter trigger: The trigger to ask about.
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func canDispatch(_ trigger: ActionTrigger) async throws(PDFError) -> Bool {
    try await bridged { try await handle.canDispatch(trigger: trigger) }
  }

  /// Runs the document's will-close trees. Call before `PDFViewer.close`.
  public func prepareClose() async throws(PDFError) -> ActionTriggerResult {
    try await bridged { try await handle.prepareClose() }
  }

  /// Last wins per node type.
  public func registerExecutor(for actionType: String, _ executor: any ActionExecutor)
    async throws(PDFError) -> Registration
  {
    Registration(handle: try await bridged { try await handle.registerExecutor(actionType: actionType, executor: executor) })
  }

  /// Installs a UI handler for this document, on top of the ones before it.
  ///
  /// Handlers stack: each request goes to the newest one that takes it, so
  /// unregister the one you replace. Installing one starts an `.auto` open
  /// sequence that hasn't run yet.
  ///
  /// - Parameters:
  ///   - handler: The handler, called on the kernel thread. `nil` takes out
  ///     every handler and also turns the viewer's own way off, until you
  ///     unregister what this call returns. The viewer can still queue addresses and alerts for a
  ///     platform set with ``PDFViewer/setPlatform(_:)``.
  ///   - support: Which of its members the handler implements.
  /// - Returns: A registration that takes this handler out.
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func setUIHandler(_ handler: (any ActionUiHandler)?, support: ActionUiSupport = ActionUiSupport())
    async throws(PDFError) -> Registration
  {
    Registration(handle: try await bridged { try await handle.setUiAdapter(handler: handler, support: support) })
  }

  /// Sets where a form's Submit action hands its values, with the address
  /// the PDF names, in place of the handler before. The viewer never sends
  /// them anywhere itself.
  ///
  /// - Parameter handler: The handler, called on the kernel thread; see
  ///   ``ActionSubmitHandler``. `nil` removes the one installed.
  /// - Returns: A registration that removes this handler, while it's still
  ///   the one installed.
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func setSubmitHandler(_ handler: (any ActionSubmitHandler)?) async throws(PDFError) -> Registration {
    Registration(handle: try await bridged { try await handle.setSubmitHandler(handler: handler) })
  }

  /// The document's will- trees, then `operation`, then its did- trees.
  /// For work of your own: `PDFViewer.save(_:mode:)` already does this
  /// itself.
  ///
  /// > Warning: Don't call `save` in `operation`: each waits for the other,
  /// > and neither returns.
  public func runDocumentVerb(_ verb: DocumentVerb, operation: @escaping @Sendable () async throws -> Void)
    async throws(PDFError)
  {
    try await bridged { try await handle.runDocumentVerb(verb: verb, operation: ClosureDocumentVerb(operation)) }
  }

  /// Finishes when the document closes (at once if it already has) or the
  /// viewer is destroyed. Each read is a new subscription.
  public var events: AsyncStream<ActionsEvent> {
    viewer.registry.stream { handle.subscribe(listener: $0) }
  }
}

extension EventRelay: ActionsEventListener where Event == ActionsEvent {
  func onEvent(event: ActionsEvent) {
    continuation.yield(event)
  }

  func onEnd() {
    continuation.finish()
  }
}

extension PDFViewer {
  /// The actions capability for an open document.
  ///
  /// - Parameter document: A document this viewer opened.
  /// - Returns: A capability bound to `document`. It keeps the viewer
  ///   alive.
  /// - Throws: ``PDFError/Code/unsupported`` when the viewer was configured
  ///   without the actions plugin, ``PDFError/Code/notFound`` for a
  ///   document the viewer doesn't hold, ``PDFError/Code/notReady`` when
  ///   it hasn't finished opening, or ``PDFError/Code/instanceClosed``
  ///   after the viewer shuts down.
  public func actions(for document: DocumentInfo) async throws(PDFError) -> ActionsCapability {
    let handle = try await bridged { try await host.actions(documentId: document.id) }
    return ActionsCapability(handle: handle, viewer: self)
  }
}
