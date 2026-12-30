using GF = uniffi.epdf_ffi;
using GSg = uniffi.epdf_plugin_signature;

namespace EmbedPDF;

/// <summary>Why a signer or timestamp authority isn't trusted.</summary>
public enum SignatureTrustProblem
{
    /// <summary>No trust is set, or it gives no certificate for this. Trust is unknown.</summary>
    NoneConfigured,
    /// <summary>Nothing vouches, and a source that might have couldn't answer. Trust is unknown.</summary>
    SourceUnavailable,
    /// <summary>The same, and every source that couldn't answer has run out.</summary>
    SourceOutOfDate,
    /// <summary>The certificate doesn't lead to an anchor.</summary>
    NoPath,
    /// <summary>A certificate on the path wasn't valid at the time judged.</summary>
    OutsideDates,
    /// <summary>The path breaks a limit of its anchor: signers, policies or periods.</summary>
    OutsideLimits,
    /// <summary>The certificate may not sign documents.</summary>
    NotForSigning,
    /// <summary>The certificate may not stamp times.</summary>
    NotForTimestamping,
    /// <summary>Anything else.</summary>
    Other,
}

/// <summary>Why a source of trust couldn't answer.</summary>
public enum SignatureTrustGapReason
{
    /// <summary>It didn't load.</summary>
    NotLoaded,
    /// <summary>It has run out.</summary>
    OutOfDate,
    /// <summary>It fails the check of who published it.</summary>
    NotAuthentic,
    /// <summary>It holds an entry with a restriction this version doesn't know.</summary>
    NotUnderstood,
    /// <summary>Anything else.</summary>
    Other,
}

/// <summary>A qualified-status answer.</summary>
public enum SignatureQualifiedStatus
{
    /// <summary>Qualified.</summary>
    Qualified,
    /// <summary>Not qualified.</summary>
    NotQualified,
    /// <summary>It can't be told.</summary>
    Unknown,
}

/// <summary>What a qualified signature is.</summary>
public enum SignatureQualifiedKind
{
    /// <summary>A person's signature.</summary>
    Signature,
    /// <summary>An organization's seal.</summary>
    Seal,
}

/// <summary>Why a signature or timestamp isn't qualified.</summary>
public enum SignatureQualificationProblem
{
    /// <summary>No service of the kind asked for ends the certificate's path.</summary>
    NotListed,
    /// <summary>The service was withdrawn at the time, or its record isn't for this kind.</summary>
    NotGranted,
    /// <summary>The certificate and the list make it qualified for neither signatures nor seals.</summary>
    NotAQualifiedCertificate,
    /// <summary>A qualified certificate whose key was not in a qualified device.</summary>
    DeviceNotQualified,
    /// <summary>The signature isn't valid.</summary>
    SignatureInvalid,
    /// <summary>The signature couldn't be checked.</summary>
    SignatureNotChecked,
    /// <summary>Revocation couldn't be checked.</summary>
    RevocationNotChecked,
    /// <summary>A list couldn't be used.</summary>
    SourceUnavailable,
    /// <summary>A list has run out.</summary>
    SourceOutOfDate,
    /// <summary>The list contradicts itself.</summary>
    ListInconsistent,
    /// <summary>The provider's name differs from the certificate's.</summary>
    ProviderNameDiffers,
    /// <summary>The list holds what this version doesn't understand.</summary>
    ListNotUnderstood,
    /// <summary>The certificate contradicts itself.</summary>
    CertificateInconsistent,
    /// <summary>The kinds the certificate and the list state conflict.</summary>
    KindsConflict,
    /// <summary>The two times judged disagree.</summary>
    TimesDisagree,
    /// <summary>Two sources disagree.</summary>
    SourcesDisagree,
    /// <summary>Anything else.</summary>
    Other,
}

/// <summary>What doesn't fit in a qualification and changes no answer.</summary>
public enum SignatureQualificationWarning
{
    /// <summary>Two listed services with the same status end the path.</summary>
    ServiceListedTwice,
    /// <summary>The certificate states more than one kind.</summary>
    SeveralTypes,
    /// <summary>Qualified for one kind, while the answer for another is unknown.</summary>
    KindUnknown,
    /// <summary>Anything else.</summary>
    Other,
}

