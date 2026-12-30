package com.embedpdf.samples

import android.graphics.RectF
import android.util.Log
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material3.IconButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import com.embedpdf.AnnotationRef
import com.embedpdf.AttachmentEventChanged
import com.embedpdf.DocumentEventActiveChanged
import com.embedpdf.DocumentEventClosed
import com.embedpdf.DocumentEventIdChanged
import com.embedpdf.DocumentEventLocked
import com.embedpdf.DocumentEventOpenFailed
import com.embedpdf.DocumentEventOpened
import com.embedpdf.DocumentEventPagesChanged
import com.embedpdf.DocumentInfo
import com.embedpdf.DocumentPermission
import com.embedpdf.LinkActivationUri
import com.embedpdf.PageEditPlacementStart
import com.embedpdf.PageRef
import com.embedpdf.PdfException
import com.embedpdf.PdfViewer
import com.embedpdf.Point
import com.embedpdf.Rect
import com.embedpdf.RenderConfig
import com.embedpdf.SearchConfig
import com.embedpdf.SearchHighlightPatch
import com.embedpdf.SearchHit
import com.embedpdf.SearchQuery
import com.embedpdf.SearchSettingsPatch
import com.embedpdf.StageCapability
import com.embedpdf.StageConfig
import com.embedpdf.StageFlow
import com.embedpdf.StageSettingsPatch
import com.embedpdf.ViewerConfigBuilder
import com.embedpdf.ZoomMode
import com.embedpdf.ZoomSpecMode
import com.embedpdf.annotations
import com.embedpdf.attachments
import com.embedpdf.compose.OutlinePanel
import com.embedpdf.compose.SearchBar
import com.embedpdf.compose.SearchHighlightOverlay
import com.embedpdf.compose.StageReader
import com.embedpdf.geometry
import com.embedpdf.models.OutlineModel
import com.embedpdf.models.PdfReaderModel
import com.embedpdf.outline
import com.embedpdf.pageEdit
import com.embedpdf.search
import com.embedpdf.toRectF
import kotlin.math.roundToInt
import kotlin.time.Duration.Companion.seconds
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.catch
import kotlinx.coroutines.flow.channelFlow
import kotlinx.coroutines.flow.conflate
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeoutOrNull
import org.json.JSONObject

// Concepts: coordinates, identity, permissions, events, errors and
// cancelling.

/** Where a search hit sits on a page drawn [pageWidthPixels] wide, rotation included. */
suspend fun hitOnScreen(viewer: PdfViewer, document: DocumentInfo, hit: SearchHit, pageWidthPixels: Float): RectF? {
    // region coordinates
    // Engine geometry is in PDF points on the unrotated page, origin top left, y down.
    val bounds = hit.bounds ?: return null
    val page = viewer.page(hit.page, document) ?: return null
    // PageGeometry turns it the way the page is shown.
    val geometry = page.geometry
    val shown = geometry.toDisplay(bounds)
    // Points to pixels: the page as shown, scaled to the width you draw it at.
    val scale = pageWidthPixels / geometry.displaySize.width
    return Rect(shown.x * scale, shown.y * scale, shown.width * scale, shown.height * scale).toRectF()
    // endregion
}

/** A page keeps its identity when it moves; its index doesn't. */
suspend fun pageIdentity(viewer: PdfViewer, document: DocumentInfo) {
    val pages = viewer.pages(document)
    if (pages.size < 3) return
    // region identity
    // A PageRef names the page itself. An index is only where the page is now.
    val third = pages[2].page
    viewer.pageEdit(document).movePages(listOf(third), PageEditPlacementStart)
    println(viewer.index(third, document)) // 0: the same page, now first
    // endregion
}

/** A viewer that may only render and search, and a check of what a document allows. */
suspend fun limitedScope(bytes: ByteArray) {
    // region scope
    // The scope is fixed when the viewer is made, and every document opens with it. Without one, each
    // PDF's permission flags decide, plus what no flag governs; `["*"]` is everything.
    val viewer = PdfViewer(
        ViewerConfigBuilder()
            .scope(listOf(DocumentPermission.OPEN, DocumentPermission.RENDER, DocumentPermission.TEXT_SEARCH).map { it.value })
            .render(RenderConfig())
            .search(SearchConfig()),
    )
    // endregion
    viewer.use {
        it.start()
        val document = it.open(bytes)
        checkPermissions(it, document)
        it.destroy()
    }
}

/** Asks what a document allows before offering the action. */
suspend fun checkPermissions(viewer: PdfViewer, document: DocumentInfo) {
    // region permissions
    // Whether this session may do it on this document. Use it to choose which controls to show;
    // calls outside the scope are refused anyway, but for the exceptions in permissions.md.
    val canPrint = viewer.allows(DocumentPermission.PRINT, document)
    val canCopy = viewer.allows(DocumentPermission.TEXT_COPY, document)
    // endregion
    println("print: $canPrint, copy: $canCopy")
}

