# Using the models with UIKit and AppKit

Drive the observable models from a UIKit or AppKit controller, or from plain code, without
SwiftUI.

> Tip: To show the ready-made reader in a UIKit or AppKit app, host `EmbedPDFUI`'s
> `PDFReaderView` in a `UIHostingController` or an `NSHostingView`. This page is for drawing the
> pages with views of your own.

Here `data` holds the bytes of a PDF you've read, from a file or the network:

@Snippet(path: "EmbedPDF/Snippets/ModelsWithoutSwiftUI/ObserveASearchModel")

Each model is an `@Observable` class on the main actor, made from a `PDFViewer` or one of its
capabilities. `EmbedPDFModels` imports no SwiftUI, UIKit or AppKit, so you observe a model with
`withObservationTracking`, as the snippet does, or with whatever bridge your framework has to
Observation. The SwiftUI views in `EmbedPDFUI` are built on exactly these models.

## A whole reader in one model

``PDFReaderModel`` starts a viewer, opens one document at a time and builds the models a reader
shows. Its ``PDFReaderModel/open(_:name:password:)``, ``PDFReaderModel/open(_:name:)``,
``PDFReaderModel/unlock(password:)`` and ``PDFReaderModel/close()`` never throw. The outcome is
``PDFReaderModel/phase``, and a ready phase carries a ``PDFReaderModel/Session`` with the models
for the open document. `EmbedPDFUI`'s `PDFReaderView` draws it, but nothing stops you drawing it
with UIKit or AppKit instead.

## Own the models for a document's lifetime

Make one set of models per open document, and keep them where your controller keeps its state.
A model belongs to one document. When you reopen a document, make new capabilities and new
models.

Some models have a `task()` that observes the viewer and keeps the model current: ``SearchModel``,
``StageReaderModel``, ``ToolModel``, ``OutlineModel``, ``AttachmentModel``, ``HistoryModel``,
``AnnotationModel`` and ``ViewerModel``. Run it in a `Task` you own for as long as the model is
on screen, and cancel the task when it goes. Each model takes its own subscription, so any
number of them can observe one viewer without taking each other's updates.

> Important: Run a model's `task()` once. A second ``SearchModel/task()`` supersedes the first,
> so the first stops updating the model. A second ``StageReaderModel/task()`` supersedes nothing:
> both run, so the model handles every stage event twice and registers its link tap handler
> twice.

``RenderRevisions``, ``ThumbnailModel`` and ``TextSelectionModel`` observe by themselves, from
`init` until their document closes or you release them. They have no `task()` to run.

## Errors are state

Check each method's declaration. Handle errors from throwing methods, including
`FormLayerModel.sign(_:with:)` and `finish(_:with:)`. Those calls can stop before signing if a
draft fails.

For actions that don't throw, observe the model's error state. A read the model makes on its own
can fail too. Each model has its own rules for clearing errors.

- ``StageReaderModel`` records which kind of call failed and clears on the next good call of that
  kind; ``StageReaderModel/error`` lists the kinds.
- ``ToolModel`` clears its error on a successful action. A successful read clears only a
  read error.
- ``SearchModel`` clears on a good ``SearchModel/searchSubmitted()`` or
  ``SearchModel/clearButtonTapped()``. Observe ``SearchModel/status`` too. An automatic search
  after an edit can fail without setting `error`. Its hits may be incomplete.
- ``TextSelectionModel`` clears when the next ``TextSelectionModel/dragBegan(at:on:start:)``
  or ``TextSelectionModel/clear()`` runs.

Observe `error` to keep the interface current. A later call can replace or clear a failure before
you read it. When you need the outcome of each action, check it before starting another one. Use
the underlying throwing capability when you need a separate result for each call.

## Redraw only the pages that changed

``RenderRevisions`` counts render invalidations per page. ``RenderRevisions/revision(for:)`` is
`0` for a page never invalidated and rises by one each time the engine invalidates it, so a view
can key a page image on it and redraw only the pages an edit, an undo or a redo touched.
``StageReaderModel`` owns one as ``StageReaderModel/revisions``, and ``ThumbnailModel`` keeps its
own.

## Drive the reader from your own gestures

``StageReaderModel`` holds the stage of one document: its camera, its visible pages and its
current page. Feed it your viewport size with ``StageReaderModel/sizeChanged(_:displayScale:)``
and your gestures with its drag, pinch and tap calls.

