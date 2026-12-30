package com.embedpdf

import kotlinx.coroutines.flow.Flow
import uniffi.epdf_plugin_outline.OutlineEventListener
import uniffi.epdf_plugin_outline.OutlineHandle

/**
 * An outline item's PDF `objectNumber`. It stays the same while the item lives, including after a
 * move.
 */
public typealias OutlineItemRef = uniffi.epdf_plugin_outline.OutlineItemRef
/**
 * One bookmark in the document. `parent` is `null` at the top level. `target` gives its
 * destination, and `action` is its action tree when present. `open` records whether the file starts
 * it expanded, and `color` is `null` when the file uses the default.
 */
public typealias OutlineItem = uniffi.epdf_plugin_outline.OutlineItem
/**
 * An item as shown in a tree view, with its depth (0 at the top level), whether it has children,
 * and whether it's expanded.
 */
public typealias OutlineRow = uniffi.epdf_plugin_outline.OutlineRow
/**
 * Every outline item in depth-first order. `incomplete` is `true` if part of the outline couldn't
 * be read.
 */
public typealias OutlineSnapshot = uniffi.epdf_plugin_outline.OutlineSnapshot
/** A position among one parent's children, at either end or relative to a sibling. */
public typealias OutlinePosition = uniffi.epdf_plugin_outline.OutlinePosition
/** Before the first child of the destination parent. */
public typealias OutlinePositionStart = uniffi.epdf_plugin_outline.OutlinePosition.Start
/** After the last child of the destination parent. */
public typealias OutlinePositionEnd = uniffi.epdf_plugin_outline.OutlinePosition.End
/** Immediately before the named sibling among the destination parent's children. */
public typealias OutlinePositionBefore = uniffi.epdf_plugin_outline.OutlinePosition.Before
/** Immediately after the named sibling among the destination parent's children. */
public typealias OutlinePositionAfter = uniffi.epdf_plugin_outline.OutlinePosition.After
/**
 * A bookmark draft for [OutlineCapability.create]. A `null` `parent` places it at the top level. A
 * `null` `position` puts it last among its siblings.
 *
 * If you omit `target`, it uses [OutlineCapability.currentViewTarget]. Set `clearTarget` to leave
 * it without a destination. If you omit `title`, it uses selected text when readable, otherwise the
 * viewer's localized Untitled label. Supply `color` as `#rrggbb`.
 */
public typealias OutlineItemInput = uniffi.epdf_plugin_outline.OutlineItemInput
/**
 * A partial change for [OutlineCapability.update]. A `null` field keeps its value. Naming the
 * target or color in `clear` removes it even if the patch also supplies a new value. The `open`
 * flag only applies to items with children.
 */
public typealias OutlineItemPatch = uniffi.epdf_plugin_outline.OutlineItemPatch
/** The fields you can remove in [OutlineItemPatch], the item's target and text color. */
public typealias OutlinePatchKey = uniffi.epdf_plugin_outline.OutlinePatchKey
/** If `select` is set, [OutlineCapability.create] selects the new item and expands its ancestors. */
public typealias OutlineCreateOptions = uniffi.epdf_plugin_outline.OutlineCreateOptions
/** Confirmed bookmark edits and outline reads from [OutlineCapability.observeEvents]. */
public typealias OutlineEvent = uniffi.epdf_plugin_outline.OutlineEvent
/**
 * A confirmed create, update, move, deletion, or restore, with the affected items and the change
 * origin. For a deletion, an item precedes its descendants.
 */
public typealias OutlineEventChanged = uniffi.epdf_plugin_outline.OutlineEvent.Changed
/**
 * A snapshot from the first read or a reread. It arrives without individual item change events for
 * the read.
 */
public typealias OutlineEventResynced = uniffi.epdf_plugin_outline.OutlineEvent.Resynced

/**
 * Outline reads, navigation and undoable edits for one open document. Get one
 * with [PdfViewer.outline]; the viewer needs `ViewerConfig(outline = true)`.
 * Operations that need the document fail with `instance-closed` after it closes.
 * [observeEvents] completes.
 * @sample com.embedpdf.samples.readTheOutline
 */
