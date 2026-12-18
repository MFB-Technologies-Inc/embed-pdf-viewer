package com.embedpdf

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.time.Duration
import kotlin.time.Duration.Companion.milliseconds

class InkToolBehaviorTest {
    private fun entry(behavior: InkToolBehavior, already: Boolean = false): JsonObject =
        Json.parseToJsonElement(behavior.registrationJson(ToolId.INK_HIGHLIGHT, already)).jsonObject

    @Test
    fun zeroWindowAndNoStraighteningWriteZeroAndNull() {
        val ink = entry(InkToolBehavior(Duration.ZERO, false))["ink"]!!.jsonObject
        assertEquals(0.0, ink["groupStrokesMs"]!!.jsonPrimitive.content.toDouble(), 0.0)
        assertEquals(JsonNull, ink["straighten"])
        assertEquals("ink-highlight", entry(InkToolBehavior(Duration.ZERO, false))["id"]!!.jsonPrimitive.content)
    }

    @Test
    fun straighteningOnWritesTheDefaultOptionsUnlessAlreadyOn() {
        val on = entry(InkToolBehavior(800.milliseconds, true))["ink"]!!.jsonObject["straighten"]!!.jsonObject
        assertEquals("0.15", on["deviationThreshold"]!!.jsonPrimitive.content)
        assertEquals("15", on["axisSnapDegrees"]!!.jsonPrimitive.content)
        assertTrue("straighten" !in entry(InkToolBehavior(800.milliseconds, true), already = true)["ink"]!!.jsonObject)
    }

    @Test
    fun readsTheEnginesInkObject() {
        assertEquals(
            InkToolBehavior(800.milliseconds, true),
            InkToolBehavior.fromJson("""{"groupStrokesMs":800,"straighten":{"deviationThreshold":0.15,"axisSnapDegrees":15}}"""),
        )
        assertEquals(InkToolBehavior(Duration.ZERO, false), InkToolBehavior.fromJson("""{"groupStrokesMs":0,"straighten":null}"""))
    }

    @Test
    fun aNegativeWindowIsInvalidInput() {
        val e = assertThrows(PdfException::class.java) { InkToolBehavior((-1).milliseconds, false).registrationJson(ToolId.INK, false) }
        assertEquals(PdfException.Code.INVALID_INPUT, e.code)
    }
}
