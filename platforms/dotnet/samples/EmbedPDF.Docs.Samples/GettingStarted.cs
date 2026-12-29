using EmbedPDF;

namespace DocsSamples;

public static class GettingStarted
{
    public static async Task FirstDocument(string path)
    {
        #region first-document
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
        #endregion
    }

    public static async Task MarkedCopy(string path)
    {
        #region marked-copy
        await using var viewer = await PdfViewer.CreateAsync(new PdfViewerOptions
        {
            Search = new SearchConfig(),
            Interaction = true, // Annotation needs it
            Annotation = "",
        });
        var document = await viewer.OpenFileAsync(path);

        using var search = await viewer.GetSearchAsync(document);
        await search.SearchAsync(new SearchQuery("invoice"));

        if (await search.GetActiveHitAsync() is { } hit)
        {
            // One quad for each line the match covers.
            using var annotations = await viewer.GetAnnotationAsync(document);
            await annotations.CreateAsync(
                new HighlightAnnotationDraft([.. hit.Segments.Select(segment => segment.Quad)]), hit.Page);

            await File.WriteAllBytesAsync("marked.pdf", await viewer.SaveAsync(document));
        }
        #endregion
    }

    public static void Pixels(RenderedPage rendered)
    {
        #region pixels
        // The engine renders RGBA8 with straight alpha. Convert once if your framework's bitmap
        // wants BGRA, premultiplied, then copy with the destination's own row stride.
        var image = rendered.Image.ToFormat(PixelFormat.Bgra8).ToPremultiplied();
        var bitmap = new byte[image.Width * image.Height * 4];
        image.CopyPixelsTo(bitmap, destinationStride: image.Width * 4);
        #endregion
    }
}
