//! `write/prefill.ts`: the values the app already has: `prefill()` writes
//! them into the session's own empty fields, by each field's purpose
//! (`services/purposes.rs`). One change, so one step to undo. A text field
//! and a dropdown take such a value; another kind of field has none to
//! prefill. A field anyone fills in is left (`'for-anyone'`): a name or an
//! address is one signer's.
//!
//! The day of signing is written once more when the person seals their
//! part: `setSigningDate()` writes today's date into the session's own
//! `date-signed` fields whatever they hold, so the revision a signature
//! covers says the day it was made.

use epdf_kernel::rt::Promise;
use epdf_kernel::signal::AbortSignal;
use serde_json::{Value, json};

use crate::read::fields::is_empty_in;
use crate::services::purposes::PurposeValue;
use crate::value::{get, str_of};
use crate::write::cancelled::throw_if_cancelled;

impl crate::controller::Core {
    /// `prefill(options)`: fill in the session's own empty fields whose
    /// purpose the app has a value for, as one change and one step to undo.
    /// Resolves `{ applied, skipped, failed }`.
    pub fn prefill(&self, signal: Option<AbortSignal>) -> Promise<Value> {
        let me = self.rc();
        Promise::spawn(async move {
            throw_if_cancelled(signal.as_ref())?;
            if me.view().snapshot.is_none() {
                me.fields.settled().await?;
            }
            let mut entries: Vec<(Value, Value)> = Vec::new();
            let mut skipped: Vec<Value> = Vec::new();
            let index = me.view();
            for field in index.fields() {
                if !matches!(str_of(field, "kind"), Some("text" | "combobox")) {
                    continue;
                }
                // Another person's field is theirs to fill in.
                if !me.may_fill(field) {
                    continue;
                }
                let value = me.purpose_value_for(field);
                if value == PurposeValue::NoSource {
                    continue;
                }
                let reference = get(field, "ref").cloned().unwrap_or(Value::Null);
                let anyone =
                    get(field, "assignment").and_then(|a| str_of(a, "kind")) == Some("anyone");
                if anyone {
                    skipped.push(json!({ "ref": reference, "reason": "for-anyone" }));
                } else if !is_empty_in(&index, field) {
                    skipped.push(json!({ "ref": reference, "reason": "filled" }));
                } else {
                    match value {
                        PurposeValue::Text(text) if !text.is_empty() => {
                            entries.push((reference, json!({ "value": text })));
                        }
                        _ => skipped.push(json!({ "ref": reference, "reason": "no-value" })),
                    }
                }
            }
            if entries.is_empty() {
                return Ok(json!({ "applied": [], "skipped": skipped, "failed": [] }));
            }
            let plain = me.fill_plain(entries, signal, "form.prefill").await?;
            let failed: Vec<Value> =
                plain.failed.into_iter().map(|(r, e)| json!({ "ref": r, "error": e })).collect();
            Ok(json!({ "applied": plain.applied, "skipped": skipped, "failed": failed }))
        })
    }

    /// `setSigningDate(options)`: write today's date into the session's own
    /// `date-signed` fields, whatever they hold, as one change and one step
    /// to undo. A field anyone fills in is skipped (`'for-anyone'`), and so
    /// is one that holds today's date already (`'filled'`). Resolves
    /// `{ applied, skipped, failed }`.
    pub fn set_signing_date(&self, signal: Option<AbortSignal>) -> Promise<Value> {
        let me = self.rc();
        Promise::spawn(async move {
            throw_if_cancelled(signal.as_ref())?;
            if me.view().snapshot.is_none() {
                me.fields.settled().await?;
            }
            let mut entries: Vec<(Value, Value)> = Vec::new();
            let mut skipped: Vec<Value> = Vec::new();
            for field in me.view().fields() {
                if str_of(field, "purpose") != Some("date-signed") {
                    continue;
                }
                if !matches!(str_of(field, "kind"), Some("text" | "combobox")) {
                    continue;
                }
                if !me.may_fill(field) {
                    continue;
                }
                let PurposeValue::Text(value) = me.purpose_value_for(field) else { continue };
                let reference = get(field, "ref").cloned().unwrap_or(Value::Null);
                let anyone =
                    get(field, "assignment").and_then(|a| str_of(a, "kind")) == Some("anyone");
                if anyone {
                    skipped.push(json!({ "ref": reference, "reason": "for-anyone" }));
                } else if str_of(field, "value") == Some(value.as_str()) {
                    skipped.push(json!({ "ref": reference, "reason": "filled" }));
                } else {
                    entries.push((reference, json!({ "value": value })));
                }
            }
            if entries.is_empty() {
                return Ok(json!({ "applied": [], "skipped": skipped, "failed": [] }));
            }
            let plain = me.fill_plain(entries, signal, "form.setSigningDate").await?;
            let failed: Vec<Value> =
                plain.failed.into_iter().map(|(r, e)| json!({ "ref": r, "error": e })).collect();
            Ok(json!({ "applied": plain.applied, "skipped": skipped, "failed": failed }))
        })
    }
}
