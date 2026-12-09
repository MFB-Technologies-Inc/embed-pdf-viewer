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

> Note: A locked PDF opens with status `LOCKED`. The open can succeed even when you supply the
> wrong password. Wait for `READY` before calling plugins that need the document's contents.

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
withContext(Dispatchers.IO) { output.writeBytes(bytes) }
```

> Important: If you use the Compose form layer, flush [pending form drafts](forms-and-signatures.md#save-or-sign-with-open-editors)
> before saving. For redaction, [apply the marks and rewrite](annotations.md#redact-content)
> so the original revisions don't carry the redacted content into the output.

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
