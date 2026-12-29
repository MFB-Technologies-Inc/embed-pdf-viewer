# Forms

Read a PDF's form fields, fill them in, check them, and add your own interface to them.

Here `data` holds the bytes of a PDF with a form, from a file or the network:

@Snippet(path: "EmbedPDF/Snippets/FormsAndSignatures/FillAForm")

The form plugin needs interaction. ``PDFViewer/form(for:)`` gives you a ``FormCapability`` over the
document's AcroForm. The form is read after the document opens: until that's done
``FormCapability/fields(_:)`` is empty and ``FormCapability/status()`` is `.loading`.
``FormCapability/refresh()`` reads it again and returns once it's there.

Ask `status()` before you tell people that a PDF has no form. `.forbidden` means this user may not read it
(no `doc.forms.read`), and `.error` that reading it failed, so offer to try again with `refresh()`. `.idle` means
nothing has read it yet. Until a read has worked, `fields(_:)` is empty in each of these, and
``FormCapability/validate()`` answers that the form is valid. When a later read fails, both still answer from the last one that worked. A PDF without a form is `.ready` with an empty list, and
its `formKind` below is `.none`.

This page covers reading and filling. <doc:BuildingForms> creates and changes fields,
<doc:FormData> moves values and whole forms between documents, <doc:Signatures> validates and signs,
and <doc:SigningFlow> has several people fill in one document.

## Read the form

``FormCapability/snapshot()`` gives the whole form: every field, the calculation order,
`needsAppearances` (the PDF asks apps to draw its fields themselves, which `repair(bakeAppearances:)` in
<doc:BuildingForms> settles) and `formKind`, which is
`.none`, `.acroform` or `.xfa`. An XFA form is an older XML format some PDFs carry as well. It never
runs here; you get the document's regular fields.

Address a field by its full name with `FormFieldRef.fqn(name:)`, as in
`form.field(.fqn(name: "billing.name"))`. ``FormCapability/field(_:)`` answers `nil` for a name the
form doesn't have, and ``FormCapability/setValue(_:for:)`` throws ``PDFError/Code/notFound``.
Prefer a field's own `fieldRef` once you hold one, since a rename changes the name.

`fields(_:)` takes a `FormFilter` with a `family`, a `page` and a `name`, any of them alone or together. This gives the
signature fields of one page: `form.fields(FormFilter(family: .signature, page: page))`.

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
| Radio group | `noToggleToOff`, and `radiosInUnison`: buttons with the same export value turn on together. Without it only the first of them does |
| Dropdown | `defaultValue`, and `edit`: people may type a value that isn't an option |
| List | `multiSelect`. `selectedValues` come in the order of the options, not in the order people chose them. `defaultValue` and `topIndex`, the first row in view, are only in `fieldsJson` |
| Push button | `takesImage` marks an image field, one people put a picture in. `hasImage` says whether there's a picture, which an ordinary button can have too |

An option has a `label` to show, a `value` to store, and `selected` when it's chosen now.

`hasValuesList` on a checkbox or radio group only says that the PDF keeps the boxes' values in a list. Filling in is the
same. In a box's `toggle`, use `exportValue`: `onState` is the PDF's internal name for the checked state.

A field's creator has no typed member. `createdBy`, `createdAt` and `importedBy` are in
`fieldsJson`, the engine's whole record of the field. `createdBy` is the `userId` of the ``SyncIdentity`` the
viewer was built with, and `createdAt` is when the field was made. Both are null for a field made without a `userId` or in another app. `importedBy` is who imported the field while keeping its
creator. The engine writes all three, you can't, and the boxes have none.

Nothing in the PDF says who filled in a field. An app that needs to know has to write it down itself, for
example the current user at each `.valueChanged`.

