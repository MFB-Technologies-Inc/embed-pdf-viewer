# Sync annotations between copies

Exchange annotation edits between people who have the same PDF open. The SDK turns each edit into
a change you can send as text, and applies the changes that arrive. Moving the text is your app's
job: there's no transport in the SDK, and no storage ships with it.

Enable `interaction` and `annotation` in the [viewer config](plugins.md). Sync is off until you
choose an order, and a document's order is fixed when it opens.

| | Client order | Server order |
|---|---|---|
| Open with | `sync = OpenSync.CLIENT` | `sync = OpenSync.SERVER` |
| Who decides | Each device orders its own edits | Your server accepts or refuses each edit |
| You send | Each [`SyncChange`] once | Each [`SyncSubmission`] until it's answered |
| Survives a restart | What you save in the PDF or layer | Unanswered edits too, with a [`SyncStorage`] |

Choose client order for a live review, or to save one person's changes and load them again. Choose server order for
shared documents where your server has the last word, and for work without a connection. The cost of server order is a
server that [judges each edit](#what-your-server-has-to-do).

Give the viewer an [identity](permissions.md) either way:
`ViewerConfigBuilder().identity(SyncIdentity(userId = "u_381", displayName = "Dana Smith"))`. Without one the changes
it sends name no author, and a rule such as `annotations:update:self` can't match them later.

`viewer.sync(document)` asks the document for its order and returns a [`DocumentSync`]:
`Disabled`, `Client` or `Server`. When you already know the order, `clientSync(document)` and
`serverSync(document)` return the type without asking. A call that belongs to the other order
throws `wrong-sync-order`, and every call on a document opened without sync throws `sync-disabled`.

[`SyncChange`]: https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/embedpdf/com.embedpdf/-sync-change/index.html
[`SyncKey`]: https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/embedpdf/com.embedpdf/-sync-key/index.html
[`SyncSubmission`]: https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/embedpdf/com.embedpdf/-sync-submission/index.html
[`SyncStorage`]: https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/embedpdf/com.embedpdf/-sync-storage/index.html
[`DocumentSync`]: https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/embedpdf/com.embedpdf/-document-sync/index.html

## Exchange changes in client order

In a suspend function, pass a started `viewer`, the PDF `bytes`, a `send` function for your
transport, and the `incoming` text from the other copies. The function runs until you cancel its
coroutine, or until `incoming` fails or a change can't be applied. A `send` that fails doesn't stop
it. After the document closes, the next change that comes in throws.

<!-- sample: Sync.kt#client-exchange -->
```kotlin
val document = viewer.open(bytes, name = "report.pdf", sync = OpenSync.CLIENT)
val sync = viewer.clientSync(document)
coroutineScope {
    // Subscribed before anyone edits: a change made earlier is in snapshot() only.
    launch(start = CoroutineStart.UNDISPATCHED) {
        sync.observeChanges().collect { change ->
            try {
                send(stringifySyncChange(change))
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                println("not sent: $e") // send a snapshot() once you're connected
            }
        }
    }
    // Trusts what it's given: `incoming` holds changes your own server already checked.
    incoming.collect { text -> sync.apply(parseSyncChange(text)) }
}
```

`observeChanges()` emits this copy's own edits, an undo and a redo included. What came in through `apply` isn't among
them, so copies don't echo each other and you need no filter. The flow keeps every change until you read it, and
completes after the last one when the document closes. The close doesn't wait for your `send`: only
[`sends()`](#connect-every-document) on a connected document does that.

A change whose `send` failed isn't sent again. Once you're connected, send the other copies a
`snapshot()` of the document, which is still open. If you stopped collecting `observeChanges()`,
start again before you take the snapshot. In the other order, an edit made between the two reaches
nobody. A change that's in both does nothing the second time.

You also missed what the others did in the meantime, unless your transport replays it. Start
receiving again but hold what comes in, apply a snapshot from an up-to-date copy or your server, and
then apply what you held, as for [a late copy](#bring-a-late-copy-up-to-date).

`observeChanges()` and `snapshot()` need the `doc.annotate.read` and `doc.download` permissions.
`apply` needs `doc.annotate.modify` and `doc.annotate.import`, so a viewer that may only read can't
take in changes. Without them the calls throw `permission-denied`.

Every copy has to start from the same bytes, and from the same saved layer or none. A change made on another file or
layer throws `other-version`. A completed signature makes another file too. Sync starts over on the signed one,
and changes from before it are refused the same way. With a `SyncStorage` it pauses instead, as
[What pauses the exchange](#what-pauses-the-exchange) says.

Only annotations are synced. Form fields and the drawing order of annotations stay on the copy where
they changed.

### Read what an apply did

`apply` returns a `SyncApplyResult` with every record in one of five lists:

| List | The record |
|---|---|
| `applied` | was written |
| `waiting` | needs an annotation that isn't here yet, such as the comment it answers. It's applied when that arrives. |
| `keptAside` | is for an annotation with an edit your server hasn't answered. Server order only. |
| `superseded` | was here already, or a later one was |
| `dropped` | was left out, with a `reason` |

| `reason` | What's wrong |
|---|---|
| `INVALID_REVISION`, `INVALID_KEY`, `INVALID_OWNER` | The record is malformed, or not for this file |
| `INVALID_LINK` | It answers itself, or an annotation on another page |
| `UNSUPPORTED_KIND` | A form field, or a kind the engine doesn't know |
| `PERMISSION_DENIED` | Its author may not do this |
| `PROTECTED_DOCUMENT` | It has an author, and a signature forbids changing annotations |
| `WAITING_FULL` | Too many of its author's records wait already |

At most 10,000 records wait for each writer, or 16 MiB of them, with 2,000 files and pictures and 50
MiB in all. A `WAITING_FULL` usually means that changes got lost on the way, so ask an up-to-date
copy for a snapshot, or keep the change and apply it again later. Only an `apply` with an author is held to
this, and never one in server order.

Go through all of `dropped` before you retry. One result can hold a `WAITING_FULL`, which can work later, next
to a `PERMISSION_DENIED`, which never will and which the retry may not report again. A `SyncDrop` has the
`record`, the `reason`, and the `authorId` of the `SyncAuthor` it was applied as, `null` without one. It can be a record from an earlier call that waited until now, so
take the author from there and not from this call.

In rare cases `apply` throws `sync-too-complex`, when many records from someone past those limits depend on
each other. It has applied nothing then. Go on with the next change and apply this one again later, or have
the sender split it.

### Find an annotation by its key

An `AnnotationRef` belongs to one copy. To name an annotation to the others, or to your server, use
`sync.keyOf(ref)`, and `sync.refOf(key)` to find it. Both are `null` for something that isn't
synced, and both keep working while the exchange is paused. Both need `doc.annotate.read`. `refOf` is also `null` for an
annotation that is deleted or waits, while its key goes on naming it. `keyOf` still answers for one you deleted in
this session.

No call turns a [`SyncKey`] into text. For a log, or a row's id, make one from its parts: the page and the name of a
`SyncKeyNamed`, or the ref of a `SyncKeyBase`. A record's `json` has the key too, also for a deletion.

### Bring a late copy up to date

A copy that joins later applies a snapshot first. The first two parameters are a copy that's up to
date, the last two are the one that joins. The snapshot has to come from your own server or a copy
you trust, because this call checks nobody's rights.

<!-- sample: Sync.kt#snapshot -->
```kotlin
// On a copy that's up to date: everything that differs from the file as opened.
val text = stringifySyncSnapshot(viewer.clientSync(document).snapshot())

// On the copy that joins, opened from the same bytes:
joining.clientSync(copy).apply(parseSyncSnapshot(text))
```

Subscribe the joining copy to incoming changes before you ask for the snapshot, and hold them until
it's applied. A change the snapshot already contains does nothing the second time: `apply` lists it
under `superseded`. `stringifySyncSnapshot` throws for a snapshot past the SDK's own limits, such
as 50 MiB in all or 10,000 records. The text holds the pictures of stamps and the attached files, so it can be large, and
`parseSyncSnapshot` checks each one. `splitSyncSnapshot` cuts a snapshot into parts within the limits:

<!-- sample: Sync.kt#split -->
```kotlin
val parts: List<String> = splitSyncSnapshot(source.snapshot()).map(::stringifySyncSnapshot)
// Store or send all of them together. On the other copy, in the same order:
for (part in parts) target.apply(parseSyncSnapshot(part))
```

It doesn't know your transport's limit, so split the text yourself for a smaller one.

Your server can keep the shared copy without opening the PDF. Store one row for each record's `key`, deletions
included, and replace it when a newer record comes: in the record's JSON, a higher `rev.n`, or the same `n` and a
`rev.session` that sorts later. Store the files in `resources` too, by their id: a snapshot must carry every file
its records name and no other, or it's refused with `invalid-input`. Hand all the rows to a copy that joins as one snapshot, to apply before the live
changes.

### Restore a saved snapshot

A snapshot also brings a document back after a restart, so you can keep edits without saving the
PDF. Store the text from `stringifySyncSnapshot`, and apply it after the next open:

<!-- sample: Sync.kt#restore-snapshot -->
```kotlin
// The same bytes the snapshot was made from, not a file saved since.
val document = viewer.open(bytes, name = "report.pdf", sync = OpenSync.CLIENT)
val saved = withContext(Dispatchers.IO) { file.readText() }
val result = viewer.clientSync(document).apply(parseSyncSnapshot(saved))
println("${result.applied.size} restored")
// Now collect the changes that come in.
```

It has the deleted annotations too, as deletions, so they don't come back. If you save the PDF and
open the saved file, the old snapshot throws `other-version`: start a new one.

### Check whose change it is

An odd annotation from another app can make a snapshot unusable once someone edits it: a text box that
names no font, or a highlight without `quadPoints`, for example. The edit reports nothing, and `apply` then
throws `invalid-input` for the whole snapshot. Before you rely on a stored one, apply it to a second copy
of the file, and keep the last one that worked.

> Important: `apply` without an author, for a change or a snapshot, trusts what it's given and
> checks nobody's rights. Use it only for what your own server already checked. For a change or a
> snapshot that is one person's, pass their [`SyncAuthor`]. Build it from your app's authenticated session for the sender, never from the
> records, which can claim to be from anyone.

With an author, `apply` checks each record against that person's `scope` and leaves out what it
doesn't allow. The result lists those under `dropped`, each with its reason.

<!-- sample: Sync.kt#author -->
```kotlin
// userId, displayName and scope come from your authenticated session for the sender.
val author = SyncAuthor(
    identity = SyncIdentity(userId = userId, displayName = displayName),
    scope = scope,
    // The annotationNamePrefix this person opened the document with.
    namePrefix = "$userId:",
)
val result = viewer.clientSync(document).apply(parseSyncChange(text), author)
for (drop in result.dropped) println("left out ${drop.record.key}: ${drop.reason}")
```

The author parameter takes no `null`, so a lookup that found nobody can't fall through to the
trusted call.

If an edit can reach a copy before the annotation it edits, give each person a name prefix. Pass it
as `annotationNamePrefix` when they open the document, such as `alice:`, and pass the same value as
their author's `namePrefix` where you apply their changes. No prefix may start with another's. When
the two values differ, a new annotation waits for an owner that may never arrive. You don't need prefixes when one server
passes the changes on in the order it got them. They're for copies that exchange changes with no server in between.

Without prefixes, `apply` can't tell whose annotation an early edit is for. If Bob may change only his own
notes, and his edit of Alice's note arrives before the note does, the note becomes Bob's, with his name on it. If
he deleted it, it never shows, and Alice's own change comes back under `superseded`.

With prefixes, the early change is listed under `waiting` and checked when the annotation arrives. The call that
brings the annotation then lists a refused one under `dropped`, as `PERMISSION_DENIED`, also when that call has no
author. Such a change isn't in `snapshot()`. Keep the changes you receive, and apply them again after you
load a snapshot.

A reply that arrives before its comment is simpler: it waits with or without prefixes, and `snapshot()` keeps it. Deleting a
comment while replies to it wait doesn't lose them. Undoing the deletion brings them all back.

[`SyncAuthor`]: https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/embedpdf/com.embedpdf/-sync-author/index.html

## Let a server order the edits

Open the document with `sync = OpenSync.SERVER`, and each local edit shows at once but waits as a
submission until your server answers it. Pass the started `viewer`, that `document`, and a `submit`
function that sends one change and returns the server's answer as text.

<!-- sample: Sync.kt#server-order -->
```kotlin
val sync = viewer.serverSync(document)
// Hints once at the start when an edit already waits, then after each local edit.
sync.pendingFlow.collect {
    for (submission in sync.pending()) {
        val answer = submit(submission.submissionId, stringifySyncChange(submission.change))
        val outcome = sync.answer(parseSyncAnswer(answer))
        // IGNORED: nothing waited under that id, as when an answer arrives twice.
        if (outcome == SyncAnswerOutcome.IGNORED) println("already answered: ${submission.submissionId}")
    }
}
```

If `submit` throws, the collection ends and the submission keeps waiting. Run the function again
when the connection is back: a retry sends the same id and the same change, even after later edits.
That sends your edits only. This receives what the server accepted, from everyone:

<!-- sample: Sync.kt#receive-rows -->
```kotlin
/** Rows your server accepted, as snapshot text, and their place in the document's stream. */
class ServerRows(val position: Int, val text: String)

/**
 * Loads every row the server has, then applies what it accepts after that. `follow` is your transport: the
 * rows accepted after a position, in order. Run it beside the function that sends.
 */
suspend fun receiveRows(
    sync: DocumentSync.Server,
    load: suspend () -> ServerRows,
    follow: (position: Int) -> Flow<ServerRows>,
) {
    val start = load()
    sync.apply(parseSyncSnapshot(start.text))
    var position = start.position
    while (true) {
        try {
            follow(position).collect { rows ->
                sync.apply(parseSyncSnapshot(rows.text))
                position = rows.position // only now: rows that failed to apply are read again
            }
        } catch (e: IOException) {
            println("the connection broke: $e")
        }
        delay(2_000)
    }
}
```

A copy that joins loads every row the server has, then what it accepted after that, in order. Move your place in the
stream on only after `apply` returned, so a failed or cancelled one is read again. A record in `keptAside` needs
nothing from you: the engine uses it when the answer to the user's own edit arrives. `snapshot()` holds only the rows
the server accepted, not the edits still in `pending()`, so it's no backup of unsent work. A [`SyncStorage`] is.

Run one sending loop per document at a time: end the old one before you start it again after a failure, or two loops send
the same submissions. Stop both functions before you close the document.

Your own edit raises its event once. An answer that accepts it as sent raises none, while a refusal or a corrected
record does, because the annotation changes.

Your server answers with a [`SyncAnswer`] for that `submissionId`. It decides every key in the
submission exactly once: the row it now holds goes in `records`, and a key it has no row for goes in
`none`. To accept an edit, answer with its record under [a revision number of your
own](#what-your-server-has-to-do). To refuse it, answer with the row you already had, and the
annotation goes back to that. With its key in `none`, a new annotation disappears from the user's page, and one that
came with the file goes back to how the file has it, also after a deletion. Rows from other people's edits arrive through
`apply`, which has no author here because the server's rows are the record.

At most 1,000 submissions can wait, or 50 MiB of them with their files and pictures. The next edit
then throws `pending-full`, so tell the user they're offline before that.

`pending()` needs `doc.annotate.read` and `doc.download`. `answer` needs `doc.annotate.modify` and
`doc.annotate.import`. Every edit needs all four. Without one of them, creating, changing or deleting an
annotation throws `permission-denied` in a document opened with `OpenSync.SERVER`, also for a user who may
edit it otherwise.

> Note: While submissions wait, a page edit, a signing or applying redactions throws
> `pending-submissions`. Closing the
> document doesn't wait for them either. Without storage, they're gone when it closes.

### What your server has to do

The package has nothing to run on that server. The web version of EmbedPDF has a helper for one written
in JavaScript, `reconcileSyncChange`, and its [sync guide] shows a whole handler around it. For a server
in another language, the npm package `@embedpdf/engine-core` holds examples as JSON in `fixtures/sync`,
most of them an input with the expected result, and one a list of answers that must be refused.

Whatever it's written in, your server needs some facts about the file before the first edit. Collect them once, when
you add the document, by opening it with `OpenSync.SERVER`:

- its `base`, from `snapshot()`, and the page refs, from `viewer.pages(document)`
- for each annotation in the file its key, from `keyOf(ref)`, who it belongs to, and for a reply or a popup the key of
  its parent
- what its signatures forbid, from `viewer.signatures(document).protection()`
- the PDF's own permissions. No call returns them, but a viewer whose scope is `listOf("pdf.permissions")` answers
  `viewer.allows(permission, document)` by them, for a signed PDF within what the signatures allow

The first submission is judged by that `base`, no rows and no files.

Then, for each submission, your server:

1. Works out who sent it from your own login, on a retry too. The records can claim to be from anyone.
2. Looks for an answer it saved under that `submissionId`, for this document and file. If the sender and the
   body are the same as before, it returns that answer unchanged. If either differs, it refuses.
3. Refuses a change whose `base` isn't the file it holds, or that names a page the file doesn't have. A change that can
   never be valid, such as a reply to itself or a file that doesn't match its hash, gets an error too, and not a
   `SyncAnswer` that refuses it.
4. Decides each record: do the sender's scope, the PDF's own permissions and its signatures allow the
   change? It judges an edit or a deletion by the owner in the row it holds, or in the file, never by the
   one in the record it was sent. It refuses a record that puts an annotation, new or old, in a group the
   sender may not set, or takes its group away. The sender's own group is always allowed.
5. Numbers what it accepts. In the record's JSON, it sets `rev.n` to one more than in the row it replaces,
   or to 1 for a new one, and leaves `rev.session` alone.
6. Writes who the accepted record belongs to, and changes nothing else in it. The fields are below.
7. Saves the accepted rows by their `key`, deletions included, and the answer in one transaction, handling
   one submission at a time for each document. Otherwise a crash can leave rows without an answer, and two
   people can both win.
8. After that commit, sends the accepted rows to the other devices with the files they name, in the order it
   accepted them. The devices apply them without checking anyone's rights.

What step 6 writes depends on the record:

| Accepted record | What to write |
|---|---|
| A new annotation | In `data`: `userId`, `createdBy` and `modifiedBy` as the sender's user id, `author` as their display name, and `importedBy` as `null`. `groupId` as the group the record names, or else the sender's own group, or `null` without one. |
| An edit | In `data`: `modifiedBy` as the sender's user id and `importedBy` as `null`. Take `userId`, `createdBy` and `author` from the row you hold, or from the annotation in the file, and `groupId` too when the record names no group. |
| A deletion, which has no `data` | An `owner` with exactly `author`, `userId`, `createdBy` and `groupId`, copied from the same place. When you know no such annotation, fill in the sender's. |

An edit that brings a deleted annotation back finds its owner in the deletion's `owner`.

> Important: Don't pass an accepted record on with the number it came with. When two people edited the same
> version, both records have the same number, and the devices settle it by session. About half the time they
> show the edit you accepted first, while your server holds the other, with no error.

It doesn't have to load every row for that: those of the keys in the submission and of their parents will do, by the old
links and the new ones. Keep a saved answer as long as a device might still retry, which can be weeks when people work
offline.

A row you refuse with can name files the sender doesn't have. Put those in the answer's `resources`. The ones
the submission brought itself can stay out.

These are the reasons the web helper has for refusing a record, so your server needs a check for each:

| Reason | What happened |
|---|---|
| `permission-denied` | The sender's scope doesn't allow it |
| `protected-document` | A signature in the document forbids changing annotations |
| `name-prefix` | A new annotation's name doesn't start with the sender's prefix |
| `missing-parent` | It's a reply or a popup, and neither the server nor the change has its parent |
| `linked-refusal` | It belongs with a record that was refused, such as a popup with its note |

The rest of the submission can still be accepted. An answer has no place for the reason, so tell the
sender why yourself. Nothing limits how many annotations a document collects either: check a limit of
your own in that same transaction.

[sync guide]: https://www.embedpdf.com/docs/engine/annotations/sync
[`SyncAnswer`]: https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/embedpdf/com.embedpdf/-sync-answer/index.html

### Keep unanswered edits across restarts

Pass a [`SyncStorage`] of your own to `open`. The open restores what's stored before it returns, and
from then on each edit finishes only once it's stored. This function takes the PDF `bytes`, the
signed-in `userId` and your `storage`. The caller owns the viewer it returns.

<!-- sample: Sync.kt#storage -->
```kotlin
val viewer = PdfViewer(
    ViewerConfigBuilder()
        .interaction()
        .annotation()
        // The storage slot belongs to this user, so a blank or missing userId fails the open.
        .identity(SyncIdentity(userId = userId)),
)
try {
    viewer.start()
    // Restores the stored edits before it returns, or at unlock for a locked PDF.
    viewer.open(bytes, name = "report.pdf", sync = OpenSync.SERVER, syncStorage = storage)
} catch (e: Throwable) {
    viewer.close() // nobody else holds it yet
    throw e
}
return viewer
```

To work offline, keep the PDF itself on the device too. The slot holds annotation edits only, and it belongs
to one exact file, and to its layer if you opened one: the edits come back only when the same user opens the
same bytes again. Any other change, such as a filled-in field, isn't in the slot. Save it as a separate file,
and keep the original until every submission is answered. If you overwrite the original, the edits still
waiting are neither restored nor sent.

Storage is only for people who may edit. An open with it fails for a user without the sync permissions, and
for a PDF whose signature forbids changing annotations, even when nothing is stored. `viewer.unlock` throws
`permission-denied` for a wrong password too. A wrong password given to `open` doesn't throw: the document
opens `LOCKED`.

What you store holds the text of comments, the files and pictures in the edits, and what the user deleted.
Protect it like the PDF itself, keep a slot for each signed-in user, and don't throw a slot away without
asking that user: its edits may exist nowhere else. To throw one away, close the document first, and delete the slot only
if it still has the `generation` you showed them, in case something newer was stored since.

An open reads the whole slot into memory and keeps the viewer's other documents waiting while it restores, so open a
document with a large slot in a viewer of its own.

You implement two interfaces. `SyncStorage.acquire(scope)` reserves the slot for one file and one
user, and returns `null` when another writer holds it, which fails the open with `storage-busy`. The
[`SyncStorageSession`] it returns has three methods:

- `load()` returns the stored checkpoint, or `null` for an empty slot.
- `commit(batch)` compares the slot's version and generation with `batch.version` and
  `batch.expected`, which is `null` for an empty slot. A batch without `changes` claims the slot:
  store its `owner` and `generation`, whoever owned it before. For a batch with `changes`, the
  slot's owner must match too. Then apply all of them with the new generation, or none, and return
  `STORED`. A slot that already holds `batch.generation` from the same owner means a retry of a
  commit that worked, so return `STORED` for that too. Return `STALE` for any other mismatch, or
  `ABORTED` when you know nothing was written. Throw when you can't tell whether it was.
- `release()` gives the slot back. It isn't a suspend function and runs on the viewer's thread, so
  don't block in it. Refuse a `commit` that arrives after it, because another writer may hold the slot by then.

The order of the rows decides which annotation is drawn on top. An update replaces the row in its place, an entry whose
`record` is `null` removes the row, and the same key added again goes last. A deletion isn't such an entry: its
record is a row like any other and keeps its place.

A PDF that opens locked is the exception. `viewer.unlock` acquires its slot and restores its edits,
so a storage failure such as `storage-busy` comes from that call. Close the document after one,
because it refuses every other call.

`acquire`, `load` and `commit` run on `Dispatchers.Default`, so switch to `Dispatchers.IO` for file
work. The viewer cancels a call it has given up on. Keep every list in the order you got it, and
store `json` and `changeJson` unchanged. The SDK's own tests include [a storage that keeps each slot
in a file], which is a starting point and not a supported class. The package has no test suite for a
storage of your own. Test at least a commit that's repeated, one with an old generation, a crash halfway, and
two writers at once.

`syncStorageOptions` on `open` changes the time limits, in milliseconds:

| `SyncStorageOptions` | Default | Limits |
|---|---|---|
| `storageTimeoutMs` | 30 seconds | each call to your storage |
| `workerTimeoutMs` | 2 minutes | each write, restore or recovery copy in the engine |
| `retryDecisionTimeoutMs` | 5 minutes | how long a failed edit waits for your `retry()` |
| `requireExisting` | `false` | not a time: `true` fails the open when the slot is empty |

An edit that runs past `workerTimeoutMs` throws `recovery-required` and may have reached the document all the same.
Don't repeat it before you've closed the document, opened it again and looked.

An open, or the unlock, that can't use the storage throws one of these:

| Code | Why | What to do |
|---|---|---|
| `permission-denied` | The user lacks `doc.annotate.read`, `doc.download`, `doc.annotate.modify` or `doc.annotate.import`, or a signature forbids changing annotations | Open again without `syncStorage`, to read only. To let the user edit, grant all four or open without `OpenSync.SERVER` |
| `storage-busy` | Another writer holds the slot | Close the document in the other window or process |
| `storage-unavailable` | Your storage threw, or answered the claim with `ABORTED` | Fix the cause and open again |
| `storage-timeout` | Your storage was too slow | Try again, or raise `storageTimeoutMs` |
| `restore-timeout` | The restore was too slow | Try again, or raise `workerTimeoutMs` |
| `missing-checkpoint` | The slot is empty, with `requireExisting` | If the PDF was replaced, open the original: its slot still has the edits. Otherwise they're gone from this device, so open without it. |
| `invalid-checkpoint` | What's stored can't be read | Keep the slot for diagnosis, and open with an empty one |
| `invalid-input` | A newer version of the SDK wrote what's stored, when `detail` says `unsupported version` | Keep the slot, and ask the user to update the app |
| `other-version` | `load()` returned what was stored for another file | Return only what's in the slot of the `scope` you were given |
| `stale-checkpoint` | Somebody else claimed the slot during the open | Open again |

[`SyncStorageSession`]: https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/embedpdf/com.embedpdf/-sync-storage-session/index.html
[a storage that keeps each slot in a file]: https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/blob/0.0.0-android.15/platforms/android/embedpdf/embedpdf/src/test/kotlin/com/embedpdf/SyncStorageSupport.kt

### Recover from a storage failure

A failed store is retried once on its own. If that fails too, the edit is refused, and from then on
the document's engine calls throw `recovery-required`, reads and `viewer.save` included. Only
`recovery()` and closing the document still work. To give the user a chance first, collect
`failureFlow` before they edit. The failed edit then waits up to 5 minutes for your `retry()`.

`freeSomeSpace` and `keepCopy` stand for your own UI and file code.

<!-- sample: Sync.kt#recovery -->
```kotlin
// null for a document opened without storage.
val recovery = viewer.serverSync(document).recovery() ?: return
// Collect before editing: the failed edit then waits for retry() instead of being refused.
recovery.failureFlow.collect {
    freeSomeSpace()
    try {
        recovery.retry()
    } catch (e: PdfException) {
        println("not stored: ${e.code}")
    }
    // Also after a retry that worked: one that came too late stores the edit but doesn't resume.
    val status = recovery.status()
    if (status.state == SyncRecoveryState.REOPEN) {
        println("close the document and open it again")
        if (status.canDownloadCopy) keepCopy(recovery.downloadCopy())
    }
}
```

A waiting edit gets one `retry()`. If it fails, or comes after those 5 minutes, `status().state` is
`REOPEN`: close the document and open it again. A commit your storage answers with `STALE` can't be
retried, so it refuses the edit at once and `failureFlow` stays silent. That edit is lost: reopening
gives you what the slot holds.

While `status().canRetry` is `true`, `retry()` can still store the edit, also after it was refused, until the document
closes. When it's `false`, `retry()` throws `no-storage-retry`. Offer the copy before you close: the slot holds only
annotations, so form values, a title and the other edits of this session are lost without it.

After any other failed store, `downloadCopy()` returns the file
with the edits that weren't stored, as a separate PDF, and needs `doc.download`. After a `STALE` it
throws `no-recovery-copy`, so check `canDownloadCopy` first. One that takes longer than `workerTimeoutMs` throws
`recovery-copy-timeout`.

## Connect every document

Instead of wiring each document after it opens, give the viewer a [`SyncConnect`]. It runs for each
document opened in the viewer's order, before the document's plugins exist, so no edit can come
before it. `joinRoom` stands for
your transport.

<!-- sample: Sync.kt#connect -->
```kotlin
val config = ViewerConfigBuilder().interaction().annotation().sync(SyncOrder.CLIENT) { connection ->
    val sync = connection.sync as DocumentSync.Client
    // The document id is this viewer's own. The file's hash is the same on every copy.
    val room = joinRoom(sync.snapshot().base.sha256)
    // Not this coroutine's scope: the open waits for everything started in it.
    val work = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    work.launch(start = CoroutineStart.UNDISPATCHED) {
        sync.sends().collect { send ->
            try {
                room.send(stringifySyncChange(send.change))
                send.sent()
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                send.failed(e) // arrives on observeReportedErrors()
            }
        }
    }
    work.launch {
        try {
            room.incoming.collect { text ->
                // Outside the inner try: skipping a text this version can't read would lose its edits.
                val change = parseSyncChange(text)
                try {
                    sync.apply(change)
                } catch (e: PdfException) {
                    println("a change wasn't applied: ${e.code}")
                }
            }
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            println("the room stopped: $e") // reconnect here, but not after `invalid-input`
        }
    }
    SyncCleanup {
        work.cancel()
        room.leave()
    }
}
val viewer = PdfViewer(config)
```

A document opened after the others started has missed their edits. Unless your room replays them, bring it
up to date first, as in [Bring a late copy up to date](#bring-a-late-copy-up-to-date).

A change you answer with `failed` isn't sent again. When the connection is back, send the other
copies a `snapshot()`, and catch up on theirs: receive again but hold what comes in, apply a snapshot
from an up-to-date copy or your server, and then apply what you held.

The connector is a suspend function on `Dispatchers.Default`, never the viewer's thread. The
document stays loading until it returns, so wait only for the setup. A connector that waits for the
open to finish never does. A throw fails the open with `operation-failed`, and closing the loading
tab cancels the connector.

On a client-order document, the close waits for each `SyncSend` you haven't answered with `sent()`
or `failed(error)`. The whole close has 10 seconds, the `SyncCleanup` included. A server-order close
doesn't wait for what you're sending, so keep the transport open until the cleanup runs.

To leave one document out, open it with `sync = OpenSync.OFF`. A document you open in
the other order isn't connected either, so wire that one yourself.

[`SyncConnect`]: https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/embedpdf/com.embedpdf/-sync-connect/index.html

## Stop at a format you can't read

Each change, answer and snapshot says which version of the format it's in. All three are at version 1
today. A device that gets a newer one can't read it: `parseSyncChange`, `parseSyncAnswer` and
`parseSyncSnapshot` throw `invalid-input`, with a `detail` such as `sync change: unsupported version 2`.
Nothing has been applied then, and a submission whose answer couldn't be read is still pending.

Don't skip that message and go on, or this copy misses its edits for good. Keep your place in the stream,
stop applying, log the `detail` and ask the user to update the app. After the update, read on from the same
place. If your transport can't replay what came in since, [apply a snapshot](#bring-a-late-copy-up-to-date)
first. Better still, update every app before your server, or the first device, sends a newer format.

This has a cost: one damaged message stops the exchange the same way, because it has the same code. Only the
text in `detail` tells the two apart. It's written for logs and can change, so don't branch on it.

## What pauses the exchange

Adding, deleting, restoring, reordering or rotating pages pauses the exchange, and so does applying
redactions. Undo doesn't lift the pause. The user can go on editing, but `apply` and
`snapshot()` throw `needs-new-base` until you save the document, share the new file, and open it
again. Filling in a form doesn't pause anything.

With a `SyncStorage`, a completed signature pauses the exchange too. Whatever caused the pause, the
storage slot is given back: the status of `recovery()` reads `REOPEN`, and what the user changes
after that isn't stored until you save the document and open the new file. After a signature the signed file gets a slot of its
own. The one of the unsigned file stays in your storage until you delete it.

> Important: `observeChanges()` doesn't end or throw when the exchange pauses. It stays open and
> emits nothing more. Watch for `DocumentEventPagesChanged` on `viewer.observeDocumentEvents()` and
> `RedactionEventApplied` on `viewer.redaction(document).observeEvents()`, then call `snapshot()` to
> see whether it throws `needs-new-base`.
