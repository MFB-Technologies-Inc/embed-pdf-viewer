using System.Globalization;
using System.Text.Json;
using System.Text.Json.Nodes;
using EmbedPDF;

namespace DocsSamples;

public static class ImportExport
{
    public static async Task Export(PdfViewer viewer, DocumentInfo document, string path, AnnotationRef comment, PageRef page)
    {
        #region export
        using var annotations = await viewer.GetAnnotationAsync(document);
        await annotations.WhenSyncedAsync();

        // Everything, as one JSON text you can store as it is.
        await File.WriteAllTextAsync(path, await annotations.ExportAsync());

        // One comment with its replies, or one page.
        var thread = await annotations.ExportAsync(refs: [comment]);
        var onPage = await annotations.ExportAsync(pages: [page]);
        #endregion
    }

    public static async Task Import(AnnotationCapability annotations, string path)
    {
        #region import
        var bundle = await File.ReadAllTextAsync(path);
        var result = await annotations.ImportAsync(bundle);

        Console.WriteLine($"{result.Annotations.Count} imported");
        // Each annotation's ref in the bundle, and its ref in this document.
        foreach (var (from, to) in result.RefMap) Console.WriteLine($"{from} is now {to}");
        #endregion
    }

    public static async Task Paste(AnnotationCapability source, IReadOnlyList<AnnotationRef> selected, AnnotationCapability target)
    {
        #region paste
        var bundle = await source.ExportAsync(selected);
        await target.ImportAsync(bundle, """{"pages": "by-position", "attribution": "stamp"}""");
        #endregion
    }

    public static async Task MapPages(AnnotationCapability target, string bundle, PageRef from, PageRef to)
    {
        #region map-pages
        static JsonObject Page(PageRef page) => new() { ["kind"] = "objectNumber", ["objectNumber"] = page.PageObjectNumber };

        var options = new JsonObject
        {
            ["attribution"] = "stamp",
            ["pages"] = new JsonArray(new JsonObject { ["from"] = Page(from), ["to"] = Page(to) }),
        };
        await target.ImportAsync(bundle, options.ToJsonString());
        #endregion
    }

    public static void Dropped(AnnotationImportResult result)
    {
        #region dropped
        using var dropped = JsonDocument.Parse(result.DroppedJson);
        foreach (var entry in dropped.RootElement.EnumerateArray())
        {
            var reason = entry.GetProperty("reason").GetString();
            // With a field, the annotation came in and only that field was left out.
            var field = entry.TryGetProperty("field", out var name) ? name.GetString() : null;
            Console.WriteLine(field is null ? $"left out an annotation: {reason}" : $"left out {field}: {reason}");
        }
        #endregion
    }

    #region text-key
    static string? KeyOf(AnnotationRef annotation) => annotation is AnnotationRef.ObjectNumber number
        ? FormattableString.Invariant($"{number.Page.PageObjectNumber}-{number.AnnotObjectNumber}")
        : null; // an Index ref doesn't last, so it gets no key

    static AnnotationRef RefOf(string key)
    {
        var parts = key.Split('-');
        return new AnnotationRef.ObjectNumber(
            new PageRef(int.Parse(parts[0], CultureInfo.InvariantCulture)),
            int.Parse(parts[1], CultureInfo.InvariantCulture));
    }
    #endregion

    public static async Task OwnChanges(
        PdfViewer viewer, DocumentInfo document, Func<SyncKey, SyncKey?, AnnotationInfo, Task> save, Func<SyncKey, Task> remove, CancellationToken stop)
    {
        #region own-changes
        var sync = viewer.GetClientSync(document); // opened with Sync = OpenSync.Client
        using var annotations = await viewer.GetAnnotationAsync(document);

        await foreach (var change in await sync.ObserveChangesAsync(stop))
        {
            foreach (var record in change.Records)
            {
                if (record.Key is not { } key) continue;
                if (record.Deleted)
                {
                    await remove(key);
                }
                else if (await sync.RefOfAsync(key, stop) is { } changed && await annotations.GetAsync(changed, stop) is { } info)
                {
                    // For a reply or a member of a group, the annotation it belongs to.
                    var parent = info.InReplyTo is { } above ? await sync.KeyOfAsync(above, stop) : null;
                    await save(key, parent, info); // the annotation as it is now
                }
            }
        }
        #endregion
    }

    public static async Task Restore(AnnotationCapability annotations, Func<Task<string?>> load, Func<string, Task> store)
    {
        #region restore
        // After the open, once the plugin has read the file's own annotations:
        await annotations.WhenSyncedAsync();
        if (await load() is { } stored)
        {
            // Your app loads them, not the user, so there's nothing to undo.
            await annotations.ImportAsync(stored, """{"history": false}""");
        }

        // When the user saves:
        await store(await annotations.ExportAsync());
        #endregion
    }
}
