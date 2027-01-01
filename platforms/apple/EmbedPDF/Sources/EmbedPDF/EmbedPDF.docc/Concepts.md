# Concepts

The rules every plugin shares: how geometry is measured, how things are named, what a document
allows, how changes reach you, and how calls fail and stop.

Here `data` holds the bytes of a PDF you've read, from a file or the network:

@Snippet(path: "EmbedPDF/Snippets/Concepts/EventsErrorsAndCancelling")

## Coordinates

Positions on a page use page space: PDF points (1/72 inch),
origin at the top left of the unrotated page, y pointing down. Annotation rects, text boxes,
search hits and link destinations all use it, and all of them ignore the page's rotation.

The page is the part a reader sees: its crop box, cut to its media box. The origin is that box's top
left corner, also in a file whose crop box starts somewhere else. So a point you stored stays right
when the page is rotated, scrolled or zoomed. It changes only when the page's box or its content does.

``PageInfo``'s `width` and `height` are the unrotated size, and its `rotation` is degrees
clockwise. Its `geometry` is a ``PageGeometry``, which converts points and rects between page
space and the page as shown, turned clockwise. Angles are degrees clockwise as you look at the page, for pages,
annotations and the view alike. Both spaces put the origin at the top left with y
pointing down. For a page of unrotated width `w` and height `h` turned 90 degrees, `(x, y)` shows
at `(h - y, x)`.

A ``Point`` is `x` and `y`. A ``Rect``'s `x` and `y` are its top left corner, with `width` and `height` beside them. A
``Quad`` has four named corners, `upperLeft`, `upperRight`, `lowerLeft` and `lowerRight`, in the same order whichever program
wrote it. The points of a polygon, a polyline or an ink stroke come in the order the file has them.

| Coordinates | Use them for |
|---|---|
| Page points | Positions you store or pass to calls that work on page content |
| View points | Drawing, gestures and viewport calls such as ``StageCapability/page(at:)``. Convert to them at the moment you draw |
| The file's own numbers | Other PDF tools, and nothing here |

For your own canvas, build one transform from page space to canvas coordinates. Use it to
draw, then invert it to map a tap back to a page point.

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

Another PDF tool may give you the file's own numbers, which start at the bottom left with y pointing
up. For a crop box with left edge `left` and top edge `top`, a point `(px, py)` of theirs is
`(px - left, top - py)` here. ``PageInfo`` has the page's size and not where its box starts, and
nothing here converts, so get the box from the tool that gave you the numbers. The way back is
`px = left + x`, `py = top - y`.

A box `[x1 y1 x2 y2]` of theirs, with `x1` at its left and `y2` at its top, starts here at `x = x1 - left`,
`y = top - y2`, and is `x2 - x1` wide and `y2 - y1` high. Take a page with the media box `[0 0 612 792]` and the crop
box `[36 36 576 756]`: `left` is 36 and `top` is 756. A highlight the file puts at `[108 600 300 620]` reads here
as `Rect(x: 72, y: 136, width: 192, height: 20)`. Back again, `x1 = left + x`, `y2 = top - y`, `x2 = x1 + width` and
`y1 = y2 - height`. Convert a ``Quad`` corner by corner, each as a point.

Convert a destination by hand too, with the crop box of the page it goes to, not of the page the link is on. Lengths
such as a line width, a font size or a dash are the same in both, so only positions change.

### Colors

A color is a string, `#rrggbb`. You can send either case, and it reads back in lowercase. Its opacity is a number of its own beside it. A gray or
CMYK color in the file reads converted to RGB. Writing the color you read leaves the file's own value alone,
and a different one is written as RGB.

## Identity

The engine names things by what survives an edit, and positions are a separate value.

Within each viewer, keep tab state under ``DocumentInfo``'s `id`. A loading tab can have a temporary ID,
even during ``PDFViewer/retry(_:)``. On `.idChanged(documentId:previousDocumentId:)`, move your state
from the previous ID to the new one. A ``DocumentInfo`` is a snapshot. Read it again with
``PDFViewer/document(id:)`` after a ``DocumentEvent``.

A ``PageRef`` is the page's object number in the PDF. It stays the same when pages move,
through saves and reopening. Drop refs for deleted pages. Their numbers stay reserved while
the document is open, but reopening a rewritten file can make some available again.
``PageInfo`` carries both the `page` ref and the current zero-based `index`. Keep the ref and read the
index when you show a page number.