A widget is one box of a field. ``FormCapability/widgets(of:)`` and ``FormCapability/widget(_:)`` give
its page, its `bounds` in page points and its style as JSON.
Click actions and a button's `caption` and `layout` are in the `widgetsJson` of `snapshot()`, one entry per box.
``FormCapability/field(forWidget:)`` gives the field a box belongs to. All of this needs `doc.forms.read` only, not
`doc.annotate.read`.
For a tap handler of your own, ``FormCapability/widget(at:on:)`` answers which box is under a point of
the page, as a `FormWidgetHit` with the `field`, `bounds`, `frame` and `rotation`, or `nil`.

## Fill in a field

What you read and what you write depend on the family:

| Family | Read in `detail` | Write | Clear |
|---|---|---|---|
| Text | `value` | `.value(value:)` | `.value(value: nil)` |
| Checkbox | `checked`, `exportValue`; with several boxes, each widget's `toggle` | `.checked(checked:)` | `.checked(checked: false)` |
| Radio group | `value`, `"Off"` for none | `.value(value:)` with a button's export value | `.value(value: nil)` |
| Dropdown | `value`, `options` | `.value(value:)` with an option's `value` | `.value(value: nil)` |
| List | `selectedValues`, `options` | `.selectedValues(values:)` | `.selectedValues(values: [])` |
| Push button, signature | an image or a signature | not with `setValue` | |

@Snippet(path: "EmbedPDF/Snippets/FormsAndSignatures/FillEveryKind", slice: "read")

@Snippet(path: "EmbedPDF/Snippets/FormsAndSignatures/FillEveryKind", slice: "write")

`setValue(_:for:)` shows the value at once and draws the field again in the PDF itself, so every app shows it in the saved
file. The totals it changes are part of the same step to undo.

Characters the field's own font lacks, because the PDF embeds only part of it, are drawn in Helvetica in the same line.
Those Helvetica lacks as well, such as Greek letters, show as an empty box, and with one kind of embedded font typed
characters don't show on the page at all. The write still answers `.applied`. While someone types, `FormLayer` shows the
system font, so the text can change width once the page draws it.

Every write checks the value against the field:

- An option has a `label` and a `value`. Write the value: the label throws
  ``PDFError/Code/invalidInput``, unless the dropdown is editable and takes any text.
- Text longer than the field's `maxLength` is cut to it, without an error.
- A list without `multiSelect` refuses two values.
- A radio group with `noToggleToOff` can't be cleared once a button is chosen.
- A value of another kind, such as `.checked` for a text field, and a radio value no button has throw
  ``PDFError/Code/invalidInput`` and change nothing.
- `readOnly` stops people, not your code. To keep a user out, use a permission or a group.

A checkbox field can have several boxes with different export values, such as "Yes" and "No".
Write `.value(value: "No")` to check that one: `.checked(checked: true)` always checks the first box. Each box's `toggle` says what it stands for and
whether it's checked. The field's `detail` doesn't: its `exportValue` is the first box's, also when "No" is
checked. Moving such values takes care too: <doc:FormData>.

> Warning: `FormLayer`, and so `PDFReaderView`, gets such a field wrong: a tap on "No" checks "Yes", and no tap
> checks "No". Give people a radio group for a question with several answers, or draw the field yourself.

``FormCapability/setValues(_:)`` writes several fields as one step to undo. It doesn't throw for one
bad entry: read `failed`, which has each one's error. `applied` counts fields that already held the value, and `skipped`
is always empty here. It also skips the fields' own keystroke and validate scripts, so call
``FormCapability/validateValues()`` afterwards. Calculations still run, once, when all the values are in,
and the new totals are part of the same step.

A push button that takes an image, such as a logo or a signer's initials, is filled in with
``FormCapability/setFieldImage(_:image:)``: a PNG, a JPEG or a one-page PDF, and `nil` to take it
out. ``FormCapability/setButtonImage(_:image:)`` does the same for any push button, but undo
steps over it. The picture is saved in the PDF for every app, and one put in elsewhere reads the same here.

