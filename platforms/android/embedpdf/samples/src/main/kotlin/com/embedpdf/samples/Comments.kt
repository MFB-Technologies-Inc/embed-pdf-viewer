package com.embedpdf.samples

import com.embedpdf.AnnotationColor
import com.embedpdf.AnnotationCommonFields
import com.embedpdf.AnnotationCommentThread
import com.embedpdf.AnnotationEventCreated
import com.embedpdf.AnnotationEventDeleted
import com.embedpdf.AnnotationEventResynced
import com.embedpdf.AnnotationEventThreadChanged
import com.embedpdf.AnnotationEventUpdated
import com.embedpdf.AnnotationNoteIcon
import com.embedpdf.AnnotationRef
import com.embedpdf.AnnotationReply
import com.embedpdf.AnnotationRichText
import com.embedpdf.AnnotationSubtype
import com.embedpdf.AnnotationThreadStatus
import com.embedpdf.DocumentEventPagesChanged
import com.embedpdf.DocumentInfo
import com.embedpdf.NoteAnnotationDraft
import com.embedpdf.NoteAnnotationPatch
import com.embedpdf.Nullable
import com.embedpdf.PageRef
import com.embedpdf.PdfException
import com.embedpdf.PdfViewer
import com.embedpdf.Rect
import com.embedpdf.SaveMode
import com.embedpdf.StageConfig
import com.embedpdf.StageRevealOptions
import com.embedpdf.SyncIdentity
import com.embedpdf.ToolId
import com.embedpdf.ViewerConfigBuilder
import com.embedpdf.annotationInfo
import com.embedpdf.annotations
import com.embedpdf.stage
import com.embedpdf.toolSwitcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Job
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.filter
import kotlinx.coroutines.flow.filterIsInstance
import kotlinx.coroutines.launch
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.jsonObject

// Comments: notes, replies, review states and the list a review panel shows.

/** Puts a sticky note on a page. */
suspend fun addANote(viewer: PdfViewer, document: DocumentInfo, page: PageRef): AnnotationRef {
    // region note
    val note = viewer.annotations(document).create(
        NoteAnnotationDraft(
            rect = Rect(x = 520.0, y = 72.0, width = 20.0, height = 20.0),
            icon = AnnotationNoteIcon.COMMENT,
            color = AnnotationColor("#facc15"),
            contents = Nullable.Value("Is this the 2026 rate?"),
        ),
        page = page,
    )
    // endregion
    return note
}

/** Gives a note a comment with one bold word. */
suspend fun formatAComment(viewer: PdfViewer, document: DocumentInfo, note: AnnotationRef) {
    // region formatted
    val comment = AnnotationRichText(
        paragraphs = listOf(
            AnnotationRichText.Paragraph(
                listOf(
                    AnnotationRichText.Run("Use the "),
                    AnnotationRichText.Run("net", mapOf("weight" to JsonPrimitive(700))),
                    AnnotationRichText.Run(" amount."),
                ),
            ),
        ),
    )
    // contents becomes "Use the net amount."
    viewer.annotations(document).update(note, NoteAnnotationPatch(richText = Nullable.Value(comment)))
    // endregion
}

/** Loads the rows of a comments panel. */
suspend fun loadComments(viewer: PdfViewer, document: DocumentInfo): List<AnnotationCommentThread> {
    // region list
    val annotations = viewer.annotations(document)
    // Without this, a list read right after opening can be incomplete.
    annotations.whenSynced()
    // The contents of a text box is its text on the page, and a measurement's is its value.
    val notComments = annotations.list().filter { info ->
        val intent = (info.line?.intent ?: info.polyline?.intent ?: info.polygon?.intent)?.value
        info.subtype == AnnotationSubtype.FREE_TEXT || intent?.endsWith("-dimension") == true
    }.map { it.annotationRef }.toSet()
    // Every shape and highlight is a thread, with or without a comment. Show the ones that say something.
    val threads = annotations.threads.threads().filter { thread ->
        // What's written on another part of a group counts too.
        val comments = (listOf(thread.root) + thread.groupedParts)
            .any { !it.contents.isNullOrBlank() && it.annotationRef !in notComments }
        comments || thread.replies.isNotEmpty() || thread.status != null
    }
    // endregion
    return threads
}

