package com.embedpdf.samples

import android.app.Application
import android.graphics.Bitmap
import android.net.Uri
import android.os.Bundle
import android.util.Log
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.result.contract.ActivityResultContracts
import androidx.activity.viewModels
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.viewmodel.compose.viewModel
import com.embedpdf.AnnotationColor
import com.embedpdf.HighlightAnnotationDraft
import com.embedpdf.PdfViewer
import com.embedpdf.RenderConfig
import com.embedpdf.RenderPageOptions
import com.embedpdf.SearchConfig
import com.embedpdf.SearchQuery
import com.embedpdf.ToolId
import com.embedpdf.ViewerConfigBuilder
import com.embedpdf.annotations
import com.embedpdf.compose.PdfReader
import com.embedpdf.models.PdfReaderModel
import com.embedpdf.geometry
import com.embedpdf.pageNavigator
import com.embedpdf.render
import com.embedpdf.search
import java.io.IOException
import java.io.OutputStream
import kotlin.math.roundToInt
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.DelicateCoroutinesApi
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.GlobalScope
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

// Getting started: the ready-made Compose reader built up one step at a time, a
// plugin call on the document the reader shows, and a viewer with no UI.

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
    // The default features: search, text selection, tools and links.
    val reader = PdfReaderModel(actionScope = viewModelScope)

    fun open(bytes: ByteArray) = viewModelScope.launch { reader.open(bytes, name = "report.pdf") }

    /** Opens the `content:` Uri a file picker returned. */
    fun open(uri: Uri) = viewModelScope.launch {
        val resolver = getApplication<Application>().contentResolver
        val bytes = try {
            withContext(Dispatchers.IO) { resolver.openInputStream(uri)?.use { it.readBytes() } }
        } catch (e: IOException) {
            Log.w("Reader", "couldn't read the file", e) // tell the user here
            null
        } catch (e: SecurityException) {
            Log.w("Reader", "no access to the file", e)
            null
        }
        if (bytes != null) reader.open(bytes, name = "report.pdf")
    }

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
    PdfReader(model.reader, Modifier.fillMaxSize(), onError = { error -> Log.w("Reader", error.detail) })
    // endregion
}

/** An app with one screen: a button that picks a PDF, and the reader under it. */
// region reader-activity
class MainActivity : ComponentActivity() {
    private val model: ReaderViewModel by viewModels()

    // Gets the file the user picked, or null if they went back.
    private val picker = registerForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) model.open(uri)
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContent {
            MaterialTheme {
                // The padding keeps the button and the reader clear of the system bars.
                Column(Modifier.fillMaxSize().safeDrawingPadding()) {
                    TextButton(onClick = { picker.launch(arrayOf("application/pdf")) }) { Text("Open a PDF") }
                    ReaderScreen(model)
                }
            }
        }
    }
}
// endregion

/** The reader with a tool picker under the pages. */
@Composable
fun AnnotatingReaderScreen(model: ReaderViewModel = viewModel()) {
    // region reader-tools
    PdfReader(
        model.reader,
        Modifier.fillMaxSize(),
        // The `TOOLS` feature registers these; the picker labels them in the app's language.
        tools = listOf(ToolId.POINTER, ToolId.PAN, ToolId.INK, ToolId.HIGHLIGHT, ToolId.NOTE),
        onError = { error -> Log.w("Reader", error.detail) },
    )
    // endregion
}

/** A reader model whose reader shows bookmarks, attachments and undo and redo. */
fun readerWithPanels(scope: CoroutineScope): PdfReaderModel =
    // region reader-panels
    // No feature installs these plugins, so `configure` adds them. The reader then
    // shows a Bookmarks and an Attachments toggle, and undo and redo under the pages.
    PdfReaderModel(
        configure = { it.outline().attachment().history() },
        actionScope = scope,
    )
    // endregion

/** A reader model whose reader fills form fields and takes signatures. */
fun readerWithForms(scope: CoroutineScope): PdfReaderModel =
    // region reader-forms
    // FORMS isn't a default feature. It installs the form and signature plugins.
    PdfReaderModel(features = PdfReaderModel.Feature.entries.toSet(), actionScope = scope)
    // endregion

/** Calls a plugin on the document the reader shows. */
suspend fun goToLastPage(reader: PdfReaderModel) {
    // region call-a-plugin
    // Read the session each time: the next open or close replaces it.
    val session = (reader.phase.value as? PdfReaderModel.Phase.Ready)?.session ?: return
    session.viewer.pageNavigator(session.document).goToLastPage()
    // endregion
}

/** The reader under the app's own toolbar and colors. */
@Composable
fun ReaderWithToolbar(model: ReaderViewModel = viewModel(), onShare: (PdfReaderModel.Session) -> Unit) {
    // region reader-toolbar
    val phase by model.reader.phase.collectAsState()
    val session = (phase as? PdfReaderModel.Phase.Ready)?.session
    val scope = rememberCoroutineScope()
    // The reader and its controls take their colors from the theme.
    MaterialTheme(colorScheme = lightColorScheme(primary = Color(0xFF00696D))) {
        Column(Modifier.fillMaxSize()) {
            if (session != null) {
                val stage = session.reader.stage
                val camera by session.reader.camera.collectAsState()
                Row(verticalAlignment = Alignment.CenterVertically) {
                    TextButton(onClick = { scope.launch { stage.zoomOut() } }) { Text("-") }
                    Text("${((camera?.zoom ?: 1.0) * 100).roundToInt()}%")
                    TextButton(onClick = { scope.launch { stage.zoomIn() } }) { Text("+") }
                    TextButton(onClick = { onShare(session) }) { Text("Share") }
                }
            }
            PdfReader(model.reader, Modifier.weight(1f), onError = { error -> Log.w("Reader", error.detail) })
        }
    }
    // endregion
}

/** From a PDF to a marked copy of it, with no interface. */
suspend fun markFirstMatch(bytes: ByteArray, preview: OutputStream): ByteArray {
    // region start-to-end
    val config = ViewerConfigBuilder().render(RenderConfig()).search(SearchConfig()).interaction().annotation()
    return PdfViewer(config).use { viewer ->
        viewer.start()
        val document = viewer.open(bytes, name = "report.pdf")

        val first = viewer.pages(document).first()
        // Turned as the file stores the page. The width is that of the turned picture.
        val options = RenderPageOptions(width = 1000.0, rotation = first.geometry.turn)
        val picture = viewer.render(document).renderPage(first.page, options)
        picture.image.toBitmap().compress(Bitmap.CompressFormat.PNG, 100, preview)

        val hit = viewer.search(document).findAll(SearchQuery(text = "total")).firstOrNull()
        if (hit != null) {
            viewer.annotations(document).create(
                HighlightAnnotationDraft(quadPoints = hit.segments.map { it.quad }, color = AnnotationColor("#ffd400")),
                page = hit.page,
            )
        }

        val marked = viewer.save(document)
        viewer.close(document)
        viewer.destroy()
        marked
    }
    // endregion
}
