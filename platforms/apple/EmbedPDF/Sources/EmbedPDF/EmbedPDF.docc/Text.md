# Text

Search a document's text, step through the hits, and select and read text.

Here `data` holds the bytes of a PDF you've read, from a file or the network:

@Snippet(path: "EmbedPDF/Snippets/Text/SearchAndSelect")

Two plugins work with text. Search finds it and keeps a find bar's state, and selection selects
it and reads it back. Install interaction beside selection.

## Search

A ``SearchCapability`` holds one search session per document.
``SearchCapability/search(_:from:)`` starts a search, superseding one that's running, and
returns when the scan completes, is superseded or is cancelled. Cancelling keeps the hits found
so far. Check the returned `SearchResult.status` before displaying a total. Only `.complete`
means `hitCount` covers the whole document. A newer search gives `.superseded`, and stopping
the scan gives `.cancelled`. Empty query text clears the session.

Step through the hits the way a find bar does, with ``SearchCapability/nextHit(reveal:)``,
``SearchCapability/previousHit(reveal:)`` and ``SearchCapability/goToHit(_:reveal:)``.
``SearchCapability/activeHit()`` is the hit the session is on. The first two wrap around at the ends and return the new
active hit, or `nil` when there are none. The third takes a zero-based index
in the full list from `hits()`, even when you display only one page's matches. With the stage plugin installed
too, search reveals each hit it moves to, and the scan starts from the stage's current page.

Pass `from` to start at another page. The first hit from there becomes the active one, and the
hits that come before it follow at the end of the list. Starting a search doesn't move the view.

``SearchCapability/cancel()`` stops a scan and keeps its hits. ``SearchCapability/clear()`` drops the query, the hits and
the highlights.

A long scan works through a few pages at a time, so the reader and your other calls stay responsive. It runs to
the end: you can't step it yourself, and no option limits the matches or pages. Cancel once you have enough.

When you want every match without touching the session, for an index or an export, use
``SearchCapability/findAll(_:snippets:)``. Its array is a snapshot. Run it again after an edit.
For positions alone, pass `snippets: .never` to the document's ``SearchCapability``, here called `search`.

@Snippet(path: "EmbedPDF/Snippets/Text/SearchWithOptions", slice: "positions")

Search needs the `doc.text.search` permission, which ``SearchCapability/canSearch(snippets:)``
checks.

> Note: A hit's snippet, the text around the match, needs the `doc.text.copy` permission. With
> ``ContentInclusion/whenPermitted``, the default, a document that forbids copying gives you hits
> without snippets. With ``ContentInclusion/always`` the same document throws
> ``PDFError/Code/permissionDenied`` instead.

### Options

A `SearchQuery` is forgiving by default. It ignores case and accents, and it matches across line
breaks, soft hyphens and other characters nobody sees, such as zero-width spaces and text-direction marks.
A run of spaces or line breaks counts as one space. Punctuation still matters. Straight quotes
differ from curly ones, and a hyphen differs from a dash. When the engine joins a word split
at a line-end hyphen, it drops that hyphen too. Try "wellknown" for "well-known" split there.

All five options default to `false`.

| Option | What it does |
| --- | --- |
| `matchCase` | "PDF" no longer matches "pdf" |
| `wholeWord` | "form" no longer matches "format" |
| `matchDiacritics` | "resume" no longer matches "résumé" |
| `ignoreWhitespace` | Spaces and line breaks in the text and the query don't count, so "invoice" finds a letter-spaced heading or a scan that reads "i n v o i c e" |
| `regex` | `text` is a regular expression |

@Snippet(path: "EmbedPDF/Snippets/Text/SearchWithOptions", slice: "pattern")

Regular expressions use JavaScript's Unicode syntax without lookaround or backreferences.
Check `pattern.utf16.count` against the limit of 512 UTF-16 code units. `^` and `$` match
line boundaries. A zero-length match gives no hit. Use `due\s+date` to find "due date"
across a line break.

`\d`, `\w` and `\b` recognize only ASCII. You can use `matchCase` and `wholeWord` with a
pattern. Using `matchDiacritics` or `ignoreWhitespace`, or giving an invalid pattern,
throws ``PDFError/Code/invalidInput``. There's no separate check. Run the search and
show the reason in `detail`.

