//! The reference server decision (`core/src/sync/reconcile.ts`): one
//! submission decided against the server's own rows, for a backend.
//! Upstream keeps it off the package root, on its `/validation` entry; this
//! crate has no entries, so it is public here.

use std::collections::{HashMap, HashSet};

use indexmap::{IndexMap, IndexSet};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::codec::{
    SyncInputCheck, assert_sync_answer, assert_sync_input, assert_sync_record_resources,
    change_envelope,
};
use super::draft::sync_draft_of;
use super::key::{encode_sync_key, is_sync_key, page_of_sync_key};
use super::owner::{is_sync_owner, sync_owner_of};
use super::record_checks::{problem_of, sync_links_of};
use super::revision::MAX_SAFE_INTEGER;
use super::rights::{SyncAuthorContext, SyncRightsVerdict, assert_sync_author, check_sync_record};
use super::types::{
    SYNC_CHANGE_FORMAT, SyncAnnotation, SyncAnswer, SyncDropReason, SyncExisting, SyncKey,
    SyncOwner, SyncRecord, SyncResources, SyncRevision, SyncSnapshot, SyncSubmission,
};
use crate::error::{EngineError, EngineErrorCode};
use crate::features::annotation::write::prepare::check_draft_schema;
use crate::features::transfer::bundle::{BundleKind, invalid_bundle, page_key, resource_id_of};
use crate::features::transfer::limits::DEFAULT_BUNDLE_LIMITS;
use crate::identity::PageRef;

/// An annotation that came with the file: its key, whose it is, and the
/// keys it replies to or shows as a popup.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncOriginal {
    pub key: SyncKey,
    #[serde(deserialize_with = "owner_value")]
    pub owner: SyncOwner,
    #[serde(default)]
    pub links: Option<Vec<SyncKey>>,
}

/// An owner as `isSyncOwner` has it: the four fields, each text or `null`,
/// and no other.
fn owner_value<'de, D: serde::Deserializer<'de>>(d: D) -> Result<SyncOwner, D::Error> {
    let value = Value::deserialize(d)?;
    if !is_sync_owner(&value) {
        return Err(serde::de::Error::custom("not a sync owner"));
    }
    serde_json::from_value(value).map_err(serde::de::Error::custom)
}

/// What a server decides a submission against (`SyncReconcileInput`). Only
/// the submission comes from the writer. Supply all other facts from the
/// server.
#[derive(Debug, Clone, PartialEq)]
pub struct SyncReconcileInput {
    /// The writer, and what the document allows them.
    pub context: SyncAuthorContext,
    pub submission: SyncSubmission,
    /// Confirmed rows for the submitted keys and their ancestors, including
    /// deletions.
    pub current: SyncSnapshot,
    /// The pages in this version of the file.
    pub pages: Vec<PageRef>,
    /// Include named annotations too. Supply the targets of replies and
    /// popups as links.
    pub originals: Vec<SyncOriginal>,
}

/// Why the server kept its previous value for a key
/// (`SyncRefusal['reason']`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum SyncRefusalReason {
    PermissionDenied,
    ProtectedDocument,
    NamePrefix,
    MissingParent,
    LinkedRefusal,
}

/// A key the server kept its previous value for, and why (`SyncRefusal`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SyncRefusal {
    pub key: SyncKey,
    pub reason: SyncRefusalReason,
}

/// `SyncReconcileResult`.
#[derive(Debug, Clone, PartialEq)]
pub struct SyncReconcileResult {
    /// Upsert and broadcast only these rows. Includes all the bytes another
    /// device needs.
    pub stored: SyncSnapshot,
    /// Return to this writer. Its submission already holds some or all of
    /// the bytes.
    pub answer: SyncAnswer,
    /// Application feedback. A refused key is also accounted for in the
    /// answer.
    pub refused: Vec<SyncRefusal>,
}

