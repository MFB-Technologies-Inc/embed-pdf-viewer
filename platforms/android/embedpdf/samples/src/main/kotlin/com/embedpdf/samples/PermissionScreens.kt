package com.embedpdf.samples

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.embedpdf.AnnotationRef
import com.embedpdf.DocumentInfo
import com.embedpdf.DocumentPermission
import com.embedpdf.PdfViewer
import com.embedpdf.SaveMode
import com.embedpdf.ToolId
import com.embedpdf.ViewerConfigBuilder
import com.embedpdf.annotations
import com.embedpdf.toolSwitcher
import kotlinx.coroutines.flow.onStart
import kotlinx.coroutines.launch

// Buttons and labels that follow what the user may do.

// region follow-checks
/** Drawing tools, and a delete button for the selected annotation, each on only while it would work. */
@Composable
fun AnnotationBar(viewer: PdfViewer, document: DocumentInfo) {
    val scope = rememberCoroutineScope()
    var canDraw by remember(document.id) { mutableStateOf(false) }
    var deletable by remember(document.id) { mutableStateOf<AnnotationRef?>(null) }
    LaunchedEffect(viewer, document.id) {
        attempt {
            val annotations = viewer.annotations(document)
            // Selecting, locking, unlocking and signing all change the answers.
            viewer.observeStateRevisions().onStart { emit(0) }.collect {
                canDraw = annotations.canCreate()
                deletable = annotations.selected().singleOrNull()?.annotationRef?.takeIf { annotations.canDelete(it) }
            }
        }
    }
    Row(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
        for ((label, tool) in listOf("Draw" to ToolId.INK, "Box" to ToolId.SQUARE)) {
            BasicText(
                label,
                Modifier.clickable(enabled = canDraw) {
                    scope.launch { attempt { viewer.toolSwitcher(document).activateTool(tool) } }
                },
            )
        }
        val ref = deletable
        BasicText(
            "Delete",
            Modifier.clickable(enabled = ref != null) {
                // The answer can be out of date by now, so a refusal is still possible.
                scope.launch { attempt { ref?.let { viewer.annotations(document).delete(it) } } }
            },
        )
    }
}
// endregion

// region view-only
/** Says why there are no tools, for a person who may only read this document. */
@Composable
fun ViewOnlyLabel(viewer: PdfViewer, document: DocumentInfo) {
    val viewOnly by produceState(false, viewer, document.id) {
        attempt {
            viewer.observeStateRevisions().onStart { emit(0) }.collect {
                value = listOf(
                    DocumentPermission.ANNOTATIONS_CREATE,
                    DocumentPermission.FORMS_FILL,
                    DocumentPermission.SIGN,
                    DocumentPermission.PAGES_ASSEMBLE,
                ).none { viewer.allows(it, document) }
            }
        }
    }
    if (viewOnly) BasicText("View only")
}
// endregion

// region change-role
/** Opens the same document again under the person's new rights. The caller closes the viewer it returns. */
suspend fun reopenWithScope(old: PdfViewer, document: DocumentInfo, name: String, scope: List<String>): PdfViewer {
    // Before anything else, so no edit is lost. It needs doc.download in the old scope.
    val bytes = old.save(document, SaveMode.INCREMENTAL)
    val viewer = PdfViewer(ViewerConfigBuilder().interaction().annotation().scope(scope))
    try {
        viewer.start()
        viewer.open(bytes, name = name)
    } catch (e: Throwable) {
        viewer.close()
        throw e
    }
    old.close() // or close(document), when others are open in it
    return viewer
}
// endregion
