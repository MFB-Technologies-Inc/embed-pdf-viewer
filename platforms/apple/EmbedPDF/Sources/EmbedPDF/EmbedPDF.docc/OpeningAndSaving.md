# Opening and saving documents

Open a PDF from bytes or a URL, unlock a protected one, and get its bytes back after you've
edited it.

Here `url` is the file URL of a protected PDF, `password` is its password, and `output` is the
file URL for a new copy:

@Snippet(path: "EmbedPDF/Snippets/OpeningAndSaving/OpenUnlockAndSave")

## Open a document

Each open makes a tab in the viewer and returns its ``DocumentInfo``. A tab is loading, locked,
ready or failed, and `status` says which. The viewer keeps failed and locked tabs, so
``PDFViewer/documents()`` lists them beside the ready ones. The viewer makes up the `id`, and no open takes one of
yours, so keep a table from your own key to the `id` if you need one. Take the `id` from the ``DocumentInfo`` the open returns:
while a tab loads, ``PDFViewer/documents()`` can list it under a temporary one. ``PDFViewer/documentEvents`` then has
`.idChanged(documentId:previousDocumentId:)` before `.opened`, for what you kept under the old one. Its `pageCount` is 0 until it's ready.

> Important: Before opening a URL someone else supplies, check its scheme, host and port against
> those you allow. Accept file URLs only for files the user chose or your app controls.
> The viewer reads them with your app's access. For signed-in users, isolate each user's
> cookies before the first download, as shown in “Fetch documents yourself” below.

There are three ways in:

- `open(_:name:password:activate:sync:syncStorage:annotationNamePrefix:)` with `Data` opens bytes you already hold. Bytes that aren't a
  PDF throw ``PDFError/Code/operationFailed`` ("failed to open base document") and leave a
  failed tab.
- `open(_:name:password:activate:sync:syncStorage:annotationNamePrefix:)` with a `URL` downloads through the viewer's
  ``DocumentFetcher``. An HTTP failure or a response that isn't a PDF leaves a failed tab that you
  can ``PDFViewer/retry(_:)``. Cancelling the task closes the tab and cancels the download.
- `open(base:layer:name:password:activate:sync:syncStorage:annotationNamePrefix:)` restores an editing layer from
  ``PDFViewer/saveLayer(_:)`` over the original PDF it was made from.
  Pairing it with a different base throws ``PDFError/Code/invalidInput`` and leaves a failed tab.

> Note: A file URL is read with your app's own access. In a sandboxed macOS app that takes User
> Selected File for a file the user picked, plus the folder's entitlement for a protected folder
> such as Downloads. A remote URL takes Outgoing Connections (Client). Without them the open
> leaves a failed tab. <doc:GettingStarted> lists them.

> Important: A URL from `fileImporter` or a document picker is security-scoped. On iOS, reading it
> fails until you call `startAccessingSecurityScopedResource()`. Call it before the open and
> `stopAccessingSecurityScopedResource()` after the open returns; the whole file has been read by then.

Give the picker and drop target a `PDFReaderModel` that the parent keeps across view changes.
Both accept a file only when the reader is idle or the last open failed. Opening another file
closes the current document. Ask before replacing it and call `await model.close()` after the user
saves or agrees to discard edits.

Give the picker screen `.id(ObjectIdentifier(model))` so a file choice stays with its reader.

@Snippet(path: "EmbedPDF/Snippets/OpeningAndSaving/OpenAPickedFile")

This drop target accepts local PDF files. For a dropped web address, check the scheme, host
and port before opening it and on each redirect.

@Snippet(path: "EmbedPDF/Snippets/OpeningAndSaving/OpenADroppedFile")

`activate` makes the new tab the active one, which the calls that take an optional document act
on when you pass `nil`. <doc:SeveralDocuments> has tabs, panes and opening a list of files.

> Note: Every open reads the whole file into memory before the first page shows, from a file URL and a
> remote one alike. There's no opening by byte range, so a large PDF takes as long as its download, and
> its memory stays in use until you close the document.

Retry uses the same source and options in the same tab position, without activating the tab again.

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

Sign the user in before you set the viewer's identity. It applies to every document you open.

