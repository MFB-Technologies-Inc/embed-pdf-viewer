# Viewing pages

Arrange pages on the stage, move and zoom through them, and pin your own views to what they show.

The stage is the scrolling surface a reader shows pages on. It keeps the layout, the zoom and the
current page, and `StageReaderView` and `PDFReaderView` in `EmbedPDFUI` draw it. Reach it with
``PDFViewer/stage(for:)``, or as `session.reader.stage` from a `PDFReaderModel` session.

For screens that open a file, give the screen `.id(url)` as in <doc:GettingStarted>.

## Arrange the pages

Four settings decide the arrangement, and a fifth the zoom that suits it:

@Snippet(path: "EmbedPDF/Snippets/ViewingPages/ArrangePages", slice: "arrangements")

| Setting | Default | Choices |
| --- | --- | --- |
| `flow` | `.continuous` | `.continuous` scrolls through every page, `.paged` shows one page or spread at a time |
| `layout` | `.vertical` | `.vertical`, `.horizontal` or `.grid`. No effect when paged |
| `spread` | `.none` | `.odd` pairs pages 1 and 2, `.even` keeps the cover alone and pairs 2 and 3 |
| `columns` | `.square` | For a grid: `.square`, `.auto` for as many as fit, or `.count(count:)` |
| `sizing` | `.intrinsic` | `.intrinsic` keeps true sizes. `.uniform` gives pages or spreads the same width in a vertical list or grid and the same height in a horizontal list. In paged flow `sizing` has no effect |

> Note: Write `StageSpreadMode.none` in full. In a patch a bare `.none` is Swift's
> `Optional.none`, which leaves the setting as it was.

Set them at launch with `StageConfig(settings:)`, or later with
``StageCapability/updateSettings(_:)``, which changes only what the patch names.
``StageCapability/resetSettings()`` goes back to the launch values. A change of layout, spread or flow keeps the reader
on the page it was showing.

Keep one `MenuChanges` per reader. Pass it as `changes` alongside `session.reader` to both menus
to disable both while a change runs. Show `changes.failure` beside the menus if a change fails.

@Snippet(path: "EmbedPDF/Snippets/ViewingPages/ViewMenus", slice: "choice")

A menu for these marks the current choice from ``StageCapability/settings()``, and reads it again when a setting changes:

@Snippet(path: "EmbedPDF/Snippets/ViewingPages/ViewMenus", slice: "layout")

The reader draws the visible pages and nearby pages. The stage still keeps layout information
for the document.

### One page at a time

In `.paged` flow, push 60 view points past an edge or flick quickly to turn one page or spread. On a page
zoomed past the view, the swipe has to start at the edge; otherwise it scrolls. Turning back lands
at the end of the previous page. A sideways swipe turns the page as an up or down one does, and so does a wheel or
trackpad scroll past the edge on the Mac. Set `turnGestures` to `false` to leave turning to your buttons.

For a presentation, show each page whole and keep everything centered:

@Snippet(path: "EmbedPDF/Snippets/ViewingPages/ArrangePages", slice: "presentation")

### Spacing

`padding` is the space around all the pages, 24 view points by default, and it's one number for
all four sides. `gap` is the space between pages. `.world(units:)` grows with the zoom, `.px(px:)`
doesn't, and the default is `.world(units: 16)`. A fit keeps the padding free around the page.

Controls that float over the pages need room, or they cover the first and last lines. Raise `padding` to the height
of the bar. At 600 points wide or less the default `compact` rule sets it back to 4, so also pass `responsive: []`, or a rule
of your own with the padding you need. The sides get the same space, which costs width on a phone, so a bar beside the reader is often better.

`pageFrame` keeps room around each page for a label, in view points that don't grow with the zoom. The room counts as
part of the page, so a fit leaves space for it, and going to a page shows its label:

@Snippet(path: "EmbedPDF/Snippets/ViewingPages/PageControls", slice: "numbers")

Reserve a bottom inset with `pageFrame`. To place a button there, try an `.overlay` on the whole
`StageReaderView`, below `page.screenY + page.transform.viewHeight`. The reader asks
`overlayTakesTap` about points inside a page only. Test the button and the reader's gestures
together on each device you support.

### Move past the pages

`bounded` keeps the view on the pages. Set it to `false` and the user can move past them in any direction, as on an
endless canvas. The cost is that they can lose the pages, so give them a way back, such as
``StageCapability/resetView()``. Going to a page still lands where it does otherwise.

