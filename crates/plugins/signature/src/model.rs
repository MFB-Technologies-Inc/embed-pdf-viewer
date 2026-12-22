//! `model.ts`: the signature plugin's state, in two kinds. Session state
//! (the last validation, the sign-here target, the busy flag) changes only
//! through the pure transitions below. The signature facts (the snapshot and
//! the parked two-phase signing) are engine data: a mirror folds them from
//! confirmed document events with [`fold_signature_event`].
//!
//! The verdicts, the document verdict and the target are held by `Rc` so a
//! transition can tell the same value from an equal one, as the
//! TypeScript's `===` does.

use std::rc::Rc;

use epdf_kernel::Error;
use epdf_kernel::mirror::Fold;
use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::js::{strict_eq, truthy};

/// `SignatureModel`, printed in its member order.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SignatureState {
    /// The last validation; `None` until one ran.
    pub verdicts: Option<Rc<Value>>,
    /// `documentVerdict`: the whole document's verdict from the last
    /// validation; `None` until one ran and when nothing is signed.
    pub document_verdict: Option<Rc<Value>>,
    /// `verdictsPending`: a document or trust change still needs current
    /// verdicts, even if the first check failed.
    pub verdicts_pending: bool,
    /// `validationFailed`: a check failed before any verdicts for the
    /// current document and trust could be published.
    pub validation_failed: bool,
    /// The field the user chose to sign next.
    pub target: Option<Rc<Value>>,
    /// A sign or fill call is in flight.
    pub busy: bool,
}

impl SignatureState {
    /// A state as the TypeScript passes one to a transition. A member that
    /// is not there reads as `null` (`undefined` here is never compared).
    pub fn from_json(value: &Value) -> Result<SignatureState, Error> {
        let member = |key: &str| value.get(key).filter(|v| !v.is_null()).cloned().map(Rc::new);
        Ok(SignatureState {
            verdicts: member("verdicts"),
            document_verdict: member("documentVerdict"),
            verdicts_pending: value.get("verdictsPending").is_some_and(truthy),
            validation_failed: value.get("validationFailed").is_some_and(truthy),
            target: member("target"),
            busy: value.get("busy").is_some_and(truthy),
        })
    }
}

/// `initialSignatureModel()`.
pub fn initial_signature_state() -> SignatureState {
    SignatureState {
        verdicts: None,
        document_verdict: None,
        verdicts_pending: false,
        validation_failed: false,
        target: None,
        busy: false,
    }
}

/// `sameFieldRef(left, right)`: two object-number refs by object number,
/// two names by name, and a mixed pair never.
pub fn same_field_ref(left: &Value, right: &Value) -> bool {
    let kind = |v: &Value| v.get("kind").and_then(Value::as_str).map(str::to_string);
    match (kind(left).as_deref(), kind(right).as_deref()) {
        (Some("objectNumber"), Some("objectNumber")) => {
            strict_eq(left.get("objectNumber"), right.get("objectNumber"))
        }
        (Some("fqn"), Some("fqn")) => strict_eq(left.get("name"), right.get("name")),
        _ => false,
    }
}

fn same(a: &Option<Rc<Value>>, b: &Option<Rc<Value>>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => Rc::ptr_eq(a, b),
        _ => false,
    }
}

// ── transitions ──

/// `setVerdicts(state, verdicts, documentVerdict)`: publishing current
/// verdicts, with the whole document's verdict made from them, clears any
/// pending or failed check. The same verdicts and document verdict (by
/// reference) with neither flag set change nothing.
pub fn set_verdicts(
    state: &Rc<SignatureState>,
    verdicts: Option<Rc<Value>>,
    document_verdict: Option<Rc<Value>>,
) -> Rc<SignatureState> {
    if same(&state.verdicts, &verdicts)
        && same(&state.document_verdict, &document_verdict)
        && !state.verdicts_pending
        && !state.validation_failed
    {
        return state.clone();
    }
    Rc::new(SignatureState {
        verdicts,
        document_verdict,
        verdicts_pending: false,
        validation_failed: false,
        ..(**state).clone()
    })
}

/// `markVerdictsPending(state)`: a change invalidates the previous check,
/// including a failure with no saved verdicts.
pub fn mark_verdicts_pending(state: &Rc<SignatureState>) -> Rc<SignatureState> {
    if state.verdicts_pending && !state.validation_failed {
        return state.clone();
    }
    Rc::new(SignatureState {
        verdicts_pending: true,
        validation_failed: false,
        ..(**state).clone()
    })
}

