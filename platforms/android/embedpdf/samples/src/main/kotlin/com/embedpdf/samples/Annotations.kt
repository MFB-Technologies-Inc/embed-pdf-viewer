package com.embedpdf.samples

import android.content.Context
import android.net.Uri
import android.util.Log
import com.embedpdf.AnnotationColor
import com.embedpdf.AnnotationDuplicateOptions
import com.embedpdf.AnnotationEventCreated
import com.embedpdf.AnnotationEventDeleted
import com.embedpdf.AnnotationEventUpdated
import com.embedpdf.AnnotationFilePicker
import com.embedpdf.AnnotationFilePromptRequest
import com.embedpdf.AnnotationFilter
import com.embedpdf.AnnotationLinkTarget
import com.embedpdf.AnnotationPickedFile
import com.embedpdf.AnnotationPosition
import com.embedpdf.AnnotationRef
import com.embedpdf.CreateMeasurementInput
import com.embedpdf.DocumentInfo
import com.embedpdf.FileStampLibraryStore
import com.embedpdf.HostException
import com.embedpdf.FreeTextAnnotationPatch
import com.embedpdf.HighlightAnnotationDraft
import com.embedpdf.HighlightAnnotationPatch
import com.embedpdf.InkAnnotationPatch
import com.embedpdf.InkToolBehavior
import com.embedpdf.MeasurementKind
import com.embedpdf.MeasurementReadingUnavailable
import com.embedpdf.MeasurementReadingValue
import com.embedpdf.Nullable
import com.embedpdf.PageDestinationFit
import com.embedpdf.PageRef
import com.embedpdf.PdfException
import com.embedpdf.PdfViewer
import com.embedpdf.Point
import com.embedpdf.Rect
import com.embedpdf.Registration
import com.embedpdf.SaveMode
import com.embedpdf.SearchQuery
import com.embedpdf.SquareAnnotationDraft
import com.embedpdf.SquareAnnotationPatch
import com.embedpdf.StampAssetFilter
import com.embedpdf.SyncIdentity
import com.embedpdf.ToolId
import com.embedpdf.ViewerConfigBuilder
import com.embedpdf.annotationInfo
import com.embedpdf.annotations
import com.embedpdf.interaction
import com.embedpdf.measurement
import com.embedpdf.redaction
import com.embedpdf.search
import com.embedpdf.selection
import com.embedpdf.stamps
import java.io.File
import kotlin.time.Duration.Companion.seconds
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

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
    // They load by themselves when the document opens. This waits until they're in.
    annotations.whenSynced()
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
        HighlightAnnotationPatch(color = AnnotationColor("#7fdbff"), contents = Nullable.Value("Total checked")),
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

/** Tells the user when somebody else changes one of their annotations. [userId] is the one in the viewer's identity. */
suspend fun noticeOthersChanges(viewer: PdfViewer, document: DocumentInfo, userId: String, notify: (String) -> Unit) {
    // region others-changes
    viewer.annotations(document).observeEvents().collect { event ->
        if (event !is AnnotationEventUpdated) return@collect
        val info = event.event.annotationInfo
        val fields = Json.parseToJsonElement(info.fieldsJson).jsonObject
        val owner = fields["userId"]?.jsonPrimitive?.contentOrNull
        val editor = fields["modifiedBy"]?.jsonPrimitive?.contentOrNull
        if (owner == userId && editor != null && editor != userId) {
            notify("Someone changed your ${info.subtype.value}")
        }
    }
    // endregion
}

/** A viewer whose built-in tools start with the app's own look, in every document. */
fun viewerWithToolDefaults(): PdfViewer {
    // region tool-settings
    val viewer = PdfViewer(
        ViewerConfigBuilder().interaction().selection().annotation(
            """
            {
              "tools": [
                {"id": "square", "defaults": {"interiorColor": "#fff3bf", "strokeWidth": 2}},
                {"id": "highlight", "defaults": {"color": "#7fdbff", "opacity": 0.6}},
                {"id": "free-text", "defaults": {"fontFamily": "times-roman", "fontSize": 16}},
                {"id": "note", "defaults": {"icon": "help"}}
              ]
            }
            """,
        ),
    )
    // endregion
    return viewer
}

