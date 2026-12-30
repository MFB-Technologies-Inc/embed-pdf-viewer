using System.Formats.Asn1;
using System.Security.Cryptography;
using System.Security.Cryptography.X509Certificates;
using EmbedPDF;

namespace DocsSamples;

public static class SignatureWorkflows
{
    public static async Task PrepareField(PdfViewer viewer, DocumentInfo document, PageRef page)
    {
        #region prepare-field
        using var form = await viewer.GetFormAsync(document);
        await form.RefreshAsync();

        if (await form.CanDesignAsync())
        {
            var field = await form.CreateAsync(
                new FormCreateFieldInput(FormFieldFamily.Signature, "approval", page, new PdfRect(300, 680, 200, 60)));
            Console.WriteLine($"{field.Name} is ready to sign");
        }
        #endregion
    }

    public static async Task<byte[]?> SignField(PdfViewer viewer, DocumentInfo document, string pfxPath, string pfxPassword, byte[] artwork)
    {
        #region sign
        using var signatures = await viewer.GetSignaturesAsync(document);
        await signatures.RefreshAsync();

        // The first field that is unsigned and yours to sign.
        FormFieldRef? field = null;
        foreach (var unsigned in await signatures.GetUnsignedFieldsAsync())
        {
            if (await signatures.CanSignAsync(unsigned.Field)) { field = unsigned.Field; break; }
        }
        if (field is null) return null;

        using var signer = X509CertificateSigner.FromPkcs12File(pfxPath, pfxPassword);
        var completion = await signatures.SignAsync(
            new SignatureSignInput(field)
            {
                Mark = new SignatureMark.Source(artwork),
                Signer = new SignatureSignerInput { Reason = "Approved", Location = "Amsterdam" },
            },
            signer);
        Console.WriteLine($"{completion.Status}: {completion.Signature.FieldName}");

        // An incremental save appends after the signed bytes and keeps them as they are.
        return await viewer.SaveAsync(document, SaveMode.Incremental);
        #endregion
    }

    public static async Task DrawMark(SignatureCapability signatures, FormFieldRef field, byte[] artwork)
    {
        #region draw-mark
        if (await signatures.CanFillAsync(field))
        {
            await signatures.FillAsync(field, new SignatureMark.Source(artwork));
        }

        // Takes the mark out again.
        await signatures.ClearFieldAsync(field);
        #endregion
    }

    public static async Task PlaceOnClick(FormCapability form, SignatureCapability signatures, PageRef page, PdfPoint point, Func<FormField, Task<byte[]?>> askForMark)
    {
        #region place-on-click
        await form.EnsureLoadedAsync(page);
        if (await form.GetWidgetAtAsync(page, point) is not { Field: { Detail: FormFieldDetail.Signature { Signed: false } } clicked }) return;
        if (!await signatures.CanFillAsync(clicked.FieldRef)) return; // locked, or someone else's

        if (await askForMark(clicked) is { } mark)
        {
            var result = await signatures.PlaceAsync(new SignatureMark.Source(mark), new SignaturePlaceTarget.Field(clicked.FieldRef));
            Console.WriteLine(result switch
            {
                SignaturePlaceResult.Signed => "Signed",
                SignaturePlaceResult.Filled => "Drawn in, not sealed",
                _ => "Your app decides: SignRequested was raised",
            });
        }
        #endregion
    }

    public static async Task SavedSignature(PdfViewer viewer, SignatureCapability signatures, FormFieldRef field, IReadOnlyList<IReadOnlyList<PdfPoint>> strokes)
    {
        #region saved-signature
        using var stamps = await viewer.GetStampsAsync();
        var library = await stamps.CreateLibraryAsync("Sample Signer", new StampCreateLibraryOptions { Kind = "signatures" });
        var asset = await stamps.CreateAssetAsync(new StampAddAssetInput
        {
            LibraryId = library,
            Name = "signature",
            Label = "Signature",
            Mark = new StampMark.Ink(strokes, Color: null, StrokeWidth: null),
        });

        await signatures.FillAsync(field, new SignatureMark.Asset(asset));
        #endregion
    }

