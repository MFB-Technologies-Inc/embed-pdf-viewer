package com.embedpdf

import kotlinx.coroutines.flow.first
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.lang.reflect.InvocationTargetException
import kotlin.coroutines.Continuation
import kotlin.coroutines.EmptyCoroutineContext

/** `doc.sync` through [DocumentSync]: the checks every wrapper makes. */
class SyncTest {
    private val config = ViewerConfig(interaction = true, annotation = "", pageEdit = true)

    private data class Copy(val document: DocumentInfo, val sync: DocumentSync, val annotations: AnnotationCapability)

    private suspend fun PdfViewer.copy(sync: Boolean, file: String = "report", namePrefix: String? = null): Copy {
        val document = open(Fixture.bytes(file), sync = sync, annotationNamePrefix = namePrefix)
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
        val result = second.sync.apply(change, author = reader)
        assertEquals(emptyList<SyncRecord>(), result.applied)
        assertEquals(listOf(SyncDropReason.PERMISSION_DENIED), result.dropped.map { it.reason })
        assertEquals(emptyList<SyncRecord>(), second.sync.snapshot().records)
        assertEquals(emptyList<AnnotationInfo>(), second.annotations.list())
        viewer.destroy()
    }

    @Test
    fun theStreamEndsWhenItsDocumentCloses() = viewerTest {
        val viewer = started(config)
        val closing = viewer.copy(sync = true)
        val other = viewer.copy(sync = true)
        val collector = collecting(closing.sync.observeChanges())
        val others = subscribed(other.sync.observeChanges())
        closing.sync.snapshot()
        other.sync.snapshot()
        viewer.close(closing.document)
        assertTrue("the stream ended with its document", finishes(collector))
        // The other document's goes on.
        other.annotations.create(AnnotationTest.SQUARE, viewer.pages(other.document)[0].page)
        assertEquals(1, others.nextMapped { it }.records.size)
        viewer.destroy()
    }

    @Test
    fun aSnapshotAppliedToASecondCopyShowsTheAnnotation() = viewerTest {
        val viewer = started(config)
        val first = viewer.copy(sync = true)
        val second = viewer.copy(sync = true)
        val (_, square) = squareChange(viewer, first)
        val key = checkNotNull(first.sync.keyOf(square))
        val result = second.sync.apply(first.sync.snapshot())
        assertEquals(listOf(key), result.applied.map { it.key })
        assertEquals(emptyList<SyncDrop>(), result.dropped)
        val shown = second.sync.refOf(key)
        assertNotNull(shown)
        assertEquals(listOf(shown), second.annotations.list().map { it.annotationRef })
        viewer.destroy()
    }

    @Test
    fun theNamePrefixStartsTheNameOfAnAnnotationTheDocumentMakes() = viewerTest {
        val viewer = started(config)
        val copy = viewer.copy(sync = true, namePrefix = "alice:")
        val square = copy.annotations.create(AnnotationTest.SQUARE, viewer.pages(copy.document)[0].page)
        val name = (copy.sync.keyOf(square) as SyncKeyNamed).name
        assertTrue(name, name.startsWith("alice:") && name.length > "alice:".length)
        viewer.destroy()
    }

    @Test
    fun aChangeOfAnotherFileIsRefusedAsOtherVersion() = viewerTest {
        val viewer = started(config)
        val first = viewer.copy(sync = true)
        val other = viewer.copy(sync = true, file = "colors")
        val (change, _) = squareChange(viewer, first)
        expectCode(PdfException.Code.OTHER_VERSION) { other.sync.apply(change) }
        viewer.destroy()
    }

    @Test
    fun aPageEditRefusesEveryExchangeAsNeedsNewBase() = viewerTest {
        val viewer = started(config)
        val first = viewer.copy(sync = true)
        val second = viewer.copy(sync = true)
        val (change, _) = squareChange(viewer, first)
        val page = viewer.pages(second.document)[0].page
        viewer.pageEdit(second.document).rotate(listOf(page), turn = PageEditTurn.CLOCKWISE)
        expectCode(PdfException.Code.NEEDS_NEW_BASE) { second.sync.apply(change) }
        expectCode(PdfException.Code.NEEDS_NEW_BASE) { second.sync.snapshot() }
        viewer.destroy()
    }

    @Test
    fun anApplyWithAnOriginPublishesTheAnnotation() = viewerTest {
        val viewer = started(config)
        val first = viewer.copy(sync = true)
        val second = viewer.copy(sync = true)
        val (change, _) = squareChange(viewer, first)
        val events = subscribed(second.annotations.observeEvents())
        val origin = SyncApplyOrigin(sessionId = "peer-1", at = "2026-12-14T10:00:00.000Z", serverSequence = 7.0)
        // No public annotation event carries an origin, so this checks what
        // crosses; `an_applied_origin_reaches_the_published_event` in
        // `crates/epdf-viewer-host/src/sync.rs` checks the rest of the way.
        assertEquals(origin, syncApplyOptions(author = null, origin = origin).origin)
        second.sync.apply(change, origin = origin)
        val created = events.nextMapped { it as? AnnotationEventCreated }
        assertEquals(second.annotations.list().map { it.annotationRef }, listOf(created.event.annotation.annotationRef))
        viewer.destroy()
    }

    /**
     * A nullable author doesn't compile (`scripts/cu-c8/kotlin-null-author.sh`
     * in the 2026-12-14 catch-up's records); a null forced in from Java is
     * refused before anything is sent.
     */
    @Test
    fun aMissingAuthorIsRefusedNeverATrustedRestore() = viewerTest {
        val viewer = started(config)
        val first = viewer.copy(sync = true)
        val second = viewer.copy(sync = true)
        val (change, _) = squareChange(viewer, first)
        val applies = DocumentSync::class.java.methods.filter { it.name == "apply" }
        for (apply in applies) {
            assertFalse("$apply", apply.parameterTypes.any { it == uniffi.epdf_viewer_host.SyncApplyOptions::class.java })
        }
        val authored = applies.filter { SyncAuthor::class.java in it.parameterTypes }
        assertEquals("a change and a snapshot", 2, authored.size)
        val snapshot = first.sync.snapshot()
        for (apply in authored) {
            val subject = if (apply.parameterTypes[0] == SyncChange::class.java) change else snapshot
            val done = object : Continuation<Any?> {
                override val context = EmptyCoroutineContext
                override fun resumeWith(result: Result<Any?>) = Unit
            }
            val thrown = runCatching { apply.invoke(second.sync, subject, null, null, done) }.exceptionOrNull()
            val cause = (thrown as? InvocationTargetException)?.cause
            assertTrue("$apply: $thrown", cause is NullPointerException && cause.message!!.contains("author"))
        }
        assertEquals(emptyList<SyncRecord>(), second.sync.snapshot().records)
        // Left out altogether it is the trusted restore.
        assertEquals(1, second.sync.apply(change).applied.size)
        viewer.destroy()
    }
}
