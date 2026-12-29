using EmbedPDF;

namespace DocsSamples;

public static class Concepts
{
    public static async Task Coordinates(PdfViewer viewer, DocumentInfo document)
    {
        #region coordinates
        // Page space is PDF points (1/72 inch) from the top left of the unrotated page, y down.
        // PageGeometry maps between page space and the rotated page you display.
        var page = (await viewer.GetPagesAsync(document))[0];
        var geometry = page.Geometry;

        var onScreen = geometry.ToDisplay(new PdfPoint(72, 72));
        var backOnPage = geometry.ToPage(onScreen);
        Console.WriteLine($"{geometry.PageSize} rotated {geometry.Rotation} shows as {geometry.DisplaySize}");
        #endregion
    }

    public static PdfRect Overlay(PageInfo page, PdfRect box, double imageWidth)
    {
        #region overlay
        // Points on the unrotated page, to the page as shown, to pixels of the image you draw.
        var geometry = page.Geometry;
        var shown = geometry.ToDisplay(box);
        var scale = imageWidth / geometry.DisplaySize.Width;
        var pixels = new PdfRect(shown.X * scale, shown.Y * scale, shown.Width * scale, shown.Height * scale);
        #endregion
        return pixels;
    }

    public static PdfPoint Click(PageInfo page, PdfPoint click, double imageWidth)
    {
        #region click
        var scale = imageWidth / page.Geometry.DisplaySize.Width;
        var onPage = page.Geometry.ToPage(new PdfPoint(click.X / scale, click.Y / scale));
        #endregion
        return onPage;
    }

    public static (PdfPoint, PdfRect) FromFileNumbers(
        double x, double y, double left, double top, double right, double bottom, double cropLeft, double cropTop)
    {
        #region from-file-numbers
        var point = new PdfPoint(x - cropLeft, cropTop - y);
        var box = new PdfRect(left - cropLeft, cropTop - top, right - left, top - bottom);
        #endregion
        return (point, box);
    }

    public static void FileNumbers(PdfRect box, double cropLeft, double cropTop)
    {
        #region file-numbers
        // The file's own numbers: y grows upward, and the crop box can start anywhere.
        var left = cropLeft + box.X;
        var top = cropTop - box.Y;
        var right = left + box.Width;
        var bottom = top - box.Height;
        #endregion
    }

    public static void StoredRefs(int pageNumber, int annotationNumber)
    {
        #region stored-refs
        // Stored earlier: page.PageObjectNumber, and the number of the annotation's ref.
        var page = new PageRef(pageNumber);
        var annotation = new AnnotationRef.ObjectNumber(page, annotationNumber);
        #endregion
    }

    public static async Task Identity(PdfViewer viewer, DocumentInfo document, PageRef bookmarked)
    {
        #region identity
        // The ref names the page itself; ask for its index when you need a number to show.
        var index = await viewer.GetPageIndexAsync(bookmarked, document);
        Console.WriteLine(index < 0 ? "that page was deleted" : $"page {index + 1}");
        #endregion
    }

    public static async Task Permissions(PdfViewer viewer, DocumentInfo document)
    {
        #region permissions
        // Ask before you offer an action. A refused call throws PdfErrorCode.PermissionDenied.
        if (!await viewer.AllowsAsync(DocumentPermission.TextCopy, document))
        {
            Console.WriteLine("text may not be copied");
        }

        if (!await viewer.CanDownloadAsync(document))
        {
            Console.WriteLine("this document may not be saved");
        }
        #endregion
    }

