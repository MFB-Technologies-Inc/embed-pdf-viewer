# Opening and saving documents

Open a PDF from bytes or a URL, unlock a protected one, and get its bytes back after you've
edited it.

Here `url` is the file URL of a protected PDF, `password` is its password, and `output` is the
file URL to write the copy to:

@Snippet(path: "EmbedPDF/Snippets/OpeningAndSaving/OpenUnlockAndSave")

## Open a document

Each open makes a tab in the viewer and returns its ``DocumentInfo``. A tab is loading, locked,
ready or failed, and `status` says which. The viewer keeps failed and locked tabs, so
``PDFViewer/documents()`` lists them beside the ready ones.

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

`activate` makes the new tab the active one, which the calls that take an optional document act
on when you pass `nil`.

> Important: Use the document ``PDFViewer/retry(_:)`` returns. The engine may give the retried tab
> a new id, so the ``DocumentInfo`` you passed in can name a tab that's gone. Task cancellation
> doesn't cancel a retry; close its loading tab instead.

## Exchange annotations with other copies

Open a document with `sync: .client`, and ``PDFViewer/clientSync(for:)`` gives you its
``ClientDocumentSync``. ``PDFViewer/sync(for:)`` answers the order a document was opened with, as a
``DocumentSync``. Each change a person makes to an annotation arrives on
``ClientDocumentSync/observeChanges()`` as a ``SyncChange``. Send
``DocumentSync/stringifyChange(_:)``'s text to another copy of the same file, read it there with
``DocumentSync/parseChange(_:)``, and apply it. A copy that joins later takes a
``ClientDocumentSync/snapshot()`` first. Moving the text is your app's job: there's no transport
here.

> Important: `apply(_:origin:)` trusts what it's given and checks nobody's rights. Use it for changes
> your own server already checked. For a change that is one person's, pass their ``SyncAuthor`` to
> `apply(_:author:origin:)`, which leaves out what their scope doesn't allow. The author isn't
> optional, so a lookup that found nobody doesn't compile until you decide what it means. Take the
> author's identity and scope from your app's authenticated session for the sender, never from the
> records.

If an edit can reach a copy before the annotation it edits, open each person's document with an
`annotationNamePrefix` of their own, such as `alice:`, and pass the same value as their
``SyncAuthor``'s `namePrefix` where you apply their changes. No prefix may start with another's. When
the two values differ, a new annotation waits for an owner that may never arrive.

Every copy has to start from the same bytes. A change of another file throws
``PDFError/Code/otherVersion``. A completed signature makes another file too: sync starts over on the
signed one, and records from before it are refused the same way.

Adding, deleting, restoring, reordering or rotating pages pauses the exchange, and so do flattening
and applying redactions. Undo doesn't lift the pause. Editing goes on, but `apply` and
``ClientDocumentSync/snapshot()`` throw ``PDFError/Code/needsNewBase`` until you save the document and open
it again. Filling in a form doesn't pause anything.

> Important: An open ``ClientDocumentSync/observeChanges()`` stream doesn't end or throw when the
> exchange pauses. It stays open and gives nothing more. Watch for `.pagesChanged` on
> ``PDFViewer/documentEvents`` and `.applied` on ``RedactionCapability/events``, then call
> ``ClientDocumentSync/snapshot()`` to see whether it throws.

## Let a server order the edits

Open a document with `sync: .server` and each local edit waits as a ``SyncSubmission`` until your
server answers it. ``ServerDocumentSync/observePending()`` hints that there is something to send;
send what ``ServerDocumentSync/pending()`` lists, in order, and pass each server's ``SyncAnswer`` to
``ServerDocumentSync/answer(_:)``. An answer that keeps the server's row refuses the edit, and the
annotation goes back to that row. While submissions wait, a page edit or a signing throws
``PDFError/Code/pendingSubmissions``.

Pass a ``SyncStorage`` of your own as `syncStorage` and the document keeps what the server hasn't
confirmed, so an edit survives a restart. The open restores the stored checkpoint first, and each
edit finishes only once it is stored. That needs the viewer's ``ViewerConfigBuilder/identity(_:)``:
the storage slot belongs to its `userId`. The storage protocol is async, and the viewer cancels a
call's task when it gives up on it.

> Important: A failed store is retried once on its own. If that fails too, the edit is refused and
> every later engine call on the document throws ``PDFError/Code/recoveryRequired``, reads and
> ``PDFViewer/save(_:mode:)`` included. Only closing the document and
> ``ServerDocumentSync/recovery()`` still work. The ``SyncRecovery`` it gives retries the store or
> downloads a copy of the file.

