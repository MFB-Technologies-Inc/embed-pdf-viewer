package com.embedpdf.samples

import android.graphics.Bitmap
import android.util.Log
import android.view.KeyEvent as AndroidKeyEvent
import android.view.PointerIcon as AndroidPointerIcon
import androidx.compose.foundation.clickable
import androidx.compose.foundation.focusable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEvent
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.isAltPressed
import androidx.compose.ui.input.key.isCtrlPressed
import androidx.compose.ui.input.key.isMetaPressed
import androidx.compose.ui.input.key.isShiftPressed
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.input.pointer.PointerIcon
import androidx.compose.ui.input.pointer.pointerHoverIcon
import androidx.compose.ui.unit.dp
import com.embedpdf.CommandDefinition
import com.embedpdf.CommandHandler
import com.embedpdf.CommandKeyStroke
import com.embedpdf.CommandPanel
import com.embedpdf.CommandSettingLock
import com.embedpdf.CommandsEventExecuted
import com.embedpdf.CommandsEventExecutionFailed
import com.embedpdf.CommandsSettingsPatch
import com.embedpdf.DocumentInfo
import com.embedpdf.InteractionCapability
import com.embedpdf.InteractionEventToolChanged
import com.embedpdf.InteractionHandler
import com.embedpdf.InteractionSettingsPatch
import com.embedpdf.InteractionTool
import com.embedpdf.NotAllowedMode
import com.embedpdf.PageRef
import com.embedpdf.PdfException
import com.embedpdf.PdfViewer
import com.embedpdf.Point
import com.embedpdf.PointerSample
import com.embedpdf.Registration
import com.embedpdf.ResolvedCommand
import com.embedpdf.ShellSnapshot
import com.embedpdf.ShellSnapshotSurface
import com.embedpdf.ShellSurface
import com.embedpdf.StageVisiblePage
import com.embedpdf.ToolId
import com.embedpdf.annotations
import com.embedpdf.commands
import com.embedpdf.compose.ToolPicker
import com.embedpdf.compose.toolLabel
import com.embedpdf.interaction
import com.embedpdf.models.PdfReaderModel
import com.embedpdf.models.ToolModel
import com.embedpdf.selection
import com.embedpdf.shell
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject

// Commands of the app's own, the controls that show them, and tools.

// region define-command
suspend fun addReadAloudCommand(viewer: PdfViewer, toggle: suspend (documentId: String) -> Unit): Registration =
    viewer.commands().register(
        CommandDefinition(
            id = "app:read-aloud",
            labelKey = "Read aloud", // shown as is without the i18n plugin; with it, add a string under this key
            icon = "speaker",
            shortcuts = listOf("Mod+Shift+R"),
            categories = listOf("app"),
            handler = CommandHandler(
                enabled = { context -> context.documentId != null },
                active = { context -> JSONObject(context.appStateJson).optBoolean("reading") },
                run = { context -> context.documentId?.let { toggle(it) } },
            ),
        ),
    )

/** Tells every command what the app is doing now, so its buttons are drawn again. */
suspend fun setReading(viewer: PdfViewer, reading: Boolean) {
    viewer.commands().setAppState(JSONObject().put("reading", reading).toString().encodeToByteArray())
}
// endregion

/** Puts the app's own save in the place of the built-in download. */
suspend fun replaceDownload(viewer: PdfViewer, upload: suspend (documentId: String) -> Unit): Registration {
    // region replace-command
    val registration = viewer.commands().register(
        id = "document:download",
        labelKey = "Save to my library",
        icon = "download",
        shortcuts = listOf("Mod+S"),
        categories = listOf("document"),
        replace = true,
    ) { context -> context.documentId?.let { upload(it) } }
    // registration.unregister() brings the built-in command back.
    // endregion
    return registration
}

/** A command that follows what the document allows, and one the app holds fixed. */
suspend fun addGuardedCommands(viewer: PdfViewer, mayPublish: () -> Boolean, publish: suspend () -> Unit) {
    // region guarded-command
    viewer.commands().register(
        CommandDefinition(
            id = "app:publish",
            labelKey = "Publish",
            handler = CommandHandler(
                // Read a value you already hold. A hook that calls the viewer never gets an answer.
                enabled = { mayPublish() },
                locked = { context ->
                    val published = JSONObject(context.appStateJson).optBoolean("published")
                    if (published) CommandSettingLock(by = "publishing", reasonKey = "app.alreadyPublished") else null
                },
                run = { publish() },
            ),
        ),
    )
    // endregion
}

