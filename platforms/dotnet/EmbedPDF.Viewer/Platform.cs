using Microsoft.Extensions.Logging;
using GF = uniffi.epdf_ffi;
using GH = uniffi.epdf_viewer_host;

namespace EmbedPDF;

/// <summary>
/// What your app does for the viewer outside it. Implement the parts your app
/// does, <see cref="IViewerUriOpener"/>, <see cref="IViewerFileSaver"/>,
/// <see cref="IViewerFilePicker"/> and <see cref="IViewerAlertPresenter"/>, on one
/// class, and set it with <see cref="PdfViewer.SetPlatform"/>. The viewer looks
/// at which ones the object implements; what your app doesn't do stays as it is
/// without a platform.
/// </summary>
/// <remarks>
/// <para>
/// Every member runs on a background thread, never on the viewer's thread or
/// your UI thread, so it may take its time and may call the viewer back. Go to
/// your UI thread for anything on screen. The task a member returns is its
/// answer: the viewer goes on when it ends.
/// </para>
/// <para>
/// A handler set for one part goes first: <see cref="IStandardCommandsPlatform"/>
/// for the commands that save, <see cref="IActionUiHandler"/> for a document's
/// actions, and <see cref="IAnnotationFilePicker"/> for its document's tools.
/// </para>
/// </remarks>
public interface IViewerPlatform;

/// <summary>Opens the web addresses a document's links and actions go to.</summary>
public interface IViewerUriOpener : IViewerPlatform
{
    /// <summary>
    /// Opens <paramref name="address"/>, which the user followed. It is
    /// complete, and its scheme is <c>http</c>, <c>https</c>, <c>mailto</c> or
    /// <c>tel</c>; the document's author wrote the rest. Calls come one at a
    /// time, in order, each once the task before it ended. When it throws,
    /// <see cref="PdfViewer.ObserveReportedErrors"/> says that an address
    /// failed, and <see cref="PdfViewerOptions.Logger"/> gets your exception.
    /// </summary>
    /// <param name="address">The complete address.</param>
    /// <param name="documentId">The document it is in.</param>
    Task OpenUriAsync(string address, string? documentId);
}

/// <summary>Stores the files the viewer saves.</summary>
public interface IViewerFileSaver : IViewerPlatform
{
    /// <summary>
    /// Stores <paramref name="file"/>, and says how that ended:
    /// <see cref="SaveOutcome.Saved"/> once it is stored, and
    /// <see cref="SaveOutcome.Cancelled"/> when the user cancelled. Every
    /// exception fails the save, an <see cref="OperationCanceledException"/>
    /// too. The code of a <see cref="PdfException"/> arrives when it names one
    /// of the viewer's own failures, such as
    /// <see cref="PdfErrorCode.PermissionDenied"/>, and anything else as
    /// <see cref="PdfErrorCode.OperationFailed"/>. After a cancel or a failure, the document keeps its unsaved changes.
    /// </summary>
    /// <remarks>
    /// <para>
    /// Store it as the document only when <see cref="SaveFileContext.Kind"/> is
    /// <see cref="SaveFileKind.Document"/>. The other kinds are files of their
    /// own.
    /// </para>
    /// <para>
    /// Saves of one document take turns: the next one, also from the
    /// <c>document:download</c> command, waits until this task ends. Cancelling
    /// the save, closing the document or setting another platform doesn't end
    /// that wait, so always end the task, and never wait here for another save
    /// of the same document. Reading the document here is fine.
    /// </para>
    /// </remarks>
    /// <param name="file">The file. It is yours to keep.</param>
    /// <param name="context">What it is.</param>
    /// <returns>Whether the file is stored, or the user cancelled.</returns>
    Task<SaveOutcome> SaveFileAsync(ViewerFile file, SaveFileContext context);
}

