package com.embedpdf

import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.launch
import uniffi.epdf_plugin_actions.ActionsEventListener
import uniffi.epdf_plugin_actions.ActionsHandle
import uniffi.epdf_plugin_actions.DocumentVerbCompletion
import uniffi.epdf_plugin_actions.DocumentVerbOperation
import java.util.TimeZone
import kotlin.coroutines.CoroutineContext
import kotlin.coroutines.cancellation.CancellationException

/**
 * The actions plugin's live settings, shared by every document: the rules per kind of action and
 * origin (`policy`), which trigger families run (`triggers`), when a document's opening actions run
 * (`openSequence`), and JavaScript.
 */
public typealias ActionsSettings = uniffi.epdf_plugin_actions.ActionsSettings
/**
 * A partial [ActionsSettings] for [ActionsCapability.updateSettings]. A `null` member leaves that
 * setting as it is; policy rows merge origin by origin.
 *
 * `policy`, `triggers` and the script identity apply to the next action. `openSequence` applies to
 * documents whose opening actions haven't run yet, and `javascript.enabled` to documents opened
 * after the change.
 */
public typealias ActionsSettingsPatch = uniffi.epdf_plugin_actions.ActionsSettingsPatch
/**
 * The JavaScript settings: whether the document's scripts run (`enabled`), and who scripts think
 * the user is on top of the document's user (`identity`, `null` for the document's user alone).
 */
public typealias ActionsJavaScriptSettings = uniffi.epdf_plugin_actions.ActionsJavaScriptSettings
/**
 * A change to the JavaScript settings. `enabled` reaches documents opened after it, since a
 * document's script realm starts when it opens. `identity` changes the fields it names and
 * keeps the others as they were set. `clearIdentity` goes back to the document's user.
 */
public typealias ActionsJavaScriptSettingsPatch = uniffi.epdf_plugin_actions.ActionsJavaScriptSettingsPatch
/**
 * The script identity as the settings read it back: the fields you gave
 * ([ActionsScriptIdentitySettingValue]), or [ActionsScriptIdentitySettingRegisteredProvider] for an
 * identity a function supplies. Reading the settings never calls that function.
 */
public typealias ActionsScriptIdentitySetting = uniffi.epdf_plugin_actions.ActionsScriptIdentitySetting
/**
 * An [ActionsScriptIdentitySetting] holding the identity you gave, in `identity`.
 */
public typealias ActionsScriptIdentitySettingValue = uniffi.epdf_plugin_actions.ActionsScriptIdentitySetting.Value
/**
 * An [ActionsScriptIdentitySetting] whose identity a registered function supplies when a script
 * asks; the settings don't read it back.
 */
public typealias ActionsScriptIdentitySettingRegisteredProvider =
    uniffi.epdf_plugin_actions.ActionsScriptIdentitySetting.RegisteredProvider
/**
 * Who scripts think the user is (`identity.name` and its siblings in PDF JavaScript's `identity`):
 * name, login name, corporation and email. In a change, a `null` field keeps
 * what was set before, or else what the document's user says.
 */
public typealias ActionsScriptIdentity = uniffi.epdf_plugin_actions.ActionsScriptIdentity
/**
 * Which trigger families run: the `document`'s actions, its `page`s', and `annotation`s'. A click
 * on a link or a button always runs, whatever these say.
 */
public typealias ActionTriggers = uniffi.epdf_plugin_actions.ActionTriggers

/**
 * Installs the actions plugin: `ViewerConfig(actions = ActionsConfig())`.
 *
 * Every member is optional: row-wise changes to the default policy, the trigger gates (all on by
 * default), when the opening actions run (`AUTO` by default), JavaScript (`null` leaves scripting
 * off), and the local time zone's offset from UTC in minutes, for script dates (`null` is zero).
 * Use `ActionsConfig.forCurrentTimeZone(...)` to fill in the offset.
 */
public typealias ActionsConfig = uniffi.epdf_plugin_actions.ActionsConfig
/**
 * Turns PDF JavaScript on: `ActionsJavaScriptConfig(enabled = true, engine =
 * JavaScriptSandboxEngineFactory(context))`, with the factory from the `embedpdf-javascript`
 * artifact.
 *
 * `budget` limits each script run, or for the time all the scripts of one form write together, and `maxScriptNodesPerDispatch` caps how many JavaScript actions
 * one dispatch runs (`null` is 16).
 *
 * There's no default engine. With `enabled` and no `engine`, the document gets a realm, but every
 * script run fails.
 */
