package com.embedpdf.compose

import android.content.Context
import android.view.ViewConfiguration
import android.view.accessibility.AccessibilityManager
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.absoluteOffset
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.wrapContentSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.AbsoluteAlignment
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.PointerInputChange
import androidx.compose.ui.input.pointer.PointerInputScope
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChanged
import androidx.compose.ui.input.pointer.util.VelocityTracker
import androidx.compose.ui.unit.Velocity
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalViewConfiguration
import androidx.compose.ui.platform.ViewConfiguration as PointerViewConfiguration
import androidx.compose.ui.res.stringResource
import androidx.compose.runtime.produceState
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.semantics.ScrollAxisRange
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.horizontalScrollAxisRange
import androidx.compose.ui.semantics.scrollBy
import androidx.compose.ui.semantics.verticalScrollAxisRange
import com.embedpdf.PdfException
import com.embedpdf.StageScrollMetrics
import com.embedpdf.StageScrollToOptions
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.core.view.ViewConfigurationCompat
import com.embedpdf.LinkActivation
import com.embedpdf.StagePageTransform
import com.embedpdf.StageVisiblePage
import com.embedpdf.models.StageReaderModel
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.launch
import kotlin.math.min
import kotlin.math.sqrt

/**
 * A scrolling, zooming reader over a document's stage. Each visible page
 * sits where the stage put it and renders at the stage's render scale.
 * Viewport units are dp: the reader passes the stage its size in dp and the
 * display density as the pixel ratio.
 *
 * A model made with an `InteractionCapability` also gets the reader's
 * touches as pointer input. A drag pans under the default tool and goes to
 * the active tool under any other ([StageReaderModel.forwardsDrags]), so a
 * drawing tool consumes the drag and the stage does not pan. The route is
 * chosen when the touch lands and holds until it lifts. A pan moves the
 * stage only once the touch passes the platform's touch slop, and leaves the
 * moves within it to the overlay, so a finger's jitter neither pans nor
 * flings. A tap goes to the hub once either way: as
 * [StageReaderModel.tapped] when its touch pans, and as the forwarded drag's
 * own down and up when it does not. Only a tap that pans can be half of a
 * double tap, and a touch whose lift the overlay takes is no tap. A second finger
 * turns the touch into a pinch: an open pan closes without a fling, a
 * forwarded drag is cancelled at the hub so the tool does not commit it, and
 * the rest of the touch zooms. A drag the system cancels is cancelled at the
 * hub too.
 *
 * [pageOverlay] is laid over each visible page, in the page's frame with its
 * origin at the page's top left; `StageVisiblePage.viewportPoint` turns a
 * point in it into a viewport point. The overlay's own gestures take
 * priority over the reader's drag, whether that drag pans or goes to the
 * active tool: a touch whose down the overlay consumes never drags the
 * reader, and a drag whose move the overlay consumes ends there, a pan with
 * no fling and a forwarded drag cancelled. Set
 * [StageReaderModel.isPanEnabled] to false when the overlay needs every
 * touch that would pan. The overlay does not take priority over the reader's
 * tap: a tap the overlay handles still reaches [StageReaderModel.tapped],
 * where a link under it activates.
 *
 * [onLinkActivation] receives each of the model's
 * [StageReaderModel.linkActivations] while the reader is composed; opening
 * a `Uri` is the app's job, and an `OpenedUri` is already with your
 * `ViewerUriOpener`. The reader runs the model while it is composed,
 * so the app does not run it as well, and a new model starts fresh. Pages lay
 * out left to right whatever the layout direction, as the stage places them.
 *
 * At a zoom where a page's side passes 30,000 pixels, the page is laid out
 * at a lower `LocalDensity` and drawn enlarged, since Compose can't measure a
 * box that large. An overlay that places what it draws in dp, or by its own
 * size, needs no change; one that keeps pixels from outside [pageOverlay]
 * misses there.
 *
 * TalkBack reads the reader as "Document pages" and each visible page as
 * "Page N of M", and scrolls the reader with its scroll actions, which the
 * reader reports through its scroll ranges in pixels.
 *
 * @param model the [StageReaderModel] for the document you want to lay out and render.
 * @sample com.embedpdf.samples.CustomReader
 */
