using System.Collections.Immutable;
using System.Text.Json;
using System.Text.Json.Serialization;
namespace EmbedPDF.Engine;

/// <summary>A zero-based position in a document's page list.</summary>
/// <param name="Value">The index, from 0.</param>
[JsonConverter(typeof(IndexConverter<PageIndex>))]
public readonly record struct PageIndex(uint Value);
/// <summary>
/// A position in a page's character space: the engine's own character list,
/// which geometry runs tile and selections address.
/// </summary>
/// <remarks>
/// Character space isn't the page text's UTF-16 offsets. A character that
/// prints nothing takes a slot here and no text, and a supplementary-plane
/// character takes one slot here and two UTF-16 units. Convert with
/// <see cref="TextGeometry.GetTextOffset"/> and
/// <see cref="TextGeometry.GetCharacterRange"/>.
/// </remarks>
/// <param name="Value">The index, from 0.</param>
[JsonConverter(typeof(IndexConverter<PdfCharIndex>))]
public readonly record struct PdfCharIndex(uint Value);
/// <summary>An offset into <see cref="PageTextSnapshot.Text"/>, in UTF-16 code units.</summary>
/// <param name="Value">The offset, from 0.</param>
[JsonConverter(typeof(IndexConverter<Utf16Offset>))]
public readonly record struct Utf16Offset(uint Value);
/// <summary>A run of characters in a page's character space.</summary>
/// <param name="Start">The first character.</param>
/// <param name="Count">How many characters, from <paramref name="Start"/>.</param>
public readonly record struct PdfCharRange(PdfCharIndex Start, uint Count);
/// <summary>A point in page space.</summary>
/// <remarks>
/// Page space is PDF units (1/72 inch, times the page's
/// <see cref="PageInfo.UserUnit"/>) from the top-left corner of the page's
/// crop box, with y pointing down. The page's own
/// <see cref="PageInfo.Rotation"/> never changes a coordinate. Every position
/// this package hands out or takes is in page space, except
/// <see cref="PageInfo.PdfCropBox"/>.
/// </remarks>
/// <param name="X">Distance right of the crop box's left edge.</param>
/// <param name="Y">Distance down from the crop box's top edge.</param>
public readonly record struct PagePoint(double X, double Y);
/// <summary>A size in PDF units.</summary>
/// <param name="Width">Horizontal extent in PDF units (points, 1/72 inch at a <see cref="PageInfo.UserUnit"/> of 1).</param>
/// <param name="Height">Vertical extent in PDF units.</param>
public readonly record struct PageSize(double Width, double Height);
/// <summary>A rectangle in page space (see <see cref="PagePoint"/>).</summary>
/// <param name="X">Left edge.</param>
/// <param name="Y">Top edge.</param>
/// <param name="Width">Horizontal extent in PDF units.</param>
/// <param name="Height">Vertical extent in PDF units, growing downward.</param>
public readonly record struct PageRect(double X, double Y, double Width, double Height);
/// <summary>
/// A rectangle in the file's own PDF user space: y points up, and the origin
/// is wherever the file puts it.
/// </summary>
/// <param name="Left">Left edge.</param>
/// <param name="Bottom">Bottom edge, the smaller y.</param>
/// <param name="Right">Right edge.</param>
/// <param name="Top">Top edge, the larger y.</param>
public readonly record struct PdfBox(double Left, double Bottom, double Right, double Top);
/// <summary>
/// Four corners in page space, for text that isn't axis-aligned. The corners
/// are named in the text's own upright frame, not by reading order and not
/// by where they land on the page: on a turned line
/// <paramref name="UpperLeft"/> needn't be the corner nearest the page's
/// top-left.
/// </summary>
/// <param name="UpperLeft">The top-left corner in the text's frame.</param>
/// <param name="UpperRight">The top-right corner in the text's frame.</param>
/// <param name="LowerLeft">The bottom-left corner in the text's frame.</param>
/// <param name="LowerRight">The bottom-right corner in the text's frame.</param>
public readonly record struct PageQuad(PagePoint UpperLeft, PagePoint UpperRight, PagePoint LowerLeft, PagePoint LowerRight);
/// <summary>A clockwise quarter turn.</summary>
[JsonConverter(typeof(RotationConverter))]
public enum PageRotation
{
    /// <summary>Upright.</summary>
    None = 0,
    /// <summary>90 degrees clockwise.</summary>
    Clockwise90 = 90,
    /// <summary>180 degrees.</summary>
    Clockwise180 = 180,
    /// <summary>270 degrees clockwise.</summary>
    Clockwise270 = 270,
}
/// <summary>A page's durable identity: its PDF indirect object number.</summary>
/// <remarks>
/// Unlike a <see cref="PageIndex"/>, a reference doesn't shift when pages
/// before it move. <see cref="SearchMatch.Page"/> names a page this way; find
/// its index by matching <see cref="PageInfo.Reference"/>.
/// </remarks>
/// <param name="Kind">The reference's form. The engine sends <c>objectNumber</c>.</param>
/// <param name="ObjectNumber">The page dictionary's object number, never 0.</param>
public sealed record PageReference(string Kind, uint ObjectNumber);
/// <summary>A page's five boundary boxes, in page space.</summary>
/// <remarks>
/// The engine fills a box the file leaves out with its PDF default (the crop
/// box defaults to the media box, the other three to the crop box) and cuts
/// each to the media box, so <paramref name="Crop"/> is always
/// <c>(0, 0, width, height)</c> and the media box can start at a negative
/// position.
/// </remarks>
/// <param name="Media">The media box: the whole sheet.</param>
/// <param name="Crop">The crop box: the visible page, which page space is measured from.</param>
/// <param name="Bleed">The bleed box, or <see langword="null"/> if the listing leaves it out.</param>
/// <param name="Trim">The trim box, or <see langword="null"/> if the listing leaves it out.</param>
/// <param name="Art">The art box, or <see langword="null"/> if the listing leaves it out.</param>
public sealed record PageBoxes(PageRect Media, PageRect Crop, PageRect? Bleed, PageRect? Trim, PageRect? Art);
/// <summary>One page, as <see cref="PdfDocument.GetPagesAsync"/> lists it.</summary>
/// <param name="Index">Its zero-based position. Display metadata, not identity.</param>
/// <param name="Reference">Its durable identity.</param>
/// <param name="Label">Its page label as the file writes it (<c>iv</c>, <c>A-3</c>), or <see langword="null"/> when it has none. An empty label reads as none.</param>
/// <param name="Size">The crop box's size in PDF units, never swapped for <paramref name="Rotation"/>.</param>
/// <param name="Rotation">The page's own turn (<c>/Rotate</c>). Page-space coordinates ignore it; pass it to <see cref="RenderOptions.Rotation"/> to draw the page as a viewer shows it.</param>
/// <param name="UserUnit">The page's <c>/UserUnit</c>, the size of one PDF unit in 1/72 inch; 1 when the file doesn't set one.</param>
/// <param name="Boxes">Its boundary boxes.</param>
/// <param name="PdfCropBox">The crop box in the file's own coordinates: where the page sits in the file.</param>
/// <param name="TabOrder">The order its annotations take keyboard focus in (<c>rows</c>, <c>columns</c>, <c>structure</c>, <c>annotations</c> or <c>widgets</c>), or <see langword="null"/> when the page doesn't say or says something PDF doesn't define.</param>
/// <param name="Actions">Its open and close actions as the engine's JSON, or <see langword="null"/> when it has neither.</param>
public sealed record PageInfo(PageIndex Index, [property: JsonPropertyName("ref")] PageReference Reference, string? Label, PageSize Size, PageRotation Rotation, double UserUnit, PageBoxes Boxes, PdfBox PdfCropBox, string? TabOrder, JsonElement? Actions);
// On the wire an anchor is a `[char, text]` pair, as the TypeScript sends it.
/// <summary>
/// One entry of a page's character map: from <paramref name="Character"/>
/// on, until the next anchor, character boundary <c>c</c> maps to text offset
/// <c>Text + (c - Character)</c>.
/// </summary>
/// <param name="Character">The first character the anchor covers.</param>
/// <param name="Text">That character's offset in the page text.</param>
[JsonConverter(typeof(CharMapAnchorConverter))]
public sealed record CharMapAnchor(PdfCharIndex Character, Utf16Offset Text);
/// <summary>A page's extracted text and the map between its character space and its UTF-16 offsets.</summary>
/// <remarks>
/// The snapshot is an immutable value with no tie to the engine, so it stays
/// valid after its document closes. Pass it to the <see cref="TextGeometry"/>
/// helpers to slice the text or convert between the two index spaces.
/// </remarks>
public sealed record PageTextSnapshot
{
    /// <summary>The whole page text in reading order.</summary>
    public required string Text { get; init; }
    /// <summary>The size of the page's character space, which needn't be the length of <see cref="Text"/>.</summary>
    public required uint CharCount { get; init; }
    /// <summary>
    /// The anchors where character space and text offsets diverge, in order.
    /// <see langword="null"/> or empty means they're the same: character
    /// <c>n</c> is <c>Text[n]</c>.
    /// </summary>
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)] public ImmutableArray<CharMapAnchor>? CharMap { get; init; }
}
/// <summary>One character's boxes in an upright run, in page space.</summary>
/// <param name="Loose">The full glyph cell from the font's metrics, the box selection is built from. All zeros when <paramref name="Empty"/>.</param>
/// <param name="Tight">The box that hugs the glyph's outline, or <see langword="null"/> for a space or an empty glyph.</param>
/// <param name="Space">The character is whitespace.</param>
/// <param name="Empty">The character has no box of its own.</param>
public sealed record UprightGlyph(PageRect Loose, PageRect? Tight, bool Space, bool Empty);
/// <summary>One character's cells in a turned or sheared run, as quads in page space.</summary>
/// <param name="Loose">The full glyph cell from the font's metrics. All zeros when <paramref name="Empty"/>.</param>
/// <param name="Tight">The cell that hugs the glyph's outline, or <see langword="null"/> for a space or an empty glyph.</param>
/// <param name="Space">The character is whitespace.</param>
/// <param name="Empty">The character has no box of its own.</param>
public sealed record OrientedGlyph(PageQuad Loose, PageQuad? Tight, bool Space, bool Empty);
/// <summary>
/// Contiguous characters that share a text object and an orientation: either
/// an <see cref="UprightRun"/> or an <see cref="OrientedRun"/>.
/// </summary>
/// <param name="Rect">An axis-aligned box around the whole run, for culling.</param>
/// <param name="Start">The run's first character. It covers one character per glyph from here.</param>
/// <param name="FontSize">The run's font size in PDF units, or <see langword="null"/> when the engine doesn't report one.</param>
[JsonConverter(typeof(GeometryRunConverter))]
public abstract record GeometryRun([property: JsonRequired] PageRect Rect, [property: JsonRequired] PdfCharIndex Start, double? FontSize);
/// <summary>A run of upright text, whose cells are rectangles.</summary>
/// <param name="Rect">An axis-aligned box around the whole run.</param>
/// <param name="Start">The run's first character.</param>
/// <param name="FontSize">The run's font size in PDF units, or <see langword="null"/>.</param>
/// <param name="Glyphs">One entry per character, in character order.</param>
public sealed record UprightRun(PageRect Rect, PdfCharIndex Start, double? FontSize, [property: JsonRequired] ImmutableArray<UprightGlyph> Glyphs) : GeometryRun(Rect, Start, FontSize);
/// <summary>A run of turned or sheared text, whose cells are quads.</summary>
/// <param name="Rect">An axis-aligned box around the whole run.</param>
/// <param name="Start">The run's first character.</param>
/// <param name="FontSize">The run's font size in PDF units, or <see langword="null"/>.</param>
/// <param name="Glyphs">One entry per character, in character order.</param>
/// <param name="Rotation">How far the text is turned from upright, in degrees clockwise from 0 up to 360: text that reads straight up the page is 270. Sheared text that isn't turned is 0.</param>
/// <param name="AscentFlip">The glyphs' ascent points opposite the run's turned up direction, as in mirrored text.</param>
public sealed record OrientedRun(PageRect Rect, PdfCharIndex Start, double? FontSize, [property: JsonRequired] ImmutableArray<OrientedGlyph> Glyphs, [property: JsonRequired] double Rotation, [property: JsonRequired] bool AscentFlip) : GeometryRun(Rect, Start, FontSize);
/// <summary>Where each character of a page is, in page space.</summary>
/// <remarks>
/// The runs tile the page's character space in order from character 0. Like
/// <see cref="PageTextSnapshot"/>, it's an immutable value that outlives its
/// document, and the <see cref="TextGeometry"/> helpers read it.
/// </remarks>
/// <param name="Runs">The page's runs, in character order.</param>
public sealed record PageGeometrySnapshot([property: JsonRequired] ImmutableArray<GeometryRun> Runs);
/// <summary>The part of a character range on one visual line: what to draw a highlight over.</summary>
/// <param name="Quad">The segment's exact corners, named in the line's own frame.</param>
/// <param name="Rect">An axis-aligned box around <paramref name="Quad"/>.</param>
/// <param name="Advance">The reading direction along the baseline, from the order of the glyphs: 1 when the text runs from the quad's left side to its right, -1 when it runs right to left.</param>
public sealed record TextSegment(PageQuad Quad, PageRect Rect, sbyte Advance);
/// <summary>A match with the text around it.</summary>
/// <param name="Before">The text just before the match.</param>
/// <param name="Match">The matched text as the page has it.</param>
/// <param name="After">The text just after the match.</param>
public sealed record SearchSnippet(string Before, [property: JsonPropertyName("match")] string Match, string After);
/// <summary>One search hit.</summary>
/// <param name="Page">The page it's on.</param>
/// <param name="Start">Its first character, in the page's character space.</param>
/// <param name="Count">How many characters it covers.</param>
/// <param name="Segments">One segment per visual line it covers, in page space.</param>
/// <param name="Snippet">The text around it, or <see langword="null"/> unless <see cref="SearchOptions.Snippets"/> is set.</param>
public sealed record SearchMatch(PageReference Page, PdfCharIndex Start, uint Count, ImmutableArray<TextSegment> Segments, SearchSnippet? Snippet);
/// <summary>One bounded slice of a search, as <see cref="PdfDocument.SearchLiteralAsync"/> returns it.</summary>
/// <param name="Matches">The matches this slice found, in scan order. A page's matches are never split across slices.</param>
/// <param name="NextCursor">Pass this as <see cref="SearchOptions.Cursor"/> to continue, or <see langword="null"/> when the scan is done.</param>
/// <param name="PagesSearched">Pages searched so far across the whole chain of slices, not just this one.</param>
/// <param name="PageCount">The document's page count.</param>
public sealed record SearchSlice(ImmutableArray<SearchMatch> Matches, string? NextCursor, uint PagesSearched, uint PageCount);
/// <summary>A literal text search, and how much of it one call may do.</summary>
/// <remarks>
/// <para>
/// Unless you set the flags, both the page text and the query fold before
/// they're compared: a whitespace run becomes one space, ligatures split,
/// accents drop and case folds, so <c>Cafe</c> finds <c>Café</c>. A query
/// that's empty or only whitespace matches nothing and searches no pages.
/// </para>
/// <para>
/// A call stops after <see cref="MaxPages"/> pages or
/// <see cref="MaxMatches"/> matches, whichever comes first. Keep calling with
/// <see cref="SearchSlice.NextCursor"/> in <see cref="Cursor"/> until it's
/// <see langword="null"/>.
/// </para>
/// </remarks>
/// <param name="Text">What to find.</param>
public sealed record SearchOptions(string Text)
{
    /// <summary>Compare case exactly instead of folding it.</summary>
    public bool MatchCase { get; init; }
    /// <summary>Only match where neither end touches another letter, digit or underscore.</summary>
    public bool WholeWord { get; init; }
    /// <summary>Keep accents and other combining marks instead of dropping them.</summary>
    public bool MatchDiacritics { get; init; }
    /// <summary>Drop whitespace from both the text and the query, so <c>foo bar</c> finds <c>foobar</c>.</summary>
    public bool IgnoreWhitespace { get; init; }
    /// <summary>Fill in each match's <see cref="SearchMatch.Snippet"/>.</summary>
    public bool Snippets { get; init; }
    /// <summary>
    /// The page to start at, wrapping past the last page to the first, or
    /// <see langword="null"/> for the first page. When <see cref="Cursor"/>
    /// is set the cursor decides where the scan resumes, but
    /// <see cref="PdfDocument.SearchLiteralAsync"/> still checks this page
    /// first and throws <see cref="ArgumentOutOfRangeException"/> for a page
    /// past the last.
    /// </summary>
    public PageIndex? StartingPage { get; init; }
    /// <summary>The previous slice's <see cref="SearchSlice.NextCursor"/>, or <see langword="null"/> to start a new scan. A cursor only continues the query and document it came from.</summary>
    public string? Cursor { get; init; }
    /// <summary>The most pages one call searches. The engine clamps it to 1 through 256.</summary>
    public uint MaxPages { get; init; } = 64;
    /// <summary>
    /// The matches after which a call stops searching further pages. The page
    /// that reaches it still returns all its matches, so a slice can hold
    /// more. The engine clamps it to 1 through 1,024.
    /// </summary>
    public uint MaxMatches { get; init; } = 256;
}
/// <summary>What a render paints under the page.</summary>
public enum RenderBackground
{
    /// <summary>Opaque white.</summary>
    White,
    /// <summary>Nothing: alpha is 0 wherever the page draws nothing.</summary>
    Transparent,
}
/// <summary>What <see cref="PdfDocument.RenderAsync"/> draws and how big.</summary>
public sealed record RenderOptions
{
    /// <summary>The part of the page to draw, in page space, or <see langword="null"/> for the whole crop box.</summary>
    public PageRect? Region { get; init; }
    /// <summary>
    /// Output pixels per PDF unit. Fold the display's pixel density into it:
    /// 2 on a 2x screen draws the page at its natural size there.
    /// </summary>
    public double Scale { get; init; } = 1;
    /// <summary>
    /// A clockwise turn of the output. The page's own
    /// <see cref="PageInfo.Rotation"/> isn't applied for you; pass it here to
    /// draw the page as a viewer shows it.
    /// </summary>
    public PageRotation Rotation { get; init; }
    /// <summary>What to paint under the page.</summary>
    public RenderBackground Background { get; init; }
    /// <summary>Draw the page's annotations from their appearances. <see langword="null"/> draws them.</summary>
    public bool? IncludeAnnotations { get; init; }
    /// <summary>Draw form fields' widgets. <see langword="null"/> draws them unless <see cref="IncludeAnnotations"/> is <see langword="false"/>.</summary>
    public bool? IncludeFormFields { get; init; }
    /// <summary>
    /// The most pixels the output may have. A render whose width times height
    /// exceeds it fails before anything is allocated. The engine lowers it to
    /// <see cref="NativeLimits.MaxOutputPixels"/> and to what its result
    /// budgets can hold.
    /// </summary>
    public ulong MaxOutputPixels { get; init; } = 16_777_216;
}
/// <summary>A rendered page: 8-bit RGBA pixels with straight (not premultiplied) alpha.</summary>
/// <remarks>
/// The image owns its bytes and has no tie to the engine, so it outlives the
/// document and the engine, and it's safe to share across threads.
/// </remarks>
public sealed class RgbaImage
{
    internal RgbaImage(byte[] bytes, int width, int height, int stride, PageRect area) { Bytes = bytes; Width = width; Height = height; Stride = stride; Area = area; }
    /// <summary>The pixels, rows top to bottom, red, green, blue, alpha in memory order. Exactly <see cref="Stride"/> times <see cref="Height"/> bytes.</summary>
    public ReadOnlyMemory<byte> Bytes { get; }
    /// <summary>Pixels a row.</summary>
    public int Width { get; }
    /// <summary>Pixel rows, top to bottom.</summary>
    public int Height { get; }
    /// <summary>Bytes from one row to the next. At least <see cref="Width"/> times 4; address rows by it.</summary>
    public int Stride { get; }
    /// <summary>The part of the page the image shows, in page space, before <see cref="RenderOptions.Rotation"/>.</summary>
    public PageRect Area { get; }
}
/// <summary>A font file the engine registers when it starts, before it takes any request.</summary>
/// <param name="Key">A name for the font. Two startup fonts with one key fail <see cref="PdfEngine.CreateAsync"/> with <c>InvalidArg</c> (<see cref="PdfException.NativeStatus"/> 2).</param>
/// <param name="Bytes">The font file. The engine copies it, so you can reuse the memory once <see cref="PdfEngine.CreateAsync"/> finishes.</param>
public sealed record StartupFont(string Key, ReadOnlyMemory<byte> Bytes)
{
    /// <summary>The family to register it under. Empty reads the family from the font.</summary>
    public string FamilyName { get; init; } = "";
    /// <summary>Its weight, such as 400 for regular or 700 for bold. 0 reads it from the font.</summary>
    public int Weight { get; init; }
    /// <summary>Whether it's italic, or <see langword="null"/> to read that from the font.</summary>
    public bool? Italic { get; init; }
    /// <summary>Also add it to the engine's glyph-fallback chain, the fonts tried for characters a page's own fonts can't draw.</summary>
    public bool Fallback { get; init; }
}
/// <summary>
/// The native engine's budgets. A request that would exceed one fails with a
/// <see cref="PdfException"/> rather than growing without bound.
/// </summary>
/// <remarks>
/// Every value must be positive. The byte budgets may be at most
/// <see cref="uint.MaxValue"/>, <see cref="MaxPendingJobs"/> at most 65,535 and
/// <see cref="MaxOutputPixels"/> at most a quarter of
/// <see cref="uint.MaxValue"/>; <see cref="PdfEngine.CreateAsync"/> fails with
/// <c>InvalidArg</c> (<see cref="PdfException.NativeStatus"/> 2) otherwise. The budgets don't cover PDFium's own
/// allocations.
/// </remarks>
public sealed record NativeLimits
{
    /// <summary>
    /// Jobs the native engine holds at once. This package keeps one native job
    /// in flight at a time (it submits, waits and releases before the next), so
    /// no positive value is ever reached; queueing is
    /// <see cref="PdfEngineOptions.MaxPendingRequests"/>'s job. Past
    /// <see cref="MaxPendingJobs"/>, the native side would refuse a submit with
    /// <see cref="PdfException.NativeStatus"/> 5 and the code
    /// <c>InvalidArg</c>.
    /// </summary>
    public uint MaxPendingJobs { get; init; } = 16;
    /// <summary>The largest JSON argument a request may carry, in bytes.</summary>
    public ulong MaxJsonBytes { get; init; } = 8 * 1024 * 1024;
    /// <summary>The largest binary payload, such as a PDF to open or a startup font, in bytes.</summary>
    public ulong MaxPayloadBytes { get; init; } = 256 * 1024 * 1024;
    /// <summary>Input bytes waiting in accepted jobs at once.</summary>
    public ulong MaxQueuedInputBytes { get; init; } = 256 * 1024 * 1024;
    /// <summary>Input bytes the engine keeps: the startup fonts plus every open document's PDF bytes. An open past it fails with <c>PayloadTooLarge</c>.</summary>
    public ulong MaxRetainedInputBytes { get; init; } = 1024 * 1024 * 1024;
    /// <summary>The largest single result, such as one rendered page, in bytes.</summary>
    public ulong MaxResultBytes { get; init; } = 256 * 1024 * 1024;
    /// <summary>Result bytes held at once before callers copy them out.</summary>
    public ulong MaxRetainedResultBytes { get; init; } = 512 * 1024 * 1024;
    /// <summary>The most pixels one render may have, whatever <see cref="RenderOptions.MaxOutputPixels"/> asks for.</summary>
    public ulong MaxOutputPixels { get; init; } = 16_777_216;
}
/// <summary>How a <see cref="PdfEngine"/> starts and how much work it queues.</summary>
public sealed record PdfEngineOptions
{
    /// <summary>
    /// Requests that may wait or run at once. Past it, a call fails at once
    /// with a <see cref="PdfException"/> whose <see cref="PdfException.Code"/>
    /// is <c>Busy</c>. Must be positive.
    /// </summary>
    public int MaxPendingRequests { get; init; } = 16;
    /// <summary>
    /// Bytes of arguments and payloads that may wait at once, counting each
    /// request's JSON and its payloads plus 4 bytes of framing apiece. Past
    /// it, a call fails with <c>Busy</c>. Must be positive.
    /// </summary>
    public long MaxQueuedBytes { get; init; } = 256 * 1024 * 1024;
    /// <summary>The native engine's own budgets.</summary>
    public NativeLimits Limits { get; init; } = new();
    /// <summary>Fonts to register, in order, before the engine takes its first request: at most 64. Default or empty registers none.</summary>
    public ImmutableArray<StartupFont> StartupFonts { get; init; } = [];
}
/// <summary>What <see cref="PageTransforms.Apply"/> lays out: one page at one zoom on one display.</summary>
/// <param name="PageSize">The page's unturned size in PDF units, <see cref="PageInfo.Size"/>. Fold a <see cref="PageInfo.UserUnit"/> other than 1 into <paramref name="Scale"/> and <paramref name="BaseScale"/> instead of the size.</param>
/// <param name="Rotation">The turn to show it at.</param>
/// <param name="Scale">View pixels per PDF unit.</param>
/// <param name="Dpr">Device pixels per view pixel.</param>
/// <param name="BaseScale">View pixels per PDF unit at 100% zoom, or <see langword="null"/> for <paramref name="Scale"/>.</param>
public sealed record PageTransformInput(PageSize PageSize, PageRotation Rotation, double Scale, double Dpr, double? BaseScale = null);
/// <summary>A page's sizes and scales in view and device pixels.</summary>
/// <param name="ViewWidth">The turned page's width in view pixels: <paramref name="ContentHeight"/> for a 90 or 270 degree turn.</param>
/// <param name="ViewHeight">The turned page's height in view pixels.</param>
/// <param name="ContentWidth">The unturned page's width in view pixels: <paramref name="DeviceWidth"/> over the device pixel ratio.</param>
/// <param name="ContentHeight">The unturned page's height in view pixels.</param>
/// <param name="DeviceWidth">The unturned page's width in device pixels, rounded to a whole pixel and at least 1. Render at this size.</param>
/// <param name="DeviceHeight">The unturned page's height in device pixels, from <paramref name="DeviceWidth"/> and the page's aspect ratio, rounded and at least 1.</param>
/// <param name="RenderScale">Device pixels per PDF unit after rounding: <see cref="RenderOptions.Scale"/> for a render that fills <paramref name="DeviceWidth"/>.</param>
/// <param name="ViewScale">View pixels per PDF unit after rounding.</param>
/// <param name="BaseScale">View pixels per PDF unit at 100% zoom.</param>
/// <param name="Zoom"><paramref name="ViewScale"/> over <paramref name="BaseScale"/>.</param>
/// <param name="Rotation">The page's turn from the input: 0, 90, 180 or 270 degrees clockwise.</param>
/// <param name="CssMatrix">The page-to-view matrix as a CSS <c>matrix(a, b, c, d, e, f)</c> string.</param>
public sealed record TransformMetrics(double ViewWidth, double ViewHeight, double ContentWidth, double ContentHeight, double DeviceWidth, double DeviceHeight, double RenderScale, double ViewScale, double BaseScale, double Zoom, PageRotation Rotation, string CssMatrix);
/// <summary>What <see cref="PageTransforms.Apply"/> returns: the metrics and each list mapped.</summary>
/// <param name="Transform">The page's sizes and scales.</param>
/// <param name="PageToView">The page points, in view pixels, in the order given.</param>
/// <param name="PageRectsToView">The page rectangles, as axis-aligned rectangles in view pixels.</param>
/// <param name="ViewToPage">The view points, in page space.</param>
/// <param name="ViewRectsToPage">The view rectangles, as axis-aligned rectangles in page space.</param>
public sealed record PageTransformResult(TransformMetrics Transform, ImmutableArray<PagePoint> PageToView, ImmutableArray<PageRect> PageRectsToView, ImmutableArray<PagePoint> ViewToPage, ImmutableArray<PageRect> ViewRectsToPage);
/// <summary>What the engine throws when the native side refuses a call.</summary>
/// <remarks>
/// <para>
/// <see cref="Code"/> names the failure. A full managed queue is
/// <c>Busy</c>. Most refusals carry the engine's error code
/// (<c>InvalidArg</c>, <c>PayloadTooLarge</c>, <c>DocPasswordRequired</c>,
/// <c>DocPasswordIncorrect</c>, <c>DocOpenFailed</c>). When the native call
/// also returned a status with its error, as creating an engine, submitting a
/// request and the <see cref="TextGeometry"/> and
/// <see cref="PageTransforms"/> helpers do, <see cref="NativeStatus"/> carries
/// it: a refused create is <c>InvalidArg</c> with status 2. Only a native call
/// that returns a bare status with no error (a job wait that returns no
/// result, closing the engine) puts the status name in <see cref="Code"/>: <c>Timeout</c>,
/// <c>InvalidHandle</c>, <c>Closed</c>, <c>Panicked</c> and the rest.
/// </para>
/// <para>
/// A canceled call throws <see cref="OperationCanceledException"/> instead,
/// a call on a disposed engine or document throws
/// <see cref="ObjectDisposedException"/>, and a page index past the last page
/// throws <see cref="ArgumentOutOfRangeException"/>.
/// </para>
/// </remarks>
public sealed class PdfException : Exception
{
    /// <summary>The failure's name, such as <c>Busy</c> or <c>DocPasswordIncorrect</c>. Match on this, not on the message.</summary>
    public string Code { get; }
    /// <summary>The C ABI status number when the native call returned one (2 for an invalid argument, 6 for a budget), or <see langword="null"/> when a finished request answered with an error and no status, and for the binding's own <c>AbiMismatch</c> and <c>InvalidHandle</c>. The managed <c>Busy</c> uses 5.</summary>
    public uint? NativeStatus { get; }
    internal PdfException(string code, string message, uint? status = null) : base(message) { Code = code; NativeStatus = status; }
}

