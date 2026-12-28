# Building forms

Create form fields from code or let people draw them, then set what each one is for, how it looks
and what it calculates.

You need the form plugin with `interaction()`, and `annotation()` for design mode and the field
tools. The package has no ready-made form builder: it gives you the tools, the selection and a
description of each field's settings, and the panels around them are yours. For filling a form in,
see <doc:FormsAndSignatures>.

## Create fields from code

``FormCapability/create(_:)`` makes a field with one box. Bounds are in page points from the page's
top left corner, and the first field gives a PDF without a form its form:

@Snippet(path: "EmbedPDF/Snippets/BuildingForms/CreateFields", slice: "text")

`FormCreateFieldInput` takes the name, the place, options, an export value, a purpose, a format, a
placeholder and who fills the field in. Other settings go in a `FormFieldPatch` afterwards, which
is a second step to undo, or in the JSON form of `create` below. A name that's taken throws
``PDFError/Code/invalidInput``. Dots make a hierarchy: `billing.name` and `billing.email` share the
parent `billing`.

| Family | Its own settings |
|---|---|
| `.text` | `maxLength`, `defaultValue`, `format`; JSON only: `multiline`, `password`, `comb` |
| `.checkbox` | `exportValue`, "Yes" unless you say. For a choice between answers use `.radio` |
| `.radio` | An `exportValue` for each button; JSON only: `noToggleToOff`, `radiosInUnison` |
| `.combobox` | `options`, `defaultValue`, `format`; JSON only: `edit` |
| `.listbox` | `options`; JSON only: `multiSelect`, and `defaultValue` as an array |
| `.pushbutton` | `takesImage`, `layout`; the caption is in the box's JSON |
| `.signature` | None. It can't be for `.anyone` |

A dropdown's options have a label people see and a value the form stores:

@Snippet(path: "EmbedPDF/Snippets/BuildingForms/CreateFields", slice: "dropdown")

A radio group is one field with a box per answer. ``FormCapability/addWidget(to:_:)`` adds the next
button, and picks `Choice3` and so on for one without an export value. "Off" is taken: it means no
button is chosen.

@Snippet(path: "EmbedPDF/Snippets/BuildingForms/CreateFields", slice: "radio")

An image field is a push button that takes a picture, for a logo, a photo or initials:

@Snippet(path: "EmbedPDF/Snippets/BuildingForms/CreateFields", slice: "image")

`layout` says where a button shows its caption and image: `.caption`, `.image`, `.captionBelow`,
`.captionAbove`, `.captionRight`, `.captionLeft` or `.captionOver`.

### Create with JSON

``FormCapability/create(draftJSON:)`` takes the engine's own payload: `kind` for the family, every
setting, and any number of `widgets` with their style. This makes a group of two that can't be
left without an answer:

```json
{"kind": "radio", "name": "plan", "noToggleToOff": true,
 "widgets": [
   {"page": {"kind": "objectNumber", "objectNumber": 2}, "exportValue": "monthly",
    "rect": {"x": 72, "y": 136, "width": 16, "height": 16}},
   {"page": {"kind": "objectNumber", "objectNumber": 2}, "exportValue": "yearly",
    "rect": {"x": 72, "y": 166, "width": 16, "height": 16}, "checkStyle": "star"}]}
```

The object number is your page's `pageObjectNumber`. ``FormCapability/update(_:patchJSON:)`` and
``FormCapability/addWidget(to:placementJSON:)`` take JSON the same way. Malformed JSON, or JSON that
isn't an object, throws ``PDFError/Code/invalidInput`` before anything changes.

## Let people place fields

Activate a tool, and a click on the page places a field of the size below. A drag gives it a size
of its own.

| Tool | Places | Click size |
|---|---|---|
| ``ToolID/formEdit`` | Nothing: selects, moves and resizes fields | |
| ``ToolID/formText`` | Text box | 160 × 24 |
| ``ToolID/formCheckbox`` | Checkbox | 18 × 18 |
| ``ToolID/formRadio`` | Radio button | 18 × 18 |
| ``ToolID/formCombobox`` | Dropdown | 140 × 24 |
| ``ToolID/formListbox`` | List | 140 × 72 |
| ``ToolID/formButton`` | Push button | 100 × 28 |
| ``ToolID/formSignature`` | Signature field | 160 × 48 |
| ``ToolID/formImage`` | Image field | 120 × 90 |

Use the `form…` tools for an ordinary form. The `signer…` tools are for a document you send out to
be signed: each sets the field's purpose, draws no border, and makes the field required.

