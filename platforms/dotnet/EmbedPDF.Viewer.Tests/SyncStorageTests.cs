using System.Text.Json;
using System.Text.Json.Nodes;
using Xunit;

namespace EmbedPDF.Viewer.Tests;

/// <summary>
/// <see cref="ISyncStorage"/>: upstream's storage conformance cases over a
/// storage that keeps each slot in a file, and a server-ordered document whose
/// storage fails and is tried again.
/// </summary>
public sealed class SyncStorageTests : IDisposable
{
    const string Square = """{"subtype": "square", "box": {"x": 72, "y": 72, "width": 100, "height": 50}}""";

    /// <summary>The checkpoint version and format the engine writes today.</summary>
    const int Version = 1;
    const string Format = "embedpdf/sync-checkpoint";

    readonly string directory = Directory.CreateTempSubdirectory("embedpdf-sync-storage-").FullName;

    public void Dispose() => Directory.Delete(directory, recursive: true);

    /// <summary>`scope`: user `ann` on a 2,048-byte file whose hash is 64 `a`s.</summary>
    static SyncCheckpointScope Scope() => new(new SyncBase(new string('a', 64), 2048), "ann");

    /// <summary>`claim`: owner `writer`, nothing expected, generation `g1`.</summary>
    static SyncStorageBatch Claim() => new(Version, "writer", "g1", null, null);

    static SyncStorageBatch Batch(string owner, string expected, string generation, SyncCheckpointChanges? changes) =>
        new(Version, owner, generation, expected, changes);

    static SyncCheckpointChanges Changes(
        IReadOnlyList<SyncCheckpointEntry>? effective = null,
        IReadOnlyList<SyncCheckpointEntry>? keptAside = null,
        IReadOnlyList<SyncStoredSubmissionEntry>? pending = null,
        IReadOnlyList<SyncResource>? resources = null,
        IReadOnlyList<string>? released = null) =>
        new(effective ?? [], keptAside ?? [], pending ?? [], resources ?? [], released ?? []);

    /// <summary>`deletion(name)`: a deleted annotation `name` on page 3, by `ann`, at revision <paramref name="n"/>.</summary>
    static SyncRecord Deletion(string name, int n = 1) => new(
        new SyncKey.Named(new PageRef(3), name),
        Deleted: true,
        $$$"""{"type":"annotation","key":{"kind":"named","page":{"kind":"objectNumber","objectNumber":3},"name":"{{{name}}}"},"rev":{"n":{{{n}}},"session":"writer"},"data":null,"owner":{"userId":"ann","author":null,"groupId":null,"createdBy":null},"resources":{}}""");

    static string KeyOf(SyncRecord record) => JsonNode.Parse(record.Json)!["key"]!.ToJsonString();

    static StoredSyncSubmission Submission(string id, long position, SyncRecord row) => new(position, id,
        $$$"""{"format":"embedpdf/sync-change","version":1,"base":{"sha256":"{{{new string('a', 64)}}}","sizeBytes":2048},"opId":"{{{id}}}","records":[{{{row.Json}}}],"resources":[]}""");

    async Task<ISyncStorageSession> Reserve(ISyncStorage storage) =>
        await storage.AcquireAsync(Scope(), CancellationToken.None) ?? throw new InvalidOperationException("an exclusive storage session");

