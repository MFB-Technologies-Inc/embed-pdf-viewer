using EmbedPDF;

namespace DocsSamples;

public static class Plugins
{
    public static async Task Builder()
    {
        #region builder
        // Each builder method installs one plugin. Some need a companion:
        // Selection, Annotation and Form need Interaction.
        var options = new PdfViewerOptionsBuilder()
            .Search(new SearchConfig())
            .Render(new RenderConfig())
            .Interaction()
            .Selection()
            .Annotation()
            .History()
            .Outline()
            .Metadata()
            .Build();

        await using var viewer = await PdfViewer.CreateAsync(options);
        #endregion
    }

    public static async Task Initializer()
    {
        #region initializer
        // Options as an object initializer.
        await using var viewer = await PdfViewer.CreateAsync(new PdfViewerOptions
        {
            Search = new SearchConfig(),
            Render = new RenderConfig(),
            Interaction = true,
            Selection = true,
        });
        #endregion
    }

    public static async Task Several(string path, Func<string?, Task> approve)
    {
        #region several
        await using var viewer = await PdfViewer.CreateAsync(new PdfViewerOptions
        {
            Render = new RenderConfig(),
            Stage = new StageConfig
            {
                Settings = new StageSettingsPatch { Spread = StageSpreadMode.Odd, Zoom = new ZoomSpec.Mode(ZoomMode.FitWidth) },
            },
            Interaction = true,
            Selection = true,
            Search = new SearchConfig(),
            Annotation = "", // the default settings
            Commands = true,
        });

        // A viewer-wide plugin needs no document.
        using var commands = await viewer.GetCommandsAsync();
        await commands.DisableCommandAsync("view:rotate-clockwise");
        await commands.RegisterAsync(new CommandDefinition("review:approve", "Approve")
        {
            Handler = new CommandHandler(run: context => approve(context.DocumentId)),
        });

        // The others are reached through a document. These settings count for every document.
        var document = await viewer.OpenFileAsync(path);
        using var search = await viewer.GetSearchAsync(document);
        await search.UpdateSettingsAsync(new SearchSettingsPatch
        {
            Highlight = new SearchHighlightPatch { Color = "#bbf7d0", ActiveColor = "#22c55e" },
        });

        using var selection = await viewer.GetSelectionAsync(document);
        await selection.UpdateSettingsAsync(new SelectionSettingsPatch { Color = "#c7d2fe" });

        using var annotations = await viewer.GetAnnotationAsync(document);
        using var tools = annotations.GetTools();
        await tools.UpdateDefaultsAsync(
            new HighlightAnnotationPatch { Color = new AnnotationColor(255, 235, 59) },
            ToolId.Highlight);
        #endregion
    }

    public static async Task OnePlugin(string path)
    {
        #region one-plugin
        await using var viewer = await PdfViewer.CreateAsync(new PdfViewerOptions { Search = new SearchConfig() });
        var document = await viewer.OpenFileAsync(path);

        // The capability, and a setting.
        using var search = await viewer.GetSearchAsync(document);
        await search.UpdateSettingsAsync(new SearchSettingsPatch
        {
            Highlight = new SearchHighlightPatch { Color = "#fde68a" },
        });

        // Subscribe before you call, so that no event is missed.
        using var stop = new CancellationTokenSource();
        var events = search.ObserveEvents(stop.Token);
        var listening = Task.Run(async () =>
        {
            try
            {
                await foreach (var change in events)
                {
                    if (change is SearchEvent.ProgressChanged progress)
                    {
                        Console.WriteLine($"{progress.PagesSearched} of {progress.PageCount} pages");
                    }
                }
            }
            catch (OperationCanceledException)
            {
                // How the loop ends when you cancel its token.
            }
        });

        // A call, and the state it leaves behind.
        await search.SearchAsync(new SearchQuery("invoice"));
        Console.WriteLine($"{await search.GetStatusAsync()}: {await search.GetHitCountAsync()} hits");

        stop.Cancel();
        await listening;
        #endregion
    }

    public static async Task Accessors(PdfViewer viewer, DocumentInfo document)
    {
        #region accessors
        // A per-document plugin takes the document; a viewer-wide one takes nothing.
        // Dispose a capability when you are done; that releases only its native handle.
        using var outline = await viewer.GetOutlineAsync(document);
        using var commands = await viewer.GetCommandsAsync();
        #endregion
    }
}