/// Decide one new submission against a consistent view of the document
/// (`reconcileSyncChange`). Authenticate the writer and check for a replay
/// first. Save the rows, request fingerprint and answer atomically before
/// delivery. Calling this twice on successive states counts as two edits.
///
/// Invalid input is refused before any result is returned: `InvalidArg`,
/// or `Conflict` for a submission on another version of the file or a
/// revision past the largest safe integer. A permission refusal is a
/// result: the writer receives the confirmed row, or its key in `none` if
/// there is no row.
pub fn reconcile_sync_change(
    input: &SyncReconcileInput,
) -> Result<SyncReconcileResult, EngineError> {
    let SyncReconcileInput { context, submission, current, .. } = input;
    assert_sync_author(context)?;
    if submission.submission_id.is_empty() || submission.change.format != SYNC_CHANGE_FORMAT {
        return Err(invalid("expected a submission with a change"));
    }
    let change = &submission.change;
    assert_sync_input(&change_envelope(change), Some(&change.resources), SyncInputCheck::Manifest)?;
    let (expected, actual) = (&current.base, &change.base);
    if actual.sha256 != expected.sha256
        || actual.size_bytes != expected.size_bytes
        || actual.layer_sha256 != expected.layer_sha256
    {
        return Err(EngineError::with_message(
            EngineErrorCode::Conflict,
            "sync: submission for another version of the file",
        )
        .with_details(serde_json::json!({
            "reason": "other-version",
            "expected": expected,
            "actual": actual,
        })));
    }

    let proposed = records_by_key(&change.records)?;
    let previous = records_by_key(&current.records)?;
    let decisions = decide_groups(input, &proposed, &previous)?;
    let result = result_of(submission, current, &previous, &decisions)?;
    assert_sync_answer(&result.answer, &DEFAULT_BUNDLE_LIMITS, Some(&change.resources))?;
    assert_resource_ids(&change.resources)?;
    assert_resource_ids(&result.answer.resources)?;
    Ok(result)
}

/// What [`decide_groups`] decided: the rows accepted, as the author's write
/// stamps them, and the reason for each refused key.
struct Decisions {
    accepted: IndexMap<String, SyncRecord>,
    reasons: IndexMap<String, SyncRefusalReason>,
}

/// `decideGroups`: each proposed row checked and decided, then every
/// refusal carried to the rows it links with, both ways.
fn decide_groups(
    input: &SyncReconcileInput,
    proposed: &IndexMap<String, &SyncRecord>,
    previous: &IndexMap<String, &SyncRecord>,
) -> Result<Decisions, EngineError> {
    let pages: HashSet<String> = input.pages.iter().copied().map(page_key).collect();
    let originals = originals_by_key(&input.originals)?;
    let came_with_file = |key: &str| originals.contains_key(key);
    let mut accepted: IndexMap<String, SyncRecord> = IndexMap::new();
    let mut reasons: IndexMap<String, SyncRefusalReason> = IndexMap::new();
    let mut related: HashMap<String, Vec<String>> = HashMap::new();

    let old_links = |key: &str| -> Vec<String> {
        if let Some(row) = previous.get(key) {
            return links_of(row);
        }
        originals
            .get(key)
            .and_then(|original| original.links.as_ref())
            .map(|links| links.iter().map(encode_sync_key).collect())
            .unwrap_or_default()
    };

    for (key, row) in proposed {
        if let Some(problem) = problem_of(row, &came_with_file) {
            return Err(invalid(&format!("{key}: {}", problem.as_str())));
        }
        // `problem_of` found a key.
        let row_key = row.key().expect("a checked row has a key");
        if !pages.contains(&page_key(page_of_sync_key(row_key))) {
            return Err(invalid(&format!("unknown page for {key}")));
        }
        assert_sync_record_resources(row.data_value(), &row.resources(), "change", key)?;
        if row.data().is_some() {
            sync_draft_of(row, None, &mut |_, draft| check_draft_schema(draft))?;
        }
        let before = previous.get(key);
        if before.is_some_and(|before| problem_of(before, &came_with_file).is_some()) {
            return Err(invalid(&format!("invalid current row for {key}")));
        }
        let owner = match before {
            Some(before) => match before.data() {
                // `syncOwnerOf` keeps a field that is not text, so
                // `isSyncOwner` refuses it.
                Some(data) => is_sync_owner(&owner_fields_of(data)).then(|| sync_owner_of(data)),
                None => before.owner(),
            },
            None => originals.get(key.as_str()).map(|original| original.owner.clone()),
        };
        if (before.is_some() || originals.contains_key(key.as_str())) && owner.is_none() {
            return Err(invalid(&format!("missing owner for {key}")));
        }

        let existing = owner.map(|owner| SyncExisting { owner });
        match check_sync_record(row, existing.as_ref(), &input.context)? {
            SyncRightsVerdict::Allowed { record } => {
                accepted.insert(key.clone(), record);
            }
            SyncRightsVerdict::Refused { reason } => {
                reasons.insert(key.clone(), refusal_of(reason));
            }
            SyncRightsVerdict::Unconfirmed => {
                reasons.insert(key.clone(), SyncRefusalReason::NamePrefix);
            }
        }

        let links = links_of(row);
        for parent in &links {
            // A deletion still names a known parent. Its replies can wait
            // for a restore.
            if !proposed.contains_key(parent)
                && !previous.contains_key(parent)
                && !originals.contains_key(parent.as_str())
                && !reasons.contains_key(key)
            {
                reasons.insert(key.clone(), SyncRefusalReason::MissingParent);
            }
        }
        // A move or deletion can also change the note the popup just left.
        for parent in old_links(key).into_iter().chain(links) {
            if !proposed.contains_key(&parent) {
                continue;
            }
            related.entry(key.clone()).or_default().push(parent.clone());
            related.entry(parent).or_default().push(key.clone());
        }
    }

    // As upstream's `Map` iteration visits entries added while it runs,
    // each refused key propagates once in both directions.
    let mut index = 0;
    while let Some((key, _)) = reasons.get_index(index) {
        for other in related.get(key).cloned().unwrap_or_default() {
            reasons.entry(other).or_insert(SyncRefusalReason::LinkedRefusal);
        }
        index += 1;
    }
    for key in reasons.keys() {
        accepted.shift_remove(key);
    }
    assert_acyclic(&accepted, &old_links)?;
    Ok(Decisions { accepted, reasons })
}