/// <summary>What a trust anchor may vouch for.</summary>
public enum SignatureTrustUse
{
    /// <summary>Who signed.</summary>
    Signatures,
    /// <summary>Who certified a document.</summary>
    Certification,
    /// <summary>What time it was: a timestamp authority.</summary>
    Timestamps,
}

/// <summary>How a trust request's time was set.</summary>
public enum SignatureValidationTimeKind
{
    /// <summary>The present, also when a check that judges at the earliest timestamp finds none.</summary>
    Now,
    /// <summary>The time of a trusted timestamp token, or a validation time of that kind the app passed.</summary>
    Timestamp,
}

/// <summary>Which certificates must name one of an anchor's policies.</summary>
public enum SignaturePoliciesOn
{
    /// <summary>The signer and every certificate between it and the anchor, where "any policy" also counts.</summary>
    Path,
    /// <summary>The certificate that signed.</summary>
    Signer,
}

/// <summary>Where a trust anchor comes from, for the verdict and for a viewer.</summary>
public abstract record SignatureTrustSource
{
    private protected SignatureTrustSource() { }

    /// <summary>The app's own certificates.</summary>
    /// <param name="Name">What the verdict calls it.</param>
    public sealed record App(string Name) : SignatureTrustSource;

    /// <summary>A service of an EU trusted list.</summary>
    /// <param name="Name">The service's name.</param>
    /// <param name="Country">The list's country.</param>
    /// <param name="Provider">The trust service provider.</param>
    /// <param name="Service">The service.</param>
    /// <param name="ServiceType">The service's type URI.</param>
    /// <param name="PublisherChecked">Whether the list's publisher was checked.</param>
    /// <param name="IssuedAt">When the list was issued, ISO 8601.</param>
    /// <param name="RefreshedAt">When the list was read, ISO 8601.</param>
    public sealed record EuTrustedList(string Name, string Country, string Provider, string Service, string ServiceType, bool PublisherChecked, string IssuedAt, string RefreshedAt) : SignatureTrustSource;

    /// <summary>The Adobe Approved Trust List.</summary>
    /// <param name="Name">The entry's name.</param>
    /// <param name="PublisherChecked">Whether the list's publisher was checked.</param>
    /// <param name="IssuedAt">When the list was issued, ISO 8601.</param>
    /// <param name="RefreshedAt">When the list was read, ISO 8601.</param>
    public sealed record AdobeApproved(string Name, bool PublisherChecked, string IssuedAt, string RefreshedAt) : SignatureTrustSource;

    /// <summary>The EU part of Adobe's list.</summary>
    /// <param name="Name">The entry's name.</param>
    /// <param name="Country">The entry's country, when it names one.</param>
    /// <param name="PublisherChecked">Whether the list's publisher was checked.</param>
    /// <param name="IssuedAt">When the list was issued, ISO 8601.</param>
    /// <param name="RefreshedAt">When the list was read, ISO 8601.</param>
    public sealed record AdobeEu(string Name, string? Country, bool PublisherChecked, string IssuedAt, string RefreshedAt) : SignatureTrustSource;

    /// <summary>A list the app reads.</summary>
    /// <param name="Name">The entry's name.</param>
    /// <param name="List">Which list.</param>
    public sealed record TrustList(string Name, string List) : SignatureTrustSource;

    /// <summary>Any other source.</summary>
    /// <param name="Name">What the verdict calls it.</param>
    public sealed record Other(string Name) : SignatureTrustSource;
}

/// <summary>A source that couldn't answer.</summary>
/// <param name="Source">The source.</param>
/// <param name="Reason">Why.</param>
/// <param name="Detail">What went wrong, in words, for a log.</param>
public sealed record SignatureTrustSourceGap(SignatureTrustSource Source, SignatureTrustGapReason Reason, string? Detail);

/// <summary>What a certificate was qualified for at one time.</summary>
/// <param name="At">ISO 8601.</param>
/// <param name="ForSignatures">A qualified certificate for electronic signatures.</param>
/// <param name="ForSeals">A qualified certificate for electronic seals.</param>
/// <param name="ForWebsites">A qualified certificate for website authentication.</param>
public sealed record SignatureQualifiedFor(string At, SignatureQualifiedStatus ForSignatures, SignatureQualifiedStatus ForSeals, SignatureQualifiedStatus ForWebsites);

