package com.embedpdf.samples

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import com.embedpdf.ContentInclusion
import com.embedpdf.DocumentInfo
import com.embedpdf.PageRef
import com.embedpdf.PdfException
import com.embedpdf.PdfViewer
import com.embedpdf.Point
import com.embedpdf.Rect
import com.embedpdf.SearchCapability
import com.embedpdf.SearchEventCompleted
import com.embedpdf.SearchEventProgressChanged
import com.embedpdf.SearchHit
import com.embedpdf.SearchQuery
import com.embedpdf.SearchResultStatus
import com.embedpdf.SearchRevealAnchor
import com.embedpdf.SearchRevealAxisCenter
import com.embedpdf.SearchRevealAxisFraction
import com.embedpdf.SearchRevealOptions
import com.embedpdf.SearchRevealPatch
import com.embedpdf.SearchScrollBehavior
import com.embedpdf.SearchSettingsPatch
import com.embedpdf.SelectionCapability
import com.embedpdf.SelectionInputRange
import com.embedpdf.SelectionTextPosition
import com.embedpdf.SelectionTextRange
import com.embedpdf.search
import com.embedpdf.selection
import com.embedpdf.stage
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
        println("page ${first?.let { it.pageIndex + 1u }}: ${first?.snippet?.matched}")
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
        println(if (snippet == null) "page ${hit.pageIndex + 1u}" else "${snippet.before}[${snippet.matched}]${snippet.after}")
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

/** The text of a page or a whole document, without touching the user's selection. */
suspend fun readPageText(viewer: PdfViewer, document: DocumentInfo, output: Appendable) {
    // region page-text
    val selection = viewer.selection(document)
    if (!selection.canCopy()) return
    val pages = viewer.pages(document)
    for (page in pages) {
        // The end is excluded, and one past the page's last character means the end of the page.
        val whole = SelectionTextRange(
            start = SelectionTextPosition(page.page, 0),
            end = SelectionTextPosition(page.page, Int.MAX_VALUE.toLong()),
        )
        output.append(selection.readText(whole)).append('\n')
        println("read ${page.index + 1u} of ${pages.size} pages")
    }
    // endregion
}

/** Finds invoice numbers with a regular expression, from the page the user is on. */
suspend fun searchWithARegex(viewer: PdfViewer, document: DocumentInfo, pattern: String, from: PageRef) {
    // region search-regex
    val search = viewer.search(document)
    if (!search.canSearch()) return
    try {
        // Such as """INV-\d{4,}""". Pages before `from` come last.
        val result = search.search(SearchQuery(text = pattern, regex = true, matchCase = true), start = from)
        println("${result.hitCount} matches")
    } catch (e: PdfException) {
        if (e.code != PdfException.Code.INVALID_INPUT) throw e
        println("not a pattern: ${e.detail}")
    }
    // endregion
}

/** The hits of the current search, page by page, and a jump to one of them. */
suspend fun listHitsByPage(viewer: PdfViewer, document: DocumentInfo) {
    // region hits-by-page
    val search = viewer.search(document)
    for (page in search.pagesWithHits()) {
        println("${search.hitCount(page)} hits on page ${viewer.index(page, document) + 1}")
        for (hit in search.hits(page)) println("  ${hit.snippet?.matched ?: "(text not readable)"}")
    }
    // The index counts through `hits()`, every page's hits together.
    val last = search.hits().lastIndex
    if (last >= 0) search.goToHit(last)
    // endregion
}

/** Makes the match under a tap the active one. */
suspend fun tapHit(search: SearchCapability, page: PageRef, point: Point): Boolean {
    // region tap-hit
    val tapped = search.hits(page).firstOrNull { hit ->
        hit.segments.any { (_, rect) ->
            point.x in rect.x..rect.x + rect.width && point.y in rect.y..rect.y + rect.height
        }
    } ?: return false
    // -1 when the search ran again in between and this match is gone.
    val index = search.hits().indexOf(tapped)
    if (index < 0) return false
    search.goToHit(index)
    // endregion
    return true
}