public typealias ActionsJavaScriptConfig = uniffi.epdf_plugin_actions.ActionsJavaScriptConfig
/**
 * The limits of one script run: time in milliseconds, memory and stack in bytes, the number of
 * effects, and the output size in bytes. Left out, a run gets 50 ms, 16 MiB, 512 KiB, 256 effects
 * and 1 MiB. The scripts of one form write share the time.
 *
 * The plugin checks the output size itself, and the script runtime counts the effects.
 * `maxExecutionMs` is the time limit the plugin hands the [ScriptEngine], so it holds only as well
 * as the engine enforces it. `JavaScriptSandboxEngineFactory` enforces it by abandoning the realm,
 * and whether the runaway script stops depends on the sandbox. No engine this package ships
 * enforces the memory and stack limits; the sandbox's own limits apply.
 */
public typealias ActionsScriptBudget = uniffi.epdf_plugin_actions.ActionsScriptBudget
/**
 * The rules, one [ActionPolicyRow] per kind of action: go to a page, viewer actions (`named`), show
 * or hide a field, reset a form, JavaScript, open a website (`uri`), print, submit a form, and show a
 * script's message (`alert`).
 *
 * The rows for `print`, `goto` and `alert` decide about the document's own actions and about what
 * the viewer does itself. An [ActionUiHandler] that has the member gets every print, message and page
 * change a script asks for, and decides by the request's context.
 */
public typealias ActionPolicy = uniffi.epdf_plugin_actions.ActionPolicy
/**
 * One kind of action's rule for each way it can start: a click by the user, the pointer moving over
 * something (`hover`), or the document opening or closing (`lifecycle`).
 */
public typealias ActionPolicyRow = uniffi.epdf_plugin_actions.ActionPolicyRow
/**
 * Row-wise changes to the policy. A `null` row is left alone, and a row changes only the origins it
 * names.
 */
public typealias ActionPolicyPatch = uniffi.epdf_plugin_actions.ActionPolicyPatch
/**
 * The origins one [ActionPolicyPatch] row changes; a `null` origin keeps its rule.
 */
public typealias PartialActionPolicyRow = uniffi.epdf_plugin_actions.PartialActionPolicyRow
/**
 * What the policy does with an action. `ALLOW` runs it. `ADAPTER` uses the action's host path,
 * such as your UI handler for a URI or Print. For a form submission it uses your submit
 * handler, or the document's home when there's no handler and the home accepts submissions.
 * `REPORT` blocks the action and reports a diagnostic. `BLOCK` blocks it without a diagnostic.
 */
public typealias ActionPolicyDecision = uniffi.epdf_plugin_actions.ActionPolicyDecision
/**
 * A change to the trigger gates: only the families you name change.
 */
public typealias TriggerGates = uniffi.epdf_plugin_actions.TriggerGates
/**
 * When a document's opening actions run. `AUTO` waits until a `StageView` first shows a page, a UI
 * handler is set, or the user sets off an action (a scroll isn't one), whichever comes first. With a
 * stage that's usually as soon as the document shows.
 * If they're still waiting when a will-save, will-print or will-close event starts, they run
 * before that event. With [TriggerGates]' `document` off, the opening actions don't run at all. `HEADLESS` runs them as the document opens, for an app without a stage.
 * `OFF` skips them.
 */
public typealias OpenSequence = uniffi.epdf_plugin_actions.OpenSequence
/**
 * An action tree as the engine read it from the PDF: `{root, incomplete, warnings}` as JSON. It's
 * passed back exactly as read, never reshaped.
 *
 * `rootType()` is the root node's type (`goto`, `uri`, `javascript` and so on), and
 * `isIncomplete()` says part of the tree couldn't be read.
 */
public typealias PdfActionTree = uniffi.epdf_plugin_actions.PdfActionTree
/**
 * One node of an action tree, as an [ActionExecutor] receives it: its engine JSON, and its type in
 * `nodeType()`.
 */
public typealias PdfActionNode = uniffi.epdf_plugin_actions.PdfActionNode
/**
 * An annotation ref or a form field ref, or an outline item's ref, as the engine wrote it, as JSON.
 */
public typealias PdfObjectRef = uniffi.epdf_plugin_actions.PdfObjectRef
/**
 * Why actions run, the axis the policy is keyed on: a click by the user (`USER`), the pointer
 * moving over something (`HOVER`), or the document or a page opening or closing (`LIFECYCLE`).
 */
public typealias ActionOrigin = uniffi.epdf_plugin_actions.ActionOrigin
/**
 * What started a dispatch: a widget, a link, an outline item, another annotation, a page, the
 * document's opening, or your code ([ActionSourceApi]). It's provenance only: the policy never
 * reads it.
 */