```swift
let viewer = try PDFViewer(
  ViewerConfigBuilder()
    .identity(SyncIdentity(userId: "user-17", displayName: "Alex", groupId: "legal", groups: ["legal"]))
    .scope(["doc.open", "doc.render", "doc.annotate.read", "annotations:create:self", "annotations:update:self"]))
```

``ViewerConfigBuilder/identity(_:)`` says who the user is. New annotations carry the name and the
`groupId`, a rule ending in `:self` is checked against the `userId`, and a ``SyncStorage`` keeps its
data under the `userId`. A `:group=<id>` rule looks at the annotation's group, not at the user's
`groups`. A rule naming a group works even without an identity. The package trusts the identity
you supply. Keep your own copy because no call gives it back.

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

> Warning: Before saving a signed PDF, wait for validation and check each verdict for
> `invalidationPredicted` (<doc:SignatureVerdicts>). A forbidden edit can invalidate a signature even
> with an incremental save. Offer undo and check again. Keep the signed original.

``PDFViewer/save(_:mode:)`` returns a complete PDF for you to store. The ``SaveMode`` controls what goes into it.

| Mode | What the file contains | Signed PDF |
| --- | --- | --- |
| `.incremental` (default) | Original bytes with edits appended | Retains signed revisions |
| `.rewrite` | Fresh PDF without revision history. No guarantee of a smaller file | Throws ``PDFError/Code/permissionDenied`` when the viewer detects a protected signature |

Check what remains in the file before you share it.

> Warning: An `.incremental` file still holds the document as you opened it. Redacted text, a deleted
> page, a removed attachment and an old author name are all in there, and PDF tools can get them back.
> Don't hand out the original or a ``PDFViewer/saveLayer(_:)`` pair either, which includes it. A
> `.rewrite` drops only what nothing in the file points to any more, so a deleted page, a redacted comment
> or an attached file can survive it. <doc:Redaction>, <doc:Pages> and <doc:AttachmentsAndMetadata> show
> how to get each out.

A document you haven't changed saves incrementally as the exact bytes you opened, unless the file has stray bytes
before its `%PDF-` header: the save leaves those out.

Undo restores what you see. It makes no promise about the file's bytes. After you turn a page
back or remove a text box, for example, don't assume the rotation entry or font resources
match the original. Adding and removing a mark can also leave the bytes unchanged.
Don't use a file hash to detect edits, especially across rewrites.

Saving needs the ``DocumentPermission/download`` permission, which
``PDFViewer/canDownload(_:)`` asks about. Cancelling the task throws
``PDFError/Code/operationCancelled``.

> Warning: Signing makes the signed PDF the new base. Save the whole signed PDF before
> storing another layer. A layer made after signing won't open over the earlier base.
> Reopen the saved PDF before making more edits so the layer matches the file you kept.
> See <doc:Signatures>.

``PDFViewer/saveLayer(_:)`` stores just your edits. Keep the exact base PDF with the layer.
This can save storage if you already keep the base. The size depends on your edits.
With download permission you can save a layer for a ready document before the first edit.
Two documents over the same base each keep a copy in memory.

Saving leaves the document and its undo history open. Each incremental save appends all
edits since the base to that base. It doesn't build on the last file you wrote.

``PDFViewer/save(_:mode:)`` and ``PDFViewer/saveLayer(_:)`` return the whole result as one `Data`, and a ``ViewerFileSaver`` gets it as one; there's no streaming to a file. For a large PDF, count
on memory for the open document and the saved copy at the same time.

A password-protected document stays protected in both modes, with the same password. The package has
no call that adds, changes or removes a password.

### Save through your app

``PDFViewer/save(_:mode:)`` gives you bytes and never learns what became of them. ``PDFViewer/saveDocument(_:mode:)`` hands
them to your ``ViewerFileSaver`` and returns its answer, `.saved` or `.cancelled`.

> Warning: Never await `saveDocument` for the same document inside `saveFile(_:context:)`.
> It waits for your method to return. Neither save can finish, and later saves through the
> saver wait behind them. You can call `save` or `saveLayer` directly inside the saver.

