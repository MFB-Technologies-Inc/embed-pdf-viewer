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
so far. An empty query text clears the session.

Step through the hits the way a find bar does, with ``SearchCapability/nextHit(reveal:)``,
``SearchCapability/previousHit(reveal:)`` and ``SearchCapability/goToHit(_:reveal:)``.
``SearchCapability/activeHit()`` is the hit the session is on. The first two wrap around at the ends and return the new
active hit, or `nil` when there are none. The third takes a place in ``SearchCapability/hits(on:)``, counted from 0. With the stage plugin installed
too, search reveals each hit it moves to, and the scan starts from the stage's current page.

Pass `from` to start at another page. The first hit from there becomes the active one, and the
hits that come before it follow at the end of the list. Starting a search doesn't move the view.

``SearchCapability/cancel()`` stops a scan and keeps its hits. ``SearchCapability/clear()`` drops the query, the hits and
the highlights.

A long scan works through a few pages at a time, so the reader and your other calls stay responsive. It runs to
the end: you can't step it yourself, and no option limits the matches or pages. Cancel once you have enough.

When you want every match without touching the session, for an index or an export, use
``SearchCapability/findAll(_:snippets:)``.

Search needs the `doc.text.search` permission, which ``SearchCapability/canSearch(snippets:)``
checks.

> Note: A hit's snippet, the text around the match, needs the `doc.text.copy` permission. With
> ``ContentInclusion/whenPermitted``, the default, a document that forbids copying gives you hits
> without snippets. With ``ContentInclusion/always`` the same document throws
> ``PDFError/Code/permissionDenied`` instead.

### Options

A `SearchQuery` is forgiving by default. It ignores case and accents, and it matches across line
breaks, soft hyphens and other characters nobody sees, such as zero-width spaces and text-direction marks. Every option is off until you turn it on:

| Option | What it does |
| --- | --- |
| `matchCase` | "PDF" no longer matches "pdf" |
| `wholeWord` | "form" no longer matches "format" |
| `matchDiacritics` | "resume" no longer matches "résumé" |
| `ignoreWhitespace` | Spaces and line breaks in the text and the query don't count, so "invoice" finds a letter-spaced heading or a scan that reads "i n v o i c e" |
| `regex` | `text` is a regular expression |

@Snippet(path: "EmbedPDF/Snippets/Text/SearchWithOptions")

A regular expression uses JavaScript's syntax in Unicode mode, without lookaround and
backreferences, in at most 512 characters. `\d`, `\w` and `\b` know only ASCII. `matchCase` and `wholeWord` work with it;
`matchDiacritics` and `ignoreWhitespace` don't. Any of these that search can't run, and a pattern
with a mistake in it, throws ``PDFError/Code/invalidInput`` with the reason in `detail`. There's
no call that checks a pattern first, so run the search and show the error.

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

In SwiftUI, `SearchModel` in `EmbedPDFModels`
mirrors all of it:

@Snippet(path: "EmbedPDF/Snippets/Text/SearchResults", slice: "list")

Where copying isn't allowed the hits have no snippet, and the list shows only page numbers. A find bar with the
count and the arrows suits such a document better. `SearchBar` is one. Return in it searches again, and only its arrows step.

`SearchModel` searches with the default options. For the others, call
``SearchCapability/search(_:from:)`` on the same document, and the model follows the session.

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

The plugin searches again by itself after an edit made through the package. Call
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

Moving to a hit scrolls it to 35% from the top of the view, animated, and leaves the zoom alone.
`SearchConfig(reveal:)` changes that for every move, and the `reveal` argument for one: `SearchRevealOptions(behavior: .instant)` jumps. The `reveal`
and `highlight` settings can also change later, with ``SearchCapability/updateSettings(_:)``. The
highlight's colors are `#ffd500`, and `#ff9632` for the active hit.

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

A page's text stays loaded, so calling ``SelectionCapability/ensureLoaded(_:)`` again costs nothing. It's read again when
the page's content changes. ``SelectionCapability/isLoaded(_:)`` tells.

A selection, a search hit and a text mark have the same segments for the same characters, so a highlight made from a
hit covers exactly what selecting it covers.

Indices are PDFium character indices, the space search hits use, not offsets into a Swift
`String`. The two drift apart at emoji, at line breaks, at a character the font gives no text for, which has a
number and adds nothing to the string, and at a hyphen that splits a word: the text has the whole word, while the range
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

No call gives the character's index at a point: select the word there and read ``SelectionCapability/range()``. No
call counts a page's characters either, but an end past the last one stops at the end of the page.

### Read, keep and clear the selection

| Call | What it gives |
| --- | --- |
| ``SelectionCapability/hasSelection()`` | Whether to enable a Copy or Highlight button |
| ``SelectionCapability/range()`` | Both ends. Keep it, and pass it to `select(.range(range:))` to select the same text again |
| ``SelectionCapability/selectedPages()`` | The pages it's on |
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

``SelectionCapability/anchor()`` has the page and the bounds to place a menu by:

@Snippet(path: "EmbedPDF/Snippets/Text/SelectionMenu")

## Highlight text for good

A selection or a search match is only drawn on screen. To write it into the PDF, make it an
annotation, with the annotation plugin installed.
``AnnotationDraftsCapability/createFromSelection(tool:clear:)`` marks the selection, as the menu
above does, with one annotation per page. It skips pages whose text isn't loaded, so after `selectAll()` or another
select in code, call ``SelectionCapability/ensureLoaded(_:)`` for each page first. On a long document, the list it
returns can miss some of the new annotations (<doc:Annotations>). It takes the other text markup tools too, such as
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

The overlay draws no handles at the ends of a selection. To add them, take the ends from
``SelectionCapability/snapshot()``, whose `start` and `end` each have a `rect`, and call
``SelectionCapability/extend(to:on:)`` as the end handle is dragged. That moves the end the selecting
finished at, which is the `start` after a drag backward. When the snapshot's `direction` isn't
`.forward`, select its range again with ``SelectionCapability/select(_:)-(SelectionInput)`` first.

The overlay also takes its color as `tint`, and ignores the `color` and `handles` in
`SelectionSettings`; those are for a view of your own. `color` is a CSS color, and `nil` means the accent at 35%.
`handles.color` is for the grips at the ends, `nil` for the accent, and `handles.shadow` is a CSS `box-shadow`. The third setting, `dragThresholdPx`, is how
far a press moves before it starts to select, 4 by default. It counts only for pointer samples you
send through ``InteractionCapability/dispatchPointer(_:)``, not for the overlay's gestures.
