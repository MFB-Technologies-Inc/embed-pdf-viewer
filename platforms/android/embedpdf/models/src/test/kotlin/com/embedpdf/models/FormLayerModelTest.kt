package com.embedpdf.models

import com.embedpdf.ActionsConfig
import com.embedpdf.AnnotationRef
import com.embedpdf.DocumentInfo
import com.embedpdf.Fixture
import com.embedpdf.FormCapability
import com.embedpdf.FormConfig
import com.embedpdf.FormCreateFieldInput
import com.embedpdf.FormField
import com.embedpdf.FormFieldFamily
import com.embedpdf.FormFieldFormatDate
import com.embedpdf.FormFieldFormatTime
import com.embedpdf.FormFieldPatch
import com.embedpdf.FormFieldRef
import com.embedpdf.FormFieldSettingsPatch
import com.embedpdf.FormFillControlButton
import com.embedpdf.FormFillControlChoice
import com.embedpdf.FormFillControlText
import com.embedpdf.FormFillControlToggle
import com.embedpdf.FormFillItem
import com.embedpdf.FormFocusTarget
import com.embedpdf.FormLayerMode
import com.embedpdf.FormSetValueResult
import com.embedpdf.FormSetValueStatus
import com.embedpdf.FormSettingsPatch
import com.embedpdf.FormValidation
import com.embedpdf.FormValueInput
import com.embedpdf.FormValueInputChecked
import com.embedpdf.FormValueInputSelectedValues
import com.embedpdf.FormValueInputValue
import com.embedpdf.FormWidgetEvent
import com.embedpdf.OpenSequence
import com.embedpdf.PageRef
import com.embedpdf.PdfException
import com.embedpdf.PdfViewer
import com.embedpdf.Rect
import com.embedpdf.SignatureCompletionStatus
import com.embedpdf.SignatureConfig
import com.embedpdf.SignatureCapability
import com.embedpdf.SignatureFinishOptions
import com.embedpdf.SignatureFinishResultSigned
import com.embedpdf.SignatureDigest
import com.embedpdf.SignatureKeyAlgorithm
import com.embedpdf.SignatureMarkSource
import com.embedpdf.SignatureSignCompletion
import com.embedpdf.SignatureSignInput
import com.embedpdf.SignatureSigner
import com.embedpdf.StageConfig
import com.embedpdf.ToolId
import com.embedpdf.ViewerConfig
import com.embedpdf.forCurrentTimeZone
import com.embedpdf.form
import com.embedpdf.interaction
import com.embedpdf.signatures
import com.embedpdf.started
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeout
import kotlinx.coroutines.yield
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import java.lang.ref.WeakReference
import java.security.KeyFactory
import java.security.Signature
import java.security.spec.PKCS8EncodedKeySpec
import java.util.Base64
import java.util.concurrent.CountDownLatch

class FormLayerModelTest {
    @get:Rule
    val main = MainThreadRule()

    private class Opened(
        val viewer: PdfViewer,
        val document: DocumentInfo,
        val form: FormCapability,
        val model: FormLayerModel,
        val page0: PageRef,
    )

    /** `form_fields.pdf` with the form plugin, read, and a model over it. */
    private suspend fun CoroutineScope.opened(
        stage: StageConfig? = null,
        annotation: String? = null,
        validation: FormValidation = FormValidation.NONE,
    ): Opened {
        val viewer = started(
            ViewerConfig(interaction = true, stage = stage, annotation = annotation, form = FormConfig(validation = validation)),
        )
        val document = viewer.open(Fixture.bytes("form_fields"))
        val form = viewer.form(document)
        form.refresh()
        val page0 = viewer.pages(document).first().page
        return Opened(viewer, document, form, FormLayerModel(form, null, this), page0)
    }

    /**
     * Runs `start()` and waits for its first read: a field setting the test
     * changed first shows in `settings`.
     */
    private suspend fun observing(opened: Opened): Job {
        opened.form.updateSettings(FormSettingsPatch(fields = FormFieldSettingsPatch(tint = 0.5)))
        var observing: Job? = null
        expectObserved({ opened.model.settings.value.tint }, 0.5) { observing = opened.model.start() }
        return observing!!
    }

    /** The item of the field named [name] on page 0, as the model holds it now. */
    private suspend fun item(name: String, opened: Opened): FormFillItem {
        val field = opened.form.fields().first { it.name == name }
        return opened.model.items(opened.page0).value.first { it.fieldRef == field.fieldRef }
    }

    @Test
    fun loadsOneItemPerWidgetOnPageZero() = mainTest {
        val opened = opened()
        assertTrue(opened.model.items(opened.page0).value.isEmpty())
        opened.model.load(opened.page0)
        // A label is the field's alternate name when it has one, and a
        // radio's adds its own name.
        assertEquals(
            listOf(
                "Your full name", "notes", "subscribe", "colour: Red", "colour: Blue", "country", "languages", "submit",
                "quantity", "signature", "orphan",
            ),
            opened.model.items(opened.page0).value.map { it.label },
        )
        opened.viewer.destroy()
    }

    /**
     * One flow per page, so a view that collects `items(page)` on each
     * recomposition keeps its collector rather than starting a new one.
     */
    @Test
    fun itemsGivesOneFlowPerPage() = mainTest {
        val opened = opened()
        val flow = opened.model.items(opened.page0)
        assertSame(flow, opened.model.items(opened.page0))
        opened.model.load(opened.page0)
        assertSame(flow, opened.model.items(opened.page0))
        assertTrue(flow.value.isNotEmpty())
        opened.model.unload(opened.page0)
        assertSame(flow, opened.model.items(opened.page0))
        assertTrue(flow.value.isEmpty())
        opened.viewer.destroy()
    }

    @Test
    fun pressingACheckboxTogglesItOnceEachTime() = mainTest {
        val opened = opened()
        opened.model.load(opened.page0)
        val box = item("subscribe", opened)
        assertEquals(FormValueInputChecked(true), opened.form.value(box.fieldRef))
        opened.model.press(box)
        assertEquals(FormValueInputChecked(false), opened.form.value(box.fieldRef))
        opened.model.press(item("subscribe", opened))
        assertEquals(FormValueInputChecked(true), opened.form.value(box.fieldRef))
        opened.viewer.destroy()
    }

    @Test
    fun pressingARadioSelectsItsExportValue() = mainTest {
        val opened = opened()
        opened.model.load(opened.page0)
        val field = opened.form.fields().first { it.name == "colour" }
        fun radio(blue: Boolean): FormFillItem = opened.model.items(opened.page0).value.first {
            val control = it.control
            it.fieldRef == field.fieldRef && control is FormFillControlToggle && control.radio &&
                (control.exportValue == "Blue") == blue
        }
        val other = radio(blue = false)
        opened.model.press(other)
        assertEquals(FormValueInputValue((other.control as FormFillControlToggle).exportValue), opened.form.value(field.fieldRef))
        opened.model.press(radio(blue = true))
        assertEquals(FormValueInputValue("Blue"), opened.form.value(field.fieldRef))
        opened.viewer.destroy()
    }

    @Test
    fun commitTextWritesAndEmptyClears() = mainTest {
        val opened = opened()
        opened.model.load(opened.page0)
        val name = item("billing.name", opened)
        opened.model.commitText("ACME", name)
        assertEquals(FormValueInputValue("ACME"), opened.form.value(name.fieldRef))
        opened.model.commitText("", item("billing.name", opened))
        // The form reads a cleared text back as an empty one.
        assertEquals(FormValueInputValue(""), opened.form.value(name.fieldRef))
        assertTrue(item("billing.name", opened).empty)
        assertNull(opened.model.lastRejection.value)
        opened.viewer.destroy()
    }

    @Test
    fun selectWritesComboAndList() = mainTest {
        val opened = opened()
        opened.model.load(opened.page0)
        val country = item("country", opened)
        opened.model.select(listOf("DE"), country)
        assertEquals(FormValueInputValue("DE"), opened.form.value(country.fieldRef))
        val languages = item("languages", opened)
        opened.model.select(listOf("fr", "ja"), languages)
        assertEquals(FormValueInputSelectedValues(listOf("fr", "ja")), opened.form.value(languages.fieldRef))
        opened.viewer.destroy()
    }

    /** The field itself takes writes; only the item is disabled, so the model's check is what refuses. */
    @Test
    fun aDisabledTextBoxTakesNoText() = mainTest {
        val opened = opened()
        opened.model.load(opened.page0)
        val name = item("billing.name", opened).copy(disabled = true)
        opened.model.commitText("ACME", name)
        assertEquals(FormValueInputValue("Ada Lovelace"), opened.form.value(name.fieldRef))
        assertNull(opened.model.committedText(name))
        opened.viewer.destroy()
    }

    @Test
    fun aDisabledTextBoxTakesNoDraft() = mainTest {
        val opened = opened()
        opened.model.load(opened.page0)
        val name = item("billing.name", opened).copy(disabled = true)
        opened.model.setDraft("ACME", name)
        assertNull(opened.model.draft(name))
        opened.model.commitDrafts()
        assertEquals(FormValueInputValue("Ada Lovelace"), opened.form.value(name.fieldRef))
        opened.viewer.destroy()
    }

    /** Disabling a box keeps new text out, not a draft typed before. */
    @Test
    fun aDraftTypedBeforeTheBoxWasDisabledIsStillWritten() = mainTest {
        val opened = opened()
        opened.model.load(opened.page0)
        val name = item("billing.name", opened)
        opened.model.setDraft("ACME", name)
        val disabled = name.copy(disabled = true)
        opened.model.commitDraft(disabled)
        assertEquals(FormValueInputValue("ACME"), opened.form.value(name.fieldRef))
        assertNull(opened.model.draft(name))
        opened.viewer.destroy()
    }

    @Test
    fun aDisabledChoiceTakesNoSelection() = mainTest {
        val opened = opened()
        opened.model.load(opened.page0)
        val country = item("country", opened).copy(disabled = true)
        val before = opened.form.value(country.fieldRef)
        opened.model.select(listOf("DE"), country)
        assertEquals(before, opened.form.value(country.fieldRef))
        opened.viewer.destroy()
    }

    /**
     * No form setting turns the layer to `SHOW`; the active tool does: one
     * that doesn't enable `form-fill`, as the built-in zoom tool.
     */
    @Test
    fun showModeIgnoresPress() = mainTest {
        val opened = opened()
        opened.viewer.interaction(opened.document).activateTool(ToolId.ZOOM)
        assertEquals(FormLayerMode.SHOW, opened.form.layerMode())
        val observing = observing(opened)
        assertEquals(FormLayerMode.SHOW, opened.model.mode.value)
        opened.model.load(opened.page0)
        val box = item("subscribe", opened)
        opened.model.press(box)
        assertEquals(FormValueInputChecked(true), opened.form.value(box.fieldRef))
        observing.cancel()
        opened.viewer.destroy()
    }

    @Test
    fun showModeIgnoresCommitTextAndSelect() = mainTest {
        val opened = opened()
        opened.viewer.interaction(opened.document).activateTool(ToolId.ZOOM)
        val observing = observing(opened)
        assertEquals(FormLayerMode.SHOW, opened.model.mode.value)
        opened.model.load(opened.page0)
        val name = item("billing.name", opened)
        val country = item("country", opened)
        val before = opened.form.value(country.fieldRef)
        assertNotEquals(FormValueInputValue("DE"), before)
        opened.model.commitText("ACME", name)
        assertEquals(FormValueInputValue("Ada Lovelace"), opened.form.value(name.fieldRef))
        assertNull(opened.model.committedText(name))
        opened.model.select(listOf("DE"), country)
        assertEquals(before, opened.form.value(country.fieldRef))
        observing.cancel()
        opened.viewer.destroy()
    }

    /** Design mode needs the annotation plugin, which moves the fields then. */
    @Test
    fun designModeTakesNoInput() = mainTest {
        val opened = opened(annotation = "")
        opened.viewer.interaction(opened.document).activateTool(ToolId.FORM_EDIT)
        assertEquals(FormLayerMode.DESIGN, opened.form.layerMode())
        val observing = observing(opened)
        assertEquals(FormLayerMode.DESIGN, opened.model.mode.value)
        opened.model.load(opened.page0)
        val box = item("subscribe", opened)
        val name = item("billing.name", opened)
        val country = item("country", opened)
        val before = opened.form.value(country.fieldRef)
        assertNotEquals(FormValueInputValue("DE"), before)
        opened.model.press(box)
        assertEquals(FormValueInputChecked(true), opened.form.value(box.fieldRef))
        opened.model.commitText("ACME", name)
        assertEquals(FormValueInputValue("Ada Lovelace"), opened.form.value(name.fieldRef))
        assertNull(opened.model.committedText(name))
        opened.model.select(listOf("DE"), country)
        assertEquals(before, opened.form.value(country.fieldRef))
        // The lent target declines when the app moves the cursor itself.
        assertTrue(name.annotationRef in opened.model.focusTargets)
        assertFalse(opened.form.focus(name.fieldRef))
        observing.cancel()
        opened.viewer.destroy()
    }

    /** The mode follows a tool switch, which sends no form event. */
    @Test
    fun modeFollowsTheActiveTool() = mainTest {
        val opened = opened()
        val observing = observing(opened)
        assertEquals(FormLayerMode.FILL, opened.model.mode.value)
        expectObserved(opened.model.mode, FormLayerMode.SHOW) {
            opened.viewer.interaction(opened.document).activateTool(ToolId.ZOOM)
        }
        observing.cancel()
        opened.viewer.destroy()
    }

    /**
     * Gives `billing.name` a date format and loads page 0; the field's item.
     * `form_fields.pdf` has no scripts, and `MaxLen` is no check the form
     * runs: the date format is, under `SCRIPTS`.
     */
    private suspend fun dateOnlyName(opened: Opened): FormFillItem {
        val field = opened.form.fields().first { it.name == "billing.name" }
        opened.form.update(field.fieldRef, FormFieldPatch(format = FormFieldFormatDate("yyyy-mm-dd")))
        opened.model.load(opened.page0)
        return item("billing.name", opened)
    }

    @Test
    fun rejectedWritePublishesLastRejection() = mainTest {
        val opened = opened(validation = FormValidation.SCRIPTS)
        val name = dateOnlyName(opened)
        opened.model.commitText("not a date", name)
        assertEquals(FormSetValueStatus.REJECTED, opened.model.lastRejection.value?.status)
        assertEquals("not a date", opened.model.draft(name))
        assertNull(opened.model.committedText(name))
        assertEquals(FormValueInputValue("Ada Lovelace"), opened.form.value(name.fieldRef))
        opened.model.commitText("2026-12-01", item("billing.name", opened))
        assertNull(opened.model.lastRejection.value)
        opened.viewer.destroy()
    }

    /**
     * The refused text is the draft again, and committing it once more only
     * gets the same refusal.
     */
    @Test
    fun aRefusedCommitKeepsTheText() = mainTest {
        val opened = opened(validation = FormValidation.SCRIPTS)
        val name = dateOnlyName(opened)
        opened.model.commitText("not a date", name)
        assertEquals("not a date", opened.model.draft(name))
        assertNull(opened.model.committedText(name))
        assertEquals(FormSetValueStatus.REJECTED, opened.model.lastRejection.value?.status)
        opened.model.commitDrafts()
        assertEquals(FormSetValueStatus.REJECTED, opened.model.lastRejection.value?.status)
        assertEquals("not a date", opened.model.draft(name))
        assertNull(opened.model.error.value)
        opened.viewer.destroy()
    }