public typealias ActionSource = uniffi.epdf_plugin_actions.ActionSource
/**
 * An [ActionSource]: a form field's widget, with the field, the widget annotation and its page.
 */
public typealias ActionSourceWidget = uniffi.epdf_plugin_actions.ActionSource.Widget
/**
 * An [ActionSource] for a link. Its annotation ref and page are each optional.
 */
public typealias ActionSourceLink = uniffi.epdf_plugin_actions.ActionSource.Link
/**
 * An [ActionSource]: an outline (bookmark) item the user followed, by its ref.
 */
public typealias ActionSourceOutline = uniffi.epdf_plugin_actions.ActionSource.Outline
/**
 * An [ActionSource]: one of an annotation's own events, with the annotation and its page.
 */
public typealias ActionSourceAnnotation = uniffi.epdf_plugin_actions.ActionSource.Annotation
/**
 * An [ActionSource]: a page's own open or close actions.
 */
public typealias ActionSourcePage = uniffi.epdf_plugin_actions.ActionSource.Page
/**
 * An [ActionSource]: the document's own actions, such as its opening actions.
 */
public typealias ActionSourceDocument = uniffi.epdf_plugin_actions.ActionSource.Document
/**
 * An [ActionSource]: your code, the default for [ActionsCapability.executeNamed].
 */
public typealias ActionSourceApi = uniffi.epdf_plugin_actions.ActionSource.Api
/**
 * The context actions run in: why (`origin`), what started them (`source`), and which event it was.
 */
public typealias ActionContext = uniffi.epdf_plugin_actions.ActionContext
/**
 * What [ActionsCapability.executeNamed] overrides in its default context, a click from your code:
 * `origin` `USER`, `source` [ActionSourceApi], `event` [ActionTriggerEventActivate]. A `null`
 * member keeps the default.
 */
public typealias PartialActionContext = uniffi.epdf_plugin_actions.PartialActionContext
/**
 * Which event fired: a click ([ActionTriggerEventActivate]), an annotation's pointer or focus
 * event, a page event, or a document event.
 */
public typealias ActionTriggerEvent = uniffi.epdf_plugin_actions.ActionTriggerEvent
/**
 * An [ActionTriggerEvent]: a click.
 */
public typealias ActionTriggerEventActivate = uniffi.epdf_plugin_actions.ActionTriggerEvent.Activate
/**
 * An [ActionTriggerEvent]: one of an annotation's pointer or focus events, in `event`.
 */
public typealias ActionTriggerEventAnnotation = uniffi.epdf_plugin_actions.ActionTriggerEvent.Annotation
/**
 * An [ActionTriggerEvent]: a page event, in `event`.
 */
public typealias ActionTriggerEventPage = uniffi.epdf_plugin_actions.ActionTriggerEvent.Page
/**
 * An [ActionTriggerEvent]: a document event, in `event`.
 */
public typealias ActionTriggerEventDocument = uniffi.epdf_plugin_actions.ActionTriggerEvent.Document
/**
 * Something that happened, for [ActionsCapability.dispatch] to find and run the actions behind: a
 * click on an annotation, an annotation's pointer or focus event, a page event, or a document
 * event.
 *
 * The dispatcher finds the trees and works out the origin itself. A `source` you pass is a hint and
 * can't change the origin.
 */
public typealias ActionTrigger = uniffi.epdf_plugin_actions.ActionTrigger
/**
 * An [ActionTrigger]: a click on an annotation on a page. It runs whatever the trigger gates say.
 */
public typealias ActionTriggerActivate = uniffi.epdf_plugin_actions.ActionTrigger.Activate
/**
 * An [ActionTrigger]: one of an annotation's pointer or focus events. It runs only while the
 * `annotation` gate is on.
 */
public typealias ActionTriggerAnnotation = uniffi.epdf_plugin_actions.ActionTrigger.Annotation
/**
 * An [ActionTrigger]: a page event. It runs only while the `page` gate is on.
 */
public typealias ActionTriggerPage = uniffi.epdf_plugin_actions.ActionTrigger.Page
/**
 * An [ActionTrigger]: a document event. It runs only while the `document` gate is on.
 */
public typealias ActionTriggerDocument = uniffi.epdf_plugin_actions.ActionTrigger.Document
/**
 * Where an action tree lives, for [ActionsCapability.actionTree]: an annotation (its click tree
 * unless you name an event), a form field's keystroke, format, validate or calculate script, a page
 * (`OPEN` unless you name an event), the document (`OPEN` unless you name an event), or an outline
 * item.
 */
