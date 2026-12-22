//! A server's answer to a local change (`core/src/sync/answer.ts`).
//!
//! Where a server decides the order, its answer to a local change is taken
//! as the truth for that change's keys. While a write has no answer the
//! device keeps showing it, and keeps aside what arrives for its annotation;
//! once every write to the annotation is answered, it shows the later of
//! the answer and what was kept aside. A refusal is an answer like any
//! other: the server's own row, or no row.

use std::rc::Rc;

use indexmap::{IndexMap, IndexSet};

use super::key::{decode_sync_key, encode_sync_key};
use super::ordering::{Answered, ServerOrder, SyncOrder};
use super::plan::{SyncPlan, SyncPlanner, problem_of};
use super::revision::file_revision;
use super::state::{Rec, SyncDocumentView, SyncState};
use super::types::{SyncAnswer, SyncKey, SyncRecord};
use crate::error::{EngineError, EngineErrorCode};
use crate::features::transfer::limits::{BundleLimits, DEFAULT_BUNDLE_LIMITS};

/// A server's answer to plan (`SyncAnswerInput`).
pub(crate) struct SyncAnswerInput<'a> {
    pub state: &'a SyncState,
    /// The submission answered: its id and the keys of its records.
    pub submission_id: &'a str,
    pub keys: &'a [SyncKey],
    pub answer: &'a SyncAnswer,
    pub document: &'a dyn SyncDocumentView,
    pub limits: Option<BundleLimits>,
}

/// Of what a server answered for a key and what was kept aside for it, the
/// one to show: the later by revision (`answeredRecordOf`). `row` is the
/// server's record; for a key it has no row for, the file's own state, or
/// `None` for an annotation the file doesn't hold.
pub(crate) fn answered_record_of<'a>(
    row: Option<&'a SyncRecord>,
    kept_aside: Option<&'a SyncRecord>,
) -> Option<&'a SyncRecord> {
    let Some(row) = row else { return kept_aside };
    match kept_aside {
        Some(aside)
            if aside
                .rev()
                .is_some_and(|rev| super::revision::is_later_revision(rev, row.rev())) =>
        {
            Some(aside)
        }
        _ => Some(row),
    }
}

/// Plan taking a server's answer to the submission `submission_id`
/// (`planSyncAnswer`). For each key of the change the write is answered; a
/// key with a later unanswered write keeps showing it, and keeps the answer
/// aside. Every other key shows [`answered_record_of`]: where the server has
/// no row, an annotation the change made is removed, and one that came with
/// the file goes back to how the file has it.
///
/// `InvalidArg` before anything changes when the answer leaves a key of the
/// change out, or holds a record that isn't valid. Rows for other keys are
/// ignored, and so is a key whose write was answered already.
pub(crate) fn plan_sync_answer(input: SyncAnswerInput<'_>) -> Result<SyncPlan, EngineError> {
    let SyncAnswerInput { answer, document, .. } = input;
    let mut rows: IndexMap<String, Rec> = IndexMap::new();
    for record in &answer.records {
        if let Some(problem) = problem_of(record, document) {
            return Err(EngineError::with_message(
                EngineErrorCode::InvalidArg,
                format!("sync answer: a record is {}", problem.as_str()),
            )
            .with_details(serde_json::json!({ "reason": problem.as_str() })));
        }
        let key = record.key_text().unwrap_or_default().to_owned();
        rows.insert(key, Rc::new(record.clone()));
    }
    let none: IndexSet<String> = answer.none.iter().map(encode_sync_key).collect();
    let keys: IndexSet<String> = input.keys.iter().map(encode_sync_key).collect();
    let missing: Vec<&String> =
        keys.iter().filter(|key| !rows.contains_key(*key) && !none.contains(*key)).collect();
    if !missing.is_empty() {
        let joined = missing.iter().map(|key| key.as_str()).collect::<Vec<_>>().join(", ");
        return Err(EngineError::with_message(
            EngineErrorCode::InvalidArg,
            format!("sync answer: no row and no \"none\" for {joined}"),
        )
        .with_details(serde_json::json!({ "keys": missing })));
    }
    let Some(server) = input.state.server.as_ref() else {
        return Err(EngineError::with_message(
            EngineErrorCode::InvalidArg,
            "A peer document cannot receive a server answer",
        ));
    };
    let limits = input.limits.unwrap_or(DEFAULT_BUNDLE_LIMITS);
    let order = SyncOrder::Server(ServerOrder::new(server));
    let mut planner = SyncPlanner::new(input.state, document, limits, Some(order));
    for key in &keys {
        let row_of = || rows.get(key).cloned().or_else(|| file_record_of(key, document));
        let answered = match planner.order.server_mut() {
            Some(order) => order.answer(key, input.submission_id, row_of),
            None => unreachable!("an answer plans with a server order"),
        };
        match answered {
            Answered::Keeps => {}
            Answered::Shows(shown) => planner.accept(key, shown, None)?,
            Answered::Removes => {
                planner.accepted.insert(key.clone(), None);
                planner.unwait(key);
                if planner.overlay.is_shown(key) {
                    planner.remove(key)?;
                }
            }
        }
    }
    planner.finish()
}

/// The file's own state of `key`, as a record; `None` when the file holds
/// no annotation under it (`fileRecordOf`).
fn file_record_of(key: &str, document: &dyn SyncDocumentView) -> Option<Rec> {
    let file = document.file_of(key)?;
    let key = decode_sync_key(key)?;
    Some(Rc::new(SyncRecord::new(&key, &file_revision(), Some(file.data), file.resources)))
}
