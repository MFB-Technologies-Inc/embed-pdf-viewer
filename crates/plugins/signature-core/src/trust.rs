//! `trust.ts`, and the part of pkijs it hands the work to:
//! `CertificateChainValidationEngine` (pkijs 4.0.1, unchanged in what it
//! decides from 3.4.0), ported rule for rule.
//!
//! A certificate is judged against every anchor that could end its path,
//! each held to its use, its signers, its policies and its periods, and so
//! is every listed key a path passes. Issuers are found through
//! [`crate::issuers`]: one graph per target, within fixed limits.
//! `validatePath` then hands the engine one anchor and the one path the
//! graph lays out to it, the signer LAST, since pkijs validates the last
//! certificate it is handed, and the path that comes back must begin with
//! the signer. One engine rule still decides many outcomes: only the
//! certificates after the first are checked for CA-ness, and every such
//! failure reads "One of intermediate certificates is not a CA
//! certificate".

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use epdf_kernel::Error;
use epdf_kernel::rt::Promise;
use serde_json::{Map, Value, json};

use crate::anchors::{
    AtKind, GapReason, Period, PoliciesOn, TrustAnchor, TrustAnchors, TrustCheck, TrustProblem,
    TrustRequest, TrustSource, TrustSourceGap, TrustUse, anchors_for, certificate_anchors_for,
};
use crate::cert::Certificate;
use crate::der;
use crate::issuers::{
    IssuerGraph, MAX_OFFERED_CERTIFICATES, OfferedCertificates, SearchLimitReached,
    SignatureChecks, name_of, same_name, signed_itself,
};
use crate::oids;
use crate::parse::{Internal, bytes_json, parse_cms_internal};
use crate::qualification::{QualificationRequest, qualification_instant};

/// `TrustPort`: where anchors come from.
pub trait TrustPort {
    fn anchors(&self) -> Promise<Vec<Vec<u8>>>;
    /// `timestampAnchors?()`: anchors for timestamp authorities alone.
    /// `None` when the port has no such member: authorities are then judged
    /// against `anchors()`.
    fn timestamp_anchors(&self) -> Option<Promise<Vec<Vec<u8>>>> {
        None
    }
    /// Whether the port has `timestampAnchors`, asked without calling it:
    /// a port that has it gives a bare anchor only the use it was asked for
    /// ([`crate::anchors::certificate_anchors_for`]). It pairs with
    /// [`TrustPort::timestamp_anchors`]: a port that answers `Some` there says
    /// `true` here, and one that answers `None` says `false`. A debug build
    /// asserts it when the port is asked for timestamp anchors.
    fn has_timestamp_anchors(&self) -> bool {
        false
    }
    /// Whether the port stands for a `trust` setting at all. A host's slot
    /// that holds no trust yet is no setting, as upstream's `trust: null`.
    fn is_set(&self) -> bool {
        true
    }
    /// `trustAnchors?(request)`: the anchors that could end a path, each
    /// with what it may vouch for, where it comes from and within which
    /// limits, the candidates and restrictions the source names, and the
    /// sources that couldn't answer. When present it is asked instead of
    /// `anchors()` and `timestamp_anchors()`. A port that rejects is a
    /// source that couldn't answer.
    fn trust_anchors(&self, request: &TrustRequest) -> Option<Promise<TrustAnchors>> {
        let _ = request;
        None
    }
    /// Whether the port has `trustAnchors`, asked without calling it, for a
    /// check that has no request to call it with (a CMS that can't be read).
    /// It pairs with [`TrustPort::trust_anchors`]: a port that answers `Some`
    /// there says `true` here, and one that answers `None` says `false`.
    /// A debug build asserts the first half when the port is asked.
    fn has_trust_anchors(&self) -> bool {
        false
    }
    /// `qualification?(request)`: what the EU's trusted lists make of a
    /// certificate, a [`crate::qualification::QualificationAnswer`] as JSON.
    /// `None` for a source that isn't such a list. The answer is read as a
    /// host's value: one that rejects, answers for the other use, or isn't
    /// such an answer is a source that couldn't answer
    /// ([`crate::anchors::qualification_for`]).
    fn qualification(&self, request: &QualificationRequest) -> Option<Promise<Value>> {
        let _ = request;
        None
    }
    /// Whether the port has `qualification`, asked without calling it: a
    /// check asks this first and builds no request for a port that says
    /// `false`, and [`crate::anchors::combine_trust`] asks only the ports
    /// that say `true`. The two must agree: a port that answers `Some` from
    /// [`TrustPort::qualification`] says `true` here, and one that answers
    /// `None` says `false`. A port that says `false` is never asked, so its
    /// answer is lost; there is no default, so every port decides. A debug
    /// build asserts the first half when the port is asked.
    fn has_qualification(&self) -> bool;
}

/// `ValidationTime`: now, or a verified RFC 3161 token's time. The token's
/// time is `stampedAt`, read under its older name `genTime` too.
#[derive(Clone, Debug, PartialEq)]
pub enum ValidationTime {
    Now,
    /// A verified RFC 3161 token's time, as an ISO 8601 string.
    Timestamp {
        stamped_at: String,
    },
}

impl ValidationTime {
    /// Read from a caller's `{ kind, stampedAt?, genTime? }`: `stampedAt`
    /// wins when both are given.
    pub fn from_json(value: &Value) -> ValidationTime {
        match value.get("kind").and_then(Value::as_str) {
            Some("timestamp") => {
                let stamped_at = match value.get("stampedAt") {
                    Some(v) if !v.is_null() && !epdf_kernel::is_undefined(v) => v,
                    _ => &value["genTime"],
                };
                ValidationTime::Timestamp {
                    stamped_at: stamped_at.as_str().unwrap_or_default().into(),
                }
            }
            _ => ValidationTime::Now,
        }
    }

    /// `appliedValidationTime`: a timestamp's time under both its names.
    pub fn to_json(&self) -> Value {
        match self {
            ValidationTime::Now => json!({ "kind": "now" }),
            ValidationTime::Timestamp { stamped_at } => json!({
                "kind": "timestamp",
                "stampedAt": stamped_at,
                "genTime": stamped_at,
                "tokenVerified": true,
            }),
        }
    }

    /// `timeOf`: the moment the time names, in epoch milliseconds.
    pub fn time(&self) -> f64 {
        match self {
            ValidationTime::Now => epdf_kernel::rt::now(),
            ValidationTime::Timestamp { stamped_at } => crate::der::date_from_iso(stamped_at),
        }
    }

    /// The time in words, for a reason: "now", or the time a timestamp proves.
    pub fn name(&self) -> String {
        match self {
            ValidationTime::Now => "now".into(),
            ValidationTime::Timestamp { stamped_at } => stamped_at.clone(),
        }
    }

    /// `at.kind`, as a trust request says how its time was set.
    pub fn at_kind(&self) -> AtKind {
        match self {
            ValidationTime::Now => AtKind::Now,
            ValidationTime::Timestamp { .. } => AtKind::Timestamp,
        }
    }
}

/// `TrustStatus`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrustStatus {
    Trusted,
    Untrusted,
    Unknown,
}

impl TrustStatus {
    pub fn name(self) -> &'static str {
        match self {
            TrustStatus::Trusted => "trusted",
            TrustStatus::Untrusted => "untrusted",
            TrustStatus::Unknown => "unknown",
        }
    }
}

