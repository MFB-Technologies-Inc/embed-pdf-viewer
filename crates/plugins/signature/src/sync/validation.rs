//! `sync/validation.ts`: judging the signatures. The viewer judges the
//! working copy by default (unsaved edits count), so the verdict is the one
//! the file a save produces will get; its `persistedSummary` says what the
//! loaded file says, and its `invalidationPredicted` tells a signature the
//! edits would invalidate from one that was invalid before them. The whole
//! document's verdict is made from the same verdicts and published with
//! them.
//!
//! Closing the document cancels all checks and prevents further
//! publication, including `onValidated` events. A new background check
//! cancels its predecessor. Manual checks can run side by side and publish
//! independently while their inputs are current.
//!
//! A change to the document or validation settings invalidates the verdicts
//! immediately. Only the new check waits for edits to pause. A manual check
//! still resolves for its caller if its inputs change, but its results
//! cannot update the session or fire `onValidated`.

use std::rc::{Rc, Weak};

use epdf_kernel::engine::DocumentHandle;
use epdf_kernel::error::{code, plugin_error};
use epdf_kernel::rt::{self, Promise};
use epdf_kernel::signal::AbortSignal;
use epdf_kernel::{Error, Unsubscribe};
use epdf_signature_core::trust::TrustPort;
use epdf_signature_core::{
    RevocationRequest, RevocationSource, ValidateOptions, document_verdict, validate_signatures,
};
use serde_json::Value;

use crate::contract::{SignatureValidateOptions, SignatureValidatedEvent};
use crate::controller::{Core, SignatureCapability};
use crate::model::{mark_validation_failed, mark_verdicts_pending, set_verdicts};
use crate::promise::adopt;

const REVALIDATE_DELAY_MS: f64 = 300.0;

/// What a validation lookup answers once its check no longer applies.
const VALIDATION_SETTINGS_CHANGED: &str =
    "signature validation settings changed or the check ended";

/// A stand-in for `validateSignatures`, as the plugin's own tests put one
/// in its place (`vi.mock('@embedpdf/core-signature')`), so a test decides
/// when each judgement ends and what it finds.
#[cfg(feature = "test-seams")]
pub type Validator = Rc<dyn Fn(Rc<dyn DocumentHandle>, ValidateOptions) -> Promise<Value>>;

#[cfg(feature = "test-seams")]
thread_local! {
    static VALIDATOR: std::cell::RefCell<Option<Validator>> = const { std::cell::RefCell::new(None) };
}

/// Put `validator` in the place of `validateSignatures` on this thread, or
/// the real one back with `None`; returns the one it replaces.
#[cfg(feature = "test-seams")]
pub fn replace_validator(validator: Option<Validator>) -> Option<Validator> {
    VALIDATOR.with(|v| std::mem::replace(&mut *v.borrow_mut(), validator))
}

/// `validateSignatures(doc, options)`.
fn validate_signatures_of(doc: Rc<dyn DocumentHandle>, options: ValidateOptions) -> Promise<Value> {
    #[cfg(feature = "test-seams")]
    if let Some(validator) = VALIDATOR.with(|v| v.borrow().clone()) {
        return validator(doc, options);
    }
    Promise::spawn(validate_signatures(doc, options))
}

/// `await import('@embedpdf/core-signature')` of the already loaded module,
/// as one turn. Node 24.20.0 resumes it eight turns after the call; the
/// vectors pass at one and at two, so they don't observe it (README, "Turn
/// order").
pub(crate) async fn import_module() {
    rt::tick().await;
}

/// [`import_module`] of a call that goes on to write what can't be taken
/// back. Upstream's import ends in a later turn than the call was made in,
/// so a caller that cancels right after the call is heard before anything is
/// written. With a `signal`, this gives the turn up too; every step up to
/// the engine call would otherwise run inside the call. Every call from the
/// browser or a native wrapper has one, made for it when the caller gave
/// none, since the answer itself can be aborted: those calls always wait,
/// up to about a second in a hidden tab. Only a Rust caller can have none.
pub(crate) async fn import_module_in_turn(signal: Option<&AbortSignal>) {
    import_module().await;
    if signal.is_some() {
        rt::host_turn().await;
    }
}

