package com.embedpdf.compose

import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.test.assertAll
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.assertIsOff
import androidx.compose.ui.test.assertIsOn
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasProgressBarRangeInfo
import androidx.compose.ui.test.junit4.StateRestorationTester
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import com.embedpdf.ActionsConfig
import com.embedpdf.EmbedPdfTestRunner
import com.embedpdf.Fixture
import com.embedpdf.LinkActivation
import com.embedpdf.LinkActivationDispatched
import com.embedpdf.LinkActivationOpenedUri
import com.embedpdf.LinkActivationUri
import com.embedpdf.OpenSequence
import com.embedpdf.OutlineCreateOptions
import com.embedpdf.OutlineItemInput
import com.embedpdf.PageLinkTargetUri
import com.embedpdf.PdfException
import com.embedpdf.ToolId
import com.embedpdf.ViewerConfigBuilder
import com.embedpdf.ViewerPlatform
import com.embedpdf.ViewerUriOpener
import com.embedpdf.annotations
import com.embedpdf.form
import com.embedpdf.interaction
import com.embedpdf.models.FormWidgetKey
import com.embedpdf.models.PdfReaderModel
import com.embedpdf.outline
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.annotation.Config
import java.util.concurrent.CopyOnWriteArrayList

@RunWith(EmbedPdfTestRunner::class)
@Config(sdk = [35])
class PdfReaderTest {
    @get:Rule
    val compose = createComposeRule()

    private var model: PdfReaderModel? = null

    /** Starts [block] on the main dispatcher, as an app's effect would, without waiting for it. */
    private fun launchMain(block: suspend () -> Unit): Job = CoroutineScope(Dispatchers.Main).launch { block() }

    private fun reader(model: PdfReaderModel, tools: List<ToolId> = emptyList()): PdfReaderModel {
        this.model = model
        compose.setContent { PdfReader(model, tools = tools) }
        return model
    }

    private fun ready(model: PdfReaderModel) {
        compose.pumpUntil(message = { "${model.phase.value}" }) { model.phase.value is PdfReaderModel.Phase.Ready }
        compose.pumpFor(200)
    }

    @After
    fun closeModel() {
        val model = model ?: return
        val closing = launchMain { model.close() }
        compose.pumpUntil { closing.isCompleted }
    }

    @Test
    fun aLockedDocumentAsksForItsPasswordUntilItOpens() {
        val model = reader(PdfReaderModel())
        launchMain { model.open(Fixture.bytes("encrypted-hello"), name = "secret.pdf") }
        compose.pumpUntil { model.phase.value is PdfReaderModel.Phase.Locked }
        compose.pumpFrame()
        compose.onNodeWithText("secret.pdf is password protected").assertExists()
        compose.onNodeWithTag("readerUnlock").assertIsNotEnabled()
        compose.onNodeWithTag("readerPassword").performTextInput("wrong")
        compose.onNodeWithTag("readerUnlock").assertIsEnabled().performClick()
        compose.pumpUntil { model.unlockError.value != null }
        compose.pumpFrame()
        compose.onNodeWithTag("readerUnlockError").assertExists()
        compose.onNodeWithContentDescription("Document password").assertExists()
        compose.onAllNodes(hasClickAction()).assertAll(hasLabel())
        // The right password, through the model, as the button sends it.
        launchMain { model.unlock("hôtel") }
        ready(model)
        compose.onNodeWithContentDescription("Document pages").assertExists()
    }

    /** A typed password is not kept in saved state: a restored prompt starts empty. */
    @Test
    fun aRestoredPasswordPromptStartsEmpty() {
        val model = PdfReaderModel()
        this.model = model
        val restoration = StateRestorationTester(compose)
        restoration.setContent { PdfReader(model) }
        launchMain { model.open(Fixture.bytes("encrypted-hello"), name = "secret.pdf") }
        compose.pumpUntil { model.phase.value is PdfReaderModel.Phase.Locked }
        compose.pumpFrame()
        compose.onNodeWithTag("readerPassword").performTextInput("typed")
        compose.onNodeWithTag("readerUnlock").assertIsEnabled()
        restoration.emulateSavedInstanceStateRestore()
        compose.pumpFrame()
        compose.onNodeWithTag("readerUnlock").assertIsNotEnabled()
    }

    /** A failure shows a localized message and hands the engine's exception to the app. */
    @Test
    fun aFailureShowsALocalizedMessageAndReportsTheError() {
        val model = PdfReaderModel()
        this.model = model
        val reported = mutableListOf<PdfException>()
        compose.setContent { PdfReader(model, onError = { reported += it }) }
        launchMain { model.open("not a pdf".toByteArray()) }
        compose.pumpUntil { model.phase.value is PdfReaderModel.Phase.Failed }
        compose.pumpUntil { reported.isNotEmpty() }
        compose.onNodeWithText("The document could not be opened", substring = true).assertExists()
        val failure = (model.phase.value as PdfReaderModel.Phase.Failed).error
        assertEquals(listOf(failure), reported)
        compose.onNodeWithText(failure.detail).assertDoesNotExist()
    }

