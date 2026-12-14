//! Whose an annotation is (`core/src/sync/owner.ts`).

use serde_json::Value;

use super::types::{SyncAnnotation, SyncOwner};

const OWNER_FIELDS: [&str; 4] = ["author", "userId", "createdBy", "groupId"];

/// Whose an annotation is: its author, user, creator and group, `None` where
/// it has none (`syncOwnerOf`). A field that is not text names no one.
pub fn sync_owner_of(annotation: &SyncAnnotation) -> SyncOwner {
    let text = |field: &str| annotation.get(field).and_then(Value::as_str).map(str::to_owned);
    SyncOwner {
        author: text("author"),
        user_id: text("userId"),
        created_by: text("createdBy"),
        group_id: text("groupId"),
    }
}

/// Whether `value` is an owner: those four fields, each a string or `null`,
/// and no other (`isSyncOwner`).
pub fn is_sync_owner(value: &Value) -> bool {
    let Some(owner) = value.as_object() else { return false };
    owner.len() == OWNER_FIELDS.len()
        && OWNER_FIELDS
            .iter()
            .all(|field| owner.get(*field).is_some_and(|v| v.is_null() || v.is_string()))
}
