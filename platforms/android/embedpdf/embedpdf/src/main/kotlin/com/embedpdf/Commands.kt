package com.embedpdf

import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.launch
import uniffi.epdf_plugin_commands.CommandsEventListener
import uniffi.epdf_plugin_commands.CommandsHandle
import java.nio.ByteBuffer
import java.nio.charset.CharacterCodingException
import java.nio.charset.CodingErrorAction

/**
 * The commands plugin's live settings: the categories and commands turned
 * off (`disabledCategories`, `disabledCommands`), how a command the
 * permission scope doesn't allow shows (`notAllowed`), and the app state
 * every hook receives, as JSON (`appStateJson`).
 */
public typealias CommandsSettings = uniffi.epdf_plugin_commands.CommandsSettings
/**
 * A partial [CommandsSettings] for [CommandsCapability.updateSettings]. A
 * `null` field leaves that setting as it is.
 */
public typealias CommandsSettingsPatch = uniffi.epdf_plugin_commands.CommandsSettingsPatch
/**
 * How a command the permission scope doesn't allow shows: `HIDE`, the
 * default, or `DISABLE`, which shows it disabled with its reason in
 * [ResolvedCommand]'s `disabledReason`.
 */
public typealias NotAllowedMode = uniffi.epdf_plugin_commands.NotAllowedMode

/**
 * A command you register: its `id` (by convention `domain:verb`), a
 * `labelKey` translated through i18n when that's installed and shown as is
 * otherwise, an optional `icon`, `shortcuts` in `Mod+K` style, and
 * `categories`.
 *
 * A command either runs, through its `runner`, or routes: it opens its
 * `menu`, `panel` or `modal`, or closes it when it's open already. `hooks` must list
 * exactly the hooks `runner` implements, and be empty when there's no
 * runner. The `CommandDefinition(..., handler = ...)` function builds both
 * from a [CommandHandler].
 */
public typealias CommandDefinition = uniffi.epdf_plugin_commands.CommandDefinition
/**
 * A hook a [CommandRunner] implements: `RUN`, `ENABLED`, `ACTIVE`,
 * `VISIBLE`, `ICON_ACCENT` or `LOCKED`. A hook the definition doesn't list
 * keeps the plugin's default.
 */
public typealias CommandHook = uniffi.epdf_plugin_commands.CommandHook
/**
 * Who holds the setting a command changes (`by`), and an optional
 * translation key (`reasonKey`) for the sentence that says why. A locked
 * command shows disabled and reports a [CommandRefusalReason] of `LOCKED`.
 */
public typealias CommandSettingLock = uniffi.epdf_plugin_commands.CommandSettingLock
/**
 * The shell surface a command toggles: its `id`, an optional `exclusive`
 * tag, and `focus`, which asks for the cursor when it opens.
 */
public typealias CommandPanel = uniffi.epdf_plugin_commands.CommandPanel
/**
 * What every hook receives: the `commandId`, the target `documentId` (the
 * one the caller named, else the active one, else `null`), the caller's
 * `argsJson`, and the current `appStateJson`.
 */
public typealias CommandContext = uniffi.epdf_plugin_commands.CommandContext

/**
 * A command's hooks as the engine calls them, on the viewer's kernel thread.
 * [CommandHandler] implements it from lambdas.
 */
public typealias CommandRunner = uniffi.epdf_plugin_commands.CommandRunner
/**
 * The answer to one `run`: call `finish()`, or [fail] with the error.
 *
 * The first call wins. Dropping it unanswered fails the command with
 * [PdfException.Code.OPERATION_FAILED].
 */
public typealias CommandCompletion = uniffi.epdf_plugin_commands.CommandCompletion
/**
 * A registered definition without its runner: what
 * [CommandsCapability.command] returns. `hasRunner` says whether it has
 * hooks of its own.
 */