Putting a picture in counts as filling in. Ask ``FormCapability/canFill(_:)`` first: `doc.forms.fill` is
enough, or `fields:fill` for the field's group. `setFieldImage` throws
``PDFError/Code/invalidInput`` for a button that isn't an image field, `setButtonImage` only for a field
of another family. Both throw ``PDFError/Code/permissionDenied`` for a field a signature has locked.

A Submit button sends no form event. It hands the values to the ``ActionSubmitHandler`` of the actions
plugin, and sending them is up to you: <doc:LinksAndActions>.

## Check what's filled in

@Snippet(path: "EmbedPDF/Snippets/FormsAndSignatures/FillEveryKind", slice: "validate")

``FormCapability/validate()`` looks for empty required fields. Only fields this user may fill in or
sign count, in page order, so `missing` and `required` make a "2 of 5" counter. A field that is both
required and read-only counts too, though nobody can type in it. While it's empty a form can't be
finished, so make such a field one or the other. A `date-signed` field never counts, even when it's required and
empty. ``FormCapability/prefill()`` and finishing a signature write it, so check it yourself if your app submits
without either.
``FormCapability/validateValues()`` also runs each field's own rules against the value it holds and
lists the ones that fail, with the message the rule gives.
A field a signature locked is in none of these lists. An empty field is never in `invalid`, and neither is a
`date-signed` one.

What counts as filled in is the same here and for `empty` in a `FormFillItem`: any text, a checked box, a
chosen button or option, a picture in an image field, and a drawn mark or a signature in a signature field.

`validateValues()` changes nothing. It writes and calculates nothing, sends no event, and hands a script's
alert back as the `message` instead of showing it. Call it after `setValues(_:)` or an import, for
a PDF that came with values in it, and after writing with `FormValidation.none`. The rules run in page order in a
script engine of their own, where variables set by earlier writes don't exist. It waits for writes that
are still on their way, while `validate()` answers at once from what the form shows. It throws when the form can't be read.

To take people to a problem, bring the box into view and then ask for the cursor:

@Snippet(path: "EmbedPDF/Snippets/FormsAndSignatures/FollowAForm", slice: "goToMissing")

Don't submit the form just because this answers `false`. Text that a rule refused, or that couldn't be written,
is gone once its page has scrolled away, and the layer remembers only the last such problem, until something
else is written or pressed. Keep a record as they happen, as the kiosk in <doc:FormData> does, and ask before you submit.

## Move between fields

``FormCapability/focusNext(_:)`` moves as Tab does, scrolling to the field when the stage plugin is
on. `FormFocusNextOptions` can go `backward`, stop only at `empty` fields, `wrap` at the end and start
`from` a field you name. It has no option for required fields only; take those from `missing`.
``FormCapability/focus(_:options:)`` goes to one field, and ``FormCapability/focusedField()`` says where
the cursor is. `FormFocusOptions` has `widget`, for one of several boxes, and `select`, which asks the control to select
its text. `FormLayer` ignores `select`.

The order is page by page, and on each page the one its `/Tabs` entry in the PDF names:

| `/Tabs` | Order on the page |
|---|---|
| None, `A`, `W` or a value the engine doesn't know | As the page lists its fields, usually the order they were added |
| `R` | Rows from the top, each from left to right |
| `C` | Columns from the left, each from top to bottom |
| `S` | The document's tags, then the fields without a tag as the page lists them |

Rows and columns are those of the page before its rotation. Fields this person can't fill in are passed over, and a
radio group is one stop on each page. No call reads or changes `/Tabs`. For an order of your own, call
``FormCapability/focus(_:options:)`` with the field you want next.

All of them need a control on screen to take the cursor. Without one they return `false`, or `true` when
the stage plugin is on and scrolls to a page whose control isn't there yet; `focusedField()` says whether
the cursor arrived. In the
built-in `FormLayer` only text boxes do. Checkboxes, radio buttons, lists, buttons and signature
boxes are passed over, so a "Next" button there visits the text fields alone.

