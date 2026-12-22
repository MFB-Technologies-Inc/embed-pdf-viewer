//! What a server refusal puts back
//! (`packages/engine/services/src/features/sync/internal/syncOriginal.ts`):
//! the dictionary an edit replaced, as the file had it, and the page entry
//! a delete removed, with the order of the page before it.

use std::rc::Rc;

use indexmap::IndexMap;
use serde_json::{Map, Value};

use super::journal::JournaledMap;
use super::session_view::SessionView;
use super::tracker::SyncKeys;
use super::write_plan::WritePlanInput;
use crate::error::{EngineError, EngineErrorCode};
use crate::features::annotation::appearance::AnnotationFamily;
use crate::features::annotation::write::create::AnnotationMutationMeta;
use crate::features::annotation::write::delete::promote_inline_annotations;
use crate::features::annotation::write::reorder::{
    apply_reorder, family_order, plan_reorder, read_page_stack,
};
use crate::features::annotation::write::resolve::resolve_annotation_index_raw;
use crate::features::annotation::write::update::{AppearanceAction, AppearanceOutcome};
use crate::features::changes::item::ChangeItem;
use crate::features::changes::popup_links::{read_popup_link, restore_popup_link};
use crate::features::changes::record::PopupLink;
use crate::identity::AnnotationRef;
use crate::mutation::list_position::ListPosition;
use crate::session::document::DocumentSession;
use crate::sync::key::encode_sync_key;
use crate::sync::records::SyncKeyAssignment;
use crate::sync::state::SyncShown;
use crate::sync::types::{SyncKey, SyncRecord};

/// The keys whose objects a capture of an annotation's dictionary holds
/// (`['AP', 'FS']`).
const DEEP_KEYS: &str = "AP FS";

/// An edit replaces a dictionary; a deletion also removes the page's entry
/// (`SyncOriginal`).
#[derive(Debug, Clone)]
pub(crate) struct SyncOriginal {
    pub reference: AnnotationRef,
    /// Only a key without a confirmed row can fall back to the file's
    /// dictionary.
    pub file: Option<FileOriginal>,
    pub removed: Option<RemovedOriginal>,
}

/// The file's own dictionary of an annotation (`SyncOriginal.file`).
#[derive(Debug, Clone)]
pub(crate) struct FileOriginal {
    pub shown: SyncShown,
    /// What `shown` takes in a request.
    pub manifest_bytes: u64,
    pub object_number: u32,
    pub dictionary: Vec<u8>,
}

/// A page entry a delete removed (`SyncOriginal.removed`). Every deletion
/// outstanding on a page shares one `positions`: the order before the first
/// of them.
#[derive(Debug, Clone)]
pub(crate) struct RemovedOriginal {
    pub capture: Vec<u8>,
    pub positions: Rc<IndexMap<String, usize>>,
}

fn unknown(message: impl Into<String>) -> EngineError {
    EngineError::with_message(EngineErrorCode::Unknown, message)
}

/// `shown` as a request carries it, for its size.
pub(crate) fn shown_value(shown: &SyncShown) -> Value {
    let mut fields = Map::new();
    fields.insert("data".into(), Value::Object(shown.data.clone()));
    fields.insert("resources".into(), Value::Object(shown.resources.clone()));
    Value::Object(fields)
}

/// The dictionary `object_number`, as an update replaces it (`exportDict`).
fn export_dict(session: &DocumentSession, object_number: u32) -> Result<Vec<u8>, EngineError> {
    session
        .document()?
        .document()
        .export_dict_raw(object_number, DEEP_KEYS)
        .ok_or_else(|| unknown(format!("the capture of object {object_number} failed")))
}

/// The file's own dictionary of the annotation `reference` names, under
/// `key`, before the first edit replaces it (`captureFileOriginal`).
pub(crate) fn capture_file_original(
    session: &DocumentSession,
    reference: &AnnotationRef,
    view: &SessionView<'_>,
    key: &str,
) -> Result<FileOriginal, EngineError> {
    let owned = session.document()?;
    let document = owned.document();
    let page = reference.page();
    if let AnnotationRef::BaseIndex { .. } = reference {
        promote_inline_annotations(document, owned.page_index(page)?, page)?;
    }
    let shown = view
        .shown_of_key_checked(key)?
        .ok_or_else(|| unknown(format!("sync: cannot capture {key}")))?;
    let object_number = match reference {
        AnnotationRef::ObjectNumber { annot, .. } => *annot,
        AnnotationRef::BaseIndex { base_index, .. } => {
            document.layer_birth_object_number(page.get(), *base_index).unwrap_or(0)
        }
        _ => return Err(unknown(format!("sync: cannot capture {key}"))),
    };
    let manifest_bytes = crate::features::transfer::limits::manifest_bytes_of(&shown_value(&shown));
    Ok(FileOriginal {
        shown,
        manifest_bytes,
        object_number,
        dictionary: export_dict(session, object_number)?,
    })
}

