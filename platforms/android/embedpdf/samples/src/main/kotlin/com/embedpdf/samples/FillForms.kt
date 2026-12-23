package com.embedpdf.samples

import android.app.DatePickerDialog
import android.view.View
import android.widget.EditText
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.absoluteOffset
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.AbsoluteAlignment
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.embedpdf.DocumentInfo
import com.embedpdf.DocumentPermission
import com.embedpdf.FormConfig
import com.embedpdf.FormEventFieldUpdated
import com.embedpdf.FormEventValidationRejected
import com.embedpdf.FormEventValueChanged
import com.embedpdf.FormField
import com.embedpdf.FormFieldFormatDate
import com.embedpdf.FormFieldRefFqn
import com.embedpdf.FormFieldSettingsPatch
import com.embedpdf.FormFillControlText
import com.embedpdf.FormFillItem
import com.embedpdf.FormFillableNone
import com.embedpdf.FormFocusNextOptions
import com.embedpdf.FormFocusTarget
import com.embedpdf.FormSetValueStatus
import com.embedpdf.FormSettingsPatch
import com.embedpdf.FormValueEntry
import com.embedpdf.FormValueInputChecked
import com.embedpdf.FormValueInputSelectedValues
import com.embedpdf.FormValueInputValue
import com.embedpdf.FormWidgetEvent
import com.embedpdf.PdfViewer
import com.embedpdf.Registration
import com.embedpdf.RenderConfig
import com.embedpdf.StageConfig
import com.embedpdf.StageRevealOptions
import com.embedpdf.StageVisiblePage
import com.embedpdf.ViewerConfig
import com.embedpdf.ViewerConfigBuilder
import com.embedpdf.form
import com.embedpdf.models.PdfReaderModel
import com.embedpdf.models.localRect
import com.embedpdf.stage
import java.text.SimpleDateFormat
import java.util.Calendar
import java.util.GregorianCalendar
import java.util.Locale
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.FlowPreview
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.debounce
import kotlinx.coroutines.flow.filter
import kotlinx.coroutines.launch

// Filling forms in: values, the cursor, dates, pictures, settings and a kiosk.

/** Writes one value of each shape, then clears one. */
suspend fun fillEveryKind(viewer: PdfViewer, document: DocumentInfo) {
    // region every-kind
    val form = viewer.form(document)
    form.setValues(
        listOf(
            FormValueEntry(FormFieldRefFqn("name"), FormValueInputValue("Dana Reyes")),
            FormValueEntry(FormFieldRefFqn("subscribe"), FormValueInputChecked(true)),
            // A checkbox with several widgets is checked by one widget's export value, as a radio group is.
            FormValueEntry(FormFieldRefFqn("contact"), FormValueInputValue("phone")),
            FormValueEntry(FormFieldRefFqn("plan"), FormValueInputValue("monthly")),
            // An option's `value`, not the `label` a dropdown shows.
            FormValueEntry(FormFieldRefFqn("country"), FormValueInputValue("nl")),
            FormValueEntry(FormFieldRefFqn("topics"), FormValueInputSelectedValues(listOf("news", "offers"))),
            // null clears a field; an empty list clears a list box.
            FormValueEntry(FormFieldRefFqn("comments"), FormValueInputValue(null)),
        ),
    )
    // endregion
}

/** Shows what the form says when it refuses a value. */
suspend fun showRefusals(viewer: PdfViewer, document: DocumentInfo, show: (String) -> Unit) {
    // region refusals
    viewer.form(document).observeEvents().collect { event ->
        if (event is FormEventValidationRejected) {
            show(event.messages.firstOrNull() ?: "${event.field.name} doesn't take that value")
        }
    }
    // endregion
}

/** Moves the cursor from Next and Previous buttons. */
suspend fun moveToNextField(viewer: PdfViewer, document: DocumentInfo, backward: Boolean): Boolean {
    // region next-field
    val form = viewer.form(document)
    // Skips what's filled in already, and goes round once from the other end.
    return form.focusNext(FormFocusNextOptions(backward = backward, empty = true, wrap = true))
    // endregion
}

/** Takes the user to the first field that still needs an answer. */
suspend fun goToFirstMissing(viewer: PdfViewer, document: DocumentInfo): Boolean {
    // region first-missing
    val form = viewer.form(document)
    val missing = form.validateValues().missing.firstOrNull() ?: return false
    if (!form.focus(missing.fieldRef)) {
        // Not a text field, so nothing took the cursor. Bring its first box into view instead.
        val box = form.widgets(missing.fieldRef).firstOrNull() ?: return true
        viewer.stage(document).reveal(box.page, StageRevealOptions(rect = box.bounds))
    }
    return true
    // endregion
}

