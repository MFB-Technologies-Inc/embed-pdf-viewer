// CU-R (2026-12-29): 2026-12-18's with a merged field block added. Runtime 66a4f21c7 (runtime#164)
// adds EPDFForm_CreateMergedField; the probe makes a widget into a checkbox field through the
// bindings from the new headers, and a second call on the same widget is refused.
// CU-C1R (2026-12-18): 2026-12-14's with an entropy block added. Runtime 2efde111cd (runtime#161)
// adds FPDF_SetEntropySource; the probe sets a source, saves, and puts the OS source back
// (NULL), all through the bindings from the new headers.
// CU-C1 (2026-12-14): 2026-12-07's with a canonical export block added. Runtime 4e1acb1cf
// (runtime#154) gives EPDFDoc_ExportDictCanonicalToOwnedBuffer a sixth argument,
// skip_metadata_strings, before out_size; the probe calls it through the bindings from the
// new headers, with and without the list.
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

        // runtime#164: a merged field is one object with its widget and keeps its number.
        let widget = EPDFPage_CreateAnnot(page, FPDF_ANNOT_WIDGET as _);
        assert!(!widget.is_null(), "EPDFPage_CreateAnnot returned null");
        let rect = FS_RECTF { left: 20.0, top: 40.0, right: 120.0, bottom: 20.0 };
        assert_eq!(FPDFAnnot_SetRect(widget, &rect), 1);
        let widget_objnum = EPDFAnnot_GetObjectNumber(widget);
        FPDFPage_CloseAnnot(widget);
        assert!(widget_objnum > 0);
        let name: Vec<u16> = "agree\0".encode_utf16().collect();
        let merge = || {
            EPDFForm_CreateMergedField(
                doc,
                EPDF_FORMFIELD_FAMILY_CHECKBOX as _,
                name.as_ptr() as _,
                widget_objnum as _,
                c"Yes".as_ptr(),
            )
        };
        assert_eq!(merge(), 1);
        assert_eq!(merge(), 0, "a widget that is a field was taken again");
        let model = EPDFForm_LoadModel(doc);
        assert_eq!(EPDFForm_CountFields(model), 1);
        let index = EPDFForm_GetFieldIndexByObjNum(model, widget_objnum as _);
        assert_eq!(index, 0);
        assert_eq!(EPDFForm_CountFieldWidgets(model, index), 1);
        EPDFForm_CloseModel(model);
        println!("CreateMergedField -> 1, field and widget are object {widget_objnum}");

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

        // runtime#161: FPDF_SetEntropySource. With a source set, a save draws
        // the /ID from it; NULL puts the OS source back.
        unsafe extern "C" fn fixed(buffer: *mut u8, length: usize) -> FPDF_BOOL {
            std::ptr::write_bytes(buffer, 0x5a, length);
            ENTROPY_CALLS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            1
        }
        static ENTROPY_CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        FPDF_SetEntropySource(Some(fixed));
        let seeded = save(doc);
        FPDF_SetEntropySource(None);
        assert!(seeded.starts_with(b"%PDF-"));
        println!(
            "entropy source called {} times during a save",
            ENTROPY_CALLS.load(std::sync::atomic::Ordering::SeqCst)
        );

        // runtime#154: the canonical export takes six arguments, with
        // skip_metadata_strings before out_size. bindgen reads the new header,
        // so this only compiles against it. It works on layer documents only:
        // the first save becomes a base, a fresh layer opens over it, and the
        // catalog's number comes from the trailer's /Root.
        let text = String::from_utf8_lossy(&first);
        let root: u32 = text
            .rsplit_once("/Root ")
            .and_then(|(_, rest)| rest.split_whitespace().next())
            .and_then(|n| n.parse().ok())
            .expect("no /Root in the saved file");
        let base = EPDF_LoadMemBaseDocument(first.as_ptr() as *const _, first.len() as _, ptr::null());
        assert!(!base.is_null(), "EPDF_LoadMemBaseDocument returned null");
        let mut status = EPDFLayerOpenStatus_EPDFLayerOpenStatus_kSuccess;
        let layer = EPDFLayer_OpenLayer(base, ptr::null_mut(), ptr::null(), &mut status);
        assert!(!layer.is_null(), "EPDFLayer_OpenLayer returned null");
        let canonical = |document, objnum: u32, skip_metadata: *const std::os::raw::c_char| {
            let mut size: std::os::raw::c_ulong = 0;
            let buf = EPDFDoc_ExportDictCanonicalToOwnedBuffer(
                document, objnum, c"Pages".as_ptr(), ptr::null(), skip_metadata, &mut size);
            if buf.is_null() {
                return None;
            }
            let bytes = std::slice::from_raw_parts(buf as *const u8, size as usize).to_vec();
            EPDF_FreeBuffer(buf);
            Some(bytes)
        };
        let plain = canonical(layer, root, ptr::null()).expect("canonical export of the catalog is NULL");
        let skipping = canonical(layer, root, c"Title".as_ptr())
            .expect("canonical export with skip_metadata_strings is NULL");
        assert!(!plain.is_empty());
        assert!(canonical(layer, 999_999, ptr::null()).is_none(), "a missing object exported");
        assert!(canonical(doc, root, ptr::null()).is_none(), "a document that is no layer exported");
        println!(
            "canonical export of catalog {root}: {} bytes, {} with skip_metadata_strings",
            plain.len(),
            skipping.len()
        );
        FPDF_CloseDocument(layer);
        EPDF_ReleaseBaseDocument(base);

        FPDF_ClosePage(page);
        FPDF_CloseDocument(doc);
        FPDF_DestroyLibrary();
    }
}
