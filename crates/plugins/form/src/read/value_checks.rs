//! `read/value-checks.ts`: the whole form checked against its own rules,
//! with nothing written: `validateValues()`.
//!
//! A value is checked when it is entered (`write/fill.rs`). One that got
//! into the form another way wasn't. This check asks, for each field of the
//! user's that holds something, what entering its value now would be told:
//! where the document's scripts run, the field's keystroke and validate
//! scripts (`FormScripts::check`), in a realm of the check's own
//! (`services/scripting.rs`), with a dropdown's date or time rule checked by
//! the field's own check, as in a write; where they don't, a date or a time
//! field's own check (`write/own_format.rs`).
//!
//! It takes its turn on the form's queue, after the fills on their way.
//! Every part of its answer is of the form as it shows when that turn comes.
//! A form that could not be read, or whose last read failed by then, has no
//! answer: the check reads it again, rejects when that fails, and never
//! calls it valid.
//!
//! `validateConfirmed()` is the same check of another form: the one the
//! engine holds, read from it for the check, with nothing of this session's
//! pending changes in it. It is for a caller that has made the engine refuse
//! changes (the signature plugin, with a signing prepared) and must judge
//! exactly what is about to be sealed.

use std::rc::Rc;

use epdf_kernel::Error;
use epdf_kernel::error::{code, plugin_error, to_plugin_error};
use epdf_kernel::mirror::ResourceStatus;
use epdf_kernel::rt::Promise;
use epdf_kernel::signal::AbortSignal;
use serde_json::{Value, json};

use crate::controller::CAPABILITY;
use crate::model::{FieldIndex, Snapshot, empty_field_index, index_loaded_fields, is_signing_date};
use crate::read::fields::{is_empty_in, value_of};
use crate::scripting::controller::{FormScripts, ScriptStatus};
use crate::value::get;
use crate::write::cancelled::throw_if_cancelled;
use crate::write::own_format::{
    OwnFormatOutcome, own_format_of, stands_in_for_keystroke, today_of,
};

const OPERATION: &str = "form.validateValues";

/// `hasRule(field)`: a validate script, or a text field's keystroke script.
fn has_rule(field: &Value) -> bool {
    let actions = get(field, "actions");
    let held = |key: &str| crate::value::truthy(actions.and_then(|a| get(a, key)));
    held("validate") || (crate::value::str_of(field, "kind") == Some("text") && held("keystroke"))
}

/// A refused value, `{ field, message }`.
fn invalid(field: &Value, message: Option<String>) -> Value {
    json!({ "field": field, "message": message })
}

impl crate::controller::Core {
    /// `formRead()`: the form's fields, read, and no read of them failed
    /// since. A read that failed is made again, and its failure is the
    /// check's.
    async fn form_read(&self) -> Result<(), Error> {
        if self.fields.get_status() == ResourceStatus::Ready {
            return Ok(());
        }
        self.fields.settled().await?;
        if self.fields.get_status() == ResourceStatus::Ready {
            return Ok(());
        }
        self.fields.ensure_loaded().await?;
        if self.fields.get_status() == ResourceStatus::Ready {
            return Ok(());
        }
        // A session that may not read the form: the read is never made, so it never fails.
        self.assert_allowed("doc.forms.read", OPERATION)?;
        Err(plugin_error(code::NOT_READY, CAPABILITY, "the form has not been read", None, None))
    }

    /// `held(index)`: the fields whose value a rule could refuse, in page
    /// order: the user's own that hold something, never the day of signing.
    fn held_fields(&self, index: &FieldIndex) -> Vec<Rc<Value>> {
        let mine = index
            .fields()
            .iter()
            .filter(|f| self.may_fill(f) && !is_signing_date(f) && !is_empty_in(index, f))
            .cloned()
            .collect();
        self.in_page_order(index, mine)
    }

    /// `ownCheck(field)`: a date or a time field's own check of the value it
    /// holds.
    fn own_check(&self, field: &Value) -> Option<Value> {
        let value = value_of(field)?;
        let today = today_of(self.cx.clock().today());
        match own_format_of(field, &value, &today)? {
            OwnFormatOutcome::Rejected { message, .. } => Some(invalid(field, Some(message))),
            OwnFormatOutcome::Accepted { .. } => None,
        }
    }

