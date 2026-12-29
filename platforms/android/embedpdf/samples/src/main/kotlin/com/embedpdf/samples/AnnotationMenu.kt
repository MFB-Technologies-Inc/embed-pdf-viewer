package com.embedpdf.samples

import android.util.Log
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import com.embedpdf.AnnotationEventSelectionChanged
import com.embedpdf.AnnotationEventUpdated
import com.embedpdf.AnnotationSelectionCapability
import com.embedpdf.AnnotationTextFormat
import com.embedpdf.InteractionEventGestureCancelled
import com.embedpdf.InteractionEventGestureEnded
import com.embedpdf.InteractionEventGestureStarted
import com.embedpdf.PdfException
import com.embedpdf.annotations
import com.embedpdf.interaction
import com.embedpdf.models.PdfReaderModel
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.launch

// A menu for the selected annotations.

/** Buttons that recolor, copy and delete what's selected. */
// region menu
@Composable
fun AnnotationMenu(session: PdfReaderModel.Session, modifier: Modifier = Modifier) {
    val scope = rememberCoroutineScope()
    val now by produceState<MenuState?>(null, session) {
        try {
            val annotations = session.viewer.annotations(session.document)
            suspend fun read() {
                val selected = annotations.selected()
                value = MenuState(
                    canUpdate = selected.any { annotations.canUpdate(it.annotationRef) },
                    canDuplicate = annotations.selection.canDuplicate(),
                    canDelete = selected.any { annotations.canDelete(it.annotationRef) },
                    onlyText = selected.isNotEmpty() && selected.all { it.freeText != null },
                )
            }
            coroutineScope {
                launch(start = CoroutineStart.UNDISPATCHED) {
                    annotations.observeEvents().collect {
                        if (it is AnnotationEventSelectionChanged || it is AnnotationEventUpdated) read()
                    }
                }
                launch(start = CoroutineStart.UNDISPATCHED) {
                    session.viewer.interaction(session.document).observeEvents().collect {
                        when (it) {
                            is InteractionEventGestureStarted -> value = null // out of the way of a move or a resize
                            is InteractionEventGestureEnded, is InteractionEventGestureCancelled -> read()
                            else -> Unit
                        }
                    }
                }
                read()
            }
        } catch (e: PdfException) {
            Log.w("Reader", e.detail)
        }
    }

    @Composable
    fun Item(label: String, enabled: Boolean, action: suspend (AnnotationSelectionCapability) -> Unit) {
        BasicText(
            label,
            Modifier
                .clickable(enabled) {
                    scope.launch {
                        try {
                            action(session.viewer.annotations(session.document).selection)
                        } catch (e: PdfException) {
                            Log.w("Reader", e.detail)
                        }
                    }
                }
                .alpha(if (enabled) 1f else 0.4f)
                .padding(12.dp),
        )
    }
    val can = now ?: return
    Row(modifier.background(Color.White)) {
        // JSON, because the selection can hold several kinds and each has a color.
        Item("Red", can.canUpdate) { it.update("""{"color": "#d0021b"}""") }
        if (can.onlyText) Item("Bold", can.canUpdate) { it.toggle(AnnotationTextFormat.BOLD) }
        Item("Duplicate", can.canDuplicate) { it.duplicate() }
        Item("Delete", can.canDelete) { it.delete() }
    }
}

private class MenuState(val canUpdate: Boolean, val canDuplicate: Boolean, val canDelete: Boolean, val onlyText: Boolean)
// endregion
