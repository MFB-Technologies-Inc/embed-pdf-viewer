//! `sync/signatures.ts`: the signature facts, mirrored from the engine:
//! every signature field with its signed state, the protection in force, and
//! the parked two-phase signing. They change only by loads and by confirmed
//! document events, whoever caused them, and this is the one place the fact
//! events fire (`onSigned`, `onProtectionChanged`). The judgement reacts
//! here too: a load re-judges at once when anything is signed; a changed
//! snapshot and every edit of the working copy re-judge once the edits
//! pause.
//!
//! A signing moves the document to new bytes, and `document.versioned` has
//! every mirror read again. The fold here applies the sealed field's facts
//! at once; the revisions, a document timestamp's new field and the locks on
//! the form's fields come with that read. A call that signs waits for it
//! (`when_version_read`), including a read that ends in error.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use epdf_kernel::engine::{
    Answer, CallFacts, DocumentHandle, DocumentSecurity, EngineCall, ObjectNumbersLost,
};
use epdf_kernel::error::{code, plugin_error};
use epdf_kernel::mirror::{Fold, Loaded, Mirror, MirrorSpec};
use epdf_kernel::rt::Promise;
use epdf_kernel::signal::AbortSignal;
use epdf_kernel::{Error, Unsubscribe};
use serde_json::{Value, json};

use crate::contract::{SignatureProtectionChangedEvent, SignatureSignedEvent};
use crate::controller::SignatureCapability;
use crate::model::{
    complete_result_of, empty_signature_record, fold_signature_event, has_signed_field, pending_of,
    snapshot_of,
};

/// Edits of the working copy: what a save would write changed, so a
/// verdict may have too.
const WORKING_COPY_EDITS: [&str; 6] = [
    "annotations.created",
    "annotations.updated",
    "annotations.deleted",
    "annotations.reordered",
    "forms.valueSet",
    "forms.updated",
];

/// Changes to what the file holds about its signatures: a verdict's
/// `longTerm` may have changed.
const VALIDATION_DATA_ADDED: &str = "signatures.validationInfoAdded";

/// `JSON.stringify(left) === JSON.stringify(right)`.
fn same_protection(left: &Value, right: &Value) -> bool {
    serde_json::to_string(left).ok() == serde_json::to_string(right).ok()
}

/// `record.snapshot?.protection ?? null`.
fn protection_of(record: &Value) -> Value {
    snapshot_of(record)
        .and_then(|s| s.get("protection"))
        .filter(|p| !p.is_null() && !epdf_kernel::is_undefined(p))
        .cloned()
        .unwrap_or(Value::Null)
}

/// `forSigning(signal)`'s document: the one signing uses. The caller's
/// signal is checked right before the seal: a signal that fired by then
/// leaves nothing signed (the signing gives the prepared candidate up), and
/// after it the seal is done. A second completion of a signing that is being
/// completed is refused. A completion the instance's close overtakes
/// resolves the result its `signatures.completed` event confirmed, when one
/// came. Every other call goes through as it is.
struct ForSigning {
    doc: Rc<dyn DocumentHandle>,
    signal: Option<AbortSignal>,
    completing: Rc<RefCell<HashMap<String, Option<Value>>>>,
}

impl ForSigning {
    /// `signatures.complete(input)`: `send` makes the engine call.
    fn complete(
        &self,
        args: &[Value],
        send: impl FnOnce() -> EngineCall<Value>,
    ) -> EngineCall<Value> {
        if let Some(signal) = self.signal.as_ref().filter(|s| s.aborted()) {
            return Promise::rejected(crate::write::sign::cancelled(signal));
        }
        let signing_id = crate::js::template(args.first().and_then(|input| input.get("signingId")));
        if self.completing.borrow().contains_key(&signing_id) {
            return Promise::rejected(plugin_error(
                code::CONFLICT,
                "signature",
                "this signing is being completed",
                None,
                None,
            ));
        }
        self.completing.borrow_mut().insert(signing_id.clone(), None);
        let completing = self.completing.clone();
        let sent = send();
        Promise::spawn(async move {
            let outcome = match sent.await {
                Ok(result) => Ok(result),
                Err(error) => {
                    let confirmed = completing.borrow().get(&signing_id).cloned().flatten();
                    match confirmed {
                        Some(confirmed) if error.is_plugin_error(Some(code::INSTANCE_CLOSED)) => {
                            Ok(confirmed)
                        }
                        _ => Err(error),
                    }
                }
            };
            completing.borrow_mut().remove(&signing_id);
            outcome
        })
    }

