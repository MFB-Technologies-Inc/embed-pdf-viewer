# Coordinates, identity, permissions and events

Your app owns the viewer's lifetime. Use its typed references to address the current document and
pages, and treat the info records as snapshots.

## Page coordinates

Engine geometry uses PDF points, with the origin at the top left and the y-axis pointing down on
the unrotated page. Map to display coordinates before you draw over a rotated page, then apply
your scale and the page frame's offset.

The origin is the corner of the visible part of the page, its crop box, so margins that the PDF cuts
off don't count. Turning a page, zooming and the density of the screen never change these numbers: a
position you store stays right.

In a suspend function, pass the started `viewer`, the open `document`, a search `hit`, and the width
you draw the page at in `pageWidthPixels`. The result is local to the page image.

<!-- sample: Concepts.kt#coordinates -->
```kotlin
// Engine geometry is in PDF points on the unrotated page, origin top left, y down.
val bounds = hit.bounds ?: return null
val page = viewer.page(hit.page, document) ?: return null
// PageGeometry turns it the way the page is shown.
val geometry = page.geometry
val shown = geometry.toDisplay(bounds)
// Points to pixels: the page as shown, scaled to the width you draw it at.
val scale = pageWidthPixels / geometry.displaySize.width
return Rect(shown.x * scale, shown.y * scale, shown.width * scale, shown.height * scale).toRectF()
```

A render is unrotated unless you pass a rotation in its options, and a thumbnail render always is.
`geometry.toDisplay(bitmap)` turns the image, at the cost of a second bitmap.

`geometry.toPage` goes the other way, from a point or rect on the page as shown to the engine's page
space, such as for a tap. Divide pixels by your scale first. Both directions take `PointF` and
`RectF` as well as the SDK's `Point` and `Rect`.

> Important: `PageInfo.geometry` knows only the page's own rotation. A stage can also turn the
> whole view, so over a page that a `StageReader` shows, use `visiblePage.geometry(info)`, which
> includes both.

### Numbers from other PDF tools

A PDF counts up from the bottom left, and so do most tools that read one directly. To convert a
point, you need the crop box from the file:

<!-- sample: Concepts.kt#file-coordinates -->
```kotlin
// cropLeft and cropTop are the crop box's left and top edges, read from the file.
val x = cropLeft + point.x
val y = cropTop - point.y // the file counts up, page space counts down
```

If the crop box starts at 0,0, as it often does, `cropTop` is `PageInfo.height` and `cropLeft` is 0.
The library doesn't tell you the crop box, so read it with the other tool. The way back is `x = fileX - cropLeft` and
`y = cropTop - fileY`.

A box `[x1 y1 x2 y2]` in the file, with `x1` at its left and `y2` at its top, is
`Rect(x1 - cropLeft, cropTop - y2, x2 - x1, y2 - y1)` here. Take a page with the media box `[0 0 612 792]` and the crop box
`[36 36 576 756]`: `cropLeft` is 36 and `cropTop` is 756. A highlight the file puts at `[108 600 300 620]` reads here as
`Rect(72.0, 136.0, 192.0, 20.0)`. Back again, `x1 = cropLeft + x`, `y2 = cropTop - y`, `x2 = x1 + width` and `y1 = y2 - height`. No
function converts a `Quad` between the two: convert each of its four corners as a point.

A destination from another tool needs the same: no function does it, so convert its point with the crop box of the page it goes to. A crop box
that reaches past the media box is cut back to it here, and `width` and `height` are the size of what's left. Lengths, such as a line's
width or a font size, are points in both and stay as they are.

### Values in page space

The `rect`, corners and points of annotations, text segments, search hits, field boxes and destinations are all in page space, so a value
one call gives you goes into another unchanged. The `x` and `y` of a `Rect` are its top left corner. A `Quad` has `upperLeft`, `upperRight`,
`lowerLeft` and `lowerRight`, in that sense whichever app wrote the mark. Angles are degrees clockwise.