    /**
     * The text typed while the write was in flight is newer than the refused
     * one, so it stays the draft.
     */
    @Test
    fun aDraftTypedDuringARefusedCommitStays() = mainTest {
        val opened = opened(validation = FormValidation.SCRIPTS)
        val name = dateOnlyName(opened)
        opened.model.widgetsRead = { opened.model.setDraft("2026-12-01", name) }
        opened.model.commitText("not a date", name)
        opened.model.widgetsRead = null
        assertEquals(FormSetValueStatus.REJECTED, opened.model.lastRejection.value?.status)
        assertEquals("2026-12-01", opened.model.draft(name))
        opened.viewer.destroy()
    }

    /**
     * The refused write lands while the newer one is still in flight: it
     * neither brings its text back nor drops the text the newer one holds.
     */
    @Test
    fun anOlderRefusedCommitDoesNotReplaceANewerOne() = mainTest {
        val opened = opened(validation = FormValidation.SCRIPTS)
        val model = opened.model
        val name = dateOnlyName(opened)
        val newerWritten = CompletableDeferred<Unit>()
        val olderLanded = CompletableDeferred<Unit>()
        var newer: Job? = null
        var reads = 0
        model.widgetsRead = {
            reads++
            if (reads == 1) {
                newer = launch { model.commitText("2026-12-01", name) }
                newerWritten.await()
            } else if (reads == 2) {
                newerWritten.complete(Unit)
                olderLanded.await()
            }
        }
        model.commitText("not a date", name)
        assertNull(model.draft(name))
        assertEquals("2026-12-01", model.committedText(name))
        olderLanded.complete(Unit)
        newer!!.join()
        assertNull(model.draft(name))
        assertEquals("2026-12-01", model.committedText(name))
        assertEquals(FormValueInputValue("2026-12-01"), opened.form.value(name.fieldRef))
        opened.viewer.destroy()
    }

    /**
     * The same text, refused as a time and then taken as a date: the newer
     * commit has landed when the older one does, and its text stays held.
     */
    @Test
    fun anOlderRefusedCommitKeepsTheSameTextHeld() = mainTest {
        val opened = opened(validation = FormValidation.SCRIPTS)
        val model = opened.model
        val name = dateOnlyName(opened)
        opened.form.update(name.fieldRef, FormFieldPatch(format = FormFieldFormatTime("HH:MM")))
        var refused: FormSetValueResult? = null
        model.widgetsRead = {
            model.widgetsRead = null
            refused = model.lastRejection.value
            opened.form.update(name.fieldRef, FormFieldPatch(format = FormFieldFormatDate("yyyy-mm-dd")))
            model.commitText("2026-12-01", name)
        }
        model.commitText("2026-12-01", name)
        assertEquals(FormSetValueStatus.REJECTED, refused?.status)
        assertNull(model.lastRejection.value)
        assertNull(model.draft(name))
        assertEquals("2026-12-01", model.committedText(name))
        opened.viewer.destroy()
    }

    /**
     * The page goes and comes back before the refusal lands, whether the
     * commit was in flight when the page went or the unload started it. A
     * second loaded page gives the unload's commit a page to read.
     */
    @Test
    fun aPageReloadedBeforeARefusedCommitLandsDoesNotGetTheTextBack() = mainTest {
        for (unloadStartsIt in listOf(false, true)) {
            val viewer = started(ViewerConfig(interaction = true, form = FormConfig(validation = FormValidation.SCRIPTS)))
            val document = viewer.open(Fixture.bytes("report"))
            val form = viewer.form(document)
            form.refresh()
            val pages = viewer.pages(document).take(2).map { it.page }
            val field = form.create(
                FormCreateFieldInput(
                    family = FormFieldFamily.TEXT,
                    name = "date",
                    page = pages[0],
                    bounds = Rect(x = 40.0, y = 40.0, width = 90.0, height = 30.0),
                ),
            )
            form.update(field.fieldRef, FormFieldPatch(format = FormFieldFormatDate("yyyy-mm-dd")))
            val model = FormLayerModel(form, null, this)
            for (page in pages) model.load(page)
            val box = model.items(pages[0]).value.first()
            model.widgetsRead = {
                model.widgetsRead = null
                if (!unloadStartsIt) model.unload(pages[0])
                model.load(pages[0])
            }
            if (unloadStartsIt) {
                model.setDraft("not a date", box)
                model.unload(pages[0])
                model.commitDrafts()
            } else {
                model.commitText("not a date", box)
            }
            assertTrue(model.items(pages[0]).value.isNotEmpty())
            assertNull("unload starts the commit: $unloadStartsIt", model.draft(box))
            assertEquals(FormSetValueStatus.REJECTED, model.lastRejection.value?.status)
            viewer.destroy()
        }
    }

    @Test
    fun itemsRefreshAfterAnExternalSetValue() = mainTest {
        val opened = opened()
        opened.model.load(opened.page0)
        val notes = item("notes", opened)
        assertTrue(notes.empty)
        val observing = observing(opened)
        expectObserved({ opened.model.items(opened.page0).value.first { it.fieldRef == notes.fieldRef }.empty }, false) {
            opened.form.setValue(FormValueInputValue("From elsewhere"), notes.fieldRef)
        }
        observing.cancel()
        opened.viewer.destroy()
    }

    @Test
    fun unloadCommitsPendingDraft() = mainTest {
        val opened = opened()
        opened.model.load(opened.page0)
        val name = item("billing.name", opened)
        opened.model.setDraft("Drafted", name)
        assertEquals("Drafted", opened.model.draft(name))
        assertEquals(mapOf(FormWidgetKey(name) to "Drafted"), opened.model.drafts.value)
        opened.model.unload(opened.page0)
        assertTrue(opened.model.items(opened.page0).value.isEmpty())
        assertNull(opened.model.draft(name))
        opened.model.commitDrafts()
        assertEquals(FormValueInputValue("Drafted"), opened.form.value(name.fieldRef))
        opened.viewer.destroy()
    }

    /**
     * A view's scope can end just before its page unloads, or just after,
     * before the unload's write has started. The text was typed before either.
     */
    @Test
    fun unloadCommitsAfterTheScopeIsCancelled() = mainTest {
        for (cancelFirst in listOf(true, false)) {
            val opened = opened()
            val scope = CoroutineScope(Job() + Dispatchers.Main.immediate)
            val model = FormLayerModel(opened.form, null, scope)
            model.load(opened.page0)
            val field = opened.form.fields().first { it.name == "billing.name" }.fieldRef
            val name = model.items(opened.page0).value.first { it.fieldRef == field }
            model.setDraft("Drafted", name)
            if (cancelFirst) scope.cancel()
            model.unload(opened.page0)
            if (!cancelFirst) scope.cancel()
            model.commitDrafts()
            assertEquals("cancelled before the unload: $cancelFirst", FormValueInputValue("Drafted"), opened.form.value(field))
            assertNull("cancelled before the unload: $cancelFirst", model.error.value)
            opened.viewer.destroy()
        }
    }

    /** The draft's write lands although the model's scope has ended, so nothing stops the signing. */
    @Test
    fun signCommitsAfterTheScopeIsCancelled() = mainTest {
        val signing = signing()
        val scope = CoroutineScope(Job() + Dispatchers.Main.immediate)
        val model = FormLayerModel(signing.form, signing.signatures, scope)
        model.load(signing.page0)
        model.setDraft("dana@example.com", signing.box)
        scope.cancel()
        val done = model.sign(
            SignatureSignInput(field = signing.field, mark = SignatureMarkSource(Fixture.bytes("signature_artwork"))),
            PemSigner(),
        )
        assertTrue(done.signature.signed)
        assertEquals(FormValueInputValue("dana@example.com"), signing.form.value(signing.box.fieldRef))
        assertNull(model.draft(signing.box))
        assertNull(model.error.value)
        signing.viewer.destroy()
    }

    /** The two revisions of a page, as a test sets them. */
    private class Revisions {
        var presented = 0L
        var requested = 0L
    }

    /** A model over [opened]'s form that reads [revisions], with the page loaded. */
    private suspend fun CoroutineScope.revised(opened: Opened, revisions: Revisions): Opened {
        val model = FormLayerModel(opened.form, null, this, { revisions.presented }, { revisions.requested })
        model.load(opened.page0)
        return Opened(opened.viewer, opened.document, opened.form, model, opened.page0)
    }

    /**
     * The second text is committed while the first one's image is drawn, so
     * that image doesn't show it.
     */
    @Test
    fun aSecondCommitKeepsItsTextUntilItsOwnImageShows() = mainTest {
        val revisions = Revisions()
        val opened = revised(opened(), revisions)
        val model = opened.model
        val name = item("billing.name", opened)
        val notes = item("notes", opened)
        model.commitText("ACME", name)
        revisions.requested = 1
        model.commitText("Later", notes)
        revisions.presented = 1
        model.pageRendered(opened.page0)
        assertNull(model.committedText(name))
        assertEquals("Later", model.committedText(notes))
        revisions.requested = 2
        // Told again of an image it knows.
        model.pageRendered(opened.page0)
        assertEquals("Later", model.committedText(notes))
        revisions.presented = 2
        model.pageRendered(opened.page0)
        assertNull(model.committedText(notes))
        opened.viewer.destroy()
    }

    /**
     * The second text is committed once the first one's image was asked for,
     * but only the second one's image shows. It has both texts.
     */
    @Test
    fun twoCommitsDrawnInOneImageGoTogether() = mainTest {
        val revisions = Revisions()
        val opened = revised(opened(), revisions)
        val model = opened.model
        val name = item("billing.name", opened)
        val notes = item("notes", opened)
        model.commitText("ACME", name)
        revisions.requested = 1
        model.commitText("Later", notes)
        revisions.requested = 2
        revisions.presented = 2
        model.pageRendered(opened.page0)
        assertNull(model.committedText(name))
        assertNull(model.committedText(notes))
        opened.viewer.destroy()
    }

    /**
     * The image can show before the write call returns. No later image
     * comes, so a text kept for its write would stay for good.
     */
    @Test
    fun aTextGoesAtItsImageWhileItsWriteRuns() = mainTest {
        val revisions = Revisions()
        val opened = revised(opened(), revisions)
        val model = opened.model
        val name = item("billing.name", opened)
        holdingWrites(model) {
            startDraftCommit("ACME", name, model)
            assertEquals("ACME", model.committedText(name))
            revisions.requested = 1
            revisions.presented = 1
            model.pageRendered(opened.page0)
            assertNull(model.committedText(name))
        }
        model.commitDrafts()
        assertNull(model.committedText(name))
        assertEquals(FormValueInputValue("ACME"), opened.form.value(name.fieldRef))
        opened.viewer.destroy()
    }

    /**
     * The app draws its own page images and calls only `pageRendered`, so the
     * reader's presented revision stays 0.
     */
    @Test
    fun aTextGoesWhenTheReaderRecordsNoImages() = mainTest {
        val revisions = Revisions()
        val opened = revised(opened(), revisions)
        val model = opened.model
        val name = item("billing.name", opened)
        revisions.requested = 1
        model.commitText("ACME", name)
        assertEquals("ACME", model.committedText(name))
        revisions.requested = 2
        model.pageRendered(opened.page0)
        assertNull(model.committedText(name))
        opened.viewer.destroy()
    }

    /**
     * The second write changes nothing and asks for no image, so the text
     * waits for the first one's, which was asked for before the second commit.
     */
    @Test
    fun theSameTextCommittedAgainStaysUntilItsImageShows() = mainTest {
        val revisions = Revisions()
        val opened = revised(opened(), revisions)
        val model = opened.model
        val name = item("billing.name", opened)
        model.commitText("ACME", name)
        revisions.requested = 1
        model.commitText("ACME", name)
        assertEquals("ACME", model.committedText(name))
        revisions.presented = 1
        model.pageRendered(opened.page0)
        assertNull(model.committedText(name))
        opened.viewer.destroy()
    }

    /**
     * The first text's image shows while the second write runs. No other
     * image comes, so the text goes once the write has changed nothing.
     */
    @Test
    fun theSameTextCommittedAgainGoesAfterAnImageDuringItsWrite() = mainTest {
        val revisions = Revisions()
        val opened = revised(opened(), revisions)
        val model = opened.model
        val name = item("billing.name", opened)
        model.commitText("ACME", name)
        revisions.requested = 1
        holdingWrites(model) {
            startDraftCommit("ACME", name, model)
            revisions.presented = 1
            model.pageRendered(opened.page0)
            // Nobody knows yet that the write changes nothing.
            assertEquals("ACME", model.committedText(name))
        }
        model.commitDrafts()
        assertNull(model.committedText(name))
        opened.viewer.destroy()
    }

    /**
     * Three commits of one text, the second's write ending last. Neither the
     * second nor the third changes anything, so the first one's image is the
     * only one to wait for.
     */
    @Test
    fun aTextCommittedThreeTimesGoesAtTheFirstOnesImage() = mainTest {
        val revisions = Revisions()
        val opened = revised(opened(), revisions)
        val model = opened.model
        val name = item("billing.name", opened)
        model.commitText("ACME", name)
        revisions.requested = 1
        holdingWrites(model) {
            startDraftCommit("ACME", name, model)
            model.commitText("ACME", name)
        }
        model.commitDrafts()
        assertEquals("ACME", model.committedText(name))
        revisions.presented = 1
        model.pageRendered(opened.page0)
        assertNull(model.committedText(name))
        opened.viewer.destroy()
    }

    /**
     * A second text in the same box is refused while the first still waits
     * for its image. The refused text is the draft again, which the box
     * shows, and no text is held under it, before that image or after.
     */
    @Test
    fun aRefusedSecondTextInABoxDropsTheHeldFirst() = mainTest {
        val revisions = Revisions()
        val opened = revised(opened(validation = FormValidation.SCRIPTS), revisions)
        val model = opened.model
        val name = dateOnlyName(opened)
        model.commitText("2026-12-01", name)
        assertEquals("2026-12-01", model.committedText(name))
        revisions.requested = 1
        model.commitText("not a date", name)
        assertEquals(FormSetValueStatus.REJECTED, model.lastRejection.value?.status)
        assertEquals("not a date", model.draft(name))
        assertNull(model.committedText(name))
        revisions.presented = 1
        model.pageRendered(opened.page0)
        assertNull(model.committedText(name))
        assertEquals(FormValueInputValue("2026-12-01"), opened.form.value(name.fieldRef))
        opened.viewer.destroy()
    }

    /** Without the revisions the model can't tell whose image shows. */
    @Test
    fun aTextHeldWithoutRevisionsGoesAtTheNextImage() = mainTest {
        val opened = opened()
        val model = opened.model
        model.load(opened.page0)
        val name = item("billing.name", opened)
        val notes = item("notes", opened)
        model.commitText("ACME", name)
        model.commitText("Later", notes)
        assertEquals("ACME", model.committedText(name))
        assertEquals("Later", model.committedText(notes))
        model.pageRendered(opened.page0)
        assertNull(model.committedText(name))
        assertNull(model.committedText(notes))
        opened.viewer.destroy()
    }

