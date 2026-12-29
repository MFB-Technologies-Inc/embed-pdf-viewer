# Viewing pages

Arrange pages on the stage, move and zoom through them, and pin your own views to what they show.

The stage is the scrolling surface a reader shows pages on. It keeps the layout, the zoom and the
current page, and `StageReaderView` and `PDFReaderView` in `EmbedPDFUI` draw it. Reach it with
``PDFViewer/stage(for:)``, or as `session.reader.stage` from a `PDFReaderModel` session.

## Arrange the pages

Four settings decide the arrangement, and a fifth the zoom that suits it:

@Snippet(path: "EmbedPDF/Snippets/ViewingPages/ArrangePages", slice: "arrangements")

| Setting | Default | Choices |
| --- | --- | --- |
| `flow` | `.continuous` | `.continuous` scrolls through every page, `.paged` shows one page or spread at a time |
| `layout` | `.vertical` | `.vertical`, `.horizontal` or `.grid`. No effect when paged |
| `spread` | `.none` | `.odd` pairs pages 1 and 2, `.even` keeps the cover alone and pairs 2 and 3 |
| `columns` | `.square` | For a grid: `.square`, `.auto` for as many as fit, or `.count(count:)` |
| `sizing` | `.intrinsic` | `.intrinsic` keeps true sizes, `.uniform` makes every page equally wide |

> Note: Write `StageSpreadMode.none` in full. In a patch a bare `.none` is Swift's
> `Optional.none`, which leaves the setting as it was.

Set them at launch with `StageConfig(settings:)`, or later with
``StageCapability/updateSettings(_:)``, which changes only what the patch names.
``StageCapability/resetSettings()`` goes back to the launch values. A change of layout, spread or flow keeps the reader
on the page it was showing.

A menu for these marks the current choice from ``StageCapability/settings()``, and reads it again when a setting changes:

@Snippet(path: "EmbedPDF/Snippets/ViewingPages/ViewMenus", slice: "layout")

Only the pages in view and the next few are drawn, so a document of 2,000 pages scrolls and costs about
as much as a short one.

### One page at a time

In `.paged` flow a swipe past the page's edge turns it, and one swipe turns one page. On a page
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
Nothing hides your controls while someone reads. Do that yourself: hide them on `.cameraChanged`, but not on
the one that comes as the document is first placed, and show them again on a tap.

`pageFrame` keeps room around each page for a label, in view points that don't grow with the zoom. The room counts as
part of the page, so a fit leaves space for it, and going to a page shows its label:

@Snippet(path: "EmbedPDF/Snippets/ViewingPages/PageControls", slice: "numbers")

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
one you set has to match. A rule can't be a function of yours. For anything else, watch `.viewportChanged`
and call ``StageCapability/updateSettings(_:)``, or replace the rules with
``StageCapability/setResponsiveRules(_:)``, which applies the new ones at once.

A rule acts when the view starts or stops matching it, not on every resize, so a zoom the reader picked
in between stays. While a rule that names `zoom` matches, though, ``StageCapability/fitWidth()`` and the
other fit calls give you the rule's zoom, and theirs applies once the rule stops matching.

The Swift API can't lock a setting against later changes. If the user shouldn't change one, don't
offer the control.

### Right-to-left documents

Set `direction` to `.rtl` and spreads and horizontal layouts run from right to left, as do the
swipes that turn a page. The file's own reading direction isn't applied for you. Nor do the
standard arrow-key commands flip, so swap them yourself, as the keyboard sample below does.

## Zoom

``StageCapability/zoomIn()`` and ``StageCapability/zoomOut()`` step through round levels, between
the `minZoom` and `maxZoom` settings (0.05 and 64): 5, 10, 15, 20, 25, 33, 50, 67, 75, 100, 125, 150, 200, 300, 400, 600
and 800%, and on to 6400%. You can't change the steps. ``StageCapability/zoomTo(_:around:)`` sets a
level, where 1 is 100%, or a `.spec(spec:)` as below, and ``StageCapability/zoomBy(_:around:)`` multiplies the level, for
steps of your own. `around` is the view point that stays put. The two step calls take none and hold the `zoomAlign` point.

`minZoom` and `maxZoom` hold for a pinch, a destination and the fits too, so a fit can come out smaller or larger than
the view.

The fit calls set a mode that keeps applying when the view is resized or turned, until the reader
zooms:

| Call | Fits |
| --- | --- |
| ``StageCapability/fitAutomatic()`` | The width, but never past 100%. The default |
| ``StageCapability/fitWidth()`` | The width |
| ``StageCapability/fitPage()`` | The whole page or spread |
| ``StageCapability/fitAll()`` | Every page |

The `zoom` setting takes the same modes as a `ZoomSpec`, so `StageConfig` can set the opening zoom. A spec can also be a
`.level(level:)`, or `.pageWidth(pageWidth:)` or `.pageHeight(pageHeight:)`: the size in view points of a page, or of a spread,
whatever the size of the view. In a continuous flow of several sizes it's the largest that gets it. That suits a grid of small pages.