    /** Review focus: TalkBack reads a label on every control a full reader shows. */
    @Test
    fun everyControlOfAFullReaderHasALabel() {
        val model = reader(
            PdfReaderModel(configure = { it.outline().attachment().history() }),
            tools = listOf(ToolId.POINTER, ToolId.INK),
        )
        launchMain { model.open(Fixture.bytes("report"), name = "report.pdf") }
        ready(model)
        compose.pumpUntil { runCatching { compose.onNodeWithTag("historyUndo").assertExists() }.isSuccess }
        compose.pumpUntil { runCatching { compose.onNodeWithTag("toolPicker-ink").assertExists() }.isSuccess }
        compose.onNodeWithTag("searchField").assertExists()
        compose.onNodeWithContentDescription("Bookmarks").assertIsOff()
        compose.onNodeWithContentDescription("Attachments").assertExists()
        compose.onNodeWithContentDescription("Thumbnails").assertExists()
        compose.onAllNodes(hasClickAction()).assertAll(hasLabel())
    }

    /**
     * The reader starts the session's overlay and loads each page into it,
     * so a stroke shows while it is drawn; once committed, it goes when the
     * page image shows the re-render, which the reader records.
     */
    @Test
    fun aStrokeShowsOnTheOverlayUntilThePageShowsItsRender() {
        val model = reader(PdfReaderModel(features = setOf(PdfReaderModel.Feature.TOOLS)))
        launchMain { model.open(Fixture.bytes("annotation_kinds")) }
        ready(model)
        val session = (model.phase.value as PdfReaderModel.Phase.Ready).session
        val reader = session.reader
        val overlay = checkNotNull(session.overlay)
        compose.pumpUntil { reader.visiblePages.value.isNotEmpty() && reader.activeToolId.value != null }
        val visible = reader.visiblePages.value.first()
        val page = visible.page
        val interaction = engine { session.viewer.interaction(session.document) }
        engine { interaction.activateTool(ToolId.INK) }
        compose.pumpUntil { reader.forwardsDrags.value }
        fun at(fraction: Double): Pair<Float, Float> =
            (visible.screenX + visible.transform.viewWidth * fraction).toFloat() to
                (visible.screenY + visible.transform.viewHeight * fraction).toFloat()
        val drawing = launchMain {
            at(0.30).let { (x, y) -> reader.pointerDown(x, y) }
            for (fraction in listOf(0.35, 0.40)) at(fraction).let { (x, y) -> reader.pointerMoved(x, y) }
            at(0.40).let { (x, y) -> reader.pointerUp(x, y) }
        }
        compose.pumpUntil { drawing.isCompleted }
        compose.pumpUntil(message = { "no draft on the overlay" }) { overlay.items(page).value.isNotEmpty() }
        val before = reader.presentedRevision(page)
        val annotations = engine { session.viewer.annotations(session.document) }
        engine { annotations.drafts.finishInkDraft() }
        compose.pumpUntil(message = { "presented ${reader.presentedRevision(page)}, rendered ${reader.renderRevision(page)}" }) {
            reader.presentedRevision(page) > before && reader.presentedRevision(page) == reader.renderRevision(page)
        }
        compose.pumpUntil(message = { "the committed stroke stayed on the overlay" }) { overlay.items(page).value.isEmpty() }
    }

