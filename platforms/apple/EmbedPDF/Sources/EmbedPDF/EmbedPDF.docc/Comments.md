# Comments and reviews

Add notes, reply to them, record a verdict, and build the comments list your reviewers work from.

A comment is the text on an annotation, and a reply is another annotation that points at it. Acrobat
stores both the same way, so a thread made here shows as one there. ``AnnotationThreadsCapability``,
which you reach through ``AnnotationCapability/threads``, reads and writes them:

@Snippet(path: "EmbedPDF/Snippets/Comments/AnswerNote")

`EmbedPDFUI` has no comments panel, and a tap on a note opens nothing. The page shows a note's icon and
a highlight's color; the text is yours to show.

## Notes

A note is the sticky-note icon. Its draft is a ``NoteAnnotationDraft``, and its subtype reads as
``AnnotationSubtype/text``, the name PDF gives it.

| Member | What it sets | Default |
|---|---|---|
| `rect` | Where the icon sits, in page points. 20 by 20 is the usual size. | required |
| `contents`, `richText` | The comment, plain or styled as <doc:FreeText> describes | none |
| `icon` | `.comment`, `.key`, `.note`, `.help`, `.newParagraph`, `.paragraph` or `.insert` | `.note` |
| `color`, `opacity` | The icon's look | yellow, 1 |
| `open` | Whether a PDF app shows the comment's window open | `false` |

The `.note` tool leaves an empty note. To ask for text, listen for `.created` before you activate
the tool. While you're expecting a note, check the event's `annotationInfo` for subtype `.text`,
empty or absent `contents`, no `inReplyTo` and your user's `userId` in `fieldsJSON`. Imports and
sync send the same event, so let the user confirm the note. Before writing, fetch it again and
check that it's still empty and editable. Call `threads.setText(_:of:)` or offer to delete it
if the user may do so and nobody has replied.

A note with an icon the engine doesn't know, from another app, reads as `.note`. The icon fills `rect`, so a bigger one
draws it bigger and one that isn't square stretches it. Its outline is black or white, whichever stands out from the
`color`.

A comment on any kind of annotation can be styled, with the same ``AnnotationRichText`` a text box takes:

```swift
let question = AnnotationRichText(paragraphs: [
  .init(runs: [.init(text: "Is this total "), .init(text: "right", style: ["weight": .number(700)]), .init(text: "?")])
])
_ = try await annotations.create(
  NoteAnnotationDraft(rect: Rect(x: 72, y: 72, width: 20, height: 20), richText: .value(question)), on: page)
```

`contents` always reads the plain text. ``AnnotationInfo/note``, like each kind's own member, has the `richText`, which is
`nil` for a comment that never had styles. A patch of `contents` alone
replaces the text and drops its styles, and `richText: .null` keeps the text and drops only the styles. Leave the font and
size out: most PDF apps show a comment in their own, with just the bold, italic, underline, strikethrough and color.
Replacing styled text with `contents` can leave plain runs in `richText`. Check the runs' styles
before you show a formatting button as selected.

A short label such as "Question" goes in the `subject` of `common`. To move a note, set `rect` in a
``NoteAnnotationPatch``.

## Threads

Each ``AnnotationCommentThread`` has a `root`, its `replies` from oldest to newest, a `status`,
`markedBy` and `groupedParts`, the comments of the annotations grouped with one in the thread. The root, the replies and
the parts are ``AnnotationComment`` values: a ref, an author, the text and
when it last changed, as an ISO 8601 string.

``AnnotationThreadsCapability/threads()`` returns all of them, page by page and from the top of each page down. Every
annotation starts a thread, with or without text. Only links, popups, form fields and kinds the engine
can't read don't. So a list of comments has to filter: keep a thread when its root or a grouped part has
`contents`, or it has replies.

``AnnotationThreadsCapability/thread(_:)`` takes a root, any reply, or the note behind a verdict or a check mark, which
makes it the call for a
card about the selected annotation. It returns `nil` when the annotation has no thread.