/// <summary>What the EU's lists make of a certificate.</summary>
/// <param name="ForSignatures">For electronic signatures, at both times.</param>
/// <param name="ForSeals">For electronic seals, at both times.</param>
/// <param name="ForWebsites">For website authentication, at both times.</param>
/// <param name="WhenJudged">At the time the signature is judged.</param>
/// <param name="WhenIssued">On the day the certificate was issued.</param>
/// <param name="Services">The listed services the certificate's path ends at.</param>
public sealed record SignatureCertificateQualification(SignatureQualifiedStatus ForSignatures, SignatureQualifiedStatus ForSeals, SignatureQualifiedStatus ForWebsites, SignatureQualifiedFor WhenJudged, SignatureQualifiedFor WhenIssued, IReadOnlyList<SignatureTrustSource> Services);

/// <summary>Whether a signature is a qualified electronic signature or seal in EU law.</summary>
/// <param name="Signature">Whether it is qualified.</param>
/// <param name="Kind">What it is, or would be.</param>
/// <param name="Certificate">What the lists make of its certificate.</param>
/// <param name="Device">Whether the key was in a qualified device.</param>
/// <param name="Problem">Why it isn't qualified.</param>
/// <param name="Warnings">What doesn't fit and changes no answer.</param>
/// <param name="Gaps">The lists that couldn't be used.</param>
public sealed record SignatureQualification(SignatureQualifiedStatus Signature, SignatureQualifiedKind? Kind, SignatureCertificateQualification Certificate, SignatureQualifiedStatus? Device, SignatureQualificationProblem? Problem, IReadOnlyList<SignatureQualificationWarning> Warnings, IReadOnlyList<SignatureTrustSourceGap> Gaps);

/// <summary>Whether a timestamp authority was a granted qualified service at one time.</summary>
/// <param name="At">ISO 8601.</param>
/// <param name="Authority">Whether it was.</param>
public sealed record SignatureAuthorityAt(string At, SignatureQualifiedStatus Authority);

/// <summary>Whether a timestamp is a qualified electronic timestamp in EU law.</summary>
/// <param name="Timestamp">Whether it is.</param>
/// <param name="Authority">Whether the authority was a granted qualified service, at both times.</param>
/// <param name="WhenJudged">At the time the authority is judged.</param>
/// <param name="WhenStamped">At the time the token states.</param>
/// <param name="Services">The listed services the authority's certificate matches.</param>
/// <param name="Problem">Why it isn't qualified.</param>
/// <param name="Warnings">What doesn't fit and changes no answer.</param>
/// <param name="Gaps">The lists that couldn't be used.</param>
public sealed record SignatureTimestampQualification(SignatureQualifiedStatus Timestamp, SignatureQualifiedStatus Authority, SignatureAuthorityAt WhenJudged, SignatureAuthorityAt WhenStamped, IReadOnlyList<SignatureTrustSource> Services, SignatureQualificationProblem? Problem, IReadOnlyList<SignatureQualificationWarning> Warnings, IReadOnlyList<SignatureTrustSourceGap> Gaps);

/// <summary>Whether the signature signed last covers the whole file.</summary>
/// <param name="Last">The verdict of the signature or document timestamp that seals the latest revision; when none seals a whole revision, the last in the list.</param>
/// <param name="Complete"><see langword="true"/> only when the check confirms nothing follows it, unsaved edits included when the working copy was checked.</param>
public sealed record SignatureDocumentCoverage(SignatureVerdict Last, bool Complete);

/// <summary>The whole document's verdict from the last check: the line to lead with. Unsigned fields don't count.</summary>
/// <param name="Summary">The worst <see cref="SignatureVerdict.Summary"/>: what the file a save would write says.</param>
/// <param name="PersistedSummary">The worst <see cref="SignatureVerdict.PersistedSummary"/>: what the loaded file says.</param>
/// <param name="ShownSummary">The worst <see cref="SignatureVerdict.ShownSummary"/>: the answer to show.</param>
/// <param name="InvalidationPredicted">A save would invalidate the document.</param>
/// <param name="DecidedBy">The verdict whose line the document's repeats: the worst, the one signed first among equals.</param>
/// <param name="Coverage">Whether the signature signed last covers the whole file.</param>
/// <param name="Certification">The certification's verdict, or <see langword="null"/> without one.</param>
public sealed record SignatureDocumentVerdict(SignatureSummary Summary, SignatureSummary PersistedSummary, SignatureSummary ShownSummary, bool InvalidationPredicted, SignatureVerdict DecidedBy, SignatureDocumentCoverage Coverage, SignatureVerdict? Certification);

