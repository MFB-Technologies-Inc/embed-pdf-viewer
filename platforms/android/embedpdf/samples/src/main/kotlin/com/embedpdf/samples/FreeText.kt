package com.embedpdf.samples

import android.util.Log
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.absoluteOffset
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.AbsoluteAlignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.unit.dp
import com.embedpdf.AnnotationCapability
import com.embedpdf.AnnotationEventEditingChanged
import com.embedpdf.AnnotationInfo
import com.embedpdf.PdfException
import com.embedpdf.ToolId
import com.embedpdf.annotations
import com.embedpdf.compose.PdfReader
import com.embedpdf.models.PdfReaderModel
import com.embedpdf.models.localRect
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.launch

// An editor over a free text box while its text is being edited.

/** A reader that shows an editor over the free text box being edited. */
// region free-text
@Composable
fun FreeTextReader(model: PdfReaderModel) {
    val phase by model.phase.collectAsState()
    val session = (phase as? PdfReaderModel.Phase.Ready)?.session
    var edited by remember(session) { mutableStateOf<AnnotationInfo?>(null) }
    // Held here, not in the editor, which leaves the composition when its page scrolls away.
    var text by remember(edited?.annotationRef) { mutableStateOf(edited?.contents.orEmpty()) }
    val annotations by produceState<AnnotationCapability?>(null, session) {
        value = null
        if (session == null) return@produceState
        try {
            val capability = session.viewer.annotations(session.document)
            value = capability
            // The FREE_TEXT tool, beginTextEdit and a tap outside the box all report here.
            coroutineScope {
                var reported = false
                launch(start = CoroutineStart.UNDISPATCHED) {
                    capability.observeEvents().collect { event ->
                        if (event is AnnotationEventEditingChanged) {
                            reported = true
                            edited = event.annotationRef?.let { capability.get(it) }
                        }
                    }
                }
                // An edit that was open before this composition, as after a rotation. An event since
                // then is newer.
                val open = capability.drafts.editingRef()?.let { capability.get(it) }
                if (!reported) edited = open
            }
        } catch (e: PdfException) {
            Log.w("Reader", e.detail) // the document closed, say
        }
    }
    PdfReader(
        model,
        Modifier.fillMaxSize(),
        tools = listOf(ToolId.POINTER, ToolId.FREE_TEXT),
        pageOverlay = { visiblePage, shown ->
            val box = edited
            val info = shown.pageInfo(visiblePage)
            val capability = annotations
            if (box != null && box.page == visiblePage.page && info != null && capability != null) {
                val rect = visiblePage.localRect(box.rect, info)
                // Offsets count from the page's left edge, in a right-to-left layout too.
                Box(Modifier.fillMaxSize(), contentAlignment = AbsoluteAlignment.TopLeft) {
                    key(box.annotationRef) {
                        FreeTextEditor(
                            capability,
                            box,
                            text,
                            onTextChange = { text = it },
                            Modifier.absoluteOffset(rect.left.dp, rect.top.dp).size(rect.width().dp, rect.height().dp),
                        )
                    }
                }
            }
        },
    )
}

@Composable
private fun FreeTextEditor(
    annotations: AnnotationCapability,
    box: AnnotationInfo,
    text: String,
    onTextChange: (String) -> Unit,
    modifier: Modifier,
) {
    val focus = remember { FocusRequester() }
    val scope = rememberCoroutineScope()
    BasicTextField(
        value = text,
        onValueChange = { typed ->
            onTextChange(typed)
            scope.launch {
                try {
                    annotations.drafts.draftContents(typed, box.annotationRef)
                } catch (e: PdfException) {
                    Log.w("Reader", e.detail)
                }
            }
        },
        modifier = modifier
            // Opaque: the page image under the editor still shows the text.
            .background(Color.White)
            .focusRequester(focus)
            // Keeps the editor's taps off the page, where a tap ends the edit.
            .pointerInput(Unit) { detectTapGestures { } },
    )
    LaunchedEffect(Unit) { focus.requestFocus() }
}
// endregion
