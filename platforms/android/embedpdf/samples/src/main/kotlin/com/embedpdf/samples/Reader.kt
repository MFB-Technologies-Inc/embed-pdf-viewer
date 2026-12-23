package com.embedpdf.samples

import android.content.Intent
import android.net.Uri
import android.util.Log
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.absoluteOffset
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.AbsoluteAlignment
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import com.embedpdf.AnnotationEventResynced
import com.embedpdf.AnnotationEventSelectionChanged
import com.embedpdf.AnnotationEventUpdated
import com.embedpdf.AnnotationInfo
import com.embedpdf.FeedbackConfig
import com.embedpdf.FeedbackImpactWeight
import com.embedpdf.FeedbackNotifyKind
import com.embedpdf.LinkActivationUri
import com.embedpdf.PdfException
import com.embedpdf.PlatformFeedback
import com.embedpdf.StageGoToOptions
import com.embedpdf.StageScrollBehavior
import com.embedpdf.StageViewpoint
import com.embedpdf.ToolId
import com.embedpdf.ViewAnchor
import com.embedpdf.ZoomMode
import com.embedpdf.ZoomSpecLevel
import com.embedpdf.ZoomSpecMode
import com.embedpdf.annotations
import com.embedpdf.compose.PdfReader
import com.embedpdf.compose.SearchBar
import com.embedpdf.compose.SearchHighlightOverlay
import com.embedpdf.compose.StageReader
import com.embedpdf.compose.ThumbnailStrip
import com.embedpdf.compose.rememberHapticFeedback
import com.embedpdf.models.PdfReaderModel
import com.embedpdf.models.ThumbnailModel
import com.embedpdf.models.localRect
import com.embedpdf.pageNavigator
import com.embedpdf.render
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.launch

// The ready-made reader and its components.

/** A reader model with forms on, which the defaults leave off. */
fun formsReaderModel(): PdfReaderModel {
    // region features
    // Each feature installs the plugins it needs. FORMS also installs signatures.
    val reader = PdfReaderModel(
        features = setOf(
            PdfReaderModel.Feature.SEARCH,
            PdfReaderModel.Feature.SELECTION,
            PdfReaderModel.Feature.TOOLS,
            PdfReaderModel.Feature.LINKS,
            PdfReaderModel.Feature.FORMS,
        ),
        configure = { it.history() },
    )
    // endregion
    return reader
}

/** The ready-made reader with annotation tools, links and a label over each page. */
@Composable
fun AnnotatingReader(model: PdfReaderModel) {
    // region reader
    val context = LocalContext.current
    PdfReader(
        model,
        Modifier.fillMaxSize(),
        tools = listOf(ToolId.POINTER, ToolId.HIGHLIGHT, ToolId.NOTE, ToolId.INK),
        // The reader never opens a web link itself.
        onLinkActivation = { activation ->
            if (activation is LinkActivationUri) {
                context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(activation.uri)))
            }
        },
        onError = { error -> Log.w("Reader", error.detail) },
        // Laid over each visible page, in the page's frame.
        pageOverlay = { visiblePage, _ ->
            Box(Modifier.fillMaxSize().padding(8.dp), contentAlignment = Alignment.TopEnd) {
                BasicText("Page ${visiblePage.pageIndex + 1u}")
            }
        },
    )
    // endregion
}

/** A reader built from the pieces: a search bar, the pages with hit highlights, and thumbnails. */
@Composable
fun CustomReader(model: PdfReaderModel) {
    // region custom-reader
    val phase by model.phase.collectAsState()
    val session = (phase as? PdfReaderModel.Phase.Ready)?.session ?: return
    val scope = rememberCoroutineScope()
    val search = session.search
    val pageIndex by session.reader.pageIndex.collectAsState()
    // ThumbnailModel needs the render capability, which takes a suspend call to get.
    val thumbnails by produceState<ThumbnailModel?>(null, session) {
        value = try {
            ThumbnailModel(session.viewer.render(session.document), session.pages)
        } catch (e: PdfException) {
            Log.w("Reader", e.detail) // the document closed, say
            null
        }
    }

    Column(Modifier.fillMaxSize()) {
        // Each piece runs its model while it's composed.
        if (search != null) SearchBar(search)
        StageReader(session.reader, Modifier.weight(1f)) { visiblePage ->
            val info = session.pageInfo(visiblePage) ?: return@StageReader
            // The overlays draw a model something else runs: here, the search bar.
            if (search != null) SearchHighlightOverlay(search, visiblePage, info, Modifier.fillMaxSize())
        }
        thumbnails?.let { strip ->
            ThumbnailStrip(
                strip,
                session.pages,
                current = session.pages.getOrNull(pageIndex)?.page,
                onSelect = { page ->
                    scope.launch {
                        try {
                            session.viewer.pageNavigator(session.document).goToPage(page.page)
                        } catch (e: PdfException) {
                            Log.w("Reader", e.detail) // the document closed, say
                        }
                    }
                },
            )
        }
    }
    // endregion
}