public typealias ActionTreeSource = uniffi.epdf_plugin_actions.ActionTreeSource
/**
 * An [ActionTreeSource]: an annotation on a page; `event` `null` reads its click tree.
 */
public typealias ActionTreeSourceAnnotation = uniffi.epdf_plugin_actions.ActionTreeSource.Annotation
/**
 * An [ActionTreeSource]: one of a form field's four scripts, named by `event`.
 */
public typealias ActionTreeSourceField = uniffi.epdf_plugin_actions.ActionTreeSource.Field
/**
 * An [ActionTreeSource]: a page; `event` `null` reads its open tree.
 */
public typealias ActionTreeSourcePage = uniffi.epdf_plugin_actions.ActionTreeSource.Page
/**
 * An [ActionTreeSource]: the document; `event` `null` reads its open tree.
 */
public typealias ActionTreeSourceDocument = uniffi.epdf_plugin_actions.ActionTreeSource.Document
/**
 * An [ActionTreeSource]: an outline (bookmark) item.
 */
public typealias ActionTreeSourceOutline = uniffi.epdf_plugin_actions.ActionTreeSource.Outline
/**
 * Which of an annotation's trees to read: its click tree (`/A`,
 * [ActionAnnotationTreeEventActivate]), or one of its `/AA` events.
 */
public typealias ActionAnnotationTreeEvent = uniffi.epdf_plugin_actions.ActionAnnotationTreeEvent
/**
 * An [ActionAnnotationTreeEvent]: the annotation's click tree, `/A`.
 */
public typealias ActionAnnotationTreeEventActivate = uniffi.epdf_plugin_actions.ActionAnnotationTreeEvent.Activate
/**
 * An [ActionAnnotationTreeEvent]: the annotation's `/AA` tree for the event in `kind`.
 */
public typealias ActionAnnotationTreeEventEvent = uniffi.epdf_plugin_actions.ActionAnnotationTreeEvent.Event
/**
 * A document event: `OPEN`, and the catalog's will- and did- save and print events, and
 * `WILL_CLOSE`.
 */
public typealias DocumentTriggerEvent = uniffi.epdf_plugin_actions.DocumentTriggerEvent
/**
 * An annotation's six `/AA` pointer and focus events: the pointer entering and leaving, a press
 * going down and coming up, and focus and blur.
 */
public typealias PdfAnnotationEventKind = uniffi.epdf_plugin_actions.PdfAnnotationEventKind
/**
 * A page event: the page opening or closing, or coming into view or leaving it.
 */
public typealias PageEventKind = uniffi.epdf_plugin_actions.PageEventKind
/**
 * A form field's four `/AA` scripts: keystroke, format, validate and calculate.
 */
public typealias PdfFieldEventKind = uniffi.epdf_plugin_actions.PdfFieldEventKind
/**
 * What happened to one node of a tree: it ran (`EXECUTED`), the policy stopped it (`BLOCKED`), no
 * executor runs its type (`NO_EXECUTOR`), it was recognized and deliberately not acted on
 * (`INERT`), it failed, or an earlier failure in the same tree skipped it (`SKIPPED`).
 */
public typealias ActionNodeStatus = uniffi.epdf_plugin_actions.ActionNodeStatus
/**
 * One node's outcome: where it sits in the tree (`path`, child indexes from the root, so an empty
 * list is the root and `[0]` its first `/Next`), its type, its status, and a sentence of detail.
 */
public typealias ActionNodeResult = uniffi.epdf_plugin_actions.ActionNodeResult
/**
 * How a tree or trigger went as a whole.
 *
 * A tree is `EXECUTED` when a node ran and none failed or was skipped, `PARTIAL` when a node failed
 * or was skipped, and `INERT` when none ran, failed or was skipped. An incomplete tree is
 * `REFUSED`. A tree stopped by cancellation is `CANCELLED`.
 *
 * A trigger can be `PARTIAL` even when no node failed or was skipped, such as when one tree is
 * `EXECUTED` and another is `INERT`.
 */
public typealias ActionResultStatus = uniffi.epdf_plugin_actions.ActionResultStatus
/**
 * What running one tree did: its status, each node's outcome, and the diagnostics it reported.
 *
 * Earlier document changes remain if a later node fails.
 */
public typealias ActionDispatchResult = uniffi.epdf_plugin_actions.ActionDispatchResult
/**
 * One tree a trigger ran: what started it, the tree, and its result.
 */
public typealias ActionStepResult = uniffi.epdf_plugin_actions.ActionStepResult
/**
 * The overall status, tree results and diagnostics from [ActionsCapability.dispatch].
 */
