# Building forms

Create form fields from code or let people draw them. For an interactive designer, start at
<doc:BuildingForms#Let-people-place-fields>. To change an existing field, go to
<doc:BuildingForms#Change-a-field>. For repeated fields, see <doc:CopyingFields>.

Enable the form plugin with `interaction()` and `form(FormConfig())`. Add `annotation()` for
design mode, where you select and edit boxes. You can place fields without it. The package
describes each field's settings. You build the panels. For filling in a form,
see <doc:FormsAndSignatures>.

## Create fields from code

``FormCapability/create(_:)`` makes a field with one box. Bounds are in page points from the page's
top left corner. Creating the first field also creates the form.

The text, dropdown, radio, date and picture examples share this viewer, document, form, page
and `ExampleError`. Supply the PDF bytes as `data` and the picture's image data as `logo`.

@Snippet(path: "EmbedPDF/Snippets/BuildingForms/CreateFields", slice: "text")

`FormCreateFieldInput` takes the name, the place, options, an export value, a purpose, a format, a
placeholder and who fills the field in. Other settings go in a `FormFieldPatch` afterwards, which
is a second step to undo, or in the JSON form of `create` below. A new field displays, fills in
and exports like one you opened.

Use a free name. `billing.name` and `billing.email` share the parent `billing`. Creation and form
import make missing parents. A parent isn't a field in `fields()`, but its name is taken. You can't
add `billing` beside `billing.name` or add `billing.name` if `billing` is already a field.
A name conflict throws ``PDFError/Code/invalidInput``. A missing page throws
``PDFError/Code/notFound``. Neither creates a field.

A pending edit can appear before the engine accepts it. Await each call and check its result.
For each field you place, check the page and box as in the first example. Later examples
show only the checks specific to that step.

A repeat and its undo appear only when the engine answers. If you cancel after a write starts,
check the form again before retrying. Cancellation can end the wait while the write continues.

