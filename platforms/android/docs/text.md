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
    println("page ${first?.let { it.pageIndex + 1u }}: ${first?.snippet?.matched}")
    search.revealActiveHit()
    // Each step moves the active hit, wrapping at either end, and reveals it.
    search.nextHit()
    search.previousHit()
}
// Ends the session and drops its hits.
search.clear()
```

The scan starts at the stage's current page when the stage plugin is installed. `goToHit(index)`
jumps to one hit, and a search for an empty text clears the session. Like `nextHit` and `previousHit`, it returns the hit that's
now active, or `null` when there are none.

`search` also returns when a newer search replaces it or `cancel()` stops it, and the result's
`status` says which. Stopping a search, also by cancelling the calling coroutine, keeps the hits
found so far. `clear()` drops them.

A long scan works through a few pages at a time off the main thread, so the app stays responsive. You can't fetch it in batches, and no
option limits the hits or the pages. `findAll` returns only at the end. To show matches as they come, read `hits()` and
`hitCount()` on each `SearchEventProgressChanged`, and call `cancel()` once you have enough.

### Search options

Everything in a `SearchQuery` but `text` is off unless you set it.

| Option | When `true` |
|---|---|
| `matchCase` | `Total` doesn't match `total` |
| `wholeWord` | `total` doesn't match `subtotal` |
| `matchDiacritics` | `resume` doesn't match `résumé` |
| `ignoreWhitespace` | Spaces and line breaks don't count at all. By default a run of them matches one space. When on, `invoice` finds `i n v o i c e`, as in letter-spaced headings and scans |
| `regex` | `text` is a regular expression |

A plain search looks past characters nobody can see, such as soft hyphens and zero-width spaces, so a word split by one is
still found. A regular expression uses JavaScript's syntax without lookaround and backreferences. It can't be
combined with `matchDiacritics` or `ignoreWhitespace`. A bad pattern, or that combination, throws
`invalid-input`. There's no call that checks a pattern first, so catch it where the user types one.

<!-- sample: Text.kt#search-regex -->
```kotlin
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
```

`start` is the page the scan begins on. Searching needs `doc.text.search`, and the snippets need
`doc.text.copy` as well: `canSearch(snippets = true)` asks about both.

### Show the results

<!-- sample: Text.kt#hits-by-page -->
```kotlin
val search = viewer.search(document)
for (page in search.pagesWithHits()) {
    println("${search.hitCount(page)} hits on page ${viewer.index(page, document) + 1}")
    for (hit in search.hits(page)) println("  ${hit.snippet?.matched ?: "(text not readable)"}")
}
// The index counts through `hits()`, every page's hits together.
val last = search.hits().lastIndex
if (last >= 0) search.goToHit(last)
```

The session also keeps what a search bar shows:

| Call | What it gives |
|---|---|
| `query()` | The last `SearchQuery` with its options, or `null` after a clear |
| `status()` | `IDLE`, `SEARCHING`, `COMPLETE`, `CANCELLED` or `ERROR` |
| `activeHitIndex()` | The active hit's place from 0, or `null` without one. With `hitCount()` it makes "3 of 12" |
| `progress()` | `pagesSearched` and `pageCount`, at any time |
| `error()` | Why the last search failed, for a screen that didn't make the call |

`SearchModel` has the same `hits` as state for a Compose or View list, and `status`, `activeHitIndex`, `hitCount`, `progress`
and `error` beside it. Without `doc.text.copy` the hits have no snippet, so show `SearchBar` with its count then and not a list
of empty rows. Enter in `SearchBar` runs the search. Only its two buttons step, so for Shift+Enter call
`SearchModel.previousButtonTapped()` yourself.

A `SearchHit` holds:

| Member | What it is |
|---|---|
| `page`, `pageIndex` | The page, and its place from 0 when the hit was found |
| `start`, `count` | The characters it covers on that page, counted as `select` and `SelectionTextRange` count them |
| `segments` | One for each line, with an upright `rect` and a `quad` that turns with the text |
| `bounds` | The box around them all, or `null` without segments |
| `snippet` | The text `before`, `matched` and `after` |

`SearchHighlightOverlay` takes no touches, so a drag still selects the text under a match. Nothing in the SDK reacts to a
tap on a highlight. To make the tapped match the active one, convert the tap to a page point and
look for it, in a suspend function that returns whether it found one:

<!-- sample: Text.kt#tap-hit -->
```kotlin
val tapped = search.hits(page).firstOrNull { hit ->
    hit.segments.any { (_, rect) ->
        point.x in rect.x..rect.x + rect.width && point.y in rect.y..rect.y + rect.height
    }
} ?: return false
// -1 when the search ran again in between and this match is gone.
val index = search.hits().indexOf(tapped)
if (index < 0) return false
search.goToHit(index)
```

### Choose where a match lands

A jump to a hit scrolls smoothly until the hit is 35% of the way down the view. It never changes the
zoom. Change that for the viewer, or for one jump:

<!-- sample: Text.kt#reveal-settings -->
```kotlin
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
```

An axis can be `Start`, `Center`, `End`, a `Fraction`, or `Keep` to not move along it.

### When the document changes

A session that has searched runs again by itself, 250 ms after an edit to the document. Call
`refresh()` if you need the new hits sooner. A list you got from `findAll` stays as it was, and its
positions can be wrong after an edit, so run it again.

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
    println(if (snippet == null) "page ${hit.pageIndex + 1u}" else "${snippet.before}[${snippet.matched}]${snippet.after}")
}
```

