package com.embedpdf

import kotlinx.coroutines.flow.Flow
import uniffi.epdf_viewer_host.SyncChangeListener
import java.util.Objects

/** The file a sync change belongs to: its SHA-256 and size, and its saved layer's SHA-256. */
public typealias SyncBase = uniffi.epdf_viewer_host.SyncBase
/** The name of an annotation that is the same on every copy of one file. */
public typealias SyncKey = uniffi.epdf_viewer_host.SyncKey
/** A key minted for an annotation, or the `/NM` it had in the file, on its page. */
public typealias SyncKeyNamed = uniffi.epdf_viewer_host.SyncKey.Named
/** A key for an annotation that came with the file without a name, by its ref in that file. */
public typealias SyncKeyBase = uniffi.epdf_viewer_host.SyncKey.Base
/** One annotation's state in a change or snapshot. Pass its `json` on unchanged. */
public typealias SyncRecord = uniffi.epdf_viewer_host.SyncRecord
/** The records one local write made, and the bytes they name. */
public typealias SyncChange = uniffi.epdf_viewer_host.SyncChange
/** Everything that differs from the file as opened, or records loaded from an app's rows. */
public typealias SyncSnapshot = uniffi.epdf_viewer_host.SyncSnapshot
/** Why [DocumentSync.apply] left a record out. */
public typealias SyncDropReason = uniffi.epdf_viewer_host.SyncDropReason
/** A record [DocumentSync.apply] left out, and why. */
public typealias SyncDrop = uniffi.epdf_viewer_host.SyncDrop
/** What one [DocumentSync.apply] did with each record. */
public typealias SyncApplyResult = uniffi.epdf_viewer_host.SyncApplyResult
/** Who a change is applied as. */
public typealias SyncIdentity = uniffi.epdf_viewer_host.SyncIdentity
/**
 * The person whose rights a change is checked against, and their scope. Take
 * the identity, the scope and `namePrefix` from the app's authenticated session
 * for the sender, never from the records. `namePrefix` is the
 * `annotationNamePrefix` the author opened the document with.
 */
public typealias SyncAuthor = uniffi.epdf_viewer_host.SyncAuthor
/** Where a change came from, for the events its writes publish. */
public typealias SyncApplyOrigin = uniffi.epdf_viewer_host.SyncApplyOrigin

/**
 * A document's annotation sync: the records each local write makes, to send to
 * other copies of the same file, and the records they send back.
 *
 * Open the document with `sync = true` ([PdfViewer.open]); otherwise every call
 * throws [PdfException.Code.SYNC_DISABLED]. A change for another file throws
 * [PdfException.Code.OTHER_VERSION]. Get one with [PdfViewer.sync].
 *
 * Adding, deleting, restoring, reordering or rotating pages, flattening, and
 * applying redactions pause the exchange, and undo doesn't lift the pause. From
 * then on [apply] and [snapshot] throw [PdfException.Code.NEEDS_NEW_BASE], and
 * [observeChanges] gives nothing more. Local editing, [keyOf] and [refOf] go on
 * working. Save the document and open it again to share the edited file. Filling
 * in a form doesn't pause anything.
 *
 * A completed signature moves the document to the signed file, and sync starts
 * over there: records of the file before it are refused with
 * [PdfException.Code.OTHER_VERSION].
 */
