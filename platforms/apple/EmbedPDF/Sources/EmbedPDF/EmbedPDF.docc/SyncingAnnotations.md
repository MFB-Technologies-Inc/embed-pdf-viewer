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

Start with client order. Server order can refuse an edit, and the price is a server that keeps every
row and answers every submission.

``PDFViewer/sync(for:)`` answers a document's order as a ``DocumentSync``. When you know it already,
``PDFViewer/clientSync(for:)`` and ``PDFViewer/serverSync(for:)`` return the type without asking, and a
call that belongs to the other order throws ``PDFError/Code/wrongSyncOrder``.

## Exchange changes in client order

Pass a document's ``ClientDocumentSync``, the text arriving from other copies, and a function that
sends:

@Snippet(path: "EmbedPDF/Snippets/SyncingAnnotations/ExchangeChanges")

A change whose send failed isn't sent again. When you're back online, subscribe again, then send the
others a ``ClientDocumentSync/snapshot()``. In the other order, an edit made between the two reaches
nobody.

Every copy has to start from the same bytes. A change of another file throws
``PDFError/Code/otherVersion``. A completed signature makes another file too: sync starts over on the
signed one, and records from before it are refused the same way.

Changes you apply arrive on ``AnnotationCapability/events`` like local ones, aren't sent on, and can't
be undone here.

### Bring a late copy up to date

A copy that joins later applies a snapshot first:

@Snippet(path: "EmbedPDF/Snippets/SyncingAnnotations/SaveAndLoadASnapshot")

Subscribe the joining copy to incoming changes before you ask for the snapshot, and hold them until
it's applied. A change the snapshot already contains does nothing the second time.

The same text is a way to store a session: keep it, and apply it after the next open of the same
file, before any live change. Keep it whole. A deleted annotation stays in it as a record, and that
record is what stops an old copy from bringing the annotation back.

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
owner, and Alice's own note is then left out as older. An early delete keeps the note from ever showing. With
prefixes the early change waits, and it's checked when the note arrives: the call that brings the note then reports
the refusal in `dropped`, though somebody else sent it. A snapshot doesn't hold a change that waits like that, so keep the changes you receive
and apply them again after you load one.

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
`.waitingFull` is the exception: too many records are waiting, so send it again once their parents
have arrived.

Read every entry before you send anything again. One result can hold a `.waitingFull` beside a refusal of an earlier
record, and a retry doesn't repeat that refusal. A ``SyncDrop`` has the `record` and the `reason`, but not who sent it.
Don't assume it was the author of this call: match the record's key with the changes you received.

Records name annotations by ``SyncKey``. ``ClientDocumentSync/keyOf(_:)`` and
``ClientDocumentSync/refOf(_:)`` translate to and from this document's ``AnnotationRef``.

## Let a server order the edits

In server order each local edit shows at once, and waits as a submission until your server answers.

@Snippet(path: "EmbedPDF/Snippets/SyncingAnnotations/AnswerPendingEdits")

If `submit` throws, the submission keeps waiting. Run the function again when the connection is back:
a retry sends the same id and the same change, even after later edits.

The answer decides every key in the submission exactly once. The row the server now holds goes in
`records`, and a key it has no row for goes in `none`. To accept an edit, answer with the records
you were sent. To refuse it, answer with the row you already had, and the annotation goes back to
that. Other people's rows arrive through `ServerDocumentSync.apply(_:origin:)`, which has no author
because the server already decided.

The package has nothing to run on that server. The web version of EmbedPDF ships a helper for one
written in JavaScript, and its [sync guide](https://www.embedpdf.com/docs/engine/annotations/sync)
describes the rules a server follows.

While submissions wait, a page edit or a signing throws ``PDFError/Code/pendingSubmissions``. Closing
doesn't wait for them, and without a storage they're gone.

### Keep unanswered edits across restarts

Pass a ``SyncStorage`` of your own as `syncStorage` when you open. The open restores what's stored
before it returns, and each edit finishes only once it's stored. The slot belongs to one file and one
user, so the viewer needs an ``ViewerConfigBuilder/identity(_:)`` whose `userId` isn't blank.

> Important: The slot can hold sensitive text, deleted content and attached files, long after they've left the
> page. Keep it readable by the signed-in user only. When that user loses access, keep it until they have access
> again or agree to delete it, because edits your server never saw are in it too.

You implement two protocols. ``SyncStorage/acquire(_:)`` reserves the slot, and returns `nil` when
another writer holds it. The ``SyncStorageSession`` it returns has three methods:

- ``SyncStorageSession/load()`` returns the stored checkpoint, or `nil` for an empty slot. Never
  return `nil` for one you failed to read: throw.
- ``SyncStorageSession/commit(_:)`` compares the slot's version and generation with `version` and
  `expected`, which is `nil` for an empty slot. A batch without `changes` claims the slot, whoever
  owned it before. For one with `changes`, the owner must match too. Then store all of the batch or
  none of it.
- ``SyncStorageSession/release()`` gives the slot back. It isn't async, so don't block in it.

What `commit` returns decides whether the edit stands:

| Return | When |
|---|---|
| `.stored` | The batch is in the slot, now or from an earlier try with the same `generation` and owner |
| `.stale` | Another version, generation or owner holds the slot |
| `.aborted` | You know nothing was written |
| Throw | You can't tell |

Keep every list in the order you got it, and store `json` and `changeJson` unchanged. The viewer
cancels the task of a call it gives up on. ``SyncStorageOptions`` sets how long it waits:

| Option | Limits | Default |
|---|---|---|
| `storageTimeoutMs` | Each call of yours | 30 seconds |
| `workerTimeoutMs` | Each write, restore or recovery copy | 120 seconds |
| `retryDecisionTimeoutMs` | How long a failed edit waits for ``SyncRecovery/retry()`` | 5 minutes |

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
| ``PDFError/Code/missingCheckpoint`` | You set `requireExisting` and there's no slot. Open without it to start empty |
| ``PDFError/Code/invalidCheckpoint`` | The stored data is damaged. Keep it for support, then remove it |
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
<doc:Permissions> has the scopes.

One change or snapshot holds up to 10,000 records, 2,000 images and files, 16 MB of JSON and 50 MB
in all. ``DocumentSync/splitSnapshot(_:)`` cuts a snapshot into parts within those, each of which
applies on its own; send them in order. It doesn't know your transport's limit. A document in server
order holds up to 1,000 unanswered submissions or 50 MB, and refuses the next edit with
``PDFError/Code/pendingFull`` until the server answers some.