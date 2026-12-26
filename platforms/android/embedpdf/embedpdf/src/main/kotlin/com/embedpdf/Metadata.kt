package com.embedpdf

import kotlinx.coroutines.flow.Flow
import uniffi.epdf_plugin_metadata.MetadataEventListener
import uniffi.epdf_plugin_metadata.MetadataHandle

/**
 * The PDF Info dictionary's custom keys and their values. [DocumentMetadata] holds the standard
 * fields.
 */
public typealias CustomMetadata = Map<String, String>
/**
 * A confirmed change to the custom keys, whoever made it. It carries the current map, the previous
 * map when known, and the keys added, changed, or removed.
 */
public typealias CustomMetadataUpdatedEvent = uniffi.epdf_plugin_metadata.CustomMetadataUpdatedEvent
/**
 * The PDF Info dictionary's standard fields. Unset text fields are `null`. `createdAt` and
 * `modifiedAt` are ISO 8601 strings, and `trapped` is always present.
 */
public typealias DocumentMetadata = uniffi.epdf_plugin_metadata.DocumentMetadata
/**
 * The PDF's `/Trapped` field, which can be true, false, or unknown. You can set it in a patch, and
 * it can't be cleared.
 */
public typealias DocumentMetadataTrapped = uniffi.epdf_plugin_metadata.DocumentMetadataTrapped
/**
 * A partial change to the standard Info fields. A `null` field keeps its value unless named in
 * `clear`. Supply `createdAt` and `modifiedAt` as ISO 8601 date-and-time strings. A field
 * that's both set and cleared fails with [PdfException.Code.INVALID_INPUT], and a malformed date with
 * that or [PdfException.Code.OPERATION_FAILED]. Change custom keys with [MetadataCapability.updateCustom].
 */
public typealias MetadataPatch = uniffi.epdf_plugin_metadata.MetadataPatch
/** A standard Info text field that you can remove through [MetadataPatch]. */
public typealias MetadataField = uniffi.epdf_plugin_metadata.MetadataField
/**
 * A confirmed change to standard Info fields, whoever made it. It carries the current metadata, the
 * previous metadata when known, and the keys changed.
 */
public typealias MetadataUpdatedEvent = uniffi.epdf_plugin_metadata.MetadataUpdatedEvent
/**
 * The load state of a document resource. `IDLE` means no read has been requested. A read sets
 * `LOADING` and then `READY`, `FORBIDDEN` if permission is refused, or `ERROR` if it fails.
 */
public typealias ResourceStatus = uniffi.epdf_ffi.ResourceStatus
/**
 * Confirmed changes and engine reads for the standard Info fields and custom keys. Collect them
 * with [MetadataCapability.observeEvents].
 */
public typealias MetadataEvent = uniffi.epdf_plugin_metadata.MetadataEvent
/**
 * The standard Info fields have a confirmed change. [MetadataUpdatedEvent] carries the new and
 * previous values.
 */
public typealias MetadataEventUpdated = uniffi.epdf_plugin_metadata.MetadataEvent.Updated
/** The standard Info fields were read from the engine, for the first time or again. */
public typealias MetadataEventResynced = uniffi.epdf_plugin_metadata.MetadataEvent.Resynced
/**
 * The custom Info keys have a confirmed change. [CustomMetadataUpdatedEvent] carries the new and
 * previous values.
 */
public typealias MetadataEventCustomUpdated = uniffi.epdf_plugin_metadata.MetadataEvent.CustomUpdated
/** The custom Info keys were read from the engine, for the first time or again. */
public typealias MetadataEventCustomResynced = uniffi.epdf_plugin_metadata.MetadataEvent.CustomResynced

/**
 * A document's Info dictionary, read and edited. Get one with
 * [PdfViewer.metadata]; the viewer needs `ViewerConfig(metadata = true)`. It
 * keeps the viewer alive. Operations that need the document fail with `instance-closed`
 * after it closes. [observeEvents] completes.
 * @sample com.embedpdf.samples.editMetadata
 */
