# Rendering

The `Render` plugin turns a page into pixels. What you get is a
<xref:EmbedPDF.RenderedPage>, whose `Image` is a <xref:EmbedPDF.PixelBuffer>: bytes you own, which
outlive the viewer.

The examples take `viewer`, a started <xref:EmbedPDF.PdfViewer> with `Render` installed,
`document`, an open <xref:EmbedPDF.DocumentInfo>, `page`, a <xref:EmbedPDF.PageRef>, and `render`,
the document's <xref:EmbedPDF.RenderCapability>.

## Render a page

`info` is the page's <xref:EmbedPDF.PageInfo> from `GetPagesAsync`, `widthOnScreen` how wide you'll
draw the page, in your framework's units, and `pixelRatio` the display's device pixels in one unit:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Rendering.cs#page)]

Leave `pixelRatio` out and the page looks soft on a high-density display. `Width` is in pixels, and
the height follows. `Scale` is the other way to say it, in pixels per PDF point: 1 is 72 pixels an
inch, and 2 is 144. `Width` wins when you set both, and with neither the scale is 1.

A page is drawn on opaque white. There's no option for another color or for a transparent
background.

Without `Rotation` you get the page unturned, even when the file says it shows turned. Pass the
page's own `Turn`, as above, or turn the picture afterwards with `PageGeometry.ToDisplay`. The value
is the whole turn and isn't added to the page's own. `Width` is the turned picture's width.

`Rect` picks a part of the page, in page space:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Rendering.cs#region)]

A rectangle that hangs over the page's edge is cut to the page. One that misses the page throws
`invalid-input`.

