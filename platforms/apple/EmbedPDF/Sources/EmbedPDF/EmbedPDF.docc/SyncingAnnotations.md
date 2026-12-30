# Syncing annotations

Exchange annotation edits between people who have the same PDF open.

The viewer turns each edit into a change you can send as text, and applies the changes that arrive.
Moving the text is your app's job: there's no transport here, no server, and no storage.

Sync is off until you choose an order, and a document's order is fixed when it opens.

| | Client order | Server order |
|---|---|---|
| Open with | `sync: .client` | `sync: .server` |
| Who decides | Each copy orders its own edits | Your server accepts or refuses each edit |
| You send | Each ``SyncChange``, once | Each ``SyncSubmission``, until it's answered |
| Survives a restart | What you save in the PDF or its layer | Unanswered edits too, with a ``SyncStorage`` |

Set the order when you open, on a viewer that knows who its user is:

```swift
let viewer = try PDFViewer(
  ViewerConfigBuilder().interaction().annotation()
    .identity(SyncIdentity(userId: "u_381", displayName: "Dana Smith")))
try await viewer.start()
let document = try await viewer.open(data, sync: .client)
```

Without an identity, the changes a copy sends carry no author and no user id. The annotations then belong to nobody, and a
rule such as `annotations:update:self` can't match them later. Give the viewer its ``ViewerConfigBuilder/scope(_:)``
there too: "Permissions and limits" below has what sync needs.

Start with client order. Server order can refuse an edit, and the price is a server that keeps every
row and answers every submission.

``PDFViewer/sync(for:)`` answers a document's order as a ``DocumentSync``. When you know it already,
``PDFViewer/clientSync(for:)`` and ``PDFViewer/serverSync(for:)`` return the type without asking, and a
call that belongs to the other order throws ``PDFError/Code/wrongSyncOrder``.

## Exchange changes in client order

Pass a document's ``ClientDocumentSync``, the text arriving from other copies, and a function that
sends:

@Snippet(path: "EmbedPDF/Snippets/SyncingAnnotations/ExchangeChanges")

An undo and a redo on this device are changes too, like a create, an edit or a delete. The stream from
``ClientDocumentSync/observeChanges()`` keeps every change until you read it, and finishes when the document closes, so
read it to its end for the last ones. The close doesn't wait for a send you started from it. Wait for your own sends
before you close, or use ``ClientDocumentSync/observeSends()`` as "Connect every document" below does.

A change whose send failed isn't sent again. When you're back online, subscribe again, then send the
others a ``ClientDocumentSync/snapshot()``. In the other order, an edit made between the two reaches
nobody.

Every copy has to start from the same bytes, and from the same saved layer or none. A change of another file or layer
throws ``PDFError/Code/otherVersion``. A completed signature makes another file too: sync starts over on the
signed one, and records from before it are refused the same way.

Changes you apply arrive on ``AnnotationCapability/events`` like local ones, aren't sent on, and can't
be undone here. An edit made here raises its event once. In server order an answer that accepts it as sent raises none, and
one that refuses or corrects it does, since the annotation changes. The events don't say where a change came from. To tell people that someone else changed a comment, use
what `apply` returns, where `annotations` is the document's ``AnnotationCapability``:

```swift
let result = try await sync.apply(change, author: author)
for record in result.applied {
  // A deleted annotation has no reference any more.
  guard !record.deleted, let key = record.key, let ref = try await sync.refOf(key),
    let info = try await annotations.get(ref)
  else { continue }
  print("\(author.identity.displayName ?? "Someone") changed a comment by \(info.author ?? "someone")")
}
```

### Bring a late copy up to date

A copy that joins later applies a snapshot first:

@Snippet(path: "EmbedPDF/Snippets/SyncingAnnotations/SaveAndLoadASnapshot")

Subscribe the joining copy to incoming changes before you ask for the snapshot, and hold them until
it's applied. A change the snapshot already contains does nothing the second time.

The same text is a way to store a session: keep it, and apply it after the next open of the same
file, before any live change. Keep it whole. A deleted annotation stays in it as a record, and that
record is what stops an old copy from bringing the annotation back.

