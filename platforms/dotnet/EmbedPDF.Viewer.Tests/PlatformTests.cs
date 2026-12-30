using EmbedPDF.Scripting.Jint;
using Xunit;

namespace EmbedPDF.Viewer.Tests;

/// <summary>An app that saves files: what it was given, and what it does with it.</summary>
sealed class RecordingSaver(Func<ViewerFile, SaveFileContext, Task<SaveOutcome>>? save = null) : IViewerFileSaver
{
    readonly Lock gate = new();
    readonly List<(ViewerFile File, SaveFileContext Context)> files = [];

    public IReadOnlyList<(ViewerFile File, SaveFileContext Context)> Files { get { lock (gate) return [.. files]; } }

    public Task<SaveOutcome> SaveFileAsync(ViewerFile file, SaveFileContext context)
    {
        lock (gate) files.Add((file, context));
        return save is null ? Task.FromResult(SaveOutcome.Saved) : save(file, context);
    }
}

/// <summary>An app that opens addresses.</summary>
sealed class RecordingOpener(Exception? throws = null) : IViewerUriOpener
{
    readonly Lock gate = new();
    readonly List<(string Address, string? DocumentId)> opened = [];

    public IReadOnlyList<(string Address, string? DocumentId)> Opened { get { lock (gate) return [.. opened]; } }

    public Task OpenUriAsync(string address, string? documentId)
    {
        lock (gate) opened.Add((address, documentId));
        return throws is null ? Task.CompletedTask : Task.FromException(throws);
    }
}

/// <summary>An app that shows messages.</summary>
sealed class RecordingAlertPresenter : IViewerAlertPresenter
{
    readonly Lock gate = new();
    readonly List<(string Message, string? Title, string? DocumentId)> shown = [];

    public IReadOnlyList<(string Message, string? Title, string? DocumentId)> Shown { get { lock (gate) return [.. shown]; } }

    public Task AlertAsync(string message, string? title, string? documentId)
    {
        lock (gate) shown.Add((message, title, documentId));
        return Task.CompletedTask;
    }
}

/// <summary>An app that picks files.</summary>
sealed class RecordingPicker(Func<PickFileRequest, Task<ViewerFile?>> pick) : IViewerFilePicker
{
    readonly Lock gate = new();
    readonly List<PickFileRequest> requests = [];

    public IReadOnlyList<PickFileRequest> Requests { get { lock (gate) return [.. requests]; } }

    public Task<ViewerFile?> PickFileAsync(PickFileRequest request)
    {
        lock (gate) requests.Add(request);
        return pick(request);
    }
}

/// <summary>
/// What the viewer asks the app to do outside it, through
/// <see cref="PdfViewer.SetPlatform"/>: the .NET side of
/// <c>crates/epdf-viewer-host/tests/platform.rs</c>.
/// </summary>
public sealed class PlatformTests
{
    static async Task Until(string what, Func<bool> done)
    {
        var deadline = DateTime.UtcNow + TimeSpan.FromSeconds(10);
        while (!done())
        {
            Assert.True(DateTime.UtcNow < deadline, $"{what} never came");
            await Task.Delay(10);
        }
    }

    static PdfViewerOptions Everything => new()
    {
        Interaction = true, Annotation = "", Link = true, Outline = true,
        Actions = new() { OpenSequence = OpenSequence.Off, JavaScript = new ActionsJavaScriptConfig(true) { Engine = new JintScriptEngineFactory() } },
    };

    static async Task<(PdfViewer Viewer, DocumentInfo Document)> Opened(IViewerPlatform? platform, PdfViewerOptions? options = null, string fixture = "features")
    {
        var viewer = await PdfViewer.CreateAsync(options ?? new PdfViewerOptions { Interaction = true, Annotation = "" });
        if (platform is not null) viewer.SetPlatform(platform);
        return (viewer, await viewer.OpenAsync(Fixture.Data(fixture)));
    }

    // Saving.