/** The sentence for a command that can't run, if there is one to show. */
suspend fun whyNot(viewer: PdfViewer, document: DocumentInfo): String? {
    // region refusal
    val refusal = viewer.commands().refusal("document:download", document)
    return refusal?.message // "Download isn't allowed", say. null when it may run, or just can't right now.
    // endregion
}

/** Switches whole features off. */
suspend fun turnFeaturesOff(viewer: PdfViewer) {
    // region turn-off
    val commands = viewer.commands()
    commands.updateSettings(
        CommandsSettingsPatch(
            disabledCategories = listOf("history", "snapshot"),
            disabledCommands = listOf("document:print", "tool:snapshot"),
            notAllowed = NotAllowedMode.DISABLE, // show what the PDF forbids as disabled, with the reason
        ),
    )
    commands.enableCategory("history") // and back on, while the app runs
    // endregion
}

// region remember-commands
/** Every command as a button shows it now, read again whenever the viewer changes. */
@Composable
fun rememberCommands(viewer: PdfViewer, document: DocumentInfo): State<Map<String, ResolvedCommand>> =
    produceState(emptyMap(), viewer, document.id) {
        try {
            val commands = viewer.commands()
            coroutineScope {
                // Listen first, so no change falls between the read and the collection.
                launch(start = CoroutineStart.UNDISPATCHED) {
                    viewer.observeStateRevisions().collect {
                        value = commands.commands(document).associateBy { it.id }
                    }
                }
                value = commands.commands(document).associateBy { it.id }
            }
        } catch (e: PdfException) {
            Log.w("Toolbar", e.detail) // the viewer closed, say
        }
    }
// endregion

/** A toolbar whose buttons are commands. */
@Composable
fun CommandToolbar(viewer: PdfViewer, document: DocumentInfo, onRefused: (String) -> Unit) {
    // region command-toolbar
    val commands by rememberCommands(viewer, document)
    val scope = rememberCoroutineScope()
    Row(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
        for (id in listOf("history:undo", "history:redo", "zoom:fit-width", "app:read-aloud")) {
            val command = commands[id]?.takeIf { it.visible } ?: continue
            val mark = if (command.active) "✓ " else ""
            BasicText(
                mark + command.label,
                Modifier.clickable {
                    scope.launch {
                        try {
                            if (command.enabled) viewer.commands().execute(id, document)
                            else command.disabledReason?.let(onRefused)
                        } catch (e: PdfException) {
                            Log.w("Toolbar", e.detail) // the command failed
                        }
                    }
                },
            )
        }
    }
    // endregion
}

/** A field that finds a command by its name. */
@Composable
fun CommandPalette(viewer: PdfViewer, document: DocumentInfo, onDone: () -> Unit) {
    // region palette
    var query by remember { mutableStateOf("") }
    val scope = rememberCoroutineScope()
    val found by produceState(emptyList<ResolvedCommand>(), query, document.id) {
        value = try {
            viewer.commands().search(query, document).filter { it.enabled }
        } catch (e: PdfException) {
            emptyList() // the viewer closed
        }
    }
    Column {
        BasicTextField(query, onValueChange = { query = it })
        for (command in found.take(8)) {
            BasicText(
                command.label,
                Modifier.clickable {
                    scope.launch {
                        try {
                            viewer.commands().execute(command.id, document)
                            onDone()
                        } catch (e: PdfException) {
                            Log.w("Palette", e.detail) // the command failed
                        }
                    }
                },
            )
        }
    }
    // endregion
}

