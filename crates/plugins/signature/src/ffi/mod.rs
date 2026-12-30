//! The signature plugin through uniffi: typed records decoded from the
//! plugin's JSON ([`records`]), one handle, one event enum. Every method
//! hops to the kernel thread through `KernelBound`.
//!
//! Migrated by hand to the Task 13.25 plugin (settings, per-field authority,
//! `cancelPending`, verbs taking `OperationOptions`); compiled and tested
//! since Task 13.33.

pub mod claims;
pub mod ports;
pub mod records;
pub mod transport;

use std::sync::Arc;

use epdf_ffi::{
    CancelToken, FormFieldRef, KernelBound, KernelPost, ResourceStatus, Subscription, ViewerError,
};
use epdf_kernel::Error;
use epdf_kernel::bytes::Bytes;
use epdf_kernel::error::{code, plugin_error};
use epdf_kernel::mirror::ResourceStatus as CoreStatus;
use serde_json::{Value, json};

pub use claims::{
    claimed_bytes, claimed_bytes_of, claimed_email_address, claimed_email_address_oid,
    claimed_text, claimed_text_of,
};
pub use ports::{
    SignatureClaimsProvider, SignatureDigest, SignatureKeyAlgorithm, SignaturePoliciesOn,
    SignatureSignCompletion, SignatureSigner, SignatureTrust, SignatureTrustAnchor,
    SignatureTrustAnswer, SignatureTrustCompletion, SignatureTrustPeriod, SignatureTrustPort,
    SignatureTrustProvider, SignatureTrustRequest, SignatureTrustUse, SignatureTrustedCertificate,
    SignatureValidationTimeKind, SignerWithClaims, TrustSlotValue, combine_trust, foreign_trust,
    trusted_certificates,
};
pub use records::*;
pub use transport::{
    SignatureRevocationRoute, SignatureTimestampAuthority, SignatureTransport,
    SignatureTransportCompletion, SignatureTransportHeader, SignatureTransportRequest,
    SignatureTransportSlot, SlotTransport,
};

use crate::SignatureCapability;

fn open(cap: &SignatureCapability) -> Result<&SignatureCapability, Error> {
    if cap.lifetime().aborted() {
        return Err(plugin_error(
            code::INSTANCE_CLOSED,
            "signature",
            "the document this capability belongs to is closed",
            None,
            None,
        ));
    }
    Ok(cap)
}

fn status(s: CoreStatus) -> ResourceStatus {
    match s {
        CoreStatus::Idle => ResourceStatus::Idle,
        CoreStatus::Loading => ResourceStatus::Loading,
        CoreStatus::Ready => ResourceStatus::Ready,
        CoreStatus::Forbidden => ResourceStatus::Forbidden,
        CoreStatus::Error => ResourceStatus::Error,
    }
}

/// `OperationOptions` without a signal: a `CancelToken` aborts the verb's
/// promise itself (`KernelBound::call_promise_cancellable`).
fn none() -> crate::OperationOptions {
    crate::OperationOptions::default()
}

/// A call's own signal as its options: what its `CancelToken` aborts.
fn with_signal(signal: epdf_kernel::signal::AbortSignal) -> crate::OperationOptions {
    crate::OperationOptions { signal: Some(signal) }
}

/// The key of one call, or `None` for the viewer's own. Claims belong to the signer they are
/// given with, so they need one.
fn call_key(
    signer: Option<Arc<dyn SignatureSigner>>,
    claims: Option<Arc<dyn SignatureClaimsProvider>>,
    post: KernelPost,
) -> Result<Option<crate::SigningKey>, Error> {
    match (signer, claims) {
        (Some(signer), claims) => {
            let port = ports::signer_port(ports::SignerWithClaims { signer, claims }, post)?;
            Ok(Some(crate::SigningKey::port(port)))
        }
        (None, None) => Ok(None),
        (None, Some(_)) => Err(plugin_error(
            code::INVALID_INPUT,
            "signature",
            "claims without a signer: give this call the signer that states them, or set both on the viewer",
            None,
            None,
        )),
    }
}

