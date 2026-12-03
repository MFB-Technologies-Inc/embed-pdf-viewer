package com.embedpdf

import kotlinx.coroutines.flow.Flow
import uniffi.epdf_plugin_history.HistoryEventListener
import uniffi.epdf_plugin_history.HistoryHandle

/**
 * A label for an undo or redo step. Its `key` selects a translation and `values` fills the
 * placeholders.
 */
public typealias HistoryChangeLabel = uniffi.epdf_plugin_history.HistoryChangeLabel
/** A text or numeric substitution in a [HistoryChangeLabel]. */
public typealias HistoryLabelValue = uniffi.epdf_plugin_history.HistoryLabelValue
/** A string substituted into a history label. */
public typealias HistoryLabelValueText = uniffi.epdf_plugin_history.HistoryLabelValue.Text
/** A numeric substitution, such as the number of annotations a step changes. */
public typealias HistoryLabelValueNumber = uniffi.epdf_plugin_history.HistoryLabelValue.Number
/**
 * Settings shared by every document in this plugin registration. The `limit` is the maximum undo
 * depth, 100 by default. The oldest steps are trimmed first.
 */
public typealias HistorySettings = uniffi.epdf_plugin_history.HistorySettings
/** A partial change to [HistorySettings]. A `null` `limit` keeps the current value. */
public typealias HistorySettingsPatch = uniffi.epdf_plugin_history.HistorySettingsPatch
/**
 * An unavailable step was forgotten along with older steps. A step can contain several parts.
 * On refusal, the refused parts stay in their original direction so you can retry them.
 * Other parts of the same step may already have moved. [HistoryEventUndoFailed] carries the cause.
 */
public typealias HistoryUndoFailure = uniffi.epdf_plugin_history.HistoryUndoFailure
/** Undo and redo outcomes and shared settings changes from [HistoryCapability.observeEvents]. */
public typealias HistoryEvent = uniffi.epdf_plugin_history.HistoryEvent
/**
 * The engine applied an undo, or a redo if `redo` is `true`. `skipped` counts parts the engine left
 * alone wholly or in part because they changed since the original step. Zero means everything
 * applied.
 */
public typealias HistoryEventUndone = uniffi.epdf_plugin_history.HistoryEvent.Undone
/** An undo or redo the engine refused, with the label, reason, and plugin error. */
public typealias HistoryEventUndoFailed = uniffi.epdf_plugin_history.HistoryEvent.UndoFailed
/** The new shared settings and the keys that changed. */
public typealias HistoryEventSettingsChanged = uniffi.epdf_plugin_history.HistoryEvent.SettingsChanged

/**
 * A document's history. [undo] and [redo] return when submitted; events
 * report confirmation or refusal. Get one with [PdfViewer.history]; the viewer
 * needs `ViewerConfig(history = true)`. Operations that need the document fail
 * with `instance-closed` after it closes. [observeEvents] completes.
 * @sample com.embedpdf.samples.undoTheLastChange
 */
public class HistoryCapability internal constructor(
    private val handle: HistoryHandle,
    internal val viewer: PdfViewer,
) {
    /**
     * Whether there's something to undo, including a text edit that's still being typed.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun canUndo(): Boolean = viewer.call { handle.canUndo() }

    /**
     * Whether there's a step to redo. This is `false` while a text edit is still being typed.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun canRedo(): Boolean = viewer.call { handle.canRedo() }

    /**
     * The label for the next undo, including an edit still being typed, or `null` if there's
     * nothing to undo.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun undoLabel(): HistoryChangeLabel? = viewer.call { handle.undoLabel() }

    /**
     * The label for the next redo, or `null` if there's nothing to redo or an edit is still being
     * typed.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun redoLabel(): HistoryChangeLabel? = viewer.call { handle.redoLabel() }

    /**
     * Submits the last step for undo, after any earlier changes. The view shows the pending undo
     * immediately. With nothing to undo, there's no step to submit.
     *
     * Observe [HistoryEventUndone] or [HistoryEventUndoFailed] for the engine's answer.
     *
     * @throws PdfException with [PdfException.Code.INVALID_INPUT] if there's a step to submit and
     *   a change group is open, or [PdfException.Code.INSTANCE_CLOSED] after the document closes
     *   or the viewer is destroyed.
     */
    public suspend fun undo() {
        viewer.call { handle.undo() }
    }

    /**
     * Submits the last undone step for redo. With nothing to redo, there's nothing to submit.
     * Observe [HistoryEventUndone] or [HistoryEventUndoFailed] for the engine's answer.
     *
     * @throws PdfException with [PdfException.Code.INVALID_INPUT] if there's a step to submit and
     *   a change group is open, or [PdfException.Code.INSTANCE_CLOSED] after the document closes
     *   or the viewer is destroyed.
     */
    public suspend fun redo() {
        viewer.call { handle.redo() }
    }

    /**
     * Forgets the document's undo and redo steps. The next recorded edit starts a new history.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun clear() {
        viewer.call { handle.clear() }
    }

    /**
     * Reads the settings shared by all documents in this plugin registration.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun settings(): HistorySettings = viewer.call { handle.settings() }

    /**
     * Applies the supplied settings to all documents in this plugin registration. A new limit trims
     * older steps when the next change is recorded. A limit below 1 counts as 1.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun updateSettings(patch: HistorySettingsPatch) {
        viewer.call { handle.updateSettings(patch) }
    }

    /**
     * Restores the settings from plugin registration for all documents that use it.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun resetSettings() {
        viewer.call { handle.resetSettings() }
    }

    /**
     * Undo and redo outcomes and settings changes. Completes when the document
     * closes (at once if it already has) or the viewer is destroyed. Each
     * collection is a new subscription.
     */
    public fun observeEvents(): Flow<HistoryEvent> = viewer.registry.stream { channel ->
        handle.subscribe(
            object : HistoryEventListener {
                override fun onEvent(event: HistoryEvent) {
                    channel.trySend(event)
                }

                override fun onEnd() {
                    channel.close()
                }
            },
        )
    }
}

/**
 * The history capability for [document]. Throws `unsupported` when the viewer
 * was built without the history plugin, whatever the document's state.
 */
public suspend fun PdfViewer.history(document: DocumentInfo): HistoryCapability =
    HistoryCapability(call { host.history(document.id) }, this)
