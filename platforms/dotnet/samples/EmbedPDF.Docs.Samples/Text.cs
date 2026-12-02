using EmbedPDF;

namespace DocsSamples;

public static class Text
{
    public static async Task Search(PdfViewer viewer, DocumentInfo document)
    {
        #region search
        using var search = await viewer.GetSearchAsync(document);

        var result = await search.SearchAsync(new SearchQuery("revenue") { MatchCase = false, WholeWord = true });
        Console.WriteLine($"{result.HitCount} hits");

        // Hits carry their page and their bounds in page space.
        foreach (var hit in await search.GetHitsAsync())
        {
            Console.WriteLine($"page {hit.PageIndex + 1} at {hit.Bounds}");
        }

        // Step through hits the way a find bar does. Both wrap, and return null with no hits.
        var next = await search.NextHitAsync();
        var previous = await search.PreviousHitAsync();
        #endregion
    }

    public static async Task FindAll(SearchCapability search)
    {
        #region find-all
        // Every hit in page order, touching no search state. Each hit carries the text around it
        // when the document permits copying text, and none when it doesn't.
        var hits = await search.FindAllAsync(new SearchQuery("net income"));
        foreach (var hit in hits)
        {
            if (hit.Snippet is { } snippet)
            {
                Console.WriteLine($"page {hit.PageIndex + 1}: {snippet.Before}[{snippet.Matched}]{snippet.After}");
            }
        }
        #endregion
    }

    public static async Task Selection(PdfViewer viewer, DocumentInfo document, PageRef page)
    {
        #region selection
        // Selection needs the Interaction plugin installed beside it.
        using var selection = await viewer.GetSelectionAsync(document);

        // Select the word under a point in page space, then read what is selected.
        if (await selection.SelectWordAtAsync(page, new PdfPoint(120, 240)))
        {
            Console.WriteLine(await selection.ReadTextAsync());
        }

        // Rectangles to highlight on that page, in page space.
        var rects = await selection.GetRectsAsync(page);

        await selection.SelectAllAsync();
        await selection.ClearAsync();
        #endregion
    }

    public static async Task SelectHit(SearchCapability search, SelectionCapability selection)
    {
        #region select-hit
        // A search hit selects as a text range.
        if (await search.GetActiveHitAsync() is { } hit)
        {
            await selection.SelectAsync(hit);
            Console.WriteLine(await selection.ReadTextAsync());
        }
        #endregion
    }
}