``StageCapability/zoomLevel()`` and ``StageCapability/zoomMode()`` read them back.
``StageCapability/canZoomIn()`` and ``StageCapability/canZoomOut()`` are `false` at `maxZoom` and `minZoom`,
to disable your zoom buttons there, as the page controls further down do.

A zoom menu has levels and fits, and a check mark on the one in force:

@Snippet(path: "EmbedPDF/Snippets/ViewingPages/ViewMenus", slice: "zoom")

At 100% a PDF point takes 1.333 view points, the size a web browser shows. Set `viewUnitsPerPoint`
to 1 for one view point per PDF point. For a page as large as it prints, set it to your display's
view points per inch divided by 72. The package doesn't know the display's physical size, so you
supply that.

To zoom into a box the user drags, call ``StageCapability/beginZoomDrag(at:)``,
``StageCapability/moveZoomDrag(to:)`` and ``StageCapability/endZoomDrag(zoomOut:)`` from a gesture of your own, with
points in the reader's view, and ``StageCapability/cancelZoomDrag()`` when it's interrupted. A drag that didn't move
zooms one step around the point: in, or out with `endZoomDrag(zoomOut: true)`, which suits a held Option key. The box grows
until it fits the view inside the padding, centered as far as the edge of the pages allows, and the move glides unless
`scrollBehavior` is `.instant`. A box ignores `minZoom` and `maxZoom` and stops only at 0.05 and 64, so a small one can zoom past your
limit. No view draws the box: read it with ``StageCapability/zoomBox()``, in view points, and draw it over
the reader. The `zoomBox` setting only stores a `fill` and a `stroke` for that drawing. Each is `nil` by default, which
means the accent, and setting one without the other makes the other `nil` again.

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
stage. Next and previous step a whole spread when it fits the view. An index past the end goes to
the last page, and a ``PageRef`` that isn't in the document does nothing.

You can make any of these moves as soon as the document is open. Before the first layout the last one waits,
and the document opens at that place, without a glide.

To move by an amount instead, use ``StageCapability/scrollBy(_:)``, or ``StageCapability/scrollTo(_:)`` for a place in the
whole content. Both jump unless their options say `.smooth`. ``StageCapability/panBy(dx:dy:)`` drags the view by view points
and returns at once, with any error on ``PDFViewer/observeReportedErrors()``. ``StageCapability/stopMotion()`` stops a glide or a
fling where it is. ``StageCapability/resetView()`` goes back to the first page and keeps the zoom.
``StageCapability/camera()`` and ``StageCapability/setCamera(_:)`` read and set the exact position and zoom.

The page moves animate. Pass `StageGoToOptions(behavior: .instant)` for one jump, or set `scrollBehavior`
to `.instant` for all of them.

### Bring a place into view

@Snippet(path: "EmbedPDF/Snippets/ViewingPages/GoToAPlace")

``StageCapability/reveal(_:options:)`` with only a `rect` scrolls just enough to show it, and
doesn't move at all when it's already in view. With no options it does the same for a whole page, and in `.continuous` flow leaves the
current page as it was until the next scroll. An `anchor` says where in the view it lands, as a word or a
fraction, and a `zoom` how large:

| `zoom` | Use it for |
| --- | --- |
| `.keep`, or none | Something small, such as a word. The reader's zoom stays |
| `.fitWidth` | A paragraph or a table: the rect spans the view |
| `.fitHeight` | A tall column |
| `.fit` | A figure that has to show whole |
| `.level(level:)` | A zoom of your choice |

A fit on a single word fills the view with it, so keep the zoom there.

A list beside the reader can go to a place and mark it on the page:

@Snippet(path: "EmbedPDF/Snippets/ViewingPages/PlacesBesideTheReader", slice: "places")

``StageCapability/goToDestination(_:behavior:)`` takes a `StagePageDestination`, the form PDF links
and outlines use: `.xyz(page:x:y:zoom:)` for a point, `.fit(page:)`, `.fitH(page:y:)` and
`.fitR(page:x:y:width:height:)` for a fit. `.fitV(page:x:)` fits the page's height. `.fitB`, `.fitBh` and `.fitBv` name the
page's content in a PDF, and work here as `.fit`, `.fitH` and `.fitV`. A contents list can mix them:

@Snippet(path: "EmbedPDF/Snippets/ViewingPages/PlacesBesideTheReader", slice: "contents")

``StageCapability/currentDestination()`` gives the
place the reader is at, or `nil` before any page is laid out. To store one, save its page's
`pageObjectNumber` with `x` and `y`; `RestoreAPosition` in the `EmbedPDFUI` reader guide saves the
zoom too.

To put back everything, the layout and zoom settings included, read ``StageCapability/viewState()`` and pass
it to ``StageCapability/applyViewState(_:)``. That's for as long as your app runs, such as when a tab comes
back: the value isn't `Codable`. The responsive rules that match apply again on top of its settings.

### Choose where a document opens

A provider picks the place before anything is drawn, so the reader never sees a jump:

@Snippet(path: "EmbedPDF/Snippets/ViewingPages/ChooseWhereDocumentsOpen")