| Tool | Places | Click size |
|---|---|---|
| ``ToolID/signerSignature`` | Signature field | 160 × 48 |
| ``ToolID/signerInitials`` | Image field for initials | 72 × 36 |
| ``ToolID/signerDateSigned`` | Read-only date, not required | 100 × 24 |
| ``ToolID/signerName``, ``ToolID/signerEmail``, ``ToolID/signerOrganization``, ``ToolID/signerOrganizationTitle`` | Text box | 160 × 24 |

### Design mode

``ToolID/formEdit`` and the field tools put the form in design mode: fields select, move, resize and
delete as annotations do, and don't fill in. Any other annotation tool shows the form without
taking input, and ``ToolID/pointer`` goes back to filling in. ``FormCapability/isDesigning()`` and
``FormCapability/layerMode()`` say which it is. ``FormCapability/selectedField()`` is the field whose
box is selected, `nil` for a mixed selection, and ``FormCapability/selectedFields()`` has them all.

Design mode needs `doc.forms.modify`, and `doc.annotate.modify` to move, resize, turn or restyle a
box. Without the second, a drag does nothing and reports nothing. Ask ``FormCapability/canDesign()``
before you show the button for it: it answers for the first permission only.

### Say who new fields are for

Before the sender places fields for a signer, pass the signer to
``FormCapability/setDesignAssignment(_:)``: `.group(groupId: "buyer")`, `.anyone` or `.unassigned`.
Every field placed after that goes to them. While it's `.anyone`, the tools for signatures and the signing date
place nothing and report no error, because those fields belong to one signer. The initials tool does place a field,
and the first signer's initials then fill it for everyone. Set a group before you use any of them.

For fields already on the page,
``FormCapability/assign(_:to:)`` takes the fields and the new assignment, as in
`form.assign(selected.map(\.fieldRef), to: .group(groupId: "seller"))`.
``FormCapability/canAssign(_:)`` says whether this user may. <doc:SigningFlow> builds the whole flow.

### Make a tool of your own

A tool's definition is JSON in the form settings. Extend a built-in tool under a new id:

@Snippet(path: "EmbedPDF/Snippets/BuildingForms/AddAFieldTool", slice: "define")

@Snippet(path: "EmbedPDF/Snippets/BuildingForms/AddAFieldTool", slice: "use")

`field` takes the settings of a new field, `defaults` its box's style and `clickCreate` the size of
a click. An entry with a built-in id and no `extends` changes that tool.

Documents read the list when they open, so a document that's already open doesn't get the tool.
`FormConfig` can't hold the list, which means the very first document can't have one either. A
mistake shows late: an unknown id without `extends` is accepted here, then makes the next open throw
`operation-failed`. Each update replaces the whole list; `"[]"` empties it.

## Change a field

``FormCapability/update(_:_:)`` takes a `FormFieldPatch`. A member you leave out keeps its value. To
take a setting away, name it in `clear`: `FormFieldPatch(clear: [.maxLength, .placeholder])`.
Setting and clearing the same one throws ``PDFError/Code/invalidInput``.

- `name` renames the last part only: `"contact"` turns `billing.name` into `billing.contact`, and
  a name with a dot is refused.
- `options` replaces the whole list. A chosen value that's no longer in it is lost, and the field reads
  empty, unless it's a dropdown people can type in. Read the value first if you need it.
- `maxLength` can't go below the length of the text already there.

The settings marked "JSON only" above go through ``FormCapability/update(_:patchJSON:)``, as
`{"multiline": true}`. There an explicit `null` is what removes a setting.

### Build a settings panel

``FormCapability/fieldSettings(_:)`` describes what a field of this family can be set to: a key, a
label, a kind of control and its limits, with the current values as JSON. Its keys are the patch's,
so a panel needs no list of families:

@Snippet(path: "EmbedPDF/Snippets/BuildingForms/FieldSettingsPanel")

## Purpose and placeholder

A `purpose` says what belongs in a field, so an app can fill it in for people (see <doc:FormData>).
``FormCapability/purposes()`` lists the known ones with labels: `name`, `email`, `organization`,
`organization-title`, `date-signed`, `signature` and `initials`. Any other text works too, for
purposes only your app knows.

A `placeholder` is what an empty box says, 1 to 256 characters with no space at either end. Without
one, a field with a known purpose shows that purpose's label. The placeholder is on screen only.
It's never the field's value, and it doesn't print.

## Dates and times

Give a text field or a dropdown a format, and it refuses text that can't be read as a date in that
pattern. It's lenient: with `yyyy-mm-dd` it takes `3 March` and `2025-3-4` too, and stores them as typed.

@Snippet(path: "EmbedPDF/Snippets/BuildingForms/CreateFields", slice: "date")