    public static async Task Certify(SignatureCapability signatures, FormFieldRef field, ISignatureSigner signer)
    {
        #region certify
        await signatures.RefreshAsync(); // until the signatures have loaded, the count below is 0
        await signatures.UpdateSettingsAsync(new SignatureSettingsPatch { AllowCertify = true });

        // Only the first signature can certify. CanCertifyAsync doesn't check that part.
        if (await signatures.CanCertifyAsync() && (await signatures.GetSignaturesAsync()).Count == 0)
        {
            await signatures.SignAsync(new SignatureSignInput(field) { Certify = 2 }, signer);
        }
        #endregion
    }

    public static async Task InvisibleSeal(SignatureCapability signatures, ISignatureSigner companySigner)
    {
        #region invisible-seal
        // No field. Certify a file before you send it, or leave Certify out for an ordinary seal.
        var seal = await signatures.SignAsync(new SignatureSignInput() { Certify = 2 }, companySigner);
        Console.WriteLine($"sealed in {seal.Signature.FieldName}");
        #endregion
    }

    #region claims
    /// <summary>What this person states inside each signature. Read once per signing, on the viewer's own thread.</summary>
    public sealed class SignerClaims(string email, ReadOnlyMemory<byte> recordFingerprint) : ISignatureClaimsProvider
    {
        public IReadOnlyList<SignatureClaimedAttribute> GetClaimedAttributes() =>
        [
            SignatureClaimedAttribute.EmailAddress(email),
            // A kind of your own, under an identifier your organization owns.
            SignatureClaimedAttribute.Bytes("2.999.1", recordFingerprint),
        ];
    }
    #endregion

    public static async Task SignWithClaims(SignatureCapability signatures, FormFieldRef field, ISignatureSigner signer, SignerClaims claims)
    {
        #region sign-with-claims
        await signatures.SignAsync(new SignatureSignInput(field) { Claims = claims }, signer);
        #endregion
    }

    public static void ReadClaims(SignatureVerdict verdict)
    {
        #region read-claims
        if (verdict.ClaimedAttributesProblem is { } problem) Console.WriteLine($"The stated facts can't be read: {problem}");
        foreach (var claim in verdict.ClaimedAttributes)
        {
            var what = claim.Oid == SignatureClaimedAttribute.EmailAddressOid ? "Email" : claim.Oid;
            var value = claim.ReadText() ?? (claim.ReadBytes() is { } bytes ? Convert.ToHexString(bytes.Span) : "something else");
            Console.WriteLine($"{what}: {value} (the signer says so, not verified)");
        }
        #endregion
    }

    public enum SignChoice { Cancel, DrawOnly, Sign, Certify }

    public static async Task AskFirst(SignatureCapability signatures, ISignatureSigner signer, Func<FormFieldRef, Task<SignChoice>> askHow, CancellationToken stop)
    {
        #region ask-first
        await foreach (var change in signatures.ObserveEvents(stop))
        {
            if (change is not SignatureEvent.SignRequested(var field, var mark)) continue;
            try
            {
                switch (await askHow(field))
                {
                    case SignChoice.Sign:
                        await signatures.SignAsync(new SignatureSignInput(field) { Mark = mark }, signer);
                        break;
                    case SignChoice.Certify: // offer it only while CanCertifyAsync is true
                        await signatures.SignAsync(new SignatureSignInput(field) { Mark = mark, Certify = 2 }, signer);
                        break;
                    case SignChoice.DrawOnly:
                        await signatures.FillAsync(field, mark);
                        break;
                }
            }
            catch (PdfException error)
            {
                Console.WriteLine($"Nothing was signed: {error.Detail}"); // and go on listening
            }
        }
        #endregion
    }

    public static async Task Lock(SignatureCapability signatures, FormFieldRef field, ISignatureSigner signer)
    {
        #region lock
        await signatures.SignAsync(
            new SignatureSignInput(field)
            {
                // A name covers the fields below it: "invoice" also locks invoice.total.
                Lock = new SignatureFieldLock(SignatureFieldLockAction.Include, ["invoice"]),
            },
            signer);
        #endregion
    }