/// <summary>One certificate you trust, for <see cref="SignatureTrustPort.TrustedCertificates"/>.</summary>
/// <param name="Certificate">The certificate, DER: a root, or one a root issued.</param>
public sealed record SignatureTrustedCertificate(ReadOnlyMemory<byte> Certificate)
{
    /// <summary>What it may vouch for. <see langword="null"/>: all three uses.</summary>
    public IReadOnlyList<SignatureTrustUse>? Uses { get; init; }

    /// <summary>Only these certificates may have signed under it, DER. <see langword="null"/>: any.</summary>
    public IReadOnlyList<ReadOnlyMemory<byte>>? Signers { get; init; }

    /// <summary>What a verdict calls this source. <see langword="null"/>: the certificate's common name, else its organization.</summary>
    public string? Name { get; init; }
}

/// <summary>What <see cref="ISignatureTrustProvider.TrustAnchorsAsync"/> is asked.</summary>
/// <param name="Use">What is being judged.</param>
/// <param name="At">The time it is judged at, ISO 8601.</param>
/// <param name="AtKind">How <paramref name="At"/> was set.</param>
/// <param name="Check">The same number for every request of one check, and another for the next: fetch once per check.</param>
/// <param name="Certificate">The certificate that signed, DER.</param>
/// <param name="Candidates">Every other certificate at hand, DER.</param>
public sealed record SignatureTrustRequest(SignatureTrustUse Use, string At, SignatureValidationTimeKind AtKind, long Check, ReadOnlyMemory<byte> Certificate, IReadOnlyList<ReadOnlyMemory<byte>> Candidates);

/// <summary>When an anchor counted.</summary>
/// <param name="From">When it starts to count, ISO 8601.</param>
public sealed record SignatureTrustPeriod(string From)
{
    /// <summary>When it stops counting. <see langword="null"/>: never.</summary>
    public string? Until { get; init; }
}

/// <summary>A certificate that could end a path, with what it may vouch for and where it comes from.</summary>
/// <param name="Certificate">The certificate, DER.</param>
/// <param name="Uses">What it may vouch for.</param>
/// <param name="Source">Where it comes from.</param>
public sealed record SignatureTrustAnchor(ReadOnlyMemory<byte> Certificate, IReadOnlyList<SignatureTrustUse> Uses, SignatureTrustSource Source)
{
    /// <summary>Only these certificates may have signed under it, DER, byte for byte. <see langword="null"/>: any.</summary>
    public IReadOnlyList<ReadOnlyMemory<byte>>? Signers { get; init; }

    /// <summary>Only certificates issued under one of these policies (OIDs) count. <see langword="null"/>: any.</summary>
    public IReadOnlyList<string>? Policies { get; init; }

    /// <summary>Which certificates must name one of <see cref="Policies"/>. <see langword="null"/>: <see cref="SignaturePoliciesOn.Path"/>.</summary>
    public SignaturePoliciesOn? PoliciesOn { get; init; }

    /// <summary>When it counted. <see langword="null"/>: always.</summary>
    public IReadOnlyList<SignatureTrustPeriod>? Periods { get; init; }
}

/// <summary>What <see cref="ISignatureTrustProvider.TrustAnchorsAsync"/> answers.</summary>
/// <param name="Anchors">The anchors that could end the path.</param>
public sealed record SignatureTrustAnswer(IReadOnlyList<SignatureTrustAnchor> Anchors)
{
    /// <summary>The sources that couldn't answer.</summary>
    public IReadOnlyList<SignatureTrustSourceGap> Missing { get; init; } = [];

    /// <summary>More certificates a path may pass through, DER, which end none.</summary>
    public IReadOnlyList<ReadOnlyMemory<byte>> Candidates { get; init; } = [];

    /// <summary>Certificates a source lists with limits, which end no path.</summary>
    public IReadOnlyList<SignatureTrustAnchor> Restrictions { get; init; } = [];
}

