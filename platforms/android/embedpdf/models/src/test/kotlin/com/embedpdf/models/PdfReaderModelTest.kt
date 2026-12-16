package com.embedpdf.models

import com.embedpdf.AnnotationOverlayItem
import com.embedpdf.AnnotationViewEnv
import com.embedpdf.DocumentStatus
import com.embedpdf.Fixture
import com.embedpdf.FormFillControlText
import com.embedpdf.FormValueInputChecked
import com.embedpdf.PdfException
import com.embedpdf.ToolId
import com.embedpdf.ViewerConfigBuilder
import com.embedpdf.expectCode
import com.embedpdf.annotations
import com.embedpdf.form
import com.embedpdf.interaction
import com.embedpdf.link
import com.embedpdf.metadata
import com.embedpdf.signatures
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.joinAll
import kotlinx.coroutines.launch
import kotlinx.coroutines.yield
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNotSame
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Rule
import org.junit.Test

class PdfReaderModelTest {
    @get:Rule
    val main = MainThreadRule()

    private fun session(model: PdfReaderModel): PdfReaderModel.Session =
        (model.phase.value as? PdfReaderModel.Phase.Ready)?.session ?: run {
            fail("expected Ready, got ${model.phase.value}")
            throw AssertionError()
        }

    /** Returns once an open started in another coroutine has set Loading, which it does before its first suspension. */
    private suspend fun untilLoading(model: PdfReaderModel) {
        repeat(1000) {
            if (model.phase.value == PdfReaderModel.Phase.Loading) return
            yield()
        }
        fail("expected Loading, got ${model.phase.value}")
    }

    @Test
    fun opensToReady() = mainTest {
        val model = PdfReaderModel()
        assertEquals(PdfReaderModel.Phase.Idle, model.phase.value)
        model.open(Fixture.bytes("report"), name = "report.pdf")
        val session = session(model)
        assertEquals(session.viewer.pages(session.document), session.pages)
        assertTrue(session.pages.isNotEmpty())
        assertEquals(DocumentStatus.READY, session.document.status)
        assertNotNull(session.search)
        assertNotNull(session.selection)
        assertNotNull(session.tools)
        assertNotNull(session.overlay)
        model.close()
        assertEquals(PdfReaderModel.Phase.Idle, model.phase.value)
        assertNull(model.viewer)
    }

    @Test
    fun opensAFileUrl() = mainTest {
        val model = PdfReaderModel(features = emptySet())
        model.open(Fixture.file("report").toURI().toURL())
        assertTrue(session(model).pages.isNotEmpty())
        model.close()
    }

    @Test
    fun nonPdfBytesFail() = mainTest {
        val model = PdfReaderModel()
        model.open("no".toByteArray())
        assertTrue("${model.phase.value}", model.phase.value is PdfReaderModel.Phase.Failed)
        // The failed tab the engine leaves behind is closed.
        assertEquals(0, model.viewer?.documentCount())
        // A failure does not end the model: the next open works.
        model.open(Fixture.bytes("report"))
        session(model)
        model.close()
    }

    @Test
    fun anEncryptedDocumentLocksThenUnlocks() = mainTest {
        val model = PdfReaderModel()
        model.open(Fixture.bytes("encrypted-hello"))
        val locked = model.phase.value as? PdfReaderModel.Phase.Locked ?: run { fail("expected Locked, got ${model.phase.value}"); return@mainTest }
        assertEquals(DocumentStatus.LOCKED, locked.document.status)
        assertNull(model.unlockError.value)
        model.unlock("wrong")
        assertTrue("${model.phase.value}", model.phase.value is PdfReaderModel.Phase.Locked)
        assertEquals(PdfException.Code.PERMISSION_DENIED, model.unlockError.value?.code)
        model.unlock("hôtel")
        val session = session(model)
        assertEquals(locked.document.id, session.document.id)
        assertEquals(DocumentStatus.READY, session.document.status)
        assertTrue(session.pages.isNotEmpty())
        assertNull(model.unlockError.value)
        model.close()
    }

    @Test
    fun anEncryptedDocumentOpensWithItsPassword() = mainTest {
        val model = PdfReaderModel(features = emptySet())
        model.open(Fixture.bytes("encrypted-hello"), password = "hôtel")
        session(model)
        model.close()
    }

    @Test
    fun unlockDoesNothingUnlessLocked() = mainTest {
        val model = PdfReaderModel(features = emptySet())
        model.unlock("hôtel")
        assertEquals(PdfReaderModel.Phase.Idle, model.phase.value)
        model.open(Fixture.bytes("report"))
        val before = session(model)
        model.unlock("hôtel")
        assertEquals(before.document, session(model).document)
        model.close()
    }

