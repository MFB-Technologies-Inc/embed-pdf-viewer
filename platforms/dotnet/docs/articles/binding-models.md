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

## Threads

A model has one home `SynchronizationContext`: the one you pass its constructor, or else the one
current when you construct it. It keeps its state there and raises every `PropertyChanged` there,
including the ones a plugin event or an engine callback causes. So construct your models on the
UI thread and every notification arrives where your view can apply it. You may call a model from
any thread; it moves to its home context before it touches state.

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
plugin registers its drawing and markup tools, such as `Ink`, `Highlight`, `Square`, `FreeText`
and `Note`. The default is `ReaderFeatures.All`, every flag above.

For a plugin no feature installs, pass `configure`, which adds to the reader's options. Then make
its model from `Session.Viewer` and `Session.Document`, as
[Getting started](getting-started.md#6-add-an-outline) does for the outline.

## Follow the document

Models that follow the document have a `RunAsync(CancellationToken)`. Start it when the view
appears and cancel its token when the view goes; it returns without throwing. A model's
properties are snapshots that `RunAsync` keeps fresh, so until its first read lands they hold
their starting values: <xref:EmbedPDF.Models.HistoryModel>'s `CanUndo`, for example, starts
`false`.

## Show the pages

<xref:EmbedPDF.Models.StageReaderModel> is the whole contract a page view implements. Here
`session` is the `Session` of the ready phase from above:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/BindingModels.cs#stage)]

The stage owns the scroll position. Your view never sets an offset: it reports its size and its
gestures, and draws `VisiblePages`, each at its `ScreenX` and `ScreenY`, rendered at
`StageReaderModel.RenderScale(...)`. Everything is in viewport units, with the origin at the top
left and y growing downward.

| When your view sees | It calls |
|---|---|
| Its size, and device pixels per unit | `SizeChangedAsync(width, height, displayScale)` |
| A drag's total translation, then its end velocity per second | `DragChangedAsync(x, y)`, `DragEndedAsync(vx, vy)`, `DragCancelledAsync()` |
| A pinch's total magnification around a point, then its end | `MagnifyChanged(scale, x, y)`, `MagnifyEndedAsync()` |
| A double tap | `DoubleTappedAsync(x, y)` |
| Pointer events while `ForwardsDrags` is true, and taps | `PointerDown`, `PointerMoved`, `PointerUp(PointerInput)`, `PointerCancelled()`, `Tapped(PointerInput)` |

A point on a page overlay maps to page space with
<xref:EmbedPDF.Models.StageVisiblePageExtensions.PagePoint*>. Given an
<xref:EmbedPDF.InteractionCapability>, the stage also sends pointer events to the active tool, and
given a <xref:EmbedPDF.LinkCapability> too, a tap on a link activates it. `PdfReaderModel` passes
both when its features install them.

## Bind a find bar

Here `search` is the document's <xref:EmbedPDF.SearchCapability>:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/BindingModels.cs#search-model)]

<xref:EmbedPDF.Models.SearchModel>'s properties are snapshots, refreshed after every change while
`RunAsync` runs. Read right after an action, a property can still hold the value from before it;
bind to it and the next notification brings the new value.

## Show thumbnails

The thumbnail and history models don't need a reader session. They work from a viewer you started
yourself: here `viewer` is a started <xref:EmbedPDF.PdfViewer> and `document` a
<xref:EmbedPDF.DocumentInfo> it opened.

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/BindingModels.cs#thumbnails)]

<xref:EmbedPDF.Models.ThumbnailModel> renders each page 512 pixels on its long side and turns it
to the page as shown. Its page list is a snapshot, so make a new model after a page edit that
rotates, inserts or removes pages.

## Bind undo and redo

This model takes the same `viewer` and `document`:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/BindingModels.cs#history-model)]

<xref:EmbedPDF.Models.HistoryModel>'s `UndoTitle` and `RedoTitle` are English. To word them
yourself, build your own text from `UndoLabel` and `RedoLabel`.

## The whole picture

This example opens the PDF at `path`, follows the stage, feeds it the events a view would, and
runs a search. It works the same on a UI thread and with no synchronization context at all.

```csharp
using EmbedPDF;
using EmbedPDF.Models;

// On the UI thread, so the models' notifications arrive there.
await using var reader = new PdfReaderModel(ReaderFeatures.Search | ReaderFeatures.Links);
await reader.OpenAsync(File.ReadAllBytes(path));
if (reader.Phase is not ReaderPhase.Ready ready) return;

var pages = ready.Session.Reader;
using var shown = new CancellationTokenSource();
var following = pages.RunAsync(shown.Token); // for as long as the view shows the document
pages.PropertyChanged += (_, e) =>
{
    if (e.PropertyName == nameof(StageReaderModel.VisiblePages)) Console.WriteLine($"{pages.VisiblePages.Count} pages in view");
};

// What the view's own events turn into.
await pages.SizeChangedAsync(800, 600, displayScale: 2);
await pages.DragChangedAsync(0, -120);
await pages.DragEndedAsync(0, -900);
pages.Tapped(new PointerInput(400, 300) { Kind = PointerKind.Mouse });

var search = ready.Session.Search!;
search.Text = "the";
await search.SubmitSearchAsync();
Console.WriteLine(search.Summary); // "1 of 985"

shown.Cancel();
await following;
```
