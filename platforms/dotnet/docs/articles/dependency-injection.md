# Dependency injection

`EmbedPDF.Extensions.DependencyInjection` registers one <xref:EmbedPDF.PdfViewer> with an
`IServiceCollection`, so the rest of your app takes the viewer as a constructor parameter. Add the
package beside `EmbedPDF`, at the same version.

## Register the viewer

`AddEmbedPdf` takes the same builder you'd use to create a viewer yourself. Here `path` is a PDF
file:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DependencyInjection.cs#register)]

The viewer and its options are singletons. The container creates the viewer on first resolve and
disposes it with the container.

> [!IMPORTANT]
> A resolved viewer isn't started. Call <xref:EmbedPDF.PdfViewer.StartAsync*> once before any
> other call on it, for example from a hosted service's `StartAsync`.
>
> Await it. Nothing checks that it's done, so when you forget it, or don't wait, there's no error that
> says so: an open runs while the plugins have had no setup. `PdfViewer.CreateAsync` can't go wrong
> that way, since it returns a started viewer.

Start it while the app starts, not at the first open. That loads the native library and sets up the
plugins, which needs no document, so your user's first open doesn't wait for it.

Only the viewer is registered. Take a document's capabilities from the viewer, and dispose them
yourself. Construct [the models](binding-models.md#threads) on your UI thread, because a container
that resolves one elsewhere gives it the wrong thread. Callbacks you set on the viewer, such as
<xref:EmbedPDF.PdfViewer.SetPlatform*> and <xref:EmbedPDF.PdfViewer.SetCommandsPlatform*>, go beside
`StartAsync`.

> [!NOTE]
> <xref:EmbedPDF.Models.PdfReaderModel> starts a viewer of its own and never uses this one. Pick one
> or the other for a window.

## Register options you built elsewhere

When the options come from your own configuration code, pass them in whole. Here `services` is
your collection and `options` a <xref:EmbedPDF.PdfViewerOptions>:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DependencyInjection.cs#options)]

A second `AddEmbedPdf` adds nothing: the first registration stands, as with the framework's own
`Add...` helpers.

## Logging

When your options keep the default null logger and the container has an `ILoggerFactory`, the
viewer logs through a logger from that factory, under the `EmbedPDF.PdfViewer` category. That's
where you'll see the exceptions your callbacks throw that the viewer logs and drops. To log
somewhere else, set <xref:EmbedPDF.PdfViewerOptions.Logger> yourself.

## Disposal

The container disposes the viewer synchronously when it's disposed synchronously. That's safe:
<xref:EmbedPDF.PdfViewer.Dispose*> runs disposal on the thread pool and blocks until it ends,
so it doesn't deadlock a thread that owns a synchronization context. Prefer `await using` on the
provider, as the example does.
