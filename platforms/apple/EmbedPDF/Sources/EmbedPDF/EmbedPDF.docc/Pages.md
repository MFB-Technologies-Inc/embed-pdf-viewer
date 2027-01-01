# Pages

List a document's pages, rearrange them, merge and split PDFs, and know what goes with a page when
you delete or copy it.

> Important: Before you copy pages, check what you can share. A duplicate, merge or extract
> can show every layer, including an answer key, an older drawing or a watermark the source
> hides. The setting that hides it doesn't travel with the page. Inspect the result.
>
> Leaving a page out of a merge or extract doesn't remove all its data. Pictures, drawings and
> words can travel as shared resources. A field with no box on the copied pages normally stays
> behind, but a button, link or signature can refer to that field or an annotation and bring
> along what someone typed. You may see none of it in the result. For confidential material,
> share only reviewed pictures of the pages you keep. In <doc:Redaction>, use the step that
> creates a PDF and draws a picture of each page. Limit the loop to the pages you want.
> The earlier steps require redaction marks.

> Warning: Deleting a page can leave its contents and form values in the PDF, even after
> a rewrite. If they must stay private, share only reviewed pictures of the remaining pages.

Here `data` holds the bytes of a PDF you've read from a file or the network. For a locked
document, unlock it first and use the ready document (<doc:OpeningAndSaving>).

@Snippet(path: "EmbedPDF/Snippets/Pages/EditPages")

## List pages

``PDFViewer/pages(of:)`` returns a ``PageInfo`` for every page, in display order. It needs no
plugin. Each has the `page`, a ``PageRef`` that stays the same when pages move, and the `index`,
which changes. Keep the ref with its document. Two PDFs can use the same object number for
different pages. If you move page 5 to the front, its `index` changes from 4 to 0. Looking up
index 4 again gives you a different page. Listing reads no page content.
`width` and `height` are the size of the visible area (the crop box) in points,
before `rotation` turns it. <doc:Concepts> has the coordinates.

``PDFViewer/index(of:in:)`` is where one page is now, or -1 when it's gone. ``PDFViewer/pageRevision(in:)`` goes up
with each page edit. Compare it with the last value you saw. You get -1 if the document is no longer open.

That's all there is. The package doesn't give you page labels (`iv`, `A-3`), the media, crop, bleed,
trim and art boxes, `UserUnit`, a page's tab order, or named pages. Number pages by `index + 1`.

Page edits do carry the labels in the file along, for other apps to show. Each section stays
with its first page or starts at the next one if you delete that page. Delete the whole section
and its numbering goes too. A moved or inserted page takes the numbering where it lands,
including the first section's at the front.
Undo restores the old sections if their definitions haven't changed since the edit.

## Edit pages

``PageEditCapability`` needs `pageEdit()` in the viewer's configuration. Identify pages in an open
document by ref. Each edit is one undo step (<doc:UndoAndRedo>).

| Call | What it does | Needs |
|---|---|---|
| ``PageEditCapability/rotate(_:by:)`` | turns each page from its own rotation | `doc.pages.assemble` |
| ``PageEditCapability/setRotation(_:of:)`` | gives every page the same absolute rotation | `doc.pages.assemble` |
| ``PageEditCapability/movePages(_:to:)`` | moves the pages as one block, in the order you list them | `doc.pages.assemble` |
| ``PageEditCapability/deletePages(_:)`` | deletes the pages | `doc.pages.assemble` |
| ``PageEditCapability/insertBlank(_:)`` | adds 1 to 100 blank pages | `doc.pages.assemble` |
| ``PageEditCapability/insert(contentsOf:options:)`` | adds pages from a PDF's bytes | `doc.pages.assemble` |
| ``PageEditCapability/insert(_:from:at:)`` | adds pages from another open document | `doc.pages.assemble` here, `doc.download` there |
| ``PageEditCapability/duplicate(_:at:)`` | copies pages in the order you pass them | `doc.pages.assemble` |
| ``PageEditCapability/extract(_:)`` | returns the pages as a new PDF | `doc.download` |