// region key-stroke
/** A hardware key press in the names shortcuts use, or null for a modifier by itself. */
fun strokeOf(event: KeyEvent): CommandKeyStroke? {
    val native = event.nativeKeyEvent
    val key = when (event.key) {
        Key.DirectionLeft -> "ArrowLeft"
        Key.DirectionRight -> "ArrowRight"
        Key.DirectionUp -> "ArrowUp"
        Key.DirectionDown -> "ArrowDown"
        Key.MoveHome -> "Home"
        Key.MoveEnd -> "End"
        Key.PageUp -> "PageUp"
        Key.PageDown -> "PageDown"
        Key.Backspace -> "Backspace"
        Key.Delete -> "Delete"
        Key.Escape -> "Escape"
        Key.Enter -> "Enter"
        // The character without Ctrl, which would otherwise hide it.
        else -> native.getUnicodeChar(native.metaState and AndroidKeyEvent.META_SHIFT_MASK)
            .takeIf { it > 0 }?.toChar()?.toString() ?: return null
    }
    val code = when (event.key) {
        Key.NumPadAdd -> "NumpadAdd"
        Key.NumPadSubtract -> "NumpadSubtract"
        else -> null
    }
    return CommandKeyStroke(key, code, event.isCtrlPressed, event.isMetaPressed, event.isAltPressed, event.isShiftPressed)
}
// endregion

/** Runs commands from a hardware keyboard while the reader has the focus. */
@Composable
fun ShortcutArea(viewer: PdfViewer, onRefused: (String) -> Unit, reader: @Composable () -> Unit) {
    // region shortcuts
    val scope = rememberCoroutineScope()
    val focus = remember { FocusRequester() }
    LaunchedEffect(focus) { focus.requestFocus() } // keys only go where the focus is
    Box(
        Modifier
            // Not onPreviewKeyEvent: a focused text field takes the keys it uses first.
            .onKeyEvent { event ->
                val stroke = if (event.type == KeyEventType.KeyDown) strokeOf(event) else null
                if (stroke != null) {
                    scope.launch {
                        try {
                            val commands = viewer.commands()
                            val match = commands.matchStroke(stroke, isMac = false) ?: return@launch
                            val refusal = match.refusal
                            if (refusal == null) commands.execute(match.commandId) else onRefused(refusal.message)
                        } catch (e: PdfException) {
                            Log.w("Shortcuts", e.detail) // the command failed
                        }
                    }
                }
                false // the match comes later than this answer
            }
            .focusRequester(focus)
            .focusable(),
    ) { reader() }
    // endregion
}

/** Every shortcut with its command's name, for a help sheet. */
suspend fun shortcutHelp(viewer: PdfViewer): List<Pair<String, String>> {
    // region shortcut-help
    val commands = viewer.commands()
    return commands.shortcuts().mapNotNull { binding ->
        val command = commands.resolve(binding.commandId)?.takeIf { it.visible } ?: return@mapNotNull null
        command.label to binding.shortcut.replace("Mod", "Ctrl")
    }
    // endregion
}

/** Logs each command a person runs. */
suspend fun CoroutineScope.logCommands(viewer: PdfViewer) {
    // region command-events
    val commands = viewer.commands()
    launch {
        commands.observeEvents().collect { event ->
            when (event) {
                is CommandsEventExecuted -> println("ran ${event.event.commandId}")
                is CommandsEventExecutionFailed -> println("${event.event.commandId}: ${event.event.error}")
            }
        }
    }
    // endregion
}

/** A command that shows and hides a panel. */
suspend fun addNotesCommand(viewer: PdfViewer): Registration {
    // region panel-command
    val registration = viewer.commands().register(
        CommandDefinition(
            id = "app:notes",
            labelKey = "Notes",
            shortcuts = listOf("Mod+Shift+N"),
            // Opening it closes the other "side" panel, and asks for the cursor.
            panel = CommandPanel(id = "notes", exclusive = "side", focus = true),
        ),
    )
    // endregion
    return registration
}

/** Opens the comments panel at one thread. */
suspend fun openThread(viewer: PdfViewer, document: DocumentInfo, threadId: String) {
    // region panel-props
    val shell = viewer.shell(document)
    shell.open("comments", exclusive = "side", propsJson = JSONObject().put("thread", threadId).toString())
    // The panel is open already: change what it shows without reopening it.
    shell.updateProps("comments", JSONObject().put("thread", threadId).put("reply", true).toString())
    // endregion
}

