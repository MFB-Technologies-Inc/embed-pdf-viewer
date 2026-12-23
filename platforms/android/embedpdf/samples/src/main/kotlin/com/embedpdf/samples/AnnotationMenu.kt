package com.embedpdf.samples

import android.util.Log
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import com.embedpdf.AnnotationSelectionCapability
import com.embedpdf.PdfException
import com.embedpdf.annotations
import com.embedpdf.models.PdfReaderModel
import kotlinx.coroutines.launch

// A menu for the selected annotations.

/** Buttons that recolor, copy and delete what's selected. */
// region menu
@Composable
fun AnnotationMenu(session: PdfReaderModel.Session, modifier: Modifier = Modifier) {
    val scope = rememberCoroutineScope()

    @Composable
    fun Item(label: String, action: suspend (AnnotationSelectionCapability) -> Unit) {
        BasicText(
            label,
            Modifier
                .clickable {
                    scope.launch {
                        try {
                            action(session.viewer.annotations(session.document).selection)
                        } catch (e: PdfException) {
                            Log.w("Reader", e.detail)
                        }
                    }
                }
                .padding(12.dp),
        )
    }
    Row(modifier.background(Color.White)) {
        // JSON, because the selection can hold several kinds and each has a color.
        Item("Red") { it.update("""{"color": "#d0021b"}""") }
        // duplicate copies a locked annotation too, so ask first.
        Item("Duplicate") { if (it.canDuplicate()) it.duplicate() }
        Item("Delete") { it.delete() }
    }
}
// endregion
