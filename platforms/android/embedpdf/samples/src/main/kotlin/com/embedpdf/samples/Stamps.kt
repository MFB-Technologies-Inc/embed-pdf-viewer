package com.embedpdf.samples

import android.content.ContentResolver
import android.content.Context
import android.graphics.Bitmap
import android.net.Uri
import com.embedpdf.AnnotationDuplicateOptions
import com.embedpdf.AnnotationRef
import com.embedpdf.AnnotationStampFit
import com.embedpdf.AnnotationStampPlacement
import com.embedpdf.AnnotationStampSource
import com.embedpdf.DocumentInfo
import com.embedpdf.Nullable
import com.embedpdf.PageRef
import com.embedpdf.PdfViewer
import com.embedpdf.Point
import com.embedpdf.Rect
import com.embedpdf.StampAddAssetInput
import com.embedpdf.StampAnnotationPatch
import com.embedpdf.StampAsset
import com.embedpdf.StampAssetFilter
import com.embedpdf.StampAssetKind
import com.embedpdf.StampCreateLibraryOptions
import com.embedpdf.StampEventArmChanged
import com.embedpdf.StampEventLibraryChanged
import com.embedpdf.StampImportOptions
import com.embedpdf.StampLibraryPatch
import com.embedpdf.StampMarkInk
import com.embedpdf.StampMarkText
import com.embedpdf.annotations
import com.embedpdf.stamps
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

// Stamps: pictures on a page, and the libraries a picker shows.

/** Places a picture the user picked, 150 points wide. */
suspend fun placeAPicture(
    viewer: PdfViewer,
    document: DocumentInfo,
    page: PageRef,
    resolver: ContentResolver,
    uri: Uri,
): AnnotationRef {
    // region picture
    // Reads the file on a background thread. With bytes of your own, use AnnotationStampSource(bytes).
    val picture = AnnotationStampSource(resolver, uri)
    val ref = viewer.annotations(document).drafts.placeStamp(
        picture,
        AnnotationStampPlacement(page = page, center = Point(x = 200.0, y = 300.0)),
        targetWidth = 150.0, // for a PNG or JPEG, the height follows the picture's shape
    )
    // endregion
    return ref
}

/** Gives a stamp a new box, a quarter turn and half its opacity. */
suspend fun adjustAStamp(viewer: PdfViewer, document: DocumentInfo, stamp: AnnotationRef) {
    // region adjust
    viewer.annotations(document).update(
        stamp,
        StampAnnotationPatch(
            box = Rect(x = 60.0, y = 80.0, width = 160.0, height = 100.0),
            fit = Nullable.Value(AnnotationStampFit.CONTAIN),
            rotation = Nullable.Value(90.0),
            opacity = 0.5,
        ),
    )
    // endregion
}

/** Copies a stamp to the same place on another page. */
suspend fun copyAStamp(viewer: PdfViewer, document: DocumentInfo, stamp: AnnotationRef, page: PageRef) {
    // region copy
    val copies = viewer.annotations(document).duplicate(listOf(stamp), AnnotationDuplicateOptions(page = page))
    println("the copy is ${copies.annotations.first().annotationRef}")
    // endregion
}

/** Imports the stamp library your app ships in its assets, once. */
suspend fun importShippedStamps(context: Context, viewer: PdfViewer): String {
    // region import
    val stamps = viewer.stamps()
    // An id of your own finds the library again. A restored one is already here.
    stamps.library("standard")?.let { return it.id }
    val bytes = withContext(Dispatchers.IO) { context.assets.open("stamps-en.pdf").use { it.readBytes() } }
    val library = stamps.importLibrary(bytes, StampImportOptions(id = "standard"))
    // endregion
    return library
}

/** Renames a library, copies one of its stamps and moves the original to another library. */
suspend fun manageStamps(viewer: PdfViewer, library: String, archive: String, asset: String): String {
    // region manage
    val stamps = viewer.stamps()
    stamps.updateLibrary(library, StampLibraryPatch(name = "Review 2027"))
    // Within its library. Without a label it's "Approved copy", say.
    val copy = stamps.duplicateAsset(asset, label = "Approved by legal")
    // To another library. The id you had stops working, so keep the one that comes back.
    val moved = stamps.moveAsset(asset, archive)
    stamps.deleteAsset(copy)
    // endregion
    return moved
}

/** One stamp in a picker. */
class StampChoice(val asset: StampAsset, val preview: Bitmap?)

