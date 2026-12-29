# Move around and render pages

How to zoom and move from code, choose a layout, draw over pages, and turn pages into images of your
own. The ready-made reader handles the gestures already. This page is for everything you do beside
them.

Four objects do the work. `viewer.pageZoom(document)` and `viewer.pageNavigator(document)` cover the
common buttons. [`StageCapability`], from `viewer.stage(document)`, is the whole camera: layout,
scrolling, landing on a spot. [`RenderCapability`], from `viewer.render(document)`, makes images. In a
composable with a reader session, `session.reader.stage` is the same stage.

[`StageCapability`]: https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/embedpdf/com.embedpdf/-stage-capability/index.html
[`RenderCapability`]: https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/embedpdf/com.embedpdf/-render-capability/index.html

## Zoom and change pages

<!-- sample: Viewing.kt#move -->
```kotlin
val zoom = viewer.pageZoom(document)
zoom.zoomTo(StageZoomTargetLevel(1.5)) // 150%
if (zoom.canZoomIn()) zoom.zoomIn() // the next step up
zoom.fitWidth() // keeps fitting when the view is resized

val pages = viewer.pageNavigator(document)
pages.goToPageIndex(2) // the third page
if (pages.canGoNext()) pages.nextPage()
```

`previousPage`, `goToFirstPage()`, `goToLastPage()` and `goToPage(page)`, which takes a `PageRef`, do the rest. Disable a button by
`canZoomIn()`, `canZoomOut()`, `canGoNext()` or `canGoPrevious()`. The page checks count both pages of a spread while the spread fits
across the view, so the last two side by side have no next one.

`zoomIn` and `zoomOut` go to the next step on a fixed ladder: 5, 10, 15, 20, 25, 33.3, 50, 66.7, 75, 100, 125, 150, 200, 300,
400, 600, 800, 1200, 1600, 2400, 3200, 4800 and 6400%. A step within 5% of the current level is skipped. `zoomTo` takes any
level, and `zoomBy` a factor, for steps of your own. To keep a point still while zooming, pass it as `around` to one of these two: the
steps take none.

The fit modes keep fitting when the view changes size, until the user zooms:

| Call | `ZoomMode` for the settings | Fits |
| --- | --- | --- |
| `fitAutomatic` | `AUTOMATIC`, the default | The width, but never past 100% |
| `fitWidth` | `FIT_WIDTH` | The width |
| `fitPage` | `FIT_PAGE` | The whole page |
| `fitAll` | `FIT_ALL` | Every page. With `flow` set to `PAGED`, only the page or spread that shows |

`zoomBy`, `fitAutomatic` and `fitAll` are on the stage: `zoom.stage.fitAll()`.

`zoomTo` takes a mode as well as a level: `zoomTo(StageZoomTargetSpec(ZoomSpecMode(ZoomMode.FIT_PAGE)))`. The third kind of
target is a size on screen that holds whatever the size of the view: `ZoomSpecPageWidth(200.0)` makes a page, or a spread, 200 dp
wide, and `ZoomSpecPageHeight` sets its height. In a continuous flow of several sizes, the largest page gets it.