/// `markValidationFailed(state)`: keep stale results hidden. A concurrent
/// successful check takes precedence over a failure.
pub fn mark_validation_failed(state: &Rc<SignatureState>) -> Rc<SignatureState> {
    if state.validation_failed || (state.verdicts.is_some() && !state.verdicts_pending) {
        return state.clone();
    }
    Rc::new(SignatureState { validation_failed: true, ..(**state).clone() })
}

/// `setTarget(state, field)`: name the sign-here target; the same field
/// (by ref) changes nothing.
pub fn set_target(state: &Rc<SignatureState>, field: Option<Rc<Value>>) -> Rc<SignatureState> {
    let unchanged = same(&state.target, &field)
        || matches!((&state.target, &field), (Some(c), Some(f)) if same_field_ref(c, f));
    if unchanged {
        return state.clone();
    }
    Rc::new(SignatureState { target: field, ..(**state).clone() })
}

/// `setBusy(state, busy)`.
pub fn set_busy(state: &Rc<SignatureState>, busy: bool) -> Rc<SignatureState> {
    if state.busy == busy {
        return state.clone();
    }
    Rc::new(SignatureState { busy, ..(**state).clone() })
}

// ── projections ──

/// The verdict's `signature.index`.
pub(crate) fn verdict_index(verdict: &Value) -> Option<&Value> {
    verdict.get("signature").and_then(|s| s.get("index"))
}

/// `newlyInvalidated(previous, next)`: the verdicts that turned invalid
/// because of unsaved edits: a save would invalidate them
/// (`invalidationPredicted`, by its truthiness), and they were not already
/// invalid in the previous validation (a signature that held, or was never
/// judged).
pub fn newly_invalidated(previous: Option<&Value>, next: &Value) -> Vec<Value> {
    next.as_array()
        .into_iter()
        .flatten()
        .filter(|verdict| {
            if !verdict.get("invalidationPredicted").is_some_and(truthy) {
                return false;
            }
            let before = previous.and_then(Value::as_array).and_then(|earlier| {
                earlier.iter().find(|e| strict_eq(verdict_index(e), verdict_index(verdict)))
            });
            before.is_none_or(|b| b.get("summary").and_then(Value::as_str) != Some("invalid"))
        })
        .cloned()
        .collect()
}

// ── the signatures mirror ──

/// `emptySignatureRecord()`: the mirrored facts, `{ snapshot, pending }`.
pub fn empty_signature_record() -> Value {
    json!({ "snapshot": null, "pending": null })
}

/// A record's `snapshot`, `None` for `null`.
pub fn snapshot_of(record: &Value) -> Option<&Value> {
    record.get("snapshot").filter(|s| !s.is_null())
}

/// A record's `pending`, `None` for `null`.
pub fn pending_of(record: &Value) -> Option<&Value> {
    record.get("pending").filter(|s| !s.is_null())
}

/// `hasSignedField(snapshot)`: something in the snapshot is signed (by the
/// truthiness of `signed`).
pub fn has_signed_field(snapshot: Option<&Value>) -> bool {
    snapshot.and_then(|s| s.get("signatures")).and_then(Value::as_array).is_some_and(|signatures| {
        signatures.iter().any(|signature| signature.get("signed").is_some_and(truthy))
    })
}

/// `completeResultOf(event)`: the result a `signatures.completed` event
/// carries, without the event envelope. A member the event lacks prints as
/// `undefined`.
pub fn complete_result_of(event: &Value) -> Value {
    let mut out = Map::new();
    for key in ["status", "signature", "version", "previous", "protection", "meta"] {
        out.insert(key.into(), event.get(key).cloned().unwrap_or_else(epdf_kernel::undefined));
    }
    Value::Object(out)
}

/// `withCompletedSignature(snapshot, event)`: the sealed field's facts and
/// the protection now in force.
fn with_completed_signature(snapshot: Option<&Value>, event: &Value) -> Value {
    let Some(snapshot) = snapshot else { return Value::Null };
    let sealed = event.get("signature").cloned().unwrap_or_else(epdf_kernel::undefined);
    let sealed_field = sealed.get("field").cloned().unwrap_or(Value::Null);
    let mut next = snapshot.as_object().cloned().unwrap_or_default();
    let signatures: Vec<Value> = snapshot
        .get("signatures")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|signature| {
            let field = signature.get("field").cloned().unwrap_or(Value::Null);
            if same_field_ref(&field, &sealed_field) { sealed.clone() } else { signature.clone() }
        })
        .collect();
    next.insert("signatures".into(), Value::Array(signatures));
    next.insert(
        "protection".into(),
        event.get("protection").cloned().unwrap_or_else(epdf_kernel::undefined),
    );
    Value::Object(next)
}

