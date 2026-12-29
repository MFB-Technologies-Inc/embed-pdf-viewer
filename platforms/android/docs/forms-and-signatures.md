# Fill forms and handle signatures

Use [`FormCapability`] to list fields, set values, and validate them. Enable `interaction`
(the [pointer hub](plugins.md#the-pointer-hub)), then `form`, and add `signature` for [`SignatureCapability`] to work with signatures. The ready-made
[Compose reader](compose-reader.md#enable-form-input) can handle touches and editors for you.

[`FormCapability`]: https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/embedpdf/com.embedpdf/-form-capability/index.html
[`SignatureCapability`]: https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/embedpdf/com.embedpdf/-signature-capability/index.html

## Fill and validate fields

Build a `config` with form and signature support, then pass it to `PdfViewer`.

<!-- sample: FormsAndSignatures.kt#config -->
```kotlin
// Forms need the pointer hub; signatures need forms.
val config = ViewerConfigBuilder()
    .interaction()
    .form(FormConfig())
    .signature(SignatureConfig())
    .build()
```

In a suspend function, use the started `viewer` and open `document`. Use the names that
`form.fields()` lists to address the fields you need to change. A value is part of the PDF as soon as it's
entered: after [`viewer.save`](opening-and-saving.md#save-a-pdf-or-just-its-edits) the same answers show in
every PDF app. Export the values only to send them somewhere else.

<!-- sample: FormsAndSignatures.kt#fill -->
```kotlin
val form = viewer.form(document)
// The fields are read after the document opens. refresh reads them again and waits.
form.refresh()
for (field in form.fields()) {
    val kind = if (field.detail is FormFieldDetailText) "text" else field.family.name.lowercase()
    println("${field.name} ($kind)${if (field.readOnly) ", read-only" else ""}")
}

// A field's full name, as `fields()` lists it, addresses it.
val result = form.setValues(
    listOf(
        FormValueEntry(FormFieldRefFqn("applicant.name"), FormValueInputValue("Example applicant")),
        FormValueEntry(FormFieldRefFqn("applicant.subscribe"), FormValueInputChecked(true)),
    ),
)
// An entry the form can't take is in `failed`. The others are written together, as one change.
for (failure in result.failed) println("${failure.fieldRef}: ${failure.error.message}")
```

`form.setValue(value, ref)` writes one field and returns it as it reads after the write. It runs the same
checks and scripts as typing does, and what those calculate is written along with it as one undo step. For a
name the form doesn't have it throws `not-found`, `setValues` lists it in `failed`, and `form.field(ref)`
returns `null`. A value the
form's own validation refuses doesn't throw: the result's `status` is `FormSetValueStatus.REJECTED`
and the field keeps its old value, so check it. `setValues` and `importValues` don't run each field's keystroke,
validation and format scripts, but the form's calculations do run once, after all the values are in.
Call `validateValues()` afterwards to check the values. `setValue` and
`validateValues()` throw `operation-failed` when the form's scripts can't be run to the end.

Use the started `viewer` and open `document` in a suspend function to check required fields,
formatting, and validation scripts before exporting values as JSON by fully qualified name.

With `PdfReader`, text in an open editor isn't in the form yet, and a tap on a button of yours doesn't
put it there. Call `session.form?.commitDrafts()` before you check, export or prefill. Text the form
refuses is in `session.form?.drafts` afterwards, so stop while that isn't empty.

<!-- sample: FormsAndSignatures.kt#values -->
```kotlin
val form = viewer.form(document)
form.refresh()
// Required fields, dates and times, and the form's own scripts when PDF JavaScript is on.
val check = form.validateValues()
// A required field can be read-only, such as a total: nobody can fill that one in.
val missing = check.missing.filter { !it.readOnly }
if (missing.isNotEmpty() || check.invalid.isNotEmpty()) {
    for (field in missing) println("${field.name} is required")
    for (invalid in check.invalid) println("${invalid.field.name}: ${invalid.message.orEmpty()}")
    return null
}
// Plain values by full name, as JSON; importValues takes the same.
return form.exportValues()
```

Without [PDF JavaScript](plugins.md#enable-pdf-javascript) the check covers required fields, dates and
times. It can't run the form's other scripts.

`validateValues()` changes nothing: it writes and calculates nothing, shows no alert and sends no event. Call it too for
a PDF that came with values in it, and for values you wrote with `validation` set to `NONE`. The scripts run in page order
in an engine of their own, so a variable that a script set earlier isn't there. `message` is the text a script would have
shown in an alert, or the viewer's own words about a date, and `null` when the rule gives none. It waits for writes on
their way, and throws when the form couldn't be read. An empty field is never in `invalid`. `validate()`
only looks for empty required fields, and answers at
once.

Both count the same as filled in, and so does `empty` on a [fill item](#draw-on-top-of-fields-or-draw-them-yourself):

| Kind of field | Filled in when |
| --- | --- |
| Text, dropdown | It holds any text or option |
| Checkbox, radio group | One box is on |
| List box | An option is selected |
| Image field | It holds a picture |
| Signature | It's signed, or a mark is drawn in it |

## Read a form's fields

`form.status()` is `ResourceStatus.Ready` once the fields are read, and `Forbidden` when the user may
not read them. Before that it's `Idle` or `Loading`, and `Error` when reading failed: offer to try again with
`refresh()`. Until the first read succeeds the list of fields is empty and `validate()` finds nothing missing, so ask
for the status before you say that a PDF has no form. When a later read fails, the last fields stay. `form.field(ref)` returns one field, `form.field(widget)` the field a box
belongs to, and `form.snapshot()` the whole form with its `formKind`: `ACROFORM`, `XFA`, or `NONE` for a PDF
without a form, where `fields()` is empty. All of this needs only `doc.forms.read`, and the boxes don't need
`doc.annotate.read` either.

`form.fields(FormFilter(family = FormFieldFamily.SIGNATURE, page = page))` lists only the fields that match. `name` is
the third filter, and you can use any of them alone. `form.widget(point, page)` gives the box under a point of the
page as a `FormWidgetHit` with its `field`, or `null`.

| `FormField` member | What it tells you |
| --- | --- |
| `name` | The full name, parents included: `applicant.email` |
| `family`, `detail` | The kind of field, and what only that kind has |
| `alternateName` | The author's description, which screen readers speak |
| `mappingName`, `noExport` | The name for exported data, and whether a submit action leaves the field out |
| `readOnly`, `required` | The author's flags |
| `placeholder`, `purpose`, `format` | What an empty field shows, what the field is for, and its date or time pattern |
| `groupId`, `assignment` | [Who fills it in](#fill-in-a-form-for-several-people) |
| `lockedBy` | The signature that locks it, or `null`. `source` is `FIELD_MDP` for a lock in the signature itself, and `LOCK` for one on the signature field that was signed. Locks from other PDF apps count too, with or without `readOnly`. |
| `recovered` | The file lists the field wrongly. It fills in like any other, but other apps may not see it. [Repair the form](build-forms.md#repair-a-form). |
| `widgets` | Its boxes on the pages |

`family` is one of the seven kinds [below](#set-each-kind-of-value), or `UNKNOWN` for a type this version doesn't
read. `detail` holds:

| `detail` | Members |
| --- | --- |
| `FormFieldDetailText` | `value`, `defaultValue`, `maxLength` (`null` for no limit), `multiline`, `password`, and `comb` for one character per cell |
| `FormFieldDetailCheckbox` | `checked`, and the first box's `exportValue` |
| `FormFieldDetailRadio` | `value`, which is `Off` with no choice, where `form.value(ref)` is `FormValueInputValue(null)`. `radiosInUnison`: buttons with the same export value go on and off together. `noToggleToOff`: once one is chosen, one stays chosen. |
| `FormFieldDetailCombobox` | `value`, `defaultValue`, `options`, and `edit`: people may type a value that isn't an option |
| `FormFieldDetailListbox` | `selectedValues` in the order of the options, `multiSelect` and `options`. The default and `topIndex`, the option in the top row, are only in `fieldsJson`. |
| `FormFieldDetailPushbutton` | `takesImage`: it's an image field. `hasImage`: it holds a picture, which any button can. |

An option has the `label` people see, the `value` the form stores and you write, and `selected`. A checkbox's or radio
button's box has a `toggle`, whose `exportValue` is what the form's data holds while that box is on. Three
members show how the PDF stores a value, and filling in never needs them: `hasValuesList`, the toggle's
`onState`, and `valueEntry` in `fieldsJson`. No call gives the picture a PDF stores for a box in each state:
render the page instead.

Who created a field has no typed member. It's in the record JSON, `fieldsJson`, as `createdBy`,
`createdAt` and `importedBy`, who brought the field in from another document while its creator was kept. The
viewer writes them, and you can't. A field from another app has neither of the first two, and nor does one
from a viewer whose identity has no `userId`. Nothing records who filled a field in.

One field can have several boxes: a radio group has one per button, and a name can show on every page.
`form.widgets(ref)` lists them with their page and `bounds`, in page space.

A field that a file stores without an object of its own can only be addressed by name, with
`FormFieldRefFqn`. You can read it but not fill it in. Leave it out of `setValues`, `importValues` and
`reset`: one such field makes the whole call fail. `form.reset()` with no list includes it, so in a file
with such a field, pass the fields that have a `FormFieldRefObjectNumber` and that `canFill` allows. An XFA form's own layout and scripts never run. When the file has regular fields
too, those work like any others.

## Set each kind of value

| `family` | `form.value(ref)` | What you write |
| --- | --- | --- |
| `TEXT` | `FormValueInputValue(text)` | The same |
| `CHECKBOX` | `FormValueInputChecked(checked)` | The same, or `FormValueInputValue(exportValue)` |
| `RADIO` | `FormValueInputValue(exportValue)` | The same |
| `COMBOBOX` | `FormValueInputValue(value)` | The same |
| `LISTBOX` | `FormValueInputSelectedValues(values)` | The same |
| `PUSHBUTTON`, `SIGNATURE` | `null` | Nothing: they hold no value |

`form.value(ref)` is also `null` for a field of any other family with no stored value.

<!-- sample: FillForms.kt#every-kind -->
```kotlin
val form = viewer.form(document)
form.setValues(
    listOf(
        FormValueEntry(FormFieldRefFqn("name"), FormValueInputValue("Dana Reyes")),
        FormValueEntry(FormFieldRefFqn("subscribe"), FormValueInputChecked(true)),
        // A checkbox with several widgets is checked by one widget's export value, as a radio group is.
        FormValueEntry(FormFieldRefFqn("contact"), FormValueInputValue("phone")),
        FormValueEntry(FormFieldRefFqn("plan"), FormValueInputValue("monthly")),
        // An option's `value`, not the `label` a dropdown shows.
        FormValueEntry(FormFieldRefFqn("country"), FormValueInputValue("nl")),
        FormValueEntry(FormFieldRefFqn("topics"), FormValueInputSelectedValues(listOf("news", "offers"))),
        // null clears a field; an empty list clears a list box.
        FormValueEntry(FormFieldRefFqn("comments"), FormValueInputValue(null)),
    ),
)
```

`FormValueInputChecked(true)` checks the first box of a checkbox with several, so choose another by its export value, as
for `contact` above. In a radio group with `radiosInUnison`, an export value turns on every button that has it.

A `setValues` call is one undo step, and its `applied` list includes fields that already had the
value. Its `skipped` is always empty: only `importValues` fills that. `setValue` tells them apart:
`APPLIED`, `UNCHANGED` or `REJECTED`.

A value the field can't hold throws `invalid-input` from `setValue` and lands in `failed` from
`setValues`. That's an option or an export value the field doesn't have, a second choice in a
single-choice list, or clearing a radio group whose author doesn't allow it. An editable dropdown
takes any text from code, but `PdfReader`'s menu offers only its options.

> Note: Text longer than the field's `maxLength` is cut, not refused. And `readOnly` stops the user,
> not your code: `setValue` writes a read-only field.

A field draws the characters its own font lacks in Helvetica. What Helvetica lacks too, such as Hebrew, Arabic, Chinese,
Japanese and Korean, shows as empty boxes on the page, while the value itself stays right. With one kind of embedded
font the typed characters [don't show at all](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/238).

### Reset fields

`form.reset()` puts every field the user may fill in back to its default value, or empties it, and
returns the ones that changed. That includes read-only fields, so a customer number your app wrote goes
too. To keep those, pass the fields to reset yourself. `form.reset(listOf(ref))` resets only those, and throws
`permission-denied`, with nothing reset, if one is locked or another signer's. Without a list, those are
left out, and by a reset button in the form too. Push buttons, pictures and signatures stay as they are.

## Store values and fill them in later

`exportValues` returns the values by full name. A field that holds no value isn't in it: one never
filled in, a dropdown or list box that was cleared, or a text field that was reset and has no default. To restore answers into a form that already has some,
add those names yourself with `null`. Buttons, pictures and signatures are never
in it. `importValues` takes the same JSON. It
[doesn't check or format dates](#fill-in-dates).

> Note: What people type in password fields is in it as plain text, and so are fields with `noExport`.
> Take out what you don't want to store or send. A password field's `detail` is a
> `FormFieldDetailText` with `password` set.

<!-- sample: FillForms.kt#stored-values -->
```kotlin
// {"applicant.name":"Dana Reyes","applicant.subscribe":true,"topics":["news"]}
val result = viewer.form(document).importValues(valuesJson)
for (skip in result.skipped) println("${skip.name}: ${skip.reason}")
for (failure in result.failed) println("${failure.name}: ${failure.error.message}")
```

A name the form doesn't have, a field the user may not fill in and a value of the wrong type are
skipped. So is a field that's locked. `reason` is text for a log, such as `you may not fill in this field`,
not a value to branch on. An option that isn't in the list is in `failed`, and so is `null` for a radio
group that must
keep a choice. If that group is empty already, ignore it. The rest is applied in one undo step.

A checkbox is `true` or `false` in the JSON, and `true` checks its first box. When a checkbox has
several boxes, that loses which one was checked. Find the widget in `field.widgets` whose `toggle` is
`checked`, and put its `exportValue` in the JSON in place of `true`: `importValues` takes that text too.
A radio group doesn't need this.

To move
the fields themselves to another file, [export the design](build-forms.md#copy-a-design-to-another-document).

### Save answers as they change

<!-- sample: FillForms.kt#autosave -->
```kotlin
val form = viewer.form(document)
form.observeEvents()
    // A picture going in or out of an image field is an update, not a value.
    .filter { it is FormEventValueChanged || it is FormEventFieldUpdated }
    .debounce(1_000)
    .collect {
        val values = try {
            form.exportValues()
        } catch (e: PdfException) {
            // The document closed within the second, and the last change comes through after it.
            if (e.code == PdfException.Code.INSTANCE_CLOSED) return@collect
            throw e
        }
        store(values)
    }
```

A change made less than a second before the document closes isn't stored this way. Before you close
it, commit the open editors as in [Fill and validate fields](#fill-and-validate-fields), then store
`exportValues()` once more. The values don't hold the pictures themselves, so save the document to
keep those.

| Event | When |
| --- | --- |
| `FormEventValueChanged` | A field's value was written: by the user, your code, a script or an undo. `setValues`, `importValues` and `reset` send one per field. |
| `FormEventValidationRejected` | The form [refused a value](#calculations-formats-and-refused-values) |
| `FormEventFocusChanged` | The cursor went to another field, or left the form. `field` and `widget` say where it is, for a calendar that opens there. |
| `FormEventFieldCreated`, `FormEventFieldUpdated`, `FormEventFieldDeleted` | A field was added, changed or removed |
| `FormEventGroupsChanged`, `FormEventDesignGroupChanged` | The named groups, or who the next placed field is for. The second carries the `groupId` and the `assignment` |
| `FormEventResynced` | The fields were read again: read what you show again too |

These are changes to this open document only. [Sync](sync.md) doesn't carry form fields, so pass answers on
yourself: send `exportValues()` and read them with `importValues()` in the other copy.

## Calculations, formats and refused values

Many forms calculate totals or check answers with JavaScript inside the PDF. Those scripts run only
with [PDF JavaScript](plugins.md#enable-pdf-javascript) on. Without it, totals stay as they are and
every value is accepted, except in date and time fields, which the viewer
[checks and formats itself](#fill-in-dates).
With it on, a change that needs more than one script
[fails in this version](plugins.md#enable-pdf-javascript), so test your form before you turn it on. A text
field with a date or time format is one of those, and `validateValues()` throws once one is filled in.
A `reset` that fails this way changes nothing and returns an empty list. It doesn't throw.

The first time the cursor enters a field, the script engine starts. Scripts see values that are still being written.

The reader keeps a refused text in its box for the user to correct, until its page scrolls out of
view. It doesn't show why, so tell the user yourself:

<!-- sample: FillForms.kt#refusals -->
```kotlin
viewer.form(document).observeEvents().collect { event ->
    if (event is FormEventValidationRejected) {
        // Not event.messages: those are English, and can be a script's warnings for developers.
        val format = event.field.format
        show(
            if (format is FormFieldFormatDate) "Enter a date as ${format.pattern}"
            else "${event.field.name} doesn't take that value",
        )
    }
}
```

With PDF JavaScript on, a script that refuses a value can explain why in an alert. That text goes to the
`alert` of your [`ActionUiHandler`](links-and-actions.md#handle-web-links-alerts-and-print), never to the
event's `messages`. They hold a reason only for the viewer's own check of dates and times.

## Move between fields

Call this from Next and Previous buttons of your own. `focusNext` scrolls to the field, and returns
`false` when there's nowhere to go.

<!-- sample: FillForms.kt#next-field -->
```kotlin
val form = viewer.form(document)
// Skips what's filled in already, and goes round once from the other end.
return form.focusNext(FormFocusNextOptions(backward = backward, empty = true, wrap = true))
```

`from` starts at a field you name instead of the one with the cursor, and
`form.focus(ref, FormFocusOptions(select = true))` selects the text, so typing replaces it.

It goes through the pages in order. Within a page the PDF decides, with the page's own tab order setting:

| The PDF says | Order on the page |
| --- | --- |
| nothing, as annotations (`/A`) or as widgets (`/W`) | As the page lists its fields, from the one furthest back to the one on top. New fields go last, and [changing which box is on top](build-forms.md#style-a-widget) changes it |
| rows (`/R`) | Top to bottom, and left to right in each row |
| columns (`/C`) | Left to right, and top to bottom in each column |
| structure (`/S`) | The tags for screen readers, then the fields without a tag |

Rows and columns follow the page before its rotation. Fields the user can't fill in are passed over, and a radio group is one stop on
each page. You can't read or change the setting here.

In `PdfReader`, the keyboard's Next key goes to the next text field in this order, on another page too, and the view
scrolls to it. A text field with several lines has no Next key. For screen readers each open text field also has
Previous field and Next field actions. The Tab key of a hardware keyboard doesn't follow the form's order, so call
`focusNext` from a key handler of your own if your users have one. No key brings back the old text of a box:
leaving it writes what's there.

For the arrow keys in a radio group, call `form.moveInGroup(widget, backward)` from such a key handler. It goes to the
group's next button and chooses it. The button has to be a [control of your own](#draw-on-top-of-fields-or-draw-them-yourself)
that takes the cursor, since the reader's radio buttons don't.

In `PdfReader` only text fields take the cursor, so `focusNext` passes over checkboxes, choices,
buttons, pictures and signatures. To take people to anything they still have to fill in, check the
form and bring the first missing field into view:

<!-- sample: FillForms.kt#first-missing -->
```kotlin
val form = viewer.form(document)
// A required field can be read-only, such as a total: nobody can fill that one in.
val missing = form.validateValues().missing.firstOrNull { !it.readOnly } ?: return false
if (!form.focus(missing.fieldRef)) {
    // Not a text field, so nothing took the cursor. Bring its first box into view instead.
    val box = form.widgets(missing.fieldRef).firstOrNull() ?: return true
    viewer.stage(document).reveal(box.page, StageRevealOptions(rect = box.bounds))
}
return true
```

`missing` is in reading order and leaves out fields the user has no permission for and fields a
signature locks. It includes read-only ones: a required total stays empty without PDF JavaScript, so
`valid` stays `false`. It also ignores the `fillable` setting. `focusedField()` and
`FormEventFocusChanged` say where the cursor is.

## Fill in dates

A `FormFieldFormatOther` is a format only the PDF's own script knows, such as a number's. Without PDF
JavaScript such a field takes any text.

A date field's `format` is a `FormFieldFormatDate` with a `pattern` such as `dd/mm/yyyy`, also for a date field made in
Acrobat. The field
refuses a date that doesn't exist, when the user types it or you write it with `setValue`. There's no call that formats or parses a date for you, so convert
the pattern yourself when you write one. A dropdown with a date format is checked by the label it shows, and
stores the option's value.

The page shows the date in the pattern, but `form.value(ref)` and `exportValues` return the text as it
was typed. The field takes more than its pattern: `3-1-26` is fine for `dd/mm/yyyy`, and so is a month's
English name. A year left out is this year, and a day left out is the first. Don't parse the value with
the pattern alone.

`setValues` and `importValues` don't check or format a date: the page shows the text as you wrote it. Write
it in the pattern already, or use `setValue`, and call `validateValues()` after an import.

<!-- sample: FillForms.kt#date-text -->
```kotlin
/** Writes [date] in a date field's [pattern], such as `dd/mm/yyyy`. */
fun dateText(date: Calendar, pattern: String): String {
    // A PDF writes months as m and minutes as M, Java the other way round, and am or pm as tt.
    val javaPattern = pattern.replace("tt", "a").map { letter ->
        when (letter) {
            'm' -> 'M'
            'M' -> 'm'
            else -> letter
        }
    }.joinToString("")
    // The form reads month names in English.
    return SimpleDateFormat(javaPattern, Locale.ENGLISH).format(date.time)
}
```

`PdfReader` has no calendar. This composable adds a button to each text field that takes a date. It calls
`commitText` rather than `setValue`, because the text in an open editor would overwrite the picked day. A
dropdown can have a date format too, and shows its own list. Call it from
[`pageOverlay`](compose-reader.md#draw-over-a-page-and-take-its-touches) with the visible page and the
session.

<!-- sample: FillForms.kt#date-buttons -->
```kotlin
val form = session.form ?: return
val info = session.pageInfo(visiblePage) ?: return
val items by form.items(visiblePage.page).collectAsState()
val context = LocalContext.current
val scope = rememberCoroutineScope()
Box(Modifier.fillMaxSize(), contentAlignment = AbsoluteAlignment.TopLeft) {
    for (item in items.filter { !it.disabled && it.control is FormFillControlText }) {
        val format = item.format as? FormFieldFormatDate ?: continue
        val box = visiblePage.localRect(item.bounds, info)
        Box(
            Modifier
                .absoluteOffset((box.right - 24f).dp, box.top.dp)
                .size(24.dp, box.height().dp)
                .semantics { contentDescription = "Choose a date for ${item.label}" }
                .clickable(role = Role.Button) {
                    val today = Calendar.getInstance()
                    DatePickerDialog(
                        context,
                        { _, year, month, day ->
                            val text = dateText(GregorianCalendar(year, month, day), format.pattern)
                            scope.launch { form.commitText(text, item) }
                        },
                        today.get(Calendar.YEAR),
                        today.get(Calendar.MONTH),
                        today.get(Calendar.DAY_OF_MONTH),
                    ).show()
                },
            contentAlignment = Alignment.Center,
        ) {
            BasicText("📅")
        }
    }
}
```

## Put a picture in an image field

An image field is a push button that takes a picture: its `detail` is a `FormFieldDetailPushbutton`
with `takesImage` set. It has no text value, so `setValue` doesn't fill it.

<!-- sample: FillForms.kt#image-value -->
```kotlin
// PNG, JPEG or a one-page PDF. `null` takes the picture out.
return viewer.form(document).setFieldImage(FormFieldRefFqn("applicant.photo"), photo)
```

`setFieldImage` is one undo step and throws `invalid-input` for a button that takes no picture. To
change the picture on an ordinary button, [design the form](build-forms.md#buttons-and-image-fields).

Putting a picture in is filling in: it needs what `setValue` needs, so ask `canFill(ref)`. Where
[signing locks filled-in fields](signing-flow.md#which-fields-finish-locks), an image field with a picture is one of them.

`PdfReader` doesn't offer photos, and has no way to take a picture out. These buttons under each image field
do both:

<!-- sample: FormControls.kt#picture-button -->
```kotlin
val info = session.pageInfo(visiblePage) ?: return
val items by (session.form ?: return).items(visiblePage.page).collectAsState()
val context = LocalContext.current
val scope = rememberCoroutineScope()
var chosen by remember { mutableStateOf<FormFieldRef?>(null) }

suspend fun put(field: FormFieldRef, picture: ByteArray?) {
    try {
        session.viewer.form(session.document).setFieldImage(field, picture)
    } catch (e: PdfException) {
        println("the picture wasn't changed: ${e.detail}") // it's neither PNG nor JPEG, say
    }
}

val picker = rememberLauncherForActivityResult(PickVisualMedia()) { uri: Uri? ->
    val field = chosen
    if (uri != null && field != null) scope.launch {
        val bytes = withContext(Dispatchers.IO) {
            try {
                context.contentResolver.openInputStream(uri)?.use { it.readBytes() }
            } catch (e: IOException) {
                null
            }
        }
        if (bytes != null) put(field, bytes) else println("the photo couldn't be read")
    }
}
Box(Modifier.fillMaxSize(), contentAlignment = AbsoluteAlignment.TopLeft) {
    for (item in items.filter { !it.disabled }) {
        val control = item.control as? FormFillControlImage ?: continue
        val box = visiblePage.localRect(item.bounds, info)
        Row(Modifier.absoluteOffset(box.left.dp, box.bottom.dp)) {
            TextButton(onClick = {
                chosen = item.fieldRef
                try {
                    picker.launch(PickVisualMediaRequest(PickVisualMedia.ImageOnly))
                } catch (e: ActivityNotFoundException) {
                    println("this device has no app for choosing a photo")
                }
            }) { Text("Choose") }
            if (control.hasImage) TextButton(onClick = { scope.launch { put(item.fieldRef, null) } }) { Text("Remove") }
        }
    }
}
```

If Android recreates the activity while the picker is open, `chosen` is lost and the photo is ignored. Keep it in
your `ViewModel` to avoid that.

## Fill in what you already know

`form.prefill()` writes into empty text fields and dropdowns by their
[purpose](build-forms.md#say-what-a-field-is-for): the identity's display name into `name` fields, and
today's date into `date-signed` ones. The identity has no email address, organization or job title, so
write those yourself.

<!-- sample: FillForms.kt#prefill -->
```kotlin
val form = viewer.form(document)
form.refresh()
// The name comes from the viewer's identity, and the day of signing from the clock.
form.prefill()
// Everything else is the app's to write, by the purpose its author gave the field.
val known = mapOf("email" to email, "organization" to company)
val entries = form.fields().mapNotNull { field ->
    val value = known[field.purpose] ?: return@mapNotNull null
    val empty = (form.value(field.fieldRef) as? FormValueInputValue)?.value.isNullOrEmpty()
    if (empty && form.canFill(field.fieldRef)) FormValueEntry(field.fieldRef, FormValueInputValue(value)) else null
}
form.setValues(entries)
```

Set the identity with `ViewerConfigBuilder.identity`. The result's `skipped` list gives a reason:
`FILLED`, `NO_VALUE`, or `FOR_ANYONE` for a field that anyone may fill in. A field
assigned to nobody is filled. The date is written in the field's pattern, or as `yyyy-mm-dd` when it has
none. Read-only fields are filled too, and fields the user may not fill in are left alone. It's one undo
step.

## Fill in a form for several people

A field can belong to a group, to anyone, or to nobody in particular. A group is usually one person.
[Name the groups](signing-flow.md#put-fields-in-groups) to give each a label and a color, which tints
that person's fields. A field anyone may fill in shows in `fields.anyoneTintColor` instead.

A group's name and color don't stop others from filling in its fields. The viewer's scope does:
[let a group fill in only its fields](permissions.md#let-a-group-fill-in-only-its-fields).

## Change how fields look and what can be filled in

<!-- sample: FillForms.kt#form-settings -->
```kotlin
val form = viewer.form(document)
form.updateSettings(
    FormSettingsPatch(
        fields = FormFieldSettingsPatch(tint = 0.1, tintColor = "#2563eb", required = "#dc2626"),
        // null leaves what may be filled in by hand as it is.
        fillable = if (readOnly) FormFillableNone else null,
    ),
)
form.refresh() // without it, fields on screen can still be filled in
```

The settings apply to every open document. A form that's on screen keeps its old tints, and its fields can
still be filled in, until `refresh()` is called for its document. `resetSettings()` brings back the ones the plugin started
with. These colors are drawn over the page and never saved in the PDF.

Only fields this user fills in get a tint, an edge and a placeholder. The rest look as they do in the PDF
and take no input: read-only ones, the day of signing among them, fields that are signed, locked or another
person's, and kinds that `fillable` leaves out. `fillable` stops people and not your code, and `canFill`
doesn't take it into account. To stop your code too, leave `doc.forms.fill` out of the viewer's scope.

| Setting | Default | What it does |
| --- | --- | --- |
| `validation` | `SCRIPTS` | With `NONE`, writing a value runs no scripts and checks no dates. A field still refuses a value it can't hold, and `validateValues()` still checks everything. |
| `fillable` | `FormFillableAll` | What the user may fill in by hand: `FormFillableNone`, or `FormFillableKinds(families)`. Your code can still write. |
| `fields.tint` | `0.16` | How strong a field's tint is, from 0 to 1 |
| `fields.tintColor` | None | The tint of fields in no group. Without one they have no tint. |
| `fields.anyoneTintColor` | `#0891b2` | The tint of fields for anyone. Without one they take `fields.tintColor`. |
| `fields.border` | None | The edge of a field with no tint and no border of its own |
| `fields.required` | None | The edge of a required field that's still empty |
| `fields.color` | `#1f2a44` | Text while the user types |
| `fields.placeholder` | `rgb(31 42 68 / 0.55)` | What an empty field shows |
| `fields.background` | `rgb(255 255 255 / 0.92)` | Behind the text while the user types |
| `focus.color` | None | The ring around the field with the cursor |
| `toolsJson` | `[]` | [Field tools of your own](build-forms.md#make-a-tool-of-your-own) |

`PdfReader` doesn't use `fields.background` or `focus.color`: its open editor is always white and has no
ring. Read them for controls you draw yourself.

## Know what the user may fill in

| To | Permission | Check |
| --- | --- | --- |
| Read fields and values | `doc.forms.read` | `canRead()` |
| Fill in any field | `doc.forms.fill` | `canFill(ref)` |
| Fill in one group's fields | `fields:fill:group=<id>` | `canFill(ref)` |

`canFill` answers for one field, so it's also `false` for a field a signature locks. Its `lockedBy`
then has the `signatureIndex` of that signature. A write to it throws `permission-denied`. For
a signature field, call `viewer.signatures(document).canSign(ref)` instead.
[Build forms](build-forms.md#undo-events-and-permissions) lists the permissions for designing.

## Draw on top of fields, or draw them yourself

`session.form` in the reader has an item for each box, with its place, label, value and look. This
composable tags the required fields that are still empty. Call it from `pageOverlay`, as the calendar
button above.

<!-- sample: FillForms.kt#required-tags -->
```kotlin
val form = session.form ?: return
val info = session.pageInfo(visiblePage) ?: return
val items by form.items(visiblePage.page).collectAsState()
Box(Modifier.fillMaxSize(), contentAlignment = AbsoluteAlignment.TopLeft) {
    for (item in items.filter { it.yours && it.required && it.empty }) {
        val box = visiblePage.localRect(item.bounds, info)
        // It handles no touches, so a tap still reaches the field under it.
        BasicText("Required", Modifier.absoluteOffset(box.left.dp, (box.top - 16f).dp).background(Color.Yellow))
    }
}
```

You can't replace a single control: `PdfReader`'s form layer takes no builder for one. Either draw
over it, or leave out the `FORMS` feature and draw every field yourself. Without that feature the reader has no
form plugin, so add it with `configure = { it.interaction().form(FormConfig()) }`. `form.widgets(page)` returns
the same items without the reader, so this works with Android views too. Draw over a field, or put a tag or
a button beside it, when the reader's control is nearly right. Draw them all yourself when it isn't: you
then own the cursor, the errors and the screen reader texts. Either way only the screen changes, and the
saved PDF and other apps show the field as before.

A tag can also show a signer's name from `form.groups()`, or a check mark on a field that isn't `empty`.
Keep it small, because the room beside a field shrinks with the page. For a menu or a card at one field,
`form.widgetAnchor(widget)` gives its page and `bounds`.

This tag leads to the next required field that's still empty:

<!-- sample: FormControls.kt#next-tag -->
```kotlin
/** Calls [show] with the next required field that's still empty, now and after each change. */
suspend fun followNextRequired(session: PdfReaderModel.Session, show: (FormFieldRef?) -> Unit) {
    val form = session.viewer.form(session.document)
    // Before the fields are read, nothing is missing.
    form.refresh()
    show(form.validate().missing.firstOrNull { !it.readOnly }?.fieldRef)
    form.observeEvents().collect { show(form.validate().missing.firstOrNull { !it.readOnly }?.fieldRef) }
}

/** Call it from `pageOverlay` with the field [followNextRequired] found. */
@Composable
fun NextFieldTag(visiblePage: StageVisiblePage, session: PdfReaderModel.Session, next: FormFieldRef?) {
    val info = session.pageInfo(visiblePage) ?: return
    val items by (session.form ?: return).items(visiblePage.page).collectAsState()
    val item = items.firstOrNull { it.fieldRef == next } ?: return
    val scope = rememberCoroutineScope()
    val box = visiblePage.localRect(item.bounds, info)
    Box(Modifier.fillMaxSize(), contentAlignment = AbsoluteAlignment.TopLeft) {
        BasicText(
            "Next",
            Modifier
                .absoluteOffset(box.left.dp, (box.top - 20f).dp)
                .background(Color.Yellow)
                .clickable(role = Role.Button) { scope.launch { goTo(session, item.fieldRef) } },
        )
    }
}

/** Puts the cursor in a field, or brings its first box into view when it takes none. */
suspend fun goTo(session: PdfReaderModel.Session, field: FormFieldRef) {
    val form = session.viewer.form(session.document)
    if (form.focus(field)) return
    val box = form.widgets(field).firstOrNull() ?: return
    session.viewer.stage(session.document).reveal(box.page, StageRevealOptions(rect = box.bounds))
}
```

Collect `followNextRequired` in a `LaunchedEffect` for the session, and catch the `PdfException` it throws
when the document closes. A button over each filled-in text box can empty it and keep the cursor there:

<!-- sample: FormControls.kt#clear-button -->
```kotlin
val form = session.form ?: return
val info = session.pageInfo(visiblePage) ?: return
val items by form.items(visiblePage.page).collectAsState()
val scope = rememberCoroutineScope()
Box(Modifier.fillMaxSize(), contentAlignment = AbsoluteAlignment.TopLeft) {
    for (item in items.filter { it.control is FormFillControlText && !it.disabled && !it.empty }) {
        val box = visiblePage.localRect(item.bounds, info)
        BasicText(
            "✕",
            Modifier
                .absoluteOffset((box.right - 20f).dp, box.top.dp)
                .semantics { contentDescription = "Clear ${item.label}" }
                .clickable(role = Role.Button) {
                    scope.launch {
                        // Replaces the text in an open editor too.
                        form.commitText("", item)
                        form.focus(item)
                    }
                },
        )
    }
}
```

| `FormFillItem` member | Use |
| --- | --- |
| `fieldRef`, `annotationRef` | The field and the box, for the other calls |
| `bounds` | Where the box stands on the page |
| `frame`, `rotation` | The box before its turn, and the turn: lay your control out in `frame`, then turn it `rotation` degrees clockwise about its middle |
| `control` | What to draw, with its value: see the next table. For a checkbox, `checked` is the whole field's. When its boxes have different values, set one with `FormValueInputValue(exportValue)`. |
| `label`, `hint` | What a [screen reader](#screen-readers) should say |
| `disabled` | The user can't fill it in by hand |
| `canFill` | Whether the user has the permission and no signature locks it, whatever `fillable` and read-only say |
| `yours`, `required`, `empty` | Whether it's waiting for this user. It's `yours` when they may fill it in, it takes input and it still takes a value |
| `groupId`, `assignment`, `purpose` | Whose field it is, and what belongs in it |
| `placeholder`, `placeholderAlign`, `format` | What it shows while empty, the side of the box the value will stand on, and its date or time pattern. `placeholder` is the field's own text or its purpose's label, and `null` unless the box is `yours` and empty, with no mark in it. The side is one of the screen, also for right-to-left text. |
| `accent`, `lookJson` | The tint, and the border, background and font the author chose. `accent` has a color and a strength, and is `null` when there's no tint or the box isn't `yours`. |

| `control` | Draw | It holds |
| --- | --- | --- |
| `FormFillControlText` | A text box | `value`, `multiline`, `password`, `maxLength`, `comb` |
| `FormFillControlToggle` | A radio button when `radio` is `true`, else a checkbox | `checked`, `exportValue`, and a radio button's `inGroup` |
| `FormFillControlChoice` | A list when `list` is `true`, else a dropdown | `options`, `selected`, `multi`, `edit` |
| `FormFillControlSignature` | A signature box | `signed` |
| `FormFillControlImage` | An image field | `hasImage` |
| `FormFillControlButton` | Any other push button, a logo too | |

Read `form.widgets(page)` again after a form event for a value, a field, the groups or a resync, and after you change the
settings. The page image still shows the field under your control, so draw it opaque. A control doesn't grow with the page
by itself: divide the box's width on screen by the page width of `bounds`, and multiply the font size and line widths by
that. `form.isWidgetFocused(widget)` says whether the cursor is in the box.

Follow the active tool with `form.layerMode()`, and read it again on `InteractionEventToolChanged`. Take input in `FILL`. In
`SHOW`, let touches through to the tool. In `DESIGN` draw nothing, because the boxes are being moved.

After you write the value of a checkbox or radio button, call `form.activate(widget)`, which runs the box's own action as a
click does and writes nothing itself. A tap on a push button is `activate` alone. A tap on a signature or image box is
`viewer.signatures(document).setTarget(item.fieldRef)`, unless the box is `disabled` or signed, and your app
[puts the mark there](#draw-a-signature-without-a-certificate). Your signature box can also open a signing screen of its own instead.

The [colors](#change-how-fields-look-and-what-can-be-filled-in) from `form.settings()` are yours to draw as
well: `fields.required` around a required field that's empty, `fields.border` around a box with neither a
border nor a tint, and `focus.color` around the one with the cursor. The reader's text boxes give the
keyboard no autofill hint, so it offers no saved name or email address. In a text box of your own, make one
from the item's `purpose`.

Your controls also have to join the form's order, or `focusNext` and scripts skip them. Lend each one
as a focus target, tell the form when it gets and loses the cursor, and write its value:

<!-- sample: FillForms.kt#own-control -->
```kotlin
/**
 * Lends an `EditText` over a text field to the form, so Tab order, focus and values work through it.
 * [scope] and every call run on the main thread.
 */
class FieldEditor(private val viewer: PdfViewer, private val document: DocumentInfo, private val scope: CoroutineScope) {
    suspend fun bind(item: FormFillItem, editor: EditText): AutoCloseable? {
        val control = item.control as? FormFillControlText ?: return null
        val widget = item.annotationRef ?: return null
        val form = viewer.form(document)
        // The field's value as the editor last showed or wrote it. Other text in the editor is the user's.
        var known = control.value
        if (control.password) editor.inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD
        editor.setText(known)
        // TalkBack reads the hint as the name. A contentDescription would hide the typed text from it.
        editor.hint = listOfNotNull(item.label, item.placeholder).joinToString(", ")
        editor.isEnabled = !item.disabled

        suspend fun reread() {
            val value = (form.value(item.fieldRef) as? FormValueInputValue)?.value.orEmpty()
            if (value != known && editor.text.toString() == known) editor.setText(value)
            known = value
        }

        editor.onFocusChangeListener = View.OnFocusChangeListener { _, focused ->
            val text = editor.text.toString()
            // Compared now: a newer value can arrive while the form hears of the blur.
            val changed = text != known
            // Undispatched, so a blur is told before the next editor's focus.
            scope.launch(start = CoroutineStart.UNDISPATCHED) {
                try {
                    form.notifyWidgetEvent(item.fieldRef, widget, if (focused) FormWidgetEvent.FOCUS else FormWidgetEvent.BLUR)
                    // Writing text the user didn't change would undo a newer value.
                    if (focused || !changed) return@launch
                    if (form.setValue(FormValueInputValue(text), item.fieldRef).status == FormSetValueStatus.REJECTED) {
                        editor.error = "The form refuses this value"
                    } else {
                        known = text
                        // The form may have cut or changed it.
                        reread()
                    }
                } catch (e: PdfException) {
                    // The view can lose the focus because the document closed.
                    if (e.code != PdfException.Code.INSTANCE_CLOSED) editor.error = "The value wasn't saved"
                }
            }
        }
        val target = form.attachFocusTarget(
            widget,
            object : FormFocusTarget {
                override fun takesCursor(): Boolean = true

                // Called on the viewer's thread: post the work and answer at once.
                override fun focus(select: Boolean): Boolean = editor.post {
                    editor.requestFocus()
                    if (select) editor.selectAll()
                }
            },
        )
        // An undo, a reset or a calculation can change the value too.
        val changes = scope.launch {
            try {
                form.observeEvents().collect { event ->
                    if (event is FormEventResynced || (event is FormEventValueChanged && event.field.fieldRef == item.fieldRef)) reread()
                }
            } catch (e: PdfException) {
                if (e.code != PdfException.Code.INSTANCE_CLOSED) throw e
            }
        }
        return AutoCloseable {
            changes.cancel()
            target.unregister()
        }
    }
}
```

Return `false` from `takesCursor()` for a control that takes no cursor, and `focusNext` passes it over.
`focus(select = true)` asks your control to select its text too.

Close what `bind` returns when the view goes away. A field that's off screen has no target
yet. With the stage plugin, `focus` scrolls to it and waits up to two seconds for you to lend one.
Without the plugin it returns `false`.

### Screen readers

With `PdfReader`, TalkBack speaks a field's label and its value, but never a password's. It names the kind
of checkboxes and radio buttons, and calls push buttons, image fields and signature fields buttons. The label is the author's
description of the field, or its full name when there's none, then the group's name. TalkBack doesn't
hear that a field is required, or its `hint`. Put that in the description when you
[design the form](build-forms.md#change-a-field), such as `alternateName = "Email, required"`.

In controls of your own, say `label`, then that the field is `required`, and the `hint` when there's one. A radio
button's `label` names its option too, as in `Size: Large`, and the group's label or "Anyone" always comes last, in the
viewer's language. `hint` is `null` except for the day of signing, where it says "Filled in when you sign"
in that language. For "2 of 3" on a radio button, take `position` and
`size` from the `inGroup` of its `FormFillControlToggle`.

## Run a form kiosk

A kiosk shows one form to one person after another. This class makes the model for `PdfReader`, counts
the required fields that are left, sends the answers and starts over. Its scope only fills in, so nobody
can change the form or save a copy. `ANNOTATE_READ` keeps the notes and text boxes on the page visible.

<!-- sample: FillForms.kt#kiosk -->
```kotlin
/** One form, filled in by one person after another. */
class FormKiosk(private val blankForm: ByteArray, private val send: suspend (String) -> Unit) {
    /** Give this to `PdfReader`. */
    val model = PdfReaderModel(
        features = setOf(PdfReaderModel.Feature.FORMS),
        configure = { builder ->
            builder.scope(listOf(DocumentPermission.OPEN, DocumentPermission.RENDER, DocumentPermission.FORMS_FILL, DocumentPermission.ANNOTATE_READ).map { it.value })
        },
    )

    private val _submitting = MutableStateFlow(false)

    /** While `true`, turn the Submit button off and cover the form. */
    val submitting: StateFlow<Boolean> = _submitting.asStateFlow()

    /** Shows an empty form. The document before it is closed, with everything typed in it. */
    suspend fun start() = model.open(blankForm, name = "visitor.pdf")

    /** Calls [show] with how many required fields are left, for each new form and after each change. */
    suspend fun countRemaining(show: (Int) -> Unit) {
        model.phase.collectLatest { phase ->
            val session = (phase as? PdfReaderModel.Phase.Ready)?.session ?: return@collectLatest
            try {
                val form = session.viewer.form(session.document)
                form.refresh()
                show(form.validate().missing.count { !it.readOnly })
                form.observeEvents().collect { show(form.validate().missing.count { !it.readOnly }) }
            } catch (e: PdfException) {
                // The document can close between a change and its count.
                if (e.code != PdfException.Code.INSTANCE_CLOSED) throw e
            }
        }
    }

    /** Sends the answers, then shows an empty form. `false` when nothing was sent: an answer is missing or refused. */
    suspend fun submit(): Boolean {
        val session = (model.phase.value as? PdfReaderModel.Phase.Ready)?.session ?: return false
        val fields = session.form ?: return false
        // A second tap while the first one sends does nothing.
        if (!_submitting.compareAndSet(expect = false, update = true)) return false
        try {
            // Text in an open editor isn't in the form yet. Text the form refuses comes back as a draft.
            fields.commitDrafts()
            if (fields.drafts.value.isNotEmpty()) return false
            val form = session.viewer.form(session.document)
            val check = form.validateValues()
            if (check.invalid.isNotEmpty() || check.missing.any { !it.readOnly }) return false
            send(form.exportValues())
            // The answers are sent: clear them even if the caller is cancelled now.
            withContext(NonCancellable) { start() }
            return true
        } finally {
            _submitting.value = false
        }
    }
}
```

Keep it in a `ViewModel`, call `start()` once, and pass `model` to `PdfReader`. Run `countRemaining` and
`submit` in the `ViewModel`'s scope, and call `model.close()` when the kiosk goes away. For a Next
button, use the [first missing field](#move-between-fields) with the session's `viewer` and `document`.

While `submitting` is `true`, cover the form and clear the focus, or what somebody types during the send
is lost. If `send` throws, `submit` throws the same error and the answers stay on screen to send again.
Give `send` a way to recognize a repeat, because an answer can arrive before the connection fails.

`start()` opens a new copy in place of the old one: a reset would leave pictures and signatures. Call it
too when somebody walks away, for example after a minute without a touch, unless `submitting` is `true`.
When the form can't be opened, `model.phase` is `Failed`; `start()` tries again.

`validate()` only looks for empty required fields, which makes it cheap enough to run on every change.
The answers hold no pictures or signatures, and this scope can't sign, so a required signature field
isn't counted. A required image field is: [put its picture in](#put-a-picture-in-an-image-field) from your code.

The screen around the kiosk shows the question being answered, lists what's missing, offers Clear once something is
filled in, and thanks people after the send:

<!-- sample: FormControls.kt#kiosk-screen -->
```kotlin
/** The screen around a [FormKiosk]. [scope] is the `ViewModel`'s, so a send outlives the screen. */
@Composable
fun KioskScreen(kiosk: FormKiosk, scope: CoroutineScope) {
    val phase by kiosk.model.phase.collectAsState()
    val session = (phase as? PdfReaderModel.Phase.Ready)?.session
    val submitting by kiosk.submitting.collectAsState()
    var question by remember(session) { mutableStateOf("") }
    var missing by remember(session) { mutableStateOf(emptyList<FormField>()) }
    var changed by remember(session) { mutableStateOf(false) }
    var listing by remember(session) { mutableStateOf(false) }
    var thanks by remember { mutableStateOf(false) }

    LaunchedEffect(session) {
        if (session == null) return@LaunchedEffect
        try {
            val form = session.viewer.form(session.document)
            form.refresh()
            val blank = form.exportValues()
            suspend fun read(form: FormCapability) {
                missing = form.validate().missing.filter { !it.readOnly }
                changed = form.exportValues() != blank
            }
            read(form)
            form.observeEvents().collect { event ->
                if (event is FormEventFocusChanged) question = event.field?.let { it.alternateName ?: it.name }.orEmpty() else read(form)
            }
        } catch (e: PdfException) {
            if (e.code != PdfException.Code.INSTANCE_CLOSED) throw e // the next person's form replaced this one
        }
    }

    Box {
        Column {
            Text(question.ifEmpty { "Tap a field to answer it" })
            PdfReader(kiosk.model, Modifier.weight(1f))
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                TextButton(enabled = changed && !submitting, onClick = { scope.launch { kiosk.start() } }) { Text("Clear") }
                Box {
                    TextButton(enabled = missing.isNotEmpty(), onClick = { listing = true }) { Text("${missing.size} left") }
                    DropdownMenu(expanded = listing, onDismissRequest = { listing = false }) {
                        for (field in missing) DropdownMenuItem(
                            text = { Text(field.alternateName ?: field.name) },
                            onClick = {
                                listing = false
                                if (session != null) scope.launch { goTo(session, field.fieldRef) }
                            },
                        )
                    }
                }
                Button(enabled = !submitting, onClick = {
                    scope.launch {
                        try {
                            thanks = kiosk.submit()
                            if (!thanks) question = "Some answers are missing or aren't valid."
                        } catch (e: Exception) {
                            question = "That didn't work. Please try again."
                        }
                    }
                }) { Text("Submit") }
            }
        }
        // A Surface takes the touches, so nothing under it can be filled in.
        if (submitting || thanks) Surface(Modifier.matchParentSize()) {
            Column(verticalArrangement = Arrangement.Center, horizontalAlignment = Alignment.CenterHorizontally) {
                Text(if (thanks) "Thank you!" else "Sending…")
                // The next person's empty form is already open behind this.
                if (thanks) Button(onClick = { thanks = false }) { Text("Start") }
            }
        }
    }
}
```

`goTo` is the function from the [Next tag](#draw-on-top-of-fields-or-draw-them-yourself). `PdfReader` always
has a button for its page thumbnails. For a screen without it, build one from `StageReader` and a
`FormLayer`, as in [Compose the pieces](compose-reader.md#compose-the-pieces).

## Design fields

In a suspend function, use the started `viewer` and open `document` to add a text field to
`page`. The box is in page space. `canDesign()` says whether the document and the viewer's scope
allow it.

<!-- sample: FormsAndSignatures.kt#design -->
```kotlin
val form = viewer.form(document)
if (!form.canDesign()) return null
val field = form.create(
    FormCreateFieldInput(
        family = FormFieldFamily.TEXT,
        name = "applicant.email",
        page = page,
        bounds = Rect(x = 72.0, y = 200.0, width = 240.0, height = 24.0),
        placeholder = "name@example.com",
    ),
)
// A patch changes the members it sets and keeps the rest.
return form.update(field.fieldRef, FormFieldPatch(required = true, maxLength = 120u))
```

`form.addWidget` puts the same field on another page or in another place, and `form.delete`
removes it with every widget. `form.fieldSettings(ref)` describes a settings panel for the field,
with its current values as JSON. [Build forms](build-forms.md) covers the other kinds of fields, the
tools that place them by hand, and copying a design to another file.

For what the typed layer doesn't cover, `create`, `update` and `addWidget` also take the engine's
own JSON. In a JSON patch, a member you leave out keeps its value and an explicit `null` removes a
nullable one. A field script goes inside its event as
`{"type":"javascript","script":"event.value = 7"}`. Malformed JSON, or JSON that isn't an object,
throws `invalid-input` before anything changes.

## Sign with an Android Keystore key

Create or import a private key and certificate chain in the Android Keystore. Set the signer on
your `viewer` with the key's `alias`. Android Keystore performs the signing operation using
that key.

<!-- sample: FormsAndSignatures.kt#keystore-signer -->
```kotlin
// The alias names a key the app generated or imported into the Keystore, with its certificate chain.
// It throws `not-found` when the alias holds no private key.
viewer.setSigner(AndroidKeyStoreSigner(alias))
```

> Note: The signer shows no prompt of its own. If the key needs user authentication, authenticate
> the user before signing, or it fails with `permission-denied`. For a key that needs a prompt for
> every use, pass a `SignatureProvider` that shows a `BiometricPrompt` over the `Signature`.

### Make a key for each person

Without certificates from an authority, the app can make each person a key of their own. This suspend
function's part takes an `alias` for that person, such as their user id, and the `name` for the certificate:

<!-- sample: FormsAndSignatures.kt#personal-key -->
```kotlin
// Making a key can take a while, so it runs off the main thread.
val certificate = withContext(Dispatchers.IO) {
    val store = AndroidKeyStoreSigner.androidKeyStore()
    if (!store.containsAlias(alias)) {
        // The quotes let the name hold a comma.
        val subject = X500Principal("CN=\"${name.filter { it != '"' && it != '\\' }}\"")
        val spec = KeyGenParameterSpec.Builder(alias, KeyProperties.PURPOSE_SIGN or KeyProperties.PURPOSE_VERIFY)
            .setAlgorithmParameterSpec(ECGenParameterSpec("secp256r1"))
            .setDigests(KeyProperties.DIGEST_SHA256)
            .setCertificateSubject(subject)
            .build()
        KeyPairGenerator.getInstance(KeyProperties.KEY_ALGORITHM_EC, "AndroidKeyStore").run {
            initialize(spec)
            generateKeyPair()
        }
    }
    store.getCertificate(alias).encoded
}
viewer.setSigner(AndroidKeyStoreSigner(alias))
// DER, for whoever should trust this person's signatures.
return certificate
```

The Keystore signs that certificate with the key itself, so it proves nothing about who the person is.
A signature made with it still shows any later change. But everyone who hasn't listed the certificate, other
PDF apps included, sees a signer they can't trust: `VALID_UNTRUSTED` here. To have it read `VALID`, send the
returned certificate to your server from the person's signed-in session, and give it to the other devices as
a [trust anchor](#trust-from-your-own-server). For signatures that strangers can check, use a certificate
from an authority they trust.

The key can't leave the device, and it's gone when the app is uninstalled or its data cleared. The person
then gets another key and certificate. Keep the old certificate in your trust anchors, or what they signed
before loses its trust.

### Sign a field

Use the started `viewer` and open `document` from a suspend function after setting the signer.
`setSigner` only stores the signer. Its key is used after the document is prepared, once per signature.
`AndroidKeyStoreSigner` shows no prompt, so authenticate the user before `sign` when the key needs it.
A key that needs a prompt for every use only works with a `SignatureProvider` that shows one.
The `artwork` bytes are the mark's appearance and can be PDF, PNG, or JPEG.

<!-- sample: FormsAndSignatures.kt#sign -->
```kotlin
val signatures = viewer.signatures(document)
// Reads the signature fields and waits.
signatures.refresh()
val field = signatures.unsignedFields().firstOrNull()?.field ?: return null
// The mark is the field's appearance: PDF, PNG or JPEG bytes. The signer is the viewer's, from setSigner.
val done = signatures.sign(SignatureSignInput(field = field, mark = SignatureMarkSource(artwork)))
println("signed ${done.signature.fieldName}")
// Save incrementally: a rewrite would break the signature, and a signed document refuses one.
return viewer.save(document, SaveMode.INCREMENTAL)
```

[Sign, check and trust signatures](signatures.md) has the signer's reason and place, certifying,
locks, timestamps and signing with a service.

To validate signatures, pass your Android `context`, started `viewer`, and open `document` to
this suspend function. Bundle the PEM trust anchor at `trust/root-ca.pem` in your app's assets.

<!-- sample: FormsAndSignatures.kt#validate -->
```kotlin
// Without anchors a good signature reads VALID_UNTRUSTED; the system's roots aren't consulted.
val anchors = withContext(Dispatchers.IO) { TrustAnchors.fromAssets(context.assets, listOf("trust/root-ca.pem")) }
viewer.setTrust(anchors)
val signatures = viewer.signatures(document)
signatures.refresh()
for (verdict in signatures.validate()) {
    println("${verdict.signature.fieldName}: ${verdict.summary}")
}
```

`signatures.hasValidationFailed()` is true when a check failed and there are no verdicts for the
current document and trust. Call `validate()` to try again. If that call fails while there are
current verdicts, it throws and the flag stays false.

What each summary means, and when you may say "signed by", is in
[Check the signatures](signatures.md#check-the-signatures).

## Trust from your own server

The native viewer doesn't download or parse the EU trusted lists or the Adobe Approved Trust
List (AATL). [Read them on your server](#read-trust-lists-on-a-server) instead, for example with upstream's
`readEuTrustedLists`, and send the app the certificates to trust. Pass
them to `trustedCertificates`, which takes each certificate with the uses it may vouch for,
the signers allowed under it (`signers`, any when left out) and the name a verdict shows, and set the port with `viewer.setTrust`. Several sources combine
with `combineTrust`, and a source the app asks itself goes through `foreignTrust`.

<!-- sample: FormsAndSignatures.kt#trust-from-server -->
```kotlin
// Your server reads the lists and answers with the DER certificates to trust.
val certificates = withContext(Dispatchers.IO) { fetchAnchors() }
viewer.setTrust(
    trustedCertificates(
        certificates.map { der ->
            SignatureTrustedCertificate(der, uses = listOf(SignatureTrustUse.SIGNATURES), name = "EU trusted lists")
        },
    ),
)
val signatures = viewer.signatures(document)
signatures.refresh()
signatures.validate()
val verdict = signatures.documentVerdict()
println("${verdict?.shownSummary}, trusted through ${verdict?.decidedBy?.trustedThrough}")
```

`trustedThrough` is then a `SignatureTrustSourceApp` with the `name` you gave, not a
`SignatureTrustSourceEuTrustedList`, because the certificates came from your app.

A trust change marks the held verdicts out of date at once: `hasPendingVerdicts()` reads
true until the check that follows publishes a `Validated` event. `documentVerdict()` gives
the one summary to show for the whole file.

The sample trusts the certificates for ordinary signatures only. A certified document or a timestamp
needs the `CERTIFICATION` or `TIMESTAMPS` use, and the anchors stay as they are until you call
`setTrust` again. [Use a trust list from your server](signatures.md#use-a-trust-list-from-your-server)
says which list entries to send and how often.

These anchors make a signature trusted. They don't make it qualified. Native verdicts carry
no qualified status: the native viewer doesn't run the EU qualification procedure, so
`qualification` is always `null`, in a `timestamp` verdict too. Show a qualified status only where your server worked it
out. On a JavaScript server, that's `validateSignatures` from `@embedpdf/core-signature` on the saved file, with
`euTrustedLists` from `@embedpdf/core-trust-lists/eu` as the `trust` and a revocation source: read `qualification` in
its answer. It needs the whole PDF, a valid signature and a good revocation answer. Upstream's
[Qualified status](https://www.embedpdf.com/docs/engine/forms/qualified-status) has the details.

`viewer.setTimestampTrust(port)` sets apart which timestamp authorities may timestamp what this
viewer signs, starting with the next signing. Without it the signing trust decides. Set it when
your trust holds more than your own certificates, so an authority from a list doesn't stamp your
signatures. A signing goes ahead only when the authority is trusted for certain. A source that can't answer at that moment stops it
as a "no" does, so give this one only certificates your app holds.

<!-- sample: SigningOptions.kt#timestamp-trust -->
```kotlin
viewer.setTrust(trustList)
// Certificates the app carries. A source that asks a server could fail in the middle of a signing.
viewer.setTimestampTrust(
    trustedCertificates(listOf(SignatureTrustedCertificate(authorityRoot, uses = listOf(SignatureTrustUse.TIMESTAMPS)))),
)
```

### Read trust lists on a server

Upstream's `@embedpdf/core-trust-lists` reads the lists on a JavaScript server and checks who published them. This route
reads the EU lists of three countries once a day, and answers which of their services could vouch for one certificate:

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

In the app, a `foreignTrust` source puts each question to that route. `askServer` posts the JSON and returns the reply. It
has to throw for a status other than 200.

<!-- sample: SigningOptions.kt#server-lists -->
```kotlin
fun base64(bytes: ByteArray) = Base64.encodeToString(bytes, Base64.NO_WRAP)
fun bytes(text: String) = Base64.decode(text, Base64.DEFAULT)
fun strings(list: JSONArray?) = List(list?.length() ?: 0) { list!!.getString(it) }
fun <T> objects(list: JSONArray?, read: (JSONObject) -> T) = List(list?.length() ?: 0) { read(list!!.getJSONObject(it)) }

// The server checked the list's own signature. This device didn't, and `publisherChecked` says so.
fun source(json: JSONObject): SignatureTrustSource {
    val name = json.getString("name")
    return when (json.getString("kind")) {
        "eu-trusted-list" -> SignatureTrustSourceEuTrustedList(
            name, json.getString("country"), json.getString("provider"), json.getString("service"),
            json.getString("serviceType"), false, json.getString("issuedAt"), json.getString("refreshedAt"),
        )
        "adobe-approved" -> SignatureTrustSourceAdobeApproved(name, false, json.getString("issuedAt"), json.getString("refreshedAt"))
        else -> SignatureTrustSourceTrustList(name, json.optString("list", name))
    }
}
fun anchor(json: JSONObject) = SignatureTrustAnchor(
    certificate = bytes(json.getString("certificate")),
    uses = strings(json.getJSONArray("uses")).map { SignatureTrustUse.valueOf(it.uppercase()) },
    source = source(json.getJSONObject("source")),
    // An empty list would match nothing, so a missing one has to stay `null`.
    policies = json.optJSONArray("policies")?.let(::strings),
    policiesOn = if (json.optString("policiesOn") == "signer") SignaturePoliciesOn.SIGNER else SignaturePoliciesOn.PATH,
    periods = json.optJSONArray("periods")?.let { periods ->
        objects(periods) { SignatureTrustPeriod(it.getString("from"), if (it.isNull("until")) null else it.getString("until")) }
    },
)
fun gap(json: JSONObject) = SignatureTrustSourceGap(
    source(json.getJSONObject("source")),
    SignatureTrustGapReason.entries.find { it.name == json.getString("reason").uppercase().replace('-', '_') } ?: SignatureTrustGapReason.OTHER,
    json.optString("detail"),
)

val lists = foreignTrust { request ->
    val question = JSONObject()
        .put("use", request.use.name.lowercase())
        .put("at", request.at)
        .put("atKind", request.atKind.name.lowercase())
        .put("certificate", base64(request.certificate))
        .put("candidates", JSONArray(request.candidates.map(::base64)))
    // When this throws, the viewer counts it as a gap: the signer reads UNKNOWN, not UNTRUSTED.
    val answer = JSONObject(askServer(question.toString()))
    SignatureTrustAnswer(
        anchors = objects(answer.getJSONArray("anchors"), ::anchor),
        missing = objects(answer.getJSONArray("missing"), ::gap),
        candidates = strings(answer.optJSONArray("candidates")).map(::bytes),
        restrictions = objects(answer.optJSONArray("restrictions"), ::anchor),
    )
}
viewer.setTrust(lists)
```

The route picks the granted services with their dates, so a signature made before a service was withdrawn stays trusted. A
signer from an EU country you don't read gets a gap and reads `UNKNOWN`, and one from a country without a list on
the EU's list of lists reads `UNTRUSTED`. Without `countries` it reads every list, about 33 MB.
Asking has a cost: your server sees the certificate of every signer checked, and a signer reads `UNKNOWN` offline. Serve
the route over HTTPS from an address only you control, because whoever can change its answer decides who reads as trusted.

Keep the package up to date. It holds the certificates that may sign the EU's list of lists, and follows the
Commission's signed notices to newer ones. Once the list no longer names the notice your version starts from, it's
refused as not authentic, and signers read `UNKNOWN` when the kept copies pass their next update. Only an upgrade helps
then. The `publishers` option adds a certificate that may sign the list, not a newer notice.
The package's `trustListRoute` is no help here: it answers with a list's raw XML, for a browser that reads it itself.

For Adobe's lists, read the file with `readAdobeTrustList(bytes, { list: 'adobe/approved', engine })` from
`@embedpdf/core-trust-lists/adobe`. It needs an `@embedpdf/engine` instance, because the list is a signed PDF. Pass what it
returns to `trustList(snapshot, { lists: ['adobe/approved'] })` in the same route, which applies the limits Adobe puts on
each entry: only roots become anchors, only some of them vouch for certified documents, and many are limited to
certificate policies. An Adobe file counts for 30 days after Adobe signed it. It has no history of when an entry counted and
says nothing about qualified status, so use the EU lists beside it for either.

## Draw a signature without a certificate

To put a picture of a signature in a field and seal nothing, install the signature plugin with
`SignatureMode.VISUAL`. In a `PdfReaderModel` with `Feature.FORMS`, pass
`configure = { it.signature(SignatureConfig(mode = SignatureMode.VISUAL)) }`. A tap on a signature
box then makes that field the target, and this suspend function asks for the mark and places it.
`askForMark` returns PDF, PNG or JPEG bytes, or `null` when the user cancels.

<!-- sample: FormsAndSignatures.kt#visual-signature -->
```kotlin
// For a viewer built with .signature(SignatureConfig(mode = SignatureMode.VISUAL)).
val signatures = viewer.signatures(document)
check(signatures.mode() == SignatureMode.VISUAL)
signatures.observeEvents().collect { event ->
    // Placing a mark clears the target, which arrives as a null field.
    val field = (event as? SignatureEventTargetChanged)?.field ?: return@collect
    if (signatures.signature(field)?.signed == true) {
        // A tap targets a signed field too. Show its details here if you like.
        signatures.setTarget(null)
        return@collect
    }
    val mark = askForMark(field)
    if (mark == null) {
        // Without this, a second tap on the same box reports nothing.
        signatures.setTarget(null)
    } else {
        try {
            signatures.place(SignatureMarkSource(mark), SignaturePlaceTargetField(field))
        } catch (e: PdfException) {
            println("the mark wasn't placed: ${e.detail}")
            signatures.setTarget(null)
        }
    }
}
```

`SignatureMode` decides what `place` does with a mark in a field:

| Mode | A mark placed in a field |
|---|---|
| `SIGN`, the default | Signs with the viewer's signer. Without one it throws `invalid-input`. With the `allowCertify` setting on, a mark sends `SignatureEventSignRequested` instead for as long as no field in the document is signed. |
| `VISUAL` | Is drawn in, and nothing is sealed. |
| `FINISH` | Is drawn in. `finish` seals it later. |
| `ASK` | Isn't drawn. `SignatureEventSignRequested` arrives, and your app decides. |

`place` returns which of these happened: `SignaturePlaceResultSigned`, `SignaturePlaceResultFilled` or
`SignaturePlaceResultRequested`. `SignaturePlaceResultPlaced` is for a mark put freely on a page.

With `ASK`, your app answers with a dialog of its own. In this sample, `ask` shows it and returns the choice. When your app
does nothing, nothing happens to the field.

<!-- sample: SigningOptions.kt#ask -->
```kotlin
// For a viewer built with .signature(SignatureConfig(mode = SignatureMode.ASK)).
val signatures = viewer.signatures(document)
signatures.observeEvents().collect { event ->
    if (event !is SignatureEventSignRequested) return@collect
    try {
        when (ask(event.field)) {
            SignChoice.SIGN -> signatures.sign(SignatureSignInput(field = event.field, mark = event.mark))
            SignChoice.DRAW -> signatures.fill(event.field, event.mark)
            // The field stays as it was.
            SignChoice.CANCEL -> Unit
        }
    } catch (e: PdfException) {
        println("nothing was signed: ${e.detail}")
    }
}
```

A tap on an image field makes it the target too, and `place` puts the mark in as its picture
whatever the mode. That's filling in, so it needs `canFill`, never signs or asks, and is one undo step. A
push button that isn't an image field throws `invalid-input`. If your form has image fields, check which
kind `askForMark` was given.

`target()` returns the field the next mark goes to, and `setTarget(field)` chooses one from code, for
instance from a list of open signatures.

`signatures.fill(field, mark)` draws a mark in whatever the mode, and `signatures.clearField(field)`
takes it out again. Both need `doc.sign`, as signing does, so ask `signatures.canFill(field)` and not the
form's `canFill`.

<!-- sample: SigningOptions.kt#fill-mark -->
```kotlin
val signatures = viewer.signatures(document)
if (!signatures.canFill(field)) return
if (bytes != null) signatures.fill(field, SignatureMarkSource(bytes)) else signatures.clearField(field)
```

> Important: A drawn mark proves nothing about who made it or whether the document changed since.
> The field still counts as unsigned: it stays in `unsignedFields()`, and `validate()` has no
> verdict for it.

## Finish a signer's part

With `SignatureMode.FINISH`, the user fills the fields and draws marks first, and one call seals
the result. Set a signer on the viewer, then use the started `viewer` and open `document` in a
suspend function.

<!-- sample: FormsAndSignatures.kt#finish -->
```kotlin
val signatures = viewer.signatures(document)
signatures.refresh()
if (!signatures.canFinish()) return null
when (val result = signatures.finish()) {
    is SignatureFinishResultSigned -> return viewer.save(document, SaveMode.INCREMENTAL)
    is SignatureFinishResultIncomplete -> {
        // Nothing was signed.
        for (field in result.missing) println("${field.name} is empty")
        for (invalid in result.invalid) println("${invalid.field.name}: ${invalid.message.orEmpty()}")
        return null
    }
}
```

A required field that's still empty, or a signature field with no mark in it, comes back in
`missing`, and nothing is signed. With the Compose form layer, call `session.form?.finish()`
instead, as [described below](#save-or-sign-with-open-editors).

`finish` works in every mode. `FINISH` only decides that a placed mark is drawn and waits.

[Build a signing flow](signing-flow.md) has the steps `finish` takes, the fields it locks, its errors,
and several signers on one document.

## Configure signature HTTP requests

Set `viewer.setSignatureTransport(HttpSignatureTransport())` alongside your signer and trust
anchors when your signing or validation configuration uses a timestamp or revocation route. Set those routes
on `SignatureConfig`: `timestampAuthority` for timestamps, `revocation` for the answers stored in
the file after each signing, and `validationRevocation` for the lookups made whenever signatures are
checked. That includes the check when a signed document opens, not only `validate()`. Both
revocation routes need trust anchors. Without a transport every request fails with no reply, so
signing with a `timestampAuthority` fails. `SignatureSignInput` takes a timestamp authority for one
signing.
Use `viewer.setTrust(TrustAnchors.fromAssets(context.assets, listOf("trust/our-ca.pem")))`
with your asset path. The transport uses `HttpURLConnection` and sends one POST per request.
The engine handles retries, delays, status interpretation, and error text.

[Add a timestamp](signatures.md#add-a-timestamp) has a config with both routes, and
[Keep a signature checkable for years](signatures.md#keep-a-signature-checkable-for-years) says what
a revocation route receives and has to refuse.

`timeoutMs` covers connecting, sending, and reading. A successful response larger than
`maxReplyBytes` reports `tooLarge`. A response outside the 2xx range still reports
`replied` with its status. If that response exceeds the limit, breaks off, or is still
arriving at the deadline, the body is omitted. Each request completes once.

Write a `SignatureTransport` of your own for a proxy, a client certificate, certificate pinning or the HTTP client your app
already has. It makes one attempt per call and answers the completion once:

<!-- sample: SigningOptions.kt#own-transport -->
```kotlin
/** Sends the viewer's timestamp and revocation requests with the app's client certificate. */
class ClientCertificateTransport(private val sockets: SSLSocketFactory) : SignatureTransport {
    private val exchanges = Executors.newCachedThreadPool()
    private val deadlines = Executors.newSingleThreadScheduledExecutor()

    // Called on the viewer's thread: return at once. The first answer counts, and any later one is ignored.
    override fun post(request: SignatureTransportRequest, completion: SignatureTransportCompletion) {
        exchanges.execute {
            val connection = try {
                URL(request.url).openConnection() as HttpURLConnection
            } catch (e: IOException) {
                completion.failed(e.toString())
                return@execute
            }
            // A read timeout alone would start again with every byte.
            val deadline = deadlines.schedule({
                completion.timedOut()
                connection.disconnect()
            }, request.timeoutMs.toLong(), TimeUnit.MILLISECONDS)
            try {
                if (connection is HttpsURLConnection) connection.sslSocketFactory = sockets
                connection.connectTimeout = request.timeoutMs.toInt()
                connection.instanceFollowRedirects = false
                connection.requestMethod = "POST"
                connection.doOutput = true
                connection.setRequestProperty("Content-Type", request.contentType)
                for (header in request.headers) connection.setRequestProperty(header.name, header.value)
                connection.outputStream.use { it.write(request.body) }
                val status = connection.responseCode
                // The engine decides what another status means, and doesn't need its body.
                val body = if (status in 200..299) read(connection, request.maxReplyBytes.toLong()) else ByteArray(0)
                if (body == null) completion.tooLarge() else completion.replied(status.toUShort(), body)
            } catch (e: SocketTimeoutException) {
                completion.timedOut()
            } catch (e: Exception) {
                completion.failed(e.toString())
            } finally {
                deadline.cancel(false)
                connection.disconnect()
            }
        }
    }

    /** The reply, or `null` once it's longer than [limit]. */
    private fun read(connection: HttpURLConnection, limit: Long): ByteArray? {
        val reply = ByteArrayOutputStream()
        val buffer = ByteArray(8192)
        connection.inputStream.use { input ->
            while (reply.size() <= limit) {
                val count = input.read(buffer)
                if (count < 0) return reply.toByteArray()
                reply.write(buffer, 0, count)
            }
        }
        return null
    }
}
```

> Note: Add the app's network permission and allow cleartext traffic to the route's host if
> you use `http://`. See [Package your app](getting-started.md#package-your-app).

## Save or sign with open editors

An open Compose field editor holds a draft. Call `session.form?.commitDrafts()` from a
coroutine before saving or exporting. It waits for each write and reads all loaded widgets
after each draft it writes. The reader flushes drafts before a new `open` or `close` replaces
the document.

For signing, call `session.form?.sign(input, signer)` or
`session.form?.finish(options, signer)`. These calls first commit the layer's drafts and
then sign. The signature capability itself flushes form plugin drafts. Compose editor
drafts reach the plugin after you commit them.

> Important: A draft the form refuses appears in `lastRejection`, and a failed write in `error`.
> Both keep the draft, except in a disabled box or on an unloaded page. The layer's `sign` and
> `finish` then throw, `invalid-input` or the write's own error, before they seal anything.
> `commitDrafts()` returns normally, so check that `session.form?.drafts` is empty before you go on.
