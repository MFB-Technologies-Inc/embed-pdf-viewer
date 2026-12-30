# Opening and saving documents

Open a PDF from bytes or a URL, unlock a protected one, and get its bytes back after you've
edited it.

Here `url` is the file URL of a protected PDF, `password` is its password, and `output` is the
file URL to write the copy to:

@Snippet(path: "EmbedPDF/Snippets/OpeningAndSaving/OpenUnlockAndSave")

## Open a document

Each open makes a tab in the viewer and returns its ``DocumentInfo``. A tab is loading, locked,
ready or failed, and `status` says which. The viewer keeps failed and locked tabs, so
``PDFViewer/documents()`` lists them beside the ready ones. The viewer makes up the `id`, and no open takes one of
yours, so keep a table from your own key to the `id` if you need one. Take the `id` from the ``DocumentInfo`` the open returns:
while a tab loads, ``PDFViewer/documents()`` can list it under a temporary one. ``PDFViewer/documentEvents`` then has
`.idChanged(documentId:previousDocumentId:)` before `.opened`, for what you kept under the old one. Its `pageCount` is 0 until it's ready.

There are three ways in:

- `open(_:name:password:activate:sync:syncStorage:annotationNamePrefix:)` with `Data` opens bytes you already hold. Bytes that aren't a
  PDF throw ``PDFError/Code/operationFailed`` ("failed to open base document") and leave a
  failed tab.
- `open(_:name:password:activate:sync:syncStorage:annotationNamePrefix:)` with a `URL` downloads through the viewer's
  ``DocumentFetcher``. An HTTP failure or a response that isn't a PDF leaves a failed tab that you
  can ``PDFViewer/retry(_:)``. Cancelling the task closes the tab and cancels the download.
- `open(base:layer:name:password:activate:sync:syncStorage:annotationNamePrefix:)` restores an editing layer from
  ``PDFViewer/saveLayer(_:)`` over the original PDF it was made from.

> Note: A file URL is read with your app's own access. In a sandboxed macOS app that takes User
> Selected File for a file the user picked, plus the folder's entitlement for a protected folder
> such as Downloads. A remote URL takes Outgoing Connections (Client). Without them the open
> leaves a failed tab. <doc:GettingStarted> lists them.

> Important: A URL from `fileImporter` or a document picker is security-scoped. On iOS, reading it
> fails until you call `startAccessingSecurityScopedResource()`. Call it before the open and
> `stopAccessingSecurityScopedResource()` after the open returns; the whole file has been read by then.

@Snippet(path: "EmbedPDF/Snippets/OpeningAndSaving/OpenAPickedFile")

A PDF dropped on the reader takes the same access:

@Snippet(path: "EmbedPDF/Snippets/OpeningAndSaving/OpenADroppedFile")

`activate` makes the new tab the active one, which the calls that take an optional document act
on when you pass `nil`. <doc:SeveralDocuments> has tabs, panes and opening a list of files.

> Note: Every open reads the whole file into memory before the first page shows, from a file URL and a
> remote one alike. There's no opening by byte range, so a large PDF takes as long as its download, and
> its memory stays in use until you close the document.

> Important: Use the document ``PDFViewer/retry(_:)`` returns. The engine may give the retried tab
> a new id, so the ``DocumentInfo`` you passed in can name a tab that's gone. Task cancellation
> doesn't cancel a retry; close its loading tab instead.

## Share edits with other people

Sync is chosen when a document opens. Pass `sync: .client` to exchange annotation edits with other
copies of the same file, or `sync: .server` to let a server accept or refuse each one, with a
`syncStorage` to keep unanswered edits across restarts. Without either, nothing is exchanged.
<doc:SyncingAnnotations> covers both, and <doc:ImportingAnnotations> covers moving annotations between
files.

## Who opens it, and what they may do

The viewer decides both, for every document it opens:

