package com.embedpdf

import kotlinx.coroutines.flow.Flow
import uniffi.epdf_viewer_host.SyncChangeListener
import uniffi.epdf_viewer_host.SyncFailureListener
import uniffi.epdf_viewer_host.SyncPendingListener
import uniffi.epdf_viewer_host.SyncSendListener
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
/** Why an `apply` left a record out. */
public typealias SyncDropReason = uniffi.epdf_viewer_host.SyncDropReason
/**
 * A record an `apply` left out, as it was given, and why (`reason`). `authorId` is the user id of the
 * [SyncAuthor] it was applied as, `null` without one. A refusal can come with a later `apply` than the
 * record did, once the annotation it needs arrives, so take the author from here.
 */
public typealias SyncDrop = uniffi.epdf_viewer_host.SyncDrop
/** What one `apply` did with each record. */
public typealias SyncApplyResult = uniffi.epdf_viewer_host.SyncApplyResult
/**
 * Who someone is: a user id that isn't blank, the name annotations show, the group they write in
 * and every group they belong to. As [ViewerConfigBuilder.identity] it is who opens every
 * document; in a [SyncAuthor] it is who a change is applied as.
 */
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
 * Who orders a document's sync records: each device its own (`CLIENT`), or a server
 * (`SERVER`). Fixed when the document opens.
 */
public typealias SyncOrder = uniffi.epdf_viewer_host.SyncOrder
/**
 * The `sync` of one [PdfViewer.open]: `CLIENT` or `SERVER` keeps sync in that order, and `OFF`
 * keeps none even when the viewer has a sync of its own ([ViewerConfigBuilder.sync]). `null`
 * follows the viewer's.
 */
public typealias OpenSync = uniffi.epdf_viewer_host.OpenSync
/**
 * A local change of a server-ordered document waiting for the server's answer, under the id
 * the answer names. A retry sends the same id and the same change, even after later edits.
 */
public typealias SyncSubmission = uniffi.epdf_viewer_host.SyncSubmission
/**
 * A server's answer to one [SyncSubmission], on this exact file and saved layer. The server
 * decides every key of the submission exactly once: a record in `records`, or the key in
 * `none`.
 */
public typealias SyncAnswer = uniffi.epdf_viewer_host.SyncAnswer
/** What [DocumentSync.Server.answer] did: `SETTLED` its submission, or `IGNORED` it (none waited under its id). */
public typealias SyncAnswerOutcome = uniffi.epdf_viewer_host.SyncAnswerOutcome
/** Where a document opened with storage stands: opening, active, retrying, failed, to reopen, or closed. */
public typealias SyncRecoveryState = uniffi.epdf_viewer_host.SyncRecoveryState
/** How a document's storage is doing: its state, and whether a retry and a recovery copy are possible. */
public typealias SyncRecoveryStatus = uniffi.epdf_viewer_host.SyncRecoveryStatus
/**
 * What a storage failure left behind: `ABORTED`, nothing was stored, or `UNKNOWN`, the update
 * may or may not be stored.
 */
public typealias SyncFailureOutcome = uniffi.epdf_viewer_host.SyncFailureOutcome
/**
 * The viewer's sync ([ViewerConfigBuilder.sync]): the order every document opened without its own
 * `sync` keeps, and the connector that connects each one to the app's transport.
 */
public typealias ViewerSyncConfig = uniffi.epdf_viewer_host.ViewerSyncConfig
/**
 * The viewer's connector trait as the engine calls it: both calls come on the viewer's thread and
 * must return at once, answering their completion later. Build a viewer's connector with
 * [ViewerConfigBuilder.sync] and a [SyncConnect], which runs off that thread; implement this
 * trait only for a [ViewerSyncConfig] made by hand.
 */
