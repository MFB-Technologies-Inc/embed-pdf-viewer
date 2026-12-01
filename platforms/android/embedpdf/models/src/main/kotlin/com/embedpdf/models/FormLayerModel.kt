package com.embedpdf.models

import com.embedpdf.FormCapability
import com.embedpdf.FormEvent
import com.embedpdf.FormEventDesignGroupChanged
import com.embedpdf.FormEventFieldCreated
import com.embedpdf.FormEventFieldDeleted
import com.embedpdf.FormEventFieldUpdated
import com.embedpdf.FormEventFocusChanged
import com.embedpdf.FormEventGroupsChanged
import com.embedpdf.FormEventResynced
import com.embedpdf.FormEventValidationRejected
import com.embedpdf.FormEventValueChanged
import com.embedpdf.FormFieldRef
import com.embedpdf.FormFieldSettings
import com.embedpdf.FormFillControlButton
import com.embedpdf.FormFillControlChoice
import com.embedpdf.FormFillControlImage
import com.embedpdf.FormFillControlSignature
import com.embedpdf.FormFillControlText
import com.embedpdf.FormFillControlToggle
import com.embedpdf.FormFillItem
import com.embedpdf.FormFocusNextOptions
import com.embedpdf.FormFocusOptions
import com.embedpdf.FormLayerMode
import com.embedpdf.FormSetValueResult
import com.embedpdf.FormSetValueStatus
import com.embedpdf.FormValueInput
import com.embedpdf.FormValueInputChecked
import com.embedpdf.FormValueInputSelectedValues
import com.embedpdf.FormValueInputValue
import com.embedpdf.AnnotationRef
import com.embedpdf.PageRef
import com.embedpdf.PdfException
import com.embedpdf.SignatureCapability
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlin.coroutines.cancellation.CancellationException

/**
 * An observable model of a document's form layer: the widgets a native
 * overlay draws on each page it has loaded, and the writes its controls make.
 *
 * [items] holds the widgets of each page [load] read, until [unload]. A write
 * reads every loaded page again once it lands, so a control that reads its
 * item right after shows the new value. While [start]'s observation runs, a
 * confirmed change made elsewhere reads them again too, and [mode],
 * [settings] and [focusedWidget] follow the form and the active tool.
 *
 * While [mode] is `SHOW` or `DESIGN`, [press], [commitText] and [select] do
 * nothing: the fields take no input then. [mode] is `FILL` until [start]
 * first reads it.
 *
 * A text control types into a draft ([setDraft]) and commits it with
 * [commitText]. The committed text stays in [committedText] until the page
 * image shows it, which the view tells with [pageRendered], so the control
 * can keep drawing it in the meantime. Unloading a page commits its pending
 * drafts, whatever [mode] is by then: the mode keeps new input out, not text
 * already typed. Those commits run in [scope] and finish even when it is
 * cancelled. A commit that fails puts its text back as the widget's draft.
 *
 * A failed read leaves the model as it was. A failed write leaves it as it
 * was too, and lands in [error]; a cancelled read or write is expected
 * whenever a view goes away, and lands nowhere.
 *
 * The state lives on the main thread: every suspending call switches to
 * `Dispatchers.Main.immediate` itself. Call [items], [unload], [setDraft],
 * [draft], [committedText] and [pageRendered] on the main thread.
 */
