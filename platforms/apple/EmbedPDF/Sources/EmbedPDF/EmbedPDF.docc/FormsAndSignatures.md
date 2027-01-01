# Forms

Read a PDF's form fields, fill them in, check them, and add your own interface to them.

Import `EmbedPDF` and `Foundation`. Supply the PDF bytes as `data`. This example starts a
dedicated ``PDFViewer``, fills an empty `billing.name` in a fresh copy of a known form and
destroys the viewer when done. If you restrict permissions, allow `doc.download` to save.
Keep the original until you've checked the new PDF bytes.

@Snippet(path: "EmbedPDF/Snippets/FormsAndSignatures/FillAForm", slice: "fill")

``PDFViewer/form(for:)`` gives you a ``FormCapability`` over the document's AcroForm.
The first read starts after opening. During that read ``FormCapability/status()`` is
`.loading` and ``FormCapability/fields(_:)`` is empty. Await ``FormCapability/refresh()``
to request a fresh read and require `.ready` before relying on it.

An empty list alone doesn't mean there's no form. `.idle` means the read hasn't started,
`.forbidden` means the session lacks `doc.forms.read`, and `.error` means the read failed.
Offer to retry a failed read. Before the first successful read, `fields(_:)` is empty and
``FormCapability/validate()`` can report a valid form. After a later failure both can
still reflect an earlier read. Look for `.ready`, an empty list and `formKind` of `.none`.

See <doc:BuildingForms> to create or change fields and <doc:CopyingFields> to copy or
repeat them. <doc:FormData> moves answers or whole forms between documents.

To show an existing form in a reader, start with “Show the form in your app”. To fill it
from your own data, continue with “Read the form”. Before saving either one, follow
“Check what's filled in”.

## Read the form

``FormCapability/snapshot()`` can be `nil` before the first read. A snapshot includes the
fields, calculation order and `needsAppearances`, a request for apps to draw the fields.
See `repair(bakeAppearances:)` in <doc:BuildingForms>. The `formKind` is `.none`, `.acroform`
or `.xfa`. The viewer doesn't run XML forms (XFA). You can use the regular fields alongside one.

Address a field by its full name with `FormFieldRef.fqn(name:)`, including parent names.
``FormCapability/field(_:)`` returns `nil` for a missing name. A write with
``FormCapability/setValue(_:for:)`` throws ``PDFError/Code/notFound`` for it.
Prefer the field's own `fieldRef` once you have it, since a rename changes the name.

`fields(_:)` takes a `FormFilter` with any combination of `family`, `page` and `name`.
For signature fields on one page, pass `FormFilter(family: .signature, page: page)`.

| `FormField` | What it says |
|---|---|
| `family` | `.text`, `.checkbox`, `.radio`, `.combobox`, `.listbox`, `.pushbutton`, `.signature` or `.unknown` |
| `alternateName` | The name people should see, also read out by VoiceOver |
| `required`, `readOnly` | What the form asks of the person filling it in |
| `noExport`, `mappingName` | Hints for form submission. ``FormCapability/exportValues()`` ignores `noExport`, but a bundle leaves the value out: <doc:FormData> |
| `placeholder`, `purpose`, `format` | What an empty box says, what the field is for, and its date or time pattern. A `format` of `.other` is one only the PDF's own script knows |
| `assignment`, `groupId` | Who fills it in: one signer's group, anyone, or no one in particular |
| `lockedBy` | The signature that locked the field, `nil` when none did. `signatureIndex` says which. `source` is `.fieldMdp` for the lock in the signature and `.lock` for the one set on the field it signed. Locks made in other apps count too |
| `recovered` | The field shows on a page but was missing from the form's list. It fills in like any other |
| `detail` | The value and the settings of its family |
| `widgets` | The boxes it shows in. One field can have several, on several pages |

Besides the value, `detail` holds what a control has to know:

| Family | Also in `detail` |
|---|---|
| Text | `defaultValue`, `maxLength` (`nil` for no limit), `multiline`, `password`, and `comb` for one character per cell |
| Radio group | `noToggleToOff` prevents clearing the group. With `radiosInUnison`, buttons with the same export value and `onState` turn on together. Otherwise a write selects one button. |
| Dropdown | `defaultValue`, and `edit`: people may type a value that isn't an option |
| List | `multiSelect`. `selectedValues` come in the order of the options, not in the order people chose them. `defaultValue` and `topIndex`, the first row in view, are only in `fieldsJson` |
| Push button | `takesImage` marks an image field, one people put a picture in. `hasImage` says whether there's a picture, which an ordinary button can have too |

An option has a `label` to show, a `value` to store, and `selected` when it's chosen now.

A checkbox or radio button's `toggle.exportValue` identifies the answer. Its `onState` names
the checked appearance and can differ from the export value. For a choice, the viewer finds
the first box with that export value, then selects the first box with its `onState`. Different
answers need distinct export values and distinct `onState` names.

