using Xunit;

namespace EmbedPDF.Viewer.Tests;

/// <summary>
/// The port of SignatureTests.swift, with the signature cases of
/// PluginSettingsTests.swift, SignatureTransportTests.swift and
/// IntegerSurfaceTests.swift.
/// </summary>
public sealed class SignatureTests
{
    static readonly CancellationToken Cancelled = new(true);

    internal static async Task<(PdfViewer Viewer, DocumentInfo Document, SignatureCapability Signatures)> Opened(
        string fixture, bool signer = true, SignatureConfig? config = null)
    {
        var viewer = await PdfViewer.CreateAsync(new PdfViewerOptions
        {
            Interaction = true, Annotation = "", Form = new FormConfig(), Signature = config ?? new SignatureConfig(),
        });
        if (signer) viewer.SetSigner(TestKeys.Signer());
        var document = await viewer.OpenAsync(Fixture.Data(fixture));
        var signatures = await viewer.GetSignaturesAsync(document);
        await signatures.RefreshAsync();
        return (viewer, document, signatures);
    }

    internal static async Task<FormFieldRef> UnsignedField(SignatureCapability signatures) => (await signatures.GetUnsignedFieldsAsync())[0].Field;

    internal static SignatureMark Artwork() => new SignatureMark.Source(Fixture.Data("signature_artwork"));

    /// <summary>The artwork is the appearance the engine draws; a signing without one is refused.</summary>
    internal static SignatureSignInput SignInput(FormFieldRef field) => new(field) { Mark = Artwork() };

    /// <summary>A signer whose prompt the user cancelled.</summary>
    sealed class CancellingSigner : ISignatureSigner
    {
        public IReadOnlyList<ReadOnlyMemory<byte>> GetCertificateChain() => TestKeys.Signer().GetCertificateChain();
        public SignatureKeyAlgorithm Algorithm => SignatureKeyAlgorithm.RsaPkcs1;
        public SignatureDigest Digest => SignatureDigest.Sha256;
        public Task<ReadOnlyMemory<byte>> SignAsync(ReadOnlyMemory<byte> message) =>
            Task.FromException<ReadOnlyMemory<byte>>(new PdfException("UserCancelled", PdfErrorCode.OperationCancelled, "the user cancelled"));
    }

    /// <summary>A signer that holds each signing, as a prompt waiting on the user does, until the test answers it.</summary>
    sealed class HeldSigner(ISignatureSigner signer) : ISignatureSigner
    {
        public readonly TaskCompletionSource<ReadOnlyMemory<byte>> Message = new(TaskCreationOptions.RunContinuationsAsynchronously);
        public readonly TaskCompletionSource<ReadOnlyMemory<byte>> Answer = new(TaskCreationOptions.RunContinuationsAsynchronously);
        public IReadOnlyList<ReadOnlyMemory<byte>> GetCertificateChain() => signer.GetCertificateChain();
        public SignatureKeyAlgorithm Algorithm => signer.Algorithm;
        public SignatureDigest Digest => signer.Digest;
        public Task<ReadOnlyMemory<byte>> SignAsync(ReadOnlyMemory<byte> message)
        {
            Message.TrySetResult(message.ToArray());
            return Answer.Task;
        }
    }

    /// <summary>A signer whose chain throws, or which disposes its viewer there.</summary>
    sealed class ChainSigner(Func<IReadOnlyList<ReadOnlyMemory<byte>>> chain) : ISignatureSigner
    {
        public IReadOnlyList<ReadOnlyMemory<byte>> GetCertificateChain() => chain();
        public SignatureKeyAlgorithm Algorithm => SignatureKeyAlgorithm.RsaPkcs1;
        public SignatureDigest Digest => SignatureDigest.Sha256;
        public Task<ReadOnlyMemory<byte>> SignAsync(ReadOnlyMemory<byte> message) => TestKeys.Signer().SignAsync(message);
    }

    /// <summary>
    /// Holds the kernel thread, where a call that names a signer asks for
    /// its chain, from <see cref="Holding"/> until <see cref="Release"/>.
    /// </summary>
    sealed class KernelHold : IDisposable
    {
        public readonly TaskCompletionSource Holding = new(TaskCreationOptions.RunContinuationsAsynchronously);
        readonly TaskCompletionSource released = new();

        public IReadOnlyList<ReadOnlyMemory<byte>> Chain()
        {
            Holding.TrySetResult();
            released.Task.Wait();
            return TestKeys.Signer().GetCertificateChain();
        }

        public void Release() => released.TrySetResult();

        public void Dispose() => Release();
    }

    sealed class NullTaskSigner : ISignatureSigner
    {
        public IReadOnlyList<ReadOnlyMemory<byte>> GetCertificateChain() => TestKeys.Signer().GetCertificateChain();
        public SignatureKeyAlgorithm Algorithm => SignatureKeyAlgorithm.RsaPkcs1;
        public SignatureDigest Digest => SignatureDigest.Sha256;
        public Task<ReadOnlyMemory<byte>> SignAsync(ReadOnlyMemory<byte> message) => null!;
    }

    sealed class PemTrust : ISignatureTrust
    {
        public IReadOnlyList<ReadOnlyMemory<byte>> GetAnchors() => [TestKeys.Certificate().RawData];
    }

    [Fact]
    public async Task TwoApprovalsAreListed()
    {
        var (viewer, _, signatures) = await Opened("signed_two_approvals");
        await using var _v = viewer;
        Assert.Equal(2, (await signatures.GetSignaturesAsync()).Count);
        Assert.Equal(SignatureModificationLevel.Annotate, (await signatures.GetProtectionAsync())?.Judged);
        Assert.Equal(3, (await signatures.GetSnapshotAsync())?.Revisions.Count);
    }

    [Fact]
    public async Task ACertificationIsNamed()
    {
        var (viewer, _, signatures) = await Opened("signed_certified");
        await using var _v = viewer;
        Assert.Equal(2, (await signatures.GetProtectionAsync())?.Certification?.Permission);
    }

