# Moving form data

Take a form's values out as JSON, put them into another copy, copy the form itself between
documents, and run a form for one person after another.

## Values out and in

@Snippet(path: "EmbedPDF/Snippets/FormData/MoveFormData", slice: "values")

``FormCapability/exportValues()`` gives one JSON object with the full field names as keys. Text,
dropdowns and radio groups are strings, checkboxes are `true` or `false`, and lists are arrays.
Fields that never had a value aren't in it, and neither are buttons and signatures. A radio group that was
emptied again is `null`. An emptied dropdown or list isn't in it, and neither is a text
field that a reset emptied, so an import leaves what the other copy has. To clear it there, add the name
yourself, with `null` for a dropdown or a text field and `[]` for a list. Pictures in image fields don't come
along.

> Warning: What people type in password fields is in the JSON as plain text, and in a bundle too. Take it out before
> you store, log or send the values, unless you need it. The `detail` of such a field is `.text` with `password` set to
> `true`.

``FormCapability/importValues(_:)`` takes the same shape, so it's also the way to fill in a form from
your database: build an object with the names you know. It's one step to undo, and sends one `.valueChanged` for each
field it changed. Read the result,
since a problem with one name isn't thrown:

| Result | What it holds |
|---|---|
| `applied` | The fields that were written, and those that already held the value |
| `skipped` | Names the form doesn't have, fields this user may not fill in, locked ones included, and values of a kind the field can't take, each with a reason |
| `failed` | Entries that couldn't be written, with the error |

Two things to watch. The import doesn't run the fields' own keystroke and validate scripts, so follow
it with ``FormCapability/validateValues()``. Calculations do run, once, after all the values are in and in
the same step. And if the document itself refuses one entry, the whole import fails and nothing is written; <doc:FormsAndSignatures> says which fields do that.

The package doesn't read or write FDF or XFDF. To exchange values with a tool that speaks one of
them, convert it to and from this JSON.

### Checkboxes with several boxes

> Warning: A checkbox field can have several boxes, such as "Yes" and "No". Every call that moves values
> knows only that one is checked, not which, and importing that checks the first. So a "No" arrives as a
> "Yes", and nothing reports it. That goes for `exportValues()`, for a bundle, for
> ``FormCapability/value(of:)`` written back, and for a duplicate that keeps its values. A saved PDF keeps
> the box that's checked.

The form layer has the same trouble with a tap: a tap on "No" checks "Yes". So people can't fill in such a
field in a `PDFReaderView`, and nothing below can repair an answer that was wrong from the start. Use a radio
group for a question with several answers, or draw the field yourself: <doc:FormsAndSignatures>.

When your code or another app fills in such a field, put the checked box's export value in the JSON, here and before you send
values to a server. After importing a bundle, import these values too:

@Snippet(path: "EmbedPDF/Snippets/FormData/MoveFormData", slice: "boxes")

## Reset

@Snippet(path: "EmbedPDF/Snippets/FormData/MoveFormData", slice: "reset")

``FormCapability/reset(_:)`` puts back each field's default, or empties a field without one, and
returns the fields whose value changed. Without an argument it resets every field this user may fill in,
read-only ones included.
Locked fields, signatures and the pictures in image fields stay as they are.
If you name a field that's locked or that this user may not fill in, the call throws ``PDFError/Code/permissionDenied``.

## Fill in what you know

``FormCapability/prefill()`` fills in empty text fields and dropdowns by their `purpose` (see
<doc:BuildingForms>). The names come from the identity you gave the viewer:

@Snippet(path: "EmbedPDF/Snippets/FormData/PrefillKnownValues")

It knows two purposes: `name`, from the identity's `displayName`, and `date-signed`, which is today
in the field's own pattern, or `yyyy-mm-dd`. The identity has no email or organization, so
`email`, `organization` and `organization-title` come back skipped as `.noValue`. Write those
yourself, as above. `prefill()` also skips fields that already hold something (`.filled`) and
fields for anyone (`.forAnyone`).

