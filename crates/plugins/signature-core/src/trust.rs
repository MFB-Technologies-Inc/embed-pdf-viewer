//! `trust.ts`, and the part of pkijs it hands the work to:
//! `CertificateChainValidationEngine` (pkijs 4.0.1, unchanged in what it
//! decides from 3.4.0), ported rule for rule.
//!
//! Issuers are found through [`crate::issuers`]: one graph per target,
//! within fixed limits. `validatePath` then hands the engine one anchor
//! and the one path the graph lays out to it, the signer LAST, since pkijs
//! validates the last certificate it is handed, and the path that comes
//! back must begin with the signer. One engine rule still decides many
//! outcomes: only the certificates after the first are checked for
//! CA-ness, and every such failure reads "One of intermediate certificates
//! is not a CA certificate".

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use epdf_kernel::Error;
use epdf_kernel::rt::Promise;
use serde_json::{Value, json};

use crate::anchors::{TrustAnchors, TrustProblem, TrustRequest};
use crate::cert::Certificate;
use crate::issuers::{
    IssuerGraph, MAX_OFFERED_CERTIFICATES, OfferedCertificates, SearchLimitReached,
    SignatureChecks, name_of, same_name, signed_itself,
};
use crate::oids;
use crate::parse::{Internal, parse_cms_internal};
use crate::qualification::{QualificationAnswer, QualificationRequest};

/// `TrustPort`: where anchors come from.
pub trait TrustPort {
    fn anchors(&self) -> Promise<Vec<Vec<u8>>>;
    /// `timestampAnchors?()`: anchors for timestamp authorities alone.
    /// `None` when the port has no such member: authorities are then judged
    /// against `anchors()`.
    fn timestamp_anchors(&self) -> Option<Promise<Vec<Vec<u8>>>> {
        None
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
    /// `qualification?(request)`: what the EU's trusted lists make of a
    /// certificate. `None` for a source that isn't such a list. A port that
    /// rejects is a source that couldn't answer.
    fn qualification(
        &self,
        request: &QualificationRequest,
    ) -> Option<Promise<QualificationAnswer>> {
        let _ = request;
        None
    }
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
    pub reason: Option<String>,
    pub path: Option<Vec<Vec<u8>>>,
    /// DER of the certificate whose issuer was not found among those
    /// offered, when that is why the path is not trusted.
    pub without_issuer: Option<Vec<u8>>,
}

impl TrustVerdict {
    pub fn untrusted(reason: impl Into<String>) -> TrustVerdict {
        TrustVerdict {
            status: TrustStatus::Untrusted,
            reason: Some(reason.into()),
            path: None,
            without_issuer: None,
        }
    }

    pub fn unknown(reason: impl Into<String>) -> TrustVerdict {
        TrustVerdict { status: TrustStatus::Unknown, ..TrustVerdict::untrusted(reason) }
    }

    fn trusted(path: Vec<Vec<u8>>) -> TrustVerdict {
        TrustVerdict {
            status: TrustStatus::Trusted,
            reason: None,
            path: Some(path),
            without_issuer: None,
        }
    }