    public static async Task<byte[]?> Finish(PdfViewer viewer, DocumentInfo document, FormCapability form, SignatureCapability signatures, ISignatureSigner signer, Func<Task<bool>> askConsent, Action<bool> setBusy)
    {
        #region finish
        await signatures.RefreshAsync();
        if (!await signatures.CanFinishAsync() || !await askConsent()) return null;

        setBusy(true);
        try
        {
            switch (await signatures.FinishAsync(new SignatureFinishOptions(), signer))
            {
                case SignatureFinishResult.Signed signed:
                    Console.WriteLine($"Signed {signed.Result.Signature.FieldName}");
                    return await viewer.SaveAsync(document, SaveMode.Incremental);

                case SignatureFinishResult.Incomplete incomplete:
                    // Nothing was signed.
                    foreach (var missing in incomplete.Missing) Console.WriteLine($"{missing.Name} is empty");
                    foreach (var invalid in incomplete.Invalid) Console.WriteLine($"{invalid.Field.Name}: {invalid.Message ?? "not accepted"}");

                    // Take the signer to the first problem.
                    var first = incomplete.Missing.Concat(incomplete.Invalid.Select(value => value.Field)).First();
                    await form.FocusAsync(first.FieldRef);
                    return null;

                default:
                    return null;
            }
        }
        finally
        {
            setBusy(false);
        }
        #endregion
    }

    public static async Task PlaceSignerFields(PdfViewer viewer, DocumentInfo document, PageRef page)
    {
        #region signer-fields
        using var form = await viewer.GetFormAsync(document);
        await form.RefreshAsync();

        var top = 600.0;
        foreach (var group in new[] { "buyer", "seller" })
        {
            await form.CreateAsync(new FormCreateFieldInput(FormFieldFamily.Text, $"{group}.name", page, new PdfRect(72, top, 180, 24)) { GroupId = group, Purpose = "name" });
            await form.CreateAsync(new FormCreateFieldInput(FormFieldFamily.Signature, $"{group}.signature", page, new PdfRect(300, top, 200, 48)) { GroupId = group });
            top += 72;
        }
        #endregion
    }

    public static IReadOnlyList<string> SenderScope()
    {
        #region sender-scope
        string[] scope =
        [
            "doc.open", "doc.render", "doc.download",
            "doc.annotate.modify", // to move and restyle the boxes
            "doc.forms.modify",
            "fields:set-group:group=buyer", "fields:set-group:group=seller",
            "fields:set-group:all", // only when some fields are for anyone
        ];
        #endregion
        return scope;
    }

    public static async Task<PdfViewer> OpenForSigner(string userId, string displayName, string group, ISignatureSigner signer)
    {
        #region signer-viewer
        // Take the group and the identity from your server's session for this person.
        var viewer = await PdfViewer.CreateAsync(new PdfViewerOptionsBuilder()
            // doc.annotate.read shows the notes and stamps on the pages they sign.
            .Scope(["doc.open", "doc.render", "doc.annotate.read", "doc.download", $"fields:fill:group={group}", $"fields:sign:group={group}"])
            .Identity(new SyncIdentity(userId) { DisplayName = displayName, GroupId = group })
            .Interaction()
            .Form(new FormConfig())
            .Signature(new SignatureConfig { Mode = SignatureMode.Finish })
            .Build());
        viewer.SetSigner(signer);
        #endregion
        return viewer;
    }

    /// <summary>One person's turn: the group whose fields are theirs, their key, and the artwork they drew.</summary>
    public sealed record Turn(string UserId, string Name, string Group, ISignatureSigner Signer, byte[] Artwork);

    public static async Task<byte[]> SignInOrder(byte[] file, IReadOnlyList<Turn> turns, IEnumerable<X509Certificate2> trusted, IReadOnlyDictionary<string, X509Certificate2> expected)
    {
        #region whole-flow
        foreach (var turn in turns)
        {
            // OpenForSigner is the sample above.
            await using var viewer = await OpenForSigner(turn.UserId, turn.Name, turn.Group, turn.Signer);
            var document = await viewer.OpenAsync(file);
            using var form = await viewer.GetFormAsync(document);
            using var signatures = await viewer.GetSignaturesAsync(document);
            await form.RefreshAsync();
            await signatures.RefreshAsync();
            await form.PrefillAsync(); // the name, from the identity

            // In an app, the signer fills in their fields and draws the mark here.
            foreach (var open in await signatures.GetUnsignedFieldsAsync())
            {
                if (await signatures.CanSignAsync(open.Field)) await signatures.FillAsync(open.Field, new SignatureMark.Source(turn.Artwork));
            }

            if (await signatures.FinishAsync() is not SignatureFinishResult.Signed) throw new InvalidOperationException($"{turn.Group} isn't complete");
            file = await viewer.SaveAsync(document, SaveMode.Incremental); // the next person opens this
        }

        await using var checker = await PdfViewer.CreateAsync(new PdfViewerOptionsBuilder()
            .Interaction()
            .Form(new FormConfig())
            .Signature(new SignatureConfig())
            .Build());
        checker.SetTrust(TrustAnchors.FromCertificates(trusted));
        var signed = await checker.OpenAsync(file);
        using var check = await checker.GetSignaturesAsync(signed);
        await check.RefreshAsync();
        var verdicts = await check.ValidateAsync();
        foreach (var turn in turns)
        {
            var verdict = verdicts.FirstOrDefault(each => each.Signature.FieldName == $"{turn.Group}.signature");

            // Valid alone says that you trust the signer, not that it's the right one. So compare the certificate.
            var theirs = verdict is { Summary: SignatureSummary.Valid, PersistedSummary: SignatureSummary.Valid, Path: [var own, ..] }
                && own.Span.SequenceEqual(expected[turn.Group].RawData);
            if (!theirs) throw new InvalidOperationException($"{turn.Group}.signature has no valid signature by the person expected there");
        }
        #endregion
        return file;
    }

