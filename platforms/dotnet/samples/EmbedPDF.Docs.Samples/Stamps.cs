using System.Text.Json.Nodes;
using EmbedPDF;

namespace DocsSamples;

public static class Stamps
{
    public static async Task<AnnotationRef> Place(AnnotationCapability annotations, Stream image, PageRef page)
    {
        #region place-picture
        using var drafts = annotations.GetDrafts();

        // PNG, JPEG or a one-page PDF. The engine tells which from the bytes.
        var source = await AnnotationStampSource.FromStreamAsync(image);
        var stamp = await drafts.PlaceStampAsync(
            source with { Name = "Approved" },
            new AnnotationStampPlacement(page, new PdfPoint(200, 300)),
            targetWidth: 150);
        #endregion
        return stamp;
    }

    public static async Task PageAsStamp(
        PdfViewer viewer, DocumentInfo source, PageRef from, AnnotationCapability annotations, PageRef page)
    {
        #region page-as-stamp
        using var pageEdit = await viewer.GetPageEditAsync(source);
        var onePage = await pageEdit.ExtractAsync([from]);

        using var drafts = annotations.GetDrafts();
        await drafts.PlaceStampAsync(
            new AnnotationStampSource(onePage),
            new AnnotationStampPlacement(page, new PdfPoint(200, 300)),
            targetWidth: 150);
        #endregion
    }

    public static async Task Change(AnnotationCapability annotations, AnnotationRef stamp)
    {
        #region change-stamp
        await annotations.UpdateAsync(stamp, new StampAnnotationPatch
        {
            Box = new PdfRect(72, 100, 300, 90),
            Fit = AnnotationStampFit.Cover,
            Opacity = 0.6,
            Rotation = 15.0,
        });
        #endregion
    }

    public static async Task<IReadOnlyList<StampAsset>> Import(PdfViewer viewer, ReadOnlyMemory<byte> libraryPdf)
    {
        #region import-library
        // Libraries belong to the viewer, so every open document sees them.
        using var stamps = await viewer.GetStampsAsync();

        // Name is only for a PDF with no title of its own.
        var library = await stamps.ImportLibraryAsync(libraryPdf, new StampImportOptions { Name = "Review stamps" });
        var assets = await stamps.GetAssetsAsync(new StampAssetFilter { LibraryId = library });
        foreach (var asset in assets)
        {
            Console.WriteLine($"{asset.Label}, {asset.Size.Width} by {asset.Size.Height} points");
        }
        #endregion
        return assets;
    }

    public static async Task Picker(StampCapability stamps, StampAsset asset, DocumentInfo document)
    {
        #region picker
        // The picture for the button, 128 pixels wide. Data is PNG bytes, or null when there are none.
        var preview = await stamps.RenderAssetPreviewAsync(asset.Id, 128);

        // When the user presses the button: the next click on a page places the stamp.
        if (await stamps.CanPlaceAsync(document))
        {
            await stamps.ArmAsync(asset.Id, document);
        }

        // When the user is done.
        await stamps.DisarmAsync(document);
        #endregion
    }

    public static async Task FromCode(StampCapability stamps, StampAsset asset, DocumentInfo document, PageRef page)
    {
        #region place-asset
        var placed = await stamps.PlaceAsync(
            asset.Id, document, page, center: new PdfPoint(200, 300), new StampPlacementOptions { TargetWidth = 160 });

        // The same spot on every page. Pass a list of pages for some of them.
        var result = await stamps.PlaceOnPagesAsync(asset.Id, document, pages: null, center: new PdfPoint(300, 400));
        Console.WriteLine($"{result.Applied.Count} placed, {result.Skipped.Count} skipped, {result.Failed.Count} failed");
        #endregion
    }

    public static async Task Marks(StampCapability stamps, ReadOnlyMemory<byte> logoPng, ReadOnlyMemory<byte> sealPdf)
    {
        #region marks
        var library = await stamps.CreateLibraryAsync("My marks");

        await stamps.CreateAssetAsync(new StampAddAssetInput
        {
            LibraryId = library,
            Label = "Initials",
            Mark = new StampMark.Text("AL", "times-italic", Color: "#1d4ed8", FontSize: 24),
        });
        await stamps.CreateAssetAsync(new StampAddAssetInput
        {
            LibraryId = library,
            Label = "Tick",
            Mark = new StampMark.Ink([[new(0, 12), new(8, 20), new(24, 0)]], Color: "#006400", StrokeWidth: 2.5),
        });
        await stamps.CreateAssetAsync(new StampAddAssetInput { LibraryId = library, Label = "Logo", Source = logoPng });

        // As marks: the same picture, and the second page of a longer PDF.
        await stamps.CreateAssetAsync(new StampAddAssetInput { LibraryId = library, Label = "Mark", Mark = new StampMark.Image(logoPng) });
        await stamps.CreateAssetAsync(new StampAddAssetInput { LibraryId = library, Label = "Seal", Mark = new StampMark.Pdf(sealPdf, PageIndex: 1) });

        var pdf = await stamps.ExportLibraryAsync(library);
        #endregion
    }

