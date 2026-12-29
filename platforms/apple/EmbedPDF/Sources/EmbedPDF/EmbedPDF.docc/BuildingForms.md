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
``PDFError/Code/invalidInput``, and a `create` that's refused, for that or any other reason, makes nothing.
Dots make a hierarchy: `billing.name` and `billing.email` share the parent `billing`. The parent is no field
itself, so `fields()` doesn't list it, but its name is taken too.

Each call here shows its change at once and returns when it's written.

| Family | Its own settings |
|---|---|
| `.text` | `maxLength`, `defaultValue`, `format`; JSON only: `multiline`, `password`, `comb` |
| `.checkbox` | `exportValue`, "Yes" unless you say. For a choice between answers use `.radio` |
| `.radio` | An `exportValue` for each button; JSON only: `noToggleToOff`, `radiosInUnison` |
| `.combobox` | `options`, `defaultValue` (an option's value), `format`; JSON only: `edit`, which lets people type a text that isn't an option |
| `.listbox` | `options`; JSON only: `multiSelect`, and `defaultValue` as an array of option values, more than one only with `multiSelect` |
| `.pushbutton` | `takesImage`, `layout`; the caption is in the box's JSON |
| `.signature` | None. It can't be for `.anyone`. Until it's signed it shows only its border and background |

Every family takes these too, signature fields included, when you create the field or change it:

| Setting | What it's for |
|---|---|
| `alternateName` | The name people see and VoiceOver reads |
| `mappingName` | A second name, for other apps that export the form's data |
| `readOnly` | People can't change the value. Your code can |
| `required` | ``FormCapability/validate()`` lists the field while it's empty |
| `noExport` | A submission and a bundle leave the value out |
| `groupId` or `assignment` | Who fills it in. Without either it's `.unassigned` |
| `purpose`, `placeholder` | See "Purpose and placeholder" below |

`defaultValue` is what a reset puts back.

A dropdown's options have a label people see and a value the form stores:

@Snippet(path: "EmbedPDF/Snippets/BuildingForms/CreateFields", slice: "dropdown")

A radio group is one field with a box per answer. ``FormCapability/addWidget(to:_:)`` adds the next
button, and picks `Choice3` and so on for one without an export value. "Off" is taken: it means no
button is chosen.

@Snippet(path: "EmbedPDF/Snippets/BuildingForms/CreateFields", slice: "radio")

A text field, a dropdown or a checkbox takes more boxes the same way, on any page, and they all show the
same value. A checkbox's new box gets the first one's export value unless you give it one, so the two are
checked together. One whose export value is already the checked one starts checked.

A box added without a place takes the size of the field's last box on that page and continues the row or column. Its
colors and font are those of the field's last box, whatever page that's on. At the page's edge a new row or column starts. On a page where the field has
no box yet, leaving out the place throws ``PDFError/Code/invalidInput``.

An image field is a push button that takes a picture, for a logo, a photo or initials:

@Snippet(path: "EmbedPDF/Snippets/BuildingForms/CreateFields", slice: "image")

`layout` says where a button shows its caption and image: `.caption`, `.image`, `.captionBelow`,
`.captionAbove`, `.captionRight`, `.captionLeft` or `.captionOver`.
Without one it's `.caption`, also for an image field: a picture set on it is stored but doesn't show.
The picture is scaled to fit whole inside the border and centered, never cropped or stretched. All boxes of a
button share it, and one added later gets it too, on an image field with the same `layout`.

To turn a button you already have into an image field, in Acrobat too, update it with
`FormFieldPatch(takesImage: true)`, and set its box's `layout`. `false` turns it back. Although it stores
a script, the `takesImage` update needs `doc.forms.modify` only. Setting the `layout` needs `doc.annotate.modify` too.

That script, on the click of every box, is all that makes an image field: not the name, the `layout` or a picture.
So `takesImage` throws for a button without a box, and changing or removing the `activate` action of one box
makes the whole field an ordinary button. An ordinary button can show a picture, but it gets no tint or placeholder, and
`validate()` never asks for it.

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
Without `widgets` the field stands on no page until you add a box.

`comb` spreads a text over equal cells, one character in each, for a code or an account number. Set
`maxLength` with it, since that's the number of cells. `multiline` and `password` go in the same place:

```json
{"kind": "text", "name": "code", "comb": true, "maxLength": 6,
 "widgets": [{"page": {"kind": "objectNumber", "objectNumber": 2},
              "rect": {"x": 72, "y": 200, "width": 120, "height": 24}}]}
```

An entry of `widgets`, or a `placementJSON`, takes the keys in "The look of a box" below, `rotation` and
`actions` included, but not `hidden`, `noView`, `print` or `readOnly`. Those are ignored without an error, so set them
with ``FormCapability/updateWidget(_:_:)`` afterwards. A button can work from the start:

@Snippet(path: "EmbedPDF/Snippets/BuildingForms/AmountsAndButtons", slice: "button")

The caption stands in the middle of the button, in the box's own font, size and color.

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
A field from a `form…` tool isn't required, and its box prints: white, or light gray for a push button, with a gray border of 1 point. An empty one from
a `signer…` tool prints nothing. These are only settings, so you can turn either kind of field into the other later.

| Tool | Places | Click size |
|---|---|---|
| ``ToolID/signerSignature`` | Signature field | 160 × 48 |
| ``ToolID/signerInitials`` | Image field for initials | 72 × 36 |
| ``ToolID/signerDateSigned`` | Read-only date, not required | 100 × 24 |
| ``ToolID/signerName``, ``ToolID/signerEmail``, ``ToolID/signerOrganization``, ``ToolID/signerOrganizationTitle`` | Text box | 160 × 24 |

A placed field is named after its kind and a number, such as `text_1`; `update` renames it. It's selected at once, so
`selectedField()` can fill your settings panel. The tool stays active for the next one, unless the annotation settings
have `{"afterCreate": {"tool": "default"}}`, which here goes back to ``ToolID/formEdit``. No preview follows the pointer
before the click.

### Design mode

``ToolID/formEdit`` and the field tools put the form in design mode: fields select, move, resize and
delete as annotations do, and don't fill in. Any other annotation tool shows the form without
taking input, and ``ToolID/pointer`` goes back to filling in. ``FormCapability/isDesigning()`` and
``FormCapability/layerMode()`` say which it is. Read the first after each interaction `.toolChanged` to show the
field tools in place of your usual toolbar, as <doc:PanelsAndToolbars> does for other modes. ``FormCapability/selectedField()`` is the field whose
box is selected, `nil` for a mixed selection, and ``FormCapability/selectedFields()`` has them all.

Design mode needs `doc.forms.modify`, and `doc.annotate.modify` to move, resize, turn or restyle a
box. Without the second, a drag does nothing and reports nothing. Ask ``FormCapability/canDesign()``
before you show the button for it: it answers for the first permission only.
Without that right the design tools still activate, but they select and place nothing, `isDesigning()` is `false`, and
the form shows without taking input. Without the annotation plugin it's `false` too.

The selection is the annotations' own, so ``AnnotationCapability`` works on fields and annotations together:
`selection.update` changes the look of the boxes, `selection.duplicate(offset:)` copies the selected fields and selects the
copies, and each is one step to undo. For the boxes they need the form permissions above. `update(_:_:)` with a box's ref
throws ``PDFError/Code/invalidInput``: use ``FormCapability/updateWidget(_:_:)``.

To select a field you made from code, so that its settings show and people can drag it into place:

@Snippet(path: "EmbedPDF/Snippets/BuildingForms/SelectNewFields", slice: "select")

> Important: The current version draws nothing over the fields in design mode: no tint, no edge and no
> placeholder. A field placed with a `signer…` tool has no border or background of its own, so nobody can see
> it or tell whose it is. Draw them yourself as below until
> [issue 228](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/228) is fixed. Take the
> overlay out when you move to a version with the fix, or both will draw.

A box's ``AnnotationInfo`` says what to draw. `accent` is the tint: its group's color, else
`fields.anyoneTintColor` or `fields.tintColor` from the form settings. `outline` is the edge of a box that
has neither a tint nor a border, in your own accent color when its `color` is `nil`. `placeholder` is the text.
``AnnotationCapability/list(_:)`` leaves form boxes out, so ask ``AnnotationCapability/get(_:)`` for
each one. It has them in design mode only.

@Snippet(path: "EmbedPDF/Snippets/BuildingForms/FormDesigner", slice: "paint")

### Put a designer together

This screen has a palette of tools, the page with the overlay from above, an outline and handles for
what's selected, and a switch between designing and filling in. Pass it the panel from "Build a settings
panel" below, as in `FormDesigner(data: data) { FieldSettingsPanel(form: $0, field: $1) }`:

@Snippet(path: "EmbedPDF/Snippets/BuildingForms/FormDesigner", slice: "designer")

A list of the fields beside it reaches the ones that are hard to find on the page:

@Snippet(path: "EmbedPDF/Snippets/BuildingForms/FieldList", slice: "list")

It names fields as the form does, and a radio group once for each button.

### Say who new fields are for

Before the sender places fields for a signer, pass the signer to
``FormCapability/setDesignAssignment(_:)``: `.group(groupId: "buyer")`, `.anyone` or `.unassigned`.
Every field placed after that goes to them. While it's `.anyone`, the tools for signatures and the signing date
place nothing and report no error, because those fields belong to one signer. The initials tool does place a field,
and the first signer's initials then fill it for everyone. Set a group before you use any of them.
Turn those buttons off meanwhile. For a date anyone may fill in, use a plain text field with a date format.

It starts as `.unassigned`. ``FormCapability/setDesignGroup(_:)`` is short for the group case, and
`nil` goes back to `.unassigned`. ``FormCapability/designAssignment()`` and
``FormCapability/designGroup()`` tell a toolbar which signer is chosen. Only the tools follow it:
`create`, `duplicate` and an import don't, so pass `groupId` or `assignment` from code. For a group this
user may not give fields to, and for `.anyone` without that right, both setters throw
``PDFError/Code/permissionDenied``. Leaving fields to no one, or taking one out of its group, needs no
`fields:set-group`. Neither does the user's own group, the `groupId` of their ``SyncIdentity``, or
an update that repeats the assignment a field has.

For fields already on the page,
``FormCapability/assign(_:to:)`` takes the fields and the new assignment, as in
`form.assign(selected.map(\.fieldRef), to: .group(groupId: "seller"))`.
``FormCapability/canAssign(_:)`` says whether this user may. <doc:SigningFlow> builds the whole flow.

### Make a tool of your own

A tool's definition is JSON in the form settings. Extend a built-in tool under a new id:

@Snippet(path: "EmbedPDF/Snippets/BuildingForms/AddAFieldTool", slice: "define")

@Snippet(path: "EmbedPDF/Snippets/BuildingForms/AddAFieldTool", slice: "use")

`field` takes the settings of a new field, all but its kind, name, boxes and group. `defaults` is its box's style,
such as `{"color": null}` for no border, and `clickCreate` the size of a click. An entry with a built-in id and no
`extends` changes that tool, as the second one here does: the signing date is `yyyy-mm-dd` otherwise.

Documents read the list when they open, so a document that's already open doesn't get the tool.
`FormConfig` can't hold the list, which means the very first document can't have one either. A
mistake shows late: an unknown id without `extends`, or an existing one with it, is accepted here, then makes the
next open throw `operation-failed`. Each update replaces the whole list; `"[]"` empties it.

## Change a field

``FormCapability/update(_:_:)`` takes a `FormFieldPatch`. A member you leave out keeps its value. To
take a setting away, name it in `clear`: `FormFieldPatch(clear: [.maxLength, .placeholder])`.
It also takes `.alternateName`, `.mappingName`, `.defaultValue`, `.purpose`, `.format` and `.groupId`.
Setting and clearing the same one throws ``PDFError/Code/invalidInput``. An update can't change the family or
the boxes: make a new field, or see "The look of a box" below.

- `name` renames the last part only: `"contact"` turns `billing.name` into `billing.contact`, and
  a name with a dot is refused. So is one that another field under the same parent has. A field can't move to
  another parent.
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

What to draw for the other controls, and what to send:

| `control` | Draw | Write |
|---|---|---|
| `.text` | A text box. With `trimmed`, trim the text; `maxLength` is the most it takes, 256 for a placeholder | The text, or `null` when nothing is left |
| `.flag` | A switch | `true` or `false` |
| `.number` | A number box, from `min` up | The number, or `null` for none |
| `.choice` | A menu of `options`. With `free`, people may type another value | The option's `value`, or `null` |
| `.choices` | A list of `options` where several can be chosen | An array of values |
| `.options` | An editor for a dropdown's or list's own options | An array of `{"label": …, "value": …}` |
| `.assignment` | A menu of `assignments`, "Filled in by" | The assignment, such as `{"kind": "group", "groupId": "buyer"}` |
| `.format` | A menu of `datePatterns` and `timePatterns` | `{"kind": "date", "pattern": "yyyy-mm-dd"}`, or `null` |

Labels are English, and `labelKey` is there for your own translations. While the document has groups, a `groupId` menu
comes along, with the groups this user may give the field to. Often there's an `assignment` too, with the same label: draw that
one and leave `groupId` out. `purpose` offers the ids it knows and the field's own;
``FormCapability/purposes()`` has labels to show for them. When ``FormCapability/canWriteScripts()``
is `false`, hide what your app offers for scripts, submissions and links.

## Purpose and placeholder

A `purpose` says what belongs in a field, so an app can fill it in for people (see <doc:FormData>).
``FormCapability/purposes()`` lists the known ones with labels, all about the signer: `name` (the full name),
`email`, `organization` (the company), `organization-title` (the job title), `date-signed` (the day of signing),
`signature` and `initials`. Any other text works too, for purposes only your app knows, under the same rules as a
placeholder. Every family can have one, buttons and signature fields included.

A `placeholder` is what an empty box says, 1 to 256 characters with no space at either end; anything else throws
``PDFError/Code/invalidInput``. Without one, a field with a known purpose shows that purpose's label. One with a purpose
of your own has no label to show, so give it a placeholder. Text boxes, dropdowns, signature fields and image
fields show it, only to people who may fill them in, and as you wrote it: only the labels are translated. The
placeholder is on screen only. It's never the field's value, and it doesn't print.

Both are saved in the PDF as entries of this package's own, which other apps ignore.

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
`yyyymmdd` is refused. So are a weekday, quoted words, a year, month or day named twice, and more than 64 characters.
A date pattern may end in one time; a time on its own is `.time(pattern: "HH:MM")`: the hour, `:MM`, then `:ss` and `tt` if
you like. No call checks a pattern first. `create` and `update` throw ``PDFError/Code/invalidInput`` for a bad one and change
nothing, so show that error beside the control. For a menu, the `format` property of ``FormCapability/fieldSettings(_:)``
has Acrobat's 14 date patterns in `datePatterns`, such as `mm/dd/yy` and `mmmm d, yyyy`, and its 4 time
patterns in `timePatterns`. Write the chosen one back as `.date(pattern:)` or `.time(pattern:)`. A field reads as `.date` or `.time` when its format script is one of Acrobat's own calls for that. Any other
script, such as one for an amount or a percentage, reads as `.other`, which you can clear but not set: write
the scripts themselves, as in "Scripts and totals" below. A field with only a `keystroke` script has no format.

The format is stored as Acrobat's own format scripts, so a date field made in Acrobat reads as one here. Setting a format replaces the
field's `format` and `keystroke` scripts, and undo brings them back. A patch that has a `format` and also names
one of those two scripts in `actions` throws ``PDFError/Code/invalidInput``.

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
| `hidden`, `noView`, `print` | `true` for `hidden` keeps the box off the screen and off paper, and for `noView` off the screen only. `false` for `print` keeps it off paper |
| `actions` | What it does, see below |

A key that doesn't fit the family throws ``PDFError/Code/invalidInput``.
`fontFamily` takes one of the 14 names in <doc:FreeText>; any other font throws too. A new `fontSize` or
`fontColor` alone keeps the font the box has, even one the PDF embeds. Without a `checkStyle` a checkbox
draws a check and a radio button a circle, and `null` goes back to that.

A `readOnly` here is the box's own flag and stops nobody from filling in. Set the field's `readOnly` instead.

`rotation` counts clockwise, and on its own turns the box about its middle. `rect` alone moves or resizes a turned box and
keeps the turn. In design mode, `selection.rotate(by: 90)` on the document's ``AnnotationCapability`` turns the selected
fields, several about their common middle, and one near the edge is moved to stay on its page. Fields turn in quarters
only and get no rotation handle, so give people a button. By 45 nothing happens, and nothing is thrown.
A turned box reads back with its `rotation`, its `rect`, which is where it stands, and its `box`, the frame before the turn.

To turn only what's inside the box, and leave the box where it stands, send `rotation` with a `box`. That's the frame
the contents are laid out in before the turn. It has the same middle as the `rect`, and at 90 and 270 its width and height
are swapped. For a `rect` of 120 by 24 points at (72, 200):

```json
{"rotation": 90, "box": {"x": 120, "y": 152, "width": 24, "height": 120}}
```

The PDF itself stores the turn counterclockwise, so what's 90 in the file, or in an app that shows the file's number,
is 270 here.

A signature box with a mark in it can still be moved and resized, mark included. New colors, fonts and borders throw
``PDFError/Code/invalidInput``.

The field tools place fields upright on a page that's shown turned, in the click size as people see it, and the
field keeps that turn as its `rotation`. So turn the pages before you place anything, and turn the page itself: a turned
view isn't saved. To place them along the page instead, register the change with the annotation tools of
each document you open. In the form's own `toolsJson`, `upright` is ignored:

```swift
try await annotations.tools.register(toolJSON: #"{"id":"form-text","upright":false}"#)
```

For a field tool of your own, declare it in `toolsJson` first and then register its id the same way.

To restack boxes, call ``AnnotationCapability/reorder(_:to:)`` with their refs in design mode.
Outside it that call doesn't know the boxes and throws ``PDFError/Code/notFound``. On a page without a tab order of
its own, this also changes the order Tab and `focusNext(_:)` take.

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
you leave out keeps its action, and `null` removes it. `{"actions": null}` removes them all. Writing them only stores them: they run
with the actions plugin (see <doc:LinksAndActions>). A button with an action on its click can't
become an image field until you remove the action.

## Scripts and totals

A field's `actions` hold up to four scripts. `keystroke` checks what's typed, `validate` accepts or
refuses the finished value, `format` changes only how it shows, and `calculate` works the value out from
other fields. They have no typed member either, so create the field with JSON:

@Snippet(path: "EmbedPDF/Snippets/BuildingForms/CalculateATotal")

In JSON you write a script as `{"type": "javascript", "script": "…"}`. Reading `fieldsJson` back
gives it wrapped in a `root`; don't write that form. These four take scripts only, and any other action
belongs on a box. For more than one script on an event, put the others in `next`. An update changes only the scripts
it names, and `null` removes one: `{"actions": {"validate": null}}`. Writing a script needs
`doc.forms.script`, which ``FormCapability/canWriteScripts()`` tells you. Removing one doesn't.

Acrobat's own functions work in a script. This field shows its number as an amount in dollars:

@Snippet(path: "EmbedPDF/Snippets/BuildingForms/AmountsAndButtons", slice: "price")

Calculations run in the form's order, `calculationOrder` in the snapshot. A new one joins at the
end, so a total that was made before the tax it adds comes out one step behind. Move the tax:
``FormCapability/reorderCalculations(_:to:)`` with `[tax.fieldRef]` and
`.before(field: total.fieldRef)`. A field without a calculation isn't in the order, and naming one throws
``PDFError/Code/notFound``. One leaves the order when you remove its `calculate` script or delete it.

> Important: Keep to one script per write for now. A second calculated field, or a `format` script
> on the total, makes every write that triggers both fail with `operation-failed`. A `keystroke`
> script fails even by itself, since it runs twice. So does a price with a `format` script as soon as a total adds it up.
> <doc:FormsAndSignatures> has the details.

A calculated value proves nothing to a server. Another app can skip the script and save any total, so work it
out again from the fields it adds up.

## Copy fields

@Snippet(path: "EmbedPDF/Snippets/BuildingForms/CopyAndRestyleFields", slice: "duplicate")

``FormCapability/duplicate(_:options:)`` copies whole fields. Each copy is a new field under the next
free name, with the settings, scripts and look of its original and no value, unless you pass
`values: true`, which brings a button's picture too. A signature is never copied: the copy is an empty field.
`page` puts the copies on another page.

``FormCapability/duplicateWidgets(_:options:)`` copies boxes, as Duplicate does in a designer. A
radio button's copy is one more button in its group. Any other box becomes a new field, and boxes of one
field copied together become one new field with all of them.

Both return the new `fields` and `widgets`, and in `droppedJson` what was left out and why, with the reasons
<doc:FormData> lists. A date or time format comes along even without `doc.forms.script`. A ref
the form doesn't have throws ``PDFError/Code/notFound``, and then nothing is copied. Copy a few hundred
fields at a time at most: 500 copies of one field took about 30 seconds on a Mac, and 2,000 fields about 4 minutes. More than
10,000 fields in one `duplicate` are refused, but only after a long wait.

### The same field on every page

@Snippet(path: "EmbedPDF/Snippets/BuildingForms/CopyAndRestyleFields", slice: "repeat")

What ``FormCapability/repeat(_:options:)`` makes depends on the field. An image field, such as
initials, becomes a new field on each page, to be filled in one by one. A text box, a checkbox, a radio group or
a dropdown gets another box on each page that shows the same value. A radio group gets `radiosInUnison` with it, so
the same answer is checked everywhere. `repeatAs` set to `.boxes` or
`.fields` decides it yourself. For some pages only, name them:
`FormRepeatOptions(pages: .pages(pages: [second, third]))`, each a ``PageRef``.

Every box on the field's first page is repeated, so a field in the header and the footer gets both. Each stands at the
same place as people see it, also on a page that's turned, and is moved in where the page is smaller. The result's `fields`
holds the field itself for boxes and the new ones for fields. When no page got anything, it's empty. Undo takes the
new fields out again, except one that has changed since in a way that's no step of its own, as `setButtonImage` does.

As boxes, a page that already shows the field is skipped, so it's safe to repeat again after adding
pages. As fields, it makes new ones each time. Signature fields can't be repeated, and one call
covers at most 2,000 pages and makes at most 10,000 fields and boxes.

## Delete fields and boxes

| Call | What goes |
|---|---|
| ``FormCapability/delete(_:)`` | The field and all its boxes |
| ``FormCapability/deleteWidget(_:)`` | One box. The field stays, even with none left, and is returned as it is now |
| ``FormCapability/removeWidget(_:from:)`` | Only the link: the box stays on the page, in no field |

Many PDFs store a field with a single box as one object. Such a box can't be deleted or removed on
its own, and both calls throw ``PDFError/Code/invalidInput``; delete the field.

In design mode, ``AnnotationSelectionCapability/delete()`` deletes the selected boxes, as a Delete key would. Unlike
`deleteWidget(_:)`, it takes the whole field along with its last box. ``AnnotationCapability`` knows the boxes in
that mode only, so from code use the calls above.

## Repair a form

Some PDFs show fields their form doesn't list, so apps disagree about what's in it. Those fields
have `recovered` set, and you can use them as they are. ``FormCapability/repair(bakeAppearances:)``
puts them in the form for good, and with `true` it also draws the boxes that have no look of their
own. In a form with `needsAppearances` set, it draws every box again and clears that flag. It never draws push buttons
or signature fields. It answers what it did as JSON:

```json
{"acroformCreated": false, "fieldsLinked": 1, "widgetsLinked": 0, "fieldsUnrepairable": 0,
 "appearancesBaked": 9, "needsAppearancesCleared": true}
```

In order: whether the PDF got a form it didn't have, the fields and boxes put into it, the fields that couldn't be, the
boxes drawn, and whether the flag was cleared. There's also a `meta` member, which you can ignore. A second repair finds nothing to do, so it's safe to run on every file.

> Warning: A repair can't be undone, and it clears the undo history. Run it right after opening.

## Undo, events and permissions

With `history()` on, each change here except a repair is one step to undo, however many fields it
touches.
`FormEvent` reports `.fieldCreated`, `.fieldUpdated` and `.fieldDeleted`, but nothing for a box that's moved, restyled or
restacked, or for the calculation order: see <doc:FormsAndSignatures>. A `duplicate` sends one `.fieldCreated` for each copy.

| Permission | What it allows |
|---|---|
| `doc.forms.modify` | Everything on this page except scripts, assigning fields to signers and changing boxes |
| `doc.annotate.modify` | Moving, resizing, turning and restyling boxes, and their captions and actions, beside `doc.forms.modify` |
| `doc.forms.script` | Writing scripts, submit actions and links, beside `doc.forms.modify` |
| `fields:set-group:group=buyer` | Putting new, copied and existing fields in the group `buyer`, beside `doc.forms.modify` |
| `fields:set-group:all` | The same for every group, and for `.anyone` |

A certified document can refuse design changes: ``FormCapability/canDesign()`` is `false` and `create`
throws ``PDFError/Code/permissionDenied``.
