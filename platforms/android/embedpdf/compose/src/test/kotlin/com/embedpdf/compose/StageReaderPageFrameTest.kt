package com.embedpdf.compose

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.RectF
import androidx.activity.ComponentActivity
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.test.click
import androidx.compose.ui.test.hasProgressBarRangeInfo
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithTag
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.unit.dp
import com.embedpdf.EmbedPdfTestRunner
import com.embedpdf.Point
import com.embedpdf.Rect
import com.embedpdf.RedactionConfig
import com.embedpdf.RedactionPageStatus
import com.embedpdf.RenderConfig
import com.embedpdf.RenderPageOptions
import com.embedpdf.RenderRotation
import com.embedpdf.SearchConfig
import com.embedpdf.SearchQuery
import com.embedpdf.StageCapability
import com.embedpdf.StageConfig
import com.embedpdf.StageScrollToOptions
import com.embedpdf.StageVisiblePage
import com.embedpdf.StageZoomTargetLevel
import com.embedpdf.ToolId
import com.embedpdf.ViewerConfig
import com.embedpdf.annotations
import com.embedpdf.interaction
import com.embedpdf.models.StageReaderModel
import com.embedpdf.redaction
import com.embedpdf.render
import com.embedpdf.search
import com.embedpdf.stage
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import kotlin.math.abs

