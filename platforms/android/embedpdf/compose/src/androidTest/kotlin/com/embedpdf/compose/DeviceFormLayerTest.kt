package com.embedpdf.compose

import android.util.Log
import androidx.activity.ComponentActivity
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.test.SemanticsNodeInteraction
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.click
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.unit.dp
import androidx.test.ext.junit.runners.AndroidJUnit4
import com.embedpdf.DeviceFixture
import com.embedpdf.FormValueInputChecked
import com.embedpdf.form
import com.embedpdf.models.PdfReaderModel
import com.embedpdf.onDevice
import kotlinx.coroutines.test.StandardTestDispatcher
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/**
 * `PdfReader` with `Feature.FORMS` in a real window: a tap on a checkbox's
 * box reaches the form, and the page image under the box changes once the
 * page renders again.
 */
@RunWith(AndroidJUnit4::class)
class DeviceFormLayerTest {
    // A StandardTestDispatcher, for the reason DeviceStageReaderTest gives.
    @get:Rule
    val compose = createAndroidComposeRule<ComponentActivity>(effectContext = StandardTestDispatcher())

    @Test
    fun aTapOnACheckboxFlipsItAndThePageShowsIt() = tapFlipsSubscribe { box, _ -> box.performClick() }

    /** The node is the tap area, not the painted box, so a point near its right side is beside the box. */
    @Test
    fun aTapInsideTheTapAreaFlipsACheckbox() = tapFlipsSubscribe { box, painted ->
        box.performTouchInput {
            val inset = 2.dp.toPx()
            assertTrue("the box, ${painted.dp.toPx()} px, fills its tap area, $width px", painted.dp.toPx() / 2 < width / 2f - inset)
            click(Offset(width - inset, height / 2f))
        }
    }

    /** Opens the fixture, taps the `subscribe` box with [tap], which gets its node and its painted width in dp, and waits for the page to show the change. */
    private fun tapFlipsSubscribe(tap: (SemanticsNodeInteraction, Double) -> Unit) {
        val model = PdfReaderModel(features = setOf(PdfReaderModel.Feature.FORMS))
        onDevice { model.open(DeviceFixture.bytes("form_fields"), name = "form_fields.pdf") }
        try {
            val session = (model.phase.value as? PdfReaderModel.Phase.Ready)?.session
                ?: throw AssertionError("expected Ready, got ${model.phase.value}")
            compose.setContent { PdfReader(model, Modifier.fillMaxSize()) }
            compose.waitUntil(20_000) {
                compose.onAllNodesWithContentDescription("subscribe").fetchSemanticsNodes().isNotEmpty()
            }
            val page = session.pages.first().page
            val capability = onDevice { session.viewer.form(session.document) }
            val field = onDevice { capability.fields().first { it.name == "subscribe" } }
            assertEquals(FormValueInputChecked(true), onDevice { capability.value(field.fieldRef) })

            // The page's tiles have landed once the box's pixels hold still
            // for a second.
            val box = compose.onNodeWithContentDescription("subscribe")
            var before = box.captureToImage().asAndroidBitmap()
            var still = 0
            compose.waitUntil(20_000) {
                Thread.sleep(200)
                val now = box.captureToImage().asAndroidBitmap()
                still = if (now.sameAs(before)) still + 1 else 0
                before = now
                still >= 5
            }
            val revision = session.reader.renderRevision(page)

            val item = compose.runOnIdle { checkNotNull(session.form).items(page).value.first { it.fieldRef == field.fieldRef } }
            val shown = session.reader.visiblePages.value.first { it.page == page }
            tap(box, item.frame.width * shown.transform.viewWidth / session.pages.first().width)
            compose.waitUntil(10_000) { onDevice { capability.value(field.fieldRef) } == FormValueInputChecked(false) }
            compose.waitUntil(20_000) { session.reader.renderRevision(page) > revision }
            var changed = false
            compose.waitUntil(20_000) {
                changed = !box.captureToImage().asAndroidBitmap().sameAs(before)
                changed
            }
            Log.i(TAG, "subscribe: revision $revision -> ${session.reader.renderRevision(page)}, box image changed $changed")
            assertTrue("the box's image did not change after the tap", changed)
            assertEquals(null, session.form?.error?.value)
        } finally {
            onDevice { model.close() }
        }
    }

    private companion object {
        const val TAG = "EmbedPdfDevice"
    }
}
