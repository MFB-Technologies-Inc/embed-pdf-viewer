using System.Text.Json.Nodes;
using EmbedPDF;

namespace DocsSamples;

public static class Sync
{
    public static async Task ClientExchange(
        PdfViewer viewer, byte[] bytes, Func<string, Task> send, IAsyncEnumerable<string> incoming, CancellationToken stop)
    {
        #region client-exchange
        var document = await viewer.OpenAsync(bytes, new OpenDocumentOptions { Name = "report.pdf", Sync = OpenSync.Client });
        var sync = viewer.GetClientSync(document);

        // One of the two loops failing ends the other.
        using var either = CancellationTokenSource.CreateLinkedTokenSource(stop);
        // Subscribed before anyone edits: a change made earlier is in SnapshotAsync() only.
        var changes = await sync.ObserveChangesAsync(either.Token);

        async Task SendAsync()
        {
            await foreach (var change in changes) await send(DocumentSync.StringifyChange(change));
        }

        async Task ReceiveAsync()
        {
            // Trusts what it's given: `incoming` holds changes your own server already checked.
            await foreach (var text in incoming.WithCancellation(either.Token))
            {
                await sync.ApplyAsync(DocumentSync.ParseChange(text), cancellationToken: either.Token);
            }
        }

        Task[] loops = [SendAsync(), ReceiveAsync()];
        var first = await Task.WhenAny(loops);
        if (!first.IsCompletedSuccessfully) await either.CancelAsync();
        await first; // throws what ended it
        await Task.WhenAll(loops);
        #endregion
    }

    public static async Task Snapshot(PdfViewer viewer, DocumentInfo document, PdfViewer joining, DocumentInfo copy)
    {
        #region snapshot
        // On a copy that's up to date: everything that differs from the file as opened.
        var snapshot = await viewer.GetClientSync(document).SnapshotAsync();
        var parts = DocumentSync.SplitSnapshot(snapshot).Select(DocumentSync.StringifySnapshot).ToList();

        // On the copy that joins, opened from the same bytes. The order of the parts matters.
        var sync = joining.GetClientSync(copy);
        foreach (var part in parts) await sync.ApplySnapshotAsync(DocumentSync.ParseSnapshot(part));
        #endregion
    }

    public static async Task Author(
        PdfViewer viewer, DocumentInfo document, string text, string userId, string displayName, IReadOnlyList<string> scope)
    {
        #region author
        // userId, displayName and scope come from your authenticated session for the sender.
        var author = new SyncAuthor(new SyncIdentity(userId) { DisplayName = displayName }, scope)
        {
            // The AnnotationNamePrefix this person opened the document with.
            NamePrefix = $"{userId}:",
        };
        var result = await viewer.GetClientSync(document)
            .ApplyAsync(DocumentSync.ParseChange(text), new SyncApplyOptions { Author = author });
        foreach (var drop in result.Dropped) Console.WriteLine($"left out {drop.Record.Key} of {drop.AuthorId}: {drop.Reason}");
        #endregion
    }

    public static async Task WhoChanged(PdfViewer viewer, DocumentInfo document, string text)
    {
        #region who-changed
        var sync = viewer.GetClientSync(document);
        using var annotations = await viewer.GetAnnotationAsync(document);
        var result = await sync.ApplyAsync(DocumentSync.ParseChange(text));
        foreach (var record in result.Applied)
        {
            if (record.Deleted || record.Key is null) continue;
            if (await sync.RefOfAsync(record.Key) is not { } annotationRef) continue;
            if (await annotations.GetAsync(annotationRef) is not { } annotation) continue;

            // The user id of whoever made it or changed it last.
            var editor = (string?)JsonNode.Parse(annotation.FieldsJson)?["modifiedBy"];
            Console.WriteLine($"{annotation.Subtype} by {annotation.Author}, last changed by {editor}");
        }
        #endregion
    }

    public static async Task ServerOrder(
        PdfViewer viewer, DocumentInfo document, Func<string, string, Task<string>> submit, CancellationToken stop)
    {
        #region server-order
        var sync = viewer.GetServerSync(document);
        // Hints once at the start when an edit already waits, then after each local edit.
        await foreach (var _ in await sync.ObservePendingAsync(stop))
        {
            foreach (var submission in await sync.PendingAsync(stop))
            {
                var answer = await submit(submission.SubmissionId, DocumentSync.StringifyChange(submission.Change));
                var outcome = await sync.AnswerAsync(DocumentSync.ParseAnswer(answer), stop);
                // Ignored: nothing waited under that id, as when an answer arrives twice.
                if (outcome == SyncAnswerOutcome.Ignored) Console.WriteLine($"already answered: {submission.SubmissionId}");
            }
        }
        #endregion
    }

    /// <summary>Rows your server accepted, as snapshot text, and their place in the document's stream.</summary>
    public sealed record ServerRows(long Position, string Text);

    public static async Task ReceiveRows(
        PdfViewer viewer, DocumentInfo document,
        Func<Task<ServerRows>> loadAll, Func<long, CancellationToken, IAsyncEnumerable<ServerRows>> follow, CancellationToken stop)
    {
        #region receive-rows
        var sync = viewer.GetServerSync(document);
        var start = await loadAll();
        await sync.ApplySnapshotAsync(DocumentSync.ParseSnapshot(start.Text), cancellationToken: stop);

        var position = start.Position;
        while (!stop.IsCancellationRequested)
        {
            try
            {
                await foreach (var rows in follow(position, stop))
                {
                    await sync.ApplySnapshotAsync(DocumentSync.ParseSnapshot(rows.Text), cancellationToken: stop);
                    position = rows.Position; // only now: rows that failed to apply are read again
                }
            }
            catch (IOException error)
            {
                Console.WriteLine($"the connection broke: {error.Message}");
            }
            await Task.Delay(TimeSpan.FromSeconds(2), stop);
        }
        #endregion
    }