/** Loads every stamp with a picture for a grid. */
suspend fun loadStampChoices(viewer: PdfViewer): List<StampChoice> {
    // region picker
    val stamps = viewer.stamps()
    // Signature libraries have a kind of their own, so they stay out of this list.
    val choices = stamps.libraries(kinds = listOf("stamps")).flatMap { library ->
        stamps.assets(StampAssetFilter(libraryId = library.id)).map { asset ->
            val preview = stamps.assetPreview(asset.id)
            StampChoice(asset, withContext(Dispatchers.Default) { preview?.toBitmap() })
        }
    }
    // endregion
    return choices
}

/** Arms a stamp, or puts it away when it's already armed. */
suspend fun toggleAStamp(viewer: PdfViewer, document: DocumentInfo, asset: StampAsset) {
    // region arm
    val stamps = viewer.stamps()
    if (stamps.armedAsset(document)?.id == asset.id) {
        stamps.disarm(document)
    } else if (stamps.canPlace(document)) {
        // Every tap on an empty spot places one until you disarm it or the user picks another tool.
        stamps.arm(asset.id, document, targetWidth = 120.0)
    }
    // endregion
}

/** Keeps a picker current. */
fun CoroutineScope.followStamps(
    viewer: PdfViewer,
    document: DocumentInfo,
    reload: suspend () -> Unit,
    showArmed: (StampAsset?) -> Unit,
): Job =
    // region events
    launch(start = CoroutineStart.UNDISPATCHED) {
        viewer.stamps().observeEvents().collect { event ->
            when (event) {
                is StampEventLibraryChanged -> reload()
                is StampEventArmChanged -> if (event.documentId == document.id) showArmed(event.asset)
                else -> Unit
            }
        }
    }
    // endregion

/** Makes a library with a typed stamp and drawn initials. */
suspend fun makeStamps(viewer: PdfViewer, strokes: List<List<Point>>) {
    // region marks
    val stamps = viewer.stamps()
    val library = stamps.createLibrary("Office", StampCreateLibraryOptions(id = "office"))
    stamps.createAsset(
        StampAddAssetInput(
            libraryId = library,
            name = "Received",
            label = "Received",
            mark = StampMarkText(text = "RECEIVED", fontFamily = "helvetica-bold", color = "#b91c1c", fontSize = 36.0),
        ),
    )
    stamps.createAsset(
        StampAddAssetInput(
            libraryId = library,
            label = "My initials",
            kind = StampAssetKind.INITIALS,
            // Points, from the top-left corner of the drawing, y down.
            mark = StampMarkInk(strokes = strokes, color = "#1d2b53", strokeWidth = 2.0),
        ),
    )
    // endregion
}

/** Turns the selected annotations on one page into a stamp. */
suspend fun stampFromTheSelection(viewer: PdfViewer, document: DocumentInfo, page: PageRef, library: String): String? {
    // region from-annotations
    val stamps = viewer.stamps()
    val annotations = viewer.annotations(document)
    val selected = annotations.selection.refs().filter { annotations.get(it)?.page == page }
    if (selected.isEmpty() || !stamps.canCreateFromAnnotations(document)) return null
    val asset = stamps.createAsset(selected, document, page, StampAddAssetInput(libraryId = library, label = "My stamp"))
    // endregion
    return asset
}

/** Places one stamp in the corner of every page. */
suspend fun stampEveryPage(viewer: PdfViewer, document: DocumentInfo, asset: StampAsset) {
    // region every-page
    // Pass a list of page refs in place of null to choose the pages.
    val result = viewer.stamps().place(
        asset.id,
        document,
        pages = null,
        center = Point(x = 90.0, y = 40.0),
        targetWidth = 120.0,
        rotation = -10.0,
    )
    println("stamped ${result.applied.size} pages")
    result.failed.forEach { println("no stamp on ${it.page}: ${it.error.detail}") }
    // endregion
}

/** The drawing of a stamp on the page, as a one-page PDF. */
suspend fun drawingOfAStamp(viewer: PdfViewer, document: DocumentInfo, page: PageRef, stamp: AnnotationRef): ByteArray? {
    // region drawing
    val stamps = viewer.stamps()
    // Without a library, the new asset gets one of its own.
    val copy = stamps.createAsset(listOf(stamp), document, page)
    val library = stamps.asset(copy)?.libraryId
    val pdf = stamps.assetBytes(copy)
    library?.let { stamps.deleteLibrary(it) }
    // endregion
    return pdf
}
