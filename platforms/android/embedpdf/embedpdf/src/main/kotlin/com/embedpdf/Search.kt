package com.embedpdf

import kotlinx.coroutines.flow.Flow
import uniffi.epdf_plugin_search.SearchEventListener
import uniffi.epdf_plugin_search.SearchHandle

/**
 * Shared settings for every document in this plugin registration. `reveal` controls where a match
 * lands and `highlight` controls how it's drawn.
 */
public typealias SearchSettings = uniffi.epdf_plugin_search.SearchSettings
/**
 * A partial change for [SearchCapability.updateSettings]. A `null` group or field keeps its value
 * unless a clear flag resets it.
 */
public typealias SearchSettingsPatch = uniffi.epdf_plugin_search.SearchSettingsPatch
/**
 * Style for the highlights. `color` and `activeColor` are CSS colors and default to `#ffd500` and
 * `#ff9632`. The default `blendMode` is multiply.
 */
public typealias SearchHighlightSettings = uniffi.epdf_plugin_search.SearchHighlightSettings
/** A partial change to [SearchHighlightSettings]. A `null` field keeps its value. */
public typealias SearchHighlightPatch = uniffi.epdf_plugin_search.SearchHighlightPatch
/**
 * Where a hit lands when you navigate to it. The default is a smooth scroll to 35% from the top of
 * the viewport, keeping the zoom.
 */
public typealias SearchRevealSettings = uniffi.epdf_plugin_search.SearchRevealSettings
/**
 * A partial change to [SearchRevealSettings]. `clearAnchor` clears the anchor even if you supply
 * one. Otherwise a `null` field keeps its value.
 */
public typealias SearchRevealPatch = uniffi.epdf_plugin_search.SearchRevealPatch
/** A CSS `mix-blend-mode` value for drawing search highlights over the page. */
public typealias SearchBlendMode = uniffi.epdf_plugin_search.SearchBlendMode

/**
 * Literal `text` or a portable regular expression when `regex` is `true`. A `null` flag uses the
 * engine default. A regular expression can't set `matchDiacritics` or `ignoreWhitespace` to `true`.
 */
public typealias SearchQuery = uniffi.epdf_plugin_search.SearchQuery
/**
 * A match on `page`, at its zero-based `pageIndex` when found.
 *
 * `start` and `count` use PDFium character indices, the space [SelectionCapability] uses.
 * `segments` carry the match's visual lines in page space and `bounds` is their union, or `null` if
 * there are none. `snippet` is `null` if the search omits snippets or the session can't copy text.
 */
public typealias SearchHit = uniffi.epdf_plugin_search.SearchHit
/**
 * One visual line of a match, in page-space points with the origin at the top left and y increasing
 * down. `quad` gives its corners in the line's frame, `rect` is its bounding box, and `advance` is
 * the reading direction along the baseline, `1` or `-1`.
 */
public typealias TextSegment = uniffi.epdf_plugin_search.TextSegment
/**
 * The text around a match, with `matched` between `before` and `after` and whitespace flattened to
 * spaces.
 */
public typealias SearchSnippet = uniffi.epdf_plugin_search.SearchSnippet
/**
 * The session's scan state. It starts idle, then searches and completes, is cancelled, or fails.
 * Cancelling keeps the hits found so far. See [SearchCapability.error] for a failure.
 */
public typealias SearchStatus = uniffi.epdf_plugin_search.SearchStatus
/** The number of pages searched (`pagesSearched`) and the total number of pages (`pageCount`). */
public typealias SearchProgress = uniffi.epdf_plugin_search.SearchProgress
/** How [SearchCapability.search] ended and how many hits it found. */
public typealias SearchResult = uniffi.epdf_plugin_search.SearchResult
/**
 * The outcome of a scan. A scan can complete, be cancelled, or be superseded by a newer search.
 * Clearing a running scan returns the cancelled outcome.
 */