/// `Judgement`: one check's verdicts, and the whole document's verdict made
/// from them.
#[derive(Clone)]
struct Judgement {
    verdicts: Rc<Value>,
    /// `documentVerdict`: `None` for a document with nothing signed.
    document_verdict: Option<Rc<Value>>,
}

/// The guard around `validationRevocation` for one check: it asks the
/// source only while the check still applies. A check may still be waiting
/// for a reply when the app disables lookups; it must not start another
/// request through the previous source.
struct CheckRevocation {
    source: Rc<dyn RevocationSource>,
    trust: Rc<dyn TrustPort>,
    signal: Option<AbortSignal>,
    cap: Weak<Core>,
}

/// `left === right` for two ports: the same allocation, whatever vtable the
/// fat pointers carry.
fn same_port<T: ?Sized>(left: Option<&Rc<T>>, right: &Rc<T>) -> bool {
    left.is_some_and(|left| std::ptr::addr_eq(Rc::as_ptr(left), Rc::as_ptr(right)))
}

impl RevocationSource for CheckRevocation {
    fn fetch(&self, request: RevocationRequest) -> Promise<Vec<u8>> {
        let applies = !self.signal.as_ref().is_some_and(AbortSignal::aborted)
            && self.cap.upgrade().map(SignatureCapability).is_some_and(|cap| {
                let settings = cap.settings();
                cap.cx().is_open()
                    && same_port(settings.validation_revocation.as_ref(), &self.source)
                    && same_port(settings.trust.as_ref(), &self.trust)
            });
        if !applies {
            return Promise::rejected(Error::new(VALIDATION_SETTINGS_CHANGED));
        }
        self.source.fetch(request)
    }
}

/// `cancelled(error)`: a newer judgement took over, the caller cancelled,
/// or the document closed: none is a failure.
fn cancelled(error: &Error) -> bool {
    error.is_plugin_error(Some(code::OPERATION_CANCELLED))
        || error.is_plugin_error(Some(code::INSTANCE_CLOSED))
}