With `bounded` on, a drag in the package's reader still stretches a little past the end and springs back. A view of your own gets the same
with ``StageCapability/beginGesture(elastic:)`` set to `true`, and ``StageCapability/endGesture()`` when the finger lifts.

### Rules for narrow and wide views

A `StageResponsiveRule` applies settings while the stage's view matches a size or an orientation.
It measures the view, not the device, so an iPad app in a narrow split gets the narrow rule:

@Snippet(path: "EmbedPDF/Snippets/ViewingPages/ArrangePages", slice: "reader")

Later rules win over earlier ones, and a matching rule wins over
``StageCapability/updateSettings(_:)`` for the settings it names. Leave out `responsive` and you
get one rule, `compact`, which drops the padding to 4 at 600 points wide or less. Pass `[]` for
none. ``StageCapability/activeRules()`` lists the rules that match now, and ``StageCapability/matchesRule(_:)`` asks about one
by name. Your own layout can follow the same rule:

@Snippet(path: "EmbedPDF/Snippets/ViewingPages/FollowTheView", slice: "rule")

A `StageBoxQuery` can test `minWidth`, `maxWidth`, `minHeight`, `maxHeight` and `orientation`, and every
one you set has to match. The bounds include their endpoints. A square counts as portrait.
A rule can't be a function of yours. For anything else, watch `.viewportChanged`
and call ``StageCapability/updateSettings(_:)``, or replace the rules with
``StageCapability/setResponsiveRules(_:)``, which applies the new ones at once.

A rule acts when the view starts or stops matching it, not on every resize, so a zoom the reader picked
in between stays. While a rule that names `zoom` matches, though, ``StageCapability/fitWidth()`` and the
other fit calls give you the rule's zoom, and theirs applies once the rule stops matching.

The Swift API can't lock a setting against later changes. If the user shouldn't change one, don't
offer the control.

### Right-to-left documents

Set `direction` to `.rtl` and spreads and horizontal layouts run from right to left, as do the
swipes that turn a page. In a three-column grid, a full row that read 1, 2, 3 from the left
now reads 3, 2, 1. The file's own reading direction isn't applied for you. Nor do the
standard arrow-key commands flip, so swap them yourself, as the keyboard sample below does.

## Zoom

``StageCapability/zoomTo(_:around:)`` sets a level, where 1 is 100%, or a `.spec(spec:)` as
below. For steps of your own, ``StageCapability/zoomBy(_:around:)`` multiplies the level.
`around` is the view point that stays put.

`minZoom` and `maxZoom` default to 0.05 and 64. The stage clamps both to that range. If the
minimum exceeds the maximum, the maximum wins. The limits apply to steps, pinches, destinations
and fits, so a fit can come out smaller or larger than the view.

Steps, fixed levels and fits take effect without animation, even with `scrollBehavior` set to
`.smooth`. A fit stays in effect across resizes and turns until the reader zooms. In continuous
flow with mixed sizes, width and page fits use the widest page or spread and, for height, the
tallest. Those can be different pages.

| Call | Fits |
| --- | --- |
| ``StageCapability/fitAutomatic()`` | The width, but never past 100%. The default |
| ``StageCapability/fitWidth()`` | The width |
| ``StageCapability/fitPage()`` | The whole page or spread |
| ``StageCapability/fitAll()`` | The whole layout in continuous flow. In paged flow, only the current page or spread |

The `zoom` setting takes the same modes as a `ZoomSpec`, so `StageConfig` can set the opening zoom. A spec can also be a
`.level(level:)`, or `.pageWidth(pageWidth:)` or `.pageHeight(pageHeight:)`: the size in view points of a page, or of a spread,
whatever the size of the view. In a continuous flow of several sizes it's the largest that gets it. For a grid of single pages,
pair `.pageWidth(pageWidth: 150)` with `sizing: .uniform` to give each page the same width.

``StageCapability/zoomLevel()`` and ``StageCapability/zoomMode()`` read them back.
``StageCapability/canZoomIn()`` and ``StageCapability/canZoomOut()`` are `false` at `maxZoom` and `minZoom`,
to disable your zoom buttons there, as the page controls further down do.

The zoom menu uses the same `choice` binding as the layout menu to mark the active level or fit.

@Snippet(path: "EmbedPDF/Snippets/ViewingPages/ViewMenus", slice: "zoom")

