package com.embedpdf.samples

import com.embedpdf.DocumentInfo
import com.embedpdf.DocumentSync
import com.embedpdf.OpenSync
import com.embedpdf.PdfException
import com.embedpdf.PdfViewer
import com.embedpdf.SyncAnswerOutcome
import com.embedpdf.SyncApplyResult
import com.embedpdf.SyncAuthor
import com.embedpdf.SyncCleanup
import com.embedpdf.SyncIdentity
import com.embedpdf.SyncOrder
import com.embedpdf.SyncRecoveryState
import com.embedpdf.SyncStorage
import com.embedpdf.ViewerConfigBuilder
import com.embedpdf.clientSync
import com.embedpdf.parseSyncAnswer
import com.embedpdf.parseSyncChange
import com.embedpdf.parseSyncSnapshot
import com.embedpdf.serverSync
import com.embedpdf.splitSyncSnapshot
import com.embedpdf.stringifySyncChange
import com.embedpdf.stringifySyncSnapshot
import java.io.File
import java.io.IOException
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

// Annotation sync: exchanging changes between copies, letting a server order
// them, keeping unconfirmed edits in storage, and connecting every document.

/** Sends this copy's annotation changes and applies the ones that come in. */
suspend fun exchangeAnnotations(
    viewer: PdfViewer,
    bytes: ByteArray,
    send: suspend (String) -> Unit,
    incoming: Flow<String>,
) {
    // region client-exchange
    val document = viewer.open(bytes, name = "report.pdf", sync = OpenSync.CLIENT)
    val sync = viewer.clientSync(document)
    coroutineScope {
        // Subscribed before anyone edits: a change made earlier is in snapshot() only.
        launch(start = CoroutineStart.UNDISPATCHED) {
            sync.observeChanges().collect { change ->
                try {
                    send(stringifySyncChange(change))
                } catch (e: CancellationException) {
                    throw e
                } catch (e: Exception) {
                    println("not sent: $e") // send a snapshot() once you're connected
                }
            }
        }
        // Trusts what it's given: `incoming` holds changes your own server already checked.
        incoming.collect { text -> sync.apply(parseSyncChange(text)) }
    }
    // endregion
}

/** Brings a copy that joins later up to date. */
suspend fun catchUpALateCopy(viewer: PdfViewer, document: DocumentInfo, joining: PdfViewer, copy: DocumentInfo) {
    // region snapshot
    // On a copy that's up to date: everything that differs from the file as opened.
    val text = stringifySyncSnapshot(viewer.clientSync(document).snapshot())

    // On the copy that joins, opened from the same bytes:
    joining.clientSync(copy).apply(parseSyncSnapshot(text))
    // endregion
}

/** Moves a snapshot that is too large for one message. */
suspend fun moveInParts(source: DocumentSync.Client, target: DocumentSync.Client) {
    // region split
    val parts: List<String> = splitSyncSnapshot(source.snapshot()).map(::stringifySyncSnapshot)
    // Store or send all of them together. On the other copy, in the same order:
    for (part in parts) target.apply(parseSyncSnapshot(part))
    // endregion
}

/** Opens the PDF again and puts the annotations saved as a snapshot back on it. */
suspend fun reopenFromASnapshot(viewer: PdfViewer, bytes: ByteArray, file: File): DocumentInfo {
    // region restore-snapshot
    // The same bytes the snapshot was made from, not a file saved since.
    val document = viewer.open(bytes, name = "report.pdf", sync = OpenSync.CLIENT)
    val saved = withContext(Dispatchers.IO) { file.readText() }
    val result = viewer.clientSync(document).apply(parseSyncSnapshot(saved))
    println("${result.applied.size} restored")
    // Now collect the changes that come in.
    // endregion
    return document
}

/** Applies one person's change with that person's rights. */
suspend fun applyAsAuthor(
    viewer: PdfViewer,
    document: DocumentInfo,
    text: String,
    userId: String,
    displayName: String,
    scope: List<String>,
): SyncApplyResult {
    // region author
    // userId, displayName and scope come from your authenticated session for the sender.
    val author = SyncAuthor(
        identity = SyncIdentity(userId = userId, displayName = displayName),
        scope = scope,
        // The annotationNamePrefix this person opened the document with.
        namePrefix = "$userId:",
    )
    val result = viewer.clientSync(document).apply(parseSyncChange(text), author)
    for (drop in result.dropped) println("left out ${drop.record.key}: ${drop.reason}")
    // endregion
    return result
}

