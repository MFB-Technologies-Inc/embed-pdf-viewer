package com.embedpdf

import uniffi.epdf_ffi.ViewerException
import kotlin.coroutines.cancellation.CancellationException

/**
 * What every viewer and capability call throws.
 *
 * [code] is a [Code]: one of the kernel's nine plugin error codes, the
 * `PluginErrorCode` vocabulary of the TypeScript kernel's `toPluginError`, the
 * bindings' own `invalid-state`, or any other string the kernel adds later.
 * See [Code] for what each one means.
 *
 * An engine's own code (`NotFound`, `DocPasswordIncorrect`) never appears here:
 * it maps as `toPluginError` maps it, and [detail] is the engine's message with
 * no code in front. [name] says what raised the error (`PluginError`,
 * `EngineError`, `AbortError`, or a foreign error's type), and is for logging
 * rather than matching.
 *
 * Match a code with `when`:
 *
 * ```kotlin
 * try {
 *     viewer.unlock(document, password)
 * } catch (e: PdfException) {
 *     if (e.code == PdfException.Code.PERMISSION_DENIED) showWrongPassword()
 * }
 * ```
 *
 * Two exceptions are equal when their name, code and detail are.
 *
 * @property code the kernel error code, the part of the error to match on.
 * @property detail the engine's message; also [message].
 * @property name what raised the error, such as `PluginError`, `EngineError`,
 *   `AbortError` or `Closed`, or a foreign error's class name. It's for
 *   logging; match on [code] instead.
 * @sample com.embedpdf.samples.findWithErrors
 */
