using EmbedPDF.Engine;

namespace DocsSamples;

// The narrow EmbedPDF.Engine package. This file imports only its namespace:
// several of its type names (PdfDocument, PageInfo, PdfException) also exist
// in the viewer's EmbedPDF namespace.
public static class EngineReader
{
    public static async Task Read(string path)
    {
        #region read
        await using var engine = await PdfEngine.CreateAsync();
        await using var document = await engine.OpenAsync(await File.ReadAllBytesAsync(path));

        foreach (var page in await document.GetPagesAsync())
        {
            Console.WriteLine($"page {page.Index.Value + 1}: {page.Size.Width}x{page.Size.Height} pt, {page.Rotation}");
        }

        var text = await document.GetTextAsync(new PageIndex(0));
        Console.WriteLine(text.Text);
        #endregion
    }

    public static async Task StartupFonts(byte[] pdf)
    {
        #region startup-font
        // The Linux packages bundle DejaVu Sans as 000-DejaVuSans.ttf beside your app. The engine
        // doesn't pick it up on its own: pass it, and any other you want, when you create it.
        var font = await File.ReadAllBytesAsync(Path.Combine(AppContext.BaseDirectory, "000-DejaVuSans.ttf"));
        await using var engine = await PdfEngine.CreateAsync(new PdfEngineOptions
        {
            StartupFonts = [new StartupFont("parity-dejavu", font) { FamilyName = "DejaVu Sans", Weight = 400, Fallback = true }],
        });

        await using var document = await engine.OpenAsync(pdf);
        var page = (await document.GetPagesAsync())[0];
        var image = await document.RenderAsync(page.Index, new RenderOptions { Scale = 1.5, Rotation = page.Rotation });
        #endregion
    }

    public static async Task Geometry(PdfDocument document)
    {
        #region geometry
        // PdfCharIndex counts the engine's character slots, Utf16Offset counts .NET string units.
        // Convert between them with TextGeometry, never by hand.
        var text = await document.GetTextAsync(new PageIndex(0));
        var geometry = await document.GetGeometryAsync(new PageIndex(0));

        var range = TextGeometry.GetCharacterRange(text, new Utf16Offset(0), new Utf16Offset((uint)Math.Min(5, text.Text.Length)));
        Console.WriteLine(TextGeometry.SliceText(text, range));
        foreach (var segment in TextGeometry.GetSegments(geometry, range))
        {
            Console.WriteLine(segment.Rect);
        }
        #endregion
    }

    public static async Task Render(PdfDocument document)
    {
        #region render
        // Straight-alpha RGBA8. The bytes stay valid after the document and engine are disposed.
        var page = (await document.GetPagesAsync())[0];
        var image = await document.RenderAsync(page.Index, new RenderOptions
        {
            Scale = 2,
            Rotation = page.Rotation,
            Background = RenderBackground.White,
        });
        Console.WriteLine($"{image.Width}x{image.Height}, {image.Stride} bytes a row");
        #endregion
    }

    public static async Task Search(PdfDocument document)
    {
        #region search
        // One call searches one bounded slice. Pass NextCursor back until it is null.
        string? cursor = null;
        do
        {
            var slice = await document.SearchLiteralAsync(new SearchOptions("revenue") { Cursor = cursor, Snippets = true });
            foreach (var match in slice.Matches)
            {
                Console.WriteLine($"page object {match.Page.ObjectNumber}: {match.Snippet?.Match}");
            }
            cursor = slice.NextCursor;
        }
        while (cursor is not null);
        #endregion
    }

    public static async Task Busy(PdfEngine engine, byte[] pdf)
    {
        #region busy
        // A full queue refuses at once with Code "Busy". Retry a bounded number of times.
        PdfDocument? opened = null;
        for (var attempt = 1; opened is null; attempt++)
        {
            try
            {
                opened = await engine.OpenAsync(pdf);
            }
            catch (PdfException error) when (error.Code == "Busy" && attempt < 3)
            {
                await Task.Delay(TimeSpan.FromMilliseconds(100 * attempt));
            }
        }

        await using var document = opened;
        var pages = await document.GetPagesAsync();
        #endregion
    }
}
