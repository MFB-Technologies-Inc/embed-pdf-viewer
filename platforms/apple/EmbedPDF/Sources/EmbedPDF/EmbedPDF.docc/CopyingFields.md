# Copying fields

Copy a question for a new answer, show the same initials in two places, or ask for fresh initials
on each page. For copies between documents, use a bundle as in <doc:FormData>.

Enable `interaction()` and `form(FormConfig())`, open the PDF and get its ``FormCapability``
as in <doc:BuildingForms>.

## Copy a question below the original

> Important: With no `offset`, both `duplicate` and `duplicateWidgets` move the copy zero points.
> On the same page it covers the original exactly. Check the returned fields before you try again.

If a call throws or you cancel it, the copy may already exist. Wait for pending edits to finish,
call `refresh()` and check that `status()` is `.ready`. Inspect the page before trying again.
If you can't read the form, stop. Keep the document open and serialize edits through the final
check. Handle ``PDFError/Code/permissionDenied`` even after `canDesign()` passes.

Refresh the text field you showed the user (`question`) and check that it hasn't changed.
For its only box, read the annotation ref (`original`) and `page`. Call `widget(_:)` with that
ref to get the `source` box and check its page. The field record omits the bounds.

Get the current `PageInfo` with `try await viewer.page(page, in: document)`. Stop if the page
is missing. Check that there's room below the box as shown. For a box 24 points high on the
displayed page, moving down 36 points leaves a 12-point gap. For taller boxes, increase the 36-point move.

`duplicate` takes an offset in unrotated page space, where positive `x` moves right and positive
`y` moves down. Use `geometry` to move the displayed box down and convert the target back to page
space. Keep the page rotation fixed through the check.

The placement checks here and in the shared initials example allow a difference of 0.01 point
in position or size. The engine rounds PDF box edges. Far from the PDF origin, rounding alone
can exceed that threshold. Inspect the existing copy before trying again.

@Snippet(path: "EmbedPDF/Snippets/CopyingFields/CopyAQuestion")

On `.checkSource`, reload the field. On `.review`, inspect the result before making more copies.
On `.made`, use the returned field's name. A copy stays under its parent, so `billing.name`
becomes `billing.name_2` if that's free. It keeps the settings, including the assignment,
purpose, placeholder and default. You need permission to give that assignment. A reset can bring
back the original default even when you leave out the current answer.

Each box stays on its own page unless you set `page` in `FormDuplicateOptions`. That puts all
the boxes on one page, at their original distances from the unrotated page's top left plus the
offset. Check for overlap, especially when the pages have different rotations. In design mode,
`selection.canDuplicate()` also requires `doc.forms.modify` for selected form boxes.
See <doc:AnnotationTools> for the selection's offset.

By default the new fields start without answers. Before using `values: true`, see <doc:FormData>
for the risk of changing a checkbox answer when several boxes have different values. That option
brings current values and button pictures along. A signature field always arrives unsigned.

### Copy a group or add a choice

For a radio group, decide whether you want a new question or another choice.

| You want | Pass | What you get |
|---|---|---|
| A separate question | Field refs to ``FormCapability/duplicate(_:options:)`` | A new field with its boxes for each ref. A radio group keeps its buttons and their export values |
| Another radio choice | A button's annotation ref to ``FormCapability/duplicateWidgets(_:options:)`` | A button in the same group. With two buttons, the search for a free export value starts at `Choice3` |
| Some boxes of any other field | Their annotation refs to `duplicateWidgets` together | One new field with those boxes |

For a specific radio value, use `addWidget` with `exportValue` instead. The form picks the internal
`onState`. It reuses the state for an existing value. For a new value it uses the lowest free
number from zero when `hasValuesList` is true, otherwise the value itself.

### Match the copies to the originals

Before copying whole fields, check that each box has an annotation ref and that `widgets(of:)`
returns every box with those refs. A box the form can't locate can be missing from the copy
without an entry in `droppedJson`.

`duplicate` returns new `fields` in input order, without a map of old refs to new ones. Check
`droppedJson`, the field count and each field's boxes before matching by position. An unsupported
field can drop out and shift the rest.

Give `duplicateWidgets` each annotation ref once. Repeating a ref can give you the same copy
twice in the result. Check that the returned `widgets` are distinct and match the number and
order you requested. Its `fields` also includes radio groups that gained buttons. A missing
source ref throws ``PDFError/Code/notFound``.

Copies and repeats keep each box's look, flags and supported actions. Without `doc.forms.script`,
the form omits custom scripts, submissions and URI links. Built-in date and time formats still
come along. See <doc:FormData> for the reasons, including unsupported actions. Show what was
copied and what was left out.

The default limit for `duplicate` is 10,000 input field refs per call. Even a repeated ref
counts again. Swift has no setting to raise it. Exceeding it throws
``PDFError/Code/invalidInput`` before any copies are made.

## Show the same initials in a second place

