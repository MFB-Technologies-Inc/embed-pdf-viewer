package com.embedpdf.samples

import android.content.Context
import android.util.Log
import androidx.activity.compose.LocalActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.draganddrop.dragAndDropTarget
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Button
import androidx.compose.material3.Text
import androidx.compose.material3.TextField
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draganddrop.DragAndDropEvent
import androidx.compose.ui.draganddrop.DragAndDropTarget
import androidx.compose.ui.draganddrop.mimeTypes
import androidx.compose.ui.draganddrop.toAndroidDragEvent
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.input.ImeAction
import com.embedpdf.AttachedFile
import com.embedpdf.AttachmentCapability
import com.embedpdf.AttachmentEventChanged
import com.embedpdf.AttachmentEventResynced
import com.embedpdf.AttachmentFileSource
import com.embedpdf.DocumentEventPagesChanged
import com.embedpdf.DocumentInfo
import com.embedpdf.DocumentStatus
import com.embedpdf.HistoryEvent
import com.embedpdf.HistoryEventUndoFailed
import com.embedpdf.HistoryEventUndone
import com.embedpdf.LinkActivationUri
import com.embedpdf.MetadataCapability
import com.embedpdf.MetadataEventCustomResynced
import com.embedpdf.MetadataEventCustomUpdated
import com.embedpdf.MetadataEventResynced
import com.embedpdf.MetadataEventUpdated
import com.embedpdf.MetadataField
import com.embedpdf.MetadataPatch
import com.embedpdf.OutlineCapability
import com.embedpdf.OutlineEventChanged
import com.embedpdf.OutlineEventResynced
import com.embedpdf.OutlineItem
import com.embedpdf.OutlineItemInput
import com.embedpdf.OutlineItemPatch
import com.embedpdf.OutlineItemRef
import com.embedpdf.OutlinePatchKey
import com.embedpdf.OutlinePositionAfter
import com.embedpdf.OutlinePositionStart
import com.embedpdf.PageDestinationFit
import com.embedpdf.PageDestinationFitB
import com.embedpdf.PageDestinationFitBh
import com.embedpdf.PageDestinationFitBv
import com.embedpdf.PageDestinationFitH
import com.embedpdf.PageDestinationFitR
import com.embedpdf.PageDestinationFitV
import com.embedpdf.PageDestinationXyz
import com.embedpdf.PageEditBlankOptions
import com.embedpdf.PageEditBytesOptions
import com.embedpdf.PageEditPlacementAfter
import com.embedpdf.PageEditPlacementBefore
import com.embedpdf.PageEditPlacementEnd
import com.embedpdf.PageEditPlacementStart
import com.embedpdf.PageEditRotation
import com.embedpdf.PageEditTurn
import com.embedpdf.PageLinkTargetGoto
import com.embedpdf.PageRef
import com.embedpdf.PdfException
import com.embedpdf.PdfViewer
import com.embedpdf.Size
import com.embedpdf.attachments
import com.embedpdf.compose.AttachmentExportDocument
import com.embedpdf.history
import com.embedpdf.metadata
import com.embedpdf.models.AttachmentModel
import com.embedpdf.outline
import com.embedpdf.pageEdit
import com.embedpdf.stage
import java.io.File
import java.io.IOException
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import kotlin.time.Duration.Companion.seconds
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.async
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.flow.filter
import kotlinx.coroutines.flow.firstOrNull
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.onStart
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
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
    // A web link comes back for the app to open, unless a ViewerUriOpener already has it.
    val first = outline.children().firstOrNull() ?: return
    val activation = outline.activate(first.itemRef)
    // The PDF chose that address, so openLink checks its scheme first.
    if (activation is LinkActivationUri) openLink(context, activation.uri)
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

/** Merges another PDF's pages in, from its bytes and from an open document. */
suspend fun mergePages(viewer: PdfViewer, document: DocumentInfo, appendix: ByteArray, protectedPdf: ByteArray, password: String) {
    // region merge
    val edit = viewer.pageEdit(document)
    // Every page of the other PDF, after the last one here.
    edit.insert(appendix)
    // Or some of them, by zero-based index in the other PDF, in front.
    edit.insert(appendix, PageEditBytesOptions(pageIndexes = listOf(0u, 2u), placement = PageEditPlacementStart))

    // Bytes that need a password can't be inserted. Open that PDF beside this one instead.
    var opened: DocumentInfo? = null
    try {
        // Not cancellable, so a tab that opened is always closed again.
        withContext(NonCancellable) { opened = viewer.open(protectedPdf, password = password, activate = false) }
        val other = opened
        if (other != null && other.status == DocumentStatus.READY) {
            edit.insert(viewer.pages(other).map { it.page }, source = other, placement = PageEditPlacementEnd)
        }
    } finally {
        opened?.let { closeTab(viewer, it) }
    }
    // endregion
}

