package com.embedpdf.compose

import android.graphics.Bitmap
import android.os.Looper
import androidx.activity.ComponentActivity
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.waitForUpOrCancellation
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.isImeVisible
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.state.ToggleableState
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.SemanticsNodeInteraction
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsFocused
import androidx.compose.ui.test.click
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isFocused
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performImeAction
import androidx.compose.ui.test.performMouseInput
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTextClearance
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.swipe
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import androidx.core.graphics.Insets
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import com.embedpdf.FormCapability
import com.embedpdf.FormConfig
import com.embedpdf.FormEventFocusChanged
import com.embedpdf.FormFieldAssignmentAnyone
import com.embedpdf.FormFieldPatch
import com.embedpdf.FormFieldRefObjectNumber
import com.embedpdf.FormFieldSettings
import com.embedpdf.FormFieldSettingsPatch
import com.embedpdf.FormFillControlText
import com.embedpdf.FormFillItem
import com.embedpdf.FormLayerMode
import com.embedpdf.FormPlaceholderAlign
import com.embedpdf.FormSettingsPatch
import com.embedpdf.FormValueInput
import com.embedpdf.FormCreateFieldInput
import com.embedpdf.FormFieldFamily
import com.embedpdf.FormValueInputChecked
import com.embedpdf.FormValueInputSelectedValues
import com.embedpdf.FormValueInputValue
import com.embedpdf.FormWidgetEvent
import com.embedpdf.AnnotationRef
import com.embedpdf.EmbedPdfTestRunner
import com.embedpdf.PageInfo
import com.embedpdf.PageRef
import com.embedpdf.Rect
import com.embedpdf.StagePageTransform
import com.embedpdf.StageVisiblePage
import com.embedpdf.ToolId
import com.embedpdf.ViewerConfig
import com.embedpdf.form
import com.embedpdf.geometry
import com.embedpdf.interaction
import com.embedpdf.models.FormLayerModel
import com.embedpdf.models.geometry
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import kotlin.math.abs
import kotlin.math.sqrt
import androidx.compose.ui.geometry.Rect as LocalRect
import androidx.compose.ui.geometry.Size as LocalSize

/**
 * `FormLayerTests`: the form layer of `form_fields.pdf`'s first page, drawn
 * by itself over white, with a clickable "stage" under it.
 */
