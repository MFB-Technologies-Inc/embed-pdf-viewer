package com.embedpdf.compose

import android.graphics.Bitmap
import androidx.activity.ComponentActivity
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect as LocalRect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asAndroidPath
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onChildren
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.compose.ui.unit.dp
import com.embedpdf.AnnotationOverlayItem
import com.embedpdf.AnnotationOverlaySource
import com.embedpdf.AnnotationPathSegmentClose
import com.embedpdf.AnnotationPathSegmentCubicTo
import com.embedpdf.AnnotationPathSegmentMoveTo
import com.embedpdf.AnnotationPathSegmentQuadTo
import com.embedpdf.AnnotationSceneNode
import com.embedpdf.AnnotationSceneNodeEllipse
import com.embedpdf.AnnotationSceneNodeLine
import com.embedpdf.AnnotationSceneNodePath
import com.embedpdf.AnnotationSceneNodePoly
import com.embedpdf.AnnotationSceneNodeRectangle
import com.embedpdf.AnnotationSceneNodeText
import com.embedpdf.AnnotationScenePaint
import com.embedpdf.EmbedPdfTestRunner
import com.embedpdf.PageInfo
import com.embedpdf.PageRef
import com.embedpdf.Point
import com.embedpdf.Rect
import com.embedpdf.StagePageTransform
import com.embedpdf.StageVisiblePage
import com.embedpdf.models.localRect
import com.embedpdf.models.pageToLocal
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import kotlin.math.abs
import kotlin.math.sqrt