public typealias SyncConnector = uniffi.epdf_viewer_host.SyncConnector
/** The answer to one [SyncConnector] call: `finish()`, or `failWith` your error. The first answer wins. */
public typealias SyncConnectCompletion = uniffi.epdf_viewer_host.SyncConnectCompletion
/** Whether a connection is over: `isAborted()`, and `onAbort` to hear it once. */
public typealias SyncConnectSignal = uniffi.epdf_viewer_host.SyncConnectSignal
/** Told once, on the viewer's thread, when a [SyncConnectSignal] aborts. */
public typealias SyncConnectAbortListener = uniffi.epdf_viewer_host.SyncConnectAbortListener

/**
 * A document's annotation sync, in the shape of the order it opened with: [Disabled] without
 * sync, [Client] when each device orders its own edits, [Server] when a server orders them. Get
 * it with [PdfViewer.sync], which asks the document; [PdfViewer.clientSync] and
 * [PdfViewer.serverSync] give one shape without asking. Only the calls that belong to one order
 * check it, and throw [PdfException.Code.WRONG_SYNC_ORDER] on a document of the other:
 * [Client.observeChanges] and [Client.sends], [Server.pending], [Server.pendingFlow] and
 * [Server.answer]. `apply`, [snapshot], [keyOf] and [refOf] work on either order: an `apply`
 * without an author is the trusted restore on both, and one with an author on a server-ordered
 * document throws `invalid-input` ("sync: server rows must be authoritative").
 *
 * Adding, deleting, restoring, reordering or rotating pages, and
 * applying redactions pause the exchange, and undo doesn't lift the pause. From
 * then on `apply` and [snapshot] throw [PdfException.Code.NEEDS_NEW_BASE], and
 * no more changes go out. Local editing, [keyOf] and [refOf] go on working.
 * Save the document and open it again to share the edited file. Filling in a
 * form doesn't pause anything. In server order, a page edit while submissions
 * wait throws [PdfException.Code.PENDING_SUBMISSIONS] instead.
 *
 * A completed signature moves the document to the signed file, and sync starts
 * over there: records of the file before it are refused with
 * [PdfException.Code.OTHER_VERSION]. A document opened with a [SyncStorage]
 * pauses the exchange instead, as a page change does.
 */
