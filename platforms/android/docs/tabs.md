# Show several documents

A `PdfViewer` holds any number of open documents and keeps their order, their names and which one is
active. Your app draws the tabs. `PdfReader` shows one document at a time, and `PdfReaderModel`
closes what's open before it opens the next, so a tabbed app uses a viewer of its own with
`StageReader`.

## Show a tab bar

Give this composable a started `viewer` with the `stage` and `render` plugins.
[Open several files](opening-and-saving.md#open-bytes) into it with `activate = false`, so the first
one doesn't lose its place to each file that follows.

<!-- sample: Tabs.kt#tab-bar -->
```kotlin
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
```

Each tab's pages need a `StageReaderModel`:

<!-- sample: Tabs.kt#tab-pages -->
```kotlin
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
```

This shows pages that scroll, and zoom only [up to the reader's size](viewing.md#keep-pages-inside-the-reader). For links, tools, search and text selection, add the models
the [Compose reader guide](compose-reader.md#compose-the-pieces) composes, and give
[`openLink`](links-and-actions.md#open-links-safely) the links that come back.

If you want the finished reader in every tab, make one `PdfReaderModel` per tab. That's less code,
but each model has a viewer and threads of its own. Copying pages from one tab to another then takes
two steps: `extract` their bytes and `insert` those in the other document.

A tab can be loading, locked or failed, and it's in `documents()` all the same.
[Unlock a PDF](opening-and-saving.md#unlock-a-pdf) and [`retry`](opening-and-saving.md#open-a-url-or-a-content-uri)
cover the last two. Take the document `retry` returns, since its id can change.

## Rename and reorder tabs

<!-- sample: Tabs.kt#arrange -->
```kotlin
// The tab's label. The PDF's title and the file's name don't change.
viewer.rename(document, "Draft")
viewer.move(document, toIndex = 0)
// The whole order at once: every open document's id, each once.
viewer.setDocumentOrder(viewer.documentOrder().reversed())
```

`move` keeps an index past the end within the list. `setDocumentOrder` throws `invalid-input` if an
id is missing or repeated. `swap` trades two tabs. `hasDocument(id)` says whether a tab is still open, and `documentCount()` how many there are. When the active tab closes, another one becomes
active: follow `DocumentEventActiveChanged` or read `activeDocumentId()` again. The event has only the new document, so keep the last one yourself if you need to know what the user left.

## What each tab remembers

The scroll position, zoom, selection, search, active tool, undo history and unsaved edits belong to
the document. They're all still there when the user comes back to a tab, for as long as it's open.
The [layout settings](viewing.md#choose-a-layout) are per document too. Every other plugin's settings belong to the
viewer, so changing one changes every tab.

None of it survives a close, or the end of your app's process. To reopen a file where the user left
it, save its [reading position](compose-reader.md#return-to-where-the-reader-was).

An open document keeps its whole file in memory, shown or not. In an app where tabs pile up, save and
close the ones the user hasn't looked at, and open them again when they're tapped.

## Show documents side by side

For two documents at once, compose two `DocumentPages`. If the user can also move tabs between the
two sides, add the view manager with `ViewerConfigBuilder().viewManager()`. It keeps panes, each
with its own tabs and the one it shows. It draws nothing. This screen draws the panes side by side, each with a row of
tabs over the document it shows. A tap picks a tab and gives its pane the focus, and Split moves the tab to a new pane:

<!-- sample: Tabs.kt#split-reader -->
```kotlin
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
```

To arrange the panes from code, and go back to one:

<!-- sample: Tabs.kt#panes -->
```kotlin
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
```

A document is in one pane at a time. The first one you open makes the first pane, a new document goes
to the focused pane, and a closed one leaves its pane. `moveDocument` moves a tab within a pane or
to another, and an id that no pane has is ignored.

| Call | What it does |
|---|---|
| `splitPane(document, paneId)` | Puts the document in a new pane right after the one you name, or after the focused one |
| `createPane(documents)` | Adds a pane at the end, empty or with these documents, gives it the focus and returns its id |
| `removePane(id, movingDocumentsTo)` | Without a target, the documents go to the focused pane, or to the last one left when the removed pane had the focus |
| `movePane(id, toIndex)` | Changes the order. Too high an index means the end, and one below zero throws `invalid-input` |
| `focusedPaneId()`, `setFocusedPane(id)` | Reads and sets the focus. `null` means no pane has it |
| `addDocument(document, paneId, index)` | Puts an open document in a pane, and takes it out of the one it was in |
| `removeDocument(document, paneId)` | Takes a tab out of the pane. The document stays open, and goes to the focused pane when a document next opens, closes or moves in the order |
| `pane(id)`, `pane(document)` | One `PaneInfo`, and the id of the pane a document is in. Both can be `null` |
| `paneOrder()` | The panes' ids, from first to last |

A pane's document isn't the viewer's active document, which calls without a document use. Pass the
document to every call, or call `viewer.setActive` when the user taps a pane, along with
`setFocusedPane`. `observeEvents()` tells you when panes come, go or take the focus and when a
document moves. It says nothing when a pane shows another of its tabs: read `panes()` again on
`viewer.observeStateRevisions()` for that.