Ask with ``PageEditCapability/canEdit()`` and ``PageEditCapability/canExtract()`` before you show a
button. A refused call throws ``PDFError/Code/permissionDenied``. A certified document can forbid
page edits whatever scope you gave. For an insert from another open document, also check
``PDFViewer/canDownload(_:)`` on the source. Open both documents in the same ``PDFViewer``.

These rotations are written into the file. To turn only what's on screen, turn the stage's view
instead (<doc:ViewingPages>), and keep the two on different buttons. A relative turn is
`.clockwise`, `.counterClockwise` or `.half`.
For `setRotation(_:of:)`, use `.none` (0°), `.clockwise90`, `.clockwise180` or `.clockwise270`.

These actions turn the current page, move a page one place or insert a PDF after the current
page and go there. The current page comes from the stage plugin. Before inserting,
check that you may copy the pages. Only the destination's password protects them.

@Snippet(path: "EmbedPDF/Snippets/Pages/PageActions")

### Where pages go

A ``PageEditPlacement`` is `.start`, `.end`, `.before(page:)` or `.after(page:)`, never an index, so
it stays right when other pages move first. Moving next to a page in the same move throws
``PDFError/Code/invalidInput``.
Inserts go to the end when you don't say, and duplicates right after the last page you copied.

A blank page takes its neighbor's unrotated size. In a document with no pages, the default
is Letter. To choose a `size`, pass dimensions in points. Letter is 612 by 792 and A4 is
595 by 842. Both dimensions must be positive and finite. Zero, negative values, infinity
and NaN give `invalidInput`. Omit `count` to insert one page.

### When an edit is refused

A refused edit changes nothing and isn't an undo step. An empty list, a page listed twice in a
rotate, move, delete, extract or an insert from another document, a blank page count outside 1 to 100, or deleting every page throws
``PDFError/Code/invalidInput``. A page the document doesn't have throws ``PDFError/Code/notFound``.

Rotations, moves, deletions, blank pages and duplicates show before the engine confirms them. If it
then refuses, the call throws and the page list goes back. Pages from another PDF or document show only once the call returns. Quick edits
add up: a second quarter turn made before the first has returned makes a half turn. Cancelling the task skips an edit that
hasn't started; one that has started lands.

## Merge PDFs

> Warning: Inserted pages lose the source's password. The merged PDF has only the destination's
> protection. If it has none, anyone with the file can read those pages. Check that you may copy
> them before inserting bytes. A PDF that opens without a password can go in even if its flags
> forbid copying.

A merge leaves the source's outline and document attachment list behind. A copied page can
still bring along a file it refers to, even one listed as a document attachment.

Here `others` holds the PDFs to append. The example saves the successful inserts to a new
`output` URL, even if it skips a file.

@Snippet(path: "EmbedPDF/Snippets/Pages/MergeFiles")

``PageEditBytesOptions`` takes `pageIndexes`, zero-based, to insert only some pages, each once, and
a `placement`. The call returns the new pages' refs as `inserted`, so you can select them or scroll
to them.

If opening the PDF requires a password, inserting its bytes throws
``PDFError/Code/permissionDenied``. Open the source with its password in the same
``PDFViewer`` as the destination. Two viewers can use the same document ID for different
PDFs. Pass the source's ready ``DocumentInfo`` and its own page refs to
``PageEditCapability/insert(_:from:at:)``.

## Split a PDF

