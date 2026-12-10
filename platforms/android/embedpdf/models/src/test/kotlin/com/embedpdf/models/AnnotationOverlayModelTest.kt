package com.embedpdf.models

import com.embedpdf.AnnotationCapability
import com.embedpdf.AnnotationOverlayItem
import com.embedpdf.AnnotationOverlaySource
import com.embedpdf.AnnotationViewEnv
import com.embedpdf.Fixture
import com.embedpdf.PageRef
import com.embedpdf.PdfViewer
import com.embedpdf.RenderConfig
import com.embedpdf.StageConfig
import com.embedpdf.ToolId
import com.embedpdf.ViewerConfig
import com.embedpdf.annotations
import com.embedpdf.interaction
import com.embedpdf.render
import com.embedpdf.stage
import com.embedpdf.started
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import kotlin.time.Duration
import kotlin.time.Duration.Companion.seconds

class AnnotationOverlayModelTest {
    @get:Rule
    val main = MainThreadRule()

    /**
     * The render revision the overlay reads: the reader's own, unless a test
     * froze a page's, so a re-render can land without the overlay seeing it.
     */
    private class Revisions(val reader: StageReaderModel) {
        private val frozen = HashMap<PageRef, Long>()

        fun revision(page: PageRef): Long = frozen[page] ?: reader.renderRevision(page)

        /** Holds [page]'s revision where it is now, and returns it. */
        fun freeze(page: PageRef): Long = reader.renderRevision(page).also { frozen[page] = it }

        fun thaw(page: PageRef) {
            frozen.remove(page)
        }
    }

    private class Reader(
        val viewer: PdfViewer,
        val model: StageReaderModel,
        val annotations: AnnotationCapability,
        val overlay: AnnotationOverlayModel,
        val revisions: Revisions,
        val page: PageRef,
        val observing: Job,
        val following: Job,
    ) {
        suspend fun close() {
            viewer.destroy()
            assertTrue(ends(observing))
            assertTrue(ends(following))
        }
    }

    private val view = AnnotationViewEnv(zoom = 1.0, rotation = 0.0)

    /** A sized reader over `annotation_kinds` under the ink tool, with an overlay model following the first visible page. */
    private suspend fun CoroutineScope.reader(): Reader {
        val viewer = started(ViewerConfig(render = RenderConfig(), interaction = true, stage = StageConfig(), annotation = ""))
        val document = viewer.open(Fixture.bytes("annotation_kinds"))
        val interaction = viewer.interaction(document)
        val model = StageReaderModel(viewer.stage(document), viewer.render(document), interaction)
        val observing = launch { model.run() }
        model.sizeChanged(390f, 844f, 2f)
        expectObserved({ model.activeToolId.value != null }, true)
        val annotations = viewer.annotations(document)
        annotations.refresh()
        expectObserved(model.forwardsDrags, true) { interaction.activateTool(ToolId.INK) }
        val revisions = Revisions(model)
        val overlay = AnnotationOverlayModel(annotations.drafts, this, revisions::revision)
        val following = overlay.start()
        val page = model.visiblePages.value.first().page
        overlay.load(page, view)
        return Reader(viewer, model, annotations, overlay, revisions, page, observing, following)
    }

    /** A viewport point inside the first visible page, [fraction] of the way across and down it. */
    private fun point(model: StageReaderModel, fraction: Double): Pair<Float, Float> {
        val page = model.visiblePages.value.first()
        return (page.screenX + page.transform.viewWidth * fraction).toFloat() to
            (page.screenY + page.transform.viewHeight * fraction).toFloat()
    }

    /** A down and two moves: an ink stroke still being drawn. */
    private suspend fun drawStroke(model: StageReaderModel) {
        point(model, 0.30).let { (x, y) -> model.pointerDown(x, y) }
        for (fraction in listOf(0.35, 0.40)) {
            point(model, fraction).let { (x, y) -> model.pointerMoved(x, y) }
            model.pointerCallsFinished()
        }
    }

    private fun sources(reader: Reader): List<AnnotationOverlaySource> =
        reader.overlay.items(reader.page).value.map { it.source }

