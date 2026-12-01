package com.embedpdf

import kotlinx.coroutines.delay
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The 2026-12-01 catch-up's form surface (CU-C7), through the native engine:
 * repeating a field onto more pages as boxes or as fields (#1190, D-1),
 * whether a field can be repeated, and a toggle field's `hasValuesList`.
 */
class FormRepeatTest {
    data class Opened(val viewer: PdfViewer, val document: DocumentInfo, val form: FormCapability, val pages: List<PageRef>)

    private suspend fun opened(): Opened {
        val viewer = started(ViewerConfig(interaction = true, annotation = "", form = FormConfig(), history = true))
        val document = viewer.open(Fixture.bytes("report"))
        val form = viewer.form(document)
        form.refresh()
        return Opened(viewer, document, form, viewer.pages(document).map { it.page })
    }

    private fun field(family: FormFieldFamily, name: String, page: PageRef, y: Double) =
        FormCreateFieldInput(family, name, page, Rect(40.0, y, 90.0, 30.0))

    @Test
    fun aTextFieldRepeatsOntoEveryPageAsBoxesAndUndoes() = viewerTest {
        val (viewer, document, form, pages) = opened()
        assertTrue(pages.size > 2)
        val text = form.create(field(FormFieldFamily.TEXT, "repeat_me", pages[0], 60.0))
        assertTrue(form.canRepeat(text.fieldRef))
        val result = form.repeat(text.fieldRef, FormRepeatOptions(FormRepeatPagesAll, FormRepeatAs.BOXES))
        assertEquals(pages.size - 1, result.widgets.size)
        assertEquals(pages.size, result.fields.single().widgets.size)
        assertEquals("[]", result.droppedJson)
        assertEquals(pages.size, form.field(text.fieldRef)!!.widgets.size)
        viewer.history(document).undo()
        var widgets = form.field(text.fieldRef)!!.widgets.size
        repeat(250) { if (widgets != 1) { delay(20); widgets = form.field(text.fieldRef)!!.widgets.size } }
        assertEquals(1, widgets)
        viewer.destroy()
    }

    @Test
    fun anImageFieldRepeatsAsFieldsOntoTheListedPages() = viewerTest {
        val (viewer, _, form, pages) = opened()
        val photo = form.create(field(FormFieldFamily.PUSHBUTTON, "photo", pages[0], 100.0).copy(takesImage = true))
        val listed = listOf(pages[1], pages[2])
        val result = form.repeat(photo.fieldRef, FormRepeatOptions(FormRepeatPagesList(listed), FormRepeatAs.FIELDS))
        assertEquals(2, result.fields.size)
        assertEquals(2, result.widgets.size)
        for ((copy, page) in result.fields.zip(listed)) {
            assertNotEquals(photo.fieldRef, copy.fieldRef)
            assertEquals(page, copy.widgets.single().page)
            assertEquals(FormFieldDetailPushbutton(false, true), copy.detail)
        }
        viewer.destroy()
    }

    @Test
    fun aSignatureFieldCannotRepeatAndARadioGroupSaysWhetherItListsItsValues() = viewerTest {
        val (viewer, _, form, pages) = opened()
        val signature = form.create(field(FormFieldFamily.SIGNATURE, "sign_here", pages[0], 140.0))
        assertFalse(form.canRepeat(signature.fieldRef))
        expectCode(PdfException.Code.INVALID_INPUT) { form.repeat(signature.fieldRef, FormRepeatOptions(FormRepeatPagesAll)) }
        val radio = form.create(field(FormFieldFamily.RADIO, "choice", pages[0], 180.0).copy(exportValue = "A"))
        // A group made here names its values by its buttons' on-states.
        assertFalse((radio.detail as FormFieldDetailRadio).hasValuesList)
        viewer.destroy()
    }
}
