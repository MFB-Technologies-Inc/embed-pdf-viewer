package com.embedpdf.samples

import android.content.Intent
import android.net.Uri
import android.util.Log
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.collectAsState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import com.embedpdf.LinkActivationUri
import com.embedpdf.PdfException
import com.embedpdf.ToolId
import com.embedpdf.compose.PdfReader
import com.embedpdf.compose.SearchBar
import com.embedpdf.compose.SearchHighlightOverlay
import com.embedpdf.compose.StageReader
import com.embedpdf.compose.ThumbnailStrip
import com.embedpdf.models.PdfReaderModel
import com.embedpdf.models.ThumbnailModel
import com.embedpdf.pageNavigator
import com.embedpdf.render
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