    /** The form layer a reader makes follows that reader's revisions. */
    @Test
    fun theReadersFormKeepsATextUntilItsOwnImageShows() = mainTest {
        val reading = PdfReaderModel(features = setOf(PdfReaderModel.Feature.FORMS))
        reading.open(Fixture.bytes("form_fields"))
        val session = (reading.phase.value as PdfReaderModel.Phase.Ready).session
        val model = checkNotNull(session.form)
        val reader = session.reader
        val running = launch { reader.run() }
        // The reader takes the size once it listens, and then counts renders too.
        reader.sizeChanged(390f, 844f, 2f)
        expectObserved({ reader.visiblePages.value.isNotEmpty() }, true)
        val page = session.pages.first().page
        model.load(page)
        val fields = session.viewer.form(session.document).fields()
        fun box(name: String): FormFillItem {
            val field = fields.first { it.name == name }
            return model.items(page).value.first { it.fieldRef == field.fieldRef }
        }
        val name = box("billing.name")
        val notes = box("notes")
        expectObserved({ reader.renderRevision(page) > 0 }, true) { model.commitText("ACME", name) }
        // No view draws here: the test presents the images.
        val first = reader.renderRevision(page)
        expectObserved({ reader.renderRevision(page) > first }, true) { model.commitText("Later", notes) }
        reader.pagePresented(page, first)
        model.pageRendered(page)
        assertNull(model.committedText(name))
        assertEquals("Later", model.committedText(notes))
        reader.pagePresented(page, reader.renderRevision(page))
        model.pageRendered(page)
        assertNull(model.committedText(notes))
        running.cancel()
        reading.close()
    }

    @Test
    fun pageRenderedClearsCommittedText() = mainTest {
        val opened = opened()
        opened.model.load(opened.page0)
        val name = item("billing.name", opened)
        opened.model.setDraft("ACME", name)
        opened.model.commitText("ACME", name)
        assertNull(opened.model.draft(name))
        assertEquals("ACME", opened.model.committedText(name))
        assertEquals(mapOf(FormWidgetKey(name) to "ACME"), opened.model.committedTexts.value)
        opened.model.pageRendered(opened.page0)
        assertNull(opened.model.committedText(name))
        opened.viewer.destroy()
    }

    /** The mode keeps new input out, not a draft typed before it changed. */
    @Test
    fun unloadCommitsPendingDraftOutsideFill() = mainTest {
        val opened = opened()
        opened.model.load(opened.page0)
        val name = item("billing.name", opened)
        opened.model.setDraft("Drafted", name)
        opened.viewer.interaction(opened.document).activateTool(ToolId.ZOOM)
        val observing = observing(opened)
        assertEquals(FormLayerMode.SHOW, opened.model.mode.value)
        opened.model.unload(opened.page0)
        opened.model.commitDrafts()
        assertEquals(FormValueInputValue("Drafted"), opened.form.value(name.fieldRef))
        observing.cancel()
        opened.viewer.destroy()
    }

    /**
     * An editor that closes because a tool was picked mid-edit: the zoom
     * tool turns the layer to `SHOW`, and the text typed before still lands.
     * New text does not.
     */
    @Test
    fun commitDraftWritesTheDraftOutsideFill() = mainTest {
        val opened = opened()
        opened.model.load(opened.page0)
        val name = item("billing.name", opened)
        opened.model.setDraft("Drafted", name)
        opened.viewer.interaction(opened.document).activateTool(ToolId.ZOOM)
        val observing = observing(opened)
        assertEquals(FormLayerMode.SHOW, opened.model.mode.value)
        opened.model.commitDraft(name)
        assertEquals(FormValueInputValue("Drafted"), opened.form.value(name.fieldRef))
        assertNull(opened.model.draft(name))
        opened.model.commitText("Typed after", item("billing.name", opened))
        assertEquals(FormValueInputValue("Drafted"), opened.form.value(name.fieldRef))
        observing.cancel()
        opened.viewer.destroy()
    }

    @Test
    fun commitDraftsWritesEveryDraftBeforeItReturns() = mainTest {
        val opened = opened()
        opened.model.load(opened.page0)
        val name = item("billing.name", opened)
        val notes = item("notes", opened)
        opened.model.setDraft("Drafted", name)
        opened.model.setDraft("Noted", notes)
        opened.viewer.interaction(opened.document).activateTool(ToolId.ZOOM)
        val observing = observing(opened)
        opened.model.commitDrafts()
        assertEquals(FormValueInputValue("Drafted"), opened.form.value(name.fieldRef))
        assertEquals(FormValueInputValue("Noted"), opened.form.value(notes.fieldRef))
        assertNull(opened.model.draft(name))
        assertNull(opened.model.error.value)
        observing.cancel()
        opened.viewer.destroy()
    }

    /** An unload commits in a coroutine of its own; [FormLayerModel.commitDrafts] returns after that write too. */
    @Test
    fun commitDraftsWaitsForAnUnloadsCommit() = mainTest {
        val opened = opened()
        opened.model.load(opened.page0)
        val name = item("billing.name", opened)
        opened.model.setDraft("Drafted", name)
        opened.model.unload(opened.page0)
        opened.model.commitDrafts()
        assertEquals(FormValueInputValue("Drafted"), opened.form.value(name.fieldRef))
        opened.viewer.destroy()
    }

    /**
     * Text still in an open editor is the model's draft, which the signature
     * plugin cannot see. [FormLayerModel.sign] commits it first, so the field
     * holds the typed text when the signature seals the revision.
     */
    @Test
    fun signSealsTheTextStillBeingTyped() = mainTest {
        val viewer = started(
            ViewerConfig(interaction = true, annotation = "", form = FormConfig(), signature = SignatureConfig()),
        )
        val document = viewer.open(Fixture.bytes("unsigned_sigfield"))
        val form = viewer.form(document)
        form.refresh()
        val signatures = viewer.signatures(document)
        signatures.refresh()
        val page0 = viewer.pages(document).first().page
        val email = form.create(
            FormCreateFieldInput(
                family = FormFieldFamily.TEXT,
                name = "email",
                page = page0,
                bounds = Rect(x = 40.0, y = 60.0, width = 160.0, height = 24.0),
            ),
        )
        val field = signatures.unsignedFields().first().field
        val model = FormLayerModel(form, signatures, this)
        model.load(page0)
        val box = model.items(page0).value.first { it.fieldRef == email.fieldRef }
        model.setDraft("dana@example.com", box)
        val input = SignatureSignInput(field = field, mark = SignatureMarkSource(Fixture.bytes("signature_artwork")))
        val done = model.sign(input, PemSigner())
        assertEquals(SignatureCompletionStatus.COMPLETED, done.status)
        assertTrue(done.signature.signed)
        assertEquals(FormValueInputValue("dana@example.com"), form.value(email.fieldRef))
        assertNull(model.draft(box))
        assertNull(model.error.value)
        viewer.destroy()
    }

    /** [FormLayerModel.finish] commits the typed text first too, then seals. */
    @Test
    fun finishSealsTheTextStillBeingTyped() = mainTest {
        val signing = signing()
        signing.model.setDraft("dana@example.com", signing.box)
        val done = signing.model.finish(SignatureFinishOptions(field = signing.field), PemSigner())
        assertTrue(done is SignatureFinishResultSigned)
        assertEquals(signing.field, (done as SignatureFinishResultSigned).field)
        assertTrue(done.result.signature.signed)
        assertEquals(FormValueInputValue("dana@example.com"), signing.form.value(signing.box.fieldRef))
        assertNull(signing.model.draft(signing.box))
        assertNull(signing.model.error.value)
        signing.viewer.destroy()
    }

    private class Signing(
        val viewer: PdfViewer,
        val form: FormCapability,
        val signatures: SignatureCapability,
        val model: FormLayerModel,
        val page0: PageRef,
        /** The `email` text field's box, which the tests type into. */
        val box: FormFillItem,
        /** The signature field, its mark drawn. */
        val field: FormFieldRef,
    )

    /**
     * `unsigned_sigfield.pdf` with an `email` text field made on page 0, a
     * mark drawn in the signature field, and a model with both plugins over
     * it. With [dateOnly] the form runs its checks and the field takes only
     * a date, so other text is refused.
     */
    private suspend fun CoroutineScope.signing(dateOnly: Boolean = false): Signing {
        val validation = if (dateOnly) FormValidation.SCRIPTS else FormValidation.NONE
        val viewer = started(
            ViewerConfig(interaction = true, annotation = "", form = FormConfig(validation = validation), signature = SignatureConfig()),
        )
        val document = viewer.open(Fixture.bytes("unsigned_sigfield"))
        val form = viewer.form(document)
        form.refresh()
        val signatures = viewer.signatures(document)
        signatures.refresh()
        val page0 = viewer.pages(document).first().page
        val email = form.create(
            FormCreateFieldInput(
                family = FormFieldFamily.TEXT,
                name = "email",
                page = page0,
                bounds = Rect(x = 40.0, y = 60.0, width = 160.0, height = 24.0),
            ),
        )
        if (dateOnly) form.update(email.fieldRef, FormFieldPatch(format = FormFieldFormatDate("yyyy-mm-dd")))
        val field = signatures.unsignedFields().first().field
        signatures.fill(field, SignatureMarkSource(Fixture.bytes("signature_artwork")))
        val model = FormLayerModel(form, signatures, this)
        model.load(page0)
        val box = model.items(page0).value.first { it.fieldRef == email.fieldRef }
        return Signing(viewer, form, signatures, model, page0, box, field)
    }

    @Test
    fun pressingASignatureBoxMakesItTheTarget() = mainTest {
        val signing = signing()
        val box = signing.model.items(signing.page0).value.first { it.fieldRef == signing.field }
        assertFalse(box.disabled)
        assertNull(signing.signatures.target())
        signing.model.press(box)
        assertEquals(signing.field, signing.signatures.target())
        assertNull(signing.model.error.value)
        signing.viewer.destroy()
    }

    /** `pressingASignatureBoxMakesItTheTarget` is the same press on the same box, enabled. */
    @Test
    fun aDisabledSignatureBoxIsNoTarget() = mainTest {
        val signing = signing()
        val box = signing.model.items(signing.page0).value.first { it.fieldRef == signing.field }.copy(disabled = true)
        signing.model.press(box)
        assertNull(signing.signatures.target())
        assertNull(signing.model.error.value)
        signing.viewer.destroy()
    }

    /** Signs through the model: [FormLayerModel.finish] when [finishing], else [FormLayerModel.sign]. */
    private suspend fun Signing.signThroughTheModel(finishing: Boolean) {
        if (finishing) {
            model.finish(SignatureFinishOptions(field = field), PemSigner())
        } else {
            model.sign(SignatureSignInput(field = field, mark = SignatureMarkSource(Fixture.bytes("signature_artwork"))), PemSigner())
        }
    }

    /** What [block] throws, failing the test when it returns. */
    private suspend fun thrown(block: suspend () -> Unit): PdfException {
        try {
            block()
        } catch (e: PdfException) {
            return e
        }
        throw AssertionError("expected a PdfException")
    }

    /**
     * Text the form refuses is not sealed and the old value is not either:
     * `sign` and `finish` throw `invalid-input` before signing, as the
     * plugin's `sign` does for its own drafts.
     */
    @Test
    fun aRefusedDraftSignsNothing() = mainTest {
        for (finishing in listOf(false, true)) {
            val signing = signing(dateOnly = true)
            signing.model.setDraft("not a date", signing.box)
            val error = thrown { signing.signThroughTheModel(finishing) }
            assertEquals(PdfException.Code.INVALID_INPUT, error.code)
            assertTrue(error.message.orEmpty(), error.message.orEmpty().contains("'email'"))
            assertEquals(FormSetValueStatus.REJECTED, signing.model.lastRejection.value?.status)
            assertTrue(signing.signatures.signatures().none { it.signed })
            assertTrue(signing.signatures.canFinish())
            signing.viewer.destroy()
        }
    }

    /**
     * A draft whose write fails stays a draft, and `sign` and `finish` throw
     * the write's error before signing. The field is deleted behind the
     * model's back, so its box is still loaded and the write finds no field.
     */
    @Test
    fun aFailedDraftWriteSignsNothing() = mainTest {
        for (finishing in listOf(false, true)) {
            val signing = signing()
            signing.form.delete(signing.box.fieldRef)
            signing.model.setDraft("dana@example.com", signing.box)
            val error = thrown { signing.signThroughTheModel(finishing) }
            assertSame(error, signing.model.error.value)
            assertEquals("dana@example.com", signing.model.draft(signing.box))
            assertTrue(signing.signatures.signatures().none { it.signed })
            assertTrue(signing.signatures.canFinish())
            signing.viewer.destroy()
        }
    }

    /**
     * The disabled box takes no correction, so its refused text doesn't come
     * back to stop the next `sign` as well.
     */
    @Test
    fun aRefusedDraftInADisabledBoxStopsOneSigning() = mainTest {
        val signing = signing(dateOnly = true)
        val model = signing.model
        model.commitText("not a date", signing.box)
        assertEquals("not a date", model.draft(signing.box))
        signing.form.update(signing.box.fieldRef, FormFieldPatch(readOnly = true))
        model.load(signing.page0)
        val error = thrown { signing.signThroughTheModel(finishing = false) }
        assertEquals(PdfException.Code.INVALID_INPUT, error.code)
        assertTrue(error.message.orEmpty(), error.message.orEmpty().contains("'email'"))
        val draft = model.draft(signing.box)
        val rejection = model.lastRejection.value
        signing.signThroughTheModel(finishing = false)
        assertNull(draft)
        assertEquals(FormSetValueStatus.REJECTED, rejection?.status)
        assertTrue(signing.signatures.signatures().any { it.signed })
        signing.viewer.destroy()
    }

    /**
     * The field is deleted behind the model's back after its disabled box was
     * read, so the write finds no field and only `error` tells.
     */
    @Test
    fun aFailedDraftInADisabledBoxDoesNotComeBack() = mainTest {
        val opened = opened()
        opened.model.load(opened.page0)
        val name = item("billing.name", opened)
        opened.model.setDraft("ACME", name)
        opened.form.update(name.fieldRef, FormFieldPatch(readOnly = true))
        opened.model.load(opened.page0)
        assertTrue(item("billing.name", opened).disabled)
        opened.form.delete(name.fieldRef)
        opened.model.commitDrafts()
        assertEquals(PdfException.Code.NOT_FOUND, opened.model.error.value?.code)
        assertNull(opened.model.draft(name))
        opened.viewer.destroy()
    }

    /** Signs with the test-only key the facade's signature tests use, on a thread of its own. */
    private class PemSigner : SignatureSigner {
        private val key = KeyFactory.getInstance("RSA").generatePrivate(PKCS8EncodedKeySpec(pem("TEST-ONLY-private-key")))

        override fun certificateChain(): List<ByteArray> = listOf(pem("TEST-ONLY-signer"))

        override fun algorithm(): SignatureKeyAlgorithm = SignatureKeyAlgorithm.RSA_PKCS1

        override fun digest(): SignatureDigest = SignatureDigest.SHA256