    @Test
    fun featuresPickThePlugins() = mainTest {
        val model = PdfReaderModel(features = emptySet())
        model.open(Fixture.bytes("report"))
        val session = session(model)
        assertNull(session.search)
        assertNull(session.selection)
        assertNull(session.tools)
        assertNull(session.overlay)
        expectCode(PdfException.Code.UNSUPPORTED) { session.viewer.interaction(session.document) }
        model.close()
    }

    @Test
    fun eachFeatureBringsItsOwnModel() = mainTest {
        val model = PdfReaderModel(features = setOf(PdfReaderModel.Feature.SEARCH, PdfReaderModel.Feature.LINKS))
        model.open(Fixture.bytes("report"))
        val session = session(model)
        assertNotNull(session.search)
        assertNull(session.selection)
        assertNull(session.tools)
        session.viewer.link(session.document)
        model.close()
    }

    @Test
    fun formsFeatureBuildsAFormLayerModel() = mainTest {
        val model = PdfReaderModel(features = setOf(PdfReaderModel.Feature.FORMS))
        model.open(Fixture.bytes("form_fields"))
        val session = session(model)
        val form = session.form ?: run { fail("expected a form model"); return@mainTest }
        val page = session.pages.first().page
        form.load(page)
        assertTrue(form.items(page).value.isNotEmpty())
        // The signature plugin comes with the form, for signature and image boxes.
        session.viewer.signatures(session.document)
        assertNull(session.search)
        model.close()
    }

    @Test
    fun theSessionsFormTakesATap() = mainTest {
        val model = PdfReaderModel(features = PdfReaderModel.Feature.entries.toSet())
        model.open(Fixture.bytes("form_fields"))
        val session = session(model)
        val form = session.form ?: run { fail("expected a form model"); return@mainTest }
        val page = session.pages.first().page
        form.load(page)
        val capability = session.viewer.form(session.document)
        val field = capability.fields().first { it.name == "subscribe" }
        val box = form.items(page).value.first { it.fieldRef == field.fieldRef }
        assertEquals(FormValueInputChecked(true), capability.value(box.fieldRef))
        form.press(box)
        assertNull(form.error.value)
        assertNull(form.lastRejection.value)
        assertEquals(FormValueInputChecked(false), capability.value(box.fieldRef))
        model.close()
    }

    @Test
    fun noFormsFeatureMeansNoFormModel() = mainTest {
        val model = PdfReaderModel()
        assertTrue(PdfReaderModel.Feature.FORMS !in model.features)
        model.open(Fixture.bytes("form_fields"))
        val session = session(model)
        assertNull(session.form)
        expectCode(PdfException.Code.UNSUPPORTED) { session.viewer.form(session.document) }
        model.close()
    }

    @Test
    fun formsWithoutTheSignaturePluginStillOpen() = mainTest {
        val model = PdfReaderModel(
            features = setOf(PdfReaderModel.Feature.FORMS),
            configure = { ViewerConfigBuilder(it.build().copy(signature = null)) },
        )
        model.open(Fixture.bytes("form_fields"))
        assertNotNull(session(model).form)
        model.close()
    }

    /**
     * The reader's views unload the old session's pages only after the next
     * document opens; a draft left for them to commit would reach a closed
     * document.
     */
    @Test
    fun theFormsDraftsCommitBeforeAnotherDocumentOpens() = draftsCommitBeforeTheDocumentCloses(closes = false)

    @Test
    fun theFormsDraftsCommitBeforeTheReaderCloses() = draftsCommitBeforeTheDocumentCloses(closes = true)

    private fun draftsCommitBeforeTheDocumentCloses(closes: Boolean) = mainTest {
        val model = PdfReaderModel(features = setOf(PdfReaderModel.Feature.FORMS))
        model.open(Fixture.bytes("form_fields"))
        val session = session(model)
        val form = session.form ?: run { fail("expected a form model"); return@mainTest }
        val page = session.pages.first().page
        form.load(page)
        val box = form.items(page).value.first { it.control is FormFillControlText }
        form.setDraft("Drafted", box)
        if (closes) model.close() else model.open(Fixture.bytes("features"))
        form.unload(page)
        form.commitDrafts()
        assertNull(form.error.value)
        assertNull(form.draft(box))
        model.close()
    }

