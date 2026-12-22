# Concepts

The rules every plugin shares: how geometry is measured, how things are named, what a document
allows, how changes reach you, and how calls fail and stop.

Here `data` holds the bytes of a PDF you've read, from a file or the network:

@Snippet(path: "EmbedPDF/Snippets/Concepts/EventsErrorsAndCancelling")

## Coordinates

Every geometry the engine gives you or takes from you is in page space: PDF points (1/72 inch),
origin at the top left of the unrotated page, y pointing down. Annotation rects, text boxes,
search hits and link destinations all use it, and all of them ignore the page's rotation.

``PageInfo``'s `width` and `height` are the unrotated size, and its `rotation` is degrees
clockwise. Its `geometry` is a ``PageGeometry``, which converts points and rects between page
space and the page as shown, turned clockwise. Both spaces put the origin at the top left with y
pointing down. For a page of unrotated width `w` and height `h` turned 90 degrees, `(x, y)` shows
at `(h - y, x)`.

Renders follow the same split. A page render is unrotated unless you pass the page's
``PageGeometry/turn`` as the rotation in its `RenderPageOptions`. A thumbnail render has no
rotation option, so turn its image with ``PageGeometry/toDisplay(_:)-(CGImage)``.

> Note: Turning a thumbnail costs one extra bitmap copy, and it throws
> ``PDFError/Code/operationFailed`` when no drawing context can be made for the turned size.
> `EmbedPDFModels`' `ThumbnailModel` makes the same call and caches the result, so a thumbnail
> strip doesn't need it.

The conversions take CoreGraphics values too. ``PageGeometry/toPage(_:)-(CGPoint)`` and
``PageGeometry/toDisplay(_:)-(CGPoint)`` have `CGPoint` and `CGRect` overloads beside the
``Point`` and ``Rect`` ones, and ``PageGeometry/displayCGSize`` is the shown size as a `CGSize`.
``Point``, ``Size`` and ``Rect`` convert to and from `CGPoint`, `CGSize` and `CGRect` through an
unlabeled initializer.

> Important: ``PageInfo``'s `geometry` knows only the page's own rotation. A stage can also turn
> the whole view (``StageCapability/setViewRotation(_:)``), so for a page a stage reader shows,
> use `StageVisiblePage.geometry(for:)` from `EmbedPDFModels`, which includes it.

## Identity

The engine names things by what survives an edit, and positions are a separate value.

A document is its ``DocumentInfo``'s `id`. It holds while the tab is open, except that
``PDFViewer/retry(_:)`` can hand back a new one. A ``DocumentInfo`` is a snapshot: read it again
with ``PDFViewer/document(id:)`` after a ``DocumentEvent`` to see the current state.

A page is a ``PageRef``, the page's object number in the PDF. It stays the same when pages move,
and a deleted page's number never goes to another page, so it's safe to store. ``PageInfo``
carries both the `page` ref and the current zero-based `index`. Keep the ref; read the index when
you show a page number.

## Permissions

Two things limit what you can do with a document: the PDF's own permissions, set by its author
and enforced by its password, and the scope you give the viewer with
``ViewerConfigBuilder/scope(_:)``. The scope is a list of capabilities such as `doc.download` or
`doc.annotate.modify` that every document opens with. `nil` is the engine's local default: what the
PDF's permission flags allow (`pdf.permissions`), plus what no flag governs, such as downloading,
importing annotations and form data, and certifying. An unprotected PDF allows everything; a
protected one keeps its restrictions. `["*"]` is everything. The PDF's flags apply where the scope
grants through `pdf.permissions`.

Ask before you offer an action, with ``PDFViewer/allows(_:in:)`` and a
``DocumentPermission``. It answers `false` for a document that isn't open, is locked, or failed.
The engine checks the same permission again when you make the call, and a refused call throws
``PDFError/Code/permissionDenied``.

``DocumentPermission`` is a struct, not an enum. Its constants are the engine's document
permissions, a plugin's own permission is a string literal (`"protected-display.view"`), and a
newer engine can add one without breaking your `switch`.

## Events

The viewer pushes changes to you as `AsyncStream`s, in three kinds:

- ``PDFViewer/documentEvents`` delivers tab lifecycle events: opened, open failed, locked, closed,
  active changed and pages changed. Each read of the property is a new subscription.