    [Fact]
    public async Task ADocumentIsSavedOnceTheAppStoredIt()
    {
        var stored = new TaskCompletionSource<SaveOutcome>(TaskCreationOptions.RunContinuationsAsynchronously);
        var app = new RecordingSaver((_, _) => stored.Task);
        var (viewer, document) = await Opened(app);
        await using var _v = viewer;
        var saving = viewer.SaveDocumentAsync(document);
        await Until("the file", () => app.Files.Count == 1);
        Assert.False(saving.IsCompleted);
        var (file, context) = app.Files[0];
        Assert.Equal("%PDF"u8, file.Bytes.Span[..4]);
        Assert.Equal(("document.pdf", "application/pdf"), (file.Name, file.ContentType));
        Assert.Equal(new SaveFileContext(document.Id, new SaveFileKind.Document()), context);
        stored.SetResult(SaveOutcome.Saved);
        Assert.Equal(SaveOutcome.Saved, await saving);
    }

    [Fact]
    public async Task ASaveTheUserCancelledIsCancelledAndTheNextOneRuns()
    {
        var answers = new Queue<SaveOutcome>([SaveOutcome.Cancelled, SaveOutcome.Saved]);
        var (viewer, document) = await Opened(new RecordingSaver((_, _) => Task.FromResult(answers.Dequeue())));
        await using var _v = viewer;
        Assert.Equal(SaveOutcome.Cancelled, await viewer.SaveDocumentAsync(document));
        Assert.Equal(SaveOutcome.Saved, await viewer.SaveDocumentAsync(document));
    }

    static async Task<SaveOutcome> PastItsOwnTimeLimit()
    {
        using var limit = new CancellationTokenSource(TimeSpan.FromMilliseconds(20));
        await Task.Delay(Timeout.Infinite, limit.Token);
        return SaveOutcome.Saved;
    }

    /// <summary>How an app's save can fail, the code the caller gets, and a part of its message.</summary>
    public static TheoryData<string, Func<Task<SaveOutcome>>, string, string> Failures => new()
    {
        { "thrown", () => throw new IOException("no disk"), "operation-failed", "no disk" },
        { "a failed task", () => Task.FromException<SaveOutcome>(new IOException("no disk")), "operation-failed", "no disk" },
        { "a code of its own", () => throw new PdfException("Denied", PdfErrorCode.PermissionDenied, "read only"), "permission-denied", "read only" },
        // Only a returned Cancelled is the user's cancel.
        { "a cancellation thrown", () => throw new OperationCanceledException("stopped"), "operation-failed", "stopped" },
        { "the app's own time limit", PastItsOwnTimeLimit, "operation-failed", "cancel" },
        { "a cancelled task", () => Task.FromCanceled<SaveOutcome>(new CancellationToken(true)), "operation-failed", "cancel" },
        { "HttpClient's timeout", () => throw new TaskCanceledException("too slow", new TimeoutException()), "operation-failed", "too slow" },
        // What a call into the viewer throws when it was cancelled, passed on by the app. Rust reads its code as a cancel.
        { "the viewer's cancellation", () => throw new PdfException("AbortError", PdfErrorCode.OperationCancelled, "aborted"), "operation-failed", "aborted" },
        { "the name alone", () => throw new PdfException("AbortError", PdfErrorCode.OperationFailed, "aborted"), "operation-failed", "aborted" },
        // Rust reads an engine's own code for an abort as a cancel, and the name under a code it doesn't know.
        { "an engine's abort", () => throw new PdfException("EngineError", "Aborted", "gone"), "operation-failed", "gone" },
        { "the name with a code of the app's", () => throw new PdfException("AbortError", "quota-exceeded", "full"), "operation-failed", "full" },
        { "a code of the app's", () => throw new PdfException("QuotaError", "quota-exceeded", "full"), "operation-failed", "full" },
        { "no task", () => null!, "operation-failed", "no task" },
        { "no outcome", () => Task.FromResult((SaveOutcome)7), "operation-failed", "7" },
    };

