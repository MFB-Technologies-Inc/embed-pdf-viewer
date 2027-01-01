# Building your own reader

Compose a reader from the views ``PDFReaderView`` is built from: the stage, page overlays,
thumbnails, search, text selection, tools and the document panels.

Each view observes a model from `EmbedPDFModels`, which this module re-exports. You make the
models from a `PDFViewer` and its capabilities, one set per open document, and give them to the
views. A view that observes a model runs the model's `task()` for you, so don't run it again: a
second run of most models' `task()` supersedes the first.

## One piece at a time

Give each screen `.id(url)` where you present it. Save edits before changing the URL.
Start with an unlocked PDF and the pages alone. This reader scrolls and zooms.

@Snippet(path: "EmbedPDF/Snippets/Components/FirstReader")

Text selection comes next. Its plugin needs `interaction()` beside it, and its model and the size of each page go to an
overlay. `annotation()` is in the configuration for the highlighter further down:

@Snippet(path: "EmbedPDF/Snippets/Components/ReaderStepByStep", slice: "selectionModel")

@Snippet(path: "EmbedPDF/Snippets/Components/ReaderStepByStep", slice: "selectionView")

You can now show `SelectablePages` in place of the `StageReaderView`, and select text with a long press and a drag. Zoom
buttons need no plugin, since the stage does the work:

@Snippet(path: "EmbedPDF/Snippets/Components/ReaderStepByStep", slice: "zoom")

The Highlight button requests a mark and checks whether the engine returned any marks. The page
redraws after an edit. A selection across several pages can produce a partial result. Check
the pages before retrying an interrupted edit.

@Snippet(path: "EmbedPDF/Snippets/Components/ReaderStepByStep", slice: "highlight")

Choose a new `copyURL` for each saved copy. The write fails if a file already exists there,
so it leaves the original and earlier copies alone.

@Snippet(path: "EmbedPDF/Snippets/Components/ReaderStepByStep", slice: "save")

Keep one `OwnReader` per file in the parent and pass it to the screen. The reader finishes an
accepted edit or save even if the screen disappears. Before replacing the document, stop accepting
edits, await `reader.operation?.value` and check `reader.failure`. Save any remaining edits and
check that `savedURL` is the URL you chose for that copy.

@Snippet(path: "EmbedPDF/Snippets/Components/ReaderStepByStep", slice: "screen")

What you give up against ``PDFReaderView`` is everything not listed here: the password prompt, search, links, form
fields and the drawing tools.

## The stage

``StageReaderView`` scrolls and zooms one document over a `StageReaderModel`. A drag pans, a
pinch zooms and a double tap zooms. Made with an `InteractionCapability`, the model sends
touches to the active tool; made with a `LinkCapability` too, a tap activates the link under it,
and the outcome reaches `onLinkActivation`. A link to a place in the document moves the stage
there and reports `.revealed`. For a web link (`.uri`), check the scheme, show the full address and ASCII
host name and ask before opening it. Apply the same checks in your opener. When the viewer
queues the address for a `ViewerURIOpener`, it reports `.openedUri` instead. Don't open it again.
In the `ReaderWithLinks` and `BookmarksSheet` reference examples, pass the confirmation
callback as `askToOpen`. When you use both views for the same document, handle each
address once. With the link plugin installed and the stage reader listening, a bookmark
can also reach `onLinkActivation`. In that case let the reader ask and leave the
outline panel's `.uri` result alone. When the reader isn't listening, ask in the panel.

On a Mac, adding Control or Command to a scroll wheel event doesn't make the reader zoom.
Offer a pinch, a double tap or zoom buttons.

``StageReaderView/init(model:pageOverlay:overlayTakesTap:onLinkActivation:)`` lays your view over
each visible page, above the page image. The overlay gets the page's frame, origin at the page's
top left, and the `StageVisiblePage` it covers. `viewportPoint(_:)` converts an overlay point to
a viewport point. `StageCapability.viewportToPage(_:_:)` maps it onto a page in `visiblePages()`.
The result can lie outside that page. Use `page(at:)` to find the page under a touch.

