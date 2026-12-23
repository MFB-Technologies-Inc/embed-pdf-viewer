package com.embedpdf.samples

import com.embedpdf.AnnotationRef
import com.embedpdf.DocumentInfo
import com.embedpdf.PageRef
import com.embedpdf.PdfViewer
import com.embedpdf.annotations
import java.io.File
import kotlinx.coroutines.Dispatchers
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

/** Copies one page's annotations into another document, as the current user's own. */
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
