# Rendering

Turn pages into images: whole pages, details, thumbnails and snapshots, and keep them current.

Install the render plugin, and ``RenderCapability`` draws any page of a document to a `CGImage`:

@Snippet(path: "EmbedPDF/Snippets/Rendering/RenderPagesToImages")

You need these calls for exports, previews and your own page views. A reader view
(<doc:ViewingPages>) renders its pages by itself, at the display's own pixels. During a pinch it scales the picture it has, and
draws a sharp one once the zoom has rested. The old picture stays until the new one is there, so a page never flashes blank.

## Choose the size

``RenderCapability/renderPage(_:options:)`` takes a `RenderPageOptions` with either a `width` in
pixels or a `scale` in pixels per PDF point. With both, `width` wins, and with neither the scale
is 1. The height follows from the page's shape. For a sharp image on screen, multiply the width in
points by the display scale, as the sample does for a 3x screen.

| Option | Default | What it sets |
| --- | --- | --- |
| `width` | none | The image's width in pixels. After a turn it's the turned image's width, and with a `rect` that part's |
| `scale` | 1 | Pixels per PDF point |
| `rect` | the whole page | The part to draw, in page points |
| `rotation` | none | A clockwise turn. 90 and 270 swap width and height |
| `includeAnnotations`, `includeFormFields` | drawn when the session may read them | See below |

A ``RenderedPage`` has the `image`, its `width` and `height` in pixels, and its `scale` in pixels per point. Both sides are
rounded to whole pixels, at least 1, so the scale down the page can differ from `scale` by a fraction. You can lay out a page before
its image arrives: ``PageGeometry/displayCGSize`` and ``PageGeometry/toDisplay(_:)-(CGRect)`` need no render. The engine here draws any size you ask
for, so ``RenderCapability/renderPolicy()`` always answers `.continuous`.

The `CGImage` uses sRGB with 8 bits per component in RGBA order and straight alpha.
A ``RenderedPage`` owns its pixels, at 4 bytes each, so it stays valid after the document closes.
A 1200 by 1600 image takes 7.7 MB, and doubling the width makes that four times as much. An image
whose pixels pass 2 GiB fails with ``PDFError/Code/operationFailed``.

A render is unrotated unless you pass a `rotation`. The page's ``PageGeometry/turn`` draws it the
way it shows; <doc:Concepts> has the rest on turned pages.

## Render part of a page

Set `rect`, in page points, to draw only that part. Raise `scale` with it, and you get a sharp
detail without paying for the whole page at that scale. The rect is cut at the page's edges, and
one that misses the page throws ``PDFError/Code/invalidInput``.

## Match pixels to the page

A search hit or an annotation is in page points, and a place on your picture is in pixels. The picture's width over the
shown page's width is the scale between them, and ``PageGeometry`` handles the turn:

@Snippet(path: "EmbedPDF/Snippets/Rendering/MatchPixelsToThePage")

Both functions expect the whole page, rendered with `rotation: info.geometry.turn`. For an unturned part of a page
that you rendered with `scale` and a `rect` inside the page, a pixel `(x, y)` is the page point `(rect.x + x / scale, rect.y + y / scale)`.

## Leave out annotations or form fields

By default a render draws annotations and form fields when the session may read them.
`includeAnnotations` and `includeFormFields` change that: `false` leaves the layer out, and `true`
throws ``PDFError/Code/permissionDenied`` instead of leaving out one it may not draw. Setting
`includeAnnotations` to `false` leaves form fields out too, unless you set `includeFormFields` to
`true`.

The thumbnail and epoch calls take the same choice as a ``ContentInclusion``.

A render follows the flags for the screen, not for paper: it draws an annotation whose `print` flag is off, and leaves
out one with `noView`. Hidden ones are never drawn. All three flags count for form fields too.

A reader view always draws the annotations and form fields the session may read: neither `PDFReaderView` nor
`StageReaderView` has an option to leave them out. To show pages without them, give the viewer a scope
without `doc.annotate.read` and `doc.forms.read`, which also ends editing them, or draw the pages yourself with
`includeAnnotations: false`.

For a form kiosk, include `doc.annotate.read` alongside `doc.render`, `doc.forms.read` and
`doc.forms.fill` to show instructions in notes and free-text boxes. Without that read permission, those
annotations disappear from the page even though the user can still fill in the form.
See <doc:FormData>.

## Render several pages

``RenderCapability/renderPages(_:options:concurrency:)`` renders up to `concurrency` pages at a
time, 4 by default. A page that fails doesn't stop the others: the ``RenderBatchResult`` has the
images in `applied` and the failures in `failed`, each in the order you gave the pages. Every image is in memory at once, so for a long
document call it with a few pages at a time and write each group out before the next.

Cancelling the task throws ``PDFError/Code/operationCancelled``, and you get no partial result.

## What's cached

Views and direct calls can reuse the same cached image for a whole, unturned page in one
open document. Match the pixel width, included layers, epoch, format and explicit quality.
Budget about 128 MiB of cache per open document. Crops and turned images bypass the cache,
so keep your own copies if you need them again.

