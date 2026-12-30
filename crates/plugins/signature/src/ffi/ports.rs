//! The host ports, implemented in Swift: a key that signs, and the anchors
//! validation trusts. Both are called on the kernel thread. `sign` answers
//! later through a completion, from any thread, because a Keychain key can
//! raise a Face ID or passcode prompt and the kernel thread must not wait on
//! it (`epdf_ffi::foreign`); a [`SignatureTrustProvider`] answers the same
//! way, since its anchors may need a fetch. The rest answer at once.
//!
//! The synchronous members throw `ViewerError` rather than the shared
//! `HostError`, and the completion fails with a `HostFailure`, so a signer
//! can say why it failed in the kernel's codes: a cancelled biometric prompt
//! is `operation-cancelled`, and `sign` fails with exactly that.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use epdf_ffi::{ForeignSettle, HostFailure, KernelPost, ViewerError};
use epdf_kernel::Error;
use epdf_kernel::rt::Promise;
use epdf_signature_core::anchors::{
    AtKind, Period, PoliciesOn, TrustAnchor, TrustAnchors, TrustRequest, TrustSource,
    TrustSourceGap, TrustUse, TrustedCertificate,
};
use epdf_signature_core::cms::{RawAlgorithm, RawSigner};
use epdf_signature_core::oids::Digest;
use epdf_signature_core::qualification::QualificationRequest;
use epdf_signature_core::{SignerPort, TrustPort};
use serde_json::Value;

use super::records::{
    SignatureClaimedAttribute, SignatureTrustGapReason, SignatureTrustSource,
    SignatureTrustSourceGap,
};

/// The kind of key a signer holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum SignatureKeyAlgorithm {
    /// RSA with PKCS#1 v1.5 padding.
    RsaPkcs1,
    /// RSA with PSS padding.
    RsaPss,
    /// ECDSA.
    Ecdsa,
}

/// A hash algorithm for signing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum SignatureDigest {
    /// SHA-256.
    Sha256,
    /// SHA-384.
    Sha384,
    /// SHA-512.
    Sha512,
}

impl SignatureDigest {
    pub(crate) fn name(self) -> &'static str {
        match self {
            SignatureDigest::Sha256 => "sha256",
            SignatureDigest::Sha384 => "sha384",
            SignatureDigest::Sha512 => "sha512",
        }
    }

    pub(crate) fn core(self) -> Digest {
        match self {
            SignatureDigest::Sha256 => Digest::Sha256,
            SignatureDigest::Sha384 => Digest::Sha384,
            SignatureDigest::Sha512 => Digest::Sha512,
        }
    }
}

/// A private key that never leaves the host, and its certificate chain
/// (leaf first, DER). `sign` gets the DER of the CMS signed attributes and
/// hashes it itself with `digest`. An ECDSA key answers `r || s`, each
/// padded to the curve's size, not X9.62 DER.
///
/// Every member is called on the kernel thread. `sign` must return at once
/// and answer through `completion`, from any thread: the kernel keeps
/// serving other calls while a signature is pending.
#[uniffi::export(with_foreign)]
pub trait SignatureSigner: Send + Sync {
    /// The certificate chain, leaf first, each certificate DER.
    fn certificate_chain(&self) -> Result<Vec<Vec<u8>>, ViewerError>;
    /// The key's algorithm.
    fn algorithm(&self) -> SignatureKeyAlgorithm;
    /// The hash `sign` uses over the message.
    fn digest(&self) -> SignatureDigest;
    /// Sign `message`, the DER of the CMS signed attributes. Return at once and answer through
    /// `completion`.
    fn sign(&self, message: Vec<u8>, completion: Arc<SignatureSignCompletion>);
}

/// What the holder of a key states inside a signature, passed beside its [`SignatureSigner`]: an
/// email address, a department, the fingerprint of a record. The signature proves that the key
/// signed them. Nothing checks that they are true.
#[uniffi::export(with_foreign)]
pub trait SignatureClaimsProvider: Send + Sync {
    /// The facts to state, each kind once. Read once per signing, on the viewer's thread, as the
    /// signing starts: return at once, and don't wait there for a call to the viewer, which never
    /// ends. What you answer later is not in that signature.
    fn claimed_attributes(&self) -> Result<Vec<SignatureClaimedAttribute>, ViewerError>;
}

