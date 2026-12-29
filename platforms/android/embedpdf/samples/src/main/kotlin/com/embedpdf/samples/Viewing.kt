package com.embedpdf.samples

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.RectF
import android.util.Log
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
import androidx.compose.foundation.hoverable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsHoveredAsState
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.absoluteOffset
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.IconButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TextField
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.AbsoluteAlignment
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.PointerType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.embedpdf.AnnotationEventCreated
import com.embedpdf.AnnotationEventDeleted
import com.embedpdf.AnnotationEventHoverChanged
import com.embedpdf.AnnotationEventResynced
import com.embedpdf.AnnotationEventUpdated
import com.embedpdf.AnnotationInfo
import com.embedpdf.ContentInclusion
import com.embedpdf.DocumentInfo
import com.embedpdf.DocumentPermission
import com.embedpdf.Modifiers
import com.embedpdf.PageFrameInsets
import com.embedpdf.PageInfo
import com.embedpdf.PageRef
import com.embedpdf.PdfException
import com.embedpdf.PdfViewer
import com.embedpdf.Point
import com.embedpdf.PointerKind
import com.embedpdf.PointerPageHit
import com.embedpdf.PointerPhase
import com.embedpdf.PointerSample
import com.embedpdf.Rect
import com.embedpdf.RenderCapability
import com.embedpdf.RenderPageOptions
import com.embedpdf.RenderPageViewDemand
import com.embedpdf.RenderViewDemand
import com.embedpdf.SearchHit
import com.embedpdf.StageAlign
import com.embedpdf.StageAlignValueNamed
import com.embedpdf.StageAlignmentValue
import com.embedpdf.StageArrivalAlignValueAlign
import com.embedpdf.StageArrivalAlignValueKeep
import com.embedpdf.StageArrivalAlignment
import com.embedpdf.StageBoxQuery
import com.embedpdf.StageCapability
import com.embedpdf.StageConfig
import com.embedpdf.StageEventPageChanged
import com.embedpdf.StageFlow
import com.embedpdf.StageGoToOptions
import com.embedpdf.StageLayout
import com.embedpdf.StagePageDestination
import com.embedpdf.StagePageDestinationFit
import com.embedpdf.StagePageDestinationFitR
import com.embedpdf.StagePageDestinationXyz
import com.embedpdf.StagePartialArrivalAlignment
import com.embedpdf.StageResponsiveRule
import com.embedpdf.StageRevealAnchor
import com.embedpdf.StageRevealAnchorValueFraction
import com.embedpdf.StageRevealOptions
import com.embedpdf.StageRevealZoomLevel
import com.embedpdf.StageScrollBehavior
import com.embedpdf.StageScrollMetrics
import com.embedpdf.StageScrollToOptions
import com.embedpdf.StageSettingsPatch
import com.embedpdf.StageSpreadMode
import com.embedpdf.StageVisiblePage
import com.embedpdf.StageZoomModeMode
import com.embedpdf.StageZoomTarget
import com.embedpdf.StageZoomTargetLevel
import com.embedpdf.StageZoomTargetSpec
import com.embedpdf.ToolId
import com.embedpdf.ZoomMode
import com.embedpdf.ZoomSpecMode
import com.embedpdf.annotations
import com.embedpdf.compose.PageImageView
import com.embedpdf.compose.PdfReader
import com.embedpdf.compose.StageReader
import com.embedpdf.geometry
import com.embedpdf.interaction
import com.embedpdf.models.PdfReaderModel
import com.embedpdf.models.RenderRevisions
import com.embedpdf.models.localRect
import com.embedpdf.pageNavigator
import com.embedpdf.pageZoom
import com.embedpdf.render
import com.embedpdf.stage
import com.embedpdf.toRectF
import java.io.OutputStream
import kotlin.math.roundToInt
import kotlin.time.Duration.Companion.seconds
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull

// Viewing: the camera, layouts, and rendering pages yourself.

/** Moves to the third page and shows it at 150%. */
suspend fun showThirdPage(viewer: PdfViewer, document: DocumentInfo) {
    // region move
    val zoom = viewer.pageZoom(document)
    zoom.zoomTo(StageZoomTargetLevel(1.5)) // 150%
    if (zoom.canZoomIn()) zoom.zoomIn() // the next step up
    zoom.fitWidth() // keeps fitting when the view is resized

    val pages = viewer.pageNavigator(document)
    pages.goToPageIndex(2) // the third page
    if (pages.canGoNext()) pages.nextPage()
    // endregion
}

