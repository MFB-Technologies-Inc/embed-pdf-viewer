using System.Diagnostics;
using System.Globalization;
using EmbedPDF;
using EmbedPDF.Models;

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
        if (!await pageEdit.CanEditAsync())
        {
            return;
        }

        var pages = await viewer.GetPagesAsync(document);
        await pageEdit.RotateAsync([pages[0].Page], PageEditTurn.Clockwise); // a quarter turn further
        await pageEdit.SetRotationAsync(PageEditRotation.None, [pages[0].Page]); // upright, whatever it was
        if (pages.Count > 1)
        {
            await pageEdit.MovePagesAsync([pages[^1].Page], new PageEditPlacement.Start());

            // Every edit returns the page list as it now stands.
            var layout = await pageEdit.DeletePagesAsync([pages[0].Page]);
            Console.WriteLine($"{layout.Pages.Count} pages left");
        }
        #endregion
    }

    #region page-organizer
    public sealed class PageOrganizer(PdfViewer viewer, DocumentInfo document, RenderCapability render, PageEditCapability pages)
    {
        PageRef? anchor;

        public IReadOnlyList<PageInfo> Pages { get; private set; } = [];
        public ThumbnailModel? Thumbnails { get; private set; }

        /// <summary>Follows the page list, also through an undo, until <paramref name="stop"/> fires.</summary>
        public async Task RunAsync(Action show, CancellationToken stop)
        {
            // Subscribe first, so an edit made during the first read isn't missed.
            var events = viewer.ObserveDocumentEvents(stop);
            try
            {
                await ReloadAsync();
                await foreach (var change in events)
                {
                    if (change is DocumentEvent.PagesChanged changed && changed.DocumentId == document.Id) await ReloadAsync();
                }
            }
            catch (OperationCanceledException)
            {
                // The organizer went away.
            }
            finally
            {
                Thumbnails?.Dispose();
            }

            async Task ReloadAsync()
            {
                Pages = await viewer.GetPagesAsync(document, stop);
                // A thumbnail model knows only the pages it was made with.
                Thumbnails?.Dispose();
                Thumbnails = new ThumbnailModel(render, Pages);
                show();
            }
        }

        /// <summary>Ctrl or Command adds a page or takes it out. Shift selects from the last page clicked.</summary>
        public async Task ClickAsync(PageRef page, bool toggle, bool extend)
        {
            IEnumerable<PageRef> selection = [page];
            var (from, to) = (IndexOf(anchor), IndexOf(page));
            if (extend && from >= 0 && to >= 0)
            {
                selection = Pages.Take(Math.Max(from, to) + 1).Skip(Math.Min(from, to)).Select(info => info.Page);
            }
            else
            {
                anchor = page;
                if (toggle)
                {
                    var selected = await pages.GetSelectedAsync();
                    selection = selected.Contains(page) ? selected.Where(other => other != page) : selected.Append(page);
                }
            }
            await pages.SelectAsync(selection);
        }

        public async Task TurnAsync() => await pages.RotateAsync(await SelectedAsync(), PageEditTurn.Clockwise);

        public async Task CopyAsync() => await pages.DuplicateAsync(await SelectedAsync());

        /// <summary>The selected pages as a PDF of their own. It needs doc.download.</summary>
        public async Task<byte[]> ExtractAsync() => await pages.ExtractAsync(await SelectedAsync());

        public async Task DeleteAsync() => await pages.DeletePagesAsync(await SelectedAsync());

        /// <summary>The selected pages were dropped on a gap.</summary>
        public async Task MoveAsync(int at)
        {
            var selected = await SelectedAsync();
            // The neighbour has to be a page that stays.
            var before = Pages.Take(at).LastOrDefault(info => !selected.Contains(info.Page));
            await pages.MovePagesAsync(selected, before is null ? new PageEditPlacement.Start() : new PageEditPlacement.After(before.Page));
        }

        /// <summary>A PDF was dropped on a gap.</summary>
        public async Task DropPdfAsync(byte[] pdf, int at) => await pages.InsertAsync(pdf, new PageEditBytesOptions
        {
            Placement = at == 0 ? new PageEditPlacement.Start() : new PageEditPlacement.After(Pages[at - 1].Page),
        });

        /// <summary>In page order. The plugin keeps the order of the clicks.</summary>
        async Task<IReadOnlyList<PageRef>> SelectedAsync()
        {
            var selected = await pages.GetSelectedAsync();
            return [.. Pages.Select(info => info.Page).Where(selected.Contains)];
        }

        int IndexOf(PageRef? page) => Pages.ToList().FindIndex(info => info.Page == page);
    }
    #endregion

    public static async Task InsertPages(PageEditCapability pageEdit, PageRef page, byte[] appendix)
    {
        #region insert-pages
        // Every page of another PDF, at the end. PageIndexes picks some of them instead.
        var added = await pageEdit.InsertAsync(appendix);

        // Two blank US Letter pages at the start. Without a Size they take their neighbour's.
        await pageEdit.InsertBlankAsync(new PageEditBlankOptions
        {
            Count = 2,
            Size = new PdfSize(612, 792),
            Placement = new PageEditPlacement.Start(),
        });

        // A copy of a page, right after it.
        await pageEdit.DuplicateAsync([page]);
        #endregion
    }

    public static async Task MoveOnePlace(PdfViewer viewer, DocumentInfo document, PageEditCapability pageEdit, PageRef page)
    {
        #region move-one-place
        var pages = await viewer.GetPagesAsync(document);
        var index = await viewer.GetPageIndexAsync(page, document);
        if (index > 0)
        {
            await pageEdit.MovePagesAsync([page], new PageEditPlacement.Before(pages[index - 1].Page));
        }
        #endregion
    }

    public static async Task InsertHere(StageCapability stage, PageEditCapability pageEdit, byte[] appendix)
    {
        #region insert-here
        if (await stage.GetCurrentPageAsync() is { } current)
        {
            var insertion = await pageEdit.InsertAsync(
                appendix, new PageEditBytesOptions { Placement = new PageEditPlacement.After(current) });
            await stage.GoToPageAsync(insertion.Inserted[0]);
        }
        #endregion
    }

    public static async Task AddKeyword(MetadataCapability metadata)
    {
        #region add-keyword
        await metadata.EnsureLoadedAsync();
        var keywords = (await metadata.GetSnapshotAsync())?.Keywords;
        await metadata.UpdateAsync(new MetadataPatch
        {
            Keywords = string.IsNullOrEmpty(keywords) ? "approved" : $"{keywords}, approved",
        });
        #endregion
    }

    public static async Task Split(PdfViewer viewer, DocumentInfo document, PageEditCapability pageEdit, string directory)
    {
        #region split
        if (await pageEdit.CanExtractAsync())
        {
            foreach (var page in await viewer.GetPagesAsync(document))
            {
                byte[] single = await pageEdit.ExtractAsync([page.Page]);
                await File.WriteAllBytesAsync(Path.Combine(directory, $"page-{page.Index + 1}.pdf"), single);
            }
        }
        #endregion
    }

    public static async Task Outline(PdfViewer viewer, DocumentInfo document)
    {
        #region outline
        using var outline = await viewer.GetOutlineAsync(document);

        // Nothing reads the outline until you ask. Before this, every list is empty.
        await outline.EnsureLoadedAsync();
        foreach (var item in await outline.GetChildrenAsync())
        {
            Console.WriteLine(item.Title);
            foreach (var child in await outline.GetChildrenAsync(item.ItemRef))
            {
                Console.WriteLine($"  {child.Title}");
            }
        }
        #endregion
    }

    public static async Task OutlineRows(OutlineCapability outline, OutlineItemRef clicked)
    {
        #region outline-rows
        await outline.ToggleAsync(clicked);

        var current = await outline.GetCurrentItemAsync();
        foreach (var row in await outline.ListRowsAsync())
        {
            var arrow = !row.HasChildren ? " " : row.Expanded ? "v" : ">";
            var marker = row.Item.ItemRef == current ? "*" : " ";
            Console.WriteLine($"{marker}{new string(' ', row.Depth * 2)}{arrow} {row.Item.Title}");
        }
        #endregion
    }

    public static async Task OutlineActivate(OutlineCapability outline, OutlineItemRef clicked, Func<Uri, Task<bool>> confirm)
    {
        #region outline-activate
        switch (await outline.ActivateAsync(clicked))
        {
            // The address comes from the document, so check its scheme and let the user see it first.
            case LinkActivation.Uri web when Uri.TryCreate(web.Value, UriKind.Absolute, out var url)
                && (url.Scheme == Uri.UriSchemeHttps || url.Scheme == Uri.UriSchemeHttp):
                if (await confirm(url))
                {
                    using var browser = Process.Start(new ProcessStartInfo(url.AbsoluteUri) { UseShellExecute = true });
                }
                break;

            case LinkActivation.Uri web:
                Console.WriteLine($"not opened: {web.Value}");
                break;

            // Your viewer platform has the address, so don't open it again.
            case LinkActivation.OpenedUri:
                break;

            // Without the stage plugin nothing scrolls, and going there is up to you.
            case LinkActivation.Destination:
                if (await outline.GetItemAsync(clicked) is { Target: PageLinkTarget.GoTo target })
                {
                    Console.WriteLine($"show page {target.Destination.Page}");
                }
                break;
        }
        #endregion
    }

    public static async Task OutlineEdit(OutlineCapability outline, PageRef page)
    {
        #region outline-edit
        await outline.EnsureLoadedAsync();
        if (!await outline.CanEditAsync())
        {
            return;
        }

        var chapter = await outline.CreateAsync(new OutlineItemInput
        {
            Title = "Results",
            Target = new PageLinkTarget.GoTo(new PageDestination.Fit(page)),
            Color = "#c92a2a",
        });
        var section = await outline.CreateAsync(new OutlineItemInput
        {
            Title = "Method",
            Parent = chapter.ItemRef,
            Position = new OutlinePosition.Start(),
            Target = new PageLinkTarget.GoTo(new PageDestination.Fit(page)),
        });

        // Members you leave out keep their value; Clear removes one.
        await outline.UpdateAsync(chapter.ItemRef, new OutlineItemPatch { Bold = true, Clear = [OutlinePatchKey.Color] });

        // To the top level, right after the chapter.
        await outline.MoveAsync([section.ItemRef], parent: null, new OutlinePosition.After(chapter.ItemRef));

        // Takes the items under it too.
        await outline.DeleteAsync([chapter.ItemRef]);
        #endregion
    }

    public static async Task Attachments(PdfViewer viewer, DocumentInfo document, string directory)
    {
        #region attachments
        using var attachments = await viewer.GetAttachmentsAsync(document);

        // Nothing reads the files until you ask. Before this, the list isn't complete.
        await attachments.EnsureLoadedAsync();
        if (await attachments.CanDownloadAsync())
        {
            var number = 0;
            foreach (var file in await attachments.ListAsync())
            {
                AttachmentContent content;
                try
                {
                    content = await attachments.DownloadAsync(file);
                }
                catch (PdfException error) when (error.Code == PdfErrorCode.InvalidInput)
                {
                    // An entry with no content, or a file that's too large. The others can still be saved.
                    Console.WriteLine($"{SafeFileName(file.Name)}: {error.Detail}");
                    continue;
                }

                // The number keeps two files of one name apart.
                var name = $"{++number} {SafeFileName(content.Name)}";
                await File.WriteAllBytesAsync(Path.Combine(directory, name), content.Data);
            }
        }
        #endregion
    }

    #region safe-file-name
    static string SafeFileName(string name)
    {
        // Hidden marks, and what Windows refuses in a name, path separators included, on every system.
        static bool Refused(char c) =>
            char.IsControl(c) || char.GetUnicodeCategory(c) is UnicodeCategory.Format || "\\/:*?\"<>|".Contains(c);
        var safe = string.Concat(name.Select(c => Refused(c) ? '_' : c)).TrimEnd(' ', '.');

        // File systems take about 255 bytes. The end of the name has the extension, so keep that.
        if (safe.Length > 80) safe = safe[^80..];
        if (safe.Length > 0 && char.IsLowSurrogate(safe[0])) safe = safe[1..]; // half an emoji
        return safe.Length == 0 ? "attachment" : safe;
    }
    #endregion

    public static async Task EditAttachments(AttachmentCapability attachments, byte[] csv)
    {
        #region attachments-edit
        if (await attachments.CanAddAsync())
        {
            var added = await attachments.AddAsync(
            [
                new AttachmentFileSource(csv) { Name = "data.csv", MimeType = "text/csv", Description = "Numbers behind the report" },
            ]);
            Console.WriteLine($"attached as {added[0].Name}");
        }

        await attachments.EnsureLoadedAsync();
        var old = (await attachments.ListAsync()).FirstOrDefault(file => file.Name == "draft.csv");
        if (old is not null && await attachments.CanRemoveAsync(old))
        {
            await attachments.RemoveAsync(old);
        }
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

        if (await metadata.CanUpdateAsync())
        {
            // Members you leave null keep their value.
            var updated = await metadata.UpdateAsync(new MetadataPatch
            {
                Title = "Quarterly report",
                Author = "Finance",
                ModifiedAt = DateTimeOffset.Now.ToString("O"),
                Clear = [MetadataField.Subject],
            });
        }
        #endregion
    }

    public static async Task CustomMetadata(MetadataCapability metadata)
    {
        #region custom-metadata
        await metadata.RefreshCustomAsync();
        foreach (var (key, value) in await metadata.GetCustomSnapshotAsync() ?? new Dictionary<string, string>())
        {
            Console.WriteLine($"{key}: {value}");
        }

        if (await metadata.CanUpdateAsync())
        {
            // null removes a key, and a key you leave out stays.
            await metadata.UpdateCustomAsync(new Dictionary<string, string?>
            {
                ["ContractId"] = "C-2026-114",
                ["DraftOwner"] = null,
            });
        }
        #endregion
    }

    public static async Task History(PdfViewer viewer, DocumentInfo document)
    {
        #region history
        using var history = await viewer.GetHistoryAsync(document);
        if (!await history.CanUndoAsync())
        {
            return;
        }

        // The label names the change, as a key and values for your own strings.
        var label = await history.GetUndoLabelAsync();
        Console.WriteLine($"undo {label?.Key}");

        // UndoAsync returns once the undo is submitted, and an event says how it ended.
        // Subscribe first, so the event can't come too early.
        using var timeout = new CancellationTokenSource(TimeSpan.FromSeconds(10));
        var events = history.ObserveEvents(timeout.Token);
        await history.UndoAsync();
        try
        {
            await foreach (var change in events)
            {
                if (change is HistoryEvent.Undone undone)
                {
                    Console.WriteLine(undone.Skipped == 0 ? "undone" : "undone, except what was changed since");
                    break;
                }
                if (change is HistoryEvent.UndoFailed failed)
                {
                    Console.WriteLine($"couldn't undo: {failed.Error.Message}");
                    break;
                }
            }
        }
        catch (OperationCanceledException) when (timeout.IsCancellationRequested)
        {
            // No event comes for a change the engine had already refused, so don't wait forever.
        }
        #endregion
    }

    public static async Task Events(
        PdfViewer viewer, DocumentInfo document, OutlineCapability outline, Func<Task> reloadPages, Func<Task> reloadOutline, CancellationToken stop)
    {
        #region events
        async Task FollowPagesAsync()
        {
            await foreach (var change in viewer.ObserveDocumentEvents(stop))
            {
                if (change is DocumentEvent.PagesChanged pages && pages.DocumentId == document.Id)
                {
                    await reloadPages();
                }
            }
        }

        async Task FollowOutlineAsync()
        {
            await foreach (var change in outline.ObserveEvents(stop))
            {
                // Changed: someone edited it. Resynced: it was read, first or again.
                await reloadOutline();
            }
        }

        await Task.WhenAll(FollowPagesAsync(), FollowOutlineAsync());
        #endregion
    }
}
