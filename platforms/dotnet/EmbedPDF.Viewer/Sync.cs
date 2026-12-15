using System.Diagnostics.CodeAnalysis;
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

/// <summary>Why <see cref="DocumentSync.ApplyAsync"/> left a record out.</summary>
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

/// <summary>A record <see cref="DocumentSync.ApplyAsync"/> left out, and why.</summary>
/// <param name="Record">The record as it was given.</param>
/// <param name="Reason">Why it was left out.</param>
public sealed record SyncDrop(SyncRecord Record, SyncDropReason Reason);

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
    public double? ServerSequence { get; init; }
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

/// <summary>
/// A document's annotation sync: the records each local write makes, to send
/// to other copies of the same file, and the records they send back. Get one
/// with <see cref="PdfViewer.GetSync"/>.
/// </summary>
/// <remarks>
/// <para>
/// Open the document with <see cref="OpenDocumentOptions.Sync"/>; otherwise
/// every call throws <see cref="PdfErrorCode.SyncDisabled"/>. A change of
/// another file throws <see cref="PdfErrorCode.OtherVersion"/>.
/// </para>
/// <para>
/// Adding, deleting, restoring, reordering or rotating pages, flattening, and
/// applying redactions pause the exchange, and undo doesn't lift the pause.
/// From then on <see cref="ApplyAsync"/>, <see cref="ApplySnapshotAsync"/> and
/// <see cref="SnapshotAsync"/> throw <see cref="PdfErrorCode.NeedsNewBase"/>,
/// and <see cref="ObserveChangesAsync"/> gives nothing more. Local editing,
/// <see cref="KeyOfAsync"/> and <see cref="RefOfAsync"/> go on working. Save the
/// document and open it again to share the edited file. Filling in a form
/// doesn't pause anything.
/// </para>
/// <para>
/// A completed signature moves the document to the signed file, and sync starts
/// over there: records of the file before it are refused with
/// <see cref="PdfErrorCode.OtherVersion"/>.
/// </para>
/// </remarks>
public sealed class DocumentSync
{
    readonly PdfViewer viewer;
    readonly string documentId;

    internal DocumentSync(PdfViewer viewer, string documentId)
    {
        this.viewer = viewer;
        this.documentId = documentId;
    }

    /// <summary>
    /// Subscribes to the changes each local write of the document makes from
    /// now on, and returns them as a stream. A write asked for before is not
    /// sent: <see cref="SnapshotAsync"/> covers it. Throws
    /// <see cref="PdfErrorCode.SyncDisabled"/> for a document opened without
    /// sync. The stream ends when the document closes, when
    /// <paramref name="cancellationToken"/> fires, when the enumerator is
    /// disposed, or when the viewer is disposed.
    /// Enumerate it once.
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
    /// </remarks>
    public Task<IAsyncEnumerable<SyncChange>> ObserveChangesAsync(CancellationToken cancellationToken = default)
    {
        var relay = new Relay();
        return viewer.StreamAsync(
            relay,
            async () => (GF.ISubscription)await viewer.Run(() => viewer.Host.SubscribeSync(documentId, relay), cancellationToken).ConfigureAwait(false),
            cancellationToken);
    }

    /// <summary>
    /// Applies a change another copy of the file sent, in one write. Without
    /// <see cref="SyncApplyOptions.Author"/> the change is trusted: its records
    /// are applied as they are and nobody's rights are checked. With one, each
    /// record is checked against the author's scope and the ones it doesn't
    /// allow are listed in <see cref="SyncApplyResult.Dropped"/>.
    /// The writes are published as another session's and keep no undo.
    /// </summary>
    public async Task<SyncApplyResult> ApplyAsync(SyncChange change, SyncApplyOptions? options = null, CancellationToken cancellationToken = default)
    {
        ArgumentNullException.ThrowIfNull(change);
        var ffi = Ffi.ToFfi(change);
        var ffiOptions = Ffi.ToFfi(options ?? new SyncApplyOptions());
        return Ffi.ToPublic(await viewer.RunCancellable(token => viewer.Host.SyncApply(documentId, ffi, ffiOptions, token), cancellationToken).ConfigureAwait(false));
    }

