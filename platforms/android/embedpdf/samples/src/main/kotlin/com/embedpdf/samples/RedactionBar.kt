package com.embedpdf.samples

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.embedpdf.DocumentInfo
import com.embedpdf.PdfViewer
import com.embedpdf.ToolId
import com.embedpdf.annotations
import com.embedpdf.redaction
import com.embedpdf.toolSwitcher
import kotlinx.coroutines.flow.onStart
import kotlinx.coroutines.launch

// The controls over a page that is being redacted.

// region bar
/** What the bar shows, read in one go. */
class RedactionState(
    val canMark: Boolean = false,
    val canApply: Boolean = false,
    val marking: Boolean = false,
    val count: Int = 0,
)

/** One button turns the redact tool on and off, the other applies what's marked. */
@Composable
fun RedactionBar(viewer: PdfViewer, document: DocumentInfo, onApply: () -> Unit) {
    val scope = rememberCoroutineScope()
    val state by produceState(RedactionState(), viewer, document.id) {
        attempt {
            val redaction = viewer.redaction(document)
            viewer.annotations(document).refresh() // finds the marks the file came with
            // isApplying() has no event, so read again whenever the viewer changes.
            viewer.observeStateRevisions().onStart { emit(0) }.collect {
                val count = redaction.pendingCount().toInt()
                value = RedactionState(
                    canMark = redaction.canMark(),
                    canApply = count > 0 && redaction.canApply() && !redaction.isApplying(),
                    marking = viewer.toolSwitcher(document).activeToolId() == ToolId.REDACT,
                    count = count,
                )
            }
        }
    }
    Row(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
        BasicText(
            if (state.marking) "✓ Mark" else "Mark",
            Modifier.clickable(enabled = state.canMark) {
                scope.launch {
                    attempt {
                        val tools = viewer.toolSwitcher(document)
                        if (state.marking) tools.activateDefaultTool() else tools.activateTool(ToolId.REDACT)
                    }
                }
            },
        )
        BasicText("Apply ${state.count}", Modifier.clickable(enabled = state.canApply, onClick = onApply))
    }
}
// endregion
