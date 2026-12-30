namespace EmbedPDF;

/// <summary>
/// A kernel error code. <see cref="Value"/> is the wire string.
/// </summary>
/// <remarks>
/// The set is open, so this is a struct rather than an enum: a code the
/// kernel adds later needs no new constant to round-trip, and adding one
/// breaks no caller's <c>switch</c>. A string converts to a code, so
/// <c>error.Code == "quota-exceeded"</c> compares as expected.
/// </remarks>
/// <param name="Value">The wire string, such as <c>not-found</c>.</param>
public readonly record struct PdfErrorCode(string Value)
{
    /// <summary>The wire string; empty for <c>default(PdfErrorCode)</c>.</summary>
    public string Value { get => field ?? string.Empty; init => field = value ?? throw new ArgumentNullException(nameof(value)); } = Value;

    /// <summary><c>permission-denied</c>: the scope, the document's permissions or its password refused it (a wrong unlock password is this).</summary>
    public static PdfErrorCode PermissionDenied { get; } = new("permission-denied");

    /// <summary><c>unsupported</c>: the plugin isn't in the <see cref="PdfViewerOptions"/>, the engine can't do it, or the app set nobody to do it (<see cref="PdfViewer.SetPlatform"/>), such as saving a file.</summary>
    public static PdfErrorCode Unsupported { get; } = new("unsupported");

    /// <summary><c>not-found</c>: no such document, page, annotation or other resource.</summary>
    public static PdfErrorCode NotFound { get; } = new("not-found");

    /// <summary><c>not-ready</c>: the document is still loading, is locked, or failed.</summary>
    public static PdfErrorCode NotReady { get; } = new("not-ready");

    /// <summary><c>invalid-input</c>: an argument the call can't take, or a URL that answers with something other than a PDF. Bytes you pass that aren't a PDF are <see cref="OperationFailed"/>.</summary>
    public static PdfErrorCode InvalidInput { get; } = new("invalid-input");

    /// <summary><c>conflict</c>: the document changed under the call.</summary>
    public static PdfErrorCode Conflict { get; } = new("conflict");

    /// <summary><c>instance-closed</c>: the document closed or the viewer shut down.</summary>
    public static PdfErrorCode InstanceClosed { get; } = new("instance-closed");

    /// <summary><c>operation-cancelled</c>: the call was cancelled.</summary>
    public static PdfErrorCode OperationCancelled { get; } = new("operation-cancelled");

    /// <summary><c>operation-failed</c>: anything else.</summary>
    public static PdfErrorCode OperationFailed { get; } = new("operation-failed");

    /// <summary>
    /// <c>invalid-state</c>, the bindings' own code: a value that didn't
    /// survive the trip across the boundary, such as a count past
    /// <see cref="int.MaxValue"/>. It is a bug to report, not something a
    /// caller did.
    /// </summary>
    public static PdfErrorCode InvalidState { get; } = new("invalid-state");

    /// <summary><c>sync-disabled</c>: <see cref="DocumentSync"/> on a document opened without sync.</summary>
    public static PdfErrorCode SyncDisabled { get; } = new("sync-disabled");

    /// <summary>
    /// <c>other-version</c>: a sync change or snapshot of another file, another
    /// saved layer, or the file before a completed signature.
    /// </summary>
    public static PdfErrorCode OtherVersion { get; } = new("other-version");

    /// <summary>
    /// <c>needs-new-base</c>: pages were added, deleted, restored, reordered or
    /// rotated, something was flattened, or redactions were applied since the
    /// document was opened. The applies and
    /// <see cref="DocumentSync.SnapshotAsync"/> throw it until the document is
    /// saved and opened again, also after an undo.
    /// <see cref="DocumentSync.Client.ObserveChangesAsync"/> doesn't throw it: its stream
    /// goes silent.
    /// </summary>
    public static PdfErrorCode NeedsNewBase { get; } = new("needs-new-base");

    /// <summary><c>wrong-sync-order</c>: a client-order call on a server-ordered document, or the other way round.</summary>
    public static PdfErrorCode WrongSyncOrder { get; } = new("wrong-sync-order");

    /// <summary><c>pending-submissions</c>: a page edit, or another change the server can't order, while a submission waits for its answer.</summary>
    public static PdfErrorCode PendingSubmissions { get; } = new("pending-submissions");

    /// <summary><c>recovery-required</c>: a storage-backed document's storage failed: see <see cref="DocumentSync.Server.GetRecoveryAsync"/>.</summary>
    public static PdfErrorCode RecoveryRequired { get; } = new("recovery-required");

    /// <summary><c>storage-unavailable</c>: the <see cref="ISyncStorage"/> failed to reserve, read or store, or the open's storage options don't hold.</summary>
    public static PdfErrorCode StorageUnavailable { get; } = new("storage-unavailable");

    /// <summary><c>storage-timeout</c>: the <see cref="ISyncStorage"/> didn't answer within its deadline.</summary>
    public static PdfErrorCode StorageTimeout { get; } = new("storage-timeout");

    /// <summary><c>storage-busy</c>: another editor holds the storage slot.</summary>
    public static PdfErrorCode StorageBusy { get; } = new("storage-busy");

    /// <summary><c>storage-release-failed</c>: <see cref="ISyncStorageSession.Release"/> threw when the document closed.</summary>
    public static PdfErrorCode StorageReleaseFailed { get; } = new("storage-release-failed");

    /// <summary><c>no-storage-retry</c>: <see cref="SyncRecovery.RetryAsync"/> with nothing to store again.</summary>
    public static PdfErrorCode NoStorageRetry { get; } = new("no-storage-retry");

    /// <summary><c>no-recovery-copy</c>: <see cref="SyncRecovery.DownloadCopyAsync"/> while no copy can be made.</summary>
    public static PdfErrorCode NoRecoveryCopy { get; } = new("no-recovery-copy");

    /// <summary><c>recovery-copy-timeout</c>: the recovery copy didn't finish within the worker deadline.</summary>
    public static PdfErrorCode RecoveryCopyTimeout { get; } = new("recovery-copy-timeout");

    /// <summary><c>restore-timeout</c>: restoring the stored checkpoint didn't finish within the worker deadline.</summary>
    public static PdfErrorCode RestoreTimeout { get; } = new("restore-timeout");

    /// <summary><c>missing-checkpoint</c>: the storage has no checkpoint, and <see cref="ISyncStorage.RequireExisting"/> said one should exist.</summary>
    public static PdfErrorCode MissingCheckpoint { get; } = new("missing-checkpoint");

    /// <summary><c>invalid-checkpoint</c>: the stored checkpoint can't be read.</summary>
    public static PdfErrorCode InvalidCheckpoint { get; } = new("invalid-checkpoint");

    /// <summary><c>stale-checkpoint</c>: the storage answered that another writer got there first.</summary>
    public static PdfErrorCode StaleCheckpoint { get; } = new("stale-checkpoint");

    /// <summary><c>mixed-base-change</c>: a change whose records belong to more than one file.</summary>
    public static PdfErrorCode MixedBaseChange { get; } = new("mixed-base-change");

    /// <summary><c>sync-too-complex</c>: a change past what the sync engine can order.</summary>
    public static PdfErrorCode SyncTooComplex { get; } = new("sync-too-complex");

    /// <summary><c>pending-full</c>: the submissions waiting for answers already reach their limits.</summary>
    public static PdfErrorCode PendingFull { get; } = new("pending-full");

    /// <summary>The code whose wire string is <paramref name="value"/>.</summary>
    public static implicit operator PdfErrorCode(string value) => new(value);

    /// <summary>The wire string.</summary>
    public override string ToString() => Value;
}