    [Fact]
    public async Task AFieldSignsAndValidatesUntrusted()
    {
        var (viewer, _, signatures) = await Opened("unsigned_sigfield");
        await using var _v = viewer;
        var field = await UnsignedField(signatures);
        var done = await signatures.SignAsync(SignInput(field));
        Assert.True(done.Signature.Signed);
        Assert.Equal(SignatureCompletionStatus.Completed, done.Status);
        var verdict = await signatures.ValidateFieldAsync(field);
        Assert.Equal(SignatureIntegrity.Valid, verdict.Integrity);
        Assert.Equal(SignatureSummary.ValidUntrusted, verdict.Summary);
    }

    [Fact]
    public async Task WithoutAnchorsASignatureIsValidUntrusted()
    {
        var (viewer, _, signatures) = await Opened("signed_two_approvals");
        await using var _v = viewer;
        var verdicts = await signatures.ValidateAsync();
        Assert.NotEmpty(verdicts);
        Assert.All(verdicts, v => Assert.NotEqual(SignatureSummary.Valid, v.Summary));
    }

    [Fact]
    public async Task TheTestCertificateAsAnAnchorIsTrusted()
    {
        var (viewer, _, signatures) = await Opened("unsigned_sigfield");
        await using var _v = viewer;
        viewer.SetTrust(new PemTrust());
        var field = await UnsignedField(signatures);
        await signatures.SignAsync(SignInput(field));
        var verdict = await signatures.ValidateFieldAsync(field);
        Assert.Equal(SignatureTrustStatus.Trusted, verdict.Trust);
        Assert.Equal(SignatureSummary.Valid, verdict.Summary);
    }

    /// <summary>
    /// Finish (D-2): with no mark drawn the field is missing and nothing is
    /// signed; with a mark drawn the same call seals it, and CanFinishAsync
    /// goes from true to false.
    /// </summary>
    [Fact]
    public async Task FinishListsAMarklessFieldThenSealsIt()
    {
        var (viewer, _, signatures) = await Opened("unsigned_sigfield");
        await using var _v = viewer;
        Assert.True(await signatures.CanFinishAsync());
        var field = await UnsignedField(signatures);
        var incomplete = Assert.IsType<SignatureFinishResult.Incomplete>(await signatures.FinishAsync());
        Assert.Equal(new[] { field }, incomplete.Missing.Select(f => f.FieldRef));
        Assert.Empty(incomplete.Invalid);
        Assert.Null(await signatures.GetPendingAsync());
        Assert.All(await signatures.GetSignaturesAsync(), s => Assert.False(s.Signed));
        await signatures.FillAsync(field, Artwork());
        var signed = Assert.IsType<SignatureFinishResult.Signed>(await signatures.FinishAsync());
        Assert.Equal(field, signed.Field);
        Assert.True(signed.Result.Signature.Signed);
        Assert.False(await signatures.CanFinishAsync());
    }

    /// <summary>Without a key, FinishAsync throws before it writes anything.</summary>
    [Fact]
    public async Task FinishWithoutAKeyThrowsInvalidInput()
    {
        var (viewer, _, signatures) = await Opened("unsigned_sigfield", signer: false);
        await using var _v = viewer;
        var field = await UnsignedField(signatures);
        await signatures.FillAsync(field, Artwork());
        var error = await Assert.ThrowsAsync<PdfException>(() => signatures.FinishAsync(new SignatureFinishOptions { Field = field }));
        Assert.Equal(PdfErrorCode.InvalidInput, error.Code);
        Assert.All(await signatures.GetSignaturesAsync(), s => Assert.False(s.Signed));
    }

    /// <summary>
    /// A finish cancelled while the signer is held, as a PIN prompt holds
    /// it, throws <see cref="OperationCanceledException"/> and seals nothing,
    /// even when the signer answers after the cancel.
    /// </summary>
    [Fact]
    public async Task AFinishCancelledWhileTheSignerIsHeldSealsNothing()
    {
        var (viewer, _, signatures) = await Opened("unsigned_sigfield", signer: false);
        await using var _v = viewer;
        var held = new HeldSigner(TestKeys.Signer());
        viewer.SetSigner(held);
        var field = await UnsignedField(signatures);
        await signatures.FillAsync(field, Artwork());
        using var cancel = new CancellationTokenSource();
        var finishing = signatures.FinishAsync(null, null, cancel.Token);
        var message = await held.Message.Task.WaitAsync(TimeSpan.FromSeconds(10));
        await cancel.CancelAsync();
        held.Answer.SetResult(await TestKeys.Signer().SignAsync(message));
        await Assert.ThrowsAnyAsync<OperationCanceledException>(() => finishing);
        await signatures.RefreshAsync();
        Assert.All(await signatures.GetSignaturesAsync(), s => Assert.False(s.Signed));
        Assert.Null(await signatures.GetPendingAsync());
        Assert.True(await signatures.CanFinishAsync());
    }

    /// <summary>
    /// A fill that has started and is cancelled before it writes draws
    /// nothing, and the field can be filled afterwards. A signing queued
    /// behind the fill holds the kernel thread while the fill is cancelled.
    /// </summary>
    [Fact]
    public async Task AFillCancelledWhileTheKernelIsHeldDrawsNothing()
    {
        var (viewer, _, signatures) = await Opened("unsigned_sigfield");
        await using var _v = viewer;
        using var first = new KernelHold();
        using var second = new KernelHold();
        var field = await UnsignedField(signatures);
        // No field has this name, so neither signing writes anything.
        var nowhere = new SignatureSignInput(new FormFieldRef.Fqn("no such field"));
        using var cancel = new CancellationTokenSource();
        var ahead = signatures.SignAsync(nowhere, new ChainSigner(first.Chain));
        await first.Holding.Task.WaitAsync(TimeSpan.FromSeconds(10));
        // The waits keep the calls in this order in the kernel's queue.
        var filling = signatures.FillAsync(field, Artwork(), cancel.Token);
        await Task.Delay(200);
        var behind = signatures.SignAsync(nowhere, new ChainSigner(second.Chain));
        await Task.Delay(200);
        first.Release();
        await second.Holding.Task.WaitAsync(TimeSpan.FromSeconds(10));
        await cancel.CancelAsync();
        second.Release();
        await Assert.ThrowsAnyAsync<OperationCanceledException>(() => filling);
        await Assert.ThrowsAsync<PdfException>(() => ahead);
        await Assert.ThrowsAsync<PdfException>(() => behind);
        // A finish lists a field with no mark as missing.
        var incomplete = Assert.IsType<SignatureFinishResult.Incomplete>(await signatures.FinishAsync());
        Assert.Equal(new[] { field }, incomplete.Missing.Select(f => f.FieldRef));
        await signatures.FillAsync(field, Artwork());
        Assert.IsType<SignatureFinishResult.Signed>(await signatures.FinishAsync());
    }

