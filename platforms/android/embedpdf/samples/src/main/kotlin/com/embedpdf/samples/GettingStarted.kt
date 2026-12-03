package com.embedpdf.samples

import android.app.Application
import android.util.Log
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.viewmodel.compose.viewModel
import com.embedpdf.PdfViewer
import com.embedpdf.SearchConfig
import com.embedpdf.SearchQuery
import com.embedpdf.ToolId
import com.embedpdf.ViewerConfigBuilder
import com.embedpdf.compose.PdfReader
import com.embedpdf.models.PdfReaderModel
import com.embedpdf.pageNavigator
import com.embedpdf.search
import kotlinx.coroutines.DelicateCoroutinesApi
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.GlobalScope
import kotlinx.coroutines.launch

// Getting started: a viewer with no UI, the ready-made Compose reader, and a
// plugin call on the document the reader shows.

/** Starts a viewer with the search plugin, opens a PDF and lists the pages that mention a word. */
suspend fun searchADocument(bytes: ByteArray) {
    // region first-document
    // `use` releases the native handle at the end, also when a call throws.
    PdfViewer(ViewerConfigBuilder().search(SearchConfig())).use { viewer ->
        viewer.start()
        val document = viewer.open(bytes, name = "report.pdf")
        println("${document.pageCount} pages")

        // Each plugin you turned on is reached through a capability for one document.
        val search = viewer.search(document)
        for (hit in search.findAll(SearchQuery(text = "invoice"))) {
            println("page ${hit.pageIndex + 1u}: ${hit.snippet?.matched.orEmpty()}")
        }

        // Tears down the plugins and every open document, and waits for them.
        viewer.destroy()
    }
    // endregion
}

// region reader-view-model
class ReaderViewModel(application: Application) : AndroidViewModel(application) {
    // The model starts a viewer with the plugins its features need; `configure` adds more.
    val reader = PdfReaderModel(
        configure = { it.outline().attachment().history() },
        actionScope = viewModelScope,
    )

    fun open(bytes: ByteArray) = viewModelScope.launch { reader.open(bytes, name = "report.pdf") }

    // close() destroys the viewer. viewModelScope is already cancelled here, so a
    // scope that outlives the ViewModel has to run it, or the viewer never closes.
    @OptIn(DelicateCoroutinesApi::class)
    override fun onCleared() {
        GlobalScope.launch(Dispatchers.Main) { reader.close() }
    }
}
// endregion

/** The whole reader in one composable, over the model a `ViewModel` holds. */
@Composable
fun ReaderScreen(model: ReaderViewModel = viewModel()) {
    // region reader-screen
    PdfReader(
        model.reader,
        Modifier.fillMaxSize(),
        tools = listOf(ToolId.POINTER, ToolId.INK),
        onError = { error -> Log.w("Reader", error.detail) },
    )
    // endregion
}

/** Calls a plugin on the document the reader shows. */
suspend fun goToLastPage(reader: PdfReaderModel) {
    // region call-a-plugin
    // Read the session each time: the next open or close replaces it.
    val session = (reader.phase.value as? PdfReaderModel.Phase.Ready)?.session ?: return
    session.viewer.pageNavigator(session.document).goToLastPage()
    // endregion
}