public typealias ActionTriggerResult = uniffi.epdf_plugin_actions.ActionTriggerResult
/**
 * A problem reported during an action run. Use the stable `code` in your UI and `message` in logs.
 */
public typealias ActionDiagnostic = uniffi.epdf_plugin_actions.ActionDiagnostic
/**
 * What an [ActionDiagnostic] is about, such as an incomplete tree, an action the policy blocked, no
 * executor or no UI handler for an action, a target that couldn't be resolved, a trigger family
 * turned off, or a submit with nowhere to go.
 */
public typealias ActionDiagnosticCode = uniffi.epdf_plugin_actions.ActionDiagnosticCode
/**
 * The document's opening actions ran, once per document, with what the trigger resolved.
 */
public typealias OpenSequenceCompleted = uniffi.epdf_plugin_actions.OpenSequenceCompleted
/**
 * A script was stopped from doing something, such as reaching the network, or used something the
 * viewer doesn't support: a code and a message.
 */
public typealias ScriptDiagnostic = uniffi.epdf_plugin_actions.ScriptDiagnostic
/**
 * Why a [ScriptDiagnostic] was reported: a network call blocked, an unsupported API, a field value
 * refused, a script error, or a UI effect suppressed, such as a print the document doesn't allow.
 */
public typealias ScriptDiagnosticCode = uniffi.epdf_plugin_actions.ScriptDiagnosticCode
/**
 * A script that failed: the kind of failure, its message, and its stack when the engine gave one.
 */
public typealias ScriptExecutionError = uniffi.epdf_plugin_actions.ScriptExecutionError
/**
 * How a script failed: it threw (`EXCEPTION`), it ran past its budget (`BUDGET`), or the script
 * engine itself failed or answered with something that couldn't be read (`INVALID_OUTPUT`).
 */
public typealias ScriptErrorKind = uniffi.epdf_plugin_actions.ScriptErrorKind
/**
 * Something the actions plugin reports, from [ActionsCapability.observeEvents]: a tree ran
 * ([ActionsEventExecuted], whatever started it), an action was blocked, reported or couldn't run
 * ([ActionsEventDiagnosticReported]), a script was stopped or used something unsupported
 * ([ActionsEventScriptDiagnosticReported]), a script failed ([ActionsEventScriptFailed]), or the
 * opening actions ran ([ActionsEventOpenSequenceCompleted]).
 */
public typealias ActionsEvent = uniffi.epdf_plugin_actions.ActionsEvent
/**
 * An [ActionsEvent]: a tree ran, with the tree, its result and what started it.
 */
public typealias ActionsEventExecuted = uniffi.epdf_plugin_actions.ActionsEvent.Executed
/**
 * An [ActionsEvent]: an action was blocked, reported or couldn't run.
 */
public typealias ActionsEventDiagnosticReported = uniffi.epdf_plugin_actions.ActionsEvent.DiagnosticReported
/**
 * An [ActionsEvent]: a script was stopped from doing something, or used something unsupported.
 */
public typealias ActionsEventScriptDiagnosticReported = uniffi.epdf_plugin_actions.ActionsEvent.ScriptDiagnosticReported
/**
 * An [ActionsEvent]: a script failed.
 */
public typealias ActionsEventScriptFailed = uniffi.epdf_plugin_actions.ActionsEvent.ScriptFailed
/**
 * An [ActionsEvent]: the document's opening actions ran.
 */
public typealias ActionsEventOpenSequenceCompleted = uniffi.epdf_plugin_actions.ActionsEvent.OpenSequenceCompleted
/**
 * A tree that ran: the tree, its result, and what started it.
 */
public typealias ActionExecutedEvent = uniffi.epdf_plugin_actions.ActionExecutedEvent
/**
 * An action diagnostic as an event carries it: its code, the action's type when there is one, and
 * what started it.
 */
public typealias ActionDiagnosticReported = uniffi.epdf_plugin_actions.ActionDiagnosticReported
/**
 * A script that failed, as an event carries it: the error, and what started the script when it's
 * known.
 */
public typealias ScriptFailed = uniffi.epdf_plugin_actions.ScriptFailed

/**
 * Runs one node type. `execute` is called on the viewer's kernel thread:
 * answer through the completion, from any thread, without blocking on the
 * viewer. Catch everything in it: an exception that leaves `execute` stops the
 * viewer.
 */
public typealias ActionExecutor = uniffi.epdf_plugin_actions.ActionExecutor
/**
 * The answer to one [ActionExecutor] call: `executed()`, `inert(reason)` for a node recognized and
 * deliberately not acted on, or `failed(error)`. The first answer wins.
 */