Install a separate `DocumentFiles` on each viewer with ``PDFViewer/setPlatform(_:)``.
After each open, choose a separate destination for that document and call
`await files.remember(fileURL, for: document)`. A missing destination fails the save.
Snapshots go to the exports folder. Reserve incremental downloads for destinations where
you want the original revisions.

For an app that edits without signing and stores only layers, install `LayerFile` after
opening the document. Give the layer a separate destination and keep the base PDF.
The viewer still prepares a complete PDF. The callback can't tell which mode you asked
for, so use a saver that writes `file.bytes` unchanged whenever you need a PDF.

@Snippet(path: "EmbedPDF/Snippets/OpeningAndSaving/SaveThroughTheApp")

The `document:download` and `snapshot:save` commands use that saver too (<doc:Commands>).
If your commands platform also saves files, both commands go there and `saveDocument` still
uses your saver. Pass `savesFiles: false` to ``PDFViewer/setCommandsPlatform(_:savesFiles:)``
to route all three to your saver. With neither saver, `saveDocument` throws
``PDFError/Code/unsupported``.

Calls to `saveDocument` for one document take turns, with no timeout. Task cancellation
stops the save only until your saver receives the file. Return `.cancelled` if the user
backs out. Throw on failure, including a timeout you set yourself. The caller gets the
error message and the document keeps its unsaved changes. `save` doesn't wait for the saver.

### Finish what's in progress

> Warning: Let the user lift the pen before saving. A stroke in progress is left out.
> Calling ``AnnotationDraftsCapability/finishCreationDraft()`` can cut it short. Pause drawing
> while you check ``AnnotationDraftsCapability/creationDraft()``. It returns a draft only for
> a polygon or polyline. Finish it only when `canFinish` in `draftJson` is true, or you can
> discard the shape.

Use ``AnnotationDraftsCapability/draftContents(_:of:)`` for text boxes. For a sticky note use
`AnnotationCapability.update` with a ``NoteAnnotationPatch`` that sets `contents`. Drafting a
note can appear to succeed. Watch for `.writeFailed` on ``AnnotationCapability/events``.
A refused edit doesn't fail the save. The file goes out without it.

Every save, including ``PDFViewer/saveDocument(_:mode:)``, waits for pending edits such as an undo.
It finishes ink waiting for another stroke and text box drafts.

Three things aren't in the file unless you commit them first:

- Text in a form layer's open editor. Call `commitDrafts()` on the `FormLayerModel`, which is
  `session.form` in a `PDFReaderModel` reader. It can return even when a write failed.
  Check each answer as the user enters it. A refused value can disappear when its page
  scrolls away. The form remembers only the last rejection or error until it accepts
  another value. A field action or choosing a signature or image box can clear an error too.
- A polygon or polyline you haven't finished. A callout or distance line needs its last click.
  ``AnnotationDraftsCapability/hasCreationAwaitingClick()`` tells you when a shape awaits a click.
- Text in an editor of your own that you haven't sent to
  ``AnnotationDraftsCapability/draftContents(_:of:)`` yet.

### Know when there's something to save

The package has no unsaved-changes flag. ``PDFViewer/observeStateRevisions()`` isn't one, because a
scroll is a revision too, and neither is ``HistoryCapability/canUndo()``, which stays `true` after a
save. Keep a flag of your own from the change events of the plugins you install.

> Warning: Before you edit the outline, await ``OutlineCapability/ensureLoaded()``, check that
> ``OutlineCapability/status()`` is `.ready` and listen for `.changed`. Earlier edits can go unreported.
> Call the sample's `noteChange()` after ``SignatureCapability/addValidationInfo(_:)`` succeeds too.
> The sample compares only pages, annotations and form data, so it can miss outline and
> signature changes.

Keep one `UnsavedChanges(session: session)` per reader. Run `observe()` in a
`.task(id: ObjectIdentifier(session.reader))` on the document screen. Enable editing only when
`changes.ready` is true. Keep the screen mounted across panel changes. Report observation errors
and offer to restart observation. If observation stops, check for unsaved edits before closing.
If an installed plugin can't read its data, resolve the error before saving.
The sample skips missing annotation, form and history plugins. If you require one, check
for it first. Call `noteChange()` for edits to the outline, attachments, metadata,
redactions and signatures, or follow their `events`. Wait for the edit and its notification.

