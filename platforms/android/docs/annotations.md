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

To find the annotation at a point, such as a tap's, `annotations.hitTest(point, page)` returns the
topmost one, or `null`. The point is in page space.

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

`info` is an [`AnnotationInfo`]: `createdAt` and `modifiedAt` are epoch milliseconds, colors are
`AnnotationColor`, and `details` holds the subtype's own members, such as `info.ink`. `record`
gives the engine's own record back for a field the typed layer doesn't have.

[`AnnotationInfo`]: https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/embedpdf/com.embedpdf/-annotation-info/index.html

## Style text, set a scale and share fields

Three members repeat across the drafts and patches:

- `common` is an `AnnotationCommonFields`: the name, subject, flags, reply and group that every
  subtype shares.
- `richText` is an `AnnotationRichText` of styled runs, on every subtype but link and widget.
- `measure` is a `PdfMeasurement`, the scale of a dimension, on lines, polygons and polylines.

Rich text sets `contents` to its plain text, and a line's scale sets `contents` to the label the
engine works out from it, such as `"18.00 ft"`.

> Important: Each write is checked against the engine's schema. A scale without its `x`,
> `distance` and `area` formats throws `invalid-input`, and so does a `contents` beside
> `richText` that isn't the rich text's plain text.

Stamps and file attachments have a patch but no draft, because creating one needs image or file
bytes. Popups and widgets have neither. For those, `annotations.update` also takes the engine's
own JSON.

Links and stamps have no `blendMode`. The engine writes a blend mode while it draws an
appearance, and it draws none for a link and keeps a stamp's image as placed.

## Set the author

New annotations take their author from the viewer. Give it a `SyncIdentity` with a `displayName`
when you build it. The name reads back as `AnnotationInfo.author`, and the saved file keeps it.

<!-- sample: Annotations.kt#author -->
```kotlin
val viewer = PdfViewer(
    ViewerConfigBuilder()
        .interaction()
        .annotation()
        // displayName is the author. userId alone sets none.
        .identity(SyncIdentity(userId = userId, displayName = displayName)),
)
```

The identity is fixed once the viewer exists, so another user needs a new viewer. You can't set
the author per annotation: the drafts and patches have no member for it, and an `author` in the
JSON, or in what you pass to `tools.updateDefaults`, is dropped without an error. Registering a tool
with an `author` in its `defaults` is refused. Editing somebody else's annotation
leaves their name on it. `import` keeps the names in the bundle, unless its options have
`"attribution": "stamp"`, which puts the viewer's author on every copy.

## Attach a link

Any annotation except a link can act as one. In a suspend function, pass its `ref` and the `page`
it should go to. The `threads` part of the capability reads and writes the target.

<!-- sample: Annotations.kt#link -->
```kotlin
val threads = viewer.annotations(document).threads
threads.setLink(AnnotationLinkTarget.Goto(PageDestinationFit(page)), ref)
when (val target = threads.linkTarget(ref)) {
    is AnnotationLinkTarget.Goto -> println("goes to ${target.destination}")
    is AnnotationLinkTarget.Uri -> println("opens ${target.uri}")
    is AnnotationLinkTarget.Named -> println("runs ${target.verb}")
    null -> println("no link")
}
threads.clearLink(ref)
```

A destination is in page space, measured from the top left of the page's visible box, y down.
`linkTarget` throws `operation-failed` for a target `AnnotationLinkTarget` can't hold, such as
another file or a script. Read those as JSON with `threads.link(ref)`. On a link annotation,
`setLink` and `clearLink` do nothing: change its own target with a `LinkAnnotationPatch`.
`setLink` writes `Goto` and `Uri` only. It doesn't write a `Named` target and reports no error, so
put a page verb on a link annotation, with `LinkAnnotationDraft` or `LinkAnnotationPatch`. To follow a target or name
it in your UI, pass the same type to `activate` or `label` on `viewer.link(document)`, which needs
the `link` plugin.

## Edit free text on the page

The engine keeps the state of a text edit, and your app supplies the editor. `PdfReader` doesn't
draw one. Collect `AnnotationEventEditingChanged`: show an editor over the annotation it names,
and take the editor down when it names none. This composable adds one to the ready-made reader. It
needs the `embedpdf-compose` artifact and a model with `Feature.TOOLS`, a default feature.

