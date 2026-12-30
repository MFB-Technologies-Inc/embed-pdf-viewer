# Configure plugins

Choose plugins before starting `PdfViewer`. You get a typed capability for each feature you
enable. For the ready-made reader, `PdfReaderModel` chooses the plugins its features need.
Add more through its `configure` block. See the [Compose reader guide](compose-reader.md).

## Build a viewer config

Create `config` for your viewer by chaining [`ViewerConfigBuilder`] calls. Each call returns
a changed copy. The pointer hub from `interaction()` serves selection, links, annotations,
and forms; see [The pointer hub](#the-pointer-hub).

[`ViewerConfigBuilder`]: https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/embedpdf/com.embedpdf/-viewer-config-builder/index.html

<!-- sample: Plugins.kt#builder -->
```kotlin
// Each call returns a changed copy; a plugin you don't name is left out.
val config = ViewerConfigBuilder()
    .render(RenderConfig())
    .stage(StageConfig())
    .interaction() // the pointer hub selection, links, annotations and forms need
    .selection()
    .annotation()
    .search(SearchConfig())
    .history()
    .build()
```

You can build a shorter `config` in a `viewerConfig` block, or use the `ViewerConfig`
constructor with named arguments.

<!-- sample: Plugins.kt#block -->
```kotlin
val config = viewerConfig { interaction().selection().search(SearchConfig()) }
```

Use named arguments for `config` when you already have the settings you want to pass.

<!-- sample: Plugins.kt#arguments -->
```kotlin
val config = ViewerConfig(render = RenderConfig(), search = SearchConfig(), history = true)
```

This reader sets several things at once. Its config has pages side by side, and the two colors follow when a document is ready, because `SearchConfig` has no colors and
a tool's color goes into the config only as JSON:

<!-- sample: Plugins.kt#configured-reader -->
```kotlin
/** Keep it in a ViewModel, as in the quick start. */
fun twoPageReader(scope: CoroutineScope) = PdfReaderModel(
    features = PdfReaderModel.Feature.entries.toSet() - PdfReaderModel.Feature.FORMS,
    configure = {
        it.stage(StageConfig(settings = StageSettingsPatch(spread = StageSpreadMode.ODD, zoom = ZoomSpecMode(ZoomMode.FIT_WIDTH))))
            .history()
    },
    actionScope = scope,
)

/** Call it from a `LaunchedEffect` keyed by the ready session. */
suspend fun setColors(session: PdfReaderModel.Session) {
    session.viewer.search(session.document).updateSettings(
        SearchSettingsPatch(highlight = SearchHighlightPatch(color = "#c4b5fd", activeColor = "#7c3aed")),
    )
    session.viewer.annotations(session.document).tools.updateDefaults(
        HighlightAnnotationPatch(color = AnnotationColor("#a7f3d0")),
        ToolId.HIGHLIGHT,
    )
}
```

## Reach a capability

In a suspend function, pass your started `viewer` and open `document`. When a plugin is absent
from the config, its accessor throws `PdfException.Code.UNSUPPORTED`, including for a tab
that's still loading or already closed.

<!-- sample: Plugins.kt#accessors -->
```kotlin
// Most capabilities belong to one document. A plugin missing from the config throws `unsupported`.
return try {
    viewer.search(document)
} catch (e: PdfException) {
    if (e.code == PdfException.Code.UNSUPPORTED) null else throw e
}
```

An accessor has its plugin's name in camel case, such as `viewer.pageEdit(document)`. Four are
plural: `annotations`, `attachments`, `signatures` and `stamps`. The capabilities of `stamps()`,
`commands()`, `i18n()`, `viewManager()` and `feedback()` belong to the whole viewer, so those
accessors take no document.

A task entry point wraps a capability for the operation you want. In a suspend function, use
the started `viewer` with `interaction` and annotation tools installed, and pass the open
`document` to reach its tool switcher. Use `pageNavigator` and `pageZoom` to control the stage.

<!-- sample: Plugins.kt#task-entry-points -->
```kotlin
// pageNavigator, pageZoom and toolSwitcher name what you want to do and forward to a capability.
val tools = viewer.toolSwitcher(document)
if (tools.hasTool(ToolId.INK)) tools.activateTool(ToolId.INK)
```

The entry points forward to a capability, and every member has that member's name, parameters and
errors. `PageNavigator.stage`, `PageZoom.stage` and `ToolSwitcher.interaction` hand back the whole
capability for everything else.

## The pointer hub

The interaction plugin, `interaction()`, is each document's pointer hub. It owns the active tool
and sends every touch to the plugins that handle one, which is why selection, link, annotation,
form and measurement need it. `InteractionCapability` is its capability, and the guides and KDoc
call it the hub.

## What each plugin gives you

| Plugin | What it gives you | Guide |
|---|---|---|
| `render` | Pictures of pages, thumbnails and snapshots | [Render a page yourself](viewing.md#render-a-page-yourself) |
| `stage` | A view of many pages that scrolls, zooms and turns | [Move around](viewing.md) |
| `interaction` | The active tool, and touches sent to whatever handles them | [Choose tools](commands-and-tools.md#choose-tools) |
| `selection` | Selecting and copying text | [Text](text.md) |
| `search` | Finding text | [Text](text.md) |
| `link` | Finding and following links | [Links and actions](links-and-actions.md) |
| `annotation` | Highlights, shapes, ink, text boxes, notes and comments | [Annotations](annotations.md) |
| `stamp` | Libraries of stamps to place | [Use stamps](stamps.md) |
| `measurement` | Scales, distances and areas | [Measure on a page](measurements.md) |
| `redaction` | Removing content for good | [Redact content](redaction.md) |
| `form` | Filling in and building forms | [Forms](forms-and-signatures.md), [Build forms](build-forms.md) |
| `signature` | Signing, and checking signatures | [Signatures](signatures.md) |
| `page-edit` | Turning, moving, inserting, removing and extracting pages | [Document structure](document-structure.md) |
| `outline` | The bookmarks | [Document structure](document-structure.md) |
| `attachment` | Files inside the PDF | [Attachments](document-structure.md#read-and-add-attachments) |
| `metadata` | The title, the author and the other properties | [Metadata](document-structure.md#update-metadata) |
| `history` | Undo and redo | [Undo a change](document-structure.md#undo-a-change) |
| `view-manager` | Which documents are open in which pane | [Tabs](tabs.md) |
| `commands` | Actions with an id, a label, a state and a shortcut | [Commands](commands-and-tools.md) |
| `shell` | Which of your panels and menus are open | [Open panels by name](commands-and-tools.md#open-panels-by-name) |
| `i18n` | Command labels, and your own words, in several languages | [Languages](appearance.md#choose-the-languages) |
| `actions` | What a PDF's buttons, links and scripts do | [Links and actions](links-and-actions.md) |
| `feedback` | Haptics | [Add haptics](compose-reader.md#add-haptics) |

Opening, saving and [sync](sync.md) belong to the viewer itself and need no plugin.

## Plugin settings

| Plugin | `PdfReaderModel` feature | Kotlin | `ViewerConfig` |
|---|---|---|---|
| `metadata` | none | `MetadataCapability` | `metadata = true` |
| `search` | `SEARCH` | `SearchCapability`, `SearchModel`, `SearchBar`, `SearchHighlightOverlay` | `search = SearchConfig()` |
| `render` | every reader | `RenderCapability`, `PageImageView`, `TiledPageModel`, `TiledPageImage`, `ThumbnailModel`, `ThumbnailStrip` | `render = RenderConfig()` |
| `interaction` | `SELECTION`, `TOOLS`, `LINKS`, `FORMS` | `InteractionCapability`, `ToolModel`, `ToolPicker` | `interaction = true` |
| `feedback` | none | `FeedbackCapability`, `HapticFeedback` | `feedback = FeedbackConfig(HapticFeedback(view))` |
| `stage` | every reader | `StageCapability`, `StageReaderModel`, `StageReader` | `stage = StageConfig()` |
| `selection` | `SELECTION` | `SelectionCapability`, `TextSelectionModel`, `TextSelectionOverlay` | `interaction = true, selection = true` |
| `link` | `LINKS` | `LinkCapability` | `interaction = true, link = true` |
| `annotation` | `TOOLS` | `AnnotationCapability`, `AnnotationModel`, `AnnotationOverlayModel`, `AnnotationOverlay` | `interaction = true, annotation = ""` |
| `history` | none | `HistoryCapability`, `HistoryModel`, `HistoryControls` | `history = true` |
| `outline` | none | `OutlineCapability`, `OutlineModel`, `OutlinePanel` | `outline = true` |
| `attachment` | none | `AttachmentCapability`, `AttachmentModel`, `AttachmentPanel` | `attachment = true` |
| `form` | `FORMS` | `FormCapability`, `FormLayerModel`, `FormLayer` | `interaction = true, form = FormConfig()` |
| `redaction` | none | `RedactionCapability` | `interaction = true, annotation = "", redaction = RedactionConfig()` (with `selection = true` for the redact tool) |
| `measurement` | none | `MeasurementCapability` | `interaction = true, annotation = "", measurement = MeasurementConfig()` |
| `stamp` | none | `StampCapability`, `FileStampLibraryStore` | `stamp = StampConfig()` (with `interaction = true, annotation = ""` to place) |
| `page-edit` | none | `PageEditCapability` | `pageEdit = true` |
| `view-manager` | none | `ViewManagerCapability` | `viewManager = true` |
| `shell` | none | `ShellCapability` | `shell = true` |
| `i18n` | none | `I18nCapability`, `AssetLocaleLoader` | `i18n = I18nConfig(...)` with `AssetLocaleLoader(context.assets)` as its loader |
| `commands` | none | `CommandsCapability`, `CommandHandler` | `commands = true` |
| `actions` | none | `ActionsCapability`, `JavaScriptSandboxEngineFactory` (`embedpdf-javascript`) | `actions = ActionsConfig.forCurrentTimeZone(javascript = ActionsJavaScriptConfig(enabled = true, engine = JavaScriptSandboxEngineFactory(context)))` |
| `signature` | `FORMS` | `SignatureCapability`, `AndroidKeyStoreSigner`, `TrustAnchors`, `HttpSignatureTransport` | `interaction = true, form = FormConfig(), signature = SignatureConfig()` |

A feature installs its plugins and makes their models in the ready session: `search`,
`selection`, `tools`, `overlay` (with `TOOLS`) and `form`. For a plugin no feature installs, add it in the model's
`configure`. `PdfReader` then shows the outline, attachment and history views itself. For any
other plugin, make its model from `session.viewer`, as the
[Compose reader guide](compose-reader.md#compose-the-pieces) does for thumbnails.

Creating the viewer throws when a plugin another one needs is missing. The table's last column
lists what each needs. Installed alongside, some plugins use each other without needing to:
annotation uses selection for markup from selected text and history for undo, outline uses stage,
actions, link, selection and i18n, and attachment uses annotation and stage.

Some plugins call back into your app through an interface you implement, or through one the
package ships:

| Plugin | Your app provides |
|---|---|
| `interaction` | an `InteractionHandler`, for touches of your own |
| `feedback` | `HapticFeedback` or your own provider |
| `stage` | a `StageInitialViewProvider`, to choose where a document opens |
| `annotation` | a file picker, with `annotations.setFilePicker`, for the tools that place a file |
| `form` | a `FormFocusTarget`, for an editor of your own |
| `stamp` | `FileStampLibraryStore` or your own store |
| `i18n` | `AssetLocaleLoader` or your own loader |
| `commands` | a `CommandHandler` per command, and a `StandardCommandsPlatform` |
| `actions` | an `ActionUiHandler` for web links, alerts and print, an `ActionSubmitHandler` for forms, an action executor, and a script engine factory. See [Links and actions](links-and-actions.md) |
| `signature` | a signer, trust anchors and a signature transport |

> Note: The facade targets Kotlin callers. Its API can surface generated `uniffi.*` types
> through typealiases. The supported API is `com.embedpdf.*`. An engine change can rename a
> generated type without notice.

The annotation tools that work on text, such as `HIGHLIGHT`, `UNDERLINE` and `REDACT`, need `selection`.
Without it they aren't registered, and activating one throws `NOT_FOUND`.

Some calls need a second plugin and throw `UNSUPPORTED` when it is absent.
`RedactionCapability.markSelection()` needs `selection` and `markMatches()` needs `search`.
`StageCapability.registerScrollHandler()` needs `interaction`. For a free signature mark,
`SignatureCapability.place()` needs `stamp` for a stamp asset or `annotation` for source
artwork. Stamp placement itself needs `annotation`. Without it, `canPlace` returns false
and placement throws `PERMISSION_DENIED`.

> Note: There's no call that prints a document or flattens annotations and form fields into the
> page. `PageEditCapability.extract` copies pages with their annotations still editable.
> `DocumentPermission.PRINT` and the flattened download permission exist because the engine checks
> them. To print, hand the saved bytes to a print adapter of your own.

## Use the standard commands

The commands plugin can install ready-made commands for the other plugins' actions, for your menus
and toolbars. They need the clipboard and somewhere to put a file from your app.

<!-- sample: Plugins.kt#commands-platform -->
```kotlin
class AppCommandsPlatform(
    private val context: Context,
    // Shows a save dialog, say. Runs on the main thread.
    private val onSaveFile: (bytes: ByteArray, fileName: String, contentType: String) -> Unit,
) : StandardCommandsPlatform {
    // The viewer calls these on its own thread.
    private val main = Handler(Looper.getMainLooper())

    override fun saveFile(bytes: ByteArray, fileName: String, contentType: String) {
        main.post { onSaveFile(bytes, fileName, contentType) }
    }

    override fun copyText(text: String, completion: StandardCommandCompletion) {
        main.post {
            try {
                val clipboard = context.getSystemService(ClipboardManager::class.java)
                clipboard.setPrimaryClip(ClipData.newPlainText("PDF text", text))
                completion.finish()
            } catch (e: Throwable) {
                completion.fail(e)
            }
        }
    }

    // Only snapshot:copy calls this, from the RENDER list.
    override fun copyImage(png: ByteArray, completion: StandardCommandCompletion) {
        thread(name = "copy") {
            try {
                val file = File(context.cacheDir, "shared/snapshot.png")
                file.parentFile?.mkdirs()
                file.writeBytes(png)
                val uri = FileProvider.getUriForFile(context, "${context.packageName}.files", file)
                val clipboard = context.getSystemService(ClipboardManager::class.java)
                clipboard.setPrimaryClip(ClipData.newUri(context.contentResolver, "Snapshot", uri))
                completion.finish()
            } catch (e: Throwable) {
                completion.fail(e)
            }
        }
    }
}
```

`saveFile` gets the document as a PDF from `document:download`, and a picture of part of a page from
`snapshot:save`. Look at `contentType` before you store the bytes as the document: it's
`application/pdf` for the first and `image/png` for the second. Nothing says which document they came
from, so with several open, save from your own code with `viewer.save(document)` instead. The `fileName` is the document's name with `.pdf` added when it's missing, or
`document.pdf` without a name. A snapshot's is the name without `.pdf` and the page number, such as `Report p2.png`. `saveFile` also
can't report a failure. The command counts as done once it returns, so tell the user yourself when your
write fails.

`copyImage` shares the picture through the `FileProvider` from [Share or print a copy](opening-and-saving.md#share-or-print-a-copy), since the clipboard holds an address and not the
picture.

Name the lists you want beside `commands()`, and pass your `platform` to the viewer.

<!-- sample: Plugins.kt#standard-commands -->
```kotlin
val viewer = PdfViewer(
    ViewerConfigBuilder()
        .stage(StageConfig())
        .interaction()
        .selection()
        .history()
        .commands()
        // Name only the lists whose plugins you install.
        .standardCommands(
            listOf(
                StandardCommandList.STAGE,
                StandardCommandList.SELECTION,
                StandardCommandList.HISTORY,
                StandardCommandList.DOCUMENT,
            ),
        ),
)
viewer.setCommandsPlatform(platform)
```

| List | Commands |
|---|---|
| `STAGE` | `zoom:in`, `zoom:out`, `zoom:fit-width`, `zoom:fit-page`, `page:next`, `page:previous`, `page:first`, `page:last`, `view:rotate-clockwise`, `view:rotate-counterclockwise`. The Compose readers [don't turn the pictures of the pages](viewing.md#turn-the-view) |
| `INTERACTION` | `tool:pointer`, `tool:pan`, `tool:zoom`, and `tool:<id>` for every other registered tool |
| `SELECTION` | `selection:copy` |
| `ANNOTATION` | `annotation:delete`, and `annotation:disarm-stamp`, which puts away a stamp that waits to be placed |
| `HISTORY` | `history:undo`, `history:redo` |
| `RENDER` | `tool:snapshot`, `snapshot:copy`, `snapshot:save`, `snapshot:clear` |
| `DOCUMENT` | `document:download`, `document:print` |

Each is enabled only when it can do something: copy with a selection, `annotation:delete` with a selection the user may delete, undo and redo with a step to take, the
snapshot commands with a snapshot, and the page commands and zoom in or out with another page or step in that direction. Fit
and rotate need only an open document.

A list doesn't install its plugin. Without the plugin its commands are there, but disabled or
hidden. `document:print` never prints, because printing isn't implemented. For an open document
it's hidden by default, and shows disabled when the `notAllowed` command setting is `DISABLE`. With
no document, or one that's still loading, locked or failed, it can still show, and running it on
such a document throws `not-ready`. Leave it out of your menus by its id.

These come with a shortcut, once your app [passes its key presses on](commands-and-tools.md#run-commands-from-a-hardware-keyboard).
`Mod` is Ctrl:

| Command | Shortcut |
|---|---|
| `zoom:in` | `Mod+=`, `Mod+NumpadAdd` |
| `zoom:out` | `Mod+-`, `Mod+NumpadSubtract` |
| `page:next`, `page:previous`, `page:first`, `page:last` | `ArrowRight`, `ArrowLeft`, `Home`, `End` |
| `tool:pointer`, `tool:pan`, `tool:zoom` | `V`, `H`, `Z` |
| `selection:copy`, `snapshot:copy` | `Mod+C` |
| `annotation:delete` | `Delete`, `Backspace` |
| `annotation:disarm-stamp`, `snapshot:clear` | `Escape` |
| `history:undo` | `Mod+Z` |
| `history:redo` | `Mod+Shift+Z`, `Mod+Y` |
| `document:download` | `Mod+S` |
| `document:print` | `Mod+P`. It never prints, so [replace it](commands-and-tools.md#replace-a-built-in-command) with a command that does |

To add commands, show them in a toolbar or turn some off, see
[Add commands, panels and tools](commands-and-tools.md).

In a suspend function, use the started `viewer` and open `document` to list the commands and run
one. A run that fails throws its error.

<!-- sample: Plugins.kt#run-command -->
```kotlin
val commands = viewer.commands()
for (command in commands.commands(document).filter { it.visible }) {
    println("${command.label} ${command.shortcuts}${if (command.enabled) "" else " (disabled)"}")
}
when (val result = commands.execute("zoom:fit-width", document)) {
    is CommandExecuteResultExecuted -> println("done")
    is CommandExecuteResultRejected -> println("didn't run: ${result.reason}")
}
```

The package binds no keys. For a hardware keyboard, pass each key press to
`commands.matchStroke(stroke, isMac = false, inTextField = editing)` to find its command, where
`editing` is whether a text field has focus. It's `false` when you leave it out, and then Backspace
in an editor matches `annotation:delete`. When it's `true`, no command matches at all.
[Run commands from a hardware keyboard](commands-and-tools.md#run-commands-from-a-hardware-keyboard)
shows the whole handler.

> Important: Without `setCommandsPlatform`, a copy throws `invalid-input` and `document:download`
> throws `unsupported`, but `snapshot:save` reports that it ran and saves nothing.

## Use JSON where the typed API stops

Some calls take the engine's own JSON, for a field the typed layer doesn't cover yet, such as
`annotation(settingsJson)` on the builder, `AnnotationCapability.update(ref, patchJson)`, and the
`create`, `update` and `addWidget` overloads of `FormCapability`. Prefer the typed calls where
there is one: `FormCapability.updateWidget` takes only JSON. The JSON follows the engine and can
change with it.

## Enable PDF JavaScript

Add the `embedpdf-javascript` artifact to your app and give the actions plugin your
`JavaScriptSandboxEngineFactory`. This suspend function takes your Android `context` and the
PDF `bytes` to open. Use `ActionsConfig.forCurrentTimeZone` if the scripts should use the
current device time zone. The offset stays fixed for the viewer's lifetime.

Install the form and annotation plugins too, because they apply what a script changes in a field
or an annotation. Without them the script still runs, but its changes are dropped. The events of
`viewer.actions(document)` then report an `ActionsEventDiagnosticReported` whose code is
`NO_COMMIT_SINK`.

<!-- sample: Plugins.kt#javascript -->
```kotlin
JavaScriptSandboxEngineFactory(context).use { scripts ->
    val config = ViewerConfigBuilder()
        // These apply what a script changes. Annotation and form need interaction.
        .interaction()
        .annotation()
        .form(FormConfig())
        .actions(ActionsConfig(javascript = ActionsJavaScriptConfig(enabled = true, engine = scripts)))
    PdfViewer(config).use { viewer ->
        viewer.start()
        coroutineScope {
            // Where the sandbox is missing, the viewer runs without JavaScript and reports
            // `unsupported` once, when the first document opens. Listen before that.
            launch(start = CoroutineStart.UNDISPATCHED) {
                viewer.observeReportedErrors().collect { println("${it.code}: ${it.detail}") }
            }
            viewer.open(bytes, name = "form.pdf")
            // ... use the document ...

            // Destroying the viewer completes the flow, which ends the collection.
            viewer.destroy()
        }
    }
}
```

> Note: PDF JavaScript needs API 26 and a WebView for which `JavaScriptSandbox.isSupported()`
> is true. The viewer runs without scripts when the sandbox isn't available and reports the
> reason through `observeReportedErrors()`.

To ask about one document, call `viewer.actions(document).isScriptingEnabled()`. It's `false` when
JavaScript was off as the document opened, or when the sandbox isn't available, so you can tell the user
that totals won't be calculated. `true` doesn't promise that a script works: with `enabled = true` and no
`engine` it's `true` too, and every script fails.

This changes one field of an order form and reads the total its script calculates. With `isScriptingOn` the total follows, and without it the old one stays. The form has one calculated field and no scripts on `quantity`, for the reason below:

<!-- sample: Plugins.kt#calculated-total -->
```kotlin
suspend fun totalFor(context: Context, form: ByteArray, quantity: String, isScriptingOn: Boolean): FormValueInput? =
    JavaScriptSandboxEngineFactory(context).use { scripts ->
        val config = ViewerConfigBuilder()
            .interaction()
            .annotation()
            .form(FormConfig())
            .actions(ActionsConfig(javascript = ActionsJavaScriptConfig(enabled = isScriptingOn, engine = scripts)))
        PdfViewer(config).use { viewer ->
            viewer.start()
            val document = viewer.open(form, name = "order.pdf")
            val capability = viewer.form(document)
            capability.refresh() // reads the fields and waits
            val fields = capability.fields()
            capability.setValue(FormValueInputValue(quantity), fields.first { it.name == "quantity" }.fieldRef)
            val total = capability.value(fields.first { it.name == "total" }.fieldRef)
            viewer.destroy()
            total
        }
    }
```

`updateSettings(ActionsSettingsPatch(javascript = ActionsJavaScriptSettingsPatch(enabled = true)))` on the actions capability turns scripts on later, and `false` off. It counts only for
documents opened afterwards.

> Important: In this version, a change that runs more than one field script fails with
> `operation-failed` and the message `ScriptBudget.maxExecutionMs must be a positive safe integer`,
> and the value isn't set. A text field with a `keystroke` script is affected, because that script runs
> twice, and every text field with a date or time format has one. So is a field with both a `validate`
> and a `format` script, and a form with two or more calculated fields. `setValues` and `importValues` don't throw for it: they
> list the field in `failed`. A larger budget doesn't help. Leave JavaScript off for forms like
> these. Totals then aren't calculated, but dates are still checked. If you need JavaScript for something else, set the
> form's [`validation`](forms-and-signatures.md#change-how-fields-look-and-what-can-be-filled-in) to `NONE`
> instead, which also stops the date checks on a write.

> Important: A script that runs past its time budget, 50 ms by default, is abandoned. On a WebView
> whose sandbox can't stop a running script, that script runs on, and the viewer reports
> `unsupported` once through `observeReportedErrors()`. Memory and stack budgets aren't enforced.
> The sandbox's own limits apply.
