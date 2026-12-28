using EmbedPDF;
using EmbedPDF.Models;

namespace DocsSamples;

// Getting started, steps 4 to 6: a reader view's model, built up one feature at a time.
public static class ReaderSteps
{
    public static async Task ReaderPages(byte[] pdf)
    {
        #region reader-pages
        // Construct models on the UI thread: every PropertyChanged then arrives there.
        // ReaderFeatures.None: pages only, with the render and stage plugins.
        await using var reader = new PdfReaderModel(ReaderFeatures.None);
        await reader.OpenAsync(pdf);

        // Your view draws the phase. A failure is ReaderPhase.Failed, never an exception.
        if (reader.Phase is ReaderPhase.Ready ready)
        {
            // The page view binds to this model; Binding the models to your UI shows how.
            StageReaderModel pages = ready.Session.Reader;
            Console.WriteLine($"{ready.Session.Pages.Count} pages");
        }
        #endregion
    }

    public static async Task ReaderTools(byte[] pdf)
    {
        #region reader-tools
        // Tools installs the interaction and annotation plugins and fills Session.Tools.
        // The tools that mark text, such as Highlight, need Selection too.
        await using var reader = new PdfReaderModel(ReaderFeatures.Selection | ReaderFeatures.Tools);
        await reader.OpenAsync(pdf);
        if (reader.Phase is not ReaderPhase.Ready { Session.Tools: { } tools }) return;

        // Reads the tools once. A toolbar on screen calls RunAsync instead, which keeps them current.
        await tools.RefreshAsync();

        // A toolbar shows a button per tool it offers, enabled while the tool is in Usable.
        foreach (var id in new[] { ToolId.Pointer, ToolId.Pan, ToolId.Ink, ToolId.Highlight })
        {
            Console.WriteLine($"{id.Value}: {(tools.Usable.Contains(id) ? "enabled" : "disabled")}");
        }

        // The button's click.
        await tools.ActivateAsync(ToolId.Ink);
        #endregion
    }

    public static async Task ReaderOutline(byte[] pdf)
    {
        #region reader-outline
        // No feature installs the outline plugin, so configure adds it.
        await using var reader = new PdfReaderModel(configure: options => options.Outline());
        await reader.OpenAsync(pdf);
        if (reader.Phase is not ReaderPhase.Ready ready) return;

        // A model the session doesn't build, made from its viewer and document.
        var session = ready.Session;
        using var capability = await session.Viewer.GetOutlineAsync(session.Document);
        var outline = new OutlineModel(session.Viewer, capability);

        using var shown = new CancellationTokenSource();
        var following = outline.RunAsync(shown.Token); // loads the outline, then follows it
        // ... bind a tree view to outline.Items ...
        shown.Cancel();
        await following;
        #endregion
    }
}
