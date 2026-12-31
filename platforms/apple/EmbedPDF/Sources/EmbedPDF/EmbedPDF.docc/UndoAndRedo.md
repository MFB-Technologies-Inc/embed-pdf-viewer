# Undo and redo

Undo and redo a document's changes, and know which changes can't be undone.

Turn a page in a private copy, undo the turn and check the page's rotation. Pause other edits
and history commands while you wait. History events don't identify the caller.

Here `data` holds the bytes of a PDF you've read.

@Snippet(path: "EmbedPDF/Snippets/UndoAndRedo/UndoAndWaitForIt")

`canUndo()` includes pending changes. If the engine refuses the original edit, its undo can
produce no event. Limit the wait. A timeout leaves the result unknown and the undo can still
finish. Check the document and history before you try again.

``HistoryCapability`` needs `history()` in the viewer's configuration. All plugins share
one history per document.

## Undo a step

``HistoryCapability/undo()`` and ``HistoryCapability/redo()`` return when the viewer submits
the step. Most changes appear immediately. Imported annotations, inserted PDF pages and
the annotations and fields affected by a page edit can appear later.
``HistoryCapability/events`` delivers `.undone` when the engine applies the step or
`.undoFailed` when it refuses.
With nothing to undo, ``HistoryCapability/undo()`` does nothing and no event arrives, so check
``HistoryCapability/canUndo()`` before you wait for one.

Lists can still be stale when `.undone` arrives. Wait for ``AnnotationCapability/whenSynced()``
and check that `status()` is `.ready`. An insert or copy of pages can return before the
form lists the new fields. Subscribe to the form's events before editing and read again on
`.resynced`, or call ``FormCapability/refresh()`` before reading. Check for `.ready` on the form too.
Refresh signatures with ``SignatureCapability/refresh()`` and bookmark destinations with
``OutlineCapability/refresh()``. Check each capability's `status()` for `.ready`. If
``OutlineCapability/isIncomplete()`` is `true`, tell the user that some bookmarks couldn't
be read. Keep failed reads unavailable.

Check `skipped` on `.undone` and tell the user when it's nonzero. An update to a missing
annotation or field counts as a skipped operation. Restoring only some properties can count
as one too. A zero count doesn't guarantee every page or field was restored. Check each one.

Undo compares current values with what the change left. A value changed and then set back
can still be undone.

| What you undo | What can stay |
|---|---|
| An annotation or field update | A missing target stays gone. Where the engine can compare individual properties, later changes to those properties stay. |
| An annotation reorder | Undo moves an annotation only if the same annotation is still immediately below it, or it was left at the bottom and is still there. It goes above the nearest surviving annotation that used to be below it, or to the bottom. |
| A new annotation or field | An annotation changed or answered through sync or with `history: false` stays. A changed field or widget can also keep a new field in place. |
| A new bookmark | It stays if someone changed it or added children. |
| A page edit | Undo skips a different rotation or a move whose preceding page changed. An inserted page stays if its contents changed, including a new annotation, or removal would leave no pages. |
| An attachment | A removed file stays out while another file occupies its key. Undo removes an added file only if the file under that key still matches the one added. The key can differ from the displayed name. |

Undoing a field repeat can leave some copies behind even when `skipped` is zero.
See <doc:CopyingFields>.

When the captured objects still match, undo can restore the original annotation objects,
including their appearance. Undoing a deletion brings back the same ref, replies and author.
The file has the original stacking order, but ``AnnotationCapability/list(_:)`` and
``AnnotationCapability/hitTest(at:on:)`` treat the restored annotation as frontmost until
you call ``AnnotationCapability/refresh()``.

Check `reason` on `.undoFailed`. After `.refused`, other parts of the step may already
have gone through. Only refused parts return to their original stack. Read the document
and the next step before retrying. Undo requires permission for the reverse edit. Someone
who may add annotations but can't delete them can see `canUndo()` return `true` and still
get a refusal. After `.unavailable`, history drops that step and every earlier one.

## What a step is

