package com.embedpdf.samples

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import com.embedpdf.ContentInclusion
import com.embedpdf.DocumentInfo
import com.embedpdf.PageRef
import com.embedpdf.PdfViewer
import com.embedpdf.Point
import com.embedpdf.SearchEventCompleted
import com.embedpdf.SearchEventProgressChanged
import com.embedpdf.SearchQuery
import com.embedpdf.SearchResultStatus
import com.embedpdf.SelectionEventCommitted
import com.embedpdf.search
import com.embedpdf.selection
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Job
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

// Text: search sessions, a one-off scan, and selecting and copying text.

/** Searches a document and steps through the hits. */
suspend fun searchAndStep(viewer: PdfViewer, document: DocumentInfo) {
    // region search
    val search = viewer.search(document)
    // Returns when the scan ends. A new search replaces the one before it.
    val result = search.search(SearchQuery(text = "total", wholeWord = true))
    if (result.status == SearchResultStatus.COMPLETE && result.hitCount > 0u) {
        // The first hit found is already the active one. Reveal it to scroll the stage to it.
        val first = search.activeHit()
        println("page ${first?.pageIndex}: ${first?.snippet?.matched}")
        search.revealActiveHit()
        // Each step moves the active hit, wrapping at either end, and reveals it.
        search.nextHit()
        search.previousHit()
    }
    // Ends the session and drops its hits.
    search.clear()
    // endregion
}

/** Every hit in page order, with no session. */
suspend fun findEveryHit(viewer: PdfViewer, document: DocumentInfo) {
    // region find-all
    // findAll touches no session state, so it doesn't disturb a search the user is running.
    val hits = viewer.search(document).findAll(
        SearchQuery(text = "Quarterly report", matchCase = true),
        // Snippets need `doc.text.copy`. WHEN_PERMITTED (the default) leaves them out without it.
        snippets = ContentInclusion.WHEN_PERMITTED,
    )
    for (hit in hits) {
        val snippet = hit.snippet
        println(if (snippet == null) "page ${hit.pageIndex}" else "${snippet.before}[${snippet.matched}]${snippet.after}")
    }
    // endregion
}

/** Follows a search's progress, from before it starts. */
suspend fun CoroutineScope.followSearchProgress(viewer: PdfViewer, document: DocumentInfo): Job {
    // region search-events
    val search = viewer.search(document)
    // Subscribe before the search so its first events reach you.
    val events = launch(start = CoroutineStart.UNDISPATCHED) {
        search.observeEvents().collect { event ->
            when (event) {
                is SearchEventProgressChanged ->
                    println("searched ${event.event.pagesSearched} of ${event.event.pageCount} pages")
                is SearchEventCompleted -> println("done: ${event.event.hitCount} hits")
                else -> Unit
            }
        }
    }
    search.search(SearchQuery(text = "total"))
    // endregion
    return events
}

/** Selects the first hit of a search and copies its text to the clipboard. */
suspend fun selectAndCopy(context: Context, viewer: PdfViewer, document: DocumentInfo) {
    // region selection
    val hit = viewer.search(document).findAll(SearchQuery(text = "total")).firstOrNull() ?: return
    val selection = viewer.selection(document)
    // A page's text geometry loads on demand; load it before you read the selection's rects.
    selection.ensureLoaded(hit.page)
    selection.select(hit)
    val rects = selection.rects(hit.page) // page space, to draw the selection yourself

    // Reading the text needs `doc.text.copy`.
    if (selection.canCopy()) {
        val text = selection.readText()
        val clipboard = context.getSystemService(ClipboardManager::class.java)
        clipboard.setPrimaryClip(ClipData.newPlainText("PDF text", text))
    }
    // endregion
    println("${rects.size} rects")
}

/** Selects text from a drag, given as points in page space. */
suspend fun selectByDragging(
    viewer: PdfViewer,
    document: DocumentInfo,
    page: PageRef,
    start: Point,
    moves: Flow<Point>,
) {
    // region selection-gesture
    val selection = viewer.selection(document)
    selection.ensureLoaded(page)
    var began = false
    try {
        // Not cancellable, so a gesture that opened is always known and ended.
        withContext(NonCancellable) { began = selection.beginGesture(start, page) }
        // false when there's no text at the point.
        if (began) moves.collect { point -> selection.extend(point, page) }
    } finally {
        if (began) withContext(NonCancellable) { selection.endGesture() }
    }
    // endregion
}
