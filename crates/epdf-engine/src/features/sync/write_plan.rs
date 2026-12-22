//! A plan's writes, in order, in the job's transaction
//! (`packages/engine/services/src/features/sync/internal/writeSyncPlan.ts`).

use std::cell::RefCell;

use serde_json::{Map, Value};

use super::original::restore_original;
use super::record_store::SyncRecordStore;
use super::session_view::SessionView;
use super::tracker::SyncKeys;
use super::watch::AnnotationWriteWatch;
use crate::cancel::CancelToken;
use crate::error::{EngineError, EngineErrorCode};
use crate::features::annotation::vocabulary::AnnotationReplyType;
use crate::features::annotation::write::context::AnnotationWriteContext;
use crate::features::annotation::write::create::{
    BatchAttribution, BatchCreate, BatchLinkTarget, CreateServices, ExactAttribution,
    RestoredAttribution, create_batch,
};
use crate::features::annotation::write::prepare::{DraftResources, prepare_create};
use crate::features::annotation::write::update::{
    UpdateRequest, UpdateServices, update_annotation,
};
use crate::features::changes::item::ChangeItem;
use crate::identity::{AnnotationRef, PageObjectNumber};
use crate::session::document::DocumentSession;
use crate::sync::key::{encode_sync_key, page_of_sync_key};
use crate::sync::plan::SyncWrite;
use crate::sync::records::SyncKeyAssignment;
use crate::sync::types::{SyncKey, SyncRecord};

/// A record's appearance bytes and file bytes, each its own copy.
type RecordBytes = (Option<Vec<u8>>, Option<Vec<u8>>);

/// One write sync made, as its change item says, and the session whose
/// record it shows (`SyncWritten`).
#[derive(Debug, Clone)]
pub(crate) struct SyncWritten {
    pub session: String,
    pub item: ChangeItem,
}

/// What the writes use besides the document.
pub(crate) struct WriteServices<'a> {
    pub fonts: Option<&'a crate::features::fonts::FontRegistry>,
    pub clock: &'a dyn crate::clock::Clock,
    pub ids: &'a dyn crate::ids::IdSource,
    pub watch: Option<&'a AnnotationWriteWatch>,
}

/// What to write (`SyncPlanWriteInput`).
pub(crate) struct WritePlanInput<'a, 'v> {
    pub session: &'a DocumentSession,
    pub keys: &'a RefCell<SyncKeys>,
    /// The tracker's records: the originals a refusal puts back
    /// (`table.originalOf`).
    pub store: &'a RefCell<SyncRecordStore>,
    pub view: &'a SessionView<'v>,
    pub writes: &'a [SyncWrite],
    /// Incoming records that could write later, once their parent or owner
    /// is known.
    pub to_validate: &'a [SyncRecord],
    /// The session to credit for removing the annotation with this key.
    pub session_of: &'a dyn Fn(&str) -> String,
    /// The bytes of a resource a record names.
    pub bytes_of: &'a dyn Fn(&str) -> Option<Vec<u8>>,
    /// An edit is about to replace this annotation (the watch's
    /// `changing`, which the tracker's own writes call directly).
    pub changing: &'a dyn Fn(&AnnotationRef) -> Result<(), EngineError>,
    /// A delete is about to remove these members (the watch's `removing`
    /// originals, called directly as `changing` is).
    pub removing: &'a dyn Fn(&[Value]) -> Result<(), EngineError>,
    /// A recreated object has no native capture to put it back in the page
    /// stack (`placeCreated`).
    pub place_created: &'a dyn Fn(&str, &AnnotationRef),
    pub services: WriteServices<'a>,
    pub cancel: &'a CancelToken,
}

/// The fields an update writes as its record's attribution, not as values
/// of the patch (`ATTRIBUTION_FIELDS`).
const ATTRIBUTION_FIELDS: [&str; 8] = [
    "author",
    "createdAt",
    "modifiedAt",
    "userId",
    "createdBy",
    "modifiedBy",
    "groupId",
    "importedBy",
];

fn unknown(message: String) -> EngineError {
    EngineError::with_message(EngineErrorCode::Unknown, message)
}

