# Search and select text

Enable `search` to scan a PDF. Enable `interaction` and `selection` to select text and
copy it where the document permits copying. See the [plugin settings](plugins.md).
Use [`SearchCapability`] and [`SelectionCapability`] to work with the results.

[`SearchCapability`]: https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/embedpdf/com.embedpdf/-search-capability/index.html
[`SelectionCapability`]: https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/embedpdf/com.embedpdf/-selection-capability/index.html

## Run an interactive search

Use a search session to hold the hit list and current hit. A stage lets the search capability
scroll to the active hit. In a suspend function, use a started `viewer` and an open `document`
with search enabled.

<!-- sample: Text.kt#search -->
```kotlin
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
```

The scan starts at the stage's current page when the stage plugin is installed. `goToHit(index)`
jumps to one hit, and a search for an empty text clears the session.

`search` also returns when a newer search replaces it or `cancel()` stops it, and the result's
`status` says which. Stopping a search, also by cancelling the calling coroutine, keeps the hits
found so far. `clear()` drops them.

## Scan without a session

In a suspend function, use the started `viewer` and open `document` with search enabled.
`findAll` scans in page order while your user's interactive search keeps its own query and hits.

<!-- sample: Text.kt#find-all -->
```kotlin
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
```

> Note: A search hit can carry geometry even when the document doesn't allow you to read the
> matching text. With `ContentInclusion.WHEN_PERMITTED`, check the optional `snippet` before
> displaying it. `ContentInclusion.ALWAYS` throws `permission-denied` for such a document instead.

## Follow progress

Use the started `viewer` and open `document` from a suspend function on your `CoroutineScope`.
Start collecting before you make the search call. Cancel the returned `events` job to stop.

<!-- sample: Text.kt#search-events -->
```kotlin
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
```

## Select and copy

Use the started `viewer`, open `document`, and Android `context` in a suspend function. This
example selects the first match, reads the rectangles for an overlay, and copies the text when
the selection permits it.

<!-- sample: Text.kt#selection -->
```kotlin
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
```

`select` also takes a `SelectionInputRange`, which can cross pages, or a `SelectionInputSpan` of
characters on one page. `selectWord` and `selectLine` select at a page point, and return `false` off
the text or before `ensureLoaded`. `selectPage` and `selectAll` take a page or the whole document.

`readText()` joins the pages of a selection with a newline.

Selecting needs `doc.text.select`, and these calls throw `permission-denied` without it. Check `canSelect()`
first if a document might not allow selecting.

Text indices, as in a hit or a range, count the page's own characters. They aren't offsets into a
Kotlin `String`.

## Select by dragging

To select from a drag of your own, pass its `start` and its later `moves`, in page space, to this
suspend function. `StageReader`'s `visiblePage.pagePoint(point, info)` converts from the page's
frame, in dp. Divide a Compose pointer position, which is in pixels, by the density first.

<!-- sample: Text.kt#selection-gesture -->
```kotlin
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
```

`observeEvents()` delivers `SelectionEventChanged` as the range changes, `SelectionEventCleared`
when it goes from a range to nothing, and `SelectionEventCommitted` when a gesture ends with a
selection.

> Important: Only `endGesture()` commits. `select` and the other select calls never send
> `SelectionEventCommitted`, so don't wait for one after selecting from code.

For a ready-made search bar and selection overlay, see the [Compose reader](compose-reader.md).
