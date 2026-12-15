//! `write/finish.ts`: signing as the last step. `finish()` seals one
//! person's part with one signature: it picks their signature field, writes
//! the day of signing into their `date-signed` fields, writes what they are
//! still typing, checks their fields with the form plugin's
//! `validateValues()` and that the signature field holds a mark, asks for
//! the key, has the engine prepare the signing, checks the form the engine
//! prepared, and only then lets the key sign, through the one-shot sealing
//! of `write/sign.rs`, which keeps the mark the field shows.
//!
//! What is sealed is what was checked. The last check is made after the
//! engine has prepared the signing, from where it refuses every change, and
//! it reads the form as the engine holds it (`validateConfirmed()`). A field
//! in no group locks the fields in no group that hold a value; the lock is
//! chosen before the prepare and compared after it with the form the engine
//! held, and where they differ the signing is cancelled and prepared again.
//!
//! `afterPrepare` reaches `epdf-signature-core` through
//! `sign_after_prepare`, which `seal()` calls (CU-C5-D4, CU-C6a decisions).

use std::cell::RefCell;
use std::rc::Rc;

use epdf_kernel::Error;
use epdf_kernel::error::{code, plugin_error};
use epdf_kernel::rt::Promise;
use epdf_kernel::signal::AbortSignal;
use epdf_signature_core::{CmsSigner, SignerPort, field_holds_value, field_value_facts_of};
use serde_json::{Value, json};

use crate::contract::{OperationOptions, SignFieldInput, SigningKey};
use crate::controller::SignatureCapability;
use crate::js::truthy;
use crate::services::errors::verb;
use crate::sync::validation::import_module;
use crate::write::sign::{SealSteps, cancelled};

/// How often `finish()` prepares a signing before it gives up: once, and
/// again each time the form the engine prepared takes another lock than
/// the one chosen before the prepare.
const ATTEMPTS: usize = 3;

/// The message of the error `afterPrepare` stops a prepared signing with
/// (`Stopped`); the outcome itself is kept beside it.
const STOPPED: &str = "finish() stopped a prepared signing";

/// `SignatureFinishOptions`: which field to sign, and what `sign()` takes
/// about the signature. Everything can be left out.
#[derive(Clone, Default)]
pub struct SignatureFinishOptions {
    /// The signature field to sign; the first one you may sign and haven't.
    pub field: Option<Value>,
    /// A per-call key; the `key` setting otherwise.
    pub signing_key: Option<SigningKey>,
    /// A per-call timestamp authority: `Some(None)` signs without one.
    pub timestamp_authority: Option<Option<CmsSigner>>,
    pub signer: Option<Value>,
    pub certify: Option<Value>,
    /// What the signature locks: `None` is the signer's part, `Some(None)`
    /// (`null`) adds no lock of `finish()`'s own.
    pub lock: Option<Option<Value>>,
    /// The room reserved for the signature, as for
    /// [`SignFieldInput::contents_size_bytes`](crate::contract::SignFieldInput).
    pub contents_size_bytes: Option<Value>,
    pub signal: Option<AbortSignal>,
}

/// What `finish()` resolves, or a prepared signing that was cancelled
/// because the form the engine held takes another lock (`Changed`).
#[derive(Clone)]
enum Outcome {
    Done(Value),
    Changed(Vec<String>),
}

/// The lock one prepare asks for (`ChosenLock`): `own` are the names
/// `finish()` chose itself, `None` where the lock isn't its to choose.
#[derive(Clone)]
struct ChosenLock {
    lock: Option<Value>,
    own: Option<Vec<String>>,
}

fn name_of(field: &Value) -> Value {
    field.get("name").cloned().unwrap_or_else(epdf_kernel::undefined)
}

fn list(value: &Value, key: &str) -> Vec<Value> {
    value.get(key).and_then(Value::as_array).cloned().unwrap_or_default()
}

/// `filledInNoGroup(fields)`: the fields in no group that hold a value, by
/// name: what a signature in no group locks.
fn filled_in_no_group(fields: &[Value]) -> Vec<String> {
    fields
        .iter()
        .filter(|each| {
            each.get("groupId").is_some_and(Value::is_null)
                && each.get("kind").and_then(Value::as_str) != Some("signature")
                && field_holds_value(&field_value_facts_of(each))
        })
        .map(|each| crate::js::template(each.get("name")))
        .collect()
}

/// `sameNames(left, right)`.
fn same_names(left: &[String], right: &[String]) -> bool {
    left.len() == right.len() && left.iter().all(|name| right.contains(name))
}

