using System.Security.Cryptography.X509Certificates;
using System.Text.Json;
using EmbedPDF;

namespace DocsSamples;

public static class SignaturePanel
{
    public static async Task StartUp(Func<Task<X509Certificate2>> loadCertificate, IEnumerable<string> trustedPem)
    {
        #region start-up
        await using var viewer = await PdfViewer.CreateAsync(new PdfViewerOptionsBuilder()
            .Interaction()
            .Form(new FormConfig())
            .Signature(new SignatureConfig())
            .Build());

        // Both hold for every document this viewer opens.
        viewer.SetTrust(TrustAnchors.FromPem(trustedPem));
        viewer.SetSigner(new X509CertificateSigner(await loadCertificate()));
        #endregion
    }

    #region panel
    /// <summary>A row of the panel.</summary>
    public sealed record SignatureRow(SignatureInfo Signature, string Text);

    /// <summary>The rows, one for each signature in the file. Read them again whenever the viewer's state changes.</summary>
    public static async Task<IReadOnlyList<SignatureRow>> RowsAsync(SignatureCapability signatures)
    {
        var verdicts = await signatures.GetVerdictsAsync() ?? [];
        bool pending = await signatures.HasPendingVerdictsAsync();
        bool failed = await signatures.HasValidationFailedAsync();

        var rows = new List<SignatureRow>();
        foreach (var signature in await signatures.GetSignaturesAsync())
        {
            if (!signature.Signed) continue; // an empty signature field

            var verdict = verdicts.FirstOrDefault(v => v.Signature.Field == signature.Field);
            string state = verdict switch
            {
                _ when pending => "checking…",
                null => failed ? "couldn't be checked" : "checking…",
                { InvalidationPredicted: true } => "invalid once saved",
                { ShownSummary: SignatureSummary.Valid } => "valid",
                { ShownSummary: SignatureSummary.Invalid } => "invalid",
                { ShownSummary: SignatureSummary.Indeterminate } => "couldn't be checked",
                { Trust: SignatureTrustStatus.Unknown } => "intact, signer not checked",
                _ => "intact, signer not trusted",
            };
            string name = signature.Kind == SignatureKind.Timestamp ? "Document timestamp" : signature.FieldName;
            rows.Add(new(signature, $"{name}: {state}"));
        }
        return rows;
    }
    #endregion

    #region reveal
    /// <summary>Scrolls to a signature. False for one that shows nowhere, as a document timestamp.</summary>
    public static async Task<bool> RevealAsync(FormCapability form, StageCapability stage, SignatureInfo signature)
    {
        if (signature.Widget?.Annotation is not { } widget) return false;
        if (await form.GetWidgetAnchorAsync(widget) is not { Bounds: { Width: > 0, Height: > 0 } } anchor) return false;

        await stage.RevealAsync(anchor.Page, new StageRevealOptions { Rect = anchor.Bounds });
        return true;
    }
    #endregion

    public static void CertificatePath(SignatureVerdict verdict)
    {
        #region certificate-path
        // The signer first, the certificate you trust last. A self-signed signer you trust is both, so it's in there twice.
        foreach (var der in (verdict.Path ?? []).DistinctBy(der => Convert.ToHexString(der.Span)))
        {
            using var certificate = X509CertificateLoader.LoadCertificate(der.Span);
            Console.WriteLine($"{certificate.Subject}, issued by {certificate.Issuer}, until {certificate.NotAfter:d}");
        }
        #endregion

        #region gaps
        foreach (var gap in verdict.TrustGaps) Console.WriteLine($"{gap.Source}: {gap.Reason} {gap.Detail}");
        #endregion
    }

    #region server-lists
    /// <summary>Asks the route above about each signer. <c>ask</c> posts the JSON and returns the reply, or throws.</summary>
    public sealed class ServerLists(Func<string, Task<string>> ask) : ISignatureTrustProvider
    {
        public IReadOnlyList<ReadOnlyMemory<byte>> GetAnchors() => [];