public typealias CommandSummary = uniffi.epdf_plugin_commands.CommandSummary
/**
 * A command as a button shows it right now, with every hook answered.
 *
 * `label` is translated. `pressable` marks a toggle, shown pressed while
 * `active`: a command with an `active` hook of its own, or one that opens a
 * panel. `disabledReason` is set when the command is locked, or when the
 * scope doesn't allow it and `notAllowed` is `DISABLE`.
 */
public typealias ResolvedCommand = uniffi.epdf_plugin_commands.ResolvedCommand
/**
 * Up to two colors that go with a command's icon, as `#rrggbb`: `primary`
 * for the mark (a stroke, the markup or the text color) and `secondary` for
 * the fill.
 */
public typealias IconAccent = uniffi.epdf_plugin_commands.IconAccent
/**
 * What [CommandsCapability.execute] did: [CommandExecuteResultExecuted]
 * once the command's run finished, or [CommandExecuteResultRejected] with
 * why it didn't run.
 */
public typealias CommandExecuteResult = uniffi.epdf_plugin_commands.CommandExecuteResult
/** The command's run finished. */
public typealias CommandExecuteResultExecuted = uniffi.epdf_plugin_commands.CommandExecuteResult.Executed
/** The command didn't run. `reason` is a [CommandRejectReason]. */
public typealias CommandExecuteResultRejected = uniffi.epdf_plugin_commands.CommandExecuteResult.Rejected
/**
 * Why [CommandsCapability.execute] didn't run a command: it's unknown
 * (`NOT_FOUND`), disabled (`DISABLED`), or hidden (`HIDDEN`).
 */
public typealias CommandRejectReason = uniffi.epdf_plugin_commands.CommandRejectReason
/** One shortcut, `shortcut`, in `Mod+K` style, and the command it runs, `commandId`. */
public typealias CommandShortcutBinding = uniffi.epdf_plugin_commands.CommandShortcutBinding
/** The menu a command opens, `menu`, `null` for a command that opens none. */
public typealias CommandMenuTarget = uniffi.epdf_plugin_commands.CommandMenuTarget
/**
 * A key press for [CommandsCapability.matchStroke]: the `key` and,
 * optionally, the physical `code`, with the `ctrl`, `meta` (Command), `alt`
 * (Option) and `shift` modifiers.
 */
public typealias CommandKeyStroke = uniffi.epdf_plugin_commands.CommandKeyStroke
/** The command a key press matched, `commandId`, with its `refusal` when it won't run. */
public typealias CommandShortcutMatch = uniffi.epdf_plugin_commands.CommandShortcutMatch
/** Why a command won't run whatever the moment (`reason`), and a `message` that says so. */
public typealias CommandRefusalInfo = uniffi.epdf_plugin_commands.CommandRefusalInfo
/**
 * Why a command won't run: it's turned off (`TURNED_OFF`), the permission
 * scope doesn't allow it (`NOT_ALLOWED`), or the setting it changes is
 * locked (`LOCKED`).
 */
public typealias CommandRefusalReason = uniffi.epdf_plugin_commands.CommandRefusalReason
/**
 * What [CommandsCapability.observeEvents] delivers:
 * [CommandsEventExecuted] after a command ran, and
 * [CommandsEventExecutionFailed] when its run failed.
 */
public typealias CommandsEvent = uniffi.epdf_plugin_commands.CommandsEvent
/** A command ran. Its `event` is a [CommandExecuted]. */
public typealias CommandsEventExecuted = uniffi.epdf_plugin_commands.CommandsEvent.Executed
/** A command's run failed. Its `event` is a [CommandExecutionFailure]. */
public typealias CommandsEventExecutionFailed = uniffi.epdf_plugin_commands.CommandsEvent.ExecutionFailed
/** A command ran: its `commandId`, the `documentId` it ran for, and its `argsJson`. */
public typealias CommandExecuted = uniffi.epdf_plugin_commands.CommandExecuted
/**
 * A command's run failed: its `commandId`, the `documentId` it ran for, and
 * the `error`, with its code.
 */