/// <summary>
/// Trust for checking signatures and timestamps: which certificates vouch,
/// for what, and where each comes from. Set it with
/// <see cref="PdfViewer.SetTrust(SignatureTrustPort?)"/> or
/// <see cref="PdfViewer.SetTimestampTrust"/>. A port is a description: each
/// set builds what the viewer holds, and the port can be set on several
/// viewers.
/// </summary>
public sealed class SignatureTrustPort
{
    readonly Func<KernelMark, GSg.SignatureTrustPort> build;

    SignatureTrustPort(Func<KernelMark, GSg.SignatureTrustPort> build) => this.build = build;

    /// <summary>
    /// Your own certificates, each with what it may vouch for and for which
    /// signers. An entry without <see cref="SignatureTrustedCertificate.Uses"/>
    /// vouches for every use; one without a name is called by the name in its
    /// certificate. A port made from no entries is still configured trust:
    /// verdicts read <see cref="SignatureTrustStatus.Untrusted"/> with
    /// <see cref="SignatureTrustProblem.NoPath"/>. For no trust at all, set
    /// <see langword="null"/> or <see cref="Combine"/> of no ports, which
    /// read <see cref="SignatureTrustProblem.NoneConfigured"/>.
    /// </summary>
    /// <exception cref="PdfException"><see cref="PdfErrorCode.InvalidInput"/> for an entry whose certificate can't be read.</exception>
    public static SignatureTrustPort TrustedCertificates(IEnumerable<SignatureTrustedCertificate> entries)
    {
        ArgumentNullException.ThrowIfNull(entries);
        GSg.SignatureTrustedCertificate[] ffi = [.. Arguments.NoNullElements(entries, nameof(entries)).Select(Ffi.ToFfi)];
        // Read once here, so a bad entry fails this call and not a later check.
        Make(ffi).Dispose();
        return new(_ => Make(ffi));
    }

    static GSg.SignatureTrustPort Make(GSg.SignatureTrustedCertificate[] entries)
    {
        try
        {
            return GSg.EpdfPluginSignatureMethods.TrustedCertificates(entries);
        }
        catch (GF.ViewerException error)
        {
            throw PdfException.From(error);
        }
    }

    /// <summary>
    /// One port for several. Every anchor keeps its own source, uses and
    /// limits; the order decides only which source a verdict names when
    /// several vouch. A port that fails is a gap, and the others still answer.
    /// With none, or only ports that name no anchors, trust is unknown.
    /// </summary>
    public static SignatureTrustPort Combine(IEnumerable<SignatureTrustPort> ports)
    {
        ArgumentNullException.ThrowIfNull(ports);
        SignatureTrustPort[] all = [.. Arguments.NoNullElements(ports, nameof(ports))];
        return new(mark =>
        {
            var built = all.Select(p => p.build(mark)).ToArray();
            try
            {
                return GSg.EpdfPluginSignatureMethods.CombineTrust(built);
            }
            finally
            {
                foreach (var port in built) port.Dispose();
            }
        });
    }

    /// <summary>
    /// <paramref name="trust"/> as a port. A plain <see cref="ISignatureTrust"/>
    /// is the engine's <c>from_trust</c> port over
    /// <see cref="ISignatureTrust.GetAnchors"/>: each anchor vouches for every
    /// use and comes from the app, and no anchors read
    /// <see cref="SignatureTrustProblem.NoneConfigured"/>. A
    /// <see cref="TrustAnchors"/> with <see cref="TrustAnchors.Uses"/> or
    /// <see cref="TrustAnchors.Name"/> and at least one certificate becomes
    /// <see cref="TrustedCertificates"/> of its certificates, and throws as it
    /// does. An <see cref="ISignatureTrustProvider"/> is that port and the
    /// provider's, combined.
    /// </summary>
    /// <exception cref="PdfException"><see cref="PdfErrorCode.InvalidInput"/> for a <see cref="TrustAnchors"/> with <see cref="TrustAnchors.Uses"/> or <see cref="TrustAnchors.Name"/> whose certificate can't be read.</exception>
    public static SignatureTrustPort FromTrust(ISignatureTrust trust)
    {
        ArgumentNullException.ThrowIfNull(trust);
        if (trust is TrustAnchors { Certificates.Count: > 0 } anchors && (anchors.Uses is not null || anchors.Name is not null))
        {
            return anchors.ToPort();
        }
        var plain = new SignatureTrustPort(mark => GSg.SignatureTrustPort.FromTrust(new TrustAdapter(trust, mark)));
        if (trust is not ISignatureTrustProvider provider) return plain;
        return Combine([plain, new(_ => GSg.EpdfPluginSignatureMethods.ForeignTrust(new TrustProviderAdapter(provider)))]);
    }