SwiftUI gives an overlay's own gestures priority over the reader's drag, so an overlay's drag
needs nothing more. A tap does: the reader still sees it, so it follows a link under your overlay,
and a double tap zooms. To keep a tap, return `true` from `overlayTakesTap`, which gets the page
and the point in the page's frame. Report only the places your overlay handles, because the reader
does nothing with a tap you report. A drag the active tool takes goes to the tool whatever you
report.

An overlay that needs every touch, such as a drawing tool or a UIKit recognizer, sets the model's
`isPanEnabled` to `false` while it works. That stops only the pan: pinch stays active, and so do
taps and double taps you don't report. Set the model's `doubleTapZoom` to `.off` to stop the
double tap's zoom as well, or to `.toggle(1, 2)` to switch between two zoom levels instead of the
stage's ladder: the automatic fit, the page's width, 2.5 times the automatic fit, and back. It skips a step that's nearly the same as another. ``StageReaderView/init(model:onLinkActivation:)`` builds a reader with no overlay.

``StageReaderView/pageBackground(_:)`` draws your view under each page image, in the same frame
as the overlay. While a page renders the background shows in place of the spinner, so a white
page with a shadow can stand in for paper. Read `@Environment(\.colorScheme)` to choose a shadow
for each appearance, such as a lighter shadow in dark mode. ``StageReaderView/onPagePhase(_:)`` reports each page
render's ``PageImageView/Phase``, the same `.began`, `.painted` and `.settled` that
``TiledPageImage`` reports.

## Page images

``StageReaderView`` redraws a page when the engine invalidates it, so edits, undo and redo show
on the visible pages. ``PageImageView`` renders one page straight from a `RenderCapability`,
with no model. If you host one yourself, pass a new `revision` when its page is invalidated; a
`RenderRevisions` gives you the number. ``TiledPageImage`` composes a page from a base image and
detail tiles, over a `TiledPageModel`.

``StageReaderView`` caps each whole-page image at `StageReaderModel.maxPagePixels`, 4096 by 4096.
Past that zoom it lays detail tiles over the visible part of the page once the zoom settles, so
small print stays sharp. Set the model's `drawsDetailTiles` to `false` to keep only the capped
image, which goes soft at deep zoom but holds no tiles.

| View | Tiles | Annotations and form fields |
|---|---|---|
| ``PageImageView`` | no | always drawn |
| ``TiledPageImage`` | yes | drawn, unless its `TiledPageModel` has `includeAnnotations: false`, which leaves out both |
| ``ThumbnailCell`` | no | always drawn |

`PageImageView` and `ThumbnailCell` draw only what the user may see. `TiledPageImage` stays blank for a user who may not
read annotations, so pass `includeAnnotations: false` there. To leave out more, render the page yourself with `RenderCapability.renderPage(_:options:)`.

## Thumbnails

``ThumbnailStrip`` shows a scrolling strip of page thumbnails over a `ThumbnailModel`. Make one
model per page list and give the strip the same `pages`. A cell loads its thumbnail when it
appears and again when the engine invalidates its page. Its cells are 96 points across the strip, always.
``ThumbnailCell`` is the strip's cell, public
for layouts of your own, such as an adaptive grid, and takes a `size`. Neither draws a page number, though VoiceOver reads one, so put a
`Text` under your own cells:

@Snippet(path: "EmbedPDF/Snippets/Components/PagePicker")

For a label with words, put `Text("Page \(page.index + 1)")` in the same place and translate
it in your app's string catalog.

Keep `picked` with its document. Clear it when switching files, since page references can repeat.

Beside a reader, give the strip the session's pages and go to the page that's tapped:

@Snippet(path: "EmbedPDF/Snippets/PanelsAndToolbars/PagesBesideTheReader")

