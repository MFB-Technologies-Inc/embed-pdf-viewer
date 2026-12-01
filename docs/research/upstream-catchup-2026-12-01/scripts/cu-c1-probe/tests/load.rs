// CU-C1 (2026-12-01) probe, 2026-11-30's with two calls added: the library pdfium-sys links
// (PDF_RUNTIME_LIB_DIR) initialises, makes a document, and answers the fork exports
// runtime 7f399f838 renamed or added. Runtime 42f70f654 (runtime#139) adds
// EPDFForm_HasFieldValuesList and gives EPDFForm_AttachWidget an export_value
// parameter; the probe calls both through the bindings generated from the new
// headers. A wasm32 library on the old prototype fails the link's signature check;
// natively the call only shows the symbol resolves.
use pdfium_sys_probe::*;
use std::ptr;

#[test]
fn library_loads_and_the_fork_exports_answer() {
    unsafe {
        FPDF_InitLibrary();
        let doc = FPDF_CreateNewDocument();
        assert!(!doc.is_null(), "FPDF_CreateNewDocument returned null");
        let page = FPDFPage_New(doc, 0, 612.0, 792.0);
        assert!(!page.is_null());
        assert_eq!(FPDF_GetPageCount(doc), 1);

        // EPDFDoc_GetDrawings (was EPDFDoc_GetStampDrawings): a new document
        // has no drawings.
        assert_eq!(EPDFDoc_GetDrawings(doc, ptr::null_mut(), 0), 0);

        // A stamp: no drawing yet, and no MK icon (only push buttons have one).
        let annot = FPDFPage_CreateAnnot(page, FPDF_ANNOT_STAMP as _);
        assert!(!annot.is_null(), "FPDFPage_CreateAnnot returned null");
        let drawing = EPDFAnnot_GetDrawing(annot);
        let has_icon = EPDFAnnot_HasMKIcon(annot, 0);
        let icon = EPDFAnnot_GetMKIcon(annot, 0);
        let cleared = EPDFAnnot_ClearMKIcon(annot, 0);
        assert_eq!(drawing, 0);
        assert_eq!(has_icon, 0);
        assert_eq!(icon, 0);
        FPDFPage_CloseAnnot(annot);

        // runtime#139: a document without a form has a model with no fields, and
        // EPDFForm_HasFieldValuesList is false for a field index it lacks.
        let model = EPDFForm_LoadModel(doc);
        assert!(!model.is_null(), "EPDFForm_LoadModel returned null");
        assert_eq!(EPDFForm_CountFields(model), 0);
        let listed = EPDFForm_HasFieldValuesList(model, 0);
        assert_eq!(listed, 0);
        EPDFForm_CloseModel(model);
        // EPDFForm_AttachWidget with six arguments (export_value is new): object
        // number 0 is refused before anything is read.
        let attached = EPDFForm_AttachWidget(doc, 0, 0, ptr::null(), ptr::null(), 0);
        assert_eq!(attached, 0);

        // EPDFText_GetPageGeometry: an empty page has no glyphs.
        let text_page = FPDFText_LoadPage(page);
        assert!(!text_page.is_null());
        assert_eq!(FPDFText_CountChars(text_page), 0);
        let written = EPDFText_GetPageGeometry(text_page, 0, 0, ptr::null_mut());
        FPDFText_ClosePage(text_page);
        println!(
            "GetDrawing -> {drawing}; HasMKIcon -> {has_icon}; GetMKIcon -> {icon}; \
             ClearMKIcon -> {cleared}; GetPageGeometry(empty) -> {written}; \
             HasFieldValuesList -> {listed}; AttachWidget(0, 0) -> {attached}"
        );
        assert!(written <= 0);

        FPDF_ClosePage(page);
        FPDF_CloseDocument(doc);
        FPDF_DestroyLibrary();
    }
}
