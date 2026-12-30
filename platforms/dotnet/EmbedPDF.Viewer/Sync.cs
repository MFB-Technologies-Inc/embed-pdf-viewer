using System.Diagnostics.CodeAnalysis;
using Microsoft.Extensions.Logging;
using GF = uniffi.epdf_ffi;
using GH = uniffi.epdf_viewer_host;

namespace EmbedPDF;

/// <summary>The file a sync change belongs to.</summary>
/// <param name="Sha256">SHA-256 of the file as opened, in lowercase hex.</param>
/// <param name="SizeBytes">The file's size in bytes.</param>
/// <param name="LayerSha256">SHA-256 of the saved layer the document was opened with; <see langword="null"/> for none.</param>
public sealed record SyncBase(string Sha256, long SizeBytes, string? LayerSha256 = null);

/// <summary>The name of an annotation that is the same on every copy of one file. It never changes.</summary>
public abstract record SyncKey
{
    private protected SyncKey() { }

    /// <summary>A name on the annotation's page: its <c>/NM</c> in the file, or one the engine minted.</summary>
    /// <param name="Page">The annotation's page.</param>
    /// <param name="Name">The name.</param>
    public sealed record Named(PageRef Page, string Name) : SyncKey;

    /// <summary>An annotation that came with the file without a name, by its ref in that file.</summary>
    /// <param name="AnnotationRef">The annotation in the file as opened.</param>
    public sealed record Base(AnnotationRef AnnotationRef) : SyncKey;
}

/// <summary>One annotation's state in a change or snapshot.</summary>
/// <param name="Key">The annotation; <see langword="null"/> only in a dropped record whose key could not be read.</param>
/// <param name="Deleted">Whether the record deletes the annotation.</param>
/// <param name="Json">The whole record as the engine's JSON. Pass it on unchanged.</param>
public sealed record SyncRecord(SyncKey? Key, bool Deleted, string Json);

/// <summary>The records one local write made, and the bytes they name.</summary>
/// <param name="Base">The file the records belong to.</param>
/// <param name="OpId">The write that made the change.</param>
/// <param name="Records">One record per annotation the write changed.</param>
/// <param name="Resources">The bytes the records name, by id (<c>sha256-…</c>).</param>
public sealed record SyncChange(SyncBase Base, string OpId, IReadOnlyList<SyncRecord> Records, IReadOnlyDictionary<string, ReadOnlyMemory<byte>> Resources);

/// <summary>Everything that differs from the file as opened, or records an app loaded from its rows.</summary>
/// <param name="Base">The file the records belong to.</param>
/// <param name="Records">One record per annotation.</param>
/// <param name="Resources">The bytes the records name, by id.</param>
public sealed record SyncSnapshot(SyncBase Base, IReadOnlyList<SyncRecord> Records, IReadOnlyDictionary<string, ReadOnlyMemory<byte>> Resources);

/// <summary>Why <see cref="DocumentSync.Client.ApplyAsync"/> left a record out.</summary>
public enum SyncDropReason
{
    /// <summary>Its revision is not a positive whole number, or names no session.</summary>
    InvalidRevision,
    /// <summary>A base key the file doesn't hold, or data on another page than its key's.</summary>
    InvalidKey,
    /// <summary>It links to itself, or to an annotation on another page.</summary>
    InvalidLink,
    /// <summary>An owner on a record that is no delete, or one that isn't an owner.</summary>
    InvalidOwner,
    /// <summary>A widget, or a kind the engine doesn't model.</summary>
    UnsupportedKind,
    /// <summary>Applied as an author whose scope doesn't allow it.</summary>
    PermissionDenied,
    /// <summary>Applied as an author, and a signature forbids changing annotations.</summary>
    ProtectedDocument,
    /// <summary>It would wait, and the records waiting already reach the limits.</summary>
    WaitingFull,
}

/// <summary>A record <see cref="DocumentSync.Client.ApplyAsync"/> left out, and why.</summary>
/// <param name="Record">The record as it was given.</param>
/// <param name="Reason">Why it was left out.</param>
public sealed record SyncDrop(SyncRecord Record, SyncDropReason Reason)
{
    /// <summary>
    /// The user id of the author the record was applied as
    /// (<see cref="SyncApplyOptions.Author"/>), or <see langword="null"/> when it
    /// was applied without one. A record that waited is reported by a later
    /// call, so this can be another author than that call's.
    /// </summary>
    public string? AuthorId { get; init; }
}

/// <summary>What one apply did with its records.</summary>
/// <param name="Applied">The records it wrote.</param>
/// <param name="Waiting">The records that wait for an annotation they need.</param>
/// <param name="KeptAside">The records kept aside for an annotation with a local write not yet answered.</param>
/// <param name="Superseded">The records an equal or later record already replaced.</param>
/// <param name="Dropped">The records it left out, with why.</param>
public sealed record SyncApplyResult(
    IReadOnlyList<SyncRecord> Applied,
    IReadOnlyList<SyncRecord> Waiting,
    IReadOnlyList<SyncRecord> KeptAside,
    IReadOnlyList<SyncRecord> Superseded,
    IReadOnlyList<SyncDrop> Dropped);

/// <summary>Who a change is applied as.</summary>
/// <param name="UserId">The author's user id: text that isn't blank.</param>
public sealed record SyncIdentity(string UserId)
{
    /// <summary>The name annotations show for the author.</summary>
    public string? DisplayName { get; init; }

    /// <summary>The group the author writes in.</summary>
    public string? GroupId { get; init; }

    /// <summary>Every group the author belongs to.</summary>
    public IReadOnlyList<string> Groups { get; init; } = [];
}

