using Xunit;

namespace EmbedPDF.Viewer.Tests;

/// <summary>The ink eraser, driven through the interaction hub as a touch screen drives it.</summary>
public sealed class InkEraserTests
{
    static PointerSample Touch(PointerPhase phase, PageRef page, double x, double y) =>
        new(phase, new PdfPoint(x, y), new PointerModifiers())
        {
            Page = new PointerPageHit(page, new PdfPoint(x, y)),
            PointerType = PointerKind.Touch,
        };

    static async Task<IReadOnlyList<IReadOnlyList<PdfPoint>>?> Paths(AnnotationCapability annotations, AnnotationRef ink) =>
        (await annotations.GetAsync(ink))?.Ink?.InkList;

    /// <summary>Waits up to 2 seconds for <paramref name="condition"/>.</summary>
    static async Task<bool> Eventually(Func<Task<bool>> condition)
    {
        for (var i = 0; i < 200; i++)
        {
            if (await condition()) return true;
            await Task.Delay(10);
        }
        return false;
    }

    [Fact]
    public async Task OneEraseIsOneUndoStep()
    {
        var viewer = await PdfViewer.CreateAsync(new PdfViewerOptions { Interaction = true, Annotation = "", History = true });
        await using var _v = viewer;
        var document = await viewer.OpenAsync(Fixture.Data("report"));
        var annotations = await viewer.GetAnnotationAsync(document);
        await annotations.RefreshAsync();
        var page = (await viewer.GetPagesAsync(document))[0].Page;
        using var interaction = await viewer.GetInteractionAsync(document);
        using var history = await viewer.GetHistoryAsync(document);
        var longInk = await annotations.CreateAsync(new InkAnnotationDraft([[new(100, 300), new(200, 300)]]), page);
        var shortInk = await annotations.CreateAsync(new InkAnnotationDraft([[new(300, 300), new(310, 300)]]), page);
        var longBefore = await Paths(annotations, longInk);
        var shortBefore = await Paths(annotations, shortInk);
        await interaction.ActivateToolAsync(ToolId.InkEraser);

        (double X, double Y)[] gesture = [(150, 280), (150, 320), (305, 320), (305, 280), (305, 280)];
        for (var i = 0; i < gesture.Length; i++)
        {
            var phase = i == 0 ? PointerPhase.Down : i == gesture.Length - 1 ? PointerPhase.Up : PointerPhase.Move;
            interaction.DispatchPointer(Touch(phase, page, gesture[i].X, gesture[i].Y));
        }
        await interaction.GetCursorAsync();

        Assert.True(await Eventually(async () => (await Paths(annotations, longInk))?.Count == 2));
        Assert.Null(await annotations.GetAsync(shortInk));
        Assert.True(await Eventually(() => history.CanUndoAsync()));
        await history.UndoAsync();
        Assert.True(await Eventually(async () => await annotations.GetAsync(shortInk) is not null));
        Assert.Equal(Flatten(longBefore), Flatten(await Paths(annotations, longInk)));
        Assert.Equal(Flatten(shortBefore), Flatten(await Paths(annotations, shortInk)));
    }

    static string Flatten(IReadOnlyList<IReadOnlyList<PdfPoint>>? paths) =>
        paths is null ? "none" : string.Join(" | ", paths.Select(path => string.Join(" ", path.Select(p => $"{p.X:0.###},{p.Y:0.###}"))));
}