For the arrow keys in radio buttons you draw yourself, ``FormCapability/moveInGroup(_:backward:)`` goes to
the group's next button and chooses it. That button needs a focus target, as in "Draw every field
yourself" below.

## Calculations, formats and rules

A PDF field can carry scripts that check, format and calculate values. They run only with the
actions plugin and a JavaScript engine (see <doc:LinksAndActions>), and with
`FormConfig(validation: .scripts)`, the default.

| Set up | What a write does |
|---|---|
| Scripts on | Runs the field's keystroke, validate and format scripts, then recalculates the form |
| No JavaScript | Checks date and time formats only. Totals don't update |
| `validation: FormValidation.none` | Runs no scripts and checks no date or time formats |

> Note: Write `FormValidation.none` and `FormFillable.none` in full. Both settings are optional, so a bare
> `.none` is Swift's `Optional.none`: it means the default in a `FormConfig` and no change in a
> `FormSettingsPatch`. The compiler only warns.

A refused value comes back with the status `.rejected`. The old value stands, and
`.validationRejected` names the field. Without JavaScript, its `messages` has a reason to show: the date or time doesn't
fit its format. With JavaScript on, don't show `messages`. It's usually empty, and otherwise holds technical notes, such
as `app.beep is not supported in v1`. The script's own message goes to the `alert` of your ``ActionUiHandler``
(<doc:LinksAndActions>), so show a text of your own.

A script with an error in it doesn't stop the write. A broken rule accepts any value, and a broken calculation leaves
the old total. The error arrives only as `.scriptDiagnosticReported` on the `events` of ``ActionsCapability``.
``FormCapability/validateValues()`` also takes a broken rule as passed, and reports nothing at all.

A script that sets a field this user may not fill in, or one a signature locked, does stop it: `setValue` throws
``PDFError/Code/permissionDenied`` and nothing is written. The other field can still show the script's value until
``FormCapability/refresh()``.

When a script runs out of time, nothing is written. `setValue` and `validateValues()` throw, `setValues` and
`importValues` list every entry in `failed`, and `reset` returns no fields.

> Warning: With JavaScript on, a write that has to run more than one script currently throws
> `operation-failed` with the message `ScriptBudget.maxExecutionMs must be a positive safe integer`.
> Two calculated fields are enough. So is one field with a keystroke script, which runs twice, and
> that includes every text field with a date or time format. ``FormCapability/setValues(_:)`` and
> ``FormCapability/importValues(_:)`` skip keystroke scripts, so dates get in. With two calculated fields
> they don't throw either: they list every entry in `failed`.
> ``FormCapability/reset(_:)`` says nothing at all, returns no fields and leaves the values as they
> were. Raising the script budget doesn't help.
>
> `FormValidation.none` takes the values without any scripts, but ``FormCapability/validateValues()`` and
> ``SignatureCapability/finish(_:with:)`` still run keystroke and validate scripts, and throw while a field with a keystroke script holds a value. Only
> a field that takes the day of signing is spared. So leave JavaScript out when your forms have
> them: dates and times are still checked, but totals don't update.

## Dates

A date field's `format` is `.date(pattern:)` and a time field's `.time(pattern:)`, also in PDFs made
elsewhere. Write the value as text in that pattern. The package has no call that turns a `Date` into
it. `DateFormatter` does, with one trap: PDF patterns write months as `m` and minutes as `M`.

@Snippet(path: "EmbedPDF/Snippets/FormsAndSignatures/AddToFormFields", slice: "pattern")

<doc:BuildingForms> lists the pattern letters. The format is stored as Acrobat's own scripts, so a date field made in
Acrobat reads as `.date` here.

> Note: What you read back isn't always in the pattern. A field takes other text it can read as a date,
> such as `3 March`, and keeps it as typed, though the page shows it in the pattern. A missing year or month is
> today's, and a missing day is the first. Parse leniently, or
> check the text, before you send it to something that expects one form.

A dropdown with a format is checked by the label people see. What's stored is still the option's value.

## Show the form in your app