/// <summary>
/// The person whose rights a change is checked against. Take them from the
/// app's authenticated session for the sender, never from the incoming records.
/// </summary>
/// <param name="Identity">Who they are.</param>
/// <param name="Scope">What they may do, in the grammar <see cref="PdfViewerOptions"/> scopes use.</param>
public sealed record SyncAuthor(SyncIdentity Identity, IReadOnlyList<string> Scope)
{
    /// <summary>
    /// The prefix the names of the annotations they make start with: the
    /// <see cref="OpenDocumentOptions.AnnotationNamePrefix"/> they opened the
    /// document with. With another value, an annotation they create waits for an
    /// owner that may never arrive.
    /// </summary>
    public string? NamePrefix { get; init; }
}

/// <summary>Where a change came from, for the events its writes publish.</summary>
public sealed record SyncApplyOrigin
{
    /// <summary>The session that wrote it; <see langword="null"/> for each record's own.</summary>
    public string? SessionId { get; init; }

    /// <summary>When it was written, as ISO 8601 text; <see langword="null"/> for now.</summary>
    public string? At { get; init; }

    /// <summary>The server's sequence number for it.</summary>
    public long? ServerSequence { get; init; }
}

/// <summary>
/// How a change is applied: checked as one person's with <see cref="Author"/>
/// set, or trusted with it left out.
/// </summary>
public sealed record SyncApplyOptions
{
    /// <summary>
    /// Check each record as this person's write. Take the person from the app's
    /// authenticated session, never from the incoming records. Left out, the records are
    /// trusted: they are written as they are, with the attribution they carry,
    /// as a restore does. Only leaving it out does that. Setting it to
    /// <see langword="null"/> throws, so a lookup that found nobody can't grant
    /// that trust.
    /// </summary>
    /// <exception cref="ArgumentNullException">It was set to <see langword="null"/>.</exception>
    [DisallowNull]
    public SyncAuthor? Author
    {
        get;
        init
        {
            ArgumentNullException.ThrowIfNull(value, nameof(Author));
            field = value;
        }
    }

    /// <summary>Where the change came from, for the events it publishes.</summary>
    public SyncApplyOrigin? Origin { get; init; }
}

/// <summary>Whether a document keeps annotation sync, and who orders its records.</summary>
public enum OpenSync
{
    /// <summary>No sync, even when the viewer has one: every sync call throws <see cref="PdfErrorCode.SyncDisabled"/>.</summary>
    Off,
    /// <summary>Each device orders its own edits: for save and restore, peers and relays.</summary>
    Client,
    /// <summary>A server orders every edit: local changes wait as submissions for its answers.</summary>
    Server,
}

/// <summary>Who orders a document's sync records.</summary>
public enum SyncOrder
{
    /// <summary>Each device orders its own edits: changes go to <see cref="DocumentSync.Client.ObserveChangesAsync"/>.</summary>
    Client,
    /// <summary>A server orders every edit: changes wait as submissions for its answers.</summary>
    Server,
}

/// <summary>
/// A local change waiting for the server's answer, under the id it is sent
/// with. A retry sends the same id and the same change, even after later edits.
/// </summary>
/// <param name="SubmissionId">The id the server's answer names.</param>
/// <param name="Change">What the local edit changed.</param>
public sealed record SyncSubmission(string SubmissionId, SyncChange Change);

/// <summary>
/// A server's answer to one submission, on this exact file and saved layer.
/// The server decides every key of the submission exactly once: a record in
/// <paramref name="Records"/>, or the key in <paramref name="None"/>.
/// </summary>
/// <param name="Base">The file the rows belong to.</param>
/// <param name="SubmissionId">The submission this answers.</param>
/// <param name="Records">The server's confirmed record of each key it has a row for.</param>
/// <param name="None">The submitted keys the server has no row for.</param>
/// <param name="Resources">The bytes the records name, by id. Bytes the submission itself carried may be left out.</param>
public sealed record SyncAnswer(
    SyncBase Base,
    string SubmissionId,
    IReadOnlyList<SyncRecord> Records,
    IReadOnlyList<SyncKey> None,
    IReadOnlyDictionary<string, ReadOnlyMemory<byte>> Resources);

/// <summary>What <see cref="DocumentSync.Server.AnswerAsync"/> did with an answer.</summary>
public enum SyncAnswerOutcome
{
    /// <summary>The answer settled its submission.</summary>
    Settled,
    /// <summary>No submission waited under its id: one already answered, or one of an earlier open.</summary>
    Ignored,
}

/// <summary>Where a storage-backed document stands.</summary>
public enum SyncRecoveryState
{
    /// <summary>The open, or the unlock, has not claimed the storage slot yet.</summary>
    Opening,
    /// <summary>Every edit is stored before it resolves.</summary>
    Active,
    /// <summary>A failed store is being tried again.</summary>
    Retrying,
    /// <summary>A failed store waits for <see cref="SyncRecovery.RetryAsync"/>.</summary>
    Failed,
    /// <summary>The failed edit was refused, or the file changed: open the document again.</summary>
    Reopen,
    /// <summary>The document closed.</summary>
    Closed,
}

/// <summary>How a storage-backed document's storage is doing.</summary>
/// <param name="State">Where it stands.</param>
/// <param name="CanRetry">Whether the exact failed update can be stored again with <see cref="SyncRecovery.RetryAsync"/>, even after the edit itself was refused.</param>
/// <param name="CanDownloadCopy">Whether <see cref="SyncRecovery.DownloadCopyAsync"/> can export a separate copy of the file after a storage failure.</param>
public sealed record SyncRecoveryStatus(SyncRecoveryState State, bool CanRetry, bool CanDownloadCopy);

/// <summary>What a failure observer is told.</summary>
public enum SyncFailureOutcome
{
    /// <summary>The last attempt definitely stored nothing.</summary>
    Aborted,
    /// <summary>Storage gave no answer, failed or timed out: the update may or may not be stored.</summary>
    Unknown,
}