```swift
let viewer = try PDFViewer(
  ViewerConfigBuilder()
    .identity(SyncIdentity(userId: "user-17", displayName: "Alex", groupId: "legal", groups: ["legal"]))
    .scope(["doc.open", "doc.render", "doc.annotate.read", "annotations:create:self", "annotations:update:self"]))
```

``ViewerConfigBuilder/identity(_:)`` says who the user is. New annotations carry the name and the
`groupId`, a rule ending in `:self` is checked against the `userId`, and a ``SyncStorage`` keeps its
data under the `userId`. A `:group=<id>` rule looks at the annotation's group, not at the user's
`groups`. The package takes your word for all of it, so sign the user in yourself. No call gives the identity back, so keep your own copy.

``ViewerConfigBuilder/scope(_:)`` says what they may do, and `nil` follows the PDF's own restrictions.
Neither can change after the viewer is made, and no open takes its own. A document that needs another
scope needs another viewer. <doc:Permissions> lists what a scope can hold.

## Passwords

A wrong password, or none, doesn't fail the open. The document opens locked, and
``PDFViewer/documentEvents`` delivers `.locked(documentId:passwordProvided:)`, where
`passwordProvided` tells you whether a password was given. Call
``PDFViewer/unlock(_:password:)`` with the next one. A wrong password throws
``PDFError/Code/permissionDenied`` ("incorrect document password") and the tab stays locked.

Read the document again after unlocking, with ``PDFViewer/document(id:)``: the ``DocumentInfo``
you hold is a snapshot, and its `status` still says locked. This asks until the document opens or the user gives up:

@Snippet(path: "EmbedPDF/Snippets/OpeningAndSaving/AskForThePassword")

Until then a locked document refuses nearly everything. Its page list is empty, ``PDFViewer/allows(_:in:)``
answers `false`, and saving it or asking for a plugin's capability throws ``PDFError/Code/notReady``.

A PDF can have two passwords, and either one opens it. The user password leaves the file's restrictions
in force, such as no printing or no copying. The owner password lifts them. The package doesn't say which
one it got, nor which one a locked document waits for, and can't insist on the owner's. Ask ``PDFViewer/allows(_:in:)`` for what you need. To go from the user password to the
owner's, close the document and open it again: ``PDFViewer/unlock(_:password:)`` on an open document
throws ``PDFError/Code/invalidInput``.

## Save

``PDFViewer/save(_:mode:)`` returns the whole document as PDF bytes, for you to write wherever
your app keeps files. ``SaveMode`` picks how:

- `.incremental`, the default, appends your edits after the original bytes. Every existing
  signature stays valid.
- `.rewrite` writes a fresh, smaller file without the revision history. A signed document refuses
  it with ``PDFError/Code/permissionDenied``.

Stay with `.incremental` unless old content has to go or the file has to shrink. It's the faster one, and leaves everything you didn't
touch as it was.

> Warning: An `.incremental` file still holds the document as you opened it. Redacted text, a deleted
> page, a removed attachment and an old author name are all in there, and PDF tools can get them back.
> Don't hand out the original or a ``PDFViewer/saveLayer(_:)`` pair either, which includes it. A
> `.rewrite` drops only what nothing in the file points to any more, so a deleted page, a redacted comment
> or an attached file can survive it. <doc:Redaction>, <doc:Pages> and <doc:AttachmentsAndMetadata> show
> how to get each out.

A document you haven't changed saves incrementally as the exact bytes you opened, unless the file has stray bytes
before its `%PDF-` header: the save leaves those out. Adding a mark and deleting it again saves as the bytes you
opened too. Two edits leave a few hundred bytes behind even when you take them back, by hand or with undo: a text box
in a PDF without form fonts, and turning a page that doesn't state its rotation. A `.rewrite` never gives the same bytes, not even twice in a row,
so don't compare bytes or hashes to find changes.

Saving needs the ``DocumentPermission/download`` permission, which
``PDFViewer/canDownload(_:)`` asks about. Cancelling the task throws
``PDFError/Code/operationCancelled``.