Another app can nest a reply under a reply. Here it's one of the thread's `replies` like the others. To see what an
annotation answers directly, read ``AnnotationInfo/inReplyTo`` in ``AnnotationCapability/list(_:)``.

A thread has no page or position. ``AnnotationCapability/get(_:)`` on `root.annotationRef` gives both.

Two shapes grouped as one are parts of one annotation, not replies. They make a single thread, and
`replies` never lists the second part. What is written on it is in the thread's
`groupedParts`, so read those too when no comment may be missed. Other PDF apps show only the comment, author and date
of the annotation the others in the group point at. To group a part with another
annotation as you create it, set `reply` in its `common` to `AnnotationReply(to: main, type: .group)`. For what the
user has selected, call ``AnnotationSelectionCapability/group()``, but check the selection first.
`selectAll(on:)` can select replies too. Exclude them before grouping or they become parts and
drop out of their threads. Use `inReplyTo` to find linked annotations and the thread's `replies`
to distinguish replies from existing group members.

### Reply, edit and delete

``AnnotationThreadsCapability/reply(to:_:)`` answers the thread's root, whichever comment you pass, so
a thread is one level deep. The reply's note sits at the root's top left corner and stays there when
the root moves. For a styled reply, send plain text first and then a ``NoteAnnotationPatch`` with
`richText`.

To clear the words on a highlight, pass an empty string to
``AnnotationThreadsCapability/setText(_:of:)``. The highlight and its replies stay in place.

A reply is a note, so you can also create one with a place and style of your own. In a patch, `reply = .null` takes
it out of the thread, and it becomes an annotation of its own:

```swift
var answering = AnnotationCommonFields()
answering.reply = .value(AnnotationReply(to: note, type: .reply))
let styled = try await annotations.create(
  NoteAnnotationDraft(rect: Rect(x: 72, y: 96, width: 20, height: 20), contents: "Checked.", common: answering),
  on: page)

var onItsOwn = AnnotationCommonFields()
onItsOwn.reply = .null
try await annotations.update(styled, NoteAnnotationPatch(common: onItsOwn))
```

``AnnotationThreadsCapability/delete(_:)`` removes one comment, with any replies another app nested under it. On a root it
takes the whole thread, as
Acrobat does. ``AnnotationThreadsCapability/deleteThread(_:)`` does that from any comment in the
thread. Check `deleted` in the ``AnnotationThreadDeleteResult``. It lists the thread members removed.
If even one reply blocks deletion, nothing goes and `deleted` is empty. Use each failure's
`annotationRef` in `failed` to show which comment blocked you, or the root for an engine refusal.
Supply your own message. These entries report `operation-failed` with an empty message. The call
itself can throw, for example when the comment no longer has a thread.

### Verdicts and check marks

``AnnotationThreadsCapability/setStatus(_:of:)`` records `.accepted`, `.rejected`, `.cancelled` or
`.completed`, and `.none` takes a verdict back. ``AnnotationThreadsCapability/setMarked(_:_:)`` is a
personal check mark beside it, one per person.

`status` is the latest verdict from anyone. It's `nil` before the first one and `"none"` after one was
taken back, so check for both. Swift has no list of who said what: two reviewers who disagree read as
the later one. Each verdict is a hidden note in ``AnnotationCapability/list(_:)`` with an author and
a `state` in ``AnnotationInfo/note``, if you need them all.
Use the reviewer's `userId` in `fieldsJSON` to find their latest verdict. Fall back to `author`
only for a verdict without an ID. Two reviewers without IDs who share a name then count as one.
Dates have whole-second precision, so a tie doesn't tell you which came last.

@Snippet(path: "EmbedPDF/Snippets/Comments/LatestVerdicts")

Verdicts and check marks are saved as the PDF's own review states, so Acrobat shows them. A state another app made up
reads as it wrote it. To write one, create the hidden note yourself with both `state` and `stateModel`: a state that isn't
standard throws ``PDFError/Code/invalidInput`` without its model.