It fills read-only fields too, which is how you show a name people can't edit. Other signers' fields are left alone and
not listed. The result has `applied`, `skipped` with a reason for each, and `failed` with an error for each. All of
it is one step to undo.

## Copy the form itself

A bundle holds fields with their settings, scripts, boxes and values, as one JSON text you can
store in a file or a database. The value of a `noExport` field stays behind, or the
picture if it's a button, and nothing reports it. A signature never travels: a signed field arrives as an empty signature field. A bundle doesn't say
who filled in a field either, since the PDF doesn't record it:

@Snippet(path: "EmbedPDF/Snippets/FormData/MoveFormData", slice: "design")

``FormCapability/export(_:)`` takes the fields to copy, or none for the whole form. It can't take pages: pass the
`fieldRef`s of `form.fields(FormFilter(page: page))` instead. A field the document doesn't have throws
``PDFError/Code/notFound``.
``FormCapability/import(_:optionsJSON:)`` adds them to another document as one step to undo. The
options are JSON:

| Option | Values |
|---|---|
| `pages` | `"same"` (default) needs the very same pages, as in two copies of one file. `"by-position"` puts page 3 on page 3. A list of `{"from": page, "to": page}` pairs says it exactly. Each page is `{"kind": "objectNumber", "objectNumber": 2}`, with the `pageObjectNumber` of a ``PageRef``: the bundle's own page in `from`, this document's in `to` |
| `attribution` | `"restore"` (default) keeps who created each field and who fills it in, whatever groups you may set, and records you in `importedBy`. `"stamp"` makes them yours, and throws ``PDFError/Code/permissionDenied`` if you may not set the group of one |
| `values` | `false` leaves the values out. Default `true` |
| `history` | `false` keeps the import out of undo |
| `opId` | A name for the import, 1 to 255 visible ASCII characters. Its events carry it |

An import sends one `.fieldCreated` for each field. The `originJson` of all of them has the same `transaction`, whose `id` is the
`opId` and whose `count` is the number of fields, so update your screen once for each transaction. One undo takes all the
fields out, and a redo brings them back with the same refs but without an event. Both return before the form is read
again, so call ``FormCapability/refresh()`` before you read the fields.

If a page of the bundle has no counterpart, the import throws ``PDFError/Code/invalidInput``. That goes
for a page a button only jumps to, so put it in your list of pairs too, even when no field stands on it. Whatever the
error, an import that throws has added nothing. A bundle carries only the fields' pages when you export
some fields, but a repeated field brings all of its pages.

What can't come along is left out and listed in `droppedJson`, and the rest is imported:

| `reason` | What was left out |
|---|---|
| `name-conflict` | A field whose name the document already has. Importing twice adds nothing |
| `script-not-allowed` | A script, a submit action or a link, without `doc.forms.script` |
| `unsupported-action` | An action the engine can't write |
| `unsupported-kind` | A field of a kind the engine doesn't know |
| `no-field` | A box whose field isn't in the bundle |

An entry has the `ref` of the bundle's field and a `reason`, and for something on a box the box's
`widget`. With a `field`, only that member was left out and the form field was still made. This one lost its calculation:

```json
{"ref": {"kind": "objectNumber", "objectNumber": 1006}, "field": "actions.calculate",
 "reason": "script-not-allowed"}
```

Without `doc.forms.script`, actions that go to a page, reset the form or show and hide fields still come along, and so do
date and time formats and image fields. A `keystroke` script of the field's own doesn't. Neither does the picture script
of a button that has it on only some of its boxes.

`name-conflict` also covers a name that comes twice in the bundle, and one that would be the parent or the
child of a field the document has, such as `a.b` beside `a`.

`refMapJson` maps each field's old ref to its new one. Calculated fields join the end of the
document's calculation order, in the order they had. One whose calculation was left out doesn't. The result doesn't have
the new order: read `calculationOrder` from ``FormCapability/snapshot()``.

