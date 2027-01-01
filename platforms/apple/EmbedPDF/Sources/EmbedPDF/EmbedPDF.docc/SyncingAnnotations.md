# Syncing annotations

Exchange annotation edits between people who have the same PDF open.

The viewer turns each edit into a change you can send as text, and applies the changes that arrive.
Moving the text is your app's job: you supply the transport, server and storage.

Use client order for a live review or to save and reload one person's changes. Choose server
order when your server decides which edits to accept, or for offline work with storage. Sync is
off by default. The order is fixed when the document opens.

> Warning: If two people edit the same annotation before seeing each other's changes, only one
> whole version wins. A move can erase a text edit, or an edit can undo a deletion. Even the
> last edit in time can lose without an error. Use server order to decide which version wins,
> and tell the losing reviewer. Edits to separate annotations don't compete for the same key.

| | Client order | Server order |
|---|---|---|
| Open with | `sync: .client` | `sync: .server` |
| Who decides | Each copy orders its own edits | Your server accepts or refuses each edit |
| You send | Each ``SyncChange`` | Each ``SyncSubmission``, until it's answered |
| Survives a restart | To rejoin, apply a saved snapshot to the original PDF and layer | Unanswered edits too, with a ``SyncStorage`` |

If you set a connector on the viewer, omit `sync:` when opening. An explicit order silently
bypasses the connector even when the orders match. For a manual connection, set the order
when you open, on a viewer that knows who its user is:

```swift
let viewer = try PDFViewer(
  ViewerConfigBuilder().interaction().annotation()
    .identity(SyncIdentity(userId: "u_381", displayName: "Dana Smith")))
try await viewer.start()
let document = try await viewer.open(data, sync: .client)
```

An open can return a locked document. Unlock it before starting a manual exchange. A viewer
connector runs during a successful unlock. Closing a document that remains locked needs no
sender or snapshot.

Without an identity, new annotations have no user ID. A rule such as `annotations:update:self`
can't match any annotation without one, including one imported without an owner.
Use ``ViewerConfigBuilder/scope(_:)`` to set the rights in “Permissions and limits” below.

``PDFViewer/sync(for:)`` answers a document's order as a ``DocumentSync``. When you know it already,
``PDFViewer/clientSync(for:)`` and ``PDFViewer/serverSync(for:)`` return the type without asking, and a
call that belongs to the other order throws ``PDFError/Code/wrongSyncOrder``.

## Exchange changes in client order

Use the same PDF bytes and the same saved layer or none on every copy. A local save that
changes either hash leaves you with a different base if you reopen that copy. Keep the originals
and apply a snapshot to them to rejoin. A different base throws ``PDFError/Code/otherVersion``.
After signing, start a new exchange on the signed file.

Pass the document's ``ClientDocumentSync`` and a stream that buffers changes your server
has checked. Await `exchange` before enabling edits so
``ClientDocumentSync/observeChanges()`` is already listening. While sync is active, it buffers each local
annotation change, including undo and redo. Monitor both tasks while editing. If either fails or the incoming
stream ends unexpectedly, pause editing and reconnect with a full trusted snapshot.

@Snippet(path: "EmbedPDF/Snippets/SyncingAnnotations/ExchangeChanges")

### Close a synced document

> Warning: A successful save can leave out a refused edit. From the start of editing, track
> the writes you expect and listen for `.writeFailed` on ``AnnotationCapability/events``.
> Give each wait a deadline. If it expires, keep the document open. Let any operation
> still running finish and check its outcome before retrying.

1. Let the user finish drawing and pause editing. Stop delivering changes to this document.
   Keep later changes for reconnecting. Finish the incoming stream and await the receiver
   so it applies everything buffered. If it fails or you can't establish what it applied,
   keep the document open and reconcile with a trusted snapshot. Cancelling an apply
   doesn't tell you whether it wrote.
2. Await `viewer.save(document)` to finish waiting ink and typing. Keep the original PDF and layer.
   On error or cancellation, keep the document open and retry once you can save.
