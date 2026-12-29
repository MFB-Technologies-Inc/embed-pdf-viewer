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
`activateDefaultTool()` to go back to filling in. For a Design switch or a bar of form tools, ask
`form.isDesigning()` again on each `InteractionEventToolChanged` instead of comparing tool ids: it's `true`
under [a field tool of your own](#make-a-tool-of-your-own) too. It needs `canDesign()` and the annotation
plugin. If one is missing, a design tool still turns on, but it selects nothing, and the fields show and take
no input. In a suspend function, use the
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
`delete()`. `update` changes their [look](#style-a-widget). Fields and annotations selected together move as
one undo step, and [a small box](annotations.md#change-the-settings) has handles at its corners only. A
field has no rotation handle and turns in quarter turns only, because a PDF can't store another angle for
it: `rotate(45.0)` does nothing. Several fields turn about their common middle, and one that would leave the
page is moved back in.

`delete()` removes the selected boxes, and a field whose every box is selected goes whole. Outside design
mode the annotation plugin doesn't know the boxes, and a change that names
one throws `not-found`. `PdfReader` needs its `TOOLS` feature to place fields, and
[you draw the selection outline](compose-reader.md#select-move-and-resize-annotations).

### Draw the fields in design mode

> Important: This version of `PdfReader` draws nothing over the fields in design mode: no tint, no edge and
> no placeholder. A field placed with a `signer-` tool has no border or background of its own either, so nobody
> can see it, or tell whose it is. Until
> [issue 228](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/228) is fixed, draw them
> yourself with the overlay below. Take it out when you move to a version with the fix, or both will draw.

A box's `AnnotationInfo` says what to draw. `accent` is the tint: its group's color, else
`fields.anyoneTintColor` for a field anyone fills in, else `fields.tintColor`. `outline` is the edge of a box
with neither a tint nor a border, in a color of your own when its `color` is `null`. `placeholder` is the text.
Outside design mode `get` returns `null` for a box.

<!-- sample: FormDesigner.kt#designed-fields -->
```kotlin
/** Draws what design mode leaves out on one page. Pass it to `PdfReader`'s `pageOverlay`. */
@Composable
fun DesignedFields(visiblePage: StageVisiblePage, session: PdfReaderModel.Session) {
    val info = session.pageInfo(visiblePage) ?: return
    val page = visiblePage.page
    val boxes by produceState(emptyList<Pair<AnnotationInfo, FormFillItem>>(), session, page) {
        followDesign(session) { form, annotations ->
            value = if (!form.isDesigning()) emptyList() else form.widgets(page).mapNotNull { item ->
                // `list()` leaves form boxes out, so ask for each one.
                item.annotationRef?.let { annotations.get(it) }?.let { it to item }
            }
        }
    }
    // Nothing here handles touches, so every tap still reaches the tool under it.
    Box(Modifier.fillMaxSize().clearAndSetSemantics {}, contentAlignment = AbsoluteAlignment.TopLeft) {
        for ((box, item) in boxes) DesignedField(box, item, visiblePage, info)
    }
}

@Composable
private fun DesignedField(box: AnnotationInfo, item: FormFillItem, visiblePage: StageVisiblePage, info: PageInfo) {
    val place = visiblePage.localRect(box.rect, info)
    // dp per page point. `frame` is the box before its turn, in page points.
    val scale = visiblePage.localRect(box.rect.copy(width = 1.0, height = 1.0), info).width()
    val look = JSONObject(item.lookJson)
    val tint = box.accent?.let { cssHex(it.color) }
    val edge = tint ?: box.outline?.let { outline -> outline.color?.let(::cssHex) ?: Color.Blue }
    Box(
        Modifier.absoluteOffset(place.left.dp, place.top.dp).size(place.width().dp, place.height().dp),
        contentAlignment = Alignment.Center,
    ) {
        Box(
            Modifier
                .requiredSize((item.frame.width * scale).dp, (item.frame.height * scale).dp)
                .rotate((item.rotation + visiblePage.transform.rotation).toFloat())
                .background(tint?.copy(alpha = box.accent!!.strength.toFloat().coerceIn(0f, 1f)) ?: Color.Transparent)
                .border(1.dp, edge ?: Color.Transparent)
                .padding(horizontal = (2 * scale).dp),
            contentAlignment = when (box.placeholder?.align ?: look.optString("textAlign")) {
                "center" -> Alignment.Center
                "right" -> AbsoluteAlignment.CenterRight
                else -> AbsoluteAlignment.CenterLeft
            },
        ) {
            box.placeholder?.let { placeholder ->
                val points = look.optDouble("fontSize", 12.0).let { if (it > 0) it else 12.0 }
                val height = minOf(points * scale, item.frame.height * scale * 0.7)
                BasicText(
                    placeholder.text,
                    style = TextStyle(
                        color = cssHex(placeholder.color) ?: Color.Gray,
                        fontSize = with(LocalDensity.current) { height.dp.toSp() },
                    ),
                    maxLines = 1,
                )
            }
        }
    }
}

/** Reads `#rrggbb` only. A setting or a group can hold any other CSS color, such as `rgb(31 42 68 / 0.55)`. */
private fun cssHex(css: String): Color? = AnnotationColor.fromHex(css)?.let { Color(it.toColorInt()) }

/** Calls [read] now and after every change to a box, a group, the selection or the tool, until the document closes. */
suspend fun followDesign(session: PdfReaderModel.Session, read: suspend (FormCapability, AnnotationCapability) -> Unit) {
    try {
        val form = session.viewer.form(session.document)
        val annotations = session.viewer.annotations(session.document)
        coroutineScope {
            val changes = Channel<Unit>(Channel.CONFLATED)
            // Undispatched, so it listens before the first read. Moving a box sends no form event, but it does send this.
            launch(start = CoroutineStart.UNDISPATCHED) {
                annotations.drafts.observeOverlayChanges().collect { changes.trySend(Unit) }
                changes.close()
            }
            read(form, annotations)
            for (change in changes) read(form, annotations)
        }
    } catch (e: PdfException) {
        Log.w("Designer", e.detail) // the document closed, say
    }
}
```

Pass it to the reader as `pageOverlay = { visiblePage, session -> DesignedFields(visiblePage, session) }`.

### Put a designer together

This screen has a switch between designing and filling in, a palette that shows which tool is active, the page
with the overlay above and an outline around what's selected, and your
[settings panel](#build-a-settings-panel) beside it.

<!-- sample: FormDesigner.kt#designer -->
```kotlin
private val palette = listOf(
    ToolId.FORM_EDIT, ToolId.FORM_TEXT, ToolId.FORM_CHECKBOX, ToolId.FORM_RADIO, ToolId.FORM_COMBOBOX, ToolId.FORM_SIGNATURE,
)

/** Pass a [model] with `TOOLS` and `FORMS`, and your panel for one field's settings in [settings]. */
@Composable
fun FormDesigner(model: PdfReaderModel, settings: @Composable (FormCapability, FormField) -> Unit) {
    val phase by model.phase.collectAsState()
    val session = (phase as? PdfReaderModel.Phase.Ready)?.session
    val scope = rememberCoroutineScope()
    var form by remember(session) { mutableStateOf<FormCapability?>(null) }
    var canDesign by remember(session) { mutableStateOf(false) }
    var selected by remember(session) { mutableStateOf(emptyList<AnnotationInfo>()) }
    // null while nothing is selected, or boxes of several fields are.
    var field by remember(session) { mutableStateOf<FormField?>(null) }
    LaunchedEffect(session) {
        if (session != null) followDesign(session) { designed, annotations ->
            form = designed
            canDesign = designed.canDesign()
            selected = annotations.selected()
            field = designed.selectedField()
        }
    }
    val designing = session?.form?.mode?.collectAsState()?.value == FormLayerMode.DESIGN

    Column {
        val tools = session?.tools
        if (tools != null) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text("Fill in")
                Switch(
                    checked = !designing,
                    enabled = canDesign,
                    onCheckedChange = { fill ->
                        scope.launch {
                            if (fill) {
                                tools.activateDefault()
                            } else {
                                session.form?.commitDrafts()
                                tools.activate(ToolId.FORM_EDIT)
                            }
                        }
                    },
                )
            }
            // Shows which tool is active, and goes back to filling in when it's tapped again.
            if (designing) ToolPicker(tools, palette, label = { it.value.removePrefix("form-") })
        }
        Row(Modifier.weight(1f)) {
            PdfReader(
                model,
                Modifier.weight(1f),
                pageOverlay = { visiblePage, shown ->
                    DesignedFields(visiblePage, shown)
                    val info = shown.pageInfo(visiblePage)
                    if (info != null) {
                        Box(Modifier.fillMaxSize(), contentAlignment = AbsoluteAlignment.TopLeft) {
                            for (box in selected.filter { it.page == visiblePage.page }) {
                                val rect = visiblePage.localRect(box.rect, info)
                                Box(
                                    Modifier
                                        .absoluteOffset(rect.left.dp, rect.top.dp)
                                        .size(rect.width().dp, rect.height().dp)
                                        .border(2.dp, Color.Blue),
                                )
                            }
                        }
                    }
                },
            )
            val designed = form
            val chosen = field
            if (designing && designed != null && chosen != null) Box(Modifier.width(280.dp)) { settings(designed, chosen) }
        }
    }
}
```

A list of the fields finds the ones that are hard to see on the page. It switches to design mode first,
because only there can a box be selected.

<!-- sample: FormDesigner.kt#field-list -->
```kotlin
/** The form's boxes by page. A tap takes the designer to one. */
@Composable
fun FieldList(session: PdfReaderModel.Session, modifier: Modifier = Modifier) {
    val scope = rememberCoroutineScope()
    val rows by produceState(emptyList<Triple<Int, String, AnnotationRef>>(), session) {
        followDesign(session) { form, _ ->
            val numbers = session.viewer.pages(session.document).withIndex().associate { (index, info) -> info.page to index + 1 }
            value = form.fields().flatMap { field ->
                // A radio group is listed once for each button.
                field.widgets.mapNotNull { box ->
                    val number = numbers[box.page] ?: return@mapNotNull null
                    box.annotationRef?.let { Triple(number, field.name, it) }
                }
            }.sortedBy { it.first }
        }
    }
    LazyColumn(modifier) {
        items(rows) { (page, name, box) ->
            Text("Page $page: $name", Modifier.fillMaxWidth().clickable { scope.launch { show(session, box) } }.padding(12.dp))
        }
    }
}

private suspend fun show(session: PdfReaderModel.Session, box: AnnotationRef) {
    try {
        val form = session.viewer.form(session.document)
        // Boxes can be selected in design mode only.
        if (!form.isDesigning()) session.tools?.activate(ToolId.FORM_EDIT)
        session.viewer.annotations(session.document).selection.select(listOf(box))
        val anchor = form.widgetAnchor(box) ?: return
        session.viewer.stage(session.document).reveal(anchor.page, StageRevealOptions(rect = anchor.bounds))
    } catch (e: PdfException) {
        Log.w("Designer", e.detail) // the document closed, or the user may not design it
    }
}
```

## Place fields with a tool

A tap on an empty part of the page places a field of the size below, and a drag draws its box. A press
on a field or an annotation selects or moves that instead. The new field is selected and the tool stays
active, so the next tap on an empty part places another. To go back to `FORM_EDIT` after each field, set
`"afterCreate": {"tool": "default"}` in the [annotation settings](annotations.md#change-the-settings). Fields are named after their kind: `text_1`, `text_2`.
`PdfReader` shows no preview under a mouse or stylus: [ask for one and draw
it](annotations.md#show-where-it-lands).

On a page that's shown turned, the field gets the tool's size as people see the page, and reads upright
there. The turn is saved in the PDF as a quarter turn, so other apps show it too.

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
it's filled in: an empty one prints nothing. They come with a [purpose](#say-what-a-field-is-for), and all
but the date are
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
anyone throws `invalid-input`, and while the design assignment is anyone their tools place nothing. Turn
those buttons off then, and use a plain date field for a date that isn't one person's. The initials tool
does place a field for anyone, and the first signer who fills it in does so for all. `assign` returns the
fields as they are now and skips those that already have the assignment. When it can't give one of them, it
throws and changes none.
Giving a field to a group needs `fields:set-group:group=<id>` or `fields:set-group:all`, except the
user's own group. Giving it to anyone needs `fields:set-group:all`. Taking it back needs neither, and
neither does writing the assignment a field already has, so you can save a whole settings form when only the
name changed.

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

`defaults` takes the [look keys](#style-a-widget). `field` takes what `create` takes as JSON, except the
kind, the name, the boxes and the group. The list replaces the one you set before, so send
all your tools each time. An entry with a built-in tool's id and no `extends` changes that tool.
Documents that are already open keep the tools they have.

The date of signing uses the pattern `yyyy-mm-dd`. This gives its tool another one:

<!-- sample: BuildForms.kt#date-tool -->
```kotlin
viewer.form(document).updateSettings(
    FormSettingsPatch(
        toolsJson = """[{"id":"signer-date-signed","field":{"format":{"kind":"date","pattern":"dd/mm/yyyy"}}}]""",
    ),
)
```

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
you add without an `exportValue` gets the next free `Choice2`, `Choice3`. In `create` each needs one. No box
can use `Off`.

A new checkbox box is checked at once when the field already has its value. Where the page ends, the next
box in line starts a new column. When a field names its values in a list (`/Opt`), the value of a new box
joins that list.

`create` throws `invalid-input` for a name the form already has, and for one that would be the parent or
child of a field, such as `a.b` beside `a`. A `create` that throws has added nothing. In a document without
a form, the first one makes the form. You can call `setValue` on the `fieldRef` it returns right away. JSON
without `widgets` makes a field that shows on no page: place it later with `addWidget`, giving both `page`
and `bounds`. `fields()` lists only fields, never the parents that dotted names make. Like every call that
builds, `create` shows at once and returns when the change is written.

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

`comb` puts one character in each of `maxLength` cells, so set both. `radiosInUnison` turns buttons with the same export
value on and off together, and `noToggleToOff` keeps one chosen once one is. A dropdown's `defaultValue` is
an option's value, and a list's is a list of them, with more than one only under `multiSelect`. [A
reset](forms-and-signatures.md#reset-fields) puts it in: a new dropdown or list starts empty.

Every kind takes `name`, `alternateName`, `mappingName`, `readOnly`, `required`, `noExport`,
`purpose`, `placeholder` and either `groupId` or `assignment`, not both. `FormCreateFieldInput` has
only some of these, and `maxLength` and `defaultValue` aren't among them. Set the rest with `update`.

`create` with JSON takes every setting at once, and any number of `widgets`. An entry of `widgets` takes the
[look keys](#style-a-widget), `rotation` with a `rect` or a `box`, and [`actions`](#widget-actions). So does
the JSON form of `addWidget`.

<!-- sample: BuildForms.kt#json-fields -->
```kotlin
val form = viewer.form(document)
val on = """{"kind":"objectNumber","objectNumber":${page.pageObjectNumber}}"""
// A whole radio group in one step. Once a button is chosen, one always is.
form.create(
    """{"kind":"radio","name":"delivery","noToggleToOff":true,"widgets":[
        {"page":$on,"rect":{"x":72,"y":400,"width":16,"height":16},"exportValue":"mail"},
        {"page":$on,"rect":{"x":72,"y":424,"width":16,"height":16},"exportValue":"pickup","checkStyle":"star"}]}""",
)
// Six cells, one character in each. Without `comb`, `multiline` or `password` go in the same place.
form.create(
    """{"kind":"text","name":"code","comb":true,"maxLength":6,
        "widgets":[{"page":$on,"rect":{"x":72,"y":452,"width":120,"height":24}}]}""",
)
// A button with its look and its action from the start.
form.create(
    """{"kind":"pushbutton","name":"clear","widgets":[{"page":$on,
        "rect":{"x":72,"y":488,"width":120,"height":28},
        "caption":"Clear the form","fontSize":11,"color":"#6b7280","interiorColor":"#e5e7eb",
        "actions":{"activate":{"type":"reset-form","fields":null,"exclude":false}}}]}""",
)
```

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

`form.update(ref, FormFieldPatch(takesImage = true))` turns a button you already have into an image field, in
Acrobat too, and `false` turns it back. It needs only `doc.forms.modify`, although it stores a script. A button that
already does something when it's pressed throws `invalid-input` until you remove that action. `takesImage` says the
field takes a picture, and `hasImage` in its `detail` that it holds one. Setting one leaves the other.

What makes an image field is one Acrobat script, `event.target.buttonImportIcon()`, as the press action of
every box. The name, the layout and the picture don't matter. So a button without a box is none, and
changing the press action of one box turns the whole field into an ordinary button. A tool that extends
`form-image` or `signer-initials` places image fields too. A button that only shows a picture has no tint or
placeholder and is never `missing`.

To give a button a picture of its own, such as a logo, call `form.setButtonImage(ref, bytes)` with a
PNG, a JPEG or a one-page PDF, and pass `null` to take it out. Undo doesn't cover that call, and
anyone who may fill the button's field in may make it: `doc.forms.fill` is enough. It throws
`permission-denied` for a field that's locked, and `invalid-input` for one that isn't a button. The picture
is fitted whole and centered inside the border, and other PDF apps show it too. Every box of the button has
it. One you add with `addWidget` gets it as well, with the last box's layout, and on an image field the
press action.

The picture shows only if the widget's `layout` has room for it. A button or image field you create from code
without a `layout` gets `caption`, which hides it. Pass a `layout` to `create`, or change it with
`form.updateWidget(widget, """{"layout":"image"}""")`. `image` shows the picture alone, and `caption-below`,
`caption-above`, `caption-right`, `caption-left` and `caption-over` add the caption at that spot. A caption
on its own is centered in the box, over its background and border. An icon button made in Acrobat reads the
same way, with its `layout` and `hasImage`.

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
`applicant.comments` becomes `applicant.remarks`. The field stays under its parent. A `name` with a dot, or
one that a field beside it has, throws `invalid-input`. So do another kind and `widgets`: `update` changes
neither. New options drop a
choice that's no longer among them, except in an editable dropdown, which keeps it as typed text. A `maxLength` below the length of the current value is
refused.

### Say what a field is for

`purpose` records what goes in a field. `form.purposes()` lists the ones the viewer knows, each with a
`label` in the viewer's language for a menu: `name` (the full name), `email`, `organization` (the company),
`organization-title` (the job title), `date-signed` (the day they signed), `signature` and `initials`. You
can write your own word too. The viewer keeps it but doesn't act on it, and has no label for it, so give
such a field a `placeholder`. A purpose doesn't change the kind of field. The
`hint` of a `date-signed` field says "Filled in when you sign", in the viewer's language.

An empty field shows its `placeholder`, or else the name of its purpose. Text fields, dropdowns,
signature fields and image fields show one; checkboxes, radio buttons and list boxes don't. While people
fill in the form, only the user's own empty fields show it, and never one with a mark drawn in it. It
appears as you wrote it, in no other language. The PDF, a copy and an
[import](#copy-a-design-to-another-document) keep the purpose, the placeholder and the format, and other PDF
apps ignore the first two. A placeholder is never the field's value and isn't among the exported values.
Both texts are
1 to 256 characters with no space at either end, or the call throws `invalid-input`.

### Dates and times

`format` makes a text field or a dropdown take only a date or a time, and you write no script. It's stored as
Acrobat's own format: Acrobat shows its date picker on the field, and a date field made in Acrobat reads as
`FormFieldFormatDate` here. The page shows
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
year at most once, separated by spaces, `/`, `-`, `.` or `,`, and can have a time before or after it. Two
numbers can't touch, so `yyyymmdd` is refused, and so are weekdays, quoted words and any other letter.
`FormFieldFormatTime` takes a time and nothing else: hours, `:MM`, and if you like `:ss` and `tt`. `HH.MM`
and `MM` alone are refused. A pattern is at most 64 characters, and one that breaks a rule throws
`invalid-input`. No call checks one beforehand, so call `update` and show the message. Month names are
always English. For a menu of patterns,
[`fieldSettings`](#build-a-settings-panel) lists Acrobat's own: 14 for dates, from `m/d` to `m/d/yy HH:MM`,
and 4 for times.

Setting a format replaces the field's `format` and `keystroke` scripts, and undo puts them back. One call can't
set both a `format` and one of those scripts: that throws `invalid-input`. A format needs only
`doc.forms.modify`, although the PDF stores it as scripts.

The viewer recognizes a format when its script is one call of `AFDate_FormatEx`, `AFDate_Format`,
`AFTime_FormatEx` or `AFTime_Format` and nothing else. A keystroke script alone is no format. Any other
format script, such as one for a number or a percentage, reads as `FormFieldFormatOther`. To make one,
[write the script](#scripts-and-calculations): `format` doesn't take it. Clearing `FORMAT` removes it, scripts
and all.

### Scripts and calculations

A field's `actions` hold JavaScript for up to four events:

| Event | When its script runs |
| --- | --- |
| `keystroke` | On the text somebody typed, once it's entered. Acrobat runs it at each key too |
| `validate` | On the value entered, which it can refuse |
| `format` | To make the text the page shows. The value stays as it is |
| `calculate` | When another field changes, to work this one out |

Writing one needs `doc.forms.script`, which `canWriteScripts()` checks. Removing one doesn't. An event you leave
out keeps its script, and `null` removes it: `{"actions":{"validate":null}}`. These four take scripts and no
other action, or `update` throws `invalid-input`. A script's `next` is a list of more scripts to run after it. Read
them back from `actions` in the field's `fieldsJson`, where each script is wrapped in a `root` that you don't write.

This makes a field the sum of two others.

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
calculated field after it, or it uses the old result. `FormCalculationPositionStart`,
`FormCalculationPositionBefore(field)` and `FormCalculationPositionAfter(field)` are the other places to move
one to. A field leaves the order when you remove its `calculate` script or delete it, and moving one that isn't in the
order throws `not-found`.

Acrobat's own functions work in a script. This shows a number as an amount:

<!-- sample: BuildForms.kt#amount -->
```kotlin
// Two decimals, a comma between the thousands, a minus sign, and the sign in front.
val script = """AFNumber_Format(2, 0, 0, 0, "€ ", true);"""
val action = JSONObject().put("type", "javascript").put("script", script)
// The page shows € 1,234.50. The value stays 1234.5.
viewer.form(document).update(price, JSONObject().put("actions", JSONObject().put("format", action)).toString())
```

Scripts run only in a viewer with
[PDF JavaScript](plugins.md#enable-pdf-javascript), where a change that needs more than one script
fails in this version. That includes a form with two or more calculated fields, and any text field with
a date or time format or a `keystroke` script.

Without JavaScript nothing is calculated again, and a total keeps its old value. Work it out in your app then, and
write it in the same `setValues` call as the fields it depends on. For a signer who may not fill in the total,
that entry lands in `failed`: write it on your server instead, or give them the field.

> Important: A calculated value proves nothing to a server. It's worked out on the device, and an app that skips
> the script can send any number. Work it out again from the other fields before you rely on it.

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

| `control` | Draw | Write |
| --- | --- | --- |
| `TEXT` | A text box. `maxLength` is the most it takes. | The text. With `trimmed`, as for the placeholder, trim it first and write `null` when nothing is left. |
| `FLAG` | A switch | `true` or `false` |
| `NUMBER` | A number box, from `min` up | The number, or `null` for none |
| `CHOICE` | A menu of `options`. With `free`, people may type another value. | The option, or `null` |
| `CHOICES` | A list of `options` where several can be chosen | A list of values |
| `OPTIONS` | An editor for the dropdown's or list's own options | A list of `{"label":…,"value":…}` |
| `ASSIGNMENT` | A menu of `assignments` | `{"kind":"group","groupId":"buyer"}`, `{"kind":"anyone"}` or `{"kind":"unassigned"}` |
| `FORMAT` | A menu of `formatKinds`, with `datePatterns` or `timePatterns` for each | `{"kind":"date","pattern":"dd/mm/yyyy"}`, or `null` |

`label` is English. To translate it, call `viewer.i18n().t(property.labelKey, fallback = property.label)`.
`groupId` lists the ids of the groups this
user may put the field in: show each by its label from `form.groups()`, and each purpose by its label from
`form.purposes()`. When both `assignment` and `groupId` are listed, show only `assignment`: it covers the group
too. A format that reads as `FormFieldFormatOther` has no pattern to show. Say so, and offer to clear it.

## Style a widget

A box on a page is a widget, and `form.widgets(ref)` lists a field's. `form.widget(widget)` returns one, and
`form.snapshot()` every box in `widgetsJson`. Each has its `page` and `bounds`, and `fieldsJson` has the rest under
the keys below: the look, a button's `caption`, `actions`, and for a turned box its `rotation` and its `box`, the
frame before the turn. `updateWidget` takes JSON, because the look has no typed members.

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
| `hidden`, `noView`, `print` | [Flags](annotation-types.md#fields-every-kind-has): `"hidden":true` hides the box, and `"print":false` keeps it off paper. Only `updateWidget` takes them: `create` and `addWidget` ignore them without an error. |

`fontFamily` takes one of [14 names](annotation-types.md#fonts), and any other throws `invalid-input`. A new `fontColor` or
`fontSize` alone keeps the font the box has, an embedded one too. Without a `checkStyle`, or with `null`, a checkbox
draws a check and a radio button a circle. A `readOnly` flag here is the box's own and stops nobody from filling it
in: set the field's `readOnly` instead.

A signature box shows its border and background until it's signed or a mark is drawn in it. One with a mark
refuses a new look with `invalid-input`, but you can still move and resize it.

Any other angle is refused. `rect` by itself moves a turned box and keeps its turn. Acrobat's Orientation
counts the other way round, so its 90 reads as `270` here. `rotation` by itself turns the whole box about
its middle, so a wide field becomes a
tall one. To turn only what's inside and leave the box where it is, send `box` along: the box before its turn,
with the same middle and the sides swapped. No call works that out. For a field at 100, 100 that is 120 wide
and 24 high, that's
`{"rotation":90,"box":{"x":148,"y":52,"width":24,"height":120}}`. The tools place a field upright on a page that's shown turned. If you
mean to turn the pages for good, do it before you place fields.

To place fields along the page before its rotation instead, change the tool after each open, with the annotation plugin
in the viewer: `viewer.annotations(document).tools.register("""{"id": "form-text", "upright": false}""")`. For a [tool of your
own](#make-a-tool-of-your-own), list it in `toolsJson` first and then register its `id` the same way. `upright` in `toolsJson` does nothing.

Fields are always drawn above annotations. To change which box is on top, stay in design mode and call
`viewer.annotations(document).reorder(refs, position)` with the widgets' refs, one page at a time.
`FormCapability` has no call for it.

### Widget actions

`actions` in the same JSON says what a widget does on an event: `activate`, `mouseDown`, `mouseUp`,
`cursorEnter`, `cursorExit`, `focus`, `blur`, `pageOpen`, `pageClose`, `pageVisible` or
`pageInvisible`. An event you leave out keeps its action, `null` removes one, and `"actions": null` removes
them all. They run only with the [actions plugin](#buttons-and-image-fields).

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

`duplicate` makes new fields with new names, `email_2` for `email`. A copy starts empty, unless you set `values`,
which copies what's filled in too, except signatures. A button's picture counts as its value. `offset` moves
the copies, and `page` puts them on another page. A copy stays in its original's group or assignment, so the
user needs [the right to give it](#undo-events-and-permissions).

<!-- sample: BuildForms.kt#duplicate -->
```kotlin
val copy = viewer.form(document).duplicate(listOf(field), FormDuplicateOptions(offset = Point(x = 0.0, y = 32.0)))
return copy.fields.single()
```

`duplicateWidgets` copies boxes: a radio button becomes one more button of its group, and any other
box becomes a new field. Boxes of one field that you copy together become one new field.
In design mode `selection.duplicate()` does the same for the selected boxes, and selects the copies.
`viewer.annotations(document).duplicate` never copies a box: it throws `invalid-input` in design mode and
`not-found` outside it.

To give design mode a Duplicate button that copies whole fields:

<!-- sample: BuildForms.kt#duplicate-selection -->
```kotlin
val form = viewer.form(document)
val fields = form.selectedFields().map { it.fieldRef }
if (fields.isEmpty()) return
val copies = form.duplicate(fields, FormDuplicateOptions(offset = Point(x = 12.0, y = 12.0)))
viewer.annotations(document).selection.select(copies.fields.flatMap { it.widgets }.mapNotNull { it.annotationRef })
```

The result has the new `fields` and `widgets`, and `droppedJson` lists what was left out, with the [reasons
of an import](#copy-a-design-to-another-document). A field the form doesn't have throws `not-found`. One
call takes at most 10,000 fields, but copy fewer at a time: in our test on a computer, 500 fields took about
30 seconds and 2,000 about 4 minutes.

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

For some pages only, pass a list of them:

<!-- sample: BuildForms.kt#repeat-some -->
```kotlin
val pages = viewer.pages(document).map { it.page }
// Pages 3 to 8. The list counts from 0.
viewer.form(document).repeat(field, FormRepeatOptions(FormRepeatPagesList(pages.drop(2).take(6))))
```

An image field repeats as a separate field per page, so each page gets its own initials. A field
that holds a value, a checkbox and a radio group included, repeats as more boxes of the same field, so
filling in one fills in all. A repeated radio group gets `radiosInUnison`, so its buttons go together on
every page. Every box the field has on the page of its first box is repeated, at the same place as people
see the page, also on a page that's shown turned. On a smaller page it's moved in from the edge. Set
`repeatAs` to choose yourself. As boxes, pages that already show the field are skipped. As separate
fields, only the page you repeat from is, so a second call adds a second set. A signature field can't
repeat. `canRepeat(ref)` tells you beforehand. One call takes at most 2,000 pages and makes at most 10,000
boxes and fields. The result has `fields`, `widgets` and `droppedJson`, all empty when no page got anything.

| Call | What goes |
| --- | --- |
| `delete(ref)` | The field and all its boxes |
| `deleteWidget(widget)` | One box, from the page and from its field. It returns the field, which stays even with no box left, or `null` for a box in no field. |
| `removeWidget(widget, ref)` | One box leaves its field but stays on the page, in no field |

In a PDF from another app, a field and its only box can be one object. Both widget calls then throw
`invalid-input`: use `delete(ref)`.

## Copy a design to another document

`export` writes fields as JSON text: their settings, boxes, values, button pictures, scripts, actions,
calculation order and who created each. In the text, `fields` and `widgets` have an entry per field and per
box, `calculationOrder` the refs of the calculated fields, `pages` the pages they use, and `resources` each
button picture once. A field with `noExport` goes without its value or picture, and a signature field
without its signature. `import` creates them in another document.

`export(listOf(ref))` takes only the fields you name, each with its boxes on every page. It takes no pages: pass the
refs of `form.fields(FormFilter(page = page))` instead. A field the document doesn't have throws `not-found`.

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
| `attribution` | `"restore"` (default) keeps who created each field and needs `doc.forms.import`. The groups come along whatever groups the user may give, and the current user is recorded as `importedBy` in `fieldsJson`. `"stamp"` records the current user, and needs the [right to give fields](#undo-events-and-permissions) to the groups they're in, or to anyone. Without it the import throws `permission-denied`. |
| `values` | `false` leaves the fields empty, without button pictures |
| `history` | `false` keeps the import out of undo, for fields your app adds itself |

Every page the fields use must map to a page, or the import throws `invalid-input`. That includes a page a button
only goes to, so put it in your list of `pages` too. [Import and export](import-export.md) shows how to write
the page refs. An import that throws, for this or any other reason, has added nothing. These
parts are left out instead, and listed in `droppedJson` with a `reason`:

| Reason | What was left out |
| --- | --- |
| `name-conflict` | A field whose name the document already has, or that comes twice in the bundle, or that would be the parent or child of a field, such as `a.b` beside `a`. Importing a bundle twice adds nothing the second time. |
| `script-not-allowed` | A script, link or submit action, without `doc.forms.script` |
| `unsupported-action` | An action the viewer can't write |
| `unsupported-kind` | A field of an unknown kind |
| `no-field` | A box that belongs to no field |

Without `doc.forms.script`, a date or time format, an image field and the actions that only change the view
still come along: `goto`, `named`, `reset-form` and `hide`. A keystroke script of the field's own doesn't,
and a button with Acrobat's picture script on only some of its boxes loses it. `duplicate` follows the same
rule.

Imported calculated fields join the end of the calculation order, in the bundle's order. Read the result from
`form.snapshot()?.calculationOrder`.

An entry's `ref` is the field in the bundle, and `widget` is there when it's about one box. With a `field`, such as
`actions.calculate`, only that member was left out and the rest was imported. `refMapJson` in the result matches
each field's ref in the bundle, `from`, to its new one, `to`. An `opId` in the options, 1 to 255 visible ASCII
characters, names the import: it's the transaction's `id` in the `originJson` of the events.

Exporting needs `doc.forms.read` and `doc.download`. A bundle can be 50 MB, with at most 10,000 fields
and boxes together, 2,000 pages, 2,000 pictures and 16 MB of JSON beside the pictures. Past a limit,
`export` and `import` throw `invalid-input` and name it in the message. `import` checks this first, and that
the text is a bundle. The names and colors of groups aren't in it, so call `setGroups`
again. You can keep a bundle and import it after an update of the package. Whatever an older one doesn't have gets a default:
no purpose or placeholder, for instance. A format is then read from the field's scripts, and an assignment
from its group. Nothing promises that a later release reads today's bundles, so keep the PDF as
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

The report also has `acroformCreated` (the document had no form and now has one), `appearancesBaked` (how
many boxes were drawn) and `needsAppearancesCleared` (other apps no longer have to draw the fields
themselves).

`bakeAppearances` also draws each box that has no appearance of its own in the file, and redraws them
all when the form's snapshot has `needsAppearances`. It leaves buttons and signature fields alone.
Running a repair again changes nothing in the form. You can't undo a repair, or any change made before
it, so repair before the user starts editing. It sends one `FormEventResynced` and no event per field: read
the fields again on it.

## Undo, events and permissions

Each call is one undo step, an import or a repeat over many pages included. Undoing an import removes its
fields, and redo brings them back with the same refs. Undoing an import or a repeat leaves a field that changed since. A
repeat as boxes stays whole when its field changed. `observeEvents()` reports
`FormEventFieldCreated`, `FormEventFieldUpdated` and `FormEventFieldDeleted` for your own changes and for
undo. The first two carry the `field`, the third its `fieldRef`, and all have `originJson`. An import or a
copy sends one `FormEventFieldCreated` per new field. Those of an import share the `id` of the `transaction`
in `originJson`, with a `count`, so refresh once per batch. Four changes have no form event: undoing a
delete or redoing a create, `updateWidget`,
`reorderCalculations`, and changing which box is on top. Moving, resizing, turning or restyling a box by
touch or through the annotation selection counts as `updateWidget`. For the first, collect `HistoryEventUndone` from the history plugin, which covers redo too. `FormEventDesignGroupChanged` and `FormEventGroupsChanged` tell a signer
picker to update.

A tool selects the field it places, but code doesn't. To select each new field, so the user can drag it:

<!-- sample: FormDesigner.kt#select-new -->
```kotlin
val form = viewer.form(document)
val selection = viewer.annotations(document).selection
form.observeEvents().collect { event ->
    val box = (event as? FormEventFieldCreated)?.field?.widgets?.firstOrNull()?.annotationRef
    // Only design mode knows the boxes.
    if (box != null && form.isDesigning()) selection.select(listOf(box))
}
```

A new box of a field you already have needs its own call:

<!-- sample: FormDesigner.kt#select-box -->
```kotlin
// Another box of a field sends no FormEventFieldCreated, so select it here.
val added = viewer.form(document).addWidget(field, FormWidgetPlacement())
val box = added.field.widgets.last().annotationRef ?: return
viewer.annotations(document).selection.select(listOf(box))
```

| To | You need | Check |
| --- | --- | --- |
| Create, change or remove fields | `doc.forms.modify` | `canDesign()` |
| Move, turn or restyle a box, or set its caption or actions | `doc.annotate.modify` too | None: `canDesign()` doesn't check it, and a drag without it does nothing |
| Write scripts, links and submit actions | `doc.forms.script` too | `canWriteScripts()` |
| Give a field to a group other than the user's own | `fields:set-group` for that group too | `canAssign(assignment)`, `canSetGroup(id)` |
| Give a field to anyone | `fields:set-group:all` too | `canAssign(FormFieldAssignmentAnyone)` |
| Import and keep who created the fields | `doc.forms.import` too | `canRestoreAttribution()` |