New annotations get an ``AnnotationRef`` of kind `.objectNumber`. It holds through edits,
saves and reopening. Another program can store an annotation directly in a page. Its `.index`
ref names its original position on that page. It renders too, and adding, moving or deleting
other annotations doesn't change its ref in the open document. A saved copy can give it an
object number. Read ``AnnotationCapability/list(_:)`` again after reopening.
Drop deleted refs. The document doesn't reuse their numbers while open, but reopening a
rewritten file can make some numbers available again.

Copies of a file edited apart from each other can use one object number for different annotations. To
match annotations across copies, use the name, `nm` in ``AnnotationInfo/fieldsJSON``. Every annotation
created here gets a unique one, and an `annotationNamePrefix` at open puts text of yours in front. An
annotation from another program may have none, and several can share one, so a match by `nm` can find more than one.

A form field is a ``FormFieldRef``: `.objectNumber`, or `.fqn` with its full name. Use the name in code
written for a known form. Use the `fieldRef` you were given everywhere else, since a rename changes the
name and not the object.

Refs are `Hashable`, so `==`, sets and dictionary keys work. They aren't `Codable`. Store the numbers, or the name, and make the
ref again:

```swift
let page = PageRef(pageObjectNumber: storedPage)
let annotation = AnnotationRef.objectNumber(page: page, annotObjectNumber: storedAnnotation)
```

You also can't reserve an
object number: an annotation or a page has its ref once the call that creates it returns.

## Permissions

Set the viewer's scope with ``ViewerConfigBuilder/scope(_:)``. The default, `nil`, follows
the PDF's permission flags and adds rights no flag governs, such as downloading.
`["*"]` overrides the flags and narrower scope rules. Signature restrictions still apply.

Ask before you offer an action. ``PDFViewer/allows(_:in:)`` answers for a ``DocumentPermission``, and
most capabilities have a `can` call of their own, such as ``SearchCapability/canSearch(snippets:)``,
which knows more. Handle ``PDFError/Code/permissionDenied`` and check the operation's
result even after a successful permission check.

<doc:Permissions> lists every permission, its check, and the rules for one person's annotations or one
group's fields.

## Before a document is ready

A document that is loading, locked or failed has a tab and no content. ``PDFViewer/pages(of:)`` gives an
empty list for it and `allows` answers `false`. Per-document accessors such as
``PDFViewer/annotations(for:)`` throw ``PDFError/Code/notReady`` for an installed plugin and
``PDFError/Code/unsupported`` for a missing one. Look at the ``DocumentInfo``'s
`status`, or wait for `.opened` on ``PDFViewer/documentEvents``. Before the first open only the config, and the plugins that belong to the viewer,
such as commands, can set anything.

The first tab becomes active even with `activate: false`. Later opens normally take focus
unless you pass that option. A failed or locked tab can stay active until you close it or
activate another. Retrying a background tab leaves it in the background. Use
``PDFViewer/setActive(_:)`` to show it.

Commands and `allows` use the active document when you omit one. With several documents,
name the one you mean. On an open document, `page(_:in:)` and `page(at:in:)` return `nil`
for a missing page.

## Events

The viewer pushes changes to you as `AsyncStream`s, in three kinds:

- ``PDFViewer/documentEvents`` delivers tab lifecycle events: opened, open failed, locked, closed,
  `.idChanged`, active changed and pages changed. Each read starts a new subscription.
  `.opened` carries the ``DocumentInfo``, `.openFailed` the ID and error, `.closed` and
  `.pagesChanged` the ID, and `.activeChanged` an ID or `nil`. Move tab state on
  `.idChanged` before handling `.opened`.
- A document capability's `events` stream delivers that plugin's events for one document, such as
  ``SearchCapability/events``. It finishes when the document closes.
- ``PDFViewer/observeStateRevisions()`` delivers the newest revision number when the viewer's
  state changes.

No stream has every change to a document. For "anything changed", follow the events of each plugin you installed and
`documentEvents`, or use the state revisions, which also come for a scroll.

`.pagesChanged` is the one event for a turn, a move, a deletion, an insert and the undo of any. It doesn't say which, so compare
the new ``PDFViewer/pages(of:)`` with your old list when it matters.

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

Subscribing first lets you know to read again if the state changes during the first read.
Every observer takes its own subscription. Revisions continue after the document closes. Cancel the task that
reads them on close, and end the loop if a capability throws ``PDFError/Code/instanceClosed``.

``PDFViewer/observeReportedErrors()`` follows the same rules for errors the engine reports rather
than throws, such as a callback of yours that threw. Each subscription keeps the newest 16, and
sees only errors reported after it returns.

### What each capability reports

Search, selection and stage events describe what the reader shows. Document edits can appear
in a list before the engine accepts them. Check ``AnnotationCapability/isPending(_:)``.
If the engine refuses an annotation edit, the view rolls it back and sends `.writeFailed`.