    internal GSg.SignatureTrustPort Build(KernelMark mark) => build(mark);
}

/// <summary>
/// <see cref="ISignatureTrustProvider.TrustAnchorsAsync"/> behind the
/// generated provider. The kernel calls it on its own thread: the call starts
/// on the thread pool and answers its completion exactly once. A throw, the
/// request's conversion included, is a source that couldn't answer.
/// </summary>
internal sealed class TrustProviderAdapter(ISignatureTrustProvider trust) : GSg.SignatureTrustProvider
{
    public void TrustAnchors(GSg.SignatureTrustRequest request, GSg.SignatureTrustCompletion completion)
    {
        _ = Task.Run(async () =>
        {
            GSg.SignatureTrustAnswer? answer = null;
            GF.HostFailure? failure = null;
            try
            {
                var asked = Ffi.ToPublic(request);
                var answering = trust.TrustAnchorsAsync(asked) ?? throw new InvalidOperationException("The trust returned no task.");
                answer = Ffi.ToFfi(await answering.ConfigureAwait(false) ?? throw new InvalidOperationException("The trust answered nothing."));
            }
            catch (Exception error)
            {
                failure = FetcherAdapter.Failure(error, cancelled: false);
            }
            try
            {
                if (failure is null) completion.Finish(answer!);
                else completion.FailWith(failure);
            }
            catch (Exception)
            {
                // The viewer shut down first; nobody waits for this answer.
            }
            finally
            {
                completion.Dispose();
            }
        });
    }
}

internal static partial class Ffi
{
    internal static SignatureTrustSource ToPublic(GSg.SignatureTrustSource u) => u switch
    {
        GSg.SignatureTrustSource.App c => new SignatureTrustSource.App(c.Name),
        GSg.SignatureTrustSource.EuTrustedList c => new SignatureTrustSource.EuTrustedList(c.Name, c.Country, c.Provider, c.Service, c.ServiceType, c.PublisherChecked, c.IssuedAt, c.RefreshedAt),
        GSg.SignatureTrustSource.AdobeApproved c => new SignatureTrustSource.AdobeApproved(c.Name, c.PublisherChecked, c.IssuedAt, c.RefreshedAt),
        GSg.SignatureTrustSource.AdobeEu c => new SignatureTrustSource.AdobeEu(c.Name, c.Country, c.PublisherChecked, c.IssuedAt, c.RefreshedAt),
        GSg.SignatureTrustSource.TrustList c => new SignatureTrustSource.TrustList(c.Name, c.List),
        GSg.SignatureTrustSource.Other c => new SignatureTrustSource.Other(c.Name),
        _ => throw Unknown(u),
    };

    internal static GSg.SignatureTrustSource ToFfi(SignatureTrustSource u) => u switch
    {
        SignatureTrustSource.App c => new GSg.SignatureTrustSource.App(Required(c.Name, "name")),
        SignatureTrustSource.EuTrustedList c => new GSg.SignatureTrustSource.EuTrustedList(Required(c.Name, "name"), Required(c.Country, "country"), Required(c.Provider, "provider"), Required(c.Service, "service"), Required(c.ServiceType, "service type"), c.PublisherChecked, Required(c.IssuedAt, "issued at"), Required(c.RefreshedAt, "refreshed at")),
        SignatureTrustSource.AdobeApproved c => new GSg.SignatureTrustSource.AdobeApproved(Required(c.Name, "name"), c.PublisherChecked, Required(c.IssuedAt, "issued at"), Required(c.RefreshedAt, "refreshed at")),
        SignatureTrustSource.AdobeEu c => new GSg.SignatureTrustSource.AdobeEu(Required(c.Name, "name"), c.Country, c.PublisherChecked, Required(c.IssuedAt, "issued at"), Required(c.RefreshedAt, "refreshed at")),
        SignatureTrustSource.TrustList c => new GSg.SignatureTrustSource.TrustList(Required(c.Name, "name"), Required(c.List, "list")),
        SignatureTrustSource.Other c => new GSg.SignatureTrustSource.Other(Required(c.Name, "name")),
        null => throw new ArgumentException("A trust source is required."),
        _ => throw Unknown(u),
    };

