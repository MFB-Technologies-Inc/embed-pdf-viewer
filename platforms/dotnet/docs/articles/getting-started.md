# Getting started

This guide opens a PDF from .NET 10, searches it and renders its first page, then shows where to
go next.

## 1. Install

The packages come from a GitHub Packages NuGet feed, which needs a token even to read. Add the
feed to your `nuget.config` as [Installing](installing.md) shows, then reference the viewer:

```xml
<PackageReference Include="EmbedPDF" Version="0.0.0-dotnet.<n>" />
```

`EmbedPDF` brings the native engine with it, in `EmbedPDF.Runtime`, for `linux-x64`,
`linux-arm64`, `osx-arm64`, `osx-x64` and `win-x64`. There's nothing else to build or copy.

## 2. Show a PDF

Here `path` is the PDF file you want to open:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/GettingStarted.cs#first-document)]

<xref:EmbedPDF.PdfViewer> is your handle to everything. It starts the engine on a thread of its
own, and every call you make on it is a `Task` you await, from any thread.

A plugin you don't name in <xref:EmbedPDF.PdfViewerOptions> isn't installed. Asking for it later
throws a <xref:EmbedPDF.PdfException> whose code is `unsupported`, so install what you call.

`OpenFileAsync` gives you a <xref:EmbedPDF.DocumentInfo>. You pass it to anything that works on
one document, including each plugin's accessor. The accessor returns a capability, such as
<xref:EmbedPDF.SearchCapability>, that you dispose when you're done with it.

## 3. Draw the page

`rendered` is the page the previous step rendered. Its image is a <xref:EmbedPDF.PixelBuffer>:
owned bytes that don't depend on the viewer, so they outlive it. Most UI frameworks want a
different byte order than the engine renders, so convert once and copy:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/GettingStarted.cs#pixels)]

> [!NOTE]
> There's no UI package for .NET. You copy the pixels into your framework's bitmap and draw it
> yourself. [Binding the models to your UI](binding-models.md) explains why, and what the models
> in `EmbedPDF.Models` do for you.

## 4. Make it yours

Install more plugins by setting more options. The chained
<xref:EmbedPDF.PdfViewerOptionsBuilder> reads well once the list grows:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Plugins.cs#builder)]

[Plugins](plugins.md) lists what each one needs beside it.

## 5. Talk to the viewer

The viewer tells you what changed through event streams. Each one is an `IAsyncEnumerable<T>`
that you read with `await foreach` and end by cancelling its token. Here `viewer` is the viewer
from step 2, and `stop` is a token you cancel when you no longer want events:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Concepts.cs#document-events)]

## Next steps

- [Opening and saving](opening-and-saving.md): streams, URLs, passwords and save modes.
- [Concepts](concepts.md): coordinates, identity, permissions, events, errors and threading.
- [Binding the models to your UI](binding-models.md): the observable models a view binds to.
- [Dependency injection](dependency-injection.md): `services.AddEmbedPdf(...)`.
- [The engine reader](engine-reader.md): a narrower package for servers that only read PDFs.