/** "Page 3 of 12", following the reader. */
@Composable
fun PageLabel(session: PdfReaderModel.Session) {
    // region page-label
    val index by session.reader.pageIndex.collectAsState()
    BasicText("Page ${index + 1} of ${session.pages.size}")
    // endregion
}

/** Facing pages with a cover, fitted to the width. */
suspend fun showAsBook(stage: StageCapability) {
    // region book
    stage.updateSettings(
        StageSettingsPatch(
            spread = StageSpreadMode.EVEN, // the cover alone, then 2-3, 4-5
            zoom = ZoomSpecMode(ZoomMode.FIT_WIDTH),
        ),
    )
    // endregion
}

/** One page on a phone, facing pages on a wide window. */
fun responsiveReader(): PdfReaderModel {
    // region responsive
    val model = PdfReaderModel(
        configure = {
            it.stage(
                StageConfig(
                    settings = StageSettingsPatch(spread = StageSpreadMode.NONE),
                    // Your list replaces the built-in rule, so it brings its own phone padding.
                    responsive = listOf(
                        StageResponsiveRule("phone", StageBoxQuery(maxWidth = 600.0), StageSettingsPatch(padding = 4.0)),
                        StageResponsiveRule("wide", StageBoxQuery(minWidth = 840.0), StageSettingsPatch(spread = StageSpreadMode.ODD)),
                    ),
                ),
            )
        },
    )
    // endregion
    return model
}

/** Brings a search hit into view, a third of the way down. */
suspend fun showHit(stage: StageCapability, hit: SearchHit) {
    // region reveal
    stage.reveal(
        hit.page,
        StageRevealOptions(
            rect = hit.bounds,
            zoom = StageRevealZoomLevel(1.5),
            anchor = StageRevealAnchor(y = StageRevealAnchorValueFraction(0.35)),
        ),
    )
    // endregion
}

/** Opens a stored place in a document: a page and a point on it. */
suspend fun openPlace(stage: StageCapability, page: PageRef, x: Double, y: Double) {
    // region destination
    // The point goes to the view's top left. A null zoom keeps the zoom.
    stage.goToDestination(StagePageDestinationXyz(page, x, y, zoom = null))
    // Later, the place to store. It is null until a page is on screen.
    val place = stage.currentDestination()
    if (place is StagePageDestinationXyz) println("${place.page} at ${place.x}, ${place.y}")
    // endregion
}

/** The reader's pages with a scroll thumb at the right edge. */
@Composable
fun ReaderWithScrollThumb(session: PdfReaderModel.Session) {
    // region scroll-thumb
    val stage = session.reader.stage
    val metrics by produceState<StageScrollMetrics?>(null, session) {
        try {
            coroutineScope {
                // A scroll, a resize and a page edit are all revisions. Listen first, then read once.
                launch(start = CoroutineStart.UNDISPATCHED) {
                    session.viewer.observeStateRevisions().collect { value = stage.scrollMetrics() }
                }
                value = stage.scrollMetrics()
            }
        } catch (e: PdfException) {
            value = null // the document closed, say
        }
    }
    Box(Modifier.fillMaxSize(), contentAlignment = AbsoluteAlignment.TopRight) {
        StageReader(session.reader, Modifier.fillMaxSize())
        val scroll = metrics
        if (scroll != null && scroll.scrollableY) {
            val track = scroll.clientHeight
            // In a long document the true size would be too small to grab.
            val height = maxOf(48.0, track * track / scroll.scrollHeight)
            val perDp = (scroll.scrollHeight - track) / (track - height) // what a dp of the thumb scrolls
            val density = LocalDensity.current.density
            val drag = rememberDraggableState { pixels ->
                stage.scrollBy(StageScrollToOptions(top = pixels / density * perDp))
            }
            Box(
                Modifier
                    .absoluteOffset(y = (scroll.scrollTop / perDp).dp)
                    .draggable(drag, Orientation.Vertical)
                    .size(24.dp, height.dp)
                    .padding(start = 20.dp)
                    .background(Color.Gray),
            )
        }
    }
    // endregion
}

