package com.embedpdf.samples

import com.embedpdf.AnnotationColor
import com.embedpdf.AnnotationRef
import com.embedpdf.AnnotationTextAlignment
import com.embedpdf.DocumentInfo
import com.embedpdf.Nullable
import com.embedpdf.PageRef
import com.embedpdf.PdfException
import com.embedpdf.PdfViewer
import com.embedpdf.Rect
import com.embedpdf.RedactionAnnotationDraft
import com.embedpdf.RedactionAnnotationPatch
import com.embedpdf.RedactionConfig
import com.embedpdf.RedactionEventApplied
import com.embedpdf.RedactionEventPendingChanged
import com.embedpdf.RedactionLabelPatch
import com.embedpdf.RedactionMark
import com.embedpdf.RedactionOverlayText
import com.embedpdf.RedactionPageStatus
import com.embedpdf.SaveMode
import com.embedpdf.SearchQuery
import com.embedpdf.StageRevealOptions
import com.embedpdf.ToolId
import com.embedpdf.annotations
import com.embedpdf.redaction
import com.embedpdf.search
import com.embedpdf.selection
import com.embedpdf.stage
import com.embedpdf.toolSwitcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch

// Redaction: marking, reviewing, applying and saving without the original.

/** Turns on the tool that marks text or areas by hand. */
suspend fun markByHand(viewer: PdfViewer, document: DocumentInfo) {
    // region tool
    if (viewer.redaction(document).canMark()) {
        viewer.toolSwitcher(document).activateTool(ToolId.REDACT)
    }
    // endregion
}

/** Marks an area, a page, the selection and every email address. */
suspend fun markFromCode(viewer: PdfViewer, document: DocumentInfo, letterhead: PageRef, appendix: PageRef) {
    // region mark
    val redaction = viewer.redaction(document)
    // Page space: points from the page's top-left corner, y down.
    redaction.markArea(Rect(x = 40.0, y = 30.0, width = 240.0, height = 60.0), letterhead)
    redaction.markPage(appendix)
    // Pages whose text isn't loaded are skipped, so load it first, also for pages nobody has looked at.
    for (page in viewer.pages(document)) viewer.selection(document).ensureLoaded(page.page)
    // One mark for each page the selection is on. Over many pages the returned list is short: read `pending()`.
    redaction.markSelection()
    // One mark for each match. This search replaces the one the user has open.
    redaction.markMatches(SearchQuery(text = """[\w.+-]+@[\w-]+\.[\w.]+""", regex = true))
    // endregion
}

/** Marks only the first two matches, with a look of their own, and restyles a mark that exists. */
suspend fun markYourOwn(viewer: PdfViewer, document: DocumentInfo, mark: RedactionMark) {
    // region own-marks
    val annotations = viewer.annotations(document)
    for (hit in viewer.search(document).findAll(SearchQuery(text = "Dana Smith")).take(2)) {
        val draft = RedactionAnnotationDraft(
            quadPoints = hit.segments.map { it.quad },
            interiorColor = Nullable.Value(AnnotationColor("#111827")),
            overlayText = Nullable.Value("NAME"),
            fontColor = AnnotationColor("#ffffff"),
            textAlign = AnnotationTextAlignment.CENTER,
        )
        annotations.create(draft, hit.page)
    }
    // One mark that exists. Nullable.Clear leaves the area blank, with the page showing through.
    annotations.update(
        mark.annotationRef,
        RedactionAnnotationPatch(interiorColor = Nullable.Clear, overlayText = Nullable.Clear),
    )
    // endregion
}

/** Loads the marks a review list shows. */
suspend fun loadPendingMarks(viewer: PdfViewer, document: DocumentInfo): List<RedactionMark> {
    // region review
    // Marks are annotations, so read those first. This also finds marks the file came with.
    viewer.annotations(document).refresh()
    val marks = viewer.redaction(document).pending()
    // endregion
    return marks
}

/** Scrolls to a mark from its row in the review list. */
suspend fun goToMark(viewer: PdfViewer, document: DocumentInfo, mark: RedactionMark) {
    // region reveal
    viewer.stage(document).reveal(mark.page, StageRevealOptions(rect = mark.bounds))
    // endregion
}

/** Takes one mark off the list again. */
suspend fun removeAMark(viewer: PdfViewer, document: DocumentInfo, mark: RedactionMark) {
    // region unmark
    val redaction = viewer.redaction(document)
    if (redaction.canUnmark(mark.annotationRef)) {
        val result = redaction.unmark(listOf(mark.annotationRef))
        result.failed.forEach { println("still marked: ${it.message}") }
    }
    // endregion
}

/** Gives new marks a dark blue fill and white label text, and one mark a label. */
suspend fun labelTheMarks(viewer: PdfViewer, document: DocumentInfo, area: Rect, page: PageRef) {
    // region label
    val redaction = viewer.redaction(document)
    // For marks made from now on, in every document this viewer has open.
    redaction.updateSettings(
        RedactionConfig(
            fill = "#111827",
            overlayText = RedactionOverlayText(color = "#ffffff", fontFamily = "helvetica-bold", fontSize = 0.0),
        ),
    )
    val mark = redaction.markArea(area, page)
    redaction.updateLabel(mark.annotationRef, RedactionLabelPatch(overlayText = "REDACTED"))
    // endregion
}

/** Applies the marks the user confirmed and writes a file without the removed content. */
suspend fun applyAndExport(
    viewer: PdfViewer,
    document: DocumentInfo,
    confirmed: List<AnnotationRef>,
    confirm: suspend (marks: Int, otherAnnotations: Int) -> Boolean,
): ByteArray? {
    // region apply
    val redaction = viewer.redaction(document)
    // Ask first, before the user confirms something that would be refused.
    if (!redaction.canApply()) return null
    // apply() skips a mark that's no longer pending, so stop if one went away since the review.
    if (!redaction.pending().map { it.annotationRef }.containsAll(confirmed)) return null
    // The highlights, notes and other annotations that would go too. Form fields and popups aren't counted.
    val alsoRemoved = redaction.estimateCollateral(confirmed).count.toInt()
    if (!confirm(confirmed.size, alsoRemoved)) return null

    try {
        // Find out now if this save is refused, as it is for a signed document or without doc.download.
        viewer.save(document, SaveMode.REWRITE)
        // There's no undo after this. applyPages(pages) and applyAll() take more than these marks.
        val result = redaction.apply(confirmed)
        val changed = result.results.count { it.status == RedactionPageStatus.APPLIED }
        println("redacted $changed pages, removed ${result.removedAnnotationCount} annotations")
    } catch (e: PdfException) {
        // Every page is as it was, and the marks are still pending.
        println("nothing was redacted: ${e.message}")
        return null
    }
    // Any other save keeps the removed content in the file.
    return viewer.save(document, SaveMode.REWRITE)
    // endregion
}

/** Keeps a review list current while marks come and go. */
suspend fun CoroutineScope.followRedaction(
    viewer: PdfViewer,
    document: DocumentInfo,
    show: (List<RedactionMark>) -> Unit,
): Job {
    // region events
    val redaction = viewer.redaction(document)
    // UNDISPATCHED subscribes before launch returns, so the read below it misses nothing.
    val job = launch(start = CoroutineStart.UNDISPATCHED) {
        redaction.observeEvents().collect { event ->
            when (event) {
                is RedactionEventPendingChanged -> {}
                // An apply sends no PendingChanged for the marks it used up.
                is RedactionEventApplied -> viewer.annotations(document).refresh()
            }
            show(redaction.pending())
        }
    }
    show(redaction.pending())
    // endregion
    return job
}