    #region remote-signer
    /// <summary>Signs with a key a service holds. The service gets a SHA-256 hash and answers the bare signature.</summary>
    public sealed class RemoteKeySigner(
        IReadOnlyList<ReadOnlyMemory<byte>> certificateChain,
        SignatureKeyAlgorithm algorithm,
        Func<byte[], Task<byte[]>> signHash) : ISignatureSigner
    {
        // DER, the signer's own certificate first. Fetch it before you build the signer:
        // the viewer reads this on its kernel thread.
        public IReadOnlyList<ReadOnlyMemory<byte>> GetCertificateChain() => certificateChain;

        public SignatureKeyAlgorithm Algorithm => algorithm;

        public SignatureDigest Digest => SignatureDigest.Sha256;

        public async Task<ReadOnlyMemory<byte>> SignAsync(ReadOnlyMemory<byte> message) =>
            await signHash(SHA256.HashData(message.Span));
    }
    #endregion

    #region ecdsa-raw
    /// <summary>An ECDSA signature as r || s, from the DER most services answer. P-256 takes 32 bytes a number.</summary>
    public static byte[] EcdsaRawFromDer(byte[] der, int bytesPerNumber = 32)
    {
        var sequence = new AsnReader(der, AsnEncodingRules.DER).ReadSequence();
        var raw = new byte[bytesPerNumber * 2];
        foreach (var offset in new[] { 0, bytesPerNumber })
        {
            var number = sequence.ReadInteger().ToByteArray(isUnsigned: true, isBigEndian: true);
            number.CopyTo(raw, offset + bytesPerNumber - number.Length);
        }
        return raw;
    }
    #endregion

    public static async Task TwoSteps(SignatureCapability signatures, FormFieldRef field, Func<ReadOnlyMemory<byte>, string, Task<byte[]>> signDigest)
    {
        #region two-steps
        var prepared = await signatures.PrepareSignatureAsync(new SignaturePrepareInput(field)
        {
            Signer = new SignatureSignerInput { Name = "Sample Signer", Reason = "Approved" },
            ContentsSizeBytes = 16384,
        });

        try
        {
            // The service answers a detached CMS over the digest. It may take minutes.
            byte[] cms = await signDigest(prepared.Digest, prepared.Algorithm);
            await signatures.CompleteSignatureAsync(prepared.SigningId, cms);
        }
        catch
        {
            // The document stays read-only until the signing is completed or given up.
            await signatures.CancelPendingAsync();
            throw;
        }
        #endregion
    }

    public static async Task<PdfViewer> Timestamps(ISignatureSigner signer, ReadOnlyMemory<byte> companyRoot, ReadOnlyMemory<byte> authorityRoot, string sessionToken)
    {
        #region timestamps
        var viewer = await PdfViewer.CreateAsync(new PdfViewerOptionsBuilder()
            .Interaction()
            .Form(new FormConfig())
            .Signature(new SignatureConfig
            {
                // A route on your own server, and the person's own sign-in: never the authority's API key.
                TimestampAuthority = new SignatureTimestampAuthority("https://api.example.com/timestamp")
                {
                    Headers = [new SignatureTransportHeader("Authorization", $"Bearer {sessionToken}")],
                },
            })
            .Build());
        viewer.SetSigner(signer);

        // Without a transport every request fails, and so does every signing.
        viewer.SetSignatureTransport(new HttpClientSignatureTransport());

        viewer.SetTrust(SignatureTrustPort.TrustedCertificates([
            new SignatureTrustedCertificate(companyRoot) { Uses = [SignatureTrustUse.Signatures, SignatureTrustUse.Certification] },
            new SignatureTrustedCertificate(authorityRoot) { Uses = [SignatureTrustUse.Timestamps] },
        ]));
        #endregion
        return viewer;
    }

