# Use the models with Android Views

A View-based app can show the ready-made Compose reader in a `ComposeView`, or draw its own
views over the models in `embedpdf-models`. See the
[installation guide](getting-started.md#choose-your-dependency) for coordinates.

## Show the ready-made reader

Depend on `embedpdf-compose` and host `PdfReader` in a `ComposeView`. The activity reuses the
`ReaderViewModel` from the [Compose quick start](getting-started.md#show-a-pdf-in-compose), so
the document survives a rotation, and the tools, panels and forms steps there apply unchanged.

<!-- sample: Models.kt#compose-view -->
```kotlin
class ReaderActivity : ComponentActivity() {
    // The same ViewModel as the Compose quick start: it keeps the document across rotations.
    private val model: ReaderViewModel by viewModels()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        // A ComposeView hosts the ready-made reader in a View hierarchy.
        setContentView(ComposeView(this).apply { setContent { PdfReader(model.reader, Modifier.fillMaxSize()) } })
        if (savedInstanceState == null) {
            lifecycleScope.launch {
                model.open(withContext(Dispatchers.IO) { assets.open("report.pdf").use { it.readBytes() } })
            }
        }
    }
}
```

The cost is the Compose runtime in your APK. To draw the pages with your own Views instead,
use the models below. `embedpdf-models` has no Compose dependency, and its state is `StateFlow`.

## Keep the viewer across rotations

[`PdfViewerViewModel`] owns one `PdfViewer`. It starts the viewer when created and destroys it
once when cleared, including when startup is still in flight. Use `holder.viewer` to subscribe
and await `holder.startedViewer()` before an open.

[`PdfViewerViewModel`]: https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/models/com.embedpdf.models/-pdf-viewer-view-model/index.html

Add `androidx.activity:activity:1.10.1` to your app for the activity example. Put `report.pdf`
in your app's assets. `SearchActivity` owns a viewer in `holder` and uses the render and
binding helpers below. The [compiled sample] has the complete activity, helpers, and imports.

[compiled sample]: https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/blob/research/multi-platform-rust-core-impl-plugins/platforms/android/embedpdf/samples/src/main/kotlin/com/embedpdf/samples/Models.kt

<!-- sample: Models.kt#activity -->
```kotlin
class SearchActivity : ComponentActivity() {
    // Holds one viewer across configuration changes, started when it's made and destroyed when it's cleared.
    private val holder: PdfViewerViewModel by viewModels {
        PdfViewerViewModel.factory(ViewerConfig(render = RenderConfig(), search = SearchConfig(), history = true))
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val field = EditText(this)
        val submit = Button(this).apply { text = "Search" }
        val summary = TextView(this)
        val undo = Button(this)
        val page = ImageView(this)
        setContentView(
            LinearLayout(this).apply {
                orientation = LinearLayout.VERTICAL
                listOf(field, submit, summary, undo, page).forEach(::addView)
            },
        )
        lifecycleScope.launch {
            try {
                val viewer = holder.startedViewer()
                // After a rotation the viewer still has the document open.
                val document = viewer.activeDocument() ?: viewer.open(readReport(), name = "report.pdf")
                showFirstPage(viewer, document, page)
                bindSearch(this@SearchActivity, SearchModel(viewer.search(document)), field, submit, summary)
                bindUndo(this@SearchActivity, HistoryModel(viewer, viewer.history(document)), undo)
            } catch (e: PdfException) {
                Log.w("Search", e.detail)
            }
        }
    }

    private suspend fun readReport(): ByteArray =
        withContext(Dispatchers.IO) { assets.open("report.pdf").use { it.readBytes() } }
}
```

The example opens PDF bytes. To open a URL use `viewer.open(URL(url))`, or pass a
`ContentResolverDocumentFetcher(applicationContext.contentResolver)` to
`PdfViewerViewModel.factory` and call `viewer.open(uri)` for a picker `Uri`. A protected
PDF opens `LOCKED`. Unlock it before rendering. See [Open and save documents](opening-and-saving.md).

## Show a rendered page

In a suspend function, pass the started `viewer`, open `document`, and target `ImageView`
as `view`. The example uses the view's width, or 1080 pixels before layout.

<!-- sample: Models.kt#page-image -->
```kotlin
val first = viewer.pages(document).first()
// Fits the page to the view's width; `scale = 1.0` would be one pixel per point.
val width = view.width.takeIf { it > 0 } ?: 1080
val rendered = viewer.render(document).renderPage(first.page, RenderPageOptions(width = width.toDouble()))
view.setImageBitmap(rendered.image.toBitmap())
```

For a multi-page reader, build `StageReaderModel` and `TiledPageModel` over the installed
capabilities and draw their states in your own views.

## Follow model state

Launch `run()` in a scope you own. It follows the capability's events and state revisions
until the document closes or the scope cancels. Actions that suspend switch to
`Dispatchers.Main.immediate`, where the model keeps its state.

In `bindSearch`, `owner` is the screen's lifecycle owner, `search` is its `SearchModel`,
`field` holds the query, `submit` runs it, and `summary` shows status or errors.

<!-- sample: Models.kt#search-model -->
```kotlin
owner.lifecycleScope.launch {
    owner.repeatOnLifecycle(Lifecycle.State.STARTED) {
        // run() follows the engine while the screen shows. The flows hold its snapshots.
        launch { search.run() }
        launch { search.summary.collect { summary.text = it.orEmpty() } }
        launch { search.error.collect { error -> if (error != null) summary.text = error.detail } }
    }
}
submit.setOnClickListener {
    // Set the text on the main thread, then submit it.
    search.text = field.text.toString()
    owner.lifecycleScope.launch { search.searchSubmitted() }
}
```

In `bindUndo`, pass your screen's lifecycle `owner`, its `history` model, and the
undo `button`. Collect the label and enabled state while the screen is started.

<!-- sample: Models.kt#history-model -->
```kotlin
owner.lifecycleScope.launch {
    owner.repeatOnLifecycle(Lifecycle.State.STARTED) {
        launch { history.run() }
        launch { history.canUndo.collect { button.isEnabled = it } }
        // "Undo", or "Undo Rotate pages" with a translator for the change's label.
        launch { history.undoTitle.collect { button.text = it } }
    }
}
button.setOnClickListener { owner.lifecycleScope.launch { history.undo() } }
```

### Queued actions

`TextSelectionModel` drag calls and `StageReaderModel` pointer calls, pan switch, and link
loads return at once and queue work. `run()` drains their queue. If you pass an
`actionScope`, the model can start a drain in it while `run()` isn't running. Without one,
the queued call waits for the next suspend call on the queue, and the first queued call
sets `error` to `invalid-state` when there's no active drain.

> Note: `PdfReaderModel` passes `actionScope` to its models. If you pass `viewModelScope`,
> an action sent after the screen stops can still reach the viewer.

### Localize labels and summaries

Supply `HistoryStrings` to word actions and notices, or `SearchStrings` to word search
summaries. For history you can supply `undo`, `redo`, `change`, `undoTitle(label)`,
`redoTitle(label)`, and `notice(notice)`. For search, supply
`searchSummary(index, count, searching)`. Defaults are English. In Compose,
`rememberHistoryStrings()` and
`rememberSearchStrings()` use the current configuration's resources through
`ResourceHistoryStrings` and `ResourceSearchStrings`.

Use `HistoryModel.noticeText` for the provider's wording. If you supply your own UI wording,
read `notice` and handle `HistoryNotice.SkippedUndo(count)` and `SkippedRedo(count)`.