## Save as PNG or JPEG

The package has no image encoder. Hand the `CGImage` to ImageIO, as `pngData` does above, or pass
`UTType.jpeg` for a JPEG. The `format` and `quality` render settings don't encode the image.

Unpainted paper renders as opaque white. There's no option for another background or for
transparency.

## Render thumbnails

``RenderCapability/renderThumbnail(_:includeAnnotations:includeFormFields:)`` draws the whole page
with its long side at 512 pixels. It needs only `doc.render.thumbnail`, so a document that forbids
full rendering can still show its thumbnails. That lets someone find a page by its layout.
Ordinary text may be hard to read, but large type can still be legible. Only grant thumbnail
access to pages the user may see. Check with ``RenderCapability/canRenderThumbnail()``.

`ThumbnailModel` in `EmbedPDFModels` caches them, turned to the way each page shows. `EmbedPDFUI`
draws a `ThumbnailStrip` or single `ThumbnailCell`s from it. The strip highlights the page you
pass as `current` but doesn't scroll to it. This one is built from cells so that it can, and a tap
moves the reader:

@Snippet(path: "EmbedPDF/Snippets/Rendering/ShowPageImages", slice: "strip")

The sample centers the current thumbnail. Omit `anchor: .center` from `proxy.scrollTo` to
scroll only as far as needed and leave a visible thumbnail where it is.

> Note: Page labels such as "iv" or "A-1" aren't available. ``PageInfo`` has only the zero-based
> `index`, so show `index + 1`.

## Show one page in SwiftUI

`PageImageView` in `EmbedPDFUI` renders a page when it's on screen and again when its `scale` or
`revision` changes. Give `SinglePage` a new identity whenever you switch documents. Two files
can use the same page object number. In a ready session, use the reader as the identity.

```swift
SinglePage(render: render, info: info)
  .id(ObjectIdentifier(session.reader))
```

Without a reader, use an ID your app creates for each open. Give each open its own
`PagePreviews` too.

@Snippet(path: "EmbedPDF/Snippets/Rendering/ShowPageImages", slice: "singlePage")

The trailing closure is what shows until the first image arrives, a spinner when you leave it out.
A page whose first render fails shows "Page unavailable". `onPhase` reports `.began`, `.painted`
and `.settled`. A render that ends without `.painted` has failed, and the phase doesn't carry the
error; call ``RenderCapability/renderPage(_:options:)`` yourself when you need it.

Apply `.background(.white)` and `.shadow(radius: 3)` to the fitted view for a paper edge.
The picture has no search highlights. To draw your own, turn each hit rectangle with
`info.geometry.toDisplay(_:)` and scale it to the fitted width as in the pixel example above.
`SearchHighlightOverlay` needs a reader's `StageVisiblePage` as well as the page info and search
model.

It's a picture and takes no touches: links, text selection, form fields and annotation tools don't work in it. Use a
`StageReaderView` where they should.

In a `StageReaderView`, `pageBackground(_:)` sets the placeholder and `onPagePhase(_:)` reports the
same phases for each page. No call gives a page's state in between. Nothing reports that a render is slow, so time it from `.began` if you
want to say so.

## Redraw after a change

Edits that change page content, annotations or fields invalidate the affected pages, including
edits received through sync. The reader and thumbnails redraw them. Rotating a page doesn't
invalidate it, so after you rotate, insert or delete pages, make a new
`ThumbnailModel` from ``PDFViewer/pages(of:)``. For your own images, `RenderRevisions` in `EmbedPDFModels` counts each
page's invalidations, or follow `.invalidated` in ``RenderCapability/events``.
``RenderCapability/renderEpoch(_:includeAnnotations:includeFormFields:)`` is a number that rises
when a page's pixels change, which makes it a good cache key.

``RenderCapability/invalidate(_:scope:)`` forces a redraw of the pages you name, or of every page.
The scope is `.content` unless you pass `.annotations` or `.fields`, which leave alone the renders
that don't draw that layer.

For previews of your own, subscribe before the first render. Write results don't give you a
general list of pages to redraw. Use the pages and scope in `.invalidated` instead.

@Snippet(path: "EmbedPDF/Snippets/Rendering/KeepPreviewsCurrent")

`.completed` and `.failed` on the same stream name one picture by its page and cache key, with the error for a failure. They
don't say which view asked for it. After you set a form value, go by the invalidated pages too: ``FormSetValueResult`` doesn't list
the boxes that look different now. Nor can you read a form box's stored pictures for each of its states. Render the page.

## Take a snapshot

The snapshot tool turns a box dragged on a page into an image, and a click takes the whole page.
It needs the interaction plugin, and both `doc.render` and `doc.content.copy`; check with
``RenderCapability/canSnapshot()``. For a registered snapshot tool, `canUseTool(_:)` can
return `true` even when the session may not take a snapshot.

Keep the picture and share button in a view keyed to the ready session. When the document
closes, the stream can end without sending a final `nil`.

@Snippet(path: "EmbedPDF/Snippets/Rendering/TakeASnapshot")

