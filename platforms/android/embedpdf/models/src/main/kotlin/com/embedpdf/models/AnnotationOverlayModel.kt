package com.embedpdf.models

import com.embedpdf.AnnotationDraftsCapability
import com.embedpdf.AnnotationOverlayItem
import com.embedpdf.AnnotationViewEnv
import com.embedpdf.PageRef
import com.embedpdf.PdfException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlin.coroutines.cancellation.CancellationException
import kotlin.time.Duration
import kotlin.time.Duration.Companion.seconds

/**
 * An observable model of what a native overlay draws over each page's bitmap
 * while annotations are being made: a stroke being drawn, a markup or
 * placement preview.
 *
 * [items] holds the draft and ghost items of each page [load] read, until
 * [unload]. While [start]'s observation runs, every change the annotation
 * plugin signals reads each loaded page again.
 *
 * A drawing that becomes an annotation leaves the page's items at once, but
 * the page's image shows the annotation only once a newer render of the page
 * lands. So the model holds the drawing: when a commit empties a page,
 * [items] keeps the page's last items until the revision the page's image
 * shows moves from the one it showed when the commit arrived. The view tells
 * the model the image changed with [pageRendered], which drops a hold whose
 * revision has moved. A cancelled drawing commits nothing and goes at once.
 * [unload] drops a held drawing.
 *
 * A hold also ends 2 seconds after it began, whatever the revision. A commit
 * that adds no annotation leaves the revision where it is: a write the store
 * refuses, or a cancel the plugin reports as a commit because another record
 * landed on the page during the drawing. Without the cap such a drawing would
 * stay until the page unloads. The cost: a committed stroke blinks out if its
 * page's render takes longer than 2 seconds to land.
 *
 * A failed or cancelled read leaves the page as it was.
 *
 * The state lives on the main thread: [load] switches to
 * `Dispatchers.Main.immediate` itself. Call [items], [unload],
 * [pageRendered] and [start] on the main thread.
 */
