package com.embedpdf.samples

import android.util.Log
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import com.embedpdf.DocumentInfo
import com.embedpdf.DocumentStatus
import com.embedpdf.LinkActivation
import com.embedpdf.PaneInfo
import com.embedpdf.PdfException
import com.embedpdf.PdfViewer
import com.embedpdf.ViewManagerCapability
import com.embedpdf.compose.StageReader
import com.embedpdf.models.StageReaderModel
import com.embedpdf.render
import com.embedpdf.stage
import com.embedpdf.viewManager
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.launch

// Several open documents: a tab bar, renaming and reordering, and panes.

// region tab-bar
@Composable
fun TabbedReader(viewer: PdfViewer) {
    var tabs by remember(viewer) { mutableStateOf(emptyList<DocumentInfo>()) }
    var activeId by remember(viewer) { mutableStateOf<String?>(null) }
    val scope = rememberCoroutineScope()
    fun run(action: suspend () -> Unit) = scope.launch {
        try {
            action()
        } catch (e: PdfException) {
            Log.w("Tabs", e.detail) // the tab or the viewer closed first, say
        }
    }
    LaunchedEffect(viewer) {
        suspend fun reread() {
            tabs = viewer.documents()
            activeId = viewer.activeDocumentId()
        }
        try {
            coroutineScope {
                // Opens, closes, renames, moves and switches are all state revisions. So is a scroll.
                // Subscribe first, so a change made during the first read still arrives.
                launch(start = CoroutineStart.UNDISPATCHED) {
                    viewer.observeStateRevisions().collect { reread() }
                }
                reread()
            }
        } catch (e: PdfException) {
            Log.w("Tabs", e.detail) // the viewer was destroyed
        }
    }
    Column(Modifier.fillMaxSize()) {
        Row(Modifier.horizontalScroll(rememberScrollState())) {
            for (tab in tabs) {
                TextButton(onClick = { run { viewer.setActive(tab) } }, enabled = tab.id != activeId) { Text(tab.name ?: "Untitled") }
                TextButton(onClick = { run { viewer.close(tab) } }) { Text("×") }
            }
        }
        val active = tabs.firstOrNull { it.id == activeId }
        when (active?.status) {
            // A key per tab, so each one gets a model of its own.
            DocumentStatus.READY -> key(active.id) { DocumentPages(viewer, active, Modifier.weight(1f).fillMaxWidth()) }
            DocumentStatus.LOCKED -> Text("${active.name} needs a password")
            DocumentStatus.FAILED -> Text("${active.name} didn't open")
            else -> Unit
        }
    }
}
// endregion

// region tab-pages
@Composable
fun DocumentPages(
    viewer: PdfViewer,
    document: DocumentInfo,
    modifier: Modifier = Modifier,
    onLinkActivation: (LinkActivation) -> Unit = {},
) {
    val reader by produceState<StageReaderModel?>(null, viewer, document.id) {
        value = try {
            StageReaderModel(viewer.stage(document), viewer.render(document))
        } catch (e: PdfException) {
            Log.w("Tabs", e.detail) // the document closed, say
            null
        }
    }
    reader?.let { StageReader(it, modifier, onLinkActivation) }
}
// endregion

/** Renames a tab and moves it to the front. */
suspend fun arrangeTabs(viewer: PdfViewer, document: DocumentInfo) {
    // region arrange
    // The tab's label. The PDF's title and the file's name don't change.
    viewer.rename(document, "Draft")
    viewer.move(document, toIndex = 0)
    // The whole order at once: every open document's id, each once.
    viewer.setDocumentOrder(viewer.documentOrder().reversed())
    // endregion
}

/** Shows two documents side by side. */
suspend fun splitTheView(viewer: PdfViewer, left: DocumentInfo, right: DocumentInfo) {
    // region panes
    val manager = viewer.viewManager()
    // Takes `right` out of its pane and shows it in a new one beside the focused pane.
    val second = manager.splitPane(right)
    manager.pane(document = left)?.let { manager.setActiveDocument(left, paneId = it) }
    for (pane in manager.panes()) {
        println("${pane.id} shows ${pane.activeDocumentId} of ${pane.documentIds}")
    }
    // Back to one: the documents go with it, and none closes.
    val first = manager.paneOrder().first { it != second }
    manager.removePane(second, movingDocumentsTo = first)
    // endregion
}

// region split-reader
/** What the panes hold now. A data class, so a scroll, which changes nothing here, doesn't compose again. */
data class Panes(val all: List<PaneInfo>, val focused: String?, val documents: Map<String, DocumentInfo>)

@Composable
fun SplitReader(viewer: PdfViewer) {
    val scope = rememberCoroutineScope()
    fun run(action: suspend ViewManagerCapability.() -> Unit) = scope.launch {
        try {
            viewer.viewManager().action()
        } catch (e: PdfException) {
            Log.w("Tabs", e.detail) // the tab or the viewer closed first, say
        }
    }
    val panes by produceState<Panes?>(null, viewer) {
        try {
            val manager = viewer.viewManager()
            suspend fun read() = Panes(manager.panes(), manager.focusedPaneId(), viewer.documents().associateBy { it.id })
            coroutineScope {
                // Tabs, panes, loads and new names are all state revisions. So is a scroll.
                launch(start = CoroutineStart.UNDISPATCHED) {
                    viewer.observeStateRevisions().collect { value = read() }
                }
                value = read()
            }
        } catch (e: PdfException) {
            Log.w("Tabs", e.detail) // the viewer was destroyed
        }
    }
    val shown = panes ?: return
    Row(Modifier.fillMaxSize()) {
        for (pane in shown.all) key(pane.id) {
            Column(Modifier.weight(1f)) {
                Row(Modifier.horizontalScroll(rememberScrollState())) {
                    for (tab in pane.documentIds.mapNotNull { shown.documents[it] }) {
                        val mark = if (tab.id == pane.activeDocumentId && pane.id == shown.focused) "● " else ""
                        TextButton(onClick = {
                            run {
                                setActiveDocument(tab, pane.id)
                                setFocusedPane(pane.id)
                                viewer.setActive(tab) // for calls that name no document
                            }
                        }) { Text(mark + (tab.name ?: "Untitled")) }
                        if (pane.documentIds.size > 1) TextButton(onClick = { run { splitPane(tab, pane.id) } }) { Text("Split") }
                    }
                }
                val document = shown.documents[pane.activeDocumentId]
                when (document?.status) {
                    DocumentStatus.READY -> key(document.id) { DocumentPages(viewer, document, Modifier.weight(1f).fillMaxWidth()) }
                    DocumentStatus.LOCKED -> Text("${document.name} needs a password")
                    DocumentStatus.FAILED -> Text("${document.name} didn't open")
                    else -> Unit
                }
            }
        }
    }
}
// endregion