3. Wait for each write you expected. Use the result of an awaited write or its matching
   confirmation event. For a read-back, keep editing paused, check that `isPending(_:)` is
   `false` and check the value you expected. A new annotation can appear in `get(_:)` before
   the engine accepts it. Resolve refusals before you continue. If confirmation times out
   or is cancelled, keep the document open.
4. Store every part of the final snapshot together. Save work outside sync separately.
   If storage fails, preserve the previous copy and retry before closing.
5. Call `viewer.close(document)`. If it throws, check whether the document closed before
   waiting for the sender. If still open, resolve the error and retry close. A manual close
   ends the outgoing stream without waiting for sends.
   Await the sending task without cancelling it, then release the transport. Keep the snapshot
   until delivery is confirmed. If sending fails, use it to reconnect.

These steps use manual client order. For a connector, use “Connect every document” for steps
1 and 5. For server order, follow “Let a server order the edits” below.

### Reconnect after a break

> Warning: The viewer won't retry a failed send, and you may have missed other people's edits too.
> Subscribe in both directions before requesting the remote snapshot or a new edit can be missed.

1. Let the user finish drawing and pause editing. Stop delivery to the old receiver, finish its
   stream and await it. If it failed, establish which writes completed. Use `snapshotParts` below
   to finish waiting ink and typing, confirm outstanding writes and take a snapshot. Store every
   part together. If any step fails, keep the document open and resolve the failure before
   continuing. Stop the old sender and await it. Keep any changes whose delivery is uncertain.
2. Subscribe to outgoing changes and start buffering incoming changes. Keep the buffer separate from
   the stream that `exchange` reads. Don't start a second receiver on the document yet.
3. Send the snapshot you preserved in step 1. Get a trusted snapshot from another copy.
   Check its part count and order, apply every part and inspect every `dropped` entry. If a part
   fails, keep the buffer and reconcile before continuing.
4. Apply the buffered changes in order, checking each result. Switch to live delivery without
   leaving a gap between the buffer and the live stream. Resume editing once both directions are
   working. Client order ignores records it already has.

A manual sender normally waits for document close. During a reconnect, cancel it after storing the
snapshot in step 1. Await the cancelled task before starting its replacement. Arrange to resend
anything whose delivery you can't confirm.

Changes you apply arrive on ``AnnotationCapability/events`` like local ones, aren't sent on, and can't
be undone here. An edit made here raises its event once. In server order an answer that accepts it as sent raises none, and
one that refuses or corrects it does, since the annotation changes. The events don't say where a
change came from. To find the annotations that still exist after another person's change, use what
`apply` returns. These can include hidden notes. Here `annotations` is the document's
``AnnotationCapability``:

```swift
let result = try await sync.apply(change, author: author)
guard result.dropped.isEmpty else { throw IncompleteChange(drops: result.dropped) }
for record in result.applied {
  // Skip deletions and annotations you can no longer read.
  guard !record.deleted, let key = record.key, let ref = try await sync.refOf(key),
    try await annotations.get(ref) != nil
  else { continue }
  print("An annotation changed.")
}
```

### Bring a late copy up to date

Subscribe the joining copy to incoming changes before you ask for the snapshot. Buffer them
until you've applied all its parts. A change already in the snapshot does nothing the second time.

On the sending copy, pause editing, buffer new changes and finish any apply in progress.
Use `snapshotParts` for steps 2 and 3 of “Close a synced document”. Resume receiving after
taking the snapshot. Send the parts in order. Send the number of parts and their positions with one
snapshot ID. Check that you received every part of that snapshot exactly once before calling `load`.
A part can parse and apply successfully when another part is missing.

On the joining copy, pass the verified parts to `load` in order. If loading fails or is cancelled,
discard that partial copy or reconcile it before editing.

@Snippet(path: "EmbedPDF/Snippets/SyncingAnnotations/SaveAndLoadASnapshot")

The same text is a way to store a session: keep it, and apply it after the next open of the same
file, before any live change. Keep it whole. A deleted annotation stays in it as a record, and that
record is what stops an old copy from bringing the annotation back.

Changes and snapshots carry stamp pictures and attached files inside the text, as base64, so one can be many megabytes.