/// `TrustVerdict`.
#[derive(Clone, Debug, PartialEq)]
pub struct TrustVerdict {
    pub status: TrustStatus,
    /// Why, when not trusted.
    pub reason: Option<String>,
    /// The validated path, anchor last, when trusted.
    pub path: Option<Vec<Vec<u8>>>,
    /// DER of the certificate whose issuer is missing when no path holds.
    /// The issuer may still establish a withdrawal even if the signer
    /// cannot be trusted for signing.
    pub without_issuer: Option<Vec<u8>>,
    /// Why not, as a value to branch on, when not trusted.
    pub problem: Option<TrustProblem>,
    /// `trustedThrough`: the source of the anchor `path` ends at, when
    /// trusted.
    pub trusted_through: Option<TrustSource>,
    /// The sources that couldn't answer. Empty when every source answered.
    pub gaps: Vec<TrustSourceGap>,
}

impl TrustVerdict {
    /// The verdict as `validateChain` resolves it: `gaps` always, the rest
    /// when present.
    pub fn to_json(&self) -> Value {
        let mut out = Map::new();
        out.insert("status".into(), json!(self.status.name()));
        if let Some(reason) = &self.reason {
            out.insert("reason".into(), json!(reason));
        }
        if let Some(path) = &self.path {
            out.insert("path".into(), path.iter().map(|c| bytes_json(c)).collect());
        }
        if let Some(der) = &self.without_issuer {
            out.insert("withoutIssuer".into(), bytes_json(der));
        }
        if let Some(problem) = self.problem {
            out.insert("problem".into(), json!(problem.name()));
        }
        if let Some(source) = &self.trusted_through {
            out.insert("trustedThrough".into(), json!(source));
        }
        out.insert("gaps".into(), json!(self.gaps));
        Value::Object(out)
    }
}

/// `HeldPath`: a path that holds to one anchor, within the anchor's use and
/// limits.
#[derive(Clone, Debug, PartialEq)]
pub struct HeldPath {
    /// The validated certificates (DER): the one judged first, the anchor
    /// last.
    pub path: Vec<Vec<u8>>,
    /// The certificates to ask whether one was withdrawn, the one judged
    /// first: the path itself, or, for a certificate trusted as it is, that
    /// certificate and its issuer. `None` when nobody can be asked: a
    /// certificate trusted as it is whose issuer isn't at hand.
    pub asked: Option<Vec<Vec<u8>>>,
    pub source: TrustSource,
}

/// `ChainJudgement`: a certificate judged against every anchor that could
/// end its path.
#[derive(Clone, Debug, PartialEq)]
pub struct ChainJudgement {
    pub status: TrustStatus,
    pub reason: Option<String>,
    /// The first path that holds, in the order of the sources.
    pub path: Option<Vec<Vec<u8>>>,
    /// DER of a certificate whose issuer is not at hand: one on the way up
    /// whose issuer was not found, or a certificate trusted as it is whose
    /// issuer nobody could ask.
    pub without_issuer: Option<Vec<u8>>,
    pub problem: Option<TrustProblem>,
    pub trusted_through: Option<TrustSource>,
    pub gaps: Vec<TrustSourceGap>,
    /// Every path that holds, in the order of the sources: each anchor that
    /// vouches gives one. A certificate refused for itself keeps the paths
    /// that would have vouched for it.
    pub paths: Vec<HeldPath>,
}

impl ChainJudgement {
    /// What `validateChain` makes of it: `withoutIssuer` only when no path
    /// held.
    pub fn verdict(&self) -> TrustVerdict {
        TrustVerdict {
            status: self.status,
            reason: self.reason.clone(),
            path: self.path.clone(),
            without_issuer: self.without_issuer.clone().filter(|_| self.paths.is_empty()),
            problem: self.problem,
            trusted_through: self.trusted_through.clone(),
            gaps: self.gaps.clone(),
        }
    }

    /// Every member, for a vector: `status`, then `reason`, `path` and
    /// `withoutIssuer` when present, then `problem`, `trustedThrough`,
    /// `gaps` and `paths`.
    pub fn to_json(&self) -> Value {
        let mut out = Map::new();
        out.insert("status".into(), json!(self.status.name()));
        if let Some(reason) = &self.reason {
            out.insert("reason".into(), json!(reason));
        }
        if let Some(path) = &self.path {
            out.insert("path".into(), path.iter().map(|c| bytes_json(c)).collect());
        }
        if let Some(der) = &self.without_issuer {
            out.insert("withoutIssuer".into(), bytes_json(der));
        }
        out.insert("problem".into(), json!(self.problem.map(TrustProblem::name)));
        out.insert("trustedThrough".into(), json!(self.trusted_through));
        out.insert("gaps".into(), json!(self.gaps));
        let paths: Vec<Value> = self
            .paths
            .iter()
            .map(|held| {
                json!({
                    "path": held.path.iter().map(|c| bytes_json(c)).collect::<Vec<_>>(),
                    "asked": held.asked.as_ref().map(|asked| asked.iter().map(|c| bytes_json(c)).collect::<Vec<_>>()),
                    "source": held.source,
                })
            })
            .collect();
        out.insert("paths".into(), Value::Array(paths));
        Value::Object(out)
    }
}

/// A CMS as `validateChain` takes it: bytes, or an earlier parse.
#[derive(Clone)]
pub enum CmsInput {
    Bytes(Vec<u8>),
    Parsed(Rc<Internal>),
}

const NO_ANCHORS: &str = "no trust anchors configured";

/// `validateChain`: build and validate the certificate path from the CMS's
/// signer to one of the port's anchors at `at`. No port or only empty bare
/// certificate lists give `unknown`. An explicit empty `trustAnchors()`
/// answer gives `untrusted`, and so does a signer whose certificate isn't
/// made for signing documents, whatever the anchors say. The signer is
/// judged for `signatures`.
pub async fn validate_chain(
    cms: CmsInput,
    trust: Option<Rc<dyn TrustPort>>,
    at: ValidationTime,
) -> Result<TrustVerdict, Error> {
    let judged = validate_chain_among(
        cms,
        trust,
        &at,
        &[],
        &SignatureChecks::new(),
        &TrustCheck::new(),
        TrustUse::Signatures,
    )
    .await?;
    Ok(judged.verdict())
}

/// `validateChainAmong`: [`validate_chain`] with more certificates a path
/// may pass through: those a document's validation data holds, so a path
/// can be built from the file when the CMS leaves an issuer out. They are
/// candidates and nothing more. `checks` are those already made in the
/// same validation, and how many more may be. `trust_check` is what every
/// request of this check carries to the port. `use` is `certification` for
/// a document's certification, and `signatures` for any other signature.
pub async fn validate_chain_among(
    cms: CmsInput,
    trust: Option<Rc<dyn TrustPort>>,
    at: &ValidationTime,
    known: &[Certificate],
    checks: &SignatureChecks,
    trust_check: &TrustCheck,
    r#use: TrustUse,
) -> Result<ChainJudgement, Error> {
    let Some(trust) = trust else { return Ok(unconfigured(NO_ANCHORS.into())) };
    let internal = match cms {
        CmsInput::Parsed(internal) => internal,
        CmsInput::Bytes(bytes) => match parse_cms_internal(&bytes) {
            Ok(internal) => Rc::new(internal),
            Err(error) => {
                // No certificate to ask about. A port of the older kind that
                // has no anchors still says so.
                if !trust.has_trust_anchors() {
                    let answer = certificate_anchors_for(&trust, r#use).await;
                    if let Some(reason) = answer.unconfigured {
                        return Ok(unconfigured(reason));
                    }
                    if !answer.answer.missing.is_empty() {
                        return Ok(unavailable(answer.answer.missing));
                    }
                }
                return Ok(refused(
                    TrustProblem::Other,
                    error.message().to_string(),
                    Vec::new(),
                    Vec::new(),
                ));
            }
        },
    };
    let signer = &internal.signer_certificate;
    let candidates: Vec<&Certificate> = internal.certificates.iter().chain(known).collect();
    judge_certificate(Judge {
        target: signer,
        candidates,
        trust: &trust,
        trust_check,
        at: at.time(),
        at_kind: at.at_kind(),
        r#use,
        stamped_at: None,
        checks,
        refusal: signing_purpose_problem(signer)
            .map(|reason| (TrustProblem::NotForSigning, reason.to_string())),
    })
    .await
}

/// What `validateTimestampAuthority` takes.
pub struct TimestampAuthorityInput<'a> {
    /// The token with its authority's certificate.
    pub token: &'a Internal,
    /// Certificates of the signature the token sits in: an issuer may be
    /// among them.
    pub certificates: &'a [Certificate],
    pub trust: Option<Rc<dyn TrustPort>>,
    /// What every request of this check carries to the port. `None`: a
    /// check of its own.
    pub trust_check: Option<TrustCheck>,
    /// `None`: now.
    pub at: Option<ValidationTime>,
    /// The time the token asserts, in epoch milliseconds.
    pub gen_time: f64,
    /// Checks already made in the same validation, and how many more may
    /// be. `None`: a validation of its own.
    pub checks: Option<&'a SignatureChecks>,
}

