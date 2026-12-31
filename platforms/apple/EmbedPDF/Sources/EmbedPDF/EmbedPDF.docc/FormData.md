# Moving form data

Take a form's values out as JSON, put them into another copy, copy the form itself between
documents, and run a form for one person after another.

## Values out and in

> Warning: If you autosave answers, save the PDF too when a field takes a picture. Watch
> for `.fieldUpdated` as well as `.valueChanged`. The JSON alone loses photos and initials.
> Wait for writes to land and check the answers before you save. A successful save can still
> contain the previous answer.

Use a fresh copy of the destination while you check the transfer. Stop edits in both documents,
commit any drafts and compare the stored answers with what the person entered. See
<doc:FormsAndSignatures> for refused writes. Refresh both forms and require `.ready` and the fields
you expect. An empty export can mean the form hasn't loaded.

This example copies one answer into an empty text field.

@Snippet(path: "EmbedPDF/Snippets/FormData/MoveFormData", slice: "values")

``FormCapability/exportValues()`` gives one JSON object with the full field names as keys. Text,
dropdowns and radio groups are strings, checkboxes are `true` or `false`, and lists are arrays.
Fields that never had a value aren't in it, and neither are buttons and signatures. A radio group that was
emptied again is `null`. An emptied dropdown or list isn't in it, and neither is a text
field that a reset emptied, so an import leaves what the other copy has. To clear it there, add the name
yourself, with `null` for a dropdown or a text field and `[]` for a list. Pictures in image fields don't come
along.

> Warning: `exportValues()` includes `noExport` fields. Passwords are plain text in the JSON and
> can also be present in a bundle. A password field's `detail` is `.text` with `password` set to
> `true`. Choose which answers you need before you store, log or send anything.

``FormCapability/importValues(_:)`` takes the same shape. To fill a form from your database, build
an object with the names you know. The importer checks every name and value before writing the
accepted entries together. Read all three parts of the result even when the call returns normally.

| Result | What it holds |
|---|---|
| `applied` | The fields that were written, and those that already held the value |
| `skipped` | Names the form doesn't have, fields this user may not fill in, locked ones included, and values of a kind the field can't take, each with a reason |
| `failed` | Entries that couldn't be written, with the error |

A string for a missing radio button or an unknown option in a fixed list goes in `failed`.
So does `null` for a radio group with `noToggleToOff`. Look at each failure's `name` and
`error.code` (`invalid-input` for these values). A skipped entry's `reason` is text for a log,
such as “you may not fill in this field”. Don't branch on its wording.

If the document refuses the whole write, even the accepted entries go in `failed`. Otherwise,
some answers can land while others fail. Compare the stored values with your input, since a
field can shorten text. The import skips keystroke and validation scripts. With scripts enabled,
calculations run once in the same undo step. Call ``FormCapability/validateValues()`` afterwards.
Its `valid` is true when `missing` and `invalid` are both empty. A failed check gives you no
answer. See <doc:FormsAndSignatures> for the limits of script validation.

With history enabled, each batch is one step to undo. `setValues(_:)`, `importValues(_:)` and
`reset(_:)` each send one `.valueChanged` per changed field. Save once after checking
your batch instead of saving on every event.

The form plugin doesn't read or write FDF or XFDF. To exchange values with a tool that speaks one of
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
values to a server. Use this on forms with distinct
export values. Filter the result to the answers you intend to send. After a bundle import, import
those answers too and check the destination's widget states.

@Snippet(path: "EmbedPDF/Snippets/FormData/MoveFormData", slice: "boxes")

## Reset

Show the answer and its default first. Pass the field the person agreed to reset as `confirmed`.
Keep other edits paused until you've checked the result.

@Snippet(path: "EmbedPDF/Snippets/FormData/MoveFormData", slice: "reset")

``FormCapability/reset(_:)`` puts back each field's default, or empties a field without one, and
returns the fields whose value changed. Without an argument it resets every field this user may fill in,
read-only ones included.
Push buttons have no value to reset. Their pictures stay, as do signatures and locked answers.
An empty result can mean a failed calculation or a missing field. Read back what you meant to reset.
If you name a field that's locked or that this user may not fill in, the call throws ``PDFError/Code/permissionDenied``.

## Fill in what you know

Run ``FormCapability/prefill()`` once when someone opens the form to start filling it in,
before they type. It writes ordinary values into empty text fields and dropdowns by `purpose`
(<doc:BuildingForms>). People can see and edit them where the field allows input. The call
can also fill read-only fields, such as a name you want to show without an editor.