For dated check marks, read each annotation's `modifiedAt` where `stateModel` is `"marked"`.
Its `state` is `"marked"` or `"unmarked"`. `markedBy` holds user ids, or display names for marks made without a user id.
A viewer with no ``SyncIdentity`` writes its verdict with no name, and its check mark never appears in `markedBy`. Set
the identity before you offer reviews; <doc:Annotations> shows how.

### Popups

A popup is the window Acrobat opens to show its parent's comment. It has no text of its own. Create it on the parent's page.
`open` tells a PDF app whether to show it open at first. Omit it to use the note's setting or,
for other parents, `false`. The engine reads and keeps the popups in a file,
and deletes one with its annotation. There's no typed draft for one, and you don't need it: PDF apps
show the comment of a note without it. To write one anyway, pass
``AnnotationCapability/create(_:on:tool:select:history:)-(String,_,_,_,_)`` a `popup` with a `rect` and
the `parent`'s ref. An annotation has at most one, and a second throws ``PDFError/Code/invalidInput``.

```swift
guard let info = try await annotations.get(note),
  let fields = try JSONSerialization.jsonObject(with: Data(info.fieldsJSON.utf8)) as? [String: Any],
  let parent = fields["ref"]
else { return }
let draft: [String: Any] = [
  "subtype": "popup", "parent": parent, "open": true,
  "rect": ["x": 320, "y": 92, "width": 180, "height": 100],
]
let json = String(decoding: try JSONSerialization.data(withJSONObject: draft), as: UTF8.self)
let popup = try await annotations.create(json, on: info.page)
try await annotations.update(popup, #"{"open":false}"#)
```

To move the window, patch `rect`. To replace it, delete the old popup before creating another.
To give it to another annotation, patch its `parent`, then call ``AnnotationCapability/refresh()``.
A note and its popup share one `open`, so setting either changes both. Other kinds have it only on the popup. The `popup` key of an
annotation's `fieldsJSON` is the popup's ref, or `null`. The annotation at the other end of the link reads as before until
``AnnotationCapability/refresh()``.

For readers who know PDF: a reply is `/IRT` with `/RT`, a popup is linked by `/Popup` and `/Parent`, `open` is `/Open`, a
verdict is `/State` with `/StateModel`, and a styled comment is `/RC`.

## Build a comments list

Editing a text box's root comment changes the text on the page. Leave those roots out of your
list or hide Edit for them. A measurement's text is its calculated value. Its `canEditText` is
`false`, and `setText(_:of:)` throws ``PDFError/Code/invalidInput``.

Give each open review its own reader model and view identity. Keep the model alive while the review
has unsaved edits. Before leaving or opening another file, finish outstanding writes, confirm them
and store the PDF. A new `open` closes the previous document. If saving fails, keep the current
review open.

Keep one `ReviewActions(data: data)` per open review and use its identity for `ReviewScreen`.
Keep unsent replies with the review. Before closing it, ask whether to discard any replies
that haven't been sent.
This screen puts the list beside the reader. It loads once, reads again when any annotation changes,
and offers each action only when the user may do it:

@Snippet(path: "EmbedPDF/Snippets/Comments/CommentsList")

On an iPhone, show the same list in a sheet.

To jump to a comment, ``StageCapability/reveal(_:options:)`` scrolls to the root's page and rect, and
``AnnotationSelectionCapability/select(_:adding:)`` tries to select it. The list clears the previous
selection first and checks `refs()` afterwards. If the root can't be selected, nothing is selected.

For a card beside the annotation the user
taps, listen for `.selectionChanged` instead and pass the ref to
``AnnotationThreadsCapability/thread(_:)``. This card also shows replies to your comments, including
those that sync brings in. On `.created` it follows `inReplyTo` and checks membership in `replies`
so a verdict doesn't trigger a notice. It skips authors without IDs. A replay can show a notice
again, so use the comment list for replies that arrived before you subscribed or before their root:

@Snippet(path: "EmbedPDF/Snippets/Comments/ThreadCard")

### Loading

Await ``AnnotationCapability/refresh()`` to read the annotations again. Show a loading
indicator while the read runs. Check that ``AnnotationCapability/status()`` is `.ready` before
treating an empty list as a document without comments. If the read fails or access is refused,
keep approval disabled.

