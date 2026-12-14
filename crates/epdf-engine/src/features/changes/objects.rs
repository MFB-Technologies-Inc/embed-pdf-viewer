//! Captures of the dictionaries an op writes, and putting them back
//! (`services/src/features/changes/internal/objectCaptures.ts`, over the
//! dictionary captures of `captures.ts`).
//!
//! An op captures each dictionary before it writes it (every key, and under
//! `deep` the objects the layer holds), and once it has written, the
//! dictionary as it left it, in canonical bytes: the guard. Its reverse puts
//! the dictionaries back while each still reads as the op left it.

use pdfium::Document;

use super::popup_links::{read_popup_link, restore_popup_link};
use super::record::{CapturedObject, PopupLink};
use super::undo_comparison::IGNORED_METADATA_STRINGS;
use crate::error::{EngineError, EngineErrorCode};
use crate::identity::AnnotationRef;

/// What an op is about to replace, before its guard is known
/// (`PendingCapture`): a dictionary as it is (`None`: it doesn't exist
/// yet), or a popup's parent by its link alone.
#[derive(Debug, Clone, PartialEq)]
pub struct PendingCapture {
    pub object_number: u32,
    pub deep: Vec<String>,
    pub before: Option<Vec<u8>>,
    pub popup_link: Option<PopupLink>,
}

/// One object [`capture_links_before`] captures: its number, its deep keys,
/// and for a popup's parent the parent, whose link alone the op writes.
pub type Wanted<'a> = (u32, &'a [&'a str], Option<&'a AnnotationRef>);

/// Capture each dictionary before an op writes it: every key, and under
/// `deep` (such as `/AP`) the objects the layer holds (`captureBefore`).
/// Each object once; `0` (a direct object) is passed over.
pub fn capture_before(document: &Document, objects: &[(u32, &[&str])]) -> Vec<PendingCapture> {
    let mut captured: Vec<PendingCapture> = Vec::new();
    for (object_number, deep) in objects {
        if *object_number == 0 || captured.iter().any(|c| c.object_number == *object_number) {
            continue;
        }
        captured.push(PendingCapture {
            object_number: *object_number,
            deep: deep.iter().map(|key| (*key).to_owned()).collect(),
            before: document.export_dict_raw(*object_number, &deep.join(" ")),
            popup_link: None,
        });
    }
    captured
}

/// [`capture_before`] where a popup's parent is captured by its link only:
/// what the op may change of it is its `/Popup` and the `/Open` a note
/// shares (`captureBefore` with `popupLink`).
pub fn capture_links_before(
    document: &Document,
    objects: &[Wanted<'_>],
) -> Result<Vec<PendingCapture>, EngineError> {
    let mut captured: Vec<PendingCapture> = Vec::new();
    for (object_number, deep, parent) in objects {
        if *object_number == 0 || captured.iter().any(|c| c.object_number == *object_number) {
            continue;
        }
        let deep_keys = deep.iter().map(|key| (*key).to_owned()).collect();
        captured.push(match parent {
            Some(parent) => PendingCapture {
                object_number: *object_number,
                deep: deep_keys,
                before: None,
                popup_link: Some(read_popup_link(document, parent)?),
            },
            None => PendingCapture {
                object_number: *object_number,
                deep: deep_keys,
                before: document.export_dict_raw(*object_number, &deep.join(" ")),
                popup_link: None,
            },
        });
    }
    Ok(captured)
}

/// Complete captures once the op has written: each dictionary as the op
/// left it, the guard, in canonical bytes (`captureAfter`).
pub fn capture_after(
    document: &Document,
    pending: Vec<PendingCapture>,
) -> Result<Vec<CapturedObject>, EngineError> {
    pending
        .into_iter()
        .map(|object| {
            let after = canonical(document, object.object_number).ok_or_else(|| {
                EngineError::with_message(
                    EngineErrorCode::Unknown,
                    format!("the capture of object {} failed", object.object_number),
                )
            })?;
            Ok(CapturedObject {
                object_number: object.object_number,
                deep: object.deep,
                before: object.before,
                popup_link: object.popup_link,
                after,
            })
        })
        .collect()
}

/// Take each guard again, as the dictionary reads now: for an op that
/// writes a captured dictionary once more after its captures were
/// completed (the undo of a popup's create, whose parent `restore_parent`
/// puts back after the delete).
pub fn retake_after(
    document: &Document,
    objects: &mut [CapturedObject],
) -> Result<(), EngineError> {
    for object in objects {
        object.after = canonical(document, object.object_number).ok_or_else(|| {
            EngineError::with_message(
                EngineErrorCode::Unknown,
                format!("the capture of object {} failed", object.object_number),
            )
        })?;
    }
    Ok(())
}

/// Whether every dictionary still reads exactly as the op left it
/// (`unchangedSince`).
pub fn unchanged_since(document: &Document, objects: &[CapturedObject]) -> bool {
    objects
        .iter()
        .all(|object| canonical(document, object.object_number).as_ref() == Some(&object.after))
}

/// Put every dictionary back as it was before the op, a popup's parent by
/// its link only (one the op made is left as it is: nothing reaches it any
/// more), and answer the captures that redo the op: each dictionary as it
/// was just before, and as the revert left it (`revertObjects`). The
/// imports run in the change's layer transaction.
pub fn revert_objects(
    document: &Document,
    objects: &[CapturedObject],
) -> Result<Vec<CapturedObject>, EngineError> {
    let redo = revert_objects_pending(document, objects)?;
    capture_after(document, redo)
}

/// [`revert_objects`], answering the redo's captures before the guard is
/// taken, for a revert that writes once more before it is done: an outline
/// item counts its ancestors again (`revertObjects`, then `captureAfter`).
pub fn revert_objects_pending(
    document: &Document,
    objects: &[CapturedObject],
) -> Result<Vec<PendingCapture>, EngineError> {
    let keys: Vec<Vec<&str>> =
        objects.iter().map(|object| object.deep.iter().map(String::as_str).collect()).collect();
    let wanted: Vec<Wanted<'_>> = objects
        .iter()
        .zip(&keys)
        .map(|(object, deep)| {
            let parent = object.popup_link.as_ref().map(|link| &link.parent);
            (object.object_number, deep.as_slice(), parent)
        })
        .collect();
    let redo = capture_links_before(document, &wanted)?;
    for object in objects {
        if let Some(saved) = &object.popup_link {
            let current = redo
                .iter()
                .find(|redo| redo.object_number == object.object_number)
                .and_then(|redo| redo.popup_link.as_ref())
                .ok_or_else(|| {
                    EngineError::with_message(
                        EngineErrorCode::Unknown,
                        "missing popup link for redo",
                    )
                })?;
            restore_popup_link(document, saved, current)?;
            continue;
        }
        let Some(before) = &object.before else { continue };
        if !document.import_dict_raw(before) {
            return Err(EngineError::with_message(
                EngineErrorCode::Unknown,
                "EPDFDoc_ImportDictRaw refused a capture",
            ));
        }
    }
    Ok(redo)
}

/// The dictionary's canonical bytes, `None` when there is none at that
/// number (`canonicalDict` with no deep or skipped keys), without the last
/// editor (`IGNORED_METADATA_STRINGS`).
fn canonical(document: &Document, object_number: u32) -> Option<Vec<u8>> {
    document.export_dict_canonical(object_number, "", "", IGNORED_METADATA_STRINGS)
}