The strip doesn't scroll to `current` and doesn't show the model's `error`; both are yours to do
where you need them. The page list is a snapshot, so after a page edit make a new model from the
new list.

There's no page organizer. `PageEditCapability` in `EmbedPDF` turns, moves and deletes pages; the
selection, the drag and the buttons over the thumbnails are yours.

## Search

``SearchBar`` needs only a `SearchModel`. It reports each hit that becomes active to its
`onActiveHit` callback, and the model's `revealActiveHit()` scrolls the document's stage to it.

> Note: The bar also reports once when it appears over a search that already exists, and it can
> report a hit that's already in view. Whatever the callback does has to be safe to repeat. A
> reveal is.

A bar of your own can reuse the model's rules: `SearchModel.canClear` is when ``SearchBar``
enables its clear button.

``SearchHighlightOverlay`` draws the hits on one page. Put it in the reader's page overlay, under
anything that takes touches. Its fills and blend mode come from the search settings'
`highlight`: yellow `#ffd500` for a hit and orange `#ff9632` for the active one, multiplied with
the page so the text stays readable. Pass `color:`, `activeColor:` or `blendMode:` to override
them. The cost is one more engine read each time the search model refreshes, scrolls included.

## Text selection

``TextSelectionOverlay`` selects text on one page by dragging, and draws the selected rects.
Return it from a reader's page overlay, with one `TextSelectionModel` per document. The model
observes by itself, so the rects also follow a selection made elsewhere, such as `selectAll()`.

With the default `activation: .drag`, the overlay takes every touch in its frame, so the reader
under it stops panning with one finger. That fits a selection mode your app switches on.
`activation: .longPress` leaves a plain drag to the reader: a long press arms the selection, and
it begins where the finger is when it next moves.

With a mouse the two differ the same way. Under `.longPress` the user has to press, hold and then drag
to select, and that's what ``PDFReaderView`` uses on macOS too. Under `.drag` a plain drag selects, as
Mac users expect. Scrolling with a trackpad or a wheel still works there, so `.drag` suits a Mac reader
of your own all the time, not only in a selection mode. The cost is that dragging no longer pans.

> Important: Under a `.longPress` overlay, the reader's drag waits for the long press to fail, so
> it reports at the first move or at the lift rather than on touch-down. A tap's drag then reaches
> the stage after the tap's own effect has started, and cancels it: a double tap's zoom, or the
> scroll to a link's destination. Set the reader model's `panBeginsOnMovement` to `true` under
> such an overlay, so a drag opens no stage gesture until it has moved more than 10 points.
> ``PDFReaderView`` does this for you.

## Tools

``ToolPicker`` shows one toggle per tool you name, over a `ToolModel`. Give it another list to change
what's on offer, for a mode of your own. A `PDFReaderModel` session
with `.tools` has one in `tools`. Without it, make one from the document's interaction plugin:
`ToolModel(interaction: try await viewer.interaction(for: document))`, which needs
`interaction()` in the viewer's config. Tapping a tool activates it, and tapping the active tool
returns to the default one. `ToolModel.isSelected(_:)` and
`isDisabled(_:)` give a picker of your own the same rules, and `buttonTapped(_:)` runs the same
toggle from your own buttons.

The pan tool scrolls a reader you put together yourself only after `registerScrollHandler()` on the document's
`StageCapability`. A `PDFReaderModel` with `.tools` makes that call for you.

A tool's annotation appears in the page image once its gesture commits. ``StageReaderView`` draws
nothing before that. To show a stroke or shape while it's drawn, lay an ``AnnotationOverlay`` over
each page and run its model's `start()`. ``PDFReaderView`` does both with `.tools`.

The `ink` and `inkHighlight` tools commit later than the others. Each holds a finished stroke for
800 ms so the next stroke can join the same annotation, and the page image shows the drawing only
when that wait runs out and the page redraws. Switching tools ends the wait at once, and so do a save
and `finishInkDraft()` on
`try await session.viewer.annotations(for: session.document).drafts`.

