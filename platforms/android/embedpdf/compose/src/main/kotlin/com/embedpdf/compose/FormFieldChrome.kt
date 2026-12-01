package com.embedpdf.compose

import androidx.compose.ui.graphics.Color
import com.embedpdf.FormFieldSettings
import com.embedpdf.FormFillItem
import com.embedpdf.FormPlaceholderAlign
import org.json.JSONException
import org.json.JSONObject

/**
 * How a form field's box shows over the page: its tint, its edge and what it
 * says while it is empty.
 *
 * The rules are the web layer's (`fieldTintOf`, `requiredEdgeOf`,
 * `widgetBoxStyleOf` and `fieldPlaceholderStyleOf` in
 * `packages/framework/web`). A box with an `accent` fills with the accent's
 * color at its `strength` and has an edge in the color itself. A box that is
 * the user's (`yours`) with no accent and no border of its own has an edge in
 * the form's `fields.border`. A box that is the user's, `required` and still
 * `empty` has its edge in `fields.required` while that setting gives a color,
 * over either of those edges and over a border of its own. An edge is one
 * view unit wide, at any zoom.
 *
 * The box itself goes where `localRect(item.bounds, size, geometry)` puts it.
 *
 * @property fill the box's fill; `null` for none.
 * @property edge the box's edge, drawn inside it; `null` for none.
 * @property edgeWidth how wide [edge] is in view units: 1 with an edge, 0 without.
 * @property placeholder what the box says while it is empty and the user's; `null` for nothing.
 * @property placeholderColor the color of [placeholder]: the form's `fields.placeholder`.
 * @property placeholderSize the size of [placeholder] in view units.
 * @property placeholderAlign where [placeholder] sits across the box.
 */
internal data class FormFieldChrome(
    val fill: Color?,
    val edge: Color?,
    val edgeWidth: Float,
    val placeholder: String?,
    val placeholderColor: Color?,
    val placeholderSize: Float,
    val placeholderAlign: FormPlaceholderAlign,
)

/**
 * The chrome of [item], drawn at [viewScale] view units per page point.
 *
 * [boxHeight] is the height of `item.frame` in view units: the unturned box
 * the contents are laid out in, before the widget's `rotation`. It is not the
 * height of `item.bounds`, which on a widget turned 90 or 270 degrees is the
 * frame's width. The web caps the placeholder by the same unturned frame,
 * which CSS then rotates.
 *
 * The placeholder is the field's own text size (`fontSize` in its look), 12
 * points for a field with none or with one not greater than zero, times
 * [viewScale], and never more than 0.7 of [boxHeight]. As on the web, the cap
 * applies after the scale and [boxHeight] is the box's height on screen, not
 * on the page.
 */
internal fun formFieldChromeOf(
    item: FormFillItem,
    settings: FormFieldSettings,
    boxHeight: Float,
    viewScale: Float,
): FormFieldChrome {
    val look = FormWidgetLookPart.of(item.lookJson)
    // Not gated on `yours`: the engine leaves `accent` null on a box that isn't the user's.
    val tintEdge = item.accent?.let { cssColor(it.color) }
    val tintFill = item.accent?.let { accent -> tintEdge?.copy(alpha = tintEdge.alpha * accent.strength.toFloat()) }
    val required = if (item.yours && item.required && item.empty) settings.required?.let(::cssColor) else null
    val border = if (item.yours && look.border == null) settings.border?.let(::cssColor) else null
    val edge = required ?: tintEdge ?: border
    val fontSize = look.fontSize?.takeIf { it > 0 }?.toFloat() ?: 12f
    return FormFieldChrome(
        fill = tintFill,
        edge = edge,
        edgeWidth = if (edge == null) 0f else 1f,
        placeholder = item.placeholder,
        placeholderColor = cssColor(settings.placeholder),
        placeholderSize = minOf(fontSize * viewScale, boxHeight * 0.7f),
        placeholderAlign = item.placeholderAlign,
    )
}

/**
 * The two members of the widget's look (`FormWidgetLook`, `lookJson`) the
 * chrome reads. A look that does not decode, or whose `border` is not a
 * string or whose `fontSize` is not a number, is no look: no border, no size.
 */
private data class FormWidgetLookPart(val border: String? = null, val fontSize: Double? = null) {
    companion object {
        fun of(json: String): FormWidgetLookPart = try {
            val obj = JSONObject(json)
            FormWidgetLookPart(
                border = if (obj.isNull("border")) null else obj.get("border") as? String ?: return FormWidgetLookPart(),
                fontSize = if (obj.isNull("fontSize")) null else (obj.get("fontSize") as? Number ?: return FormWidgetLookPart()).toDouble(),
            )
        } catch (_: JSONException) {
            FormWidgetLookPart()
        }
    }
}
