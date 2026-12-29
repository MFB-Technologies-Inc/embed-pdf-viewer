# Several documents

Keep several documents open in one viewer, as tabs or side by side, and close the ones nobody needs.

Here `urls` holds the file URLs of the PDFs to open:

@Snippet(path: "EmbedPDF/Snippets/SeveralDocuments/OpenSeveralDocuments")

A `PDFReaderModel` shows one document, and opening another closes the first. For tabs, make your own
``PDFViewer`` and draw each document with a `StageReaderModel`, as below. The cost is that you put the
layers `PDFReaderView` adds, such as search highlights and form fields, over the pages yourself.

## Open them

No call opens a list, so loop. Pass `activate: false` to leave the active tab as it is. Each open that
fails leaves a failed tab in ``PDFViewer/documents()``, with the reason in its `error`, to
``PDFViewer/retry(_:)`` or ``PDFViewer/close(_:)``.

A tab's `name` is what you pass, and `nil` when you pass none, also for a URL. The document's own title
is metadata (<doc:AttachmentsAndMetadata>).

## A tab bar

@Snippet(path: "EmbedPDF/Snippets/SeveralDocuments/ShowTabs")

| To | Call |
|---|---|
| list the tabs, in order, with their status | ``PDFViewer/documents()`` |
| read or change the active one | ``PDFViewer/activeDocument()``, ``PDFViewer/setActive(_:)`` |
| change a tab's name, not the PDF's title | ``PDFViewer/rename(_:to:)`` |
| drag a tab to another place | ``PDFViewer/move(_:to:)`` |
| exchange two tabs | ``PDFViewer/swap(_:_:)`` |
| set the whole order | ``PDFViewer/setDocumentOrder(_:)``, with every open document's id |

Being active changes nothing about a document. It's the one you mean when a call takes an optional
document and you pass `nil`. The accessor of a per-document plugin takes the document, so you can work on
one in the background.

``PDFViewer/documentEvents`` delivers `.activeChanged`, `.opened` and `.closed`. For renames and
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

- ``ViewManagerCapability/splitPane(showing:from:)`` moves a document into a new pane beside another.
- ``ViewManagerCapability/createPane(documents:)`` makes a pane, empty or with documents moved in.
- ``ViewManagerCapability/moveDocument(_:from:to:at:)`` drags a tab to another pane, which then shows it.
- ``ViewManagerCapability/removePane(_:movingDocumentsTo:)`` closes a pane and keeps its documents open
  in another.

A document is in one pane at a time, so this doesn't show one document twice. The first document you
open makes the first pane. A new one lands in the focused pane, which
``ViewManagerCapability/setFocusedPane(_:)`` picks.

> Important: Panes and the active document don't follow each other. A pane goes on showing the tab it
> showed when you open another into it, `activate: true` or not, and ``PDFViewer/setActive(_:)`` doesn't
> change it. Call ``ViewManagerCapability/setActiveDocument(_:in:)`` as well. When the reader focuses a
> pane, call ``PDFViewer/setActive(_:)`` with its document, or calls that take `nil` go to the wrong one.

A pane that loses its last tab stays, empty, until you remove it. No call throws for a pane or a document
it doesn't know.

## Close to free memory

Each open document holds its whole file in memory, plus your edits. Close the ones your reader is done
with, large ones first. ``PDFViewer/close(_:)`` drops unsaved edits without asking, so save before it
(<doc:OpeningAndSaving>). Capabilities and models you still hold for that document throw
``PDFError/Code/instanceClosed``.

When you close the active tab, another becomes active, and ``PDFViewer/documentEvents`` says which. To
free the engine as well, call ``PDFViewer/destroy()``.
