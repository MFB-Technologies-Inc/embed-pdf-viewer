# Configure plugins

Choose plugins before starting `PdfViewer`. You get a typed capability for each feature you
enable. For the ready-made reader, `PdfReaderModel` chooses the plugins its features need.
Add more through its `configure` block. See the [Compose reader guide](compose-reader.md).

## Build a viewer config

Create `config` for your viewer by chaining [`ViewerConfigBuilder`] calls. Each call returns
a changed copy. The pointer hub from `interaction()` serves selection, links, annotations,
and forms.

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

## Reach a capability

In a suspend function, pass your started `viewer` and open `document`. When a plugin is absent
from the config, its accessor throws `PdfException.Code.UNSUPPORTED`, including for a tab
that's still loading or already closed.

<!-- sample: Plugins.kt#accessors -->
```kotlin
// A capability belongs to one document. A plugin missing from the config throws `unsupported`.
return try {
    viewer.search(document)
} catch (e: PdfException) {
    if (e.code == PdfException.Code.UNSUPPORTED) null else throw e
}
```

A task entry point wraps a capability for the operation you want. In a suspend function, use
the started `viewer` with `interaction` and annotation tools installed, and pass the open
`document` to reach its tool switcher. Use `pageNavigator` and `pageZoom` to control the stage.

<!-- sample: Plugins.kt#task-entry-points -->
```kotlin
// pageNavigator, pageZoom and toolSwitcher name what you want to do and forward to a capability.
val tools = viewer.toolSwitcher(document)
if (tools.hasTool(ToolId.INK)) tools.activateTool(ToolId.INK)
```

## Plugin settings

| Plugin | Kotlin | `ViewerConfig` |
|---|---|---|
| `metadata` | `MetadataCapability` | `metadata = true` |
| `search` | `SearchCapability`, `SearchModel`, `SearchBar` | `search = SearchConfig()` |
| `render` | `RenderCapability`, `PageImageView`, `TiledPageImage` | `render = RenderConfig()` |
| `interaction` | `InteractionCapability`, `ToolModel`, `ToolPicker` | `interaction = true` |
| `feedback` | `FeedbackCapability`, `HapticFeedback` | `feedback = FeedbackConfig(HapticFeedback(view))` |
| `stage` | `StageCapability`, `StageReaderModel`, `StageReader` | `stage = StageConfig()` |
| `selection` | `SelectionCapability`, `TextSelectionModel`, `TextSelectionOverlay` | `interaction = true, selection = true` |
| `link` | `LinkCapability` | `interaction = true, link = true` |
| `annotation` | `AnnotationCapability`, `AnnotationModel` | `interaction = true, annotation = ""` |
| `history` | `HistoryCapability`, `HistoryModel`, `HistoryControls` | `history = true` |
| `outline` | `OutlineCapability`, `OutlineModel`, `OutlinePanel` | `outline = true` |
| `attachment` | `AttachmentCapability`, `AttachmentModel`, `AttachmentPanel` | `attachment = true` |
| `form` | `FormCapability` | `interaction = true, form = FormConfig()` |
| `redaction` | `RedactionCapability` | `interaction = true, annotation = "", redaction = RedactionConfig()` |
| `measurement` | `MeasurementCapability` | `interaction = true, annotation = "", measurement = MeasurementConfig()` |
| `stamp` | `StampCapability`, `FileStampLibraryStore` | `stamp = StampConfig()` (with `interaction = true, annotation = ""` to place) |
| `page-edit` | `PageEditCapability` | `pageEdit = true` |
| `view-manager` | `ViewManagerCapability` | `viewManager = true` |
| `shell` | `ShellCapability` | `shell = true` |
| `i18n` | `I18nCapability`, `AssetLocaleLoader` | `i18n = I18nConfig(...)` with `AssetLocaleLoader(context.assets)` as its loader |
| `commands` | `CommandsCapability`, `CommandHandler` | `commands = true` |
| `actions` | `ActionsCapability`, `JavaScriptSandboxEngineFactory` (`embedpdf-javascript`) | `actions = ActionsConfig.forCurrentTimeZone(javascript = ActionsJavaScriptConfig(enabled = true, engine = JavaScriptSandboxEngineFactory(context)))` |
| `signature` | `SignatureCapability`, `AndroidKeyStoreSigner`, `TrustAnchors`, `HttpSignatureTransport` | `interaction = true, form = FormConfig(), signature = SignatureConfig()` |

> Note: The facade targets Kotlin callers. Its API can surface generated `uniffi.*` types
> through typealiases. The supported API is `com.embedpdf.*`. An engine change can rename a
> generated type without notice.

Some calls need a second plugin and throw `UNSUPPORTED` when it is absent.
`RedactionCapability.markSelection()` needs `selection` and `markMatches()` needs `search`.
`StageCapability.registerScrollHandler()` needs `interaction`. For a free signature mark,
`SignatureCapability.place()` needs `stamp` for a stamp asset or `annotation` for source
artwork. Stamp placement itself needs `annotation`. Without it, `canPlace` returns false
and placement throws `PERMISSION_DENIED`.

## Enable PDF JavaScript

Add the `embedpdf-javascript` artifact to your app and give the actions plugin your
`JavaScriptSandboxEngineFactory`. This suspend function takes your Android `context` and the
PDF `bytes` to open. Use `ActionsConfig.forCurrentTimeZone` if the scripts should use the
current device time zone.

<!-- sample: Plugins.kt#javascript -->
```kotlin
JavaScriptSandboxEngineFactory(context).use { scripts ->
    val config = ViewerConfigBuilder()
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
