package com.embedpdf.samples

import android.content.Context
import com.embedpdf.ActionsConfig
import com.embedpdf.ActionsJavaScriptConfig
import com.embedpdf.DocumentInfo
import com.embedpdf.PdfException
import com.embedpdf.PdfViewer
import com.embedpdf.RenderConfig
import com.embedpdf.SearchCapability
import com.embedpdf.SearchConfig
import com.embedpdf.StageConfig
import com.embedpdf.ToolId
import com.embedpdf.ViewerConfig
import com.embedpdf.ViewerConfigBuilder
import com.embedpdf.javascript.JavaScriptSandboxEngineFactory
import com.embedpdf.search
import com.embedpdf.toolSwitcher
import com.embedpdf.viewerConfig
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
    // A capability belongs to one document. A plugin missing from the config throws `unsupported`.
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