/** Draws the panel the shell says is open. */
@Composable
fun SidePanel(viewer: PdfViewer, document: DocumentInfo) {
    // region panel-host
    val open by produceState(emptyList<ShellSurface>(), viewer, document.id) {
        try {
            val shell = viewer.shell(document)
            coroutineScope {
                // Not the shell's events: a change of props or a new focus request sends none.
                launch(start = CoroutineStart.UNDISPATCHED) {
                    viewer.observeStateRevisions().collect { value = shell.openSurfaces() }
                }
                value = shell.openSurfaces()
            }
        } catch (e: PdfException) {
            value = emptyList() // the document closed
        }
    }
    val panel = open.firstOrNull { it.exclusive == "side" } ?: return
    val cursor = remember(panel.id) { FocusRequester() }
    when (panel.id) {
        "notes" -> {
            var note by remember { mutableStateOf("") }
            BasicTextField(note, onValueChange = { note = it }, modifier = Modifier.focusRequester(cursor))
            // It rises each time an open asks for the cursor, and is 0 when none has.
            LaunchedEffect(panel.focusRequest) { if (panel.focusRequest > 0) cursor.requestFocus() }
        }
        "comments" -> BasicText("Thread ${panel.propsJson?.let { JSONObject(it).optString("thread") }}")
    }
    // endregion
}

// region panel-layout
suspend fun saveLayout(viewer: PdfViewer, document: DocumentInfo): String {
    val open = viewer.shell(document).snapshot().surfaces.filter { it.open }
    return JSONArray(open.map { JSONObject().put("id", it.id).put("exclusive", it.exclusive) }).toString()
}

suspend fun restoreLayout(viewer: PdfViewer, document: DocumentInfo, saved: String) {
    val entries = JSONArray(saved)
    val surfaces = List(entries.length()) { index ->
        val entry = entries.getJSONObject(index)
        ShellSnapshotSurface(
            id = entry.getString("id"),
            open = true,
            exclusive = if (entry.has("exclusive")) entry.getString("exclusive") else null,
            propsJson = null, // a thread that was open then may be gone now
        )
    }
    viewer.shell(document).applySnapshot(ShellSnapshot(surfaces = surfaces, openMenus = emptyList()))
}
// endregion

/** A tool picker whose tools follow the mode the app is in. */
@Composable
fun ModeToolbar(session: PdfReaderModel.Session, annotating: Boolean) {
    // region tool-modes
    val scope = rememberCoroutineScope()
    var mode by remember { mutableStateOf("Mark up") }
    val modes = mapOf(
        "Mark up" to listOf(ToolId.HIGHLIGHT, ToolId.UNDERLINE, ToolId.NOTE),
        "Draw" to listOf(ToolId.INK, ToolId.SQUARE, ToolId.LINE),
    )
    val tools = session.tools
    if (tools != null && annotating) {
        Column {
            Row(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                for (name in modes.keys) {
                    BasicText(
                        name,
                        Modifier.clickable {
                            mode = name
                            scope.launch { tools.activateDefault() } // else a tool with no button stays active
                        },
                    )
                }
            }
            ToolPicker(tools, modes.getValue(mode), label = { toolLabel(it) })
        }
    }
    // endregion
}

/** Pans while Space is held down, and goes back to the tool from before. */
@Composable
fun HoldSpaceToPan(interaction: InteractionCapability, reader: @Composable () -> Unit) {
    // region hold-tool
    val scope = rememberCoroutineScope()
    var held by remember { mutableStateOf(false) }
    fun hold(down: Boolean) {
        if (down == held) return // Android repeats a held key
        held = down
        scope.launch {
            try {
                if (down) interaction.pushTool(ToolId.PAN) else interaction.popTool()
            } catch (e: PdfException) {
                Log.w("Reader", e.detail) // the document closed, say
            }
        }
    }
    Box(
        Modifier
            // Without the focus the key's lift doesn't arrive here.
            .onFocusChanged { if (!it.hasFocus) hold(false) }
            .onKeyEvent { event ->
                if (event.key != Key.Spacebar) return@onKeyEvent false
                hold(event.type == KeyEventType.KeyDown)
                true
            },
    ) { reader() }
    // endregion
}