    /// A completion asked for as an `Answer`: the signal is checked, as for
    /// [`complete`](Self::complete); nothing in the plugin asks for one.
    fn refused(&self, path: &str) -> Option<Error> {
        let signal = self.signal.as_ref().filter(|s| s.aborted())?;
        (path == "signatures.complete").then(|| crate::write::sign::cancelled(signal))
    }
}

impl DocumentHandle for ForSigning {
    fn is_local(&self) -> bool {
        self.doc.is_local()
    }
    fn held_object_numbers(&self) -> usize {
        self.doc.held_object_numbers()
    }
    fn take_object_number(&self) -> Result<Option<u32>, Error> {
        self.doc.take_object_number()
    }
    fn reserve_object_numbers(&self, count: u32) -> EngineCall<()> {
        self.doc.reserve_object_numbers(count)
    }
    fn id(&self) -> String {
        self.doc.id()
    }
    fn capabilities(&self) -> Value {
        self.doc.capabilities()
    }
    fn security(&self) -> Rc<dyn DocumentSecurity> {
        self.doc.security()
    }
    fn has(&self, member: &str) -> bool {
        self.doc.has(member)
    }
    fn call(&self, path: &str, pon: Option<u32>, args: Vec<Value>) -> EngineCall<Value> {
        if path != "signatures.complete" {
            return self.doc.call(path, pon, args);
        }
        let doc = self.doc.clone();
        let sent = args.clone();
        self.complete(&args, move || doc.call("signatures.complete", pon, sent))
    }
    fn call_with(
        &self,
        facts: &CallFacts,
        path: &str,
        pon: Option<u32>,
        args: Vec<Value>,
    ) -> EngineCall<Value> {
        if path != "signatures.complete" {
            return self.doc.call_with(facts, path, pon, args);
        }
        let doc = self.doc.clone();
        let sent = args.clone();
        self.complete(&args, move || doc.call_with(facts, "signatures.complete", pon, sent))
    }
    fn call_answer(&self, path: &str, pon: Option<u32>, args: Vec<Value>) -> EngineCall<Answer> {
        match self.refused(path) {
            Some(error) => Promise::rejected(error),
            None => self.doc.call_answer(path, pon, args),
        }
    }
    fn call_answer_with(
        &self,
        facts: &CallFacts,
        path: &str,
        pon: Option<u32>,
        args: Vec<Value>,
    ) -> EngineCall<Answer> {
        match self.refused(path) {
            Some(error) => Promise::rejected(error),
            None => self.doc.call_answer_with(facts, path, pon, args),
        }
    }
    fn page_index(&self, pon: u32) -> Result<u32, Error> {
        self.doc.page_index(pon)
    }
    fn subscribe(&self, listener: Rc<dyn Fn(&Value)>) -> Unsubscribe {
        self.doc.subscribe(listener)
    }
    fn on_lost_object_numbers(&self, listener: Rc<dyn Fn(&ObjectNumbersLost)>) -> Unsubscribe {
        self.doc.on_lost_object_numbers(listener)
    }
    fn last_server_sequence(&self) -> Option<String> {
        self.doc.last_server_sequence()
    }
    fn set_working_set(&self, view: &str, pages: Value) {
        self.doc.set_working_set(view, pages)
    }
}