- Each capability's `events` delivers that plugin's events for one document, such as
  ``SearchCapability/events``. It finishes when the document closes.
- ``PDFViewer/observeStateRevisions()`` delivers a revision number whenever the viewer's state
  changes.

Each subscription is installed before the call returns, so subscribe before the call whose
events you want. Cancelling the task that iterates one ends that subscription and no other, and
every stream finishes when the viewer is destroyed.

Document and plugin events buffer every event until you read it, so a subscription you stop
reading holds every later event in memory. Cancel it instead of abandoning it.

State revisions are different. They coalesce to the newest, they carry no data, and there's no
revision for the state as you found it. Treat one as "what you read is stale":

1. Call ``PDFViewer/observeStateRevisions()``.
2. Read the snapshot you need, such as an outline's rows.
3. For each revision, read it again.

Subscribing first means a change made during the first read still arrives. Every observer takes
its own subscription; nothing needs to forward revisions to anyone else.

``PDFViewer/observeReportedErrors()`` follows the same rules for errors the engine reports rather
than throws, such as a callback of yours that threw. Each subscription keeps the newest 16, and
sees only errors reported after it returns.

## Errors

Every viewer and capability call throws ``PDFError``. Match its ``PDFError/Code`` in a `catch`,
the way you'd match a `URLError` code: `catch PDFError.Code.operationCancelled`, as the snippet
above does.

``PDFError/Code`` is a struct, so a code the engine adds later needs no new constant and breaks
no `switch`. A string literal is a code, so `error.code == "not-found"` works too. `detail` is
the engine's message, for logs. `name` says what raised the error, and is for logging too, not
matching.

The codes are ``PDFError/Code/permissionDenied``, ``PDFError/Code/unsupported``,
``PDFError/Code/notFound``, ``PDFError/Code/notReady``, ``PDFError/Code/invalidInput``,
``PDFError/Code/conflict``, ``PDFError/Code/instanceClosed``,
``PDFError/Code/operationCancelled``, ``PDFError/Code/operationFailed``, and
``PDFError/Code/invalidState``. The last is the bindings' own: a value that didn't survive the
trip across the boundary. It's a bug to report, not something you did.

## Cancelling

Cancelling the Swift task that awaits a long call cancels the engine's work. Opening from a URL,
saving, and the long reads and writes of search, render, outline, attachments, page editing,
metadata, selection, annotations, forms, redaction, measurement, stamps and signatures all pass
your cancel on. The call then throws ``PDFError/Code/operationCancelled``.

The other calls run to completion once they've started, because the engine has no way to
abandon them.

> Note: Engine work sees a cancel only at its next check. Marking every search match for
> redaction, for example, stops between search slices or between two marks, and keeps the marks
> it already made.

## Lifetime

A capability keeps its viewer alive. ``PDFViewer/destroy()`` closes every document, disposes the
plugins and finishes every stream. Releasing the last reference without it stops the engine
thread and finishes the streams, but skips the orderly close, so no `.closed` document events
arrive.

## Memory and storage

There's no cache to clear by hand. Three things do outlive a single call, and they're yours to
manage.

`EmbedPDFModels`' `ThumbnailModel` keeps the 128 thumbnails used most recently, up to about
128 MiB, for as long as you hold the model. It doesn't empty itself on a memory warning: release
the model to free them.

``FileStampLibraryStore`` writes one PDF per stamp library into the folder you give it, and the
files stay across launches. While ``StampCapability/persist(to:except:)`` is running,
``StampCapability/deleteLibrary(_:)`` removes the library's file too. Anything else in that
folder, the folder included, is the app's to remove.

The default ``URLSessionDocumentFetcher`` uses `URLSession.shared`, so a downloaded PDF can land
in the shared `URLCache` when the server's cache headers allow it. For documents that shouldn't
reach disk, pass the fetcher a session made from `URLSessionConfiguration.ephemeral`.

## Profiling

The package emits `os_signpost` intervals under Points of Interest, subsystem `com.embedpdf`:
`open`, `pages`, `save`, `search`, `hits`, and `renderPage`, split into `renderPage.rust` (the
call into the engine) and `renderPage.cgImage` (wrapping the pixels). They show in any
Instruments template with the Points of Interest track, Time Profiler included.

> Tip: The simulator runs on the Mac's CPU and GPU. Trust its CPU profiles, allocations and
> signpost durations, not its frame times or hitch counts.
