//! Reading a stored checkpoint back (`core/src/sync/readCheckpoint.ts`):
//! a whole generation validated before any part of it is installed, then
//! planned onto the clean opening file. Upstream exports these from its
//! `/validation` entry; the result carries the engine's own server state,
//! so they are the engine's here.

use std::rc::Rc;

use indexmap::{IndexMap, IndexSet};
use serde_json::{Map, Value};

use super::checkpoint::{
    MAX_SYNC_SUBMISSIONS, PositionedSyncSubmission, SYNC_CHECKPOINT_FORMAT,
    SYNC_CHECKPOINT_VERSION, SyncCheckpointScope, sync_submission_bytes_of,
};
use super::codec::{
    SyncInputCheck, assert_sync_input, assert_sync_record_resources, assert_sync_version, base_of,
    base_value, records_of,
};
use super::draft::sync_draft_of;
use super::key::{encode_sync_key, page_of_sync_key};
use super::plan::{SyncPlan, SyncPlanner};
use super::record_checks::{problem_of, sync_links_of};
use super::revision::MAX_SAFE_INTEGER;
use super::state::{
    Rec, SyncDocumentView, SyncOrdering, SyncServerState, SyncUnansweredWrite, empty_sync_state,
};
use super::types::{
    SYNC_CHANGE_FORMAT, SyncBase, SyncChange, SyncRecord, SyncResources, SyncSubmission,
};
use crate::error::{EngineError, EngineErrorCode};
use crate::features::annotation::write::prepare::check_draft_schema;
use crate::features::transfer::bundle::{BundleKind, is_resource_id, resource_id_of};
use crate::features::transfer::limits::{DEFAULT_BUNDLE_LIMITS, Limit, assert_within_limit};
use crate::identity::PageRef;

/// What the opening document tells a checkpoint reader
/// (`SyncCheckpointContext`): the scope it opened with, its pages and the
/// annotations that came with the file. Upstream's `resourceIdOf` is the
/// engine's own [`resource_id_of`].
pub(crate) struct SyncCheckpointContext<'a> {
    pub scope: SyncCheckpointScope,
    pub has_page: &'a dyn Fn(PageRef) -> bool,
    pub came_with_file: &'a dyn Fn(&str) -> bool,
}

/// A generation that passed [`read_sync_checkpoint`]
/// (`CheckedSyncCheckpoint`): its header, the effective rows in stored
/// order, the server's indexes, and the pending submissions with their
/// bytes resolved.
#[derive(Debug, Clone)]
// The engine reads the header when it restores; no test does.
#[cfg_attr(test, allow(dead_code))]
pub(crate) struct CheckedSyncCheckpoint {
    pub format: String,
    pub version: u32,
    pub base: SyncBase,
    pub user_id: String,
    pub generation: String,
    pub effective: Vec<Rec>,
    pub server: SyncServerState,
    pub pending: Vec<PositionedSyncSubmission>,
    pub resources: SyncResources,
}

/// `invalid`: `InvalidArg`, `sync checkpoint: <message>`, with
/// `details.reason` `invalid-checkpoint`.
fn invalid(message: &str) -> EngineError {
    EngineError::with_message(EngineErrorCode::InvalidArg, format!("sync checkpoint: {message}"))
        .with_details(serde_json::json!({ "reason": "invalid-checkpoint" }))
}

/// `hasText`: a nonempty string.
fn has_text(value: Option<&Value>) -> bool {
    value.and_then(Value::as_str).is_some_and(|text| !text.is_empty())
}

/// `checkBase`: `Conflict` unless `actual` is the file and layer
/// `expected` names.
fn check_base(expected: &SyncBase, actual: &SyncBase) -> Result<(), EngineError> {
    if actual == expected {
        return Ok(());
    }
    Err(EngineError::with_message(
        EngineErrorCode::Conflict,
        "sync checkpoint: different file or layer",
    )
    .with_details(serde_json::json!({
        "reason": "other-version",
        "expected": base_value(expected),
        "actual": base_value(actual),
    })))
}