    /// `check(index, options)`: the values of `index` a rule refuses.
    async fn check_values(
        &self,
        index: &FieldIndex,
        signal: Option<AbortSignal>,
    ) -> Result<Vec<Value>, Error> {
        let Some(form) = index.whole_snapshot() else { return Ok(Vec::new()) };
        let mine = self.held_fields(index);
        if !self.has_checker(index) {
            return Ok(mine.iter().filter_map(|field| self.own_check(field)).collect());
        }
        // A rule the pipeline doesn't run comes first, as in a write: a value
        // it refuses never reaches the field's scripts.
        let mut refused: Vec<Option<Value>> = mine
            .iter()
            .map(|field| if stands_in_for_keystroke(field) { self.own_check(field) } else { None })
            .collect();
        let scripted: Vec<(usize, Value)> = mine
            .iter()
            .enumerate()
            .filter(|(at, field)| refused[*at].is_none() && has_rule(field))
            .map(|(at, field)| (at, (**field).clone()))
            .collect();
        if !scripted.is_empty() {
            // One realm for the whole check, the fields in page order: every
            // rule reads the same form, and one that keeps something in a
            // variable leaves it for the rules after it.
            let body_form = form.clone();
            let answers = self
                .in_own_realm(form, move |scripts: FormScripts| {
                    Ok(Promise::spawn(async move {
                        let mut answers: Vec<(usize, Value)> = Vec::new();
                        for (at, field) in scripted {
                            throw_if_cancelled(signal.as_ref())?;
                            let reference = get(&field, "ref").cloned().unwrap_or(Value::Null);
                            let result = scripts.check(body_form.clone(), reference).await?;
                            match result.status {
                                ScriptStatus::Failed => {
                                    let message =
                                        result.error.map(|e| e.message).unwrap_or_else(|| {
                                            format!(
                                                "the rules of field '{}' could not be run",
                                                crate::value::string_of(get(&field, "name"))
                                            )
                                        });
                                    return Err(plugin_error(
                                        code::OPERATION_FAILED,
                                        CAPABILITY,
                                        message,
                                        None,
                                        None,
                                    ));
                                }
                                ScriptStatus::Rejected => {
                                    answers.push((at, invalid(&field, result.message)));
                                }
                                ScriptStatus::Accepted => {}
                            }
                        }
                        Ok(answers)
                    }))
                })
                .await?;
            for (at, answer) in answers {
                refused[at] = Some(answer);
            }
        }
        Ok(refused.into_iter().flatten().collect())
    }

    /// `validateValues(options)`: what `validate()` returns, and `invalid`,
    /// each field of yours whose value one of its own rules refuses. `valid`
    /// is `true` when `missing` and `invalid` are both empty.
    pub fn validate_values(&self, signal: Option<AbortSignal>) -> Promise<Value> {
        let me = self.rc();
        Promise::spawn(async move {
            let checked = async {
                throw_if_cancelled(signal.as_ref())?;
                // A write made before the form is first read waits for its
                // fields before it takes its place in the queue. The check
                // waits the same way, so it stays behind the writes asked for
                // before it.
                if me.view().snapshot.is_none() {
                    me.cancellable(signal.clone(), me.fields.settled()).await?;
                }
                let turn_me = me.clone();
                let turn_signal = signal.clone();
                let queued = me.enqueue.run_with(
                    move || {
                        Ok(Promise::spawn(async move {
                            // Whether the form is read is asked when the
                            // check's turn comes, not when it is asked for.
                            turn_me.form_read().await?;
                            // One form for the whole answer, read before the
                            // first rule runs.
                            let index = turn_me.view();
                            let required = turn_me.validation_of(&index);
                            let invalid = turn_me.check_values(&index, turn_signal).await?;
                            let mut answer = required.to_json();
                            answer["valid"] = json!(required.valid && invalid.is_empty());
                            answer["invalid"] = Value::Array(invalid);
                            Ok(answer)
                        }))
                    },
                    signal.clone(),
                );
                me.cancellable(signal.clone(), queued).await
            };
            checked.await.map_err(|error| to_plugin_error(CAPABILITY, &error))
        })
    }

    /// `validateConfirmed(options)`: `validateValues()` of the form as the
    /// engine holds it, read from the engine for this check, with none of
    /// this session's pending changes in it, and with the form that was
    /// read (`snapshot`). It takes no turn on the queue: a fill on its way
    /// is no part of this form.
    pub fn validate_confirmed(&self, signal: Option<AbortSignal>) -> Promise<Value> {
        let me = self.rc();
        Promise::spawn(async move {
            let checked = async {
                throw_if_cancelled(signal.as_ref())?;
                let Some(doc) = me.doc() else {
                    return Err(Error::new("[form] no document to read"));
                };
                let read = doc.call("forms.list", None, Vec::new());
                let snapshot = me.cancellable(signal.clone(), read).await?;
                let index = index_loaded_fields(
                    &empty_field_index(),
                    Rc::new(Snapshot::new(snapshot.clone())),
                );
                let required = me.validation_of(&index);
                let invalid = me.check_values(&index, signal.clone()).await?;
                let mut answer = required.to_json();
                answer["valid"] = json!(required.valid && invalid.is_empty());
                answer["invalid"] = Value::Array(invalid);
                answer["snapshot"] = snapshot;
                Ok(answer)
            };
            checked.await.map_err(|error| to_plugin_error(CAPABILITY, &error))
        })
    }
}
