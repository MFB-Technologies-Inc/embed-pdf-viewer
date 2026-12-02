using EmbedPDF;
using Microsoft.Extensions.DependencyInjection;

namespace DocsSamples;

public static class DependencyInjection
{
    public static async Task Register(string path)
    {
        #region register
        var services = new ServiceCollection();
        services.AddEmbedPdf(options => options
            .Search(new SearchConfig())
            .Render(new RenderConfig())
            .Interaction()
            .Annotation());

        // The container creates the viewer on first resolve and disposes it.
        await using var provider = services.BuildServiceProvider();
        var viewer = provider.GetRequiredService<PdfViewer>();

        // A resolved viewer isn't started. Start it once before any other call.
        await viewer.StartAsync();
        var document = await viewer.OpenFileAsync(path);
        #endregion
    }

    public static void Options(IServiceCollection services, PdfViewerOptions options)
    {
        #region options
        // Options you built elsewhere. A second AddEmbedPdf adds nothing; the first stands.
        services.AddEmbedPdf(options);
        #endregion
    }
}