    static string Required(string? value, string name) => value ?? throw new ArgumentException($"{name} is required.");

    internal static SignatureTrustSourceGap ToPublic(GSg.SignatureTrustSourceGap r) => new(ToPublic(r.Source), (SignatureTrustGapReason)(int)r.Reason, r.Detail);

    internal static GSg.SignatureTrustSourceGap ToFfi(SignatureTrustSourceGap r) => r is null
        ? throw new ArgumentException("A trust source gap is required.")
        : new(ToFfi(r.Source), (GSg.SignatureTrustGapReason)(int)Defined(r.Reason, "gap reason"), r.Detail);

    static IReadOnlyList<SignatureTrustSourceGap> Gaps(GSg.SignatureTrustSourceGap[] gaps) => [.. gaps.Select(ToPublic)];

    static IReadOnlyList<ReadOnlyMemory<byte>>? Certificates(byte[][]? path) => path is null ? null : [.. path.Select(c => (ReadOnlyMemory<byte>)c)];

    static IReadOnlyList<SignatureQualificationWarning> Warnings(GSg.SignatureQualificationWarning[] warnings) => [.. warnings.Select(w => (SignatureQualificationWarning)(int)w)];

    internal static SignatureQualifiedFor ToPublic(GSg.SignatureQualifiedFor r) => new(r.At, (SignatureQualifiedStatus)(int)r.ForSignatures, (SignatureQualifiedStatus)(int)r.ForSeals, (SignatureQualifiedStatus)(int)r.ForWebsites);

    internal static SignatureCertificateQualification ToPublic(GSg.SignatureCertificateQualification r) => new(
        (SignatureQualifiedStatus)(int)r.ForSignatures, (SignatureQualifiedStatus)(int)r.ForSeals, (SignatureQualifiedStatus)(int)r.ForWebsites,
        ToPublic(r.WhenJudged), ToPublic(r.WhenIssued), [.. r.Services.Select(ToPublic)]);

    internal static SignatureQualification ToPublic(GSg.SignatureQualification r) => new(
        (SignatureQualifiedStatus)(int)r.Signature, r.Kind is { } kind ? (SignatureQualifiedKind)(int)kind : null, ToPublic(r.Certificate),
        r.Device is { } device ? (SignatureQualifiedStatus)(int)device : null, r.Problem is { } problem ? (SignatureQualificationProblem)(int)problem : null,
        Warnings(r.Warnings), Gaps(r.Gaps));

    internal static SignatureAuthorityAt ToPublic(GSg.SignatureAuthorityAt r) => new(r.At, (SignatureQualifiedStatus)(int)r.Authority);

    internal static SignatureTimestampQualification ToPublic(GSg.SignatureTimestampQualification r) => new(
        (SignatureQualifiedStatus)(int)r.Timestamp, (SignatureQualifiedStatus)(int)r.Authority, ToPublic(r.WhenJudged), ToPublic(r.WhenStamped),
        [.. r.Services.Select(ToPublic)], r.Problem is { } problem ? (SignatureQualificationProblem)(int)problem : null, Warnings(r.Warnings), Gaps(r.Gaps));

    internal static SignatureDocumentVerdict ToPublic(GSg.SignatureDocumentVerdict r) => new(
        (SignatureSummary)(int)r.Summary, (SignatureSummary)(int)r.PersistedSummary, (SignatureSummary)(int)r.ShownSummary, r.InvalidationPredicted,
        ToPublic(r.DecidedBy), new SignatureDocumentCoverage(ToPublic(r.Coverage.Last), r.Coverage.Complete), r.Certification is null ? null : ToPublic(r.Certification));

