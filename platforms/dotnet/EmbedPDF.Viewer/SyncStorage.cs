using Microsoft.Extensions.Logging;
using GF = uniffi.epdf_ffi;
using GH = uniffi.epdf_viewer_host;

namespace EmbedPDF;

/// <summary>Who a storage slot belongs to: one exact file and saved layer, for one user.</summary>
/// <param name="Base">The file as opened, with its saved layer when it has one.</param>
/// <param name="UserId">The user the document was opened for (<see cref="PdfViewerOptions.Identity"/>).</param>
public sealed record SyncCheckpointScope(SyncBase Base, string UserId);

/// <summary>
/// A local change waiting for its server answer, and its place in the queue.
/// </summary>
/// <param name="Position">Its place in the queue. It survives removals and retries.</param>
/// <param name="SubmissionId">The id the server's answer names.</param>
/// <param name="ChangeJson">The change as storage keeps it: the engine's JSON, with the ids of its resources in place of their bytes. Store it as it is.</param>
public sealed record StoredSyncSubmission(long Position, string SubmissionId, string ChangeJson);

/// <summary>One row of an effective or kept-aside table, by its key.</summary>
/// <param name="Key">The row's key, in the engine's text form of a <see cref="SyncKey"/>.</param>
/// <param name="Record">The row, or <see langword="null"/> to remove it.</param>
public sealed record SyncCheckpointEntry(string Key, SyncRecord? Record);

/// <summary>One entry of the waiting submissions, by submission id.</summary>
/// <param name="Key">The submission id.</param>
/// <param name="Submission">The submission, or <see langword="null"/> to remove it.</param>
public sealed record SyncStoredSubmissionEntry(string Key, StoredSyncSubmission? Submission);

/// <summary>Bytes a stored row names, by their id (<c>sha256-…</c>).</summary>
/// <param name="Id">The id the rows name.</param>
/// <param name="Bytes">The bytes.</param>
public sealed record SyncResource(string Id, ReadOnlyMemory<byte> Bytes);

/// <summary>What one committed write changed. Apply each list in order, all of it or none.</summary>
/// <param name="Effective">Rows the document shows.</param>
/// <param name="KeptAside">Confirmed rows kept aside while a local edit of the same key waits.</param>
/// <param name="Pending">Waiting submissions.</param>
/// <param name="Resources">Bytes to add.</param>
/// <param name="Released">Ids of bytes no row names any more.</param>
public sealed record SyncCheckpointChanges(
    IReadOnlyList<SyncCheckpointEntry> Effective,
    IReadOnlyList<SyncCheckpointEntry> KeptAside,
    IReadOnlyList<SyncStoredSubmissionEntry> Pending,
    IReadOnlyList<SyncResource> Resources,
    IReadOnlyList<string> Released);

/// <summary>
/// One complete generation, as <see cref="ISyncStorageSession.LoadAsync"/>
/// answers it. Keep each list in the order it was written.
/// </summary>
/// <param name="Version">The version of the batches that wrote it (<see cref="SyncStorageBatch.Version"/>).</param>
/// <param name="Base">The file it belongs to.</param>
/// <param name="UserId">The user it belongs to.</param>
/// <param name="Generation">The generation installed last.</param>
/// <param name="Effective">Rows the document shows, in insertion order.</param>
/// <param name="KeptAside">Confirmed rows kept aside, in insertion order.</param>
/// <param name="Pending">Waiting submissions, in insertion order.</param>
/// <param name="Resources">The bytes the rows and submissions name.</param>
public sealed record SyncCheckpoint(
    int Version,
    SyncBase Base,
    string UserId,
    string Generation,
    IReadOnlyList<SyncRecord> Effective,
    IReadOnlyList<SyncRecord> KeptAside,
    IReadOnlyList<StoredSyncSubmission> Pending,
    IReadOnlyList<SyncResource> Resources)
{
    /// <summary>The checkpoint's format: <c>embedpdf/sync-checkpoint</c>.</summary>
    public string Format { get; init; } = "embedpdf/sync-checkpoint";
}

