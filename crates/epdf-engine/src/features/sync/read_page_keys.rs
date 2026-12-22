//! The key of every annotation of one page
//! (`packages/engine/services/src/features/sync/internal/readPageKeys.ts`).

use std::collections::HashMap;

use crate::error::{EngineError, EngineErrorCode};
use crate::features::annotation::read::record::annotation_ref_of;
use crate::features::annotation::subtype::AnnotationSubtype;
use crate::identity::{PageObjectNumber, PageRef};
use crate::sync::records::SyncKeyAssignment;
use crate::sync::types::SyncKey;

/// The key of every annotation of the page at `page_index`, read as the
/// page is now: read before anything changes the page, it is the file as
/// opened. An annotation's key is its `/NM` on its page, or its ref when it
/// has none, or shares it with another annotation of its page. Widgets and
/// kinds the engine doesn't model have none. Read from the page's
/// dictionary: the page is not loaded.
pub(crate) fn read_page_keys(
    document: &pdfium::Document,
    page_index: u32,
    page: PageObjectNumber,
) -> Result<Vec<SyncKeyAssignment>, EngineError> {
    #[cfg(feature = "call-count")]
    super::probe::key_read(page.get().into())?;
    let count = document.raw_annotation_count(page_index).ok_or_else(|| {
        EngineError::with_message(
            EngineErrorCode::Unknown,
            // `raw_annotation_count` is `None` for a negative count, which PDFium gives only as -1.
            format!("EPDFPage_GetAnnotCountRaw returned -1 for page {}", page.get()),
        )
    })?;
    let mut entries = Vec::new();
    let mut names: HashMap<String, u32> = HashMap::new();
    for index in 0..count {
        let Some(annotation) = document.raw_annotation(page_index, index) else { continue };
        let nm = annotation.string_value("NM").ok().flatten();
        if let Some(nm) = &nm {
            *names.entry(nm.clone()).or_default() += 1;
        }
        let subtype = AnnotationSubtype::from_code(annotation.subtype_code());
        let synced = !matches!(subtype, AnnotationSubtype::Widget | AnnotationSubtype::Unsupported);
        entries.push((annotation_ref_of(document, &annotation, page, index), nm, synced));
    }
    Ok(entries
        .into_iter()
        .filter(|(_, _, synced)| *synced)
        .map(|(reference, nm, _)| {
            let key = match nm {
                Some(name) if names.get(&name) == Some(&1) => {
                    SyncKey::Named { page: PageRef::new(page), name }
                }
                _ => SyncKey::Base { annotation_ref: reference.clone() },
            };
            SyncKeyAssignment { reference, key: Some(key) }
        })
        .collect())
}