public class MetadataCapability internal constructor(
    private val handle: MetadataHandle,
    internal val viewer: PdfViewer,
) {
    /** The custom keys: `null` until the first read lands. */
    public suspend fun customSnapshot(): CustomMetadata? = viewer.call { handle.customSnapshot() }

    /**
     * Load state for the custom Info keys. [ensureLoaded] requests both the standard fields and the
     * custom keys. [refreshCustom] reads the custom keys alone.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun customStatus(): ResourceStatus = viewer.call { handle.customStatus() }

    /**
     * Sets keys mapped to a value and removes keys mapped to `null`; a key left out stays.
     * Use 1 to 127 printable ASCII characters per key, with no leading slash. Standard Info
     * names are reserved for [update].
     *
     * A change that started lands even when the caller is cancelled, and the caller then sees its
     * cancellation rather than the result (see the
     * [Cancellation guide](https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/guides/concepts.html#cancellation)).
     *
     * @throws PdfException with [PdfException.Code.PERMISSION_DENIED] without
     *   `doc.metadata.modify`, [PdfException.Code.INVALID_INPUT] for an invalid or reserved key,
     *   or [PdfException.Code.INSTANCE_CLOSED] after the document closes or the viewer is destroyed.
     */
    public suspend fun updateCustom(patch: Map<String, String?>): CustomMetadata =
        viewer.callCancellable { token -> handle.updateCustom(patch, token) }

    /**
     * Re-reads the custom keys.
     * Cancelling the call stops waiting. A read already requested can still update [customSnapshot].
     *
     * @throws PdfException if the read fails, or with [PdfException.Code.INSTANCE_CLOSED] after
     *   the document closes or the viewer is destroyed.
     * @throws kotlin.coroutines.cancellation.CancellationException if the calling coroutine is
     *   cancelled.
     */
    public suspend fun refreshCustom() {
        viewer.callCancellable { token -> handle.refreshCustom(token) }
    }

    /**
     * The current metadata: `null` until the first read lands, or while
     * reading is forbidden (see [status]).
     */
    public suspend fun snapshot(): DocumentMetadata? = viewer.call { handle.snapshot() }

    /**
     * Load state for the standard Info fields. Read [customStatus] for the separate status of the
     * custom keys.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun status(): ResourceStatus = viewer.call { handle.status() }

    /** Whether this caller may change the Info dict (`doc.metadata.modify`). */
    public suspend fun canUpdate(): Boolean = viewer.call { handle.canUpdate() }

    /**
     * Ensures the standard fields and custom keys are both loaded, joining
     * reads already in progress. [refresh] rereads the standard fields and
     * [refreshCustom] rereads the custom keys. Cancelling this call leaves
     * the shared reads running.
     *
     * @throws PdfException if reading either the standard fields or the custom keys fails, or with
     *   [PdfException.Code.INSTANCE_CLOSED] after the document closes or the viewer is destroyed.
     */
    public suspend fun ensureLoaded() {
        viewer.callCancellable { token -> handle.ensureLoaded(token) }
    }

    /**
     * Returns once the confirmed change has reached the snapshot and [observeEvents].
     *
     * A change that started lands even when the caller is cancelled, and the caller then sees its
     * cancellation rather than the result (see the
     * [Cancellation guide](https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/guides/concepts.html#cancellation)).
     *
     * @throws PdfException with [PdfException.Code.PERMISSION_DENIED] without
     *   `doc.metadata.modify`, [PdfException.Code.INVALID_INPUT] for a field that's both
     *   set and cleared, that or [PdfException.Code.OPERATION_FAILED] for a malformed date, or
     *   [PdfException.Code.INSTANCE_CLOSED] after the document
     *   closes or the viewer is destroyed.
     */
    public suspend fun update(patch: MetadataPatch): DocumentMetadata =
        viewer.callCancellable { token -> handle.update(patch, token) }

    /**
     * Re-reads the standard Info fields. If a read is already in flight, queues one more read. This
     * leaves the custom keys alone.
     * Cancelling the call stops waiting. A read already requested can still update [snapshot].
     *
     * @throws PdfException if the read fails, or with [PdfException.Code.INSTANCE_CLOSED] after
     *   the document closes or the viewer is destroyed.
     * @throws kotlin.coroutines.cancellation.CancellationException if the calling coroutine is
     *   cancelled.
     */
    public suspend fun refresh() {
        viewer.callCancellable { token -> handle.refresh(token) }
    }

    /**
     * Confirmed changes, whoever made them. Completes when the document closes
     * (at once if it already has) or the viewer is destroyed. Each collection
     * is a new subscription.
     */
    public fun observeEvents(): Flow<MetadataEvent> = viewer.registry.stream { channel ->
        handle.subscribe(
            object : MetadataEventListener {
                override fun onEvent(event: MetadataEvent) {
                    channel.trySend(event)
                }

                override fun onEnd() {
                    channel.close()
                }
            },
        )
    }
}

/**
 * The metadata capability for [document]. Throws `unsupported` when the
 * viewer was built without the metadata plugin, whatever the document's state.
 */
public suspend fun PdfViewer.metadata(document: DocumentInfo): MetadataCapability =
    MetadataCapability(call { host.metadata(document.id) }, this)
