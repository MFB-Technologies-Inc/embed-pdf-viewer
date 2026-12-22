//! What makes a record unusable, and what it links to
//! (`core/src/sync/recordChecks.ts`).

use serde_json::Value;

use super::key::{encode_sync_key, is_sync_key, page_of_sync_key};
use super::owner::is_sync_owner;
use super::revision::is_valid_sync_revision;
use super::types::{SyncAnnotation, SyncDropReason, SyncKey, SyncRecord};

/// JavaScript's truthiness of an optional JSON value.
pub(crate) fn truthy(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::Bool(flag)) => *flag,
        Some(Value::Number(number)) => number.as_f64().is_some_and(|n| n != 0.0 && !n.is_nan()),
        Some(Value::String(text)) => !text.is_empty(),
        Some(_) => true,
    }
}

/// The keys `data` links to: what it replies to, and the annotation a popup
/// shows (`syncLinksOf`).
pub(crate) fn sync_links_of(data: &SyncAnnotation) -> Vec<String> {
    let mut links = Vec::new();
    if truthy(data.get("reply"))
        && let Some(to) =
            data.get("reply").and_then(|reply| reply.get("to")).and_then(SyncKey::from_value)
    {
        links.push(encode_sync_key(&to));
    }
    if data.get("subtype").and_then(Value::as_str) == Some("popup")
        && truthy(data.get("parent"))
        && let Some(parent) = data.get("parent").and_then(SyncKey::from_value)
    {
        links.push(encode_sync_key(&parent));
    }
    links
}

/// `pageRefsEqual(value, page)` for a value that may be no page ref.
fn page_equals(value: &Value, page: crate::identity::PageRef) -> bool {
    value.get("kind").and_then(Value::as_str) == Some("objectNumber")
        && value.get("objectNumber").and_then(Value::as_f64)
            == Some(f64::from(page.object_number().get()))
}

/// Why `record` can't be applied, or `None` (`problemOf`). A link is to an
/// annotation on the same page and never to itself: replies and popups are
/// on their parent's page (ISO 32000-2 §12.5.6.2). `came_with_file` is the
/// document's [`super::state::SyncDocumentView::came_with_file`], so a
/// record can be checked with no document.
pub(crate) fn problem_of(
    record: &SyncRecord,
    came_with_file: &dyn Fn(&str) -> bool,
) -> Option<SyncDropReason> {
    if record.record_type() != Some("annotation") {
        return Some(SyncDropReason::UnsupportedKind);
    }
    if !record.field("rev").is_some_and(is_valid_sync_revision) {
        return Some(SyncDropReason::InvalidRevision);
    }
    let Some(key) = record.key() else { return Some(SyncDropReason::InvalidKey) };
    if let Some(owner) = record.field("owner")
        && (!record.is_delete() || !is_sync_owner(owner))
    {
        return Some(SyncDropReason::InvalidOwner);
    }
    let key_text = encode_sync_key(key);
    if matches!(key, SyncKey::Base { .. }) && !came_with_file(&key_text) {
        return Some(SyncDropReason::InvalidKey);
    }
    if record.is_delete() {
        return None;
    }
    let Some(annotation) = record.data() else { return Some(SyncDropReason::UnsupportedKind) };
    let Some(subtype) = annotation.get("subtype").and_then(Value::as_str) else {
        return Some(SyncDropReason::UnsupportedKind);
    };
    if subtype == "widget" || subtype == "unsupported" {
        return Some(SyncDropReason::UnsupportedKind);
    }
    let page = page_of_sync_key(key);
    if let Some(data_page) = annotation.get("page")
        && truthy(Some(data_page))
        && !page_equals(data_page, page)
    {
        return Some(SyncDropReason::InvalidKey);
    }
    let is_link = |to: Option<&Value>| {
        to.filter(|to| is_sync_key(to))
            .and_then(SyncKey::from_value)
            .is_some_and(|to| page_of_sync_key(&to) == page && encode_sync_key(&to) != key_text)
    };
    if let Some(reply) = annotation.get("reply").filter(|reply| !reply.is_null()) {
        if !reply.is_object() || !is_link(reply.get("to")) {
            return Some(SyncDropReason::InvalidLink);
        }
        let reply_type = reply.get("type").and_then(Value::as_str);
        if reply_type != Some("reply") && reply_type != Some("group") {
            return Some(SyncDropReason::InvalidLink);
        }
    }
    if subtype == "popup" && !is_link(annotation.get("parent")) {
        return Some(SyncDropReason::InvalidLink);
    }
    None
}