// Haptics for a model that outlives the screen, as one a `ViewModel` holds does.
// region haptics
class ScreenFeedback : PlatformFeedback {
    // The viewer calls from a thread of its own.
    @Volatile
    var screen: PlatformFeedback? = null

    override fun selection() {
        screen?.selection()
    }

    override fun impact(weight: FeedbackImpactWeight?) {
        screen?.impact(weight)
    }

    override fun notify(kind: FeedbackNotifyKind) {
        screen?.notify(kind)
    }
}

class HapticReader(actionScope: CoroutineScope) {
    val feedback = ScreenFeedback()
    val model = PdfReaderModel(
        // The model keeps this block and runs it for each viewer, so don't capture a view in it.
        configure = { it.feedback(FeedbackConfig(feedback)) },
        actionScope = actionScope,
    )
}

@Composable
fun HapticReaderScreen(reader: HapticReader) {
    val haptics = rememberHapticFeedback()
    // After a rotation, the new screen's view takes over.
    SideEffect { reader.feedback.screen = haptics }
    PdfReader(reader.model, Modifier.fillMaxSize())
}
// endregion

/** A reader that outlines the selected annotations, which the reader itself doesn't. */
@Composable
fun OutliningReader(model: PdfReaderModel) {
    // region selection-outline
    val phase by model.phase.collectAsState()
    val session = (phase as? PdfReaderModel.Phase.Ready)?.session
    val selected by produceState(emptyList<AnnotationInfo>(), session) {
        value = emptyList()
        if (session == null) return@produceState
        try {
            val annotations = session.viewer.annotations(session.document)
            coroutineScope {
                launch(start = CoroutineStart.UNDISPATCHED) {
                    annotations.observeEvents().collect { event ->
                        if (event is AnnotationEventSelectionChanged || event is AnnotationEventUpdated ||
                            event is AnnotationEventResynced
                        ) {
                            value = annotations.selected()
                        }
                    }
                }
                value = annotations.selected() // selected before this composition, as after a rotation
            }
        } catch (e: PdfException) {
            Log.w("Reader", e.detail) // the document closed, say
        }
    }
    PdfReader(
        model,
        Modifier.fillMaxSize(),
        // PAN moves and resizes annotations. Under POINTER a drag always scrolls.
        tools = listOf(ToolId.POINTER, ToolId.PAN, ToolId.SQUARE),
        pageOverlay = { visiblePage, shown ->
            val info = shown.pageInfo(visiblePage)
            if (info != null) {
                // Offsets count from the page's left edge, in a right-to-left layout too.
                Box(Modifier.fillMaxSize(), contentAlignment = AbsoluteAlignment.TopLeft) {
                    for (annotation in selected.filter { it.page == visiblePage.page }) {
                        val rect = visiblePage.localRect(annotation.rect, info)
                        // Handles no touches, so a drag still reaches the tool under it.
                        Box(
                            Modifier
                                .absoluteOffset(rect.left.dp, rect.top.dp)
                                .size(rect.width().dp, rect.height().dp)
                                .border(1.dp, Color.Blue),
                        )
                    }
                }
            }
        },
    )
    // endregion
}

// Where the reader was, as plain values an app can store.
// region position
class ReadingPosition(
    val pageIndex: Int,
    // The spot on the page, as fractions of its width and height.
    val x: Double,
    val y: Double,
    // null for a fit mode, which reopens as automatic.
    val zoom: Double?,
)

suspend fun readPosition(session: PdfReaderModel.Session): ReadingPosition {
    val viewpoint = session.reader.stage.viewpoint()
    val anchor = viewpoint.anchor
    return ReadingPosition(anchor.pageIndex.toInt(), anchor.fx, anchor.fy, (viewpoint.zoom as? ZoomSpecLevel)?.level)
}

suspend fun restorePosition(session: PdfReaderModel.Session, position: ReadingPosition) {
    // The file can have fewer pages than when the position was saved.
    if (position.pageIndex !in session.pages.indices) return
    val viewpoint = StageViewpoint(
        anchor = ViewAnchor(position.pageIndex.toUInt(), position.x, position.y),
        zoom = position.zoom?.let { ZoomSpecLevel(it) } ?: ZoomSpecMode(ZoomMode.AUTOMATIC),
    )
    session.reader.stage.goToPageIndex(
        position.pageIndex,
        StageGoToOptions(behavior = StageScrollBehavior.INSTANT, viewpoint = viewpoint),
    )
}
// endregion