/// The reason a refused verdict carries: `checkSyncRecord` refuses only
/// for a scope or a signature.
fn refusal_of(reason: SyncDropReason) -> SyncRefusalReason {
    match reason {
        SyncDropReason::ProtectedDocument => SyncRefusalReason::ProtectedDocument,
        _ => SyncRefusalReason::PermissionDenied,
    }
}

/// `resultOf`: only accepted rows go to other devices. The writer also
/// needs a decision on each refusal.
fn result_of(
    submission: &SyncSubmission,
    current: &SyncSnapshot,
    previous: &IndexMap<String, &SyncRecord>,
    decisions: &Decisions,
) -> Result<SyncReconcileResult, EngineError> {
    let change = &submission.change;
    let mut stored = Vec::new();
    let mut records = Vec::new();
    let mut none = Vec::new();
    let mut refused = Vec::new();
    let mut broadcast = SyncResources::new();
    let mut resources = SyncResources::new();
    for row in &change.records {
        let row_key = row.key().expect("a decided row has a key");
        let key = encode_sync_key(row_key);
        let before = previous.get(&key);
        if let Some(allowed) = decisions.accepted.get(&key) {
            let n = before.and_then(|before| before.rev()).map_or(0.0, |rev| rev.n) + 1.0;
            if n.fract() != 0.0 || n.abs() > MAX_SAFE_INTEGER {
                return Err(EngineError::with_message(
                    EngineErrorCode::Conflict,
                    format!("sync: revision exhausted for {key}"),
                ));
            }
            let session = row.rev().expect("a decided row has a revision").session.clone();
            let confirmed = allowed.with("rev", SyncRevision { n, session }.to_value());
            stored.push(confirmed.clone());
            records.push(confirmed);
            for id in row.resources().values().filter_map(Value::as_str) {
                if let Some(bytes) = change.resources.get(id) {
                    broadcast.insert(id.to_owned(), bytes.clone());
                }
            }
        } else {
            let reason = decisions.reasons[&key];
            refused.push(SyncRefusal { key: row_key.clone(), reason });
            let Some(before) = before else {
                none.push(row_key.clone());
                continue;
            };
            records.push((*before).clone());
            for id in before.resources().values().filter_map(Value::as_str) {
                if change.resources.contains_key(id) || resources.contains_key(id) {
                    continue;
                }
                let Some(bytes) = current.resources.get(id) else {
                    return Err(invalid(&format!("missing confirmed resource {id}")));
                };
                resources.insert(id.to_owned(), bytes.clone());
            }
        }
    }
    let answer = SyncAnswer::new(
        change.base.clone(),
        submission.submission_id.clone(),
        records,
        none,
        resources,
    );
    let stored = SyncSnapshot { base: change.base.clone(), records: stored, resources: broadcast };
    Ok(SyncReconcileResult { stored, answer, refused })
}