``PDFViewer/saveLayer(_:)`` is the other way out: an artifact that holds only your edits, which
needs its original PDF to open again. It's smaller to store than a full save when the base PDF
is kept elsewhere anyway. The cost is that the artifact is useless without that exact base. It works on any open document,
changed or not, so there's no special way to start one. Two documents over the same base each keep it in memory.

A save doesn't end the editing. The document stays open with its undo history, and every save writes
the document as it stands then. A second `.incremental` save holds the first one's edits too: it
appends everything changed since the open to the bytes you opened, not to the file you saved last.

``PDFViewer/save(_:mode:)`` and ``PDFViewer/saveLayer(_:)`` return the whole result as one `Data`, and a ``ViewerFileSaver`` gets it as one; there's no streaming to a file. For a large PDF, count
on memory for the open document and the saved copy at the same time.

A password-protected document stays protected in both modes, with the same password. The package has
no call that adds, changes or removes a password.

### Save through your app

``PDFViewer/save(_:mode:)`` gives you bytes and never learns what became of them. ``PDFViewer/saveDocument(_:mode:)`` hands
them to a ``ViewerFileSaver`` of yours, and returns what that answers, `.saved` or `.cancelled`:

@Snippet(path: "EmbedPDF/Snippets/OpeningAndSaving/SaveThroughTheApp")

Set the saver with ``PDFViewer/setPlatform(_:)`` before you open a document. The `document:download` command uses the same one
(<doc:Commands>), unless you also set a commands platform that saves files. That command and `snapshot:save` then give their file to the commands
platform, and `saveDocument` still goes to your saver. Pass `savesFiles: false` to
``PDFViewer/setCommandsPlatform(_:savesFiles:)`` to send all of them to your saver. Return `.cancelled` when the user cancels. Whatever you throw fails the save, a time limit of your own included: `saveDocument` throws
it with its message, and the document keeps its unsaved changes. Without a saver, or a commands platform that saves, it throws ``PDFError/Code/unsupported``.

Saves of one document take turns, so two never finish in the wrong order. The cost is that each waits for the one before, without a time limit: a
`saveFile(_:context:)` that never ends holds up every later `saveDocument` of that document. ``PDFViewer/save(_:mode:)`` doesn't wait for it.
Cancelling the task stops the save only until your saver has the file.

### Finish what's in progress

Every save, ``PDFViewer/saveDocument(_:mode:)`` included, first waits for the changes already on their way to the engine, such as an undo you just
called. It also finishes two kinds of work itself, so you don't have to: an ink drawing that waits
for its next stroke, and text sent with ``AnnotationDraftsCapability/draftContents(_:of:)``.

Three things aren't in the file unless you commit them first:

- Text in a form layer's open editor. Call `commitDrafts()` on the `FormLayerModel`, which is
  `session.form` in a `PDFReaderModel` reader.
- A polygon or polyline still being clicked. Call
  ``AnnotationDraftsCapability/finishCreationDraft()``, or leave the shape out. A callout or a distance
  line waiting for its next click is left out too, and only that click finishes it.
  ``AnnotationDraftsCapability/hasCreationAwaitingClick()`` is `true` while any of them waits.
- Text in an editor of your own that you haven't sent to
  ``AnnotationDraftsCapability/draftContents(_:of:)`` yet.

A stroke whose finger or pen is still down isn't in the file either, and no call commits it.

> Note: A change the engine refuses doesn't fail the save. The file is written without it, and an
> annotation's refusal arrives as `.writeFailed` on ``AnnotationCapability/events``.

### Know when there's something to save

The package has no unsaved-changes flag. ``PDFViewer/observeStateRevisions()`` isn't one, because a
scroll is a revision too, and neither is ``HistoryCapability/canUndo()``, which stays `true` after a
save. Keep a flag of your own from the change events of the plugins you install:

@Snippet(path: "EmbedPDF/Snippets/OpeningAndSaving/TrackUnsavedChanges")

Add a stream for each other plugin that edits: outline, attachments, metadata, redaction and
signatures each have their own `events`. Changes to those count once their event has arrived, so await your
own calls before you ask. The annotation, form and history plugins count when they're installed.