// region warm-text
/** Reads a page's text once it's on screen, for the tools that need it. Call it from `pageOverlay`. */
@Composable
fun ReadTextForTools(visiblePage: StageVisiblePage, session: PdfReaderModel.Session) {
    LaunchedEffect(session, visiblePage.page) {
        try {
            session.viewer.selection(session.document).ensureLoaded(visiblePage.page)
        } catch (e: PdfException) {
            Log.w("Reader", e.detail) // the document closed, say
        }
    }
}
// endregion

/** Opens documents in the pan tool. */
suspend fun startWithPan(viewer: PdfViewer, document: DocumentInfo) {
    // region default-tool
    val interaction = viewer.interaction(document)
    interaction.updateSettings(InteractionSettingsPatch(defaultTool = ToolId.PAN.value))
    interaction.activateDefaultTool() // this document is open already; later ones start in it
    // endregion
}

// region own-tool
val PIN = ToolId("app-pin")

class PinHandler(private val onPin: (PageRef, Point) -> Unit) : InteractionHandler {
    override fun enabledFor(tool: InteractionTool) = tool.id == PIN.value

    // True takes the touch until it lifts. Between pages there's nothing to pin.
    override fun onDown(sample: PointerSample) = sample.page != null

    override fun onUp(sample: PointerSample) {
        val hit = sample.page ?: return
        onPin(hit.page, hit.point) // in page space, on the viewer's thread
    }

    // By default a cancelled touch counts as a lift, which would drop a pin.
    override fun onCancel(sample: PointerSample) {}
}

/** Adds the tool to one document. To take it out, call activateDefaultTool() if it's active, then unregister both. */
suspend fun addPinTool(viewer: PdfViewer, document: DocumentInfo, onPin: (PageRef, Point) -> Unit): List<Registration> {
    val interaction = viewer.interaction(document)
    val tool = interaction.registerTool(
        InteractionTool(id = PIN.value, cursor = "crosshair", enables = emptyList()),
    )
    val handler = interaction.registerHandler(PinHandler(onPin), id = "app-pin", priority = 100.0)
    interaction.activateTool(PIN)
    return listOf(tool, handler)
}
// endregion

/** Logs each change of tool. */
suspend fun CoroutineScope.logTools(viewer: PdfViewer, document: DocumentInfo) {
    // region tool-events
    val interaction = viewer.interaction(document)
    launch {
        interaction.observeEvents().collect { event ->
            if (event is InteractionEventToolChanged) println("${event.event.previousToolId} -> ${event.event.toolId}")
        }
    }
    // endregion
}

// region duplicate-command
/** Ctrl+D for the selected annotations of [document]. Runs until the document closes. */
suspend fun addDuplicateCommand(viewer: PdfViewer, document: DocumentInfo) {
    val selection = viewer.annotations(document).selection
    val commands = viewer.commands()
    val registration = commands.register(
        CommandDefinition(
            id = "app:duplicate",
            labelKey = "Duplicate",
            shortcuts = listOf("Mod+D"),
            handler = CommandHandler(
                enabled = { it.documentId == document.id && JSONObject(it.appStateJson).optBoolean("canDuplicate") },
                run = { selection.duplicate() },
            ),
        ),
    )
    try {
        viewer.follow { selection.canDuplicate() }.collect { canDuplicate ->
            // Add your app's other members here: this replaces them all.
            commands.setAppState(JSONObject().put("canDuplicate", canDuplicate).toString().encodeToByteArray())
        }
    } finally {
        withContext(NonCancellable) { registration.unregister() }
    }
}
// endregion

@Composable
fun EscapeKey(viewer: PdfViewer, document: DocumentInfo, reader: @Composable () -> Unit) {
    // region escape
    val scope = rememberCoroutineScope()
    Box(
        Modifier.onKeyEvent { event ->
            if (event.key != Key.Escape || event.type != KeyEventType.KeyDown) return@onKeyEvent false
            scope.launch {
                try {
                    viewer.annotations(document).drafts.cancel()
                    viewer.interaction(document).activateDefaultTool()
                } catch (e: PdfException) {
                    Log.w("Shortcuts", e.detail) // the document closed, say
                }
            }
            true
        },
    ) { reader() }
    // endregion
}

