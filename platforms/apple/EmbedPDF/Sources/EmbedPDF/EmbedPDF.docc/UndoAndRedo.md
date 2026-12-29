# Undo and redo

Undo and redo a document's changes, and know which changes can't be undone.

Here `data` holds the bytes of a PDF you've read, from a file or the network:

@Snippet(path: "EmbedPDF/Snippets/UndoAndRedo/UndoAndWaitForIt")

``HistoryCapability`` needs `history()` in the viewer's configuration. Every plugin's changes to a
document land in that document's one history.

## Undo a step

``HistoryCapability/undo()`` and ``HistoryCapability/redo()`` return once the step is submitted, not
once it's applied. The document shows most changes at once. What an import, or an insert, copy or deletion of
pages, brought or took along comes later: the annotations and form fields, and the pages of a whole PDF you inserted.
``HistoryCapability/events`` delivers `.undone` when the engine applies it, or `.undoFailed` when it refuses.
With nothing to undo, ``HistoryCapability/undo()`` does nothing and no event arrives, so check
``HistoryCapability/canUndo()`` before you wait for one.

A list can still be behind when `.undone` arrives, most of all with many annotations. Before you read one, wait for
``AnnotationCapability/whenSynced()``, call ``FormCapability/refresh()`` for the form's fields, ``SignatureCapability/refresh()`` for signatures,
and ``OutlineCapability/refresh()`` for where bookmarks go.

`.undone` has a `skipped` count. An undo puts back only what still shows what the step set. A part that
someone changed since, through sync or a later change that isn't a step, is left as it is and counted.
Tell the user when it isn't `0`.

An annotation you added stays when someone changed or answered it since, through sync or with `history: false`, and an
inserted page stays when it got an annotation that way. A reorder goes back beside the old neighbors, except for what was moved since. Undoing a deletion brings an annotation back
as it was: the same ref, its replies and its author. Its place in the order is right in the file, but
``AnnotationCapability/list(_:)`` and ``AnnotationCapability/hitTest(at:on:)`` treat it as the one in front until you call
``AnnotationCapability/refresh()``.

`.undoFailed` has a `reason`. After `.refused` the step is still there and you can try again.
An undo needs the permission its change needs: someone who may add annotations but not delete them can't undo
adding one, though ``HistoryCapability/canUndo()`` is `true`.
`.unavailable` means the engine can't undo it any more, and the history has dropped it and every step
before it.

## What a step is

One call is one step. A call that takes a list, such as deleting five pages or attaching three files,
is one step for all of them. Typing in one place joins into one step. Scrolling, zooming and selecting
aren't changes, so they aren't steps. Some calls that find nothing to change aren't steps either, such as a reset of form fields that are
at their defaults. ``AnnotationCapability/update(_:_:history:)-(AnnotationRef,AnnotationPatch,Bool)`` always is, even with the values the annotation already has, and so
are a reorder to the same place and a status it already has.

A few calls make several steps:

| Call | Steps |
|---|---|
| ``AnnotationDraftsCapability/createFromSelection(tool:clear:)``, ``RedactionCapability/markSelection()`` | one for each page. `.insertText` makes one caret, so one step |
| ``RedactionCapability/markMatches(_:on:)`` | one for each match |
| ``RedactionCapability/unmark(_:)``, ``RedactionCapability/clearPending()`` | one for each mark |
| ``StampCapability/place(_:in:onPages:center:targetWidth:rotation:)`` | one for each page |

So a highlight over three pages takes three undos. A call that makes 100 steps or more also pushes every
earlier step out of a history with the default limit.

You can't group calls into one step. When an edit of yours takes several calls, it takes as many undos,
so prefer a call that does it in one step. Nor can you take back one earlier change by itself: `undo()` takes the newest step.

## What can't be undone

| Change | What happens to the history |
|---|---|
| metadata, standard fields and your own keys | not a step; earlier steps stay |
| ``FormCapability/setButtonImage(_:image:)`` | not a step; earlier steps stay |
| ``SignatureCapability/addValidationInfo(_:)`` | not a step; earlier steps stay, unless `documentTimestamp` is set, which signs the file and ends it |
| an annotation change made with `history: false` | not a step; earlier steps stay |
| applying redactions | ends it: every earlier step is gone |
| completing a signature | ends it |
| ``FormCapability/repair(bakeAppearances:)`` | ends it |

After the last three there's nothing to go back to: redaction takes content out of the document, a signature
seals it and a repair rewrites the form's structure. Warn
before you apply redactions. ``HistoryCapability/canUndo()`` is `false` right after, and changes you
make later can be undone as usual.

## How long it lasts

The history lives as long as the document is open. Saving doesn't end it, closing does, and nothing of
it is in the saved file.

It keeps the last 100 steps. Change that with ``HistoryCapability/updateSettings(_:)``: the `limit` is
shared by every document the viewer opens, a value below 1 counts as 1, and a lower one trims the
history at the next change. A higher one costs memory, and it isn't a promise. For each document the
engine keeps at most 64 MB of what your changes replaced and 4,096 changes, and lets the oldest go
first. An undo is a change too, so about 2,048 steps can be undone in a row. Undoing one that's gone fails with
`.unavailable`.

``HistoryCapability/clear()`` forgets every step.

## Who can undo

The history holds only the changes made in this viewer. A change that arrives through sync isn't a step
here, so nobody undoes someone else's work.

## Show it

``HistoryCapability/undoLabel()`` and ``HistoryCapability/redoLabel()`` name the next step, for a
tooltip. A ``HistoryChangeLabel`` is a translation key with values, not text to show. Pass the
i18n capability as `translator:` and `EmbedPDFModels`' `HistoryModel` translates it, once you add a string for each
label's `key`, such as `annotation.create`, to your language packs: the package ships none, and shows "Undo change" instead. The model puts skipped parts
in its `notice` and failures in its `error`. `EmbedPDFUI`'s `HistoryControls` are the two buttons, with Command-Z and
Shift-Command-Z. <doc:GettingStarted> adds them to a reader.

## Conflicts and retries

The last write wins. No edit takes the value you expect to find, so you can't have a change refused
because someone else got there first: read again and compare before you write. There's no operation id
to pass either. After an error that leaves you unsure whether an edit landed, read the document before
you try again, or you may create the same thing twice.