Most editing calls make one step. Deleting five pages or attaching three files in one
call makes one step for the batch. Typing in one place joins into one step. Scrolling, zooming and selecting
aren't changes, so they aren't steps. Some calls that find nothing to change aren't steps either, such as a reset of form fields that are
at their defaults. With the default `history: true`,
``AnnotationCapability/update(_:_:history:)-(AnnotationRef,AnnotationPatch,Bool)`` makes a step
even when the annotation already has those values. A reorder to the same place or setting the
same status can make a step too. Skip redundant page rotations,
page moves and bookmark updates too. They can leave an undo step with no visible effect.

A few calls make several steps:

| Call | Steps |
|---|---|
| ``AnnotationDraftsCapability/createFromSelection(tool:clear:)``, ``RedactionCapability/markSelection()`` | one for each page. `.insertText` makes one caret, so one step |
| ``RedactionCapability/markMatches(_:on:)`` | one for each match |
| ``RedactionCapability/unmark(_:)``, ``RedactionCapability/clearPending()`` | one for each mark |
| ``StampCapability/place(_:in:onPages:center:targetWidth:rotation:)`` | one for each page |

So a highlight over three pages takes three undos. A call that makes 100 steps or more also pushes every
earlier step out of a history with the default limit.

You can't group calls into one step. If a later call fails, earlier edits remain with
their own undo steps. Prefer one batch call and check its result. You can't take back
an arbitrary earlier edit. `undo()` takes the newest step.

## What can't be undone

| Change | What happens to the history |
|---|---|
| metadata, standard fields and your own keys | not a step; earlier steps stay |
| ``FormCapability/setButtonImage(_:image:)`` | not a step; earlier steps stay |
| ``SignatureCapability/addValidationInfo(_:)`` | No undo step. Earlier steps stay unless the call adds a document timestamp, which ends the history. |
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
engine keeps up to 64 MiB of captured data and 4,096 change outcomes. The oldest go first.
Undo records what it replaces too. Large undos can exhaust the byte budget before you reach
the earliest step. Even with tiny edits and a raised history limit, undoing about 2,048
consecutive changes can displace the older ones. An expired step fails with `.unavailable`.

``HistoryCapability/clear()`` forgets every step.

## Who can undo

The history holds only the changes made in this viewer. A change that arrives through sync isn't a step
here. Anyone using the same viewer shares its local history.

## Show it

``HistoryCapability/undoLabel()`` and ``HistoryCapability/redoLabel()`` name the next step, for a
tooltip. A ``HistoryChangeLabel`` is a translation key with values, not text to show. Pass the
i18n capability as `translator:` and `EmbedPDFModels`' `HistoryModel` translates it, once you add a string for each
label's `key`, such as `annotation.create`, to your language packs: the package ships none, and shows "Undo change" instead. The model puts skipped parts
in its `notice` and failures in its `error`. `EmbedPDFUI`'s `HistoryControls` are the two buttons, with Command-Z and
Shift-Command-Z. <doc:GettingStarted> adds them to a reader.

## Conflicts and retries

Ordinary edits don't take an expected value. Read again before writing, though someone can
still edit between the read and the write. After an uncertain result, check the document before
retrying or you may create a duplicate.

For annotation and form field bundles, put a fresh `opId` of 1 to 255 visible ASCII characters
in `optionsJSON` on the first attempt. Reuse it only for the same bundle and options.

Wait for the first attempt to settle. While it's pending, another call with that ID can throw
``PDFError/Code/invalidInput``. While the open document retains the outcome, the same change
gets its earlier result or refusal. A different change under that ID throws
``PDFError/Code/invalidInput``. After 4,096 newer outcomes or a reopen, the import can run again.

A retry can send events again. The original result can be partial or stale. Check the returned
items and the current document before updating your records.

Annotation events omit the ID. Check `droppedJson` for missing items or properties. A fresh
import can duplicate unnamed or stamped annotations or report `name-conflict` for existing names.
Form field creation events include the ID in the transaction. See <doc:ImportingAnnotations>
and <doc:FormData>.
