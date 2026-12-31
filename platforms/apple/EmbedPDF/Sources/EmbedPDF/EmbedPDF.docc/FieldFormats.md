# Field formats

Find out which date or time a PDF asks for, give a delivery date a pattern, and check what
the field actually stored before you send it on.

Enable `interaction()` and `form(FormConfig())`, open the PDF and get its ``FormCapability``
as in <doc:BuildingForms>.

## Choose a control for an existing field

Read the field as in <doc:FormsAndSignatures>. Check that the form is ready and that `field(_:)`
returned a field before you label its format. Only offer a picker for a text field or a
dropdown that accepts the chosen value.

@Snippet(path: "EmbedPDF/Snippets/FieldFormats/ReadFieldFormat")

Use the pattern for a date or time picker. Keep the usual control for `.other` and formats
your app doesn't recognize. On a text field or dropdown, `nil` means there's no format action.
Other field families also return `nil`. Keep their usual controls. A text field without a format
still has to fit its length limit and pass any rules that run.

### Why a field has no picker

Neither a name ending in `_af_date` nor a keystroke script alone makes a date field.
If you expected a picker, look at `actions.format` in the field's `fieldsJson`. The script
must be one call. Surrounding whitespace and one trailing semicolon are fine.

| Format action | What you read in `format` |
|---|---|
| `AFDate_FormatEx("dd/mm/yyyy")` or `AFTime_FormatEx("HH:MM")` | `.date` or `.time` with that pattern |
| `AFDate_Format(2)` or `AFTime_Format(1)` | The corresponding standard pattern, `mm/dd/yy` or `h:MM tt` |
| Unknown number, invalid pattern, or a time alone in a date call | `.other` |
| Extra code, a following action, or another format such as currency | `.other` |

## Give a delivery date a pattern

Choose a free field name and a free spot on the page. Put a sample date in the placeholder
so people know which number comes first. Serialize edits through creation and the check.
If creation throws, you cancel it or the check fails, wait for pending edits, refresh the form
and look for `delivery` in a ready snapshot. Retry only if you confirm it's missing.

@Snippet(path: "EmbedPDF/Snippets/FieldFormats/MakeDeliveryDate")

Only text fields and dropdowns take a format. A different family, an invalid pattern or an
attempt to write `.other` throws ``PDFError/Code/invalidInput``. For a menu, use the format
control's 14 `datePatterns` and 4 `timePatterns` from ``FormCapability/fieldSettings(_:)``.

Choose a pattern the field can read back from its own display. The examples use
5 March 2026 at 14:07:09.

| Pattern | Example | What to check |
|---|---|---|
| `dd/mm/yyyy` | `05/03/2026` | `d` and `m` omit leading zeros. `yy` gives a two-digit year |
| `dmmmyy` | `5Mar26` | A month name separates the numbers. `mmmm` spells out March. Adjacent numeric parts as in `ddmmyy` fail |
| `HH:MM:ss` | `14:07:09` | Uppercase `MM` means minutes. `H` or `HH` uses a 24-hour clock |
| `h:MM tt` | `2:07 pm` | `h` or `hh` uses a 12-hour clock. Put `tt` last |
| `mmm d, yyyy HH:MM` | `Mar 5, 2026 14:07` | A date can include one time |

Use 1 to 64 characters. Month names are in English. A date needs at least one date part. Use each
of day, month and year at most once. Separate parts with spaces, slashes, hyphens, periods or
commas. Weekdays and quoted words aren't supported. A time needs an hour followed by `:MM`, then
optional `:ss` and optional `tt`. The patterns `HH.MM`, `MM` and `tt h:MM` all fail.

### Check which scripts a change will replace

Inspect both `actions.format` and `actions.keystroke` before changing a field. If you need
a custom rule, keep the original PDF and review the scripts first. A different format
replaces both actions. You can set a built-in format without `doc.forms.script`.

