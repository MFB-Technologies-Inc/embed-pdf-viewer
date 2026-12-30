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
Cancelling the coroutine doesn't stop an open from bytes, so the tab can still appear there. [Unlock
a PDF](#unlock-a-pdf) shows how to close it in that case.

> Note: A locked PDF opens with status `LOCKED`. The open can succeed even when you supply the
> wrong password. Wait for `READY` before calling plugins that need the document's contents.

An open also makes its tab the active one, unless you pass `activate = false`. The first tab in an empty
viewer becomes active either way. Calls that take an
optional document act on the active tab when you leave it out.

The viewer gives each document its `id`, and no `open` takes one of yours. To find a document by your own key, keep a map
from that key to the `id`. Take the `id` from what `open` or [`retry`](#open-a-url-or-a-content-uri) returns, not from the loading tab: it can change, and no
event says so.

`name` is only the tab's label. Without it `DocumentInfo.name` is `null`, for a URL too, so pass the last part of the address or the name the provider
gives. `pageCount` means something only once the status is `READY`. With no document open, `activeDocument()` is `null` and `documents()` is empty.

There's no call that opens a list. Open the files in a loop, and decide what a failure means for
the rest:

<!-- sample: OpeningAndSaving.kt#open-several -->
```kotlin
val opened = mutableListOf<DocumentInfo>()
for ((name, bytes) in files) {
    try {
        opened += viewer.open(bytes, name = name, activate = false)
    } catch (e: PdfException) {
        println("$name didn't open: ${e.detail}") // its FAILED tab stays until you close it
    }
}
opened.firstOrNull()?.let { viewer.setActive(it) }
```

[Show several documents](tabs.md) puts a tab bar over them.

### Large files

A PDF is read whole before its first page shows, whether it comes from bytes, a URL or a content
URI, and it stays in memory until its tab closes. A `file:` URL opens too, but that also reads the
whole file, and there's no way to fetch one in parts. `save` also returns the whole file, so for a
moment the app holds both. For a file of hundreds of megabytes, close other documents first, and
don't keep your own copy of the bytes after `open` returns. To show progress while a download runs,
write a [fetcher of your own](#fetch-documents-yourself).

A document has room for 8,000,000 numbered objects, and an edit that needs one past that throws `CONFLICT`. Trying again doesn't
help. `SaveMode.REWRITE` keeps the numbers that are in use, so it frees only those above the highest one. An [`extract`](document-structure.md#split-a-pdf) of all the pages counts from the start again, but it
leaves out the bookmarks and the document's own files.

Once a document is open, the reader shows a spinner on a page that takes a moment to draw. See
[While a page loads](viewing.md#while-a-page-loads).

### Where the file goes

The file stays in the app's memory. The SDK writes no copy to disk and uploads nothing. A URL's
response can reach the disk if your app installs an HTTP cache:
[Memory and storage](concepts.md#memory-and-storage) says how to keep a document out of it.

## Open a URL or a content URI

The default `HttpDocumentFetcher` fetches URLs. Supply your own instance to configure the connection
before each request. The block runs for every URL the viewer opens, whatever its host, so check the
address before you add a secret. This suspend function takes the bearer `token` you want to send. It
closes the new viewer on failure. On success, the caller takes ownership of the returned viewer and
closes it when finished. For a session cookie, add a `Cookie` header from your `CookieManager` in the same place.

<!-- sample: OpeningAndSaving.kt#open-url -->
```kotlin
// The fetcher carries every URL open; `configure` runs on each connection before it connects.
val viewer = PdfViewer(
    ViewerConfigBuilder().render(RenderConfig()),
    HttpDocumentFetcher { connection ->
        // Only to your own server and only over HTTPS, or whoever runs the other host gets the token.
        if (connection.url.protocol == "https" && connection.url.host == "example.com") {
            connection.setRequestProperty("Authorization", "Bearer $token")
        }
    },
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
the tab's recorded source and options, and runs your fetcher and its `configure` block again, so read the current token there instead of keeping one. A successful retry can change the tab's ID, so use the
returned document. Close the loading tab to cancel a retry. Cancelling the coroutine leaves the
retry running.

<!-- sample: OpeningAndSaving.kt#retry -->
```kotlin
val reopened = mutableListOf<DocumentInfo>()
for (tab in viewer.documents().filter { it.status == DocumentStatus.FAILED }) {
    try {
        // Keep what retry returns: the engine may give the reopened tab a new id.
        reopened += viewer.retry(tab)
    } catch (e: PdfException) {
        println("${tab.name} failed again: ${e.detail}")
    }
}
return reopened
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

A PDF that's shared from another app, through an intent filter, or dropped on the reader comes as such a URI too. A drop needs its permission first. Put
this on the reader, and let `onDrop` call `viewer.open(uri)`:

<!-- sample: OpeningAndSaving.kt#drop-to-open -->
```kotlin
@Composable
fun Modifier.opensDroppedPdf(onDrop: suspend (Uri) -> Unit): Modifier {
    val activity = LocalActivity.current
    val scope = rememberCoroutineScope()
    val latest by rememberUpdatedState(onDrop)
    val target = remember(activity) {
        object : DragAndDropTarget {
            override fun onDrop(event: DragAndDropEvent): Boolean {
                val drop = event.toAndroidDragEvent()
                val uri = drop.clipData?.takeIf { it.itemCount > 0 }?.getItemAt(0)?.uri ?: return false
                // Another app's file can be read only between this and the release.
                val access = activity?.requestDragAndDropPermissions(drop)
                scope.launch {
                    try {
                        latest(uri) // viewer.open(uri), with a ContentResolverDocumentFetcher
                    } catch (e: PdfException) {
                        Log.w("Reader", e.detail) // not a PDF, say
                    } finally {
                        access?.release()
                    }
                }
                return true
            }
        }
    }
    return dragAndDropTarget({ "application/pdf" in it.mimeTypes() }, target)
}
```

For the manifest and cleartext settings for URL opens, see [Package your app](getting-started.md#package-your-app).

## Unlock a PDF

Pass your started `viewer`, PDF `bytes`, and an `askForPassword` callback that returns the
password or `null` if the user cancels. The callback can use `wrongBefore` to display an error on
the next prompt. The tab closes if the user gives up, the coroutine is cancelled or a later
call fails. If the open itself fails, its `FAILED` tab stays, as with any open.

<!-- sample: OpeningAndSaving.kt#password -->
```kotlin
suspend fun openProtected(
    viewer: PdfViewer,
    bytes: ByteArray,
    askForPassword: suspend (wrongBefore: Boolean) -> String?,
): DocumentInfo? {
    var tab: DocumentInfo? = null
    var unlocked = false
    try {
        // Not cancellable, so a tab that opened is always known and can be closed.
        withContext(NonCancellable) { tab = viewer.open(bytes, name = "protected.pdf") }
        var document = tab ?: return null
        var wrongBefore = false
        while (document.status == DocumentStatus.LOCKED) {
            val password = askForPassword(wrongBefore) ?: return null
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
        // The open itself can't be cancelled, so a cancel that came during it counts here.
        currentCoroutineContext().ensureActive()
        unlocked = true
        return document
    } finally {
        // The user gave up, the coroutine was cancelled, or a call after the open failed.
        if (!unlocked) tab?.let { closeTab(viewer, it) }
    }
}
```

`closeTab` closes the tab even in a cancelled coroutine, where a plain `viewer.close(document)`
wouldn't be sure to run:

<!-- sample: OpeningAndSaving.kt#close-tab -->
```kotlin
suspend fun closeTab(viewer: PdfViewer, document: DocumentInfo) = withContext(NonCancellable) {
    try {
        viewer.close(document)
    } catch (e: PdfException) {
        // `instance-closed` means the viewer closed first, and the tab with it.
        if (e.code != PdfException.Code.INSTANCE_CLOSED) throw e
    }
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
it, and `false` when none was given. It doesn't say which of a PDF's two passwords would do.

A protected PDF stays protected when you save it, in both save modes and with the same password. No
call adds or changes a password. Copying pages out does lose it: the PDFs that `extract` makes have
none. See [Split a PDF](document-structure.md#split-a-pdf).

A PDF can have two passwords, and `unlock` takes either. The user password opens the document with
the restrictions its author set, such as no copying. The owner password lifts them. You can't tell `unlock` to take only that one, so check what you
need afterwards. `unlock` works
only while the tab is `LOCKED`, and throws `invalid-input` on an open document. That includes a PDF
that opens without a password but has restrictions. To lift those, save what you need, close the tab
and open the PDF again with `password` set to the owner password. No call says which one was used,
so ask [`viewer.allows`](concepts.md#permissions) about the action you care about.

## Say who is editing

Give the viewer an identity if the app knows its user. New annotations get the display name as
their author, permissions that end in `:self` compare against the `userId`, and
[sync](sync.md) keeps each account's unsent edits apart.

<!-- sample: OpeningAndSaving.kt#identity -->
```kotlin
val viewer = PdfViewer(
    ViewerConfigBuilder()
        .identity(SyncIdentity(userId = accountId, displayName = displayName))
        .interaction()
        .annotation(),
)
```

The identity is fixed for the viewer's life. When another user signs in, destroy the viewer and
make a new one. It isn't a login: the SDK doesn't check who the user is. No call reads it back, so keep the `SyncIdentity` you passed.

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
other failure `operation-failed`, each with a `FAILED` tab.
A successful response that isn't a PDF, such as a sign-in page, fails with `invalid-input`. Use `failWith` when no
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
// REWRITE writes a new file without the history, and a signed document refuses it.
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

When in doubt, use `INCREMENTAL`: it's the faster one and never touches the original bytes. `REWRITE` leaves out the earlier versions and what
nothing in the PDF refers to any more. The file can still come out larger.

> Important: If you use the Compose form layer, flush [pending form drafts](forms-and-signatures.md#save-or-sign-with-open-editors)
> before saving. For redaction, [apply the marks and rewrite](annotations.md#redact-content)
> so the original revisions don't carry the redacted content into the output. A redacted picture
> [needs more care](redaction.md#pictures-that-stay-in-the-file), and so does
> [a scan](redaction.md#hidden-text-that-stays-in-a-scan).

A save doesn't end the editing. The document stays open with its undo history, and each save
writes the document as it stands then. A second incremental save holds the first one's edits too:
it appends everything changed since the open to the bytes you opened, not to the file you saved
last.

An incremental save of a document nobody changed normally gives you the bytes you opened. A few files
come back different, such as one with stray bytes before its PDF header. An annotation you add and delete again leaves the opened bytes too. Two edits leave a few hundred bytes
behind even when you take them back, by hand or with undo: a text box in a PDF without form fonts, and turning a page that doesn't state its rotation. So don't
compare bytes to find out whether something changed. `REWRITE` never gives you the same bytes. It drops the earlier versions, but it can still hold a page, comment or attached file
you removed: see [Read and edit pages](document-structure.md#read-and-edit-pages). It can also hold the
original of [a picture you redacted](redaction.md#pictures-that-stay-in-the-file).

Use `saveLayer` if your app stores edits and the base PDF separately. In a suspend function, keep
the byte-for-byte `original` PDF from before any edits, then use the started `viewer` and the edited
`document` to save a layer and restore it over that base.

> Important: Signing changes the base. A layer saved after a signature holds only what came after it, and
> doesn't open over `original`. Once the document is signed, call `save` and keep those bytes as the new
> base.

A layer holds only the edits, so it stays small whatever the size of the PDF. To start without edits, open the PDF itself: `open(base, layer)` needs a layer. Two
documents over the same base each keep a copy of it in memory.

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

### Save through your app

`saveDocument` saves with your app's own way of storing a file, and tells you how it ended:

<!-- sample: Platform.kt#save-document -->
```kotlin
return try {
    when (viewer.saveDocument(document)) {
        SaveOutcome.SAVED -> true
        SaveOutcome.CANCELLED -> false // the user went back, and nothing was written
    }
} catch (e: PdfException) {
    println("not saved: ${e.detail}") // your saver's own error arrives here too
    false
}
```

`SAVED` means that your app stored the file. After `CANCELLED` or an error the document still has its unsaved changes. The viewer keeps count
of that for itself, and your app can't read it: to show whether there's something to save, keep
[a flag of your own](#know-when-theres-something-to-save) and clear it only on `SAVED`. `saveDocument` takes the same `mode`
as `save`, and needs `doc.download`. Without anything that saves files it throws `unsupported`.

What stores the file is a `ViewerFileSaver`, one of four parts of a `ViewerPlatform`: what your app does for the viewer outside it. Take the
interfaces you need. The viewer finds out from them what your app does.

| Interface | Used for |
|---|---|
| `ViewerFileSaver` | `saveDocument`, and the [`document:download` and `snapshot:save` commands](plugins.md#use-the-standard-commands) unless a commands platform saves files |
| `ViewerFilePicker` | The picture for the [stamp tool](annotations.md) and other tools that need a file |
| `ViewerUriOpener` | [Every address the user follows](links-and-actions.md#open-every-address-in-one-place) |
| `ViewerAlertPresenter` | What a script in the document says. The words are the PDF's: show them as plain text |

<!-- sample: Platform.kt#app-platform -->
```kotlin
/** Does for the viewer what only the app can. Leave out an interface, and the viewer knows the app doesn't do it. */
class AppPlatform(
    private val context: Context, // the application's: the viewer keeps this object
    private val chooseDestination: suspend (fileName: String) -> Uri?,
    private val choosePicture: suspend () -> Uri?,
    private val showMessage: suspend (String) -> Unit, // returns once the message is closed
) : ViewerUriOpener, ViewerFileSaver, ViewerFilePicker, ViewerAlertPresenter {
    override suspend fun openUri(address: String, documentId: String?) {
        openLink(context, address)
    }

    override suspend fun saveFile(file: ViewerFile, context: SaveFileContext): SaveOutcome {
        // The user went back. The document then stays unsaved.
        val destination = chooseDestination(file.name) ?: return SaveOutcome.CANCELLED
        withContext(Dispatchers.IO) {
            val stream = this@AppPlatform.context.contentResolver.openOutputStream(destination, "wt")
                ?: throw IOException("can't write to the chosen file")
            stream.use { it.write(file.bytes) }
        }
        return SaveOutcome.SAVED
    }

    override suspend fun pickFile(request: PickFileRequest): ViewerFile? {
        if (request.kind != PickFileKindStamp) return null // the stamp tool's picture is all this app offers
        val picture = choosePicture() ?: return null
        return ViewerFile(context.contentResolver, picture)
    }

    override suspend fun alert(message: String, title: String?, documentId: String?) {
        showMessage("This document says: $message")
    }
}
```

<!-- sample: Platform.kt#set-platform -->
```kotlin
// Once, before the first open. The viewer keeps it until you set another one or null.
viewer.setPlatform(platform)
```

With a [`PdfReaderModel`](compose-reader.md) there's no viewer before the first open: the model starts it. Set the platform on `session.viewer` at
`Phase.Ready`, before you show `PdfReader`:

<!-- sample: Platform.kt#set-platform-reader -->
```kotlin
// The model starts a viewer of its own, and another one for an open after close().
model.phase
    .mapNotNull { (it as? PdfReaderModel.Phase.Ready)?.session?.viewer }
    .distinctUntilChanged()
    .collect { viewer -> viewer.setPlatform(platform) }
```

Start this in the `ViewModel`'s scope before the first open. A document with a password is unlocked in `PdfReader`, so there the reader is
already on screen when the platform is set.

Write a file over the document only when `context.kind` is `SaveFileKindDocument`. A picture of part of a page comes to the same function.

With a `StandardCommandsPlatform` that saves files set too, the two commands give their file to that one, and `saveDocument` still goes to your
`ViewerFileSaver`. Pass `savesFiles = false` to `setCommandsPlatform` to send all of them to your saver.

Return `SAVED` once the file is stored, and `CANCELLED` when the user cancels. Everything you
throw fails the save with your error, a `CancellationException` and a `withTimeout` that ran out included. Saves of one document
take turns without a time limit, so always answer, and never call `saveDocument` for the same document in there: neither would end. Cancelling
the coroutine that called `saveDocument` stops the save until your app has the file. After that only your `saveFile` ends it.

The viewer lives longer than an activity, so the dialog can't belong to the platform. This class keeps the question in a `ViewModel`, and
the composable shows Android's "Save as" screen for it. Pass `questions::ask` as `chooseDestination`:

<!-- sample: Platform.kt#destination-questions -->
```kotlin
/** Asks where a file goes, one question at a time. Keep it beside the viewer, in a ViewModel. */
class DestinationQuestions {
    class Question(val fileName: String) {
        val id: String = UUID.randomUUID().toString()
        val answer = CompletableDeferred<Uri?>()
    }

    private val turns = Mutex()
    private val _current = MutableStateFlow<Question?>(null)
    val current: StateFlow<Question?> = _current.asStateFlow()

    suspend fun ask(fileName: String): Uri? = turns.withLock {
        val question = Question(fileName)
        _current.value = question
        try {
            question.answer.await()
        } finally {
            _current.value = null
        }
    }
}

/** Shows the system's "Save as" screen for each question. Put it where it's always composed. */
@Composable
fun DestinationDialog(questions: DestinationQuestions) {
    val question by questions.current.collectAsState()
    // Saved, so that a rotation doesn't open the screen a second time.
    var asked by rememberSaveable { mutableStateOf<String?>(null) }
    val saveAs = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("*/*")) { uri ->
        questions.current.value?.answer?.complete(uri) // null when the user went back
    }
    LaunchedEffect(question) {
        val next = question ?: return@LaunchedEffect
        if (next.id == asked) return@LaunchedEffect
        asked = next.id
        try {
            saveAs.launch(next.fileName)
        } catch (e: ActivityNotFoundException) {
            next.answer.completeExceptionally(e) // otherwise the save would wait for good
        }
    }
}
```

While no `DestinationDialog` is composed, a save waits for it. If Android ends your process while the screen is open, the save is lost
and leaves an empty file where the user chose to put it.

## Share or print a copy

To hand the PDF to another app, write the bytes to a file and share it through a `FileProvider`,
which `androidx.core` has. This suspend function takes your `activity`, the `viewer` and the
`document`. A context that isn't an activity can't start the share sheet without
`FLAG_ACTIVITY_NEW_TASK`:

<!-- sample: OpeningAndSaving.kt#share -->
```kotlin
if (!viewer.canDownload(document)) return
val bytes = viewer.save(document)
// The name the other app shows. Yours, not the PDF's.
val file = File(activity.cacheDir, "shared/report.pdf")
withContext(Dispatchers.IO) { file.parentFile?.mkdirs() }
writeWhole(file, bytes)
val uri = FileProvider.getUriForFile(activity, "${activity.packageName}.files", file)
val send = Intent(Intent.ACTION_SEND)
    .setType("application/pdf")
    .putExtra(Intent.EXTRA_STREAM, uri)
    .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
activity.startActivity(Intent.createChooser(send, null))
```

Declare the provider in your manifest with the authority the code uses, `${applicationId}.files`,
and list `<cache-path name="shared" path="shared/" />` in its paths file. The copy stays in the
cache folder until you or the system delete it. If the file name comes from the document, remove
slashes and other path characters first.

To let the user choose where to save instead, ask with the system's own dialog, which proposes the name you give it:

<!-- sample: OpeningAndSaving.kt#save-as -->
```kotlin
/** Asks where to save, then writes the document there. [scope] outlives the screen, such as a viewModelScope. */
@Composable
fun SaveAsButton(viewer: PdfViewer, document: DocumentInfo, scope: CoroutineScope, onSaved: (Uri) -> Unit, onFailed: (Exception) -> Unit) {
    val resolver = LocalContext.current.applicationContext.contentResolver
    val place = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/pdf")) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult // the user cancelled
        scope.launch {
            try {
                writeTo(resolver, uri, viewer.save(document))
                onSaved(uri)
            } catch (e: Exception) {
                withContext(NonCancellable) { deleteIfEmpty(resolver, uri) }
                ensureActive()
                onFailed(e)
            }
        }
    }
    val canSave by remember(viewer, document.id) { viewer.follow { viewer.canDownload(document) } }.collectAsState(false)
    val name = document.name ?: "document"
    TextButton(
        enabled = canSave,
        onClick = {
            try {
                place.launch(if (name.endsWith(".pdf", ignoreCase = true)) name else "$name.pdf")
            } catch (e: ActivityNotFoundException) {
                onFailed(e) // some managed devices have no app for choosing a place
            }
        },
    ) { Text("Save as…") }
}

/** The dialog makes the file before the save runs. One with something in it is a file the user chose to replace. */
suspend fun deleteIfEmpty(resolver: ContentResolver, uri: Uri) = withContext(Dispatchers.IO) {
    try {
        val length = resolver.openAssetFileDescriptor(uri, "r")?.use { it.length }
        if (length == 0L) DocumentsContract.deleteDocument(resolver, uri)
    } catch (e: Exception) {
        Log.w("Save", "the empty file stays", e)
    }
}

suspend fun writeTo(resolver: ContentResolver, uri: Uri, bytes: ByteArray) = withContext(Dispatchers.IO) {
    // "wt" empties the file first, so a shorter save leaves nothing of the old one.
    val stream = resolver.openOutputStream(uri, "wt") ?: throw IOException("nothing to write to at $uri")
    stream.use { it.write(bytes) }
}
```

A `null` from the dialog means the user cancelled. Nothing was written, so leave your [unsaved flag](#know-when-theres-something-to-save) as it is and don't say that it
worked. The button is off for a document the user may not download. Keep the `Uri` to save there again without asking. To use it after a restart, call `takePersistableUriPermission` on the content
resolver while you have it.

There's no print call, and the standard `document:print` command never runs. Hand the saved bytes to
Android's print system instead. Call this from an activity:

<!-- sample: OpeningAndSaving.kt#print -->
```kotlin
// The file prints at full quality, which `doc.print` alone doesn't cover.
if (!viewer.allows(DocumentPermission.PRINT_HIGH, document) || !viewer.canDownload(document)) return
val bytes = viewer.save(document)
val name = document.name ?: "Document"
activity.getSystemService(PrintManager::class.java).print(name, PdfPrintAdapter(bytes, name), null)
```

<!-- sample: OpeningAndSaving.kt#print-adapter -->
```kotlin
/** Hands a finished PDF to the print system, which scales its pages to the paper. */
class PdfPrintAdapter(private val pdf: ByteArray, private val name: String) : PrintDocumentAdapter() {
    override fun onLayout(
        old: PrintAttributes?,
        new: PrintAttributes,
        cancel: CancellationSignal,
        result: LayoutResultCallback,
        extras: Bundle?,
    ) {
        if (cancel.isCanceled) return result.onLayoutCancelled()
        val info = PrintDocumentInfo.Builder(name).setContentType(PrintDocumentInfo.CONTENT_TYPE_DOCUMENT).build()
        result.onLayoutFinished(info, false) // the pages don't depend on the paper
    }

    override fun onWrite(
        pages: Array<out PageRange>,
        destination: ParcelFileDescriptor,
        cancel: CancellationSignal,
        result: WriteResultCallback,
    ) {
        // Android calls this on the main thread, and a large file would block it.
        thread(name = "print") {
            try {
                ParcelFileDescriptor.AutoCloseOutputStream(destination).use { output ->
                    var written = 0
                    while (written < pdf.size && !cancel.isCanceled) {
                        val count = minOf(64 * 1024, pdf.size - written)
                        output.write(pdf, written, count)
                        written += count
                    }
                }
                if (cancel.isCanceled) result.onWriteCancelled() else result.onWriteFinished(arrayOf(PageRange.ALL_PAGES))
            } catch (e: IOException) {
                if (cancel.isCanceled) result.onWriteCancelled() else result.onWriteFailed(e.message)
            }
        }
    }
}
```

`doc.print` covers prints at 150 DPI and `doc.print.high` prints at full quality. The file goes to
the printer as it is, so this checks the second one. For a document that grants only the first,
[render its pages](viewing.md#render-a-page-yourself) at 150 DPI and print the pictures.

The adapter always writes the whole file, and Android prints the pages the user picks in its dialog. To choose the pages or their order in your app, print the bytes of
`viewer.pageEdit(document).extract(pages)`. A picture you render for paper is the screen's view: print flags and layers meant only for paper aren't followed
there. For a file, the print service decides.

> Important: The print service draws the file, not the viewer, so it decides whether comments, stamps, form values and
> visible signatures get onto the paper. Android's own service can leave them all out, without an error.
> If they have to be there, render the pages and print the pictures. Leave out that sample's
> `includeAnnotations = false`, which drops them too.

> Note: A saved copy keeps its password. The print system can't ask for one, so a PDF that needs a
> password to open has to be printed as pictures too.

## Finish what's in progress

`save` and `saveLayer` first wait for changes already on their way to the engine, such as an undo
you just called. They also finish an ink drawing that waits for its next stroke, and write text
you sent with `drafts.draftContents`. Three things aren't in the file unless you commit them
first:

- Text in a form layer's open editor. Call `session.form?.commitDrafts()`.
- A polygon or polyline the user is still clicking. When `drafts.creationDraft()` isn't `null`, call
  `drafts.finishCreationDraft()`, or leave the shape out. The call drops a polygon with
  fewer than three corners, or a polyline with fewer than two. Without that check it also ends a
  stroke that's still being drawn, and drops the rest of it. A callout or a distance line that waits for its next click is left out too, and
  only that click finishes it. `drafts.hasCreationAwaitingClick()` is true while any of them
  waits.
- Text in an editor of your own that you haven't sent to `drafts.draftContents` yet.

`drafts` is `viewer.annotations(document).drafts`. A stroke whose finger or pen is still down
isn't in the file either. It's in the next save after the finger or pen is lifted.

> Note: A change the engine refuses doesn't fail the save. The file is written without it, and an
> annotation's refusal arrives as `AnnotationEventWriteFailed` from `observeEvents()`.

## Know when there's something to save

There's no unsaved-changes flag that your app can read. `viewer.observeStateRevisions()` isn't one, because a scroll is a
revision too. Neither is `canUndo()` on the history capability, which stays true after a save.
Keep a flag of your own from the events of the plugins you install. This one needs `annotation`,
`form` and `history`:

<!-- sample: OpeningAndSaving.kt#unsaved-changes -->
```kotlin
class UnsavedChanges {
    private val _lastChange = MutableStateFlow<Any?>(null)

    /** Another object for each change, and `null` once everything is saved. */
    val lastChange: StateFlow<Any?> = _lastChange.asStateFlow()

    // Here and not in rememberSaveable, which would bring them back without the edits after the system ended the app.
    val step = mutableStateOf(Leaving.NO)
    val problem = mutableStateOf("")

    fun changed() { _lastChange.value = Any() }
    fun forget() { _lastChange.value = null }

    /** Run it in one coroutine for as long as the document is open, and cancel that to stop. */
    suspend fun observe(viewer: PdfViewer, document: DocumentInfo) {
        val annotations = viewer.annotations(document).observeEvents().filter { event ->
            event is AnnotationEventCreated || event is AnnotationEventUpdated ||
                event is AnnotationEventDeleted || event is AnnotationEventReordered ||
                // Something being drawn or typed, before it's an annotation.
                event is AnnotationEventDraftChanged || event is AnnotationEventEditingChanged
        }
        val form = viewer.form(document).observeEvents().filter { event ->
            event is FormEventValueChanged || event is FormEventFieldCreated ||
                event is FormEventFieldUpdated || event is FormEventFieldDeleted
        }
        val pages = viewer.observeDocumentEvents().filter { event ->
            event is DocumentEventPagesChanged && event.documentId == document.id
        }
        // Bringing back something deleted has no event of its own. Undone covers redo too.
        val undone = viewer.history(document).observeEvents().filter { it is HistoryEventUndone }
        merge(annotations, form, pages, undone).collect { changed() }
    }

    private val saving = Mutex()

    // One at a time, or an older save could finish last and replace a newer one.
    suspend fun save(viewer: PdfViewer, document: DocumentInfo, output: File) {
        saving.withLock {
            val change = _lastChange.value
            writeWhole(output, viewer.save(document))
            // A shape the user is still clicking isn't in the file, so the flag stays.
            if (viewer.annotations(document).drafts.hasCreationAwaitingClick()) throw IOException("a shape isn't finished yet")
            // Only now, so a save that fails or is cancelled leaves it. A change made meanwhile stays unsaved.
            _lastChange.compareAndSet(change, null)
        }
    }

    /** The same through your ViewerFileSaver. After CANCELLED the changes are still unsaved. */
    suspend fun saveDocument(viewer: PdfViewer, document: DocumentInfo): SaveOutcome = saving.withLock {
        val change = _lastChange.value
        val outcome = viewer.saveDocument(document)
        if (outcome == SaveOutcome.SAVED) {
            if (viewer.annotations(document).drafts.hasCreationAwaitingClick()) throw IOException("a shape isn't finished yet")
            _lastChange.compareAndSet(change, null)
        }
        outcome
    }

    /** For a file the Download command saved. [change] is the last one from before the app stored it. */
    fun downloaded(change: Any?) {
        // During saveDocument the file is that one's, which looks after the flag itself.
        if (!saving.isLocked) _lastChange.compareAndSet(change, null)
    }
}
```

Make a new object of this class, `changes` below, for each document you open. Keep it beside the viewer in a ViewModel, and run `observe` in its scope. In a `remember`, a rotation would forget the edits.
An object used again closes the next document at once, and one shared by two open documents forgets the edits of one when the other is saved.
Launch `observe` before the user can edit, since it sees only the changes made while it collects.
Merge in a flow for each other plugin that edits: outline, attachments, metadata, redaction,
measurement and signatures each have an `observeEvents()` of their own. From measurement, keep only
`MeasurementEventScaleChanged`. Call `ensureLoaded()` on the outline and the
attachments first, or they report nothing, and keep only their `Changed` events: loading sends a
`Resynced` one. Metadata and signatures send events for things that aren't edits, too. From metadata, keep only
`MetadataEventUpdated` and `MetadataEventCustomUpdated`. From signatures, keep only `SignatureEventSigned`,
`SignatureEventFilled` and `SignatureEventCleared`, and set the flag yourself, with `changed()`, after `addValidationInfo`. Some form changes send
no event this class listens for. Set the flag yourself after `repair`, `updateWidget`,
`reorderCalculations`, and an annotation `reorder` of form boxes. Moving, resizing, turning or
restyling a form box in design mode is silent too, by touch or through the annotation selection, and a
touch makes no call you could set the flag after. So count the document as changed while design mode is
on, and after it, until a save made with design mode off. Changes made by your own code count too, and so do those of a script the PDF runs as it opens: launch `observe` after your
own setup if they shouldn't, or call `forget()`, which can miss the last of them. Such a script runs when the [stage first shows a page](links-and-actions.md#know-when-actions-run-by-themselves), and in an app without a stage at the first UI handler, at the first PDF action the user sets off, or at the save. Otherwise the flag errs on the side of asking. A tap that only selects an annotation counts for a user who may change it, and so do a drawing the user cancelled and a text editor that was only opened. A drawing that the save itself finishes still counts as a change after it, and so do an undo
back to the saved state and what a script in the PDF changes at every save.

While a polygon, polyline, callout or distance line isn't finished, `save` writes everything else and then throws, so the
flag stays.

With a [`ViewerFileSaver`](#save-through-your-app), call `changes.saveDocument` where you would call `changes.save`. It clears the flag on `SAVED`
only. The [Download command](plugins.md#use-the-standard-commands) goes straight to your saver, so clear the flag there too, and only for
the document itself. Set this one around the saver you have:

<!-- sample: Platform.kt#tracking-saver -->
```kotlin
/** Stores files with [store], and tells the document's [UnsavedChanges] about the ones of the document itself. */
class TrackingSaver(
    private val store: ViewerFileSaver,
    private val changesOf: (documentId: String) -> UnsavedChanges?,
) : ViewerFileSaver {
    override suspend fun saveFile(file: ViewerFile, context: SaveFileContext): SaveOutcome {
        // A snapshot leaves the document as unsaved as it was.
        val changes = context.documentId.takeIf { context.kind == SaveFileKindDocument }?.let(changesOf)
        val change = changes?.lastChange?.value
        val outcome = store.saveFile(file, context)
        if (outcome == SaveOutcome.SAVED) changes?.downloaded(change)
        return outcome
    }
}
```

It reads the last change when your app gets the file. A change made in the moment before that, while the viewer wrote the PDF, counts
as saved although it isn't, and so does a shape that isn't finished yet. `changes.saveDocument` handles both, so prefer it for your own Save button.

This puts a dot before the title and turns the Save button on while there's something to save:

<!-- sample: OpeningAndSaving.kt#unsaved-title -->
```kotlin
@Composable
fun DocumentTitle(name: String, changes: UnsavedChanges, onSave: () -> Unit) {
    val lastChange by changes.lastChange.collectAsState()
    Row(verticalAlignment = Alignment.CenterVertically) {
        // The dot stays until the file is written.
        Text(if (lastChange != null) "● $name" else name, Modifier.weight(1f))
        TextButton(onClick = onSave, enabled = lastChange != null) { Text("Save") }
    }
}
```

### Save to your server

Put this where `UnsavedChanges.save` calls `writeWhole`:

<!-- sample: OpeningAndSaving.kt#upload -->
```kotlin
/** Returns once the server has the file, and throws when it doesn't. */
suspend fun upload(address: URL, token: String, bytes: ByteArray) {
    val connection = address.openConnection() as HttpURLConnection
    withTimeoutOrNull(60.seconds) {
        suspendCancellableCoroutine<Unit> { waiting ->
            // A write that hangs ignores an interrupt. It ends when the connection does.
            waiting.invokeOnCancellation { thread { connection.disconnect() } }
            thread(name = "upload") { waiting.resumeWith(runCatching { send(connection, token, bytes) { waiting.isActive } }) }
        }
    } ?: throw IOException("the upload took too long")
}

private fun send(connection: HttpURLConnection, token: String, bytes: ByteArray, isWanted: () -> Boolean) {
    try {
        connection.requestMethod = "PUT"
        connection.doOutput = true
        connection.connectTimeout = 15_000
        connection.readTimeout = 30_000
        connection.setFixedLengthStreamingMode(bytes.size)
        connection.setRequestProperty("Content-Type", "application/pdf")
        connection.setRequestProperty("Authorization", "Bearer $token")
        connection.outputStream.use { if (isWanted()) it.write(bytes) }
        if (!isWanted()) return // asking for the answer now could connect again
        if (connection.responseCode !in 200..299) throw IOException("the server answered ${connection.responseCode}")
    } finally {
        connection.disconnect()
    }
}
```

An answer that isn't a success has to throw, so that the last change still counts as unsaved. The next save waits for this one, which is why it has a time limit. After the limit or a cancel the server can have
the file all the same, so let it accept the same one twice.

### Ask before closing

With `changes` from above, this asks about unsaved changes before it closes, from your own button and from Back alike. It also asks while a save runs, because
the last change isn't in the file yet:

<!-- sample: OpeningAndSaving.kt#ask-to-close -->
```kotlin
enum class Leaving { NO, ASKING, SAVING, CLOSING }

/** [hasDrafts] is whether text in an open editor isn't in the document yet, which no event tells. */
@Composable
fun AskBeforeClosing(
    changes: UnsavedChanges,
    hasDrafts: () -> Boolean,
    save: suspend () -> SaveOutcome,
    close: suspend () -> Unit,
    screen: @Composable (onClose: () -> Unit) -> Unit,
) {
    // Kept in `changes` through a rotation, which starts the effect again.
    var step by changes.step
    var problem by changes.problem
    LaunchedEffect(changes, step) {
        when (step) {
            Leaving.SAVING -> {
                var outcome = SaveOutcome.CANCELLED
                val failure = try {
                    outcome = save()
                    // Once more for a change made meanwhile. Not in a loop: a script in the PDF can change something at every save.
                    if (outcome == SaveOutcome.SAVED && changes.lastChange.value != null) outcome = save()
                    when {
                        outcome == SaveOutcome.CANCELLED -> null
                        hasDrafts() -> "the form doesn't take some of the text"
                        changes.lastChange.value != null -> "the document changed again while it was saved"
                        else -> null
                    }
                } catch (e: Exception) {
                    e.message ?: "$e"
                }
                // After Cancel nothing may close. A timeout inside save isn't that, and gets a message.
                currentCoroutineContext().ensureActive()
                if (step != Leaving.SAVING) return@LaunchedEffect // Cancel, and no frame since
                problem = failure?.let { "Not everything is saved: $it" }.orEmpty()
                step = when {
                    failure != null -> Leaving.ASKING
                    outcome == SaveOutcome.CANCELLED -> Leaving.NO // no file was chosen, so the document stays open
                    else -> Leaving.CLOSING
                }
            }
            Leaving.CLOSING -> close()
            else -> Unit
        }
    }
    fun leave() {
        if (step != Leaving.NO) return // a second tap
        problem = ""
        step = if (changes.lastChange.value != null || hasDrafts()) Leaving.ASKING else Leaving.CLOSING
    }

    BackHandler { leave() }
    screen { leave() }
    if (step != Leaving.ASKING && step != Leaving.SAVING) return
    val isSaving = step == Leaving.SAVING
    AlertDialog(
        onDismissRequest = { step = Leaving.NO },
        title = { Text("Save your changes?") },
        text = { Text(if (isSaving) "Saving…" else problem) },
        confirmButton = {
            TextButton(enabled = !isSaving, onClick = { step = Leaving.SAVING }) { Text("Save") }
        },
        dismissButton = {
            TextButton(onClick = { step = Leaving.NO }) { Text("Cancel") }
            TextButton(enabled = !isSaving, onClick = { step = Leaving.CLOSING }) { Text("Discard") }
        },
    )
}
```

`save` has to call `changes.saveDocument`, or `changes.save` and then return `SaveOutcome.SAVED`: nothing else clears the flag, and the dialog would come back after every save.
When it returns `CANCELLED`, because the user chose no file, the document stays open. `close` calls `viewer.close(document)` and leaves the screen.

Text in an open form editor sends no event. With the form layer, let `hasDrafts`
return `session.form?.drafts?.value.orEmpty().isNotEmpty()`, and call `session.form?.commitDrafts()` in `save` before either of them. Without it and with no other editor of your own, return `false`. An editor that writes its text only at the end has to
count in `hasDrafts` too. After `draftContents`, call `changes.changed()`: more text in the same editor sends no event for
up to 250 ms. Text the form refuses stays a draft, so the dialog asks again. An edit the document is taking in at the very moment of the tap counts as neither.

After a rotation a running save starts over, so with `changes.saveDocument` your user is asked for the file a second time. Run the save in the `ViewModel`'s scope to avoid that. Save in the dialog also writes again even when a save that was already running worked. The system can end your app
without asking anyone, so save on its way to the background too if a lost edit matters.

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

Closing a tab frees the memory its document holds. Edits you haven't saved are gone when a tab
closes. Closing a tab that's already closed does nothing. `closeAll()` closes every tab in order. Calling
`viewer.close()` without `destroy()` stops the engine but skips the orderly close, so no closed
events arrive.

A capability keeps its viewer alive for as long as you hold it, so dropping your reference to the
viewer doesn't shut it down. Call `destroy()` and `close()`.