/// Events that change which signature fields exist; the snapshot lists
/// fields, so it is re-read.
const FIELD_SET_EVENTS: [&str; 5] = [
    "forms.created",
    "forms.deleted",
    "forms.widgetAdded",
    "forms.widgetRemoved",
    "forms.repaired",
];

/// `foldSignatureEvent(record, event)`: one confirmed document event
/// applied to the signature facts. Pure, the same for every origin.
pub fn fold_signature_event(record: &Rc<Value>, event: &Value) -> Fold {
    let kind = event.get("type").and_then(Value::as_str).unwrap_or_default();
    let with = |key: &str, value: Value| {
        let mut next = record.as_object().cloned().unwrap_or_default();
        next.insert(key.into(), value);
        Fold::Value(Rc::new(Value::Object(next)))
    };
    match kind {
        "signatures.prepared" => with(
            "pending",
            json!({
                "signingId": event.get("signingId").cloned().unwrap_or_else(epdf_kernel::undefined),
                "field": event.get("field").cloned().unwrap_or_else(epdf_kernel::undefined),
            }),
        ),
        "signatures.cancelled" => {
            if pending_of(record).is_some() {
                with("pending", Value::Null)
            } else {
                Fold::Value(record.clone())
            }
        }
        "signatures.completed" => Fold::Value(Rc::new(json!({
            "snapshot": with_completed_signature(snapshot_of(record), event),
            "pending": null,
        }))),
        kind if FIELD_SET_EVENTS.contains(&kind) => Fold::Reload,
        _ => Fold::Value(record.clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A verdict by what a save would write (`summary`) and what the loaded
    /// file says (`persisted`), with `invalidationPredicted` as
    /// `validateSignatures` fills it.
    fn verdict(index: u32, summary: &str, persisted: &str) -> Value {
        json!({
            "signature": { "index": index, "field": { "kind": "objectNumber", "objectNumber": 9 } },
            "summary": summary,
            "persistedSummary": persisted,
            "invalidationPredicted": summary == "invalid" && persisted != "invalid",
            "modifications": { "basis": if summary == persisted { "persisted" } else { "working-copy" } },
        })
    }

    fn indexes(verdicts: &[Value]) -> Vec<Value> {
        verdicts.iter().map(|v| verdict_index(v).cloned().unwrap_or(Value::Null)).collect()
    }

    // ts: packages/plugin/signature/test/model.test.ts:80
    #[test]
    fn newly_invalidated_names_only_the_verdicts_unsaved_edits_turned_invalid() {
        let held = json!([verdict(0, "valid", "valid"), verdict(1, "invalid", "valid")]);
        let next = json!([verdict(0, "invalid", "valid"), verdict(1, "invalid", "valid")]);
        // Once per edge: the second one was invalid for the same reason before.
        assert_eq!(indexes(&newly_invalidated(Some(&held), &next)), vec![json!(0)]);
        assert_eq!(
            newly_invalidated(None, &json!([verdict(0, "invalid", "invalid")])),
            Vec::<Value>::new()
        );
        // A signer nobody vouches for holds in the file too; one never judged
        // before counts.
        let untrusted = json!([verdict(0, "invalid", "valid-untrusted")]);
        assert_eq!(indexes(&newly_invalidated(None, &untrusted)), vec![json!(0)]);
    }

    // ts: packages/plugin/signature/test/model.test.ts:93
    #[test]
    fn newly_invalidated_leaves_out_a_signature_that_is_invalid_in_the_loaded_file() {
        // Judged with unsaved edits, and invalid before them: a changed signed
        // byte, a forbidden change saved in the file, a withdrawn certificate.
        // The edits are not why.
        let mut with_edits = verdict(0, "invalid", "invalid");
        with_edits["modifications"] = json!({ "verdict": "permitted", "basis": "working-copy" });
        let next = json!([with_edits]);
        assert_eq!(newly_invalidated(None, &next), Vec::<Value>::new());
        let valid = json!([verdict(0, "valid", "valid")]);
        assert_eq!(newly_invalidated(Some(&valid), &next), Vec::<Value>::new());
        let indeterminate = json!([verdict(0, "indeterminate", "indeterminate")]);
        assert_eq!(newly_invalidated(Some(&indeterminate), &next), Vec::<Value>::new());
    }
}