<!-- sample: FreeText.kt#free-text -->
```kotlin
@Composable
fun FreeTextReader(model: PdfReaderModel) {
    val phase by model.phase.collectAsState()
    val session = (phase as? PdfReaderModel.Phase.Ready)?.session
    var edited by remember(session) { mutableStateOf<AnnotationInfo?>(null) }
    // Held here, not in the editor, which leaves the composition when its page scrolls away.
    var text by remember(edited?.annotationRef) { mutableStateOf(edited?.contents.orEmpty()) }
    val annotations by produceState<AnnotationCapability?>(null, session) {
        value = null
        if (session == null) return@produceState
        try {
            val capability = session.viewer.annotations(session.document)
            value = capability
            // The FREE_TEXT tool, beginTextEdit and a tap outside the box all report here.
            coroutineScope {
                var reported = false
                launch(start = CoroutineStart.UNDISPATCHED) {
                    capability.observeEvents().collect { event ->
                        if (event is AnnotationEventEditingChanged) {
                            reported = true
                            edited = event.annotationRef?.let { capability.get(it) }
                        }
                    }
                }
                // An edit that was open before this composition, as after a rotation. An event since
                // then is newer.
                val open = capability.drafts.editingRef()?.let { capability.get(it) }
                if (!reported) edited = open
            }
        } catch (e: PdfException) {
            Log.w("Reader", e.detail) // the document closed, say
        }
    }
    PdfReader(
        model,
        Modifier.fillMaxSize(),
        tools = listOf(ToolId.POINTER, ToolId.FREE_TEXT),
        pageOverlay = { visiblePage, shown ->
            val box = edited
            val info = shown.pageInfo(visiblePage)
            val capability = annotations
            if (box != null && box.page == visiblePage.page && info != null && capability != null) {
                val rect = visiblePage.localRect(box.rect, info)
                // Offsets count from the page's left edge, in a right-to-left layout too.
                Box(Modifier.fillMaxSize(), contentAlignment = AbsoluteAlignment.TopLeft) {
                    key(box.annotationRef) {
                        FreeTextEditor(
                            capability,
                            box,
                            text,
                            onTextChange = { text = it },
                            Modifier.absoluteOffset(rect.left.dp, rect.top.dp).size(rect.width().dp, rect.height().dp),
                        )
                    }
                }
            }
        },
    )
}

@Composable
private fun FreeTextEditor(
    annotations: AnnotationCapability,
    box: AnnotationInfo,
    text: String,
    onTextChange: (String) -> Unit,
    modifier: Modifier,
) {
    val focus = remember { FocusRequester() }
    val scope = rememberCoroutineScope()
    BasicTextField(
        value = text,
        onValueChange = { typed ->
            onTextChange(typed)
            scope.launch {
                try {
                    annotations.drafts.draftContents(typed, box.annotationRef)
                } catch (e: PdfException) {
                    Log.w("Reader", e.detail)
                }
            }
        },
        modifier = modifier
            // Opaque: the page image under the editor still shows the text.
            .background(Color.White)
            .focusRequester(focus)
            // Keeps the editor's taps off the page, where a tap ends the edit.
            .pointerInput(Unit) { detectTapGestures { } },
    )
    LaunchedEffect(Unit) { focus.requestFocus() }
}
```

An edit starts when the user places a box with `ToolId.FREE_TEXT`, or when your app calls
`drafts.beginTextEdit(ref)`, from a button for the selected annotation, say. If you offer that
tool, you need an editor: without one the user gets an empty box and nowhere to type. A double tap
zooms the page and never starts an edit.

Send the whole text to `drafts.draftContents` on each change. The annotation takes it at once, and
the engine writes it after a 250 ms pause in typing or when the edit ends. `drafts.endTextEdit()`
ends it, and so does a tap that reaches the page. That's why the editor takes its own taps with
`pointerInput`: otherwise a tap to move the cursor would close it.

To style part of the text, report the editor's selection with
`drafts.setTextSelection(range, ref)`, in UTF-16 units as Kotlin strings count them. Then
`selection.toggle(AnnotationTextFormat.BOLD)` applies to that range instead of the whole box. The
`BasicTextField` above takes a `String`, which reports no selection. Use the one that takes a
`TextFieldValue`, and pass `value.selection.min until value.selection.max`.

> Important: `draftContents` replaces the text as plain text. The next change you send drops the
> styling of single words, including styling the box had before the edit. A format on the whole box
> stays. Style a range once the typing is done, or write styled text with
> `annotations.update(ref, FreeTextAnnotationPatch(richText = ...))`.

> Note: The page image still draws the annotation while it's edited, so give the editor an opaque
> background. This one uses Compose's default font and size, not the annotation's.

## Set tool defaults and build a style panel