/// One document's signature fields: reading, validating, signing and
/// filling them.
#[derive(uniffi::Object)]
pub struct SignatureHandle {
    pub(crate) cap: KernelBound<SignatureCapability>,
    pub(crate) post: KernelPost,
    /// The host's transport, for a call's own timestamp authority.
    pub(crate) transport: SignatureTransportSlot,
}

impl SignatureHandle {
    /// On the kernel thread. A call's own timestamp authority has no
    /// transport here: use [`SignatureHandle::with_transport`] for that.
    pub fn new(cap: SignatureCapability, post: KernelPost) -> Arc<Self> {
        Self::with_transport(cap, post, SignatureTransportSlot::default())
    }

    /// On the kernel thread, with the host's transport slot.
    pub fn with_transport(
        cap: SignatureCapability,
        post: KernelPost,
        transport: SignatureTransportSlot,
    ) -> Arc<Self> {
        Arc::new(SignatureHandle { cap: KernelBound::new(cap, post.clone()), post, transport })
    }
}

/// The plugin's settings a host registers. The signer and the trust anchors
/// are set on the host (`ViewerHost::set_signature_signer`,
/// `set_signature_trust`).
#[derive(Clone, Debug, Default, PartialEq, uniffi::Record)]
pub struct SignatureConfig {
    /// `None` is `Sign` while the `key` setting is set, else `Visual`. The
    /// host's key is a function over its signer slot, so with a host plugin
    /// the default is `Sign`; a host that wants `Visual` until a signer is
    /// set registers the mode, or updates it when the slot fills.
    #[uniffi(default = None)]
    pub mode: Option<SignatureMode>,
    /// Let the UI offer a certification. `None` is false.
    #[uniffi(default = None)]
    pub allow_certify: Option<bool>,
    /// Timestamp every signature from this authority, through the host's
    /// transport (`ViewerHost::set_signature_transport`). `None` for none.
    #[uniffi(default = None)]
    pub timestamp_authority: Option<SignatureTimestampAuthority>,
    /// Ask this route for revocation answers, through the host's
    /// transport, and store them right after every seal. Needs trust
    /// anchors. `None` for none.
    #[uniffi(default = None)]
    pub revocation: Option<SignatureRevocationRoute>,
    /// Add a document timestamp after the validation data, from
    /// `timestamp_authority`. `None` is false.
    #[uniffi(default = None)]
    pub document_timestamp: Option<bool>,
    /// Ask this route for missing issuer certificates and revocation answers when checking
    /// signatures, including on open, through the host's transport. Requires trust anchors.
    /// Answers are used for that check only. `None`, the default, asks nothing.
    #[uniffi(default = None)]
    pub validation_revocation: Option<SignatureRevocationRoute>,
}

/// `signaturePlugin(config)` for a host: the `key` setting is a function
/// over `signer` (resolved per signing, `invalid-input` while empty), the
/// `trust` setting a port over `trust` (no anchors while empty), and the
/// timestamp authority and revocation source post through `transport`
/// (no reply while empty). No timestamp trust of its own: timestamps are
/// judged against `trust`. [`host_registration`] takes one, and keeps what
/// a host needs to change trust later.
pub fn host_plugin(
    config: SignatureConfig,
    signer: ports::SignatureSignerSlot,
    trust: ports::SignatureTrustSlot,
    transport: SignatureTransportSlot,
    post: KernelPost,
) -> epdf_kernel::AnyPlugin {
    let slots = HostSlots { signer, trust, timestamp_trust: Default::default(), transport };
    host_registration(config, slots, post).0
}

/// The slots a host fills: its signer, its trust, the trust for the
/// timestamp authorities of what it seals, and its HTTP transport.
#[derive(Clone, Default)]
pub struct HostSlots {
    pub signer: ports::SignatureSignerSlot,
    pub trust: ports::SignatureTrustSlot,
    pub timestamp_trust: ports::SignatureTrustSlot,
    pub transport: SignatureTransportSlot,
}

