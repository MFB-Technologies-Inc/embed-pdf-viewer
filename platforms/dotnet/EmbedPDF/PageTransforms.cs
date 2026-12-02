namespace EmbedPDF.Engine;

/// <summary>
/// The page layout math a viewer uses: a page's view and device sizes at a
/// zoom, and mapping between page space and view pixels.
/// </summary>
/// <remarks>
/// It runs synchronously on your thread and needs the native library but no
/// <see cref="PdfEngine"/>. View pixels are measured from the top-left corner
/// of the turned page, with y pointing down.
/// </remarks>
public static class PageTransforms
{
    /// <summary>Lays out one page and maps points and rectangles between page space and view pixels.</summary>
    /// <param name="input">The page, its turn, and the scales.</param>
    /// <param name="pagePoints">Points in page space to map into view pixels, or <see langword="null"/> for none.</param>
    /// <param name="pageRects">Rectangles in page space to map into view pixels, or <see langword="null"/> for none.</param>
    /// <param name="viewPoints">Points in view pixels to map into page space, such as a pointer to hit-test, or <see langword="null"/> for none.</param>
    /// <param name="viewRects">Rectangles in view pixels to map into page space, or <see langword="null"/> for none.</param>
    /// <returns>The layout's metrics and each list mapped, in the order given.</returns>
    /// <exception cref="PdfException"><c>InvalidArg</c>, with <see cref="PdfException.NativeStatus"/> 2: a size, scale or ratio in <paramref name="input"/> isn't finite and positive, a coordinate isn't finite, or the layout or a mapped value overflows.</exception>
    /// <exception cref="System.Text.Json.JsonException"><see cref="PageTransformInput.Rotation"/> isn't a defined value.</exception>
    public static PageTransformResult Apply(PageTransformInput input, IReadOnlyList<PagePoint>? pagePoints = null, IReadOnlyList<PageRect>? pageRects = null, IReadOnlyList<PagePoint>? viewPoints = null, IReadOnlyList<PageRect>? viewRects = null)
        => Wire.Read<PageTransformResult>(Wire.Helper(6, new { input, pagePoints = pagePoints ?? [], pageRects = pageRects ?? [], viewPoints = viewPoints ?? [], viewRects = viewRects ?? [] }).Result);
}