Your server can keep the shared copy without opening the PDF. Store one row per `key`, including
deletions. In client order, replace the whole row for a higher `rev.n`. Break ties with the
greater `rev.session`, comparing UTF-16 code units. Store `resources` by ID. Include exactly the
resources the rows name in each ``SyncSnapshot``. A missing or extra file makes the snapshot text
invalid (``PDFError/Code/invalidInput``).

When you delete a comment, only that comment gets a deletion record. Hide all its descendants
when showing or counting rows, but keep them. Undo can bring them back with just the parent record.

### Check whose change it is

> Important: Without an author, `apply(_:origin:)` preserves the authorship in each record and
> skips the sender's permission checks. Use it only for your own trusted storage or changes
> your server already checked. The receiving viewer still needs the rights below.

For a change or a snapshot that is one person's, pass their ``SyncAuthor``. Take it from your app's
authenticated session for the sender, never from the records, which can claim to be from anyone.

@Snippet(path: "EmbedPDF/Snippets/SyncingAnnotations/ApplyOnePersonsChange")

Inspect every returned drop as described below. The `author:` argument takes a nonoptional value.
If the lookup fails, stop before applying. Keep the authenticated message until you know the
outcome, even if you cancel the apply.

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
have arrived. Only records applied with an author count toward that author's waiting limits
(one message, as in “Permissions and limits” below). A full allowance doesn't block other authors.

Read every entry before you send anything again. One result can hold a `.waitingFull` beside a refusal of an earlier
record, and a retry doesn't repeat that refusal. A ``SyncDrop`` has the `record`, the `reason` and the `authorId`:
the user id the record was applied as, which isn't always the author of this call. It's `nil` for a record you applied without an author.

Records name annotations by ``SyncKey``. ``ClientDocumentSync/keyOf(_:)`` and
``ClientDocumentSync/refOf(_:)`` translate to and from this document's ``AnnotationRef``. `refOf` returns `nil` for a
missing, deleted or waiting annotation. For a deletion in this session, you can still pass the refs
from `.deleted` to `keyOf(_:)` to look up their keys. A key has no text form of its own, so make one
for a log. The record of a deletion has a key too:

```swift
for drop in result.dropped {
  let id =
    switch drop.record.key {
    case .named(let page, _): "named annotation on page object \(page.pageObjectNumber)"
    case .base(let ref): "from the file: \(ref)"
    case nil: "no key"
    }
  print("left out \(id): \(drop.reason)")
}
```

## Let a server order the edits

In server order each local edit shows at once and waits as a submission until your server answers.

> Warning: Closing doesn't wait for answers. A server snapshot omits pending submissions.
> Follow step 1 of “Close a synced document” for `receiveRows`. Keep the request channel open
> so `submit` can return an answer independently of that stream. Cancel and await the live
> sender. The sample lets its current drain finish. Resolve any failure before continuing.
>
> Follow steps 2 and 3 to confirm local writes. Without ``SyncStorage``, call `drain` once and
> check that `pending()` is empty. On failure or an uncertain answer, keep the document open,
> reread the queue and retry. With storage, check for `.active` or follow “Recover from a
> storage failure”. Keep the original PDF, layer and checkpoint. Only now take a final snapshot,
> save other work and close as in steps 4 and 5. There's no sender left to await. Release
> the transport only once the document has closed.

@Snippet(path: "EmbedPDF/Snippets/SyncingAnnotations/AnswerPendingEdits")

Run one sender per document. If `submit` throws, the submission stays in the queue. Restart
the sender after reconnecting. Reread `pending()` after any interruption, even if nobody edited
since. Work in queue order. Never rebuild a retry from the current annotation. A `.settled`
answer removes the submission even when the server refused the edit. An `.ignored` answer matched
nothing waiting under its ID.

The answer decides every key in the submission exactly once. The row the server now holds goes in
`records`, and a key it has no row for goes in `none`. To accept an edit, answer with its record
under a revision of your own, as step 5 below says. To refuse it, answer with the row you already had, and the annotation
goes back to that. With its key in `none`, a new annotation disappears, and one that came with the file goes back to how
the file has it, also after a deletion. Other people's rows arrive through
`ServerDocumentSync.apply(_:origin:)`, which has no author because the server already decided.

