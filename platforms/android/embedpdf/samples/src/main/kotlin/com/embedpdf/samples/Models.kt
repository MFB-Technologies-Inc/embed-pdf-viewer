package com.embedpdf.samples

import android.os.Bundle
import android.util.Log
import android.widget.Button
import android.widget.EditText
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import androidx.activity.ComponentActivity
import androidx.activity.viewModels
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.ComposeView
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.lifecycleScope
import androidx.lifecycle.repeatOnLifecycle
import com.embedpdf.DocumentInfo
import com.embedpdf.PdfException
import com.embedpdf.PdfViewer
import com.embedpdf.RenderConfig
import com.embedpdf.RenderPageOptions
import com.embedpdf.SearchConfig
import com.embedpdf.ViewerConfig
import com.embedpdf.compose.PdfReader
import com.embedpdf.history
import com.embedpdf.models.HistoryModel
import com.embedpdf.models.PdfReaderModel
import com.embedpdf.models.PdfViewerViewModel
import com.embedpdf.models.SearchModel
import com.embedpdf.render
import com.embedpdf.search
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

// Models without a UI framework: the observable models in `embedpdf-models`
// driving plain Android Views.

// region activity
class SearchActivity : ComponentActivity() {
    // Holds one viewer across configuration changes, started when it's made and destroyed when it's cleared.
    private val holder: PdfViewerViewModel by viewModels {
        PdfViewerViewModel.factory(ViewerConfig(render = RenderConfig(), search = SearchConfig(), history = true))
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val field = EditText(this)
        val submit = Button(this).apply { text = "Search" }
        val summary = TextView(this)
        val undo = Button(this)
        val page = ImageView(this)
        setContentView(
            LinearLayout(this).apply {
                orientation = LinearLayout.VERTICAL
                listOf(field, submit, summary, undo, page).forEach(::addView)
            },
        )
        lifecycleScope.launch {
            try {
                val viewer = holder.startedViewer()
                // After a rotation the viewer still has the document open.
                val document = viewer.activeDocument() ?: viewer.open(readReport(), name = "report.pdf")
                showFirstPage(viewer, document, page)
                bindSearch(this@SearchActivity, SearchModel(viewer.search(document)), field, submit, summary)
                bindUndo(this@SearchActivity, HistoryModel(viewer, viewer.history(document)), undo)
            } catch (e: PdfException) {
                Log.w("Search", e.detail)
            }
        }
    }

    private suspend fun readReport(): ByteArray =
        withContext(Dispatchers.IO) { assets.open("report.pdf").use { it.readBytes() } }
}
// endregion

/** Renders a page into an ImageView, with no model in between. */
suspend fun showFirstPage(viewer: PdfViewer, document: DocumentInfo, view: ImageView) {
    // region page-image
    val first = viewer.pages(document).first()
    // Fits the page to the view's width; `scale = 1.0` would be one pixel per point.
    val width = view.width.takeIf { it > 0 } ?: 1080
    val rendered = viewer.render(document).renderPage(first.page, RenderPageOptions(width = width.toDouble()))
    view.setImageBitmap(rendered.image.toBitmap())
    // endregion
}

/** Drives a search field, a button and a summary line from a SearchModel. */
fun bindSearch(owner: LifecycleOwner, search: SearchModel, field: EditText, submit: Button, summary: TextView) {
    // region search-model
    owner.lifecycleScope.launch {
        owner.repeatOnLifecycle(Lifecycle.State.STARTED) {
            // run() follows the engine while the screen shows. The flows hold its snapshots.
            launch { search.run() }
            launch { search.summary.collect { summary.text = it.orEmpty() } }
            launch { search.error.collect { error -> if (error != null) summary.text = error.detail } }
        }
    }
    submit.setOnClickListener {
        // Set the text on the main thread, then submit it.
        search.text = field.text.toString()
        owner.lifecycleScope.launch { search.searchSubmitted() }
    }
    // endregion
}

/** Drives an undo button from a HistoryModel. */
fun bindUndo(owner: LifecycleOwner, history: HistoryModel, button: Button) {
    // region history-model
    owner.lifecycleScope.launch {
        owner.repeatOnLifecycle(Lifecycle.State.STARTED) {
            launch { history.run() }
            launch { history.canUndo.collect { button.isEnabled = it } }
            // "Undo", or "Undo Rotate pages" with a translator for the change's label.
            launch { history.undoTitle.collect { button.text = it } }
        }
    }
    button.setOnClickListener { owner.lifecycleScope.launch { history.undo() } }
    // endregion
}

// region compose-view
class ReaderActivity : ComponentActivity() {
    // The same ViewModel as the Compose quick start: it keeps the document across rotations.
    private val model: ReaderViewModel by viewModels()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        // A ComposeView hosts the ready-made reader in a View hierarchy.
        setContentView(ComposeView(this).apply { setContent { PdfReader(model.reader, Modifier.fillMaxSize()) } })
        // Idle after a fresh start and after the system ended the process, but not after a rotation.
        if (model.reader.phase.value is PdfReaderModel.Phase.Idle) {
            lifecycleScope.launch {
                model.open(withContext(Dispatchers.IO) { assets.open("report.pdf").use { it.readBytes() } })
            }
        }
    }
}
// endregion