/// Validate a complete generation before installing any part of it
/// (`readSyncCheckpoint`). Each submission is checked as one legal change.
/// The confirmed history can span many such changes, so its rows are
/// validated one by one. The caller supplies file membership from the
/// opening document.
///
/// `input` is the checkpoint without its bytes, which are `resources`:
/// `None` when storage returned none. A field `resources` in `input` is
/// allowed, as upstream's checkpoint has one, and must be a record; its
/// entries are not read.
///
/// The shared record and change validators also run outside recovery: an
/// `InvalidArg` of theirs gains `details.reason` `invalid-checkpoint`,
/// while a specific reason such as `unsupported-version` is kept.
pub(crate) fn read_sync_checkpoint(
    input: &Value,
    resources: Option<&SyncResources>,
    context: &SyncCheckpointContext<'_>,
) -> Result<CheckedSyncCheckpoint, EngineError> {
    validate_checkpoint(input, resources, context).map_err(|error| {
        let reason = error.details.as_ref().and_then(|details| details.get("reason"));
        if error.code != EngineErrorCode::InvalidArg || reason.is_some() {
            return error;
        }
        let mut details = match error.details {
            Some(Value::Object(details)) => details,
            _ => Map::new(),
        };
        details.insert("reason".into(), Value::String("invalid-checkpoint".into()));
        EngineError::with_message(error.code, error.message).with_details(Value::Object(details))
    })
}

/// The fields a checkpoint may have.
const FIELDS: [&str; 9] = [
    "format",
    "version",
    "base",
    "userId",
    "generation",
    "effective",
    "keptAside",
    "pending",
    "resources",
];

