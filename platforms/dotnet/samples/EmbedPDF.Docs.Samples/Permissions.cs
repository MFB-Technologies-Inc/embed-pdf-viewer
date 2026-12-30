using EmbedPDF;

namespace DocsSamples;

public static class Permissions
{
    public static async Task ReadOnly()
    {
        #region read-only
        // Everything not in the list is refused: no edits, no copying, no saving.
        await using var viewer = await PdfViewer.CreateAsync(new PdfViewerOptions
        {
            Scope =
            [
                "doc.open",
                "doc.render",
                "doc.text.select",
                "doc.text.search",
                "doc.annotate.read",
                "doc.forms.read",
            ],
            Render = new RenderConfig(),
            Search = new SearchConfig(),
        });
        #endregion
    }

    public static async Task ViewOnly(PdfViewer viewer, DocumentInfo document, Action<string> showLabel)
    {
        #region view-only
        // The permissions behind the tools your app has.
        DocumentPermission[] edits =
        [
            DocumentPermission.AnnotationsCreate,
            DocumentPermission.FormsFill,
            DocumentPermission.Sign,
            DocumentPermission.PagesAssemble,
            DocumentPermission.OutlineModify,
            DocumentPermission.AttachmentsModify,
            DocumentPermission.MetadataModify,
        ];
        var canEdit = false;
        foreach (var edit in edits) canEdit |= await viewer.AllowsAsync(edit, document);
        if (!canEdit) showLabel("View only");
        #endregion
    }

    public static async Task NameWhatYouGrant()
    {
        #region override-flags
        // Follow the file's flags, and allow copying whatever they say.
        await using var viewer = await PdfViewer.CreateAsync(new PdfViewerOptions
        {
            Scope = ["pdf.permissions", "doc.text.copy", "doc.download"],
            Render = new RenderConfig(),
        });
        #endregion
    }

    public static async Task OwnAnnotations(string userId, string displayName)
    {
        #region own-annotations
        // This person sees every annotation, and changes or deletes only their own.
        await using var viewer = await PdfViewer.CreateAsync(new PdfViewerOptions
        {
            Scope =
            [
                "doc.open",
                "doc.render",
                "doc.annotate.read",
                "annotations:create:self",
                "annotations:update:self",
                "annotations:delete:self",
                "doc.download",
            ],
            Identity = new SyncIdentity(userId) { DisplayName = displayName },
            Render = new RenderConfig(),
            Interaction = true,
            Annotation = "",
        });
        #endregion
    }

    public static async Task FillOneGroup()
    {
        #region fill-one-group
        // The buyer fills in and signs the buyer's fields, and only reads the rest.
        await using var viewer = await PdfViewer.CreateAsync(new PdfViewerOptions
        {
            Scope =
            [
                "doc.open",
                "doc.render",
                "fields:fill:group=buyer",
                "fields:sign:group=buyer",
                "doc.download",
            ],
            Render = new RenderConfig(),
            Interaction = true,
            Form = new FormConfig(),
            Signature = new SignatureConfig(),
        });
        #endregion
    }

    public static async Task<IReadOnlyList<AnnotationInfo>> Editable(AnnotationCapability annotations)
    {
        #region per-annotation
        // One answer per annotation: the scope, the identity and the annotation's lock together.
        await annotations.WhenSyncedAsync();
        var editable = new List<AnnotationInfo>();
        foreach (var annotation in await annotations.ListAsync())
        {
            if (await annotations.CanUpdateAsync(annotation.AnnotationRef))
            {
                editable.Add(annotation);
            }
        }
        #endregion
        return editable;
    }
}
