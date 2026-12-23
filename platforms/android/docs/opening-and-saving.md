# Open and save documents

Start a [`PdfViewer`] before you open a PDF. The viewer keeps a tab for each document and returns
a `DocumentInfo` snapshot when you open one. Keep its ID or pass the snapshot to a capability
accessor. Use `viewer.document(id)` when you need fresh state.

[`PdfViewer`]: https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/embedpdf/com.embedpdf/-pdf-viewer/index.html

## Open bytes

In a suspend function, pass your PDF `bytes` to a started `viewer`. Use `name` to label the tab.

<!-- sample: OpeningAndSaving.kt#open-bytes -->
```kotlin
// Bytes that aren't a PDF throw `operation-failed`. A protected PDF opens LOCKED instead of throwing.
val document = viewer.open(bytes, name = "report.pdf")
if (document.status == DocumentStatus.LOCKED) {
    println("${document.name} needs a password")
} else {
    println("${document.name}: ${document.pageCount} pages")
}
```

A failed open also leaves a tab with status `FAILED`. Find it in `viewer.documents()` and close it.

> Note: A locked PDF opens with status `LOCKED`. The open can succeed even when you supply the
> wrong password. Wait for `READY` before calling plugins that need the document's contents.

An open also makes its tab the active one, unless you pass `activate = false`. Calls that take an
optional document act on the active tab when you leave it out.

## Open a URL or a content URI

The default `HttpDocumentFetcher` fetches URLs. Supply your own instance to configure the
connection before each request. This suspend function takes the bearer `token` you want to
send. It closes the new viewer on failure. On success, the caller takes ownership of the
returned viewer and closes it when finished.

<!-- sample: OpeningAndSaving.kt#open-url -->
```kotlin
// The fetcher carries every URL open; `configure` runs on each connection before it connects.
val viewer = PdfViewer(
    ViewerConfigBuilder().render(RenderConfig()),
    HttpDocumentFetcher { connection -> connection.setRequestProperty("Authorization", "Bearer $token") },
)
try {
    viewer.start()
    // An HTTP failure throws, as `not-found` for a 404, and leaves a FAILED tab.
    val document = viewer.open(URL("https://example.com/report.pdf"))
    println(document.pageCount)
} catch (e: Throwable) {
    viewer.close() // nobody else holds it yet
    throw e
}
return viewer
```

Use retry when an open fails on a started `viewer` you already own and keep open. Retry reuses
the tab's recorded source and options. A successful retry can change the tab's ID, so use the
returned document. Close the loading tab to cancel a retry. Cancelling the coroutine leaves the
retry running.

<!-- sample: OpeningAndSaving.kt#retry -->
```kotlin
val failed = viewer.documents().filter { it.status == DocumentStatus.FAILED }
// Keep what retry returns: the engine may give the reopened tab a new id.
return failed.map { viewer.retry(it) }
```

For a URI from the system picker or a share intent, pass your Android `context` and its `uri`
to a viewer using `ContentResolverDocumentFetcher`. Keep access to the URI for as long as you
need to read it, including any later retry. The caller owns the viewer this function returns.
If the open fails, the function closes the new viewer before passing the error to its caller.

<!-- sample: OpeningAndSaving.kt#open-content-uri -->
```kotlin
// Reads `content:`, `file:` and `android.resource:` Uris; anything else goes to HttpDocumentFetcher.
val viewer = PdfViewer(
    ViewerConfigBuilder().render(RenderConfig()),
    ContentResolverDocumentFetcher(context.contentResolver),
)
try {
    viewer.start()
    viewer.open(uri, name = "picked.pdf")
} catch (e: Throwable) {
    viewer.close() // nobody else holds it yet
    throw e
}
return viewer
```