/** Changes one member of what an annotation holds now and sends all of it back. */
suspend fun halveOpacity(viewer: PdfViewer, document: DocumentInfo, ref: AnnotationRef) {
    // region change-one
    val annotations = viewer.annotations(document)
    val fields = Json.parseToJsonElement(annotations.get(ref)?.fieldsJson ?: return).jsonObject
    annotations.update(ref, JsonObject(fields + ("opacity" to JsonPrimitive(0.5))).toString())
    // endregion
}

/** Tools with a label and a color for a tool bar, and a link that always goes to the same place. */
fun viewerWithReviewTools(): PdfViewer {
    // region review-tools
    val viewer = PdfViewer(
        ViewerConfigBuilder().interaction().selection().annotation(
            """
            {
              "tools": [
                {"id": "question", "extends": "note",
                 "defaults": {"contents": "Please check: ", "icon": "help", "color": "#ffb300"},
                 "meta": {"label": "Question", "color": "#ffb300"}},
                {"id": "terms", "extends": "link",
                 "defaults": {"target": {"kind": "uri", "uri": "https://example.com/terms"}},
                 "meta": {"label": "Link to the terms"}}
              ]
            }
            """,
        ),
    )
    // endregion
    return viewer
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
suspend fun keepStampLibraries(context: Context, viewer: PdfViewer): Registration? {
    // region stamp-store
    val stamps = viewer.stamps()
    val store = withContext(Dispatchers.IO) { FileStampLibraryStore(File(context.filesDir, "stamps")) }
    // The kept libraries that didn't load, or null when the store can't be read.
    val skipped = try {
        val restored = stamps.restore(store)
        withContext(Dispatchers.IO) { store.list() }.map { it.id } - restored.toSet()
    } catch (e: PdfException) {
        Log.w("Stamps", e.detail) // go on without the kept ones
        null
    } catch (e: HostException) {
        Log.w("Stamps", e.toString()) // what the store itself throws
        null
    }
    // Writes each changed library from now on, until the registration is unregistered or the viewer is destroyed.
    // Never one that didn't load: a new library with the same id would replace the kept file.
    val saving = skipped?.let { stamps.persist(store, except = it) }
    // endregion
    return saving
}

/** Draws a distance measurement and reads its value. */
suspend fun measureADistance(viewer: PdfViewer, document: DocumentInfo, page: PageRef) {
    // region measurement
    val measurement = viewer.measurement(document)
    // Check that the page belongs to this document before measuring it.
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

/** Redacts every match of an account code in the pages' text and saves a rewritten file, or `null` when the user may not. */
suspend fun redactAName(viewer: PdfViewer, document: DocumentInfo): ByteArray? {
    // region redaction
    // Marks are redaction annotations: wait until the annotations are in.
    viewer.annotations(document).whenSynced()
    val redaction = viewer.redaction(document)
    // Marking needs the search plugin. The marks stay pending, for review, until applied.
    val marks = redaction.markMatches(SearchQuery(text = "ACCOUNT-1234"))
    println("${marks.size} marks")
    // Ask first: without the permissions, `applyAll` below would be refused.
    if (!redaction.canApply()) return null
    // Throws now, before anything is redacted, if this save is refused, as it is for a signed document.
    viewer.save(document, SaveMode.REWRITE)
    // Applies every redaction mark in the document, these and any it had before. It can't be undone.
    redaction.applyAll()
    // An incremental save keeps the original bytes before the edits, redacted text included.
    // REWRITE writes a file without them.
    val redacted = viewer.save(document, SaveMode.REWRITE)
    // endregion
    return redacted
}

/** A viewer whose new annotations carry the user's name. */
fun viewerWithAnAuthor(userId: String, displayName: String): PdfViewer {
    // region author
    val viewer = PdfViewer(
        ViewerConfigBuilder()
            .interaction()
            .annotation()
            // displayName is the author. userId alone sets none.
            .identity(SyncIdentity(userId = userId, displayName = displayName)),
    )
    // endregion
    return viewer
}

/** Makes an annotation act as a link to a page, reads the link back, and removes it. */
suspend fun linkAnAnnotation(viewer: PdfViewer, document: DocumentInfo, ref: AnnotationRef, page: PageRef) {
    // region link
    val threads = viewer.annotations(document).threads
    threads.setLink(AnnotationLinkTarget.Goto(PageDestinationFit(page)), ref)
    when (val target = threads.linkTarget(ref)) {
        is AnnotationLinkTarget.Goto -> println("goes to ${target.destination}")
        is AnnotationLinkTarget.Uri -> println("opens ${target.uri}")
        is AnnotationLinkTarget.Named -> println("runs ${target.verb}")
        null -> println("no link")
    }
    threads.clearLink(ref)
    // endregion
}

/** Gives the ink tool a colour and width, and restyles what's selected. */
suspend fun styleTheInkTool(viewer: PdfViewer, document: DocumentInfo) {
    // region tool-defaults
    val annotations = viewer.annotations(document)
    // Merged over the tool's defaults. What the tool draws next starts from them.
    annotations.tools.updateDefaults(
        InkAnnotationPatch(color = Nullable.Value(AnnotationColor("#1f6feb")), strokeWidth = 3.0),
        ToolId.INK,
    )
    val defaults = annotations.tools.defaults(ToolId.INK, InkAnnotationPatch)
    println("${defaults.color}, ${defaults.strokeWidth}")

    // The same kind of patch restyles what's selected now.
    val result = annotations.selection.update(FreeTextAnnotationPatch(fontSize = 14.0))
    for (failure in result.failed) println("${failure.annotationRef}: ${failure.error.message}")
    // endregion
}

/** Reads the controls and values a style panel for the selection shows. */
suspend fun readTheStylePanel(viewer: PdfViewer, document: DocumentInfo) {
    // region style-panel
    val props = viewer.annotations(document).selection.props()
    for (property in props.properties) {
        // A key in `mixed` has different values across the selected annotations.
        val mixed = if (property.key in props.mixed) " (mixed)" else ""
        println("${property.label}: ${property.control}$mixed")
    }
    println(props.valuesJson) // one object, keyed by property.key
    // endregion
}

/** Makes strokes drawn within two seconds one annotation, and straightens them. */
suspend fun joinInkStrokes(viewer: PdfViewer, document: DocumentInfo): Registration {
    // region ink-behavior
    val tools = viewer.annotations(document).tools
    // This puts the tool's registered color and width back, so set your own with updateDefaults afterwards.
    // Unregister the result to undo the behavior, which puts them back again.
    val behavior = tools.setInkBehavior(InkToolBehavior(joinWindow = 2.seconds, straightens = true), ToolId.INK)
    // endregion
    return behavior
}

/** Moves and turns a square, and makes a highlight an underline. */
suspend fun moveAndConvert(viewer: PdfViewer, document: DocumentInfo, square: AnnotationRef, highlight: AnnotationRef) {
    // region move
    val annotations = viewer.annotations(document)
    val box = annotations.get(square)?.square?.box ?: return
    // Half an inch to the right, and a quarter turn clockwise about its own middle.
    annotations.update(
        square,
        SquareAnnotationPatch(
            box = Rect(box.x + 36, box.y, box.width, box.height),
            rotation = Nullable.Value(90.0),
        ),
    )
    // A change of kind is JSON only: the typed patches each belong to one kind.
    annotations.update(highlight, """{"subtype": "underline", "color": "#d0021b"}""")
    // endregion
}

/** Puts an annotation under all others and copies it to another page. */
suspend fun arrangeAndCopy(viewer: PdfViewer, document: DocumentInfo, ref: AnnotationRef, other: PageRef) {
    // region arrange
    val annotations = viewer.annotations(document)
    // Behind everything on its page. End is in front, and Before and After take a neighbour.
    annotations.reorder(listOf(ref), AnnotationPosition.Start)
    if (annotations.canDuplicate(listOf(ref))) {
        val copy = annotations.duplicate(
            listOf(ref),
            AnnotationDuplicateOptions(page = other, select = true),
        )
        println("${copy.annotations.size} copied, left out: ${copy.droppedJson}")
    }
    // endregion
}

/** Selects the annotations in part of a page, groups them, and turns and copies the group. */
suspend fun arrangeTheSelection(viewer: PdfViewer, document: DocumentInfo, page: PageRef, area: Rect) {
    // region select
    val selection = viewer.annotations(document).selection
    // A select that finds nothing keeps the old selection, so clear that first.
    selection.clear()
    // Everything the area touches. select(refs) and selectAll(page) do it by ref and by page.
    selection.select(area, page)
    if (selection.canGroup()) selection.group()
    selection.rotate(90.0)
    // Selects the copies, so what follows changes those.
    if (selection.canDuplicate()) selection.duplicate(offset = Point(24.0, 0.0))
    selection.clear()
    // endregion
}

/** Finishes the polygon the user is tapping out: call it from a Done button. */
suspend fun finishTheShape(viewer: PdfViewer, document: DocumentInfo) {
    // region finish-shape
    val drafts = viewer.annotations(document).drafts
    if (drafts.creationDraft() == null) return // no corner tapped yet
    drafts.finishCreationDraft() // drafts.cancel() drops it instead
    // endregion
}

/** Adds a red pen beside the built-in ink tool and makes it active. */
suspend fun addARedPen(viewer: PdfViewer, document: DocumentInfo): Registration {
    // region custom-tool
    val redPen = ToolId("red-pen")
    val registration = viewer.annotations(document).tools.register(
        """{"id": "red-pen", "extends": "ink", "defaults": {"color": "#d0021b", "strokeWidth": 2}}""",
    )
    viewer.interaction(document).activateTool(redPen)
    // registration.unregister() takes the tool away again.
    // endregion
    return registration
}

/** Applies the ink style kept from the last run, and hands back the one to keep now. */
suspend fun rememberTheInkStyle(viewer: PdfViewer, document: DocumentInfo, kept: String?): String {
    // region remember-defaults
    val tools = viewer.annotations(document).tools
    // Defaults belong to one open document, so do this after each open.
    if (kept != null) tools.updateDefaults(kept, ToolId.INK)
    // Later, when the user closes your style panel: store this text.
    val current = tools.defaults(ToolId.INK)
    // endregion
    return current
}

/** Asks the user for the file a stamp or attachment tool places. */
suspend fun answerTheFilePrompt(
    context: Context,
    viewer: PdfViewer,
    document: DocumentInfo,
    chooseDocument: suspend (mimeTypes: String?) -> Uri?,
) {
    // region file-picker
    viewer.annotations(document).setFilePicker(object : AnnotationFilePicker {
        // chooseDocument shows your document picker. null means the user backed out.
        override suspend fun pick(request: AnnotationFilePromptRequest): AnnotationPickedFile? {
            val uri = withContext(Dispatchers.Main) { chooseDocument(request.accept) } ?: return null
            return AnnotationPickedFile(context.contentResolver, uri)
        }
    })
    // endregion
}

/** Lets people edit only text boxes and notes, and goes back to the pointer after each drawing. */
suspend fun changeTheSettings(viewer: PdfViewer, document: DocumentInfo) {
    // region settings
    viewer.annotations(document).updateSettings(
        """
        {
          "editable": ["free-text", "text"],
          "afterCreate": {"tool": "default"},
          "snap": {"alignment": false}
        }
        """,
    )
    // endregion
}
