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
<xref:EmbedPDF.FormFieldRef>.

| `FormFieldFamily` | What it is | Settings of its own |
|---|---|---|
| `Text` | A text box | `MaxLength`, `Placeholder`, `Format`; `multiline`, `password`, `comb` in JSON |
| `Checkbox` | A check box | `ExportValue` |
| `Radio` | One choice of several, a widget each | `ExportValue` per widget; `noToggleToOff`, `radiosInUnison` in JSON |
| `Combobox` | A drop-down | `Options`, `Placeholder`, `Format`; `edit` in JSON |
| `Listbox` | A list | `Options`; `multiSelect` in JSON |
| `Pushbutton` | A button, or an image field | `TakesImage`, `Layout`, and `Placeholder` for an image field |
| `Signature` | A place to sign | `Placeholder` |

The typed input covers the common settings. For the rest, pass the engine's draft as JSON:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DesigningForms.cs#create-json)]

### Drop-downs and radio groups

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DesigningForms.cs#choices)]

An option has a label people see and a value the field holds. Each radio button's `ExportValue` is
the value the group takes when that button is chosen. It can't be `Off`, which means no choice.
`AddWidgetAsync` on any other field adds a second place that shows the same value, except a box with
an `ExportValue` of its own on a check box: ticking it unticks the others.

### Buttons and image fields

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DesigningForms.cs#image)]

`SetButtonImageAsync` puts a picture on any push button, and undo doesn't cover it. The right to
fill in the form is enough to call it. `SetFieldImageAsync` fills in an image field, is one undo
step, and refuses other fields. Pass `null` to either to take the picture out.

<xref:EmbedPDF.FormWidgetLayout> places the picture and the caption: only one of them, or the
caption above, below, left, right or over. It applies to push buttons only.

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
| `actions` | What it does when it's used: see [Widget actions](#widget-actions) |

`GetWidgetAsync` reads the look a widget has now.

A field turns by quarter turns only, since that's all a PDF field can hold. If a page is stored
sideways, turn the page with the page editor before you place fields.

`{ "rotation": 90 }` turns the whole box about its middle, so a wide box stands upright and covers
other things on the page. To turn only what's inside it, as Acrobat's Orientation does, send `rotation`
and `box` together. `box` is the frame the contents are laid out in before the turn. For 90 and 270 it
has the widget's own sides swapped, and for 180 and 0 it's the widget's `Bounds` as they are. A new
`rect` can't come with a new `rotation`: that throws `invalid-input`.

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DesigningForms.cs#turn)]

To restack a widget, use `ReorderAsync` on the document's <xref:EmbedPDF.AnnotationCapability> with
the widget's ref. It works only while the `form-edit` tool is active and throws `not-found`
otherwise.

## Change a field

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DesigningForms.cs#change)]

A property you leave out of a <xref:EmbedPDF.FormFieldPatch> stays as it is. To take a setting
away, name it in `Clear`. Setting and clearing the same one is refused with `invalid-input`.

- `Name` renames the last part of the dotted path; the parts before it stay. A name with a dot in it
  is refused.
- `Options` replaces the whole list. A chosen value that's no longer in it is lost, with no error,
  unless the field is a drop-down people can type in. Read the value first if you need it.
- `MaxLength` below the length of the text already in the field is refused.

### What a field is for