public typealias CommandExecutionFailure = uniffi.epdf_plugin_commands.CommandExecutionFailure

/**
 * One owner's standard command list, for `ViewerConfig.standardCommands`.
 * The commands plugin joins the named lists in upstream's order: stage,
 * interaction, selection, annotation, history, render, document.
 */
public typealias StandardCommandList = uniffi.epdf_viewer_host.StandardCommandList

/**
 * The clipboard and a file for the user: what the standard commands need from
 * the app. Called on the viewer's kernel thread: an implementation that
 * touches a `View` or the clipboard service posts to the main thread itself,
 * and answers through the completion from any thread. Never wait here for a
 * call to the viewer: it doesn't end.
 *
 * What a member throws fails its command, and the viewer goes on. Returning
 * from `saveFile` counts as saved, so throw when the file couldn't be stored:
 * the document then keeps its unsaved changes. A save that takes long, or that
 * the user may cancel, needs a [ViewerFileSaver].
 */
public typealias StandardCommandsPlatform = uniffi.epdf_viewer_host.StandardCommandsPlatform
/**
 * The answer to one copy from a [StandardCommandsPlatform]: call
 * `finish()`, or [fail] with the error.
 *
 * The first call wins. Dropping it unanswered fails the command with
 * [PdfException.Code.OPERATION_FAILED].
 */
public typealias StandardCommandCompletion = uniffi.epdf_viewer_host.StandardCommandCompletion

/**
 * A [CommandRunner] from lambdas: `CommandHandler { context -> save() }`.
 *
 * [enabled], [active], [visible], [iconAccent] and [locked] run on the viewer's kernel
 * thread. [CommandsCapability.resolve] and [CommandsCapability.commands] reuse their
 * answers for each command and document until the store changes.
 * [CommandsCapability.canExecute] and [CommandsCapability.execute] check [enabled],
 * [visible] and [locked] against current state when applicable.
 * [CommandsCapability.refusal] can check [locked] directly.
 *
 * Answer from state you already hold, never touch a `View`, and never wait on the main
 * thread or on a viewer call there. A hook that throws answers as the engine treats a
 * failed hook: not enabled, not active, not visible, no accent, unlocked.
 *
 * [run] runs in a new coroutine on [Dispatchers.Default], not on the main
 * thread; a body that touches a `View` switches with
 * `withContext(Dispatchers.Main)`. What it throws fails the command with its
 * code (a [PdfException] keeps its own, a `CancellationException` is
 * `operation-cancelled`, anything else `operation-failed` with its message).
 * Without [run], the command finishes at once. The coroutine belongs to no
 * scope of the viewer's: destroying the viewer doesn't cancel a [run] body
 * already running, which finishes on its own (a viewer call it makes then
 * throws `instance-closed`).
 *
 * The viewer keeps a registered handler until [Registration.unregister] runs
 * or the viewer is destroyed; closing a document doesn't release it. A
 * handler whose lambdas hold a capability or the [PdfViewer] keeps the viewer
 * alive until then.
 */
