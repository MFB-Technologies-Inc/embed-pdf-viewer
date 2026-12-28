# Build forms

Place fields on a page with the form tools, or create and change them from code. There's no
ready-made builder screen: the form plugin gives you the tools, the selection and the settings, and
you draw the toolbar and the panels. To fill a form in, see
[Fill forms and handle signatures](forms-and-signatures.md).

Everything here changes the document, so it needs the `doc.forms.modify` permission. Moving or restyling a
box needs `doc.annotate.modify` too. The one
exception is [`setButtonImage`](#buttons-and-image-fields), which only needs the right to fill in.
`form.canDesign()` says whether the user has it. On a signed document, a change the signatures don't
allow is refused with `permission-denied`.

## Turn on design mode

Design mode selects and moves fields through the annotation plugin, so add it next to the form
plugin. `history` gives you undo.

<!-- sample: BuildForms.kt#builder-config -->
```kotlin
val config = ViewerConfigBuilder()
    .interaction()
    // Design mode selects and moves fields through the annotation plugin.
    .annotation()
    .form(FormConfig())
    .history()
    .build()
```

Design mode is on while `ToolId.FORM_EDIT` or a field tool is active. The pointer, `PAN` and
`FORM_FILL` fill the form in, and any other tool only shows it. In `PdfReader` only the default tool, which is
the pointer unless you change it, does: under `PAN` or `FORM_FILL` a tap on a field does nothing. Call
`activateDefaultTool()` to go back to filling in. In a suspend function, use the
started `viewer` and open `document` to switch.

<!-- sample: BuildForms.kt#design-mode -->
```kotlin
val hub = viewer.interaction(document)
if (on) {
    // Each tap on an empty spot now places a text field and selects it.
    hub.activateTool(ToolId.FORM_TEXT)
} else {
    // Back to the pointer, which fills forms in.
    hub.activateDefaultTool()
}
println("designing: ${viewer.form(document).isDesigning()}")
```

In design mode a tap selects a field instead of filling it in. `form.selectedField()` and
`form.selectedFields()` return the selected fields, and the calls on
`viewer.annotations(document).selection` work on their boxes: `rotate(90.0)`, `resetRotation()` and
`delete()`. Outside design mode the annotation plugin doesn't know the boxes, and a change that names
one throws `not-found`. `PdfReader` needs its `TOOLS` feature to place fields, and
[you draw the selection outline](compose-reader.md#select-move-and-resize-annotations).

## Place fields with a tool

A tap on an empty part of the page places a field of the size below, and a drag draws its box. A press
on a field or an annotation selects or moves that instead. The new field is selected and the tool stays
active, so the next tap on an empty part places another. To go back to `FORM_EDIT` after each field, set
`"afterCreate": {"tool": "default"}` in the [annotation settings](annotations.md#change-the-settings). Fields are named after their kind: `text_1`, `text_2`.

| Tool | Field | Size of a tap, in points |
| --- | --- | --- |
| `FORM_TEXT` | Text | 160 × 24 |
| `FORM_CHECKBOX` | Checkbox | 18 × 18 |
| `FORM_RADIO` | Radio group with one button | 18 × 18 |
| `FORM_COMBOBOX` | Dropdown with two options | 140 × 24 |
| `FORM_LISTBOX` | List box with two options | 140 × 72 |
| `FORM_BUTTON` | Push button | 100 × 28 |
| `FORM_SIGNATURE` | Signature | 160 × 48 |
| `ToolId("form-image")` | Image field | 120 × 90 |
| `ToolId("signer-signature")` | Signature | 160 × 48 |
| `ToolId("signer-initials")` | Image field for initials | 72 × 36 |
| `ToolId("signer-date-signed")` | Read-only date of signing | 100 × 24 |
| `ToolId("signer-name")` | Name | 160 × 24 |
| `ToolId("signer-email")` | Email address | 160 × 24 |
| `ToolId("signer-organization")` | Organization | 160 × 24 |
| `ToolId("signer-organization-title")` | Job title | 160 × 24 |

The tools with no constant take their id as text. Use the `form-` tools for a form that anybody
fills in: their boxes have a border and a background, and aren't required. Use the `signer-` tools
for a document you send out to be signed. Their boxes have neither, so the page looks finished once
it's filled in. They come with a [purpose](#say-what-a-field-is-for), and all but the date are
required.

### Give fields to a signer

Every field can belong to one person, by group id, or to anyone.
[Name the groups first](signing-flow.md#put-fields-in-groups). This gives the
selected fields to one person, and does the same for the fields placed next.

<!-- sample: BuildForms.kt#give-to-signer -->
```kotlin
val form = viewer.form(document)
val signer: FormFieldAssignment = FormFieldAssignmentGroup(groupId)
if (!form.canAssign(signer)) return
form.assign(form.selectedFields().map { it.fieldRef }, signer)
// Fields placed with a tool from now on are this person's too.
form.setDesignAssignment(signer)
```

Pass `FormFieldAssignmentAnyone` for fields any signer may fill in, or `FormFieldAssignmentUnassigned`
to take a field back. A signature field and a date of signing always need a person: giving one to
anyone throws `invalid-input`, and while the design assignment is anyone their tools place nothing.
Giving a field to a group needs `fields:set-group:group=<id>` or `fields:set-group:all`, except the
user's own group. Giving it to anyone needs `fields:set-group:all`. Taking it back needs neither.

[Place the fields](signing-flow.md#place-the-fields) creates each signer's fields from code, and says
what the signing tools' fields do later.

### Make a tool of your own

`toolsJson` adds field tools. An entry names the tool it `extends` and what its fields start with.

<!-- sample: BuildForms.kt#own-tool -->
```kotlin
// The settings are every document's, and a document reads its tools once, when it opens.
viewer.form(first).updateSettings(
    FormSettingsPatch(
        toolsJson = """[{
            "id": "vat-number",
            "extends": "form-text",
            "field": {"purpose": "vat-number", "placeholder": "VAT number", "required": true},
            "defaults": {"fontSize": 10},
            "clickCreate": {"width": 120, "height": 20}
        }]""",
    ),
)
val document = viewer.open(bytes, name = "invoice.pdf")
viewer.interaction(document).activateTool(ToolId("vat-number"))
return document
```

`defaults` takes the [look keys](#style-a-widget). The list replaces the one you set before, so send
all your tools each time. An entry with a built-in tool's id and no `extends` changes that tool.
Documents that are already open keep the tools they have.

> Note: `updateSettings` only checks that `toolsJson` is a JSON list. An entry with a mistake, such as
> an unknown tool in `extends` or an id that's already taken, makes every document you open after it
> fail. Set a corrected list, or call `resetSettings()`, and documents open again. Both need a document
> that's still open. With none open, start a new viewer; with `PdfReader`, call `model.close()` and open again.

## Create fields from code

[The first example](forms-and-signatures.md#design-fields) creates a text field. `bounds` is in page
space, and a name with dots, such as `applicant.email`, puts the field under a parent. This one
creates a dropdown, and a radio group of two buttons.

<!-- sample: BuildForms.kt#choices -->
```kotlin
val form = viewer.form(document)
form.create(
    FormCreateFieldInput(
        family = FormFieldFamily.COMBOBOX,
        name = "country",
        page = page,
        bounds = Rect(x = 72.0, y = 240.0, width = 160.0, height = 24.0),
        options = listOf(FormChoiceOptionInput("Netherlands", "nl"), FormChoiceOptionInput("Belgium", "be")),
    ),
)
val plan = form.create(
    FormCreateFieldInput(
        family = FormFieldFamily.RADIO,
        name = "plan",
        page = page,
        bounds = Rect(x = 72.0, y = 280.0, width = 18.0, height = 18.0),
        exportValue = "monthly",
    ),
)
// Each further button is a widget of the same field, with an export value of its own.
form.addWidget(
    plan.fieldRef,
    FormWidgetPlacement(page = page, bounds = Rect(x = 72.0, y = 306.0, width = 18.0, height = 18.0), exportValue = "yearly"),
)
```

`addWidget` works for every kind. For a text field it adds a second box that shows the same value.
For a choice between boxes, use a radio group. A checkbox whose boxes each have their own `exportValue` is
one too, but only from code: in `PdfReader` a tap on any of its boxes checks the first, or clears the field
when one is checked. And [exported values](forms-and-signatures.md#store-values-and-fill-them-in-later) don't
say which box is checked, and a copy made by [`import`](#copy-a-design-to-another-document) or by `duplicate`
with `values` checks the first. Set the right one again with
`setValue(FormValueInputValue(exportValue), ref)`. Leave out the bounds
and the new box goes next in line after the last one, with the same size and look. A radio button
you add without an `exportValue` gets the next free `Choice2`, `Choice3`. In `create` each needs one.

`update` throws `invalid-input` for a member that doesn't belong to the kind. `create` with JSON checks
less: an on or off setting of another kind, or a `defaultValue` on a kind that has none, is ignored without an
error. `edit` on a list box, or `multiSelect` on a dropdown, also loses every other on or off setting in the
call, `required` and `readOnly` included. The ones marked JSON have no typed member:
pass them to [`create` or `update` as JSON](#change-a-field).

| `family` | Its own settings | JSON only |
| --- | --- | --- |
| `TEXT` | `format`, `defaultValue`, `maxLength` | `multiline`, `password`, `comb` |
| `CHECKBOX` | `exportValue` of each box. Left out, it's `Yes` from `create`, and the first box's value from `addWidget`. | |
| `RADIO` | `exportValue` of each button | `noToggleToOff`, `radiosInUnison` |
| `COMBOBOX` | `options`, `format`, `defaultValue` | `edit` |
| `LISTBOX` | `options` | `multiSelect`, `defaultValue` as a list |
| `PUSHBUTTON` | `takesImage`, `layout` | |
| `SIGNATURE` | | |

Every kind takes `name`, `alternateName`, `mappingName`, `readOnly`, `required`, `noExport`,
`purpose`, `placeholder` and either `groupId` or `assignment`, not both. `FormCreateFieldInput` has
only some of these, and `maxLength` and `defaultValue` aren't among them. Set the rest with `update`.

### Buttons and image fields

A push button does what its action says, in a viewer with the actions plugin. Without it a press does
nothing. Add `.actions(ActionsConfig())` to your config, or with `PdfReader` pass
`configure = { it.actions(ActionsConfig()) }` to its model.
[Decide what a PDF may do](links-and-actions.md#decide-what-a-pdf-may-do) has the rules. An image field is a push button with `takesImage`, and the
person who fills in the form puts a picture in it.

<!-- sample: BuildForms.kt#buttons -->
```kotlin
val form = viewer.form(document)
form.create(
    FormCreateFieldInput(
        family = FormFieldFamily.PUSHBUTTON,
        name = "applicant.photo",
        page = page,
        bounds = Rect(x = 420.0, y = 72.0, width = 120.0, height = 90.0),
        takesImage = true,
        layout = FormWidgetLayout.IMAGE,
    ),
)
val reset = form.create(
    FormCreateFieldInput(
        family = FormFieldFamily.PUSHBUTTON,
        name = "reset",
        page = page,
        bounds = Rect(x = 72.0, y = 700.0, width = 100.0, height = 28.0),
    ),
)
// The caption, the look and the action are the widget's, and take JSON.
val widget = form.widgets(reset.fieldRef).first().annotationRef
form.updateWidget(
    widget,
    """{"caption":"Start over","interiorColor":"#e5e7eb","fontSize":12,
        "actions":{"activate":{"type":"reset-form","fields":null,"exclude":false}}}""",
)
```

To give a button a picture of its own, such as a logo, call `form.setButtonImage(ref, bytes)` with a
PNG, a JPEG or a one-page PDF, and pass `null` to take it out. Undo doesn't cover that call, and
anyone who may fill the button's field in may make it: `doc.forms.fill` is enough.

The picture shows only if the widget's `layout` has room for it. A button or image field you create from code
without a `layout` gets `caption`, which hides it. Pass a `layout` to `create`, or change it with
`form.updateWidget(widget, """{"layout":"image"}""")`. `image` shows the picture alone, and `caption-below`,
`caption-above`, `caption-right`, `caption-left` and `caption-over` add the caption at that spot.

## Change a field

<!-- sample: BuildForms.kt#change-field -->
```kotlin
val form = viewer.form(document)
val renamed = form.update(
    comments,
    // `clear` removes a setting; a member you leave out stays as it is.
    FormFieldPatch(name = "remarks", alternateName = "Anything else?", clear = listOf(FormFieldPatchKey.MAX_LENGTH)),
)
// The settings the typed patch doesn't have. After a rename, use the ref that came back:
// one made from the old name no longer matches.
form.update(renamed.fieldRef, """{"multiline":true}""")
// The list replaces the old one whole.
form.update(country, FormFieldPatch(options = listOf(FormChoiceOptionInput("Luxembourg", "lu"))))
```

`clear` takes `ALTERNATE_NAME`, `MAPPING_NAME`, `DEFAULT_VALUE`, `MAX_LENGTH`, `PURPOSE`, `FORMAT`,
`GROUP_ID` and `PLACEHOLDER`. A new `name` replaces the last part of the full name, so
`applicant.comments` becomes `applicant.remarks`. The field stays under its parent. New options drop a
choice that's no longer among them, except in an editable dropdown, which keeps it as typed text. A `maxLength` below the length of the current value is
refused.

### Say what a field is for

`purpose` records what goes in a field. `form.purposes()` lists the ones the viewer knows: `name`,
`email`, `organization`, `organization-title`, `date-signed`, `signature` and `initials`. You can
write your own word too. The viewer keeps it but doesn't act on it.

An empty field shows its `placeholder`, or else the name of its purpose. Text fields, dropdowns,
signature fields and image fields show one; checkboxes, radio buttons and list boxes don't. A
placeholder is never the field's value and isn't exported. Both texts are
1 to 256 characters with no space at either end, or the call throws `invalid-input`.

### Dates and times

`format` makes a text field or a dropdown take only a date or a time, and you write no script. The page shows
the date in the field's pattern, and the field's value stays [as the user typed it](forms-and-signatures.md#fill-in-dates).

> Important: In the PDF, a format is two scripts. With [PDF JavaScript](plugins.md#enable-pdf-javascript) on, a
> text field with a `format` can't be filled in with this version: `setValue` throws `operation-failed`.
> Leave JavaScript off for a form with such fields. The viewer then checks the dates itself.

<!-- sample: BuildForms.kt#date-field -->
```kotlin
return viewer.form(document).create(
    FormCreateFieldInput(
        family = FormFieldFamily.TEXT,
        name = "start_date",
        page = page,
        bounds = Rect(x = 72.0, y = 340.0, width = 120.0, height = 24.0),
        format = FormFieldFormatDate("dd/mm/yyyy"),
        placeholder = "dd/mm/yyyy",
    ),
)
```

| Letters | Meaning |
| --- | --- |
| `d`, `dd` | Day |
| `m`, `mm`, `mmm`, `mmmm` | Month: `3`, `03`, `Mar`, `March` |
| `yy`, `yyyy` | Year |
| `H`, `HH` / `h`, `hh` | Hour, 24-hour / 12-hour |
| `MM`, `ss` | Minutes, seconds |
| `tt` | `am` or `pm` |

Lowercase `m` is the month and uppercase `M` the minutes. A date pattern uses each of day, month and
year at most once, separated by spaces, `/`, `-`, `.` or `,`, and can end in a time.
`FormFieldFormatTime` takes a time and nothing else. A pattern is at most 64 characters, and one that
breaks a rule throws `invalid-input`. Month names are always English.

A field formatted by a script the viewer doesn't recognize as a date or time reads as
`FormFieldFormatOther`. You can't write that one.

### Scripts and calculations

A field's `actions` hold JavaScript for `keystroke`, `format`, `validate` and `calculate`. Writing
one needs `doc.forms.script`, which `canWriteScripts()` checks. This makes a field the sum of two
others.

<!-- sample: BuildForms.kt#calculate -->
```kotlin
val form = viewer.form(document)
if (!form.canWriteScripts()) return
val script = """AFSimple_Calculate("SUM", ["price", "shipping"]);"""
val action = JSONObject().put("type", "javascript").put("script", script)
val patch = JSONObject().put("readOnly", true).put("actions", JSONObject().put("calculate", action))
form.update(total, patch.toString())
// A field with a calculate script joins the order; this one runs after the fields it reads.
form.reorderCalculations(listOf(total), FormCalculationPositionEnd)
```

Fields calculate in the order of `form.snapshot()?.calculationOrder`. Put a field that reads another
calculated field after it, or it uses the old result. Scripts run only in a viewer with
[PDF JavaScript](plugins.md#enable-pdf-javascript), where a change that needs more than one script
fails in this version. That includes a form with two or more calculated fields, and any text field with
a date or time format or a `keystroke` script.

A total can belong to another group than the fields it's worked out from, or to none. When a signer changes
one of their own fields, the script's result is written along with it, even if they may not fill in the total.
The total has to be in the calculation order for that. Setting it by itself still throws `permission-denied`.

A signature can lock the total, and then a change that would write a new result throws `permission-denied` too.
When the signature names no lock, the first one locks a filled-in total that's for anyone, and a total in a group
is locked when that group's signer signs. An unassigned total, the default, is locked only by `finish` on a
signature field in no group: see [Which fields finish locks](signing-flow.md#which-fields-finish-locks). If several
people's fields feed the total, put it in the group of the one who signs last. It stays open until then, and their
signature locks it.

### Build a settings panel

`form.fieldSettings(ref)` lists the settings a field of its kind has, each with a label, the control
that suits it and its limits. Your panel then doesn't need a list per kind.

<!-- sample: BuildForms.kt#settings-panel -->
```kotlin
val form = viewer.form(document)
val panel = form.fieldSettings(field) ?: return
val values = JSONObject(panel.valuesJson)
for (property in panel.properties) {
    val editor = when (property.control) {
        FormSettingControl.FLAG -> "switch"
        FormSettingControl.NUMBER -> "number, at least ${property.min}"
        FormSettingControl.CHOICE -> "menu of ${property.options}"
        else -> property.control.name.lowercase()
    }
    println("${property.label}: ${values.opt(property.key)} ($editor)")
}
// A control writes back under the property's key.
form.update(field, JSONObject().put("required", true).toString())
```

`options`, `maxLength`, `datePatterns` and `timePatterns` on a property say what its control offers.
When both `assignment` and `groupId` are listed, show only `assignment`: it covers the group too.

## Style a widget

A box on a page is a widget, and `form.widgets(ref)` lists a field's. `updateWidget` takes JSON,
because its look has no typed members.

<!-- sample: BuildForms.kt#widget-look -->
```kotlin
val form = viewer.form(document)
form.updateWidget(widget, """{"rect":{"x":72,"y":120,"width":200,"height":24}}""")
form.updateWidget(widget, """{"color":"#2563eb","strokeWidth":1,"interiorColor":null,"fontSize":11,"textAlign":"right"}""")
// A quarter turn clockwise.
form.updateWidget(widget, """{"rotation":90}""")
```

| Key | Value |
| --- | --- |
| `rect` | The box the widget stands in, in page space |
| `rotation` | `0`, `90`, `180` or `270`, clockwise |
| `color`, `interiorColor` | Border and background: `#rrggbb`, or `null` for none |
| `strokeWidth` | Border width in points |
| `borderStyle` | `solid`, `dashed`, `beveled`, `inset` or `underline` |
| `dashArray` | Dash and gap lengths in points for a dashed border, such as `[4, 2]` |
| `fontColor`, `fontFamily`, `fontSize` | The text |
| `textAlign` | `left`, `center` or `right` |
| `checkStyle` | `check`, `cross`, `star`, `circle`, `square` or `diamond`, for checkboxes and radio buttons |
| `caption`, `layout` | A push button's text, and where its picture goes |

Any other angle is refused. `rotation` by itself turns the whole box about its middle, so a wide field becomes a
tall one. To turn only what's inside and leave the box where it is, send `box` along: the box before its turn,
with the same middle and the sides swapped. For a field at 100, 100 that is 120 wide and 24 high, that's
`{"rotation":90,"box":{"x":148,"y":52,"width":24,"height":120}}`. The tools place a field upright on a page that's shown turned. If you
mean to turn the pages for good, do it before you place fields.

To place fields along the page before its rotation instead, change the tool after each open, with the annotation plugin
in the viewer: `viewer.annotations(document).tools.register("""{"id": "form-text", "upright": false}""")`. For a [tool of your
own](#make-a-tool-of-your-own), list it in `toolsJson` first and then register its `id` the same way. `upright` in `toolsJson` does nothing.

To change which box is on top, stay in design mode and call
`viewer.annotations(document).reorder(refs, position)` with the widgets' refs, one page at a time.
`FormCapability` has no call for it.

### Widget actions

`actions` in the same JSON says what a widget does on an event: `activate`, `mouseDown`, `mouseUp`,
`cursorEnter`, `cursorExit`, `focus`, `blur`, `pageOpen`, `pageClose`, `pageVisible` or
`pageInvisible`. `null` removes one. They run only with the [actions plugin](#buttons-and-image-fields).

| `type` | Members |
| --- | --- |
| `goto` | `destination`: `{"kind":"fit","page":…}` or `{"kind":"xyz","page":…,"x":…,"y":…,"zoom":…}` |
| `named` | `name`, such as `NextPage` |
| `reset-form` | `fields` (`null` for all) and `exclude` |
| `hide` | `targets`: `[{"kind":"name","name":"…"}]`, and `hide` |
| `uri` | `uri` |
| `submit-form` | `url`, `fields` and the format flags |
| `javascript` | `script` |

An action can have `next`, a list of actions that run after it. The last three types need
`doc.forms.script`.

## Copy, repeat and remove fields

`duplicate` makes new fields with new names, `email_2` for `email`. The `values` option copies what's
filled in too, except signatures.

<!-- sample: BuildForms.kt#duplicate -->
```kotlin
val copy = viewer.form(document).duplicate(listOf(field), FormDuplicateOptions(offset = Point(x = 0.0, y = 32.0)))
return copy.fields.single()
```

`duplicateWidgets` copies boxes: a radio button becomes one more button of its group, and any other
box becomes a new field. Boxes of one field that you copy together become one new field.

`repeat` puts a field at the same place on more pages. Initials are the usual case.

<!-- sample: BuildForms.kt#initials -->
```kotlin
val form = viewer.form(document)
val initials = form.create(
    FormCreateFieldInput(
        family = FormFieldFamily.PUSHBUTTON,
        name = "initials",
        page = page,
        bounds = Rect(x = 500.0, y = 740.0, width = 72.0, height = 36.0),
        purpose = "initials",
        takesImage = true,
        layout = FormWidgetLayout.IMAGE,
    ),
)
val repeated = form.repeat(initials.fieldRef, FormRepeatOptions(FormRepeatPagesAll))
println("${repeated.fields.size} more pages ask for initials")
```

An image field repeats as a separate field per page, so each page gets its own initials. A field
that holds a value repeats as more boxes of the same field, so filling in one fills in all. Set
`repeatAs` to choose yourself. As boxes, pages that already show the field are skipped. As separate
fields, only the page you repeat from is, so a second call adds a second set. A signature field can't
repeat. `canRepeat(ref)` tells you beforehand.

| Call | What goes |
| --- | --- |
| `delete(ref)` | The field and all its boxes |
| `deleteWidget(widget)` | One box, from the page and from its field |
| `removeWidget(widget, ref)` | One box leaves its field but stays on the page, in no field |

In a PDF from another app, a field and its only box can be one object. Both widget calls then throw
`invalid-input`: use `delete(ref)`.

## Copy a design to another document

`export` writes fields as JSON text: their settings, boxes, values, button pictures, scripts and
calculation order. A field with `noExport` goes without its value or picture, and a signature field
without its signature. `import` creates them in another document.

<!-- sample: BuildForms.kt#copy-design -->
```kotlin
// JSON text: keep it in a file or a database, or import it right away.
val bundle = viewer.form(template).export()
val result = viewer.form(target).import(bundle, """{"pages":"by-position","attribution":"stamp"}""")
println("${result.fields.size} fields copied")
// Each entry has the `reason` it was left out.
println("left out: ${result.droppedJson}")
```

| Option | Values |
| --- | --- |
| `pages` | `"same"` (default) matches the document's own page refs, for the file the design came from. `"by-position"` matches first page to first page. A list of `{"from":…,"to":…}` page refs maps them yourself. |
| `attribution` | `"restore"` (default) keeps who created each field and needs `doc.forms.import`. `"stamp"` records the current user, and needs the [right to give fields](#undo-events-and-permissions) to the groups they're in, or to anyone. Without it the import throws `permission-denied`. |
| `values` | `false` leaves the fields empty |

Every page the fields use must map to a page, or the import throws before it changes anything. These
parts are left out instead, and listed in `droppedJson` with a `reason`:

| Reason | What was left out |
| --- | --- |
| `name-conflict` | A field whose name the document already has |
| `script-not-allowed` | A script, link or submit action, without `doc.forms.script` |
| `unsupported-action` | An action the viewer can't write |
| `unsupported-kind` | A field of an unknown kind |
| `no-field` | A box that belongs to no field |

Exporting needs `doc.forms.read` and `doc.download`. A bundle can be 50 MB, with at most 10,000 fields
and boxes together and 2,000 pages. The names and colors of groups aren't in it, so call `setGroups`
again. You can keep a bundle and import it after an update of the package. Whatever an older one doesn't have gets a default:
no purpose or placeholder, for instance. Nothing promises that a later release reads today's bundles, so keep the PDF as
well. The bundle's `version` is 1, and any other throws
`invalid-input`. So does a member of your own on the bundle or on an entry of its `fields` or `widgets`, beside the entry's `data`, so store your notes beside the text. The Kotlin API can't fill in a form from a bundle:
[export the values](forms-and-signatures.md#store-values-and-fill-them-in-later) for that. It doesn't
read or write FDF and XFDF.

## Repair a form

Some files list their fields wrongly, so other apps don't see them. Those fields have `recovered` set.
`repair` puts them back in the document's form.

<!-- sample: BuildForms.kt#repair -->
```kotlin
val report = JSONObject(viewer.form(document).repair(bakeAppearances = true))
println("${report.getInt("fieldsLinked")} fields and ${report.getInt("widgetsLinked")} widgets linked")
println("${report.getInt("fieldsUnrepairable")} fields can't be repaired")
```

`bakeAppearances` also draws each box that has no appearance of its own in the file, and redraws them
all when the form's snapshot has `needsAppearances`. It leaves buttons and signature fields alone.
Running a repair again changes nothing in the form. You can't undo a repair, or any change made before
it, so repair before the user starts editing.

## Undo, events and permissions

Each call is one undo step, an import or a repeat over many pages included. `observeEvents()` reports
`FormEventFieldCreated`, `FormEventFieldUpdated` and `FormEventFieldDeleted` for your own changes and for
undo. Four changes have no form event: undoing a delete or redoing a create, `updateWidget`,
`reorderCalculations`, and changing which box is on top. Moving, resizing, turning or restyling a box by
touch or through the annotation selection counts as `updateWidget`. For the first, collect `HistoryEventUndone` from the history plugin, which covers redo too. `FormEventDesignGroupChanged` and `FormEventGroupsChanged` tell a signer
picker to update.

| To | You need | Check |
| --- | --- | --- |
| Create, change or remove fields | `doc.forms.modify` | `canDesign()` |
| Move, turn or restyle a box, or set its caption or actions | `doc.annotate.modify` too | None: `canDesign()` doesn't check it, and a drag without it does nothing |
| Write scripts, links and submit actions | `doc.forms.script` too | `canWriteScripts()` |
| Give a field to a group other than the user's own | `fields:set-group` for that group too | `canAssign(assignment)`, `canSetGroup(id)` |
| Give a field to anyone | `fields:set-group:all` too | `canAssign(FormFieldAssignmentAnyone)` |
| Import and keep who created the fields | `doc.forms.import` too | `canRestoreAttribution()` |
