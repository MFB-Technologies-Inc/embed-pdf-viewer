// CU-C1R (2026-12-18): copied from ../../upstream-catchup-2026-12-14/scripts/cu-c1-probe/src/lib.rs, unchanged but for this line.
// CU-C1 probe: links pdfium-sys against the libembedpdf named by
// PDF_RUNTIME_LIB_DIR / EMBEDPDF_FORK_TARGET and exercises it.
pub use pdfium_sys::*;