The annotation's `appearanceState` (`/AS`) selects an appearance. In the field's `fieldsJson`,
a write stores the checked appearance name or `Off` in `valueEntry`.
An imported PDF can use a different convention. Read each widget's `toggle.checked` to find
the selected boxes. `hasValuesList` says whether the PDF lists the export values separately.

Read the creator from `fieldsJson`. When the viewer has a ``SyncIdentity`` with a `userId`,
`createdBy` and `createdAt` can tell you who created a field and when. They can be null,
including for fields made elsewhere. `importedBy` identifies an importer who kept the
original creator. The engine writes these entries on fields, not on individual widgets.

The field doesn't record who filled it in or when. If you need that history, store an opaque user ID
and time in a protected record when you confirm a write.

A widget is one box of a field. ``FormCapability/widgets(of:)`` and ``FormCapability/widget(_:)`` give
its page, `bounds` in page points, optional `layout` and style in `fieldsJson`.
For click actions and a button's `caption`, read `snapshot()` and its `widgetsJson`.
``FormCapability/field(forWidget:)`` gives the field a box belongs to. All of this needs `doc.forms.read` only, not
`doc.annotate.read`.
For a tap handler of your own, ``FormCapability/widget(at:on:)`` answers which box is under a point of
the page, as a `FormWidgetHit` with the `field`, `bounds`, `frame` and `rotation`, or `nil`.

## Fill in a field

Render the page to see the current appearances (<doc:Rendering>). There's no single call
for every widget image in every state.

What you read and write depends on the family. Run the read, batch and validation examples
on a test form inside an `async throws` function with the ready `FormCapability` as `form`.
Show the answers and validation messages in the form. Keep them out of logs. The read example leaves
password values out of `answers`.

A checkbox field can have several boxes with different export values, such as "Yes" and "No".
Check each box's `toggle` before offering a choice. Different answers need distinct export
values and distinct `onState` names. If both boxes use the same `onState`, writing "No" can
select "Yes". Correct the form before accepting answers.

With distinct names, write `.value(value: "No")` to choose "No". Read the widgets again and
check each `toggle.checked` against the intended answer. `.checked(checked: true)` selects the
first box. The `exportValue` in the field's `detail` also describes the first box, even when
another is checked. See <doc:FormData> before moving these answers.

| Family | Read in `detail` unless noted | Write | Clear |
|---|---|---|---|
| Text | `value` | `.value(value:)` | `.value(value: nil)` |
| Checkbox with one box | `checked`, `exportValue` | `.checked(checked:)` | `.checked(checked: false)` |
| Checkbox with several boxes | Each widget's `toggle` | Check both names as above before writing an export value | `.value(value: nil)` |
| Radio group | `value`, `"Off"` for none | `.value(value:)` with a button's export value | `.value(value: nil)` or `.value(value: "Off")` unless `noToggleToOff` |
| Dropdown | `value`, `options` | `.value(value:)` with an option's `value` | `.value(value: nil)` |
| List | `selectedValues`, `options` | `.selectedValues(values:)` | `.selectedValues(values: [])` |
| Push button, signature | Picture or signature state | `setValue` throws ``PDFError/Code/invalidInput`` for these families | Use the picture or signature API |

@Snippet(path: "EmbedPDF/Snippets/FormsAndSignatures/FillEveryKind", slice: "read")

A value can appear while the write is pending. Check the result's `status`. A refusal
(`.rejected`) keeps the previous answer. For `.applied` or `.unchanged`, compare the returned
`field` with the answer you intended. With history enabled, a write and its calculations share one undo step.
After cancellation or failure, refresh and check the values before retrying.

The PDF stores the answer and draws it separately. `FormLayer` edits in a system font.
The PDF may embed only part of the field font. For missing characters the engine can try
registered fallbacks and a standard face matching the family, weight and slant. Times New
Roman maps to Times, Courier New to Courier and Arial to Helvetica. An unknown family uses
Helvetica for the standard substitute. Width can change and even an `.applied` answer can
show missing glyphs or blank text. Check the rendered page with the characters you expect.

The field's own limits still apply.

- Write an option's value. A label that isn't a value fails unless the dropdown accepts free text.
- Text longer than `maxLength` is cut to fit without an error.
- A list without `multiSelect` refuses two values.
- A wrong value type or unknown radio option throws ``PDFError/Code/invalidInput``.
- `readOnly` stops manual edits. Use permissions or groups to restrict writes from code.

### Write several answers

``FormCapability/setValues(_:)`` writes a batch as one undo step with history enabled. Check `failed` even if
the call returns. `applied` includes accepted entries that already held the value.
`skipped` is empty here, but an import can skip entries. Check all three lists and compare
the stored answers. This example uses a fresh test form with a single subscribe
box. It expects `en` before `fr` in the list's option order. Declare this error once for
both the batch and the validation example.

@Snippet(path: "EmbedPDF/Snippets/FormsAndSignatures/FillEveryKind", slice: "errors")

@Snippet(path: "EmbedPDF/Snippets/FormsAndSignatures/FillEveryKind", slice: "write")

