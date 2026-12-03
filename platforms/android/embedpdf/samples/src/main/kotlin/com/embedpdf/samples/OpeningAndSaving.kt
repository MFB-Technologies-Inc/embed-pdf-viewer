package com.embedpdf.samples

import android.content.Context
import android.net.Uri
import com.embedpdf.ContentResolverDocumentFetcher
import com.embedpdf.DocumentInfo
import com.embedpdf.DocumentStatus
import com.embedpdf.HttpDocumentFetcher
import com.embedpdf.PdfException
import com.embedpdf.PdfViewer
import com.embedpdf.RenderConfig
import com.embedpdf.SaveMode
import com.embedpdf.ViewerConfigBuilder
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.io.File
import java.net.URL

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
    // endregion
    return viewer
}

/** Retries every tab whose source failed to load. */
suspend fun retryFailedOpens(viewer: PdfViewer): List<DocumentInfo> {
    // region retry
    val failed = viewer.documents().filter { it.status == DocumentStatus.FAILED }
    // Keep what retry returns: the engine may give the reopened tab a new id.
    return failed.map { viewer.retry(it) }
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
    // endregion
    return viewer
}

/** Opens a protected PDF, asking for the password until it unlocks or the user gives up. */
// region password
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
    // REWRITE writes a smaller file without the history, and a signed document refuses it.
    val bytes = viewer.save(document, SaveMode.INCREMENTAL)
    withContext(Dispatchers.IO) { output.writeBytes(bytes) }
    // endregion
}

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