### Events

Reload on `.created`, `.updated`, `.deleted`, `.reordered` and `.resynced` from
``AnnotationCapability/events``. They include changes that sync brings in.
Moving or deleting a page can change the list without an annotation event. Also call
``AnnotationCapability/refresh()`` on `.pagesChanged` from ``PDFViewer/documentEvents``. It sends
`.resynced`. The list above leaves this out, because its reader can't edit pages.

`.threadChanged` names the root and the requested thread action, an ``AnnotationThreadChange``. Its
cases are `.reply`, `.text`, `.status`, `.marked` and `.deleted`. It covers calls through this
viewer's `threads`. A refused thread deletion can still send `.deleted` here. Check the result
before announcing success. Use the annotation events above to keep a shared list current.

### Permissions

``AnnotationThreadsCapability/permissions(_:)`` answers for one comment:

| Answer | What it allows | Permission |
|---|---|---|
| `canReply` | Replying | `annotations:create` |
| `canSetStatus` | A verdict or a check mark, which are replies of their own | `annotations:create` |
| `canEditText` | ``AnnotationThreadsCapability/setText(_:of:)`` | `annotations:update` |
| `canDelete` | Deleting this comment | `annotations:delete` |
| `canDeleteThread` | Deleting everything in the thread | `annotations:delete` on each one |

The flags `readOnly`, `hidden` and `noView` turn off both `canEditText` and `canDelete`.
`lockedContents` turns off `canEditText`, and `locked` turns off `canDelete`.
In a viewer with read access alone, all five are `false`. Show the threads and hide the reply
field and buttons.

A user who may change only their own annotations can still reply to anyone's. `canReply` is about the
session, so it's `true` for a link too, where a reply throws ``PDFError/Code/operationFailed``.

## A review from start to end

Here one person comments on a document and sends it. The other opens the file, answers each open
comment and accepts it. Nothing but the PDF passes between them:

@Snippet(path: "EmbedPDF/Snippets/Comments/ReviewDocument")

Request Changes activates the note tool. Supply the signed-in user's ID. Run this review one
person at a time. Checking the note again before writing can't prevent a simultaneous edit.
Cancelling the prompt leaves an empty note. It doesn't count as an open comment.

A document has no verdict of its own. This app requires every checklist item and a status on every
comment. The displayed count helps the reviewer see what's left. Before recording approval, pause
editing, confirm outstanding writes and read the comments again. Keep approval disabled if that read
fails. Supply `prepareApproval` to hold the review still through that final check.

Keep one `ReviewDecision` per session until its operations finish and any draft is resolved.
Reuse it when you reopen the review to keep the checklist and drafts. Let only this screen
switch tools. If Cancel Request fails and the note tool stays active, tap Cancel Request again.
If the reader can't identify the tool, choose Check tool.

On cancellation, dismiss the prompt and return any confirmed text. Keep unconfirmed typing
with the review until the user resumes or discards it. If a write fails, copy the draft
before discarding it.
Bind `verdict` to this review's permanent ID. Create a fresh `ReviewDecision` for each new session
so its checklist starts empty. Give the screen `.id(ObjectIdentifier(session.reader))` to reset
its displayed count and request controls. When returning to the same open session, reuse its
decision.

Use the complete `Snippets/Comments/ContractReview.swift` for the screen, tool changes and
note prompt. The review keeps this state while the screen is closed:

@Snippet(path: "EmbedPDF/Snippets/Comments/ContractReview", slice: "decision")

The Approve button checks the saved comments again before changing the verdict:

@Snippet(path: "EmbedPDF/Snippets/Comments/ContractReview", slice: "approve")

Passing a file around means one reviewer at a time. For several at once, <doc:SyncingAnnotations> keeps
each viewer's annotations the same while they work, and the list above updates by itself. To send only
the comments and not the document, use <doc:ImportingAnnotations>. When the approval has to be binding,
have it signed: <doc:SigningFlow>.
