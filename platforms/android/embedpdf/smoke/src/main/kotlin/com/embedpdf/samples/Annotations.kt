package com.embedpdf.samples

import android.content.Context
import com.embedpdf.AnnotationColor
import com.embedpdf.AnnotationEventCreated
import com.embedpdf.AnnotationEventDeleted
import com.embedpdf.AnnotationEventUpdated
import com.embedpdf.AnnotationFilter
import com.embedpdf.AnnotationRef
import com.embedpdf.CreateMeasurementInput
import com.embedpdf.DocumentInfo
import com.embedpdf.FileStampLibraryStore
import com.embedpdf.HighlightAnnotationDraft
import com.embedpdf.HighlightAnnotationPatch
import com.embedpdf.MeasurementKind
import com.embedpdf.MeasurementReadingUnavailable
import com.embedpdf.MeasurementReadingValue
import com.embedpdf.Nullable
import com.embedpdf.PageRef
import com.embedpdf.PdfViewer
import com.embedpdf.Point
import com.embedpdf.Rect
import com.embedpdf.Registration
import com.embedpdf.SaveMode
import com.embedpdf.SearchQuery
import com.embedpdf.SquareAnnotationDraft
import com.embedpdf.StampAssetFilter
import com.embedpdf.ToolId
import com.embedpdf.annotationInfo
import com.embedpdf.annotations
import com.embedpdf.measurement
import com.embedpdf.redaction
import com.embedpdf.search
import com.embedpdf.selection
import com.embedpdf.stamps
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.File

// Annotations: typed drafts and patches, events, stamps, measurements and
// redaction.

/** Highlights the first match of a word and puts a box beside it. */
suspend fun highlightAWord(viewer: PdfViewer, document: DocumentInfo): AnnotationRef? {
    // region create
    val hit = viewer.search(document).findAll(SearchQuery(text = "total")).firstOrNull() ?: return null
    val annotations = viewer.annotations(document)
    // A typed draft for each subtype. Geometry is page space, as search hits and reads give it.
    val highlight = annotations.create(
        HighlightAnnotationDraft(
            quadPoints = hit.segments.map { it.quad },
            color = AnnotationColor("#ffd400"),
            contents = Nullable.Value("Check this total"),
        ),
        page = hit.page,
    )
    val bounds = hit.bounds ?: return highlight
    annotations.create(
        SquareAnnotationDraft(
            box = Rect(bounds.x - 4, bounds.y - 4, bounds.width + 8, bounds.height + 8),
            color = Nullable.Value(AnnotationColor("#d0021b")),
            strokeWidth = 2.0,
        ),
        page = hit.page,
    )
    // endregion
    return highlight
}

/** Highlights whatever text the user selected. */
suspend fun highlightTheSelection(viewer: PdfViewer, document: DocumentInfo, page: PageRef) {
    // region from-selection
    val selection = viewer.selection(document)
    // A page's text geometry loads on demand; without it the selection has nothing to mark.
    selection.ensureLoaded(page)
    selection.selectPage(page)
    // One annotation per page the selection covers, styled by the highlight tool's defaults.
    viewer.annotations(document).drafts.createFromSelection(ToolId.HIGHLIGHT)
    // endregion
}

/** Lists a page's annotations. */
suspend fun listAnnotations(viewer: PdfViewer, document: DocumentInfo, page: PageRef) {
    // region list
    val annotations = viewer.annotations(document)
    // Annotations load on demand: refresh reads every one and waits for it.
    annotations.refresh()
    for (info in annotations.list(AnnotationFilter(pages = listOf(page)))) {
        println("${info.subtype} by ${info.author ?: "unknown"}: ${info.contents.orEmpty()}")
    }
    // endregion
}

/** Changes a highlight's colour and comment, then deletes it. */
suspend fun editAHighlight(viewer: PdfViewer, document: DocumentInfo, ref: AnnotationRef) {
    // region update
    val annotations = viewer.annotations(document)
    // A patch changes the members it sets and keeps the rest. Nullable.Clear removes a value.
    annotations.update(
        ref,
        HighlightAnnotationPatch(color = AnnotationColor("#7fdbff"), contents = Nullable.Value("Checked by Jordan Example")),
    )
    if (annotations.canDelete(ref)) annotations.delete(ref)
    // endregion
}