impl SignatureCapability {
    /// `whileWanted(signal, task)`: wait for `task` until the caller
    /// cancels or the document closes, whatever it waits for: the app's
    /// trust anchors and the revocation checks are no engine calls the
    /// close would end.
    fn while_wanted<T: Clone + 'static>(
        &self,
        signal: Option<AbortSignal>,
        task: Promise<T>,
    ) -> Promise<T> {
        self.cancellable(signal, self.cx().while_open(task))
    }

    /// `judge(options)`: the judgement, or `None` when the engine can't
    /// judge signatures. Publishes nothing.
    fn judge(&self, options: SignatureValidateOptions) -> Promise<Option<Judgement>> {
        let this = self.clone();
        Promise::spawn(async move {
            let doc = this.cx().doc()?;
            if !doc.has("signatures") {
                return Ok(None);
            }
            let settings = this.settings();
            let (trust, validation_revocation) = (settings.trust, settings.validation_revocation);
            // The cryptography loads the first time a signature is checked.
            let signal = options.signal.clone();
            this.while_wanted(
                signal.clone(),
                Promise::spawn(async {
                    import_module().await;
                    Ok(())
                }),
            )
            .await?;
            // Lookups need `trust`, and are asked only while this check
            // applies.
            let revocation = match (validation_revocation, &trust) {
                (Some(source), Some(trust)) => Some(Rc::new(CheckRevocation {
                    source,
                    trust: trust.clone(),
                    signal: signal.clone(),
                    cap: Rc::downgrade(&this.0),
                }) as Rc<dyn RevocationSource>),
                _ => None,
            };
            let run = ValidateOptions {
                trust,
                // By default each one is judged at the earliest trusted
                // timestamp over what it signed (upstream 7bd135d7f).
                validation_time: options.validation_time.clone(),
                revocation,
                until: Some(options.until.clone().unwrap_or_else(|| "working-copy".into())),
            };
            let judging = validate_signatures_of(doc, run);
            // `return whileWanted(...)`: the async function's promise adopts it.
            let verdicts = adopt(this.while_wanted(signal, judging)).await?;
            let document = verdicts.as_array().and_then(|list| document_verdict(list)).map(Rc::new);
            Ok(Some(Judgement { verdicts: Rc::new(verdicts), document_verdict: document }))
        })
    }

    /// `canPublish(until, judgedUnder)`: whether a check made under
    /// `judged_under` may update the session. A check of the opened file
    /// can answer its caller while edits are pending, but only the working
    /// copy can settle them. A download clears the dirty flag without
    /// replacing the opened file, so this also checks which bytes the
    /// current verdicts describe.
    fn can_publish(&self, until: Option<&str>, judged_under: u64) -> bool {
        if judged_under != self.0.input_version.get() {
            return false;
        }
        if until != Some("persisted") {
            return true;
        }
        let state = self.state();
        let describes_the_working_copy = |verdict: &Value| {
            verdict.get("modifications").and_then(|m| m.get("basis")).and_then(Value::as_str)
                == Some("working-copy")
        };
        !state.verdicts_pending
            && !state.validation_failed
            && !self.cx().document_rc().is_some_and(|document| document.has_unsaved_changes)
            && !state
                .verdicts
                .as_ref()
                .and_then(|verdicts| verdicts.as_array())
                .is_some_and(|verdicts| verdicts.iter().any(describes_the_working_copy))
    }

    /// `publish(judgement, judgedUnder)`: commit the verdicts and the
    /// document verdict, and fire `onValidated` unless a store subscriber
    /// changed the inputs or closed the document as they landed.
    fn publish(&self, judgement: &Judgement, judged_under: u64) {
        self.update_state(|s| {
            set_verdicts(s, Some(judgement.verdicts.clone()), judgement.document_verdict.clone())
        });
        if self.cx().is_open() && judged_under == self.0.input_version.get() {
            self.0.events.validated.emit(&SignatureValidatedEvent {
                verdicts: (*judgement.verdicts).clone(),
                document_verdict: judgement
                    .document_verdict
                    .as_ref()
                    .map_or(Value::Null, |document| (**document).clone()),
            });
        }
    }

    /// `check(options, commit)`: judge, and hand what the session learns
    /// to `commit`: the verdicts when the check is still current, or the
    /// failure when it is current and not a cancellation. Resolves with the
    /// verdicts either way; rejects `instance-closed` when the document
    /// closed during it.
    fn check(
        &self,
        options: SignatureValidateOptions,
        commit: impl FnOnce(Box<dyn FnOnce()>) + 'static,
    ) -> Promise<Rc<Value>> {
        let this = self.clone();
        let judged_under = self.0.input_version.get();
        self.0.checks_running.set(self.0.checks_running.get() + 1);
        let until = options.until.clone();
        Promise::spawn(async move {
            let judged = async {
                let Some(judgement) = this.judge(options).await? else {
                    return Ok(None);
                };
                if !this.cx().is_open() {
                    return Err(plugin_error(
                        code::INSTANCE_CLOSED,
                        "signature",
                        "the document closed during validate()",
                        None,
                        None,
                    ));
                }
                Ok(Some(judgement))
            }
            .await;
            let outcome = match judged {
                Ok(None) => Ok(Rc::new(Value::Array(Vec::new()))),
                Ok(Some(judgement)) => {
                    let verdicts = judgement.verdicts.clone();
                    if this.can_publish(until.as_deref(), judged_under) {
                        let publishing = this.clone();
                        commit(Box::new(move || publishing.publish(&judgement, judged_under)));
                    }
                    Ok(verdicts)
                }
                Err(error) => {
                    if !cancelled(&error)
                        && this.cx().is_open()
                        && this.can_publish(until.as_deref(), judged_under)
                    {
                        let failing = this.clone();
                        commit(Box::new(move || failing.update_state(mark_validation_failed)));
                    }
                    Err(error)
                }
            };
            this.0.checks_running.set(this.0.checks_running.get() - 1);
            outcome
        })
    }

    /// `validate(options)`: judge every signature, the working copy unless
    /// `until` says `persisted`; `[]` without the engine's signatures
    /// service. Publishes the verdicts while the check is current; rejects
    /// `instance-closed` when the document closed during it.
    pub(crate) fn validate_raw(&self, options: SignatureValidateOptions) -> Promise<Rc<Value>> {
        self.check(options, |effect| effect())
    }

    fn cancel_scheduled(&self) {
        if let Some(cancel) = self.0.cancel_revalidate.borrow_mut().take() {
            cancel.call();
        }
    }

    /// One of the plugin's own judgements, on the newest-wins lane
    /// `validation`.
    fn validate_in_background(&self) {
        let this = self.clone();
        let running = self.cx().latest("validation").run(
            move |run| {
                let options = SignatureValidateOptions {
                    signal: Some(run.signal.clone()),
                    ..Default::default()
                };
                this.check(options, move |effect| {
                    run.commit(effect);
                })
            },
            None,
        );
        crate::promise::catch(running, |error| {
            if cancelled(&error) {
                return;
            }
            crate::console::error("[signature] validation failed:", &error);
        });
    }

    /// `invalidate()`: the verdicts no longer apply. Cancels the scheduled
    /// and the running background check and marks the verdicts pending.
    /// False when the document is closed, or when a listener closed it or
    /// started a replacement while the state changed.
    fn invalidate(&self) -> bool {
        if !self.cx().is_open() {
            return false;
        }
        let version = self.0.input_version.get() + 1;
        self.0.input_version.set(version);
        self.cancel_scheduled();
        self.cx().latest("validation").cancel(None);
        self.update_state(mark_verdicts_pending);
        self.cx().is_open() && version == self.0.input_version.get()
    }

    /// `validateNow()`: judge now; a scheduled re-judgement is superseded.
    pub(crate) fn validate_now(&self) {
        self.cancel_scheduled();
        self.validate_in_background();
    }

    /// `revalidateSoon()`: invalidate at the edit itself, before waiting for
    /// a pause to check again.
    pub(crate) fn revalidate_soon(&self) {
        if !self.invalidate() {
            return;
        }
        let weak = Rc::downgrade(&self.0);
        let cancel = self.cx().clock().after(REVALIDATE_DELAY_MS, move || {
            let Some(core) = weak.upgrade() else { return };
            let this = SignatureCapability(core);
            this.0.cancel_revalidate.borrow_mut().take();
            this.validate_in_background();
        });
        *self.0.cancel_revalidate.borrow_mut() = Some(cancel);
    }

    /// `connect()`: a change of trust or validation source replaces a
    /// running check, a previous verdict or a failed first check.
    pub(crate) fn connect_validation(&self) -> Result<(), Error> {
        let weak = Rc::downgrade(&self.0);
        let unsubscribe: Unsubscribe = self.on_settings_changed_json(move |_, changed| {
            if !changed.iter().any(|key| key == "trust" || key == "validationRevocation") {
                return Ok(());
            }
            let Some(core) = weak.upgrade() else { return Ok(()) };
            let this = SignatureCapability(core);
            let state = this.state();
            if state.verdicts.is_none()
                && !state.validation_failed
                && !state.verdicts_pending
                && this.0.checks_running.get() == 0
            {
                return Ok(());
            }
            if this.invalidate() {
                this.validate_in_background();
            }
            Ok(())
        });
        self.cx().listen(unsubscribe);
        Ok(())
    }
}