@Composable
public fun StageReader(
    model: StageReaderModel,
    modifier: Modifier = Modifier,
    onLinkActivation: (LinkActivation) -> Unit = {},
    pageOverlay: @Composable (StageVisiblePage) -> Unit = {},
) {
    ModelScope(model) { reader ->
        // Performance: `visiblePages` changes with every camera event, so
        // each step of a pan or a pinch recomposes every visible page's row
        // and calls `pageOverlay` for each. It bites with an overlay that is
        // costly to build. Page positions in content space under one offset
        // for the camera leave the rows unchanged through a pan.
        val pages by reader.visiblePages.collectAsState()
        val zooming by reader.isZooming.collectAsState()
        val revisions by reader.revisions.revisions.collectAsState()
        val activations by rememberUpdatedState(onLinkActivation)
        val density = LocalDensity.current.density
        val context = LocalContext.current
        val wheelConfig = ViewConfiguration.get(context)
        val horizontalFactor = ViewConfigurationCompat.getScaledHorizontalScrollFactor(wheelConfig, context)
        val verticalFactor = ViewConfigurationCompat.getScaledVerticalScrollFactor(wheelConfig, context)
        val scope = rememberCoroutineScope()
        var size by remember { mutableStateOf(IntSize.Zero) }
        val label = stringResource(R.string.embedpdf_document_pages)
        val resources = LocalResources.current
        val pageLabel = { number: Int, count: Int ->
            if (count > 0) {
                resources.getString(R.string.embedpdf_page_of, number, count)
            } else {
                resources.getString(R.string.embedpdf_page_number, number)
            }
        }
        val camera by reader.camera.collectAsState()
        // Accessibility reads the scroll position from the stage, so the
        // metrics are read only while an accessibility service is on.
        // Performance: then one engine round trip per camera event, so a pan
        // or a pinch reads the metrics at each step; a model flow that
        // carries them with the camera removes the reads.
        val accessibility = rememberAccessibilityEnabled()
        val metrics by produceState<StageScrollMetrics?>(null, reader, camera, size, accessibility) {
            value = if (accessibility) readOrNull { reader.stage.scrollMetrics() } else null
        }
        val visibleSet = pages.map { it.page }
        val pageCount by produceState(0, reader, visibleSet) {
            value = readOrNull { reader.stage.pageCount() } ?: value
        }

        LaunchedEffect(reader) { reader.run() }
        LaunchedEffect(reader) { reader.linkActivations.collect { activations(it) } }
        LaunchedEffect(reader, size, density) {
            if (size != IntSize.Zero) reader.sizeChanged(size.width / density, size.height / density, density)
        }

        Box(
            modifier
                .clipToBounds()
                .onSizeChanged { size = it }
                .semantics {
                    contentDescription = label
                    metrics?.let { scroll ->
                        // In pixels, as the platform's scroll actions measure.
                        if (scroll.scrollableX) {
                            horizontalScrollAxisRange = ScrollAxisRange(
                                value = { (scroll.scrollLeft * density).toFloat() },
                                maxValue = { ((scroll.scrollWidth - scroll.clientWidth) * density).toFloat().coerceAtLeast(0f) },
                            )
                        }
                        if (scroll.scrollableY) {
                            verticalScrollAxisRange = ScrollAxisRange(
                                value = { (scroll.scrollTop * density).toFloat() },
                                maxValue = { ((scroll.scrollHeight - scroll.clientHeight) * density).toFloat().coerceAtLeast(0f) },
                            )
                        }
                        // False at an edge the scroll would push against, from the metrics last read.
                        scrollBy { x, y ->
                            val left = (x / density).toDouble()
                            val top = (y / density).toDouble()
                            if (!scroll.canScroll(left, top)) return@scrollBy false
                            reader.stage.scrollBy(StageScrollToOptions(left = left, top = top))
                            true
                        }
                    }
                }
                .pointerInput(reader) { readerGestures(reader, scope) }
                .pointerInput(reader, horizontalFactor, verticalFactor) {
                    readerWheel(reader, scope, horizontalFactor, verticalFactor)
                },
            contentAlignment = AbsoluteAlignment.TopLeft,
        ) {
            for (page in pages) {
                key(page.page.pageObjectNumber) {
                    val scale = layoutScale(page.transform, density)
                    Box(
                        // Unbounded, so a page larger than the reader keeps the
                        // stage's size, and from the top left, where a required
                        // size would centre what doesn't fit.
                        Modifier
                            .absoluteOffset(page.screenX.dp, page.screenY.dp)
                            .wrapContentSize(AbsoluteAlignment.TopLeft, unbounded = true),
                    ) {
                        ScaledLayout(scale) {
                            Box(
                                Modifier
                                    .then(if (scale > 1) Modifier.enlarged(scale) else Modifier)
                                    .size(page.transform.viewWidth.dp, page.transform.viewHeight.dp)
                                    .semantics { contentDescription = pageLabel(page.pageIndex.toInt() + 1, pageCount) },
                                contentAlignment = AbsoluteAlignment.TopLeft,
                            ) {
                                val transform = page.transform
                                PageImageView(
                                    reader.render,
                                    page.page,
                                    pageRenderScale(page, zooming),
                                    // The render is unturned, so it is laid out in the page's
                                    // unturned shape and turned about the box's centre.
                                    // `requiredSize` centres the side the box is shorter on.
                                    Modifier
                                        .align(Alignment.Center)
                                        .requiredSize(transform.contentWidth.dp, transform.contentHeight.dp)
                                        .rotate(transform.rotation.toFloat()),
                                    revision = revisions[page.page] ?: 0,
                                    onPresented = { revision -> reader.pagePresented(page.page, revision) },
                                )
                                pageOverlay(page)
                            }
                        }
                    }
                }
            }
        }
    }
}