/** Follows the viewer's document events from before an open; cancel the job to stop. */
suspend fun CoroutineScope.followDocumentEvents(viewer: PdfViewer, bytes: ByteArray): Job {
    // region document-events
    // A collection sees only what happens after it starts, so start it before the call.
    // UNDISPATCHED makes the subscription before launch returns.
    val events = launch(start = CoroutineStart.UNDISPATCHED) {
        viewer.observeDocumentEvents().collect { event ->
            when (event) {
                is DocumentEventOpened -> println("opened ${event.document.name}")
                is DocumentEventIdChanged -> println("${event.previousDocumentId} is now ${event.documentId}")
                is DocumentEventLocked -> println("${event.documentId} needs a password")
                is DocumentEventOpenFailed -> println("${event.documentId} failed: ${event.error.message}")
                is DocumentEventClosed -> println("closed ${event.documentId}")
                is DocumentEventActiveChanged -> println("active: ${event.documentId}")
                is DocumentEventPagesChanged -> println("pages changed in ${event.documentId}")
            }
        }
    }
    viewer.open(bytes, name = "report.pdf")
    // The flow completes when the viewer is destroyed; cancel `events` to stop listening sooner.
    // endregion
    return events
}

/** Follows errors the viewer reports from listeners and callbacks. */
suspend fun followReportedErrors(viewer: PdfViewer) {
    // region reported-errors
    // Reports listener failures and exceptions thrown by a fetcher. A throwing fetcher also fails the open.
    // The flow completes when the viewer is destroyed.
    viewer.observeReportedErrors().collect { error ->
        println("reported ${error.code}: ${error.detail}")
    }
    // endregion
}

/** Matches on an error's code. */
suspend fun findWithErrors(viewer: PdfViewer, document: DocumentInfo): List<SearchHit> {
    // region errors
    return try {
        viewer.search(document).findAll(SearchQuery(text = "total"))
    } catch (e: PdfException) {
        when (e.code) {
            // The viewer was built without the search plugin.
            PdfException.Code.UNSUPPORTED -> emptyList()
            // The document is still loading, is locked, or failed to open.
            PdfException.Code.NOT_READY -> emptyList()
            // The scope or the document's permissions refuse searching.
            PdfException.Code.PERMISSION_DENIED -> emptyList()
            else -> throw e
        }
    }
    // endregion
}

/** Gives a search two seconds and keeps what it found. */
suspend fun searchWithATimeout(viewer: PdfViewer, document: DocumentInfo) {
    // region cancellation
    val search = viewer.search(document)
    // Cancelling the calling coroutine cancels the call; here the timeout cancels it.
    val result = withTimeoutOrNull(2.seconds) { search.search(SearchQuery(text = "total")) }
    if (result == null) {
        // The scan stopped, and the hits it found so far stay in the session.
        println("${search.hitCount()} hits before the timeout")
    }
    // endregion
}

/** Keeps a view of the outline current. Cancel the job to stop. */
suspend fun CoroutineScope.followTheOutline(viewer: PdfViewer, document: DocumentInfo): Job {
    // region state-revisions
    val outline = viewer.outline(document)
    outline.ensureLoaded() // nothing reads the bookmarks until you ask
    suspend fun show() = println("${outline.rows().size} bookmarks showing")
    // Subscribe first, so a change made during the first read still arrives.
    val updates = launch(start = CoroutineStart.UNDISPATCHED) {
        try {
            viewer.observeStateRevisions().collect { show() }
        } catch (e: PdfException) {
            // The document closed, which ends the updates.
            if (e.code != PdfException.Code.INSTANCE_CLOSED) throw e
        }
    }
    show()
    // endregion
    return updates
}

/** Page space to the file's own coordinates, for a tool that reads the PDF itself. */
fun toFileCoordinates(point: Point, cropLeft: Double, cropTop: Double): Point {
    // region file-coordinates
    // cropLeft and cropTop are the crop box's left and top edges, read from the file.
    val x = cropLeft + point.x
    val y = cropTop - point.y // the file counts up, page space counts down
    // endregion
    return Point(x, y)
}

/** Reports each attachment change, and whether an undo or a redo made it. */
suspend fun followAttachmentChanges(viewer: PdfViewer, document: DocumentInfo) {
    // region origin
    viewer.attachments(document).observeEvents().collect { event ->
        if (event is AttachmentEventChanged) {
            val how = if (event.origin.undoOf == null) "by an edit" else "by an undo or a redo"
            println("${event.kind} $how: ${event.files.size} files")
        }
    }
    // endregion
}