/// A plan's writes, in order, in the job's transaction (`writeSyncPlan`).
/// None is a local change: each writes the attribution its record carries,
/// keeps no undo, and checks no name, since two devices may give one name
/// at once. An update that would write what the document shows already
/// writes nothing.
pub(crate) fn write_sync_plan(
    input: WritePlanInput<'_, '_>,
) -> Result<Vec<SyncWritten>, EngineError> {
    let WritePlanInput { session, keys, view, cancel, .. } = input;
    let owned = session.document()?;
    let document = owned.document();
    let context = AnnotationWriteContext { fonts: input.services.fonts, resources: None };
    let mut written = Vec::new();

    let ref_of = |key: &SyncKey, what: &str| -> Result<AnnotationRef, EngineError> {
        SyncKeys::ref_of_key(keys, session, &encode_sync_key(key))?.ok_or_else(|| {
            unknown(format!(
                "sync: {what} {}, which the document doesn't show",
                encode_sync_key(key)
            ))
        })
    };
    // Each write takes its own copy: a write may hand its bytes on.
    let resources_of = |record: &SyncRecord,
                        unless: Option<&Map<String, Value>>|
     -> Result<RecordBytes, EngineError> {
        let mut appearance = None;
        let mut file = None;
        for (role, id) in record.resources() {
            let Some(id) = id.as_str().filter(|id| !id.is_empty()) else { continue };
            if unless.and_then(|unless| unless.get(&role)).and_then(Value::as_str) == Some(id) {
                continue;
            }
            let bytes = (input.bytes_of)(id).ok_or_else(|| {
                EngineError::with_message(
                    EngineErrorCode::InvalidArg,
                    format!("sync: no bytes for resource {id}"),
                )
                .with_details(serde_json::json!({ "field": "resources" }))
            })?;
            match role.as_str() {
                "appearance" => appearance = Some(bytes),
                "file" => file = Some(bytes),
                _ => {}
            }
        }
        Ok((appearance, file))
    };
    let box_of = |page: PageObjectNumber| crate::features::pages::visible_box_of(owned, page);

    // A malformed waiting reply would otherwise fail a later transaction
    // that supplies a perfectly valid parent. Check it before keeping it.
    for record in input.to_validate {
        cancel.check()?;
        if record.data().is_none() {
            continue;
        }
        let Some(key) = record.key() else { continue };
        let page = page_of_sync_key(key).object_number();
        let draft = draft_of_record(record, None, owned)?;
        let draft = crate::page_space::annotations::pdf_annotation_draft_of(
            draft,
            box_of(page)?,
            &mut |page| box_of(page),
        )?;
        let (appearance, file) = resources_of(record, None)?;
        prepare_create(
            draft,
            &DraftResources { appearance: appearance.as_deref(), file: file.as_deref() },
            &context,
            document,
        )?;
    }

    let stamp = session.write_stamp()?;
    for write in input.writes {
        cancel.check()?;
        let record = match write {
            SyncWrite::Remove { key, .. } => {
                let reference = ref_of(key, "a remove of")?;
                let page = reference.page();
                let page_index = owned.page_index(page)?;
                let removing = |members: &[Value]| -> Result<(), EngineError> {
                    (input.removing)(members)?;
                    match input.services.watch {
                        Some(watch) => watch.removing(owned, members),
                        None => Ok(()),
                    }
                };
                let result = crate::features::annotation::write::delete::delete_annotation(
                    document,
                    page_index,
                    &reference,
                    &|_| Ok(()),
                    &stamp,
                    cancel,
                    Some(&removing),
                )?;
                let gone: Vec<SyncKeyAssignment> = result
                    .meta
                    .changed_refs
                    .iter()
                    .map(|changed| SyncKeyAssignment { reference: changed.clone(), key: None })
                    .collect();
                keys.borrow_mut().assign(&gone);
                view.forget(page);
                written.push(SyncWritten {
                    session: (input.session_of)(&encode_sync_key(key)),
                    item: ChangeItem::AnnotationsDelete { page, meta: result.meta },
                });
                continue;
            }
            SyncWrite::Revert(record) => {
                if let Some(item) = restore_original(&input, record)? {
                    let key = record.key().map(encode_sync_key).unwrap_or_default();
                    written.push(SyncWritten { session: (input.session_of)(&key), item });
                }
                continue;
            }
            SyncWrite::Create(record) | SyncWrite::Update(record) => record,
        };
        let key_value = record.key().ok_or_else(|| unknown("sync: a record with no key".into()))?;
        let key = encode_sync_key(key_value);
        let data = record.data().ok_or_else(|| unknown(format!("sync: {key} has no data")))?;
        let page = page_of_sync_key(key_value).object_number();
        let page_index = owned.page_index(page)?;
        let reply = data.get("reply").filter(|reply| reply.is_object());
        let reply_to = || {
            reply
                .and_then(|reply| reply.get("to"))
                .and_then(SyncKey::from_value)
                .map(|to| ref_of(&to, "a reply to"))
                .transpose()
        };
        let reply_type = reply.and_then(|reply| reply.get("type")).filter(|t| !t.is_null());
        let is_popup = data.get("subtype").and_then(Value::as_str) == Some("popup");
        let parent = if is_popup { data.get("parent").and_then(SyncKey::from_value) } else { None };
        let parent_ref = parent.as_ref().map(|parent| ref_of(parent, "a popup of")).transpose()?;
        let mut draft = draft_of_record(record, parent_ref.as_ref(), owned)?;
        // A note and its popup share one open flag, which travels in the
        // note's record.
        if let Some(parent) = &parent
            && let Some(shows) = view.shown_of_key_checked(&encode_sync_key(parent))?
            && shows.data.get("subtype").and_then(Value::as_str) == Some("text")
        {
            match shows.data.get("open") {
                Some(open) => draft.insert("open".into(), open.clone()),
                None => draft.shift_remove("open"),
            };
        }
        let attribution = attribution_of(data);
        let drawings = session.drawing_index()?;

        // Restore membership before comparing values. A newer confirmed row
        // can have won while the annotation was absent.
        let removed = matches!(write, SyncWrite::Create(_))
            && input
                .store
                .borrow()
                .originals
                .as_ref()
                .and_then(|originals| originals.get(&key))
                .is_some_and(|original| original.removed.is_some());
        let restored = if removed { restore_original(&input, record)? } else { None };
        if matches!(write, SyncWrite::Create(_)) && restored.is_none() {
            let draft = crate::page_space::annotations::pdf_annotation_draft_of(
                draft,
                box_of(page)?,
                &mut |page| box_of(page),
            )?;
            let reply_type = match reply_type.and_then(Value::as_str) {
                Some("group") => AnnotationReplyType::Group,
                _ => AnnotationReplyType::Reply,
            };
            let (appearance, file) = resources_of(record, None)?;
            let services = CreateServices {
                context: &context,
                drawings,
                clock: input.services.clock,
                ids: input.services.ids,
                name_prefix: session.annotation_name_prefix(),
                watch: input.services.watch,
                changing: Some(input.changing),
            };
            let ExactAttribution { restored, imported_by, file_dates } = attribution;
            let result = create_batch(
                owned,
                &stamp,
                vec![BatchCreate {
                    page,
                    draft,
                    reply_to: reply_to()?.map(|to| (BatchLinkTarget::Existing(to), reply_type)),
                    parent: parent_ref.map(BatchLinkTarget::Existing),
                    resources: DraftResources {
                        appearance: appearance.as_deref(),
                        file: file.as_deref(),
                    },
                    attribution: BatchAttribution::Restore { from: restored, imported_by },
                    file_dates,
                    label: format!("sync: {key}"),
                    object_number: None,
                    keeps_taken_name: true,
                }],
                &services,
                cancel,
            )?;
            let created = result
                .created
                .first()
                .ok_or_else(|| unknown("sync: a create made nothing".into()))?;
            let annotation = serde_json::to_value(created)
                .map_err(|e| unknown(format!("a record did not serialize: {e}")))?;
            let reference: AnnotationRef = serde_json::from_value(annotation["ref"].clone())
                .map_err(|e| unknown(format!("a created annotation has no ref: {e}")))?;
            keys.borrow_mut().assign(&[SyncKeyAssignment {
                reference: reference.clone(),
                key: Some(key_value.clone()),
            }]);
            (input.place_created)(&key, &reference);
            view.forget(page);
            written.push(SyncWritten {
                session: record.rev().map(|rev| rev.session.clone()).unwrap_or_default(),
                item: ChangeItem::AnnotationsCreate { page, annotation, meta: result.meta },
            });
            continue;
        }

        // An update: nothing when the document shows the record already.
        let shown = view.shown_of_key_checked(&key)?;
        let resources = record.resources();
        if let Some(shown) = &shown
            && crate::features::annotation::write::appearance::semantic_equal(
                Some(&Value::Object(shown.data.clone())),
                Some(&Value::Object(data.clone())),
            )
            && crate::features::annotation::write::appearance::semantic_equal(
                Some(&Value::Object(shown.resources.clone())),
                Some(&Value::Object(resources.clone())),
            )
        {
            if let Some(restored) = restored {
                written.push(SyncWritten { session: (input.session_of)(&key), item: restored });
            }
            continue;
        }
        let reference = ref_of(key_value, "an update of")?;
        for field in ATTRIBUTION_FIELDS {
            draft.shift_remove(field);
        }
        // Where the drawing is follows from its shape: a rect beside it
        // would be a second answer to the same question.
        let subtype = data.get("subtype").and_then(Value::as_str).unwrap_or_default();
        if crate::features::annotation::write::shape_for_rect::DRAWN_RECT_KINDS.contains(&subtype) {
            draft.shift_remove("rect");
        }
        let reply_patch = match reply_to()? {
            Some(to) => {
                let mut link = Map::new();
                link.insert("to".into(), serde_json::to_value(&to).unwrap_or_default());
                if let Some(reply_type) = reply_type {
                    link.insert("type".into(), reply_type.clone());
                }
                Value::Object(link)
            }
            None => Value::Null,
        };
        draft.insert("reply".into(), reply_patch);
        if let Some(parent) = &parent_ref {
            draft.insert("parent".into(), serde_json::to_value(parent).unwrap_or_default());
        }
        let patch = crate::page_space::annotations::pdf_annotation_patch_of(
            draft,
            box_of(page)?,
            &mut |page| box_of(page),
        )?;
        let (appearance, file) =
            resources_of(record, shown.as_ref().map(|shown| &shown.resources))?;
        let services = UpdateServices {
            context: &context,
            drawings,
            clock: input.services.clock,
            changing: Some(input.changing),
        };
        let result = update_annotation(
            document,
            page_index,
            &stamp,
            UpdateRequest {
                reference,
                patch,
                resources: DraftResources {
                    appearance: appearance.as_deref(),
                    file: file.as_deref(),
                },
                actor: None,
                attribution: Some(attribution),
            },
            &services,
            cancel,
        )?;
        view.forget(page);
        let item = match restored {
            Some(ChangeItem::AnnotationsRestore { page, meta, .. }) => {
                ChangeItem::AnnotationsRestore {
                    page,
                    annotations: vec![Value::Object(result.annotation)],
                    meta,
                }
            }
            _ => ChangeItem::AnnotationsUpdate {
                page,
                annotation: Value::Object(result.annotation),
                appearance: result.appearance,
                meta: result.meta,
                skipped: Vec::new(),
            },
        };
        written.push(SyncWritten {
            session: record.rev().map(|rev| rev.session.clone()).unwrap_or_default(),
            item,
        });
    }
    Ok(written)
}

