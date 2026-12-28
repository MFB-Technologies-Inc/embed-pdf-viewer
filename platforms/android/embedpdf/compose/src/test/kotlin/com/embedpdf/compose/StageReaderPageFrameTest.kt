package com.embedpdf.compose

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
import com.embedpdf.RenderConfig
import com.embedpdf.StageCapability
import com.embedpdf.StageConfig
import com.embedpdf.StageScrollToOptions
import com.embedpdf.StageVisiblePage
import com.embedpdf.StageZoomTargetLevel
import com.embedpdf.ViewerConfig
import com.embedpdf.models.StageReaderModel
import com.embedpdf.render
import com.embedpdf.stage
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import kotlin.math.abs

/** Each page's box against the stage's transform: its size and its place. */
@RunWith(EmbedPdfTestRunner::class)
@Config(sdk = [35], qualifiers = "w600dp-h800dp")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class StageReaderPageFrameTest {
    @get:Rule
    val compose = createAndroidComposeRule<ComponentActivity>()

    private class Reader(val o: Opened, val model: StageReaderModel) {
        val stage: StageCapability get() = model.stage
        val taps = mutableListOf<Pair<StageVisiblePage, Offset>>()
    }

    private fun reader(fixture: String, width: Int, height: Int): Reader {
        val o = opened(ViewerConfig(render = RenderConfig(), stage = StageConfig()), fixture)
        val r = Reader(o, engine { StageReaderModel(o.viewer.stage(o.document), o.viewer.render(o.document)) })
        compose.setContent {
            StageReader(r.model, Modifier.size(width.dp, height.dp).background(Color.White).testTag("reader")) { page ->
                Box(
                    Modifier.fillMaxSize().testTag("page-${page.pageIndex}").pointerInput(page) {
                        detectTapGestures { r.taps += page to it }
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
    private fun assertFrame(page: StageVisiblePage) {
        val density = compose.density.density
        val reader = compose.onNodeWithTag("reader").fetchSemanticsNode().positionInRoot
        val overlay = compose.onNodeWithTag("page-${page.pageIndex}").fetchSemanticsNode()
        assertEquals("width", page.transform.viewWidth * density, overlay.size.width.toDouble(), 1.0)
        assertEquals("height", page.transform.viewHeight * density, overlay.size.height.toDouble(), 1.0)
        assertEquals("left", page.screenX * density, (overlay.positionInRoot.x - reader.x).toDouble(), 1.0)
        assertEquals("top", page.screenY * density, (overlay.positionInRoot.y - reader.y).toDouble(), 1.0)
    }

    /** A tap at [at] in the reader's dp reaches the overlay at the page point the stage has there. */
    private fun assertTapHitsThePagePoint(r: Reader, at: Offset) {
        val density = compose.density.density
        compose.onNodeWithTag("reader").performTouchInput { click(at * density) }
        compose.pumpUntil(message = { "no overlay had the tap" }) { r.taps.isNotEmpty() }
        val (page, local) = r.taps.single()
        val hit = checkNotNull(engine { r.stage.pageAt(Point(at.x.toDouble(), at.y.toDouble())) })
        assertEquals(hit.page, page.page)
        val scale = page.transform.viewScale * density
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
}