/// `validateTimestampAuthority`: is a token's authority one the port trusts
/// to say what time it was? Its certificate must be made for timestamping
/// and nothing else, in a critical extension (RFC 3161 §2.3); the token
/// must be dated inside that certificate's validity; and the certificate
/// must be one of the port's timestamp anchors or lead to one, valid at
/// `at`.
///
/// A certificate that is itself an anchor is trusted without a path: that
/// is what listing it means, and a self-signed authority has no other way
/// to be trusted. Whether it was withdrawn is asked of its issuer, when the
/// issuer's certificate is at hand.
pub async fn validate_timestamp_authority(
    input: TimestampAuthorityInput<'_>,
) -> Result<ChainJudgement, Error> {
    let Some(trust) = input.trust else { return Ok(unconfigured(NO_ANCHORS.into())) };
    let authority = &input.token.signer_certificate;
    let at = input.at.unwrap_or(ValidationTime::Now);
    let gen_time = input.gen_time;
    let refusal = if matches!(at, ValidationTime::Timestamp { .. }) && gen_time > at.time() {
        Some((TrustProblem::OutsideDates, "the token is dated after the proof that covers it"))
    } else if let Some(purpose) = timestamping_purpose_problem(authority) {
        Some((TrustProblem::NotForTimestamping, purpose))
    } else if !valid_at(authority, gen_time) {
        Some((
            TrustProblem::OutsideDates,
            "the token is dated outside its authority certificate's validity",
        ))
    } else {
        None
    };
    let own_checks = SignatureChecks::new();
    let candidates: Vec<&Certificate> =
        input.token.certificates.iter().chain(input.certificates).collect();
    judge_certificate(Judge {
        target: authority,
        candidates,
        trust: &trust,
        trust_check: &input.trust_check.unwrap_or_default(),
        at: at.time(),
        at_kind: at.at_kind(),
        r#use: TrustUse::Timestamps,
        stamped_at: Some(gen_time),
        checks: input.checks.unwrap_or(&own_checks),
        refusal: refusal.map(|(problem, reason)| (problem, reason.to_string())),
    })
    .await
}

/// `validAt`. A date pkijs could not read compares false either way.
fn valid_at(certificate: &Certificate, at: f64) -> bool {
    certificate.not_before <= at && at <= certificate.not_after
}

/// The purposes an extended key usage names, as pkijs's `keyPurposes`.
fn key_purposes(certificate: &Certificate) -> Option<Vec<String>> {
    let extension = certificate.extension(oids::EXTENDED_KEY_USAGE)?;
    Some(
        extension
            .parsed()
            .filter(|n| n.is_sequence())
            .map(|n| n.children.iter().filter_map(|c| c.oid()).collect())
            .unwrap_or_default(),
    )
}

/// `timestampingPurposeProblem`.
fn timestamping_purpose_problem(certificate: &Certificate) -> Option<&'static str> {
    let Some(extension) = certificate.extension(oids::EXTENDED_KEY_USAGE) else {
        return Some(
            "the authority's certificate has no extended key usage, so it is not made for timestamping",
        );
    };
    let purposes = key_purposes(certificate).unwrap_or_default();
    if !purposes.iter().any(|p| p == oids::TIME_STAMPING) {
        return Some("the authority's certificate does not allow timestamping");
    }
    if purposes.len() > 1 {
        return Some("the authority's certificate allows other uses besides timestamping");
    }
    if !extension.critical {
        return Some(
            "the authority's certificate does not mark its timestamping purpose as critical",
        );
    }
    None
}

/// `SIGNING_PURPOSES`: the extended key usage purposes that fit signing a
/// document.
pub const SIGNING_PURPOSES: [&str; 5] = [
    oids::DOCUMENT_SIGNING,
    oids::ADOBE_AUTHENTIC_DOCUMENTS,
    oids::MICROSOFT_DOCUMENT_SIGNING,
    oids::EMAIL_PROTECTION,
    oids::ANY_EXTENDED_KEY_USAGE,
];

/// `signingPurposeProblem`: why a certificate may not sign documents, or
/// `None` when it may. Its key usage, when it has one, must allow
/// `digitalSignature` or `nonRepudiation` (RFC 5280 §4.2.1.3). Its extended
/// key usage, when it has one, must name a purpose that fits signing a
/// document, among any others. A certificate without one of the two isn't
/// limited by it.
pub fn signing_purpose_problem(certificate: &Certificate) -> Option<&'static str> {
    if let Some(usage) = certificate.extension(oids::KEY_USAGE) {
        // digitalSignature is the first bit and nonRepudiation the second.
        let bits = usage.parsed().map(|n| n.bits()).unwrap_or_default();
        if bits.first().is_none_or(|&first| first & 0xc0 == 0) {
            return Some("the signer's certificate has a key usage that doesn't allow signing");
        }
    }
    if let Some(purposes) = key_purposes(certificate)
        && !purposes.iter().any(|p| SIGNING_PURPOSES.contains(&p.as_str()))
    {
        return Some(
            "the signer's certificate has an extended key usage that doesn't include signing documents",
        );
    }
    None
}

/// `FAILURE_RANK`: why a path doesn't hold, from the worst-fitting answer
/// to the most specific one.
pub fn failure_rank(problem: TrustProblem) -> u8 {
    match problem {
        TrustProblem::NoneConfigured
        | TrustProblem::SourceUnavailable
        | TrustProblem::SourceOutOfDate => 0,
        TrustProblem::NoPath => 1,
        TrustProblem::Other | TrustProblem::NotForSigning | TrustProblem::NotForTimestamping => 2,
        TrustProblem::OutsideDates => 3,
        TrustProblem::OutsideLimits => 4,
    }
}

/// `Attempt`: a path that holds, or why it doesn't. `chain` is the same
/// certificates as `path`, as positions in the pool.
#[derive(Clone)]
enum Attempt {
    Held { path: Vec<Vec<u8>>, chain: Vec<usize>, asked: Option<Vec<Vec<u8>>> },
    Failed { problem: TrustProblem, reason: String },
}

/// The target's position in a judgement's pool.
const TARGET: usize = 0;

/// What `judgeCertificate` takes.
struct Judge<'a> {
    target: &'a Certificate,
    candidates: Vec<&'a Certificate>,
    trust: &'a Rc<dyn TrustPort>,
    trust_check: &'a TrustCheck,
    at: f64,
    at_kind: AtKind,
    r#use: TrustUse,
    /// A timestamp service must also have counted when it issued the token.
    stamped_at: Option<f64>,
    checks: &'a SignatureChecks,
    /// Why the certificate can't be trusted whatever the anchors say.
    refusal: Option<(TrustProblem, String)>,
}

/// The offered limit's reason.
fn offered_limit() -> String {
    format!(
        "more than {MAX_OFFERED_CERTIFICATES} certificates are offered for its path: too many to check"
    )
}

