// CU-C1 (2026-12-07): 2026-12-01's with a save block added. Runtime d70edea37 (runtime#140)
// draws the new half of the trailer's /ID from the secure random source (getrandom on Linux,
// the host's crypto.getRandomValues through an EM_JS function in wasm). Two saves of the
// same document must both succeed and differ, which under node also shows the EM_JS body
// survived the emcc link. The no-crypto failure is upstream's wasm-no-web-crypto test.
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

        // runtime#140: two saves, each with a fresh secure random /ID.
        let save = |doc| {
            let mut size: std::os::raw::c_ulong = 0;
            let buf = EPDF_SaveDocumentToOwnedBuffer(doc, 0, &mut size);
            assert!(!buf.is_null(), "EPDF_SaveDocumentToOwnedBuffer returned null");
            let bytes = std::slice::from_raw_parts(buf as *const u8, size as usize).to_vec();
            EPDF_FreeBuffer(buf);
            bytes
        };
        let first = save(doc);
        let second = save(doc);
        assert!(first.starts_with(b"%PDF-"));
        assert_ne!(first, second, "two saves wrote the same /ID");
        println!("save sizes {} and {}, bytes differ", first.len(), second.len());

        FPDF_ClosePage(page);
        FPDF_CloseDocument(doc);
        FPDF_DestroyLibrary();
    }
}
