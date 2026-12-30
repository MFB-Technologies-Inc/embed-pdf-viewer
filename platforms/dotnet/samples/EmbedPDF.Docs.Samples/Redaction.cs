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

        // Without the permissions, or on a certified document, ApplyAllAsync would be refused.
        if (!await redaction.CanApplyAsync())
        {
            throw new InvalidOperationException("This document or this viewer's scope doesn't allow redaction.");
        }

        // Applies every mark in the document, the ones it came with too. It can't be undone.
        await redaction.ApplyAllAsync();

        // Rewrite, never Incremental: an incremental save always holds the removed text.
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

    public static async Task OwnMarks(SearchCapability search, AnnotationCapability annotations, PageRef page, AnnotationRef mark, Func<SearchHit, bool> isTheOne)
    {
        #region own-marks
        // Only the matches you choose, each with a look of its own.
        foreach (var hit in await search.FindAllAsync(new SearchQuery("Dana Smith")))
        {
            if (!isTheOne(hit)) continue;
            await annotations.CreateAsync(
                new RedactionAnnotationDraft
                {
                    QuadPoints = [.. hit.Segments.Select(segment => segment.Quad)],
                    InteriorColor = new AnnotationColor(0x11, 0x18, 0x27),
                    OverlayText = "NAME",
                    FontColor = new AnnotationColor(0xff, 0xff, 0xff),
                    TextAlign = AnnotationTextAlignment.Center,
                },
                hit.Page);
        }

        // An area without InteriorColor or OverlayText: once applied, nothing is painted there.
        await annotations.CreateAsync(new RedactionAnnotationDraft { Rect = new PdfRect(72, 100, 200, 40) }, page);

        // The same for a mark that exists.
        await annotations.UpdateAsync(mark, new RedactionAnnotationPatch
        {
            InteriorColor = JsonNullable<AnnotationColor>.Null,
            OverlayText = JsonNullable<string>.Null,
        });
        #endregion
    }

    public static async Task ApplyButton(RedactionCapability redaction, Action<int, bool> showApply, CancellationToken stop)
    {
        #region apply-button
        async Task Refresh()
        {
            var count = await redaction.GetPendingCountAsync(cancellationToken: stop);
            var enabled = count > 0 && await redaction.CanApplyAsync(stop) && !await redaction.IsApplyingAsync(stop);
            showApply(count, enabled);
        }

        // Subscribed before the first read, so no change falls between the two.
        var changes = redaction.ObserveEvents(stop);
        await Refresh();
        await foreach (var change in changes)
        {
            if (change is RedactionEvent.PendingChanged or RedactionEvent.Applied) await Refresh();
        }
        #endregion
    }

    public static async Task Reveal(StageCapability stage, RedactionMark mark)
    {
        #region reveal
        await stage.RevealAsync(mark.Page, new StageRevealOptions { Rect = mark.Bounds });
        #endregion
    }

    public static async Task UseTool(PdfViewer viewer, DocumentInfo document)
    {
        #region tool
        using var interaction = await viewer.GetInteractionAsync(document);
        await interaction.ActivateToolAsync(ToolId.Redact);
        #endregion
    }

    public static async Task Review(AnnotationCapability annotations, RedactionCapability redaction, Func<RedactionMark, bool> keep)
    {
        #region review
        // Marks are annotations: until these are read, the list is empty.
        await annotations.WhenSyncedAsync();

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

    public static async Task Apply(AnnotationCapability annotations, RedactionCapability redaction, Func<string, Task<bool>> confirm)
    {
        #region apply
        // Ask first, before the user confirms something that would be refused.
        if (!await redaction.CanApplyAsync()) return;

        // Until the annotations are read, the count is 0, and ApplyAllAsync applies the marks anyway.
        await annotations.WhenSyncedAsync();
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
