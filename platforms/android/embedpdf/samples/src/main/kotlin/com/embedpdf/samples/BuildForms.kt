package com.embedpdf.samples

import com.embedpdf.AnnotationRef
import com.embedpdf.DocumentInfo
import com.embedpdf.FormCalculationPositionEnd
import com.embedpdf.FormChoiceOptionInput
import com.embedpdf.FormConfig
import com.embedpdf.FormCreateFieldInput
import com.embedpdf.FormDuplicateOptions
import com.embedpdf.FormField
import com.embedpdf.FormFieldAssignment
import com.embedpdf.FormFieldAssignmentGroup
import com.embedpdf.FormFieldFamily
import com.embedpdf.FormFieldFormatDate
import com.embedpdf.FormFieldPatch
import com.embedpdf.FormFieldPatchKey
import com.embedpdf.FormFieldRef
import com.embedpdf.FormRepeatOptions
import com.embedpdf.FormRepeatPagesAll
import com.embedpdf.FormRepeatPagesList
import com.embedpdf.FormSettingControl
import com.embedpdf.FormSettingsPatch
import com.embedpdf.FormWidgetLayout
import com.embedpdf.FormWidgetPlacement
import com.embedpdf.PageRef
import com.embedpdf.PdfViewer
import com.embedpdf.Point
import com.embedpdf.Rect
import com.embedpdf.ToolId
import com.embedpdf.ViewerConfig
import com.embedpdf.ViewerConfigBuilder
import com.embedpdf.annotations
import com.embedpdf.form
import com.embedpdf.interaction
import org.json.JSONObject

// Building forms: placing, creating and changing fields, and moving a design between files.

/** A viewer config for an app that designs forms. */
fun formBuilderConfig(): ViewerConfig {
    // region builder-config
    val config = ViewerConfigBuilder()
        .interaction()
        // Design mode selects and moves fields through the annotation plugin.
        .annotation()
        .form(FormConfig())
        .history()
        .build()
    // endregion
    return config
}

/** Turns design mode on with a field tool, and off again. */
suspend fun switchDesignMode(viewer: PdfViewer, document: DocumentInfo, on: Boolean) {
    // region design-mode
    val hub = viewer.interaction(document)
    if (on) {
        // Each tap on an empty spot now places a text field and selects it.
        hub.activateTool(ToolId.FORM_TEXT)
    } else {
        // Back to the pointer, which fills forms in.
        hub.activateDefaultTool()
    }
    println("designing: ${viewer.form(document).isDesigning()}")
    // endregion
}

/** Gives the fields selected in design mode, and the next ones placed, to one person. */
suspend fun giveSelectionTo(viewer: PdfViewer, document: DocumentInfo, groupId: String) {
    // region give-to-signer
    val form = viewer.form(document)
    val signer: FormFieldAssignment = FormFieldAssignmentGroup(groupId)
    if (!form.canAssign(signer)) return
    form.assign(form.selectedFields().map { it.fieldRef }, signer)
    // Fields placed with a tool from now on are this person's too.
    form.setDesignAssignment(signer)
    // endregion
}

/** Creates a dropdown and a radio group of two buttons. */
suspend fun createChoices(viewer: PdfViewer, document: DocumentInfo, page: PageRef) {
    // region choices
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
    // endregion
}

/** Creates an image field, and a button that resets the form. */
suspend fun createButtons(viewer: PdfViewer, document: DocumentInfo, page: PageRef) {
    // region buttons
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
    // endregion
}

/** Changes settings, removes one, and replaces a dropdown's options. */
suspend fun changeFieldSettings(viewer: PdfViewer, document: DocumentInfo, comments: FormFieldRef, country: FormFieldRef) {
    // region change-field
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
    // endregion
}

/** Creates a date field. */
suspend fun createDateField(viewer: PdfViewer, document: DocumentInfo, page: PageRef): FormField {
    // region date-field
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
    // endregion
}

/** Makes one field the sum of two others, calculated last. */
suspend fun calculateTotal(viewer: PdfViewer, document: DocumentInfo, total: FormFieldRef) {
    // region calculate
    val form = viewer.form(document)
    if (!form.canWriteScripts()) return
    val script = """AFSimple_Calculate("SUM", ["price", "shipping"]);"""
    val action = JSONObject().put("type", "javascript").put("script", script)
    val patch = JSONObject().put("readOnly", true).put("actions", JSONObject().put("calculate", action))
    form.update(total, patch.toString())
    // A field with a calculate script joins the order; this one runs after the fields it reads.
    form.reorderCalculations(listOf(total), FormCalculationPositionEnd)
    // endregion
}

