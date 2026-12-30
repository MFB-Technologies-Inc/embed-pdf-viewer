package com.embedpdf.models

import com.embedpdf.FormActivationResult
import com.embedpdf.FormActivationResultDispatched
import com.embedpdf.FormActivationResultForm
import com.embedpdf.FormCapability
import com.embedpdf.FormCommitStatus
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
import com.embedpdf.FormFocusTarget
import com.embedpdf.FormLayerMode
import com.embedpdf.FormSetValueResult
import com.embedpdf.FormSetValueStatus
import com.embedpdf.FormValueInput
import com.embedpdf.FormValueInputChecked
import com.embedpdf.FormValueInputSelectedValues
import com.embedpdf.FormValueInputValue
import com.embedpdf.FormWidgetEvent
import com.embedpdf.AnnotationRef
import com.embedpdf.PageRef
import com.embedpdf.PdfException
import com.embedpdf.Registration
import com.embedpdf.SignatureCapability
import com.embedpdf.SignatureClaimsProvider
import com.embedpdf.SignatureCompletion
import com.embedpdf.SignatureFinishOptions
import com.embedpdf.SignatureFinishResult
import com.embedpdf.SignatureSignInput
import com.embedpdf.SignatureSigner
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.isActive
import kotlinx.coroutines.joinAll
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.lang.ref.WeakReference
import java.util.concurrent.atomic.AtomicReference
import kotlin.coroutines.EmptyCoroutineContext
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
 * While [mode] is `SHOW` or `DESIGN`, [press], [commitText], [select],
 * [focus] and [focusNext] do nothing: the fields take no input then. [mode]
 * is `FILL` until [start] first reads it. A `disabled` box takes no new value
 * and becomes no signature target; [press] on one only runs the action it
 * would run anyway.
 *
 * A text control types into a draft ([setDraft]) and commits it with
 * [commitText]. The committed text stays in [committedText] until the page
 * image shows it, which the view tells with [pageRendered], so the control
 * can keep drawing it in the meantime. A text committed while an earlier
 * image is being drawn waits for its own only in a model made with the page's
 * revisions. [commitDraft], [commitDrafts] and
 * unloading a page commit pending drafts whatever [mode] is by then, and
 * even if the box was disabled since: both keep new input out, not text
 * already typed. Those commits run in [scope] and finish even when it is
 * cancelled. A commit that is refused or fails puts its text back as the
 * widget's draft, unless newer text was typed or committed, or the page
 * unloaded, since it started, or the model has read the box as disabled:
 * nobody could correct it there, and it would stop every [sign] and [finish].
 *
 * The model lends the form a cursor target for each loaded widget that isn't
 * `disabled`, so [focus] and [focusNext] move the cursor: the form asks the
 * target, and the model publishes the widget as [focusedWidget]. Only a text
 * box takes the cursor, and only while [mode] is `FILL`: every other box's
 * target (a toggle, a choice, a button, a signature or image box) declines
 * it, so focus, Tab and [focusNext] pass over them. On a touch screen only a
 * text box's editor holds the keyboard; any other box taking the cursor
 * would close the keyboard with nothing shown where the cursor went. A
 * page's targets go with its [unload], and every target goes when [start]'s
 * observation ends. The view reports where the cursor is with
 * [controlFocused] and [controlBlurred], so the next move starts from there.
 * The form hears of those reports one after another, in the order they were
 * made, from [scope], also when the caller is cancelled or the scope ends.
 *
 * A failed read leaves the model as it was. A failed write or cursor move
 * leaves it as it was too, and lands in [error]; a cancelled call is expected
 * whenever a view goes away, and lands nowhere.
 *
 * The state lives on the main thread: every suspending call switches to
 * `Dispatchers.Main.immediate` itself. Call [items], [unload], [setDraft],
 * [draft], [committedText], [pageRendered] and [start] on the main thread.
 */