/// <summary>
/// A hint that a server-ordered document has submissions to send: read them
/// with <see cref="DocumentSync.Server.PendingAsync"/>.
/// </summary>
public sealed record SyncPendingSignal
{
    internal static readonly SyncPendingSignal Instance = new();

    SyncPendingSignal() { }
}

/// <summary>
/// A document's annotation sync. Get the one that matches how it was opened
/// with <see cref="PdfViewer.GetSyncAsync(DocumentInfo, CancellationToken)"/>, or name the order
/// with <see cref="PdfViewer.GetClientSync(DocumentInfo)"/> or
/// <see cref="PdfViewer.GetServerSync(DocumentInfo)"/>. The calls that send
/// changes or settle submissions throw <see cref="PdfErrorCode.WrongSyncOrder"/>
/// for a document of the other order. The calls declared here work in both.
/// </summary>
/// <remarks>
/// <para>
/// Open the document with <see cref="OpenDocumentOptions.Sync"/>, or set
/// <see cref="PdfViewerOptions.Sync"/>; otherwise every call throws
/// <see cref="PdfErrorCode.SyncDisabled"/>. A change of another file throws
/// <see cref="PdfErrorCode.OtherVersion"/>.
/// </para>
/// <para>
/// Adding, deleting, restoring, reordering or rotating pages, flattening, and
/// applying redactions pause the exchange, and undo doesn't lift the pause.
/// From then on the applies and <see cref="SnapshotAsync"/> throw
/// <see cref="PdfErrorCode.NeedsNewBase"/>, and
/// <see cref="Client.ObserveChangesAsync"/> gives nothing more. In server
/// order a page edit while a submission waits throws
/// <see cref="PdfErrorCode.PendingSubmissions"/> instead. Local editing,
/// <see cref="KeyOfAsync"/> and <see cref="RefOfAsync"/> go on working. Save
/// the document and open it again to share the edited file. Filling in a form
/// doesn't pause anything.
/// </para>
/// <para>
/// A completed signature moves the document to the signed file, and sync starts
/// over there: records of the file before it are refused with
/// <see cref="PdfErrorCode.OtherVersion"/>.
/// </para>
/// </remarks>
public abstract class DocumentSync
{
    private protected DocumentSync(PdfViewer viewer, string documentId)
    {
        Viewer = viewer;
        DocumentId = documentId;
    }

    private protected PdfViewer Viewer { get; }

    private protected string DocumentId { get; }

    /// <summary>Who orders the document's records; <see langword="null"/> for a document without sync.</summary>
    public abstract SyncOrder? Order { get; }

    /// <summary>
    /// Every annotation that differs from the file as opened, as records; in
    /// server order, the rows the server confirmed. Throws
    /// <see cref="PdfErrorCode.NeedsNewBase"/> while the exchange is paused.
    /// </summary>
    public async Task<SyncSnapshot> SnapshotAsync(CancellationToken cancellationToken = default) =>
        Ffi.ToPublic(await Viewer.RunCancellable(token => Viewer.Host.SyncSnapshot(DocumentId, token), cancellationToken).ConfigureAwait(false));

    /// <summary>The key of the annotation <paramref name="annotation"/> names; <see langword="null"/> for none or a widget.</summary>
    public async Task<SyncKey?> KeyOfAsync(AnnotationRef annotation, CancellationToken cancellationToken = default)
    {
        ArgumentNullException.ThrowIfNull(annotation);
        var ffi = Ffi.ToFfi(annotation);
        var key = await Viewer.Run(() => Viewer.Host.SyncKeyOf(DocumentId, ffi), cancellationToken).ConfigureAwait(false);
        return key is null ? null : Ffi.ToPublic(key);
    }

    /// <summary>The annotation this copy shows under <paramref name="key"/>; <see langword="null"/> when it shows none.</summary>
    public async Task<AnnotationRef?> RefOfAsync(SyncKey key, CancellationToken cancellationToken = default)
    {
        ArgumentNullException.ThrowIfNull(key);
        var ffi = Ffi.ToFfi(key);
        var annotation = await Viewer.Run(() => Viewer.Host.SyncRefOf(DocumentId, ffi), cancellationToken).ConfigureAwait(false);
        return annotation is null ? null : Ffi.ToPublic(annotation);
    }

    /// <summary>The text form of <paramref name="change"/>, for sending it: what <see cref="ParseChange"/> reads.</summary>
    public static string StringifyChange(SyncChange change)
    {
        ArgumentNullException.ThrowIfNull(change);
        return Codec(() => GH.EpdfViewerHostMethods.StringifySyncChange(Ffi.ToFfi(change)));
    }

    /// <summary>The change <paramref name="text"/> holds, checked whole: <see cref="PdfErrorCode.InvalidInput"/> for anything else.</summary>
    public static SyncChange ParseChange(string text)
    {
        ArgumentNullException.ThrowIfNull(text);
        return Codec(() => Ffi.ToPublic(GH.EpdfViewerHostMethods.ParseSyncChange(text)));
    }

    /// <summary>
    /// The text form of <paramref name="snapshot"/>, every record and the bytes
    /// they name: what <see cref="ParseSnapshot"/> reads. A snapshot past the size
    /// limits throws <see cref="PdfErrorCode.InvalidInput"/>: split it first with
    /// <see cref="SplitSnapshot"/>.
    /// </summary>
    public static string StringifySnapshot(SyncSnapshot snapshot)
    {
        ArgumentNullException.ThrowIfNull(snapshot);
        return Codec(() => GH.EpdfViewerHostMethods.StringifySyncSnapshot(Ffi.ToFfi(snapshot)));
    }