/// The answer to one `SignatureSigner::sign`. The first call wins; dropping
/// it unanswered fails the signing with `operation-failed`, and the signing
/// leaves nothing pending either way.
#[derive(uniffi::Object)]
pub struct SignatureSignCompletion {
    settle: ForeignSettle<Vec<u8>>,
}

#[uniffi::export]
impl SignatureSignCompletion {
    /// The raw signature: PKCS#1 v1.5 or PSS bytes, or ECDSA `r || s`.
    pub fn finish(&self, signature: Vec<u8>) {
        self.settle.settle(move || Ok(signature));
    }

    /// Fail with a plain error, as a TypeScript signer port that rejects
    /// with one does: the signing gives the candidate up and `sign` rejects
    /// `operation-failed` with this error as the cause (`write/sign.ts`'s
    /// verb over `core-signature`'s `sign`). `SignatureRefused` is the
    /// completion gate's refusal, not the key's.
    pub fn fail(&self, detail: String) {
        self.settle.settle(move || Err(Error::new(detail)));
    }

    /// Fail with the thrown error's name and code: a cancelled prompt is
    /// `operation-cancelled`, and `sign` fails with exactly that.
    pub fn fail_with(&self, failure: HostFailure) {
        self.settle.fail(failure, "signature");
    }
}

/// Trust anchors, DER. An empty list means every verdict tops out at
/// `ValidUntrusted`. Each anchor vouches for every use and comes from the
/// app, named after its certificate. A [`SignatureTrustPort`] says more.
#[uniffi::export(with_foreign)]
pub trait SignatureTrust: Send + Sync {
    /// The trust anchors, each certificate DER.
    fn anchors(&self) -> Result<Vec<Vec<u8>>, ViewerError>;
}

/// A signer, and the facts to state beside what it signs.
#[derive(Clone)]
pub struct SignerWithClaims {
    pub signer: Arc<dyn SignatureSigner>,
    pub claims: Option<Arc<dyn SignatureClaimsProvider>>,
}

/// The signer a host has set, shared with every document's handle.
pub type SignatureSignerSlot = Arc<Mutex<Option<SignerWithClaims>>>;

/// The trust a host has set: a [`SignatureTrust`], or a
/// [`SignatureTrustPort`].
#[derive(Clone)]
pub enum TrustSlotValue {
    /// Anchors that vouch for every use, from the app.
    Legacy(Arc<dyn SignatureTrust>),
    /// Anchors with uses, sources and limits.
    Port(Arc<SignatureTrustPort>),
}

impl TrustSlotValue {
    /// The same value the host set, not merely an equal one.
    fn same(&self, other: &TrustSlotValue) -> bool {
        match (self, other) {
            (TrustSlotValue::Legacy(a), TrustSlotValue::Legacy(b)) => {
                std::ptr::addr_eq(Arc::as_ptr(a), Arc::as_ptr(b))
            }
            (TrustSlotValue::Port(a), TrustSlotValue::Port(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }

    /// The plugin's port over it. On the kernel thread.
    fn port(&self, post: &KernelPost) -> Rc<dyn TrustPort> {
        match self {
            TrustSlotValue::Legacy(trust) => trust_port(trust.clone()),
            TrustSlotValue::Port(port) => port.port(post),
        }
    }
}

/// The trust a host has set, for checking signatures or for the timestamp
/// authorities of what the plugin seals.
pub type SignatureTrustSlot = Arc<Mutex<Option<TrustSlotValue>>>;

// ── trust ports with uses and sources ────────────────────────────────────────

/// What an anchor may vouch for (`TrustUse`): who signed, who certified a
/// document, or what time it was. A document's certification is judged with
/// `Certification` and nothing else.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum SignatureTrustUse {
    /// Who signed.
    Signatures,
    /// Who certified a document.
    Certification,
    /// What time it was: a timestamp authority.
    Timestamps,
}

impl From<TrustUse> for SignatureTrustUse {
    fn from(value: TrustUse) -> Self {
        match value {
            TrustUse::Signatures => SignatureTrustUse::Signatures,
            TrustUse::Certification => SignatureTrustUse::Certification,
            TrustUse::Timestamps => SignatureTrustUse::Timestamps,
        }
    }
}

impl From<SignatureTrustUse> for TrustUse {
    fn from(value: SignatureTrustUse) -> Self {
        match value {
            SignatureTrustUse::Signatures => TrustUse::Signatures,
            SignatureTrustUse::Certification => TrustUse::Certification,
            SignatureTrustUse::Timestamps => TrustUse::Timestamps,
        }
    }
}

/// How the time a request is judged at was set (`request.atKind`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum SignatureValidationTimeKind {
    /// The present, also when a check that judges at the earliest timestamp finds none.
    Now,
    /// The time of a timestamp token whose signature checks and whose authority is trusted, or
    /// a validation time of the kind `timestamp` the app passed.
    Timestamp,
}

/// Which certificates must name one of an anchor's policies (`policiesOn`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum SignaturePoliciesOn {
    /// The signer and every certificate between it and the anchor, where "any policy" also
    /// counts.
    Path,
    /// The certificate that signed.
    Signer,
}

