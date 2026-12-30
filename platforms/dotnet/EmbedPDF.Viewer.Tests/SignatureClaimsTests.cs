using Xunit;

namespace EmbedPDF.Viewer.Tests;

/// <summary>
/// The facts a key's holder states beside the key, a signing with no field of
/// its own, and going to a field: the .NET side of
/// <c>crates/epdf-viewer-host/tests/signature_native.rs</c>.
/// </summary>
public sealed class SignatureClaimsTests
{
    const string Department = "2.25.329800735698586629295641978511506172918";

    /// <summary>An app's claims: an answer it can change, and how often it was asked.</summary>
    sealed class Claims(Func<IReadOnlyList<SignatureClaimedAttribute>> states) : ISignatureClaimsProvider
    {
        public int Asked;

        public IReadOnlyList<SignatureClaimedAttribute> GetClaimedAttributes()
        {
            Interlocked.Increment(ref Asked);
            return states();
        }

        public static Claims Email(string address) => new(() => [SignatureClaimedAttribute.EmailAddress(address)]);
    }

    sealed class CountingSigner : ISignatureSigner
    {
        public int Signed;
        public IReadOnlyList<ReadOnlyMemory<byte>> GetCertificateChain() => TestKeys.Signer().GetCertificateChain();
        public SignatureKeyAlgorithm Algorithm => SignatureKeyAlgorithm.RsaPkcs1;
        public SignatureDigest Digest => SignatureDigest.Sha256;
        public Task<ReadOnlyMemory<byte>> SignAsync(ReadOnlyMemory<byte> message)
        {
            Interlocked.Increment(ref Signed);
            return TestKeys.Signer().SignAsync(message);
        }
    }

    [Fact]
    public void AClaimIsWrittenAndReadAsItsKind()
    {
        var email = SignatureClaimedAttribute.EmailAddress("ada@example.com");
        Assert.Equal(("1.2.840.113549.1.9.1", "ada@example.com"), (email.Oid, email.ReadText()));
        // The identifier of the guide's sample.
        Assert.Equal([1, 2], SignatureClaimedAttribute.Bytes("2.999.1", new byte[] { 1, 2 }).ReadBytes()!.Value.ToArray());
        Assert.Equal(SignatureClaimedAttribute.EmailAddressOid, email.Oid);
        Assert.Null(email.ReadBytes());
        Assert.Equal("Zoë 😀", SignatureClaimedAttribute.Text(Department, "Zoë 😀").ReadText());
        var bytes = SignatureClaimedAttribute.Bytes(Department, new byte[] { 7, 7, 7 });
        Assert.Equal(new byte[] { 7, 7, 7 }, bytes.ReadBytes()?.ToArray());
        Assert.Null(bytes.ReadText());
    }

    /// <summary>An unpaired surrogate would cross as U+FFFD, and the key would sign what nobody stated.</summary>
    [Fact]
    public void AClaimThatCannotBeStatedIsRefused()
    {
        foreach (var refused in new Func<SignatureClaimedAttribute>[]
        {
            () => SignatureClaimedAttribute.EmailAddress(""),
            () => SignatureClaimedAttribute.EmailAddress("zoë@example.com"),
            () => SignatureClaimedAttribute.EmailAddress("ada\ud83d@example.com"),
            () => SignatureClaimedAttribute.Text("not an oid", "x"),
            () => SignatureClaimedAttribute.Text(Department, ""),
            () => SignatureClaimedAttribute.Text(Department, "half \ud83d"),
            () => SignatureClaimedAttribute.Text(Department, "\ude00 half"),
            () => SignatureClaimedAttribute.Bytes(Department, default),
        })
        {
            Assert.Equal(PdfErrorCode.InvalidInput, Assert.Throws<PdfException>(refused).Code);
        }
        Assert.Contains("unpaired surrogate", Assert.Throws<PdfException>(() => SignatureClaimedAttribute.Text(Department, "\ud83d")).Detail);
    }

    [Fact]
    public async Task AnEmailClaimIsSignedAndReadBack()
    {
        foreach (var perCall in new[] { true, false })
        {
            var (viewer, _, signatures) = await SignatureTests.Opened("unsigned_sigfield", signer: false);
            await using var _v = viewer;
            var claims = Claims.Email("ada@example.com");
            var input = SignatureTests.SignInput(await SignatureTests.UnsignedField(signatures));
            if (perCall)
            {
                await signatures.SignAsync(input with { Claims = claims }, TestKeys.Signer());
            }
            else
            {
                viewer.SetSigner(TestKeys.Signer(), claims);
                await signatures.SignAsync(input);
            }
            var verdict = Assert.Single(await signatures.ValidateAsync());
            Assert.Equal(SignatureSummary.ValidUntrusted, verdict.Summary);
            var claim = Assert.Single(verdict.ClaimedAttributes);
            Assert.Equal((SignatureClaimedAttribute.EmailAddressOid, "ada@example.com"), (claim.Oid, claim.ReadText()));
            Assert.Null(verdict.ClaimedAttributesProblem);
            Assert.Equal(1, claims.Asked);
        }
    }