Changes and snapshots carry stamp pictures and attached files inside the text, as base64, so one can be many megabytes.

Your server can keep the shared copy without opening the PDF. Store one row for each record's `key`, replace it
when a newer record comes (in its JSON, a higher `rev.n`, or the same `n` and a `rev.session` that sorts later),
and keep deletions as rows. A copy that joins gets all the rows as one ``SyncSnapshot``.

### Check whose change it is

> Important: `apply(_:origin:)` trusts what it's given and checks nobody's rights. Use it only for
> changes your own server already checked.

For a change or a snapshot that is one person's, pass their ``SyncAuthor``. Take it from your app's
authenticated session for the sender, never from the records, which can claim to be from anyone.

@Snippet(path: "EmbedPDF/Snippets/SyncingAnnotations/ApplyOnePersonsChange")

The author isn't optional, so a lookup that found nobody doesn't compile until you decide what it
means.

If an edit can reach a copy before the annotation it edits, open each person's document with an
`annotationNamePrefix` of their own, such as `alice:`, and pass the same value as the `namePrefix`
where you apply their changes. No prefix may start with another's. When the two values differ, a new
annotation waits for an owner that may never arrive.

Without prefixes an early change is applied as it comes. An edit of Alice's note that arrives before the note makes its sender the
owner, and Alice's own note is then left out as older. An early delete keeps the note from ever showing. A server
that passes changes on in the order it received them avoids all this without prefixes. With
prefixes the early change waits, and it's checked when the note arrives: the call that brings the note then reports
the refusal in `dropped`, though somebody else sent it. A snapshot doesn't hold a change that waits like that, so keep the changes you receive
and apply them again after you load one.

A reply that arrives before its note is simpler. It waits, with or without prefixes, a snapshot keeps it, and it shows once
the note comes. Deleting a note doesn't lose the replies that wait for it or that others made: they come back when the
deletion is undone.

### Read what became of each record

`apply` returns a ``SyncApplyResult``, and only `dropped` needs your attention:

| Member | The record |
|---|---|
| `applied` | Was written |
| `superseded` | Is as old as what the document has, or older |
| `waiting` | Needs an annotation that hasn't arrived, such as a reply's parent. It's applied when that comes |
| `keptAside` | Is for an annotation with a local edit your server hasn't answered |
| `dropped` | Was left out, with a `reason` |

``SyncDropReason`` is `.permissionDenied` or `.protectedDocument` when the author may not make the
edit, `.unsupportedKind` for a form field or a kind the engine doesn't write, and `.invalidRevision`,
`.invalidKey`, `.invalidLink` or `.invalidOwner` for a record that's malformed. Don't send those again.
`.waitingFull` is the exception: too many of this author's records are waiting, so send it again once their parents
have arrived. Each author can have as much waiting as one message holds ("Permissions and limits" below), and one who
reaches that doesn't hold up the others.

Read every entry before you send anything again. One result can hold a `.waitingFull` beside a refusal of an earlier
record, and a retry doesn't repeat that refusal. A ``SyncDrop`` has the `record`, the `reason` and the `authorId`:
the user id the record was applied as, which isn't always the author of this call. It's `nil` for a record you applied without an author.

Records name annotations by ``SyncKey``. ``ClientDocumentSync/keyOf(_:)`` and
``ClientDocumentSync/refOf(_:)`` translate to and from this document's ``AnnotationRef``. `refOf` returns `nil` for an
annotation this copy doesn't show, such as a deleted one or one that waits. A key has no text form of its own, so make one
for a log. The record of a deletion has a key too:

```swift
for drop in result.dropped {
  let id =
    switch drop.record.key {
    case .named(let page, let name): "\(page.pageObjectNumber)/\(name)"
    case .base(let ref): "from the file: \(ref)"
    case nil: "no key"
    }
  print("left out \(id): \(drop.reason)")
}
```

## Let a server order the edits

In server order each local edit shows at once, and waits as a submission until your server answers.

@Snippet(path: "EmbedPDF/Snippets/SyncingAnnotations/AnswerPendingEdits")

