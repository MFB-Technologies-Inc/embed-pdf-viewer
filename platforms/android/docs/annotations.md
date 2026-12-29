# Annotations, stamps, measurements and redaction

An annotation is a standard PDF mark on top of a page, such as a highlight, a shape, a note or a stamp.
It's kept apart from the page's own content, so you can change or remove it later. `viewer.save` writes
the annotations into the PDF. The engine draws each one and stores that picture with it, so other PDF
apps such as Acrobat show the same, and can still edit it.

Use `viewer.annotations(document)` to get an [`AnnotationCapability`] for one open document.
Enable `interaction` and `annotation` in the [viewer config](plugins.md) before running
these examples. Add the plugins each example uses as described below.

[Annotation types](annotation-types.md) has the fields of every kind, with a sample each.
[Export and import](import-export.md) stores annotations outside the PDF, and [Sync](sync.md) shares
them between people. Notes and replies are in [Comments and reviews](comments.md).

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
topmost one the user can select, or `null`. The point is in page space. It passes over hidden, `noView` and
read-only annotations, and finds marks on text and redaction marks only where nothing else lies. A shape
without a fill is found only on its line, unless it's selected and can be moved. A point on a handle of
the selected annotation, or on its rotation handle, gives that annotation, whatever else lies there.
`hitTest` doesn't know the zoom: it places the handles as on a page drawn at one dp a point.

Enable `selection` to mark text from a selection. In a suspend function, use the started
`viewer`, open `document`, and its `page` ref to highlight a page's selection with the
highlight tool's defaults. `createFromSelection` takes any tool that marks text, one of [your own](#make-your-own-tool)
too, and clears the text selection unless you pass `clear = false`.

<!-- sample: Annotations.kt#from-selection -->
```kotlin
val selection = viewer.selection(document)
// A page's text geometry loads on demand; without it the selection has nothing to mark.
selection.ensureLoaded(page)
selection.selectPage(page)
// One annotation per page the selection covers, styled by the highlight tool's defaults.
viewer.annotations(document).drafts.createFromSelection(ToolId.HIGHLIGHT)
```

Use the started `viewer`, open `document`, and its `page` ref to list the annotations on that page.

<!-- sample: Annotations.kt#list -->
```kotlin
val annotations = viewer.annotations(document)
// They load by themselves when the document opens. This waits until they're in.
annotations.whenSynced()
for (info in annotations.list(AnnotationFilter(pages = listOf(page)))) {
    println("${info.subtype} by ${info.author ?: "unknown"}: ${info.contents.orEmpty()}")
}
```

