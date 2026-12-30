# Viewing

The `Stage` plugin lays out a document's pages and decides which ones show and where: scrolling,
zoom, page turns and layout. It has no view of its own. Your app reports the viewport's size and
what the pointer does, and draws the pages where the stage puts them.

`Stage` needs nothing else to lay pages out. Install `Render` to draw them, and `Interaction` for
the tools. `StageConfig` holds the settings every document in the viewer starts with:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Viewing.cs#install)]

In the examples below, `viewer` is a started <xref:EmbedPDF.PdfViewer>, `document` an open
<xref:EmbedPDF.DocumentInfo>, and `stage` the document's <xref:EmbedPDF.StageCapability>. If you
bind to <xref:EmbedPDF.Models.StageReaderModel>, it already does what "Report the viewport"
describes and takes your drags, pinches and pointer events. Its `Stage` property gives you the
capability for the rest, the wheel included. See
[Show the pages](binding-models.md#show-the-pages) and
[what the model leaves to you](#with-stagereadermodel).

## Report the viewport

`width` and `height` are your view's size in your framework's units, and `pixelRatio` is the number
of device pixels in one unit:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Viewing.cs#viewport)]

Nothing is laid out until the stage has a size. A page you go to before then is remembered, and the
document opens there. With the `Continuous` flow in a `Vertical` or `Horizontal` layout, the list
also holds up to two pages, or two spreads, on each side of the viewport, for you to prepare: their
`VisibleRect` is empty. A grid and the `Paged` flow list what they show, the other page of a spread
that's partly in view, and in a grid sometimes pages just beside the view. `ScreenX` and `ScreenY`
are the page's top left in the viewport.

These are all the pages you ever draw, so showing a thousand pages costs no more than showing ten. Drop
your view of a page that leaves the list. `IsPageVisibleAsync` answers for one page, and is `true` for
the ones kept ready too, so check `VisibleRect` for what a person sees. `GetPageFrameAsync` gives a
page's place in the layout on screen or not, but in a `Paged` view only for a page it shows, and
`GetViewportSizeAsync` the size you reported last.

`ObserveEvents` tells you when to draw again: `CameraChanged` on every frame of a scroll or a zoom,
and `MotionEnded` when an animation or a glide comes to rest. A wheel or a plain drag ends without
one, so start expensive work, such as a sharp render, after a short pause in `CameraChanged`.
`IsMovingAsync` says whether an animation or a glide runs, and `StopMotionAsync` stops it where it is.

| Event | Carries |
|---|---|
| `PageChanged` | `Page`, `PageIndex` and `PreviousPageIndex` |
| `ZoomChanged` | `Level`, `PreviousLevel` and `Mode` |
| `CameraChanged`, `MotionEnded` | `Camera`, the position and the zoom |
| `ViewportChanged` | The new `Size` you reported |
| `SettingsChanged` | All the `Settings` now, and in `Changed` the ones that differ. A responsive rule raises it too |

## Layout

Four settings decide the layout. Change them with
<xref:EmbedPDF.StageCapability.UpdateSettingsAsync*>, where a member you leave unset stays as it
is. The view stays on the page it was showing.

| Setting | Values | Default |
|---|---|---|
| `Flow` | `Continuous` scrolls through every page. `Paged` shows one at a time | `Continuous` |
| `Layout` | `Vertical`, `Horizontal` or `Grid`. `Paged` ignores it | `Vertical` |
| `Spread` | `None`, `Odd` for pairs from page 1, `Even` for a cover and then pairs | `None` |
| `Sizing` | `Intrinsic` keeps pages in proportion. `Uniform` draws them all at one width, or at one height when `Layout` is `Horizontal` | `Intrinsic` |

The combinations people usually ask for:

| To show | Set |
|---|---|
| One page at a time | `Flow` to `Paged`, `Zoom` to `FitPage` |
| Two pages side by side, scrolling | `Spread` to `Odd` |
| A book with a cover | `Flow` to `Paged`, `Spread` to `Even` |
| An overview grid | `Layout` to `Grid`, `Columns` to `Auto`, `Zoom` to a `PageWidth` |

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Viewing.cs#layouts)]

`Columns` applies to a grid: `Square`, the default, makes it about as wide as it is tall, `Count`
fixes the number, and `Auto` fits as many as the viewport holds. For a file that reads right to
left, set `Direction` to `Rtl`: spreads, horizontal layouts and grids run from the right.

In a paged view, a drag that pushes 60 units past the page's edge turns the page, and so does a
fast flick. Only a gesture that starts at that edge turns: zoomed in, the first drag stops at the
edge and the next one turns the page. One gesture turns one page. A push sideways turns too, the other
way round with `Rtl`. Forward lands at the top of the next page and back at the bottom of the one
before. Set `TurnGestures` to `false` to
leave turning to your buttons.

For a presentation, show each page whole and in the middle. `FitAlign` is at the center already:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Viewing.cs#presentation)]

`WheelByAsync` turns pages the same way, once for each push of the wheel, and a pause of 200 ms ends
a push. So don't add page turning of your own to the wheel. `TurnGestures` turns this off too.

### Spacing

| Setting | What it is | Default |
|---|---|---|
| `Padding` | Space around the pages, in viewport units, the same on all four sides | `24` |
| `Gap` | Space between pages. `World` grows with the zoom, `Px` doesn't | `World(16)` |
| `PageFrame` | Room beside each page for something you draw, such as a page number | None |
| `Bounded` | Whether scrolling stops at the edges of the content | `true` |

The fits keep `Padding` free around the page. With `Bounded` off your user can scroll the pages out of
sight, so offer `ResetViewAsync`, which goes to page 1 and keeps the zoom mode.

A bar of yours that floats over the pages covers the end of the last one. Raise `Padding` by the
bar's height so your user can scroll clear of it, at the cost of the same space on the other three
sides. Or report a viewport that ends where the bar begins.

To hide such a bar while someone reads, show it when the camera moves and hide it after a pause. `Pause`
is a small timer of your own, and `barHasFocus` is whether the keyboard is in the bar:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Viewing.cs#pause)]

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Viewing.cs#quiet-bar)]

`PageFrame` is in viewport units and stays the same at every zoom, so a label keeps its size. The room
counts as part of the page: a fit leaves space for it, and going to a page shows it. It lies outside
the page's box, which starts at `ScreenX` and `ScreenY` and is `Transform.ViewWidth` by `ViewHeight`.
This puts a number under every page, where `drawText` is your own drawing call:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Viewing.cs#page-numbers)]

### Alignment

| Setting | Decides | Default |
|---|---|---|
| `FitAlign` | Where pages smaller than the viewport sit | Center |
| `ArrivalAlign` | Which part of a page shows when you go to it | Its start |
| `ZoomAlign` | The point that stays put when a button changes the zoom | Center |
| `AnchorAlign` | The point that stays put when the viewport or the layout changes | Start |

Each has an `X` and a `Y`: the start, the center or the end, and in all but `FitAlign` also a fraction
from 0 to 1. `ArrivalAlign` can leave an axis alone too, with `StageArrivalAlignValue.Keep`, so someone
who reads the left column stays in it. To set it for one move, pass it in the
<xref:EmbedPDF.StageGoToOptions>, beside `Behavior` and `Viewpoint`:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Viewing.cs#keep-column)]

### Narrow and wide windows

A responsive rule applies settings while the viewport's size matches it. The stage comes with one,
`compact`, which takes the padding down to 4 at 600 units wide or less. Your own list replaces it,
so repeat it if you want to keep it:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Viewing.cs#responsive)]

A rule can ask for `MinWidth`, `MaxWidth`, `MinHeight`, `MaxHeight` and `Orientation`, and matches
when all the ones you set do. The limits themselves are included, and a square viewport is
`Portrait`. For any other condition, call `UpdateSettingsAsync` yourself.

When two rules that match set the same thing, the later one wins. A matching rule also wins over
`UpdateSettingsAsync` on the settings it names, and over `FitWidthAsync` and the other fits when it
names `Zoom`. A rule acts when the viewport starts or stops matching it, not on every resize, so a
zoom your user pinches to stays until then. `GetSettingsAsync` returns what's in force. To
have rules from the start, put them in `StageConfig.Responsive`; an empty list is no rules.

Your own panels can follow the same limit. Give the rule a `Name`, and on
`StageEvent.ViewportChanged` ask `MatchesRuleAsync("wide")`, or `GetActiveRulesAsync` for every name
that matches, to choose between a side panel and a sheet. Lay that side panel over the pages. One
that takes its width from them makes the viewport narrower, which can end the match and start it
again, over and over.

There's no way to lock a setting against your own code or a user's command. If a layout is fixed
in your app, don't show the controls that change it.

## Zoom

`pointer` is a point in the viewport:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Viewing.cs#zoom)]

The buttons step through 5, 10, 15, 20, 25, 33.3, 50, 66.7, 75, 100, 125, 150, 200, 300, 400, 600,
800, 1200, 1600, 2400, 3200, 4800 and 6400%, and skip a step within 5% of the zoom you have. The list
is fixed. For steps of your own use `ZoomByAsync`. `CanZoomOutAsync` is the check for the minus button.

`FitWidthAsync`, `FitPageAsync`, `FitAllAsync` and `FitAutomaticAsync` are modes, not one-time
moves: they hold until something sets a level. In a `Paged` view they fit the page or spread it shows,
and in a scroll of mixed sizes the largest one. `FitAllAsync` fits everything the layout holds, so in a
scroll that's every page at once. Automatic, the default, fits the width but doesn't
enlarge a page past its real size. `DoubleTapZoomAsync` is the double tap a phone reader has. It
steps through the automatic zoom, the page's full width where that is larger, and 2.5 times the
automatic zoom, and then starts over.

`ZoomToAsync` takes a mode as well as a level, so one menu can hold both. `addItem` is your own, and
gets the text, whether it's the current choice, and what a click does:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Viewing.cs#zoom-menu)]

`MinZoom` and `MaxZoom` limit the level. They default to `0.05` and `64`, which are also the
furthest they go. [A zoom box](#zoom-to-a-box) ignores both and stops only at those two. A high
maximum costs memory only if you render whole pages at that zoom; see [Zoom in
far](rendering.md#zoom-in-far).

What 100% looks like depends on `ViewUnitsPerPoint`, the number of your viewport units in one PDF
point at a zoom of 1. The default is `96.0 / 72`, which shows a page at its printed size in a
framework with 96 units to the inch. For any other, set your framework's units per inch divided by
72.

`ZoomSpec.PageWidth` and `PageHeight` are a page's size on screen in viewport units, so
`PageWidth(160)` draws pages, or a whole spread, 160 units wide. With pages of different sizes in
one scroll or grid, that's the widest one, and the others are smaller in proportion. In a `Vertical`
layout or a grid without a `Spread`, set `Sizing` to `Uniform` to make them all that wide.

### Zoom to a box

The zoom tool, `ToolId.Zoom`, is for drawing a box and zooming into it. Making it the active tool
isn't enough, with `StageReaderModel` either: while it's active, report the drag to the stage
yourself, in viewport units. `drawBox` is your own drawing call:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Viewing.cs#zoom-box)]

With `EndZoomDragAsync(zoomOut: true)`, for a held modifier key, a click without a box zooms one
step out. A box zooms in either way: it's made as large as fits, in the middle of the view, and the move
glides or jumps as `ScrollBehavior` says. On a touch screen, let one finger draw the box and keep two
for scrolling and zooming.

The `ZoomBox` setting suggests the box's colors, where `null` means your accent color: an edge in it,
and a fill of it at 8%. A look you set replaces the whole one, so a `Fill` or `Stroke` you leave out
follows the accent again.

## Move through the pages

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Viewing.cs#navigate)]

An index past the end goes to the last page, and a negative one throws `invalid-input`. With a
spread, next and previous move a whole spread while it fits in the viewport, and one page when
you're zoomed in further. `CanGoNextAsync` and `CanGoPreviousAsync` count the same way, so the last two
pages side by side have no next one. Moves are animated unless you pass `StageScrollBehavior.Instant` or set
`ScrollBehavior`; honor the system's reduced-motion setting there. Two moves don't follow it:
`DoubleTapZoomAsync` always animates, and going to a search hit follows the `Reveal` setting of
<xref:EmbedPDF.SearchCapability.UpdateSettingsAsync*>.

To show one place on a page, such as a comment, reveal it. `area` is a rectangle in page space:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Viewing.cs#reveal)]

With only a page, `RevealAsync` scrolls as little as it takes to show the whole page, and does nothing
when all of it is in view. That suits a strip that follows the reader. A page taller than the viewport
goes to its top, and in a `Paged` view the call goes to the page. Pick the zoom by what you show: `FitWidth` for a passage, `Fit` for a tall box,
`FitHeight` for a whole column, `Level` for a zoom of your choice, and `Keep` for something small, such
as a word. An anchor can also be a word: `Start`, `Center`, `End`, or `Keep` to scroll only as far as
needed.

This is a list of places beside the pages, with the chosen one marked. `mark` draws your frame over the
page, as [the overlay](#pointer-touch-and-wheel) does:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Viewing.cs#places)]

Reveal from the click, not from a change of the choice, or a second click on the same place does
nothing.

A PDF describes a place as a destination, which is what outline entries and links hold.
<xref:EmbedPDF.StageCapability.GoToDestinationAsync*> takes any kind of them, in page space (a
destination another tool gave you is in [the file's own numbers](concepts.md#the-files-own-numbers)):

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Viewing.cs#destination)]

The kinds are `Xyz` for a point, `Fit`, `FitH` and `FitV` for a page or its width or height from a
place, and `FitR` for a rectangle. PDF has three more, `FitB`, `FitBH` and `FitBV`, for the page's
content, and the stage treats those as `Fit`, `FitH` and `FitV`. A contents list of your own can mix
them, for a document whose pages you know:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Viewing.cs#contents)]

### Show the current page

`setLabel` puts text in your page box:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Viewing.cs#page-label)]

After a scroll, the current page is the one nearest the middle of the viewport, not the topmost.
After you go to a page, it's that page. It changes while the pages still scroll, not only at the end. In
a spread it can be either of the pair, and
`GetCurrentItemPagesAsync` has both. `GetCurrentPagesAsync` has both only while the spread fits, and
the one you're on when you're zoomed in, which suits a label such as "4-5 of 12".
`GetCurrentPageAsync` gives the page's ref, which the page and annotation calls take, or `null` before
there are pages. If your app adds or removes pages, read the count again on
<xref:EmbedPDF.DocumentEvent.PagesChanged> too: the stage raises no `PageChanged` for that. When the
last pages go, the position can stay past the end until the next scroll, so don't show one above the
count. `ZoomChanged` is the event for a zoom box. A model bound to your UI has the same page as
`StageReaderModel.PageIndex`.

For a field that takes a page number, and both pages of a spread, `typed` is what your user entered:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Viewing.cs#page-field)]

To count which pages people view, wait a moment, so a page that only scrolls past doesn't count. `Pause`
is [the timer from above](#spacing), and `viewed` your counter:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Viewing.cs#count-views)]

Some files name their pages "iv" or "A-1". The viewer packages don't have those labels, only the
position. [The engine reader](engine-reader.md) reads them, as `PageInfo.Label`.

### Screen readers

The packages give you pictures of the pages, which say nothing to a screen reader. Give your page
area an accessible name, announce the page on `PageChanged`, and offer the page's text, [read without
selecting it](text.md#read-a-pages-text), as the accessible text. That read needs `doc.text.copy`, so
a document that forbids copying has no text to offer.

### Keyboard

The stage has standard commands with shortcuts, such as the left and right arrow keys to turn pages,
Home, End, and Ctrl or Cmd with plus and minus. The up and down arrows are yours to handle. Install
them with `StandardCommandList.Stage` and pass key presses to them; see [Handle the
keyboard](commands-and-panels.md#handle-the-keyboard).

## Rotate the view

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Viewing.cs#rotate)]

This turns every page on screen and never touches the file. The stage only reports the turn: draw
each page's picture turned by its `Transform.Rotation` degrees clockwise, which holds the page's own
rotation as well. `RotateViewByAsync` turns one quarter
at a time: `90` is clockwise and `-90` counterclockwise. `GetViewRotationAsync` reads the turn, and
`ViewRotation` in the stage's settings opens every document turned. To turn a page in the file, see
[Edit pages](document-structure.md#edit-pages).

## Pointer, touch and wheel

`pointer` is a point in the viewport:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Viewing.cs#pointer)]

To place something over a page, such as a comment's marker or [a menu beside an
annotation](annotations.md#show-a-menu-beside-an-annotation), `PageRectToViewportAsync` maps a
rectangle. What it returns includes the page's turn and the view's, so your marker needs none of its
own. The answers hold until the next camera change.

In a scroll these two answer for every page, with a place outside the viewport for one that's far away. In
a `Paged` view they give `null` for a page that isn't shown. `ViewportToPageAsync` maps a point the
other way onto a page you name, and gives `null` for any page that isn't in the list of visible ones.

To draw something of your own on every page, map it again each time the camera moves. `boxes` are
rectangles in page space, and `draw` replaces what you drew before:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Viewing.cs#overlay)]

For a wheel or a trackpad, `deltaX` and `deltaY` are viewport units and `zooms` is whether your
user holds the zoom key:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Viewing.cs#wheel)]

The sign is the same as for `PanBy`, how far the pages move, so scrolling down is negative. Many
frameworks report the opposite sign. When the call answers `false`, let the event go on to the
scroll view around yours. Set `ScrollChaining` to `false` to keep every wheel event.

The push that reaches the end is kept to its last event, and only the next one answers `false`. So does a
sideways wheel when the pages have no room to that side. A `Paged` view turns its pages first. Keep a
finger that goes down on the pages with them until it lifts: don't pass its drag on to a scroll view
around them.

A finger drags the pages between a begin and an end. `deltas` are its moves and `velocity` its
speed when it lifts:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Viewing.cs#drag)]

A pinch is the same bracket around `ZoomAround`, with the change in scale since the last event. To let
two fingers move the pages as well, also call `PanBy` with the movement of the point between them.
`PanBy` and `ZoomAround` return at once and report a failure through
<xref:EmbedPDF.PdfViewer.ObserveReportedErrors*>.

### With StageReaderModel

What to report depends on what your user points with:

- **A mouse.** Set `IsPanEnabled` to `false` and send `PointerDown`, `PointerMoved` and `PointerUp`
  for every drag and click, whichever tool is active, and `PointerMoved` also while no button is
  down. The default tool then selects text and annotations. Send the wheel to
  `Stage.WheelByAsync`, because the model has no member for it.
- **A finger.** Send drags to `DragChangedAsync` and `DragEndedAsync`, which scroll, and taps to
  `Tapped`. While a tool that draws is active, send the pointer calls instead, and keep two fingers
  for scrolling and zooming. `ForwardsDrags` alone doesn't tell you: it's `true` for every tool but
  the default one, also for those that only want a tap.
  [On a touch screen](drawing-tools.md#on-a-touch-screen) shows how to ask.

> [!IMPORTANT]
> A press selects or marks text only on a page whose text is loaded, and otherwise does nothing, with
> no error. The hub starts loading a page when the mouse moves over it, which a finger never does and
> a quick press can come before. So call <xref:EmbedPDF.SelectionCapability.EnsureLoadedAsync*> for
> each page as it comes into `VisiblePages`.

`PanBeginsOnMovement` waits for a drag to move before it stops a glide. When the system takes a
gesture away, call `PointerCancelled` so the tool doesn't stay pressed.

> [!IMPORTANT]
> The model can't send a double-click, because `PointerInput` has no click count. Through it, a
> double-click doesn't select a word, finish a polygon or open a text box. Send your pointer events
> [to the hub yourself](drawing-tools.md#forward-the-pointer) with `ClickCount` set to 2, or give
> your user a button that calls `FinishCreationDraftAsync` or `BeginTextEditAsync`.

The hand tool, `ToolId.Pan`, scrolls with a drag only after
<xref:EmbedPDF.StageCapability.RegisterScrollHandlerAsync*>. With `ReaderFeatures.Tools` on,
`PdfReaderModel` makes that call for you.
If you create the `StageReaderModel`, or have a view of your own, make it once per document and keep
the registration for as long as the tool should work.

### Settings your view reads

The `Interaction`, `PanFallback` and `ZoomGestures` settings are for your view to read. The stage
stores them and changes nothing itself, so a view that wants no pinch checks `ZoomGestures` and
doesn't report the pinch. When `Interaction` is `false`, don't send the pointer to the tools. That
suits a view that should only scroll, where a drag then neither selects nor draws. When `PanFallback`
is `false`, a drag that starts beside the pages shouldn't scroll while another tool is active: pass
the setting to `RegisterScrollHandlerAsync` as `panFallback`.

### Scrollbars

No scrollbar comes with the packages. Build one from the scroll metrics. `trackHeight` is the
length of your track and `top` where the user dragged the thumb:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Viewing.cs#scrollbar)]

Hide it when `ScrollableY` is `false`. In a long document this thumb gets too small to grab, so give it a
smallest height and take the difference off the track. A press in the track beside it moves one screen:
`ScrollBy` with a `Top` of plus or minus `ClientHeight`. `ScrollBy` and `ScrollToAsync` jump unless you
pass `Smooth`. To fade the bar out, wait for [a pause](#spacing) in `CameraChanged`.

## Restore a reading position

A <xref:EmbedPDF.StageViewpoint> is the place on the page and the zoom. Its types have no JSON
form, so keep what you need in a type of your own:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Viewing.cs#place-type)]

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Viewing.cs#save-place)]

Save it when the reader closes, or after a pause in `CameraChanged`. To restore, `place` is the
record you saved for this file:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Viewing.cs#restore-place)]

Call it before you report the first viewport size and the document opens there, with no jump from
page 1. The position is a fraction of the page as it's turned on screen, so it suits a window of any
size but only the same turn. If your user can turn the view, save `GetViewRotationAsync` too, and set
it with `SetViewRotationAsync` before you restore the place.

`GetCameraAsync` and `SetCamera` read and set the exact position and zoom. They depend on the window's
size, so don't store them.

`GetViewStateAsync` and `ApplyViewStateAsync` carry every setting as well, to move a view within
one run of your app. The [responsive rules](#narrow-and-wide-windows) apply on top of it, so a rule that
matches now can win over the zoom you stored. For a rule that applies to every file, such as opening at the last page,
<xref:EmbedPDF.StageCapability.ProvideInitialViewAsync*> asks your provider when the document is
first placed. The provider runs on the viewer's own thread, so it must answer from what it already
has and never wait for the viewer.

## A quiet reader

For an app that only shows documents, start with the settings. This one allows reading, searching and
copying, shows two pages side by side, and one on a narrow window:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Viewing.cs#quiet-reader)]

Draw the pages and one small bar over them, with [the current page](#show-the-current-page), [two
zoom buttons](#zoom) and [a find bar](binding-models.md#bind-a-find-bar). Nothing here can change the
document, so you need no save button and no question before closing.

## Two views of one document

A document has one stage in a viewer. For a strip of thumbnails beside the pages, use
<xref:EmbedPDF.Models.ThumbnailModel>, which has no stage of its own. For two views that scroll
apart, open the file twice. That costs the file's memory twice, and an edit in one isn't in the
other.