/// A delete is about to remove `members`: keep each page entry as it
/// leaves, provisional edits included (`captureRemovals`). All outstanding
/// deletions on a page share the order before the first one.
pub(crate) fn capture_removals(
    session: &DocumentSession,
    originals: &mut JournaledMap<String, SyncOriginal>,
    members: &[Value],
    view: &SessionView<'_>,
) -> Result<(), EngineError> {
    let owned = session.document()?;
    let document = owned.document();
    let mut positions: Option<Rc<IndexMap<String, usize>>> = None;
    for member in members {
        let Some(reference) = crate::features::transfer::export_selection::ref_of(member) else {
            continue;
        };
        let Some(key) = view.shown_key_of(&reference)? else { continue };
        // A confirmed row supplies the values, but only the PDF knows the
        // object number and the position that earlier undo entries still
        // refer to.
        let original = originals.get(&key).cloned().unwrap_or(SyncOriginal {
            reference: reference.clone(),
            file: None,
            removed: None,
        });
        let page = reference.page();
        let page_index = owned.page_index(page)?;
        if positions.is_none() {
            positions = originals
                .values()
                .filter_map(|saved| saved.removed.as_ref().map(|removed| (saved, removed)))
                .find(|(saved, _)| saved.reference.page() == page)
                .map(|(_, removed)| removed.positions.clone());
        }
        let shared = match &positions {
            Some(shared) => shared.clone(),
            None => {
                let stack = read_page_stack(document, page_index, page)?;
                let order = family_order(&stack, AnnotationFamily::Annotations);
                let shared: Rc<IndexMap<String, usize>> = Rc::new(
                    order.iter().enumerate().map(|(index, entry)| (entry.key(), index)).collect(),
                );
                positions = Some(shared.clone());
                shared
            }
        };
        let index = resolve_annotation_index_raw(document, page_index, &reference)?;
        let capture = document
            .export_annotations_raw(page_index, &[index])
            .ok_or_else(|| unknown("the capture of annotations failed"))?;
        originals.set(
            key,
            SyncOriginal {
                removed: Some(RemovedOriginal { capture, positions: shared }),
                ..original
            },
        );
    }
    Ok(())
}

fn same(left: Option<&AnnotationRef>, right: Option<&AnnotationRef>) -> bool {
    left.map(AnnotationRef::key) == right.map(AnnotationRef::key)
}

fn ref_at(annotation: &Map<String, Value>, field: &str) -> Option<AnnotationRef> {
    serde_json::from_value(annotation.get(field)?.clone()).ok()
}