    // ts: packages/engine/core/src/conformance/runSyncStorageConformance.ts (exclusive claim, idempotent retry, stale generation and owner)
    [Fact]
    public async Task ExclusiveClaimIdempotentRetryStaleGenerationAndOwner()
    {
        var store = new FileSyncStorage(directory);
        var first = await Reserve(store);
        Assert.Null(await first.LoadAsync(CancellationToken.None));
        var other = await store.AcquireAsync(Scope(), CancellationToken.None);
        other?.Release();
        Assert.Null(other);
        Assert.Equal(SyncCommitOutcome.Stored, await first.CommitAsync(Claim(), CancellationToken.None));
        Assert.Equal(SyncCommitOutcome.Stored, await first.CommitAsync(Claim(), CancellationToken.None));
        Assert.Equal(SyncCommitOutcome.Stale, await first.CommitAsync(Claim() with { Generation = "stale" }, CancellationToken.None));
        first.Release();

        var next = await Reserve(store);
        Assert.Equal("g1", (await next.LoadAsync(CancellationToken.None))?.Generation);
        Assert.Equal(SyncCommitOutcome.Stored, await next.CommitAsync(Batch("next", "g1", "g2", null), CancellationToken.None));
        Assert.Equal(SyncCommitOutcome.Stale, await next.CommitAsync(Batch("writer", "g2", "g3", Changes()), CancellationToken.None));
        Assert.Equal("g2", (await next.LoadAsync(CancellationToken.None))?.Generation);
        next.Release();
    }