    [Theory]
    [MemberData(nameof(Failures))]
    public async Task ASaveThatFailsThrowsAndTheNextOneRuns(string what, Func<Task<SaveOutcome>> save, string code, string detail)
    {
        var first = true;
        var app = new RecordingSaver((_, _) =>
        {
            if (!first) return Task.FromResult(SaveOutcome.Saved);
            first = false;
            return save();
        });
        var (viewer, document) = await Opened(app);
        await using var _v = viewer;
        var thrown = await Assert.ThrowsAsync<PdfException>(() => viewer.SaveDocumentAsync(document));
        Assert.Equal(code, thrown.Code.Value);
        Assert.Contains(detail, thrown.Detail);
        Assert.True(await viewer.SaveDocumentAsync(document) == SaveOutcome.Saved, what);
    }

    public static TheoryData<Exception> Cancellations => new()
    {
        new OperationCanceledException("stopped"),
        new PdfException("AbortError", PdfErrorCode.OperationCancelled, "stopped"),
        new PdfException("EngineError", "Aborted", "stopped"),
        new PdfException("AbortError", "quota-exceeded", "stopped"),
    };

    /// <summary>The command saves through the same platform, so a cancellation the app throws fails it as well.</summary>
    [Theory]
    [MemberData(nameof(Cancellations))]
    public async Task ADownloadWhoseSaveThrowsACancellationFails(Exception thrown)
    {
        var (viewer, document) = await Opened(new RecordingSaver((_, _) => throw thrown), WithCommands);
        await using var _v = viewer;
        using var commands = await viewer.GetCommandsAsync();
        var failed = await Assert.ThrowsAsync<PdfException>(() => commands.ExecuteAsync("document:download", document));
        Assert.Equal(PdfErrorCode.OperationFailed, failed.Code);
        Assert.Contains("stopped", failed.Detail);
    }

    /// <summary>The token stops a save until the app has the file, and does nothing after that.</summary>
    [Fact]
    public async Task TheTokenStopsASaveUntilTheAppHasTheFile()
    {
        var stored = new TaskCompletionSource<SaveOutcome>(TaskCreationOptions.RunContinuationsAsynchronously);
        var app = new RecordingSaver((_, _) => stored.Task);
        var (viewer, document) = await Opened(app);
        await using var _v = viewer;
        using var handed = new CancellationTokenSource();
        using var waits = new CancellationTokenSource();
        var first = viewer.SaveDocumentAsync(document, SaveMode.Incremental, handed.Token);
        await Until("the file", () => app.Files.Count == 1);
        // The second save waits its turn, so the app doesn't have its file.
        var second = viewer.SaveDocumentAsync(document, SaveMode.Incremental, waits.Token);
        waits.Cancel();
        await Assert.ThrowsAnyAsync<OperationCanceledException>(() => second);
        handed.Cancel();
        await viewer.GetPagesAsync(document);
        Assert.False(first.IsCompleted);
        stored.SetResult(SaveOutcome.Saved);
        Assert.Equal(SaveOutcome.Saved, await first);
        Assert.Single(app.Files);
        await Assert.ThrowsAnyAsync<OperationCanceledException>(() => viewer.SaveDocumentAsync(document, SaveMode.Rewrite, new CancellationToken(true)));
    }

    [Fact]
    public async Task ASaveThatNobodyDoesIsUnsupported()
    {
        foreach (IViewerPlatform? app in new IViewerPlatform?[] { null, new RecordingOpener() })
        {
            var (viewer, document) = await Opened(app);
            await using var _v = viewer;
            Assert.Equal(PdfErrorCode.Unsupported, (await Assert.ThrowsAsync<PdfException>(() => viewer.SaveDocumentAsync(document))).Code);
        }
    }

    [Fact]
    public async Task DisposingTheViewerEndsASaveTheAppNeverAnswers()
    {
        var app = new RecordingSaver((_, _) => new TaskCompletionSource<SaveOutcome>().Task);
        var (viewer, document) = await Opened(app);
        var saving = viewer.SaveDocumentAsync(document);
        await Until("the file", () => app.Files.Count == 1);
        await viewer.DisposeAsync();
        Assert.Equal(PdfErrorCode.InstanceClosed, (await Assert.ThrowsAsync<PdfException>(() => saving)).Code);
    }