// region tool-rail
/** Put it in a `Row`, beside a reader that takes the rest with `Modifier.weight(1f)`. */
@Composable
fun ToolRail(tools: ToolModel, ids: List<ToolId>) {
    val scope = rememberCoroutineScope()
    LaunchedEffect(tools) { tools.run() } // no ToolPicker does it here
    // Reading these draws the buttons again when they change.
    val active by tools.activeToolId.collectAsState()
    val usable by tools.usable.collectAsState()
    val submitting by tools.submitting.collectAsState()
    Column {
        for (id in ids) {
            key(id, active, usable, submitting) {
                TextButton(onClick = { scope.launch { tools.buttonTapped(id) } }, enabled = !tools.isDisabled(id)) {
                    Text(if (tools.isSelected(id)) "● ${toolLabel(id)}" else toolLabel(id))
                }
            }
        }
    }
}
// endregion

// region drag-tool
val RULER = ToolId("app-ruler")

/** Reports a line while it's drawn, in page space, or that it's gone. Register it as [PinHandler] is. */
class RulerHandler(
    private val onLine: (PageRef, from: Point, to: Point, isDone: Boolean) -> Unit,
    private val onGone: () -> Unit,
) : InteractionHandler {
    private var start: Pair<PageRef, Point>? = null
    private var end: Point? = null

    override fun enabledFor(tool: InteractionTool) = tool.id == RULER.value

    override fun onDown(sample: PointerSample): Boolean {
        val hit = sample.page ?: return false
        start = hit.page to hit.point
        end = hit.point
        return true
    }

    override fun onMove(sample: PointerSample) = report(sample, isDone = false)

    override fun onUp(sample: PointerSample) {
        report(sample, isDone = true)
        start = null
    }

    // The system took the touch away, so nothing was measured.
    override fun onCancel(sample: PointerSample) {
        if (start != null) onGone()
        start = null
    }

    private fun report(sample: PointerSample, isDone: Boolean) {
        val (page, from) = start ?: return
        // Between pages `page` is null, and on another page the point means something else.
        sample.page?.takeIf { it.page == page }?.let { end = it.point }
        onLine(page, from, end ?: from, isDone)
    }
}
// endregion

// region cursor
/** Shows the viewer's cursor over the reader. The tip of [pen] is 2 pixels from its left and 30 from its top. */
@Composable
fun Modifier.showsCursor(viewer: PdfViewer, interaction: InteractionCapability, pen: Bitmap): Modifier {
    val name by remember(interaction) { viewer.follow { interaction.cursor() } }.collectAsState("default")
    val penIcon = remember(pen) { PointerIcon(AndroidPointerIcon.create(pen, 2f, 30f)) }
    val icon = when (name) {
        "pen" -> penIcon
        "crosshair" -> PointerIcon.Crosshair
        "text" -> PointerIcon.Text
        "pointer" -> PointerIcon.Hand
        "copy" -> PointerIcon(AndroidPointerIcon.TYPE_COPY)
        "move" -> PointerIcon(AndroidPointerIcon.TYPE_ALL_SCROLL)
        "grab" -> PointerIcon(AndroidPointerIcon.TYPE_GRAB)
        "grabbing" -> PointerIcon(AndroidPointerIcon.TYPE_GRABBING)
        "zoom-in" -> PointerIcon(AndroidPointerIcon.TYPE_ZOOM_IN)
        "zoom-out" -> PointerIcon(AndroidPointerIcon.TYPE_ZOOM_OUT)
        "ns-resize" -> PointerIcon(AndroidPointerIcon.TYPE_VERTICAL_DOUBLE_ARROW)
        "ew-resize" -> PointerIcon(AndroidPointerIcon.TYPE_HORIZONTAL_DOUBLE_ARROW)
        "nesw-resize" -> PointerIcon(AndroidPointerIcon.TYPE_TOP_RIGHT_DIAGONAL_DOUBLE_ARROW)
        "nwse-resize" -> PointerIcon(AndroidPointerIcon.TYPE_TOP_LEFT_DIAGONAL_DOUBLE_ARROW)
        else -> PointerIcon.Default
    }
    return pointerHoverIcon(icon, overrideDescendants = true)
}
// endregion