    // ts: packages/engine/core/src/conformance/runSyncStorageConformance.ts (updates keep insertion order, removals append on reinsertion and submissions keep their positions)
    [Fact]
    public async Task UpdatesKeepInsertionOrderRemovalsAppendOnReinsertionAndSubmissionsKeepTheirPositions()
    {
        var store = new FileSyncStorage(directory);
        var (z, a, newZ) = (Deletion("z"), Deletion("a"), Deletion("z", n: 2));
        var (zk, ak) = (KeyOf(z), KeyOf(a));
        var (first, second) = (Submission("z", 3, z), Submission("a", 7, a));
        const string id = "sha256-ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        var initial = Batch("writer", "g1", "g2", Changes(
            effective: [new(zk, z), new(ak, a)],
            pending: [new("z", first), new("a", second)],
            resources: [new(id, new byte[] { 97, 98, 99 })]));

        var session = await Reserve(store);
        Assert.Equal(SyncCommitOutcome.Stored, await session.CommitAsync(Claim(), CancellationToken.None));
        Assert.Equal(SyncCommitOutcome.Stored, await session.CommitAsync(initial, CancellationToken.None));
        Assert.Equal(SyncCommitOutcome.Stored, await session.CommitAsync(initial, CancellationToken.None));
        Assert.Equal(SyncCommitOutcome.Stored, await session.CommitAsync(
            Batch("writer", "g2", "g3", Changes(effective: [new(zk, newZ)], keptAside: [new(zk, z)])), CancellationToken.None));
        session.Release();

        var reopened = await Reserve(store);
        var loaded = await reopened.LoadAsync(CancellationToken.None) ?? throw new InvalidOperationException("a stored generation");
        Assert.Equal((Format, Version, Scope().Base, "ann", "g3"),
            (loaded.Format, loaded.Version, loaded.Base, loaded.UserId, loaded.Generation));
        Assert.Equal([newZ.Json, a.Json], loaded.Effective.Select(r => r.Json));
        Assert.Equal([z.Json], loaded.KeptAside.Select(r => r.Json));
        Assert.Equal([first, second], loaded.Pending);
        Assert.Equal([(id, "abc")], loaded.Resources.Select(r => (r.Id, System.Text.Encoding.ASCII.GetString(r.Bytes.Span))));
        Assert.Equal(SyncCommitOutcome.Stored, await reopened.CommitAsync(Batch("resumed", "g3", "g4", null), CancellationToken.None));
        Assert.Equal(SyncCommitOutcome.Stored, await reopened.CommitAsync(Batch("resumed", "g4", "g5", Changes(
            effective: [new(zk, null)], keptAside: [new(zk, null)], pending: [new("z", null)], released: [id])), CancellationToken.None));
        Assert.Equal(SyncCommitOutcome.Stored, await reopened.CommitAsync(
            Batch("resumed", "g5", "g6", Changes(effective: [new(zk, z)])), CancellationToken.None));
        loaded = await reopened.LoadAsync(CancellationToken.None) ?? throw new InvalidOperationException("a stored generation");
        Assert.Equal("g6", loaded.Generation);
        Assert.Equal([a.Json, z.Json], loaded.Effective.Select(r => r.Json));
        Assert.Empty(loaded.KeptAside);
        Assert.Equal([second], loaded.Pending);
        Assert.Empty(loaded.Resources);
        reopened.Release();
    }

    /// <summary>
    /// An edit whose store fails twice (the automatic retry included) waits
    /// while a failure observer listens; <see cref="SyncRecovery.RetryAsync"/>
    /// stores the same update again and the edit resolves.
    /// </summary>
    [Fact]
    public async Task AStoreThatFailsWaitsForRetryAndRetryStoresTheEdit()
    {
        var storage = new FileSyncStorage(directory);
        await using var viewer = await PdfViewer.CreateAsync(new PdfViewerOptions
        {
            Interaction = true, Annotation = "", Identity = new SyncIdentity("ann"),
        });
        var document = await viewer.OpenAsync(Fixture.Data("report"), new OpenDocumentOptions { Sync = OpenSync.Server, SyncStorage = storage });
        var sync = viewer.GetServerSync(document);
        var recovery = await sync.GetRecoveryAsync() ?? throw new InvalidOperationException("a storage-backed document has a recovery");
        Assert.Equal(new SyncRecoveryStatus(SyncRecoveryState.Active, false, false), await recovery.GetStatusAsync());
        var failures = await recovery.ObserveFailuresAsync();
        var annotations = await viewer.GetAnnotationAsync(document);
        storage.Faults.Enqueue(CommitFault.Throw);
        storage.Faults.Enqueue(CommitFault.Throw);
        var creating = annotations.CreateAsync(Square, (await viewer.GetPagesAsync(document))[0].Page);
        using var timeout = new CancellationTokenSource(TimeSpan.FromSeconds(10));
        await using (var reading = failures.GetAsyncEnumerator(timeout.Token))
        {
            Assert.True(await reading.MoveNextAsync());
            Assert.Equal(SyncFailureOutcome.Unknown, reading.Current);
        }
        Assert.False(creating.IsCompleted, "the edit waits for the decision");
        var status = await recovery.GetStatusAsync();
        Assert.Equal((SyncRecoveryState.Failed, true), (status.State, status.CanRetry));
        await recovery.RetryAsync();
        await creating.WaitAsync(TimeSpan.FromSeconds(10));
        Assert.Equal(SyncRecoveryState.Active, (await recovery.GetStatusAsync()).State);
        Assert.Single(await sync.PendingAsync());
        await viewer.CloseAsync(document);
        // The stored submission survives the close: a new open restores it.
        var again = await viewer.OpenAsync(Fixture.Data("report"), new OpenDocumentOptions { Sync = OpenSync.Server, SyncStorage = storage });
        Assert.Single(await viewer.GetServerSync(again).PendingAsync());
    }

    /// <summary>
    /// A server-ordered document over <paramref name="storage"/> with a failure
    /// observer, and the page's annotations.
    /// </summary>
    static async Task<(PdfViewer Viewer, DocumentSync.Server Sync, SyncRecovery Recovery, IAsyncEnumerator<SyncFailureOutcome> Failures, AnnotationCapability Annotations, PageRef Page)> OpenStored(FileSyncStorage storage)
    {
        var viewer = await PdfViewer.CreateAsync(new PdfViewerOptions { Interaction = true, Annotation = "", Identity = new SyncIdentity("ann") });
        var document = await viewer.OpenAsync(Fixture.Data("report"), new OpenDocumentOptions { Sync = OpenSync.Server, SyncStorage = storage });
        var sync = viewer.GetServerSync(document);
        var recovery = await sync.GetRecoveryAsync() ?? throw new InvalidOperationException("a storage-backed document has a recovery");
        var failures = (await recovery.ObserveFailuresAsync()).GetAsyncEnumerator();
        return (viewer, sync, recovery, failures, await viewer.GetAnnotationAsync(document), (await viewer.GetPagesAsync(document))[0].Page);
    }

    /// <summary>
    /// Review Focus 2: a commit that answers <paramref name="fault"/> twice (the
    /// automatic retry included) leaves the document as it was, recovery goes
    /// from <see cref="SyncRecoveryState.Retrying"/> to
    /// <see cref="SyncRecoveryState.Failed"/>, and <see cref="SyncRecovery.RetryAsync"/>
    /// stores the very batch that failed without making the edit again.
    /// </summary>
    [Theory]
    [InlineData(CommitFault.Aborted, SyncFailureOutcome.Aborted)]
    [InlineData(CommitFault.Hang, SyncFailureOutcome.Unknown)]
    public async Task AFailedStoreLeavesTheDocumentAndRetryStoresTheSameBatch(CommitFault fault, SyncFailureOutcome heard)
    {
        // A hung commit fails at the storage deadline.
        var storage = new FileSyncStorage(directory) { StorageTimeout = fault == CommitFault.Hang ? TimeSpan.FromMilliseconds(300) : null };
        var (viewer, sync, recovery, failures, annotations, page) = await OpenStored(storage);
        await using var _v = viewer;
        await using var _f = failures;
        var before = (await annotations.ListAsync()).Count;
        var states = new System.Collections.Concurrent.ConcurrentQueue<SyncRecoveryState>();
        storage.DuringFault = async () => states.Enqueue((await recovery.GetStatusAsync()).State);
        storage.Faults.Enqueue(fault);
        storage.Faults.Enqueue(fault);
        var creating = annotations.CreateAsync(Square, page);
        Assert.True(await failures.MoveNextAsync().AsTask().WaitAsync(TimeSpan.FromSeconds(10)));
        Assert.Equal(heard, failures.Current);
        // The first attempt runs while the edit is active, the automatic retry while it is retrying.
        Assert.Equal([SyncRecoveryState.Active, SyncRecoveryState.Retrying], states);
        var status = await recovery.GetStatusAsync();
        Assert.Equal((SyncRecoveryState.Failed, true), (status.State, status.CanRetry));
        Assert.False(creating.IsCompleted, "the edit waits for the decision");
        // A waiting edit is in the document, not yet answered.
        Assert.Equal(before + 1, (await annotations.ListAsync()).Count);

        await recovery.RetryAsync();
        await creating.WaitAsync(TimeSpan.FromSeconds(10));
        Assert.Equal(SyncRecoveryState.Active, (await recovery.GetStatusAsync()).State);
        Assert.Equal(before + 1, (await annotations.ListAsync()).Count);
        Assert.Single(await sync.PendingAsync());
        // Three attempts of one update: the first, the automatic retry and the
        // app's retry, all of one generation and one batch, and the edit is in
        // the document once.
        var updates = storage.Updates.ToArray();
        Assert.Equal(3, updates.Length);
        Assert.Single(updates.Select(update => JsonNode.Parse(update)!["Generation"]!.GetValue<string>()).Distinct());
        Assert.All(updates, update => Assert.Equal(updates[0], update));
    }

    /// <summary>
    /// A stale commit means another writer holds the slot. The engine drops the
    /// batch, so nothing is left to retry: the edit is refused at once, the
    /// document stays as it was, and recovery says reopen without passing
    /// through retrying or failed, even with a failure observer open
    /// (<c>crates/epdf-viewer-host/src/sync_storage/checkpoint_writer.rs:189-191</c>).
    /// </summary>
    [Fact]
    public async Task AStaleStoreRefusesTheEditAndLeavesNothingToRetry()
    {
        var storage = new FileSyncStorage(directory);
        var (viewer, sync, recovery, failures, annotations, page) = await OpenStored(storage);
        await using var _v = viewer;
        await using var _f = failures;
        var before = (await annotations.ListAsync()).Count;
        var states = new System.Collections.Concurrent.ConcurrentQueue<SyncRecoveryState>();
        storage.DuringFault = async () => states.Enqueue((await recovery.GetStatusAsync()).State);
        storage.Faults.Enqueue(CommitFault.Stale);
        var refused = await Assert.ThrowsAsync<PdfException>(() => annotations.CreateAsync(Square, page).WaitAsync(TimeSpan.FromSeconds(10)));
        Assert.Equal(PdfErrorCode.RecoveryRequired, refused.Code);
        Assert.Single(storage.Updates);
        Assert.Equal([SyncRecoveryState.Active], states);
        Assert.Equal(before, (await annotations.ListAsync()).Count);
        Assert.Equal(new SyncRecoveryStatus(SyncRecoveryState.Reopen, false, false), await recovery.GetStatusAsync());
        Assert.Equal(PdfErrorCode.NoStorageRetry, (await Assert.ThrowsAsync<PdfException>(() => recovery.RetryAsync())).Code);
        Assert.Single(storage.Updates);
        Assert.Equal(before, (await annotations.ListAsync()).Count);
        // The document itself asks to be reopened.
        Assert.Equal(PdfErrorCode.RecoveryRequired, (await Assert.ThrowsAsync<PdfException>(() => sync.PendingAsync())).Code);
    }
}