/** Lands matches in the middle of the view, without the animation. */
suspend fun centerRevealedHits(search: SearchCapability) {
    // region reveal-settings
    // For every search in this viewer from now on.
    search.updateSettings(
        SearchSettingsPatch(
            reveal = SearchRevealPatch(
                anchor = SearchRevealAnchor(y = SearchRevealAxisCenter),
                behavior = SearchScrollBehavior.INSTANT,
            ),
        ),
    )
    // Or for one jump: a quarter of the way down.
    search.nextHit(SearchRevealOptions(anchor = SearchRevealAnchor(y = SearchRevealAxisFraction(0.25))))
    // endregion
}

/** Where to put a menu and two handles for the selection, in the stage's coordinates. */
suspend fun placeSelectionControls(viewer: PdfViewer, document: DocumentInfo) {
    // region selection-anchor
    val selection = viewer.selection(document)
    val stage = viewer.stage(document)
    // The page where the selection ends, and the box around its text there.
    val anchor = selection.anchor() ?: return
    val menuAt = stage.pageRectToViewport(anchor.page, anchor.bounds)
    // The two ends are in page space as well. A page that isn't laid out gives null.
    val ends = selection.snapshot()
    val startAt = ends.start?.let { stage.pageRectToViewport(it.page, it.rect) }
    val endAt = ends.end?.let { stage.pageRectToViewport(it.page, it.rect) }
    println("menu at $menuAt, handles at $startAt and $endAt")
    // endregion
}

/** Selects from the middle of one page into another. */
suspend fun selectAcrossPages(viewer: PdfViewer, document: DocumentInfo, firstPage: PageRef, lastPage: PageRef) {
    // region select-pages
    val range = SelectionTextRange(
        start = SelectionTextPosition(firstPage, 120),
        end = SelectionTextPosition(lastPage, 35), // character 34 is the last one selected
    )
    viewer.selection(document).select(SelectionInputRange(range))
    // endregion
}

// region drag-handle
/** Moves one end of the selection along [moves], points on their pages. The other end stays. */
suspend fun dragHandle(selection: SelectionCapability, isStart: Boolean, moves: Flow<Pair<PageRef, Point>>) {
    val old = selection.range() ?: return
    // Until its page is loaded, an end's index can lie past the text.
    selection.ensureLoaded(if (isStart) old.end.page else old.start.page)
    val (start, end) = selection.range() ?: return
    // The one character at the end that stays. Every move extends from it.
    val fixed = if (isStart) SelectionTextRange(end.copy(index = end.index - 1), end) else SelectionTextRange(start, start.copy(index = start.index + 1))
    var began = false
    try {
        moves.collect { (page, point) ->
            selection.ensureLoaded(page) // at once for a page that's loaded
            if (began) {
                selection.extend(point, page)
            } else if (selection.isOverText(point, page)) {
                // Only now, because this drops the old selection.
                withContext(NonCancellable) {
                    began = true
                    selection.beginGesture()
                    selection.select(SelectionInputRange(fixed))
                    selection.extend(point, page)
                }
            }
        }
    } finally {
        if (began) withContext(NonCancellable) { selection.endGesture() }
    }
}
// endregion

/** The text of one search hit. The selection stays as it is. */
suspend fun hitText(viewer: PdfViewer, document: DocumentInfo, hit: SearchHit): String {
    // region hit-text
    val range = SelectionTextRange(
        start = SelectionTextPosition(hit.page, hit.start.toLong()),
        end = SelectionTextPosition(hit.page, (hit.start + hit.count).toLong()),
    )
    val text = viewer.selection(document).readText(range)
    // endregion
    return text
}

// region tap-word
/** Selects the word at a point and gives the boxes to draw, in page space. Empty where there's no text. */
suspend fun selectWordAt(selection: SelectionCapability, page: PageRef, point: Point): List<Rect> {
    selection.ensureLoaded(page)
    return if (selection.selectWord(point, page)) selection.rects(page) else emptyList()
}
// endregion