/// What a [`SignatureTrustProvider`] is asked, for one signature or one
/// timestamp (`TrustRequest`).
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct SignatureTrustRequest {
    /// What is being judged.
    pub use_: SignatureTrustUse,
    /// The time it is judged at, ISO 8601.
    pub at: String,
    /// How `at` was set.
    pub at_kind: SignatureValidationTimeKind,
    /// The same number for every request of one check (one validation, the answers it asks for
    /// included), and another for the next: a provider can fetch once per check.
    pub check: u64,
    /// The certificate that signed, DER.
    pub certificate: Vec<u8>,
    /// Every other certificate at hand, DER.
    pub candidates: Vec<Vec<u8>>,
}

impl From<&TrustRequest> for SignatureTrustRequest {
    fn from(request: &TrustRequest) -> Self {
        SignatureTrustRequest {
            use_: request.r#use.into(),
            at: request.at.clone(),
            at_kind: match request.at_kind {
                AtKind::Now => SignatureValidationTimeKind::Now,
                AtKind::Timestamp => SignatureValidationTimeKind::Timestamp,
            },
            check: request.check.id(),
            certificate: request.certificate.clone(),
            candidates: request.candidates.clone(),
        }
    }
}

/// One of an anchor's periods: it counts at or after `from` and before
/// `until`, both ISO 8601.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct SignatureTrustPeriod {
    /// When it starts to count.
    pub from: String,
    /// When it stops counting. Absent: never.
    #[uniffi(default = None)]
    pub until: Option<String>,
}

/// A certificate trusted to end a path: for what, from where, and within
/// which limits (`TrustAnchor`). As a restriction, a certificate a source
/// lists without trusting it to end a path: every path through a
/// certificate with the same public key is held to its uses and limits.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct SignatureTrustAnchor {
    /// The certificate, DER.
    pub certificate: Vec<u8>,
    /// What it may vouch for.
    pub uses: Vec<SignatureTrustUse>,
    /// Where it comes from, for the verdict and for a viewer.
    pub source: SignatureTrustSource,
    /// Only these certificates may have signed under it, DER, byte for byte. Absent: any.
    #[uniffi(default = None)]
    pub signers: Option<Vec<Vec<u8>>>,
    /// Only certificates issued under one of these policies (OIDs) count. Absent: any.
    #[uniffi(default = None)]
    pub policies: Option<Vec<String>>,
    /// Which certificates must name one of `policies`. Absent: `Path`.
    #[uniffi(default = None)]
    pub policies_on: Option<SignaturePoliciesOn>,
    /// When it counted. Absent: always.
    #[uniffi(default = None)]
    pub periods: Option<Vec<SignatureTrustPeriod>>,
}

impl From<SignatureTrustAnchor> for TrustAnchor {
    fn from(anchor: SignatureTrustAnchor) -> Self {
        TrustAnchor {
            certificate: anchor.certificate,
            uses: anchor.uses.into_iter().map(Into::into).collect(),
            source: anchor.source.into(),
            signers: anchor.signers,
            policies: anchor.policies,
            policies_on: anchor.policies_on.map(|on| match on {
                SignaturePoliciesOn::Path => PoliciesOn::Path,
                SignaturePoliciesOn::Signer => PoliciesOn::Signer,
            }),
            periods: anchor.periods.map(|periods| {
                periods
                    .into_iter()
                    // A native `None` is upstream's `null`: no end.
                    .map(|period| Period { from: period.from, until: Some(period.until) })
                    .collect()
            }),
        }
    }
}

