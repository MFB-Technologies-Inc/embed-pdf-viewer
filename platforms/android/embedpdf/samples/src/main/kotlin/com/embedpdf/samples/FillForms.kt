package com.embedpdf.samples

import android.app.DatePickerDialog
import android.text.InputType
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
import com.embedpdf.FormEventFieldUpdated
import com.embedpdf.FormEventResynced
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
import com.embedpdf.PdfException
import com.embedpdf.PdfViewer
import com.embedpdf.StageRevealOptions
import com.embedpdf.StageVisiblePage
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
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.debounce
import kotlinx.coroutines.flow.filter
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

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

/** Tells the user when the form refuses a value. */
suspend fun showRefusals(viewer: PdfViewer, document: DocumentInfo, show: (String) -> Unit) {
    // region refusals
    viewer.form(document).observeEvents().collect { event ->
        if (event is FormEventValidationRejected) {
            // Not event.messages: those are English, and can be a script's warnings for developers.
            val format = event.field.format
            show(
                if (format is FormFieldFormatDate) "Enter a date as ${format.pattern}"
                else "${event.field.name} doesn't take that value",
            )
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
    // A required field can be read-only, such as a total: nobody can fill that one in.
    val missing = form.validateValues().missing.firstOrNull { !it.readOnly } ?: return false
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

/** A calendar button over the right end of each text field that takes a date: pass it to `PdfReader`'s `pageOverlay`. */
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
    form.refresh() // without it, fields on screen can still be filled in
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
        .collect {
            val values = try {
                form.exportValues()
            } catch (e: PdfException) {
                // The document closed within the second, and the last change comes through after it.
                if (e.code == PdfException.Code.INSTANCE_CLOSED) return@collect
                throw e
            }
            store(values)
        }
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
/**
 * Lends an `EditText` over a text field to the form, so Tab order, focus and values work through it.
 * [scope] and every call run on the main thread.
 */
class FieldEditor(private val viewer: PdfViewer, private val document: DocumentInfo, private val scope: CoroutineScope) {
    suspend fun bind(item: FormFillItem, editor: EditText): AutoCloseable? {
        val control = item.control as? FormFillControlText ?: return null
        val widget = item.annotationRef ?: return null
        val form = viewer.form(document)
        // The field's value as the editor last showed or wrote it. Other text in the editor is the user's.
        var known = control.value
        if (control.password) editor.inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD
        editor.setText(known)
        // TalkBack reads the hint as the name. A contentDescription would hide the typed text from it.
        editor.hint = listOfNotNull(item.label, item.placeholder).joinToString(", ")
        editor.isEnabled = !item.disabled

        suspend fun reread() {
            val value = (form.value(item.fieldRef) as? FormValueInputValue)?.value.orEmpty()
            if (value != known && editor.text.toString() == known) editor.setText(value)
            known = value
        }

        editor.onFocusChangeListener = View.OnFocusChangeListener { _, focused ->
            val text = editor.text.toString()
            // Compared now: a newer value can arrive while the form hears of the blur.
            val changed = text != known
            // Undispatched, so a blur is told before the next editor's focus.
            scope.launch(start = CoroutineStart.UNDISPATCHED) {
                try {
                    form.notifyWidgetEvent(item.fieldRef, widget, if (focused) FormWidgetEvent.FOCUS else FormWidgetEvent.BLUR)
                    // Writing text the user didn't change would undo a newer value.
                    if (focused || !changed) return@launch
                    if (form.setValue(FormValueInputValue(text), item.fieldRef).status == FormSetValueStatus.REJECTED) {
                        editor.error = "The form refuses this value"
                    } else {
                        known = text
                        // The form may have cut or changed it.
                        reread()
                    }
                } catch (e: PdfException) {
                    // The view can lose the focus because the document closed.
                    if (e.code != PdfException.Code.INSTANCE_CLOSED) editor.error = "The value wasn't saved"
                }
            }
        }
        val target = form.attachFocusTarget(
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
        // An undo, a reset, a calculation or another person can change the value too.
        val changes = scope.launch {
            try {
                form.observeEvents().collect { event ->
                    if (event is FormEventResynced || (event is FormEventValueChanged && event.field.fieldRef == item.fieldRef)) reread()
                }
            } catch (e: PdfException) {
                if (e.code != PdfException.Code.INSTANCE_CLOSED) throw e
            }
        }
        return AutoCloseable {
            changes.cancel()
            target.unregister()
        }
    }
}
// endregion

// region kiosk
/** One form, filled in by one person after another. */
class FormKiosk(private val blankForm: ByteArray, private val send: suspend (String) -> Unit) {
    /** Give this to `PdfReader`. */
    val model = PdfReaderModel(
        features = setOf(PdfReaderModel.Feature.FORMS),
        configure = { builder ->
            builder.scope(listOf(DocumentPermission.OPEN, DocumentPermission.RENDER, DocumentPermission.FORMS_FILL, DocumentPermission.ANNOTATE_READ).map { it.value })
        },
    )

    private val _submitting = MutableStateFlow(false)

    /** While `true`, turn the Submit button off and cover the form. */
    val submitting: StateFlow<Boolean> = _submitting.asStateFlow()

    /** Shows an empty form. The document before it is closed, with everything typed in it. */
    suspend fun start() = model.open(blankForm, name = "visitor.pdf")

    /** Calls [show] with how many required fields are left, for each new form and after each change. */
    suspend fun countRemaining(show: (Int) -> Unit) {
        model.phase.collectLatest { phase ->
            val session = (phase as? PdfReaderModel.Phase.Ready)?.session ?: return@collectLatest
            try {
                val form = session.viewer.form(session.document)
                form.refresh()
                show(form.validate().missing.count { !it.readOnly })
                form.observeEvents().collect { show(form.validate().missing.count { !it.readOnly }) }
            } catch (e: PdfException) {
                // The document can close between a change and its count.
                if (e.code != PdfException.Code.INSTANCE_CLOSED) throw e
            }
        }
    }

    /** Sends the answers, then shows an empty form. `false` when nothing was sent: an answer is missing or refused. */
    suspend fun submit(): Boolean {
        val session = (model.phase.value as? PdfReaderModel.Phase.Ready)?.session ?: return false
        val fields = session.form ?: return false
        // A second tap while the first one sends does nothing.
        if (!_submitting.compareAndSet(expect = false, update = true)) return false
        try {
            // Text in an open editor isn't in the form yet. Text the form refuses comes back as a draft.
            fields.commitDrafts()
            if (fields.drafts.value.isNotEmpty()) return false
            val form = session.viewer.form(session.document)
            val check = form.validateValues()
            if (check.invalid.isNotEmpty() || check.missing.any { !it.readOnly }) return false
            send(form.exportValues())
            // The answers are sent: clear them even if the caller is cancelled now.
            withContext(NonCancellable) { start() }
            return true
        } finally {
            _submitting.value = false
        }
    }
}
// endregion