    [Fact]
    public async Task ACancelledSignerLeavesNothingPending()
    {
        var (viewer, _, signatures) = await Opened("unsigned_sigfield", signer: false);
        await using var _v = viewer;
        viewer.SetSigner(new CancellingSigner());
        var field = await UnsignedField(signatures);
        // The signer's own error, not the caller's token: a PdfException with its code.
        var error = await Assert.ThrowsAsync<PdfException>(() => signatures.SignAsync(SignInput(field)));
        Assert.Equal(PdfErrorCode.OperationCancelled, error.Code);
        Assert.Null(await signatures.GetPendingAsync());
        Assert.False(await signatures.IsBusyAsync());
    }

    [Fact]
    public async Task AVisualFillNeedsNoSigner()
    {
        var (viewer, _, signatures) = await Opened("unsigned_sigfield", signer: false, new SignatureConfig { Mode = SignatureMode.Visual });
        await using var _v = viewer;
        Assert.Equal(SignatureMode.Visual, await signatures.GetModeAsync());
        var field = await UnsignedField(signatures);
        Assert.True(await signatures.CanFillAsync(field));
        await signatures.FillAsync(field, Artwork());
        await signatures.ClearFieldAsync(field);
    }

    [Fact]
    public async Task SettingASignerTurnsSigningOn()
    {
        var (viewer, _, signatures) = await Opened("unsigned_sigfield", signer: false);
        await using var _v = viewer;
        var field = await UnsignedField(signatures);
        Assert.Equal(SignatureMode.Sign, await signatures.GetModeAsync());
        var error = await Assert.ThrowsAsync<PdfException>(() => signatures.SignAsync(SignInput(field)));
        Assert.Equal(PdfErrorCode.InvalidInput, error.Code);
        viewer.SetSigner(TestKeys.Signer());
        Assert.True(await signatures.CanSignAsync(field));
        Assert.Equal(SignatureCompletionStatus.Completed, (await signatures.SignAsync(SignInput(field))).Status);
    }

    [Fact]
    public async Task AStampMarkFillsAField()
    {
        await using var viewer = await PdfViewer.CreateAsync(new PdfViewerOptions
        {
            Interaction = true, Annotation = "", Form = new FormConfig(), Stamp = new StampConfig(), Signature = new SignatureConfig(),
        });
        using var stamps = await viewer.GetStampsAsync();
        var library = await stamps.ImportLibraryAsync(Fixture.Data("signature_artwork"), new StampImportOptions { Kind = StampAssetKind.Signature, LibraryKind = "signatures" });
        var asset = (await stamps.GetAssetsAsync(new StampAssetFilter { LibraryId = library }))[0];
        var document = await viewer.OpenAsync(Fixture.Data("unsigned_sigfield"));
        using var signatures = await viewer.GetSignaturesAsync(document);
        await signatures.RefreshAsync();
        await signatures.FillAsync(await UnsignedField(signatures), new SignatureMark.Asset(asset.Id));
    }

    [Fact]
    public async Task AFreeMarkIsAStamp()
    {
        var (viewer, document, signatures) = await Opened("unsigned_sigfield", signer: false);
        await using var _v = viewer;
        var page = (await viewer.GetPagesAsync(document))[0].Page;
        var result = await signatures.PlaceAsync(Artwork(), new SignaturePlaceTarget.Free(page, new PdfPoint(50, 50), null, null));
        Assert.IsType<SignaturePlaceResult.Placed>(result);
    }

    [Fact]
    public async Task ATwoPhaseSigningParksThenAborts()
    {
        var (viewer, _, signatures) = await Opened("unsigned_sigfield", signer: false);
        await using var _v = viewer;
        var field = await UnsignedField(signatures);
        var prepared = await signatures.PrepareSignatureAsync(new SignaturePrepareInput(field));
        Assert.Equal(32, prepared.Digest.Length);
        Assert.Equal(prepared.SigningId, (await signatures.GetPendingAsync())?.SigningId);
        await signatures.CancelPendingAsync();
        Assert.Null(await signatures.GetPendingAsync());
    }

    [Fact]
    public async Task AChangeAfterTheSignatureIsAnalyzed()
    {
        var (viewer, _, signatures) = await Opened("signed_two_approvals");
        await using var _v = viewer;
        var analysis = await signatures.AnalyzeChangesAsync(0, SignatureModificationsBasis.Persisted);
        Assert.Equal(1, analysis.LaterRevisions);
        Assert.Equal(SignatureModificationsVerdict.Permitted, analysis.Verdict);
        var revision = await signatures.ReadRevisionAsync((await signatures.GetSignaturesAsync())[0].Field);
        Assert.Equal("%PDF-"u8.ToArray(), revision[..5].ToArray());
    }

    [Fact]
    public async Task SettingTheTargetIsObserved()
    {
        var (viewer, _, signatures) = await Opened("unsigned_sigfield");
        await using var _v = viewer;
        var field = await UnsignedField(signatures);
        var events = signatures.ObserveEvents();
        await signatures.SetTargetAsync(field);
        Assert.Equal(field, await signatures.GetTargetAsync());
        var changed = await Fixture.First(events, e => e as SignatureEvent.TargetChanged);
        Assert.Equal(field, changed.Field);
    }

    [Fact]
    public async Task AClosedDocumentsCapabilityThrows()
    {
        var (viewer, document, signatures) = await Opened("signed_two_approvals");
        await using var _v = viewer;
        await viewer.CloseAsync(document);
        var error = await Assert.ThrowsAsync<PdfException>(() => signatures.GetSnapshotAsync());
        Assert.Equal(PdfErrorCode.InstanceClosed, error.Code);
        Assert.Equal("PluginError", error.Name);
    }