For the manifest and cleartext settings for URL opens, see [Package your app](getting-started.md#package-your-app).

## Unlock a PDF

Pass your started `viewer`, PDF `bytes`, and an `askForPassword` callback that returns the
password or `null` if the user cancels. The callback can use `wrongBefore` to display an error on
the next prompt.

<!-- sample: OpeningAndSaving.kt#password -->
```kotlin
suspend fun openProtected(
    viewer: PdfViewer,
    bytes: ByteArray,
    askForPassword: suspend (wrongBefore: Boolean) -> String?,
): DocumentInfo? {
    var document = viewer.open(bytes, name = "protected.pdf")
    var wrongBefore = false
    while (document.status == DocumentStatus.LOCKED) {
        val password = askForPassword(wrongBefore)
        if (password == null) {
            viewer.close(document)
            return null
        }
        try {
            viewer.unlock(document, password)
            // A DocumentInfo is a snapshot: read the tab again to see it unlocked.
            document = viewer.document(document.id) ?: return null
        } catch (e: PdfException) {
            // A wrong password is `permission-denied`, and the tab stays locked.
            if (e.code != PdfException.Code.PERMISSION_DENIED) throw e
            wrongBefore = true
        }
    }
    return document
}
```

If you already have a `password`, pass it with the `bytes` to the started `viewer` and check the
returned tab's status.

<!-- sample: OpeningAndSaving.kt#password-up-front -->
```kotlin
// A wrong password doesn't throw: the document opens LOCKED, as it does with none.
val document = viewer.open(bytes, name = "protected.pdf", password = password)
val unlocked = document.status == DocumentStatus.READY
```

If you follow `observeDocumentEvents()` instead, a protected document arrives as
`DocumentEventLocked`. Its `passwordProvided` is `true` when a password was given and didn't unlock
it, and `false` when none was given.

A protected PDF stays protected when you save it, in both save modes and with the same password.
No call adds, changes or removes a password.

## Fetch documents yourself

`HttpDocumentFetcher` runs each request on a background thread and times out after 60 seconds
of connecting or reading. Its `configure` block can change both timeouts, as well as the headers
above. To fetch some other way, such as through your app's HTTP client or a cache, implement
[`DocumentFetcher`] and pass it to `PdfViewer`.

[`DocumentFetcher`]: https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/embedpdf/com.embedpdf/-document-fetcher/index.html

<!-- sample: OpeningAndSaving.kt#custom-fetcher -->
```kotlin
class AppDocumentFetcher(
    private val scope: CoroutineScope,
    private val download: suspend (url: String) -> Pair<Int, ByteArray>,
) : DocumentFetcher {
    override fun fetch(url: String, completion: DocumentFetchCompletion): DocumentFetchCancellation {
        val request = scope.launch {
            try {
                val (status, body) = download(url)
                // Any status, a 404 included: the viewer decides what it means.
                completion.finish(status.toUShort(), body)
            } catch (e: Throwable) {
                completion.failWith(HostFailure(e))
            }
        }
        return object : DocumentFetchCancellation {
            // Called when the loading tab closes.
            override fun cancel() = request.cancel()
        }
    }
}
```

Answer the completion once. Pass every HTTP status to `finish` with its body, because the viewer
decides what each one means: a 404 becomes `not-found`, a 401 or 403 `permission-denied`, and any
other failure `operation-failed`, each with a `FAILED` tab. Use `failWith` when no
response arrived. The viewer calls `cancel()` when the loading tab closes. Give the fetcher a
`scope` that lives as long as the viewer does.

> Note: These interfaces come from the engine's generated bindings, so their shape follows the
> engine and `fetch` is a callback, not a suspend function.

## Save a PDF or just its edits

In a suspend function, pass the started `viewer`, its open `document`, and the destination
`output` file. Saving an incremental PDF keeps the original revisions and signature history.

<!-- sample: OpeningAndSaving.kt#save -->
```kotlin
// Saving needs `doc.download` in the viewer's scope.
if (!viewer.canDownload(document)) return
// INCREMENTAL, the default, appends the edits after the original bytes and keeps signatures valid.
// REWRITE writes a smaller file without the history, and a signed document refuses it.
val bytes = viewer.save(document, SaveMode.INCREMENTAL)
writeWhole(output, bytes)
```

`writeWhole` replaces the file only once the new one is complete, so a full disk doesn't cost the
reader their last save:

<!-- sample: OpeningAndSaving.kt#write-whole -->
```kotlin
suspend fun writeWhole(output: File, bytes: ByteArray) = withContext(Dispatchers.IO) {
    // The old file stays until the new one is complete. Every step throws when it fails.
    // Each save writes a file of its own, so two at once can't mix.
    val partial = File.createTempFile("save", ".new", output.absoluteFile.parentFile)
    try {
        FileOutputStream(partial).use { stream ->
            stream.write(bytes)
            stream.fd.sync()
        }
        Os.rename(partial.path, output.path)
    } catch (e: Throwable) {
        partial.delete()
        throw e
    }
}
```

The save that finishes last wins, so run saves to one file one after another.

> Important: If you use the Compose form layer, flush [pending form drafts](forms-and-signatures.md#save-or-sign-with-open-editors)
> before saving. For redaction, [apply the marks and rewrite](annotations.md#redact-content)
> so the original revisions don't carry the redacted content into the output.

A save doesn't end the editing. The document stays open with its undo history, and each save
writes the document as it stands then. A second incremental save holds the first one's edits too:
it appends everything changed since the open to the bytes you opened, not to the file you saved
last.

Use `saveLayer` if your app stores edits and the base PDF separately. In a suspend function, keep
the byte-for-byte `original` PDF from before any edits, then use the started `viewer` and the edited
`document` to save a layer and restore it over that base.

<!-- sample: OpeningAndSaving.kt#save-layer -->
```kotlin
// The layer holds the edits alone, and needs the original PDF to open again.
val layer = viewer.saveLayer(document)

// Later, in this viewer or another one:
val restored = viewer.open(base = original, layer = layer, name = "report.pdf")
```

Saving is always your call. Nothing saves on its own, and the viewer never writes back to the
file, URL or content URI a document came from: edits you don't save are gone when the tab closes.
`save` and `saveLayer` both return a `ByteArray`, and your app sends it to wherever the document
lives, on disk or on your server. To write back to a content URI, you need write access to it,
which `ACTION_OPEN_DOCUMENT` grants when the provider supports writing. Open the stream with
`contentResolver.openOutputStream(uri, "wt")`: the `t` truncates, so a shorter save doesn't leave
the old file's tail behind.

## Finish what's in progress

`save` and `saveLayer` first wait for changes already on their way to the engine, such as an undo
you just called. They also finish an ink drawing that waits for its next stroke, and write text
you sent with `drafts.draftContents`. Three things aren't in the file unless you commit them
first:

- Text in a form layer's open editor. Call `session.form?.commitDrafts()`.
- A polygon or polyline the user is still clicking. Call `drafts.finishCreationDraft()`, or leave
  the shape out. A callout or a distance line that waits for its next click is left out too, and
  only that click finishes it. `drafts.hasCreationAwaitingClick()` is true while any of them
  waits.
- Text in an editor of your own that you haven't sent to `drafts.draftContents` yet.

`drafts` is `viewer.annotations(document).drafts`. A stroke whose finger or pen is still down
isn't in the file either, and no call commits it.

> Note: A change the engine refuses doesn't fail the save. The file is written without it, and an
> annotation's refusal arrives as `AnnotationEventWriteFailed` from `observeEvents()`.

## Know when there's something to save

There's no unsaved-changes flag. `viewer.observeStateRevisions()` isn't one, because a scroll is a
revision too. Neither is `canUndo()` on the history capability, which stays true after a save.
Keep a flag of your own from the events of the plugins you install. This one needs `annotation`
and `form`:

<!-- sample: OpeningAndSaving.kt#unsaved-changes -->
```kotlin
class UnsavedChanges {
    private val _hasChanges = MutableStateFlow(false)
    val hasChanges: StateFlow<Boolean> = _hasChanges.asStateFlow()

    /** Run it in one coroutine for as long as the document is open, and cancel that to stop. */
    suspend fun observe(viewer: PdfViewer, document: DocumentInfo) {
        val annotations = viewer.annotations(document).observeEvents().filter { event ->
            event is AnnotationEventCreated || event is AnnotationEventUpdated ||
                event is AnnotationEventDeleted || event is AnnotationEventReordered
        }
        val form = viewer.form(document).observeEvents().filter { event ->
            event is FormEventValueChanged || event is FormEventFieldCreated ||
                event is FormEventFieldUpdated || event is FormEventFieldDeleted
        }
        val pages = viewer.observeDocumentEvents().filter { event ->
            event is DocumentEventPagesChanged && event.documentId == document.id
        }
        merge(annotations, form, pages).collect { _hasChanges.value = true }
    }

    private val saving = Mutex()

    // One at a time, or an older save could finish last and replace a newer one.
    suspend fun save(viewer: PdfViewer, document: DocumentInfo, output: File) = saving.withLock {
        // Cleared first, so a change made while the save runs sets it again.
        val hadChanges = _hasChanges.getAndUpdate { false }
        try {
            val bytes = viewer.save(document)
            writeWhole(output, bytes)
        } catch (e: Throwable) {
            if (hadChanges) _hasChanges.value = true
            throw e
        }
    }
}
```

Launch `observe` before the user can edit, since it sees only the changes made while it collects.
Merge in a flow for each other plugin that edits: outline, attachments, metadata, redaction and
signatures each have an `observeEvents()` of their own. The flag errs on the side of asking. A
drawing that the save itself finishes can report a change after the flag was cleared, and an undo
back to the saved state still counts as one.

## Close a tab and release the viewer

In a suspend function, pass the `document` you want to close to its `viewer`. When you're done with
the whole viewer, wait for `destroy()` before releasing the native handle with `close()`.

<!-- sample: OpeningAndSaving.kt#close -->
```kotlin
viewer.close(document)
// Every capability for the document now throws `instance-closed`.

// When the app is done with the viewer:
viewer.destroy()
viewer.close()
```

Edits you haven't saved are gone when a tab closes. `closeAll()` closes every tab in order. Calling
`viewer.close()` without `destroy()` stops the engine but skips the orderly close, so no closed
events arrive.

A capability keeps its viewer alive for as long as you hold it, so dropping your reference to the
viewer doesn't shut it down. Call `destroy()` and `close()`.