/// <summary>Asks the user for a file.</summary>
public interface IViewerFilePicker : IViewerPlatform
{
    /// <summary>
    /// The file the user picks, or <see langword="null"/> when they pick none.
    /// <see cref="OperationCanceledException"/>, and a <see cref="PdfException"/>
    /// with <see cref="PdfErrorCode.OperationCancelled"/>, are the same as
    /// <see langword="null"/>. Any other exception fails the pick, and so does a
    /// cancellation around a <see cref="TimeoutException"/>, which is how
    /// <see cref="HttpClient"/> reports its own timeout. Either way nothing is
    /// placed.
    /// </summary>
    /// <param name="request">What the file is for.</param>
    Task<ViewerFile?> PickFileAsync(PickFileRequest request);
}

/// <summary>Shows a document's messages.</summary>
public interface IViewerAlertPresenter : IViewerPlatform
{
    /// <summary>
    /// Shows what a document's script says, or why its form refuses a value.
    /// The text is the document's own: show it as such. The document doesn't
    /// wait. Calls come one at a time, in order, so a task that ends when the
    /// user closes the message shows them one after another. An exception goes
    /// where <see cref="IViewerUriOpener.OpenUriAsync"/>'s does.
    /// </summary>
    /// <param name="message">The message.</param>
    /// <param name="title">The document's own title for it, when it gives one.</param>
    /// <param name="documentId">The document it is from.</param>
    Task AlertAsync(string message, string? title, string? documentId);
}

/// <summary>A file the viewer saves, or one the user picked.</summary>
/// <param name="Name">Its name with an extension. A name from a document is its author's: don't use it as a path.</param>
/// <param name="ContentType">Its media type.</param>
/// <param name="Bytes">Its contents.</param>
public sealed record ViewerFile(string Name, string ContentType, ReadOnlyMemory<byte> Bytes);

/// <summary>What the file is that <see cref="IViewerFileSaver.SaveFileAsync"/> stores.</summary>
/// <param name="DocumentId">The document it comes from, or <see langword="null"/> when it comes from none.</param>
/// <param name="Kind">What it is.</param>
public sealed record SaveFileContext(string? DocumentId, SaveFileKind Kind);

/// <summary>What a file is that the viewer saves.</summary>
public abstract record SaveFileKind
{
    private protected SaveFileKind() { }

    /// <summary>The document, with every change.</summary>
    public sealed record Document : SaveFileKind;

    /// <summary>A picture of a part of a page.</summary>
    public sealed record Snapshot : SaveFileKind;

    /// <summary>A file the document carries.</summary>
    public sealed record Attachment : SaveFileKind;

    /// <summary>Some of the document's pages, as a PDF.</summary>
    public sealed record Pages : SaveFileKind;

    /// <summary>The document as it was when it was signed.</summary>
    public sealed record SignedRevision : SaveFileKind;

    /// <summary>A stamp library, as a PDF.</summary>
    public sealed record StampLibrary : SaveFileKind;

    /// <summary>A saved signature, as a PDF.</summary>
    public sealed record Signature : SaveFileKind;

    /// <summary>A kind this version has no case for.</summary>
    /// <param name="Name">The engine's name for it.</param>
    public sealed record Other(string Name) : SaveFileKind;
}

/// <summary>What <see cref="IViewerFilePicker.PickFileAsync"/> asks for.</summary>
/// <param name="DocumentId">The document the file goes into, or <see langword="null"/> when it goes into none.</param>
/// <param name="Kind">What the file is for.</param>
/// <param name="Accept">Which files make sense, as media types and extensions (<c>.pdf,application/pdf</c>), or <see langword="null"/> for any. A hint for the dialog: the viewer looks at the file itself.</param>
/// <param name="Tool">The tool that asks, or <see langword="null"/> when no tool does.</param>
public sealed record PickFileRequest(string? DocumentId, PickFileKind Kind, string? Accept, PickFileTool? Tool);

/// <summary>What a file the user picks is for.</summary>
public abstract record PickFileKind
{
    private protected PickFileKind() { }

    /// <summary>A document to open.</summary>
    public sealed record Document : PickFileKind;

    /// <summary>A PDF whose pages go into the document.</summary>
    public sealed record Pages : PickFileKind;