    /// <summary>The app may hold a save for as long as a dialog is open. Disposal gives other calls time, but not that one.</summary>
    [Fact]
    public async Task DisposingTheViewerDoesNotWaitForASaveTheAppHas()
    {
        var log = new RecordingLogger();
        var app = new RecordingSaver((_, _) => new TaskCompletionSource<SaveOutcome>().Task);
        var (viewer, document) = await Opened(app, new PdfViewerOptions { Logger = log });
        var saving = viewer.SaveDocumentAsync(document);
        await Until("the file", () => app.Files.Count == 1);
        await viewer.DisposeAsync();
        Assert.Equal(PdfErrorCode.InstanceClosed, (await Assert.ThrowsAsync<PdfException>(() => saving)).Code);
        Assert.DoesNotContain(log.Entries, entry => entry.Message.Contains("still in flight"));
    }

    sealed class ThrowingLogger : Microsoft.Extensions.Logging.ILogger
    {
        int asked;
        public int Asked => Volatile.Read(ref asked);
        static InvalidOperationException Broken => new("the logger is broken");
        public IDisposable? BeginScope<TState>(TState state) where TState : notnull => throw Broken;
        public bool IsEnabled(Microsoft.Extensions.Logging.LogLevel logLevel) => throw Broken;
        public void Log<TState>(Microsoft.Extensions.Logging.LogLevel logLevel, Microsoft.Extensions.Logging.EventId eventId, TState state, Exception? exception, Func<TState, Exception?, string> formatter)
        {
            Interlocked.Increment(ref asked);
            throw Broken;
        }
    }

    sealed class BrokenTarget : IFormFocusTarget
    {
        public bool Focus(bool select) => throw new InvalidOperationException("no window");
    }

    /// <summary>The viewer logs on the kernel's thread and before it answers a save, so a logger that throws may not get through.</summary>
    [Fact]
    public async Task ALoggerThatThrowsEndsNeitherASaveNorTheViewer()
    {
        var log = new ThrowingLogger();
        var app = new RecordingSaver((_, _) => throw new IOException("no disk"));
        var (viewer, document) = await Opened(app, new PdfViewerOptions { Logger = log, Interaction = true, Form = new FormConfig() }, "unsigned_sigfield");
        await using var _v = viewer;
        var failed = await Assert.ThrowsAsync<PdfException>(() => viewer.SaveDocumentAsync(document).WaitAsync(TimeSpan.FromSeconds(10)));
        Assert.Contains("no disk", failed.Detail);

        // A callback on the kernel's thread.
        using var form = await viewer.GetFormAsync(document);
        await form.RefreshAsync();
        var widget = (await form.GetFillItemsAsync((await viewer.GetPagesAsync(document))[0].Page))[0];
        using var attached = await form.AttachFocusTargetAsync(widget.AnnotationRef!, new BrokenTarget());
        var before = log.Asked;
        await form.FocusAsync(widget.FieldRef).WaitAsync(TimeSpan.FromSeconds(10));
        Assert.True(log.Asked > before, "the callback's failure was not logged");
        Assert.Single(await viewer.GetDocumentsAsync());
    }

    [Fact]
    public async Task ASaverMayReadTheDocumentAndDisposeTheViewer()
    {
        PdfViewer? viewer = null;
        DocumentInfo? document = null;
        var disposed = new TaskCompletionSource<int>(TaskCreationOptions.RunContinuationsAsynchronously);
        var app = new RecordingSaver(async (_, _) =>
        {
            var pages = (await viewer!.GetPagesAsync(document!)).Count;
            await viewer.DisposeAsync();
            disposed.SetResult(pages);
            return SaveOutcome.Saved;
        });
        (viewer, document) = await Opened(app);
        var saving = viewer.SaveDocumentAsync(document);
        Assert.Equal(document.PageCount, await disposed.Task.WaitAsync(TimeSpan.FromSeconds(20)));
        await Assert.ThrowsAsync<PdfException>(() => saving);
    }

    static PdfViewerOptions WithCommands => new PdfViewerOptionsBuilder().Interaction().History().Selection().Annotation("").Commands()
        .StandardCommands([StandardCommandList.Document, StandardCommandList.History]).Build();

