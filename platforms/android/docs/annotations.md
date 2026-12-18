# Annotations, stamps, measurements and redaction

Use `viewer.annotations(document)` to get an [`AnnotationCapability`] for one open document.
Enable `interaction` and `annotation` in the [viewer config](plugins.md) before running
these examples. Add the plugins each example uses as described below.

[`AnnotationCapability`]: https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/embedpdf/com.embedpdf/-annotation-capability/index.html

## Create, read and update annotations

Enable `search` for this example. Each annotation subtype has a typed draft. In a suspend
function, use the started `viewer` and open `document` to highlight the first search hit and
draw a box around its bounds when present.

<!-- sample: Annotations.kt#create -->
```kotlin
val hit = viewer.search(document).findAll(SearchQuery(text = "total")).firstOrNull() ?: return null
val annotations = viewer.annotations(document)
// A typed draft for each subtype. Geometry is page space, as search hits and reads give it.
val highlight = annotations.create(
    HighlightAnnotationDraft(
        quadPoints = hit.segments.map { it.quad },
        color = AnnotationColor("#ffd400"),
        contents = Nullable.Value("Check this total"),
    ),
    page = hit.page,
)
val bounds = hit.bounds ?: return highlight
annotations.create(
    SquareAnnotationDraft(
        box = Rect(bounds.x - 4, bounds.y - 4, bounds.width + 8, bounds.height + 8),
        color = Nullable.Value(AnnotationColor("#d0021b")),
        strokeWidth = 2.0,
    ),
    page = hit.page,
)
```

Enable `selection` to mark text from a selection. In a suspend function, use the started
`viewer`, open `document`, and its `page` ref to highlight a page's selection with the
highlight tool's defaults.

<!-- sample: Annotations.kt#from-selection -->
```kotlin
val selection = viewer.selection(document)
// A page's text geometry loads on demand; without it the selection has nothing to mark.
selection.ensureLoaded(page)
selection.selectPage(page)
// One annotation per page the selection covers, styled by the highlight tool's defaults.
viewer.annotations(document).drafts.createFromSelection(ToolId.HIGHLIGHT)
```

Use the started `viewer`, open `document`, and its `page` ref to load the annotations and
list the ones on that page.

<!-- sample: Annotations.kt#list -->
```kotlin
val annotations = viewer.annotations(document)
// Annotations load on demand: refresh reads every one and waits for it.
annotations.refresh()
for (info in annotations.list(AnnotationFilter(pages = listOf(page)))) {
    println("${info.subtype} by ${info.author ?: "unknown"}: ${info.contents.orEmpty()}")
}
```

Give the started `viewer`, open `document`, and annotation `ref` to a suspend function.
Set fields in the matching patch type to change them, and use `Nullable.Clear` for fields
that can be removed.

<!-- sample: Annotations.kt#update -->
```kotlin
val annotations = viewer.annotations(document)
// A patch changes the members it sets and keeps the rest. Nullable.Clear removes a value.
annotations.update(
    ref,
    HighlightAnnotationPatch(color = AnnotationColor("#7fdbff"), contents = Nullable.Value("Total checked")),
)
if (annotations.canDelete(ref)) annotations.delete(ref)
```

Collect changes from a suspend function on your `CoroutineScope` using the started `viewer`
and open `document`. Cancel the returned `changes` job when the screen stops listening.

<!-- sample: Annotations.kt#events -->
```kotlin
val annotations = viewer.annotations(document)
// UNDISPATCHED subscribes before launch returns, so the next change is seen.
val changes = launch(start = CoroutineStart.UNDISPATCHED) {
    annotations.observeEvents().collect { event ->
        when (event) {
            is AnnotationEventCreated -> println("created a ${event.event.annotationInfo.subtype}")
            is AnnotationEventUpdated -> println("updated ${event.event.annotationInfo.annotationRef}")
            is AnnotationEventDeleted -> println("deleted ${event.event.refs.size} on ${event.event.page}")
            else -> Unit
        }
    }
}
```