public class OutlineCapability internal constructor(
    private val handle: OutlineHandle,
    internal val viewer: PdfViewer,
) {
    /**
     * Lists all bookmarks depth first, including pending edits. The list is empty until the outline
     * is available. Use [ensureLoaded] to read it.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun list(): List<OutlineItem> = viewer.call { handle.list() }

    /**
     * The bookmark for a reference, or `null` if the outline doesn't contain it.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun item(ref: OutlineItemRef): OutlineItem? = viewer.call { handle.item(ref) }

    /** The top-level items when [parent] is `null`. */
    public suspend fun children(parent: OutlineItemRef? = null): List<OutlineItem> = viewer.call { handle.children(parent) }

    /**
     * The visible tree rows in depth-first order. An item appears when all its ancestors are
     * expanded.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun rows(): List<OutlineRow> = viewer.call { handle.rows() }

    /**
     * The last bookmark in reading order whose destination is at or above the top of the view.
     * Returns `null` before the first such destination or without a stage.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun currentItem(): OutlineItemRef? = viewer.call { handle.currentItem() }

    /**
     * Selected bookmarks in selection order. Items removed from the outline drop out.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun selectedItems(): List<OutlineItemRef> = viewer.call { handle.selectedItems() }

    /**
     * Replaces the selected bookmarks. An empty list clears it, and references absent from the
     * outline are ignored.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun select(refs: List<OutlineItemRef>) {
        viewer.call { handle.select(refs) }
    }

    /**
     * Load state of the outline. Use [ensureLoaded] to start an on-demand read.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun status(): ResourceStatus = viewer.call { handle.status() }

    /**
     * Whether a loop or read limit prevented loading the full outline. You can still read the part
     * that loaded.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun isIncomplete(): Boolean = viewer.call { handle.isIncomplete() }

    /**
     * Whether an item's children are expanded. Returns `false` for a leaf or missing item.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun isExpanded(ref: OutlineItemRef): Boolean = viewer.call { handle.isExpanded(ref) }

    /**
     * Whether the session has `doc.outline.modify`, which every bookmark edit needs.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun canEdit(): Boolean = viewer.call { handle.canEdit() }

    /**
     * The default destination for a new bookmark. It records the first visible page and the
     * viewport's inset top-left corner in page-space points, clamped to the page bounds. Following
     * the destination keeps the zoom. Returns `null` without a stage or a visible page.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun currentViewTarget(): PageLinkTarget? = viewer.call { handle.currentViewTarget() }

    /**
     * Follows a bookmark. An installed actions plugin runs its action tree when present. Otherwise
     * the target is followed as a link.
     *
     * @return what happened or what you still need to handle, such as a [LinkActivationUri]. A
     *   [LinkActivationOpenedUri] is already with your [ViewerUriOpener]. When an action is
     *   dispatched, observe [ActionsCapability.observeEvents] for its outcome.
     * @throws PdfException with [PdfException.Code.NOT_FOUND] if the bookmark is absent, or
     *   [PdfException.Code.INSTANCE_CLOSED] after the document closes or the viewer is destroyed.
     */
    public suspend fun activate(ref: OutlineItemRef): LinkActivation = viewer.call { handle.activate(ref) }

    /**
     * Reads the outline if needed, or joins a read already in progress. The snapshot and
     * [OutlineEventResynced] are available when the read completes. A later call retries a failed
     * read.
     * Cancelling the call stops waiting. A read already requested can still update the outline.
     *
     * @throws PdfException if the read fails, or with [PdfException.Code.INSTANCE_CLOSED] after
     *   the document closes or the viewer is destroyed.
     * @throws kotlin.coroutines.cancellation.CancellationException if the calling coroutine is
     *   cancelled.
     */
    public suspend fun ensureLoaded() {
        viewer.callCancellable { token -> handle.ensureLoaded(token) }
    }

    /**
     * Re-reads the outline from the document. [observeEvents] also reports confirmed edits as they
     * arrive.
     * Cancelling the call stops waiting. A read already requested can still update the outline.
     *
     * @throws PdfException if the read fails, or with [PdfException.Code.INSTANCE_CLOSED] after
     *   the document closes or the viewer is destroyed.
     * @throws kotlin.coroutines.cancellation.CancellationException if the calling coroutine is
     *   cancelled.
     */
    public suspend fun refresh() {
        viewer.callCancellable { token -> handle.refresh(token) }
    }

    /**
     * A change that started lands even when the caller is cancelled, and the caller then sees its
     * cancellation rather than the result (see the
     * [Cancellation guide](https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/guides/concepts.html#cancellation)).
     *
     * @throws PdfException with [PdfException.Code.PERMISSION_DENIED] without `doc.outline.modify`,
     *   [PdfException.Code.NOT_FOUND] if the parent or anchor sibling is absent,
     *   [PdfException.Code.INVALID_INPUT] for an unsupported draft field value such as an invalid
     *   color, or [PdfException.Code.INSTANCE_CLOSED] after the document closes or the viewer is
     *   destroyed.
     */
    public suspend fun create(input: OutlineItemInput, options: OutlineCreateOptions = OutlineCreateOptions()): OutlineItem =
        viewer.callCancellable { token -> handle.create(input, options, token) }

    /**
     * A change that started lands even when the caller is cancelled, and the caller then sees its
     * cancellation rather than the result (see the
     * [Cancellation guide](https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/guides/concepts.html#cancellation)).
     *
     * @throws PdfException with [PdfException.Code.PERMISSION_DENIED] without `doc.outline.modify`,
     *   [PdfException.Code.NOT_FOUND] if the bookmark is absent, [PdfException.Code.INVALID_INPUT]
     *   for an unsupported patch value, or [PdfException.Code.INSTANCE_CLOSED] after the document
     *   closes or the viewer is destroyed.
     */
    public suspend fun update(ref: OutlineItemRef, patch: OutlineItemPatch): OutlineItem =
        viewer.callCancellable { token -> handle.update(ref, patch, token) }

    /**
     * Moves [refs] under [parent], the top level when `null`, at [position].
     *
     * A change that started lands even when the caller is cancelled, and the caller then sees its
     * cancellation rather than the result (see the
     * [Cancellation guide](https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/guides/concepts.html#cancellation)).
     *
     * @throws PdfException with [PdfException.Code.PERMISSION_DENIED] without `doc.outline.modify`,
     *   [PdfException.Code.NOT_FOUND] if an item or the parent is absent, or the anchor isn't a
     *   sibling at the destination,
     *   [PdfException.Code.INVALID_INPUT] if a reference is repeated, a moved item already sits
     *   under another moved item, the destination parent is at or under a moved item, or the anchor
     *   sibling is one of the moved items, or [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun move(refs: List<OutlineItemRef>, parent: OutlineItemRef?, position: OutlinePosition = OutlinePositionEnd) {
        viewer.callCancellable { token -> handle.moveItems(refs, parent, position, token) }
    }

    /**
     * A change that started lands even when the caller is cancelled, and the caller then sees its
     * cancellation rather than the result (see the
     * [Cancellation guide](https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/guides/concepts.html#cancellation)).
     *
     * @throws PdfException with [PdfException.Code.PERMISSION_DENIED] without `doc.outline.modify`,
     *   [PdfException.Code.NOT_FOUND] if a named bookmark is absent, or
     *   [PdfException.Code.INSTANCE_CLOSED] after the document closes or the viewer is destroyed.
     */
    public suspend fun delete(refs: List<OutlineItemRef>) {
        viewer.callCancellable { token -> handle.deleteItems(refs, token) }
    }

    /**
     * Shows a bookmark's children in [rows], subject to its ancestors' expansion.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun expand(ref: OutlineItemRef) {
        viewer.call { handle.expand(ref) }
    }

    /**
     * Hides a bookmark's children and descendants in [rows].
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun collapse(ref: OutlineItemRef) {
        viewer.call { handle.collapse(ref) }
    }

    /**
     * Toggles the bookmark's expansion in [rows]. A missing bookmark has no effect.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun toggle(ref: OutlineItemRef) {
        viewer.call { handle.toggle(ref) }
    }

    /**
     * Expands a bookmark's ancestors so its own row appears in [rows].
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun reveal(ref: OutlineItemRef) {
        viewer.call { handle.reveal(ref) }
    }

    /**
     * Expands every bookmark with children.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun expandAll() {
        viewer.call { handle.expandAll() }
    }

    /**
     * Shows only top-level bookmarks in [rows].
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun collapseAll() {
        viewer.call { handle.collapseAll() }
    }

    /**
     * Outline changes and resyncs. Completes when the document closes (at
     * once if it already has) or the viewer is destroyed. Each collection is a
     * new subscription.
     */
    public fun observeEvents(): Flow<OutlineEvent> = viewer.registry.stream { channel ->
        handle.subscribe(
            object : OutlineEventListener {
                override fun onEvent(event: OutlineEvent) {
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
 * The outline capability for [document]. Throws `unsupported` when the viewer
 * was built without the outline plugin, whatever the document's state.
 */
public suspend fun PdfViewer.outline(document: DocumentInfo): OutlineCapability =
    OutlineCapability(call { host.outline(document.id) }, this)
