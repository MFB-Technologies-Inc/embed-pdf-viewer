# EmbedPDF for .NET

EmbedPDF opens, renders, searches, annotates and signs PDF documents from .NET 10, on a native
engine that ships inside the packages. You reference `EmbedPDF` for the viewer and add
`EmbedPDF.Models` when your UI binds to observable state, `EmbedPDF.Extensions.DependencyInjection`
when you register the viewer with a service collection, and `EmbedPDF.Scripting.Jint` when your
documents run JavaScript. `EmbedPDF.Engine` is a separate, narrower reader: open, page metadata,
text, geometry, rendering and literal search, with no viewer state. The
[API reference](xref:EmbedPDF) covers every public type in those five packages.

Start with [Getting started](articles/getting-started.md), which opens, searches and renders a
PDF in a page of code. [Installing](articles/installing.md) covers the package feed and its
token, and [Concepts](articles/concepts.md) the rules every plugin shares. Each other article
takes one area: [opening and saving](articles/opening-and-saving.md),
[plugins](articles/plugins.md), [text](articles/text.md),
[annotations](articles/annotations.md), [forms and signatures](articles/forms-and-signatures.md),
[document structure](articles/document-structure.md),
[binding the models to your UI](articles/binding-models.md),
[dependency injection](articles/dependency-injection.md) and
[the engine reader](articles/engine-reader.md). [Known gaps](articles/known-gaps.md) lists what
isn't there yet.