/** The most pixels a page renders at while none of it is on screen: 2560 by 2560, 25 MB of RGBA. */
private const val MAX_OFF_SCREEN_PAGE_PIXELS: Double = 2560.0 * 2560.0

/**
 * The scale [page]'s picture renders at: [StageReaderModel.renderScale] for
 * the page's size in points. The stage lists pages past each end of the
 * viewport ahead of a scroll, with an empty visible rect. Those stay within
 * [MAX_OFF_SCREEN_PAGE_PIXELS], so a deep zoom doesn't hold a full-size
 * picture for each page nobody sees.
 */
internal fun pageRenderScale(page: StageVisiblePage, zooming: Boolean): Double {
    val transform = page.transform
    // The transform's content size is in view points.
    val width = transform.contentWidth / transform.viewScale
    val height = transform.contentHeight / transform.viewScale
    val scale = StageReaderModel.renderScale(transform.renderScale, width, height, zooming)
    if (page.visibleRect.width > 0 && page.visibleRect.height > 0) return scale
    return min(scale, sqrt(MAX_OFF_SCREEN_PAGE_PIXELS / (width * height)))
}

/** The longest side of a page in layout pixels: Compose's constraints hold any two sides under 32767. */
private const val MAX_LAYOUT_SIDE = 30_000.0

/**
 * How many screen pixels one layout pixel of a page covers: 1, or at a deep
 * zoom the power of two that keeps the page's sides within
 * [MAX_LAYOUT_SIDE]. A power of two, so a pinch changes the page's density
 * only where the scale doubles.
 */
private fun layoutScale(transform: StagePageTransform, density: Float): Int {
    val side = maxOf(transform.viewWidth, transform.viewHeight) * density
    var scale = 1
    while (side / scale > MAX_LAYOUT_SIDE) scale *= 2
    return scale
}

/** Draws and hit tests the content [scale] times as large, from its top left. */
private fun Modifier.enlarged(scale: Int): Modifier = graphicsLayer {
    scaleX = scale.toFloat()
    scaleY = scale.toFloat()
    transformOrigin = TransformOrigin(0f, 0f)
}

/**
 * Lays [content] out at a density [scale] times lower, for [enlarged] to
 * draw at full size. Sizes in dp keep their size on screen, and so does the
 * touch slop, which is in pixels.
 */
@Composable
private fun ScaledLayout(scale: Int, content: @Composable () -> Unit) {
    val density = LocalDensity.current
    val configuration = LocalViewConfiguration.current
    val scaled = remember(configuration, scale) {
        if (scale == 1) {
            configuration
        } else {
            object : PointerViewConfiguration by configuration {
                override val touchSlop: Float get() = configuration.touchSlop / scale
            }
        }
    }
    CompositionLocalProvider(
        LocalDensity provides if (scale == 1) density else Density(density.density / scale, density.fontScale),
        LocalViewConfiguration provides scaled,
        content = content,
    )
}

/** Whether a scroll by [left] and [top] viewport dp moves the stage on either axis. */
internal fun StageScrollMetrics.canScroll(left: Double, top: Double): Boolean {
    val maxLeft = (scrollWidth - clientWidth).coerceAtLeast(0.0)
    val maxTop = (scrollHeight - clientHeight).coerceAtLeast(0.0)
    val alongX = scrollableX && ((left > 0 && scrollLeft < maxLeft) || (left < 0 && scrollLeft > 0))
    val alongY = scrollableY && ((top > 0 && scrollTop < maxTop) || (top < 0 && scrollTop > 0))
    return alongX || alongY
}