Some form edits, such as moving a field, send no event (<doc:FormsAndSignatures>).
`needsSaving(_:)` compares pages, annotations and form data when the flag is clear.
Call `noteChange()` to update the flag immediately and always after
``FormCapability/repair(bakeAppearances:)``, which the comparison can miss.

For one document, install a separate saver on its viewer.
Use `TrackedSaver(documentID: document.id, destination: fileURL)`
with ``PDFViewer/setPlatform(_:)``. Call `changes.save(session, mode: .rewrite)` for a rewrite
or omit the mode for an incremental save. Only this call checks for edits across the write
and clears the flag on success.

The standard `document:download` command saves incrementally. A later download to the same
destination can replace a rewrite with a copy that includes the original revisions. If the
destination must always hold a rewrite, replace the command with one that calls
`changes.save(session, mode: .rewrite)`. Use the same mode for other saves to that destination.
See <doc:Commands>.

@Snippet(path: "EmbedPDF/Snippets/OpeningAndSaving/TrackUnsavedChanges")

### Ask before closing

> Warning: On iOS, save as the app enters the background. On macOS, ask before closing a
> window or quitting as well as before closing a tab. Closing discards unsaved edits.

Let the user finish drawing. Bind `editingPaused` to the editor and every command that
edits or saves this document. While it's true, allow only the dialog's own save.

Have one part of your app keep track of all saves, including toolbar downloads and uploads.
Supply `waitForSaves` from there. Return when every earlier save has finished. Run writes
to the same destination in order. Closing can't stop a file your saver already has.

Keep one `CloseDecision` per reader. Give `CloseButton` the identity
`.id(ObjectIdentifier(session.reader))`. Bind the pause and all four callbacks to that session.
Keep the button and document alive until the decision finishes.
Check that the same reader is ready before saving and again before closing.

Before enabling Close, have the document model finish sending text held by your editor.
Keep the editor paused until the writes and their notifications finish. If a write fails,
keep the text and report the failure. Make `needsSaving` a read-only check that throws if
those writes failed. Otherwise call `changes.needsSaving(session)`. It needs no download permission.

In `save`, call `changes.save` with the same mode as your other saves. Wait for the upload
to finish before returning or throwing. In `close`, close that session's document.

@Snippet(path: "EmbedPDF/Snippets/OpeningAndSaving/AskBeforeClosing")

If the check fails, cancel the dialog, correct the problem and try again. The user can still
choose to discard the changes. If saving fails or returns `false`, keep the document open.
A file may already have been written. Check for new edits and unfinished input before trying again.
A draft finished by saving, an undo back to the saved state
or a form error as small as a failed cursor move can also prompt the question.
After `.writeFailed`, the tracker refuses further saves. Recover the edit, start a new
tracker and call `noteChange()` so the recovered work still counts as unsaved.

### Send the bytes back

The viewer doesn't write edits back to the original file or URL. Closing the tab discards
unsaved edits, so save the PDF first. Annotation sync and local checkpoints are separate
(see <doc:SyncingAnnotations>).
``PDFViewer/save(_:mode:)`` and ``PDFViewer/saveLayer(_:)`` both return `Data`, and your app sends
it to wherever the document lives, on disk or on your server.

To replace the stored PDF, send what ``PDFViewer/save(_:mode:)`` returns. To store only the edits,
leave the original PDF where it is, store the ``PDFViewer/saveLayer(_:)`` artifact beside it, and
reopen the pair with `open(base:layer:name:password:activate:sync:syncStorage:annotationNamePrefix:)`.

An upload can time out or be cancelled after the server stores it. Use the same address
for each `PUT` and a server that checks `If-Match`. Replace the example URL with the exact HTTPS
address for this file. The sample refuses redirects. Create a dedicated session with
`URLSession(configuration: .ephemeral)` and authenticate it for the document's owner as shown in
<doc:OpeningAndSaving#Fetch-documents-yourself>.
Pass that session and the strong `ETag` of the copy you edited, including its quotes.
After an uncertain result or a version conflict, check the server's copy before trying again.
Call `session.finishTasksAndInvalidate()` after the last upload.