    #region storage
    public static async Task<PdfViewer> OpenWithStorage(byte[] bytes, string userId, string displayName, ISyncStorage storage)
    {
        var viewer = await PdfViewer.CreateAsync(new PdfViewerOptions
        {
            Interaction = true,
            Annotation = "",
            // The storage slot belongs to this user, so a missing or blank user id fails the open.
            Identity = new SyncIdentity(userId) { DisplayName = displayName },
        });
        try
        {
            // Restores the stored edits before it returns, or at the unlock for a locked PDF.
            await viewer.OpenAsync(bytes, new OpenDocumentOptions
            {
                Name = "report.pdf", Sync = OpenSync.Server, SyncStorage = storage,
            });
            return viewer;
        }
        catch
        {
            await viewer.DisposeAsync(); // nobody else holds it yet
            throw;
        }
    }
    #endregion

    public static async Task Recovery(
        PdfViewer viewer, DocumentInfo document, Func<Task> freeSomeSpace, Func<ReadOnlyMemory<byte>, Task> keepCopy, CancellationToken stop)
    {
        #region recovery
        // null for a document opened without storage.
        if (await viewer.GetServerSync(document).GetRecoveryAsync(stop) is not { } recovery) return;

        // Subscribe before editing: the failed edit then waits for RetryAsync instead of being refused.
        await foreach (var _ in await recovery.ObserveFailuresAsync(stop))
        {
            await freeSomeSpace();
            try
            {
                await recovery.RetryAsync(stop);
            }
            catch (PdfException error)
            {
                Console.WriteLine($"not stored: {error.Code}");
            }

            // Also after a retry that worked: one that came too late stores the edit but doesn't resume.
            var status = await recovery.GetStatusAsync(stop);
            if (status.State == SyncRecoveryState.Reopen)
            {
                Console.WriteLine("close the document and open it again");
                if (status.CanDownloadCopy) await keepCopy(await recovery.DownloadCopyAsync(stop));
            }
        }
        #endregion
    }

    #region connector
    /// <summary>Your transport: one room per file and layer.</summary>
    public interface IRoom : IAsyncDisposable
    {
        Task SendAsync(string text);
        IAsyncEnumerable<string> ReceiveAsync(CancellationToken cancellationToken);
    }

    public sealed class RoomConnector(Func<string, CancellationToken, Task<IRoom>> joinRoom) : ISyncConnector
    {
        // The viewer takes the connector before it exists, so set this before the first open.
        public PdfViewer? Viewer { get; set; }

        public async Task<IAsyncDisposable?> ConnectAsync(string documentId, CancellationToken connectionEnded)
        {
            var sync = Viewer!.GetClientSync(documentId);
            // The document id is this viewer's own. These hashes are the same on every copy that can sync:
            // one opened with a layer can't exchange changes with one opened without it.
            var file = (await sync.SnapshotAsync(connectionEnded)).Base;
            var room = await joinRoom($"{file.Sha256} {file.LayerSha256}", connectionEnded);
            try
            {
                var sends = await sync.OnChangeAsync(
                    change => room.SendAsync(DocumentSync.StringifyChange(change)), connectionEnded);
                // Not awaited here: the document stays loading until this method returns.
                var receiving = ReceiveAsync(sync, room, connectionEnded);
                return new Connection(room, sends, receiving);
            }
            catch
            {
                await room.DisposeAsync();
                throw;
            }
        }

        static async Task ReceiveAsync(DocumentSync.Client sync, IRoom room, CancellationToken ended)
        {
            try
            {
                await foreach (var text in room.ReceiveAsync(ended))
                {
                    try
                    {
                        await sync.ApplyAsync(DocumentSync.ParseChange(text), cancellationToken: ended);
                    }
                    catch (PdfException error)
                    {
                        Console.WriteLine($"a change wasn't applied: {error.Code}");
                    }
                }
            }
            catch (OperationCanceledException) when (ended.IsCancellationRequested)
            {
            }
            catch (Exception error)
            {
                Console.WriteLine($"the room stopped: {error.Message}"); // reconnect here
            }
        }

        sealed class Connection(IRoom room, IDisposable sends, Task receiving) : IAsyncDisposable
        {
            public async ValueTask DisposeAsync()
            {
                sends.Dispose();
                await receiving;
                await room.DisposeAsync();
            }
        }
    }
    #endregion

    public static async Task<PdfViewer> Connect(
        Func<string, CancellationToken, Task<IRoom>> joinRoom, string userId, string displayName)
    {
        #region connect
        var connector = new RoomConnector(joinRoom);
        var viewer = await PdfViewer.CreateAsync(new PdfViewerOptions
        {
            Interaction = true,
            Annotation = "",
            Identity = new SyncIdentity(userId) { DisplayName = displayName },
            Sync = new ViewerSyncOptions(SyncOrder.Client) { Connector = connector },
        });
        connector.Viewer = viewer;
        #endregion
        return viewer;
    }

    #region key-text
    public static string KeyText(SyncKey key) => key switch
    {
        // The name goes last, because it can hold any character.
        SyncKey.Named named => $"{named.Page.PageObjectNumber}/name/{named.Name}",
        SyncKey.Base { AnnotationRef: AnnotationRef.ObjectNumber file } =>
            $"{file.Page.PageObjectNumber}/object/{file.AnnotObjectNumber}",
        SyncKey.Base { AnnotationRef: AnnotationRef.Index inline } =>
            $"{inline.Page.PageObjectNumber}/index/{inline.Value}",
        _ => throw new ArgumentException("an unknown kind of key", nameof(key)),
    };
    #endregion
}