public class CommandHandler(
    private val enabled: ((CommandContext) -> Boolean)? = null,
    private val active: ((CommandContext) -> Boolean)? = null,
    private val visible: ((CommandContext) -> Boolean)? = null,
    private val iconAccent: ((CommandContext) -> IconAccent?)? = null,
    private val locked: ((CommandContext) -> CommandSettingLock?)? = null,
    private val run: (suspend (CommandContext) -> Unit)? = null,
) : CommandRunner {
    /** The hooks this handler implements, for [uniffi.epdf_plugin_commands.CommandDefinition.hooks]. */
    public val hooks: List<CommandHook>
        get() = buildList {
            if (run != null) add(CommandHook.RUN)
            if (enabled != null) add(CommandHook.ENABLED)
            if (active != null) add(CommandHook.ACTIVE)
            if (visible != null) add(CommandHook.VISIBLE)
            if (iconAccent != null) add(CommandHook.ICON_ACCENT)
            if (locked != null) add(CommandHook.LOCKED)
        }

    /**
     * Runs the `run` lambda in a new coroutine and answers [completion] when
     * it returns or throws. Without a `run` lambda it finishes at once.
     */
    override fun run(context: CommandContext, completion: CommandCompletion) {
        val body = run ?: return completion.finish()
        CoroutineScope(Dispatchers.Default).launch {
            try {
                body(context)
                completion.finish()
            } catch (e: Throwable) {
                // A cancellation too: it reports as `operation-cancelled`.
                completion.fail(e)
            }
        }
    }

    /**
     * Answers [CommandHook] `ENABLED`, `ACTIVE` or `VISIBLE` from its lambda,
     * or the default when there's none: enabled, not active, visible.
     */
    override fun derive(context: CommandContext, hook: CommandHook): Boolean = hosted {
        when (hook) {
            CommandHook.ENABLED -> enabled?.invoke(context) ?: true
            CommandHook.ACTIVE -> active?.invoke(context) ?: false
            CommandHook.VISIBLE -> visible?.invoke(context) ?: true
            CommandHook.RUN, CommandHook.ICON_ACCENT, CommandHook.LOCKED -> true
        }
    }

    /** The `locked` lambda's answer, or `null` without one. */
    override fun locked(context: CommandContext): CommandSettingLock? = hosted { locked?.invoke(context) }

    /** The `iconAccent` lambda's answer, or `null` without one. */
    override fun iconAccent(context: CommandContext): IconAccent? = hosted { iconAccent?.invoke(context) }

    /** [body], with what it throws as the `HostError` the engine expects from a hook. */
    private inline fun <T> hosted(body: () -> T): T =
        try {
            body()
        } catch (e: HostException) {
            throw e
        } catch (e: Exception) {
            throw HostExceptionFailed(readable(e))
        }
}

/**
 * A definition whose hooks come from [handler]. A routing command (menu,
 * panel or modal, no handler) uses the generated constructor.
 */
public fun CommandDefinition(
    id: String,
    labelKey: String,
    icon: String? = null,
    shortcuts: List<String> = emptyList(),
    categories: List<String> = emptyList(),
    menu: String? = null,
    panel: CommandPanel? = null,
    modal: String? = null,
    handler: CommandHandler,
): CommandDefinition = CommandDefinition(
    id = id,
    labelKey = labelKey,
    icon = icon,
    shortcuts = shortcuts,
    categories = categories,
    menu = menu,
    panel = panel,
    modal = modal,
    runner = handler,
    hooks = handler.hooks,
)

/**
 * Fails the command with [error], keeping its code (see [HostFailure]):
 * [CommandsCapability.execute] throws it and [CommandsEventExecutionFailed]
 * reports it.
 */
public fun CommandCompletion.fail(error: Throwable) {
    failWith(HostFailure(error))
}

/** Fails the copy with [error], keeping its code (see [HostFailure]). */
public fun StandardCommandCompletion.fail(error: Throwable) {
    failWith(HostFailure(error))
}

/**
 * The workspace command registry. Get it with [PdfViewer.commands]; the
 * viewer needs `ViewerConfig(commands = true)`. It keeps the viewer alive.
 * After the viewer is destroyed, operations fail with `instance-closed` and [observeEvents] completes.
 */