/// Put back only the annotation `record` names. Other annotations can have
/// moved, disappeared or acquired new refs (`restoreOriginal`). `None` when
/// the document shows the original already.
pub(crate) fn restore_original(
    input: &WritePlanInput<'_, '_>,
    record: &SyncRecord,
) -> Result<Option<ChangeItem>, EngineError> {
    let WritePlanInput { session, keys, view, .. } = *input;
    let record_key = record.key().ok_or_else(|| unknown("sync: a record with no key"))?;
    let key = encode_sync_key(record_key);
    let original = input
        .store
        .borrow()
        .originals
        .as_ref()
        .and_then(|originals| originals.get(&key).cloned())
        .ok_or_else(|| unknown(format!("sync: missing original of {key}")))?;
    let SyncOriginal { reference, file, removed } = original;
    let at_file = record.rev().is_some_and(|rev| rev.n == 0.0);
    if at_file && file.is_none() {
        return Err(unknown(format!("sync: missing file dictionary of {key}")));
    }
    let page = reference.page();
    let current = SyncKeys::ref_of_key(keys, session, &key)?;
    if current.as_ref().is_some_and(|current| !same(Some(current), Some(&reference))) {
        return Err(EngineError::with_message(
            EngineErrorCode::Conflict,
            format!("sync: another object holds {key}"),
        ));
    }
    // A local undo can put the original back before either answer arrives.
    let matches_original = || -> Result<bool, EngineError> {
        match &file {
            Some(file) => Ok(export_dict(session, file.object_number)? == file.dictionary),
            None => Ok(false),
        }
    };
    if current.is_some() && matches_original()? {
        return Ok(None);
    }
    let before = match &current {
        Some(current) => view.read(current)?,
        None => None,
    };
    let popup = before.as_ref().and_then(|before| ref_at(before, "popup"));
    let previous = before
        .as_ref()
        .filter(|before| before.get("subtype").and_then(Value::as_str) == Some("popup"))
        .and_then(|before| ref_at(before, "parent"));
    let owned = session.document()?;
    let document = owned.document();
    let page_index = owned.page_index(page)?;
    if current.is_none() {
        let removed =
            removed.as_ref().ok_or_else(|| unknown(format!("sync: missing capture of {key}")))?;
        if !document.import_annotations_raw(page_index, &removed.capture) {
            return Err(unknown("EPDFPage_ImportAnnotsRaw refused a capture"));
        }
        keys.borrow_mut().assign(&[SyncKeyAssignment {
            reference: reference.clone(),
            key: Some(record_key.clone()),
        }]);
        restore_position(session, &reference, &removed.positions)?;
    }
    // A delete after an edit captured the provisional dictionary with its
    // membership.
    if let Some(file) = &file
        && at_file
        && (current.is_some() || !matches_original()?)
        && !document.import_dict_raw(&file.dictionary)
    {
        return Err(unknown("EPDFDoc_ImportDictRaw refused a capture"));
    }

    let mut changed = vec![reference.clone()];
    let data = record.data().ok_or_else(|| unknown(format!("sync: {key} has no data")))?;
    let target = |link: &Value| -> Result<AnnotationRef, EngineError> {
        SyncKey::from_value(link)
            .and_then(|link| {
                SyncKeys::ref_of_key(keys, session, &encode_sync_key(&link)).transpose()
            })
            .transpose()?
            .ok_or_else(|| unknown(format!("sync: missing target of {key}")))
    };
    let open_raw = |reference: &AnnotationRef| -> Result<pdfium::Annotation<'_>, EngineError> {
        let index = resolve_annotation_index_raw(document, page_index, reference)?;
        document
            .raw_annotation(page_index, index)
            .ok_or_else(|| unknown("an annotation is not where it was"))
    };
    {
        let annotation = open_raw(&reference)?;
        let set_target = |field: &str, to: Option<&AnnotationRef>| -> Result<(), EngineError> {
            set_target(document, &annotation, field, to, &open_raw)
        };
        // The parent owns /Open. A popup has no independent copy of this
        // flag in sync.
        if data.get("subtype").and_then(Value::as_str) == Some("popup") {
            let parent = match data.get("parent").filter(|parent| !parent.is_null()) {
                Some(parent) => Some(target(parent)?),
                None => None,
            };
            if let Some(previous) = &previous
                && !same(Some(previous), parent.as_ref())
            {
                let link = read_popup_link(document, previous)?;
                if same(link.popup.as_ref(), Some(&reference)) {
                    let saved = PopupLink { parent: previous.clone(), popup: None, open: None };
                    restore_popup_link(document, &saved, &link)?;
                    changed.push(previous.clone());
                }
            }
            if let Some(parent) = &parent {
                let link = read_popup_link(document, parent)?;
                if !same(link.popup.as_ref(), Some(&reference)) {
                    let saved = PopupLink {
                        parent: parent.clone(),
                        popup: Some(reference.clone()),
                        open: None,
                    };
                    restore_popup_link(document, &saved, &link)?;
                    changed.push(parent.clone());
                }
                set_target("Parent", Some(parent))?;
                if let Some(shared) = link.open {
                    let open = annotation
                        .boolean_value("Open")
                        .map_err(|_| unknown("reading /Open failed"))?
                        .unwrap_or(false);
                    let desired = shared.unwrap_or(false);
                    if open != desired {
                        crate::features::annotation::write::update::write_linked_open(
                            document, page_index, page, &reference, desired, false, None,
                        )?;
                    }
                }
            }
        } else {
            // /Popup belongs to the live child's placement. Even a dangling
            // original pointer must be cleared when the child was deleted
            // independently.
            set_target("Popup", popup.as_ref())?;
            let linked = match &popup {
                Some(popup) => view.read(popup)?,
                None => None,
            };
            if let Some(linked) = linked
                && linked.get("subtype").and_then(Value::as_str) == Some("popup")
                && data.get("subtype").and_then(Value::as_str) == Some("text")
                && linked.get("open") != data.get("open")
                && let Some(linked_ref) = ref_at(&linked, "ref")
            {
                let open = data.get("open").and_then(Value::as_bool).unwrap_or(false);
                crate::features::annotation::write::update::write_linked_open(
                    document,
                    page_index,
                    page,
                    &linked_ref,
                    open,
                    false,
                    None,
                )?;
                changed.push(linked_ref);
            }
        }
        if let Some(to) =
            data.get("reply").filter(|reply| reply.is_object()).and_then(|r| r.get("to"))
        {
            set_target("IRT", Some(&target(to)?))?;
        }
    }
    session.invalidate_derived();
    view.forget(page);
    let listed = crate::features::annotation::read::list::read_page_annotation_records(
        document,
        page_index,
        page,
        input.cancel,
    )?;
    let annotation = listed
        .iter()
        .find(|item| same(Some(&item.base.annotation_ref), Some(&reference)))
        .ok_or_else(|| unknown(format!("sync: failed to restore {key}")))?;
    let annotation = serde_json::to_value(annotation)
        .map_err(|e| unknown(format!("a record did not serialize: {e}")))?;
    let meta = AnnotationMutationMeta::of(&session.write_stamp()?, page, changed);
    Ok(Some(match current {
        Some(_) => ChangeItem::AnnotationsUpdate {
            page,
            annotation,
            appearance: AppearanceOutcome { action: AppearanceAction::Restored, changed: true },
            meta,
            skipped: Vec::new(),
        },
        None => ChangeItem::AnnotationsRestore { page, annotations: vec![annotation], meta },
    }))
}

