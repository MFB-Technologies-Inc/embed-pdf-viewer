# Coordinates, identity, permissions and events

Your app owns the viewer's lifetime. Use its typed references to address the current document and
pages, and treat the info records as snapshots.

## Page coordinates

Engine geometry uses PDF points, with the origin at the top left and the y-axis pointing down on
the unrotated page. Map to display coordinates before you draw over a rotated page, then apply
your scale and the page frame's offset.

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

## Stable references

A document ID identifies one open tab. A `PageRef` identifies a page through reordering, and
`PageInfo.index` is its current zero-based position. Store refs when you need an action to address
the same page after an edit. A deleted page's number never goes to another page. Read positions again after a pages-changed event.

In a suspend function, take `pages` from `viewer.pages(document)` on a started viewer with
`pageEdit` installed, and check that it has at least three entries before moving the third page.

<!-- sample: Concepts.kt#identity -->
```kotlin
// A PageRef names the page itself. An index is only where the page is now.
val third = pages[2].page
viewer.pageEdit(document).movePages(listOf(third), PageEditPlacementStart)
println(viewer.index(third, document)) // 0: the same page, now first
```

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
// the viewer checks every call anyway.
val canPrint = viewer.allows(DocumentPermission.PRINT, document)
val canCopy = viewer.allows(DocumentPermission.TEXT_COPY, document)
```

`allows` is false for a document that is locked, failed or no longer open.

`DocumentPermission` is a value class, not an enum. A plugin's own permission is
`DocumentPermission("protected-display.view")`, and a newer engine can add more.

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

Collect the started `viewer`'s reported errors from a coroutine to log asynchronous failures
such as listener or callback exceptions. When a fetcher throws, the viewer reports that
exception through the flow, which keeps the newest 16 for a slow collector. The pending open also fails with a `PdfException` that carries its
message.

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
| `UNSUPPORTED` | The plugin isn't installed, or the platform can't do it. |
| `NOT_FOUND` | What you named isn't there: a page, an annotation, a URL, or a closed document you ask the viewer for. |
| `NOT_READY` | The document is still loading, is locked, or failed to open, or you saved one that's closed. |
| `INVALID_INPUT` | The engine refused a value you passed, or a URL answered with something that isn't a PDF. |
| `CONFLICT` | The document changed under the call. |
| `INSTANCE_CLOSED` | The document of a capability you hold closed, or the viewer was destroyed. |
| `OPERATION_CANCELLED` | The work was cancelled. |
| `OPERATION_FAILED` | The work failed. `detail` says why. |
| `INVALID_STATE` | A value didn't survive the trip from the engine. In a model, `run()` isn't running. |

`Code` is a value class, not an enum, so a newer engine can add one. Always keep an `else` branch.
The sync codes, such as `NEEDS_NEW_BASE`, are in the [sync guide](sync.md).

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

> Important: A cancelled edit, outline change, metadata update, attachment add, or save may have
> landed before you see the cancellation. Read the state again.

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

There's no cache to clear by hand. Three things do outlive a single call, and they're yours to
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
