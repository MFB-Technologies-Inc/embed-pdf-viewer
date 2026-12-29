package com.embedpdf.samples

import com.embedpdf.AnnotationEvent
import com.embedpdf.AnnotationEventCreated
import com.embedpdf.AnnotationEventDeleted
import com.embedpdf.AnnotationEventResynced
import com.embedpdf.AnnotationEventUpdated
import com.embedpdf.AnnotationFilter
import com.embedpdf.AnnotationInfo
import com.embedpdf.AnnotationRef
import com.embedpdf.AnnotationResyncedPagesPages
import com.embedpdf.AnnotationSubtype
import com.embedpdf.DocumentEventPagesChanged
import com.embedpdf.DocumentInfo
import com.embedpdf.PageRef
import com.embedpdf.PdfException
import com.embedpdf.PdfViewer
import com.embedpdf.annotationInfo
import com.embedpdf.annotations
import java.io.File
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.addJsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray

// Annotations as text: exporting them, storing them and importing them again.

/** Writes a document's annotations to a file. */
suspend fun exportAnnotations(viewer: PdfViewer, document: DocumentInfo, file: File) {
    // region export
    // Everything. Pass refs, pages or both for a part.
    val bundle = viewer.annotations(document).export()
    withContext(Dispatchers.IO) { file.writeText(bundle) }
    // endregion
}

/** Loads the stored annotations into a document that was just opened. */
suspend fun importAnnotations(viewer: PdfViewer, document: DocumentInfo, file: File) {
    // region import
    val bundle = withContext(Dispatchers.IO) { file.readText() }
    val result = viewer.annotations(document).import(
        bundle,
        // Not an edit of the user's, so their first undo doesn't remove it.
        """{"history": false}""",
    )
    println("${result.annotations.size} added")
    for (mapping in result.refMap) println("${mapping.from} is now ${mapping.to}")
    println("left out: ${result.droppedJson}") // [] when everything came along
    // endregion
}

/** Copies one page's annotations into another document, without their authors. */
suspend fun copyPageAnnotations(
    viewer: PdfViewer,
    source: DocumentInfo,
    from: PageRef,
    target: DocumentInfo,
    to: PageRef,
) {
    // region pages
    val bundle = viewer.annotations(source).export(pages = listOf(from))
    fun ref(page: PageRef) = buildJsonObject {
        put("kind", "objectNumber")
        put("objectNumber", page.pageObjectNumber.toLong())
    }
    val options = buildJsonObject {
        put("attribution", "stamp")
        putJsonArray("pages") {
            addJsonObject {
                put("from", ref(from))
                put("to", ref(to))
            }
        }
    }
    viewer.annotations(target).import(bundle, options.toString())
    // endregion
}

/** The name to store an annotation under, or null for one without a name. */
suspend fun storedId(viewer: PdfViewer, document: DocumentInfo, ref: AnnotationRef): String? {
    // region name
    val info = viewer.annotations(document).get(ref) ?: return null
    val name = Json.parseToJsonElement(info.fieldsJson).jsonObject["nm"]?.jsonPrimitive?.contentOrNull
    // endregion
    return name
}

// region mirror-threads
/** Your server: the text of one thread, under the page and the name of its first annotation. */
interface ThreadRows {
    suspend fun put(key: String, bundle: String)
    suspend fun delete(key: String)
}

/** Start it when the rows are imported. Runs until the document closes. [userId] is the one in the viewer's identity. */
suspend fun mirrorThreads(viewer: PdfViewer, document: DocumentInfo, userId: String, rows: ThreadRows) {
    val annotations = viewer.annotations(document)
    val rootOf = mutableMapOf<AnnotationRef, AnnotationRef>() // each annotation, and the first one of its thread
    val keyOf = mutableMapOf<AnnotationRef, String>() // that first one, and its row
    val sent = mutableMapOf<String, String>()

    fun field(info: AnnotationInfo, name: String) =
        Json.parseToJsonElement(info.fieldsJson).jsonObject[name]?.jsonPrimitive?.contentOrNull

    suspend fun root(info: AnnotationInfo): AnnotationRef? {
        if (info.subtype == AnnotationSubtype.POPUP) return null // comes with its comment
        val ref = info.annotationRef
        // A link has no thread. One that's attached to an annotation comes with that one.
        val comment = if (info.subtype == AnnotationSubtype.LINK) info.inReplyTo ?: ref else ref
        val first = annotations.get(annotations.threads.thread(comment)?.root?.annotationRef ?: comment) ?: return null
        val name = field(first, "nm") ?: return null // another app's, without a name
        rootOf[ref] = first.annotationRef
        keyOf[first.annotationRef] = "${first.page.pageObjectNumber}/$name"
        return first.annotationRef
    }

    suspend fun drop(root: AnnotationRef) {
        val key = keyOf.remove(root) ?: return
        sent.remove(key)
        rows.delete(key)
    }

    suspend fun store(root: AnnotationRef) {
        val key = keyOf[root] ?: return
        val bundle = try {
            annotations.export(listOf(root))
        } catch (e: PdfException) {
            if (e.code != PdfException.Code.NOT_FOUND) throw e
            return // deleted by now, and its event is on the way
        }
        if (sent.put(key, bundle) != bundle) rows.put(key, bundle)
    }

    suspend fun changed(info: AnnotationInfo) {
        val before = rootOf[info.annotationRef]
        val now = root(info) ?: return
        // Somebody else's change, which came in through sync. Their app stores it.
        val editor = field(info, "modifiedBy")
        if (editor != null && editor != userId) return
        store(now)
        // It left another thread, or its own row went into this one.
        if (before != null && before != now) if (rootOf[before] == before) store(before) else drop(before)
    }

    suspend fun deleted(refs: List<AnnotationRef>) {
        for (root in refs.mapNotNull { rootOf.remove(it) }.toSet()) {
            if (annotations.get(root) == null) drop(root) else store(root)
        }
    }

    coroutineScope {
        val changes = Channel<AnnotationEvent?>(Channel.UNLIMITED) // null: the pages changed
        launch(start = CoroutineStart.UNDISPATCHED) {
            annotations.observeEvents().collect { changes.send(it) }
            changes.close() // the document closed
        }
        val pages = launch(start = CoroutineStart.UNDISPATCHED) {
            viewer.observeDocumentEvents().collect {
                if (it is DocumentEventPagesChanged && it.documentId == document.id) changes.send(null)
            }
        }
        annotations.whenSynced()
        annotations.list().forEach { root(it) }
        for (event in changes) {
            when (event) {
                // A deleted page takes its annotations along without an event. This sends a Resynced.
                null -> annotations.refresh()
                is AnnotationEventCreated -> changed(event.event.annotationInfo)
                is AnnotationEventUpdated -> changed(event.event.annotationInfo)
                is AnnotationEventDeleted -> deleted(event.event.refs)
                is AnnotationEventResynced -> {
                    val filter = (event.pages as? AnnotationResyncedPagesPages)?.let { AnnotationFilter(pages = it.pages) }
                    annotations.list(filter).mapNotNull { root(it) }.toSet().forEach { store(it) }
                    keyOf.keys.filter { annotations.get(it) == null }.forEach { drop(it) }
                }
                else -> Unit
            }
        }
        pages.cancel()
    }
}
// endregion
