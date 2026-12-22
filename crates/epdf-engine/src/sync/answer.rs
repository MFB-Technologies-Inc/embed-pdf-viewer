//! A server's answer to a local change (`core/src/sync/answer.ts`).
//!
//! Where a server decides the order, its answer to a local change is taken
//! as the truth for that change's keys. While a write has no answer the
//! device keeps showing it, and keeps aside what arrives for its annotation;
//! once every write to the annotation is answered, it shows the later of
//! the answer and what was kept aside. A refusal is an answer like any
//! other: the server's own row, or no row.

use std::rc::Rc;

use super::answer_keys::answer_rows_of;
use super::key::{decode_sync_key, encode_sync_key};
use super::ordering::{Answered, ServerOrder, SyncOrder};
use super::plan::{SyncPlan, SyncPlanner};
use super::record_checks::problem_of;
use super::revision::file_revision;
use super::state::{Rec, SyncDocumentView, SyncState};
use super::types::{SyncAnswerRows, SyncKey, SyncRecord};
use crate::error::{EngineError, EngineErrorCode};
use crate::features::transfer::limits::{BundleLimits, DEFAULT_BUNDLE_LIMITS};

/// A server's answer to plan (`SyncAnswerInput`).
pub(crate) struct SyncAnswerInput<'a> {
    pub state: &'a SyncState,
    /// The id and keys of the stored submission.
    pub submission_id: &'a str,
    pub keys: &'a [SyncKey],
    pub answer: SyncAnswerRows<'a>,
    pub document: &'a dyn SyncDocumentView,
    /// Declared as upstream declares it; the answer planner reads no limit.
    #[cfg_attr(test, allow(dead_code))]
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
/// `InvalidArg` before anything changes for an invalid row or a mismatch
/// with the submission. A key whose write was already answered stays as it
/// is.
pub(crate) fn plan_sync_answer(input: SyncAnswerInput<'_>) -> Result<SyncPlan, EngineError> {
    let SyncAnswerInput { answer, document, .. } = input;
    let rows = answer_rows_of(answer.records, answer.none, Some(input.keys))?;
    for record in answer.records {
        if let Some(problem) = problem_of(record, &|key| document.came_with_file(key)) {
            return Err(EngineError::with_message(
                EngineErrorCode::InvalidArg,
                format!("sync answer: a record is {}", problem.as_str()),
            )
            .with_details(serde_json::json!({ "reason": problem.as_str() })));
        }
    }

    let Some(server) = input.state.server.as_ref() else {
        return Err(EngineError::with_message(
            EngineErrorCode::InvalidArg,
            "A document using client ordering cannot receive a server answer",
        ));
    };
    let order = SyncOrder::Server(ServerOrder::new(server));
    let mut planner = SyncPlanner::new(input.state, document, DEFAULT_BUNDLE_LIMITS, Some(order));
    // Apply decisions in submission order even if the server reordered the
    // rows.
    for submitted in input.keys {
        let key = encode_sync_key(submitted);
        let row = rows.get(&key).cloned().flatten();
        let confirmed = match planner.order.server_mut() {
            Some(order) => order.answer(&key, input.submission_id, row),
            None => unreachable!("an answer plans with a server order"),
        };
        // A missing server row needs the original only once all writes have
        // answers and no confirmed row has taken its place.
        let shown = match confirmed {
            Answered::Keeps => continue,
            Answered::Shows(row) => Some(row),
            Answered::Original if document.came_with_file(&key) => file_record_of(&key, document),
            Answered::Original => None,
        };
        match shown {
            Some(shown) => planner.accept(&key, shown, None)?,
            None => {
                planner.accepted.insert(key.clone(), None);
                planner.unwait(&key);
                if planner.overlay.is_shown(&key) {
                    planner.remove(&key)?;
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
