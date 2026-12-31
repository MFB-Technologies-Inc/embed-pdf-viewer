# Copying fields

Copy a question for a new answer, show the same initials in two places, or ask for fresh initials
on each page. For copies between documents, use a bundle as in <doc:FormData>.

## Copy a question below the original

> Important: With no `offset`, both `duplicate` and `duplicateWidgets` move the copy zero points.
> On the same page it covers the original exactly. Check the returned fields before you try again.

Start with the open document's ``FormCapability`` from <doc:BuildingForms> and the text field
you showed the user. Check that there's room below it. For a box 24 points high, moving down
36 points leaves a 12-point gap. Positive `x` moves right and positive `y` moves down.

Keep the document open and serialize edits through the check and the write. A refresh can't
prevent a later edit. Handle ``PDFError/Code/permissionDenied`` even after `canDesign()` passes.
Use `widget(_:)` to check placement separately. The field record omits the bounds of its boxes.

@Snippet(path: "EmbedPDF/Snippets/CopyingFields/CopyAQuestion")

On `.checkSource`, reload the field. On `.review`, inspect the result before making more copies.
On `.made`, use the returned field's name. A copy stays under its parent, so `billing.name`
becomes `billing.name_2` if that's free. It keeps the settings, including the assignment,
purpose, placeholder and default. You need permission to give that assignment. A reset can bring
back the original default even when you leave out the current answer.

For a radio group, decide whether you want a new question or another choice.

| You want | Pass | What you get |
|---|---|---|
| A separate question | Field refs to ``FormCapability/duplicate(_:options:)`` | A new field with its boxes for each ref. A radio group keeps its buttons and their export values |
| Another radio choice | A button's annotation ref to ``FormCapability/duplicateWidgets(_:options:)`` | A button in the same group. With two buttons, the search for a free export value starts at `Choice3` |
| Some boxes of any other field | Their annotation refs to `duplicateWidgets` together | One new field with those boxes |

For a specific radio value, use `addWidget` with `exportValue` instead. The form picks the internal
`onState`. It reuses the state for an existing value. For a new value it uses the lowest free
number from zero when `hasValuesList` is true, otherwise the value itself.

Each box stays on its own page unless you set `page` in `FormDuplicateOptions`. That puts them
all on one page, at their original distances from its top left plus the offset. Check for overlap
when copying from several pages. In design mode, `selection.canDuplicate()` also requires
`doc.forms.modify` for selected form boxes. See <doc:AnnotationTools> for the selection's offset.

By default the new fields start without answers. Before using `values: true`, see <doc:FormData>
for the risk of changing a checkbox answer when several boxes have different values. That option
brings current values and button pictures along. A signature field always arrives unsigned.

### Match the copies to the originals

Check `droppedJson` even when the counts match. Copies and repeats keep each box's look, flags
and supported actions. Without `doc.forms.script`, custom scripts, submissions and URI links
are omitted. Built-in date and time formats still come along. See <doc:FormData> for the reasons,
including unsupported actions. Show what was copied and what was left out.

`duplicate` returns the new `fields` in input order, with no map of old refs to new ones.
Match by position only after checking the count and omissions. An unsupported field can drop
out and shift the rest. For `duplicateWidgets`, match the returned `widgets` to the input boxes
in the same way. Its `fields` also includes groups that gained buttons. A missing source ref
throws ``PDFError/Code/notFound``.

The default limit for `duplicate` is 10,000 input field refs per call. Even a repeated ref
counts again. Swift has no setting to raise it. Exceeding it throws
``PDFError/Code/invalidInput`` before any copies are made.

## Show the same initials in a second place

Use ``FormCapability/addWidget(to:_:)`` when one mark should appear twice. Choose a clear spot on
the second page. A new box inherits the last box's layout even on an ordinary push button. Ask
for `.image` explicitly to show just the picture.

@Snippet(path: "EmbedPDF/Snippets/CopyingFields/ShareInitials")

If the placement check fails, inspect the page before retrying. The box may already be there.

If you later detach a box with `removeWidget(_:from:)`, its old appearance can still show on
the page. It has no value of its own, takes no input and no longer follows the field. To remove
it from the PDF, use `deleteWidget(_:)` after showing the user which box will go. A successful
deletion returns `nil` for a detached box. Trying to delete a widget directly as an annotation
throws ``PDFError/Code/invalidInput`` when the request reaches the engine, even in design mode.