internal sealed class IndexConverter<T> : JsonConverter<T> where T : struct
{
    public override T Read(ref Utf8JsonReader reader, Type type, JsonSerializerOptions options) => (T)(object)(typeof(T) == typeof(PageIndex) ? (object)new PageIndex(reader.GetUInt32()) : typeof(T) == typeof(PdfCharIndex) ? new PdfCharIndex(reader.GetUInt32()) : new Utf16Offset(reader.GetUInt32()));
    public override void Write(Utf8JsonWriter writer, T value, JsonSerializerOptions options) => writer.WriteNumberValue(value switch { PageIndex i => i.Value, PdfCharIndex i => i.Value, Utf16Offset i => i.Value, _ => throw new JsonException("Unknown index unit") });
}
internal sealed class CharMapAnchorConverter : JsonConverter<CharMapAnchor>
{
    public override CharMapAnchor Read(ref Utf8JsonReader reader, Type type, JsonSerializerOptions options)
    {
        if (reader.TokenType != JsonTokenType.StartArray) throw new JsonException("Expected a [char, text] anchor pair");
        if (!reader.Read() || reader.TokenType != JsonTokenType.Number) throw new JsonException("Expected anchor char index");
        var character = reader.GetUInt32();
        if (!reader.Read() || reader.TokenType != JsonTokenType.Number) throw new JsonException("Expected anchor text offset");
        var text = reader.GetUInt32();
        if (!reader.Read() || reader.TokenType != JsonTokenType.EndArray) throw new JsonException("Expected a [char, text] anchor pair");
        return new(new(character), new(text));
    }
    public override void Write(Utf8JsonWriter writer, CharMapAnchor value, JsonSerializerOptions options)
    {
        writer.WriteStartArray(); writer.WriteNumberValue(value.Character.Value); writer.WriteNumberValue(value.Text.Value); writer.WriteEndArray();
    }
}
internal sealed class GeometryRunConverter : JsonConverter<GeometryRun>
{
    public override GeometryRun Read(ref Utf8JsonReader reader, Type type, JsonSerializerOptions options)
    {
        using var doc = JsonDocument.ParseValue(ref reader); var json = doc.RootElement;
        if (json.TryGetProperty("kind", out _)) throw new JsonException("Unknown required geometry run variant");
        if (json.TryGetProperty("rotation", out _)) return json.Deserialize<OrientedRun>(options) ?? throw new JsonException("Missing oriented run");
        return json.Deserialize<UprightRun>(options) ?? throw new JsonException("Missing upright run");
    }
    public override void Write(Utf8JsonWriter writer, GeometryRun value, JsonSerializerOptions options)
    {
        if (value is OrientedRun oriented) JsonSerializer.Serialize(writer, oriented, options);
        else if (value is UprightRun upright) JsonSerializer.Serialize(writer, upright, options);
        else throw new JsonException("Unknown required geometry run variant");
    }
}

internal sealed class RotationConverter : JsonConverter<PageRotation>
{
    public override PageRotation Read(ref Utf8JsonReader reader, Type type, JsonSerializerOptions options)
    {
        var rotation = reader.GetDouble();
        return rotation switch { 0 => PageRotation.None, 90 => PageRotation.Clockwise90, 180 => PageRotation.Clockwise180, 270 => PageRotation.Clockwise270, _ => throw new JsonException("Expected quarter-turn rotation") };
    }
    public override void Write(Utf8JsonWriter writer, PageRotation value, JsonSerializerOptions options)
    {
        if (!Enum.IsDefined(value)) throw new JsonException("Expected quarter-turn rotation");
        writer.WriteNumberValue((int)value);
    }
}