At 100% a PDF point takes 1.333 view points, the size a web browser shows. Set `viewUnitsPerPoint`
to 1 for one view point per PDF point. For a page as large as it prints, set it to your display's
view points per inch divided by 72. The package doesn't know the display's physical size, so you
supply that.

### Choose zoom steps

``StageCapability/zoomIn()`` and ``StageCapability/zoomOut()`` step through fixed levels from
5% to 6400%. The steps are 5, 10, 15, 20, 25, 33⅓, 50, 66⅔, 75, 100, 125, 150, 200, 300, 400,
600, 800, 1200, 1600, 2400, 3200, 4800 and 6400%. Zooming in picks the first level above the
current zoom times 1.05, so 98% goes to 125%. Zooming out picks the first below the current
zoom divided by 1.05.
Both calls use the `zoomAlign` point. The list is fixed. Use `zoomTo(_:around:)` for steps of
your own.

### Zoom into a box

To zoom into a box the user drags, call ``StageCapability/beginZoomDrag(at:)``,
``StageCapability/moveZoomDrag(to:)`` and ``StageCapability/endZoomDrag(zoomOut:)`` from a gesture of your own, with
points in the reader's view, and ``StageCapability/cancelZoomDrag()`` when it's interrupted.
A drag shorter than 4 view points on both axes zooms in one step around the point. Use
`endZoomDrag(zoomOut: true)` to step out instead, for example with Option held. The box grows
until it fits the view inside the padding, centered as far as the edge of the pages allows, and the move glides unless
`scrollBehavior` is `.instant`. A box ignores `minZoom` and `maxZoom` and stops only at 0.05 and 64, so a small one can zoom past your
limit. No view draws the box: read it with ``StageCapability/zoomBox()``, in view points, and draw it over
the reader. The `zoomBox` setting only stores a `fill` and a `stroke` for that drawing. Each is `nil` by default, which
means the accent for the dashed edge and the accent at 8% opacity for the fill. Set both together to
keep custom colors. Supplying just one resets the other.

For a separate zoom mode, place `ZoomBox(session:)` over the stage in the same frame. Give it the
drag instead of forwarding the same gesture to a tool. Remove it when the mode ends. The sample gives
each document its own view identity with `.id(ObjectIdentifier(session.reader))`.

@Snippet(path: "EmbedPDF/Snippets/ViewingPages/ZoomBox")

Use one zoom gesture at a time for a stage. Let its cancellation finish before starting another
gesture on that stage.

### Connect the zoom tool

The zoom tool (``ToolID/zoom``) doesn't make those calls by itself, so it does nothing as it comes. To make it work,
register a handler for tools that enable `zoom-box`, as the pin tool in <doc:PanelsAndToolbars> does for `pin`.
Send each sample's `viewport` point through one stream and make the calls from the task that reads it, so they stay
in order. A second finger pinches and cancels the drag, so call ``StageCapability/cancelZoomDrag()`` in the handler's
cancel. Skip a repeated tap, as that sample does, or one quick tap can zoom two steps. Also set the model's
`doubleTapZoom` to `.off` while the tool is active, or two quick taps run the reader's own double-tap zoom as well.

### Turn gestures off

`StageReaderModel` has the switches: `isPanEnabled` for dragging and `doubleTapZoom` for the double
tap. The reader's pinch has none. Setting `minZoom` and `maxZoom` to the same level holds the zoom
there, and it stops your zoom buttons too. The `interaction`, `zoomGestures` and `panFallback`
stage settings are stored but don't change what the reader views do.

The reader doesn't follow Reduce Motion on its own. When SwiftUI's
`accessibilityReduceMotion` is on, apply `StageSettingsPatch(scrollBehavior: .instant)` and
turn off double-tap zoom. The default double tap animates even with `.instant`.

### Inside a view that scrolls

On a Mac, a reader inside a `ScrollView` of yours hands a scroll on when the pages can't move that way: a
scroll that starts at the end of the document moves your view. One that reaches the end on the way stops there, and
the next one goes on. Set `scrollChaining` to `false` to keep every scroll over the reader in the reader. The setting
covers wheels and trackpads, which only the Mac reader listens to, so on iOS it changes nothing. There, a drag that
starts on the reader moves the pages and never the view around it, so leave room beside the reader to scroll by.

A sideways scroll goes on to your view too when the pages fit across. In `.paged` flow a scroll past the edge turns the
page first, and is handed on only when there's no page to turn to.

