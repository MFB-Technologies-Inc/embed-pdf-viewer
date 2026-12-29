package com.embedpdf.samples

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.os.Handler
import android.os.Looper
import androidx.core.content.FileProvider
import com.embedpdf.ActionsConfig
import com.embedpdf.ActionsJavaScriptConfig
import com.embedpdf.AnnotationColor
import com.embedpdf.CommandExecuteResultExecuted
import com.embedpdf.CommandExecuteResultRejected
import com.embedpdf.DocumentInfo
import com.embedpdf.FormConfig
import com.embedpdf.FormValueInput
import com.embedpdf.FormValueInputValue
import com.embedpdf.HighlightAnnotationPatch
import com.embedpdf.PdfException
import com.embedpdf.PdfViewer
import com.embedpdf.RenderConfig
import com.embedpdf.SearchCapability
import com.embedpdf.SearchConfig
import com.embedpdf.SearchHighlightPatch
import com.embedpdf.SearchSettingsPatch
import com.embedpdf.StageConfig
import com.embedpdf.StageSettingsPatch
import com.embedpdf.StageSpreadMode
import com.embedpdf.StandardCommandCompletion
import com.embedpdf.StandardCommandList
import com.embedpdf.StandardCommandsPlatform
import com.embedpdf.ToolId
import com.embedpdf.ViewerConfig
import com.embedpdf.ViewerConfigBuilder
import com.embedpdf.ZoomMode
import com.embedpdf.ZoomSpecMode
import com.embedpdf.annotations
import com.embedpdf.commands
import com.embedpdf.fail
import com.embedpdf.form
import com.embedpdf.javascript.JavaScriptSandboxEngineFactory
import com.embedpdf.models.PdfReaderModel
import com.embedpdf.search
import com.embedpdf.setCommandsPlatform
import com.embedpdf.toolSwitcher
import com.embedpdf.viewerConfig
import java.io.File
import kotlin.concurrent.thread
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.launch

// Plugins: choosing them in the config and reaching each one through its
// capability.

/** A config for a reader with selection, annotations, search and undo. */
fun readerConfig(): ViewerConfig {
    // region builder
    // Each call returns a changed copy; a plugin you don't name is left out.
    val config = ViewerConfigBuilder()
        .render(RenderConfig())
        .stage(StageConfig())
        .interaction() // the pointer hub selection, links, annotations and forms need
        .selection()
        .annotation()
        .search(SearchConfig())
        .history()
        .build()
    // endregion
    return config
}

/** The same kind of config, built in a block. */
fun readerConfigInABlock(): ViewerConfig {
    // region block
    val config = viewerConfig { interaction().selection().search(SearchConfig()) }
    // endregion
    return config
}

/** The same kind of config, with named arguments. */
fun readerConfigWithArguments(): ViewerConfig {
    // region arguments
    val config = ViewerConfig(render = RenderConfig(), search = SearchConfig(), history = true)
    // endregion
    return config
}

/** A capability for a plugin the viewer may have been built without. */
suspend fun searchIfInstalled(viewer: PdfViewer, document: DocumentInfo): SearchCapability? {
    // region accessors
    // Most capabilities belong to one document. A plugin missing from the config throws `unsupported`.
    return try {
        viewer.search(document)
    } catch (e: PdfException) {
        if (e.code == PdfException.Code.UNSUPPORTED) null else throw e
    }
    // endregion
}

/** Switches to the ink tool through a task entry point. */
suspend fun switchToInk(viewer: PdfViewer, document: DocumentInfo) {
    // region task-entry-points
    // pageNavigator, pageZoom and toolSwitcher name what you want to do and forward to a capability.
    val tools = viewer.toolSwitcher(document)
    if (tools.hasTool(ToolId.INK)) tools.activateTool(ToolId.INK)
    // endregion
}

/** Runs PDF JavaScript in the platform's sandbox, from the `embedpdf-javascript` artifact. */
suspend fun openWithJavaScript(context: Context, bytes: ByteArray) {
    // region javascript
    JavaScriptSandboxEngineFactory(context).use { scripts ->
        val config = ViewerConfigBuilder()
            // These apply what a script changes. Annotation and form need interaction.
            .interaction()
            .annotation()
            .form(FormConfig())
            .actions(ActionsConfig(javascript = ActionsJavaScriptConfig(enabled = true, engine = scripts)))
        PdfViewer(config).use { viewer ->
            viewer.start()
            coroutineScope {
                // Where the sandbox is missing, the viewer runs without JavaScript and reports
                // `unsupported` once, when the first document opens. Listen before that.
                launch(start = CoroutineStart.UNDISPATCHED) {
                    viewer.observeReportedErrors().collect { println("${it.code}: ${it.detail}") }
                }
                viewer.open(bytes, name = "form.pdf")
                // ... use the document ...

                // Destroying the viewer completes the flow, which ends the collection.
                viewer.destroy()
            }
        }
    }
    // endregion
}

