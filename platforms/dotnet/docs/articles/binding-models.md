# Binding the models to your UI

`EmbedPDF.Models` is the layer your views bind to. Each model is an `INotifyPropertyChanged`
class that follows the viewer for you, so a view reads properties and calls methods instead of
subscribing to event streams and re-reading state.

There's no UI package for .NET, and that's deliberate. .NET has several UI frameworks and no one
of them is the default, so the packages stop below the UI: the models reference no UI framework,
and any framework, or a console, binds them with the same code. The cost is real. Each app writes
its own page view, its tiling (<xref:EmbedPDF.Models.TiledPageModel> does the bookkeeping) and its
gesture plumbing. The Swift package's `EmbedPDFUI` target implements the same contract, and it's
a useful reference while you write yours.

## The pattern

Every model follows the same four rules, so once you've bound one you've bound them all:

- Properties raise `PropertyChanged`, and your framework's binding reads them.
- Actions are `...Async` methods that your framework's commands wrap.
- Lists are read-only snapshots, replaced whole with one notification. Rebind rather than diff.
- Images are <xref:EmbedPDF.PixelBuffer>s that you copy into your framework's bitmap, as
  [Getting started](getting-started.md#3-draw-the-page) shows.

Any binding engine reads a model through the interface alone. Here `model` is any of them:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/BindingModels.cs#notify)]

## The models

| Model | A view uses it for | Follows changes | Dispose |
|---|---|---|---|
| <xref:EmbedPDF.Models.PdfReaderModel> | [A whole reader](#open-a-document) | by itself | `await using` |
| <xref:EmbedPDF.Models.StageReaderModel> | [The pages](#show-the-pages) | `RunAsync` | yes |
| <xref:EmbedPDF.Models.TiledPageModel> | [A sharp page at a high zoom](rendering.md#zoom-in-far) | no: call `UpdateAsync` | `ReleaseAsync` |
| <xref:EmbedPDF.Models.RenderRevisions> | [Which pages to draw again](#draw-a-page-again-after-an-edit) | by itself | yes |
| <xref:EmbedPDF.Models.ThumbnailModel> | [Thumbnails](#show-thumbnails) | counts edits by itself; you load again | yes |
| <xref:EmbedPDF.Models.SearchModel> | [A find bar](#bind-a-find-bar) | `RunAsync` | no |
| <xref:EmbedPDF.Models.TextSelectionModel> | [Selected text](#bind-a-text-selection) | by itself | yes |
| <xref:EmbedPDF.Models.ToolModel> | [A tool picker](#bind-a-tool-picker) | `RunAsync` | no |
| <xref:EmbedPDF.Models.AnnotationModel> | [Whether to offer annotation tools](#bind-a-tool-picker) | `RunAsync` | no |
| <xref:EmbedPDF.Models.HistoryModel> | [Undo and redo](#bind-undo-and-redo) | `RunAsync` | no |
| <xref:EmbedPDF.Models.OutlineModel> | [An outline panel](#bind-an-outline-or-attachments-panel) | `RunAsync` | no |
| <xref:EmbedPDF.Models.AttachmentModel> | [An attachments panel](#bind-an-outline-or-attachments-panel) | `RunAsync` | no |
| <xref:EmbedPDF.Models.ViewerModel> | [The active document](#bind-the-open-document) | `RunAsync` | no |

There's no model for commands, panels or languages. [Commands and panels](commands-and-panels.md)
shows how to follow those from their capabilities.

## Threads

A model has one home `SynchronizationContext`: the one you pass its constructor, or else the one
current when you construct it. It keeps its state there and raises every `PropertyChanged` there,
including the ones a plugin event or an engine callback causes. So construct your models on the UI
thread and every notification arrives where your view can apply it. You may call a model from any
thread; it moves to its home context before it touches state. The exception is
`OutlineModel.ActivateAsync`: call it on the model's home context.

Without a context, as in a console app, the model makes a private one that runs its work one item
at a time on the thread pool. Notifications then arrive on pool threads, never two at once.

> [!IMPORTANT]
> On that private context, a `PropertyChanged` handler that throws rethrows on a pool thread and
> ends the process, as an unhandled exception on a UI dispatcher would. Catch what your handler
> can raise inside the handler.

## Open a document

<xref:EmbedPDF.Models.PdfReaderModel> is a whole reader in one model: it starts a viewer with the
plugins its <xref:EmbedPDF.Models.ReaderFeatures> need, opens one document at a time, and builds
the models a reader view shows. Here `pdf` is the document's bytes:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/BindingModels.cs#reader)]

Your view draws <xref:EmbedPDF.Models.PdfReaderModel.Phase>. None of the opens throw: a failure is
`ReaderPhase.Failed`. An open made while an earlier one is still loading supersedes it. The model
owns its viewer, and closing or disposing the model shuts the viewer down, so the capabilities and
models a session handed out stop working with it.

## What each feature installs

Each <xref:EmbedPDF.Models.ReaderFeatures> flag installs only the plugins it needs and fills one
property of the ready session. Every reader also installs the render and stage plugins, and fills
`Session.Reader`, the <xref:EmbedPDF.Models.StageReaderModel> a page view draws.

| Feature | Plugins | Session property |
|---|---|---|
| `Search` | search | `Search`, a <xref:EmbedPDF.Models.SearchModel> |
| `Selection` | interaction, selection | `Selection`, a <xref:EmbedPDF.Models.TextSelectionModel> |
| `Tools` | interaction, annotation | `Tools`, a <xref:EmbedPDF.Models.ToolModel> |
| `Links` | interaction, link | none: a tap activates a link, and the outcome arrives on `Session.Reader.ObserveLinkActivations` |

With `Tools`, the interaction plugin registers `Pointer`, `Pan` and `Zoom`, and the annotation
plugin registers its drawing tools, such as `Ink`, `Square`, `FreeText` and `Note`. The tools that
mark text, such as `Highlight`, are registered only when `Selection` is on too. The four measuring
tools are listed but draw nothing until you add the [`Measurement`
plugin](drawing-tools.md#measure). The default is `ReaderFeatures.All`, every flag above.

The features are fixed when you make the `PdfReaderModel`, so a user who upgrades gets a new model.
[Turning commands off](commands-and-panels.md#turn-commands-off) works at any time.

Leaving out `Tools` takes away the drawing tools only. Annotations already in the file still show,
because they're part of each page's picture. To hide them, render with
[`IncludeAnnotations`](rendering.md#annotations-and-form-fields) set to `Never`.

For a plugin no feature installs, pass `configure`, which adds to the reader's options. Then make
its model from `Session.Viewer` and `Session.Document`, as
[Getting started](getting-started.md#6-add-an-outline) does for the outline.

## Follow the document

Models that follow the document have a `RunAsync(CancellationToken)`. Start it when the view
appears and cancel its token when the view goes; it returns without throwing. A model's
properties are snapshots that `RunAsync` keeps fresh, so until its first read lands they hold
their starting values: <xref:EmbedPDF.Models.HistoryModel>'s `CanUndo`, for example, starts
`false`.

### When something fails

A model's actions and reads don't throw for a failure in the viewer. They set the model's `Error`,
a <xref:EmbedPDF.PdfException>, and your view shows it. In most models a later success clears it.
Three keep it longer:

- `SearchModel`, until a successful `SubmitSearchAsync` or `ClearAsync`.
- `TextSelectionModel`, until the next `DragBegan` or `ClearAsync`.
- `ThumbnailModel`, until the page that failed loads.

`PdfReaderModel` reports through `Phase` and `UnlockError` instead, and `RenderRevisions` and
`TiledPageModel` report nothing. An action whose token you cancel ends as an `operation-cancelled`
error there too, except `ThumbnailModel.LoadAsync`, which a scrolling list cancels all the time and
which leaves `Error` alone.

The tool, history, outline and attachment models run one action at a time and ignore a second one
asked for meanwhile. Disable their buttons while `Submitting`, or `Performing` on the last two, is
`true`.

## Dispose what you made

A model never disposes the viewer or the capabilities you pass it, so those stay yours. How to stop
one depends on how it follows changes, as [the table](#the-models) says:

- Cancel the token of a `RunAsync` model. There's nothing else to release.
- Dispose one that follows by itself. It also ends when the document closes or the garbage collector
  takes it, so a forgotten one doesn't leak, but it does the work until then.
- `StageReaderModel` needs both, because its `Revisions` count by themselves.
- Call `ReleaseAsync` on a `TiledPageModel` when its page scrolls away. Pages can share one
  <xref:EmbedPDF.RenderViewDemand>, and whoever created that disposes it.

`PdfReaderModel` made its viewer, so disposing it shuts all of that down, its session's models
included. Take the session from `Phase` each time rather than keeping it: after another open, the old
one's models are dead.

## Show the pages

<xref:EmbedPDF.Models.StageReaderModel> is the whole contract a page view implements. Here
`session` is the `Session` of the ready phase from above:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/BindingModels.cs#stage)]

The stage owns the scroll position. Your view never sets an offset: it reports its size and its
gestures, and draws `VisiblePages`, each at its `ScreenX` and `ScreenY`, rendered at
`StageReaderModel.RenderScale(...)`. Turn each page's picture by its `Transform.Rotation` degrees
clockwise, which holds the page's own rotation and the view's. Everything is in viewport units, with
the origin at the top left and y growing downward.

With the `Continuous` flow in a `Vertical` or `Horizontal` layout, `VisiblePages` also holds up to
two pages, or two spreads, on each side of the ones on screen, so you can have them ready before
they scroll in. In a grid or with `Paged` it holds what's shown, the other page of a spread that's
partly in view, and in a grid sometimes pages just beside the view. A page off screen has an empty
`VisibleRect`. Render those last, or at a lower scale, to save memory.

| When your view sees | It calls |
|---|---|
| Its size, and device pixels per unit | `SizeChangedAsync(width, height, displayScale)` |
| A finger's drag: its total translation, then its end velocity per second | `DragChangedAsync(x, y)`, `DragEndedAsync(vx, vy)`, `DragCancelledAsync()` |
| A pinch's total magnification around a point, then its end | `MagnifyChanged(scale, x, y)`, `MagnifyEndedAsync()` |
| A double tap | `DoubleTappedAsync(x, y)` |
| A tap | `Tapped(PointerInput)` |
| A mouse's drags, clicks and moves with no button down, and a finger's drag while `ForwardsDrags` is true | `PointerDown`, `PointerMoved`, `PointerUp(PointerInput)`, `PointerCancelled()` |
| The wheel | `Stage.WheelByAsync(...)` |

For a mouse, set `IsPanEnabled` to `false`. [With
StageReaderModel](viewing.md#with-stagereadermodel) has the reasons, what the model can't pass on,
such as a double-click, and why each page's text has to be loaded before a press can select it.

A point on a page overlay maps to page space with
<xref:EmbedPDF.Models.StageVisiblePageExtensions.PagePoint*>, and a rectangle comes back with
<xref:EmbedPDF.Models.StageVisiblePageExtensions.LocalRect*>. Both include the page's turn and the
view's, so make the overlay as big as the page looks, `Transform.ViewWidth` by `ViewHeight`, and don't
turn it. Given an
<xref:EmbedPDF.InteractionCapability>, the stage also sends pointer events to the active tool, and
given a <xref:EmbedPDF.LinkCapability> too, a tap on a link activates it. `PdfReaderModel` passes
both when its features install them.

### Draw a page again after an edit

`StageReaderModel.Revisions` is a <xref:EmbedPDF.Models.RenderRevisions>, a counter per page that
rises when an edit changes how the page looks. Keep the number you drew with and render again when
it differs. Without a stage, make one yourself from the document's
<xref:EmbedPDF.RenderCapability>.

## Bind a find bar

Here `search` is the document's <xref:EmbedPDF.SearchCapability>:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/BindingModels.cs#search-model)]

<xref:EmbedPDF.Models.SearchModel>'s properties are snapshots, refreshed after every change while
`RunAsync` runs. Read right after an action, a property can still hold the value from before it;
bind to it and the next notification brings the new value.

`SubmitSearchAsync` searches for the plain text. For match case, whole words or a pattern, call
<xref:EmbedPDF.SearchCapability.SearchAsync*> yourself with the [query](text.md#search-options) you want. The model
shows that search's hits all the same.

## Show thumbnails

The thumbnail and history models don't need a reader session. They work from a viewer you started
yourself: here `viewer` is a started <xref:EmbedPDF.PdfViewer> and `document` a
<xref:EmbedPDF.DocumentInfo> it opened.

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/BindingModels.cs#thumbnails)]

<xref:EmbedPDF.Models.ThumbnailModel> renders each page 512 pixels on its long side and turns it
to the page as shown. Its page list is a snapshot, so make a new model after a page edit that
rotates, inserts or removes pages.

To mark the page your user is on and go to the one they click, add the `Stage` plugin. `stage` is the
reader's <xref:EmbedPDF.Models.StageReaderModel> and `markCurrent` redraws your list and scrolls it to
that page:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/BindingModels.cs#thumbnail-strip)]

A page picker, for printing or extracting a few pages, needs no stage. Here `draw` shows one cell with its
picture and number, and `picked` is your code:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/BindingModels.cs#page-picker)]

An edit doesn't replace a thumbnail by itself. `GetRevision` rises for the page, and you call
`LoadAsync` again. Do the same when `GetImage` answers `null` for a page you loaded earlier: the
model keeps a limited number of pictures and drops the oldest.

## Bind undo and redo

This model takes the same `viewer` and `document`:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/BindingModels.cs#history-model)]

<xref:EmbedPDF.Models.HistoryModel>'s `UndoTitle` and `RedoTitle` are English. Without a
translator they're only "Undo" and "Redo". To name the change, pass the viewer's
<xref:EmbedPDF.I18nCapability> as `translator` and add a text for each change's key. The language
you add to has to be [registered](commands-and-panels.md#translate-your-interface) first:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/BindingModels.cs#history-titles)]

A change you gave no text reads "Undo change". The words "Undo" and "Redo" stay English, so in
another language build your own title from `UndoLabel` and `RedoLabel`, whose `Key` tells you which
texts to write.

## Bind a tool picker

<xref:EmbedPDF.Models.ToolModel> lists the document's tools and knows which one is active:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/BindingModels.cs#tool-model)]

`IsDisabled` is `true` for a tool the document or your scope doesn't allow, and for a moment for
every tool while a change is on its way. The snapshot tool is an exception: ask `CanSnapshotAsync`
on the render capability. The list has every tool, the pointer included, so pick the ones your
toolbar shows by id. For groups such as Annotate and Shapes, pick the ids of the group that's open, and
call `ActivateDefaultAsync` when your user goes to another group. The names come from [the standard
commands](commands-and-panels.md#draw-a-toolbar), or from you.

To decide whether to show annotation tools at all, <xref:EmbedPDF.Models.AnnotationModel> has
`CanRead` and `CanCreate`, and nothing else. For the annotations themselves, use
<xref:EmbedPDF.AnnotationCapability>, as [Annotations](annotations.md) shows.

## Bind a text selection

<xref:EmbedPDF.Models.TextSelectionModel> takes the document's <xref:EmbedPDF.SelectionCapability>.
Its `Rects` are the selected rectangles for each page. Draw them over the page through
<xref:EmbedPDF.Models.StageVisiblePageExtensions.LocalRect*>, which turns page space into the
overlay's.

They follow every selection, from the pointer tool, from Select All or from code. When your view
handles the drag itself, without the pointer hub, call `DragBegan`, `DragChanged` and
`DragEndedAsync`, with `SelectionStart.Word` for a long press.
[Select by dragging](text.md#select-by-dragging) compares the two.

## Bind an outline or attachments panel

<xref:EmbedPDF.Models.OutlineModel> gives a list view the tree as flat `Rows`, already without the
children of collapsed items. `ToggleAsync` opens and closes an item, `ActivateAsync` goes to its
destination, and `CurrentItem` is the one your user is reading. [Getting
started](getting-started.md#6-add-an-outline) builds a panel with it. `CreateAsync`, `UpdateAsync`,
`MoveAsync` and `DeleteAsync` edit the outline while `CanEdit` is `true`.

<xref:EmbedPDF.Models.AttachmentModel> does the same for attached files. Here `paths` are files your
user dropped on the panel:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/BindingModels.cs#attachment-model)]

If one file can't be read, none is attached. `DownloadAsync` gives you a file's bytes to save, and
when your own save fails, `FileOperationFailed` puts that in the same `Error`. Offer the buttons by
`CanAdd`, `CanDownload` and `CanRemoveSelection`.

## Bind the open document

<xref:EmbedPDF.Models.ViewerModel> follows the viewer rather than one document. Bind a window title
to `ActiveDocument` and an empty state to `DocumentCount`:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/BindingModels.cs#viewer-model)]

Both count a document that's still loading, waiting for a password, or that failed to open. Check
`ActiveDocument.Status`, and close a failed document to clear it. For a strip of tabs, read
<xref:EmbedPDF.PdfViewer.GetDocumentsAsync*> after each state revision, or use
[panes](commands-and-panels.md#show-documents-side-by-side).

## The whole picture

This example opens the PDF at `path`, follows the stage, feeds it the events a view would, and
runs a search. It works the same on a UI thread and with no synchronization context at all.

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/BindingModels.cs#whole-picture)]
