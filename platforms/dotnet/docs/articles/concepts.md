# Concepts

A few rules hold across every plugin: how geometry is measured, how things are named, what a
document allows, how changes reach you, how calls fail, and which thread runs what. This page
covers each once, so the topic pages don't have to.

The examples take `viewer`, a started <xref:EmbedPDF.PdfViewer>, and `document`, an open
<xref:EmbedPDF.DocumentInfo>.

## Coordinates

Every geometry the engine gives you or takes from you is in page space: PDF points (1/72 inch),
measured from the top left of the unrotated page, with y growing downward. Annotation rectangles,
text boxes, search hits and link targets all use it. The page is its crop box, the part a reader
shows, so the top left corner is `(0, 0)` even when the file's crop box starts somewhere else.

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

To draw something of your own over a page, such as a frame around a word, turn its box to the page
as shown and scale it to the image. Here `page` is a <xref:EmbedPDF.PageInfo>, `box` a rectangle in
page space, and `imageWidth` the width of the page's image in pixels:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Concepts.cs#overlay)]

From a click on that image to the page, go the other way. `click` is in the image's pixels:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Concepts.cs#click)]

An image of a part of the page, made with `Rect`, starts at that rectangle and isn't turned: the page's
`x` is `rect.X + click.X / scale`, and `y` the same with `rect.Y`.

A viewport driven by the stage scrolls and zooms as well. There, ask
<xref:EmbedPDF.StageCapability.PageRectToViewportAsync*> for the rectangle instead.

Rotations are degrees clockwise. Colors are red, green and blue without transparency; opacity is a
separate value from 0 to 1. A gray or CMYK color in a file reads as RGB. Writing the color you read
back to an annotation leaves the file's own value alone, and a different color is written as RGB.

Lengths, such as a stroke width or a font size, are points in every space. Along a line, a positive
`Leader` length and a positive `CaptionOffset.Perpendicular` point to the left as you go from its
start to its end: above a line drawn from left to right. `CaptionOffset.Along` runs toward the end.

The corners of a <xref:EmbedPDF.PdfQuad> are named as the text stands, not as the page shows it.
`UpperLeft` to `UpperRight` is the top edge of the letters, so on text turned upside down
`UpperLeft` is at the bottom right.

### The file's own numbers

Other PDF tools often report the numbers written in the file, where y grows upward from the bottom
and the crop box can start anywhere. Convert with the crop box's left and top edges, which here are
`cropLeft` and `cropTop`:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Concepts.cs#file-numbers)]

The packages have no call for this in either direction, so copy these lines. The way back, for a point
and a box another tool gave you:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Concepts.cs#from-file-numbers)]

Say the crop box goes from (10, 20) to (605, 862), so `cropLeft` is 10 and `cropTop` is 862. A box
from (110, 700) to (210, 750) in the file's numbers is `new PdfRect(100, 112, 100, 50)` in page space.
Convert a quad corner by corner, as four points.

The viewer doesn't tell you the crop box. Read it with the tool that gave you the numbers, or with
[the engine reader](engine-reader.md), whose `PageInfo` has `PdfCropBox`. A crop box that reaches past the
media box is cut back to it, so use the smaller one. A destination from another tool is a point too:
convert it with the crop box of the page it goes to, not of the page its link is on. In a file whose crop box
starts at `(0, 0)`, `cropLeft` is 0 and `cropTop` is the page's height.

### Which one to use

| Job | Coordinates |
|---|---|
| Any call of the viewer | Page space |
| Drawing over a stage | Viewport units, from `PageRectToViewportAsync` |
| Drawing on a page's picture | Pixels: the page as shown, times the scale |
| Another PDF tool | The file's own numbers |

For a system of your own, such as a canvas or a map, keep one transform from page space. Apply it where
you draw, and undo it where you read the pointer.

## Identity

The engine names things by what survives an edit, and positions are a separate value.

A document is its <xref:EmbedPDF.DocumentInfo.Id>, a tab identity. It holds for as long as the
tab is open, with one exception: retrying a failed URL open may give the tab a new id, so use the
document that <xref:EmbedPDF.PdfViewer.RetryAsync*> returns.

A page is a <xref:EmbedPDF.PageRef>, the page object's number in the PDF. It survives page
moves. <xref:EmbedPDF.PageInfo> carries both the ref and the page's current `Index`, from 0,
which changes when pages move. Keep the ref; read the index when you need to show a page number.
Here `bookmarked` is a ref you kept:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Concepts.cs#identity)]

