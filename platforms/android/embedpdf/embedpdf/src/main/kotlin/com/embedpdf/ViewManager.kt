package com.embedpdf

import kotlinx.coroutines.flow.Flow
import uniffi.epdf_plugin_view_manager.ViewManagerEventListener
import uniffi.epdf_plugin_view_manager.ViewManagerHandle

/**
 * One pane: its `id`, its tabs' `documentIds` in tab order, and the
 * `activeDocumentId` it shows, `null` when it shows none.
 */
public typealias PaneInfo = uniffi.epdf_plugin_view_manager.PaneInfo
/** A pane that was created or removed, by `paneId`. */
public typealias PaneEvent = uniffi.epdf_plugin_view_manager.PaneEvent
/**
 * The focused pane changed. `paneId` is the new one, or `null` when no pane
 * has the focus.
 */
public typealias PaneFocusChangedEvent = uniffi.epdf_plugin_view_manager.PaneFocusChangedEvent
/**
 * A document, `documentId`, changed panes.
 *
 * `fromPaneId` is `null` for a document that just opened and wasn't in a
 * pane, and `toPaneId` is `null` for one that left every pane, as a closed
 * document does.
 */
public typealias DocumentMovedEvent = uniffi.epdf_plugin_view_manager.DocumentMovedEvent
/**
 * What [ViewManagerCapability.observeEvents] delivers: one of the
 * `ViewManagerEvent*` variants below, each carrying its event record as
 * `event`.
 */
public typealias ViewManagerEvent = uniffi.epdf_plugin_view_manager.ViewManagerEvent
/** A pane was created. Its `event` is a [PaneEvent]. */
public typealias ViewManagerEventPaneCreated = uniffi.epdf_plugin_view_manager.ViewManagerEvent.PaneCreated
/** A pane was removed. Its `event` is a [PaneEvent]. */
public typealias ViewManagerEventPaneRemoved = uniffi.epdf_plugin_view_manager.ViewManagerEvent.PaneRemoved
/** The focus moved to another pane, or away from every pane. Its `event` is a [PaneFocusChangedEvent]. */
public typealias ViewManagerEventFocusChanged = uniffi.epdf_plugin_view_manager.ViewManagerEvent.FocusChanged
/** A document moved into, out of or between panes. Its `event` is a [DocumentMovedEvent]. */
public typealias ViewManagerEventDocumentMoved = uniffi.epdf_plugin_view_manager.ViewManagerEvent.DocumentMoved

/**
 * Panes over the open documents: each pane is a tab strip with one active
 * document, and the panes partition the documents. Get it with
 * [PdfViewer.viewManager]; the viewer needs `ViewerConfig(viewManager = true)`.
 * One capability for the whole viewer. It keeps the viewer alive. After
 * `destroy`, operations fail with `instance-closed` and [observeEvents] completes. Documents are
 * [DocumentInfo]s, as every other capability takes them; panes are the ids
 * [panes] lists. No member throws for an id it doesn't know, as on the web: an
 * unknown pane is ignored. [setFocusedPane], [createPane], [splitPane] and
 * [addDocument] don't check documents or panes against what's open: a closed
 * document lands as a tab (or an unknown pane as the focus) until the open
 * documents next change.
 */