/// <summary>What one faulted commit does instead of storing.</summary>
public enum CommitFault
{
    /// <summary>Throws.</summary>
    Throw,
    /// <summary>Answers <see cref="SyncCommitOutcome.Stale"/>.</summary>
    Stale,
    /// <summary>Answers <see cref="SyncCommitOutcome.Aborted"/>.</summary>
    Aborted,
    /// <summary>Never answers; ends when the viewer cancels it.</summary>
    Hang,
}

/// <summary>
/// A storage that keeps each slot in a JSON file of its own. A slot is held by
/// one session at a time in this process. Each commit takes the next of
/// <see cref="Faults"/>, if any, instead of storing.
/// </summary>
sealed class FileSyncStorage(string directory) : ISyncStorage
{
    static readonly HashSet<string> Held = [];
    static readonly Lock HeldGate = new();

    /// <summary>What the next commits do instead of storing, one per commit.</summary>
    public readonly System.Collections.Concurrent.ConcurrentQueue<CommitFault> Faults = new();

    /// <summary>Awaited inside each faulted commit, before it answers.</summary>
    public Func<Task>? DuringFault;

    /// <summary>Every update batch (one with changes) as it was asked, in JSON, faulted or not.</summary>
    public readonly System.Collections.Concurrent.ConcurrentQueue<string> Updates = new();