`setInkBehavior(_:for:)` on `try await session.viewer.annotations(for: session.document).tools`
changes this per tool. An `InkToolBehavior` with a zero `joinWindow` makes every stroke its own
annotation, committed when the pointer lifts, and `straightens: false` leaves a nearly straight
highlighter stroke as drawn. Each tool is set on its own: `inkHighlight` started as a copy of
`ink`, so changing one leaves the other alone.

`inkEraser` erases the part of an ink stroke it passes over, highlighter strokes included. A
stroke it cuts stays in the same annotation as the pieces left; an annotation with nothing left is
deleted. Its width is its `strokeWidth` default, in page points (16 unless you change it with
`updateDefaults(_:for: .inkEraser)` on the annotation tools). One gesture is one undo step,
however many annotations it changes. The reader draws the eraser's trail while it moves and shows
the cut once the page redraws.

## Panels

``OutlinePanel``, ``AttachmentPanel`` and ``HistoryControls`` show a document's bookmarks, its
attached files and undo and redo, over `OutlineModel`, `AttachmentModel` and `HistoryModel`. Each
can observe the same viewer as the others without taking their updates. Their editors,
confirmations and file operations belong to the model they were given, so giving a view a new
model drops what was pending.

- ``OutlinePanel`` follows a bookmark through the stage when it's tapped. Pass `onActivation` for
  outcomes you handle, such as a web address. It has Reload and Add bookmark, and a long press or a right-click on a row
  opens Select, Edit, Add child, Add sibling, Move and Delete. Without the right to edit, Add is disabled and only Select is left in
  the menu.
- ``AttachmentPanel`` reads picked files off the main actor and balances security-scoped access
  to them. Saving starts only after an explicit Save copy, and removing asks first. A file saves
  through ``AttachmentExportDocument`` as `.data`, with its original name and extension. It has Reload, Import files, Show on
  page, Save copy and Remove, the last two for one selected file, and disables what the user may not do. It takes no dropped
  files: put a `dropDestination(for:)` around it and pass the bytes to `AttachmentCapability.add(_:)`.
- ``HistoryControls`` clears its "submitting" state as soon as an undo or redo call returns,
  which is before the engine confirms it.

Put extra buttons outside the panel, above or below it. To indent a bookmark, move it to the
end of the previous sibling's children and expand that sibling. To outdent it, move it up one
level, immediately after its parent. Disable these buttons while a change is underway, when
the outline is incomplete or when editing is forbidden.

@Snippet(path: "EmbedPDF/Snippets/Components/OutlineLevel")

Keep one `OutlineEdits` per document. Call `move(_:indent:)` from the button and disable both
buttons while `operation` runs. Before replacing the document, await `operation?.value` and check
`result`. A move and an expansion are separate. After cancellation or an error, read the tree
again before retrying. The move may already have succeeded.

These three are all the panels there are. Comments, annotation styles, stamps, signatures, redaction
and measurement have capabilities in `EmbedPDF` and no view here.

Your app still owns closing documents, destroying the viewer, and locked documents and their
passwords.

## Haptics

``HapticFeedback`` adapts the viewer's feedback requests to the platform's haptics. Install it
with `ViewerConfigBuilder().feedback(FeedbackConfig(provider: HapticFeedback()))`. You can leave the provider installed.
Output depends on device support and settings. A request can return without any vibration.
On macOS it needs a haptic trackpad, and it doesn't distinguish impact weights or outcomes.

Installing it doesn't make the reader play any: no view here and no model in `EmbedPDFModels` asks
for one. Ask from your own code, with `selection()`, `impact(_:)` or `notify(_:)` on the capability
that `PDFViewer.feedback()` returns. The engine asks by itself only when you dispatch a
`PointerSample` of your own whose `gesture` is `.longPress` and `clickCount` is 2, and it selects a
word.