### Progress and results

`.progressChanged` in ``SearchCapability/events`` reports a long scan, as above, and
``SearchCapability/status()`` and ``SearchCapability/progress()`` answer at any time. Hits arrive as
pages are scanned: ``SearchCapability/hits(on:)`` lists them, for one page or all, and
``SearchCapability/pagesWithHits()`` has the pages. For the rest of a find bar:

| Call | What it gives |
| --- | --- |
| ``SearchCapability/query()`` | The last query with its options, to fill in a search field that appears later |
| ``SearchCapability/status()`` | `.idle`, `.searching`, `.complete`, `.cancelled` or `.error` |
| ``SearchCapability/hitCount(on:)`` | How many hits there are, or how many on one page, for a badge on its thumbnail |
| ``SearchCapability/activeHitIndex()`` | The active hit's place, counted from 0, for a "3 of 17" label |
| ``SearchCapability/error()`` | Why the last search failed, when the status is `.error` |

In SwiftUI, `SearchModel` in `EmbedPDFModels` follows the hits, active index,
progress and status. Read the query and its options from ``SearchCapability/query()``.
Check `model.status` as well as `model.error`. A search the viewer starts after
an edit can fail and leave partial results. For the reason, call
``SearchCapability/error()`` while the session's status is `.error`.

@Snippet(path: "EmbedPDF/Snippets/Text/SearchResults", slice: "list")

Where copying isn't allowed the hits have no snippet, and the list shows only page numbers. A find bar with the
count and the arrows suits such a document better. `SearchBar` is one. Return in it searches again, and only its arrows step.

`SearchModel` searches with the default options. For the others, call
``SearchCapability/search(_:from:)`` on the same document.

Use `StageReaderView` for this example. `PDFReaderView` already includes a `SearchBar`
when search is enabled. Give `FindBar` sole control of the document's search session
from the start. A second bar can change the query without updating `FindOptions`.

Give the find bar and selection controls below a parent with `.id(ObjectIdentifier(session.reader))`.
Page references and selection boxes can match across documents. Keep one
`@State private var options = FindOptions()` in that parent so it survives closing the bar.

Import `EmbedPDF`, `EmbedPDFUI`, `Foundation` and `SwiftUI`. Enable search and unwrap
`session.search` as `model`. Observe `model.error` even when the find bar is closed. A hit can
become active before scrolling to it fails. A successful search through the capability doesn't
clear an earlier model error. Pass `model` to `FindBar` with
`search` from `try await session.viewer.search(for: session.document)`.
Run `.task(id: ObjectIdentifier(model)) { await model.task() }` on the enclosing
screen so the model follows the session even while the bar is closed.

Cancelling a scan keeps its hits. The bar cancels its work when it disappears and
requests a clear when the input changes. Show the results, `SearchHighlightOverlay`
and any controls over matches only while `options.pendingClear == nil`. Keep the
find bar available. It retries a failed clear when it reopens or you submit again.
While a clear is pending and the bar is closed, show “Clear unconfirmed. Reopen Find to retry.”
in place of the results.

In the `pageOverlay` of `StageReaderView(model: session.reader)`, unwrap
`session.pageInfo(for: page)` as `info` for
`SearchHighlightOverlay(model: model, visiblePage: page, info: info)`.

Submit a changed query with its options. Compare all the options, treating omitted flags as
`false`.
Retry a cancelled or failed scan. Otherwise, for the same query, use Find or Return to advance
and Shift-Return to go back.

@Snippet(path: "EmbedPDF/Snippets/Text/SearchResults", slice: "bar")

``SearchCapability/events`` tells you when something changes:

| Event | When | What it carries |
| --- | --- | --- |
| `.started` | A search begins, or begins again because the document changed under it | The `query` |
| `.progressChanged` | More pages were searched, and with zeros when a search starts or is cleared | `pagesSearched`, `pageCount` and `hitCount` |
| `.completed` | Every page was searched | `hitCount` |
| `.cancelled` | The search stopped early | `reason`: `.superseded`, `.cancelled` or `.cleared` |
| `.failed` | The search failed | `error` |
| `.activeHitChanged` | Another hit became the active one, or none is | `index` and `hit`, both `nil` for none |
| `.cleared` | The query and the hits were dropped | Nothing |