    /**
     * A committed text stays in its box until the page image shows the
     * re-render, not only until the stage asks for it, so the old value
     * never shows in between.
     */
    @Test
    fun aCommittedTextHoldsUntilTheStageDrawsTheNewImage() {
        val model = reader(PdfReaderModel(features = setOf(PdfReaderModel.Feature.FORMS)))
        launchMain { model.open(Fixture.bytes("form_fields")) }
        ready(model)
        val session = (model.phase.value as PdfReaderModel.Phase.Ready).session
        val reader = session.reader
        val form = checkNotNull(session.form)
        val page = session.pages.first().page
        val field = engine { session.viewer.form(session.document).fields().first { it.name == "billing.name" } }
        compose.pumpUntil(message = { "the field's box did not load" }) { form.items(page).value.any { it.fieldRef == field.fieldRef } }
        val name = form.items(page).value.first { it.fieldRef == field.fieldRef }
        compose.pumpUntil(message = { "the pages were not drawn" }) {
            compose.onAllNodes(hasProgressBarRangeInfo(ProgressBarRangeInfo.Indeterminate)).fetchSemanticsNodes().isEmpty()
        }
        // The first revision the commit asks for; its image shows the new value.
        val target = reader.renderRevision(page) + 1
        // Undispatched, so the text is held by the next line.
        CoroutineScope(Dispatchers.Main).launch(start = CoroutineStart.UNDISPATCHED) { form.commitText("WWWWWWWW", name) }
        assertEquals("WWWWWWWW", form.committedText(name))
        // Read as the text goes, not once a frame: one pumped frame can hold
        // the request, an early drop and the new image. Unconfined runs the
        // read inside the drop itself.
        var presentedAtDrop: Long? = null
        val watching = CoroutineScope(Dispatchers.Unconfined).launch {
            form.committedTexts.first { FormWidgetKey(name) !in it }
            presentedAtDrop = reader.presentedRevision(page)
        }
        try {
            compose.pumpUntil(message = { "the text stayed held" }) { presentedAtDrop != null }
            val presented = checkNotNull(presentedAtDrop)
            assertTrue("the text went at presented revision $presented, before $target", presented >= target)
        } finally {
            watching.cancel()
        }
    }

    @Test
    fun aViewerWithoutThePanelsPluginsOffersOnlyThumbnails() {
        val model = reader(PdfReaderModel())
        launchMain { model.open(Fixture.bytes("report")) }
        ready(model)
        compose.onNodeWithContentDescription("Thumbnails").assertExists()
        compose.onNodeWithContentDescription("Bookmarks").assertDoesNotExist()
        compose.onNodeWithContentDescription("Attachments").assertDoesNotExist()
        compose.onNodeWithTag("historyUndo").assertDoesNotExist()
        // No tools asked for: no picker, as Swift's reader shows none.
        compose.onNodeWithTag("toolPicker-pointer").assertDoesNotExist()
    }

    /** On a phone the search field has a row of its own, wide enough to type in. */
    @Config(qualifiers = "w360dp-h740dp")
    @Test
    fun aPhoneWidthGivesTheSearchFieldARowOfItsOwn() {
        val model = reader(PdfReaderModel(configure = { it.outline().attachment() }))
        launchMain { model.open(Fixture.bytes("report")) }
        ready(model)
        compose.pumpUntil { runCatching { compose.onNodeWithContentDescription("Attachments").assertExists() }.isSuccess }
        val field = compose.onNodeWithTag("searchField").fetchSemanticsNode()
        val width = field.size.width / compose.density.density
        assertTrue("search field is $width dp wide", width >= 160f)
        // Under the panel toggles, not beside them.
        val toggle = compose.onNodeWithTag("readerPanel-thumbnails").fetchSemanticsNode()
        assertTrue(field.boundsInRoot.top >= toggle.boundsInRoot.bottom)
    }

    /** A compact window shows a panel as a bottom sheet. */
    @Test
    fun aCompactWindowShowsAPanelAsABottomSheet() {
        val model = reader(PdfReaderModel())
        launchMain { model.open(Fixture.bytes("report")) }
        ready(model)
        compose.onNodeWithTag("readerPanel-thumbnails").assertIsOff().performClick()
        compose.pumpFor(500)
        compose.onNodeWithTag("readerPanel-thumbnails").assertIsOn()
        compose.onNodeWithTag("readerBottomSheet").assertExists()
        compose.onNodeWithTag("readerSideSheet").assertDoesNotExist()
        compose.onNodeWithContentDescription("Page 1").assertExists()
        // Closing slides the sheet away before the panel goes.
        compose.onNodeWithTag("readerPanel-thumbnails").performClick()
        compose.pumpUntil { runCatching { compose.onNodeWithTag("readerBottomSheet").assertDoesNotExist() }.isSuccess }
        compose.onNodeWithTag("readerPanel-thumbnails").assertIsOff()
    }

    /**
     * What `onLinkActivation` gets for one tap on a bookmark to a web
     * address, in a reader with [features], the viewer [configure] makes and
     * the app's [platform].
     */
    private fun activationsOfAWebBookmark(
        features: Set<PdfReaderModel.Feature>,
        platform: ViewerPlatform? = null,
        configure: (ViewerConfigBuilder) -> ViewerConfigBuilder = { it.outline() },
    ): List<LinkActivation> {
        val model = PdfReaderModel(features = features, configure = configure)
        this.model = model
        val reported = mutableListOf<LinkActivation>()
        compose.setContent { PdfReader(model, onLinkActivation = { reported += it }) }
        launchMain { model.open(Fixture.bytes("report")) }
        ready(model)
        val session = (model.phase.value as PdfReaderModel.Phase.Ready).session
        session.viewer.setPlatform(platform)
        engine {
            val outline = session.viewer.outline(session.document)
            outline.ensureLoaded()
            outline.create(OutlineItemInput(title = "Site", target = PageLinkTargetUri("https://example.com/")), OutlineCreateOptions())
        }
        compose.pumpUntil { runCatching { compose.onNodeWithContentDescription("Bookmarks").assertExists() }.isSuccess }
        compose.onNodeWithContentDescription("Bookmarks").performClick()
        compose.pumpUntil { runCatching { compose.onNodeWithText("Site").assertExists() }.isSuccess }
        compose.onNodeWithText("Site").performClick()
        compose.pumpUntil { reported.isNotEmpty() }
        // Long enough for a second report to come.
        compose.pumpFor(1_000)
        return reported
    }