public class AnnotationOverlayModel(
    /** The capability to read, from `AnnotationCapability.drafts`. */
    private val drafts: AnnotationDraftsCapability,
    /** Where [start] observes. */
    private val scope: CoroutineScope,
    /**
     * The render revision the page's image shows, which moves only when a
     * newer render of the page lands on screen. A revision that moves when
     * the page is invalidated, such as `StageReaderModel.renderRevision`,
     * ends the hold while the image still shows the old render, so the
     * drawing blinks out for a frame or more. Read on the main thread.
     */
    private val revision: (PageRef) -> Long,
) {
    /** A committed drawing, and the render revision its page had when the commit arrived. */
    private class Hold(val items: List<AnnotationOverlayItem>, val revision: Long)

    private val itemsByPage = HashMap<PageRef, List<AnnotationOverlayItem>>()
    private val holds = HashMap<PageRef, Hold>()

    /** The job ending each page's hold at [HOLD_CAP]. */
    private val holdCaps = HashMap<PageRef, Job>()
    private val itemFlows = HashMap<PageRef, MutableStateFlow<List<AnnotationOverlayItem>>>()

    /** [items]' read-only view of each page's flow, made once so a view collects the same flow each time. */
    private val readOnlyItemFlows = HashMap<PageRef, StateFlow<List<AnnotationOverlayItem>>>()

    /** The view each loaded page was last loaded for, in load order. */
    private val views = LinkedHashMap<PageRef, AnnotationViewEnv>()

    /**
     * Loaded pages a commit arrived for that no read has emptied yet, with the
     * revision each had then. A read reads the engine's state when it runs,
     * so the read that empties the page may land before or after its commit
     * arrives.
     */
    private val commits = HashMap<PageRef, Long>()

    /**
     * Each loaded page's items before a read emptied it with no commit
     * arrived, until the next read that finds items. A commit that arrives
     * after that read holds them.
     */
    private val emptied = HashMap<PageRef, List<AnnotationOverlayItem>>()

    /** Set by each change, cleared when a pass over the loaded pages starts. */
    private var changed = false

    /** The observation [start] runs, until a later [start] takes over. */
    private var observation: Job? = null

    /**
     * The number of each loaded page's latest applied read, or the last
     * number given out when the page was loaded. A read applies only when its
     * number is higher, so an older read never overwrites a newer one, and a
     * read started before an unload never brings the page back.
     */
    private val pageReads = HashMap<PageRef, Long>()

    /**
     * Numbers every page read; never reset, so a page loaded again after an
     * unload never takes the number of a read still in flight.
     */
    private var reads = 0L

    /** Waits out a hold's cap. Tests replace it to end a hold when they choose. */
    internal var holdSleep: suspend (Duration) -> Unit = { delay(it) }

    /**
     * What to draw over [page], in drawing order: a held drawing first while
     * the page's render revision is the one its commit arrived at and the
     * hold is younger than its 2-second cap, then the page's current items.
     * Empty until [load] has read the page. Each call for a page returns the
     * same flow.
     */
    public fun items(page: PageRef): StateFlow<List<AnnotationOverlayItem>> =
        readOnlyItemFlows.getOrPut(page) { itemFlow(page).asStateFlow() }

    /**
     * Reads [page]'s items laid out for [view], and keeps the page among those
     * each change reads again. Loading a loaded page again reads it for the
     * new [view].
     */
    public suspend fun load(page: PageRef, view: AnnotationViewEnv): Unit = onMain {
        if (page !in views) pageReads[page] = reads
        views[page] = view
        read(page, view)
    }

    /** Drops [page]'s items, and any drawing held on it. */
    public fun unload(page: PageRef) {
        views.remove(page)
        pageReads.remove(page)
        commits.remove(page)
        emptied.remove(page)
        itemsByPage.remove(page)
        dropHold(page)
        publish(page)
    }

    /**
     * The image of [page] shows a new render. A drawing held on it goes once
     * the page's revision has moved from the one its commit arrived at.
     */
    public fun pageRendered(page: PageRef) {
        if (holds[page] != null && validHold(page) == null) {
            dropHold(page)
            publish(page)
        }
    }

    /**
     * Follows `AnnotationDraftsCapability.observeOverlayChanges` in [scope]
     * until the returned job or the scope is cancelled, or the document
     * closes, reading every loaded page again after each change. Changes that
     * arrive during a pass over the pages are read together by the next pass.
     * A second call takes over from the first.
     */
    public fun start(): Job {
        observation?.cancel()
        val job = scope.launch {
            onMain {
                coroutineScope {
                    // The pass reading the loaded pages again, while one runs.
                    var pass: Job? = null
                    try {
                        drafts.observeOverlayChanges().collect { committed ->
                            for (page in committed) if (page in views) commitArrived(page)
                            changed = true
                            if (pass?.isActive != true) pass = launch { refresh() }
                        }
                    } catch (e: PdfException) {
                        // The document had already closed: nothing more to follow.
                    }
                    pass?.cancelAndJoin()
                }
            }
        }
        observation = job
        return job
    }

    /** Whether [page] shows a held drawing now. */
    internal fun isHolding(page: PageRef): Boolean = validHold(page) != null

    private fun validHold(page: PageRef): Hold? = holds[page]?.takeIf { it.revision == revision(page) }

    /**
     * Holds [items] on [page] at [revision], after any drawing still held
     * there, for at most [HOLD_CAP] from now.
     */
    private fun hold(items: List<AnnotationOverlayItem>, page: PageRef, revision: Long) {
        holds[page] = Hold(validHold(page)?.items.orEmpty() + items, revision)
        holdCaps.remove(page)?.cancel()
        val sleep = holdSleep
        holdCaps[page] = scope.launch(Dispatchers.Main.immediate) {
            sleep(HOLD_CAP)
            // A hold taken or dropped since cancelled this job; it may have
            // been resuming already.
            if (holdCaps[page] === coroutineContext[Job]) {
                dropHold(page)
                publish(page)
            }
        }
    }

    private fun dropHold(page: PageRef) {
        holdCaps.remove(page)?.cancel()
        holds.remove(page)
    }

    /**
     * Taken when the commit arrives, before the read that follows it: the
     * commit's re-render can't have moved the revision yet.
     */
    private fun commitArrived(page: PageRef) {
        val now = revision(page)
        val items = emptied.remove(page)
        if (items != null && itemsByPage[page].isNullOrEmpty()) {
            hold(items, page, now)
            publish(page)
        } else if (page !in commits) {
            commits[page] = now
        }
    }

    private suspend fun refresh() {
        while (changed && currentCoroutineContext().isActive) {
            changed = false
            // Performance: a pass reads the loaded pages one after another,
            // and every change reads every loaded page, whichever page moved.
            // It bites during a fast drag with many pages loaded, when the
            // overlay trails the finger. Reading the pages concurrently, or
            // only the pages whose items moved once the plugin names them,
            // cuts a pass to one read.
            for (page in views.keys.toList()) {
                // A page unloaded during an earlier read is read no more.
                val view = views[page] ?: continue
                read(page, view)
            }
        }
    }

    /**
     * Reads [page] and applies the read unless a newer one applied first or
     * the page was unloaded. A read that a newer one overtakes still applies,
     * so [load] returns with the page read.
     */
    private suspend fun read(page: PageRef, view: AnnotationViewEnv) {
        reads++
        val read = reads
        val items = try {
            drafts.overlayItems(page, view)
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            // A failed read keeps what the page showed; a cancelled one
            // belongs to a view that went away.
            return
        }
        val last = pageReads[page] ?: return
        if (read <= last || !currentCoroutineContext().isActive) return
        pageReads[page] = read
        val previous = itemsByPage[page].orEmpty()
        val at = commits[page]
        // The page rendered again since the commit: nothing is left to hold.
        if (at != null && at != revision(page)) commits.remove(page)
        if (items.isNotEmpty()) {
            emptied.remove(page)
        } else if (previous.isNotEmpty()) {
            val committedAt = commits.remove(page)
            if (committedAt != null) hold(previous, page, committedAt) else emptied[page] = previous
        }
        if (holds[page] != null && validHold(page) == null) dropHold(page)
        itemsByPage[page] = items
        publish(page)
    }

    /** Puts [page]'s held and current items in its flow. */
    private fun publish(page: PageRef) {
        val current = itemsByPage[page].orEmpty()
        val held = validHold(page)?.items.orEmpty()
        itemFlow(page).value = held + current
    }

    private fun itemFlow(page: PageRef): MutableStateFlow<List<AnnotationOverlayItem>> =
        itemFlows.getOrPut(page) { MutableStateFlow(emptyList()) }

    internal companion object {
        /** How long a hold lasts at most when the page's revision never moves. */
        val HOLD_CAP: Duration = 2.seconds
    }
}
