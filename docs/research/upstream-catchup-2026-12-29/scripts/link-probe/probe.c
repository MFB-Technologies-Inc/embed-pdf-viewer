// CU-R (2026-12-29): links one runtime slice through its C headers and, where the slice can run,
// makes a widget a merged field (runtime#164). Built by link-probe.sh. Exit code 0 when every check holds.
#include <stdint.h>
#include <stdio.h>

#include "epdf_annot.h"
#include "epdf_form.h"
#include "fpdf_annot.h"
#include "fpdf_edit.h"
#include "fpdfview.h"

int main(void) {
  FPDF_InitLibrary();
  FPDF_DOCUMENT doc = FPDF_CreateNewDocument();
  FPDF_PAGE page = FPDFPage_New(doc, 0, 612, 792);
  FPDF_ANNOTATION annot = EPDFPage_CreateAnnot(page, FPDF_ANNOT_WIDGET);
  FS_RECTF rect = {20, 40, 120, 20};
  FPDFAnnot_SetRect(annot, &rect);
  uint32_t widget = EPDFAnnot_GetObjectNumber(annot);
  FPDFPage_CloseAnnot(annot);

  const unsigned short name[] = {'a', 0};
  int first = EPDFForm_CreateMergedField(doc, EPDF_FORMFIELD_FAMILY_TEXT, name, widget, NULL);
  // The widget is a field now, so a second call must refuse it.
  int second = EPDFForm_CreateMergedField(doc, EPDF_FORMFIELD_FAMILY_TEXT, name, widget, NULL);

  EPDF_FORM_MODEL model = EPDFForm_LoadModel(doc);
  int fields = EPDFForm_CountFields(model);
  int index = EPDFForm_GetFieldIndexByObjNum(model, widget);
  int widgets = index < 0 ? -1 : EPDFForm_CountFieldWidgets(model, index);
  EPDFForm_CloseModel(model);

  printf("first=%d second=%d widget=%u fields=%d widgets=%d\n", first, second, widget, fields, widgets);
  FPDF_ClosePage(page);
  FPDF_CloseDocument(doc);
  FPDF_DestroyLibrary();
  return !(widget > 0 && first == 1 && second == 0 && fields == 1 && index == 0 && widgets == 1);
}
