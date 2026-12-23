using EmbedPDF;

namespace DocsSamples;

public static class Redaction
{
    public static async Task Redact(string path, string redactedPath)
    {
        #region redact
        await using var viewer = await PdfViewer.CreateAsync(new PdfViewerOptions
        {
            Interaction = true, Annotation = "", Search = new SearchConfig(), Redaction = new RedactionConfig(),
        });
        var document = await viewer.OpenFileAsync(path);

        // Marks are annotations, so wait until the plugin has read the ones the file has.
        using var annotations = await viewer.GetAnnotationAsync(document);
        await annotations.WhenSyncedAsync();

        using var redaction = await viewer.GetRedactionAsync(document);
        var marks = await redaction.MarkMatchesAsync(new SearchQuery("ACCOUNT-1234"));
        if (marks.Count == 0)
        {
            // Without this, the file goes out as redacted with everything still in it.
            throw new InvalidOperationException("Nothing matched, so nothing would be redacted.");
        }

        // ApplyAllAsync doesn't check this itself.
        if (!await redaction.CanApplyAsync())
        {
            throw new InvalidOperationException("This document or this viewer's scope doesn't allow redaction.");
        }

        // Applies every mark in the document, the ones it came with too. It can't be undone.
        await redaction.ApplyAllAsync();

        // Rewrite, never Incremental: an incremental save still holds the removed text.
        await File.WriteAllBytesAsync(redactedPath, await viewer.SaveAsync(document, SaveMode.Rewrite));
        #endregion
    }

    public static async Task Mark(RedactionCapability redaction, PageRef page)
    {
        #region mark
        // A rectangle in page space: points from the top left, y down.
        var area = await redaction.MarkAreaAsync(new PdfRect(72, 100, 200, 40), page);

        // All of a page that people see. What a crop hides stays: mark a larger area for that.
        await redaction.MarkPageAsync(page);

        // The selected text, one mark per page. Empty when nothing is selected. A page
        // that code selected gets no mark until its text is loaded.
        var selected = await redaction.MarkSelectionAsync();

        // Every match of a pattern, here on one page.
        var matches = await redaction.MarkMatchesAsync(new SearchQuery(@"\d{3}-\d{2}-\d{4}") { Regex = true }, [page]);
        #endregion
    }

    public static async Task UseTool(PdfViewer viewer, DocumentInfo document)
    {
        #region tool
        using var interaction = await viewer.GetInteractionAsync(document);
        await interaction.ActivateToolAsync(ToolId.Redact);
        #endregion
    }

    public static async Task Review(RedactionCapability redaction, Func<RedactionMark, bool> keep)
    {
        #region review
        var unwanted = new List<AnnotationRef>();
        foreach (var mark in await redaction.GetPendingAsync())
        {
            Console.WriteLine($"page {mark.PageIndex + 1}: {mark.Kind} at {mark.Bounds}");
            if (!keep(mark)) unwanted.Add(mark.AnnotationRef);
        }

        var result = await redaction.UnmarkAsync(unwanted);
        foreach (var failure in result.Failed) Console.WriteLine($"still marked: {failure.Message}");
        #endregion
    }

    public static async Task Look(RedactionCapability redaction, AnnotationRef mark)
    {
        #region look
        // Marks made from now on: dark blue, with a yellow label sized to fit.
        await redaction.UpdateSettingsAsync(new RedactionConfig
        {
            Fill = "#102040",
            OverlayText = new RedactionOverlayText { Color = "#ffff00", FontSize = 0 },
        });

        // The label is set on each mark.
        await redaction.UpdateLabelAsync(mark, new RedactionLabelPatch { OverlayText = "REDACTED" });
        #endregion
    }

    public static async Task Apply(RedactionCapability redaction, Func<string, Task<bool>> confirm)
    {
        #region apply
        if (!await redaction.CanApplyAsync()) return;

        var marks = await redaction.GetPendingCountAsync();
        var others = (await redaction.EstimateCollateralAsync()).Count;
        if (!await confirm($"Remove what's under {marks} marks for good? At least {others} other annotations go too, and any form fields under the marks.")) return;

        var result = await redaction.ApplyAllAsync();
        var pages = result.Results.Count(page => page.Status == RedactionPageStatus.Applied);
        Console.WriteLine($"{pages} pages redacted, {result.RemovedAnnotationCount} other annotations removed");
        #endregion
    }

    public static async Task<bool> IsSigned(PdfViewer viewer, DocumentInfo document)
    {
        #region signed
        using var signatures = await viewer.GetSignaturesAsync(document);
        await signatures.RefreshAsync();
        // Judged is null only for a document nobody has signed. No protection at all means it couldn't be read.
        var protection = await signatures.GetProtectionAsync();
        var signed = protection is null || protection.Judged is not null;
        #endregion
        return signed;
    }

    public static async Task<byte[]> ExtractAll(PdfViewer viewer, DocumentInfo document)
    {
        #region extract
        using var pageEdit = await viewer.GetPageEditAsync(document);
        var pages = await viewer.GetPagesAsync(document);
        byte[] copy = await pageEdit.ExtractAsync(pages.Select(page => page.Page));
        #endregion
        return copy;
    }

    public static async Task Events(RedactionCapability redaction, CancellationToken stop)
    {
        #region events
        await foreach (var change in redaction.ObserveEvents(stop))
        {
            switch (change)
            {
                case RedactionEvent.PendingChanged pending:
                    Console.WriteLine($"marks changed on {pending.Pages.Count} pages");
                    break;
                case RedactionEvent.Applied applied:
                    Console.WriteLine($"applied: {applied.Result.Results.Count} pages checked");
                    break;
            }
        }
        #endregion
    }
}