// region date-text
/** Writes [date] in a date field's [pattern], such as `dd/mm/yyyy`. */
fun dateText(date: Calendar, pattern: String): String {
    // A PDF writes months as m and minutes as M, Java the other way round, and am or pm as tt.
    val javaPattern = pattern.replace("tt", "a").map { letter ->
        when (letter) {
            'm' -> 'M'
            'M' -> 'm'
            else -> letter
        }
    }.joinToString("")
    // The form reads month names in English.
    return SimpleDateFormat(javaPattern, Locale.ENGLISH).format(date.time)
}
// endregion

/** A calendar button over the right end of each date field: pass it to `PdfReader`'s `pageOverlay`. */
@Composable
fun DateFieldButtons(visiblePage: StageVisiblePage, session: PdfReaderModel.Session) {
    // region date-buttons
    val form = session.form ?: return
    val info = session.pageInfo(visiblePage) ?: return
    val items by form.items(visiblePage.page).collectAsState()
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    Box(Modifier.fillMaxSize(), contentAlignment = AbsoluteAlignment.TopLeft) {
        for (item in items.filter { !it.disabled && it.control is FormFillControlText }) {
            val format = item.format as? FormFieldFormatDate ?: continue
            val box = visiblePage.localRect(item.bounds, info)
            Box(
                Modifier
                    .absoluteOffset((box.right - 24f).dp, box.top.dp)
                    .size(24.dp, box.height().dp)
                    .semantics { contentDescription = "Choose a date for ${item.label}" }
                    .clickable(role = Role.Button) {
                        val today = Calendar.getInstance()
                        DatePickerDialog(
                            context,
                            { _, year, month, day ->
                                val text = dateText(GregorianCalendar(year, month, day), format.pattern)
                                scope.launch { form.commitText(text, item) }
                            },
                            today.get(Calendar.YEAR),
                            today.get(Calendar.MONTH),
                            today.get(Calendar.DAY_OF_MONTH),
                        ).show()
                    },
                contentAlignment = Alignment.Center,
            ) {
                BasicText("📅")
            }
        }
    }
    // endregion
}

/** Puts a picture in an image field, or takes it out with `null`. */
suspend fun fillImageField(viewer: PdfViewer, document: DocumentInfo, photo: ByteArray?): FormField {
    // region image-value
    // PNG, JPEG or a one-page PDF. `null` takes the picture out.
    return viewer.form(document).setFieldImage(FormFieldRefFqn("applicant.photo"), photo)
    // endregion
}

/** Changes how fields look, then turns the form read-only. */
suspend fun restyleForm(viewer: PdfViewer, document: DocumentInfo, readOnly: Boolean) {
    // region form-settings
    val form = viewer.form(document)
    form.updateSettings(
        FormSettingsPatch(
            fields = FormFieldSettingsPatch(tint = 0.1, tintColor = "#2563eb", required = "#dc2626"),
            // null leaves what may be filled in by hand as it is.
            fillable = if (readOnly) FormFillableNone else null,
        ),
    )
    // endregion
}

/** Fills in what the app knows about the user, by what each field is for. */
suspend fun prefillKnownValues(viewer: PdfViewer, document: DocumentInfo, email: String, company: String) {
    // region prefill
    val form = viewer.form(document)
    form.refresh()
    // The name comes from the viewer's identity, and the day of signing from the clock.
    form.prefill()
    // Everything else is the app's to write, by the purpose its author gave the field.
    val known = mapOf("email" to email, "organization" to company)
    val entries = form.fields().mapNotNull { field ->
        val value = known[field.purpose] ?: return@mapNotNull null
        val empty = (form.value(field.fieldRef) as? FormValueInputValue)?.value.isNullOrEmpty()
        if (empty && form.canFill(field.fieldRef)) FormValueEntry(field.fieldRef, FormValueInputValue(value)) else null
    }
    form.setValues(entries)
    // endregion
}

/** Fills the form in from the values an earlier session exported. */
suspend fun fillFromStoredValues(viewer: PdfViewer, document: DocumentInfo, valuesJson: String) {
    // region stored-values
    // {"applicant.name":"Dana Reyes","applicant.subscribe":true,"topics":["news"]}
    val result = viewer.form(document).importValues(valuesJson)
    for (skip in result.skipped) println("${skip.name}: ${skip.reason}")
    for (failure in result.failed) println("${failure.name}: ${failure.error.message}")
    // endregion
}

