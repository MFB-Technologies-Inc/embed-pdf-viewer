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

That's all a `PageInfo` holds, plus the ref. `pages` reads no page content, so it's quick on a long document. The size is the page's
visible area, and `rotation` is 0, 90, 180 or 270 degrees clockwise. The labels a PDF
can give its pages, such as "iv" or "A-3", aren't available, so show the index plus one. Nor are
the page boxes, the user unit, the tab order and named pages.

The labels stay in a saved copy, for other apps to show. A label section stays with the page it starts at, and when that page is deleted it starts at the
next one. A page you move or insert takes the numbering of the section it lands in, and pages you put before all others join the first section.
Check the labels in another app if people use them.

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

`insertBlank` adds one page, or as many as `count` says, from 1 to 100. Without a `size`, a new page is as large as the page it goes
next to, before that page's rotation: the last page at the end, the first at the start. A4 is 595 by 842 points. Without a `placement` it goes
at the end. A `count` or a size out of range throws `invalid-input`.

Every edit needs `doc.pages.assemble`, which `canEdit()` asks about, and the engine refuses to
delete every page. An empty list throws `invalid-input`. So does one that repeats a page, except in
`duplicate`, which copies the page once for each time you name it.
`movePages` moves the pages as one block. Its placement is the start, the end,
or before or after another page. That page can't be one you're moving, or the call throws
`invalid-input`. A placement names its neighbor by ref, so it stays right when other pages move first. A ref the document doesn't have
throws `not-found`.

This moves a page one place later. `PageEditPlacementStart` and `PageEditPlacementEnd` take it to the front and the back:

<!-- sample: DocumentStructure.kt#move-later -->
```kotlin
val pages = viewer.pages(document).map { it.page }
// The page after this one. None when it's already last, or gone.
val next = pages.getOrNull(pages.indexOf(page) + 1)
if (page in pages && next != null) {
    viewer.pageEdit(document).movePages(listOf(page), PageEditPlacementAfter(next))
}
```

`extract` needs `doc.download`, which `canExtract()` asks about. Inserting pages from another open
document needs it on that document. `duplicate` doesn't, because its copies stay in the document.

After an edit, read `viewer.pages(document)` again. Every change of the list arrives as
`DocumentEventPagesChanged` on `viewer.observeDocumentEvents()`. The event doesn't say whether pages moved, turned, came or went, so compare
the new list with the old one. This page count follows it:

<!-- sample: DocumentStructure.kt#page-count -->
```kotlin
@Composable
fun PageCount(viewer: PdfViewer, document: DocumentInfo) {
    val count by produceState(0, document.id) {
        viewer.observeDocumentEvents()
            .filter { it is DocumentEventPagesChanged && it.documentId == document.id }
            .map { }
            .onStart { emit(Unit) } // the count as it is now
            .collect { value = viewer.pages(document).size }
    }
    Text("$count pages")
}
```

