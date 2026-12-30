# Sync annotations between copies

Exchange annotation edits between people who have the same PDF open. The viewer turns each edit
into a change you can send as text, and applies the changes that arrive. Moving the text is your
app's job: there's no transport in the packages, and no storage ships with them.

Sync covers annotations and nothing else. Form values, metadata, the outline and the stacking
order of annotations don't travel with it, and neither do page edits, which
[pause the exchange](#what-pauses-the-exchange). To move annotations once instead of keeping
copies in step, [export and import them](import-export.md).

Enable `Interaction` and `Annotation` in the [viewer options](plugins.md). Sync is off until you
choose an order, and a document's order is fixed when it opens. Give each viewer an `Identity` with
a `DisplayName` too, or the annotations people exchange have [no author](annotations.md#author).

| | Client order | Server order |
|---|---|---|
| Open with | `Sync = OpenSync.Client` | `Sync = OpenSync.Server` |
| Who decides | Each device orders its own edits | Your server accepts or refuses each edit |
| You send | Each <xref:EmbedPDF.SyncChange> once | Each <xref:EmbedPDF.SyncSubmission> until it's answered |
| Survives a restart | What you save. Only a snapshot, applied to the original PDF, [keeps the copy in the exchange](#exchange-changes-in-client-order) | Unanswered edits too, with an <xref:EmbedPDF.ISyncStorage> |

<xref:EmbedPDF.PdfViewer.GetSyncAsync*> asks the document for its order and returns a
<xref:EmbedPDF.DocumentSync>: a `Disabled`, a `Client` or a `Server`. When you already know the
order, <xref:EmbedPDF.PdfViewer.GetClientSync*> and <xref:EmbedPDF.PdfViewer.GetServerSync*> return
the type without asking. A call that belongs to the other order throws `wrong-sync-order`, and any
call on a document without sync throws `sync-disabled`. `GetRecoveryAsync` is the exception: it
returns `null` in both cases.

## Exchange changes in client order

Here `viewer` is a started <xref:EmbedPDF.PdfViewer>, `bytes` the PDF, `send` a function that sends
text over your transport, `incoming` the text from the other copies and `stop` a token you cancel
to end the exchange:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Sync.cs#client-exchange)]

The code runs until you cancel `stop`, or until `send` fails or a change can't be applied. After
the document closes, the next change that comes in throws.

The stream carries this device's own edits, an undo and a redo included, and never one that arrived
through `ApplyAsync`. So copies don't send each other's edits back, and you need no filter for
that. An edit is in the stream before its own call returns, and one made just before the close can
still be read afterwards.

A newer version of the packages can write a format this one doesn't read. `ParseChange`,
`ParseAnswer` and `ParseSnapshot` then throw `invalid-input` before anything is applied. Don't skip
the message, or this copy misses an edit for good. Keep your place in the stream, stop applying, log
the exception's `Detail` and ask the user to update the app, which then reads on from there. A
damaged message throws the same code, so it stops the stream too, and only `Detail` tells the two
apart. Update every app before your server starts to send a newer format.

A change whose `send` failed isn't sent again. Once you're connected, call
<xref:EmbedPDF.DocumentSync.Client.ObserveChangesAsync*> again, and then send the other copies a
[snapshot](#bring-a-late-copy-up-to-date) of the document, which is still open. In the other order,
an edit made between the two reaches nobody. A change that's in both does nothing the second time.

Every copy has to start from the same bytes, and from the same [layer](opening-and-saving.md#save)
or none. A change made on another file throws `other-version`. That includes your own work saved as
a PDF or a layer: a copy opened from it can't exchange with the others. To go on after a restart,
save a snapshot, open the original and [apply it](#bring-a-late-copy-up-to-date). A completed
signature makes another file too: sync starts over on the signed one, and changes from before it are
refused the same way.

> [!NOTE]
> The stream doesn't wait for your `send`, so a document can close with a change still on its way.
> When the close has to wait, use <xref:EmbedPDF.DocumentSync.Client.OnChangeAsync*> in a
> connector, as in [Connect every document](#connect-every-document).

> [!IMPORTANT]
> When two people change the same annotation before either has seen the other's change, every copy
> ends up with one of the two versions, whole. The other one is lost, also when it changed something
> else, such as the text and not the color. It can be the one made last: the version with more edits
> behind it wins, not the newer one. Deleting counts as a change too, so a deleted annotation can come
> back, and one somebody edited can disappear. The person who lost gets an ordinary `Updated`,
> `Created` or `Deleted` event and no error. If your app has to decide, use
> [server order](#let-a-server-order-the-edits).

### Read the result of an apply

`ApplyAsync` and `ApplySnapshotAsync` return a <xref:EmbedPDF.SyncApplyResult> that puts each
record in one list:

| List | What happened |
|---|---|
| `Applied` | It's in the document now. |
| `Superseded` | This copy already had it, or something newer. |
| `Waiting` | It needs an annotation that hasn't arrived, such as the note a reply belongs to. It shows by itself once that does. |
| `KeptAside` | Server order only: a local edit of the same annotation still waits for its answer. The engine uses this row by itself once that arrives. |
| `Dropped` | It was left out, with a <xref:EmbedPDF.SyncDropReason>. |

Of the drop reasons, only `WaitingFull` is worth sending again: the records waiting have reached
[their limit](#size-limits). Read every entry before you do, because the same result can hold a
refusal that a second attempt won't repeat. With [name prefixes](#check-whose-change-it-is) an entry
can be one that somebody else sent in an earlier call. `AuthorId` is the user id of the author it was
applied as, or `null` for one applied without an author. For a log or a database, make a text of the
key yourself, because <xref:EmbedPDF.SyncKey> has none. This one works for a deleted annotation too:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Sync.cs#key-text)]

`PermissionDenied` and `ProtectedDocument` come only from an apply [with an
author](#check-whose-change-it-is). The others mean the record itself is wrong. Two changes are lost
without a place in these lists: an edited link arrives without its script, and deleting an
annotation of a kind the engine doesn't model isn't sent at all.

An applied change keeps no undo step, so a user's undo never takes back somebody else's edit. It
does arrive on <xref:EmbedPDF.AnnotationCapability.ObserveEvents*> like any other, and the event
doesn't say that it came from another copy. Your own edit raises its event once, when you make it.
In server order, an answer that accepts it as sent raises none, and one that refuses or corrects it
does. To tell the user that somebody else changed a comment, use the result. Here `text` is a
change your server already checked:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Sync.cs#who-changed)]

### Bring a late copy up to date

A copy that joins later applies a snapshot first. Here `document` in `viewer` is up to date, and
`copy` in `joining` is the one that joins. The snapshot has to come from your own server or a copy
you trust, because this call checks nobody's rights.

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Sync.cs#snapshot)]

Subscribe the joining copy to incoming changes before you ask for the snapshot, and hold them until
it's applied. A snapshot has every annotation that differs from the file as opened, deleted ones
included, so a late change from before the deletion can't bring one back. An edit by someone who
hadn't seen the deletion [still can](#exchange-changes-in-client-order). The same text is a way to
save a user's work: store it, and apply it after the same file opens again. Keep a saved PDF too, as
a separate file beside the original: when somebody edited a malformed annotation, such as a highlight
without an area, the whole snapshot fails later with `invalid-input`. For a transport with a smaller
limit than [the viewer's own](#size-limits), cut the text up yourself.

The snapshot can come from your server too, which doesn't need to open the PDF for that. It keeps
one row for each record's `Key`, deletions included, and replaces a row when the new record's JSON
has a higher `rev.n`, or the same `n` and a `rev.session` that sorts later. It stores the
`Resources` by their id as well. For a copy that joins, build a <xref:EmbedPDF.SyncSnapshot> of the
file's `Base`, all the rows and exactly the files they name: one too many or too few is refused
with `invalid-input`.

### Check whose change it is

> [!IMPORTANT]
> An apply without an author, for a change or a snapshot, trusts what it's given and checks
> nobody's rights. Use it only for what your own server already checked. For a change or a snapshot
> that is one person's, pass their <xref:EmbedPDF.SyncAuthor>. Build it from your app's
> authenticated session for the sender, never from the records, which can claim to be from anyone.

With an author, the apply checks each record against that person's scope and leaves out what it
doesn't allow. Here `text` is the change that arrived:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Sync.cs#author)]

Setting `Author` to `null` throws `ArgumentNullException`, so a lookup that found nobody can't fall
through to the trusted apply. Leaving it out is the only way to get that.

If an edit can reach a copy before the annotation it edits, give each person a name prefix. Without
one, whoever sent the early edit becomes the annotation's owner on that copy, and an early delete
keeps it from ever showing there, also when its sender had no right to delete it. A server that
passes changes on in the order it got them avoids this too.

Set <xref:EmbedPDF.OpenDocumentOptions.AnnotationNamePrefix> when they open the document, to `alice:`
for example, and pass the same value as their author's `NamePrefix` where you apply their changes.
No prefix may start with another's. When the two values differ, a new annotation waits for an owner
that may never arrive.

With prefixes, an early change waits, and its sender's rights are checked when the annotation
arrives. If they fall short, the call that brought the annotation lists the early change in
`Dropped`, even when that call is a snapshot applied without an author. A snapshot doesn't hold
changes that wait this way, unlike a reply that waits for its note, so keep the ones you received
and apply them again after you load one.

## Let a server order the edits

Open the document with `Sync = OpenSync.Server`, and each local edit shows at once but waits as a
submission until your server answers it. Here `document` is that document, `submit` a function that
sends a submission's id and change and returns the server's answer as text, and `stop` a token that
ends the loop:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Sync.cs#server-order)]

If `submit`, `ParseAnswer` or `AnswerAsync` throws, the loop ends and the submission keeps waiting.
Run it again when the connection is back: a retry sends the same id and the same change, even after
later edits. Run one loop per document at a time. Before you close the document, cancel `stop` and
wait for the loop to end.

Your server answers with a <xref:EmbedPDF.SyncAnswer> for that id. It decides every key in the
submission exactly once: the row it now holds goes in `Records`, and a key it has no row for goes
in `None`. To accept an edit, answer with its record under [a revision of your
own](#what-your-server-has-to-do). To refuse it, answer with the row you already had, and the
annotation goes back to that. When the key is in `None`, a new annotation disappears from the
user's page, and one that came with the file goes back to how the file has it, also after a
deletion.

That sends one person's edits. This loop, beside it, receives what the server accepted from
everyone. The server sends accepted rows as snapshot text, with every file they name. `loadAll`
returns all the rows it has for this file, and `follow` the ones it accepted after a position, in
order. Both are your transport:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Sync.cs#receive-rows)]

A copy that joins late catches up the same way. Move your position on only after the apply has
returned, or a crash in between loses rows for good. The apply has no author because the server's
rows are the record. `SnapshotAsync` holds the rows the server confirmed, without the edits that
still wait.

While submissions wait, a page edit, a redaction or a signing throws `pending-submissions`. Closing
the document doesn't wait for them. Without storage, they're gone when it closes. With 1,000 of them
waiting, or 50 MiB with their files and images, the next edit throws `pending-full`.

### What your server has to do

The server is yours to write, and the .NET packages have no helper that decides a submission for it.
Upstream's JavaScript package has one, `reconcileSyncChange` from `@embedpdf/engine-core/validation`,
which reads and writes the same text without opening the PDF. We recommend it, though it costs you a
Node service. [Upstream's server guide] shows a whole handler around it.

In any language, the server needs some facts about the file before the first edit. Collect them
when you add the document, by opening it once with `Sync = OpenSync.Server`:

- its `Base`, from `SnapshotAsync`, and its pages, from `GetPagesAsync`;
- for each annotation in the file, its key from `KeyOfAsync`, its `author`, `userId`, `createdBy`
  and `groupId` from `FieldsJson`, and for a reply or a popup the key of the annotation it belongs
  to;
- what its signatures forbid, from <xref:EmbedPDF.SignatureCapability.GetProtectionAsync*>;
- the PDF's own permissions. No call lists them, but a viewer with the scope `["pdf.permissions"]`
  [answers `AllowsAsync` by them](permissions.md#the-pdfs-own-restrictions).

It judges the first submission by that `Base`, with no rows and no files. For a later one, it's
enough to load the rows of the keys in the change, and of the annotations they link to before and
after the edit. Nothing limits how many annotations a document collects, so if you want a limit,
check it where you store the rows.

Handle each submission in one transaction, one at a time per document:

1. Take the sender from their login, never from the records, also on a retry.
2. Look the `SubmissionId` up under the document and its `Base`. If the same person sent the same text
   before, return the answer you saved. Refuse the id with any other text or sender.
3. Refuse a change whose `Base` isn't the file you hold, or that names a page the file doesn't
   have. Report that, and a change that can never be valid, such as a reply to itself or a file
   that doesn't match its id, as an error, not as an answer.
4. Decide each record: do this person's scope, the PDF's own permissions and its signatures allow
   the change? Judge an edit or a deletion by the owner in the row you hold, or in the file, never
   by the one in the record you were sent. Refuse a record that puts an annotation, new or old, in
   a group this person may not set, or takes its group away. Their own group is always allowed.
   Refuse a reply whose parent you don't know, and a new annotation whose name doesn't start with
   the sender's [prefix](#check-whose-change-it-is) if you give people one. Decide linked records,
   such as a note and its popup, together. The rest of a submission can still be accepted when one
   record isn't. The viewers apply your rows without asking.
5. Number what you accept. In the record's JSON, set `rev.n` to one more than in the row it replaces,
   or to 1 for a new one, and leave `rev.session` alone. Then write who it belongs to. A record with
   `data` takes `importedBy` as `null`, `modifiedBy` as the sender's user id, and for a new annotation
   also `userId` and `createdBy` as that id and `author` as their display name. For an edit, take those
   three from the row you hold, or from the annotation in the file. Fill in `groupId` too:
   the sender's own group for a new annotation that names none, and the group from the row or the file
   for an edit that leaves it out. A deletion has an `owner` instead
   of `data`, with exactly `author`, `userId`, `createdBy` and `groupId`: copy it from the same place,
   or fill in the sender when you know no such annotation. An edit that brings a deleted annotation
   back finds its owner there. Change nothing else, and store rows by their `Key`, deletions included.
6. Save the rows and the answer together. Send the accepted rows to the other copies after that,
   with the files they name. The answer's `Resources` may leave out files the submission carried,
   but an older row you answer with needs all of its own. Keep the answer for as long as a device
   can still send that submission again: with an `ISyncStorage`, that can be weeks.

A <xref:EmbedPDF.SyncAnswer> has no place for a reason, so send one beside it when the user should
see why an edit was refused. `reconcileSyncChange` names five: `permission-denied`,
`protected-document`, `name-prefix`, `missing-parent` and `linked-refusal`.

Upstream keeps [JSON examples] of submissions with their expected results, for testing a server in
another language.

> [!IMPORTANT]
> Don't pass an accepted record on with the number it came with. When two people edited the same
> version, both records have the same number, and the viewers settle it by session. About half the
> time they show the edit you accepted first, while your server holds the other, with no error.

[JSON examples]: https://github.com/embedpdf/embed-pdf-viewer/tree/main/packages/engine/core/fixtures/sync
[Upstream's server guide]: https://www.embedpdf.com/docs/engine/annotations/sync#on-your-server

### Keep unanswered edits across restarts

Pass an <xref:EmbedPDF.ISyncStorage> of your own to the open. The open restores what's stored
before it returns, and from then on each edit finishes only once it's stored. Here `bytes` is the
PDF, `userId` and `displayName` the signed-in user and `storage` your storage. The caller owns the
viewer this returns. The open reads the whole slot into memory, and holds up calls on the viewer's
other documents while it restores. If those have to stay responsive, open this one in a second
viewer.

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Sync.cs#storage)]

Keep the PDF itself on the device too: the slot belongs to one exact file and its layer, and only
the same two open it again. Only annotations are stored, so save the PDF for any other change, such as
a filled-in field, but as a separate file. Keep the original until every submission is answered, and
don't overwrite it before. Another file, a saved copy included, has another slot, so it opens with no
error and the waiting edits are neither restored nor sent. A saved copy still shows them, which hides
the loss. Set `RequireExisting` when you know edits are waiting: the open then throws
`missing-checkpoint` if that file has no slot yet. The edits are still in the original's slot, and
opening the original brings them back.

You implement two interfaces. `ISyncStorage.AcquireAsync` reserves the slot for one file and one
user, and returns `null` when another writer holds it, which fails the open with `storage-busy`. The
<xref:EmbedPDF.ISyncStorageSession> it returns has three methods:

- `LoadAsync` returns the stored <xref:EmbedPDF.SyncCheckpoint>, or `null` for an empty slot.
- `CommitAsync` compares the slot's version and generation with `batch.Version` and
  `batch.Expected`, which is `null` for an empty slot. A batch without `Changes` claims the slot:
  store its `Owner` and `Generation`, whoever owned it before. For a batch with `Changes`, the
  slot's owner must match too. Then apply all of them with the new generation, or none, and return
  `Stored`. A slot that already holds `batch.Generation` from the same owner means a retry of a
  commit that worked, so return `Stored` for that too. Return `Stale` for any other mismatch, or
  `Aborted` when you know nothing was written. Throw when you can't tell.
- `Release` gives the slot back. It isn't asynchronous and runs on the viewer's own thread, so don't
  block in it. Refuse a commit that comes after it.

> [!IMPORTANT]
> What you store can be sensitive: the text of comments, attached files and pictures, and the
> content of a deleted annotation until the server has confirmed the deletion. Replies that went
> with it can stay longer. Keep each slot where only its user can read it. It can also hold the
> only copy of edits nobody else has, so don't delete it when the person signs out or loses access.
> Ask them first, and close the document before you do. Then compare the slot's `Generation` with
> the one you asked about, and keep the slot if it changed: a newer edit was stored since. The slot
> of an unsigned file stays behind once the file is signed, so delete it yourself when nothing in
> it is waiting.

Within a list, an entry with a value replaces the one with its key in place, or goes last when the
key is new. An entry with `null` removes it. Keep every list in that order, because it decides which
annotation is on top, and store `Json` and `ChangeJson` unchanged. The library's own tests include
[a storage that keeps each slot in a file], a starting point rather than a supported class: its
reservation holds within one process only. No test suite for a storage ships with the packages. Test
at least a retried commit, a stale one, a second writer, a commit after `Release`, and that every
list comes back in its order.

[a storage that keeps each slot in a file]: https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/blob/0.0.0-dotnet.13/platforms/dotnet/EmbedPDF.Viewer.Tests/SyncStorageTests.cs

The members other than `Release` run on the thread pool, and their token fires when the viewer has
given up on the call. Four optional members of `ISyncStorage` tune it:

| Member | Default | What it does |
|---|---|---|
| `StorageTimeout` | 30 seconds | The limit of each acquire, load and commit. A retry gets the same time again. |
| `WorkerTimeout` | 120 seconds | The limit of each write to the document, unlock check, restore and recovery copy. |
| `RetryDecisionTimeout` | 5 minutes | How long a failed edit waits for your retry. |
| `RequireExisting` | `false` | `true` fails the open with `missing-checkpoint` when the slot is empty, for an app that knows it shouldn't be. |

### When the open fails

A storage failure at the open throws a <xref:EmbedPDF.PdfException> with one of these codes. A PDF
that opens locked acquires its slot at <xref:EmbedPDF.PdfViewer.UnlockAsync*> instead, so there the
unlock throws them, and you close the document before you try again.

| Code | What to do |
|---|---|
| `storage-unavailable`, `storage-timeout` | Your storage threw, didn't answer in time, or answered the first commit with `Aborted`. Check it and open again. |
| `storage-busy` | Another writer holds the slot. Close that one first. |
| `missing-checkpoint` | The slot is empty and `RequireExisting` said it shouldn't be. If the PDF was replaced, open the original: its slot has the edits. |
| `restore-timeout` | The restore ran past `WorkerTimeout`. Raise it and open again. |
| `stale-checkpoint` | The slot changed between your load and the first commit. Open again. |
| `other-version` | The checkpoint belongs to another file. Check how your storage picks the slot. |
| `invalid-checkpoint` | The checkpoint can't be read, or an edited annotation in it is malformed. Keep it for diagnosis. |
| `invalid-input` | A newer version of the engine wrote the checkpoint, the viewer's `Identity` has no user id, or a limit above is out of range. Read the exception's `Detail`. |
| `permission-denied` | The checkpoint you returned belongs to another user. |

### Recover from a storage failure

A failed store is retried once on its own. If that fails too, the edit is refused, and from then on
every call that needs the document's engine throws `recovery-required`, `SaveAsync` included. The
<xref:EmbedPDF.SyncRecovery> and closing the document still work. To give the user a chance first,
observe the failures before they edit. The failed edit then waits up to `RetryDecisionTimeout` for
your `RetryAsync`.

Here `freeSomeSpace` and `keepCopy` stand for your own UI and file code:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Sync.cs#recovery)]

A waiting edit gets one retry. If it fails or comes too late, the state is `Reopen`: close the
document and open it again. Until you close it, `RetryAsync` can still store the refused edit while
`CanRetry` is `true`, so the next open has it.

Offer the user a copy before you close. The storage holds only annotations, so everything else that
isn't saved, such as form values and metadata, is gone after the reopen, whatever failed.
`DownloadCopyAsync` returns the file with all of that, and the edits that weren't stored, as a
separate PDF. It needs `doc.download`, and `CanDownloadCopy` says whether there is a copy to get.
One that takes longer than `WorkerTimeout` throws `recovery-copy-timeout`.

An edit that itself runs past `WorkerTimeout` throws `recovery-required` too, and the state becomes
`Reopen`. The change may be in the document all the same, so open it again and look before the user
repeats it.

A commit your storage answers with `Stale` can't be retried, so it refuses the edit at once and the
failure stream stays silent. There's no copy either: `DownloadCopyAsync` throws `no-recovery-copy`.
The refused edit is lost, and so is anything else you haven't stored, such as a form's changes.

## Connect every document

Instead of wiring each document after it opens, give the viewer an
<xref:EmbedPDF.ISyncConnector>. It runs for each document you open without a `Sync` in its
<xref:EmbedPDF.OpenDocumentOptions>, before the document's plugins exist, so no edit can come before
it. `IRoom` stands for your transport:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Sync.cs#connector)]

The connector gets a document id and not a viewer, so hand it the viewer once that exists. Here
`joinRoom` opens your transport's room for a file, and `userId` and `displayName` are the signed-in
user:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Sync.cs#connect)]

`ConnectAsync` runs on the thread pool. The document stays loading until it returns, so wait only
for the setup, and never for the open itself. A connector that throws fails the open with
`operation-failed`.

This connector passes on changes and nothing else. A copy that opens after others have edited misses
those edits, with no error, unless your room sends it [a
snapshot](#bring-a-late-copy-up-to-date) first.

When a client-order document closes, it waits for each `OnChangeAsync` send that hasn't finished,
then fires `connectionEnded`, then disposes the connection you returned. The whole close has 10
seconds. A send that fails isn't sent again, and the other copies need a snapshot when the
connection is back. <xref:EmbedPDF.PdfViewer.ObserveReportedErrors*> tells you that one failed, but
not why: the cause goes to the viewer's logger at the debug level, so catch it in your own send. A
server-order close doesn't wait for what you're sending, so keep the transport open until the
connection is disposed.

To leave one document out, open it with `Sync = OpenSync.Off`. Do that for a viewer without
`doc.annotate.read` and `doc.download` too, or give it no connector. This connector's calls [need
both](#permissions), so without them every open fails with `operation-failed`, and the error doesn't
mention a permission.

> [!IMPORTANT]
> A document whose open names an order, as in the first examples on this page, isn't connected, even
> when it's the viewer's own order. It exchanges nothing and reports no error. Leave `Sync` out, or
> wire that document yourself.

## What pauses the exchange

Adding, deleting, restoring, reordering or rotating pages pauses the exchange, and so does
[applying redactions](redaction.md). Undo doesn't lift the pause. The user can go on editing,
but applies and `SnapshotAsync` throw `needs-new-base` until you save the document, share the new
file, and open it again. Filling in a form doesn't pause anything.

With an `ISyncStorage`, a completed signature pauses the exchange too. Whatever caused the pause,
the storage slot is given back: the recovery's state reads `Reopen`, and what the user changes after
that isn't stored until you save the document and open the new file.

> [!IMPORTANT]
> `ObserveChangesAsync` doesn't end or throw when the exchange pauses. It stays open and gives
> nothing more. Watch for <xref:EmbedPDF.DocumentEvent.PagesChanged> on
> <xref:EmbedPDF.PdfViewer.ObserveDocumentEvents*> and <xref:EmbedPDF.RedactionEvent.Applied> on
> <xref:EmbedPDF.RedactionCapability.ObserveEvents*>, then call `SnapshotAsync` to see whether it
> throws `needs-new-base`.
>
> A page move or rotation that changes nothing, such as a thumbnail dropped where it was, pauses the
> exchange too and raises no event. Skip such calls, or call `SnapshotAsync` after every page edit
> your app makes.

## Permissions

| Calls | Permissions |
|---|---|
| `ObserveChangesAsync`, `OnChangeAsync`, `SnapshotAsync`, `PendingAsync`, `ObservePendingAsync` | `doc.annotate.read` and `doc.download` |
| `ApplyAsync`, `ApplySnapshotAsync`, `AnswerAsync` | `doc.annotate.modify` and `doc.annotate.import` |
| `KeyOfAsync`, `RefOfAsync` | `doc.annotate.read` |

`doc.annotate.modify` includes `doc.annotate.read`. Without them the calls throw
`permission-denied`, so a viewer that may only read can't take in changes.

In server order a person needs all four to edit. An open with an `ISyncStorage` throws
`permission-denied` without them, and for a document whose certification forbids annotations. So a
scope that lets people change [only their own
annotations](permissions.md#let-people-change-only-their-own-annotations) with
`annotations:...:self` entries can't use server order: the server enforces that rule instead.

These are the permissions of the viewer that applies. An author's scope is checked on top of them.
[Permissions](permissions.md) explains scopes.

## Size limits

One change, one snapshot text and one answer each hold at most 10,000 records, 2,000 files and
images, 16 MiB of record JSON and 50 MiB in all. `StringifySnapshot` throws `invalid-input` past
them, which is why the snapshot example splits first. The text holds stamp drawings and attached
files as base64, so a single attachment can make it many megabytes. `SplitSnapshot` itself throws
only when a single record with its bytes doesn't fit. The same four numbers limit the records of
one author that wait for an annotation they need.

An apply can also throw `sync-too-complex`, when one author's records pass those limits and refusing
one forces it to decide the others again, more than eight times over. Nothing of that change is
applied. Go on with the next change, and apply this one again once the annotations it waits for have
arrived, or have the sender split it into smaller ones.

Applying gets slow long before those limits: in one test, a snapshot of 1,600 records took 4.5
seconds and one of 3,200 took 22. Engine calls on other documents wait until it ends. Smaller
snapshots avoid that: the 1,600 applied 50 at a time took 3.8 seconds, and no other call waited
noticeably. `SplitSnapshot` splits only at the limits, so make them yourself: a
<xref:EmbedPDF.SyncSnapshot> each, with the same `Base`, some of the `Records` and the `Resources`
those records name.

## Match annotations to records

A <xref:EmbedPDF.SyncKey> names an annotation the same way on every copy, while an
<xref:EmbedPDF.AnnotationRef> is this copy's own. <xref:EmbedPDF.DocumentSync.KeyOfAsync*> and
<xref:EmbedPDF.DocumentSync.RefOfAsync*> convert between them, for showing who is looking at what,
for example. `KeyOfAsync` returns `null` for a ref this document never had and for a form field. A
deleted annotation keeps its key, so the refs in a `Deleted` event still convert. `RefOfAsync`
returns `null` for a key this copy doesn't show, a deleted annotation's included.