public class CommandsCapability internal constructor(
    private val handle: CommandsHandle,
    internal val viewer: PdfViewer,
) {
    /** Current settings shared by every document using this plugin registration. */
    public suspend fun settings(): CommandsSettings = viewer.call { handle.settings() }

    /** Merges the supplied fields. A `null` field leaves that setting as it is. */
    public suspend fun updateSettings(patch: CommandsSettingsPatch) {
        viewer.call { handle.updateSettings(patch) }
    }

    /** Restores the values supplied at registration, preserving registered host resources. */
    public suspend fun resetSettings() {
        viewer.call { handle.resetSettings() }
    }

    /**
     * Throws `conflict` for a duplicate id unless [replace]. Dropping the
     * registration keeps the command; [Registration.unregister] removes it.
     * The viewer holds the definition's handler until then (see
     * [CommandHandler]).
     */
    public suspend fun register(definition: CommandDefinition, replace: Boolean = false): Registration =
        Registration(viewer.call { handle.registerCommand(definition, replace) })

    /**
     * Registers several commands, in order, under one registration.
     *
     * A failure stops there, and the commands before it stay registered.
     * [Registration.unregister] removes each command only while it's still
     * the one registered under its id.
     *
     * @throws PdfException with [PdfException.Code.CONFLICT] for an id that's
     *   taken unless [replace], [PdfException.Code.INVALID_INPUT] for a
     *   definition whose `hooks` don't match its `runner`, a [PdfException]
     *   for a shortcut that doesn't parse, or
     *   [PdfException.Code.INSTANCE_CLOSED] after the viewer is destroyed.
     */
    public suspend fun register(definitions: List<CommandDefinition>, replace: Boolean = false): Registration =
        Registration(viewer.call { handle.registerCommands(definitions, replace) })

    /**
     * Registers a command that runs [run]: `commands.register("doc:save") {
     * context -> save() }`. [labelKey] is [id] unless given. [run] runs as
     * [CommandHandler] runs it: in a new coroutine on [Dispatchers.Default].
     */
    public suspend fun register(
        id: String,
        labelKey: String = id,
        icon: String? = null,
        shortcuts: List<String> = emptyList(),
        categories: List<String> = emptyList(),
        replace: Boolean = false,
        run: suspend (CommandContext) -> Unit,
    ): Registration = register(
        CommandDefinition(id, labelKey, icon, shortcuts, categories, handler = CommandHandler(run = run)),
        replace,
    )

    /**
     * Replaces the app's JSON state whole. Every command hook receives the
     * current value in [uniffi.epdf_plugin_commands.CommandContext.appStateJson]. Invalid UTF-8 or JSON
     * throws `invalid-input` without changing the previous state. The
     * reserved `{"$undefined":true}` marker leaves state unchanged; `null`
     * replaces it.
     */
    public suspend fun setAppState(appState: ByteArray) {
        val json = strictUtf8(appState, "appState is not valid UTF-8")
        viewer.call { handle.setAppStateJson(json) }
    }

    /**
     * Whether a command with this id is registered. It's also `true` for any
     * longer id under a family's prefix.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   viewer is destroyed.
     */
    public suspend fun hasCommand(id: String): Boolean = viewer.call { handle.hasCommand(id) }

    /**
     * The registered definition, without its runner, or `null` for an
     * unknown id.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   viewer is destroyed.
     */
    public suspend fun command(id: String): CommandSummary? = viewer.call { handle.command(id) }

    /**
     * Every command's id for the active document: the defined ones in the
     * order they were added, then each family's names that no defined
     * command took.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   viewer is destroyed.
     */
    public suspend fun commandIds(): List<String> = viewer.call { handle.commandIds() }

    /**
     * The command as a button shows it now, or `null` for an unknown id. Its
     * hooks are asked at most once per store change; a call with nothing
     * changed returns what they last answered.
     *
     * @param id The id to resolve, either a defined command's or a family
     *   prefix followed by a name.
     * @param document The document the command's hooks see. `null` uses the
     *   active document.
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   viewer is destroyed.
     */
    public suspend fun resolve(id: String, document: DocumentInfo? = null): ResolvedCommand? =
        viewer.call { handle.resolveCommand(id, document?.id) }

    /**
     * Every command, resolved, in the order they were registered.
     *
     * @param document The document the command's hooks see. `null` uses the
     *   active document.
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   viewer is destroyed.
     */
    public suspend fun commands(document: DocumentInfo? = null): List<ResolvedCommand> =
        viewer.call { handle.commands(document?.id) }

    /**
     * The visible commands whose label or id contains [query], for a command
     * palette. The query is trimmed and compared lowercased.
     *
     * @param document The document the command's hooks see. `null` uses the
     *   active document.
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   viewer is destroyed.
     */
    public suspend fun search(query: String, document: DocumentInfo? = null): List<ResolvedCommand> =
        viewer.call { handle.searchCommands(query, document?.id) }

    /**
     * Every shortcut with the command it runs.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   viewer is destroyed.
     */
    public suspend fun shortcuts(): List<CommandShortcutBinding> = viewer.call { handle.shortcuts() }

    /**
     * [args] is JSON, handed back to the command's `run` and to the
     * `executed` event. Throws `invalid-input` when it isn't valid UTF-8
     * JSON. Cancelling the calling coroutine doesn't cancel the command.
     */
    public suspend fun execute(id: String, document: DocumentInfo? = null, args: ByteArray? = null): CommandExecuteResult {
        val json = args?.let { strictUtf8(it, "args are not valid UTF-8") }
        return viewer.call { handle.execute(id, document?.id, json) }
    }

    /**
     * Whether the command exists and is enabled and visible, as its hooks
     * answer now.
     *
     * @param id The id to check, either a defined command's or a family
     *   prefix followed by a name.
     * @param document The document the command's hooks see. `null` uses the
     *   active document.
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   viewer is destroyed.
     */
    public suspend fun canExecute(id: String, document: DocumentInfo? = null): Boolean =
        viewer.call { handle.canExecute(id, document?.id) }

    /**
     * The categories turned off.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   viewer is destroyed.
     */
    public suspend fun disabledCategories(): List<String> = viewer.call { handle.disabledCategories() }

    /**
     * The commands turned off one by one, by id. Commands off through a
     * category aren't listed.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   viewer is destroyed.
     */
    public suspend fun disabledCommands(): List<String> = viewer.call { handle.disabledCommands() }

    /**
     * Whether the command is turned off, by its id or through one of its
     * categories. An id no command has is off when the list names it.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   viewer is destroyed.
     */
    public suspend fun isCommandDisabled(id: String): Boolean = viewer.call { handle.isCommandDisabled(id) }

    /**
     * Turns a command off by id, hiding it everywhere.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   viewer is destroyed.
     */
    public suspend fun disableCommand(id: String) {
        viewer.call { handle.disableCommand(id) }
    }

    /**
     * Takes a command off the disabled list. It stays off while one of its
     * categories is.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   viewer is destroyed.
     */
    public suspend fun enableCommand(id: String) {
        viewer.call { handle.enableCommand(id) }
    }

    /**
     * Replaces the list of commands turned off one by one.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   viewer is destroyed.
     */
    public suspend fun setDisabledCommands(ids: List<String>) {
        viewer.call { handle.setDisabledCommands(ids) }
    }

    /** Why a command permanently refuses; `null` for an unknown or temporarily disabled command. */
    public suspend fun refusal(id: String, document: DocumentInfo? = null): CommandRefusalInfo? =
        viewer.call { handle.refusal(id, document?.id) }

    /**
     * Whether the category is turned off, itself or through a category it's
     * under: `annotations` turns off `annotations.highlight`.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   viewer is destroyed.
     */
    public suspend fun isCategoryDisabled(category: String): Boolean = viewer.call { handle.isCategoryDisabled(category) }

    /**
     * Turns a category off, with every category under it, hiding its
     * commands everywhere.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   viewer is destroyed.
     */
    public suspend fun disableCategory(category: String) {
        viewer.call { handle.disableCategory(category) }
    }

    /**
     * Takes a category off the disabled list.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   viewer is destroyed.
     */
    public suspend fun enableCategory(category: String) {
        viewer.call { handle.enableCategory(category) }
    }

    /**
     * Replaces the list of categories turned off.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   viewer is destroyed.
     */
    public suspend fun setDisabledCategories(categories: List<String>) {
        viewer.call { handle.setDisabledCategories(categories) }
    }

    /**
     * The command whose shortcut [stroke] matches, for the active document:
     * one that may run wins; a refused one counts only while it would show,
     * and comes with its refusal. [inTextField] is whether focus is in a text
     * field.
     */
    public suspend fun matchStroke(stroke: CommandKeyStroke, isMac: Boolean, inTextField: Boolean = false): CommandShortcutMatch? =
        viewer.call { handle.matchStroke(stroke, isMac, inTextField) }

    /**
     * The menu a command opens, for nesting menus, or `null` for an unknown
     * id.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   viewer is destroyed.
     */
    public suspend fun menuTarget(id: String): CommandMenuTarget? = viewer.call { handle.menuTarget(id) }

    /**
     * Executions and failures. Completes when the viewer is destroyed. Each
     * collection is a new subscription.
     */
    public fun observeEvents(): Flow<CommandsEvent> = viewer.registry.stream { channel ->
        handle.subscribe(
            object : CommandsEventListener {
                override fun onEvent(event: CommandsEvent) {
                    channel.trySend(event)
                }
            },
        )
    }
}

