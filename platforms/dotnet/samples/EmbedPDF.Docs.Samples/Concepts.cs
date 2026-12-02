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

    public static async Task Permissions(PdfViewer viewer, DocumentInfo document)
    {
        #region permissions
        // Ask before you offer an action. A refused call throws PdfErrorCode.PermissionDenied.
        if (await viewer.AllowsAsync(DocumentPermission.Print, document))
        {
            Console.WriteLine("printing is allowed");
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
            }
        }
        #endregion
    }

    public static async Task PluginEvents(SearchCapability search, CancellationToken stop)
    {
        #region plugin-events
        // Every capability has its own ObserveEvents stream with the same rules.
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
            var result = await search.SearchAsync(new SearchQuery("total"), cancellationToken: timeout.Token);
            Console.WriteLine($"{result.HitCount} hits");
        }
        catch (OperationCanceledException)
        {
            Console.WriteLine("the search took longer than 5 seconds");
        }
        #endregion
    }
}
