package com.embedpdf.samples

import android.content.ActivityNotFoundException
import android.content.Context
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import com.embedpdf.DocumentInfo
import com.embedpdf.PdfException
import com.embedpdf.PdfViewer
import com.embedpdf.PickFileKindStamp
import com.embedpdf.PickFileRequest
import com.embedpdf.SaveFileContext
import com.embedpdf.SaveOutcome
import com.embedpdf.ViewerAlertPresenter
import com.embedpdf.ViewerFile
import com.embedpdf.ViewerFilePicker
import com.embedpdf.ViewerFileSaver
import com.embedpdf.ViewerUriOpener
import java.io.IOException
import java.util.UUID
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext

// What the viewer asks of the app: open an address, store a file, pick one, show a message.

// region app-platform
/** Does for the viewer what only the app can. Leave out an interface, and the viewer knows the app doesn't do it. */
class AppPlatform(
    private val context: Context, // the application's: the viewer keeps this object
    private val chooseDestination: suspend (fileName: String) -> Uri?,
    private val choosePicture: suspend () -> Uri?,
    private val showMessage: suspend (String) -> Unit, // returns once the message is closed
) : ViewerUriOpener, ViewerFileSaver, ViewerFilePicker, ViewerAlertPresenter {
    override suspend fun openUri(address: String, documentId: String?) {
        openLink(context, address)
    }

    override suspend fun saveFile(file: ViewerFile, context: SaveFileContext) {
        // A CancellationException says that the user cancelled. The document then stays unsaved.
        val destination = chooseDestination(file.name) ?: throw CancellationException("no destination")
        withContext(Dispatchers.IO) {
            val stream = this@AppPlatform.context.contentResolver.openOutputStream(destination, "wt")
                ?: throw IOException("can't write to the chosen file")
            stream.use { it.write(file.bytes) }
        }
    }

    override suspend fun pickFile(request: PickFileRequest): ViewerFile? {
        if (request.kind != PickFileKindStamp) return null // the stamp tool's picture is all this app offers
        val picture = choosePicture() ?: return null
        return ViewerFile(context.contentResolver, picture)
    }

    override suspend fun alert(message: String, title: String?, documentId: String?) {
        showMessage("This document says: $message")
    }
}
// endregion

// region destination-questions
/** Asks where a file goes, one question at a time. Keep it beside the viewer, in a ViewModel. */
class DestinationQuestions {
    class Question(val fileName: String) {
        val id: String = UUID.randomUUID().toString()
        val answer = CompletableDeferred<Uri?>()
    }

    private val turns = Mutex()
    private val _current = MutableStateFlow<Question?>(null)
    val current: StateFlow<Question?> = _current.asStateFlow()

    suspend fun ask(fileName: String): Uri? = turns.withLock {
        val question = Question(fileName)
        _current.value = question
        try {
            question.answer.await()
        } finally {
            _current.value = null
        }
    }
}

/** Shows the system's "Save as" screen for each question. Put it where it's always composed. */
@Composable
fun DestinationDialog(questions: DestinationQuestions) {
    val question by questions.current.collectAsState()
    // Saved, so that a rotation doesn't open the screen a second time.
    var asked by rememberSaveable { mutableStateOf<String?>(null) }
    val saveAs = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("*/*")) { uri ->
        questions.current.value?.answer?.complete(uri) // null when the user went back
    }
    LaunchedEffect(question) {
        val next = question ?: return@LaunchedEffect
        if (next.id == asked) return@LaunchedEffect
        asked = next.id
        try {
            saveAs.launch(next.fileName)
        } catch (e: ActivityNotFoundException) {
            next.answer.completeExceptionally(e) // otherwise the save would wait for good
        }
    }
}
// endregion

/** Gives the viewer the app's platform. */
fun setAPlatform(viewer: PdfViewer, platform: AppPlatform) {
    // region set-platform
    // Once, before the first open. The viewer keeps it until you set another one or null.
    viewer.setPlatform(platform)
    // endregion
}

/** Saves the document through the app's [ViewerFileSaver]. */
suspend fun saveThroughTheApp(viewer: PdfViewer, document: DocumentInfo): Boolean {
    // region save-document
    return try {
        when (viewer.saveDocument(document)) {
            SaveOutcome.SAVED -> true
            SaveOutcome.CANCELLED -> false // the user went back, and nothing was written
        }
    } catch (e: PdfException) {
        println("not saved: ${e.detail}") // your saver's own error arrives here too
        false
    }
    // endregion
}