    [Fact]
    public async Task APendingSignatureDoesNotBlockTheViewer()
    {
        var (viewer, document, signatures) = await Opened("unsigned_sigfield", signer: false);
        await using var _v = viewer;
        var held = new HeldSigner(TestKeys.Signer());
        viewer.SetSigner(held);
        var field = await UnsignedField(signatures);
        var signing = signatures.SignAsync(SignInput(field));
        var message = await held.Message.Task.WaitAsync(TimeSpan.FromSeconds(10));
        // The signer has not answered, and the viewer still serves calls.
        Assert.Single(await viewer.GetPagesAsync(document));
        Assert.Equal(ResourceStatus.Ready, await signatures.GetStatusAsync());
        held.Answer.SetResult(await TestKeys.Signer().SignAsync(message));
        Assert.True((await signing).Signature.Signed);
    }

    [Fact]
    public async Task ASignerNamedByTheCallSigns()
    {
        var (viewer, _, signatures) = await Opened("unsigned_sigfield", signer: false);
        await using var _v = viewer;
        var field = await UnsignedField(signatures);
        Assert.Equal(SignatureCompletionStatus.Completed, (await signatures.SignAsync(SignInput(field), TestKeys.Signer())).Status);
    }

    [Fact]
    public async Task DroppingTheStreamUnsubscribes()
    {
        var (viewer, _, signatures) = await Opened("signed_two_approvals");
        await using var _v = viewer;
        using var stop = new CancellationTokenSource();
        var reading = Task.Run(async () =>
        {
            try
            {
                await foreach (var _ in signatures.ObserveEvents(stop.Token)) { }
            }
            catch (OperationCanceledException)
            {
            }
        });
        await Task.Delay(20);
        await stop.CancelAsync();
        await reading.WaitAsync(TimeSpan.FromSeconds(5));
        await signatures.RefreshAsync();
    }

    [Fact]
    public async Task EveryCancellableMemberCancelsBeforeItStarts()
    {
        var (viewer, document, signatures) = await Opened("unsigned_sigfield");
        await using var _v = viewer;
        var field = await UnsignedField(signatures);
        var page = (await viewer.GetPagesAsync(document))[0].Page;
        Func<Task>[] calls =
        [
            () => signatures.RefreshAsync(Cancelled),
            () => signatures.ValidateAsync(null, Cancelled),
            () => signatures.ValidateFieldAsync(field, null, Cancelled),
            () => signatures.AnalyzeChangesAsync(0, SignatureModificationsBasis.WorkingCopy, Cancelled),
            () => signatures.ReadRevisionAsync(field, Cancelled),
            () => signatures.SignAsync(SignInput(field), null, Cancelled),
            () => signatures.FinishAsync(null, null, Cancelled),
            () => signatures.PrepareSignatureAsync(new SignaturePrepareInput(field), Cancelled),
            () => signatures.CompleteSignatureAsync("none", new byte[] { 0x30, 0 }, Cancelled),
            () => signatures.CancelPendingAsync(Cancelled),
            () => signatures.FillAsync(field, Artwork(), Cancelled),
            () => signatures.ClearFieldAsync(field, Cancelled),
            () => signatures.PlaceAsync(Artwork(), new SignaturePlaceTarget.Free(page, new PdfPoint(50, 50), null, null), Cancelled),
            () => signatures.AddValidationInfoAsync(null, Cancelled),
        ];
        foreach (var call in calls) await Assert.ThrowsAnyAsync<OperationCanceledException>(call);
        Assert.Single(await signatures.GetUnsignedFieldsAsync());
        Assert.Null(await signatures.GetPendingAsync());
        Assert.Equal(ResourceStatus.Ready, await signatures.GetStatusAsync());
    }

    [Fact]
    public async Task ASigningCancelledWhileItRunsFinishesOrCancels()
    {
        var (viewer, _, signatures) = await Opened("unsigned_sigfield");
        await using var _v = viewer;
        var field = await UnsignedField(signatures);
        await RedactionTests.FinishesOrCancels(token => signatures.SignAsync(SignInput(field), null, token));
        await RedactionTests.FinishesOrCancels(token => signatures.ValidateAsync(null, token));
        Assert.Equal(ResourceStatus.Ready, await signatures.GetStatusAsync());
    }

    [Fact]
    public async Task AChainThatThrowsFailsTheSigningWithItsCode()
    {
        var (viewer, _, signatures) = await Opened("unsigned_sigfield", signer: false);
        await using var _v = viewer;
        var field = await UnsignedField(signatures);
        var refused = new ChainSigner(() => throw new PdfException("Locked", PdfErrorCode.PermissionDenied, "the key is locked"));
        var error = await Assert.ThrowsAsync<PdfException>(() => signatures.SignAsync(SignInput(field), refused));
        Assert.Equal(PdfErrorCode.PermissionDenied, error.Code);
        var broken = new ChainSigner(() => throw new InvalidOperationException("no chain"));
        error = await Assert.ThrowsAsync<PdfException>(() => signatures.SignAsync(SignInput(field), broken));
        Assert.Equal(PdfErrorCode.OperationFailed, error.Code);
        await Assert.ThrowsAsync<PdfException>(() => signatures.SignAsync(SignInput(field), new NullTaskSigner()));
        Assert.Null(await signatures.GetPendingAsync());
        Assert.Equal(SignatureCompletionStatus.Completed, (await signatures.SignAsync(SignInput(field), TestKeys.Signer())).Status);
    }

    /// <summary>An ECDSA key whose algorithm member throws: the signing must not go ahead as RSA.</summary>
    sealed class BrokenAlgorithmSigner : ISignatureSigner
    {
        public int Signs;
        public IReadOnlyList<ReadOnlyMemory<byte>> GetCertificateChain() => TestKeys.Signer().GetCertificateChain();
        public SignatureKeyAlgorithm Algorithm => throw new PdfException("KeyError", PdfErrorCode.PermissionDenied, "the key is locked");
        public SignatureDigest Digest => SignatureDigest.Sha256;
        public Task<ReadOnlyMemory<byte>> SignAsync(ReadOnlyMemory<byte> message)
        {
            Interlocked.Increment(ref Signs);
            return Task.FromResult<ReadOnlyMemory<byte>>(new byte[64]);
        }
    }