        public async Task<SignatureTrustAnswer> TrustAnchorsAsync(SignatureTrustRequest request)
        {
            string question = JsonSerializer.Serialize(new
            {
                use = request.Use.ToString().ToLowerInvariant(),
                at = request.At,
                atKind = request.AtKind.ToString().ToLowerInvariant(),
                certificate = Convert.ToBase64String(request.Certificate.Span),
                candidates = request.Candidates.Select(der => Convert.ToBase64String(der.Span)),
            });

            // When this throws, the viewer counts it as a gap: the signer reads Unknown, not Untrusted.
            using var reply = JsonDocument.Parse(await ask(question));
            var answer = reply.RootElement;
            return new SignatureTrustAnswer([.. Items(answer, "anchors").Select(Anchor)])
            {
                Missing = [.. Items(answer, "missing").Select(gap =>
                    new SignatureTrustSourceGap(Source(gap.GetProperty("source")), Reason(Text(gap, "reason")), Text(gap, "detail")))],
                Candidates = [.. Items(answer, "candidates").Select(der => (ReadOnlyMemory<byte>)der.GetBytesFromBase64())],
                Restrictions = [.. Items(answer, "restrictions").Select(Anchor)],
            };
        }

        static SignatureTrustAnchor Anchor(JsonElement json) =>
            new(json.GetProperty("certificate").GetBytesFromBase64(),
                [.. Items(json, "uses").Select(use => Enum.Parse<SignatureTrustUse>(use.GetString()!, ignoreCase: true))],
                Source(json.GetProperty("source")))
            {
                // An empty list matches nothing, so a missing one has to stay null.
                Policies = json.TryGetProperty("policies", out _) ? [.. Items(json, "policies").Select(oid => oid.GetString()!)] : null,
                PoliciesOn = Text(json, "policiesOn") == "signer" ? SignaturePoliciesOn.Signer : SignaturePoliciesOn.Path,
                Periods = json.TryGetProperty("periods", out _)
                    ? [.. Items(json, "periods").Select(period => new SignatureTrustPeriod(Text(period, "from")!) { Until = Text(period, "until") })]
                    : null,
            };

        // The server checked who published the list. This app didn't, so PublisherChecked is false.
        static SignatureTrustSource Source(JsonElement json) => Text(json, "kind") switch
        {
            "eu-trusted-list" => new SignatureTrustSource.EuTrustedList(
                Text(json, "name")!, Text(json, "country")!, Text(json, "provider")!, Text(json, "service")!, Text(json, "serviceType")!,
                PublisherChecked: false, Text(json, "issuedAt")!, Text(json, "refreshedAt")!),
            "adobe-approved" => new SignatureTrustSource.AdobeApproved(
                Text(json, "name")!, PublisherChecked: false, Text(json, "issuedAt")!, Text(json, "refreshedAt")!),
            "adobe-eu" => new SignatureTrustSource.AdobeEu(
                Text(json, "name")!, Text(json, "country"), PublisherChecked: false, Text(json, "issuedAt")!, Text(json, "refreshedAt")!),
            _ => new SignatureTrustSource.TrustList(Text(json, "name")!, Text(json, "list") ?? Text(json, "name")!),
        };

        static SignatureTrustGapReason Reason(string? word) =>
            Enum.TryParse(word?.Replace("-", ""), ignoreCase: true, out SignatureTrustGapReason reason) ? reason : SignatureTrustGapReason.Other;

        static IEnumerable<JsonElement> Items(JsonElement json, string name) =>
            json.TryGetProperty(name, out var list) && list.ValueKind == JsonValueKind.Array ? list.EnumerateArray() : [];

        static string? Text(JsonElement json, string name) =>
            json.TryGetProperty(name, out var value) && value.ValueKind == JsonValueKind.String ? value.GetString() : null;
    }
    #endregion
}
