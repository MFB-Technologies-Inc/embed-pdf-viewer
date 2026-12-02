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
        // The same options as an object initializer.
        await using var viewer = await PdfViewer.CreateAsync(new PdfViewerOptions
        {
            Search = new SearchConfig(),
            Render = new RenderConfig(),
            Interaction = true,
            Selection = true,
        });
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