/** Two pages at a time with no controls, back at the page the user left. */
@Composable
fun CalmReader(model: PdfReaderModel, savedPage: Int, onPage: (Int) -> Unit) {
    // region calm-reader
    val phase by model.phase.collectAsState()
    val session = (phase as? PdfReaderModel.Phase.Ready)?.session ?: return
    LaunchedEffect(session) {
        val stage = session.reader.stage
        try {
            if (savedPage in session.pages.indices) {
                stage.goToPageIndex(savedPage, StageGoToOptions(behavior = StageScrollBehavior.INSTANT))
            }
            stage.observeEvents().collect { event ->
                if (event is StageEventPageChanged) onPage(event.event.pageIndex.toInt())
            }
        } catch (e: PdfException) {
            Log.w("Reader", e.detail) // the document closed, say
        }
    }
    StageReader(session.reader, Modifier.fillMaxSize())
    // endregion
}

/** The model [CalmReader] shows: a page or a spread at a time, and links. */
fun calmReaderModel(): PdfReaderModel {
    // region calm-model
    val model = PdfReaderModel(
        features = setOf(PdfReaderModel.Feature.LINKS),
        configure = {
            it.stage(
                StageConfig(
                    settings = StageSettingsPatch(
                        flow = StageFlow.PAGED,
                        layout = StageLayout.HORIZONTAL,
                        zoom = ZoomSpecMode(ZoomMode.FIT_PAGE),
                    ),
                    responsive = listOf(
                        StageResponsiveRule("wide", StageBoxQuery(minWidth = 840.0), StageSettingsPatch(spread = StageSpreadMode.EVEN)),
                    ),
                ),
            )
        },
    )
    // endregion
    return model
}

/** Writes a page as a PNG at 144 DPI, without its annotations. */
suspend fun exportPage(viewer: PdfViewer, document: DocumentInfo, page: PageRef, out: OutputStream) {
    // region export-page
    val info = viewer.page(page, document) ?: return
    val rendered = viewer.render(document).renderPage(
        page,
        RenderPageOptions(
            scale = 2.0, // 2 pixels a point is 144 DPI
            // Without this, a page the file stores turned, as many scans are, comes out sideways.
            rotation = info.geometry.turn,
            // No annotations also leaves the form fields out, so ask for them.
            includeAnnotations = false,
            includeFormFields = true,
        ),
    )
    withContext(Dispatchers.IO) {
        rendered.image.toBitmap().compress(Bitmap.CompressFormat.PNG, 100, out)
    }
    // endregion
}

/** Part of a page, sharp enough to read. */
suspend fun renderPart(viewer: PdfViewer, document: DocumentInfo, page: PageRef): Bitmap {
    // region render-part
    val part = viewer.render(document).renderPage(
        page,
        // 200 by 100 points at 4 pixels a point: 800 by 400 pixels.
        RenderPageOptions(rect = Rect(72.0, 72.0, 200.0, 100.0), scale = 4.0),
    )
    return part.image.toBitmap()
    // endregion
}

/** Small pictures of several pages, with the ones that failed left out. */
suspend fun renderPreviews(viewer: PdfViewer, document: DocumentInfo): Map<PageRef, Bitmap> {
    // region render-batch
    val pages = viewer.pages(document).take(12).associateBy { it.page }
    val batch = viewer.render(document).renderPages(pages.keys.toList(), RenderPageOptions(width = 300.0))
    for (failure in batch.failed) Log.w("Previews", "${failure.page}: ${failure.error.message}")
    // The options are the same for every page, so turn each picture as its page is turned.
    return batch.applied.associate { it.page to pages.getValue(it.page).geometry.toDisplay(it.rendered.image.toBitmap()) }
    // endregion
}

/** A cover picture, for a session that may only have thumbnails too. */
suspend fun coverPicture(viewer: PdfViewer, document: DocumentInfo): Bitmap? {
    // region thumbnail
    val render = viewer.render(document)
    if (!render.canRenderThumbnail()) return null
    val first = viewer.pages(document).firstOrNull() ?: return null
    return first.geometry.toDisplay(render.renderThumbnail(first.page).image.toBitmap())
    // endregion
}