    pub fn to_json(&self) -> Value {
        let mut out = serde_json::Map::new();
        out.insert("status".into(), json!(self.status.name()));
        if let Some(reason) = &self.reason {
            out.insert("reason".into(), json!(reason));
        }
        if let Some(path) = &self.path {
            out.insert("path".into(), path.iter().map(|c| crate::parse::bytes_json(c)).collect());
        }
        if let Some(der) = &self.without_issuer {
            out.insert("withoutIssuer".into(), crate::parse::bytes_json(der));
        }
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

/// `validateChain`.
pub async fn validate_chain(
    cms: CmsInput,
    trust: Option<Rc<dyn TrustPort>>,
    at: ValidationTime,
) -> Result<TrustVerdict, Error> {
    validate_chain_among(cms, trust, &at, &[], &SignatureChecks::new()).await
}

/// `validateChainAmong`: `validateChain` with more certificates a path may
/// pass through (a document's validation data). They are candidates only.
/// `checks` are those already made in the same validation, and how many
/// more may be.
pub async fn validate_chain_among(
    cms: CmsInput,
    trust: Option<Rc<dyn TrustPort>>,
    at: &ValidationTime,
    known: &[Certificate],
    checks: &SignatureChecks,
) -> Result<TrustVerdict, Error> {
    let Some(trust) = trust else { return Ok(TrustVerdict::unknown(NO_ANCHORS)) };
    let internal = match cms {
        CmsInput::Parsed(internal) => Ok(internal),
        CmsInput::Bytes(bytes) => parse_cms_internal(&bytes).map(Rc::new),
    };
    let mut candidates = Vec::new();
    if let Ok(internal) = &internal {
        candidates = internal.certificates.clone();
        candidates.extend(known.iter().cloned());
        // Before the port is asked.
        if let Some(beyond) = beyond_offered(&internal.signer_certificate, &candidates) {
            return Ok(beyond);
        }
    }
    let anchors = trust.anchors().await?;
    if anchors.is_empty() {
        return Ok(TrustVerdict::unknown(NO_ANCHORS));
    }
    let internal = match internal {
        Ok(internal) => internal,
        Err(e) => return Ok(TrustVerdict::untrusted(e.message())),
    };
    Ok(validate_path(&internal.signer_certificate, &candidates, &anchors, at.time(), checks))
}

/// `validateTimestampAuthority`: is a token's authority one the port trusts
/// to say what time it was? Its certificate must be made for timestamping
/// alone, in a critical extension; the token must be dated inside its
/// validity; and it must be a timestamp anchor or lead to one at `at`.
pub async fn validate_timestamp_authority(
    token: &Internal,
    certificates: &[Certificate],
    trust: Option<Rc<dyn TrustPort>>,
    at: &ValidationTime,
    gen_time: f64,
    checks: &SignatureChecks,
) -> Result<TrustVerdict, Error> {
    let Some(trust) = trust else { return Ok(TrustVerdict::unknown(NO_ANCHORS)) };
    let authority = &token.signer_certificate;
    let mut candidates = token.certificates.clone();
    candidates.extend(certificates.iter().cloned());
    // Before the port is asked.
    if let Some(beyond) = beyond_offered(authority, &candidates) {
        return Ok(beyond);
    }
    let (anchors, own) = match trust.timestamp_anchors() {
        Some(anchors) => (anchors.await?, true),
        None => (trust.anchors().await?, false),
    };
    if anchors.is_empty() {
        return Ok(TrustVerdict::unknown(if own {
            "no timestamp anchors configured"
        } else {
            NO_ANCHORS
        }));
    }
    if let Some(problem) = timestamping_purpose_problem(authority) {
        return Ok(TrustVerdict::untrusted(problem));
    }
    if !valid_at(authority, gen_time) {
        return Ok(TrustVerdict::untrusted(
            "the token is dated outside its authority certificate's validity",
        ));
    }
    let at = at.time();
    if anchors.iter().any(|anchor| anchor == &authority.raw) {
        return Ok(if valid_at(authority, at) {
            TrustVerdict::trusted(vec![authority.raw.clone()])
        } else {
            TrustVerdict::untrusted(
                "the authority's certificate is not valid at the time it is judged",
            )
        });
    }
    Ok(validate_path(authority, &candidates, &anchors, at, checks))
}

/// The verdict when more than [`MAX_OFFERED_CERTIFICATES`] are offered for
/// `target`'s path, the target itself left out.
fn beyond_offered(target: &Certificate, candidates: &[Certificate]) -> Option<TrustVerdict> {
    (others_than(target, candidates).len() > MAX_OFFERED_CERTIFICATES).then(|| {
        TrustVerdict::unknown(format!(
            "more than {MAX_OFFERED_CERTIFICATES} certificates are offered for its path: too many to check"
        ))
    })
}

/// `othersThan`: the candidates, each once, without `target`: a certificate
/// may be offered twice, by the CMS and by the document's validation data.
fn others_than<'a>(target: &Certificate, candidates: &'a [Certificate]) -> Vec<&'a Certificate> {
    let mut seen: HashSet<&[u8]> = HashSet::new();
    candidates.iter().filter(|c| c.raw != target.raw && seen.insert(c.raw.as_slice())).collect()
}

/// `validAt`. A date pkijs could not read compares false either way.
fn valid_at(certificate: &Certificate, at: f64) -> bool {
    certificate.not_before <= at && at <= certificate.not_after
}

/// `timestampingPurposeProblem`.
fn timestamping_purpose_problem(certificate: &Certificate) -> Option<&'static str> {
    let Some(extension) = certificate.extension(oids::EXTENDED_KEY_USAGE) else {
        return Some(
            "the authority's certificate has no extended key usage, so it is not made for timestamping",
        );
    };
    let purposes: Vec<String> = extension
        .parsed()
        .filter(|n| n.is_sequence())
        .map(|n| n.children.iter().filter_map(|c| c.oid()).collect())
        .unwrap_or_default();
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

/// Why a path didn't hold, or the path that did (`Attempt`).
enum Attempt {
    Held(Vec<Vec<u8>>),
    Failed { problem: TrustProblem, reason: String },
}

/// `FAILURE_RANK`: which failure speaks for a certificate no path holds
/// for.
fn failure_rank(problem: TrustProblem) -> u8 {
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

/// The target's position in `validate_path`'s pool.
const TARGET: usize = 0;

/// The path search of `judgeCertificate`: does a path lead from `target` to
/// one of `anchors`, valid at `at`? Each anchor the target reaches by name
/// is tried in the order given, over one issuer graph; the first path that
/// holds is the verdict's. Without one, the worst failure speaks, unless a
/// certificate on the way has no issuer among those offered. A limit
/// reached anywhere makes the trust unknown. A target that is itself an
/// anchor is judged as a signer's certificate is; a timestamp authority
/// that is one never gets here.
pub fn validate_path(
    target: &Certificate,
    candidates: &[Certificate],
    anchors: &[Vec<u8>],
    at: f64,
    checks: &SignatureChecks,
) -> TrustVerdict {
    if let Some(beyond) = beyond_offered(target, candidates) {
        return beyond;
    }
    let others = others_than(target, candidates);
    // pkijs compares certificates by identity: positions in `pool`, the
    // target first, then each anchor as its own parse, then the others.
    let mut pool = vec![target.clone()];
    for anchor in anchors {
        match Certificate::from_ber(anchor) {
            Ok(certificate) => pool.push(certificate),
            Err(error) => return TrustVerdict::untrusted(error.message),
        }
    }
    let supplied: Vec<usize> = (1..pool.len()).collect();
    pool.extend(others.into_iter().cloned());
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
    let mut attempts: HashMap<&[u8], Rc<Attempt>> = HashMap::new();
    let mut held: Option<Vec<Vec<u8>>> = None;
    let mut failures: Vec<Rc<Attempt>> = Vec::new();
    for &anchor in &supplied {
        let is_target = pool[anchor].raw == target.raw;
        if !is_target && !reached.contains(&anchor) {
            continue;
        }
        let attempt = match attempts.get(pool[anchor].raw.as_slice()) {
            Some(attempt) => attempt.clone(),
            None => {
                let attempt = if is_target {
                    attempt_as_it_is(target, at, checks)
                } else {
                    if graph.is_none() {
                        match IssuerGraph::of(TARGET, &offered, checks) {
                            Ok(built) => graph = Some(built),
                            Err(limit) => return TrustVerdict::unknown(limit.0),
                        }
                    }
                    let next = graph.as_ref().expect("built above").path_to(TARGET, anchor);
                    Ok(attempt_through(&pool, anchor, &next, at))
                };
                let attempt = match attempt {
                    Ok(attempt) => Rc::new(attempt),
                    Err(limit) => return TrustVerdict::unknown(limit.0),
                };
                attempts.insert(pool[anchor].raw.as_slice(), attempt.clone());
                attempt
            }
        };
        match &*attempt {
            Attempt::Held(path) => {
                held.get_or_insert_with(|| path.clone());
            }
            Attempt::Failed { .. } => failures.push(attempt),
        }
    }
    if let Some(path) = held {
        return TrustVerdict::trusted(path);
    }

    let worst = failures.iter().fold(None, |worst: Option<(TrustProblem, &str)>, failure| {
        let Attempt::Failed { problem, reason } = &**failure else { return worst };
        match worst {
            Some((best, _)) if failure_rank(*problem) <= failure_rank(best) => worst,
            _ => Some((*problem, reason.as_str())),
        }
    });
    // An issuer that isn't at hand may be fetched, and then a path may hold.
    let orphan = match worst {
        None | Some((TrustProblem::NoPath, _)) => {
            first_without_issuer(TARGET, &supplied.iter().copied().collect(), &lookup)
        }
        Some(_) => None,
    };
    let direct = attempts.get(target.raw.as_slice());
    let reason = match (orphan, direct.map(|d| &**d)) {
        (Some(_), Some(Attempt::Failed { reason, .. })) => reason.clone(),
        (Some(orphan), _) => {
            format!("no certificate was found that issued \"{}\"", name_of(&pool[orphan]))
        }
        (None, _) => worst
            .map_or("the certificate does not lead to one you trust", |(_, reason)| reason)
            .to_string(),
    };
    TrustVerdict {
        without_issuer: orphan.map(|orphan| pool[orphan].raw.clone()),
        ..TrustVerdict::untrusted(reason)
    }
}

/// `attemptPath` for a signer that is itself an anchor: trusted as it is,
/// with no path to check, when it signed itself, since a certificate
/// somebody issued, trusted with no issuer, has nobody to say whether it
/// was withdrawn. It is in its path twice: as the signer's and as the one
/// trusted.
fn attempt_as_it_is(
    target: &Certificate,
    at: f64,
    checks: &SignatureChecks,
) -> Result<Attempt, SearchLimitReached> {
    if !signed_itself(target, checks)? {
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
            reason: "the signer's certificate is not valid at the time it is judged".into(),
        });
    }
    Ok(Attempt::Held(vec![target.raw.clone(), target.raw.clone()]))
}