    /// <summary>A file the document will carry.</summary>
    public sealed record Attachment : PickFileKind;

    /// <summary>A picture to place on a page.</summary>
    public sealed record Stamp : PickFileKind;

    /// <summary>A stamp library to add.</summary>
    public sealed record StampLibrary : PickFileKind;

    /// <summary>A picture of a signature or initials to save.</summary>
    public sealed record Signature : PickFileKind;

    /// <summary>A kind this version has no case for.</summary>
    /// <param name="Name">The engine's name for it.</param>
    public sealed record Other(string Name) : PickFileKind;
}

/// <summary>The tool that asks for a file, and where the user clicked with it.</summary>
/// <param name="Id">The tool.</param>
/// <param name="Page">The page.</param>
/// <param name="Point">The point on the page.</param>
public sealed record PickFileTool(ToolId Id, PageRef Page, PdfPoint Point);

/// <summary>
/// How a save ended: what <see cref="IViewerFileSaver.SaveFileAsync"/> answers,
/// and <see cref="PdfViewer.SaveDocumentAsync"/> returns. A save that failed
/// throws instead.
/// </summary>
public enum SaveOutcome
{
    /// <summary>The app stored the file.</summary>
    Saved,
    /// <summary>The user cancelled. The document still has its unsaved changes.</summary>
    Cancelled,
}

internal static partial class Ffi
{
    internal static ViewerFile ToPublic(GH.ViewerFile file) => new(file.Name, file.ContentType, file.Bytes);

    static SaveFileKind ToPublic(GH.SaveFileKind kind) => kind switch
    {
        GH.SaveFileKind.Document => new SaveFileKind.Document(),
        GH.SaveFileKind.Snapshot => new SaveFileKind.Snapshot(),
        GH.SaveFileKind.Attachment => new SaveFileKind.Attachment(),
        GH.SaveFileKind.Pages => new SaveFileKind.Pages(),
        GH.SaveFileKind.SignedRevision => new SaveFileKind.SignedRevision(),
        GH.SaveFileKind.StampLibrary => new SaveFileKind.StampLibrary(),
        GH.SaveFileKind.Signature => new SaveFileKind.Signature(),
        GH.SaveFileKind.Other other => new SaveFileKind.Other(other.Name),
        _ => new SaveFileKind.Other(kind.GetType().Name),
    };

    internal static SaveFileContext ToPublic(GH.SaveFileContext context) => new(context.DocumentId, ToPublic(context.Kind));

    static PickFileKind ToPublic(GH.PickFileKind kind) => kind switch
    {
        GH.PickFileKind.Document => new PickFileKind.Document(),
        GH.PickFileKind.Pages => new PickFileKind.Pages(),
        GH.PickFileKind.Attachment => new PickFileKind.Attachment(),
        GH.PickFileKind.Stamp => new PickFileKind.Stamp(),
        GH.PickFileKind.StampLibrary => new PickFileKind.StampLibrary(),
        GH.PickFileKind.Signature => new PickFileKind.Signature(),
        GH.PickFileKind.Other other => new PickFileKind.Other(other.Name),
        _ => new PickFileKind.Other(kind.GetType().Name),
    };

    internal static PickFileRequest ToPublic(GH.PickFileRequest request) => new(
        request.DocumentId, ToPublic(request.Kind), request.Accept,
        request.Tool is { } tool ? new PickFileTool(new ToolId(tool.Id), ToPublic(tool.Page), ToPublic(tool.Point)) : null);
}

/// <summary>
/// The app's platform behind the generated trait. The engine calls it on
/// background threads of its own, never on the kernel's, and takes an error
/// from every member.
/// </summary>
internal sealed class PlatformAdapter(IViewerPlatform app, ILogger logger, CallsInFlight calls) : GH.ViewerPlatform
{
    internal static GH.ViewerPlatformSupport SupportOf(IViewerPlatform app) => new(
        OpenUri: app is IViewerUriOpener, SaveFile: app is IViewerFileSaver,
        PickFile: app is IViewerFilePicker, Alert: app is IViewerAlertPresenter);