    /// <summary>The snapshot <paramref name="text"/> holds, checked whole: <see cref="PdfErrorCode.InvalidInput"/> for anything else.</summary>
    public static SyncSnapshot ParseSnapshot(string text)
    {
        ArgumentNullException.ThrowIfNull(text);
        return Codec(() => Ffi.ToPublic(GH.EpdfViewerHostMethods.ParseSyncSnapshot(text)));
    }

    /// <summary>
    /// <paramref name="snapshot"/> as ordered parts that each fit the size
    /// limits, every part holding its records' bytes. An empty snapshot gives
    /// one empty part. Throws <see cref="PdfErrorCode.InvalidInput"/> when one
    /// record and its bytes cannot fit.
    /// </summary>
    public static IReadOnlyList<SyncSnapshot> SplitSnapshot(SyncSnapshot snapshot)
    {
        ArgumentNullException.ThrowIfNull(snapshot);
        return Codec(() => GH.EpdfViewerHostMethods.SplitSyncSnapshot(Ffi.ToFfi(snapshot)).Select(Ffi.ToPublic).ToList());
    }

    /// <summary>The text form of <paramref name="answer"/>: what <see cref="ParseAnswer"/> reads.</summary>
    public static string StringifyAnswer(SyncAnswer answer)
    {
        ArgumentNullException.ThrowIfNull(answer);
        return Codec(() => GH.EpdfViewerHostMethods.StringifySyncAnswer(Ffi.ToFfi(answer)));
    }

    /// <summary>
    /// The answer <paramref name="text"/> holds: <see cref="PdfErrorCode.InvalidInput"/>
    /// for anything else, or bytes that don't match their ids. Bytes it leaves
    /// out are checked against the submission when it settles.
    /// </summary>
    public static SyncAnswer ParseAnswer(string text)
    {
        ArgumentNullException.ThrowIfNull(text);
        return Codec(() => Ffi.ToPublic(GH.EpdfViewerHostMethods.ParseSyncAnswer(text)));
    }

    static T Codec<T>(Func<T> call)
    {
        try
        {
            return call();
        }
        catch (Exception error) when (error is not PdfException)
        {
            throw PdfException.From(error);
        }
    }

    private protected async Task<SyncApplyResult> Apply(GH.SyncChange change, SyncApplyOptions options, CancellationToken cancellationToken)
    {
        var ffiOptions = Ffi.ToFfi(options);
        return Ffi.ToPublic(await Viewer.RunCancellable(token => Viewer.Host.SyncApply(DocumentId, change, ffiOptions, token), cancellationToken).ConfigureAwait(false));
    }

    private protected async Task<SyncApplyResult> Apply(GH.SyncSnapshot snapshot, SyncApplyOptions options, CancellationToken cancellationToken)
    {
        var ffiOptions = Ffi.ToFfi(options);
        return Ffi.ToPublic(await Viewer.RunCancellable(token => Viewer.Host.SyncApplySnapshot(DocumentId, snapshot, ffiOptions, token), cancellationToken).ConfigureAwait(false));
    }

    /// <summary>A document opened without sync: every call throws <see cref="PdfErrorCode.SyncDisabled"/>.</summary>
    public sealed class Disabled : DocumentSync
    {
        internal Disabled(PdfViewer viewer, string documentId) : base(viewer, documentId) { }

        /// <inheritdoc/>
        public override SyncOrder? Order => null;
    }

    /// <summary>
    /// Client order: the records each local write makes, to send to other
    /// copies of the same file, and the records they send back. <see cref="ObserveChangesAsync"/>
    /// and <see cref="OnChangeAsync"/> throw
    /// <see cref="PdfErrorCode.WrongSyncOrder"/> on a server-ordered document.
    /// </summary>
    public sealed class Client : DocumentSync
    {
        internal Client(PdfViewer viewer, string documentId) : base(viewer, documentId) { }

        /// <inheritdoc/>
        public override SyncOrder? Order => SyncOrder.Client;

        /// <summary>
        /// Subscribes to the changes each local write of the document makes from
        /// now on, and returns them as a stream. A write asked for before is not
        /// sent: <see cref="SnapshotAsync"/> covers it. The stream ends when the
        /// document closes, when <paramref name="cancellationToken"/> fires, when
        /// the enumerator is disposed, or when the viewer is disposed.
        /// Enumerate it once. A close does not wait for what you send from it:
        /// use <see cref="OnChangeAsync"/> to have it wait.
        /// </summary>
        /// <remarks>
        /// A paused exchange (see <see cref="DocumentSync"/>) neither ends the stream
        /// nor throws here, not even for a new call: later edits never arrive. To
        /// notice, watch for <see cref="DocumentEvent.PagesChanged"/> on
        /// <see cref="PdfViewer.ObserveDocumentEvents"/> and
        /// <see cref="RedactionEvent.Applied"/> on
        /// <see cref="RedactionCapability.ObserveEvents"/>, then call
        /// <see cref="SnapshotAsync"/>: it throws
        /// <see cref="PdfErrorCode.NeedsNewBase"/> while the exchange is paused.
        /// A page move or rotation that changes nothing pauses the exchange too and
        /// raises no event, so check after each page edit your app makes.
        /// </remarks>
        public Task<IAsyncEnumerable<SyncChange>> ObserveChangesAsync(CancellationToken cancellationToken = default)
        {
            var relay = new ChangeRelay();
            return Viewer.StreamAsync(
                relay,
                async () => (GF.ISubscription)await Viewer.Run(() => Viewer.Host.SubscribeSync(DocumentId, relay), cancellationToken).ConfigureAwait(false),
                cancellationToken);
        }