/// A provider's answer (`TrustAnchors`): the anchors that could end the
/// path, the sources that couldn't answer, and what else the sources name.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct SignatureTrustAnswer {
    /// The anchors that could end the path.
    pub anchors: Vec<SignatureTrustAnchor>,
    /// The sources that couldn't answer.
    #[uniffi(default = [])]
    pub missing: Vec<SignatureTrustSourceGap>,
    /// More certificates a path may pass through, DER, which end none.
    #[uniffi(default = [])]
    pub candidates: Vec<Vec<u8>>,
    /// Certificates a source lists with limits, which end no path.
    #[uniffi(default = [])]
    pub restrictions: Vec<SignatureTrustAnchor>,
}

impl From<SignatureTrustAnswer> for TrustAnchors {
    fn from(answer: SignatureTrustAnswer) -> Self {
        let mut anchors = TrustAnchors::new(
            answer.anchors.into_iter().map(Into::into).collect(),
            answer.missing.into_iter().map(Into::into).collect(),
        );
        anchors.candidates = (!answer.candidates.is_empty()).then_some(answer.candidates);
        anchors.restrictions = (!answer.restrictions.is_empty())
            .then(|| answer.restrictions.into_iter().map(Into::into).collect());
        anchors
    }
}

impl From<SignatureTrustSource> for TrustSource {
    fn from(source: SignatureTrustSource) -> Self {
        use epdf_signature_core::anchors::FromAList;
        match source {
            SignatureTrustSource::App { name } => TrustSource::App { name },
            SignatureTrustSource::EuTrustedList {
                name,
                country,
                provider,
                service,
                service_type,
                publisher_checked,
                issued_at,
                refreshed_at,
            } => TrustSource::EuTrustedList {
                name,
                country,
                provider,
                service,
                service_type,
                from: FromAList { publisher_checked, issued_at, refreshed_at },
            },
            SignatureTrustSource::AdobeApproved {
                name,
                publisher_checked,
                issued_at,
                refreshed_at,
            } => TrustSource::AdobeApproved {
                name,
                from: FromAList { publisher_checked, issued_at, refreshed_at },
            },
            SignatureTrustSource::AdobeEu {
                name,
                country,
                publisher_checked,
                issued_at,
                refreshed_at,
            } => TrustSource::AdobeEu {
                name,
                country,
                from: FromAList { publisher_checked, issued_at, refreshed_at },
            },
            SignatureTrustSource::TrustList { name, list } => TrustSource::TrustList { name, list },
            SignatureTrustSource::Other { name } => TrustSource::Other { name },
        }
    }
}

impl From<SignatureTrustSourceGap> for TrustSourceGap {
    fn from(gap: SignatureTrustSourceGap) -> Self {
        use epdf_signature_core::anchors::GapReason;
        TrustSourceGap {
            source: gap.source.into(),
            reason: match gap.reason {
                SignatureTrustGapReason::NotLoaded => GapReason::NotLoaded,
                SignatureTrustGapReason::OutOfDate => GapReason::OutOfDate,
                SignatureTrustGapReason::NotAuthentic => GapReason::NotAuthentic,
                SignatureTrustGapReason::NotUnderstood => GapReason::NotUnderstood,
                SignatureTrustGapReason::Other => GapReason::Other,
            },
            detail: gap.detail,
        }
    }
}

/// One entry of `trusted_certificates` (`TrustedCertificate`).
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct SignatureTrustedCertificate {
    /// The certificate you trust, DER: a root, or one a root issued.
    pub certificate: Vec<u8>,
    /// What it may vouch for. Absent: all three uses.
    #[uniffi(default = None)]
    pub uses: Option<Vec<SignatureTrustUse>>,
    /// Only these certificates may have signed under it, DER. Absent: any.
    #[uniffi(default = None)]
    pub signers: Option<Vec<Vec<u8>>>,
    /// What a verdict calls this source. Absent: the name in the certificate.
    #[uniffi(default = None)]
    pub name: Option<String>,
}

impl From<SignatureTrustedCertificate> for TrustedCertificate {
    fn from(entry: SignatureTrustedCertificate) -> Self {
        TrustedCertificate {
            certificate: entry.certificate,
            uses: entry.uses.map(|uses| uses.into_iter().map(Into::into).collect()),
            signers: entry.signers,
            name: entry.name,
        }
    }
}

