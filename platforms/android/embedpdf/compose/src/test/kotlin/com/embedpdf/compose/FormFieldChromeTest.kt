package com.embedpdf.compose

import androidx.compose.ui.graphics.Color
import com.embedpdf.EmbedPdfTestRunner
import com.embedpdf.FormFieldAssignmentAnyone
import com.embedpdf.FormFieldRefObjectNumber
import com.embedpdf.FormFieldSettings
import com.embedpdf.FormFillControlText
import com.embedpdf.FormFillItem
import com.embedpdf.FormPlaceholderAlign
import com.embedpdf.PageGeometry
import com.embedpdf.Rect
import com.embedpdf.RecordAccent
import com.embedpdf.RenderRotation
import com.embedpdf.Size
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.annotation.Config
import androidx.compose.ui.geometry.Rect as LocalRect
import androidx.compose.ui.geometry.Size as LocalSize

/**
 * `FormFieldChromeTests`: how a form field's box shows, its tint, its edge
 * and its placeholder, from the form plugin's widget and the form's `fields`
 * settings. Robolectric, for a real `org.json`.
 */
@RunWith(EmbedPdfTestRunner::class)
@Config(sdk = [35])
class FormFieldChromeTest {
    private val s = FormFieldSettings(
        border = "#0000ff", background = "#ffffff", color = "#000000", tint = 0.25, tintColor = null,
        anyoneTintColor = null, placeholder = "#808080", required = "#d00",
    )

    private val red = Color(1f, 0f, 0f)
    private val requiredRed = Color(0xdd / 255f, 0f, 0f)
    private val redAccent = RecordAccent(color = "#ff0000", strength = 0.25, setting = null)

    /** A text field's widget at [bounds], with the look [lookJson] gives it. */
    private fun item(
        yours: Boolean,
        required: Boolean = false,
        empty: Boolean = true,
        accent: RecordAccent? = null,
        lookJson: String = """{"border":"#000000","fontSize":null}""",
        bounds: Rect = Rect(100.0, 50.0, 40.0, 20.0),
        frame: Rect? = null,
        rotation: Double = 0.0,
        placeholder: String? = "Name",
    ): FormFillItem = FormFillItem(
        fieldRef = FormFieldRefObjectNumber(7u), annotObjectNumber = 8u, annotationRef = null,
        bounds = bounds, frame = frame ?: bounds, rotation = rotation, groupId = null,
        assignment = FormFieldAssignmentAnyone, canFill = yours, yours = yours, required = required,
        empty = empty, purpose = null, format = null, placeholder = placeholder,
        placeholderAlign = FormPlaceholderAlign.CENTER, hint = null, accent = accent, lookJson = lookJson,
        disabled = !yours, label = "Name",
        control = FormFillControlText(value = "", multiline = false, password = false, maxLength = null, comb = false),
    )

    private fun chrome(item: FormFillItem, settings: FormFieldSettings = s, boxHeight: Float = 20f, viewScale: Float = 1f) =
        formFieldChromeOf(item, settings, boxHeight, viewScale)

    @Test
    fun accentGivesFillAtStrengthAndEdgeInColor() {
        val c = chrome(item(yours = true, accent = redAccent))
        assertEquals(red.copy(alpha = 0.25f), c.fill)
        assertEquals(red, c.edge)
        assertEquals(1f, c.edgeWidth, 0f)
    }

    @Test
    fun aStrengthAboveOneClampsTheFillToTheFullColor() {
        val c = chrome(item(yours = true, accent = RecordAccent(color = "#ff0000", strength = 1.5, setting = null)))
        assertEquals(red, c.fill)
        assertEquals(red, c.edge)
    }

    @Test
    fun aNegativeStrengthClampsTheFillToClear() {
        val c = chrome(item(yours = true, accent = RecordAccent(color = "#ff0000", strength = -0.5, setting = null)))
        assertEquals(red.copy(alpha = 0f), c.fill)
        assertEquals(red, c.edge)
    }

    @Test
    fun aStrengthThatIsNotFiniteCountsAsZero() {
        for (strength in listOf(Double.NaN, Double.POSITIVE_INFINITY)) {
            val c = chrome(item(yours = true, accent = RecordAccent(color = "#ff0000", strength = strength, setting = null)))
            assertEquals(red.copy(alpha = 0f), c.fill)
            assertEquals(red, c.edge)
        }
    }

    @Test
    fun requiredEmptyYoursTakesRequiredEdge() {
        val c = chrome(item(yours = true, required = true, empty = true, accent = redAccent))
        assertEquals(red.copy(alpha = 0.25f), c.fill)
        assertEquals(requiredRed, c.edge)
    }

    @Test
    fun requiredEmptyYoursTakesRequiredEdgeOverItsOwnBorder() {
        val c = chrome(item(yours = true, required = true, empty = true))
        assertNull(c.fill)
        assertEquals(requiredRed, c.edge)
    }

    @Test
    fun requiredButFilledKeepsTintEdge() {
        val c = chrome(item(yours = true, required = true, empty = false, accent = redAccent))
        assertEquals(red, c.edge)
    }

    @Test
    fun requiredWithoutTheSettingKeepsTintEdge() {
        val c = chrome(item(yours = true, required = true, empty = true, accent = redAccent), settings = s.copy(required = null))
        assertEquals(red, c.edge)
    }