        /// <summary>
        /// Calls <paramref name="send"/> with each change a local write makes from
        /// now on, on the thread pool, until the returned subscription is disposed
        /// or the document closes. On a document the viewer's
        /// <see cref="ISyncConnector"/> connected, its close waits for every
        /// <paramref name="send"/> task that hasn't finished, up to the close
        /// deadline (10 seconds for the whole close), before the connection's token
        /// fires. A task that fails is reported to the viewer's logger.
        /// </summary>
        public async Task<IDisposable> OnChangeAsync(Func<SyncChange, Task> send, CancellationToken cancellationToken = default)
        {
            ArgumentNullException.ThrowIfNull(send);
            var listener = new SendListener(send, Viewer.Mark, Viewer.Logger);
            var subscription = await Viewer.Run(() => Viewer.Host.SubscribeSyncSends(DocumentId, listener), cancellationToken).ConfigureAwait(false);
            return new SyncSubscription(subscription);
        }

        /// <summary>
        /// Applies a change another copy of the file sent, in one write. Without
        /// <see cref="SyncApplyOptions.Author"/> the change is trusted: its records
        /// are applied as they are and nobody's rights are checked. With one, each
        /// record is checked against the author's scope and the ones it doesn't
        /// allow are listed in <see cref="SyncApplyResult.Dropped"/>.
        /// The writes are published as another session's and keep no undo.
        /// </summary>
        public Task<SyncApplyResult> ApplyAsync(SyncChange change, SyncApplyOptions? options = null, CancellationToken cancellationToken = default)
        {
            ArgumentNullException.ThrowIfNull(change);
            return Apply(Ffi.ToFfi(change), options ?? new SyncApplyOptions(), cancellationToken);
        }

        /// <summary><see cref="ApplyAsync"/> for a snapshot, or records an app loaded from its rows.</summary>
        public Task<SyncApplyResult> ApplySnapshotAsync(SyncSnapshot snapshot, SyncApplyOptions? options = null, CancellationToken cancellationToken = default)
        {
            ArgumentNullException.ThrowIfNull(snapshot);
            return Apply(Ffi.ToFfi(snapshot), options ?? new SyncApplyOptions(), cancellationToken);
        }
    }

    /// <summary>
    /// Server order: each local change waits as a <see cref="SyncSubmission"/>
    /// until the server's <see cref="SyncAnswer"/> settles it. Send what
    /// <see cref="PendingAsync"/> lists, and pass each answer to
    /// <see cref="AnswerAsync"/>. Those two and <see cref="ObservePendingAsync"/>
    /// throw <see cref="PdfErrorCode.WrongSyncOrder"/> on a client-ordered document.
    /// </summary>
    /// <remarks>
    /// A close does not wait for what you send: keep the transport open until
    /// the connection a <see cref="ISyncConnector"/> made ends. Submissions not
    /// yet answered stay pending; a storage-backed document keeps them for the
    /// next open.
    /// </remarks>
    public sealed class Server : DocumentSync
    {
        internal Server(PdfViewer viewer, string documentId) : base(viewer, documentId) { }

        /// <inheritdoc/>
        public override SyncOrder? Order => SyncOrder.Server;

        /// <summary>
        /// Applies the server's rows, in one write. The server's rows are the
        /// record, so there is no author: they are applied as they are.
        /// </summary>
        public Task<SyncApplyResult> ApplyAsync(SyncChange change, SyncApplyOrigin? origin = null, CancellationToken cancellationToken = default)
        {
            ArgumentNullException.ThrowIfNull(change);
            return Apply(Ffi.ToFfi(change), new SyncApplyOptions { Origin = origin }, cancellationToken);
        }

        /// <summary><see cref="ApplyAsync"/> for a snapshot of the server's rows.</summary>
        public Task<SyncApplyResult> ApplySnapshotAsync(SyncSnapshot snapshot, SyncApplyOrigin? origin = null, CancellationToken cancellationToken = default)
        {
            ArgumentNullException.ThrowIfNull(snapshot);
            return Apply(Ffi.ToFfi(snapshot), new SyncApplyOptions { Origin = origin }, cancellationToken);
        }

        /// <summary>
        /// A copy of every submission the server has not answered, in the order
        /// they were made, edits from before any observer included.
        /// </summary>
        public async Task<IReadOnlyList<SyncSubmission>> PendingAsync(CancellationToken cancellationToken = default) =>
            (await Viewer.RunCancellable(token => Viewer.Host.SyncPending(DocumentId, token), cancellationToken).ConfigureAwait(false))
                .Select(Ffi.ToPublic).ToList();

        /// <summary>
        /// The server's answer to one submission, taken in one write:
        /// <see cref="SyncAnswerOutcome.Settled"/> when it settled a waiting
        /// submission, <see cref="SyncAnswerOutcome.Ignored"/> when none waited
        /// under its id. An answer not of its shape throws
        /// <see cref="PdfErrorCode.InvalidInput"/>.
        /// </summary>
        public async Task<SyncAnswerOutcome> AnswerAsync(SyncAnswer answer, CancellationToken cancellationToken = default)
        {
            ArgumentNullException.ThrowIfNull(answer);
            var ffi = Ffi.ToFfi(answer);
            var outcome = await Viewer.RunCancellable(token => Viewer.Host.SyncAnswer(DocumentId, ffi, token), cancellationToken).ConfigureAwait(false);
            return outcome == GH.SyncAnswerOutcome.Settled ? SyncAnswerOutcome.Settled : SyncAnswerOutcome.Ignored;
        }