    public static async Task LongTerm(SignatureCapability signatures, FormFieldRef field)
    {
        #region long-term
        var verdict = await signatures.ValidateFieldAsync(field);
        if (!verdict.LongTerm.Enabled && await signatures.CanAddValidationInfoAsync())
        {
            try
            {
                var stored = await signatures.AddValidationInfoAsync(field);
                Console.WriteLine($"Stored {stored.Added.OcspResponses} OCSP responses and {stored.Added.Crls} CRLs");
            }
            catch (PdfException error)
            {
                // Offer to try again. With DocumentTimestamp on, the answers may be stored and only the timestamp missing.
                Console.WriteLine(error.Detail);
            }
        }
        #endregion
    }

    public static async Task Protection(SignatureCapability signatures, FormCapability form)
    {
        #region protection
        await signatures.RefreshAsync();
        if (await signatures.GetProtectionAsync() is { Enforced: { } level } protection)
        {
            var source = protection.Certification is { } certification ? $"Certified at level {certification.Permission}" : "Limited by a signature's lock";
            Console.WriteLine($"{source}: changes allowed up to {level}");
        }

        foreach (var field in await form.GetFieldsAsync())
        {
            if (field.LockedBy is { } locked) Console.WriteLine($"{field.Name} is locked by signature {locked.SignatureIndex}");
        }
        #endregion
    }

    public static async Task WarnBeforeSaving(SignatureCapability signatures, Action<bool> showWarning, CancellationToken stop)
    {
        #region warn-before-save
        void Show(IReadOnlyList<SignatureVerdict> verdicts) => showWarning(verdicts.Any(verdict => verdict.InvalidationPredicted));

        // Subscribed before the first look, so no check falls between the two.
        var events = signatures.ObserveEvents(stop);
        if (await signatures.GetVerdictsAsync(stop) is { } current) Show(current); // null until the first check
        await foreach (var change in events)
        {
            // Comes after every check that finishes: when an edit would break a signature, and when an undo has repaired it.
            if (change is SignatureEvent.Validated validated) Show(validated.Verdicts);
        }
        #endregion
    }

    public static async Task ReadVerdicts(SignatureCapability signatures)
    {
        #region read-verdicts
        await signatures.RefreshAsync();
        foreach (var verdict in await signatures.ValidateAsync())
        {
            // "Signed by" only when both the file as opened and the file a save would write are valid.
            var valid = verdict.Summary == SignatureSummary.Valid && verdict.PersistedSummary == SignatureSummary.Valid;
            var who = $"{(valid ? "Signed by" : "Certificate holder")}: {verdict.SignerName ?? "unknown"}";

            var state = verdict.ShownSummary switch
            {
                _ when verdict.InvalidationPredicted => "invalid once saved",
                SignatureSummary.Valid => "valid",
                SignatureSummary.ValidUntrusted when verdict.Trust == SignatureTrustStatus.Untrusted => "intact, signer not trusted",
                SignatureSummary.ValidUntrusted => "intact, signer not checked",
                SignatureSummary.Invalid => "invalid",
                _ => "couldn't be checked",
            };

            // A trusted timestamp proves the time. The signer's own clock proves nothing.
            var when = verdict.Timestamp is { Summary: SignatureSummary.Valid } stamp
                ? $"{stamp.StampedAt}, confirmed by {stamp.AuthorityName}"
                : $"{verdict.Signature.Signer.SignedAt ?? "no time given"}, by the signer's clock";

            Console.WriteLine($"{verdict.Signature.FieldName}: {who} ({state}), {when}");
        }
        #endregion
    }