public class FormLayerModel(
    private val form: FormCapability,
    private val signature: SignatureCapability?,
    /** Where [start] observes and where pending drafts commit. */
    private val scope: CoroutineScope,
) {
    /**
     * Makes a model that keeps each committed text until the page shows an
     * image asked for after its commit.
     *
     * The constructor without the revisions makes one that drops every
     * committed text of a page at the page's next image, also a text
     * committed while that image was being drawn. Its box then shows the old
     * value until the image after it.
     *
     * Both revisions are read on the main thread. They must come from the same
     * reader, since the model compares them, and that reader's
     * [StageReaderModel.run] must be running: it counts the invalidations.
     *
     * @param scope where [start] observes and where pending drafts commit.
     * @param presentedRevision the render revision the page's image shows:
     *   [StageReaderModel.presentedRevision]. `StageReader` records it. If you
     *   draw the page images yourself, call [StageReaderModel.pagePresented]
     *   before [pageRendered]. While it is 0, every committed text of the
     *   page goes at the next [pageRendered], as without the revisions.
     * @param renderRevision the page's render revision, which rises when the
     *   page is invalidated: [StageReaderModel.renderRevision].
     */
    public constructor(
        form: FormCapability,
        signature: SignatureCapability?,
        scope: CoroutineScope,
        presentedRevision: (PageRef) -> Long,
        renderRevision: (PageRef) -> Long,
    ) : this(form, signature, scope) {
        revisions = PageRevisions(presentedRevision, renderRevision)
    }

    /** The revision a page's image shows, and the one last asked for. */
    private class PageRevisions(val presented: (PageRef) -> Long, val requested: (PageRef) -> Long)

    /** Set only while the model is made; `null` in one made without them. */
    private var revisions: PageRevisions? = null

    private val _mode = MutableStateFlow(FormLayerMode.FILL)
    private val _settings = MutableStateFlow(DEFAULT_SETTINGS)
    private val _focusedWidget = MutableStateFlow<AnnotationRef?>(null)
    private val _lastRejection = MutableStateFlow<FormSetValueResult?>(null)
    private val _error = MutableStateFlow<PdfException?>(null)
    private val _drafts = MutableStateFlow<Map<FormWidgetKey, String>>(emptyMap())
    private val _committedTexts = MutableStateFlow<Map<FormWidgetKey, String>>(emptyMap())

    /** The form layer's current mode. Starts in `FILL` before observation reads it. */
    public val mode: StateFlow<FormLayerMode> = _mode.asStateFlow()
    /** The form's current field settings, for drawing and editing widgets. */
    public val settings: StateFlow<FormFieldSettings> = _settings.asStateFlow()
    /**
     * The widget the form last moved the cursor into, or `null` when no
     * widget has it. [focus] and [focusNext] set it when the form moves the
     * cursor. [controlBlurred] for the same widget makes it `null` at once,
     * so it can be `null` for a moment while the cursor goes from one box to
     * the next. Unloading the widget's page makes it `null` too.
     *
     * While [start] runs it also follows the form's focus events, for a box
     * reported with [controlFocused] and not blurred since, unless the form
     * has moved the cursor to another box or the view has reported another
     * one after it.
     */
    public val focusedWidget: StateFlow<AnnotationRef?> = _focusedWidget.asStateFlow()

    /** The latest write the form's validation refused; a write it takes clears it. */
    public val lastRejection: StateFlow<FormSetValueResult?> = _lastRejection.asStateFlow()

    /**
     * The latest write or cursor move that failed, cancellation aside: a
     * value, a signature target, a press whose call to run the widget's action
     * failed, or a [focus] or [focusNext] that failed. A value
     * the form takes or a target that is set clears it; a value the form
     * refuses leaves it. A press that hands the widget's action to the actions
     * plugin clears it too, even when the action is then blocked or fails: the
     * result doesn't say. A press on a box with no action leaves it, and a
     * toggle's press keeps the error its own value write just set. A cursor
     * move that works, or that no control takes, leaves it: moving on to the
     * next box doesn't hide the last one's failed commit.
     */
    public val error: StateFlow<PdfException?> = _error.asStateFlow()

    /** The text typed into each widget and not yet committed. */
    public val drafts: StateFlow<Map<FormWidgetKey, String>> = _drafts.asStateFlow()

    /** The text [commitText] wrote to each widget that its page image may not show yet. */
    public val committedTexts: StateFlow<Map<FormWidgetKey, String>> = _committedTexts.asStateFlow()

    /** The widgets of each loaded page, by page. A page's key is there once a read of it lands. */
    private val itemsByPage = LinkedHashMap<PageRef, List<FormFillItem>>()

    /**
     * The flow behind each page's [items]. It grows by one flow per page ever
     * read and is not pruned, since a view may hold a page's flow across an
     * unload.
     */
    private val itemFlows = HashMap<PageRef, MutableStateFlow<List<FormFillItem>>>()

    /** [items]' read-only view of each page's flow, made once so a view collects the same flow each time. */
    private val readOnlyItemFlows = HashMap<PageRef, StateFlow<List<FormFillItem>>>()

    /** The page of each text in [committedTexts], and the commits it waits for. */
    private val committedPages = HashMap<FormWidgetKey, Hold>()

    /**
     * What keeps a committed text in its box on [page]: its [commits], oldest
     * first and never none. The text waits for the image of the last one.
     */
    private data class Hold(val page: PageRef, val commits: List<HeldCommit>)

    /** A commit's number, and the page's render revision when it started: 0 in a model made without the revisions. */
    private data class HeldCommit(val number: Long, val revision: Long)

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

    /**
     * Runs after the form takes a widget's target and before the model keeps
     * or releases it. Tests close the document here.
     */
    internal var targetAttached: (suspend (AnnotationRef) -> Unit)? = null

    /**
     * Runs on the main thread after the form moves the cursor into a widget
     * and before the model publishes it. Tests unload pages or pick tools
     * here.
     */
    internal var cursorHop: (suspend (AnnotationRef) -> Unit)? = null

    /**
     * Runs before each call that tells the form where the cursor is. Tests
     * record the calls or hold them here. Don't await [focusNext],
     * [controlFocused], [controlBlurred] or [cursorCallsEnd] in it: each
     * would wait for this very call, and never return.
     */
    internal var cursorCall: (suspend (FormWidgetEvent, AnnotationRef) -> Unit)? = null

    /** Runs before the write of a draft. Tests hold the write here. */
    internal var draftWrite: (suspend () -> Unit)? = null

    /** Numbers every [start]: only the latest one's observation applies what it reads and takes targets back. */
    private var observation = 0L

    /** The job the latest [start] returned. */
    private var observing: Job? = null

    /** The cursor target lent for each loaded widget that isn't disabled. */
    private val targets = HashMap<AnnotationRef, Registration>()

    /** The commits [startCommit] started that may not have landed. */
    private val commits = ArrayList<PendingCommit>()

    /** Numbers every commit. */
    private var commitCount = 0L

    /**
     * The number of each widget's newest commit, removed when it lands or its
     * page unloads: only the commit still here puts its text back, or drops
     * the held text because it was refused, failed or was cancelled. An older
     * commit's landing can drop the held text too ([settleHold]).
     */
    private val newestCommits = HashMap<FormWidgetKey, Long>()

    /** Widgets whose target is being lent, so a second sync lends none. */
    private val lending = HashSet<AnnotationRef>()

    /**
     * The text box the form moved the cursor into, until the form says the
     * cursor is in a box: its editor takes the cursor only once it opens.
     */
    private var awaitedCursor: AnnotationRef? = null

    /**
     * The boxes the form was told took the cursor and not yet told lost it,
     * so it hears of one blur for each. One box at most: a focus blurs the
     * box before it ([focused]). The form sends an event for a lost cursor
     * only for these. Changed before the call to the form is made, on the
     * main thread.
     */
    private val toldCursors = HashSet<AnnotationRef>()

    /**
     * The boxes whose blur the form was told of when the next box took the
     * cursor, before the view reported it. That report, when it comes, is
     * about a cursor already gone, so it changes nothing.
     */
    private val blursToCome = HashSet<AnnotationRef>()

    /**
     * The box the form last moved the cursor into or the view last reported
     * it in. A focus event for any other box is out of date: the calls to the
     * form can wait for a write while the cursor moves on.
     */
    private var latestCursor: AnnotationRef? = null

    /**
     * Counts the times the person or the app, not Next, sent the cursor to
     * another box, so a Next that waited can tell.
     */
    private var boxChanges = 0L

    /** Ends when every cursor call so far has. */
    private var lastCursorCall: Job? = null

    /** The widgets whose box takes the cursor now, as the kernel thread reads them: text boxes only. */
    private val cursorBoxes = AtomicReference<Set<AnnotationRef>>(emptySet())

    /** The widgets the model has lent the form a cursor target for. */
    internal val focusTargets: Set<AnnotationRef> get() = targets.keys.toSet()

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
        syncTargets()
    }

    /**
     * Drops [page]'s widgets and commits any draft typed on it, in any
     * [mode]. Text whose commit has not landed by now never comes back as a
     * draft, even if the page is loaded again. A box on it that has the
     * cursor gives it back: [focusedWidget] is `null`, and the form hears of
     * the blur once the page's drafts are written, those whose commit was
     * under way included. It doesn't wait for a [commitText] still under way.
     */
    public fun unload(page: PageRef) {
        val items = itemsByPage[page].orEmpty()
        val typed = items.mapNotNull { item -> _drafts.value[FormWidgetKey(item)]?.let { item to it } }
        pageReads.remove(page)
        itemsByPage.remove(page)
        itemFlows[page]?.value = emptyList()
        val keys = items.map(::FormWidgetKey).toSet()
        _drafts.value = _drafts.value - keys
        dropCommitted(keys)
        releaseUnwantedTargets()
        for ((item, text) in typed) startCommit(text, item)
        // After the commits above start, so they put no text back either.
        newestCommits.keys.removeAll(keys)
        releaseCursor(items)
    }

    /** Takes the cursor out of [items], the boxes of a page that just unloaded. */
    private fun releaseCursor(items: List<FormFillItem>) {
        val writes = writesTo(items.mapTo(HashSet(), ::FormWidgetKey))
        for (item in items) {
            val widget = item.annotationRef ?: continue
            blursToCome -= widget
            if (widget == _focusedWidget.value) _focusedWidget.value = null
            if (toldCursors.remove(widget)) tellForm(FormWidgetEvent.BLUR, item, widget, after = writes)
        }
    }

    /**
     * A tap on a widget. A checkbox or radio takes its new value, then its
     * action runs (`activate` runs the action only), whether the value took
     * or not, as the web's `pressToggle` does; a disabled one only runs the
     * action. A button, a text field's box and a choice field's box run
     * their action and write no value, disabled or not, as a click on the
     * web's box does. A signature or image box becomes the target of the
     * next picked mark or picture; a disabled one does nothing.
     */
    public suspend fun press(item: FormFillItem): Unit = onMain {
        if (_mode.value != FormLayerMode.FILL) return@onMain
        when (val control = item.control) {
            is FormFillControlToggle -> {
                var writeFailed = false
                if (!item.disabled) {
                    val value = if (control.radio) FormValueInputValue(control.exportValue) else FormValueInputChecked(!control.checked)
                    writeFailed = write(value, item).isFailure
                }
                activate(item, keepingError = writeFailed)
            }
            is FormFillControlButton, is FormFillControlText, is FormFillControlChoice -> activate(item)
            is FormFillControlSignature, is FormFillControlImage ->
                if (!item.disabled && signature != null && attempt { signature.setTarget(item.fieldRef) }) {
                    _error.value = null
                }
        }
    }

    /**
     * Writes a text field's value; an empty text clears it. Clears the
     * widget's draft, and holds the text in [committedText] until the page's
     * image shows it ([pageRendered]), unless the form refused it. A text that
     * changes nothing is held only while an earlier commit of it still waits
     * for its image. A write that is refused or fails puts the text back as
     * the draft, unless newer text was typed or committed, or the page
     * unloaded, since it started, or the model has read the box as disabled.
     */
    public suspend fun commitText(text: String, item: FormFillItem): Unit = onMain {
        if (_mode.value != FormLayerMode.FILL || item.disabled) return@onMain
        commit(text, item, beginCommit(text, item))
    }

    /**
     * Makes a commit of [text] the widget's newest, clears its draft and
     * holds the text. The commit's number, for [commit]. Runs on the main
     * thread.
     */
    private fun beginCommit(text: String, item: FormFillItem): Long {
        val key = FormWidgetKey(item)
        commitCount++
        newestCommits[key] = commitCount
        _drafts.value = _drafts.value - key
        // Held before the write, since the page can be drawn again before
        // the write returns; dropped again when the write fails or is refused.
        //
        // The revision is read before this write can move it, so an image of
        // a later one shows the text. Not covered: another invalidation of the
        // page that is counted after this read and drawn before the write, such
        // as an earlier commit's or an annotation edit's. Its image then counts
        // as later than this text too, and the box can show its old value until
        // the next one.
        //
        // The commits of a text still held stay in the list: when this write
        // changes nothing, no image comes for it, and the text waits for theirs.
        val page = pageOf(key)
        if (page != null) {
            val commit = HeldCommit(commitCount, revisions?.requested?.invoke(page) ?: 0)
            committedPages[key] = Hold(page, committedPages[key]?.commits.orEmpty() + commit)
            _committedTexts.value = _committedTexts.value + (key to text)
        } else {
            dropCommitted(setOf(key))
        }
        return commitCount
    }

    /**
     * Fits [key]'s held text to the landed commit [number]. [status] is `null`
     * for a write that failed or was cancelled. Runs on the main thread.
     */
    private fun settleHold(key: FormWidgetKey, number: Long, status: FormSetValueStatus?, isNewest: Boolean) {
        val hold = committedPages[key] ?: return
        val left = when {
            // Its image has the last word over the images before it.
            status == FormSetValueStatus.APPLIED -> hold.commits.filter { it.number >= number }
            status != FormSetValueStatus.UNCHANGED && isNewest -> emptyList()
            // No image comes for this one.
            else -> hold.commits.filter { it.number != number }
        }
        if (left == hold.commits) return
        // The image of the commit the text waits for now can be up already.
        if (left.isEmpty() || left.last().revision < presentedRevision(hold.page)) {
            dropCommitted(setOf(key))
        } else {
            committedPages[key] = hold.copy(commits = left)
        }
    }

    /** The revision [page]'s image shows; 0 when the model can't tell. */
    private fun presentedRevision(page: PageRef): Long = revisions?.presented?.invoke(page) ?: 0

    /**
     * [commitText] in any mode, for drafts typed before it changed. Calls
     * [written] once the write has finished, before the pages are read again,
     * with what it could not write: `null` when the form took the text or it
     * changed nothing. Runs on the main thread.
     */
    private suspend fun commit(text: String, item: FormFillItem, number: Long, written: (CommitFailure?) -> Unit = {}) {
        val key = FormWidgetKey(item)
        var status: FormSetValueStatus? = null
        try {
            val outcome = setValue(FormValueInputValue(text.ifEmpty { null }), item)
            val result = outcome.getOrNull()
            // Recorded before the pages are read again: a caller cancelled
            // during that read doesn't undo the write.
            status = result?.status
            written(
                when {
                    result == null -> CommitFailure.Failed(outcome.exceptionOrNull() as PdfException)
                    result.status == FormSetValueStatus.REJECTED -> CommitFailure.Refused(result.field.name)
                    else -> null
                },
            )
            if (result != null) reloadLoadedPages()
        } finally {
            // A cancelled write lands here too, as a failed one does.
            val isNewest = newestCommits[key] == number
            settleHold(key, number, status, isNewest)
            if (isNewest) {
                newestCommits.remove(key)
                val landed = status == FormSetValueStatus.APPLIED || status == FormSetValueStatus.UNCHANGED
                // A disabled box takes no correction, so a draft there would
                // stop every signing. The loaded item decides, as [item] is
                // the caller's copy.
                val takesText = loadedItem(key)?.disabled == false
                if (!landed && key !in _drafts.value && takesText) _drafts.value = _drafts.value + (key to text)
            }
        }
    }

    /**
     * Writes [item]'s draft, if it has one, in any [mode]: the mode keeps new
     * input out, not text already typed. An editor that closes calls this,
     * even when it closes because a tool was picked mid-edit. Called on the
     * main thread, it starts the write before it waits for anything, so a
     * [controlBlurred] called after it tells the blur after the write.
     */
    public suspend fun commitDraft(item: FormFillItem) {
        atOnce { _drafts.value[FormWidgetKey(item)]?.let { startCommit(it, item) } }?.job?.join()
    }

    /**
     * Writes every draft typed on a loaded page, in any [mode], and returns
     * once those writes have landed, along with any an [unload] started.
     * Call it before saving or exporting the document, so text still in an
     * open editor is in the file, and before signing; [sign] and [finish]
     * call it themselves.
     */
    public suspend fun commitDrafts() {
        commitAll()
    }

    /** [commitDrafts], returning what each commit it waited for could not write. */
    private suspend fun commitAll(): List<CommitFailure> = onMain {
        val drafts = _drafts.value
        val awaited = LinkedHashSet<PendingCommit>()
        for (item in itemsByPage.values.flatten()) {
            val text = drafts[FormWidgetKey(item)] ?: continue
            // Kept here too: a later start drops the landed ones from [commits].
            awaited += startCommit(text, item)
        }
        while (commits.isNotEmpty()) {
            val started = commits.toList()
            awaited += started
            started.map { it.job }.joinAll()
            commits.removeAll(started.toSet())
        }
        awaited.map { it.job }.joinAll()
        awaited.mapNotNull { pending ->
            // A write that never finished did not land, as a failed one did
            // not. The job can't tell: it ends as cancelled with [scope] even
            // when its write landed.
            if (pending.written) {
                pending.failure
            } else {
                CommitFailure.Failed(PdfException(PdfException.Code.OPERATION_CANCELLED, "the draft's write was cancelled"))
            }
        }
    }

    /**
     * [commitDrafts], throwing before anything is signed when a draft did not
     * land: the write's own error for a write that failed, else
     * `invalid-input` for text the form refused, as the plugin's own `sign`
     * does for its drafts.
     */
    private suspend fun commitBeforeSigning() {
        val failures = commitAll()
        failures.firstNotNullOfOrNull { it as? CommitFailure.Failed }?.let { throw it.error }
        val refused = failures.filterIsInstance<CommitFailure.Refused>().map { "'${it.field}'" }
        if (refused.isNotEmpty()) {
            throw PdfException(
                PdfException.Code.INVALID_INPUT,
                "the form refuses what is typed in ${refused.joinToString(", ")}; nothing is signed",
            )
        }
    }

    /**
     * [commitDrafts], then [SignatureCapability.sign]. The plugin writes the
     * text typed into its own drafts before it seals, but this model's drafts
     * are not the plugin's: signing through the capability alone seals the
     * value the field held before the editor opened. Nothing is signed when a
     * draft does not land, and its text comes back as [commitText] says, unless
     * its page unloaded or the box was disabled: one whose write fails lands in
     * [error] and `sign` throws that error; one the form refuses lands in
     * [lastRejection] and `sign` throws `invalid-input`. Text that does not
     * come back stops only this call. Throws `unsupported` when the model has
     * no signature plugin.
     */
    public suspend fun sign(
        input: SignatureSignInput,
        signer: SignatureSigner? = null,
        claims: SignatureClaimsProvider? = null,
    ): SignatureCompletion {
        val signature = signaturePlugin()
        commitBeforeSigning()
        return signature.sign(input, signer, claims)
    }

    /**
     * [commitDrafts], then [SignatureCapability.finish], so what is sealed is
     * the text on screen. Nothing is signed when a draft does not land, and
     * its text comes back, unless its page unloaded or the box was disabled,
     * as for [sign]: one whose write fails lands in [error] and `finish`
     * throws that error; one the form refuses lands in [lastRejection] and
     * `finish` throws `invalid-input`. Cancelling the caller throws its
     * `CancellationException`, as the capability's `finish` does. Throws
     * `unsupported` when the model has no signature plugin.
     */
    public suspend fun finish(
        options: SignatureFinishOptions = SignatureFinishOptions(),
        signer: SignatureSigner? = null,
        claims: SignatureClaimsProvider? = null,
    ): SignatureFinishResult {
        val signature = signaturePlugin()
        commitBeforeSigning()
        return signature.finish(options, signer, claims)
    }

    private fun signaturePlugin(): SignatureCapability =
        signature ?: throw PdfException(PdfException.Code.UNSUPPORTED, "the form layer has no signature plugin")

    /**
     * Commits [text] in [scope], started even when the scope is ending and
     * not cancelled with it: the text was typed before the view went away.
     * [commitDrafts] waits for it. Clears the draft now, so no second commit
     * starts for it. Runs on the main thread.
     */
    private fun startCommit(text: String, item: FormFillItem): PendingCommit {
        val number = beginCommit(text, item)
        commits.removeAll { it.job.isCompleted }
        val pending = PendingCommit(FormWidgetKey(item))
        val before = draftWrite
        pending.job = scope.launch(start = CoroutineStart.ATOMIC) {
            withContext(NonCancellable + Dispatchers.Main.immediate) {
                try {
                    before?.invoke()
                    commit(text, item, number) { failure ->
                        pending.failure = failure
                        pending.written = true
                        pending.writeEnded.complete()
                    }
                } finally {
                    // A write that was cancelled wrote nothing, and has ended.
                    pending.writeEnded.complete()
                }
            }
        }
        commits += pending
        return pending
    }

    /** When the writes of the started commits to [boxes] have ended. */
    private fun writesTo(boxes: Set<FormWidgetKey>): List<Job> = commits.filter { it.key in boxes }.map { it.writeEnded }

    /** A commit to [key] that [startCommit] started, whether its write has finished, and what that could not write. */
    private class PendingCommit(val key: FormWidgetKey) {
        lateinit var job: Job

        /** Completes when the write has ended, before the pages are read again. */
        val writeEnded = Job()
        var written = false
        var failure: CommitFailure? = null
    }

    /** What a commit could not write. */
    private sealed interface CommitFailure {
        /** The form refused the text typed in the field named [field]. */
        data class Refused(val field: String) : CommitFailure

        /** The write failed with [error]. */
        data class Failed(val error: PdfException) : CommitFailure
    }

    /** Writes a choice: a dropdown takes the first value, a list box all of them. */
    public suspend fun select(values: List<String>, item: FormFillItem): Unit = onMain {
        val control = item.control
        if (_mode.value != FormLayerMode.FILL || item.disabled || control !is FormFillControlChoice) return@onMain
        write(if (control.list) FormValueInputSelectedValues(values) else FormValueInputValue(values.firstOrNull()), item)
    }

    /**
     * Sets the text typed into a widget and not yet committed. A disabled box
     * takes none, and keeps a draft it already had.
     */
    public fun setDraft(text: String, item: FormFillItem) {
        if (item.disabled) return
        _drafts.value = _drafts.value + (FormWidgetKey(item) to text)
    }

    /** The text typed into [item] and not yet committed. */
    public fun draft(item: FormFillItem): String? = _drafts.value[FormWidgetKey(item)]

    /** Text [commitText] wrote to [item] that the page image may not show yet. */
    public fun committedText(item: FormFillItem): String? = _committedTexts.value[FormWidgetKey(item)]

    /**
     * The page image of [page] was drawn again. Drops the committed texts it
     * shows: each one whose commit started before that image was asked for, or
     * every one on the page when the model was made without the revisions or
     * the presented one is 0.
     */
    public fun pageRendered(page: PageRef) {
        val presented = presentedRevision(page)
        // Whether a commit's write still runs is not asked: its image can be
        // up before the write returns, and no other one comes.
        dropCommitted(committedPages.filterValues { it.page == page && (presented == 0L || it.commits.last().revision < presented) }.keys)
    }

    /**
     * Asks the widget's control for the cursor. Whether a control took it;
     * [focusedWidget] follows on the main thread, unless the page unloads or
     * [mode] leaves `FILL` on the way. `false`, without asking, while [mode]
     * isn't `FILL`. A failed move gives `false` too, and lands in [error].
     * With a stage, `true` can also mean the form waits for the box's page to
     * come in, and that wait can run out with no cursor moved and no error.
     */
    public suspend fun focus(item: FormFillItem): Boolean = onMain {
        if (_mode.value != FormLayerMode.FILL) return@onMain false
        // Before the form answers: a Next that waits may go on first.
        if (item.annotationRef != latestCursor) boxChanges++
        var took = false
        attempt { took = form.focus(item.fieldRef, FormFocusOptions(widget = item.annotationRef)) }
        took
    }

    /**
     * Moves the cursor to the next field in Tab's order, or the previous one.
     * Whether a control took it; `false` when the cursor leaves the form.
     * [focusedWidget] follows on the main thread, unless the page unloads or
     * [mode] leaves `FILL` on the way. `false`, without moving, while [mode]
     * isn't `FILL`. A failed move gives `false` too, and lands in [error].
     * With a stage, `true` can also mean the form waits for the box's page to
     * come in, and that wait can run out with no cursor moved and no error.
     *
     * It first waits until the form knows where the cursor is, and so until
     * the text typed in the boxes the cursor left is written. Nothing bounds
     * that wait. A call cancelled meanwhile moves nothing. Nor does one during
     * whose wait the cursor was sent to another box, by a tap or [focus]; it
     * gives `false`. Two calls that wait at the same time move one box, not
     * two.
     */
    public suspend fun focusNext(backward: Boolean): Boolean = onMain {
        val changes = boxChanges
        // The form starts from the box it was last told of.
        cursorCallsEnd()
        currentCoroutineContext().ensureActive()
        if (_mode.value != FormLayerMode.FILL || changes != boxChanges) return@onMain false
        var took = false
        attempt { took = form.focusNext(FormFocusNextOptions(backward = backward)) }
        took
    }

    /**
     * The view's control took the cursor: the form's next move starts from
     * [item]. Called on the main thread, the model has taken the report
     * before this waits for the form. Does nothing for a box on a page that
     * isn't loaded: one that has unloaded, or never was loaded.
     */
    public suspend fun controlFocused(item: FormFillItem) {
        atOnce { focused(item) }?.join()
    }

    /**
     * The view's control lost the cursor. Called on the main thread,
     * [focusedWidget] is `null` before this waits for anything, unless it is
     * another box by now. The form is told once the box's drafts are written,
     * and once for each [controlFocused]: not for a box that never reported
     * one, which is only released, nor for one whose page unloaded since,
     * which told the form already. Cancelling the caller ends its wait, not
     * the call to the form.
     */
    public suspend fun controlBlurred(item: FormFillItem) {
        atOnce { blurred(item) }?.join()
    }

    /**
     * Runs [change] on the main thread, also for a cancelled caller, since a
     * view reports its last blur while it goes away. A caller already there
     * has it run before this suspends, which [onMain] doesn't promise: inside
     * another immediate coroutine it waits its turn.
     */
    private suspend fun <T> atOnce(change: () -> T): T =
        if (Dispatchers.Main.immediate.isDispatchNeeded(EmptyCoroutineContext)) {
            withContext(NonCancellable + Dispatchers.Main.immediate) { change() }
        } else {
            change()
        }

    /** The call that tells the form, or `null` for none. Runs on the main thread. */
    private fun focused(item: FormFillItem): Job? {
        val widget = item.annotationRef ?: return null
        // A page that isn't loaded has no control, and nothing would tell of its blur.
        if (loadedItem(FormWidgetKey(item)) == null) return null
        blursToCome -= widget
        blurOthers(widget)
        toldCursors += widget
        // Not a change where Next sent it: `cursorRequested` set `latestCursor`.
        if (widget != latestCursor) boxChanges++
        latestCursor = widget
        return tellForm(FormWidgetEvent.FOCUS, item, widget)
    }

    /**
     * Blurs every other box the form thinks the cursor is in, when a view
     * reports the next box's focus first: a blur after that focus would take
     * the cursor out of the new box, and run the two boxes' actions in the
     * wrong order. Writes the box's draft first, as the view would have.
     */
    private fun blurOthers(widget: AnnotationRef) {
        for (other in itemsByPage.values.flatten()) {
            val left = other.annotationRef ?: continue
            if (left == widget || left !in toldCursors) continue
            draft(other)?.let { startCommit(it, other) }
            blurred(other)
            blursToCome += left
        }
    }

    /** The call that tells the form, or `null` for none. Runs on the main thread. */
    private fun blurred(item: FormFillItem): Job? {
        val widget = item.annotationRef ?: return null
        if (blursToCome.remove(widget)) return null
        if (widget == awaitedCursor) releaseAwaitedCursor()
        // Telling the form would run the box's on-blur action.
        if (!toldCursors.remove(widget)) return null
        // Not left to the form's event, which comes only after the writes:
        // until then a request for this box would publish nothing and open no
        // editor.
        if (widget == _focusedWidget.value) _focusedWidget.value = null
        return tellForm(FormWidgetEvent.BLUR, item, widget, after = writesTo(setOf(FormWidgetKey(item))))
    }

    /**
     * Tells the form [widget] took or lost the cursor, after the calls before
     * this one and the writes of [after]. Runs in [scope], started even when
     * that is ending and not cancelled with it, as [startCommit]'s writes
     * are. It doesn't hold the model, so a call still goes out when the view
     * drops it.
     *
     * Nothing bounds this wait: a form write that never returns holds this
     * call, and every one behind it. See #71; no timeout until a hung write
     * has been seen.
     */
    private fun tellForm(event: FormWidgetEvent, item: FormFillItem, widget: AnnotationRef, after: List<Job> = emptyList()): Job {
        // Read here: the coroutine must not capture the model.
        val form = form
        val before = cursorCall
        val previous = lastCursorCall
        val field = item.fieldRef
        val call = scope.launch(start = CoroutineStart.ATOMIC) {
            withContext(NonCancellable + Dispatchers.Main.immediate) {
                previous?.join()
                after.joinAll()
                before?.invoke(event, widget)
                try {
                    form.notifyWidgetEvent(field, widget, event)
                } catch (e: Exception) {
                    // Nobody waits on a report of where the cursor is.
                }
            }
        }
        lastCursorCall = call
        return call
    }

    /** Returns when every cursor call made so far has ended. */
    internal suspend fun cursorCallsEnd() {
        lastCursorCall?.join()
    }

    /** The widgets on loaded pages whose box gets a target. */
    private fun wantedTargets(): Set<AnnotationRef> =
        itemsByPage.values.flatten().filter(::lendsTarget).mapNotNullTo(HashSet()) { it.annotationRef }

    /**
     * Lends a target for each loaded widget that isn't disabled, and takes
     * back the others'. Only a text box's target takes the cursor. Runs on
     * the main thread.
     *
     * Performance: each target is a bridge call of its own, and the wanted
     * set is read again after each, so a page of many widgets lends them one
     * by one; the binding has no call that lends several at once.
     */
    private suspend fun syncTargets() {
        releaseUnwantedTargets()
        for (widget in wantedTargets()) {
            if (widget in targets || widget in lending) continue
            // The form takes the target even if this coroutine is cancelled
            // before it answers, so the answer is always awaited, and kept or
            // released before the cancellation shows.
            withContext(NonCancellable) { lend(widget) }
            currentCoroutineContext().ensureActive()
        }
    }

    /** Lends [widget]'s target, then keeps it, or takes it back if the page went in the meantime. */
    private suspend fun lend(widget: AnnotationRef) {
        lending += widget
        val registration = try {
            form.attachFocusTarget(widget, BoxTarget(widget, cursorBoxes, WeakReference(this), scope))
        } catch (e: Exception) {
            return
        } finally {
            lending -= widget
        }
        targetAttached?.invoke(widget)
        if (widget !in targets && widget in wantedTargets()) {
            targets[widget] = registration
        } else {
            release(registration)
        }
    }

    /**
     * Takes back the targets of widgets no longer loaded or no longer taking
     * the cursor, and publishes which boxes take it now. An awaited box among
     * them opens no editor, so it gives the cursor back.
     */
    private fun releaseUnwantedTargets() {
        val wanted = wantedTargets()
        if (awaitedCursor != null && awaitedCursor !in wanted) releaseAwaitedCursor()
        val unwanted = targets.keys - wanted
        for (widget in unwanted) targets.remove(widget)?.let(::release)
        publishCursorBoxes(wanted)
    }

    private fun releaseAllTargets() {
        targets.values.forEach(::release)
        targets.clear()
    }

    /** Takes a target back; a closed document has taken it back already. */
    private fun release(registration: Registration) {
        try {
            registration.unregister()
        } catch (e: Exception) {
            // Defensive: unregister does nothing once the document is closed.
        }
    }

    /** Publishes the boxes that take the cursor now: the text boxes among the lent targets, while the fields take input. */
    private fun publishCursorBoxes(wanted: Set<AnnotationRef> = wantedTargets()) {
        if (_mode.value != FormLayerMode.FILL) return cursorBoxes.set(emptySet())
        val textBoxes = itemsByPage.values.flatten().mapNotNullTo(HashSet()) { item ->
            item.annotationRef?.takeIf { item.control is FormFillControlText && it in wanted }
        }
        cursorBoxes.set(textBoxes)
    }

    /**
     * The form moved the cursor into [widget]'s box. The page may have
     * unloaded, or the box or every field stopped taking input, on the way
     * here: no control takes the cursor then. Runs on the main thread.
     */
    private fun cursorRequested(widget: AnnotationRef) {
        if (_mode.value != FormLayerMode.FILL) return
        val item = itemsByPage.values.flatten().firstOrNull { it.annotationRef == widget } ?: return
        if (item.disabled) return
        // A box that has the cursor already opens no editor to wait for.
        if (_focusedWidget.value == widget) return
        // Not before: a request that publishes nothing moves no cursor, so the
        // event of the box the view reported last still counts.
        latestCursor = widget
        awaitedCursor = if (item.control is FormFillControlText) widget else null
        _focusedWidget.value = widget
    }

    /**
     * Stops waiting for the awaited box's editor, and takes the cursor out of
     * the box if the form was never told it is there: the form has none to
     * drop then, and sends no event. Runs on the main thread.
     */
    private fun releaseAwaitedCursor() {
        val widget = awaitedCursor ?: return
        if (widget !in toldCursors && widget == _focusedWidget.value) _focusedWidget.value = null
        awaitedCursor = null
    }

    /**
     * A widget's cursor target. The form calls it on the kernel thread, so it
     * reads [cursorBoxes] and hands the move to the main thread without
     * waiting for it. The form keeps it until it is taken back, so it holds
     * the model weakly.
     */
    private class BoxTarget(
        private val widget: AnnotationRef,
        private val cursorBoxes: AtomicReference<Set<AnnotationRef>>,
        private val model: WeakReference<FormLayerModel>,
        private val scope: CoroutineScope,
    ) : FormFocusTarget {
        override fun takesCursor(): Boolean = widget in cursorBoxes.get()

        /**
         * Takes the cursor when the box is a text box that takes input now; a
         * toggle, a choice, a button or a signature or image box declines it.
         * `true` before the view has moved it: the view does that once the
         * main thread runs the request. `select` is not followed; a text
         * box's editor opens with its cursor at the end. `false` once the
         * model is gone.
         */
        override fun focus(select: Boolean): Boolean {
            if (widget !in cursorBoxes.get()) return false
            val model = model.get() ?: return false
            scope.launch(Dispatchers.Main) {
                model.cursorHop?.invoke(widget)
                model.cursorRequested(widget)
            }
            return true
        }
    }

    /**
     * Follows the form in [scope] until the returned job or the scope is
     * cancelled, or the document closes. A second call takes over from the
     * first: it cancels the first's job and keeps the targets lent so far.
     */
    public fun start(): Job {
        // Counted before the cancel, which on the main thread can run the
        // previous job's cleanup at once: the targets are this session's now.
        val session = ++observation
        val previous = observing
        previous?.cancel()
        // Started even when cancelled first, since only this job takes the
        // targets back.
        val job = scope.launch(start = CoroutineStart.ATOMIC) {
            try {
                onMain { observe(session) }
            } finally {
                withContext(NonCancellable + Dispatchers.Main.immediate) {
                    // The previous job may still keep a target it was lending.
                    previous?.join()
                    // The session is over: the form gets no cursor from this
                    // model until a page loads or a session starts again.
                    if (observation == session) releaseAllTargets()
                }
            }
        }
        observing = job
        return job
    }

    private suspend fun observe(session: Long) {
        observeCapability(
            viewer = form.viewer,
            events = form.observeEvents(),
            initial = {
                if (observation == session) {
                    refreshLayer()
                    syncTargets()
                }
            },
            // Performance: a revision is often a scroll or a zoom, and
            // each one costs two bridge reads here. The layer mode follows
            // the active tool, which sends no form event; an interaction
            // tool event, if the model took one, would let it read only
            // then.
            refresh = { if (observation == session) refreshLayer() },
            receive = { event -> if (observation == session) receive(event) },
        )
    }

    private suspend fun receive(event: FormEvent) {
        when (event) {
            is FormEventFocusChanged -> {
                val widget = event.widget
                val current = if (widget != null) {
                    // The form has a cursor only where it was told of one, so
                    // an event for a box that has reported its blur since, or
                    // that the cursor has moved on from, is out of date.
                    widget in toldCursors && widget == latestCursor
                } else {
                    // An earlier box's blur otherwise: the editor the cursor
                    // left lets go of it before the next one takes it, and
                    // the form drops its cursor in between. The box that has
                    // it now has not reported a blur.
                    awaitedCursor == null && _focusedWidget.value !in toldCursors
                }
                if (current) {
                    awaitedCursor = null
                    _focusedWidget.value = widget
                }
            }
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
            val changed = _mode.value != mode
            _mode.value = mode
            _settings.value = settings
            if (changed) {
                publishCursorBoxes()
                // No editor opens outside fill.
                if (mode != FormLayerMode.FILL) releaseAwaitedCursor()
            }
        }
    }

    /**
     * Writes [value] and reads the loaded pages again. The write's result, or
     * the [PdfException] it failed with.
     */
    private suspend fun write(value: FormValueInput, item: FormFillItem): Result<FormSetValueResult> {
        val outcome = setValue(value, item)
        if (outcome.isSuccess) reloadLoadedPages()
        return outcome
    }

    /** [write] without the read: publishes the write's result or error. */
    private suspend fun setValue(value: FormValueInput, item: FormFillItem): Result<FormSetValueResult> {
        val result = try {
            form.setValue(value, item.fieldRef)
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            val failure = controlError(e)
            fail(failure)
            return Result.failure(failure)
        }
        _lastRejection.value = if (result.status == FormSetValueStatus.REJECTED) result else null
        if (result.status != FormSetValueStatus.REJECTED) _error.value = null
        return Result.success(result)
    }

    /**
     * Asks the form to run [item]'s action, and clears [error] as its doc
     * says, unless [keepingError]: the same press's write just set it.
     */
    private suspend fun activate(item: FormFillItem, keepingError: Boolean = false) {
        val widget = item.annotationRef ?: return
        var clears = false
        if (!attempt { clears = dispatchedOrApplied(form.activate(widget)) }) return
        if (clears && !keepingError) _error.value = null
        reloadLoadedPages()
    }

    /**
     * Whether the actions plugin took the widget's action, even one it then
     * blocked or that failed, or the form's own scripts wrote something. A
     * widget with no action gives the form's `UNCHANGED`.
     */
    private fun dispatchedOrApplied(result: FormActivationResult): Boolean = when (result) {
        is FormActivationResultDispatched -> true
        is FormActivationResultForm -> result.result.status == FormCommitStatus.APPLIED
    }

    /**
     * Reads every loaded page's widgets again.
     *
     * Performance: each write does this, a bridge read per page, though a
     * value most often changes one page. A calculated field elsewhere can
     * change with it, so reading only the item's page would need the form to
     * tell which pages a write touched.
     */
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
        syncTargets()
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

    /** Runs [action] and drops a failure: a read nobody waits on. */
    private suspend fun quietly(action: suspend () -> Unit) {
        try {
            action()
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            // Left as it was.
        }
    }

    /** Publishes a failed write or cursor move, unless it was cancelled. */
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

    private fun loadedItem(key: FormWidgetKey): FormFillItem? =
        itemsByPage.values.firstNotNullOfOrNull { items -> items.firstOrNull { FormWidgetKey(it) == key } }

    internal companion object {
        /**
         * Whether [item]'s box gets a target: any box that isn't disabled.
         * The form stops at every field the user may fill in, buttons and
         * signature boxes too, and a stop with no target lent waits for a
         * control to come (or, with no stage, ends the move). Only a text
         * box's target takes the cursor ([publishCursorBoxes]); the others
         * decline, so the form passes over them.
         */
        fun lendsTarget(item: FormFillItem): Boolean = !item.disabled && item.annotationRef != null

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
public class FormWidgetKey(
    /** The field that owns the widget. */
    public val fieldRef: FormFieldRef,
    /** The widget annotation's PDF object number: the item's `annotObjectNumber` as a `Long`. */
    public val annotObjectNumber: Long,
) {
    public constructor(item: FormFillItem) : this(item.fieldRef, item.annotObjectNumber.toLong())

    /** `true` when [other] is a [FormWidgetKey] of the same field and widget. */
    override fun equals(other: Any?): Boolean =
        other is FormWidgetKey && other.fieldRef == fieldRef && other.annotObjectNumber == annotObjectNumber

    /** The two parts' hash, matching [equals]. */
    override fun hashCode(): Int = 31 * fieldRef.hashCode() + annotObjectNumber.hashCode()

    /** `FormWidgetKey(` and both parts, for logs. */
    override fun toString(): String = "FormWidgetKey(fieldRef=$fieldRef, annotObjectNumber=$annotObjectNumber)"
}