/** Follows confirmed annotation changes, whoever made them; cancel the job to stop. */
suspend fun CoroutineScope.followAnnotationChanges(viewer: PdfViewer, document: DocumentInfo): Job {
    // region events
    val annotations = viewer.annotations(document)
    // UNDISPATCHED subscribes before launch returns, so the next change is seen.
    val changes = launch(start = CoroutineStart.UNDISPATCHED) {
        annotations.observeEvents().collect { event ->
            when (event) {
                is AnnotationEventCreated -> println("created a ${event.event.annotationInfo.subtype}")
                is AnnotationEventUpdated -> println("updated ${event.event.annotationInfo.annotationRef}")
                is AnnotationEventDeleted -> println("deleted ${event.event.refs.size} on ${event.event.page}")
                else -> Unit
            }
        }
    }
    // endregion
    return changes
}

/** Imports a stamp library and places its first stamp on a page. */
suspend fun placeAStamp(viewer: PdfViewer, document: DocumentInfo, libraryPdf: ByteArray, page: PageRef) {
    // region stamp
    // Stamp libraries belong to the viewer, not to one document.
    val stamps = viewer.stamps()
    // Each page of a plain PDF becomes one stamp.
    val library = stamps.importLibrary(libraryPdf)
    val asset = stamps.assets(StampAssetFilter(libraryId = library)).firstOrNull() ?: return
    // Places the stamp with its middle on the point, in page space, and returns the annotation.
    stamps.place(asset.id, document, page, center = Point(x = 200.0, y = 300.0))
    // endregion
}

/** Keeps the stamp libraries in the app's files between runs. */
suspend fun keepStampLibraries(context: Context, viewer: PdfViewer): Registration {
    // region stamp-store
    val stamps = viewer.stamps()
    val store = withContext(Dispatchers.IO) { FileStampLibraryStore(File(context.filesDir, "stamps")) }
    stamps.restore(store)
    // Writes each changed library from now on, until the registration is unregistered or the viewer is destroyed.
    val saving = stamps.persist(store)
    // endregion
    return saving
}

/** Draws a distance measurement and reads its value. */
suspend fun measureADistance(viewer: PdfViewer, document: DocumentInfo, page: PageRef) {
    // region measurement
    val measurement = viewer.measurement(document)
    // The page's scale loads on demand, and creating a measurement before it loads throws `not-ready`.
    measurement.ensureLoaded(page)
    // Returns the new annotation's ref as the engine's JSON, which readout takes as it is.
    val ref = measurement.createMeasurement(
        CreateMeasurementInput(
            kind = MeasurementKind.DISTANCE,
            page = page,
            points = listOf(Point(x = 72.0, y = 100.0), Point(x = 216.0, y = 100.0)),
        ),
    )
    when (val reading = measurement.readout(ref)) {
        is MeasurementReadingValue -> println(reading.readout.label)
        is MeasurementReadingUnavailable -> println("no reading: ${reading.reason}")
    }
    // endregion
}

/** Redacts every match of a name and saves a file without it. */
suspend fun redactAName(viewer: PdfViewer, document: DocumentInfo): ByteArray {
    // region redaction
    // Marks are redaction annotations: load the annotations first.
    viewer.annotations(document).refresh()
    val redaction = viewer.redaction(document)
    // Marking needs the search plugin. The marks stay pending, for review, until applied.
    val marks = redaction.markMatches(SearchQuery(text = "Jordan Example"))
    println("${marks.size} marks")
    // Applies every redaction mark in the document, these and any it had before. It can't be undone.
    redaction.applyAll()
    // An incremental save keeps the original bytes before the edits, redacted text included.
    // REWRITE writes a file without them. A signed document refuses it.
    val redacted = viewer.save(document, SaveMode.REWRITE)
    // endregion
    return redacted
}