    internal static SignatureVerdict ToPublic(GSg.SignatureVerdict r) => new(
        ToPublic(r.Signature), (SignatureIntegrity)(int)r.Integrity, (SignatureCryptography)(int)r.Cryptography, (SignatureTrustStatus)(int)r.Trust, r.TrustReason,
        r.TrustProblem is { } problem ? (SignatureTrustProblem)(int)problem : null, r.TrustedThrough is null ? null : ToPublic(r.TrustedThrough), Gaps(r.TrustGaps),
        Certificates(r.Path), r.SignerName, ToPublic(r.ValidationTime), ToPublic(r.Modifications), (SignatureSummary)(int)r.Summary,
        (SignatureSummary)(int)r.PersistedSummary, r.InvalidationPredicted, (SignatureSummary)(int)r.ShownSummary, (SignatureRevocationStatus)(int)r.Revocation,
        r.RevocationAnswered, r.RevocationReason, r.Timestamp is null ? null : ToPublic(r.Timestamp), ToPublic(r.LongTerm),
        r.Qualification is null ? null : ToPublic(r.Qualification))
    {
        ClaimedAttributes = [.. r.ClaimedAttributes.Select(ToPublic)],
        ClaimedAttributesProblem = r.ClaimedAttributesProblem is { } claims ? (SignatureClaimedAttributesProblem)(int)claims : null,
    };

    internal static SignatureTimestampVerdict ToPublic(GSg.SignatureTimestampVerdict r) => new(
        (SignatureCryptography)(int)r.Cryptography, (SignatureTrustStatus)(int)r.Trust, r.TrustReason,
        r.TrustProblem is { } problem ? (SignatureTrustProblem)(int)problem : null, r.TrustedThrough is null ? null : ToPublic(r.TrustedThrough), Gaps(r.TrustGaps),
        Certificates(r.Path), ToPublic(r.ValidationTime), (SignatureRevocationStatus)(int)r.Revocation, r.RevocationAnswered, r.RevocationReason, r.AuthorityName,
        r.Qualification is null ? null : ToPublic(r.Qualification), (SignatureSummary)(int)r.Summary, r.StampedAt, r.AuthorityCertificate is null ? null : r.AuthorityCertificate);

    static GSg.SignatureTrustUse[] Uses(IReadOnlyList<SignatureTrustUse> uses, string name) =>
        [.. (uses ?? throw new ArgumentException($"{name} is required.")).Select(u => (GSg.SignatureTrustUse)(int)Defined(u, name))];

    static byte[][] Ders(IReadOnlyList<ReadOnlyMemory<byte>> certificates, string name) =>
        [.. (certificates ?? throw new ArgumentException($"{name} is required.")).Select(Bytes.Array)];

    internal static GSg.SignatureTrustedCertificate ToFfi(SignatureTrustedCertificate r) => new(
        Bytes.Array(r.Certificate), r.Uses is null ? null : Uses(r.Uses, "uses"), r.Signers is null ? null : Ders(r.Signers, "signers"), r.Name);

    internal static SignatureTrustRequest ToPublic(GSg.SignatureTrustRequest r) => new(
        (SignatureTrustUse)(int)r.Use, r.At, (SignatureValidationTimeKind)(int)r.AtKind, WireInteger.ToLong(r.Check, "check"), r.Certificate,
        [.. r.Candidates.Select(c => (ReadOnlyMemory<byte>)c)]);

    internal static GSg.SignatureTrustAnchor ToFfi(SignatureTrustAnchor r) => r is null
        ? throw new ArgumentException("A trust anchor is required.")
        : new(
            Bytes.Array(r.Certificate), Uses(r.Uses, "uses"), ToFfi(r.Source), r.Signers is null ? null : Ders(r.Signers, "signers"),
            r.Policies is null ? null : [.. Arguments.NoNullElements(r.Policies, "policies")],
            r.PoliciesOn is { } on ? (GSg.SignaturePoliciesOn)(int)Defined(on, "policies on") : null,
            r.Periods is null ? null : [.. Arguments.NoNullElements(r.Periods, "periods").Select(p => new GSg.SignatureTrustPeriod(Required(p.From, "from"), p.Until))]);

    internal static GSg.SignatureTrustAnswer ToFfi(SignatureTrustAnswer r) => new(
        [.. Arguments.NoNullElements(r.Anchors, "anchors").Select(ToFfi)],
        [.. Arguments.NoNullElements(r.Missing, "missing").Select(ToFfi)],
        Ders(r.Candidates, "candidates"),
        [.. Arguments.NoNullElements(r.Restrictions, "restrictions").Select(ToFfi)]);
}