    public static async Task WhoSigned(SignatureCapability signatures)
    {
        #region who-signed
        await signatures.RefreshAsync();
        foreach (var verdict in await signatures.ValidateAsync())
        {
            // A changed file can still have a trusted path, and a document timestamp has its authority's.
            if (verdict.Signature.Kind != SignatureKind.Signature || verdict.Summary != SignatureSummary.Valid) continue;
            if (verdict.Path is not [var signer, ..]) continue;

            using var certificate = X509CertificateLoader.LoadCertificate(signer.Span);
            foreach (var part in certificate.SubjectName.EnumerateRelativeDistinguishedNames())
            {
                if (part.HasMultipleElements) continue;
                switch (part.GetSingleElementType().Value)
                {
                    case "2.5.4.10": Console.WriteLine($"Organization: {part.GetSingleElementValue()}"); break;
                    case "2.5.4.6": Console.WriteLine($"Country: {part.GetSingleElementValue()}"); break;
                }
            }

            // Empty when the certificate has no address.
            Console.WriteLine($"Email: {certificate.GetNameInfo(X509NameType.EmailName, forIssuer: false)}");
        }
        #endregion
    }

    public static async Task DocumentLine(SignatureCapability signatures, CancellationToken stop)
    {
        #region document-line
        await foreach (var change in signatures.ObserveEvents(stop))
        {
            switch (change)
            {
                case SignatureEvent.Validated { DocumentVerdict: { } verdict }:
                    // ShownSummary alone still reads as the opened file does when a save would break it.
                    var line = verdict.InvalidationPredicted ? "Invalid once saved" : verdict.ShownSummary.ToString();
                    Console.WriteLine($"{line}, decided by {verdict.DecidedBy.Signature.FieldName}");
                    if (!verdict.Coverage.Complete) Console.WriteLine("Something was added after the last signature.");
                    break;
                case SignatureEvent.InvalidationPredicted predicted:
                    Console.WriteLine($"Saving this change breaks a signature: {predicted.Detail}");
                    break;
            }
        }
        #endregion
    }

    public static async Task WhatChanged(SignatureCapability signatures)
    {
        #region what-changed
        await signatures.RefreshAsync();
        foreach (var signature in await signatures.GetSignaturesAsync())
        {
            var changes = await signatures.AnalyzeChangesAsync(signature.Index);
            Console.WriteLine($"{signature.FieldName}: {changes.Verdict}, {changes.LaterRevisions} later revisions");
            if (changes.Primary is { } finding) Console.WriteLine($"  {finding.Rule}: {finding.Detail}");

            if (await signatures.CanReadRevisionAsync())
            {
                // The file exactly as this signature sealed it, a complete PDF.
                ReadOnlyMemory<byte> sealedPdf = await signatures.ReadRevisionAsync(signature.Field);
                Console.WriteLine($"  sealed {sealedPdf.Length} bytes");
            }
        }
        #endregion
    }

    /// <summary>One certificate your server read from a trust list.</summary>
    public sealed record ListedCertificate(byte[] Der, string ServiceName, IReadOnlyList<SignatureTrustUse> Uses);

    public static void TrustFromServer(PdfViewer viewer, IEnumerable<byte[]> ourRoots, IEnumerable<ListedCertificate> fromServer)
    {
        #region trust-from-server
        var port = SignatureTrustPort.Combine([
            SignatureTrustPort.TrustedCertificates(ourRoots.Select(der => new SignatureTrustedCertificate(der) { Name = "Our root" })),
            SignatureTrustPort.TrustedCertificates(fromServer.Select(entry => new SignatureTrustedCertificate(entry.Der)
            {
                Name = entry.ServiceName,
                Uses = entry.Uses,
            })),
        ]);
        viewer.SetTrust(port);
        #endregion
    }

    public static void TrustOneSeal(PdfViewer viewer, byte[] sealIssuer, byte[] sealCertificate)
    {
        #region trust-one-seal
        viewer.SetTrust(SignatureTrustPort.TrustedCertificates([
            new SignatureTrustedCertificate(sealIssuer) { Signers = [sealCertificate], Name = "Our seal" },
        ]));
        #endregion
    }

    #region trust-provider
    public sealed record ListedService(
        byte[] Der, string Name, string List, IReadOnlyList<SignatureTrustUse> Uses, IReadOnlyList<SignatureTrustPeriod> Periods);

    /// <summary>The services that could vouch, and the lists that could have but are past their next update.</summary>
    public sealed record ServerAnswer(IReadOnlyList<ListedService> Services, IReadOnlyList<string> OutOfDateLists);

