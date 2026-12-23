# EmbedPDF for .NET

EmbedPDF opens, renders, searches, annotates and signs PDF documents from .NET 10, on a native
engine that ships inside the packages. You reference `EmbedPDF` for the viewer and add
`EmbedPDF.Models` when your UI binds to observable state, `EmbedPDF.Extensions.DependencyInjection`
when you register the viewer with a service collection, and `EmbedPDF.Scripting.Jint` when your
documents run JavaScript. `EmbedPDF.Engine` is a separate, narrower reader: open, page metadata,
text, geometry, rendering and literal search, with no viewer state. The
[API reference](xref:EmbedPDF) covers every public type in those five packages.

Start with [Getting started](articles/getting-started.md). It reads a PDF with the viewer,
then backs a reader view with `PdfReaderModel` and adds tools and an outline one step at a time.
[Installing](articles/installing.md) covers the package feed and its token.

To back a UI, read [binding the models to your UI](articles/binding-models.md),
[dependency injection](articles/dependency-injection.md) and
[commands and panels](articles/commands-and-panels.md).

To work with a PDF's content, start with [opening and saving](articles/opening-and-saving.md),
[viewing](articles/viewing.md), [rendering](articles/rendering.md), [text](articles/text.md) and
[document structure](articles/document-structure.md). [Annotations](articles/annotations.md) leads
on to [drawing tools](articles/drawing-tools.md), [stamps](articles/stamps.md),
[export and import](articles/import-export.md) and [syncing](articles/sync.md) them.
[Forms and signatures](articles/forms-and-signatures.md) leads on to
[designing forms](articles/designing-forms.md), [signature workflows](articles/signature-workflows.md)
and [actions and scripts](articles/actions.md). Read [redaction](articles/redaction.md) before you
redact anything: how you save decides whether the content is gone.

[Concepts](articles/concepts.md) has the rules every plugin shares,
[permissions](articles/permissions.md) covers who may do what, [plugins](articles/plugins.md) maps
each one to its reader feature and model, and [the engine reader](articles/engine-reader.md) covers
the narrower read-only package. [Known gaps](articles/known-gaps.md) lists what isn't there yet.