/** [bytes] as UTF-8, refusing malformed input with `invalid-input` rather than replacing it. */
private fun strictUtf8(bytes: ByteArray, detail: String): String =
    try {
        Charsets.UTF_8.newDecoder()
            .onMalformedInput(CodingErrorAction.REPORT)
            .onUnmappableCharacter(CodingErrorAction.REPORT)
            .decode(ByteBuffer.wrap(bytes))
            .toString()
    } catch (e: CharacterCodingException) {
        throw PdfException(PdfException.Code.INVALID_INPUT, detail, "EncodingError", e)
    }

/**
 * The workspace command registry. Throws `unsupported` when the viewer was
 * built without the commands plugin.
 */
public suspend fun PdfViewer.commands(): CommandsCapability = CommandsCapability(call { host.commands() }, this)

/**
 * The clipboard and file parts of the standard commands
 * (`ViewerConfig.standardCommands`). Read when a command runs. With `null`, a
 * copy fails with `invalid-input`, and `document:download` and `snapshot:save`
 * go to your [ViewerFileSaver]; they fail with `unsupported` when there is none
 * either. Ignored after the viewer shut down.
 *
 * With both set, those two commands save through [platform], and
 * [PdfViewer.saveDocument] through your [ViewerFileSaver]. Pass
 * `savesFiles = false` to send them all to the [ViewerFileSaver].
 *
 * @param savesFiles whether [platform]'s `saveFile` saves files. With `false`
 *   it's there for the clipboard alone, its `saveFile` is never called, and
 *   files go to your [ViewerFileSaver].
 */
@JvmOverloads
public fun PdfViewer.setCommandsPlatform(platform: StandardCommandsPlatform?, savesFiles: Boolean = true) {
    if (isReleased) return
    host.setCommandsPlatform(platform?.let(::GuardedCommandsPlatform), savesFiles)
}

/** [platform] with whatever it throws passed on with its text: the bindings know only [HostException]. */
private class GuardedCommandsPlatform(private val platform: StandardCommandsPlatform) : StandardCommandsPlatform {
    override fun saveFile(bytes: ByteArray, fileName: String, contentType: String) =
        passingErrorsOn { platform.saveFile(bytes, fileName, contentType) }

    override fun copyText(text: String, completion: StandardCommandCompletion) =
        passingErrorsOn { platform.copyText(text, completion) }

    override fun copyImage(png: ByteArray, completion: StandardCommandCompletion) =
        passingErrorsOn { platform.copyImage(png, completion) }

    private fun passingErrorsOn(call: () -> Unit) {
        try {
            call()
        } catch (e: HostException) {
            throw e
        } catch (e: Throwable) {
            throw HostExceptionFailed(readable(e))
        }
    }
}
