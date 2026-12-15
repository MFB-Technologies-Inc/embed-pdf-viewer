using Xunit;

namespace EmbedPDF.Viewer.Tests;

/// <summary><c>doc.sync</c> through <see cref="DocumentSync"/>: the checks every wrapper makes.</summary>
public sealed class SyncTests
{
    const string Square = """{"subtype": "square", "box": {"x": 72, "y": 72, "width": 100, "height": 50}}""";

    static Task<PdfViewer> Viewer() => PdfViewer.CreateAsync(new PdfViewerOptions { Interaction = true, Annotation = "", PageEdit = true });

    static async Task<(DocumentInfo Document, DocumentSync Sync, AnnotationCapability Annotations)> Copy(
        PdfViewer viewer, bool sync, string file = "report", string? namePrefix = null)
    {
        var document = await viewer.OpenAsync(Fixture.Data(file), new OpenDocumentOptions { Sync = sync, AnnotationNamePrefix = namePrefix });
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

    [Fact]
    public async Task TheStreamEndsWhenItsDocumentCloses()
    {
        await using var viewer = await Viewer();
        var closing = await Copy(viewer, sync: true);
        var other = await Copy(viewer, sync: true);
        var live = viewer.StreamCountForTests;
        var changes = await closing.Sync.ObserveChangesAsync();
        var others = await other.Sync.ObserveChangesAsync();
        await viewer.CloseAsync(closing.Document);
        Assert.True(await MetadataTests.Ends(changes));
        Assert.Equal(live + 1, viewer.StreamCountForTests);
        // The other document's goes on.
        await other.Annotations.CreateAsync(Square, (await viewer.GetPagesAsync(other.Document))[0].Page);
        Assert.Single((await Fixture.First(others, c => c as SyncChange)).Records);
    }

    [Fact]
    public async Task ASnapshotAppliedToASecondCopyShowsTheAnnotation()
    {
        await using var viewer = await Viewer();
        var first = await Copy(viewer, sync: true);
        var second = await Copy(viewer, sync: true);
        var (_, square) = await SquareChange(viewer, first.Document, first.Sync, first.Annotations);
        var key = await first.Sync.KeyOfAsync(square);
        Assert.NotNull(key);
        var result = await second.Sync.ApplySnapshotAsync(await first.Sync.SnapshotAsync());
        Assert.Equal([key], result.Applied.Select(r => r.Key));
        Assert.Empty(result.Dropped);
        var shown = await second.Sync.RefOfAsync(key);
        Assert.NotNull(shown);
        Assert.Equal([shown], (await second.Annotations.ListAsync()).Select(a => a.AnnotationRef));
    }

    [Fact]
    public async Task TheNamePrefixStartsTheNameOfAnAnnotationTheDocumentMakes()
    {
        await using var viewer = await Viewer();
        var copy = await Copy(viewer, sync: true, namePrefix: "alice:");
        var square = await copy.Annotations.CreateAsync(Square, (await viewer.GetPagesAsync(copy.Document))[0].Page);
        var key = Assert.IsType<SyncKey.Named>(await copy.Sync.KeyOfAsync(square));
        Assert.Matches("^alice:.", key.Name);
    }

    [Fact]
    public async Task AChangeOfAnotherFileIsRefusedAsOtherVersion()
    {
        await using var viewer = await Viewer();
        var first = await Copy(viewer, sync: true);
        var other = await Copy(viewer, sync: true, file: "colors");
        var (change, _) = await SquareChange(viewer, first.Document, first.Sync, first.Annotations);
        Assert.Equal(PdfErrorCode.OtherVersion, (await Assert.ThrowsAsync<PdfException>(() => other.Sync.ApplyAsync(change))).Code);
    }

    [Fact]
    public async Task APageEditRefusesEveryExchangeAsNeedsNewBase()
    {
        await using var viewer = await Viewer();
        var first = await Copy(viewer, sync: true);
        var second = await Copy(viewer, sync: true);
        var (change, _) = await SquareChange(viewer, first.Document, first.Sync, first.Annotations);
        var edit = await viewer.GetPageEditAsync(second.Document);
        _ = await edit.RotateAsync([(await viewer.GetPagesAsync(second.Document))[0].Page], PageEditTurn.Clockwise);
        Assert.Equal(PdfErrorCode.NeedsNewBase, (await Assert.ThrowsAsync<PdfException>(() => second.Sync.ApplyAsync(change))).Code);
        Assert.Equal(PdfErrorCode.NeedsNewBase, (await Assert.ThrowsAsync<PdfException>(() => second.Sync.SnapshotAsync())).Code);
    }

    [Fact]
    public async Task AnApplyWithAnOriginPublishesTheAnnotation()
    {
        await using var viewer = await Viewer();
        var first = await Copy(viewer, sync: true);
        var second = await Copy(viewer, sync: true);
        var (change, _) = await SquareChange(viewer, first.Document, first.Sync, first.Annotations);
        var events = second.Annotations.ObserveEvents();
        var options = new SyncApplyOptions { Origin = new() { SessionId = "peer-1", At = "2026-12-14T10:00:00.000Z", ServerSequence = 7 } };
        // No public annotation event carries an origin, so this checks what
        // crosses; an_applied_origin_reaches_the_published_event in
        // crates/epdf-viewer-host/src/sync.rs checks the rest of the way.
        var crossed = Ffi.ToFfi(options).Origin;
        Assert.Equal(("peer-1", "2026-12-14T10:00:00.000Z", 7L), (crossed?.SessionId, crossed?.At, crossed?.ServerSequence));
        await second.Sync.ApplyAsync(change, options);
        var created = await Fixture.First(events, e => e as AnnotationEvent.Created);
        Assert.Equal([created.Annotation.AnnotationRef], (await second.Annotations.ListAsync()).Select(a => a.AnnotationRef));
    }

    [Fact]
    public async Task AMissingAuthorIsRefusedNeverATrustedRestore()
    {
        static SyncAuthor? FailedLookup() => null;
        Assert.Throws<ArgumentNullException>("Author", () => new SyncApplyOptions { Author = FailedLookup()! });
        Assert.Throws<ArgumentNullException>("Author", () => new SyncApplyOptions() with { Author = FailedLookup()! });
        await using var viewer = await Viewer();
        var first = await Copy(viewer, sync: true);
        var second = await Copy(viewer, sync: true);
        var (change, _) = await SquareChange(viewer, first.Document, first.Sync, first.Annotations);
        // Left out altogether it is the trusted restore.
        Assert.Single((await second.Sync.ApplyAsync(change, new SyncApplyOptions())).Applied);
    }
}