The viewer asks when the document is first placed, the highest `priority` first, and a thrown error counts as
`nil`. The call blocks the viewer's thread, so never wait in it for the viewer or the network. `settings` in the answer replaces
every setting of the stage, which is why the sample passes the current ones. In a `PDFReaderView` the stage may be
placed before you can register, so there restore a place with `goToPageIndex(_:options:)` as the `EmbedPDFUI`
reader guide shows.

### Where things land

| Setting | Default | Decides |
| --- | --- | --- |
| `arrivalAlign` | start, start | Which part of a page shows when you go to it. `.keep` on an axis leaves that axis where it was |
| `fitAlign` | center, center | Where pages sit when they're smaller than the view |
| `zoomAlign` | center, center | The point that holds still in a zoom without `around` |
| `anchorAlign` | start, start | The point that holds still when the view is resized |

`StageGoToOptions(arrivalAlign:)` overrides the first for one call.

Each axis takes `.start`, `.center` or `.end`, and all but `fitAlign` also a fraction of the view. `arrivalAlign` holds at every zoom, so by default the top of a page
lands at the top of the view, below the padding. `.keep` on the x axis suits pages in columns: someone reading the left one stays there from
page to page.

## Rotate the view

``StageCapability/rotateViewBy(_:)`` with 90 turns every page clockwise on screen, and
``StageCapability/setViewRotation(_:)`` sets 0, 90, 180 or 270. The file doesn't change, so a saved
copy opens the way it did before. ``StageCapability/viewRotation()`` reads the turn, and as the `viewRotation` setting in
`StageConfig` it opens every document turned. To turn a page in the file, see <doc:Pages>.

## Where a page is on screen

``StageCapability/visiblePages()`` has the pages on screen, each with its origin in the view (`screenX`, `screenY`)
and `visibleRect`, the part that shows, in page points. In a vertical or horizontal layout it also has up to two pages or spreads past
each edge, and ``StageCapability/isPageVisible(_:)`` is `true` for those too. For what a person really sees,
check that `visibleRect` isn't empty.

``StageCapability/pageFrame(_:)`` says the same of any page, on screen or not. ``StageCapability/viewportSize()``
is the size of the view. To turn a place on a page into view points, use
``StageCapability/pageToViewport(_:_:)`` or ``StageCapability/pageRectToViewport(_:_:)``, and for the way back
``StageCapability/viewportToPage(_:_:)`` or ``StageCapability/page(at:)``. The way back answers `nil` for a page that
isn't in `visiblePages()`. In `.paged` flow only the page or spread you're on is laid out, so all of them answer `nil`
for any other.

## Follow the page and the zoom

`StageReaderModel.pageIndex` is observable, which is all a page label needs. Stage events carry
the rest:

@Snippet(path: "EmbedPDF/Snippets/ViewingPages/PageControls", slice: "controls")

To let people type a page number instead of reading a label:

@Snippet(path: "EmbedPDF/Snippets/ViewingPages/PageControls", slice: "field")

If your app adds or removes pages while the reader is open, these controls need two more things: the count from
``StageCapability/pageCount()``, and another read when `viewer.documentEvents` sends `.pagesChanged`. See <doc:Pages>.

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
| `.cameraChanged` | The view moves at all, many times a second in a scroll |
| `.motionEnded` | An animated move or a fling stops. ``StageCapability/isMoving()`` asks at any time |
| `.settingsChanged` | A setting changes, from code or a responsive rule, or the zoom mode does. Read ``StageCapability/zoomMode()`` then, not the mode in `.zoomChanged`. It carries all the `settings` now, and in `changed` the ones that differ |
| `.viewportChanged` | The view's size changes |

Put cheap work that follows the view on `.cameraChanged`, and costly work on `.motionEnded`. A wheel, or a drag that ends
without a fling, sends no `.motionEnded`, so also start the costly work after a short pause in `.cameraChanged`.

To count the pages people look at, wait a moment, so a page that only scrolls past doesn't count:

@Snippet(path: "EmbedPDF/Snippets/ViewingPages/FollowTheView", slice: "count")

The readers draw no scrollbar. Build one from ``StageCapability/scrollMetrics()``, which has the
offset, the content size and the view size, reading it on `.cameraChanged` and moving with
``StageCapability/scrollTo(_:)``. The thumb is to the track what `clientHeight` is to `scrollHeight`, but keep a
smallest size, or nobody can grab it in a long document. This one hides a moment after the last move, and a
press above or below the thumb moves by one view:

@Snippet(path: "EmbedPDF/Snippets/ViewingPages/Scrollbar")

## A quiet reader

Put together, a screen for reading and nothing else: facing pages, search, copy, and one bar.

@Snippet(path: "EmbedPDF/Snippets/ViewingPages/QuietReader")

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
Claim it only while the pointer tool is active, so that people can still edit the annotation with another tool:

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
readers, open the file twice, and note that an edit in one doesn't appear in the other.

## Without a reader view

The stage places nothing until it knows its size. A reader view tells it. In a test or a view of
your own, call ``StageCapability/setViewportSize(_:)`` first, and
``StageCapability/setDevicePixelRatio(_:)`` for sharp renders.