/** Adds a field tool of the app's own, before a document opens. */
suspend fun openWithVatTool(viewer: PdfViewer, first: DocumentInfo, bytes: ByteArray): DocumentInfo {
    // region own-tool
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
    // endregion
}

/** Reads what a settings panel for a field shows. */
suspend fun describeSettingsPanel(viewer: PdfViewer, document: DocumentInfo, field: FormFieldRef) {
    // region settings-panel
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
    // endregion
}

/** Moves a widget, gives it a look and turns it. */
suspend fun restyleWidget(viewer: PdfViewer, document: DocumentInfo, widget: AnnotationRef) {
    // region widget-look
    val form = viewer.form(document)
    form.updateWidget(widget, """{"rect":{"x":72,"y":120,"width":200,"height":24}}""")
    form.updateWidget(widget, """{"color":"#2563eb","strokeWidth":1,"interiorColor":null,"fontSize":11,"textAlign":"right"}""")
    // A quarter turn clockwise.
    form.updateWidget(widget, """{"rotation":90}""")
    // endregion
}

/** Asks for initials on every page. */
suspend fun askForInitials(viewer: PdfViewer, document: DocumentInfo, page: PageRef) {
    // region initials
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
    // endregion
}

/** Copies a field below itself. */
suspend fun copyFieldBelow(viewer: PdfViewer, document: DocumentInfo, field: FormFieldRef): FormField {
    // region duplicate
    val copy = viewer.form(document).duplicate(listOf(field), FormDuplicateOptions(offset = Point(x = 0.0, y = 32.0)))
    return copy.fields.single()
    // endregion
}

/** Copies a form's design into another document. */
suspend fun copyDesign(viewer: PdfViewer, template: DocumentInfo, target: DocumentInfo) {
    // region copy-design
    // JSON text: keep it in a file or a database, or import it right away.
    val bundle = viewer.form(template).export()
    val result = viewer.form(target).import(bundle, """{"pages":"by-position","attribution":"stamp"}""")
    println("${result.fields.size} fields copied")
    // Each entry has the `reason` it was left out.
    println("left out: ${result.droppedJson}")
    // endregion
}

/** Fixes a form that other apps read differently. */
suspend fun repairForm(viewer: PdfViewer, document: DocumentInfo) {
    // region repair
    val report = JSONObject(viewer.form(document).repair(bakeAppearances = true))
    println("${report.getInt("fieldsLinked")} fields and ${report.getInt("widgetsLinked")} widgets linked")
    println("${report.getInt("fieldsUnrepairable")} fields can't be repaired")
    // endregion
}

/** Creates fields with the settings only JSON has. */
suspend fun createFromJson(viewer: PdfViewer, document: DocumentInfo, page: PageRef) {
    // region json-fields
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
    // endregion
}

/** Shows a field's number as an amount in euros. */
suspend fun showAsAmount(viewer: PdfViewer, document: DocumentInfo, price: FormFieldRef) {
    // region amount
    // Two decimals, a comma between the thousands, a minus sign, and the sign in front.
    val script = """AFNumber_Format(2, 0, 0, 0, "€ ", true);"""
    val action = JSONObject().put("type", "javascript").put("script", script)
    // The page shows € 1,234.50. The value stays 1234.5.
    viewer.form(document).update(price, JSONObject().put("actions", JSONObject().put("format", action)).toString())
    // endregion
}

/** Gives the signing date another pattern, for documents opened from now on. */
suspend fun setSigningDatePattern(viewer: PdfViewer, document: DocumentInfo) {
    // region date-tool
    viewer.form(document).updateSettings(
        FormSettingsPatch(
            toolsJson = """[{"id":"signer-date-signed","field":{"format":{"kind":"date","pattern":"dd/mm/yyyy"}}}]""",
        ),
    )
    // endregion
}

/** Copies what's selected in design mode and selects the copies. */
suspend fun duplicateSelection(viewer: PdfViewer, document: DocumentInfo) {
    // region duplicate-selection
    val form = viewer.form(document)
    val fields = form.selectedFields().map { it.fieldRef }
    if (fields.isEmpty()) return
    val copies = form.duplicate(fields, FormDuplicateOptions(offset = Point(x = 12.0, y = 12.0)))
    viewer.annotations(document).selection.select(copies.fields.flatMap { it.widgets }.mapNotNull { it.annotationRef })
    // endregion
}

/** Repeats a field on pages 3 to 8. */
suspend fun repeatOnSomePages(viewer: PdfViewer, document: DocumentInfo, field: FormFieldRef) {
    // region repeat-some
    val pages = viewer.pages(document).map { it.page }
    // Pages 3 to 8. The list counts from 0.
    viewer.form(document).repeat(field, FormRepeatOptions(FormRepeatPagesList(pages.drop(2).take(6))))
    // endregion
}
