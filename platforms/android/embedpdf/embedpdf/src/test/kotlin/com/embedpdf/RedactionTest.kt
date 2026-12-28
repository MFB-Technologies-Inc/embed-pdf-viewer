package com.embedpdf

import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class RedactionTest {
    data class Opened(
        val viewer: PdfViewer,
        val document: DocumentInfo,
        val redaction: RedactionCapability,
        val search: SearchCapability,
    )

    private suspend fun opened(): Opened {
        val viewer = started(
            ViewerConfig(search = SearchConfig(), interaction = true, annotation = "", redaction = RedactionConfig()),
        )
        val document = viewer.open(Fixture.bytes("report"))
        viewer.annotations(document).refresh()
        return Opened(viewer, document, viewer.redaction(document), viewer.search(document))
    }

    @Test
    fun markingAnAreaIsPendingAndObserved() = viewerTest {
        val (viewer, document, redaction, _) = opened()
        val page = viewer.pages(document)[0].page
        val events = subscribed(redaction.observeEvents())
        val mark = redaction.markArea(Rect(x = 72.0, y = 72.0, width = 200.0, height = 20.0), page)
        assertEquals(listOf(mark), redaction.pending(page))
        events.nextMapped { it as? RedactionEventPendingChanged }
        redaction.unmark(listOf(mark.annotationRef))
        assertEquals(0, redaction.pendingCount(page))
        viewer.destroy()
    }

    @Test
    fun applyingMatchesRemovesTheText() = viewerTest {
        val (viewer, _, redaction, search) = opened()
        assertTrue(redaction.canApply())
        val before = search.findAll(SearchQuery(text = "Report"))
        val page = before.first().page
        val marks = redaction.markMatches(SearchQuery(text = "Report"), listOf(page))
        assertFalse(marks.isEmpty())
        val result = redaction.applyPages(listOf(page))
        assertEquals(RedactionPageStatus.APPLIED, result.results.first().status)
        val after = search.findAll(SearchQuery(text = "Report"))
        assertTrue(after.all { it.page != page })
        viewer.destroy()
    }

    /** Without `doc.redact` no apply goes through, and the mark and the text stay. */
    @Test
    fun applyingWithoutTheRightToRedactIsPermissionDenied() = viewerTest {
        val viewer = started(
            ViewerConfig(
                scope = listOf("doc.open", "doc.pages.modify", "doc.annotate.modify", "doc.text.search", "doc.text.copy"),
                search = SearchConfig(), interaction = true, annotation = "", redaction = RedactionConfig(),
            ),
        )
        val document = viewer.open(Fixture.bytes("report"))
        viewer.annotations(document).refresh()
        val redaction = viewer.redaction(document)
        val search = viewer.search(document)
        val before = search.findAll(SearchQuery(text = "Report")).size
        assertTrue(before > 0)
        val page = viewer.pages(document)[0].page
        val mark = redaction.markPage(page)
        assertFalse(redaction.canApply())
        val calls = mapOf<String, suspend () -> Unit>(
            "applyAll" to { redaction.applyAll() },
            "apply" to { redaction.apply(listOf(mark.annotationRef)) },
            "applyPages" to { redaction.applyPages(listOf(page)) },
        )
        for ((name, call) in calls) {
            val error = expectCode(PdfException.Code.PERMISSION_DENIED, name, call)
            assertTrue("$name: ${error.detail}", "doc.redact" in error.detail)
        }
        assertEquals(1, redaction.pendingCount())
        assertEquals(before, search.findAll(SearchQuery(text = "Report")).size)
        viewer.destroy()
    }

    @Test
    fun aClosedDocumentsCapabilityThrows() = viewerTest {
        val (viewer, document, redaction, _) = opened()
        viewer.close(document)
        val error = expectCode(PdfException.Code.INSTANCE_CLOSED) { redaction.pending() }
        assertEquals("PluginError", error.name)
        viewer.destroy()
    }

    @Test
    fun droppingTheStreamUnsubscribes() = viewerTest {
        val (viewer, _, redaction, _) = opened()
        val job = launch(start = CoroutineStart.UNDISPATCHED) { redaction.observeEvents().collect {} }
        delay(20)
        job.cancel()
        job.join()
        redaction.pending()
        viewer.destroy()
    }

    @Test
    fun applyAllCancelsWhenTheCallerIsCancelled() = viewerTest {
        val (viewer, _, redaction, _) = opened()
        expectCancelledBeforeItStarts { redaction.applyAll() }
        redaction.pending()
        viewer.destroy()
    }

    @Test
    fun markMatchesCancelsWhenTheCallerIsCancelled() = viewerTest {
        val (viewer, _, redaction, _) = opened()
        expectCancelledBeforeItStarts { redaction.markMatches(SearchQuery(text = "e")) }
        redaction.pending()
        viewer.destroy()
    }

    @Test
    fun markMatchesStopsWhenCancelledMidCall() = viewerTest {
        val (viewer, _, redaction, search) = opened()
        // Every hit of "e" on report.pdf: an uncancelled mark makes one per hit,
        // which takes far longer than the cancel below allows.
        val hits = search.findAll(SearchQuery(text = "e"), ContentInclusion.NEVER).size
        assertTrue("only $hits hits", hits > 100)
        var marks: List<RedactionMark>? = null
        // Measured, not bounded: a cancelled call waits for the kernel's answer
        // without cancellation, so a timeout could not cut the wait short.
        val clock = System.nanoTime()
        val marking = launch { marks = redaction.markMatches(SearchQuery(text = "e")) }
        delay(300)
        marking.cancel()
        marking.join()
        val elapsed = (System.nanoTime() - clock) / 1_000_000
        assertTrue("the cancel took $elapsed ms", elapsed < 5_000)
        // A cancel before the search finds a hit returns no marks rather than
        // throwing, which a slow runner can hit; either way it never marks every hit.
        marks?.let { assertTrue("${it.size} of $hits marked", it.size < hits) }
        assertTrue(redaction.pendingCount() < hits)
        viewer.destroy()
    }

    @Test
    fun markMatchesCancelledBeforeAHitReturnsEmpty() = viewerTest {
        val (viewer, _, redaction, search) = opened()
        val events = subscribed(search.observeEvents())
        var marks: List<RedactionMark>? = null
        val marking = launch { marks = redaction.markMatches(SearchQuery(text = "e")) }
        events.nextMapped { it as? SearchEventStarted }
        marking.cancel()
        marking.join()
        assertEquals(emptyList<RedactionMark>(), marks)
        assertEquals(0, redaction.pendingCount())
        viewer.destroy()
    }

    // One per member that takes a `CancelToken`, beyond `applyAll` and
    // `markMatches` above. Each is called in an already-cancelled coroutine.

    data class Marked(val viewer: PdfViewer, val redaction: RedactionCapability, val mark: AnnotationRef, val page: PageRef)

    /** A pending mark on the first page. */
    private suspend fun marked(): Marked {
        val (viewer, document, redaction, _) = opened()
        val page = viewer.pages(document)[0].page
        val mark = redaction.markArea(Rect(x = 72.0, y = 72.0, width = 200.0, height = 20.0), page)
        return Marked(viewer, redaction, mark.annotationRef, page)
    }

    @Test
    fun markSelectionCancelsWhenTheCallerIsCancelled() = viewerTest {
        val (viewer, redaction, _, _) = marked()
        expectCancelledBeforeItStarts { redaction.markSelection() }
        viewer.destroy()
    }

    @Test
    fun markAreaCancelsWhenTheCallerIsCancelled() = viewerTest {
        val (viewer, redaction, _, page) = marked()
        expectCancelledBeforeItStarts { redaction.markArea(Rect(x = 72.0, y = 200.0, width = 50.0, height = 20.0), page) }
        assertEquals(1, redaction.pendingCount(page))
        viewer.destroy()
    }

    @Test
    fun markPageCancelsWhenTheCallerIsCancelled() = viewerTest {
        val (viewer, redaction, _, page) = marked()
        expectCancelledBeforeItStarts { redaction.markPage(page) }
        viewer.destroy()
    }

    @Test
    fun unmarkCancelsWhenTheCallerIsCancelled() = viewerTest {
        val (viewer, redaction, mark, page) = marked()
        expectCancelledBeforeItStarts { redaction.unmark(listOf(mark)) }
        assertEquals(1, redaction.pendingCount(page))
        viewer.destroy()
    }

    @Test
    fun clearPendingCancelsWhenTheCallerIsCancelled() = viewerTest {
        val (viewer, redaction, _, _) = marked()
        expectCancelledBeforeItStarts { redaction.clearPending() }
        viewer.destroy()
    }

    @Test
    fun updateLabelCancelsWhenTheCallerIsCancelled() = viewerTest {
        val (viewer, redaction, mark, _) = marked()
        expectCancelledBeforeItStarts { redaction.updateLabel(mark, RedactionLabelPatch(overlayText = "X")) }
        viewer.destroy()
    }

    @Test
    fun applyCancelsWhenTheCallerIsCancelled() = viewerTest {
        val (viewer, redaction, mark, page) = marked()
        expectCancelledBeforeItStarts { redaction.apply(listOf(mark)) }
        assertEquals(1, redaction.pendingCount(page))
        viewer.destroy()
    }

    @Test
    fun applyPagesCancelsWhenTheCallerIsCancelled() = viewerTest {
        val (viewer, redaction, _, page) = marked()
        expectCancelledBeforeItStarts { redaction.applyPages(listOf(page)) }
        viewer.destroy()
    }

    @Test
    fun markingTheSelectionCreatesOneMarkPerPage() = viewerTest {
        val viewer = started(ViewerConfig(interaction = true, selection = true, annotation = "", redaction = RedactionConfig()))
        val document = viewer.open(Fixture.bytes("report"))
        viewer.annotations(document).refresh()
        val page = viewer.pages(document)[0].page
        val selection = viewer.selection(document)
        selection.ensureLoaded(page)
        selection.selectPage(page)
        assertEquals(1, viewer.redaction(document).markSelection().size)
        viewer.destroy()
    }

    /** The companion refusals: the selection and search plugins left out. */
    @Test
    fun markSelectionAndMarkMatchesNeedTheirCompanionPlugins() = viewerTest {
        val viewer = started(ViewerConfig(interaction = true, annotation = "", redaction = RedactionConfig()))
        val document = viewer.open(Fixture.bytes("report"))
        val redaction = viewer.redaction(document)
        expectCode(PdfException.Code.UNSUPPORTED) { redaction.markSelection() }
        expectCode(PdfException.Code.UNSUPPORTED) { redaction.markMatches(SearchQuery(text = "Report")) }
        viewer.destroy()
    }
}