Start with an image field whose only box displays its picture. A caption-only box can hold
initials without showing them. Read the current field (`current`) and its box on the first page
(`home`). Check that `layout` is present and isn't `.caption`. Keep the field's `hasImage` value.

Use ``FormCapability/addWidget(to:_:)`` to show the same picture on another page. Choose a clear
spot on that page. The sample sets and checks `bounds` in unrotated page space. If you choose
a rectangle on the displayed page, convert it with the destination page's `geometry.toPage(_:)`.

A new box inherits the last box's layout even on an ordinary push button.
Set `.image` to show the picture alone.

@Snippet(path: "EmbedPDF/Snippets/CopyingFields/ShareInitials")

If the call throws or the placement check fails, wait for pending edits and refresh the form.
Check both pages before retrying. The second box may already be there even if rounding
puts it outside the example's tolerance.

If you later detach a box with `removeWidget(_:from:)`, its old appearance can still show on
the page. It has no value of its own, takes no input and no longer follows the field. To remove
it from the PDF, use `deleteWidget(_:)` after showing the user which box will go. A successful
deletion returns `nil` for a detached box. Trying to delete a widget directly as an annotation
throws ``PDFError/Code/invalidInput`` when the request reaches the engine, even in design mode.

A field left without boxes stays in the form. Give `addWidget` a page and bounds to show it
again. See <doc:BuildingForms> for fields that share a PDF object with their only box.

## Ask for separate initials on each page

For separate initials, start with an image field that still has one box in the footer.
If you tried the shared initials example, use a different field or undo that change first.

Read the current field (`current`) and use its only box's ref (`sourceRef`) to check that the
box has a `layout` other than `.caption`. Each copy inherits that layout. Check the space on
every destination page. List each destination once in `pages`, in the order you want the copies
back. Leave out the original page.

Running this example twice makes two sets of independent fields. Each layout check
costs one widget read per destination. If the original is required, each copy needs its own
picture. `validate()` lists the empty required copies this session may fill. A copy assigned to
someone else may still be empty.

@Snippet(path: "EmbedPDF/Snippets/CopyingFields/RepeatInitials")

``FormCapability/canRepeat(_:)`` checks design permission and looks for a field of a known kind
with a box on a page. Repeating a signature, an existing field of unknown kind or a field with
no box on a page throws ``PDFError/Code/invalidInput``. A missing field or destination page
throws ``PDFError/Code/notFound`` before the repeat adds anything. If a ref no longer belongs
to the form, `fieldSettings(_:)` returns `nil`. Reload the selection as in <doc:BuildingForms>.

### Choose which pages share an answer

``FormCapability/repeat(_:options:)`` takes the first box it can locate and repeats the boxes
it finds on that page. First check that every box has an annotation ref and that `widgets(of:)`
returns all the boxes in field order. Stop if one is missing. It can change the source page or
leave a gap in every copy without an entry in `droppedJson`.

The form adjusts each box's position and rotation so the text reads the same way on a turned page.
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
It lists each omitted action once, even if it affects every page. For each eligible
destination, check that the number of new boxes matches the field's box count on the source page.

| Result | `fields` | Events |
|---|---|---|
| Independent fields | New fields in destination order | One `.fieldCreated` per new field |
| Shared boxes | The original field as it is now | One `.fieldUpdated` |
| No eligible destination | Empty, as is `widgets` | Neither |

`widgets` lists the new refs page by page. If adding boxes splits a field and its only box
into separate PDF objects, the first ref is the original box under its new identity. Replace
the old box ref before you count the additions. `widgetsJson` has the rows in the same order.

For example, share a text field (`current`) with one other page. Start with one box on `home`
and check its ref (`old`) with `widget(_:)`. Choose a different destination (`page`). Keep
`original` as the current ref for the first box and count only `added` as new.

@Snippet(path: "EmbedPDF/Snippets/CopyingFields/RepeatBoxes")

On `.checkRequest` or `.checkSource`, check the source field and page list. On `.review`, stop
and show which pages got copies. If a batch fails or you cancel it, wait for pending edits,
refresh the form and confirm it's ready. Retry only pages you verified still need copies.

## Check which copies survived undo

With history enabled, each batch that changes the form is one step. For `.fields`, keep the
returned fields. After the matching `.undone` event, refresh the form and look for their refs.
Even when `skipped` is zero, some copies can remain. The count includes a repeat only when the
whole operation was left alone. For `.boxes`, keep the added widget refs instead and check which
ones still belong to the original field. See <doc:UndoAndRedo> for handling a failed undo.

@Snippet(path: "EmbedPDF/Snippets/CopyingFields/CheckRepeatUndo")

Undo leaves an independent copy whose field or boxes have changed since the repeat. For shared
boxes, a change to the field or any new box can leave the whole set in place. Redo skips a
field whose page is gone or whose name conflicts. The same name check applies when undoing a
field deletion. A field named `billing.name` can't come back alongside another `billing.name`,
its parent `billing` or a child such as `billing.name.first`.