    /** A stroke drawn and lifted: the ink waits for its next stroke. */
    private suspend fun drawWaitingInk(reader: Reader) {
        expectObserved({ sources(reader) }, listOf(AnnotationOverlaySource.DRAFT)) {
            drawStroke(reader.model)
            point(reader.model, 0.40).let { (x, y) -> reader.model.pointerUp(x, y) }
            reader.model.pointerCallsFinished()
        }
    }

    @Test
    fun aStrokeBeingDrawnShowsOneDraftItem() = mainTest {
        val reader = reader()
        expectObserved({ sources(reader) }, listOf(AnnotationOverlaySource.DRAFT)) { drawStroke(reader.model) }
        assertTrue(reader.overlay.items(reader.page).value.first().nodes.isNotEmpty())
        reader.model.pointerCancelled()
        reader.model.pointerCallsFinished()
        reader.close()
    }

    /**
     * The committed stroke stays drawn while the page's revision is the one
     * it had at the commit, even after the engine re-renders, and goes once
     * the revision has moved and the page tells the model it rendered.
     */
    @Test
    fun aCommittedStrokeIsHeldUntilThePageRerenders() = mainTest {
        val reader = reader()
        val overlay = reader.overlay
        val page = reader.page
        drawWaitingInk(reader)
        val before = reader.revisions.freeze(page)
        expectObserved({ overlay.isHolding(page) }, true) { reader.annotations.drafts.finishInkDraft() }
        assertEquals(emptyList<AnnotationOverlayItem>(), reader.annotations.drafts.overlayItems(page, view))
        assertEquals(listOf(AnnotationOverlaySource.DRAFT), sources(reader))
        expectObserved({ reader.model.renderRevision(page) != before }, true)
        overlay.pageRendered(page)
        assertEquals(1, overlay.items(page).value.size)
        reader.revisions.thaw(page)
        overlay.pageRendered(page)
        assertEquals(emptyList<AnnotationOverlayItem>(), overlay.items(page).value)
        assertFalse(overlay.isHolding(page))
        reader.close()
    }

    /**
     * A held stroke whose page never renders again stays until the hold's
     * 2-second cap passes, and goes then.
     */
    @Test
    fun aHeldStrokeGoesAtTheCapWhenThePageNeverRerenders() = mainTest {
        val reader = reader()
        val overlay = reader.overlay
        val page = reader.page
        val requested = mutableListOf<Duration>()
        val cap = CompletableDeferred<Unit>()
        overlay.holdSleep = {
            requested.add(it)
            cap.await()
        }
        drawWaitingInk(reader)
        reader.revisions.freeze(page)
        expectObserved({ overlay.isHolding(page) }, true) { reader.annotations.drafts.finishInkDraft() }
        expectObserved({ requested.toList() }, listOf(2.seconds))
        assertEquals(listOf(AnnotationOverlaySource.DRAFT), sources(reader))
        expectObserved(overlay.items(page), emptyList()) { cap.complete(Unit) }
        assertFalse(overlay.isHolding(page))
        reader.close()
    }

    @Test
    fun aCancelledStrokeGoesAtOnce() = mainTest {
        val reader = reader()
        val overlay = reader.overlay
        val page = reader.page
        drawWaitingInk(reader)
        val before = reader.model.renderRevision(page)
        // A wrong hold keeps the items, so wait for either and then tell them apart.
        expectObserved({ overlay.items(page).value.isEmpty() || overlay.isHolding(page) }, true) {
            reader.annotations.drafts.cancel()
        }
        assertFalse(overlay.isHolding(page))
        assertEquals(emptyList<AnnotationOverlayItem>(), overlay.items(page).value)
        assertEquals(before, reader.model.renderRevision(page))
        reader.close()
    }

    @Test
    fun aPageLoadedAgainShowsTheWaitingDrawing() = mainTest {
        val reader = reader()
        val overlay = reader.overlay
        val page = reader.page
        drawWaitingInk(reader)
        overlay.unload(page)
        assertEquals(emptyList<AnnotationOverlayItem>(), overlay.items(page).value)
        overlay.load(page, view)
        assertEquals(listOf(AnnotationOverlaySource.DRAFT), sources(reader))
        reader.close()
    }
}