/// <summary>
/// One atomic publication. Without <paramref name="Changes"/> it claims the
/// slot for a new <paramref name="Owner"/>; with them it updates the slot
/// <paramref name="Owner"/> holds.
/// </summary>
/// <param name="Version">The checkpoint version. A slot written with another version is <see cref="SyncCommitOutcome.Stale"/>.</param>
/// <param name="Owner">The writer the slot belongs to after this batch.</param>
/// <param name="Generation">The generation this batch installs.</param>
/// <param name="Expected">The generation the slot must hold now; <see langword="null"/> for an absent slot.</param>
/// <param name="Changes">What changed, or <see langword="null"/> for a claim.</param>
public sealed record SyncStorageBatch(int Version, string Owner, string Generation, string? Expected, SyncCheckpointChanges? Changes);

/// <summary>What a commit did.</summary>
public enum SyncCommitOutcome
{
    /// <summary>The generation is installed, by this attempt or an earlier one.</summary>
    Stored,
    /// <summary>Another generation, owner or version holds the slot.</summary>
    Stale,
    /// <summary>This attempt definitely installed nothing.</summary>
    Aborted,
}

/// <summary>
/// Where a server-ordered document keeps what the server has not confirmed
/// yet, so an edit survives a restart. Pass it as
/// <see cref="OpenDocumentOptions.SyncStorage"/> with
/// <see cref="OpenSync.Server"/> and a <see cref="PdfViewerOptions.Identity"/>.
/// </summary>
/// <remarks>
/// <para>
/// The members run on the thread pool. A task that fails, or a cancelled one,
/// fails the call: a failed acquire or load fails the open with
/// <see cref="PdfErrorCode.StorageUnavailable"/>, and a failed commit of an
/// edit leaves the document waiting for recovery, since either generation may
/// be durable (<see cref="DocumentSync.Server.GetRecoveryAsync"/>). The token
/// fires when the viewer gives up on a call; its answer may still come and is
/// then ignored, except a session, which is released.
/// </para>
/// <para>
/// Each deadline is a whole number of milliseconds from 1 to 2,147,483,647
/// when the document opens, else the open throws
/// <see cref="PdfErrorCode.InvalidInput"/>.
/// </para>
/// </remarks>
public interface ISyncStorage
{
    /// <summary>Refuse an absent slot (<see cref="PdfErrorCode.MissingCheckpoint"/>) when the app knows a generation should exist.</summary>
    bool RequireExisting => false;

    /// <summary>The deadline of each storage call, each retry included. <see langword="null"/> is 30 seconds.</summary>
    TimeSpan? StorageTimeout => null;

    /// <summary>The deadline of each worker write, unlock check, restore or recovery copy. <see langword="null"/> is 120 seconds.</summary>
    TimeSpan? WorkerTimeout => null;

    /// <summary>How long a failed write waits for <see cref="SyncRecovery.RetryAsync"/> after a failure observer heard of it. <see langword="null"/> is 5 minutes.</summary>
    TimeSpan? RetryDecisionTimeout => null;

    /// <summary>
    /// Reserves the slot of <paramref name="scope"/> for one writer: a session,
    /// or <see langword="null"/> when another editor holds it
    /// (<see cref="PdfErrorCode.StorageBusy"/>). Never take a slot away from a
    /// live writer.
    /// </summary>
    Task<ISyncStorageSession?> AcquireAsync(SyncCheckpointScope scope, CancellationToken cancellationToken);
}

/// <summary>An exclusive reservation for one writer on one exact file and layer.</summary>
public interface ISyncStorageSession
{
    /// <summary>One consistent generation, or <see langword="null"/> only for an absent slot. Leave the slot untouched.</summary>
    Task<SyncCheckpoint?> LoadAsync(CancellationToken cancellationToken);