An annotation is an <xref:EmbedPDF.AnnotationRef>: its page and its object number, or, for an
annotation with no object number, its position in the page's annotation list. Annotations the
viewer makes always have a number. An `Index` ref comes only from a file another program wrote. It
holds while the document is open, but once any annotation on its page has changed, a save gives it a
number. So read the list again rather than store an `Index` ref.

Both refs compare by value, so `==` works and they can be keys in a `Dictionary`. While the document is
open, the number of a deleted page or annotation is never given to another one: an old ref gives
`not-found`, not somebody else's annotation. Undoing the delete brings back the same ref.

### Storing a reference

Page and annotation numbers survive a save, in both save modes, and mean something only together
with that file. Store them next to an identifier of the file. They say nothing about a different
document, and nothing about one that another program rewrote. After a save with `SaveMode.Rewrite`, a new
page or annotation can get the number of a deleted one. This makes the refs again from two stored numbers:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Concepts.cs#stored-refs)]

To find one annotation in several copies of a document, use its name. The viewer gives each
annotation it makes a unique `Nm`, which you can set yourself through
<xref:EmbedPDF.AnnotationCommonFields>, and <xref:EmbedPDF.OpenDocumentOptions.AnnotationNamePrefix>
puts your own text in front of the generated ones. To read it back, take `nm` from the JSON in
<xref:EmbedPDF.AnnotationInfo.FieldsJson>. An annotation another program made can lack an `Nm` or share
one with others, so be ready for none or several unless the name is yours. You can't pick or reserve an
object number.

## Permissions

Two things limit what a person may do with a document. One is the file: its password can come with
flags that forbid printing, copying or changes, and its signatures can forbid edits. The other is
the scope you give the viewer in <xref:EmbedPDF.PdfViewerOptions.Scope>, a list of permissions such
as `doc.download` or `doc.annotate.modify` that every document opens with. A `null` scope follows the
file's flags and allows what they don't govern; `["*"]` is everything the signatures leave.

Ask before you offer an action:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Concepts.cs#permissions)]

Most capabilities have checks of their own, such as `CanSearchAsync` and `CanUpdateAsync`, which take
more into account than one permission. A refused call throws <xref:EmbedPDF.PdfException> with
`permission-denied`. <xref:EmbedPDF.DocumentPermission> lists the permissions the engine knows;
the set is open, so a plugin's own permission is a string.

`DocumentPermission.Print` tells you whether the document allows printing. The packages have no call
that prints, so check it before your app gives the saved bytes to a print system.

[Permissions](permissions.md) has every permission, the scopes that let people change only their own
work, and what a signed document forbids.

## Events

The viewer pushes changes to you as `IAsyncEnumerable<T>` streams. Each call to an `Observe...`
method is a fresh subscription, installed before the method returns, so nothing that happens
after the call is missed. You end one by cancelling its token, which throws
`OperationCanceledException` out of your `await foreach`, so catch it there. When the viewer is
disposed the loop just ends.

Here `stop` is a token you cancel when the view that wants events goes away:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Concepts.cs#document-events)]

Most capabilities have an `ObserveEvents` stream of their own with the same rules. Page edits come
as `DocumentEvent.PagesChanged` instead. Here `search` is a <xref:EmbedPDF.SearchCapability> you
took for the document:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Concepts.cs#plugin-events)]