    public GH.ViewerPlatformSupport Support() => SupportOf(app);

    // The engine sends the next address or message when this one returns, so
    // these two wait for the app's task on the engine's own thread for it.
    public void OpenUri(string address, string? documentId) => Wait(nameof(IViewerUriOpener), () => ((IViewerUriOpener)app).OpenUriAsync(address, documentId));

    public void Alert(string message, string? title, string? documentId) => Wait(nameof(IViewerAlertPresenter), () => ((IViewerAlertPresenter)app).AlertAsync(message, title, documentId));

    // The engine's report says only which of the two failed, so the app's own
    // exception goes to the log.
    void Wait(string part, Func<Task?> call)
    {
        try
        {
            call()?.GetAwaiter().GetResult();
        }
        catch (Exception error)
        {
            logger.LogWarning(error, "The app's {Part} failed.", part);
            throw new GF.HostException.Failed(error.Message);
        }
    }

    public void SaveFile(GH.ViewerFile file, GH.SaveFileContext context, GH.SaveFileCompletion completion) => _ = Task.Run(async () =>
    {
        GF.HostFailure? failure = null;
        var outcome = SaveOutcome.Saved;
        calls.AppHasFile();
        try
        {
            var saving = ((IViewerFileSaver)app).SaveFileAsync(Ffi.ToPublic(file), Ffi.ToPublic(context))
                ?? throw new InvalidOperationException("The platform returned no task, so nobody knows whether the file is stored.");
            outcome = await saving.ConfigureAwait(false);
            if (outcome is not (SaveOutcome.Saved or SaveOutcome.Cancelled))
            {
                throw new InvalidOperationException($"The platform returned {outcome}, which is no {nameof(SaveOutcome)}.");
            }
        }
        catch (Exception error)
        {
            logger.LogDebug(error, "A viewer platform's save failed.");
            failure = SaveFailure(error);
        }
        // First: once it is answered, the save's own call can end, and a
        // disposal that still counted the app as busy would then stop waiting
        // for another call.
        calls.AppAnswered();
        Answer(completion, () =>
        {
            if (failure is not null) completion.FailWith(failure);
            else if (outcome is SaveOutcome.Cancelled) completion.Cancelled();
            else completion.Saved();
        });
    });

    public void PickFile(GH.PickFileRequest request, GH.PickFileCompletion completion) => _ = Task.Run(async () =>
    {
        GF.HostFailure? failure = null;
        GH.ViewerFile? picked = null;
        try
        {
            var picking = ((IViewerFilePicker)app).PickFileAsync(Ffi.ToPublic(request))
                ?? throw new InvalidOperationException("The platform returned no task.");
            if (await picking.ConfigureAwait(false) is { } file)
            {
                picked = new GH.ViewerFile(
                    file.Name ?? throw new InvalidOperationException("The picked file has no name."),
                    file.ContentType ?? throw new InvalidOperationException("The picked file has no content type."), Bytes.Array(file.Bytes));
            }
        }
        catch (Exception error)
        {
            failure = PickFailure(error);
        }
        Answer(completion, () =>
        {
            if (picked is not null) completion.Picked(picked);
            else if (failure is not null) completion.FailWith(failure);
            else completion.Cancelled();
        });
    });

    /// <summary>
    /// The codes a failed save can carry: <c>code::ALL</c> in
    /// <c>crates/epdf-kernel/src/error.rs</c>, without the one for a cancel.
    /// </summary>
    static readonly HashSet<PdfErrorCode> SaveCodes =
    [
        PdfErrorCode.PermissionDenied, PdfErrorCode.Unsupported, PdfErrorCode.NotFound, PdfErrorCode.NotReady,
        PdfErrorCode.InvalidInput, PdfErrorCode.Conflict, PdfErrorCode.InstanceClosed, PdfErrorCode.OperationFailed,
    ];