    /// <inheritdoc/>
    public TimeSpan? StorageTimeout { get; init; }

    public Task<ISyncStorageSession?> AcquireAsync(SyncCheckpointScope scope, CancellationToken cancellationToken)
    {
        var name = $"{scope.Base.Sha256}-{scope.Base.LayerSha256 ?? "none"}-{Convert.ToHexString(System.Text.Encoding.UTF8.GetBytes(scope.UserId))}.json";
        var path = Path.Combine(directory, name);
        lock (HeldGate)
        {
            if (!Held.Add(path)) return Task.FromResult<ISyncStorageSession?>(null);
        }
        return Task.FromResult<ISyncStorageSession?>(new Session(this, path, scope));
    }

    /// <summary>One slot as the file keeps it. Each table is a list of key and value, in insertion order.</summary>
    sealed class Slot
    {
        public int Version { get; set; }
        public string Owner { get; set; } = "";
        public string Generation { get; set; } = "";
        public List<KeyValuePair<string, Row>> Effective { get; set; } = [];
        public List<KeyValuePair<string, Row>> KeptAside { get; set; } = [];
        public List<KeyValuePair<string, Pending>> Pending { get; set; } = [];
        public List<KeyValuePair<string, string>> Resources { get; set; } = [];
    }

    sealed record Row(bool Deleted, string Json);

    sealed record Pending(long Position, string SubmissionId, string ChangeJson);

    static void Apply<T>(List<KeyValuePair<string, T>> table, string key, T? value) where T : class
    {
        var at = table.FindIndex(entry => entry.Key == key);
        if (value is null)
        {
            if (at >= 0) table.RemoveAt(at);
        }
        else if (at >= 0)
        {
            table[at] = new(key, value);
        }
        else
        {
            table.Add(new(key, value));
        }
    }

    sealed class Session(FileSyncStorage storage, string path, SyncCheckpointScope scope) : ISyncStorageSession
    {
        readonly Lock gate = new();
        bool released;

