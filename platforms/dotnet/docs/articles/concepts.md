# Concepts

A few rules hold across every plugin: how geometry is measured, how things are named, what a
document allows, how changes reach you, how calls fail, and which thread runs what. This page
covers each once, so the topic pages don't have to.

The examples take `viewer`, a started <xref:EmbedPDF.PdfViewer>, and `document`, an open
<xref:EmbedPDF.DocumentInfo>.

## Coordinates

Every geometry the engine gives you or takes from you is in page space: PDF points (1/72 inch),
measured from the top left of the unrotated page, with y growing downward. Annotation rectangles,
text boxes, search hits and link targets all use it.

A page's `/Rotate` doesn't change page space. When you show a rotated page, convert with the
page's <xref:EmbedPDF.PageGeometry>:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Concepts.cs#coordinates)]

`ToDisplay` maps a point on the unrotated page to the page as shown, turned clockwise by its
rotation, and `ToPage` maps back. For a 90-degree page of unrotated width `w` and height `h`,
`(x, y)` shows at `(h - y, x)`. `DisplaySize` swaps width and height at 90 and 270 degrees.
A render with no `Rotation` in its <xref:EmbedPDF.RenderPageOptions> is unrotated page space
too. Set `Rotation` to the page's turn, or turn the image afterwards with
`PageGeometry.ToDisplay(PixelBuffer)`.

> [!NOTE]
> Page space is in points, not pixels. Multiply by your render scale to get pixels, and by your
> display's pixel density on top of that for a high-density screen.

## Identity

The engine names things by what survives an edit, and positions are a separate value.

A document is its <xref:EmbedPDF.DocumentInfo.Id>, a tab identity. It holds for as long as the
tab is open, with one exception: retrying a failed URL open may give the tab a new id, so use the
document that <xref:EmbedPDF.PdfViewer.RetryAsync*> returns.

A page is a <xref:EmbedPDF.PageRef>, the page object's number in the PDF. It survives page
moves. <xref:EmbedPDF.PageInfo> carries both the ref and the page's current `Index`, from 0,
which changes when pages move. Keep the ref; read the index when you need to show a page number.

An annotation is an <xref:EmbedPDF.AnnotationRef>: its page and its object number, or, for an
annotation with no object number, its position in the page's annotation list.

## Permissions

Two things limit what a document lets you do. The document's own permissions, set by its author
and enforced by its password, are one. The other is the scope you give the viewer in
<xref:EmbedPDF.PdfViewerOptions.Scope>: a list of capabilities such as `doc.download` or
`doc.annotate.modify` that every document opens with. A `null` scope follows the file's permission
flags and allows what they don't govern; `["*"]` is everything.

Ask before you offer an action:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Concepts.cs#permissions)]

A call the document or scope refuses throws <xref:EmbedPDF.PdfException> with
`permission-denied`. <xref:EmbedPDF.DocumentPermission> lists the permissions the engine knows;
the set is open, so a plugin's own permission is a string.

## Events

The viewer pushes changes to you as `IAsyncEnumerable<T>` streams. Each call to an `Observe...`
method is a fresh subscription, installed before the method returns, so nothing that happens
after the call is missed. You end one by cancelling its token, and it ends by itself when the
viewer is disposed.

Here `stop` is a token you cancel when the view that wants events goes away:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Concepts.cs#document-events)]

Every capability has its own `ObserveEvents` stream with the same rules. Here `search` is a
<xref:EmbedPDF.SearchCapability> you took for the document:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Concepts.cs#plugin-events)]

The streams don't all buffer the same way, and it matters for a reader that falls behind:

- Document events and plugin events keep every event until you read it. A subscription you stop
  reading holds every later event in memory, so cancel it rather than abandon it.
- <xref:EmbedPDF.PdfViewer.ObserveStateRevisions*> coalesces: a slow reader sees the newest
  revision. Read a snapshot after you subscribe; each later revision says it's stale.
- <xref:EmbedPDF.PdfViewer.ObserveReportedErrors*> keeps the newest 16 errors the kernel reports
  rather than throws, such as a callback of yours that threw.

Enumerate each subscription once.

## Errors

Every viewer and capability call throws <xref:EmbedPDF.PdfException>. Match its
<xref:EmbedPDF.PdfException.Code> with an exception filter:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Concepts.cs#errors)]

<xref:EmbedPDF.PdfErrorCode> is a struct rather than an enum, so a code the engine adds later
needs no new constant and breaks no `switch` of yours. `Detail` is the engine's message, for your
logs. `Name` says what raised the error and is for logging too, not for matching.