impl SignatureCapability {
    /// `createSignaturesMirror(ctx, services, validation)`.
    pub(crate) fn create_signatures_mirror(&self) -> Result<Mirror, Error> {
        // The engine's snapshot says nothing about a parked signing: a load
        // keeps the one the events announced, unless the engine disowned it.
        let loading = Rc::downgrade(&self.0);
        let load: epdf_kernel::mirror::Load = Rc::new(move |doc, _signal| {
            let core = loading.clone();
            let call = doc
                .filter(|d| d.has("signatures"))
                .map(|d| d.call("signatures.list", None, vec![]));
            Promise::spawn(async move {
                let snapshot = match call {
                    Some(call) => call.await?,
                    None => Value::Null,
                };
                let pending = core.upgrade().and_then(|core| {
                    let this = SignatureCapability(core);
                    let record = this.mirror().get();
                    let pending = pending_of(&record)?.clone();
                    let id = crate::js::template(pending.get("signingId"));
                    (!this.0.disowned.borrow().contains(&id)).then_some(pending)
                });
                Ok(Loaded {
                    value: json!({ "snapshot": snapshot, "pending": pending.unwrap_or(Value::Null) }),
                    cursor: None,
                })
            })
        });
        let fold: Rc<dyn Fn(Rc<Value>, &Value) -> Result<Fold, Error>> =
            Rc::new(|record, event| Ok(fold_signature_event(&record, event)));
        let mut spec = MirrorSpec::new("signatures", empty_signature_record(), load, fold);

        let changing = Rc::downgrade(&self.0);
        spec.changed = Some(Rc::new(move |change| {
            let Some(core) = changing.upgrade() else { return Ok(()) };
            let this = SignatureCapability(core);
            if let Some(event) = change.event.as_ref().filter(|event| {
                event.get("type").and_then(Value::as_str) == Some("signatures.completed")
                    && event.pointer("/origin/kind").and_then(Value::as_str) == Some("local")
            }) {
                let signing_id = crate::js::template(event.get("signingId"));
                let mut completing = this.0.completing.borrow_mut();
                if let Some(confirmed) = completing.get_mut(&signing_id) {
                    *confirmed = Some(complete_result_of(event));
                }
            }
            let protection = protection_of(&change.next);
            if crate::js::truthy(&protection)
                && !same_protection(&protection_of(&change.previous), &protection)
            {
                this.0
                    .events
                    .protection_changed
                    .emit(&SignatureProtectionChangedEvent { protection });
            }
            let event = change.event.as_ref();
            let completed = event.is_some_and(|e| {
                e.get("type").and_then(Value::as_str) == Some("signatures.completed")
            });
            if let (true, Some(event)) = (completed, event) {
                this.0.events.signed.emit(&SignatureSignedEvent {
                    field: event
                        .get("signature")
                        .and_then(|s| s.get("field"))
                        .cloned()
                        .unwrap_or_else(epdf_kernel::undefined),
                    result: complete_result_of(event),
                    origin: event.get("origin").cloned().unwrap_or_else(epdf_kernel::undefined),
                });
            }
            if !this.cx().is_open() || !has_signed_field(snapshot_of(&change.next)) {
                return Ok(());
            }
            if change.cause == "load" {
                this.validate_now();
            } else if completed && snapshot_of(&change.previous).is_some() {
                // `previous.snapshot !== next.snapshot`: only a completion
                // over a loaded snapshot makes a new one; a parked or
                // cancelled signing keeps it.
                this.revalidate_soon();
            }
            Ok(())
        }));
        self.cx().mirror(spec)
    }

    /// `forSigning(signal)`: the document as signing sees it
    /// ([`ForSigning`]); `unsupported` without the signatures service.
    pub(crate) fn for_signing(
        &self,
        signal: Option<&AbortSignal>,
    ) -> Result<Rc<dyn DocumentHandle>, Error> {
        let doc = self.require_signatures()?;
        Ok(Rc::new(ForSigning {
            doc,
            signal: signal.cloned(),
            completing: self.0.completing.clone(),
        }))
    }

    /// `whenVersionRead(signal)`: resolves once the signatures and the
    /// form's fields have read the version a signing made. It starts no
    /// read: the engine published `document.versioned` before it answered
    /// the signing, and both mirrors are reading by then. With nothing being
    /// read it resolves at once. The signing is in the document, so this
    /// never rejects: the caller's cancel and the document's close end the
    /// wait, as does a failed read.
    pub(crate) fn when_version_read(&self, signal: Option<AbortSignal>) -> Promise<()> {
        if !self.cx().is_open() {
            return Promise::resolved(());
        }
        let (signatures, form) = (self.mirror().settled(), self.form().when_synced());
        let read = Promise::spawn(async move {
            let (signatures, form) = (signatures.await, form.await);
            signatures.and(form)
        });
        let waiting = self.cancellable(signal, self.cx().while_open(read));
        Promise::spawn(async move {
            let _ = waiting.await;
            Ok(())
        })
    }

    /// `disown(signingId)`: the engine does not know this parked signing (its
    /// cancel answered `unknown`), so no event will ever clear it: reload
    /// without it.
    pub(crate) fn disown(&self, signing_id: &str) -> Promise<()> {
        self.0.disowned.borrow_mut().insert(signing_id.to_string());
        self.mirror().refresh()
    }

    /// `connect()`: every edit of the working copy, and validation data
    /// added by anyone, re-judges once the edits pause, when anything is
    /// signed.
    pub(crate) fn connect_signatures(&self) -> Result<(), Error> {
        let doc = self.cx().doc()?;
        let weak = Rc::downgrade(&self.0);
        let unsubscribe: Unsubscribe = doc.subscribe(Rc::new(move |event: &Value| {
            let Some(core) = weak.upgrade() else { return };
            let this = SignatureCapability(core);
            let kind = event.get("type").and_then(Value::as_str).unwrap_or_default();
            let judged_again = WORKING_COPY_EDITS.contains(&kind) || kind == VALIDATION_DATA_ADDED;
            if judged_again && has_signed_field(snapshot_of(&this.mirror().get())) {
                this.revalidate_soon();
            }
        }));
        self.cx().listen(unsubscribe);
        Ok(())
    }
}