After edits the session schedules a new search with a 250 ms delay from the last change.
The old hits can still show while it waits. Call
``SearchCapability/refresh()`` only for a change it can't see.

### What a hit holds

| Member | What it is |
| --- | --- |
| `page` | The page's ref, which other calls take |
| `pageIndex` | The page's place, counted from 0 |
| `start`, `count` | The characters it covers on that page |
| `segments` | A `rect` and a `quad` for each line of the match |
| `bounds` | One box around all of it |
| `snippet` | The text `before`, `matched` and `after`, when copying is allowed |

### Draw the matches

A match that wraps covers part of two lines. Draw one box per entry in the ``SearchHit``'s
`segments`, not one around its `bounds`, which would cover both lines from edge to edge. Each
segment has a `rect`, and a `quad` that follows turned text, both in page space.

`SearchHighlightOverlay` in `EmbedPDFUI` does this, and `PDFReaderView` includes it. It takes no
touches. To let people tap a match, lay clear shapes over the segments from the reader's
`pageOverlay`:

@Snippet(path: "EmbedPDF/Snippets/Text/SearchResults", slice: "tap")

A clear shape takes the touches on it, so a drag that starts on a match no longer selects text. The rest of the page
works as before.

A button or a menu beside the active match goes by its `bounds`:

@Snippet(path: "EmbedPDF/Snippets/Text/SearchResults", slice: "menu")

A tap on it reaches the page too, which clears the selection or opens a link under it. For an action that selects the match,
put the button over the reader, as the menu over selected text below does.

### Where a match lands

By default, moving to a hit with a stage scrolls it to 35% from the top of the view, animated, and leaves the zoom alone.
`SearchConfig(reveal:)` changes that for every move, and the `reveal` argument for one: `SearchRevealOptions(behavior: .instant)` jumps. The `reveal`
and `highlight` settings can also change later, with ``SearchCapability/updateSettings(_:)``. The
default highlight colors are `#ffd500`, and `#ff9632` for the active hit.

To keep the horizontal position and center the hit vertically, pass
`SearchRevealOptions(anchor: SearchRevealAnchor(x: .keep, y: .center))`. An anchor replaces
both axes. For each, choose `.start` (left or top), `.center`, `.end`, `.keep` or a fraction
from 0 to 1 such as `.fraction(value: 0.35)`. The reveal settings take the same anchor.

## Read text

``SelectionCapability/readText(in:)`` reads a range and leaves the user's selection alone, so it's
the call for an export or an index:

@Snippet(path: "EmbedPDF/Snippets/Text/ReadPageText", slice: "extract")

Going page by page keeps memory low and gives you progress to show. For a short document,
``SelectionCapability/selectAll()`` and ``SelectionCapability/readText()`` do it in two calls, at
the cost of replacing the selection.

The text comes in the order the page draws it. That's usually reading order, but a page that draws its footer first
gives you the footer first. Lines end in `\n`, and so does each page before the next. With nothing selected,
``SelectionCapability/readText()`` gives an empty string.

A search hit's text is a range too, so you can read it without selecting it:

@Snippet(path: "EmbedPDF/Snippets/Text/ReadPageText", slice: "hit")

None of this needs a view, so it works in a test or a command-line tool.

Both reads need `doc.text.copy`; ``SelectionCapability/canCopy()`` checks it. Use it to disable a Copy button, or
catch the refusal and say so:

@Snippet(path: "EmbedPDF/Snippets/Text/CopyOrExplain")

Leave the permission out of your scope when people should find and highlight words but not take the text: a
scope with `doc.text.search` and `doc.text.select` but no `doc.text.copy`.

> Warning: That check guards your interface, not the file. Anyone who has the PDF's bytes can read
> its text with another program. See <doc:Security>.

## Select text

A ``SelectionCapability`` selects by range, character span, word, line or page, and reads back
the selection's geometry and text. ``SelectionCapability/select(_:)-(SearchHit)`` selects a
search hit's characters, as the snippet above does.