    /** The link plugin reports the bookmark's address through the pages, so the panel's result is not reported again. */
    @Config(qualifiers = "w840dp-h900dp")
    @Test
    fun aWebAddressInABookmarkIsReportedOnce() {
        assertEquals(
            listOf<LinkActivation>(LinkActivationUri("https://example.com/")),
            activationsOfAWebBookmark(setOf(PdfReaderModel.Feature.LINKS)),
        )
    }

    /** The app's opener gets the address once, and no report says that it's the app's to open. */
    private fun assertTheOpenerGetsTheAddressOnce(features: Set<PdfReaderModel.Feature>) {
        val opened = CopyOnWriteArrayList<String>()
        val opener = object : ViewerUriOpener {
            override suspend fun openUri(address: String, documentId: String?) {
                opened += address
            }
        }
        val reported = activationsOfAWebBookmark(features, opener)
        assertEquals(listOf<LinkActivation>(LinkActivationOpenedUri("https://example.com/")), reported)
        assertEquals(listOf("https://example.com/"), opened)
    }

    @Config(qualifiers = "w840dp-h900dp")
    @Test
    fun anOpenerGetsABookmarksAddressOnce() = assertTheOpenerGetsTheAddressOnce(setOf(PdfReaderModel.Feature.LINKS))

    @Config(qualifiers = "w840dp-h900dp")
    @Test
    fun anOpenerGetsABookmarksAddressOnceWithoutTheLinkPlugin() = assertTheOpenerGetsTheAddressOnce(emptySet())

    /** Without a link plugin the panel's result is the only report. */
    @Config(qualifiers = "w840dp-h900dp")
    @Test
    fun aWebAddressInABookmarkIsReportedWithoutTheLinkPlugin() {
        assertEquals(
            listOf<LinkActivation>(LinkActivationUri("https://example.com/")),
            activationsOfAWebBookmark(emptySet()),
        )
    }

    /** A link plugin the app installs without the links feature reports to nobody, so the panel does. */
    @Config(qualifiers = "w840dp-h900dp")
    @Test
    fun aWebAddressInABookmarkIsReportedWithoutTheLinksFeature() {
        assertEquals(
            listOf<LinkActivation>(LinkActivationUri("https://example.com/")),
            activationsOfAWebBookmark(emptySet()) { it.outline().interaction().link() },
        )
    }

    /** The actions plugin runs a bookmark's action past the link plugin, so the panel's result is the only report. */
    @Config(qualifiers = "w840dp-h900dp")
    @Test
    fun aBookmarkTheActionsPluginRunsIsReportedOnce() {
        val reported = activationsOfAWebBookmark(setOf(PdfReaderModel.Feature.LINKS)) {
            it.outline().actions(ActionsConfig(openSequence = OpenSequence.OFF))
        }
        assertEquals("$reported", 1, reported.size)
        assertTrue("$reported", reported.single() is LinkActivationDispatched)
    }

    /** A window 600 dp wide or more shows a panel beside the pages. */
    @Config(qualifiers = "w840dp-h900dp")
    @Test
    fun aWideWindowShowsAPanelBesideThePages() {
        val model = reader(PdfReaderModel(configure = { it.outline() }))
        launchMain { model.open(Fixture.bytes("report")) }
        ready(model)
        compose.pumpUntil { runCatching { compose.onNodeWithContentDescription("Bookmarks").assertExists() }.isSuccess }
        compose.onNodeWithContentDescription("Bookmarks").performClick()
        compose.pumpFrame()
        compose.onNodeWithTag("readerSideSheet").assertExists()
        compose.onNodeWithTag("readerBottomSheet").assertDoesNotExist()
        compose.pumpUntil { runCatching { compose.onNodeWithText("No bookmarks").assertExists() }.isSuccess }
        compose.onNodeWithContentDescription("Close panel").performClick()
        compose.pumpFrame()
        compose.onNodeWithTag("readerSideSheet").assertDoesNotExist()
    }
}