/** Sends each waiting edit to the server and takes its answer, until the document closes. */
suspend fun submitToServer(
    viewer: PdfViewer,
    document: DocumentInfo,
    submit: suspend (submissionId: String, change: String) -> String,
) {
    // region server-order
    val sync = viewer.serverSync(document)
    // Hints once at the start when an edit already waits, then after each local edit.
    sync.pendingFlow.collect {
        for (submission in sync.pending()) {
            val answer = submit(submission.submissionId, stringifySyncChange(submission.change))
            val outcome = sync.answer(parseSyncAnswer(answer))
            // IGNORED: nothing waited under that id, as when an answer arrives twice.
            if (outcome == SyncAnswerOutcome.IGNORED) println("already answered: ${submission.submissionId}")
        }
    }
    // endregion
}

// region receive-rows
/** Rows your server accepted, as snapshot text, and their place in the document's stream. */
class ServerRows(val position: Int, val text: String)

/**
 * Loads every row the server has, then applies what it accepts after that. `follow` is your transport: the
 * rows accepted after a position, in order. Run it beside the function that sends.
 */
suspend fun receiveRows(
    sync: DocumentSync.Server,
    load: suspend () -> ServerRows,
    follow: (position: Int) -> Flow<ServerRows>,
) {
    val start = load()
    sync.apply(parseSyncSnapshot(start.text))
    var position = start.position
    while (true) {
        try {
            follow(position).collect { rows ->
                sync.apply(parseSyncSnapshot(rows.text))
                position = rows.position // only now: rows that failed to apply are read again
            }
        } catch (e: IOException) {
            println("the connection broke: $e")
        }
        delay(2_000)
    }
}
// endregion

/** Opens a server-ordered document that keeps its unconfirmed edits. The caller closes the viewer. */
suspend fun openWithStorage(bytes: ByteArray, userId: String, storage: SyncStorage): PdfViewer {
    // region storage
    val viewer = PdfViewer(
        ViewerConfigBuilder()
            .interaction()
            .annotation()
            // The storage slot belongs to this user, so a blank or missing userId fails the open.
            .identity(SyncIdentity(userId = userId)),
    )
    try {
        viewer.start()
        // Restores the stored edits before it returns, or at unlock for a locked PDF.
        viewer.open(bytes, name = "report.pdf", sync = OpenSync.SERVER, syncStorage = storage)
    } catch (e: Throwable) {
        viewer.close() // nobody else holds it yet
        throw e
    }
    return viewer
    // endregion
}

/** Offers a retry when an edit couldn't be stored, and a copy of the file when that fails too. */
suspend fun recoverFromStorageFailures(
    viewer: PdfViewer,
    document: DocumentInfo,
    freeSomeSpace: suspend () -> Unit,
    keepCopy: suspend (ByteArray) -> Unit,
) {
    // region recovery
    // null for a document opened without storage.
    val recovery = viewer.serverSync(document).recovery() ?: return
    // Collect before editing: the failed edit then waits for retry() instead of being refused.
    recovery.failureFlow.collect {
        freeSomeSpace()
        try {
            recovery.retry()
        } catch (e: PdfException) {
            println("not stored: ${e.code}")
        }
        // Also after a retry that worked: one that came too late stores the edit but doesn't resume.
        val status = recovery.status()
        if (status.state == SyncRecoveryState.REOPEN) {
            println("close the document and open it again")
            if (status.canDownloadCopy) keepCopy(recovery.downloadCopy())
        }
    }
    // endregion
}

/** Your app's transport, as the connected viewer uses it. */
interface SyncRoom {
    val incoming: Flow<String>

    suspend fun send(text: String)

    suspend fun leave()
}

/** A viewer that joins a room for each document it opens. */
fun connectedViewer(joinRoom: suspend (fileSha256: String) -> SyncRoom): PdfViewer {
    // region connect
    val config = ViewerConfigBuilder().interaction().annotation().sync(SyncOrder.CLIENT) { connection ->
        val sync = connection.sync as DocumentSync.Client
        // The document id is this viewer's own. The file's hash is the same on every copy.
        val room = joinRoom(sync.snapshot().base.sha256)
        // Not this coroutine's scope: the open waits for everything started in it.
        val work = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        work.launch(start = CoroutineStart.UNDISPATCHED) {
            sync.sends().collect { send ->
                try {
                    room.send(stringifySyncChange(send.change))
                    send.sent()
                } catch (e: CancellationException) {
                    throw e
                } catch (e: Exception) {
                    send.failed(e) // arrives on observeReportedErrors()
                }
            }
        }
        work.launch {
            try {
                room.incoming.collect { text ->
                    // Outside the inner try: skipping a text this version can't read would lose its edits.
                    val change = parseSyncChange(text)
                    try {
                        sync.apply(change)
                    } catch (e: PdfException) {
                        println("a change wasn't applied: ${e.code}")
                    }
                }
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                println("the room stopped: $e") // reconnect here, but not after `invalid-input`
            }
        }
        SyncCleanup {
            work.cancel()
            room.leave()
        }
    }
    val viewer = PdfViewer(config)
    // endregion
    return viewer
}
