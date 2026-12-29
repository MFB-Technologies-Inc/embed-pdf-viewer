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

        // A match that wraps has one segment per line. Each segment's rect is in page space.
        foreach (var hit in await search.GetHitsAsync())
        {
            foreach (var segment in hit.Segments)
            {
                Console.WriteLine($"page {hit.PageIndex + 1}: box {segment.Rect}");
            }
        }

        // Step through hits the way a find bar does. Both wrap, and return null with no hits.
        var next = await search.NextHitAsync();
        var previous = await search.PreviousHitAsync();
        #endregion
    }

    public static async Task SearchRegex(SearchCapability search, string pattern)
    {
        #region search-regex
        try
        {
            var result = await search.SearchAsync(new SearchQuery(pattern) { Regex = true });
            Console.WriteLine($"{result.HitCount} hits");
        }
        catch (PdfException error) when (error.Code == PdfErrorCode.InvalidInput)
        {
            Console.WriteLine($"Check the pattern: {error.Message}");
        }
        #endregion
    }

    public static async Task HitsByPage(SearchCapability search)
    {
        #region hits-by-page
        // A results panel: the pages that have hits, and how many each has.
        foreach (var page in await search.GetPagesWithHitsAsync())
        {
            // Empty when a new search replaced this one in between.
            var hits = await search.GetHitsAsync(page);
            if (hits.Count > 0) Console.WriteLine($"page {hits[0].PageIndex + 1}: {hits.Count}");
        }
        #endregion
    }

    public static async Task HitColors(SearchCapability search, PageRef page, Action<PdfRect, string> fill)
    {
        #region hit-colors
        // The engine never draws hits into a page's pixels. These are the colors it suggests.
        var look = (await search.GetSettingsAsync()).Highlight;
        var active = await search.GetActiveHitAsync();
        foreach (var hit in await search.GetHitsAsync(page))
        {
            var isActive = active is not null && hit.Page == active.Page && hit.Start == active.Start;
            foreach (var segment in hit.Segments)
            {
                fill(segment.Rect, isActive ? look.ActiveColor : look.Color);
            }
        }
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

        // Load the page's text layout first. Without it nothing is under the point.
        await selection.EnsureLoadedAsync(page);

        // Select the word under a point in page space, then read what is selected.
        if (await selection.SelectWordAtAsync(page, new PdfPoint(120, 240)) && await selection.CanCopyAsync())
        {
            Console.WriteLine(await selection.ReadTextAsync());
        }

        // Rectangles to highlight on that page, in page space.
        var rects = await selection.GetRectsAsync(page);

        await selection.SelectAllAsync();
        await selection.ClearAsync();
        #endregion
    }

    public static async Task DragSelect(SelectionCapability selection, PageRef page, PdfPoint start, PageRef endPage, PdfPoint end)
    {
        #region drag-select
        // Press: anchors at the character under the point, and is false away from text.
        await selection.EnsureLoadedAsync(page);
        if (await selection.BeginGestureAtAsync(page, start))
        {
            try
            {
                // Each move. The end can be on another page.
                await selection.EnsureLoadedAsync(endPage);
                await selection.ExtendToAsync(endPage, end);
            }
            finally
            {
                // Release, also when a move failed. This is what raises SelectionEvent.Committed.
                await selection.EndGestureAsync();
            }
        }
        #endregion
    }

    public static async Task SelectFromCode(SelectionCapability selection, PageRef page)
    {
        #region select-from-code
        // Load the page first, or the selection has no rectangles yet and can't be marked.
        await selection.EnsureLoadedAsync(page);

        // The first 40 characters of a page.
        await selection.SelectAsync(new SelectionInput.Span(page, 0, 40));

        // A whole page.
        await selection.SelectPageAsync(page);
        #endregion
    }

    public static async Task SelectionMenu(SelectionCapability selection, Action<PageRef, PdfRect> showMenu, Action hideMenu, CancellationToken cancellationToken)
    {
        #region selection-menu
        await foreach (var change in selection.ObserveEvents(cancellationToken))
        {
            switch (change)
            {
                case SelectionEvent.Committed:
                    if (await selection.GetAnchorAsync() is { } anchor) showMenu(anchor.Page, anchor.Bounds);
                    break;
                case SelectionEvent.Cleared:
                    hideMenu();
                    break;
            }
        }
        #endregion
    }

    public static async Task<string> PageText(SelectionCapability selection, PageRef page)
    {
        #region page-text
        // An end past the last character stops at the end of the page.
        var wholePage = new SelectionTextRange(new(page, 0), new(page, int.MaxValue));
        var text = await selection.ReadTextAsync(wholePage);
        #endregion
        return text;
    }

    public static async Task DocumentText(PdfViewer viewer, DocumentInfo document, SelectionCapability selection, TextWriter output, IProgress<int> progress, CancellationToken cancellationToken)
    {
        #region document-text
        if (!await selection.CanCopyAsync(cancellationToken)) return;

        var pages = await viewer.GetPagesAsync(document, cancellationToken);
        foreach (var page in pages)
        {
            var range = new SelectionTextRange(new(page.Page, 0), new(page.Page, int.MaxValue));
            await output.WriteLineAsync(await selection.ReadTextAsync(range, cancellationToken));
            progress.Report(page.Index + 1);
        }
        #endregion
    }

    public static async Task SelectHit(SearchCapability search, SelectionCapability selection)
    {
        #region hit-text
        if (await search.GetActiveHitAsync() is { } found)
        {
            var range = new SelectionTextRange(
                new(found.Page, (long)found.Start), new(found.Page, (long)(found.Start + found.Count)));
            Console.WriteLine(await selection.ReadTextAsync(range));
        }
        #endregion

        #region jump-to-hit
        await search.UpdateSettingsAsync(new SearchSettingsPatch
        {
            Reveal = new SearchRevealPatch { Behavior = SearchScrollBehavior.Instant },
        });
        #endregion

        #region select-hit
        // A search hit selects as a text range.
        if (await search.GetActiveHitAsync() is { } hit)
        {
            await selection.SelectAsync(hit);
            if (await selection.CanCopyAsync()) Console.WriteLine(await selection.ReadTextAsync());
        }
        #endregion
    }

    public static async Task TapHit(StageCapability stage, SearchCapability search, PdfPoint tap)
    {
        #region tap-hit
        if (await stage.GetPageAtAsync(tap) is { } on)
        {
            var hits = await search.GetHitsAsync();
            for (var index = 0; index < hits.Count; index++)
            {
                if (hits[index].Page != on.Page || !hits[index].Segments.Any(s => Contains(s.Rect, on.Point))) continue;

                await search.GoToHitAsync(index); // makes it the active hit and scrolls to it
                break;
            }
        }

        static bool Contains(PdfRect rect, PdfPoint point) =>
            point.X >= rect.X && point.X <= rect.X + rect.Width
            && point.Y >= rect.Y && point.Y <= rect.Y + rect.Height;
        #endregion
    }

    public static async Task DragHandle(
        SelectionCapability selection, bool startHandle, IAsyncEnumerable<(PageRef Page, PdfPoint Point)> moves)
    {
        #region selection-handles
        var selected = await selection.GetSnapshotAsync();
        if (selected is not { Start: { } start, End: { } end }) return;

        // The other end has to stay put, so the drag starts a new selection there.
        var stays = startHandle ? end : start;
        var anchor = new PdfPoint(stays.Rect.X + (stays.Rect.Width / 2), stays.Rect.Y + (stays.Rect.Height / 2));
        var begun = false;

        try
        {
            await foreach (var (page, point) in moves)
            {
                await selection.EnsureLoadedAsync(page);
                if (!begun)
                {
                    // Until the finger is over text, the old selection stays as it is.
                    if (!await selection.IsOverTextAsync(page, point)) continue;
                    if (!await selection.BeginGestureAtAsync(stays.Page, anchor)) return;
                    begun = true;
                }
                await selection.ExtendToAsync(page, point);
            }
        }
        finally
        {
            if (begun) await selection.EndGestureAsync(); // raises SelectionEvent.Committed: show the menu again
        }
        #endregion
    }
}