    [Fact]
    public async Task AThrowingAlgorithmFailsTheSigningInsteadOfFallingBackToRsa()
    {
        var (viewer, _, signatures) = await Opened("unsigned_sigfield", signer: false);
        await using var _v = viewer;
        var field = await UnsignedField(signatures);
        var signer = new BrokenAlgorithmSigner();
        var error = await Assert.ThrowsAsync<PdfException>(() => signatures.SignAsync(SignInput(field), signer));
        Assert.Equal(PdfErrorCode.PermissionDenied, error.Code);
        Assert.Equal(0, signer.Signs);
        Assert.Null(await signatures.GetPendingAsync());
        Assert.Single(await signatures.GetUnsignedFieldsAsync());
        Assert.Equal(SignatureCompletionStatus.Completed, (await signatures.SignAsync(SignInput(field), TestKeys.Signer())).Status);
    }

    [Fact]
    public async Task DisposingFromASignerThrowsIntoIt()
    {
        var (viewer, _, signatures) = await Opened("unsigned_sigfield", signer: false);
        await using var _v = viewer;
        var field = await UnsignedField(signatures);
        Exception? thrown = null;
        var signer = new ChainSigner(() =>
        {
            try { viewer.Dispose(); }
            catch (Exception error) { thrown = error; }
            return TestKeys.Signer().GetCertificateChain();
        });
        await signatures.SignAsync(SignInput(field), signer);
        Assert.IsType<InvalidOperationException>(thrown);
    }

    [Fact]
    public async Task SignatureModeCanClearAndResetToTheRegisteredMode()
    {
        var (viewer, _, signature) = await Opened("form_fields", signer: false, new SignatureConfig { Mode = SignatureMode.Visual });
        await using var _v = viewer;
        await signature.UpdateSettingsAsync(new SignatureSettingsPatch { ClearMode = true, AllowCertify = true });
        var changed = await signature.GetSettingsAsync();
        Assert.Null(changed.Mode);
        Assert.True(changed.AllowCertify);
        await signature.ResetSettingsAsync();
        var reset = await signature.GetSettingsAsync();
        Assert.Equal(SignatureMode.Visual, reset.Mode);
        Assert.False(reset.AllowCertify);
    }

    [Fact]
    public async Task TheSignatureSettingsCarryTheNewFields()
    {
        var (viewer, _, signatures) = await Opened("unsigned_sigfield", signer: false, new SignatureConfig
        {
            TimestampAuthority = new SignatureTimestampAuthority("https://tsa.example/"), DocumentTimestamp = true,
        });
        await using var _v = viewer;
        var settings = await signatures.GetSettingsAsync();
        Assert.True(settings.HasTimestampAuthority && !settings.HasRevocation && settings.DocumentTimestamp, settings.ToString());
        await signatures.UpdateSettingsAsync(new SignatureSettingsPatch { ClearTimestampAuthority = true, DocumentTimestamp = false });
        settings = await signatures.GetSettingsAsync();
        Assert.True(!settings.HasTimestampAuthority && !settings.DocumentTimestamp, settings.ToString());
        // No route and no anchors: nothing to fill with.
        Assert.False(await signatures.CanAddValidationInfoAsync());
    }

    [Fact]
    public async Task ASignatureIndexBelowZeroThrowsInvalidInput()
    {
        var (viewer, _, signatures) = await Opened("signed_two_approvals");
        await using var _v = viewer;
        foreach (var value in new[] { -1, int.MinValue })
        {
            var error = await Assert.ThrowsAsync<PdfException>(() => signatures.AnalyzeChangesAsync(value, SignatureModificationsBasis.Persisted));
            Assert.Equal(PdfErrorCode.InvalidInput, error.Code);
        }
        Assert.Equal(1, (await signatures.AnalyzeChangesAsync(0, SignatureModificationsBasis.Persisted)).LaterRevisions);
    }

    [Fact]
    public async Task ReadsAnswerForAField()
    {
        var (viewer, _, signatures) = await Opened("signed_two_approvals");
        await using var _v = viewer;
        var field = (await signatures.GetSignaturesAsync())[0].Field;
        Assert.Equal(field, (await signatures.GetSignatureAsync(field))?.Field);
        await signatures.ValidateAsync();
        Assert.Equal(2, (await signatures.GetVerdictsAsync())?.Count);
        Assert.Equal(field, (await signatures.GetVerdictAsync(field))?.Signature.Field);
        Assert.True(await signatures.CanReadRevisionAsync());
        Assert.False(await signatures.CanCertifyAsync());
        var events = signatures.ObserveEvents();
        await signatures.RequestInspectionAsync(field);
        Assert.Equal(field, (await Fixture.First(events, e => e as SignatureEvent.InspectionRequested)).Field);
    }

    // D-1 (2026-12-07): the signature's room.

    /// <summary>The test key, counting the times it is asked to sign.</summary>
    sealed class CountingSigner : ISignatureSigner
    {
        readonly ISignatureSigner inner = TestKeys.Signer();
        public int Calls;
        public IReadOnlyList<ReadOnlyMemory<byte>> GetCertificateChain() => inner.GetCertificateChain();
        public SignatureKeyAlgorithm Algorithm => inner.Algorithm;
        public SignatureDigest Digest => inner.Digest;
        public Task<ReadOnlyMemory<byte>> SignAsync(ReadOnlyMemory<byte> message)
        {
            Interlocked.Increment(ref Calls);
            return inner.SignAsync(message);
        }
    }

    /// <summary>
    /// The room a sealed signature's /Contents holds in the file, in bytes:
    /// the gap its byte range leaves, without the two brackets, as hex
    /// digits. (ContentsSizeBytes on the signature is the CMS it holds.)
    /// </summary>
    internal static long RoomOf(SignatureInfo info)
    {
        var range = info.ByteRange ?? throw new InvalidOperationException("a sealed signature has a byte range");
        return (range[2] - range[0] - range[1] - 2) / 2;
    }