/** Saves the values a second after the user stops changing them. */
@OptIn(FlowPreview::class)
suspend fun autosaveValues(viewer: PdfViewer, document: DocumentInfo, store: suspend (String) -> Unit) {
    // region autosave
    val form = viewer.form(document)
    form.observeEvents()
        // A picture going in or out of an image field is an update, not a value.
        .filter { it is FormEventValueChanged || it is FormEventFieldUpdated }
        .debounce(1_000)
        .collect { store(form.exportValues()) }
    // endregion
}

/** A tag over each required field that's still empty: pass it to `PdfReader`'s `pageOverlay`. */
@Composable
fun RequiredTags(visiblePage: StageVisiblePage, session: PdfReaderModel.Session) {
    // region required-tags
    val form = session.form ?: return
    val info = session.pageInfo(visiblePage) ?: return
    val items by form.items(visiblePage.page).collectAsState()
    Box(Modifier.fillMaxSize(), contentAlignment = AbsoluteAlignment.TopLeft) {
        for (item in items.filter { it.yours && it.required && it.empty }) {
            val box = visiblePage.localRect(item.bounds, info)
            // It handles no touches, so a tap still reaches the field under it.
            BasicText("Required", Modifier.absoluteOffset(box.left.dp, (box.top - 16f).dp).background(Color.Yellow))
        }
    }
    // endregion
}

// region own-control
/** Lends an `EditText` over a text field to the form, so Tab order, focus and values work through it. */
class FieldEditor(private val viewer: PdfViewer, private val document: DocumentInfo, private val scope: CoroutineScope) {
    suspend fun bind(item: FormFillItem, editor: EditText): Registration? {
        val control = item.control as? FormFillControlText ?: return null
        val widget = item.annotationRef ?: return null
        val form = viewer.form(document)
        editor.setText(control.value)
        editor.hint = item.placeholder
        editor.contentDescription = item.label
        editor.isEnabled = !item.disabled
        editor.onFocusChangeListener = View.OnFocusChangeListener { _, focused ->
            val text = editor.text.toString()
            // Undispatched, so a blur is told before the next editor's focus.
            scope.launch(start = CoroutineStart.UNDISPATCHED) {
                form.notifyWidgetEvent(item.fieldRef, widget, if (focused) FormWidgetEvent.FOCUS else FormWidgetEvent.BLUR)
                if (!focused && form.setValue(FormValueInputValue(text), item.fieldRef).status == FormSetValueStatus.REJECTED) {
                    editor.error = "The form refuses this value"
                }
            }
        }
        return form.attachFocusTarget(
            widget,
            object : FormFocusTarget {
                override fun takesCursor(): Boolean = true

                // Called on the viewer's thread: post the work and answer at once.
                override fun focus(select: Boolean): Boolean = editor.post {
                    editor.requestFocus()
                    if (select) editor.selectAll()
                }
            },
        )
    }
}
// endregion

/** A viewer that can show a form and fill it in, and nothing else. */
fun kioskConfig(): ViewerConfig {
    // region kiosk-config
    val config = ViewerConfigBuilder()
        .scope(listOf(DocumentPermission.OPEN, DocumentPermission.RENDER, DocumentPermission.FORMS_FILL).map { it.value })
        .render(RenderConfig())
        .stage(StageConfig())
        .interaction()
        .form(FormConfig())
        // No history plugin: undo would bring back the last person's answers.
        .build()
    // endregion
    return config
}

// region kiosk
/** One form, filled in by one person after another. */
class FormKiosk(private val viewer: PdfViewer, private val blankForm: ByteArray, private val send: suspend (String) -> Unit) {
    private lateinit var document: DocumentInfo

    suspend fun start() {
        document = viewer.open(blankForm, name = "visitor.pdf")
        viewer.form(document).refresh()
    }

    /** Calls [show] with how many required fields are left, now and after each change. */
    fun countRemaining(scope: CoroutineScope, show: (Int) -> Unit): Job = scope.launch(start = CoroutineStart.UNDISPATCHED) {
        val form = viewer.form(document)
        show(form.validate().missing.size)
        form.observeEvents().collect { show(form.validate().missing.size) }
    }

    /** Sends the answers, then gets ready for the next person. `false` while an answer is missing or refused. */
    suspend fun submit(): Boolean {
        val form = viewer.form(document)
        if (!form.validateValues().valid) return false
        send(form.exportValues())
        // A fresh copy: a reset would leave pictures and signatures in place.
        viewer.close(document)
        start()
        return true
    }
}
// endregion