        /// <summary>
        /// A hint each time a local edit commits a submission, and one soon after
        /// subscribing when one already waits: read them with
        /// <see cref="PendingAsync"/>. Ends as
        /// <see cref="Client.ObserveChangesAsync"/>'s stream does. Enumerate it once.
        /// </summary>
        public Task<IAsyncEnumerable<SyncPendingSignal>> ObservePendingAsync(CancellationToken cancellationToken = default)
        {
            var relay = new PendingRelay();
            return Viewer.StreamAsync(
                relay,
                async () => (GF.ISubscription)await Viewer.Run(() => Viewer.Host.SubscribeSyncPending(DocumentId, relay), cancellationToken).ConfigureAwait(false),
                cancellationToken);
        }

        /// <summary>
        /// How the storage of a document opened with
        /// <see cref="OpenDocumentOptions.SyncStorage"/> is doing; <see langword="null"/>
        /// for a document that keeps nothing in storage.
        /// </summary>
        public async Task<SyncRecovery?> GetRecoveryAsync(CancellationToken cancellationToken = default) =>
            await Viewer.Run(() => Viewer.Host.SyncRecovery(DocumentId), cancellationToken).ConfigureAwait(false) is null
                ? null
                : new SyncRecovery(Viewer, DocumentId);
    }

    sealed class ChangeRelay() : EventRelay<GH.SyncChange, SyncChange>(Ffi.ToPublic), GH.SyncChangeListener
    {
        public void OnChange(GH.SyncChange change) => Deliver(change);

        public void OnEnd() => Finish();
    }

    sealed class PendingRelay() : EventRelay<bool, SyncPendingSignal>(_ => SyncPendingSignal.Instance), GH.SyncPendingListener
    {
        public void OnPending() => Deliver(true);

        public void OnEnd() => Finish();
    }

    /// <summary>
    /// Sends each change on the thread pool and answers its completion once the
    /// send's task ends. The kernel calls it on its own thread.
    /// </summary>
    sealed class SendListener(Func<SyncChange, Task> send, KernelMark mark, ILogger logger) : GH.SyncSendListener
    {
        public void OnChange(GH.SyncChange change, GH.SyncSendCompletion sent) => KernelCallback.RunOrFail(mark, () =>
        {
            var mapped = Ffi.ToPublic(change);
            _ = Task.Run(async () =>
            {
                GF.HostFailure? failure = null;
                try
                {
                    await (send(mapped) ?? throw new InvalidOperationException("The send returned no task.")).ConfigureAwait(false);
                }
                catch (Exception error)
                {
                    logger.LogDebug(error, "A sync send failed.");
                    failure = FetcherAdapter.Failure(error, cancelled: false);
                }
                try
                {
                    if (failure is null) sent.Finish();
                    else sent.FailWith(failure);
                }
                catch (Exception)
                {
                    // The viewer shut down first; nobody waits for this answer.
                }
                finally
                {
                    sent.Dispose();
                }
            });
        });

        public void OnEnd() { }
    }
}

/// <summary>A subscription the viewer holds until it is disposed or its document closes.</summary>
internal sealed class SyncSubscription(GF.ISubscription subscription) : IDisposable
{
    int disposed;

    public void Dispose()
    {
        if (Interlocked.Exchange(ref disposed, 1) != 0) return;
        try
        {
            subscription.Cancel();
        }
        catch (Exception error) when (error is ObjectDisposedException or GF.ViewerException)
        {
            // The viewer shut down first.
        }
        (subscription as IDisposable)?.Dispose();
    }
}

/// <summary>
/// How a storage-backed document's storage is doing, and what to do after it
/// failed. Get it from <see cref="DocumentSync.Server.GetRecoveryAsync"/>.
/// </summary>
public sealed class SyncRecovery
{
    readonly PdfViewer viewer;
    readonly string documentId;

    internal SyncRecovery(PdfViewer viewer, string documentId)
    {
        this.viewer = viewer;
        this.documentId = documentId;
    }

    /// <summary>
    /// Where the storage stands, and what can be done, in one read. Throws
    /// <see cref="PdfErrorCode.Unsupported"/> once the document keeps nothing
    /// in storage.
    /// </summary>
    public async Task<SyncRecoveryStatus> GetStatusAsync(CancellationToken cancellationToken = default)
    {
        var status = await viewer.Run(() => viewer.Host.SyncRecovery(documentId), cancellationToken).ConfigureAwait(false)
            ?? throw new PdfException(PdfErrorCode.Unsupported, "the document keeps nothing in storage");
        return Ffi.ToPublic(status);
    }

    /// <summary>
    /// Stores the failed update again without repeating the edit. In
    /// <see cref="SyncRecoveryState.Failed"/> a success resumes the waiting edit
    /// and the document; in <see cref="SyncRecoveryState.Reopen"/> it only saves
    /// the update. Throws <see cref="PdfErrorCode.NoStorageRetry"/> when
    /// <see cref="SyncRecoveryStatus.CanRetry"/> is <see langword="false"/>.
    /// Cancelling stops the wait, not the store.
    /// </summary>
    public Task RetryAsync(CancellationToken cancellationToken = default) =>
        viewer.RunCancellable(token => viewer.Host.SyncRecoveryRetry(documentId, token), cancellationToken);

    /// <summary>
    /// The local file as a separate copy, unsaved fields and possibly
    /// unconfirmed edits included, after a storage failure left the document to
    /// reopen. Throws <see cref="PdfErrorCode.NoRecoveryCopy"/> when
    /// <see cref="SyncRecoveryStatus.CanDownloadCopy"/> is <see langword="false"/>.
    /// </summary>
    public async Task<ReadOnlyMemory<byte>> DownloadCopyAsync(CancellationToken cancellationToken = default) =>
        await viewer.RunCancellable(token => viewer.Host.SyncRecoveryDownloadCopy(documentId, token), cancellationToken).ConfigureAwait(false);