`tools.updateDefaults` sets what a tool draws with next, from the patch type of the tool's
subtype. `selection.update` takes the same kind of patch for the annotations selected now, and
reports what it couldn't change instead of throwing.

<!-- sample: Annotations.kt#tool-defaults -->
```kotlin
val annotations = viewer.annotations(document)
// Merged over the tool's defaults. What the tool draws next starts from them.
annotations.tools.updateDefaults(
    InkAnnotationPatch(color = Nullable.Value(AnnotationColor("#1f6feb")), strokeWidth = 3.0),
    ToolId.INK,
)
val defaults = annotations.tools.defaults(ToolId.INK, InkAnnotationPatch)
println("${defaults.color}, ${defaults.strokeWidth}")

// The same kind of patch restyles what's selected now.
val result = annotations.selection.update(FreeTextAnnotationPatch(fontSize = 14.0))
for (failure in result.failed) println("${failure.annotationRef}: ${failure.error.message}")
```

That's enough for a panel whose controls you choose yourself. To build one from the engine's own
list, read `selection.props()` for the selection, or `tools.properties(tool)` with
`tools.defaults(tool)` for a tool.

<!-- sample: Annotations.kt#style-panel -->
```kotlin
val props = viewer.annotations(document).selection.props()
for (property in props.properties) {
    // A key in `mixed` has different values across the selected annotations.
    val mixed = if (property.key in props.mixed) " (mixed)" else ""
    println("${property.label}: ${property.control}$mixed")
}
println(props.valuesJson) // one object, keyed by property.key
```

Each property's `propertyJson` repeats `key`, `control`, `label` and `labelKey`, and adds what the
control needs:

| `control` | Added in `propertyJson` | Value in `valuesJson` |
|---|---|---|
| `color` | `allowsNone`, `true` when the color can be removed | a hex string such as `"#e5484d"` |
| `number` | `min`, `max`, `step` | a number |
| `choice` | `options`, each a `value`, `label` and `labelKey` | one option's `value`, or for `lineEndings` an object with one for each end: `{"start":"none","end":"open-arrow"}` |
| `flag` | nothing | `true` or `false` |
| `text` | nothing | a string |
| `textFormat` | `format`: `bold`, `italic` or `underline` | `true` or `false` |
| `link` | nothing | the link target, or `null` |

A value that's none is `null`, and one that isn't set is `{"$undefined":true}`. The `borderStyle`
property also has a `cloudy` member, `true` when its options include the cloudy border.
`valuesJson` can hold a companion field no property lists, such as `dashArray` beside
`borderStyle`.

> Important: This JSON is the engine's, so a release can add a control or a member. Skip a
> `control` you don't know instead of failing on it.

## Join and straighten ink strokes

Strokes drawn soon after each other become one annotation. The ink tool waits 800 ms for the next
stroke. Change that, or have strokes straightened, with `tools.setInkBehavior`.

<!-- sample: Annotations.kt#ink-behavior -->
```kotlin
val tools = viewer.annotations(document).tools
// Unregister the result to put the tool back as it was.
val behavior = tools.setInkBehavior(InkToolBehavior(joinWindow = 2.seconds, straightens = true), ToolId.INK)
```

`Duration.ZERO` commits each stroke on its own. A longer window means the annotation, and its undo
step, appears that much later. With `straightens`, a stroke within 15 degrees of
horizontal or vertical becomes an exactly horizontal or vertical line, if it strays from straight
by less than 15% of its length. Any other stroke stays as drawn. The ink
highlighter straightens by default. Each tool is set on its own, so changing `INK` leaves
`INK_HIGHLIGHT` alone.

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
read the measured value using the scale configured for that page. To set that scale from a length
the user knows, pass two points and the real distance to `measurement.calibrate`.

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

## Find the right part of the capability

`AnnotationCapability` covers the document's annotations as a whole and hands out four parts:

- `selection` selects and edits the selected annotations. Its `update`, `delete` and
  `updateLink` return an `AnnotationBatchResult` instead of throwing for one that failed. The other
  calls that change annotations, such as `rotate` and `group`, throw.
- `tools` reads and writes each tool's defaults. Tools that share a preset share their defaults.
- `drafts` drives the plugin's own drawing and typing from your controls.
- `threads` holds replies, review statuses, marks and links. `threads.reply(ref, text)` answers
  a comment, and each reply is an annotation of its own.

For a list or an inspector, read the rows with `list()` and read them again after a created,
updated, deleted, reordered or resynced event. `AnnotationModel` in `embedpdf-models` holds only
whether the user may read and create annotations, for enabling your controls. For moving and
resizing by touch, see the [Compose reader guide](compose-reader.md).