| You have | Use |
|---|---|
| A place to store, or to give to another call | Page space |
| A touch on the reader, or a view of yours over it | View coordinates, in dp: [`pageAt`, `pageToViewport`](viewing.md#know-whats-on-screen) and `localRect` |
| A pixel of a picture you rendered | Pixels: divide by the picture's `scale`. For one made with `rect`, add the rect's origin, `x = rect.x + px / scale`, and `y` the same way |
| A number from another PDF tool | The file's own space, converted as above |

### Colors

A color is an [`AnnotationColor`], such as `AnnotationColor("#ffd400")`. The string is always `#` and
six hex digits, in upper or lower case, and reads back in lower case. Anything else throws `IllegalArgumentException`. `fromHex` returns `null`
instead, for text a user typed. Opacity is a member of its own, so `fromColorInt` drops the alpha.

A PDF can also hold a color as gray or CMYK. You read it as the nearest RGB. Writing the same color
back leaves the file's own value alone, and a different one is written as RGB.

[`AnnotationColor`]: https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/embedpdf/com.embedpdf/-annotation-color/index.html

## Stable references

A document ID identifies one open tab. A `PageRef` identifies a page through reordering, and
`PageInfo.index` is its current zero-based position. Store refs when you need an action to address
the same page after an edit, not indexes: `goToPage(page)` takes a ref, and a search hit, an annotation and a link each carry their page's.
Refs are data classes, so compare them with `==` and use them as map keys or in a set. While the document is open, a deleted page's number never goes to another page. A
`SaveMode.REWRITE` can free it, and then a page added to the saved copy may get it. Read positions again after a pages-changed event.

In a suspend function, take `pages` from `viewer.pages(document)` on a started viewer with
`pageEdit` installed, and check that it has at least three entries before moving the third page.

<!-- sample: Concepts.kt#identity -->
```kotlin
// A PageRef names the page itself. An index is only where the page is now.
val third = pages[2].page
viewer.pageEdit(document).movePages(listOf(third), PageEditPlacementStart)
println(viewer.index(third, document)) // 0: the same page, now first
```

`index(page)` is -1 for a page that was deleted. `pageRevision(document)` goes up each time the page list changes, so compare it with the one
you saw last. It's -1 for a document that isn't open.

### Annotation refs

An annotation's `annotationRef` is one of two kinds. Most are an `AnnotationRefObjectNumber`: the
page, and the number the PDF gives the annotation. Some PDFs store annotations without a number, and
those get an `AnnotationRefIndex`: the page, and the position in the file as you opened it. Neither
changes while the document is open, however many others are added, moved or deleted, and a deleted annotation's ref never goes to
another one in that time. Use a ref as it
is, and don't work out the next one from it.

You can't choose a ref, or have one before the object exists. `create` returns it. If your own
record comes first, create the annotation and then store its ref with the record.

### Store a reference

The ref types aren't serializable. Store the page's `pageObjectNumber` and the annotation's
`annotObjectNumber`, and build the ref again after you reopen the file. Both save modes keep
those numbers. After a `SaveMode.REWRITE`, a new page or annotation can get the number of a deleted one, so drop
what you stored for anything that's gone. An `AnnotationRefIndex` is about the file as it was opened, so don't
store it: read the annotations again after you open a saved copy.

A name lasts longer. Every annotation can have one, `nm` in the PDF, that's unique on its page. A new
annotation gets a random name unless you give it one with
`common = AnnotationCommonFields(nm = Nullable.Value("invoice-42"))` in the draft. Creating a second
one with that name on the page throws `invalid-input`, and you can't change a name later. Other programs don't all keep to this: a
name can be missing, or be there twice on one page. Find those annotations by ref.

<!-- sample: Concepts.kt#find-by-name -->
```kotlin
val annotations = viewer.annotations(document)
annotations.whenSynced() // the list loads with the document
// pageNumber is a stored PageRef.pageObjectNumber. The name has no typed member, so read it as JSON.
return annotations.list().firstOrNull {
    it.page == PageRef(pageNumber) && JSONObject(it.fieldsJson).optString("nm") == name
}?.annotationRef
```

To tell apart what different people make, pass `annotationNamePrefix` to `open`. It's put in front of
every new random name, with or without [sync](sync.md).

### The active document

Most calls need a `document`, such as `viewer.stage(document)` and `viewer.save(document)`. A few let you
leave it out: `page`, `index`, `pageRevision`, `allows` and `canDownload` on the viewer, the calls on
`commands()`, and two checks on `stamps()`. They then use the active document, which is the last you
opened unless you call `setActive` or open with `activate = false`. That's fine with one document. With
[several](tabs.md), name it: the user can switch tabs while your coroutine waits. A capability such as
`viewer.stage(document)` stays with the document you got it for.

## Permissions

The viewer scope sets which actions your app asks the viewer to allow. Set it before you start the
viewer. The PDF's own permission flags apply only where the scope grants through `pdf.permissions`.
A permission you name yourself, such as `doc.text.copy`, is granted whatever the PDF's flags say. A
signature's restrictions still apply. A `null` scope is the engine's local
default: what the PDF's permission flags allow (`pdf.permissions`), plus what no flag governs,
such as downloading, importing annotations and form data, and certifying. An unprotected PDF
allows everything; a protected one keeps its restrictions. `["*"]` is everything.

This suspend function creates a `viewer` scoped to opens, rendering, and text search, with
render and search plugins installed. Start it before opening your document, then destroy and
close it when you're done.

<!-- sample: Concepts.kt#scope -->
```kotlin
// The scope is fixed when the viewer is made, and every document opens with it. Without one, each
// PDF's permission flags decide, plus what no flag governs; `["*"]` is everything.
val viewer = PdfViewer(
    ViewerConfigBuilder()
        .scope(listOf(DocumentPermission.OPEN, DocumentPermission.RENDER, DocumentPermission.TEXT_SEARCH).map { it.value })
        .render(RenderConfig())
        .search(SearchConfig()),
)
```

In a suspend function, use the started `viewer` and open `document` to check print and copy before
showing those controls. Use each plugin's `can*` methods for its own actions.

<!-- sample: Concepts.kt#permissions -->
```kotlin
// Whether this session may do it on this document. Use it to choose which controls to show;
// calls outside the scope are refused anyway, but for the exceptions in permissions.md.
val canPrint = viewer.allows(DocumentPermission.PRINT, document)
val canCopy = viewer.allows(DocumentPermission.TEXT_COPY, document)
```

`allows` is false for a document that is locked, failed or no longer open. While one is loading, locked or failed, `pages` is empty
too, and capabilities throw `NOT_READY`. Wait for `DocumentEventOpened`.

`DocumentPermission` is a value class, not an enum. A plugin's own permission is
`DocumentPermission("protected-display.view")`, and a newer engine can add more.

[Permissions](permissions.md) has the full list, scopes for common roles, and what each flag in a PDF
allows.

## Watch events and handle errors

Collect a flow on a scope you own. Subscriptions see new events from the time they start,
and a document capability's flow finishes when the document or viewer closes.

From a suspend function on your `CoroutineScope`, use the started `viewer` and the PDF `bytes`.
Cancel the returned `events` job when you stop listening.

<!-- sample: Concepts.kt#document-events -->
```kotlin
// A collection sees only what happens after it starts, so start it before the call.
// UNDISPATCHED makes the subscription before launch returns.
val events = launch(start = CoroutineStart.UNDISPATCHED) {
    viewer.observeDocumentEvents().collect { event ->
        when (event) {
            is DocumentEventOpened -> println("opened ${event.document.name}")
            is DocumentEventIdChanged -> println("${event.previousDocumentId} is now ${event.documentId}")
            is DocumentEventLocked -> println("${event.documentId} needs a password")
            is DocumentEventOpenFailed -> println("${event.documentId} failed: ${event.error.message}")
            is DocumentEventClosed -> println("closed ${event.documentId}")
            is DocumentEventActiveChanged -> println("active: ${event.documentId}")
            is DocumentEventPagesChanged -> println("pages changed in ${event.documentId}")
        }
    }
}
viewer.open(bytes, name = "report.pdf")
// The flow completes when the viewer is destroyed; cancel `events` to stop listening sooner.
```

`DocumentEventIdChanged` comes when a document that was loading turns out to have another id than it was given, before `DocumentEventOpened`. If you
keep something by document id, move it to the new one.

Document and plugin events are buffered until you read them, so cancel a collection you no longer
need instead of suspending it.

To keep a view current, collect `observeStateRevisions()`. It emits a number whenever the viewer's
state changes, a scroll included. Revisions carry no data and coalesce to the newest, and there's
none for the state as you found it. Treat one as "what I read is stale" and read again. Revisions
belong to the viewer, so they go on after the document closes. A read through a capability you hold
then throws `instance-closed`, and `viewer.pages(document)` throws `not-found`. In a
suspend function on your `CoroutineScope`, use a started `viewer` with the outline plugin and an
open `document`.

<!-- sample: Concepts.kt#state-revisions -->
```kotlin
val outline = viewer.outline(document)
outline.ensureLoaded() // nothing reads the bookmarks until you ask
suspend fun show() = println("${outline.rows().size} bookmarks showing")
// Subscribe first, so a change made during the first read still arrives.
val updates = launch(start = CoroutineStart.UNDISPATCHED) {
    try {
        viewer.observeStateRevisions().collect { show() }
    } catch (e: PdfException) {
        // The document closed, which ends the updates.
        if (e.code != PdfException.Code.INSTANCE_CLOSED) throw e
    }
}
show()
```

To follow a single value, such as the zoom mode or a `can*` answer, turn the revisions into a flow of that value:

<!-- sample: Concepts.kt#follow -->
```kotlin
/** What [read] gives now, and again each time it changes. Ends when the document closes. */
fun <T> PdfViewer.follow(read: suspend () -> T): Flow<T> = channelFlow {
    // Subscribed before the first read, so no change falls in between.
    launch(start = CoroutineStart.UNDISPATCHED) { observeStateRevisions().collect { send(Unit) } }
    send(Unit)
}
    .conflate()
    .map { read() }
    .distinctUntilChanged()
    .catch { e -> if (e !is PdfException || e.code != PdfException.Code.INSTANCE_CLOSED) throw e }
```

In a composable, collect it with
`remember(stage) { viewer.follow { stage.zoomMode() } }.collectAsState(null)`. Each revision costs one read, and a scroll sends
many, so keep `read` to a call or two. Get the capability before, not inside `read`: for a closed document `viewer.stage(document)` throws
`NOT_FOUND`, which `follow` passes on.

### Events of each plugin

Every capability in this table has `observeEvents()`. The cases of an event are types you can match
with `is`, such as `AnnotationEventCreated`.

| Capability | Events |
|---|---|
| `annotations` | `Created`, `Updated`, `Deleted`, `Reordered`, `Resynced`, `SelectionChanged`, `DraftChanged`, `EditingChanged`, `HoverChanged`, `ThreadChanged`, `WriteFailed` |
| `form` | `ValueChanged`, `ValidationRejected`, `FocusChanged`, `FieldCreated`, `FieldUpdated`, `FieldDeleted`, `DesignGroupChanged`, `GroupsChanged`, `Resynced` |
| `signatures` | `Signed`, `Filled`, `Cleared`, `Validated`, `ProtectionChanged`, `InvalidationPredicted`, `TargetChanged`, `SignRequested`, `InspectionRequested` |
| `stage` | `PageChanged`, `ZoomChanged`, `CameraChanged`, `MotionEnded`, `ViewportChanged`, `SettingsChanged` |
| `render` | `Invalidated`, `Completed`, `Failed` |
| `search` | `Started`, `ProgressChanged`, `Completed`, `Cancelled`, `Failed`, `ActiveHitChanged`, `Cleared` |
| `selection` | `Changed`, `Committed`, `Cleared` |
| `history` | `Undone`, `UndoFailed`, `SettingsChanged` |
| `interaction` | `ToolChanged`, `GestureStarted`, `GestureEnded`, `GestureCancelled`, `CursorChanged` |
| `commands` | `Executed`, `ExecutionFailed` |
| `link` | `Activated`, `Loaded` |
| `actions` | `Executed`, `DiagnosticReported`, `ScriptDiagnosticReported`, `ScriptFailed`, `OpenSequenceCompleted` |
| `redaction` | `PendingChanged`, `Applied` |
| `measurement` | `ScaleChanged`, `CalibrationRequested`, `CalibrationCompleted`, `CalibrationDismissed` |
| `stamps` | `LibraryChanged`, `LibraryCreated`, `LibraryUpdated`, `LibraryDeleted`, `AssetCreated`, `AssetUpdated`, `AssetDeleted`, `ArmChanged` |
| `outline`, `attachments` | `Changed`, `Resynced` |
| `metadata` | `Updated`, `Resynced`, `CustomUpdated`, `CustomResynced` |
| `shell` | `SurfaceOpened`, `SurfaceClosed`, `MenuOpened`, `MenuClosed` |
| `i18n` | `LocaleChanged`, `LocaleLoadFailed` |
| `viewManager` | `PaneCreated`, `PaneRemoved`, `FocusChanged`, `DocumentMoved` |

`Resynced` means a lot changed at once, so read everything again. Only `stage` and `history`
send an event for a change to their settings. A patch to `i18n` that switches the language sends its
`LocaleChanged`.

### When an edit is done

A call such as `create` or `update` returns once the engine has the change. An edit the user makes
with a tool shows at once and is written after. `annotations.isPending(ref)` is `true` in between,
and reads such as `get` and `list` already include it. The `Created` or `Updated` event confirms it.
If the engine refuses, the edit disappears again and you get an `AnnotationEventWriteFailed` with the
refs and the error. "In the engine" isn't "in your file": that takes a
[save](opening-and-saving.md).

### Tell an edit from an undo

Attachment and outline changes say how they came about, in `origin`:

<!-- sample: Concepts.kt#origin -->
```kotlin
viewer.attachments(document).observeEvents().collect { event ->
    if (event is AttachmentEventChanged) {
        val how = if (event.origin.undoOf == null) "by an edit" else "by an undo or a redo"
        println("${event.kind} $how: ${event.files.size} files")
    }
}
```

`origin` also has the time. Its `subject` is always `null` here, because there's no server session to take a user from. Its `kind` is always `LOCAL` in these events, because [sync](sync.md) carries only
annotations. One action can fire several events:
`origin.transaction` gives them the same `id`, with each one's place and the count. For an undo,
`origin.undoOf` is the `id` of the change it took back, and for a redo the `id` of the undo. Form events hold the same data as JSON, in
`originJson`. Annotation, metadata and redaction events have no origin. To notice that somebody else changed an
annotation, compare `modifiedBy` with the user's own id, as in [Follow every event](annotations.md#follow-every-event).

You can't name a write yourself, so match an event to your own call by the ref that call returned. The one exception is a form
`import`: the `opId` in its options JSON, 1 to 255 visible ASCII characters, becomes the transaction's `id` in the `originJson` of
its events.

An event comes once its change is applied. Your collector can run before the call that made the change has returned, or after it, so
don't count on either.

### Errors

Collect the started `viewer`'s reported errors from a coroutine to log asynchronous failures
such as listener or callback exceptions. When a fetcher throws, the viewer reports that
exception through the flow, which keeps the newest 16 for a slow collector. The pending open also fails with a `PdfException` that carries its
message.

> Important: Some callbacks have no way to report an error, and in those an exception stops the viewer's
> thread, with every document in the viewer. Catch everything in an `ActionExecutor`, an `InteractionHandler`,
> a `ToolPermission`, a `FormFocusTarget`, a `PlatformFeedback`, a `LocaleLoader`, a `SignatureTransport`,
> a `ScriptEngine`, a `CommandRunner`'s `run` and a `SignatureSigner` of your
> own. A signer's `certificateChain()` may throw, and `CommandHandler` catches for you. What a `StandardCommandsPlatform` throws fails its command, and what a
> `ViewerPlatform` throws fails that save or pick, or is reported.

<!-- sample: Concepts.kt#reported-errors -->
```kotlin
// Reports listener failures and exceptions thrown by a fetcher. A throwing fetcher also fails the open.
// The flow completes when the viewer is destroyed.
viewer.observeReportedErrors().collect { error ->
    println("reported ${error.code}: ${error.detail}")
}
```

A call to the viewer or a plugin can throw [`PdfException`]. Branch on its `code`, use its
`detail` for diagnostics, and allow unexpected errors to reach your caller. This suspend
function uses a started `viewer` and an open `document` to search.

[`PdfException`]: https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/embedpdf/com.embedpdf/-pdf-exception/index.html

<!-- sample: Concepts.kt#errors -->
```kotlin
return try {
    viewer.search(document).findAll(SearchQuery(text = "total"))
} catch (e: PdfException) {
    when (e.code) {
        // The viewer was built without the search plugin.
        PdfException.Code.UNSUPPORTED -> emptyList()
        // The document is still loading, is locked, or failed to open.
        PdfException.Code.NOT_READY -> emptyList()
        // The scope or the document's permissions refuse searching.
        PdfException.Code.PERMISSION_DENIED -> emptyList()
        else -> throw e
    }
}
```

The codes you're most likely to handle:

| `PdfException.Code` | What happened |
|---|---|
| `PERMISSION_DENIED` | The scope or the PDF's permissions refuse it, the password is wrong, or a URL answered 401 or 403. |
| `UNSUPPORTED` | The plugin isn't installed, the platform can't do it, or your app has nothing that saves or picks a file. |
| `NOT_FOUND` | What you named isn't there: a page, an annotation, a URL, or a closed document you ask the viewer for. |
| `NOT_READY` | The document is still loading, is locked, or failed to open, or you saved one that's closed. |
| `INVALID_INPUT` | The engine refused a value you passed, or a URL or a picked file gave something that isn't a PDF. |
| `CONFLICT` | The document changed under the call. |
| `INSTANCE_CLOSED` | The document of a capability you hold closed, or the viewer was destroyed. |
| `OPERATION_CANCELLED` | The work was cancelled. |
| `OPERATION_FAILED` | The work failed. `detail` says why. |
| `INVALID_STATE` | A value didn't survive the trip from the engine. In a model, `run()` isn't running. |

Damage the engine meets after the PDF has opened is `INVALID_INPUT` as well. Bytes you pass to `open` that aren't a PDF are `OPERATION_FAILED`. A change
that a signature forbids is `PERMISSION_DENIED`, the same as one the scope forbids.
[Find out what's missing](permissions.md#find-out-whats-missing) has how to tell what was refused.

`Code` is a value class, not an enum, so a newer engine can add one. Always keep an `else` branch.
The sync codes, such as `NEEDS_NEW_BASE`, are in the [sync guide](sync.md).

## Settings

Most plugins have settings, and you change them all the same way, with a patch:

<!-- sample: Concepts.kt#settings -->
```kotlin
val search = viewer.search(document)
val before = search.settings()
// Name only what changes. What you leave out stays as it is.
search.updateSettings(SearchSettingsPatch(highlight = SearchHighlightPatch(color = "#a7f3d0")))
println("${before.highlight.color} is now ${search.settings().highlight.color}")
search.resetSettings() // back to what the config gave
```

| Capability | What its settings hold |
|---|---|
| `stage` | [Layout, zoom limits, spacing](viewing.md#choose-a-layout). The only ones each document has for itself |
| `render` | [Tiles and memory](viewing.md#tune-tiles-and-memory), and the snapshot's scale |
| `search` | How a hit is shown, and the highlight colors |
| `selection` | The selection's color and handles, and how far a drag goes before it selects |
| `interaction` | The tool a newly opened document starts with |
| `annotations` | Each tool's defaults, what happens after a create, snapping. Read and patched as JSON |
| `form` | Validation, focus, how fields look, which fields can be filled. Your own field tools are here too, and only those are read when a document opens |
| `signatures` | How signing works, certifying, timestamps |
| `stamps`, `redaction`, `measurement` | A stamp's preview and dates, a mark's fill and text, the scale and its presets |
| `history` | How many steps to keep, 100 at first |
| `actions` | What links and scripts may do |
| `commands` | [Which commands are off](permissions.md#hide-or-disable-commands) |
| `i18n` | The language and its fallback |

Many can also be given when you build the viewer, in the plugin's config. These can't, so patch them once the
capability is there: everything of `interaction`, `selection`, `history` and `commands`, all of `form`
except its validation, the search colors, the identity scripts see, and everything of `render` except
`fullPage` and `debug`.

The other plugins have none. `viewer.settings()` holds an accent, a page background and a page shadow
for an interface of your own to read. The ready-made reader doesn't use them.

Which plugins there are, the scope, the identity and sync are fixed once the viewer exists. To change
one of those, make a new viewer. It starts empty, so save each document first and open the bytes again in the new one.

## Cancellation

Cancelling the calling coroutine cancels a URL or layer open, a save, and the long reads and writes
of the plugins, such as a search or an annotation change. Other calls, such as an open from bytes,
`retry` and `commands.execute`, run to their end.

The cancellation reaches the engine at once, on the cancelling thread.
The facade waits for the engine's answer and usually throws the caller's
`CancellationException` even if the work already produced a value. Use the started `viewer`
and open `document` in a suspend function to give a search two seconds and check the progress
that survives the timeout.

<!-- sample: Concepts.kt#cancellation -->
```kotlin
val search = viewer.search(document)
// Cancelling the calling coroutine cancels the call; here the timeout cancels it.
val result = withTimeoutOrNull(2.seconds) { search.search(SearchQuery(text = "total")) }
if (result == null) {
    // The scan stopped, and the hits it found so far stay in the session.
    println("${search.hitCount()} hits before the timeout")
}
```

> Important: A cancelled edit, signing, outline change, metadata update, attachment add, or save may
> have landed before you see the cancellation. Read the state again.

> Note: URL, URI, and layer opens close their tabs if cancellation reaches the discard check
> in time. If cancellation arrives after that check and before you resume, the tab can stay
> open. A plain byte-array open has no cancellation token or automatic tab discard.

> Note: `RedactionCapability.markMatches` returns what the kernel resolved if cancellation
> arrives after the call started. You can receive an empty list if no hit was found, or the marks
> if marking already finished. The caller observes its cancellation at its next suspension.
> Cancellation before the call starts still throws immediately.

> Note: If you also use the Swift SDK, its cancelled tasks receive the result returned
> by the engine. Swift task cancellation is cooperative.

## Memory and storage

There's no cache to clear by hand. The render plugin keeps whole-page pictures, up to about 128 MiB for each open
document, and lets them go when the document closes. Three more things outlive a single call, and they're yours to
manage.

The models module's `ThumbnailModel` keeps the 128 thumbnails used most recently, up to about
128 MiB, for as long as you hold the model. It doesn't respond to `onTrimMemory`: drop your
reference to the model to free them.

`FileStampLibraryStore` writes one PDF per stamp library into the directory you give it, and the
files stay across runs. While `StampCapability.persist` is running, `deleteLibrary` removes the
library's file too. Anything else in that directory, the directory included, is the app's to
remove.

`HttpDocumentFetcher` uses `HttpURLConnection`, which caches responses only when your app installs
an `HttpResponseCache`. If it does, and a document shouldn't reach disk, set
`connection.useCaches = false` in the fetcher's `configure` block.

## Profile the viewer

The package marks its longer calls as async trace sections, which a system trace in Android Studio
or Perfetto shows: `EmbedPDF.open`, `EmbedPDF.pages`, `EmbedPDF.save`, `EmbedPDF.search`,
`EmbedPDF.hits` and `EmbedPDF.renderPage`. Trace a release build on a device. An emulator's
timings say little about a phone. Before Android 12, a release build records these sections only if
your manifest has `<profileable android:shell="true" />` (Android 10 and 11) or your app calls
`androidx.tracing.Trace.forceEnableAppTracing()`, which needs `androidx.tracing:tracing` in your
app's dependencies.

## What the reader has and what you build

`PdfReader` draws the common parts of a viewer. Everything else is a capability you call from your
own controls. "Set up" means that the reader shows it once you turn it on.

| Feature | In `PdfReader` | What you build | Guide |
|---|---|---|---|
| Pages, zoom, thumbnails | Yes | Nothing | [Viewing](viewing.md) |
| Search | Yes | Nothing | [Text](text.md) |
| Selecting and copying text | Yes | Nothing | [Text](text.md) |
| Links | Yes | What opens a web address | [Links and actions](links-and-actions.md) |
| Outline, attachments, undo | Set up, with the plugin in `configure` | Nothing. The panels edit too: for read-only ones, leave `doc.outline.modify` and `doc.attachments.modify` out of the [scope](permissions.md) | [Document structure](document-structure.md) |
| Drawing, shapes and markup | Set up, with `Feature.TOOLS` and `tools` | Selection handles, a style panel | [Annotations](annotations.md) |
| Filling in forms | Set up, with `Feature.FORMS` | Nothing | [Fill in forms](forms-and-signatures.md) |
| Designing forms | No | The controls | [Build forms](build-forms.md) |
| Comments | No | The list, the editor and replies | [Comments](comments.md) |
| Stamps | No | The picker | [Stamps](stamps.md) |
| Signatures | No | The signing dialog and the list | [Signatures](signatures.md) |
| Redaction | No | The marks' controls and the apply button | [Redaction](redaction.md) |
| Measuring | No | The tools and the scale dialog | [Measurements](measurements.md) |
| Snapshots | The tool works, no box is drawn | The box, and where the picture goes | [Viewing](viewing.md#take-a-snapshot) |
| Moving, turning and adding pages | No | The controls | [Document structure](document-structure.md#read-and-edit-pages) |
| Several documents | No | The tab bar | [Tabs](tabs.md) |
| Opening and saving | No | The file picker and the save button | [Open and save](opening-and-saving.md) |

Some things have no call in the Android library: printing, flattening pages into plain content,
drawing an annotation your own way, and reading the page labels a PDF gives its pages. For printing,
[render the pages](viewing.md#render-a-page-yourself) and hand them to Android's `PrintManager`.

### Extend it

You can't register a plugin of your own. You can add to the ones there are: your own commands and
tools, an executor for actions, a script engine, translations, a place to keep stamps, and a fetcher
that opens addresses. [Commands and tools](commands-and-tools.md) and [Plugins](plugins.md) show how.

### A calm reading screen

You don't have to use all of it. This reader shows one page at a time, two on a wide window, and
nothing else:

<!-- sample: Viewing.kt#calm-model -->
```kotlin
val model = PdfReaderModel(
    features = setOf(PdfReaderModel.Feature.LINKS),
    configure = {
        it.stage(
            StageConfig(
                settings = StageSettingsPatch(
                    flow = StageFlow.PAGED,
                    layout = StageLayout.HORIZONTAL,
                    zoom = ZoomSpecMode(ZoomMode.FIT_PAGE),
                ),
                responsive = listOf(
                    StageResponsiveRule("wide", StageBoxQuery(minWidth = 840.0), StageSettingsPatch(spread = StageSpreadMode.EVEN)),
                ),
            ),
        )
    },
)
```

`StageReader` draws the pages without a toolbar. Start the model as in
[Getting started](getting-started.md), then show it and keep the user's place:

<!-- sample: Viewing.kt#calm-reader -->
```kotlin
val phase by model.phase.collectAsState()
val session = (phase as? PdfReaderModel.Phase.Ready)?.session ?: return
LaunchedEffect(session) {
    val stage = session.reader.stage
    try {
        if (savedPage in session.pages.indices) {
            stage.goToPageIndex(savedPage, StageGoToOptions(behavior = StageScrollBehavior.INSTANT))
        }
        stage.observeEvents().collect { event ->
            if (event is StageEventPageChanged) onPage(event.event.pageIndex.toInt())
        }
    } catch (e: PdfException) {
        Log.w("Reader", e.detail) // the document closed, say
    }
}
StageReader(session.reader, Modifier.fillMaxSize())
```

Keep `savedPage` wherever your app keeps its state. The sample goes there before it listens, so the
first page never overwrites it. The pages keep their own colors, also
in [dark mode](appearance.md#support-dark-mode).

With one small bar for the pages, the zoom, the contents and search, the same idea is still a quiet screen. Make its
model with search and the outline, and nothing that draws on the document:

<!-- sample: Concepts.kt#quiet-model -->
```kotlin
PdfReaderModel(
    features = setOf(PdfReaderModel.Feature.SEARCH),
    configure = {
        it.outline().stage(
            StageConfig(settings = StageSettingsPatch(flow = StageFlow.PAGED, zoom = ZoomSpecMode(ZoomMode.FIT_PAGE))),
        )
    },
)
```

Show this once the model's phase is `Ready`, in `key(session)` so that another document starts fresh. `openLink` is in
[Open links safely](links-and-actions.md#open-links-safely):

<!-- sample: Concepts.kt#quiet-screen -->
```kotlin
@Composable
fun QuietScreen(session: PdfReaderModel.Session) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val stage = session.reader.stage
    val search = session.search
    val index by session.reader.pageIndex.collectAsState()
    val camera by session.reader.camera.collectAsState()
    var showsContents by remember { mutableStateOf(false) }
    var showsSearch by remember { mutableStateOf(false) }
    val outline by produceState<OutlineModel?>(null, session) {
        value = try {
            OutlineModel(session.viewer, session.viewer.outline(session.document))
        } catch (e: PdfException) {
            Log.w("Reader", e.detail) // the document closed, say
            null
        }
    }
    fun move(action: suspend StageCapability.() -> Unit) {
        scope.launch {
            try {
                stage.action()
            } catch (e: PdfException) {
                Log.w("Reader", e.detail)
            }
        }
    }

    Column(Modifier.fillMaxSize()) {
        if (showsSearch && search != null) SearchBar(search, onActiveHit = { scope.launch { search.revealActiveHit() } })
        Box(Modifier.weight(1f)) {
            StageReader(session.reader, Modifier.fillMaxSize()) { visiblePage ->
                val info = session.pageInfo(visiblePage) ?: return@StageReader
                if (search != null) SearchHighlightOverlay(search, visiblePage, info, Modifier.fillMaxSize())
            }
            outline?.takeIf { showsContents }?.let { bookmarks ->
                Surface(Modifier.fillMaxSize()) {
                    OutlinePanel(bookmarks) { activation ->
                        showsContents = false // the stage has moved to the bookmark's page
                        if (activation is LinkActivationUri) openLink(context, activation.uri)
                    }
                }
            }
        }
        Row(Modifier.horizontalScroll(rememberScrollState()), verticalAlignment = Alignment.CenterVertically) {
            TextButton(onClick = { showsContents = !showsContents }) { Text("Contents") }
            TextButton(onClick = { showsSearch = !showsSearch }) { Text("Search") }
            IconButton(onClick = { move { previousPage() } }) { Text("<") }
            Text("${index + 1} of ${session.pages.size}")
            IconButton(onClick = { move { nextPage() } }) { Text(">") }
            IconButton(onClick = { move { zoomOut() } }) { Text("-") }
            Text("${((camera?.zoom ?: 1.0) * 100).roundToInt()}%")
            IconButton(onClick = { move { zoomIn() } }) { Text("+") }
        }
    }
}
```

### Accessibility

The reader names the page area and says "Page 3 of 12" for each page. TalkBack can scroll it, read
the labels of the toolbar, the thumbnails and the outline, fill in form fields by their names and
values, and copy selected text.

It can't read the text on a page, nor the annotations. If your users need the text, get it with
[text extraction](text.md) and show it in a view of your own.