A view of your own sends its wheel events to ``StageCapability/wheelBy(dx:dy:timeMs:)``. When that answers `false`,
pass the event to the view around yours.

## Move through the pages

``StageCapability/nextPage(options:)``, ``StageCapability/previousPage(options:)``,
``StageCapability/goToFirstPage(options:)``, ``StageCapability/goToLastPage(options:)``,
``StageCapability/goToPageIndex(_:options:)`` and ``StageCapability/goToPage(_:options:)`` move the
stage. Next and previous step a whole spread when it fits the view. A ``PageRef`` that isn't
in the document does nothing. Both `goToPageIndex` and ``StageCapability/revealIndex(_:options:)``
take a zero-based index. Below zero or above `UInt32.max` they throw ``PDFError/Code/invalidInput``. Within
that range, an index past the end targets the last page. Check the current page list first
if a deletion or move could change what the index means.

You can make any of these moves as soon as the document is open. Before the first layout the last one waits,
and the document opens at that place, without a glide.

Use ``StageCapability/scrollTo(_:)`` for an absolute scroll offset and
``StageCapability/scrollBy(_:)`` for a relative one. A positive `top` in `scrollBy` scrolls down.
Both jump unless you pass `.smooth`.
With ``StageCapability/panBy(dx:dy:)`` and `wheelBy(dx:dy:timeMs:)`, the deltas describe the
pages' movement in view points. Positive moves them right or down. Use negative `dy` to read
further down.

``StageCapability/stopMotion()`` stops a glide or fling. ``StageCapability/resetView()`` returns
to the first page at the same zoom. ``StageCapability/camera()`` and ``StageCapability/setCamera(_:)``
read and set the exact position and zoom. The camera depends on the viewport size. Save a
``StageCapability/viewpoint()`` for a different window.

`panBy`, `scrollBy`, `setCamera` and ``StageCapability/zoomAround(_:factor:)`` return immediately.
Watch ``PDFViewer/observeReportedErrors()`` for failures and read the camera to check the result.
After the document closes these four calls do nothing and report no error.

Page navigation animates by default. Pass `StageGoToOptions(behavior: .instant)` for one jump, or set `scrollBehavior`
to `.instant` for all of them.

### Bring a place into view

@Snippet(path: "EmbedPDF/Snippets/ViewingPages/GoToAPlace")

Use ``StageCapability/reveal(_:options:)`` with a page reference or `revealIndex(_:options:)`
with its index. In continuous flow a bare reveal moves just enough to show the page and leaves
the current page alone until the next scroll. On an axis where the page is too large, it aligns
the left or top edge instead. In paged flow it goes to that page.

Pass a `rect` to make the page current and bring that spot into view. For each axis, choose
`.start`, `.center` or `.end`, as in `StageRevealAnchor(y: .word(word: .center))`, or use a
fraction as above. Use `.word(word: .keep)` to hold an axis still. Omit the axis to move only as far as
needed at the current zoom, or to center the target when you request a new zoom.

| `zoom` | Use it for |
| --- | --- |
| `.keep`, or none | Something small, such as a word. The reader's zoom stays |
| `.fitWidth` | A paragraph or a table: the rect spans the view |
| `.fitHeight` | A tall column |
| `.fit` | A figure that has to show whole |
| `.level(level:)` | A zoom of your choice |

A fit on a single word fills the view with it, so keep the zoom there.

A list beside the reader can go to a place and mark it on the page. Pass only places from the
open file, since page references can repeat in another file.

@Snippet(path: "EmbedPDF/Snippets/ViewingPages/PlacesBesideTheReader", slice: "places")

Each row calls `reveal` on every tap, so tapping the same row brings the spot back after a
scroll. Watching for selection changes alone misses that second tap.

``StageCapability/goToDestination(_:behavior:)`` takes a `StagePageDestination`, the form PDF links
and outlines use: `.xyz(page:x:y:zoom:)` for a point, `.fit(page:)`, `.fitH(page:y:)` and
`.fitR(page:x:y:width:height:)` for a fit. `.fitV(page:x:)` fits the page's height. `.fitB`, `.fitBh` and `.fitBv` name the
page's content in a PDF, and work here as `.fit`, `.fitH` and `.fitV`. A contents list can mix them:

@Snippet(path: "EmbedPDF/Snippets/ViewingPages/PlacesBesideTheReader", slice: "contents")

