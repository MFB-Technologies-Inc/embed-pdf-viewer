# Text

Two plugins work with a document's text. `Search` finds it and keeps a find bar's state, and
`Selection` selects it and reads it back. Install `Interaction` beside `Selection`.

The examples take `viewer`, a started <xref:EmbedPDF.PdfViewer>, and `document`, an open
<xref:EmbedPDF.DocumentInfo>.

## Search

<xref:EmbedPDF.SearchCapability.SearchAsync*> runs a search and keeps its hits, so you can step
through them the way a find bar does:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Text.cs#search)]

Each <xref:EmbedPDF.SearchHit> has its page and its `Segments`, one for each line the match covers,
in page space and ready to draw over a render. Draw a box for each segment. `Bounds` is the one
rectangle around them all: right for scrolling to a hit, but on a match that wraps it also covers
the words between the two halves. `Start` is the [position](#select-from-code) of its first character on
the page and `Count` how many it covers. A selection of those characters, or a highlight made from the
hit, has the same segments, so they line up.

The search is the document's one current search: a new `SearchAsync` replaces the last one's hits,
and <xref:EmbedPDF.SearchCapability.GetActiveHitAsync*> is the hit the find bar is on. The first hit
becomes the active one without moving the view, so call `RevealActiveHitAsync` to scroll to it.
`NextHitAsync`, `PreviousHitAsync` and `GoToHitAsync` scroll to the hit they land on, when the
viewer has the `Stage` plugin. An empty text clears the search, so a find bar can pass on whatever is
typed.

When you want every match without touching that state, for an index or an export, use
<xref:EmbedPDF.SearchCapability.FindAllAsync*>. Here `search` is the capability from above:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Text.cs#find-all)]

`SearchAsync` returns when the scan ends. Its `Status` is `Complete`, `Superseded` when a newer search
replaced it, or `Cancelled`, and only with `Complete` is `HitCount` the document's whole count. A
search that fails throws.

A find bar that opens again can read all it shows from the capability:

| Read | What it gives |
|---|---|
| `GetQueryAsync` | The current search with its options, or `null` |
| `GetStatusAsync` | `Idle`, `Searching`, `Complete`, `Cancelled` or `Error` |
| `GetActiveHitIndexAsync` | The active hit's place for a "3 of 12", from 0, or `null` when none is active |
| `GetHitCountAsync` | How many hits so far, in the document or on one page |
| `GetErrorAsync` | Why the last search failed |

> [!NOTE]
> A hit's `Snippet`, the text around the match, needs the `doc.text.copy` permission. By default a
> document that forbids copying gives you hits without snippets. Pass `ContentInclusion.Always`
> and the same document throws `permission-denied` instead. Show the count and the place in a find bar
> then, not a list of empty rows.

### Search options

With nothing set, a search ignores letter case, accents and how words are spaced. Punctuation has to
match exactly. Many PDFs have a curly apostrophe where people type a straight one, so `don't` doesn't
find `don’t`, and a hyphen doesn't find a dash. Search for both forms if that matters. These are the members
of <xref:EmbedPDF.SearchQuery>, all off by default:

| Option | Off | On |
|---|---|---|
| `MatchCase` | `total` finds `Total` | Letter case has to match |
| `WholeWord` | `rate` finds `corporate` | The match has to be a word of its own |
| `MatchDiacritics` | `resume` finds `résumé` | Accents have to match |
| `IgnoreWhitespace` | Any run of spaces or line breaks counts as one space | Spaces don't count at all, so `net income` finds `netincome`, and `invoice` finds the `i n v o i c e` of a spaced heading or a scan |
| `Regex` | The text is what to find | The text is a pattern |

Because a line break counts as a space, a phrase is found when it wraps onto the next line. The
search also looks past soft hyphens and zero-width characters, and finds a word split by a hyphen at
the end of a line. A word with a hyphen of its own that breaks there, such as `well-known`, is found
only as `wellknown`.

### Search with a pattern

`pattern` is what your user typed:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Text.cs#search-regex)]

The syntax is JavaScript's, in Unicode mode, without backreferences and without lookahead or
lookbehind. `^` and `$` match at line breaks. A pattern can be 512 characters long, and a match of
no characters isn't a hit.

`MatchCase` and `WholeWord` work with a pattern. `MatchDiacritics` and `IgnoreWhitespace` don't,
and turning either on beside `Regex` is refused too. A pattern runs over the page's text as it is,
so write `\s+` where a phrase can wrap. There's no call that checks a pattern without searching.

### Show results and progress

To fill a results panel, ask for the pages that have hits:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Text.cs#hits-by-page)]

Hits arrive page by page while a search runs, and it takes a few pages at a time, so rendering and other
calls go on meanwhile. <xref:EmbedPDF.SearchCapability.GetProgressAsync*>
says how many pages are done, and `ObserveEvents` tells you when to redraw:

| Event | When | Carries |
|---|---|---|
| `Started` | A search begins, also the one that follows an edit | `Query` |
| `ProgressChanged` | A few more pages are done, or the count goes back for a new search | `PagesSearched`, `PageCount`, `HitCount` |
| `Completed` | Every page is done | `HitCount` |
| `Cancelled` | A search stopped before its end | `Reason`: `Superseded` by a newer one, `Cancelled`, or `Cleared` |
| `Failed` | A search failed | `Error` |
| `ActiveHitChanged` | Another hit is the active one, or none is | `Index`, `Hit` |

<xref:EmbedPDF.SearchCapability.CancelAsync*> stops the scan and keeps the hits it found, while
`ClearAsync` drops them. The search starts at the page the stage shows and wraps around, and
`GetHitsAsync` keeps that order. Pass `from` to start at another page.

You don't have to search again after an edit. When the document changes, yours or a collaborator's,
the current search runs again a quarter of a second after the changes stop, and its hits move with
the text. `RefreshAsync` does the same at once.

The engine never draws hits into a page's pixels. Your app fills the boxes, and the settings
suggest how. Here `page` is a page you're drawing, and `fill` is your own drawing call:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Text.cs#hit-colors)]

The suggestion is `#ffd500` for a hit and `#ff9632` for the active one, multiplied over the page so
the text stays readable. On a dark page or scan a multiplied color disappears: fill with a translucent
one there, without blending. The same settings hold where a hit lands when the view scrolls to it: 35%
of the way down, smoothly. Change either with
<xref:EmbedPDF.SearchCapability.UpdateSettingsAsync*>. The settings belong to the viewer, so they
apply to every document in it. This jumps to a hit instead of gliding, and for one call pass a
<xref:EmbedPDF.SearchRevealOptions> to the method that moves:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Text.cs#jump-to-hit)]

Your user can tap a hit to make it the active one. `tap` is the point in your viewport and `stage`
the document's <xref:EmbedPDF.StageCapability>:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Text.cs#tap-hit)]

The index counts in the list of every hit, so don't take it from the hits of one page. On a page with
turned text, test against each segment's `Quad` instead of its `Rect`.

Searching needs the `doc.text.search` permission, and
<xref:EmbedPDF.SearchCapability.CanSearchAsync*> says whether you have it. Pass `snippets: true`
to ask about snippets as well.

## Select text

Here `page` is the <xref:EmbedPDF.PageRef> of the page your user pointed at, and the point is in
page space:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Text.cs#selection)]

`GetRectsAsync` gives you the selection's rectangles on one page, in page space, to highlight.
Read the selected text with `ReadTextAsync`, which is empty when nothing is selected.

A point just beside a letter still counts as on it, up to about one and a half times the height of the
page's letters. Farther from any text, the calls at a point answer `false`. `IsOverTextAsync` is that
check by itself, for a text cursor under the mouse.

> [!IMPORTANT]
> Call <xref:EmbedPDF.SelectionCapability.EnsureLoadedAsync*> for a page before you ask what is at a
> point on it or where its boxes are. Until then `SelectWordAtAsync`, `SelectLineAtAsync` and
> `BeginGestureAtAsync` return `false` and the rectangles are empty, with no error.
>
> Before you mark a selection made from code, load every page it covers, before or after you select.
> That goes for `SelectAllAsync` too, with every page of the document. Go by the pages you selected:
> `GetSelectedPagesAsync` leaves out the ones that aren't loaded. Otherwise
> `CreateFromSelectionAsync` and the redaction capability's `MarkSelectionAsync` make no mark. Reading the
> text needs no loading.
>
> A page's text stays loaded until the page changes, so call it each time: a second call costs nothing.
> `IsLoadedAsync` says whether it's there.

`SelectLineAtAsync` takes a whole line, which is what a triple click usually does. The colors are
yours to draw: `GetSettingsAsync` has a `Color`, and `null` there means your own accent color. The
settings also have a color and a CSS shadow for the touch handles you draw, in `Handles`, and how far a
press moves before it selects, `DragThresholdPx`, 4 by default.

A search hit selects as a text range. Here `search` and `selection` are the two capabilities for
the same document:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Text.cs#select-hit)]

> [!TIP]
> For a find bar bound to your UI, <xref:EmbedPDF.Models.SearchModel> wraps the search capability
> with the text, the summary ("3 of 12") and the commands a view binds to. See
> [Binding the models to your UI](binding-models.md).

To read a hit's own text and leave the selection alone, read its range:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Text.cs#hit-text)]

### Read and keep the selection

| Read | What it gives |
|---|---|
| `HasSelectionAsync` | Whether text is selected, to enable a Copy or a Highlight button |
| `IsSelectingAsync` | Whether a drag is going on, to keep a menu away until it ends |
| `GetRangeAsync` | Where it starts and ends. Keep it, and `SelectAsync` with a `SelectionInput.Range` of it selects the same text again |
| `GetSnapshotAsync` | The `Range`, the first and last character as `Start` and `End`, the `Direction` your user dragged in, and the segments of each page as `Pages` |

`ClearAsync` drops the selection, also for someone who may not select, and so does selecting an empty
range. `ObserveEvents` raises `Changed`, with the `Range` and its `Pages`, for every step of a drag,
[`Committed`](#show-a-menu-beside-the-selection) with the `Range` at its end, and `Cleared` when the
selection goes away, also by a click beside the text.

### Select by dragging

`page` and `start` are where the pointer went down, `endPage` and `end` where it is now, both in
page space:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Text.cs#drag-select)]

The selection follows the order of the text, and it can run across pages. A move that isn't over
text leaves it as it was.

You seldom write this yourself. <xref:EmbedPDF.Models.TextSelectionModel> wraps it for a view, with
`DragBegan`, `DragChanged` and `DragEndedAsync`, and it loads each page's text and keeps the
rectangles to draw. In a reader that passes its pointer events to [the pointer
hub](plugins.md#the-pointer-hub), the default tool already selects text, with a double click for a
word and a triple click for a line, on a page whose [text is
loaded](viewing.md#with-stagereadermodel). `StageReaderModel` passes on the drags but [not the
double and triple clicks](viewing.md#with-stagereadermodel).

#### Handles on a touch screen

A finger selects a word first, with a long press, and then drags a handle at either end. The packages
draw no handles. Put yours at `Start` and `End` of `GetSnapshotAsync`: each has the page, the first
or last character's `Rect` and its [`Advance`](#turned-text-and-right-to-left-text). `moves` are the
points under the finger, in page space:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Text.cs#selection-handles)]

`ExtendToAsync` moves one end and leaves the other. The end that stays is where the selection began,
which can be either one, so the sample starts a new selection at the other handle first. Either
handle can be dragged past the other.

### Select from code

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Text.cs#select-from-code)]

Positions count the page's characters as the engine reads them, from 0. A range's `End` is one past
the last character, so from `new(page, 0)` to `new(page, 40)` is the characters 0 to 39. A
`SelectionInput.Span` takes a start and a count instead.

Positions aren't offsets into
the string `ReadTextAsync` returns, so don't cut that string with them. An emoji is one position and two
`char`s, a line break is two positions and one `char`, and a character without a Unicode text has a
position and adds nothing. A word split by a hyphen at the end of a line reads whole, while a selection
or a hit over it covers the hyphen. To get part of a page's
text, read a smaller range. The other way doesn't exist in the viewer either: when you search the
string yourself, you can't select or mark what you found. `TextGeometry` in [the engine
reader](engine-reader.md#coordinates-and-indexes), a separate package, converts both ways. To select across pages, pass a `SelectionInput.Range` with a start on
one page and an end on another.

No call gives the position at a point, the word around a position, or how many characters a page has. To
get a position, call `SelectWordAtAsync` at the point and read `GetRangeAsync`. For the box of one
character, select it and take the `Start` of `GetSnapshotAsync`. The engine reader has [every character's
box](engine-reader.md#coordinates-and-indexes).

### Show a menu beside the selection

`showMenu` and `hideMenu` are your own:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Text.cs#selection-menu)]

`Committed` is raised once, when a drag, a double click or a triple click ends. A selection made
from code raises only `Changed`. The anchor is the page where the selection ends and the rectangle
around the selected text there, in page space.
<xref:EmbedPDF.StageCapability.PageRectToViewportAsync*> turns it into a place in your view. Put the menu
above or below the rectangle, so it doesn't cover the text, inside the viewport, and clear of the touch
handles you draw.

To make the selection a highlight, underline or strikeout that stays in the file, see [Mark
text](annotations.md#mark-text).

### Turned text and right-to-left text

A rectangle is a poor fit for text that runs at an angle. `GetSegmentsAsync` gives a segment for
each line with a `Quad`, the four corners that follow the text, beside its `Rect`. Fill the quad
instead when a page can have turned text. A segment's `Advance` is `1` when its text reads left to
right and `-1` when it reads right to left, so you know which end a caret or a drag handle goes on.

## Read a page's text

You can read text without selecting it. `page` is a `PageRef`:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Text.cs#page-text)]

The user's selection stays as it was, and the page doesn't have to be loaded or on screen. For the
whole document, go page by page. `output` is any `TextWriter`:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Text.cs#document-text)]

`SelectAllAsync` and `ReadTextAsync` would give you the same text as one string, at the cost of
holding all of it and of replacing what the user had selected. The text is in the file's own
order, which for most files is reading order. Lines end in `\n`, never `\r\n`, and so do pages in a range
over several. A scanned page has no text until something recognizes
it, and reads as an empty string.

If you only read files and never show them, [the engine reader](engine-reader.md) does this with
less around it.

## Copy, and what a document allows

There's no clipboard call: read the text and give it to your framework's clipboard. Check first.
<xref:EmbedPDF.SelectionCapability.CanSelectAsync*> asks for `doc.text.select` and
<xref:EmbedPDF.SelectionCapability.CanCopyAsync*> for `doc.text.copy`. A document can allow
selecting and forbid copying, and then `ReadTextAsync` throws `permission-denied`. Without
`doc.text.select` the select calls throw it too, while `BeginGestureAtAsync` only returns `false`.

> [!IMPORTANT]
> These checks keep your app honest about what the document's author allowed. They don't protect
> the text: anyone who has the file's bytes can read it with another tool.