> Warning: An extract has no password. With the default scope, anyone who can open the PDF
> can extract pages even when the PDF forbids copying. To prevent extraction in this viewer,
> set ``ViewerConfigBuilder/scope(_:)`` to a list that doesn't grant `doc.download`. That also
> prevents saving (<doc:Permissions>).
>
> An extract has no outline or document attachment list. It can still contain files the copied
> pages refer to, including page attachments. Hidden layers can become visible. A signature
> copied with its page no longer validates and can prevent a rewrite.
>
> Of the source metadata, only the title carries over. The new PDF has `PDFium` for `creator`
> and `producer` and a new creation date. To remove the title, open the extract with the metadata
> plugin, call ``MetadataCapability/update(_:)`` with `MetadataPatch(clear: [.title])` and save
> with `.rewrite`.
> If the update or rewrite fails, keep the extract private. An incremental save retains the
> old title. For confidential material, share only reviewed pictures of the pages (<doc:Redaction>).

An extract includes annotations and unsaved edits, as a duplicate does. It leaves the source
unchanged and returns the entire new PDF in memory. To write one file per page, use a writable
`folder`. If a write fails or you cancel, files already written stay there.

@Snippet(path: "EmbedPDF/Snippets/Pages/SplitIntoFiles")

For one PDF, `extract(_:)` uses the order you pass. `selectedPages()` gives you selection order.
To keep document order instead, filter the current page list by the selected refs. Pause edits
and selection changes during the export so the order and contents match what the reader chose.

@Snippet(path: "EmbedPDF/Snippets/Pages/ExtractSelection")

## What goes with a page

Annotations go where their page goes. Copying a page copies them, deleting it deletes them, and
undoing the deletion brings both back under the same ``PageRef``. Annotations, links and form fields also turn and move with the page, so
you never place them again.

What undo puts back depends on intervening edits (<doc:UndoAndRedo>).

| Edit | What undo does |
|---|---|
| Delete | Restores the page after its former predecessor, or first if that page is gone. |
| Move | Returns each page to its old place unless its former predecessor is gone or the page immediately before it has changed. Moving it again or inserting a page just before it can change that neighbor. |
| Rotate | Turns back only pages that still have the rotation the edit set. |
| Insert or duplicate | Removes unchanged new pages and their fields unless that would leave no pages. Redo brings them back. |

Form fields come along with a copied page, with their values. A name the document already uses is
kept apart: duplicate a page with a field called `notes`, or insert the same form twice, and the
copy is `notes_2`. In a name with dots the first part gets the number: `address.city` becomes `address_2.city`. A field with boxes on several
pages comes along with only the boxes on the pages you copy.

Listing a page twice in a duplicate makes two pages. Their boxes can still share a field and
its value. For independently fillable copies, duplicate the original page in separate calls.
Each call keeps its field names apart from names already in the document. A script that looks
up the original name still finds the original field.

A web link still works on a copied page. A link to a page works only when it leads to its own page or to one copied
earlier in the same call, and then it points to the copy. So when a contents page comes first, the "back to
contents" links work and the contents page's own links lead nowhere. A duplicate breaks them too, although the pages
they went to are in the document.
A link to a named place depends on the call:

| Copied with | A link to a named place |
|---|---|
| `duplicate` | goes to the place in the original pages, not in the copy |
| `insert` | goes to this document's place of that name, if it has one, which can be the wrong page. Otherwise it's broken |
| `extract` | is broken |

A broken link stays on the page and does nothing, and no call throws for it. Look for `{"kind":"unsupported"}` in the
`targetJson` of ``LinkCapability/links(on:)``. That finds most of them, but some broken links aren't in the list at all.

An insert or a duplicate also changes the document's `producer` to `PDFium`, if the document has any metadata. No
event tells you, a snapshot you loaded before still shows the old value, and an undo doesn't put it back. To keep it,
read it with ``MetadataCapability`` before the edit and write it back with `MetadataPatch(producer:)`.

Deleting a page leaves its form fields and their values in the form. A field with boxes on
other pages still shows there. Check those pages before deleting the field, since that removes
all its boxes. Bookmarks to the deleted page stay but stop working (<doc:Outline>).