`setValues` and `importValues` skip each field's keystroke and validation scripts, as a script
assignment does. When scripts run, the form recalculates once after the batch. Use
``FormCapability/validateValues()`` before relying on the answers.

### Put a picture in a button

Use ``FormCapability/setFieldImage(_:image:)`` for an image field, such as initials.
Pass PNG, JPEG or a one-page PDF, or `nil` to remove the picture. Check `hasImage` in the
returned field's `.pushbutton` detail. The box can report a picture while the write is
pending. You see it when the page renders again. Check the picture itself after replacement.

An imported button can have a normal icon (`/MK /I`) and a `FormWidgetRecord.layout`.
That can give you `hasImage` without `takesImage`. `setFieldImage` rejects such a button
with ``PDFError/Code/invalidInput``. ``FormCapability/setButtonImage(_:image:)`` accepts
any push button and bypasses undo. Both calls need fill rights and refuse a locked field
with ``PDFError/Code/permissionDenied``. Ask ``FormCapability/canFill(_:)`` first.

The signature checker can count a change to just the picture in an unlocked button as
filling in the form. A signature that allows filling can stay valid. Save a copy and check
the signature again before replacing the original.

The caption, colors and layout are part of the design. Changing them breaks a level `2`
certification. See <doc:SignatureVerdicts#See-what-changed-since-a-signature>.

### Handle Submit

A submission doesn't appear in `form.events`. With the actions plugin, receive a permitted
submission through `form.submissions` or ``ActionSubmitHandler``. Both can receive it,
so send from one place only. A listener can make the action count as executed even if
you send nothing. See <doc:LinksAndActions>.

The `entries` are a copy taken for that submission. Later edits don't update them.
Check the names, values and exact HTTPS destination before sending. Refuse redirects.
A checkbox can submit its stored state name
instead of the export value you wrote. If the server expects export values, check the
answer against the widget selected at submission time. A submission omits `noExport` fields,
push buttons and signatures.

## Check what's filled in

> Important: Pause input before you save, export, submit or sign. Keep the answers you need
> outside the page view. Await `session.form?.commitDrafts()` and finish your own writes.
> Inspect `draft(for:)` on each edited box and compare the stored answers with what the person
> entered using ``FormCapability/value(of:)``. For a checkbox this tells you only whether any
> box is checked. With several boxes, check each widget's `toggle.checked`. Resolve differences
> before proceeding. An unloaded page or disabled box can lose refused text. Later operations
> can clear `error` or `lastRejection`. A completed commit or save can't tell you which edits landed.

Refresh, require `.ready` and check that the expected fields exist. Keep input paused through
the check and the operation it protects. If another edit arrives, check again.

@Snippet(path: "EmbedPDF/Snippets/FormsAndSignatures/FillEveryKind", slice: "validate")

Choose the check by what you need to know.

| Call | What you learn |
|---|---|
| ``FormCapability/validate()`` | An immediate count from the current view. `required` and `missing` cover fields this user may fill or sign, in page order. A read-only field or a family excluded by `fillable` can still be missing. |
| `validateValues()` without JavaScript | Required fields, plus recognized date and time checks against the pattern. No custom script rules. |
| `validateValues()` with JavaScript | Required fields, text keystroke rules and validation rules, even after writes with `FormValidation.none`. Display scripts don't validate. `invalid` lists refusals in page order with an optional `message`. Check both `missing` and `invalid`. |

These checks omit signature-locked fields. They also omit fields with purpose `date-signed`.
``FormCapability/prefill()`` and finishing a signature can supply that date. Verify it
separately. An empty field never appears in `invalid`. Avoid making an empty read-only
field required unless you supply its value.

Any nonempty text, a check, a selected radio button or option, a picture in an image field,
or a signature or drawn mark counts as filled. Clearing the last mark on an unsigned field
with ``SignatureCapability/clearField(_:)`` makes it empty again. The same test drives
`FormFillItem.empty` and navigation to empty fields.

`validateValues()` waits behind queued writes and checks one snapshot. It tries to load a
form that isn't ready and can throw if the read fails. Recheck values that came with the
PDF or through a batch. A rule comparing two fields doesn't run again just because the
other field changed. A rule that reads the clock can give a different answer tomorrow.

When there are script rules to check, the viewer runs document scripts afresh in a
separate engine. Rules in that check can share variables. The next edit keeps its own
script state. The check writes nothing, recalculates nothing and can return a rule's
alert as a message instead of showing it.

To show the first missing field, reveal a box before asking it to take focus. Import `EmbedPDFModels`
for `PDFReaderModel.Session`. This helper needs the stage plugin. A `nil` result says only
that the current list of missing fields is empty. Keep a record of failed writes as the
kiosk in <doc:FormData> does.

@Snippet(path: "EmbedPDF/Snippets/FormsAndSignatures/FollowAForm", slice: "goToMissing")

## Move between fields

