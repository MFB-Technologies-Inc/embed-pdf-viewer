package com.embedpdf

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The 2026-11-30 catch-up's form surface (CU-C8), through the native engine:
 * a field's assignment (#1166), placeholder (#1173) and image field (#1177);
 * assigning fields and the design assignment; design mode and the layer's
 * mode; the purposes; the value checks and prefill; a picture put into an
 * image field through the plugin (#1178); the new look settings and settings
 * controls; and a lent widget's placeholder and outline.
 */
class FormAssignmentTest {
    data class Opened(val viewer: PdfViewer, val document: DocumentInfo, val form: FormCapability, val page: PageRef)

    private suspend fun opened(): Opened {
        val viewer = started(ViewerConfig(interaction = true, annotation = "", form = FormConfig()))
        val document = viewer.open(Fixture.bytes("report"))
        val form = viewer.form(document)
        form.refresh()
        return Opened(viewer, document, form, viewer.pages(document)[0].page)
    }

    private fun field(family: FormFieldFamily, name: String, page: PageRef, y: Double, height: Double = 24.0) =
        FormCreateFieldInput(family, name, page, Rect(40.0, y, 120.0, height))

    private val anyone = FormFieldAssignmentAnyone
    private val unassigned = FormFieldAssignmentUnassigned

    @Test
    fun assignmentPlaceholderAndImageFieldAreWrittenReadAndSaved() = viewerTest {
        val (viewer, document, form, page) = opened()
        val initials = form.create(
            field(FormFieldFamily.TEXT, "initials", page, 60.0).copy(assignment = anyone, placeholder = "Your initials"),
        )
        assertEquals(anyone, initials.assignment)
        assertNull(initials.groupId)
        assertEquals("Your initials", initials.placeholder)
        assertNull(initials.lockedBy)
        val dana = form.create(field(FormFieldFamily.TEXT, "dana", page, 100.0).copy(assignment = FormFieldAssignmentGroup("dana")))
        assertEquals(FormFieldAssignmentGroup("dana"), dana.assignment)
        assertEquals("dana", dana.groupId)
        val photo = form.create(
            field(FormFieldFamily.PUSHBUTTON, "photo", page, 140.0, 90.0).copy(takesImage = true, layout = FormWidgetLayout.IMAGE),
        )
        assertEquals(FormFieldDetailPushbutton(false, true), photo.detail)
        expectCode(PdfException.Code.INVALID_INPUT) { form.update(initials.fieldRef, FormFieldPatch(placeholder = "  ")) }
        assertEquals("Initial here", form.update(initials.fieldRef, FormFieldPatch(placeholder = "Initial here")).placeholder)
        assertEquals(unassigned, form.update(dana.fieldRef, FormFieldPatch(assignment = unassigned)).assignment)
        val reopened = viewer.open(viewer.save(document))
        val again = viewer.form(reopened)
        again.refresh()
        val found = again.field(initials.fieldRef)!!
        assertEquals(anyone, found.assignment)
        assertEquals("Initial here", found.placeholder)
        assertEquals(unassigned, again.field(dana.fieldRef)?.assignment)
        assertEquals(FormFieldDetailPushbutton(false, true), again.field(photo.fieldRef)?.detail)
        assertNull(again.update(initials.fieldRef, FormFieldPatch(clear = listOf(FormFieldPatchKey.PLACEHOLDER))).placeholder)
        viewer.destroy()
    }

    @Test
    fun fieldsAreAssignedAndTheDesignAssignmentIsSetAndAnnounced() = viewerTest {
        val (viewer, _, form, page) = opened()
        val field = form.create(field(FormFieldFamily.TEXT, "name", page, 60.0))
        val events = subscribed(form.observeEvents())
        assertEquals(unassigned, form.designAssignment())
        assertTrue(form.canAssign(anyone))
        form.setDesignAssignment(anyone)
        assertEquals(anyone, form.designAssignment())
        assertNull(form.designGroup())
        val changed = events.nextMapped { it as? FormEventDesignGroupChanged }
        assertEquals(FormEventDesignGroupChanged(null, anyone), changed)
        val assigned = form.assign(listOf(field.fieldRef), FormFieldAssignmentGroup("ari"))
        assertEquals(FormFieldAssignmentGroup("ari"), assigned.single().assignment)
        val signature = form.create(field(FormFieldFamily.SIGNATURE, "sign_here", page, 120.0))
        expectCode(PdfException.Code.INVALID_INPUT) { form.assign(listOf(signature.fieldRef), anyone) }
        assertEquals(unassigned, form.field(signature.fieldRef)?.assignment)
        viewer.destroy()
    }

    @Test
    fun theLayerSaysItsModeAndTheLentWidgetItsPlaceholderAndOutline() = viewerTest {
        val (viewer, document, form, page) = opened()
        val field = form.create(field(FormFieldFamily.TEXT, "initials", page, 60.0).copy(placeholder = "Your initials"))
        val widget = field.widgets[0].annotationRef!!
        assertFalse(form.isDesigning())
        assertEquals(FormLayerMode.FILL, form.layerMode())
        val interaction = viewer.interaction(document)
        val annotations = viewer.annotations(document)
        interaction.activateTool(ToolId.FORM_EDIT)
        assertTrue(form.isDesigning())
        assertEquals(FormLayerMode.DESIGN, form.layerMode())
        annotations.refresh()
        val lent = annotations.get(widget)
        assertEquals("Your initials", lent?.placeholder?.text)
        assertNotNull(lent?.outline)
        val purposes = form.purposes()
        assertEquals(
            listOf("name", "email", "organization", "organization-title", "date-signed", "signature", "initials"),
            purposes.map { it.id },
        )
        assertTrue(purposes.all { it.label.isNotEmpty() })
        viewer.destroy()
    }

    @Test
    fun valuesAreValidatedAndPrefilled() = viewerTest {
        val (viewer, _, form, page) = opened()
        val field = form.create(field(FormFieldFamily.TEXT, "email", page, 60.0).copy(purpose = "email"))
        form.update(field.fieldRef, FormFieldPatch(required = true))
        val plain = form.validate()
        assertTrue(plain.required.any { it.fieldRef == field.fieldRef })
        assertTrue(plain.missing.any { it.fieldRef == field.fieldRef })
        val checked = form.validateValues()
        assertFalse(checked.valid)
        assertEquals(plain.required.map { it.fieldRef }, checked.required.map { it.fieldRef })
        assertTrue(checked.invalid.isEmpty())
        // The session has no identity: nothing to prefill the email with.
        val prefilled = form.prefill()
        assertTrue(prefilled.applied.isEmpty() && prefilled.failed.isEmpty())
        viewer.destroy()
    }

    @Test
    fun anImageFieldFillsAsAnImageBoxAndTakesAPictureThroughThePlugin() = viewerTest {
        val (viewer, _, form, page) = opened()
        val photo = form.create(
            field(FormFieldFamily.PUSHBUTTON, "photo", page, 200.0, 90.0).copy(takesImage = true, placeholder = "Add a photo"),
        )
        val initials = form.create(
            field(FormFieldFamily.TEXT, "initials", page, 60.0).copy(assignment = anyone, placeholder = "Your initials"),
        )
        val items = form.widgets(page)
        val image = items.single { it.fieldRef == photo.fieldRef }
        assertEquals(FormFillControlImage(false), image.control)
        val text = items.single { it.fieldRef == initials.fieldRef }
        assertEquals(anyone, text.assignment)
        assertTrue(text.yours && text.empty)
        assertEquals("Your initials", text.placeholder)
        assertEquals("#0891b2", text.accent?.color)
        assertEquals("form.fields.anyoneTintColor", text.accent?.setting)
        assertEquals(true, form.widget(Point(image.bounds.x + 10.0, image.bounds.y + 10.0), page)?.imageBox)
        assertEquals(FormFieldDetailPushbutton(true, true), form.setFieldImage(photo.fieldRef, Fixture.bytes("tiny", "png")).detail)
        expectCode(PdfException.Code.INVALID_INPUT) { form.setFieldImage(initials.fieldRef, Fixture.bytes("tiny", "png")) }
        assertEquals(FormFieldDetailPushbutton(false, true), form.setFieldImage(photo.fieldRef, null).detail)
        viewer.destroy()
    }

    @Test
    fun theLookSettingsChangeAndThePanelOffersAssignmentAndFormat() = viewerTest {
        val (viewer, _, form, page) = opened()
        val fields = form.settings().fields
        assertNull(fields.tintColor)
        assertEquals("#0891b2", fields.anyoneTintColor)
        assertEquals("rgb(31 42 68 / 0.55)", fields.placeholder)
        assertNull(fields.required)
        assertEquals("[]", form.settings().toolsJson)
        form.updateSettings(
            FormSettingsPatch(
                fields = FormFieldSettingsPatch(
                    tintColor = "#123456",
                    clearAnyoneTintColor = true,
                    placeholder = "gray",
                    required = "crimson",
                ),
                toolsJson = """[{"id":"form-text","clickCreate":{"width":90,"height":20}}]""",
            ),
        )
        val settings = form.settings()
        assertEquals("#123456", settings.fields.tintColor)
        assertNull(settings.fields.anyoneTintColor)
        assertEquals(Pair("gray", "crimson"), Pair(settings.fields.placeholder, settings.fields.required))
        assertTrue(settings.toolsJson.contains("form-text"))
        expectCode(PdfException.Code.INVALID_INPUT) { form.updateSettings(FormSettingsPatch(toolsJson = "{}")) }
        val field = form.create(field(FormFieldFamily.TEXT, "when", page, 60.0))
        val panel = form.fieldSettings(field.fieldRef)!!
        val assignment = panel.properties.single { it.control == FormSettingControl.ASSIGNMENT }
        assertTrue(assignment.assignments!!.containsAll(listOf(anyone, unassigned)))
        val format = panel.properties.single { it.control == FormSettingControl.FORMAT }
        assertEquals(listOf("date", "time"), format.formatKinds)
        assertTrue(format.datePatterns!!.isNotEmpty())
        val placeholder = panel.properties.single { it.key == "placeholder" }
        assertEquals(true, placeholder.trimmed)
        assertEquals(256u, placeholder.maxLength)
        viewer.destroy()
    }
}