        override fun sign(message: ByteArray, completion: SignatureSignCompletion) {
            Thread {
                val signed = Signature.getInstance("SHA256withRSA").apply {
                    initSign(key)
                    update(message)
                }.sign()
                completion.finish(signed)
            }.start()
        }

        private fun pem(name: String): ByteArray = Base64.getMimeDecoder()
            .decode(Fixture.file(name, "pem").readText().lines().filter { !it.startsWith("-----") }.joinToString(""))
    }

    /**
     * No invalidation follows a write that changes nothing, so the page is
     * not drawn again and a held text would hide the box's tint for good.
     */
    @Test
    fun anUnchangedCommitHoldsNoText() = mainTest {
        val opened = opened()
        opened.model.load(opened.page0)
        val name = item("billing.name", opened)
        assertEquals(FormValueInputValue("Ada Lovelace"), opened.form.value(name.fieldRef))
        opened.model.commitText("Ada Lovelace", name)
        assertNull(opened.model.committedText(name))
        assertNull(opened.model.error.value)
        opened.viewer.destroy()
    }

    @Test
    fun aFailedCommitPublishesTheErrorAndKeepsTheDraft() = mainTest {
        val opened = opened()
        opened.model.load(opened.page0)
        val name = item("billing.name", opened)
        opened.model.setDraft("ACME", name)
        opened.viewer.destroy()
        opened.model.commitText("ACME", name)
        assertEquals(PdfException.Code.INSTANCE_CLOSED, opened.model.error.value?.code)
        assertEquals("ACME", opened.model.draft(name))
        assertNull(opened.model.committedText(name))
    }

    /**
     * Keeps the form's kernel thread inside a call until [release], so a call
     * made in the meantime waits behind it.
     */
    private class KernelHold : FormFocusTarget {
        val reached = CompletableDeferred<Unit>()
        private val gate = CountDownLatch(1)

        override fun takesCursor(): Boolean = true

        override fun focus(select: Boolean): Boolean {
            reached.complete(Unit)
            gate.await()
            return false
        }

        fun release() = gate.countDown()
    }

    /**
     * Runs [body] with the kernel thread held: `quantity`'s box gets a target
     * that doesn't answer until the hold is released, at the latest when
     * [body] ends.
     */
    private suspend fun CoroutineScope.holdingKernel(opened: Opened, body: suspend (KernelHold) -> Unit) {
        val quantity = item("quantity", opened)
        val hold = KernelHold()
        opened.form.attachFocusTarget(quantity.annotationRef!!, hold)
        val moving = launch { opened.form.focus(quantity.fieldRef) }
        hold.reached.await()
        try {
            body(hold)
        } finally {
            hold.release()
        }
        moving.join()
    }

    /**
     * The write still waits for the kernel when its caller goes away, so it
     * never lands: the text is the draft again, as after a failed write.
     */
    @Test
    fun aCancelledCommitTextLeavesNoError() = mainTest {
        val opened = opened()
        opened.model.load(opened.page0)
        val name = item("billing.name", opened)
        holdingKernel(opened) { hold ->
            // Undispatched, so it waits for its write once `launch` returns.
            val commit = launch(start = CoroutineStart.UNDISPATCHED) { opened.model.commitText("ACME", name) }
            assertEquals("ACME", opened.model.committedText(name))
            commit.cancel()
            hold.release()
            commit.join()
        }
        assertNull(opened.model.error.value)
        assertEquals("ACME", opened.model.draft(name))
        assertNull(opened.model.committedText(name))
        assertEquals(FormValueInputValue("Ada Lovelace"), opened.form.value(name.fieldRef))
        opened.viewer.destroy()
    }

    /**
     * The form took the text before the caller went away, so it is no draft
     * again, and stays held until the page is drawn.
     */
    @Test
    fun aCommitTextCancelledDuringTheReReadKeepsTheTextHeld() = mainTest {
        val opened = opened()
        val model = opened.model
        model.load(opened.page0)
        val name = item("billing.name", opened)
        var commit: Job? = null
        model.widgetsRead = {
            model.widgetsRead = null
            commit!!.cancel()
            yield()
        }
        commit = launch { model.commitText("ACME", name) }
        commit.join()
        assertTrue(commit.isCancelled)
        assertEquals(FormValueInputValue("ACME"), opened.form.value(name.fieldRef))
        assertNull(model.draft(name))
        assertEquals("ACME", model.committedText(name))
        assertNull(model.error.value)
        opened.viewer.destroy()
    }

    /**
     * The field is deleted behind the model's back, so the unload's write
     * finds no field. Its page is gone by then: the text has no box to go
     * back to, and only `error` tells.
     */
    @Test
    fun aFailedCommitAfterUnloadDoesNotComeBack() = mainTest {
        val opened = opened()
        opened.model.load(opened.page0)
        val name = item("billing.name", opened)
        opened.form.delete(name.fieldRef)
        opened.model.setDraft("ACME", name)
        opened.model.unload(opened.page0)
        opened.model.commitDrafts()
        assertNull(opened.model.draft(name))
        assertEquals(PdfException.Code.NOT_FOUND, opened.model.error.value?.code)
        opened.viewer.destroy()
    }

    /**
     * Deletes [box]'s field behind the model's back and commits text to it,
     * so the write finds no field and `error` is `NOT_FOUND`.
     */
    private suspend fun failAWrite(box: FormFillItem, model: FormLayerModel, form: FormCapability) {
        form.delete(box.fieldRef)
        model.commitText("ACME", box)
        assertEquals(PdfException.Code.NOT_FOUND, model.error.value?.code)
    }

    @Test
    fun aRefusedWriteLeavesTheError() = mainTest {
        val opened = opened(validation = FormValidation.SCRIPTS)
        val name = dateOnlyName(opened)
        failAWrite(item("notes", opened), opened.model, opened.form)
        opened.model.commitText("not a date", name)
        assertEquals(FormSetValueStatus.REJECTED, opened.model.lastRejection.value?.status)
        assertEquals(PdfException.Code.NOT_FOUND, opened.model.error.value?.code)
        opened.viewer.destroy()
    }

    /** The actions plugin runs the reset button's action. */
    @Test
    fun anActionThatRunsClearsTheError() = mainTest {
        val reset = resetBox()
        val other = reset.box.copy(fieldRef = reset.form.fields().first { it.name == "tip" }.fieldRef)
        failAWrite(other, reset.model, reset.form)
        reset.model.press(reset.box)
        assertEquals(FormValueInputValue("default-b"), reset.form.value(reset.beta))
        assertNull(reset.model.error.value)
        reset.viewer.destroy()
    }

    /** A tap on the next text box must not hide the last one's failed commit. */
    @Test
    fun pressingABoxWithNoActionLeavesTheError() = mainTest {
        val opened = opened()
        opened.model.load(opened.page0)
        val name = item("billing.name", opened)
        failAWrite(item("notes", opened), opened.model, opened.form)
        opened.model.press(name)
        assertEquals(PdfException.Code.NOT_FOUND, opened.model.error.value?.code)
        opened.viewer.destroy()
    }

    @Test
    fun aTargetThatIsSetClearsTheError() = mainTest {
        val signing = signing()
        val box = signing.model.items(signing.page0).value.first { it.fieldRef == signing.field }
        failAWrite(signing.box, signing.model, signing.form)
        signing.model.press(box)
        assertEquals(signing.field, signing.signatures.target())
        assertNull(signing.model.error.value)
        signing.viewer.destroy()
    }

    /** With no signature plugin no target is set, so nothing clears the error. */
    @Test
    fun aSignatureBoxWithNoPluginLeavesTheError() = mainTest {
        val opened = opened()
        opened.model.load(opened.page0)
        val box = item("signature", opened)
        failAWrite(item("notes", opened), opened.model, opened.form)
        opened.model.press(box)
        assertEquals(PdfException.Code.NOT_FOUND, opened.model.error.value?.code)
        opened.viewer.destroy()
    }

    private class ResetBox(
        val viewer: PdfViewer,
        val form: FormCapability,
        val model: FormLayerModel,
        val box: FormFillItem,
        val beta: FormFieldRef,
    )

    /**
     * `action_buttons_form.pdf`'s `btn-reset` box, which resets every field
     * but `alpha` and `log` (its `/Flags 1` excludes the fields it names),
     * and the `beta` field the reset puts back to `default-b`.
     */
    private suspend fun CoroutineScope.resetBox(): ResetBox {
        val viewer = started(
            ViewerConfig(
                interaction = true,
                annotation = "",
                form = FormConfig(validation = FormValidation.NONE),
                actions = ActionsConfig.forCurrentTimeZone(openSequence = OpenSequence.OFF),
            ),
        )
        val document = viewer.open(Fixture.bytes("action_buttons_form"))
        val form = viewer.form(document)
        form.refresh()
        val page0 = viewer.pages(document).first().page
        val model = FormLayerModel(form, null, this)
        model.load(page0)
        val fields = form.fields().associate { it.name to it.fieldRef }
        val beta = fields.getValue("beta")
        val reset = fields.getValue("btn-reset")
        val box = model.items(page0).value.first { it.fieldRef == reset }
        assertEquals(FormValueInputValue("filled-b"), form.value(beta))
        return ResetBox(viewer, form, model, box, beta)
    }

    /**
     * Given a checkbox's control, the reset button's press writes a checkbox
     * value the button can't take, and its action must still run.
     */
    @Test
    fun aTogglesActionRunsAfterAFailedWrite() = mainTest {
        val reset = resetBox()
        val box = reset.box.copy(control = FormFillControlToggle(radio = false, checked = false, exportValue = "Yes", inGroup = null))
        reset.model.press(box)
        assertEquals(PdfException.Code.INVALID_INPUT, reset.model.error.value?.code)
        assertEquals(FormValueInputValue("default-b"), reset.form.value(reset.beta))
        reset.viewer.destroy()
    }

    /**
     * The failed write's error replaces an older one, and the action that
     * runs after it in the same press doesn't clear it.
     */
    @Test
    fun aToggleWhoseWriteFailsKeepsTheErrorWhenItsActionRuns() = mainTest {
        val reset = resetBox()
        val box = reset.box.copy(control = FormFillControlToggle(radio = false, checked = false, exportValue = "Yes", inGroup = null))
        val other = box.copy(fieldRef = reset.form.fields().first { it.name == "tip" }.fieldRef)
        failAWrite(other, reset.model, reset.form)
        reset.model.press(box)
        assertEquals(FormValueInputValue("default-b"), reset.form.value(reset.beta))
        assertEquals(PdfException.Code.INVALID_INPUT, reset.model.error.value?.code)
        reset.viewer.destroy()
    }

    /**
     * A press on a text field's box runs the widget's action, as a click on
     * the web's box does, and writes no value, disabled or not.
     */
    @Test
    fun pressingATextBoxRunsItsActionAndWritesNothing() = mainTest {
        for (disabled in listOf(false, true)) {
            val reset = resetBox()
            val box = reset.box.copy(
                control = FormFillControlText(value = "", multiline = false, password = false, maxLength = null, comb = false),
                disabled = disabled,
            )
            reset.model.press(box)
            assertEquals("disabled=$disabled", FormValueInputValue("default-b"), reset.form.value(reset.beta))
            // A value written to the push button would fail and land here.
            assertNull("disabled=$disabled", reset.model.error.value)
            assertNull("disabled=$disabled", reset.model.lastRejection.value)
            reset.viewer.destroy()
        }
    }

    /** A press on a disabled toggle or button runs the widget's action and writes no value. */
    @Test
    fun pressingADisabledToggleOrButtonRunsItsActionAndWritesNothing() = mainTest {
        val toggle = FormFillControlToggle(radio = false, checked = false, exportValue = "Yes", inGroup = null)
        for (asToggle in listOf(true, false)) {
            val reset = resetBox()
            val control = if (asToggle) toggle else reset.box.control
            assertEquals("asToggle=$asToggle", !asToggle, control is FormFillControlButton)
            reset.model.press(reset.box.copy(control = control, disabled = true))
            assertEquals("asToggle=$asToggle", FormValueInputValue("default-b"), reset.form.value(reset.beta))
            // A value written to the push button would fail and land here.
            assertNull("asToggle=$asToggle", reset.model.error.value)
            assertNull("asToggle=$asToggle", reset.model.lastRejection.value)
            reset.viewer.destroy()
        }
    }

    /** A press on a choice field's box runs the widget's action too. */
    @Test
    fun pressingAChoiceBoxRunsItsAction() = mainTest {
        val reset = resetBox()
        val box = reset.box.copy(
            control = FormFillControlChoice(list = false, edit = false, multi = false, options = emptyList(), selected = emptyList()),
        )
        reset.model.press(box)
        assertEquals(FormValueInputValue("default-b"), reset.form.value(reset.beta))
        assertNull(reset.model.error.value)
        reset.viewer.destroy()
    }

    /**
     * A reload reads the loaded pages one by one; a page unloaded while an
     * earlier one is read stays out.
     */
    @Test
    fun anUnloadDuringAReloadKeepsThePageOut() = mainTest {
        val viewer = started(ViewerConfig(interaction = true, form = FormConfig(validation = FormValidation.NONE)))
        val document = viewer.open(Fixture.bytes("report"))
        val form = viewer.form(document)
        form.refresh()
        val pages = viewer.pages(document).take(2).map { it.page }
        pages.forEachIndexed { index, page ->
            form.create(
                FormCreateFieldInput(
                    family = FormFieldFamily.TEXT,
                    name = "field$index",
                    page = page,
                    bounds = Rect(x = 40.0, y = 40.0, width = 90.0, height = 30.0),
                ),
            )
        }
        val model = FormLayerModel(form, null, this)
        for (page in pages) model.load(page)
        assertTrue(pages.all { model.items(it).value.isNotEmpty() })
        var unloaded: PageRef? = null
        model.widgetsRead = { read ->
            val other = pages.firstOrNull { it != read }
            if (unloaded == null && other != null) {
                unloaded = other
                model.unload(other)
            }
        }
        val item = model.items(pages[0]).value.first()
        model.commitText("Typed", item)
        val gone = unloaded
        assertNotNull(gone)
        assertEquals(emptyList<FormFillItem>(), model.items(gone!!).value)
        viewer.destroy()
    }

    /**
     * Load, unload, load again while the first read is still out: the first
     * read is older, so it must not land over the second.
     */
    @Test
    fun aReadOlderThanAnUnloadAndReloadIsDropped() = mainTest {
        val opened = opened()
        val field = opened.form.fields().first { it.name == "billing.name" }
        var reentered = false
        opened.model.widgetsRead = { page ->
            if (!reentered) {
                reentered = true
                opened.model.unload(page)
                opened.form.setValue(FormValueInputValue("Newer"), field.fieldRef)
                opened.model.load(page)
            }
        }
        opened.model.load(opened.page0)
        val control = item("billing.name", opened).control
        assertTrue("not a text control: $control", control is FormFillControlText)
        assertEquals("Newer", (control as FormFillControlText).value)
        opened.viewer.destroy()
    }


    /**
     * The field after [name] in [fields], the document's order, that takes
     * the cursor: a text, choice or toggle the user may fill in.
     */
    private fun fillableAfter(name: String, fields: List<FormField>): FormField? {
        val at = fields.indexOfFirst { it.name == name }
        if (at < 0) return null
        val families = setOf(
            FormFieldFamily.TEXT, FormFieldFamily.CHECKBOX, FormFieldFamily.RADIO, FormFieldFamily.COMBOBOX,
            FormFieldFamily.LISTBOX,
        )
        return fields.drop(at + 1).firstOrNull { it.family in families && !it.readOnly }
    }