A few failures aren't a <xref:EmbedPDF.PdfException>:

- A null argument throws `ArgumentNullException`. A present but invalid one, such as a negative
  page index, is a <xref:EmbedPDF.PdfException> with `invalid-input`.
- An open that reads your file or stream lets that read's own exception through, unwrapped.
- A cancelled call throws `OperationCanceledException`, as the next section explains.

## Cancellation

Every call takes a <xref:System.Threading.CancellationToken> last. A token that has already fired
throws before the call is posted to the engine. Here `search` is a
<xref:EmbedPDF.SearchCapability>:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Concepts.cs#cancellation)]

Long work passes your token on to the engine: opening from a URL, saving, and the long reads and
writes of search, render, outline, attachments, page editing, metadata, selection, annotations,
forms, redaction, measurement, stamps and signatures. Cancel the token while one runs and the
engine stops at its next check. The rest run to completion once posted, because the engine has no
way to abandon them.

A cancelled call throws `OperationCanceledException`. When the engine saw the cancel, its
<xref:EmbedPDF.PdfException> with `operation-cancelled` is the inner exception.

> [!NOTE]
> Work on the engine's thread sees a cancel only when it next yields. Marking every search match
> for redaction, for example, stops between search slices or between two marks, and keeps the
> marks it already made.

## Threading

Every member of <xref:EmbedPDF.PdfViewer> and of every capability is safe to call from any
thread. The viewer runs one engine, the kernel, on a thread of its own, and runs your calls there
one at a time.

Your callbacks run on one of two threads, and each interface's remarks say which:

- On the kernel thread, synchronously: <xref:EmbedPDF.IInteractionHandler>,
  <xref:EmbedPDF.IPlatformFeedback>, <xref:EmbedPDF.IStageInitialViewProvider>,
  <xref:EmbedPDF.IStampLibraryStore>, <xref:EmbedPDF.IFormFocusTarget>, script engines, the
  action UI and submit handlers, a command's state hooks, and the signing members that answer at
  once, such as <xref:EmbedPDF.ISignatureTrust>. Return quickly, and never wait for the viewer
  there: the viewer's next call needs the thread you're holding.
- On the thread pool: <xref:EmbedPDF.IDocumentFetcher>, <xref:EmbedPDF.ILocaleLoader>,
  <xref:EmbedPDF.IActionExecutor>, <xref:EmbedPDF.IAnnotationFilePicker>, a command's run, and
  the signing members that do slow work, `ISignatureSigner.SignAsync` and
  `ISignatureTransport.PostAsync`. These may take their time.

A callback that throws never crashes the engine. A member that can return an error answers the
kernel with your exception's message, a `bool` member answers `false`, and the rest are logged
through the viewer's `ILogger` and dropped. Set the logger with
<xref:EmbedPDF.PdfViewerOptions.Logger> to see them.

## Lifetime

Dispose the viewer with `await using`. <xref:EmbedPDF.PdfViewer.DisposeAsync*> ends calls in
flight, closes every document, finishes every event stream and shuts the engine down. A second
call shares the first one's task. After it, every call throws `instance-closed`.

Capabilities are `IDisposable` too, and disposing one releases only its native handle.

> [!IMPORTANT]
> Shutting the engine down needs the kernel thread. From inside a kernel-thread callback, start
> disposal with `DisposeAsync()` and don't wait for it there. `Dispose()` from that thread
> throws `InvalidOperationException` instead of deadlocking, and so does
> `DisposeAsync().GetAwaiter().GetResult()`. Blocking with `AsTask().Wait()` can't be detected,
> and hangs. The same goes for an event stream's enumerator: await its `DisposeAsync()`, or
> dispose it on another thread.

A viewer you forget to dispose is released on a thread-pool thread after the garbage collector
finds it. A live event stream, or a callback that captures nothing of the viewer, doesn't keep it
alive. Don't rely on this: the engine and its open documents stay in memory until the collector
runs.

## Memory and storage

There's no cache to clear by hand. Two things do outlive a single call, and they're yours to
manage.

`EmbedPDF.Models`' <xref:EmbedPDF.Models.ThumbnailModel> keeps the 128 thumbnails used most
recently, up to about 128 MiB, for as long as you hold the model. Disposing it doesn't empty the
cache: drop your reference to the model to free them.

<xref:EmbedPDF.FileStampLibraryStore> writes one PDF per stamp library into the directory you give
it, and the files stay across runs. While the stamp capability's `PersistAsync` registration is
running, `DeleteLibraryAsync` removes the library's file too. Anything else in that directory,
the directory included, is the app's to remove.