    /// <summary>
    /// A room of 32768 asked of SignAsync, PrepareSignatureAsync and
    /// FinishAsync is the room the file holds (#1207): the gap the signed
    /// signature's byte range leaves, and the prepared signing's
    /// ContentsSizeBytes.
    /// </summary>
    [Fact]
    public async Task ARoomAskedForReachesTheFile()
    {
        {
            var (viewer, _, signatures) = await Opened("unsigned_sigfield");
            await using var _v = viewer;
            var done = await signatures.SignAsync(SignInput(await UnsignedField(signatures)) with { ContentsSizeBytes = 32768 });
            Assert.True(done.Signature.Signed);
            Assert.Equal(32768, RoomOf(done.Signature));
        }
        {
            var (viewer, _, signatures) = await Opened("unsigned_sigfield", signer: false);
            await using var _v = viewer;
            var prepared = await signatures.PrepareSignatureAsync(new SignaturePrepareInput(await UnsignedField(signatures)) { ContentsSizeBytes = 32768 });
            Assert.Equal(32768, prepared.ContentsSizeBytes);
            await signatures.CancelPendingAsync();
        }
        {
            var (viewer, _, signatures) = await Opened("unsigned_sigfield");
            await using var _v = viewer;
            await signatures.FillAsync(await UnsignedField(signatures), Artwork());
            var signed = Assert.IsType<SignatureFinishResult.Signed>(await signatures.FinishAsync(new SignatureFinishOptions { ContentsSizeBytes = 32768 }));
            Assert.Equal(32768, RoomOf(signed.Result.Signature));
        }
    }

    /// <summary>
    /// A room the key's signature can't fit (128), or one past 4 MiB, is
    /// refused before the key is asked to sign, with upstream's text, by
    /// SignAsync, PrepareSignatureAsync and FinishAsync alike; nothing is
    /// sealed or left pending. A prepare measures no key, so its 128 is the
    /// engine's range refusal.
    /// </summary>
    [Theory]
    [InlineData(128, "and 128 were asked for: pass `contentsSizeBytes: 4096`")]
    [InlineData(5 * 1024 * 1024, Range)]
    public async Task ARoomOutOfRangeIsRefusedBeforeTheKeySigns(int room, string text)
    {
        var (viewer, _, signatures) = await Opened("unsigned_sigfield", signer: false);
        await using var _v = viewer;
        var signer = new CountingSigner();
        viewer.SetSigner(signer);
        var field = await UnsignedField(signatures);
        (string Call, Func<Task> Run, string Text)[] calls =
        [
            ("sign", () => signatures.SignAsync(SignInput(field) with { ContentsSizeBytes = room }), text),
            ("prepare", () => signatures.PrepareSignatureAsync(new SignaturePrepareInput(field) { ContentsSizeBytes = room }), Range),
            ("finish", async () =>
            {
                await signatures.FillAsync(field, Artwork());
                await signatures.FinishAsync(new SignatureFinishOptions { ContentsSizeBytes = room });
            }, text),
        ];
        foreach (var (call, run, expected) in calls)
        {
            var refused = await Assert.ThrowsAsync<PdfException>(run);
            Assert.True(refused.Detail.Contains(expected), $"{call} {room}: {refused.Detail}");
            Assert.Equal((call, PdfErrorCode.OperationFailed), (call, refused.Code));
            Assert.Null(await signatures.GetPendingAsync());
            Assert.All(await signatures.GetSignaturesAsync(), s => Assert.False(s.Signed));
        }
        Assert.Equal(0, signer.Calls);
    }

    /// <summary>The engine's refusal of a room outside its range.</summary>
    const string Range = "contentsSize must be an integer in [256, 4194304]";

    /// <summary>A transport that records each request and answers it with a failure.</summary>
    sealed class RecordingTransport : ISignatureTransport
    {
        /// <summary>How many requests were posted.</summary>
        public int Sent;

        /// <summary>Counts the request and answers it with a failure.</summary>
        public Task<SignatureTransportOutcome> PostAsync(SignatureTransportRequest request)
        {
            Interlocked.Increment(ref Sent);
            return Task.FromResult<SignatureTransportOutcome>(new SignatureTransportOutcome.Failed("no reply is recorded"));
        }
    }

    /// <summary>
    /// An authority's MaxCmsBytes reaches the room's reckoning: one past 4
    /// MiB is refused as upstream refuses it, before the key signs and before
    /// the transport sends anything.
    /// </summary>
    [Fact]
    public async Task AnAuthoritysMaxCmsBytesOutOfRangeIsRefusedBeforeTheKeySigns()
    {
        var (viewer, _, signatures) = await Opened("unsigned_sigfield", signer: false);
        await using var _v = viewer;
        var signer = new CountingSigner();
        viewer.SetSigner(signer);
        var transport = new RecordingTransport();
        viewer.SetSignatureTransport(transport);
        var authority = new SignatureTimestampAuthority("https://tsa.example/stamp") { Retries = 0, MaxCmsBytes = 5 * 1024 * 1024 };
        var input = SignInput(await UnsignedField(signatures)) with { TimestampAuthority = new SignatureCallAuthority.Http(authority) };
        var refused = await Assert.ThrowsAsync<PdfException>(() => signatures.SignAsync(input));
        Assert.Equal(PdfErrorCode.InvalidInput, refused.Code);
        Assert.Contains("maxCmsBytes must be a whole number of bytes from 1 to 4194304", refused.Detail);
        Assert.Equal(0, signer.Calls);
        Assert.Equal(0, transport.Sent);
    }

    /// <summary>A room or a MaxCmsBytes below zero can't cross: it throws RangeError before anything is sent.</summary>
    [Fact]
    public async Task ANegativeRoomThrowsBeforeAnythingIsSent()
    {
        var (viewer, _, signatures) = await Opened("unsigned_sigfield", signer: false);
        await using var _v = viewer;
        var signer = new CountingSigner();
        viewer.SetSigner(signer);
        var field = await UnsignedField(signatures);
        static async Task RangeError(Func<Task> call)
        {
            var refused = await Assert.ThrowsAsync<PdfException>(call);
            Assert.Equal(("RangeError", PdfErrorCode.InvalidInput), (refused.Name, refused.Code));
        }
        await RangeError(() => signatures.SignAsync(SignInput(field) with { ContentsSizeBytes = -1 }));
        await RangeError(() => signatures.PrepareSignatureAsync(new SignaturePrepareInput(field) { ContentsSizeBytes = -1 }));
        await RangeError(() => signatures.FinishAsync(new SignatureFinishOptions { ContentsSizeBytes = -1 }));
        var authority = new SignatureTimestampAuthority("https://tsa.example/stamp") { MaxCmsBytes = -1 };
        await RangeError(() => signatures.SignAsync(SignInput(field) with { TimestampAuthority = new SignatureCallAuthority.Http(authority) }));
        Assert.Null(await signatures.GetPendingAsync());
        Assert.Equal(0, signer.Calls);
    }