public typealias ActionExecutorCompletion = uniffi.epdf_plugin_actions.ActionExecutorCompletion

/**
 * The host's UI for actions: open a URI, print, alert, go to a page. Called
 * on the viewer's kernel thread; an implementation that touches a `View`
 * posts to the main thread itself.
 *
 * It goes before your [ViewerPlatform] for a document's actions. To open links
 * and show messages alone, a [ViewerPlatform] is enough.
 *
 * `print` gets every print a script asks for, whatever the policy's `print` row
 * says. Print when `context` is `null`: that's the document's own Print action,
 * which the row already let through. With a context, check that its origin and
 * its phase are both `USER` before you print for a person.
 */
public typealias ActionUiHandler = uniffi.epdf_plugin_actions.ActionUiHandler
/**
 * Which members your [ActionUiHandler] implements: `alert`, `gotoPage` and `openUri`, all `true` by
 * default.
 *
 * What you leave out goes to a handler set earlier that has it, and then the viewer's own way: a
 * message to your [ViewerAlertPresenter], a page change to the stage, an address to your
 * [ViewerUriOpener]. Set `openUri` to `false` for a handler that is there to print, or it takes every
 * address of a document's actions.
 */
public typealias ActionUiSupport = uniffi.epdf_plugin_actions.ActionUiSupport
/**
 * The origin and script phase a UI request from a script carries.
 */
public typealias ActionUiContext = uniffi.epdf_plugin_actions.ActionUiContext
/**
 * The options of an [ActionUiHandler] `openUri` call: whether the link is an image map (`isMap`),
 * and the action's origin.
 */
public typealias ActionUriOptions = uniffi.epdf_plugin_actions.ActionUriOptions
/**
 * The options of a script's alert: its origin and phase, the `app.alert` icon number, and its
 * title.
 */
public typealias ActionAlertOptions = uniffi.epdf_plugin_actions.ActionAlertOptions
/**
 * When a script asked for UI: while the document-level scripts ran as the document's script realm
 * started (`BOOT`), or in the run that followed (`USER`).
 */
public typealias ScriptPhase = uniffi.epdf_plugin_actions.ScriptPhase

/** Sends a form submission. Called on the viewer's kernel thread. */
public typealias ActionSubmitHandler = uniffi.epdf_plugin_actions.ActionSubmitHandler
/**
 * What a Submit action sends: the address the PDF names, the method, the format and character set,
 * the values by field name, and the origin and event that started it.
 */
public typealias ActionSubmitRequest = uniffi.epdf_plugin_actions.ActionSubmitRequest
/**
 * One submitted field: its full name and its value.
 */
public typealias FormSubmissionEntry = uniffi.epdf_plugin_actions.FormSubmissionEntry
/**
 * A submitted value: text, a list of a multi-select field's choices, or the field's name alone
 * ([FormSubmissionValueNameOnly]).
 */
public typealias FormSubmissionValue = uniffi.epdf_plugin_actions.FormSubmissionValue
/**
 * A [FormSubmissionValue]: the field's text, in `value`.
 */
public typealias FormSubmissionValueText = uniffi.epdf_plugin_actions.FormSubmissionValue.Text
/**
 * A [FormSubmissionValue]: a multi-select field's chosen values, in `values`.
 */
public typealias FormSubmissionValueValues = uniffi.epdf_plugin_actions.FormSubmissionValue.Values
/**
 * A [FormSubmissionValue]: the field's name with no value.
 */
public typealias FormSubmissionValueNameOnly = uniffi.epdf_plugin_actions.FormSubmissionValue.NameOnly
/**
 * A document verb [ActionsCapability.runDocumentVerb] wraps in the document's will- and did-
 * actions: `SAVE` or `PRINT`.
 */
public typealias DocumentVerb = uniffi.epdf_plugin_actions.DocumentVerb

/**
 * Wraps a tree in the engine's JSON shape (`{root, incomplete, warnings}`).
 * Throws `invalid-input` for malformed JSON. Decoding checks JSON syntax only.
 */
public fun uniffi.epdf_plugin_actions.PdfActionTree.Companion.decode(json: String): PdfActionTree =
    try {
        PdfActionTree.fromJson(json)
    } catch (e: Exception) {
        throw PdfException.from(e)
    }

/**
 * The config with `utcOffsetMinutes` set from the default time zone's offset
 * now. The offset is fixed for the viewer's lifetime.
 */
