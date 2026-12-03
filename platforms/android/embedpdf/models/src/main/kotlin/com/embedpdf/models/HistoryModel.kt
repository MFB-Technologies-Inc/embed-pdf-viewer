package com.embedpdf.models

import com.embedpdf.HistoryCapability
import com.embedpdf.HistoryChangeLabel
import com.embedpdf.HistoryEvent
import com.embedpdf.HistoryEventSettingsChanged
import com.embedpdf.HistoryEventUndoFailed
import com.embedpdf.HistoryEventUndone
import com.embedpdf.HistoryLabelValueNumber
import com.embedpdf.HistoryLabelValueText
import com.embedpdf.I18nCapability
import com.embedpdf.I18nParam
import com.embedpdf.I18nParamNumber
import com.embedpdf.I18nParamText
import com.embedpdf.PdfException
import com.embedpdf.PdfViewer
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlin.coroutines.cancellation.CancellationException

/**
 * An observable model of a document's undo history, which undo and redo
 * controls read.
 *
 * Every state is a snapshot of the kernel, read again after each state
 * revision and history event while [run] runs, and after each action. A
 * refresh that started earlier never overwrites one that started later. A
 * failed read, as when the document closes, turns [canUndo] and [canRedo]
 * off and sets [error]; [run] ends with one more refresh, so a closed
 * document leaves them off.
 *
 * [undoTitle] and [redoTitle] are [HistoryStrings.undo] and
 * [HistoryStrings.redo], or, when the model has a [translator] and there is a
 * change to name, [HistoryStrings.undoTitle] and [HistoryStrings.redoTitle]
 * of the change's description: "Undo Rotate pages". [notice] is a value and
 * [noticeText] its words from [HistoryStrings.notice]. The strings default to
 * English; a Compose layer passes resource-backed ones.
 *
 * The state lives on the main thread: every call switches to
 * `Dispatchers.Main.immediate` itself.
 * @sample com.embedpdf.samples.bindUndo
 */