@RunWith(EmbedPdfTestRunner::class)
@Config(sdk = [35])
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class AnnotationOverlayTest {
    @get:Rule
    val compose = createAndroidComposeRule<ComponentActivity>()

    private val paint = AnnotationScenePaint(
        fill = null, stroke = "#ef4444", width = 2.0, opacity = 1.0, dash = emptyList(), blend = null, lineCap = null,
        join = null, evenOdd = false, hairline = false,
    )

    private fun assertRect(expected: LocalRect, actual: LocalRect?) {
        checkNotNull(actual) { "no path" }
        for ((a, b) in listOf(actual.left to expected.left, actual.top to expected.top, actual.right to expected.right, actual.bottom to expected.bottom)) {
            assertTrue("$actual is not $expected", abs(a - b) < 0.001f)
        }
    }

    /**
     * Points along [path] no further than 0.01 from it. Robolectric has no
     * native library for Compose's `PathIterator`, so the test reads the
     * platform path's outline instead.
     */
    private fun outline(path: androidx.compose.ui.graphics.Path): List<Offset> {
        val values = path.asAndroidPath().approximate(0.01f)
        return values.toList().chunked(3).map { (_, x, y) -> Offset(x, y) }
    }

    /** The tight bounds of [points]: the curves', not their control points'. */
    private fun bounds(points: List<Offset>): LocalRect =
        LocalRect(points.minOf { it.x }, points.minOf { it.y }, points.maxOf { it.x }, points.maxOf { it.y })

    private fun assertNear(expected: LocalRect, actual: LocalRect) {
        for ((a, b) in listOf(actual.left to expected.left, actual.top to expected.top, actual.right to expected.right, actual.bottom to expected.bottom)) {
            assertTrue("$actual is not $expected", abs(a - b) < 0.05f)
        }
    }

    @Test
    fun aPathNodeBecomesItsSegments() {
        val node = AnnotationSceneNodePath(
            segments = listOf(
                AnnotationPathSegmentMoveTo(Point(0.0, 0.0)),
                AnnotationPathSegmentQuadTo(Point(10.0, 20.0), Point(20.0, 0.0)),
                AnnotationPathSegmentCubicTo(Point(30.0, -10.0), Point(40.0, 10.0), Point(50.0, 0.0)),
                AnnotationPathSegmentClose,
            ),
            paint = paint, clip = null,
        )
        // The quadratic peaks at y 10 halfway along. The cubic dips and rises
        // by 5√3/3 at t = (3 ∓ √3) / 6. The bounds hold the curves, not their
        // control points.
        val dip = (5 * sqrt(3.0) / 3).toFloat()
        assertNear(LocalRect(0f, -dip, 50f, 10f), bounds(outline(checkNotNull(pathFor(node)))))
    }

    @Test
    fun anEllipseNodeIsAnEllipseInItsRect() {
        val node = AnnotationSceneNodeEllipse(rect = Rect(10.0, 20.0, 30.0, 40.0), paint = paint, clip = null)
        val points = outline(checkNotNull(pathFor(node)))
        assertNear(LocalRect(10f, 20f, 40f, 60f), bounds(points))
        // Every point lies on the ellipse centred at (25, 40) with radii 15 and 20.
        for (point in points) {
            val dx = (point.x - 25) / 15
            val dy = (point.y - 40) / 20
            assertTrue("$point is off the ellipse", abs(dx * dx + dy * dy - 1) < 0.01f)
        }
    }

    @Test
    fun aLineAndAPolyAreTheirPoints() {
        val line = AnnotationSceneNodeLine(a = Point(5.0, 6.0), b = Point(25.0, 46.0), paint = paint, clip = null)
        assertRect(LocalRect(5f, 6f, 25f, 46f), pathFor(line)?.getBounds())
        val poly = AnnotationSceneNodePoly(
            points = listOf(Point(0.0, 10.0), Point(30.0, 0.0), Point(15.0, 40.0)), closed = true, paint = paint, clip = null,
        )
        assertRect(LocalRect(0f, 0f, 30f, 40f), pathFor(poly)?.getBounds())
    }

    @Test
    fun textHasNoPath() {
        val text = AnnotationSceneNodeText(
            at = Point(0.0, 0.0), text = "A", fontSize = 12.0, fontFamily = null, rotation = 0.0, paint = paint, clip = null,
        )
        assertNull(pathFor(text))
    }

    private val info = PageInfo(page = PageRef(pageObjectNumber = 1u), index = 0u, width = 612.0, height = 792.0, rotation = 0u)

    /**
     * The page drawn at a quarter of a view dp per PDF point, so it fits
     * Robolectric's window, turned [rotation] degrees by the stage.
     */
    private fun visiblePage(rotation: Double): StageVisiblePage {
        val turned = rotation == 90.0 || rotation == 270.0
        val viewWidth = (if (turned) info.height else info.width) / 4
        val viewHeight = (if (turned) info.width else info.height) / 4
        return StageVisiblePage(
            page = info.page, pageIndex = 0u, x = 0.0, y = 0.0, width = viewWidth, height = viewHeight,
            rotation = rotation, contentScale = 0.25, screenX = 0.0, screenY = 0.0,
            transform = StagePageTransform(
                rotation = rotation, viewWidth = viewWidth, viewHeight = viewHeight, contentWidth = info.width,
                contentHeight = info.height, deviceWidth = viewWidth, deviceHeight = viewHeight, renderScale = 0.25,
                viewScale = 0.25, baseScale = 0.25, zoom = 1.0,
            ),
            visibleRect = Rect(0.0, 0.0, info.width, info.height),
        )
    }

    private fun item(vararg nodes: AnnotationSceneNode, opacity: Double = 1.0, source: AnnotationOverlaySource = AnnotationOverlaySource.DRAFT) =
        AnnotationOverlayItem(
            id = "item", source = source, frame = Rect(100.0, 100.0, 100.0, 100.0), frameRotation = 0.0, opacity = opacity,
            nodes = nodes.toList(),
        )

    private fun filled(rect: Rect, fill: String, blend: String? = null) =
        AnnotationSceneNodeRectangle(rect = rect, paint = paint.copy(fill = fill, stroke = null, blend = blend), clip = null)

    /** Shows [items] over [background] on [page], and returns what was drawn. */
    private fun draw(page: StageVisiblePage, background: Color, items: List<AnnotationOverlayItem>): Bitmap {
        compose.setContent {
            Box(Modifier.size(page.transform.viewWidth.dp, page.transform.viewHeight.dp).background(background).testTag("page")) {
                AnnotationOverlayItems(items, page.pageToLocal(info), page.transform.viewWidth, Modifier.fillMaxSize())
            }
        }
        compose.pumpFor(50)
        return compose.drawnImage("page")
    }

    /** The drawn pixel at the centre of [rect], a rect in page points. */
    private fun Bitmap.pixelAt(rect: Rect, page: StageVisiblePage): Int {
        val local = page.localRect(rect, info)
        val density = compose.density.density
        return getPixel((local.centerX() * density).toInt(), (local.centerY() * density).toInt())
    }

    private fun assertColor(expected: Color, actual: Int) {
        val want = expected.toArgb()
        for (shift in listOf(16, 8, 0)) {
            val a = want ushr shift and 0xff
            val b = actual ushr shift and 0xff
            assertTrue("expected #%06x, drew #%06x".format(want and 0xffffff, actual and 0xffffff), abs(a - b) <= 3)
        }
    }

    @Test
    fun aTurnedPageDrawsANodeWhereThePageShowsIt() {
        val page = visiblePage(90.0)
        val box = Rect(100.0, 100.0, 60.0, 60.0)
        val image = draw(page, Color.White, listOf(item(filled(box, "#ff0000"))))
        assertTrue(image.width > image.height)
        assertColor(Color.Red, image.pixelAt(box, page))
        // Where the box would sit on the page unturned holds nothing.
        assertColor(Color.White, image.pixelAt(box, visiblePage(0.0)))
    }

    @Test
    fun aMultipliedNodeBlendsWithThePageUnderIt() {
        val page = visiblePage(0.0)
        val box = Rect(100.0, 100.0, 60.0, 60.0)
        val image = draw(page, Color(0xFF808080), listOf(item(filled(box, "#ff0000", blend = "multiply"))))
        assertColor(Color(0xFF800000), image.pixelAt(box, page))
    }

    /**
     * Nodes of one blend mode blend with each other too, as a highlighter
     * ink's many path nodes do: red multiplied by green is black where they
     * overlap, where source over would leave green.
     */
    @Test
    fun overlappingMultipliedNodesBlendWithEachOther() {
        val page = visiblePage(0.0)
        val first = Rect(100.0, 100.0, 80.0, 80.0)
        val second = Rect(140.0, 140.0, 80.0, 80.0)
        val overlap = Rect(140.0, 140.0, 40.0, 40.0)
        val image = draw(
            page,
            Color.White,
            listOf(item(filled(first, "#ff0000", blend = "multiply"), filled(second, "#00ff00", blend = "multiply"))),
        )
        assertColor(Color.Red, image.pixelAt(Rect(100.0, 100.0, 30.0, 30.0), page))
        assertColor(Color.Green, image.pixelAt(Rect(190.0, 190.0, 30.0, 30.0), page))
        assertColor(Color.Black, image.pixelAt(overlap, page))
    }

    @Test
    fun aGhostDrawsAtItsOpacity() {
        val page = visiblePage(0.0)
        val box = Rect(100.0, 100.0, 60.0, 60.0)
        val image = draw(page, Color.White, listOf(item(filled(box, "#ff0000"), opacity = 0.5, source = AnnotationOverlaySource.GHOST)))
        assertColor(Color(0xFFFF8080), image.pixelAt(box, page))
    }

    /** Decoration only: a tap through the overlay reaches what is under it, and it adds no semantics node. */
    @Test
    fun theOverlayTakesNoTouches() {
        val page = visiblePage(0.0)
        var taps = 0
        val box = Rect(0.0, 0.0, 612.0, 792.0)
        compose.setContent {
            Box(Modifier.size(page.transform.viewWidth.dp, page.transform.viewHeight.dp).clickable { taps++ }.testTag("page")) {
                AnnotationOverlayItems(listOf(item(filled(box, "#ff0000"))), page.pageToLocal(info), page.transform.viewWidth, Modifier.fillMaxSize())
            }
        }
        compose.onNodeWithTag("page").performClick()
        compose.waitForIdle()
        assertEquals(1, taps)
        compose.onNodeWithTag("page").onChildren().assertCountEquals(0)
    }
}