Activate ``ToolID/snapshot``, and ``RenderCapability/snapshotChanges`` delivers a
``RenderSnapshot`` for each box, or `nil` when it's cleared. Picking another tool clears it.
A box stays on the page where the drag began. If you cross onto another page, the reader
keeps the last point it received on the first one. Use the snapshot's `page` and `rect` in
page points to label the capture.

The picture starts rendering when the box is taken, whether you use it or not, and
``RenderSnapshot/image()`` waits for it. It's turned as the page is shown, at 2 pixels per point unless you
change the `snapshot.scale` setting, and made smaller when it would pass 16 million pixels. It holds the annotations and
form fields the user may read, edits made just before included. Get the image before the document closes.

``RenderCapability/snapshot()`` reads the one held now, and ``RenderCapability/clearSnapshot()`` lets it go. The standard commands
`snapshot:copy`, `snapshot:save` and `snapshot:clear` put buttons on it (<doc:Commands>), and the box is the place to put
them under.

No view draws the box, which is why the sample does. ``RenderCapability/snapshotBox(on:)`` has it
in page points while it's dragged and after. The sample uses the accent for the dashed edge
and the accent at 8% opacity for the fill. To follow `snapshot.boxLook`, parse and validate
the `#rrggbb` strings in your drawing code. A box replaces both colors. Supply both `fill` and
`stroke` to retain custom colors. An omitted color goes back to its accent default.

## Change the settings

At startup, `RenderConfig` accepts only `fullPage` and `debug`. Once a document is open, use
``RenderCapability/updateSettings(_:)`` for tiles, snapshot scale or any other setting below.
The change applies to every open document in the viewer. A direct
``RenderCapability/renderPage(_:options:)`` still uses the size you request.

| Setting | Default | What it does |
| --- | --- | --- |
| `fullPage.maxWidth` | 640 | Width budget for the whole-page image under the tiles, in pixels, in `TiledPageImage` and surfaces of your own. Higher is sharper before tiles arrive and needs them later, but the first picture takes longer, and it costs memory for every visible page |
| `fullPage.quantize` | `.exact` | `.ladder(widths:)` rounds up to the next available width, stopping at the largest. The budget filters the list. If every width exceeds it, the smallest survives |
| `tiles` | on | Sharp detail over the visible part. `.off` saves memory and leaves zoomed pages soft |
| `tiles` `size` | 512 | Side of a tile, in pixels |
| `tiles` `maxScale` | 128 | Sharpest scale a tile is drawn at |
| `tiles` `prefetch.margin` | 0.5 | How far past the visible part to render ahead. Lower saves memory and shows more blank edges in a fast scroll |
| `tiles` `prefetch.velocityBias` | `true` | Renders further ahead in the direction of the scroll |
| `tiles` `settleMs` | 150 | How long a zoom rests before new tiles are drawn |
| `snapshot.scale` | 2 | Pixels per point of a snapshot |
| `debug` | `false` | Writes what the plugin renders, and why, to standard error, which Xcode's console shows |

`format`, `quality`, `slowAfterMs` and `snapshot.boxLook` are stored but have no visible effect in
the package's views.

`StageReaderView` picks the size of its whole-page image itself, up to the pixels of a 4096 by 4096
image (64 MB), and uses the tiles for detail past that. Tiles load from the middle of the visible part outward, and then the
ones just past the edge. A screen of them takes about the same memory at any zoom.

## Draw pages on your own surface

A reader view can't hand its page pictures to a drawing layer of yours. What follows replaces its page view.

Most apps should use `StageReaderView`, or `TiledPageImage` for a single deeply zoomed page. Its model
stays blank for a session without `doc.annotate.read` unless you pass `includeAnnotations: false`. When
neither fits, ``RenderCapability/viewDemand(_:)`` gives you the plan they work from. Tell the
``RenderViewDemand`` what's visible with
``RenderViewDemand/setDemand(_:_:includeAnnotations:includeFormFields:)``, ask
``RenderViewDemand/plan(_:)`` which tiles to paint, and fetch each with
``RenderViewDemand/tileImage(_:key:)``. Each tile's `rect` is in unturned page points.
Apply the same turn and scale to the page image, tiles and overlay.
Call ``RenderViewDemand/markPainted(_:key:)`` once a tile
is on screen, so that the plan can retire what it replaces, and ``RenderViewDemand/dispose()`` when
the surface goes away. The memory stays held if you don't.

## Permissions

| To do this | The session needs |
| --- | --- |
| Render a page or part of one | `doc.render` |
| Render a thumbnail | `doc.render.thumbnail`, which `doc.render` includes |
| Draw annotations | `doc.annotate.read` as well |
| Draw form fields | `doc.forms.read` as well |
| Take a snapshot | `doc.render` and `doc.content.copy` |

``RenderCapability/canRender()`` answers for a full render. Ask it first to tell a page the user may not see from one that
failed. In a reader without `doc.render`, pages keep their size and place and scroll as usual, with no picture. Refusing
snapshots doesn't stop a screenshot. A refused call throws
``PDFError/Code/permissionDenied``, and <doc:Permissions> covers where the scopes come from.