A document's annotations load when it opens, and later changes arrive on their own. Until they're in, a
list is empty, so show a loading state until `whenSynced()` returns. `annotations.status()` answers without
waiting: `IDLE`, `LOADING`, `READY`, `FORBIDDEN` when the user may not read annotations, or `ERROR`.
`refresh()` reads everything again, which you need only after a page was [deleted](#keep-a-list-up-to-date).

`list()` gives what the viewer already holds and doesn't ask the engine, but it copies every record. In a big
document, pass `pages` as here. `AnnotationFilter(subtype = "highlight")` lists one kind, by its name in JSON,
and goes together with `pages`.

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

A member you set is replaced whole, so `inkList`, `vertices`, `quadPoints` and `dashArray` need every point or number
again. You can also read an annotation, change one member and send all of it back:

<!-- sample: Annotations.kt#change-one -->
```kotlin
val annotations = viewer.annotations(document)
val fields = Json.parseToJsonElement(annotations.get(ref)?.fieldsJson ?: return).jsonObject
annotations.update(ref, JsonObject(fields + ("opacity" to JsonPrimitive(0.5))).toString())
```

Members that read the same change nothing. The ones the engine writes, `ref`, `author`, `userId`, `createdAt` and
`modifiedAt`, are ignored without an error. A text box from another app can read an empty `fontFamily`, which `update`
refuses: leave that member out. And a new `opacity`, `strokeWidth` or `interiorColor` can turn another app's text box from
Times to Helvetica for good: undo doesn't bring the font back ([issue 245](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/245)).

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

A create, update or delete shows on the page at once, and the call returns when the engine confirms
it. If the engine refuses, the change is taken back and the call throws. `isPending(ref)` is `true`
in between. `whenSynced()` waits for annotations being loaded or read again, not for your changes. To
know that a change is confirmed, wait for the call that made it.

Each call is its own undo step, except that marking selected text makes one for each page the selection covers.
[What one step holds](document-structure.md#what-one-step-holds) has the other exceptions. You can't combine
several creates or updates into one.
`history = false` leaves a call out of undo.

[`AnnotationInfo`]: https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/embedpdf/com.embedpdf/-annotation-info/index.html

## Follow every event

| Event | When |
|---|---|
| `AnnotationEventCreated`, `AnnotationEventUpdated` | The engine confirmed a new annotation or a change. `annotationInfo` is the annotation after it, and nothing says what it was before. |
| `AnnotationEventDeleted` | Annotations on one page are gone. `refs` has the annotation's own first, then its replies and popup. Not sent when the page itself is deleted: `viewer.observeDocumentEvents()` reports that as `DocumentEventPagesChanged`. |
| `AnnotationEventReordered` | A page's drawing order changed. `order` lists it from back to front. |
| `AnnotationEventResynced` | The list was read again, for all pages or for those in `pages`. Read yours again too. It comes once after a document opens, with no `AnnotationEventCreated` for what the PDF already has, and after redactions are applied. |
| `AnnotationEventWriteFailed` | A change was refused and taken back. It carries the refs and the error. For a change made by hand it's the only sign, because no call of yours throws. |
| `AnnotationEventSelectionChanged` | Other annotations are selected |
| `AnnotationEventDraftChanged` | Something being drawn, moved or resized changed, or ended. `draft` is set only for a polygon or polyline the user is drawing |
| `AnnotationEventEditingChanged` | A text box opened for typing, or closed |
| `AnnotationEventHoverChanged` | A mouse or stylus moved onto an annotation, or off it |
| `AnnotationEventThreadChanged` | This viewer changed the thread of `rootRef` with a call on `threads`: a reply, a comment's text, a review state, a mark or a deletion. The same change through `update` or `delete` sends only the updated or deleted event. |

Other people's edits arrive as the same created, updated and deleted events when you use
[sync](sync.md), but never as `AnnotationEventThreadChanged`. An event doesn't say
whether a change is the user's own or came from somebody else, and the annotation's author doesn't
either: that stays the same when somebody else edits it. Compare `modifiedBy` in its `fieldsJson` with the
`userId` your viewer was built with:

<!-- sample: Annotations.kt#others-changes -->
```kotlin
viewer.annotations(document).observeEvents().collect { event ->
    if (event !is AnnotationEventUpdated) return@collect
    val info = event.event.annotationInfo
    val fields = Json.parseToJsonElement(info.fieldsJson).jsonObject
    val owner = fields["userId"]?.jsonPrimitive?.contentOrNull
    val editor = fields["modifiedBy"]?.jsonPrimitive?.contentOrNull
    if (owner == userId && editor != null && editor != userId) {
        notify("Someone changed your ${info.subtype.value}")
    }
}
```

This needs a [`SyncIdentity`](#set-the-author) in every viewer that edits. Without one, `modifiedBy` is `null`. A
deletion names no user. If you call `apply` yourself, you know whose change you pass, and
[`applied`](sync.md#read-what-an-apply-did) lists what it wrote, deletions included.

This shows what happened since it appeared, newest first. Nothing is kept, so store the lines yourself if they
have to outlast the screen:

<!-- sample: AnnotationPanels.kt#activity-log -->
```kotlin
@Composable
fun ActivityLog(session: PdfReaderModel.Session, modifier: Modifier = Modifier) {
    val lines = remember(session) { mutableStateListOf<String>() }
    LaunchedEffect(session) {
        try {
            session.viewer.annotations(session.document).observeEvents().collect { event ->
                val line = when (event) {
                    is AnnotationEventCreated -> "Added: ${describe(event.event.annotationInfo)}"
                    is AnnotationEventUpdated -> "Changed: ${describe(event.event.annotationInfo)}"
                    // Only the refs, and no user. The first is the annotation, the others went with it.
                    is AnnotationEventDeleted -> "Deleted one, with ${event.event.refs.size - 1} replies and popups"
                    else -> return@collect
                }
                lines.add(0, line)
                if (lines.size > 200) lines.removeAt(lines.lastIndex)
            }
        } catch (e: PdfException) {
            Log.w("Reader", e.detail)
        }
    }
    LazyColumn(modifier) { items(lines) { Text(it) } }
}

private fun describe(info: AnnotationInfo): String {
    val time = info.modifiedAt?.let { DateFormat.getTimeInstance().format(Date(it)) } ?: "no time"
    return "${info.subtype.value} by ${info.author ?: "nobody"}, $time"
}
```

### Keep a list up to date

Read the list once, and again after each event that changes it. This shows a count, and tells the user when a
change couldn't be saved:

<!-- sample: AnnotationPanels.kt#live-list -->
```kotlin
@Composable
fun AnnotationCount(session: PdfReaderModel.Session, onNotSaved: (reason: String) -> Unit) {
    val notSaved by rememberUpdatedState(onNotSaved)
    val rows by produceState<List<AnnotationInfo>?>(null, session) {
        try {
            val annotations = session.viewer.annotations(session.document)
            coroutineScope {
                // Subscribed before the first read, so no change falls between the two.
                launch(start = CoroutineStart.UNDISPATCHED) {
                    annotations.observeEvents().collect { event ->
                        when (event) {
                            is AnnotationEventCreated, is AnnotationEventUpdated, is AnnotationEventDeleted,
                            is AnnotationEventReordered, is AnnotationEventResynced,
                            -> value = annotations.list()
                            // The change is already gone from the page.
                            is AnnotationEventWriteFailed -> notSaved(event.error.message)
                            else -> Unit
                        }
                    }
                }
                annotations.whenSynced()
                value = annotations.list()
            }
        } catch (e: PdfException) {
            Log.w("Reader", e.detail) // the document closed, say
        }
    }
    BasicText(rows?.let { "${it.size} annotations" } ?: "Loading…")
}
```

`error.message` is English and meant for logs, so choose your own words by `error.code`, such as
`permission-denied`.

Deleting a page, or undoing one that was added, sends no annotation event, and its annotations stay in the list.
Where pages can change, call `refresh()` on `DocumentEventPagesChanged` from `viewer.observeDocumentEvents()`. It
sends `AnnotationEventResynced`.

## Move, convert and delete

To move or resize an annotation, patch its geometry: `box` for shapes, text boxes and stamps, `rect`
for notes, links and attached files, the points for lines, paths and ink, and `quadPoints` for marks
on text.

<!-- sample: Annotations.kt#move -->
```kotlin
val annotations = viewer.annotations(document)
val box = annotations.get(square)?.square?.box ?: return
// Half an inch to the right, and a quarter turn clockwise about its own middle.
annotations.update(
    square,
    SquareAnnotationPatch(
        box = Rect(box.x + 36, box.y, box.width, box.height),
        rotation = Nullable.Value(90.0),
    ),
)
// A change of kind is JSON only: the typed patches each belong to one kind.
annotations.update(highlight, """{"subtype": "underline", "color": "#d0021b"}""")
```

JSON also takes `{"rect": {"x": 72, "y": 72, "width": 100, "height": 50}}` for any of them. The same
size moves the drawing and another size stretches it. The line keeps its width and its endings their size, so the
`rect` you read afterwards can differ a little from the one you sent. A turned drawing can only be moved that way,
unless it's a box at a quarter turn: resize its `box` instead. For a drawing, a `rect` together
with new points or a new `box`, or one that shrinks its width or height to nothing, throws
`invalid-input`. A note, a link or an attached file takes any `rect`, an empty one too, so check the
size yourself.

The four marks on text turn into each other, and so do a rectangle and an ellipse. Any other change
of kind throws `invalid-input`, and the error's `detail` lists the kinds this one can become. For those, create a new
annotation and delete the old one. What changes its kind keeps its ref, name, comment, author, creation date, replies
and group. Send another field along, such as the color: a patch with only `subtype` changes
nothing and doesn't throw. A mark that becomes a highlight keeps its `NORMAL` blend mode and paints over the text, so send
`"blendMode": "multiply"` along. Another change that throws is a strikeout made by `REPLACE_TEXT` while it has its
intent: clear that first, in a call of its own, with
`annotations.update(ref, StrikeoutAnnotationPatch(intent = Nullable.Clear))`. That makes two undo steps. The caret
and the group stay. If the suggestion should go, ungroup the two and delete the caret.

`delete` takes everything that hangs on an annotation: replies and their replies, and the popup. If the
user may not delete one of those, a colleague's reply for instance, nothing is deleted. `canDelete(ref)`
has checked all of it.

A group made here hangs on its backmost member, so deleting that one takes the whole group, and deleting
another takes only that one. To delete a group whichever member you have, call `selection.clear()`, select
the member and call `selection.delete()`, which makes one undo step. Without the `clear()`, a member that
can't be selected, such as a read-only one, leaves the user's own selection in place, and that is what goes.

`selection.delete()` looks at each selected annotation's own lock and permission, not at what hangs on it. A
member that's locked, or that the user may not delete, stays, and the others go. But when the backmost one
goes, it takes a locked member or a locked reply with it. If the user may not delete one of those, nothing
is deleted and the refusal is in `failed`. To keep locked annotations, or to delete the group only as a
whole, first ask `canDelete` for each of `annotations.selected()`.

## Copy and reorder

Annotations on a page are drawn in a list's order, and the last one is on top.

<!-- sample: Annotations.kt#arrange -->
```kotlin
val annotations = viewer.annotations(document)
// Behind everything on its page. End is in front, and Before and After take a neighbour.
annotations.reorder(listOf(ref), AnnotationPosition.Start)
if (annotations.canDuplicate(listOf(ref))) {
    val copy = annotations.duplicate(
        listOf(ref),
        AnnotationDuplicateOptions(page = other, select = true),
    )
    println("${copy.annotations.size} copied, left out: ${copy.droppedJson}")
}
```

`reorder` keeps the annotations on their page, so the neighbour for `Before` and `After` has to be
on it too. Several refs end up together, in the order of your list. Form fields always draw above annotations, so
one can't be the neighbour. The order isn't synced.

Without an `offset` in the options, a copy lies exactly on its original, where nobody sees it. `offset` is in page
points. On another `page` a copy keeps its distance from the page's top left corner, moved by the `offset`. To
make one land in a rectangle you choose, [give it a
`rect`](#move-convert-and-delete) with an update after that, which is a second undo step. No call works out which `box` or points a
`rect` stands for.

Enable a Duplicate button with `canDuplicate(refs)`, or `selection.canDuplicate()` for what's selected. Both are
`false` with nothing named or selected, without the right to create annotations, and for a locked annotation, whose
copy would be locked too. `duplicate` still copies that one from code. Leave the button out for marks on text, where
`isMovable(ref)` is `false`: nobody could drag the copy off the original. Copying needs `annotations:create` and not
`doc.download`, even for a stamp or an attached file. For a form field's box, `canDuplicate(refs)` is `false` and
`annotations.duplicate` throws: use `viewer.form(document).duplicateWidgets`.

`duplicate` is one undo step. A copy has its own ref and name, and keeps its look, text, flags, file and link. Its
author is the viewer's user and its dates are now. The copies come back in the order of your refs, and a ref you name
twice is copied twice. A
reply is copied only if you name it, and `droppedJson` lists what couldn't be copied, with the
reasons in [See what was left out](import-export.md#see-what-was-left-out): an annotation of an unknown kind, a popup
without its annotation, or a single field, such as a link that runs a script. It has the same
[limits](import-export.md#limits) as an export.

A reply copied together with its comment answers the copy, and a group copied whole is a group of its own. A reply or a
member of a group copied alone stands alone. Passing an annotation's `fieldsJson` to `create` isn't a way to copy it: the
name comes along, so the same page refuses it with `invalid-input`.

## Style text, set a scale and share fields

Three members repeat across the drafts and patches:

- `common` is an `AnnotationCommonFields`: the name, subject, flags, reply and group that every
  subtype shares.
- `richText` is an `AnnotationRichText` of styled runs, on every subtype but link and widget.
- `measure` is a `PdfMeasurement`, the scale of a dimension, on lines, polygons and polylines.

Rich text sets `contents` to its plain text, and the scale of a line, polyline or polygon whose `intent` is
`LINE_DIMENSION`, `POLYLINE_DIMENSION` or `POLYGON_DIMENSION` sets `contents` to the label the engine works out from
it, such as `"18.00 ft"`.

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

The identity is fixed once the viewer exists, so another user needs a new viewer. You can't set the
author per annotation: the drafts and patches have no member for it, and an `author` in the JSON, or
in what you pass to `tools.updateDefaults`, is ignored without an error. Registering a tool with an
`author` in its `defaults` is refused. Editing somebody else's annotation leaves their name on it.
An import keeps the names it finds, unless you
[choose otherwise](import-export.md#choose-whose-they-are).

`userId` decides which annotations are the user's own, for permissions such as
`annotations:update:self`: see
[Let people change only their own annotations](permissions.md#let-people-change-only-their-own-annotations).
`AnnotationInfo` has `groupId`, but no user id. That and the other two are in its `fieldsJson`: `userId` is whose
annotation it is, and `createdBy` and `modifiedBy` are who made it and who last changed it. Each is missing or
`null` when the file doesn't say. Like the author, they're claims in a file anyone can edit.

## Attach a link

Any annotation except a link can carry one. A tap follows it only
[under some tools](links-and-actions.md#know-when-a-tap-follows-a-link), and not under the default one. In a suspend function, pass its `ref` and the `page`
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
`setLink` and `clearLink` do nothing: change its own target with a `LinkAnnotationPatch`. `setLink`
writes `Goto` and `Uri` only. With a `Named` target it reports no error, but an annotation without a
link gets one that goes nowhere, and one with a link keeps its old target. Put a page verb on a link
annotation instead, with `LinkAnnotationDraft` or `LinkAnnotationPatch`. To follow a target or name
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

An edit starts when the user places a box with `ToolId.FREE_TEXT` or finishes a callout with
`ToolId.FREE_TEXT_CALLOUT`, or when your app calls `drafts.beginTextEdit(ref)`, from a button for the
selected annotation, say. If you offer either tool, you need an editor: without one the user gets an empty box and nowhere to type. A double tap
zooms the page and never starts an edit.

Send the whole text to `drafts.draftContents` on each change. The annotation takes it at once, and
the engine writes it after a 250 ms pause in typing or when the edit ends. A format on selected letters waits with
it. A save, an export or any other change writes both first, so you don't have to wait. `drafts.endTextEdit()`
ends it, and so does a tap that reaches the page. That's why the editor takes its own taps with
`pointerInput`: otherwise a tap to move the cursor would close it.

To style part of the text, report the editor's selection with
`drafts.setTextSelection(range, ref)`, in UTF-16 units as Kotlin strings count them. Then
`selection.toggle(AnnotationTextFormat.BOLD)` applies to that range instead of the whole box. The
`BasicTextField` above takes a `String`, which reports no selection. Use the one that takes a
`TextFieldValue`, and pass `value.selection.min until value.selection.max`.

With only a cursor, an empty range, a format does nothing: `draftContents` sends plain text, so what the
user types next stays as it was. Style a range once it's typed. With no range the format applies to the
whole box. Text that's partly bold turns bold first, and regular on the next call.
`selection.update` with a font, size or color follows the same rules. A field that isn't about letters, such as
`opacity` or the border, changes the whole box even with a range selected.

`selection.props()` answers for the range too: `bold` is `true` when all of it is bold, and `mixed` names what its
letters disagree on. With only a cursor it gives the style of the text before it. For a selected box that isn't being
edited it looks at all the text, so one bold word puts `bold` in `mixed`.

This editor has buttons, and Ctrl+B, Ctrl+I and Ctrl+U, which nothing binds for you. Use it in place of
`FreeTextEditor` above, with the box's width and height. For `state`, pass what the reader holds in place of `text`:
`remember(edited?.annotationRef) { mutableStateOf(TextFieldValue(edited?.contents.orEmpty())) }`.

<!-- sample: FreeText.kt#formatting-editor -->
```kotlin
@Composable
fun FormattingEditor(
    annotations: AnnotationCapability,
    box: AnnotationInfo,
    state: MutableState<TextFieldValue>, // the reader's, because the editor leaves the composition when its page scrolls away
    width: Dp,
    height: Dp,
    modifier: Modifier = Modifier,
) {
    val focus = remember { FocusRequester() }
    val scope = rememberCoroutineScope()
    var typed by state
    // One call after the other, in the order they were made: a format needs the text before it.
    val inOrder = remember { Mutex() }
    fun run(action: suspend () -> Unit) {
        scope.launch {
            try {
                inOrder.withLock { action() }
            } catch (e: PdfException) {
                Log.w("Reader", e.detail)
            }
        }
    }
    fun format(action: suspend (AnnotationSelectionCapability) -> Unit) {
        val letters = typed.selection
        if (letters.collapsed) return // with only a cursor a format does nothing
        run {
            annotations.drafts.setTextSelection(letters.min until letters.max, box.annotationRef)
            action(annotations.selection)
        }
    }
    Column(modifier) {
        BasicTextField(
            value = typed,
            onValueChange = { next ->
                val changed = next.text != typed.text // false when only the cursor moved
                typed = next
                if (changed) run { annotations.drafts.draftContents(next.text, box.annotationRef) }
            },
            modifier = Modifier
                .size(width, height)
                .background(Color.White)
                .focusRequester(focus)
                .onPreviewKeyEvent { event ->
                    val format = when (event.key) {
                        Key.B -> AnnotationTextFormat.BOLD
                        Key.I -> AnnotationTextFormat.ITALIC
                        Key.U -> AnnotationTextFormat.UNDERLINE
                        else -> null
                    }
                    if (format == null || !event.isCtrlPressed) return@onPreviewKeyEvent false
                    if (event.type == KeyEventType.KeyDown) format { it.toggle(format) }
                    true
                }
                // Keeps the editor's taps off the page, where a tap ends the edit.
                .pointerInput(Unit) { detectTapGestures { } },
        )
        Row(Modifier.background(Color.White)) {
            TextButton(onClick = { format { it.toggle(AnnotationTextFormat.BOLD) } }) { Text("Bold") }
            TextButton(onClick = { format { it.toggle(AnnotationTextFormat.ITALIC) } }) { Text("Italic") }
            TextButton(onClick = {
                format { it.update(FreeTextAnnotationPatch(fontColor = AnnotationColor("#d0021b"))) }
            }) { Text("Red") }
        }
    }
    LaunchedEffect(Unit) { focus.requestFocus() }
}
```

The page's edge cuts the buttons off under a box at the bottom of the page. A bar outside the reader avoids that.

> Important: `draftContents` replaces the text as plain text. The next change you send drops the
> styling of single words, including styling the box had before the edit. A format on the whole box
> stays. Style a range once the typing is done, or write styled text with
> `annotations.update(ref, FreeTextAnnotationPatch(richText = ...))`.

> Note: The page image still draws the annotation while it's edited, so give the editor an opaque
> background. This one uses Compose's default font and size, not the annotation's.

To come closer to the page, give the editor the box's font, size and color. Pass this as the text field's `textStyle`,
with `box.freeText` and what the page overlay gives you:

<!-- sample: FreeText.kt#editor-look -->
```kotlin
fun editorStyle(box: AnnotationInfo.FreeText, page: StageVisiblePage, info: PageInfo, density: Density): TextStyle {
    val name = box.fontFamily.lowercase()
    val dpPerPoint = page.transform.viewWidth / page.geometry(info).displaySize.width
    return TextStyle(
        color = Color(box.fontColor.toColorInt()),
        // From dp, so the font size in the system settings doesn't change it.
        fontSize = with(density) { (box.fontSize * dpPerPoint).dp.toSp() },
        fontWeight = if ("bold" in name) FontWeight.Bold else FontWeight.Normal,
        fontStyle = if ("italic" in name || "oblique" in name) FontStyle.Italic else FontStyle.Normal,
        fontFamily = when {
            name.startsWith("times") -> FontFamily.Serif
            name.startsWith("courier") -> FontFamily.Monospace
            else -> FontFamily.SansSerif
        },
    )
}
```

The device's fonts aren't the engine's, so a line can still break in another place once the page draws the text.

An editor that shows styles, such as one whose text is an `AnnotatedString`, can write them when the typing is done:

<!-- sample: FreeText.kt#styled-typing -->
```kotlin
fun AnnotatedString.toRichText(): AnnotationRichText {
    var start = 0
    val paragraphs = text.split('\n').map { line ->
        val end = start + line.length
        AnnotationRichText.Paragraph(runs(start, end)).also { start = end + 1 }
    }
    return AnnotationRichText(paragraphs = paragraphs)
}

/** One run for each stretch between two places where a style starts or ends. */
private fun AnnotatedString.runs(start: Int, end: Int): List<AnnotationRichText.Run> {
    val cuts = spanStyles.flatMap { listOf(it.start, it.end) }.filter { it in start..end } + start + end
    return cuts.distinct().sorted().zipWithNext { from, to ->
        val style = spanStyles.filter { it.start <= from && it.end >= to }.fold(SpanStyle()) { all, span -> all.merge(span.item) }
        val keys = buildMap {
            if ((style.fontWeight ?: FontWeight.Normal) >= FontWeight.SemiBold) put("weight", JsonPrimitive(700))
            if (style.fontStyle == FontStyle.Italic) put("italic", JsonPrimitive(true))
            if (style.color.isSpecified) put("color", JsonPrimitive(AnnotationColor.fromColorInt(style.color.toArgb()).hex))
            if (style.textDecoration?.contains(TextDecoration.Underline) == true) {
                put("decoration", JsonArray(listOf(JsonPrimitive("underline"))))
            }
        }
        AnnotationRichText.Run(text.substring(from, to), keys.ifEmpty { null })
    }
}

suspend fun saveStyledText(annotations: AnnotationCapability, ref: AnnotationRef, typed: AnnotatedString) {
    annotations.drafts.endTextEdit()
    annotations.update(ref, FreeTextAnnotationPatch(richText = typed.toRichText()))
}
```

Don't call `draftContents` with such an editor, or the box loses its styles while the user types. The cost is that
nothing is in the document until `saveStyledText` runs, and a save of the PDF before that misses the typing.

## Set tool defaults and build a style panel

`tools.updateDefaults` sets what a tool draws with next, from the patch type of the tool's
subtype. `selection.update` takes the same kind of patch for the annotations selected now, and
reports what the engine refused in `failed` instead of throwing. On a locked annotation it
changes only the flags and the text, and `lockedContents` keeps the text too. One that the user may not
change is left as it is. Both are still listed in `applied`, so ask `canUpdate(ref)` first. In a mixed selection each
annotation takes the fields its kind has and skips the others. All of them get the same value. To change each by its
own, such as doubling every width, call `annotations.update` for each of `annotations.selected()`, one undo step each.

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

For a selection of several kinds, the list has only what they all share, such as `opacity`.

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

Write a value back with `selection.update`, under the property's `key`. Two controls have a call of
their own: `selection.toggle(format)` for `textFormat`, and `selection.updateLink(target)` for `link`.
`selection.update` ignores those keys on a whole annotation and reports no failure, and
`tools.updateDefaults` can't set them for a tool. With only form boxes selected in
[design mode](build-forms.md), the list also has `orientation`, which `selection.update` ignores the same way. Write
that one as a number, with `form.updateWidget(ref, """{"rotation":90}""")` for each box.

A value that's none is `null`, and one that isn't set is `{"$undefined":true}`. `valuesJson` can hold
companion fields no property lists: `dashArray` and `cloudyIntensity` beside `borderStyle`. A text box from another
app can have a `fontFamily` that isn't among the options. Show that name as the current choice without offering it: the
box keeps the font until the user picks another.

Those three make one border, so write all three when the user picks an option. `borderStyle` offers
`cloudy`, when its `cloudy` member is `true`, but never has that value, and writing it is refused:

| Option | Write | It's the current one when |
|---|---|---|
| `solid` | `{"borderStyle":"solid","dashArray":null,"cloudyIntensity":null}` | neither of the others is |
| `dashed` | `{"borderStyle":"dashed","dashArray":[3,3],"cloudyIntensity":null}` | `borderStyle` is `dashed` and there's no cloud |
| `cloudy` | `{"borderStyle":"solid","dashArray":null,"cloudyIntensity":1}` | `cloudyIntensity` is above 0 |

Leave `cloudyIntensity` out for a kind whose `cloudy` member is `false`.

The kind itself is a choice as well. When everything selected is a mark on text, or everything is a rectangle or an
ellipse, the first property is `subtype`, with the kinds they can become. Write it like the others, as in
`selection.update("""{"subtype": "underline"}""")`: here it works without another field beside it, unlike in
`annotations.update`. For `highlight`, send `"blendMode": "multiply"` with it, or the mark paints over the text.
`subtype` isn't in the list when the selection has a strikeout that's part of a replacement, because
that one keeps its kind. The `editable` [setting](#change-the-settings) also limits which kinds it offers.

This panel has a control for each color, number and choice, except line endings. It's empty when nothing selected can be
changed:

<!-- sample: AnnotationPanels.kt#style-panel -->
```kotlin
@Composable
fun StylePanel(session: PdfReaderModel.Session, modifier: Modifier = Modifier) {
    val scope = rememberCoroutineScope()
    val now by produceState<AnnotationSelectionProps?>(null, session) {
        try {
            val annotations = session.viewer.annotations(session.document)
            suspend fun read() {
                // No panel for locked annotations, or without the right to change them.
                val canUpdate = annotations.selected().any { annotations.canUpdate(it.annotationRef) }
                value = if (canUpdate) annotations.selection.props() else null
            }
            coroutineScope {
                launch(start = CoroutineStart.UNDISPATCHED) {
                    annotations.observeEvents().collect { event ->
                        when (event) {
                            is AnnotationEventSelectionChanged, is AnnotationEventUpdated, is AnnotationEventDeleted,
                            is AnnotationEventResynced,
                            -> read()
                            else -> Unit
                        }
                    }
                }
                read()
            }
        } catch (e: PdfException) {
            Log.w("Reader", e.detail)
        }
    }
    fun write(patch: JsonObject) {
        scope.launch {
            try {
                val result = session.viewer.annotations(session.document).selection.update(patch.toString())
                for (failure in result.failed) Log.w("Reader", failure.error.message)
            } catch (e: PdfException) {
                Log.w("Reader", e.detail)
            }
        }
    }

    val props = now ?: return
    val values = remember(props) { Json.parseToJsonElement(props.valuesJson).jsonObject }
    Column(modifier.verticalScroll(rememberScrollState())) {
        for (property in props.properties) {
            val spec = remember(property) { Json.parseToJsonElement(property.propertyJson).jsonObject }
            val value = values[property.key] as? JsonPrimitive // null for a value that isn't set
            // Different values across the selection. The control shows the first one's.
            val label = if (property.key in props.mixed) "${property.label} (mixed)" else property.label
            when (property.control) {
                "color" -> Swatches(label, value?.contentOrNull, spec["allowsNone"]?.jsonPrimitive?.booleanOrNull == true) {
                    write(buildJsonObject { put(property.key, it) })
                }
                "number" -> NumberSlider(label, value?.floatOrNull, spec) {
                    write(buildJsonObject { put(property.key, it) })
                }
                // A line has an ending at each end, and `update` ignores orientation. Both need a control of their own.
                "choice" -> if (property.key != "lineEndings" && property.key != "orientation") {
                    val cloudy = property.key == "borderStyle" && ((values["cloudyIntensity"] as? JsonPrimitive)?.floatOrNull ?: 0f) > 0f
                    Choice(label, if (cloudy) "cloudy" else value?.contentOrNull, spec) { write(choicePatch(property.key, it, spec)) }
                }
                else -> Unit // flags, text, formats and links, and what a later release adds
            }
        }
    }
}

private fun choicePatch(key: String, option: String, spec: JsonObject) = buildJsonObject {
    put(key, option)
    if (key == "subtype" && option == "highlight") put("blendMode", "multiply")
    if (key == "borderStyle") {
        // Three fields make one border.
        put(key, if (option == "dashed") "dashed" else "solid")
        put("dashArray", if (option == "dashed") JsonArray(listOf(JsonPrimitive(3), JsonPrimitive(3))) else JsonNull)
        if (spec["cloudy"]?.jsonPrimitive?.booleanOrNull == true) {
            put("cloudyIntensity", if (option == "cloudy") JsonPrimitive(1) else JsonNull)
        }
    }
}

@Composable
private fun Swatches(label: String, current: String?, allowsNone: Boolean, onPick: (String?) -> Unit) {
    Text(label)
    Row {
        for (hex in listOf("#000000", "#d0021b", "#1f6feb", "#2e7d32", "#ffd400")) {
            Box(
                Modifier
                    .padding(4.dp)
                    .size(32.dp)
                    .background(Color(AnnotationColor(hex).toColorInt()))
                    .border(if (hex == current) 3.dp else 1.dp, Color.Gray)
                    .clickable { onPick(hex) },
            )
        }
        if (allowsNone) TextButton(onClick = { onPick(null) }) { Text("None") }
    }
}

@Composable
private fun NumberSlider(label: String, current: Float?, spec: JsonObject, onPick: (Float) -> Unit) {
    val least = spec["min"]?.jsonPrimitive?.floatOrNull ?: 0f
    val most = spec["max"]?.jsonPrimitive?.floatOrNull ?: 100f
    var dragged by remember(current) { mutableFloatStateOf((current ?: least).coerceIn(least, most)) }
    Text("$label: $dragged")
    // Writes once, when the finger lifts: each write is a step to undo.
    Slider(dragged, onValueChange = { dragged = it }, valueRange = least..most, onValueChangeFinished = { onPick(dragged) })
}

@Composable
private fun Choice(label: String, current: String?, spec: JsonObject, onPick: (String) -> Unit) {
    var open by remember { mutableStateOf(false) }
    Box {
        TextButton(onClick = { open = true }) { Text("$label: ${current ?: "none"}") }
        DropdownMenu(open, onDismissRequest = { open = false }) {
            for (option in spec["options"]?.jsonArray.orEmpty()) {
                val name = option.jsonObject.getValue("label").jsonPrimitive.content
                DropdownMenuItem(
                    text = { Text(name) },
                    onClick = {
                        open = false
                        onPick(option.jsonObject.getValue("value").jsonPrimitive.content)
                    },
                )
            }
        }
    }
}
```

> Important: This JSON is the engine's, so a release can add a control or a member. Skip a
> `control` you don't know instead of failing on it.

Labels are in English. For another language, translate each one with
`viewer.i18n().t(key, fallback = property.label)`, where `key` is `property.labelKey`, such as
`annotation.style.color`. Go by the `labelKey` and not by the `key`: `color` is `annotation.style.stroke` on a
rectangle and `annotation.style.outline` on a redaction mark. The packs that ship with the i18n plugin don't have these keys, so add
yours, as in [Choose the languages](appearance.md#choose-the-languages).

To give built-in tools a look of your own in every document, list them under `tools` in the settings:

<!-- sample: Annotations.kt#tool-settings -->
```kotlin
val viewer = PdfViewer(
    ViewerConfigBuilder().interaction().selection().annotation(
        """
        {
          "tools": [
            {"id": "square", "defaults": {"interiorColor": "#fff3bf", "strokeWidth": 2}},
            {"id": "highlight", "defaults": {"color": "#7fdbff", "opacity": 0.6}},
            {"id": "free-text", "defaults": {"fontFamily": "times-roman", "fontSize": 16}},
            {"id": "note", "defaults": {"icon": "help"}}
          ]
        }
        """,
    ),
)
```

A default can be any field of the tool's kind, except where the annotation goes, such as `box`, `rect` or the
points. A field the kind doesn't have, such as `fontSize` on `square`, makes every open throw `operation-failed`.

`updateDefaults` changes that tool and any that share its [`preset`](#make-your-own-tool). Sync never sends defaults
to other people. They last as long as the document is open. To keep the user's style, store them:

<!-- sample: Annotations.kt#remember-defaults -->
```kotlin
val tools = viewer.annotations(document).tools
// Defaults belong to one open document, so do this after each open.
if (kept != null) tools.updateDefaults(kept, ToolId.INK)
// Later, when the user closes your style panel: store this text.
val current = tools.defaults(ToolId.INK)
```

No event tells you that defaults changed, so read them when your panel closes.

## Know what each tool does

A tool starts with its own style and decides what a touch makes. Activate one with
`viewer.interaction(document).activateTool(ToolId.SQUARE)`, or offer several in a
[`ToolPicker`](compose-reader.md#compose-the-pieces).

| Tool | What the user does |
|---|---|
| `HIGHLIGHT`, `UNDERLINE`, `STRIKEOUT`, `SQUIGGLY`, `INSERT_TEXT`, `REPLACE_TEXT` | Drags over text. In the readers, [read the page's text first](commands-and-tools.md#get-the-text-ready-for-a-tool), or the first drag makes nothing. |
| `SQUARE`, `CIRCLE` | Drags a box, or taps for one of 80 by 60 points |
| `LINE` | Drags from end to end, or taps for one of 80 points |
| `POLYGON`, `POLYLINE` | Taps each corner, then your Done button |
| `INK`, `INK_HIGHLIGHT` | Draws |
| `INK_ERASER` | Rubs over ink |
| `FREE_TEXT` | Drags a box, or taps for one of 180 by 40 points, then types |
| `FREE_TEXT_CALLOUT` | Points at the spot, places the bend and the box, then types |
| `NOTE`, `ATTACHMENT` | Taps to place a 20 by 20 point icon. The note is empty until you [ask for its comment](comments.md#run-a-review) |
| `STAMP` | Taps to place a picture, one point for each pixel, or a PDF page at 150 by 150 points |
| `LINK` | Drags the area. The link leads nowhere until you set its target: on `AnnotationEventCreated`, ask for one and [update it](#create-read-and-update-annotations) with a `LinkAnnotationPatch` |

`DISTANCE`, `PERIMETER`, `AREA` and `CALIBRATE` are for [measuring](measurements.md), and `REDACT`
for [redaction](redaction.md). On a turned page, the text, stamps, notes and shapes that people place with
these tools read upright. What you create from code follows the page before its rotation.

The middle of a tapped shape, line, icon or stamp lands on the tap, and so does the top left corner of a text box.
Near the edge of the page it's moved in.

A finished shape is selected, a new text box opens for typing, and the tool stays active. You can
[change that](#change-the-settings).

In `PdfReader` and `StageReader` a double tap adds two corners and doesn't finish a polygon or a
polyline. Your button is the only way to finish, so show Done and Cancel while
`AnnotationEventDraftChanged` has a `draft`. This is Done:

<!-- sample: Annotations.kt#finish-shape -->
```kotlin
val drafts = viewer.annotations(document).drafts
if (drafts.creationDraft() == null) return // no corner tapped yet
drafts.finishCreationDraft() // drafts.cancel() drops it instead
```

`creationDraft()` and the event's `draft` hold the shape as JSON in `draftJson`. Keep Done disabled until its
`canFinish` is `true`: `pointCount` is how many corners there are, and `minPoints` how many it takes. To put the
buttons beside the shape, place them with [`localRect`](compose-reader.md#select-move-and-resize-annotations) by its
`bounds`, a rectangle in page points, and read them again on each event. While a polygon, polyline, callout or
distance line waits for its next tap, that tap is the shape's, also on top of another annotation. Done can't finish
the last two early, so only Cancel helps there: `hasCreationAwaitingClick()` is `true` for all four.

`finishCreationDraft` returns `null` even when it saved the shape. Take the new annotation from
`AnnotationEventCreated`. A polygon with fewer than three corners, or a polyline with fewer than two, is
dropped.

### Let the user pick a file

`STAMP` and `ATTACHMENT` ask your app for the file. Without a picker, a tap does nothing.

<!-- sample: Annotations.kt#file-picker -->
```kotlin
viewer.annotations(document).setFilePicker(object : AnnotationFilePicker {
    // chooseDocument shows your document picker. null means the user backed out.
    override suspend fun pick(request: AnnotationFilePromptRequest): AnnotationPickedFile? {
        val uri = withContext(Dispatchers.Main) { chooseDocument(request.accept) } ?: return null
        return AnnotationPickedFile(context.contentResolver, uri)
    }
})
```

`accept` is a list of MIME types with commas between them, `image/png,image/jpeg,application/pdf`
for a stamp, and `null` for any file. The request also has the `toolId`, the `subtype`, the `page` and the `point` of the
tap, so you can show your own pictures for one tool and the system's files for another. `setFilePicker(null)` takes the
picker away again. If the user changes the tool while your picker is open, the
file is dropped.

### Show where it lands

With a mouse or a stylus, `NOTE` and `ATTACHMENT` show a half transparent preview
under the pointer. [`AnnotationOverlay`](compose-reader.md#compose-the-pieces) draws it if hover
reaches the document's pointer hub. From your own pointer code, call
`drafts.hoverGhost(tool, point, page)`, and `drafts.clearGhost()` when the pointer leaves. The preview has the tool's
defaults of the moment, so it follows `updateDefaults`. When it comes from the hub, it hides over an annotation and
for a user who may not create any.

The form's field tools show one from the start too. Shapes, lines and text boxes start without a preview. Turn it on with the tool's `ghost` member:
`tools.register("""{"id": "square", "ghost": true}""")`. `true` draws it at half opacity, `{"opacity": 0.3}` at another
one, and `false` turns it off, for `note` too. It shows what a tap would make, and
a shape's tool needs a `clickCreate` for that, so `POLYGON` and `INK` have none. It goes away during a drag. `STAMP` never shows one on Android, whatever its `ghost` says.

### Make your own tool

A tool can start from another one:

<!-- sample: Annotations.kt#custom-tool -->
```kotlin
val redPen = ToolId("red-pen")
val registration = viewer.annotations(document).tools.register(
    """{"id": "red-pen", "extends": "ink", "defaults": {"color": "#d0021b", "strokeWidth": 2}}""",
)
viewer.interaction(document).activateTool(redPen)
// registration.unregister() takes the tool away again.
```

`extends` copies the tool as registered, without what `updateDefaults` changed. A later change to that tool doesn't
reach the copy, and entries under `tools` in the settings apply from first to last. `flags` sets flags such as `{"print": false}` on what it
draws, and `clickCreate` is `false` or what a tap draws: `{"width": 40, "height": 40}`, or `{"length": 80}` for a
line. The middle of it lands on the tap. Add `"anchor": "top-left"` to put a box's top left corner there, or
`"start"` or `"end"` for that end of a line, and `"rotation"` in degrees to draw the line at an angle. An entry
with the `id`
of a built-in tool changes that one, and puts the tool's registered defaults back over what
`updateDefaults` set. Unregistering does so again, so call `updateDefaults` after either. An unknown `extends`, or a default the kind doesn't have,
throws. A stamp tool can bring its own picture, so a tap places that and asks for no file: extend `stamp` and add
`"source": {"kind": "bytes", "source": {"$bytes": "…"}}` with a PNG, a JPEG or a one-page PDF as base64. Nothing
checks it when you register the tool, and with a picture it can't read a tap places nothing. For a picture you
hold as bytes, [`drafts.armStamp`](stamps.md#place-a-picture) is simpler. The tool belongs to one document, so register it after each open, or list it under `tools`
in the [settings](#change-the-settings) for all of them. For a tool that isn't an annotation, see
[Make a tool of your own](commands-and-tools.md#make-a-tool-of-your-own).

An entry can also set these. With `extends`, a member you leave out comes from the other tool, except `preset` and
`meta`. An entry that changes a tool keeps every member it leaves out, those two included.

| Member | What it sets | Without it and without `extends` |
|---|---|---|
| `subtype` | The kind of annotation the tool makes, such as `square` | The `id` |
| `preset` | The name its defaults are kept under. Tools with the same one share them, so `updateDefaults` on one changes both | The `id` |
| `cursor` | The cursor for a mouse or a stylus, as a CSS name. Your app [shows it](commands-and-tools.md#read-the-cursor) | `crosshair` |
| `ghost` | The [preview under the pointer](#show-where-it-lands): `true`, `false` or `{"opacity": 0.3}` | `false` |
| `upright` | `true` turns what the tool places so that it reads level on a page that's shown turned. `false` places it along the page before its rotation | `false` |
| `afterCreate` | `select`, `editText` and `tool`, as in the [settings](#change-the-settings), for this tool alone. A key that neither it nor the tool it extends has follows the setting | The setting |
| `source` | The picture a tap places, as above, or `{"kind": "prompt", "accept": "image/png"}` to ask your [file picker](#let-the-user-pick-a-file). The picker gets `accept`, and `null` when you leave it out | No file |
| `enables` | What the tool does with a touch, as a list of tags. Yours replaces the whole list | Nothing, so the tool does nothing |
| `selection` | What the tool makes of selected text. `{"kind": "markup"}` marks it with the tool's `subtype`, `{"kind": "text-edit", "operation": "insert"}` puts a caret after it, and `"replace"` strikes it out and adds the caret | Nothing |
| `ink` | How a pen [joins and straightens strokes](#join-and-straighten-ink-strokes): `{"groupStrokesMs": 800}` for the wait, and `"straighten": {"deviationThreshold": 0.15, "axisSnapDegrees": 15}` | Neither |
| `fieldsKind` | The kind whose properties `tools.properties(id)` lists for a style panel | The `subtype` |
| `meta` | An object of your own, for a toolbar say. Read it back from `toolJson` of `tools.tool(id)` | None |

These two go in the settings, each with a label for a toolbar in its `meta`:

<!-- sample: Annotations.kt#review-tools -->
```kotlin
val viewer = PdfViewer(
    ViewerConfigBuilder().interaction().selection().annotation(
        """
        {
          "tools": [
            {"id": "question", "extends": "note",
             "defaults": {"contents": "Please check: ", "icon": "help", "color": "#ffb300"},
             "meta": {"label": "Question", "color": "#ffb300"}},
            {"id": "terms", "extends": "link",
             "defaults": {"target": {"kind": "uri", "uri": "https://example.com/terms"}},
             "meta": {"label": "Link to the terms"}}
          ]
        }
        """,
    ),
)
```

`tools.tools()` lists every annotation tool, yours included, and `tools.tool(id)` gives one, or `null` for an unknown
id. This toolbar has a button for each tool with a label, and a slider for the line width of the active one. A second tap
on a button goes back to the pointer. Pass it `session.tools`:

<!-- sample: AnnotationPanels.kt#tool-bar -->
```kotlin
@Composable
fun AnnotationToolBar(session: PdfReaderModel.Session, tools: ToolModel, modifier: Modifier = Modifier) {
    val scope = rememberCoroutineScope()
    val active by tools.activeToolId.collectAsState()
    val usable by tools.usable.collectAsState()
    LaunchedEffect(tools) { tools.run() } // keeps `usable` current, which a ToolPicker does otherwise
    val buttons by produceState(emptyList<Pair<ToolId, JsonObject>>(), session) {
        try {
            value = session.viewer.annotations(session.document).tools.tools().mapNotNull { tool ->
                val meta = Json.parseToJsonElement(tool.toolJson).jsonObject["meta"] as? JsonObject
                meta?.takeIf { "label" in it }?.let { ToolId(tool.id) to it }
            }
        } catch (e: PdfException) {
            Log.w("Reader", e.detail)
        }
    }
    Row(modifier, verticalAlignment = Alignment.CenterVertically) {
        for ((id, meta) in buttons) {
            val enabled = id in usable || id == active
            val color = meta["color"]?.jsonPrimitive?.contentOrNull?.let(AnnotationColor::fromHex)
            Text(
                meta.getValue("label").jsonPrimitive.content,
                Modifier
                    // A tap on the active one goes back to the pointer.
                    .clickable(enabled) { scope.launch { tools.buttonTapped(id) } }
                    .alpha(if (enabled) 1f else 0.4f)
                    .padding(12.dp),
                color = color?.let { Color(it.toColorInt()) } ?: Color.Unspecified,
                fontWeight = if (id == active) FontWeight.Bold else null,
            )
        }
        active?.let { ToolWidth(session, it, Modifier.weight(1f)) }
    }
}

/** The line width [tool] draws with next. Nothing for a tool without one. */
@Composable
fun ToolWidth(session: PdfReaderModel.Session, tool: ToolId, modifier: Modifier = Modifier) {
    val scope = rememberCoroutineScope()
    var width by remember(session, tool) { mutableStateOf<Float?>(null) }
    LaunchedEffect(session, tool) {
        try {
            val defaults = Json.parseToJsonElement(session.viewer.annotations(session.document).tools.defaults(tool))
            width = ((defaults as? JsonObject)?.get("strokeWidth") as? JsonPrimitive)?.floatOrNull
        } catch (e: PdfException) {
            Log.w("Reader", e.detail) // the pointer isn't an annotation tool, for example
        }
    }
    Slider(
        value = width ?: return,
        onValueChange = { width = it },
        modifier = modifier,
        valueRange = 0.5f..30f,
        onValueChangeFinished = {
            scope.launch {
                try {
                    val changes = buildJsonObject { put("strokeWidth", width) }
                    session.viewer.annotations(session.document).tools.updateDefaults(changes.toString(), tool)
                } catch (e: PdfException) {
                    Log.w("Reader", e.detail)
                }
            }
        },
    )
}
```

Extending a built-in tool saves you the tags. If you start from nothing, give `annotation-draw` and `annotation-edit` to
draw, `annotation-place` and `annotation-edit` to place an icon or a stamp, or `text-select` and `annotation-edit` to mark text.
A tool that marks text also needs `selection`. With the tags alone it selects text and marks nothing, and
`drafts.createFromSelection` throws `not-found` for it.

`upright` is `true` in the built-in tools for rectangles, ellipses, lines, distances, calibration, text boxes, callouts,
stamps, notes and attached files, and in every form field tool. It's `false` in the others. Set it if you need the other way, but don't
read it: `AnnotationTool.upright` is `false` for every tool in this version, even for one that turns what it places, and
`toolJson` leaves it out.

## Select and group

How a tap or a drag selects is in
[Select, move and resize annotations](compose-reader.md#select-move-and-resize-annotations). In a
view of your own that sends its touches to the hub, holding Shift adds to the selection, and a drag
over an empty part of the page selects what it touches.

From code:

<!-- sample: Annotations.kt#select -->
```kotlin
val selection = viewer.annotations(document).selection
// A select that finds nothing keeps the old selection, so clear that first.
selection.clear()
// Everything the area touches. select(refs) and selectAll(page) do it by ref and by page.
selection.select(area, page)
if (selection.canGroup()) selection.group()
selection.rotate(90.0)
// Selects the copies, so what follows changes those.
if (selection.canDuplicate()) selection.duplicate(offset = Point(24.0, 0.0))
selection.clear()
```

`select(refs, adding = true)` adds to what's selected, and `selectAll()` without a page takes the whole document.
Selecting one member of a group selects all of it. An area has to touch what an annotation draws: one inside a
rectangle without a fill doesn't select the rectangle, and neither does a box the user drags there.

A group is selected, moved and deleted as one, but one that holds a mark on text can't be moved. It needs at least two annotations on one page.
`ungroup()` splits it. The PDF stores a group the way Acrobat does, so it's one there too. `rotate` turns the selection about its middle, except kinds that don't turn,
such as marks on text. `resetRotation()` puts everything upright again. What would stick out of the page after either
is moved in just far enough, and several keep their distances. Undoing a `duplicate` selects the originals again. Without an `offset`, copies
land 10 points to the right and down, or to the left or up where that keeps them on the page.
`create(..., select = true)` selects what you create.

### Add a menu

This composable is a row of buttons for the selection:

<!-- sample: AnnotationMenu.kt#menu -->
```kotlin
@Composable
fun AnnotationMenu(session: PdfReaderModel.Session, modifier: Modifier = Modifier) {
    val scope = rememberCoroutineScope()
    val now by produceState<MenuState?>(null, session) {
        try {
            val annotations = session.viewer.annotations(session.document)
            suspend fun read() {
                val selected = annotations.selected()
                value = MenuState(
                    canUpdate = selected.any { annotations.canUpdate(it.annotationRef) },
                    // A mark on text can't be moved, so its copy would stay hidden on top of it.
                    canDuplicate = annotations.selection.canDuplicate() && selected.all { annotations.isMovable(it.annotationRef) },
                    canDelete = selected.any { annotations.canDelete(it.annotationRef) },
                    onlyText = selected.isNotEmpty() && selected.all { it.freeText != null },
                )
            }
            coroutineScope {
                launch(start = CoroutineStart.UNDISPATCHED) {
                    annotations.observeEvents().collect {
                        if (it is AnnotationEventSelectionChanged || it is AnnotationEventUpdated) read()
                    }
                }
                read()
            }
        } catch (e: PdfException) {
            Log.w("Reader", e.detail)
        }
    }

    @Composable
    fun Item(label: String, enabled: Boolean, action: suspend (AnnotationSelectionCapability) -> Unit) {
        BasicText(
            label,
            Modifier
                .clickable(enabled) {
                    scope.launch {
                        try {
                            action(session.viewer.annotations(session.document).selection)
                        } catch (e: PdfException) {
                            Log.w("Reader", e.detail)
                        }
                    }
                }
                .alpha(if (enabled) 1f else 0.4f)
                .padding(12.dp),
        )
    }
    val can = now ?: return
    Row(modifier.background(Color.White)) {
        // JSON, because the selection can hold several kinds and each has a color.
        Item("Red", can.canUpdate) { it.update("""{"color": "#d0021b"}""") }
        if (can.onlyText) Item("Bold", can.canUpdate) { it.toggle(AnnotationTextFormat.BOLD) }
        Item("Duplicate", can.canDuplicate) { it.duplicate() }
        Item("Delete", can.canDelete) { it.delete() }
    }
}

private class MenuState(val canUpdate: Boolean, val canDuplicate: Boolean, val canDelete: Boolean, val onlyText: Boolean)
```

The outline in [Select, move and resize annotations](compose-reader.md#select-move-and-resize-annotations) shows it
once for the whole selection, in a `Popup` under the last selected annotation, or over it when there's no room. The
buttons take their own taps, so using one doesn't clear the selection. A popup isn't cut off at the reader's edge, so
while the annotation is at the bottom edge the menu can lie over what's below the reader.

Over an annotation, the menu covers the place of its rotation handle, 32 dp above the box. If people turn annotations by
hand in your app, leave a gap of more than that there. No call gives one box around several annotations: to place the
menu by all of them, unite the `rect`s of `annotations.selected()` on the page.

For a hardware keyboard, the `annotation:delete` command answers to Delete and Backspace. No command
puts an armed stamp away, so call `drafts.disarmStamp()` from your own handling of Escape. See
[Run commands from a hardware keyboard](commands-and-tools.md#run-commands-from-a-hardware-keyboard).

## What people may change

| Ask | Before you show |
|---|---|
| `canCreate()` | Drawing tools |
| `canUpdate(ref)` | Style controls |
| `canDelete(ref)` | A delete button |
| `isMovable(ref)` and `canUpdate(ref)` | Handles. The first is `false` for marks on text. |
| `selection.canGroup()`, `canUngroup()`, `canDuplicate()` | Those buttons |

The answers combine the user's [permissions](permissions.md) with the annotation's
[flags](annotation-types.md#fields-every-kind-has), except three. `isMovable` is `true` for a
locked annotation of a kind that moves, and `canGroup()` and `canUngroup()` check the permission and not
the lock. Flags bind people and not code: `update`, `delete` and `duplicate`
work on a locked annotation. Gestures respect the lock, and so do `update`, `delete`, `rotate` and
`updateLink` on `selection`, except that `update` still changes flags and text. `toggle`, for bold, italic
and underline, looks at `lockedContents` instead. `duplicate`, `group` and `ungroup` on `selection` don't look at either, so ask `canDuplicate()`
before the first, and `canUpdate(ref)` for each selected annotation before the other two. To unlock one, patch it with
`AnnotationCommonFields(locked = false)`.

The `editable` setting limits by kind what people can change by hand. `update`, `delete` and `rotate` on
`selection` follow it too, and skip the kinds it leaves out without an error. `canUpdate` and `canDelete`
don't know about it, and no other call tells, so keep the list you set and compare. People can still select and comment
on a kind it leaves out, and `selection.props()` is empty for it. Changing one kind into another by hand takes both in
the list. Your own `annotations.update` and `annotations.delete` ignore the setting. It writes nothing into the PDF, so
another app still lets people change everything.

## Change the settings

Pass settings as JSON to `annotation(settingsJson)` when you build the viewer, or change them while
it runs:

<!-- sample: Annotations.kt#settings -->
```kotlin
viewer.annotations(document).updateSettings(
    """
    {
      "editable": ["free-text", "text"],
      "afterCreate": {"tool": "default"},
      "snap": {"alignment": false}
    }
    """,
)
```

They apply to every open document, except `tools`. `settings()` reads them, and `resetSettings()` goes back to what
the viewer was built with.

| Key | Default | What it does |
|---|---|---|
| `editable` | `true` | Which kinds people can change by hand: `true`, `false` or a list of kinds. A measurement counts by its intent, such as `line-dimension`. |
| `afterCreate` | `{"select": true, "tool": "stay", "editText": true}` | What happens after drawing. `"tool": "default"` goes back to the pointer. |
| `snap` | alignment on within 6 pixels, rotation to quarter turns within 4 degrees | Snapping while people drag. `{"alignment": false, "rotation": false}` turns it off. |
| `chrome` | | Handles, outline and guides |
| `tools` | `[]` | Tools to add or change, as for `register`. Read when a document opens: for one that's already open, use `tools.register`. |

An annotation the user moves snaps to the edges and middles of the page and of the other annotations
on it. Resizing doesn't snap, and neither do icons that keep their size, such as notes.

| Key of `snap` | Default | What it does |
|---|---|---|
| `alignment` | `true` | Snaps to edges and middles during a move |
| `alignmentThresholdPx` | `6` | How near that has to be, in dp on the screen, so it feels the same at every zoom |
| `rotation` | `true` | Snaps to angles during a turn |
| `rotationAngles` | `[0, 90, 180, 270]` | Those angles |
| `rotationThresholdDeg` | `4` | How near a turn has to be, in degrees |

`updateSettings("""{"snap": {"rotationAngles": [0, 45, 90, 135, 180, 225, 270, 315]}}""")` also stops at 45 degrees.
Your list replaces the default one. In a view of your own that passes `Modifiers` with its samples, holding Shift
switches snapping off. `PdfReader` and `StageReader` don't report Shift.

The library doesn't draw handles or an outline, so most of `chrome` only describes them for a
drawing of your own. These parts change what a touch hits, drawn or not: `handles.size` (8),
`handles.hitSize` (24), and `enabled`, `offset` (32) and `hitSize` (24) of `rotationHandle`. For a finger
the two hit sizes count double, and for a mouse they count as given. All of these are dp on the screen, the same at
every zoom. Below a `hitSize` of 24 the handles get hard to touch.

The rest of `chrome` changes nothing by itself. Read it from `settings()` if your drawing should follow it:

| Key of `chrome` | Members and defaults |
|---|---|
| `accent` | `null`. The color for the outline and handles where theirs is `null` |
| `outline` | `color` `null`, `style` `"solid"`, `width` `1` |
| `handles` | `shape` `"square"`, `fill` `"#ffffff"`, `stroke` `null` |
| `rotationHandle` | `size` `10`, `stalk` `true` for the line down to the box, `fill` and `stroke` `null` |
| `guides`, `marquee`, `textOutline`, `readout` | Snapping lines, the selection box, the outline while typing, and the angle while turning. Nothing on Android draws them. |

Where a touch finds a handle depends on the kind:

| Selected | Resize handles | Rotation handle |
|---|---|---|
| A rectangle, ellipse, stamp or text box | The corners and the middle of each side | Yes |
| A link, or a redaction mark over an area | The same | No |
| A line, polyline or polygon | One on each point, and for a distance one more at each end of its arrow line | Yes |
| A callout | Those of its box, one at the tip and one at the bend | No |
| Ink | None | Yes |
| A mark on text, a caret, a note or an attached file | None | No |
| Several on one page | The corners and sides of one box around them all, if each is a rectangle, ellipse, stamp, text box, line, polyline, polygon or ink; otherwise none | On that box, in the same case |

A box has eight resize handles on its outline, one at each corner and side. While a side is shorter than six
handles on screen, 48 dp by default, only the four at the corners are there. They stand half a handle outside
the box, so there's room inside to grab it, and closer in where the page ends. Draw yours in the same places.

The guide lines while something snaps, and the angle while it turns, can't be read, so you can't draw those.

## Join and straighten ink strokes

Strokes drawn soon after each other become one annotation. The ink tool waits 800 ms for the next
stroke. Change that, or have strokes straightened, with `tools.setInkBehavior`.

<!-- sample: Annotations.kt#ink-behavior -->
```kotlin
val tools = viewer.annotations(document).tools
// This puts the tool's registered color and width back, so set your own with updateDefaults afterwards.
// Unregister the result to undo the behavior, which puts them back again.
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
// The kept libraries that didn't load, or null when the store can't be read.
val skipped = try {
    val restored = stamps.restore(store)
    withContext(Dispatchers.IO) { store.list() }.map { it.id } - restored.toSet()
} catch (e: PdfException) {
    Log.w("Stamps", e.detail) // go on without the kept ones
    null
} catch (e: HostException) {
    Log.w("Stamps", e.toString()) // what the store itself throws
    null
}
// Writes each changed library from now on, until the registration is unregistered or the viewer is destroyed.
// Never one that didn't load: a new library with the same id would replace the kept file.
val saving = skipped?.let { stamps.persist(store, except = it) }
```

`restore` throws when your store does, as `FileStampLibraryStore` does when the folder or a file in it can't be
read. No kept library loads then. Catch it, so the stamps your app ships still load, but don't call `persist` in
that run: importing a library under the same id, such as `standard`, would overwrite the kept file. Nothing the
user changes is kept in that run, so tell them. The same goes for when only the sample's own `store.list()`
fails, though the kept libraries have loaded by then. Creating a `FileStampLibraryStore` throws `IOException` when it can't
make the folder, which the sample doesn't catch.

`restore` also skips a library it can't import, without saying so. The sample compares the ids it returns with
those in the store, and leaves the missing ones out of `persist`, so their files stay as they are. A library you
create or import under one of those ids isn't kept either, in this run or a later one, while the file is there.
When `skipped` isn't empty, tell your user, and use another id for new stamps.

Run this once per viewer, before you import or create a library. A kept library whose id is already taken loads
under a new one.

[Use stamps](stamps.md) places pictures, turns them, and shows a picker.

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

[Measure on a page](measurements.md) covers scales, units, areas and labels.

## Redact content

Enable `redaction`, `interaction`, and `annotation`. Add `search` to mark matches as in this
example, or `selection` to mark selected text. Use the started `viewer` and open `document`
from a suspend function. Review the pending marks before you apply them in your UI.

<!-- sample: Annotations.kt#redaction -->
```kotlin
// Marks are redaction annotations: wait until the annotations are in.
viewer.annotations(document).whenSynced()
val redaction = viewer.redaction(document)
// Marking needs the search plugin. The marks stay pending, for review, until applied.
val marks = redaction.markMatches(SearchQuery(text = "ACCOUNT-1234"))
println("${marks.size} marks")
// Ask first: the apply calls don't check the user's permissions.
if (!redaction.canApply()) return null
// Throws now, before anything is redacted, if this save is refused, as it is for a signed document.
viewer.save(document, SaveMode.REWRITE)
// Applies every redaction mark in the document, these and any it had before. It can't be undone.
redaction.applyAll()
// An incremental save keeps the original bytes before the edits, redacted text included.
// REWRITE writes a file without them.
val redacted = viewer.save(document, SaveMode.REWRITE)
```

> Important: `applyAll` commits every pending redaction in this document and can't be undone.
> Export with `SaveMode.REWRITE`. An incremental save keeps the original revisions, including
> the original text. A signed document refuses a rewrite but not the apply, and `applyAll` doesn't
> check the user's permissions, so make both checks before you apply, as here. Even a rewrite can hold
> [the original of a redacted picture](redaction.md#pictures-that-stay-in-the-file),
> [the hidden text of a scan](redaction.md#hidden-text-that-stays-in-a-scan) or
> [the same words elsewhere](redaction.md#what-gets-removed), such as in a comment or a link.

[Redact a document](redaction.md) covers marking by hand, the label over a redaction, and what gets
removed.

## Find the right part of the capability

`AnnotationCapability` covers the document's annotations as a whole and hands out four parts:

- `selection` selects and edits the selected annotations. Its `update`, `delete` and
  `updateLink` return an `AnnotationBatchResult` instead of throwing for one that failed. One they skipped, such as a
  locked one, is in `applied` too. The other
  calls that change annotations, such as `rotate` and `group`, throw.
- `tools` reads and writes each tool's defaults. Tools that share a preset share their defaults.
- `drafts` drives the plugin's own drawing and typing from your controls.
- `threads` holds replies, review statuses, marks and links. `threads.reply(ref, text)` answers
  a comment, and each reply is an annotation of its own.

For a list or an inspector, read the rows with `list()` and read them again after a created,
updated, deleted, reordered or resynced event. `AnnotationModel` in `embedpdf-models` holds only
whether the user may read and create annotations, for enabling your controls. For moving and
resizing by touch, see the [Compose reader guide](compose-reader.md).