    /** The item of the widget the cursor is in, on page 0. */
    private fun focusedItem(opened: Opened): FormFillItem? {
        val widget = opened.model.focusedWidget.value ?: return null
        return opened.model.items(opened.page0).value.firstOrNull { it.annotationRef == widget }
    }

    /**
     * Puts the cursor in "Your full name" as a tap does: the form moves it
     * there, and the control tells the form it took it.
     */
    private suspend fun focusName(opened: Opened): FormFillItem {
        val name = item("billing.name", opened)
        expectObserved(opened.model.focusedWidget, name.annotationRef) {
            assertTrue(opened.model.focus(name))
        }
        opened.model.controlFocused(name)
        return name
    }

    @Test
    fun focusPublishesTheFocusedWidget() = mainTest {
        val opened = opened()
        opened.model.load(opened.page0)
        val name = item("billing.name", opened)
        assertNull(opened.model.focusedWidget.value)
        expectObserved(opened.model.focusedWidget, name.annotationRef) {
            assertTrue(opened.model.focus(name))
        }
        opened.viewer.destroy()
    }

    @Test
    fun focusOutsideFillTakesNothing() = mainTest {
        val opened = opened()
        opened.viewer.interaction(opened.document).activateTool(ToolId.ZOOM)
        val observing = observing(opened)
        assertEquals(FormLayerMode.SHOW, opened.model.mode.value)
        opened.model.load(opened.page0)
        val name = item("billing.name", opened)
        assertFalse(opened.model.focus(name))
        assertFalse(opened.model.focusNext(backward = false))
        // The lent target declines too, when the app moves the cursor itself.
        assertTrue(name.annotationRef in opened.model.focusTargets)
        assertFalse(opened.form.focus(name.fieldRef))
        assertNull(opened.model.focusedWidget.value)
        observing.cancel()
        opened.viewer.destroy()
    }

    /**
     * With a stage, the form takes a move to a box with no target lent and
     * waits for the box to come in. Outside fill the model asks for no move,
     * so none waits.
     */
    @Test
    fun focusOutsideFillLeavesNoMoveWaiting() = mainTest {
        val opened = opened(stage = StageConfig())
        opened.viewer.interaction(opened.document).activateTool(ToolId.ZOOM)
        val observing = observing(opened)
        assertEquals(FormLayerMode.SHOW, opened.model.mode.value)
        opened.model.load(opened.page0)
        val name = item("billing.name", opened)
        opened.model.unload(opened.page0)
        assertFalse(opened.model.focus(name))
        assertFalse(opened.model.focusNext(backward = false))
        observing.cancel()
        opened.viewer.destroy()
    }

    @Test
    fun aFailedFocusPublishesTheError() = mainTest {
        val opened = opened()
        opened.model.load(opened.page0)
        val name = item("billing.name", opened)
        opened.viewer.destroy()
        assertFalse(opened.model.focus(name))
        assertEquals(PdfException.Code.INSTANCE_CLOSED, opened.model.error.value?.code)
    }

    /** The form had the move already, so the cursor still goes into the box. */
    @Test
    fun aCancelledFocusLeavesNoError() = mainTest {
        val opened = opened()
        opened.model.load(opened.page0)
        val name = item("billing.name", opened)
        var returned = false
        holdingKernel(opened) { hold ->
            // Undispatched, so it waits for the form once `launch` returns.
            val focus = launch(start = CoroutineStart.UNDISPATCHED) {
                opened.model.focus(name)
                returned = true
            }
            focus.cancel()
            expectObserved(opened.model.focusedWidget, name.annotationRef) { hold.release() }
            focus.join()
        }
        assertFalse(returned)
        assertNull(opened.model.error.value)
        opened.viewer.destroy()
    }

    @Test
    fun aFailedFocusNextPublishesTheError() = mainTest {
        val opened = opened()
        opened.model.load(opened.page0)
        opened.viewer.destroy()
        assertFalse(opened.model.focusNext(backward = false))
        assertEquals(PdfException.Code.INSTANCE_CLOSED, opened.model.error.value?.code)
    }

    /** Moving on to the next box must not hide the last one's failed commit. */
    @Test
    fun aFocusMoveThatWorksLeavesTheError() = mainTest {
        val opened = opened()
        opened.model.load(opened.page0)
        failAWrite(item("notes", opened), opened.model, opened.form)
        focusName(opened)
        assertEquals(PdfException.Code.NOT_FOUND, opened.model.error.value?.code)
        assertTrue(opened.model.focusNext(backward = false))
        assertEquals(PdfException.Code.NOT_FOUND, opened.model.error.value?.code)
        opened.viewer.destroy()
    }

    @Test
    fun focusNextMovesToTheNextFillableField() = mainTest {
        val opened = opened()
        opened.model.load(opened.page0)
        val next = requireNotNull(fillableAfter("billing.name", opened.form.fields()))
        focusName(opened)
        expectObserved({ focusedItem(opened)?.fieldRef }, next.fieldRef) {
            assertTrue(opened.model.focusNext(backward = false))
        }
        opened.viewer.destroy()
    }

    @Test
    fun aDisabledFieldRegistersNoTarget() = mainTest {
        val opened = opened()
        val skipped = requireNotNull(fillableAfter("billing.name", opened.form.fields()))
        opened.form.update(skipped.fieldRef, FormFieldPatch(readOnly = true))
        // Only a text box takes the cursor here.
        val next = requireNotNull(textFieldAfter("billing.name", opened.form.fields()))
        assertNotEquals(skipped.fieldRef, next.fieldRef)
        opened.model.load(opened.page0)
        val items = opened.model.items(opened.page0).value
        val disabled = items.filter { it.fieldRef == skipped.fieldRef }
        assertTrue(disabled.isNotEmpty() && disabled.all { it.disabled })
        val targets = opened.model.focusTargets
        assertTrue(disabled.none { it.annotationRef in targets })
        focusName(opened)
        expectObserved({ focusedItem(opened)?.fieldRef }, next.fieldRef) {
            assertTrue(opened.model.focusNext(backward = false))
        }
        opened.viewer.destroy()
    }

    @Test
    fun unloadDropsTheTargets() = mainTest {
        val opened = opened()
        opened.model.load(opened.page0)
        assertTrue(opened.model.focusTargets.isNotEmpty())
        val name = focusName(opened)
        opened.model.unload(opened.page0)
        assertEquals(emptySet<Any>(), opened.model.focusTargets)
        // With no stage to bring a page in, a box with no control lent is
        // out of the cursor's reach.
        assertFalse(opened.model.focusNext(backward = false))
        assertFalse(opened.form.focus(name.fieldRef))
        assertNull(opened.model.focusedWidget.value)
        opened.viewer.destroy()
    }

    @Test
    fun stoppingReleasesEveryTarget() = mainTest {
        val opened = opened()
        val observing = observing(opened)
        opened.model.load(opened.page0)
        assertTrue(opened.model.focusTargets.isNotEmpty())
        observing.cancelAndJoin()
        assertEquals(emptySet<Any>(), opened.model.focusTargets)
        opened.viewer.destroy()
    }

    /**
     * The form's event for the change makes the started model read the page
     * again, which finds the box disabled.
     */
    @Test
    fun aReadOnlyReloadDropsTheTarget() = mainTest {
        val opened = opened()
        val observing = observing(opened)
        opened.model.load(opened.page0)
        val notes = item("notes", opened)
        val widget = notes.annotationRef!!
        val lent = opened.model.focusTargets
        assertTrue(widget in lent)
        expectObserved({ widget in opened.model.focusTargets }, false) {
            opened.form.update(notes.fieldRef, FormFieldPatch(readOnly = true))
        }
        assertEquals(lent - widget, opened.model.focusTargets)
        assertTrue(item("notes", opened).disabled)
        observing.cancel()
        opened.viewer.destroy()
    }

    /** The scope is gone before the job runs, and it still takes the targets back. */
    @Test
    fun aStartInACancelledScopeReleasesEveryTarget() = mainTest {
        val opened = opened()
        val scope = CoroutineScope(Job() + Dispatchers.Main.immediate)
        val model = FormLayerModel(opened.form, null, scope)
        model.load(opened.page0)
        assertTrue(model.focusTargets.isNotEmpty())
        scope.cancel()
        val observing = model.start()
        withTimeout(5_000) { observing.join() }
        assertEquals(emptySet<Any>(), model.focusTargets)
        opened.viewer.destroy()
    }

    @Test
    fun aThirdStartTakesOverFromBoth() = mainTest {
        val opened = opened()
        val first = observing(opened)
        opened.model.load(opened.page0)
        val lent = opened.model.focusTargets
        assertTrue(lent.isNotEmpty())
        val second = opened.model.start()
        val third = opened.model.start()
        withTimeout(5_000) {
            first.join()
            second.join()
        }
        assertTrue(first.isCancelled && second.isCancelled)
        assertEquals(lent, opened.model.focusTargets)
        // The third one is the one that follows the form now.
        expectObserved({ opened.model.settings.value.tint }, 0.25) {
            opened.form.updateSettings(FormSettingsPatch(fields = FormFieldSettingsPatch(tint = 0.25)))
        }
        third.cancelAndJoin()
        assertEquals(emptySet<Any>(), opened.model.focusTargets)
        opened.viewer.destroy()
    }

    @Test
    fun aSecondStartStopsTheFirst() = mainTest {
        val opened = opened()
        val first = observing(opened)
        opened.model.load(opened.page0)
        val lent = opened.model.focusTargets
        assertTrue(lent.isNotEmpty())
        val second = opened.model.start()
        withTimeout(5_000) { first.join() }
        assertTrue(first.isCancelled)
        // The first one's end takes back nothing the second one keeps.
        assertEquals(lent, opened.model.focusTargets)
        second.cancelAndJoin()
        assertEquals(emptySet<Any>(), opened.model.focusTargets)
        opened.viewer.destroy()
    }

    /** The second job is cancelled before it observes anything, and still takes the targets back. */
    @Test
    fun aSecondStartCancelledAtOnceTakesTheTargetsBack() = mainTest {
        val opened = opened()
        val first = observing(opened)
        opened.model.load(opened.page0)
        assertTrue(opened.model.focusTargets.isNotEmpty())
        val second = opened.model.start()
        second.cancel()
        withTimeout(5_000) {
            first.join()
            second.join()
        }
        assertEquals(emptySet<Any>(), opened.model.focusTargets)
        opened.viewer.destroy()
    }

    /** The first job ends only once the form has answered the target it was lending. */
    @Test
    fun aTargetTheFirstStartWasLendingDoesNotOutliveTheSecond() = mainTest {
        val opened = opened()
        opened.model.load(opened.page0)
        val lent = opened.model.focusTargets.size
        observing(opened).cancelAndJoin()
        assertEquals(emptySet<Any>(), opened.model.focusTargets)
        val reached = CompletableDeferred<Unit>()
        val release = CompletableDeferred<Unit>()
        opened.model.targetAttached = {
            // Only the first target lent is held.
            if (reached.complete(Unit)) release.await()
        }
        val first = opened.model.start()
        withTimeout(5_000) { reached.await() }
        val second = opened.model.start()
        try {
            expectObserved({ opened.model.focusTargets.size }, lent)
            second.cancel()
            // Time for the second to end, were it not to wait for the first.
            delay(50)
        } finally {
            release.complete(Unit)
        }
        withTimeout(5_000) {
            first.join()
            second.join()
        }
        assertEquals(emptySet<Any>(), opened.model.focusTargets)
        opened.viewer.destroy()
    }

    /** A second model over [opened]'s form that lent its target and that nothing here holds. */
    private suspend fun CoroutineScope.droppedModel(opened: Opened): WeakReference<FormLayerModel> {
        val model = FormLayerModel(opened.form, null, this)
        model.load(opened.page0)
        assertEquals(1, model.focusTargets.size)
        return WeakReference(model)
    }

    @Test
    fun aLentTargetDoesNotHoldTheModel() = mainTest {
        val opened = oneTextField()
        val model = droppedModel(opened)
        for (attempt in 1..10) {
            System.gc()
            if (model.get() == null) break
            delay(50)
        }
        assertNull(model.get())
        // The form still holds the target, which declines the cursor now.
        assertFalse(targetGone(opened))
        opened.viewer.destroy()
    }

    /** Lending a target suspends, so the document can close before the model keeps or returns it. */
    @Test
    fun aDocumentClosedWhileATargetIsLentDoesNotThrow() = mainTest {
        val opened = opened()
        var closed = false
        opened.model.targetAttached = {
            if (!closed) {
                closed = true
                opened.model.unload(opened.page0)
                opened.viewer.destroy()
            }
        }
        opened.model.load(opened.page0)
        assertTrue(closed)
        assertTrue(opened.model.focusTargets.isEmpty())
    }

    /**
     * `report.pdf` with one text field on its first page, and a stage. The
     * stage lets [targetGone] tell a box with no target from one whose
     * target was left behind.
     */
    private suspend fun CoroutineScope.oneTextField(): Opened {
        val viewer = started(
            ViewerConfig(interaction = true, stage = StageConfig(), form = FormConfig(validation = FormValidation.NONE)),
        )
        val document = viewer.open(Fixture.bytes("report"))
        val form = viewer.form(document)
        form.refresh()
        val page = viewer.pages(document).first().page
        form.create(
            FormCreateFieldInput(
                family = FormFieldFamily.TEXT,
                name = "field",
                page = page,
                bounds = Rect(x = 40.0, y = 40.0, width = 90.0, height = 30.0),
            ),
        )
        return Opened(viewer, document, form, FormLayerModel(form, null, this), page)
    }

    /**
     * Whether the form holds no target for [oneTextField]'s box, once its
     * page is unloaded. With none, the form takes the move and waits for the
     * box to come in; a target left behind declines the cursor.
     */
    private suspend fun targetGone(opened: Opened): Boolean = opened.form.focus(opened.form.fields().single().fieldRef)

    @Test
    fun aPageUnloadedWhileATargetIsLentTakesItBack() = mainTest {
        val opened = oneTextField()
        var unloaded = false
        opened.model.targetAttached = {
            unloaded = true
            opened.model.unload(opened.page0)
        }
        opened.model.load(opened.page0)
        assertTrue(unloaded)
        assertTrue(opened.model.focusTargets.isEmpty())
        assertTrue("the form still holds the target", targetGone(opened))
        opened.viewer.destroy()
    }

    /** A page that leaves the screen cancels its load and unloads, with the form's answer still out. */
    @Test
    fun aLoadCancelledWhileATargetIsLentTakesItBack() = mainTest {
        val opened = oneTextField()
        var returned = false
        var lentAfterCancel = false
        val load = launch(start = CoroutineStart.LAZY) {
            opened.model.load(opened.page0)
            returned = true
        }
        // Queued behind the load, so it runs once the load waits for the
        // form to take the target.
        opened.model.widgetsRead = {
            this@mainTest.launch {
                load.cancel()
                opened.model.unload(opened.page0)
            }
        }
        opened.model.targetAttached = { lentAfterCancel = load.isCancelled }
        load.join()
        assertTrue(opened.model.focusTargets.isEmpty())
        assertTrue("the form still holds the target", targetGone(opened))
        assertTrue(lentAfterCancel)
        assertFalse(returned)
        opened.viewer.destroy()
    }

