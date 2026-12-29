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

A note with an icon the engine doesn't know, from another app, reads as `.note`.

A short label such as "Question" goes in the `subject` of `common`. To move a note, set `rect` in a
``NoteAnnotationPatch``.

## Threads

Each ``AnnotationCommentThread`` has a `root`, its `replies` from oldest to newest, a `status` and
`markedBy`. The root and the replies are ``AnnotationComment`` values: a ref, an author, the text and
when it last changed, as an ISO 8601 string.

``AnnotationThreadsCapability/threads()`` returns all of them, page by page and from the top of each page down. Every
annotation starts a thread, with or without text. Only links, popups, form fields and kinds the engine
can't read don't. So a list of comments has to filter: keep a thread when its root has `contents` or it
has replies.

``AnnotationThreadsCapability/thread(_:)`` takes a root or any reply, which makes it the call for a
card about the selected annotation. It returns `nil` when the annotation has no thread.

A thread has no page or position. ``AnnotationCapability/get(_:)`` on `root.annotationRef` gives both.

Two shapes grouped as one are parts of one annotation, not replies. They make a single thread, and
`replies` never lists the second part. Text written on that part is only in its `contents`, from
``AnnotationCapability/list(_:)``, so read those too when no comment may be missed. To group a part with another
annotation as you create it, set `reply` in its `common` to `AnnotationReply(to: main, type: .group)`. For what the
user has selected, call ``AnnotationSelectionCapability/group()``, but leave replies out of the selection: they would
become parts too, and drop out of their thread.

### Reply, edit and delete

``AnnotationThreadsCapability/reply(to:_:)`` answers the thread's root, whichever comment you pass, so
a thread is one level deep. The reply's note sits at the root's top left corner and stays there when
the root moves. For a styled reply, send plain text first and then a ``NoteAnnotationPatch`` with
`richText`.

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

``AnnotationThreadsCapability/delete(_:)`` removes one comment. On a root it takes the whole thread, as
Acrobat does. ``AnnotationThreadsCapability/deleteThread(_:)`` does that from any comment in the
thread, all or nothing: when one reply may not be deleted, nothing goes, and `failed` in the
``AnnotationThreadDeleteResult`` names what stopped it.

### Verdicts and check marks

``AnnotationThreadsCapability/setStatus(_:of:)`` records `.accepted`, `.rejected`, `.cancelled` or
`.completed`, and `.none` takes a verdict back. ``AnnotationThreadsCapability/setMarked(_:_:)`` is a
personal check mark beside it, one per person.

`status` is the latest verdict from anyone. It's `nil` before the first one and `"none"` after one was
taken back, so check for both. Swift has no list of who said what: two reviewers who disagree read as
the later one. Each verdict is a hidden note in ``AnnotationCapability/list(_:)`` with an author and
a `state` in ``AnnotationInfo/note``, if you need them all.

`markedBy` holds user ids, or display names for marks made without a user id. A viewer with no
``SyncIdentity`` writes its verdict with no name, and its check mark never appears in `markedBy`. Set
the identity before you offer reviews; <doc:Annotations> shows how.

### Popups

A popup is the window Acrobat opens for a comment. The engine reads and keeps the popups in a file,
and deletes one with its annotation. There's no typed draft for one, and you don't need it: PDF apps
show the comment of a note without it. To write one anyway, pass
``AnnotationCapability/create(_:on:tool:select:history:)-(String,_,_,_,_)`` a `popup` with a `rect` and
the `parent`'s ref. An annotation has at most one, and a second throws ``PDFError/Code/invalidInput``.

## Build a comments list

This screen puts the list beside the reader. It loads once, reads again when any annotation changes,
and offers each action only when the user may do it:

@Snippet(path: "EmbedPDF/Snippets/Comments/CommentsList")

On an iPhone, show the same list in a sheet.

To jump to a comment, ``StageCapability/reveal(_:options:)`` scrolls to the root's page and rect, and
``AnnotationSelectionCapability/select(_:adding:)`` selects it. For a card beside the annotation the user
taps, listen for `.selectionChanged` instead and pass the ref to
``AnnotationThreadsCapability/thread(_:)``.

### Loading

``AnnotationCapability/refresh()`` returns when every annotation is in. Until then an empty list
doesn't mean there are no comments, so show that you're loading. ``AnnotationCapability/status()``
answers the same question without waiting.

### Events

Reload on `.created`, `.updated`, `.deleted`, `.reordered` and `.resynced` from
``AnnotationCapability/events``. They cover every change, including the ones sync brings in from other
people. `.threadChanged` names the thread's root and what happened to it (``AnnotationThreadChange``),
but only for changes made through this viewer's `threads`. It's right for a sound or a badge, and too
little for a shared list.

### Permissions

``AnnotationThreadsCapability/permissions(_:)`` answers for one comment:

| Answer | What it allows | Permission |
|---|---|---|
| `canReply` | Replying | `annotations:create` |
| `canSetStatus` | A verdict or a check mark, which are replies of their own | `annotations:create` |
| `canEditText` | ``AnnotationThreadsCapability/setText(_:of:)`` | `annotations:update` |
| `canDelete` | Deleting this comment | `annotations:delete` |
| `canDeleteThread` | Deleting everything in the thread | `annotations:delete` on each one |

The answers count the flags of the annotation too. `lockedContents` turns `canEditText` off, and `locked` turns
`canDelete` off. In a viewer that may only read, the list still shows every thread and all five are `false`, so hide the
reply field and the buttons.

A user who may change only their own annotations can still reply to anyone's. `canReply` is about the
session, so it's `true` for a link too, where a reply throws ``PDFError/Code/operationFailed``.

## A review from start to end

Here one person comments on a document and sends it. The other opens the file, answers each open
comment and accepts it. Nothing but the PDF passes between them:

@Snippet(path: "EmbedPDF/Snippets/Comments/ReviewDocument")

A document has no verdict of its own. Whether a review is finished is your app's rule, such as the one
above: no comment without a status. Keep the final Approve button disabled until it holds, as this screen does. It
puts a verdict and a checklist of your own around the reader and the list from the first screen:

@Snippet(path: "EmbedPDF/Snippets/Comments/ContractReview")

Passing a file around means one reviewer at a time. For several at once, <doc:SyncingAnnotations> keeps
each viewer's annotations the same while they work, and the list above updates by itself. To send only
the comments and not the document, use <doc:ImportingAnnotations>. When the approval has to be binding,
have it signed: <doc:SigningFlow>.
