package com.embedpdf

import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** The draft overlay: what an annotation being made draws over its page. */
class AnnotationOverlayTest {
    private val view = AnnotationViewEnv(zoom = 1.0, rotation = 0.0)

    private fun at(phase: PointerPhase, page: PageRef, x: Double, y: Double): PointerSample = PointerSample(
        phase = phase,
        viewport = Point(x, y),
        page = PointerPageHit(page = page, point = Point(x, y)),
        modifiers = Modifiers(),
        pointerType = PointerKind.TOUCH,
    )

    private fun paintOf(node: AnnotationSceneNode): AnnotationScenePaint = when (node) {
        is AnnotationSceneNodeRectangle -> node.paint
        is AnnotationSceneNodeEllipse -> node.paint
        is AnnotationSceneNodeLine -> node.paint
        is AnnotationSceneNodePoly -> node.paint
        is AnnotationSceneNodePath -> node.paint
        is AnnotationSceneNodeText -> node.paint
    }

    /**
     * The pen groups strokes into one draft: a finished stroke draws as its
     * fitted curves (a path), the one under the pointer as a polyline.
     */
    @Test
    fun aStrokeBeingDrawnIsOneDraftItem() = viewerTest {
        val (viewer, document, annotations) = AnnotationTest.opened()
        val page = viewer.pages(document)[0].page
        val interaction = viewer.interaction(document)
        interaction.activateTool(ToolId.INK)
        val changes = subscribed(annotations.drafts.observeOverlayChanges())

        interaction.dispatchPointer(at(PointerPhase.DOWN, page, 100.0, 100.0))
        interaction.dispatchPointer(at(PointerPhase.MOVE, page, 140.0, 120.0))
        interaction.dispatchPointer(at(PointerPhase.MOVE, page, 180.0, 160.0))
        interaction.dispatchPointer(at(PointerPhase.UP, page, 180.0, 160.0))
        interaction.dispatchPointer(at(PointerPhase.DOWN, page, 300.0, 300.0))
        interaction.dispatchPointer(at(PointerPhase.MOVE, page, 320.0, 330.0))
        // A reply after the samples means they have run.
        interaction.cursor()

        // Drawing commits nothing.
        assertEquals(emptyList<PageRef>(), changes.nextMapped { it })
        val items = annotations.drafts.overlayItems(page, view)
        assertEquals(items.toString(), 1, items.size)
        val item = items[0]
        assertEquals(AnnotationOverlaySource.DRAFT, item.source)
        assertEquals(1.0, item.opacity, 0.0)
        assertTrue(item.nodes.isNotEmpty())
        assertTrue(
            item.nodes.toString(),
            item.nodes.all { it is AnnotationSceneNodePath || it is AnnotationSceneNodePoly },
        )
        val firstPath = item.nodes.filterIsInstance<AnnotationSceneNodePath>().firstOrNull()
            ?: error("a path node: ${item.nodes}")
        assertEquals(AnnotationPathSegmentMoveTo(Point(100.0, 100.0)), firstPath.segments[0])
        val colour = jsonObject(annotations.tools.defaults(ToolId.INK))["color"]?.jsonPrimitive?.content
        assertEquals(item.nodes.toString(), colour, paintOf(item.nodes[0]).stroke)
        viewer.destroy()
    }

    /**
     * The eraser draws its trail while it moves. Its release names the page,
     * so a reader keeps the trail until the page redraws, and the cut it
     * writes is one undo step.
     */
    @Test
    fun anEraseIsOneUndoStepAndShowsItsTrail() = viewerTest {
        val (viewer, document, annotations) =
            AnnotationTest.opened(config = ViewerConfig(interaction = true, annotation = "", history = true))
        val page = viewer.pages(document)[0].page
        val interaction = viewer.interaction(document)
        val inks = suspend { annotations.list(AnnotationFilter(pages = listOf(page))).filter { it.subtype == AnnotationSubtype.INK } }
        val before = inks().map { it.annotationRef }.toSet()
        interaction.activateTool(ToolId.INK)
        interaction.dispatchPointer(at(PointerPhase.DOWN, page, 100.0, 300.0))
        interaction.dispatchPointer(at(PointerPhase.MOVE, page, 150.0, 300.0))
        interaction.dispatchPointer(at(PointerPhase.MOVE, page, 200.0, 300.0))
        interaction.dispatchPointer(at(PointerPhase.UP, page, 200.0, 300.0))
        interaction.cursor()
        annotations.drafts.finishInkDraft()
        val drawn = inks().single { it.annotationRef !in before }.annotationRef
        assertEquals(1, annotations.get(drawn)?.ink?.inkList?.size)
        val history = viewer.history(document)
        interaction.activateTool(ToolId.INK_ERASER)
        val changes = subscribed(annotations.drafts.observeOverlayChanges())

        interaction.dispatchPointer(at(PointerPhase.DOWN, page, 150.0, 280.0))
        interaction.dispatchPointer(at(PointerPhase.MOVE, page, 150.0, 320.0))
        interaction.cursor()
        val items = annotations.drafts.overlayItems(page, view)
        assertEquals(items.toString(), listOf(AnnotationOverlaySource.DRAFT), items.map { it.source })
        interaction.dispatchPointer(at(PointerPhase.UP, page, 150.0, 320.0))
        interaction.cursor()

        assertEquals(listOf(page), changes.nextMapped { pages -> pages.takeIf { it.isNotEmpty() } })
        assertEquals(2, annotations.get(drawn)?.ink?.inkList?.size)
        history.undo()
        assertEquals(1, annotations.get(drawn)?.ink?.inkList?.size)
        viewer.destroy()
        changes.drain()
    }

    /** Finishing the drawing names its page, and leaves nothing to draw. */
    @Test
    fun finishingTheInkNamesItsPage() = viewerTest {
        val (viewer, document, annotations) = AnnotationTest.opened()
        val page = viewer.pages(document)[0].page
        val interaction = viewer.interaction(document)
        interaction.activateTool(ToolId.INK)
        interaction.dispatchPointer(at(PointerPhase.DOWN, page, 100.0, 100.0))
        interaction.dispatchPointer(at(PointerPhase.MOVE, page, 140.0, 120.0))
        interaction.dispatchPointer(at(PointerPhase.UP, page, 140.0, 120.0))
        interaction.cursor()
        val changes = subscribed(annotations.drafts.observeOverlayChanges())

        annotations.drafts.finishInkDraft()

        assertEquals(listOf(page), changes.nextMapped { pages -> pages.takeIf { it.isNotEmpty() } })
        assertEquals(emptyList<AnnotationOverlayItem>(), annotations.drafts.overlayItems(page, view))
        viewer.destroy()
        // The flow ends with the viewer.
        changes.drain()
    }
}