| Family | Its own settings |
|---|---|
| `.text` | `maxLength`, `defaultValue`, `format`; JSON only: `multiline`, `password`, `comb` |
| `.checkbox` | `exportValue`, "Yes" unless you say. For a choice between answers use `.radio` |
| `.radio` | An `exportValue` for each button; JSON only: `noToggleToOff`, `radiosInUnison` |
| `.combobox` | `options`, `defaultValue` (an option's value), `format`; JSON only: `edit`, which lets people type a text that isn't an option |
| `.listbox` | `options`; JSON only: `multiSelect`, and `defaultValue` as an array of option values, more than one only with `multiSelect` |
| `.pushbutton` | `takesImage`, `layout`; the caption is in the box's JSON |
| `.signature` | None. It can't be for `.anyone`. Until signing, only its border and background print |

These settings apply to every family, including signatures. On a new field, `readOnly`,
`required` and `noExport` default to `false`.

| Setting | What it's for |
|---|---|
| `alternateName` | The name people see and VoiceOver reads |
| `mappingName` | A second name, for other apps that export the form's data |
| `readOnly` | Stops manual input. Your code still needs permission to fill the field |
| `required` | Marks a value as required for submission. ``FormCapability/validate()`` lists empty required fields you may fill or sign. Signing dates don't count |
| `noExport` | A submission and a bundle leave the value out |
| `groupId` or `assignment` | Who fills it in. Without either it's `.unassigned` |
| `purpose`, `placeholder` | See "Purpose and placeholder" below |

`defaultValue` is what a reset puts back.

A dropdown shows a label and stores a value. Use the stored value for the default.
The sample checks that a reset will select Germany.

@Snippet(path: "EmbedPDF/Snippets/BuildingForms/CreateFields", slice: "dropdown")

A radio group is one field with a box per answer. ``FormCapability/addWidget(to:_:)`` adds the next
button, and picks `Choice3` and so on for one without an export value. "Off" is taken: it means no
button is chosen.

@Snippet(path: "EmbedPDF/Snippets/BuildingForms/CreateFields", slice: "radio")

A text field, a dropdown or a checkbox takes more boxes the same way, on any page, and they all show the
same value. A checkbox's new box gets the first one's export value unless you give it one, so the two are
checked together. One whose export value is already the checked one starts checked.

In a radio group with `radiosInUnison`, a new button starts selected if its export value matches
the current choice. If the checkbox or radio case of `detail` has `hasValuesList` set, the new
export value joins the PDF's list (`/Opt`).

Omit the page to use the last box's page. Omit the bounds to continue the row or column on the
chosen page. The new box takes the last box's size there and repeats the step between the last
two. With only one, the next goes below it with half a box's height between them. At the edge,
a new row or column starts if there's room. With no box there, supply bounds or you'll get
``PDFError/Code/invalidInput``. Colors and font come from the field's last box on any page.

### Put a picture on a button

An image field is a push button that takes a picture, for a logo, a photo or initials:

@Snippet(path: "EmbedPDF/Snippets/BuildingForms/CreateFields", slice: "image")

Choose `.image` for the picture alone or `.caption` for the caption alone. The default is
`.caption`, even for an image field. To show both, put the caption below, above, to the right,
to the left or over the picture with `.captionBelow`, `.captionAbove`, `.captionRight`,
`.captionLeft` or `.captionOver`. Each box centers the whole picture inside its border,
preserving its proportions. The boxes share one drawing in the PDF. A box added later uses it too.
With `.caption`, the PDF keeps the picture but doesn't show it.

Use `setFieldImage(_:image:)` for an image field with undo. To put a picture on any push button,
even one that prints or submits, use `setButtonImage(_:image:)`. Both need permission to fill the
field. Neither changes the layout or press action. Passing `nil` removes the picture and leaves
an image field ready for another one.

> Important: `setButtonImage(_:image:)` bypasses undo. Check `result.field.detail` for
> `.pushbutton(hasImage: true, takesImage: false)` on an ordinary button with a picture.
> An image field has `takesImage: true`. The result contains the updated `field` and the
> redrawn `widgets`, without mutation metadata.

### Let people add a picture

Use `FormFieldPatch(takesImage: true)` on a push button and choose a layout that shows the picture.
The patch keeps any existing picture. It needs `doc.forms.modify` alone. Changing an existing
box's layout also needs permission to update that box.

In `FormCreateFieldInput` and `FormWidgetPlacement`, use `exportValue` for a checkbox
or radio button and `layout` for a push button. Change an existing box's layout with
``FormCapability/updateWidget(_:_:)``.

In `FormCreateFieldInput` and `FormFieldPatch`, use `options` for a dropdown or list,
`format` for text or a dropdown, and `takesImage` for a push button. A setting the family
can't take throws ``PDFError/Code/invalidInput``.

### Create with JSON

> Warning: Use `edit` only for a dropdown and `multiSelect` only for a list. Setting either to
> `true` on the other kind can discard all the flags together. Creation can succeed without
> `readOnly`, `required` or `noExport`. Check those members on the returned field before you
> use or share the form. A flag set to `false` clears its bit. Omit inapplicable keys.

``FormCapability/create(draftJSON:)`` takes `kind` for the family, every setting and any number
of `widgets` with their style. Check spelling and family. Creation can ignore a misplaced flag,
an unknown key or a default on a family without defaults. An update rejects a flag for the
wrong family with ``PDFError/Code/invalidInput``. When creating a button, specify either
`takesImage` or the boxes' press actions. Naming both, even `takesImage: false` and
`activate: null`, throws the same error.

In this group, clicking the selected button again keeps it selected.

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
Without `widgets` the field stands on no page until you add a box. Each entry needs a `rect`
or a `box`. With both, `box` wins. With neither, creation throws ``PDFError/Code/invalidInput``.
Either takes a clockwise `rotation`. This text runs up the page.

```json
{"kind": "text", "name": "margin",
 "widgets": [{"page": {"kind": "objectNumber", "objectNumber": 2},
              "rect": {"x": 36, "y": 72, "width": 24, "height": 120}, "rotation": 270}]}
```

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

Check ``FormCapability/canDesign()`` before offering a tool. Activate it and click to place a field
at its default size in page points, or drag to set the size. The tool clips the box to the page.
If less than one point remains in either dimension, it places nothing.

| Tool | Places | Click size |
|---|---|---|
| ``ToolID/formEdit`` | Nothing: selects, moves and resizes fields | |
| ``ToolID/formText`` | Text box | 160 × 24 |
| ``ToolID/formCheckbox`` | Checkbox | 18 × 18 |
| ``ToolID/formRadio`` | Radio button | 18 × 18 |
| ``ToolID/formCombobox`` | Dropdown | 140 × 24 |
| ``ToolID/formListbox`` | List | 140 × 72 |
| ``ToolID/formButton`` | Push button | 100 × 28 |
| ``ToolID/formSignature`` | Signature field with purpose `signature` (empty hint “Signature”) | 160 × 48 |
| ``ToolID/formImage`` | Image field | 120 × 90 |

The `form…` tools make optional fields. Their boxes print with a one-point gray border on white,
including `form-image`. Only `form-button` uses light gray. The PDF stores the border and
background. The `signer…` tools set a purpose and leave the border and background out. An empty
box prints nothing. These tools make fields required except for the signing date. You can change
those settings later.

| Tool | Places | Click size |
|---|---|---|
| ``ToolID/signerSignature`` | Signature field | 160 × 48 |
| ``ToolID/signerInitials`` | Image field for initials | 72 × 36 |
| ``ToolID/signerDateSigned`` | Read-only date, not required | 100 × 24 |
| ``ToolID/signerName``, ``ToolID/signerEmail``, ``ToolID/signerOrganization``, ``ToolID/signerOrganizationTitle`` | Text box | 160 × 24 |

The tool picks the first free name for the kind, such as `text_1`. Rename it with `update`.
With `annotation()`, the default `afterCreate` selects the new box and keeps the tool active.
Set `select` to `false` to skip selection or `tool` to `"default"` to return to
``ToolID/formEdit``. If the active tool changes before placement finishes, the follow-up can
be skipped. Check `selectedField()` before opening a panel.

### Design mode

Drive your Design switch from ``FormCapability/isDesigning()`` after each interaction
`.toolChanged`, as <doc:PanelsAndToolbars> does for other modes. Comparing tool ids misses
custom tools. ``FormCapability/layerMode()`` tells you what the form does.

| Mode | When it applies | What people can do |
|---|---|---|
| `.design` | The active tool enables `form-design`, including ``ToolID/formEdit`` and the field tools, with `annotation()` and `doc.forms.modify` | Select, move, resize and delete boxes instead of filling in |
| `.fill` | A tool enables `form-fill`, such as ``ToolID/pointer``, outside design mode | Fill in permitted fields |
| `.show` | Other tools, such as a pen or stamp | See the same tint, edge and placeholder as when filling in, without taking input |

`canDesign()` checks `doc.forms.modify` only. Without it a field tool can activate but can't
place or select a field. Without `annotation()`, you can place fields with that permission,
but `isDesigning()` stays `false` and the tool can't select the result.

Check that a drag took effect. A denied drag can leave the box where it started without an
error. After the edit settles, check `bounds` on the result of `widget(_:)`. A missing box
returns `nil`. See “Undo, events and permissions” below.

``FormCapability/selectedField()`` returns a field when all selected boxes belong to it. An empty
or mixed selection returns `nil`. ``FormCapability/selectedFields()`` lists the selected fields.

Fields and annotations share a selection. On ``AnnotationCapability``, `selection.update`
restyles boxes and `selection.duplicate(offset:)` copies selected fields and selects the copies.
Each is one undo step. Copying doesn't update the original. Calling `update(_:_:)` directly
with a box's ref throws ``PDFError/Code/invalidInput``. Use ``FormCapability/updateWidget(_:_:)``.

To select fields you create in code, apply `SelectCreatedBoxes` to the open document's view.
Show `problem` in that view. The listener stops on error. A failed selection can leave the
box in the PDF, so check before adding another.

Keep the error binding with its reader and clear it when the reader changes.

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
each one. It has them in design mode only. During a drag, `get(_:)` still reports the old
`rect`. This overlay moves when the drag ends. To follow the box during the drag, read
`widgetAnchor(_:)` and use its `bounds`.

The sample draws placed boxes in field order, without a preview under the pointer. Like the
built-in fill controls, it can show overlapping boxes in a different order from the PDF.
For overlaps, use the page order described in “The look of a box”.

@Snippet(path: "EmbedPDF/Snippets/BuildingForms/FormDesigner", slice: "paint")

### Put a designer together

Give the designer a `PDFReaderModel(features: [.all, .forms])`. Open the document once and
show this screen when the model is ready. Handle loading, passwords and errors outside it.
Keep one `DesignTools` per session and give the designer `.id(ObjectIdentifier(session.reader))`.
Two viewers can use the same document ID.

The Design switch shows the palette and selection handles or a read-only preview. In preview
you can't fill in fields, scroll or zoom. For an editable preview, keep a copy of each draft
until the form accepts it. Unloading a page or disabling a box can discard refused text.

If you used the model for filling, await `commitDrafts()` before switching modes or closing.
Check for drafts on every loaded page, errors and refusals. Keep the document open for
corrections. Block navigation, page changes and other edits during the check and tool change.
Wait for pending changes, save the PDF to keep your edits and await `model.close()` before
opening another document.

@Snippet(path: "EmbedPDF/Snippets/BuildingForms/FormDesigner", slice: "designer")

Use “Build a settings panel” below to supply the settings button. Beside the designer,
show this list in design mode. It leaves switching modes to the designer so a tap can't
bypass the draft check.

@Snippet(path: "EmbedPDF/Snippets/BuildingForms/FieldList", slice: "list")

It names fields as the form does, and a radio group once for each button.

### Say who new fields are for

The signature, signing date and initials tools all place fields with the initial assignment,
`.unassigned`. Leave it there for a signer with access to all fields. For a group, pass
`.group(groupId: "buyer")` to ``FormCapability/setDesignAssignment(_:)``. The choice applies
to subsequent placements until you change it.

With `.anyone`, disable the signature and signing-date tools. They decline the click without
an error, leaving it available to other pointer handlers. For a shared date, use a text field
with a date format. Initials still work, but the first signer's initials fill the field for
everyone. Choose a group for separate initials.

``FormCapability/setDesignGroup(_:)`` is shorthand for a group, and `nil` restores `.unassigned`.
``FormCapability/designGroup()`` returns `nil` for both `.anyone` and `.unassigned`. Read
``FormCapability/designAssignment()`` to tell them apart. Only the tools follow this choice.
It doesn't affect `create`, `duplicate` or import. Pass `groupId` or `assignment` when creating
a field in code. Choosing a group or `.anyone` without permission throws
``PDFError/Code/permissionDenied``. Leaving fields to no one, or taking one out of its group, needs no
`fields:set-group`. Neither does the user's own group, the `groupId` of their ``SyncIdentity``, or
an update that repeats the assignment a field has.

When you open a PDF without assignment metadata, its fields are `.unassigned`. Assign them
to signers after opening. In JSON, use `group`, `anyone` or `unassigned` for the assignment's
`kind`. An unknown kind throws ``PDFError/Code/invalidInput`` on creation or update.

For fields already on the page,
``FormCapability/assign(_:to:)`` takes the fields and the new assignment, as in
`try await form.assign(selected.map(\.fieldRef), to: .group(groupId: "seller"))`.
``FormCapability/canAssign(_:)`` says whether this user may. <doc:SigningFlow> builds the whole flow.

### Make a tool of your own

Keep a document open while you change `toolsJson`. Each entry with `extends` needs a new id
and a base tool that's built in or listed earlier in the same array. A forward reference,
an unknown id without `extends` or a duplicate id with `extends` can pass the settings update
but make every subsequent open fail with ``PDFError/Code/operationFailed``.

Use the still-open document to replace the list or call `resetSettings()` to reset all form
settings. With no document left open, start a new viewer. Each update replaces the whole list.
Use `"[]"` to remove your changes to the tools alone.

@Snippet(path: "EmbedPDF/Snippets/BuildingForms/AddAFieldTool", slice: "define")

@Snippet(path: "EmbedPDF/Snippets/BuildingForms/AddAFieldTool", slice: "use")

Use `field` for field settings other than the kind, name, boxes and assignment. Use `defaults`
for box styles such as `{"color": null}` to remove the border. Both inherit omitted members.
Supply the whole `clickCreate` size to replace it. An existing id without `extends` changes that
tool. Here the signing date would otherwise use `yyyy-mm-dd`.

To add a required tax ID with no border or background, include this entry in the array.
Extending `form-image` or `signer-initials` instead inherits image input.

```json
{"id": "signer-tax-id", "extends": "signer-name",
 "field": {"purpose": "tax-id", "placeholder": "Tax ID"}}
```

Documents read the list when they open. An open document keeps its tools. `FormConfig` has no
tool list, so the first document uses the built-ins.

## Change a field

``FormCapability/update(_:_:)`` takes a `FormFieldPatch`. A member you leave out keeps its value. To
take a setting away, name it in `clear`: `FormFieldPatch(clear: [.maxLength, .placeholder])`.
It also takes `.alternateName`, `.mappingName`, `.defaultValue`, `.purpose`, `.format` and `.groupId`.
Setting and clearing the same one throws ``PDFError/Code/invalidInput``. An update can't change the family or
the boxes: make a new field, or see "The look of a box" below.

- `name` renames the last part only: `"contact"` turns `billing.name` into `billing.contact`, and
  a dot or a sibling's name throws ``PDFError/Code/invalidInput``. A field can't move to
  another parent.
- `options` replaces the whole list. A list keeps the selected values and defaults that are
  still options. A dropdown loses a choice that's no longer available unless it allows typing.
  Before replacing the options, read `value(of:)` if you need the old selection. It returns an
  optional `FormValueInput`, the type `setValue(_:for:)` takes. Before restoring it, check
  that the field still exists and accepts those choices.
- A `maxLength` shorter than the current text throws ``PDFError/Code/invalidInput``.

The settings marked "JSON only" above go through ``FormCapability/update(_:patchJSON:)``, as
`{"multiline": true}`. There an explicit `null` is what removes a setting.

### Build a settings panel

``FormCapability/fieldSettings(_:)`` describes what a field of this family can be set to: a key, a
label, a kind of control and its limits, with the current values as JSON. Its keys are the patch's,
so a panel needs no list of families. Display `properties` in order. If the field is gone,
the call returns `nil`. Keep any edits visible so the user can copy them.

Keep one `DocumentSettings` and one `DesignTools` with each open session.
Give `DesignerDocument` that session's identity with `.id(ObjectIdentifier(session.reader))`.
The sheet shows the same edit even if the selection changes. Before closing or replacing the
document, wait for `changes.busy` to clear and await `settings.canClose()`. If it returns `false`,
reopen the edit. Cancel discards the draft but can't undo a PDF write.

@Snippet(path: "EmbedPDF/Snippets/BuildingForms/FieldSettingsPanel", slice: "owner")

Keep the sheet's visibility separate from the edit. Hide lets you leave during a write.
If the edit still needs attention, choose Resume settings.

```swift
struct DesignerDocument: View {
  let model: PDFReaderModel
  let settings: DocumentSettings
  @State private var showingSettings = false
  let changes: DesignTools

  var body: some View {
    VStack {
      if settings.edit != nil {
        Button("Resume settings") { showingSettings = true }
      }
      FormDesigner(model: model, changes: changes) { form, field in
        Button("Settings") {
          guard settings.edit == nil else { return }
          settings.edit = FieldEdit(form: form, field: field)
          showingSettings = true
        }
      }
      .disabled(settings.edit != nil)
      .allowsHitTesting(settings.edit == nil)
    }
    .interactiveDismissDisabled(settings.edit != nil || changes.busy)
    .onChange(of: settings.edit?.completed, initial: true) { _, completed in
      if completed == true && !showingSettings { settings.edit = nil }
    }
    .sheet(isPresented: $showingSettings) {
      if let edit = settings.edit {
        FieldSettingsPanel(edit: edit) {
          guard settings.edit === edit else { return }
          showingSettings = false
          settings.edit = nil
        }
        .id(edit.id)
      }
    }
  }
}
```

In `FieldEdit`, start one task at a time. Closing the sheet leaves the task running.

@Snippet(path: "EmbedPDF/Snippets/BuildingForms/FieldSettingsPanel", slice: "submission")

In `FieldSettingsPanel`, show the draft in each control as soon as the user changes it.

@Snippet(path: "EmbedPDF/Snippets/BuildingForms/FieldSettingsPanel", slice: "controls")

If the read fails after a write, choose Check again. It reads the form without resending
the patch. If a value differs, correct the draft and choose Apply.

@Snippet(path: "EmbedPDF/Snippets/BuildingForms/FieldSettingsPanel", slice: "actions")

These excerpts show the owner, the submission task, the bindings and the buttons. Use the
complete `FieldSettingsPanel.swift` sample for the definitions of `FieldEdit`, `load()`,
`makePatch()`, `apply()` and `unavailableSettings`. Together they keep missing edits visible,
validate the patch and check each submitted value against the refreshed form.

The sample edits text and switches. It leaves the other controls for you to build.
Use this table for their values and for the rules the text and switch controls follow.

| `control` | Draw | Write |
|---|---|---|
| `.text` | A text box. With `trimmed`, trim the text. `maxLength` limits a placeholder to 256 UTF-16 code units | The text, or `null` when empty. A name can't be empty |
| `.flag` | A switch | `true` or `false` |
| `.number` | A number box, from `min` up | The number, or `null` for none |
| `.choice` | A menu of `options`. With `free`, people may type another value | The chosen string, or `null` |
| `.choices` | A list of `options` where several can be chosen | An array of values |
| `.options` | An editor for a dropdown's or list's own options | An array of `{"label": "Germany", "value": "DE"}` pairs |
| `.assignment` | A menu of `assignments`, "Filled in by" | The assignment, such as `{"kind": "group", "groupId": "buyer"}` |
| `.format` | A menu of `datePatterns` and `timePatterns` | `{"kind": "date", "pattern": "yyyy-mm-dd"}`, or `null` |

Use `labelKey` to translate the English labels. For example, `form.settings.tooltip` labels
`alternateName`. A default-value menu contains stored strings such as `DE`. Match them to the
field's options to display labels such as “Germany”.

With groups, the `groupId` menu contains ids. Look up their labels in `groups()`. When you also
get `assignment`, show that control alone. Its `assignments` include the current assignment
and the alternatives you may choose. There's no menu without an alternative. Signatures and
signing dates don't offer `.anyone`. Supply your own labels for `.anyone` and `.unassigned`,
such as “Anyone” and “Nobody yet”.

Use the `purpose` control's `options` for the menu. It includes the field's own purpose,
even one your app defined. Look up known ids in ``FormCapability/purposes()``. Supply your
own label for a custom id. A field assigned to `.anyone` isn't offered `date-signed`.

When ``FormCapability/canWriteScripts()`` is `false`, hide what your app offers for
scripts, submissions and links.

## Purpose and placeholder

A `purpose` says what belongs in a field, so an app can fill it in for people (see <doc:FormData>).
``FormCapability/purposes()`` lists the known ones with labels, all about the signer: `name` (the full name),
`email`, `organization` (the company), `organization-title` (the job title), `date-signed` (the day of signing),
`signature` and `initials`. You can also use a purpose of your own.
A purpose leaves the field's family and export format alone. A text field with purpose
`signature` still takes text.

Use `date-signed` only for the signing date. When a signer finishes, the signing process
writes today's date into eligible text fields and dropdowns with that purpose, replacing an
earlier value. The signing-date tool also sets `readOnly`. Set it yourself when creating the
field in code. `validate()` leaves signing dates out.

A `placeholder` gives an example in an empty box. Without one, a known purpose supplies its
translated label. Give custom purposes a placeholder if you want a hint. Your text appears as
written. Neither hint becomes the field's value or prints.

Text fields, dropdowns, signatures and image fields have room for a hint. Omit it for checkboxes,
radio buttons, lists and ordinary buttons. While filling in, only people who can enter a value
by hand see it. In design mode your overlay can draw it for every eligible empty box, regardless
of who fills it in.

Both `purpose` and `placeholder` take 1 to 256 UTF-16 code units, with no leading or trailing
whitespace and no NUL. Invalid text throws ``PDFError/Code/invalidInput``. The PDF stores both
as custom metadata. Form copies and bundle imports keep them.

## Dates and times

Give a text field or a dropdown a format, and it refuses text that can't be read as a date in that
pattern. It's lenient: with `yyyy-mm-dd` it takes `3 March` and `2025-3-4` too, and stores them as typed.

@Snippet(path: "EmbedPDF/Snippets/BuildingForms/CreateFields", slice: "date")

See <doc:FieldFormats> for the pattern rules and the date and time menus in
``FormCapability/fieldSettings(_:)``. For a time alone, use `.time(pattern: "HH:MM")`.
In a pattern, `mm` means the month and `MM` means minutes.
There's no separate pattern check. Show ``PDFError/Code/invalidInput`` beside the control
if `create` or `update` refuses the pattern. Neither changes the form on that error.

Check the field's scripts first. Changing the format replaces both `format` and `keystroke`.
A patch naming `format` and either script in `actions` throws ``PDFError/Code/invalidInput``.
For `.other`, write the scripts themselves as in “Scripts and totals” below.

Undo restores the scripts together when it can restore them all. If a script has changed
since, or the original actions can't all be written back, undo leaves them alone.

A format needs no script permission. <doc:FormsAndSignatures> shows how to turn a `Date` into a
field's text.

## The look of a box

Use ``FormCapability/updateWidget(_:_:)`` with the box's annotation ref and a JSON patch.
Check the returned `FormWidgetRecord` for the new `bounds`, and `fieldsJson` for the full style.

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
A box's `fieldsJson` can report an embedded `fontFamily` such as `Roboto-Bold`. To change
the face, use one of the 14 names in <doc:FreeText>. Other replacement names throw. To keep an embedded font,
omit `fontFamily` when changing `fontSize` or `fontColor`. Without a `checkStyle` a checkbox
draws a check and a radio button a circle, and `null` goes back to that.

A `readOnly` here is the box's own flag and stops nobody from filling in. Set the field's `readOnly` instead.

The PDF stores a widget's turn in quarter turns. Placement and updates take 0, 90, 180 or 270
degrees clockwise. Other angles throw ``PDFError/Code/invalidInput``. Changing both `rect` and
`rotation` in one update throws the same error. Send `box` with `rotation` or use two updates.

On its own, `rotation` turns the box about its middle. `rect` alone moves or resizes a turned box and
keeps the turn. Read `rotation`, `rect` (where it stands) and `box` (the frame before the turn).

In design mode, `selection.rotate(by: 90)` on the document's ``AnnotationCapability`` turns
the selected fields about their common center. A box near the edge moves to stay on its page.
Fields have no rotation handle, so offer a button. A 45-degree selection rotation leaves
fields alone without throwing.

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

In the PDF, boxes draw above ordinary annotations. Later boxes on the page draw over earlier
ones. In design mode, pass the refs of boxes on one page to ``AnnotationCapability/reorder(_:to:)``.
Use `.start` for the back or `.end` for the front. For `.before` or `.after`, name another box
on that page. A regular annotation can't be a neighbor.

The call returns no order. Read the page's rows in `snapshot()?.widgetsJson` in array order.
`widgets(of:)` gives one field's boxes in field order. Restacking the PDF doesn't reorder
SwiftUI controls. If your overlay draws overlapping boxes, use the page order too.

Outside design mode, the annotation plugin can't find the boxes and throws
``PDFError/Code/notFound``. On a page without its own tab order, restacking also changes the
order for Tab and `focusNext(_:)`.

### How the form recognizes an image field

The PDF records image input as a single script, `event.target.buttonImportIcon()`. Every box must
run that call alone on either `activate` or `mouseUp`, leaving the other empty. Actions on both,
extra statements or a following action make the field an ordinary button. Other events such as
`focus` don't affect this test. An ordinary button gets no tint or placeholder and `validate()`
never asks for it.

Setting `takesImage` to `true` keeps existing image actions and adds the script to boxes
without a press action. Another press action, an unreachable box or no boxes at all cause
``PDFError/Code/invalidInput``. Setting it to `false` removes only those image actions. With
mixed actions this can remove a script even when the field already reads `false`.

A box added to an image field inherits its picture, layout and image input by default. If you
supply `activate` or `mouseUp`, even as `null`, the new box keeps your choice instead. Check
`takesImage` again after adding or deleting a box. Deleting the only box with a different press
can turn an ordinary button into an image field.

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

The page's `objectNumber` is the `pageObjectNumber` of its ``PageRef``. Use
`NextPage`, `PrevPage`, `FirstPage` or `LastPage` for navigation and `Print` for printing.
The PDF can store an unknown name without error, but the built-in handler does nothing with it.
Writing a script, submission or address requires `doc.forms.script`.

> Important: `next` doesn't run in the order you write it. Scripts, hiding and resetting go first, and submitting,
> addresses, printing and moving to a page wait for the end. So a submission with a reset in its `next` sends
> the form after the reset, not the answers. Reset from your ``ActionSubmitHandler`` instead, once the answers have arrived.

If a script, hide or reset fails, later document actions and the waiting actions are skipped.
Check each node's `status` in the dispatch result for `.skipped`. When `activate` is
present, the actions plugin suppresses `mouseUp` for that click.

Omit `actions` to keep the box's actions. If the entire `actions` object still matches the
current read, the engine ignores that part of the patch. A stale read may no longer match.
Send only the events you want to change, using the write forms above. Omit an event to keep it.
Use `null` to remove one or `{"actions": null}` to remove all. Even on a shared PDF object,
box events and field scripts have separate keys. Updating one preserves the other.

Writing an action stores it. For dispatch, enable the actions plugin (see <doc:LinksAndActions>).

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

Calculations run in the form's order. Adding a `calculate` script puts the field at the end
if it isn't already in the order. A total made before the tax it adds can come out one step
behind. Move the tax with ``FormCapability/reorderCalculations(_:to:)``, passing
`[tax.fieldRef]` and `.before(field: total.fieldRef)`.

Every field you name must already be in the order. A missing field or one outside the order
throws ``PDFError/Code/notFound``. Removing a `calculate` script or deleting its field takes
the field out of the order.

`reorderCalculations(_:to:)` returns the new order. After adding or removing a calculation,
check that `status()` is `.ready` and read `calculationOrder` from `snapshot()`. A missing
snapshot or a `nil` entry leaves you without a complete order. In an existing PDF, check
the fields' scripts too. An entry in the order alone doesn't establish that a script exists.

A calculated value proves nothing to a server. Another app can skip the script and save any total, so work it
out again from the fields it adds up.

## Copy fields

Check `droppedJson` before treating a copy or repeat as complete. It lists omissions and the
reasons in <doc:FormData>. Keep the `fields` and `widgets` the call made. Repeating the whole
request can create another set of copies. For help choosing what to copy, see <doc:CopyingFields>.

Here `field` is the one-box text field from the restyling example. The copy starts empty.

@Snippet(path: "EmbedPDF/Snippets/BuildingForms/CopyAndRestyleFields", slice: "duplicate")

``FormCapability/duplicate(_:options:)`` copies whole fields. Each copy is a new field under the next
free name, with the settings, scripts and look of its original and no value, unless you pass
`values: true`, which brings a button's picture too. A signature is never copied: the copy is an empty field.
`page` puts the copies on another page.

``FormCapability/duplicateWidgets(_:options:)`` copies boxes, as Duplicate does in a designer. A
radio button's copy is one more button in its group. Any other box becomes a new field, and boxes of one
field copied together become one new field with all of them.

A date or time format comes along even without `doc.forms.script`. A ref the form doesn't
have throws ``PDFError/Code/notFound``, and then nothing is copied.

Copy in small batches. The default limit is 10,000 field refs per `duplicate`. Once planning
starts, cancellation doesn't interrupt it. Check the result before starting the next batch.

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
pages. As fields, it makes new ones each time. Signature fields can't be repeated. The default
limits per call are 2,000 pages and 10,000 fields and boxes.

## Delete fields and boxes

| Call | What goes |
|---|---|
| ``FormCapability/delete(_:)`` | The field and all its boxes |
| ``FormCapability/deleteWidget(_:)`` | One box. The field stays, even with none left, and is returned as it is now |
| ``FormCapability/removeWidget(_:from:)`` | Only the link: the box stays on the page, in no field |

`create` gives the field and its boxes separate PDF objects. Some PDFs store a field
and its only box as one object. Deleting or detaching that box alone throws
``PDFError/Code/invalidInput``. Delete the field instead.

In design mode, ``AnnotationSelectionCapability/delete()`` deletes the selected boxes, as a Delete key would. Unlike
`deleteWidget(_:)`, it takes the whole field along with its last box. ``AnnotationCapability`` knows the boxes in
that mode only, so from code use the calls above.

## Repair a form

> Warning: A repair can't be undone and clears undo history. Run it right after opening,
> before anyone edits the document.

Some PDFs show fields their form doesn't list, so apps disagree about what's in it. Those fields
have `recovered` set, and you can use them as they are. ``FormCapability/repair(bakeAppearances:)``
links recoverable fields and boxes into the form. By default `bakeAppearances` is `false` and
repair draws nothing. With `true`, repair draws boxes that lack an appearance. If
`needsAppearances` is set, it redraws even those with an appearance. It skips push buttons and
signature fields. It answers what it did as JSON:

```json
{"acroformCreated": false, "fieldsLinked": 1, "widgetsLinked": 0, "fieldsUnrepairable": 0,
 "appearancesBaked": 9, "needsAppearancesCleared": true}
```

Check `acroformCreated` to see whether repair added a form. The counts tell you how many fields
and boxes it linked, how many fields it couldn't repair and how many boxes it drew.
`needsAppearancesCleared` means the PDF no longer asks readers to generate appearances.
The result also includes `meta`. Check `status()` before using the refreshed fields. If the read
failed, retry it with `refresh()`. You can repeat repair to check for remaining work.

## Undo, events and permissions

With `history()` on, each design change is one step to undo, however many fields it touches.
Repair clears history. For pictures, only `setFieldImage` adds an undo step.
`FormEvent` reports `.fieldCreated`, `.fieldUpdated` and `.fieldDeleted`, but nothing for a box that's moved, restyled or
restacked, or for the calculation order: see <doc:FormsAndSignatures>. A `duplicate` sends one `.fieldCreated` for each copy.

Start with `doc.forms.modify` for design. Handle ``PDFError/Code/permissionDenied`` even after a
successful permission check. Moving, resizing, turning or restyling an existing box also
requires annotation update rights. Applicable annotation update rules replace
the default from `doc.annotate.modify`. For example, `annotations:update:all` covers every box.
An `annotations:update:self` rule alone doesn't cover an ownerless box.

| Permission | What it allows |
|---|---|
| `doc.forms.modify` | Create, edit and delete fields. Add, remove or restack boxes. Set the initial look at placement |
| `doc.annotate.modify` | Update existing boxes, including geometry, style, captions and actions, alongside `doc.forms.modify` |
| `doc.forms.script` | Writing scripts, submit actions and links, beside `doc.forms.modify` |
| `fields:set-group:group=buyer` | Putting new, copied and existing fields in the group `buyer`, beside `doc.forms.modify`, unless it's your own group |
| `fields:set-group:all` | The same for every group, and for `.anyone` |

A certified document can refuse design changes: ``FormCapability/canDesign()`` is `false` and `create`
throws ``PDFError/Code/permissionDenied``.