`PDFReaderModel(features: [.all, .forms])` puts a `FormLayer` on every page of a `PDFReaderView`.
Name `.forms` yourself, since `.all` leaves it out. In a `StageReaderView` you add the layer to the
page overlay. It draws a placeholder in empty fields, and a tint and an edge where the settings ask
for them. A tap opens a text editor, a menu or a list. Typed text stays a draft until the cursor
leaves the box, so call `FormLayerModel.commitDrafts()` before you save, export or submit.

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

Only fields this user can fill in now get a tint. It's the group's color, else `anyoneTintColor` for a field anyone
fills in, else `tintColor`. A `tint` of 0 turns them all off, and `clearAnyoneTintColor: true` gives fields for anyone the
`tintColor`. A tint brings an edge of its color, so `fields.border` shows only on a field with neither a tint nor a border of
its own. `fields.required` goes before both. Follow the same order in controls you draw.

> Important: A form that's already on screen keeps its old `fillable`, `tint`, `tintColor` and
> `anyoneTintColor`, so its boxes still take input after `FormFillable.none`. Call ``FormCapability/refresh()`` after the
> change, for each document on screen.

`fillable` is about the interface, not security: your code can still write, and
``FormCapability/canFill(_:)`` doesn't change. To stop writes, leave `doc.forms.fill` out of the scope.

For a form with several signers, ``FormCapability/setGroups(_:)`` names the groups and gives each a
color, which their fields show in. The names last for the session and aren't written to the PDF.
<doc:SigningFlow> has the rest.

### What you can't change

`FormLayer` has no way to replace one control. You can't swap a checkbox for a switch, or put a
date picker inside a text box. An editable dropdown offers its options but no free text, and
there's no focus ring. The keyboard offers no saved name or email either, since the layer sets no text content type. Nor does
it have a way to take a picture out of an image field: offer a button that calls `setFieldImage(_:image:)` with `nil` while
`hasImage` is `true`. On a turned field, a dropdown's menu still opens upright.

You have two ways around that. Put views on top of the layer for a tag, a button or a picker, or draw every
field yourself for controls of another kind.

VoiceOver reads a field's `alternateName` or name, its group's label, its hint and its value. It
doesn't say that a field is required. Say so in the field's `alternateName` when it matters.
A radio button is read as its field's name and then the option it stands for, such as "plan: monthly". Its place
in the group, "1 of 2", isn't read.

### Put your own views on a field

The page overlay of a `PDFReaderView` lies above the form layer. This one tags empty required fields
and shows a calendar under a date field once the cursor is in it:

@Snippet(path: "EmbedPDF/Snippets/FormsAndSignatures/AddToFormFields", slice: "overlay")

The calendar writes with `commitText(_:for:)`, since text still in the open editor would otherwise overwrite the day.
The field keeps the cursor after Set or Close, so the calendar comes back only once people have been in another field.
Other tags work the same way: the signer's name from the item's `groupId`, or a check mark once a field isn't `empty`.

To lead people through a long form, tag only the next empty required field, as a button. In `FormLayer` only a text box
takes the cursor from it:

@Snippet(path: "EmbedPDF/Snippets/FormsAndSignatures/NextFieldTag", slice: "next")

A button in the overlay that clears a text box also uses `commitText(_:for:)`, then puts the cursor back in the box.
Here `form` is `session.form` and `item` the box's:

```swift
Button("Clear", systemImage: "xmark.circle.fill") {
  Task {
    await form.commitText("", for: item)
    await form.focus(item)
  }
}
```

Outside a page overlay, ``FormCapability/widgetAnchor(_:)`` gives the page and box to attach to. It's for one box, so a
field with several needs a tag for each.

### Draw every field yourself

``FormCapability/widgets(on:)`` returns one `FormFillItem` per box. That's what `FormLayer` draws
from, and it's all you need for UIKit, AppKit or a layer of your own. Your controls change the screen only: prints, the saved
PDF and other apps show the field as the PDF draws it. Read the items again after a
`.valueChanged` or `.resynced` event. This draws the text fields of a page, writes what people type, and
takes part in the Tab order:

@Snippet(path: "EmbedPDF/Snippets/FormsAndSignatures/DrawATextField", slice: "control")

| `FormFillItem` | Use it for |
|---|---|
| `control` | Which control to draw, with its value, options and limits. See the next table |
| `fieldRef`, `annotationRef` | `setValue` takes the first. `activate`, `moveInGroup` and `attachFocusTarget` take the second |
| `bounds`, `frame`, `rotation` | Lay the control out in `frame`, then turn it by `rotation` about its center. `bounds` is the space it takes on the page |
| `disabled` | Draw it, take no input. The field is read-only, as one placed for the signing date is, or locked, this user may not fill it in, or `fillable` leaves its kind out |
| `yours`, `required`, `empty` | Whether to ask this user for a value. `yours` is `true` when they may fill it in, it takes input, and it still takes a value: never for a plain button or a signed field |
| `canFill` | Whether the user may fill the field in, whatever `fillable` and `readOnly` say |
| `groupId`, `assignment` | Whose field it is |
| `purpose`, `format` | What belongs in it, for example to pick a keyboard and a text content type, and the date or time pattern of a text box or dropdown |
| `placeholder`, `placeholderAlign` | The text to show and where, so that it sits where the value will: in the middle of signature and image boxes. It's `nil` unless the box is `yours` and empty, so draw it as it comes |
| `accent` | The color and strength of its tint, only while the box is `yours`. Fill the box with it, or it has none |
| `lookJson` | The author's `border`, `borderWidth`, `borderStyle`, `background`, `color`, `fontFamily`, `fontSize` and `textAlign` |
| `label`, `hint` | Accessibility. `label` is the `alternateName` or else the full name, then the group's label or "Anyone". Only a `date-signed` field this user will sign has a `hint`, "Filled in when you sign" (<doc:Translations>) |

| `control` | Draw | It holds |
|---|---|---|
| `.text` | A text box | `value`, `multiline`, `password`, `maxLength`, `comb` |
| `.toggle` | A radio button when `radio` is `true`, else a checkbox | `checked`, `exportValue`; `inGroup` for a radio button's `position` and `size` |
| `.choice` | A list when `list` is `true`, else a dropdown | `options`, `selected`, `multi`, `edit` |
| `.signature` | A signature box | `signed` |
| `.image` | An image field | `hasImage` |
| `.button` | Any other push button. A logo is one too | |

A view in the page overlay moves with the page but doesn't grow with it. Multiply the `frame` and the
`fontSize` by the size `localRect(_:info:)` gives one page point, as the sample does. `rotation` is
clockwise, and the page's own turn comes on top. The page image shows the field as well, so give the control an opaque
background. If you render the pages yourself, `includeFormFields: false` leaves the fields out
(<doc:Rendering>).

Follow ``FormCapability/layerMode()`` when the tool changes. Take input in `.fill`. In `.show`, draw the
fields but let touches through to the tool. In `.design`, draw nothing, since the boxes are being moved.

VoiceOver needs two things from you that `FormLayer` leaves out: say when a field is `required`, and
use `inGroup` for "1 of 2" on a radio button.

A click on a box is a ``FormCapability/setValue(_:for:)`` for a checkbox or radio button, then
``FormCapability/activate(_:)``, which runs the box's action.

A press on a signature box is a ``SignatureCapability/setTarget(_:)`` with its `fieldRef`, unless it's
`disabled` or already `signed`. Answer the `.targetChanged` that follows with your signature pad, as
<doc:Signatures> shows. An image box works the same way: ask for a picture with a photo or file picker and pass its bytes to
`setFieldImage`, and offer to take it out while `hasImage` is `true`.

