using EmbedPDF;

namespace DocsSamples;

public static class OpeningAndSaving
{
    public static async Task Open(PdfViewer viewer, string path, Stream stream, byte[] bytes)
    {
        #region open
        // From a path, a stream you own, or bytes already in memory.
        var fromFile = await viewer.OpenFileAsync(path);
        var fromStream = await viewer.OpenAsync(stream, new OpenDocumentOptions { Name = "upload.pdf" });

        // Activate = false opens beside the active document instead of replacing it in the view.
        var fromBytes = await viewer.OpenAsync(bytes, new OpenDocumentOptions { Activate = false });
        #endregion
    }

    public static async Task OpenUrl(PdfViewer viewer)
    {
        #region open-url
        // A Uri goes through PdfViewerOptions.DocumentFetcher, HttpClientDocumentFetcher by default.
        var document = await viewer.OpenAsync(new Uri("https://example.com/report.pdf"));
        #endregion
    }

    public static async Task Password(PdfViewer viewer, byte[] bytes, string password)
    {
        #region password
        var document = await viewer.OpenAsync(bytes);
        if (document.Status is DocumentStatus.Locked)
        {
            // A wrong password throws PdfException with PdfErrorCode.PermissionDenied, and the
            // document stays locked.
            await viewer.UnlockAsync(document, password);
        }
        #endregion
    }

    public static async Task PasswordUpFront(PdfViewer viewer, byte[] bytes, string password)
    {
        #region password-up-front
        // When you already know the password, pass it with the open.
        var document = await viewer.OpenAsync(bytes, new OpenDocumentOptions { Password = password });
        #endregion
    }

    public static async Task Save(PdfViewer viewer, DocumentInfo document, string path)
    {
        #region save
        // Incremental (the default) appends your changes after the original bytes and keeps every
        // signature valid. Rewrite writes a smaller file without the revision history; a signed
        // document refuses it with permission-denied.
        byte[] incremental = await viewer.SaveAsync(document);
        byte[] rewritten = await viewer.SaveAsync(document, SaveMode.Rewrite);
        await File.WriteAllBytesAsync(path, incremental);
        #endregion
    }

    public static async Task Close(PdfViewer viewer, DocumentInfo document)
    {
        #region close
        await viewer.CloseAsync(document);

        // Or close every open document, leaving the viewer running.
        await viewer.CloseAllAsync();
        #endregion
    }
}