> Warning: An `.incremental` save keeps the original PDF, including pages you deleted from it.
> A `.rewrite` can also keep an original page's content when an outline item, link, named
> destination, form field or accessibility tag still points to it. A shared picture or drawing
> can survive even when nothing points to the page. When a page has to be gone, share rendered
> pictures of the pages you keep. Use the PDF drawing loop in <doc:Redaction> and review
> the pictures before sharing them.

## Select pages

``PageEditCapability/select(_:)`` and ``PageEditCapability/selectedPages()`` hold a selection for a
page organizer. It's yours to show and to act on. Because it holds refs, it names the same pages
after a move, and a deleted page drops out. They come back in the order you passed them, each once, and `select([])` clears it. There's no
event for it, so read it again on ``PDFViewer/observeStateRevisions()``:

```swift
try await pageEdit.select([page])
let selected = try await pageEdit.selectedPages()
if !selected.isEmpty { _ = try await pageEdit.rotate(selected, by: .clockwise) }
```

Install `.pageEdit().render(RenderConfig())` for this organizer. Put the next four examples together
in one Swift file. The first draws the grid, the second confirms deletion, the third follows page
changes and the fourth handles taps and drops.

Keep one `PageEdits(viewer: viewer, document: document)` with each open document until
its operation finishes. The grid starts fresh when the viewer or document changes.
It shows the page count and selects with a tap. Before deleting, show every selected page number,
including pages outside the visible grid, and ask for confirmation. Pause other edits during
review and deletion.

Drag a page onto another in the same grid to place it before that page. Dragging a selected page
moves the selection. Drop a PDF on a page to insert it before that page, or drop below the grid to
put pages last.

@Snippet(path: "EmbedPDF/Snippets/Pages/PageOrganizer", slice: "grid")

A thumbnail can fail to load. The review sheet lists page numbers even when an image is missing.
Check the page order and selection again before deleting.

@Snippet(path: "EmbedPDF/Snippets/Pages/PageOrganizer", slice: "review")

Read the pages when the view appears and after each page edit. Check thumbnail permission
before creating the model.

@Snippet(path: "EmbedPDF/Snippets/Pages/PageOrganizer", slice: "read")

Give each grid its own drag identifier so a page dragged from another grid can't move a page here.
After an edit succeeds or fails, read the selection again.

@Snippet(path: "EmbedPDF/Snippets/Pages/PageOrganizer", slice: "edit")

For Shift-click, keep the last clicked page's ref. Find both ends in the current page list and
pass the inclusive range to `select(_:)`. If the anchor is gone, start a new range. Command-click
toggles one page.

For a keyboard, use arrows to select, Shift with an arrow to extend the range, Space to toggle
and Command-A to select all. Map Option with an arrow to a move of one place and Delete to
``PageEditCapability/deletePages(_:)``.

## Follow the change

Each edit returns the page list. Elsewhere, read ``PDFViewer/pages(of:)`` again
when ``PDFViewer/documentEvents`` delivers `.pagesChanged`; ``PageEditCapability`` has no events of
its own.

A `PDFReaderModel` reader follows a page edit by itself: its pages move, turn, appear and disappear.
Thumbnails and a page count of yours don't: read the pages again, and make a new `ThumbnailModel` from them.
Its session's `pages` doesn't either. It's the list from when the document opened, so `pageInfo(for:)` is
`nil` for an added page, and `PDFReaderView` draws no search highlight, text selection, form field or
live drawing over that page. Its image still shows. In an overlay of your own, read a page's info with
``PDFViewer/page(_:in:)`` instead.

To get those layers on an added page, open the document again: ``PDFViewer/save(_:mode:)`` it and pass
the bytes to the model's `open(_:name:password:)`, with the password if it has one. The cost is a full
reload that loses the undo history and the reader's position. Moved, rotated and deleted pages need none
of this.

On a document that syncs annotations, a page edit pauses the exchange (<doc:SyncingAnnotations>).

## What's missing

Flattening, which draws annotations and form fields into the page itself, has no call, and neither
does extracting a flattened copy.