public class ViewManagerCapability internal constructor(
    private val handle: ViewManagerHandle,
    internal val viewer: PdfViewer,
) {
    /** In display order. */
    public suspend fun panes(): List<PaneInfo> = viewer.call { handle.panes() }

    /**
     * The pane with this id, or `null` when there is none.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   viewer is destroyed.
     */
    public suspend fun pane(id: String): PaneInfo? = viewer.call { handle.pane(id) }

    /**
     * The pane ids, in display order.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   viewer is destroyed.
     */
    public suspend fun paneOrder(): List<String> = viewer.call { handle.paneOrder() }

    /**
     * The focused pane's id, or `null` when no pane has the focus.
     *
     * A document that opens lands in the focused pane. The first document
     * opened creates a default pane.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   viewer is destroyed.
     */
    public suspend fun focusedPaneId(): String? = viewer.call { handle.focusedPaneId() }

    /** The id of the pane that holds [document], if any. */
    public suspend fun pane(document: DocumentInfo): String? = viewer.call { handle.paneOfDocument(document.id) }

    /** A new pane, focused. Each document moves in from wherever it was. */
    public suspend fun createPane(documents: List<DocumentInfo> = emptyList()): String =
        viewer.call { handle.createPane(documents.map { it.id }) }

    /** Its documents go to [movingDocumentsTo], else the focused pane, else the last one. */
    public suspend fun removePane(id: String, movingDocumentsTo: String? = null) {
        viewer.call { handle.removePane(id, movingDocumentsTo) }
    }

    /** Clamped into the order. An index below zero throws `invalid-input`. */
    public suspend fun movePane(id: String, toIndex: Int) {
        val index = toIndex.toWireUInt("pane index")
        viewer.call { handle.movePane(id, index) }
    }

    /**
     * Gives a pane the focus, or takes it from every pane when [id] is
     * `null`.
     *
     * The id isn't checked: an id no pane has becomes the focus as given.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   viewer is destroyed.
     */
    public suspend fun setFocusedPane(id: String?) {
        viewer.call { handle.setFocusedPane(id) }
    }

    /**
     * A new pane showing [document], beside pane [paneId] (or the focused
     * pane), focused. Returns the new pane's id.
     */
    public suspend fun splitPane(document: DocumentInfo, paneId: String? = null): String =
        viewer.call { handle.splitPane(document.id, paneId) }

    /**
     * Shows one of pane [paneId]'s tabs, or none when [document] is `null`.
     *
     * A document the pane doesn't hold, or a pane that doesn't exist, is
     * ignored.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   viewer is destroyed.
     */
    public suspend fun setActiveDocument(document: DocumentInfo?, paneId: String) {
        viewer.call { handle.setActiveDocument(paneId, document?.id) }
    }

    /**
     * Adds [document] to pane [paneId]; a document another pane holds moves.
     * `null` [index] appends. An index below zero throws `invalid-input`.
     */
    public suspend fun addDocument(document: DocumentInfo, paneId: String, index: Int? = null) {
        val wire = index?.toWireUInt("tab index")
        viewer.call { handle.addDocument(paneId, document.id, wire) }
    }

    /**
     * Takes a tab out of pane [paneId] without closing the document.
     *
     * When it was the pane's active tab, the tab that took its place becomes
     * active, or the one before it when it was last. A document the pane
     * doesn't hold is ignored.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   viewer is destroyed.
     */
    public suspend fun removeDocument(document: DocumentInfo, paneId: String) {
        viewer.call { handle.removeDocument(paneId, document.id) }
    }

    /** Reorders a tab inside pane [paneId]. An index below zero throws `invalid-input`. */
    public suspend fun moveDocument(document: DocumentInfo, paneId: String, toIndex: Int) {
        val wire = toIndex.toWireUInt("tab index")
        viewer.call { handle.moveDocumentWithin(paneId, document.id, wire) }
    }

    /**
     * Drags a tab from pane [fromPaneId] into pane [toPaneId], where it
     * becomes active. `null` [index] appends. An index below zero throws
     * `invalid-input`.
     */
    public suspend fun moveDocument(document: DocumentInfo, fromPaneId: String, toPaneId: String, index: Int? = null) {
        val wire = index?.toWireUInt("tab index")
        viewer.call { handle.moveDocumentBetween(fromPaneId, toPaneId, document.id, wire) }
    }

    /**
     * Pane events. Completes when the viewer is destroyed (at once if it
     * already has been). Each collection is a new subscription.
     */
    public fun observeEvents(): Flow<ViewManagerEvent> = viewer.registry.stream { channel ->
        handle.subscribe(
            object : ViewManagerEventListener {
                override fun onEvent(event: ViewManagerEvent) {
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
 * The viewer's view manager. Throws `unsupported` when the viewer was built
 * without the view-manager plugin.
 */
public suspend fun PdfViewer.viewManager(): ViewManagerCapability =
    ViewManagerCapability(call { host.viewManager() }, this)