/// `toISOString`'s `RangeError` for a time that isn't one.
fn invalid_time() -> Error {
    Error::named("RangeError", "Invalid time value")
}

/// `judgeCertificate`: judge each endpoint in source order. A path must
/// meet the endpoint's limits and those of every listed key along the way.
/// The first valid path supplies the displayed source. Without a valid
/// path, a missing source gives `unknown`, otherwise `untrusted`.
///
/// A `refusal` makes it `untrusted` whatever the anchors say. The paths are
/// still searched, so the judgement keeps the paths that hold, for whether
/// a certificate on them was withdrawn, and the gaps of sources that
/// couldn't be read.
async fn judge_certificate(input: Judge<'_>) -> Result<ChainJudgement, Error> {
    let Judge { target, at, r#use, checks, .. } = input;
    let others = others_than(target, input.candidates);
    if others.len() > MAX_OFFERED_CERTIFICATES {
        return Ok(beyond_limits(offered_limit(), Vec::new()));
    }
    let request = TrustRequest {
        r#use,
        at: der::iso_string(at).ok_or_else(invalid_time)?,
        at_kind: input.at_kind,
        check: input.trust_check.clone(),
        certificate: target.raw.clone(),
        candidates: others.iter().map(|c| c.raw.clone()).collect(),
    };
    let answer = anchors_for(input.trust, &request).await;
    if let Some(reason) = answer.unconfigured {
        return Ok(unconfigured(reason));
    }
    let TrustAnchors { anchors: listed, missing, candidates, restrictions, .. } = answer.answer;
    let mut gaps = missing;
    let named: Vec<Certificate> = candidates
        .unwrap_or_default()
        .iter()
        .filter_map(|der| Certificate::from_ber(der).ok())
        .collect();
    let passable = if named.is_empty() {
        others
    } else {
        others_than(target, others.into_iter().chain(&named))
    };
    if passable.len() > MAX_OFFERED_CERTIFICATES {
        return Ok(beyond_limits(offered_limit(), gaps));
    }

    let mut anchors: Vec<(&TrustAnchor, Certificate)> = Vec::new();
    for anchor in &listed {
        match Certificate::from_ber(&anchor.certificate) {
            Ok(certificate) => anchors.push((anchor, certificate)),
            Err(error) => gaps.push(not_understood(
                &anchor.source,
                format!("an anchor is not a certificate that can be read: {}", error.message),
            )),
        }
    }
    let restrictions = restrictions.unwrap_or_default();
    let mut limited: Vec<(&TrustAnchor, Certificate)> = Vec::new();
    for restriction in &restrictions {
        match Certificate::from_ber(&restriction.certificate) {
            Ok(certificate) => limited.push((restriction, certificate)),
            Err(error) => gaps.push(not_understood(
                &restriction.source,
                format!("a certificate it limits paths through can't be read: {}", error.message),
            )),
        }
    }

    // An issuing anchor can also be an intermediate. Its limits follow its
    // key.
    let anchors_by_key = by_public_key(anchors.iter());
    let listed_by_key = if limited.is_empty() {
        anchors_by_key.clone()
    } else {
        by_public_key(anchors.iter().chain(&limited))
    };
    // pkijs compares certificates by identity: positions in `pool`, the
    // target first, then each anchor as its own parse, then the others.
    let mut pool: Vec<Certificate> = Vec::with_capacity(1 + anchors.len() + passable.len());
    pool.push(target.clone());
    pool.extend(anchors.iter().map(|(_, certificate)| certificate.clone()));
    let supplied: Vec<usize> = (1..pool.len()).collect();
    pool.extend(passable.iter().map(|certificate| (*certificate).clone()));
    let passable: Vec<usize> = (supplied.len() + 1..pool.len()).collect();
    let pool = pool;

    let lookup = OfferedCertificates::new(
        &pool,
        &supplied.iter().chain(&passable).copied().collect::<Vec<_>>(),
        HashSet::new(),
    );
    let reached = lookup.reached_from(TARGET);
    let mut issuers: Vec<usize> =
        supplied.iter().copied().filter(|a| reached.contains(a)).collect();
    issuers.sort_by(|&a, &b| crate::cms::der_order(&pool[a].raw, &pool[b].raw));
    let mut seen: HashSet<&[u8]> = HashSet::new();
    let offered_ids: Vec<usize> = passable
        .iter()
        .chain(&issuers)
        .copied()
        .filter(|&id| pool[id].raw != target.raw && seen.insert(pool[id].raw.as_slice()))
        .collect();
    let offered = OfferedCertificates::new(&pool, &offered_ids, issuers.iter().copied().collect());

    // Who issued whom is the same whichever anchor a path ends at: it is
    // found once.
    let mut graph: Option<IssuerGraph> = None;
    let mut attempts: HashMap<&[u8], Attempt> = HashMap::new();
    let mut paths: Vec<HeldPath> = Vec::new();
    let mut failures: Vec<(TrustProblem, String)> = Vec::new();
    let searched = (|| -> Result<(), SearchLimitReached> {
        for (index, (anchor, _)) in anchors.iter().enumerate() {
            let position = index + 1;
            let is_target = anchor.certificate == target.raw;
            if !is_target && !reached.contains(&position) {
                continue;
            }
            let attempt = match attempts.get(anchor.certificate.as_slice()) {
                Some(attempt) => attempt.clone(),
                None => {
                    let attempt =
                        attempt_path(&pool, &offered, position, at, r#use, checks, &mut graph)?;
                    attempts.insert(anchor.certificate.as_slice(), attempt.clone());
                    attempt
                }
            };
            let (path, chain, asked) = match attempt {
                Attempt::Held { path, chain, asked } => (path, chain, asked),
                Attempt::Failed { problem, reason } => {
                    failures.push((problem, reason));
                    continue;
                }
            };
            let chain: Vec<&Certificate> = chain.iter().map(|&id| &pool[id]).collect();
            let mut outside = limit_problem(anchor, &chain, r#use, at)
                .or_else(|| passed_limit_problem(&listed_by_key, &chain, r#use, at));
            if let (None, Some(issued)) = (&outside, input.stamped_at) {
                // A list can have separate records at issuance and
                // validation. The same DER anchor must vouch for this path
                // under all the limits of a record at each date.
                let records = &anchors_by_key[&public_key_of(&pool[position])];
                if !records.iter().any(|record| {
                    record.certificate == anchor.certificate
                        && limit_problem(record, &chain, r#use, issued).is_none()
                }) {
                    outside = limit_problem(anchor, &chain, r#use, issued);
                }
                if outside.is_none() {
                    outside = passed_limit_problem(&listed_by_key, &chain, r#use, issued);
                }
            }
            if let Some(reason) = outside {
                failures.push((TrustProblem::OutsideLimits, reason));
                continue;
            }
            paths.push(HeldPath { path, asked, source: anchor.source.clone() });
        }
        Ok(())
    })();
    if let Err(limit) = searched {
        return Ok(beyond_limits(limit.0, distinct_gaps(gaps)));
    }

    let missing = distinct_gaps(gaps);
    let refusal = input.refusal;
    if !paths.is_empty() {
        if let Some((problem, reason)) = refusal {
            return Ok(refused(problem, reason, missing, paths));
        }
        let unasked = paths.iter().any(|held| held.asked.is_none());
        return Ok(ChainJudgement {
            status: TrustStatus::Trusted,
            reason: None,
            path: Some(paths[0].path.clone()),
            without_issuer: unasked.then(|| target.raw.clone()),
            problem: None,
            trusted_through: Some(paths[0].source.clone()),
            gaps: missing,
            paths,
        });
    }

    let worst =
        failures.iter().fold(None, |best: Option<&(TrustProblem, String)>, failure| match best {
            Some(best) if failure_rank(failure.0) <= failure_rank(best.0) => Some(best),
            _ => Some(failure),
        });
    // An issuer that isn't at hand may be fetched, and then a path may hold.
    let orphan = match worst {
        None | Some((TrustProblem::NoPath, _)) => {
            first_without_issuer(TARGET, &supplied.iter().copied().collect(), &lookup)
        }
        Some(_) => None,
    };
    let without_issuer = orphan.map(|orphan| pool[orphan].raw.clone());
    if let Some((problem, reason)) = refusal {
        // A missing issuer can still prove a signer's withdrawal. A refused
        // timestamp authority cannot establish a time, so there is no
        // reason to fetch its issuer.
        return Ok(ChainJudgement {
            without_issuer: without_issuer.filter(|_| r#use != TrustUse::Timestamps),
            ..refused(problem, reason, missing, Vec::new())
        });
    }
    if !missing.is_empty() {
        return Ok(ChainJudgement { without_issuer, ..unavailable(missing) });
    }
    let direct = attempts.get(target.raw.as_slice());
    let reason = match (orphan, direct) {
        (Some(_), Some(Attempt::Failed { reason, .. })) => reason.clone(),
        (Some(orphan), _) => {
            format!("no certificate was found that issued \"{}\"", name_of(&pool[orphan]))
        }
        (None, _) => worst
            .map_or("the certificate does not lead to one you trust", |(_, reason)| reason)
            .to_string(),
    };
    Ok(ChainJudgement {
        status: TrustStatus::Untrusted,
        reason: Some(reason),
        path: None,
        without_issuer,
        problem: Some(worst.map_or(TrustProblem::NoPath, |(problem, _)| *problem)),
        trusted_through: None,
        gaps: Vec::new(),
        paths: Vec::new(),
    })
}

/// A gap for a listed certificate that can't be read.
fn not_understood(source: &TrustSource, detail: String) -> TrustSourceGap {
    TrustSourceGap {
        source: source.clone(),
        reason: GapReason::NotUnderstood,
        detail: Some(detail),
    }
}

/// `unavailable`: nothing that answered vouches, and a source couldn't
/// answer.
fn unavailable(missing: Vec<TrustSourceGap>) -> ChainJudgement {
    let out_of_date = missing.iter().all(|gap| gap.reason == GapReason::OutOfDate);
    let words: Vec<String> = missing.iter().map(gap_in_words).collect();
    ChainJudgement {
        status: TrustStatus::Unknown,
        reason: Some(format!("nothing that answered vouches for it, and {}", words.join("; "))),
        path: None,
        without_issuer: None,
        problem: Some(if out_of_date {
            TrustProblem::SourceOutOfDate
        } else {
            TrustProblem::SourceUnavailable
        }),
        trusted_through: None,
        gaps: missing,
        paths: Vec::new(),
    }
}

/// `beyondLimits`: the search stopped at one of its limits, set by what a
/// file offers: nothing is known about the certificate, and the reason says
/// which limit.
pub(crate) fn beyond_limits(reason: String, gaps: Vec<TrustSourceGap>) -> ChainJudgement {
    ChainJudgement {
        status: TrustStatus::Unknown,
        reason: Some(reason),
        path: None,
        without_issuer: None,
        problem: Some(TrustProblem::Other),
        trusted_through: None,
        gaps,
        paths: Vec::new(),
    }
}

/// `unconfigured`: nothing to judge against: no port, or one of the older
/// kind with no anchors for this.
fn unconfigured(reason: String) -> ChainJudgement {
    ChainJudgement {
        problem: Some(TrustProblem::NoneConfigured),
        gaps: Vec::new(),
        ..beyond_limits(reason, Vec::new())
    }
}

/// `refused`: not trusted, whatever the anchors: the certificate itself is
/// why. `paths` are those that would have vouched for it.
fn refused(
    problem: TrustProblem,
    reason: String,
    gaps: Vec<TrustSourceGap>,
    paths: Vec<HeldPath>,
) -> ChainJudgement {
    ChainJudgement {
        status: TrustStatus::Untrusted,
        reason: Some(reason),
        path: None,
        without_issuer: None,
        problem: Some(problem),
        trusted_through: None,
        gaps,
        paths,
    }
}

/// `attemptPath`: does a path lead from the target to `anchor`, valid at
/// `at`? A certificate that is the anchor itself is trusted as it is, with
/// no path to check: that is what listing it means, so it needn't be a
/// certificate authority. A signer's must have signed itself, since a
/// certificate somebody issued, trusted with no issuer, has nobody to say
/// whether it was withdrawn.
fn attempt_path<'a>(
    pool: &'a [Certificate],
    offered: &OfferedCertificates<'a>,
    anchor: usize,
    at: f64,
    r#use: TrustUse,
    checks: &SignatureChecks,
    graph: &mut Option<IssuerGraph<'a>>,
) -> Result<Attempt, SearchLimitReached> {
    let target = &pool[TARGET];
    if pool[anchor].raw != target.raw {
        let graph = match graph {
            Some(graph) => graph,
            None => graph.insert(IssuerGraph::of(TARGET, offered, checks)?),
        };
        return Ok(validate_path(pool, anchor, &graph.path_to(TARGET, anchor), at));
    }
    let signer = r#use != TrustUse::Timestamps;
    if signer && !signed_itself(target, checks)? {
        return Ok(Attempt::Failed {
            problem: TrustProblem::NoPath,
            reason: format!(
                "\"{}\" is trusted without the certificate that issued it, so nobody could say whether it was withdrawn: trust its issuer, with this certificate as its signer",
                name_of(target)
            ),
        });
    }
    if !valid_at(target, at) {
        return Ok(Attempt::Failed {
            problem: TrustProblem::OutsideDates,
            reason: format!(
                "the {} certificate is not valid at the time it is judged",
                if signer { "signer's" } else { "authority's" }
            ),
        });
    }
    if !signer {
        return Ok(Attempt::Held {
            path: vec![target.raw.clone()],
            chain: vec![TARGET],
            asked: asked_as_it_is(offered, checks)?,
        });
    }
    // A signer that signed itself is in its path twice: as the signer's and
    // as the one trusted. Nobody issued it, so there is nobody to ask.
    Ok(Attempt::Held {
        path: vec![target.raw.clone(), target.raw.clone()],
        chain: vec![TARGET, TARGET],
        asked: Some(vec![target.raw.clone(), target.raw.clone()]),
    })
}

/// `askedAsItIs`: what to ask about the target trusted as it is: nothing
/// more, when it signed itself; it and its issuer, when the issuer's
/// certificate is at hand and its key signed this one; `None` when nobody
/// can be asked.
fn asked_as_it_is(
    offered: &OfferedCertificates,
    checks: &SignatureChecks,
) -> Result<Option<Vec<Vec<u8>>>, SearchLimitReached> {
    let pool = offered.pool();
    let target = &pool[TARGET];
    if signed_itself(target, checks)? {
        return Ok(Some(vec![target.raw.clone()]));
    }
    for candidate in offered.named_as_issuer_of(TARGET)? {
        if checks.signed_by(target, &pool[candidate])? {
            return Ok(Some(vec![target.raw.clone(), pool[candidate].raw.clone()]));
        }
    }
    Ok(None)
}

/// `limitProblem`: why `anchor` doesn't vouch for the path `chain` (the one
/// judged first, the anchor last) at `at`, or `None` when it does: its use,
/// its signers, its policies, its periods.
pub(crate) fn limit_problem(
    anchor: &TrustAnchor,
    chain: &[&Certificate],
    r#use: TrustUse,
    at: f64,
) -> Option<String> {
    let source = format!("\"{}\"", anchor.source.name());
    let signer = chain[0];
    if !anchor.uses.contains(&r#use) {
        return Some(format!("{source} is not trusted for {}", r#use.name()));
    }
    if let Some(signers) = &anchor.signers
        && !signers.contains(&signer.raw)
    {
        return Some(format!(
            "{source} vouches only for the certificates it names, and \"{}\" is not one of them",
            name_of(signer)
        ));
    }
    if let Some(policies) = &anchor.policies
        && !policy_holds(policies, anchor.policies_on.unwrap_or_default(), chain)
    {
        return Some(format!(
            "\"{}\" was not issued under a policy {source} accepts",
            name_of(signer)
        ));
    }
    if let Some(periods) = &anchor.periods
        && !periods.iter().any(|period| within(period, at))
    {
        return Some(format!(
            "{source} did not count at {}",
            der::iso_string(at).unwrap_or_default()
        ));
    }
    None
}

/// `passedLimitProblem`: why a path that holds within its anchor's limits
/// is still outside those of a certificate it passes, or `None`. Each
/// certificate on the way is held to every listed one with the same public
/// key, whatever its name or source, as if the path ended there. The
/// anchor's own key is left out: a statement that ends the path vouches on
/// its own, and so does each other statement about the same key.
pub(crate) fn passed_limit_problem(
    listed_by_key: &HashMap<String, Vec<&TrustAnchor>>,
    chain: &[&Certificate],
    r#use: TrustUse,
    at: f64,
) -> Option<String> {
    let end = public_key_of(chain[chain.len() - 1]);
    for index in 0..chain.len() - 1 {
        let key = public_key_of(chain[index]);
        if key == end {
            continue;
        }
        let Some(entries) = listed_by_key.get(&key) else { continue };
        let prefix = &chain[..=index];
        for listed in entries {
            if let Some(problem) = limit_problem(listed, prefix, r#use, at) {
                return Some(problem);
            }
        }
    }
    None
}

/// `byPublicKey`: the listed certificates by their public key, as
/// [`public_key_of`] gives it.
fn by_public_key<'a, 'b: 'a>(
    listed: impl Iterator<Item = &'a (&'b TrustAnchor, Certificate)>,
) -> HashMap<String, Vec<&'b TrustAnchor>> {
    let mut by_key: HashMap<String, Vec<&TrustAnchor>> = HashMap::new();
    for (anchor, certificate) in listed {
        by_key.entry(public_key_of(certificate)).or_default().push(anchor);
    }
    by_key
}

/// `publicKeyOf`: a certificate's public key, as hex: the key itself,
/// without the algorithm around it, so two encodings of the same key are
/// one.
fn public_key_of(certificate: &Certificate) -> String {
    certificate.spki.key.iter().map(|b| format!("{b:02x}")).collect()
}

/// `ANY_POLICY`.
pub const ANY_POLICY: &str = "2.5.29.32.0";

/// `policyHolds`: does one of `policies` hold for `chain`? The certificate
/// that signed must name it; with `path`, so must every certificate between
/// it and the anchor, where "any policy" counts too.
pub(crate) fn policy_holds(policies: &[String], on: PoliciesOn, chain: &[&Certificate]) -> bool {
    let between: &[&Certificate] =
        if on == PoliciesOn::Path && chain.len() > 1 { &chain[1..chain.len() - 1] } else { &[] };
    let signer = policies_of(chain[0]);
    policies.iter().any(|policy| {
        signer.contains(policy)
            && between.iter().all(|certificate| {
                let named = policies_of(certificate);
                named.contains(policy) || named.iter().any(|p| p == ANY_POLICY)
            })
    })
}

/// `policiesOf`: the policies (OIDs) a certificate is issued under.
fn policies_of(certificate: &Certificate) -> Vec<String> {
    certificate
        .extension(oids::CERTIFICATE_POLICIES)
        .and_then(|extension| extension.parsed())
        .filter(|n| n.is_sequence())
        .map(|n| {
            n.children
                .iter()
                .filter_map(|info| info.children.first().and_then(|o| o.oid()))
                .collect()
        })
        .unwrap_or_default()
}

/// `within`: `from <= at < until`, an `until` of `null` having no end. An
/// absent `until` is `Date.parse(undefined)`, `NaN`, so the period never
/// counts.
fn within(period: &Period, at: f64) -> bool {
    let from = der::date_from_iso(&period.from);
    let until = match &period.until {
        None => f64::NAN,
        Some(None) => f64::INFINITY,
        Some(Some(until)) => der::date_from_iso(until),
    };
    from <= at && at < until
}

/// `othersThan`: the candidates, each once, without `target`: a certificate
/// may be offered twice, by the CMS and by the document's validation data.
fn others_than<'a>(
    target: &Certificate,
    candidates: impl IntoIterator<Item = &'a Certificate>,
) -> Vec<&'a Certificate> {
    let mut seen: HashSet<&[u8]> = HashSet::new();
    candidates
        .into_iter()
        .filter(|c| c.raw != target.raw && seen.insert(c.raw.as_slice()))
        .collect()
}

/// `distinctGaps`: each gap once: combined ports can repeat one.
fn distinct_gaps(gaps: Vec<TrustSourceGap>) -> Vec<TrustSourceGap> {
    let mut seen = HashSet::new();
    gaps.into_iter()
        .filter(|gap| {
            seen.insert((
                gap.source.kind(),
                gap.source.name().to_string(),
                gap.reason.name(),
                gap.detail.clone(),
            ))
        })
        .collect()
}

/// `gapInWords`.
fn gap_in_words(gap: &TrustSourceGap) -> String {
    let detail = gap.detail.as_deref().filter(|d| !d.is_empty());
    format!(
        "\"{}\" could not answer ({}{})",
        gap.source.name(),
        gap.reason.name(),
        detail.map(|d| format!(": {d}")).unwrap_or_default()
    )
}

/// `problemOfCode`: why a path didn't hold, from pkijs's result code.
pub(crate) fn problem_of_code(code: i32, message: &str) -> TrustProblem {
    match code {
        8 => TrustProblem::OutsideDates,
        9 | 10 | 60 | 97 => TrustProblem::NoPath,
        _ if message.contains("No valid certificate paths") => TrustProblem::NoPath,
        _ => TrustProblem::Other,
    }
}

/// `validatePath`: does the path `next` lays out lead from the target to
/// `anchor`, valid at `at`? pkijs lists every path its `findIssuer` allows
/// and validates only the first of the shortest, so it is handed that one
/// path and nothing else: each certificate's issuer is the next one, and
/// the target goes last, since pkijs validates the last certificate it is
/// handed. The path that comes back must begin with the target: another
/// certificate in the same CMS reaching an anchor proves nothing about the
/// one that signed.
fn validate_path(
    pool: &[Certificate],
    anchor: usize,
    next: &HashMap<usize, usize>,
    at: f64,
) -> Attempt {
    let mut certs = Vec::new();
    let mut current = TARGET;
    while let Some(&up) = next.get(&current) {
        if up != anchor {
            certs.push(up);
        }
        current = up;
    }
    certs.push(TARGET);
    let engine = ChainEngine { pool, trusted: vec![anchor], certs, check_date: at, next };
    match engine.verify() {
        Err(failure) => {
            let reason = if failure.message.is_empty() {
                format!("chain validation code {}", failure.code)
            } else {
                failure.message
            };
            Attempt::Failed { problem: problem_of_code(failure.code, &reason), reason }
        }
        Ok(chain) => {
            if chain.first().is_none_or(|&first| pool[first].raw != pool[TARGET].raw) {
                return Attempt::Failed {
                    problem: TrustProblem::Other,
                    reason: "the validated path does not begin with the certificate that signed"
                        .into(),
                };
            }
            let path: Vec<Vec<u8>> = chain.iter().map(|&id| pool[id].raw.clone()).collect();
            Attempt::Held { asked: Some(path.clone()), path, chain }
        }
    }
}

/// `validateCertificatePath`: does a path lead from `certificate` to
/// `anchor`, valid at `at` (RFC 5280)? Signatures, names, dates and
/// constraints are checked; whether a certificate was withdrawn is not
/// asked. `anchor` counts by its name and its key, as a trust anchor does
/// (RFC 5280, 6.1.1 (d)): its own dates, and whether it says it is an
/// authority, aren't checked. `intermediates` are the certificates the path
/// may pass through. All are DER. The path, `certificate` first and
/// `anchor` last, or `None` for an invalid time, an unreadable certificate
/// or no path. A readable certificate identical to the anchor is a path of
/// one. `Err` when the path search limits are passed.
pub async fn validate_certificate_path(
    certificate: &[u8],
    anchor: &[u8],
    intermediates: &[Vec<u8>],
    at: &str,
) -> Result<Option<Vec<Vec<u8>>>, Error> {
    let Some(at) = qualification_instant(at) else { return Ok(None) };
    let Ok(target) = Certificate::from_ber(certificate) else { return Ok(None) };
    if certificate == anchor {
        return Ok(Some(vec![certificate.to_vec()]));
    }
    let Some(trusted) = Certificate::from_ber(anchor).ok().and_then(|c| name_and_key_of(&c)) else {
        return Ok(None);
    };
    let mut pool = vec![target];
    for der in intermediates {
        if der == certificate || der == anchor {
            continue;
        }
        match Certificate::from_ber(der) {
            Ok(other) => pool.push(other),
            Err(_) => return Ok(None),
        }
    }
    if pool.len() - 1 > MAX_OFFERED_CERTIFICATES {
        return Err(Error::new(format!(
            "more than {MAX_OFFERED_CERTIFICATES} intermediate certificates"
        )));
    }
    pool.push(trusted);
    let anchor_id = pool.len() - 1;
    let ids: Vec<usize> = (1..pool.len()).collect();
    let offered = OfferedCertificates::new(&pool, &ids, HashSet::from([anchor_id]));
    let graph = IssuerGraph::of(TARGET, &offered, &SignatureChecks::new())
        .map_err(|limit| Error::new(limit.0))?;
    let attempt = validate_path(&pool, anchor_id, &graph.path_to(TARGET, anchor_id), at);
    Ok(match attempt {
        Attempt::Held { mut path, .. } => {
            path.pop();
            path.push(anchor.to_vec());
            Some(path)
        }
        Attempt::Failed { .. } => None,
    })
}

/// `nameAndKeyOf`: a trust anchor made of `certificate`'s name, key and key
/// identifier alone: an authority that issued itself, valid at any time,
/// for a path validator that only takes certificates as anchors. It is
/// never written anywhere, and its signature is never checked. Its validity
/// is written as pkijs's `Time({ type: 1 })` writes it: GeneralizedTime,
/// both ends.
fn name_and_key_of(certificate: &Certificate) -> Option<Certificate> {
    let extension = |oid: &str, critical: bool, value: &[u8]| {
        let mut members = vec![der::oid(oid)];
        if critical {
            members.push(der::boolean(true));
        }
        members.push(der::octet_string(value));
        der::sequence(&members)
    };
    let mut extensions =
        vec![extension(oids::BASIC_CONSTRAINTS, true, &der::sequence(&[der::boolean(true)]))];
    if let Some(identifier) = certificate.extension(oids::SUBJECT_KEY_IDENTIFIER) {
        extensions.push(extension(&identifier.oid, identifier.critical, &identifier.value));
    }
    // `signature` is the algorithm the TBS names, `signatureAlgorithm` the
    // one outside it.
    let tbs_node = der::from_ber(&certificate.tbs)?;
    let mut members = tbs_node.children.iter().skip_while(|m| m.is_context(0));
    let inner = members.nth(1)?.raw.clone();
    let algorithm = certificate.signature_algorithm.encode();
    let tbs = der::sequence(&[
        der::context(0, &[der::integer(2)]),
        der::integer_bytes(&certificate.serial),
        inner,
        certificate.subject.raw.clone(),
        der::sequence(&[der::tlv(0x18, b"19500101000000Z"), der::tlv(0x18, b"99991231235959Z")]),
        certificate.subject.raw.clone(),
        certificate.spki.raw.clone(),
        der::context(3, &[der::sequence(&extensions)]),
    ]);
    let whole = der::sequence(&[tbs, algorithm, der::bit_string(0, &certificate.signature)]);
    Certificate::read(&der::from_ber(&whole)?)
}

/// `firstWithoutIssuer`: the first certificate on the way up from `target`
/// whose issuer is not offered, or `None` when the way ends at an anchor or
/// at a certificate that issued itself. Anchors are looked in first (they
/// lead `lookup`): a cross-signed copy of an anchor has the anchor's name,
/// and its own issuer is often not offered.
fn first_without_issuer(
    target: usize,
    anchors: &HashSet<usize>,
    lookup: &OfferedCertificates,
) -> Option<usize> {
    let pool = lookup.pool();
    let mut visited = HashSet::new();
    let mut current = target;
    while visited.insert(current) {
        let certificate = &pool[current];
        if anchors.contains(&current) || same_name(&certificate.issuer, &certificate.subject) {
            return None;
        }
        match lookup.named(&certificate.issuer).first() {
            None => return Some(current),
            Some(&issuer) => current = issuer,
        }
    }
    None
}

// ── the chain engine ─────────────────────────────────────────────────────────

/// pkijs's `CertificateChainValidationEngine`, handed one anchor and one
/// path. Certificates are positions in `pool`, as pkijs compares them by
/// object identity.
struct ChainEngine<'a> {
    pool: &'a [Certificate],
    trusted: Vec<usize>,
    certs: Vec<usize>,
    check_date: f64,
    /// The `findIssuer` `validatePath` hands the engine: each certificate's
    /// next one on the path, and nothing else.
    next: &'a HashMap<usize, usize>,
}

/// Why the engine's `verify()` failed: pkijs's `resultCode` and
/// `resultMessage`. A plain `Error` thrown inside is code -1.
struct ChainFailure {
    code: i32,
    message: String,
}

impl ChainFailure {
    fn new(code: i32, message: impl Into<String>) -> ChainFailure {
        ChainFailure { code, message: message.into() }
    }
}

const NO_VALID_PATH: &str = "No valid certificate paths found";

impl ChainEngine<'_> {
    fn tbs_equal(&self, a: usize, b: usize) -> bool {
        self.pool[a].tbs == self.pool[b].tbs
    }

    fn is_trusted(&self, id: usize) -> bool {
        self.trusted.iter().any(|&t| self.tbs_equal(id, t))
    }

    fn find_issuer(&self, id: usize) -> Vec<usize> {
        self.next.get(&id).map(|&issuer| vec![issuer]).unwrap_or_default()
    }

    /// `buildPath`. `next` lays out one path, so the recursion ends.
    fn build_path(&self, id: usize) -> Result<Vec<Vec<usize>>, ChainFailure> {
        if self.is_trusted(id) {
            return Ok(vec![vec![id]]);
        }
        let issuers = self.find_issuer(id);
        if issuers.is_empty() {
            return Err(ChainFailure::new(-1, NO_VALID_PATH));
        }
        let mut result = Vec::new();
        for issuer in issuers {
            if self.tbs_equal(issuer, id) {
                result.push(vec![issuer]);
                continue;
            }
            for path in self.build_path(issuer)? {
                let mut copy = vec![issuer];
                copy.extend(&path);
                let unique =
                    copy.iter().enumerate().all(|(i, a)| copy.iter().skip(i + 1).all(|b| a != b));
                result.push(if unique { copy } else { path });
            }
        }
        Ok(result)
    }

    /// `checkForCA`: `Err` with pkijs's reason.
    fn check_for_ca(&self, id: usize) -> Result<(), String> {
        let cert = &self.pool[id];
        let mut is_ca = false;
        let mut must_be_ca = false;
        let mut key_usage = false;
        if let Some(extensions) = &cert.extensions {
            for extension in extensions {
                let parsed = extension.parsed();
                if extension.critical && parsed.is_none() {
                    return Err(format!(
                        "Unable to parse critical certificate extension: {}",
                        extension.oid
                    ));
                }
                if extension.oid == oids::KEY_USAGE {
                    key_usage = true;
                    let first = parsed
                        .clone()
                        .map(|n| n.bits())
                        .and_then(|b| b.first().copied())
                        .unwrap_or(0);
                    if first & 0x04 != 0 {
                        must_be_ca = true;
                    }
                }
                if extension.oid == oids::BASIC_CONSTRAINTS
                    && parsed.and_then(|n| n.children.first().cloned()).is_some_and(|b| {
                        b.is_universal(1) && b.content.first().is_some_and(|&v| v != 0)
                    })
                {
                    is_ca = true;
                }
            }
            if must_be_ca && !is_ca {
                return Err("keyCertSign without BasicConstraints".into());
            }
            if key_usage && is_ca && !must_be_ca {
                return Err("keyCertSign not set".into());
            }
        }
        if !is_ca {
            return Err("more than one possible end-user certificate".into());
        }
        Ok(())
    }

    fn basic_check(&self, path: &[usize]) -> Result<(), ChainFailure> {
        for &id in path {
            let cert = &self.pool[id];
            if cert.not_before > self.check_date || cert.not_after < self.check_date {
                return Err(ChainFailure::new(
                    8,
                    "The certificate is either not yet valid or expired",
                ));
            }
        }
        if path.len() < 2 {
            return Err(ChainFailure::new(9, "Too short certificate path"));
        }
        for i in (0..path.len() - 1).rev() {
            let cert = &self.pool[path[i]];
            if !cert.issuer.is_equal(&cert.subject)
                && !cert.issuer.is_equal(&self.pool[path[i + 1]].subject)
            {
                return Err(ChainFailure::new(10, "Incorrect name chaining"));
            }
        }
        for &id in &path[1..] {
            if self.check_for_ca(id).is_err() {
                return Err(ChainFailure::new(
                    14,
                    "One of intermediate certificates is not a CA certificate",
                ));
            }
        }
        Ok(())
    }

    /// `sort()`: the path, or why there is none.
    fn sort(&self) -> Result<Vec<usize>, ChainFailure> {
        let mut local: Vec<usize> = self.trusted.iter().chain(&self.certs).copied().collect();
        // pkijs's de-duplication, restart quirk and all: after a removal the
        // outer loop resumes at index 1.
        let mut i = 0;
        while i < local.len() {
            let mut j = 0;
            while j < local.len() {
                if i != j && self.tbs_equal(local[i], local[j]) {
                    local.remove(j);
                    i = 0;
                    break;
                }
                j += 1;
            }
            i += 1;
        }
        let leaf = *local.last().ok_or_else(|| ChainFailure::new(-1, "Empty certificate array"))?;
        let mut result = self.build_path(leaf)?;
        if result.is_empty() {
            return Err(ChainFailure::new(60, "Unable to find certificate path"));
        }
        result.retain(|path| path.iter().any(|&id| self.is_trusted(id)));
        if result.is_empty() {
            return Err(ChainFailure::new(97, NO_VALID_PATH));
        }
        let mut shortest = 0;
        for (index, path) in result.iter().enumerate() {
            if path.len() < result[shortest].len() {
                shortest = index;
            }
        }
        let mut path = vec![leaf];
        path.extend(&result[shortest]);
        self.basic_check(&path)?;
        Ok(path)
    }

    /// `verify()`: the certificate path, leaf first, or the reason.
    fn verify(&self) -> Result<Vec<usize>, ChainFailure> {
        #[cfg(feature = "harness")]
        crate::issuers::counted::bump(|c| c.handed.push(self.certs.len()));
        if self.certs.is_empty() {
            return Err(ChainFailure::new(-1, "Empty certificate array"));
        }
        let path = self.sort()?;
        crate::policy::check(&path.iter().map(|&id| &self.pool[id]).collect::<Vec<_>>())
            .map_err(|message| ChainFailure::new(policy_code(&message), message))?;
        Ok(path)
    }
}

/// The `resultCode` pkijs gives with each of the policy and name-constraint
/// messages of [`crate::policy::check`]; -1 for an error thrown there.
fn policy_code(message: &str) -> i32 {
    match message {
        "Policy mapping prohibited" => 98,
        "The \"anyPolicy\" should not be a part of policy mapping scheme" => 99,
        "Zero \"userConstrPolicies\" array, no intersections with \"authConstrPolicies\"" => 0,
        "No necessary name form found" => 21,
        "Failed to meet \"permitted sub-trees\" name constraint" => 41,
        "Failed to meet \"excluded sub-trees\" name constraint" => 42,
        _ => -1,
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use epdf_kernel::rt;

    use super::*;

    /// `{ anchors: async () => [] }`: a port of the older kind, every member
    /// left to the trait.
    struct Empty;

    impl TrustPort for Empty {
        fn anchors(&self) -> Promise<Vec<Vec<u8>>> {
            Promise::resolved(Vec::new())
        }

        fn has_qualification(&self) -> bool {
            false
        }
    }

    /// Not an upstream case: the trait's defaults are a port of the older
    /// kind, so an unreadable CMS judged against one with no anchors says
    /// none are configured (`trust.ts:218-222`), not why the CMS can't be
    /// read.
    #[test]
    fn an_unreadable_cms_against_an_older_port_without_anchors_has_none_configured() {
        let port = Empty;
        assert!(port.is_set());
        assert!(!port.has_trust_anchors());
        let out = Rc::new(RefCell::new(None));
        let slot = out.clone();
        rt::spawn(async move {
            let trust: Rc<dyn TrustPort> = Rc::new(Empty);
            let verdict =
                validate_chain(CmsInput::Bytes(vec![1, 2, 3]), Some(trust), ValidationTime::Now)
                    .await;
            *slot.borrow_mut() = Some(verdict);
        });
        rt::run_until_stalled();
        let verdict = out.borrow_mut().take().expect("settled").expect("a verdict");
        assert_eq!(verdict.problem, Some(TrustProblem::NoneConfigured));
        assert_eq!(verdict.reason.as_deref(), Some(NO_ANCHORS));
    }

    /// Not an upstream case: `stampedAt` wins over `genTime` unless it is
    /// `null` or `undefined`.
    #[test]
    fn a_timestamp_time_reads_stamped_at_then_gen_time() {
        let time = |value: Value| match ValidationTime::from_json(&value) {
            ValidationTime::Timestamp { stamped_at } => stamped_at,
            ValidationTime::Now => "now".into(),
        };
        let gen_time = "2025-01-01T00:00:00.000Z";
        let stamped = "2026-01-01T00:00:00.000Z";
        assert_eq!(
            time(json!({ "kind": "timestamp", "stampedAt": stamped, "genTime": gen_time })),
            stamped
        );
        assert_eq!(
            time(json!({ "kind": "timestamp", "stampedAt": null, "genTime": gen_time })),
            gen_time
        );
        assert_eq!(
            time(json!({ "kind": "timestamp", "stampedAt": { "$undefined": true },
                "genTime": gen_time })),
            gen_time
        );
        assert_eq!(time(json!({ "kind": "timestamp", "genTime": gen_time })), gen_time);
        assert_eq!(time(json!({ "kind": "now", "stampedAt": stamped })), "now");
    }
}
