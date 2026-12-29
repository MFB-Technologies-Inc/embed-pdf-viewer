# Pages

List a document's pages, rearrange them, merge and split PDFs, and know what goes with a page when
you delete or copy it.

Here `data` holds the bytes of a PDF you've read, from a file or the network:

@Snippet(path: "EmbedPDF/Snippets/Pages/EditPages")

## List pages

``PDFViewer/pages(of:)`` returns a ``PageInfo`` for every page, in display order. It needs no
plugin. Each has the `page`, a ``PageRef`` that stays the same when pages move, and the `index`,
which doesn't. Listing reads no page content, so it's quick for thousands of pages. `width` and `height` are the size of the visible area (the crop box) in points,
before `rotation` turns it. <doc:Concepts> has the coordinates.

``PDFViewer/index(of:in:)`` is where one page is now, or -1 when it's gone. ``PDFViewer/pageRevision(in:)`` is a number that goes up with
every page edit, to compare with the one you saw last.

That's all there is. The package doesn't give you page labels (`iv`, `A-3`), the media, crop, bleed,
trim and art boxes, `UserUnit`, a page's tab order, or named pages. Number pages by `index + 1`.

Page edits do carry the labels in the file along, for other apps to show. A section of labels stays with the page it starts at, or starts at the
next one when that page is deleted. A page you move or insert takes the numbering of the section it lands in.

## Edit pages

``PageEditCapability`` needs `pageEdit()` in the viewer's configuration. Every call takes page refs,
never indexes, and every one but ``PageEditCapability/extract(_:)`` changes the document as one undo
step (<doc:UndoAndRedo>).

| Call | What it does | Needs |
|---|---|---|
| ``PageEditCapability/rotate(_:by:)`` | turns each page from its own rotation | `doc.pages.assemble` |
| ``PageEditCapability/setRotation(_:of:)`` | gives every page the same absolute rotation | `doc.pages.assemble` |
| ``PageEditCapability/movePages(_:to:)`` | moves the pages as one block, in the order you list them | `doc.pages.assemble` |
| ``PageEditCapability/deletePages(_:)`` | deletes the pages | `doc.pages.assemble` |
| ``PageEditCapability/insertBlank(_:)`` | adds 1 to 100 blank pages | `doc.pages.assemble` |
| ``PageEditCapability/insert(contentsOf:options:)`` | adds pages from a PDF's bytes | `doc.pages.assemble` |
| ``PageEditCapability/insert(_:from:at:)`` | adds pages from another open document | `doc.pages.assemble` here, `doc.download` there |
| ``PageEditCapability/duplicate(_:at:)`` | copies pages inside the document | `doc.pages.assemble` |
| ``PageEditCapability/extract(_:)`` | returns the pages as a new PDF | `doc.download` |

Ask with ``PageEditCapability/canEdit()`` and ``PageEditCapability/canExtract()`` before you show a
button. A refused call throws ``PDFError/Code/permissionDenied``. A certified document can forbid
page edits whatever scope you gave, and both checks know about it.

These rotations are written into the file. To turn only what's on screen, turn the stage's view
instead (<doc:ViewingPages>), and keep the two on different buttons. A turn is `.clockwise`, `.counterClockwise` or `.half`.

These turn the page on screen, move a page one place, and insert a PDF after the current page and go there:

@Snippet(path: "EmbedPDF/Snippets/Pages/PageActions")

### Where pages go

A ``PageEditPlacement`` is `.start`, `.end`, `.before(page:)` or `.after(page:)`, never an index, so
it stays right when other pages move first. The page you place next to can't be one you're moving.
Inserts go to the end when you don't say, and duplicates right after the last page you copied.

A blank page takes the unrotated size of the page it goes next to unless you pass a `size`, in points: Letter
is 612 by 792, A4 is 595 by 842.

### When an edit is refused

A refused edit changes nothing and isn't an undo step. An empty list, a page listed twice in a
rotate, move, delete, extract or an insert from another document, a blank page count outside 1 to 100, or deleting every page throws
``PDFError/Code/invalidInput``. A page the document doesn't have throws ``PDFError/Code/notFound``.