/// Trust that comes from the host and may take a while: a list it fetches,
/// a store it asks. `trust_anchors` is called on the kernel thread, must
/// return at once, and answers through `completion`, from any thread. A
/// provider that fails is a source that couldn't answer: the verdict names
/// it among its gaps, and trust is unknown unless another source vouches.
#[uniffi::export(with_foreign)]
pub trait SignatureTrustProvider: Send + Sync {
    /// The anchors that could end the path of `request.certificate`, each with what it may
    /// vouch for, where it comes from and within which limits.
    fn trust_anchors(
        &self,
        request: SignatureTrustRequest,
        completion: Arc<SignatureTrustCompletion>,
    );
}

/// The answer to one `SignatureTrustProvider::trust_anchors`. The first call
/// wins; dropping it unanswered fails the request with `operation-failed`.
#[derive(uniffi::Object)]
pub struct SignatureTrustCompletion {
    settle: ForeignSettle<TrustAnchors>,
}

#[uniffi::export]
impl SignatureTrustCompletion {
    /// The anchors, and what else the sources said.
    pub fn finish(&self, answer: SignatureTrustAnswer) {
        self.settle.settle(move || Ok(answer.into()));
    }

    /// Fail with a plain error: the source couldn't answer, and `detail` is what the verdict's
    /// gap says.
    pub fn fail(&self, detail: String) {
        self.settle.settle(move || Err(Error::new(detail)));
    }

    /// Fail with the thrown error's name and code.
    pub fn fail_with(&self, failure: HostFailure) {
        self.settle.fail(failure, "signature");
    }
}

/// What a [`SignatureTrustPort`] stands for, kept apart from any thread so
/// the port can cross to the kernel thread and be built there.
enum TrustDescription {
    Legacy(Arc<dyn SignatureTrust>),
    Certificates(Vec<TrustedCertificate>),
    Provider(Arc<dyn SignatureTrustProvider>),
    Combined(Vec<Arc<SignatureTrustPort>>),
    Built(Arc<dyn Fn() -> Rc<dyn TrustPort> + Send + Sync>),
}

/// Trust for checking signatures and timestamps (`TrustPort`): made with
/// `trusted_certificates`, `foreign_trust`, `combine_trust` or
/// `SignatureTrustPort::from_trust`, and set with
/// `ViewerHost::set_signature_trust_port` or
/// `ViewerHost::set_signature_timestamp_trust`.
#[derive(uniffi::Object)]
pub struct SignatureTrustPort {
    description: TrustDescription,
}

#[uniffi::export]
impl SignatureTrustPort {
    /// The anchors of a `SignatureTrust` as a port: each vouches for every use and comes from
    /// the app.
    #[uniffi::constructor]
    pub fn from_trust(trust: Arc<dyn SignatureTrust>) -> Arc<Self> {
        Arc::new(SignatureTrustPort { description: TrustDescription::Legacy(trust) })
    }
}

impl SignatureTrustPort {
    /// A port a Rust host builds itself, on the kernel thread, each time a
    /// registration reads it anew.
    pub fn from_builder(build: Arc<dyn Fn() -> Rc<dyn TrustPort> + Send + Sync>) -> Arc<Self> {
        Arc::new(SignatureTrustPort { description: TrustDescription::Built(build) })
    }

    /// The plugin's port. On the kernel thread; `post` carries a
    /// provider's answers back there.
    pub fn port(&self, post: &KernelPost) -> Rc<dyn TrustPort> {
        match &self.description {
            TrustDescription::Legacy(trust) => trust_port(trust.clone()),
            TrustDescription::Certificates(entries) => {
                epdf_signature_core::anchors::trusted_certificates(entries.clone())
                    .expect("trusted_certificates read every certificate when the port was made")
            }
            TrustDescription::Provider(provider) => {
                Rc::new(ProviderTrust { provider: provider.clone(), post: post.clone() })
            }
            TrustDescription::Combined(ports) => epdf_signature_core::anchors::combine_trust(
                ports.iter().map(|port| port.port(post)).collect(),
            ),
            TrustDescription::Built(build) => build(),
        }
    }
}

/// `trustedCertificates`: a port of your own certificates, each with what it may vouch for
/// and for which signers. An entry without `uses` vouches for every use; one without `name` is
/// called by the name in its certificate. `InvalidArg` for an entry whose certificate can't be
/// read.
#[uniffi::export]
pub fn trusted_certificates(
    entries: Vec<SignatureTrustedCertificate>,
) -> Result<Arc<SignatureTrustPort>, ViewerError> {
    let entries: Vec<TrustedCertificate> = entries.into_iter().map(Into::into).collect();
    // Read once here, so a bad entry fails the call and not a later check.
    epdf_signature_core::anchors::trusted_certificates(entries.clone())?;
    Ok(Arc::new(SignatureTrustPort { description: TrustDescription::Certificates(entries) }))
}