    /// <summary>
    /// The kernel's failure for a save that threw. The user's cancel is
    /// returned, so nothing thrown is one. Rust reads a cancel out of
    /// <c>operation-cancelled</c>, out of the engine's <c>Aborted</c>, and out of
    /// the name <c>AbortError</c> when it doesn't know the code. So only a code
    /// from <see cref="SaveCodes"/> passes, and any other is
    /// <c>operation-failed</c>.
    /// </summary>
    static GF.HostFailure SaveFailure(Exception error) => error is PdfException pdf
        ? new(pdf.Name, pdf.Detail, (SaveCodes.Contains(pdf.Code) ? pdf.Code : PdfErrorCode.OperationFailed).Value)
        : new(error.GetType().Name, error.Message, PdfErrorCode.OperationFailed.Value);

    /// <summary>
    /// The kernel's failure for a pick that threw, or <see langword="null"/>
    /// when the user cancelled it. <see cref="HttpClient"/> reports its own
    /// timeout as a cancellation too, and that one is a failure.
    /// </summary>
    GF.HostFailure? PickFailure(Exception error)
    {
        if (error is OperationCanceledException && error.InnerException is not TimeoutException) return null;
        logger.LogDebug(error, "A viewer platform's pick failed.");
        return FetcherAdapter.Failure(error, cancelled: false);
    }

    static void Answer(IDisposable completion, Action answer)
    {
        try
        {
            answer();
        }
        catch (Exception)
        {
            // The viewer shut down first; nobody waits for this answer.
        }
        finally
        {
            completion.Dispose();
        }
    }
}

public sealed partial class PdfViewer
{
    /// <summary>
    /// What your app does for the viewer outside it: open web addresses, save
    /// files, ask the user for one, and show a document's messages. The viewer
    /// looks at which of <see cref="IViewerUriOpener"/>,
    /// <see cref="IViewerFileSaver"/>, <see cref="IViewerFilePicker"/> and
    /// <see cref="IViewerAlertPresenter"/> the object implements.
    /// <see langword="null"/> takes the platform away.
    /// </summary>
    /// <remarks>
    /// <para>
    /// It counts for every document, open or not. Set it once, and again only
    /// to change it: addresses and messages that still wait behind one your app
    /// is busy with are dropped, and reported on
    /// <see cref="ObserveReportedErrors"/>. A file your app already has stays
    /// with the platform that got it, and its answer still counts.
    /// </para>
    /// <para>
    /// The viewer holds the platform until it is replaced or the viewer is
    /// disposed, so one that captures the viewer keeps an abandoned viewer from
    /// being collected. A member that runs by then goes on.
    /// </para>
    /// <para>
    /// With an <see cref="IStandardCommandsPlatform"/> that saves files set too,
    /// <see cref="SaveDocumentAsync"/> saves through your
    /// <see cref="IViewerFileSaver"/>, and <c>document:download</c> and
    /// <c>snapshot:save</c> through the commands platform. Pass
    /// <see langword="false"/> for <c>savesFiles</c> to
    /// <see cref="SetCommandsPlatform(IStandardCommandsPlatform?, bool)"/> to
    /// have them all come here.
    /// </para>
    /// </remarks>
    /// <exception cref="ArgumentException">The object implements none of the four, so it does nothing. The platform set before stays.</exception>
    /// <exception cref="PdfException"><see cref="PdfErrorCode.InstanceClosed"/> after disposal.</exception>
    public void SetPlatform(IViewerPlatform? platform)
    {
        NativeRuntime.EnsureLoaded();
        ThrowIfClosed();
        if (platform is not null && PlatformAdapter.SupportOf(platform) == new GH.ViewerPlatformSupport())
        {
            throw new ArgumentException(
                $"{platform.GetType()} implements none of {nameof(IViewerUriOpener)}, {nameof(IViewerFileSaver)}, {nameof(IViewerFilePicker)} and {nameof(IViewerAlertPresenter)}.", nameof(platform));
        }
        try
        {
            host.SetPlatform(platform is null ? null : new PlatformAdapter(platform, Logger, calls));
        }
        catch (Exception error) when (error is ObjectDisposedException or GF.ViewerException)
        {
            throw PdfException.From(error);
        }
    }
}
