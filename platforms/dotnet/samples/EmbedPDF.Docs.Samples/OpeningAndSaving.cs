using System.Diagnostics;
using System.Net.Http.Headers;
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

    #region open-button
    static async Task<DocumentInfo?> OpenPickedAsync(PdfViewer viewer, Func<Task<string?>> pickPdf, Action<string> showError)
    {
        if (await pickPdf() is not { } path) return null;
        var known = (await viewer.GetDocumentsAsync()).Select(tab => tab.Id).ToHashSet();
        try
        {
            return await viewer.OpenFileAsync(path);
        }
        catch (PdfException)
        {
            // Take away the tab the failed open left.
            foreach (var failed in (await viewer.GetDocumentsAsync()).Where(tab => tab.Status is DocumentStatus.Failed && !known.Contains(tab.Id)))
            {
                await viewer.CloseAsync(failed);
            }
            showError($"{Path.GetFileName(path)} isn't a PDF this app can open.");
        }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException)
        {
            showError($"{Path.GetFileName(path)} can't be read: {e.Message}");
        }
        return null;
    }
    #endregion

    public static Task<DocumentInfo?> OpenButton(PdfViewer viewer, Func<Task<string?>> pickPdf, Action<string> showError) =>
        OpenPickedAsync(viewer, pickPdf, showError);

    #region drop
    static async Task OpenDroppedAsync(PdfViewer viewer, IEnumerable<string> paths, Action<string> showError)
    {
        foreach (var path in paths)
        {
            var known = (await viewer.GetDocumentsAsync()).Select(tab => tab.Id).ToHashSet();
            try
            {
                await viewer.OpenFileAsync(path);
            }
            catch (Exception error) when (error is PdfException or IOException or UnauthorizedAccessException)
            {
                showError($"{Path.GetFileName(path)} can't be opened: {error.Message}");

                // A file that isn't a PDF leaves a failed tab.
                foreach (var tab in await viewer.GetDocumentsAsync())
                {
                    if (tab.Status == DocumentStatus.Failed && !known.Contains(tab.Id)) await viewer.CloseAsync(tab);
                }
            }
        }
    }
    #endregion

    public static Task Drop(PdfViewer viewer, IEnumerable<string> paths, Action<string> showError) =>
        OpenDroppedAsync(viewer, paths, showError);

    public static async Task OpenUrl(PdfViewer viewer)
    {
        #region open-url
        // A Uri goes through PdfViewerOptions.DocumentFetcher, HttpClientDocumentFetcher by default.
        var document = await viewer.OpenAsync(new Uri("https://example.com/report.pdf"));
        #endregion
    }

    #region sign-in-handler
    // Asks for a token on every request, so a retry after a refresh sends the new one.
    sealed class BearerTokenHandler(Uri server, Func<CancellationToken, Task<string>> getToken) : DelegatingHandler
    {
        protected override async Task<HttpResponseMessage> SendAsync(HttpRequestMessage request, CancellationToken cancellationToken)
        {
            // Only your own server gets the token, whatever URL is opened.
            if (request.RequestUri is { } url && Uri.Compare(url, server, UriComponents.SchemeAndServer, UriFormat.Unescaped, StringComparison.OrdinalIgnoreCase) == 0)
            {
                request.Headers.Authorization = new AuthenticationHeaderValue("Bearer", await getToken(cancellationToken));
            }
            return await base.SendAsync(request, cancellationToken);
        }
    }
    #endregion

    public static async Task SignIn(Uri server, Func<CancellationToken, Task<string>> getToken)
    {
        #region sign-in
        using var http = new HttpClient(new BearerTokenHandler(server, getToken) { InnerHandler = new SocketsHttpHandler() });
        await using var viewer = await PdfViewer.CreateAsync(new PdfViewerOptions
        {
            DocumentFetcher = new HttpClientDocumentFetcher(http),
        });
        var document = await viewer.OpenAsync(new Uri(server, "/files/report.pdf"));
        #endregion
    }

    #region custom-fetcher
    sealed class CachingFetcher(IDocumentFetcher inner, string directory) : IDocumentFetcher
    {
        public async Task<DocumentFetchResponse> FetchAsync(string url, CancellationToken cancellationToken)
        {
            var name = Convert.ToHexString(System.Security.Cryptography.SHA256.HashData(System.Text.Encoding.UTF8.GetBytes(url)));
            var file = Path.Combine(directory, name);
            if (File.Exists(file))
            {
                return new DocumentFetchResponse(200, await File.ReadAllBytesAsync(file, cancellationToken));
            }

            // Pass every status on with its body: the viewer turns a refusal into a failed tab.
            var response = await inner.FetchAsync(url, cancellationToken);
            // A sign-in page can come with a 200 too. Keep only a PDF, or every later open gets that page.
            var start = response.Content.AsMemory(0, Math.Min(1024, response.Content.Length));
            if (response.StatusCode == 200 && start.Span.IndexOf("%PDF-"u8) >= 0)
            {
                try
                {
                    await WriteWholeAsync(file, response.Content, cancellationToken);
                }
                catch (Exception e) when (e is IOException or UnauthorizedAccessException)
                {
                    // The document is here all the same: a full disk only costs the cache.
                    Console.WriteLine($"not cached: {e.Message}");
                }
            }
            return response;
        }
    }
    #endregion

    #region password
    public static async Task<DocumentInfo?> OpenProtectedAsync(
        PdfViewer viewer, byte[] bytes, Func<bool, Task<string?>> askForPassword)
    {
        var document = await viewer.OpenAsync(bytes);
        var wrongBefore = false;
        while (document.Status is DocumentStatus.Locked)
        {
            if (await askForPassword(wrongBefore) is not { } password)
            {
                await viewer.CloseAsync(document);
                return null;
            }
            try
            {
                await viewer.UnlockAsync(document, password);
            }
            catch (PdfException e) when (e.Code == PdfErrorCode.PermissionDenied)
            {
                // A wrong password. The document stays locked, so ask again.
                wrongBefore = true;
                continue;
            }

            // A DocumentInfo is a snapshot: read the tab again to see it unlocked.
            if (await viewer.GetDocumentAsync(document.Id) is not { } unlocked)
            {
                return null;
            }
            document = unlocked;
        }
        return document;
    }
    #endregion

    public static async Task PasswordUpFront(PdfViewer viewer, byte[] bytes, string password)
    {
        #region password-up-front
        // A wrong password doesn't throw here: the document opens Locked, as it does with none.
        var document = await viewer.OpenAsync(bytes, new OpenDocumentOptions { Password = password });
        var unlocked = document.Status is DocumentStatus.Ready;
        #endregion
    }

    public static async Task Several(PdfViewer viewer, IEnumerable<string> paths)
    {
        #region several
        DocumentInfo? first = null;
        foreach (var path in paths)
        {
            try
            {
                var opened = await viewer.OpenFileAsync(path, new OpenDocumentOptions { Activate = false });
                first ??= opened;
            }
            catch (Exception e) when (e is PdfException or IOException or UnauthorizedAccessException)
            {
                // One bad file doesn't stop the rest.
                Console.WriteLine($"{path}: {e.Message}");
            }
        }

        if (first is not null)
        {
            await viewer.SetActiveAsync(first);
        }
        #endregion
    }

    public static async Task Tabs(PdfViewer viewer, DocumentInfo document)
    {
        #region tabs
        await viewer.RenameAsync(document, "Signed contract");
        await viewer.MoveAsync(document, 0); // to the front
        await viewer.SetActiveAsync(document);

        var active = await viewer.GetActiveDocumentIdAsync();
        foreach (var tab in await viewer.GetDocumentsAsync())
        {
            Console.WriteLine($"{(tab.Id == active ? "*" : " ")} {tab.Name} ({tab.Status})");
        }
        #endregion
    }

    public static async Task Save(PdfViewer viewer, DocumentInfo document, string path)
    {
        #region save
        if (!await viewer.CanDownloadAsync(document))
        {
            return;
        }

        // Incremental, the default, keeps the original bytes and adds your changes after them.
        // SaveMode.Rewrite writes a new file from the document as it is now.
        byte[] bytes = await viewer.SaveAsync(document, SaveMode.Incremental);
        await WriteWholeAsync(path, bytes);
        #endregion
    }

    #region write-whole
    static async Task WriteWholeAsync(string path, byte[] bytes, CancellationToken cancellationToken = default)
    {
        // The old file stays in place until the new one is complete.
        // For a symbolic link, that's the file it points to.
        path = Path.GetFullPath(path);
        if (File.Exists(path)) path = File.ResolveLinkTarget(path, returnFinalTarget: true)?.FullName ?? path;
        var partial = $"{path}.{Guid.NewGuid():N}.new";
        try
        {
            await using (var file = new FileStream(partial, FileMode.CreateNew, FileAccess.Write))
            {
                // A private file stays private: a new one would get the default permissions.
                if (!OperatingSystem.IsWindows() && File.Exists(path))
                {
                    File.SetUnixFileMode(file.SafeFileHandle, File.GetUnixFileMode(path));
                }
                await file.WriteAsync(bytes, cancellationToken);
                file.Flush(flushToDisk: true);
            }
            File.Move(partial, path, overwrite: true);
        }
        catch
        {
            File.Delete(partial);
            throw;
        }
    }
    #endregion

    #region viewer-platform
    /// <summary>What the viewer needs from your app: a place for files, the browser and a message box.</summary>
    public sealed class AppPlatform(
        Func<string, Task<string?>> askWhere, Func<Uri, Task<bool>> confirm, Func<string, Task> showMessage)
        : IViewerFileSaver, IViewerUriOpener, IViewerAlerter
    {
        public async Task SaveFileAsync(ViewerFile file, SaveFileContext context)
        {
            // Pictures and other files come here too, so ask for a new place each time.
            // The name can come from the document: propose it, and never use it as a path.
            if (await askWhere(Path.GetFileName(file.Name)) is not { } path) throw new OperationCanceledException();
            await WriteWholeAsync(path, file.Bytes.ToArray());
        }

        public Task OpenUriAsync(string address, string? documentId) => WebLinks.OpenAsync(address, confirm);

        public Task AlertAsync(string message, string? title, string? documentId) =>
            showMessage($"The document says: {message}");
    }
    #endregion

    #region upload-platform
    /// <summary>Stores the document on your server, and gives up after <paramref name="limit"/>.</summary>
    public sealed class UploadPlatform(Func<ViewerFile, CancellationToken, Task> upload, TimeSpan limit) : IViewerFileSaver
    {
        public async Task SaveFileAsync(ViewerFile file, SaveFileContext context)
        {
            if (context.Kind is not SaveFileKind.Document) throw new NotSupportedException("Only the document goes to the server.");
            var stop = new CancellationTokenSource();
            try
            {
                // Throws a TimeoutException, so the save fails. A CancellationTokenSource with a delay would throw
                // an OperationCanceledException, which says that the user canceled.
                await upload(file, stop.Token).WaitAsync(limit);
            }
            catch (TimeoutException)
            {
                stop.Cancel();
                throw;
            }
        }
    }
    #endregion

    public static async Task SaveThroughPlatform(PdfViewer viewer, DocumentInfo document, AppPlatform platform, Action<string> showError)
    {
        #region save-document
        viewer.SetPlatform(platform); // once, for every document
        try
        {
            var outcome = await viewer.SaveDocumentAsync(document);
            Console.WriteLine(outcome is SaveOutcome.Saved ? "saved" : "canceled, so the changes are still unsaved");
        }
        catch (PdfException e)
        {
            showError($"Not saved: {e.Message}");
        }
        #endregion
    }

    public static async Task FollowIds(PdfViewer viewer, Dictionary<string, string> paths, CancellationToken stop)
    {
        #region changed-id
        await foreach (var e in viewer.ObserveDocumentEvents(stop))
        {
            // Here paths holds each document's file, by the document's id.
            if (e is DocumentEvent.IdChanged change && paths.Remove(change.PreviousDocumentId, out var path))
            {
                paths[change.DocumentId] = path;
            }
        }
        #endregion
    }

    #region save-as
    static string ProposedFileName(DocumentInfo document)
    {
        var name = string.IsNullOrWhiteSpace(document.Name) ? "document" : document.Name.Trim();
        // The set of every system: a name that's fine on Linux can fail on Windows.
        name = string.Concat(name.Select(c => char.IsControl(c) || "\\/:*?\"<>|".Contains(c) ? '_' : c));
        return name.EndsWith(".pdf", StringComparison.OrdinalIgnoreCase) ? name : name + ".pdf";
    }

    /// <summary>The path to save to from now on, or null when the user canceled.</summary>
    static async Task<string?> SaveAsAsync(PdfViewer viewer, DocumentInfo document, UnsavedChanges unsaved, Func<string, Task<string?>> askWhere)
    {
        if (await askWhere(ProposedFileName(document)) is not { } path) return null;
        await unsaved.SaveAsync(path);
        // The tab goes on under the new name.
        await viewer.RenameAsync(document, Path.GetFileName(path));
        return path;
    }
    #endregion

    public static Task<string?> SaveAs(PdfViewer viewer, DocumentInfo document, UnsavedChanges unsaved, Func<string, Task<string?>> askWhere) =>
        SaveAsAsync(viewer, document, unsaved, askWhere);

    public static async Task SaveLayer(PdfViewer viewer, DocumentInfo document, byte[] original)
    {
        #region save-layer
        // The layer holds only the edits, and needs the original PDF to open again.
        byte[] layer = await viewer.SaveLayerAsync(document);

        // Later, in this viewer or another one:
        var restored = await viewer.OpenLayerAsync(original, layer, new OpenDocumentOptions { Name = "report.pdf" });
        #endregion
    }

    #region unsaved-changes
    /// <summary>Counts a document's edits. <paramref name="observe"/> returns the event streams to count.</summary>
    public sealed class UnsavedChanges : IAsyncDisposable
    {
        readonly PdfViewer viewer;
        readonly DocumentInfo document;
        readonly AnnotationCapability annotations;
        readonly Func<CancellationToken, IAsyncEnumerable<object>[]> observe;
        readonly SemaphoreSlim saving = new(1, 1);
        readonly Lock gate = new();
        (CancellationTokenSource Stop, Task Counting) following;
        int changes;
        int saved;
        bool reported;
        volatile bool penDown;
        volatile int gestures;

        public UnsavedChanges(
            PdfViewer viewer, DocumentInfo document, AnnotationCapability annotations,
            Func<CancellationToken, IAsyncEnumerable<object>[]> observe)
        {
            (this.viewer, this.document, this.annotations, this.observe) = (viewer, document, annotations, observe);
            following = Follow();
        }

        public bool HasChanges
        {
            get { lock (gate) return changes != saved; }
        }

        /// <summary>Raised when HasChanges flips, on any thread.</summary>
        public event Action? HasChangesChanged;

        /// <summary>Counts an edit that raises no event.</summary>
        public void MarkChanged() => Update(() => changes++);

        void Update(Action change)
        {
            lock (gate)
            {
                change();
                if (reported == (changes != saved)) return;
                reported = !reported;
            }
            HasChangesChanged?.Invoke();
        }

        (CancellationTokenSource, Task) Follow()
        {
            var stop = new CancellationTokenSource();
            return (stop, Task.WhenAll(observe(stop.Token).Select(CountAsync)));
        }

        async Task CountAsync(IAsyncEnumerable<object> stream)
        {
            await foreach (var change in stream)
            {
                if (IsEdit(change)) MarkChanged();
                if (change is InteractionEvent.GestureStarted) penDown = true;
                // Another tool ends a stroke too, without an event of the gesture's own.
                if (change is InteractionEvent.GestureEnded or InteractionEvent.GestureCancelled or InteractionEvent.ToolChanged)
                {
                    penDown = false;
                    Interlocked.Increment(ref gestures);
                }
            }
        }

        bool IsEdit(object change) => change switch
        {
            DocumentEvent.PagesChanged pages => pages.DocumentId == document.Id,
            HistoryEvent.Undone => true, // A redo too.
            AnnotationEvent.Created or AnnotationEvent.Updated or AnnotationEvent.Deleted or AnnotationEvent.Reordered => true,
            FormEvent.ValueChanged or FormEvent.FieldCreated or FormEvent.FieldUpdated or FormEvent.FieldDeleted => true,
            OutlineEvent.Changed or AttachmentEvent.Changed or MetadataEvent.Updated or MetadataEvent.CustomUpdated => true,
            MeasurementEvent.ScaleChanged or RedactionEvent.Applied => true,
            SignatureEvent.Signed or SignatureEvent.Filled or SignatureEvent.Cleared => true,
            _ => false,
        };

        /// <summary>Returns once every edit made before this call is counted, and a shape still being drawn.</summary>
        public async Task SettleAsync()
        {
            int seen, passes = 0;
            do
            {
                seen = gestures;
                var earlier = following;
                following = Follow();
                try
                {
                    // Any save first waits until the engine has taken in every edit, and their events come
                    // before it returns. Of the two, this one gives the fewest bytes.
                    await viewer.SaveLayerAsync(document);
                }
                finally
                {
                    await EndAsync(earlier);
                }
            }
            while (seen != gestures && ++passes < 2); // A stroke that ended meanwhile may have come too late for the save.
            // Somebody is still drawing: count that as a change instead of waiting for them.
            if (seen != gestures || await IsDrawingAsync()) MarkChanged();
        }

        /// <summary>Whether a stroke is still under the pen or mouse, or a shape waits for its next click.</summary>
        async Task<bool> IsDrawingAsync()
        {
            using var drafts = annotations.GetDrafts();
            return penDown || await drafts.HasCreationAwaitingClickAsync();
        }

        static async Task EndAsync((CancellationTokenSource Stop, Task Counting) following)
        {
            // A canceled stream still hands out the events that arrived before.
            following.Stop.Cancel();
            try
            {
                await following.Counting;
            }
            catch (OperationCanceledException)
            {
            }
            following.Stop.Dispose();
        }

        public ValueTask DisposeAsync() => new(EndAsync(following));

        public Task<bool> IsOpenAsync() => viewer.HasDocumentAsync(document.Id);

        public Task SaveAsync(string path) => SaveAsync(bytes => WriteWholeAsync(path, bytes));

        /// <summary>Saves with <paramref name="write"/>, which throws when the bytes didn't arrive.</summary>
        public async Task SaveAsync(Func<byte[], Task> write)
        {
            // One at a time, or an older save could finish last and replace a newer one.
            await saving.WaitAsync();
            try
            {
                // Read first, so a change made while the save runs still counts as unsaved.
                int covered;
                lock (gate) covered = changes;
                await write(await viewer.SaveAsync(document));

                // A shape that's still being drawn isn't in the file, so that's still unsaved.
                if (!await IsDrawingAsync()) Update(() => saved = covered);
            }
            finally
            {
                saving.Release();
            }
        }

        /// <summary>Saves through your viewer platform. False when the user canceled, which leaves the changes unsaved.</summary>
        public async Task<bool> SaveDocumentAsync()
        {
            await saving.WaitAsync();
            try
            {
                // As above: what comes while your dialog is open isn't in the file.
                int covered;
                lock (gate) covered = changes;
                if (await viewer.SaveDocumentAsync(document) is not SaveOutcome.Saved) return false;
                if (!await IsDrawingAsync()) Update(() => saved = covered);
                return true;
            }
            finally
            {
                saving.Release();
            }
        }
    }
    #endregion

    #region may-close
    /// <summary>True when everything is saved, or the user chose to lose the rest.</summary>
    static async Task<bool> MayCloseAsync(
        UnsavedChanges unsaved, Func<bool> hasUnsentText, Func<Task> save, Func<string?, Task<bool?>> askToSave)
    {
        string? problem = null;
        while (true)
        {
            try
            {
                await unsaved.SettleAsync();
                if (!unsaved.HasChanges && !hasUnsentText()) return true;
            }
            catch (Exception e)
            {
                problem ??= e.Message;
            }

            // Closed by other code: there's nothing left to save.
            if (!await unsaved.IsOpenAsync()) return true;

            // True saves, false closes without saving, and null goes back to the document.
            if (await askToSave(problem) is not { } wantsToSave) return false;
            if (!wantsToSave) return true;
            try
            {
                await save();
                problem = "Something isn't in the file yet: text the form refused, a shape that isn't finished, or a new change.";
            }
            catch (Exception e)
            {
                // Whatever went wrong, the document stays open.
                problem = e.Message;
            }
        }
    }
    #endregion

    public static async Task FollowChanges(
        PdfViewer viewer, DocumentInfo document, AnnotationCapability annotations, FormCapability form,
        HistoryCapability history, InteractionCapability interaction, string path, Button saveButton, Button saveAsButton,
        Func<Task> closeRequested, Func<bool> hasUnsentText, Func<Task> sendText, Func<string, Task<string?>> askWhere,
        Func<string?, Task<bool?>> askToSave, Action<string> showError)
    {
        #region follow-changes
        // Right after the open: only changes made from here on are counted.
        await using var unsaved = new UnsavedChanges(viewer, document, annotations, stop =>
        [
            viewer.ObserveDocumentEvents(stop), annotations.ObserveEvents(stop),
            form.ObserveEvents(stop), history.ObserveEvents(stop), interaction.ObserveEvents(stop),
        ]);

        async Task SaveAsync()
        {
            await sendText();
            await unsaved.SaveAsync(path);
        }

        async Task SaveAsNewAsync()
        {
            await sendText();
            // Every later save goes to the new file, the one before a close too.
            path = await SaveAsAsync(viewer, document, unsaved, askWhere) ?? path;
        }

        // Uncaught in a click handler, a failed save could end the app and lose the edits.
        async Task TryAsync(Func<Task> save)
        {
            try
            {
                await save();
            }
            catch (Exception e)
            {
                showError(e.Message);
            }
        }

        saveButton.Click = () => TryAsync(SaveAsync);
        saveAsButton.Click = () => TryAsync(SaveAsNewAsync);

        // The user edits, then closes the window. Then again, if they went back.
        do
        {
            await closeRequested();
        }
        while (!await MayCloseAsync(unsaved, hasUnsentText, SaveAsync, askToSave));
        await viewer.CloseAsync(document);
        #endregion
    }

    /// <summary>Stands in for your framework's button.</summary>
    public sealed class Button
    {
        public Func<Task>? Click { get; set; }
    }

    public static void UnsavedDot(UnsavedChanges unsaved, SynchronizationContext ui, Action<bool> showUnsaved)
    {
        #region unsaved-dot
        unsaved.HasChangesChanged += () => ui.Post(_ => showUnsaved(unsaved.HasChanges), null);
        #endregion
    }

    public static async Task SaveToServer(UnsavedChanges unsaved, HttpClient http, Uri address)
    {
        #region save-to-server
        await unsaved.SaveAsync(async bytes =>
        {
            using var content = new ByteArrayContent(bytes);
            content.Headers.ContentType = new MediaTypeHeaderValue("application/pdf");
            try
            {
                using var response = await http.PutAsync(address, content);
                response.EnsureSuccessStatusCode();
            }
            catch (TaskCanceledException e)
            {
                // Nobody canceled: this is how HttpClient reports its time limit.
                throw new HttpRequestException("The server took too long.", e);
            }
        });
        #endregion
    }

    #region print-pictures
    static async Task PrintPicturesAsync(
        PdfViewer viewer, DocumentInfo document, RenderCapability render, PdfSize paper,
        Func<PixelBuffer, Task> printPage, IProgress<double> progress, CancellationToken stop)
    {
        if (!await viewer.AllowsAsync(DocumentPermission.Print, document, stop)) return;
        var dpi = await viewer.AllowsAsync(DocumentPermission.PrintHigh, document, stop) ? 300 : 150;

        var pages = await viewer.GetPagesAsync(document, stop);
        for (var i = 0; i < pages.Count; i++)
        {
            // Shrink a page that's larger than the paper before drawing it, not after.
            var size = pages[i].Geometry.DisplaySize;
            var fit = Math.Min(1, Math.Min(paper.Width / size.Width, paper.Height / size.Height));
            var picture = await render.RenderPageAsync(
                pages[i].Page, new RenderPageOptions { Scale = dpi / 72.0 * fit, Rotation = pages[i].Geometry.Turn }, stop);
            await printPage(picture.Image);
            progress.Report((i + 1.0) / pages.Count);
        }
    }
    #endregion

    public static Task PrintPictures(
        PdfViewer viewer, DocumentInfo document, RenderCapability render, PdfSize paper, Func<PixelBuffer, Task> printPage,
        IProgress<double> progress, CancellationToken stop) =>
        PrintPicturesAsync(viewer, document, render, paper, printPage, progress, stop);

    public static async Task Print(PdfViewer viewer, DocumentInfo document)
    {
        #region print
        // lp prints at full quality, and the bytes come from a save, so this needs all three permissions.
        if (!await viewer.AllowsAsync(DocumentPermission.Print, document)
            || !await viewer.AllowsAsync(DocumentPermission.PrintHigh, document)
            || !await viewer.CanDownloadAsync(document))
        {
            return;
        }

        var file = Path.GetTempFileName();
        try
        {
            await File.WriteAllBytesAsync(file, await viewer.SaveAsync(document));

            // lp is the print command of macOS and of Linux with CUPS. It has its own copy when it exits.
            using var lp = Process.Start(new ProcessStartInfo("lp") { ArgumentList = { file } })
                ?? throw new InvalidOperationException("lp didn't start.");
            await lp.WaitForExitAsync();
            if (lp.ExitCode != 0)
            {
                throw new InvalidOperationException($"lp failed with exit code {lp.ExitCode}.");
            }
        }
        finally
        {
            File.Delete(file);
        }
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