    [Fact]
    public async Task ADownloadGoesToThePlatformUnlessACommandsPlatformSavesFiles()
    {
        var app = new RecordingSaver();
        var (viewer, document) = await Opened(app, WithCommands);
        await using var _v = viewer;
        using var commands = await viewer.GetCommandsAsync();
        await commands.ExecuteAsync("document:download", document);
        Assert.Single(app.Files);
        var clipboard = new RecordingPlatform();
        viewer.SetCommandsPlatform(clipboard, savesFiles: false);
        await commands.ExecuteAsync("document:download", document);
        Assert.Equal((2, 0), (app.Files.Count, clipboard.Saved.Count));
        // As before there was a viewer platform.
        viewer.SetCommandsPlatform(clipboard);
        await commands.ExecuteAsync("document:download", document);
        Assert.Equal(SaveOutcome.Saved, await viewer.SaveDocumentAsync(document));
        Assert.Equal((3, 1), (app.Files.Count, clipboard.Saved.Count));
    }

    [Fact]
    public async Task WithOnlyACommandsPlatformASaveGoesToIt()
    {
        var old = new RecordingPlatform();
        var (viewer, document) = await Opened(null, WithCommands);
        await using var _v = viewer;
        viewer.SetCommandsPlatform(old);
        Assert.Equal(SaveOutcome.Saved, await viewer.SaveDocumentAsync(document));
        Assert.Equal("application/pdf", Assert.Single(old.Saved).Type);
    }

    // Addresses.

    static async Task<ActionNodeStatus> Run(ActionsCapability actions, PdfActionTree tree) =>
        (await actions.ExecuteAsync(tree, ActionsTests.User)).Nodes[0].Status;

    /// <summary>The answer, the event and the outline all say the address was handed over, so an app opens it once.</summary>
    [Fact]
    public async Task ALinkIsHandedToThePlatformOnce()
    {
        var app = new RecordingOpener();
        var (viewer, document) = await Opened(app, new PdfViewerOptions { Interaction = true, Annotation = "", Link = true, Outline = true });
        await using var _v = viewer;
        using var link = await viewer.GetLinkAsync(document);
        var page = (await viewer.GetPagesAsync(document))[0].Page;
        await link.EnsureLoadedAsync(page);
        using var timeout = new CancellationTokenSource(TimeSpan.FromSeconds(10));
        var events = link.ObserveEvents(timeout.Token);
        var expected = new LinkActivation.OpenedUri("https://example.invalid/target");
        Assert.Equal(expected, await link.ActivateAtAsync(page, new PdfPoint(100, 145)));
        await foreach (var e in events)
        {
            if (e is not LinkEvent.Activated activated) continue;
            Assert.Equal(expected, activated.Activation);
            break;
        }
        // What the file writes, and the complete address the app gets.
        Assert.Equal(new LinkActivation.OpenedUri("www.a.test"), await link.ActivateAsync("""{"kind":"uri","uri":"www.a.test"}"""));
        Assert.IsType<LinkActivation.Reported>(await link.ActivateAsync("""{"kind":"uri","uri":"javascript:alert(1)"}"""));
        await Until("both addresses", () => app.Opened.Count >= 2);
        await viewer.GetPagesAsync(document);
        Assert.Equal([("https://example.invalid/target", document.Id), ("https://www.a.test", document.Id)], app.Opened);
    }

    [Fact]
    public async Task WithoutAPlatformALinkIsReportedToTheAppAsBefore()
    {
        var app = new RecordingOpener();
        var (viewer, document) = await Opened(app, new PdfViewerOptions { Interaction = true, Link = true });
        await using var _v = viewer;
        viewer.SetPlatform(null);
        using var link = await viewer.GetLinkAsync(document);
        Assert.Equal(new LinkActivation.Uri("https://a.test/"), await link.ActivateAsync("""{"kind":"uri","uri":"https://a.test/"}"""));
        Assert.Empty(app.Opened);
    }

    [Fact]
    public async Task AnActionOpensAnAddressWithNoHandlerInstalled()
    {
        var app = new RecordingOpener();
        var (viewer, document) = await Opened(app, Everything);
        await using var _v = viewer;
        using var actions = await viewer.GetActionsAsync(document);
        Assert.Equal(ActionNodeStatus.Executed, await Run(actions, ActionsTests.UriTree("www.a.test")));
        Assert.Equal(ActionNodeStatus.Blocked, await Run(actions, ActionsTests.UriTree("file:///etc/passwd")));
        await Until("the address", () => app.Opened.Count == 1);
        Assert.Equal([("https://www.a.test", document.Id)], app.Opened);
    }

