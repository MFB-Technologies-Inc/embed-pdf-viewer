package com.embedpdf.samples

import android.util.Log
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.runtime.rememberUpdatedState
import com.embedpdf.AnnotationEventCreated
import com.embedpdf.AnnotationEventDeleted
import com.embedpdf.AnnotationEventReordered
import com.embedpdf.AnnotationEventResynced
import com.embedpdf.AnnotationEventUpdated
import com.embedpdf.AnnotationEventWriteFailed
import com.embedpdf.AnnotationInfo
import com.embedpdf.PdfException
import com.embedpdf.annotations
import com.embedpdf.models.PdfReaderModel
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.launch

// Lists and controls that follow a document's annotations, for beside the reader.

/** How many annotations the document has now. [onNotSaved] gets the reason when a change was refused. */
// region live-list
@Composable
fun AnnotationCount(session: PdfReaderModel.Session, onNotSaved: (reason: String) -> Unit) {
    val notSaved by rememberUpdatedState(onNotSaved)
    val rows by produceState<List<AnnotationInfo>?>(null, session) {
        try {
            val annotations = session.viewer.annotations(session.document)
            coroutineScope {
                // Subscribed before the first read, so no change falls between the two.
                launch(start = CoroutineStart.UNDISPATCHED) {
                    annotations.observeEvents().collect { event ->
                        when (event) {
                            is AnnotationEventCreated, is AnnotationEventUpdated, is AnnotationEventDeleted,
                            is AnnotationEventReordered, is AnnotationEventResynced,
                            -> value = annotations.list()
                            // The change is already gone from the page.
                            is AnnotationEventWriteFailed -> notSaved(event.error.message)
                            else -> Unit
                        }
                    }
                }
                annotations.whenSynced()
                value = annotations.list()
            }
        } catch (e: PdfException) {
            Log.w("Reader", e.detail) // the document closed, say
        }
    }
    BasicText(rows?.let { "${it.size} annotations" } ?: "Loading…")
}
// endregion
