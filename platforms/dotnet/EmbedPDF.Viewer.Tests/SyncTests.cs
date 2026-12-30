using Xunit;

namespace EmbedPDF.Viewer.Tests;

/// <summary><c>doc.sync</c> through <see cref="DocumentSync"/>: the checks every wrapper makes.</summary>
public sealed class SyncTests
{
    const string Square = """{"subtype": "square", "box": {"x": 72, "y": 72, "width": 100, "height": 50}}""";

    static Task<PdfViewer> Viewer() => PdfViewer.CreateAsync(new PdfViewerOptions { Interaction = true, Annotation = "", PageEdit = true });

    static async Task<(DocumentInfo Document, DocumentSync.Client Sync, AnnotationCapability Annotations)> Copy(
        PdfViewer viewer, OpenSync? sync, string file = "report", string? namePrefix = null)
    {
        var document = await viewer.OpenAsync(Fixture.Data(file), new OpenDocumentOptions { Sync = sync, AnnotationNamePrefix = namePrefix });
        return (document, viewer.GetClientSync(document), await viewer.GetAnnotationAsync(document));
    }

    /// <summary>The change a square drawn on <paramref name="document"/> sends, and the square.</summary>
    static async Task<(SyncChange Change, AnnotationRef Square)> SquareChange(
        PdfViewer viewer, DocumentInfo document, DocumentSync.Client sync, AnnotationCapability annotations)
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
        var (_, sync, _) = await Copy(viewer, sync: null);
        Assert.Equal(PdfErrorCode.SyncDisabled, (await Assert.ThrowsAsync<PdfException>(() => sync.SnapshotAsync())).Code);
        Assert.Equal(PdfErrorCode.SyncDisabled, (await Assert.ThrowsAsync<PdfException>(() => sync.ObserveChangesAsync())).Code);
    }

    [Fact]
    public async Task ARecordFromOneDocumentAppliedToASecondCopyShowsTheAnnotation()
    {
        await using var viewer = await Viewer();
        var first = await Copy(viewer, sync: OpenSync.Client);
        var second = await Copy(viewer, sync: OpenSync.Client);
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
        var first = await Copy(viewer, sync: OpenSync.Client);
        var second = await Copy(viewer, sync: OpenSync.Client);
        var (change, _) = await SquareChange(viewer, first.Document, first.Sync, first.Annotations);
        var reader = new SyncAuthor(new SyncIdentity("reader"), ["annotations:update:self"]);
        var result = await second.Sync.ApplyAsync(change, new SyncApplyOptions { Author = reader });
        Assert.Empty(result.Applied);
        Assert.Equal([SyncDropReason.PermissionDenied], result.Dropped.Select(d => d.Reason));
        Assert.Equal("reader", result.Dropped[0].AuthorId);
        Assert.Empty((await second.Sync.SnapshotAsync()).Records);
        Assert.Empty(await second.Annotations.ListAsync());
    }

    [Fact]
    public async Task TheStreamEndsWhenItsDocumentCloses()
    {
        await using var viewer = await Viewer();
        var closing = await Copy(viewer, sync: OpenSync.Client);
        var other = await Copy(viewer, sync: OpenSync.Client);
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
        var first = await Copy(viewer, sync: OpenSync.Client);
        var second = await Copy(viewer, sync: OpenSync.Client);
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
        var copy = await Copy(viewer, sync: OpenSync.Client, namePrefix: "alice:");
        var square = await copy.Annotations.CreateAsync(Square, (await viewer.GetPagesAsync(copy.Document))[0].Page);
        var key = Assert.IsType<SyncKey.Named>(await copy.Sync.KeyOfAsync(square));
        Assert.Matches("^alice:.", key.Name);
    }

    [Fact]
    public async Task AChangeOfAnotherFileIsRefusedAsOtherVersion()
    {
        await using var viewer = await Viewer();
        var first = await Copy(viewer, sync: OpenSync.Client);
        var other = await Copy(viewer, sync: OpenSync.Client, file: "colors");
        var (change, _) = await SquareChange(viewer, first.Document, first.Sync, first.Annotations);
        Assert.Equal(PdfErrorCode.OtherVersion, (await Assert.ThrowsAsync<PdfException>(() => other.Sync.ApplyAsync(change))).Code);
    }

    [Fact]
    public async Task APageEditRefusesEveryExchangeAsNeedsNewBase()
    {
        await using var viewer = await Viewer();
        var first = await Copy(viewer, sync: OpenSync.Client);
        var second = await Copy(viewer, sync: OpenSync.Client);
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
        var first = await Copy(viewer, sync: OpenSync.Client);
        var second = await Copy(viewer, sync: OpenSync.Client);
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
        var first = await Copy(viewer, sync: OpenSync.Client);
        var second = await Copy(viewer, sync: OpenSync.Client);
        var (change, _) = await SquareChange(viewer, first.Document, first.Sync, first.Annotations);
        // Left out altogether it is the trusted restore.
        Assert.Single((await second.Sync.ApplyAsync(change, new SyncApplyOptions())).Applied);
    }

    static async Task<DocumentInfo> OpenIn(PdfViewer viewer, OpenSync? sync) =>
        await viewer.OpenAsync(Fixture.Data("report"), new OpenDocumentOptions { Sync = sync });

    /// <summary>The server's answer that confirms every record of <paramref name="submission"/> as sent.</summary>
    static SyncAnswer Confirm(SyncSubmission submission) =>
        new(submission.Change.Base, submission.SubmissionId, submission.Change.Records, [], submission.Change.Resources);

    /// <summary>The pending submissions once a hint says there are some.</summary>
    static async Task<IReadOnlyList<SyncSubmission>> NextPending(DocumentSync.Server sync, IAsyncEnumerator<SyncPendingSignal> hints)
    {
        while (await hints.MoveNextAsync().AsTask().WaitAsync(TimeSpan.FromSeconds(10)))
        {
            var pending = await sync.PendingAsync();
            if (pending.Count > 0) return pending;
        }
        throw new InvalidOperationException("the hints ended first");
    }

    // ts: packages/engine/main/test/sync-opt-in.test.ts:193
    [Fact]
    public async Task CallsOutsideTheChosenOrderAreRefusedWithWrongSyncOrder()
    {
        await using var viewer = await Viewer();
        var server = await OpenIn(viewer, OpenSync.Server);
        var client = await OpenIn(viewer, OpenSync.Client);
        var off = await OpenIn(viewer, OpenSync.Off);
        Assert.Equal(SyncOrder.Server, Assert.IsType<DocumentSync.Server>(await viewer.GetSyncAsync(server)).Order);
        Assert.Equal(SyncOrder.Client, Assert.IsType<DocumentSync.Client>(await viewer.GetSyncAsync(client)).Order);
        Assert.Null(Assert.IsType<DocumentSync.Disabled>(await viewer.GetSyncAsync(off)).Order);
        Assert.Equal(PdfErrorCode.WrongSyncOrder, (await Assert.ThrowsAsync<PdfException>(() => viewer.GetClientSync(server).ObserveChangesAsync())).Code);
        Assert.Equal(PdfErrorCode.WrongSyncOrder, (await Assert.ThrowsAsync<PdfException>(() => viewer.GetServerSync(client).PendingAsync())).Code);
        Assert.Equal(PdfErrorCode.WrongSyncOrder, (await Assert.ThrowsAsync<PdfException>(() => viewer.GetServerSync(client).ObservePendingAsync())).Code);
        Assert.Equal(PdfErrorCode.SyncDisabled, (await Assert.ThrowsAsync<PdfException>(() => viewer.GetServerSync(off).PendingAsync())).Code);
        Assert.Equal(PdfErrorCode.SyncDisabled, (await Assert.ThrowsAsync<PdfException>(() => viewer.GetClientSync(off).SnapshotAsync())).Code);
        // In-memory server order keeps nothing in storage.
        Assert.Null(await viewer.GetServerSync(server).GetRecoveryAsync());
    }

    /// <summary>
    /// Server order: an edit waits as a submission until the server answers. An
    /// answer that confirms it settles it, once; one that keeps the server's row
    /// refuses a later delete, and the annotation comes back.
    /// </summary>
    [Fact]
    public async Task AnAnswerSettlesASubmissionAndARefusedDeleteBringsTheAnnotationBack()
    {
        await using var viewer = await Viewer();
        var document = await OpenIn(viewer, OpenSync.Server);
        var sync = viewer.GetServerSync(document);
        var annotations = await viewer.GetAnnotationAsync(document);
        await using var hints = (await sync.ObservePendingAsync()).GetAsyncEnumerator();
        Assert.Empty(await sync.PendingAsync());
        var square = await annotations.CreateAsync(Square, (await viewer.GetPagesAsync(document))[0].Page);
        var created = Assert.Single(await NextPending(sync, hints));
        // The answer crosses as text and back.
        var confirmed = DocumentSync.ParseAnswer(DocumentSync.StringifyAnswer(Confirm(created)));
        Assert.Equal(created.SubmissionId, confirmed.SubmissionId);
        Assert.Equal(SyncAnswerOutcome.Settled, await sync.AnswerAsync(confirmed));
        Assert.Equal(SyncAnswerOutcome.Ignored, await sync.AnswerAsync(confirmed));
        Assert.Empty(await sync.PendingAsync());
        Assert.Single((await sync.SnapshotAsync()).Records);

        await annotations.DeleteAsync(square);
        Assert.Empty(await annotations.ListAsync());
        var deleted = Assert.Single(await NextPending(sync, hints));
        Assert.True(Assert.Single(deleted.Change.Records).Deleted);
        // The server keeps its row: the delete is refused.
        var refused = new SyncAnswer(deleted.Change.Base, deleted.SubmissionId, created.Change.Records, [], created.Change.Resources);
        Assert.Equal(SyncAnswerOutcome.Settled, await sync.AnswerAsync(refused));
        Assert.Empty(await sync.PendingAsync());
        var back = Assert.Single(await annotations.ListAsync());
        Assert.Equal(await sync.KeyOfAsync(back.AnnotationRef), created.Change.Records[0].Key);
    }

    /// <summary>
    /// A connector that throws, at once or from its task, fails the open with
    /// <see cref="PdfErrorCode.OperationFailed"/>, whatever it threw.
    /// </summary>
    [Fact]
    public async Task AConnectThatThrowsFailsTheOpenWithOperationFailed()
    {
        var thrown = new Func<Task<IAsyncDisposable?>>[]
        {
            () => throw new IOException("the room is full"),
            async () =>
            {
                await Task.Yield();
                throw new PdfException(PdfErrorCode.PermissionDenied, "the room is closed");
            },
        };
        foreach (var connect in thrown)
        {
            await using var viewer = await PdfViewer.CreateAsync(new PdfViewerOptions
            {
                Interaction = true, Annotation = "", Sync = new ViewerSyncOptions(SyncOrder.Client) { Connector = new ThrowingConnector(connect) },
            });
            var refused = await Assert.ThrowsAsync<PdfException>(() => viewer.OpenAsync(Fixture.Data("report")).WaitAsync(TimeSpan.FromSeconds(10)));
            Assert.Equal(PdfErrorCode.OperationFailed, refused.Code);
            Assert.StartsWith("initial sync of", refused.Detail);
        }
    }

    sealed class ThrowingConnector(Func<Task<IAsyncDisposable?>> connect) : ISyncConnector
    {
        public Task<IAsyncDisposable?> ConnectAsync(string documentId, CancellationToken connectionEnded) => connect();
    }

    /// <summary>A connector that records its connections, and a send held until the test lets it go.</summary>
    sealed class Connector : ISyncConnector
    {
        public readonly TaskCompletionSource<string> Connected = new(TaskCreationOptions.RunContinuationsAsynchronously);
        public readonly TaskCompletionSource Aborted = new(TaskCreationOptions.RunContinuationsAsynchronously);
        public readonly TaskCompletionSource Ended = new(TaskCreationOptions.RunContinuationsAsynchronously);

        public Task<IAsyncDisposable?> ConnectAsync(string documentId, CancellationToken connectionEnded)
        {
            connectionEnded.Register(() => Aborted.TrySetResult());
            Connected.TrySetResult(documentId);
            return Task.FromResult<IAsyncDisposable?>(new Connection(Ended));
        }

        sealed class Connection(TaskCompletionSource ended) : IAsyncDisposable
        {
            public ValueTask DisposeAsync()
            {
                ended.TrySetResult();
                return ValueTask.CompletedTask;
            }
        }
    }

    /// <summary>
    /// Closing a connected client-order document while a change is being sent
    /// waits for the send before the connection's token fires and it ends.
    /// </summary>
    [Fact]
    public async Task AClosingDocumentWaitsForTheChangeBeingSent()
    {
        var connector = new Connector();
        await using var viewer = await PdfViewer.CreateAsync(new PdfViewerOptions
        {
            Interaction = true, Annotation = "", Sync = new ViewerSyncOptions(SyncOrder.Client) { Connector = connector },
        });
        var document = await viewer.OpenAsync(Fixture.Data("report"));
        Assert.Equal(document.Id, await connector.Connected.Task);
        var sync = Assert.IsType<DocumentSync.Client>(await viewer.GetSyncAsync(document));
        var sending = new TaskCompletionSource<SyncChange>(TaskCreationOptions.RunContinuationsAsynchronously);
        var sent = new TaskCompletionSource(TaskCreationOptions.RunContinuationsAsynchronously);
        using var _ = await sync.OnChangeAsync(async change =>
        {
            sending.TrySetResult(change);
            await sent.Task;
        });
        var annotations = await viewer.GetAnnotationAsync(document);
        // The plugins are torn down before the connection ends, so this stream
        // ends first: then the close is at the connection's end.
        var torndown = Task.Run(async () =>
        {
            await foreach (var _ in annotations.ObserveEvents()) { }
        });
        await annotations.CreateAsync(Square, (await viewer.GetPagesAsync(document))[0].Page);
        Assert.Single((await sending.Task.WaitAsync(TimeSpan.FromSeconds(10))).Records);
        var closing = viewer.CloseAsync(document);
        await torndown.WaitAsync(TimeSpan.FromSeconds(10));
        // One more call through the kernel: anything the close did after the
        // teardown without waiting, the abort included, has happened by now.
        await viewer.GetDocumentsAsync();
        Assert.False(closing.IsCompleted, "the close waits for the send");
        Assert.False(connector.Aborted.Task.IsCompleted, "the connection ended before the send finished");
        Assert.False(connector.Ended.Task.IsCompleted);
        sent.SetResult();
        await closing.WaitAsync(TimeSpan.FromSeconds(10));
        await connector.Aborted.Task.WaitAsync(TimeSpan.FromSeconds(10));
        await connector.Ended.Task.WaitAsync(TimeSpan.FromSeconds(10));
    }
}