public class DocumentSync internal constructor(
    private val documentId: String,
    internal val viewer: PdfViewer,
) {
    /**
     * Each change a local write of the document makes from when collection
     * starts. A write asked for before then is not sent: [snapshot] covers it.
     * Collection throws [PdfException.Code.SYNC_DISABLED] for a document opened
     * without sync, and `permission-denied` without `doc.annotate.read` and
     * `doc.download`. The flow completes when the document closes or the viewer
     * is destroyed.
     *
     * A paused exchange (see [DocumentSync]) neither completes the flow nor
     * fails it, not even for a new collector: later edits never arrive. To
     * notice, watch for [DocumentEventPagesChanged] on
     * [PdfViewer.observeDocumentEvents] and [RedactionEventApplied] on
     * [RedactionCapability.observeEvents], then call [snapshot]: it throws
     * [PdfException.Code.NEEDS_NEW_BASE] while the exchange is paused.
     */
    public fun observeChanges(): Flow<SyncChange> = viewer.registry.stream { channel ->
        viewer.call {
            viewer.host.subscribeSync(
                documentId,
                object : SyncChangeListener {
                    override fun onChange(change: SyncChange) {
                        channel.trySend(change)
                    }

                    override fun onEnd() {
                        channel.close()
                    }
                },
            )
        }
    }

    /**
     * Restores a change another copy of the file sent, in one write, trusting
     * it: the records are applied as they are, with the attribution they
     * carry, and nobody's rights are checked. Use it for changes the app
     * already checked, such as its own server's. For a change that is one
     * person's, pass their [SyncAuthor] to the other overload; that parameter
     * takes no `null`, so a lookup that found nobody can't end up here.
     *
     * The writes are published as another session's, from [origin], and keep no
     * undo. An empty origin, the default, is each record's own session, now.
     */
    public suspend fun apply(change: SyncChange, origin: SyncApplyOrigin = SyncApplyOrigin()): SyncApplyResult =
        applyChange(change, null, origin)

    /**
     * Applies a change as [author]'s. Each record is checked against the
     * author's scope, and the ones it doesn't allow are left out and listed in
     * [SyncApplyResult.dropped]. Otherwise as the overload without an author.
     * Take [author] from the app's authenticated session for the sender, never
     * from the incoming records.
     */
    public suspend fun apply(change: SyncChange, author: SyncAuthor, origin: SyncApplyOrigin = SyncApplyOrigin()): SyncApplyResult =
        applyChange(change, present(author), origin)

    /**
     * Restores a snapshot, or records an app loaded from its rows, trusting
     * them as [apply] without an author trusts a change.
     */
    public suspend fun apply(snapshot: SyncSnapshot, origin: SyncApplyOrigin = SyncApplyOrigin()): SyncApplyResult =
        applySnapshot(snapshot, null, origin)

    /**
     * Applies a snapshot as [author]'s, each record checked against the author's
     * scope. Take [author] from the app's authenticated session, never from the
     * incoming records.
     */
    public suspend fun apply(snapshot: SyncSnapshot, author: SyncAuthor, origin: SyncApplyOrigin = SyncApplyOrigin()): SyncApplyResult =
        applySnapshot(snapshot, present(author), origin)

    private suspend fun applyChange(change: SyncChange, author: SyncAuthor?, origin: SyncApplyOrigin) =
        viewer.callCancellable { token ->
            viewer.host.syncApply(documentId, change, syncApplyOptions(author, origin), token)
        }

    private suspend fun applySnapshot(snapshot: SyncSnapshot, author: SyncAuthor?, origin: SyncApplyOrigin) =
        viewer.callCancellable { token ->
            viewer.host.syncApplySnapshot(documentId, snapshot, syncApplyOptions(author, origin), token)
        }

    /**
     * Every annotation that differs from the file as opened, as records. Throws
     * [PdfException.Code.NEEDS_NEW_BASE] while the exchange is paused, as
     * [DocumentSync] describes.
     */
    public suspend fun snapshot(): SyncSnapshot =
        viewer.callCancellable { token -> viewer.host.syncSnapshot(documentId, token) }

    /** The key of the annotation [ref] names, or `null` for none or a widget. */
    public suspend fun keyOf(ref: AnnotationRef): SyncKey? = viewer.call { viewer.host.syncKeyOf(documentId, ref) }

    /** The annotation this copy shows under [key], or `null` when it shows none. */
    public suspend fun refOf(key: SyncKey): AnnotationRef? = viewer.call { viewer.host.syncRefOf(documentId, key) }
}

/**
 * [author], checked again: Kotlin puts no null check in a suspend function, so
 * a `null` from Java would otherwise go through as the trusted restore.
 */
private fun present(author: SyncAuthor): SyncAuthor = Objects.requireNonNull(author, "author")

/**
 * What `apply` sends. A `null` author is the trusted restore, so only the
 * public overloads without an author may pass one.
 */
internal fun syncApplyOptions(author: SyncAuthor?, origin: SyncApplyOrigin): uniffi.epdf_viewer_host.SyncApplyOptions =
    uniffi.epdf_viewer_host.SyncApplyOptions(author = author, origin = origin)

/**
 * The sync of [document]. It throws nothing itself; its calls throw
 * [PdfException.Code.SYNC_DISABLED] when [document] was opened without sync.
 */
public fun PdfViewer.sync(document: DocumentInfo): DocumentSync = DocumentSync(document.id, this)

/** The text form of [change], for sending it: what [parseSyncChange] reads. */
public fun stringifySyncChange(change: SyncChange): String = try {
    uniffi.epdf_viewer_host.stringifySyncChange(change)
} catch (e: Exception) {
    throw PdfException.from(e)
}

/** The change [text] holds, checked whole: `invalid-input` for anything else. */
public fun parseSyncChange(text: String): SyncChange = try {
    uniffi.epdf_viewer_host.parseSyncChange(text)
} catch (e: Exception) {
    throw PdfException.from(e)
}