/// `holdsMarkIn(snapshot, field)`: whether a mark is drawn in one of the
/// field's boxes, in a form read from the engine.
fn holds_mark_in(snapshot: &Value, field: &Value) -> bool {
    let rows = list(snapshot, "widgets");
    list(field, "widgets").iter().any(|widget| {
        rows.iter().any(|row| {
            row.get("hasMark").is_some_and(truthy)
                && row.get("ref").and_then(|r| r.get("kind")).and_then(Value::as_str)
                    == Some("objectNumber")
                && crate::js::strict_eq(
                    row.get("ref").and_then(|r| r.get("objectNumber")),
                    widget.get("objectNumber"),
                )
        })
    })
}

/// `incompleteOf(check, own, refused)`: what `finish()` resolves for a form
/// with something missing or invalid; `None` for a complete one. `own` is
/// the signature field while it holds no mark; `refused` are the fields
/// whose typed text was refused, each invalid with no message of its own.
fn incomplete_of(check: &Value, own: Option<&Value>, refused: &[Value]) -> Option<Value> {
    let mut missing = list(check, "missing");
    let checked = list(check, "invalid");
    if let Some(own) = own
        && !missing.iter().any(|other| name_of(other) == name_of(own))
    {
        missing.push(own.clone());
    }
    let mut invalid: Vec<Value> = refused
        .iter()
        .filter(|typed| {
            !checked
                .iter()
                .any(|other| name_of(other.get("field").unwrap_or(&Value::Null)) == name_of(typed))
        })
        .map(|typed| json!({ "field": typed, "message": null }))
        .collect();
    invalid.extend(checked);
    if missing.is_empty() && invalid.is_empty() {
        return None;
    }
    Some(json!({ "status": "incomplete", "missing": missing, "invalid": invalid }))
}

impl SignatureCapability {
    /// `pick(named)`: the field to sign, with its name: the one named, or
    /// the first that is the session's to sign and unsigned.
    fn pick(&self, named: Option<&Value>) -> Result<(Value, String), Error> {
        let address = match named {
            Some(named) => Some(named.clone()),
            None => self.list_own_unsigned().into_iter().next(),
        };
        let Some(address) = address else {
            return Err(plugin_error(
                code::NOT_FOUND,
                "signature",
                "no signature field is left for you to sign",
                None,
                None,
            ));
        };
        let Some(signature) = self.find_signature(&address) else {
            return Err(plugin_error(
                code::NOT_FOUND,
                "signature",
                "no signature field at that address",
                None,
                None,
            ));
        };
        let name = crate::js::template(signature.get("fieldName"));
        if signature.get("signed").is_some_and(truthy) {
            return Err(plugin_error(
                code::CONFLICT,
                "signature",
                format!("'{name}' is signed"),
                None,
                None,
            ));
        }
        Ok((signature.get("field").cloned().unwrap_or_else(epdf_kernel::undefined), name))
    }

    /// `incompleteAsShown(field, signal, refused)`: the form as it shows,
    /// checked. It decides no seal.
    fn incomplete_as_shown(
        &self,
        field: Value,
        signal: Option<AbortSignal>,
        refused: Vec<Value>,
    ) -> Promise<Option<Value>> {
        let this = self.clone();
        Promise::spawn(async move {
            let check = this.form().validate_values(signal).await?;
            let own = this.form().get(&field);
            let unmarked = own.filter(|_| {
                !this
                    .form()
                    .get_widgets(&field)
                    .iter()
                    .any(|widget| widget.get("hasMark").is_some_and(truthy))
            });
            Ok(incomplete_of(&check, unmarked.as_deref(), &refused))
        })
    }

    /// `writeSigningDate(signal)`: the day of signing, as one change. A
    /// write the engine refuses rejects with its error.
    fn write_signing_date(&self, signal: Option<AbortSignal>) -> Promise<()> {
        let dated = self.form().set_signing_date(signal);
        Promise::spawn(async move {
            let dated = dated.await?;
            let Some(undated) = list(&dated, "failed").into_iter().next() else { return Ok(()) };
            let error = undated.get("error").cloned().unwrap_or(Value::Null);
            Err(plugin_error(
                error.get("code").and_then(Value::as_str).unwrap_or(code::OPERATION_FAILED),
                "signature",
                crate::js::template(error.get("message")),
                None,
                Some(json!({ "field": undated.get("ref").cloned().unwrap_or(Value::Null) })),
            ))
        })
    }

