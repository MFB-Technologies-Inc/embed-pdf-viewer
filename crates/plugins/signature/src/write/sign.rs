//! `write/sign.ts`: the act of sealing. One-shot: `sign` (prepare, the key,
//! complete, through `epdf-signature-core`). Two-phase: `prepareSignature`
//! parks the signing and hands out the digest; `completeSignature` seals it
//! with a detached CMS; `cancelPending` cancels. The parked signing, the
//! sealed field's facts and `onSigned` come from the confirmed events the
//! engine publishes for each step (`sync/signatures.rs`), for every session
//! alike. A seal is followed by its validation data when the settings ask
//! for it (`write/validation_info.rs`).

use std::rc::Rc;

use epdf_kernel::bytes::Bytes;
use epdf_kernel::engine::{
    Answer, CallFacts, DocumentHandle, DocumentSecurity, EngineCall, ObjectNumbersLost,
};
use epdf_kernel::error::{code, plugin_error};
use epdf_kernel::rt::{self, Promise};
use epdf_kernel::signal::AbortSignal;
use epdf_kernel::{Error, Unsubscribe};
use epdf_signature_core::signers::certificate_common_name;
use epdf_signature_core::{
    AfterPrepare, SignerPort, TimestampOptions, complete_signature, sign_after_prepare,
};
use serde_json::{Map, Value, json};

use crate::contract::{Mark, OperationOptions, PrepareSignatureInput, SignFieldInput};
use crate::controller::SignatureCapability;
use crate::js::truthy;
use crate::promise::adopt;
use crate::services::errors::verb;
use crate::sync::validation::import_module;

/// The steps `seal()` runs around the engine's prepare.
#[derive(Default)]
pub(crate) struct SealSteps {
    /// Runs with the key and the mark in hand, right before the prepare.
    pub before_prepare: Option<Box<dyn FnOnce() -> Promise<()>>>,
    /// Runs once the engine has prepared, before the key signs; a rejection
    /// cancels the signing.
    pub after_prepare: Option<Rc<dyn Fn() -> Promise<()>>>,
}

/// `cancelled(signal)`: `operation-cancelled`, the signal's reason as the
/// cause.
pub(crate) fn cancelled(signal: &AbortSignal) -> Error {
    plugin_error(
        code::OPERATION_CANCELLED,
        "signature",
        "signing cancelled",
        signal.reason_value(),
        None,
    )
}

/// `sealUnlessCancelled(signal)`'s document: the caller's signal checked
/// right before the seal. A signal that fired by then leaves nothing signed
/// (the signing gives the prepared candidate up); after it the seal is
/// done. Every other call goes through as it is.
struct SealUnlessCancelled {
    doc: Rc<dyn DocumentHandle>,
    signal: AbortSignal,
}

