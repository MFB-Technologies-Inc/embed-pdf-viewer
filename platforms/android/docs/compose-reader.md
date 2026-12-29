# Build a Compose reader

Use [`PdfReader`] over a [`PdfReaderModel`] for the whole reader, or compose its public pieces.
Keep the model in a `ViewModel` so your screen keeps its document after rotation.
[Compose quick start](getting-started.md#show-a-pdf-in-compose).

[`PdfReader`]: https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/compose/com.embedpdf.compose/-pdf-reader.html
[`PdfReaderModel`]: https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/models/com.embedpdf.models/-pdf-reader-model/index.html

## What each feature installs

Each `PdfReaderModel.Feature` installs only the plugins it needs, and fills one field of the
ready session. Every reader also installs the render and stage plugins.

| Feature | Default | Plugins | Session field | What `PdfReader` shows |
|---|---|---|---|---|
| `SEARCH` | on | search | `search` | the search bar and hit highlights |
| `SELECTION` | on | interaction, selection | `selection` | text selection |
| `TOOLS` | on | interaction, annotation | `tools`, `overlay` | a tool picker for the `tools` you name, and annotations while they are drawn |
| `LINKS` | on | interaction, link | none: taps reach `onLinkActivation` | nothing extra |
| `FORMS` | off | interaction, form, signature | `form` | the form layer |

With `TOOLS`, the interaction plugin registers `POINTER`, `PAN` and `ZOOM`, and the annotation
plugin registers its drawing and markup tools, such as `INK`, `HIGHLIGHT`, `SQUARE`,
`FREE_TEXT` and `NOTE`. The annotation plugin is already there, so `configure` doesn't need to
add it. A drag with `ZOOM` does nothing in the reader:
[Zoom to an area](viewing.md#zoom-to-an-area) has the calls for it.

`session.overlay` is an `AnnotationOverlayModel`. `PdfReader` runs its `start()` and puts an
`AnnotationOverlay` on each page, above the form layer and below your `pageOverlay`. It draws
a stroke or shape while you make it. After a commit it keeps drawing it until the page image
shows the new render, for up to two seconds. If the render takes longer, the mark is gone until it
lands. In a `StageReader` of your own, place
`AnnotationOverlay` over each page with `session.overlay` and run its `start()` once yourself.
A model you build yourself takes `reader::presentedRevision` as its `revision`, not `renderRevision`,
and needs `pageRendered(page)` each time `StageReaderModel.presentedRevisions` moves. The session's
model has both already.

Each annotation change reads every page the overlay shows again, a commit on another page
included. The overlay never draws selection handles, and a live move, resize or rotate shows only
once the page re-renders. A form-field tool's preview draws without the field's tint or
placeholder.

Leave out a feature you don't want instead of turning its plugin off in `configure`: that makes
every open end in `Failed`.

Three panels need a plugin no feature installs. Add it in `configure`, and `PdfReader` shows
its view: `outline()` adds a Bookmarks toggle, `attachment()` an Attachments toggle, and
`history()` undo and redo under the pages. The thumbnails panel is always there. The toggles follow the plugin, not the document: they
show for a PDF without bookmarks or files too, so leave the plugin out if yours have none. Each document starts with its panels closed, also when one was open for the
document before it.
The model calls `configure` on the main thread for each viewer it starts, so again for an open after
`close()`.

## Use the ready-made reader

A ready document shows pages, a search bar, a toggle for each enabled panel (thumbnails,
bookmarks, and attachments), a tool picker, and history controls. At 600 dp of width or more,
panels sit beside the pages. Below it, panels open in a bottom sheet and search gets its own
row. A locked document shows a password prompt. A failed open shows a localized message and
passes its exception to `onError`.

In a composable, pass your `model` to the reader. Choose the tools you show, handle
`onLinkActivation` for external links, and use `pageOverlay` to draw in the page's frame.

<!-- sample: Reader.kt#reader -->
```kotlin
val context = LocalContext.current
PdfReader(
    model,
    Modifier.fillMaxSize(),
    tools = listOf(ToolId.POINTER, ToolId.HIGHLIGHT, ToolId.NOTE, ToolId.INK),
    // The reader never opens a web link itself. The address comes from the PDF: check it first.
    onLinkActivation = { activation ->
        if (activation is LinkActivationUri) openLink(context, activation.uri)
    },
    onError = { error -> Log.w("Reader", error.detail) },
    // Laid over each visible page, in the page's frame.
    pageOverlay = { visiblePage, _ ->
        Box(Modifier.fillMaxSize().padding(8.dp), contentAlignment = Alignment.TopEnd) {
            BasicText("Page ${visiblePage.pageIndex + 1u}")
        }
    },
)
```

With `HIGHLIGHT` or another tool for text in the list, also
[read each page's text](commands-and-tools.md#get-the-text-ready-for-a-tool) in the overlay, or the first drag on a page makes nothing.

A PDF can hold any address, so `openLink` checks it first. [Open links
safely](links-and-actions.md#open-links-safely) has the function, and says what else a link can do.

> Note: The reader saves open form controls, confirmations, and an attachment copy that's
> waiting for the save picker across configuration changes. The typed password stays out of
> saved state.

### Show screens of your own

`PdfReader` draws nothing while the phase is `Idle`, and only a message, without a button, when it's `Failed`. Draw those two yourself:

<!-- sample: Reader.kt#own-screens -->
```kotlin
/** The reader, with screens of the app's own for nothing open and for an open that failed. */
@Composable
fun ReaderOrStart(model: PdfReaderModel, pick: () -> Unit, openAgain: () -> Unit) {
    val phase by model.phase.collectAsState()
    when (val current = phase) {
        PdfReaderModel.Phase.Idle -> Column(Modifier.fillMaxSize().padding(16.dp)) {
            BasicText("No document is open")
            Button(onClick = pick) { Text("Open a PDF") } // or your list of recent files
        }
        is PdfReaderModel.Phase.Failed -> Column(Modifier.fillMaxSize().padding(16.dp)) {
            BasicText("The document didn't open: ${current.error.detail}")
            Button(onClick = openAgain) { Text("Try again") } // calls model.open with the same source
        }
        else -> PdfReader(model, Modifier.fillMaxSize())
    }
}
```

`PdfReader` isn't there to call `onError` for a failed open then. The error is in the phase.

### Change the reader's controls

`PdfReader` has a fixed bar. You choose the tools, and each panel comes and goes with
[its plugin](#what-each-feature-installs), but no parameter reorders, removes or adds a button, and
your code can't open a panel. Put your own buttons in a row beside the reader, as in
[Add your own toolbar and colors](getting-started.md#add-your-own-toolbar-and-colors), or
[compose the pieces](#compose-the-pieces) for a screen that's all yours. The cost of that shows with updates: `PdfReader` gets new controls and fixes by
itself, while in a layout of your own only the pieces you use change, and new controls are yours to add. Colors, languages and the
sizes of the panels are in [Colors, layout and languages](appearance.md).

These panels come with the package. The rest are for you to draw from a capability:

| Panel | Use |
|---|---|
| Thumbnails | `ThumbnailStrip`. A tap goes to a page, and that's all it does |
| Bookmarks | `OutlinePanel`. It goes to a bookmark, reloads and adds. A long press on a row, or the row's button, opens a menu to select it and, for a user who may edit, to edit it, add a child or sibling, move or delete it |
| Attachments | `AttachmentPanel`. It reloads, imports, saves a copy, removes, and shows a file on its page |
| Search | `SearchBar`. For a list of hits, see [Show the results](text.md#show-the-results) |
| Comments | none: see [Comments](comments.md) |
| Signatures | none: see [Signatures](signatures.md) |
| Stamps, redactions, an annotation's style | none: see [Stamps](stamps.md), [Redaction](redaction.md) and [Annotations](annotations.md) |

To open your own panels from commands or from the start, see
[Open panels by name](commands-and-tools.md#open-panels-by-name).

### Show a menu for the selection

`PdfReader` offers Copy for selected text, and nothing for an annotation or a form field. You can't
add an item to its menu, but you can place one of your own by the selection:

<!-- sample: Reader.kt#selection-menu -->
```kotlin
val phase by model.phase.collectAsState()
val selection = (phase as? PdfReaderModel.Phase.Ready)?.session?.selection
// The selected rects by page, and whether the finger is still dragging.
val selected = selection?.rects?.collectAsState()?.value.orEmpty()
val dragging = selection?.isSelecting?.collectAsState()?.value ?: false
// A selection can cover several pages. One menu is enough, on the last of them.
val menuPage = selected.entries.lastOrNull { it.value.isNotEmpty() }?.key
val scope = rememberCoroutineScope()
PdfReader(
    model,
    Modifier.fillMaxSize(),
    pageOverlay = { visiblePage, shown ->
        val info = shown.pageInfo(visiblePage)
        val last = if (visiblePage.page == menuPage) selected[menuPage]?.lastOrNull() else null
        // A popup isn't cut off at the reader's edge, so take it away once the rect has scrolled out.
        val shows = visiblePage.visibleRect
        val inView = last != null && last.x < shows.x + shows.width && last.x + last.width > shows.x &&
            last.y < shows.y + shows.height && last.y + last.height > shows.y
        if (selection != null && info != null && last != null && inView && !dragging) {
            // The rect in this page's frame, in dp, zoom and rotation included.
            val rect = visiblePage.localRect(last, info)
            Box(Modifier.fillMaxSize(), contentAlignment = AbsoluteAlignment.TopLeft) {
                Box(Modifier.absoluteOffset(rect.left.dp, rect.top.dp).size(rect.width().dp, rect.height().dp)) {
                    Popup(BelowOrAbove) {
                        BasicText(
                            "Ask about this",
                            Modifier
                                .background(Color.White)
                                .border(1.dp, Color.Gray)
                                .clickable {
                                    scope.launch { selection.selectedText()?.let(onAsk) }
                                }
                                .padding(12.dp),
                        )
                    }
                }
            }
        }
    },
)
```

A `Popup` draws in a window of its own, so the page's edge doesn't cut it off. This provider keeps it
on the screen:

<!-- sample: Reader.kt#popup-position -->
```kotlin
/** Under the anchor, or over it when there's no room, and never past the window's edges. */
object BelowOrAbove : PopupPositionProvider {
    override fun calculatePosition(
        anchorBounds: IntRect,
        windowSize: IntSize,
        layoutDirection: LayoutDirection,
        popupContentSize: IntSize,
    ): IntOffset {
        val fitsBelow = anchorBounds.bottom + popupContentSize.height <= windowSize.height
        val y = if (fitsBelow) anchorBounds.bottom else anchorBounds.top - popupContentSize.height
        return IntOffset(
            anchorBounds.left.coerceIn(0, (windowSize.width - popupContentSize.width).coerceAtLeast(0)),
            y.coerceIn(0, (windowSize.height - popupContentSize.height).coerceAtLeast(0)),
        )
    }
}
```

For an annotation, use the `rect` of the selected one, read as in
[the outline below](#select-move-and-resize-annotations). For the active search match, use the `bounds` of its `SearchHit`. For a form field, call
`viewer.form(document).widgetAnchor(widget)`, which gives the page and bounds, or `null` when it isn't
on a page. `localRect` takes any of them. Compose moves the popup when the page scrolls or zooms, since its
anchor moves. It isn't cut off at the reader's edge, which is why the sample takes it away once the selection is out of view.
Close to the reader's bottom edge it can still lie over what's below the reader. If you scroll the reader yourself to show something, leave room for the menu.

## Know what a touch does

On a ready document, a drag pans, a pinch zooms and a double tap zooms. Touches hit what the user sees only
while [the page fits in the reader](viewing.md#keep-pages-inside-the-reader). The features add to that:

- With `SELECTION`, a long press and then a drag selects text, and a tap clears the selection.
- With `LINKS`, a tap on a link activates it. The reader moves to a link inside the document
  itself, and the outcome reaches `onLinkActivation`.
- With `TOOLS`, a drag that starts on a page goes to the active tool instead of the pan while a tool
  other than the default is active. One from the space between pages still pans, except with `ZOOM`. Text selection and the double tap's zoom are off until the default tool is
  back.
- With `FORMS`, a tap on a field goes to the field, unless a tool other than the default is
  active.

A pinch zooms around the point where the two fingers came down and doesn't scroll the pages along with them. A double tap steps through automatic, fit width
and 2.5 times automatic, and then starts again.

While a tool draws, one finger draws and two only zoom. A second finger cancels the stroke that was
going on, and moving both without spreading them doesn't scroll. To move the page then, drag from the space
between pages, give people page buttons, or go back to the default tool.

> Note: With `SELECTION`, a pan begins only once the finger has moved 10 dp past the system's touch
> slop, so a tap that moves a little doesn't cancel a double tap's zoom or the scroll to a link. The
> pan starts from where the drag crossed, so the page doesn't jump, but a still touch no longer stops
> a fling.

## Select, move and resize annotations

With `TOOLS`, a tap on an annotation selects it under the default `POINTER` tool, and a tap on an
empty part of the page clears the selection. A drag under `POINTER` always pans, so it can't move
anything. Offer `ToolId.PAN` for that. While it's active, a drag that starts on an annotation moves
it, a drag from an edge or corner of a selected one resizes it, and a drag on an empty part of the
page pans.

Most tools that draw or place annotations do the same with a press that starts on an annotation: a tap
selects it, a drag moves it, and nothing is drawn or placed. The ink eraser is an exception. `PAN` is the tool
for editing because it never draws.

`PdfReader` draws nothing around a selected annotation, so without an outline of your own the user
can't tell what's selected. This composable adds one in the page overlay, with a
[menu for the annotation](annotations.md#add-a-menu). `BelowOrAbove` is the provider
[above](#show-a-menu-for-the-selection).

<!-- sample: Reader.kt#selection-outline -->
```kotlin
val phase by model.phase.collectAsState()
val session = (phase as? PdfReaderModel.Phase.Ready)?.session
// Read here and not in the menu, which appears too late to see the start of a drag that also selects.
var moving by remember(session) { mutableStateOf(false) }
val selected by produceState(emptyList<AnnotationInfo>(), session) {
    value = emptyList()
    if (session == null) return@produceState
    try {
        val annotations = session.viewer.annotations(session.document)
        coroutineScope {
            launch(start = CoroutineStart.UNDISPATCHED) {
                annotations.observeEvents().collect { event ->
                    if (event is AnnotationEventSelectionChanged || event is AnnotationEventUpdated ||
                        event is AnnotationEventResynced
                    ) {
                        value = annotations.selected()
                    }
                }
            }
            launch(start = CoroutineStart.UNDISPATCHED) {
                session.viewer.interaction(session.document).observeEvents().collect { event ->
                    when (event) {
                        is InteractionEventGestureStarted -> moving = true
                        is InteractionEventGestureEnded, is InteractionEventGestureCancelled -> moving = false
                        else -> Unit
                    }
                }
            }
            value = annotations.selected() // selected before this composition, as after a rotation
        }
    } catch (e: PdfException) {
        Log.w("Reader", e.detail) // the document closed, say
    }
}
PdfReader(
    model,
    Modifier.fillMaxSize(),
    // PAN moves and resizes annotations. Under POINTER a drag always scrolls.
    tools = listOf(ToolId.POINTER, ToolId.PAN, ToolId.SQUARE),
    pageOverlay = { visiblePage, shown ->
        val info = shown.pageInfo(visiblePage)
        if (info != null) {
            // Offsets count from the page's left edge, in a right-to-left layout too.
            Box(Modifier.fillMaxSize(), contentAlignment = AbsoluteAlignment.TopLeft) {
                for (annotation in selected.filter { it.page == visiblePage.page }) {
                    val rect = visiblePage.localRect(annotation.rect, info)
                    // Handles no touches, so a drag still reaches the tool under it.
                    Box(
                        Modifier
                            .absoluteOffset(rect.left.dp, rect.top.dp)
                            .size(rect.width().dp, rect.height().dp)
                            .border(1.dp, Color.Blue),
                    ) {
                        // One menu, on the last selected, while it's in view: a popup isn't cut off at the reader's edge.
                        val shows = visiblePage.visibleRect
                        val box = annotation.rect
                        val inView = box.x < shows.x + shows.width && box.x + box.width > shows.x &&
                            box.y < shows.y + shows.height && box.y + box.height > shows.y
                        if (annotation == selected.last() && inView && !moving) Popup(BelowOrAbove) { AnnotationMenu(shown) }
                    }
                }
            }
        }
    },
)
```

A move or resize shows once the page image redraws, not while the finger moves. A markup that sits
on text, such as a highlight, can be selected but not moved. From your own controls, the
capability's `selection` updates, rotates, duplicates and deletes what's selected.

> Important: A selected annotation that can turn has one more handle, 32 dp out from its edge, and
> a drag that starts there rotates it. The reader doesn't draw that handle either. If you don't,
> turn it off with
> `configure = { it.annotation("""{"chrome":{"rotationHandle":{"enabled":false}}}""") }`.

[Change the settings](annotations.md#change-the-settings) says which kinds have which handles and where they stand, for an outline that shows them.

## Return to where the reader was

The stage's `viewpoint()` holds the page's index, a spot on that page and the zoom. Copy the values
into a type your app can store, and pass them back in `goToPageIndex` once the phase is `Ready`.

<!-- sample: Reader.kt#position -->
```kotlin
class ReadingPosition(
    val pageIndex: Int,
    // The spot on the page, as fractions of its width and height.
    val x: Double,
    val y: Double,
    // null for a fit mode, which reopens as automatic.
    val zoom: Double?,
)

suspend fun readPosition(session: PdfReaderModel.Session): ReadingPosition {
    val viewpoint = session.reader.stage.viewpoint()
    val anchor = viewpoint.anchor
    return ReadingPosition(anchor.pageIndex.toInt(), anchor.fx, anchor.fy, (viewpoint.zoom as? ZoomSpecLevel)?.level)
}

suspend fun restorePosition(session: PdfReaderModel.Session, position: ReadingPosition) {
    // The file can have fewer pages than when the position was saved.
    if (position.pageIndex !in session.pages.indices) return
    val viewpoint = StageViewpoint(
        anchor = ViewAnchor(position.pageIndex.toUInt(), position.x, position.y),
        zoom = position.zoom?.let { ZoomSpecLevel(it) } ?: ZoomSpecMode(ZoomMode.AUTOMATIC),
    )
    session.reader.stage.goToPageIndex(
        position.pageIndex,
        StageGoToOptions(behavior = StageScrollBehavior.INSTANT, viewpoint = viewpoint),
    )
}
```

With `PdfReader` you move the view once the document is ready. With a viewer of your own you can also choose
where a document opens. Do this after `open` and before you show it in `StageReader`:

<!-- sample: Reader.kt#initial-view -->
```kotlin
val stage = viewer.stage(document)
val last = viewer.pages(document).lastIndex.toUInt()
// The settings the document would start with, at the top of its last page.
val start = stage.viewState().copy(cursor = last, anchor = ViewAnchor(last, 0.0, 0.0))
stage.provideInitialView(object : StageInitialViewProvider {
    // Runs on the viewer's own thread: answer from what you hold. null leaves it to the next provider.
    override fun initialView(): StageViewState? = start
})
```

The provider with the highest `priority` that returns a view wins. It's asked once, when the document first
gets a size on screen, and a page you went to before that wins over all of them. `StageViewState` holds every
stage setting along with the place, and isn't serializable. While the document stays open, `stage.viewState()` returns
it and `applyViewState(view)` puts the settings and the place back. The [responsive rules](viewing.md#fit-the-layout-to-the-window) that match then
apply again on top.

> Important: With the `actions` plugin, a PDF's own opening action can move the view after yours. By default it
> waits for a [UI handler](links-and-actions.md#know-when-actions-run-by-themselves) or the first action
> the user sets off, so a tap on a button can take them away from the place you restored. If your app always
> decides where a document opens, set `openSequence = OpenSequence.OFF`.

Key the position by document. A page index stops matching once pages are added, moved or removed
before it. If the user can change stage settings, such as the page layout, store the ones you
offer and set them with `updateSettings` before you restore the position. A rotation needs none of
this while the model stays in a `ViewModel`.

## Compose the pieces

You can arrange `StageReader`, `TiledPageImage`, `PageImageView`, `ThumbnailStrip`,
`SearchBar`, `OutlinePanel`, `AttachmentPanel`, `HistoryControls`, and `ToolPicker`
in your own screen. Each runs its model while composed. `TextSelectionOverlay` and
`SearchHighlightOverlay` draw over a page from a model you run separately.

A mouse wheel over `StageReader` scrolls the pages in any tool mode. Page overlays
can consume a wheel event before the reader handles it.

Inside a composable, read the current session from your `model`. This layout uses
`SearchBar` to run search, `StageReader` to draw and highlight hits, and `ThumbnailStrip`
to navigate pages.

<!-- sample: Reader.kt#custom-reader -->
```kotlin
val phase by model.phase.collectAsState()
val session = (phase as? PdfReaderModel.Phase.Ready)?.session ?: return
val scope = rememberCoroutineScope()
val search = session.search
val pageIndex by session.reader.pageIndex.collectAsState()
// ThumbnailModel needs the render capability, which takes a suspend call to get.
val thumbnails by produceState<ThumbnailModel?>(null, session) {
    value = try {
        ThumbnailModel(session.viewer.render(session.document), session.pages)
    } catch (e: PdfException) {
        Log.w("Reader", e.detail) // the document closed, say
        null
    }
}

Column(Modifier.fillMaxSize()) {
    // Each piece runs its model while it's composed.
    if (search != null) SearchBar(search)
    StageReader(session.reader, Modifier.weight(1f).fillMaxWidth()) { visiblePage ->
        val info = session.pageInfo(visiblePage) ?: return@StageReader
        // The overlays draw a model something else runs: here, the search bar.
        if (search != null) SearchHighlightOverlay(search, visiblePage, info, Modifier.fillMaxSize())
    }
    thumbnails?.let { strip ->
        ThumbnailStrip(
            strip,
            session.pages,
            current = session.pages.getOrNull(pageIndex)?.page,
            onSelect = { page ->
                scope.launch {
                    try {
                        session.viewer.pageNavigator(session.document).goToPage(page.page)
                    } catch (e: PdfException) {
                        Log.w("Reader", e.detail) // the document closed, say
                    }
                }
            },
        )
    }
}
```

`StageReader` renders each page and redraws it when the engine invalidates it, so edits, undo and
redo show. It caps each page image at `StageReaderModel.MAX_PAGE_PIXELS`, the pixels of a 4096 by
4096 image, and draws no detail tiles. Neither it nor `PdfReader` shows a page
[larger than the reader](viewing.md#keep-pages-inside-the-reader), so zooming in doesn't enlarge it, and neither [turns the picture of a turned page](viewing.md#turn-the-view), such as a scan the file
stores sideways. `PageImageView` renders one page straight from a `RenderCapability`, with no model, and
unturned.
`TiledPageImage` composes a page from a base image and detail tiles over a `TiledPageModel`, for a
surface of your own that zooms deep. Make one `RenderViewDemand` for the surface with
`render.viewDemand(viewId)`, share it between the page models, and dispose of it with the surface. For a user
who may not see annotations, [make the models without them](viewing.md#draw-pages-on-your-own-surface).
Neither follows edits by itself. Pass a new `revision` when the page is invalidated. A
`RenderRevisions` counts invalidations for each page while its `run()` is running.

`OutlinePanel` moves the stage to a bookmark's page itself. Pass `onActivation` to open a bookmark
that holds a web address, which otherwise does nothing. Beside a `StageReader` whose viewer has the link
plugin, leave it out: the reader's `onLinkActivation` gets the address already.

> Important: `PdfReader` with bookmarks and `LINKS` reports a web address in a bookmark twice, so
> `onLinkActivation` runs twice for one tap. Ignore the same address when it comes again within a second,
> or install the `actions` plugin and open it from your
> [UI handler](links-and-actions.md#handle-web-links-alerts-and-print), which is called once.

`AttachmentPanel` imports files with the system's document picker, saves one only after
"Save copy…", and asks before it removes one. When you give a panel a new model, an open form,
dialog, import or download of the old one is dropped. In a layout of your own, your app still asks
for passwords, closes documents and destroys the viewer.

`HistoryControls` enables its buttons again once an undo or redo is submitted, before the engine
confirms it. [Undo a change](document-structure.md#undo-a-change) shows how to hear the outcome.

`ThumbnailStrip` doesn't scroll to `current` and shows no error. Its cells are 96 dp across, which you can't set, and show the picture without a page
number. The page list is a snapshot, so
after a page edit make a new `ThumbnailModel` from the new list. The strip's cell isn't public. For a
layout of your own, such as a grid, run the `ThumbnailModel` with `run()`, call `load(page)` when a
cell appears and again when its entry in `pageRevisions` changes, and draw the bitmaps in `images`. This strip has numbers and follows the reader. Pass it
the reader's `pageIndex`. For a page picker, put the same cells in a `LazyVerticalGrid`:

<!-- sample: Reader.kt#numbered-strip -->
```kotlin
@Composable
fun NumberedStrip(model: ThumbnailModel, pages: List<PageInfo>, currentIndex: Int, onSelect: (PageInfo) -> Unit) {
    val list = rememberLazyListState()
    val images by model.images.collectAsState()
    val revisions by model.pageRevisions.collectAsState()
    LaunchedEffect(model) { model.run() } // hears of pages that need a new picture
    LaunchedEffect(currentIndex) { if (currentIndex in pages.indices) list.animateScrollToItem(currentIndex) }
    LazyColumn(state = list, horizontalAlignment = Alignment.CenterHorizontally) {
        itemsIndexed(pages) { index, page ->
            // Loads when the cell appears, and again when the page changed.
            LaunchedEffect(page.page, revisions[page.page]) { model.load(page.page) }
            val image = images[page.page]
            val picture = remember(image) { image?.asImageBitmap() }
            val size = page.geometry.displaySize
            Column(Modifier.clickable { onSelect(page) }.padding(8.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                Box(
                    Modifier
                        .width(120.dp)
                        .aspectRatio((size.width / size.height).toFloat())
                        .border(2.dp, if (index == currentIndex) Color.Blue else Color.LightGray),
                ) {
                    if (picture != null) Image(picture, contentDescription = null, modifier = Modifier.fillMaxSize())
                }
                Text("${index + 1}")
            }
        }
    }
}
```

When `PAN` isn't the default tool, it scrolls only after the stage's `registerScrollHandler()` is called, and
until you call `unregister()` on what it returns. The same goes for a drag between the pages under any
other tool that isn't the default, except `ZOOM` and a tool of your own that sets `gapCursor` without
enabling `scroll`: those never scroll there. You don't need to keep that object. `PdfReaderModel` makes the
call for you with `TOOLS`. Make it yourself for a `StageReaderModel` you build.

`ToolPicker` shows one toggle per tool you name over a `ToolModel`, which `session.tools` holds.
A tap on a tool activates it, and a tap on the active tool returns to the default one. A tool the
session can't use is disabled unless it's active. For a picker of your own, `isSelected`,
`isDisabled` and `buttonTapped` on that model follow the same rules. Run the model once with `run()` if no `ToolPicker` shows it, or every tool stays
disabled. Collect `activeToolId`, `usable` and `submitting` so your picker redraws. Without `TOOLS`,
make one with `ToolModel(viewer.interaction(document))`, which needs `interaction()` in the config.

`TextSelectionOverlay` takes every touch in its frame by default, with
`TextSelectionActivation.DRAG`, so the reader under it stops panning. That fits a selection mode
your app switches on. With `LONG_PRESS`, which `PdfReader` uses, a plain drag stays with the
reader. Set the reader model's `panBeginsOnMovement` to true under such an overlay, so a drag
moves nothing until it is 10 dp past the touch slop. When a drag that began on text ends, the overlay offers Copy
in the text toolbar, and TalkBack gets the same action.

`SearchBar` calls its `onActiveHit` for each hit that becomes active. Call the model's
`revealActiveHit()` there to scroll to it, as `PdfReader` does. A query submitted again can report
the same hit again, so make the callback safe to repeat. A hit the model already
holds when the bar appears isn't reported. A new model over a search that's already running reports
its active hit once. For a bar of your own, `SearchModel.canClear` says when to enable the clear
button.

The engine leaves search highlights to the UI. `SearchHighlightOverlay` draws each line of
each hit on the page, using `highlight.color`, `highlight.activeColor`, and the
`highlight.blendMode` from `SearchModel.highlight`. By default a hit is yellow (`#ffd500`) and the
active one orange (`#ff9632`), both multiplied with the page. The overlay maps page coordinates to the
frame, so it follows zoom and rotation while [the page fits in the reader](viewing.md#keep-pages-inside-the-reader). `PdfReader` places it below the text selection.
The overlay takes no touches and adds no semantics. Pass it `color`, `activeColor` or `blendMode` to
override the settings.

> Note: Colors accept CSS hex, `rgb()`, `rgba()`, or a basic color name. An unrecognized
> value uses the plugin's default for that slot. Below API 29 most blend modes, multiply included,
> paint the plain color over the text: [set `DARKEN`](appearance.md#change-the-colors-on-the-page) if you
> support those versions. The model reads highlight settings on each state revision, which adds
> an engine call during scrolling.

## Draw over a page and take its touches

`pageOverlay` draws in the page's frame, with its origin at the page's top left. In a right-to-left
layout `PdfReader` starts a child smaller than the page at the right edge, so place children in a
`Box(Modifier.fillMaxSize(), contentAlignment = AbsoluteAlignment.TopLeft)`. In a `StageReader`
of your own, `visiblePage.localRect(rect, info)` turns a page-space rect into one in that frame, in
dp, and `visiblePage.pagePoint` turns a point back. Both include the page's own rotation and the
stage's.

A drag your overlay consumes never pans the page. A tap is different: one your overlay handles
still reaches the reader, where it follows a link or selects an annotation, unless your overlay
also consumes the lift. `Modifier.pointerInput(Unit) { detectTapGestures { } }` does that, and so do `clickable` and the
Material buttons, so a button of yours keeps the selection. It
consumes the down too, so a drag that starts there neither pans nor draws. Put it only on the parts
of the overlay that handle taps. Where your overlay has a `pointerInput` or `clickable`, text
selection and form fields under it get no touches, not even ones you don't consume. When an
overlay needs every touch, such as a drawing surface, set `session.reader.isPanEnabled` to false
while it works. That stops only the pan: a pinch still zooms.

## Add haptics

The `feedback` plugin plays haptics through a provider such as `HapticFeedback(view)`. `PdfReader`
and `StageReader` never ask for one, so installing the plugin doesn't change how they feel. Ask from
your own code, with `selection()`, `impact(weight)` or `notify(kind)` on `viewer.feedback()`. The
engine asks by itself only when you dispatch a `PointerSample` of your own whose `gesture` is
`PointerGesture.LONG_PRESS` and `clickCount` is 2, and it selects a word.

`rememberHapticFeedback()` returns a provider for the current view. Make the provider first and then
name it in the model's block, as in `configure = { it.feedback(FeedbackConfig(haptics)) }`. The model
keeps the block, so a view used inside it would stay in memory with its screen. The provider holds
its view weakly and does nothing once that view is gone. A viewer keeps the provider it started with,
so for a model that outlives the screen, write a `PlatformFeedback` that forwards to the current
screen's.

## Enable form input

Choose `PdfReaderModel.Feature.FORMS` when you create the `reader` model. The defaults leave
it off. It adds the form plugin, the signature plugin, and the
[pointer hub](plugins.md#the-pointer-hub). You can enable every feature with
`PdfReaderModel.Feature.entries.toSet()`.

<!-- sample: Reader.kt#features -->
```kotlin
// Each feature installs the plugins it needs. FORMS also installs signatures.
val reader = PdfReaderModel(
    features = setOf(
        PdfReaderModel.Feature.SEARCH,
        PdfReaderModel.Feature.SELECTION,
        PdfReaderModel.Feature.TOOLS,
        PdfReaderModel.Feature.LINKS,
        PdfReaderModel.Feature.FORMS,
    ),
    configure = { it.history() },
)
```

With forms enabled, `session.form` is a `FormLayerModel`. It is `null` without the feature.
A config that omits the signature plugin can still open a form. In that case, tapping a signature
or image widget has no effect.

`PdfReader` places `FormLayer` above text selection and below your `pageOverlay`. With `TOOLS`,
the annotation overlay sits between the form layer and your `pageOverlay`, so a stroke drawn
over a field shows. `PdfReader` runs
the form model's `start()` while the document shows, and cancels observation when the
session ends at a new open or close. The rendered page paints the fields. The form layer
adds a tint, edge, placeholder, and controls. A tap toggles a checkbox or radio, runs a
button's action, opens a text editor, a dropdown menu, or a list box dialog, or makes a
signature or image widget the target of the next mark or picture. TalkBack reads the field
label and the value of text and choice controls, but not that a field is required: see
[Screen readers](forms-and-signatures.md#screen-readers).

A single-line field's keyboard Next action commits and moves to the next field. Done or
lost focus also commits. Text commits when you tap outside the widgets, hide the keyboard,
turn off input, or pick a tool. While a tool other than the default is active, it receives
all touches instead of the form layer.

After a commit the box keeps showing the typed text until the page image shows it. A
`FormLayerModel` you build yourself needs the page's revisions for that: pass
`reader::presentedRevision` and `reader::renderRevision` as its last two arguments, and keep the
reader's `run()` running, which counts them. Without them, a text committed while an earlier
commit's image is being drawn shows its old value until the next image. The same happens if you
draw the page images yourself and call only `pageRendered`: call the reader's `pagePresented`
first, as `StageReader` does.

> Note: Back can hide the keyboard while the field still has focus, and multiline editors
> can have no Done key. Hiding the keyboard commits the draft in both cases.

> Note: A widget gets a target of at least 48 dp per axis where space allows. The layer never
> extends it more than halfway to its neighbour or past the page's edge, and disables
> Compose's touch-target expansion within the layer. A 12 dp checkbox can pick up a tap about 18 dp outside the
> rendered box.

A tap in a widget's target goes to the widget alone, so a double tap on a checkbox presses it
twice and doesn't zoom. A long press there belongs to the widget too and starts no text
selection: to select text right beside a small widget, press a little further away. A widget near
the page's edge gets a smaller target, since the distance to the edge limits it on all four
sides. One that touches the edge takes a tap only on itself.

While a text editor is open, a tap on the page outside every widget ends the edit. What's under
the layer gets that tap too, so it can also follow a link. A scroll, a pinch or a long press there
keeps the edit, and the keyboard stays up through it. The exception is a pinch with its fingers on
two pages, which can end the edit. Hiding the keyboard ends the edit once the keyboard has stayed
away for 250 ms, so text you dismiss with Back commits that much later.

Read `session.form?.error` for the last failed write, focus move, signature or image target,
or press whose action couldn't be started, and `session.form?.lastRejection` for the last
rejected value. The layer leaves error display to your app. Listen for
`SignatureEventTargetChanged` from `session.viewer.signatures(session.document)` to see
the active signature or image target.

> Note: A form write reloads widgets on every loaded page. A stage revision, including a
> scroll, reads the layer's mode and settings.

See [Save or sign with open editors](forms-and-signatures.md#save-or-sign-with-open-editors)
before exporting a document with form input.

## Change the pages of an open document

The reader follows a [page edit](document-structure.md#read-and-edit-pages) by itself: its pages
move, appear and disappear. A page you turn gets a turned frame, but
[its picture stays as it was](viewing.md#turn-the-view). `session.pages` doesn't. It's the list from when the document
opened, so `session.pageInfo(visiblePage)` is `null` for an added page, and `PdfReader` draws no
search highlight, text selection, form field or live drawing over it. Its image still shows. In an
overlay of your own, read a page's info with `viewer.page(page, document)` instead.

To get those layers on an added page, save the document and pass the bytes to the model's `open`,
with the password if it has one. The cost is a full reload that loses the undo history and the
reader's position. Pages you move or rotate keep those layers, and so do the pages left
after a delete.

`PdfReader`'s thumbnails panel doesn't follow any page edit. It keeps the list, order and rotation
from when the document opened, and can outline the wrong page. Open the saved bytes to refresh it,
or lay out a `ThumbnailStrip` of your own with a new `ThumbnailModel` made from
`viewer.pages(document)`.

### Let people organize pages

There's no page organizer in the package. A `ThumbnailStrip` with a row of buttons does the job. This
one needs `pageEdit()` in your `configure`, and an open `viewer` and `document`:

<!-- sample: Reader.kt#page-organizer -->
```kotlin
val scope = rememberCoroutineScope()
var picked by remember { mutableStateOf<PageRef?>(null) }
var edits by remember { mutableIntStateOf(0) }
// The page list is a snapshot: read it again, with a new model, after each edit.
val strip by produceState<Pair<List<PageInfo>, ThumbnailModel>?>(null, document.id, edits) {
    value = try {
        val pages = viewer.pages(document)
        pages to ThumbnailModel(viewer.render(document), pages)
    } catch (e: PdfException) {
        Log.w("Organizer", e.detail) // the document closed, say
        null
    }
}
val (pages, thumbnails) = strip ?: return
val index = pages.indexOfFirst { it.page == picked }

fun edit(change: suspend PageEditCapability.(List<PageRef>) -> Unit) {
    val page = picked ?: return
    scope.launch {
        try {
            viewer.pageEdit(document).change(listOf(page))
            edits++
        } catch (e: PdfException) {
            Log.w("Organizer", e.detail) // not allowed, say
        }
    }
}

Column {
    if (index >= 0) {
        Row(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
            BasicText("Rotate", Modifier.clickable { edit { rotate(it, PageEditTurn.CLOCKWISE) } })
            if (index > 0) {
                val before = PageEditPlacementBefore(pages[index - 1].page)
                BasicText("Move up", Modifier.clickable { edit { movePages(it, before) } })
            }
            // Every document keeps at least one page.
            if (pages.size > 1) BasicText("Delete", Modifier.clickable { edit { deletePages(it) } })
        }
    }
    ThumbnailStrip(thumbnails, pages, current = picked, onSelect = { picked = it.page }, orientation = Orientation.Vertical)
}
```

The strip shows a turned page turned, although the reader doesn't. It has no drag to reorder, and marks one page at a time. Both need a list of your own over
`ThumbnailModel`. Turning, moving and deleting take several pages in one call, so pass everything that's selected. For
a hardware keyboard, map the arrows to `pageEdit.select`, Alt with an arrow to `movePages`, and Delete to `deletePages`. A
[drop of a PDF](document-structure.md#merge-pdfs) between two pages is in the page editing guide.
