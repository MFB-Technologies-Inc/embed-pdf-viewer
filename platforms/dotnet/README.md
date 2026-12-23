<!-- Generated from docs/content/native/dotnet/package-readme.mdx by docs/content/scripts/readmes.mjs. Edit there, then run `pnpm readme:sync`. -->

# EmbedPDF for .NET 10

These packages open, render, search, annotate, fill and sign PDF documents from .NET 10, on a
native engine that ships inside the packages.

## Install

The packages come from a GitHub Packages NuGet feed, which needs a token with `read:packages`
even to read. Add the feed to your `nuget.config` as
[Installing](https://mfb-technologies-inc.github.io/embed-pdf-viewer/universal/docs/native/dotnet/articles/installing) shows, then reference the viewer:

```xml
<PackageReference Include="EmbedPDF" Version="0.0.0-dotnet.<n>" />
```

## Quick start

Here `path` is the PDF to open. [Getting started](https://mfb-technologies-inc.github.io/embed-pdf-viewer/universal/docs/native/dotnet/articles/getting-started) walks through
each line.

```csharp
using EmbedPDF;

// Install only the plugins you call. Each is off until you set it.
await using var viewer = await PdfViewer.CreateAsync(new PdfViewerOptions
{
    Search = new SearchConfig(),
    Render = new RenderConfig(),
});

var document = await viewer.OpenFileAsync(path);
Console.WriteLine($"{document.Name}: {document.PageCount} pages");

// Plugins are reached per document. Each capability is IDisposable.
using var search = await viewer.GetSearchAsync(document);
var result = await search.SearchAsync(new SearchQuery("invoice"));
Console.WriteLine($"{result.HitCount} hits ({result.Status})");

using var render = await viewer.GetRenderAsync(document);
var firstPage = (await viewer.GetPagesAsync(document))[0];
var rendered = await render.RenderPageAsync(firstPage.Page, new RenderPageOptions { Scale = 2, Rotation = firstPage.Geometry.Turn });
Console.WriteLine($"page 1 rendered at {rendered.Width}x{rendered.Height} pixels");

await viewer.CloseAsync(document);
```

## Documentation

[Full documentation](https://mfb-technologies-inc.github.io/embed-pdf-viewer/universal/docs/native/dotnet/)