    static ReadOnlyMemory<byte> TestCertificate() => TestKeys.Certificate().RawData;

    /// <summary>A file signed with the test key, its signature validated once.</summary>
    static async Task<(PdfViewer Viewer, SignatureCapability Signatures, FormFieldRef Field)> SignedWithTheTestKey()
    {
        var (viewer, _, signatures) = await Opened("unsigned_sigfield");
        var field = await UnsignedField(signatures);
        await signatures.SignAsync(SignInput(field));
        return (viewer, signatures, field);
    }

    [Fact]
    public async Task DocumentVerdictReadsTheWholeDocument()
    {
        var (viewer, _, signatures) = await Opened("signed_two_approvals");
        await using var _v = viewer;
        var verdicts = await signatures.ValidateAsync();
        var document = await signatures.GetDocumentVerdictAsync();
        Assert.NotNull(document);
        // The line it leads with repeats one of the two verdicts.
        Assert.Contains(verdicts, v => v.Signature.Index == document.DecidedBy.Signature.Index && v.ShownSummary == document.DecidedBy.ShownSummary);
        Assert.Equal(document.DecidedBy.ShownSummary, document.ShownSummary);
        // The second approval seals the last revision, and nothing follows it.
        Assert.Equal(verdicts.Max(v => v.Signature.Index), document.Coverage.Last.Signature.Index);
        Assert.True(document.Coverage.Complete);
        Assert.Null(document.Certification);
        Assert.False(document.InvalidationPredicted);
        Assert.All(verdicts, v => Assert.Equal(v.Summary, v.PersistedSummary));
        Assert.False(await signatures.HasValidationFailedAsync());
    }

    [Fact]
    public async Task ATrustChangeMarksVerdictsPendingAndChecksAgain()
    {
        var (viewer, signatures, field) = await SignedWithTheTestKey();
        await using var _v = viewer;
        Assert.Equal(SignatureTrustStatus.Unknown, (await signatures.ValidateFieldAsync(field)).Trust);
        using var timeout = new CancellationTokenSource(TimeSpan.FromSeconds(20));
        await using var events = signatures.ObserveEvents(timeout.Token).GetAsyncEnumerator(timeout.Token);
        // The subscription is live once a call queued after it has answered.
        Assert.False(await signatures.HasPendingVerdictsAsync());
        viewer.SetTrust(new PemTrust());
        Assert.True(await signatures.HasPendingVerdictsAsync());
        SignatureEvent.Validated? validated = null;
        while (validated is null && await events.MoveNextAsync())
        {
            validated = events.Current as SignatureEvent.Validated;
        }
        Assert.NotNull(validated);
        var verdict = Assert.Single(validated.Verdicts);
        Assert.Equal(SignatureTrustStatus.Trusted, verdict.Trust);
        Assert.Equal(SignatureSummary.Valid, verdict.ShownSummary);
        Assert.Equal(SignatureSummary.Valid, validated.DocumentVerdict?.ShownSummary);
        Assert.False(await signatures.HasPendingVerdictsAsync());
        Assert.False(await signatures.HasValidationFailedAsync());
    }

    [Fact]
    public async Task TrustedCertificatesNamesTheSourceThatVouches()
    {
        var (viewer, signatures, field) = await SignedWithTheTestKey();
        await using var _v = viewer;
        viewer.SetTrust(SignatureTrustPort.TrustedCertificates([new SignatureTrustedCertificate(TestCertificate()) { Name = "Our root" }]));
        var named = await signatures.ValidateFieldAsync(field);
        Assert.Equal(SignatureTrustStatus.Trusted, named.Trust);
        Assert.Null(named.TrustProblem);
        Assert.Equal(new SignatureTrustSource.App("Our root"), named.TrustedThrough);
        Assert.Empty(named.TrustGaps);
        Assert.True(named.Path is { Count: > 0 } path && path[^1].Span.SequenceEqual(TestCertificate().Span));
        Assert.Equal("EmbedPDF PUBLIC TEST KEY ONLY", named.SignerName);
        Assert.Null(named.Qualification);

        // Without a name, the name in the certificate; the TrustAnchors route names the same way.
        viewer.SetTrust(new TrustAnchors([TestCertificate()]) { Name = "Pinned" });
        Assert.Equal(new SignatureTrustSource.App("Pinned"), (await signatures.ValidateFieldAsync(field)).TrustedThrough);
        viewer.SetTrust(SignatureTrustPort.Combine([
            SignatureTrustPort.TrustedCertificates([]),
            SignatureTrustPort.TrustedCertificates([new SignatureTrustedCertificate(TestCertificate())]),
        ]));
        Assert.Equal(new SignatureTrustSource.App("EmbedPDF PUBLIC TEST KEY ONLY"), (await signatures.ValidateFieldAsync(field)).TrustedThrough);

        // A port that vouches for timestamps only leaves the signer without an anchor.
        viewer.SetTrust(SignatureTrustPort.TrustedCertificates([new SignatureTrustedCertificate(TestCertificate()) { Uses = [SignatureTrustUse.Timestamps] }]));
        var limited = await signatures.ValidateFieldAsync(field);
        Assert.NotEqual(SignatureTrustStatus.Trusted, limited.Trust);
        Assert.NotNull(limited.TrustProblem);
        // So does a TrustAnchors limited to timestamps, set as it is.
        viewer.SetTrust(new TrustAnchors([TestCertificate()]) { Uses = [SignatureTrustUse.Timestamps] });
        var timestampsOnly = await signatures.ValidateFieldAsync(field);
        Assert.NotEqual(SignatureTrustStatus.Trusted, timestampsOnly.Trust);
        Assert.NotNull(timestampsOnly.TrustProblem);

        // A provider's own source, and a provider that fails is a gap.
        viewer.SetTrust(new ProviderTrust(request => Task.FromResult(new SignatureTrustAnswer(
            [new SignatureTrustAnchor(TestCertificate(), [SignatureTrustUse.Signatures], new SignatureTrustSource.TrustList("Server list", "https://lists.example/"))]))));
        Assert.Equal(new SignatureTrustSource.TrustList("Server list", "https://lists.example/"), (await signatures.ValidateFieldAsync(field)).TrustedThrough);
        viewer.SetTrust(new ProviderTrust(_ => throw new InvalidOperationException("the list server is down")));
        var unavailable = await signatures.ValidateFieldAsync(field);
        Assert.Equal(SignatureTrustStatus.Unknown, unavailable.Trust);
        Assert.Equal(SignatureTrustProblem.SourceUnavailable, unavailable.TrustProblem);
        Assert.Contains(unavailable.TrustGaps, g => g.Reason == SignatureTrustGapReason.NotLoaded && g.Detail?.Contains("the list server is down") == true);

        var error = Assert.Throws<PdfException>(() => SignatureTrustPort.TrustedCertificates([new SignatureTrustedCertificate(new byte[] { 1, 2, 3 })]));
        Assert.Equal(PdfErrorCode.InvalidInput, error.Code);
    }