> Note: A search hit can carry geometry even when the document doesn't allow you to read the
> matching text. With `ContentInclusion.WHEN_PERMITTED`, check the optional `snippet` before
> displaying it. `ContentInclusion.ALWAYS` throws `permission-denied` for such a document instead.

## Read a page's text

`readText` with a range reads text without selecting it, so the user's selection stays. This writes
a whole document's text to `output`, a page at a time, which lets you show progress. The
viewer keeps the text of each page it has read until that page changes or the document closes. For the first page alone, take `pages.first()`.

<!-- sample: Text.kt#page-text -->
```kotlin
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
```

A range can cross pages, and the pages in the result are joined with a newline. If the document's
content changes while a read runs, it throws `conflict`: read again.

The text comes in the order the page's content draws it. That's usually the reading order, but a page that draws its footer first
gives you the footer first. Lines end in `\n`, never `\r\n`. With nothing selected, `readText()` gives an empty string. A
hit's own text can be read without selecting it:

<!-- sample: Text.kt#hit-text -->
```kotlin
val range = SelectionTextRange(
    start = SelectionTextPosition(hit.page, hit.start.toLong()),
    end = SelectionTextPosition(hit.page, (hit.start + hit.count).toLong()),
)
val text = viewer.selection(document).readText(range)
```

Both `readText` calls throw `permission-denied` without `doc.text.copy`. `TextSelectionOverlay` still offers Copy then, and tapping it
copies nothing and sets `TextSelectionModel.error`: watch that to tell the user.

A scanned page with no text layer gives you nothing here or in a search. There's no text
recognition.

> Important: `canCopy()` controls what your app offers. It doesn't protect the file: anyone who has
> the PDF's bytes can read its text with other software.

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

| Event | When | Its `event` carries |
|---|---|---|
| `SearchEventStarted` | A scan begins, also one that runs again after an edit | `query` |
| `SearchEventProgressChanged` | More pages were searched. Its counts go back to zero when a search starts or is cleared | `pagesSearched`, `pageCount` and `hitCount` |
| `SearchEventCompleted` | Every page was searched | `hitCount` |
| `SearchEventCancelled` | The scan stopped early | `reason`: `SUPERSEDED`, `CLEARED` or `CANCELLED` |
| `SearchEventFailed` | The scan failed | `error` |
| `SearchEventActiveHitChanged` | Another hit became the active one, or none is | `index` and `hit`, both `null` for none |
| `SearchEventCleared` | The query and the hits were dropped | nothing |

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
the text or before `ensureLoaded`. `selectPage` and `selectAll` take a page or the whole document. `clear()` drops the
selection and needs no permission. Selecting an empty range does the same.

This selects the word at a tapped point:

<!-- sample: Text.kt#tap-word -->
```kotlin
/** Selects the word at a point and gives the boxes to draw, in page space. Empty where there's no text. */
suspend fun selectWordAt(selection: SelectionCapability, page: PageRef, point: Point): List<Rect> {
    selection.ensureLoaded(page)
    return if (selection.selectWord(point, page)) selection.rects(page) else emptyList()
}
```

