package com.embedpdf.samples

import android.content.ActivityNotFoundException
import android.util.Log
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import com.embedpdf.AnnotationAttachmentFile
import com.embedpdf.AnnotationBorderStyle
import com.embedpdf.AnnotationCalloutLine
import com.embedpdf.AnnotationCaretIntent
import com.embedpdf.AnnotationColor
import com.embedpdf.AnnotationCommonFields
import com.embedpdf.AnnotationFileAttachmentIcon
import com.embedpdf.AnnotationFreeTextIntent
import com.embedpdf.AnnotationInkIntent
import com.embedpdf.AnnotationLineEnding
import com.embedpdf.AnnotationLineEndings
import com.embedpdf.AnnotationLinkTarget
import com.embedpdf.AnnotationRef
import com.embedpdf.AnnotationReply
import com.embedpdf.AnnotationReplyType
import com.embedpdf.AnnotationRichText
import com.embedpdf.AnnotationStrikeoutIntent
import com.embedpdf.AnnotationTextAlignment
import com.embedpdf.AnnotationVerticalAlignment
import com.embedpdf.CaretAnnotationDraft
import com.embedpdf.CaretAnnotationPatch
import com.embedpdf.CircleAnnotationDraft
import com.embedpdf.DocumentInfo
import com.embedpdf.FileAttachmentAnnotationPatch
import com.embedpdf.FreeTextAnnotationDraft
import com.embedpdf.FreeTextAnnotationPatch
import com.embedpdf.HighlightAnnotationPatch
import com.embedpdf.InkAnnotationDraft
import com.embedpdf.LineAnnotationDraft
import com.embedpdf.LinkAnnotationDraft
import com.embedpdf.Nullable
import com.embedpdf.PageDestinationXyz
import com.embedpdf.PageRef
import com.embedpdf.PdfException
import com.embedpdf.PdfViewer
import com.embedpdf.Point
import com.embedpdf.PolygonAnnotationDraft
import com.embedpdf.PolylineAnnotationDraft
import com.embedpdf.Quad
import com.embedpdf.Rect
import com.embedpdf.SquareAnnotationDraft
import com.embedpdf.StrikeoutAnnotationDraft
import com.embedpdf.ToolId
import com.embedpdf.annotations
import com.embedpdf.models.PdfReaderModel
import com.embedpdf.selection
import java.io.IOException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.JsonPrimitive

// Every kind of annotation from code: text markup, shapes, ink, text boxes,
// links and attached files.

/** Highlights the selected text and keeps that text as the highlight's comment. */
suspend fun highlightAndQuote(viewer: PdfViewer, document: DocumentInfo) {
    // region keep-text
    val annotations = viewer.annotations(document)
    // Read it first: createFromSelection clears the selection. Needs doc.text.copy.
    val quoted = viewer.selection(document).readText()
    for (ref in annotations.drafts.createFromSelection(ToolId.HIGHLIGHT)) {
        annotations.update(ref, HighlightAnnotationPatch(contents = Nullable.Value(quoted)))
    }
    // endregion
}

/** Suggests other words for the selected text, as a proofreader does. */
suspend fun suggestAReplacement(viewer: PdfViewer, document: DocumentInfo, newWords: String) {
    // region suggest
    val annotations = viewer.annotations(document)
    // Strikes the text out and puts a caret after it. The ref is the caret's.
    for (ref in annotations.drafts.createFromSelection(ToolId.REPLACE_TEXT)) {
        annotations.update(ref, CaretAnnotationPatch(contents = Nullable.Value(newWords)))
    }
    // endregion
}

/**
 * Suggests an insertion at [at], at the bottom of the line between two letters, and other words for the text
 * [oldText] covers, without a text selection.
 */
suspend fun suggestFromCode(viewer: PdfViewer, document: DocumentInfo, page: PageRef, at: Point, oldText: Quad, newWords: String) {
    // region suggest-from-code
    val annotations = viewer.annotations(document)
    // An insertion: a caret that stands at the bottom of the line, centered between the two letters.
    annotations.create(
        CaretAnnotationDraft(box = Rect(at.x - 4, at.y - 8, 8.0, 8.0), contents = Nullable.Value("not ")),
        page,
    )
    // A replacement: a caret with the new words at the end of the old ones, and the old ones struck out.
    val end = oldText.lowerRight
    val caret = annotations.create(
        CaretAnnotationDraft(
            box = Rect(end.x - 4, end.y - 8, 8.0, 8.0),
            intent = Nullable.Value(AnnotationCaretIntent.REPLACE),
            contents = Nullable.Value(newWords),
        ),
        page,
    )
    annotations.create(
        StrikeoutAnnotationDraft(
            quadPoints = listOf(oldText),
            intent = Nullable.Value(AnnotationStrikeoutIntent.STRIKEOUT_TEXT_EDIT),
            common = AnnotationCommonFields(reply = Nullable.Value(AnnotationReply(caret, AnnotationReplyType.GROUP))),
        ),
        page,
    )
    // endregion
}