## Erase ink

`ToolId.INK_ERASER` erases the part of an ink stroke it passes over, highlighter strokes
included. A stroke it cuts stays in the same annotation as the pieces left; an annotation with
nothing left is deleted. Its width is its `strokeWidth` default, in page points: 16 unless you
change it with `annotations.tools.updateDefaults` for `ToolId.INK_ERASER`. One gesture is one undo
step, however many annotations it changes. The draft overlay draws the eraser's trail while it
moves, and `observeOverlayChanges` names the page when the gesture ends, so the trail stays until
the page redraws with the cut.

## Place a stamp

Enable `stamp`, `interaction`, and `annotation` to place a stamp. With the started `viewer`
and open `document`, pass a stamp library as PDF `libraryPdf` bytes and the `page` ref where
you want to place its first stamp. Set the center in unrotated page coordinates.

<!-- sample: Annotations.kt#stamp -->
```kotlin
// Stamp libraries belong to the viewer, not to one document.
val stamps = viewer.stamps()
// Each page of a plain PDF becomes one stamp.
val library = stamps.importLibrary(libraryPdf)
val asset = stamps.assets(StampAssetFilter(libraryId = library)).firstOrNull() ?: return
// Places the stamp with its middle on the point, in page space, and returns the annotation.
stamps.place(asset.id, document, page, center = Point(x = 200.0, y = 300.0))
```

To keep the libraries across runs, pass your Android `context` and started `viewer` to this
suspend function. Keep the resulting `saving` registration if you need to stop persistence
before destroying the viewer.

<!-- sample: Annotations.kt#stamp-store -->
```kotlin
val stamps = viewer.stamps()
val store = withContext(Dispatchers.IO) { FileStampLibraryStore(File(context.filesDir, "stamps")) }
stamps.restore(store)
// Writes each changed library from now on, until the registration is unregistered or the viewer is destroyed.
val saving = stamps.persist(store)
```

## Measure a distance

Enable `measurement`, `interaction`, and `annotation`. Use the started `viewer`, open
`document`, and its `page` ref from a suspend function. Pass the endpoints in page space and
read the measured value using the scale configured for that page.

<!-- sample: Annotations.kt#measurement -->
```kotlin
val measurement = viewer.measurement(document)
// Check that the page belongs to this document before measuring it.
measurement.ensureLoaded(page)
// Returns the new annotation's ref as the engine's JSON, which readout takes as it is.
val ref = measurement.createMeasurement(
    CreateMeasurementInput(
        kind = MeasurementKind.DISTANCE,
        page = page,
        points = listOf(Point(x = 72.0, y = 100.0), Point(x = 216.0, y = 100.0)),
    ),
)
when (val reading = measurement.readout(ref)) {
    is MeasurementReadingValue -> println(reading.readout.label)
    is MeasurementReadingUnavailable -> println("no reading: ${reading.reason}")
}
```

## Redact content

Enable `redaction`, `interaction`, and `annotation`. Add `search` to mark matches as in this
example, or `selection` to mark selected text. Use the started `viewer` and open `document`
from a suspend function. Review the pending marks before you apply them in your UI.

<!-- sample: Annotations.kt#redaction -->
```kotlin
// Marks are redaction annotations: load the annotations first.
viewer.annotations(document).refresh()
val redaction = viewer.redaction(document)
// Marking needs the search plugin. The marks stay pending, for review, until applied.
val marks = redaction.markMatches(SearchQuery(text = "ACCOUNT-1234"))
println("${marks.size} marks")
// Applies every redaction mark in the document, these and any it had before. It can't be undone.
redaction.applyAll()
// An incremental save keeps the original bytes before the edits, redacted text included.
// REWRITE writes a file without them. A signed document refuses it.
val redacted = viewer.save(document, SaveMode.REWRITE)
```

> Important: `applyAll` commits every pending redaction in this document and can't be undone.
> Export with `SaveMode.REWRITE`. An incremental save keeps the original revisions, including
> the original text. A signed document refuses a rewrite.
