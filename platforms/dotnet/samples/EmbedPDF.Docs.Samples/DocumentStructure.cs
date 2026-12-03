using EmbedPDF;

namespace DocsSamples;

public static class DocumentStructure
{
    public static async Task Pages(PdfViewer viewer, DocumentInfo document)
    {
        #region pages
        // Width and Height are PDF points; Rotation is the page's /Rotate in degrees.
        foreach (var page in await viewer.GetPagesAsync(document))
        {
            Console.WriteLine($"page {page.Index + 1}: {page.Width}x{page.Height} pt, rotated {page.Rotation}");
        }
        #endregion
    }

    public static async Task PageEdit(PdfViewer viewer, DocumentInfo document)
    {
        #region page-edit
        using var pageEdit = await viewer.GetPageEditAsync(document);
        var pages = await viewer.GetPagesAsync(document);

        await pageEdit.RotateAsync([pages[0].Page], PageEditTurn.Clockwise);
        await pageEdit.MovePagesAsync([pages[^1].Page], new PageEditPlacement.Start());
        await pageEdit.DeletePagesAsync([pages[1].Page]);

        // A new PDF of these pages; the open document is unchanged.
        byte[] extracted = await pageEdit.ExtractAsync([pages[0].Page]);
        #endregion
    }

    public static async Task Outline(PdfViewer viewer, DocumentInfo document)
    {
        #region outline
        using var outline = await viewer.GetOutlineAsync(document);

        // Top-level bookmarks; pass an item's ItemRef to read its children.
        foreach (var item in await outline.GetChildrenAsync())
        {
            Console.WriteLine(item.Title);
            foreach (var child in await outline.GetChildrenAsync(item.ItemRef))
            {
                Console.WriteLine($"  {child.Title}");
            }
        }

        // Follow a bookmark the way a click does.
        var first = (await outline.GetChildrenAsync())[0];
        await outline.ActivateAsync(first.ItemRef);
        #endregion
    }

    public static async Task Attachments(PdfViewer viewer, DocumentInfo document, string directory)
    {
        #region attachments
        using var attachments = await viewer.GetAttachmentsAsync(document);

        foreach (var file in await attachments.ListAsync())
        {
            var content = await attachments.DownloadAsync(file);
            await File.WriteAllBytesAsync(Path.Combine(directory, Path.GetFileName(content.Name)), content.Data);
        }

        var csv = await File.ReadAllBytesAsync(Path.Combine(directory, "data.csv"));
        await attachments.AddAsync([new AttachmentFileSource(csv) { Name = "data.csv", MimeType = "text/csv" }]);
        #endregion
    }

    public static async Task Metadata(PdfViewer viewer, DocumentInfo document)
    {
        #region metadata
        using var metadata = await viewer.GetMetadataAsync(document);

        // Nothing reads the fields until EnsureLoadedAsync or RefreshAsync asks.
        await metadata.EnsureLoadedAsync();
        if (await metadata.GetSnapshotAsync() is { } info)
        {
            Console.WriteLine($"{info.Title} by {info.Author}");
        }

        // Members you leave null keep their value.
        var updated = await metadata.UpdateAsync(new MetadataPatch { Title = "Quarterly report", Author = "Finance" });
        #endregion
    }

    public static async Task History(PdfViewer viewer, DocumentInfo document)
    {
        #region history
        using var history = await viewer.GetHistoryAsync(document);

        if (await history.CanUndoAsync())
        {
            // The label names the change, as a key and values for your own strings.
            var label = await history.GetUndoLabelAsync();
            Console.WriteLine($"undo {label?.Key}");
            await history.UndoAsync();
        }

        if (await history.CanRedoAsync())
        {
            await history.RedoAsync();
        }
        #endregion
    }
}