public class PdfException(
    public val code: Code,
    public val detail: String,
    public val name: String = "PluginError",
    cause: Throwable? = null,
) : Exception(detail, cause) {
    /**
     * A kernel error code. [value] is the wire string.
     *
     * The set is open, so this is a value class rather than an enum: a code the
     * kernel adds later needs no new constant to round-trip, and adding one
     * breaks no caller's exhaustive `when`. `Code("quota-exceeded")` is a code.
     *
     * @property value the wire string, such as `not-found`. Any string is
     *   accepted.
     */
    @JvmInline
    public value class Code(public val value: String) {
        /** The wire string. */
        override fun toString(): String = value

        /** The codes the kernel and the bindings use today. */
        public companion object {
            /**
             * `permission-denied`: the scope, the document's permissions or its
             * password refused it (a wrong `unlock` password is this).
             */
            public val PERMISSION_DENIED: Code = Code("permission-denied")

            /**
             * `unsupported`: the plugin isn't in the `ViewerConfig`, the engine can't do it, or
             * nobody saves or picks the file ([PdfViewer.setPlatform]).
             */
            public val UNSUPPORTED: Code = Code("unsupported")

            /** `not-found`: no such document, page, annotation or other resource. */
            public val NOT_FOUND: Code = Code("not-found")

            /** `not-ready`: the document is still loading, is locked, or failed. */
            public val NOT_READY: Code = Code("not-ready")

            /** `invalid-input`: an invalid argument or a download without a PDF header. */
            public val INVALID_INPUT: Code = Code("invalid-input")

            /** `conflict`: the document changed under the call. */
            public val CONFLICT: Code = Code("conflict")

            /** `instance-closed`: the document closed or the viewer shut down. */
            public val INSTANCE_CLOSED: Code = Code("instance-closed")

            /** `operation-cancelled`: the call was cancelled. */
            public val OPERATION_CANCELLED: Code = Code("operation-cancelled")

            /** `operation-failed`: anything else. */
            public val OPERATION_FAILED: Code = Code("operation-failed")

            /**
             * `invalid-state`, the bindings' own code: a value that didn't survive
             * the trip across the boundary (a record the kernel answered without a
             * field, a count past `Int`). It is a bug to report, not something a
             * caller did.
             */
            public val INVALID_STATE: Code = Code("invalid-state")

            /** `sync-disabled`: [DocumentSync] on a document opened without sync. */
            public val SYNC_DISABLED: Code = Code("sync-disabled")

            /**
             * `other-version`: a sync change or snapshot of another file, another saved layer, or
             * the file before a completed signature.
             */
            public val OTHER_VERSION: Code = Code("other-version")

            /**
             * `needs-new-base`: pages were added, deleted, restored, reordered or rotated,
             * or redactions were applied since the document was opened, or a signature was completed
             * in a document with a [SyncStorage].
             * [DocumentSync.Client.apply] and [DocumentSync.snapshot] throw it until the document is
             * saved and opened again, also after an undo. [DocumentSync.Client.observeChanges]
             * doesn't throw it: its flow goes silent.
             */
            public val NEEDS_NEW_BASE: Code = Code("needs-new-base")

            /** `wrong-sync-order`: a call of one sync order on a document opened in the other ([DocumentSync]). */
            public val WRONG_SYNC_ORDER: Code = Code("wrong-sync-order")

            /** `pending-submissions`: a page edit, a signing or applying redactions while server-ordered submissions wait for answers. */
            public val PENDING_SUBMISSIONS: Code = Code("pending-submissions")

            /** `recovery-required`: the document's storage failed. Every call that reaches the engine, except [SyncRecovery] and closing, throws it until the document is closed and opened again. */
            public val RECOVERY_REQUIRED: Code = Code("recovery-required")

            /** `storage-unavailable`: a [SyncStorage] call failed, so opening or unlocking the document did. An edit that can't be stored throws [RECOVERY_REQUIRED]. */
            public val STORAGE_UNAVAILABLE: Code = Code("storage-unavailable")

            /** `storage-timeout`: a [SyncStorage] call outlasted `storageTimeoutMs` while the document opened or unlocked. An edit throws [RECOVERY_REQUIRED] instead. */
            public val STORAGE_TIMEOUT: Code = Code("storage-timeout")

            /** `storage-busy`: another writer holds the storage slot ([SyncStorage.acquire] answered `null`). */
            public val STORAGE_BUSY: Code = Code("storage-busy")

            /** `storage-release-failed`: [SyncStorageSession.release] threw; reported when the document closes. */
            public val STORAGE_RELEASE_FAILED: Code = Code("storage-release-failed")

            /** `no-storage-retry`: [SyncRecovery.retry] while `canRetry` is false. */
            public val NO_STORAGE_RETRY: Code = Code("no-storage-retry")

            /** `no-recovery-copy`: [SyncRecovery.downloadCopy] while `canDownloadCopy` is false. */
            public val NO_RECOVERY_COPY: Code = Code("no-recovery-copy")

            /** `recovery-copy-timeout`: the recovery copy outlasted `workerTimeoutMs`. */
            public val RECOVERY_COPY_TIMEOUT: Code = Code("recovery-copy-timeout")

            /** `restore-timeout`: restoring the stored checkpoint outlasted `workerTimeoutMs`. */
            public val RESTORE_TIMEOUT: Code = Code("restore-timeout")

            /** `missing-checkpoint`: `requireExisting` and the storage slot is absent. */
            public val MISSING_CHECKPOINT: Code = Code("missing-checkpoint")

            /** `invalid-checkpoint`: the stored checkpoint doesn't read. One of another file is [OTHER_VERSION]. */
            public val INVALID_CHECKPOINT: Code = Code("invalid-checkpoint")

            /** `stale-checkpoint`: the open's claim of its storage slot came back `STALE`: another generation, owner or version holds it. */
            public val STALE_CHECKPOINT: Code = Code("stale-checkpoint")

            /** `mixed-base-change`: in server order, one write that changes annotations and pages together; make them separate edits. */
            public val MIXED_BASE_CHANGE: Code = Code("mixed-base-change")

            /** `sync-too-complex`: an apply whose refusals depend on each other too deeply; send smaller batches. */
            public val SYNC_TOO_COMPLEX: Code = Code("sync-too-complex")

            /** `pending-full`: the queue of server-ordered submissions, or its bytes, has no room for another edit. */
            public val PENDING_FULL: Code = Code("pending-full")
        }
    }

    /** The code and the detail, for logs: `not-found: no page p9`. */
    override fun toString(): String = "$code: $detail"

    /** `true` when [other] is a [PdfException] with the same [name], [code] and [detail]; the cause isn't compared. */
    override fun equals(other: Any?): Boolean =
        other is PdfException && other.name == name && other.code == code && other.detail == detail

    /** A hash of [name], [code] and [detail], consistent with [equals]. */
    override fun hashCode(): Int = (name.hashCode() * 31 + code.hashCode()) * 31 + detail.hashCode()

    internal companion object {
        /**
         * The exception a call surfaces for [error]: a generated `ViewerException`
         * keeps the kernel's name, code and message, a `PdfException` is itself,
         * a cancellation is `operation-cancelled`, a generated object used
         * after its handle was released is `instance-closed`, and anything else is
         * `operation-failed` under its class name.
         */
        fun from(error: Throwable): PdfException = when (error) {
            is PdfException -> error
            is ViewerException.Kernel ->
                PdfException(error.code?.let(::Code) ?: Code.OPERATION_FAILED, error.detail, error.name, error)
            is ViewerException.Closed ->
                PdfException(Code.INSTANCE_CLOSED, "The viewer has shut down.", "Closed", error)
            is CancellationException ->
                PdfException(Code.OPERATION_CANCELLED, "operation cancelled", "AbortError", error)
            // A generated object whose handle was released: a capability or
            // viewer used after `close()`.
            is IllegalStateException if error.message?.endsWith(" object has already been destroyed") == true ->
                PdfException(Code.INSTANCE_CLOSED, readable(error), "Closed", error)
            else -> PdfException(Code.OPERATION_FAILED, readable(error), error.javaClass.simpleName, error)
        }
    }
}

/** A message for an error nobody gave a code: its message, or its class name. The bindings can pass it on. */
internal fun readable(error: Throwable): String = wellFormed(error.message ?: error.toString())

/**
 * [text] with U+FFFD for each half of a surrogate pair. The bindings' encoder throws for such a
 * half, and where it throws in an answer to the viewer, the viewer waits for that answer for good.
 */
internal fun wellFormed(text: String): String {
    if (Charsets.UTF_8.newEncoder().canEncode(text)) return text
    return buildString(text.length) {
        var at = 0
        while (at < text.length) {
            val unit = text[at++]
            when {
                !unit.isSurrogate() -> append(unit)
                unit.isHighSurrogate() && at < text.length && text[at].isLowSurrogate() -> append(unit).append(text[at++])
                else -> append('\uFFFD')
            }
        }
    }
}
