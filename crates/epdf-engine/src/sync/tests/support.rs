//! What the ported test files share: upstream builds these in each file.

use serde_json::{Value, json};

use super::devices::{page_a, page_json};
use crate::auth::scope::permission_flags::permission_flags_of;
use crate::sync::plan::SyncWrite;
use crate::sync::rights::{Identity, SyncAuthor, SyncAuthorContext};
use crate::sync::{
    SyncAnswer, SyncApplyResult, SyncBase, SyncDropReason, SyncKey, SyncRecord, SyncRevision,
    decode_sync_key, encode_sync_key,
};

use super::devices::SimDevice;

pub(crate) const SELF_ONLY: [&str; 3] =
    ["doc.annotate.modify", "annotations:update:self", "annotations:delete:self"];

/// A server's answer of `records` and `none`, on a file the tests name
/// once; the planners read only its rows.
pub(crate) fn answer_of(records: Vec<SyncRecord>, none: Vec<SyncKey>) -> SyncAnswer {
    let base = SyncBase { sha256: "0".repeat(64), size_bytes: 0, layer_sha256: None };
    SyncAnswer::new(base, "submission".into(), records, none, Default::default())
}

/// A record under `key` (`record`): `fields` spread over a square on page
/// 3, or a delete for `None`.
pub(crate) fn record(key: &str, (n, session): (f64, &str), fields: Option<Value>) -> SyncRecord {
    let data = fields.map_or(Value::Null, |fields| {
        let mut data = json!({ "subtype": "square", "page": page_json(page_a()), "nm": null, "reply": null, "contents": "" });
        for (field, value) in fields.as_object().unwrap() {
            data[field] = value.clone();
        }
        data
    });
    SyncRecord::from_value(json!({
        "type": "annotation",
        "key": decode_sync_key(key).unwrap_or_else(|| panic!("a key: {key}")).to_value(),
        "rev": SyncRevision { n, session: session.into() }.to_value(),
        "data": data,
        "resources": {},
    }))
}

/// A reply's fields (`replyTo`).
pub(crate) fn reply_to(key: &str) -> Option<Value> {
    Some(
        json!({ "subtype": "text", "reply": { "to": decode_sync_key(key).unwrap().to_value(), "type": "reply" } }),
    )
}

/// A popup's fields (`popupOf`).
pub(crate) fn popup_of(key: &str) -> Option<Value> {
    Some(json!({ "subtype": "popup", "parent": decode_sync_key(key).unwrap().to_value() }))
}

/// The key strings of `records` (`keysOf`).
pub(crate) fn keys_of(records: &[SyncRecord]) -> Vec<String> {
    records.iter().map(|record| encode_sync_key(record.key().unwrap())).collect()
}

/// The writes of `on`'s last plan, as `[type, key]` or `['remove', ...members]`
/// (`lastWrites`).
pub(crate) fn last_writes(on: &SimDevice) -> Vec<Vec<String>> {
    on.plans
        .last()
        .unwrap()
        .writes
        .iter()
        .map(|write| match write {
            SyncWrite::Remove { members, .. } => std::iter::once("remove".to_owned())
                .chain(members.iter().map(encode_sync_key))
                .collect(),
            SyncWrite::Create(record) => vec!["create".into(), record.key_text().unwrap().into()],
            SyncWrite::Update(record) => vec!["update".into(), record.key_text().unwrap().into()],
            SyncWrite::Revert(record) => vec!["revert".into(), record.key_text().unwrap().into()],
        })
        .collect()
}

pub(crate) fn reasons_of(result: &SyncApplyResult) -> Vec<SyncDropReason> {
    result.dropped.iter().map(|drop| drop.reason).collect()
}

/// An author with a user id, named by it (`as`).
pub(crate) fn as_author(user_id: &str, scope: &[&str]) -> SyncAuthorContext {
    SyncAuthorContext {
        author: SyncAuthor {
            identity: Identity {
                user_id: Some(user_id.into()),
                display_name: Some(user_id.into()),
                ..Identity::default()
            },
            scope: scope.iter().map(|scope| scope.to_string()).collect(),
            name_prefix: None,
        },
        permission_flags: permission_flags_of(None),
        protection: None,
    }
}