    @Test
    fun aCancelledLoadLendsNoMoreTargets() = mainTest {
        val opened = opened()
        var returned = false
        val load = launch(start = CoroutineStart.LAZY) {
            opened.model.load(opened.page0)
            returned = true
        }
        opened.model.targetAttached = { load.cancel() }
        load.join()
        assertFalse(returned)
        assertEquals(1, opened.model.focusTargets.size)
        opened.viewer.destroy()
    }

    /**
     * The view moves the cursor in two steps: the left editor loses it, then
     * the next one opens and takes it. The form drops its cursor on the
     * first; that must not close the editor the cursor is going to.
     */
    @Test
    fun theBoxTheCursorMovesIntoKeepsItWhileTheLeftBoxBlurs() = mainTest {
        val opened = opened()
        observing(opened)
        opened.model.load(opened.page0)
        val name = focusName(opened)
        val next = requireNotNull(fillableAfter("billing.name", opened.form.fields()))
        expectObserved({ focusedItem(opened)?.fieldRef }, next.fieldRef) {
            assertTrue(opened.model.focusNext(backward = false))
        }
        opened.model.controlBlurred(name)
        expectObserved({ opened.form.focusedField() }, null)
        eventsReachTheModel(opened)
        assertEquals(next.fieldRef, focusedItem(opened)?.fieldRef)
        opened.viewer.destroy()
    }

    /**
     * Returns once the model has taken the events the form sent so far: a
     * later one, for `subscribe` toggled, shows in its item.
     */
    private suspend fun eventsReachTheModel(opened: Opened) {
        val subscribe = item("subscribe", opened)
        val checked = {
            (opened.model.items(opened.page0).value.first { it.fieldRef == subscribe.fieldRef }.control as? FormFillControlToggle)?.checked
        }
        val toggled = !requireNotNull(checked())
        expectObserved({ checked() }, toggled) {
            opened.form.setValue(FormValueInputChecked(toggled), subscribe.fieldRef)
        }
    }

    /**
     * Asks for the cursor in [item]'s box and returns once the model has
     * handled the move, with [atHop] run just before it does.
     */
    private suspend fun focusAndLand(item: FormFillItem, opened: Opened, atHop: suspend () -> Unit = {}) {
        val hopped = CompletableDeferred<Unit>()
        opened.model.cursorHop = {
            atHop()
            hopped.complete(Unit)
        }
        assertTrue(opened.model.focus(item))
        hopped.await()
        opened.model.cursorHop = null
    }

    /** The box has the cursor already, so no editor opens to take it. */
    @Test
    fun refocusingTheFocusedBoxStillLetsItBlur() = mainTest {
        val opened = opened()
        val observing = observing(opened)
        opened.model.load(opened.page0)
        val name = focusName(opened)
        eventsReachTheModel(opened)
        focusAndLand(name, opened)
        expectObserved(opened.model.focusedWidget, null) { opened.model.controlBlurred(name) }
        observing.cancel()
        opened.viewer.destroy()
    }

    /** An editor that never takes the cursor: the form is never told it did. */
    @Test
    fun aBlurOfTheAwaitedBoxReleasesTheCursor() = mainTest {
        val opened = opened()
        val observing = observing(opened)
        opened.model.load(opened.page0)
        val name = item("billing.name", opened)
        focusAndLand(name, opened)
        assertEquals(name.annotationRef, opened.model.focusedWidget.value)
        expectObserved(opened.model.focusedWidget, null) { opened.model.controlBlurred(name) }
        observing.cancel()
        opened.viewer.destroy()
    }

    /**
     * The form's own event for it comes only once the text typed there is
     * written. The model isn't started here, so no event arrives.
     */
    @Test
    fun aReportedBlurClearsTheFocusedWidgetAtOnce() = mainTest {
        val opened = opened()
        opened.model.load(opened.page0)
        val name = focusName(opened)
        assertEquals(name.annotationRef, opened.model.focusedWidget.value)
        cursorMoved(opened.model, from = name)
        assertNull(opened.model.focusedWidget.value)
        opened.model.cursorCallsEnd()
        expectFormCursor(null, opened)
        opened.viewer.destroy()
    }

    /**
     * `action_buttons_form.pdf` with the actions plugin, and a model over it.
     * Its `beta` text box hides `alpha` when it takes the cursor and shows it
     * again when it loses it; its `btn-hide` hides `alpha` too.
     */
    private suspend fun CoroutineScope.openedWithActions(): Opened {
        val viewer = started(
            ViewerConfig(
                interaction = true,
                annotation = "",
                form = FormConfig(validation = FormValidation.NONE),
                actions = ActionsConfig.forCurrentTimeZone(openSequence = OpenSequence.OFF),
            ),
        )
        val document = viewer.open(Fixture.bytes("action_buttons_form"))
        val form = viewer.form(document)
        form.refresh()
        val page0 = viewer.pages(document).first().page
        val model = FormLayerModel(form, null, this)
        model.load(page0)
        return Opened(viewer, document, form, model, page0)
    }

    /**
     * Whether `alpha` shows, once every action sent so far has run: they run
     * in order, and the reset pressed here is the last.
     */
    private suspend fun alphaShows(opened: Opened): Boolean {
        opened.model.press(item("btn-reset", opened))
        val alpha = opened.form.fields().first { it.name == "alpha" }.fieldRef
        return opened.form.widgets(opened.page0).any { it.fieldRef == alpha }
    }

    /** Nobody was ever in the box, so its on-blur action has nothing to answer to. */
    @Test
    fun releasingABoxThatNeverTookTheCursorRunsNoBlurAction() = mainTest {
        val opened = openedWithActions()
        assertTrue(alphaShows(opened))
        opened.model.press(item("btn-hide", opened))
        val beta = item("beta", opened)
        focusAndLand(beta, opened)
        assertEquals(beta.annotationRef, opened.model.focusedWidget.value)
        opened.model.controlBlurred(beta)
        assertNull(opened.model.focusedWidget.value)
        assertFalse(alphaShows(opened))
        opened.viewer.destroy()
    }

    @Test
    fun aBoxThatTookTheCursorRunsItsBlurAction() = mainTest {
        val opened = openedWithActions()
        val beta = item("beta", opened)
        focusAndLand(beta, opened)
        opened.model.controlFocused(beta)
        assertFalse(alphaShows(opened))
        opened.model.controlBlurred(beta)
        assertTrue(alphaShows(opened))
        opened.viewer.destroy()
    }

    /**
     * The name's box to `notes` and back, each told to the form as the view
     * does, then out of the form.
     */
    @Test
    fun aCursorSentBackToTheFirstBoxStillBlurs() = mainTest {
        val opened = opened()
        val observing = observing(opened)
        opened.model.load(opened.page0)
        val name = focusName(opened)
        val notes = item("notes", opened)
        eventsReachTheModel(opened)
        focusAndLand(notes, opened)
        opened.model.controlBlurred(name)
        opened.model.controlFocused(notes)
        eventsReachTheModel(opened)
        assertEquals(notes.annotationRef, opened.model.focusedWidget.value)
        focusAndLand(name, opened)
        opened.model.controlBlurred(notes)
        opened.model.controlFocused(name)
        eventsReachTheModel(opened)
        assertEquals(name.annotationRef, opened.model.focusedWidget.value)
        expectObserved(opened.model.focusedWidget, null) { opened.model.controlBlurred(name) }
        observing.cancel()
        opened.viewer.destroy()
    }

    /** No editor opens outside fill, so no blur comes to release the box. */
    @Test
    fun leavingFillReleasesTheAwaitedBox() = mainTest {
        val opened = opened()
        val interaction = opened.viewer.interaction(opened.document)
        val observing = observing(opened)
        opened.model.load(opened.page0)
        val name = item("billing.name", opened)
        focusAndLand(name, opened)
        assertEquals(name.annotationRef, opened.model.focusedWidget.value)
        expectObserved(opened.model.mode, FormLayerMode.SHOW) { interaction.activateTool(ToolId.ZOOM) }
        assertNull(opened.model.focusedWidget.value)
        expectObserved(opened.model.mode, FormLayerMode.FILL) { interaction.activateDefaultTool() }
        focusAndLand(name, opened)
        assertEquals(name.annotationRef, opened.model.focusedWidget.value)
        observing.cancel()
        opened.viewer.destroy()
    }

    /** A box that had taken the cursor gives it back too: `anUnloadMidEditGivesTheCursorBack`. */
    @Test
    fun anUnloadReleasesTheAwaitedBox() = mainTest {
        val opened = opened()
        opened.model.load(opened.page0)
        val name = item("billing.name", opened)
        focusAndLand(name, opened)
        assertEquals(name.annotationRef, opened.model.focusedWidget.value)
        opened.model.unload(opened.page0)
        assertNull(opened.model.focusedWidget.value)
        opened.model.load(opened.page0)
        focusAndLand(name, opened)
        assertEquals(name.annotationRef, opened.model.focusedWidget.value)
        opened.viewer.destroy()
    }

    @Test
    fun aCursorMoveIntoAnUnloadedPageIsNotPublished() = mainTest {
        val opened = opened()
        val observing = observing(opened)
        opened.model.load(opened.page0)
        val name = item("billing.name", opened)
        focusAndLand(name, opened) { opened.model.unload(opened.page0) }
        assertNull(opened.model.focusedWidget.value)
        assertNull(opened.form.focusedField())
        observing.cancel()
        opened.viewer.destroy()
    }

    /** A tool picked while the move is on its way to the main thread. */
    @Test
    fun aCursorMoveThatLandsOutsideFillIsNotPublished() = mainTest {
        val opened = opened()
        val observing = observing(opened)
        opened.model.load(opened.page0)
        val name = item("billing.name", opened)
        focusAndLand(name, opened) {
            expectObserved(opened.model.mode, FormLayerMode.SHOW) {
                opened.viewer.interaction(opened.document).activateTool(ToolId.ZOOM)
            }
        }
        assertEquals(FormLayerMode.SHOW, opened.model.mode.value)
        assertNull(opened.model.focusedWidget.value)
        assertNull(opened.form.focusedField())
        observing.cancel()
        opened.viewer.destroy()
    }

    /** The field after [name] in [fields] whose box holds an editor: a text field the user may fill in. */
    private fun textFieldAfter(name: String, fields: List<FormField>): FormField? {
        val at = fields.indexOfFirst { it.name == name }
        if (at < 0) return null
        return fields.drop(at + 1).firstOrNull { it.family == FormFieldFamily.TEXT && !it.readOnly }
    }

    /**
     * Only a text box's editor takes the cursor on a touch screen: Next from
     * `notes` passes over the checkbox, the radios, the choice boxes and the
     * button.
     */
    @Test
    fun focusNextSkipsTogglesAndChoices() = mainTest {
        val opened = opened()
        opened.model.load(opened.page0)
        val fields = opened.form.fields()
        val next = requireNotNull(textFieldAfter("notes", fields))
        val skipped = requireNotNull(fillableAfter("notes", fields))
        assertNotEquals(FormFieldFamily.TEXT, skipped.family)
        val notes = item("notes", opened)
        expectObserved(opened.model.focusedWidget, notes.annotationRef) {
            assertTrue(opened.model.focus(notes))
        }
        opened.model.controlFocused(notes)
        expectObserved({ focusedItem(opened)?.fieldRef }, next.fieldRef) {
            assertTrue(opened.model.focusNext(backward = false))
        }
        opened.viewer.destroy()
    }

    /** A toggle's, a choice's, a button's and a signature box's target is lent, and declines the cursor. */
    @Test
    fun aBoxWithNoEditorDeclinesTheCursor() = mainTest {
        val opened = opened()
        opened.model.load(opened.page0)
        for (name in listOf("subscribe", "country", "languages", "submit", "signature")) {
            val box = item(name, opened)
            assertTrue("$name lent no target", box.annotationRef in opened.model.focusTargets)
            assertFalse("$name took the cursor", opened.model.focus(box))
            assertFalse("$name took the cursor", opened.form.focus(box.fieldRef))
        }
        assertNull(opened.model.focusedWidget.value)
        // A declined move is no failure.
        assertNull(opened.model.error.value)
        opened.viewer.destroy()
    }

    // Where the cursor is when a box or its page goes away, and what the form hears of it.

    /**
     * Reports that the view's cursor left [from]'s box and went into [to]'s,
     * as the view's focus callbacks do: the model has taken both by the time
     * this returns, and nothing waits for the form.
     */
    private fun CoroutineScope.cursorMoved(model: FormLayerModel, from: FormFillItem? = null, to: FormFillItem? = null) {
        if (from != null) launch(start = CoroutineStart.UNDISPATCHED) { model.controlBlurred(from) }
        if (to != null) launch(start = CoroutineStart.UNDISPATCHED) { model.controlFocused(to) }
    }

    /** Starts the write of [item]'s draft, as a closing editor does. */
    private fun CoroutineScope.draftEnded(model: FormLayerModel, item: FormFillItem) {
        launch(start = CoroutineStart.UNDISPATCHED) { model.commitDraft(item) }
    }

    /**
     * What the model told the form about the cursor, in order. [hold] keeps
     * a call from being made until [release].
     */
    private class CursorCalls(model: FormLayerModel) {
        val made = mutableListOf<Pair<FormWidgetEvent, AnnotationRef?>>()
        private var held: Pair<FormWidgetEvent, AnnotationRef?>? = null
        private val gate = Channel<Unit>(Channel.UNLIMITED)
        private val reached = Channel<Unit>(Channel.UNLIMITED)

        init {
            model.cursorCall = { event, widget -> take(event to widget) }
        }

        fun hold(event: FormWidgetEvent, item: FormFillItem) {
            held = event to item.annotationRef
        }

        suspend fun waitUntilHeld() = reached.receive()

        fun release() {
            gate.trySend(Unit)
        }

        private suspend fun take(call: Pair<FormWidgetEvent, AnnotationRef?>) {
            if (call == held) {
                held = null
                reached.send(Unit)
                gate.receive()
            }
            made += call
        }
    }

    /** Holds every draft's write from now on until the returned gate completes. */
    private fun holdWrites(model: FormLayerModel): CompletableDeferred<Unit> {
        val gate = CompletableDeferred<Unit>()
        model.draftWrite = { gate.await() }
        return gate
    }

    /**
     * Runs [body] with every draft's write held, and lets them go on when it
     * ends, also by failing: a write still held keeps the test from ending.
     */
    private suspend fun holdingWrites(model: FormLayerModel, body: suspend () -> Unit) {
        val gate = holdWrites(model)
        try {
            body()
        } finally {
            gate.complete(Unit)
        }
    }

    /** Types [text] into [item]'s box and starts its commit, as an editor that closes does. Returns once the text is held. */
    private fun CoroutineScope.startDraftCommit(text: String, item: FormFillItem, model: FormLayerModel) {
        model.setDraft(text, item)
        launch(start = CoroutineStart.UNDISPATCHED) { model.commitDraft(item) }
    }