In a checkbox field with several boxes, `control` says `checked` for all of them when one is. Take each box's
state from its widget's `toggle`, in the `widgets` of ``FormCapability/field(_:)``. For a click, write
`.value(value:)` with the `exportValue` in the box's `control`, or `.value(value: nil)` when that box is checked.

To join the Tab order from UIKit or AppKit, lend
the form a target for each control on screen. Its `takesCursor()` returns `false` when `focusNext(_:)` should pass over the
control, and `true` in `focus(select:)` asks you to select the text too:

@Snippet(path: "EmbedPDF/Snippets/FormsAndSignatures/AttachAFormControl", slice: "target")

## Events

`form.events` reports changes to values and fields, from your code, the user and undo alike. The exceptions are below the table. This saves the values each
time one changes:

@Snippet(path: "EmbedPDF/Snippets/FormsAndSignatures/FollowAForm", slice: "autosave")

A write that throws sends no event. When the form layer made it, the error is in the `error` of
`session.form`, the reader's `FormLayerModel`, and the last refused value is in its `lastRejection`.

| `FormEvent` | When |
|---|---|
| `.valueChanged` | A field has a new value, calculated ones included |
| `.validationRejected` | A rule refused a value. With JavaScript on, `messages` isn't a reason to show |
| `.focusChanged` | The cursor moved to another box, or left the form. It carries the `field` and the `widget`, both `nil` when it left |
| `.fieldCreated`, `.fieldUpdated`, `.fieldDeleted` | A field was made, changed or deleted. The first two carry the `field`, the last its `fieldRef`, and all three `originJson`. `.fieldUpdated` also comes when a box is added or removed and when a button's picture changes |
| `.groupsChanged`, `.designGroupChanged` | The signers, or whom new fields are for, changed. The second carries the new `groupId` and `assignment` |
| `.resynced` | The whole form was read again, so read what you keep again too |

> Important: A change to a field's box sends no event: its place, look, caption, actions or stacking. Neither
> does an undo or redo that brings a field back, or ``FormCapability/reorderCalculations(_:to:)``. When you sync or save a form's
> design, compare ``FormCapability/snapshot()`` with the last one you kept.

``PDFViewer/save(_:mode:)`` writes the answers as ordinary form values, so other PDF apps open the form filled in.

## Permissions

Without a scope, the PDF's own flags decide. One with no restrictions allows all of this, and one that
forbids filling in throws for a write. With a scope (see <doc:Permissions>):

| Permission | What it allows |
|---|---|
| `doc.forms.read` | Reading fields and values. Any of the ones below brings it along |
| `doc.forms.fill` | Filling in every field, and reset |
| `fields:fill:group=buyer` | Filling in the fields of the group `buyer` only |
| `doc.forms.modify` | Designing the form, and filling it in |

A write without its permission throws ``PDFError/Code/permissionDenied``. Ask
``FormCapability/canRead()``, ``FormCapability/canFill(_:)`` and ``FormCapability/canDesign()`` first to
hide what won't work.

## Signed documents

A signature can lock the form or some of its fields. ``FormCapability/canFill(_:)`` is `false` for a
locked field, a write to it throws ``PDFError/Code/permissionDenied``, and `lockedBy` names the
signature. A certified document can also refuse design changes while its fields still fill in.

## A field that reads but won't change

A few PDFs store a field inside another object. You can read it, but a write throws
``PDFError/Code/notFound``, and it makes a whole ``FormCapability/setValues(_:)``,
``FormCapability/importValues(_:)`` or ``FormCapability/reset(_:)`` that includes it fail. `setValues` and
`importValues` don't throw then: they list every entry in `failed`. ``FormCapability/repair(bakeAppearances:)`` can't fix
it. Name the other fields in the call instead.

## Sign and validate

A signature field is a form field, and the signature plugin sits on top of the form plugin.
<doc:Signatures> covers signing a field with a key in the Keychain or a service, drawing a mark
without a certificate, timestamps, and telling a reader which signatures hold.
<doc:SigningFlow> covers a document that several people fill in and sign in turn.