/// `combineTrust`: one port for several. With none, or only ports that name no anchors, trust
/// is unknown. Every anchor keeps its own source, uses and limits; the order decides only which
/// source a verdict names when several vouch. A port that fails is a gap, and the others still
/// answer.
#[uniffi::export]
pub fn combine_trust(ports: Vec<Arc<SignatureTrustPort>>) -> Arc<SignatureTrustPort> {
    Arc::new(SignatureTrustPort { description: TrustDescription::Combined(ports) })
}

/// A port over a host's provider: asked for every signature and every timestamp checked.
#[uniffi::export]
pub fn foreign_trust(provider: Arc<dyn SignatureTrustProvider>) -> Arc<SignatureTrustPort> {
    Arc::new(SignatureTrustPort { description: TrustDescription::Provider(provider) })
}

/// A foreign port's error as the kernel's, its name and code kept.
pub fn kernel_error(error: ViewerError) -> Error {
    match error {
        ViewerError::Kernel { name, code, detail } => {
            let error = Error::named(name, detail);
            match code {
                Some(code) => error.with("code", code),
                None => error,
            }
        }
        ViewerError::Closed => Error::new("[signature] the host port is closed"),
    }
}

/// The plugin's `SignerPort` over a Swift signer. The chain and the claims
/// are read once per signing, when the plugin resolves the port. On the
/// kernel thread; `post` carries the signer's answer back there.
pub fn signer_port(signer: SignerWithClaims, post: KernelPost) -> Result<SignerPort, Error> {
    let SignerWithClaims { signer, claims } = signer;
    let claimed = claims.map_or_else(|| Ok(Vec::new()), |claims| claims.claimed_attributes());
    let claimed_attributes = claimed.map_err(kernel_error)?.into_iter().map(Into::into).collect();
    let certificate_chain = signer.certificate_chain().map_err(kernel_error)?;
    let algorithm = match signer.algorithm() {
        SignatureKeyAlgorithm::RsaPkcs1 => RawAlgorithm::RsaPkcs1,
        SignatureKeyAlgorithm::RsaPss => RawAlgorithm::RsaPss,
        SignatureKeyAlgorithm::Ecdsa => RawAlgorithm::Ecdsa,
    };
    let hash = signer.digest().core();
    Ok(SignerPort::Raw(RawSigner {
        certificate_chain,
        algorithm,
        hash,
        claimed_attributes,
        sign: Rc::new(move |message| {
            let (promise, resolver) = Promise::pending();
            let completion = Arc::new(SignatureSignCompletion {
                settle: ForeignSettle::new(resolver, post.clone(), "a SignatureSigner completion"),
            });
            signer.sign(message, completion);
            promise
        }),
    }))
}

/// The plugin's port over a [`SignatureTrust`]: `anchors()` alone, so each
/// anchor vouches for every use and comes from the app
/// (`certificateAnchorsFor`). The trait has no `trustAnchors` and no
/// `qualification`, and the port says so.
struct ForeignTrust(Arc<dyn SignatureTrust>);

impl TrustPort for ForeignTrust {
    fn anchors(&self) -> Promise<Vec<Vec<u8>>> {
        match self.0.anchors() {
            Ok(anchors) => Promise::resolved(anchors),
            Err(error) => Promise::rejected(kernel_error(error)),
        }
    }

    fn has_trust_anchors(&self) -> bool {
        false
    }

    fn has_qualification(&self) -> bool {
        false
    }
}

/// The plugin's `TrustPort` over Swift anchors.
pub fn trust_port(trust: Arc<dyn SignatureTrust>) -> Rc<dyn TrustPort> {
    Rc::new(ForeignTrust(trust))
}

/// The plugin's port over a [`SignatureTrustProvider`]: `trustAnchors`
/// alone. Its `anchors()` and `timestamp_anchors()` return nothing, as
/// `trustedCertificates`' do: code that knows only those would read an
/// anchor held to limits as one without them.
struct ProviderTrust {
    provider: Arc<dyn SignatureTrustProvider>,
    post: KernelPost,
}

