package com.embedpdf.samples

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.ContentResolver
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.os.CancellationSignal
import android.os.ParcelFileDescriptor
import android.print.PageRange
import android.print.PrintAttributes
import android.print.PrintDocumentAdapter
import android.print.PrintDocumentInfo
import android.print.PrintManager
import android.provider.DocumentsContract
import android.system.Os
import android.util.Log
import androidx.activity.compose.BackHandler
import androidx.activity.compose.LocalActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.draganddrop.dragAndDropTarget
import androidx.compose.foundation.layout.Row
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draganddrop.DragAndDropEvent
import androidx.compose.ui.draganddrop.DragAndDropTarget
import androidx.compose.ui.draganddrop.mimeTypes
import androidx.compose.ui.draganddrop.toAndroidDragEvent
import androidx.compose.ui.platform.LocalContext
import androidx.core.content.FileProvider
import com.embedpdf.AnnotationEventCreated
import com.embedpdf.AnnotationEventDeleted
import com.embedpdf.AnnotationEventDraftChanged
import com.embedpdf.AnnotationEventEditingChanged
import com.embedpdf.AnnotationEventReordered
import com.embedpdf.AnnotationEventUpdated
import com.embedpdf.ContentResolverDocumentFetcher
import com.embedpdf.DocumentEventPagesChanged
import com.embedpdf.DocumentFetchCancellation
import com.embedpdf.DocumentFetchCompletion
import com.embedpdf.DocumentFetcher
import com.embedpdf.DocumentInfo
import com.embedpdf.DocumentPermission
import com.embedpdf.DocumentStatus
import com.embedpdf.FormEventFieldCreated
import com.embedpdf.FormEventFieldDeleted
import com.embedpdf.FormEventFieldUpdated
import com.embedpdf.FormEventValueChanged
import com.embedpdf.HistoryEventUndone
import com.embedpdf.HostFailure
import com.embedpdf.HttpDocumentFetcher
import com.embedpdf.PdfException
import com.embedpdf.PdfViewer
import com.embedpdf.RenderConfig
import com.embedpdf.SaveMode
import com.embedpdf.SaveOutcome
import com.embedpdf.SyncIdentity
import com.embedpdf.ViewerConfigBuilder
import com.embedpdf.annotations
import com.embedpdf.form
import com.embedpdf.history
import java.io.File
import java.io.FileOutputStream
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import kotlin.concurrent.thread
import kotlin.time.Duration.Companion.seconds
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.filter
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.merge
import kotlinx.coroutines.launch
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull

// Opening and saving: bytes, URLs, content Uris, passwords, saving and the
// editing layer.

/** Opens PDF bytes and reports what state the document opened in. */
suspend fun openBytes(viewer: PdfViewer, bytes: ByteArray): DocumentInfo {
    // region open-bytes
    // Bytes that aren't a PDF throw `operation-failed`. A protected PDF opens LOCKED instead of throwing.
    val document = viewer.open(bytes, name = "report.pdf")
    if (document.status == DocumentStatus.LOCKED) {
        println("${document.name} needs a password")
    } else {
        println("${document.name}: ${document.pageCount} pages")
    }
    // endregion
    return document
}

/** A viewer whose URL opens send a header, then an open from a URL. The caller closes the viewer. */
suspend fun openFromUrl(token: String): PdfViewer {
    // region open-url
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
    // endregion
}

/** Retries every tab whose source failed to load, and returns the ones that opened. */
suspend fun retryFailedOpens(viewer: PdfViewer): List<DocumentInfo> {
    // region retry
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
    // endregion
}

/**
 * A viewer that opens the `content:` Uris a document picker or a share intent hands the app.
 * The caller closes the viewer; the document is its active one.
 */
suspend fun openContentUri(context: Context, uri: Uri): PdfViewer {
    // region open-content-uri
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
    // endregion
}

/** Opens a protected PDF, asking for the password until it unlocks or the user gives up. */
// region password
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
// endregion

/** Closes a tab from a `finally` block. */
// region close-tab
suspend fun closeTab(viewer: PdfViewer, document: DocumentInfo) = withContext(NonCancellable) {
    try {
        viewer.close(document)
    } catch (e: PdfException) {
        // `instance-closed` means the viewer closed first, and the tab with it.
        if (e.code != PdfException.Code.INSTANCE_CLOSED) throw e
    }
}
// endregion