``SelectionCapability/rects(on:)`` gives the selection's boxes on one page, in page space, to
draw a highlight. The boxes need the page's text to be loaded, and
showing the page doesn't load it. Until then `rects(on:)`, `segments(on:)`, `anchor()` and the ends in
`snapshot()` can be empty right after a select, so call ``SelectionCapability/ensureLoaded(_:)`` for the
page first. ``SelectionCapability/readText()`` doesn't need that. It reads the selected text, pages joined with
a newline. Reading text needs `doc.text.copy`; selecting needs `doc.text.select`. Without the second, a drag selects
nothing and the select calls throw ``PDFError/Code/permissionDenied``.

``SelectionCapability/ensureLoaded(_:)`` reuses loaded text until the page content changes.
Check ``SelectionCapability/isLoaded(_:)`` before relying on the geometry.

A selection, a search hit and a text mark have the same segments for the same characters, so a highlight made from a
hit covers exactly what selecting it covers.

Indices are PDFium character indices, the space search hits use, not offsets into a Swift
`String`. An emoji such as 😀 can take one PDF index and two UTF-16 units. A
`\r\n` break takes two indices but reads as one `\n`. A glyph without text still takes an
index. A line-end hyphen can also disappear: the text has the whole word, while the range
and the segments cover the hyphen too. To get part of
a page's text, pass the indices to ``SelectionCapability/readText(in:)`` instead of slicing a string
you read earlier. No call turns an offset in such a string back into indices, so don't run your own
pattern on it: give the pattern to ``SearchCapability/findAll(_:snippets:)`` with `regex` on, whose hits
come with `start`, `count` and `segments`.

A page's characters are numbered from 0, and a range leaves out its end. The first 100 characters of a page
run from index 0 to index 100, and a range whose ends are equal is empty:

@Snippet(path: "EmbedPDF/Snippets/Text/SelectAcrossPages", slice: "part")

### Select from code

``SelectionCapability/select(_:)-(SelectionInput)`` takes `.range(range:)`, which can cross pages,
or `.span(page:start:count:)` on one page. ``SelectionCapability/selectPage(_:)`` and
``SelectionCapability/selectAll()`` need no indices. This one runs from the middle of a page
into the next page:

@Snippet(path: "EmbedPDF/Snippets/Text/SelectAcrossPages", slice: "select")

For a double or triple tap, use ``SelectionCapability/selectWord(at:on:)`` and
``SelectionCapability/selectLine(at:on:)`` with a point in page space. They work on pages whose
text is loaded and return `false` on others, so load it first. They also return `false` where there's no text, and leave
the selection as it was:

@Snippet(path: "EmbedPDF/Snippets/Text/DrawTheSelection", slice: "word")

A point just beside a letter still counts, up to about three quarters of the height of the page's letters.
``SelectionCapability/isOverText(_:on:)`` makes the same check, for a text cursor under the pointer. It's `false` until the
page's text is loaded.

No call gives the character's index at a point: select the word there and read ``SelectionCapability/range()``. There's no
word or line lookup by index either. No call counts a page's characters either, but an end past the last one stops at the end of the page.

### Read, keep and clear the selection

| Call | What it gives |
| --- | --- |
| ``SelectionCapability/hasSelection()`` | Whether to enable a Copy or Highlight button |
| ``SelectionCapability/range()`` | Both ends. Keep it, and pass it to `select(.range(range:))` to select the same text again |
| ``SelectionCapability/selectedPages()`` | Pages with loaded selection segments. After `selectAll()` the list can grow as text loads |
| ``SelectionCapability/snapshot()`` | The range, the ends with their direction, and the segments on each page |

``SelectionCapability/clear()`` drops the selection and needs no permission. Selecting an empty range clears it too.

### Turned and right-to-left text

``SelectionCapability/rects(on:)`` gives upright boxes, which are too large for text set at an
angle. ``SelectionCapability/segments(on:)`` has a `quad` that follows the angle, one for
each visual line of the selection, however many fonts the line mixes.
Its `advance` is 1 when the text runs along the quad's top edge from left to right, and -1 for
Arabic and Hebrew, whose text starts at the right end.

That's all the layout there is: the package doesn't give you the box of each character, or the
page's fonts and runs.

### Draw the selection yourself

`TextSelectionOverlay` both selects and draws. Give it a clear `tint` and draw the boxes in your own way:

@Snippet(path: "EmbedPDF/Snippets/Text/DrawTheSelection", slice: "draw")

