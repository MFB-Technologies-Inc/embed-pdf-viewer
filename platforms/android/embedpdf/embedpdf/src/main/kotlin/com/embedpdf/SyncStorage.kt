package com.embedpdf

import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import uniffi.epdf_viewer_host.SyncStorageAcquireCompletion
import uniffi.epdf_viewer_host.SyncStorageCancellation
import uniffi.epdf_viewer_host.SyncStorageCommitCompletion
import uniffi.epdf_viewer_host.SyncStorageLoadCompletion

/** Who a storage slot belongs to: one exact file and saved layer (`base`), for one user (`userId`). */
public typealias SyncCheckpointScope = uniffi.epdf_viewer_host.SyncCheckpointScope
/**
 * How a document uses its storage: `requireExisting` refuses an absent slot
 * ([PdfException.Code.MISSING_CHECKPOINT]), and the three deadlines, in milliseconds from 1 to
 * 2,147,483,647, default to 30 seconds per storage call, 120 seconds per worker step, and 5
 * minutes for a [SyncRecovery.retry] decision.
 */
public typealias SyncStorageOptions = uniffi.epdf_viewer_host.SyncStorageOptions
/** One row of an effective or kept-aside table, by its key: the record, or `null` to remove it. */
public typealias SyncCheckpointEntry = uniffi.epdf_viewer_host.SyncCheckpointEntry
/** A local change waiting for its server answer, its place in the queue and its JSON. Store it as it is. */
public typealias StoredSyncSubmission = uniffi.epdf_viewer_host.StoredSyncSubmission
/** One entry of the waiting submissions, by submission id: the submission, or `null` to remove it. */
public typealias SyncStoredSubmissionEntry = uniffi.epdf_viewer_host.SyncStoredSubmissionEntry
/** Bytes a stored row names, by their id (`sha256-…`). */
public typealias SyncResource = uniffi.epdf_viewer_host.SyncResource
/** What one committed write changed. Apply each list in order, all of it or none. */
public typealias SyncCheckpointChanges = uniffi.epdf_viewer_host.SyncCheckpointChanges
/** One complete generation of a slot, as [SyncStorageSession.load] answers it. Keep each list in the order it was written. */
public typealias SyncCheckpoint = uniffi.epdf_viewer_host.SyncCheckpoint
/**
 * One atomic publication. Without `changes` it claims the slot for a new `owner`; with them it
 * updates the slot `owner` holds. `expected` is the generation the slot must hold now, `null`
 * for an absent slot.
 */
public typealias SyncStorageBatch = uniffi.epdf_viewer_host.SyncStorageBatch
/**
 * What [SyncStorageSession.commit] did: `STORED` (by this attempt or an earlier one), `STALE`
 * (another generation, owner or version holds the slot), or `ABORTED` (this attempt definitely
 * installed nothing).
 */
public typealias SyncCommitOutcome = uniffi.epdf_viewer_host.SyncCommitOutcome

/**
 * Where a server-ordered document keeps what the server hasn't confirmed yet, so an edit
 * survives a restart. Pass it to [PdfViewer.open] as `syncStorage`, with `sync =
 * OpenSync.SERVER` and a viewer [identity][ViewerConfigBuilder.identity] whose `userId` isn't
 * blank. The open restores the stored checkpoint before the first read, and each edit returns
 * once what it changed is stored.
 *
 * The methods suspend, on [kotlinx.coroutines.Dispatchers.Default], in a scope the viewer owns:
 * the viewer cancels a call it no longer waits for (a deadline, a closed document, a destroyed
 * viewer), and a call that throws, an `Error` included, fails what it serves. One storage can serve every document.
 */
public interface SyncStorage {
    /**
     * Reserves the slot of [scope] for one writer: a session, or `null` when another writer
     * holds it ([PdfException.Code.STORAGE_BUSY]). Never take a slot away from a live writer. A
     * session returned after the call was cancelled is released at once.
     */
    public suspend fun acquire(scope: SyncCheckpointScope): SyncStorageSession?
}

