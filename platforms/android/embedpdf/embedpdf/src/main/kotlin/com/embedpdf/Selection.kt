package com.embedpdf

import kotlinx.coroutines.flow.Flow
import uniffi.epdf_plugin_selection.SelectionEventListener
import uniffi.epdf_plugin_selection.SelectionHandle

/**
 * Shared selection style and input settings for this plugin registration. `dragThresholdPx` is the
 * movement before a press becomes a drag, 4 viewport pixels by default. A `null` `color` uses the
 * viewer accent at 35% opacity, and `handles` styles the grips.
 */
public typealias SelectionSettings = uniffi.epdf_plugin_selection.SelectionSettings
/**
 * A partial change for [SelectionCapability.updateSettings]. `clearColor` restores the default
 * highlight color. Otherwise a `null` field keeps its value.
 */
public typealias SelectionSettingsPatch = uniffi.epdf_plugin_selection.SelectionSettingsPatch
/**
 * The selection grips' CSS `color` and `shadow` (`box-shadow`). A `null` color uses the viewer
 * accent.
 */
public typealias SelectionHandleSettings = uniffi.epdf_plugin_selection.SelectionHandleSettings
/**
 * A partial change to [SelectionHandleSettings]. `clearColor` restores the default color. Otherwise
 * a `null` field keeps its value.
 */
public typealias SelectionHandleSettingsPatch = uniffi.epdf_plugin_selection.SelectionHandleSettingsPatch

/**
 * A `page` and its PDFium character `index`. Kotlin string offsets use a different coordinate
 * space.
 */
public typealias SelectionTextPosition = uniffi.epdf_plugin_selection.SelectionTextPosition
/** A range in document order, from the included `start` to the excluded `end`. It can span pages. */
public typealias SelectionTextRange = uniffi.epdf_plugin_selection.SelectionTextRange
/** A cross-page range or a span of characters on one page. A [SearchHit] supplies a span. */
public typealias SelectionInput = uniffi.epdf_plugin_selection.SelectionInput
/** A half-open [SelectionTextRange] that can cross pages. */
public typealias SelectionInputRange = uniffi.epdf_plugin_selection.SelectionInput.Range
/** `count` characters on `page`, beginning at PDFium character index `start`. */
public typealias SelectionInputSpan = uniffi.epdf_plugin_selection.SelectionInput.Span
/**
 * One visual line of a selection, in page-space points with the origin at the top left and y
 * increasing down. Use `quad` for a rotated highlight and `rect` for its bounding box. `advance` is
 * the reading direction along the baseline, `1` or `-1`.
 */
public typealias SelectionSegment = uniffi.epdf_plugin_selection.SelectionSegment
/**
 * A boundary glyph on `page`, with its `glyphQuad` and bounding `rect` in page space. `advance` is
 * `1` along the glyph frame's positive x axis or `-1` in the opposite direction.
 */
public typealias SelectionEndpoint = uniffi.epdf_plugin_selection.SelectionEndpoint
/**
 * The page and union box for floating selection UI, in page space. It uses the end page if it has
 * segments, otherwise the last page with segments.
 */
public typealias SelectionAnchor = uniffi.epdf_plugin_selection.SelectionAnchor
/**
 * Which way the selection runs. For a forward selection the moving boundary is `end`. For a
 * backward selection it's `start`.
 */
public typealias SelectionDirection = uniffi.epdf_plugin_selection.SelectionDirection
/** One selected page and its visual line segments, in reading order. */
public typealias SelectionSnapshotPage = uniffi.epdf_plugin_selection.SelectionSnapshotPage
/**
 * The selected pages and their segments, the boundary glyphs, the direction, and the character
 * range. `range` is `null` with nothing selected. A boundary index can exceed its page's character
 * count until its geometry loads.
 */