/** One page on its own, turned as the document has it and drawn again after an edit. */
@Composable
fun PageCard(viewer: PdfViewer, document: DocumentInfo, page: PageInfo, width: Dp) {
    // region single-page
    val render by produceState<RenderCapability?>(null, viewer, document.id) {
        value = try {
            viewer.render(document)
        } catch (e: PdfException) {
            Log.w("PageCard", e.detail) // the document closed, say
            null
        }
    }
    val source = render ?: return
    val revisions = remember(source) { RenderRevisions(source) }
    LaunchedEffect(revisions) { revisions.run() }
    val counts by revisions.revisions.collectAsState()

    // The box has the shape of the page as shown, with its sides swapped for a page on its side.
    val shown = page.geometry.displaySize
    val dpPerPoint = width.value / shown.width
    Box(Modifier.size(width, (shown.height * dpPerPoint).dp), contentAlignment = Alignment.Center) {
        PageImageView(
            source,
            page.page,
            scale = dpPerPoint * LocalDensity.current.density,
            // The view has the page's unturned shape, even where that's larger than the box. Then it turns.
            modifier = Modifier
                .requiredSize((page.width * dpPerPoint).dp, (page.height * dpPerPoint).dp)
                .rotate(page.rotation.toFloat()),
            revision = counts[page.page] ?: 0,
        )
    }
    // endregion
}

/** Switches to the snapshot tool and hands over each picture taken. */
suspend fun takeSnapshots(viewer: PdfViewer, document: DocumentInfo, onPicture: (Bitmap) -> Unit) {
    // region snapshot
    val render = viewer.render(document)
    if (!render.canSnapshot()) return
    viewer.interaction(document).activateTool(ToolId.SNAPSHOT)
    // null means the snapshot was let go.
    render.observeSnapshotChanges().collect { snapshot ->
        if (snapshot == null) return@collect
        try {
            onPicture(snapshot.image().image.toBitmap())
        } catch (e: PdfException) {
            Log.w("Snapshot", e.detail) // a new press or another tool cancelled it, say
        }
    }
    // endregion
}

/** Draws one page into a canvas: the whole-page picture first, then its tiles as they arrive. */
suspend fun paintTiles(
    render: RenderCapability,
    demand: RenderViewDemand,
    page: PageInfo,
    pixelsPerPoint: Double,
    visible: Rect,
    canvas: Canvas,
) {
    // region custom-surface
    val s = pixelsPerPoint.toFloat()
    fun draw(bitmap: Bitmap, at: Rect) {
        val r = at.toRectF()
        canvas.drawBitmap(bitmap, null, RectF(r.left * s, r.top * s, r.right * s, r.bottom * s), null)
    }
    // The whole page, at most 640 pixels wide unless the settings say otherwise.
    draw(render.renderSource(page.page, pixelsPerPoint).image.toBitmap(), Rect(0.0, 0.0, page.width, page.height))

    demand.setDemand(page.page, RenderPageViewDemand(desiredDeviceWidth = page.width * pixelsPerPoint, visibleRect = visible))
    val painted = mutableSetOf<String>()
    var stamp: String? = null
    var quietPolls = 0
    // A tile that fails never arrives, so stop after five seconds.
    withTimeoutOrNull(5.seconds) {
        // After a zoom, new tiles are asked for only once `tiles.settleMs` (150 ms) has passed. So
        // finish when nothing has changed for 8 polls, about 250 ms.
        while (quietPolls < 8) {
            val plan = demand.plan(page.page)
            // Coarse tiles first. While the picture above is sharp enough, there are none.
            for (tile in plan.paint.sortedBy { it.z }) {
                if (tile.key in painted) continue
                val image = demand.tileImage(page.page, tile.key) ?: continue
                draw(image.image.toBitmap(), tile.rect)
                painted += tile.key
                // Lets the plan drop the coarser tile this one covers.
                demand.markPainted(page.page, tile.key)
            }
            val waiting = plan.fetching.isNotEmpty() || (plan.engaged && plan.paint.isEmpty()) ||
                plan.paint.any { it.key !in painted }
            quietPolls = if (waiting || plan.stamp != stamp) 0 else quietPolls + 1
            stamp = plan.stamp
            delay(32)
        }
    }
    // endregion
}