A confirmed event can reach your loop before or after the editing call returns. Some form
changes send no event. See <doc:FormsAndSignatures>.

Undo and redo can send different events from the original edit. Undoing an annotation deletion
sends `.resynced` instead of `.created`. Undoing a page scale sends `.pagesChanged` instead of
`.scaleChanged`. Lists can still be stale when history sends `.undone`. See <doc:UndoAndRedo>
for the lists to refresh.

| Capability | Document changes | Everything else |
|---|---|---|
| annotations | `.created`, `.updated`, `.deleted`, `.reordered`, `.resynced`, `.writeFailed` | `.selectionChanged`, `.editingChanged`, `.draftChanged`, `.hoverChanged`, `.threadChanged` |
| form | `.valueChanged`, `.fieldCreated`, `.fieldUpdated`, `.fieldDeleted`, `.resynced` | `.focusChanged`, `.validationRejected`, `.groupsChanged`, `.designGroupChanged` |
| signatures | `.signed`, `.filled`, `.cleared`, `.protectionChanged` | `.validated`, `.targetChanged`, `.signRequested`, `.inspectionRequested`, `.invalidationPredicted` |
| redaction | `.applied`, `.pendingChanged` | |
| metadata | `.updated`, `.customUpdated`, `.resynced`, `.customResynced` | |
| outline, attachments | `.changed`, `.resynced` | |
| measurement | `.scaleChanged` | `.calibrationRequested`, `.calibrationCompleted`, `.calibrationDismissed` |
| history | `.undone`, `.undoFailed` | `.settingsChanged` |
| search | | `.started`, `.progressChanged`, `.completed`, `.cancelled`, `.failed`, `.activeHitChanged`, `.cleared` |
| selection | | `.changed`, `.committed`, `.cleared` |
| stage | | `.pageChanged`, `.zoomChanged`, `.cameraChanged`, `.motionEnded`, `.viewportChanged`, `.settingsChanged` |
| render | | `.invalidated`, `.completed`, `.failed` |
| interaction | | `.toolChanged`, `.cursorChanged`, `.gestureStarted`, `.gestureEnded`, `.gestureCancelled` |
| link | | `.activated`, `.loaded` |
| actions | | `.executed`, `.openSequenceCompleted`, `.diagnosticReported`, `.scriptDiagnosticReported`, `.scriptFailed` |
| shell | | `.surfaceOpened`, `.surfaceClosed`, `.menuOpened`, `.menuClosed` |

On initial load, annotations send one `.resynced` instead of a `.created` per existing
annotation. You can miss it if loading finishes before you subscribe. Wait for
``AnnotationCapability/whenSynced()`` and check `status()` for `.ready` before listing.
Read again on `.resynced` after a bulk change, a form repair or an undo or redo that brings
back an annotation or page. Stamps, commands,
translations and panes have streams for the whole viewer, which finish with it and not with a document.

### Who made a change

Outline and attachment changes carry an `origin`, a ``DocumentEventOrigin``. Its `kind` is always
`.local` here: sync carries only annotations, so no outline or attachment change arrives as `.remote`. When one write
makes several events, they share a `transaction` with an `index` and a `count`, so you can wait for the last.
On undo, `undoOf` names the original change. On redo it names the undo. Use the `redo`
flag on history events to tell which way you're going. `at` is ISO 8601 text, `sessionId` names
the open document and `subject` is `nil` for a local change. Form events carry the same
information as text in `originJson`.

Annotation, metadata, redaction and signature events (including `.signed`) omit the origin,
as does the render plugin's `.invalidated`. For local annotation edits in client sync,
subscribe to ``ClientDocumentSync/observeChanges()`` before editing. While sync is running,
the engine publishes the local change before the confirmed edit returns. Your loop may
process it later. Incoming sync changes stay out of that stream. See <doc:SyncingAnnotations>.

``AnnotationInfo/author`` is the displayed author. In ``AnnotationInfo/fieldsJSON``,
`userId` identifies the recorded owner and `modifiedBy` the last recorded editor.
Either can be absent. Verify identity separately.

## Errors

Viewer and capability calls report thrown errors as ``PDFError``. Match its ``PDFError/Code`` in a `catch`,
the way you'd match a `URLError` code: `catch PDFError.Code.operationCancelled`, as the snippet
above does.

``PDFError/Code`` is a struct, so a code the engine adds later needs no new constant and breaks
no `switch`. A string literal is a code, so `error.code == "not-found"` works too.

