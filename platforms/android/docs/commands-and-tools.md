# Add commands, panels and tools

A command is one thing your app can do, with an id, a name, shortcuts and an answer to whether it can
run now. Toolbars, menus, a command palette and keyboard shortcuts can all show the same one, so they
always agree. [Use the standard commands](plugins.md#use-the-standard-commands) installs the
ready-made ones. This guide adds your own, builds controls from them, and covers the panels and tools
that usually sit beside them.

You need `commands()` in your config, plus `shell()` for panels and `interaction()` for tools. The
ready-made reader shows none of this: its bar has
[controls of its own](compose-reader.md#change-the-readers-controls).

## Add a command of your own

<!-- sample: CommandsAndTools.kt#define-command -->
```kotlin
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
```

Name commands `area:action`, as the standard ones are, so yours don't collide with a later built-in. `register` also takes a list and returns one
`Registration` that removes them all. If one of them fails, those before it stay.

`run` gets the document the command is for and whatever `args` its caller passed, as `argsJson`. The
viewer takes the command as finished when `run` returns, so suspend until the work is done.

The other parts of [`CommandHandler`] are state hooks. `enabled` says whether it can run now,
`active` whether it's on, `visible` whether to show it, and `iconAccent` gives colors for its icon. A
hook that throws counts as disabled, not active and hidden.

[`CommandHandler`]: https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/embedpdf/com.embedpdf/-command-handler/index.html

> Important: Hooks run on the viewer's own thread. Answer from values you already hold. A hook that
> waits for a call to the viewer stops the viewer for good.

Hooks are asked again only when the viewer's state changes. When their answer depends on your app,
put that state in `setAppState`, as `setReading` does. Every hook reads it as `appStateJson`, and
the change makes every command answer again. It holds one JSON value for all commands, so keep it
small, and pass every member each time: a call replaces the whole value.

There's no standard command to duplicate an annotation. This one belongs to one document and gets its `enabled` answer through the app state:

<!-- sample: CommandsAndTools.kt#duplicate-command -->
```kotlin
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
```

A command that arms one stamp works the same way. Its `active` answer is whether `stamps.armedAsset(document)` is that stamp, read again on each
`StampEventArmChanged`. For one button, [the stamp guide](stamps.md#show-a-picker) has a shorter way.

### Look one up

`commandIds()` lists every id, for a settings screen that turns commands off. `hasCommand(id)` checks one, `command(id)` gives its definition or `null`, and
`canExecute(id, document)` says whether it can run now. For an id nobody registered, `resolve(id)` is `null`, so a toolbar can leave that button out,
`canExecute` is `false`, and `execute` returns `CommandExecuteResultRejected` with the reason `NOT_FOUND`. An id that starts with `tool:` is the exception with the `INTERACTION` list: it's
there, but hidden, and `execute` answers `HIDDEN`.

Without the i18n plugin, the label is the `labelKey` itself. With it,
[add a string](appearance.md#choose-the-languages) for the command's id or for that key in your fallback
language, or the label is the command's id. For a label with a value in it, such as "Close 3 files",
register the command again with the new `labelKey` and `replace = true`.

An icon is only a name. The packages have no artwork for commands, so map the names to drawables of
your own. The standard commands use `zoom-in`, `zoom-out`, `fit-width`, `fit-page`, `next-page`,
`previous-page`, `first-page`, `last-page`, `rotate-clockwise`, `rotate-counterclockwise`, `copy`,
`delete`, `undo`, `redo`, `download` and `print`, and a tool's command uses the tool's id.
`document:print` never runs on Android: the library has no printer, so replace it with your own.

## Replace a built-in command

Register a command under an id that's taken, with `replace = true`. Without it, `register` throws
`conflict`.

<!-- sample: CommandsAndTools.kt#replace-command -->
```kotlin
val registration = viewer.commands().register(
    id = "document:download",
    labelKey = "Save to my library",
    icon = "download",
    shortcuts = listOf("Mod+S"),
    categories = listOf("document"),
    replace = true,
) { context -> context.documentId?.let { upload(it) } }
// registration.unregister() brings the built-in command back.
```

`unregister()` brings back a standard command. A command you registered yourself and then replaced is
gone. Yours starts from nothing: it loses the built-in's permission check, so add an `enabled` hook
that has one. To keep the built-in's translated name, use its key as your `labelKey`, here
`commands.document.download`.

## Say why a command can't run

A command is off for one of three reasons that last, or because it can't run right now, as undo with
nothing to undo.

| `CommandRefusalReason` | Why | What it looks like |
|---|---|---|
| `TURNED_OFF` | your app [switched it off](#turn-features-off) | hidden |
| `NOT_ALLOWED` | the document's permissions forbid it | hidden, or disabled with `NotAllowedMode.DISABLE` |
| `LOCKED` | something else holds the setting it changes | disabled, with the reason |

<!-- sample: CommandsAndTools.kt#refusal -->
```kotlin
val refusal = viewer.commands().refusal("document:download", document)
return refusal?.message // "Download isn't allowed", say. null when it may run, or just can't right now.
```

A [`ResolvedCommand`](#build-a-toolbar) carries the same sentence as `disabledReason` while it's
shown disabled for one of the last two reasons. A locked command shows disabled whatever `notAllowed` says, and its `active` hook is still asked, so the
current choice stays marked.

Only `document:download`, `document:print` and, from the `RENDER` list, `tool:snapshot` report `NOT_ALLOWED`, and
`document:print` always does for an open document, unless you replace it. The others are just disabled. A command of
yours can't declare the permission it needs either. Read it with [`viewer.allows`](permissions.md)
when the document opens, keep the answer, and return it from `enabled`. Use `locked` when you want a
sentence with it:

<!-- sample: CommandsAndTools.kt#guarded-command -->
```kotlin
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
```

`reasonKey` is a key in your translations. Leave it out for "Publish can't be changed in this
document".

## Turn features off

A category covers a group of commands. The standard ones are `zoom`, `page`, `view`, `tool`,
`selection`, `annotation`, `history`, `snapshot` and `document`. You can nest your own with dots:
turning off `app` also turns off `app.reading`. `snapshot` covers copying, saving and clearing a picture
that's been taken. The tool that takes one is in `tool`, so turn off `tool:snapshot` by its id too.

<!-- sample: CommandsAndTools.kt#turn-off -->
```kotlin
val commands = viewer.commands()
commands.updateSettings(
    CommandsSettingsPatch(
        disabledCategories = listOf("history", "snapshot"),
        disabledCommands = listOf("document:print", "tool:snapshot"),
        notAllowed = NotAllowedMode.DISABLE, // show what the PDF forbids as disabled, with the reason
    ),
)
commands.enableCategory("history") // and back on, while the app runs
```

`enableCommand(id)` turns one command on again. It stays off while one of its categories is off. `disabledCategories()`, `disabledCommands()`,
`isCategoryDisabled(category)` and `isCommandDisabled(id)` read back what's off.

The config has no field for this, so call it right after `viewer.start()`. The change reaches every
open document. It hides the commands and stops `execute`, and nothing more: a direct call to
`viewer.history(document).undo()` still works. To forbid something, use the
[viewer's scope](permissions.md).

## Build a toolbar

The viewer sends no event when a command's state changes. Read the commands again after each state
revision:

<!-- sample: CommandsAndTools.kt#remember-commands -->
```kotlin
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
```

A scroll is a revision too, so this reads the list often. Collect it once, high in your screen, and
pass it down.

<!-- sample: CommandsAndTools.kt#command-toolbar -->
```kotlin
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
```

`execute` returns `CommandExecuteResultRejected` for a command that's hidden or disabled, and throws
the error of one that fails.

The row doesn't fold when the window is narrow: nothing here moves items into a menu for you. Put it in a
`Modifier.horizontalScroll`, or measure it with `BoxWithConstraints`, show the few commands people use most,
and list the rest under a "More" button. The same `ResolvedCommand` draws both, so they stay in step. Drop the labels before you move anything: draw the icon alone,
with `label` as its content description. A group that belongs together, such as the shapes, folds into one button that opens a `DropdownMenu`.

The text buttons in these samples are smaller than a finger needs. Give each `Modifier.minimumInteractiveComponentSize()` or a height of 48 dp. For a
long press or a mouse, a tooltip can hold the label, the shortcut with `Mod` written as `Ctrl`, and the `disabledReason`. Set that reason as the button's
`stateDescription` too, so TalkBack says why it's off. Announce a command as a toggle only when its `pressable` is `true`: use `Modifier.toggleable` with `active`
then, so TalkBack says whether it's on.

### Add a command palette

`search` finds the visible commands whose name or id contains the text, in the order they were
added. An empty text finds all of them.

<!-- sample: CommandsAndTools.kt#palette -->
```kotlin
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
```

### Watch what runs

<!-- sample: CommandsAndTools.kt#command-events -->
```kotlin
val commands = viewer.commands()
launch {
    commands.observeEvents().collect { event ->
        when (event) {
            is CommandsEventExecuted -> println("ran ${event.event.commandId}")
            is CommandsEventExecutionFailed -> println("${event.event.commandId}: ${event.event.error}")
        }
    }
}
```

Both events come from `execute`, whoever calls it, and carry the `documentId` the command ran for. The executed one also has the caller's arguments, as `argsJson`. A
refused command sends none.

## Run commands from a hardware keyboard

The packages bind no keys. A shortcut such as `Mod+Shift+R` is text until you compare it with a key
press. `Mod` is Ctrl on Android, which `isMac = false` says.

A shortcut is written as modifiers and one key, joined with `+`. The modifiers are `Mod`, `Ctrl`, `Meta`, `Alt` and `Shift`. The key is a
character, or a name such as `ArrowLeft`, `Home`, `PageDown`, `Enter`, `Escape`, `Delete` or `NumpadAdd`. An
unknown modifier makes `register` throw. A misspelled key doesn't: it just never matches.

Turn each press into the names shortcuts
use:

<!-- sample: CommandsAndTools.kt#key-stroke -->
```kotlin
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
```

Then ask which command it names:

<!-- sample: CommandsAndTools.kt#shortcuts -->
```kotlin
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
```

When several commands share a key, the first one that can run now wins, in the order they were registered. The standard
commands always come before yours, so yours gets a shared key only while the standard one can't run. To take the key for
good, [turn the standard command off](#turn-features-off) or
[register yours under its id](#replace-a-built-in-command). A command that's turned off, not
allowed or locked still matches, with its `refusal`, so you can say why nothing happened. To stay
silent about a command you turned off yourself, skip the message when `refusal.reason` is
`CommandRefusalReason.TURNED_OFF`.

If you do catch keys before a text field, pass `inTextField = true` while it has the focus. No
command matches then: neither the standard commands nor yours can ask for keys in a text field.

With two readers on screen, wrap each in a box like this with a `FocusRequester` of its own, and call `viewer.setActive(document)` when it gets the focus. `matchStroke` takes no
document and judges by the active one, and so does an `execute` without a document.

The standard commands use Escape only to put a stamp away and to clear a snapshot. This drops a drag or a shape that's begun, and then goes back to the default tool:

<!-- sample: CommandsAndTools.kt#escape -->
```kotlin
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
```

For a help sheet, list the shortcuts:

<!-- sample: CommandsAndTools.kt#shortcut-help -->
```kotlin
val commands = viewer.commands()
return commands.shortcuts().mapNotNull { binding ->
    val command = commands.resolve(binding.commandId)?.takeIf { it.visible } ?: return@mapNotNull null
    command.label to binding.shortcut.replace("Mod", "Ctrl")
}
```

### Move through the reader with Tab

`PdfReader` sets no order of its own, so Tab moves as Compose lays the controls out. Under 600 dp wide that's the panel toggles, the search and its buttons, the
form fields, the tools, and undo and redo. From 600 dp the search comes first, then the toggles and the open side panel. Buttons that are off are passed over, and
Shift+Tab goes back.

The pages never take the focus, and no key scrolls them until you add one, as above. With `FORMS` the fields do take it, and Space or Enter works a field. In a
one-line editor Tab writes the text and goes on to the next field, and in a multiline one it types a tab.

A keyboard alone isn't enough for a long form. A focused field shows no mark, the pages don't scroll to it, and after Space or Enter on a checkbox, a radio
button or a dropdown the focus is gone: the next Tab starts at the top of the window.

## Open panels by name

The shell plugin remembers which panels and menus are open in each document. It draws nothing. Use it
when commands should open your panels, or when several places in your app need to know what's open.
For one panel with one button, a `mutableStateOf` is simpler. `PdfReader`'s own panels don't follow
it.

Give a command a `panel`, a `modal` or a `menu` instead of a `run`, and running it opens or closes
that. The command is `active` while it's open.

<!-- sample: CommandsAndTools.kt#panel-command -->
```kotlin
val registration = viewer.commands().register(
    CommandDefinition(
        id = "app:notes",
        labelKey = "Notes",
        shortcuts = listOf("Mod+Shift+N"),
        // Opening it closes the other "side" panel, and asks for the cursor.
        panel = CommandPanel(id = "notes", exclusive = "side", focus = true),
    ),
)
```

Panels opened with the same `exclusive` name replace each other, so "side" allows one side panel at a
time. One with another name, or with none, stays open beside the others: use `left` and `right` for a panel on each side. The host below draws only `side`, so
draw the rest too. A second run of the command closes the panel, also with `focus = true`. To put the cursor back in an open panel instead, give the command
a `run` that raises a counter in your app. A `modal` replaces any other modal. Your screen follows the shell and draws what's open:

<!-- sample: CommandsAndTools.kt#panel-host -->
```kotlin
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
```

To have a panel open from the start, call `viewer.shell(document).open("notes", exclusive = "side")`
after you open the document. `ShellCapability.open` can't ask for the cursor. Only a command's
`CommandPanel(focus = true)` can, so run the command when you want the keyboard up.

`close("notes")` closes a panel, `toggle("notes", exclusive = "side")` opens or closes it, and `closeAll()` closes every panel of the document and leaves menus
open. `isOpen(id)` and `surface(id)` answer for one panel. `surface` is `null` for one that was never opened. The shell belongs to a document, so keep the
panels of an empty screen in state of your own.

### Open a panel at one item

`propsJson` carries what the panel should show, as a JSON object:

<!-- sample: CommandsAndTools.kt#panel-props -->
```kotlin
val shell = viewer.shell(document)
shell.open("comments", exclusive = "side", propsJson = JSONObject().put("thread", threadId).toString())
// The panel is open already: change what it shows without reopening it.
shell.updateProps("comments", JSONObject().put("thread", threadId).put("reply", true).toString())
```

### Remember the layout

<!-- sample: CommandsAndTools.kt#panel-layout -->
```kotlin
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
```

`snapshot()` holds panels, menus and props. It leaves out the requests for the cursor. Applying one
replaces everything that's open.

### Track menus

`openMenu`, `closeMenu` and `toggleMenu` do the same for menus you draw yourself, and several can be
open at once. `openMenus()` lists them with the topmost last. Call `closeAllMenus()` for a tap outside.
A Compose `DropdownMenu` keeps its own state and needs none of this.

`observeEvents()` reports each change once:

| Event | When |
|---|---|
| `ShellEventSurfaceOpened` | a panel or dialog opened, with its props |
| `ShellEventSurfaceClosed` | it closed, also when another one replaced it |
| `ShellEventMenuOpened`, `ShellEventMenuClosed` | a menu opened or closed |

## Choose tools

A tool decides what a touch on the page does. The viewer has these before any other plugin adds its
own:

| Tool | A drag | Also |
|---|---|---|
| `ToolId.POINTER` | selects text, once [it's read](#get-the-text-ready-for-a-tool) | selects annotations, fills forms, follows links |
| `ToolId.PAN` | scrolls | moves annotations, fills forms, follows links |
| `ToolId.ZOOM` | nothing: [drive it yourself](viewing.md#zoom-to-an-area) | none of these |
| `ToolId.SNAPSHOT` | takes a picture of an area | comes with the render plugin |

In `StageReader` and `PdfReader` a drag under the default tool always scrolls instead, and form fields
take touches only under that tool: see
[Know what a touch does](compose-reader.md#know-what-a-touch-does).

Each document has its own active tool, so switching tabs doesn't carry it over. Disable the button of
a tool the user can't use with `canUseTool(id)`. `activateTool` doesn't check: the tool becomes active
and its gestures are refused. [`ToolPicker`](compose-reader.md#compose-the-pieces) does this for you.

`tools()` lists the document's tools, for a menu built from what's installed, and `tool(id)` returns one or `null`. `defaultToolId()` is the tool the document
falls back to, `POINTER` unless the settings name another.

`ToolPicker` wraps its chips in rows. For a column beside the pages, draw buttons of your own over the same model:

<!-- sample: CommandsAndTools.kt#tool-rail -->
```kotlin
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
```

### Group tools by mode

`ToolPicker` shows the tools you pass, so a mode is a list:

<!-- sample: CommandsAndTools.kt#tool-modes -->
```kotlin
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
```

`PdfReader` takes such a list as its `tools` parameter and follows it when it changes.

### Get the text ready for a tool

A tool that works on text, such as `HIGHLIGHT`, `REDACT` or a `POINTER` that isn't the default, needs the page's
text in memory when the drag starts. The readers don't read it for you. Until it's there, the first drag with
`HIGHLIGHT` on a page makes nothing, `REDACT` always draws a box, and `POINTER` doesn't select. So read the
text of each page that comes on screen, with this in the reader's
[`pageOverlay`](compose-reader.md#draw-over-a-page-and-take-its-touches):

<!-- sample: CommandsAndTools.kt#warm-text -->
```kotlin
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
```

It needs the `selection` plugin, which the reader's `SELECTION` feature installs, and costs one read per page. A
long press under the default tool reads the text by itself.

### Hold a tool for a moment

`pushTool` switches and remembers the tool from before, and `popTool` goes back to it. Hold Space to
pan, in a reader with `TOOLS` or your own [scroll handler](compose-reader.md#compose-the-pieces):

<!-- sample: CommandsAndTools.kt#hold-tool -->
```kotlin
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
```

The keys arrive only while something inside has the focus, as in
[the shortcut sample](#run-commands-from-a-hardware-keyboard). `activateTool` forgets the remembered
tools, and `activateDefaultTool()` does too.

### Start in another tool

<!-- sample: CommandsAndTools.kt#default-tool -->
```kotlin
val interaction = viewer.interaction(document)
interaction.updateSettings(InteractionSettingsPatch(defaultTool = ToolId.PAN.value))
interaction.activateDefaultTool() // this document is open already; later ones start in it
```

The setting belongs to the viewer, but you reach it through a document, so the first one needs the
second call. `resetSettings()` goes back to `POINTER`.

The readers scroll with a drag under the default tool, whichever it is, and send it to any other tool.
So with `PAN` as the default, `PAN` no longer moves or resizes annotations, and a drag under `POINTER`
selects text instead of scrolling, once [the page's text is read](#get-the-text-ready-for-a-tool).

### Make a tool of your own

A tool is an id with a list of what it leaves switched on. What it does comes from a handler. This one
drops a pin where you tap:

<!-- sample: CommandsAndTools.kt#own-tool -->
```kotlin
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
```

`enables` names what else stays live: `text-select`, `scroll`, `annotation-edit`, `form-fill` and
`link-nav` are the ones the built-in tools use most. An empty list gives your handler the touch with
nothing in the way. While the tool is active one finger scrolls only from the space between pages, and a drag
that starts on a page drops the pin where it lifts. Without `TOOLS` in the reader, even that needs the stage's
[scroll handler](compose-reader.md#compose-the-pieces). A tool's id stays active after you unregister it, so
call `activateDefaultTool()` first, then unregister the tool and its handler. The Android readers ignore a tool's `touch`. A higher `priority` is asked first. The handler
runs on the viewer's thread, so return quickly, don't wait for a viewer call in it, and
[let no exception out](concepts.md#errors). Pass a
`ToolPermission` to `registerTool` when only some users may have it. An id that's taken throws `CONFLICT` unless you pass `replace = true`.

For a tool you drag with, such as a ruler, follow the moves too:

<!-- sample: CommandsAndTools.kt#drag-tool -->
```kotlin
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
```

A handler can also override `onHover`, for a pointer that moves with no button down. The readers send only presses, so it runs only when your app sends the moves with
`dispatchPointer` and `PointerPhase.MOVE`, as [the hover card](viewing.md#show-a-card-on-hover) does.

The tool belongs to one document: add it after each open. With the `INTERACTION` list of
[standard commands](plugins.md#use-the-standard-commands), it gets a `tool:app-pin` command as well. To give that one a label and a shortcut, register a command
under the same id with `replace = true`, a `run` that calls `activateTool`, and an `active` hook that reads your app state.

### Read the cursor

Tools and links set a cursor for a mouse or a stylus, as a CSS name such as `crosshair`. `cursor()`
returns the current one, `setToolCursor` replaces a tool's, and `claimCursor` overrides it while the
pointer is over something of yours. The readers don't show it. To do that, map the names to a
`PointerIcon` and use `Modifier.pointerHoverIcon`:

<!-- sample: CommandsAndTools.kt#cursor -->
```kotlin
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
```

The names are `default`, `crosshair`, `text`, `pointer`, `copy`, `move`, `grab`, `grabbing`, `zoom-in`, `zoom-out`, `ns-resize`, `ew-resize`, `nesw-resize` and
`nwse-resize`. The cursor changes with what's under the pointer, once your app sends the mouse's moves too, as [the hover card](viewing.md#show-a-card-on-hover) does. Without them it
follows only the tool and the presses. Over a selected annotation and its handles it's `move` or a resize cursor, and over text it's `text`. While
a polygon, polyline, callout or distance waits for its next click, the tool's cursor stays, over other annotations too.

`"pen"` is a name of your own. `interaction.setToolCursor(ToolId.INK, mapOf("crosshair" to "pen"))` puts it in place of the tool's `crosshair`, and `null` brings the
tool's own back. A picture in the ink's color has to be made again when the tool's defaults change.

### Watch tools and gestures

<!-- sample: CommandsAndTools.kt#tool-events -->
```kotlin
val interaction = viewer.interaction(document)
launch {
    interaction.observeEvents().collect { event ->
        if (event is InteractionEventToolChanged) println("${event.event.previousToolId} -> ${event.event.toolId}")
    }
}
```

| Event | When |
|---|---|
| `InteractionEventToolChanged` | a tool became active, also when it already was |
| `InteractionEventGestureStarted` | a handler took a touch |
| `InteractionEventGestureEnded`, `InteractionEventGestureCancelled` | it lifted, or the system took it away |
| `InteractionEventCursorChanged` | the cursor changed |

The gesture events carry the `toolId`, the `pointerType` and the `page` it began on, `null` between pages.
