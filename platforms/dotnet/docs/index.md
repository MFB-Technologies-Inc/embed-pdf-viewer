# EmbedPDF for .NET

EmbedPDF opens, renders, searches, annotates and signs PDF documents from .NET 10, on a native
engine that ships inside the packages. You reference `EmbedPDF` for the viewer and add
`EmbedPDF.Models` when your UI binds to observable state, `EmbedPDF.Extensions.DependencyInjection`
when you register the viewer with a service collection, and `EmbedPDF.Scripting.Jint` when your
documents run JavaScript. `EmbedPDF.Engine` is a separate, narrower reader: open, page metadata,
text, geometry, rendering and literal search, with no viewer state. The
[API reference](xref:EmbedPDF) covers every public type in those five packages.
