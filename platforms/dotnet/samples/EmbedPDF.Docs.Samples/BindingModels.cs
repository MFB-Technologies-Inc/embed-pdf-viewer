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
                Console.WriteLine($"{pages.VisiblePages.Count} pages in view");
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
        await model.NextHitAsync();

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

        // Load the thumbnails a list shows; Images updates as each one lands.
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

    public static void Generic(INotifyPropertyChanged model)
    {
        #region notify
        // Every model is an INotifyPropertyChanged, so any binding engine reads it.
        model.PropertyChanged += (sender, e) => Console.WriteLine($"{sender?.GetType().Name}.{e.PropertyName} changed");
        #endregion
    }
}