This example assumes the initial snapshot fits in one message. For a larger snapshot, load all
parts at the same stream position. Apply them in order and check every result before following
later changes.

@Snippet(path: "EmbedPDF/Snippets/SyncingAnnotations/ReceiveServerRows")

A joining copy loads every row, then follows the server's accepted changes in order. Advance your
position only after `apply` returns and you've handled every drop. The engine keeps a row in
`keptAside` until the outstanding local edit is answered. ``ServerDocumentSync/snapshot()`` holds the rows the server accepted, without the edits still in
``ServerDocumentSync/pending()``.

Settle submissions before editing pages, signing or applying redactions. A change to the base
with edits waiting throws ``PDFError/Code/pendingSubmissions``.

### What your server has to do

You supply the server. The [server guide](https://www.embedpdf.com/docs/engine/annotations/sync#on-your-server)
shows a handler using `reconcileSyncChange` from `@embedpdf/engine-core/validation`. It needs a
Node service and can decide submissions without opening the PDF. Collect these facts once when
you add the document, by opening it with sync:

- its `base`, from ``ServerDocumentSync/snapshot()``, and the page references, from ``PDFViewer/pages(of:)``
- for each annotation in the file: its key, from ``ServerDocumentSync/keyOf(_:)``, who it belongs to, and for a reply or
  a popup the key of its parent
- what its signatures forbid, from ``SignatureCapability/protection()``
- the PDF's permissions. In a separate viewer configured with `.scope(["pdf.permissions"])`, use
  ``PDFViewer/allows(_:in:)`` with the document, for example `.annotateModify`. With signature
  protection enabled the answers also reflect signature restrictions. If you need the raw flags
  separately, read them on the server. <doc:Permissions> maps the flags to permissions.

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
> records have the same number, and the viewers settle it by session. They can show the first edit while your
> server holds the second, with no error.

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

Pass your ``SyncStorage`` as `syncStorage` in server order. Each slot belongs to one user and one
base. Set ``ViewerConfigBuilder/identity(_:)`` with a nonblank `userId`. Restoration finishes before
an unlocked open returns. A local annotation edit waits for its checkpoint to be stored.

> Warning: Save work outside the slot, such as filled forms, separately while you can. If an
> edit's commit returns `.stale`, you lose that edit and any other unstored work. The edit fails
> immediately, without a retry or a notice on `failures()`. Watch for thrown errors and for
> `.writeFailed` on drawn edits. There's no recovery copy. `downloadCopy()` throws `noRecoveryCopy`.
> Close and reopen the original.

@Snippet(path: "EmbedPDF/Snippets/SyncingAnnotations/OpenWithStorage")

To let people work offline, keep the PDF itself on the device too, and its layer if you open one. The slot holds only
annotation edits, and opens again only over those exact bytes.

> Warning: Don't overwrite that PDF with a saved one. A saved copy with any change in it is another file, so the edits
> still waiting in the slot would be neither restored nor sent. The saved file can open without
> an error and show those same edits on the page. Save what the slot doesn't hold, such as a filled-in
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
| `workerTimeoutMs` | Each write, restore, unlock password check or recovery copy | 120 seconds |
| `retryDecisionTimeoutMs` | How long a failed edit waits for ``SyncRecovery/retry()`` | 5 minutes |

The timeouts are in milliseconds. Set each from 1 through 2,147,483,647 or leave it `nil`
for the default. An edit past `workerTimeoutMs` throws but can still reach the PDF. Check
recovery before closing. Reopen and look before repeating the edit.

The [file-backed example](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/blob/965f248faa0d779518a5da8cca9e3930102e6f5f/platforms/apple/EmbedPDF/Tests/EmbedPDFTests/SyncStorageTests.swift)
is test code. The package doesn't ship a storage implementation. Check that a second `acquire`
on a busy slot returns `nil`. A commit with an old generation or changes from another owner
must return `.stale` without writing. The same commit twice should return `.stored` both times.
Kill the app after several edits and acquire the slot again. Each batch contains only what
changed, so check that `load()` reflects every batch you acknowledged, in order.

When storage stops an open, use the error code to decide what to do:

| Code | What to do |
|---|---|
| ``PDFError/Code/storageBusy`` | Close the document's other window, or wait for it |
| ``PDFError/Code/storageUnavailable``, ``PDFError/Code/storageTimeout`` | Check for a thrown storage error, an aborted claim or a slow call. Fix the storage and reopen |
| ``PDFError/Code/restoreTimeout`` | Increase `workerTimeoutMs` for a slow restore and reopen |
| ``PDFError/Code/missingCheckpoint`` | You set `requireExisting` and there's no slot. If the PDF was replaced, open the original: its slot has the edits. Otherwise open without it to start empty |
| ``PDFError/Code/invalidCheckpoint`` | Preserve the slot for diagnosis. A malformed annotation record can also fail validation. See “What isn't synced, and what pauses it” below |
| ``PDFError/Code/invalidInput`` | A newer version of the package wrote the stored data, the identity has no user id, or a limit above is out of range. Read `detail`. For a newer version, keep the data and update the app |
| ``PDFError/Code/permissionDenied`` | Check the user and the four sync permissions. An enforced signature restriction on annotations blocks storage even for an empty slot. Open without storage to read the PDF |
| ``PDFError/Code/otherVersion`` | It belongs to another file. Use a slot for each file |
| ``PDFError/Code/staleCheckpoint`` | Another writer took the slot. Open again |

A locked PDF defers storage restoration until
``PDFViewer/unlock(_:password:)``. If restoring storage fails during unlock, the document refuses
further work. Close it and open it again before retrying.

### Recover from a storage failure

For an aborted or uncertain commit, the viewer retries the same batch once. If that fails too,
the edit can wait for your decision. Without a listener, on timeout or after a failed manual
retry, the document needs reopening. Normal engine calls, including ``PDFViewer/save(_:mode:)``,
throw ``PDFError/Code/recoveryRequired``. Use ``ServerDocumentSync/recovery()`` before closing.

Await `watchStorage` before enabling edits so ``SyncRecovery/failures()`` is listening.
Keep the listener running through the last write. Monitor its task and await it after closing.
If it fails or you cancel it during recovery, stop editing and check `status()` before closing.

@Snippet(path: "EmbedPDF/Snippets/SyncingAnnotations/RecoverAFailedStore")

Read ``SyncRecoveryStatus`` again after a retry. While `canRetry` is true,
`retry()` stores the same batch without repeating the edit. Success during `.failed` resumes the
edit. In `.reopen` a late success only saves the batch. You still have to close and reopen.

Before closing, check `canDownloadCopy`. When the engine committed an edit but storing its
checkpoint failed, ``SyncRecovery/downloadCopy()`` gives you the local PDF with that edit,
unsaved form values and metadata. The edit can be in the copy even if it disappeared from
the viewer. Save the copy separately. Keep the original PDF and checkpoint for sync.
Downloading doesn't send the edit or repair storage. A stale commit or worker failure
leaves no recovery copy.
`downloadCopy()` needs `doc.download` and throws ``PDFError/Code/noRecoveryCopy`` when no copy is available.

## Connect every document

Give the viewer a ``SyncConnect`` with
``ViewerConfigBuilder/sync(_:connect:)``. It runs before the document's plugins exist, so no edit can
come before it.

> Warning: Leave `sync:` out of the open to use this connector. An explicit `.client` or
> `.server` selects manual setup, even for the viewer's own order. Nothing reports the omission.
> Pass `sync: .off` to opt out, for example when the user lacks `doc.annotate.read` or
> `doc.download`. Otherwise the sample's subscription can fail every open with `operationFailed`
> without naming the missing permission.

Choose the shared room by authenticated review ID, `base.sha256` and `base.layerSha256`. Distinguish
an absent layer from a saved layer. Register each subscription under a viewer ID and its document
ID. Two viewers can both open `doc-1`. Keep each receiver and its close state separate. If setup
fails after joining, leave that subscription yourself.

> Warning: A failed send ends the viewer's wait for that change. If the queue fails during
> close, reconnect from the saved snapshot.

In step 1 of “Close a synced document”, call `finishIncoming()`, await the tracked receiver
and check for a recorded failure. Reconcile a disconnect from a trusted snapshot. If enqueue
failed, secure the unsent changes in step 4 before allowing close. In step 5, call
`viewer.close(document)` with the sender running. The viewer invokes cleanup. Don't wait
for the sender or leave the room first.

@Snippet(path: "EmbedPDF/Snippets/SyncingAnnotations/ConnectEveryDocument")

The document stays loading until the closure returns. Wait only for the setup: one that waits for the
open to finish never does. A throw fails the open with ``PDFError/Code/operationFailed``.

On a client-order document, the close waits for each ``SyncSend`` you haven't answered with
``SyncSend/sent()`` or ``SyncSend/failed(_:)``. The viewer shares a
10-second deadline between finishing edits, waiting for outstanding sends and waiting for
cleanup. Once that deadline expires, closing can continue while cleanup is still running.
Keep the final snapshot until delivery is confirmed. The report on
``PDFViewer/observeReportedErrors()`` tells you the send failed without its underlying cause.
In server order, keep the transport open until cleanup runs. Close doesn't wait for your sends.

## When a message is in a newer format

Changes, answers and snapshots currently use format version 1. When another copy or your server writes a
newer one than this package reads, ``DocumentSync/parseChange(_:)``, ``DocumentSync/parseAnswer(_:)`` and
``DocumentSync/parseSnapshot(_:)`` throw ``PDFError/Code/invalidInput``, with a `detail` such as "sync change: unsupported
version 2". Nothing was applied, and an edit whose answer you couldn't read goes on waiting.

Don't skip the message. Stop applying, keep your place in the stream, record the error code
and ask the user to update the app.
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

Adding, deleting, restoring, reordering or rotating pages pauses the exchange. Applying
redactions that change the document pauses it too. Undo doesn't lift the pause. Editing goes on,
but `apply` and `snapshot()` throw ``PDFError/Code/needsNewBase``. After a page edit, save
the document, share the new file and reopen it.
After applying redactions, follow <doc:Redaction> to make the copy you share.
You can still use `keyOf(_:)` and `refOf(_:)`. Filling in a form doesn't pause anything.

With a ``SyncStorage`` the pause also gives the slot back: ``SyncRecovery/status()`` reads
`.reopen`, and what the user changes from then on isn't stored until you open the new file.

> Important: An open ``ClientDocumentSync/observeChanges()`` stream doesn't end or throw when the
> exchange pauses. It stays open and gives nothing more. Skip a move to the same position or
> setting the current rotation. Either can pause sync without a `.pagesChanged` event. Check
> ``ClientDocumentSync/snapshot()`` or its server counterpart for `needsNewBase` after each
> local page edit and on `.pagesChanged` from ``PDFViewer/documentEvents`` or `.applied`
> from ``RedactionCapability/events``.

## Permissions and limits

Sending, which is `observeChanges()`, `observeSends()`, `snapshot()` and `pending()`, needs
`doc.annotate.read` and `doc.download`. Receiving, `apply` and `answer`, needs `doc.annotate.modify` and
`doc.annotate.import`. So a viewer that may only read can't show other people's edits as they arrive.
`keyOf(_:)` and `refOf(_:)` need `doc.annotate.read`. In server order every annotation edit needs all four, and so does an
open with a ``SyncStorage``: a person with less can't annotate there at all.
<doc:Permissions> has the scopes.

Each change, snapshot or answer allows 10,000 items, 2,000 images and files combined,
16 MiB of JSON manifest and 50 MiB including resource bytes. In an answer, count `records`
and `none` together. Its envelope counts toward the manifest. When the viewer settles the
answer, resources reused from the submission count toward the limits too.
``DocumentSync/splitSnapshot(_:)`` divides a snapshot to fit those limits. Send parts in order.
Your transport can have a lower limit. Applying a large snapshot can delay other documents in
the viewer. To shorten each wait, send smaller snapshots with the same `base` and exactly the
resources each part needs.

A document in server order holds up to 1,000 unanswered submissions or 50 MiB, and refuses the next edit with
``PDFError/Code/pendingFull`` until the server answers some.