| Letters | Meaning |
|---|---|
| `d`, `dd` | Day |
| `m`, `mm`, `mmm`, `mmmm` | Month: 3, 03, Mar, March |
| `yy`, `yyyy` | Year |
| `H`, `HH`, `h`, `hh` | Hour, in 24 or 12 hours |
| `MM`, `ss`, `tt` | Minutes, seconds, AM or PM |

Separate the parts with a space, `/`, `-`, `.` or `,`. Two parts written in digits can't touch, so
`yyyymmdd` is refused. A date pattern may end in one time; a time on its own is
`.time(pattern: "HH:MM")`. The `format` entry of ``FormCapability/fieldSettings(_:)`` has patterns to
offer in a menu. A field with a format some other app wrote reads as `.other`, which you can clear
but not set.

A format needs no script permission. <doc:FormsAndSignatures> shows how to turn a `Date` into a
field's text, and what goes wrong with date and time fields while JavaScript is on.

## The look of a box

A box's style has no typed members. ``FormCapability/updateWidget(_:_:)`` takes it as JSON:

@Snippet(path: "EmbedPDF/Snippets/BuildingForms/CopyAndRestyleFields", slice: "restyle")

| Key | Value |
|---|---|
| `rect` | Where it stands: `x`, `y`, `width`, `height` in page points |
| `color`, `interiorColor`, `strokeWidth` | Border color, background, border width. `null` removes a color |
| `borderStyle`, `dashArray` | `solid`, `dashed`, `beveled`, `inset` or `underline`; the dashes, such as `[3, 2]` |
| `fontFamily`, `fontSize`, `fontColor`, `textAlign` | Text; `left`, `center` or `right` |
| `checkStyle` | A checkbox's or radio button's mark: `check`, `cross`, `star`, `circle`, `square`, `diamond` |
| `caption`, `layout` | Push buttons only. `layout` is `caption`, `image`, `caption-below`, `caption-above`, `caption-right`, `caption-left` or `caption-over` |
| `rotation` | 0, 90, 180 or 270 |
| `actions` | What it does, see below |

A key that doesn't fit the family throws ``PDFError/Code/invalidInput``.

`rotation` on its own turns the box about its middle. In design mode, `selection.rotate(by: 90)` on
the document's ``AnnotationCapability`` does the same for the selected fields. Fields turn in
quarters only.

To turn only what's inside the box, and leave the box where it stands, send `rotation` with a `box`. That's the frame
the contents are laid out in before the turn. It has the same middle as the `rect`, and at 90 and 270 its width and height
are swapped. For a `rect` of 120 by 24 points at (72, 200):

```json
{"rotation": 90, "box": {"x": 120, "y": 152, "width": 24, "height": 120}}
```

The field tools place fields upright on a page that's shown turned, so turn the
pages before you place anything. To place them along the page instead, register the change with the annotation tools of
each document you open. In the form's own `toolsJson`, `upright` is ignored:

```swift
try await annotations.tools.register(toolJSON: #"{"id":"form-text","upright":false}"#)
```

For a field tool of your own, declare it in `toolsJson` first and then register its id the same way.

To restack boxes, call ``AnnotationCapability/reorder(_:to:)`` with their refs in design mode.
Outside it that call doesn't know the boxes and throws ``PDFError/Code/notFound``.

### Actions

A box can act on a click (`activate`), on the pointer (`cursorEnter`, `cursorExit`, `mouseDown`,
`mouseUp`), on the cursor (`focus`, `blur`) and on its page (`pageOpen`, `pageClose`, `pageVisible`,
`pageInvisible`). This is a button that resets the form:

```json
{"actions": {"activate": {"type": "reset-form", "fields": null, "exclude": false}}}
```

The other types look like this. `fields` takes the same list of names as `targets`, or `null` for every
field, and `next` on any action holds a list of actions to run after it:

```json
{"type": "goto", "destination": {"kind": "fit", "page": {"kind": "objectNumber", "objectNumber": 3}}}
{"type": "named", "name": "NextPage"}
{"type": "uri", "uri": "https://example.com"}
{"type": "hide", "targets": [{"kind": "name", "name": "details"}], "hide": true}
{"type": "submit-form", "url": "https://example.com/forms", "fields": null}
{"type": "javascript", "script": "app.alert('Hello')"}
```

The page's `objectNumber` is the `pageObjectNumber` of its ``PageRef``. The names that work are `NextPage`,
`PrevPage`, `FirstPage`, `LastPage` and `Print`. A script, a submission or an address needs `doc.forms.script`.

> Important: `next` doesn't run in the order you write it. Scripts, hiding and resetting go first, and submitting,
> addresses, printing and moving to a page wait for the end. So a submission with a reset in its `next` sends
> the form after the reset, not the answers. Reset from your ``ActionSubmitHandler`` instead, once the answers have arrived.