| Events | Raised for |
|---|---|
| <xref:EmbedPDF.DocumentEvent> | Opening, a password needed, closing, the active document, pages |
| <xref:EmbedPDF.StageEvent> | Page, zoom, camera, viewport and settings |
| <xref:EmbedPDF.RenderEvent> | Pages to draw again, finished and failed renders |
| <xref:EmbedPDF.SearchEvent> | A search's start, progress and end, and the current hit |
| <xref:EmbedPDF.SelectionEvent> | Selected text |
| <xref:EmbedPDF.InteractionEvent> | The active tool, gestures and the cursor |
| <xref:EmbedPDF.LinkEvent> | Links loaded and followed |
| <xref:EmbedPDF.AnnotationEvent> | Annotations made, changed and deleted, drafts, selection, comments, failed writes |
| <xref:EmbedPDF.RedactionEvent>, <xref:EmbedPDF.MeasurementEvent> | Marks and applied redactions; scale and calibration |
| <xref:EmbedPDF.StampEvent> | Stamp libraries, their stamps, and the one ready to place |
| <xref:EmbedPDF.FormEvent> | Values, fields, focus, groups and refused input |
| <xref:EmbedPDF.SignatureEvent> | Signing, filling, validation, and a change that would break a signature |
| <xref:EmbedPDF.HistoryEvent> | Undo, redo, and an undo that failed |
| <xref:EmbedPDF.OutlineEvent>, <xref:EmbedPDF.AttachmentEvent>, <xref:EmbedPDF.MetadataEvent> | Changes to each |
| <xref:EmbedPDF.ActionsEvent> | Document actions and scripts that ran, or failed |
| <xref:EmbedPDF.CommandsEvent> | Commands that ran, or failed |
| <xref:EmbedPDF.ViewManagerEvent>, <xref:EmbedPDF.ShellEvent> | Panes, open surfaces and menus |
| <xref:EmbedPDF.I18nEvent> | The language changed, or one failed to load |

An event that says content changed means the engine applied the change. A read can show it slightly
earlier, while <xref:EmbedPDF.AnnotationCapability.IsPendingAsync*> is still `true` for an
annotation. If the engine then refuses the change, the annotation goes back to what it was and
`AnnotationEvent.WriteFailed` says why. `Resynced` means the whole list was read again, so read
yours again too.

Your `await foreach` runs beside your other code, so an event can reach it before or after the `await` of
the call that caused it returns. Don't count on either.