/// `validateCheckpoint`.
fn validate_checkpoint(
    input: &Value,
    resources: Option<&SyncResources>,
    context: &SyncCheckpointContext<'_>,
) -> Result<CheckedSyncCheckpoint, EngineError> {
    let Some(map) = input
        .as_object()
        .filter(|map| map.get("format").and_then(Value::as_str) == Some(SYNC_CHECKPOINT_FORMAT))
    else {
        return Err(invalid("unknown format"));
    };
    assert_sync_version("checkpoint", SYNC_CHECKPOINT_VERSION, map.get("version"))?;
    if !has_text(map.get("generation")) || !has_text(map.get("userId")) {
        return Err(invalid("missing generation or writer"));
    }
    let user_id = map.get("userId").and_then(Value::as_str).unwrap_or_default();
    if user_id != context.scope.user_id {
        return Err(EngineError::with_message(
            EngineErrorCode::Forbidden,
            "sync checkpoint: different writer",
        ));
    }
    let list = |field: &str| map.get(field).and_then(Value::as_array);
    let (Some(effective_rows), Some(kept_aside_rows), Some(pending_entries), Some(stored)) =
        (list("effective"), list("keptAside"), list("pending"), resources)
    else {
        return Err(invalid("invalid tables"));
    };
    if map.keys().any(|field| !FIELDS.contains(&field.as_str()))
        || map.get("resources").is_some_and(|field| !field.is_object())
    {
        return Err(invalid("invalid tables"));
    }
    let base_field = map.get("base").cloned();
    let mut envelope = Map::new();
    if let Some(base) = &base_field {
        envelope.insert("base".into(), base.clone());
    }
    envelope.insert("records".into(), Value::Array(Vec::new()));
    assert_sync_input(
        &Value::Object(envelope),
        Some(&SyncResources::new()),
        SyncInputCheck::Manifest,
    )?;
    let base_field = base_field.unwrap_or(Value::Null);
    let base = base_of(&base_field);
    check_base(&context.scope.base, &base)?;
    if pending_entries.len() > MAX_SYNC_SUBMISSIONS {
        return Err(invalid("too many pending submissions"));
    }

    for (id, bytes) in stored {
        if !is_resource_id(id) {
            return Err(invalid("invalid resource"));
        }
        assert_within_limit(
            BundleKind::Annotation,
            &DEFAULT_BUNDLE_LIMITS,
            Limit::ResourceBytes,
            bytes.len() as u64,
        )?;
        if resource_id_of(bytes)? != *id {
            return Err(invalid("resource hash mismatch"));
        }
    }

    let mut reader = Reader { context, base: &base_field, stored, named: IndexSet::new() };
    let effective = reader.index(effective_rows)?;
    let kept_aside = reader.index(kept_aside_rows)?;
    let mut pending: Vec<PositionedSyncSubmission> = Vec::new();
    let mut unanswered: IndexMap<String, Vec<SyncUnansweredWrite>> = IndexMap::new();
    let mut seen: IndexSet<String> = IndexSet::new();
    let mut pending_ids: IndexSet<String> = IndexSet::new();
    let mut last = -1.0;
    let mut bytes = 0u64;
    for entry in pending_entries {
        // `Number.isSafeInteger(position)`, after the last and below the
        // largest safe integer.
        let position = entry
            .get("position")
            .and_then(Value::as_f64)
            .filter(|n| n.fract() == 0.0 && n.abs() <= MAX_SAFE_INTEGER)
            .filter(|n| *n > last && *n < MAX_SAFE_INTEGER);
        let Some(position) = position else {
            return Err(invalid("invalid submission order"));
        };
        last = position;
        let submission_id = entry.get("submissionId");
        let Some(submission_id) = submission_id
            .and_then(Value::as_str)
            .filter(|id| !id.is_empty() && !seen.contains(*id))
        else {
            return Err(invalid("missing or repeated submission id"));
        };
        seen.insert(submission_id.to_owned());
        let change = entry.get("change");
        let (Some(change), Some(ids)) = (
            change.filter(|change| {
                change.get("format").and_then(Value::as_str) == Some(SYNC_CHANGE_FORMAT)
            }),
            change.and_then(|change| change.get("resources")).and_then(Value::as_array),
        ) else {
            return Err(invalid("missing change"));
        };
        let resolved = reader.resolve(ids)?;
        assert_sync_input(change, Some(&resolved), SyncInputCheck::Manifest)?;
        let change_base = base_of(change.get("base").unwrap_or(&Value::Null));
        check_base(&base, &change_base)?;
        let rows = change.get("records").and_then(Value::as_array).map_or(&[][..], Vec::as_slice);
        if rows.is_empty() {
            return Err(invalid("empty submission"));
        }
        let submission = SyncSubmission {
            submission_id: submission_id.to_owned(),
            change: SyncChange {
                format: SYNC_CHANGE_FORMAT.to_owned(),
                version: super::types::SYNC_CHANGE_VERSION,
                base: change_base,
                op_id: change.get("opId").and_then(Value::as_str).unwrap_or_default().to_owned(),
                records: records_of(change.get("records").unwrap_or(&Value::Null)),
                resources: resolved,
            },
        };
        bytes += sync_submission_bytes_of(&submission);
        for (id, held) in &submission.change.resources {
            if pending_ids.insert(id.clone()) {
                bytes += held.len() as u64;
            }
        }
        assert_within_limit(
            BundleKind::Annotation,
            &DEFAULT_BUNDLE_LIMITS,
            Limit::BundleBytes,
            bytes,
        )?;
        let mut keys: IndexSet<String> = IndexSet::new();
        for row in &submission.change.records {
            let key = reader.check_row(row)?;
            if !keys.insert(key.clone()) {
                return Err(invalid("repeated key in submission"));
            }
            let rev = row.rev().cloned().expect("a checked row has a revision");
            let writes = unanswered.entry(key.clone()).or_default();
            let current = effective.get(&key);
            let older = |record: &Rec| record.rev().is_none_or(|current| current.n < rev.n);
            if current.is_none_or(older) || writes.last().map_or(0.0, |write| write.rev.n) > rev.n {
                return Err(invalid("missing or older effective row"));
            }
            writes.push(SyncUnansweredWrite { submission_id: submission_id.to_owned(), rev });
        }
        pending.push(PositionedSyncSubmission { position: position as u64, submission });
    }
    for key in kept_aside.keys() {
        if !unanswered.contains_key(key) {
            return Err(invalid("confirmed row without a pending write"));
        }
    }
    if reader.named.len() != stored.len() {
        return Err(invalid("unreferenced resource"));
    }
    Ok(CheckedSyncCheckpoint {
        format: SYNC_CHECKPOINT_FORMAT.to_owned(),
        version: SYNC_CHECKPOINT_VERSION,
        base,
        user_id: user_id.to_owned(),
        generation: map.get("generation").and_then(Value::as_str).unwrap_or_default().to_owned(),
        effective: effective.into_values().collect(),
        server: SyncServerState { unanswered, kept_aside },
        pending,
        resources: stored.clone(),
    })
}

