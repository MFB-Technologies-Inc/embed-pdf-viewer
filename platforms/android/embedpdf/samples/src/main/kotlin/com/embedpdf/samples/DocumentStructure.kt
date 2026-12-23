package com.embedpdf.samples

import android.content.Context
import android.content.Intent
import android.net.Uri
import com.embedpdf.AttachmentFileSource
import com.embedpdf.DocumentInfo
import com.embedpdf.HistoryEvent
import com.embedpdf.HistoryEventUndoFailed
import com.embedpdf.HistoryEventUndone
import com.embedpdf.LinkActivationUri
import com.embedpdf.MetadataPatch
import com.embedpdf.OutlineCapability
import com.embedpdf.OutlineItemInput
import com.embedpdf.OutlineItemPatch
import com.embedpdf.OutlineItemRef
import com.embedpdf.OutlinePatchKey
import com.embedpdf.PageEditBlankOptions
import com.embedpdf.PageEditPlacementEnd
import com.embedpdf.PageEditTurn
import com.embedpdf.PdfViewer
import com.embedpdf.Size
import com.embedpdf.attachments
import com.embedpdf.history
import com.embedpdf.metadata
import com.embedpdf.outline
import com.embedpdf.pageEdit
import kotlin.time.Duration.Companion.seconds
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.async
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.flow.firstOrNull
import kotlinx.coroutines.withTimeoutOrNull

// Pages, outline, attachments, metadata and history.

/** Lists the pages with their sizes. */
suspend fun listPages(viewer: PdfViewer, document: DocumentInfo) {
    // region pages
    for (page in viewer.pages(document)) {
        // Sizes are PDF points, before the page's rotation.
        println("page ${page.index + 1u}: ${page.width} x ${page.height} pt, turned ${page.rotation} degrees")
    }
    // endregion
}

/** Rotates, deletes, adds and extracts pages. */
suspend fun editPages(viewer: PdfViewer, document: DocumentInfo): ByteArray? {
    val edit = viewer.pageEdit(document)
    if (!edit.canEdit()) return null
    // region page-edit
    val pages = viewer.pages(document).map { it.page }
    // Each edit returns the page list as it now stands.
    edit.rotate(listOf(pages.first()), PageEditTurn.CLOCKWISE)
    if (pages.size > 1) edit.deletePages(listOf(pages.last()))
    // A blank US Letter page at the end.
    val added = edit.insertBlank(PageEditBlankOptions(size = Size(612.0, 792.0), placement = PageEditPlacementEnd))
    // A new PDF of the first page and the new one.
    val extract = edit.extract(listOf(pages.first()) + added.inserted)
    // endregion
    return extract
}

/** Prints the outline as an indented tree and follows a bookmark. */
suspend fun readTheOutline(context: Context, viewer: PdfViewer, document: DocumentInfo) {
    // region outline
    val outline = viewer.outline(document)
    // Nothing reads the outline until you ask.
    outline.ensureLoaded()
    printItems(outline, parent = null, depth = 0)

    // Activating a bookmark goes to its page when the viewer has a stage.
    // A web link comes back for the app to open.
    val first = outline.children().firstOrNull() ?: return
    val activation = outline.activate(first.itemRef)
    if (activation is LinkActivationUri) {
        context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(activation.uri)))
    }
    // endregion
}

// region outline-tree
suspend fun printItems(outline: OutlineCapability, parent: OutlineItemRef?, depth: Int) {
    for (item in outline.children(parent)) {
        println("  ".repeat(depth) + item.title)
        printItems(outline, item.itemRef, depth + 1)
    }
}
// endregion

/** Lists embedded files, reads one and adds another. */
suspend fun workWithAttachments(viewer: PdfViewer, document: DocumentInfo, notes: ByteArray) {
    // region attachments
    val attachments = viewer.attachments(document)
    attachments.ensureLoaded()
    for (file in attachments.files()) {
        println("${file.name}: ${file.sizeBytes ?: 0u} bytes")
    }
    val first = attachments.files().firstOrNull()
    if (first != null && attachments.canDownload()) {
        val content = attachments.download(first)
        println("${content.name}: ${content.data.size} bytes of ${content.mimeType ?: "unknown type"}")
    }
    if (attachments.canAdd()) {
        attachments.add(listOf(AttachmentFileSource(data = notes, name = "notes.txt", mimeType = "text/plain")))
    }
    // endregion
}

/** Reads the Info dictionary and changes two fields. */
suspend fun editMetadata(viewer: PdfViewer, document: DocumentInfo) {
    // region metadata
    val metadata = viewer.metadata(document)
    // Nothing reads the fields until you ask; the snapshot is null until then.
    metadata.ensureLoaded()
    println("title: ${metadata.snapshot()?.title}")
    if (metadata.canUpdate()) {
        // Fields left out keep their values; `clear` removes fields.
        val updated = metadata.update(MetadataPatch(title = "Quarterly report", author = "Reporting team"))
        println("now: ${updated.title} by ${updated.author}")
    }
    // endregion
}

/** Undoes the last change and waits to hear whether the engine took it back. */
suspend fun undoTheLastChange(viewer: PdfViewer, document: DocumentInfo) {
    // region history
    val history = viewer.history(document)
    if (!history.canUndo()) return
    coroutineScope {
        // undo returns once it's submitted, and an event says how it ended.
        // UNDISPATCHED subscribes before async returns, so the event can't come too early.
        val outcome = async(start = CoroutineStart.UNDISPATCHED) {
            // No event comes for a change the engine had already refused, so don't wait forever.
            withTimeoutOrNull(10.seconds) {
                history.observeEvents().firstOrNull { it is HistoryEventUndone || it is HistoryEventUndoFailed }
            }
        }
        history.undo()
        when (val event: HistoryEvent? = outcome.await()) {
            is HistoryEventUndone -> println("undid ${event.label.key}")
            is HistoryEventUndoFailed -> println("couldn't undo: ${event.error.message}")
            // The time ran out, or the document or viewer closed first and completed the flow.
            null -> println("no answer to the undo")
            else -> Unit
        }
    }
    // endregion
}

/** Adds a bookmark for the page on screen, then restyles it. */
suspend fun editTheOutline(viewer: PdfViewer, document: DocumentInfo) {
    // region outline-edit
    val outline = viewer.outline(document)
    outline.ensureLoaded()
    if (!outline.canEdit()) return
    // With no target, the bookmark goes to where the stage is now.
    val added = outline.create(OutlineItemInput(title = "Read this", color = "#d0021b"))
    // A member you leave out keeps its value; `clear` removes one.
    outline.update(added.itemRef, OutlineItemPatch(bold = true, clear = listOf(OutlinePatchKey.COLOR)))
    // endregion
}

/** Sets one custom metadata key and removes another. */
suspend fun editCustomMetadata(viewer: PdfViewer, document: DocumentInfo) {
    // region custom-metadata
    val metadata = viewer.metadata(document)
    metadata.ensureLoaded()
    println(metadata.customSnapshot())
    if (metadata.canUpdate()) {
        // null removes a key, and a key you leave out stays.
        metadata.updateCustom(mapOf("CaseNumber" to "2026-014", "DraftOf" to null))
    }
    // endregion
}