/** Each page's box against the stage's transform: its size, its place and its picture. */
@RunWith(EmbedPdfTestRunner::class)
@Config(sdk = [35], qualifiers = "w600dp-h800dp")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class StageReaderPageFrameTest {
    @get:Rule
    val compose = createAndroidComposeRule<ComponentActivity>()

    private class Reader(val o: Opened, val model: StageReaderModel) {
        val stage: StageCapability get() = model.stage
        /** Each tap an overlay had, in the overlay's dp. */
        val taps = mutableListOf<Pair<StageVisiblePage, Offset>>()
    }

    private fun reader(fixture: String, width: Int, height: Int): Reader {
        val o = opened(ViewerConfig(render = RenderConfig(), stage = StageConfig()), fixture)
        val r = Reader(o, engine { StageReaderModel(o.viewer.stage(o.document), o.viewer.render(o.document)) })
        compose.setContent {
            StageReader(r.model, Modifier.size(width.dp, height.dp).background(Color.White).testTag("reader")) { page ->
                Box(
                    Modifier.fillMaxSize().testTag("page-${page.pageIndex}").pointerInput(page) {
                        detectTapGestures { r.taps += page to it / density }
                    },
                )
            }
        }
        compose.pumpUntil { r.model.visiblePages.value.isNotEmpty() }
        settle(r)
        return r
    }

    /** Pumps until the reader shows what the stage last laid out, with every picture rendered. */
    private fun settle(r: Reader) {
        compose.pumpUntil(message = { "the reader did not settle" }) {
            compose.pumpFor(100)
            !engine { r.stage.isMoving() } && samePlaces(r.model.visiblePages.value, engine { r.stage.visiblePages() }) &&
                compose.onAllNodes(hasProgressBarRangeInfo(ProgressBarRangeInfo.Indeterminate)).fetchSemanticsNodes().isEmpty()
        }
        compose.pumpFor(200)
    }

    /** Equal but for the device-pixel snap, which the stage applies as a motion ends, without an event. */
    private fun samePlaces(shown: List<StageVisiblePage>, laidOut: List<StageVisiblePage>): Boolean =
        shown.map { it.page to it.transform } == laidOut.map { it.page to it.transform } &&
            shown.zip(laidOut).all { (a, b) -> abs(a.screenX - b.screenX) < 1 && abs(a.screenY - b.screenY) < 1 }

    private fun Reader.page(index: Int): StageVisiblePage = model.visiblePages.value.first { it.pageIndex.toInt() == index }

    /** The page's overlay has the stage's size for the page, at the stage's place in the reader. */
    private fun assertFrame(page: StageVisiblePage, tolerance: Double = 1.0) {
        val density = compose.density.density
        val reader = compose.onNodeWithTag("reader").fetchSemanticsNode().positionInRoot
        val overlay = compose.onNodeWithTag("page-${page.pageIndex}").fetchSemanticsNode().layoutInfo.coordinates
        val topLeft = overlay.localToRoot(Offset.Zero)
        val bottomRight = overlay.localToRoot(Offset(overlay.size.width.toFloat(), overlay.size.height.toFloat()))
        assertEquals("width", page.transform.viewWidth * density, (bottomRight.x - topLeft.x).toDouble(), tolerance)
        assertEquals("height", page.transform.viewHeight * density, (bottomRight.y - topLeft.y).toDouble(), tolerance)
        assertEquals("left", page.screenX * density, (topLeft.x - reader.x).toDouble(), 1.0)
        assertEquals("top", page.screenY * density, (topLeft.y - reader.y).toDouble(), 1.0)
    }

    /** A tap at [at] in the reader's dp reaches the overlay at the page point the stage has there. */
    private fun assertTapHitsThePagePoint(r: Reader, at: Offset) {
        val density = compose.density.density
        compose.onNodeWithTag("reader").performTouchInput { click(at * density) }
        compose.pumpUntil(message = { "no overlay had the tap" }) { r.taps.isNotEmpty() }
        val (page, local) = r.taps.single()
        val hit = checkNotNull(engine { r.stage.pageAt(Point(at.x.toDouble(), at.y.toDouble())) })
        assertEquals(hit.page, page.page)
        val scale = page.transform.viewScale
        assertEquals(hit.point.x, local.x / scale, 1.0)
        assertEquals(hit.point.y, local.y / scale, 1.0)
    }

    @Test
    fun aPageLargerThanTheReaderKeepsTheStagesSizeAndPlace() {
        val r = reader("report", 320, 296)
        try {
            engine { r.stage.zoomTo(StageZoomTargetLevel(2.0)) }
            settle(r)
            engine { r.stage.scrollTo(StageScrollToOptions(left = 400.0, top = 500.0)) }
            settle(r)
            val page = r.page(0)
            // Larger than the reader both ways, with its top left scrolled away.
            assertTrue(page.transform.viewWidth > 640 && page.transform.viewHeight > 592)
            assertTrue(page.screenX < -100 && page.screenY < -100)
            assertFrame(page)
            assertTapHitsThePagePoint(r, Offset(250f, 60f))
        } finally {
            r.o.destroy()
        }
    }

    @Test
    fun aPageAtFitWidthInAShortReaderKeepsTheStagesSizeAndPlace() {
        val r = reader("report", 320, 296)
        try {
            val page = r.page(0)
            assertTrue(page.transform.viewWidth <= 320 && page.transform.viewHeight > 300)
            assertFrame(page)
            assertTapHitsThePagePoint(r, Offset(200f, 250f))
        } finally {
            r.o.destroy()
        }
    }

    /** At a deep zoom the page is more pixels than Compose's constraints can hold. */
    @Test
    @Config(qualifiers = "w600dp-h800dp-xxhdpi")
    fun aPageAtTheDeepestZoomKeepsTheStagesSizeAndPlace() {
        val r = reader("report", 100, 90)
        try {
            for (zoom in listOf(12.0, 20.0, 64.0)) {
                engine { r.stage.zoomTo(StageZoomTargetLevel(zoom)) }
                settle(r)
                val page = r.page(0)
                assertEquals(zoom, page.transform.zoom, 0.01)
                // The size is a whole number of the layout's pixels, up to 8 of the screen's.
                assertFrame(page, tolerance = 8.0)
                r.taps.clear()
                assertTapHitsThePagePoint(r, Offset(70f, 25f))
            }
        } finally {
            r.o.destroy()
        }
    }

    @Test
    @Config(qualifiers = "w600dp-h800dp-xxhdpi")
    fun aTurnedPageAtADeepZoomShowsItsPictureInPlace() {
        val r = reader("rotated_pages", 300, 300)
        try {
            engine {
                r.stage.goToPageIndex(1)
                r.stage.zoomTo(StageZoomTargetLevel(20.0))
            }
            settle(r)
            // To the middle of the text, by its place on the turned page.
            val before = r.page(1)
            engine {
                r.stage.scrollBy(
                    StageScrollToOptions(
                        left = before.screenX + 0.894 * before.transform.viewWidth - 150,
                        top = before.screenY + 0.218 * before.transform.viewHeight - 150,
                    ),
                )
            }
            settle(r)
            val page = r.page(1)
            assertFrame(page, tolerance = 8.0)
            val frame = compose.drawnImage("reader")
            val picture = engine {
                val options = RenderPageOptions(scale = 5.0, rotation = RenderRotation.CLOCKWISE90)
                r.model.render.renderPage(page.page, options).image.toBitmap()
            }
            val expected = Bitmap.createBitmap(frame.width, frame.height, Bitmap.Config.ARGB_8888)
            val density = compose.density.density
            val left = (page.screenX * density).toFloat()
            val top = (page.screenY * density).toFloat()
            val place = RectF(left, top, left + (page.transform.viewWidth * density).toFloat(), top + (page.transform.viewHeight * density).toFloat())
            Canvas(expected).drawBitmap(picture, null, place, Paint(Paint.FILTER_BITMAP_FLAG))
            assertTrue("no ink in view", expected.hasInk())
            // The picture of the zoom before stays up until this one's render lands.
            var difference = 255.0
            compose.pumpUntil(message = { "differs by $difference" }) {
                difference = expected.differenceFrom(compose.drawnImage("reader"), listOf(0.0, 0.0, 1.0, 1.0))
                difference < 5
            }
        } finally {
            r.o.destroy()
        }
    }

    /** A page renders as many pixels as it shows, until the cap. */
    @Test
    fun aZoomedPageRendersAtTheSizeItIsShown() {
        val r = reader("report", 320, 296)
        try {
            for (zoom in listOf(1.0, 2.0, 3.0)) {
                engine { r.stage.zoomTo(StageZoomTargetLevel(zoom)) }
                settle(r)
                val page = r.page(0)
                val image = engine { r.model.render.renderPage(page.page, RenderPageOptions(scale = pageRenderScale(page, zooming = false))).image }
                val shown = page.transform.viewWidth * compose.density.density
                assertEquals("at $zoom the page shows $shown px wide", shown, image.width.toDouble(), 1.0)
            }
        } finally {
            r.o.destroy()
        }
    }

    /** At any zoom a page's picture stays within the cap, and one out of view within the smaller one. */
    @Test
    @Config(qualifiers = "w600dp-h800dp-xxhdpi")
    fun aDeepZoomKeepsEachPictureWithinItsBudget() {
        val r = reader("report", 100, 90)
        try {
            engine { r.stage.zoomTo(StageZoomTargetLevel(64.0)) }
            settle(r)
            val page = r.page(0)
            // A1 paper beside the document's own letter page.
            val large = page.copy(
                transform = page.transform.copy(
                    contentWidth = 1684 * page.transform.viewScale,
                    contentHeight = 2384 * page.transform.viewScale,
                ),
            )
            for ((shown, width, height) in listOf(Triple(page, 612.0, 792.0), Triple(large, 1684.0, 2384.0))) {
                for (zooming in listOf(false, true)) {
                    val scale = pageRenderScale(shown, zooming)
                    val pixels = width * scale * height * scale
                    assertEquals(StageReaderModel.MAX_PAGE_PIXELS, pixels, 1_000.0)
                    val away = pageRenderScale(shown.copy(visibleRect = Rect(0.0, 0.0, 0.0, 0.0)), zooming)
                    assertEquals(2560.0 * 2560.0, width * away * height * away, 1_000.0)
                }
            }
        } finally {
            r.o.destroy()
        }
    }

    /** Dragging the redact tool around the text the user sees removes that text. */
    @Test
    fun redactingTheTextSeenInAShortReaderRemovesIt() {
        val o = opened(
            ViewerConfig(
                render = RenderConfig(), stage = StageConfig(), interaction = true, selection = true, annotation = "",
                redaction = RedactionConfig(), search = SearchConfig(),
            ),
            "rotated_pages",
        )
        try {
            val interaction = engine { o.viewer.interaction(o.document) }
            val redaction = engine { o.viewer.redaction(o.document) }
            val r = Reader(o, engine { StageReaderModel(o.viewer.stage(o.document), o.viewer.render(o.document), interaction) })
            compose.setContent {
                StageReader(r.model, Modifier.size(320.dp, 150.dp).background(Color.White).testTag("reader")) {}
            }
            compose.pumpUntil { r.model.visiblePages.value.isNotEmpty() }
            settle(r)
            engine { o.viewer.annotations(o.document).refresh() }
            val page = r.page(0)
            assertTrue(page.transform.viewHeight > 300)
            suspend fun found() = o.viewer.search(o.document).findAll(SearchQuery(text = "Rotate ABC")).count { it.page == page.page }
            assertEquals(1, engine { found() })
            // The page holds this one line, so its ink is the text.
            val drawn = compose.drawnImage("reader")
            val (left, top, right, bottom) = drawn.inkBox()
            val from = Offset((left * drawn.width).toFloat() - 6f, (top * drawn.height).toFloat() - 6f)
            val to = Offset((right * drawn.width).toFloat() + 6f, (bottom * drawn.height).toFloat() + 6f)
            engine { interaction.activateTool(ToolId.REDACT) }
            compose.pumpUntil { r.model.forwardsDrags.value }
            val reader = compose.onNodeWithTag("reader")
            compose.pumpUntil(message = { "no mark" }) {
                reader.performTouchInput { down(from) }
                compose.pumpFrame()
                for (step in 1..6) {
                    reader.performTouchInput { moveTo(from + (to - from) * (step / 6f)) }
                    compose.pumpFrame()
                }
                reader.performTouchInput { up() }
                compose.pumpFor(300)
                engine { redaction.pendingCount() } > 0
            }
            val result = engine { redaction.applyAll() }
            assertEquals(RedactionPageStatus.APPLIED, result.results.first().status)
            assertEquals("the text is still there", 0, engine { found() })
        } finally {
            o.destroy()
        }
    }

    /** Where the ink is, as fractions of the picture: left, top, right, bottom. */
    private fun Bitmap.inkBox(): List<Double> {
        var left = width
        var top = height
        var right = -1
        var bottom = -1
        for (y in 0 until height) {
            for (x in 0 until width) {
                if ((getPixel(x, y) and 0xff) > 160) continue
                left = minOf(left, x)
                top = minOf(top, y)
                right = maxOf(right, x)
                bottom = maxOf(bottom, y)
            }
        }
        assertTrue("no ink", right >= 0)
        return listOf(left.toDouble() / width, top.toDouble() / height, (right + 1.0) / width, (bottom + 1.0) / height)
    }

    /** The mean difference of the two pictures' blue channel over the box [ink] of this one, 0 to 255. */
    private fun Bitmap.differenceFrom(other: Bitmap, ink: List<Double>): Double {
        val scaled = Bitmap.createScaledBitmap(other, width, height, true)
        var sum = 0.0
        var count = 0
        for (y in (ink[1] * height).toInt() until (ink[3] * height).toInt()) {
            for (x in (ink[0] * width).toInt() until (ink[2] * width).toInt()) {
                sum += abs((getPixel(x, y) and 0xff) - (scaled.getPixel(x, y) and 0xff))
                count++
            }
        }
        return sum / count
    }

    /** The page's drawn picture is the engine's own render of it turned [turn]. */
    private fun assertPicture(r: Reader, index: Int, turn: RenderRotation) {
        val page = r.page(index)
        assertFrame(page)
        val drawn = compose.drawnImage("page-$index")
        fun render(rotation: RenderRotation) = engine {
            r.model.render.renderPage(page.page, RenderPageOptions(scale = page.transform.renderScale, rotation = rotation)).image.toBitmap()
        }
        val expected = render(turn)
        assertEquals(expected.width > expected.height, drawn.width > drawn.height)
        val ink = expected.inkBox()
        val shown = drawn.inkBox()
        ink.zip(shown).forEach { (want, got) -> assertEquals("ink at $shown, not $ink", want, got, 0.02) }
        // Upside down in the same box would differ far more than resampling does.
        val opposite = RenderRotation.entries[(turn.ordinal + 2) % 4]
        val right = drawn.differenceFrom(expected, shown)
        val flipped = drawn.differenceFrom(render(opposite), shown)
        assertTrue("differs by $right, by $flipped from the opposite turn", right < 40 && right < flipped / 2)
    }

    @Test
    fun aPageStoredTurnedShowsItsPictureTurned() {
        val r = reader("rotated_pages", 560, 560)
        try {
            for ((index, turn) in RenderRotation.entries.withIndex()) {
                engine {
                    r.stage.fitPage()
                    r.stage.goToPageIndex(index)
                }
                settle(r)
                assertEquals(index * 90.0, r.page(index).transform.rotation, 0.0)
                assertPicture(r, index, turn)
            }
        } finally {
            r.o.destroy()
        }
    }

    @Test
    fun aTurnedViewTurnsThePicture() {
        val r = reader("rotated_pages", 560, 560)
        try {
            engine { r.stage.fitPage() }
            for (turn in listOf(RenderRotation.CLOCKWISE90, RenderRotation.CLOCKWISE180, RenderRotation.CLOCKWISE270)) {
                engine { r.stage.rotateViewBy(90.0) }
                settle(r)
                engine { r.stage.goToPageIndex(0) }
                settle(r)
                assertPicture(r, 0, turn)
            }
            // On top of the page's own turn: 90 stored and 270 viewed is upright.
            engine { r.stage.goToPageIndex(1) }
            settle(r)
            assertPicture(r, 1, RenderRotation.NONE)
        } finally {
            r.o.destroy()
        }
    }
}