A field left without boxes stays in the form. Give `addWidget` a page and bounds to show it
again. See <doc:BuildingForms> for fields that share a PDF object with their only box.

## Ask for separate initials on each page

Start with one image field in the footer. Pass the destination pages in the order you want the
copies back. Leave out the original page. This example asks for one independent field per
destination. If the original is required, each copy needs its own picture to satisfy that
requirement.

@Snippet(path: "EmbedPDF/Snippets/CopyingFields/RepeatInitials")

``FormCapability/canRepeat(_:)`` checks design permission and looks for a field of a known kind
with a box on a page. Signatures don't qualify. Repeating a signature, an unknown kind or a field
with no box on a page throws ``PDFError/Code/invalidInput``. A missing field or destination
page throws ``PDFError/Code/notFound`` before the repeat adds anything.

### Choose which pages share an answer

``FormCapability/repeat(_:options:)`` uses every box on the page of the field's first box.
It adjusts each box's position and rotation so the text reads the same way on a turned page.
On smaller pages it moves boxes in and trims any that are too large. Review the fit.

| `repeatAs` | Pages skipped | What changes |
|---|---|---|
| `.fields` (default for image fields) | The source page only | Each destination gets a new name, the original settings (including assignment, purpose and placeholder), look and permitted scripts, and no answer or picture. Running it again adds another set |
| `.boxes` (default for other eligible fields) | Every page already showing this field | The new boxes share one answer. An image field shows the same picture in every box whose layout displays it |

With `.boxes`, checkboxes and radio buttons keep their export values and on-states even with a
PDF values list. Check `radiosInUnison` in the returned group's `detail`. It must be true
for buttons with the same answer to switch together after the repeat.

With `pages: .all`, the engine uses the pages present when it applies the change, including
pages added just before it. If the initial check finds no work, the plugin sends no change.
Each page counts once. The default limits are 2,000 destination pages after skips and 10,000
new fields and boxes combined. Exceeding either throws ``PDFError/Code/invalidInput`` and makes
nothing. For longer forms pass smaller page lists. Five boxes and one field per page fit
1,666 destinations in one call.

### Check each batch before continuing

Show progress while you wait. Repeats appear when the engine answers. Keep the requested mode
with each batch, since `FormRepeatResult` doesn't include it. Read `droppedJson` once per batch.
It lists each omission once, even if it affects every page.

| Result | `fields` | Events |
|---|---|---|
| Independent fields | New fields in destination order | One `.fieldCreated` per new field |
| Shared boxes | The original field as it is now | One `.fieldUpdated` |
| No eligible destination | Empty, as is `widgets` | Neither |

`widgets` lists the new refs page by page. If adding boxes splits a field and its only box
into separate PDF objects, the first ref is the original box under its new identity. Replace
the old box ref before you count the additions. `widgetsJson` has the rows in the same order.

On `.checkRequest`, check the source field and page list. On `.review`, stop and show which
pages got copies. Even if a call throws or you cancel, a write may have taken effect. Wait
for pending changes to settle, call `refresh()` and check that `status()` is `.ready` before
deciding which pages still need copies.

## Check which copies survived undo

With history enabled, each batch that changes the form is one step. After the `.undone` event
confirms the undo, check the refs you kept from a repeat as fields. Even a `skipped` count
of zero can leave copies behind. The count includes a repeat only when the whole operation
was left alone. See <doc:UndoAndRedo> for handling a failed undo.

@Snippet(path: "EmbedPDF/Snippets/CopyingFields/CheckRepeatUndo")

Undo leaves an independent copy whose field or boxes have changed since the repeat. For shared
boxes, a change to the field or any new box can leave the whole set in place. Redo skips a
field whose page is gone or whose name conflicts. The same name check applies when undoing a
field deletion. A field named `billing.name` can't come back alongside another `billing.name`,
its parent `billing` or a child such as `billing.name.first`.

If a settings panel still points to a copy that undo removed, `fieldSettings(_:)` returns
`nil`. Use the panel in <doc:BuildingForms> with a fresh selection.
