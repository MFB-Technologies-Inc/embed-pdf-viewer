using System.ComponentModel;
using EmbedPDF;
using EmbedPDF.Models;

namespace DocsSamples;

public static class BindingModels
{
    public static async Task Reader(byte[] pdf)
    {
        #region reader
        // Construct models on the UI thread: every PropertyChanged then arrives there.
        await using var reader = new PdfReaderModel(ReaderFeatures.Search | ReaderFeatures.Links);
        await reader.OpenAsync(pdf);

        switch (reader.Phase)
        {
            case ReaderPhase.Ready ready:
                Console.WriteLine($"{ready.Session.Pages.Count} pages");
                break;
            case ReaderPhase.Locked:
                await reader.UnlockAsync("password");
                break;
            case ReaderPhase.Failed failed:
                Console.WriteLine(failed.Error.Message);
                break;
        }
        #endregion
    }

    public static async Task Stage(ReaderSession session)
    {
        #region stage
        // The stage owns scrolling. Report the view's size and gestures; draw VisiblePages.
        var pages = session.Reader;
        using var shown = new CancellationTokenSource();
        var following = pages.RunAsync(shown.Token);

        pages.PropertyChanged += (_, e) =>
        {
            if (e.PropertyName == nameof(StageReaderModel.VisiblePages))
            {
                Console.WriteLine($"{pages.VisiblePages.Count} pages to draw");
            }
        };

        await pages.SizeChangedAsync(800, 600, displayScale: 2);
        await pages.DragChangedAsync(0, -120);
        await pages.DragEndedAsync(0, -900);

        // When the view goes away. RunAsync returns without throwing.
        shown.Cancel();
        await following;
        #endregion
    }

    public static async Task Search(SearchCapability search)
    {
        #region search-model
        var model = new SearchModel(search);
        model.PropertyChanged += (_, e) =>
        {
            if (e.PropertyName == nameof(SearchModel.Summary))
            {
                Console.WriteLine(model.Summary); // "3 of 12"
            }
        };

        // Follow the engine for as long as the find bar shows.
        using var shown = new CancellationTokenSource();
        var following = model.RunAsync(shown.Token);

        model.Text = "revenue";
        await model.SubmitSearchAsync();
        // The first hit is active now. This scrolls to it; the next button calls NextHitAsync.
        await model.RevealActiveHitAsync();

        // When the find bar closes. RunAsync returns without throwing.
        shown.Cancel();
        await following;
        #endregion
    }

    public static async Task Thumbnails(PdfViewer viewer, DocumentInfo document)
    {
        #region thumbnails
        using var render = await viewer.GetRenderAsync(document);
        var pages = await viewer.GetPagesAsync(document);
        using var thumbnails = new ThumbnailModel(render, pages);

        // Load the thumbnails a list shows; Images updates as each one lands. After an edit, load a page again.
        foreach (var page in pages.Take(8))
        {
            await thumbnails.LoadAsync(page.Page);
        }

        if (thumbnails.GetImage(pages[0].Page) is { } image)
        {
            Console.WriteLine($"{image.Width}x{image.Height}");
        }
        #endregion
    }

    public static void ThumbnailStrip(StageReaderModel stage, IReadOnlyList<PageInfo> pages, Action<int> markCurrent)
    {
        #region thumbnail-strip
        stage.PropertyChanged += (_, e) =>
        {
            if (e.PropertyName == nameof(StageReaderModel.PageIndex)) markCurrent(stage.PageIndex);
        };
        markCurrent(stage.PageIndex);

        // Call this when a thumbnail is clicked.
        async Task GoToAsync(int index) => await stage.Stage.GoToPageAsync(pages[index].Page);
        #endregion
        _ = GoToAsync(0);
    }

    public static async Task PagePicker(ThumbnailModel thumbnails, IReadOnlyList<PageInfo> pages, Action<PixelBuffer, string> draw, Action<IReadOnlyList<PageRef>> picked)
    {
        #region page-picker
        var chosen = new HashSet<PageRef>();

        // When a cell scrolls into view.
        async Task ShowAsync(int index)
        {
            var page = pages[index].Page;
            await thumbnails.LoadAsync(page);
            if (thumbnails.GetImage(page) is { } image) draw(image, $"{index + 1}");
        }

        // When a cell is clicked: a second click takes the page out again.
        void Toggle(int index)
        {
            var page = pages[index].Page;
            if (!chosen.Add(page)) chosen.Remove(page);
        }

        // The OK button hands over the pages in the document's order.
        void Accept() => picked([.. pages.Select(page => page.Page).Where(chosen.Contains)]);
        #endregion
        await ShowAsync(0);
        Toggle(0);
        Accept();
    }

    public static async Task History(PdfViewer viewer, DocumentInfo document)
    {
        #region history-model
        using var history = await viewer.GetHistoryAsync(document);
        var model = new HistoryModel(viewer, history);

        // Bind a button's enabled state to CanUndo and its text to UndoTitle. Both start
        // false and "Undo", and change once RunAsync has read the history.
        model.PropertyChanged += (_, e) =>
        {
            if (e.PropertyName is nameof(HistoryModel.CanUndo) or nameof(HistoryModel.UndoTitle))
            {
                Console.WriteLine($"{model.UndoTitle}, enabled: {model.CanUndo}");
            }
        };

        using var shown = new CancellationTokenSource();
        var following = model.RunAsync(shown.Token);

        // The button's click. Enable the button only while CanUndo is true.
        await model.UndoAsync();

        // When the view goes away. RunAsync returns without throwing.
        shown.Cancel();
        await following;
        #endregion
    }

