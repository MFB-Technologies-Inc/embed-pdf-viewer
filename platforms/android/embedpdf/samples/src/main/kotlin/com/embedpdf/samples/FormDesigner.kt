package com.embedpdf.samples

import android.util.Log
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.absoluteOffset
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.text.BasicText
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.AbsoluteAlignment
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.unit.dp
import com.embedpdf.AnnotationCapability
import com.embedpdf.AnnotationColor
import com.embedpdf.AnnotationInfo
import com.embedpdf.AnnotationRef
import com.embedpdf.DocumentInfo
import com.embedpdf.FormCapability
import com.embedpdf.FormEventFieldCreated
import com.embedpdf.FormField
import com.embedpdf.FormFieldRef
import com.embedpdf.FormFillItem
import com.embedpdf.FormLayerMode
import com.embedpdf.FormWidgetPlacement
import com.embedpdf.PageInfo
import com.embedpdf.PdfException
import com.embedpdf.PdfViewer
import com.embedpdf.StageRevealOptions
import com.embedpdf.StageVisiblePage
import com.embedpdf.ToolId
import com.embedpdf.annotations
import com.embedpdf.compose.PdfReader
import com.embedpdf.compose.ToolPicker
import com.embedpdf.form
import com.embedpdf.models.PdfReaderModel
import com.embedpdf.models.localRect
import com.embedpdf.stage
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.launch
import org.json.JSONObject

// A screen that designs a form: what design mode leaves out, a palette, a settings panel and a field list.

// region designed-fields
/** Draws what design mode leaves out on one page. Pass it to `PdfReader`'s `pageOverlay`. */
@Composable
fun DesignedFields(visiblePage: StageVisiblePage, session: PdfReaderModel.Session) {
    val info = session.pageInfo(visiblePage) ?: return
    val page = visiblePage.page
    val boxes by produceState(emptyList<Pair<AnnotationInfo, FormFillItem>>(), session, page) {
        followDesign(session) { form, annotations ->
            value = if (!form.isDesigning()) emptyList() else form.widgets(page).mapNotNull { item ->
                // `list()` leaves form boxes out, so ask for each one.
                item.annotationRef?.let { annotations.get(it) }?.let { it to item }
            }
        }
    }
    // Nothing here handles touches, so every tap still reaches the tool under it.
    Box(Modifier.fillMaxSize().clearAndSetSemantics {}, contentAlignment = AbsoluteAlignment.TopLeft) {
        for ((box, item) in boxes) DesignedField(box, item, visiblePage, info)
    }
}

@Composable
private fun DesignedField(box: AnnotationInfo, item: FormFillItem, visiblePage: StageVisiblePage, info: PageInfo) {
    val place = visiblePage.localRect(box.rect, info)
    // dp per page point. `frame` is the box before its turn, in page points.
    val scale = visiblePage.localRect(box.rect.copy(width = 1.0, height = 1.0), info).width()
    val look = JSONObject(item.lookJson)
    val tint = box.accent?.let { cssHex(it.color) }
    val edge = tint ?: box.outline?.let { outline -> outline.color?.let(::cssHex) ?: Color.Blue }
    Box(
        Modifier.absoluteOffset(place.left.dp, place.top.dp).size(place.width().dp, place.height().dp),
        contentAlignment = Alignment.Center,
    ) {
        Box(
            Modifier
                .requiredSize((item.frame.width * scale).dp, (item.frame.height * scale).dp)
                .rotate((item.rotation + visiblePage.transform.rotation).toFloat())
                .background(tint?.copy(alpha = box.accent!!.strength.toFloat().coerceIn(0f, 1f)) ?: Color.Transparent)
                .border(1.dp, edge ?: Color.Transparent)
                .padding(horizontal = (2 * scale).dp),
            contentAlignment = when (box.placeholder?.align ?: look.optString("textAlign")) {
                "center" -> Alignment.Center
                "right" -> AbsoluteAlignment.CenterRight
                else -> AbsoluteAlignment.CenterLeft
            },
        ) {
            box.placeholder?.let { placeholder ->
                val points = look.optDouble("fontSize", 12.0).let { if (it > 0) it else 12.0 }
                val height = minOf(points * scale, item.frame.height * scale * 0.7)
                BasicText(
                    placeholder.text,
                    style = TextStyle(
                        color = cssHex(placeholder.color) ?: Color.Gray,
                        fontSize = with(LocalDensity.current) { height.dp.toSp() },
                    ),
                    maxLines = 1,
                )
            }
        }
    }
}

/** Reads `#rrggbb` only. A setting or a group can hold any other CSS color, such as `rgb(31 42 68 / 0.55)`. */
private fun cssHex(css: String): Color? = AnnotationColor.fromHex(css)?.let { Color(it.toColorInt()) }

/** Calls [read] now and after every change to a box, a group, the selection or the tool, until the document closes. */
suspend fun followDesign(session: PdfReaderModel.Session, read: suspend (FormCapability, AnnotationCapability) -> Unit) {
    try {
        val form = session.viewer.form(session.document)
        val annotations = session.viewer.annotations(session.document)
        coroutineScope {
            val changes = Channel<Unit>(Channel.CONFLATED)
            // Undispatched, so it listens before the first read. Moving a box sends no form event, but it does send this.
            launch(start = CoroutineStart.UNDISPATCHED) {
                annotations.drafts.observeOverlayChanges().collect { changes.trySend(Unit) }
                changes.close()
            }
            read(form, annotations)
            for (change in changes) read(form, annotations)
        }
    } catch (e: PdfException) {
        Log.w("Designer", e.detail) // the document closed, say
    }
}
// endregion

