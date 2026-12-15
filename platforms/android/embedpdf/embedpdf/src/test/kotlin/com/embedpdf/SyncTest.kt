package com.embedpdf

import kotlinx.coroutines.flow.first
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Test

/** `doc.sync` through [DocumentSync]: the three checks every wrapper makes. */
class SyncTest {
    private val config = ViewerConfig(interaction = true, annotation = "")

    private data class Copy(val document: DocumentInfo, val sync: DocumentSync, val annotations: AnnotationCapability)

    private suspend fun PdfViewer.copy(sync: Boolean): Copy {
        val document = open(Fixture.bytes("report"), sync = sync)
        return Copy(document, sync(document), annotations(document))
    }

    /** The change a square drawn on [copy] sends, and the square. */
    private suspend fun kotlinx.coroutines.CoroutineScope.squareChange(
        viewer: PdfViewer,
        copy: Copy,
    ): Pair<SyncChange, AnnotationRef> {
        val changes = subscribed(copy.sync.observeChanges())
        // The subscription is in once a call after it has answered.
        copy.sync.snapshot()
        val page = viewer.pages(copy.document)[0].page
        val square = copy.annotations.create(AnnotationTest.SQUARE, page)
        return changes.nextMapped { it } to square
    }

    @Test
    fun optInOffAnswersSyncDisabled() = viewerTest {
        val viewer = started(config)
        val plain = viewer.copy(sync = false)
        expectCode(PdfException.Code.SYNC_DISABLED) { plain.sync.snapshot() }
        expectCode(PdfException.Code.SYNC_DISABLED) { plain.sync.observeChanges().first() }
        viewer.destroy()
    }

    @Test
    fun aRecordFromOneDocumentAppliedToASecondCopyShowsTheAnnotation() = viewerTest {
        val viewer = started(config)
        val first = viewer.copy(sync = true)
        val second = viewer.copy(sync = true)
        val (change, square) = squareChange(viewer, first)
        assertEquals(1, change.records.size)
        val key = first.sync.keyOf(square)
        assertEquals(key, change.records[0].key)
        assertNull(second.sync.refOf(key!!))
        // As an app moves it: through the text form.
        val result = second.sync.apply(parseSyncChange(stringifySyncChange(change)))
        assertEquals(1, result.applied.size)
        assertEquals(emptyList<SyncDrop>(), result.dropped)
        val shown = second.sync.refOf(key)
        assertNotNull(shown)
        assertEquals(listOf(shown), second.annotations.list().map { it.annotationRef })
        assertEquals(1, second.sync.snapshot().records.size)
        viewer.destroy()
    }

    @Test
    fun anAuthorWithoutRightsIsRefused() = viewerTest {
        val viewer = started(config)
        val first = viewer.copy(sync = true)
        val second = viewer.copy(sync = true)
        val (change, _) = squareChange(viewer, first)
        val reader = SyncAuthor(SyncIdentity("reader"), listOf("annotations:update:self"))
        val result = second.sync.apply(change, SyncApplyOptions(author = reader))
        assertEquals(emptyList<SyncRecord>(), result.applied)
        assertEquals(listOf(SyncDropReason.PERMISSION_DENIED), result.dropped.map { it.reason })
        assertEquals(emptyList<SyncRecord>(), second.sync.snapshot().records)
        assertEquals(emptyList<AnnotationInfo>(), second.annotations.list())
        viewer.destroy()
    }
}