In your Tab handler, call ``FormCapability/focusNext(_:)``. For Shift+Tab pass
`FormFocusNextOptions(backward: true)`. Without `from`, it continues from the current
or last box. With no previous box it starts at the first, or the last going backward.
Use `empty` to skip filled fields, including marked signatures. For required fields only,
use `missing`. Without `wrap`, reaching either end returns `false` and leaves focus where
it is. Your handler can move it outside the form.

``FormCapability/focus(_:options:)`` targets one field. Set `FormFocusOptions.widget` to
choose a particular box. `select` asks the control to select the text. `FormLayer` ignores it.

The PDF's `/Tabs` entry sets the order on each page.

| `/Tabs` | Order on the page |
|---|---|
| None, `A`, `W` or a value the engine doesn't know | As the page lists its fields, usually the order they were added |
| `R` | Rows from the top, each from left to right |
| `C` | Columns from the left, each from top to bottom |
| `S` | The document's tags, then the fields without a tag as the page lists them |

Rows and columns are those of the page before its rotation. Fields this person can't fill in are passed over, and a
radio group is one stop on each page. No call reads or changes `/Tabs`. For an order of your own, call
``FormCapability/focus(_:options:)`` with the field you want next.

| Result | What to do |
|---|---|
| `false` | No eligible stop was reached. A missing or ineligible target can return `false` without throwing. |
| `true` | Check ``FormCapability/focusedField()`` or `.focusChanged` for arrival. With the stage plugin a scroll can leave the request pending for up to 2 seconds while the target attaches. |
| Error | Stop using a closed document's capability. |

Only text editors take focus in `FormLayer`. For custom controls register a target for
every visible stop. A missing target can stop navigation, even when a later box could
take focus. Have a mounted target decline with `takesCursor()` when it should be skipped.

### Move through a radio group

Use ``FormCapability/moveInGroup(_:backward:)`` for arrow keys. It wraps through the visible
buttons in Tab order, the same order `inGroup.position` counts from 1. A group needs at least
two buttons. A `true` result starts the move. The viewer attempts the selection and calls
the button's click action when the write settles, even if it fails. Don't call `activate`
again. Check the selected value separately and follow the actions plugin's events where
available.

## Calculations, formats and rules

The default, `FormConfig(validation: .scripts)`, uses the actions plugin's JavaScript
engine when enabled (<doc:LinksAndActions>). The setting controls writes here. The PDF
keeps its scripts, so another viewer can still run them during editing.

| Single value write | What runs |
|---|---|
| JavaScript on | Text keystroke scripts, validation, calculations, then formatting. Scripts can see other pending edits. |
| No JavaScript | The viewer checks and formats recognized dates and times. Totals don't update. A format of `.other` adds no restriction. |
| `validation: FormValidation.none` | No field scripts or date and time checks. Even arbitrary text can pass a date field. Family and permission checks still apply. |

The first `.focus` reported through `notifyWidgetEvent` can start the engine for a form
with scripts. Document opening scripts may have started it already. Otherwise the first
write can do that work. A form with no field scripts doesn't start it for these checks.
With the default validation and no script engine, the form plugin warns once when it
tries to use scripts. By default the warning goes to standard error.

> Note: Write `FormValidation.none` and `FormFillable.none` in full. Both settings are optional, so a bare
> `.none` is Swift's `Optional.none`: it means the default in a `FormConfig` and no change in a
> `FormSettingsPatch`. The compiler only warns.

A refused value comes back with the status `.rejected`. The old value stands, and
`.validationRejected` names the field. Without JavaScript, its `messages` has a reason to show: the date or time doesn't
fit its format. With JavaScript on, don't show `messages`. It's usually empty, and otherwise holds technical notes, such
as `app.beep is not supported in v1`. The script's own message goes to the `alert` of your ``ActionUiHandler``,
or to your ``ViewerAlertPresenter`` when there is none (<doc:LinksAndActions>), so show a text of your own.

Only part of the scripting API is available. `app.beep` reports a diagnostic and continues.
Calling an undefined function can stop that script. An exception in a rule can leave a
value accepted, and a failed calculation can leave the old total. Watch
`.scriptDiagnosticReported` on the `events` of ``ActionsCapability``. Even `validateValues()`
can pass a broken rule without reporting the exception. Check critical values yourself.

A calculation can update a total in another group. A forbidden script write can instead
make `setValue` throw ``PDFError/Code/permissionDenied``. Refresh before trusting a value
you saw while the write was pending.

The scripts of a write share a budget, 50 ms by default (see `budget` in <doc:LinksAndActions>).
A timeout can make `setValue` or `validateValues()` throw. Look for failed entries in a
batch and check for skipped imports too. A failed recalculation during `reset` can leave
an empty result. Check the stored fields before continuing.

## Dates

A text field or dropdown can have a `format` of `.date(pattern:)` or `.time(pattern:)`.
See <doc:FieldFormats> for the pattern letters and how the viewer recognizes the PDF's
format scripts. A calendar day carries no time zone. Use the picker's zone to turn a
`Date` into text. The PDF uses lowercase `m` for months and uppercase `M` for minutes.
`DateFormatter` uses the reverse. Translate the pattern before formatting, as this
helper does for `dd/mm/yyyy`.