    [Fact]
    public async Task FinishStatesTheClaimsAndASignerWithoutAnyStatesNone()
    {
        foreach (var claims in new[] { Claims.Email("ada@example.com"), null })
        {
            var (viewer, _, signatures) = await SignatureTests.Opened("unsigned_sigfield", signer: false);
            await using var _v = viewer;
            await signatures.FillAsync(await SignatureTests.UnsignedField(signatures), SignatureTests.Artwork());
            var done = await signatures.FinishAsync(new SignatureFinishOptions { Claims = claims }, TestKeys.Signer());
            Assert.IsType<SignatureFinishResult.Signed>(done);
            var stated = (await signatures.ValidateAsync())[0].ClaimedAttributes;
            Assert.Equal(claims is null ? [] : new[] { "ada@example.com" }, stated.Select(c => c.ReadText()));
        }
    }

    /// <summary>Claims belong to the signer they came with.</summary>
    [Fact]
    public async Task AnotherSignerClearsTheViewersClaims()
    {
        var (viewer, _, signatures) = await SignatureTests.Opened("unsigned_sigfield", signer: false);
        await using var _v = viewer;
        viewer.SetSigner(TestKeys.Signer(), Claims.Email("ada@example.com"));
        viewer.SetSigner(TestKeys.Signer());
        await signatures.SignAsync(SignatureTests.SignInput(await SignatureTests.UnsignedField(signatures)));
        Assert.Empty((await signatures.ValidateAsync())[0].ClaimedAttributes);
    }

    [Fact]
    public async Task ClaimsThatCannotBeStatedEndTheSigningBeforeTheKeySigns()
    {
        var (viewer, _, signatures) = await SignatureTests.Opened("unsigned_sigfield", signer: false);
        await using var _v = viewer;
        var input = SignatureTests.SignInput(await SignatureTests.UnsignedField(signatures));
        var signer = new CountingSigner();
        var email = SignatureClaimedAttribute.EmailAddress("ada@example.com");
        foreach (var (claims, code) in new (Claims, PdfErrorCode)[]
        {
            (new Claims(() => throw new PdfException("DirectoryError", PdfErrorCode.PermissionDenied, "no directory")), PdfErrorCode.PermissionDenied),
            (new Claims(() => throw new InvalidOperationException("no directory")), PdfErrorCode.OperationFailed),
            (new Claims(() => null!), PdfErrorCode.OperationFailed),
            (new Claims(() => [null!]), PdfErrorCode.OperationFailed),
            (new Claims(() => [email, email]), PdfErrorCode.InvalidInput),
            (new Claims(() => [new SignatureClaimedAttribute(email.Oid, [new byte[] { 0x0c, 9, 1 }])]), PdfErrorCode.InvalidInput),
        })
        {
            var error = await Assert.ThrowsAsync<PdfException>(() => signatures.SignAsync(input with { Claims = claims }, signer));
            Assert.Equal(code, error.Code);
            Assert.Null(await signatures.GetPendingAsync());
        }
        // Claims are their signer's: with none for the call, whose would they be?
        viewer.SetSigner(signer);
        var alone = await Assert.ThrowsAsync<PdfException>(() => signatures.SignAsync(input with { Claims = Claims.Email("ada@example.com") }));
        Assert.Equal(PdfErrorCode.InvalidInput, alone.Code);
        Assert.Throws<ArgumentException>(() => viewer.SetSigner(null, Claims.Email("ada@example.com")));
        Assert.Equal(0, signer.Signed);
    }

    [Fact]
    public async Task ADocumentIsSignedWithNoFieldOfItsOwn()
    {
        var (viewer, _, signatures) = await SignatureTests.Opened("report");
        await using var _v = viewer;
        Assert.Empty(await signatures.GetUnsignedFieldsAsync());
        // There is nowhere to draw a mark.
        var mark = new SignatureMark.Source(Fixture.Data("report"));
        Assert.Equal(PdfErrorCode.OperationFailed,
            (await Assert.ThrowsAsync<PdfException>(() => signatures.SignAsync(new SignatureSignInput { Mark = mark }))).Code);
        var done = await signatures.SignAsync(new SignatureSignInput { Certify = 2 });
        Assert.True(done.Signature.Signed);
        var verdict = Assert.Single(await signatures.ValidateAsync());
        Assert.Equal((done.Signature.Field, SignatureSummary.ValidUntrusted), (verdict.Signature.Field, verdict.Summary));
    }