/** A reply count on the corner of every annotation people have answered. */
@Composable
fun ReaderWithReplyBadges(model: PdfReaderModel) {
    // region badge
    val phase by model.phase.collectAsState()
    val session = (phase as? PdfReaderModel.Phase.Ready)?.session
    val badges by produceState(emptyList<Pair<AnnotationInfo, Int>>(), session) {
        value = emptyList()
        if (session == null) return@produceState
        try {
            val annotations = session.viewer.annotations(session.document)
            suspend fun read() = annotations.threads.threads()
                .filter { it.replies.isNotEmpty() }
                .mapNotNull { thread -> annotations.get(thread.root.annotationRef)?.let { it to thread.replies.size } }
            coroutineScope {
                launch(start = CoroutineStart.UNDISPATCHED) {
                    annotations.observeEvents().collect { event ->
                        if (event is AnnotationEventCreated || event is AnnotationEventUpdated ||
                            event is AnnotationEventDeleted || event is AnnotationEventResynced
                        ) {
                            value = read()
                        }
                    }
                }
                value = read()
            }
        } catch (e: PdfException) {
            Log.w("Reader", e.detail) // the document closed, say
        }
    }
    PdfReader(
        model,
        Modifier.fillMaxSize(),
        pageOverlay = { visiblePage, shown ->
            val info = shown.pageInfo(visiblePage)
            if (info != null) {
                Box(Modifier.fillMaxSize(), contentAlignment = AbsoluteAlignment.TopLeft) {
                    for ((annotation, replies) in badges.filter { it.first.page == visiblePage.page }) {
                        // Recomputed on every scroll and zoom.
                        val rect = visiblePage.localRect(annotation.rect, info)
                        BasicText(
                            "$replies",
                            Modifier.absoluteOffset(rect.right.dp, rect.top.dp).background(Color.Yellow).padding(2.dp),
                        )
                    }
                }
            }
        },
    )
    // endregion
}

/** Shows an annotation's comment while a mouse or trackpad pointer is over it. */
@Composable
fun ReaderWithHoverCard(session: PdfReaderModel.Session) {
    // region hover-card
    val stage = session.reader.stage
    var hovered by remember(session) { mutableStateOf<AnnotationInfo?>(null) }
    var pointer by remember(session) { mutableStateOf<Point?>(null) }
    LaunchedEffect(session) {
        try {
            val annotations = session.viewer.annotations(session.document)
            annotations.observeEvents().collect { event ->
                when (event) {
                    is AnnotationEventHoverChanged -> hovered = event.annotationRef?.let { annotations.get(it) }
                    // Read again, so the card moves along once a drag has landed.
                    is AnnotationEventUpdated -> hovered = hovered?.let { annotations.get(it.annotationRef) }
                    else -> {}
                }
            }
        } catch (e: PdfException) {
            Log.w("Reader", e.detail) // the document closed, say
        }
    }
    // The reader forwards touches only, so send the mouse's moves yourself.
    LaunchedEffect(session, pointer) {
        try {
            val at = pointer
            val hit = at?.let { stage.pageAt(it) }
            session.viewer.interaction(session.document).dispatchPointer(
                PointerSample(
                    phase = PointerPhase.MOVE,
                    viewport = at ?: Point(0.0, 0.0),
                    page = hit?.let { PointerPageHit(it.page, it.point, it.scale, it.rotation, it.zoom) },
                    modifiers = Modifiers(),
                    pointerType = PointerKind.MOUSE,
                ),
            )
        } catch (e: PdfException) {
            Log.w("Reader", e.detail)
        }
    }
    StageReader(
        session.reader,
        Modifier.fillMaxSize().pointerInput(session) {
            awaitPointerEventScope {
                while (true) {
                    val event = awaitPointerEvent()
                    val mouse = event.changes.first()
                    if (mouse.type != PointerType.Mouse || mouse.pressed) continue
                    // In dp from the reader's top left, which is what the stage takes.
                    pointer = if (event.type == PointerEventType.Exit) {
                        null
                    } else {
                        Point((mouse.position.x / density).toDouble(), (mouse.position.y / density).toDouble())
                    }
                }
            }
        },
    ) { visiblePage ->
        val annotation = hovered?.takeIf { it.page == visiblePage.page } ?: return@StageReader
        val info = session.pageInfo(visiblePage) ?: return@StageReader
        val rect = visiblePage.localRect(annotation.rect, info)
        BasicText(
            annotation.contents.orEmpty(),
            Modifier.absoluteOffset(rect.left.dp, rect.bottom.dp).background(Color.White).border(1.dp, Color.Gray).padding(8.dp),
        )
    }
    // endregion
}