    public static async Task Manage(StampCapability stamps, string library, string archive, StampAsset asset)
    {
        #region manage-library
        foreach (var item in await stamps.GetLibrariesAsync())
        {
            Console.WriteLine($"{item.Name}: {item.AssetIds.Count} stamps");
        }
        await stamps.UpdateLibraryAsync(library, new StampLibraryPatch { Name = "Review stamps" });

        await stamps.UpdateAssetAsync(asset.Id, new StampAssetPatch { Label = "Checked" });
        var copy = await stamps.DuplicateAssetAsync(asset.Id, "Checked twice");
        var moved = await stamps.MoveAssetAsync(asset.Id, archive); // asset.Id is gone now

        await stamps.DeleteAssetAsync(copy);
        await stamps.DeleteLibraryAsync(archive); // and every stamp in it, the moved one too
        #endregion
        Console.WriteLine(moved);
    }

    public static async Task<ReadOnlyMemory<byte>?> FromAnnotations(
        StampCapability stamps, DocumentInfo document, PageRef page, IReadOnlyList<AnnotationRef> refs)
    {
        #region from-annotations
        ReadOnlyMemory<byte>? drawing = null;
        if (refs.Count > 0 && await stamps.CanCreateFromAnnotationsAsync(document))
        {
            // One stamp, as the annotations look on the page. All of them must be on that page.
            var asset = await stamps.CreateAssetFromAnnotationsAsync(
                refs, document, page, new StampAddAssetInput { Label = "Custom stamp" });
            drawing = await stamps.GetAssetBytesAsync(asset); // a one-page PDF
        }
        #endregion
        return drawing;
    }

    public static async Task<Registration> Persist(StampCapability stamps, string directory)
    {
        #region persist
        var store = new FileStampLibraryStore(directory);

        // At start: read back what the last run stored, then write each library that changes.
        await stamps.RestoreAsync(store);
        var saving = await stamps.PersistAsync(store);
        #endregion
        return saving;
    }

    public static async Task<Registration?> RestoreSafely(StampCapability stamps, FileStampLibraryStore store)
    {
        #region restore-safely
        Registration? saving = null;
        try
        {
            var restored = await stamps.RestoreAsync(store);

            // A library that was skipped keeps its file.
            var skipped = store.List().Select(library => library.Id).Except(restored);
            saving = await stamps.PersistAsync(store, except: skipped);
        }
        catch (Exception failure)
        {
            // The folder couldn't be read, so nothing came back. The files are still there: don't write over them.
            Console.WriteLine($"your saved stamps couldn't be loaded, and new ones won't be kept: {failure.Message}");
        }
        #endregion
        return saving;
    }

    public static async Task<Registration> StampCommand(PdfViewer viewer, CommandsCapability commands, StampCapability stamps)
    {
        #region stamp-command
        var registration = await commands.RegisterAsync(new CommandDefinition("stamp:check", "Check")
        {
            Handler = new CommandHandler(
                run: async context =>
                {
                    var document = (await viewer.GetDocumentsAsync()).FirstOrDefault(open => open.Id == context.DocumentId);
                    if (document is not null) await stamps.ArmAsync("marks:Check", document);
                },
                active: context => context.DocumentId is { } id
                    && JsonNode.Parse(context.AppStateJson) is JsonObject state
                    && (string?)state["armed"]?[id] == "marks:Check"),
        });
        #endregion
        return registration;
    }

    public static async Task StampCommandState(CommandsCapability commands, StampCapability stamps, CancellationToken stop)
    {
        #region stamp-command-state
        var state = new JsonObject { ["armed"] = new JsonObject() };
        await foreach (var change in stamps.ObserveEvents(stop))
        {
            if (change is StampEvent.ArmChanged armed)
            {
                state["armed"]![armed.DocumentId] = armed.Asset?.Id;
                await commands.SetAppStateAsync(state.ToJsonString());
            }
        }
        #endregion
    }