public class HistoryModel(
    private val viewer: PdfViewer,
    private val history: HistoryCapability,
    private val translator: I18nCapability? = null,
    /** The words of [undoTitle], [redoTitle] and [noticeText]; English by default. */
    private val strings: HistoryStrings = HistoryStrings.English,
) {
    private val _canUndo = MutableStateFlow(false)
    private val _canRedo = MutableStateFlow(false)
    private val _undoLabel = MutableStateFlow<HistoryChangeLabel?>(null)
    private val _redoLabel = MutableStateFlow<HistoryChangeLabel?>(null)
    private val _undoTitle = MutableStateFlow(strings.undo)
    private val _redoTitle = MutableStateFlow(strings.redo)
    private val _submitting = MutableStateFlow(false)
    private val _notice = MutableStateFlow<HistoryNotice?>(null)
    private val _noticeText = MutableStateFlow<String?>(null)
    private val _error = MutableStateFlow<PdfException?>(null)

    /** Whether history can undo a change, as of the latest read. */
    public val canUndo: StateFlow<Boolean> = _canUndo.asStateFlow()
    /** Whether history can redo a change, as of the latest read. */
    public val canRedo: StateFlow<Boolean> = _canRedo.asStateFlow()
    /** The next undo entry's label, or `null` when there's no label. */
    public val undoLabel: StateFlow<HistoryChangeLabel?> = _undoLabel.asStateFlow()
    /** The next redo entry's label, or `null` when there's no label. */
    public val redoLabel: StateFlow<HistoryChangeLabel?> = _redoLabel.asStateFlow()
    /** The undo control's title, with the change's description when translation is available. */
    public val undoTitle: StateFlow<String> = _undoTitle.asStateFlow()
    /** The redo control's title, with the change's description when translation is available. */
    public val redoTitle: StateFlow<String> = _redoTitle.asStateFlow()

    /** Whether an [undo] or [redo] is out; a second one asked for meanwhile is ignored. */
    public val submitting: StateFlow<Boolean> = _submitting.asStateFlow()

    /** Why the last undo or redo skipped some of its parts, `null` when it skipped none. */
    public val notice: StateFlow<HistoryNotice?> = _notice.asStateFlow()

    /** [notice] in words, from [HistoryStrings.notice]; `null` with it. */
    public val noticeText: StateFlow<String?> = _noticeText.asStateFlow()
    /** The latest history read, submission, or undo or redo failure, if any. */
    public val error: StateFlow<PdfException?> = _error.asStateFlow()

    internal val snapshots = SnapshotRefresh()
    private var observation = 0L

    /** Observes until the document closes or the calling coroutine is cancelled. */
    public suspend fun run(): Unit = onMain {
        val session = ++observation
        try {
            observeCapability(
                viewer = viewer,
                events = history.observeEvents(),
                initial = { if (observation == session) refresh() },
                refresh = { if (observation == session) refresh() },
                receive = { if (observation == session) receive(it) },
            )
            if (observation == session) refresh()
        } finally {
            if (observation == session) snapshots.invalidate()
        }
    }

    /** Reads the current undo and redo availability and labels, and updates the control titles. */
    public suspend fun refresh(): Unit = onMain {
        snapshots.run(
            load = {
                val canUndo = history.canUndo()
                val canRedo = history.canRedo()
                val undo = history.undoLabel()
                val redo = history.redoLabel()
                Snapshot(canUndo, canRedo, undo, redo, title(undo, redo = false), title(redo, redo = true))
            },
            apply = {
                // A state flow keeps a value equal to the one it holds, so a
                // revision that leaves the history alone notifies no one.
                _canUndo.value = it.canUndo
                _canRedo.value = it.canRedo
                _undoLabel.value = it.undoLabel
                _redoLabel.value = it.redoLabel
                _undoTitle.value = it.undoTitle
                _redoTitle.value = it.redoTitle
            },
            failure = {
                _canUndo.value = false
                _canRedo.value = false
                _error.value = controlError(it)
            },
        )
    }

    /**
     * Submits an undo and refreshes the controls. A submission in progress suppresses the request.
     */
    public suspend fun undo(): Unit = submit { history.undo() }

    /**
     * Submits a redo and refreshes the controls. A submission in progress suppresses the request.
     */
    public suspend fun redo(): Unit = submit { history.redo() }

    internal suspend fun receive(event: HistoryEvent): Unit = onMain {
        when (event) {
            is HistoryEventUndoFailed -> {
                _error.value = PdfException(PdfException.Code(event.error.code), event.error.message)
                setNotice(null)
            }
            is HistoryEventUndone -> {
                _error.value = null
                val skipped = minOf(event.skipped, Long.MAX_VALUE.toULong()).toLong()
                setNotice(
                    when {
                        skipped == 0L -> null
                        event.redo -> HistoryNotice.SkippedRedo(skipped)
                        else -> HistoryNotice.SkippedUndo(skipped)
                    },
                )
            }
            is HistoryEventSettingsChanged -> Unit
        }
        refresh()
    }

    private suspend fun submit(action: suspend () -> Unit): Unit = onMain {
        if (_submitting.value) return@onMain
        _submitting.value = true
        _error.value = null
        setNotice(null)
        try {
            try {
                action()
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                _error.value = controlError(e)
            }
            refresh()
        } finally {
            _submitting.value = false
        }
    }

    private fun setNotice(notice: HistoryNotice?) {
        _notice.value = notice
        _noticeText.value = notice?.let(strings::notice)
    }

    private suspend fun title(label: HistoryChangeLabel?, redo: Boolean): String {
        val verb = if (redo) strings.redo else strings.undo
        val translator = translator ?: return verb
        if (label == null) return verb
        val params: Map<String, I18nParam> = label.values.mapValues { (_, value) ->
            when (value) {
                is HistoryLabelValueText -> I18nParamText(value.value)
                is HistoryLabelValueNumber -> I18nParamNumber(value.value)
            }
        }
        val description = translator.t(label.key, params, fallback = strings.change)
        return if (redo) strings.redoTitle(description) else strings.undoTitle(description)
    }

    private data class Snapshot(
        val canUndo: Boolean,
        val canRedo: Boolean,
        val undoLabel: HistoryChangeLabel?,
        val redoLabel: HistoryChangeLabel?,
        val undoTitle: String,
        val redoTitle: String,
    )
}
