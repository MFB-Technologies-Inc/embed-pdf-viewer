using EmbedPDF;

namespace DocsSamples;

public static class Annotations
{
    public static async Task Create(PdfViewer viewer, DocumentInfo document, PageRef page)
    {
        #region create
        // Annotation needs the Interaction plugin installed beside it.
        using var annotations = await viewer.GetAnnotationAsync(document);

        // Wait for the plugin to finish reading the document's existing annotations.
        await annotations.WhenSyncedAsync();

        // Geometry is page space: PDF points from the top left, y down.
        var square = await annotations.CreateAsync(
            new SquareAnnotationDraft(new PdfRect(72, 72, 144, 72))
            {
                Color = new AnnotationColor(220, 40, 40),
                StrokeWidth = 2,
                Contents = "Check this figure",
            },
            page);

        var note = await annotations.CreateAsync(new NoteAnnotationDraft(new PdfRect(300, 72, 24, 24)) { Contents = "Approved" }, page);
        #endregion
    }

    public static async Task HighlightHit(AnnotationCapability annotations, SearchHit hit)
    {
        #region highlight-hit
        // Highlight a search hit by turning its bounds into a quad.
        if (hit.Bounds is { } bounds)
        {
            await annotations.CreateAsync(
                new HighlightAnnotationDraft([new PdfQuad(bounds)]) { Color = new AnnotationColor(255, 220, 0) },
                hit.Page);
        }
        #endregion
    }

    public static async Task List(AnnotationCapability annotations, PageRef page)
    {
        #region list
        var squares = await annotations.ListAsync(new AnnotationFilter { Subtype = AnnotationSubtype.Square, Pages = [page] });
        foreach (var annotation in squares)
        {
            Console.WriteLine($"{annotation.Subtype.Value} at {annotation.Rect}: {annotation.Contents}");
        }
        #endregion
    }

    public static async Task Update(AnnotationCapability annotations, AnnotationRef square)
    {
        #region update
        // A patch changes only the members you set. JsonNullable<T>.Null removes a value.
        await annotations.UpdateAsync(square, new SquareAnnotationPatch
        {
            Color = new AnnotationColor(40, 120, 220),
            InteriorColor = JsonNullable<AnnotationColor>.Null,
            Contents = "Checked",
        });

        await annotations.DeleteAsync(square);
        #endregion
    }

    public static async Task Events(AnnotationCapability annotations, CancellationToken stop)
    {
        #region events
        await foreach (var change in annotations.ObserveEvents(stop))
        {
            switch (change)
            {
                case AnnotationEvent.Created created:
                    Console.WriteLine($"created {created.Annotation.Subtype.Value}");
                    break;
                case AnnotationEvent.Deleted deleted:
                    Console.WriteLine($"deleted {deleted.Refs.Count}");
                    break;
                case AnnotationEvent.WriteFailed failed:
                    Console.WriteLine($"a write failed: {failed.Error.Message}");
                    break;
            }
        }
        #endregion
    }
}