    /// <summary>
    /// Each time an edit's storage fails after its automatic retry. While a
    /// stream is open the edit waits for <see cref="RetryAsync"/> (up to
    /// <see cref="ISyncStorage.RetryDecisionTimeout"/>) instead of being refused,
    /// so subscribe before editing. Ends when the document closes, when
    /// <paramref name="cancellationToken"/> fires, or when the enumerator is
    /// disposed. Enumerate it once.
    /// </summary>
    public Task<IAsyncEnumerable<SyncFailureOutcome>> ObserveFailuresAsync(CancellationToken cancellationToken = default)
    {
        var relay = new FailureRelay();
        return viewer.StreamAsync(
            relay,
            async () => (GF.ISubscription)await viewer.Run(() => viewer.Host.SubscribeSyncFailures(documentId, relay), cancellationToken).ConfigureAwait(false),
            cancellationToken);
    }

    sealed class FailureRelay() : EventRelay<GH.SyncFailureOutcome, SyncFailureOutcome>(Ffi.ToPublic), GH.SyncFailureListener
    {
        public void OnFailure(GH.SyncFailureOutcome outcome) => Deliver(outcome);

        public void OnEnd() => Finish();
    }
}

public sealed partial class PdfViewer
{
    /// <summary>
    /// The sync of <paramref name="document"/>, of the kind it was opened with:
    /// <see cref="DocumentSync.Client"/>, <see cref="DocumentSync.Server"/>, or
    /// <see cref="DocumentSync.Disabled"/> without sync.
    /// </summary>
    public async Task<DocumentSync> GetSyncAsync(DocumentInfo document, CancellationToken cancellationToken = default)
    {
        ArgumentNullException.ThrowIfNull(document);
        var order = await CallAsync(h => h.SyncOrder(document.Id), cancellationToken).ConfigureAwait(false);
        return order switch
        {
            GH.SyncOrder.Client => new DocumentSync.Client(this, document.Id),
            GH.SyncOrder.Server => new DocumentSync.Server(this, document.Id),
            _ => new DocumentSync.Disabled(this, document.Id),
        };
    }

    /// <summary>
    /// The client-order sync of <paramref name="document"/>, without asking the
    /// viewer. <see cref="DocumentSync.Client.ObserveChangesAsync"/> and
    /// <see cref="DocumentSync.Client.OnChangeAsync"/> throw
    /// <see cref="PdfErrorCode.WrongSyncOrder"/> for a server-ordered document, and
    /// every call throws <see cref="PdfErrorCode.SyncDisabled"/> for one without sync.
    /// </summary>
    public DocumentSync.Client GetClientSync(DocumentInfo document)
    {
        ArgumentNullException.ThrowIfNull(document);
        return GetClientSync(document.Id);
    }

    /// <summary><see cref="GetClientSync(DocumentInfo)"/> by the document's id, as an <see cref="ISyncConnector"/> gets it.</summary>
    public DocumentSync.Client GetClientSync(string documentId)
    {
        ArgumentNullException.ThrowIfNull(documentId);
        return new(this, documentId);
    }

    /// <summary>
    /// The server-order sync of <paramref name="document"/>, without asking the
    /// viewer. <see cref="DocumentSync.Server.PendingAsync"/>,
    /// <see cref="DocumentSync.Server.AnswerAsync"/> and
    /// <see cref="DocumentSync.Server.ObservePendingAsync"/> throw
    /// <see cref="PdfErrorCode.WrongSyncOrder"/> for a client-ordered document, and
    /// every call but <see cref="DocumentSync.Server.GetRecoveryAsync"/>, which returns
    /// <see langword="null"/>, throws <see cref="PdfErrorCode.SyncDisabled"/> for one without sync.
    /// </summary>
    public DocumentSync.Server GetServerSync(DocumentInfo document)
    {
        ArgumentNullException.ThrowIfNull(document);
        return GetServerSync(document.Id);
    }

    /// <summary><see cref="GetServerSync(DocumentInfo)"/> by the document's id, as an <see cref="ISyncConnector"/> gets it.</summary>
    public DocumentSync.Server GetServerSync(string documentId)
    {
        ArgumentNullException.ThrowIfNull(documentId);
        return new(this, documentId);
    }
}

internal static partial class Ffi
{
    internal static SyncBase ToPublic(GH.SyncBase b) => new(b.Sha256, WireInteger.ToLong(b.SizeBytes, "sync base size"), b.LayerSha256);

    internal static GH.SyncBase ToFfi(SyncBase b) => new(b.Sha256, WireInteger.ToUInt64(b.SizeBytes, "sync base size"), b.LayerSha256);

    internal static SyncKey ToPublic(GH.SyncKey key) => key switch
    {
        GH.SyncKey.Named n => new SyncKey.Named(ToPublic(n.Page), n.Name),
        GH.SyncKey.Base b => new SyncKey.Base(ToPublic(b.AnnotationRef)),
        _ => throw new PdfException("TypeError", PdfErrorCode.InvalidState, "an unknown sync key"),
    };

    internal static GH.SyncKey ToFfi(SyncKey key) => key switch
    {
        SyncKey.Named n => new GH.SyncKey.Named(ToFfi(n.Page), n.Name),
        SyncKey.Base b => new GH.SyncKey.Base(ToFfi(b.AnnotationRef)),
        _ => throw new PdfException("TypeError", PdfErrorCode.InvalidInput, "an unknown sync key"),
    };

    internal static SyncRecord ToPublic(GH.SyncRecord r) => new(r.Key is null ? null : ToPublic(r.Key), r.Deleted, r.Json);

    internal static GH.SyncRecord ToFfi(SyncRecord r) => new(r.Key is null ? null : ToFfi(r.Key), r.Deleted, r.Json);

    static IReadOnlyList<SyncRecord> ToPublic(IEnumerable<GH.SyncRecord> records) => [.. records.Select(ToPublic)];