    public static async Task Titles(PdfViewer viewer, HistoryCapability history)
    {
        #region history-titles
        // The viewer needs I18n, with an "en" LocalePack in its Locales. Add the text for each change you want named.
        using var i18n = await viewer.GetI18nAsync();
        await i18n.AddTranslationsAsync("en", new Dictionary<string, string>
        {
            ["annotation.create"] = "add annotation",
            ["pages.rotate.one"] = "rotate page",
            ["pages.rotate.other"] = "rotate {count} pages",
        });

        // "Undo rotate 3 pages"
        var model = new HistoryModel(viewer, history, translator: i18n);
        #endregion
        await model.RefreshAsync();
        Console.WriteLine(model.UndoTitle);
    }

    public static async Task Tools(PdfViewer viewer, DocumentInfo document)
    {
        #region tool-model
        using var interaction = await viewer.GetInteractionAsync(document);
        var tools = new ToolModel(interaction);
        using var shown = new CancellationTokenSource();
        var following = tools.RunAsync(shown.Token);

        tools.PropertyChanged += (_, e) =>
        {
            // Any of these can change what a button shows.
            if (e.PropertyName is nameof(ToolModel.Tools) or nameof(ToolModel.ActiveToolId)
                or nameof(ToolModel.Usable) or nameof(ToolModel.Submitting))
            {
                foreach (var tool in tools.Tools)
                {
                    Console.WriteLine($"{tool.Id} on: {tools.IsSelected(tool.Id)}, disabled: {tools.IsDisabled(tool.Id)}");
                }
            }
        };

        // A button's click. Clicking the active tool's button goes back to the default tool.
        await tools.ButtonTappedAsync(ToolId.Square);
        if (tools.Error is { } error) Console.WriteLine(error.Message);

        shown.Cancel();
        await following;
        #endregion
    }

    public static async Task Attachments(PdfViewer viewer, DocumentInfo document, IReadOnlyList<string> paths)
    {
        #region attachment-model
        using var attachments = await viewer.GetAttachmentsAsync(document);
        var model = new AttachmentModel(viewer, attachments);
        model.PropertyChanged += (_, e) =>
        {
            if (e.PropertyName == nameof(AttachmentModel.Files))
            {
                Console.WriteLine(string.Join(", ", model.Files.Select(file => file.Name)));
            }
        };

        using var shown = new CancellationTokenSource();
        var following = model.RunAsync(shown.Token);

        // Your user dropped files on the panel. Nothing throws: a failure is model.Error.
        await model.ImportFilesAsync(paths);
        if (model.Error is { } error) Console.WriteLine(error.Message);

        shown.Cancel();
        await following;
        #endregion
    }

    public static async Task ViewerState(PdfViewer viewer)
    {
        #region viewer-model
        var model = new ViewerModel(viewer);
        model.PropertyChanged += (_, e) =>
        {
            if (e.PropertyName == nameof(ViewerModel.ActiveDocument))
            {
                // A document opened from bytes has no name unless you gave it one.
                Console.WriteLine(model.ActiveDocument is { } active ? active.Name ?? "Untitled" : "nothing open");
            }
        };

        using var shown = new CancellationTokenSource();
        var following = model.RunAsync(shown.Token);
        #endregion
        await Task.Delay(200);
        shown.Cancel();
        await following;
    }

    public static async Task WholePicture(string path)
    {
        #region whole-picture
        // On the UI thread, so the models' notifications arrive there.
        await using var reader = new PdfReaderModel(ReaderFeatures.Search | ReaderFeatures.Links);
        await reader.OpenAsync(File.ReadAllBytes(path));
        if (reader.Phase is not ReaderPhase.Ready ready) return;

        var pages = ready.Session.Reader;
        using var shown = new CancellationTokenSource();
        var following = pages.RunAsync(shown.Token); // for as long as the view shows the document
        pages.PropertyChanged += (_, e) =>
        {
            if (e.PropertyName == nameof(StageReaderModel.VisiblePages))
            {
                Console.WriteLine($"{pages.VisiblePages.Count} pages to draw");
            }
        };

        // What the view's own events turn into.
        await pages.SizeChangedAsync(800, 600, displayScale: 2);
        await pages.DragChangedAsync(0, -120);
        await pages.DragEndedAsync(0, -900);
        pages.Tapped(new PointerInput(400, 300) { Kind = PointerKind.Mouse });

        var search = ready.Session.Search!;
        search.Text = "the";
        await search.SubmitSearchAsync();
        Console.WriteLine(search.Summary); // "1 of 985"

        shown.Cancel();
        await following;
        #endregion
    }

    public static void Generic(INotifyPropertyChanged model)
    {
        #region notify
        // Every model is an INotifyPropertyChanged, so any binding engine reads it.
        model.PropertyChanged += (sender, e) => Console.WriteLine($"{sender?.GetType().Name}.{e.PropertyName} changed");
        #endregion
    }
}
