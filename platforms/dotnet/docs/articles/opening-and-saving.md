# Opening and saving

The viewer opens a PDF from a file, a stream, bytes or a URL, and gives it back to you as bytes
when you save. It never writes a file on its own: where the saved bytes go is up to you.

The examples on this page take `viewer`, a started <xref:EmbedPDF.PdfViewer>, and `document`, a
<xref:EmbedPDF.DocumentInfo> one of the opens returned.

## Open a document

Here `path` is a file, `stream` a stream you own and `bytes` a PDF already in memory:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/OpeningAndSaving.cs#open)]

Each open makes a tab in the viewer and returns its <xref:EmbedPDF.DocumentInfo>. A new tab
becomes the active document unless you set `Activate = false` and another one is already active. Set
`Name` in the options to name the tab. When you omit it, `OpenFileAsync` uses the file name. The
viewer always picks the document's `Id`; you can't pass one. To get from a tab to a record of your
own, keep a dictionary with that `Id` as the key.

The stream stays open after the call: the viewer reads it to its end and leaves disposal to you.
When the file or stream can't be read, you get the reader's own exception, such as a
`FileNotFoundException` or an `IOException`, not a <xref:EmbedPDF.PdfException>. It's your file
that failed, not the engine.

> [!NOTE]
> Bytes that aren't a PDF throw a <xref:EmbedPDF.PdfException> with the code `operation-failed`,
> and the open still leaves a tab behind. Its <xref:EmbedPDF.DocumentInfo.Status> is `Failed` and
> its `Error` says why. You'll find it in <xref:EmbedPDF.PdfViewer.GetDocumentsAsync*>, and
> <xref:EmbedPDF.PdfViewer.CloseAsync*> removes it.

### An Open button

`pickPdf` is your framework's file dialog, filtered to `*.pdf`, and returns `null` when your user
cancels. `showError` shows a message:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/OpeningAndSaving.cs#open-button)]