    /** Every value `focusedWidget` takes from now on, the one it has first. */
    private fun CoroutineScope.focusedWidgets(model: FormLayerModel): List<AnnotationRef?> {
        val all = mutableListOf<AnnotationRef?>()
        // Unconfined, so it runs inside each change and misses none.
        launch(Dispatchers.Unconfined) { model.focusedWidget.collect { all += it } }
        return all
    }

    /**
     * Waits until the form's own cursor is in [item]'s field, or nowhere for
     * `null`: it drops a lost cursor a turn after the blur.
     */
    private suspend fun expectFormCursor(item: FormFillItem?, opened: Opened) =
        expectObserved({ opened.form.focusedField()?.fieldRef }, item?.fieldRef)

    /**
     * The page goes with its editor open: the form drops its cursor, and the
     * box takes it again once the page is back.
     */
    @Test
    fun anUnloadMidEditGivesTheCursorBack() = mainTest {
        val opened = opened()
        observing(opened)
        opened.model.load(opened.page0)
        val name = focusName(opened)
        eventsReachTheModel(opened)
        opened.model.unload(opened.page0)
        assertNull(opened.model.focusedWidget.value)
        expectFormCursor(null, opened)
        opened.model.load(opened.page0)
        eventsReachTheModel(opened)
        assertNull(opened.model.focusedWidget.value)
        focusAndLand(name, opened)
        assertEquals(name.annotationRef, opened.model.focusedWidget.value)
        opened.viewer.destroy()
    }

    private enum class ViewBlur { NEVER, BEFORE_UNLOAD, AFTER_UNLOAD, AFTER_RELOAD }

    /**
     * Whether and whenever the view reports the blur itself. `beta`'s on-blur
     * action shows `alpha`; hidden again after it ran, `alpha` stays hidden
     * unless the action runs a second time.
     */
    private suspend fun CoroutineScope.unloadMidEdit(viewBlur: ViewBlur) {
        val opened = openedWithActions()
        val beta = item("beta", opened)
        val hide = item("btn-hide", opened)
        focusAndLand(beta, opened)
        opened.model.controlFocused(beta)
        assertFalse("$viewBlur", alphaShows(opened))
        val calls = CursorCalls(opened.model)
        if (viewBlur == ViewBlur.BEFORE_UNLOAD) {
            opened.model.controlBlurred(beta)
            assertTrue("$viewBlur", alphaShows(opened))
            opened.model.press(hide)
        }
        opened.model.unload(opened.page0)
        if (viewBlur == ViewBlur.AFTER_UNLOAD) opened.model.controlBlurred(beta)
        opened.model.cursorCallsEnd()
        opened.model.load(opened.page0)
        if (viewBlur != ViewBlur.BEFORE_UNLOAD) {
            assertTrue("$viewBlur: no on-blur action ran", alphaShows(opened))
            opened.model.press(hide)
        }
        if (viewBlur == ViewBlur.AFTER_RELOAD) opened.model.controlBlurred(beta)
        assertFalse("$viewBlur: the on-blur action ran again", alphaShows(opened))
        assertEquals("$viewBlur", listOf(FormWidgetEvent.BLUR to beta.annotationRef), calls.made)
        opened.viewer.destroy()
    }

    @Test
    fun anUnloadMidEditRunsTheBlurActionOnce() = mainTest {
        for (viewBlur in ViewBlur.entries) unloadMidEdit(viewBlur)
    }

    /**
     * The on-blur action can read or reset the field, so the text is written
     * first, however long that takes.
     */
    @Test
    fun anUnloadsBlurFollowsTheTypedText() = mainTest {
        val opened = opened()
        opened.model.load(opened.page0)
        val name = focusName(opened)
        opened.model.setDraft("Typed", name)
        val gate = holdWrites(opened.model)
        val atBlur = mutableListOf<FormValueInput?>()
        opened.model.cursorCall = { _, _ -> atBlur += opened.form.value(name.fieldRef) }
        opened.model.unload(opened.page0)
        // The blur would be told by the time a whole read is through.
        opened.model.load(opened.page0)
        assertEquals(emptyList<Any?>(), atBlur)
        gate.complete(Unit)
        opened.model.cursorCallsEnd()
        assertEquals(listOf(FormValueInputValue("Typed")), atBlur)
        opened.viewer.destroy()
    }

    /** The box's focus is still on its way to the form when the page goes. */
    @Test
    fun anUnloadsBlurFollowsAFocusStillInFlight() = mainTest {
        val opened = opened()
        opened.model.load(opened.page0)
        val name = item("billing.name", opened)
        focusAndLand(name, opened)
        val calls = CursorCalls(opened.model)
        calls.hold(FormWidgetEvent.FOCUS, name)
        val focusing = launch { opened.model.controlFocused(name) }
        calls.waitUntilHeld()
        opened.model.unload(opened.page0)
        calls.release()
        focusing.join()
        opened.model.cursorCallsEnd()
        assertEquals(listOf(FormWidgetEvent.FOCUS to name.annotationRef, FormWidgetEvent.BLUR to name.annotationRef), calls.made)
        assertNull(opened.model.focusedWidget.value)
        expectFormCursor(null, opened)
        opened.viewer.destroy()
    }

    /**
     * The form's event for a focus told before the unload arrives after it,
     * and the box is asked for again before the form hears of the blur.
     */
    @Test
    fun aFocusEventAfterAnUnloadPublishesNothing() = mainTest {
        val opened = opened()
        observing(opened)
        opened.model.load(opened.page0)
        val name = item("billing.name", opened)
        focusAndLand(name, opened)
        val calls = CursorCalls(opened.model)
        calls.hold(FormWidgetEvent.FOCUS, name)
        val focusing = launch { opened.model.controlFocused(name) }
        calls.waitUntilHeld()
        opened.model.unload(opened.page0)
        calls.hold(FormWidgetEvent.BLUR, name)
        calls.release()
        focusing.join()
        // The old model never makes this call.
        withTimeout(10_000) { calls.waitUntilHeld() }
        opened.model.load(opened.page0)
        eventsReachTheModel(opened)
        assertNull(opened.model.focusedWidget.value)
        focusAndLand(name, opened)
        assertEquals(name.annotationRef, opened.model.focusedWidget.value)
        calls.release()
        opened.model.cursorCallsEnd()
        expectFormCursor(null, opened)
        eventsReachTheModel(opened)
        assertEquals(name.annotationRef, opened.model.focusedWidget.value)
        opened.viewer.destroy()
    }

    /** A view can report the focus after the page went. */
    @Test
    fun aFocusReportedAfterAnUnloadIsNotTold() = mainTest {
        val opened = opened()
        opened.model.load(opened.page0)
        val name = item("billing.name", opened)
        focusAndLand(name, opened)
        val calls = CursorCalls(opened.model)
        opened.model.unload(opened.page0)
        opened.model.controlFocused(name)
        assertEquals(emptyList<Any>(), calls.made)
        assertNull(opened.form.focusedField())
        opened.viewer.destroy()
    }

    /** `report.pdf` with a text box on each of its first two pages, both loaded. */
    private suspend fun CoroutineScope.openedWithTwoPages(): Triple<Opened, PageRef, List<FormFillItem>> {
        val viewer = started(ViewerConfig(interaction = true, form = FormConfig(validation = FormValidation.NONE)))
        val document = viewer.open(Fixture.bytes("report"))
        val form = viewer.form(document)
        form.refresh()
        val pages = viewer.pages(document).take(2).map { it.page }
        val model = FormLayerModel(form, null, this)
        val boxes = pages.mapIndexed { index, page ->
            form.create(FormCreateFieldInput(FormFieldFamily.TEXT, "field$index", page, Rect(40.0, 40.0, 90.0, 30.0)))
            model.load(page)
            model.items(page).value.first()
        }
        return Triple(Opened(viewer, document, form, model, pages[0]), pages[1], boxes)
    }

    /**
     * The cursor went on to a box on the next page, whose editor took it
     * already or is still to open, and the first box's blur was not reported.
     */
    @Test
    fun anUnloadLeavesACursorOnAnotherPage() = mainTest {
        for (taken in listOf(false, true)) {
            val (opened, page1, boxes) = openedWithTwoPages()
            observing(opened)
            focusAndLand(boxes[0], opened)
            opened.model.controlFocused(boxes[0])
            expectFormCursor(boxes[0], opened)
            focusAndLand(boxes[1], opened)
            if (taken) opened.model.controlFocused(boxes[1])
            opened.model.unload(opened.page0)
            opened.model.cursorCallsEnd()
            expectFormCursor(if (taken) boxes[1] else null, opened)
            // A later event: the second box's value shows in its item.
            expectObserved({ opened.model.items(page1).value.firstOrNull()?.empty }, false) {
                opened.form.setValue(FormValueInputValue("Elsewhere"), boxes[1].fieldRef)
            }
            assertEquals("taken: $taken", boxes[1].annotationRef, opened.model.focusedWidget.value)
            opened.viewer.destroy()
        }
    }

    /** The second box's blur waits for its focus, which is still on its way. */
    @Test
    fun cursorMovesReachTheFormInOrder() = mainTest {
        val opened = opened()
        opened.model.load(opened.page0)
        val name = item("billing.name", opened)
        val notes = item("notes", opened)
        val calls = CursorCalls(opened.model)
        calls.hold(FormWidgetEvent.FOCUS, notes)
        cursorMoved(opened.model, to = name)
        cursorMoved(opened.model, from = name, to = notes)
        calls.waitUntilHeld()
        cursorMoved(opened.model, from = notes)
        // Would be told by the time a whole read is through, if it could pass.
        opened.model.load(opened.page0)
        calls.release()
        opened.model.cursorCallsEnd()
        assertEquals(
            listOf(
                FormWidgetEvent.FOCUS to name.annotationRef, FormWidgetEvent.BLUR to name.annotationRef,
                FormWidgetEvent.FOCUS to notes.annotationRef, FormWidgetEvent.BLUR to notes.annotationRef,
            ),
            calls.made,
        )
        expectFormCursor(null, opened)
        opened.viewer.destroy()
    }

    /**
     * A view may report the next box's focus before the last one's blur. The
     * form hears of the blur first all the same, after the text typed in that
     * box, and of one blur only.
     */
    @Test
    fun theFormHearsOfABlurBeforeTheNextFocus() = mainTest {
        val opened = opened()
        observing(opened)
        opened.model.load(opened.page0)
        val name = focusName(opened)
        val notes = item("notes", opened)
        val calls = CursorCalls(opened.model)
        val atCall = mutableListOf<FormValueInput?>()
        val note = opened.model.cursorCall
        opened.model.cursorCall = { event, widget ->
            atCall += opened.form.value(name.fieldRef)
            note?.invoke(event, widget)
        }
        opened.model.setDraft("Typed", name)
        cursorMoved(opened.model, to = notes)
        // The view closes the first box's editor only now.
        draftEnded(opened.model, name)
        cursorMoved(opened.model, from = name)
        opened.model.cursorCallsEnd()
        assertEquals(listOf(FormWidgetEvent.BLUR to name.annotationRef, FormWidgetEvent.FOCUS to notes.annotationRef), calls.made)
        assertEquals(List(2) { FormValueInputValue("Typed") }, atCall)
        expectFormCursor(notes, opened)
        eventsReachTheModel(opened)
        assertEquals(notes.annotationRef, opened.model.focusedWidget.value)
        opened.viewer.destroy()
    }

    /**
     * Text typed in the first box is still being written when the cursor has
     * been in the second and gone on to the third. The form hears of the
     * second only then.
     */
    @Test
    fun aLateFocusEventDoesNotPullTheCursorBack() = mainTest {
        val opened = opened()
        observing(opened)
        opened.model.load(opened.page0)
        val name = focusName(opened)
        eventsReachTheModel(opened)
        val notes = item("notes", opened)
        val third = item(requireNotNull(textFieldAfter("notes", opened.form.fields())).name, opened)
        val gate = holdWrites(opened.model)
        opened.model.setDraft("Typed", name)
        focusAndLand(notes, opened)
        draftEnded(opened.model, name)
        cursorMoved(opened.model, from = name, to = notes)
        focusAndLand(third, opened)
        cursorMoved(opened.model, from = notes, to = third)
        val focused = focusedWidgets(opened.model)
        gate.complete(Unit)
        opened.model.cursorCallsEnd()
        expectFormCursor(third, opened)
        eventsReachTheModel(opened)
        assertEquals(listOf(third.annotationRef), focused)
        opened.viewer.destroy()
    }

    /**
     * The form moved the cursor on, and the view has not followed yet when
     * the event for the box it is leaving arrives.
     */
    @Test
    fun aLateFocusEventDoesNotUndoAMoveTheViewHasNotFollowed() = mainTest {
        val opened = opened()
        observing(opened)
        opened.model.load(opened.page0)
        val name = item("billing.name", opened)
        val notes = item("notes", opened)
        focusAndLand(name, opened)
        val calls = CursorCalls(opened.model)
        calls.hold(FormWidgetEvent.FOCUS, name)
        cursorMoved(opened.model, to = name)
        calls.waitUntilHeld()
        focusAndLand(notes, opened)
        val focused = focusedWidgets(opened.model)
        calls.release()
        opened.model.cursorCallsEnd()
        expectFormCursor(name, opened)
        eventsReachTheModel(opened)
        cursorMoved(opened.model, from = name, to = notes)
        opened.model.cursorCallsEnd()
        expectFormCursor(notes, opened)
        eventsReachTheModel(opened)
        assertEquals(listOf(notes.annotationRef), focused)
        opened.viewer.destroy()
    }

    /**
     * An app's own view reports the next box's focus before the first one's
     * blur, and the app asks for the first box again in between. The late blur
     * is of the cursor that left, not of the one on its way back, so the
     * request stands.
     */
    @Test
    fun aLateBlurDoesNotUndoARequestForTheSameBox() = mainTest {
        val opened = opened()
        observing(opened)
        opened.model.load(opened.page0)
        val name = focusName(opened)
        eventsReachTheModel(opened)
        val notes = item("notes", opened)
        val calls = CursorCalls(opened.model)
        calls.hold(FormWidgetEvent.FOCUS, notes)
        cursorMoved(opened.model, to = notes)
        calls.waitUntilHeld()
        val focused = focusedWidgets(opened.model)
        focusAndLand(name, opened)
        cursorMoved(opened.model, from = name)
        calls.release()
        opened.model.cursorCallsEnd()
        expectFormCursor(notes, opened)
        eventsReachTheModel(opened)
        assertEquals(listOf(null, name.annotationRef), focused)
        // The view follows: it opens the first box again.
        cursorMoved(opened.model, to = name)
        opened.model.cursorCallsEnd()
        expectFormCursor(name, opened)
        eventsReachTheModel(opened)
        assertEquals(listOf(null, name.annotationRef), focused)
        opened.viewer.destroy()
    }