A few form changes send no event, such as moving a field's box: <doc:FormsAndSignatures> lists them. The flag shows
those only after you ask `needsSaving(_:)`, which compares. Call `noteChange()` after one to show it at once, and
always after ``FormCapability/repair(bakeAppearances:)``, which the comparison can miss.

What's still being typed or drawn hasn't sent an event, so ask `needsSaving(_:)` before you close, not
the flag alone. It finishes that input, waits for edits that are still running and compares, at the cost of a save, so it needs the
``DocumentPermission/download`` permission: where ``PDFViewer/canDownload(_:)`` is `false`, go by the flag.
Text in an editor of your own is yours to send first.

A save has to clear the flag whoever asks for it. The sample's `save(_:to:)` does, and its `TrackedSaver` passes ``PDFViewer/saveDocument(_:mode:)`` and
the `document:download` command through it. The cost is that those two make the PDF twice. When something couldn't be finished, the file is written without it and the saver throws, so the save counts as failed. Without such a saver the flag stays set after them.

Hand its answer to a dialog when the user closes a document:

@Snippet(path: "EmbedPDF/Snippets/OpeningAndSaving/AskBeforeClosing")

Run the saves of one document one after another, as the sample does. Two that overlap can finish in either
order, and then the older bytes replace the newer ones. An upload to your server needs the same queue.

When `save(_:to:)` answers `false`, something couldn't be finished and isn't in the file. Say so before you
close, because closing drops it. Of the form values that were refused or whose write failed, only the last
is remembered, and only until the form takes another. A failed one is also forgotten when any box's action
runs, or when a signature or image box is chosen. So one from a page that has scrolled away can be missed.
The sample also asks after a form error that lost nothing, such as a failed cursor move.

The sample errs on the side of asking. A drawing or text that the save itself finishes, or anything that changes
while it runs, still counts as unsaved afterwards, and so does an undo back to the saved state.

### Send the bytes back

Saving is always your call. Nothing saves on its own, and the viewer never writes back to the file
or URL a document came from: edits you don't save are gone when the tab closes.
``PDFViewer/save(_:mode:)`` and ``PDFViewer/saveLayer(_:)`` both return `Data`, and your app sends
it to wherever the document lives, on disk or on your server.

To replace the stored PDF, send what ``PDFViewer/save(_:mode:)`` returns. To store only the edits,
leave the original PDF where it is, store the ``PDFViewer/saveLayer(_:)`` artifact beside it, and
reopen the pair with `open(base:layer:name:password:activate:sync:syncStorage:annotationNamePrefix:)`.

An upload is a `PUT` with the bytes as its body:

@Snippet(path: "EmbedPDF/Snippets/OpeningAndSaving/UploadASave")

In the sample that tracks unsaved changes, call it where `write(_:to:)` writes the file. When it throws, the
sample sets the unsaved flag again, so a failed upload still counts as unsaved. The next save waits until this
one ends. That's why the request has a `timeoutInterval`, which ends an upload that has stopped moving. For a limit on the
whole upload, use a session with a `timeoutIntervalForResource`.

### Share or export it

The bytes go through the system's own controls. `ShareLink` covers mail, AirDrop and other apps, and
`fileExporter` lets the user pick a folder:

@Snippet(path: "EmbedPDF/Snippets/OpeningAndSaving/ShareASavedCopy")

You choose the file name. ``DocumentInfo``'s `name` is a good start when you passed one to the open, but
it can be `nil`, and nothing adds `.pdf` to it. When the user cancels the export, nothing was written, so clear an unsaved flag only
in its success result.

Text the form refuses, or can't write, isn't in the copy. The export button says so, except for one from a
page that has scrolled away that the form has since forgotten, as above. A share sheet has no place for a message, so check the
form before you offer it if the answers matter.

### Print it

The package doesn't print, so hand the saved bytes to the system. A saved copy keeps its
passwords and restrictions, and the system refuses one that is locked or forbids printing, also when you
opened it with the owner password. The sample prints an extract of the pages then:

@Snippet(path: "EmbedPDF/Snippets/OpeningAndSaving/PrintASavedCopy")

With the actions plugin, print inside ``ActionsCapability/runDocumentVerb(_:operation:)`` with `.print`, so that the PDF's own
actions before and after printing run. Save before that call: a save inside it never returns.

Check first: the system doesn't know your scope, and an extract no longer carries the PDF's restrictions.
``DocumentPermission/print`` alone allows only pictures of the pages at 150 DPI.
``DocumentPermission/printHigh`` allows full quality, and printing the PDF itself takes
``DocumentPermission/download`` as well. Where a document grants less than that, render the pages
(<doc:Rendering>) and print the images. That takes `doc.render` too: a scope with `doc.print` alone can't make the pictures.

A `scale` of the DPI divided by 72 gives a print resolution, so 150 DPI is about 2.08 and 300 DPI about 4.17. An A4 page at 300 DPI
takes about 35 MB, and a large drawing far more, so limit the `width` to the paper's.

To print some of the pages, pass only those to ``PageEditCapability/extract(_:)`` and print the PDF it returns. They
come out in the order you list them. To print without the annotations, render the pages with
`includeAnnotations: false`, and `includeFormFields: true` to keep the form, and print the images. That costs the sharpness
of real text.

A rendered picture shows what the screen does. An annotation whose `print` flag is off is in it, and a print-only one,
with `noView`, isn't. Nor is a layer the PDF shows only on paper, such as a watermark. No render option changes that, so print the PDF
when those matter.

> Important: An extract shows layers the PDF hides, such as an answer layer or an older revision of a
> drawing. If your protected documents have layers, print rendered pages instead.

> Note: The system draws the page here, not this package's engine, so an annotation or a form field can
> look slightly different on paper.

## Close

``PDFViewer/close(_:)`` closes one tab in any state; closing a loading tab cancels its load.
A ``PDFViewer/save(_:mode:)`` or ``PDFViewer/saveLayer(_:)`` that still runs finishes and returns its bytes. So does a
``PDFViewer/saveDocument(_:mode:)`` whose file your saver already has; one that still waits its turn is cancelled.
Unsaved edits are gone, and the tab's capabilities throw ``PDFError/Code/instanceClosed`` from
then on. Closing a tab that's already closed does nothing. ``PDFViewer/closeAll()`` closes every tab in order.

## Fetch documents yourself

The default fetcher is a ``URLSessionDocumentFetcher`` on `URLSession.shared`. To add headers,
cookies or authentication, pass it a session of your own:
`PDFViewer(config, documentFetcher: URLSessionDocumentFetcher(session: session))`.

A session's headers are fixed when you make it. For a token that expires, write a fetcher that asks for
one each time:

@Snippet(path: "EmbedPDF/Snippets/OpeningAndSaving/SendABearerToken")

A 401 or 403 leaves a failed tab whose `error` has the `permission-denied` code, and a 404 one with
`not-found`. ``PDFViewer/retry(_:)`` calls your fetcher again, so it gets a fresh token.

> Important: One fetcher serves every URL the viewer opens. Compare the host before you add a
> credential, as the sample does, or a link to someone else's server gets your token.

To fetch some other way, conform to ``DocumentFetcher``. Your `fetch(url:completion:)` answers
its ``DocumentFetchCompletion`` once, with `finish(status:bytes:)` for any HTTP status or
`failWith(failure:)` with a ``HostFailure``, and returns a ``DocumentFetchCancellation`` the
viewer calls when the loading tab closes. The viewer decides what each status means, so your
fetcher never checks it.

> Note: ``DocumentFetcher``, ``DocumentFetchCompletion`` and ``DocumentFetchCancellation`` come
> from the engine's generated interface, so a conformer imports only `EmbedPDF`, unless your target
> turns on `MemberImportVisibility` (see <doc:GettingStarted>). The cost is that their shape follows
> the engine's interface, not a protocol written for Swift.