/** Draws an ellipse, an arrow, an open path and a cloud. */
suspend fun drawShapes(viewer: PdfViewer, document: DocumentInfo, page: PageRef) {
    // region shapes
    val annotations = viewer.annotations(document)
    val red = AnnotationColor("#d0021b")
    // Filled, with no line around it: Clear removes the color a shape has by default.
    annotations.create(
        CircleAnnotationDraft(
            box = Rect(72.0, 72.0, 120.0, 80.0),
            color = Nullable.Clear,
            interiorColor = Nullable.Value(AnnotationColor("#ffe9a8")),
            opacity = 0.5,
        ),
        page,
    )
    annotations.create(
        LineAnnotationDraft(
            start = Point(220.0, 72.0),
            end = Point(320.0, 140.0),
            color = Nullable.Value(red),
            strokeWidth = 2.0,
            // interiorColor fills a closed ending.
            interiorColor = Nullable.Value(red),
            lineEndings = AnnotationLineEndings(AnnotationLineEnding.NONE, AnnotationLineEnding.CLOSED_ARROW),
        ),
        page,
    )
    // Dashes of 6 points with gaps of 3.
    annotations.create(
        PolylineAnnotationDraft(
            vertices = listOf(Point(72.0, 200.0), Point(140.0, 240.0), Point(220.0, 200.0)),
            borderStyle = AnnotationBorderStyle.DASHED,
            dashArray = Nullable.Value(listOf(6.0, 3.0)),
        ),
        page,
    )
    // A cloudy border, as reviewers draw around a revision.
    annotations.create(
        PolygonAnnotationDraft(
            vertices = listOf(Point(260.0, 200.0), Point(400.0, 200.0), Point(400.0, 290.0), Point(260.0, 290.0)),
            cloudyIntensity = Nullable.Value(2.0),
        ),
        page,
    )
    // endregion
}

/** Draws strokes your app recorded itself, as one annotation. */
suspend fun drawInk(viewer: PdfViewer, document: DocumentInfo, page: PageRef, strokes: List<List<Point>>) {
    // region ink
    viewer.annotations(document).create(
        InkAnnotationDraft(
            inkList = strokes, // one list of page-space points per stroke
            color = Nullable.Value(AnnotationColor("#1f6feb")),
            strokeWidth = 3.0,
        ),
        page,
    )
    // endregion
}

/** Draws strokes as the highlighter tool does. */
suspend fun drawHighlighterStrokes(viewer: PdfViewer, document: DocumentInfo, page: PageRef, strokes: List<List<Point>>) {
    // region ink-highlighter
    viewer.annotations(document).create(
        InkAnnotationDraft(inkList = strokes, intent = Nullable.Value(AnnotationInkIntent.INK_HIGHLIGHT)),
        page,
        tool = ToolId.INK_HIGHLIGHT, // its color, width and blend mode
    )
    // endregion
}

/** Creates a turned rectangle by where it stands on the page. */
suspend fun drawAStandingBox(viewer: PdfViewer, document: DocumentInfo, page: PageRef) {
    // region turned-box
    // Stands 40 wide and 160 high. JSON only: the typed drafts take the `box` before the turn.
    viewer.annotations(document).create(
        """{"subtype": "square", "rect": {"x": 100, "y": 100, "width": 40, "height": 160}, "rotation": 90}""",
        page,
    )
    // endregion
}

/** Puts a text box on a page. */
suspend fun addATextBox(viewer: PdfViewer, document: DocumentInfo, page: PageRef): AnnotationRef {
    // region text-box
    val box = viewer.annotations(document).create(
        FreeTextAnnotationDraft(
            box = Rect(72.0, 72.0, 200.0, 48.0),
            contents = Nullable.Value("Approved for construction"),
            fontFamily = "times-bold",
            fontSize = 14.0,
            fontColor = AnnotationColor("#0b3d2e"), // the text
            color = AnnotationColor("#2e7d32"), // the border
            interiorColor = Nullable.Value(AnnotationColor("#e8f5e9")), // the fill
            textAlign = AnnotationTextAlignment.CENTER,
            verticalAlign = AnnotationVerticalAlignment.MIDDLE,
        ),
        page,
    )
    // endregion
    return box
}

/** Points a text box at a spot on the page, then turns it back into a plain box. */
suspend fun addACallout(viewer: PdfViewer, document: DocumentInfo, page: PageRef) {
    // region callout
    val annotations = viewer.annotations(document)
    val callout = annotations.create(
        FreeTextAnnotationDraft(
            box = Rect(300.0, 80.0, 160.0, 40.0),
            contents = Nullable.Value("Check this dimension"),
            // From the point it's about, over a bend, to the box.
            calloutLine = Nullable.Value(
                AnnotationCalloutLine.Kneed(from = Point(180.0, 200.0), knee = Point(260.0, 100.0), to = Point(300.0, 100.0)),
            ),
            lineEnding = Nullable.Value(AnnotationLineEnding.OPEN_ARROW),
        ),
        page,
    )

    // A plain box again: both members, in one patch.
    annotations.update(
        callout,
        FreeTextAnnotationPatch(
            intent = Nullable.Value(AnnotationFreeTextIntent.FREE_TEXT),
            calloutLine = Nullable.Clear,
        ),
    )
    // endregion
}