    /// <summary>
    /// Compares <see cref="SyncStorageBatch.Version"/> and
    /// <see cref="SyncStorageBatch.Expected"/> with the slot atomically. A batch
    /// without changes claims the slot; for one with changes check the owner
    /// too. A retry of an installed generation is
    /// <see cref="SyncCommitOutcome.Stored"/>. <see cref="SyncCommitOutcome.Aborted"/>
    /// means this attempt definitely installed nothing. Refuse calls after
    /// <see cref="Release"/>. Keep each list's order and apply the resources
    /// with the rows, all or none.
    /// </summary>
    Task<SyncCommitOutcome> CommitAsync(SyncStorageBatch batch, CancellationToken cancellationToken);

    /// <summary>
    /// Gives the reservation back, at once, including after a failed or
    /// cancelled open. It runs on the viewer's own thread: don't block. A throw
    /// is reported when the document closes
    /// (<see cref="PdfErrorCode.StorageReleaseFailed"/>).
    /// </summary>
    void Release();
}

/// <summary>
/// Adapts an <see cref="ISyncStorage"/> to the kernel's callback interface.
/// The kernel calls it on its own thread: each call starts on the thread pool
/// and answers its completion exactly once.
/// </summary>
internal sealed class SyncStorageAdapter(ISyncStorage storage, KernelMark mark, ILogger logger) : GH.SyncStorage
{
    /// <summary>The storage and its options, as the open takes them.</summary>
    internal static GH.SyncStorageConfig Config(ISyncStorage storage, KernelMark mark, ILogger logger)
    {
        var options = new GH.SyncStorageOptions(
            storage.RequireExisting,
            Milliseconds(storage.StorageTimeout, nameof(ISyncStorage.StorageTimeout)),
            Milliseconds(storage.WorkerTimeout, nameof(ISyncStorage.WorkerTimeout)),
            Milliseconds(storage.RetryDecisionTimeout, nameof(ISyncStorage.RetryDecisionTimeout)));
        return new GH.SyncStorageConfig(new SyncStorageAdapter(storage, mark, logger), options);
    }

    /// <summary>
    /// A deadline in whole milliseconds, rounded up, checked against the
    /// engine's range here so the open fails with the deadline's name.
    /// </summary>
    static uint? Milliseconds(TimeSpan? deadline, string name)
    {
        if (deadline is not { } value) return null;
        var milliseconds = Math.Ceiling(value.TotalMilliseconds);
        if (milliseconds is < 1 or > int.MaxValue)
        {
            throw new PdfException("TypeError", PdfErrorCode.InvalidInput, $"{name} must be from 1 to 2147483647 milliseconds");
        }
        return (uint)milliseconds;
    }

    public GH.SyncStorageCancellation Acquire(GH.SyncCheckpointScope scope, GH.SyncStorageAcquireCompletion completion)
    {
        // The conversion runs inside the call, so a throw there settles the completion too.
        return Answer(completion, logger, "acquire", token => storage.AcquireAsync(new SyncCheckpointScope(Ffi.ToPublic(scope.Base), scope.UserId), token), session =>
        {
            if (session is null) completion.Busy();
            else completion.Acquired(new SessionAdapter(session, mark, logger));
        }, completion.FailWith);
    }

    /// <summary>
    /// Runs <paramref name="call"/> on the thread pool and answers once: its
    /// value, or its failure. The returned cancellation fires its token.
    /// </summary>
    internal static GH.SyncStorageCancellation Answer<T>(
        IDisposable completion, ILogger logger, string what, Func<CancellationToken, Task<T>> call, Action<T> answered, Action<GF.HostFailure> failed)
    {
        var cancellation = new CancellationTokenSource();
        _ = Task.Run(async () =>
        {
            GF.HostFailure? failure = null;
            T result = default!;
            try
            {
                result = await (call(cancellation.Token) ?? throw new InvalidOperationException($"The sync storage's {what} returned no task.")).ConfigureAwait(false);
            }
            catch (Exception error)
            {
                logger.LogDebug(error, "A sync storage {What} failed.", what);
                failure = FetcherAdapter.Failure(error, cancellation.IsCancellationRequested);
            }
            try
            {
                if (failure is null) answered(result);
                else failed(failure);
            }
            catch (Exception)
            {
                // The viewer shut down first; nobody waits for this answer.
            }
            finally
            {
                completion.Dispose();
                cancellation.Dispose();
            }
        });
        return new Cancellation(cancellation);
    }

