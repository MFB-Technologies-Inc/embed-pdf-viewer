package com.embedpdf.samples

import android.util.Log
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Slider
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.embedpdf.AnnotationColor
import com.embedpdf.AnnotationEventCreated
import com.embedpdf.AnnotationEventDeleted
import com.embedpdf.AnnotationEventReordered
import com.embedpdf.AnnotationEventResynced
import com.embedpdf.AnnotationEventSelectionChanged
import com.embedpdf.AnnotationEventUpdated
import com.embedpdf.AnnotationEventWriteFailed
import com.embedpdf.AnnotationInfo
import com.embedpdf.AnnotationSelectionProps
import com.embedpdf.PdfException
import com.embedpdf.ToolId
import com.embedpdf.annotationInfo
import com.embedpdf.annotations
import com.embedpdf.models.PdfReaderModel
import com.embedpdf.models.ToolModel
import java.text.DateFormat
import java.util.Date
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.launch
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.floatOrNull
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put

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

/** A control for each thing the selected annotations can change. */
// region style-panel
@Composable
fun StylePanel(session: PdfReaderModel.Session, modifier: Modifier = Modifier) {
    val scope = rememberCoroutineScope()
    val now by produceState<AnnotationSelectionProps?>(null, session) {
        try {
            val annotations = session.viewer.annotations(session.document)
            suspend fun read() {
                // No panel for locked annotations, or without the right to change them.
                val canUpdate = annotations.selected().any { annotations.canUpdate(it.annotationRef) }
                value = if (canUpdate) annotations.selection.props() else null
            }
            coroutineScope {
                launch(start = CoroutineStart.UNDISPATCHED) {
                    annotations.observeEvents().collect { event ->
                        when (event) {
                            is AnnotationEventSelectionChanged, is AnnotationEventUpdated, is AnnotationEventDeleted,
                            is AnnotationEventResynced,
                            -> read()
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
    fun write(patch: JsonObject) {
        scope.launch {
            try {
                val result = session.viewer.annotations(session.document).selection.update(patch.toString())
                for (failure in result.failed) Log.w("Reader", failure.error.message)
            } catch (e: PdfException) {
                Log.w("Reader", e.detail)
            }
        }
    }

    val props = now ?: return
    val values = remember(props) { Json.parseToJsonElement(props.valuesJson).jsonObject }
    Column(modifier.verticalScroll(rememberScrollState())) {
        for (property in props.properties) {
            val spec = remember(property) { Json.parseToJsonElement(property.propertyJson).jsonObject }
            val value = values[property.key] as? JsonPrimitive // null for a value that isn't set
            // Different values across the selection. The control shows the first one's.
            val label = if (property.key in props.mixed) "${property.label} (mixed)" else property.label
            when (property.control) {
                "color" -> Swatches(label, value?.contentOrNull, spec["allowsNone"]?.jsonPrimitive?.booleanOrNull == true) {
                    write(buildJsonObject { put(property.key, it) })
                }
                "number" -> NumberSlider(label, value?.floatOrNull, spec) {
                    write(buildJsonObject { put(property.key, it) })
                }
                // A line has an ending at each end, and `update` ignores orientation. Both need a control of their own.
                "choice" -> if (property.key != "lineEndings" && property.key != "orientation") {
                    val cloudy = property.key == "borderStyle" && ((values["cloudyIntensity"] as? JsonPrimitive)?.floatOrNull ?: 0f) > 0f
                    Choice(label, if (cloudy) "cloudy" else value?.contentOrNull, spec) { write(choicePatch(property.key, it, spec)) }
                }
                else -> Unit // flags, text, formats and links, and what a later release adds
            }
        }
    }
}

private fun choicePatch(key: String, option: String, spec: JsonObject) = buildJsonObject {
    put(key, option)
    if (key == "subtype" && option == "highlight") put("blendMode", "multiply")
    if (key == "borderStyle") {
        // Three fields make one border.
        put(key, if (option == "dashed") "dashed" else "solid")
        put("dashArray", if (option == "dashed") JsonArray(listOf(JsonPrimitive(3), JsonPrimitive(3))) else JsonNull)
        if (spec["cloudy"]?.jsonPrimitive?.booleanOrNull == true) {
            put("cloudyIntensity", if (option == "cloudy") JsonPrimitive(1) else JsonNull)
        }
    }
}

@Composable
private fun Swatches(label: String, current: String?, allowsNone: Boolean, onPick: (String?) -> Unit) {
    Text(label)
    Row {
        for (hex in listOf("#000000", "#d0021b", "#1f6feb", "#2e7d32", "#ffd400")) {
            Box(
                Modifier
                    .padding(4.dp)
                    .size(32.dp)
                    .background(Color(AnnotationColor(hex).toColorInt()))
                    .border(if (hex == current) 3.dp else 1.dp, Color.Gray)
                    .clickable { onPick(hex) },
            )
        }
        if (allowsNone) TextButton(onClick = { onPick(null) }) { Text("None") }
    }
}

@Composable
private fun NumberSlider(label: String, current: Float?, spec: JsonObject, onPick: (Float) -> Unit) {
    val least = spec["min"]?.jsonPrimitive?.floatOrNull ?: 0f
    val most = spec["max"]?.jsonPrimitive?.floatOrNull ?: 100f
    var dragged by remember(current) { mutableFloatStateOf((current ?: least).coerceIn(least, most)) }
    Text("$label: $dragged")
    // Writes once, when the finger lifts: each write is a step to undo.
    Slider(dragged, onValueChange = { dragged = it }, valueRange = least..most, onValueChangeFinished = { onPick(dragged) })
}

@Composable
private fun Choice(label: String, current: String?, spec: JsonObject, onPick: (String) -> Unit) {
    var open by remember { mutableStateOf(false) }
    Box {
        TextButton(onClick = { open = true }) { Text("$label: ${current ?: "none"}") }
        DropdownMenu(open, onDismissRequest = { open = false }) {
            for (option in spec["options"]?.jsonArray.orEmpty()) {
                val name = option.jsonObject.getValue("label").jsonPrimitive.content
                DropdownMenuItem(
                    text = { Text(name) },
                    onClick = {
                        open = false
                        onPick(option.jsonObject.getValue("value").jsonPrimitive.content)
                    },
                )
            }
        }
    }
}
// endregion

/** A button for each tool that has a label in its `meta`, and a width for the active one. */
// region tool-bar
@Composable
fun AnnotationToolBar(session: PdfReaderModel.Session, tools: ToolModel, modifier: Modifier = Modifier) {
    val scope = rememberCoroutineScope()
    val active by tools.activeToolId.collectAsState()
    val usable by tools.usable.collectAsState()
    LaunchedEffect(tools) { tools.run() } // keeps `usable` current, which a ToolPicker does otherwise
    val buttons by produceState(emptyList<Pair<ToolId, JsonObject>>(), session) {
        try {
            value = session.viewer.annotations(session.document).tools.tools().mapNotNull { tool ->
                val meta = Json.parseToJsonElement(tool.toolJson).jsonObject["meta"] as? JsonObject
                meta?.takeIf { "label" in it }?.let { ToolId(tool.id) to it }
            }
        } catch (e: PdfException) {
            Log.w("Reader", e.detail)
        }
    }
    Row(modifier, verticalAlignment = Alignment.CenterVertically) {
        for ((id, meta) in buttons) {
            val enabled = id in usable || id == active
            val color = meta["color"]?.jsonPrimitive?.contentOrNull?.let(AnnotationColor::fromHex)
            Text(
                meta.getValue("label").jsonPrimitive.content,
                Modifier
                    // A tap on the active one goes back to the pointer.
                    .clickable(enabled) { scope.launch { tools.buttonTapped(id) } }
                    .alpha(if (enabled) 1f else 0.4f)
                    .padding(12.dp),
                color = color?.let { Color(it.toColorInt()) } ?: Color.Unspecified,
                fontWeight = if (id == active) FontWeight.Bold else null,
            )
        }
        active?.let { ToolWidth(session, it, Modifier.weight(1f)) }
    }
}

/** The line width [tool] draws with next. Nothing for a tool without one. */
@Composable
fun ToolWidth(session: PdfReaderModel.Session, tool: ToolId, modifier: Modifier = Modifier) {
    val scope = rememberCoroutineScope()
    var width by remember(session, tool) { mutableStateOf<Float?>(null) }
    LaunchedEffect(session, tool) {
        try {
            val defaults = Json.parseToJsonElement(session.viewer.annotations(session.document).tools.defaults(tool))
            width = ((defaults as? JsonObject)?.get("strokeWidth") as? JsonPrimitive)?.floatOrNull
        } catch (e: PdfException) {
            Log.w("Reader", e.detail) // the pointer isn't an annotation tool, for example
        }
    }
    Slider(
        value = width ?: return,
        onValueChange = { width = it },
        modifier = modifier,
        valueRange = 0.5f..30f,
        onValueChangeFinished = {
            scope.launch {
                try {
                    val changes = buildJsonObject { put("strokeWidth", width) }
                    session.viewer.annotations(session.document).tools.updateDefaults(changes.toString(), tool)
                } catch (e: PdfException) {
                    Log.w("Reader", e.detail)
                }
            }
        },
    )
}
// endregion

/** What happened to the document's annotations since this was shown, newest first. */
// region activity-log
@Composable
fun ActivityLog(session: PdfReaderModel.Session, modifier: Modifier = Modifier) {
    val lines = remember(session) { mutableStateListOf<String>() }
    LaunchedEffect(session) {
        try {
            session.viewer.annotations(session.document).observeEvents().collect { event ->
                val line = when (event) {
                    is AnnotationEventCreated -> "Added: ${describe(event.event.annotationInfo)}"
                    is AnnotationEventUpdated -> "Changed: ${describe(event.event.annotationInfo)}"
                    // Only the refs, and no user. The first is the annotation, the others went with it.
                    is AnnotationEventDeleted -> "Deleted one, with ${event.event.refs.size - 1} replies and popups"
                    else -> return@collect
                }
                lines.add(0, line)
                if (lines.size > 200) lines.removeAt(lines.lastIndex)
            }
        } catch (e: PdfException) {
            Log.w("Reader", e.detail)
        }
    }
    LazyColumn(modifier) { items(lines) { Text(it) } }
}

private fun describe(info: AnnotationInfo): String {
    val time = info.modifiedAt?.let { DateFormat.getTimeInstance().format(Date(it)) } ?: "no time"
    return "${info.subtype.value} by ${info.author ?: "nobody"}, $time"
}
// endregion
