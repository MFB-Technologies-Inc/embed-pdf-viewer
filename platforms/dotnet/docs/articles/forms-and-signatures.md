# Forms and signatures

The `Form` plugin reads and fills a document's form fields, and `Signature` signs and validates
its signature fields. `Form` needs `Interaction`, and `Signature` needs both:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/FormsAndSignatures.cs#options)]

The rest of the examples take `viewer`, a viewer started with those options, and `document`, an
open <xref:EmbedPDF.DocumentInfo>.

## Fill a form

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/FormsAndSignatures.cs#fill)]

A <xref:EmbedPDF.FormFieldRef> names a field by its fully qualified name, the dotted path a form
designer gave it, or by its object number. The field names here, `applicant.name`, `agree` and
`country`, are examples. List the fields of your own document with `GetFieldsAsync` to find its
names.

The fields load in the background after the document opens. Until they have, the list is empty and
`GetSnapshotAsync` returns `null`, so wait for `RefreshAsync` first. The rest of the form examples
take `form`, the <xref:EmbedPDF.FormCapability> from above.

An empty list can also mean that the scope may not read the form, or that the file couldn't be read, so look at
the status. This is also how to list some of the fields only, and to find the field under a click when your app
keeps no control on it. Here `clicked` is a point on the `page`:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/FormControls.cs#reading)]

Keep the `FieldRef` a field comes with, not its name: an <xref:EmbedPDF.FormFieldRef.ObjectNumber> still finds the
field after a rename. For a name the form doesn't have, `GetFieldAsync` returns `null`, while setting, changing or
deleting the field throws `not-found`.

### Values for each kind of field

The value you set depends on the field's `Family`, and what it holds is in its `Detail`:

| `Family` | Set it with <xref:EmbedPDF.FormValueInput> | Read it from <xref:EmbedPDF.FormFieldDetail> |
|---|---|---|
| `Text` | `Value` | `Value`, `DefaultValue`, with `MaxLength`, `Multiline`, `Password`, `Comb` |
| `Checkbox` | `Checked`, or `Value` with the export value of one box. `Checked(true)` always ticks the first box | `Checked`, `ExportValue`. When its boxes have different export values, `Toggle.Checked` on each of the field's `Widgets` says which one is on |
| `Radio` | `Value`, the export value of one button | `Value`, which is `Off` when none is chosen. With `RadiosInUnison`, every button with that export value is on |
| `Combobox` | `Value`, one option's value | `Value`, `DefaultValue`, `Options`, `Edit` |
| `Listbox` | `SelectedValues`, more than one only with `MultiSelect` | `SelectedValues`, in the order of the options, `Options`, `MultiSelect` |
| `Pushbutton` | A picture, if it's an [image field](#image-fields) | `HasImage`, `TakesImage` |
| `Signature` | [Sign it](#sign) | `Signed` |
| `Unknown` | Nothing sets it | `RawValue`. The viewer doesn't know this kind |

An option has a label for people and a value the field holds. Set the value, `NZ`, and not the
label, `New Zealand`. Each option's `Selected` says whether it's chosen. A list's default and the
option in its top row are in `FieldsJson` only, as `defaultValue` and `topIndex`. A drop-down whose
`Edit` is true also takes text that isn't an option. Anything else, or the wrong kind of input for
the field, throws `invalid-input`.

To clear a field, set `Value(null)`, `Checked(false)` or an empty `SelectedValues`. A radio group
can refuse to be cleared (`NoToggleToOff`).

`SetValuesAsync` sets several fields as one change and one undo step:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/FormsAndSignatures.cs#batch)]

### What a set does

`SetValueAsync` answers with a status: `Applied`, `Unchanged` when the field already held the
value, or `Rejected` when the form's own script or date format refused it. A field that doesn't
exist, or that a signature locked, throws <xref:EmbedPDF.PdfException>.

Text past `MaxLength` is cut to fit. `ReadOnly` on a field stops the person, not your code.
`SetValuesAsync` and `ImportValuesAsync` skip the scripts that check each value, and calculations
run once at the end, so check the result with
[`ValidateValuesAsync`](#check-the-form).

`SetValuesAsync` puts every entry it can't set in `Failed`. `ImportValuesAsync` tells two cases apart:
`Skipped` has the names the form doesn't have, values of the wrong type and fields this person may not fill in,
locked ones too, and `Failed` has the values a field refuses, such as an option it doesn't have.

Calculated totals, number formats and custom checks are JavaScript in the PDF. They run only when
you [turn on document JavaScript](actions.md#run-document-javascript). Without it, dates and times
are still checked against their pattern, but loosely: `99` and `junk` pass for `yyyy-mm-dd`, so
parse the date yourself before you use it. Everything else is accepted, and totals keep the value
they had when the file was saved.

### More about a field

<xref:EmbedPDF.FormField> also carries `Placeholder`, `Purpose`, `Format`, `Assignment`,
`NoExport`, `AlternateName` (the tooltip) and `LockedBy`, the signature that locked it. For a date
picker, read the pattern from `Format` and write the date as text in that pattern.
[Dates and times](designing-forms.md#dates-and-times) has the code, because a .NET format string
means something else by `mm`. Who created the field and when is in
`FieldsJson` only, as `createdBy` and `createdAt`. Who set its value, and when, is recorded nowhere: if you need
that, log it yourself on [`ValueChanged`](#save-answers-as-they-change).

One field can show in several places. Each is a widget, with a page and a position. Here `name` is
a <xref:EmbedPDF.FormFieldRef>:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/FormsAndSignatures.cs#widgets)]

### A field that reads but won't change

A few PDFs store a field inside another object, with no object number of its own. It has a value to
read, and its `FieldRef` is an <xref:EmbedPDF.FormFieldRef.Fqn>, its full name. `GetFillItemsAsync`
leaves it out, though `CanFillAsync` can still say `true`. Setting or changing it throws `not-found`,
and [repairing](designing-forms.md#repair-a-broken-form) the form can't fix it.

It also takes other fields down with it. `SetValuesAsync` and `ImportValuesAsync` don't throw, but
they change nothing and list every entry in `Failed`. `ResetAsync` without a list throws
`invalid-input`. So pass the other fields only: those whose `FieldRef` is a
<xref:EmbedPDF.FormFieldRef.ObjectNumber>.

### Image fields

An image field is a push button whose `TakesImage` is true. It takes the bytes of a picture, such
as a photo or drawn initials:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/FormsAndSignatures.cs#picture)]

## Check the form

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/FormsAndSignatures.cs#check)]

`Missing` has the required fields that are still empty, in page order. `Invalid` has the values the
form's own rules refuse, with the rule's message if it has one. Both cover only the fields this
person's scope lets them fill in. A required field that's `ReadOnly`, or that `Fillable` leaves out,
can still be in `Missing`, though the person can't fill it in. `Invalid` leaves out the date of
signing. Nothing is written. `ValidateAsync` checks the required fields only.

A field counts as filled in when it holds any text, a ticked box, a chosen option or a picture. A signature field
does once it's signed or has a mark drawn in it.

`ValidateValuesAsync` shows no alert, calculates nothing and raises no event. It also checks the values that came
with the file, and those set while `Validation` was `None`. It waits for values that are still being written, while
`ValidateAsync` answers from the fields as they show now. The scripts run in an engine of their own, so a
variable that a script kept earlier isn't there. When the form can't be read, or a script can't run to its end,
the call throws. That says nothing about whether the form is valid.

`FocusAsync` puts the cursor in the control you [attached](#move-between-fields) to the field. With
the `Stage` plugin installed, it first brings the field into view, answers `true`, and waits up to
2 seconds for a control that isn't attached yet. Without `Stage`, a field with no attached control
answers `false`.

## Draw your own controls

The .NET packages have no form layer, so your app draws the controls. `GetFillItemsAsync` lists
what to put on a page. Here `page` is a <xref:EmbedPDF.PageRef>:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/FormsAndSignatures.cs#controls)]

Place each control at `Bounds`, converted from page points as in
[Coordinates](concepts.md#coordinates). For a turned field, lay the control out in `Frame` and turn
it by `Rotation` degrees clockwise about the middle of `Frame`. Take no input when `Disabled` is
true. `Checked` on a check box is the whole field's: for one with several export values, read the
field's `Widgets` instead. `Yours` says the field is this person's to fill in now: only then show
`Placeholder` and the tint in `Accent`. `LookJson` has the field's saved border, background and
font.

| `FormFillControl` | Holds | What to know |
|---|---|---|
| `Text` | `Value`, `MaxLength`, `Multiline`, `Password`, `Comb` | Your text box has to keep to these. `Comb` is one character in each of `MaxLength` cells |
| `Toggle` | `Radio`, `Checked`, `ExportValue`, `InGroup` | A check box, or a radio button when `Radio` is true |
| `Choice` | `Options`, with `Selected` on each, and `List` | A drop-down, or a list when `List` is true |
| `Image` | `HasImage` | An [image field](#image-fields) |
| `Signature` | `Signed` | Your button to sign with, while it's `false` |
| `Button` | Nothing to fill in | Also a push button that only shows a picture, such as a logo |

The rest of a <xref:EmbedPDF.FormFillItem>:

| Member | What it's for |
|---|---|
| `FieldRef`, `AnnotationRef` | The first is what `SetValueAsync` takes, the second what the calls for focus, actions and anchors take |
| `CanFill` | The scope and the signatures let this person, and your code, fill it in, whatever `Fillable` and `ReadOnly` say. For a signature field, ask `CanFillAsync` or `CanSignAsync` of the `Signature` plugin instead |
| `Yours` | `CanFill`, and the field isn't read-only or signed, and `Fillable` includes it |
| `GroupId`, `Assignment` | [Whose field it is](designing-forms.md#say-who-fills-in-what) |
| `Purpose` | [What it's for](designing-forms.md#what-a-field-is-for), to offer the person's own name or email address |
| `Format` | A date or time format, on text boxes and drop-downs only: show a picker |

The rendered page already shows the saved values, so cover them or remove your control when it
isn't in use.

Scale more than the box: multiply the font size and the line widths of `LookJson` by the zoom too, or the text in
your control won't match the page.

Read the items again after a value, a field, the groups or a setting changed, after an undo and after a change of
tool. <xref:EmbedPDF.PdfViewer.ObserveStateRevisions*> covers all of these, and a scroll or a zoom of the
`Stage` as well.

### One control from start to finish

This text box works in any UI toolkit, once you've written the five methods of `ITextBox` for it. It needs the
`Stage` plugin for its place on screen:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/FormControls.cs#text-control)]

Turned fields and fonts are left out, to keep it short.

### Put something beside a field

`GetWidgetAnchorAsync` gives the page and the box of one widget, for a picker, a menu or a card
beside it. It's `null` for a widget that shows nowhere, and it follows a widget that was moved in
design mode. A field in several places needs one for each entry of `GetWidgetsAsync`. Unlike a
control in the field's box, a tag or a picker usually keeps its size when the page is zoomed.

This opens your calendar at the date field with the cursor. `DateText` is in [Dates and
times](designing-forms.md#dates-and-times):

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/FormControls.cs#calendar)]

Don't let the calendar take the cursor, because the field then loses it and the calendar closes. When a day is
picked, drop what was typed in your text box, or the box writes it over the date when it loses the cursor.

A "Sign here" tag stands beside the next required field that's still empty:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/FormControls.cs#next-tag)]

To mark every such field on a page instead, take the fill items with `Yours`, `Required` and `Empty` and put a tag
at their `Bounds`. In the same way, `GroupId` gives you the signer's name for a tag, and `Empty` a check mark on
a finished field.

### Screen readers

Narrator and other screen readers know only what your controls tell them. The rendered page is a
picture to them. Pass on these members of <xref:EmbedPDF.FormFillItem>:

| Member | What it says | In WPF | In WinUI and .NET MAUI |
|---|---|---|---|
| `Label` | The field's `AlternateName`, or its full name without one. A radio button's adds its option, and a field of a named group, or one anyone may fill in, adds who it's for | `AutomationProperties.Name` | `AutomationProperties.Name`; `SemanticProperties.Description` |
| `Hint` | A sentence about the field, in the viewer's language. Only a `date-signed` field this person may fill in has one, and it's `null` for the rest | `AutomationProperties.HelpText` | `AutomationProperties.HelpText`; `SemanticProperties.Hint` |
| `Toggle.InGroup` | "2 of 3" for a radio button, from its `Position` and `Size` | `AutomationProperties.PositionInSet` and `SizeOfSet` | `AutomationProperties.PositionInSet` and `SizeOfSet`; MAUI has no member for it, so put it in the hint |
| `Required` | The field has to be filled in | `AutomationProperties.IsRequiredForForm` | `AutomationProperties.IsRequiredForForm`; MAUI has no member for it, so put it in the hint |

`Placeholder` and the tint aren't enough: the first is gone once people type, and the second is only
a color. A label can only be as good as the form. Where `Label` reads like `applicant.addr_2`, set an
[`AlternateName`](designing-forms.md#change-a-field) in the design.

### Move between fields

The form knows the tab order, and your controls take the cursor. Attach a target to each control's
widget. This one hands the call to the UI thread:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/FormsAndSignatures.cs#focus-target)]

Here `item` is one of the items above and `target` a `FocusTarget` for its control:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/FormsAndSignatures.cs#focus)]

`NotifyWidgetEventAsync` tells the form where the cursor is, which `GetFocusedFieldAsync` and
`FocusNextAsync` start from. `FocusNextAsync` answers `false` when there's no field to go to or,
without `Stage`, when the next field has no control attached. It doesn't skip that field, so attach
a target to each one. For a field Tab should pass over, attach one whose `TakesCursor` returns
`false`.

The order is page by page, and on each page the one its `/Tabs` entry in the PDF names:

| `/Tabs` | Order on the page |
|---|---|
| None, `A`, `W` or a value it doesn't know | As the page lists its fields, which is usually the order they were added |
| `R` | Rows from the top, each from left to right |
| `C` | Columns from the left, each from top to bottom |
| `S` | The document's tags, then the fields without a tag as the page lists them |

Rows and columns are those of the page before its rotation. Fields this person can't fill in are
passed over, and a radio group is one stop on each page. The viewer has no call that reads or changes
`/Tabs`. For an order of your own, call `FocusAsync` with the field you want next.

`MoveInGroupAsync` is for the arrow keys in a radio group. It moves to the next button, selects it
and runs its click action, so don't do either again yourself. Without `Stage` it answers `false`
when that button has no control attached.

For a click on a check box or a radio button, set the value yourself with `SetValueAsync`: a
`Checked` for a check box, and a `Value` with the button's export value for a radio button. Then, as
for any button, call `ActivateAsync`, which runs the widget's click action and never changes the
value by itself. Actions need the [`Actions` plugin](actions.md); without it the call does nothing.
A widget can also have actions for the press and the release, which `ActivateAsync` doesn't run.
Send those with `NotifyWidgetEventAsync` as `MouseDown` and `MouseUp`, and the pointer entering and
leaving the widget as `CursorEnter` and `CursorExit`.

### Settings

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/FormsAndSignatures.cs#settings)]

| <xref:EmbedPDF.FormSettings> | Default | What it does |
|---|---|---|
| `Validation` | `Scripts` | `None` accepts any value as it's set, dates included. `ValidateValuesAsync` and `FinishAsync` still check |
| `Fillable` | `All` | The kinds people may fill in; `None` makes the form read-only to them |
| `Fields.Tint` | 0.16 | How strongly a field that's yours is tinted; 0 turns it off |
| `Fields.TintColor` | none | The tint of a field in no group |
| `Fields.AnyoneTintColor` | `#0891b2` | The tint of a field anyone may fill in |
| `Fields.Placeholder` | `rgb(31 42 68 / 0.55)` | The color of placeholder text |
| `Fields.Required` | none | The edge of a required field that's still empty |

`Fields.Border`, `Fields.Background`, `Fields.Color` and `Focus.Color` style the controls too. None
of these colors is saved in the PDF: they're for the controls you draw.

<xref:EmbedPDF.FormConfig> takes only `Validation`. Set the others with `UpdateSettingsAsync` once a document is
open; they hold for every document of the viewer. No event reports the change, so read the fill items again
yourself. Until then your controls keep the old tint and still take input.

## Fill in what you know

A form can mark what a field is for, such as a name or the date of signing
([Purpose](designing-forms.md#what-a-field-is-for)). `PrefillAsync` fills in the empty ones:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/FormsAndSignatures.cs#prefill)]

It writes the `DisplayName` of the viewer's <xref:EmbedPDF.PdfViewerOptions.Identity> into `name`
fields and today's date into `date-signed` fields. <xref:EmbedPDF.SyncIdentity> has no email
address, organization or job title, so set those fields yourself with `SetValuesAsync`. `Skipped`
says why a field was left alone: it was filled, there was no value for it, or it's for anyone.

## Export and import values

Here `form` is the <xref:EmbedPDF.FormCapability> from above:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/FormsAndSignatures.cs#values)]

`ExportValuesAsync` writes every exportable value as JSON, and `ImportValuesAsync` takes the same
JSON back, so you can keep a user's answers apart from the PDF and fill a fresh copy later.
`ResetAsync` returns every field in this person's scope to its default, or only the fields you name.
It returns the fields it reset. With JavaScript on, an empty list can mean that [the scripts failed
and every answer is still there](actions.md#run-document-javascript). It clears `ReadOnly` fields
and the ones `Fillable` leaves out too, so name the fields when your app filled some in itself.
Another signer's fields and locked ones keep their values, and naming one throws
`permission-denied`. You set the default of a text field or a drop-down with `DefaultValue` in a
<xref:EmbedPDF.FormFieldPatch>, and of a list with the JSON `{"defaultValue":["b"]}` in
`UpdateAsync`. A check box or a radio group can't be given one. The reset skips image fields and
signature fields, even when you name them, so a photo or a drawn signature stays. Clear a picture
with `SetFieldImageAsync(field, null)`, and a drawn mark with
<xref:EmbedPDF.SignatureCapability.ClearFieldAsync*>.

The JSON is an object of values by field name. An import is one undo step. A name the document
doesn't have, or a field that doesn't take the value, is skipped or failed, and the rest go in. Both
lists are in the <xref:EmbedPDF.FormBatchResult>. Signatures and push buttons are left out of the
export. So is a drop-down or a list with nothing chosen, so a choice the person cleared comes back
as the template's when you import into a fresh copy: clear the ones missing from the JSON yourself.
The same goes for a text field that holds no value, because it was never filled in or was reset with
no default. Fields marked `NoExport` are in it: that mark only keeps a field out of the PDF's own
submit actions. A check box is only `true` or `false` in the JSON, so when its boxes have different
export values, an import ticks the first one: put the export value in the JSON yourself, such as
`"c": "two"`. What people type in a password field is in it as plain text, so keep the JSON as safe
as the PDF. FDF and XFDF aren't supported. To move the fields themselves to another document, see
[Move a design between documents](designing-forms.md#move-a-design-between-documents).

## Save answers as they change

Here `save` stores the JSON wherever you keep it:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/FormsAndSignatures.cs#autosave)]

| <xref:EmbedPDF.FormEvent> | When |
|---|---|
| `ValueChanged` | A field's value was set, even to the value it had. Don't set a value from this event without comparing first |
| `ValidationRejected` | The form refused a value. `Messages` says why, but it's empty when a script of the document refused: that text goes to [your UI handler's](actions.md#handle-web-links-alerts-and-printing) `Alert`, and `ValidateValuesAsync` returns it |
| `FocusChanged` | The cursor moved to another field, or out of the fields |
| `Resynced` | The whole form was read again |
| `FieldCreated`, `FieldUpdated`, `FieldDeleted` | The [design](designing-forms.md) changed. `FieldUpdated` also comes when a picture is put in an image field or taken out, or `SetValueAsync` sets a value in a field with a date or time format |

The JSON holds no pictures. If your form has image fields, save the PDF as well, which needs
`doc.download` in the scope.

## Limit what people can do

Reading needs `doc.forms.read`, filling in needs `doc.forms.fill`, and changing the fields needs
`doc.forms.modify`. A kiosk that only fills in forms opens its documents like this:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/FormsAndSignatures.cs#fill-only)]

Ask with `CanReadAsync`, `CanFillAsync` for one field, and `CanDesignAsync`. A person can also be
limited to [their own group's fields](permissions.md#let-each-signer-fill-in-their-own-fields).
Between two people, close the document and open a fresh copy. `ResetAsync` isn't enough: it leaves
photos and drawn signatures in place.

This class puts the pieces together. `send` hands the answers to your server:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/FormsAndSignatures.cs#kiosk)]

Call `StartAsync` for each new person, and also when nobody has touched the form for a while: a
visitor who walks away leaves their answers on the screen. Set the text of a control on its field
before `SubmitAsync`, or the answer isn't sent. Disable your button and stop your idle timer while
`SubmitAsync` runs, so that neither touches the form of the next person. Draw `Missing` and
`Invalid` next to the fields too, because without `Stage` `FocusAsync` only reaches a field with a
control attached.

The JSON has no pictures. If the form has image fields, call `SaveAsync` in `SubmitAsync` where the
answers are sent, because the document is closed when it returns. Add `doc.download` to the scope too:
without it the save throws `permission-denied`.

Signing can lock fields. `CanFillAsync` is `false` for a locked one, writing to it throws
`permission-denied`, and `LockedBy` says which signature did it.

`FormSnapshot.FormKind` is `Xfa` for an XFA form. The viewer never runs XFA: if the file also has
regular fields, those work, and if it doesn't, there's nothing to fill in. A field whose
`Recovered` is true was missing from the form's own list. It fills in like the others, unless it's
[stored inside another object](#a-field-that-reads-but-wont-change), and
[repairing](designing-forms.md#repair-a-broken-form) fixes the file for other apps.

## Sign

Here `pfxPath` is a PKCS #12 file holding a certificate and its private key, `pfxPassword` its
password, and `artwork` the picture the field shows, as a PNG, a JPEG or a one-page PDF:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/SignatureWorkflows.cs#sign)]

Leave `Mark` out and the field keeps what it shows, which may be nothing.

The signer holds the private key. Pass one to `SignAsync`, or set one for every document with
<xref:EmbedPDF.PdfViewer.SetSigner*>. <xref:EmbedPDF.X509CertificateSigner> signs with a certificate
you load. For a key in a hardware token or a remote service, implement
<xref:EmbedPDF.ISignatureSigner>: its `SignAsync` runs on the thread pool, so it may take its time.

When the signer throws, `SignAsync` fails with a <xref:EmbedPDF.PdfException> that has the signer's
message, and leaves nothing pending.

> [!IMPORTANT]
> Save a signed document with `SaveMode.Incremental`. An incremental save appends after the signed
> bytes. Each signature still needs to pass validation, including any limits on later changes.
> A signed document refuses `SaveMode.Rewrite` with `permission-denied`.

[Signature workflows](signature-workflows.md) has the rest: creating a signature field, drawing a
mark without a certificate, certifying, several signers in order, keys in a remote service,
timestamps, and what each error means.

## Validate

Here `signatures` is the <xref:EmbedPDF.SignatureCapability> from above, and `trustedPem` the PEM
text of the certificates you trust:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/FormsAndSignatures.cs#validate)]

Each verdict reports the document's integrity since signing and the signer's trust separately,
and sums them up in `Summary`.

> [!NOTE]
> Without trust anchors, a good signature tops out at `SignatureSummary.ValidUntrusted`: the bytes
> are intact, but the viewer can't tell who signed them. Set anchors with
> <xref:EmbedPDF.PdfViewer.SetTrust*>, or implement <xref:EmbedPDF.ISignatureTrust> to answer
> from your own store. The operating system's certificate store isn't used: a certificate that Windows
> or macOS trusts reads `Untrusted` until you pass it to `SetTrust`.

### List the signatures

`GetSignaturesAsync` lists the signature fields without checking anything. Each
<xref:EmbedPDF.SignatureInfo> has `Signed`, `FieldName`, `Kind` (a signature or a document
timestamp), `DocMdp` (the level, when it certifies the document), `Widget` with its page, and in
`Signer` what the file claims about the signer. `GetSignatureAsync` returns one of them, signed or
not. There's no verdict in it, so a panel matches the two lists by `Field`:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/SignaturePanel.cs#panel)]

Call it again on <xref:EmbedPDF.PdfViewer.ObserveStateRevisions*>. `SignatureEvent.Validated` alone isn't enough,
because no event says that a check started. For a row that was clicked, scroll to the signature with the `Stage`
plugin:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/SignaturePanel.cs#reveal)]

### Read a verdict

The summary is one word, and a person needs more than that. This sample says who signed, whether
that holds, and when:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/SignatureWorkflows.cs#read-verdicts)]

| `Summary` | What it means |
|---|---|
| `Valid` | The signed bytes are intact, nothing changed that the signature forbids, and you trust the signer. |
| `ValidUntrusted` | The same, but the signer isn't one you trust (`Trust` is `Untrusted`) or couldn't be checked (`Unknown`). |
| `Invalid` | There is proof against it: changed bytes, a forbidden change, or a withdrawn certificate. |
| `Indeterminate` | Something needed for the check can't be read. |

The parts of a verdict say how it got there:

| Part | What it answers | Values |
|---|---|---|
| `Integrity` | Are the signed bytes unchanged? | `Valid`, `Invalid`, or `Indeterminate` when they can't be read |
| `Cryptography` | Does the signature match its own certificate? | `Valid`, `Invalid`, or `Unsupported` for an algorithm the viewer can't check, which isn't a broken signature |
| `Modifications` | What was changed after signing? `Verdict`, `Detail` and `LaterRevisions` are the answer of [`AnalyzeChangesAsync`](#see-what-changed-after-signing), so you don't need that call for each signature | `Unchanged`, `Permitted`, `Forbidden`, `Indeterminate` |
| `Trust` | Does the signer lead to a certificate you trust? | `Trusted`, `Untrusted`, or `Unknown` when nobody could say. [`TrustProblem`](#why-a-signer-isnt-trusted) has the reason |
| `Revocation` | Was a certificate withdrawn? | `Good`, `Revoked`, `Unknown` |

> [!IMPORTANT]
> `Signature.Signer.Name` is what the file claims, and anyone can write any name there. `SignerName`
> comes from the certificate, but anyone can make a certificate too. Say "signed by" only when the
> signature is valid. Even then, two people can have certificates with the same name: to know that
> it was the person you expect, [compare the
> certificate](signature-workflows.md#check-that-everyone-signed).

`SignerName` is the certificate's common name, or its organization without one, and can be `null`.
When the file claims another name, or `SignerName` is `null`, show the claim on a line of its own as
"Name stated in the file". The two differ in an ordinary case: a signing service seals with its own
certificate for the person the file names. `GetVerdictsAsync` returns `null` until the first check
is done, and a name you show before then is only the file's claim too.

For the organization, country or email address in the certificate, read `Path[0]` with .NET's own
classes. `Path` is `null` unless you trust the signer, but a trusted path doesn't make the signature
good: a changed file still has one. So check that `Summary` is `Valid` first. The sample also skips
document timestamps, whose path is the timestamp authority's:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/SignatureWorkflows.cs#who-signed)]

An authority checks what it puts there, so these are only as good as the authority you trust.

By default `ValidateAsync` counts unsaved changes. `Summary` is then what a save would write,
`PersistedSummary` what the opened file says, and `InvalidationPredicted` means that saving breaks
the signature. Pass a <xref:EmbedPDF.SignatureValidateRequest> with `Until` set to `Persisted` to
check the opened file alone.

A signature with a trusted timestamp is judged at that time, so it stays valid after the signer's
certificate expires. Without one it is judged now. `ValidationTime` says which it was, and
`SignatureRequestedTime.Now` in the request forces the present. A broken timestamp never makes the
signature itself invalid: only the time is the signer's word again.

`Revocation` says whether a certificate was withdrawn, and `Unknown` leaves the summary as it was.
Show "not revoked" only when it is `Good` and `RevocationAnswered` is `true`, because a certificate
that needs no answer reads `Good` too. Some certificates say that they can't be withdrawn, such as
the ones a signing service issues for a few minutes ("validity assured, short term", or `noRevAvail`
with no address to ask). The viewer asks nobody about those, and `LongTerm` needs no answer for
them. The answers come from the file, and each speaks only for its own time, until its next update. So a signature
judged as of now, because it has no trusted timestamp or you asked for `SignatureRequestedTime.Now`, reads
`Unknown` once the stored answer has run out. To fetch missing ones, set
`SignatureConfig.ValidationRevocation`, a [transport](signature-workflows.md#timestamp-signatures)
and [trust](#trust-from-your-own-server): without trusted certificates nothing is asked. The cost is
privacy: each check, also the one when a document opens, then tells the issuer that someone is
looking at that signature.

`LongTerm` says whether the file alone is enough to check the signature
[years from now](signature-workflows.md#keep-a-signature-checkable-for-years), and `Missing` what
stands in the way.

### Keep the verdicts current

The viewer checks signatures when a document opens and after each change. `GetVerdictsAsync` and
`GetDocumentVerdictAsync` return the last results. The document verdict is the one line to show for
the whole file, and `null` when nothing is signed. It's the worst of the signatures made so far, so
it can be valid while [fields are still
unsigned](signature-workflows.md#check-that-everyone-signed). Here `stop` ends the loop:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/SignatureWorkflows.cs#document-line)]

While `HasPendingVerdictsAsync` is `true` the held verdicts are out of date, so show "checking"
instead. `HasValidationFailedAsync` is `true` when a check broke off with no verdicts to show: offer
`ValidateAsync` again. The stream also has `Signed`, `Filled`, `Cleared` and `ProtectionChanged`.

### See what changed after signing

As with the form, the signatures load in the background, so the sample waits for them first:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/SignatureWorkflows.cs#what-changed)]

`Unchanged` and `Permitted` keep the signature valid, `Forbidden` breaks it, and `Indeterminate`
means the file can't be read well enough to tell. `ReadRevisionAsync` needs the `doc.download`
permission, and its bytes open like any other PDF, for an audit trail or a "view signed version"
button. The raw CMS bytes and the digest of a signature aren't exposed.

## Trust from your own server

The EU trusted lists and Adobe's AATL are signed XML and PDF files that change every few weeks. The
.NET viewer doesn't read them itself. Read them on your server, for example with
`readEuTrustedLists` from `@embedpdf/core-trust-lists/eu` and `readAdobeTrustList` from
`@embedpdf/core-trust-lists/adobe`, and send the app the certificates they list. Then hand those
certificates to the viewer as trusted certificates, each named for the list it came from:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/SignatureWorkflows.cs#trust-from-server)]

Here `ourRoots` is a list of DER certificates the app ships, and `fromServer` the entries your
server sent, each with its `Der`, `ServiceName` and `Uses`. A verdict names the source that vouched
in `TrustedThrough`, and lists the sources that couldn't answer in `TrustGaps`. When the list must
be asked per signature, implement <xref:EmbedPDF.ISignatureTrustProvider> instead: its
`TrustAnchorsAsync` runs on the thread pool for each signature and timestamp checked, and a throw
shows up as a gap rather than a failed check.

Your server decides which entries to send. From an EU list, take the granted `CA/QC` services for
signatures or seals and give them the uses `Signatures` and `Certification`. Take the granted
`TSA/QTST` services for `Timestamps`. An entry you sent stays trusted until you call `SetTrust`
again, so a service that was withdrawn since still counts: fetch daily, and stop trusting a list
past its own next-update date.

`TrustedCertificates` takes no dates, and that has a cost. A signature that was timestamped while its
`CA/QC` service was still granted reads `Untrusted` once you leave the service out, and so does every
signer on a list you stopped trusting. [Ask your server for each
signature](#ask-your-server-for-each-signature) to get both right.

`SetTrust` marks every open document's verdicts pending and checks its signatures again;
<xref:EmbedPDF.SignatureCapability.HasPendingVerdictsAsync*> is `true` until a
`SignatureEvent.Validated` brings the new verdicts. To limit which timestamp authorities may stamp
what this viewer signs, set a separate port with <xref:EmbedPDF.PdfViewer.SetTimestampTrust*>.

### Limit what a certificate vouches for

A <xref:EmbedPDF.SignatureTrustedCertificate> vouches for signers, certifications and timestamps
unless `Uses` says less. The signer of a certified document needs `Certification`: with `Signatures`
alone it reads `Untrusted`, with `OutsideLimits`. `Name` is what a verdict calls the source; without
it, that's the common name in the certificate, or its organization. `TrustedCertificates` throws
`invalid-input` at once for bytes that aren't a certificate, and the whole list is lost with it.
`Signers` narrows it to certain certificates. An authority that issued your company's seal issued
other companies' seals too, so trust it for yours alone:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/SignatureWorkflows.cs#trust-one-seal)]

Here `sealIssuer` is the issuing certificate and `sealCertificate` your own, both DER. List the
issuer, not the seal by itself: with nobody above it, nobody could say whether the seal was
withdrawn, and it reads `Untrusted`. A renewed seal is a new certificate, so add it when you get it.

### Ask your server for each signature

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/SignatureWorkflows.cs#trust-provider)]

Here `lookUp` calls your server. Install the class with `viewer.SetTrust(new ServerTrust(lookUp))`,
or make it one source among several with `SignatureTrustPort.FromTrust` and `Combine`. The request
carries the certificate that signed, the other certificates at hand, what is being judged (`Use`)
and the time it is judged at (`At`). The same signature can be asked about more than once in a
check, and every request of one check has the same `Check` number, so you can cache by it.

Send withdrawn services too, each with the `Periods` it was granted for. With a `CA/QC` service, a
signature that has a trusted timestamp from such a period stays trusted after the withdrawal. One
without is judged now, and reads `Untrusted`. With a `TSA/QTST` service, the timestamps themselves stop
counting when the period ends, unless a [document
timestamp](signature-workflows.md#keep-a-signature-checkable-for-years) from before that, by an
authority you still trust, covers them. A signature whose timestamp no longer counts is judged now too.

When a list is past its next-update date, leave its services out and name the list in `Missing`. A
signer that nobody else vouches for then reads `Unknown` with `SourceOutOfDate` instead of
`Untrusted`. Name only a list that could have vouched for this signer, such as the one of the country
in its issuer's name: with any gap, every signer that nobody vouches for reads `Unknown`.

Don't drop an anchor because it has expired since: `At` may lie in the past. When only part of your
data is missing, return what you have and name the rest in `Missing`, because an empty answer means
that nobody vouches for the signer.

An anchor can also require certificate `Policies`, as a list of OIDs. The certificate that signed
must name one of them. `PoliciesOn` says whether the certificates between it and the anchor must too:
they do with `Path`, the default, where "any policy" (`2.5.29.32.0`) counts for them as well, and
don't with `Signer`. The anchor's own certificate isn't checked. An empty list matches nothing, and a
signer that falls short reads `Untrusted` with `OutsideLimits`.

### Read the lists on your server

This route for a JavaScript server reads the EU lists of three countries once a day, checks who published them, and
answers which of their services could vouch for one certificate:

```js
import { trustList } from '@embedpdf/core-trust-lists';
import { readEuTrustedLists } from '@embedpdf/core-trust-lists/eu';
import { publisherFetch } from '@embedpdf/core-trust-lists/server';

let snapshot = { version: 1, lists: [], failed: [] };
let lists = trustList(snapshot);

async function refresh() {
  const next = await readEuTrustedLists({ fetch: publisherFetch(), countries: ['DE', 'EE', 'FR'] });
  if (next.failed.length > 0) console.warn(next.failed);
  // A list that didn't load this time keeps its last good copy, until its own next update.
  const kept = snapshot.lists.filter((old) => !next.lists.some(({ list }) => list === old.list));
  snapshot = { ...next, lists: [...next.lists, ...kept] };
  lists = trustList(snapshot);
}
await refresh();
setInterval(refresh, 24 * 3600 * 1000);

const bytes = (text) => new Uint8Array(Buffer.from(text, 'base64'));
const text = (der) => Buffer.from(der).toString('base64');
const plain = (anchor) => ({ ...anchor, certificate: text(anchor.certificate) });

export async function POST(request) {
  const { use, at, atKind, certificate, candidates } = await request.json();
  const answer = await lists.trustAnchors({
    use, at, atKind, check: {},
    certificate: bytes(certificate),
    candidates: candidates.map(bytes),
  });
  return Response.json({
    anchors: answer.anchors.map(plain),
    missing: answer.missing,
    candidates: answer.candidates?.map(text),
    restrictions: answer.restrictions?.map(plain),
  });
}
```

In the app, this class puts each question to that route:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/SignaturePanel.cs#server-lists)]

The route picks the granted services with the periods they were granted for, and passes on a list
that didn't load as a gap, for the signers it matters to. If you send the certificates yourself
instead, do the same: look at `failed` in the snapshot and name those lists in `Missing`, or a list
that didn't load looks like one that vouches for nobody. Without `countries` it reads every list,
about 33 MB.

Keep `@embedpdf/core-trust-lists` up to date on the server. It holds the certificates that may sign
the EU's list of lists, and an old version ends up refusing that list as not authentic. [Upstream's
guide to trusted lists](https://www.embedpdf.com/docs/engine/forms/trust-lists) has the reader's
other options.

For Adobe's lists, fetch the file and read it with
`readAdobeTrustList(bytes, { list: 'adobe/approved', engine })`. It needs an `@embedpdf/engine`
instance, because the list is a signed PDF. Pass what it returns to
`trustList(snapshot, { lists: ['adobe/approved'] })` in the same route. That applies the limits
Adobe sets, which you have to apply yourself if you send the entries another way:

- Only entries marked as a root become anchors, and only those Adobe allows for certified documents get the use
  `Certification`.
- An entry's certificate policies go in `Policies`, with `PoliciesOn` set to `Signer` when the entry says
  `nonExplicitProcessing` and to `Path` otherwise. `TrustedCertificates` takes no policies, so this needs an
  <xref:EmbedPDF.ISignatureTrustProvider>.
- The files name no next update. Stop vouching from one 30 days after Adobe signed it.
- They have no history of when an entry counted, so `Periods` can only come from the EU lists.

### Why a signer isn't trusted

`TrustProblem` is the reason as a value, and `TrustReason` the same in words for a log:

| `TrustProblem` | `Trust` | What happened |
|---|---|---|
| `NoneConfigured` | `Unknown` | No trust is set, or your <xref:EmbedPDF.ISignatureTrust>, such as an empty <xref:EmbedPDF.TrustAnchors>, gives no certificates. |
| `SourceUnavailable`, `SourceOutOfDate` | `Unknown` | Nobody vouches, and a source that might have couldn't answer. |
| `NoPath` | `Untrusted` | The certificate doesn't lead to one you trust, or an <xref:EmbedPDF.ISignatureTrustProvider> or a `TrustedCertificates` list has none. |
| `OutsideDates` | `Untrusted` | A certificate wasn't valid at the time judged. |
| `OutsideLimits` | `Untrusted` | The anchor's uses, signers, policies or periods rule it out. |
| `NotForSigning`, `NotForTimestamping` | `Untrusted` | The certificate was issued for something else, such as a web server. |
| `Other` | either | Anything else. |

Keep `Unknown` and `Untrusted` apart in your interface. The first can change once a source is back,
so say "not checked", and look in `TrustGaps` for which source failed and why.

> [!NOTE]
> Native verdicts carry no qualified status. `SignatureVerdict.Qualification` and the timestamp's
> `Qualification` are always `null` here, because no native source reads the EU lists' service
> records. A certificate from an EU list makes a signature trusted, not qualified. Ask your server
> when you need the qualified answer.

The packages have no test trust lists and no reader to try them with. To test the trusted-list path,
build the entries your server would send from [certificates you made
yourself](signature-workflows.md#test-without-a-certificate-authority), pass them to `SetTrust`, and
check that `TrustedThrough` names your list. Test the reading of the real lists on your server.