``ViewerConfigBuilder/sync(_:connect:)`` gives every document the viewer opens an order, unless its
open passes a `sync` of its own. It runs a ``SyncConnect`` for each document opened in the viewer's
order, before the document's plugins exist, to join your transport. A document opened in the other
order isn't connected, and nothing reports it: call ``PDFViewer/sync(for:)`` and wire that one
yourself. On a client-order
document, send from ``ClientDocumentSync/observeSends()`` and call ``SyncSend/sent()``: the close
waits for each send you haven't answered, up to 10 seconds, before the connection aborts and its
``SyncCleanup`` runs.

> Important: A server-order document's close doesn't wait for what you send from
> ``ServerDocumentSync/observePending()``. Whatever the server hasn't answered stays pending, and in
> the ``SyncStorage`` when there is one, for the next open.

## Passwords

A wrong password, or none, doesn't fail the open. The document opens locked, and
``PDFViewer/documentEvents`` delivers `.locked(documentId:passwordProvided:)`, where
`passwordProvided` tells you whether a password was given. Call
``PDFViewer/unlock(_:password:)`` with the next one. A wrong password throws
``PDFError/Code/permissionDenied`` ("incorrect document password") and the tab stays locked.

Read the document again after unlocking, with ``PDFViewer/document(id:)``: the ``DocumentInfo``
you hold is a snapshot, and its `status` still says locked.

## Save

``PDFViewer/save(_:mode:)`` returns the whole document as PDF bytes, for you to write wherever
your app keeps files. ``SaveMode`` picks how:

- `.incremental`, the default, appends your edits after the original bytes. Every existing
  signature stays valid.
- `.rewrite` writes a fresh, smaller file without the revision history. A signed document refuses
  it with ``PDFError/Code/permissionDenied``.

Saving needs the ``DocumentPermission/download`` permission, which
``PDFViewer/canDownload(_:)`` asks about. Cancelling the task throws
``PDFError/Code/operationCancelled``.

``PDFViewer/saveLayer(_:)`` is the other way out: an artifact that holds only your edits, which
needs its original PDF to open again. It's smaller to store than a full save when the base PDF
is kept elsewhere anyway. The cost is that the artifact is useless without that exact base.

A save doesn't end the editing. The document stays open with its undo history, and every save writes
the document as it stands then. A second `.incremental` save holds the first one's edits too: it
appends everything changed since the open to the bytes you opened, not to the file you saved last.

A password-protected document stays protected in both modes, with the same password. The package has
no call that adds, changes or removes a password.

### Finish what's in progress

Both saves first wait for the changes already on their way to the engine, such as an undo you just
called. They also finish two kinds of work themselves, so you don't have to: an ink drawing that waits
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
signatures each have their own `events`. The flag errs on the side of asking. A drawing the save
itself finishes can report `.created` after the flag was cleared, and an undo back to the saved state
still counts as a change.

### Send the bytes back

Saving is always your call. Nothing saves on its own, and the viewer never writes back to the file
or URL a document came from: edits you don't save are gone when the tab closes.
``PDFViewer/save(_:mode:)`` and ``PDFViewer/saveLayer(_:)`` both return `Data`, and your app sends
it to wherever the document lives, on disk or on your server.

To replace the stored PDF, send what ``PDFViewer/save(_:mode:)`` returns. To store only the edits,
leave the original PDF where it is, store the ``PDFViewer/saveLayer(_:)`` artifact beside it, and
reopen the pair with `open(base:layer:name:password:activate:sync:syncStorage:annotationNamePrefix:)`.

## Close

``PDFViewer/close(_:)`` closes one tab in any state; closing a loading tab cancels its load.
Unsaved edits are gone, and the tab's capabilities throw ``PDFError/Code/instanceClosed`` from
then on. ``PDFViewer/closeAll()`` closes every tab in order.

## Fetch documents yourself

The default fetcher is a ``URLSessionDocumentFetcher`` on `URLSession.shared`. To add headers,
cookies or authentication, pass it a session of your own:
`PDFViewer(config, documentFetcher: URLSessionDocumentFetcher(session: session))`.

To fetch some other way, conform to ``DocumentFetcher``. Your `fetch(url:completion:)` answers
its ``DocumentFetchCompletion`` once, with `finish(status:bytes:)` for any HTTP status or
`failWith(failure:)` with a ``HostFailure``, and returns a ``DocumentFetchCancellation`` the
viewer calls when the loading tab closes. The viewer decides what each status means, so your
fetcher never checks it.

> Note: ``DocumentFetcher``, ``DocumentFetchCompletion`` and ``DocumentFetchCancellation`` come
> from the engine's generated interface, so a conformer imports only `EmbedPDF`, unless your target
> turns on `MemberImportVisibility` (see <doc:GettingStarted>). The cost is that their shape follows
> the engine's interface, not a protocol written for Swift.
