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
        // Idle after a fresh start and after the system ended the process, but not after a rotation.
        if (model.reader.phase.value is PdfReaderModel.Phase.Idle) {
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
binding helpers below. The open runs in `ReportViewModel`, because a rotation cancels the activity's own
coroutines. Don't look for the document with `activeDocument()` instead: that can give one that's still
loading, or whose open failed. The [compiled sample] has the complete activity, helpers, and imports.

[compiled sample]: https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/blob/research/multi-platform-rust-core-impl-plugins/platforms/android/embedpdf/samples/src/main/kotlin/com/embedpdf/samples/Models.kt

<!-- sample: Models.kt#activity -->
```kotlin
/** Keeps the open across rotations, so the next activity waits for the same one. */
class ReportViewModel : ViewModel() {
    private var opening: Deferred<DocumentInfo>? = null

    fun open(start: suspend () -> DocumentInfo): Deferred<DocumentInfo> =
        opening ?: viewModelScope.async { start() }.also { opening = it }
}

class SearchActivity : ComponentActivity() {
    // Holds one viewer across configuration changes, started when it's made and destroyed when it's cleared.
    private val holder: PdfViewerViewModel by viewModels {
        PdfViewerViewModel.factory(ViewerConfig(render = RenderConfig(), search = SearchConfig(), history = true))
    }
    private val report: ReportViewModel by viewModels()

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
                // Runs once. It outlives this activity, so it uses the application's assets.
                val assets = applicationContext.assets
                val document = report.open { viewer.open(readReport(assets), name = "report.pdf") }.await()
                if (document.status != DocumentStatus.READY) {
                    summary.text = "This PDF needs a password." // see "Open and save documents"
                    return@launch
                }
                showFirstPage(viewer, document, page)
                bindSearch(this@SearchActivity, SearchModel(viewer.search(document)), field, submit, summary)
                bindUndo(this@SearchActivity, HistoryModel(viewer, viewer.history(document)), undo)
            } catch (e: PdfException) {
                // Thrown again after a rotation, when the open failed.
                summary.text = "The PDF can't be shown."
                Log.w("Search", e.detail)
            }
        }
    }
}

private suspend fun readReport(assets: AssetManager): ByteArray =
    withContext(Dispatchers.IO) { assets.open("report.pdf").use { it.readBytes() } }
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
// Empty while the document is loading, locked or failed.
val first = viewer.pages(document).firstOrNull() ?: return
// Fits the page to the view's width; `scale = 1.0` would be one pixel per point.
val width = view.width.takeIf { it > 0 } ?: 1080
// The rotation keeps a page the file stores turned from coming out sideways.
val options = RenderPageOptions(width = width.toDouble(), rotation = first.geometry.turn)
val rendered = viewer.render(document).renderPage(first.page, options)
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

### Own the models

Make one set of models per open document and keep them where your screen keeps its state. A model
belongs to one document, so when you reopen one, make new capabilities and new models. Any number
of models can observe one viewer without taking each other's updates.

Most models have a `run()`. `FormLayerModel` and `AnnotationOverlayModel` have a `start()` instead.
Run or start each once. `PdfReader` does it for every model of its session, except
`session.tools` when you pass it no `tools`. `StageReader`,
`SearchBar`, `ThumbnailStrip`, `ToolPicker`, `HistoryControls`, `OutlinePanel` and `AttachmentPanel`
run the model you give them, so don't run it too. `TextSelectionOverlay`, `SearchHighlightOverlay`,
`FormLayer` and `AnnotationOverlay` don't run theirs. If nothing else runs or starts it, do it
yourself.

`PdfReaderModel` needs neither. It starts the viewer, opens one document at a time and puts the
document's models in its `Ready` phase. You can draw that phase with your own views too. `open`,
`unlock` and `close` report through `phase`. A protected document ends in `Locked`, and a failed
open in `Failed`. A wrong password leaves it `Locked`, with the reason in `unlockError`. A newer
call supersedes an open that's still loading.

### Read errors as state

Most model actions don't throw a `PdfException`. A model's `error` holds its latest failure, from
your call or from a read the model made itself. Two kinds of call do throw one.
`FormLayerModel.sign` and `finish` throw what stopped them. A queued call you wait for, such as
`dragEnded()`, throws `operation-cancelled` when the coroutine running `run()` is cancelled under
it.

- `StageReaderModel` clears it on the next good call of the kind that failed.
- `ToolModel` clears an action's error on the next good action, and a read's error on the next good
  read.
- `SearchModel` clears it on a good `searchSubmitted()` or `clearButtonTapped()`.
- `TextSelectionModel` clears it on the next `dragBegan` or `clear`.

The cost is that code that polls `error` can miss a failure a later success cleared. Collect it to
see each one.

### Drive the reader from your own gestures

Pass the document's `InteractionCapability` when you make the `StageReaderModel`. Without it
`tapped` and the pointer calls do nothing, so no tool draws and no link opens. Panning, pinching and
`doubleTapped` still work.

Feed the model your viewport with `sizeChanged`, and your gestures with its drag, magnify and tap
calls. Sizes, positions and velocities are in dp: divide a View's pixels by
`resources.displayMetrics.density`, and pass that density to `sizeChanged` as `displayScale`.

Under the default tool, use the drag calls, which pan. While `forwardsDrags` is true, send the touch
to `pointerDown`, `pointerMoved` and `pointerUp` instead, so the active tool draws, and call
`pointerCancelled` if the system takes the touch away. Don't also call `tapped` or `doubleTapped`
for that touch: the tool already has its down and up. Choose
the route when the touch lands and keep it until the lift. A pinch still zooms under a tool:
`magnifyChanged` cancels the drag its first finger opened, so that drag draws nothing.

Follow `linkActivations` for the links a tap opened, and open a `LinkActivationUri` yourself, after
[checking its address](links-and-actions.md#open-links-safely). A `LinkActivationOpenedUri` is already with your
[`ViewerUriOpener`](links-and-actions.md#open-every-address-in-one-place). Made
with a `LinkCapability` too, the model loads a page's links when the page first comes into view,
with one engine call per page. A tap before that load finishes finds no link.

To redraw only the pages that changed, key each page image on `renderRevision(page)`, and collect
`revisions.revisions` on the model to hear when it moves. It's 0 until the engine first invalidates
the page, and rises by one each time.

To show a stroke while it's drawn, call `load(page, view)` on an `AnnotationOverlayModel` for each
page you show, and again when its zoom or rotation changes. Draw its `items(page)`, and call
`unload(page)` when the page goes. When a new page image is up, call the reader's
`pagePresented(page, revision)`, so a committed stroke gives way to it. Make a model
of your own with `AnnotationOverlayModel(annotations.drafts, scope, reader::presentedRevision)`. Don't
pass `renderRevision`, which moves before the new image is up, so the stroke would blink out. Call
the overlay's `pageRendered(page)` after `pagePresented`.

To select text, call `dragBegan`, `dragChanged` and `dragEnded` on `TextSelectionModel` with page
points, and draw its `rects`. Pass `TextSelectionModel.Start.WORD` to `dragBegan` to begin from the
word under the finger. While the drag is down, `isSelecting` says whether it found text.
`dragEnded()` suspends and returns whether the drag began on text.

### Know the costs

`ToolModel` asks once per registered tool after each state revision whether the session may use it,
and a scroll is a revision. `ThumbnailModel`
renders a page when it is asked for, 512 pixels on its long side whatever the cell's size, turns it
to the page as shown, and keeps the 128 used last.
`PdfReaderModel` reads every page's `PageInfo` at each open, which grows with the page count.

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

Undo and redo titles can name the change, as in "Undo Rotate pages". That takes the i18n plugin and
a translation for the change's key, such as `pages.rotate`, in your `LocalePack` or added with
`addTranslations`. Without one the title reads "Undo change". `PdfReader` passes the translator
itself. In your own UI, pass `viewer.i18n()` as the `translator` of `HistoryModel`. Without a
translator the titles are only `undo` and `redo`.

Use `HistoryModel.noticeText` for the provider's wording. If you supply your own UI wording,
read `notice` and handle `HistoryNotice.SkippedUndo(count)` and `SkippedRedo(count)`.

[Choose the languages](appearance.md#choose-the-languages) covers the i18n plugin and translating the
reader's own strings.