/// The draft a record writes (`syncDraftOf`), checked on the open
/// document's page.
fn draft_of_record(
    record: &SyncRecord,
    parent: Option<&AnnotationRef>,
    owned: &crate::access::OwnedDocument,
) -> Result<Map<String, Value>, EngineError> {
    let box_of = |page: PageObjectNumber| crate::features::pages::visible_box_of(owned, page);
    let mut check = |page: crate::identity::PageRef, draft: &Map<String, Value>| {
        let converted = crate::page_space::annotations::pdf_annotation_draft_of(
            draft.clone(),
            box_of(page.object_number())?,
            &mut |page| box_of(page),
        )?;
        crate::features::annotation::write::prepare::check_draft(converted).map(|_| ())
    };
    crate::sync::draft::sync_draft_of(record, parent, &mut check)
}

/// Who made an annotation and when, as its record says, and an attached
/// file's dates (`attributionOf`).
fn attribution_of(data: &Map<String, Value>) -> ExactAttribution {
    let text = |key: &str| data.get(key).and_then(Value::as_str).map(str::to_owned);
    let file_dates = (data.get("subtype").and_then(Value::as_str) == Some("file-attachment"))
        .then(|| data.get("file").filter(|file| file.is_object()))
        .flatten()
        .map(|file| {
            let text = |name: &str| file.get(name).and_then(Value::as_str).map(str::to_owned);
            (text("createdAt"), text("modifiedAt"))
        });
    ExactAttribution {
        file_dates,
        restored: RestoredAttribution {
            author: text("author"),
            created_at: text("createdAt"),
            modified_at: text("modifiedAt"),
            user_id: text("userId"),
            created_by: text("createdBy"),
            modified_by: text("modifiedBy"),
            group_id: text("groupId"),
        },
        imported_by: text("importedBy"),
    }
}
