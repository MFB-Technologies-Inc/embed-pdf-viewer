using System.Buffers.Binary;
using System.IO.Compression;
using System.Text;
using EmbedPDF;
using EmbedPDF.Models;

namespace DocsSamples;

public static class Rendering
{
    public static async Task Page(PdfViewer viewer, DocumentInfo document, PageInfo info, double widthOnScreen, double pixelRatio)
    {
        #region page
        using var render = await viewer.GetRenderAsync(document);

        // Ask for device pixels: the width on screen times the display's pixels per unit.
        // A page can carry a turn of its own, which a render leaves out unless you pass it.
        var rendered = await render.RenderPageAsync(info.Page, new RenderPageOptions
        {
            Width = widthOnScreen * pixelRatio,
            Rotation = info.Geometry.Turn,
        });
        Console.WriteLine($"{rendered.Width} by {rendered.Height} pixels, {rendered.Scale} per point");
        #endregion
    }

    public static async Task Region(RenderCapability render, PageRef page)
    {
        #region region
        // A 2 by 1 inch piece from the page's top left, at 300 pixels an inch.
        var piece = await render.RenderPageAsync(page, new RenderPageOptions
        {
            Rect = new PdfRect(0, 0, 144, 72),
            Scale = 300 / 72.0,
        });
        #endregion
    }

    public static async Task Layers(RenderCapability render, PageRef page)
    {
        #region layers
        // The page as it was printed: no annotations, and so no form fields.
        var clean = await render.RenderPageAsync(page, new RenderPageOptions
        {
            Scale = 2,
            IncludeAnnotations = ContentInclusion.Never,
        });

        // Form fields without the annotations.
        var fields = await render.RenderPageAsync(page, new RenderPageOptions
        {
            Scale = 2,
            IncludeAnnotations = ContentInclusion.Never,
            IncludeFormFields = ContentInclusion.Always,
        });
        #endregion
    }

    public static async Task Batch(PdfViewer viewer, DocumentInfo document, RenderCapability render)
    {
        #region batch
        var pages = await viewer.GetPagesAsync(document);
        foreach (var group in pages.Select(page => page.Page).Chunk(8))
        {
            var batch = await render.RenderPagesAsync(group, new RenderPageOptions { Scale = 2 });
            foreach (var (page, rendered) in batch.Applied) Console.WriteLine($"{page}: {rendered.Width} by {rendered.Height}");
            foreach (var (page, error) in batch.Failed) Console.WriteLine($"{page}: {error.Message}");
        }
        #endregion
    }

    public static async Task Thumbnail(RenderCapability render, PageRef page)
    {
        #region thumbnail
        if (await render.CanRenderThumbnailAsync())
        {
            var thumbnail = await render.RenderThumbnailAsync(page);
            Console.WriteLine($"{thumbnail.Width} by {thumbnail.Height}");
        }
        #endregion
    }

    public static async Task SavePng(RenderCapability render, PageInfo info, string path)
    {
        #region save-png
        var rendered = await render.RenderPageAsync(info.Page, new RenderPageOptions { Scale = 2, Rotation = info.Geometry.Turn });
        await using var file = File.Create(path);
        PngWriter.Write(file, rendered.Image);
        #endregion
    }

    public static async Task Watch(RenderCapability render, IReadOnlySet<PageRef> shown, Func<PageRef, Task> redraw, CancellationToken cancellationToken)
    {
        #region watch
        await foreach (var change in render.ObserveEvents(cancellationToken))
        {
            if (change is RenderEvent.Invalidated invalidated)
            {
                foreach (var page in invalidated.Pages.Where(shown.Contains)) await redraw(page);
            }
        }
        #endregion
    }

    public static async Task Tiles(RenderCapability render, PageInfo page, double deviceScale, PdfRect visible, Action<TiledPageModel> draw)
    {
        #region tiles
        // One surface for the whole view, and one model for each page on it.
        await using var surface = await render.CreateViewDemandAsync("main");
        var raster = new TiledPageModel(render, surface, page.Page);
        raster.PropertyChanged += (_, _) => draw(raster);

        // On each zoom or scroll: device pixels per point, the page's width, and what shows of it.
        await raster.UpdateAsync(deviceScale, page.Width, visible);

        // After a tile is on screen, so the coarser one under it can go.
        foreach (var tile in raster.Tiles) await raster.TileDisplayedAsync(tile.Id);

        // When the page scrolls away.
        await raster.ReleaseAsync();
        #endregion
    }

