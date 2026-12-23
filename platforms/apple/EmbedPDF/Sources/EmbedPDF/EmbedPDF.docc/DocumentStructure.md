# Pages, outline, attachments, metadata and history

Rearrange pages, read and edit the outline, attach files, edit the document's metadata, and undo
what you changed.

Here `data` holds the bytes of a PDF you've read, from a file or the network:

@Snippet(path: "EmbedPDF/Snippets/DocumentStructure/OutlinePagesAndHistory")

None of these plugins needs another beside it. Each works on one document and keeps its viewer
alive, and after the document closes every call throws ``PDFError/Code/instanceClosed``.

## Pages

``PageEditCapability`` rotates, moves, deletes, inserts, duplicates and extracts pages, addressed
by ``PageRef``. Editing pages needs `doc.pages.assemble`, which
``PageEditCapability/canEdit()`` asks about.

``PageEditCapability/movePages(_:to:)`` moves the pages as one contiguous block. Its
``PageEditPlacement`` is `.start`, `.end`, `.before(page:)` or `.after(page:)`, never an index. The
page you place next to can't be one you're moving, or the call throws
``PDFError/Code/invalidInput``. The engine refuses to delete every page.

Copying pages out needs `doc.download`: ``PageEditCapability/extract(_:)`` on this document,
and ``PageEditCapability/insert(_:from:at:)`` on the document it copies from.
``PageEditCapability/duplicate(_:at:)`` doesn't, because its copies stay in the document.

After a page edit, read ``PDFViewer/pages(of:)`` again: ``PDFViewer/documentEvents`` delivers
`.pagesChanged` when the list changes.

A `PDFReaderModel` reader follows a page edit by itself: its pages move, turn, appear and disappear.
Its session's `pages` doesn't. It's the list from when the document opened, so `pageInfo(for:)` is
`nil` for an added page, and `PDFReaderView` draws no search highlight, text selection, form field or
live drawing over that page. Its image still shows. In an overlay of your own, read a page's info with
``PDFViewer/page(_:in:)`` instead.

To get those layers on an added page, open the document again: ``PDFViewer/save(_:mode:)`` it and pass
the bytes to the model's `open(_:name:password:)`, with the password if it has one. The cost is a full
reload that loses the undo history and the reader's position. Moved, rotated and deleted pages need none
of this.

## Outline

``OutlineCapability`` reads the document's bookmarks as a tree and edits them.
``OutlineCapability/rows()`` gives the rows that show, in order, with each row's depth, which is
what a list view draws. Items under a collapsed one are left out until you call
``OutlineCapability/expand(_:)`` or ``OutlineCapability/expandAll()``.

The rows are empty until the outline is read, so call ``OutlineCapability/ensureLoaded()`` first. An
`OutlineModel` calls it for you.

``OutlineCapability/activate(_:)`` follows an item as a click does. With the stage plugin
installed, an item's page target moves the view. The result says what happened, or what's left
for you to do, such as opening a web address.

An ``OutlineItemPatch`` changes only what it sets: a `nil` field keeps its value. To remove an
item's target or color, name it in `clear`, as `clear: [.target, .color]`. Action data the
engine doesn't understand stays on the item. The engine works out destinations and the tree;
the package never rebuilds them in Swift.

## Attachments

``AttachmentCapability`` lists the document's embedded files and, with the annotation plugin
installed, its file attachment annotations beside them. ``AttachmentCapability/files()`` is empty
until you call ``AttachmentCapability/ensureLoaded()``.

Files go in and out as `Data` you own, so zero-byte files, Unicode names and MIME types survive
the trip. ``AttachmentCapability/add(_:)`` needs a name for each file; a name the document
already has gets a number, such as `notes (2).txt`, so nothing is replaced.
``AttachmentCapability/download(_:)`` needs `doc.download`, and answers the bytes, a cleaned
name and the declared type.

> Note: The package never opens or runs a downloaded file. What you do with the bytes is up to
> your app.

## Metadata

``MetadataCapability`` reads and edits the document's Info dictionary: title, author and the
other standard fields with ``MetadataCapability/snapshot()`` and
``MetadataCapability/update(_:)``, and custom keys with
``MetadataCapability/customSnapshot()`` and ``MetadataCapability/updateCustom(_:)``. Both
snapshots are `nil` until you call ``MetadataCapability/ensureLoaded()``.

## History

``HistoryCapability`` undoes and redoes the document's changes.

``HistoryCapability/undo()`` and ``HistoryCapability/redo()`` return once the step is submitted,
not once it's applied. The document shows the change at once, and
``HistoryCapability/events`` delivers `.undone` when the engine applies it, or `.undoFailed`
when it refuses. With nothing to undo, `undo()` does nothing and no event arrives.

Set the history's limit with ``HistoryCapability/updateSettings(_:)``. With the i18n plugin
installed, `EmbedPDFModels`' `HistoryModel` translates the change labels it shows.

## In your interface

`EmbedPDFModels` has `OutlineModel`, `AttachmentModel` and `HistoryModel`, and `EmbedPDFUI` has
the `OutlinePanel`, `AttachmentPanel` and `HistoryControls` views over them.