    sealed class SessionAdapter(ISyncStorageSession session, KernelMark mark, ILogger logger) : GH.SyncStorageSession
    {
        public GH.SyncStorageCancellation Load(GH.SyncStorageLoadCompletion completion) =>
            Answer(completion, logger, "load", session.LoadAsync, checkpoint => completion.Loaded(checkpoint is null ? null : Ffi.ToFfi(checkpoint)), completion.FailWith);

        public GH.SyncStorageCancellation Commit(GH.SyncStorageBatch batch, GH.SyncStorageCommitCompletion completion)
        {
            return Answer(completion, logger, "commit", token => session.CommitAsync(Ffi.ToPublic(batch), token), outcome => completion.Committed(outcome switch
            {
                SyncCommitOutcome.Stored => GH.SyncCommitOutcome.Stored,
                SyncCommitOutcome.Stale => GH.SyncCommitOutcome.Stale,
                SyncCommitOutcome.Aborted => GH.SyncCommitOutcome.Aborted,
                _ => throw new InvalidOperationException($"{outcome} is not a SyncCommitOutcome."),
            }), completion.FailWith);
        }

        public void Release() => KernelCallback.RunOrFail(mark, session.Release);
    }

    sealed class Cancellation(CancellationTokenSource source) : GH.SyncStorageCancellation
    {
        public void Cancel()
        {
            try
            {
                source.Cancel();
            }
            catch (ObjectDisposedException)
            {
                // The call already finished.
            }
        }
    }
}

internal static partial class Ffi
{
    internal static GH.SyncCheckpoint ToFfi(SyncCheckpoint c) => new(
        c.Format ?? throw new ArgumentException("A checkpoint needs a format."),
        WireInteger.ToUInt32(c.Version, "checkpoint version"),
        ToFfi(c.Base ?? throw new ArgumentException("A checkpoint needs a base.")),
        c.UserId ?? throw new ArgumentException("A checkpoint needs a user id."),
        c.Generation ?? throw new ArgumentException("A checkpoint needs a generation."),
        [.. Arguments.NoNullElements(c.Effective, "effective").Select(ToFfi)],
        [.. Arguments.NoNullElements(c.KeptAside, "kept aside").Select(ToFfi)],
        [.. Arguments.NoNullElements(c.Pending, "pending").Select(ToFfi)],
        [.. Arguments.NoNullElements(c.Resources, "resources").Select(ToFfi)]);

    internal static GH.StoredSyncSubmission ToFfi(StoredSyncSubmission s) => new(
        WireInteger.ToUInt64(s.Position, "submission position"),
        s.SubmissionId ?? throw new ArgumentException("A stored submission needs an id."),
        s.ChangeJson ?? throw new ArgumentException("A stored submission needs its change."));

    internal static StoredSyncSubmission ToPublic(GH.StoredSyncSubmission s) =>
        new(WireInteger.ToLong(s.Position, "submission position"), s.SubmissionId, s.ChangeJson);

    internal static GH.SyncResource ToFfi(SyncResource r) => new(r.Id ?? throw new ArgumentException("A resource needs an id."), r.Bytes.ToArray());

    internal static SyncResource ToPublic(GH.SyncResource r) => new(r.Id, r.Bytes);

    internal static SyncStorageBatch ToPublic(GH.SyncStorageBatch b) => new(
        WireInteger.ToInt(b.Version, "checkpoint version"), b.Owner, b.Generation, b.Expected,
        b.Changes is { } c ? new SyncCheckpointChanges(
            [.. c.Effective.Select(e => new SyncCheckpointEntry(e.Key, e.Record is null ? null : ToPublic(e.Record)))],
            [.. c.KeptAside.Select(e => new SyncCheckpointEntry(e.Key, e.Record is null ? null : ToPublic(e.Record)))],
            [.. c.Pending.Select(e => new SyncStoredSubmissionEntry(e.Key, e.Submission is null ? null : ToPublic(e.Submission)))],
            [.. c.Resources.Select(ToPublic)],
            [.. c.Released]) : null);
}