A turn, a move, a delete, a blank page and a duplicate can show in `pages` before the call returns, and go back if the engine refuses. The pages of
another PDF show only once the engine has them. Page edits are part of the next save. For what a Compose reader does
then, see [Change the pages of an open document](compose-reader.md#change-the-pages-of-an-open-document).

`rotate` turns a page from where it is, `CLOCKWISE`, `COUNTER_CLOCKWISE` or by `HALF`, so two quarter turns in a row add up. `setRotation` sets the
angle whatever it was. For the page on screen, call `edit.rotate(listOf(page), PageEditTurn.COUNTER_CLOCKWISE)` with the `page` from
`viewer.stage(document).currentPage()`. The packaged readers [don't show that turn](compose-reader.md#change-the-pages-of-an-open-document).

Annotations, links and form fields move and turn with their page. A deleted
page takes its annotations with it, but its form fields stay in the form, with their values. A bookmark to it stays in the outline and
[goes nowhere](#read-the-outlines-items).

> Important: A deleted page can still be in the saved file. An incremental save keeps the original bytes, and
> `SaveMode.REWRITE` keeps the page too when a form field on it, a bookmark, a link or a tag for screen readers
> still points at it.
> Its pictures can stay even when nothing points at the page. The viewer doesn't tell you. To share a PDF without
> some of its pages, [`extract`](#split-a-pdf) the ones to keep, and read there which pictures can still come along.

This suspend function arranges the pages picked in a page organizer:

<!-- sample: DocumentStructure.kt#arrange-pages -->
```kotlin
val edit = viewer.pageEdit(document)
// The selection is state your organizer's thumbnails can share. It changes no page.
edit.select(picked)
val pages = edit.selectedPages()
if (pages.isEmpty()) return
// Upright whatever they were. `rotate` turns them from where they are.
edit.setRotation(pages, PageEditRotation.NONE)
// With no placement, the copies go after the last page you named.
val copies = edit.duplicate(pages)
edit.movePages(copies.inserted, PageEditPlacementEnd)
```

`selectedPages()` lists the pages in the order you gave. The selection survives a move, a deleted page drops out of it, and
`select(emptyList())` clears it. No event reports it, so read it again on `viewer.observeStateRevisions()`.

Each of these edits is one step in the [history](#undo-a-change), however many pages it names, and
undoing a delete brings the pages back under the same refs, with their annotations. An undone move puts the pages back, and an undone insert
takes the new pages away. `extract` changes nothing, so it has no step. When an edit
throws a `PdfException`, the document is as it was before the call. A cancelled edit may still have
landed, so read the pages again before you repeat it. See [Cancellation](concepts.md#cancellation).

### Merge PDFs

Insert the other PDF's bytes, or pages of a document that's open in the same viewer:

<!-- sample: DocumentStructure.kt#merge -->
```kotlin
val edit = viewer.pageEdit(document)
// Every page of the other PDF, after the last one here.
edit.insert(appendix)
// Or some of them, by zero-based index in the other PDF, in front.
edit.insert(appendix, PageEditBytesOptions(pageIndexes = listOf(0u, 2u), placement = PageEditPlacementStart))

// Bytes that need a password can't be inserted. Open that PDF beside this one instead.
var opened: DocumentInfo? = null
try {
    // Not cancellable, so a tab that opened is always closed again.
    withContext(NonCancellable) { opened = viewer.open(protectedPdf, password = password, activate = false) }
    val other = opened
    if (other != null && other.status == DocumentStatus.READY) {
        edit.insert(viewer.pages(other).map { it.page }, source = other, placement = PageEditPlacementEnd)
    }
} finally {
    opened?.let { closeTab(viewer, it) }
}
```

`insert`, `insertBlank` and `duplicate` return the new pages in `inserted`, to go to them or select them. This puts several files after the page on
screen, in order, and goes to the first new page. It returns the names of the files that were refused, which
is all of them when the user may not change the pages:

<!-- sample: DocumentStructure.kt#insert-here -->
```kotlin
suspend fun insertHere(viewer: PdfViewer, document: DocumentInfo, files: Map<String, ByteArray>): List<String> {
    val stage = viewer.stage(document)
    val edit = viewer.pageEdit(document)
    if (!edit.canEdit()) return files.keys.toList() // the user may not change the pages
    var last = stage.currentPage()
    var first: PageRef? = null
    val refused = mutableListOf<String>()
    for ((name, bytes) in files) {
        try {
            val placement = last?.let { PageEditPlacementAfter(it) } ?: PageEditPlacementEnd
            val inserted = edit.insert(bytes, PageEditBytesOptions(placement = placement)).inserted
            first = first ?: inserted.firstOrNull()
            last = inserted.lastOrNull() ?: last
        } catch (e: PdfException) {
            refused += name // not a PDF, or it needs a password
        }
    }
    first?.let { stage.goToPage(it) }
    return refused
}
```

The pages bring their annotations and form fields. A field whose name is taken gets a number:
`name` becomes `name_2`. In a name with dots the first part gets it, so `address.city` becomes
`address_2.city`, and every other `address` field of the inserted pages becomes an `address_2` one too. Your
code has to look for the new name if it fills that field. A script on the inserted pages that looks the field up by its old name finds the
document's own field instead. Undoing the
insert removes those fields too. The same happens in `duplicate`, so a copied form page has fields
of its own and doesn't repeat what the user types on the first one.

Around a page's thumbnail in an organizer of yours, this modifier takes a PDF dragged from another app and puts its pages in front:

<!-- sample: DocumentStructure.kt#drop-pdf -->
```kotlin
@Composable
fun Modifier.takesPdfBefore(page: PageRef, viewer: PdfViewer, document: DocumentInfo): Modifier {
    val activity = LocalActivity.current
    val scope = rememberCoroutineScope()
    val target = remember(page, document.id, activity) {
        object : DragAndDropTarget {
            override fun onDrop(event: DragAndDropEvent): Boolean {
                val drop = event.toAndroidDragEvent()
                val uri = drop.clipData?.takeIf { it.itemCount > 0 }?.getItemAt(0)?.uri ?: return false
                val host = activity ?: return false
                // Another app's file can be read only until this is released.
                val access = host.requestDragAndDropPermissions(drop)
                scope.launch {
                    try {
                        val bytes = withContext(Dispatchers.IO) { host.contentResolver.openInputStream(uri)?.use { it.readBytes() } }
                        if (bytes != null) {
                            viewer.pageEdit(document).insert(bytes, PageEditBytesOptions(placement = PageEditPlacementBefore(page)))
                        }
                    } catch (e: IOException) {
                        Log.w("Organizer", "couldn't read the file", e)
                    } catch (e: SecurityException) {
                        Log.w("Organizer", "the other app gave no access", e)
                    } catch (e: PdfException) {
                        Log.w("Organizer", e.detail) // it needs a password, say
                    } finally {
                        access?.release()
                    }
                }
                return true
            }
        }
    }
    return dragAndDropTarget({ "application/pdf" in it.mimeTypes() }, target)
}
```

If the document has any [metadata](#update-metadata), custom keys included, both calls also set its `producer` to `PDFium`, and an undo doesn't put the old
value back. Read it first and write it again if your app needs it.

Protected bytes throw `permission-denied`, and `insert` takes no password, which is why the example
opens that PDF first. [`closeTab`](opening-and-saving.md#unlock-a-pdf) is in the opening guide.

> Important: The pages lose the other PDF's password. The merged file has the protection of the
> document you insert into, and none if that has none.

### Split a PDF

`extract` takes the pages you name and leaves the document alone. One call per page splits it. This
uses [`writeWhole`](opening-and-saving.md#save-a-pdf-or-just-its-edits) from the saving guide:

<!-- sample: DocumentStructure.kt#split -->
```kotlin
val edit = viewer.pageEdit(document)
if (!edit.canExtract()) return
for (page in viewer.pages(document)) {
    writeWhole(File(folder, "page-${page.index + 1u}.pdf"), edit.extract(listOf(page.page)))
}
```

An extract has the pages in the order you list them, with your unsaved edits. Each file has the fields and annotations of its own pages, and the
original's title. A field with boxes on several pages keeps only those on the extracted ones. Links between pages
can break without an error: one to a page that comes later in the same `extract`, `insert` or `duplicate` call, or that
isn't in the call, is usually lost. A link by name is lost in an `extract`. After an `insert` it can go to the wrong
page, and in a `duplicate` it goes to the original page, not to the copy. An extracted file's `creator` and `producer` are
`PDFium`.

> Important: The copy shows layers that are hidden in the original, such as an answer key or an old version
> of a drawing. The setting that hides them isn't copied. The same goes for pages you `insert`. The viewer has
> no call that tells you about layers, so look at the copy before you share it.

> Important: An extract can hold pictures from pages you left out. It happens when the pages of the PDF share one
> list of their pictures, which many PDF writers do. The same goes for a drawing that's stored like a picture, with the
> text in it. No page shows them, but someone who takes the file apart can get them out. No call tells
> you, and searching the file for the words doesn't prove they're gone: many PDFs store text as codes, or in pieces,
> that a search doesn't match.

> Important: The files have no password, even when `document` needs one to open. `extract` asks only
> for `doc.download`, and no permission flag in a PDF withholds that. Under the
> [default scope](permissions.md#what-the-pdf-allows), anyone who can open a protected PDF can
> extract its pages, also when it forbids copying. If yours has to stay protected, give the viewer a
> `scope` without `doc.download`, which stops saving too.

## Follow a bookmark

The outline is the document's bookmarks: a nested list of titles that each go to a place. Reading it needs `doc.open`.

Pass the started `viewer`, open `document`, and Android `context` to a suspend function with
the outline plugin installed. Activate an outline item to follow its destination. With a
[`ViewerUriOpener`](links-and-actions.md#open-every-address-in-one-place) set, a web address goes there by itself.

<!-- sample: DocumentStructure.kt#outline -->
```kotlin
val outline = viewer.outline(document)
// Nothing reads the outline until you ask.
outline.ensureLoaded()
printItems(outline, parent = null, depth = 0)

// Activating a bookmark goes to its page when the viewer has a stage.
// A web link comes back for the app to open, unless a ViewerUriOpener already has it.
val first = outline.children().firstOrNull() ?: return
val activation = outline.activate(first.itemRef)
// The PDF chose that address, so openLink checks its scheme first.
if (activation is LinkActivationUri) openLink(context, activation.uri)
```

`openLink` opens web, mail and phone links and refuses anything else. It's in
[Open links safely](links-and-actions.md#open-links-safely), with the reasons. With the link plugin, a reader
that shows the document gets the same outcome in its `onLinkActivation`. Leave the last line out then, or the
address opens twice.

With the `actions` plugin installed, that plugin runs a bookmark's action instead. `activate` returns
`LinkActivationDispatched`, and a web address goes to your
[UI handler](links-and-actions.md#handle-web-links-alerts-and-print).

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
`expandAll`. `collapseAll` folds the whole outline. `list()` returns every item in one call, collapsed ones too, a parent before its
children. `item(ref)` reads one, or `null` once it's gone, and `isExpanded(ref)` answers for one.

`status()` tells an empty outline, `READY`, from one that isn't read yet (`IDLE`, `LOADING`), may not be read (`FORBIDDEN`) or failed (`ERROR`).
`ensureLoaded()` tries again after a failure, and `refresh()` reads the outline again.

### Read the outline's items

| `OutlineItem` | Holds |
|---|---|
| `itemRef`, `parent` | Its ref, which stays the same wherever it moves, and its parent's. A `null` parent is the top level. |
| `title` | The text to show |
| `target` | Where it goes, or `null` |
| `action` | The actions it runs, or `null` |
| `open` | Whether the file asks for it to start expanded. Always `false` without children |
| `color`, `bold`, `italic` | How to draw the title. The color is `#rrggbb`, or `null` for none: use your theme's text color. |

A `target` of `PageLinkTargetGoto` goes to a page, also for a bookmark that names a destination: you read the place the name points at. The others
are `PageLinkTargetUri`, `PageLinkTargetNamed`, `PageLinkTargetGotoRemote` (another file), `PageLinkTargetLaunch` (a program) and
`PageLinkTargetJavascript`. A bookmark that only names a place has a `target` and a `null` `action`. `PageLinkTargetUnsupported` is one the engine
can't follow, and a bookmark whose page was deleted reads that way, so use it to gray out dead
bookmarks.

This lists the bookmarks with their page numbers, and only those that hold a word. `OutlinePanel` has no such filter:

<!-- sample: DocumentStructure.kt#outline-filter -->
```kotlin
/** Each bookmark whose title holds [word], with the number of the page it goes to, if it goes to one. */
suspend fun findBookmarks(viewer: PdfViewer, document: DocumentInfo, word: String): List<Pair<OutlineItem, Int?>> {
    val outline = viewer.outline(document)
    outline.ensureLoaded()
    return outline.list().filter { it.title.contains(word, ignoreCase = true) }.map { item ->
        val page = when (val place = (item.target as? PageLinkTargetGoto)?.destination) {
            is PageDestinationXyz -> place.page
            is PageDestinationFit -> place.page
            is PageDestinationFitH -> place.page
            is PageDestinationFitV -> place.page
            is PageDestinationFitR -> place.page
            is PageDestinationFitB -> place.page
            is PageDestinationFitBh -> place.page
            is PageDestinationFitBv -> place.page
            null -> null
        }
        item to page?.let { viewer.index(it, document) + 1 }
    }
}
```

`open` belongs to the file, and what's expanded on screen belongs to the session. The first load
expands the items marked `open`. After that `expand`, `collapse` and `toggle` change only the view,
and `update` with `open` changes only the file.

To mark where the reader is, ask for the current item again whenever the page changes:

<!-- sample: DocumentStructure.kt#outline-current -->
```kotlin
val outline = viewer.outline(document)
outline.ensureLoaded()
// The last bookmark at or above the top of the view. Null without a stage.
val current = outline.currentItem() ?: return
// Opens the items above it, so its row is there to highlight.
outline.reveal(current)
for (row in outline.rows()) {
    val marker = if (row.item.itemRef == current) ">" else " "
    println("$marker ${"  ".repeat(row.depth.toInt())}${row.item.title}")
}
```

`select` and `selectedItems()` hold the rows the user picked, for a delete button say.
`isIncomplete()` is true when part of the outline couldn't be read: it loops back on itself, holds
more than 50,000 items or nests deeper than 128 levels. You can still use and edit the part that
was read. An entry the file doesn't store as an object of its own is left out, with the items under it, whatever `isIncomplete()` says.

### Edit the outline

Editing needs `doc.outline.modify`. A change shows in `rows()` at once, before the engine has written it. In a suspend function, use a started `viewer` with the stage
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

A bookmark you make or change can go to three kinds of `target`:

| Target | Goes to |
|---|---|
| `PageLinkTargetGoto(destination)` | A place in this document. The [destinations](annotation-types.md#links) are those of a link |
| `PageLinkTargetUri("https://example.com")` | A web address |
| `PageLinkTargetNamed("NextPage")` | `NextPage`, `PrevPage`, `FirstPage` or `LastPage`. Another name throws |

The other kinds of `PageLinkTarget` are for reading, and writing one throws `invalid-input`. So does a title of more than
32,767 characters.

An update leaves action data the engine doesn't understand on the item. To make a bookmark with no
destination, set `clearTarget`, and to take one away, update with `clear = listOf(OutlinePatchKey.TARGET)`. `move` and `delete` take several items
at once. `currentViewTarget()` is the place on screen as a `target`, for a "Point here" button on an existing bookmark. It's `null` without a stage.

With no title, a new bookmark takes the selected text, or "Untitled" in the viewer's language. `create(input, OutlineCreateOptions(select = true))`
selects it and expands the items above it, so your list can open its name for editing. `open` in an update only holds for an item with children: to have
a new chapter start open, add its items first.

A new bookmark goes last in its parent unless you give a `position`: `OutlinePositionStart`, `OutlinePositionEnd`, `OutlinePositionBefore(ref)` or
`OutlinePositionAfter(ref)`. A parent or neighbor the outline doesn't have throws `not-found`.

<!-- sample: DocumentStructure.kt#outline-arrange -->
```kotlin
val outline = viewer.outline(document)
outline.ensureLoaded()
if (!outline.canEdit()) return
val firstPage = viewer.page(index = 0, document = document) ?: return
// `clearTarget` makes a heading that goes nowhere.
val chapter = outline.create(OutlineItemInput(title = "Chapter 1", clearTarget = true, position = OutlinePositionStart))
val section = outline.create(
    OutlineItemInput(
        title = "Summary",
        parent = chapter.itemRef,
        target = PageLinkTargetGoto(PageDestinationFit(firstPage.page)),
    ),
)
// To the top level, right after the chapter. A null parent is the top level.
outline.move(listOf(section.itemRef), parent = null, position = OutlinePositionAfter(chapter.itemRef))
// Takes everything under it too. One undo brings it all back.
outline.delete(listOf(chapter.itemRef))
```

`move` puts the items in the order you list them, each with everything under it. It throws `invalid-input` if you'd put an item under itself or
under one of its own items, name an item twice, name an item together with one under it, or place it beside one that moves. Create, update,
move and delete are each one step to undo. An undone delete brings the same items back, under the same refs and in the same place.

`create` returns only the new item, and `move` nothing. An `OutlineEventChanged` names the items but not their order either, so read `rows()` or
`children(parent)` again.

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

An added file whose name is taken gets a number, such as `notes (2).txt`, so nothing is replaced. `add` returns the new files with the names they
got. A source also takes a `description`. Without a `mimeType` the file has none, because `add` doesn't guess. The engine records the size, the checksum
and the time.
With the annotation plugin installed, `files()` also lists the file attachment annotations. The
package never opens a downloaded file. `content.name` has control characters removed but can still
hold path separators, so choose your own filename when you write the bytes to disk.

> Important: An attached file can be harmful, whatever its name and MIME type say. Save it, and open it only when
> the user asks for that.

`AttachedFile.name` is the name as the PDF stores it, hidden and direction-changing characters
included. Those can make `gpj.exe` read as something else, so clean a name before you show it:

<!-- sample: DocumentStructure.kt#clean-name -->
```kotlin
/** An attached file's name for your list, without the characters that can disguise it. */
fun cleanName(name: String): String =
    name.replace(Regex("[\\p{Cc}\\u061C\\u200E\\u200F\\u202A-\\u202E\\u2066-\\u2069]"), "")
        .trim()
        .ifEmpty { "attachment" }
```

These two buttons need `embedpdf-compose` and an [`AttachmentModel`](compose-reader.md) whose `run()` is running. The
first saves a file where the user chooses. The second attaches the files they pick, each with the name and type its
provider gives:

<!-- sample: DocumentStructure.kt#attachment-buttons -->
```kotlin
@Composable
fun SaveFileButton(model: AttachmentModel, file: AttachedFile) {
    val scope = rememberCoroutineScope()
    val resolver = LocalContext.current.contentResolver
    val picker = rememberLauncherForActivityResult(AttachmentExportDocument.contract()) { uri ->
        if (uri != null) {
            scope.launch {
                // Null when the download failed. `model.error` says why.
                val content = model.download(file) ?: return@launch
                try {
                    AttachmentExportDocument.write(content.data, uri, resolver)
                } catch (e: IOException) {
                    model.fileOperationFailed(e)
                }
            }
        }
    }
    val canDownload by model.canDownload.collectAsState()
    // The PDF chose the name, so it can hold slashes. The user can still change it in the picker.
    Button(onClick = { picker.launch(cleanName(file.name).replace(Regex("[/\\\\]"), "_")) }, enabled = canDownload) {
        Text("Save a copy")
    }
}

@Composable
fun AttachFilesButton(model: AttachmentModel) {
    val scope = rememberCoroutineScope()
    val resolver = LocalContext.current.contentResolver
    val picker = rememberLauncherForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { uris ->
        if (uris.isNotEmpty()) scope.launch { model.importFiles(uris, resolver) }
    }
    val canAdd by model.canAdd.collectAsState()
    Button(onClick = { picker.launch(arrayOf("*/*")) }, enabled = canAdd) { Text("Attach files") }
}
```

`importFiles` fills in the type from the resolver or the file's extension. Without the model, read the name and the type through the
`ContentResolver` yourself and pass them to `add`. `AttachmentPanel` takes no dropped files: put a drop target around it, as
[for a PDF](#merge-pdfs), and pass the bytes to `add`.

### Read the file list

| `AttachedFile` | Holds |
|---|---|
| `id` | What `file(id)` takes |
| `home` | `AttachmentHomeDocument`, or `AttachmentHomePage` for a file on a page |
| `name`, `description`, `mimeType` | As the PDF gives them. The last two can be `null`. |
| `sizeBytes`, `md5` | What the PDF claims, or `null` |
| `createdAt`, `modifiedAt` | [ISO 8601 text](#dates), or `null` |

Listing needs only `doc.open` and doesn't read the files themselves, so it's quick whatever their size. `sizeBytes` can be wrong, and a small file can
unpack to gigabytes, so don't decide by it whether a download is safe.

To name a file in a call, keep the `AttachedFile` or its `id`, not its `name`, which can differ from the name the PDF lists it under. That listed name
is the `key` in its `AttachmentHomeDocument`. Store it to find the file again after a save, once `ensureLoaded()` is done:
`files().firstOrNull { it.home == AttachmentHomeDocument(AttachmentRef(key)) }`.

`status()` tells a document without files from one that's still loading or failed, though not for files on pages. `refresh()` reads the document's
list again. An added or removed file shows in `files()` at once. `isPending(file)` is `true` until the engine has written it, for a progress mark on
its row, and also while a file on a page has a change of its annotation under way.

The document's own files come first, in the order the PDF lists them, then the files on pages. Sort them
yourself to show them by name, and expect names to repeat in a PDF another app made.

`select(files)` remembers which rows the user picked, and `selectedFiles()` returns them, for a delete button
say. It replaces the selection before it, changes nothing in the PDF, and an empty list clears it.

A file on a page is a
file attachment annotation, with an icon where it sits. [Annotation types](annotation-types.md)
covers adding one.

Adding and removing the document's files needs `doc.attachments.modify`, and downloading any file
needs `doc.download`. Removing a file on a page needs the permission to delete that annotation. A
file larger than 256 MiB once unpacked can't be downloaded: the call throws `invalid-input`.

### Remove a file

<!-- sample: DocumentStructure.kt#attachment-remove -->
```kotlin
val attachments = viewer.attachments(document)
attachments.ensureLoaded()
val file = attachments.files().firstOrNull { it.name == name } ?: return
// Scrolls to a file that sits on a page and selects it. Does nothing for one of the document's.
attachments.reveal(file)
// Asks about this file: one on a page is an annotation, with a permission of its own.
if (attachments.canRemove(file)) attachments.remove(file)
```

Adding is one step to undo, for all the files in the call, and so is a removal. Undoing a removal brings the file back with its bytes, description
and dates.

> Important: A removed file is still inside an incremental save, where someone can recover it. `SaveMode.REWRITE`
> drops it, unless something else in the PDF points at it: an e-invoice or a PDF/A-3 file can list it a
> second time, and a PDF tagged for screen readers can keep a file that was on a page. It's safer to share an
> [`extract`](#split-a-pdf) of all the pages, which leaves out the document's own files and the bookmarks. A
> file that a page, an annotation or a picture lists itself, as PDF/A-3 allows, still comes along, and no call
> here shows it. Check the copy with another tool if the file was confidential. A signed document refuses a
> rewrite.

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

A `DocumentMetadata` has `title`, `author`, `subject`, `keywords`, `creator` (the app the document
was written in), `producer` (the software that made the PDF), `createdAt`, `modifiedAt` and
`trapped`. A field the PDF doesn't have is `null`, except `trapped`, which is then unknown. `keywords` is one string, often with commas between the
words. To add one, build the new value from the snapshot, such as `keywords = "${old.keywords}, approved"`. `trapped` is a setting for print shops,
`TRUE`, `FALSE` or `UNKNOWN`. Reading needs `doc.open`. Changing any of them needs
`doc.metadata.modify`, which `canUpdate()` asks about.

`status()` is `IDLE`, `LOADING`, `READY`, `FORBIDDEN` or `ERROR`, for a loading or an error text, and `customStatus()` says the same for the
[custom keys](#custom-keys). `refresh()` and `refreshCustom()` read them from the document again.

An empty string is a value: `title = ""` leaves an empty title in the PDF. To remove a field, name it in `clear`. If a text
box in your app edits the title, turn empty text into a `clear`. A custom key works the same way, with `null` to remove it.

<!-- sample: DocumentStructure.kt#title-field -->
```kotlin
@Composable
fun TitleField(metadata: MetadataCapability) {
    val scope = rememberCoroutineScope()
    var title by remember(metadata) { mutableStateOf("") }
    var canUpdate by remember(metadata) { mutableStateOf(false) }
    var error by remember(metadata) { mutableStateOf<String?>(null) }
    LaunchedEffect(metadata) {
        try {
            metadata.ensureLoaded()
            title = metadata.snapshot()?.title.orEmpty()
            canUpdate = metadata.canUpdate()
        } catch (e: PdfException) {
            error = "The title couldn't be read."
        }
    }
    TextField(
        value = title,
        onValueChange = { title = it },
        enabled = canUpdate,
        singleLine = true,
        label = { Text("Title") },
        supportingText = { error?.let { Text(it) } },
        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
        keyboardActions = KeyboardActions(onDone = {
            scope.launch {
                error = try {
                    metadata.update(
                        if (title.isEmpty()) MetadataPatch(clear = listOf(MetadataField.TITLE)) else MetadataPatch(title = title),
                    )
                    null
                } catch (e: PdfException) {
                    "The title wasn't changed."
                }
            }
        }),
    )
}
```

A metadata change, custom keys included, isn't in the undo history: `undo()` takes back the edit before
it. Keep the old values if you want to offer an undo.

If the PDF also keeps this data in an XMP packet, an update changes both, so they don't disagree. A
PDF without a packet doesn't get one, and a damaged packet is left as it is, without an error.

| Field | XMP property |
|---|---|
| `title` | `dc:title` |
| `author` | `dc:creator` |
| `subject` | `dc:description` |
| `keywords` | `pdf:Keywords`, and a `dc:subject` list that's already there |
| `creator` | `xmp:CreatorTool` |
| `producer` | `pdf:Producer` |
| `createdAt`, `modifiedAt` | `xmp:CreateDate`, `xmp:ModifyDate` |
| `trapped` | `pdf:Trapped` |

A field you set is added to a packet that lacks it, because PDF/A asks for matching copies. Reads come from the document information only: a value that's
only in the packet reads as `null`, and naming it in `clear` still removes it there.

> Important: The old values stay readable in an incremental save. To take an author's name out of this field for
> good, clear it and save with `SaveMode.REWRITE`. That doesn't make a file anonymous. Everything else in the XMP
> packet stays, also after a rewrite, and an editing history in it can still name people and apps. A damaged packet
> keeps the old author too.

### Dates

`createdAt` and `modifiedAt` are ISO 8601 strings, not date objects. They carry the offset the PDF
gives, and none if it gives none, so parse them with a fallback for a time without a zone. A
malformed date in a patch throws a `PdfException`.

Nothing updates `modifiedAt` for you. Set it before a save if your readers rely on it:

<!-- sample: DocumentStructure.kt#metadata-date -->
```kotlin
val metadata = viewer.metadata(document)
if (!metadata.canUpdate()) return null
// ISO 8601, in whole seconds, such as 2026-03-01T09:30:00+01:00.
val now = SimpleDateFormat("yyyy-MM-dd'T'HH:mm:ssXXX", Locale.ROOT).format(Date())
metadata.update(MetadataPatch(modifiedAt = now, clear = listOf(MetadataField.SUBJECT)))
return viewer.save(document)
```

### Custom keys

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

A custom key the XMP packet already has changes there too. A new one goes only in the document
information, not the packet.

A key is 1 to 127 printable ASCII characters with no leading slash. A standard name such as
`Title` is refused here: set it with `update`. One bad key makes the whole call throw `invalid-input`, which names the key in `detail`, and nothing is
written. `updateCustom` returns all the custom keys as they are after the change.

`customSnapshot()` is `null` until `ensureLoaded()` is done. It holds the keys other apps added too, and PDF apps show all of them as custom properties
of the document, so put nothing private in them.

## Follow changes

The outline, attachments and metadata each report changes, whether from your code, the user or an
undo. [Sync](sync.md) carries only annotations, so another person's change doesn't arrive here. Start this before the first edit, with the three capabilities. Then
call `ensureLoaded()` on all three. Until they're loaded, the outline and the attachments report no
changes, and the first metadata event lists every field as changed.

<!-- sample: DocumentStructure.kt#structure-events -->
```kotlin
val following = launch {
    launch {
        outline.observeEvents().collect { event ->
            when (event) {
                is OutlineEventChanged -> println("${event.kind}: ${event.items.size} bookmarks")
                is OutlineEventResynced -> println("the outline was read again")
            }
        }
    }
    launch {
        attachments.observeEvents().collect { event ->
            when (event) {
                is AttachmentEventChanged -> println("${event.kind}: ${event.files.map { it.name }}")
                is AttachmentEventResynced -> println("${event.files.size} files")
            }
        }
    }
    launch {
        metadata.observeEvents().collect { event ->
            when (event) {
                is MetadataEventUpdated -> println("changed: ${event.event.changedKeys}")
                is MetadataEventCustomUpdated -> println("a custom key changed")
                is MetadataEventResynced, is MetadataEventCustomResynced -> println("the metadata was read again")
            }
        }
    }
}
```

A bookmark or file event's `kind` is `created`, `deleted` or `restored`, and a bookmark's can also be
`updated` or `moved`. For a deletion, `items` has the deleted bookmark first and then the ones under it, and `files` holds the files as they were, so
you can still name them. In a metadata event, `event` also has the fields after and before the change, in `metadata` and `previous`, and for custom keys
in `custom` and `previous`. A resync carries the whole list, so replace what you show. A file on a page
doesn't report here, because it's an annotation: follow the annotation events for those.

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

### What one step holds

Undo covers what people do by hand too: drawing, moving, restyling, deleting, copying and commenting, one step for each gesture. Most calls are
one step, also when they take a list. These make one step for each annotation instead:
placing a stamp on several pages, `markMatches`, `unmark` and `clearPending`, and `createFromSelection`
or `markSelection` over several pages. Some calls that find nothing to change add none, such as a reset of fields already at their defaults.
These add no step, so `undo()` takes back the edit before them: a metadata change, `setButtonImage`,
`addValidationInfo`, and an annotation call, an annotation import or a form import with `history` off. You
can't group several calls into one step, or make a set of them succeed or fail together. Nor can you take back one earlier change by itself: `undo()` takes
the newest step.

Undoing a deletion brings an annotation back as it was: the same ref, the same place in the order in the file, its replies, popup and author. Until you call
`annotations.refresh()`, `list()` treats it as the one in front.

If a part of a step has changed since, by another user's synced edit for example, the undo leaves
that part alone and `HistoryEventUndone.skipped` counts it. It's only a count, so tell the user when it isn't 0, and read the document again. The
undo compares values: a field that was changed and set back counts as unchanged. If nobody touched the objects since, exact copies come back.

| Undoing | What it leaves alone |
|---|---|
| A change to an annotation or a field | The values that changed since, and an annotation or field that's gone |
| A new annotation or field | One that somebody changed, or replied to, since |
| A deleted note | Its popup comes back linked to the note, or not at all |
| A change to a field's scripts | All of them, if one changed since |
| A deleted form field | It stays deleted while another field has its name, or a name above or under it |
| An added or removed file | It stays as it is when another file has its name by now |
| New pages | A page somebody annotated or turned since, and the last page left |
| A page move | A page that moved again since, or whose old neighbor is gone. The others go back after the page they followed |
| A rotation | Pages that no longer have that rotation |
| A change of order | Annotations that moved again. The others go back beside their old neighbors |

There's no way to make an edit
conditional on nobody having changed the thing first, and no operation id for sending the same edit
twice safely. After an error, read the document again before you repeat a call.

An edit that arrives through [sync](sync.md) adds no step, so nobody can undo someone else's work here.

Undoing is checked like any edit, against what the user may do now. It needs the permission the edit
needed, except that undoing a new annotation takes the permission to delete it. Undoing an import that restored the authors takes
`doc.annotate.modify` and `doc.annotate.import` instead.

### When undo ends

Closing the document ends its history. A save doesn't. These also clear it, earlier steps included,
and can't be undone themselves: [applying redactions](annotations.md#redact-content), completing a
signature and repairing a form. Edits made after one of them can be undone as usual.

The oldest steps go first when a document passes the limit, and also when the data the engine keeps
for its undo passes 64 MiB. The engine also keeps at most 4,096 changes, so a higher limit has no effect past that. `HistoryEventUndoFailed` has a `reason`: `UNAVAILABLE` means the step
and the ones before it are gone, and `REFUSED` means it's still there and you can try again. When a
step has several parts, the refused ones stay, and the others may already have been undone.