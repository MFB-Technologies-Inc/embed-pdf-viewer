# Comments and reviews

Almost every annotation can carry a comment, and people can reply to it. Links, form boxes, popups and
annotations of a kind the library doesn't know (`AnnotationSubtype.UNSUPPORTED`) can't: `thread(ref)` is `null` for them, and a reply throws `operation-failed`. A comment with its replies and
its review state is a thread. Use `viewer.annotations(document).threads`, an
[`AnnotationThreadsCapability`], to read and change them. You need the `interaction` and `annotation`
plugins.

There's no ready-made comments panel. This page has the calls to build one, and
[a small one](#put-the-panel-together) to start from.

[`AnnotationThreadsCapability`]: https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/embedpdf/com.embedpdf/-annotation-threads-capability/index.html

> Note: Give the viewer a user before anyone comments. Without one, comments have no author, and you
> can't add it later. See [Set the author](annotations.md#set-the-author).

## Add a note

A note is an icon on the page with a comment. With `ToolId.NOTE` active, a tap places an
empty one, unless it lands on an annotation, which it selects, and [your app asks for the comment](#run-a-review). From code:

<!-- sample: Comments.kt#note -->
```kotlin
val note = viewer.annotations(document).create(
    NoteAnnotationDraft(
        rect = Rect(x = 520.0, y = 72.0, width = 20.0, height = 20.0),
        icon = AnnotationNoteIcon.COMMENT,
        color = AnnotationColor("#facc15"),
        contents = Nullable.Value("Is this the 2026 rate?"),
    ),
    page = page,
)
```

| Field | What it is |
| --- | --- |
| `rect` | Where the icon goes |
| `icon` | `COMMENT`, `KEY`, `NOTE` (the default), `HELP`, `NEW_PARAGRAPH`, `PARAGRAPH` or `INSERT` |
| `color`, `opacity` | How the icon looks. Its outline is black or white, whichever stands out from the color. |
| `contents` | The comment |
| `open` | Whether other PDF apps show the comment's window when the file opens. `false` by default |

The icon fills `rect`, so a larger one draws it larger and one that isn't square stretches it. 20 by 20 points is the
usual size. A note from another app with an icon that isn't in this list reads and draws as `note`. The kind is
`AnnotationSubtype.TEXT`, or `text` in JSON. `FREE_TEXT` is the text box.

For most other annotations, `contents` is the comment as well: set it when you create a highlight
or a rectangle, or later with `threads.setText(text, ref)`. Two kinds differ. A text box's `contents` is
the text on the page, so `setText` changes what the page shows. A measurement's is its value, and
`setText` throws. To comment on either, reply to it.

### Format a comment

<!-- sample: Comments.kt#formatted -->
```kotlin
val comment = AnnotationRichText(
    paragraphs = listOf(
        AnnotationRichText.Paragraph(
            listOf(
                AnnotationRichText.Run("Use the "),
                AnnotationRichText.Run("net", mapOf("weight" to JsonPrimitive(700))),
                AnnotationRichText.Run(" amount."),
            ),
        ),
    ),
)
// contents becomes "Use the net amount."
viewer.annotations(document).update(note, NoteAnnotationPatch(richText = Nullable.Value(comment)))
```

A comment isn't drawn on the page, so its fonts and sizes are only a hint to the app that shows it. Most PDF apps show
the bold, italic, underline, strikethrough and color in a font of their own.
Your own list gets plain text from `contents`. For the styles, read the annotation's rich text, which is `null` for a
comment that never had any. `richText = Nullable.Clear` in a patch keeps the words and drops the styles.
`setText` puts in new words and drops the bold, italic and other styles inside the old ones.

## List the comments

<!-- sample: Comments.kt#list -->
```kotlin
val annotations = viewer.annotations(document)
// Without this, a list read right after opening can be incomplete.
annotations.whenSynced()
// The contents of a text box is its text on the page, and a measurement's is its value.
val notComments = annotations.list().filter { info ->
    val intent = (info.line?.intent ?: info.polyline?.intent ?: info.polygon?.intent)?.value
    info.subtype == AnnotationSubtype.FREE_TEXT || intent?.endsWith("-dimension") == true
}.map { it.annotationRef }.toSet()
// Every shape and highlight is a thread, with or without a comment. Show the ones that say something.
val threads = annotations.threads.threads().filter { thread ->
    // What's written on another part of a group counts too.
    val comments = (listOf(thread.root) + thread.groupedParts)
        .any { !it.contents.isNullOrBlank() && it.annotationRef !in notComments }
    comments || thread.replies.isNotEmpty() || thread.status != null
}
```

Threads come in reading order: by page, then from the top. Each `AnnotationCommentThread` has:

- `root`, the annotation the thread is about, and `replies`, oldest first. A reply to a reply, as another app can write
  it, is in the same list. Both are comments with an
  `author`, `contents` and `modifiedAt`, a date in ISO 8601 form.
- `groupedParts`, the same for the annotations [grouped](#group-or-reply) with one in the thread. They aren't replies,
  and most have no text. Other PDF apps show only the comment, author and date of the annotation the others in the
  group point at.
- `status`, the latest review state anyone set, in lowercase such as `accepted`, or `null`.
- `markedBy`, who ticked the thread off: user ids, or the author's name for someone without an id. To
  show names, look the ids up in your own user list.

Read the list again when something changes, whether this user did it or it came in through
[sync](sync.md). Deleting or moving a page changes the list too, and only the document's own event says so:

<!-- sample: Comments.kt#follow -->
```kotlin
val annotations = viewer.annotations(document).observeEvents().filter { event ->
    // ThreadChanged is only for this viewer's own calls on `threads`.
    event is AnnotationEventThreadChanged || event is AnnotationEventCreated ||
        event is AnnotationEventUpdated || event is AnnotationEventDeleted ||
        event is AnnotationEventResynced
}
// Deleting a page takes its comments along, without an annotation event.
val pages = viewer.observeDocumentEvents().filter { event ->
    event is DocumentEventPagesChanged && event.documentId == document.id
}
// Nothing suspends between here and the two collects, so both are subscribed when `launch` returns.
val job = launch(start = CoroutineStart.UNDISPATCHED) {
    val changed = Channel<Unit>(Channel.CONFLATED)
    launch(start = CoroutineStart.UNDISPATCHED) {
        annotations.collect { changed.trySend(Unit) }
        changed.close() // the document closed
    }
    val pageChanges = launch(start = CoroutineStart.UNDISPATCHED) { pages.collect { changed.trySend(Unit) } }
    try {
        for (change in changed) reload() // one at a time
    } catch (e: PdfException) {
        // The document can close between a change and its reload.
        if (e.code != PdfException.Code.INSTANCE_CLOSED && e.code != PdfException.Code.NOT_FOUND) throw e
    }
    pageChanges.cancel()
}
```

### Jump to a comment

<!-- sample: Comments.kt#jump -->
```kotlin
val annotations = viewer.annotations(document)
// A thread carries no position, so read its annotation.
val target = annotations.get(thread.root.annotationRef) ?: return
viewer.stage(document).reveal(target.page, StageRevealOptions(rect = target.rect))
annotations.selection.select(listOf(target.annotationRef))
```

This needs the `stage` plugin, which a reader already has.

To go the other way and show a thread in a sheet when the user selects an annotation, look it up on
`AnnotationEventSelectionChanged`. `thread(ref)` takes any annotation in the thread: a reply, or the note behind a
review state or a mark, included:

<!-- sample: Comments.kt#selected -->
```kotlin
val annotations = viewer.annotations(document)
// A group is selected as a whole and has one thread, so look for one thread, not one annotation.
val thread = annotations.selection.refs()
    .mapNotNull { annotations.threads.thread(it) }
    .distinctBy { it.root.annotationRef }
    .singleOrNull()
```

A tap on a note only selects it, and nothing opens. This reader shows the comments in a card beside whatever is
selected, and the card goes away with the selection. The page's edge cuts off a card that's too tall:

<!-- sample: Reviews.kt#thread-card -->
```kotlin
/** A reader that shows the selected annotation's thread in a card beside it. */
@Composable
fun ThreadCardReader(model: PdfReaderModel, modifier: Modifier = Modifier) {
    val phase by model.phase.collectAsState()
    val session = (phase as? PdfReaderModel.Phase.Ready)?.session
    val shown by produceState<Pair<AnnotationInfo, AnnotationCommentThread>?>(null, session) {
        value = null
        if (session == null) return@produceState
        try {
            val annotations = session.viewer.annotations(session.document)
            suspend fun read() {
                val thread = threadOfTheSelection(session.viewer, session.document)
                value = thread?.let { annotations.get(it.root.annotationRef) }?.let { it to thread }
            }
            coroutineScope {
                launch(start = CoroutineStart.UNDISPATCHED) {
                    annotations.observeEvents().collect { event ->
                        when (event) {
                            is AnnotationEventSelectionChanged, is AnnotationEventCreated, is AnnotationEventUpdated,
                            is AnnotationEventDeleted, is AnnotationEventResynced,
                            -> read()
                            else -> Unit
                        }
                    }
                }
                read()
            }
        } catch (e: PdfException) {
            Log.w("Reader", e.detail) // the document closed, say
        }
    }
    PdfReader(
        model,
        modifier,
        pageOverlay = { visiblePage, document ->
            val info = document.pageInfo(visiblePage)
            val (annotation, thread) = shown ?: return@PdfReader
            if (info == null || annotation.page != visiblePage.page) return@PdfReader
            val rect = visiblePage.localRect(annotation.rect, info)
            val height = visiblePage.transform.viewHeight.toFloat()
            val left = rect.left.coerceAtMost(visiblePage.transform.viewWidth.toFloat() - 240).coerceAtLeast(0f).dp
            // Under the annotation in the upper half of the page, and over it in the lower half.
            val above = rect.centerY() > height / 2
            Box(Modifier.fillMaxSize(), contentAlignment = if (above) AbsoluteAlignment.BottomLeft else AbsoluteAlignment.TopLeft) {
                Card(Modifier.absoluteOffset(left, if (above) (rect.top - height).dp else rect.bottom.dp).width(240.dp)) {
                    val parts = thread.groupedParts.filter { !it.contents.isNullOrBlank() }
                    for (comment in listOf(thread.root) + parts + thread.replies) {
                        Text("${comment.author ?: "No name"}: ${comment.contents ?: "no comment"}", Modifier.padding(8.dp))
                    }
                }
            }
        },
    )
}
```

## Reply and resolve

<!-- sample: Comments.kt#reply -->
```kotlin
val threads = viewer.annotations(document).threads
val root = thread.root.annotationRef
val allowed = threads.permissions(root)
if (allowed.canReply) {
    val reply = threads.reply(root, "Yes, the table in appendix B has it.")
    threads.setText("Yes. Appendix B has the table.", reply)
}
if (allowed.canSetStatus) threads.setStatus(AnnotationThreadStatus.ACCEPTED, root)
```

A thread has one level. Whichever comment you reply to, the reply answers the first one. It's plain
text, and it's saved as a note of its own, at the first annotation's top-left corner.

For a reply with formatting or a place of its own, create the note yourself:

<!-- sample: Comments.kt#own-reply -->
```kotlin
val annotations = viewer.annotations(document)
val answered = annotations.get(comment) ?: error("the comment is gone")
val reply = annotations.create(
    NoteAnnotationDraft(
        rect = Rect(x = answered.rect.x, y = answered.rect.y, width = 20.0, height = 20.0),
        richText = Nullable.Value(text),
        common = AnnotationCommonFields(reply = Nullable.Value(AnnotationReply(comment))),
    ),
    page = answered.page, // a reply on another page throws invalid-input
)
```

To take a reply out of its thread, patch it with `common = AnnotationCommonFields(reply = Nullable.Clear)`. It stays
as a note of its own.

The states are `ACCEPTED`, `REJECTED`, `CANCELLED`, `COMPLETED` and `NONE`, which takes the others back
(`status` then reads `none`). Setting one adds to the thread's history, so an earlier state stays in
the file. The thread shows only the latest from anyone. For each reviewer's own, read the
state notes from `annotations.list()`: those whose `details` is an `AnnotationInfo.Details.Note` with the
`stateModel` `review`. Each has its `state`, `author` and `modifiedAt`, and `inReplyTo` leads to the
comment, or to an earlier state.

This gets the latest of each:

<!-- sample: Comments.kt#latest-verdicts -->
```kotlin
val annotations = viewer.annotations(document)
val root = annotations.threads.thread(comment)?.root?.annotationRef
val latest = mutableMapOf<String, String>()
// A state can answer the one before it instead of the comment, so ask which thread each is in.
for (note in annotations.list().sortedBy { it.modifiedAt ?: 0 }) {
    val state = note.note?.takeIf { it.stateModel == "review" }?.state ?: continue
    if (annotations.threads.thread(note.annotationRef)?.root?.annotationRef != root) continue
    latest[note.author ?: "unknown"] = state
}
val verdicts = latest.filterValues { it != "none" } // "none" takes a state back
```

A state another app made up reads as it was written. To write one of your own, create the note yourself with both `state`
and `stateModel` in its `NoteAnnotationDraft`: without the model, a state that isn't standard throws `invalid-input`.

`setMarked(true, ref)` is a tick for each person, for "I've seen this". It doesn't change the
`status`.

### Tell people about an answer

<!-- sample: Comments.kt#answers -->
```kotlin
val annotations = viewer.annotations(document)
annotations.observeEvents().filterIsInstance<AnnotationEventCreated>().collect { created ->
    val answer = created.event.annotationInfo
    // Review states and marks answer a comment too. Parts of a group name another annotation as well.
    if (answer.inReplyTo == null || answer.note?.stateModel != null) return@collect
    val thread = annotations.threads.thread(answer.annotationRef) ?: return@collect
    if (thread.replies.none { it.annotationRef == answer.annotationRef }) return@collect
    if (thread.root.author == displayName && answer.author != displayName) {
        notify("${answer.author ?: "Someone"} answered: ${answer.contents.orEmpty()}")
    }
}
```

`displayName` is the user's, as in [Run a review](#run-a-review). Two people with the same name count as one here.

## Delete comments

`threads.delete(ref)` deletes a reply and any replies to it, which another app may have added. On the
first comment, it deletes the annotation and its whole
thread, as does deleting the note itself.

A user who may only delete their own comments can't delete a thread with somebody else's reply in it.
`deleteThread` tells you which comment is in the way:

<!-- sample: Comments.kt#delete -->
```kotlin
val result = viewer.annotations(document).threads.deleteThread(thread.root.annotationRef)
// Either everything went, or nothing did and failed names what's in the way.
result.failed.forEach { println("${it.annotationRef} blocks the delete") }
```

## Put the panel together

A panel for beside the reader, with a reply field and a Resolve button on each thread. A tap on a thread jumps to
it. `loadComments` and `followComments` are the two samples from [List the comments](#list-the-comments), and
`jumpToAComment` is the one from [Jump to a comment](#jump-to-a-comment):

<!-- sample: Reviews.kt#comments-panel -->
```kotlin
/** The document's comments, reloaded whenever one changes. `null` until the first load. */
@Composable
fun rememberComments(session: PdfReaderModel.Session): State<List<AnnotationCommentThread>?> =
    produceState<List<AnnotationCommentThread>?>(null, session) {
        val oneAtATime = Mutex() // so an older list never replaces a newer one
        suspend fun reload() = oneAtATime.withLock { value = loadComments(session.viewer, session.document) }
        try {
            coroutineScope {
                followComments(session.viewer, session.document) { reload() }
                reload()
            }
        } catch (e: PdfException) {
            Log.w("Reader", e.detail) // the document closed, say
        }
    }

@Composable
fun CommentsPanel(session: PdfReaderModel.Session, threads: List<AnnotationCommentThread>, modifier: Modifier = Modifier) {
    LazyColumn(modifier) {
        items(threads, key = { it.root.annotationRef.toString() }) { thread -> ThreadRow(session, thread) }
    }
}

@Composable
private fun ThreadRow(session: PdfReaderModel.Session, thread: AnnotationCommentThread) {
    val scope = rememberCoroutineScope()
    var draft by rememberSaveable { mutableStateOf("") }
    val root = thread.root.annotationRef
    val allowed by produceState<AnnotationCommentPermissions?>(null, thread) {
        value = try {
            session.viewer.annotations(session.document).threads.permissions(root)
        } catch (e: PdfException) {
            null
        }
    }
    fun run(action: suspend () -> Unit) {
        scope.launch {
            try {
                action()
            } catch (e: PdfException) {
                Log.w("Reader", e.detail)
            }
        }
    }

    Column(Modifier.clickable { run { jumpToAComment(session.viewer, session.document, thread) } }.padding(12.dp)) {
        // Most parts of a group have no text of their own.
        val parts = thread.groupedParts.filter { !it.contents.isNullOrBlank() }
        for (comment in listOf(thread.root) + parts + thread.replies) {
            Text("${comment.author ?: "No name"}, ${comment.modifiedAt ?: "no date"}")
            Text(comment.contents.orEmpty())
        }
        val resolved = thread.status == "completed"
        if (allowed?.canSetStatus == true) {
            TextButton(onClick = {
                run {
                    val status = if (resolved) AnnotationThreadStatus.NONE else AnnotationThreadStatus.COMPLETED
                    session.viewer.annotations(session.document).threads.setStatus(status, root)
                }
            }) { Text(if (resolved) "Reopen" else "Resolve") }
        }
        if (allowed?.canReply == true) {
            TextField(draft, onValueChange = { draft = it }, placeholder = { Text("Reply") })
            TextButton(
                onClick = {
                    run {
                        session.viewer.annotations(session.document).threads.reply(root, draft)
                        draft = ""
                    }
                },
                enabled = draft.isNotBlank(),
            ) { Text("Send") }
        }
    }
}
```

Show it with `val threads by rememberComments(session)` and `CommentsPanel(session, threads.orEmpty())`. The dates are
in UTC as the file has them: format them for your users.

## Check permissions

`threads.permissions(ref)` answers for one comment, so you can hide the buttons that wouldn't work:

| Answer | True when the user may |
| --- | --- |
| `canReply`, `canSetStatus` | Create annotations (`annotations:create`), so they're also true for a link, which takes no reply. They can reply to other people's comments even when they can't edit them. `canSetStatus` answers for `setMarked` too. |
| `canEditText` | Change this comment (`annotations:update`), and it isn't `lockedContents`. Never for a measurement, whose text is its value. |
| `canDelete` | Delete this comment and every reply to it (`annotations:delete`), and it isn't `locked` |
| `canDeleteThread` | Delete every comment in the thread |

A user who may only read still gets every thread. Hide the reply field and the buttons then.

## Run a review

A review needs a named reviewer, so build the viewer with one:

<!-- sample: Comments.kt#review-viewer -->
```kotlin
val viewer = PdfViewer(
    ViewerConfigBuilder()
        .stage(StageConfig())
        .interaction()
        .selection()
        .annotation()
        .identity(SyncIdentity(userId = userId, displayName = displayName)),
)
```

Give their notes a color of their own and turn on the note tool:

<!-- sample: Comments.kt#review-start -->
```kotlin
val annotations = viewer.annotations(document)
annotations.tools.updateDefaults(NoteAnnotationPatch(color = AnnotationColor("#2563eb")), ToolId.NOTE)
viewer.toolSwitcher(document).activateTool(ToolId.NOTE)
```

A tap places a note without a comment, and nothing opens to type one. The panel's list leaves it out, so
ask for the comment as soon as it's there. `displayName` is the reviewer's, as above, and `askForComment`
shows a text field of yours:

<!-- sample: Comments.kt#review-notes -->
```kotlin
launch(start = CoroutineStart.UNDISPATCHED) {
    val annotations = viewer.annotations(document)
    annotations.observeEvents().filterIsInstance<AnnotationEventCreated>().collect { created ->
        val note = created.event.annotationInfo
        // The event doesn't say who placed it, and with sync it can be somebody else.
        if (note.subtype != AnnotationSubtype.TEXT || note.author != displayName) return@collect
        // Replies and review states are notes too, and a state never has a text.
        if (note.inReplyTo != null || !note.contents.isNullOrEmpty()) return@collect
        val comment = askForComment()
        try {
            if (comment.isNullOrBlank()) {
                annotations.delete(note.annotationRef)
            } else {
                annotations.threads.setText(comment, note.annotationRef)
            }
        } catch (e: PdfException) {
            println("the note stays empty: ${e.detail}") // somebody deleted it, or the document closed
        }
    }
}
```

From there, your panel lists, answers and resolves the notes with the calls above.
When every thread in the list has a state, save the file and send it back:

<!-- sample: Comments.kt#review-finish -->
```kotlin
val settled = setOf("accepted", "rejected", "cancelled", "completed")
if (loadComments(viewer, document).any { it.status !in settled }) return null
val reviewed = viewer.save(document, SaveMode.INCREMENTAL)
```

`loadComments` is the function from [List the comments](#list-the-comments). Comments and states are
standard PDF, so other apps show them. When several people review at the same time, share the changes
through [sync](sync.md) instead of sending files around.

### A whole review screen

This puts it on one screen: the document, a checklist, the panel from above and the verdict. Approve stays off
until every item is ticked and every thread has a state:

<!-- sample: Reviews.kt#review-screen -->
```kotlin
/** Your app's own status for the document. A PDF has no field for it, so store it yourself. */
enum class Verdict { APPROVED, CHANGES_REQUESTED }

/** [onVerdict] gets the verdict and, with an approval, the reviewed PDF. */
@Composable
fun ReviewScreen(
    model: PdfReaderModel,
    checks: List<String>,
    onVerdict: (Verdict, ByteArray?) -> Unit,
    modifier: Modifier = Modifier,
) {
    val phase by model.phase.collectAsState()
    val session = (phase as? PdfReaderModel.Phase.Ready)?.session
    Row(modifier) {
        PdfReader(model, Modifier.weight(1f))
        if (session != null) ReviewSide(session, checks, onVerdict, Modifier.width(320.dp).fillMaxHeight())
    }
}

@Composable
private fun ReviewSide(
    session: PdfReaderModel.Session,
    checks: List<String>,
    onVerdict: (Verdict, ByteArray?) -> Unit,
    modifier: Modifier,
) {
    val scope = rememberCoroutineScope()
    val threads by rememberComments(session)
    var ticked by remember(session) { mutableStateOf(emptySet<String>()) }
    val settled = setOf("accepted", "rejected", "cancelled", "completed")
    val open = threads?.count { it.status !in settled }
    fun run(action: suspend () -> Unit) {
        scope.launch {
            try {
                action()
            } catch (e: PdfException) {
                Log.w("Reader", e.detail)
            }
        }
    }

    Column(modifier) {
        for (check in checks) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Checkbox(check in ticked, onCheckedChange = { ticked = if (it) ticked + check else ticked - check })
                Text(check)
            }
        }
        Text(if (open == null) "Loading…" else "$open open comments")
        Row {
            Button(
                onClick = { run { onVerdict(Verdict.APPROVED, session.viewer.save(session.document, SaveMode.INCREMENTAL)) } },
                enabled = ticked.size == checks.size && open == 0,
            ) { Text("Approve") }
            TextButton(onClick = {
                onVerdict(Verdict.CHANGES_REQUESTED, null)
                // The next tap on the page leaves a note that says what to change.
                run {
                    val tools = session.viewer.interaction(session.document)
                    if (tools.canUseTool(ToolId.NOTE)) tools.activateTool(ToolId.NOTE)
                }
            }) { Text("Request changes") }
        }
        CommentsPanel(session, threads.orEmpty(), Modifier.weight(1f))
    }
}
```

Approve saves the file, so it needs `doc.download`. Without it, pass `null` for the bytes.

The ticks aren't saved anywhere, and the row is laid out for a tablet: on a phone, put the side in a bottom sheet. A
note from Request changes is empty until you [ask for its comment](#run-a-review), so start that as well.

## Group or reply

Grouping isn't replying. `selection.group()` makes the selected annotations on a page one thing to
move and delete, with one thread for all of them. While they're grouped, the thread's `root` is the
backmost one, and what's written on the others is in `groupedParts`. `selection.ungroup()` splits them
up again.

From code, group an annotation with one that's already on the same page as you create it, with
`common = AnnotationCommonFields(reply = Nullable.Value(AnnotationReply(main, AnnotationReplyType.GROUP)))` in its
draft. `main` is then the one that has the comment.

## Popups

A popup is the window another PDF app shows a comment in. You don't need one to make a comment
visible: those apps open their own. Add one only to choose where the window goes. It has no typed
draft, so pass JSON:

<!-- sample: Comments.kt#popup -->
```kotlin
val annotations = viewer.annotations(document)
// parent takes the annotation's ref as JSON, which its own fields hold.
val fields = annotations.get(highlight)?.fieldsJson ?: return
val parent = Json.parseToJsonElement(fields).jsonObject.getValue("ref")
annotations.create(
    """{"subtype":"popup","parent":$parent,"rect":{"x":400,"y":80,"width":180,"height":120},"open":false}""",
    page = page,
)
```

An annotation has at most one, on the same page; a second is refused. A note and its popup share
`open`: in the saved file, changing it on either changes both. Other annotations have no `open` of their own, only their
popup does.

`update` takes a new `rect` or `open` as JSON. To put another popup in its place, delete it and create one. An
annotation's `fieldsJson` has its popup's ref as `popup`, or `null`. After you create one, that stays `null` until you
call `refresh()`.

For readers who know PDF: a reply or a part of a group has `/IRT` and `/RT`, a popup hangs on `/Popup` and `/Parent`,
`open` is `/Open`, a review state is `/State` with `/StateModel`, and a formatted comment is `/RC`.