// The clipboard and the files the standard commands need from the app.
// region commands-platform
class AppCommandsPlatform(
    private val context: Context,
    // Shows a save dialog, say. Runs on the main thread.
    private val onSaveFile: (bytes: ByteArray, fileName: String, contentType: String) -> Unit,
) : StandardCommandsPlatform {
    // The viewer calls these on its own thread.
    private val main = Handler(Looper.getMainLooper())

    override fun saveFile(bytes: ByteArray, fileName: String, contentType: String) {
        main.post { onSaveFile(bytes, fileName, contentType) }
    }

    override fun copyText(text: String, completion: StandardCommandCompletion) {
        main.post {
            try {
                val clipboard = context.getSystemService(ClipboardManager::class.java)
                clipboard.setPrimaryClip(ClipData.newPlainText("PDF text", text))
                completion.finish()
            } catch (e: Throwable) {
                completion.fail(e)
            }
        }
    }

    // Only snapshot:copy calls this, from the RENDER list.
    override fun copyImage(png: ByteArray, completion: StandardCommandCompletion) {
        thread(name = "copy") {
            try {
                val file = File(context.cacheDir, "shared/snapshot.png")
                file.parentFile?.mkdirs()
                file.writeBytes(png)
                val uri = FileProvider.getUriForFile(context, "${context.packageName}.files", file)
                val clipboard = context.getSystemService(ClipboardManager::class.java)
                clipboard.setPrimaryClip(ClipData.newUri(context.contentResolver, "Snapshot", uri))
                completion.finish()
            } catch (e: Throwable) {
                completion.fail(e)
            }
        }
    }
}
// endregion

/** A viewer with the ready-made commands for its plugins. */
fun viewerWithStandardCommands(platform: AppCommandsPlatform): PdfViewer {
    // region standard-commands
    val viewer = PdfViewer(
        ViewerConfigBuilder()
            .stage(StageConfig())
            .interaction()
            .selection()
            .history()
            .commands()
            // Name only the lists whose plugins you install.
            .standardCommands(
                listOf(
                    StandardCommandList.STAGE,
                    StandardCommandList.SELECTION,
                    StandardCommandList.HISTORY,
                    StandardCommandList.DOCUMENT,
                ),
            ),
    )
    viewer.setCommandsPlatform(platform)
    // endregion
    return viewer
}

/** Lists the commands a menu would show, and runs one. */
suspend fun runACommand(viewer: PdfViewer, document: DocumentInfo) {
    // region run-command
    val commands = viewer.commands()
    for (command in commands.commands(document).filter { it.visible }) {
        println("${command.label} ${command.shortcuts}${if (command.enabled) "" else " (disabled)"}")
    }
    when (val result = commands.execute("zoom:fit-width", document)) {
        is CommandExecuteResultExecuted -> println("done")
        is CommandExecuteResultRejected -> println("didn't run: ${result.reason}")
    }
    // endregion
}

// region configured-reader
/** Keep it in a ViewModel, as in the quick start. */
fun twoPageReader(scope: CoroutineScope) = PdfReaderModel(
    features = PdfReaderModel.Feature.entries.toSet() - PdfReaderModel.Feature.FORMS,
    configure = {
        it.stage(StageConfig(settings = StageSettingsPatch(spread = StageSpreadMode.ODD, zoom = ZoomSpecMode(ZoomMode.FIT_WIDTH))))
            .history()
    },
    actionScope = scope,
)

/** Call it from a `LaunchedEffect` keyed by the ready session. */
suspend fun setColors(session: PdfReaderModel.Session) {
    session.viewer.search(session.document).updateSettings(
        SearchSettingsPatch(highlight = SearchHighlightPatch(color = "#c4b5fd", activeColor = "#7c3aed")),
    )
    session.viewer.annotations(session.document).tools.updateDefaults(
        HighlightAnnotationPatch(color = AnnotationColor("#a7f3d0")),
        ToolId.HIGHLIGHT,
    )
}
// endregion

// region calculated-total
suspend fun totalFor(context: Context, form: ByteArray, quantity: String, isScriptingOn: Boolean): FormValueInput? =
    JavaScriptSandboxEngineFactory(context).use { scripts ->
        val config = ViewerConfigBuilder()
            .interaction()
            .annotation()
            .form(FormConfig())
            .actions(ActionsConfig(javascript = ActionsJavaScriptConfig(enabled = isScriptingOn, engine = scripts)))
        PdfViewer(config).use { viewer ->
            viewer.start()
            val document = viewer.open(form, name = "order.pdf")
            val capability = viewer.form(document)
            capability.refresh() // reads the fields and waits
            val fields = capability.fields()
            capability.setValue(FormValueInputValue(quantity), fields.first { it.name == "quantity" }.fieldRef)
            val total = capability.value(fields.first { it.name == "total" }.fieldRef)
            viewer.destroy()
            total
        }
    }
// endregion