If `submit` throws, the submission keeps waiting. Run the function again when the connection is back:
a retry sends the same id and the same change, even after later edits. Run it then even if nobody edited since. Run only one
at a time for each document, and cancel its task before you close the document.

The answer decides every key in the submission exactly once. The row the server now holds goes in
`records`, and a key it has no row for goes in `none`. To accept an edit, answer with its record
under a revision of your own, as step 5 below says. To refuse it, answer with the row you already had, and the annotation
goes back to that. With its key in `none`, a new annotation disappears, and one that came with the file goes back to how
the file has it, also after a deletion. Other people's rows arrive through
`ServerDocumentSync.apply(_:origin:)`, which has no author because the server already decided.

This receives those rows:

@Snippet(path: "EmbedPDF/Snippets/SyncingAnnotations/ReceiveServerRows")

A copy that joins loads every row first, and then what the server accepted after that, in order. Move your place in the
stream on only once `apply` has succeeded. A row in `keptAside` needs nothing from you: the engine uses it once the edit
that waits is answered. ``ServerDocumentSync/snapshot()`` holds the rows the server accepted, without the edits still in
``ServerDocumentSync/pending()``.

While submissions wait, a page edit or a signing throws ``PDFError/Code/pendingSubmissions``. Closing
doesn't wait for them, and without a storage they're gone.

### What your server has to do

