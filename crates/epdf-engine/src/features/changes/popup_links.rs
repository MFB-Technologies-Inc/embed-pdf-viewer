//! A popup's link as its parent holds it, read before an op and put back by
//! its revert (`services/src/features/changes/internal/popupLinks.ts`,
//! #1239).
//!
//! A popup's create, delete or move writes its parent's `/Popup` and, on a
//! note, the `/Open` the two share. The parent's dictionary holds more than
//! that: when a checked peer applied an edit of the note since, its last
//! editor too. Putting the whole dictionary back would rewind that editor, so
//! a revert puts back only the link and the open flag, and leaves the rest of
//! the parent as it reads.

use pdfium::{Annotation, Document};

use super::record::PopupLink;
use crate::error::{EngineError, EngineErrorCode};
use crate::features::annotation::read::record::linked_ref;
use crate::features::annotation::subtype::code::TEXT;
use crate::features::annotation::write::resolve::resolve_annotation_index_raw;
use crate::identity::AnnotationRef;

fn unknown(message: &str) -> EngineError {
    EngineError::with_message(EngineErrorCode::Unknown, message)
}

/// The annotation `reference` names, opened from its page's `/Annots`
/// without loading the page (`openAnnotRaw`).
fn open_raw<'a>(
    document: &'a Document,
    reference: &AnnotationRef,
) -> Result<Annotation<'a>, EngineError> {
    let page = reference.page();
    let page_index = (0..document.page_count())
        .find(|index| document.page_object_number_by_index(*index) == page.get())
        .ok_or_else(|| {
            EngineError::with_message(
                EngineErrorCode::NotFound,
                format!("no page with object number {page}"),
            )
        })?;
    let index = resolve_annotation_index_raw(document, page_index, reference)?;
    document
        .raw_annotation(page_index, index)
        .ok_or_else(|| unknown("an annotation is not where it was"))
}

/// The parent's side of the relationship (`readPopupLink`): the popup it
/// names and, on a note, its own `/Open`.
pub fn read_popup_link(
    document: &Document,
    parent: &AnnotationRef,
) -> Result<PopupLink, EngineError> {
    let annotation = open_raw(document, parent)?;
    let popup = linked_ref(document, &annotation, "Popup", parent.page())?;
    let open = if annotation.subtype_code() == TEXT {
        Some(annotation.boolean_value("Open").map_err(|_| unknown("reading /Open failed"))?)
    } else {
        None
    };
    Ok(PopupLink { parent: parent.clone(), popup, open })
}

/// Put back the parent's `/Popup` and any `/Open` the op changed, as `saved`
/// had them, over `current`, leaving its metadata alone
/// (`restorePopupLink`). The popup already has its `/Parent` from its own
/// restore.
pub fn restore_popup_link(
    document: &Document,
    saved: &PopupLink,
    current: &PopupLink,
) -> Result<(), EngineError> {
    let parent = open_raw(document, &saved.parent)?;
    let key = |link: &PopupLink| link.popup.as_ref().map(AnnotationRef::key);
    if key(saved) != key(current) {
        let linked = match &saved.popup {
            Some(popup) => {
                let popup = open_raw(document, popup)?;
                matches!(parent.set_linked_annotation("Popup", &popup), Ok(true))
            }
            None => matches!(parent.remove_key("Popup"), Ok(true)),
        };
        if !linked {
            return Err(unknown("failed to restore a popup link"));
        }
    }
    if let Some(open) = saved.open
        && saved.open != current.open
    {
        let restored = match open {
            None => matches!(parent.remove_key("Open"), Ok(true)),
            Some(open) => matches!(parent.set_boolean_value("Open", open), Ok(true)),
        };
        if !restored {
            return Err(unknown("failed to restore the note open flag"));
        }
    }
    Ok(())
}
