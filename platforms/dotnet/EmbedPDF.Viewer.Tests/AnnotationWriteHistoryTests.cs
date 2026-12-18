using Xunit;

namespace EmbedPDF.Viewer.Tests;

/// <summary>What create, update and delete record in the undo history, and <c>History = false</c> keeping a change out of it.</summary>
public sealed class AnnotationWriteHistoryTests
{
    const string Square = """{"subtype": "square", "box": {"x": 72, "y": 72, "width": 100, "height": 50}}""";
    const string Moved = """{"box": {"x": 200, "y": 200, "width": 100, "height": 50}}""";
    static readonly AnnotationCreateOptions Unrecorded = new() { History = false };
    static readonly AnnotationWriteOptions Quiet = new() { History = false };

    static async Task<(PdfViewer Viewer, AnnotationCapability Annotations, HistoryCapability History, PageRef Page)> Opened()
    {
        var viewer = await PdfViewer.CreateAsync(new PdfViewerOptions { Interaction = true, Annotation = "", History = true });
        var document = await viewer.OpenAsync(Fixture.Data("report"));
        var annotations = await viewer.GetAnnotationAsync(document);
        await annotations.RefreshAsync();
        var history = await viewer.GetHistoryAsync(document);
        return (viewer, annotations, history, (await viewer.GetPagesAsync(document))[0].Page);
    }

    [Fact]
    public async Task ChangesWithHistoryOffLeaveNothingToUndo()
    {
        var (viewer, annotations, history, page) = await Opened();
        await using var _v = viewer;
        using var _h = history;
        var made = await annotations.CreateAsync(Square, page, Unrecorded);
        await annotations.UpdateAsync(made, """{"contents": "From the server"}""", Quiet);
        Assert.Equal("From the server", (await annotations.GetAsync(made))!.Contents);
        await annotations.DeleteAsync(made, Quiet);
        Assert.Null(await annotations.GetAsync(made));
        Assert.False(await history.CanUndoAsync());
        Assert.False(await history.CanRedoAsync());
    }

    [Fact]
    public async Task ChangesRecordAnUndoStepByDefault()
    {
        var (viewer, annotations, history, page) = await Opened();
        await using var _v = viewer;
        using var _h = history;
        var made = await annotations.CreateAsync(Square, page);
        Assert.Equal("annotation.create", (await history.GetUndoLabelAsync())!.Key);
        await annotations.UpdateAsync(made, Moved);
        Assert.Equal("annotation.update", (await history.GetUndoLabelAsync())!.Key);
        await annotations.DeleteAsync(made, new AnnotationWriteOptions());
        Assert.Equal("annotation.delete", (await history.GetUndoLabelAsync())!.Key);
    }

    [Fact]
    public async Task AnUndoAfterAnUnrecordedDeleteOfItsAnnotationBringsNothingBack()
    {
        var (viewer, annotations, history, page) = await Opened();
        await using var _v = viewer;
        using var _h = history;
        var loaded = await annotations.CreateAsync(Square, page, Unrecorded);
        await annotations.UpdateAsync(loaded, Moved);
        await annotations.DeleteAsync(loaded, Quiet);
        Assert.True(await history.CanUndoAsync());
        var undone = Fixture.First(history.ObserveEvents(), e => e as HistoryEvent.Undone);
        await history.UndoAsync();
        Assert.Equal(1, (await undone).Skipped);
        Assert.Null(await annotations.GetAsync(loaded));
        Assert.False(await history.CanUndoAsync());
        Assert.False(await history.CanRedoAsync());
    }

    [Fact]
    public async Task AnUnrecordedChangeKeepsTheRedoStack()
    {
        var (viewer, annotations, history, page) = await Opened();
        await using var _v = viewer;
        using var _h = history;
        var mine = await annotations.CreateAsync(Square, page);
        var undone = Fixture.First(history.ObserveEvents(), e => e as HistoryEvent.Undone);
        await history.UndoAsync();
        Assert.Equal(0, (await undone).Skipped);
        var theirs = await annotations.CreateAsync(Square, page, Unrecorded);
        Assert.True(await history.CanRedoAsync());
        var redone = Fixture.First(history.ObserveEvents(), e => e as HistoryEvent.Undone);
        await history.RedoAsync();
        Assert.Equal(0, (await redone).Skipped);
        Assert.NotNull(await annotations.GetAsync(mine));
        Assert.NotNull(await annotations.GetAsync(theirs));
    }
}
