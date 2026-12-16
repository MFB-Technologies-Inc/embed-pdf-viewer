package com.embedpdf.compose

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableDoubleStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.test.hasProgressBarRangeInfo
import androidx.activity.ComponentActivity
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.unit.dp
import com.embedpdf.EmbedPdfTestRunner
import com.embedpdf.PageRef
import com.embedpdf.PdfException
import com.embedpdf.RenderConfig
import com.embedpdf.ViewerConfig
import com.embedpdf.render
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

@RunWith(EmbedPdfTestRunner::class)
@Config(sdk = [35])
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class PageImageViewTest {
    @get:Rule
    val compose = createAndroidComposeRule<ComponentActivity>()

    private fun loading(): Boolean =
        compose.onAllNodes(hasProgressBarRangeInfo(ProgressBarRangeInfo.Indeterminate)).fetchSemanticsNodes().isNotEmpty()

    @Test
    fun aPageShowsItsPixelsOnceRendered() {
        val o = opened(ViewerConfig(render = RenderConfig()))
        try {
            val render = engine { o.viewer.render(o.document) }
            compose.setContent {
                Box(Modifier.size(153.dp, 198.dp).testTag("page")) {
                    PageImageView(render, o.pages[0].page, 0.5, Modifier.fillMaxSize())
                }
            }
            compose.pumpUntil { !loading() }
            assertTrue(compose.drawnImage("page").hasInk())
        } finally {
            o.destroy()
        }
    }

    /** The view reports each revision once its render shows, and never one whose render it has not shown. */
    @Test
    fun aRenderShownReportsItsRevision() {
        val o = opened(ViewerConfig(render = RenderConfig()))
        try {
            val render = engine { o.viewer.render(o.document) }
            val presented = mutableListOf<Long>()
            var revision by mutableLongStateOf(3L)
            compose.setContent {
                PageImageView(render, o.pages[0].page, 0.5, Modifier.size(100.dp), revision = revision, onPresented = { presented += it })
            }
            compose.pumpUntil { presented.isNotEmpty() }
            assertEquals(listOf(3L), presented)
            revision = 4L
            compose.pumpUntil { presented.size > 1 }
            assertEquals(listOf(3L, 4L), presented)
        } finally {
            o.destroy()
        }
    }

    /** A zoom draws the same revision again and reports no other. */
    @Test
    fun aNewScaleReportsTheSameRevision() {
        val o = opened(ViewerConfig(render = RenderConfig()))
        try {
            val render = engine { o.viewer.render(o.document) }
            val presented = mutableListOf<Long>()
            var scale by mutableDoubleStateOf(0.5)
            compose.setContent {
                PageImageView(render, o.pages[0].page, scale, Modifier.size(100.dp), onPresented = { presented += it })
            }
            compose.pumpUntil { presented.isNotEmpty() }
            assertEquals(listOf(0L), presented)
            scale = 0.75
            compose.pumpUntil { presented.size > 1 }
            assertEquals(listOf(0L, 0L), presented)
        } finally {
            o.destroy()
        }
    }

    @Test
    fun aCancelledRenderReportsNothing() {
        val o = opened(ViewerConfig(render = RenderConfig()))
        try {
            val render = engine { o.viewer.render(o.document) }
            val presented = mutableListOf<Long>()
            var revision by mutableLongStateOf(0L)
            compose.setContent {
                // Large, so the render is still running when the next revision cancels it.
                PageImageView(render, o.pages[0].page, 4.0, Modifier.size(100.dp), revision = revision, onPresented = { presented += it })
                // Runs after the view's own effect, so revision 1's render has started.
                LaunchedEffect(revision) { if (revision == 1L) revision = 2L }
            }
            compose.pumpUntil { presented.isNotEmpty() }
            revision = 1L
            compose.pumpUntil { presented.last() == 2L }
            assertFalse("$presented", 1L in presented)
        } finally {
            o.destroy()
        }
    }

    @Test
    fun aFailedRenderSaysThePageIsUnavailable() {
        val o = opened(ViewerConfig(render = RenderConfig()))
        try {
            val render = engine { o.viewer.render(o.document) }
            val failures = mutableListOf<PdfException>()
            compose.setContent {
                PageImageView(render, PageRef(pageObjectNumber = UInt.MAX_VALUE), 0.5, Modifier.size(100.dp), onError = { failures += it })
            }
            compose.pumpUntil { !loading() }
            compose.onNodeWithText("Page unavailable").assertExists()
            // Review fix 8: the reader sees localized words; the engine's message goes to the host.
            compose.onNodeWithText("The page could not be drawn.").assertExists()
            val failure = failures.single()
            compose.onNodeWithText(failure.detail).assertDoesNotExist()
        } finally {
            o.destroy()
        }
    }
}
