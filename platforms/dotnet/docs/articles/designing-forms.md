# Designing forms

The `Form` plugin also makes forms: it adds fields to a page, changes and copies them, says who
fills each one in, and moves whole designs between documents. The packages ship no form builder
UI, so the panels and pickers are yours to draw. For filling in a form, see
[Forms and signatures](forms-and-signatures.md).

The examples take `form`, a <xref:EmbedPDF.FormCapability> whose fields have loaded, and `page`, a
<xref:EmbedPDF.PageRef>. Positions are in page points from the top left, as in
[Coordinates](concepts.md#coordinates). Every change here is one undo step unless its section says
otherwise.

## Add a field

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DesigningForms.cs#create)]

A name is a dotted path, unique in the document. `CreateAsync` returns the new field with its
<xref:EmbedPDF.FormFieldRef>. The first one also makes the form, so a PDF without a form needs no
preparation. A name the form already has throws `invalid-input`, and a create that throws has made nothing. Like
every design call, it shows its change at once and returns when it's written; when the write fails, the change is
taken back.

| `FormFieldFamily` | What it is | Settings of its own |
|---|---|---|
| `Text` | A text box | `MaxLength`, `Placeholder`, `Format`; `multiline`, `password`, `comb` in JSON |
| `Checkbox` | A check box | `ExportValue`, `Yes` when you leave it out |
| `Radio` | One choice of several, a widget each | `ExportValue` per widget; `noToggleToOff`, `radiosInUnison` in JSON |
| `Combobox` | A drop-down | `Options`, `Placeholder`, `Format`; `edit` in JSON |
| `Listbox` | A list | `Options`; `multiSelect` in JSON |
| `Pushbutton` | A button, or an image field | `TakesImage`, `Layout`, and `Placeholder` for an image field |
| `Signature` | A place to sign. The page shows only its border and background until it's signed or marked | `Placeholder` |

Every kind also takes these. `FormCreateFieldInput` has `Purpose`, `Placeholder`, `GroupId` and `Assignment`;
set the others with a patch, as above, or in the JSON:

| Setting | What it does |
|---|---|
| `Name` | The dotted name your code and the exported values use |
| `ReadOnly` | Stops the person, not your code |
| `Required` | The field is in `Missing` until it's filled in |
| `NoExport` | Keeps the field out of the PDF's own submit actions |
| `AlternateName` | The tooltip, and what a screen reader says |
| `MappingName` | A second name that other apps use when they export the form's data |
| `Purpose`, `Placeholder` | [What the field is for](#what-a-field-is-for), and what an empty one shows, on the kinds that have room for it |
| `GroupId` or `Assignment` | [Who fills it in](#say-who-fills-in-what). Without either it's `Unassigned` |

Text boxes and drop-downs take a `DefaultValue` too, which a reset puts back. `FormCreateFieldInput`
has no member for it, but the JSON takes `defaultValue`. On a drop-down it's the value of an option.
On a list, which takes it in JSON only, it's a list of option values, more than one only with
`multiSelect`.

The typed input covers the common settings. For the rest, pass the engine's draft as JSON:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DesigningForms.cs#create-json)]

The JSON also makes several widgets at once, as one undo step, and gives each its look. An entry of
`widgets` takes the [look keys](#style-move-and-turn-a-widget), `rotation` next to `rect` or `box`, and
[`actions`](#widget-actions), so a new field needs no second call:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DesigningForms.cs#json-fields)]

Without `widgets`, the field is made but shows on no page. Place it later with `AddWidgetAsync`, with a `Page` and
`Bounds`.

`comb` puts one character in each of `maxLength` cells, so set both. A push button draws its `caption` in the
middle, over its background and border. In a radio group, `radiosInUnison` turns buttons with the same export
value on and off together, on every page.

### Drop-downs and radio groups

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DesigningForms.cs#choices)]

An option has a label people see and a value the field holds. Each radio button's `ExportValue` is
the value the group takes when that button is chosen. It can't be `Off`, which means no choice.
`AddWidgetAsync` on any other field adds a second place that shows the same value, except a box with
an `ExportValue` of its own on a check box: ticking it unticks the others.

Leave out `Page` and `Bounds` and the new widget goes next in line after the last one, with the same step,
size and look, which is all an "Add option" button needs. Where the page ends, it starts a new column or row
beside the group. A radio button added without an `ExportValue` gets the next free `Choice1`, `Choice2` and so
on. A box added to a check box without one takes the first box's, so both tick together, and it starts ticked
when the field already has that value. The JSON overload of `AddWidgetAsync` takes what an entry of `widgets`
takes, so also colors, fonts and actions.

### Buttons and image fields

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DesigningForms.cs#image)]

`SetButtonImageAsync` puts a picture on any push button, and undo doesn't cover it. The right to
fill in the form is enough to call it. `SetFieldImageAsync` fills in an image field, is one undo
step, and refuses other fields. Pass `null` to either to take the picture out. Both take the bytes of a PNG, a
JPEG or a one-page PDF. The picture is fitted whole and centered inside the border, and other PDF apps show it
too.

<xref:EmbedPDF.FormWidgetLayout> places the picture and the caption: only one of them, or the
caption above, below, left, right or over. It applies to push buttons only. The default, `Caption`,
keeps a picture in the file but doesn't show it, so set `Image` or one of the layouts with both. For
a button you already have, send `{ "layout": "image" }` with
[`UpdateWidgetAsync`](#style-move-and-turn-a-widget). A button with an icon made in Acrobat reads
the same way, with the `Layout` of its `GetWidgetAsync` record and `HasImage`.

`TakesImage` in a <xref:EmbedPDF.FormFieldPatch> turns a button you already have into an image field, in Acrobat
too, or back into a plain button. It needs `doc.forms.modify` only, although the PDF stores it as a script. When
a click on the button already does something else, `true` throws `invalid-input`: remove that
[action](#widget-actions) first.

What makes a button an image field is that script, `event.target.buttonImportIcon()`, as the click
action of each of its widgets, and not its name, its layout or its picture. So changing the
`activate` action of one widget turns it back into a plain button. A button that only shows a
picture gets no tint and no placeholder, and is never in `Missing`.

Every widget of a button shows the same picture. One you add gets the picture, the look and the layout of the
last one, and on an image field the click as well.

`SetFieldImageAsync` and `SetButtonImageAsync` count as filling in. On a field that a signature locked, both throw
`permission-denied`.

## Style, move and turn a widget

A field's settings and its look are apart. The look belongs to a widget, one box on a page, and
`UpdateWidgetAsync` changes it with JSON. There's no typed patch:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DesigningForms.cs#look)]

| Key | Value |
|---|---|
| `color`, `interiorColor` | The border and the background, as `#rrggbb`, or `null` for none |
| `strokeWidth`, `dashArray` | The border's width and dashes |
| `borderStyle` | `solid`, `dashed`, `beveled`, `inset` or `underline` |
| `fontFamily`, `fontSize`, `fontColor` | The text. `fontFamily` is one of the [14 standard fonts](drawing-tools.md#fonts) |
| `textAlign` | `left`, `center` or `right` |
| `checkStyle` | The mark of a check box or a radio button: `check`, `cross`, `star`, `circle`, `square` or `diamond` |
| `caption` | A push button's text |
| `layout` | Where a push button's text sits: `caption`, `image`, `caption-below`, `caption-above`, `caption-right`, `caption-left` or `caption-over` |
| `rect` | Where the widget stands: `x`, `y`, `width`, `height` |
| `box` | The frame of the contents before the turn, with the same members as `rect`. For [turning a widget](#style-move-and-turn-a-widget) |
| `rotation` | A quarter turn clockwise: 0, 90, 180 or 270 |
| `hidden`, `noView`, `print` | Flags: `"hidden": true` hides the widget everywhere, `"noView": true` hides it on screen, and `"print": false` keeps it off paper. Creating a field or adding a widget ignores them without an error, so send them here |
| `actions` | What it does when it's used: see [Widget actions](#widget-actions) |

`GetWidgetAsync` reads the look a widget has now. Its `FieldsJson` also has the widget's actions, by event.

A check box starts with a check and a radio button with a circle, and `"checkStyle": null` goes back to that.
Changing the color or size of the text keeps the font it has, also one that came with the file.

A signature field with a mark drawn in it can be moved and resized, but a new look throws
`invalid-input` until `ClearFieldAsync` of the `Signature` plugin takes the mark out. No property
tells you there is one: read `hasMark` in the widget's `FieldsJson`.

A `readOnly` flag on a widget stops nobody. To stop people from changing the field, set `ReadOnly` on the field.

A field turns by quarter turns only, since that's all a PDF field can hold. If a page is stored
sideways, turn the page with the page editor before you place fields.

`{ "rotation": 90 }` turns the whole box about its middle, so a wide box stands upright and covers
other things on the page. To turn only what's inside it, as Acrobat's Orientation does, send `rotation`
and `box` together. `box` is the frame the contents are laid out in before the turn. For 90 and 270 it
has the widget's own sides swapped, and for 180 and 0 it's the widget's `Bounds` as they are. A new
`rect` can't come with a new `rotation`: that throws `invalid-input`.

A `rect` on its own moves and resizes a turned widget and keeps its turn. Acrobat counts its Orientation the other
way round, so its 90 is `rotation` 270 here.

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DesigningForms.cs#turn)]

To restack a widget, use `ReorderAsync` on the document's <xref:EmbedPDF.AnnotationCapability> with
the widget's ref. It works only while the `form-edit` tool is active and throws `not-found`
otherwise. On a page without a `/Tabs` entry it changes [the Tab
order](forms-and-signatures.md#move-between-fields) as well. Widgets always stand above annotations.

## Change a field

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DesigningForms.cs#change)]

A property you leave out of a <xref:EmbedPDF.FormFieldPatch> stays as it is. To take a setting
away, name it in `Clear`. Setting and clearing the same one is refused with `invalid-input`.

- `Name` renames the last part of the dotted path; the parts before it stay. A name with a dot in it
  is refused, and so is one that a field beside it already has. A field can't move under another parent.
  `GetFieldsAsync` lists fields only: `billing` of `billing.name` isn't one.
- `Options` replaces the whole list. A chosen value that's no longer in it is lost, with no error,
  unless the field is a drop-down people can type in. Read the value first if you need it.
- `MaxLength` below the length of the text already in the field is refused.

The kind of a field can't change, so make a new field for another kind. Its widgets have calls of their own.

### What a field is for

`Purpose` says what the value means. The viewer knows seven: `name`, `email`, `organization`,
`organization-title`, `date-signed`, `signature` and `initials`: the full name, email address,
company, job title, day of signing, signature and initials. Any kind of field can have one, and it
doesn't change the kind: a text box with the purpose `signature` still takes text. An empty field
shows the purpose's label, and [`PrefillAsync`](forms-and-signatures.md#fill-in-what-you-know) can
fill some of them in. `GetPurposesAsync` lists them with labels in the viewer's language. Any other
word is kept for your app to read, by the same rules as a placeholder. It has no label, so give such
a field a `Placeholder` too.

`Placeholder` is your own text for an empty field and wins over the purpose's label. It takes 1 to
256 characters with no space at either end, and anything else is refused with `invalid-input`.
Text boxes, drop-downs, signature fields and image fields have room for one. Both are saved in the
PDF, and other PDF apps ignore them.

A placeholder isn't a value: it isn't exported, and a required field that shows one is still in
`Missing`. Your own text is the same in every language, while a purpose's label is translated. On a
fill item, `Placeholder` is `null` for a field that's filled in, read-only or somebody else's. In
design mode every empty field shows its own.

### Dates and times

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DesigningForms.cs#date)]

A text field or a drop-down takes a <xref:EmbedPDF.FormFieldFormat>. `Date` and `Time` take a
pattern of these letters:

| Letters | Part |
|---|---|
| `yyyy`, `yy` | Year |
| `mmmm`, `mmm`, `mm`, `m` | Month: full name, short name, two digits, digits |
| `dd`, `d` | Day |
| `HH`, `H`, `hh`, `h` | Hour, of 24 or of 12 |
| `MM`, `ss` | Minutes, seconds |
| `tt` | am or pm |

Lowercase `mm` is the month and uppercase `MM` the minutes. Separate the parts with a space, `/`,
`-`, `.` or `,`, and the parts of a time with `:`. A pattern has up to 64 characters and each part
once. A time is the hour, then `:MM`, then `:ss` and `tt` if you want them; `HH` alone is refused.
`Date` needs a date and may add a time; `Time` holds a time only. `Other` is what you read for a
format the viewer doesn't recognize, such as a number or a percentage, and you can't write it. For
one of those, write [a `format` script](#scripts-and-calculations). A field without a format script
has a `Format` of `null`, whatever its name or its other scripts say.

A pattern that breaks these rules throws `invalid-input` and writes nothing; two parts in digits
can't touch either, so `yyyymmdd` is refused. No call checks a pattern before you write it, so offer
a list, or show the message of the error.

The PDF stores a format as Acrobat's own two scripts, so a date field made in Acrobat reads as `Date` here.
Setting `Format` replaces the `format` and `keystroke` scripts the field had, and undo puts them back. To remove
a format, one that reads as `Other` included, name `FormFieldPatchKey.Format` in `Clear`. It needs
`doc.forms.modify` only, not `doc.forms.script`. JSON with both a `format` and one of those two scripts in its
`actions` throws `invalid-input`.

For a menu of patterns, the `format` property of [`GetFieldSettingsAsync`](#build-a-settings-panel) has
Acrobat's 14 date patterns in `DatePatterns` and its 4 time patterns in `TimePatterns`.

A date field accepts more than its exact pattern. Under `dd/mm/yyyy` it takes `5/3/26`, an English month name as in
`5 March 2026`, and a date with parts left out, which come from today. A day the month doesn't have, such as
`31/02/2026`, is `Rejected`.

The packages have no call that formats a date with a pattern, and a pattern isn't a .NET format
string: there `MM` is the month and `mm` the minutes. Passed to `DateTime.ToString` as it is,
`dd/mm/yyyy` writes the minutes where the month goes, and the field can take the wrong date without
an error. Swap the two first:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DesigningForms.cs#date-text)]

Here `picked` is what your date picker returned:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DesigningForms.cs#write-date)]

The page then shows the date in the pattern, but the value keeps the text as it was written: `3-1-26`
typed into a `dd/mm/yyyy` field is accepted and reads back as `3-1-26`. So don't expect
`DateTime.ParseExact` with the pattern to read every value a person typed. Set the value from your own
date picker when you need it exact.

### Scripts and calculations

A field's scripts are JavaScript in its `actions`: `keystroke` and `validate` check a value,
`format` changes how it shows, and `calculate` computes it from other fields. Here `subtotal` and
`total` are two fields:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DesigningForms.cs#scripts)]

These four events take `javascript` actions only; the other types belong on [a widget](#widget-actions). An
action's `next` can hold more scripts to run after it. In a patch, an event you leave out keeps its script and
`null` removes it, which doesn't need `doc.forms.script`. For a script editor, read them back from
`actions` in `FormField.FieldsJson`, by event. There each script sits in a `root` that you don't write.

Acrobat's own functions work in a script. This `price` field shows its number as an amount:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DesigningForms.cs#amount)]

The page then shows `€ 1,234.50` while the value stays `1234.5`. Without document JavaScript it shows the
number as it was typed.

A field with a new `calculate` script goes last in the calculation order, and leaves it when the
script is removed or the field is deleted. `ReorderCalculationsAsync` moves fields that have one,
and throws `not-found` for a field that doesn't. `FormSnapshot.CalculationOrder` reads the order.
Writing a script needs `doc.forms.script`. To see it run, turn on [document
JavaScript](actions.md#run-document-javascript), and read the note there first: this version can't
run two calculations in one change, or a calculation and the total's `format` script.

A calculated total proves nothing. Another app can skip the script and save any number, so a server that relies on
the total has to calculate it again.

### Widget actions

A widget can also act when it's used, which is what a button is for. Give `actions` in the
`UpdateWidgetAsync` patch, an object that maps an event to an action. Here a click resets every
field:

```json
{ "actions": { "activate": { "type": "reset-form", "fields": null, "exclude": false } } }
```

An event set to `null` loses its action, and one you leave out keeps it. `"actions": null` removes them all.

The other types look like this. `fields` takes the same list of names as `targets`, or `null` for
every field, and `next` on any action holds a list of actions to run after it:

```json
{ "type": "goto", "destination": { "kind": "fit", "page": { "kind": "objectNumber", "objectNumber": 3 } } }
{ "type": "named", "name": "NextPage" }
{ "type": "uri", "uri": "https://example.com" }
{ "type": "hide", "targets": [{ "kind": "name", "name": "details" }], "hide": true }
{ "type": "submit-form", "url": "https://example.com/forms", "fields": null }
{ "type": "javascript", "script": "app.alert('Hello')" }
```

> [!IMPORTANT]
> `next` doesn't run in the order you write it. Scripts, hiding and resetting go first, and
> submitting, web addresses, printing and moving to a page wait for the end. So a submission with a
> reset in its `next` sends an empty form. Reset from your
> [submit handler](actions.md#receive-form-submissions) instead, once the answers arrived. If a
> script, a hide or a reset fails, the actions that waited are `Skipped`.

The page's `objectNumber` is its `PageRef.PageObjectNumber`. The names that do something in a `named`
action are `NextPage`, `PrevPage`, `FirstPage`, `LastPage` and `Print`. Any other is stored without
an error, and [a click on it does nothing](actions.md#what-a-pdf-may-do-by-default).

The events are `activate`, `cursorEnter`, `cursorExit`, `mouseDown`, `mouseUp`, `focus`, `blur`,
`pageOpen`, `pageClose`, `pageVisible` and `pageInvisible`. The four page events come from the
[`Stage` plugin](actions.md#opening-and-closing-actions). On a widget with an `activate` action,
`mouseUp` never runs. The types are `javascript`, `goto`, `uri`, `named`, `hide`, `reset-form` and
`submit-form`. A script, a submission or a web address needs `doc.forms.script`. The [action
policy](actions.md#what-a-pdf-may-do-by-default) decides what runs.

## Let people place fields

With the `Annotation` plugin installed, tools place fields by tap or drag. `interaction` is the
document's <xref:EmbedPDF.InteractionCapability>:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DesigningForms.cs#design-mode)]

`form-edit` is design mode. Fields stop taking input there, and select, move, resize, turn and
delete like annotations. `GetLayerModeAsync` tells your own controls whether to fill in, step aside
for design, or only show values: `Show` means that another tool, such as a pen, is active, so let
the pointer through to the page.

Ask `IsDesigningAsync` and not for the id of the tool, because every field tool, your own included,
is design mode. Without `doc.forms.modify` it's `false` with `form-edit` active too: no field can be
selected, and the field tools place nothing. So hide them when `CanDesignAsync` is `false`.

The selection's own calls work on fields as they do on annotations, and in one undo step for both.
`UpdateAsync` changes the look, and `orientation` among its properties turns the contents only.
`DuplicateAsync` copies the fields without their values, by the rules of
[`DuplicateWidgetsAsync`](#copy-and-repeat). A field has no handle to turn it with, so give people a
button that calls `RotateByAsync(90)` or `ResetRotationAsync`. Several fields turn about their
common middle and are kept on the page, which a `rotation` sent with `UpdateWidgetAsync` doesn't do.
Turns other than quarter turns do nothing.

Deleting the selected widgets, with `DeleteAsync` on the annotation plugin's `GetSelection()`, deletes the whole
field when none of its widgets is left. [`DeleteWidgetAsync`](#delete) never does. `DeleteAsync` on
<xref:EmbedPDF.AnnotationCapability> takes a widget in design mode only, so from code use `DeleteWidgetAsync`.

There are two families of field tools. The `form-` tools make a form, with a border and a
background that every PDF app draws. The `signer-` tools prepare a document that has its own lines
and boxes: the field has no look of its own, is required, and has a purpose. Nobody can see such a field
until [your app draws it](#draw-the-fields-in-design-mode), and an empty one prints nothing. The
signer draws the signature and the initials. [`PrefillAsync`](forms-and-signatures.md#fill-in-what-you-know)
fills in the name, your app the email address, organization and job title, and `FinishAsync` writes
the date.

| Tool | Places | A tap makes, in points |
|---|---|---|
| `form-text` | A text box | 160 × 24 |
| `form-checkbox`, `form-radio` | A check box, a radio button | 18 × 18 |
| `form-combobox` | A drop-down | 140 × 24 |
| `form-listbox` | A list | 140 × 72 |
| `form-button` | A push button | 100 × 28 |
| `form-signature`, `signer-signature` | A signature field | 160 × 48 |
| `form-image` | An image field | 120 × 90 |
| `signer-initials` | An image field for initials | 72 × 36 |
| `signer-date-signed` | A read-only date, not required | 100 × 24 |
| `signer-name`, `signer-email`, `signer-organization`, `signer-organization-title` | A text box | 160 × 24 |

<xref:EmbedPDF.ToolId> has constants for the `form-` tools except `form-image`. Activate the
others by their id.

A field tool stays active, so the next tap places another field. The one just placed is selected,
unless `afterCreate.select` is off, and named after its kind, such as `text_1`, so offer a way to
rename it. With `afterCreate.tool` set to `"default"`, the tool goes back to `form-edit` after one
field.

The sizes are as the page is shown, so on a turned page a text box is still wide. Turning only the
view isn't saved: turn the page itself before you place fields.

### Draw the fields in design mode

A rendered page shows a field's own border and background, and nothing else. A field from a `signer-` tool has
neither, so the person who places it sees an empty page. Your app has to draw three things over each widget: a
tint, or an edge where there's none, and the placeholder. The widget's <xref:EmbedPDF.AnnotationInfo> says which:

| Member | What to draw |
|---|---|
| `Accent` | A tint in `Color`, `Strength` strong: the color of the field's [group](#say-who-fills-in-what), else `Fields.AnyoneTintColor` for a field anyone fills in, else `Fields.TintColor`. That last one is unset, so a field in no group has no tint until you [set it](forms-and-signatures.md#settings) |
| `Outline` | An edge, for a widget with no border and no tint. Its `Color` is `Fields.Border`, or `null` when that's unset: then use a color of your own |
| `Placeholder` | The `Text` of an empty field, in its `Color` |

Here `annotations` is the document's <xref:EmbedPDF.AnnotationCapability>:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/FormDesigner.cs#designed-fields)]

Convert `Bounds` as for [the controls people fill in](forms-and-signatures.md#draw-your-own-controls), and let
the pointer through to the page, or the tools don't get it. For a turned widget, lay the text out in the item's
`Frame` and turn it by `Rotation`. Nothing of this is saved in the PDF. Outside design mode `GetAsync` returns
`null` for a widget.

### Put a designer together

This class holds the state of a small form designer: the palette, the switch between designing and filling in,
and the field for a [settings panel](#build-a-settings-panel). `interaction` is the capability from above:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/FormDesigner.cs#designer)]

In `show`, mark the button of the active tool, fill the panel, and draw the page's fields again with
`DesignedFieldsAsync`. The sample follows <xref:EmbedPDF.PdfViewer.ObserveStateRevisions*>, because turning or
restyling a widget sends no event. While somebody drags a widget its `Bounds` stay where they were, so the field
moves when the drag ends. Turn the switch off when `CanDesignAsync` is `false`, and cancel `stop` before you close
the document.

Fields that your code makes aren't selected, and neither is a widget added with `AddWidgetAsync`, whose ref is in
its `WidgetJson`. `selection` is the annotation plugin's `GetSelection()`:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/FormDesigner.cs#select-new)]

To copy the selected fields beside the originals:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/FormDesigner.cs#duplicate-selected)]

A list of the form's fields leads to each one. It takes design mode to select a field, so switch to
`form-edit` first:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/FormDesigner.cs#field-list)]

### Make your own field tool

A tool of your own starts from another one. The list goes in the settings as JSON:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DesigningForms.cs#custom-tool)]

`field` takes the settings each placed field starts with, `defaults` its look with the keys above,
and `clickCreate` the size a tap makes. An entry with a built-in tool's `id` and no `extends`
changes that tool. The list is read when a document opens, and <xref:EmbedPDF.FormConfig> has no
member for it, so a viewer needs one open document before you can set it. The last two entries make
a date tool and change the pattern of `signer-date-signed`, which is `yyyy-mm-dd` by default.

`field` can hold everything the JSON of `CreateAsync` can, except the kind, the name, the widgets and the
group. With a `placeholder` there, every field the tool places has one. `ToolsJson` is the whole list: a second
`UpdateSettingsAsync` drops the tools of the first, so read `GetSettingsAsync` and send them all.

> [!IMPORTANT]
> `UpdateSettingsAsync` only checks that `ToolsJson` is a JSON list. An entry with a mistake, such as an unknown
> tool in `extends`, or an `extends` under an `id` that's already taken, makes every document you open after it
> fail. Set a corrected list or call `ResetSettingsAsync`, and documents open again. Both need a document that's
> still open; with none open, start a new viewer.

On a page that's shown turned, a field tool turns the field so that what's typed into it reads
upright there. To lay the fields along the page instead, set `upright` to `false`. This list ignores
that member, and so does the `tools` list of the annotation settings. Register it with the annotation
tools, after each open and before the tool is used:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DesigningForms.cs#along-page)]

For a tool of your own, keep its entry in the list above and register its `id` here in the same way.

### Build a settings panel

`GetFieldSettingsAsync` describes the settings a field takes: a label, the kind of control, and its
limits. Draw one control for each and write the change with `UpdateAsync`:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DesigningForms.cs#panel)]

In a document with [groups](#say-who-fills-in-what), both `assignment` and `groupId` are listed, with
the same label. Draw `assignment` and skip `groupId`, as the example does: it can also say anyone,
and a patch that names both throws `invalid-input`.

| `Control` | Draw | Write under the property's `Key` |
|---|---|---|
| `Text` | A text box that stops at `MaxLength` | The text. When `Trimmed` is true, as for the placeholder, trim it first and write `null` when nothing is left |
| `Flag` | A switch | `true` or `false` |
| `Number` | A number box, from `Min` up | The number, or `null` for none |
| `Choice` | A menu of `Options`. With `Free`, people may type another value | The option, or `null` |
| `Choices` | A list of `Options` where several can be chosen | A list of values |
| `Options` | An editor for the choices of a drop-down or a list | A list of `{ "label": …, "value": … }` |
| `Assignment` | A menu of `Assignments` | `{ "kind": "group", "groupId": "buyer" }`, `{ "kind": "anyone" }` or `{ "kind": "unassigned" }` |
| `Format` | A menu of `FormatKinds`, and of `DatePatterns` or `TimePatterns` for the chosen kind | `{ "kind": "date", "pattern": "dd/mm/yyyy" }`, or `null` |

`Label` is English: look `LabelKey` up in your own translations. The options of `purpose` are ids, so show each
with its label from `GetPurposesAsync`, and each group with its `Label` from `GetGroupsAsync`. A format that
reads as `Other` has no pattern to show: say so and offer only to remove it. Leave out your own editors for
scripts, submit buttons and web addresses when `CanWriteScriptsAsync` is `false`.

`GetSelectedFieldAsync` returns the one field selected in design mode, and `GetSelectedFieldsAsync` all of them.

## Say who fills in what

Each field is assigned to a group, to anyone, or to nobody in particular. A group stands for one
signer:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DesigningForms.cs#groups)]

| <xref:EmbedPDF.FormFieldAssignment> | Who fills it in |
|---|---|
| `Group` | People who may fill in that group's fields |
| `Anyone` | Everyone who may fill in some field |
| `Unassigned` | People who may fill in every field |

`SetGroupsAsync` names and colors the groups for this session. The names and colors aren't saved;
the group ids on the fields are, and so are each field's purpose, required flag, format,
placeholder, value and picture, and the signatures. So keep the list on your server, and set it on
the sender's and every signer's device right after the document opens, before the first page is
drawn. It needs no permission and replaces the whole list, so an empty one clears it. A group
without a `Color` gets one of eight by its place in the list. Putting a field in another group needs
a scope for that group, such as `fields:set-group:group=buyer`, and giving it to anyone needs
`fields:set-group:all`. A signature field can't be anyone's, and neither can a field with the
`date-signed` purpose. No such scope is needed for the group in the person's own `Identity`, for the
group a field already has, or to take a field out of its group.

A new field is `Unassigned`, also when the person who makes it has a `GroupId` of their own.
`GroupId` is `null` for a field anyone fills in as well, so read `Assignment` to tell the two apart.
A required field for anyone is in every signer's `Missing` until one of them fills it in.

`AssignAsync` takes a whole selection in one step:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/FormDesigner.cs#assign-selected)]

It returns the fields as they are now, in the order given. If one of them can't have the assignment,
it throws and changes none. `Unassigned` takes a field back from its group or from anyone.
`MoveToGroupAsync` does the same with a group's id, or `null` for no group.

`SetDesignGroupAsync("buyer")` is short for `SetDesignAssignmentAsync` with that group; `null`,
which is how it starts, puts new fields in no group. It throws `permission-denied` for a group this
person may not use. `GetDesignAssignmentAsync` says who new fields are for now, and
`DesignGroupChanged` when that changes. While it's `Anyone`, `form-signature`, `signer-signature`
and `signer-date-signed` place nothing, so turn their buttons off. `signer-initials` does place a
field, and the first signer who puts initials in it fills it in for all.

`GetGroupsAsync` returns each group's `Id`, `Label` and `Color`, for a legend of who fills in what. Groups that
only the fields name are in it too, with a `null` `Label`. The same list makes the sender's toolbar, a button
per signer beside the [tools](#let-people-place-fields):

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DesigningForms.cs#sender-toolbar)]

When you open the document for a signer, give the viewer a scope with that group's permissions,
such as `fields:fill:group=buyer` and `fields:sign:group=buyer`, in place of `doc.forms.fill`:
[Permissions](permissions.md#let-each-signer-fill-in-their-own-fields) has a sample.
Groups decide who changes a field, not who sees it: everyone who may read the form sees every
value.

A total that a script calculates can belong to another group, or to nobody in particular. With [document
JavaScript](actions.md#run-document-javascript) on, filling in the number it's calculated from writes
both in one change, although the person can't set the total by hand. With JavaScript off the total
stays as it was, and an entry for it in `SetValuesAsync` comes back in `Failed`.

## Copy and repeat

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DesigningForms.cs#copies)]

`DuplicateAsync` makes new fields with the same settings and scripts, named `email_2` and so on.
They start empty, without the picture too, unless you set `Values`, which has the [exception for
check boxes](#move-a-design-between-documents) a bundle has. `DuplicateWidgetsAsync` copies single
widgets: a radio button joins its group as another choice, and any other widget becomes a new field.
Several widgets of one field become one new field. A copied signature field is unsigned either way.
The result has the new `Fields`, their `Widgets`, and in `DroppedJson` [what was left
out](#move-a-design-between-documents). A copied field keeps the group it's assigned to, or stays
open to anyone, and needs the permission to assign that. An imported one needs it only with
[`"stamp"`](#move-a-design-between-documents). Copying a field's scripts needs `doc.forms.script`:
without it the copy has none, and the result's `DroppedJson` says so.

`RepeatAsync` puts a field at the same place on other pages. A text box, a check box or a
drop-down gets another widget per page, so filling in one fills in all. An image field becomes a
new field per page, so people initial each one. Set `As` to choose yourself. A signature field
can't be repeated, which `CanRepeatAsync` tells you first.

It repeats every widget the field has on its first page, such as one in the header and one in the
footer. A radio group gets another set of buttons per page, and `radiosInUnison` with it, so that a
choice shows everywhere. On a page that's shown turned the copy stands where the reader sees the
original, and on a smaller page it's moved in from the edge. A page that already shows the field is
skipped, so call it again after you added pages; with `As` set to `Fields`, each call makes new
fields.

A repeat is one undo step. The undo leaves out what changed since without an undo step of its own, as a
button's picture does: a new field that changed stays while the others go, and when a field that got
more widgets changed, it keeps them all. `Skipped` counts the second case and not the first: it's 0
when some of the new fields stay.

One `RepeatAsync` takes at most 2,000 pages and 10,000 new widgets and fields together, and throws
past that without making anything. Copy at most a few hundred fields at a time with `DuplicateAsync`:
in our tests 100 copies took 0.1 to 0.2 seconds, 500 took 2 to 3 and 1,000 took 27. More than
10,000 is refused, but [only after a very long
wait](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/235),
and a cancellation token doesn't shorten it. A field the form doesn't have throws `not-found`, and
nothing is copied.

## Delete

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DesigningForms.cs#remove)]

Delete the field, not the widget, when it has only one. `DeleteWidgetAsync` never deletes the field:
on a last widget it throws `invalid-input`, or leaves a field that shows nowhere, depending on how
the file stores the two.

`RemoveWidgetAsync` is different: it takes the widget out of its field and leaves it on the page,
where it belongs to no field and takes no input. It's for untangling a broken form.

## Repair a broken form

Some files have widgets on their pages that the form's own list doesn't name. The viewer shows
those fields with `Recovered` set and fills them in, but other apps may not see them. Repair writes
the missing links into the file:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DesigningForms.cs#repair)]

With `bakeAppearances`, it also draws the values into the file when the form asks each viewer to
draw them itself (`NeedsAppearances`), and otherwise the widgets that have no look yet. It leaves
push buttons and signature fields alone. The report is JSON: `acroformCreated` and
`needsAppearancesCleared` are `true` or `false`, and `fieldsLinked`, `widgetsLinked`,
`fieldsUnrepairable` and `appearancesBaked` are counts.

> [!IMPORTANT]
> Repair can't be undone, and the undo steps before it are gone.

## Move a design between documents

A bundle holds whole fields: settings, widgets, looks, scripts and values. Here `template` and
`target` are the form capabilities of two documents:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DesigningForms.cs#bundle)]

> [!IMPORTANT]
> A check box with several boxes that have different export values arrives with its first box
> ticked, whichever box was. Set its value again with `SetValueAsync` and `new
> FormValueInput.Value("no")`, where `no` is the export value.

The bundle is JSON text, so you can store it and use it later. Pass fields to `ExportAsync` to take
only those; one the form doesn't have throws `not-found`. There's no option for a page: take the
fields from `GetFieldsAsync` with a `Page` in the filter. Each still comes with all its widgets, so
the import needs a match for their pages too. Signatures don't travel, and a field marked `NoExport`
goes without its value or picture, although `ExportValuesAsync` does include it. The import is one
undo step, and its options are JSON:

| Option | Value |
|---|---|
| `pages` | Where the fields go: `"same"`, the default, is the page with the same number inside the file, for a copy of the same PDF only. `"by-position"` is first page to first page, for any other. Or a list that pairs a page of the bundle with one of this document |
| `attribution` | `"restore"`, the default, keeps who made each field and when, and needs `doc.forms.import`. Each field keeps its group too, whatever groups this person may assign, and `importedBy` in its `FieldsJson` says who imported it. `"stamp"` records the current person. A field in a group this person may not assign, or one for anyone without `fields:set-group:all`, then makes the whole import throw `permission-denied` |
| `values` | `false` leaves the answers out |
| `history` | `false` keeps the import out of undo and redo, for fields your app adds by itself |
| `opId` | Your name for the import, 1 to 255 visible ASCII characters. Its events carry it, as the `id` of the `transaction` in `OriginJson` |

A page of the bundle that has no match throws `invalid-input`, so a list has to cover every page its
fields are on, and every page a go-to-page action in it leads to. Everything is checked first: an import that
throws has added no field. [Choose the pages](import-export.md#choose-the-pages) has more on the three. Each
pair names both pages by <xref:EmbedPDF.PageRef.PageObjectNumber>, here 12 in the bundle and 7 in
this document:

```json
{ "pages": [{ "from": { "kind": "objectNumber", "objectNumber": 12 },
              "to": { "kind": "objectNumber", "objectNumber": 7 } }] }
```

`DroppedJson` lists what was left out. In an entry, `ref` is the field in the bundle and `widget` one widget of
it. With a `field`, as here, only that member was left out and the rest was imported:

```json
[{ "ref": { "kind": "objectNumber", "objectNumber": 41 }, "field": "actions.calculate", "reason": "script-not-allowed" }]
```

| `reason` | What was left out |
|---|---|
| `name-conflict` | A field whose name the document already has, that comes twice in the bundle, or that would be the parent or child of another, such as `billing` beside `billing.name` |
| `script-not-allowed` | A script, a submission or a web address, without `doc.forms.script` |
| `unsupported-action` | An action the viewer can't write |
| `unsupported-kind` | A field of an unknown kind |
| `no-field` | A widget that belongs to no field |

`RefMapJson` pairs each field's ref in the bundle, `from`, with its new one, `to`. Use it when your app keeps
data of its own per field.

Without `doc.forms.script`, actions that go to a page, reset the form or hide fields are still
imported and copied. So are a date or time format and the click of an image field, although the PDF
stores both as scripts.

Fields with a `calculate` script go last in the calculation order, in the order the bundle has them.
The result doesn't say where: read `FormSnapshot.CalculationOrder`. Undoing an import removes its
fields, except those changed since, and redo brings them back with the same refs.

To look inside a bundle: it has `fields` and `widgets`, each entry with its `data`, `pages`,
`calculationOrder`, and in `resources` the pictures. It never says who filled a field in.

A bundle holds at most 10,000 fields and widgets together, 2,000 pages, 2,000 pictures, 16 MiB of
JSON and 50 MiB in all, and a picture in it at most 40 million pixels. Past a limit the export or the
import throws and names it. They can't be changed, so export a larger form in parts, by passing
fields to `ExportAsync`.

A bundle carries a version number, and an import takes only the one it knows, which is still 1.
Bundles from earlier previews import: settings they don't have yet get their defaults. A
bundle with another version throws `invalid-input`. Nothing promises that a later release reads
today's bundles, so if you store them, keep the template PDF too. Don't add members of your own to the
bundle, or to an entry of its `fields` or `widgets` beside the entry's `data`: that throws
`invalid-input` too. Store your notes beside the bundle.

To move answers and not fields, use
[`ExportValuesAsync`](forms-and-signatures.md#export-and-import-values). A bundle can't fill in
fields that exist, and `ImportValuesAsync` doesn't take one. Bundles are the viewer's own format.
FDF and XFDF aren't supported for forms.

## Events and permissions

`form.ObserveEvents()` yields `FieldCreated`, `FieldUpdated` and `FieldDeleted` for most design
changes, `GroupsChanged` and `DesignGroupChanged` for groups, and `Resynced` after a repair or a
refresh. The first two carry the `Field`, `FieldDeleted` its `FieldRef`, and all three `OriginJson`.
An import or a copy raises `FieldCreated` once per field with the same transaction `id` in there, so
refresh your screen once for all of them. Undoing a delete, redoing a new field, a copy or an
import, changing a widget with `UpdateWidgetAsync` and reordering calculations raise none of these,
so read `GetFieldsAsync` again after them.

| To | You need | Ask with |
|---|---|---|
| Add, change, copy or delete fields | `doc.forms.modify` | `CanDesignAsync` |
| Style, move or turn a widget, or give it an action | `doc.annotate.modify` or `annotations:update:all` too. A widget has no author, so `annotations:update:self` gives no right over it | `PdfViewer.AllowsAsync` |
| Write scripts, and actions that submit or open an address | `doc.forms.script` | `CanWriteScriptsAsync` |
| Export a bundle | `doc.forms.read` and `doc.download` | `CanReadAsync` and `PdfViewer.AllowsAsync` |
| Import and keep who made each field | `doc.forms.import` too | `CanRestoreAttributionAsync` |
| Assign fields to a group, or to anyone, also by copying them or importing them with `"stamp"` | `fields:set-group:group=<id>`, or `fields:set-group:all` | `CanSetGroupAsync`, `CanAssignAsync` |

> [!IMPORTANT]
> Finish the form before the first person signs. A certified document that forbids the change
> refuses it with `permission-denied`, but a document with ordinary signatures accepts it, and
> validation then reports those signatures as `Invalid`.