`PDFReaderView` has an overlay of its own that you can't turn off, so this is for a reader you build. The overlay doesn't
follow ``SelectionCapability/setHighlightVisible(_:)``: that only keeps a flag for your own drawing to read.

### Show a menu at the selection

``SelectionCapability/anchor()`` gives the bounds of the selected text on the range's end page.
If that page has no segments yet, it uses the last page with segments in document order.
With none it returns `nil`.

Keep one `Highlights(session: session)` per ready session. Give `ReaderWithSelectionMenu`
that reader's identity and keep the document and selection still until the highlight finishes.

@Snippet(path: "EmbedPDF/Snippets/Text/SelectionMenu")

## Highlight text for good

Load text as each page appears, before you accept a drag with a text tool. Until it loads,
a highlight drag can make no mark and the redaction tool can draw a rectangle over text.
Pointer movement can start loading for a later drag, but some tools take the gesture first.
In a custom reader, wrap just the text tool so scrolling still works. Enable it only when
``SelectionCapability/isLoaded(_:)`` returns `true`. ``SelectionCapability/ensureLoaded(_:)``
can return without loading text if selection is forbidden or the read fails.

@Snippet(path: "EmbedPDF/Snippets/Text/DrawTheSelection", slice: "load")

A selection or a search match is only drawn on screen. To write it into the PDF, make it an
annotation, with the annotation plugin installed.
``AnnotationDraftsCapability/createFromSelection(tool:clear:)`` marks the selection, as the menu
above does, with one annotation per page. It skips pages whose text isn't loaded, so after `selectAll()` or another
select in code, load each page and check ``SelectionCapability/isLoaded(_:)`` first.
On a long document, the list `createFromSelection` returns can miss some new annotations (<doc:Annotations>). It takes the other text markup tools too, such as
``ToolID/underline``. For search matches, build the highlight from the segments:

@Snippet(path: "EmbedPDF/Snippets/Text/ReadPageText", slice: "highlight")

<doc:Annotations> covers changing them afterwards.

## Gestures and events

To select by dragging, bracket the drag with ``SelectionCapability/beginGesture(at:on:)`` and
``SelectionCapability/endGesture()``, extending with ``SelectionCapability/extend(to:on:)`` as
the pointer moves. ``SelectionCapability/events`` delivers `.changed` as the range changes,
`.cleared` when it goes from a range to nothing, and `.committed` when a gesture ends with a
selection. `.changed` carries the range and its pages, and arrives at every step of a drag. `.committed` carries the
range, once, so use that one for work such as making a highlight.

> Important: Only ``SelectionCapability/endGesture()`` commits.
> ``SelectionCapability/select(_:)-(SelectionInput)`` and the other select calls never fire
> `.committed`, so don't wait for one after selecting from code.

For a find bar or a drag-to-select overlay in your own interface, `EmbedPDFModels` has
`SearchModel` and `TextSelectionModel`, and `EmbedPDFUI` has `SearchBar`,
`SearchHighlightOverlay` and `TextSelectionOverlay` built on them.

The overlay draws no handles. To add them, take the ends from
``SelectionCapability/snapshot()``, whose `start` and `end` each have a `rect`, and call
``SelectionCapability/extend(to:on:)`` as the end handle is dragged. That moves the end the selecting
finished at, which is the `start` after a drag backward. When the snapshot's `direction` isn't
`.forward`, select its range again with ``SelectionCapability/select(_:)-(SelectionInput)`` first.

Extending to a point away from text leaves the selection unchanged. This overlay for horizontal,
left-to-right text draws both handles and moves the end when you release it. Pass the
latest snapshot and refresh it after each change.

@Snippet(path: "EmbedPDF/Snippets/Text/DrawTheSelection", slice: "handles")

The overlay also takes its color as `tint`, and ignores the `color` and `handles` in
`SelectionSettings`; those are for a view of your own. `color` is a CSS color, and `nil` means the accent at 35%.
`handles.color` is for the grips at the ends, `nil` for the accent, and `handles.shadow` is a CSS `box-shadow`
that defaults to `0 1px 4px rgb(0 0 0 / 0.35)`. The third setting, `dragThresholdPx`, is how
far a press moves before it starts to select, 4 by default. It counts only for pointer samples you
send through ``InteractionCapability/dispatchPointer(_:)``, not for the overlay's gestures.