// region zoom-menu
@Composable
fun ZoomBar(session: PdfReaderModel.Session) {
    val stage = session.reader.stage
    val scope = rememberCoroutineScope()
    val camera by session.reader.camera.collectAsState()
    val percent = ((camera?.zoom ?: 1.0) * 100).roundToInt()
    val mode by remember(session) { session.viewer.follow { stage.zoomMode() } }.collectAsState(null)
    var isOpen by remember { mutableStateOf(false) }

    fun zoom(action: suspend StageCapability.() -> Unit) {
        isOpen = false
        scope.launch {
            try {
                stage.action()
            } catch (e: PdfException) {
                Log.w("Reader", e.detail) // the document closed, say
            }
        }
    }

    @Composable
    fun Choice(label: String, isActive: Boolean, target: StageZoomTarget) = DropdownMenuItem(
        text = { Text(label) },
        onClick = { zoom { zoomTo(target) } },
        trailingIcon = { if (isActive) Text("✓") },
    )

    Row(verticalAlignment = Alignment.CenterVertically) {
        IconButton(onClick = { zoom { zoomOut() } }) { Text("-") }
        Box {
            TextButton(onClick = { isOpen = true }) { Text("$percent%") }
            DropdownMenu(expanded = isOpen, onDismissRequest = { isOpen = false }) {
                for ((label, fit) in listOf("Fit width" to ZoomMode.FIT_WIDTH, "Fit page" to ZoomMode.FIT_PAGE)) {
                    val isActive = (mode as? StageZoomModeMode)?.mode == fit
                    Choice(label, isActive, StageZoomTargetSpec(ZoomSpecMode(fit)))
                }
                for (level in listOf(50, 100, 150, 200)) {
                    // While a fit is on, the level it happens to give isn't the user's choice.
                    val isActive = mode !is StageZoomModeMode && percent == level
                    Choice("$level%", isActive, StageZoomTargetLevel(level / 100.0))
                }
            }
        }
        IconButton(onClick = { zoom { zoomIn() } }) { Text("+") }
    }
}
// endregion

// region page-field
@Composable
fun PageField(session: PdfReaderModel.Session) {
    val stage = session.reader.stage
    val scope = rememberCoroutineScope()
    val focus = LocalFocusManager.current
    val count by remember(session) { session.viewer.follow { stage.pageCount().toInt() } }.collectAsState(session.pages.size)
    val shown by remember(session) {
        session.viewer.follow { stage.currentItemPages().joinToString("-") { "${it.index + 1u}" } }
    }.collectAsState("")
    var typed by remember(session) { mutableStateOf("") }
    var isEditing by remember(session) { mutableStateOf(false) }

    Row(verticalAlignment = Alignment.CenterVertically) {
        TextField(
            value = if (isEditing) typed else shown,
            onValueChange = { typed = it.filter(Char::isDigit) },
            modifier = Modifier.width(88.dp).onFocusChanged {
                // Empty on the way in, and the current page again on the way out.
                typed = ""
                isEditing = it.isFocused
            },
            singleLine = true,
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number, imeAction = ImeAction.Done),
            keyboardActions = KeyboardActions(
                onDone = {
                    val number = typed.toIntOrNull()
                    if (number != null && number in 1..count) {
                        scope.launch {
                            try {
                                stage.goToPageIndex(number - 1)
                            } catch (e: PdfException) {
                                Log.w("Reader", e.detail) // the document closed, say
                            }
                        }
                    }
                    focus.clearFocus()
                },
            ),
        )
        Text(" of $count")
    }
}
// endregion

/** A reader model that keeps room under each page. */
fun modelWithPageNumbers(): PdfReaderModel {
    val room = PageFrameInsets(top = 0.0, right = 0.0, bottom = 24.0, left = 0.0)
    return PdfReaderModel(configure = { it.stage(StageConfig(settings = StageSettingsPatch(pageFrame = room))) })
}

