# Getting started

There's no UI package for .NET, so there are two ways in. A server or a batch job works with
<xref:EmbedPDF.PdfViewer> directly: steps 2 and 3 open, search and render a PDF. An app with a UI
binds its views to <xref:EmbedPDF.Models.PdfReaderModel>, which starts the viewer and builds the
models a reader needs: steps 4 to 6 build that up one feature at a time.

| You want | Use |
|---|---|
| A reader in your app, with your own views | `EmbedPDF.Models` on top of `EmbedPDF` |
| To open, change, fill in, sign or save PDFs from code | `EmbedPDF` |
| Only to read many PDFs on a server | [`EmbedPDF.Engine`](engine-reader.md), a separate package |

The engine is a native library in your app's process. A PDF is never uploaded, and everything here
works offline. The network is used only for what you ask for, such as opening a URL:
[What the viewer contacts](actions.md#what-the-viewer-contacts) has the whole list.

## 1. Install

Make a project, with the .NET 10 SDK or later:

```shell
dotnet new console -o ReadPdf
cd ReadPdf
```

The packages are files on the release [C# viewer
0.0.0-dotnet.12](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/releases/tag/0.0.0-dotnet.12),
which need no account. Download them into a folder and add it to your `nuget.config` as
[Installing](installing.md) shows, then reference the viewer:

```xml
<PackageReference Include="EmbedPDF" Version="0.0.0-dotnet.12" />
```

`EmbedPDF` brings the native engine with it, in `EmbedPDF.Runtime`, for `linux-x64`,
`linux-arm64`, `osx-arm64`, `osx-x64` and `win-x64`. There's nothing else to build or copy.

## 2. Read a PDF

Replace what's in `Program.cs`. Start it with the namespace, and `path`, the PDF file you want to open:

```csharp
using EmbedPDF;

var path = "report.pdf";
```

Then add this below, and start it with `dotnet run`:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/GettingStarted.cs#first-document)]

<xref:EmbedPDF.PdfViewer> is your handle to everything. It starts the engine on a thread of its
own, and every call you make on it is a `Task` you await, from any thread.

A plugin you don't name in <xref:EmbedPDF.PdfViewerOptions> isn't installed. Asking for it later
throws a <xref:EmbedPDF.PdfException> whose code is `unsupported`, so install what you call.

`OpenFileAsync` gives you a <xref:EmbedPDF.DocumentInfo>. You pass it to anything that works on
one document, including each plugin's accessor. The accessor returns a capability, such as
<xref:EmbedPDF.SearchCapability>, that you dispose when you're done with it.

### Change it and save a copy

This finds the first `invoice`, highlights it and writes a new file. Put it below the two lines at the
top of `Program.cs`, in place of the rest:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/GettingStarted.cs#marked-copy)]

The file you opened stays as it was. [Opening and saving](opening-and-saving.md#save) has the two kinds
of save, and how to replace a file safely.

## 3. Draw the page

`rendered` is the page the previous step rendered. Its image is a <xref:EmbedPDF.PixelBuffer>:
owned bytes that don't depend on the viewer, so they outlive it. Most UI frameworks want a
different byte order than the engine renders, so convert once and copy:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/GettingStarted.cs#pixels)]

> [!NOTE]
> There's no UI package for .NET. You copy the pixels into your framework's bitmap and draw it
> yourself. [Binding the models to your UI](binding-models.md) explains why, and what the models
> in `EmbedPDF.Models` do for you.

To write a page to a PNG file instead, see [Save a picture](rendering.md#save-a-picture).

## 4. Back a reader view

Add `EmbedPDF.Models` at the same version as `EmbedPDF`. <xref:EmbedPDF.Models.PdfReaderModel>
starts a viewer with the plugins its <xref:EmbedPDF.Models.ReaderFeatures> need, opens one
document at a time, and hands your view a session. Here `pdf` is the document's bytes:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/ReaderSteps.cs#reader-pages)]

`ReaderFeatures.None` gives you pages only. The default, `ReaderFeatures.All`, adds search, text
selection, tools and links. [Binding the models to your UI](binding-models.md#what-each-feature-installs)
lists what each feature installs and which session property it fills, and shows the page view
contract.

## 5. Add tools

`ReaderFeatures.Tools` fills `Session.Tools`, a <xref:EmbedPDF.Models.ToolModel>, so you never
make one yourself. It registers `Pointer`, `Pan` and `Zoom`, and the annotation tools such as
`Ink`, `Square`, `FreeText` and `Note`. `Highlight` and the others that mark text need
`ReaderFeatures.Selection` as well. The model is empty until it has read them:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/ReaderSteps.cs#reader-tools)]

`ToolId.BuiltIn` lists every tool id the SDK names, which is more than any one reader registers.

Zoom buttons and a page number come from the stage, which every reader has:
[Viewing](viewing.md#zoom) shows both.

## 6. Add an outline

The features cover search, selection, tools and links. For any other plugin, add it with
`configure` and make its model from the session's viewer and document. The outline, attachment
and history models work this way:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/ReaderSteps.cs#reader-outline)]

The model doesn't dispose the capability. The session's document closes with the next open, and its
viewer stops with a close, so make the model again for each session.

## 7. Choose plugins yourself

Without the reader model, install plugins by setting more options. The chained
<xref:EmbedPDF.PdfViewerOptionsBuilder> reads well once the list grows:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Plugins.cs#builder)]

[Plugins](plugins.md) lists what each one needs beside it.

## 8. Talk to the viewer

The viewer tells you what changed through event streams. Each one is an `IAsyncEnumerable<T>`
that you read with `await foreach` and end by cancelling its token, which throws
`OperationCanceledException` out of the loop. Here `viewer` is the viewer
from step 2, and `stop` is a token you cancel when you no longer want events:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Concepts.cs#document-events)]

## Run the sample app

[`EmbedPDF.Sample.Console`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/tree/0.0.0-dotnet.12/platforms/dotnet/samples/EmbedPDF.Sample.Console)
is a complete console app: it opens a PDF, searches it, writes page 1 as a PNG, adds a square, saves,
and runs a script. Check out the tag `0.0.0-dotnet.12` in a clone, so that the sample matches the
packages, and copy `platforms/dotnet/samples` out of it, since the repository asks for one exact SDK
version. Put the `nuget.config` and the folder from [Installing](installing.md) in the copy,
with all five packages of the release in the folder. Then, in the copy, name a PDF that has the word
"the" in it and a folder for the results:

```shell
dotnet run --project EmbedPDF.Sample.Console -p:EmbedPdfVersion=0.0.0-dotnet.12 -- report.pdf out
```

Each step prints a line that starts with `PASS`.

## Test your code

A test uses the viewer as your app does, with no window. The test project gets the native library with
`EmbedPDF`, from a reference of its own or through your app's project. Create a viewer in each test with
`await using` and `PdfViewer.CreateAsync`, and open a small PDF from bytes. Each viewer has an engine of
its own, so tests can run side by side.

## Change something

| To change | Go to |
|---|---|
| Your views' colors and theme | [Theme your views](commands-and-panels.md#theme-your-views) |
| The layout, the spacing or the zoom | [Viewing](viewing.md#layout) |
| The color of search hits or selected text | [Settings](concepts.md#settings) |
| Which commands and tools a person has | [Turn commands off](commands-and-panels.md#turn-commands-off), [permissions](permissions.md#choose-a-scope) |
| A command, or one of your own | [Add your own command](commands-and-panels.md#add-your-own-command) |
| A tool, or one of your own | [Drawing tools](drawing-tools.md#change-what-a-tool-draws), [make a tool](drawing-tools.md#make-a-tool) |
| Your panels, dialogs and menus | [Track open panels](commands-and-panels.md#track-open-panels) |
| The words and the language | [Translate your interface](commands-and-panels.md#translate-your-interface) |

## Next steps

- [Opening and saving](opening-and-saving.md): streams, URLs, passwords and save modes.
- [Concepts](concepts.md): coordinates, identity, permissions, events, errors and threading.
- [Permissions](permissions.md): what a person may do, and how to limit it.
- [Commands and panels](commands-and-panels.md): a toolbar, shortcuts and buttons of your own.
- [Binding the models to your UI](binding-models.md): the observable models a view binds to.
- [Dependency injection](dependency-injection.md): `services.AddEmbedPdf(...)`.
- [The engine reader](engine-reader.md): a narrower package for servers that only read PDFs.
- [Known gaps](known-gaps.md): what the packages can't do yet.