        Slot? Read() => File.Exists(path) ? JsonSerializer.Deserialize<Slot>(File.ReadAllText(path)) : null;

        public Task<SyncCheckpoint?> LoadAsync(CancellationToken cancellationToken)
        {
            lock (gate)
            {
                if (released) throw new InvalidOperationException("released");
                if (Read() is not { } slot) return Task.FromResult<SyncCheckpoint?>(null);
                // The engine reads a row's JSON alone; the key stays unread here.
                static SyncRecord Record(Row row) => new(null, row.Deleted, row.Json);
                return Task.FromResult<SyncCheckpoint?>(new SyncCheckpoint(slot.Version, scope.Base, scope.UserId, slot.Generation,
                    [.. slot.Effective.Select(e => Record(e.Value))],
                    [.. slot.KeptAside.Select(e => Record(e.Value))],
                    [.. slot.Pending.Select(e => new StoredSyncSubmission(e.Value.Position, e.Value.SubmissionId, e.Value.ChangeJson))],
                    [.. slot.Resources.Select(e => new SyncResource(e.Key, Convert.FromBase64String(e.Value)))]));
            }
        }

        public async Task<SyncCommitOutcome> CommitAsync(SyncStorageBatch batch, CancellationToken cancellationToken)
        {
            if (batch.Changes is not null) storage.Updates.Enqueue(JsonSerializer.Serialize(batch));
            if (storage.Faults.TryDequeue(out var fault))
            {
                if (storage.DuringFault is { } during) await during();
                switch (fault)
                {
                    case CommitFault.Stale:
                        return SyncCommitOutcome.Stale;
                    case CommitFault.Aborted:
                        return SyncCommitOutcome.Aborted;
                    case CommitFault.Hang:
                        await Task.Delay(Timeout.Infinite, cancellationToken);
                        throw new InvalidOperationException("unreachable");
                    default:
                        throw new IOException("the disk is full");
                }
            }
            return Store(batch);
        }

        SyncCommitOutcome Store(SyncStorageBatch batch)
        {
            lock (gate)
            {
                if (released) throw new InvalidOperationException("released");
                var slot = Read();
                // A retry of the generation the slot holds is stored.
                if (slot is not null && slot.Generation == batch.Generation && slot.Owner == batch.Owner && slot.Version == batch.Version)
                {
                    return SyncCommitOutcome.Stored;
                }
                if (slot is not null && slot.Version != batch.Version) return SyncCommitOutcome.Stale;
                if (slot?.Generation != batch.Expected) return SyncCommitOutcome.Stale;
                if (batch.Changes is { } changes && slot?.Owner != batch.Owner) return SyncCommitOutcome.Stale;
                slot ??= new Slot();
                slot.Version = batch.Version;
                slot.Owner = batch.Owner;
                slot.Generation = batch.Generation;
                if (batch.Changes is { } c)
                {
                    foreach (var e in c.Effective) Apply(slot.Effective, e.Key, e.Record is { } r ? new Row(r.Deleted, r.Json) : null);
                    foreach (var e in c.KeptAside) Apply(slot.KeptAside, e.Key, e.Record is { } r ? new Row(r.Deleted, r.Json) : null);
                    foreach (var e in c.Pending)
                    {
                        Apply(slot.Pending, e.Key, e.Submission is { } s ? new Pending(s.Position, s.SubmissionId, s.ChangeJson) : null);
                    }
                    foreach (var resource in c.Resources) Apply(slot.Resources, resource.Id, Convert.ToBase64String(resource.Bytes.Span));
                    foreach (var id in c.Released) Apply<string>(slot.Resources, id, null);
                }
                var written = path + ".new";
                File.WriteAllText(written, JsonSerializer.Serialize(slot));
                File.Move(written, path, overwrite: true);
                return SyncCommitOutcome.Stored;
            }
        }

        public void Release()
        {
            lock (gate) released = true;
            lock (HeldGate) Held.Remove(path);
        }
    }
}