Made with an `InteractionCapability`, it sends touches to the document's pointer hub, the
interaction plugin, so the active tool draws. Under the default tool a drag pans; under any other tool the drag goes to the
tool, and the route is chosen when the drag starts.

Send each tap one way only: with ``StageReaderModel/tapped(at:)`` when its touch pans, or as the drag's own down
and up when it goes to a tool. The model doesn't drop a second one, and the tool would get the tap twice.

A pinch still zooms under a tool and cancels the drag its first finger opened, so a pinch draws
nothing. A tap selects the annotation under it. A drag never moves or resizes one under the default
tool. Under `pan`, and under most tools that draw or place annotations, a drag that starts on an
annotation moves it.

A tool's annotation reaches the page image once its gesture commits, and an ink stroke only after the
800 ms it waits for the next stroke. To show it while it's drawn, draw the items of an
``AnnotationOverlayModel`` over each page, as `EmbedPDFUI`'s `AnnotationOverlay` does.

Made with a `LinkCapability` too, it activates the link under a tap, and each activation arrives
on ``StageReaderModel/linkActivations``. A link to a place in the document moves the stage there
and reports `.revealed`. For a web link (`.uri`), check the scheme, show the full address and
ASCII host name and ask before opening it. With a `ViewerURIOpener`, ask there. A queued address
gives you `.openedUri` here. Don't open it again. The model
loads a page's links when the page first comes into view, so there's nothing for you to load.
That costs one engine call per page the first time it shows, and a tap that lands before its
page's load has finished finds no link.

> Note: The built-in pan tool scrolls only after `StageCapability.registerScrollHandler()`. A
> ``PDFReaderModel`` with `.tools` calls it for you.

Set ``StageReaderModel/isPanEnabled`` to `false` while a gesture of your own needs every touch,
such as a drawing tool. The model then stops panning and ends any drag it had started, without a
fling.

Set ``StageReaderModel/panBeginsOnMovement`` when a long press over the reader selects text. A
drag then opens no stage gesture until it has moved more than 10 points, and the pan starts from
the point where it crossed, so the page doesn't jump. The cost is that the first 10 points of a
drag don't scroll, and a still touch or a tap no longer stops a fling.

## Select text from your own gestures

``TextSelectionModel`` selects text by drag. Call
``TextSelectionModel/dragBegan(at:on:start:)`` with the drag's first point,
``TextSelectionModel/dragChanged(to:on:)`` with each later one, and
``TextSelectionModel/dragEnded()`` when the finger lifts. Pass `start: .word` to begin from the
word under the finger.

The first two return at once and run in the order you made them. Points that arrive while the
engine is still extending collapse into the newest, so a fast drag costs one engine call per
extension, not one per frame. ``TextSelectionModel/dragEnded()`` is `async` and returns whether
the drag began on text. While the drag is down, ``TextSelectionModel/isSelecting`` says whether it
found text, and ``TextSelectionModel/error`` holds a failure.

> Important: SwiftUI can cancel a `DragGesture` without calling `onEnded`, but it still resets
> `@GestureState`. When you drive the model from a `DragGesture`, also end the drag from an
> `onChange` of such a flag, or a cancelled drag never calls
> ``TextSelectionModel/dragEnded()``.

The model takes unrotated page points, and ``TextSelectionModel/rects`` holds them, per page.
`StageVisiblePage` converts for you: its `pagePoint(_:info:)` turns a point in a page's frame
into a page point, `localRect(_:info:)` turns a rect back for drawing, and `viewportPoint(_:)`
gives the viewport point `StageCapability.viewportToPage(_:_:)` takes. Its `geometry(for:)`
includes the stage's view rotation as well as the page's own.

## Costs to know

- ``ToolModel`` reads the registered tools and the active tool ID, then asks `canUseTool`
  once per registered tool after each state revision it receives. A scroll is a revision.
  The number of calls depends on the plugins and tools you install.
- ``ThumbnailModel`` renders each page with the engine's thumbnail call, 512 pixels on the long
  side, and turns it to the page as shown. Its page list is a snapshot, so after a page edit make
  a new model from the new list.
- ``PDFReaderModel`` reads every page's `PageInfo` at each open, which grows with the page count.