``FormCapability/importValues(_:)`` doesn't take a bundle. It would read the bundle's own keys as
field names and skip them all, so export values for that.

A bundle holds at most 10,000 fields and boxes together, 2,000 pages, 2,000 pictures, 16 MB of JSON and 50 MB in all.
A very large form can reach the 16 MB first. Past a limit, the call throws ``PDFError/Code/invalidInput`` and the error names
the limit.

| Member | What it holds |
|---|---|
| `format`, `version` | `"embedpdf/form"` and `1` |
| `pages` | Each page's ref, position and size |
| `fields`, `widgets` | The fields with their settings and values, and their boxes |
| `calculationOrder` | The refs of the fields that calculate, in order |
| `resources` | The pictures, each a one-page PDF, stored once however many boxes show it |

You can keep bundles. One written before a release added something to the format is still version 1, and an import
fills in what it lacks:

| Missing | Filled in with |
|---|---|
| A field's purpose, placeholder or lock | None |
| The format of a text field or dropdown | What its format scripts say, or none |
| Who a field is for | Its group if it has one, or else unassigned |
| A push button's layout | The caption alone |

An import takes exactly version 1. Any other throws
``PDFError/Code/invalidInput``, so for storage over years keep the PDF beside the bundle. Don't add members of your own
to the bundle or to an entry of its `pages`, `fields` or `widgets` either, because an unknown one throws the same way.
Wrap the bundle in an object of yours.

### Permissions

| Call | Needs |
|---|---|
| ``FormCapability/exportValues()`` | `doc.forms.read` |
| ``FormCapability/importValues(_:)``, ``FormCapability/reset(_:)``, ``FormCapability/prefill()`` | `doc.forms.fill`, or `fields:fill` for a group |
| ``FormCapability/export(_:)`` | `doc.forms.read` and `doc.download` |
| ``FormCapability/import(_:optionsJSON:)`` | `doc.forms.modify`; `doc.forms.import` to restore who created the fields; `doc.forms.script` to keep scripts; with `"attribution": "stamp"`, `fields:set-group` for the groups of its fields, and `fields:set-group:all` for an `.anyone` field |

A viewer without a scope has them all, unless the PDF's own flags forbid filling in or changing its
form (<doc:Permissions>).

## A form-filling kiosk

This view opens a blank form, lets a visitor fill it in and do nothing else, and hands the values
to your server:

@Snippet(path: "EmbedPDF/Snippets/FormData/FormKiosk")

The scope is what makes it a kiosk: without `doc.forms.modify`, `doc.annotate.modify` or `doc.download`,
nobody can redesign the form, draw on it or save it. The reader has no search, links or tools,
because `features` names only `.forms`.

Don't use this with a form that has a checkbox field with several boxes, such as "Yes" and "No": a visitor who
taps "No" submits "Yes". See "Checkboxes with several boxes" above. A radio group works.

Two steps in `send` are easy to miss. `commitDrafts()` writes the text that's still in an open
editor, but it doesn't throw. Text that didn't land goes back into its box while the page is loaded, and is
gone on a page that has scrolled away. So the kiosk keeps a list of refused answers itself and asks before
it submits without them. Then the form takes no input under a thank-you, until the next person starts. That opens the
form again instead of resetting it, as "Clear" does. It costs a moment, but ``FormCapability/reset(_:)`` would leave pictures in image fields and
keep the page and zoom of the last visitor.

"Next empty field" goes to text boxes only, since the layer's checkboxes and lists take no cursor.
"Submit" and the "Missing" menu reach the others, because they scroll to the field. The question above the form
changes with the cursor, so it too follows text boxes only.

The kiosk can't fill in an image field, because a tap on one only asks your app for a picture, so leave
required ones out of its form. <doc:Signatures> shows how to answer that tap, and the values you
submit don't include pictures.

A kiosk also needs things this package doesn't do: Guided Access or a managed single-app mode to
keep people in your app, and a timer that raises `visitor` when somebody walks away.
