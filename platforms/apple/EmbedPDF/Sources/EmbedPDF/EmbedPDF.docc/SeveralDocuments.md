# Several documents

Keep several documents open in one viewer, as tabs or side by side, and close the ones nobody needs.

Here `urls` holds the file URLs of the PDFs to open:

@Snippet(path: "EmbedPDF/Snippets/SeveralDocuments/OpenSeveralDocuments")

A `PDFReaderModel` shows one document, and opening another closes the first. For tabs, make your own
``PDFViewer`` and draw each document with a `StageReaderModel`, as below. The cost is that you put the
layers `PDFReaderView` adds, such as search highlights and form fields, over the pages yourself.

## Open them

All tabs share the viewer's engine and its thread. A long operation on that thread can hold up
work on another tab.

No call opens a list, so loop. Pass `activate: false` to leave the active tab as it is. Each open that
fails leaves a failed tab in ``PDFViewer/documents()``, with the reason in its `error`, to
``PDFViewer/retry(_:)`` or ``PDFViewer/close(_:)``.

A tab's `name` is what you pass, and `nil` when you pass none, also for a URL. The document's own title
is metadata (<doc:AttachmentsAndMetadata>).

The viewer also shares one file saver across tabs. For a one-off destination, call
``PDFViewer/save(_:mode:)`` with the document and write the returned bytes yourself.

## A tab bar

Give `TabbedReader` and `PanesView` below `.id(ObjectIdentifier(model))` and keep each model
with its viewer. Document IDs are unique only within that viewer.

Supply `requestClose` to ask about unsaved changes before calling ``PDFViewer/close(_:)``
(<doc:OpeningAndSaving>).

@Snippet(path: "EmbedPDF/Snippets/SeveralDocuments/ShowTabs")

| To | Call |
|---|---|
| list the tabs, in order, with their status | ``PDFViewer/documents()`` |
| read or change the active one | ``PDFViewer/activeDocument()``, ``PDFViewer/setActive(_:)`` |
| change a tab's name, not the PDF's title | ``PDFViewer/rename(_:to:)`` |
| drag a tab to another place | ``PDFViewer/move(_:to:)`` |
| exchange two tabs | ``PDFViewer/swap(_:_:)`` |
| read or set the whole order | ``PDFViewer/documentOrder()``, ``PDFViewer/setDocumentOrder(_:)``, with every open document's id |
| count the tabs, or check one, in any state | ``PDFViewer/documentCount()``, ``PDFViewer/hasDocument(id:)`` |

A move past either end puts the tab at that end. For a whole new order, include each open id
exactly once. A missing or repeated id throws ``PDFError/Code/invalidInput``.

Being active changes nothing about a document. It's the one you mean when a call takes an optional
document and you pass `nil`. With nothing open, ``PDFViewer/activeDocument()`` is `nil`, ``PDFViewer/documents()`` is empty, and such a call has nothing to
act on. The accessor of a per-document plugin takes the document, so you can work on
one in the background.

``PDFViewer/documentEvents`` delivers `.activeChanged`, `.opened` and `.closed`. `.activeChanged` has only the new document's id, so remember the last one
yourself if you need it. For renames and
reorders, read again on ``PDFViewer/observeStateRevisions()``, as the snippet does.
`EmbedPDFModels`' `ViewerModel` is the short version: the active document and how many are open.

## What each tab remembers

Each open document keeps its own page and zoom, selection, search, active tool, expanded outline items
and undo history. Switch tabs and come back, and they're where the reader left them. All of it goes when
the document closes. To restore a position in a later launch, store it yourself, as `EmbedPDFUI`'s
reader guide shows.

Plugin settings, such as the history's limit, belong to the viewer, so every tab shares them, as
they do the permission scope and the identity (<doc:OpeningAndSaving>). The stage's settings are the exception:
each document keeps its own, such as its layout.

## Side by side

The view manager divides the open documents into panes, each with tabs of its own, like the split
editors of a code editor. Add `viewManager()` to the viewer's configuration. Here `reportData` and
`notesData` hold the bytes of two PDFs:

@Snippet(path: "EmbedPDF/Snippets/SeveralDocuments/ArrangePanes")

``ViewManagerCapability`` keeps the arrangement and draws nothing. In your view, give each entry of
``ViewManagerCapability/panes()`` a reader of its own, over its `activeDocumentId`, and read the panes
again when ``ViewManagerCapability/events`` delivers something. A switch of the tab a pane shows has no
event, so follow ``PDFViewer/observeStateRevisions()`` for that one. This view does all three, with a row of tabs above
each pane:

@Snippet(path: "EmbedPDF/Snippets/SeveralDocuments/ShowPanes")

Before you create or split a pane, add a document or set the focus, check the ids with
``PDFViewer/hasDocument(id:)`` and ``ViewManagerCapability/pane(_:)``. The latter reads one pane by id.
Using stale ids can put a closed document back in a pane or give focus to an unknown pane.
Creating or splitting a pane returns the new pane's id and gives it focus.

- ``ViewManagerCapability/splitPane(showing:from:)`` moves a document into a new pane beside another.
- ``ViewManagerCapability/createPane(documents:)`` makes a pane, empty or with documents moved in.
- ``ViewManagerCapability/moveDocument(_:from:to:at:)`` drags a tab to another pane, which then shows it.
- ``ViewManagerCapability/removePane(_:movingDocumentsTo:)`` closes a pane and keeps its documents open
  in the pane you name. Omit the target to use the focused pane or the last remaining pane.
  With an unknown target or no panes left, the documents have no pane.
- ``ViewManagerCapability/addDocument(_:to:at:)`` puts an open document in a pane, out of the one it was in.
- ``ViewManagerCapability/removeDocument(_:from:)`` takes a tab out of its pane. The document stays open, in no pane, until the
  next open, close or tab reorder.
- ``ViewManagerCapability/moveDocument(_:within:to:)`` and ``ViewManagerCapability/movePane(_:to:)`` change the order of a pane's tabs, and
  of the panes. A pane index past the last pane moves it to the end. A negative index or one
  above `UInt32.max` throws ``PDFError/Code/invalidInput``.

A document appears in at most one pane. On an open, close or tab reorder, the viewer puts
unassigned documents, including new ones, in the focused pane. With no focus, it uses
the first pane. It creates one if needed. ``ViewManagerCapability/focusedPaneId()`` gives
the focus. Use ``ViewManagerCapability/setFocusedPane(_:)`` to change it or pass `nil` to clear it.

In `.paneCreated` and `.paneRemoved`, `paneId` identifies the pane. In `.focusChanged`, it's
the new focus or `nil`. A `.documentMoved` event identifies the document and the panes it
left and entered, either of them `nil`. The first events for a new tab can use its temporary id.

> Important: Panes and the active document don't follow each other. A pane goes on showing the tab it
> showed when you open another into it, `activate: true` or not, and ``PDFViewer/setActive(_:)`` doesn't
> change it. Call ``ViewManagerCapability/setActiveDocument(_:in:)`` as well. When the reader focuses a
> pane, call ``PDFViewer/setActive(_:)`` with its document, or calls that take `nil` go to the wrong one.

A pane that loses its last tab stays, empty, until you remove it. No call throws for a pane or a document
it doesn't know.

## Close to free memory

Each open document holds its whole file in memory, plus your edits. Close the ones your reader is done
with, large ones first. ``PDFViewer/close(_:)`` drops unsaved edits without asking, so save before it
(<doc:OpeningAndSaving>). Stop using that document's capabilities and models after closing it.
Calls on its capabilities generally throw ``PDFError/Code/instanceClosed``.
The stage's `setCamera`, `panBy`, `scrollBy` and `zoomAround` do nothing.

When you close the active tab, the preceding tab becomes active. If you closed the first, the
next becomes active. Close the last remaining tab and there's no active document.
``PDFViewer/documentEvents`` reports the change. To free the engine too, call ``PDFViewer/destroy()``.