public class FormLayerModel(
    private val form: FormCapability,
    private val signature: SignatureCapability?,
    /** Where [start] observes and where [unload] commits pending drafts. */
    private val scope: CoroutineScope,
) {
    private val _mode = MutableStateFlow(FormLayerMode.FILL)
    private val _settings = MutableStateFlow(DEFAULT_SETTINGS)
    private val _focusedWidget = MutableStateFlow<AnnotationRef?>(null)
    private val _lastRejection = MutableStateFlow<FormSetValueResult?>(null)
    private val _error = MutableStateFlow<PdfException?>(null)
    private val _drafts = MutableStateFlow<Map<FormWidgetKey, String>>(emptyMap())
    private val _committedTexts = MutableStateFlow<Map<FormWidgetKey, String>>(emptyMap())

    public val mode: StateFlow<FormLayerMode> = _mode.asStateFlow()
    public val settings: StateFlow<FormFieldSettings> = _settings.asStateFlow()
    public val focusedWidget: StateFlow<AnnotationRef?> = _focusedWidget.asStateFlow()

    /** The latest write the form's validation refused; a write it takes clears it. */
    public val lastRejection: StateFlow<FormSetValueResult?> = _lastRejection.asStateFlow()

    /**
     * The latest write that failed, cancellation aside: a value, a widget's
     * action or a signature target. A value the form takes clears it.
     */
    public val error: StateFlow<PdfException?> = _error.asStateFlow()

    /** The text typed into each widget and not yet committed. */
    public val drafts: StateFlow<Map<FormWidgetKey, String>> = _drafts.asStateFlow()

    /** The text [commitText] wrote to each widget that its page image may not show yet. */
    public val committedTexts: StateFlow<Map<FormWidgetKey, String>> = _committedTexts.asStateFlow()

    /** The widgets of each loaded page, by page. A page's key is there once a read of it lands. */
    private val itemsByPage = LinkedHashMap<PageRef, List<FormFillItem>>()
    private val itemFlows = HashMap<PageRef, MutableStateFlow<List<FormFillItem>>>()

    /** [items]' read-only view of each page's flow, made once so a view collects the same flow each time. */
    private val readOnlyItemFlows = HashMap<PageRef, StateFlow<List<FormFillItem>>>()

    /** The page of each text in [committedTexts]. */
    private val committedPages = HashMap<FormWidgetKey, PageRef>()

    /**
     * The number of each page's latest read, removed by its unload, so an
     * older read never overwrites a newer one or brings back an unloaded page.
     */
    private val pageReads = HashMap<PageRef, Long>()

    /**
     * Numbers every page read; never reset, so a page loaded again after an
     * unload never takes the number of a read still in flight.
     */
    private var reads = 0L

    /**
     * Runs after each read of a page's widgets and before it is applied or
     * dropped. Tests unload pages here.
     */
    internal var widgetsRead: (suspend (PageRef) -> Unit)? = null
    private var observation = 0L

    /**
     * One item per widget on [page], empty until [load] has read it and again
     * after [unload]. Each call for a page returns the same flow.
     */
    public fun items(page: PageRef): StateFlow<List<FormFillItem>> =
        readOnlyItemFlows.getOrPut(page) { itemFlow(page).asStateFlow() }

    /** Reads [page]'s widgets once the form has read the page. */
    public suspend fun load(page: PageRef): Unit = onMain {
        val read = nextRead(page)
        val items = try {
            form.ensureLoaded(page)
            form.widgets(page)
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            // A failed read keeps what the page showed; a cancelled one
            // belongs to a view that went away.
            return@onMain
        }
        widgetsRead?.invoke(page)
        if (pageReads[page] != read || !currentCoroutineContext().isActive) return@onMain
        apply(page, items)
    }

    /** Drops [page]'s widgets, committing any draft typed on it first, in any [mode]. */
    public fun unload(page: PageRef) {
        val items = itemsByPage[page].orEmpty()
        val drafts = _drafts.value
        for (item in items) {
            val text = drafts[FormWidgetKey(item)] ?: continue
            // Started even when the scope is ending, and not cancelled with
            // it: the text was typed before the view went away.
            scope.launch(start = CoroutineStart.ATOMIC) {
                withContext(NonCancellable + Dispatchers.Main.immediate) { commit(text, item) }
            }
        }
        val keys = items.map(::FormWidgetKey).toSet()
        _drafts.value = drafts - keys
        dropCommitted(keys)
        pageReads.remove(page)
        itemsByPage.remove(page)
        itemFlows[page]?.value = emptyList()
    }

    /**
     * A tap on a widget. A checkbox or radio takes its new value, then its
     * action runs (`activate` runs the action only), whether the value took
     * or not, as the web's `pressToggle` does; a disabled one only runs the
     * action. A button, a text field's box and a choice field's box run
     * their action and write no value, disabled or not, as a click on the
     * web's box does. A signature or image box becomes the target of the
     * next picked mark or picture.
     */
    public suspend fun press(item: FormFillItem): Unit = onMain {
        if (_mode.value != FormLayerMode.FILL) return@onMain
        when (val control = item.control) {
            is FormFillControlToggle -> {
                if (!item.disabled) {
                    val value = if (control.radio) FormValueInputValue(control.exportValue) else FormValueInputChecked(!control.checked)
                    write(value, item)
                }
                activate(item)
            }
            is FormFillControlButton, is FormFillControlText, is FormFillControlChoice -> activate(item)
            is FormFillControlSignature, is FormFillControlImage -> attempt { signature?.setTarget(item.fieldRef) }
        }
    }

    /**
     * Writes a text field's value; an empty text clears it. Clears the
     * widget's draft, and holds the text in [committedText] until the page is
     * drawn again, unless the form refused it. A write that fails puts the
     * text back as the draft.
     */
    public suspend fun commitText(text: String, item: FormFillItem): Unit = onMain {
        if (_mode.value != FormLayerMode.FILL) return@onMain
        commit(text, item)
    }

    /** [commitText] in any mode, for drafts typed before it changed. Runs on the main thread. */
    private suspend fun commit(text: String, item: FormFillItem) {
        val key = FormWidgetKey(item)
        _drafts.value = _drafts.value - key
        // Held before the write, since the page can be drawn again before
        // the write returns; dropped again when the write fails or is refused.
        val page = pageOf(key)
        if (page != null) {
            committedPages[key] = page
            _committedTexts.value = _committedTexts.value + (key to text)
        } else {
            dropCommitted(setOf(key))
        }
        var status: FormSetValueStatus? = null
        try {
            status = write(FormValueInputValue(text.ifEmpty { null }), item)
        } finally {
            // A cancelled write lands here too, and keeps its text as a draft.
            val held = page != null && _committedTexts.value[key] == text && committedPages[key] == page
            if ((status == null || status == FormSetValueStatus.REJECTED) && held) dropCommitted(setOf(key))
            if (status == null && key !in _drafts.value) _drafts.value = _drafts.value + (key to text)
        }
    }

    /** Writes a choice: a dropdown takes the first value, a list box all of them. */
    public suspend fun select(values: List<String>, item: FormFillItem): Unit = onMain {
        val control = item.control
        if (_mode.value != FormLayerMode.FILL || control !is FormFillControlChoice) return@onMain
        write(if (control.list) FormValueInputSelectedValues(values) else FormValueInputValue(values.firstOrNull()), item)
    }

    /** Sets the text typed into a widget and not yet committed. */
    public fun setDraft(text: String, item: FormFillItem) {
        _drafts.value = _drafts.value + (FormWidgetKey(item) to text)
    }

    /** The text typed into [item] and not yet committed. */
    public fun draft(item: FormFillItem): String? = _drafts.value[FormWidgetKey(item)]

    /** Text [commitText] wrote to [item] that the page image may not show yet. */
    public fun committedText(item: FormFillItem): String? = _committedTexts.value[FormWidgetKey(item)]

    /** The page image of [page] was drawn again, so it shows every value committed on it. */
    public fun pageRendered(page: PageRef) {
        dropCommitted(committedPages.filterValues { it == page }.keys)
    }

    /** Asks the widget's control for the cursor. */
    public suspend fun focus(item: FormFillItem): Unit = onMain {
        quietly { form.focus(item.fieldRef, FormFocusOptions(widget = item.annotationRef)) }
    }

    /** Moves the cursor to the next field in Tab's order, or the previous one. */
    public suspend fun focusNext(backward: Boolean): Unit = onMain {
        quietly { form.focusNext(FormFocusNextOptions(backward = backward)) }
    }

    /**
     * Follows the form in [scope] until the returned job or the scope is
     * cancelled, or the document closes. A second call takes over from the
     * first.
     */
    public fun start(): Job = scope.launch {
        onMain {
            val session = ++observation
            observeCapability(
                viewer = form.viewer,
                events = form.observeEvents(),
                initial = { if (observation == session) refreshLayer() },
                // Performance: a revision is often a scroll or a zoom, and
                // each one costs two bridge reads here. The layer mode follows
                // the active tool, which sends no form event; an interaction
                // tool event, if the model took one, would let it read only
                // then.
                refresh = { if (observation == session) refreshLayer() },
                receive = { event -> if (observation == session) receive(event) },
            )
        }
    }

    private suspend fun receive(event: FormEvent) {
        when (event) {
            is FormEventFocusChanged -> _focusedWidget.value = event.widget
            is FormEventValueChanged, is FormEventFieldCreated, is FormEventFieldUpdated, is FormEventFieldDeleted,
            is FormEventResynced, is FormEventGroupsChanged,
            -> reloadLoadedPages()
            is FormEventValidationRejected, is FormEventDesignGroupChanged -> Unit
        }
        refreshLayer()
    }

    private suspend fun refreshLayer() {
        quietly {
            val mode = form.layerMode()
            val settings = form.settings().fields
            if (!currentCoroutineContext().isActive) return@quietly
            // A state flow keeps a value equal to the one it holds.
            _mode.value = mode
            _settings.value = settings
        }
    }

    /**
     * Writes [value] and reads the loaded pages again. The write's status,
     * `null` when it failed.
     */
    private suspend fun write(value: FormValueInput, item: FormFillItem): FormSetValueStatus? {
        val result = try {
            form.setValue(value, item.fieldRef)
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            fail(e)
            return null
        }
        _lastRejection.value = if (result.status == FormSetValueStatus.REJECTED) result else null
        _error.value = null
        // Performance: each write reads every loaded page again, a bridge
        // read per page, though a value most often changes one page. A
        // calculated field elsewhere can change with it, so reading only the
        // item's page would need the form to tell which pages a write touched.
        reloadLoadedPages()
        return result.status
    }

    private suspend fun activate(item: FormFillItem) {
        val widget = item.annotationRef ?: return
        if (attempt { form.activate(widget) }) reloadLoadedPages()
    }

    private suspend fun reloadLoadedPages() {
        for (page in itemsByPage.keys.toList()) {
            // An unload while an earlier page was read leaves this one out.
            if (page !in itemsByPage) continue
            val read = nextRead(page)
            val items = try {
                form.widgets(page)
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                null
            }
            widgetsRead?.invoke(page)
            if (items == null || pageReads[page] != read || !currentCoroutineContext().isActive) continue
            apply(page, items)
        }
    }

    private fun apply(page: PageRef, items: List<FormFillItem>) {
        itemsByPage[page] = items
        itemFlow(page).value = items
    }

    private fun itemFlow(page: PageRef): MutableStateFlow<List<FormFillItem>> =
        itemFlows.getOrPut(page) { MutableStateFlow(itemsByPage[page].orEmpty()) }

    private fun nextRead(page: PageRef): Long {
        reads++
        pageReads[page] = reads
        return reads
    }

    /** Runs [action], putting a failure in [error]. Whether it succeeded. */
    private suspend fun attempt(action: suspend () -> Unit): Boolean = try {
        action()
        true
    } catch (e: CancellationException) {
        throw e
    } catch (e: Exception) {
        fail(e)
        false
    }

    /** Runs [action] and drops a failure: a read or a focus nobody waits on. */
    private suspend fun quietly(action: suspend () -> Unit) {
        try {
            action()
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            // Left as it was.
        }
    }

    /** Publishes a failed write, unless it was cancelled. */
    private suspend fun fail(error: Throwable) {
        val failure = controlError(error)
        if (failure.code == PdfException.Code.OPERATION_CANCELLED || !currentCoroutineContext().isActive) return
        _error.value = failure
    }

    private fun dropCommitted(keys: Set<FormWidgetKey>) {
        if (keys.isEmpty()) return
        committedPages.keys.removeAll(keys)
        _committedTexts.value = _committedTexts.value - keys
    }

    private fun pageOf(key: FormWidgetKey): PageRef? =
        itemsByPage.entries.firstOrNull { (_, items) -> items.any { FormWidgetKey(it) == key } }?.key

    internal companion object {
        /** The plugin's `FORM_DEFAULTS.fields`, until [start] reads the setting. */
        val DEFAULT_SETTINGS = FormFieldSettings(
            border = null,
            background = "rgb(255 255 255 / 0.92)",
            color = "#1f2a44",
            tint = 0.16,
            tintColor = null,
            anyoneTintColor = "#0891b2",
            placeholder = "rgb(31 42 68 / 0.55)",
            required = null,
        )
    }
}

/**
 * A widget across reads of its page: its [FormFillItem]'s other fields change
 * with its value, so [FormLayerModel.drafts] and
 * [FormLayerModel.committedTexts] key by this.
 */
public data class FormWidgetKey(
    public val fieldRef: FormFieldRef,
    public val annotObjectNumber: UInt,
) {
    public constructor(item: FormFillItem) : this(item.fieldRef, item.annotObjectNumber)
}
