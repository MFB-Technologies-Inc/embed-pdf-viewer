//! The keys an answer decides (`core/src/sync/answerKeys.ts`).
//!
//! The codec checks an answer as JSON and the planner as rows, so the check
//! runs over the keys as JSON values ([`answer_keys_of`]).

use std::rc::Rc;

use indexmap::{IndexMap, IndexSet};
use serde_json::Value;

use super::key::encode_sync_key;
use super::state::Rec;
use super::types::{SyncKey, SyncRecord};
use crate::error::{EngineError, EngineErrorCode};

/// The rows of an answer by key: each record under its own key, then `None`
/// for each key in `none` (`answerRowsOf`). Keys must be distinct across
/// both lists. At settlement the submitted keys are known too, and the
/// answer must hold exactly those.
///
/// `InvalidArg` for a key that isn't one, a key twice, or keys that differ
/// from `expected`.
pub(crate) fn answer_rows_of(
    records: &[SyncRecord],
    none: &[SyncKey],
    expected: Option<&[SyncKey]>,
) -> Result<IndexMap<String, Option<Rec>>, EngineError> {
    let none: Vec<Value> = none.iter().map(SyncKey::to_value).collect();
    let keys = answer_keys_of(
        records.iter().map(|record| record.field("key")),
        none.iter().map(Some),
        expected,
    )?;
    let mut rows = keys.into_iter().map(|key| (key, None)).collect::<IndexMap<_, _>>();
    for ((_, row), record) in rows.iter_mut().zip(records) {
        *row = Some(Rc::new(record.clone()));
    }
    Ok(rows)
}

/// The keys of an answer as JSON, in order: each record's `key`, then each
/// of `none`, every one as it came. [`answer_rows_of`] reads typed rows
/// through it; the codec reads JSON.
pub(crate) fn answer_keys_of<'v>(
    records: impl Iterator<Item = Option<&'v Value>>,
    none: impl Iterator<Item = Option<&'v Value>>,
    expected: Option<&[SyncKey]>,
) -> Result<IndexSet<String>, EngineError> {
    let mut keys = IndexSet::new();
    for key in records.chain(none) {
        let Some(key) = key.and_then(SyncKey::from_value) else {
            return Err(EngineError::with_message(
                EngineErrorCode::InvalidArg,
                "sync answer: invalid key",
            ));
        };
        let text = encode_sync_key(&key);
        if keys.contains(&text) {
            return Err(EngineError::with_message(
                EngineErrorCode::InvalidArg,
                format!("sync answer: repeated key {text}"),
            ));
        }
        keys.insert(text);
    }
    if let Some(expected) = expected
        && (expected.len() != keys.len()
            || expected.iter().any(|key| !keys.contains(&encode_sync_key(key))))
    {
        return Err(EngineError::with_message(
            EngineErrorCode::InvalidArg,
            "sync answer: keys differ from the submission",
        ));
    }
    Ok(keys)
}