@RunWith(EmbedPdfTestRunner::class)
// Room for the page at 1 dp per point.
@Config(sdk = [35], qualifiers = "w700dp-h900dp")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class FormLayerTest {
    @get:Rule
    val compose = createAndroidComposeRule<ComponentActivity>()

    private class Form(
        val o: Opened,
        val form: FormCapability,
        val model: FormLayerModel,
        val info: PageInfo,
        val scope: CoroutineScope,
    ) {
        var drawnRevision by mutableLongStateOf(1L)
        var shown by mutableStateOf(true)
        var passesTouches by mutableStateOf(false)
        var stageTaps = 0
        var stagePresses = 0

        /** The touches a stage around the layer saw lift with nothing having taken them. */
        var stageFreeTaps = 0

        /** How long the last of [stageFreeTaps] lasted. */
        var stageTouchMillis = 0L
        var underPresses = 0

        /** What the layer's boxes asked of the model, with the field's name. */
        val calls = mutableListOf<Pair<FormLayerCall, String>>()

        fun destroy() {
            scope.cancel()
            o.destroy()
        }
    }

    /** [fixture] with the form plugin, read, and a model over it. */
    private fun form(annotation: Boolean = false, patch: FormFieldSettingsPatch? = null, fixture: String = "form_fields"): Form {
        val o = opened(ViewerConfig(interaction = true, annotation = if (annotation) "" else null, form = FormConfig()), fixture)
        val form = engine {
            val form = o.viewer.form(o.document)
            form.refresh()
            if (patch != null) form.updateSettings(FormSettingsPatch(fields = patch))
            form
        }
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main)
        return Form(o, form, FormLayerModel(form, null, scope), o.pages.first(), scope)
    }

    /** The page drawn at [scale] dp per PDF point, turned [rotation] degrees by the stage. */
    private fun visiblePage(info: PageInfo, rotation: Double = 0.0, scale: Double = 1.0): StageVisiblePage {
        val turned = rotation == 90.0 || rotation == 270.0
        val viewWidth = (if (turned) info.height else info.width) * scale
        val viewHeight = (if (turned) info.width else info.height) * scale
        return StageVisiblePage(
            page = info.page, pageIndex = info.index, x = 0.0, y = 0.0, width = viewWidth, height = viewHeight,
            rotation = rotation, contentScale = scale, screenX = 0.0, screenY = 0.0,
            transform = StagePageTransform(
                rotation = rotation, viewWidth = viewWidth, viewHeight = viewHeight, contentWidth = info.width,
                contentHeight = info.height, deviceWidth = viewWidth, deviceHeight = viewHeight, renderScale = scale,
                viewScale = scale, baseScale = scale, zoom = 1.0,
            ),
            visibleRect = Rect(0.0, 0.0, info.width, info.height),
        )
    }

    /**
     * Shows the layer over white at [scale] dp per point, the page turned
     * [rotation] degrees, with a clickable stage under it that counts the
     * taps it gets, and waits for the page's boxes. With [stageAround] the
     * stage is around the layer instead and takes nothing. With [under] a
     * sibling between the two counts the presses it gets, as `PdfReader`'s
     * text selection does. With [keyboard] the test shows and hides the
     * on-screen keyboard, with [setIme]. With [field] a text field of the
     * app's own sits over the page, at its foot.
     */
    private fun Form.show(
        scale: Double = 1.0,
        passesTouches: Boolean = false,
        stage: Boolean = true,
        stageAround: Boolean = false,
        under: Boolean = false,
        keyboard: Boolean = false,
        field: Boolean = false,
        rotation: Double = 0.0,
    ) {
        this.passesTouches = passesTouches
        if (keyboard) takeInsets()
        val page = visiblePage(info, rotation = rotation, scale = scale)
        val names = engine { form.fields().associate { it.fieldRef to it.name } }
        val record = { call: FormLayerCall, item: FormFillItem -> calls += call to names.getValue(item.fieldRef) }
        compose.setContent {
            // A stage around the layer, as `StageReader`'s gestures are, counts
            // every press, and the touches left to it.
            val around = if (stageAround) {
                Modifier.pointerInput(Unit) {
                    awaitEachGesture {
                        val down = awaitFirstDown(requireUnconsumed = false)
                        stagePresses++
                        waitForUpOrCancellation()?.let { up ->
                            stageFreeTaps++
                            stageTouchMillis = up.uptimeMillis - down.uptimeMillis
                        }
                    }
                }
            } else {
                Modifier
            }
            Box(Modifier.size(page.transform.viewWidth.dp, page.transform.viewHeight.dp).background(Color.White).testTag("page").then(around)) {
                if (stage && !stageAround) Box(Modifier.matchParentSize().clickable { stageTaps++ })
                if (under) {
                    Box(
                        Modifier.matchParentSize().pointerInput(Unit) {
                            awaitEachGesture {
                                awaitFirstDown(requireUnconsumed = false)
                                underPresses++
                            }
                        },
                    )
                }
                CompositionLocalProvider(LocalFormLayerCalls provides record) {
                    if (shown) FormLayer(model, page, info, drawnRevision, this@show.passesTouches, Modifier.fillMaxSize())
                }
                if (field) BasicTextField("", {}, Modifier.align(Alignment.BottomStart).size(100.dp, 30.dp).testTag("field"))
            }
        }
        // Each box describes itself, and nothing else here does.
        val boxes = SemanticsMatcher.keyIsDefined(SemanticsProperties.ContentDescription)
        compose.pumpUntil(message = { "the page's boxes don't show" }) {
            val items = model.items(info.page).value
            items.isNotEmpty() && compose.onAllNodes(boxes).fetchSemanticsNodes().size == items.size
        }
        // The layer's own load shows the boxes before it lends the form their
        // cursor targets. This one returns once those are lent.
        compose.onMain { model.load(info.page) }
    }

    /** The item of the field named [name] on page 0, as the model holds it now. */
    private fun Form.item(name: String): FormFillItem {
        val field = engine { form.fields().first { it.name == name } }
        return model.items(info.page).value.first { it.fieldRef == field.fieldRef }
    }

    private fun Form.value(item: FormFillItem): FormValueInput? = engine { form.value(item.fieldRef) }

    /** Clicks the text box labelled [label] and waits until its editor has the focus. */
    private fun openEditor(label: String): SemanticsNodeInteraction {
        compose.onNodeWithContentDescription(label).performClick()
        compose.pumpUntil(message = { "no editor for $label" }) { focused(label) }
        return compose.onNodeWithContentDescription(label)
    }

    /** The widgets the form says its cursor goes to from now on, `null` for none. */
    private fun Form.cursorMoves(): List<AnnotationRef?> {
        val moves = mutableListOf<AnnotationRef?>()
        scope.launch { form.observeEvents().collect { if (it is FormEventFocusChanged) moves += it.widget } }
        return moves
    }

    private fun Form.expectValue(expected: FormValueInput, item: FormFillItem) {
        compose.pumpUntil(message = { "value is ${value(item)}" }) { value(item) == expected }
    }

    /** The middle of [item]'s box in a drawn image of the page. */
    private fun Form.middle(item: FormFillItem, image: Bitmap): Offset =
        localRect(item.bounds, LocalSize(image.width.toFloat(), image.height.toFloat()), info.geometry).center

    /** Whether [image] holds ink inside [item]'s box, inset by 2 px so its edge is left out. */
    private fun Form.inkIn(item: FormFillItem, image: Bitmap): Boolean {
        val box = localRect(item.bounds, LocalSize(image.width.toFloat(), image.height.toFloat()), info.geometry)
        val inner = Bitmap.createBitmap(image, box.left.toInt() + 2, box.top.toInt() + 2, box.width.toInt() - 4, box.height.toInt() - 4)
        return inner.hasInk()
    }

    // Placement and tap areas, as `FormLayerTests` pins them.

    private fun turnedWidget() = FormFillItem(
        fieldRef = FormFieldRefObjectNumber(7u), annotObjectNumber = 8u, annotationRef = null,
        bounds = Rect(110.0, 40.0, 20.0, 40.0), frame = Rect(100.0, 50.0, 40.0, 20.0), rotation = 90.0,
        groupId = null, assignment = FormFieldAssignmentAnyone, canFill = true, yours = true, required = false,
        empty = true, purpose = null, format = null, placeholder = "Name", placeholderAlign = FormPlaceholderAlign.CENTER,
        hint = null, accent = null, lookJson = """{"border":null,"fontSize":24}""", disabled = false, label = "Name",
        control = FormFillControlText(value = "", multiline = false, password = false, maxLength = null, comb = false),
    )

    /** The plugin's `FORM_DEFAULTS.fields`. */
    private val settings = FormFieldSettings(
        border = null, background = "rgb(255 255 255 / 0.92)", color = "#1f2a44", tint = 0.16, tintColor = null,
        anyoneTintColor = "#0891b2", placeholder = "rgb(31 42 68 / 0.55)", required = null,
    )

    /**
     * A widget turned a quarter (`bounds` 20 wide and 40 tall hold its
     * frame, 40 wide and 20 tall) lays its control out in the frame, turned
     * with the widget and the page, and caps its placeholder by the frame's
     * height in dp.
     */
    @Test
    fun aTurnedWidgetLaysOutInItsFrame() {
        val info = PageInfo(page = PageRef(pageObjectNumber = 1u), index = 0u, width = 612.0, height = 792.0, rotation = 0u)
        val widget = turnedWidget()
        for (pageTurn in listOf(0.0, 90.0)) {
            val page = visiblePage(info, rotation = pageTurn, scale = 2.0)
            val frame = LocalSize(page.transform.viewWidth.toFloat(), page.transform.viewHeight.toFloat())
            val placement = formBoxPlacement(widget, page, info, frame)
            assertEquals(LocalSize(80f, 40f), placement.size)
            assertEquals((90 + pageTurn) % 360, placement.angle, 0.0)
            val bounds = localRect(widget.bounds, frame, page.geometry(info))
            assertEquals(bounds.center, placement.center)
            val chrome = formBoxChrome(widget, settings, placement)
            // 0.7 of the frame's 40 dp, where the bounds' 80 would allow the full 24 × 2.
            assertEquals(28f, chrome.placeholderSize, 0.0001f)
        }
    }

    /** The tap area of [placement], a box turned by a multiple of 90 degrees, in the layer. */
    private fun hitRect(placement: FormBoxPlacement, outset: LocalSize): LocalRect {
        val turned = Math.round(placement.angle).toInt() % 180 != 0
        val width = (if (turned) placement.size.height else placement.size.width) + 2 * (if (turned) outset.height else outset.width)
        val height = (if (turned) placement.size.width else placement.size.height) + 2 * (if (turned) outset.width else outset.height)
        return LocalRect(placement.center.x - width / 2, placement.center.y - height / 2, placement.center.x + width / 2, placement.center.y + height / 2)
    }

    private fun box(x: Float, y: Float, width: Float, height: Float, angle: Double = 0.0) =
        FormBoxPlacement(angle = angle, center = Offset(x, y), scale = 1f, size = LocalSize(width, height))

    /** A frame whose edges are too far away to hold any tap area back. */
    private val boundless = LocalSize(10_000f, 10_000f)

    /** A 13 dp checkbox takes a tap over 48 dp, centred on it. */
    @Test
    fun aSmallBoxAloneReachesTheMinimumTapSize() {
        assertEquals(listOf(LocalSize(17.5f, 17.5f)), formHitOutsets(listOf(box(50f, 50f, 13f, 13f)), boundless))
    }

    /** A box already 48 dp along a side reaches no further along it. */
    @Test
    fun aWideBoxGrowsOnlyAcross() {
        assertEquals(listOf(LocalSize(0f, 14f)), formHitOutsets(listOf(box(100f, 100f, 146f, 20f)), boundless))
    }

    /** Two radios 6 dp apart each reach half the gap, so their tap areas meet and never overlap. */
    @Test
    fun neighboursShareTheGapBetweenThem() {
        val red = box(56.5f, 50f, 13f, 13f)
        val blue = box(75.5f, 50f, 13f, 13f)
        val outsets = formHitOutsets(listOf(red, blue), boundless)
        assertEquals(listOf(LocalSize(3f, 3f), LocalSize(3f, 3f)), outsets)
        assertFalse(hitRect(red, outsets[0]).overlaps(hitRect(blue, outsets[1])))
    }

    /** A quarter-turned box grows along its own unturned sides: its unturned width runs down the layer. */
    @Test
    fun aTurnedBoxGrowsAlongItsOwnSides() {
        assertEquals(listOf(LocalSize(9f, 19f)), formHitOutsets(listOf(box(50f, 50f, 30f, 10f, angle = 90.0)), boundless))
    }

    /** Every box of the fixture's first page at the size a phone fits it to: no two tap areas overlap. */
    @Test
    fun theFixturesTapAreasNeverOverlap() {
        val f = form()
        try {
            compose.onMain { f.model.load(f.info.page) }
            val page = visiblePage(f.info, scale = 0.64)
            val frame = LocalSize(page.transform.viewWidth.toFloat(), page.transform.viewHeight.toFloat())
            val placements = f.model.items(f.info.page).value.map { formBoxPlacement(it, page, f.info, frame) }
            assertTrue(placements.size > 5)
            val outsets = formHitOutsets(placements, frame)
            val rects = placements.zip(outsets) { p, o -> hitRect(p, o) }
            for (i in rects.indices) {
                assertTrue(outsets[i].width >= 0 && outsets[i].height >= 0)
                for (j in i + 1 until rects.size) {
                    val overlap = rects[i].intersect(rects[j])
                    assertTrue("boxes $i and $j overlap", overlap.width <= 0.0001f || overlap.height <= 0.0001f)
                }
            }
        } finally {
            f.destroy()
        }
    }

    /** A box 2 dp from the page's left edge reaches 2 dp on every side. */
    @Test
    fun aBoxAtThePageEdgeStopsAtTheEdge() {
        assertEquals(listOf(LocalSize(2f, 2f)), formHitOutsets(listOf(box(7f, 100f, 10f, 10f)), LocalSize(300f, 300f)))
    }

    /** The right and bottom edges hold a box back as the left and top do. */
    @Test
    fun everyPageEdgeHoldsABoxBack() {
        val frame = LocalSize(300f, 200f)
        for (center in listOf(Offset(7f, 100f), Offset(293f, 100f), Offset(150f, 7f), Offset(150f, 193f))) {
            val outsets = formHitOutsets(listOf(box(center.x, center.y, 10f, 10f)), frame)
            assertEquals("box at $center", listOf(LocalSize(2f, 2f)), outsets)
        }
    }

    @Test
    fun aBoxFarFromTheEdgeKeepsTheMinimum() {
        assertEquals(listOf(LocalSize(19f, 19f)), formHitOutsets(listOf(box(150f, 150f, 10f, 10f)), LocalSize(300f, 300f)))
    }

    /** A box partly outside the page and one wider than it reach no further, and never shrink. */
    @Test
    fun aBoxPastThePageEdgeGetsNoOutset() {
        val frame = LocalSize(300f, 300f)
        assertEquals(listOf(LocalSize(0f, 0f)), formHitOutsets(listOf(box(2f, 100f, 10f, 10f)), frame))
        assertEquals(listOf(LocalSize(0f, 0f)), formHitOutsets(listOf(box(150f, 200f, 400f, 10f)), frame))
    }

    /**
     * A quarter-turned box is measured as it stands: 30 by 10 dp stand 10
     * wide, so the left side is 3 dp from the edge. Unturned, it would reach
     * past the edge.
     */
    @Test
    fun aQuarterTurnedBoxAtThePageEdgeStopsAtTheEdge() {
        val outset = formHitOutsets(listOf(box(8f, 100f, 30f, 10f, angle = 90.0)), LocalSize(300f, 300f)).single()
        assertEquals(3f, outset.width, 0.0001f)
        assertEquals(3f, outset.height, 0.0001f)
    }

    /**
     * A box turned 45 degrees reaches until its corner is at the edge, less
     * far than the gap: each dp it grows moves the corner by √2.
     */
    @Test
    fun aTiltedBoxAtThePageEdgeStopsAtTheEdge() {
        val outset = formHitOutsets(listOf(box(20f, 100f, 30f, 10f, angle = 45.0)), LocalSize(300f, 300f)).single()
        assertTrue("it reaches $outset", outset.width > 4)
        assertEquals(outset.width, outset.height, 0f)
        // Half the upright width of the box and its outsets: the corner's
        // distance from the middle, which is 20 dp from the edge.
        val corner = (15 + outset.width + 5 + outset.height) / sqrt(2f)
        assertEquals(20f, corner, 0.0001f)
    }

    /** A 10-point box, 4 points below the top of a 612 by 792 page. */
    private val topBox = turnedWidget().copy(
        bounds = Rect(300.0, 4.0, 10.0, 10.0), frame = Rect(300.0, 4.0, 10.0, 10.0), rotation = 0.0,
    )
    private val letter = PageInfo(page = PageRef(pageObjectNumber = 1u), index = 0u, width = 612.0, height = 792.0, rotation = 0u)

    /**
     * On a page turned a quarter the edges are the turned page's: a widget 4
     * points below the unturned top is 4 dp from the right edge, 792 dp
     * across.
     */
    @Test
    fun aTurnedPagesEdgesAreItsTurnedSides() {
        val frame = LocalSize(792f, 612f)
        val placement = formBoxPlacement(topBox, visiblePage(letter, rotation = 90.0), letter, frame)
        assertEquals(Offset(783f, 305f), placement.center)
        assertEquals(listOf(LocalSize(4f, 4f)), formHitOutsets(listOf(placement), frame))
    }

    /**
     * A layer with no bound on its height has a frame 0 high. Its boxes keep
     * their size and sit across the top, half above it, so that side can't
     * hold their tap areas back. The bounded width still does.
     */
    @Test
    fun aSideWithoutABoundHoldsNoBoxBack() {
        val frame = LocalSize(612f, 0f)
        val page = visiblePage(letter)
        val placement = formBoxPlacement(topBox, page, letter, frame)
        assertEquals(LocalSize(10f, 10f), placement.size)
        assertEquals(Offset(305f, 0f), placement.center)
        assertEquals(listOf(LocalSize(19f, 19f)), formHitOutsets(listOf(placement), frame))
        val atTheLeft = formBoxPlacement(topBox.copy(bounds = Rect(2.0, 4.0, 10.0, 10.0)), page, letter, frame)
        assertEquals(listOf(LocalSize(2f, 2f)), formHitOutsets(listOf(atTheLeft), frame))
        // Nor does a width without a bound.
        assertEquals(listOf(LocalSize(19f, 19f)), formHitOutsets(listOf(box(0f, 150f, 10f, 10f)), LocalSize(0f, 300f)))
    }

    /** Every tap area of the fixture's first page stays on the page, at the size a phone fits it to, upright and turned a quarter. */
    @Test
    fun theFixturesTapAreasStayOnThePage() {
        val f = form()
        try {
            compose.onMain { f.model.load(f.info.page) }
            for (pageTurn in listOf(0.0, 90.0)) {
                val page = visiblePage(f.info, rotation = pageTurn, scale = 0.64)
                val frame = LocalSize(page.transform.viewWidth.toFloat(), page.transform.viewHeight.toFloat())
                val placements = f.model.items(f.info.page).value.map { formBoxPlacement(it, page, f.info, frame) }
                assertTrue(placements.size > 5)
                placements.zip(formHitOutsets(placements, frame)) { p, o -> hitRect(p, o) }.forEachIndexed { index, rect ->
                    // A hair wider, for the rounding.
                    val inside = rect.left >= -0.0001f && rect.top >= -0.0001f &&
                        rect.right <= frame.width + 0.0001f && rect.bottom <= frame.height + 0.0001f
                    assertTrue("box $index reaches past the page turned $pageTurn: $rect", inside)
                }
            }
        } finally {
            f.destroy()
        }
    }

    // Input.

    @Test
    fun tappingACheckboxChecksIt() {
        val f = form()
        try {
            f.show()
            val box = f.item("subscribe")
            assertEquals(FormValueInputChecked(true), f.value(box))
            compose.onNodeWithContentDescription("subscribe").performClick()
            f.expectValue(FormValueInputChecked(false), box)
            compose.pumpUntil { (f.item("subscribe").control as com.embedpdf.FormFillControlToggle).checked.not() }
            compose.onNodeWithContentDescription("subscribe").performClick()
            f.expectValue(FormValueInputChecked(true), box)
        } finally {
            f.destroy()
        }
    }

    // What a tap asks of the model.

    /** A read-only checkbox takes a tap as a press, which runs its action and writes nothing. */
    @Test
    fun aDisabledBoxTakesATapAsAPress() {
        val f = form()
        try {
            engine { f.form.update(f.form.fields().first { it.name == "subscribe" }.fieldRef, FormFieldPatch(readOnly = true)) }
            f.show()
            val box = f.item("subscribe")
            assertTrue(box.disabled)
            compose.onNodeWithContentDescription("subscribe").performClick()
            compose.waitForIdle()
            assertEquals(listOf(FormLayerCall.PRESS to "subscribe"), f.calls)
            // A whole press of the same box, so the tap's is through too.
            compose.onMain { f.model.press(box) }
            assertEquals(FormValueInputChecked(true), f.value(box))
        } finally {
            f.destroy()
        }
    }

    @Test
    fun aTextTapFocusesAndPressesOnce() {
        val f = form()
        try {
            f.show()
            openEditor("Your full name")
            assertEquals(listOf(FormLayerCall.FOCUS to "billing.name", FormLayerCall.PRESS to "billing.name"), f.calls)
        } finally {
            f.destroy()
        }
    }

    @Test
    fun aComboOpensWithOnePress() {
        val f = form()
        try {
            f.show()
            openChoices("country", "Germany")
            assertEquals(listOf(FormLayerCall.PRESS to "country"), f.calls)
        } finally {
            f.destroy()
        }
    }

    @Test
    fun aListOpensWithOnePress() {
        val f = form()
        try {
            f.show()
            openChoices("languages", "Japanese")
            assertEquals(listOf(FormLayerCall.PRESS to "languages"), f.calls)
        } finally {
            f.destroy()
        }
    }

    /** In `SHOW` mode, here under the zoom tool, the boxes still show but a tap on one is the stage's. */
    @Test
    fun showModeTakesNoClicks() {
        val f = form()
        var observing: Job? = null
        try {
            observing = f.model.start()
            f.show()
            engine { f.o.viewer.interaction(f.o.document).activateTool(ToolId.ZOOM) }
            compose.pumpUntil { f.model.mode.value == FormLayerMode.SHOW }
            // Only the stage can be clicked.
            compose.onAllNodes(hasClickAction()).assertCountEquals(1)
            compose.onNodeWithContentDescription("subscribe").performClick()
            compose.waitForIdle()
            assertEquals(1, f.stageTaps)
            assertEquals(emptyList<Any>(), f.calls)
        } finally {
            observing?.cancel()
            f.destroy()
        }
    }

    /** On a page turned a quarter a box's tap area is as wide as the unturned one is high, about the turned widget's middle. */
    @Test
    fun aTurnedPageTurnsEachBox() {
        val f = form()
        try {
            // Small enough for the turned page's 792 points to fit the window.
            val scale = 0.8
            f.show(scale = scale, rotation = 90.0)
            val (placement, outset) = f.hitArea("billing.name", scale, rotation = 90.0)
            val page = visiblePage(f.info, rotation = 90.0, scale = scale)
            val frame = LocalSize(page.transform.viewWidth.toFloat(), page.transform.viewHeight.toFloat())
            val center = localRect(f.item("billing.name").bounds, frame, page.geometry(f.info)).center
            val shown = compose.onNodeWithContentDescription("Your full name").fetchSemanticsNode().boundsInRoot
            val density = compose.density.density
            assertEquals(placement.size.height + 2 * outset.height, shown.width / density, 1f)
            assertEquals(placement.size.width + 2 * outset.width, shown.height / density, 1f)
            assertEquals(center.x, shown.center.x / density, 1f)
            assertEquals(center.y, shown.center.y / density, 1f)
        } finally {
            f.destroy()
        }
    }

    /** [name]'s placement and tap outset on the page drawn at [scale] dp per point, turned [rotation] degrees. */
    private fun Form.hitArea(name: String, scale: Double, rotation: Double = 0.0): Pair<FormBoxPlacement, LocalSize> {
        val box = item(name)
        val page = visiblePage(info, rotation = rotation, scale = scale)
        val frame = LocalSize(page.transform.viewWidth.toFloat(), page.transform.viewHeight.toFloat())
        val items = model.items(info.page).value
        val placements = items.map { formBoxPlacement(it, page, info, frame) }
        val index = items.indexOfFirst { it.fieldRef == box.fieldRef }
        return placements[index] to formHitOutsets(placements, frame)[index]
    }

    /**
     * With nothing under the layer to take it, a tap past a small box's tap
     * area is still nobody's: Compose's own touch target expansion, which
     * would hand it to the nearest small box, is off inside the layer.
     */
    @Test
    fun aTapPastTheTapAreaIsNotTheBoxs() {
        val f = form()
        try {
            val scale = 360.0 / f.info.width
            f.show(scale = scale, stage = false, stageAround = true)
            val box = f.item("subscribe")
            val (placement, outset) = f.hitArea("subscribe", scale)
            val density = compose.density.density
            val past = Offset((placement.center.x + placement.size.width / 2 + outset.width + 4f) * density, placement.center.y * density)
            compose.onNodeWithTag("page").performTouchInput { click(past) }
            compose.waitForIdle()
            assertEquals(1, f.stageFreeTaps)
            assertEquals(emptyList<Any>(), f.calls)
            assertEquals(FormValueInputChecked(true), f.value(box))
        } finally {
            f.destroy()
        }
    }

    /**
     * The case that failed on iOS: a checkbox at the scale a phone fits the
     * page to is under 12 dp, and a tap beside it, inside its tap area,
     * checks it, and a tap past that area reaches the stage under the layer.
     */
    @Test
    fun aSmallBoxAtAFittedScaleTakesATapBesideIt() {
        val f = form()
        try {
            val scale = 360.0 / f.info.width
            f.show(scale = scale)
            val box = f.item("subscribe")
            val (placement, outset) = f.hitArea("subscribe", scale)
            assertTrue("box is ${placement.size}", placement.size.width < 12f)
            assertTrue("outset is $outset", outset.width > 3f)
            val density = compose.density.density
            // Inside the tap area, 1 dp short of its right side, outside the box.
            val beside = Offset((placement.center.x + placement.size.width / 2 + outset.width - 1f) * density, placement.center.y * density)
            compose.onNodeWithTag("page").performTouchInput { click(beside) }
            f.expectValue(FormValueInputChecked(false), box)
            assertEquals(0, f.stageTaps)
            // Past the tap area, still well inside Compose's 48 dp touch target.
            val past = Offset((placement.center.x + placement.size.width / 2 + outset.width + 4f) * density, placement.center.y * density)
            compose.onNodeWithTag("page").performTouchInput { click(past) }
            compose.waitForIdle()
            assertEquals(1, f.stageTaps)
            // The first tap's press, and no other.
            assertEquals(listOf(FormLayerCall.PRESS to "subscribe"), f.calls)
            assertEquals(FormValueInputChecked(false), f.value(box))
        } finally {
            f.destroy()
        }
    }

    /**
     * Checkboxes 20 points square that touch their neighbours get no tap
     * area past their sides. At the scale a phone fits the page to, each is
     * under 13 dp, and a tap at its middle still checks it, with no Compose
     * touch target expansion to hand the tap to a neighbour or the stage.
     */
    @Test
    fun abuttingBoxesAtAFittedScaleTakeATapAtTheirMiddle() {
        val f = form()
        try {
            engine {
                for (row in 0 until 3) {
                    for (column in 0 until 3) {
                        val bounds = Rect(x = 72.0 + 20 * column, y = 500.0 + 20 * row, width = 20.0, height = 20.0)
                        f.form.create(FormCreateFieldInput(FormFieldFamily.CHECKBOX, "grid_${row}_$column", f.info.page, bounds))
                    }
                }
            }
            val scale = 360.0 / f.info.width
            f.show(scale = scale)
            val density = compose.density.density
            for (name in listOf("grid_1_1", "grid_0_0", "grid_0_1", "grid_2_2")) {
                val box = f.item(name)
                val (placement, outset) = f.hitArea(name, scale)
                assertEquals(LocalSize(0f, 0f), outset)
                assertTrue("box is ${placement.size}", placement.size.width < 13f)
                val checked = f.value(box) == FormValueInputChecked(true)
                val middle = Offset(placement.center.x * density, placement.center.y * density)
                compose.onNodeWithTag("page").performTouchInput { click(middle) }
                f.expectValue(FormValueInputChecked(!checked), box)
            }
            assertEquals(0, f.stageTaps)
        } finally {
            f.destroy()
        }
    }

    @Test
    fun typingAndImeDoneCommitsText() {
        val f = form()
        try {
            f.show()
            val name = f.item("billing.name")
            val editor = openEditor("Your full name")
            editor.performTextClearance()
            editor.performTextInput("ACME")
            assertEquals("ACME", f.model.draft(name))
            editor.performImeAction()
            f.expectValue(FormValueInputValue("ACME"), name)
        } finally {
            f.destroy()
        }
    }

    /** Review Focus 1: with `passesTouches` the layer takes no tap; the stage under it does. */
    @Test
    fun passesTouchesLeavesTapsToTheStage() {
        val f = form()
        try {
            f.show(passesTouches = true)
            val box = f.item("subscribe")
            // Only the stage can be clicked.
            compose.onAllNodes(hasClickAction()).assertCountEquals(1)
            compose.onNodeWithContentDescription("subscribe").performClick()
            compose.waitForIdle()
            assertEquals(1, f.stageTaps)
            assertEquals(emptyList<Any>(), f.calls)
            assertEquals(FormValueInputChecked(true), f.value(box))
        } finally {
            f.destroy()
        }
    }

    /** Review Focus 3: text typed and never committed is written when the layer goes away. */
    @Test
    fun leavingThePageCommitsTheDraft() {
        val f = form()
        try {
            f.show()
            val name = f.item("billing.name")
            val editor = openEditor("Your full name")
            editor.performTextClearance()
            editor.performTextInput("Grace")
            assertEquals("Grace", f.model.draft(name))
            f.shown = false
            f.expectValue(FormValueInputValue("Grace"), name)
            assertNull(f.model.draft(name))
        } finally {
            f.destroy()
        }
    }

    /** Opens the `notes` editor, a multiline box with no IME action, and types [text] into it. */
    private fun Form.typeIntoNotes(text: String): FormFillItem {
        val notes = item("notes")
        openEditor("notes").performTextInput(text)
        assertEquals(text, model.draft(notes))
        return notes
    }

    /**
     * A tap on the page outside every box ends the edit: the multiline
     * draft is written and the editor closes. The stage around the layer
     * still gets the press. A tap inside the editor does not end it.
     */
    @Test
    fun aTapOutsideTheEditorCommitsAMultilineDraft() {
        val f = form()
        try {
            f.show(stageAround = true)
            val notes = f.typeIntoNotes("Line one")
            val density = compose.density.density
            val box = localRect(notes.bounds, LocalSize(f.info.width.toFloat(), f.info.height.toFloat()), f.info.geometry)
            compose.onNodeWithTag("page").performTouchInput { click(Offset(box.center.x * density, box.center.y * density)) }
            f.expectEditing(notes, "notes", "Line one")
            val presses = f.stagePresses
            // Far below every box on the page.
            compose.onNodeWithTag("page").performTouchInput { click(Offset(20f * density, 780f * density)) }
            f.expectValue(FormValueInputValue("Line one"), notes)
            assertEquals(presses + 1, f.stagePresses)
            compose.onAllNodes(isFocused()).assertCountEquals(0)
        } finally {
            f.destroy()
        }
    }

    /** Clear of every box and its tap area: the page's left margin, with 200 dp of page below it. */
    private val margin get() = Offset(20f, 560f) * compose.density.density

    /** The middle of [item]'s box on the page at 1 dp per point, in pixels. */
    private fun Form.onPage(item: FormFillItem): Offset =
        localRect(item.bounds, LocalSize(info.width.toFloat(), info.height.toFloat()), info.geometry).center * compose.density.density

    /** Once the layer has settled, the editor labelled [label] still has the focus and its [text]. */
    private fun Form.expectEditing(item: FormFillItem, label: String, text: String) {
        compose.waitForIdle()
        compose.onNodeWithContentDescription(label).assertIsFocused()
        assertEquals(text, model.draft(item))
    }

    /** The tap that ends the edit reaches the layer under the form layer, as a text selection there needs. */
    @Test
    fun aPressOutsideTheBoxesReachesTheLayerUnderIt() {
        val f = form()
        try {
            f.show(under = true)
            val notes = f.typeIntoNotes("x")
            val before = f.underPresses
            compose.onNodeWithTag("page").performTouchInput { click(margin) }
            compose.waitForIdle()
            assertEquals(before + 1, f.underPresses)
            f.expectValue(FormValueInputValue("x"), notes)
        } finally {
            f.destroy()
        }
    }

    /**
     * While an editor is open a press on it or on another box is the box's
     * alone, also right after a press outside them reached the layer under.
     */
    @Test
    fun aPressOnABoxDoesNotReachTheLayerUnderIt() {
        val f = form()
        try {
            f.show(under = true)
            val notes = f.typeIntoNotes("x")
            compose.onNodeWithTag("page").performTouchInput { longClick(margin) }
            compose.waitForIdle()
            assertEquals(1, f.underPresses)
            compose.onNodeWithTag("page").performTouchInput { click(f.onPage(notes)) }
            f.expectEditing(notes, "notes", "x")
            compose.onNodeWithTag("page").performTouchInput { click(f.onPage(f.item("subscribe"))) }
            f.expectValue(FormValueInputChecked(false), f.item("subscribe"))
            assertEquals(1, f.underPresses)
        } finally {
            f.destroy()
        }
    }

    /** The start of a scroll outside the boxes does not end the edit. */
    @Test
    fun aDragOutsideTheBoxesKeepsTheEdit() {
        val f = form()
        try {
            f.show(stageAround = true)
            val notes = f.typeIntoNotes("Still")
            compose.onNodeWithTag("page").performTouchInput { swipe(margin, margin + Offset(0f, 200f)) }
            f.expectEditing(notes, "notes", "Still")
            // Back where it began, it is a drag all the same.
            compose.onNodeWithTag("page").performTouchInput {
                down(margin)
                moveBy(Offset(0f, 100f))
                moveBy(Offset(0f, -100f))
                up()
            }
            f.expectEditing(notes, "notes", "Still")
        } finally {
            f.destroy()
        }
    }

    @Test
    fun aLongPressOutsideTheBoxesKeepsTheEdit() {
        val f = form()
        try {
            f.show(stageAround = true)
            val notes = f.typeIntoNotes("Still")
            compose.onNodeWithTag("page").performTouchInput { longClick(margin) }
            f.expectEditing(notes, "notes", "Still")
        } finally {
            f.destroy()
        }
    }

    /** Two fingers are no tap, wherever the first one is and whichever lifts first. */
    @Test
    fun aSecondFingerOutsideTheBoxesKeepsTheEdit() {
        val f = form()
        try {
            f.show(stageAround = true)
            val notes = f.typeIntoNotes("Still")
            val second = margin + Offset(0f, 100f)
            for (lifts in listOf(listOf(0, 1), listOf(1, 0))) {
                compose.onNodeWithTag("page").performTouchInput {
                    down(0, margin)
                    down(1, second)
                    lifts.forEach { up(it) }
                }
                f.expectEditing(notes, "notes", "Still")
            }
            // The first finger rests on a box, which the area outside never hears of.
            val box = f.onPage(f.item("subscribe"))
            compose.onNodeWithTag("page").performTouchInput {
                down(0, box)
                down(1, second)
                up(1)
            }
            f.expectEditing(notes, "notes", "Still")
            compose.onNodeWithTag("page").performTouchInput { cancel() }
        } finally {
            f.destroy()
        }
    }

    /** A press the system cancels is no tap, and the next tap still is. */
    @Test
    fun aCancelledPressOutsideTheBoxesKeepsTheEdit() {
        val f = form()
        try {
            f.show(stageAround = true)
            val notes = f.typeIntoNotes("Still")
            compose.onNodeWithTag("page").performTouchInput {
                down(margin)
                cancel()
            }
            f.expectEditing(notes, "notes", "Still")
            compose.onNodeWithTag("page").performTouchInput { click(margin) }
            f.expectValue(FormValueInputValue("Still"), notes)
        } finally {
            f.destroy()
        }
    }

    /**
     * A press outside the boxes that began before the form's cursor opened
     * an editor, or while another box's was open, does not end the new edit
     * when it lifts.
     */
    @Test
    fun aPressOlderThanTheEditDoesNotEndIt() {
        val f = form(annotation = true)
        var observing: Job? = null
        try {
            observing = f.model.start()
            f.show(stageAround = true)
            for ((name, label) in listOf("notes" to "notes", "billing.name" to "Your full name")) {
                val item = f.item(name)
                compose.onNodeWithTag("page").performTouchInput { down(margin) }
                assertTrue(compose.onMain { f.model.focus(item) })
                val editor = hasContentDescription(label) and isFocused()
                compose.pumpUntil(message = { "no editor for $name" }) { compose.onAllNodes(editor).fetchSemanticsNodes().isNotEmpty() }
                val taps = f.stageFreeTaps
                var longPress = 0L
                compose.onNodeWithTag("page").performTouchInput {
                    longPress = viewConfiguration.longPressTimeoutMillis
                    up()
                }
                compose.waitForIdle()
                // Short enough for a tap, so its length is not what keeps the edit.
                assertEquals(taps + 1, f.stageFreeTaps)
                assertTrue("the touch took ${f.stageTouchMillis} ms", f.stageTouchMillis < longPress)
                compose.onNodeWithContentDescription(label).assertIsFocused()
            }
        } finally {
            observing?.cancel()
            f.destroy()
        }
    }

    /** A mouse click outside the boxes ends the edit; its wheel does not. */
    @OptIn(ExperimentalTestApi::class)
    @Test
    fun aMouseClickOutsideTheBoxesEndsTheEditAndAWheelDoesNot() {
        val f = form()
        try {
            f.show(stageAround = true)
            val notes = f.typeIntoNotes("Still")
            compose.onNodeWithTag("page").performMouseInput {
                moveTo(margin)
                scroll(3f)
            }
            f.expectEditing(notes, "notes", "Still")
            compose.onNodeWithTag("page").performMouseInput { click(margin) }
            f.expectValue(FormValueInputValue("Still"), notes)
            compose.onAllNodes(isFocused()).assertCountEquals(0)
        } finally {
            f.destroy()
        }
    }

    /**
     * At the scale a phone fits the page to, a tap above a small box's
     * editor, inside the box's tap area, is the box's: the edit goes on and
     * the stage gets nothing.
     */
    @Test
    fun aTapBesideASmallEditorKeepsTheEdit() {
        val f = form()
        try {
            val scale = 360.0 / f.info.width
            f.show(scale = scale, stageAround = true, under = true)
            val (placement, outset) = f.hitArea("billing.name", scale)
            assertTrue("outset is $outset", outset.height > 2f)
            compose.onNodeWithContentDescription("Your full name").performClick()
            compose.waitForIdle()
            val editor = compose.onNodeWithContentDescription("Your full name")
            editor.assertIsFocused()
            // 1 dp inside the tap area's top, above the box.
            val beside = Offset(placement.center.x, placement.center.y - placement.size.height / 2 - outset.height + 1f)
            compose.onNodeWithTag("page").performTouchInput { click(beside * density) }
            compose.waitForIdle()
            editor.assertIsFocused()
            assertEquals(0, f.stageFreeTaps)
            assertEquals(0, f.underPresses)
        } finally {
            f.destroy()
        }
    }

    /** Input turning off while an editor is open (here `passesTouches`) commits its draft and closes it. */
    @Test
    fun inputTurningOffCommitsTheOpenEditor() {
        val f = form()
        try {
            f.show()
            val notes = f.typeIntoNotes("Kept")
            f.passesTouches = true
            f.expectValue(FormValueInputValue("Kept"), notes)
            compose.onAllNodes(isFocused()).assertCountEquals(0)
            compose.onAllNodes(hasClickAction()).assertCountEquals(1)
        } finally {
            f.destroy()
        }
    }

    // The on-screen keyboard.

    /** Lets the window's insets reach Compose, for [setIme]. Call it before the content is set. */
    private fun takeInsets() = compose.runOnUiThread { WindowCompat.setDecorFitsSystemWindows(compose.activity.window, false) }

    /** Tells the window the on-screen keyboard shows or hides, and lets the layer see it. */
    private fun setIme(visible: Boolean) {
        compose.runOnIdle {
            val ime = WindowInsetsCompat.Type.ime()
            ViewCompat.dispatchApplyWindowInsets(
                compose.activity.window.decorView,
                WindowInsetsCompat.Builder()
                    .setInsets(ime, if (visible) Insets.of(0, 0, 0, 600) else Insets.NONE)
                    .setVisible(ime, visible)
                    .build(),
            )
        }
        compose.waitForIdle()
    }

    /** [setIme] reaches Compose, which the tests of the keyboard below stand on. */
    @OptIn(ExperimentalLayoutApi::class)
    @Test
    fun theTestCanShowAndHideTheKeyboard() {
        takeInsets()
        var shows: Boolean? = null
        compose.setContent { shows = WindowInsets.isImeVisible }
        compose.waitForIdle()
        assertEquals(false, shows)
        setIme(true)
        assertEquals(true, shows)
        setIme(false)
        assertEquals(false, shows)
    }

    /**
     * Lets [millis] of the layer's own waits pass. A composition's effects
     * wait on Compose's test clock, which `pumpFor` does not move.
     */
    private fun waitOut(millis: Long) {
        compose.mainClock.advanceTimeBy(millis)
        compose.waitForIdle()
    }

    /** The keyboard going away and staying away ends the edit: the text is written and the editor closes. */
    @Test
    fun theKeyboardHidingEndsTheEdit() {
        val f = form()
        try {
            f.show(keyboard = true)
            val notes = f.typeIntoNotes("Hidden")
            setIme(true)
            setIme(false)
            waitOut(100)
            f.expectEditing(notes, "notes", "Hidden")
            waitOut(FORM_KEYBOARD_SETTLE_MS - 50)
            f.expectValue(FormValueInputValue("Hidden"), notes)
            compose.onAllNodes(isFocused()).assertCountEquals(0)
        } finally {
            f.destroy()
        }
    }

    /** A keyboard that hides and is back within the wait does not end the edit. */
    @Test
    fun aKeyboardFlickerKeepsTheEdit() {
        val f = form()
        try {
            f.show(keyboard = true)
            val notes = f.typeIntoNotes("Flicker")
            setIme(true)
            setIme(false)
            waitOut(100)
            f.expectEditing(notes, "notes", "Flicker")
            setIme(true)
            waitOut(FORM_KEYBOARD_SETTLE_MS + 50)
            f.expectEditing(notes, "notes", "Flicker")
        } finally {
            f.destroy()
        }
    }

    /** A hide after a flicker still ends the edit, after a wait of its own. */
    @Test
    fun theKeyboardHidingAfterAFlickerEndsTheEdit() {
        val f = form()
        try {
            f.show(keyboard = true)
            val notes = f.typeIntoNotes("Twice")
            setIme(true)
            setIme(false)
            waitOut(150)
            setIme(true)
            setIme(false)
            waitOut(150)
            f.expectEditing(notes, "notes", "Twice")
            waitOut(150)
            f.expectValue(FormValueInputValue("Twice"), notes)
            compose.onAllNodes(isFocused()).assertCountEquals(0)
        } finally {
            f.destroy()
        }
    }

    /**
     * An editor opened with the keyboard up, from another editor, stays open
     * when the keyboard flickers, and ends when the keyboard hides for good.
     */
    @Test
    fun aKeyboardFlickerBetweenEditorsKeepsTheNewEdit() {
        val f = form()
        try {
            f.show(keyboard = true)
            val notes = f.typeIntoNotes("First")
            setIme(true)
            compose.onNodeWithContentDescription("Your full name").performClick()
            compose.pumpUntil { focused("Your full name") }
            setIme(false)
            waitOut(100)
            setIme(true)
            waitOut(FORM_KEYBOARD_SETTLE_MS + 50)
            compose.onNodeWithContentDescription("Your full name").assertIsFocused()
            f.expectValue(FormValueInputValue("First"), notes)
            setIme(false)
            waitOut(FORM_KEYBOARD_SETTLE_MS + 50)
            compose.onAllNodes(isFocused()).assertCountEquals(0)
        } finally {
            f.destroy()
        }
    }

    /**
     * An edit that ends another way while the layer waits for the keyboard,
     * by a tap outside, a tap on the next box, Next, the input turning off
     * or the page leaving, takes its wait with it: the edit opened after it
     * stays.
     */
    @Test
    fun aHiddenKeyboardDoesNotEndALaterEdit() {
        val f = form(annotation = true)
        var observing: Job? = null
        val name = hasContentDescription("Your full name") and hasClickAction()
        val ways = listOf<Pair<String, () -> Unit>>(
            "tap outside" to { compose.onNodeWithTag("page").performTouchInput { click(margin) } },
            "tap on the next box" to { },
            "Next" to {
                val actions = compose.onNodeWithContentDescription("notes").fetchSemanticsNode().config[SemanticsActions.CustomActions]
                compose.runOnIdle { actions.first { it.label == "Next field" }.action() }
                compose.pumpUntil(message = { "Next didn't open quantity" }) { focused("quantity") }
            },
            "input off" to { f.turnInputOffAndOn() },
            "page leaving" to {
                f.shown = false
                compose.pumpUntilGone(name)
                f.shown = true
                compose.pumpUntil(message = { "the page isn't back" }) { compose.onAllNodes(name).fetchSemanticsNodes().isNotEmpty() }
            },
        )
        try {
            observing = f.model.start()
            f.show(keyboard = true)
            for ((way, end) in ways) {
                compose.onNodeWithContentDescription("notes").performClick()
                compose.pumpUntil(message = { "$way: notes didn't open" }) { focused("notes") }
                setIme(true)
                setIme(false)
                waitOut(100)
                assertTrue("$way: the edit ended before the wait was over", focused("notes"))
                end()
                compose.onNodeWithContentDescription("Your full name").performClick()
                waitOut(FORM_KEYBOARD_SETTLE_MS + 50)
                assertTrue("$way: the later edit ended", focused("Your full name"))
            }
        } finally {
            observing?.cancel()
            f.destroy()
        }
    }

    /**
     * The keyboard hides after the editor that had it is gone. The next
     * editor doesn't take the keyboard it last had for one that just hid.
     */
    @Test
    fun aKeyboardThatHidWithNoEditorDoesNotEndTheNextEdit() {
        val f = form()
        try {
            f.show(keyboard = true)
            f.typeIntoNotes("First")
            setIme(true)
            compose.onNodeWithTag("page").performTouchInput { click(margin) }
            compose.pumpUntilGone(isFocused())
            setIme(false)
            compose.onNodeWithContentDescription("Your full name").performClick()
            compose.pumpUntil { focused("Your full name") }
            waitOut(FORM_KEYBOARD_SETTLE_MS + 50)
            assertTrue("the next edit ended", focused("Your full name"))
        } finally {
            f.destroy()
        }
    }

    /** The same with the layer gone while the keyboard hides, as when its page scrolls away and comes back. */
    @Test
    fun aKeyboardThatHidWithNoLayerDoesNotEndTheNextEdit() {
        val f = form()
        val name = hasContentDescription("Your full name") and hasClickAction()
        try {
            f.show(keyboard = true)
            f.typeIntoNotes("First")
            setIme(true)
            f.shown = false
            compose.pumpUntilGone(name)
            setIme(false)
            f.shown = true
            compose.pumpUntil(message = { "the page isn't back" }) { compose.onAllNodes(name).fetchSemanticsNodes().isNotEmpty() }
            compose.onNode(name).performClick()
            compose.pumpUntil { focused("Your full name") }
            waitOut(FORM_KEYBOARD_SETTLE_MS + 50)
            assertTrue("the next edit ended", focused("Your full name"))
        } finally {
            f.destroy()
        }
    }

    /**
     * The focus moves to a field of the app's own just before the wait is
     * over, and the wait ends before the next frame takes the editor away:
     * the field keeps the focus.
     */
    @Test
    fun aHiddenKeyboardLeavesAnotherFieldsFocus() {
        val f = form()
        try {
            f.show(keyboard = true, field = true)
            f.typeIntoNotes("Moved on")
            setIme(true)
            compose.mainClock.autoAdvance = false
            setIme(false)
            // The frame that starts the wait. It ends between two frames, which are 16 ms apart.
            compose.mainClock.advanceTimeByFrame()
            compose.mainClock.advanceTimeBy(FORM_KEYBOARD_SETTLE_MS - 4, ignoreFrameDuration = true)
            assertTrue("the edit ended before the wait was over", focused("notes"))
            compose.onNodeWithTag("field").performSemanticsAction(SemanticsActions.RequestFocus)
            compose.onNodeWithTag("field").assertIsFocused()
            compose.mainClock.advanceTimeBy(8, ignoreFrameDuration = true)
            compose.mainClock.autoAdvance = true
            compose.waitForIdle()
            compose.onNodeWithTag("field").assertIsFocused()
        } finally {
            f.destroy()
        }
    }

    /** Whether the editor labelled [label] has the focus. */
    private fun focused(label: String): Boolean =
        compose.onAllNodes(hasContentDescription(label) and isFocused()).fetchSemanticsNodes().isNotEmpty()

    /**
     * A tool picked mid-edit (here the zoom tool) turns the mode to `SHOW`,
     * which closes the editor; the text typed before still lands.
     */
    @Test
    fun pickingAToolMidEditCommitsTheDraft() {
        val f = form()
        var observing: Job? = null
        try {
            observing = f.model.start()
            f.show()
            val notes = f.typeIntoNotes("Before the tool")
            engine { f.o.viewer.interaction(f.o.document).activateTool(ToolId.ZOOM) }
            compose.pumpUntil { f.model.mode.value == FormLayerMode.SHOW }
            f.expectValue(FormValueInputValue("Before the tool"), notes)
            assertNull(f.model.draft(notes))
            compose.onAllNodes(isFocused()).assertCountEquals(0)
        } finally {
            observing?.cancel()
            f.destroy()
        }
    }

    @Test
    fun aDropdownSelectsAnOption() {
        val f = form()
        try {
            f.show()
            val country = f.item("country")
            openChoices("country", "Germany")
            compose.onNodeWithText("Germany").performClick()
            f.expectValue(FormValueInputValue("DE"), country)
        } finally {
            f.destroy()
        }
    }

    @Test
    fun aListBoxWritesItsChoicesOnDone() {
        val f = form()
        try {
            f.show()
            val languages = f.item("languages")
            openChoices("languages", "Japanese")
            compose.onNodeWithText("Japanese").performClick()
            compose.onNodeWithText("Done").performClick()
            f.expectValue(FormValueInputSelectedValues(listOf("en", "fr", "ja")), languages)
        } finally {
            f.destroy()
        }
    }

    /** Taps the choice box [name] and waits until its menu or dialog shows [option]. */
    private fun openChoices(name: String, option: String) {
        compose.onNodeWithContentDescription(name).performClick()
        compose.pumpUntil(message = { "$name shows no $option" }) {
            compose.onAllNodes(hasText(option)).fetchSemanticsNodes().isNotEmpty()
        }
    }

    /** Turns the layer's input off, waits until no box takes a tap, and turns it on again. */
    private fun Form.turnInputOffAndOn() {
        val box = hasContentDescription("subscribe") and hasClickAction()
        passesTouches = true
        compose.pumpUntilGone(box)
        passesTouches = false
        compose.pumpUntil(message = { "the boxes take no tap again" }) { compose.onAllNodes(box).fetchSemanticsNodes().isNotEmpty() }
        compose.waitForIdle()
    }

    /** A dropdown's menu that input turning off closed does not open by itself when input is back. */
    @Test
    fun aMenuClosedByInputTurningOffStaysClosed() {
        val f = form()
        try {
            f.show()
            openChoices("country", "Germany")
            f.turnInputOffAndOn()
            compose.onAllNodes(hasText("Germany")).assertCountEquals(0)
        } finally {
            f.destroy()
        }
    }

    /** A list box's dialog that input turning off closed does not open by itself when input is back. */
    @Test
    fun aListClosedByInputTurningOffStaysClosed() {
        val f = form()
        try {
            f.show()
            openChoices("languages", "Japanese")
            f.turnInputOffAndOn()
            compose.onAllNodes(hasText("Japanese")).assertCountEquals(0)
        } finally {
            f.destroy()
        }
    }

    /** An editor that input turning off closed, its text written, takes no focus when input is back. */
    @Test
    fun anEditorClosedByInputTurningOffStaysClosed() {
        val f = form()
        try {
            f.show()
            val notes = f.typeIntoNotes("Kept")
            f.turnInputOffAndOn()
            f.expectValue(FormValueInputValue("Kept"), notes)
            compose.onAllNodes(isFocused()).assertCountEquals(0)
        } finally {
            f.destroy()
        }
    }

    /** The layer turns touch target expansion off for its boxes, not for the dialog and the menu they open. */
    @Test
    fun popupsKeepTheMinimumTouchTarget() {
        val f = form()
        try {
            f.show()
            val minimum = 48 * compose.density.density
            openChoices("languages", "Japanese")
            val done = compose.onNode(hasText("Done") and hasClickAction()).fetchSemanticsNode().touchBoundsInRoot
            assertTrue("Done takes a touch over $done", done.height >= minimum)
            compose.onNodeWithText("Cancel").performClick()
            compose.pumpUntilGone(hasText("Japanese"))
            openChoices("country", "Germany")
            // A menu's item is 48 dp high by itself, so its size says nothing.
            val germany = compose.onNode(hasText("Germany") and hasClickAction()).fetchSemanticsNode()
            assertEquals(DpSize(48.dp, 48.dp), germany.layoutInfo.viewConfiguration.minimumTouchTargetSize)
            val country = compose.onNodeWithContentDescription("country").fetchSemanticsNode()
            assertEquals(DpSize.Zero, country.layoutInfo.viewConfiguration.minimumTouchTargetSize)
        } finally {
            f.destroy()
        }
    }

    /**
     * When the form's cursor moves to another text box on the page, the
     * layer commits the open editor's text and opens the new box's editor
     * with the focus. A widget has its `annotationRef`, which the cursor
     * names, with the annotation plugin.
     */
    @Test
    fun theLayerFollowsTheFormsCursor() {
        val f = form(annotation = true)
        var observing: Job? = null
        try {
            observing = f.model.start()
            f.show()
            val name = f.item("billing.name")
            val notes = f.item("notes")
            val editor = openEditor("Your full name")
            editor.performTextClearance()
            editor.performTextInput("Ada")
            assertTrue(compose.onMain { f.model.focus(notes) })
            compose.pumpUntil(message = { "cursor is ${f.model.focusedWidget.value}" }) { f.model.focusedWidget.value == notes.annotationRef }
            f.expectValue(FormValueInputValue("Ada"), name)
            compose.pumpUntil(message = { "no editor for notes" }) { focused("notes") }
        } finally {
            observing?.cancel()
            f.destroy()
        }
    }

    /**
     * Under the pan tool the mode stays `FILL` but the layer takes no touch
     * (`passesTouches`), so no editor opens for a box the app moves the
     * cursor into. The layer gives the box back, and back on the default
     * tool the same move opens its editor.
     */
    @Test
    fun aCursorMoveUnderThePanToolReleasesTheBox() {
        val f = form(annotation = true)
        var observing: Job? = null
        try {
            observing = f.model.start()
            val interaction = engine { f.o.viewer.interaction(f.o.document).apply { activateTool(ToolId.PAN) } }
            f.show(passesTouches = true)
            val notes = f.item("notes")
            val cursor = mutableListOf<AnnotationRef?>()
            f.scope.launch { f.model.focusedWidget.collect { cursor += it } }
            assertTrue(compose.onMain { f.model.focus(notes) })
            compose.pumpUntil(message = { "cursor went $cursor" }) { cursor == listOf(null, notes.annotationRef, null) }
            assertEquals(FormLayerMode.FILL, f.model.mode.value)
            compose.onAllNodes(isFocused()).assertCountEquals(0)

            engine { interaction.activateDefaultTool() }
            f.passesTouches = false
            val box = hasContentDescription("notes") and hasClickAction()
            compose.pumpUntil(message = { "the box takes no tap" }) { compose.onAllNodes(box).fetchSemanticsNodes().isNotEmpty() }
            assertTrue(compose.onMain { f.model.focus(notes) })
            compose.pumpUntil(message = { "cursor went $cursor" }) { f.model.focusedWidget.value == notes.annotationRef }
            compose.pumpUntil(message = { "no editor for notes" }) { focused("notes") }
        } finally {
            observing?.cancel()
            f.destroy()
        }
    }

    /**
     * The keyboard's Next in "Your full name" moves the cursor to the field
     * after it in the document's order, the multiline `notes`: its editor
     * opens and keeps the focus, and the name's text commits.
     */
    @Test
    fun imeNextMovesTheCursorToTheNextTextBox() {
        val f = form(annotation = true)
        var observing: Job? = null
        try {
            observing = f.model.start()
            f.show()
            val name = f.item("billing.name")
            val notes = f.item("notes")
            val moves = f.cursorMoves()
            val editor = openEditor("Your full name")
            editor.performTextClearance()
            editor.performTextInput("Ada")
            editor.performImeAction()
            compose.pumpUntil(message = { "cursor is ${f.model.focusedWidget.value}" }) { f.model.focusedWidget.value == notes.annotationRef }
            f.expectValue(FormValueInputValue("Ada"), name)
            // The form has dropped the name's cursor and taken the notes' by then.
            compose.pumpUntil(message = { "the form's cursor went $moves" }) { moves.lastOrNull() == notes.annotationRef }
            compose.pumpUntil(message = { "no editor for notes" }) { focused("notes") }
            assertEquals(notes.annotationRef, f.model.focusedWidget.value)
        } finally {
            observing?.cancel()
            f.destroy()
        }
    }

    /**
     * Next from the multiline `notes` (its accessibility action: the
     * keyboard of a multiline box has no Next) passes over the checkbox,
     * the radios, the choice boxes and the button: the `quantity` editor
     * takes the focus.
     */
    @Test
    fun nextFromNotesSkipsToTheNextTextBox() {
        val f = form(annotation = true)
        var observing: Job? = null
        try {
            observing = f.model.start()
            f.show()
            val notes = f.item("notes")
            val quantity = f.item("quantity")
            val moves = f.cursorMoves()
            val editor = openEditor("notes")
            compose.pumpUntil(message = { "cursor is ${f.model.focusedWidget.value}" }) { f.model.focusedWidget.value == notes.annotationRef }
            val next = editor.fetchSemanticsNode().config[SemanticsActions.CustomActions].first { it.label == "Next field" }
            compose.runOnIdle { next.action() }
            compose.pumpUntil(message = { "cursor is ${f.model.focusedWidget.value}" }) { f.model.focusedWidget.value == quantity.annotationRef }
            compose.pumpUntil(message = { "the form's cursor went $moves" }) { moves.lastOrNull() == quantity.annotationRef }
            compose.pumpUntil(message = { "no editor for quantity" }) { focused("quantity") }
        } finally {
            observing?.cancel()
            f.destroy()
        }
    }

    // Where the cursor is when a box or the input goes away, and what the form hears of it.

    /**
     * Sets one of the model's hooks, `cursorCall`, `cursorHop` or
     * `draftWrite`. They are internal to the models module, so this goes
     * through the setter's JVM name.
     */
    private fun Form.hook(name: String, hook: Any?) {
        val setter = "set" + name.replaceFirstChar { it.uppercase() }
        val method = FormLayerModel::class.java.methods.firstOrNull { it.name.substringBefore('$') == setter }
        checkNotNull(method) { "FormLayerModel has no hook named $name" }.invoke(model, hook)
    }

    /**
     * Records what the model tells the form about the cursor, as `focus` or
     * `blur` and the field's name. A call [holds] names waits for [gate],
     * once; its name shows in [waiting] then.
     */
    private class Told {
        val calls = mutableListOf<String>()
        var holds: String? = null
        var waiting: String? = null
        var gate = CompletableDeferred<Unit>()
    }

    private fun Form.told(): Told {
        val told = Told()
        val names = model.items(info.page).value.associate { item ->
            item.annotationRef to engine { form.fields() }.first { it.fieldRef == item.fieldRef }.name
        }
        val hook: suspend (FormWidgetEvent, AnnotationRef) -> Unit = { event, widget ->
            val call = "${event.name.lowercase()} ${names[widget]}"
            if (call == told.holds) {
                told.holds = null
                told.waiting = call
                told.gate.await()
            }
            told.calls += call
        }
        hook("cursorCall", hook)
        return told
    }

    /** Asks the form to move the cursor into [item]'s box, and waits until its editor, labelled [label], has the focus. */
    private fun Form.moveInto(item: FormFillItem, label: String) {
        assertTrue(compose.onMain { model.focus(item) })
        compose.pumpUntil(message = { "no editor for $label" }) { focused(label) }
    }

    private fun Told.expect(vararg expected: String) {
        compose.pumpUntil(message = { "told $calls" }) { calls.size >= expected.size }
        compose.waitForIdle()
        assertEquals(expected.toList(), calls)
    }

    /** Runs what waits on the main thread and the engine, and no frame of Compose's, until [condition] holds. */
    private fun withoutAFrame(condition: () -> Boolean) {
        val deadline = System.nanoTime() + 20_000_000_000
        while (!condition()) {
            check(System.nanoTime() < deadline) { "condition not met within a frame" }
            Thread.sleep(5)
            shadowOf(Looper.getMainLooper()).idle()
        }
    }

    /**
     * The editor opens in one box, moves to the next, and its page goes
     * away: the form hears of each step once, in order. Back on screen, the
     * box the cursor was in opens its editor again.
     */
    @Test
    fun theLayerTellsTheFormOfEachCursorMoveOnce() {
        val f = form(annotation = true)
        var observing: Job? = null
        try {
            observing = f.model.start()
            f.show()
            val told = f.told()
            val notes = f.item("notes")
            f.moveInto(f.item("billing.name"), "Your full name")
            f.moveInto(notes, "notes")
            told.expect("focus billing.name", "blur billing.name", "focus notes")
            f.shown = false
            told.expect("focus billing.name", "blur billing.name", "focus notes", "blur notes")
            assertNull(f.model.focusedWidget.value)
            f.shown = true
            compose.pumpUntil(message = { "the page isn't back" }) { f.model.items(f.info.page).value.isNotEmpty() }
            // Returns once the targets are lent.
            compose.onMain { f.model.load(f.info.page) }
            f.moveInto(notes, "notes")
            told.expect("focus billing.name", "blur billing.name", "focus notes", "blur notes", "focus notes")
        } finally {
            observing?.cancel()
            f.destroy()
        }
    }

    /**
     * The cursor goes from the name to the notes and back while the form is
     * still being told that it left the name. The form hears of every move
     * in the order the view made them, and ends where the cursor is.
     */
    @Test
    fun aCursorSentBackWhileTheFormIsBusyEndsWhereTheViewHasIt() {
        val f = form(annotation = true)
        var observing: Job? = null
        try {
            observing = f.model.start()
            f.show()
            val told = f.told()
            val name = f.item("billing.name")
            f.moveInto(name, "Your full name")
            told.expect("focus billing.name")
            told.holds = "blur billing.name"
            f.moveInto(f.item("notes"), "notes")
            compose.pumpUntil(message = { "told ${told.calls}" }) { told.waiting != null }
            f.moveInto(name, "Your full name")
            told.gate.complete(Unit)
            told.expect("focus billing.name", "blur billing.name", "focus notes", "blur notes", "focus billing.name")
            compose.pumpUntil(message = { "the form's cursor is elsewhere" }) { engine { f.form.focusedField() }?.fieldRef == name.fieldRef }
            assertTrue(focused("Your full name"))
            assertEquals(name.annotationRef, f.model.focusedWidget.value)
        } finally {
            observing?.cancel()
            f.destroy()
        }
    }

    /**
     * Types in "Your full name" and ends the edit with a tap outside, with
     * the write of the text held until the gate this returns completes.
     */
    private fun Form.typeAndLeave(): CompletableDeferred<Unit> {
        val gate = CompletableDeferred<Unit>()
        val hold: suspend () -> Unit = { gate.await() }
        hook("draftWrite", hold)
        val name = item("billing.name")
        moveInto(name, "Your full name")
        compose.onNodeWithContentDescription("Your full name").performTextInput("Typed")
        compose.onNodeWithTag("page").performTouchInput { click(margin) }
        compose.pumpUntilGone(isFocused())
        assertNull(model.draft(name))
        return gate
    }

    /** The box is asked for while the text typed in it is still being written. */
    @Test
    fun aBoxAskedForAgainDuringItsWriteOpensItsEditor() {
        val f = form(annotation = true)
        var observing: Job? = null
        try {
            observing = f.model.start()
            f.show()
            val told = f.told()
            val name = f.item("billing.name")
            val gate = f.typeAndLeave()
            f.moveInto(name, "Your full name")
            assertEquals(listOf("focus billing.name"), told.calls)
            gate.complete(Unit)
            told.expect("focus billing.name", "blur billing.name", "focus billing.name")
            assertTrue(focused("Your full name"))
            assertEquals(name.annotationRef, f.model.focusedWidget.value)
        } finally {
            observing?.cancel()
            f.destroy()
        }
    }

    /**
     * The editor loses the focus and its box is asked for again before
     * Compose draws another frame: `focusedWidget` goes to `null` and back
     * between two compositions, which see no change.
     */
    @Test
    fun aBoxAskedForAgainWithinAFrameOpensItsEditor() {
        val f = form(annotation = true)
        var observing: Job? = null
        try {
            observing = f.model.start()
            f.show()
            val told = f.told()
            val name = f.item("billing.name")
            f.moveInto(name, "Your full name")
            told.expect("focus billing.name")
            val done = compose.onNodeWithContentDescription("Your full name")
                .fetchSemanticsNode().config[SemanticsActions.CustomActions].first { it.label == "Done" }
            val cursor = mutableListOf<AnnotationRef?>()
            f.scope.launch(Dispatchers.Unconfined) { f.model.focusedWidget.collect { cursor += it } }
            compose.mainClock.autoAdvance = false
            compose.runOnUiThread { done.action() }
            f.scope.launch { f.model.focus(name) }
            withoutAFrame { cursor.size >= 3 }
            assertEquals(listOf(name.annotationRef, null, name.annotationRef), cursor)
            compose.mainClock.autoAdvance = true
            compose.pumpUntil(message = { "no editor opened" }) { focused("Your full name") }
            told.expect("focus billing.name", "blur billing.name", "focus billing.name")
            assertTrue(focused("Your full name"))
        } finally {
            compose.mainClock.autoAdvance = true
            observing?.cancel()
            f.destroy()
        }
    }

    /** Next is asked for before the text typed in the box just left is written. */
    @Test
    fun nextDuringTheWriteOpensAnEditor() {
        val f = form(annotation = true)
        var observing: Job? = null
        try {
            observing = f.model.start()
            f.show()
            val gate = f.typeAndLeave()
            var took: Boolean? = null
            f.scope.launch { took = f.model.focusNext(backward = false) }
            gate.complete(Unit)
            compose.pumpUntil(message = { "no editor for notes" }) { focused("notes") }
            assertEquals(true, took)
        } finally {
            observing?.cancel()
            f.destroy()
        }
    }

    /**
     * A tap opens the box's editor before the form answers it. The editor
     * the cursor left reports its blur meanwhile, which publishes no cursor;
     * that must not close the one the tap opened.
     */
    @Test
    fun aBlurDoesNotCloseTheEditorATapOpened() {
        val f = form(annotation = true)
        var observing: Job? = null
        try {
            observing = f.model.start()
            f.show()
            val told = f.told()
            val notes = f.item("notes")
            f.moveInto(f.item("billing.name"), "Your full name")
            told.expect("focus billing.name")
            val gate = CompletableDeferred<Unit>()
            val hold: suspend (AnnotationRef) -> Unit = { gate.await() }
            f.hook("cursorHop", hold)
            compose.onNodeWithContentDescription("notes").performClick()
            told.expect("focus billing.name", "blur billing.name", "focus notes")
            compose.pumpUntil(message = { "cursor is ${f.model.focusedWidget.value}" }) { f.model.focusedWidget.value == notes.annotationRef }
            assertTrue("the notes' editor closed", focused("notes"))
            gate.complete(Unit)
            compose.waitForIdle()
            told.expect("focus billing.name", "blur billing.name", "focus notes")
            assertTrue("the notes' editor closed", focused("notes"))
        } finally {
            observing?.cancel()
            f.destroy()
        }
    }

    /**
     * The same with the cursor in a box on another page, whose own layer
     * reports the blur: this page's layer hears only that no box has the
     * cursor.
     */
    @Test
    fun aBlurOnAnotherPageDoesNotCloseTheEditorATapOpened() {
        // `form_fields.pdf` has one page.
        val f = form(annotation = true, fixture = "report")
        var observing: Job? = null
        try {
            observing = f.model.start()
            val page = f.o.pages[1].page
            engine {
                for ((name, on) in listOf("notes" to f.info.page, "elsewhere" to page)) {
                    f.form.create(FormCreateFieldInput(FormFieldFamily.TEXT, name, on, Rect(40.0, 40.0, 90.0, 30.0)))
                }
            }
            f.show()
            compose.onMain { f.model.load(page) }
            val elsewhere = f.model.items(page).value.first { it.label == "elsewhere" }
            assertTrue(compose.onMain { f.model.focus(elsewhere) })
            compose.pumpUntil(message = { "cursor is ${f.model.focusedWidget.value}" }) { f.model.focusedWidget.value == elsewhere.annotationRef }
            compose.onMain { f.model.controlFocused(elsewhere) }
            compose.waitForIdle()
            val gate = CompletableDeferred<Unit>()
            val hold: suspend (AnnotationRef) -> Unit = { gate.await() }
            f.hook("cursorHop", hold)
            val told = f.told()
            told.holds = "focus notes"
            openEditor("notes")
            compose.onMain { f.scope.launch { f.model.controlBlurred(elsewhere) } }
            compose.pumpUntil(message = { "cursor is ${f.model.focusedWidget.value}" }) { f.model.focusedWidget.value == null }
            repeat(3) { compose.pumpFrame() }
            assertTrue("the notes' editor closed", focused("notes"))
            gate.complete(Unit)
            told.gate.complete(Unit)
            compose.pumpUntil(message = { "cursor is ${f.model.focusedWidget.value}" }) {
                f.model.focusedWidget.value == f.item("notes").annotationRef
            }
            assertTrue("the notes' editor closed", focused("notes"))
        } finally {
            observing?.cancel()
            f.destroy()
        }
    }

    /**
     * Input turns off after an editor took the focus and before the form's
     * event for it arrives. The editor reports its blur, and the layer that
     * hears of the cursor with no input on reports no second one.
     */
    @Test
    fun inputTurningOffBeforeTheFocusEventBlursOnce() {
        val f = form(annotation = true)
        var observing: Job? = null
        try {
            observing = f.model.start()
            f.show()
            val told = f.told()
            val moves = f.cursorMoves()
            val gate = CompletableDeferred<Unit>()
            // The tap's own move waits, so only the form's event names the box.
            val hold: suspend (AnnotationRef) -> Unit = { gate.await() }
            f.hook("cursorHop", hold)
            told.holds = "focus notes"
            openEditor("notes")
            compose.pumpUntil(message = { "told ${told.calls}" }) { told.waiting != null }
            f.passesTouches = true
            compose.pumpUntilGone(isFocused())
            told.gate.complete(Unit)
            compose.pumpUntil(message = { "the form's cursor went $moves" }) { moves.isNotEmpty() }
            gate.complete(Unit)
            // A press through the form and back: whatever the event set off has been told by then.
            compose.onMain { f.model.press(f.item("subscribe")) }
            compose.pumpUntil(message = { "cursor is ${f.model.focusedWidget.value}" }) { f.model.focusedWidget.value == null }
            told.expect("focus notes", "blur notes")
        } finally {
            observing?.cancel()
            f.destroy()
        }
    }

    /**
     * `passesTouches` turns on after the form moved the cursor into a box
     * and before the layer has followed it, or before the editor it opened
     * is there. The box gives the cursor back, the form hears of nothing,
     * and the same move opens the editor once input is on again.
     */
    @Test
    fun inputTurningOffBeforeTheEditorOpensGivesTheCursorBack() {
        val f = form(annotation = true)
        var observing: Job? = null
        try {
            observing = f.model.start()
            f.show()
            val told = f.told()
            val notes = f.item("notes")
            val box = hasContentDescription("notes") and hasClickAction()
            for (frames in 0..1) {
                compose.mainClock.autoAdvance = false
                f.scope.launch { f.model.focus(notes) }
                withoutAFrame { f.model.focusedWidget.value == notes.annotationRef }
                repeat(frames) { compose.mainClock.advanceTimeByFrame() }
                assertEquals("after $frames frames", emptyList<String>(), told.calls)
                f.passesTouches = true
                compose.mainClock.autoAdvance = true
                compose.pumpUntil(message = { "after $frames frames the box still has the cursor" }) { f.model.focusedWidget.value == null }
                compose.pumpUntilGone(box)
                f.passesTouches = false
                compose.pumpUntil(message = { "the box takes no tap again" }) { compose.onAllNodes(box).fetchSemanticsNodes().isNotEmpty() }
                compose.waitForIdle()
                assertFalse("after $frames frames", focused("notes"))
                assertEquals("after $frames frames", emptyList<String>(), told.calls)
            }
            f.moveInto(notes, "notes")
            told.expect("focus notes")
        } finally {
            compose.mainClock.autoAdvance = true
            observing?.cancel()
            f.destroy()
        }
    }

    /** What takes a box's control away. */
    private enum class Loss { DISABLED, MODE, UNLOAD }

    /**
     * A tap opens a box's editor, and the box loses its control before a
     * frame shows the editor and before the form answers the tap. The box
     * gets its control back with no editor open.
     */
    @Test
    fun anEditorWhoseBoxGoesBeforeItHasFocusDoesNotOpenLater() {
        val f = form(annotation = true)
        var observing: Job? = null
        try {
            observing = f.model.start()
            f.show()
            val page = f.info.page
            val notes = f.item("notes")
            val interaction = engine { f.o.viewer.interaction(f.o.document) }
            val box = hasContentDescription("notes") and hasClickAction()
            for (loss in Loss.entries) {
                // The form's move waits, so only the tap has opened the editor.
                val gate = CompletableDeferred<Unit>()
                var asked = false
                var answered = false
                val hold: suspend (AnnotationRef) -> Unit = {
                    asked = true
                    gate.await()
                    answered = true
                }
                f.hook("cursorHop", hold)
                compose.mainClock.autoAdvance = false
                compose.onNode(box).performClick()
                withoutAFrame { asked }
                when (loss) {
                    Loss.DISABLED -> engine { f.form.update(notes.fieldRef, FormFieldPatch(readOnly = true)) }
                    Loss.MODE -> engine { interaction.activateTool(ToolId.ZOOM) }
                    Loss.UNLOAD -> compose.runOnUiThread { f.model.unload(page) }
                }
                withoutAFrame {
                    when (loss) {
                        Loss.DISABLED -> f.item("notes").disabled
                        Loss.MODE -> f.model.mode.value == FormLayerMode.SHOW
                        Loss.UNLOAD -> f.model.items(page).value.isEmpty()
                    }
                }
                assertFalse("$loss: the editor took the focus first", focused("notes"))
                compose.mainClock.autoAdvance = true
                compose.waitForIdle()
                gate.complete(Unit)
                compose.pumpUntil(message = { "$loss: the move didn't end" }) { answered }
                when (loss) {
                    Loss.DISABLED -> f.setReadOnly("notes", false)
                    Loss.MODE -> engine { interaction.activateDefaultTool() }
                    Loss.UNLOAD -> compose.onMain { f.model.load(page) }
                }
                compose.pumpUntil(message = { "$loss: the box didn't get its control back" }) {
                    compose.onAllNodes(box).fetchSemanticsNodes().isNotEmpty() || focused("notes")
                }
                compose.waitForIdle()
                assertFalse("$loss: an editor opened", focused("notes"))
            }
        } finally {
            compose.mainClock.autoAdvance = true
            observing?.cancel()
            f.destroy()
        }
    }

    /** Makes the field named [name] read-only, or writable again, and waits until the layer has its box so. */
    private fun Form.setReadOnly(name: String, readOnly: Boolean) {
        val box = item(name)
        engine { form.update(box.fieldRef, FormFieldPatch(readOnly = readOnly)) }
        compose.pumpUntil(message = { "$name isn't ${if (readOnly) "disabled" else "enabled"}" }) { item(name).disabled == readOnly }
        compose.waitForIdle()
    }

    /** A box that turns read-only mid-edit closes its editor; the text typed before is written once, then the blur told once. */
    @Test
    fun aBoxDisabledMidEditClosesItsEditor() {
        val f = form(annotation = true)
        var observing: Job? = null
        try {
            observing = f.model.start()
            f.show()
            val told = f.told()
            var writes = 0
            val count: suspend () -> Unit = { writes++ }
            f.hook("draftWrite", count)
            val notes = f.typeIntoNotes("Before")
            told.expect("focus notes")
            f.setReadOnly("notes", true)
            compose.pumpUntilGone(isFocused())
            f.expectValue(FormValueInputValue("Before"), notes)
            told.expect("focus notes", "blur notes")
            assertEquals(1, writes)
            assertNull(f.model.focusedWidget.value)
            f.setReadOnly("notes", false)
            assertFalse("the editor opened by itself", focused("notes"))
            f.moveInto(f.item("notes"), "notes")
        } finally {
            observing?.cancel()
            f.destroy()
        }
    }

    /** A dropdown's menu and a list box's dialog close when their box turns read-only, and stay closed when it no longer is. */
    @Test
    fun aMenuOrListClosesWhenItsBoxIsDisabled() {
        val f = form(annotation = true)
        var observing: Job? = null
        try {
            observing = f.model.start()
            f.show()
            for ((name, option) in listOf("country" to "Germany", "languages" to "Japanese")) {
                openChoices(name, option)
                f.setReadOnly(name, true)
                compose.onAllNodes(hasText(option)).assertCountEquals(0)
                f.setReadOnly(name, false)
                compose.onAllNodes(hasText(option)).assertCountEquals(0)
            }
        } finally {
            observing?.cancel()
            f.destroy()
        }
    }

    @Test
    fun eachBoxNamesItselfAndItsState() {
        val f = form()
        try {
            f.show()
            compose.onNodeWithContentDescription("subscribe")
                .assert(SemanticsMatcher.expectValue(SemanticsProperties.Role, Role.Checkbox))
                .assert(SemanticsMatcher.expectValue(SemanticsProperties.ToggleableState, ToggleableState.On))
            compose.onNodeWithContentDescription("colour: Blue")
                .assert(SemanticsMatcher.expectValue(SemanticsProperties.Role, Role.RadioButton))
                .assert(SemanticsMatcher.expectValue(SemanticsProperties.ToggleableState, ToggleableState.On))
            compose.onNodeWithContentDescription("Your full name")
                .assert(SemanticsMatcher.expectValue(SemanticsProperties.StateDescription, "Ada Lovelace"))
            compose.onNodeWithContentDescription("country")
                .assert(SemanticsMatcher.expectValue(SemanticsProperties.StateDescription, "France"))
            compose.onNodeWithContentDescription("languages")
                .assert(SemanticsMatcher.expectValue(SemanticsProperties.StateDescription, "English, French"))
        } finally {
            f.destroy()
        }
    }

    // Drawing.

    @Test
    fun drawsTintInsideAYoursBox() {
        val f = form(patch = FormFieldSettingsPatch(tint = 1.0, tintColor = "#00ff00", clearAnyoneTintColor = true))
        try {
            f.show()
            val name = f.item("billing.name")
            assertTrue(name.yours)
            val image = compose.drawnImage("page")
            val at = f.middle(name, image)
            assertColor(Color(0xFF00FF00), image.getPixel(at.x.toInt(), at.y.toInt()))
        } finally {
            f.destroy()
        }
    }

    @Test
    fun drawsNothingInDesignMode() {
        val f = form(annotation = true, patch = FormFieldSettingsPatch(tint = 1.0, tintColor = "#00ff00", clearAnyoneTintColor = true))
        var observing: Job? = null
        try {
            observing = f.model.start()
            f.show()
            engine { f.o.viewer.interaction(f.o.document).activateTool(ToolId.FORM_EDIT) }
            compose.pumpUntil { f.model.mode.value == FormLayerMode.DESIGN }
            compose.pumpUntilGone(hasContentDescription("subscribe"))
            val image = compose.drawnImage("page")
            for (y in 0 until image.height step 3) {
                for (x in 0 until image.width step 3) assertColor(Color.White, image.getPixel(x, y))
            }
            // Nor does a layer that first appears in design mode.
            f.shown = false
            compose.pumpUntil(message = { "the page didn't unload" }) { f.model.items(f.info.page).value.isEmpty() }
            f.shown = true
            compose.pumpUntil(message = { "the page didn't load again" }) { f.model.items(f.info.page).value.isNotEmpty() }
            compose.waitForIdle()
            compose.onAllNodes(hasContentDescription("subscribe")).assertCountEquals(0)
        } finally {
            observing?.cancel()
            f.destroy()
        }
    }

    /**
     * Review Focus 2: a committed text stays drawn in its box until the page
     * image is drawn again, which a new `drawnRevision` says.
     */
    @Test
    fun committedTextStaysUntilTheDrawnRevisionMoves() {
        val f = form()
        try {
            f.show()
            val name = f.item("billing.name")
            compose.onMain { f.model.commitText("WWWWWWWW", name) }
            assertEquals("WWWWWWWW", f.model.committedText(name))
            val text = hasText("WWWWWWWW")
            compose.pumpUntil(message = { "the box doesn't show its text" }) { compose.onAllNodes(text).fetchSemanticsNodes().isNotEmpty() }
            assertTrue(f.inkIn(name, compose.drawnImage("page")))
            // Composed again with the same revision, the layer draws it still.
            f.turnInputOffAndOn()
            assertEquals("WWWWWWWW", f.model.committedText(name))
            f.drawnRevision = 2
            compose.pumpUntilGone(text)
            assertNull(f.model.committedText(name))
            // The page stays loaded: the text went because the page was drawn
            // again, not because the layer went away.
            assertTrue(f.model.items(f.info.page).value.isNotEmpty())
            assertFalse(f.inkIn(name, compose.drawnImage("page")))
        } finally {
            f.destroy()
        }
    }

    private fun assertColor(expected: Color, actual: Int) {
        val want = android.graphics.Color.argb(
            (expected.alpha * 255).toInt(), (expected.red * 255).toInt(), (expected.green * 255).toInt(), (expected.blue * 255).toInt(),
        )
        for (shift in listOf(16, 8, 0)) {
            val a = want ushr shift and 0xff
            val b = actual ushr shift and 0xff
            assertTrue("expected #%06x, drew #%06x".format(want and 0xffffff, actual and 0xffffff), abs(a - b) <= 3)
        }
    }
}