/** Opens with a password the app already has. */
suspend fun openWithKnownPassword(viewer: PdfViewer, bytes: ByteArray, password: String): Boolean {
    // region password-up-front
    // A wrong password doesn't throw: the document opens LOCKED, as it does with none.
    val document = viewer.open(bytes, name = "protected.pdf", password = password)
    val unlocked = document.status == DocumentStatus.READY
    // endregion
    return unlocked
}

/** Saves a complete PDF to a file. */
suspend fun saveToFile(viewer: PdfViewer, document: DocumentInfo, output: File) {
    // region save
    // Saving needs `doc.download` in the viewer's scope.
    if (!viewer.canDownload(document)) return
    // INCREMENTAL, the default, appends the edits after the original bytes and keeps signatures valid.
    // REWRITE writes a new file without the history, and a signed document refuses it.
    val bytes = viewer.save(document, SaveMode.INCREMENTAL)
    writeWhole(output, bytes)
    // endregion
}

/** Writes a file so that a failure partway leaves the old one. */
// region write-whole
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
// endregion

/** Saves only the edits, then restores them over the original later. */
suspend fun saveAndRestoreLayer(viewer: PdfViewer, original: ByteArray, document: DocumentInfo): DocumentInfo {
    // region save-layer
    // The layer holds the edits alone, and needs the original PDF to open again.
    val layer = viewer.saveLayer(document)

    // Later, in this viewer or another one:
    val restored = viewer.open(base = original, layer = layer, name = "report.pdf")
    // endregion
    return restored
}

/** Closes one document, then shuts the viewer down. */
suspend fun closeAndShutDown(viewer: PdfViewer, document: DocumentInfo) {
    // region close
    viewer.close(document)
    // Every capability for the document now throws `instance-closed`.

    // When the app is done with the viewer:
    viewer.destroy()
    viewer.close()
    // endregion
}

// region unsaved-changes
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
// endregion

/** A fetcher over an app's own client: a cache, an authenticated session, another HTTP library. */
// region custom-fetcher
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
// endregion

/** Opens several files, each in a tab, and keeps going past the ones that fail. */
suspend fun openSeveral(viewer: PdfViewer, files: List<Pair<String, ByteArray>>): List<DocumentInfo> {
    // region open-several
    val opened = mutableListOf<DocumentInfo>()
    for ((name, bytes) in files) {
        try {
            opened += viewer.open(bytes, name = name, activate = false)
        } catch (e: PdfException) {
            println("$name didn't open: ${e.detail}") // its FAILED tab stays until you close it
        }
    }
    opened.firstOrNull()?.let { viewer.setActive(it) }
    // endregion
    return opened
}

/** A viewer that opens documents for a signed-in user. */
fun viewerFor(accountId: String, displayName: String): PdfViewer {
    // region identity
    val viewer = PdfViewer(
        ViewerConfigBuilder()
            .identity(SyncIdentity(userId = accountId, displayName = displayName))
            .interaction()
            .annotation(),
    )
    // endregion
    return viewer
}

/** Hands a copy of the PDF to another app through the share sheet. */
suspend fun sharePdf(activity: Activity, viewer: PdfViewer, document: DocumentInfo) {
    // region share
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
    // endregion
}

/** Hands the saved document to Android's print system, which decides whether annotations get onto the paper. */
suspend fun printPdf(activity: Activity, viewer: PdfViewer, document: DocumentInfo) {
    // region print
    // The file prints at full quality, which `doc.print` alone doesn't cover.
    if (!viewer.allows(DocumentPermission.PRINT_HIGH, document) || !viewer.canDownload(document)) return
    val bytes = viewer.save(document)
    val name = document.name ?: "Document"
    activity.getSystemService(PrintManager::class.java).print(name, PdfPrintAdapter(bytes, name), null)
    // endregion
}

// region print-adapter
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
// endregion

// region save-as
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
// endregion

// region ask-to-close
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
// endregion

// region drop-to-open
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
// endregion

// region unsaved-title
@Composable
fun DocumentTitle(name: String, changes: UnsavedChanges, onSave: () -> Unit) {
    val lastChange by changes.lastChange.collectAsState()
    Row(verticalAlignment = Alignment.CenterVertically) {
        // The dot stays until the file is written.
        Text(if (lastChange != null) "● $name" else name, Modifier.weight(1f))
        TextButton(onClick = onSave, enabled = lastChange != null) { Text("Save") }
    }
}
// endregion

// region upload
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
// endregion
