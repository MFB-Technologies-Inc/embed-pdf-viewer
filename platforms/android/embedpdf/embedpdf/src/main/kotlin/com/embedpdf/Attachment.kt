package com.embedpdf

import kotlinx.coroutines.flow.Flow
import uniffi.epdf_plugin_attachment.AttachmentEventListener
import uniffi.epdf_plugin_attachment.AttachmentHandle

/** A document attachment identified by its `key` in the embedded-files name tree. */
public typealias AttachmentRef = uniffi.epdf_plugin_attachment.AttachmentRef
/**
 * Where the file is embedded, in the document's attachment list or in a page's file attachment
 * annotation.
 */
public typealias AttachmentHome = uniffi.epdf_plugin_attachment.AttachmentHome
/** A file stored in the document's embedded-files name tree. */
public typealias AttachmentHomeDocument = uniffi.epdf_plugin_attachment.AttachmentHome.Document
/** A file carried by a page's file attachment annotation. */
public typealias AttachmentHomePage = uniffi.epdf_plugin_attachment.AttachmentHome.Page
/**
 * One embedded file from either [AttachmentHome].
 *
 * Use `id` with [AttachmentCapability.file]. `name` is the original name, which can contain control
 * characters. Use the cleaned name in [AttachmentContent] when saving. `mimeType`, `description`,
 * `sizeBytes`, `md5`, `createdAt`, and `modifiedAt` are `null` when the file doesn't declare them.
 */
public typealias AttachedFile = uniffi.epdf_plugin_attachment.AttachedFile
/**
 * Bytes to embed, with a name and optional MIME type and description. [AttachmentCapability.add]
 * needs a name. A duplicate name gets a numeric suffix such as `notes (2).txt`.
 */
public typealias AttachmentFileSource = uniffi.epdf_plugin_attachment.AttachmentFileSource
/**
 * The downloaded bytes, a cleaned name, and the declared MIME type, if any. Cleaning removes
 * control and bidirectional formatting characters and trims whitespace. An empty name after
 * cleaning becomes `attachment`.
 */
public typealias AttachmentContent = uniffi.epdf_plugin_attachment.AttachmentContent
/**
 * Confirmed changes to document attachments and reloads from [AttachmentCapability.observeEvents].
 * Page attachment mutations arrive through [AnnotationCapability.observeEvents].
 */
public typealias AttachmentEvent = uniffi.epdf_plugin_attachment.AttachmentEvent
/**
 * A confirmed add, remove, or undo that restores removed files. It carries the affected files and
 * change origin. For removal, it carries the files as they were.
 */
public typealias AttachmentEventChanged = uniffi.epdf_plugin_attachment.AttachmentEvent.Changed
/** The document attachments after the first read or a reread. */
public typealias AttachmentEventResynced = uniffi.epdf_plugin_attachment.AttachmentEvent.Resynced

/**
 * Embedded files from the document and, when installed, its annotation
 * plugin. Get one with [PdfViewer.attachments]; the viewer needs
 * `ViewerConfig(attachment = true)`. Operations that need the document
 * fail with `instance-closed` after it closes. [observeEvents] completes.
 * @sample com.embedpdf.samples.workWithAttachments
 */