public typealias SearchResultStatus = uniffi.epdf_plugin_search.SearchResultStatus
/**
 * Overrides for one reveal when a stage is installed. A `null` `anchor` or `behavior` uses the
 * corresponding setting. A supplied anchor replaces both axes.
 */
public typealias SearchRevealOptions = uniffi.epdf_plugin_search.SearchRevealOptions
/**
 * Where a hit lands across (`x`) and down (`y`) the viewport. During a positioned reveal, a `null`
 * axis moves only as far as needed to bring the hit into view.
 */
public typealias SearchRevealAnchor = uniffi.epdf_plugin_search.SearchRevealAnchor
/**
 * Requested alignment on one viewport axis. Keep leaves that axis in place. The stage can clamp
 * the requested camera position.
 */
public typealias SearchRevealAxis = uniffi.epdf_plugin_search.SearchRevealAxis
/** Keeps the viewport's current position along this axis. */
public typealias SearchRevealAxisKeep = uniffi.epdf_plugin_search.SearchRevealAxis.Keep
/** Requests alignment of the hit's left or top edge to the viewport's corresponding inset edge. */
public typealias SearchRevealAxisStart = uniffi.epdf_plugin_search.SearchRevealAxis.Start
/** Requests alignment of the hit's center to the center of this viewport axis. */
public typealias SearchRevealAxisCenter = uniffi.epdf_plugin_search.SearchRevealAxis.Center
/**
 * Requests alignment of the hit's right or bottom edge to the viewport's corresponding inset edge.
 */
public typealias SearchRevealAxisEnd = uniffi.epdf_plugin_search.SearchRevealAxis.End
/**
 * Requests alignment of the hit's center at a fraction of the viewport. The stage clamps the
 * fraction to `0` through `1`, from the start to the end of the axis.
 */
public typealias SearchRevealAxisFraction = uniffi.epdf_plugin_search.SearchRevealAxis.Fraction
/** Whether to animate the scroll to a hit or jump to it immediately. */
public typealias SearchScrollBehavior = uniffi.epdf_plugin_search.SearchScrollBehavior
/**
 * Search configuration for [ViewerConfig]. Supply `reveal` to override the default smooth arrival
 * 35% from the top of the viewport.
 */
public typealias SearchConfig = uniffi.epdf_plugin_search.SearchConfig
/** Scan, active-hit, and session events from [SearchCapability.observeEvents]. */
public typealias SearchEvent = uniffi.epdf_plugin_search.SearchEvent
/** A new scan has started for the query in [SearchStartedEvent]. */
public typealias SearchEventStarted = uniffi.epdf_plugin_search.SearchEvent.Started
/**
 * The reported progress changed. [SearchProgressChangedEvent] carries the latest counts, which
 * can reset when a search starts or the session clears.
 */
public typealias SearchEventProgressChanged = uniffi.epdf_plugin_search.SearchEvent.ProgressChanged
/** The scan finished normally. [SearchCompletedEvent] carries the final hit count. */
public typealias SearchEventCompleted = uniffi.epdf_plugin_search.SearchEvent.Completed
/** The scan stopped before reaching the end. [SearchCancelledEvent] carries the reason. */
public typealias SearchEventCancelled = uniffi.epdf_plugin_search.SearchEvent.Cancelled
/** The scan ended with the error in [SearchFailedEvent]. */
public typealias SearchEventFailed = uniffi.epdf_plugin_search.SearchEvent.Failed
/** The active hit moved or was cleared. [SearchActiveHitChangedEvent] identifies the new state. */
public typealias SearchEventActiveHitChanged = uniffi.epdf_plugin_search.SearchEvent.ActiveHitChanged
/** The search session was dropped, leaving no query or hits. */
public typealias SearchEventCleared = uniffi.epdf_plugin_search.SearchEvent.Cleared
/** The `query` a scan begins with. */
public typealias SearchStartedEvent = uniffi.epdf_plugin_search.SearchStartedEvent
/** The latest scan progress and the number of hits found so far. */
public typealias SearchProgressChangedEvent = uniffi.epdf_plugin_search.SearchProgressChangedEvent
/** The total `hitCount` after the scan finishes. */
public typealias SearchCompletedEvent = uniffi.epdf_plugin_search.SearchCompletedEvent
/** The [SearchCancelReason] a scan stopped before completion. */
public typealias SearchCancelledEvent = uniffi.epdf_plugin_search.SearchCancelledEvent
/**
 * Why a scan stopped. A newer search can supersede it, clearing can drop it, or cancellation can
 * stop it while keeping the hits found so far.
 */
