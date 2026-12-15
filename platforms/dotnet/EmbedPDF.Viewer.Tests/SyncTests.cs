using Xunit;

namespace EmbedPDF.Viewer.Tests;

/// <summary><c>doc.sync</c> through <see cref="DocumentSync"/>: the three checks every wrapper makes.</summary>
public sealed class SyncTests
{
    const string Square = """{"subtype": "square", "box": {"x": 72, "y": 72, "width": 100, "height": 50}}""";

    static Task<PdfViewer> Viewer() => PdfViewer.CreateAsync(new PdfViewerOptions { Interaction = true, Annotation = "" });

    static async Task<(DocumentInfo Document, DocumentSync Sync, AnnotationCapability Annotations)> Copy(PdfViewer viewer, bool sync)
    {
        var document = await viewer.OpenAsync(Fixture.Data("report"), new OpenDocumentOptions { Sync = sync });
        return (document, viewer.GetSync(document), await viewer.GetAnnotationAsync(document));
    }

    /// <summary>The change a square drawn on <paramref name="document"/> sends, and the square.</summary>
    static async Task<(SyncChange Change, AnnotationRef Square)> SquareChange(
        PdfViewer viewer, DocumentInfo document, DocumentSync sync, AnnotationCapability annotations)
    {
        var changes = await sync.ObserveChangesAsync();
        var page = (await viewer.GetPagesAsync(document))[0].Page;
        var square = await annotations.CreateAsync(Square, page);
        using var timeout = new CancellationTokenSource(TimeSpan.FromSeconds(10));
        await foreach (var change in changes.WithCancellation(timeout.Token)) return (change, square);
        throw new InvalidOperationException("the stream ended first");
    }

    [Fact]
    public async Task OptInOffAnswersSyncDisabled()
    {
        await using var viewer = await Viewer();
        var (_, sync, _) = await Copy(viewer, sync: false);
        Assert.Equal(PdfErrorCode.SyncDisabled, (await Assert.ThrowsAsync<PdfException>(() => sync.SnapshotAsync())).Code);
        Assert.Equal(PdfErrorCode.SyncDisabled, (await Assert.ThrowsAsync<PdfException>(() => sync.ObserveChangesAsync())).Code);
    }

    [Fact]
    public async Task ARecordFromOneDocumentAppliedToASecondCopyShowsTheAnnotation()
    {
        await using var viewer = await Viewer();
        var first = await Copy(viewer, sync: true);
        var second = await Copy(viewer, sync: true);
        var (change, square) = await SquareChange(viewer, first.Document, first.Sync, first.Annotations);
        Assert.Single(change.Records);
        var key = await first.Sync.KeyOfAsync(square);
        Assert.NotNull(key);
        Assert.Equal(key, change.Records[0].Key);
        Assert.Null(await second.Sync.RefOfAsync(key));
        // As an app moves it: through the text form.
        var result = await second.Sync.ApplyAsync(DocumentSync.ParseChange(DocumentSync.StringifyChange(change)));
        Assert.Single(result.Applied);
        Assert.Empty(result.Dropped);
        var shown = await second.Sync.RefOfAsync(key);
        Assert.NotNull(shown);
        Assert.Equal([shown], (await second.Annotations.ListAsync()).Select(a => a.AnnotationRef));
        Assert.Single((await second.Sync.SnapshotAsync()).Records);
    }

    [Fact]
    public async Task AnAuthorWithoutRightsIsRefused()
    {
        await using var viewer = await Viewer();
        var first = await Copy(viewer, sync: true);
        var second = await Copy(viewer, sync: true);
        var (change, _) = await SquareChange(viewer, first.Document, first.Sync, first.Annotations);
        var reader = new SyncAuthor(new SyncIdentity("reader"), ["annotations:update:self"]);
        var result = await second.Sync.ApplyAsync(change, new SyncApplyOptions { Author = reader });
        Assert.Empty(result.Applied);
        Assert.Equal([SyncDropReason.PermissionDenied], result.Dropped.Select(d => d.Reason));
        Assert.Empty((await second.Sync.SnapshotAsync()).Records);
        Assert.Empty(await second.Annotations.ListAsync());
    }
}