Rotations, moves, deletions, blank pages and duplicates show before the engine confirms them. If it
then refuses, the call throws and the page list goes back. Pages from another PDF or document show only once the call returns. Quick edits
add up: a second quarter turn made before the first has returned makes a half turn. Cancelling the task skips an edit that
hasn't started; one that has started lands.

## Merge PDFs

@Snippet(path: "EmbedPDF/Snippets/Pages/MergeFiles")

``PageEditBytesOptions`` takes `pageIndexes`, zero-based, to insert only some pages, each once, and
a `placement`. The call returns the new pages' refs as `inserted`, so you can select them or scroll
to them.

A password-protected PDF can't go in as bytes: the insert throws
``PDFError/Code/permissionDenied``. Open it with its password as a document of its own, then pass
that ``DocumentInfo`` and its pages to ``PageEditCapability/insert(_:from:at:)``.

## Split a PDF

@Snippet(path: "EmbedPDF/Snippets/Pages/SplitIntoFiles")

An extract has the pages in the order you list them, with their annotations, and the document you
took them from doesn't change. Edits you haven't saved are in it, as they are in a duplicate. To save the selected pages as one PDF, pass
``PageEditCapability/selectedPages()``. It's a new file: pages from a password-protected document come out
with no password on them.

> Important: Copied pages, by an extract, an insert or a duplicate, show every layer, also the ones the
> source PDF hides: an answer layer, an older revision of a drawing, a hidden watermark. The setting that
> hides them doesn't come along. Look at the result before you share it.
>
> An extract or an insert can also bring along pictures, drawings and words from pages you left out, though no page
> of the result shows them. When those pages are confidential, share pictures of the pages you keep: <doc:Redaction>.
> The function there draws every page, so have its loop skip the ones you leave out.

## What goes with a page

Annotations go where their page goes. Copying a page copies them, deleting it deletes them, and
undoing the deletion brings both back under the same ``PageRef``. Annotations, links and form fields also turn and move with the page, so
you never place them again.

An undo puts a moved or turned page back, and takes inserted and duplicated pages away with the form fields that came with them. A redo brings
those back.

Form fields come along with a copied page, with their values. A name the document already uses is
kept apart: duplicate a page with a field called `notes`, or insert the same form twice, and the
copy is `notes_2`. In a name with dots the first part gets the number: `address.city` becomes `address_2.city`. A field with boxes on several
pages comes along with only the boxes on the pages you copy. Listing a page twice in a duplicate makes two copies. Filling in one leaves the other alone. The cost is that a script looking a field
up by name finds the original, not the copy.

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

Deleting a page doesn't delete the form fields shown on it. They stay in the form with their values
and show nowhere, so delete a field you no longer want too. Outline items that go to the page
stay as well, and stop working (<doc:Outline>).

> Warning: A deleted page is still in the file after an `.incremental` save, and PDF tools can get
> it back. A `.rewrite` save isn't enough either: it keeps the page's content when anything still points
> to the page, such as an outline item, a link, a named destination, a form field on it, or the
> accessibility tags. When a page has to be gone, hand out pictures of the pages you keep, which <doc:Redaction>
> shows how to make. An ``PageEditCapability/extract(_:)`` of those pages leaves the deleted page out, but can
> keep pictures, drawings and words from it. It keeps the document's title, and nothing else of the metadata: its
> `creator` and `producer` are `PDFium`, and its creation date is new. If the title
> has to go too, open the extract, clear it with ``MetadataCapability/update(_:)`` and
> `MetadataPatch(clear: [.title])`, and save with `.rewrite`. The cost of an extract is that it has no
> outline, and none of the files attached to the document. Files attached to the pages you keep come along,
> and hidden layers show.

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

This organizer selects with a tap. A page dragged onto another goes before it, and takes the whole selection along when
it's selected. A PDF dropped on a page goes before it too, and a drop below the grid puts pages last:

@Snippet(path: "EmbedPDF/Snippets/Pages/PageOrganizer")

For a keyboard, map the arrows and Select All to ``PageEditCapability/select(_:)``, Option with an arrow to a move of one place, and Delete to
``PageEditCapability/deletePages(_:)``.

## Follow the change

Each edit returns every page as it is afterwards. Elsewhere, read ``PDFViewer/pages(of:)`` again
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