    /** A call the next one supersedes before it starts never writes the drafts itself; the newest call does. */
    @Test
    fun theFormsDraftsCommitWhenTheirOpenIsSupersededBeforeItStarts() =
        theFormsDraftsCommitWhenTheirCallIsSupersededBeforeItStarts(firstCloses = false)

    @Test
    fun theFormsDraftsCommitWhenTheirCloseIsSupersededBeforeItStarts() =
        theFormsDraftsCommitWhenTheirCallIsSupersededBeforeItStarts(firstCloses = true)

    private fun theFormsDraftsCommitWhenTheirCallIsSupersededBeforeItStarts(firstCloses: Boolean) =
        draftsCommitInTheNewestCall({ if (firstCloses) it.close() else it.open(Fixture.bytes("report")) })

    @Test
    fun theFormsDraftsCommitWhenTwoCallsAreSupersededBeforeTheyStart() =
        draftsCommitInTheNewestCall({ it.open(Fixture.bytes("report")) }, { it.close() })

    /** Makes each of [superseded]'s calls, then an open that supersedes them all before any has started. */
    private fun draftsCommitInTheNewestCall(vararg superseded: suspend (PdfReaderModel) -> Unit) = mainTest {
        val model = PdfReaderModel(features = setOf(PdfReaderModel.Feature.FORMS))
        model.open(Fixture.bytes("form_fields"))
        val session = session(model)
        val form = session.form ?: run { fail("expected a form model"); return@mainTest }
        val page = session.pages.first().page
        form.load(page)
        val box = form.items(page).value.first { it.control is FormFillControlText }
        form.setDraft("Drafted", box)
        // Undispatched, so each call is queued before the next is made; the
        // test dispatcher runs its work only once this coroutine suspends.
        val earlier = superseded.map { call -> launch(start = CoroutineStart.UNDISPATCHED) { call(model) } }
        model.open(Fixture.bytes("features"), name = "newest")
        earlier.joinAll()
        // A write reads the page again while its document is still open.
        val written = form.items(page).value.first { it.fieldRef == box.fieldRef }.control as FormFillControlText
        form.unload(page)
        form.commitDrafts()
        assertNull(form.error.value)
        assertNull(form.draft(box))
        assertEquals("Drafted", written.value)
        assertEquals("newest", session(model).document.name)
        model.close()
    }

    @Test
    fun theFormStopsFollowingWhenItsSessionGoesAway() = mainTest {
        val model = PdfReaderModel(features = setOf(PdfReaderModel.Feature.FORMS))
        model.open(Fixture.bytes("form_fields"))
        val first = session(model).form ?: run { fail("expected a form model"); return@mainTest }
        val following = first.start()
        model.open(Fixture.bytes("form_fields"))
        assertTrue(following.isCancelled)
        val second = session(model).form ?: run { fail("expected a form model"); return@mainTest }
        assertNotSame(first, second)
        val again = second.start()
        model.close()
        assertTrue(again.isCancelled)
    }

    /**
     * A committed stroke stays on the session's overlay until the page's
     * image records a render made after the commit; recording it drops the
     * stroke with no other call.
     */
    @Test
    fun theOverlayDropsACommittedStrokeWhenThePageImageShowsItsRender() = mainTest {
        val model = PdfReaderModel(features = setOf(PdfReaderModel.Feature.TOOLS))
        model.open(Fixture.bytes("annotation_kinds"))
        val session = session(model)
        val overlay = session.overlay ?: run { fail("expected an overlay model"); return@mainTest }
        val reader = session.reader
        val running = launch { reader.run() }
        reader.sizeChanged(390f, 844f, 2f)
        expectObserved({ reader.activeToolId.value != null }, true)
        val annotations = session.viewer.annotations(session.document)
        annotations.refresh()
        expectObserved(reader.forwardsDrags, true) { session.viewer.interaction(session.document).activateTool(ToolId.INK) }
        val following = overlay.start()
        val visible = reader.visiblePages.value.first()
        val page = visible.page
        overlay.load(page, AnnotationViewEnv(zoom = 1.0, rotation = 0.0))
        fun at(fraction: Double): Pair<Float, Float> =
            (visible.screenX + visible.transform.viewWidth * fraction).toFloat() to
                (visible.screenY + visible.transform.viewHeight * fraction).toFloat()
        expectObserved({ overlay.items(page).value.isNotEmpty() }, true) {
            at(0.30).let { (x, y) -> reader.pointerDown(x, y) }
            for (fraction in listOf(0.35, 0.40)) at(fraction).let { (x, y) -> reader.pointerMoved(x, y) }
            at(0.40).let { (x, y) -> reader.pointerUp(x, y) }
            reader.pointerCallsFinished()
        }
        expectObserved({ overlay.isHolding(page) }, true) { annotations.drafts.finishInkDraft() }
        expectObserved({ reader.renderRevision(page) > reader.presentedRevision(page) }, true)
        // The engine has re-rendered, but the image still shows the old render.
        assertTrue(overlay.isHolding(page))
        reader.pagePresented(page, reader.renderRevision(page))
        assertFalse(overlay.isHolding(page))
        assertEquals(emptyList<AnnotationOverlayItem>(), overlay.items(page).value)
        following.cancel()
        running.cancel()
        model.close()
    }