`detail` can come from the engine, your app or the operating system. It can include private
information. Match `code` and write your own message for the user. Keep `detail` and the full
error out of logs. Use `name` only for diagnostics after checking what it contains.

| Code | What happened | What to do |
|---|---|---|
| ``PDFError/Code/permissionDenied`` | The scope, the PDF, a signature or a wrong password refused it | Check first with a `can` call. For a password, ask again |
| ``PDFError/Code/unsupported`` | The plugin isn't in the config, the engine can't do this, or nobody saves or picks a file | Add the plugin, or set a ``ViewerFileSaver`` or a ``ViewerFilePicker`` |
| ``PDFError/Code/notFound`` | No such document, page, annotation or field | Read the list again: yours is old |
| ``PDFError/Code/notReady`` | The document is loading, locked or failed, or you called `save` after closing it | Wait for `.opened`, unlock it or discard the closed handle |
| ``PDFError/Code/invalidInput`` | An argument is wrong, a scope name is unknown, input is past a size limit, a URL didn't return a PDF, part of the file is too damaged to use, or an import ID is in use | Check the input. For an import ID, see <doc:UndoAndRedo> before retrying |
| ``PDFError/Code/conflict`` | The document changed under the call, or its state doesn't allow it now | Check the current state before retrying. If it still fails, see below |
| ``PDFError/Code/instanceClosed`` | The document or the viewer is closed | Drop the capability |
| ``PDFError/Code/operationCancelled`` | Cancellation was requested | Check for changes before retrying an edit |
| ``PDFError/Code/operationFailed`` | Anything else, and opening bytes that aren't a PDF | Show a message and record the error code |
| ``PDFError/Code/invalidState`` | A value didn't survive the trip across the boundary | Report it: it's a bug in the bindings |

Explain a refusal without guessing why it happened. If a target is missing, refresh the
list before you ask the user to choose again.

@Snippet(path: "EmbedPDF/Snippets/Concepts/ExplainARefusedEdit")

The last object number the engine issues to a session is 8,000,000. Once you run out,
retrying a create can keep giving ``PDFError/Code/conflict``. A `.rewrite` save can free numbers
above the highest one still in use when you reopen. It preserves the numbers still in use.
If that's too little room, keep the original and extract all pages to start a new file.
It has fresh object numbers and leaves out bookmarks and document attachments. See <doc:Pages>.

For errors the viewer reports outside a call, use ``PDFViewer/observeReportedErrors()``. Timing goes to the
signposts below, and the render plugin writes its warnings to standard error.

A synced document has codes of its own:

| Code | What to do |
|---|---|
| ``PDFError/Code/syncDisabled`` | Open the document with `sync:` |
| ``PDFError/Code/wrongSyncOrder`` | Use the other order's type |
| ``PDFError/Code/otherVersion`` | The change is for another file. Get the file it was made on |
| ``PDFError/Code/needsNewBase`` | Save, share the new file, and open it again |
| ``PDFError/Code/mixedBaseChange`` | One write would change records of two files. Open the saved file, then edit |
| ``PDFError/Code/syncTooComplex`` | The change is past the engine's limits, and nothing of it was applied. Go on with the next one, and apply this one again later |
| ``PDFError/Code/pendingSubmissions``, ``PDFError/Code/pendingFull`` | Let the server answer what waits, then try again |
| ``PDFError/Code/recoveryRequired`` | Use ``ServerDocumentSync/recovery()``, or close and open again |
| ``PDFError/Code/noStorageRetry``, ``PDFError/Code/noRecoveryCopy`` | There's nothing to retry or copy. Read ``SyncRecovery/status()`` first |
| ``PDFError/Code/recoveryCopyTimeout`` | Ask for the copy again |
| ``PDFError/Code/storageReleaseFailed`` | Arrives on ``PDFViewer/observeReportedErrors()``. Check your storage's `release()` |

<doc:SyncingAnnotations> has the storage codes that stop an open.

A thrown error has no field for the permission that was missing. Its `detail` mentions it, in words that
can change. An error inside an event has it in `permission`.

## Cancelling

Cancelling the Swift task requests cancellation for a URL open, a save and long operations
in search, render, outline, attachments, page editing, metadata, selection, annotations,
forms, redaction, measurement, stamps and signatures. A call that observes cancellation can
throw ``PDFError/Code/operationCancelled``. Some calls stop waiting while work continues.

``FormCapability/setFieldImage(_:image:)`` checks cancellation after reading the image.
If it sees cancellation there, it queues no edit. Once an edit has been submitted, cancellation
can arrive too late. Check the document before repeating it.

Calls without cancellation support run to completion once started.

