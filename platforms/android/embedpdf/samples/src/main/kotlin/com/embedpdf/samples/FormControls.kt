package com.embedpdf.samples

import android.content.ActivityNotFoundException
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts.PickVisualMedia
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.absoluteOffset
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.text.BasicText
import androidx.compose.material3.Button
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.AbsoluteAlignment
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.embedpdf.FormCapability
import com.embedpdf.FormEventFocusChanged
import com.embedpdf.FormField
import com.embedpdf.FormFieldRef
import com.embedpdf.FormFillControlImage
import com.embedpdf.FormFillControlText
import com.embedpdf.PdfException
import com.embedpdf.StageRevealOptions
import com.embedpdf.StageVisiblePage
import com.embedpdf.compose.PdfReader
import com.embedpdf.form
import com.embedpdf.models.PdfReaderModel
import com.embedpdf.models.localRect
import com.embedpdf.stage
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.IOException

// Controls an app adds on top of a form, and the screen around a kiosk.

// region next-tag
/** Calls [show] with the next required field that's still empty, now and after each change. */
suspend fun followNextRequired(session: PdfReaderModel.Session, show: (FormFieldRef?) -> Unit) {
    val form = session.viewer.form(session.document)
    // Before the fields are read, nothing is missing.
    form.refresh()
    show(form.validate().missing.firstOrNull { !it.readOnly }?.fieldRef)
    form.observeEvents().collect { show(form.validate().missing.firstOrNull { !it.readOnly }?.fieldRef) }
}

/** Call it from `pageOverlay` with the field [followNextRequired] found. */
@Composable
fun NextFieldTag(visiblePage: StageVisiblePage, session: PdfReaderModel.Session, next: FormFieldRef?) {
    val info = session.pageInfo(visiblePage) ?: return
    val items by (session.form ?: return).items(visiblePage.page).collectAsState()
    val item = items.firstOrNull { it.fieldRef == next } ?: return
    val scope = rememberCoroutineScope()
    val box = visiblePage.localRect(item.bounds, info)
    Box(Modifier.fillMaxSize(), contentAlignment = AbsoluteAlignment.TopLeft) {
        BasicText(
            "Next",
            Modifier
                .absoluteOffset(box.left.dp, (box.top - 20f).dp)
                .background(Color.Yellow)
                .clickable(role = Role.Button) { scope.launch { goTo(session, item.fieldRef) } },
        )
    }
}

/** Puts the cursor in a field, or brings its first box into view when it takes none. */
suspend fun goTo(session: PdfReaderModel.Session, field: FormFieldRef) {
    val form = session.viewer.form(session.document)
    if (form.focus(field)) return
    val box = form.widgets(field).firstOrNull() ?: return
    session.viewer.stage(session.document).reveal(box.page, StageRevealOptions(rect = box.bounds))
}
// endregion

/** Adds a button that empties each filled-in text field. Call it from `pageOverlay`. */
@Composable
fun ClearButtons(visiblePage: StageVisiblePage, session: PdfReaderModel.Session) {
    // region clear-button
    val form = session.form ?: return
    val info = session.pageInfo(visiblePage) ?: return
    val items by form.items(visiblePage.page).collectAsState()
    val scope = rememberCoroutineScope()
    Box(Modifier.fillMaxSize(), contentAlignment = AbsoluteAlignment.TopLeft) {
        for (item in items.filter { it.control is FormFillControlText && !it.disabled && !it.empty }) {
            val box = visiblePage.localRect(item.bounds, info)
            BasicText(
                "✕",
                Modifier
                    .absoluteOffset((box.right - 20f).dp, box.top.dp)
                    .semantics { contentDescription = "Clear ${item.label}" }
                    .clickable(role = Role.Button) {
                        scope.launch {
                            // Replaces the text in an open editor too.
                            form.commitText("", item)
                            form.focus(item)
                        }
                    },
            )
        }
    }
    // endregion
}