    @Test
    fun openingASecondDocumentClosesTheFirst() = mainTest {
        val model = PdfReaderModel()
        model.open(Fixture.bytes("report"))
        val first = session(model)
        model.open(Fixture.bytes("features"))
        val second = session(model)
        assertSame(first.viewer, second.viewer)
        assertNotEquals(first.document.id, second.document.id)
        assertEquals(1, second.viewer.documentCount())
        assertNotSame(first.reader, second.reader)
        model.close()
    }

    @Test
    fun anOpenSupersededByASecondOpenLeavesTheSecond() = mainTest {
        val model = PdfReaderModel(features = emptySet())
        val report = Fixture.bytes("report")
        val features = Fixture.bytes("features")
        val first = launch { model.open(report, name = "first") }
        untilLoading(model)
        model.open(features, name = "second")
        first.join()
        val session = session(model)
        assertEquals("second", session.document.name)
        assertEquals(1, session.viewer.documentCount())
        model.close()
    }

    @Test
    fun anOpenSupersededByCloseEndsIdle() = mainTest {
        val model = PdfReaderModel(features = emptySet())
        val opening = launch { model.open(Fixture.bytes("report")) }
        untilLoading(model)
        model.close()
        opening.join()
        assertEquals(PdfReaderModel.Phase.Idle, model.phase.value)
        assertNull(model.viewer)
    }

    @Test
    fun openShowsLoadingUntilItLands() = mainTest {
        val model = PdfReaderModel(features = emptySet())
        val opening = launch { model.open(Fixture.bytes("report")) }
        untilLoading(model)
        opening.join()
        session(model)
        model.close()
    }

    @Test
    fun configureAddsAPlugin() = mainTest {
        val model = PdfReaderModel(configure = { it.metadata() })
        model.open(Fixture.bytes("report"), name = "report.pdf")
        val session = session(model)
        session.viewer.metadata(session.document)
        // The features' own plugins are still there.
        assertNotNull(session.search)
        model.close()
    }

    @Test
    fun theDefaultModelLeavesOutTheMetadataPlugin() = mainTest {
        val model = PdfReaderModel()
        model.open(Fixture.bytes("report"), name = "report.pdf")
        val session = session(model)
        expectCode(PdfException.Code.UNSUPPORTED) { session.viewer.metadata(session.document) }
        model.close()
    }

    @Test
    fun configureAppliesToEachViewerTheModelStarts() = mainTest {
        var calls = 0
        val model = PdfReaderModel(
            configure = {
                calls += 1
                it.metadata()
            },
        )
        model.open(Fixture.bytes("report"))
        model.close()
        model.open(Fixture.bytes("report"))
        val session = session(model)
        session.viewer.metadata(session.document)
        assertEquals(2, calls)
        model.close()
    }

    @Test
    fun turningOffAFeaturesPluginFailsTheOpen() = mainTest {
        val model = PdfReaderModel(configure = { it.selection(false) })
        model.open(Fixture.bytes("report"))
        val failed = model.phase.value as? PdfReaderModel.Phase.Failed ?: run { fail("expected Failed, got ${model.phase.value}"); return@mainTest }
        assertEquals(PdfException.Code.UNSUPPORTED, failed.error.code)
        // Nothing is left open, and the model is not stuck.
        assertEquals(0, model.viewer?.documentCount())
        model.close()
    }

    @Test
    fun aCancelledOpenLeavesTheNextOpenWorking() = mainTest {
        val model = PdfReaderModel(features = emptySet())
        val opening = launch { model.open(Fixture.bytes("report")) }
        untilLoading(model)
        opening.cancel()
        opening.join()
        model.open(Fixture.bytes("features"), name = "next")
        assertEquals("next", session(model).document.name)
        model.close()
    }
}