public sealed class DocumentSync(
    internal val documentId: String,
    internal val viewer: PdfViewer,
) {
    /** Who orders the document's records, or `null` for a document opened without sync. */
    public abstract val order: SyncOrder?

    /**
     * Every annotation that differs from the file as opened, as records; in server order, the
     * rows the server confirmed. Throws [PdfException.Code.NEEDS_NEW_BASE] while the exchange is
     * paused, and [PdfException.Code.SYNC_DISABLED] without sync.
     */
    public suspend fun snapshot(): SyncSnapshot =
        viewer.callCancellable { token -> viewer.host.syncSnapshot(documentId, token) }

    /** The key of the annotation [ref] names, or `null` for none or a widget. Throws [PdfException.Code.SYNC_DISABLED] without sync. */
    public suspend fun keyOf(ref: AnnotationRef): SyncKey? = viewer.call { viewer.host.syncKeyOf(documentId, ref) }

    /** The annotation this copy shows under [key], or `null` when it shows none. Throws [PdfException.Code.SYNC_DISABLED] without sync. */
    public suspend fun refOf(key: SyncKey): AnnotationRef? = viewer.call { viewer.host.syncRefOf(documentId, key) }

    internal suspend fun applyChange(change: SyncChange, author: SyncAuthor?, origin: SyncApplyOrigin) =
        viewer.callCancellable { token ->
            viewer.host.syncApply(documentId, change, syncApplyOptions(author, origin), token)
        }

    internal suspend fun applySnapshot(snapshot: SyncSnapshot, author: SyncAuthor?, origin: SyncApplyOrigin) =
        viewer.callCancellable { token ->
            viewer.host.syncApplySnapshot(documentId, snapshot, syncApplyOptions(author, origin), token)
        }

    /**
     * A document opened without sync. Every call throws [PdfException.Code.SYNC_DISABLED].
     */
    public class Disabled internal constructor(documentId: String, viewer: PdfViewer) : DocumentSync(documentId, viewer) {
        override val order: SyncOrder? get() = null

        /** Throws [PdfException.Code.SYNC_DISABLED]. */
        public suspend fun apply(change: SyncChange, origin: SyncApplyOrigin = SyncApplyOrigin()): SyncApplyResult =
            applyChange(change, null, origin)

        /** Throws [PdfException.Code.SYNC_DISABLED]. */
        public suspend fun apply(snapshot: SyncSnapshot, origin: SyncApplyOrigin = SyncApplyOrigin()): SyncApplyResult =
            applySnapshot(snapshot, null, origin)
    }

    /**
     * Client order: each local write's records go to the other copies of the same file, and
     * their records come back through `apply`. [observeChanges] and [sends] throw
     * [PdfException.Code.WRONG_SYNC_ORDER] on a server-ordered document; the `apply` overloads
     * don't check the order (see [DocumentSync]). Calls throw [PdfException.Code.SYNC_DISABLED]
     * on a document without sync, and a change for another file throws
     * [PdfException.Code.OTHER_VERSION].
     */
    public class Client internal constructor(documentId: String, viewer: PdfViewer) : DocumentSync(documentId, viewer) {
        override val order: SyncOrder get() = SyncOrder.CLIENT

        /**
         * Each change a local write of the document makes from when collection
         * starts. A write asked for before then is not sent: [snapshot] covers it.
         * Collection throws [PdfException.Code.SYNC_DISABLED] for a document opened
         * without sync, and `permission-denied` without `doc.annotate.read` and
         * `doc.download`. The flow completes when the document closes or the viewer
         * is destroyed. Nothing waits for what you do with a change: to have a
         * connected document's close wait for each send, collect [sends] instead.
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
         * Each change a local write makes, as [observeChanges] gives them, with a [SyncSend] to
         * answer once the change is sent. On a document the viewer's [SyncConnector] connected,
         * the close waits for every send you haven't answered, up to its deadline (10 seconds
         * for the whole close), before the connection's signal aborts and its `end` runs. A send
         * answered with [SyncSend.failed], or never answered, is reported on
         * [PdfViewer.observeReportedErrors].
         */
        public fun sends(): Flow<SyncSend> = viewer.registry.stream { channel ->
            viewer.call {
                viewer.host.subscribeSyncSends(
                    documentId,
                    object : SyncSendListener {
                        override fun onChange(change: SyncChange, sent: uniffi.epdf_viewer_host.SyncSendCompletion) {
                            channel.trySend(SyncSend(change, sent))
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
         * the result's `dropped`. Otherwise as the overload without an author.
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
    }

    /**
     * Server order: each local edit waits as a [SyncSubmission] until the server's [SyncAnswer]
     * settles it. Send what [pending] lists, in order, each time [pendingFlow] hints, and pass
     * each answer to [answer]. [pending], [pendingFlow] and [answer] throw
     * [PdfException.Code.WRONG_SYNC_ORDER] on a client-ordered document; `apply` there is the
     * trusted restore (see [DocumentSync]). Calls throw [PdfException.Code.SYNC_DISABLED] on a
     * document without sync.
     *
     * A close doesn't wait for submissions in flight: they stay waiting, and with storage
     * ([PdfViewer.open]'s `syncStorage`) the next open sends them again.
     */
    public class Server internal constructor(documentId: String, viewer: PdfViewer) : DocumentSync(documentId, viewer) {
        override val order: SyncOrder get() = SyncOrder.SERVER

        /**
         * Takes the server's rows, in one write. The server's rows are the record, so no author
         * is checked: an `apply` of another order's author overload doesn't exist here. The
         * writes are published as another session's, from [origin].
         */
        public suspend fun apply(change: SyncChange, origin: SyncApplyOrigin = SyncApplyOrigin()): SyncApplyResult =
            applyChange(change, null, origin)

        /** Takes a snapshot of the server's rows, as [apply] takes a change. */
        public suspend fun apply(snapshot: SyncSnapshot, origin: SyncApplyOrigin = SyncApplyOrigin()): SyncApplyResult =
            applySnapshot(snapshot, null, origin)

        /**
         * A copy of every submission the server hasn't answered, in the order they were made,
         * edits from before any collector included. Needs `doc.annotate.read` and
         * `doc.download`.
         */
        public suspend fun pending(): List<SyncSubmission> =
            viewer.callCancellable { token -> viewer.host.syncPending(documentId, token) }

        /**
         * The server's answer to one submission, taken in one write: `SETTLED` when a
         * submission waited under its id, `IGNORED` when none did. Throws `invalid-input` for an
         * answer not of its shape. Needs `doc.annotate.modify` and `doc.annotate.import`.
         */
        public suspend fun answer(answer: SyncAnswer): SyncAnswerOutcome =
            viewer.callCancellable { token -> viewer.host.syncAnswer(documentId, answer, token) }

        /**
         * A hint each time a local edit commits a submission, and once soon after collection
         * starts when one already waits: read [pending] then. The flow completes when the
         * document closes or the viewer is destroyed. Each collection is its own subscription.
         */
        public val pendingFlow: Flow<Unit>
            get() = viewer.registry.stream { channel ->
                viewer.call {
                    viewer.host.subscribeSyncPending(
                        documentId,
                        object : SyncPendingListener {
                            override fun onPending() {
                                channel.trySend(Unit)
                            }

                            override fun onEnd() {
                                channel.close()
                            }
                        },
                    )
                }
            }

        /**
         * How the storage of a document opened with `syncStorage` is doing, or `null` for a
         * document that keeps nothing in storage.
         */
        public suspend fun recovery(): SyncRecovery? =
            viewer.call { viewer.host.syncRecovery(documentId) }?.let { SyncRecovery(documentId, viewer) }
    }
}

/**
 * One change from [DocumentSync.Client.sends], to send to the other copies. Answer it once with
 * [sent] or [failed]; the first answer wins.
 */
public class SyncSend internal constructor(
    /** The records the local write made, and the bytes they name. */
    public val change: SyncChange,
    private val completion: uniffi.epdf_viewer_host.SyncSendCompletion,
) {
    /** The change reached the transport. */
    public fun sent() {
        completion.finish()
    }

    /** Sending failed; reported as [error]'s code and message (`a sync handler of "<id>" failed`). */
    public fun failed(error: Throwable) {
        completion.failWith(HostFailure(error))
    }
}

/**
 * The storage side of a server-ordered document opened with `syncStorage`: where it stands, and
 * what to do after a storage failure.
 */
public class SyncRecovery internal constructor(
    private val documentId: String,
    private val viewer: PdfViewer,
) {
    /**
     * Where the storage stands now, and whether [retry] and [downloadCopy] can run. Throws
     * `unsupported` once the document keeps nothing in storage.
     */
    public suspend fun status(): SyncRecoveryStatus =
        viewer.call { viewer.host.syncRecovery(documentId) }
            ?: throw PdfException(PdfException.Code.UNSUPPORTED, "the document keeps nothing in storage")

    /**
     * Stores the failed update again without repeating the edit. In `FAILED` a success resumes
     * the waiting edit and the document; in `REOPEN` it only saves the update, since the edit
     * was already refused. Throws [PdfException.Code.NO_STORAGE_RETRY] when `canRetry` is false.
     * Cancelling the caller stops the wait, not the store.
     */
    public suspend fun retry() {
        viewer.callCancellable { token -> viewer.host.syncRecoveryRetry(documentId, token) }
    }

    /**
     * The local file as a separate copy, unsaved fields and possibly unconfirmed edits
     * included, after a storage failure left the document to reopen. It neither retries storage
     * nor publishes the refused edit. Needs `doc.download`; throws
     * [PdfException.Code.NO_RECOVERY_COPY] when `canDownloadCopy` is false.
     */
    public suspend fun downloadCopy(): ByteArray =
        viewer.callCancellable { token -> viewer.host.syncRecoveryDownloadCopy(documentId, token) }

    /**
     * Each storage failure that outlasted the automatic retry. While a collector is in, the
     * failed edit waits up to `retryDecisionTimeoutMs` for [retry] instead of being refused, so
     * collect before editing. The flow completes when the document closes or the viewer is
     * destroyed.
     */
    public val failureFlow: Flow<SyncFailureOutcome>
        get() = viewer.registry.stream { channel ->
            viewer.call {
                viewer.host.subscribeSyncFailures(
                    documentId,
                    object : SyncFailureListener {
                        override fun onFailure(outcome: SyncFailureOutcome) {
                            channel.trySend(outcome)
                        }

                        override fun onEnd() {
                            channel.close()
                        }
                    },
                )
            }
        }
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
 * The sync of [document], in the shape of the order it opened with. Asks the document, so it
 * throws `not-found` for one the viewer doesn't have and `not-ready` for one still loading.
 */
public suspend fun PdfViewer.sync(document: DocumentInfo): DocumentSync =
    when (call { host.syncOrder(document.id) }) {
        null -> DocumentSync.Disabled(document.id, this)
        SyncOrder.CLIENT -> DocumentSync.Client(document.id, this)
        SyncOrder.SERVER -> DocumentSync.Server(document.id, this)
    }

/**
 * The client-order sync of [document], without asking it. [DocumentSync.Client.observeChanges]
 * and [DocumentSync.Client.sends] throw [PdfException.Code.WRONG_SYNC_ORDER] when [document] is
 * server-ordered; its other calls work there as [DocumentSync] says. Calls throw
 * [PdfException.Code.SYNC_DISABLED] when it was opened without sync.
 */
public fun PdfViewer.clientSync(document: DocumentInfo): DocumentSync.Client = DocumentSync.Client(document.id, this)

/**
 * The server-order sync of [document], without asking it. [DocumentSync.Server.pending],
 * [DocumentSync.Server.pendingFlow] and [DocumentSync.Server.answer] throw
 * [PdfException.Code.WRONG_SYNC_ORDER] when [document] is client-ordered; its other calls work
 * there as [DocumentSync] says. Calls throw [PdfException.Code.SYNC_DISABLED] when it was opened
 * without sync.
 */
public fun PdfViewer.serverSync(document: DocumentInfo): DocumentSync.Server = DocumentSync.Server(document.id, this)

/** [block], with what the generated codec throws as a [PdfException]. */
private inline fun <T> codec(block: () -> T): T = try {
    block()
} catch (e: Exception) {
    throw PdfException.from(e)
}

/** The text form of [change], for sending it: what [parseSyncChange] reads. */
public fun stringifySyncChange(change: SyncChange): String = codec { uniffi.epdf_viewer_host.stringifySyncChange(change) }

/** The change [text] holds, checked whole: `invalid-input` for anything else. */
public fun parseSyncChange(text: String): SyncChange = codec { uniffi.epdf_viewer_host.parseSyncChange(text) }

/** The text form of [snapshot], resources included: what [parseSyncSnapshot] reads. */
public fun stringifySyncSnapshot(snapshot: SyncSnapshot): String = codec { uniffi.epdf_viewer_host.stringifySyncSnapshot(snapshot) }

/** The snapshot [text] holds, checked whole: `invalid-input` for anything else. */
public fun parseSyncSnapshot(text: String): SyncSnapshot = codec { uniffi.epdf_viewer_host.parseSyncSnapshot(text) }

/**
 * [snapshot] in parts that each fit the size limits and each apply on their own, in order.
 * Throws `invalid-input` for a single record past the limits.
 */
public fun splitSyncSnapshot(snapshot: SyncSnapshot): List<SyncSnapshot> = codec { uniffi.epdf_viewer_host.splitSyncSnapshot(snapshot) }

/** The text form of [answer], for a server to send: what [parseSyncAnswer] reads. */
public fun stringifySyncAnswer(answer: SyncAnswer): String = codec { uniffi.epdf_viewer_host.stringifySyncAnswer(answer) }

/** The answer [text] holds, checked whole: `invalid-input` for anything else. */
public fun parseSyncAnswer(text: String): SyncAnswer = codec { uniffi.epdf_viewer_host.parseSyncAnswer(text) }