    public static async Task DocumentEvents(PdfViewer viewer, CancellationToken stop)
    {
        #region document-events
        // A subscription keeps every event until you read it. Cancel the token to end it.
        await foreach (var change in viewer.ObserveDocumentEvents(stop))
        {
            switch (change)
            {
                case DocumentEvent.Opened opened:
                    Console.WriteLine($"opened {opened.Document.Name}");
                    break;
                case DocumentEvent.Locked locked:
                    Console.WriteLine($"{locked.DocumentId} needs a password");
                    break;
                case DocumentEvent.OpenFailed failed:
                    Console.WriteLine($"{failed.DocumentId} failed: {failed.Error.Message}");
                    break;
                case DocumentEvent.Closed closed:
                    Console.WriteLine($"closed {closed.DocumentId}");
                    break;
                case DocumentEvent.ActiveChanged active:
                    Console.WriteLine($"active: {active.DocumentId ?? "none"}");
                    break;
                case DocumentEvent.PagesChanged pages:
                    Console.WriteLine($"pages changed in {pages.DocumentId}");
                    break;
            }
        }
        #endregion
    }

    public static async Task StateRevisions(PdfViewer viewer, HistoryCapability history, CancellationToken stop)
    {
        #region state-revisions
        // Subscribe before the first read, so a change made during it still arrives.
        var revisions = viewer.ObserveStateRevisions(stop);
        var canUndo = await history.CanUndoAsync(stop);
        Console.WriteLine($"can undo: {canUndo}");
        await foreach (var _ in revisions)
        {
            var now = await history.CanUndoAsync(stop);
            if (now == canUndo) continue;
            canUndo = now;
            Console.WriteLine($"can undo: {canUndo}");
        }
        #endregion
    }

    public static async Task ReportedErrors(PdfViewer viewer, CancellationToken stop)
    {
        #region reported-errors
        await foreach (var error in viewer.ObserveReportedErrors(stop))
        {
            Console.WriteLine($"{error.Code}: {error.Detail}");
        }
        #endregion
    }

    public static async Task Settings(StageCapability stage)
    {
        #region settings
        // A patch changes the members you set and leaves the rest.
        await stage.UpdateSettingsAsync(new StageSettingsPatch { Spread = StageSpreadMode.Odd });
        Console.WriteLine((await stage.GetSettingsAsync()).Spread);

        // Back to what the viewer's options said.
        await stage.ResetSettingsAsync();
        #endregion
    }

    public static async Task PluginEvents(SearchCapability search, CancellationToken stop)
    {
        #region plugin-events
        // Most capabilities have an ObserveEvents stream of their own with the same rules.
        await foreach (var change in search.ObserveEvents(stop))
        {
            if (change is SearchEvent.ProgressChanged progress)
            {
                Console.WriteLine($"{progress.PagesSearched}/{progress.PageCount} pages, {progress.HitCount} hits");
            }
        }
        #endregion
    }

    public static async Task Errors(PdfViewer viewer, DocumentInfo document)
    {
        #region errors
        try
        {
            using var redaction = await viewer.GetRedactionAsync(document);
        }
        catch (PdfException error) when (error.Code == PdfErrorCode.Unsupported)
        {
            // The plugin isn't in this viewer's options.
            Console.WriteLine($"{error.Name}: {error.Detail}");
        }

        using var search = await viewer.GetSearchAsync(document);
        try
        {
            // Always demands snippets, which a document that forbids copying text refuses.
            var hits = await search.FindAllAsync(new SearchQuery("total"), ContentInclusion.Always);
        }
        catch (PdfException error) when (error.Code == PdfErrorCode.PermissionDenied)
        {
            Console.WriteLine($"the document refuses this: {error.Detail}");
        }
        #endregion
    }

    public static async Task Cancellation(SearchCapability search)
    {
        #region cancellation
        // Every call takes a CancellationToken last. Long reads and writes pass it to the engine,
        // which stops at its next check.
        using var timeout = new CancellationTokenSource(TimeSpan.FromSeconds(5));
        try
        {
            var hits = await search.FindAllAsync(new SearchQuery("total"), cancellationToken: timeout.Token);
            Console.WriteLine($"{hits.Count} hits");
        }
        catch (OperationCanceledException)
        {
            Console.WriteLine("the search took longer than 5 seconds");
        }
        #endregion
    }
}