public fun uniffi.epdf_plugin_actions.ActionsConfig.Companion.forCurrentTimeZone(
    policy: ActionPolicyPatch? = null,
    triggers: TriggerGates? = null,
    openSequence: OpenSequence? = null,
    javascript: ActionsJavaScriptConfig? = null,
): ActionsConfig = ActionsConfig(
    policy = policy,
    triggers = triggers,
    openSequence = openSequence,
    javascript = javascript,
    utcOffsetMinutes = TimeZone.getDefault().getOffset(System.currentTimeMillis()) / 60_000,
)

/** Fails the verb with [error], keeping its code (see [HostFailure]). */
public fun DocumentVerbCompletion.fail(error: Throwable) {
    failWith(HostFailure(error))
}

/**
 * Runs [body] in a coroutine of [context] each time the kernel asks, and
 * answers the kernel when it ends.
 */
private class CoroutineDocumentVerb(
    private val context: CoroutineContext,
    private val body: suspend () -> Unit,
) : DocumentVerbOperation {
    override fun run(completion: DocumentVerbCompletion) {
        CoroutineScope(context).launch {
            try {
                body()
                completion.finish()
            } catch (e: CancellationException) {
                completion.fail(e)
                throw e
            } catch (e: Throwable) {
                completion.fail(e)
            }
        }
    }
}

/**
 * A document's PDF actions: policy, the dispatcher and its ports. Get one
 * with [PdfViewer.actions]; the viewer needs `ViewerConfig(actions =
 * ActionsConfig())`. It keeps the viewer alive. Operations that need the document
 * fail with `instance-closed` after it closes. [observeEvents] completes. No call is
 * cancellable: a dispatch is a transaction on the document's queue.
 */