/// [`host_plugin`] with a timestamp trust slot (`timestampTrust`, unset
/// while empty), and the registration's [`HostTrust`].
pub fn host_registration(
    config: SignatureConfig,
    slots: HostSlots,
    post: KernelPost,
) -> (epdf_kernel::AnyPlugin, HostTrust) {
    let HostSlots { signer, trust, timestamp_trust, transport } = slots;
    let http: std::rc::Rc<dyn epdf_signature_core::transport::HttpTransport> =
        std::rc::Rc::new(SlotTransport { slot: transport, post: post.clone() });
    let slot = signer.clone();
    let resolve_post = post.clone();
    let resolve: std::rc::Rc<
        dyn Fn() -> epdf_kernel::rt::Promise<epdf_signature_core::SignerPort>,
    > = std::rc::Rc::new(move || {
        let current = slot.lock().unwrap().clone();
        match current {
            Some(signer) => match ports::signer_port(signer, resolve_post.clone()) {
                Ok(port) => epdf_kernel::rt::Promise::resolved(port),
                Err(error) => epdf_kernel::rt::Promise::rejected(error),
            },
            None => epdf_kernel::rt::Promise::rejected(plugin_error(
                code::INVALID_INPUT,
                "signature",
                "no signer: set one on the viewer first",
                None,
                None,
            )),
        }
    });
    let (table, registered) = crate::services::settings::register(&crate::SignatureConfig {
        mode: config.mode.map(|mode| Some(mode.into())),
        signing_key: Some(Some(crate::SigningKey::Thunk(resolve))),
        trust: Some(Some(slot_trust(&trust, &post))),
        allow_certify: config.allow_certify,
        timestamp_authority: config.timestamp_authority.map(|a| Some(a.signer(http.clone()))),
        revocation: config.revocation.map(|r| Some(r.source(http.clone()))),
        validation_revocation: config.validation_revocation.map(|r| Some(r.source(http))),
        document_timestamp: config.document_timestamp,
        timestamp_trust: Some(Some(slot_trust(&timestamp_trust, &post))),
    });
    let plugin = crate::signature_plugin_with(table.clone(), Some(registered));
    (plugin, HostTrust { table, trust, timestamp_trust, post })
}

/// What a host keeps of its signature registration to change the trust it
/// set. On the kernel thread, right after the host writes the slot there.
pub struct HostTrust {
    table: std::rc::Rc<crate::PortTable>,
    trust: ports::SignatureTrustSlot,
    timestamp_trust: ports::SignatureTrustSlot,
    post: KernelPost,
}

/// A port pinned to what a host's trust slot holds now. On the kernel
/// thread.
fn pinned_trust(
    slot: &ports::SignatureTrustSlot,
    post: &KernelPost,
) -> std::rc::Rc<dyn epdf_signature_core::TrustPort> {
    std::rc::Rc::new(ports::SlotTrust::pinned(slot, post))
}

/// A live port over a host's trust slot, the one a host registers. On the
/// kernel thread.
fn slot_trust(
    slot: &ports::SignatureTrustSlot,
    post: &KernelPost,
) -> std::rc::Rc<dyn epdf_signature_core::TrustPort> {
    std::rc::Rc::new(ports::SlotTrust::new(slot.clone(), post.clone()))
}

impl HostTrust {
    /// The trust slot changed: `updateSettings({ trust })` with a new port
    /// pinned to what the slot holds now, so the settings store sees a new
    /// value, a check that holds it judges against one value, and every document
    /// marks its verdicts pending and checks again, as upstream does on a
    /// `trust` change (`sync/validation.ts:188`).
    pub fn trust_changed(&self, kernel: &epdf_kernel::Kernel) -> Result<(), Error> {
        self.update(
            kernel,
            crate::SignatureConfig {
                trust: Some(Some(pinned_trust(&self.trust, &self.post))),
                ..Default::default()
            },
        )
    }

