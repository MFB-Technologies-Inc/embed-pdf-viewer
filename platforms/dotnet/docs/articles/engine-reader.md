# The engine reader

`EmbedPDF.Engine` is a separate, narrower package: it opens a PDF from bytes and reads it. You get
page metadata, text with its character map, text geometry, rendering and literal search, and no
viewer state. It suits a server or a batch job that reads
PDFs and never shows or edits one. Its types live in the `EmbedPDF.Engine` namespace, apart from
the viewer's.

Here `path` is the PDF to read:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/EngineReader.cs#read)]

## Engine or viewer

Pick one per app. The two package families don't depend on each other, and each bundles its own
PDFium, so an app that loads both loads two copies and pays their memory twice.

Pick the engine reader when you only read. It's small, it has no plugins to choose, and it
bounds its own work: a full queue refuses a call at once instead of growing without limit.

Pick [the viewer](getting-started.md) for anything else. It reads text too: see
[Read a page's text](text.md#read-a-pages-text). The engine reader can't:

- write anything: no annotations, form filling, page edits, metadata changes or saves;
- search the whole document in one call, search by regular expression, or keep a search's state;
  each call searches one bounded slice and hands you a cursor for the next;
- open a file by path itself: you read the bytes and pass them;
- keep any viewer state: no selection, undo, outline navigation or events;
- run two requests on one engine at once. Each engine runs its requests one at a time, in order,
  on a thread of its own, so a slow render delays every request behind it. Create more engines
  to work in parallel.

## Get the package

The engine reader isn't on the viewer's package feed. Each release is a GitHub prerelease whose
tag starts `dotnet-engine-0.0.0-local-`, with one package per runtime identifier:

| RID | Package |
|---|---|
| `linux-arm64` | `EmbedPDF.Engine.0.0.0-local.linux-arm64.nupkg` |
| `linux-x64` | `EmbedPDF.Engine.0.0.0-local.linux-x64.nupkg` |
| `osx-arm64` | `EmbedPDF.Engine.0.0.0-local.osx-arm64.nupkg` |
| `win-x64` | `EmbedPDF.Engine.0.0.0-local.win-x64.nupkg` |

`osx-x64` isn't built. The Linux ones need glibc 2.35 or later, so they don't load on Alpine. Each
package carries the managed `net10.0` library and the native libraries for its RID, and needs no
other package. Every package has a `.sha256` file beside it; check it before you use the package.

All four have the same id and version, `EmbedPDF.Engine 0.0.0-local`, and only the file name
names the RID. NuGet can't tell them apart, so put only the package for the RID you build for in
a local folder, and add that folder as a feed:

```xml
<!-- nuget.config -->
<configuration>
  <packageSources>
    <add key="EmbedPDFLocal" value="./local-packages" />
  </packageSources>
</configuration>
```

```sh
dotnet add ./YourApp.csproj package EmbedPDF.Engine --version 0.0.0-local
```

The relative path resolves from the `nuget.config` file. If your app uses package source mapping,
map `EmbedPDF.Engine` to `EmbedPDFLocal` too. Build and publish for the package's RID, and deploy
the whole output folder: the native libraries, manifests and notices load from beside your app.
You don't set `LD_LIBRARY_PATH`.

> [!TIP]
> Each release also attaches `EmbedPDF-CSharp-Existing-App.md`, a step-by-step walkthrough for
> adding that release's `linux-arm64` package to an existing app, with the package's checksum and
> the exact commit it was built from.

## Fonts

Text in a font the PDF doesn't embed draws with a font installed on the machine, or with the
engine's built-in ones, which cover Western European text. For characters neither can draw, pass a
fallback font when you create the engine. The Linux packages bundle DejaVu Sans for this; the macOS
and Windows packages bundle none, so read a font of your own there. Here `pdf` is the document's
bytes:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/EngineReader.cs#startup-font)]

Fonts are registered before `CreateAsync` returns, and the engine copies their bytes, so you can
reuse the memory once it has. There's no way to add a font to a running engine.

`Fallback = true` puts a font among those tried for characters nothing else can draw, and without it
the font isn't used for them. Add one font for each script you expect, such as a Chinese one. An
installed font can still be used instead, so the same page can look different on two machines. Leave
`FamilyName` empty and `Weight` at 0 to read both from the file. Each `Key` must be different.

## Coordinates and indexes

Page geometry is in PDF points from the top left of the page's crop box, with y growing
downward, and in `double` throughout. A page's size is never swapped for its `/Rotate`: rotation
and `UserUnit` stay separate values on <xref:EmbedPDF.Engine.PageInfo>. The same type has the page's
`Label`, its `TabOrder`, and `PdfCropBox` in the file's own numbers. `Boxes` has the media, crop, bleed,
trim and art boxes in page space. The crop box is where page space starts, so it's always at 0, 0, and
the media box can start at a negative position. A box the file leaves out has its default from the PDF
standard: the media box for the crop box, and the crop box for the other three.

A page has two names. <xref:EmbedPDF.Engine.PageIndex> is its position from 0, and
`PageInfo.Reference` is its PDF object number, which doesn't shift when pages before it move.
Search matches name pages by reference.

Text has two kinds of index too, and neither converts to the other by arithmetic.
<xref:EmbedPDF.Engine.PdfCharIndex> counts the engine's character slots, which geometry and
selection use. <xref:EmbedPDF.Engine.Utf16Offset> counts units of the extracted .NET string. A
character that prints nothing takes a slot and no text, and a character outside the Basic
Multilingual Plane takes one slot and two UTF-16 units. Convert with
<xref:EmbedPDF.Engine.TextGeometry>. Here `document` is an open
<xref:EmbedPDF.Engine.PdfDocument>:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/EngineReader.cs#geometry)]

A run of turned or sheared text is an <xref:EmbedPDF.Engine.OrientedRun>, whose `Rotation` is in degrees
clockwise. An <xref:EmbedPDF.Engine.UprightRun> isn't turned. The viewer gives only a
segment's `Quad`, from which you'd work out the angle yourself.

To lay out a page at a zoom on a display, <xref:EmbedPDF.Engine.PageTransforms> does the
rounding and rotation math the viewer does. Fold a `UserUnit` other than 1 into its scales; it
doesn't apply it for you.

## Render

This renders the first page of `document`, an open <xref:EmbedPDF.Engine.PdfDocument>, on a white
background. A render leaves out the page's own rotation unless you pass it:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/EngineReader.cs#render)]

<xref:EmbedPDF.Engine.RgbaImage> is RGBA8 with straight alpha, rows `Stride` bytes apart. It owns
its bytes, so it stays valid after you dispose the document and the engine. `Area` says which
part of the page, in page space, the image shows. With `RenderBackground.Transparent`, alpha is 0
wherever the page draws nothing, which the viewer can't do.

## Search

This finds `revenue` in `document`, one slice at a time:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/EngineReader.cs#search)]

One call searches until it has covered `MaxPages` pages or found `MaxMatches` matches. Keep
calling with `NextCursor` until it's `null`. A cursor belongs to its document and query. By
default the comparison folds case, accents, ligatures and whitespace, so `Cafe` finds `Café`;
`MatchCase` and `MatchDiacritics` on <xref:EmbedPDF.Engine.SearchOptions> turn the first two off.
Any run of whitespace counts as one space, and `IgnoreWhitespace` drops it altogether, so `foo bar`
also finds `foobar`.

## When the engine is busy

Each engine admits a bounded amount of work: 16 requests and 256 MiB of arguments and payloads by
default, counted from the call until it finishes. A call past either limit fails at once with a
<xref:EmbedPDF.Engine.PdfException> whose `Code` is `Busy`; it doesn't wait for room. Decide how to
wait yourself. Here `engine` is a running <xref:EmbedPDF.Engine.PdfEngine> and `pdf` the document's
bytes:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/EngineReader.cs#busy)]

Change the limits with <xref:EmbedPDF.Engine.PdfEngineOptions>. The native engine's own budgets,
such as the largest PDF it opens and the most pixels one render may have, are in its `Limits`.

A call that's larger than the limit by itself, such as opening a PDF of 256 MiB or more, is `Busy`
on an idle engine too, and waiting never helps. Raise `MaxQueuedBytes`, and `MaxPayloadBytes` and
`MaxQueuedInputBytes` in `Limits`, for files that large.

## Errors and cancellation

Match a <xref:EmbedPDF.Engine.PdfException> on its `Code`, such as `DocPasswordRequired` or
`DocPasswordIncorrect`, not on its message. A cancelled call throws `OperationCanceledException`,
a call on a disposed engine or document `ObjectDisposedException`, and a page index past the last
page `ArgumentOutOfRangeException`.

> [!NOTE]
> Cancellation is cooperative. The engine stops at its next safe check, so a long PDFium call can
> delay it.

## Lifetime

Dispose a document to close it and free the engine's copy of its bytes; the close runs after
every request accepted before it. Dispose the engine with `await using`: it refuses new requests,
lets the accepted ones finish, then closes the native engine and every document still open on
it. An engine you forget to dispose starts the same shutdown from its finalizer.
