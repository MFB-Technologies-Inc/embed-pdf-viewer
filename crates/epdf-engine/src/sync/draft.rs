//! The draft a sync record writes (`core/src/sync/draft.ts`), lifted out of
//! the engine's sync writes so a server can run the same schema check with
//! no PDF.

use serde_json::{Map, Value};

use super::key::{encode_sync_key, page_of_sync_key};
use super::types::SyncRecord;
use crate::error::{EngineError, EngineErrorCode};
use crate::features::transfer::plan_annotation::{DraftCheck, writable_draft_of};
use crate::identity::AnnotationRef;

/// The draft `record` writes (`syncDraftOf`): its data, as an import writes
/// a read, without its reply, which the write links itself. The draft
/// schema checks a popup's parent ref, then discards it. While the parent
/// is missing, a page-local ref stands in for that shape check only: the
/// write links the parent by key.
///
/// `check` is the create schema's check of the draft on its page: the
/// engine's measures it on the open document's page, a server's
/// ([`crate::features::annotation::write::prepare::check_draft_schema`])
/// on none. `InvalidArg` for a deletion, which has no draft.
pub(crate) fn sync_draft_of(
    record: &SyncRecord,
    parent: Option<&AnnotationRef>,
    check: &mut DraftCheck<'_>,
) -> Result<Map<String, Value>, EngineError> {
    let Some(data) = record.data() else {
        return Err(EngineError::with_message(
            EngineErrorCode::InvalidArg,
            "sync: a deletion has no draft",
        ));
    };
    let Some(key) = record.key() else {
        return Err(EngineError::with_message(
            EngineErrorCode::Unknown,
            "sync: a record with no key",
        ));
    };
    let page = page_of_sync_key(key);
    let mut fields = data.clone();
    fields.insert("reply".into(), Value::Null);
    if fields.get("subtype").and_then(Value::as_str) == Some("popup") {
        let stand_in = match parent {
            Some(parent) => serde_json::to_value(parent).unwrap_or_default(),
            None => serde_json::json!({ "kind": "baseIndex", "page": page, "baseIndex": 0 }),
        };
        fields.insert("parent".into(), stand_in);
    }
    let label = format!("sync: {}", encode_sync_key(key));
    writable_draft_of(&Value::Object(fields), &label, page, check)
}