    /// The timestamp trust slot changed: `updateSettings({ timestampTrust })`
    /// with a new port pinned to what the slot holds now, so a seal that
    /// holds it judges its authority against one value. Upstream checks nothing again for it: it
    /// decides only which authorities may timestamp what the plugin seals.
    pub fn timestamp_trust_changed(&self, kernel: &epdf_kernel::Kernel) -> Result<(), Error> {
        self.update(
            kernel,
            crate::SignatureConfig {
                timestamp_trust: Some(Some(pinned_trust(&self.timestamp_trust, &self.post))),
                ..Default::default()
            },
        )
    }

    fn update(
        &self,
        kernel: &epdf_kernel::Kernel,
        changes: crate::SignatureConfig,
    ) -> Result<(), Error> {
        let store = kernel.settings_of(crate::SIGNATURE.any())?;
        store.update_settings(&self.table.encode(&changes));
        self.table.release_unnamed(&store);
        Ok(())
    }
}

#[uniffi::export]
impl SignatureHandle {
    /// The last snapshot read, `None` before the first.
    pub async fn snapshot(&self) -> Result<Option<SignatureSnapshot>, ViewerError> {
        self.cap
            .call(|c| {
                open(c)?.get_snapshot().as_ref().map(SignatureSnapshot::from_json).transpose()
            })
            .await
    }

    /// The load status of the document's signature facts.
    pub async fn status(&self) -> Result<ResourceStatus, ViewerError> {
        self.cap.call(|c| Ok(status(open(c)?.get_status()))).await
    }

    /// The signed fields.
    pub async fn signatures(&self) -> Result<Vec<SignatureInfo>, ViewerError> {
        self.cap.call(|c| SignatureInfo::list_from_json(&open(c)?.list_signatures())).await
    }

    /// The signature fields nobody has signed.
    pub async fn unsigned_fields(&self) -> Result<Vec<SignatureInfo>, ViewerError> {
        self.cap
            .call(|c| {
                let cap = open(c)?;
                let fields = cap.list_unsigned_fields();
                let fields = fields.as_slice();
                fields
                    .iter()
                    .map(|f| {
                        cap.get_signature(f)
                            .ok_or_else(|| invalid_state("an unsigned field", f))
                            .and_then(|s| SignatureInfo::from_json(&s))
                    })
                    .collect()
            })
            .await
    }

    /// One signature field, by its ref.
    pub async fn signature(
        &self,
        field: FormFieldRef,
    ) -> Result<Option<SignatureInfo>, ViewerError> {
        self.cap
            .call(move |c| {
                open(c)?
                    .get_signature(&field_json(&field))
                    .as_ref()
                    .map(SignatureInfo::from_json)
                    .transpose()
            })
            .await
    }

    /// The last verdicts, `None` before the first validation.
    pub async fn verdicts(&self) -> Result<Option<Vec<SignatureVerdict>>, ViewerError> {
        self.cap
            .call(|c| {
                open(c)?
                    .list_verdicts()
                    .as_deref()
                    .map(SignatureVerdict::list_from_json)
                    .transpose()
            })
            .await
    }

    /// The whole document's verdict from the last check: the line to lead with. Absent before
    /// the first check and when nothing is signed.
    pub async fn document_verdict(&self) -> Result<Option<SignatureDocumentVerdict>, ViewerError> {
        self.cap
            .call(|c| {
                open(c)?
                    .get_document_verdict()
                    .map_or(Ok(None), |verdict| SignatureDocumentVerdict::from_json(&verdict))
            })
            .await
    }

    /// A document or trust change still needs current verdicts: the ones held may be out of
    /// date. Re-read it when the viewer's state changes.
    pub async fn has_pending_verdicts(&self) -> Result<bool, ViewerError> {
        self.cap.call(|c| Ok(open(c)?.has_pending_verdicts())).await
    }

    /// A check failed before any verdicts for the current document and trust could be
    /// published.
    pub async fn has_validation_failed(&self) -> Result<bool, ViewerError> {
        self.cap.call(|c| Ok(open(c)?.has_validation_failed())).await
    }

