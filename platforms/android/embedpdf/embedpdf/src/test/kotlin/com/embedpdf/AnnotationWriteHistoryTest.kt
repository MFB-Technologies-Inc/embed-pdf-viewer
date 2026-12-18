package com.embedpdf

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** What create, update and delete record in the undo history, and `history = false` keeping a change out of it. */
class AnnotationWriteHistoryTest {
    data class Opened(val viewer: PdfViewer, val annotations: AnnotationCapability, val history: HistoryCapability, val page: PageRef)

    private companion object {
        const val SQUARE = """{"subtype": "square", "box": {"x": 72, "y": 72, "width": 100, "height": 50}}"""
        const val MOVED = """{"box": {"x": 200, "y": 200, "width": 100, "height": 50}}"""

        suspend fun opened(): Opened {
            val viewer = started(ViewerConfig(interaction = true, annotation = "", history = true))
            val document = viewer.open(Fixture.bytes("report"))
            val annotations = viewer.annotations(document)
            annotations.refresh()
            return Opened(viewer, annotations, viewer.history(document), viewer.pages(document)[0].page)
        }
    }

    @Test
    fun changesWithHistoryOffLeaveNothingToUndo() = viewerTest {
        val (viewer, annotations, history, page) = opened()
        val made = annotations.create(SQUARE, page, history = false)
        annotations.update(made, """{"contents": "From the server"}""", history = false)
        assertEquals("From the server", annotations.get(made)!!.contents)
        annotations.delete(made, history = false)
        assertNull(annotations.get(made))
        assertFalse(history.canUndo())
        assertFalse(history.canRedo())
        viewer.destroy()
    }

    @Test
    fun changesRecordAnUndoStepByDefault() = viewerTest {
        val (viewer, annotations, history, page) = opened()
        val made = annotations.create(SquareAnnotationDraft(box = Rect(72.0, 72.0, 100.0, 50.0)), page)
        assertEquals("annotation.create", history.undoLabel()?.key)
        annotations.update(made, MOVED)
        assertEquals("annotation.update", history.undoLabel()?.key)
        annotations.delete(made)
        assertEquals("annotation.delete", history.undoLabel()?.key)
        viewer.destroy()
    }

    @Test
    fun anUndoAfterAnUnrecordedDeleteOfItsAnnotationBringsNothingBack() = viewerTest {
        val (viewer, annotations, history, page) = opened()
        val events = subscribed(history.observeEvents())
        val loaded = annotations.create(SQUARE, page, history = false)
        annotations.update(loaded, MOVED)
        annotations.delete(loaded, history = false)
        assertTrue(history.canUndo())
        history.undo()
        assertEquals(1uL, events.nextMapped { it as? HistoryEventUndone }.skipped)
        assertNull(annotations.get(loaded))
        assertFalse(history.canUndo())
        assertFalse(history.canRedo())
        viewer.destroy()
    }

    @Test
    fun anUnrecordedChangeKeepsTheRedoStack() = viewerTest {
        val (viewer, annotations, history, page) = opened()
        val events = subscribed(history.observeEvents())
        val mine = annotations.create(SQUARE, page)
        history.undo()
        assertEquals(0uL, events.nextMapped { it as? HistoryEventUndone }.skipped)
        val theirs = annotations.create(SQUARE, page, history = false)
        assertTrue(history.canRedo())
        history.redo()
        assertEquals(0uL, events.nextMapped { it as? HistoryEventUndone }.skipped)
        assertNotNull(annotations.get(mine))
        assertNotNull(annotations.get(theirs))
        viewer.destroy()
    }
}