To follow whether the document has unsaved edits, count these events, as
[Know when there's something to save](opening-and-saving.md#know-when-theres-something-to-save)
shows. [What an undo covers](document-structure.md#what-an-undo-covers) says which changes can be
taken back.

Outline and attachment `Changed` events carry a <xref:EmbedPDF.DocumentEventOrigin>: when the
change was made, which transaction it belongs to, and which change it undoes. In these events its
`Kind` is always `Local`, because [sync](sync.md) carries only annotations, and its `Subject`, meant
for who made the change, is always `null`. Form events have the same as JSON, in `OriginJson`.
Annotation and metadata events have no origin. A call that writes doesn't return its transaction, so
use the id to group events, not to find the ones your own call raised.

The streams don't all buffer the same way, and it matters for a reader that falls behind:

- Document events and plugin events keep every event until you read it. A subscription you stop
  reading holds every later event in memory, so cancel it rather than abandon it.
- <xref:EmbedPDF.PdfViewer.ObserveStateRevisions*> coalesces: a slow reader sees the newest
  revision. Read a snapshot after you subscribe; each later revision says it's stale.
- <xref:EmbedPDF.PdfViewer.ObserveReportedErrors*> keeps the newest 16 errors the kernel reports
  rather than throws, such as an `OnDown` of yours that threw.

Enumerate each subscription once.

A state revision suits a view that shows several things at once, because one stream covers them all.
Here `history` is the document's <xref:EmbedPDF.HistoryCapability>:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Concepts.cs#state-revisions)]

A revision comes for every change, not only for the value you follow, which is why this compares.

Read the reported errors in one place for the whole app:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Concepts.cs#reported-errors)]

## Settings

You configure each plugin in <xref:EmbedPDF.PdfViewerOptions>, and most let you change that
configuration later: `GetSettingsAsync` reads it, `UpdateSettingsAsync` takes a patch, and
`ResetSettingsAsync` goes back to what the options said. Here `stage` is a
<xref:EmbedPDF.StageCapability>:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Concepts.cs#settings)]

| Plugin | What its settings hold |
|---|---|
| `Stage` | [Layout, zoom limits and spacing](viewing.md) |
| `Render` | [Tiles, the size of a whole-page picture](rendering.md), and the snapshot's scale |
| `Search` | How a hit is brought into view, and the highlight colors |
| `Selection` | The selection's color and handles, and how far a drag goes before it selects |
| `Interaction` | The [tool](commands-and-panels.md#switch-tools) a newly opened document starts with |
| `Annotation` | What each [tool](drawing-tools.md) starts with, and what happens after it draws. Read and patched as JSON |
| `Measurement` | The default scale and the [presets](drawing-tools.md#measure) |
| `Stamp` | The width of a preview, and whether dates and names are filled in |
| `Redaction` | A mark's fill and its label's text |
| `Form` | [Validation, what may be filled in, colors](forms-and-signatures.md#settings), and your own field tools |
| `Signature` | [How signing works](signature-workflows.md): the mode, certifying, timestamps and validation data |
| `History` | How many steps to keep |
| `Actions` | The [policy](actions.md#change-the-policy), the triggers, the open sequence and JavaScript |
| `Commands` | [Which commands are off](commands-and-panels.md#turn-commands-off), and the app state |
| `I18n` | The language, its fallback and the packs |

The others have none. `Stage` settings belong to one document; every other plugin's are shared by all
the documents in the viewer. `Interaction`, `Selection`, `History` and `Commands` take no settings in
the options, so set those once you have the capability.

Only `Stage` and `History` raise an event, `SettingsChanged`, when their settings change, and `I18n` raises
`LocaleChanged` for the language. For the rest, a tool's defaults included, read them again after your own
change, or on [a state revision](#events).

<xref:EmbedPDF.PdfViewer.UpdateSettingsAsync*> on the viewer itself holds hints for your own views,
such as an accent color. Which plugins are installed, the scope, the identity and most of the
callbacks you pass in the options are fixed when the viewer starts. To change one of those, create a
new viewer. It starts empty: save the documents with changes, dispose the old viewer, and open them
again in the new one. The signer, the trust, the signature transport, the commands platform, the
viewer platform and the annotation file picker have a `Set...` method, which works at any time. The
viewer doesn't store settings, so save the ones a person chose and pass them in next time.

You can run several viewers in one process. Each has an engine and a thread of its own and shares no
documents, settings or undo history with the others.

## Errors

Every viewer and capability call throws <xref:EmbedPDF.PdfException>. Match its
<xref:EmbedPDF.PdfException.Code> with an exception filter:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Concepts.cs#errors)]

<xref:EmbedPDF.PdfErrorCode> is a struct rather than an enum, so a code the engine adds later
needs no new constant and breaks no `switch` of yours. `Detail` is the engine's message, for your
logs. `Name` says what raised the error and is for logging too, not for matching.

| Code | What it means | What to do |
|---|---|---|
| `invalid-input` | An argument is wrong, the input is past a size limit, or a URL answered with something other than a PDF. Also a damaged part of a file that did open, from the call that meets it | Fix the call, or check what the server sends. `Detail` says what was wrong |
| `not-ready` | The document is loading, locked by a password, or failed to open | Wait for `DocumentEvent.Opened`, or unlock it. From a save, check that the document is still open |
| `permission-denied` | The scope, the file's flags, a signature or a wrong password refused it | Ask with a `Can...Async` method first, and hide the control |
| `not-found` | No such document, page, annotation or field | Read the list again: it was deleted or closed |
| `conflict` | The document changed under the call, or a signing is under way | Read again and retry. That doesn't help when an edit needs an object number past 8,000,000, and neither does a rewrite, which keeps the numbers |
| `unsupported` | The plugin isn't installed, the engine can't do this, or nobody does it for the viewer, such as saving a file without [a platform](opening-and-saving.md#save-through-your-own-dialog) | Install the plugin, or set the platform |
| `instance-closed` | The document or the viewer closed | Stop using the capability |
| `operation-cancelled` | The engine stopped at your cancellation | Nothing. You normally see `OperationCanceledException` |
| `operation-failed` | Anything else, including opening bytes of your own that aren't a PDF | Log `Detail`, and tell the person if it was their file |
| `invalid-state` | A value didn't survive the trip to or from the engine | Report it as a bug |

[Sync annotations between copies](sync.md) has the codes only a synced document raises.

Taking a capability for a document that's still locked throws `not-ready`, even though the plugin is
installed. A document that's already closed gives `not-found` from the accessor and
`instance-closed` from a capability you still hold. `SaveAsync` on a closed document throws
`not-ready`.

These are what a mistake in the setup looks like:

| What you see | Why | Do |
|---|---|---|
| `GetSearchAsync` or another accessor throws `unsupported` | The plugin isn't in the options, or one [it needs](plugins.md) is missing | Add it before you create the viewer |
| <xref:EmbedPDF.NativeRuntimeNotFoundException> | There's no native engine for this machine beside your app | Publish for one of [the runtimes](installing.md#runtimes) |
| Opens behave as if plugins weren't set up | `StartAsync` wasn't called, or not awaited | Use `PdfViewer.CreateAsync`, which returns a started viewer |
| A model stays empty | Its `RunAsync` isn't running | [Start it](binding-models.md#follow-the-document) with the view |
| No pages show | The stage has no size yet | [Report the viewport](viewing.md#report-the-viewport) |

A few failures aren't a <xref:EmbedPDF.PdfException>:

- A null argument throws `ArgumentNullException`. A present but invalid one, such as a negative
  index for `GoToPageIndexAsync`, is a <xref:EmbedPDF.PdfException> with `invalid-input`.
- An open that reads your file or stream lets that read's own exception through, unwrapped.
- A cancelled call throws `OperationCanceledException`, with the exceptions in the next section.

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

A call that stops early throws `OperationCanceledException`. When the engine saw the cancel, its
<xref:EmbedPDF.PdfException> with `operation-cancelled` is the inner exception. A few calls return
instead when they stop early, such as `SearchAsync`, with the status `Cancelled` and the hits so
far, search's `RefreshAsync`, and `MarkMatchesAsync`, with no marks when it was still searching.

A cancel can also come after the engine has done the work. An edit that threw
`OperationCanceledException` may be in the document all the same, so read the document again before you
repeat the call.

> [!NOTE]
> Work on the engine's thread sees a cancel only when it next yields. Marking every search match
> for redaction, for example, stops between search slices or between two marks, and keeps the
> marks it already made.

## Threading

Every member of <xref:EmbedPDF.PdfViewer> and of every capability is safe to call from any
thread. The viewer runs one engine, the kernel, on a thread of its own, and runs your calls there
one at a time. Calls you start one after another from one thread run in that order, also when you don't
await each one, and calls from several threads in the order they arrive.

Your callbacks run on one of two threads, and each interface's remarks say which:

- On the kernel thread, synchronously: <xref:EmbedPDF.IInteractionHandler>,
  <xref:EmbedPDF.IPlatformFeedback>, <xref:EmbedPDF.IStageInitialViewProvider>,
  <xref:EmbedPDF.IStampLibraryStore>, <xref:EmbedPDF.IFormFocusTarget>, script engines, the action
  UI and submit handlers, a command's state hooks, a tool's permission check,
  `IStandardCommandsPlatform.SaveFile`, `ISyncStorageSession.Release`, and the signing members that
  answer at once, such as <xref:EmbedPDF.ISignatureTrust> and
  <xref:EmbedPDF.ISignatureClaimsProvider>. Return quickly, and never wait for the
  viewer there: the viewer's next call needs the thread you're holding.
- On the thread pool: <xref:EmbedPDF.IDocumentFetcher>, <xref:EmbedPDF.ILocaleLoader>,
  <xref:EmbedPDF.IActionExecutor>, <xref:EmbedPDF.IAnnotationFilePicker>,
  <xref:EmbedPDF.ISyncStorage> and its sessions except for `Release`,
  <xref:EmbedPDF.ISyncConnector>, a command's run, the copy members of
  <xref:EmbedPDF.IStandardCommandsPlatform>, every member of an <xref:EmbedPDF.IViewerPlatform>, and
  the signing members that do slow work:
  `ISignatureSigner.SignAsync`, `ISignatureTransport.PostAsync` and
  `ISignatureTrustProvider.TrustAnchorsAsync`. These may take their time.

A callback that throws never crashes the engine. A member that can return an error answers the
kernel with your exception's message, as `IStandardCommandsPlatform.SaveFile` does for the command
that saves, a `bool` member answers `false` (`true` for the two on
<xref:EmbedPDF.IFormFocusTarget>), and the rest are logged through the viewer's `ILogger` and
dropped. Set the logger with <xref:EmbedPDF.PdfViewerOptions.Logger> to see them. A command's state
hooks, `ISignatureTrust.GetAnchors` and a stamp store's `Put` and `Delete` aren't logged either, so
catch inside them.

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

<xref:EmbedPDF.FileStampLibraryStore> writes one file per stamp library into the directory you give
it, and the files stay across runs. They're in a format of its own: for a PDF, call
`ExportLibraryAsync`. While the stamp capability's `PersistAsync` registration is
running, `DeleteLibraryAsync` removes the library's file too. Anything else in that directory,
the directory included, is the app's to remove.