/// Two deletes can each capture position zero. Move only the restored
/// member if it landed on the wrong side of another annotation
/// (`restorePosition`).
fn restore_position(
    session: &DocumentSession,
    reference: &AnnotationRef,
    positions: &IndexMap<String, usize>,
) -> Result<(), EngineError> {
    let Some(&position) = positions.get(&reference.key()) else { return Ok(()) };
    let owned = session.document()?;
    let document = owned.document();
    let page = reference.page();
    let stack = read_page_stack(document, owned.page_index(page)?, page)?;
    let order = family_order(&stack, AnnotationFamily::Annotations);
    let index = order.iter().position(|member| same(Some(member), Some(reference)));
    let mut after: Option<AnnotationRef> = None;
    for (at, member) in order.iter().enumerate() {
        let Some(&other) = positions.get(&member.key()) else { continue };
        // `findIndex` answers -1 for a member not found.
        let before_index = index.is_some_and(|index| at < index);
        let after_index = index.is_none_or(|index| at > index);
        if before_index && other > position {
            let plan = plan_reorder(
                stack,
                AnnotationFamily::Annotations,
                std::slice::from_ref(reference),
                &ListPosition::Before { before: member.clone() },
            )?;
            return apply_reorder(document, &plan);
        }
        if after_index && other < position {
            after = Some(member.clone());
        }
    }
    if let Some(after) = after {
        let plan = plan_reorder(
            stack,
            AnnotationFamily::Annotations,
            std::slice::from_ref(reference),
            &ListPosition::After { after },
        )?;
        apply_reorder(document, &plan)?;
    }
    Ok(())
}

/// Point `field` of `annotation` at `to`, or clear it, unless it already
/// does (`setTarget`).
fn set_target<'d>(
    document: &'d pdfium::Document,
    annotation: &pdfium::Annotation<'_>,
    field: &str,
    to: Option<&AnnotationRef>,
    open_raw: &dyn Fn(&AnnotationRef) -> Result<pdfium::Annotation<'d>, EngineError>,
) -> Result<(), EngineError> {
    let failed = || unknown(format!("sync: failed to restore /{field}"));
    let written = match to {
        Some(to) => {
            let current = crate::features::annotation::read::record::linked_ref(
                document,
                annotation,
                field,
                to.page(),
            )?;
            if same(current.as_ref(), Some(to)) {
                return Ok(());
            }
            let target = open_raw(to)?;
            annotation.set_linked_annotation(field, &target).map_err(|_| failed())?
        }
        None => {
            if !annotation.has_key(field).map_err(|_| failed())? {
                return Ok(());
            }
            annotation.remove_key(field).map_err(|_| failed())?
        }
    };
    if !written {
        return Err(failed());
    }
    Ok(())
}
