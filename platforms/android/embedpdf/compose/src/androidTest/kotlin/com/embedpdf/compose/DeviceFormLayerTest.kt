package com.embedpdf.compose

import android.util.Log
import androidx.activity.ComponentActivity
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.performClick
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
    fun aTapOnACheckboxFlipsItAndThePageShowsIt() {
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

            box.performClick()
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