public class AttachmentCapability internal constructor(
    private val handle: AttachmentHandle,
    internal val viewer: PdfViewer,
) {
    /**
     * The document's attachments by name, followed by files from page annotations when the
     * annotation plugin is installed. Pending adds and removes are visible. Document attachments
     * appear after [ensureLoaded] reads them.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun files(): List<AttachedFile> = viewer.call { handle.files() }

    /**
     * Looks up an embedded file by its [AttachedFile] `id`. Returns `null` if the current list
     * doesn't have it.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun file(id: String): AttachedFile? = viewer.call { handle.file(id) }

    /**
     * Selected files in selection order. Files no longer in [files] drop out.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun selectedFiles(): List<AttachedFile> = viewer.call { handle.selectedFiles() }

    /**
     * Replaces the selection with these file IDs. An empty list clears it.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun select(files: List<AttachedFile>) {
        viewer.call { handle.select(files) }
    }

    /**
     * Whether a document attachment is still being added or a change to the file's page annotation
     * is waiting for confirmation.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun isPending(file: AttachedFile): Boolean = viewer.call { handle.isPending(file) }

    /**
     * Load state of document attachments, independent of page attachment annotations.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun status(): ResourceStatus = viewer.call { handle.status() }

    /**
     * Whether the session has `doc.download` to take files out of the PDF with [download].
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun canDownload(): Boolean = viewer.call { handle.canDownload() }

    /**
     * Whether the session has `doc.attachments.modify` to add or remove document attachments.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun canAdd(): Boolean = viewer.call { handle.canAdd() }

    /**
     * For a document attachment, the same check as [canAdd]. For a page attachment, checks whether
     * the annotation plugin can delete its annotation. Returns `false` for a page attachment
     * without that plugin.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun canRemove(file: AttachedFile): Boolean = viewer.call { handle.canRemove(file) }

    /**
     * Selects a page attachment's annotation and, with a stage, scrolls it to about 35% down the
     * viewport. A document attachment or a missing annotation has no effect.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun reveal(file: AttachedFile) {
        viewer.call { handle.reveal(file) }
    }

    /**
     * Reads the document attachments if needed or joins the read already in flight. A successful
     * load publishes [AttachmentEventResynced]. A later call retries a failed read.
     *
     * @throws PdfException if the read fails, or with [PdfException.Code.INSTANCE_CLOSED] after
     *   the document closes or the viewer is destroyed.
     * @throws kotlin.coroutines.cancellation.CancellationException if the calling coroutine is
     *   cancelled.
     */
    public suspend fun ensureLoaded() {
        viewer.callCancellable { token -> handle.ensureLoaded(token) }
    }

    /**
     * Re-reads the document attachments. [observeEvents] also reports confirmed changes as they
     * arrive.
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
     * A change that started lands even when the caller is cancelled, and the caller then sees its
     * cancellation rather than the result (see the README's Cancellation section).
     *
     * @throws PdfException with [PdfException.Code.PERMISSION_DENIED] without
     *   `doc.attachments.modify`, [PdfException.Code.INVALID_INPUT] if a source has no name, or
     *   [PdfException.Code.INSTANCE_CLOSED] after the document closes or the viewer is destroyed.
     */
    public suspend fun add(sources: List<AttachmentFileSource>): List<AttachedFile> =
        viewer.callCancellable { token -> handle.add(sources, token) }

    /**
     * A change that started lands even when the caller is cancelled, and the caller then sees its
     * cancellation rather than the result (see the README's Cancellation section).
     *
     * @throws PdfException with [PdfException.Code.PERMISSION_DENIED] without the access
     *   [canRemove] checks, [PdfException.Code.NOT_FOUND] if the file is absent or a page
     *   attachment requires a missing annotation plugin, or [PdfException.Code.INSTANCE_CLOSED]
     *   after the document closes or the viewer is destroyed.
     */
    public suspend fun remove(file: AttachedFile) {
        viewer.callCancellable { token -> handle.remove(file, token) }
    }

    /**
     * Returns an embedded file's bytes and cleaned filename. A pending document attachment waits
     * for its add to settle.
     *
     * @throws PdfException with [PdfException.Code.PERMISSION_DENIED] without `doc.download`,
     *   [PdfException.Code.NOT_FOUND] if the file is unavailable or a page attachment requires a
     *   missing annotation plugin, [PdfException.Code.INVALID_INPUT] if the file decodes past the
     *   engine's size limit, or [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     * @throws kotlin.coroutines.cancellation.CancellationException if the calling coroutine is
     *   cancelled.
     */
    public suspend fun download(file: AttachedFile): AttachmentContent =
        viewer.callCancellable { token -> handle.download(file, token) }

    /**
     * Attachment changes and resyncs. Completes when the document closes (at
     * once if it already has) or the viewer is destroyed. Each collection is a
     * new subscription.
     */
    public fun observeEvents(): Flow<AttachmentEvent> = viewer.registry.stream { channel ->
        handle.subscribe(
            object : AttachmentEventListener {
                override fun onEvent(event: AttachmentEvent) {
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
 * The attachment capability for [document]. Throws `unsupported` when the
 * viewer was built without the attachment plugin, whatever the document's
 * state.
 */
public suspend fun PdfViewer.attachments(document: DocumentInfo): AttachmentCapability =
    AttachmentCapability(call { host.attachments(document.id) }, this)