/** Writes each page as a PDF of its own. */
suspend fun splitIntoPages(viewer: PdfViewer, document: DocumentInfo, folder: File) {
    // region split
    val edit = viewer.pageEdit(document)
    if (!edit.canExtract()) return
    for (page in viewer.pages(document)) {
        writeWhole(File(folder, "page-${page.index + 1u}.pdf"), edit.extract(listOf(page.page)))
    }
    // endregion
}

/** Turns, copies and moves the pages the user picked. */
suspend fun arrangeSelectedPages(viewer: PdfViewer, document: DocumentInfo, picked: List<PageRef>) {
    // region arrange-pages
    val edit = viewer.pageEdit(document)
    // The selection is state your organizer's thumbnails can share. It changes no page.
    edit.select(picked)
    val pages = edit.selectedPages()
    if (pages.isEmpty()) return
    // Upright whatever they were. `rotate` turns them from where they are.
    edit.setRotation(pages, PageEditRotation.NONE)
    // With no placement, the copies go after the last page you named.
    val copies = edit.duplicate(pages)
    edit.movePages(copies.inserted, PageEditPlacementEnd)
    // endregion
}

/** Files bookmarks under a chapter, then moves and deletes them. */
suspend fun arrangeOutline(viewer: PdfViewer, document: DocumentInfo) {
    // region outline-arrange
    val outline = viewer.outline(document)
    outline.ensureLoaded()
    if (!outline.canEdit()) return
    val firstPage = viewer.page(index = 0, document = document) ?: return
    // `clearTarget` makes a heading that goes nowhere.
    val chapter = outline.create(OutlineItemInput(title = "Chapter 1", clearTarget = true, position = OutlinePositionStart))
    val section = outline.create(
        OutlineItemInput(
            title = "Summary",
            parent = chapter.itemRef,
            target = PageLinkTargetGoto(PageDestinationFit(firstPage.page)),
        ),
    )
    // To the top level, right after the chapter. A null parent is the top level.
    outline.move(listOf(section.itemRef), parent = null, position = OutlinePositionAfter(chapter.itemRef))
    // Takes everything under it too. One undo brings it all back.
    outline.delete(listOf(chapter.itemRef))
    // endregion
}

/** Shows which bookmark the reader is at. */
suspend fun showCurrentBookmark(viewer: PdfViewer, document: DocumentInfo) {
    // region outline-current
    val outline = viewer.outline(document)
    outline.ensureLoaded()
    // The last bookmark at or above the top of the view. Null without a stage.
    val current = outline.currentItem() ?: return
    // Opens the items above it, so its row is there to highlight.
    outline.reveal(current)
    for (row in outline.rows()) {
        val marker = if (row.item.itemRef == current) ">" else " "
        println("$marker ${"  ".repeat(row.depth.toInt())}${row.item.title}")
    }
    // endregion
}

/** Removes a file, or shows the page it sits on. */
suspend fun removeAttachment(viewer: PdfViewer, document: DocumentInfo, name: String) {
    // region attachment-remove
    val attachments = viewer.attachments(document)
    attachments.ensureLoaded()
    val file = attachments.files().firstOrNull { it.name == name } ?: return
    // Scrolls to a file that sits on a page and selects it. Does nothing for one of the document's.
    attachments.reveal(file)
    // Asks about this file: one on a page is an annotation, with a permission of its own.
    if (attachments.canRemove(file)) attachments.remove(file)
    // endregion
}

/** Stamps the time of the edit, which no call does by itself. */
suspend fun stampModifiedDate(viewer: PdfViewer, document: DocumentInfo): ByteArray? {
    // region metadata-date
    val metadata = viewer.metadata(document)
    if (!metadata.canUpdate()) return null
    // ISO 8601, in whole seconds, such as 2026-03-01T09:30:00+01:00.
    val now = SimpleDateFormat("yyyy-MM-dd'T'HH:mm:ssXXX", Locale.ROOT).format(Date())
    metadata.update(MetadataPatch(modifiedAt = now, clear = listOf(MetadataField.SUBJECT)))
    return viewer.save(document)
    // endregion
}