    /// `chooseLock(field, asked, filled)`: the lock the signing asks for;
    /// none leaves it to the engine.
    fn choose_lock(
        &self,
        field: &Value,
        asked: Option<&Option<Value>>,
        filled: Option<&Vec<String>>,
    ) -> ChosenLock {
        if let Some(asked) = asked {
            return ChosenLock { lock: asked.clone(), own: None };
        }
        let signed = self.form().get(field);
        let in_no_group =
            signed.as_ref().is_some_and(|f| f.get("groupId").is_some_and(Value::is_null));
        let own_lock = self.find_signature(field).and_then(|s| s.get("lock").cloned());
        if !in_no_group || own_lock.as_ref().is_some_and(truthy) {
            return ChosenLock { lock: None, own: None };
        }
        let own = match filled {
            Some(filled) => filled.clone(),
            None => {
                let fields = self
                    .form()
                    .get_snapshot()
                    .map(|snapshot| list(&snapshot, "fields"))
                    .unwrap_or_default();
                filled_in_no_group(&fields)
            }
        };
        let lock = (!own.is_empty()).then(|| json!({ "action": "include", "fields": own }));
        ChosenLock { lock, own: Some(own) }
    }

    /// `stopOf(name, chosen, signal)`: the last check, with the signing
    /// prepared: of the form as the engine holds it. Resolves why the
    /// signing must stop, or `None` when the key may sign.
    fn stop_of(
        &self,
        name: String,
        chosen: ChosenLock,
        signal: Option<AbortSignal>,
    ) -> Promise<Option<Outcome>> {
        let confirmed = self.form().validate_confirmed(signal);
        Promise::spawn(async move {
            let confirmed = confirmed.await?;
            let snapshot = confirmed.get("snapshot").cloned().unwrap_or(Value::Null);
            let fields = list(&snapshot, "fields");
            let Some(own) =
                fields.iter().find(|each| crate::js::template(each.get("name")) == name)
            else {
                return Err(plugin_error(
                    code::NOT_FOUND,
                    "signature",
                    format!("'{name}' is no longer a field"),
                    None,
                    None,
                ));
            };
            let unmarked = (!holds_mark_in(&snapshot, own)).then_some(own);
            if let Some(incomplete) = incomplete_of(&confirmed, unmarked, &[]) {
                return Ok(Some(Outcome::Done(incomplete)));
            }
            let filled = filled_in_no_group(&fields);
            Ok(match chosen.own {
                Some(own) if !same_names(&own, &filled) => Some(Outcome::Changed(filled)),
                _ => None,
            })
        })
    }

    /// `sealChecked(field, name, key, options, filled)`: one prepared
    /// signing: the typed text written, the lock chosen, the engine's
    /// prepare, the last check, and the seal.
    fn seal_checked(
        &self,
        field: Value,
        name: String,
        key: SignerPort,
        options: SignatureFinishOptions,
        filled: Option<Vec<String>>,
    ) -> Promise<Outcome> {
        let this = self.clone();
        Promise::spawn(async move {
            let signal = options.signal.clone();
            // Typed text the form refuses is known before anything is
            // prepared.
            let refused = this.write_typing().await?;
            if !refused.is_empty()
                && let Some(mistyped) =
                    this.incomplete_as_shown(field.clone(), signal.clone(), refused).await?
            {
                return Ok(Outcome::Done(mistyped));
            }
            let chosen = this.choose_lock(&field, options.lock.as_ref(), filled.as_ref());
            let stopped: Rc<RefCell<Option<Outcome>>> = Rc::default();
            let (check, held, check_signal) = (this.clone(), stopped.clone(), signal.clone());
            let check_chosen = chosen.clone();
            let after_prepare: Rc<dyn Fn() -> Promise<()>> = Rc::new(move || {
                let stop = check.stop_of(name.clone(), check_chosen.clone(), check_signal.clone());
                let held = held.clone();
                Promise::spawn(async move {
                    match stop.await? {
                        Some(outcome) => {
                            *held.borrow_mut() = Some(outcome);
                            Err(Error::new(STOPPED))
                        }
                        None => Ok(()),
                    }
                })
            });
            let input = SignFieldInput {
                field: field.clone(),
                mark: None,
                signing_key: Some(SigningKey::port(key)),
                signer: options.signer.clone(),
                appearance: None,
                certify: options.certify.clone(),
                lock: chosen.lock.clone(),
                timestamp_authority: options.timestamp_authority.clone(),
                contents_size_bytes: options.contents_size_bytes.clone(),
            };
            let sealed = this
                .seal(
                    input,
                    OperationOptions { signal },
                    SealSteps { after_prepare: Some(after_prepare), ..Default::default() },
                )
                .await;
            match sealed {
                Ok(result) => Ok(Outcome::Done(
                    json!({ "status": "signed", "field": field, "result": result }),
                )),
                Err(error) if error.message == STOPPED => match stopped.borrow_mut().take() {
                    Some(outcome) => Ok(outcome),
                    None => Err(error),
                },
                Err(error) => Err(error),
            }
        })
    }