    static IReadOnlyDictionary<string, ReadOnlyMemory<byte>> ToPublic(IDictionary<string, byte[]> resources) =>
        resources.ToDictionary(e => e.Key, e => (ReadOnlyMemory<byte>)e.Value);

    static Dictionary<string, byte[]> ToFfi(IReadOnlyDictionary<string, ReadOnlyMemory<byte>> resources) =>
        resources.ToDictionary(e => e.Key, e => e.Value.ToArray());

    internal static SyncChange ToPublic(GH.SyncChange c) => new(ToPublic(c.Base), c.OpId, ToPublic(c.Records), ToPublic(c.Resources));

    internal static GH.SyncChange ToFfi(SyncChange c) => new(ToFfi(c.Base), c.OpId, [.. c.Records.Select(ToFfi)], ToFfi(c.Resources));

    internal static SyncSnapshot ToPublic(GH.SyncSnapshot s) => new(ToPublic(s.Base), ToPublic(s.Records), ToPublic(s.Resources));

    internal static GH.SyncSnapshot ToFfi(SyncSnapshot s) => new(ToFfi(s.Base), [.. s.Records.Select(ToFfi)], ToFfi(s.Resources));

    internal static SyncDropReason ToPublic(GH.SyncDropReason reason) => reason switch
    {
        GH.SyncDropReason.InvalidRevision => SyncDropReason.InvalidRevision,
        GH.SyncDropReason.InvalidKey => SyncDropReason.InvalidKey,
        GH.SyncDropReason.InvalidLink => SyncDropReason.InvalidLink,
        GH.SyncDropReason.InvalidOwner => SyncDropReason.InvalidOwner,
        GH.SyncDropReason.UnsupportedKind => SyncDropReason.UnsupportedKind,
        GH.SyncDropReason.PermissionDenied => SyncDropReason.PermissionDenied,
        GH.SyncDropReason.ProtectedDocument => SyncDropReason.ProtectedDocument,
        _ => SyncDropReason.WaitingFull,
    };

    internal static SyncApplyResult ToPublic(GH.SyncApplyResult r) => new(
        ToPublic(r.Applied), ToPublic(r.Waiting), ToPublic(r.KeptAside), ToPublic(r.Superseded),
        [.. r.Dropped.Select(d => new SyncDrop(ToPublic(d.Record), ToPublic(d.Reason)) { AuthorId = d.AuthorId })]);

    internal static GH.SyncApplyOptions ToFfi(SyncApplyOptions o) => new(
        o.Author is { } a ? new GH.SyncAuthor(
            ToFfi(a.Identity),
            [.. a.Scope], a.NamePrefix) : null,
        o.Origin is { } g ? new GH.SyncApplyOrigin(g.SessionId, g.At, g.ServerSequence) : null);

    internal static SyncSubmission ToPublic(GH.SyncSubmission s) => new(s.SubmissionId, ToPublic(s.Change));

    internal static SyncAnswer ToPublic(GH.SyncAnswer a) =>
        new(ToPublic(a.Base), a.SubmissionId, ToPublic(a.Records), [.. a.None.Select(ToPublic)], ToPublic(a.Resources));

    internal static GH.SyncAnswer ToFfi(SyncAnswer a) => new(
        ToFfi(a.Base ?? throw new ArgumentException("An answer needs a base.")),
        a.SubmissionId ?? throw new ArgumentException("An answer needs a submission id."),
        [.. Arguments.NoNullElements(a.Records, "records").Select(ToFfi)],
        [.. Arguments.NoNullElements(a.None, "none").Select(ToFfi)],
        ToFfi(a.Resources ?? throw new ArgumentException("An answer needs its resources.")));

    internal static SyncRecoveryStatus ToPublic(GH.SyncRecoveryStatus s) => new(s.State switch
    {
        GH.SyncRecoveryState.Opening => SyncRecoveryState.Opening,
        GH.SyncRecoveryState.Active => SyncRecoveryState.Active,
        GH.SyncRecoveryState.Retrying => SyncRecoveryState.Retrying,
        GH.SyncRecoveryState.Failed => SyncRecoveryState.Failed,
        GH.SyncRecoveryState.Reopen => SyncRecoveryState.Reopen,
        GH.SyncRecoveryState.Closed => SyncRecoveryState.Closed,
        _ => throw new PdfException("TypeError", PdfErrorCode.InvalidState, "an unknown sync recovery state"),
    }, s.CanRetry, s.CanDownloadCopy);

    internal static SyncFailureOutcome ToPublic(GH.SyncFailureOutcome outcome) =>
        outcome == GH.SyncFailureOutcome.Aborted ? SyncFailureOutcome.Aborted : SyncFailureOutcome.Unknown;

    internal static GH.OpenSync ToFfi(OpenSync sync) => sync switch
    {
        OpenSync.Off => GH.OpenSync.Off,
        OpenSync.Client => GH.OpenSync.Client,
        OpenSync.Server => GH.OpenSync.Server,
        _ => throw new ArgumentOutOfRangeException(nameof(sync), sync, "not an OpenSync value"),
    };

    internal static GH.SyncOrder ToFfi(SyncOrder order) => order switch
    {
        SyncOrder.Client => GH.SyncOrder.Client,
        SyncOrder.Server => GH.SyncOrder.Server,
        _ => throw new ArgumentOutOfRangeException(nameof(order), order, "not a SyncOrder value"),
    };

    internal static GH.SyncIdentity ToFfi(SyncIdentity i) =>
        new(i.UserId ?? throw new ArgumentException("An identity needs a user id."), i.DisplayName, i.GroupId, [.. Arguments.NoNullElements(i.Groups ?? [], "groups")]);
}