When the dialog gives you a stream and no path, call `OpenAsync` with it. A document with a password
opens as `Locked`, so [ask for it](#open-a-password-protected-document) next.

For PDFs dropped on your window, take the paths from your framework's drop event. Each one that opens
gets a tab, and `showError` gets the others:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/OpeningAndSaving.cs#drop)]

### Whose document it is

What a person may do in the document, and whose name goes on their annotations, comes from the
viewer's options rather than from the open. For another scope or another person, make another
viewer. See [Permissions](permissions.md).

### Large files

Every open reads the whole file before the first page shows. There's no way to open part of a
file, or to show pages while the rest of a URL still downloads. The engine keeps its own copy of
the bytes for as long as the document is open, so a 100 MB file takes about 100 MB of native
memory, plus your array until you let go of it. Your edits and the rendered pages come on top of
that. Closing the document frees the engine's copy. The viewer sets no limit on open documents, so
memory is what limits them.

A save returns the whole file as one `byte[]` too; there's no call that writes to a stream.
[Known gaps](known-gaps.md#output) lists the other limits on output.

## Open from a URL

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/OpeningAndSaving.cs#open-url)]

The viewer downloads the document through <xref:EmbedPDF.PdfViewerOptions.DocumentFetcher>. The
default, <xref:EmbedPDF.HttpClientDocumentFetcher>, sends a `GET` through an `HttpClient` and also
reads `file:` URLs. Give it your own `HttpClient`, or implement <xref:EmbedPDF.IDocumentFetcher>,
when you need control of the request. The tab's status is `Loading` while the bytes arrive.

> [!IMPORTANT]
> The default fetcher opens any address you pass it, and a `file:` URL reads any file your app can
> read. Check the scheme and the host first when the address comes from a user. Its `HttpClient` is
> shared by every viewer in the process, cookies included, so a session cookie set for one viewer
> goes out with the requests of the next. When one process serves several people, give each viewer a
> fetcher over an `HttpClient` of its own.

Cancelling the token closes the loading tab and cancels the download. An HTTP failure or a
response that isn't a PDF leaves a failed tab and throws a <xref:EmbedPDF.PdfException>; a `404`,
for example, throws `not-found`. <xref:EmbedPDF.PdfViewer.RetryAsync*> fetches the failed tab
again in the same position. Use the document `RetryAsync` returns: the engine may give the tab
a new id.

`RetryAsync` doesn't make the tab active, and its token can't cancel a retry that's under way.
Close the loading tab to stop one.

### Files that need a sign-in

Put the token in an `HttpClient` handler. Here `getToken` is your app's own way to a current
token, and `server` the address of the server the token is for:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/OpeningAndSaving.cs#sign-in-handler)]

Then give the viewer a fetcher over that client:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/OpeningAndSaving.cs#sign-in)]

The client has to live as long as the viewer, and you dispose it. A `401` or a `403` throws
`permission-denied` and leaves a failed tab. Once the person has signed in again,
<xref:EmbedPDF.PdfViewer.RetryAsync*> sends the request again, and this handler asks for the new
token.

The client follows a redirect without the token. That keeps it from a storage server your own server
redirects to, but a redirect to another protected address on your server ends in a `401`, so open
the final address there.

> [!NOTE]
> A server that answers an expired session with its sign-in page and a `200` sends HTML, not a
> PDF. That throws `invalid-input`.

### Fetch the bytes yourself

Implement <xref:EmbedPDF.IDocumentFetcher> when a handler isn't enough, such as for a cache or
an address that isn't HTTP. This one keeps each PDF in `directory`, a folder that exists, and gets
what it doesn't have from `inner`, another fetcher. `WriteWholeAsync` is the helper from [Save](#save):

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/OpeningAndSaving.cs#custom-fetcher)]

Return every HTTP status with its body, and `200` for a source that has no status. Throw only
when no response arrived. The token fires when the open is cancelled or the loading tab closes.
This cache never expires and writes documents to disk unencrypted, so decide what may be in it and
clear it when the person signs out. The viewer itself keeps nothing on disk.

## Open a password-protected document

A wrong password, or none, doesn't fail the open. The document opens with the status `Locked`,
and you unlock it once you have the password. This method keeps asking until the password is right
or the person gives up. Its `askForPassword` shows your prompt and returns what was typed, or
`null` to cancel; its argument says whether the last password was wrong:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/OpeningAndSaving.cs#password)]

When you know the password before you open, pass it with the options instead:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/OpeningAndSaving.cs#password-up-front)]

Until it's unlocked, the document has no pages, <xref:EmbedPDF.PdfViewer.AllowsAsync*> answers
`false`, and a save or a plugin call throws `not-ready`. On
<xref:EmbedPDF.PdfViewer.ObserveDocumentEvents*> it arrives as
<xref:EmbedPDF.DocumentEvent.Locked>, whose `PasswordProvided` is `true` when the open had a
password and it was wrong. It can't say which of the two passwords is missing, so word your prompt for
either.

A PDF can have two passwords. The user password opens it with [the restrictions its author
set](permissions.md#the-pdfs-own-restrictions), and the owner password opens it without them. Either
one unlocks the document, and nothing in the API says which it was. Ask `AllowsAsync` afterwards what the
person may do. To go from the user password to
the owner password, close the document and open it again: <xref:EmbedPDF.PdfViewer.UnlockAsync*>
throws `invalid-input` for a document that's already open.

A protected PDF stays protected, with the same passwords, when you save it in either mode. No call
adds, changes or removes a password.

> [!IMPORTANT]
> Pages you take out with [`ExtractAsync`](document-structure.md#extract-pages) come as a PDF
> without a password, whatever the source had.

## Work with several documents

One viewer holds many documents, and one of them is active. Calls whose document is optional, such
as `AllowsAsync`, use the active one when you leave it out. This opens every file in `paths`, then
shows the first that opened:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/OpeningAndSaving.cs#several)]

There's no call that opens several at once. A file that isn't a PDF leaves a failed tab, as any
open does, so close it or show it as failed.

For a tab bar, list the documents in tab order, and move, rename or activate them:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/OpeningAndSaving.cs#tabs)]

<xref:EmbedPDF.PdfViewer.SwapAsync*> swaps two tabs and
<xref:EmbedPDF.PdfViewer.SetDocumentOrderAsync*> sets the whole order, from a list with every open
document in it once. `GetDocumentCountAsync` counts the tabs, loading, locked and failed ones too, and
`HasDocumentAsync` asks for one by its id. `RenameAsync` changes only
the tab's name, not the file's.

While it loads, a tab can have a temporary `Id`, such as `pending:2`. It gets its real one as it
opens, and <xref:EmbedPDF.DocumentEvent.IdChanged> links the two, before `Opened`. The old one names
nothing from then on. If you keep something by a document's id, move it there:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/OpeningAndSaving.cs#changed-id)]

Each document keeps its own zoom, scroll position, selection, search and undo history, so a
person who switches tabs comes back to where they were. When the active tab changes, also because
it closed, <xref:EmbedPDF.DocumentEvent.ActiveChanged> says which one is active now, or `null` when
none is left. It doesn't say which one was left, so remember the last id if you need it.

A <xref:EmbedPDF.Models.PdfReaderModel> shows one document. For panes with tabs of their own, see
[Show documents side by side](commands-and-panels.md#show-documents-side-by-side).

## Save

`SaveAsync` returns the whole document as PDF bytes. Here `path` is where you want them:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/OpeningAndSaving.cs#save)]

`WriteWholeAsync` replaces the file only once the new one is complete, so a full disk doesn't cost
the person their last save. On macOS and Linux the new file keeps the old one's permissions. On
Windows it gets the folder's:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/OpeningAndSaving.cs#write-whole)]

Pick the <xref:EmbedPDF.SaveMode> by what the document carries and who gets the file:

| `SaveMode` | What you get | When |
|---|---|---|
| `Incremental` | The original bytes, untouched, with your changes added at the end. The faster one, because it writes only those. | The default. Every existing signature stays valid. |
| `Rewrite` | A new file, written from the document as it is now. | After you remove something that mustn't be read again, with the exceptions below. It leaves out earlier versions, but isn't always smaller. A signed document refuses it with `permission-denied`. |

> [!WARNING]
> An incremental save still holds everything you removed. Redacted text, a deleted attachment, a
> deleted page and the old title or author are all in the original bytes at the front of the file,
> and anyone can get them back by cutting the end off. Save with `SaveMode.Rewrite` before you
> share a file you removed something from.
>
> In this version a rewrite isn't always enough. A deleted page, annotation, form field or
> attachment stays in the file, unseen, when something else in it still refers to it, such as a
> bookmark to the page. A picture or drawing stays when something else in the file lists it too,
> such as another page. No error tells you. [When a rewrite isn't
> enough](redaction.md#when-a-rewrite-isnt-enough) says what to share instead.

> [!IMPORTANT]
> Saving needs the `doc.download` permission in the document's scope. A scope without it throws
> `permission-denied`; ask <xref:EmbedPDF.PdfViewer.CanDownloadAsync*> first if you show a save
> button. [Concepts](concepts.md#permissions) explains scopes.

A save doesn't end the editing. The document stays open with its undo history, and saves don't
stack: each one appends everything changed since the open to the bytes you opened, not to the file
you saved last. The file does grow by one revision each time you open it, edit it and save it
incrementally. A document you haven't edited saves incrementally as the exact bytes you opened, unless
the file has stray bytes before its `%PDF-` header: the save leaves those out. The same goes for a change
you took back, such as an annotation added and deleted again, but some leave a few hundred bytes behind,
such as a text box, a page turn, a title, an attachment or a bookmark. A rewrite gives other
bytes each time, so don't compare files to find out whether something changed.

Nothing saves on its own, and the viewer never writes back to the file, stream or URL a document
came from: edits you don't save are gone when the document closes. `SaveAsync` and
`SaveLayerAsync` both return a `byte[]`, and your app sends it to wherever the document lives, on
disk or on your server.

### Save through your own dialog

`SaveAsync` hands you bytes, and the viewer never hears what became of them. To let it wait until the
file is stored, give it a platform: a class with what your app does for the viewer. Implement only the
parts you need. This one saves files, opens web addresses and shows a document's messages. `askWhere`
is your save dialog, `null` when it's canceled, `confirm` the question from [Open web links
safely](actions.md#open-web-links-safely), and `showMessage` a message box:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/OpeningAndSaving.cs#viewer-platform)]

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/OpeningAndSaving.cs#save-document)]

<xref:EmbedPDF.PdfViewer.SaveDocumentAsync*> ends when your `SaveFileAsync` does, with the
outcome you return: <xref:EmbedPDF.SaveOutcome.Saved>, or <xref:EmbedPDF.SaveOutcome.Cancelled> when
the user canceled. Every exception there fails the save. After a cancel or a failure the changes stay
unsaved. The `document:download`
[command](commands-and-panels.md#install-the-standard-commands) saves the same way, unless you also set
a commands platform that saves files. That command and `snapshot:save` then give their file to its
`SaveFile`, and `SaveDocumentAsync` still goes to your viewer platform. Pass `savesFiles: false` to
<xref:EmbedPDF.PdfViewer.SetCommandsPlatform*> to send all of them to the viewer platform. With no
platform that saves files, the call throws `unsupported`.

Nothing tells you whether changes are unsaved. If you show that, [count the
edits](#know-when-theres-something-to-save) and save with `SaveDocumentAsync` of the `UnsavedChanges`
sample there, which calls this one and knows what the file covers. It doesn't hear of a save by the
`document:download` command, so `HasChanges` stays `true` after one: your user is asked once too often,
and nothing is lost. To keep the two in step, [replace that
command](commands-and-panels.md#replace-a-standard-command) with one that calls the sample.

> [!IMPORTANT]
> Saves of one document take turns, and the next one waits for as long as yours takes. Cancelling the
> call or closing the document doesn't end that wait. So always end the task, with a time limit on an
> upload, and never save the same document from inside `SaveFileAsync`.

This one gives an upload a time limit. `upload` sends the file to your server, and stops when its token
does. The file can still arrive there after the limit, so let a second attempt replace the first:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/OpeningAndSaving.cs#upload-platform)]

Every member runs in the background, so go to your UI thread for a dialog. Await the save there too: a
UI thread that blocks on `.Result` can't show the dialog the save waits for, so neither ends. The fourth part,
<xref:EmbedPDF.IViewerFilePicker>, asks for a file for the tools that place one. An
<xref:EmbedPDF.IAnnotationFilePicker> goes first for its document.

### Save as

A document opened from bytes has no `Name` unless you gave it one, and a name can lack `.pdf` or hold
characters a file can't have. This makes one to propose. `askWhere` is your framework's save
dialog, `null` when it's canceled, and `unsaved` [counts the
edits](#know-when-theres-something-to-save):

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/OpeningAndSaving.cs#save-as)]

Ask before you save, as this does, so that a canceled dialog leaves the changes counted as unsaved.
From then on, save to the path it returns, also when the user closes the document. The old one still
holds the file they wanted to keep. When the dialog gives you a stream instead of a path, write the
bytes to it. You then have no `WriteWholeAsync` to protect the old file.

### Save only the edits

<xref:EmbedPDF.PdfViewer.SaveLayerAsync*> is the other way out: an artifact that holds only your
edits. <xref:EmbedPDF.PdfViewer.OpenLayerAsync*> restores it over the exact original PDF it was
made from. Here `original` is the bytes `document` was opened from:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/OpeningAndSaving.cs#save-layer)]

It's smaller than a full save when you keep the original anyway. The cost is that the artifact is
useless without that original, so store the two together. Any other base, a saved copy of the same
document included, throws `invalid-input` and leaves a failed tab. It always needs an artifact, so
someone who hasn't edited yet gets the original, with `OpenAsync`. Two documents over one original each
keep their own copy of it in memory. The restored document starts
with an empty undo history, and a protected original needs its password in the options again.

### Finish what's in progress

A save first waits for changes already on their way to the engine. It also finishes an ink drawing
that waits for its next stroke, and writes text you sent to a text box with
<xref:EmbedPDF.AnnotationDraftsCapability.DraftContentsAsync*>. Use that call for text boxes only:
what you send to a note or another annotation is dropped, with no error. Three things aren't in the
file unless they're finished first:

- Text in an editor of your own, for a form field or a note, that you haven't sent yet.
- A polygon or polyline that's still being clicked. Call
  <xref:EmbedPDF.AnnotationDraftsCapability.FinishCreationDraftAsync*> on `GetDrafts()`, or leave
  the shape out.
- A callout or distance line that waits for its next click. `FinishCreationDraftAsync` doesn't finish
  one, only the click does. If
  <xref:EmbedPDF.AnnotationDraftsCapability.HasCreationAwaitingClickAsync*> is still `true` after that
  call, ask the user whether to go back and place the shape or to lose it.

> [!NOTE]
> A change the engine refuses doesn't fail the save. The file is written without it, and an
> annotation's refusal arrives as <xref:EmbedPDF.AnnotationEvent.WriteFailed>.

## Know when there's something to save

There's no unsaved-changes flag. <xref:EmbedPDF.PdfViewer.ObserveStateRevisions*> isn't one, because
a scroll is a revision too. Neither is `CanUndoAsync` on the history capability, which stays `true`
after a save. Count the edits yourself, from the events of the plugins you install. A shape or text
counts once it's finished. One that's still being drawn counts only when `SettleAsync` looks for it:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/OpeningAndSaving.cs#unsaved-changes)]

An edit's event comes only once the engine has made the edit, so right after one `HasChanges` can
still be `false`. That's what `SettleAsync` is for: the engine takes calls in order, so by the time a
save returns, the events of every edit before it are in the stream. It waits as long as the engine is
busy, also with another document of the same viewer. An [import](import-export.md#limits) there can
hold it up until the import is done, so show that something is going on. In one test that was 10
seconds for 1,600 annotations spread over 14 pages, and a minute with all of them on one page. When
`CanDownloadAsync` answers `false`, nothing can be saved and `SettleAsync` throws, so close without
asking.

Ask before you close, and ask again until everything is in the file. `askToSave` is your own prompt.
It gets what went wrong the last time, or `null`. `hasUnsentText` says whether an editor of your own,
such as a box over a form field, holds text you haven't sent yet or the form refused:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/OpeningAndSaving.cs#may-close)]

A polygon that still waits for a click, or a stroke whose pen is still down, is never finished or
dropped for the user. The question comes back after the save, and they can go back and finish it, or
close without it.

Start following right after the open, since it sees only changes made from then on. Here
`annotations`, `form`, `history` and `interaction` are the document's capabilities, `sendText` sends
the text of your own editors, and `showError` shows why a save failed. The document then stays open,
with its changes still unsaved. `closeRequested` returns when the user closes the window. Keep the
window from taking input from then on, except while the user is back in the document. Still pass on the
release or cancel of a pointer that's already down. An edit made after the last check is lost with the
document:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/OpeningAndSaving.cs#follow-changes)]

`HasChangesChanged` is for a dot in the window's title. `showUnsaved` is your own, and `ui` your UI
thread's `SynchronizationContext`:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/OpeningAndSaving.cs#unsaved-dot)]

A Save button can follow the same event, but then it's off while someone is still drawing or typing.
Leave it on if they should be able to save halfway.

To keep the document on your server, save with a function that sends the bytes. `address` is where the
file lives:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/OpeningAndSaving.cs#save-to-server)]

`UnsavedChanges` counts the changes as saved only after the function returns, so a failed upload leaves
`HasChanges` at `true` and can be tried again. The next save waits for this one, which is why the time
limit matters. `HttpClient` gives up after 100 seconds unless you set its `Timeout`, and the upload is
part of that, so raise it for large files.

Pass the `ObserveEvents` stream of every other plugin that edits as well: outline, attachments,
metadata, measurement, redaction and signatures. Always pass the interaction's, which tells when the
pen is down, and the history's: undoing a deleted annotation or form field raises no other event that
says so. Undoing back to the saved state counts as a change too, so the prompt can come up with
nothing new to save. So do the edits your own code makes,
and those an [opening action](actions.md#opening-and-closing-actions) makes, such as a form reset, or a
script when you [run scripts](actions.md#run-document-javascript).

The outline reports edits only once it's loaded, so call `EnsureLoadedAsync` on it before you follow
it.

Four calls change the file without an event you can count: `UpdateWidgetAsync`, `RepairAsync` and
`ReorderCalculationsAsync` on the form capability, and `AddValidationInfoAsync` on the signature
capability. Call `MarkChanged` after each.

## Print

The packages have no print call. Whether the PDF's author and your scope allow printing is
<xref:EmbedPDF.DocumentPermission.Print>, and the check is yours to make. After it, save the
document and hand the bytes to the operating system. On macOS and Linux that's one command:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/OpeningAndSaving.cs#print)]

`lp` can't open a password-protected document, and a save stays protected. Windows has no such
command: it prints a PDF only through an app that's installed for it. In both cases, [render the
pages](rendering.md#render-a-page) at your printer's resolution and draw the pictures with your UI
framework's print support. That needs `doc.render` instead of `doc.download`, and it prints pictures
rather than text, with the annotations the screen shows whatever their `Print` flag says. When
<xref:EmbedPDF.DocumentPermission.PrintHigh> is refused, the PDF's author allows only a
low-resolution print. The example prints nothing then, because `lp` prints at full quality: render
at 150 dpi or less instead.

To print only some pages, add `-P` and a list such as `2-4,7` to the arguments of `lp`. For any other
print path, hand over the bytes of [`ExtractAsync`](document-structure.md#extract-pages) instead of
the save. That PDF has just the pages you name, but it shows every layer, also one the source hides,
and has no password, so delete the file afterwards as the example does. To print without annotations,
render the pages with `IncludeAnnotations = ContentInclusion.Never`. Form fields have [a setting of
their own](rendering.md#annotations-and-form-fields).

This is the second way in code. `paper` is the printable area in points, and `printPage` draws a
picture on the next sheet of your framework's print document:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/OpeningAndSaving.cs#print-pictures)]

A page larger than the paper is drawn at the paper's size, so a poster costs no more memory than a
letter. A Letter page at 300 dpi still takes 34 MB, which is why it holds one at a time. The pictures show
the layers that are on for the screen: a watermark meant only for paper is missing, and one meant only
for the screen is there.

For a print button inside the PDF itself, see
[Handle web links, alerts and printing](actions.md#handle-web-links-alerts-and-printing).

## Close

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/OpeningAndSaving.cs#close)]

Closing a document ends its event streams and makes the capabilities you took for it stop
working. Closing it a second time does nothing. Closing every document leaves the viewer running, ready
for the next open. Disposing the
viewer closes everything and shuts the engine down.

Unsaved edits are gone when a document closes, and the viewer doesn't ask.