    /**
     * The app asks for a box, and its view reports the next box's focus before
     * the first one's editor opened. A second request for the first box finds
     * it published already and moves nothing, so the cursor stays in the box
     * the view reported.
     */
    @Test
    fun aRequestThatPublishesNothingLeavesTheCursorInTheReportedBox() = mainTest {
        val opened = opened()
        observing(opened)
        opened.model.load(opened.page0)
        val name = item("billing.name", opened)
        val notes = item("notes", opened)
        focusAndLand(name, opened)
        val calls = CursorCalls(opened.model)
        calls.hold(FormWidgetEvent.FOCUS, notes)
        cursorMoved(opened.model, to = notes)
        calls.waitUntilHeld()
        val focused = focusedWidgets(opened.model)
        focusAndLand(name, opened)
        calls.release()
        opened.model.cursorCallsEnd()
        expectFormCursor(notes, opened)
        eventsReachTheModel(opened)
        assertEquals(notes.annotationRef, opened.model.focusedWidget.value)
        assertEquals(notes.annotationRef, focused.last())
        opened.viewer.destroy()
    }

    /** The editor closed, and the box is asked for again while its text is still being written. */
    @Test
    fun aBoxAskedForAgainDuringItsWriteTakesTheCursorAgain() = mainTest {
        val opened = opened()
        observing(opened)
        opened.model.load(opened.page0)
        val name = focusName(opened)
        eventsReachTheModel(opened)
        val gate = holdWrites(opened.model)
        opened.model.setDraft("Typed", name)
        val focused = focusedWidgets(opened.model)
        draftEnded(opened.model, name)
        cursorMoved(opened.model, from = name)
        focusAndLand(name, opened)
        gate.complete(Unit)
        opened.model.cursorCallsEnd()
        expectFormCursor(null, opened)
        eventsReachTheModel(opened)
        assertEquals(listOf(name.annotationRef, null, name.annotationRef), focused)
        opened.viewer.destroy()
    }

    /**
     * The same, with the cursor in the next box by then: it goes back, and
     * the next box's late events leave it there.
     */
    @Test
    fun aBoxAskedForAgainDuringItsWriteTakesTheCursorFromTheNext() = mainTest {
        val opened = opened()
        observing(opened)
        opened.model.load(opened.page0)
        val name = focusName(opened)
        eventsReachTheModel(opened)
        val notes = item("notes", opened)
        val gate = holdWrites(opened.model)
        opened.model.setDraft("Typed", name)
        val focused = focusedWidgets(opened.model)
        draftEnded(opened.model, name)
        cursorMoved(opened.model, from = name, to = notes)
        focusAndLand(name, opened)
        cursorMoved(opened.model, from = notes, to = name)
        gate.complete(Unit)
        opened.model.cursorCallsEnd()
        expectFormCursor(name, opened)
        eventsReachTheModel(opened)
        assertEquals(listOf(name.annotationRef, null, name.annotationRef), focused)
        opened.viewer.destroy()
    }

    /**
     * The cursor went from the first box to the second and back before the
     * form heard of it. The form has no cursor for a moment, after the first
     * box's old blur.
     */
    @Test
    fun aLateBlurDoesNotCloseTheBoxTheCursorIsIn() = mainTest {
        val opened = opened()
        observing(opened)
        opened.model.load(opened.page0)
        val name = item("billing.name", opened)
        val notes = item("notes", opened)
        focusAndLand(name, opened)
        val calls = CursorCalls(opened.model)
        calls.hold(FormWidgetEvent.FOCUS, name)
        cursorMoved(opened.model, to = name)
        calls.waitUntilHeld()
        focusAndLand(notes, opened)
        cursorMoved(opened.model, from = name, to = notes)
        focusAndLand(name, opened)
        cursorMoved(opened.model, from = notes, to = name)
        val focused = focusedWidgets(opened.model)
        calls.hold(FormWidgetEvent.FOCUS, notes)
        calls.release()
        withTimeout(10_000) { calls.waitUntilHeld() }
        expectFormCursor(null, opened)
        eventsReachTheModel(opened)
        calls.release()
        opened.model.cursorCallsEnd()
        expectFormCursor(name, opened)
        eventsReachTheModel(opened)
        assertEquals(listOf(name.annotationRef), focused)
        // Its own blur still does.
        expectObserved(opened.model.focusedWidget, null) { opened.model.controlBlurred(name) }
        opened.viewer.destroy()
    }

    /** A model that nothing here holds, with the focus of "Your full name" on its way to the form. */
    private suspend fun CoroutineScope.droppedMidCall(opened: Opened): Pair<WeakReference<FormLayerModel>, CursorCalls> {
        val model = FormLayerModel(opened.form, null, this)
        model.load(opened.page0)
        val name = model.items(opened.page0).value.first { it.label == "Your full name" }
        val calls = CursorCalls(model)
        calls.hold(FormWidgetEvent.FOCUS, name)
        // Its caller goes away at once, as a view's scope does.
        launch(start = CoroutineStart.UNDISPATCHED) { model.controlFocused(name) }.cancelAndJoin()
        calls.waitUntilHeld()
        return WeakReference(model) to calls
    }

    /** A view that goes away drops the model while a call is out. */
    @Test
    fun aCursorCallInFlightDoesNotKeepTheModel() = mainTest {
        val opened = opened()
        val (model, calls) = droppedMidCall(opened)
        for (attempt in 1..10) {
            System.gc()
            if (model.get() == null) break
            delay(50)
        }
        assertNull(model.get())
        calls.release()
        expectObserved({ opened.form.focusedField()?.name }, "billing.name")
        opened.viewer.destroy()
    }

    /**
     * A view reports the blur from a scope that is ending, after the one the
     * model works in has ended: the form still hears of it, after the text.
     */
    @Test
    fun aBlurGoesOutThoughItsScopesHaveEnded() = mainTest {
        val opened = opened()
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main)
        val view = CoroutineScope(SupervisorJob() + Dispatchers.Main)
        val model = FormLayerModel(opened.form, null, scope)
        model.load(opened.page0)
        val name = item("billing.name", Opened(opened.viewer, opened.document, opened.form, model, opened.page0))
        model.controlFocused(name)
        expectFormCursor(name, opened)
        model.setDraft("Typed", name)
        val gate = holdWrites(model)
        val atBlur = mutableListOf<FormValueInput?>()
        model.cursorCall = { _, _ -> atBlur += opened.form.value(name.fieldRef) }
        scope.cancel()
        view.cancel()
        view.draftEnded(model, name)
        view.cursorMoved(model, from = name)
        opened.model.load(opened.page0)
        assertEquals(emptyList<Any?>(), atBlur)
        gate.complete(Unit)
        model.cursorCallsEnd()
        assertEquals(listOf(FormValueInputValue("Typed")), atBlur)
        expectFormCursor(null, opened)
        opened.viewer.destroy()
    }

    /** Next is pressed while the form is still being told of the box the cursor is in. */
    @Test
    fun nextStartsFromABoxStillBeingTold() = mainTest {
        val opened = opened()
        opened.model.load(opened.page0)
        val name = item("billing.name", opened)
        val next = requireNotNull(fillableAfter("billing.name", opened.form.fields()))
        val calls = CursorCalls(opened.model)
        calls.hold(FormWidgetEvent.FOCUS, name)
        cursorMoved(opened.model, to = name)
        calls.waitUntilHeld()
        var took: Boolean? = null
        val moving = launch { took = opened.model.focusNext(backward = false) }
        opened.model.load(opened.page0)
        expectObserved({ focusedItem(opened)?.fieldRef }, next.fieldRef) {
            calls.release()
            moving.join()
        }
        assertEquals(true, took)
        opened.viewer.destroy()
    }

    /**
     * How the person goes into another box while Next waits. A tap asks the
     * form for the box and its editor reports the focus, in either order.
     */
    private enum class OtherBox { ASKED, REPORTED, REPORTED_AND_LEFT_AGAIN }

    /**
     * The first box's text is still being written when Next is pressed in the
     * second, and the person goes into a third before the write ends.
     */
    @Test
    fun aNextThatWaitsMovesNothingOnceAnotherBoxWasTapped() = mainTest {
        for (other in OtherBox.entries) {
            val opened = opened()
            opened.model.load(opened.page0)
            val quantity = item("quantity", opened)
            val notes = item("notes", opened)
            val name = item("billing.name", opened)
            focusAndLand(quantity, opened)
            cursorMoved(opened.model, to = quantity)
            var took: Boolean? = null
            var hops = 0
            var shown: AnnotationRef? = null
            lateinit var moving: Job
            holdingWrites(opened.model) {
                opened.model.setDraft("5", quantity)
                focusAndLand(notes, opened)
                draftEnded(opened.model, quantity)
                cursorMoved(opened.model, from = quantity, to = notes)
                moving = launch { took = opened.model.focusNext(backward = false) }
                // Next waits by the time a whole read is through.
                opened.model.load(opened.page0)
                when (other) {
                    OtherBox.ASKED -> focusAndLand(name, opened)
                    OtherBox.REPORTED -> cursorMoved(opened.model, from = notes, to = name)
                    OtherBox.REPORTED_AND_LEFT_AGAIN -> {
                        cursorMoved(opened.model, from = notes, to = name)
                        cursorMoved(opened.model, from = name, to = notes)
                    }
                }
                shown = opened.model.focusedWidget.value
                opened.model.cursorHop = { hops++ }
            }
            moving.join()
            opened.model.cursorCallsEnd()
            // A hop started by the move would be through by the end of a whole read.
            opened.model.load(opened.page0)
            assertEquals("$other", false, took)
            assertEquals("$other", 0, hops)
            assertEquals("$other", shown, opened.model.focusedWidget.value)
            assertNull("$other", opened.model.error.value)
            opened.viewer.destroy()
        }
    }

    /**
     * Two presses that wait for the same write both start from the box the
     * form is told of then, so the cursor moves one box, not two.
     */
    @Test
    fun twoNextsInOneWaitMoveOneBox() = mainTest {
        val opened = opened()
        opened.model.load(opened.page0)
        val quantity = item("quantity", opened)
        val name = item("billing.name", opened)
        val notes = item("notes", opened)
        focusAndLand(quantity, opened)
        cursorMoved(opened.model, to = quantity)
        val took = mutableListOf<Boolean>()
        val moves = mutableListOf<AnnotationRef?>()
        lateinit var pressed: List<Job>
        holdingWrites(opened.model) {
            opened.model.setDraft("5", quantity)
            focusAndLand(name, opened)
            draftEnded(opened.model, quantity)
            cursorMoved(opened.model, from = quantity, to = name)
            opened.model.cursorHop = { moves += it }
            pressed = List(2) { launch { took += opened.model.focusNext(backward = false) } }
            // Both wait by the time a whole read is through.
            opened.model.load(opened.page0)
            assertEquals(name.annotationRef, opened.model.focusedWidget.value)
        }
        pressed.forEach { it.join() }
        assertEquals(listOf(true, true), took)
        expectObserved({ moves.toList() }, listOf(notes.annotationRef, notes.annotationRef))
        opened.viewer.destroy()
    }

    /**
     * The second Next waits for the text of the box the first one left, and
     * goes on from where the first one went.
     */
    @Test
    fun aSecondNextDuringTheWriteMovesOn() = mainTest {
        val opened = opened()
        opened.model.load(opened.page0)
        val name = item("billing.name", opened)
        val notes = item("notes", opened)
        val quantity = item("quantity", opened)
        focusAndLand(name, opened)
        cursorMoved(opened.model, to = name)
        var took: Boolean? = null
        lateinit var second: Job
        holdingWrites(opened.model) {
            opened.model.setDraft("Typed", name)
            expectObserved(opened.model.focusedWidget, notes.annotationRef) {
                assertTrue(opened.model.focusNext(backward = false))
            }
            draftEnded(opened.model, name)
            cursorMoved(opened.model, from = name, to = notes)
            second = launch { took = opened.model.focusNext(backward = false) }
            // It waits by the time a whole read is through.
            opened.model.load(opened.page0)
            assertEquals(notes.annotationRef, opened.model.focusedWidget.value)
        }
        second.join()
        assertEquals(true, took)
        expectObserved(opened.model.focusedWidget, quantity.annotationRef)
        opened.viewer.destroy()
    }

    /** Its caller goes away while it waits for the calls before it. */
    @Test
    fun aCancelledFocusNextMovesNoCursor() = mainTest {
        val opened = opened()
        opened.model.load(opened.page0)
        val name = item("billing.name", opened)
        focusAndLand(name, opened)
        var hops = 0
        opened.model.cursorHop = { hops++ }
        val calls = CursorCalls(opened.model)
        calls.hold(FormWidgetEvent.FOCUS, name)
        cursorMoved(opened.model, to = name)
        calls.waitUntilHeld()
        val moving = launch { opened.model.focusNext(backward = false) }
        opened.model.load(opened.page0)
        moving.cancelAndJoin()
        calls.release()
        opened.model.cursorCallsEnd()
        // A hop started by the move would be through by the end of a whole read.
        opened.model.load(opened.page0)
        assertEquals(0, hops)
        assertEquals(name.annotationRef, opened.model.focusedWidget.value)
        opened.viewer.destroy()
    }

    /**
     * The box turns disabled while the form's move is on its way to the main
     * thread, or after the move and before an editor opened. No editor takes
     * the cursor then, and the form never heard that one did.
     */
    @Test
    fun aBoxDisabledBeforeItsEditorOpensGivesTheCursorBack() = mainTest {
        for (landed in listOf(false, true)) {
            val opened = opened()
            opened.model.load(opened.page0)
            val name = item("billing.name", opened)
            val calls = CursorCalls(opened.model)
            suspend fun setReadOnly(readOnly: Boolean) {
                opened.form.update(name.fieldRef, FormFieldPatch(readOnly = readOnly))
                opened.model.load(opened.page0)
            }
            focusAndLand(name, opened) { if (!landed) setReadOnly(true) }
            if (landed) {
                assertEquals(name.annotationRef, opened.model.focusedWidget.value)
                setReadOnly(true)
            }
            assertTrue(item("billing.name", opened).disabled)
            assertNull("landed: $landed", opened.model.focusedWidget.value)
            assertEquals(emptyList<Any>(), calls.made)
            setReadOnly(false)
            focusAndLand(name, opened)
            assertEquals(name.annotationRef, opened.model.focusedWidget.value)
            opened.viewer.destroy()
        }
    }

    /** A key tells one widget from another by its field and its object number. */
    @Test
    fun aWidgetKeyIsEqualByFieldAndObjectNumber() = mainTest {
        val opened = opened()
        opened.model.load(opened.page0)
        val name = item("billing.name", opened)
        val key = FormWidgetKey(name)
        assertEquals(key, FormWidgetKey(name))
        assertEquals(key.hashCode(), FormWidgetKey(name).hashCode())
        assertEquals(key, FormWidgetKey(name.fieldRef, name.annotObjectNumber.toLong()))
        assertNotEquals(key, FormWidgetKey(name.fieldRef, name.annotObjectNumber.toLong() + 1))
        assertNotEquals(key, FormWidgetKey(item("notes", opened).fieldRef, name.annotObjectNumber.toLong()))
        opened.viewer.destroy()
    }

    /** An object number above `Int.MAX_VALUE` stays positive in the key. */
    @Test
    fun aWidgetKeyCarriesTheFullObjectNumber() = mainTest {
        val opened = opened()
        opened.model.load(opened.page0)
        val name = item("billing.name", opened).copy(annotObjectNumber = UInt.MAX_VALUE)
        assertEquals(4_294_967_295L, FormWidgetKey(name).annotObjectNumber)
        opened.viewer.destroy()
    }
}
