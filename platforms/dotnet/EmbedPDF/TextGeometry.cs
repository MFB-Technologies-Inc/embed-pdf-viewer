using System.Collections.Immutable;
namespace EmbedPDF.Engine;

/// <summary>
/// Pure calculations over a page's <see cref="PageTextSnapshot"/> and
/// <see cref="PageGeometrySnapshot"/>: highlight segments, character quads, and
/// conversions between character space and UTF-16 text offsets.
/// </summary>
/// <remarks>
/// <para>
/// The helpers run synchronously on your thread. They need the native library
/// but no <see cref="PdfEngine"/>, and they never touch a document, so any
/// thread can call them at any time, even after the document has closed.
/// </para>
/// <para>
/// They refuse a snapshot the engine wouldn't have produced (runs that don't
/// tile the characters from 0 in order, an empty run, a coordinate that isn't
/// finite, a character map that breaks its rules) instead of answering with
/// plausible nonsense.
/// </para>
/// </remarks>
public static class TextGeometry
{
    /// <summary>Splits a character range into one segment per visual line it covers: what to draw a highlight over.</summary>
    /// <param name="geometry">The page's geometry.</param>
    /// <param name="range">The characters, which must lie within the page.</param>
    /// <returns>The segments, in page space; empty for an empty range.</returns>
    /// <exception cref="PdfException"><c>InvalidArg</c>, with <see cref="PdfException.NativeStatus"/> 2: the geometry is malformed or the range runs past the page's characters.</exception>
    public static ImmutableArray<TextSegment> GetSegments(PageGeometrySnapshot geometry, PdfCharRange range)
        => Wire.Read<ImmutableArray<TextSegment>>(Wire.Helper(1, new { geometry, range }).Result);
    /// <summary>The cell of one character, as a quad in page space.</summary>
    /// <param name="geometry">The page's geometry.</param>
    /// <param name="index">The character, which must be on the page.</param>
    /// <returns>The character's loose cell, or <see langword="null"/> for a character with no box of its own.</returns>
    /// <exception cref="PdfException"><c>InvalidArg</c>, with <see cref="PdfException.NativeStatus"/> 2: the geometry is malformed or <paramref name="index"/> is past the page's characters.</exception>
    public static PageQuad? GetCharacterQuad(PageGeometrySnapshot geometry, PdfCharIndex index)
    {
        var result = Wire.Helper(2, new { geometry, index }).Result;
        return result.ValueKind == System.Text.Json.JsonValueKind.Null ? null : Wire.Read<PageQuad>(result);
    }
    /// <summary>The text a character range covers.</summary>
    /// <remarks>
    /// A character that prints nothing adds nothing, and a supplementary-plane
    /// character adds both halves of its surrogate pair. The page's whole
    /// character range slices to the whole text.
    /// </remarks>
    /// <param name="text">The page's text.</param>
    /// <param name="range">The characters, ending at or before <see cref="PageTextSnapshot.CharCount"/>.</param>
    /// <returns>The covered text.</returns>
    /// <exception cref="PdfException"><c>InvalidArg</c>, with <see cref="PdfException.NativeStatus"/> 2: the character map is malformed or the range runs past <see cref="PageTextSnapshot.CharCount"/>.</exception>
    /// <exception cref="OverflowException">The range's end doesn't fit a <see cref="uint"/>.</exception>
    public static string SliceText(PageTextSnapshot text, PdfCharRange range)
        => Wire.Read<string>(Wire.Helper(3, new { text, range = new { start = range.Start, end = checked(range.Start.Value + range.Count) } }).Result);
    /// <summary>The character range whose text is exactly the UTF-16 slice from <paramref name="start"/> to <paramref name="end"/>.</summary>
    /// <remarks>
    /// Use it to turn a match you found in <see cref="PageTextSnapshot.Text"/>
    /// into characters you can highlight. A character that prints nothing,
    /// right at either end, stays outside the range.
    /// </remarks>
    /// <param name="text">The page's text.</param>
    /// <param name="start">The slice's first UTF-16 offset.</param>
    /// <param name="end">The offset just past the slice, at most the length of <see cref="PageTextSnapshot.Text"/>.</param>
    /// <returns>The covered characters.</returns>
    /// <exception cref="PdfException"><c>InvalidArg</c>, with <see cref="PdfException.NativeStatus"/> 2: the character map is malformed or an offset is past the end of the text.</exception>
    public static PdfCharRange GetCharacterRange(PageTextSnapshot text, Utf16Offset start, Utf16Offset end)
    {
        var result = Wire.Helper(4, new { text, range = new { start, end } }).Result;
        var first = result.GetProperty("start").GetUInt32(); var last = result.GetProperty("end").GetUInt32();
        return new(new(first), checked(last - first));
    }
    /// <summary>The UTF-16 offset in <see cref="PageTextSnapshot.Text"/> where a character boundary falls.</summary>
    /// <param name="text">The page's text.</param>
    /// <param name="boundary">The boundary before character <c>n</c>, from 0 through <see cref="PageTextSnapshot.CharCount"/>.</param>
    /// <returns>The offset. For a character that prints nothing, it's the offset of the next text that does.</returns>
    /// <exception cref="PdfException"><c>InvalidArg</c>, with <see cref="PdfException.NativeStatus"/> 2: the character map is malformed or <paramref name="boundary"/> is past <see cref="PageTextSnapshot.CharCount"/>.</exception>
    public static Utf16Offset GetTextOffset(PageTextSnapshot text, PdfCharIndex boundary)
        => new(Wire.Helper(5, new { text, boundary }).Result.GetUInt32());
}
