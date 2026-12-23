# Work with a document's structure

Use the started viewer to read pages. Enable the plugins you need for page editing, outlines,
attachments, metadata, and history. [Plugin settings](plugins.md#plugin-settings).

## Read and edit pages

From a suspend function, give the started `viewer` an open `document`. Read each page's stable
ref, index, rotation, and unrotated size.

<!-- sample: DocumentStructure.kt#pages -->
```kotlin
for (page in viewer.pages(document)) {
    // Sizes are PDF points, before the page's rotation.
    println("page ${page.index + 1u}: ${page.width} x ${page.height} pt, turned ${page.rotation} degrees")
}
```

With the started `viewer` and open `document`, get the [`PageEditCapability`] as `edit` from
`viewer.pageEdit(document)` and check `edit.canEdit()` before running these edits in a suspend
function. Use a document with at least one page. `extract` contains the bytes of a new PDF.

[`PageEditCapability`]: https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/embedpdf/com.embedpdf/-page-edit-capability/index.html

<!-- sample: DocumentStructure.kt#page-edit -->
```kotlin
val pages = viewer.pages(document).map { it.page }
// Each edit returns the page list as it now stands.
edit.rotate(listOf(pages.first()), PageEditTurn.CLOCKWISE)
if (pages.size > 1) edit.deletePages(listOf(pages.last()))
// A blank US Letter page at the end.
val added = edit.insertBlank(PageEditBlankOptions(size = Size(612.0, 792.0), placement = PageEditPlacementEnd))
// A new PDF of the first page and the new one.
val extract = edit.extract(listOf(pages.first()) + added.inserted)
```

Every edit needs `doc.pages.assemble`, which `canEdit()` asks about, and the engine refuses to
delete every page. An empty list throws `invalid-input`. So does one that repeats a page, except in
`duplicate`, which copies the page once for each time you name it.
`movePages` moves the pages as one block. Its placement is the start, the end,
or before or after another page. That page can't be one you're moving, or the call throws
`invalid-input`.

`extract` needs `doc.download`, which `canExtract()` asks about. Inserting pages from another open
document needs it on that document. `duplicate` doesn't, because its copies stay in the document.

After an edit, read `viewer.pages(document)` again. Every change of the list arrives as
`DocumentEventPagesChanged` on `viewer.observeDocumentEvents()`. For what a Compose reader does
then, see [Change the pages of an open document](compose-reader.md#change-the-pages-of-an-open-document).

## Follow a bookmark

Pass the started `viewer`, open `document`, and Android `context` to a suspend function with
the outline plugin installed. Activate an outline item to follow its destination.

<!-- sample: DocumentStructure.kt#outline -->
```kotlin
val outline = viewer.outline(document)
// Nothing reads the outline until you ask.
outline.ensureLoaded()
printItems(outline, parent = null, depth = 0)

// Activating a bookmark goes to its page when the viewer has a stage.
// A web link comes back for the app to open.
val first = outline.children().firstOrNull() ?: return
val activation = outline.activate(first.itemRef)
if (activation is LinkActivationUri) {
    context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(activation.uri)))
}
```

In the recursive helper, `outline` is the loaded capability, `parent` is `null` at the root
or the parent item's ref, and `depth` determines the indentation.

<!-- sample: DocumentStructure.kt#outline-tree -->
```kotlin
suspend fun printItems(outline: OutlineCapability, parent: OutlineItemRef?, depth: Int) {
    for (item in outline.children(parent)) {
        println("  ".repeat(depth) + item.title)
        printItems(outline, item.itemRef, depth + 1)
    }
}
```

For a list view, `outline.rows()` gives the rows that show, in order, with each row's `depth` and
whether it's expanded. Items under a collapsed one are left out until you call `expand` or
`expandAll`.

Editing needs `doc.outline.modify`. In a suspend function, use a started `viewer` with the stage
and outline plugins and an open `document`.

<!-- sample: DocumentStructure.kt#outline-edit -->
```kotlin
val outline = viewer.outline(document)
outline.ensureLoaded()
if (!outline.canEdit()) return
// With no target, the bookmark goes to where the stage is now.
val added = outline.create(OutlineItemInput(title = "Read this", color = "#d0021b"))
// A member you leave out keeps its value; `clear` removes one.
outline.update(added.itemRef, OutlineItemPatch(bold = true, clear = listOf(OutlinePatchKey.COLOR)))
```

An update leaves action data the engine doesn't understand on the item. To make a bookmark with no
destination, set `clearTarget`. `move` and `delete` take several items
at once.

## Read and add attachments

Pass the started `viewer`, open `document`, and your `notes` file bytes to a suspend function.
Load the attachments before reading them, and check the operation's permission before
downloading or adding a file.

<!-- sample: DocumentStructure.kt#attachments -->
```kotlin
val attachments = viewer.attachments(document)
attachments.ensureLoaded()
for (file in attachments.files()) {
    println("${file.name}: ${file.sizeBytes ?: 0u} bytes")
}
val first = attachments.files().firstOrNull()
if (first != null && attachments.canDownload()) {
    val content = attachments.download(first)
    println("${content.name}: ${content.data.size} bytes of ${content.mimeType ?: "unknown type"}")
}
if (attachments.canAdd()) {
    attachments.add(listOf(AttachmentFileSource(data = notes, name = "notes.txt", mimeType = "text/plain")))
}
```

An added file whose name is taken gets a number, such as `notes (2).txt`, so nothing is replaced.
With the annotation plugin installed, `files()` also lists the file attachment annotations. The
package never opens a downloaded file. `content.name` has control characters removed but can still
hold path separators, so choose your own filename when you write the bytes to disk.

## Update metadata

Use the started `viewer` and open `document` in a suspend function. Load the current metadata
before reading the snapshot, then set the fields you want to change.

<!-- sample: DocumentStructure.kt#metadata -->
```kotlin
val metadata = viewer.metadata(document)
// Nothing reads the fields until you ask; the snapshot is null until then.
metadata.ensureLoaded()
println("title: ${metadata.snapshot()?.title}")
if (metadata.canUpdate()) {
    // Fields left out keep their values; `clear` removes fields.
    val updated = metadata.update(MetadataPatch(title = "Quarterly report", author = "Reporting team"))
    println("now: ${updated.title} by ${updated.author}")
}
```

Custom keys have calls of their own. In a suspend function, use the same `viewer` and `document`.

<!-- sample: DocumentStructure.kt#custom-metadata -->
```kotlin
val metadata = viewer.metadata(document)
metadata.ensureLoaded()
println(metadata.customSnapshot())
if (metadata.canUpdate()) {
    // null removes a key, and a key you leave out stays.
    metadata.updateCustom(mapOf("CaseNumber" to "2026-014", "DraftOf" to null))
}
```

A key is 1 to 127 printable ASCII characters with no leading slash. A standard name such as
`Title` is refused here: set it with `update`.

## Undo a change

Using the started `viewer` and open `document`, check whether you can undo, then subscribe
before you submit the undo. Use the event to tell whether it succeeded.

<!-- sample: DocumentStructure.kt#history -->
```kotlin
val history = viewer.history(document)
if (!history.canUndo()) return
coroutineScope {
    // undo returns once it's submitted, and an event says how it ended.
    // UNDISPATCHED subscribes before async returns, so the event can't come too early.
    val outcome = async(start = CoroutineStart.UNDISPATCHED) {
        // No event comes for a change the engine had already refused, so don't wait forever.
        withTimeoutOrNull(10.seconds) {
            history.observeEvents().firstOrNull { it is HistoryEventUndone || it is HistoryEventUndoFailed }
        }
    }
    history.undo()
    when (val event: HistoryEvent? = outcome.await()) {
        is HistoryEventUndone -> println("undid ${event.label.key}")
        is HistoryEventUndoFailed -> println("couldn't undo: ${event.error.message}")
        // The time ran out, or the document or viewer closed first and completed the flow.
        null -> println("no answer to the undo")
        else -> Unit
    }
}
```

`redo()` works the same way, after `canRedo()`. Its result arrives as `HistoryEventUndone` too, with
`redo` set to `true`.

With nothing to undo, `undo()` does nothing and no event arrives. The limit on how many steps the
history keeps is 100 by default, set with `updateSettings` and shared by every document in the
viewer.
