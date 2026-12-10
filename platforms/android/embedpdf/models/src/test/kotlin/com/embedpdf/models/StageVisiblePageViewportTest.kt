package com.embedpdf.models

import com.embedpdf.EmbedPdfTestRunner
import com.embedpdf.PageInfo
import com.embedpdf.PageRef
import com.embedpdf.Rect
import com.embedpdf.StagePageTransform
import com.embedpdf.StageVisiblePage
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

@RunWith(EmbedPdfTestRunner::class)
@Config(sdk = [35])
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class StageVisiblePageViewportTest {
    private val info = PageInfo(page = PageRef(pageObjectNumber = 1u), index = 0u, width = 612.0, height = 792.0, rotation = 0u)

    /** The page drawn at half a view point per PDF point, turned [rotation] degrees by the stage. */
    private fun visiblePage(rotation: Double, half: Boolean = true): StageVisiblePage {
        val turned = rotation == 90.0 || rotation == 270.0
        val divisor = if (half) 2.0 else Double.POSITIVE_INFINITY
        val viewWidth = (if (turned) info.height else info.width) / divisor
        val viewHeight = (if (turned) info.width else info.height) / divisor
        return StageVisiblePage(
            page = info.page, pageIndex = 0u, x = 0.0, y = 0.0, width = viewWidth, height = viewHeight,
            rotation = rotation, contentScale = 0.5, screenX = 0.0, screenY = 0.0,
            transform = StagePageTransform(
                rotation = rotation, viewWidth = viewWidth, viewHeight = viewHeight, contentWidth = info.width,
                contentHeight = info.height, deviceWidth = viewWidth, deviceHeight = viewHeight, renderScale = 0.5,
                viewScale = 0.5, baseScale = 0.5, zoom = 1.0,
            ),
            visibleRect = Rect(0.0, 0.0, info.width, info.height),
        )
    }

    private fun map(page: StageVisiblePage, x: Double, y: Double): Pair<Float, Float> {
        val point = floatArrayOf(x.toFloat(), y.toFloat())
        page.pageToLocal(info).mapPoints(point)
        return point[0] to point[1]
    }

    @Test
    fun pageToLocalAgreesWithLocalRectAtEachTurn() {
        for (rotation in listOf(0.0, 90.0, 180.0, 270.0)) {
            val page = visiblePage(rotation)
            for ((x, y) in listOf(0.0 to 0.0, 100.0 to 50.0, 612.0 to 700.0)) {
                val (mappedX, mappedY) = map(page, x, y)
                val expected = page.localRect(Rect(x, y, 0.0, 0.0), info)
                assertEquals("x of ($x, $y) at $rotation", expected.left, mappedX, 0.001f)
                assertEquals("y of ($x, $y) at $rotation", expected.top, mappedY, 0.001f)
            }
        }
    }

    @Test
    fun aPageWithNoWidthMapsEveryPointToTheOrigin() {
        val page = visiblePage(90.0, half = false)
        val (x, y) = map(page, 100.0, 50.0)
        assertEquals(0f, x, 0f)
        assertEquals(0f, y, 0f)
    }
}