@Snippet(path: "EmbedPDF/Snippets/FormsAndSignatures/AddToFormFields", slice: "pattern")

Check the stored text before sending it. A single write can keep `3 March` as typed and
display a formatted date. The built-in parser supplies the current year or month and
defaults the day to 1. Even `99` or `junk` can pass `yyyy-mm-dd`. One supplies a year and
the other contains `Jun`. Parse the complete answer yourself when you need an exact date.

| Where you write | What to expect |
|---|---|
| Text field with JavaScript | Its own scripts decide what passes. Use a format script to change the displayed text independently. Swift has no separate setter for appearance text. |
| Dropdown | The built-in date check uses the option label, or unmatched typed text in an editable dropdown. The stored option is its value. |
| Dropdown with JavaScript | The dropdown's keystroke script doesn't run. The viewer checks the pattern itself when it recognizes the corresponding date or time keystroke. A display script alone doesn't restrict free text. A separate validation rule can still refuse it. |
| `setValues` or `importValues` | Supply the intended display text. These calls skip the input date check and don't format each entry. Fields in the calculation order can still be formatted. |

## Show the form in your app

> Warning: If one checkbox field offers several answers, `FormLayer`, and so `PDFReaderView`,
> can check "Yes" when someone taps "No". Use a radio group for a question with several answers,
> or draw the controls yourself after checking both names as described in “Fill in a field”.

`PDFReaderModel(features: [.all, .forms])` puts a `FormLayer` on every page of a `PDFReaderView`.
Name `.forms` yourself, since `.all` leaves it out. In a `StageReaderView` you add the layer to the
page overlay. It draws a placeholder in empty fields, and a tint and an edge where the settings ask
for them. A tap opens a text editor, a menu or a list. A text editor keeps a draft
until you leave the box, tap Done or press Return in a single-line field. Leaving the page
can also start a write. Follow “Check what's filled in” before saving or closing the document.

``FormCapability/updateSettings(_:)`` changes how it looks. `FormConfig` takes `validation` alone, so make the other
changes once the first document is open. No event reports them: tell the rest of your app yourself.
Colors are CSS strings:

| `FormSettingsPatch` | Default | What it changes |
|---|---|---|
| `validation` | `.scripts` | Whether scripts and formats run |
| `fillable` | `.all` | Which kinds of field take input: `FormFillable.none` for a form to look at, `.kinds(families:)` for some |
| `fields.tint` | `0.16` | How strong the fill is |
| `fields.tintColor` | `nil` | The fill of fields in no group. `nil` leaves them without one |
| `fields.anyoneTintColor` | `#0891b2` | The fill of fields anyone fills in |
| `fields.border` | `nil` | An edge for fields that have none |
| `fields.required` | `nil` | The edge of a required field while it's empty |
| `fields.color` | `#1f2a44` | The color of text being typed |
| `fields.placeholder` | `rgb(31 42 68 / 0.55)` | The placeholder's color |
| `fields.background` | `rgb(255 255 255 / 0.92)` | What stands behind the text being edited, in controls you draw. `FormLayer` ignores it |
| `focus.color` | `nil` | The ring around the box with the cursor, in controls you draw. `nil` means your accent color. `FormLayer` ignores it |

Only boxes marked `yours` get a tint. They use the group's color, `anyoneTintColor` for a
shared field, or `tintColor` for an unassigned field. Set `tint` to 0 to turn tints off.
`clearAnyoneTintColor: true` makes shared fields use `tintColor`.

The layer draws a one-point edge in the tint color even without `fields.border`.
Without a tint, `fields.border` applies only to your boxes with no border of their own.
`fields.required` takes priority while a required box of yours is empty.

Leaving `.signature` out of `fillable` also prevents picking a signature box in the layer.
Disabled controls can still run click actions. Enforce write restrictions with permissions
and action restrictions with the actions policy. `fillable` leaves `canFill(_:)` unchanged.

``FormCapability/setGroups(_:)`` gives signers session names and colors. Repeating the
same list sends no event. For a legend, add “Anyone” yourself in `anyoneTintColor`.
``FormCapability/groups()`` lists only the groups. See <doc:SigningFlow>.

### What you can't change

`FormLayer` turns the controls with the field and page. The system menu and list popover
keep their own size at every zoom. A dropdown opens upright and offers no free typing
even when editable. The layer has no focus ring or text content type for saved names
and email addresses. To remove a picture, provide a button that calls `setFieldImage`
with `nil` while `hasImage` is true.

You can't replace just one control inside the layer. To style a dropdown's list or
replace a checkbox with a switch, draw your own controls. For a calendar or a label
beside a field, keep the layer and add an overlay.

The layer supplies VoiceOver with the field's `alternateName` or name, the group's
label when available even on another person's disabled field, and any hint. It gives
a password box an empty accessibility value. A radio button includes its option, such
as “plan: monthly”, but omits its position. Include “Required” in `alternateName` when needed.