An event
you leave out keeps its action, and `null` removes it. Writing them only stores them: they run
with the actions plugin (see <doc:LinksAndActions>). A button with an action on its click can't
become an image field until you remove the action.

## Scripts and totals

A field's `actions` hold up to four scripts: `keystroke`, `validate`, `format` and `calculate`. They
have no typed member either, so create the field with JSON:

@Snippet(path: "EmbedPDF/Snippets/BuildingForms/CalculateATotal")

In JSON you write a script as `{"type": "javascript", "script": "…"}`. Reading `fieldsJson` back
gives it wrapped in a `root`; don't write that form. Scripts need `doc.forms.script`, which
``FormCapability/canWriteScripts()`` tells you.

Calculations run in the form's order, `calculationOrder` in the snapshot. A new one joins at the
end, so a total that was made before the tax it adds comes out one step behind. Move the tax:
``FormCapability/reorderCalculations(_:to:)`` with `[tax.fieldRef]` and
`.before(field: total.fieldRef)`.

> Important: Keep to one script per write for now. A second calculated field, or a `format` script
> on the total, makes every write that triggers both fail with `operation-failed`. A `keystroke`
> script fails even by itself, since it runs twice.
> <doc:FormsAndSignatures> has the details.

## Copy fields

@Snippet(path: "EmbedPDF/Snippets/BuildingForms/CopyAndRestyleFields", slice: "duplicate")

``FormCapability/duplicate(_:options:)`` copies whole fields. Each copy is a new field under the next
free name, with the settings, scripts and look of its original and no value, unless you pass
`values: true`. `page` puts the copies on another page.

``FormCapability/duplicateWidgets(_:options:)`` copies boxes, as Duplicate does in a designer. A
radio button's copy is one more button in its group. Any other box becomes a new field.

### The same field on every page

@Snippet(path: "EmbedPDF/Snippets/BuildingForms/CopyAndRestyleFields", slice: "repeat")

What ``FormCapability/repeat(_:options:)`` makes depends on the field. An image field, such as
initials, becomes a new field on each page, to be filled in one by one. A text box, a checkbox or
a dropdown gets another box on each page that shows the same value. `repeatAs` set to `.boxes` or
`.fields` decides it yourself.

As boxes, a page that already shows the field is skipped, so it's safe to repeat again after adding
pages. As fields, it makes new ones each time. Signature fields can't be repeated, and one call
covers at most 2,000 pages.

## Delete fields and boxes

| Call | What goes |
|---|---|
| ``FormCapability/delete(_:)`` | The field and all its boxes |
| ``FormCapability/deleteWidget(_:)`` | One box. The field stays, even with none left |
| ``FormCapability/removeWidget(_:from:)`` | Only the link: the box stays on the page, in no field |

Many PDFs store a field with a single box as one object. Such a box can't be deleted or removed on
its own, and both calls throw ``PDFError/Code/invalidInput``; delete the field.

## Repair a form

Some PDFs show fields their form doesn't list, so apps disagree about what's in it. Those fields
have `recovered` set, and you can use them as they are. ``FormCapability/repair(bakeAppearances:)``
puts them in the form for good, and with `true` it also draws the boxes that have no look of their
own. It answers what it did as JSON:

```json
{"acroformCreated": false, "fieldsLinked": 1, "widgetsLinked": 0, "fieldsUnrepairable": 0,
 "appearancesBaked": 9, "needsAppearancesCleared": true}
```

> Warning: A repair can't be undone, and it clears the undo history. Run it right after opening.

## Undo, events and permissions

With `history()` on, each change here except a repair is one step to undo, however many fields it
touches.
`FormEvent` reports `.fieldCreated`, `.fieldUpdated` and `.fieldDeleted`, but nothing for a change to a box or
to the calculation order: see <doc:FormsAndSignatures>.

| Permission | What it allows |
|---|---|
| `doc.forms.modify` | Everything on this page except scripts, assigning fields to signers and changing boxes |
| `doc.annotate.modify` | Moving, resizing, turning and restyling boxes, and their captions and actions, beside `doc.forms.modify` |
| `doc.forms.script` | Writing scripts, submit actions and links, beside `doc.forms.modify` |
| `fields:set-group:group=buyer` | Putting new, copied and existing fields in the group `buyer`, beside `doc.forms.modify` |
| `fields:set-group:all` | The same for every group, and for `.anyone` |

A certified document can refuse design changes: ``FormCapability/canDesign()`` is `false` and `create`
throws ``PDFError/Code/permissionDenied``.