`ensureLoaded` reads a page's text geometry once and keeps it until the page changes, so calling it again costs nothing.
`isLoaded(page)` tells whether it's there. A point just beside a letter still finds it, here and in a gesture.
`isOverText(point, page)` makes the same check, for a text cursor under a mouse or stylus. It's `false` until the page is loaded.

No call gives the index of the character at a point, the word around an index you have, or the number of characters on a page. An end
past the last character stands for the end of the page.

`readText()` joins the pages of a selection with a newline.

Selecting needs `doc.text.select`, and these calls throw `permission-denied` without it. Check `canSelect()`
first if a document might not allow selecting. A drag doesn't throw then: `beginGesture` returns `false` and nothing is selected.

### Read and keep the selection

| Call | What it gives |
|---|---|
| `hasSelection()` | Whether text is selected, to enable a button. In Compose, look at whether `TextSelectionModel.rects` is empty |
| `selectedPages()` | The pages it's on, in document order, for a loop or a label such as "2 pages". After `selectAll()` it grows while the pages load, so read it again on `SelectionEventChanged` |
| `range()` | Its `SelectionTextRange`. Keep it, and `select(SelectionInputRange(range))` selects the same text again |
| `snapshot()` | The `range`, the `start` and `end`, the `direction`, and the segments of each page |

A selection, a search hit and a text mark have the same segments for the same characters, so a highlight made from a hit
covers exactly what selecting those characters covers.

Text indices, as in a hit or a range, count the page's own characters. They aren't offsets into a
Kotlin `String`, so don't cut a page's text with them. An emoji is one character but two UTF-16 units, a line break is two characters
but one `\n`, and a character without Unicode text of its own has an index and adds nothing to the string. A word split over two
lines reads whole in `readText`, while a hit or a selection over it covers the hyphen too. To get the text of a part, pass its range to
`readText`.

No call goes the other way, from an offset in that string to an index, so a match you find in it yourself can't become a
selection or a highlight. Give the pattern to `findAll` instead, with `regex = true` if you need it: its hits come with
their indices.

A range that crosses pages takes a position on each, and leaves out the character at its end:

<!-- sample: Text.kt#select-pages -->
```kotlin
val range = SelectionTextRange(
    start = SelectionTextPosition(firstPage, 120),
    end = SelectionTextPosition(lastPage, 35), // character 34 is the last one selected
)
viewer.selection(document).select(SelectionInputRange(range))
```

### Place a menu and handles

`TextSelectionOverlay` offers Copy when a drag ends. For other actions, or an interface of your own,
`anchor()` gives the place for a menu:

<!-- sample: Text.kt#selection-anchor -->
```kotlin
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
```

No view in the SDK draws selection handles, and `TextSelectionOverlay` has none. To add your own, draw
them at the two ends of `snapshot()`, and turn a drag on one into a
[gesture](#select-by-dragging) that begins at the other end, which stays put. A gesture begun at the handle
itself drops the selection and starts a new one:

<!-- sample: Text.kt#drag-handle -->
```kotlin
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
```

 [Build a Compose reader](compose-reader.md) shows a menu over the
ready-made reader.

`rects` are upright boxes. For text that's turned, draw `segments(page)` instead: each is one line,
with a `quad` that follows its angle. Its `advance` is `-1` where the line reads the other way, as in
Arabic or Hebrew. That's all the layout there is. You can't get the boxes of single characters or
the runs of a page.

### Selection settings

`updateSettings` takes these, for every document in the viewer:

| Setting | Default | What it sets |
|---|---|---|
| `color` | The viewer's accent at 35% | The selection's fill |
| `dragThresholdPx` | 4 | How far a press moves before it's a drag |
| `handles` | The accent, and `0 1px 4px rgb(0 0 0 / 0.35)` | The handles' `color` and `shadow`, a CSS `box-shadow` that nothing in the SDK draws |

The colors are values for an interface that draws the selection itself. `TextSelectionOverlay`
doesn't read them: set its `tint`.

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
selection. The first carries the `range`, or `null`, and its `pages`, and comes at every step of a drag: use it for what follows the
finger. The last carries the `range` once, so use it for work such as making a highlight.

> Important: Only `endGesture()` commits. `select` and the other select calls never send
> `SelectionEventCommitted`, so don't wait for one after selecting from code.

For a ready-made search bar and selection overlay, see the [Compose reader](compose-reader.md).