    /// <summary>An app from before there was a platform installs nothing new, and gets what it got.</summary>
    [Fact]
    public async Task AnActionUiHandlerWithNoPlatformStillGetsEverything()
    {
        var (viewer, document) = await Opened(null, Everything);
        await using var _v = viewer;
        using var actions = await viewer.GetActionsAsync(document);
        var ui = new RecordingUI();
        await actions.SetUiHandlerAsync(ui);
        Assert.Equal(ActionNodeStatus.Executed, await Run(actions, ActionsTests.UriTree("https://a.test/")));
        Assert.Equal(ActionNodeStatus.Executed, await Run(actions, ActionsTests.ScriptTree("app.alert('hi')")));
        Assert.Equal(["https://a.test/"], ui.Opened);
        Assert.Equal(["hi"], ui.Alerts);
    }

    [Fact]
    public async Task AHandlerAndAPlatformOpenEachAddressOnce()
    {
        var app = new RecordingOpener();
        var (viewer, document) = await Opened(app, Everything);
        await using var _v = viewer;
        using var actions = await viewer.GetActionsAsync(document);
        var opens = new RecordingUI();
        var registration = await actions.SetUiHandlerAsync(opens);
        await Run(actions, ActionsTests.UriTree("https://a.test/1"));
        registration.Unregister();
        var doesNot = new RecordingUI();
        await actions.SetUiHandlerAsync(doesNot, new ActionUiSupport { OpenUri = false });
        await Run(actions, ActionsTests.UriTree("https://a.test/2"));
        await Until("the address", () => app.Opened.Count > 0);
        Assert.Equal(["https://a.test/1"], opens.Opened);
        Assert.Empty(doesNot.Opened);
        Assert.Equal([("https://a.test/2", document.Id)], app.Opened);
    }

    [Fact]
    public async Task AnOpenerThatThrowsIsReportedAndTheViewerKeepsWorking()
    {
        var thrown = new InvalidOperationException("no browser");
        var logger = new RecordingLogger();
        var (viewer, document) = await Opened(new RecordingOpener(thrown), Everything with { Logger = logger });
        await using var _v = viewer;
        using var timeout = new CancellationTokenSource(TimeSpan.FromSeconds(10));
        var reported = viewer.ObserveReportedErrors(timeout.Token);
        using var actions = await viewer.GetActionsAsync(document);
        Assert.Equal(ActionNodeStatus.Executed, await Run(actions, ActionsTests.UriTree("https://a.test/")));
        await foreach (var error in reported)
        {
            Assert.Contains("openUri failed", error.Detail);
            break;
        }
        Assert.Contains(logger.Entries, entry => entry.Error == thrown);
        Assert.NotEmpty(await viewer.GetPagesAsync(document));
    }

    // Messages.

    [Fact]
    public async Task AScriptsMessageReachesThePlatform()
    {
        var app = new RecordingAlertPresenter();
        var (viewer, document) = await Opened(app, Everything);
        await using var _v = viewer;
        using var actions = await viewer.GetActionsAsync(document);
        Assert.Equal(ActionNodeStatus.Executed, await Run(actions, ActionsTests.ScriptTree("app.alert('hi', 3, 0, 'Order'); app.alert('bye')")));
        await Until("both messages", () => app.Shown.Count == 2);
        Assert.Equal([("hi", "Order", document.Id), ("bye", null, document.Id)], app.Shown);
    }

    // Files the user picks.

    static ViewerFile Png() => new("tiny.png", "image/png", Fixture.Data("tiny.png"));

    static async Task<AnnotationCapability> AskForAStamp(PdfViewer viewer, DocumentInfo document, PdfPoint point)
    {
        var annotations = await viewer.GetAnnotationAsync(document);
        await (await viewer.GetInteractionAsync(document)).ActivateToolAsync(ToolId.Stamp);
        using var drafts = annotations.GetDrafts();
        Assert.True(await drafts.RequestStampAtAsync((await viewer.GetPagesAsync(document))[0].Page, point));
        return annotations;
    }