/// What reading a generation's rows shares: the context, the checkpoint's
/// base, its bytes and the ids some row or submission named.
struct Reader<'r, 'a> {
    context: &'r SyncCheckpointContext<'a>,
    base: &'r Value,
    stored: &'r SyncResources,
    named: IndexSet<String>,
}

impl Reader<'_, '_> {
    /// `resolve`: the bytes of `ids`, each a stored id named once here.
    fn resolve(&mut self, ids: &[Value]) -> Result<SyncResources, EngineError> {
        let mut found = SyncResources::new();
        for id in ids {
            let Some((id, bytes)) = id
                .as_str()
                .and_then(|id| self.stored.get_key_value(id))
                .filter(|(id, _)| !found.contains_key(*id))
            else {
                return Err(invalid("missing or repeated resource"));
            };
            self.named.insert(id.clone());
            found.insert(id.clone(), bytes.clone());
        }
        Ok(found)
    }

    /// `checkRow`: a row the opening document can hold, whose data passes
    /// the draft schema. Its key.
    fn check_row(&self, row: &SyncRecord) -> Result<String, EngineError> {
        let came_with_file = self.context.came_with_file;
        if let Some(problem) = problem_of(row, came_with_file) {
            return Err(invalid(problem.as_str()));
        }
        let row_key = row.key().expect("a checked row has a key");
        let key = encode_sync_key(row_key);
        if !(self.context.has_page)(page_of_sync_key(row_key)) {
            return Err(invalid("unknown page"));
        }
        assert_sync_record_resources(row.data_value(), &row.resources(), "change", &key)?;
        if let Some(data) = row.data() {
            for link in sync_links_of(data) {
                if link.starts_with("base:") && !came_with_file(&link) {
                    return Err(invalid("unknown file link"));
                }
            }
            sync_draft_of(row, None, &mut |_, draft| check_draft_schema(draft))?;
        }
        Ok(key)
    }

    /// `index`: the rows of one table by key, each checked as a snapshot of
    /// one row and against the document.
    fn index(&mut self, rows: &[Value]) -> Result<IndexMap<String, Rec>, EngineError> {
        let mut result: IndexMap<String, Rec> = IndexMap::new();
        for row in rows {
            let Some(roles) = row.get("resources").and_then(Value::as_object) else {
                return Err(invalid("missing row resources"));
            };
            let ids: Vec<Value> = roles.values().cloned().collect();
            let resolved = self.resolve(&ids)?;
            let mut snapshot = Map::new();
            snapshot.insert("base".into(), self.base.clone());
            snapshot.insert("records".into(), Value::Array(vec![row.clone()]));
            assert_sync_input(&Value::Object(snapshot), Some(&resolved), SyncInputCheck::Manifest)?;
            let record = SyncRecord::from_value(row.clone());
            let key = self.check_row(&record)?;
            if result.contains_key(&key) {
                return Err(invalid("repeated row"));
            }
            result.insert(key, Rc::new(record));
        }
        Ok(result)
    }
}

/// Rebuild waiting links on the clean opening file in stored order
/// (`planSyncCheckpoint`). A checkpoint may cover many transfers. Each row
/// has already passed validation. A child can precede its parent anywhere
/// in the generation. The server indexes are installed only after planning
/// so a provisional edit cannot block itself.
pub(crate) fn plan_sync_checkpoint(
    checked: &CheckedSyncCheckpoint,
    document: &dyn SyncDocumentView,
) -> Result<SyncPlan, EngineError> {
    let state = empty_sync_state(SyncOrdering::Server);
    let mut planner = SyncPlanner::new(&state, document, None);
    for row in &checked.effective {
        let key = encode_sync_key(row.key().expect("a checked row has a key"));
        planner.accept(&key, row.clone());
        // A reply saved before its parent takes its place as soon as the
        // parent is available, before later independent annotations.
        planner.release(None)?;
    }
    let mut plan = planner.finish()?;
    plan.pending.server = Some(checked.server.clone());
    Ok(plan)
}