The server is yours to write, and the package has nothing to run on it. The web version of EmbedPDF has a helper that
decides a submission, `reconcileSyncChange` from `@embedpdf/engine-core/validation`. It reads and writes the same text
without opening the PDF. We recommend it, though it costs you a Node service. [Its server
guide](https://www.embedpdf.com/docs/engine/annotations/sync#on-your-server) shows a whole handler around it. In any
language, the server needs some facts about the file before the first edit. Collect them once, when you add the document,
by opening it with sync:

- its `base`, from ``ServerDocumentSync/snapshot()``, and the page references, from ``PDFViewer/pages(of:)``
- for each annotation in the file: its key, from ``ServerDocumentSync/keyOf(_:)``, who it belongs to, and for a reply or
  a popup the key of its parent
- what its signatures forbid, from ``SignatureCapability/protection()``
- the PDF's own permission flags. No call here returns them, so read those with a PDF library on the server

The first submission is judged by that `base`, no rows, and the annotations that came with the file. After that, load only
the rows a change needs: those of its keys and of their parents, the old one and the new one.

Handle each submission in one transaction, one at a time per document:

1. Take the sender from their login, never from the records, also on a retry.
2. Look the `submissionId` up under the document and its `base`. If the same person sent the same text before, return
   the answer you saved. Refuse the id with any other text or sender.
3. Refuse a change whose `base` isn't the file you hold, or that names a page the file doesn't have. Report one that
   can never be valid, such as a reply to itself or a file that doesn't match its id, as an error too, and not as an
   answer that puts the old row back.
4. Decide each record: do this person's scope, the PDF's own permissions and its signatures allow the change? Judge an
   edit or a deletion by the owner in the row you hold, or in the file, never by the one in the record you were sent.
   Refuse a record that puts an annotation, new or old, in a group this person may not set, or takes its group away.
   Their own group is always allowed. Refuse a reply whose parent you don't know, and decide linked records, such as a
   note and its popup, together. The viewers apply your rows without asking.
5. Number what you accept. In the record's JSON, set `rev.n` to one more than in the row it replaces, or to 1 for a new
   one, and leave `rev.session` alone. Then write who it belongs to, as the table below says. Change nothing else, and
   store rows by their `key`, deletions included.
6. Save the rows and the answer together. Send the accepted rows to the other copies after that, with all the files they
   name. The answer itself may leave out files the sender just sent, but not any other that its rows name.

Keep a saved answer for as long as a device might retry, which can be weeks when people work offline. Nothing limits how
many annotations a document gathers. If you want a limit, check it in the same transaction, before you save the rows.

What step 5 writes in a record's `data`:

| Member | New annotation | Edit |
|---|---|---|
| `userId`, `createdBy` | The sender's user id | As in the row you hold, or in the file |
| `author` | The sender's display name | As in the row you hold, or in the file |
| `groupId` | The one in the record. If it has none, the sender's group, or `null` | The one in the record. If it has none, as in the row you hold, or in the file |
| `modifiedBy` | The sender's user id | The sender's user id |
| `importedBy` | `null` | `null` |

A deletion has an `owner` instead of `data`, with exactly `author`, `userId`, `createdBy` and `groupId`. Copy it from the
row you hold or the file, or fill in the sender when you know no such annotation. An edit that brings a deleted annotation
back finds its owner there.

> Important: Don't pass an accepted record on with the number it came with. When two people edited the same version, both
> records have the same number, and the viewers settle it by session. About half the time they show the edit you
> accepted first, while your server holds the other, with no error.

The helper also says why it refused a record:

| Reason | What happened |
|---|---|
| `permission-denied` | The sender's scope doesn't allow it |
| `protected-document` | A signature in the document forbids changing annotations |
| `name-prefix` | A new annotation's name doesn't start with the sender's prefix |
| `missing-parent` | It's a reply or a popup whose parent neither the server nor the change has |
| `linked-refusal` | It was decided together with a refused record, such as a note and its popup |

An answer has no place for the reason, so the app sees only that the annotation went back. If people should know why, send
it beside the answer. The rest of the same change can still be accepted. For testing a server in another language, there
are [JSON examples](https://github.com/embedpdf/embed-pdf-viewer/tree/main/packages/engine/core/fixtures/sync) of
submissions with the results they should give.

### Keep unanswered edits across restarts

Pass a ``SyncStorage`` of your own as `syncStorage` when you open. The open restores what's stored
before it returns, and each edit finishes only once it's stored. The slot belongs to one file and one
user, so the viewer needs an ``ViewerConfigBuilder/identity(_:)`` whose `userId` isn't blank.

To let people work offline, keep the PDF itself on the device too, and its layer if you open one. The slot holds only
annotation edits, and opens again only over those exact bytes.

> Warning: Don't overwrite that PDF with a saved one. A saved copy with any change in it is another file, so the edits
> still waiting in the slot would be neither restored nor sent. Save what the slot doesn't hold, such as a filled-in
> field or a new title, as a separate file, and keep the original at least until every submission is answered.

Signing gives the slot back, since the signed file is another one: ``SyncRecovery/status()`` then reads `.reopen`. Save the
signed file and open it before anyone goes on, because edits made until then aren't stored. The slot of the unsigned file
stays in your storage until you delete it.

A slot that went missing looks like a first open, so nobody notices that unsent edits are gone. When your app
knows there should be one, return `SyncStorageOptions(requireExisting: true)` from the storage's
``SyncStorage/options``. The open then throws ``PDFError/Code/missingCheckpoint``.

> Important: The slot can hold sensitive text, deleted content and attached files, long after they've left the
> page. Keep it readable by the signed-in user only. When that user loses access, keep it until they have access
> again or agree to delete it, because edits your server never saw are in it too. To delete a slot, close the document
> first, and delete only the `generation` you looked at, in case something newer was stored since.

An open reads the whole slot into memory and keeps the viewer's engine busy meanwhile, so other documents in that viewer
wait. Open one with a large slot in a viewer of its own.

You implement two protocols. ``SyncStorage/acquire(_:)`` reserves the slot, and returns `nil` when
another writer holds it. The ``SyncStorageSession`` it returns has three methods:

- ``SyncStorageSession/load()`` returns the stored checkpoint, or `nil` for an empty slot. Never
  return `nil` for one you failed to read: throw.
- ``SyncStorageSession/commit(_:)`` compares the slot's version and generation with `version` and
  `expected`, which is `nil` for an empty slot. A batch without `changes` claims the slot, whoever
  owned it before. For one with `changes`, the owner must match too. Then store all of the batch or
  none of it.
- ``SyncStorageSession/release()`` gives the slot back. It isn't async, so don't block in it. Refuse a `commit` that
  arrives after it.

What `commit` returns decides whether the edit stands:

| Return | When |
|---|---|
| `.stored` | The batch is in the slot, now or from an earlier try with the same `generation` and owner |
| `.stale` | Another version, generation or owner holds the slot |
| `.aborted` | You know nothing was written |
| Throw | You can't tell |

Keep every list in the order you got it, because it decides which annotation is drawn on top. An entry for a
key you have replaces the row in its place. An entry whose `record` is `nil` removes the row, and the same key
added again goes last. A deletion isn't such an entry: its record is a row like any other, and keeps its
place. Store `json` and `changeJson` unchanged. The viewer cancels the task of a call it gives up on.
``SyncStorageOptions`` sets how long it waits:

| Option | Limits | Default |
|---|---|---|
| `storageTimeoutMs` | Each call of yours | 30 seconds |
| `workerTimeoutMs` | Each write, restore or recovery copy | 120 seconds |
| `retryDecisionTimeoutMs` | How long a failed edit waits for ``SyncRecovery/retry()`` | 5 minutes |

An edit that runs past `workerTimeoutMs` throws, and may have reached the PDF all the same. Close the document, open it
again and look before you repeat the edit.

The package has no test suite for a storage. Test yours for what loses edits: a second `acquire` of a slot in use
returns `nil`, a `commit` with an old generation, or one with `changes` from another owner, returns `.stale` and
changes nothing, and the same `commit` twice returns `.stored`. Then kill the app after several edits. `acquire` has to
work again, and `load()` has to return the slot with every batch you answered `.stored` for applied in order,
not only the last: a batch holds just what changed.

When the storage stops an open, the code says why:

| Code | What to do |
|---|---|
| ``PDFError/Code/storageBusy`` | Close the document's other window, or wait for it |
| ``PDFError/Code/storageUnavailable``, ``PDFError/Code/storageTimeout``, ``PDFError/Code/restoreTimeout`` | Try again |
| ``PDFError/Code/missingCheckpoint`` | You set `requireExisting` and there's no slot. If the PDF was replaced, open the original: its slot has the edits. Otherwise open without it to start empty |
| ``PDFError/Code/invalidCheckpoint`` | The stored data is damaged. Keep it for support, then remove it |
| ``PDFError/Code/invalidInput`` | A newer version of the package wrote the stored data, the identity has no user id, or a limit above is out of range. Read `detail`. For a newer version, keep the data and update the app |
| ``PDFError/Code/permissionDenied`` | It belongs to another user. Use a slot for each user |
| ``PDFError/Code/otherVersion`` | It belongs to another file. Use a slot for each file |
| ``PDFError/Code/staleCheckpoint`` | Another writer took the slot. Open again |

A locked PDF opens without its storage, so there these come from
``PDFViewer/unlock(_:password:)``.

### Recover from a storage failure

A failed store is retried once on its own. If that fails too, the edit is refused, and every later
engine call on the document throws ``PDFError/Code/recoveryRequired``, reads and
``PDFViewer/save(_:mode:)`` included. Only closing the document and ``ServerDocumentSync/recovery()``
still work.

To give the user a chance first, listen to ``SyncRecovery/failures()`` before they edit. The failed
edit then waits for your ``SyncRecovery/retry()``:

@Snippet(path: "EmbedPDF/Snippets/SyncingAnnotations/RecoverAFailedStore")

While `canRetry` in the ``SyncRecoveryStatus`` is `true`, `retry()` can still store the edit, also after it was refused,
until the document closes. Offer the copy before you close: the slot holds only annotations, so a form value, a title or
any other edit of this session is lost without it. ``SyncRecovery/downloadCopy()`` needs `doc.download`, and throws
``PDFError/Code/noRecoveryCopy`` when `canDownloadCopy` is `false`.

A `.stale` commit can't be retried. It refuses the edit at once and `failures()` stays silent.

## Connect every document

Instead of wiring each document after it opens, give the viewer a ``SyncConnect`` with
``ViewerConfigBuilder/sync(_:connect:)``. It runs before the document's plugins exist, so no edit can
come before it.

@Snippet(path: "EmbedPDF/Snippets/SyncingAnnotations/ConnectEveryDocument")

The document stays loading until the closure returns. Wait only for the setup: one that waits for the
open to finish never does. A throw fails the open with ``PDFError/Code/operationFailed``.

On a client-order document, the close waits for each ``SyncSend`` you haven't answered with
``SyncSend/sent()`` or ``SyncSend/failed(_:)``. The whole close has 10 seconds, your ``SyncCleanup``
included. A server-order close doesn't wait for what you're sending.

Pass `sync: .off` to an open to leave that document out. One you open in the other order isn't
connected either, and nothing reports it, so wire that one yourself.

## When a message is in a newer format

Changes, answers and snapshots say which version of the format they're in. When another copy or your server writes a
newer one than this package reads, ``DocumentSync/parseChange(_:)``, ``DocumentSync/parseAnswer(_:)`` and
``DocumentSync/parseSnapshot(_:)`` throw ``PDFError/Code/invalidInput``, with a `detail` such as "sync change: unsupported
version 2". Nothing was applied, and an edit whose answer you couldn't read goes on waiting.

Don't skip the message. Stop applying, keep your place in the stream, log `detail` and ask the user to update the app.
After the update, read on from there. The cost is that a damaged message stops the stream too: it has the same code, and
only `detail`, whose wording can change, tells them apart. To spare people the stop, update every app before anything
sends the newer format.

This is about the parse. When `apply` throws the same code, it could read the message but not write what's in it: see
the warning below.

## What isn't synced, and what pauses it

Only annotations are exchanged. Form fields and their values aren't, and neither is the stacking order
of annotations. Two changes to annotations don't arrive as you made them, and nothing reports it:

- A link that runs a script or another action loses the action on the other copies once it's moved or
  edited.
- Deleting an annotation of a kind the package doesn't support, such as a watermark, isn't sent.

> Warning: Changes to some annotations can't be applied. Edit, lock or move one, and applying the change or a
> snapshot that holds it throws ``PDFError/Code/invalidInput``. Nothing in that snapshot is applied. They're rare and
> come from other software, and hold a value the engine wouldn't accept in a new annotation. Examples are a text box
> whose PDF names no font, a highlight, underline, squiggly or strikeout without its lines, ink without strokes, a
> polygon or polyline with too few points, and a negative border width. For the text box, `detail` has `fontFamily`,
> and an edit that sets its `contents` works, as does locking it after that. For a border, set a valid `strokeWidth`.
> Leave the others alone, or delete them: a deletion applies, even after such an edit.

Adding, deleting, restoring, reordering or rotating pages pauses the exchange, and so do flattening
and applying redactions. Undo doesn't lift the pause. Editing goes on, but `apply` and `snapshot()`
throw ``PDFError/Code/needsNewBase`` until you save the document, share the new file and open it again.
Filling in a form doesn't pause anything.

With a ``SyncStorage`` the pause also gives the slot back: ``SyncRecovery/status()`` reads
`.reopen`, and what the user changes from then on isn't stored until you open the new file.

> Important: An open ``ClientDocumentSync/observeChanges()`` stream doesn't end or throw when the
> exchange pauses. It stays open and gives nothing more. Watch for `.pagesChanged` on
> ``PDFViewer/documentEvents`` and `.applied` on ``RedactionCapability/events``, then call
> ``ClientDocumentSync/snapshot()`` to see whether it throws.

## Permissions and limits

Sending, which is `observeChanges()`, `observeSends()`, `snapshot()` and `pending()`, needs
`doc.annotate.read` and `doc.download`. Receiving, `apply` and `answer`, needs `doc.annotate.modify` and
`doc.annotate.import`. So a viewer that may only read can't show other people's edits as they arrive.
`keyOf(_:)` and `refOf(_:)` need `doc.annotate.read`. In server order every annotation edit needs all four, and so does an
open with a ``SyncStorage``: a person with less can't annotate there at all.
<doc:Permissions> has the scopes.

One change or snapshot holds up to 10,000 records, 2,000 images and files, 16 MB of JSON and 50 MB
in all. ``DocumentSync/splitSnapshot(_:)`` cuts a snapshot into parts within those, each of which
applies on its own; send them in order. It doesn't know your transport's limit. A document in server
order holds up to 1,000 unanswered submissions or 50 MB, and refuses the next edit with
``PDFError/Code/pendingFull`` until the server answers some.