### Put your own views on a field

A `PDFReaderView` page overlay sits above the form. Tags keep their size as you zoom,
so leave room at page edges. You can show a signer's name from `groupId`, a check mark
for a filled field or a tag on each empty required box.

For these views, import `SwiftUI`, `EmbedPDF`, `EmbedPDFModels` and `EmbedPDFUI`.
This calendar accepts an empty text field with the exact date pattern `dd/mm/yyyy`.
Bind `day` to a date you keep with this field in this session. Start with today in the supplied
time zone. Set proposes the displayed day. Close hides the picker without changing the field.
The choice survives scrolling the page out of view.

Keep at most one `DeliveryProposal` for the field with its original session until the
person accepts or discards it. On acceptance, pause input, finish pending drafts and check
the answers before calling `apply()` once. Run one write at a time. `commitText(_:for:)`
updates the editor too. On cancellation, error or mismatch, keep the proposal for review.
Read the field again before creating a new proposal.

@Snippet(path: "EmbedPDF/Snippets/FormsAndSignatures/AddToFormFields", slice: "commit")

Use that proposal and `deliveryText(_:in:)` from “Dates” in the overlay. Pass the current
page, session and delivery field. Use `propose` to pass the choice to the document owner.

@Snippet(path: "EmbedPDF/Snippets/FormsAndSignatures/AddToFormFields", slice: "overlay")

For a single Next tag, pass the first field from `validate().missing`. Refresh the choice
after edits. Key the view by `ObjectIdentifier(session.reader)` and field so
requests can't carry over.
The button appears for an eligible text box on its page. For other kinds, reveal the box
as in “Check what's filled in”.

@Snippet(path: "EmbedPDF/Snippets/FormsAndSignatures/NextFieldTag", slice: "next")

For a Clear button, confirm the exact box and current answer, retain the original and
commit an empty string with `commitText(_:for:)`. Verify the empty text before restoring
focus. Keep helper buttons out of the form's focus targets. Use `.focusable(false)`
for a button that should also stay out of keyboard navigation. Keep an accessible way to
perform its action.

``FormCapability/widgetAnchor(_:)`` works without `FormLayer`. It gives one box's page
and bounds at that moment. Ask again after a move in design mode and remove the tag if
the anchor is `nil`. A field with several boxes needs an anchor for each.

### Draw every field yourself

Use ``FormCapability/widgets(on:)`` in SwiftUI, UIKit or AppKit. For a custom reader,
install the form plugin with `interaction()` and `form(FormConfig())` and omit the
built-in `.forms` layer. A view changes only the screen. The PDF supplies the appearance
for print and saved copies.

Import `SwiftUI`, `EmbedPDF`, `EmbedPDFModels` and `EmbedPDFUI`. This example edits one text
box. Create a `TextEdit` from a fresh item and keep it with its session when the page leaves
the screen. Identify the session by both viewer and document. Finish or resolve outstanding
work before switching documents or viewers, even when the document IDs match.

@Snippet(path: "EmbedPDF/Snippets/FormsAndSignatures/DrawATextField", slice: "write")

Add this extension to `TextEdit`. Pass the matching visible page, its page information and
the box's focus binding. The control uses a system font and a 12-point fallback for automatic
sizing. Supply your own comb layout. For repeated fields, share the draft by field and keep
a separate page, item and focus binding for each box.

@Snippet(path: "EmbedPDF/Snippets/FormsAndSignatures/DrawATextField", slice: "control")

Have `reportFocus` queue changes as in “Report focus changes”. Return in a single-line box
ends focus. On focus loss, pause input and other edits, await `write()` once, then report
blur. Queue the same transition if a focused page disappears. Skip duplicate transitions.
An accepted answer needs no second write. On failure or cancellation, keep the draft and
compare it with a fresh read before retrying with a new editor.

Read the visible items again when a page returns and after `.valueChanged`, `.fieldUpdated`,
`.fieldDeleted`, `.groupsChanged` or `.resynced`. Wait for pending writes. After a successful
write, recreate the editor from the fresh item before resuming input. For other updates,
replace the editor only if both `hasChanges` and `needsReview` are false. If a script, undo
or another box changed the field during editing, preserve both answers for review.
If the box disappeared, keep the draft off the page.

Use these members to decide which controls to show and what input to accept.