    /// `field`'s verdict from the last validation. Absent before the first validation, or when it
    /// didn't cover the field.
    pub async fn verdict(
        &self,
        field: FormFieldRef,
    ) -> Result<Option<SignatureVerdict>, ViewerError> {
        self.cap
            .call(move |c| {
                open(c)?
                    .get_verdict(&field_json(&field))
                    .as_ref()
                    .map(SignatureVerdict::from_json)
                    .transpose()
            })
            .await
    }

    /// What the document's signatures allow from now on. Absent before the signatures are read.
    pub async fn protection(&self) -> Result<Option<DocumentProtection>, ViewerError> {
        self.cap
            .call(|c| {
                open(c)?.get_protection().as_ref().map(DocumentProtection::from_json).transpose()
            })
            .await
    }

    /// A parked two-phase signing: the document is read-only until it
    /// completes or is aborted.
    pub async fn pending(&self) -> Result<Option<SignaturePending>, ViewerError> {
        self.cap.call(|c| open(c)?.get_pending().map(SignaturePending::try_from).transpose()).await
    }

    /// A sign or fill is in flight.
    pub async fn is_busy(&self) -> Result<bool, ViewerError> {
        self.cap.call(|c| Ok(open(c)?.is_busy())).await
    }

    /// What placing a mark on a field does.
    pub async fn mode(&self) -> Result<SignatureMode, ViewerError> {
        self.cap.call(|c| Ok(open(c)?.get_mode().into())).await
    }

    /// The field the next picked mark goes to.
    pub async fn target(&self) -> Result<Option<FormFieldRef>, ViewerError> {
        self.cap.call(|c| open(c)?.get_target().as_ref().map(field_from_json).transpose()).await
    }

    /// Re-read the snapshot. `None` when the engine has no signatures.
    pub async fn refresh(
        &self,
        cancel: Arc<CancelToken>,
    ) -> Result<Option<SignatureSnapshot>, ViewerError> {
        // `refresh()` resolves nothing; the snapshot is read after it.
        self.cap
            .call_promise_cancellable(
                cancel,
                |c| Ok(open(c)?.refresh(none())),
                |()| Ok::<(), ViewerError>(()),
            )
            .await??;
        self.cap
            .call(|c| {
                open(c)?.get_snapshot().as_ref().map(SignatureSnapshot::from_json).transpose()
            })
            .await
    }

