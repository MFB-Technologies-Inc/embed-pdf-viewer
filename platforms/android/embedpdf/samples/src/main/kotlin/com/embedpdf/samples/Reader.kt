package com.embedpdf.samples

import android.util.Log
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.absoluteOffset
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.text.BasicText
import androidx.compose.material3.Button
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.AbsoluteAlignment
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntRect
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Popup
import androidx.compose.ui.window.PopupPositionProvider
import com.embedpdf.AnnotationEventResynced
import com.embedpdf.AnnotationEventSelectionChanged
import com.embedpdf.AnnotationEventUpdated
import com.embedpdf.AnnotationInfo
import com.embedpdf.DocumentInfo
import com.embedpdf.InteractionEventGestureCancelled
import com.embedpdf.InteractionEventGestureEnded
import com.embedpdf.InteractionEventGestureStarted
import com.embedpdf.LinkActivationUri
import com.embedpdf.PageEditCapability
import com.embedpdf.PageEditPlacementBefore
import com.embedpdf.PageEditTurn
import com.embedpdf.PageInfo
import com.embedpdf.PageRef
import com.embedpdf.PdfException
import com.embedpdf.PdfViewer
import com.embedpdf.StageGoToOptions
import com.embedpdf.StageInitialViewProvider
import com.embedpdf.StageScrollBehavior
import com.embedpdf.StageViewState
import com.embedpdf.StageViewpoint
import com.embedpdf.ToolId
import com.embedpdf.ViewAnchor
import com.embedpdf.ZoomMode
import com.embedpdf.ZoomSpecLevel
import com.embedpdf.ZoomSpecMode
import com.embedpdf.annotations
import com.embedpdf.compose.PdfReader
import com.embedpdf.compose.SearchBar
import com.embedpdf.compose.SearchHighlightOverlay
import com.embedpdf.compose.StageReader
import com.embedpdf.compose.ThumbnailStrip
import com.embedpdf.geometry
import com.embedpdf.interaction
import com.embedpdf.models.PdfReaderModel
import com.embedpdf.models.ThumbnailModel
import com.embedpdf.models.localRect
import com.embedpdf.pageEdit
import com.embedpdf.pageNavigator
import com.embedpdf.render
import com.embedpdf.stage
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.launch

// The ready-made reader and its components.

/** A reader model with forms on, which the defaults leave off. */
fun formsReaderModel(): PdfReaderModel {
    // region features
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
    // endregion
    return reader
}

/** The ready-made reader with annotation tools, links and a label over each page. */
@Composable
fun AnnotatingReader(model: PdfReaderModel) {
    // region reader
    val context = LocalContext.current
    PdfReader(
        model,
        Modifier.fillMaxSize(),
        tools = listOf(ToolId.POINTER, ToolId.HIGHLIGHT, ToolId.NOTE, ToolId.INK),
        // Without a ViewerUriOpener, opening is the app's job. The address comes from the PDF: check it first.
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
    // endregion
}

/** A reader built from the pieces: a search bar, the pages with hit highlights, and thumbnails. */
@Composable
fun CustomReader(model: PdfReaderModel) {
    // region custom-reader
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
    // endregion
}

/** A reader that outlines the selected annotations, which the reader itself doesn't. */
@Composable
fun OutliningReader(model: PdfReaderModel) {
    // region selection-outline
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
    // endregion
}

// Where the reader was, as plain values an app can store.
// region position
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
// endregion

/** Opens a document at its last page. Call it before a `StageReader` shows the document. */
suspend fun openAtTheEnd(viewer: PdfViewer, document: DocumentInfo) {
    // region initial-view
    val stage = viewer.stage(document)
    val last = viewer.pages(document).lastIndex.toUInt()
    // The settings the document would start with, at the top of its last page.
    val start = stage.viewState().copy(cursor = last, anchor = ViewAnchor(last, 0.0, 0.0))
    stage.provideInitialView(object : StageInitialViewProvider {
        // Runs on the viewer's own thread: answer from what you hold. null leaves it to the next provider.
        override fun initialView(): StageViewState? = start
    })
    // endregion
}

/** A reader with a menu of the app's own under selected text. */
@Composable
fun SelectionMenuReader(model: PdfReaderModel, onAsk: (String) -> Unit) {
    // region selection-menu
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
    // endregion
}

// region popup-position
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
// endregion

/** A thumbnail list that rotates, moves and deletes the page you pick. */
@Composable
fun PageOrganizer(viewer: PdfViewer, document: DocumentInfo) {
    // region page-organizer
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
    // endregion
}

// region own-screens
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
// endregion

// region numbered-strip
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
// endregion