/** Reloads the panel when this user, or somebody else, changes a comment. */
suspend fun CoroutineScope.followComments(viewer: PdfViewer, document: DocumentInfo, reload: suspend () -> Unit): Job {
    // region follow
    val annotations = viewer.annotations(document).observeEvents().filter { event ->
        // ThreadChanged is only for this viewer's own calls on `threads`.
        event is AnnotationEventThreadChanged || event is AnnotationEventCreated ||
            event is AnnotationEventUpdated || event is AnnotationEventDeleted ||
            event is AnnotationEventResynced
    }
    // Deleting a page takes its comments along, without an annotation event.
    val pages = viewer.observeDocumentEvents().filter { event ->
        event is DocumentEventPagesChanged && event.documentId == document.id
    }
    // Nothing suspends between here and the two collects, so both are subscribed when `launch` returns.
    val job = launch(start = CoroutineStart.UNDISPATCHED) {
        val changed = Channel<Unit>(Channel.CONFLATED)
        launch(start = CoroutineStart.UNDISPATCHED) {
            annotations.collect { changed.trySend(Unit) }
            changed.close() // the document closed
        }
        val pageChanges = launch(start = CoroutineStart.UNDISPATCHED) { pages.collect { changed.trySend(Unit) } }
        try {
            for (change in changed) reload() // one at a time
        } catch (e: PdfException) {
            // The document can close between a change and its reload.
            if (e.code != PdfException.Code.INSTANCE_CLOSED && e.code != PdfException.Code.NOT_FOUND) throw e
        }
        pageChanges.cancel()
    }
    // endregion
    return job
}

/** Scrolls to the annotation a row is about and selects it. */
suspend fun jumpToAComment(viewer: PdfViewer, document: DocumentInfo, thread: AnnotationCommentThread) {
    // region jump
    val annotations = viewer.annotations(document)
    // A thread carries no position, so read its annotation.
    val target = annotations.get(thread.root.annotationRef) ?: return
    viewer.stage(document).reveal(target.page, StageRevealOptions(rect = target.rect))
    annotations.selection.select(listOf(target.annotationRef))
    // endregion
}

/** The thread to show in a sheet for what the user has selected. */
suspend fun threadOfTheSelection(viewer: PdfViewer, document: DocumentInfo): AnnotationCommentThread? {
    // region selected
    val annotations = viewer.annotations(document)
    // A group is selected as a whole and has one thread, so look for one thread, not one annotation.
    val thread = annotations.selection.refs()
        .mapNotNull { annotations.threads.thread(it) }
        .distinctBy { it.root.annotationRef }
        .singleOrNull()
    // endregion
    return thread
}

/** Answers a thread and marks it accepted. */
suspend fun answerAThread(viewer: PdfViewer, document: DocumentInfo, thread: AnnotationCommentThread) {
    // region reply
    val threads = viewer.annotations(document).threads
    val root = thread.root.annotationRef
    val allowed = threads.permissions(root)
    if (allowed.canReply) {
        val reply = threads.reply(root, "Yes, the table in appendix B has it.")
        threads.setText("Yes. Appendix B has the table.", reply)
    }
    if (allowed.canSetStatus) threads.setStatus(AnnotationThreadStatus.ACCEPTED, root)
    // endregion
}

/** Answers a comment with a reply that has a style of its own, and takes one out of its thread. */
suspend fun writeAReply(viewer: PdfViewer, document: DocumentInfo, comment: AnnotationRef, text: AnnotationRichText): AnnotationRef {
    // region own-reply
    val annotations = viewer.annotations(document)
    val answered = annotations.get(comment) ?: error("the comment is gone")
    val reply = annotations.create(
        NoteAnnotationDraft(
            rect = Rect(x = answered.rect.x, y = answered.rect.y, width = 20.0, height = 20.0),
            richText = Nullable.Value(text),
            common = AnnotationCommonFields(reply = Nullable.Value(AnnotationReply(comment))),
        ),
        page = answered.page, // a reply on another page throws invalid-input
    )
    // endregion
    return reply
}

/** Deletes a thread, or says which comment is in the way. */
suspend fun deleteAThread(viewer: PdfViewer, document: DocumentInfo, thread: AnnotationCommentThread) {
    // region delete
    val result = viewer.annotations(document).threads.deleteThread(thread.root.annotationRef)
    // Either everything went, or nothing did and failed names what's in the way.
    result.failed.forEach { println("${it.annotationRef} blocks the delete") }
    // endregion
}

/** Gives a highlight the window other PDF apps show its comment in. */
suspend fun addAPopup(viewer: PdfViewer, document: DocumentInfo, highlight: AnnotationRef, page: PageRef) {
    // region popup
    val annotations = viewer.annotations(document)
    // parent takes the annotation's ref as JSON, which its own fields hold.
    val fields = annotations.get(highlight)?.fieldsJson ?: return
    val parent = Json.parseToJsonElement(fields).jsonObject.getValue("ref")
    annotations.create(
        """{"subtype":"popup","parent":$parent,"rect":{"x":400,"y":80,"width":180,"height":120},"open":false}""",
        page = page,
    )
    // endregion
}