/** Whether an accessibility service is on, following it as it changes. */
@Composable
private fun rememberAccessibilityEnabled(): Boolean {
    val context = LocalContext.current
    val manager = remember(context) { context.getSystemService(Context.ACCESSIBILITY_SERVICE) as AccessibilityManager }
    var enabled by remember(manager) { mutableStateOf(manager.isEnabled) }
    DisposableEffect(manager) {
        val listener = AccessibilityManager.AccessibilityStateChangeListener { enabled = it }
        manager.addAccessibilityStateChangeListener(listener)
        enabled = manager.isEnabled
        onDispose { manager.removeAccessibilityStateChangeListener(listener) }
    }
    return enabled
}

/** [read]'s value, or `null` when the stage refuses, as after its document closes. */
private suspend fun <T> readOrNull(read: suspend () -> T): T? = try {
    read()
} catch (e: PdfException) {
    null
}

/** Where a touch's drag goes, chosen when it lands. */
private enum class DragRoute { PAN, TOOL, NONE }

private fun CoroutineScope.sendReaderCall(call: suspend () -> Unit) {
    // Undispatched, so calls reach the model's queues in the order made.
    launch(start = CoroutineStart.UNDISPATCHED) {
        try {
            call()
        } catch (e: PdfException) {
            // Closing the viewer ends run() and drops pending input calls.
            if (e.code != PdfException.Code.OPERATION_CANCELLED) throw e
        }
    }
}

private suspend fun PointerInputScope.readerWheel(
    reader: StageReaderModel,
    scope: CoroutineScope,
    horizontalFactor: Float,
    verticalFactor: Float,
) = awaitPointerEventScope {
    while (true) {
        val event = awaitPointerEvent()
        if (event.type != PointerEventType.Scroll || event.changes.any { it.isConsumed }) continue
        for (change in event.changes) {
            change.consume()
            val dx = -change.scrollDelta.x * horizontalFactor / density
            val dy = -change.scrollDelta.y * verticalFactor / density
            scope.sendReaderCall { reader.wheelScrolled(dx, dy, change.uptimeMillis) }
        }
    }
}

/**
 * Routes each touch to the model: a pan, a forwarded tool drag or nothing,
 * then a pinch once a second finger lands, a tap and a double tap. Positions
 * reach the model in dp.
 */