    [Fact]
    public async Task APickedFileIsPlacedWhereTheUserClicked()
    {
        var app = new RecordingPicker(_ => Task.FromResult<ViewerFile?>(Png()));
        var (viewer, document) = await Opened(app, fixture: "report");
        await using var _v = viewer;
        var annotations = await AskForAStamp(viewer, document, new PdfPoint(40, 60));
        for (var i = 0; i < 500 && (await annotations.ListAsync()).Count == 0; i++) await Task.Delay(20);
        Assert.Equal([AnnotationSubtype.Stamp], (await annotations.ListAsync()).Select(a => a.Subtype));
        var request = Assert.Single(app.Requests);
        var page = (await viewer.GetPagesAsync(document))[0].Page;
        Assert.Equal((document.Id, new PickFileKind.Stamp(), new PickFileTool(ToolId.Stamp, page, new PdfPoint(40, 60))),
            (request.DocumentId, request.Kind, request.Tool));
    }

    [Fact]
    public async Task APickWithoutAFilePlacesNothingAndTheNextOneIsAsked()
    {
        foreach (Func<PickFileRequest, Task<ViewerFile?>> pick in new Func<PickFileRequest, Task<ViewerFile?>>[]
        {
            _ => Task.FromResult<ViewerFile?>(null),
            _ => throw new OperationCanceledException(),
            _ => throw new InvalidOperationException("no dialog"),
            _ => null!,
            _ => Task.FromResult<ViewerFile?>(new ViewerFile("tiny.png", "image/png", default) with { Name = null! }),
        })
        {
            var first = true;
            var app = new RecordingPicker(request =>
            {
                if (!first) return Task.FromResult<ViewerFile?>(Png());
                first = false;
                return pick(request);
            });
            var (viewer, document) = await Opened(app, fixture: "report");
            await using var _v = viewer;
            await AskForAStamp(viewer, document, new PdfPoint(40, 60));
            await Until("the first pick", () => app.Requests.Count == 1);
            var annotations = await AskForAStamp(viewer, document, new PdfPoint(80, 90));
            for (var i = 0; i < 500 && (await annotations.ListAsync()).Count == 0; i++) await Task.Delay(20);
            Assert.Single(await annotations.ListAsync());
            Assert.Equal(2, app.Requests.Count);
        }
    }

    // The platform itself.

    /// <summary>The bare marker does nothing, so setting it is a mistake rather than a platform.</summary>
    sealed class Nothing : IViewerPlatform;

    [Fact]
    public async Task APlatformThatDoesNothingIsRefusedAndTheOneBeforeStays()
    {
        var app = new RecordingSaver();
        var (viewer, document) = await Opened(app);
        await using (viewer)
        {
            Assert.Throws<ArgumentException>(() => viewer.SetPlatform(new Nothing()));
            Assert.Equal(SaveOutcome.Saved, await viewer.SaveDocumentAsync(document));
        }
        Assert.Equal(PdfErrorCode.InstanceClosed, Assert.Throws<PdfException>(() => viewer.SetPlatform(app)).Code);
    }

    [Fact]
    public async Task ADocumentThatGetsItsOwnIdSaysSoBeforeItOpens()
    {
        await using var viewer = await PdfViewer.CreateAsync();
        using var timeout = new CancellationTokenSource(TimeSpan.FromSeconds(10));
        var events = viewer.ObserveDocumentEvents(timeout.Token);
        var document = await viewer.OpenAsync(Fixture.Data("report"));
        DocumentEvent.IdChanged? changed = null;
        await foreach (var e in events)
        {
            if (e is DocumentEvent.IdChanged c) changed = c;
            if (e is DocumentEvent.Opened opened)
            {
                Assert.Equal(document.Id, opened.Document.Id);
                break;
            }
        }
        Assert.Equal(document.Id, changed?.DocumentId);
        Assert.NotEqual(document.Id, changed?.PreviousDocumentId);
    }
}