/// `validatePath`: does the path `next` lays out lead from the target to
/// `anchor`, valid at `at`? pkijs lists every path its `findIssuer` allows
/// and validates only the first of the shortest, so it is handed that one
/// path and nothing else: each certificate's issuer is the next one, and
/// the target goes last, since pkijs validates the last certificate it is
/// handed. The path that comes back must begin with the target: another
/// certificate in the same CMS reaching an anchor proves nothing about the
/// one that signed.
fn attempt_through(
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
        Ok(path) => {
            if path.first().is_none_or(|&first| pool[first].raw != pool[TARGET].raw) {
                return Attempt::Failed {
                    problem: TrustProblem::Other,
                    reason: "the validated path does not begin with the certificate that signed"
                        .into(),
                };
            }
            Attempt::Held(path.iter().map(|&id| pool[id].raw.clone()).collect())
        }
    }
}

/// `problemOfCode`: why a path didn't hold, from pkijs's result code.
fn problem_of_code(code: i32, message: &str) -> TrustProblem {
    match code {
        8 => TrustProblem::OutsideDates,
        9 | 10 | 60 | 97 => TrustProblem::NoPath,
        _ if message.contains("No valid certificate paths") => TrustProblem::NoPath,
        _ => TrustProblem::Other,
    }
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