A picture you render is only a picture: it has no selection, links or tools until you send its [pointer
events](plugins.md#the-pointer-hub) to the interaction plugin. [Overlays](concepts.md#coordinates) are
yours to draw from the page's `Geometry`.

### Annotations and form fields

By default the picture has both, when the document lets you read them. `ContentInclusion` changes
that:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Rendering.cs#layers)]

| Value | Draws the layer |
|---|---|
| `WhenPermitted` | When the permission allows it, and otherwise leaves it out with no error |
| `Always` | Yes, and throws `permission-denied` when it isn't allowed |
| `Never` | No |

### What it costs

A pixel is 4 bytes. A Letter page at a scale of 2 is 1224 by 1584 pixels, which is 7.8 MB, and at
300 pixels an inch it's 34 MB. Doubling the scale takes four times the memory. Render what the
screen shows and drop the picture when its page scrolls away.

An open document also keeps up to 128 MiB of its recent whole-page pictures, so asking again for the
same page at the same width is cheap. A part of a page or a turned picture is drawn every time. If
your view does its own scaling, <xref:EmbedPDF.PageRenderResolution> picks widths in steps of 128
pixels, so a small change of size doesn't start a new render.

## Render several pages

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Rendering.cs#batch)]

One page that fails doesn't stop the others: it's in `Failed` with its error. `concurrency` is how
many pages are in progress at once, 4 by default. A batch holds all its pictures until it returns,
which is why the example takes 8 pages at a time. One set of options serves every page, so the
pictures come back unturned: turn each with its page's `Geometry.ToDisplay`. Cancelling throws, and
you get none of that batch.

## Thumbnails

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Rendering.cs#thumbnail)]

A thumbnail is the whole page, 512 pixels on its long side and not turned. You can't choose
another size. It needs only the `doc.render.thumbnail` permission, so it can work where a full
render is refused. For a list of them, <xref:EmbedPDF.Models.ThumbnailModel> keeps the last 128 and
turns each to match its page; see [Show thumbnails](binding-models.md#show-thumbnails).

## Save a picture

The packages have no image encoder. In a desktop app, copy the pixels into your framework's bitmap,
as [Draw the page](getting-started.md#3-draw-the-page) does, and use its PNG or JPEG encoder. On a
server or in a console app, .NET's own `ZLibStream` is enough for a PNG. `info` is a page from
`GetPagesAsync`:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Rendering.cs#save-png)]

This is all of `PngWriter`:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Rendering.cs#png-writer)]

It writes every row unfiltered, so its files are larger than an image library's. Use a library
when size matters, or for JPEG and WebP. The `Format` and `Quality` render settings don't change
this: what you get is always raw pixels.

There's no printing API either. [Save the document](opening-and-saving.md#save) and give the file to
the system's print path, or render the pages at the printer's resolution and print the pictures. A
picture shows what the screen does: an annotation with its `Print` flag off is in it, and a
print-only one with `NoView` isn't. Print the file when those flags matter.

## Keep pictures up to date

An edit makes a picture stale. `shown` is the set of pages on screen, and `redraw` renders one and
draws it:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Rendering.cs#watch)]

<xref:EmbedPDF.Models.RenderRevisions> keeps the same thing as a number for each page, for a view
that binds to one. When something changed that the engine can't know about, call
<xref:EmbedPDF.RenderCapability.InvalidateAsync*>: with no arguments it makes every page's picture
stale. Turning a page in the file raises nothing here either: if you pass `Rotation`, draw again on
<xref:EmbedPDF.DocumentEvent.PagesChanged> too.

There's no state for "loading" or "failed". Draw a blank page at the right size from
<xref:EmbedPDF.PageInfo> until your render returns, and keep the old picture while a new one is on
its way. `RenderPageAsync` throws a <xref:EmbedPDF.PdfException> when a render fails.

## Zoom in far

At a high zoom, a whole page has more pixels than you want to hold. A tiled page has a small
picture of all of it, with sharp tiles over the part that shows.
<xref:EmbedPDF.Models.TiledPageModel> keeps both for one page.

`page` is a <xref:EmbedPDF.PageInfo> here. `deviceScale` is device pixels per PDF point at the
current zoom, `visible` the part of the page on screen, in page space, and `draw` your drawing
call:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Rendering.cs#tiles)]

Draw `Base` stretched over the page, then each tile's `Image` at its `Rect`, in order. Both are for
the page before its rotation, so turn the finished drawing as one.

`UpdateAsync` returns when the tiles have settled, or after five seconds. Don't hold up your UI for
it: the properties change as pictures arrive. The model doesn't watch for edits, so call it again
after an `Invalidated` event. A render that fails doesn't throw here, and its picture is just
missing.

> [!IMPORTANT]
> Pass `includeAnnotations: false` when the document doesn't allow `doc.annotate.read`. The model
> asks for annotations outright, so without that the page stays empty.

`StageReaderModel` doesn't use tiles. Its `RenderScale` caps a whole page at 4096 by 4096 pixels,
64 MiB, and the page gets softer past that zoom.

If you need more control, <xref:EmbedPDF.RenderViewDemand> is what the model is built on:
`SetDemandAsync` says what shows, `GetPlanAsync` which tiles to paint, `GetTileImageAsync` gives
one tile's pixels, and `MarkPaintedAsync` lets the coarser tile under it go.

## Settings

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Rendering.cs#settings)]

These steer what a view paints. `RenderPageAsync` always gives you the size you ask for. They
apply to every document in the viewer, and `RenderConfig` takes only `FullPage` and `Debug`.

| Setting | What it does | Default |
|---|---|---|
| `FullPage.MaxWidth` | The widest whole-page picture under the tiles. More is sharper before tiles arrive, and costs memory for every page on screen | `640` |
| `Tiles` | `RenderTilesPatch.Off` paints whole pages only | On |
| `Tiles.Size` | A tile's side in pixels | `512` |
| `Tiles.MaxScale` | The most pixels per point a tile has | `128` |
| `Tiles.Prefetch` | How far around the visible part tiles load, as a share of it | `0.5` |
| `Tiles.SettleMs` | The wait after a zoom before new tiles load | `150` |
| `Snapshot.Scale` | Pixels per point in a snapshot | `2` |

The engine's own render policy, which can hold renders to fixed sizes, isn't a setting. You can read
it with <xref:EmbedPDF.RenderCapability.GetRenderPolicyAsync*> but not set it. The engine in these
packages answers `Continuous`, which is any size.

## Take a snapshot

The snapshot tool copies a part of a page as a picture. It needs `Interaction` installed beside
`Render`. `interaction` is the document's <xref:EmbedPDF.InteractionCapability>, and `copy` puts the
picture on your framework's clipboard:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Rendering.cs#snapshot)]

A drag takes the box and a click takes the whole page. The picture is turned the way the page is
shown. It stops at 16 million pixels: a larger box comes out at a lower scale. The tool stays on,
so call `ActivateDefaultToolAsync` after one snapshot if that suits your app.

Your view sends the pointer to the tool, through `StageReaderModel` or
[the pointer hub](plugins.md#the-pointer-hub), and draws the box: `GetSnapshotBoxAsync` is its
rectangle in page space. The box stays after the release, until the next press, a change of tool or
`ClearSnapshotAsync`, which drops the last snapshot. A new drag or a change of tool also drops a
picture that isn't ready yet, so switch tools only once you have it.

## Permissions

| To | A document has to allow | Ask |
|---|---|---|
| Render a page | `doc.render` | `CanRenderAsync` |
| Render a thumbnail | `doc.render.thumbnail`, which `doc.render` includes | `CanRenderThumbnailAsync` |
| Draw annotations | `doc.annotate.read` | |
| Draw form fields | `doc.forms.read` | |
| Take a snapshot | `doc.render` and `doc.content.copy` | `CanSnapshotAsync` |

See [Permissions](concepts.md#permissions) for where these come from.