// region designer
private val palette = listOf(
    ToolId.FORM_EDIT, ToolId.FORM_TEXT, ToolId.FORM_CHECKBOX, ToolId.FORM_RADIO, ToolId.FORM_COMBOBOX, ToolId.FORM_SIGNATURE,
)

/** Pass a [model] with `TOOLS` and `FORMS`, and your panel for one field's settings in [settings]. */
@Composable
fun FormDesigner(model: PdfReaderModel, settings: @Composable (FormCapability, FormField) -> Unit) {
    val phase by model.phase.collectAsState()
    val session = (phase as? PdfReaderModel.Phase.Ready)?.session
    val scope = rememberCoroutineScope()
    var form by remember(session) { mutableStateOf<FormCapability?>(null) }
    var canDesign by remember(session) { mutableStateOf(false) }
    var selected by remember(session) { mutableStateOf(emptyList<AnnotationInfo>()) }
    // null while nothing is selected, or boxes of several fields are.
    var field by remember(session) { mutableStateOf<FormField?>(null) }
    LaunchedEffect(session) {
        if (session != null) followDesign(session) { designed, annotations ->
            form = designed
            canDesign = designed.canDesign()
            selected = annotations.selected()
            field = designed.selectedField()
        }
    }
    val designing = session?.form?.mode?.collectAsState()?.value == FormLayerMode.DESIGN

    Column {
        val tools = session?.tools
        if (tools != null) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text("Fill in")
                Switch(
                    checked = !designing,
                    enabled = canDesign,
                    onCheckedChange = { fill ->
                        scope.launch {
                            if (fill) {
                                tools.activateDefault()
                            } else {
                                session.form?.commitDrafts()
                                tools.activate(ToolId.FORM_EDIT)
                            }
                        }
                    },
                )
            }
            // Shows which tool is active, and goes back to filling in when it's tapped again.
            if (designing) ToolPicker(tools, palette, label = { it.value.removePrefix("form-") })
        }
        Row(Modifier.weight(1f)) {
            PdfReader(
                model,
                Modifier.weight(1f),
                pageOverlay = { visiblePage, shown ->
                    DesignedFields(visiblePage, shown)
                    val info = shown.pageInfo(visiblePage)
                    if (info != null) {
                        Box(Modifier.fillMaxSize(), contentAlignment = AbsoluteAlignment.TopLeft) {
                            for (box in selected.filter { it.page == visiblePage.page }) {
                                val rect = visiblePage.localRect(box.rect, info)
                                Box(
                                    Modifier
                                        .absoluteOffset(rect.left.dp, rect.top.dp)
                                        .size(rect.width().dp, rect.height().dp)
                                        .border(2.dp, Color.Blue),
                                )
                            }
                        }
                    }
                },
            )
            val designed = form
            val chosen = field
            if (designing && designed != null && chosen != null) Box(Modifier.width(280.dp)) { settings(designed, chosen) }
        }
    }
}
// endregion

// region field-list
/** The form's boxes by page. A tap takes the designer to one. */
@Composable
fun FieldList(session: PdfReaderModel.Session, modifier: Modifier = Modifier) {
    val scope = rememberCoroutineScope()
    val rows by produceState(emptyList<Triple<Int, String, AnnotationRef>>(), session) {
        followDesign(session) { form, _ ->
            val numbers = session.viewer.pages(session.document).withIndex().associate { (index, info) -> info.page to index + 1 }
            value = form.fields().flatMap { field ->
                // A radio group is listed once for each button.
                field.widgets.mapNotNull { box ->
                    val number = numbers[box.page] ?: return@mapNotNull null
                    box.annotationRef?.let { Triple(number, field.name, it) }
                }
            }.sortedBy { it.first }
        }
    }
    LazyColumn(modifier) {
        items(rows) { (page, name, box) ->
            Text("Page $page: $name", Modifier.fillMaxWidth().clickable { scope.launch { show(session, box) } }.padding(12.dp))
        }
    }
}

private suspend fun show(session: PdfReaderModel.Session, box: AnnotationRef) {
    try {
        val form = session.viewer.form(session.document)
        // Boxes can be selected in design mode only.
        if (!form.isDesigning()) session.tools?.activate(ToolId.FORM_EDIT)
        session.viewer.annotations(session.document).selection.select(listOf(box))
        val anchor = form.widgetAnchor(box) ?: return
        session.viewer.stage(session.document).reveal(anchor.page, StageRevealOptions(rect = anchor.bounds))
    } catch (e: PdfException) {
        Log.w("Designer", e.detail) // the document closed, or the user may not design it
    }
}
// endregion

/** Selects what the app's own code makes, so people can drag it into place. */
fun selectNewFields(viewer: PdfViewer, document: DocumentInfo, scope: CoroutineScope) = scope.launch {
    // region select-new
    val form = viewer.form(document)
    val selection = viewer.annotations(document).selection
    form.observeEvents().collect { event ->
        val box = (event as? FormEventFieldCreated)?.field?.widgets?.firstOrNull()?.annotationRef
        // Only design mode knows the boxes.
        if (box != null && form.isDesigning()) selection.select(listOf(box))
    }
    // endregion
}

/** Adds a box to a field and selects it. */
suspend fun addAndSelectBox(viewer: PdfViewer, document: DocumentInfo, field: FormFieldRef) {
    // region select-box
    // Another box of a field sends no FormEventFieldCreated, so select it here.
    val added = viewer.form(document).addWidget(field, FormWidgetPlacement())
    val box = added.field.widgets.last().annotationRef ?: return
    viewer.annotations(document).selection.select(listOf(box))
    // endregion
}