/**
 * An exclusive reservation for one writer on one exact file and layer. The run of
 * `runSyncStorageConformance` (`SyncStorageTest` in this module's tests) is what every
 * implementation must pass.
 */
public interface SyncStorageSession {
    /** One consistent generation, or `null` only for an absent slot. Leaves the slot untouched. */
    public suspend fun load(): SyncCheckpoint?

    /**
     * Compares `batch.version` and `batch.expected` with the slot atomically. A batch without
     * changes claims the slot; for one with changes check the owner too. A retry of an installed
     * generation is `STORED`. `ABORTED` means this attempt definitely installed nothing; a throw
     * says nothing about which generation is durable, and the document needs recovery
     * ([SyncRecovery]). Refuse late calls after [release]. Keep each list's order and apply the
     * resources with the rows, all or none.
     */
    public suspend fun commit(batch: SyncStorageBatch): SyncCommitOutcome

    /**
     * Gives the reservation back, at once, also after a failed or cancelled open. Called on the
     * viewer's thread: don't block. A throw is reported when the document closes
     * ([PdfException.Code.STORAGE_RELEASE_FAILED]).
     */
    public fun release()
}

/** A [Job] as the cancellation a storage call returns. */
private class JobCancellation(private val job: Job) : SyncStorageCancellation {
    override fun cancel() {
        job.cancel()
    }
}

/**
 * [storage] as the viewer's storage trait: each call runs in a coroutine of [scope] and answers
 * its completion from there. The viewer's completions take the first answer and ignore the
 * rest, so an answer after a cancel, which the viewer already failed, does nothing; a
 * reservation that comes then is released.
 */
internal class SyncStorageAdapter(
    private val storage: SyncStorage,
    private val scope: CoroutineScope,
) : uniffi.epdf_viewer_host.SyncStorage {
    override fun acquire(scope: SyncCheckpointScope, completion: SyncStorageAcquireCompletion): SyncStorageCancellation =
        JobCancellation(
            this.scope.launch {
                val session = try {
                    storage.acquire(scope)
                } catch (e: CancellationException) {
                    completion.failWith(HostFailure(e))
                    throw e
                } catch (e: Throwable) {
                    // An Error too, as Actions.kt's verbs do: otherwise the call goes unanswered
                    // until its deadline and the throwable reaches the thread's handler.
                    completion.failWith(HostFailure(e))
                    return@launch
                }
                if (session == null) completion.busy() else completion.acquired(SessionAdapter(session, this@SyncStorageAdapter.scope))
            },
        )
}

private class SessionAdapter(
    private val session: SyncStorageSession,
    private val scope: CoroutineScope,
) : uniffi.epdf_viewer_host.SyncStorageSession {
    override fun load(completion: SyncStorageLoadCompletion): SyncStorageCancellation =
        JobCancellation(
            scope.launch {
                try {
                    // Inside too: a text of the checkpoint may be one the bindings can't encode.
                    completion.loaded(session.load())
                } catch (e: CancellationException) {
                    completion.failWith(HostFailure(e))
                    throw e
                } catch (e: Throwable) {
                    // An Error too, as Actions.kt's verbs do: otherwise the call goes unanswered
                    // until its deadline and the throwable reaches the thread's handler.
                    completion.failWith(HostFailure(e))
                }
            },
        )

    override fun commit(batch: SyncStorageBatch, completion: SyncStorageCommitCompletion): SyncStorageCancellation =
        JobCancellation(
            scope.launch {
                val outcome = try {
                    session.commit(batch)
                } catch (e: CancellationException) {
                    completion.failWith(HostFailure(e))
                    throw e
                } catch (e: Throwable) {
                    // An Error too, as Actions.kt's verbs do: otherwise the call goes unanswered
                    // until its deadline and the throwable reaches the thread's handler.
                    completion.failWith(HostFailure(e))
                    return@launch
                }
                completion.committed(outcome)
            },
        )

    override fun release() {
        try {
            session.release()
        } catch (e: Throwable) {
            throw HostExceptionFailed(readable(e))
        }
    }
}