/// Rows by key (`byKey`): each key valid and given once.
fn records_by_key(rows: &[SyncRecord]) -> Result<IndexMap<String, &SyncRecord>, EngineError> {
    let mut result = IndexMap::new();
    for row in rows {
        let key = match (row.field("key"), row.key_text()) {
            (Some(value), Some(key)) if is_sync_key(value) => key.to_owned(),
            _ => return Err(invalid("invalid key")),
        };
        if result.contains_key(&key) {
            return Err(invalid(&format!("repeated key {key}")));
        }
        result.insert(key, row);
    }
    Ok(result)
}

/// The originals by key (`byKey`): a typed key is a valid one.
fn originals_by_key(
    originals: &[SyncOriginal],
) -> Result<IndexMap<String, &SyncOriginal>, EngineError> {
    let mut result = IndexMap::new();
    for original in originals {
        let key = encode_sync_key(&original.key);
        if result.contains_key(&key) {
            return Err(invalid(&format!("repeated key {key}")));
        }
        result.insert(key, original);
    }
    Ok(result)
}

/// `linksOf`: what a row with data links to; a deletion links to nothing.
fn links_of(row: &SyncRecord) -> Vec<String> {
    row.data().map(sync_links_of).unwrap_or_default()
}

/// `assertAcyclic`: follow the final links through unchanged ancestors
/// without recursing on long reply chains.
fn assert_acyclic(
    accepted: &IndexMap<String, SyncRecord>,
    old_links: &dyn Fn(&str) -> Vec<String>,
) -> Result<(), EngineError> {
    let mut visiting: HashSet<String> = HashSet::new();
    let mut done: IndexSet<String> = IndexSet::new();
    for start in accepted.keys() {
        let mut stack = vec![(start.clone(), false)];
        while let Some((key, leaving)) = stack.pop() {
            if leaving {
                visiting.remove(&key);
                done.insert(key);
            } else if !done.contains(&key) {
                if visiting.contains(&key) {
                    return Err(invalid(&format!("circular link at {key}")));
                }
                visiting.insert(key.clone());
                let parents = match accepted.get(&key) {
                    Some(row) => links_of(row),
                    None => old_links(&key),
                };
                stack.push((key, true));
                stack.extend(parents.into_iter().map(|parent| (parent, false)));
            }
        }
    }
    Ok(())
}

/// Every resource's bytes hash to its id (`assertResourceIds`), for the
/// bytes of an annotation sync.
fn assert_resource_ids(resources: &SyncResources) -> Result<(), EngineError> {
    for (id, bytes) in resources {
        if resource_id_of(bytes)? != *id {
            return Err(invalid_bundle(
                BundleKind::Annotation,
                &format!("resource {id} doesn't match its id"),
            ));
        }
    }
    Ok(())
}

/// The owner fields of `data` as `syncOwnerOf` copies them, each missing
/// one as `null`.
fn owner_fields_of(data: &SyncAnnotation) -> Value {
    let field = |name: &str| data.get(name).cloned().unwrap_or(Value::Null);
    serde_json::json!({
        "author": field("author"),
        "userId": field("userId"),
        "createdBy": field("createdBy"),
        "groupId": field("groupId"),
    })
}

/// `invalid`: `InvalidArg`, `sync reconciliation: <message>`.
fn invalid(message: &str) -> EngineError {
    EngineError::with_message(
        EngineErrorCode::InvalidArg,
        format!("sync reconciliation: {message}"),
    )
}
