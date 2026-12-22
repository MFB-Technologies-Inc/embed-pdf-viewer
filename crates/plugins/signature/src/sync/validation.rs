//! `sync/validation.ts`: judging the signatures. The viewer judges the
//! working copy by default (unsaved edits count), so the verdict is the one
//! the file a save produces will get. Verdicts are session state: a
//! judgement publishes its own, and `onValidated` fires where it does.
//! Re-judging after an edit waits for a pause: a pen stroke is many events,
//! one analysis.
//!
//! The document's close ends a judgement at once, whatever it waits for,
//! and it publishes nothing; one that published as the document closed
//! fires no `onValidated`. The plugin's own judgements (after a load or an
//! edit) run on a newest-wins lane: starting one cancels the one before,
//! whose verdicts would be out of date. The ones a caller asks for are the
//! caller's: they run side by side, only the caller's signal or the close
//! ends them, and each publishes its own verdicts.

use std::rc::Rc;

use epdf_kernel::engine::DocumentHandle;
use epdf_kernel::error::{code, plugin_error};
use epdf_kernel::rt::{self, Promise};
use epdf_kernel::signal::AbortSignal;
use epdf_signature_core::{ValidateOptions, validate_signatures};
use serde_json::Value;

use crate::contract::{SignatureValidateOptions, SignatureValidatedEvent};
use crate::controller::SignatureCapability;
use crate::model::set_verdicts;
use crate::promise::adopt;

const REVALIDATE_DELAY_MS: f64 = 300.0;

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

    /// `judge(options)`: the verdicts, or `None` when the engine can't judge
    /// signatures. Publishes nothing.
    fn judge(&self, options: SignatureValidateOptions) -> Promise<Option<Rc<Value>>> {
        let this = self.clone();
        Promise::spawn(async move {
            let doc = this.cx().doc()?;
            if !doc.has("signatures") {
                return Ok(None);
            }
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
            let run = ValidateOptions {
                trust: this.settings().trust,
                // By default each one is judged at the earliest trusted
                // timestamp over what it signed (upstream 7bd135d7f).
                validation_time: options.validation_time.clone(),
                revocation: None,
                until: Some(options.until.clone().unwrap_or_else(|| "working-copy".into())),
            };
            let judging = validate_signatures_of(doc, run);
            // `return whileWanted(...)`: the async function's promise adopts it.
            let verdicts = adopt(this.while_wanted(signal, judging)).await?;
            Ok(Some(Rc::new(verdicts)))
        })
    }

    /// `publish(verdicts)`: commit them and fire `onValidated`, unless a
    /// store subscriber closed the document as they landed.
    fn publish(&self, verdicts: &Rc<Value>) {
        self.update_state(|s| set_verdicts(s, Some(verdicts.clone()), None));
        if self.cx().is_open() {
            self.0.events.validated.emit(&SignatureValidatedEvent {
                verdicts: (**verdicts).clone(),
                document_verdict: Value::Null,
            });
        }
    }

    /// `validate(options)`: judge every signature, the working copy unless
    /// `until` says `persisted`; `[]` without the engine's signatures
    /// service. Publishes the verdicts; rejects `instance-closed` when the
    /// document closed during it.
    pub(crate) fn validate_raw(&self, options: SignatureValidateOptions) -> Promise<Rc<Value>> {
        let this = self.clone();
        Promise::spawn(async move {
            let Some(verdicts) = this.judge(options).await? else {
                return Ok(Rc::new(Value::Array(Vec::new())));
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
            this.publish(&verdicts);
            Ok(verdicts)
        })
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
                Promise::spawn(async move {
                    let options = SignatureValidateOptions {
                        signal: Some(run.signal.clone()),
                        ..Default::default()
                    };
                    if let Some(verdicts) = this.judge(options).await? {
                        run.commit(|| this.publish(&verdicts));
                    }
                    Ok(())
                })
            },
            None,
        );
        crate::promise::catch(running, |error| {
            // A newer judgement took over, or the document closed: neither
            // is a failure.
            if error.is_plugin_error(Some(code::OPERATION_CANCELLED))
                || error.is_plugin_error(Some(code::INSTANCE_CLOSED))
            {
                return;
            }
            crate::console::error("[signature] validation failed:", &error);
        });
    }

    /// `validateNow()`: judge now; a scheduled re-judgement is superseded.
    pub(crate) fn validate_now(&self) {
        self.cancel_scheduled();
        self.validate_in_background();
    }

    /// `revalidateSoon()`: judge once the edits pause.
    pub(crate) fn revalidate_soon(&self) {
        self.cancel_scheduled();
        let weak = Rc::downgrade(&self.0);
        let cancel = self.cx().clock().after(REVALIDATE_DELAY_MS, move || {
            let Some(core) = weak.upgrade() else { return };
            let this = SignatureCapability(core);
            this.0.cancel_revalidate.borrow_mut().take();
            this.validate_in_background();
        });
        *self.0.cancel_revalidate.borrow_mut() = Some(cancel);
    }
}