public typealias SelectionSnapshot = uniffi.epdf_plugin_selection.SelectionSnapshot
/** Changes, commits, and clears from [SelectionCapability.observeEvents]. */
public typealias SelectionEvent = uniffi.epdf_plugin_selection.SelectionEvent
/** The range or its segments changed. [SelectionChangedEvent] gives the current selection. */
public typealias SelectionEventChanged = uniffi.epdf_plugin_selection.SelectionEvent.Changed
/** [SelectionCapability.endGesture] finished with a range selected. */
public typealias SelectionEventCommitted = uniffi.epdf_plugin_selection.SelectionEvent.Committed
/** The selection changed from a range to no range. */
public typealias SelectionEventCleared = uniffi.epdf_plugin_selection.SelectionEvent.Cleared
/** The current `range`, or `null` if the selection is empty, and the pages with segments. */
public typealias SelectionChangedEvent = uniffi.epdf_plugin_selection.SelectionChangedEvent
/**
 * The range in place when [SelectionCapability.endGesture] emits the commit with selection mode
 * off. A flow collector can receive the event after another gesture has started. Use the event's
 * `range` to read the committed selection.
 */
public typealias SelectionCommittedEvent = uniffi.epdf_plugin_selection.SelectionCommittedEvent

/**
 * A document's text selection: select by range, span, word, line or page;
 * read its geometry and its text. Get one with [PdfViewer.selection]; the
 * viewer needs `ViewerConfig(interaction = true, selection = true)`. It keeps
 * the viewer alive. Operations that need the document fail with
 * `instance-closed` after it closes. [observeEvents] completes.
 *
 * Indices are PDFium character indices, the space search hits use, not
 * offsets into a Kotlin `String`.
 * @sample com.embedpdf.samples.selectAndCopy
 */