    public static async Task Settings(RenderCapability render)
    {
        #region settings
        // A smaller whole-page picture, and tiles that wait less after a zoom.
        await render.UpdateSettingsAsync(new RenderSettingsPatch
        {
            FullPage = new RenderFullPageOptions { MaxWidth = 480 },
            Tiles = new RenderTilesPatch.On(new RenderTilesOptions { SettleMs = 80 }),
        });
        #endregion
    }

    public static async Task Snapshot(InteractionCapability interaction, RenderCapability render, Func<RenderedPage, Task> copy, CancellationToken cancellationToken)
    {
        #region snapshot
        if (!await render.CanSnapshotAsync(cancellationToken)) return;

        // Subscribe, then turn the tool on. The next drag on a page takes a snapshot.
        var snapshots = render.ObserveSnapshotChanges(cancellationToken);
        await interaction.ActivateToolAsync(ToolId.Snapshot, cancellationToken);

        await foreach (var snapshot in snapshots)
        {
            // Null means the last snapshot was cleared.
            if (snapshot is null) continue;
            using (snapshot)
            {
                try
                {
                    await copy(await snapshot.GetImageAsync(cancellationToken));
                }
                catch (PdfException error) when (error.Code == PdfErrorCode.OperationCancelled)
                {
                    // A newer drag replaced this one before its picture was ready.
                }
            }
        }
        #endregion
    }
}

#region png-writer
/// <summary>Writes a picture as an 8-bit RGBA PNG.</summary>
public static class PngWriter
{
    public static void Write(Stream output, PixelBuffer image)
    {
        // PNG stores straight alpha in RGBA order, which is what the engine renders.
        if (image.IsPremultiplied) throw new ArgumentException("PNG needs straight alpha.", nameof(image));
        var rgba = image.ToFormat(PixelFormat.Rgba8);
        output.Write([0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]);

        var header = new byte[13];
        BinaryPrimitives.WriteInt32BigEndian(header, rgba.Width);
        BinaryPrimitives.WriteInt32BigEndian(header.AsSpan(4), rgba.Height);
        header[8] = 8; // bits a channel
        header[9] = 6; // RGBA
        WriteChunk(output, "IHDR", header);

        using var data = new MemoryStream();
        using (var zlib = new ZLibStream(data, CompressionLevel.Optimal, leaveOpen: true))
        {
            for (var y = 0; y < rgba.Height; y++)
            {
                zlib.WriteByte(0); // this row uses no filter
                zlib.Write(rgba.GetRow(y)[..(rgba.Width * 4)]);
            }
        }
        WriteChunk(output, "IDAT", data.GetBuffer().AsSpan(0, (int)data.Length));
        WriteChunk(output, "IEND", []);
    }

    static void WriteChunk(Stream output, string type, ReadOnlySpan<byte> body)
    {
        // A chunk is its length, its type, its bytes, and a CRC-32 of the last two.
        var kind = Encoding.ASCII.GetBytes(type);
        Span<byte> number = stackalloc byte[4];
        BinaryPrimitives.WriteInt32BigEndian(number, body.Length);
        output.Write(number);
        output.Write(kind);
        output.Write(body);
        BinaryPrimitives.WriteUInt32BigEndian(number, ~Crc(Crc(0xFFFFFFFF, kind), body));
        output.Write(number);
    }

    static uint Crc(uint crc, ReadOnlySpan<byte> bytes)
    {
        foreach (var value in bytes)
        {
            crc ^= value;
            for (var bit = 0; bit < 8; bit++) crc = (crc & 1) != 0 ? 0xEDB88320 ^ (crc >> 1) : crc >> 1;
        }
        return crc;
    }
}
#endregion
