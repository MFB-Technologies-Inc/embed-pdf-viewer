using System.Collections.Immutable;
using System.Text.Json;
namespace EmbedPDF.Engine;

/// <summary>An open PDF, from <see cref="PdfEngine.OpenAsync"/>.</summary>
/// <remarks>
/// <para>
/// Every member is safe to call from any thread. Each call goes to its
/// engine's queue, so it waits behind the engine's other work and counts
/// against the engine's limits. What a read returns is a plain value with no
/// tie to the engine, and it stays valid after the document closes.
/// </para>
/// <para>
/// Dispose the document to close it and free the engine's copy of its bytes.
/// The close runs after every request the engine accepted before it, and it
/// skips the request limits. Disposing the engine closes the document too.
/// </para>
/// </remarks>
public sealed class PdfDocument : IAsyncDisposable
{
    readonly object gate = new();
    readonly PdfEngine engine;
    readonly ulong document;
    Task? disposed;
    // The first listing. This facade has no operation that changes the page list.
    ImmutableArray<PageInfo>? pages;
    internal PdfDocument(PdfEngine engine, ulong document) { this.engine = engine; this.document = document; }
    Task<WireResult> Call(uint operation, object args, CancellationToken cancellation)
    {
        lock (gate)
        {
            if (disposed != null) return Task.FromException<WireResult>(new ObjectDisposedException(nameof(PdfDocument)));
            return engine.Enqueue(document, operation, args, null, cancellation);
        }
    }
    /// <summary>Lists the document's pages, in order.</summary>
    /// <remarks>
    /// The first call asks the engine. Later calls return the same list
    /// without a trip to the engine, since nothing here changes the pages.
    /// The other page reads call this first to turn a
    /// <see cref="PageIndex"/> into a page.
    /// </remarks>
    /// <param name="cancellationToken">Cancels the listing.</param>
    /// <returns>One entry per page; entry <c>n</c> has <see cref="PageInfo.Index"/> <c>n</c>.</returns>
    /// <exception cref="PdfException">The engine refused the listing, or the queue is full (<c>Busy</c>).</exception>
    /// <exception cref="ObjectDisposedException">The document or its engine is disposed.</exception>
    /// <exception cref="OperationCanceledException"><paramref name="cancellationToken"/> fired first.</exception>
    public async Task<ImmutableArray<PageInfo>> GetPagesAsync(CancellationToken cancellationToken = default)
    {
        lock (gate)
        {
            // A listed document refuses as an unlisted one would.
            if (pages is { } listed)
            {
                if (disposed != null) throw new ObjectDisposedException(nameof(PdfDocument));
                cancellationToken.ThrowIfCancellationRequested();
                if (engine.IsClosing) throw new ObjectDisposedException(nameof(PdfEngine));
                return listed;
            }
        }
        var read = Wire.Read<ImmutableArray<PageInfo>>((await Call(3, new { }, cancellationToken).ConfigureAwait(false)).Result.GetProperty("pages"));
        lock (gate) return pages ??= read;
    }
    async Task<PageReference> Page(PageIndex index, CancellationToken cancellation)
    {
        var pages = await GetPagesAsync(cancellation).ConfigureAwait(false);
        if (index.Value >= (uint)pages.Length) throw new ArgumentOutOfRangeException(nameof(index));
        return pages[(int)index.Value].Reference;
    }
    /// <summary>Reads a page's text and its character map.</summary>
    /// <param name="page">The page.</param>
    /// <param name="cancellationToken">Cancels the read.</param>
    /// <returns>The text, which the <see cref="TextGeometry"/> helpers slice and convert.</returns>
    /// <exception cref="ArgumentOutOfRangeException"><paramref name="page"/> is past the last page.</exception>
    /// <exception cref="PdfException">The engine refused the read, or the queue is full (<c>Busy</c>).</exception>
    /// <exception cref="ObjectDisposedException">The document or its engine is disposed.</exception>
    /// <exception cref="OperationCanceledException"><paramref name="cancellationToken"/> fired first.</exception>
    public async Task<PageTextSnapshot> GetTextAsync(PageIndex page, CancellationToken cancellationToken = default)
    {
        var reference = await Page(page, cancellationToken).ConfigureAwait(false);
        return Wire.Read<PageTextSnapshot>((await Call(4, new { page = reference }, cancellationToken).ConfigureAwait(false)).Result);
    }
    /// <summary>Reads where each of a page's characters is, in page space.</summary>
    /// <param name="page">The page.</param>
    /// <param name="cancellationToken">Cancels the read.</param>
    /// <returns>The geometry, which <see cref="TextGeometry"/> turns into highlight segments and character quads.</returns>
    /// <exception cref="ArgumentOutOfRangeException"><paramref name="page"/> is past the last page.</exception>
    /// <exception cref="PdfException">The engine refused the read, or the queue is full (<c>Busy</c>).</exception>
    /// <exception cref="ObjectDisposedException">The document or its engine is disposed.</exception>
    /// <exception cref="OperationCanceledException"><paramref name="cancellationToken"/> fired first.</exception>
    public async Task<PageGeometrySnapshot> GetGeometryAsync(PageIndex page, CancellationToken cancellationToken = default)
    {
        var reference = await Page(page, cancellationToken).ConfigureAwait(false);
        return Wire.Read<PageGeometrySnapshot>((await Call(5, new { page = reference }, cancellationToken).ConfigureAwait(false)).Result);
    }
    /// <summary>Draws a page, or part of it, into RGBA pixels.</summary>
    /// <remarks>
    /// The output is <see cref="RenderOptions.Region"/> (or the crop box)
    /// times <see cref="RenderOptions.Scale"/>, rounded to whole pixels and at
    /// least 1 by 1, with width and height swapped for a 90 or 270 degree
    /// <see cref="RenderOptions.Rotation"/>. Cancellation is checked between
    /// slices of the drawing, so it can stop a large render partway.
    /// </remarks>
    /// <param name="page">The page.</param>
    /// <param name="options">What to draw and how big.</param>
    /// <param name="cancellationToken">Cancels the render.</param>
    /// <returns>Straight-alpha RGBA pixels and the page area they show.</returns>
    /// <exception cref="ArgumentOutOfRangeException"><paramref name="page"/> is past the last page, or <see cref="RenderOptions.Background"/> isn't a defined value.</exception>
    /// <exception cref="PdfException">
    /// The output would pass <see cref="RenderOptions.MaxOutputPixels"/>, or
    /// the scale isn't finite and positive (<c>InvalidArg</c>); PDFium failed
    /// to draw (<c>RuntimeUnavailable</c>); or the queue is full
    /// (<c>Busy</c>).
    /// </exception>
    /// <exception cref="System.Text.Json.JsonException">The native side returned a raster this binding can't read.</exception>
    /// <exception cref="ObjectDisposedException">The document or its engine is disposed.</exception>
    /// <exception cref="OperationCanceledException"><paramref name="cancellationToken"/> fired first.</exception>
    public async Task<RgbaImage> RenderAsync(PageIndex page, RenderOptions options, CancellationToken cancellationToken = default)
    {
        if (!Enum.IsDefined(options.Background)) throw new ArgumentOutOfRangeException(nameof(options.Background));
        var reference = await Page(page, cancellationToken).ConfigureAwait(false);
        var args = new { page = reference, options = new { target = options.Region is { } region ? (object)new { kind = "rect", rect = region } : new { kind = "page" }, viewport = new { kind = "scale", options.Scale }, rotation = (int)options.Rotation, background = options.Background == RenderBackground.Transparent ? "transparent" : "white", options.IncludeAnnotations, options.IncludeFormFields, options.MaxOutputPixels } };
        var result = await Call(6, args, cancellationToken).ConfigureAwait(false);
        var raster = result.Result.GetProperty("raster");
        if (raster.GetProperty("color").GetString() != "rgba8" || raster.GetProperty("premultipliedAlpha").GetBoolean()) throw new JsonException("Expected straight-alpha RGBA8 raster");
        var width = raster.GetProperty("width").GetInt32(); var height = raster.GetProperty("height").GetInt32(); var stride = raster.GetProperty("stride").GetInt32();
        var payload = raster.GetProperty("data").GetProperty("payload").GetInt32();
        if (width <= 0 || height <= 0 || stride < checked(width * 4) || payload < 0 || payload >= result.Payloads.Length) throw new JsonException("Invalid raster layout");
        var bytes = result.Payloads[payload]; if (bytes.LongLength != (long)stride * height) throw new JsonException("Raster byte length disagrees with layout");
        return new(bytes, width, height, stride, Wire.Read<PageRect>(result.Result.GetProperty("area")));
    }
    /// <summary>Runs one bounded slice of a literal text search.</summary>
    /// <remarks>
    /// One call searches whole pages until it hits
    /// <see cref="SearchOptions.MaxPages"/> or
    /// <see cref="SearchOptions.MaxMatches"/>, so a long document takes
    /// several calls. Pass each slice's <see cref="SearchSlice.NextCursor"/>
    /// back in <see cref="SearchOptions.Cursor"/>, with the same query, until
    /// it's <see langword="null"/>.
    /// </remarks>
    /// <param name="options">The query, its flags and the slice's budget.</param>
    /// <param name="cancellationToken">Cancels the slice.</param>
    /// <returns>The matches this slice found and the cursor to continue from.</returns>
    /// <exception cref="ArgumentOutOfRangeException"><see cref="SearchOptions.StartingPage"/> is past the last page.</exception>
    /// <exception cref="PdfException">The cursor belongs to another query or document (<c>InvalidArg</c>), or the queue is full (<c>Busy</c>).</exception>
    /// <exception cref="ObjectDisposedException">The document or its engine is disposed.</exception>
    /// <exception cref="OperationCanceledException"><paramref name="cancellationToken"/> fired first.</exception>
    public async Task<SearchSlice> SearchLiteralAsync(SearchOptions options, CancellationToken cancellationToken = default)
    {
        PageReference? from = options.StartingPage is { } page ? await Page(page, cancellationToken).ConfigureAwait(false) : null;
        var request = new { text = options.Text, options.MatchCase, options.WholeWord, options.MatchDiacritics, options.IgnoreWhitespace, options.Snippets, from, options.Cursor, limit = new { pages = options.MaxPages, matches = options.MaxMatches } };
        return Wire.Read<SearchSlice>((await Call(7, new { request }, cancellationToken).ConfigureAwait(false)).Result);
    }
    /// <summary>
    /// Closes the document after the requests the engine accepted before this
    /// call. Later calls on the document throw
    /// <see cref="ObjectDisposedException"/>. Calling it again returns the same
    /// close.
    /// </summary>
    /// <returns>Completes when the engine has closed the document.</returns>
    public ValueTask DisposeAsync()
    {
        lock (gate)
        {
            if (disposed == null) disposed = engine.CloseDocument(document);
            return new(disposed);
        }
    }
}
