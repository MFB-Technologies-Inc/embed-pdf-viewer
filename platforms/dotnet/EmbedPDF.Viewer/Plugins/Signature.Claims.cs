using GF = uniffi.epdf_ffi;
using GSg = uniffi.epdf_plugin_signature;

namespace EmbedPDF;

/// <summary>
/// One fact the holder of a key states inside a signature, such as an email
/// address. These are the signer's own words and not verified: say so wherever
/// you show them.
/// </summary>
/// <param name="Oid">The kind of fact, as a dotted object identifier.</param>
/// <param name="Values">Its value or values, each one DER element. <see cref="ReadText"/> and <see cref="ReadBytes"/> read the common ones.</param>
public sealed record SignatureClaimedAttribute(string Oid, IReadOnlyList<ReadOnlyMemory<byte>> Values)
{
    /// <summary>The kind of fact <see cref="EmailAddress"/> states.</summary>
    public static string EmailAddressOid
    {
        get
        {
            NativeRuntime.EnsureLoaded();
            return GSg.EpdfPluginSignatureMethods.ClaimedEmailAddressOid();
        }
    }

    /// <summary>
    /// States an email address, in the type other software knows it by. That
    /// type holds ASCII only: state another address with <see cref="Text"/>.
    /// </summary>
    /// <exception cref="PdfException"><see cref="PdfErrorCode.InvalidInput"/> for an address the type can't hold, or an empty one.</exception>
    public static SignatureClaimedAttribute EmailAddress(string address)
    {
        ArgumentNullException.ThrowIfNull(address);
        return Made(() => GSg.EpdfPluginSignatureMethods.ClaimedEmailAddress(Ffi.WellFormed(address, "the email address")));
    }

    /// <summary>States a text of the kind <paramref name="oid"/> names.</summary>
    /// <exception cref="PdfException"><see cref="PdfErrorCode.InvalidInput"/> for an empty text, one with an unpaired surrogate, or an <paramref name="oid"/> that isn't one.</exception>
    public static SignatureClaimedAttribute Text(string oid, string text)
    {
        ArgumentNullException.ThrowIfNull(oid);
        ArgumentNullException.ThrowIfNull(text);
        return Made(() => GSg.EpdfPluginSignatureMethods.ClaimedText(Ffi.WellFormed(oid, "the claim's kind"), Ffi.WellFormed(text, "the claim's text")));
    }

    /// <summary>States bytes of the kind <paramref name="oid"/> names, such as the fingerprint of a record.</summary>
    /// <exception cref="PdfException"><see cref="PdfErrorCode.InvalidInput"/> for no bytes, or an <paramref name="oid"/> that isn't one.</exception>
    public static SignatureClaimedAttribute Bytes(string oid, ReadOnlyMemory<byte> bytes)
    {
        ArgumentNullException.ThrowIfNull(oid);
        return Made(() => GSg.EpdfPluginSignatureMethods.ClaimedBytes(Ffi.WellFormed(oid, "the claim's kind"), EmbedPDF.Bytes.Array(bytes)));
    }

    /// <summary>The text this states, or <see langword="null"/> when it doesn't state exactly one text.</summary>
    public string? ReadText()
    {
        NativeRuntime.EnsureLoaded();
        return GSg.EpdfPluginSignatureMethods.ClaimedTextOf(Ffi.ToFfi(this));
    }

    /// <summary>The bytes this states, or <see langword="null"/> when it doesn't state exactly one value of bytes.</summary>
    public ReadOnlyMemory<byte>? ReadBytes()
    {
        NativeRuntime.EnsureLoaded();
        // Not a conditional with null: that is an empty memory, not no memory.
        if (GSg.EpdfPluginSignatureMethods.ClaimedBytesOf(Ffi.ToFfi(this)) is not { } bytes) return null;
        return bytes;
    }

    static SignatureClaimedAttribute Made(Func<GSg.SignatureClaimedAttribute> make)
    {
        NativeRuntime.EnsureLoaded();
        try
        {
            return Ffi.ToPublic(make());
        }
        catch (GF.ViewerException error)
        {
            throw PdfException.From(error);
        }
    }
}

/// <summary>Why the facts stated in a signature can't be read.</summary>
public enum SignatureClaimedAttributesProblem
{
    /// <summary>One kind, or the whole list, is there twice, so nobody can tell which one counts.</summary>
    Repeated,
    /// <summary>They aren't written the way the standard says.</summary>
    Unreadable,
}