    [Fact]
    public async Task APreparedSigningWithNoFieldNamesTheOneMade()
    {
        var (viewer, _, signatures) = await SignatureTests.Opened("report");
        await using var _v = viewer;
        var prepared = await signatures.PrepareSignatureAsync(new SignaturePrepareInput());
        Assert.NotNull(prepared.Field);
        Assert.Equal(new SignaturePending(prepared.SigningId, prepared.Field), await signatures.GetPendingAsync());
        await signatures.CancelPendingAsync();
        Assert.Empty(await signatures.GetUnsignedFieldsAsync());
    }

    /// <summary>What an earlier signature forbids holds for a signing with no field too, and leaves nothing behind.</summary>
    [Theory]
    [InlineData("all", "operation-failed")]
    [InlineData("exclude", "operation-failed")]
    [InlineData("certified", "permission-denied")]
    public async Task AnEarlierSignatureCanRefuseASigningWithNoField(string earlier, string code)
    {
        var (viewer, _, signatures) = await SignatureTests.Opened("unsigned_sigfield");
        await using var _v = viewer;
        var first = new SignatureSignInput(await SignatureTests.UnsignedField(signatures));
        await signatures.SignAsync(earlier switch
        {
            "all" => first with { Lock = new SignatureFieldLock(SignatureFieldLockAction.All, []) },
            "exclude" => first with { Lock = new SignatureFieldLock(SignatureFieldLockAction.Exclude, ["seal"]) },
            _ => first with { Certify = 1 },
        });
        var refused = await Assert.ThrowsAsync<PdfException>(() => signatures.SignAsync(new SignatureSignInput()));
        Assert.Equal(code, refused.Code.Value);
        Assert.Null(await signatures.GetPendingAsync());
        Assert.Single(await signatures.GetSignaturesAsync());
    }

    /// <summary>What the guide says to do for a seal that follows a lock.</summary>
    [Fact]
    public async Task ASealAfterALockNeedsItsFieldNamedInIt()
    {
        var (viewer, document, signatures) = await SignatureTests.Opened("unsigned_sigfield");
        await using var _v = viewer;
        var first = await SignatureTests.UnsignedField(signatures);
        using var form = await viewer.GetFormAsync(document);
        await form.RefreshAsync();
        var page = (await viewer.GetPagesAsync(document))[0].Page;
        var seal = await form.CreateAsync(new FormCreateFieldInput(FormFieldFamily.Signature, "seal", page, new PdfRect(0, 0, 0, 0)));
        await signatures.SignAsync(new SignatureSignInput(first) { Lock = new SignatureFieldLock(SignatureFieldLockAction.Exclude, ["seal"]) });
        Assert.True((await signatures.SignAsync(new SignatureSignInput(seal.FieldRef))).Signature.Signed);
        Assert.All(await signatures.ValidateAsync(), verdict => Assert.Equal(SignatureSummary.ValidUntrusted, verdict.Summary));
    }

    [Fact]
    public async Task APreparedSigningOfAFieldYouNamedMakesNone()
    {
        var (viewer, _, signatures) = await SignatureTests.Opened("unsigned_sigfield");
        await using var _v = viewer;
        var field = await SignatureTests.UnsignedField(signatures);
        Assert.Null((await signatures.PrepareSignatureAsync(new SignaturePrepareInput(field))).Field);
        await signatures.CancelPendingAsync();
    }

    [Fact]
    public async Task RevealTakesTheStageToTheField()
    {
        await using var viewer = await PdfViewer.CreateAsync(new PdfViewerOptions
        {
            Interaction = true, Annotation = "", Form = new FormConfig(), Signature = new SignatureConfig(), Stage = new StageConfig(),
        });
        var document = await viewer.OpenAsync(Fixture.Data("unsigned_sigfield"));
        using var signatures = await viewer.GetSignaturesAsync(document);
        await signatures.RefreshAsync();
        var field = await SignatureTests.UnsignedField(signatures);
        using var stage = await viewer.GetStageAsync(document);
        await stage.SetViewportSizeAsync(new PdfSize(200, 100));
        var before = (await stage.GetVisiblePagesAsync())[0];
        await signatures.RevealAsync(field);
        for (var i = 0; i < 500 && (await stage.IsMovingAsync() || (await stage.GetVisiblePagesAsync())[0].Equals(before)); i++) await Task.Delay(20);
        Assert.NotEqual(before, (await stage.GetVisiblePagesAsync())[0]);
        // A field the document doesn't have moves nothing.
        await signatures.RevealAsync(new FormFieldRef.ObjectNumber(9999));
    }
}