    @Test
    fun anUnparseableAccentGivesNoTintAndFallsThroughToTheBorderSetting() {
        val c = chrome(
            item(yours = true, accent = RecordAccent(color = "not a color", strength = 0.25, setting = null), lookJson = """{"border":null}"""),
        )
        assertNull(c.fill)
        assertEquals(Color(0f, 0f, 1f), c.edge)
    }

    @Test
    fun notYoursDrawsNothing() {
        val c = chrome(item(yours = false, required = true, empty = true, lookJson = """{"border":null}""", placeholder = null))
        assertNull(c.fill)
        assertNull(c.edge)
        assertEquals(0f, c.edgeWidth, 0f)
        assertNull(c.placeholder)
    }

    @Test
    fun defaultEdgeWhenNoAccentAndNoOwnBorder() {
        val c = chrome(item(yours = true, lookJson = """{"border":null}"""))
        assertNull(c.fill)
        assertEquals(Color(0f, 0f, 1f), c.edge)
        assertEquals(1f, c.edgeWidth, 0f)
    }

    @Test
    fun ownBorderDrawsNoDefaultEdge() {
        val c = chrome(item(yours = true))
        assertNull(c.edge)
        assertEquals(0f, c.edgeWidth, 0f)
    }

    @Test
    fun placeholderTakesTheSettingsColorAndTheItemsWordsAndAlign() {
        val c = chrome(item(yours = true))
        assertEquals("Name", c.placeholder)
        assertEquals(Color(0x80 / 255f, 0x80 / 255f, 0x80 / 255f), c.placeholderColor)
        assertEquals(FormPlaceholderAlign.CENTER, c.placeholderAlign)
    }

    @Test
    fun placeholderSizeCapsAtSeventyPercent() {
        val c = chrome(item(yours = true, lookJson = """{"border":null,"fontSize":24}"""), boxHeight = 20f)
        assertEquals(14f, c.placeholderSize, 0.0001f)
    }

    @Test
    fun placeholderSizeFallsBackTo12AndScales() {
        val c = chrome(item(yours = true, lookJson = """{"border":null}"""), boxHeight = 100f, viewScale = 2f)
        assertEquals(24f, c.placeholderSize, 0.0001f)
    }

    @Test
    fun aZeroFontSizeFallsBackTo12() {
        val c = chrome(item(yours = true, lookJson = """{"border":null,"fontSize":0}"""), boxHeight = 100f)
        assertEquals(12f, c.placeholderSize, 0.0001f)
    }

    @Test
    fun aLookThatDoesNotDecodeIsNoLook() {
        val c = chrome(item(yours = true, lookJson = "not json"), boxHeight = 100f)
        assertEquals(Color(0f, 0f, 1f), c.edge)
        assertEquals(12f, c.placeholderSize, 0.0001f)
    }

    private val pageSize = Size(612.0, 792.0)

    /** [rect] in a frame the size of the page as shown, at one view unit per PDF point. */
    private fun shown(rect: Rect, turn: RenderRotation): LocalRect {
        val geometry = PageGeometry(turn, pageSize)
        val size = LocalSize(geometry.displaySize.width.toFloat(), geometry.displaySize.height.toFloat())
        return localRect(rect, size, geometry)
    }

    private fun assertRect(expected: LocalRect, actual: LocalRect) {
        assertEquals(expected.left, actual.left, 0.001f)
        assertEquals(expected.top, actual.top, 0.001f)
        assertEquals(expected.width, actual.width, 0.001f)
        assertEquals(expected.height, actual.height, 0.001f)
    }

    /**
     * A widget's box lands on its `bounds` as the page turns: a quarter turn
     * swaps its width and height and moves it with the page.
     */
    @Test
    fun boxLandsOnBoundsOnATurnedPage() {
        val widget = item(yours = true)
        // bounds: x 100, y 50, 40 wide, 20 tall, on a 612 x 792 page.
        val expected = mapOf(
            RenderRotation.NONE to LocalRect(100f, 50f, 140f, 70f),
            RenderRotation.CLOCKWISE90 to LocalRect(792f - 50f - 20f, 100f, 792f - 50f, 140f),
            RenderRotation.CLOCKWISE180 to LocalRect(612f - 100f - 40f, 792f - 50f - 20f, 612f - 100f, 792f - 50f),
            RenderRotation.CLOCKWISE270 to LocalRect(50f, 612f - 100f - 40f, 70f, 612f - 100f),
        )
        for ((turn, rect) in expected) assertRect(rect, shown(widget.bounds, turn))
    }

    /**
     * A widget turned a quarter: its `bounds` (20 wide, 40 tall) hold the
     * turned frame (40 wide, 20 tall). `bounds` lands on the page as it is,
     * and the placeholder is capped by the frame's height, not by the height
     * of `bounds`.
     */
    @Test
    fun aTurnedWidgetCapsByItsFrameAndLandsOnItsBounds() {
        val widget = item(
            yours = true, lookJson = """{"border":null,"fontSize":24}""",
            bounds = Rect(110.0, 40.0, 20.0, 40.0), frame = Rect(100.0, 50.0, 40.0, 20.0), rotation = 90.0,
        )
        val viewScale = 1f
        assertRect(LocalRect(110f, 40f, 130f, 80f), shown(widget.bounds, RenderRotation.NONE))

        val c = chrome(widget, boxHeight = widget.frame.height.toFloat() * viewScale, viewScale = viewScale)
        // 0.7 of the frame's 20, where the bounds' 40 would allow the full 24.
        assertEquals(14f, c.placeholderSize, 0.0001f)
    }
}