public class SelectionCapability internal constructor(
    private val handle: SelectionHandle,
    internal val viewer: PdfViewer,
) {
    /** Current settings shared by every document using this plugin registration. */
    public suspend fun settings(): SelectionSettings = viewer.call { handle.settings() }

    /** Merges the supplied fields. Clear flags remove nullable values; omission preserves them. */
    public suspend fun updateSettings(patch: SelectionSettingsPatch) {
        viewer.call { handle.updateSettings(patch) }
    }

    /** Restores the values supplied at registration, preserving registered host resources. */
    public suspend fun resetSettings() {
        viewer.call { handle.resetSettings() }
    }

    /** Whether selection geometry is served (`doc.text.select`). */
    public suspend fun canSelect(): Boolean = viewer.call { handle.canSelect() }

    /** Whether text extraction is served (`doc.text.copy`). */
    public suspend fun canCopy(): Boolean = viewer.call { handle.canCopy() }

    /**
     * Selects a range across pages or a span on one page. An empty range clears the selection.
     *
     * @throws PdfException with [PdfException.Code.PERMISSION_DENIED] without `doc.text.select`,
     *   [PdfException.Code.NOT_FOUND] if either boundary page is absent, or
     *   [PdfException.Code.INSTANCE_CLOSED] after the document closes or the viewer is destroyed.
     */
    public suspend fun select(input: SelectionInput) {
        viewer.call { handle.select(input) }
    }

    /**
     * Selects a search hit's characters.
     *
     * @throws PdfException with [PdfException.Code.PERMISSION_DENIED] without `doc.text.select`,
     *   [PdfException.Code.NOT_FOUND] if the hit's page is absent, or
     *   [PdfException.Code.INSTANCE_CLOSED] after the document closes or the viewer is destroyed.
     */
    public suspend fun select(hit: SearchHit) {
        select(SelectionInputSpan(page = hit.page, start = hit.start.toLong(), count = hit.count.toLong()))
    }

    /**
     * Selects every character in the document.
     *
     * @throws PdfException with [PdfException.Code.PERMISSION_DENIED] without `doc.text.select`, or
     *   [PdfException.Code.INSTANCE_CLOSED] after the document closes or the viewer is destroyed.
     */
    public suspend fun selectAll() {
        viewer.call { handle.selectAll() }
    }

    /**
     * Selects every character on one page.
     *
     * @throws PdfException with [PdfException.Code.PERMISSION_DENIED] without `doc.text.select`,
     *   [PdfException.Code.NOT_FOUND] if the page is absent, or [PdfException.Code.INSTANCE_CLOSED]
     *   after the document closes or the viewer is destroyed.
     */
    public suspend fun selectPage(page: PageRef) {
        viewer.call { handle.selectPage(page) }
    }

    /**
     * Selects the word at [point]. Returns `false` if the page's text geometry hasn't loaded or
     * the point misses selectable text.
     *
     * @param point page-space coordinates in points from the top left, with y increasing down.
     * @throws PdfException with [PdfException.Code.PERMISSION_DENIED] without `doc.text.select`,
     *   [PdfException.Code.NOT_FOUND] if the page is absent, or [PdfException.Code.INSTANCE_CLOSED]
     *   after the document closes or the viewer is destroyed.
     */
    public suspend fun selectWord(point: Point, page: PageRef): Boolean = viewer.call { handle.selectWordAt(page, point) }

    /**
     * Selects the visual line at [point]. Returns `false` if the page's text geometry hasn't
     * loaded or the point misses selectable text.
     *
     * @param point page-space coordinates in points from the top left, with y increasing down.
     * @throws PdfException with [PdfException.Code.PERMISSION_DENIED] without `doc.text.select`,
     *   [PdfException.Code.NOT_FOUND] if the page is absent, or [PdfException.Code.INSTANCE_CLOSED]
     *   after the document closes or the viewer is destroyed.
     */
    public suspend fun selectLine(point: Point, page: PageRef): Boolean = viewer.call { handle.selectLineAt(page, point) }

    /**
     * Moves the focus boundary while keeping the original anchor. The focus is `start` for a
     * backward selection and `end` for a forward selection. An empty selection or a point off
     * text has no effect. If text geometry hasn't loaded, this starts the load. Call again when
     * it's ready.
     *
     * @param point a point in page-space points, measured from the top left with y increasing down.
     * @throws PdfException with [PdfException.Code.PERMISSION_DENIED] without `doc.text.select`,
     *   [PdfException.Code.NOT_FOUND] if the page is absent, or [PdfException.Code.INSTANCE_CLOSED]
     *   after the document closes or the viewer is destroyed.
     */
    public suspend fun extend(point: Point, page: PageRef) {
        viewer.call { handle.extendTo(page, point) }
    }

    /**
     * Drops the current selection without needing selection permission.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun clear() {
        viewer.call { handle.clear() }
    }

    /**
     * Whether a range is selected, even while its geometry is still loading.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun hasSelection(): Boolean = viewer.call { handle.hasSelection() }

    /**
     * Reads the range and everything a selection overlay needs to draw it.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun snapshot(): SelectionSnapshot = viewer.call { handle.snapshot() }

    /**
     * The selected character range, or `null` when nothing is selected.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun range(): SelectionTextRange? = viewer.call { handle.range() }

    /**
     * Pages with at least one selected segment, in document order.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun selectedPages(): List<PageRef> = viewer.call { handle.selectedPages() }

    /**
     * The selected visual lines on a page, in page space. A missing page or a page with no segments
     * returns an empty list.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun segments(page: PageRef): List<SelectionSegment> = viewer.call { handle.segments(page) }

    /**
     * A page-space bounding box for each selected segment on the page. A missing page or a page
     * with no segments returns an empty list.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun rects(page: PageRef): List<Rect> = viewer.call { handle.rects(page) }

    /**
     * Where to attach floating UI, such as a copy menu. Returns `null` if there are no selected
     * segments.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun anchor(): SelectionAnchor? = viewer.call { handle.anchor() }

    /**
     * The selected text, with pages joined by newlines. With copy permission
     * and no selection, returns an empty string. Cancelling the calling coroutine
     * stops the wait and prevents new page reads. Reads already issued continue into
     * the shared cache.
     *
     * @throws PdfException with [PdfException.Code.PERMISSION_DENIED] without `doc.text.copy`,
     *   [PdfException.Code.CONFLICT] if page content changes while the read
     *   is in flight, or [PdfException.Code.INSTANCE_CLOSED] after the document closes or the
     *   viewer is destroyed.
     */
    public suspend fun readText(): String = viewer.callCancellable { token -> handle.readText(token) }

    /**
     * Reads text for [range], with pages joined by newlines, and leaves the
     * selection alone. Cancelling the calling coroutine stops the wait and prevents
     * new page reads. Reads already issued continue into the shared cache.
     *
     * @throws PdfException with [PdfException.Code.PERMISSION_DENIED] without `doc.text.copy`,
     *   [PdfException.Code.NOT_FOUND] if either boundary page is absent,
     *   [PdfException.Code.CONFLICT] if page content changes while the read is in flight, or
     *   [PdfException.Code.INSTANCE_CLOSED] after the document closes or the viewer is destroyed.
     */
    public suspend fun readText(range: SelectionTextRange): String =
        viewer.callCancellable { token -> handle.readTextInRange(range, token) }

    /**
     * Loads a page's text geometry for drawing and hit testing. It returns at once without
     * `doc.text.select` or for an unknown page. A failed read lets the next call retry.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun ensureLoaded(page: PageRef) {
        viewer.call { handle.ensureLoaded(page) }
    }

    /**
     * Whether the page's text geometry is loaded and current.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun isLoaded(page: PageRef): Boolean = viewer.call { handle.isLoaded(page) }

    /**
     * Whether a point hits text, for example to show a text cursor. Returns `false` until the
     * page's geometry is ready.
     *
     * @param point a point in page-space points, measured from the top left with y increasing down.
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun isOverText(point: Point, page: PageRef): Boolean = viewer.call { handle.isOverText(page, point) }

    /**
     * Marks a pointer gesture as selecting. Call [endGesture] to finish it.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun beginGesture() {
        viewer.call { handle.beginGesture() }
    }

    /**
     * Starts a caret selection at [point] in [page]'s coordinates (points from the top-left,
     * y down). Returns `false` without `doc.text.select`, without loaded geometry, or when
     * the point misses the text.
     */
    public suspend fun beginGesture(point: Point, page: PageRef): Boolean = viewer.call { handle.beginGestureAt(page, point) }

    /**
     * Ends selection mode first, then emits [SelectionEventCommitted] if a range is in place.
     * Calling it with an existing selection can emit a commit even if no gesture is open.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun endGesture() {
        viewer.call { handle.endGesture() }
    }

    /** Whether a selecting gesture is in flight. */
    public suspend fun isSelecting(): Boolean = viewer.call { handle.isSelecting() }

    /**
     * Shows or hides the viewer's selection highlight so you can draw your own.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun setHighlightVisible(visible: Boolean) {
        viewer.call { handle.setHighlightVisible(visible) }
    }

    /**
     * Whether the viewer's default selection highlight is enabled.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun isHighlightVisible(): Boolean = viewer.call { handle.isHighlightVisible() }

    /**
     * Selection changes, commits and clears. Completes when the document
     * closes (at once if it already has) or the viewer is destroyed. Each
     * collection is a new subscription.
     */
    public fun observeEvents(): Flow<SelectionEvent> = viewer.registry.stream { channel ->
        handle.subscribe(
            object : SelectionEventListener {
                override fun onEvent(event: SelectionEvent) {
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
 * The selection capability for [document]. Throws `unsupported` when the
 * viewer was built without the selection plugin, whatever the document's
 * state.
 */
public suspend fun PdfViewer.selection(document: DocumentInfo): SelectionCapability =
    SelectionCapability(call { host.selection(document.id) }, this)
