package com.embedpdf

import kotlinx.coroutines.flow.Flow
import uniffi.epdf_viewer_host.SyncChangeListener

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
/** The person whose rights a change is checked against, and their scope. */
public typealias SyncAuthor = uniffi.epdf_viewer_host.SyncAuthor
/** Where a change came from, for the events its writes publish. */
public typealias SyncApplyOrigin = uniffi.epdf_viewer_host.SyncApplyOrigin
/** How [DocumentSync.apply] applies a change: as an [SyncAuthor], from an [SyncApplyOrigin]. */
public typealias SyncApplyOptions = uniffi.epdf_viewer_host.SyncApplyOptions

/**
 * A document's annotation sync: the records each local write makes, to send to
 * other copies of the same file, and the records they send back.
 *
 * Open the document with `sync = true` ([PdfViewer.open]); otherwise every call
 * throws [PdfException.Code.SYNC_DISABLED]. A change for another file throws
 * [PdfException.Code.OTHER_VERSION], and after a page, form or redaction edit
 * every exchange throws [PdfException.Code.NEEDS_NEW_BASE] until the document
 * is saved and reopened. Get one with [PdfViewer.sync].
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
     * `doc.download`. The flow completes when the viewer is destroyed.
     */
    public fun observeChanges(): Flow<SyncChange> = viewer.registry.stream { channel ->
        viewer.call {
            viewer.host.subscribeSync(
                documentId,
                object : SyncChangeListener {
                    override fun onChange(change: SyncChange) {
                        channel.trySend(change)
                    }
                },
            )
        }
    }

    /**
     * Applies a change another copy of the file sent, in one write. Without an
     * [SyncApplyOptions.author] the records are applied as they are, as a
     * restore does. With one, each record is checked against the author's
     * scope and the ones it doesn't allow are listed in
     * [SyncApplyResult.dropped]. The writes are published as another session's
     * and keep no undo.
     */
    public suspend fun apply(change: SyncChange, options: SyncApplyOptions = SyncApplyOptions()): SyncApplyResult =
        viewer.callCancellable { token -> viewer.host.syncApply(documentId, change, options, token) }

    /** [apply] for a snapshot, or for records an app loaded from its rows. */
    public suspend fun apply(snapshot: SyncSnapshot, options: SyncApplyOptions = SyncApplyOptions()): SyncApplyResult =
        viewer.callCancellable { token -> viewer.host.syncApplySnapshot(documentId, snapshot, options, token) }

    /** Every annotation that differs from the file as opened, as records. */
    public suspend fun snapshot(): SyncSnapshot =
        viewer.callCancellable { token -> viewer.host.syncSnapshot(documentId, token) }

    /** The key of the annotation [ref] names, or `null` for none or a widget. */
    public suspend fun keyOf(ref: AnnotationRef): SyncKey? = viewer.call { viewer.host.syncKeyOf(documentId, ref) }

    /** The annotation this copy shows under [key], or `null` when it shows none. */
    public suspend fun refOf(key: SyncKey): AnnotationRef? = viewer.call { viewer.host.syncRefOf(documentId, key) }
}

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