`Purpose` says what the value means. The viewer knows seven: `name`, `email`, `organization`,
`organization-title`, `date-signed`, `signature` and `initials`. An empty field shows the purpose's
label, and [`PrefillAsync`](forms-and-signatures.md#fill-in-what-you-know) can fill some of them
in. `GetPurposesAsync` lists them with labels in the viewer's language. Any other word is kept for
your app to read, up to 256 characters.

`Placeholder` is your own text for an empty field and wins over the purpose's label. It takes 1 to
256 characters with no space at either end, and anything else is refused with `invalid-input`.
Text boxes, drop-downs, signature fields and image fields have room for one. Both are saved in the
PDF, and other PDF apps ignore them.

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
`Date` needs a date and may add a time; `Time` holds a time only. `Other` is what you read
for a format the viewer doesn't recognize, and you can't write it.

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

A field with a new `calculate` script goes last in the calculation order.
`ReorderCalculationsAsync` moves fields that have one, and throws `not-found` for a field that
doesn't. `FormSnapshot.CalculationOrder` reads the order. Writing a script needs
`doc.forms.script`. To see it run, turn on
[document JavaScript](actions.md#run-document-javascript), and read the note there first: this
version can't run two calculations in one change, or a calculation and the total's `format` script.

### Widget actions

A widget can also act when it's used, which is what a button is for. Give `actions` in the
`UpdateWidgetAsync` patch, an object that maps an event to an action. Here a click resets every
field:

```json
{ "actions": { "activate": { "type": "reset-form", "fields": null, "exclude": false } } }
```

An event set to `null` loses its action, and one you leave out keeps it.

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
delete like annotations. `GetLayerModeAsync` tells your own controls whether to fill in, step
aside for design, or only show values.

There are two families of field tools. The `form-` tools make a form, with a border and a
background that every PDF app draws. The `signer-` tools prepare a document that has its own lines
and boxes: the field has no look of its own, is required, and has a purpose.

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

### Make your own field tool

A tool of your own starts from another one. The list goes in the settings as JSON:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DesigningForms.cs#custom-tool)]

`field` takes the settings each placed field starts with, `defaults` its look with the keys above,
and `clickCreate` the size a tap makes. An entry with a built-in tool's `id` and no `extends`
changes that tool. The list is read when a document opens, and <xref:EmbedPDF.FormConfig> has no
member for it, so a viewer needs one open document before you can set it.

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

`GetSelectedFieldsAsync` returns the fields selected in design mode.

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
the group ids on the fields are. Putting a field in another group needs a scope for that group, such
as `fields:set-group:group=buyer`, and giving it to anyone needs `fields:set-group:all`. A signature
field can't be anyone's, and neither can a field with the `date-signed` purpose.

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
They start empty unless you set `Values`, which has the [exception for check
boxes](#move-a-design-between-documents) a bundle has. `DuplicateWidgetsAsync` copies single
widgets: a radio button joins its group as another choice, and any other widget becomes a new field.
A copied or imported field keeps the group it's assigned to, or stays open to anyone, and needs the
permission to assign that. Copying a field's scripts needs `doc.forms.script`: without it the copy
has none, and the result's `DroppedJson` says so.

`RepeatAsync` puts a field at the same place on other pages. A text box, a check box or a
drop-down gets another widget per page, so filling in one fills in all. An image field becomes a
new field per page, so people initial each one. Set `As` to choose yourself. A signature field
can't be repeated, which `CanRepeatAsync` tells you first. One call reaches up to 2,000 pages.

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
draw them itself (`NeedsAppearances`). The report is JSON with counts such as `fieldsLinked`,
`widgetsLinked` and `fieldsUnrepairable`.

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
only those. Signatures don't travel. The import is one undo step, and its options are JSON:

| Option | Value |
|---|---|
| `pages` | Where the fields go: `"same"`, the default, is the page with the same number inside the file, for a copy of the same PDF only. `"by-position"` is first page to first page, for any other. Or a list that pairs a page of the bundle with one of this document |
| `attribution` | `"restore"`, the default, keeps who made each field and when, and needs `doc.forms.import`; `"stamp"` records the current person |
| `values` | `false` leaves the answers out |

A page of the bundle that has no match throws `invalid-input`, so a list has to cover every page its
fields are on. [Choose the pages](import-export.md#choose-the-pages) has more on the three. Each
pair names both pages by <xref:EmbedPDF.PageRef.PageObjectNumber>, here 12 in the bundle and 7 in
this document:

```json
{ "pages": [{ "from": { "kind": "objectNumber", "objectNumber": 12 },
              "to": { "kind": "objectNumber", "objectNumber": 7 } }] }
```

`DroppedJson` lists what was left out and why: `name-conflict`, `no-field`, `unsupported-kind`,
`script-not-allowed` or `unsupported-action`. A field whose name the document already has isn't
copied.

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
[`ExportValuesAsync`](forms-and-signatures.md#export-and-import-values). Bundles are the viewer's
own format. FDF and XFDF aren't supported for forms.

## Events and permissions

`form.ObserveEvents()` yields `FieldCreated`, `FieldUpdated` and `FieldDeleted` for most design
changes, `GroupsChanged` and `DesignGroupChanged` for groups, and `Resynced` after a repair or a
refresh. Undoing a delete, redoing a new field, a copy or an import, changing a widget with
`UpdateWidgetAsync` and reordering calculations raise none of these, so read `GetFieldsAsync` again
after them.

| To | You need | Ask with |
|---|---|---|
| Add, change, copy or delete fields | `doc.forms.modify` | `CanDesignAsync` |
| Style, move or turn a widget, or give it an action | `doc.annotate.modify` too | `PdfViewer.AllowsAsync` |
| Write scripts, and actions that submit or open an address | `doc.forms.script` | `CanWriteScriptsAsync` |
| Export a bundle | `doc.forms.read` and `doc.download` | `CanReadAsync` and `PdfViewer.AllowsAsync` |
| Import and keep who made each field | `doc.forms.import` too | `CanRestoreAttributionAsync` |
| Assign fields to a group, or to anyone, also by copying or importing them | `fields:set-group:group=<id>`, or `fields:set-group:all` | `CanSetGroupAsync`, `CanAssignAsync` |

> [!IMPORTANT]
> Finish the form before the first person signs. A certified document that forbids the change
> refuses it with `permission-denied`, but a document with ordinary signatures accepts it, and
> validation then reports those signatures as `Invalid`.