    /// `finish(options)`, unwrapped.
    fn finish_raw(&self, options: SignatureFinishOptions) -> Promise<Value> {
        let this = self.clone();
        Promise::spawn(async move {
            let signal = options.signal.clone();
            if let Some(signal) = signal.as_ref().filter(|s| s.aborted()) {
                return Err(cancelled(signal));
            }
            // The fields and the signatures are read before a field is
            // picked from them.
            if this.snapshot().is_none() {
                this.cancellable(signal.clone(), this.mirror().settled()).await?;
            }
            if this.form().get_snapshot().is_none() {
                this.form().refresh(signal.clone()).await?;
            }
            let (field, name) = this.pick(options.field.as_ref())?;
            this.assert_may_sign(&field, options.certify.as_ref(), "signature.finish")?;
            if this.0.finishing.get() {
                return Err(plugin_error(
                    code::CONFLICT,
                    "signature",
                    "another finish() is running",
                    None,
                    None,
                ));
            }
            if let Some(pending) = this.get_pending() {
                return Err(plugin_error(
                    code::CONFLICT,
                    "signature",
                    format!(
                        "a signing is pending ({}); complete or cancel it first",
                        pending.signing_id
                    ),
                    None,
                    None,
                ));
            }
            // The key itself is asked for once the form is complete; that
            // there is one is known now.
            if options.signing_key.is_none() && this.settings().signing_key.is_none() {
                return Err(plugin_error(
                    code::INVALID_INPUT,
                    "signature",
                    "no key: set the `key` setting or pass one with the call",
                    None,
                    None,
                ));
            }
            this.0.finishing.set(true);
            let busy = this.clone();
            // `return await withBusy(...)` inside `try`, `finishing` reset in
            // `finally`.
            let outcome = this
                .with_busy(move || {
                    Promise::spawn(async move {
                        // First, so the rules that read it are asked with the
                        // day that is sealed.
                        busy.write_signing_date(signal.clone()).await?;
                        let refused = busy.write_typing().await?;
                        if let Some(incomplete) =
                            busy.incomplete_as_shown(field.clone(), signal.clone(), refused).await?
                        {
                            return Ok(incomplete);
                        }
                        // The key may take its time: a function may ask the
                        // person for a PIN. The cryptography loads here too.
                        let key = busy
                            .cancellable(
                                signal.clone(),
                                busy.resolve_key(options.signing_key.clone()),
                            )
                            .await?;
                        let import = Promise::spawn(async {
                            import_module().await;
                            Ok(())
                        });
                        busy.cancellable(signal.clone(), import).await?;
                        // Again: the day may have turned while the key was asked
                        // for. The last check sees it.
                        busy.write_signing_date(signal.clone()).await?;
                        let mut filled: Option<Vec<String>> = None;
                        for _ in 0..ATTEMPTS {
                            let outcome = busy
                                .seal_checked(
                                    field.clone(),
                                    name.clone(),
                                    key.clone(),
                                    options.clone(),
                                    filled.take(),
                                )
                                .await?;
                            match outcome {
                                Outcome::Done(result) => return Ok(result),
                                Outcome::Changed(now) => filled = Some(now),
                            }
                        }
                        Err(plugin_error(
                            code::CONFLICT,
                            "signature",
                            "the form kept changing while it was being signed; nothing is signed",
                            None,
                            None,
                        ))
                    })
                })
                .await;
            this.0.finishing.set(false);
            outcome
        })
    }

    /// `finish(options)`: seal your part as the last step, with one
    /// signature. Resolves `{ status: 'signed', field, result }`, or
    /// `{ status: 'incomplete', missing, invalid }` when something is
    /// missing or invalid at either check: nothing is signed then. Rejects
    /// before anything is checked or written for no field to sign, a field
    /// you may not sign, a signed field, another `finish()` running, a
    /// pending two-step signing, or no key. Waits for the reads of the
    /// signed version as `sign()` does: a successful form read shows the
    /// locks.
    pub fn finish(&self, options: SignatureFinishOptions) -> Promise<Value> {
        verb(self.finish_raw(options))
    }
}
