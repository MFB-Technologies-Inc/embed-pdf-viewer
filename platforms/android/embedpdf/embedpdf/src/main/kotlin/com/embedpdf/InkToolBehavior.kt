package com.embedpdf

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.doubleOrNull
import kotlinx.serialization.json.put
import kotlin.time.Duration
import kotlin.time.Duration.Companion.milliseconds

/**
 * How an ink tool joins strokes and whether it straightens them. Read it with
 * [AnnotationToolsCapability.inkBehavior] and change it with
 * [AnnotationToolsCapability.setInkBehavior].
 *
 * Out of the box [ToolId.INK] joins strokes drawn within 800 ms into one annotation and doesn't
 * straighten, and [ToolId.INK_HIGHLIGHT] does the same and straightens a nearly straight stroke.
 *
 * @property joinWindow How long a finished stroke waits for the next one to join it. While it
 *   waits the drawing isn't committed. [Duration.ZERO] makes each stroke its own annotation,
 *   committed when the stroke ends.
 * @property straightens Whether a nearly straight stroke within 15 degrees of horizontal or
 *   vertical becomes an exactly horizontal or vertical line. The stroke's deviation from a line
 *   must stay under 15% of its length. Any other stroke stays as drawn.
 */
public data class InkToolBehavior(val joinWindow: Duration, val straightens: Boolean) {
    internal fun registrationJson(tool: ToolId, alreadyStraightens: Boolean): String {
        if (joinWindow.isNegative()) {
            throw PdfException(
                PdfException.Code.INVALID_INPUT,
                "the join window of ${tool.value} must be zero or more: $joinWindow",
                "RangeError",
            )
        }
        val ink = buildJsonObject {
            put("groupStrokesMs", joinWindow.inWholeNanoseconds / 1_000_000.0)
            if (!straightens) {
                put("straighten", JsonNull)
            } else if (!alreadyStraightens) {
                put(
                    "straighten",
                    buildJsonObject {
                        put("deviationThreshold", 0.15)
                        put("axisSnapDegrees", 15)
                    },
                )
            }
        }
        return buildJsonObject {
            put("id", tool.value)
            put("ink", ink)
        }.toString()
    }

    internal companion object {
        fun fromJson(json: String): InkToolBehavior? {
            val ink = (Json.parseToJsonElement(json) as? JsonObject) ?: return null
            val ms = (ink["groupStrokesMs"] as? JsonPrimitive)?.doubleOrNull ?: 0.0
            return InkToolBehavior(ms.milliseconds, ink["straighten"] is JsonObject)
        }
    }
}
