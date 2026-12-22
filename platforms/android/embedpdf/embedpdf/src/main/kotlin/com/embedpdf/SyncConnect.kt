package com.embedpdf

import kotlinx.coroutines.CancellableContinuation
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.suspendCancellableCoroutine
import java.lang.ref.WeakReference
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.atomic.AtomicBoolean
import kotlin.coroutines.resume

/**
 * Connects one document to your app's transport: what [ViewerConfigBuilder.sync] calls for each
 * document opened in the viewer's order, before the viewer creates the document's plugins and so
 * before any write. It runs in a coroutine on [Dispatchers.Default] that the viewer owns, never
 * on the viewer's thread.
 *
 * The document stays loading until it returns, so wait only for the initial setup: a connection
 * that waits for the document to open never finishes. Its coroutine is cancelled when the open is
 * cancelled or rolled back, or the viewer is destroyed. A throw, or that cancellation, fails the
 * open with `operation-failed`. Return a [SyncCleanup] to end what it started, such as leaving a
 * room.
 */
public fun interface SyncConnect {
    /** Connects the document through [connection]; returns what ends it, or `null`. */
    public suspend fun connect(connection: SyncConnection): SyncCleanup?
}

/**
 * Ends what a [SyncConnect] started, once, when the document closes or its open is rolled back.
 * The close waits for it up to its deadline (10 seconds for the whole close). A throw is reported
 * on [PdfViewer.observeReportedErrors], and the document closes anyway.
 */
public fun interface SyncCleanup {
    /** Ends what the connection started. */
    public suspend fun end()
}

/** One document a [SyncConnect] connects. */
public class SyncConnection internal constructor(
    /** The document's id, as its [DocumentInfo] will carry it. */
    public val documentId: String,
    /**
     * The document's sync, in the viewer's order. Its calls answer from now on. For a
     * client-order document, send from [DocumentSync.Client.sends]: the close waits for each
     * send you haven't answered before the connection aborts.
     */
    public val sync: DocumentSync,
    private val signal: SyncConnectSignal,
) {
    private val waiters = ConcurrentHashMap.newKeySet<CancellableContinuation<Unit>>()
    private val listening = AtomicBoolean(false)

    /**
     * Whether the connection is over: its setup failed or was cancelled, or the document is
     * closing and the last edits have reached their flows.
     */
    public val isAborted: Boolean get() = signal.isAborted()

    /**
     * Returns once the connection is over, as [isAborted] says, just before the cleanup runs.
     * Cancelling the caller ends the wait and leaves nothing registered. A viewer destroyed before
     * the connection aborts never tells it, so pair a long wait with a timeout or a scope that
     * ends with the viewer.
     */
    public suspend fun aborted() {
        if (signal.isAborted()) return
        suspendCancellableCoroutine { continuation ->
            waiters.add(continuation)
            continuation.invokeOnCancellation { waiters.remove(continuation) }
            // One listener for the connection, however many waits: the signal can't drop one.
            if (listening.compareAndSet(false, true)) {
                signal.onAbort(
                    object : SyncConnectAbortListener {
                        override fun onAbort() = resumeWaiters()
                    },
                )
            }
            // An abort between the check above and the add already told the listener.
            if (signal.isAborted()) resumeWaiters()
        }
    }

    private fun resumeWaiters() {
        for (waiter in waiters) {
            if (waiters.remove(waiter)) waiter.resume(Unit)
        }
    }
}

/**
 * The viewer's [SyncConnect] as the engine calls it. A config holds an unbound one; each
 * [PdfViewer] binds a copy of its own to itself, weakly, since a config can build several
 * viewers. Both calls return at once and settle their completion from a coroutine: the first
 * answer wins, so a late one does nothing.
 */
internal class SyncConnectorBridge(
    private val order: SyncOrder,
    private val connect: SyncConnect,
) : SyncConnector {
    @Volatile private var viewer: WeakReference<PdfViewer>? = null
    private val cleanups = ConcurrentHashMap<String, SyncCleanup>()

    /** A fresh bridge over the same [SyncConnect], for one viewer. */
    fun unbound(): SyncConnectorBridge = SyncConnectorBridge(order, connect)

    fun bind(viewer: PdfViewer) {
        this.viewer = WeakReference(viewer)
    }

    override fun connect(documentId: String, completion: SyncConnectCompletion, signal: SyncConnectSignal) {
        val viewer = viewer?.get() ?: throw HostExceptionFailed("the viewer is gone")
        val sync = when (order) {
            SyncOrder.CLIENT -> DocumentSync.Client(documentId, viewer)
            SyncOrder.SERVER -> DocumentSync.Server(documentId, viewer)
        }
        val job = viewer.storageScope.launch {
            try {
                connect.connect(SyncConnection(documentId, sync, signal))?.let { cleanups[documentId] = it }
                completion.finish()
            } catch (e: CancellationException) {
                completion.failWith(HostFailure(e))
                throw e
            } catch (e: Throwable) {
                completion.failWith(HostFailure(e))
            }
        }
        // A job cancelled before it ran its body still settles.
        job.invokeOnCompletion { cause -> if (cause != null) completion.failWith(HostFailure(cause)) }
        // An open cancelled or rolled back stops a connect still running.
        signal.onAbort(
            object : SyncConnectAbortListener {
                override fun onAbort() {
                    job.cancel()
                }
            },
        )
        if (signal.isAborted()) job.cancel()
    }

    override fun end(documentId: String, completion: SyncConnectCompletion) {
        val cleanup = cleanups.remove(documentId)
        if (cleanup == null) {
            completion.finish()
            return
        }
        // Not the viewer's scope: a destroy cancels that, and the cleanup still has to run.
        CoroutineScope(Dispatchers.Default).launch {
            try {
                cleanup.end()
                completion.finish()
            } catch (e: Throwable) {
                completion.failWith(HostFailure(e))
            }
        }
    }
}