| `FormFillItem` | Use it for |
|---|---|
| `control` | Which control to draw, with its value, options and limits. See the next table |
| `fieldRef`, `annotationRef` | `setValue` takes the first. `activate`, `moveInGroup` and `attachFocusTarget` take the second |
| `bounds`, `frame`, `rotation` | Use `frame` and rotate about its center. At zero rotation `frame` equals `bounds` |
| `disabled` | Take no edits. Check `purpose` too. Never accept input for `date-signed`, even when enabled. Finishing can overwrite it. |
| `yours`, `required`, `empty` | Whether to ask this user for a value. `yours` is `true` when they may fill it in, it takes input, and it still takes a value: never for a plain button or a signed field |
| `canFill` | Permission and no signature lock, independent of `readOnly` and `fillable`. For a signature this tests signing rights. Ask `SignatureCapability.canSign(_:)` separately from `FormCapability.canFill(_:)`. |
| `groupId`, `assignment` | Whose field it is |
| `purpose`, `format` | What belongs in it, for example to pick a keyboard and a text content type, and the date or time pattern of a text box or dropdown |
| `placeholder`, `placeholderAlign` | Only empty boxes that are `yours` can show a placeholder. Center it for images and signatures. A drawn mark hides it even before signing, as does a mark preview. Use physical left and right within the box, including for right-to-left text. |
| `accent` | The color and strength of its tint, only while the box is `yours`. Fill the box with it, or it has none |
| `lookJson` | The author's `border`, `borderWidth`, `borderStyle`, `background`, `color`, `fontFamily`, `fontSize` and `textAlign`. Map the family name to an installed font. The item supplies no font file. |
| `label`, `hint` | Accessibility. `label` is the `alternateName` or else the full name, then the group's label or "Anyone". Only a `date-signed` field this user will sign has a `hint`, "Filled in when you sign" (<doc:Translations>) |

Choose a view from the control case.

| `control` | Draw | It holds |
|---|---|---|
| `.text` | A text box | `value`, `multiline`, `password`, `maxLength`, `comb` |
| `.toggle` | A radio button when `radio` is `true`, else a checkbox | `checked`, `exportValue`; `inGroup` for a radio button's `position` and `size` |
| `.choice` | A list when `list` is `true`, else a dropdown | `options`, `selected`, `multi`, `edit` |
| `.signature` | A signature box | `signed` |
| `.image` | An image field | `hasImage` |
| `.button` | Any other push button. A logo is one too | |

To make a replacement control zoom with the page, multiply its `frame` and
`fontSize` by the size `localRect(_:info:)` gives one page point, as the sample does. `rotation` is
clockwise, and the page's own turn comes on top. The page image shows the field as well, so give the control an opaque
background. If you render the pages yourself, `includeFormFields: false` leaves the fields out
(<doc:Rendering>).

Follow ``FormCapability/layerMode()`` when the tool changes. Take input in `.fill`. In `.show`, draw the
fields but let touches through to the tool. In `.design`, draw nothing, since the boxes are being moved.

VoiceOver needs two things from you that `FormLayer` leaves out: say when a field is `required`, and
use `inGroup` for "1 of 2" on a radio button.

### Handle a press

For a checkbox field with several boxes, `control` can report every box as checked when only
one is. Read each widget's `toggle` from ``FormCapability/field(_:)``. Different answers need
distinct export values and distinct `onState` names. If either is shared, correct the form
first. Otherwise, write the chosen box's export value, or `.value(value: nil)` to clear it.
Read the widgets again and verify the selection before accepting the answer.

For a single checkbox or a radio button, write the choice and inspect the result.
After a checkbox or radio press, run the click action once with ``FormCapability/activate(_:)``.
For `.form`, check the result's `status`.
For `.dispatched`, follow the actions plugin's events for blocking or failure.
Activation omits press and release actions.
Use ``FormCapability/notifyWidgetEvent(_:widget:event:)`` for `.mouseDown`, `.mouseUp`,
`.cursorEnter` and `.cursorExit`. The actions plugin reports the outcomes.

With the signature plugin, use ``SignatureCapability/setTarget(_:)`` for an enabled,
unsigned signature box. Pass the `fieldRef` and check `target()` when opening your pad.
Observe `.targetChanged` for changes. See <doc:Signatures>.

An enabled image box accepts a first or replacement picture. `FormLayer` targets it
through the signature plugin without running the button's click script. In your own
picker, check the document, target and current picture again before calling `setFieldImage`.
Offer removal when `hasImage` is true.

### Report focus changes

> Important: Report `.blur` on the old box before `.focus` on the new one. Use one ordered
> queue per document, across pages. Finish the old editor's write first so a blur action
> sees the stored answer. Wait for each notification before sending the next. Keep control
> of printing and submission in your app.

Awaiting the notification tells you that the form received it. Follow the actions plugin's
events for the outcome of an action it starts.

@Snippet(path: "EmbedPDF/Snippets/FormsAndSignatures/AttachAFormControl", slice: "cursor")

Run `mount` in a view task for each visible control, keyed by session and widget.
Handle registration failures and cancel the task on removal. The target forwards requests
to the main actor. A `true` argument asks `moveCursor` to select the text. Report actual
focus changes back to the form and use ``FormCapability/isWidgetFocused(_:)`` for a ring.

@Snippet(path: "EmbedPDF/Snippets/FormsAndSignatures/AttachAFormControl", slice: "target")

## Events

> Warning: Save the PDF too when answers include pictures. JSON alone loses photos and
> initials and can lose which checkbox was chosen (<doc:FormData>). Watch `.fieldUpdated`
> as well as `.valueChanged`. Finish writes and check the answers before saving.