/** A viewer whose comments carry the reviewer's name. */
fun reviewViewer(userId: String, displayName: String): PdfViewer {
    // region review-viewer
    val viewer = PdfViewer(
        ViewerConfigBuilder()
            .stage(StageConfig())
            .interaction()
            .selection()
            .annotation()
            .identity(SyncIdentity(userId = userId, displayName = displayName)),
    )
    // endregion
    return viewer
}

/** Starts a review: notes are blue, and the note tool is on. */
suspend fun startAReview(viewer: PdfViewer, document: DocumentInfo) {
    // region review-start
    val annotations = viewer.annotations(document)
    annotations.tools.updateDefaults(NoteAnnotationPatch(color = AnnotationColor("#2563eb")), ToolId.NOTE)
    viewer.toolSwitcher(document).activateTool(ToolId.NOTE)
    // endregion
}

/**
 * Asks for the comment of each note the user places. [askForComment] shows your text field, and
 * returns null when the user cancels.
 */
fun CoroutineScope.commentNewNotes(
    viewer: PdfViewer,
    document: DocumentInfo,
    displayName: String,
    askForComment: suspend () -> String?,
): Job =
    // region review-notes
    launch(start = CoroutineStart.UNDISPATCHED) {
        val annotations = viewer.annotations(document)
        annotations.observeEvents().filterIsInstance<AnnotationEventCreated>().collect { created ->
            val note = created.event.annotationInfo
            // The event doesn't say who placed it, and with sync it can be somebody else.
            if (note.subtype != AnnotationSubtype.TEXT || note.author != displayName) return@collect
            // Replies and review states are notes too, and a state never has a text.
            if (note.inReplyTo != null || !note.contents.isNullOrEmpty()) return@collect
            val comment = askForComment()
            try {
                if (comment.isNullOrBlank()) {
                    annotations.delete(note.annotationRef)
                } else {
                    annotations.threads.setText(comment, note.annotationRef)
                }
            } catch (e: PdfException) {
                println("the note stays empty: ${e.detail}") // somebody deleted it, or the document closed
            }
        }
    }
    // endregion

/** Finishes a review: returns the file, or null while a thread is still open. */
suspend fun finishAReview(viewer: PdfViewer, document: DocumentInfo): ByteArray? {
    // region review-finish
    val settled = setOf("accepted", "rejected", "cancelled", "completed")
    if (loadComments(viewer, document).any { it.status !in settled }) return null
    val reviewed = viewer.save(document, SaveMode.INCREMENTAL)
    // endregion
    return reviewed
}

/** Each reviewer's latest state on the thread of [comment], by name. */
suspend fun latestVerdicts(viewer: PdfViewer, document: DocumentInfo, comment: AnnotationRef): Map<String, String> {
    // region latest-verdicts
    val annotations = viewer.annotations(document)
    val root = annotations.threads.thread(comment)?.root?.annotationRef
    val latest = mutableMapOf<String, String>()
    // A state can answer the one before it instead of the comment, so ask which thread each is in.
    for (note in annotations.list().sortedBy { it.modifiedAt ?: 0 }) {
        val state = note.note?.takeIf { it.stateModel == "review" }?.state ?: continue
        if (annotations.threads.thread(note.annotationRef)?.root?.annotationRef != root) continue
        latest[note.author ?: "unknown"] = state
    }
    val verdicts = latest.filterValues { it != "none" } // "none" takes a state back
    // endregion
    return verdicts
}

/** Tells the user when somebody answers a thread they started. */
suspend fun noticeAnswers(viewer: PdfViewer, document: DocumentInfo, displayName: String, notify: (String) -> Unit) {
    // region answers
    val annotations = viewer.annotations(document)
    annotations.observeEvents().filterIsInstance<AnnotationEventCreated>().collect { created ->
        val answer = created.event.annotationInfo
        // Review states and marks answer a comment too. Parts of a group name another annotation as well.
        if (answer.inReplyTo == null || answer.note?.stateModel != null) return@collect
        val thread = annotations.threads.thread(answer.annotationRef) ?: return@collect
        if (thread.replies.none { it.annotationRef == answer.annotationRef }) return@collect
        if (thread.root.author == displayName && answer.author != displayName) {
            notify("${answer.author ?: "Someone"} answered: ${answer.contents.orEmpty()}")
        }
    }
    // endregion
}