public typealias SearchCancelReason = uniffi.epdf_plugin_search.SearchCancelReason
/** The plugin error that ended the scan, also available through [SearchCapability.error]. */
public typealias SearchFailedEvent = uniffi.epdf_plugin_search.SearchFailedEvent
/**
 * The active hit and its zero-based index in the session. Both are `null` when there's no active
 * hit.
 */
public typealias SearchActiveHitChangedEvent = uniffi.epdf_plugin_search.SearchActiveHitChangedEvent

/**
 * A document's text search: one session ([search], navigated with [nextHit],
 * [previousHit] and [goToHit]) and a session-free [findAll]. Get one with
 * [PdfViewer.search]; the viewer needs `ViewerConfig(search = SearchConfig())`.
 * It keeps the viewer alive. Operations that need the open document fail with
 * `instance-closed` after it closes. [observeEvents] completes, and a scan
 * already in progress can return a cancelled result.
 * @sample com.embedpdf.samples.searchAndStep
 */
public class SearchCapability internal constructor(
    private val handle: SearchHandle,
    /**
     * The viewer this capability belongs to. A model that follows the
     * capability reads the viewer's state revisions through it.
     */
    public val viewer: PdfViewer,
) {
    /** Current settings shared by every document using this plugin registration. */
    public suspend fun settings(): SearchSettings = viewer.call { handle.settings() }

    /** Merges the supplied fields. Clear flags remove nullable values; omission preserves them. */
    public suspend fun updateSettings(patch: SearchSettingsPatch) {
        viewer.call { handle.updateSettings(patch) }
    }

    /** Restores the values supplied at registration, preserving registered host resources. */
    public suspend fun resetSettings() {
        viewer.call { handle.resetSettings() }
    }

    /**
     * Whether a search would be served now: `doc.text.search`, and with
     * `snippets = true` also `doc.text.copy`. Leaving [snippets] out is
     * `false`, as in the engine (`SearchCapability::can_search` in
     * `crates/plugins/search/src/controller.rs` needs `doc.text.copy` only for
     * `Some(true)`).
     */
    public suspend fun canSearch(snippets: Boolean = false): Boolean = viewer.call { handle.canSearch(snippets) }

    /**
     * Starts a new search, superseding a running one. Returns when the scan
     * completes, is superseded or is cancelled (cancelling the calling
     * coroutine cancels the scan and keeps the hits found so far). An empty
     * `query.text` clears the session. [start] is the page the scan starts on; `null`
     * is the stage's current page when a stage is installed.
     *
     * A search that started replaces the session even when the caller is cancelled, and the caller
     * then sees its cancellation rather than the result (see the
     * [Cancellation guide](https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/guides/concepts.html#cancellation)).
     * @throws PdfException with [PdfException.Code.PERMISSION_DENIED] without `doc.text.search` for
     *   a nonempty query, [PdfException.Code.NOT_FOUND] if the supplied start page is absent,
     *   [PdfException.Code.INVALID_INPUT] if the engine refuses the query options or pattern, or
     *   [PdfException.Code.INSTANCE_CLOSED] after the document closes or the viewer is destroyed.
     *   With no explicit start page, resolving the stage for a nonempty query can also fail.
     * @throws kotlin.coroutines.cancellation.CancellationException if the calling coroutine is
     *   cancelled.
     * @sample com.embedpdf.samples.searchWithATimeout
     */
    public suspend fun search(query: SearchQuery, start: PageRef? = null): SearchResult = measured("search") {
        viewer.callCancellable { token -> handle.search(query, start, token) }
    }

    /**
     * Re-runs the current query from scratch.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed. If a query restarts, it can fail as [search] does, including
     *   permission or query errors and a failure resolving the stage for the start page.
     * @throws kotlin.coroutines.cancellation.CancellationException if the calling coroutine is
     *   cancelled.
     */
    public suspend fun refresh() {
        viewer.callCancellable { token -> handle.refresh(token) }
    }

    /** Stops the scan and keeps the hits found so far. */
    public suspend fun cancel() {
        viewer.call { handle.cancel() }
    }

    /** Stops the scan and drops the session. */
    public suspend fun clear() {
        viewer.call { handle.clear() }
    }

    /**
     * Makes the next hit active, wrapping around, and reveals it when a stage is installed.
     *
     * The active hit changes before the reveal. It can stay active if resolving the stage fails.
     *
     * @param reveal where the hit lands for this call. `null` uses the reveal settings.
     * @return the active hit, or `null` if there are no hits.
     * @throws PdfException with [PdfException.Code.INVALID_STATE] if the hit's page index doesn't
     *   fit in `UInt`, or [PdfException.Code.INSTANCE_CLOSED] after the document closes or the
     *   viewer is destroyed.
     *   The call can also report an error from resolving the stage.
     */
    public suspend fun nextHit(reveal: SearchRevealOptions? = null): SearchHit? = viewer.call { handle.nextHit(reveal) }

    /**
     * Makes the previous hit active, wrapping around, and reveals it when a stage is installed.
     *
     * The active hit changes before the reveal. It can stay active if resolving the stage fails.
     *
     * @param reveal where the hit lands for this call. `null` uses the reveal settings.
     * @return the active hit, or `null` if there are no hits.
     * @throws PdfException with [PdfException.Code.INVALID_STATE] if the hit's page index doesn't
     *   fit in `UInt`, or [PdfException.Code.INSTANCE_CLOSED] after the document closes or the
     *   viewer is destroyed.
     *   The call can also report an error from resolving the stage.
     */
    public suspend fun previousHit(reveal: SearchRevealOptions? = null): SearchHit? =
        viewer.call { handle.previousHit(reveal) }

    /**
     * Wraps modulo the hit count. An index below zero throws `invalid-input`.
     *
     * The active hit changes before the reveal. It can stay active if resolving the stage fails.
     *
     * @throws PdfException with [PdfException.Code.INVALID_INPUT] for a negative index,
     *   [PdfException.Code.INVALID_STATE] if the hit's page index doesn't fit in `UInt`, or
     *   [PdfException.Code.INSTANCE_CLOSED] after the document closes or the viewer is destroyed.
     *   The call can also report an error from resolving the stage.
     */
    public suspend fun goToHit(index: Int, reveal: SearchRevealOptions? = null): SearchHit? {
        val wire = index.toWireUInt("hit index")
        return viewer.call { handle.goToHit(wire, reveal) }
    }

    /**
     * Brings the active hit into view without changing it. With no hit or no stage, there's nothing
     * to do.
     *
     * @param reveal where the hit lands for this call. `null` uses the reveal settings.
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     *   The call can also report an error from resolving the stage.
     */
    public suspend fun revealActiveHit(reveal: SearchRevealOptions? = null) {
        viewer.call { handle.revealActiveHit(reveal) }
    }

    /**
     * The current query, or `null` when there's no session.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun query(): SearchQuery? = viewer.call { handle.query() }

    /**
     * The scan's state, including idle before a search and error after a failed scan.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun status(): SearchStatus = viewer.call { handle.status() }

    /** Hits found so far, or those on one page. */
    public suspend fun hits(page: PageRef? = null): List<SearchHit> = measured("hits") {
        viewer.call { handle.hits(page) }
    }

    /**
     * How many matches the session has found so far.
     *
     * @param page a page to count on. `null` counts all hits. A page outside the document has zero
     *   hits.
     * @throws PdfException with [PdfException.Code.INVALID_STATE] if the count exceeds
     *   `Int.MAX_VALUE`, or [PdfException.Code.INSTANCE_CLOSED] after the document closes or the
     *   viewer is destroyed.
     */
    public suspend fun hitCount(page: PageRef? = null): Int = viewer.call { handle.hitCount(page) }.toIntResult("hit count")

    /**
     * Pages with at least one hit, in the document's current page order.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun pagesWithHits(): List<PageRef> = viewer.call { handle.pagesWithHits() }

    /**
     * `null` when no hit is active.
     *
     * @throws PdfException with [PdfException.Code.INVALID_STATE] if the index exceeds
     *   `Int.MAX_VALUE`, or [PdfException.Code.INSTANCE_CLOSED] after the document closes or the
     *   viewer is destroyed.
     */
    public suspend fun activeHitIndex(): Int? = viewer.call { handle.activeHitIndex() }?.toIntResult("active hit index")

    /**
     * The selected match, or `null` when there's no active hit.
     *
     * @throws PdfException with [PdfException.Code.INVALID_STATE] if the hit's page index doesn't
     *   fit in `UInt`, or [PdfException.Code.INSTANCE_CLOSED] after the document closes or the
     *   viewer is destroyed.
     */
    public suspend fun activeHit(): SearchHit? = viewer.call { handle.activeHit() }

    /**
     * Pages the scan has checked and the total it can check.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun progress(): SearchProgress = viewer.call { handle.progress() }

    /** The failure that ended the last search, if it failed. */
    public suspend fun error(): PluginErrorInfo? = viewer.call { handle.error() }

    /**
     * Every hit, in page order, touching no session state. With
     * [ContentInclusion.WHEN_PERMITTED] the hits carry snippets when the
     * session may copy text (`doc.text.copy`), and none when it may not or the
     * engine still denies them; [ContentInclusion.ALWAYS] throws
     * `permission-denied` without `doc.text.copy`. Cancelling the calling
     * coroutine cancels the scan.
     * @throws PdfException with [PdfException.Code.PERMISSION_DENIED] without `doc.text.search` or
     *   the `doc.text.copy` access required by [ContentInclusion.ALWAYS],
     *   [PdfException.Code.INVALID_INPUT] if the engine refuses the query options or pattern, or
     *   [PdfException.Code.INSTANCE_CLOSED] after the document closes or the viewer is destroyed.
     * @throws kotlin.coroutines.cancellation.CancellationException if the calling coroutine is
     *   cancelled.
     * @sample com.embedpdf.samples.findEveryHit
     */
    public suspend fun findAll(
        query: SearchQuery,
        snippets: ContentInclusion = ContentInclusion.WHEN_PERMITTED,
    ): List<SearchHit> = viewer.callCancellable { token -> handle.findAll(query, snippets.engineValue, token) }

    /**
     * Session events. Completes when the document closes (at once if it
     * already has) or the viewer is destroyed. Each collection is a new
     * subscription.
     * @sample com.embedpdf.samples.followSearchProgress
     */
    public fun observeEvents(): Flow<SearchEvent> = viewer.registry.stream { channel ->
        handle.subscribe(
            object : SearchEventListener {
                override fun onEvent(event: SearchEvent) {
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
 * The search capability for [document]. Throws `unsupported` when the viewer
 * was built without the search plugin, whatever the document's state.
 * @sample com.embedpdf.samples.searchIfInstalled
 */
public suspend fun PdfViewer.search(document: DocumentInfo): SearchCapability =
    SearchCapability(call { host.search(document.id) }, this)