    /// <summary>Trust from the app's server: <see cref="ISignatureTrustProvider.TrustAnchorsAsync"/> answers, its anchors left empty.</summary>
    sealed class ProviderTrust(Func<SignatureTrustRequest, Task<SignatureTrustAnswer>> answer) : ISignatureTrustProvider
    {
        public IReadOnlyList<ReadOnlyMemory<byte>> GetAnchors() => [];
        public Task<SignatureTrustAnswer> TrustAnchorsAsync(SignatureTrustRequest request) => answer(request);
    }

    sealed class EmptyTrust : ISignatureTrust
    {
        public IReadOnlyList<ReadOnlyMemory<byte>> GetAnchors() => [];
    }

    /// <summary>
    /// Trust with no anchors is no trust configured: <see cref="SignatureTrustStatus.Unknown"/>
    /// and <see cref="SignatureTrustProblem.NoneConfigured"/>, as before any trust is set.
    /// A <see cref="SignatureTrustPort.TrustedCertificates"/> of nothing is configured and names no path.
    /// </summary>
    [Fact]
    public async Task TrustWithoutAnchorsReadsNoneConfigured()
    {
        var (viewer, signatures, field) = await SignedWithTheTestKey();
        await using var _v = viewer;
        var unset = await signatures.ValidateFieldAsync(field);
        Assert.Equal((SignatureTrustStatus.Unknown, SignatureTrustProblem.NoneConfigured), (unset.Trust, unset.TrustProblem));
        foreach (var trust in new ISignatureTrust[] { new EmptyTrust(), new TrustAnchors([]), new TrustAnchors([]) { Name = "Nobody" } })
        {
            viewer.SetTrust(trust);
            var verdict = await signatures.ValidateFieldAsync(field);
            Assert.Equal((SignatureTrustStatus.Unknown, SignatureTrustProblem.NoneConfigured), (verdict.Trust, verdict.TrustProblem));
            Assert.Null(verdict.TrustedThrough);
        }
        viewer.SetTrust(SignatureTrustPort.Combine([]));
        Assert.Equal(SignatureTrustProblem.NoneConfigured, (await signatures.ValidateFieldAsync(field)).TrustProblem);
        viewer.SetTrust(SignatureTrustPort.TrustedCertificates([]));
        var none = await signatures.ValidateFieldAsync(field);
        Assert.Equal((SignatureTrustStatus.Untrusted, SignatureTrustProblem.NoPath), (none.Trust, none.TrustProblem));
        // Without uses or a name, an unreadable anchor is not read when it is set.
        viewer.SetTrust(new TrustAnchors([new byte[] { 1, 2, 3 }]));
        var named = Assert.Throws<PdfException>(() => viewer.SetTrust(new TrustAnchors([new byte[] { 1, 2, 3 }]) { Name = "Broken" }));
        Assert.Equal(PdfErrorCode.InvalidInput, named.Code);
    }

    [Fact]
    public async Task TimestampTrustIsSetApartFromTrust()
    {
        var (viewer, _, signatures) = await Opened("unsigned_sigfield");
        await using var _v = viewer;
        Assert.False((await signatures.GetSettingsAsync()).HasTimestampTrust);
        viewer.SetTimestampTrust(SignatureTrustPort.TrustedCertificates([new SignatureTrustedCertificate(TestCertificate()) { Uses = [SignatureTrustUse.Timestamps] }]));
        Assert.True((await signatures.GetSettingsAsync()).HasTimestampTrust);
        viewer.SetTrust(new PemTrust());
        Assert.True((await signatures.GetSettingsAsync()).HasTimestampTrust);
        viewer.SetTimestampTrust(null);
        Assert.False((await signatures.GetSettingsAsync()).HasTimestampTrust);
    }

    [Fact]
    public async Task ValidationRevocationRoundTripsThroughTheConfig()
    {
        var (viewer, _, signatures) = await Opened("unsigned_sigfield", signer: false, new SignatureConfig
        {
            ValidationRevocation = new SignatureRevocationRoute("https://revocation.example/check"),
        });
        await using var _v = viewer;
        var settings = await signatures.GetSettingsAsync();
        Assert.True(settings.HasValidationRevocation && !settings.HasRevocation, settings.ToString());
        await signatures.UpdateSettingsAsync(new SignatureSettingsPatch { ClearValidationRevocation = true });
        Assert.False((await signatures.GetSettingsAsync()).HasValidationRevocation);
        await signatures.UpdateSettingsAsync(new SignatureSettingsPatch { ValidationRevocation = new SignatureRevocationRoute("https://revocation.example/other") });
        Assert.True((await signatures.GetSettingsAsync()).HasValidationRevocation);
        await signatures.UpdateSettingsAsync(new SignatureSettingsPatch { ClearValidationRevocation = true });
        await signatures.ResetSettingsAsync();
        Assert.True((await signatures.GetSettingsAsync()).HasValidationRevocation);
    }
}