    public static async Task<Registration> ShipLibrary(StampCapability stamps, FileStampLibraryStore store, ReadOnlyMemory<byte> shipped)
    {
        #region ship-library
        await stamps.RestoreAsync(store); // your users' own libraries
        await stamps.ImportLibraryAsync(shipped, new StampImportOptions { Id = "standard" });
        var saving = await stamps.PersistAsync(store, except: ["standard"]);
        #endregion
        return saving;
    }

    public static async Task LibraryKinds(StampCapability stamps)
    {
        #region library-kinds
        await stamps.CreateLibraryAsync("Logos", new StampCreateLibraryOptions { Kind = "logos" });

        foreach (var library in await stamps.GetLibrariesAsync(["stamps", "logos"])) // no signatures
        {
            var assets = await stamps.GetAssetsAsync(new StampAssetFilter { LibraryId = library.Id });
            Console.WriteLine($"{library.Name}: {assets.Count}");
        }
        #endregion
    }

    public static async Task<Registration> StampTool(AnnotationCapability annotations, byte[] png)
    {
        #region stamp-tool
        using var tools = annotations.GetTools();
        var registration = await tools.RegisterAsync($$"""
            {
                "id": "approved",
                "extends": "stamp",
                "source": { "kind": "bytes", "source": { "$bytes": "{{Convert.ToBase64String(png)}}" } }
            }
            """);

        // Activate it like any other: ToolId approved = "approved";
        #endregion
        return registration;
    }

    public static async Task Events(StampCapability stamps, CancellationToken stop)
    {
        #region events
        await foreach (var change in stamps.ObserveEvents(stop))
        {
            switch (change)
            {
                case StampEvent.LibraryChanged changed:
                    Console.WriteLine($"reload {changed.LibraryId}: {changed.Reason}");
                    break;
                case StampEvent.ArmChanged armed:
                    Console.WriteLine($"armed: {armed.Asset?.Label ?? "nothing"}");
                    break;
            }
        }
        #endregion
    }

    #region file-picker
    sealed class DialogPicker(Func<string?, Task<string?>> choosePath) : IAnnotationFilePicker
    {
        // Runs on the thread pool: choosePath shows your dialog on the UI thread.
        public async Task<AnnotationPickedFile?> PickAsync(AnnotationFilePromptRequest request) =>
            await choosePath(request.Accept) is { } path
                ? new AnnotationPickedFile(await File.ReadAllBytesAsync(path), Path.GetFileName(path), MimeType: null)
                : null; // the user cancelled: nothing is placed
    }

    public static Task UsePicker(AnnotationCapability annotations, Func<string?, Task<string?>> choosePath) =>
        annotations.SetFilePickerAsync(new DialogPicker(choosePath));
    #endregion

    public static async Task Attach(AnnotationCapability annotations, PageRef page, byte[] csv)
    {
        #region attach-file
        using var drafts = annotations.GetDrafts();
        var attachment = await drafts.CreateAttachmentAsync(
            new AnnotationAttachmentFile(csv, "figures.csv") { MimeType = "text/csv", Description = "Figures behind table 2" },
            page,
            new PdfPoint(40, 732));

        await annotations.UpdateAsync(attachment, new FileAttachmentAnnotationPatch
        {
            Icon = AnnotationFileAttachmentIcon.PushPin,
            Color = new AnnotationColor(29, 78, 216),
        });
        #endregion
    }

    public static async Task RenameFile(AnnotationCapability annotations, AnnotationRef attachment)
    {
        #region rename-file
        await annotations.UpdateAsync(attachment, """
            {"file": {"name": "totals.csv", "mimeType": "text/csv", "description": "Third quarter"}}
            """);
        #endregion
    }

    public static async Task ReadFile(AnnotationCapability annotations, AnnotationRef attachment)
    {
        #region read-file
        if (await annotations.GetAsync(attachment) is { FileAttachment.File: { } file })
        {
            using var drafts = annotations.GetDrafts();
            var bytes = await drafts.ReadAttachmentAsync(attachment);

            // The document chose the name. Keep only the last part of it, and let the user pick the folder.
            Console.WriteLine($"{Path.GetFileName(file.Name)}, {bytes.Length} bytes, {file.MimeType ?? "unknown type"}");
        }
        #endregion
    }
}