@Snippet(path: "EmbedPDF/Snippets/OpeningAndSaving/UploadASave")

This example expects 200 or 204 and a new strong `ETag` after storage. Keep the returned
tag for the next save.
In `TrackedSaver.saveFile(_:context:)`, upload `file.bytes` in place of the disk write.
Let failures throw so the flag stays set. The next `saveDocument` waits for this one.
`timeoutInterval` limits a stall. To limit the whole upload, set `timeoutIntervalForResource`
on the session configuration.

### Share or export it

The bytes go through the system's own controls. `ShareLink` covers mail, AirDrop and other apps, and
`fileExporter` lets the user pick a folder.

Keep one `EditedPDF(model: model, session: session, fileName: fileName)` per ready session.
Give `SaveButtons(copy: copy)` the identity `.id(ObjectIdentifier(session.reader))`.
Two viewers can assign the same document ID. Keep the document open through the transfer.
These copies are incremental. Choose a separate destination to preserve a rewrite.

@Snippet(path: "EmbedPDF/Snippets/OpeningAndSaving/ShareASavedCopy")

You choose the file name. ``DocumentInfo``'s `name` is a good start when you passed one to the open, but
it can be `nil`, and nothing adds `.pdf` to it. Cancelling the export writes nothing.
Sharing or exporting a separate copy leaves the original unsaved. Clear its flag only after
saving to its own destination and checking for newer edits.

Both buttons stop if the form still reports a draft, rejection or error. A share sheet has
no place for your message. Check the answers before offering it, including any the form
may have forgotten.

### Print it

Have the document model run one print job at a time and report errors. Capture the session
on tap, keep it open and check its reader before calling `preparePrint(in:)` and again
before passing the result to `presentPDF(_:jobName:)`.
With the actions plugin, prepare the bytes before
``ActionsCapability/runDocumentVerb(_:operation:)`` and present the print dialog inside it with
`.print`. Saving inside the operation waits forever. The copy you prepared won't include changes
from a before-print action, such as a print date.

Check permissions first. The system doesn't know your scope, and an extract no longer carries the PDF's restrictions.
``DocumentPermission/print`` alone allows only pictures of the pages at 150 DPI.
``DocumentPermission/printHigh`` allows full quality, and printing the PDF itself takes
``DocumentPermission/download`` as well. Where a document grants less than that, render the pages
(<doc:Rendering>) and print the images. That takes `doc.render` too: a scope with `doc.print` alone can't make the pictures.

A saved PDF keeps its passwords and restrictions. The system can refuse to print it even if
you opened it with the owner password. The sample falls back to an extract when the PDF
reports that printing is restricted.

> Important: An extract shows layers the PDF hides, such as an answer layer or an older revision of a
> drawing. If your protected documents have layers, print rendered pages instead.

@Snippet(path: "EmbedPDF/Snippets/OpeningAndSaving/PrintASavedCopy", slice: "pdf")

A `scale` of the DPI divided by 72 gives a print resolution, so 150 DPI is about 2.08 and 300 DPI about 4.17. An A4 page at 300 DPI
takes about 35 MB, and a large drawing far more, so limit the `width` to the paper's.

Both paths check only drafts and failures the form remembers. Check answers as the user
enters them if every refusal matters. For a short document, reuse the imports, `PrintFailure`
and `commitPrintableForm(in:)` above. This version keeps every image until the dialog opens.
Keep one `PagePrintJob(session: session)` per reader. Give `PrintPages(job: job)` the identity
`.id(ObjectIdentifier(session.reader))` to cancel rendering when the reader changes.
A form write already underway finishes. Keep the document open until `job.work` clears.
Cancel preparation between pages. Once the dialog opens, cancel there.

@Snippet(path: "EmbedPDF/Snippets/OpeningAndSaving/PrintASavedCopy", slice: "images")

To print some of the pages, pass only those to ``PageEditCapability/extract(_:)`` and print the PDF it returns. They
come out in the order you list them. To print without the annotations, render the pages with
`includeAnnotations: false`, and `includeFormFields: true` to keep the form, and print the images. That costs the sharpness
of real text.