    /// <summary><see cref="ApplyAsync"/> for a snapshot, or records an app loaded from its rows.</summary>
    public async Task<SyncApplyResult> ApplySnapshotAsync(SyncSnapshot snapshot, SyncApplyOptions? options = null, CancellationToken cancellationToken = default)
    {
        ArgumentNullException.ThrowIfNull(snapshot);
        var ffi = Ffi.ToFfi(snapshot);
        var ffiOptions = Ffi.ToFfi(options ?? new SyncApplyOptions());
        return Ffi.ToPublic(await viewer.RunCancellable(token => viewer.Host.SyncApplySnapshot(documentId, ffi, ffiOptions, token), cancellationToken).ConfigureAwait(false));
    }

    /// <summary>
    /// Every annotation that differs from the file as opened, as records. Throws
    /// <see cref="PdfErrorCode.NeedsNewBase"/> while the exchange is paused, as
    /// <see cref="DocumentSync"/> describes.
    /// </summary>
    public async Task<SyncSnapshot> SnapshotAsync(CancellationToken cancellationToken = default) =>
        Ffi.ToPublic(await viewer.RunCancellable(token => viewer.Host.SyncSnapshot(documentId, token), cancellationToken).ConfigureAwait(false));

    /// <summary>The key of the annotation <paramref name="annotation"/> names; <see langword="null"/> for none or a widget.</summary>
    public async Task<SyncKey?> KeyOfAsync(AnnotationRef annotation, CancellationToken cancellationToken = default)
    {
        ArgumentNullException.ThrowIfNull(annotation);
        var ffi = Ffi.ToFfi(annotation);
        var key = await viewer.Run(() => viewer.Host.SyncKeyOf(documentId, ffi), cancellationToken).ConfigureAwait(false);
        return key is null ? null : Ffi.ToPublic(key);
    }

    /// <summary>The annotation this copy shows under <paramref name="key"/>; <see langword="null"/> when it shows none.</summary>
    public async Task<AnnotationRef?> RefOfAsync(SyncKey key, CancellationToken cancellationToken = default)
    {
        ArgumentNullException.ThrowIfNull(key);
        var ffi = Ffi.ToFfi(key);
        var annotation = await viewer.Run(() => viewer.Host.SyncRefOf(documentId, ffi), cancellationToken).ConfigureAwait(false);
        return annotation is null ? null : Ffi.ToPublic(annotation);
    }

    /// <summary>The text form of <paramref name="change"/>, for sending it: what <see cref="ParseChange"/> reads.</summary>
    public static string StringifyChange(SyncChange change)
    {
        ArgumentNullException.ThrowIfNull(change);
        try
        {
            return GH.EpdfViewerHostMethods.StringifySyncChange(Ffi.ToFfi(change));
        }
        catch (Exception error) when (error is not PdfException)
        {
            throw PdfException.From(error);
        }
    }

    /// <summary>The change <paramref name="text"/> holds, checked whole: <see cref="PdfErrorCode.InvalidInput"/> for anything else.</summary>
    public static SyncChange ParseChange(string text)
    {
        ArgumentNullException.ThrowIfNull(text);
        try
        {
            return Ffi.ToPublic(GH.EpdfViewerHostMethods.ParseSyncChange(text));
        }
        catch (Exception error) when (error is not PdfException)
        {
            throw PdfException.From(error);
        }
    }

    sealed class Relay() : EventRelay<GH.SyncChange, SyncChange>(Ffi.ToPublic), GH.SyncChangeListener
    {
        public void OnChange(GH.SyncChange change) => Deliver(change);

        public void OnEnd() => Finish();
    }
}

public sealed partial class PdfViewer
{
    /// <summary>
    /// The sync of <paramref name="document"/>. It throws nothing itself; its
    /// calls throw <see cref="PdfErrorCode.SyncDisabled"/> when the document
    /// was opened without <see cref="OpenDocumentOptions.Sync"/>.
    /// </summary>
    public DocumentSync GetSync(DocumentInfo document)
    {
        ArgumentNullException.ThrowIfNull(document);
        return new(this, document.Id);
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
        [.. r.Dropped.Select(d => new SyncDrop(ToPublic(d.Record), ToPublic(d.Reason)))]);

    internal static GH.SyncApplyOptions ToFfi(SyncApplyOptions o) => new(
        o.Author is { } a ? new GH.SyncAuthor(
            new GH.SyncIdentity(a.Identity.UserId, a.Identity.DisplayName, a.Identity.GroupId, [.. a.Identity.Groups]),
            [.. a.Scope], a.NamePrefix) : null,
        o.Origin is { } g ? new GH.SyncApplyOrigin(g.SessionId, g.At, g.ServerSequence) : null);
}