/** Changes a plugin's settings while the app runs, and puts them back. */
suspend fun changeSearchColor(viewer: PdfViewer, document: DocumentInfo) {
    // region settings
    val search = viewer.search(document)
    val before = search.settings()
    // Name only what changes. What you leave out stays as it is.
    search.updateSettings(SearchSettingsPatch(highlight = SearchHighlightPatch(color = "#a7f3d0")))
    println("${before.highlight.color} is now ${search.settings().highlight.color}")
    search.resetSettings() // back to what the config gave
    // endregion
}

/** Stores which annotation a record in your app is about, and finds it again. */
suspend fun findStoredAnnotation(viewer: PdfViewer, document: DocumentInfo, pageNumber: UInt, name: String): AnnotationRef? {
    // region find-by-name
    val annotations = viewer.annotations(document)
    annotations.whenSynced() // the list loads with the document
    // pageNumber is a stored PageRef.pageObjectNumber. The name has no typed member, so read it as JSON.
    return annotations.list().firstOrNull {
        it.page == PageRef(pageNumber) && JSONObject(it.fieldsJson).optString("nm") == name
    }?.annotationRef
    // endregion
}

// region follow
/** What [read] gives now, and again each time it changes. Ends when the document closes. */
fun <T> PdfViewer.follow(read: suspend () -> T): Flow<T> = channelFlow {
    // Subscribed before the first read, so no change falls in between.
    launch(start = CoroutineStart.UNDISPATCHED) { observeStateRevisions().collect { send(Unit) } }
    send(Unit)
}
    .conflate()
    .map { read() }
    .distinctUntilChanged()
    .catch { e -> if (e !is PdfException || e.code != PdfException.Code.INSTANCE_CLOSED) throw e }
// endregion

/** A reader model for reading only: search and bookmarks, one page or spread at a time. */
fun quietModel(): PdfReaderModel =
    // region quiet-model
    PdfReaderModel(
        features = setOf(PdfReaderModel.Feature.SEARCH),
        configure = {
            it.outline().stage(
                StageConfig(settings = StageSettingsPatch(flow = StageFlow.PAGED, zoom = ZoomSpecMode(ZoomMode.FIT_PAGE))),
            )
        },
    )
    // endregion

// region quiet-screen
@Composable
fun QuietScreen(session: PdfReaderModel.Session) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val stage = session.reader.stage
    val search = session.search
    val index by session.reader.pageIndex.collectAsState()
    val camera by session.reader.camera.collectAsState()
    var showsContents by remember { mutableStateOf(false) }
    var showsSearch by remember { mutableStateOf(false) }
    val outline by produceState<OutlineModel?>(null, session) {
        value = try {
            OutlineModel(session.viewer, session.viewer.outline(session.document))
        } catch (e: PdfException) {
            Log.w("Reader", e.detail) // the document closed, say
            null
        }
    }
    fun move(action: suspend StageCapability.() -> Unit) {
        scope.launch {
            try {
                stage.action()
            } catch (e: PdfException) {
                Log.w("Reader", e.detail)
            }
        }
    }

    Column(Modifier.fillMaxSize()) {
        if (showsSearch && search != null) SearchBar(search, onActiveHit = { scope.launch { search.revealActiveHit() } })
        Box(Modifier.weight(1f)) {
            StageReader(session.reader, Modifier.fillMaxSize()) { visiblePage ->
                val info = session.pageInfo(visiblePage) ?: return@StageReader
                if (search != null) SearchHighlightOverlay(search, visiblePage, info, Modifier.fillMaxSize())
            }
            outline?.takeIf { showsContents }?.let { bookmarks ->
                Surface(Modifier.fillMaxSize()) {
                    OutlinePanel(bookmarks) { activation ->
                        showsContents = false // the stage has moved to the bookmark's page
                        if (activation is LinkActivationUri) openLink(context, activation.uri)
                    }
                }
            }
        }
        Row(Modifier.horizontalScroll(rememberScrollState()), verticalAlignment = Alignment.CenterVertically) {
            TextButton(onClick = { showsContents = !showsContents }) { Text("Contents") }
            TextButton(onClick = { showsSearch = !showsSearch }) { Text("Search") }
            IconButton(onClick = { move { previousPage() } }) { Text("<") }
            Text("${index + 1} of ${session.pages.size}")
            IconButton(onClick = { move { nextPage() } }) { Text(">") }
            IconButton(onClick = { move { zoomOut() } }) { Text("-") }
            Text("${((camera?.zoom ?: 1.0) * 100).roundToInt()}%")
            IconButton(onClick = { move { zoomIn() } }) { Text("+") }
        }
    }
}
// endregion