/** Each page's number, in the room its frame keeps. */
@Composable
fun ReaderWithPageNumbers(model: PdfReaderModel) {
    // region page-numbers
    // The model's stage config has `pageFrame = PageFrameInsets(top = 0.0, right = 0.0, bottom = 24.0, left = 0.0)`.
    PdfReader(
        model,
        Modifier.fillMaxSize(),
        pageOverlay = { visiblePage, _ ->
            Box(Modifier.fillMaxSize(), contentAlignment = Alignment.BottomCenter) {
                BasicText("${visiblePage.pageIndex + 1u}", Modifier.offset(y = 24.dp).height(24.dp))
            }
        },
    )
    // endregion
}

// region layout-menu
@Composable
fun LayoutMenu(session: PdfReaderModel.Session) {
    val stage = session.reader.stage
    val scope = rememberCoroutineScope()
    val settings by remember(session) { session.viewer.follow { stage.settings() } }.collectAsState(null)
    var isOpen by remember { mutableStateOf(false) }

    @Composable
    fun Choice(label: String, isActive: Boolean, patch: StageSettingsPatch) = DropdownMenuItem(
        text = { Text(label) },
        trailingIcon = { if (isActive) Text("✓") },
        onClick = {
            isOpen = false
            scope.launch {
                try {
                    stage.updateSettings(patch)
                } catch (e: PdfException) {
                    Log.w("Reader", e.detail) // the document closed, say
                }
            }
        },
    )

    Box {
        TextButton(onClick = { isOpen = true }) { Text("Layout") }
        DropdownMenu(expanded = isOpen, onDismissRequest = { isOpen = false }) {
            Choice("One page", settings?.spread == StageSpreadMode.NONE, StageSettingsPatch(spread = StageSpreadMode.NONE))
            Choice("Two pages", settings?.spread == StageSpreadMode.ODD, StageSettingsPatch(spread = StageSpreadMode.ODD))
            Choice("Scroll", settings?.flow == StageFlow.CONTINUOUS, StageSettingsPatch(flow = StageFlow.CONTINUOUS))
            Choice("Turn pages", settings?.flow == StageFlow.PAGED, StageSettingsPatch(flow = StageFlow.PAGED))
        }
    }
}
// endregion

/** One page at a time, whole and centered, as slides. */
suspend fun present(stage: StageCapability) {
    // region presentation
    val center = StageAlignValueNamed(StageAlign.CENTER)
    val centered = StageAlignmentValue(center, center)
    stage.updateSettings(
        StageSettingsPatch(
            flow = StageFlow.PAGED,
            zoom = ZoomSpecMode(ZoomMode.FIT_PAGE),
            arrivalAlign = StageArrivalAlignment(StageArrivalAlignValueAlign(center), StageArrivalAlignValueAlign(center)),
            zoomAlign = centered,
            anchorAlign = centered,
        ),
    )
    // endregion
}

/** The next page, at its top, without moving sideways. */
suspend fun nextPageInTheSameColumn(stage: StageCapability) {
    // region arrival
    stage.nextPage(
        StageGoToOptions(
            arrivalAlign = StagePartialArrivalAlignment(
                x = StageArrivalAlignValueKeep,
                y = StageArrivalAlignValueAlign(StageAlignValueNamed(StageAlign.START)),
            ),
        ),
    )
    // endregion
}

// region places
/** A spot worth going to. [rect] is in page space. */
class Place(val title: String, val page: PageRef, val rect: Rect)

@Composable
fun ReaderWithPlaces(session: PdfReaderModel.Session, places: List<Place>) {
    var chosen by remember(session) { mutableStateOf<Place?>(null) }
    val scope = rememberCoroutineScope()
    fun show(place: Place) {
        chosen = place
        // Not an effect on `chosen`: a second tap on the same place has to go there again.
        scope.launch {
            try {
                session.reader.stage.reveal(place.page, StageRevealOptions(rect = place.rect))
            } catch (e: PdfException) {
                Log.w("Reader", e.detail) // the document closed, say
            }
        }
    }
    Row(Modifier.fillMaxSize()) {
        Column(Modifier.width(200.dp)) {
            for (place in places) {
                TextButton(onClick = { show(place) }) { Text(if (place == chosen) "● ${place.title}" else place.title) }
            }
        }
        StageReader(session.reader, Modifier.weight(1f).fillMaxHeight()) { visiblePage ->
            val place = chosen?.takeIf { it.page == visiblePage.page } ?: return@StageReader
            val info = session.pageInfo(visiblePage) ?: return@StageReader
            val rect = visiblePage.localRect(place.rect, info)
            Box(Modifier.fillMaxSize(), contentAlignment = AbsoluteAlignment.TopLeft) {
                Box(Modifier.absoluteOffset(rect.left.dp, rect.top.dp).size(rect.width().dp, rect.height().dp).border(2.dp, Color.Red))
            }
        }
    }
}
// endregion