    /// <summary>Asks your server which certificates could vouch for a signer.</summary>
    public sealed class ServerTrust(Func<SignatureTrustRequest, Task<ServerAnswer>> lookUp) : ISignatureTrustProvider
    {
        // Nothing is trusted without asking the server.
        public IReadOnlyList<ReadOnlyMemory<byte>> GetAnchors() => [];

        public async Task<SignatureTrustAnswer> TrustAnchorsAsync(SignatureTrustRequest request)
        {
            // A throw here becomes one of the verdict's TrustGaps. The check goes on.
            var answer = await lookUp(request);
            return new SignatureTrustAnswer([.. answer.Services.Select(service =>
                new SignatureTrustAnchor(service.Der, service.Uses, new SignatureTrustSource.TrustList(service.Name, service.List))
                {
                    Periods = service.Periods,
                })])
            {
                Missing = [.. answer.OutOfDateLists.Select(list => new SignatureTrustSourceGap(
                    new SignatureTrustSource.TrustList(list, list), SignatureTrustGapReason.OutOfDate, "past its next update"))],
            };
        }
    }
    #endregion

    public static async Task Errors(SignatureCapability signatures, FormFieldRef field, ISignatureSigner signer)
    {
        #region errors
        try
        {
            await signatures.SignAsync(new SignatureSignInput(field), signer);
        }
        catch (PdfException error) when (error.Code == PdfErrorCode.PermissionDenied)
        {
            Console.WriteLine("This field isn't yours to sign, or the document no longer allows it.");
        }
        catch (PdfException error) when (error.Code == PdfErrorCode.OperationCancelled)
        {
            Console.WriteLine("The signer cancelled. Nothing was signed.");
        }
        catch (PdfException error)
        {
            Console.WriteLine($"Nothing was signed: {error.Detail}");
        }
        #endregion
    }

    #region personal-signer
    /// <summary>The person's own key: made the first time, and the same one from then on.</summary>
    static X509CertificateSigner PersonalSigner(string path, string password, string displayName)
    {
        if (!File.Exists(path))
        {
            var name = new X500DistinguishedNameBuilder();
            name.AddCommonName(displayName);
            using var key = ECDsa.Create(ECCurve.NamedCurves.nistP256);
            var request = new CertificateRequest(name.Build(), key, HashAlgorithmName.SHA256);
            request.CertificateExtensions.Add(new X509KeyUsageExtension(X509KeyUsageFlags.DigitalSignature | X509KeyUsageFlags.NonRepudiation, critical: true));
            using var certificate = request.CreateSelfSigned(DateTimeOffset.UtcNow.AddMinutes(-5), DateTimeOffset.UtcNow.AddYears(10));
            var bytes = certificate.ExportPkcs12(Pkcs12ExportPbeParameters.Pbes2Aes256Sha256, password);

            // Only this user may read the file. On Windows, the folder decides that.
            var options = new FileStreamOptions { Mode = FileMode.CreateNew, Access = FileAccess.Write };
            if (!OperatingSystem.IsWindows()) options.UnixCreateMode = UnixFileMode.UserRead | UnixFileMode.UserWrite;

            // Written whole under another name first: a half-written file at path would block every later start.
            var partial = path + ".partial";
            File.Delete(partial);
            using (var file = new FileStream(partial, options))
            {
                file.Write(bytes);
                file.Flush(flushToDisk: true);
            }
            File.Move(partial, path);
        }
        return X509CertificateSigner.FromPkcs12File(path, password);
    }
    #endregion

    public static void UsePersonalSigner(PdfViewer viewer, string path, string password, string displayName) =>
        viewer.SetSigner(PersonalSigner(path, password, displayName));

    public static X509CertificateSigner TestSigner()
    {
        #region test-signer
        using var key = RSA.Create(2048);
        var request = new CertificateRequest("CN=Test Signer", key, HashAlgorithmName.SHA256, RSASignaturePadding.Pkcs1);
        request.CertificateExtensions.Add(new X509KeyUsageExtension(X509KeyUsageFlags.DigitalSignature | X509KeyUsageFlags.NonRepudiation, critical: true));
        var certificate = request.CreateSelfSigned(DateTimeOffset.UtcNow.AddDays(-1), DateTimeOffset.UtcNow.AddYears(1));

        // It signed itself, so trust it as it is: TrustAnchors.FromCertificates([certificate]).
        return new X509CertificateSigner(certificate);
        #endregion
    }
}