| Patch for ``FormCapability/update(_:_:)`` | Effect on the PDF |
|---|---|
| `FormFieldPatch(format: .date(pattern: "dd/mm/yyyy"))` | Writes `AFDate_FormatEx` and `AFDate_KeystrokeEx` with the same pattern |
| `FormFieldPatch(format: .time(pattern: "h:MM tt"))` | Writes `AFTime_FormatEx("h:MM tt")` and `AFTime_Keystroke(1)`. The number starts at 0. Add 1 for `tt` and 2 for seconds |
| `FormFieldPatch(clear: [.format])` | Removes both actions for an existing format, including `.other`. With no format, a lone keystroke script stays |

Check the returned field. Setting the same kind and pattern leaves both scripts alone, even
an older numbered call. Editing `actions.format` directly changes what `format` reads.
Editing only `actions.keystroke` can change which input passes while the pattern stays the same.

Naming `format` alongside either action in a single write throws ``PDFError/Code/invalidInput``.
So does a non-script action on `keystroke`, `validate`, `format` or `calculate`.

Undo restores the original actions together if the field and its boxes haven't changed since.
After another change, undo leaves the scripts alone if someone has changed them or if it can't
rewrite all the actions the format replaced, such as a script followed by a jump to a page.

## Check the date you wrote

Use this example when your app owns the draft. If a `FormLayer` text editor is open on this
box, use `FormLayerModel.commitText(_:for:)` instead. Otherwise the editor can write its old
draft over the date when it closes. Keep a separate copy of the draft until you've checked
the field. After `commitText`, read the field again and compare its value with the draft.

Refresh the delivery field and compare it with the field you showed when editing began. If it
has changed, show the current value alongside the draft and ask which to keep. Check that the
current field (`current`) still accepts input and uses `dd/mm/yyyy`. Serialize edits to this
document through the check and the write. They're separate calls.

@Snippet(path: "EmbedPDF/Snippets/FieldFormats/WriteDeliveryDate")

On `.checkField`, check access and reload the field. On `.rejected`, offer the draft for
correction. On `.review`, show the returned field beside the draft. A length limit can shorten
text even on an applied write. If the call throws or you cancel, keep the draft. Once pending
edits settle, refresh the same open document and check its status and field before trying again.

With the default validation, the viewer checks dates itself when JavaScript is off. With
JavaScript on, the text field's scripts decide. Both the viewer and the standard
`AFDate_KeystrokeEx` script read numbers in pattern order. For `dd/mm/yyyy`, try these inputs.

| Text | Result of the date check |
|---|---|
| `05/03/2026` or `5-3-2026` | Both mean 5 March. The second can display as `05/03/2026` while the value stays `5-3-2026` |
| `31/02/2026` | Refused. February has no 31st |
| `2026-03-05` | Refused. The first number would be day 2026 |
| Empty text | Passes the format check. Check required fields separately |

`.stored` means the returned text matches the draft. It doesn't prove a rule ran. A PDF can
supply its own scripts. In a dropdown, the viewer can check the label `05/03/2026` while
storing the option value `D1`. With JavaScript on, the viewer substitutes that check only for
the format's own keystroke script. A custom dropdown keystroke script doesn't run.

Bulk writes with `setValues(_:)` or `importValues(_:)` bypass this single-value check.
Inspect the batch result and use `validateValues()` as in <doc:FormsAndSignatures> and
<doc:FormData>.

The form API has no parser that returns a Swift `Date`. A form date has no time zone. Parse the
stored text in the order you accepted. For a delivery day, keep the year, month and day together.
If your server needs an instant, agree on a time and time zone before converting it. Ask about
ambiguous or incomplete dates first.

## Check the calculation order

See <doc:BuildingForms> for scripts and totals. Only `reorderCalculations(_:to:)` returns the
calculation order directly. After adding or removing a calculation, check that the form is ready
and read `calculationOrder` from `snapshot()`. A missing snapshot or a `nil` entry leaves you
without a complete order.