public class ActionsCapability internal constructor(
    private val handle: ActionsHandle,
    internal val viewer: PdfViewer,
) {
    /** Current settings shared by every document using this plugin registration. */
    public suspend fun settings(): ActionsSettings = viewer.call { handle.settings() }

    /** Merges the supplied fields. Clear flags remove nullable values; omission preserves them. */
    public suspend fun updateSettings(patch: ActionsSettingsPatch) {
        viewer.call { handle.updateSettings(patch) }
    }

    /** Restores the values supplied at registration, preserving registered host resources. */
    public suspend fun resetSettings() {
        viewer.call { handle.resetSettings() }
    }

    /**
     * The rules per kind of action and origin, the `policy` setting shared by every document.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun policy(): ActionPolicy = viewer.call { handle.policy() }

    /**
     * Changes the rules row by row, for every open document. The next action is judged by the new
     * rules.
     *
     * @param patch the rows to change. A row changes only the origins it names.
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun updatePolicy(patch: ActionPolicyPatch) {
        viewer.call { handle.updatePolicy(patch) }
    }

    /**
     * Whether the document opened with a script host. Running a script also
     * requires a script engine.
     */
    public suspend fun isScriptingEnabled(): Boolean = viewer.call { handle.isScriptingEnabled() }

    /**
     * Runs an action tree you already have, such as one from [actionTree], under the rules, as one
     * transaction on the document's queue.
     *
     * A node blocked by policy or reported as failed is recorded in the result. A `USER` origin
     * counts as the first sign of a person, so it can start an `AUTO` open sequence first.
     *
     * @param tree the tree to run.
     * @param context why it runs, what started it, and which event it was. The origin picks the
     *   policy column.
     * @return the overall status, each node's outcome, and the diagnostics.
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed, or [PdfException.Code.OPERATION_FAILED] when your UI handler's
     *   `openUri` or `print` callback fails.
     */
    public suspend fun execute(tree: PdfActionTree, context: ActionContext): ActionDispatchResult =
        viewer.call { handle.execute(tree, context) }

    /**
     * Whether the rules would run this tree's root node now: the tree is complete, and the policy
     * for the root's type and the context's origin is `ALLOW` or `ADAPTER`.
     *
     * It looks at the root only: a node further down can still be blocked.
     *
     * @param tree the tree to ask about.
     * @param context the context it would run in.
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun canExecute(tree: PdfActionTree, context: ActionContext): Boolean =
        viewer.call { handle.canExecute(tree, context) }

    /**
     * Runs a viewer action by its name, such as `NextPage`, `PrevPage`, `FirstPage`, `LastPage` or
     * `Print`, as a click from your code. It follows the same rules as a click.
     *
     * @param name the Named action's name.
     * @param context what to change in the default context, a click from your code. `null` keeps
     *   it.
     * @return the status, the node's outcome and the diagnostics. A name the viewer doesn't run is
     *   reported there, not thrown.
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed, or [PdfException.Code.OPERATION_FAILED] when `Print` calls your
     *   UI handler and its `print` callback fails.
     */
    public suspend fun executeNamed(name: String, context: PartialActionContext? = null): ActionDispatchResult =
        viewer.call { handle.executeNamed(name, context) }

    /**
     * Whether the rules would run this viewer action from [context]. `Print` also needs the
     * `doc.print` permission.
     *
     * @param name the Named action's name, such as `NextPage`.
     * @param context what to change in the default context, a click from your code.
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun canExecuteNamed(name: String, context: PartialActionContext? = null): Boolean =
        viewer.call { handle.canExecuteNamed(name, context) }

    /** The tree [source] holds, or `null` when it holds none. */
    public suspend fun actionTree(source: ActionTreeSource): PdfActionTree? = viewer.call { handle.actionTree(source) }

    /**
     * Reports that something happened, such as a click on a link or a page opening, and runs the
     * actions behind it. The viewer does this for its own clicks and pages; call it for events your
     * own views see.
     *
     * Dispatches run in the order you call them. An error that reaches the dispatcher while
     * resolving a trigger or running a step stops the dispatch. It returns `REFUSED` with a
     * `TRIGGER_FAILED` diagnostic. When a step returns a result that reports failure, later trees
     * can still run.
     *
     * @param trigger what happened, and where.
     * @return the overall status and each tree it ran.
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed. Problems with the actions come back in the result.
     */
    public suspend fun dispatch(trigger: ActionTrigger): ActionTriggerResult = viewer.call { handle.dispatch(trigger) }

    /**
     * Whether the trigger's family, document, page or annotation, is on in the `triggers` setting.
     * A click ([ActionTriggerActivate]) is always `true`. It doesn't look at the trees or the
     * policy.
     *
     * @param trigger the trigger to ask about.
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun canDispatch(trigger: ActionTrigger): Boolean = viewer.call { handle.canDispatch(trigger) }

    /** Runs the document's will-close trees. Call before [PdfViewer.close]. */
    public suspend fun prepareClose(): ActionTriggerResult = viewer.call { handle.prepareClose() }

    /** Last wins per node type. */
    public suspend fun registerExecutor(actionType: String, executor: ActionExecutor): Registration =
        Registration(viewer.call { handle.registerExecutor(actionType, executor) })

    /**
     * Sets a UI handler for this document's actions, and starts an `AUTO` opening that still waits.
     *
     * Handlers stack: a new one goes first, and doesn't replace the one before. To replace a handler,
     * unregister its registration. `null` takes all of them out and turns the viewer's own way off
     * until the returned registration is unregistered; a [ViewerPlatform] still runs.
     *
     * @param handler the handler, or `null`.
     * @param support which members [handler] implements.
     * @return the registration that takes this handler, or this `null`, out again.
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun setUiHandler(handler: ActionUiHandler?, support: ActionUiSupport = ActionUiSupport()): Registration =
        Registration(viewer.call { handle.setUiAdapter(handler, support) })

    /** `null` uninstalls. */
    public suspend fun setSubmitHandler(handler: ActionSubmitHandler?): Registration =
        Registration(viewer.call { handle.setSubmitHandler(handler) })

    /**
     * The document's will- trees, then [operation], then its did- trees.
     * [operation] runs in a new coroutine on the caller's dispatcher; what it
     * throws fails the verb with its code (a [PdfException] keeps its own)
     * and is thrown here.
     */
    public suspend fun runDocumentVerb(verb: DocumentVerb, operation: suspend () -> Unit) {
        val context = currentCoroutineContext().minusKey(Job)
        viewer.call { handle.runDocumentVerb(verb, CoroutineDocumentVerb(context, operation)) }
    }

    /**
     * Executed nodes, diagnostics, script failures and the open sequence's
     * end. Completes when the document closes (at once if it already has) or
     * the viewer is destroyed. Each collection is a new subscription.
     */
    public fun observeEvents(): Flow<ActionsEvent> = viewer.registry.stream { channel ->
        handle.subscribe(
            object : ActionsEventListener {
                override fun onEvent(event: ActionsEvent) {
                    channel.trySend(event)
                }

                override fun onEnd() {
                    channel.close()
                }
            },
        )
    }
}

/**
 * The actions capability for [document]. Throws `unsupported` when the viewer
 * was built without the actions plugin, whatever the document's state. The
 * first call sends the script engine's held reports, such as a JavaScript
 * sandbox that isn't there (see [ScriptEngineAvailability]).
 */
public suspend fun PdfViewer.actions(document: DocumentInfo): ActionsCapability {
    reportUnavailableJavaScript()
    return ActionsCapability(call { host.actions(document.id) }, this)
}