In `.xyz`, pass `nil` for `x` or `y` to keep that axis in place. A `nil` zoom keeps the current zoom.

### Save and restore a position

Wait for the view to settle before reading ``StageCapability/currentDestination()``. During a
glide you get a point along the way. The call returns an `.xyz` without a zoom, or `nil` before
placement or when it can't find a page. Store `pageObjectNumber`, `x` and `y` for that file.
Pass the destination back to `goToDestination(_:behavior:)` to return at the current zoom.
`RestoreAPosition` in the `EmbedPDFUI` reader guide also saves an explicit zoom level. It reopens
fit modes as automatic.

To put back everything, the layout and zoom settings included, read ``StageCapability/viewState()`` and pass
it to ``StageCapability/applyViewState(_:)``. That's for as long as your app runs, such as when a tab comes
back: the value isn't `Codable`. The responsive rules that match apply again on top of its settings.

To choose the destination, the stage maps the padded top-left corner of the view onto a page,
clamping the point to its edges. It picks the first page in index order from `visiblePages()`
whose bottom and right edges both extend past that corner. This can differ from the current page.

### Choose where a document opens

A provider picks the place before anything is drawn, so the reader never sees a jump:

@Snippet(path: "EmbedPDF/Snippets/ViewingPages/ChooseWhereDocumentsOpen")

The viewer asks when the document is first placed, the highest `priority` first, and a thrown error counts as
`nil`. The call blocks the viewer's thread, so never wait in it for the viewer or the network. `settings` in the answer replaces
every setting of the stage, which is why the sample passes the current ones. If you already asked
to go to a page before the stage had a size, your last request runs after the provider's view
is applied and decides where you land. In a `PDFReaderView` the stage may be
placed before you can register, so there restore a place with `goToPageIndex(_:options:)` as the `EmbedPDFUI`
reader guide shows.

### Where things land

| Setting | Default | Decides |
| --- | --- | --- |
| `arrivalAlign` | start, start | Which part of a page shows when you go to it. `.keep` on an axis leaves that axis where it was |
| `fitAlign` | center, center | Where pages sit when they're smaller than the view |
| `zoomAlign` | center, center | The point that holds still in a zoom without `around` |
| `anchorAlign` | start, start | The point the stage tries to keep fixed on a resize or layout change. Changing flow or fitting the whole layout places the current page again |

`StageGoToOptions(arrivalAlign:)` overrides the first for one call.

Each axis takes `.start`, `.center` or `.end`, and all but `fitAlign` also a fraction of the view. `arrivalAlign` holds at every zoom, so by default the top of a page
lands at the top of the view, below the padding. `.keep` on the x axis suits pages in columns: someone reading the left one stays there from
page to page.

## Rotate the view

Pass `90` to ``StageCapability/rotateViewBy(_:)`` for one clockwise turn or `-90` for one
counterclockwise turn. The standard `view:rotate-counterclockwise` command makes the latter
call for you. For an absolute angle, pass 0, 90, 180 or 270 to
``StageCapability/setViewRotation(_:)``. The file doesn't change, so a saved
copy opens the way it did before. ``StageCapability/viewRotation()`` reads the turn, and as the `viewRotation` setting in
`StageConfig` it opens every document turned. To turn a page in the file, see <doc:Pages>.

## Where a page is on screen

``StageCapability/visiblePages()`` has the pages on screen, each with its origin in the view (`screenX`, `screenY`)
and `visibleRect`, the part that shows, in page points. In a vertical or horizontal layout it also has up to two pages or spreads past
each edge, and ``StageCapability/isPageVisible(_:)`` is `true` for those too. A grid can include neighboring cells, and a grid or paged
view can include the other half of a spread. Check for a nonempty `visibleRect` in every layout.

``StageCapability/pageFrame(_:)`` says the same of any page, on screen or not. ``StageCapability/viewportSize()``
is the size of the view. ``StageCapability/page(at:)`` finds the page under a viewport point and
the point on that page, or returns `nil` in a gap.

``StageCapability/pageToViewport(_:_:)`` and ``StageCapability/pageRectToViewport(_:_:)`` can
give coordinates outside the viewport for a distant page in continuous flow. Convert again on
each `.cameraChanged`. In reverse, ``StageCapability/viewportToPage(_:_:)`` needs a page in
`visiblePages()` and can return a point beyond its edges. In paged flow only the current page
or spread has a frame to convert.