This bar has the steps and a menu of fits and levels, with a check mark on the one in force. `follow` is in
[Watch events](concepts.md#watch-events-and-handle-errors):

<!-- sample: Viewing.kt#zoom-menu -->
```kotlin
@Composable
fun ZoomBar(session: PdfReaderModel.Session) {
    val stage = session.reader.stage
    val scope = rememberCoroutineScope()
    val camera by session.reader.camera.collectAsState()
    val percent = ((camera?.zoom ?: 1.0) * 100).roundToInt()
    val mode by remember(session) { session.viewer.follow { stage.zoomMode() } }.collectAsState(null)
    var isOpen by remember { mutableStateOf(false) }

    fun zoom(action: suspend StageCapability.() -> Unit) {
        isOpen = false
        scope.launch {
            try {
                stage.action()
            } catch (e: PdfException) {
                Log.w("Reader", e.detail) // the document closed, say
            }
        }
    }

    @Composable
    fun Choice(label: String, isActive: Boolean, target: StageZoomTarget) = DropdownMenuItem(
        text = { Text(label) },
        onClick = { zoom { zoomTo(target) } },
        trailingIcon = { if (isActive) Text("✓") },
    )

    Row(verticalAlignment = Alignment.CenterVertically) {
        IconButton(onClick = { zoom { zoomOut() } }) { Text("-") }
        Box {
            TextButton(onClick = { isOpen = true }) { Text("$percent%") }
            DropdownMenu(expanded = isOpen, onDismissRequest = { isOpen = false }) {
                for ((label, fit) in listOf("Fit width" to ZoomMode.FIT_WIDTH, "Fit page" to ZoomMode.FIT_PAGE)) {
                    val isActive = (mode as? StageZoomModeMode)?.mode == fit
                    Choice(label, isActive, StageZoomTargetSpec(ZoomSpecMode(fit)))
                }
                for (level in listOf(50, 100, 150, 200)) {
                    // While a fit is on, the level it happens to give isn't the user's choice.
                    val isActive = mode !is StageZoomModeMode && percent == level
                    Choice("$level%", isActive, StageZoomTargetLevel(level / 100.0))
                }
            }
        }
        IconButton(onClick = { zoom { zoomIn() } }) { Text("+") }
    }
}
```

Whatever you ask for stays between the `minZoom` and `maxZoom` settings, except a
[zoom box](#zoom-to-an-area).

`nextPage` goes past every page of a spread while the spread fits across the view, and one page at a
time when it's zoomed in past that. A page index past the end lands on the last page, and a
negative one throws `invalid-input`. Before the pages are on screen, a call waits and then lands
without animating, so you can go to a page as soon as the document is open. Only the last such call
counts.

### Page 3 of 12

<!-- sample: Viewing.kt#page-label -->
```kotlin
val index by session.reader.pageIndex.collectAsState()
BasicText("Page ${index + 1} of ${session.pages.size}")
```

The current page is the one nearest the middle of the view, or the one you last went to. In a spread it
can be either page, and `currentItemPages()` on the stage gives both. `currentPages()` gives both only while the spread
fits across the view, and the current page alone once it's zoomed in past that. `currentPage()` gives the page's ref, or `null` in a
document without pages. It changes while a scroll is still moving, not only at its end. After a page edit,
take the count from `stage.pageCount()`: `session.pages` keeps the old one.
`session.reader` also has `visiblePages`, `camera` and `isZooming` as flows. In a continuous layout
`visiblePages` also lists up to two pages or spreads past each edge, so check that a page's `visibleRect` has a
width and a height before you count it as seen. Without a reader, collect
`stage.observeEvents()`: `StageEventPageChanged`, `StageEventZoomChanged`, `StageEventCameraChanged`,
`StageEventMotionEnded`, `StageEventViewportChanged` and `StageEventSettingsChanged`. `zoomLevel()`
gives the zoom, and `zoomMode()` whether it's fitting or a level the user picked.

| Event | Its `event` carries |
| --- | --- |
| `StageEventPageChanged` | `page`, `pageIndex` and `previousPageIndex` |
| `StageEventZoomChanged` | `level`, `previousLevel` and `mode` |
| `StageEventViewportChanged` | The view's new `size` |
| `StageEventSettingsChanged` | All the `settings` now, and in `changed` the ones that differ. A responsive rule sends it too |

`StageEventCameraChanged` carries the camera and comes for every step of a scroll, a pinch or a fling, so only move things
along with it. Put costly work on `StageEventMotionEnded`, which comes when a glide or a fling rests or `stopMotion()` stops
it. A drag that ends without a fling, and a wheel, send none, and neither does a glide that another call cuts off. So also start
that work after a short pause in the camera events.

This field shows the page, or both pages of a spread as in "2-3 of 10", and takes a number to go to. A number the document doesn't
have changes nothing:

<!-- sample: Viewing.kt#page-field -->
```kotlin
@Composable
fun PageField(session: PdfReaderModel.Session) {
    val stage = session.reader.stage
    val scope = rememberCoroutineScope()
    val focus = LocalFocusManager.current
    val count by remember(session) { session.viewer.follow { stage.pageCount().toInt() } }.collectAsState(session.pages.size)
    val shown by remember(session) {
        session.viewer.follow { stage.currentItemPages().joinToString("-") { "${it.index + 1u}" } }
    }.collectAsState("")
    var typed by remember(session) { mutableStateOf("") }
    var isEditing by remember(session) { mutableStateOf(false) }

    Row(verticalAlignment = Alignment.CenterVertically) {
        TextField(
            value = if (isEditing) typed else shown,
            onValueChange = { typed = it.filter(Char::isDigit) },
            modifier = Modifier.width(88.dp).onFocusChanged {
                // Empty on the way in, and the current page again on the way out.
                typed = ""
                isEditing = it.isFocused
            },
            singleLine = true,
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number, imeAction = ImeAction.Done),
            keyboardActions = KeyboardActions(
                onDone = {
                    val number = typed.toIntOrNull()
                    if (number != null && number in 1..count) {
                        scope.launch {
                            try {
                                stage.goToPageIndex(number - 1)
                            } catch (e: PdfException) {
                                Log.w("Reader", e.detail) // the document closed, say
                            }
                        }
                    }
                    focus.clearFocus()
                },
            ),
        )
        Text(" of $count")
    }
}
```

These are page positions, not the numbers printed on the pages. A PDF can label its pages iv or A-1,
and the Android library can't read those labels.

### Zoom to an area

The reader has no zoom-box gesture: with `ToolId.ZOOM` active, a drag does nothing. Drive it from a
drag of your own with `beginZoomDrag`, `moveZoomDrag` and `endZoomDrag`, in dp from the reader's top
left, and draw the box `zoomBox()` returns. When the drag ends, the box fills the view, centered. A drag under 4 dp counts as a tap
and zooms one step in, or one step out with `endZoomDrag(zoomOut = true)`, for a button or a modifier key of your own. A
box ignores `minZoom` and `maxZoom`, and can zoom anywhere from 5% to 6400%. To
zoom to an area you know, [reveal it](#bring-a-spot-into-view).

## Choose a layout

Change the layout at any time. What you leave out of the patch stays as it is. A
[rule for the window's size](#fit-the-layout-to-the-window) that applies wins over the patch.

<!-- sample: Viewing.kt#book -->
```kotlin
stage.updateSettings(
    StageSettingsPatch(
        spread = StageSpreadMode.EVEN, // the cover alone, then 2-3, 4-5
        zoom = ZoomSpecMode(ZoomMode.FIT_WIDTH),
    ),
)
```

| Setting | Values | Starts as |
| --- | --- | --- |
| `flow` | `CONTINUOUS` scrolls through all pages, `PAGED` shows one page or spread at a time | `CONTINUOUS` |
| `layout` | `VERTICAL`, `HORIZONTAL`, `GRID` | `VERTICAL` |
| `spread` | `NONE`, `ODD` pairs 1-2 and 3-4, `EVEN` shows the cover alone, then 2-3 | `NONE` |
| `sizing` | `INTRINSIC` keeps each page's size, `UNIFORM` makes pages, or whole spreads, equally wide, and equally tall in a `HORIZONTAL` layout. It does nothing in `PAGED` flow | `INTRINSIC` |
| `columns` | For `GRID`: about square, as many as fit, or a count | About square |
| `direction` | `LTR`, or `RTL` for books read from the right | `LTR` |
| `zoom`, `minZoom`, `maxZoom` | A mode, a level, or a page's width or height on screen, and the limits | Automatic, 0.05, 64 |
| `padding` | Space around the pages, dp. The fits keep it free | 24, or 4 up to 600 dp wide |
| `gap` | Space between pages. `StageGapWorld` grows with the zoom, `StageGapPx` stays the same size | `StageGapWorld(16.0)` |
| `bounded` | `false` lets people pan past the pages in every direction. They can lose the pages, so offer `resetView()` | `true` |
| `pageFrame` | Space around each page for things you draw, one inset per side | 0 |
| `viewRotation` | The whole view, turned, [except the pictures of the pages](#turn-the-view) | 0 |
| `scrollBehavior` | `SMOOTH` animates going to a page or a spot, and a zoom box. `INSTANT` jumps. A double tap always animates. Other zoom calls always jump, and so do `scrollTo` and `scrollBy` unless you pass a `behavior`. | `SMOOTH` |

Each document has its own copy of these settings, unlike the settings of other plugins. The ones you
[pass to the config](#fit-the-layout-to-the-window) are what every document starts with, and
`resetSettings()` goes back to them.

A menu marks the current choice from `stage.settings()`. This one follows it, so a change by a rule shows too:

<!-- sample: Viewing.kt#layout-menu -->
```kotlin
@Composable
fun LayoutMenu(session: PdfReaderModel.Session) {
    val stage = session.reader.stage
    val scope = rememberCoroutineScope()
    val settings by remember(session) { session.viewer.follow { stage.settings() } }.collectAsState(null)
    var isOpen by remember { mutableStateOf(false) }

    @Composable
    fun Choice(label: String, isActive: Boolean, patch: StageSettingsPatch) = DropdownMenuItem(
        text = { Text(label) },
        trailingIcon = { if (isActive) Text("✓") },
        onClick = {
            isOpen = false
            scope.launch {
                try {
                    stage.updateSettings(patch)
                } catch (e: PdfException) {
                    Log.w("Reader", e.detail) // the document closed, say
                }
            }
        },
    )

    Box {
        TextButton(onClick = { isOpen = true }) { Text("Layout") }
        DropdownMenu(expanded = isOpen, onDismissRequest = { isOpen = false }) {
            Choice("One page", settings?.spread == StageSpreadMode.NONE, StageSettingsPatch(spread = StageSpreadMode.NONE))
            Choice("Two pages", settings?.spread == StageSpreadMode.ODD, StageSettingsPatch(spread = StageSpreadMode.ODD))
            Choice("Scroll", settings?.flow == StageFlow.CONTINUOUS, StageSettingsPatch(flow = StageFlow.CONTINUOUS))
            Choice("Turn pages", settings?.flow == StageFlow.PAGED, StageSettingsPatch(flow = StageFlow.PAGED))
        }
    }
}
```

`RTL` lays horizontal pages out from the right and binds spreads there too. It doesn't change text
selection or your own interface.

For a grid of small pages, combine three of them: `layout = StageLayout.GRID`, `columns = StageGridColumnsAuto` and
`zoom = ZoomSpecPageWidth(120.0)`.

`pageFrame` makes room beside a page for a label or a caption. It's in dp and doesn't grow with the zoom. It counts as part
of the page, so a fit leaves space for it and going to a page shows its label. The page overlay covers the page only,
so draw into the frame at offsets outside the page's bounds. This puts a number under each page:

<!-- sample: Viewing.kt#page-numbers -->
```kotlin
// The model's stage config has `pageFrame = PageFrameInsets(top = 0.0, right = 0.0, bottom = 24.0, left = 0.0)`.
PdfReader(
    model,
    Modifier.fillMaxSize(),
    pageOverlay = { visiblePage, _ ->
        Box(Modifier.fillMaxSize(), contentAlignment = Alignment.BottomCenter) {
            BasicText("${visiblePage.pageIndex + 1u}", Modifier.offset(y = 24.dp).height(24.dp))
        }
    },
)
```

There's no lock on a setting. If your app fixes the layout, don't offer a control for it, and turn
off the [commands](commands-and-tools.md) that change it.

### Show one page at a time

With `flow = StageFlow.PAGED` a swipe turns the page. When the page is zoomed in, the swipe first has
to start at the page's edge, so panning never turns it by accident. `turnGestures = false` stops the
swipe, and leaves `nextPage` and your buttons as the way to turn.

A sideways swipe turns the page too, the other way round with `RTL`, and so does a mouse wheel. One swipe turns one page
and doesn't run on into the next. Going back lands at the bottom of the page before. `layout` does nothing in this flow.

For a presentation, show each page whole and keep everything centered (`fitAlign` already is):

<!-- sample: Viewing.kt#presentation -->
```kotlin
val center = StageAlignValueNamed(StageAlign.CENTER)
val centered = StageAlignmentValue(center, center)
stage.updateSettings(
    StageSettingsPatch(
        flow = StageFlow.PAGED,
        zoom = ZoomSpecMode(ZoomMode.FIT_PAGE),
        arrivalAlign = StageArrivalAlignment(StageArrivalAlignValueAlign(center), StageArrivalAlignValueAlign(center)),
        zoomAlign = centered,
        anchorAlign = centered,
    ),
)
```

### Fit the layout to the window

Rules change settings when the reader's own size changes, in split screen too:

<!-- sample: Viewing.kt#responsive -->
```kotlin
val model = PdfReaderModel(
    configure = {
        it.stage(
            StageConfig(
                settings = StageSettingsPatch(spread = StageSpreadMode.NONE),
                // Your list replaces the built-in rule, so it brings its own phone padding.
                responsive = listOf(
                    StageResponsiveRule("phone", StageBoxQuery(maxWidth = 600.0), StageSettingsPatch(padding = 4.0)),
                    StageResponsiveRule("wide", StageBoxQuery(minWidth = 840.0), StageSettingsPatch(spread = StageSpreadMode.ODD)),
                ),
            ),
        )
    },
)
```

A rule can test the width, the height and the orientation, in dp with the limits included, and
applies when all of its tests pass. If several rules set the same thing, the last one wins. While a
rule applies, it also wins over the config and `updateSettings` for the settings it names. The
built-in rule named `compact` cuts the padding to 4 up to 600 dp wide, so a `padding` you set does
nothing there until you change the rule. A list of your own replaces it,
and an empty list turns it off. `activeRules()` says which apply now, and `setResponsiveRules` swaps
them.

A rule can only test the size and the orientation. For anything else, call `updateSettings` yourself. A rule's zoom is applied when the
size crosses the rule's limit, so a zoom the user picks after that stays. A fit call doesn't: while the rule matches, it gives
the rule's zoom.

To switch your own panels at the same width, ask `matchesRule("phone")` on each `StageEventViewportChanged`. Lay a panel that
follows a rule over the reader, not beside it. Beside it, the panel narrows the reader, which can switch the rule off again.

### Turn the view

`stage.rotateViewBy(90.0)` turns what the user sees, clockwise. It isn't saved, and other people don't see it.
To turn a page in the file, use the [page editor](document-structure.md#read-and-edit-pages), which
needs `doc.pages.assemble`. `setViewRotation(90.0)` sets an exact turn where `rotateViewBy` adds to it, `viewRotation()` reads it,
and the `viewRotation` setting in the config starts every document turned.

> Important: `PdfReader` and `StageReader` don't turn a page's picture. They turn its frame, and what's drawn
> over it, such as highlights and form fields, so those no longer line up. That goes for `rotateViewBy`, for a
> page you turn in the file, and for a page the file already stores turned, as many scans are. So don't offer
> to turn the view with these readers. To show turned pages right, draw them yourself with
> [`renderPage` and its `rotation`](#render-a-page-yourself).

### Keep pages inside the reader

> Important: `PdfReader` and `StageReader` squeeze a page that's wider or taller than the reader into it. Zooming in
> doesn't enlarge it, and taps, tools and what you draw over the page still use its real size, so they land beside
> what the user sees. It happens at the default zoom too when the reader is shorter than the page, as in landscape.
> `stage.fitPage()` fits the whole page and puts this right until the user zooms in.

### Show pages at their real size

At 100% a page is drawn at 1.33 dp a point, the scale browsers use. A dp is nominally 1/160 inch, so
that comes out near 60% of the size on paper. For a 100% close to life size, set
`viewUnitsPerPoint = 160.0 / 72.0`. Phones round their density, so expect it to be a few percent off.

### Turn gestures off

Set `session.reader.isPanEnabled = false` to stop one finger from scrolling, for example over a page
you want kept still. Pinching and double tapping still zoom.

The stage has settings the Android reader stores and ignores: `zoomGestures`, `interaction`,
`panFallback` and the look of the zoom box. To keep the zoom fixed, set `minZoom` and `maxZoom` to
the same level. `scrollChaining` can't pass a mouse wheel on to a scrolling view around the reader,
because the reader takes every wheel that reaches it. It takes every touch that pans as well, so a finger on the reader never
scrolls a column around it: leave room beside it to scroll by.

The arrow keys and the zoom shortcuts work once you
[send key presses to the commands](plugins.md#use-the-standard-commands).

## Bring a spot into view

`stage.reveal(page)` moves as little as it can to show the whole page, and not at all when it's all in
view. A page bigger than the view goes to its top left corner, so somebody reading it zoomed in loses
their place. With a `rect` it does the same for that part of the page, which becomes the current one. Add a `zoom` or an `anchor` to say where it lands:

<!-- sample: Viewing.kt#reveal -->
```kotlin
stage.reveal(
    hit.page,
    StageRevealOptions(
        rect = hit.bounds,
        zoom = StageRevealZoomLevel(1.5),
        anchor = StageRevealAnchor(y = StageRevealAnchorValueFraction(0.35)),
    ),
)
```

`rect` is in [page coordinates](concepts.md#page-coordinates). The zoom can fit the rect, its width or
its height, be a level, or be kept. Fit the width (`StageRevealZoomFitWidth`) for a passage to read, the whole rect
(`StageRevealZoomFit`) for a tall box, and keep the zoom (`StageRevealZoomKeep`) for something small, such as a word. The anchor says where in the view the rect ends up: a fraction,
or `StageRevealWord` for the start, center or end.

Four settings decide where things land when a call doesn't say:

| Setting | Decides | Starts as |
| --- | --- | --- |
| `fitAlign` | Where pages sit when there's room to spare | Center |
| `arrivalAlign` | Which part of a page you see after going to it | Top left |
| `zoomAlign` | Which point stays still when zooming without `around` | Center |
| `anchorAlign` | Which point stays still when the layout or the view's size changes | Top left |

Each has an `x` and a `y`, which take start, center or end, and in all but `fitAlign` also a fraction. `arrivalAlign` can also leave an axis
alone, so someone who reads one column stays in it. A page move takes `StageGoToOptions` with a `behavior`, a `viewpoint` and an
`arrivalAlign` for that call alone:

<!-- sample: Viewing.kt#arrival -->
```kotlin
stage.nextPage(
    StageGoToOptions(
        arrivalAlign = StagePartialArrivalAlignment(
            x = StageArrivalAlignValueKeep,
            y = StageArrivalAlignValueAlign(StageAlignValueNamed(StageAlign.START)),
        ),
    ),
)
```

This list goes to a place and marks it on the page:

<!-- sample: Viewing.kt#places -->
```kotlin
/** A spot worth going to. [rect] is in page space. */
class Place(val title: String, val page: PageRef, val rect: Rect)

@Composable
fun ReaderWithPlaces(session: PdfReaderModel.Session, places: List<Place>) {
    var chosen by remember(session) { mutableStateOf<Place?>(null) }
    val scope = rememberCoroutineScope()
    fun show(place: Place) {
        chosen = place
        // Not an effect on `chosen`: a second tap on the same place has to go there again.
        scope.launch {
            try {
                session.reader.stage.reveal(place.page, StageRevealOptions(rect = place.rect))
            } catch (e: PdfException) {
                Log.w("Reader", e.detail) // the document closed, say
            }
        }
    }
    Row(Modifier.fillMaxSize()) {
        Column(Modifier.width(200.dp)) {
            for (place in places) {
                TextButton(onClick = { show(place) }) { Text(if (place == chosen) "● ${place.title}" else place.title) }
            }
        }
        StageReader(session.reader, Modifier.weight(1f).fillMaxHeight()) { visiblePage ->
            val place = chosen?.takeIf { it.page == visiblePage.page } ?: return@StageReader
            val info = session.pageInfo(visiblePage) ?: return@StageReader
            val rect = visiblePage.localRect(place.rect, info)
            Box(Modifier.fillMaxSize(), contentAlignment = AbsoluteAlignment.TopLeft) {
                Box(Modifier.absoluteOffset(rect.left.dp, rect.top.dp).size(rect.width().dp, rect.height().dp).border(2.dp, Color.Red))
            }
        }
    }
}
```

### Move by an amount

The readers stretch a little when someone pulls past the end, and spring back. On a surface of your own, `beginGesture(elastic = true)` does that.
`stage.panBy(dx, dy)` moves the view by dp. `resetView()` goes to page 1 and keeps the zoom mode. `isMoving()` says whether a glide or
a fling runs, and `stopMotion()` stops it where it is. `camera()` and `setCamera` read and set the exact position and zoom.

### Save and open a place

A destination is a page and a place on it, the same thing a PDF's outline and links hold:

<!-- sample: Viewing.kt#destination -->
```kotlin
// The point goes to the view's top left. A null zoom keeps the zoom.
stage.goToDestination(StagePageDestinationXyz(page, x, y, zoom = null))
// Later, the place to store. It is null until a page is on screen.
val place = stage.currentDestination()
if (place is StagePageDestinationXyz) println("${place.page} at ${place.x}, ${place.y}")
```

Besides `StagePageDestinationXyz` there are kinds that fit the page, its width, its height or a
rectangle. PDF has three more, `FitB`, `FitBh` and `FitBv`, for the page's content, which this viewer shows as `Fit`, `FitH` and `FitV`.
A contents list can mix them. This one is for a document whose pages you know:

<!-- sample: Viewing.kt#contents -->
```kotlin
val rows = mapOf(
    "Introduction" to StagePageDestinationFit(pages[0].page),
    // Halfway down the page, at the zoom the reader has.
    "Method" to StagePageDestinationXyz(pages[1].page, 0.0, pages[1].height / 2, zoom = null),
    "Figure 1" to StagePageDestinationFitR(pages[2].page, 72.0, 120.0, 300.0, 200.0),
)
```

Going to a page the document no longer has does nothing. The types aren't serializable, so
store the page's object number, `x` and `y` yourself. The `zoom` of `currentDestination()` is always
`null`, so store `zoomLevel()` beside them if you want the zoom back. To put a user back where they were in
one step, see [Return to where the reader was](compose-reader.md#return-to-where-the-reader-was).

## Draw a scrollbar

The reader draws no scrollbar. `scrollMetrics()` has what you need for one, in dp:

<!-- sample: Viewing.kt#scroll-thumb -->
```kotlin
val stage = session.reader.stage
val metrics by produceState<StageScrollMetrics?>(null, session) {
    try {
        coroutineScope {
            // A scroll, a resize and a page edit are all revisions. Listen first, then read once.
            launch(start = CoroutineStart.UNDISPATCHED) {
                session.viewer.observeStateRevisions().collect { value = stage.scrollMetrics() }
            }
            value = stage.scrollMetrics()
        }
    } catch (e: PdfException) {
        value = null // the document closed, say
    }
}
Box(Modifier.fillMaxSize(), contentAlignment = AbsoluteAlignment.TopRight) {
    StageReader(session.reader, Modifier.fillMaxSize())
    val scroll = metrics
    if (scroll != null && scroll.scrollableY) {
        val track = scroll.clientHeight
        // In a long document the true size would be too small to grab.
        val height = maxOf(48.0, track * track / scroll.scrollHeight)
        val perDp = (scroll.scrollHeight - track) / (track - height) // what a dp of the thumb scrolls
        val density = LocalDensity.current.density
        val drag = rememberDraggableState { pixels ->
            stage.scrollBy(StageScrollToOptions(top = pixels / density * perDp))
        }
        Box(
            Modifier
                .absoluteOffset(y = (scroll.scrollTop / perDp).dp)
                .draggable(drag, Orientation.Vertical)
                .size(24.dp, height.dp)
                .padding(start = 20.dp)
                .background(Color.Gray),
        )
    }
}
```

`scrollBy` moves the view by an amount, and `scrollTo` to a place. To finish the bar, hide it a moment after the last
scroll, and let a press above or below the thumb call `scrollBy` with one `clientHeight`.

### Know what's on screen

| Call | What it gives |
| --- | --- |
| `isPageVisible(page)` | Whether the page is laid out near the view. Like `visiblePages`, it counts up to two pages or spreads past each edge |
| `viewportSize()` | The size of the view, in dp |
| `pageAt(point)` | The page at a point of the view, the point on that page and its `scale`, or `null` between pages |
| `pageFrame(page)` | The page's box in the view, on screen or not. `null` in `PAGED` flow for a page that isn't shown |
| `viewportToPage(page, point)` | A point of the view on that page, or `null` for a page that isn't laid out near the view |
| `pageToViewport(page, point)` | A page's point in the view. For a page further away it lies outside the view, or is `null` in `PAGED` flow |

The reader keeps only the pages near the view, so a long document costs little more memory to show than a short one. Its file
[stays in memory whole](opening-and-saving.md#large-files) all the same.

## Two views of one document

A document has one camera, so two readers on it scroll together. To show two places in one file side
by side, open its bytes twice. That costs the memory twice, and an edit in one copy doesn't show in
the other. For two different documents, see
[Show documents side by side](tabs.md#show-documents-side-by-side).

### Leave room for floating controls

A toolbar that floats over the reader covers the pages under it. `StageSettingsPatch(padding = 72.0)` keeps
that much free around them, so the first page can scroll clear of the bar. It's the same on all four sides, so
a phone loses width too. Up to 600 dp wide the built-in rule sets the padding to 4, whatever you ask for, so
put yours in [a rule of your own](#fit-the-layout-to-the-window). A bar above or below the reader costs less.

Nothing hides your controls while someone reads. To do that, hide them on a `StageEventCameraChanged` from
`stage.observeEvents()`, and show them again after a pause.

## Draw over the pages

The `pageOverlay` of `PdfReader`, and the content of `StageReader`, are drawn on top of each page.
`visiblePage.localRect(rect, info)` turns page coordinates into dp inside it, so what you draw follows
every scroll, and the zoom while [the page fits in the reader](#keep-pages-inside-the-reader).
[Draw over a page and take its touches](compose-reader.md#draw-over-a-page-and-take-its-touches) has
the basics.

There's no way to replace how one annotation is drawn: annotations are part of the page image. You can
draw your own on top, or take them all out with `includeAnnotations = false` in
[images you render yourself](#render-a-page-yourself). What you draw is on the screen only: the saved PDF, other apps
and prints keep the annotation's own look. A drawing without `clickable` or `pointerInput` takes no touches, so the annotation under
it can still be selected and moved.

Put a badge on the annotation for something that belongs to it, and a card or a menu beside it for something the user reads or taps.
The overlay is cut off at the reader's edge, and a `Popup` isn't.

### Pin a badge to an annotation

This puts the number of replies on the corner of each annotation that has some:

<!-- sample: Viewing.kt#badge -->
```kotlin
val phase by model.phase.collectAsState()
val session = (phase as? PdfReaderModel.Phase.Ready)?.session
val badges by produceState(emptyList<Pair<AnnotationInfo, Int>>(), session) {
    value = emptyList()
    if (session == null) return@produceState
    try {
        val annotations = session.viewer.annotations(session.document)
        suspend fun read() = annotations.threads.threads()
            .filter { it.replies.isNotEmpty() }
            .mapNotNull { thread -> annotations.get(thread.root.annotationRef)?.let { it to thread.replies.size } }
        coroutineScope {
            launch(start = CoroutineStart.UNDISPATCHED) {
                annotations.observeEvents().collect { event ->
                    if (event is AnnotationEventCreated || event is AnnotationEventUpdated ||
                        event is AnnotationEventDeleted || event is AnnotationEventResynced
                    ) {
                        value = read()
                    }
                }
            }
            value = read()
        }
    } catch (e: PdfException) {
        Log.w("Reader", e.detail) // the document closed, say
    }
}
PdfReader(
    model,
    Modifier.fillMaxSize(),
    pageOverlay = { visiblePage, shown ->
        val info = shown.pageInfo(visiblePage)
        if (info != null) {
            Box(Modifier.fillMaxSize(), contentAlignment = AbsoluteAlignment.TopLeft) {
                for ((annotation, replies) in badges.filter { it.first.page == visiblePage.page }) {
                    // Recomputed on every scroll and zoom.
                    val rect = visiblePage.localRect(annotation.rect, info)
                    BasicText(
                        "$replies",
                        Modifier.absoluteOffset(rect.right.dp, rect.top.dp).background(Color.Yellow).padding(2.dp),
                    )
                }
            }
        }
    },
)
```

The badges move after a drag or an edit lands, not while the finger is down. The model needs the
annotation plugin, which `Feature.TOOLS` installs.

### Show a card on hover

A mouse or a trackpad can point without pressing. The reader forwards presses only, so send the
moves to the pointer hub yourself, and the annotation plugin tells you what's under them:

<!-- sample: Viewing.kt#hover-card -->
```kotlin
val stage = session.reader.stage
var hovered by remember(session) { mutableStateOf<AnnotationInfo?>(null) }
var pointer by remember(session) { mutableStateOf<Point?>(null) }
LaunchedEffect(session) {
    try {
        val annotations = session.viewer.annotations(session.document)
        annotations.observeEvents().collect { event ->
            when (event) {
                is AnnotationEventHoverChanged -> hovered = event.annotationRef?.let { annotations.get(it) }
                // Read again, so the card moves along once a drag has landed.
                is AnnotationEventUpdated -> hovered = hovered?.let { annotations.get(it.annotationRef) }
                else -> {}
            }
        }
    } catch (e: PdfException) {
        Log.w("Reader", e.detail) // the document closed, say
    }
}
// The reader forwards touches only, so send the mouse's moves yourself.
LaunchedEffect(session, pointer) {
    try {
        val at = pointer
        val hit = at?.let { stage.pageAt(it) }
        session.viewer.interaction(session.document).dispatchPointer(
            PointerSample(
                phase = PointerPhase.MOVE,
                viewport = at ?: Point(0.0, 0.0),
                page = hit?.let { PointerPageHit(it.page, it.point, it.scale, it.rotation, it.zoom) },
                modifiers = Modifiers(),
                pointerType = PointerKind.MOUSE,
            ),
        )
    } catch (e: PdfException) {
        Log.w("Reader", e.detail)
    }
}
StageReader(
    session.reader,
    Modifier.fillMaxSize().pointerInput(session) {
        awaitPointerEventScope {
            while (true) {
                val event = awaitPointerEvent()
                val mouse = event.changes.first()
                if (mouse.type != PointerType.Mouse || mouse.pressed) continue
                // In dp from the reader's top left, which is what the stage takes.
                pointer = if (event.type == PointerEventType.Exit) {
                    null
                } else {
                    Point((mouse.position.x / density).toDouble(), (mouse.position.y / density).toDouble())
                }
            }
        }
    },
) { visiblePage ->
    val annotation = hovered?.takeIf { it.page == visiblePage.page } ?: return@StageReader
    val info = session.pageInfo(visiblePage) ?: return@StageReader
    val rect = visiblePage.localRect(annotation.rect, info)
    BasicText(
        annotation.contents.orEmpty(),
        Modifier.absoluteOffset(rect.left.dp, rect.bottom.dp).background(Color.White).border(1.dp, Color.Gray).padding(8.dp),
    )
}
```

Put the `pointerInput` on the reader's own modifier, as here. On an overlay it would take the touches
that select text and fill in fields. A touch screen never hovers, so offer a tap as well.

This card, called from the overlay with `hovered`, shows for one kind of annotation, a stamp named Approved. It stays while the
mouse is on it:

<!-- sample: Viewing.kt#approval-card -->
```kotlin
@Composable
fun ApprovalCard(hovered: AnnotationInfo?, visiblePage: StageVisiblePage, info: PageInfo) {
    val approved = hovered?.takeIf { it.stamp?.name == "Approved" }
    var shown by remember { mutableStateOf<AnnotationInfo?>(null) }
    val mouse = remember { MutableInteractionSource() }
    val isOnCard by mouse.collectIsHoveredAsState()
    LaunchedEffect(approved, isOnCard) {
        if (approved != null) {
            shown = approved
        } else if (!isOnCard) {
            delay(300) // time to get from the stamp to the card
            shown = null
        }
    }
    val stamp = shown?.takeIf { it.page == visiblePage.page } ?: return
    val rect = visiblePage.localRect(stamp.rect, info)
    BasicText(
        "Approved by ${stamp.author ?: "somebody"}",
        Modifier.absoluteOffset(rect.left.dp, rect.bottom.dp).hoverable(mouse).background(Color.White).border(1.dp, Color.Gray).padding(8.dp),
    )
}
```

### Pin a button to an annotation

A `clickable` over an annotation keeps its taps from the page, so the reader doesn't select what's under it. Read the stamps with
`annotations.list().filter { it.stamp?.name == "Approved" }`, a name other PDF apps keep, and lay a button under each:

<!-- sample: Viewing.kt#pinned-button -->
```kotlin
@Composable
fun StampButtons(stamps: List<AnnotationInfo>, visiblePage: StageVisiblePage, info: PageInfo, onDetails: (AnnotationInfo) -> Unit) {
    Box(Modifier.fillMaxSize(), contentAlignment = AbsoluteAlignment.TopLeft) {
        for (stamp in stamps.filter { it.page == visiblePage.page }) {
            val rect = visiblePage.localRect(stamp.rect, info)
            BasicText(
                "Details",
                Modifier.absoluteOffset(rect.left.dp, rect.bottom.dp).clickable { onDetails(stamp) }.background(Color.White).padding(8.dp),
            )
        }
    }
}
```

Only the pages near the view compose their overlay, so hundreds of badges cost no more than the few in view.

The annotation itself can be the button, such as a stamp to tick. This takes taps only while the pointer tool is active, so
other tools still reach the page there. Pass `session.tools?.activeToolId` as state:

<!-- sample: Viewing.kt#annotation-button -->
```kotlin
@Composable
fun TickableStamp(
    stamp: AnnotationInfo,
    visiblePage: StageVisiblePage,
    info: PageInfo,
    activeTool: ToolId?,
    isTicked: Boolean,
    onTick: () -> Unit,
) {
    val rect = visiblePage.localRect(stamp.rect, info)
    val press = if (activeTool == ToolId.POINTER) Modifier.clickable(onClick = onTick) else Modifier
    Box(Modifier.fillMaxSize(), contentAlignment = AbsoluteAlignment.TopLeft) {
        Box(Modifier.absoluteOffset(rect.left.dp, rect.top.dp).size(rect.width().dp, rect.height().dp).then(press)) {
            if (isTicked) BasicText("✓")
        }
    }
}
```

## Take a snapshot

The snapshot tool copies part of a page as a picture. The user drags a box, or taps for the whole page:

<!-- sample: Viewing.kt#snapshot -->
```kotlin
val render = viewer.render(document)
if (!render.canSnapshot()) return
viewer.interaction(document).activateTool(ToolId.SNAPSHOT)
// null means the snapshot was let go.
render.observeSnapshotChanges().collect { snapshot ->
    if (snapshot == null) return@collect
    try {
        onPicture(snapshot.image().image.toBitmap())
    } catch (e: PdfException) {
        Log.w("Snapshot", e.detail) // a new press or another tool cancelled it, say
    }
}
```

The picture is as the page is shown, turned with the view and with edits that aren't saved yet. It
has 2 pixels a point, or what `RenderSettings.snapshot` says, and at most 16 million pixels. It holds the annotations and fields the
user may read. It needs `doc.render` and `doc.content.copy`. The `canSnapshot()` check matters: the tool can be activated without them, and
then does nothing.

The reader doesn't draw the box. Read `render.snapshotBox(page)` in a page overlay whenever
`viewer.observeStateRevisions()` emits, and draw it. The render settings hold colors for it, `snapshot.boxLook` with `fill` and
`stroke`, both `null` at first. `render.snapshot()` returns the snapshot held now, or `null`. The standard commands
[copy and save it](plugins.md#use-the-standard-commands). The snapshot stays until the user starts
another, picks another tool, or you call `clearSnapshot()`, which also lets the box go.

## Render a page yourself

<!-- sample: Viewing.kt#export-page -->
```kotlin
val info = viewer.page(page, document) ?: return
val rendered = viewer.render(document).renderPage(
    page,
    RenderPageOptions(
        scale = 2.0, // 2 pixels a point is 144 DPI
        // Without this, a page the file stores turned, as many scans are, comes out sideways.
        rotation = info.geometry.turn,
        // No annotations also leaves the form fields out, so ask for them.
        includeAnnotations = false,
        includeFormFields = true,
    ),
)
withContext(Dispatchers.IO) {
    rendered.image.toBitmap().compress(Bitmap.CompressFormat.PNG, 100, out)
}
```

A page is measured in points, 72 to the inch. `scale` is pixels per point, so 1 is 72 DPI and 300 DPI
is `300.0 / 72.0`. Or give `width` in pixels, which wins over `scale`. A bitmap takes 4 bytes a
pixel: a Letter page at 300 DPI is 2550 by 3300 pixels, about 34 MB. A `RenderedPage` stays valid
after the document closes.

| Option | Without it | What it sets |
| --- | --- | --- |
| `width` | From `scale` | The picture's width in pixels. After a turn of 90 or 270 it's the turned picture's, and with a `rect` that part's |
| `scale` | 1, which is 72 DPI | Pixels per point |
| `rect` | The whole page | The part to draw. It's cut at the page's edge, and one that's off the page throws `INVALID_INPUT` |
| `rotation` | No turn | A clockwise turn |
| `includeAnnotations`, `includeFormFields` | Drawn if the user may see them | [What the picture includes](#what-the-picture-includes) |

A `RenderedPage` has the `image`, its `width` and `height` in pixels, and `scale`. The sizes are rounded to whole pixels, so convert with that
`scale`, the one really drawn, and not the one you asked for. Any size renders as you ask, which is why `renderPolicy()` always
answers `RenderPolicyContinuous` here. Cancelling the coroutine of `renderPage`, `renderPages` or `renderThumbnail` stops the
render, as when the user scrolls away.

For a picture you show on screen, `width` is the size in dp times the display's density:
`RenderPageOptions(width = 360.0 * resources.displayMetrics.density)` for one that's 360 dp wide. With 360
pixels it looks blurry on most phones.

`renderPage` ignores the page's own rotation unless you pass it as `rotation`, as here. That goes for a
printed page and a part of a page, too.

The result is pixels, not a file. Use `Bitmap.compress` for PNG, JPEG or WebP. The `format` and
`quality` settings have no effect on Android.

Pages always render on opaque white. There's no transparent or colored background. See
[Support dark mode](appearance.md#support-dark-mode) for what that means in the dark.

For printing, `scale = 150.0 / 72.0` gives 150 DPI, about 8.4 MB for a Letter page. Check
`viewer.allows(DocumentPermission.PRINT, document)` first, because `renderPage` asks only for
`doc.render`. Above 150 DPI, check `DocumentPermission.PRINT_HIGH`. Render one page, hand it to the
print job, and then render the next. Leave out `includeAnnotations = false` if comments and stamps belong on the
paper. The picture is drawn as on screen, so an annotation whose `print` flag is off is in it too, and a layer meant only
for paper, such as a watermark, is missing. For a page larger than the paper, pass the paper's `width` in pixels instead of a DPI.

This picks the scale. Call it before the print dialog, to say how sharp the print will be or that there won't be one:

<!-- sample: Viewing.kt#print-scale -->
```kotlin
/** Pixels per point for a print at [dpi], or as much as the document allows. null when it may not be printed. */
suspend fun printScale(viewer: PdfViewer, document: DocumentInfo, dpi: Double): Double? = when {
    viewer.allows(DocumentPermission.PRINT_HIGH, document) -> dpi / 72
    viewer.allows(DocumentPermission.PRINT, document) -> minOf(dpi, 150.0) / 72
    else -> null
}
```

Whole unturned pages are cached for each open document, up to about 128 MiB, so asking for the same page at the same width
again is quick. They go when the document closes. A part of a page and a turned picture aren't cached: each call renders them
again, so keep those yourself.

To render part of a page, pass `rect`:

<!-- sample: Viewing.kt#render-part -->
```kotlin
val part = viewer.render(document).renderPage(
    page,
    // 200 by 100 points at 4 pixels a point: 800 by 400 pixels.
    RenderPageOptions(rect = Rect(72.0, 72.0, 200.0, 100.0), scale = 4.0),
)
return part.image.toBitmap()
```

### Render many pages

<!-- sample: Viewing.kt#render-batch -->
```kotlin
val pages = viewer.pages(document).take(12).associateBy { it.page }
val batch = viewer.render(document).renderPages(pages.keys.toList(), RenderPageOptions(width = 300.0))
for (failure in batch.failed) Log.w("Previews", "${failure.page}: ${failure.error.message}")
// The options are the same for every page, so turn each picture as its page is turned.
return batch.applied.associate { it.page to pages.getValue(it.page).geometry.toDisplay(it.rendered.image.toBitmap()) }
```

`renderPages` works on four pages at a time unless you change `concurrency`. One bad page doesn't
stop the rest: it goes in `failed` with its error. Both lists keep the order of the pages you gave. All the images are in memory together, so render a
long document in parts.

### Get a thumbnail

<!-- sample: Viewing.kt#thumbnail -->
```kotlin
val render = viewer.render(document)
if (!render.canRenderThumbnail()) return null
val first = viewer.pages(document).firstOrNull() ?: return null
return first.geometry.toDisplay(render.renderThumbnail(first.page).image.toBitmap())
```

A thumbnail is 512 pixels on its long side, which you can't change, and isn't turned with the page, so the sample turns it.
`renderThumbnail` takes `includeAnnotations` and `includeFormFields`, but no `rect`. For a scrolling strip use
[`ThumbnailModel`], which turns them, and keeps the last 128 in memory, up to about 128 MB.

[`ThumbnailModel`]: https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/models/com.embedpdf.models/-thumbnail-model/index.html

### Show a single page

For one page in a card or a dialog, without a reader, use `PageImageView`. Give this the page's `PageInfo` from
`viewer.pages(document)`, and a width such as `240.dp`:

<!-- sample: Viewing.kt#single-page -->
```kotlin
val render by produceState<RenderCapability?>(null, viewer, document.id) {
    value = try {
        viewer.render(document)
    } catch (e: PdfException) {
        Log.w("PageCard", e.detail) // the document closed, say
        null
    }
}
val source = render ?: return
val revisions = remember(source) { RenderRevisions(source) }
LaunchedEffect(revisions) { revisions.run() }
val counts by revisions.revisions.collectAsState()

// The box has the shape of the page as shown, with its sides swapped for a page on its side.
val shown = page.geometry.displaySize
val dpPerPoint = width.value / shown.width
Box(Modifier.size(width, (shown.height * dpPerPoint).dp), contentAlignment = Alignment.Center) {
    PageImageView(
        source,
        page.page,
        scale = dpPerPoint * LocalDensity.current.density,
        // The view has the page's unturned shape, even where that's larger than the box. Then it turns.
        modifier = Modifier
            .requiredSize((page.width * dpPerPoint).dp, (page.height * dpPerPoint).dp)
            .rotate(page.rotation.toFloat()),
        revision = counts[page.page] ?: 0,
    )
}
```

It draws the page again after an edit, such as a new annotation. `page` is a snapshot, though: after a page edit such as a
rotation, read `viewer.pages(document)` again and pass the new one. Only the `render` plugin is needed. The picture takes no
touches, so links and form fields don't work in it. For many pages, make one `RenderRevisions` and share it between the cards, or use
`ThumbnailStrip`. To show another document in the same place, wrap the code in `key(document.id)`.

`PageImageView` has no option to leave out the annotations. It takes a `scale` in pixels per point, a `revision`, and `isOnScreen`, which
makes do with a small picture while it's `false`. `TiledPageImage` leaves them out when its `TiledPageModel` does.

### What the picture includes

`includeAnnotations` and `includeFormFields` start as `null`: draw them if the user may see them.
`false` leaves them out, and `true` throws `permission-denied` if the user may not. Leaving out the
annotations leaves out the form fields too, unless you ask for those.

`PdfReader` and `StageReader` always draw the annotations and form fields the user may see, with no option to leave them
out. For clean pages, build the page from a [`TiledPageModel`](#draw-pages-on-your-own-surface) with `includeAnnotations = false`, or
give the viewer a scope without `doc.annotate.read` and `doc.forms.read`, which also ends editing them.

| To get | The user needs |
| --- | --- |
| A page | `doc.render` |
| A thumbnail | `doc.render.thumbnail`, which `doc.render` includes |
| Annotations in it | `doc.annotate.read` |
| Form fields in it | `doc.forms.read` |
| A snapshot | `doc.render` and `doc.content.copy` |

Without `doc.render` a reader keeps its layout and scrolls, with no pictures. Ask `canRender()` first to tell that apart from a page
that failed. `onError` of a view gets `PERMISSION_DENIED` for it.

### Keep your own images up to date

An edit makes the images you made out of date. [`RenderRevisions`] counts the changes to each page:
start it with `run()`, follow `revisions`, and render a page again when its number goes up. The
reader does this for its own pages. If your app changes something the library can't see, call
`render.invalidate(pages)`: the reader and `ThumbnailStrip` render those pages again. Pass a new
`revision` to a `PageImageView` or `TiledPageImage` of your own. `render.invalidate(pages, RenderInvalidateScope.ANNOTATIONS)`, or
`FIELDS`, renews only the pictures that have those in them.

Without `RenderRevisions`, collect `render.observeEvents()`. `RenderEventInvalidated` carries the `pages` and the `scope`. `RenderEventCompleted` and
`RenderEventFailed` name one picture by its page and key, not the view that asked. `renderEpoch(page)` is a number that changes
with the page's pixels, to keep beside a picture you store.

[`RenderRevisions`]: https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/models/com.embedpdf.models/-render-revisions/index.html

### While a page loads

The reader renders at the display's own pixels. After a zoom or an edit a page keeps its old picture until the new one is there,
so it never turns blank.

In the reader each page shows a spinner until its first image is ready, and a short message if it
can't be rendered. You can't replace either one. Use `pageOverlay` to cover them, or build the page
from the pieces: `PageImageView` draws the page unturned, so give it the page's unturned shape and turn the
view yourself. It calls `onPresented` when an image is up and `onError` when it fails,
and `TiledPageImage` reports its progress through `onPhase`. The `slowAfterMs`
setting is stored and has no effect on Android: nothing tells you a page is slow. Start a timer when
the page appears and stop it in `onPresented` if you want a message for that.

## Draw pages on your own surface

For huge zoom levels, a page is drawn from tiles. [`TiledPageModel`] asks for them, keeps them and
tells you what to draw, and `TiledPageImage` puts them in Compose. Use those first.

A `TiledPageModel` always asks for the annotations. If the user may not see them
(`viewer.allows(DocumentPermission.ANNOTATE_READ, document)` is false), make it with
`includeAnnotations = false`, or the page stays blank and nothing reports why. That leaves the form
fields out too.

If you draw into a canvas or a texture of your own, talk to the renderer directly. Take a
`RenderViewDemand` from `render.viewDemand(id)`, one for each view, and say what's visible:

<!-- sample: Viewing.kt#custom-surface -->
```kotlin
val s = pixelsPerPoint.toFloat()
fun draw(bitmap: Bitmap, at: Rect) {
    val r = at.toRectF()
    canvas.drawBitmap(bitmap, null, RectF(r.left * s, r.top * s, r.right * s, r.bottom * s), null)
}
// The whole page, at most 640 pixels wide unless the settings say otherwise.
draw(render.renderSource(page.page, pixelsPerPoint).image.toBitmap(), Rect(0.0, 0.0, page.width, page.height))

demand.setDemand(page.page, RenderPageViewDemand(desiredDeviceWidth = page.width * pixelsPerPoint, visibleRect = visible))
val painted = mutableSetOf<String>()
var stamp: String? = null
var quietPolls = 0
// A tile that fails never arrives, so stop after five seconds.
withTimeoutOrNull(5.seconds) {
    // After a zoom, new tiles are asked for only once `tiles.settleMs` (150 ms) has passed. So
    // finish when nothing has changed for 8 polls, about 250 ms.
    while (quietPolls < 8) {
        val plan = demand.plan(page.page)
        // Coarse tiles first. While the picture above is sharp enough, there are none.
        for (tile in plan.paint.sortedBy { it.z }) {
            if (tile.key in painted) continue
            val image = demand.tileImage(page.page, tile.key) ?: continue
            draw(image.image.toBitmap(), tile.rect)
            painted += tile.key
            // Lets the plan drop the coarser tile this one covers.
            demand.markPainted(page.page, tile.key)
        }
        val waiting = plan.fetching.isNotEmpty() || (plan.engaged && plan.paint.isEmpty()) ||
            plan.paint.any { it.key !in painted }
        quietPolls = if (waiting || plan.stamp != stamp) 0 else quietPolls + 1
        stamp = plan.stamp
        delay(32)
    }
}
```

The sample draws an unrotated page once. Call `setDemand` again on every scroll and zoom, `release(page)`
when the page leaves the screen and `dispose()` when the view does. The ready-made reader can't hand
its page drawing to you: your surface replaces it.

[`TiledPageModel`]: https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/models/com.embedpdf.models/-tiled-page-model/index.html

### Tune tiles and memory

`RenderSettings` changes how tiled pages load. Change them with `render.updateSettings` once a document
is open, and the change reaches every document. Only `fullPage` and `debug` can also go in the config, with
`ViewerConfigBuilder.render(RenderConfig(fullPage = …))`.

| Setting | What more of it costs | Starts as |
| --- | --- | --- |
| `fullPage.maxWidth` | The blurry picture below the tiles gets sharper, and takes more memory | 640 px |
| `fullPage.quantize` | Fixed widths reuse more pictures, each a bit larger than needed | Exact widths |
| `tiles.size` | Fewer, bigger tiles: less overhead, more pixels off screen | 512 px |
| `tiles.maxScale` | Sharper at extreme zoom | 128 px a point |
| `tiles.prefetch` | Less white while scrolling, more tiles nobody looks at | Half a view |
| `tiles.settleMs` | Fewer renders during a zoom, a longer blur after it | 150 ms |

Tiles load from the middle of the visible part outward, and a screen of them takes about the same memory at any zoom.
`tiles.prefetch` also has a `velocityBias`, on by default, which loads further ahead in the direction of the scroll. Passing
`RenderTilesPatchOff` as `tiles` turns them off, and a page zoomed in then stays at the blurry whole-page picture. `debug` logs how
tiles are scheduled, to standard error, which logcat doesn't show by default.

They don't affect `renderPage`, nor `PdfReader` and `StageReader`. Those draw each page as one image of
at most 16.8 million pixels (64 MB), and [no larger than the reader](#keep-pages-inside-the-reader). Use
`TiledPageImage` where people need to zoom in, such as for plans and maps.
