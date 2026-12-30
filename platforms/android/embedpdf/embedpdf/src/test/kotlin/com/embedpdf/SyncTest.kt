package com.embedpdf

import kotlinx.coroutines.withTimeout
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.async
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.first
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.atomic.AtomicInteger
import java.lang.reflect.InvocationTargetException
import kotlin.coroutines.Continuation
import kotlin.coroutines.EmptyCoroutineContext

/** `doc.sync` through [DocumentSync]: the checks every wrapper makes. */
class SyncTest {
    private val config = ViewerConfig(interaction = true, annotation = "", pageEdit = true)

    private data class Copy(val document: DocumentInfo, val sync: DocumentSync.Client, val annotations: AnnotationCapability)

    private suspend fun PdfViewer.copy(sync: Boolean, file: String = "report", namePrefix: String? = null): Copy {
        val order = if (sync) OpenSync.CLIENT else OpenSync.OFF
        val document = open(Fixture.bytes(file), sync = order, annotationNamePrefix = namePrefix)
        return Copy(document, clientSync(document), annotations(document))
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
        assertEquals(listOf<String?>("reader"), result.dropped.map { it.authorId })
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
        val origin = SyncApplyOrigin(sessionId = "peer-1", at = "2026-12-14T10:00:00.000Z", serverSequence = 7L)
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
        val applies = DocumentSync.Client::class.java.methods.filter { it.name == "apply" }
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

    // ── who orders the records ──

    /** A square drawn on [document]: what [AnnotationCapability.create] returns. */
    private suspend fun PdfViewer.square(document: DocumentInfo): AnnotationRef =
        annotations(document).create(AnnotationTest.SQUARE, pages(document)[0].page)

    @Test
    fun theShapeFollowsTheOrderTheDocumentOpenedWith() = viewerTest {
        val viewer = started(config)
        val shapes = listOf(OpenSync.OFF, OpenSync.CLIENT, OpenSync.SERVER, null).map { order ->
            viewer.sync(viewer.open(Fixture.bytes("report"), sync = order))
        }
        assertTrue(shapes[0] is DocumentSync.Disabled)
        assertTrue(shapes[1] is DocumentSync.Client)
        assertTrue(shapes[2] is DocumentSync.Server)
        assertTrue("no viewer setting: no sync", shapes[3] is DocumentSync.Disabled)
        assertEquals(listOf(null, SyncOrder.CLIENT, SyncOrder.SERVER, null), shapes.map { it.order })
        viewer.destroy()
    }

    /** `wrong-sync-order`: each order's own calls, made on a document of the other. */
    @Test
    fun callsOfTheOtherOrderThrowWrongSyncOrder() = viewerTest {
        val viewer = started(config)
        val client = viewer.open(Fixture.bytes("report"), sync = OpenSync.CLIENT)
        val server = viewer.open(Fixture.bytes("report"), sync = OpenSync.SERVER)
        val wrong = PdfException.Code.WRONG_SYNC_ORDER
        expectCode(wrong) { viewer.serverSync(client).pending() }
        expectCode(wrong) { viewer.serverSync(client).pendingFlow.first() }
        val answer = SyncAnswer(SyncBase("0".repeat(64), 1uL, null), "nothing", emptyList(), emptyList(), emptyMap())
        expectCode(wrong) { viewer.serverSync(client).answer(answer) }
        expectCode(wrong) { viewer.clientSync(server).observeChanges().first() }
        expectCode(wrong) { viewer.clientSync(server).sends().first() }
        viewer.destroy()
    }

    /** The server's answer that confirms every record of [submission] as sent. */
    private fun confirm(submission: SyncSubmission): SyncAnswer =
        SyncAnswer(submission.change.base, submission.submissionId, submission.change.records, emptyList(), submission.change.resources)

    @Test
    fun aSubmissionAnsweredSettledKeepsTheAnnotation() = viewerTest {
        val viewer = started(config)
        val document = viewer.open(Fixture.bytes("report"), sync = OpenSync.SERVER)
        val sync = viewer.sync(document) as DocumentSync.Server
        val hints = subscribed(sync.pendingFlow)
        assertEquals(emptyList<SyncSubmission>(), sync.pending())
        val square = viewer.square(document)
        hints.nextMapped { it }
        val pending = sync.pending()
        assertEquals(1, pending.size)
        assertEquals(sync.keyOf(square), pending[0].change.records.single().key)
        // As an app moves it: through the text form.
        val answer = parseSyncAnswer(stringifySyncAnswer(confirm(pending[0])))
        assertEquals(SyncAnswerOutcome.SETTLED, sync.answer(answer))
        assertEquals(SyncAnswerOutcome.IGNORED, sync.answer(answer))
        assertEquals(emptyList<SyncSubmission>(), sync.pending())
        assertEquals(listOf(square), viewer.annotations(document).list().map { it.annotationRef })
        assertEquals(1, sync.snapshot().records.size)
        viewer.destroy()
    }

    /**
     * The server keeps its row: a deletion it answers with the row it holds is refused, and the
     * annotation comes back.
     */
    @Test
    fun aRefusedSubmissionBringsTheAnnotationBack() = viewerTest {
        val viewer = started(config)
        val document = viewer.open(Fixture.bytes("report"), sync = OpenSync.SERVER)
        val sync = viewer.serverSync(document)
        val annotations = viewer.annotations(document)
        val square = viewer.square(document)
        val created = sync.pending().single()
        assertEquals(SyncAnswerOutcome.SETTLED, sync.answer(confirm(created)))
        val key = checkNotNull(sync.keyOf(square))
        annotations.delete(square)
        assertEquals(emptyList<AnnotationInfo>(), annotations.list())
        val deletion = sync.pending().single()
        val refused = SyncAnswer(deletion.change.base, deletion.submissionId, created.change.records, emptyList(), created.change.resources)
        assertEquals(SyncAnswerOutcome.SETTLED, sync.answer(refused))
        val back = checkNotNull(sync.refOf(key)) { "the server's row is shown again" }
        assertEquals(listOf(back), annotations.list().map { it.annotationRef })
        assertEquals(emptyList<SyncSubmission>(), sync.pending())
        viewer.destroy()
    }

    @Test
    fun aServerOrderedSnapshotCrossesAsTextAndSplits() = viewerTest {
        val viewer = started(config)
        val document = viewer.open(Fixture.bytes("report"), sync = OpenSync.SERVER)
        val sync = viewer.serverSync(document)
        viewer.square(document)
        sync.answer(confirm(sync.pending().single()))
        val snapshot = sync.snapshot()
        assertEquals(snapshot.records.map { it.key }, parseSyncSnapshot(stringifySyncSnapshot(snapshot)).records.map { it.key })
        assertEquals(snapshot.records.map { it.key }, splitSyncSnapshot(snapshot).flatMap { part -> part.records.map { it.key } })
        viewer.destroy()
    }

    // ── the viewer's sync ──

    /** A [SyncConnect] that answers at once and counts its calls. */
    private class Connector : SyncConnect {
        val connected = CopyOnWriteArrayList<String>()
        val threads = CopyOnWriteArrayList<String>()
        val ended = AtomicInteger()

        override suspend fun connect(connection: SyncConnection): SyncCleanup {
            connected.add(connection.documentId)
            threads.add(Thread.currentThread().name)
            return SyncCleanup { ended.incrementAndGet() }
        }
    }

    @Test
    fun theViewerSyncOpensAndConnectsEveryDocumentInItsOrder() = viewerTest {
        val connector = Connector()
        val viewer = started(
            ViewerConfigBuilder(config).sync(SyncOrder.CLIENT, connector).annotationNamePrefix("kim:").build(),
        )
        val connected = viewer.open(Fixture.bytes("report"))
        val off = viewer.open(Fixture.bytes("report"), sync = OpenSync.OFF)
        assertEquals(listOf(connected.id), connector.connected)
        assertTrue(connector.threads.single(), connector.threads.single().startsWith("DefaultDispatcher"))
        assertTrue(viewer.sync(connected) is DocumentSync.Client)
        assertTrue(viewer.sync(off) is DocumentSync.Disabled)
        val square = viewer.square(connected)
        val name = (viewer.clientSync(connected).keyOf(square) as SyncKeyNamed).name
        assertTrue(name, name.startsWith("kim:"))
        viewer.destroy()
    }

    /**
     * Closing mid-send: the close of a connected document waits for each send the app has not
     * answered, and the connection ends once, after the send.
     */
    @Test
    fun aCloseMidSendWaitsForTheSendThenEndsTheConnection() = viewerTest {
        val connector = Connector()
        val viewer = started(ViewerConfigBuilder(config).sync(SyncOrder.CLIENT, connector).build())
        val document = viewer.open(Fixture.bytes("report"))
        val sync = viewer.clientSync(document)
        val sends = subscribed(sync.sends())
        // The subscription is in once a call after it has answered.
        sync.snapshot()
        viewer.square(document)
        val send = sends.nextMapped { it }
        assertEquals(1, send.change.records.size)
        val closing = async(start = CoroutineStart.UNDISPATCHED) { viewer.close(document) }
        delay(300)
        assertFalse("the close waits for the send", closing.isCompleted)
        assertEquals(0, connector.ended.get())
        send.sent()
        closing.await()
        assertEquals(1, connector.ended.get())
        viewer.destroy()
    }

    /** A connect that suspends: the open waits for it, then the document is connected. */
    @Test
    fun aConnectThatSuspendsHoldsTheOpenUntilItReturns() = viewerTest {
        val gate = CompletableDeferred<Unit>()
        val connections = CopyOnWriteArrayList<SyncConnection>()
        val viewer = started(
            ViewerConfigBuilder(config).sync(SyncOrder.SERVER) { connection ->
                connections.add(connection)
                gate.await()
                null
            }.build(),
        )
        val opening = async(start = CoroutineStart.UNDISPATCHED) { viewer.open(Fixture.bytes("report")) }
        withTimeout(10_000) { while (connections.isEmpty()) delay(10) }
        delay(200)
        assertFalse("the open waits for the connect", opening.isCompleted)
        gate.complete(Unit)
        val document = withTimeout(10_000) { opening.await() }
        val connection = connections.single()
        assertEquals(document.id, connection.documentId)
        assertTrue(connection.sync is DocumentSync.Server)
        assertFalse(connection.isAborted)
        assertEquals(0, viewer.serverSync(document).pending().size)
        viewer.destroy()
    }

    /** A connect that throws fails the open with `operation-failed`, whatever it threw. */
    @Test
    fun aConnectThatThrowsFailsTheOpen() = viewerTest {
        val viewer = started(
            ViewerConfigBuilder(config).sync(SyncOrder.CLIENT) { throw java.io.IOException("the room is full") }.build(),
        )
        val refused = withTimeout(10_000) {
            expectCode(PdfException.Code.OPERATION_FAILED) { viewer.open(Fixture.bytes("report")) }
        }
        assertTrue(refused.detail, refused.detail.startsWith("initial sync of"))
        viewer.destroy()
    }

    /** A document closed while its connect is pending aborts the connection, which cancels the connect. */
    @Test
    fun anAbortWhileTheConnectIsPendingCancelsIt() = viewerTest {
        val started = CompletableDeferred<SyncConnection>()
        val cancelled = CompletableDeferred<Unit>()
        val viewer = started(
            ViewerConfigBuilder(config).sync(SyncOrder.CLIENT) { connection ->
                started.complete(connection)
                try {
                    awaitCancellation()
                } finally {
                    cancelled.complete(Unit)
                }
            }.build(),
        )
        val opening = async(start = CoroutineStart.UNDISPATCHED) { runCatching { viewer.open(Fixture.bytes("report")) } }
        val connection = withTimeout(10_000) { started.await() }
        // Closing the tab while it loads rolls the open back, which aborts the connection.
        val loading = checkNotNull(viewer.document(connection.documentId))
        assertEquals(DocumentStatus.LOADING, loading.status)
        viewer.close(loading)
        withTimeout(10_000) { connection.aborted() }
        assertTrue(connection.isAborted)
        withTimeout(10_000) { cancelled.await() }
        assertTrue("the open failed", withTimeout(10_000) { opening.await() }.isFailure)
        viewer.destroy()
    }
}