/** Writes a box with one word in bold red, and reads its runs. */
suspend fun writeStyledText(viewer: PdfViewer, document: DocumentInfo, ref: AnnotationRef) {
    // region rich-text
    val annotations = viewer.annotations(document)
    annotations.update(
        ref,
        FreeTextAnnotationPatch(
            richText = AnnotationRichText(
                paragraphs = listOf(
                    AnnotationRichText.Paragraph(
                        listOf(
                            AnnotationRichText.Run("Do "),
                            AnnotationRichText.Run(
                                "not",
                                mapOf("weight" to JsonPrimitive(700), "color" to JsonPrimitive("#d0021b")),
                            ),
                            AnnotationRichText.Run(" scale this drawing"),
                        ),
                    ),
                ),
            ),
        ),
    )

    for (paragraph in annotations.get(ref)?.freeText?.richText?.paragraphs.orEmpty()) {
        for (run in paragraph.runs) println("${run.text}: ${run.style.orEmpty()}")
    }
    // endregion
}

/** Puts a link to a page and a link to a web address on a page. */
suspend fun addLinks(viewer: PdfViewer, document: DocumentInfo, page: PageRef, chapter: PageRef) {
    // region links
    val annotations = viewer.annotations(document)
    annotations.create(
        LinkAnnotationDraft(
            rect = Rect(72.0, 100.0, 180.0, 16.0),
            // The top left corner of the view, at twice the size.
            target = AnnotationLinkTarget.Goto(PageDestinationXyz(chapter, x = 0.0, y = 240.0, zoom = 2.0)),
        ),
        page,
    )
    annotations.create(
        LinkAnnotationDraft(
            rect = Rect(72.0, 124.0, 180.0, 16.0),
            target = AnnotationLinkTarget.Uri("https://example.com/terms"),
        ),
        page,
    )
    // endregion
}

/** Pins a file to a page, changes its icon and reads the file back. */
suspend fun pinAFile(viewer: PdfViewer, document: DocumentInfo, page: PageRef, csv: ByteArray): ByteArray {
    // region attach
    val annotations = viewer.annotations(document)
    val ref = annotations.drafts.createAttachment(
        AnnotationAttachmentFile(
            bytes = csv,
            name = "loads.csv",
            mimeType = "text/csv",
            description = "Load table for this floor",
        ),
        point = Point(500.0, 60.0),
        page = page,
    )
    annotations.update(
        ref,
        FileAttachmentAnnotationPatch(icon = AnnotationFileAttachmentIcon.GRAPH, color = AnnotationColor("#1f6feb")),
    )

    val file = annotations.get(ref)?.fileAttachment?.file
    println("${file?.name}, ${file?.sizeBytes} bytes")
    val bytes = annotations.drafts.readAttachment(ref)
    // endregion
    return bytes
}

/** A button that saves an attached file where the user says. */
// region save-attached
@Composable
fun SaveAttachedFile(session: PdfReaderModel.Session, ref: AnnotationRef) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val save = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/octet-stream")) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult // the user backed out
        scope.launch {
            try {
                val bytes = session.viewer.annotations(session.document).drafts.readAttachment(ref)
                withContext(Dispatchers.IO) {
                    val out = context.contentResolver.openOutputStream(uri, "wt") ?: throw IOException("can't write $uri")
                    out.use { it.write(bytes) }
                }
            } catch (e: PdfException) {
                Log.w("Reader", e.detail) // no doc.download, say. The new file stays empty.
            } catch (e: IOException) {
                Log.w("Reader", "not saved", e)
            }
        }
    }
    BasicText(
        "Save file",
        Modifier
            .clickable {
                scope.launch {
                    try {
                        val file = session.viewer.annotations(session.document).get(ref)?.fileAttachment?.file ?: return@launch
                        // The name comes from the PDF and can hold a path: keep the last part.
                        save.launch(file.name.substringAfterLast('/').substringAfterLast('\\').ifBlank { "attachment" })
                    } catch (e: PdfException) {
                        Log.w("Reader", e.detail)
                    } catch (e: ActivityNotFoundException) {
                        Log.w("Reader", "no app for choosing a file", e) // some managed devices
                    }
                }
            }
            .padding(12.dp),
    )
}
// endregion

/** Creates a square with a name of your own that can't be moved or edited by hand. */
suspend fun addALockedFrame(viewer: PdfViewer, document: DocumentInfo, page: PageRef, frameId: String) {
    // region common
    viewer.annotations(document).create(
        SquareAnnotationDraft(
            box = Rect(36.0, 36.0, 540.0, 720.0),
            contents = Nullable.Value("Drawing frame"),
            common = AnnotationCommonFields(
                nm = Nullable.Value(frameId),
                subject = Nullable.Value("Frame"),
                locked = true,
                print = false,
            ),
        ),
        page,
    )
    // endregion
}