| Purpose | Source |
|---|---|
| `name` | Your viewer's `SyncIdentity.displayName` |
| `date-signed` | Today in the device's time zone, in the field's date pattern or `yyyy-mm-dd` |
| `email`, `organization`, `organization-title` | No identity member. Supply these yourself |

Fields outside your fill rights don't appear in the result. For purposes it recognizes as
sources, the call skips shared fields (`.forAnyone`), existing answers (`.filled`) and missing
data (`.noValue`). Running it again tomorrow leaves today's date in place. `finish` updates
the signing date separately (<doc:SigningFlow>).

Check `applied`, `skipped` and `failed` against the fields you expected. This example adds
an email and a custom company number only where they're still missing. That's a second undo
step. Review the name and date with the person before accepting the form.

@Snippet(path: "EmbedPDF/Snippets/FormData/PrefillKnownValues")

## Copy the form itself

To put a form on a revised PDF, export the old form and import it onto the new pages.
For copies within one document, see <doc:CopyingFields>.

A bundle holds fields with their settings, scripts, boxes and values, as one JSON text you can
store in a file or a database. The value of a `noExport` field stays behind, or the
picture if it's a button, and nothing reports it. A signed field arrives as an empty signature
field. A bundle doesn't say who filled in a field. Import ignores `filledBy` from older bundles.

This copies the design of one field. Check the returned field's settings and placement before
keeping the copy. A partial import may already have created it.

@Snippet(path: "EmbedPDF/Snippets/FormData/MoveFormData", slice: "design")

``FormCapability/export(_:)`` takes the fields to copy. Omit the argument for the whole form. It can't take pages: pass the
`fieldRef`s of `form.fields(FormFilter(page: page))` instead. A field the document doesn't have throws
``PDFError/Code/notFound``.
``FormCapability/import(_:optionsJSON:)`` adds them to another document as one step to undo. The
options are JSON:

| Option | Values |
|---|---|
| `pages` | `"same"` (default) needs the very same pages, as in two copies of one file. `"by-position"` puts page 3 on page 3. A list of `{"from": page, "to": page}` pairs says it exactly. Each page is `{"kind": "objectNumber", "objectNumber": 2}`, with the `pageObjectNumber` of a ``PageRef``: the bundle's own page in `from`, this document's in `to` |
| `attribution` | `"restore"` (default) keeps `createdBy`, `createdAt` and assignments regardless of your group rights. Your user ID goes in `importedBy` when available. `"stamp"` credits you, keeps unassigned fields unassigned and throws ``PDFError/Code/permissionDenied`` if you may not set an assignment |
| `values` | `false` omits current values and button pictures. Default `true` |
| `history` | `false` keeps the import out of undo |
| `opId` | A name for the import, 1 to 255 visible ASCII characters. Value import has no such option |

The result's `fields` lists new fields in bundle order. The importer builds missing parents
such as `billing` from names like `billing.name`. It doesn't restore the parent's own settings.
A missing page mapping throws ``PDFError/Code/invalidInput``. Map even pages that a button only
jumps to. A repeated field brings every page it appears on.

An import refused before it commits sends no `.fieldCreated`. A committed import sends one per
new field. Their `originJson` shares a `transaction` with the `opId` as `id` and the field count
as `count`. Update your screen once per transaction. After cancellation or a lost result, refresh
and check for new fields before retrying.

Undo removes imported fields that still match the import, including their entries in the
calculation order. A field changed since can stay. Watch ``HistoryCapability/events`` for
`.undoFailed` or the `skipped` count on `.undone`. Redo can restore fields with the same refs
without a creation event. After either operation settles, call ``FormCapability/refresh()``
and check `status()` before reading the form.

What can't come along is left out and listed in `droppedJson`, and the rest is imported:

| `reason` | What was left out |
|---|---|
| `name-conflict` | A field whose name the document already has. Importing twice adds nothing |
| `script-not-allowed` | A script, a submit action or a link, without `doc.forms.script` |
| `unsupported-action` | An action the engine couldn't read completely or can't write |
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

Don't pass a bundle to ``FormCapability/importValues(_:)``. It treats the top-level keys as
field names and can write to matching fields.

### Check the size and contents

The default limits are 10,000 fields and boxes combined, 2,000 pages and 2,000 pictures.
The JSON for pages, fields, boxes and calculation order can reach 16 MiB without pictures.
Each picture can reach 50 MiB, but that JSON and all picture bytes together must also fit
in 50 MiB. A large form can reach the JSON limit first. Swift offers no limit setting.
Export smaller sets of fields with `export(_:)` and check the calculation order across batches.

