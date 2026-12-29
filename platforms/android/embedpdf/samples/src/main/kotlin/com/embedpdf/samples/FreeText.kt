package com.embedpdf.samples

import android.util.Log
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.absoluteOffset
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.MutableState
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
import androidx.compose.ui.graphics.isSpecified
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.isCtrlPressed
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.embedpdf.AnnotationCapability
import com.embedpdf.AnnotationColor
import com.embedpdf.AnnotationEventEditingChanged
import com.embedpdf.AnnotationInfo
import com.embedpdf.AnnotationRef
import com.embedpdf.AnnotationRichText
import com.embedpdf.AnnotationSelectionCapability
import com.embedpdf.AnnotationTextFormat
import com.embedpdf.FreeTextAnnotationPatch
import com.embedpdf.PageInfo
import com.embedpdf.PdfException
import com.embedpdf.StageVisiblePage
import com.embedpdf.ToolId
import com.embedpdf.annotations
import com.embedpdf.compose.PdfReader
import com.embedpdf.models.PdfReaderModel
import com.embedpdf.models.geometry
import com.embedpdf.models.localRect
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonPrimitive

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

/** The box's font, size and color, for an editor over it on [page]. */
// region editor-look
fun editorStyle(box: AnnotationInfo.FreeText, page: StageVisiblePage, info: PageInfo, density: Density): TextStyle {
    val name = box.fontFamily.lowercase()
    val dpPerPoint = page.transform.viewWidth / page.geometry(info).displaySize.width
    return TextStyle(
        color = Color(box.fontColor.toColorInt()),
        // From dp, so the font size in the system settings doesn't change it.
        fontSize = with(density) { (box.fontSize * dpPerPoint).dp.toSp() },
        fontWeight = if ("bold" in name) FontWeight.Bold else FontWeight.Normal,
        fontStyle = if ("italic" in name || "oblique" in name) FontStyle.Italic else FontStyle.Normal,
        fontFamily = when {
            name.startsWith("times") -> FontFamily.Serif
            name.startsWith("courier") -> FontFamily.Monospace
            else -> FontFamily.SansSerif
        },
    )
}
// endregion

/** What an editor of styled text holds, as the annotation takes it. */
// region styled-typing
fun AnnotatedString.toRichText(): AnnotationRichText {
    var start = 0
    val paragraphs = text.split('\n').map { line ->
        val end = start + line.length
        AnnotationRichText.Paragraph(runs(start, end)).also { start = end + 1 }
    }
    return AnnotationRichText(paragraphs = paragraphs)
}

/** One run for each stretch between two places where a style starts or ends. */
private fun AnnotatedString.runs(start: Int, end: Int): List<AnnotationRichText.Run> {
    val cuts = spanStyles.flatMap { listOf(it.start, it.end) }.filter { it in start..end } + start + end
    return cuts.distinct().sorted().zipWithNext { from, to ->
        val style = spanStyles.filter { it.start <= from && it.end >= to }.fold(SpanStyle()) { all, span -> all.merge(span.item) }
        val keys = buildMap {
            if ((style.fontWeight ?: FontWeight.Normal) >= FontWeight.SemiBold) put("weight", JsonPrimitive(700))
            if (style.fontStyle == FontStyle.Italic) put("italic", JsonPrimitive(true))
            if (style.color.isSpecified) put("color", JsonPrimitive(AnnotationColor.fromColorInt(style.color.toArgb()).hex))
            if (style.textDecoration?.contains(TextDecoration.Underline) == true) {
                put("decoration", JsonArray(listOf(JsonPrimitive("underline"))))
            }
        }
        AnnotationRichText.Run(text.substring(from, to), keys.ifEmpty { null })
    }
}

suspend fun saveStyledText(annotations: AnnotationCapability, ref: AnnotationRef, typed: AnnotatedString) {
    annotations.drafts.endTextEdit()
    annotations.update(ref, FreeTextAnnotationPatch(richText = typed.toRichText()))
}
// endregion

/** An editor over [box] with buttons and shortcuts that format the selected letters. */
// region formatting-editor
@Composable
fun FormattingEditor(
    annotations: AnnotationCapability,
    box: AnnotationInfo,
    state: MutableState<TextFieldValue>, // the reader's, because the editor leaves the composition when its page scrolls away
    width: Dp,
    height: Dp,
    modifier: Modifier = Modifier,
) {
    val focus = remember { FocusRequester() }
    val scope = rememberCoroutineScope()
    var typed by state
    // One call after the other, in the order they were made: a format needs the text before it.
    val inOrder = remember { Mutex() }
    fun run(action: suspend () -> Unit) {
        scope.launch {
            try {
                inOrder.withLock { action() }
            } catch (e: PdfException) {
                Log.w("Reader", e.detail)
            }
        }
    }
    fun format(action: suspend (AnnotationSelectionCapability) -> Unit) {
        val letters = typed.selection
        if (letters.collapsed) return // with only a cursor a format does nothing
        run {
            annotations.drafts.setTextSelection(letters.min until letters.max, box.annotationRef)
            action(annotations.selection)
        }
    }
    Column(modifier) {
        BasicTextField(
            value = typed,
            onValueChange = { next ->
                val changed = next.text != typed.text // false when only the cursor moved
                typed = next
                if (changed) run { annotations.drafts.draftContents(next.text, box.annotationRef) }
            },
            modifier = Modifier
                .size(width, height)
                .background(Color.White)
                .focusRequester(focus)
                .onPreviewKeyEvent { event ->
                    val format = when (event.key) {
                        Key.B -> AnnotationTextFormat.BOLD
                        Key.I -> AnnotationTextFormat.ITALIC
                        Key.U -> AnnotationTextFormat.UNDERLINE
                        else -> null
                    }
                    if (format == null || !event.isCtrlPressed) return@onPreviewKeyEvent false
                    if (event.type == KeyEventType.KeyDown) format { it.toggle(format) }
                    true
                }
                // Keeps the editor's taps off the page, where a tap ends the edit.
                .pointerInput(Unit) { detectTapGestures { } },
        )
        Row(Modifier.background(Color.White)) {
            TextButton(onClick = { format { it.toggle(AnnotationTextFormat.BOLD) } }) { Text("Bold") }
            TextButton(onClick = { format { it.toggle(AnnotationTextFormat.ITALIC) } }) { Text("Italic") }
            TextButton(onClick = {
                format { it.update(FreeTextAnnotationPatch(fontColor = AnnotationColor("#d0021b"))) }
            }) { Text("Red") }
        }
    }
    LaunchedEffect(Unit) { focus.requestFocus() }
}
// endregion