impl DocumentHandle for SealUnlessCancelled {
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
        if path == "signatures.complete" && self.signal.aborted() {
            return Promise::rejected(cancelled(&self.signal));
        }
        self.doc.call(path, pon, args)
    }
    fn call_with(
        &self,
        facts: &CallFacts,
        path: &str,
        pon: Option<u32>,
        args: Vec<Value>,
    ) -> EngineCall<Value> {
        if path == "signatures.complete" && self.signal.aborted() {
            return Promise::rejected(cancelled(&self.signal));
        }
        self.doc.call_with(facts, path, pon, args)
    }
    fn call_answer(&self, path: &str, pon: Option<u32>, args: Vec<Value>) -> EngineCall<Answer> {
        if path == "signatures.complete" && self.signal.aborted() {
            return Promise::rejected(cancelled(&self.signal));
        }
        self.doc.call_answer(path, pon, args)
    }
    fn call_answer_with(
        &self,
        facts: &CallFacts,
        path: &str,
        pon: Option<u32>,
        args: Vec<Value>,
    ) -> EngineCall<Answer> {
        if path == "signatures.complete" && self.signal.aborted() {
            return Promise::rejected(cancelled(&self.signal));
        }
        self.doc.call_answer_with(facts, path, pon, args)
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

/// The room a signature needs when it will carry a timestamp token.
const TIMESTAMPED_CONTENTS_SIZE: f64 = 16384.0;

/// The appearance the engine draws into the widget: the mark's bytes as
/// they are, a PNG, a JPEG or a one-page PDF (fcb69611f).
fn appearance_json(bytes: Option<Vec<u8>>) -> Value {
    bytes.map_or(Value::Null, |bytes| Bytes(bytes).to_json())
}

impl SignatureCapability {
    /// The document as one-shot signing sees it.
    fn seal_unless_cancelled(
        &self,
        signal: Option<&AbortSignal>,
    ) -> Result<Rc<dyn DocumentHandle>, Error> {
        let doc = self.require_signatures()?;
        Ok(match signal {
            None => doc,
            Some(signal) => Rc::new(SealUnlessCancelled { doc, signal: signal.clone() }),
        })
    }

    /// `assertMaySign(input, operation)`: refused before anything starts:
    /// signing the field (`doc.sign`, or `fields:sign` for its group), and
    /// `doc.sign.certify` for a certification.
    pub(crate) fn assert_may_sign(
        &self,
        field: &Value,
        certify: Option<&Value>,
        operation: &str,
    ) -> Result<(), Error> {
        self.assert_allowed_field("sign", field, operation)?;
        if certify.is_some_and(truthy) {
            self.cx().assert_allowed("doc.sign.certify", operation)?;
        }
        Ok(())
    }

    /// `appearanceOf(input)`: an `async` function. The explicit appearance,
    /// else the mark's bytes, else `null`.
    fn appearance_of(
        &self,
        mark: Option<&Mark>,
        appearance: Option<&Value>,
    ) -> Promise<Option<Vec<u8>>> {
        let pending = match (appearance.filter(|a| truthy(a)), mark) {
            (Some(appearance), _) => Some(self.bytes_of(appearance)),
            (None, Some(mark)) => Some(self.mark_bytes(mark)),
            (None, None) => None,
        };
        Promise::spawn(async move {
            match pending {
                Some(bytes) => Ok(Some(adopt(bytes).await?)),
                None => Ok(None),
            }
        })
    }

    /// `writeTyping()`: write what the person is still typing, and send
    /// every change that is held back. Resolves the fields whose typed text
    /// the form's own rules refused, which kept the value they had: text
    /// refused now, and text refused when its box was left and not dealt
    /// with since.
    pub(crate) fn write_typing(&self) -> Promise<Vec<Value>> {
        if let Ok(changes) = self.cx().changes() {
            changes.send_holds();
        }
        let written = self.form().commit_draft_texts();
        Promise::spawn(async move {
            let written = written.await?;
            Ok(written
                .as_array()
                .map(Vec::as_slice)
                .unwrap_or_default()
                .iter()
                .filter(|write| write.get("status").and_then(Value::as_str) == Some("rejected"))
                .map(|write| write.get("field").cloned().unwrap_or(Value::Null))
                .collect())
        })
    }

    /// `requireTypingWritten()`: [`write_typing`](Self::write_typing) for a
    /// signing that has no way to say the form is incomplete: typed text the
    /// form refuses rejects it, before anything is prepared.
    fn require_typing_written(&self) -> Promise<()> {
        let refused = self.write_typing();
        Promise::spawn(async move {
            let refused = refused.await?;
            if refused.is_empty() {
                return Ok(());
            }
            let names: Vec<String> = refused
                .iter()
                .map(|field| format!("'{}'", crate::js::template(field.get("name"))))
                .collect();
            let refs: Vec<Value> = refused
                .iter()
                .map(|field| field.get("ref").cloned().unwrap_or_else(epdf_kernel::undefined))
                .collect();
            Err(plugin_error(
                code::INVALID_INPUT,
                "signature",
                format!(
                    "the form refuses what is typed in {}; nothing is signed",
                    names.join(", ")
                ),
                None,
                Some(json!({ "fields": refs })),
            ))
        })
    }

    /// `seal(input, options, steps)`: one-shot signing, without the busy
    /// bracket and the permission check: `sign()` and `finish()` both seal
    /// through it, each after its own refusals. `before_prepare` runs with
    /// the key and the mark in hand, so nothing waits between it and the
    /// engine's prepare. `after_prepare` runs once the engine has prepared
    /// the signing and refuses every change, before the key signs: what
    /// rejects there cancels the signing and comes out of `seal()` as it is.
    /// A signal that fires while the key or the mark is waited for rejects
    /// at once; nothing is written after it, and the key isn't used.
    pub(crate) fn seal(
        &self,
        input: SignFieldInput,
        options: OperationOptions,
        steps: SealSteps,
    ) -> Promise<Value> {
        let this = self.clone();
        Promise::spawn(async move {
            let signal = options.signal.clone();
            let doc = this.seal_unless_cancelled(signal.as_ref())?;
            // The cryptography loads the first time someone signs.
            let import = Promise::spawn(async {
                import_module().await;
                Ok(())
            });
            this.cancellable(signal.clone(), import).await?;
            let key = this
                .cancellable(signal.clone(), this.resolve_key(input.signing_key.clone()))
                .await?;
            // The certificate's subject is the default /Name; the caller's
            // facts win.
            let subject = match &key {
                SignerPort::Raw(raw) => match raw.certificate_chain.first() {
                    Some(first) => certificate_common_name(first)?,
                    None => None,
                },
                SignerPort::Cms(_) => None,
            };
            let mut signer = Map::new();
            if let Some(subject) = subject.filter(|s| !s.is_empty()) {
                signer.insert("name".into(), json!(subject));
            }
            if let Some(Value::Object(given)) = &input.signer {
                for (k, v) in given {
                    signer.insert(k.clone(), v.clone());
                }
            }
            // The appearance is the mark: the engine draws it into the
            // widget. With none, the engine draws nothing, and the widget
            // keeps the appearance it has.
            let appearance = this
                .cancellable(
                    signal.clone(),
                    this.appearance_of(input.mark.as_ref(), input.appearance.as_ref()),
                )
                .await?;
            let timestamp_authority =
                this.resolve_timestamp_authority(input.timestamp_authority.clone());
            if let Some(before) = steps.before_prepare {
                before().await?;
            }
            // With a signal, a look at it once the engine has prepared: a
            // signing cancelled while it was prepared is given up there,
            // before the key signs.
            let after_prepare: Option<AfterPrepare> =
                if signal.is_some() || steps.after_prepare.is_some() {
                    let (signal, step) = (signal.clone(), steps.after_prepare.clone());
                    Some(Rc::new(move |_prepared: Value| {
                        let (signal, step) = (signal.clone(), step.clone());
                        Promise::spawn(async move {
                            if let Some(signal) = signal.as_ref().filter(|s| s.aborted()) {
                                return Err(cancelled(signal));
                            }
                            if let Some(step) = step {
                                step().await?;
                            }
                            Ok(())
                        })
                    }))
                } else {
                    None
                };
            let mut request = Map::new();
            request.insert("field".into(), input.field.clone());
            request.insert("signer".into(), Value::Object(signer));
            if let Some(certify) = &input.certify {
                request.insert("certify".into(), certify.clone());
            }
            if let Some(lock) = &input.lock {
                request.insert("lock".into(), lock.clone());
            }
            if appearance.is_some() {
                request.insert("appearance".into(), appearance_json(appearance));
            }
            // Left out, `sign()` of `epdf-signature-core` works it out from
            // the key and the authority.
            if let Some(room) =
                input.contents_size_bytes.as_ref().filter(|v| !epdf_kernel::is_undefined(v))
            {
                request.insert("contentsSizeBytes".into(), room.clone());
            }
            let timestamp = match timestamp_authority {
                Some(authority) => TimestampOptions {
                    timestamp_authority: Some(authority),
                    timestamp_trust: this.timestamp_trust(),
                },
                None => TimestampOptions::default(),
            };
            let result =
                rt::returned(sign_after_prepare(doc, request, key, timestamp, after_prepare))
                    .await?;
            this.clear_if_target(&input.field);
            Ok(this.after_seal(result, signal).await)
        })
    }

    /// `sign(input, options)`, unwrapped: the placement rule calls it as it
    /// is.
    pub(crate) fn sign_raw(
        &self,
        input: SignFieldInput,
        options: OperationOptions,
    ) -> Promise<Value> {
        let this = self.clone();
        Promise::spawn(async move {
            this.assert_may_sign(&input.field, input.certify.as_ref(), "signature.sign")?;
            if let Some(signal) = options.signal.as_ref().filter(|s| s.aborted()) {
                return Err(cancelled(signal));
            }
            let busy = this.clone();
            let typing = this.clone();
            let steps = SealSteps {
                before_prepare: Some(Box::new(move || typing.require_typing_written())),
                after_prepare: None,
            };
            adopt(this.with_busy(move || busy.seal(input, options, steps))).await
        })
    }

    /// `sign(input, options)`: sign a field. The mark becomes what it
    /// shows, the key seals the document, and the signed document is a new
    /// version. With a timestamp authority the signature carries its
    /// timestamp, or nothing is signed. A signal that fires before the seal
    /// leaves nothing signed. Resolves `SignFieldResult`: the engine's
    /// `SignatureCompleteResult` with `validationInfo` and
    /// `validationInfoError`, the validation data the `revocation` setting
    /// adds right after the seal (a failure there can't undo the signature).
    pub fn sign(&self, input: SignFieldInput, options: OperationOptions) -> Promise<Value> {
        verb(self.sign_raw(input, options))
    }

    /// `prepareSignature(input, options)`: signing in two steps, the first.
    /// Resolves the digest for your key to sign, and keeps the document from
    /// changing until `completeSignature()` or `cancelPending()`.
    pub fn prepare_signature(
        &self,
        input: PrepareSignatureInput,
        options: OperationOptions,
    ) -> Promise<Value> {
        let this = self.clone();
        verb(Promise::spawn(async move {
            this.assert_may_sign(
                &input.field,
                input.certify.as_ref(),
                "signature.prepareSignature",
            )?;
            let signal = options.signal.clone();
            if let Some(signal) = signal.as_ref().filter(|s| s.aborted()) {
                return Err(cancelled(signal));
            }
            let busy = this.clone();
            adopt(this.with_busy(move || {
                Promise::spawn(async move {
                    let doc = busy.require_signatures()?;
                    // The mark's bytes may take their time: cancelled
                    // meanwhile, nothing is written.
                    let appearance = busy
                        .cancellable(
                            signal.clone(),
                            busy.appearance_of(input.mark.as_ref(), input.appearance.as_ref()),
                        )
                        .await?;
                    let timestamp_authority =
                        busy.resolve_timestamp_authority(input.timestamp_authority.clone());
                    // The token has to fit the room reserved now: the
                    // completion can't make more.
                    let contents_size_bytes = input
                        .contents_size_bytes
                        .clone()
                        .filter(|v| !v.is_null() && !epdf_kernel::is_undefined(v))
                        .or_else(|| {
                            timestamp_authority.as_ref().map(|_| json!(TIMESTAMPED_CONTENTS_SIZE))
                        });
                    busy.require_typing_written().await?;
                    let mut request = Map::new();
                    request.insert("field".into(), input.field.clone());
                    for (key, value) in [
                        ("signer", &input.signer),
                        ("certify", &input.certify),
                        ("lock", &input.lock),
                        ("subFilter", &input.sub_filter),
                        ("digest", &input.digest),
                    ] {
                        if let Some(value) = value {
                            request.insert(key.into(), value.clone());
                        }
                    }
                    if appearance.is_some() {
                        request.insert("appearance".into(), appearance_json(appearance));
                    }
                    if let Some(room) = contents_size_bytes {
                        request.insert("contentsSizeBytes".into(), room);
                    }
                    let pending =
                        doc.call("signatures.prepare", None, vec![Value::Object(request)]);
                    let result = busy.cancellable(signal, pending).await?;
                    let signing_id = crate::js::template(result.get("signingId"));
                    busy.0
                        .prepared
                        .borrow_mut()
                        .insert(signing_id, (result.clone(), timestamp_authority));
                    Ok(result)
                })
            }))
            .await
        }))
    }

    /// `completeSignature(signingId, cms, options)`: signing in two steps,
    /// the second: the key's CMS is checked against what was prepared,
    /// timestamped when a timestamp authority is set, and seals the
    /// document. When it fails nothing is written and the signing stays
    /// prepared. Rejects `not-found` for a signing this session didn't
    /// prepare, `operation-failed` for a CMS or a timestamp that is refused.
    /// Validation data follows the seal as it does for `sign()`.
    pub fn complete_signature(
        &self,
        signing_id: String,
        cms: Vec<u8>,
        options: OperationOptions,
    ) -> Promise<Value> {
        let this = self.clone();
        verb(Promise::spawn(async move {
            // Its field was checked when it was prepared; the engine checks
            // it again.
            if let Some(signal) = options.signal.as_ref().filter(|s| s.aborted()) {
                return Err(cancelled(signal));
            }
            let busy = this.clone();
            adopt(this.with_busy(move || {
                Promise::spawn(async move {
                    let doc = busy.require_signatures()?;
                    let parked = busy.0.prepared.borrow().get(&signing_id).cloned();
                    let Some(parked) = parked else {
                        return Err(plugin_error(
                            code::NOT_FOUND,
                            "signature",
                            format!("no signing '{signing_id}' was prepared in this session"),
                            None,
                            None,
                        ));
                    };
                    // The second half of the package's `sign()`: the CMS is
                    // checked against what was prepared, timestamped,
                    // checked again, then completed. A failure leaves it
                    // parked.
                    import_module().await;
                    let (prepared, timestamp_authority) = parked;
                    let timestamp = match timestamp_authority {
                        Some(authority) => TimestampOptions {
                            timestamp_authority: Some(authority),
                            timestamp_trust: busy.timestamp_trust(),
                        },
                        None => TimestampOptions::default(),
                    };
                    let result = complete_signature(doc, prepared, cms, timestamp).await?;
                    busy.0.prepared.borrow_mut().remove(&signing_id);
                    let field = result
                        .get("signature")
                        .and_then(|s| s.get("field"))
                        .cloned()
                        .unwrap_or_else(epdf_kernel::undefined);
                    busy.clear_if_target(&field);
                    Ok(busy.after_seal(result, options.signal.clone()).await)
                })
            }))
            .await
        }))
    }

    /// `cancelPending(options)`: give up a signature prepared in two steps,
    /// so the document can be changed again. A cancel or a completion clears
    /// the signing through its event; one the engine doesn't know has none,
    /// so the mirror reloads without it.
    pub fn cancel_pending(&self, options: OperationOptions) -> Promise<()> {
        let this = self.clone();
        verb(Promise::spawn(async move {
            let Some(pending) = this.get_pending() else { return Ok(()) };
            this.assert_allowed_field("sign", &pending.field, "signature.cancelPending")?;
            let doc = this.require_signatures()?;
            let call = doc.call("signatures.cancel", None, vec![json!(pending.signing_id)]);
            let answer = this.cancellable(options.signal, call).await?;
            this.0.prepared.borrow_mut().remove(&pending.signing_id);
            if answer.get("status").and_then(Value::as_str) == Some("unknown") {
                this.disown(&pending.signing_id).await?;
            }
            Ok(())
        }))
    }
}