/** The rows of a contents list for one known document. Pass the one that's tapped to `goToDestination`. */
fun contents(pages: List<PageInfo>): Map<String, StagePageDestination> {
    // region contents
    val rows = mapOf(
        "Introduction" to StagePageDestinationFit(pages[0].page),
        // Halfway down the page, at the zoom the reader has.
        "Method" to StagePageDestinationXyz(pages[1].page, 0.0, pages[1].height / 2, zoom = null),
        "Figure 1" to StagePageDestinationFitR(pages[2].page, 72.0, 120.0, 300.0, 200.0),
    )
    // endregion
    return rows
}

// region print-scale
/** Pixels per point for a print at [dpi], or as much as the document allows. null when it may not be printed. */
suspend fun printScale(viewer: PdfViewer, document: DocumentInfo, dpi: Double): Double? = when {
    viewer.allows(DocumentPermission.PRINT_HIGH, document) -> dpi / 72
    viewer.allows(DocumentPermission.PRINT, document) -> minOf(dpi, 150.0) / 72
    else -> null
}
// endregion

// region approval-card
@Composable
fun ApprovalCard(hovered: AnnotationInfo?, visiblePage: StageVisiblePage, info: PageInfo) {
    val approved = hovered?.takeIf { it.stamp?.name == "Approved" }
    var shown by remember { mutableStateOf<AnnotationInfo?>(null) }
    val mouse = remember { MutableInteractionSource() }
    val isOnCard by mouse.collectIsHoveredAsState()
    LaunchedEffect(approved, isOnCard) {
        if (approved != null) {
            shown = approved
        } else if (!isOnCard) {
            delay(300) // time to get from the stamp to the card
            shown = null
        }
    }
    val stamp = shown?.takeIf { it.page == visiblePage.page } ?: return
    val rect = visiblePage.localRect(stamp.rect, info)
    BasicText(
        "Approved by ${stamp.author ?: "somebody"}",
        Modifier.absoluteOffset(rect.left.dp, rect.bottom.dp).hoverable(mouse).background(Color.White).border(1.dp, Color.Gray).padding(8.dp),
    )
}
// endregion

// region pinned-button
@Composable
fun StampButtons(stamps: List<AnnotationInfo>, visiblePage: StageVisiblePage, info: PageInfo, onDetails: (AnnotationInfo) -> Unit) {
    Box(Modifier.fillMaxSize(), contentAlignment = AbsoluteAlignment.TopLeft) {
        for (stamp in stamps.filter { it.page == visiblePage.page }) {
            val rect = visiblePage.localRect(stamp.rect, info)
            BasicText(
                "Details",
                Modifier.absoluteOffset(rect.left.dp, rect.bottom.dp).clickable { onDetails(stamp) }.background(Color.White).padding(8.dp),
            )
        }
    }
}
// endregion

// region annotation-button
@Composable
fun TickableStamp(
    stamp: AnnotationInfo,
    visiblePage: StageVisiblePage,
    info: PageInfo,
    activeTool: ToolId?,
    isTicked: Boolean,
    onTick: () -> Unit,
) {
    val rect = visiblePage.localRect(stamp.rect, info)
    val press = if (activeTool == ToolId.POINTER) Modifier.clickable(onClick = onTick) else Modifier
    Box(Modifier.fillMaxSize(), contentAlignment = AbsoluteAlignment.TopLeft) {
        Box(Modifier.absoluteOffset(rect.left.dp, rect.top.dp).size(rect.width().dp, rect.height().dp).then(press)) {
            if (isTicked) BasicText("✓")
        }
    }
}
// endregion