Malformed JSON can throw ``PDFError/Code/invalidState``. For a parsed bundle the engine checks
the format, version and required lists before the size limits and individual rows. A wrong
format, an unsupported version or an exceeded limit throws ``PDFError/Code/invalidInput``.
For a size error, the message names the limit.

| Member | What it holds |
|---|---|
| `format`, `version` | `"embedpdf/form"` and `1` |
| `pages` | Each page's ref, position and size |
| `fields`, `widgets` | Fields in form order with their settings and values, then boxes in field order |
| `calculationOrder` | The refs of the fields that calculate, in order |
| `resources` | Only button pictures, each a one-page PDF, stored once however many boxes show it |

To check a round trip, import onto a copy of the same pages and export the new fields again.
Match fields by name, account for changed refs and attribution, and compare settings, boxes,
values, pictures and calculation order. Investigate differences even when `droppedJson` is empty.

When you import an older version 1 bundle, the importer fills in missing settings.

| Missing | Filled in with |
|---|---|
| A field's purpose, placeholder or lock | None |
| The format of a text field or dropdown | What its format scripts say, or none |
| Who a field is for | Its group if it has one, or else unassigned |
| A push button's layout | The caption alone |

Keep the PDF beside the bundle. A future release may stop reading version 1. Don't add members of your own
to the bundle or its `pages`, `fields` or `widgets` rows. Unknown keys there throw `invalid-input`.
Wrap the bundle in an object of yours.

### Permissions

| Call | Needs |
|---|---|
| ``FormCapability/exportValues()`` | `doc.forms.read` |
| ``FormCapability/importValues(_:)``, ``FormCapability/reset(_:)``, ``FormCapability/prefill()`` | `doc.forms.fill`, or `fields:fill` for a group |
| ``FormCapability/export(_:)`` | `doc.forms.read` and `doc.download` |
| ``FormCapability/import(_:optionsJSON:)`` | `doc.forms.modify`, `doc.forms.import` to restore who created the fields, `doc.forms.script` to keep scripts. With `"attribution": "stamp"`, `fields:set-group` for the groups of its fields, and `fields:set-group:all` for an `.anyone` field |

A viewer without a scope has them all, unless the PDF's own flags forbid filling in or changing its
form (<doc:Permissions>).

## A form-filling kiosk

> Warning: Stop input before you collect the answers. Anything typed during the send is
> missing from that submission and can disappear when the next visitor starts. Keep the
> form and the exact submission until your server confirms receipt.

Use a known blank registration form with ordinary text fields. Supply their full names in
`names`. This kiosk gives each visitor a fresh reader with `.forms` alone, without search,
page text selection, links or tools. The scope leaves out design, annotation edits and
download. Use large controls for touch.

@Snippet(path: "EmbedPDF/Snippets/FormData/FormKiosk")

Review disables the reader before `commitDrafts()` and keeps it disabled through submission.
That call doesn't throw. A refused draft can disappear when its page unloads, and a later write
can clear the last error. The view records problems and shows every stored answer, including
blanks, for the visitor to check. Edit returns to the same form. For a form that needs the exact
original text even after a refusal, keep drafts in your own controls (<doc:FormsAndSignatures>).
The kiosk also sets `fillable` to `FormFillable.none` for transmission. If sending throws, it
restores `.all` but keeps the reader disabled while the receipt is uncertain.

Have `submit` return only after the server confirms receipt. A lost reply can follow a successful
send. Have the server recognize the same ID and answer without filing twice. Until you know the
outcome, retry only the same ID and answers. Keep the view alive for that visitor and pause the
idle timer while sending. To survive app termination, store the pending request securely before
sending it.

Clear compares exported answers with the original, so a draft alone doesn't turn it on.
Review the answers before confirming discard. Clear and Start each open a fresh copy.
This costs another open but resets the page and zoom too. Next looks for an empty text box.
A `false` result can mean they're all answered or no control can take focus. Use Missing
to scroll to a box. In a mixed form that also reaches choices and checkboxes that can't
take the cursor. The question follows text focus.

Don't use this values-only kiosk for image fields or signatures. A tap requests a mark from your
app (<doc:Signatures>), and JSON leaves pictures out. For “Yes” and “No” use a radio group,
as described above. Use Guided Access or managed single-app mode to keep people in the app.
When someone walks away, shield the screen and resolve any unsent answers before starting a new
visitor.