private suspend fun PointerInputScope.readerGestures(reader: StageReaderModel, scope: CoroutineScope) {
    // Kept across touches, for the double tap.
    var lastTapUptime: Long? = null
    var lastTapPosition = Offset.Zero

    fun send(call: suspend () -> Unit) = scope.sendReaderCall(call)

    fun dp(position: Offset): Offset = position / density

    awaitEachGesture {
        val down = awaitFirstDown(requireUnconsumed = false)
        val start = dp(down.position)
        var route = when {
            // The overlay took the touch.
            down.isConsumed -> DragRoute.NONE
            reader.forwardsDrags.value -> DragRoute.TOOL
            reader.isPanEnabled -> DragRoute.PAN
            else -> DragRoute.NONE
        }
        // Whether the hub has this touch's down and up from the drag already.
        val forwarded = route == DragRoute.TOOL
        val velocity = VelocityTracker()
        velocity.addPosition(down.uptimeMillis, down.position)
        when (route) {
            DragRoute.TOOL -> {
                reader.pointerDown(start.x, start.y)
                down.consume()
            }
            DragRoute.PAN -> {
                send { reader.dragChanged(0f, 0f) }
                down.consume()
            }
            DragRoute.NONE -> {}
        }
        var moved = false
        // Where the pan's translation is measured from: the point where the
        // finger crossed the slop, so the stage does not jump by the slop.
        var panOrigin = start
        var pinchStart: Pair<Float, Offset>? = null
        var pinchEnded = false
        var lifted = false

        /** Closes the drag without its natural end: a pan with no fling, a forwarded drag cancelled. */
        fun drop() {
            when (route) {
                DragRoute.PAN -> send { reader.dragCancelled() }
                DragRoute.TOOL -> reader.pointerCancelled()
                DragRoute.NONE -> {}
            }
            route = DragRoute.NONE
        }

        try {
            while (true) {
                val event = awaitPointerEvent()
                val pressed = event.changes.filter { it.pressed }
                if (pressed.size >= 2 || pinchStart != null) {
                    if (pinchStart == null) {
                        // The pinch cancels a forwarded drag at the hub itself.
                        if (route == DragRoute.PAN) drop() else route = DragRoute.NONE
                        moved = true
                        pinchStart = span(pressed) to centroid(pressed)
                    }
                    val (startSpan, center) = pinchStart
                    if (pressed.size >= 2 && !pinchEnded && startSpan > 0f) {
                        val anchor = dp(center)
                        reader.magnifyChanged(span(pressed) / startSpan, anchor.x, anchor.y)
                    } else if (pressed.size < 2 && !pinchEnded) {
                        // The pinch ends with its second finger; the rest of the touch does nothing.
                        pinchEnded = true
                        send { reader.magnifyEnded() }
                    }
                    event.changes.forEach(PointerInputChange::consume)
                    if (pressed.isEmpty()) {
                        lifted = true
                        break
                    }
                    continue
                }
                val change = event.changes.firstOrNull { it.id == down.id } ?: break
                if (!change.pressed) {
                    lifted = true
                    velocity.addPosition(change.uptimeMillis, change.position)
                    val end = dp(change.position)
                    var doubled = false
                    when {
                        // An overlay took the lift, as a text selection armed
                        // by a long press does: no tap, and no half of a double tap.
                        change.isConsumed -> lastTapUptime = null
                        // The tool had this touch's down and up; it is not a tap
                        // of the reader's, and a double tap would zoom under the tool.
                        forwarded -> lastTapUptime = null
                        !moved -> {
                            reader.tapped(end.x, end.y)
                            val previous = lastTapUptime
                            doubled = previous != null &&
                                change.uptimeMillis - previous <= viewConfiguration.doubleTapTimeoutMillis &&
                                (change.position - lastTapPosition).getDistance() <= viewConfiguration.touchSlop * 4
                            lastTapUptime = if (doubled) null else change.uptimeMillis
                            lastTapPosition = change.position
                        }
                    }
                    when (route) {
                        DragRoute.PAN -> {
                            // A touch that never passed the slop is a tap: it ends with no fling.
                            val fling = if (moved) velocity.calculateVelocity() else Velocity.Zero
                            send {
                                reader.dragEnded(fling.x / density, fling.y / density)
                                // After the pan's end, whose stage gesture would stop the zoom it starts.
                                if (doubled) reader.doubleTapped(end.x, end.y)
                            }
                            change.consume()
                        }
                        DragRoute.TOOL -> {
                            reader.pointerUp(end.x, end.y)
                            change.consume()
                        }
                        DragRoute.NONE -> {}
                    }
                    if (doubled && route != DragRoute.PAN) send { reader.doubleTapped(end.x, end.y) }
                    break
                }
                val travel = change.position - down.position
                val distance = travel.getDistance()
                if (!moved && distance > viewConfiguration.touchSlop) {
                    moved = true
                    panOrigin = dp(down.position + travel * (viewConfiguration.touchSlop / distance))
                }
                // An overlay took the move, or the pan was switched off under it.
                if (change.isConsumed || (route == DragRoute.PAN && !reader.isPanEnabled)) {
                    drop()
                    continue
                }
                if (!change.positionChanged()) continue
                velocity.addPosition(change.uptimeMillis, change.position)
                // Within the slop a pan neither moves nor takes the move, so a
                // finger's jitter does not pan and an overlay's long press,
                // which a taken move would cancel, still arms.
                if (route == DragRoute.PAN && !moved) continue
                val at = dp(change.position)
                when (route) {
                    DragRoute.PAN -> {
                        send { reader.dragChanged(at.x - panOrigin.x, at.y - panOrigin.y) }
                        change.consume()
                    }
                    DragRoute.TOOL -> {
                        reader.pointerMoved(at.x, at.y)
                        change.consume()
                    }
                    DragRoute.NONE -> {}
                }
            }
        } finally {
            // Cancelled: the pointer input restarted, or the touch went away unlifted.
            if (!lifted) {
                drop()
                if (pinchStart != null && !pinchEnded) send { reader.magnifyEnded() }
            }
        }
    }
}

/** The mean distance of the pointers from their centroid. */
private fun span(pointers: List<PointerInputChange>): Float {
    if (pointers.size < 2) return 0f
    val center = centroid(pointers)
    return pointers.map { (it.position - center).getDistance() }.average().toFloat()
}

private fun centroid(pointers: List<PointerInputChange>): Offset {
    if (pointers.isEmpty()) return Offset.Zero
    var sum = Offset.Zero
    for (pointer in pointers) sum += pointer.position
    return sum / pointers.size.toFloat()
}