Read `form.events` before accepting edits and pass that stream to one listener per document.
Run the listener in `.task(id: ObjectIdentifier(session.reader))` and bind both callbacks
to that reader.
Have `requestCheckpoint` immediately mark the document as needing a save and increment an
edit counter. A replacement picture or drawn mark can leave the form snapshot unchanged.
Count every `.fieldUpdated`, even when the snapshots match.

Save separately, one copy at a time. Combine requests after a batch. Record the counter
before saving. Clear pending work only after you've stored and checked the PDF and the
counter still matches. On failure, cancellation or another edit, keep the document open
and save again.

Use `requestReview` to check your edit counter. Don't refresh or save just for `.resynced`.
A refresh can send that event itself. Request a checkpoint directly after undo, redo or any
edit the listener might miss. Before closing, pause edits, save and check a final copy
even if no event arrived, then stop the listener.

@Snippet(path: "EmbedPDF/Snippets/FormsAndSignatures/FollowAForm", slice: "autosave")

Use the event to decide what to read again. A thrown write needn't send any form event.
Check the layer's `error` and `lastRejection` as failures happen.

| `FormEvent` | What it tells you |
|---|---|
| `.valueChanged` | The updated `field` with its value and `originJson`. A batch can send several events. A reset sends one per changed field. Calculated values count. Writing the same value can also send it, so compare before writing back. |
| `.validationRejected` | A rule refused the value. With JavaScript on, `messages` can contain technical notes. |
| `.focusChanged` | The new `field` and `widget`, both `nil` when the cursor leaves. |
| `.fieldCreated`, `.fieldUpdated`, `.fieldDeleted` | The first two carry the `field`, deletion its `fieldRef`. All carry `originJson`. Updates include button pictures, drawn signature marks and appearance text, such as a formatted date or time. |
| `.groupsChanged`, `.designGroupChanged` | The first carries the new `groups` list. The second carries the new `groupId` and `assignment` for new fields. |
| `.resynced` | A fresh read, including after repair. There's no snapshot in the event. Check status and call `snapshot()` again. |

Adding or removing a box updates its field. ``FormCapability/deleteWidget(_:)`` and
widget restoration send an update only when the event includes an owning field. An
orphan has none. Keep the operation result and fetch current widget records separately,
including after repeating boxes. Design events omit the result and changed widget rows.

> Important: Compare snapshots after undo or redo to update the controls. Restoring a field,
> changing a widget's position, style, caption, actions or stacking, and
> ``FormCapability/reorderCalculations(_:to:)``
> can leave no matching form event. Refresh the affected controls yourself.

``PDFViewer/save(_:mode:)`` writes stored answers as ordinary PDF form values.

## Permissions

Check the PDF's own flags and any scope restrictions (<doc:Permissions>). The following
rights still depend on document protection and field locks.

| Permission | What it allows |
|---|---|
| `doc.forms.read` | Reading fields and values. Any of the ones below brings it along |
| `doc.forms.fill` | Filling in fields and resetting values. Signing needs its own permission. |
| `fields:fill:group=buyer` | Filling in the buyer's fields and shared `.anyone` fields. Unassigned fields need separate rights. |
| `doc.forms.modify` | Designing the form, and filling it in |

A single value write without permission throws ``PDFError/Code/permissionDenied``. Ask
``FormCapability/canRead()``, ``FormCapability/canFill(_:)`` and ``FormCapability/canDesign()`` first to
hide what won't work.

## Signed documents

A signature can lock the whole form or selected fields immediately. Signing here also
marks locked fields read-only. Other writers can omit that flag. Check `lockedBy` for
the signature and `canFill(_:)` for permission. A locked field refuses a write with
``PDFError/Code/permissionDenied``. A certified document can allow filling but forbid
design changes.

If a later signer must change inputs to a calculated total, leave the total unlocked.
With JavaScript on, a write that tries to change a locked total can fail with
``PDFError/Code/permissionDenied`` even when the input itself is unlocked.
See <doc:SigningFlow>.

## A field that reads but won't change

Some PDFs store a field inside another object. You can read it, but `setValue` throws
``PDFError/Code/notFound``. ``FormCapability/reset(_:)`` without a list can throw
``PDFError/Code/invalidInput`` if it selects that field. A reset with an explicit list
can fail too.

A batch that reaches this field can fail every entry it tried to write. Inspect `failed`
in `setValues` and ``FormCapability/importValues(_:)`` and check `skipped` on import.
``FormCapability/repair(bakeAppearances:)`` can't give the field its own object.
Name only the other fields and check the result.

## Sign and validate

A signature field is a form field, and the signature plugin sits on top of the form plugin.
<doc:Signatures> covers signing a field with a key in the Keychain or a service, drawing a mark
without a certificate and adding timestamps. See <doc:SignatureVerdicts> to show readers
which signatures hold and <doc:TrustLists> to check trusted lists on your server.
<doc:SigningFlow> covers a document that several people fill in and sign in turn.