/** Follows changes to the outline, the attachments and the metadata. */
fun CoroutineScope.followStructure(outline: OutlineCapability, attachments: AttachmentCapability, metadata: MetadataCapability): Job {
    // region structure-events
    val following = launch {
        launch {
            outline.observeEvents().collect { event ->
                when (event) {
                    is OutlineEventChanged -> println("${event.kind}: ${event.items.size} bookmarks")
                    is OutlineEventResynced -> println("the outline was read again")
                }
            }
        }
        launch {
            attachments.observeEvents().collect { event ->
                when (event) {
                    is AttachmentEventChanged -> println("${event.kind}: ${event.files.map { it.name }}")
                    is AttachmentEventResynced -> println("${event.files.size} files")
                }
            }
        }
        launch {
            metadata.observeEvents().collect { event ->
                when (event) {
                    is MetadataEventUpdated -> println("changed: ${event.event.changedKeys}")
                    is MetadataEventCustomUpdated -> println("a custom key changed")
                    is MetadataEventResynced, is MetadataEventCustomResynced -> println("the metadata was read again")
                }
            }
        }
    }
    // endregion
    return following
}

// region clean-name
/** An attached file's name for your list, without the characters that can disguise it. */
fun cleanName(name: String): String =
    name.replace(Regex("[\\p{Cc}\\u061C\\u200E\\u200F\\u202A-\\u202E\\u2066-\\u2069]"), "")
        .trim()
        .ifEmpty { "attachment" }
// endregion

// region attachment-buttons
@Composable
fun SaveFileButton(model: AttachmentModel, file: AttachedFile) {
    val scope = rememberCoroutineScope()
    val resolver = LocalContext.current.contentResolver
    val picker = rememberLauncherForActivityResult(AttachmentExportDocument.contract()) { uri ->
        if (uri != null) {
            scope.launch {
                // Null when the download failed. `model.error` says why.
                val content = model.download(file) ?: return@launch
                try {
                    AttachmentExportDocument.write(content.data, uri, resolver)
                } catch (e: IOException) {
                    model.fileOperationFailed(e)
                }
            }
        }
    }
    val canDownload by model.canDownload.collectAsState()
    // The PDF chose the name, so it can hold slashes. The user can still change it in the picker.
    Button(onClick = { picker.launch(cleanName(file.name).replace(Regex("[/\\\\]"), "_")) }, enabled = canDownload) {
        Text("Save a copy")
    }
}

@Composable
fun AttachFilesButton(model: AttachmentModel) {
    val scope = rememberCoroutineScope()
    val resolver = LocalContext.current.contentResolver
    val picker = rememberLauncherForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { uris ->
        if (uris.isNotEmpty()) scope.launch { model.importFiles(uris, resolver) }
    }
    val canAdd by model.canAdd.collectAsState()
    Button(onClick = { picker.launch(arrayOf("*/*")) }, enabled = canAdd) { Text("Attach files") }
}
// endregion

/** Moves [page] one place later in the document. */
suspend fun movePageLater(viewer: PdfViewer, document: DocumentInfo, page: PageRef) {
    // region move-later
    val pages = viewer.pages(document).map { it.page }
    // The page after this one. None when it's already last, or gone.
    val next = pages.getOrNull(pages.indexOf(page) + 1)
    if (page in pages && next != null) {
        viewer.pageEdit(document).movePages(listOf(page), PageEditPlacementAfter(next))
    }
    // endregion
}

// region page-count
@Composable
fun PageCount(viewer: PdfViewer, document: DocumentInfo) {
    val count by produceState(0, document.id) {
        viewer.observeDocumentEvents()
            .filter { it is DocumentEventPagesChanged && it.documentId == document.id }
            .map { }
            .onStart { emit(Unit) } // the count as it is now
            .collect { value = viewer.pages(document).size }
    }
    Text("$count pages")
}
// endregion