    /// Judge every signature. Without trust anchors a good one tops out at
    /// `ValidUntrusted`.
    pub async fn validate(
        &self,
        request: SignatureValidateRequest,
        cancel: Arc<CancelToken>,
    ) -> Result<Vec<SignatureVerdict>, ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                move |c| Ok(open(c)?.validate(request.into_core(None))),
                |v: std::rc::Rc<Value>| {
                    SignatureVerdict::list_from_json(&v).map_err(ViewerError::from)
                },
            )
            .await?
    }

    /// Judge one signature.
    pub async fn validate_field(
        &self,
        field: FormFieldRef,
        request: SignatureValidateRequest,
        cancel: Arc<CancelToken>,
    ) -> Result<SignatureVerdict, ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                move |c| Ok(open(c)?.validate_field(field_json(&field), request.into_core(None))),
                |v: Value| SignatureVerdict::from_json(&v).map_err(ViewerError::from),
            )
            .await?
    }

    /// What changed after signature `since` (its index), up to the saved
    /// bytes or the working copy.
    pub async fn analyze_changes(
        &self,
        since: u32,
        until: SignatureModificationsBasis,
        cancel: Arc<CancelToken>,
    ) -> Result<SignatureChangeAnalysis, ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                move |c| {
                    let input =
                        json!({ "since": { "signatureIndex": since }, "until": until.as_str() });
                    Ok(open(c)?.analyze_changes(input, none()))
                },
                |v: Value| SignatureChangeAnalysis::from_json(&v).map_err(ViewerError::from),
            )
            .await?
    }

    /// The bytes the signature on `field` seals: its revision, a complete
    /// PDF of its own.
    pub async fn read_revision(
        &self,
        field: FormFieldRef,
        cancel: Arc<CancelToken>,
    ) -> Result<Vec<u8>, ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                move |c| Ok(open(c)?.read_revision(field_json(&field), none())),
                |v: Value| {
                    Bytes::from_json(&v)
                        .map(|b| b.0)
                        .ok_or_else(|| ViewerError::from(invalid_state("revision bytes", &v)))
                },
            )
            .await?
    }

    /// Name the field the next picked mark goes to; `None` clears.
    pub async fn set_target(&self, field: Option<FormFieldRef>) -> Result<(), ViewerError> {
        self.cap
            .call(move |c| {
                open(c)?.set_target(field.as_ref().map(field_json));
                Ok(())
            })
            .await
    }

    /// Ask the app to show a signed field's facts (`InspectionRequested`).
    pub async fn request_inspection(&self, field: FormFieldRef) -> Result<(), ViewerError> {
        self.cap
            .call(move |c| {
                open(c)?.request_inspection(field_json(&field));
                Ok(())
            })
            .await
    }

    /// Take the stage to the field's box, a third down the view, smoothly.
    /// Does nothing without the stage plugin, for a field with no box or one
    /// of no size, and for a field the document doesn't have.
    pub async fn reveal(&self, field: FormFieldRef) -> Result<(), ViewerError> {
        self.cap
            .call(move |c| {
                open(c)?.reveal(&field_json(&field));
                Ok(())
            })
            .await
    }

    /// Seal `input.field` with `signer`, or the `key` setting (the signer
    /// the viewer has). Fails with the signer's own error as the cause of an
    /// `operation-failed` if it throws, and leaves nothing pending. A cancel
    /// before the seal leaves nothing signed; after it the call answers.
    ///
    /// `claims` are the facts `signer` states inside the signature. Without a
    /// `signer` they fail with `invalid-input`: the viewer's has its own.
    #[uniffi::method(default(claims = None))]
    pub async fn sign(
        &self,
        input: SignatureSignInput,
        signer: Option<Arc<dyn SignatureSigner>>,
        cancel: Arc<CancelToken>,
        claims: Option<Arc<dyn SignatureClaimsProvider>>,
    ) -> Result<SignatureCompletion, ViewerError> {
        let post = self.post.clone();
        let transport = (self.transport.clone(), self.post.clone());
        self.cap
            .call_promise_cancellable(
                cancel,
                move |c| {
                    let key = call_key(signer, claims, post)?;
                    let authority = call_authority(input.timestamp_authority.clone(), transport);
                    let c = open(c)?;
                    let input = input.into_core(key, authority);
                    epdf_ffi::signalled(|signal| Ok(c.sign(input, with_signal(signal))))
                },
                |v: Value| SignatureCompletion::from_json(&v).map_err(ViewerError::from),
            )
            .await?
    }

    /// Seal your part as the last step, with one signature (`finish`): pick
    /// the field, write the day of signing and what is still typed, check
    /// the form, ask `signer` (or the `key` setting) for the key, prepare,
    /// check the form the engine holds, and seal. Resolves `Incomplete`,
    /// with nothing signed, when something is missing or invalid at either
    /// check. Fails before anything is written for no field to sign, a field
    /// you may not sign, another `finish` running, a pending two-step
    /// signing, or no key. `claims` go with `signer`, as `sign`'s do.
    #[uniffi::method(default(claims = None))]
    pub async fn finish(
        &self,
        options: SignatureFinishOptions,
        signer: Option<Arc<dyn SignatureSigner>>,
        cancel: Arc<CancelToken>,
        claims: Option<Arc<dyn SignatureClaimsProvider>>,
    ) -> Result<SignatureFinishResult, ViewerError> {
        let post = self.post.clone();
        let transport = (self.transport.clone(), self.post.clone());
        self.cap
            .call_promise_cancellable(
                cancel,
                move |c| {
                    let key = call_key(signer, claims, post)?;
                    let authority = call_authority(options.timestamp_authority.clone(), transport);
                    let c = open(c)?;
                    let mut options = options.into_core(key, authority);
                    // The call's own signal: a cancel reaches `finish()`
                    // while it waits for the key or the signer.
                    epdf_ffi::signalled(|signal| {
                        options.signal = Some(signal);
                        Ok(c.finish(options))
                    })
                },
                |v: Value| SignatureFinishResult::from_json(&v).map_err(ViewerError::from),
            )
            .await?
    }

    /// Whether `finish` has a field to sign: one of yours that is unsigned
    /// and that you may sign (`canFinish`).
    pub async fn can_finish(&self) -> Result<bool, ViewerError> {
        self.cap.call(|c| Ok(open(c)?.can_finish())).await
    }

    /// Phase one of an external signing: the digest to sign elsewhere. The
    /// document is read-only until `complete_signature` or `cancel_pending`.
    /// A cancel before the engine prepares parks nothing; one that comes
    /// later may find the signing parked.
    pub async fn prepare_signature(
        &self,
        input: SignaturePrepareInput,
        cancel: Arc<CancelToken>,
    ) -> Result<SignaturePrepared, ViewerError> {
        let transport = (self.transport.clone(), self.post.clone());
        self.cap
            .call_promise_cancellable(
                cancel,
                move |c| {
                    let authority = call_authority(input.timestamp_authority.clone(), transport);
                    let c = open(c)?;
                    let input = input.into_core(authority);
                    epdf_ffi::signalled(
                        |signal| Ok(c.prepare_signature(input, with_signal(signal))),
                    )
                },
                |v: Value| SignaturePrepared::from_json(&v).map_err(ViewerError::from),
            )
            .await?
    }

    /// Phase two: seal the parked signing with a detached CMS. A cancel
    /// before the seal leaves it parked, to be completed later; after it the
    /// call answers.
    pub async fn complete_signature(
        &self,
        signing_id: String,
        cms: Vec<u8>,
        cancel: Arc<CancelToken>,
    ) -> Result<SignatureCompletion, ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                move |c| {
                    let c = open(c)?;
                    epdf_ffi::signalled(|signal| {
                        Ok(c.complete_signature(signing_id, cms, with_signal(signal)))
                    })
                },
                |v: Value| SignatureCompletion::from_json(&v).map_err(ViewerError::from),
            )
            .await?
    }

    /// Give up the parked signing, if any (`cancelPending`). A cancel before
    /// the engine takes the call leaves it parked, to be completed later.
    pub async fn cancel_pending(&self, cancel: Arc<CancelToken>) -> Result<(), ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                |c| {
                    let c = open(c)?;
                    epdf_ffi::signalled(|signal| Ok(c.cancel_pending(with_signal(signal))))
                },
                |()| (),
            )
            .await
    }

    /// Draw `mark` into an unsigned field without sealing it. A cancel in
    /// the turn of the call draws nothing; one that comes later may find the
    /// mark drawn.
    pub async fn fill_field(
        &self,
        field: FormFieldRef,
        mark: SignatureMark,
        cancel: Arc<CancelToken>,
    ) -> Result<(), ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                move |c| {
                    let c = open(c)?;
                    epdf_ffi::signalled(|signal| {
                        Ok(c.fill_field(field_json(&field), mark.into(), with_signal(signal)))
                    })
                },
                |()| (),
            )
            .await
    }

    /// Undo a visual fill. A cancel once the call has started ends the wait
    /// and keeps the change.
    pub async fn clear_field(
        &self,
        field: FormFieldRef,
        cancel: Arc<CancelToken>,
    ) -> Result<(), ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                move |c| {
                    let c = open(c)?;
                    epdf_ffi::signalled(|signal| {
                        Ok(c.clear_field(field_json(&field), with_signal(signal)))
                    })
                },
                |()| (),
            )
            .await
    }

    /// What placing `mark` does follows `mode`: sign, fill, or ask. A free
    /// placement is a stamp. A cancel goes to the sign, fill or stamp
    /// the mark becomes.
    pub async fn place_mark(
        &self,
        mark: SignatureMark,
        target: SignaturePlaceTarget,
        cancel: Arc<CancelToken>,
    ) -> Result<SignaturePlaceResult, ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                move |c| {
                    let c = open(c)?;
                    let target = target.try_into()?;
                    epdf_ffi::signalled(|signal| {
                        Ok(c.place_mark(mark.into(), target, with_signal(signal)))
                    })
                },
                |r: crate::PlaceMarkResult| {
                    SignaturePlaceResult::try_from(r).map_err(ViewerError::from)
                },
            )
            .await?
    }

    /// Whether signing `field` is allowed: `doc.sign`, or `fields:sign`
    /// for its group. Returns `false` for a missing field or one locked by a signature.
    pub async fn can_sign(&self, field: FormFieldRef) -> Result<bool, ViewerError> {
        self.cap.call(move |c| Ok(open(c)?.can_sign(&field_json(&field)))).await
    }

    /// Whether you may draw a mark into `field`. This requires `doc.sign` or `fields:sign`
    /// for its group. Returns `false` for a missing field or one locked by a signature.
    pub async fn can_fill(&self, field: FormFieldRef) -> Result<bool, ViewerError> {
        self.cap.call(move |c| Ok(open(c)?.can_fill(&field_json(&field)))).await
    }

    /// Certification is allowed by the `allowCertify` setting and
    /// `doc.sign.certify`.
    pub async fn can_certify(&self) -> Result<bool, ViewerError> {
        self.cap.call(|c| Ok(open(c)?.can_certify())).await
    }

    /// The signed bytes may be read: `doc.download`.
    pub async fn can_read_revision(&self) -> Result<bool, ViewerError> {
        self.cap.call(|c| Ok(open(c)?.can_read_revision())).await
    }

    /// Keep a signed field checkable with no network: ask, through the
    /// `revocation` setting, whether its certificates were good at its
    /// timestamp, and store the answers in the file; with `field` `None`,
    /// for every signature. With `document_timestamp`, a document
    /// timestamp follows when the answers aren't covered by one yet. All or
    /// nothing for the answers. Needs `doc.sign`, the `revocation` setting
    /// and trust anchors. A cancel in the turn of the call stores nothing;
    /// one that comes later may find the answers stored.
    pub async fn add_validation_info(
        &self,
        field: Option<FormFieldRef>,
        cancel: Arc<CancelToken>,
    ) -> Result<SignatureValidationInfoAdded, ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                move |c| {
                    let c = open(c)?;
                    epdf_ffi::signalled(|signal| {
                        let field = field.as_ref().map(field_json);
                        Ok(c.add_validation_info(field, with_signal(signal)))
                    })
                },
                |v: Value| SignatureValidationInfoAdded::from_json(&v).map_err(ViewerError::from),
            )
            .await?
    }

    /// Whether `add_validation_info` can run: the `revocation` setting,
    /// trust anchors, and `doc.sign`.
    pub async fn can_add_validation_info(&self) -> Result<bool, ViewerError> {
        self.cap.call(|c| Ok(open(c)?.can_add_validation_info())).await
    }

    /// The nine change hooks as one stream, ended when the document closes.
    pub fn subscribe(&self, listener: Arc<dyn SignatureEventListener>) -> Arc<Subscription> {
        let (subscription, slot) = Subscription::pending(self.post.clone());
        self.cap.fire(move |c| {
            let ending = listener.clone();
            slot.fill_until_end(
                c.lifetime(),
                || register_hooks(c, listener),
                move || ending.on_end(),
            );
        });
        subscription
    }
}

/// A call's authority over the handle's transport: `None` is the
/// setting, `Some(None)` none on this call. On the kernel thread.
fn call_authority(
    authority: Option<SignatureCallAuthority>,
    (slot, post): (SignatureTransportSlot, KernelPost),
) -> Option<Option<epdf_signature_core::CmsSigner>> {
    let http: std::rc::Rc<dyn epdf_signature_core::transport::HttpTransport> =
        std::rc::Rc::new(SlotTransport { slot, post });
    authority.map(|a| a.into_core(&http))
}

mod settings;
pub use settings::*;