To set your own deadline, request cancellation when time runs out. The call can still finish.

@Snippet(path: "EmbedPDF/Snippets/Concepts/GiveUpAfterADeadline")

> Note: Engine work sees a cancel only at its next check. Marking every search match for
> redaction, for example, stops between search slices or between two marks, and keeps the marks
> it already made.

## Settings

Most plugins let you read `settings()`, change selected fields with `updateSettings(_:)` and
restore the starting settings with `resetSettings()`. The form plugin has all three.
The viewer builder lets you enable interaction, selection, history and commands without
taking their settings. Configure commands after startup and the other three through an
open document. `SearchConfig` takes `reveal` only. Set highlight colors with
``SearchCapability/updateSettings(_:)`` after opening a document.

This example shows facing pages and changes the whole-page width budget and tile size in
device pixels. Omit `fullPage` or `tiles` from a render patch to keep that setting.

@Snippet(path: "EmbedPDF/Snippets/Concepts/ChangeSettingsLater")

Stage settings belong to one document. Each new document starts with the stage configuration.
Other plugins share settings across the viewer, including search colors, selection, interaction,
history, rendering and forms. Changing them through one document affects the others too.

The viewer's ``PDFViewer/settings()`` gives your interface three colors. For a calm reading
screen, keep the layout, leave `.tools` out of the reader's features and restore the last
position as `EmbedPDFUI`'s reader guide shows.

With translations enabled, use ``PDFViewer/i18n()`` after startup, even on an empty screen,
while loading or at a password prompt. If all you changed was the language with
`setLocale(_:)`, `resetSettings()` leaves that choice in place. Call `setLocale(_:)` with the
original code to switch back. See <doc:Translations>.

Only the stage and the history report a change, as `.settingsChanged`. For any other plugin, read `settings()` again on
``PDFViewer/observeStateRevisions()``. A new language does send `.localeChanged`. Turning a command off sends nothing.

Choose the plugins, scope, identity and document fetcher when you create the viewer.
To change them, create another viewer. Confirm pending edits and save your work before you
reopen the documents there. Undo history and reading position don't transfer.

Changes to tool definitions in annotation or form settings and changes to JavaScript in
``ActionsCapability/updateSettings(_:)`` affect documents you open afterwards. See <doc:Annotations>
for how to register a tool in an open document and undo that registration.

## Your own additions

You can't register a plugin of your own. You can add to the ones that are there: commands
(``CommandsCapability/register(_:replace:)-(CommandDefinition,_)``), drawing tools
(``AnnotationToolsCapability/register(toolJSON:)``), pointer tools
(``InteractionCapability/registerTool(_:replace:permission:)``), what an action in the PDF does
(``ActionsCapability/registerExecutor(for:_:)``), the script engine, and translations
(``I18nCapability/register(_:)``). Anything else is your app's code, calling capabilities.

## Accessibility

VoiceOver can use the controls and the form. Form fields have their label and value, thumbnails read as
"Page 3" and say which is current, and outline rows say their level and whether they're open. The
packaged controls follow Dynamic Type.

It can't read the pages. A page is a picture, search highlights and drawn annotations are hidden from
VoiceOver, and no view puts the text of a page in reach. If your readers need it, show the text beside
the page yourself, from <doc:Text>.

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
For private downloads, authenticate a separate session with isolated cookies for each account.

The default session times out after 60 seconds without new data. Each arrival restarts
the timer. To change that idle limit, set `timeoutIntervalForRequest` on a session
configuration and pass the session to ``URLSessionDocumentFetcher``.
For download progress, supply a ``DocumentFetcher`` that reports it to your UI. The viewer
reports only the outcome. See <doc:Security>.

## Files your app saves

``ViewerFileSaver`` currently receives `.document` and `.snapshot`. Its ``SaveFileContext``
can have no `documentId`. Handle that case and the other ``SaveFileKind`` values, including
`.attachment`, `.pages`, `.signedRevision`, `.stampLibrary`, `.signature` and `.other(name:)`.
See <doc:OpeningAndSaving>.

## Profiling

The package emits `os_signpost` intervals under Points of Interest, subsystem `com.embedpdf`:
`open`, `pages`, `save`, `saveDocument` (which includes your own app's time to store the file), `search`, `hits`, and `renderPage`, split into `renderPage.rust` (the
call into the engine) and `renderPage.cgImage` (wrapping the pixels). They show in any
Instruments template with the Points of Interest track, Time Profiler included.

> Tip: The simulator runs on the Mac's CPU and GPU. Trust its CPU profiles, allocations and
> signpost durations, not its frame times or hitch counts.