// region insert-here
suspend fun insertHere(viewer: PdfViewer, document: DocumentInfo, files: Map<String, ByteArray>): List<String> {
    val stage = viewer.stage(document)
    val edit = viewer.pageEdit(document)
    if (!edit.canEdit()) return files.keys.toList() // the user may not change the pages
    var last = stage.currentPage()
    var first: PageRef? = null
    val refused = mutableListOf<String>()
    for ((name, bytes) in files) {
        try {
            val placement = last?.let { PageEditPlacementAfter(it) } ?: PageEditPlacementEnd
            val inserted = edit.insert(bytes, PageEditBytesOptions(placement = placement)).inserted
            first = first ?: inserted.firstOrNull()
            last = inserted.lastOrNull() ?: last
        } catch (e: PdfException) {
            refused += name // not a PDF, or it needs a password
        }
    }
    first?.let { stage.goToPage(it) }
    return refused
}
// endregion

// region drop-pdf
@Composable
fun Modifier.takesPdfBefore(page: PageRef, viewer: PdfViewer, document: DocumentInfo): Modifier {
    val activity = LocalActivity.current
    val scope = rememberCoroutineScope()
    val target = remember(page, document.id, activity) {
        object : DragAndDropTarget {
            override fun onDrop(event: DragAndDropEvent): Boolean {
                val drop = event.toAndroidDragEvent()
                val uri = drop.clipData?.takeIf { it.itemCount > 0 }?.getItemAt(0)?.uri ?: return false
                val host = activity ?: return false
                // Another app's file can be read only until this is released.
                val access = host.requestDragAndDropPermissions(drop)
                scope.launch {
                    try {
                        val bytes = withContext(Dispatchers.IO) { host.contentResolver.openInputStream(uri)?.use { it.readBytes() } }
                        if (bytes != null) {
                            viewer.pageEdit(document).insert(bytes, PageEditBytesOptions(placement = PageEditPlacementBefore(page)))
                        }
                    } catch (e: IOException) {
                        Log.w("Organizer", "couldn't read the file", e)
                    } catch (e: SecurityException) {
                        Log.w("Organizer", "the other app gave no access", e)
                    } catch (e: PdfException) {
                        Log.w("Organizer", e.detail) // it needs a password, say
                    } finally {
                        access?.release()
                    }
                }
                return true
            }
        }
    }
    return dragAndDropTarget({ "application/pdf" in it.mimeTypes() }, target)
}
// endregion

// region outline-filter
/** Each bookmark whose title holds [word], with the number of the page it goes to, if it goes to one. */
suspend fun findBookmarks(viewer: PdfViewer, document: DocumentInfo, word: String): List<Pair<OutlineItem, Int?>> {
    val outline = viewer.outline(document)
    outline.ensureLoaded()
    return outline.list().filter { it.title.contains(word, ignoreCase = true) }.map { item ->
        val page = when (val place = (item.target as? PageLinkTargetGoto)?.destination) {
            is PageDestinationXyz -> place.page
            is PageDestinationFit -> place.page
            is PageDestinationFitH -> place.page
            is PageDestinationFitV -> place.page
            is PageDestinationFitR -> place.page
            is PageDestinationFitB -> place.page
            is PageDestinationFitBh -> place.page
            is PageDestinationFitBv -> place.page
            null -> null
        }
        item to page?.let { viewer.index(it, document) + 1 }
    }
}
// endregion

// region title-field
@Composable
fun TitleField(metadata: MetadataCapability) {
    val scope = rememberCoroutineScope()
    var title by remember(metadata) { mutableStateOf("") }
    var canUpdate by remember(metadata) { mutableStateOf(false) }
    var error by remember(metadata) { mutableStateOf<String?>(null) }
    LaunchedEffect(metadata) {
        try {
            metadata.ensureLoaded()
            title = metadata.snapshot()?.title.orEmpty()
            canUpdate = metadata.canUpdate()
        } catch (e: PdfException) {
            error = "The title couldn't be read."
        }
    }
    TextField(
        value = title,
        onValueChange = { title = it },
        enabled = canUpdate,
        singleLine = true,
        label = { Text("Title") },
        supportingText = { error?.let { Text(it) } },
        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
        keyboardActions = KeyboardActions(onDone = {
            scope.launch {
                error = try {
                    metadata.update(
                        if (title.isEmpty()) MetadataPatch(clear = listOf(MetadataField.TITLE)) else MetadataPatch(title = title),
                    )
                    null
                } catch (e: PdfException) {
                    "The title wasn't changed."
                }
            }
        }),
    )
}
// endregion