impl TrustPort for ProviderTrust {
    fn anchors(&self) -> Promise<Vec<Vec<u8>>> {
        Promise::resolved(Vec::new())
    }

    fn timestamp_anchors(&self) -> Option<Promise<Vec<Vec<u8>>>> {
        Some(Promise::resolved(Vec::new()))
    }

    fn has_timestamp_anchors(&self) -> bool {
        true
    }

    fn trust_anchors(&self, request: &TrustRequest) -> Option<Promise<TrustAnchors>> {
        let (promise, resolver) = Promise::pending();
        let completion = Arc::new(SignatureTrustCompletion {
            settle: ForeignSettle::new(
                resolver,
                self.post.clone(),
                "a SignatureTrustProvider completion",
            ),
        });
        self.provider.trust_anchors(request.into(), completion);
        Some(promise)
    }

    fn has_trust_anchors(&self) -> bool {
        true
    }

    fn has_qualification(&self) -> bool {
        false
    }
}

/// A `TrustPort` over a host's slot. A live one, the one a host registers,
/// reads the slot each time it is asked (no anchors while it is empty) and
/// keeps the port it built until the slot holds another value, so
/// `resetSettings()` brings back whatever the host set last. A pinned one,
/// what every later trust change registers, answers from the value the slot
/// held when it was made, so a check or a seal that holds it judges against
/// one value across its awaits, and its `has_*` probes agree with the
/// members they stand for whatever the slot holds by then.
pub struct SlotTrust(SlotSource);

enum SlotSource {
    Live {
        slot: SignatureTrustSlot,
        post: KernelPost,
        built: RefCell<Option<(TrustSlotValue, Rc<dyn TrustPort>)>>,
    },
    Pinned(Option<Rc<dyn TrustPort>>),
}

impl SlotTrust {
    /// A live port. On the kernel thread; `post` carries a provider's
    /// answers back there.
    pub fn new(slot: SignatureTrustSlot, post: KernelPost) -> Self {
        SlotTrust(SlotSource::Live { slot, post, built: RefCell::new(None) })
    }

    /// A port pinned to what `slot` holds now. On the kernel thread.
    pub fn pinned(slot: &SignatureTrustSlot, post: &KernelPost) -> Self {
        let value = slot.lock().unwrap().clone();
        SlotTrust(SlotSource::Pinned(value.map(|value| value.port(post))))
    }

    /// The port that answers, `None` for an empty slot.
    fn current(&self) -> Option<Rc<dyn TrustPort>> {
        let (slot, post, built) = match &self.0 {
            SlotSource::Pinned(port) => return port.clone(),
            SlotSource::Live { slot, post, built } => (slot, post, built),
        };
        let value = slot.lock().unwrap().clone()?;
        let mut built = built.borrow_mut();
        if let Some((held, port)) = built.as_ref()
            && held.same(&value)
        {
            return Some(port.clone());
        }
        let port = value.port(post);
        *built = Some((value, port.clone()));
        Some(port)
    }
}

impl TrustPort for SlotTrust {
    fn anchors(&self) -> Promise<Vec<Vec<u8>>> {
        match self.current() {
            Some(port) => port.anchors(),
            None => Promise::resolved(Vec::new()),
        }
    }

    fn timestamp_anchors(&self) -> Option<Promise<Vec<Vec<u8>>>> {
        self.current()?.timestamp_anchors()
    }

    fn has_timestamp_anchors(&self) -> bool {
        self.current().is_some_and(|port| port.has_timestamp_anchors())
    }

    /// An empty slot is no `trust` setting.
    fn is_set(&self) -> bool {
        match &self.0 {
            SlotSource::Live { slot, .. } => slot.lock().unwrap().is_some(),
            SlotSource::Pinned(port) => port.is_some(),
        }
    }

    fn trust_anchors(&self, request: &TrustRequest) -> Option<Promise<TrustAnchors>> {
        self.current()?.trust_anchors(request)
    }

    fn has_trust_anchors(&self) -> bool {
        self.current().is_some_and(|port| port.has_trust_anchors())
    }

    fn qualification(&self, request: &QualificationRequest) -> Option<Promise<Value>> {
        self.current()?.qualification(request)
    }

    fn has_qualification(&self) -> bool {
        self.current().is_some_and(|port| port.has_qualification())
    }
}