## Follow the page and the zoom

`StageReaderModel.pageIndex` is observable, which is all a page label needs. Stage events carry
the rest. Read the initial index from the model. Opening at index zero sends no
`.pageChanged`, while starting on a different page changes the index.

@Snippet(path: "EmbedPDF/Snippets/ViewingPages/PageControls", slice: "controls")

Bind `draft` to an optional string you keep with the reader. Give `PageNumberField` `.id(ObjectIdentifier(session.reader))`. While someone types, the field keeps their input and a separate label shows the current page. Choose Show current page to discard the input.

@Snippet(path: "EmbedPDF/Snippets/ViewingPages/PageControls", slice: "field")

If your app adds or removes pages while the reader is open, these controls need two more things: the count from
``StageCapability/pageCount()``, and another read when `viewer.documentEvents` sends `.pagesChanged`. After a deletion,
hide the label if the index is outside the new count. It can take another scroll to catch up.
See <doc:Pages>.

``StageCapability/currentPage()`` is the current page's ref, and `nil` in a document without pages. It's the page at the center of
the view, and it changes while a scroll is still moving, not once it stops. In a spread it's the page nearest the center, and the first
one when the spread sits in the middle. After a jump to a page, link
or search match, it's the page you went to, even when that's the second of its spread.
``StageCapability/currentItemPages()`` has both pages of the spread you're on, for a label such as "2-3 of 10".
``StageCapability/currentPages()``, the pages navigation steps past together, has both only while the spread fits
across the view, and the current page alone once you zoom in past that.

| Event | Arrives when |
| --- | --- |
| `.pageChanged` | The current page changes. It carries `page`, `pageIndex` and `previousPageIndex` |
| `.zoomChanged` | The level changes. It carries `level`, `previousLevel` and `mode` |
| `.cameraChanged` | Carries the new `camera` on each camera write, often many times a second |
| `.motionEnded` | Carries the final `camera` when a glide or fling settles. A new move can interrupt it without this event. ``StageCapability/isMoving()`` asks at any time |
| `.settingsChanged` | A setting changes, from code or a responsive rule, or the zoom mode does. Read ``StageCapability/zoomMode()`` then, not the mode in `.zoomChanged`. It carries all the `settings` now, and in `changed` the ones that differ |
| `.viewportChanged` | Carries the new `size` when the view resizes |

Put cheap work that follows the view on `.cameraChanged`, and costly work on `.motionEnded`. A wheel, or a drag that ends
without a fling, sends no `.motionEnded`, so also start the costly work after a short pause in `.cameraChanged`.

To count the pages people look at, wait a moment, so a page that only scrolls past doesn't count:

@Snippet(path: "EmbedPDF/Snippets/ViewingPages/FollowTheView", slice: "count")

### Hide a floating bar

Show a floating bar on movement and hide it after a pause. In this example, increment
`activity` on a tap or pointer movement and set `keepVisible` while a menu is open, someone is
typing or the bar has keyboard focus. The bar stays visible for VoiceOver.

Show the bar only for a ready session. It uses `.id(ObjectIdentifier(session.reader))` so a new
document starts a new subscription. Each camera change restarts the timer, including one from
the initial layout.

@Snippet(path: "EmbedPDF/Snippets/ViewingPages/ReadingBar")

### Draw a scrollbar or progress bar

The readers draw no scrollbar. Build one from ``StageCapability/scrollMetrics()``, which has the
offset, the content size and the view size, reading it on `.cameraChanged` and moving with
``StageCapability/scrollTo(_:)``. The thumb is to the track what `clientHeight` is to `scrollHeight`, but keep a
smallest size, or nobody can grab it in a long document. This one hides a moment after the last move, and a
press above or below the thumb moves by one view:

@Snippet(path: "EmbedPDF/Snippets/ViewingPages/Scrollbar")

To jump to a press on the track, subtract half the thumb length from the press position,
divide by the thumb's travel and clamp the fraction to 0 through 1. Multiply by the scroll
range and pass that offset to `scrollTo`. Skip the calculation when travel or range is zero
or negative.

For horizontal layouts or zoomed pages, check `scrollableX`. Use `scrollLeft` for the offset,
`scrollWidth - clientWidth` for the range and `StageScrollToOptions(left: target)` to move.
For a vertical progress bar, use `scrollTop / (scrollHeight - clientHeight)` when the range
is positive. For example, 200 points into 1,000 with 600 visible gives 50%. Clamp the fraction
during elastic scrolling and hide the bar when everything fits.