/** Lets people choose and remove the picture of an image field. Call it from `pageOverlay`. */
@Composable
fun PictureButtons(visiblePage: StageVisiblePage, session: PdfReaderModel.Session) {
    // region picture-button
    val info = session.pageInfo(visiblePage) ?: return
    val items by (session.form ?: return).items(visiblePage.page).collectAsState()
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var chosen by remember { mutableStateOf<FormFieldRef?>(null) }

    suspend fun put(field: FormFieldRef, picture: ByteArray?) {
        try {
            session.viewer.form(session.document).setFieldImage(field, picture)
        } catch (e: PdfException) {
            println("the picture wasn't changed: ${e.detail}") // it's neither PNG nor JPEG, say
        }
    }

    val picker = rememberLauncherForActivityResult(PickVisualMedia()) { uri: Uri? ->
        val field = chosen
        if (uri != null && field != null) scope.launch {
            val bytes = withContext(Dispatchers.IO) {
                try {
                    context.contentResolver.openInputStream(uri)?.use { it.readBytes() }
                } catch (e: IOException) {
                    null
                }
            }
            if (bytes != null) put(field, bytes) else println("the photo couldn't be read")
        }
    }
    Box(Modifier.fillMaxSize(), contentAlignment = AbsoluteAlignment.TopLeft) {
        for (item in items.filter { !it.disabled }) {
            val control = item.control as? FormFillControlImage ?: continue
            val box = visiblePage.localRect(item.bounds, info)
            Row(Modifier.absoluteOffset(box.left.dp, box.bottom.dp)) {
                TextButton(onClick = {
                    chosen = item.fieldRef
                    try {
                        picker.launch(PickVisualMediaRequest(PickVisualMedia.ImageOnly))
                    } catch (e: ActivityNotFoundException) {
                        println("this device has no app for choosing a photo")
                    }
                }) { Text("Choose") }
                if (control.hasImage) TextButton(onClick = { scope.launch { put(item.fieldRef, null) } }) { Text("Remove") }
            }
        }
    }
    // endregion
}

// region kiosk-screen
/** The screen around a [FormKiosk]. [scope] is the `ViewModel`'s, so a send outlives the screen. */
@Composable
fun KioskScreen(kiosk: FormKiosk, scope: CoroutineScope) {
    val phase by kiosk.model.phase.collectAsState()
    val session = (phase as? PdfReaderModel.Phase.Ready)?.session
    val submitting by kiosk.submitting.collectAsState()
    var question by remember(session) { mutableStateOf("") }
    var missing by remember(session) { mutableStateOf(emptyList<FormField>()) }
    var changed by remember(session) { mutableStateOf(false) }
    var listing by remember(session) { mutableStateOf(false) }
    var thanks by remember { mutableStateOf(false) }

    LaunchedEffect(session) {
        if (session == null) return@LaunchedEffect
        try {
            val form = session.viewer.form(session.document)
            form.refresh()
            val blank = form.exportValues()
            suspend fun read(form: FormCapability) {
                missing = form.validate().missing.filter { !it.readOnly }
                changed = form.exportValues() != blank
            }
            read(form)
            form.observeEvents().collect { event ->
                if (event is FormEventFocusChanged) question = event.field?.let { it.alternateName ?: it.name }.orEmpty() else read(form)
            }
        } catch (e: PdfException) {
            if (e.code != PdfException.Code.INSTANCE_CLOSED) throw e // the next person's form replaced this one
        }
    }

    Box {
        Column {
            Text(question.ifEmpty { "Tap a field to answer it" })
            PdfReader(kiosk.model, Modifier.weight(1f))
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                TextButton(enabled = changed && !submitting, onClick = { scope.launch { kiosk.start() } }) { Text("Clear") }
                Box {
                    TextButton(enabled = missing.isNotEmpty(), onClick = { listing = true }) { Text("${missing.size} left") }
                    DropdownMenu(expanded = listing, onDismissRequest = { listing = false }) {
                        for (field in missing) DropdownMenuItem(
                            text = { Text(field.alternateName ?: field.name) },
                            onClick = {
                                listing = false
                                if (session != null) scope.launch { goTo(session, field.fieldRef) }
                            },
                        )
                    }
                }
                Button(enabled = !submitting, onClick = {
                    scope.launch {
                        try {
                            thanks = kiosk.submit()
                            if (!thanks) question = "Some answers are missing or aren't valid."
                        } catch (e: Exception) {
                            question = "That didn't work. Please try again."
                        }
                    }
                }) { Text("Submit") }
            }
        }
        // A Surface takes the touches, so nothing under it can be filled in.
        if (submitting || thanks) Surface(Modifier.matchParentSize()) {
            Column(verticalArrangement = Arrangement.Center, horizontalAlignment = Alignment.CenterHorizontally) {
                Text(if (thanks) "Thank you!" else "Sending…")
                // The next person's empty form is already open behind this.
                if (thanks) Button(onClick = { thanks = false }) { Text("Start") }
            }
        }
    }
}
// endregion