A rendered picture shows what the screen does. An annotation whose `print` flag is off is in it, and a print-only one,
with `noView`, isn't. Nor is a layer the PDF shows only on paper, such as a watermark. No render option changes that, so print the PDF
when those matter.

> Note: The system draws the page here, not this package's engine, so an annotation or a form field can
> look slightly different on paper.

## Close

``PDFViewer/close(_:)`` closes one tab in any state; closing a loading tab cancels its load.
If your sync connector is still setting up, its task is cancelled too. Leave any room you
joined and release the connection on cancellation.
A ``PDFViewer/save(_:mode:)`` or ``PDFViewer/saveLayer(_:)`` that still runs finishes and returns its bytes. So does a
``PDFViewer/saveDocument(_:mode:)`` whose file your saver already has; one that still waits its turn is cancelled.
Unsaved edits are gone. Stop using the tab's capabilities. Most calls throw
``PDFError/Code/instanceClosed``, but immediate stage movements do nothing (see <doc:ViewingPages>).
Closing a tab that's already closed does nothing. ``PDFViewer/closeAll()`` closes every tab in order.

## Fetch documents yourself

> Important: The default ``URLSessionDocumentFetcher`` uses `URLSession.shared`. It shares cookies
> with other viewers and the rest of the app. Give each signed-in user a separate session with
> isolated cookie storage.

Before sending credentials, check the scheme, host and port on the first request and each
redirect. For a server that signs people in with a cookie, start with
`let network = URLSession(configuration: .ephemeral, delegate: RefuseDownloadRedirects(), delegateQueue: nil)`.
Use the `RefuseDownloadRedirects` delegate from the sample below in the same file.
Send your app's sign-in request through `network` to your approved HTTPS endpoint.
Refuse redirects and check that the server signed in the expected account before sending
private data. The session keeps the server's cookies in memory. Signing in through another
session doesn't sign this one in.

Pass `network` to `URLSessionDocumentFetcher(session:)` when you create the viewer.
For custom headers, cookies or authentication, use
`try PDFViewer(config, documentFetcher: URLSessionDocumentFetcher(session: network))`.
The session's headers are fixed at creation. The viewer keeps its fetcher for life.
Create another viewer to change fetchers or switch to another user's session.
One fetcher serves every remote URL in the viewer.

`PDFReaderModel` creates its own viewer with the default fetcher. For a private PDF,
download the bytes through your account's session and call `await model.open(data, name: name)`,
or build the reader from components around a viewer with your own fetcher.

Keep `network` for that account's requests. After the last request finishes, call
`network.finishTasksAndInvalidate()`. Start a fresh session for another account.
For a bearer token instead, see the fetcher below.

For a token that expires, ask for one on each request. Bind `token` to the account that
opened the document. This fetcher accepts only your HTTPS host
on port 443 and refuses redirects. Use a separate viewer for other sources. If your service
needs redirects, check each destination before sending credentials. Make the token provider
respond to cancellation too.

@Snippet(path: "EmbedPDF/Snippets/OpeningAndSaving/SendABearerToken")

Check the failed tab's `error` and show a message. HTTP 401 and 403 give `permission-denied`,
404 gives `not-found`, and every other status outside 200–299 gives `operation-failed`, including
a refused redirect. Even a successful response can give `invalid-input` if it contains a
sign-in page instead of a PDF. In that case ask the user
to sign in again and call ``PDFViewer/retry(_:)``. It calls your fetcher for a fresh token.

To fetch some other way, conform to ``DocumentFetcher``. Your `fetch(url:completion:)` answers
its ``DocumentFetchCompletion`` once, with `finish(status:bytes:)` for any HTTP status or
`failWith(failure:)` with a ``HostFailure``, and returns a ``DocumentFetchCancellation`` the
viewer calls when the loading tab closes. The viewer decides what each status means, so pass it
through unchanged.

> Note: ``DocumentFetcher``, ``DocumentFetchCompletion`` and ``DocumentFetchCancellation`` come
> from the engine's generated interface, so a conformer imports only `EmbedPDF`, unless your target
> turns on `MemberImportVisibility` (see <doc:GettingStarted>). The cost is that their shape follows
> the engine's interface, not a protocol written for Swift.