## A quiet reader

This reader shows facing pages with search, copy and zoom in one screen.
To prevent edits through its viewer, apply the reading scope from <doc:Permissions> to the
builder before calling `stage`. Leaving tools out only changes the interface.

@Snippet(path: "EmbedPDF/Snippets/ViewingPages/QuietReader")

`PDFReaderView` supplies the search bar. Add the previous and next buttons from `PageControls`
beside the label in `QuietBar`, keeping its copy and zoom buttons. To add a contents panel, install
`outline()` in the builder and follow <doc:Outline>. Place the panel or the thumbnail strip from
<doc:Rendering> beside the reader. For a night switch, apply
`preferredColorScheme(_:)` to the screen as in <doc:Theming>. The paper keeps its own colors.
See <doc:Text> for search and copy permissions.

## Keyboard

The readers bind no keys. Handle them in SwiftUI:

@Snippet(path: "EmbedPDF/Snippets/ViewingPages/PageControls", slice: "keys")

With the commands plugin and the standard stage commands installed, you can match keys to commands
instead. They come with the arrow keys, Home and End for pages, and Command-= and Command-- for
zoom. Pass each key press to ``CommandsCapability/matchStroke(_:isMac:inTextField:)`` and run the
command it returns. That's worth it when users can change their shortcuts; see <doc:Commands>.

## Pin views to an annotation

The readers' `pageOverlay` puts your views over each page, and `localRect(_:info:)` turns a
rectangle on the page into one in the overlay. Place a view with it on every update, and it stays
on its annotation through scrolling, zooming and rotation:

@Snippet(path: "EmbedPDF/Snippets/ViewingPages/PinToAnAnnotation", slice: "badge")

The sample's position comes from the document, so the badge moves when a drag of the annotation
ends, not during it.

There's no hook to draw an annotation yourself. Annotations show as the engine draws them, in the
page's image, and an overlay can only go on top. A page view of your own can leave them out of the image and draw them all from
``AnnotationCapability/list(_:)`` (<doc:Rendering>). What you draw shows only in your app: the saved file, other apps and
prints keep the annotation's own look. Give a drawing `allowsHitTesting(false)`, so people can still select, move and
delete the annotation under it.

A pinned view suits a check, a status or a count. For text or several buttons, show a card or a popover beside the
annotation. The overlay is built only for the pages on or near the screen, so hundreds of pins cost only the ones there.
To pick the stamps to pin something on, go by the stamp's own `name` in ``AnnotationInfo/fieldsJSON``, such as `Approved`, which
stays in the file.

### Pin a button

A tap on a button in the overlay also reaches the page, unless `overlayTakesTap` of a `StageReaderView` claims the place.
Claim it only while the pointer tool is active, so people can still edit with another tool.
Load the stamps in a task keyed by `ObjectIdentifier(session.reader)` and clear the list when
the reader changes.

@Snippet(path: "EmbedPDF/Snippets/ViewingPages/PinToAnAnnotation", slice: "button")

### Show a card on hover

@Snippet(path: "EmbedPDF/Snippets/ViewingPages/PinToAnAnnotation", slice: "hover")

This works with a pointer, on a Mac or an iPad with a trackpad. ``AnnotationCapability/events`` has
a `.hoverChanged` event, but the readers don't send pointer moves to the plugin, so it doesn't fire
for them. The hit test above needs no such event.

This card shows for stamps only, with the author's name and a button. It stays up while the pointer is on it, and closes a
moment after the pointer leaves:

@Snippet(path: "EmbedPDF/Snippets/ViewingPages/PinToAnAnnotation", slice: "author")

A card placed by the annotation's `rect` moves with the annotation after a move ends, when you read it again on
`.updated`.

## One stage per document

A document has one stage, so two reader views on it would share a zoom and a position. For a second
view beside the first, use thumbnails or `PageImageView` (<doc:Rendering>). For two independent
readers, open the file twice. Budget memory for two documents and their separate render caches.
Edits in one don't appear in the other.

## Without a reader view

The stage places nothing until it knows its size. A reader view tells it. In a test or a view of
your own, call ``StageCapability/setViewportSize(_:)`` first, and
``StageCapability/setDevicePixelRatio(_:)`` for sharp renders.
