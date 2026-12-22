//! `judgement.ts`: reading a document's signatures and judging the
//! certificates behind them. A reading is what a signature says before any
//! certificate is judged; a judgement is its trust and its revocation at a
//! time.

use std::collections::HashMap;
use std::rc::Rc;

use epdf_kernel::Error;
use epdf_kernel::bytes::Bytes;
use epdf_kernel::engine::DocumentHandle;
use epdf_kernel::rt::Promise;
use serde_json::{Map, Value, json};

use crate::anchors::{
    TrustCheck, TrustProblem, TrustSource, TrustSourceGap, TrustUse, qualification_for,
};
use crate::cert::Certificate;
use crate::cms::{Cryptography, verify_parsed};
use crate::long_term::{LongTermInput, ProvenDocumentTimestamp, ProvenTime};
use crate::oids::Digest;
use crate::parse::{Internal, ParseError, bytes_json, parse_cms_internal};
use crate::qualification::{
    QualificationAnswer, QualificationRequest, QualificationUse, TimestampQualification,
    timestamp_qualification_of,
};
use crate::revocation::pool::{
    AnswersFrom, CertificateRevocation, PathsRevocation, ValidationPool, paths_revocation,
    summarize_revocation,
};
use crate::revocation::status::Status;
use crate::trust::{
    ChainJudgement, CmsInput, HeldPath, TimestampAuthorityInput, TrustPort, TrustStatus,
    ValidationTime, beyond_limits, validate_chain_among, validate_timestamp_authority,
};
use crate::verdict::{Analyses, truthy};
use crate::verify_timestamp::{
    Stamped, TimestampCheck, TimestampProblem, check_timestamp_token, check_timestamp_token_async,
    signature_value_of,
};

/// What `judge` is asked for: a time, or `earliest-timestamp`.
#[derive(Clone, Debug, PartialEq)]
pub enum Requested {
    Earliest,
    At(ValidationTime),
}

/// `TimestampVerdict`: what an RFC 3161 token is worth.
#[derive(Clone, Debug, PartialEq)]
pub struct TimestampVerdict {
    pub cryptography: Cryptography,
    pub trust: TrustStatus,
    pub trust_reason: Option<String>,
    /// `trustProblem`: why the authority isn't trusted; `None` when it is.
    pub trust_problem: Option<TrustProblem>,
    /// `trustedThrough`: the source of the anchor `path` ends at.
    pub trusted_through: Option<TrustSource>,
    /// `trustGaps`: the sources that couldn't answer.
    pub trust_gaps: Vec<TrustSourceGap>,
    /// The validated certificates, the authority's first, the anchor last;
    /// `None` unless trusted.
    pub path: Option<Vec<Vec<u8>>>,
    pub validation_time: ValidationTime,
    pub revocation: Status,
    /// `revocationAnswered`: whether a revocation answer contributed.
    pub revocation_answered: bool,
    pub revocation_reason: Option<String>,
    pub authority_name: Option<String>,
    /// Whether it is a qualified electronic timestamp in EU law, from the
    /// EU's trusted lists. `None` without a source that answers.
    pub qualification: Option<TimestampQualification>,
    /// `valid`, `valid-untrusted`, `invalid` or `indeterminate`.
    pub summary: &'static str,
    pub stamped_at: Option<String>,
    pub authority_certificate: Option<Vec<u8>>,
}

impl TimestampVerdict {
    /// The verdict as JSON, its members in the order of upstream's object
    /// literal.
    pub fn to_json(&self) -> Value {
        json!({
            "cryptography": self.cryptography.name(),
            "trust": self.trust.name(),
            "trustReason": self.trust_reason,
            "trustProblem": self.trust_problem.map(TrustProblem::name),
            "trustedThrough": self.trusted_through,
            "trustGaps": self.trust_gaps,
            "path": path_json(self.path.as_deref()),
            "validationTime": self.validation_time.to_json(),
            "revocation": self.revocation.name(),
            "revocationAnswered": self.revocation_answered,
            "revocationReason": self.revocation_reason,
            "authorityName": self.authority_name,
            "qualification": self.qualification,
            "summary": self.summary,
            "stampedAt": self.stamped_at,
            "authorityCertificate": self.authority_certificate.as_deref().map_or(Value::Null, bytes_json),
        })
    }
}

/// A path of DER certificates as JSON, `null` for none.
fn path_json(path: Option<&[Vec<u8>]>) -> Value {
    path.map_or(Value::Null, |path| path.iter().map(|der| bytes_json(der)).collect())
}

/// `Reading`: what one signature says before any certificate is judged.
#[derive(Clone, Debug)]
pub struct Reading {
    pub signature: Value,
    pub is_timestamp: bool,
    /// `valid`, `invalid` or `indeterminate`.
    pub integrity: &'static str,
    pub cryptography: Cryptography,
    pub internal: Option<Rc<Internal>>,
    pub cms: Option<Value>,
    pub tokens: Vec<TimestampCheck>,
    pub token: Option<TimestampCheck>,
    /// Whether the signature is its document's certification, as the
    /// revision it seals says.
    pub certification: bool,
}

impl Reading {
    pub fn revision_index(&self) -> Option<f64> {
        self.signature.get("revisionIndex").and_then(Value::as_f64)
    }

    /// The signature's `/ByteRange`, when it has one. A member that isn't a
    /// number reads as NaN, as JavaScript's arithmetic would make it.
    fn byte_range(&self) -> Option<[f64; 4]> {
        let range = self.signature.get("byteRange")?.as_array()?;
        let at = |i: usize| range.get(i).and_then(Value::as_f64).unwrap_or(f64::NAN);
        Some([at(0), at(1), at(2), at(3)])
    }

    /// DER of the CMS's signer certificate, when the CMS was read.
    fn signer_certificate(&self) -> Option<Vec<u8>> {
        self.cms.as_ref().and_then(|cms| Bytes::from_json(&cms["signerCertificate"])).map(|b| b.0)
    }

    /// The common name of the CMS's signer, for a gap about the signature.
    fn subject(&self) -> Result<Option<String>, Error> {
        match self.signer_certificate() {
            Some(der) => crate::signers::certificate_common_name(&der),
            None => Ok(None),
        }
    }

    /// `signerName`: who the certificate that signed belongs to, `None`
    /// when no certificate can be read.
    pub fn signer_name(&self) -> Result<Option<String>, Error> {
        match self.signer_certificate() {
            Some(der) => crate::signers::holder_name_of(&der),
            None => Ok(None),
        }
    }
}

/// `Judgement`: what judging a signature's certificates adds to its reading.
#[derive(Clone, Debug)]
pub struct Judgement {
    pub trust: TrustStatus,
    pub trust_reason: Option<String>,
    pub trust_problem: Option<TrustProblem>,
    pub trusted_through: Option<TrustSource>,
    pub trust_gaps: Vec<TrustSourceGap>,
    pub validation_time: ValidationTime,
    /// The validated path, anchor last, when trusted.
    pub path: Option<Vec<Vec<u8>>>,
    /// Every path that holds, `path` first: one for each anchor that
    /// vouches.
    pub held: Vec<HeldPath>,
    pub revocation: Status,
    pub revocation_answered: bool,
    pub revocation_reason: Option<String>,
    pub timestamp: Option<TimestampVerdict>,
    pub relies_on: Option<ProvenTime>,
    /// `no-timestamp` or `untrusted`.
    pub without_time: &'static str,
    pub timestamp_path: Option<Vec<Vec<u8>>>,
    /// Every path of the authority of `timestamp` that holds.
    pub timestamp_held: Vec<HeldPath>,
    pub without_issuer: Vec<Vec<u8>>,
}

/// `Judged`: every reading judged (by index), and the document timestamps
/// that proved a time.
pub struct Judged {
    pub judgements: HashMap<usize, Judgement>,
    pub document_timestamps: Vec<ProvenDocumentTimestamp>,
}

/// `JudgedToken`.
#[derive(Clone, Debug)]
pub struct JudgedToken {
    pub verdict: TimestampVerdict,
    /// `revocationChecked`: includes the evidence for the timestamp that
    /// established the validation time.
    pub revocation_checked: bool,
    pub path: Option<Vec<Vec<u8>>>,
    /// Every path of the authority that holds, `path` first.
    pub held: Vec<HeldPath>,
    pub without_issuer: Option<Vec<u8>>,
}

/// A time a timestamp proves, for the revisions before `prefix`.
struct Proof {
    time: ProvenTime,
    revision: f64,
    /// `byteRange[1]` of a range from byte 0: every byte before it is sealed.
    prefix: f64,
}

/// One answer about withdrawal: its status, whether an answer contributed,
/// and why when it isn't `good`.
struct Revocation {
    status: Status,
    answered: bool,
    reason: Option<String>,
}

const NO_ISSUER: &str =
    "the signer is not trusted, so there is no issuer to check an answer against";

fn timestamp_time(stamped_at: &str) -> ValidationTime {
    ValidationTime::Timestamp { stamped_at: stamped_at.to_string() }
}

/// `provenTimeOf`: the time a judged token proves, when it is `valid`.
fn proven_time_of(token: &JudgedToken) -> Option<ProvenTime> {
    if token.verdict.summary != "valid" {
        return None;
    }
    Some(ProvenTime {
        gen_time: token.verdict.stamped_at.clone()?,
        revocation_checked: token.revocation_checked,
        path: token.path.clone()?,
        held: token.held.clone(),
        authority_certificate: token.verdict.authority_certificate.clone()?,
    })
}

/// `revocationOf`: one answer about withdrawal for the paths that hold. A
/// path nobody can be asked about is a certificate trusted as it is whose
/// issuer isn't at hand: its answer is `unknown`, never `good`.
fn revocation_of(
    result: PathsRevocation<'_, HeldPath>,
    at: &ValidationTime,
) -> Result<Revocation, Error> {
    if let Some(rows) = &result.rows {
        let (status, reason) = summarize_revocation(rows, &at.name());
        let answered = rows.iter().any(|row| row.evidence.is_some());
        return Ok(Revocation { status, answered, reason });
    }
    let name = match result.path.and_then(|p| p.path.first()) {
        Some(der) => crate::signers::certificate_common_name(der)?,
        None => None,
    };
    let name = name.as_deref().unwrap_or("a certificate without a name");
    Ok(Revocation {
        status: Status::Unknown,
        answered: false,
        reason: Some(format!(
            "\"{name}\" is trusted as it is, and the certificate that issued it isn't at hand, so nobody was asked whether it was withdrawn"
        )),
    })
}

/// `judge`: the certificates behind every reading at `requested`, newest
/// revision first: each timestamp's authority, then each signer. Under
/// `earliest-timestamp` a certificate is judged at the earliest trusted
/// timestamp that covers what it signed. `trust_check` is the check every
/// request of this validation carries to the port.
pub async fn judge(
    readings: &[Reading],
    trust: Option<Rc<dyn TrustPort>>,
    pool: &ValidationPool,
    requested: &Requested,
    trust_check: &TrustCheck,
) -> Result<Judged, Error> {
    let earliest = *requested == Requested::Earliest;
    let mut proven: Vec<ProvenDocumentTimestamp> = Vec::new();
    // A timestamp on a signature covers its value. Only a verified,
    // certificate-bound signature can extend that proof to the revision
    // bytes before its /Contents.
    let mut proofs: Vec<Proof> = Vec::new();
    let mut judgements = HashMap::new();
    let mut newest_first: Vec<usize> = (0..readings.len()).collect();
    newest_first.sort_by(|&a, &b| {
        let key = |i: usize| readings[i].revision_index().unwrap_or(-1.0);
        key(b).partial_cmp(&key(a)).unwrap_or(std::cmp::Ordering::Equal)
    });
    for index in newest_first {
        let reading = &readings[index];
        let revision_index = reading.revision_index();
        let byte_range = reading.byte_range();
        let mut covered: Option<&ProvenTime> = None;
        if earliest && let (Some(revision), Some(range)) = (revision_index, &byte_range) {
            let end = range[2] + range[3];
            for proof in &proofs {
                if proof.revision <= revision || proof.prefix < end {
                    continue;
                }
                if covered.is_none_or(|c| proof.time.gen_time < c.gen_time) {
                    covered = Some(&proof.time);
                }
            }
        }
        let covered = covered.cloned();

        if reading.is_timestamp {
            let at = covered.as_ref().map_or(ValidationTime::Now, |c| timestamp_time(&c.gen_time));
            let token = match &reading.token {
                Some(check) => Some(
                    judge_token(check, trust.clone(), trust_check, covered.as_ref(), pool, &[])
                        .await?,
                ),
                None => None,
            };
            let timestamp = token.as_ref().map(|t| t.verdict.clone());
            let time =
                token.as_ref().filter(|_| reading.integrity == "valid").and_then(proven_time_of);
            if let (Some(time), Some(revision), Some(range)) = (&time, revision_index, &byte_range)
                && range[0] == 0.0
            {
                proven
                    .push(ProvenDocumentTimestamp { time: time.clone(), revision_index: revision });
                proofs.push(Proof { time: time.clone(), revision, prefix: range[1] });
            }
            // A sound token over these bytes whose authority isn't trusted
            // proves no time to you.
            let sound = timestamp.as_ref().is_some_and(|t| {
                reading.integrity == "valid" && t.cryptography == Cryptography::Valid
            });
            judgements.insert(
                index,
                Judgement {
                    trust: timestamp.as_ref().map_or(TrustStatus::Unknown, |t| t.trust),
                    trust_reason: timestamp.as_ref().and_then(|t| t.trust_reason.clone()),
                    trust_problem: match &timestamp {
                        Some(t) => t.trust_problem,
                        None => Some(TrustProblem::Other),
                    },
                    trusted_through: timestamp.as_ref().and_then(|t| t.trusted_through.clone()),
                    trust_gaps: timestamp
                        .as_ref()
                        .map(|t| t.trust_gaps.clone())
                        .unwrap_or_default(),
                    validation_time: at,
                    path: token.as_ref().and_then(|t| t.path.clone()),
                    held: token.as_ref().map(|t| t.held.clone()).unwrap_or_default(),
                    revocation: timestamp.as_ref().map_or(Status::Unknown, |t| t.revocation),
                    revocation_answered: timestamp.as_ref().is_some_and(|t| t.revocation_answered),
                    revocation_reason: timestamp.as_ref().and_then(|t| t.revocation_reason.clone()),
                    timestamp,
                    relies_on: time,
                    without_time: if sound { "untrusted" } else { "no-timestamp" },
                    timestamp_path: None,
                    timestamp_held: Vec::new(),
                    without_issuer: token.and_then(|t| t.without_issuer).into_iter().collect(),
                },
            );
            continue;
        }

        let certificates =
            reading.internal.as_ref().map(|i| i.certificates.clone()).unwrap_or_default();
        let mut tokens = Vec::new();
        for check in &reading.tokens {
            tokens.push(
                judge_token(
                    check,
                    trust.clone(),
                    trust_check,
                    covered.as_ref(),
                    pool,
                    &certificates,
                )
                .await?,
            );
        }
        let own = earliest_valid(&tokens);
        let chosen = own.or_else(|| tokens.first());
        let timestamp = chosen.map(|t| t.verdict.clone());
        // A signature's own timestamp or the earliest proof covering its
        // entire revision.
        let own_time = own.and_then(proven_time_of);
        let (relies_on, relies_on_own) = if earliest {
            match (&own_time, covered) {
                (Some(own), Some(covered)) if own.gen_time > covered.gen_time => {
                    (Some(covered), false)
                }
                (Some(own), _) => (Some(own.clone()), true),
                (None, covered) => (covered, false),
            }
        } else {
            (None, false)
        };
        let at = match requested {
            Requested::Earliest => {
                relies_on.as_ref().map_or(ValidationTime::Now, |r| timestamp_time(&r.gen_time))
            }
            Requested::At(time) => time.clone(),
        };
        let chain = if let Some(limit) = &pool.store_limit {
            beyond_limits(limit.clone(), Vec::new())
        } else if let Some(internal) = &reading.internal {
            validate_chain_among(
                CmsInput::Parsed(internal.clone()),
                trust.clone(),
                &at,
                &pool.certificates(),
                pool.checks(),
                trust_check,
                if reading.certification { TrustUse::Certification } else { TrustUse::Signatures },
            )
            .await?
        } else {
            // Nothing to judge: the signature's certificates can't be read.
            ChainJudgement {
                status: TrustStatus::Unknown,
                reason: None,
                path: None,
                without_issuer: None,
                problem: Some(TrustProblem::Other),
                trusted_through: None,
                gaps: Vec::new(),
                paths: Vec::new(),
            }
        };
        // Asked along every path that holds, also for a signer refused for
        // its own certificate.
        let revocation = if chain.paths.is_empty() {
            Revocation {
                status: Status::Unknown,
                answered: false,
                reason: Some(pool.store_limit.clone().unwrap_or_else(|| NO_ISSUER.into())),
            }
        } else {
            revocation_of(
                paths_revocation(pool, &chain.paths, at.time(), AnswersFrom::Anywhere)?,
                &at,
            )?
        };
        let mut without_issuer: Vec<Vec<u8>> = chain.without_issuer.clone().into_iter().collect();
        without_issuer.extend(tokens.iter().filter_map(|t| t.without_issuer.clone()));
        let judgement = Judgement {
            trust: chain.status,
            trust_reason: chain.reason,
            trust_problem: chain.problem,
            trusted_through: chain.trusted_through,
            trust_gaps: chain.gaps,
            validation_time: at,
            path: chain.path.filter(|_| chain.status == TrustStatus::Trusted),
            held: chain.paths,
            revocation: revocation.status,
            revocation_answered: revocation.answered,
            revocation_reason: revocation.reason,
            timestamp,
            relies_on,
            without_time: "no-timestamp",
            timestamp_path: chosen.and_then(|t| t.path.clone()),
            timestamp_held: chosen.map(|t| t.held.clone()).unwrap_or_default(),
            without_issuer,
        };
        if let (Some(revision), Some(range), Some(own_time)) =
            (revision_index, &byte_range, &own_time)
            && range[0] == 0.0
            && relies_on_own
            && proves_revision(reading, &judgement, own_time, pool)?
        {
            proofs.push(Proof { time: own_time.clone(), revision, prefix: range[1] });
        }
        judgements.insert(index, judgement);
    }
    Ok(Judged { judgements, document_timestamps: proven })
}

/// `provesRevision`: a signature timestamp proves earlier bytes only
/// through the signed digest and certificate.
fn proves_revision(
    reading: &Reading,
    judgement: &Judgement,
    time: &ProvenTime,
    pool: &ValidationPool,
) -> Result<bool, Error> {
    let Some(internal) = &reading.internal else { return Ok(false) };
    if reading.integrity != "valid" || reading.cryptography != Cryptography::Valid {
        return Ok(false);
    }
    if internal.parsed.digest_algorithm == Digest::Sha1
        || !internal
            .bindings
            .iter()
            .any(|b| b.version == 2 && b.algorithm.is_some_and(|a| a != Digest::Sha1))
    {
        return Ok(false);
    }
    let Some(timestamp) = &judgement.timestamp else { return Ok(false) };
    if !time.revocation_checked
        || crate::der::date_from_iso(&time.gen_time) > epdf_kernel::rt::now()
        || judgement.trust != TrustStatus::Trusted
        || judgement.revocation != Status::Good
    {
        return Ok(false);
    }
    // Only extend the proof to other revisions if the file itself supplies
    // the answers.
    let at = judgement.validation_time.time();
    let signer = paths_revocation(pool, &judgement.held, at, AnswersFrom::File)?;
    let at = timestamp.validation_time.time();
    let clock = paths_revocation(pool, &time.held, at, AnswersFrom::File)?;
    let good = |rows: &Option<Vec<CertificateRevocation>>| {
        rows.as_ref().is_some_and(|rows| rows.iter().all(|row| row.status == Status::Good))
    };
    Ok(good(&signer.rows) && good(&clock.rows))
}

/// `earliestValid`: the earliest of the tokens whose verdict is `valid`.
fn earliest_valid(tokens: &[JudgedToken]) -> Option<&JudgedToken> {
    let mut earliest: Option<&JudgedToken> = None;
    for token in tokens {
        if token.verdict.summary != "valid" {
            continue;
        }
        if earliest.is_none_or(|e| token.verdict.stamped_at < e.verdict.stamped_at) {
            earliest = Some(token);
        }
    }
    earliest
}

/// `longTermInputOf`.
pub fn long_term_input_of(
    reading: &Reading,
    at_timestamps: &Judgement,
    document_timestamps: &[ProvenDocumentTimestamp],
    pool: &ValidationPool,
    answers_from: AnswersFrom,
) -> Result<LongTermInput, Error> {
    Ok(LongTermInput {
        is_timestamp: reading.is_timestamp,
        revision_index: reading.revision_index(),
        subject: reading.subject()?,
        relies_on: at_timestamps.relies_on.clone(),
        without_time: at_timestamps.without_time,
        signer_trusted: at_timestamps.trust == TrustStatus::Trusted,
        signer_path: at_timestamps.path.clone(),
        signer_held: at_timestamps.held.clone(),
        document_timestamps: document_timestamps.to_vec(),
        pool: pool.clone(),
        answers_from,
    })
}

fn field_of(signature: &Value) -> Value {
    signature.get("field").cloned().unwrap_or(Value::Null)
}

/// `SealedAnalysis`: the engine's analysis of what changed after the
/// revision a signature seals.
pub enum SealedAnalysis<'a> {
    /// `doc.signatures.analyze({ since: { signatureIndex } })`, asked for
    /// each signature that needs it.
    Asked(&'a Rc<dyn DocumentHandle>),
    /// The analysis for `until` a verdict asks for anyway, asked once.
    Shared(&'a Analyses, &'a str),
}

impl SealedAnalysis<'_> {
    async fn of(&self, signature: &Value) -> Result<Value, Error> {
        match self {
            SealedAnalysis::Asked(doc) => {
                let index = signature.get("index").cloned().unwrap_or(Value::Null);
                let input = json!({ "since": { "signatureIndex": index } });
                doc.call("signatures.analyze", None, vec![input]).await
            }
            SealedAnalysis::Shared(analyses, until) => analyses.of(signature, until).await,
        }
    }
}

/// `read`: one signature, and what its CMS carries offered to `pool`.
/// `analysis` gives the engine's analysis from the revision it seals.
pub async fn read(
    doc: &Rc<dyn DocumentHandle>,
    snapshot: &Value,
    signature: &Value,
    pool: &ValidationPool,
    analysis: &SealedAnalysis<'_>,
) -> Result<Reading, Error> {
    let mut reading = Reading {
        signature: signature.clone(),
        is_timestamp: signature.get("kind").and_then(Value::as_str) == Some("timestamp"),
        integrity: "indeterminate",
        cryptography: Cryptography::Unsupported,
        internal: None,
        cms: None,
        tokens: Vec::new(),
        token: None,
        certification: false,
    };
    let chain_valid = snapshot.get("chainValid").and_then(Value::as_bool) == Some(true);
    if !chain_valid || signature.get("coverage").and_then(Value::as_str) == Some("malformed") {
        reading.integrity = if chain_valid { "invalid" } else { "indeterminate" };
        return Ok(reading);
    }
    if signature.get("kind").and_then(Value::as_str) == Some("signature") {
        reading.certification = certifies_as_sealed(snapshot, signature, analysis).await;
    }
    if reading.is_timestamp {
        read_document_timestamp(doc, &mut reading).await?;
    } else {
        read_signature(doc, &mut reading).await;
    }
    if let Some(internal) = &reading.internal {
        pool.add_carried(&internal.certificates, &internal.revocation);
    }
    for check in reading.tokens.iter().chain(reading.token.as_ref()) {
        if let Some(token) = &check.token {
            pool.add_carried(&token.certificates, &token.revocation);
        }
    }
    Ok(reading)
}

/// `certifiesAsSealed`: whether `signature` is its document's
/// certification, as the revision it seals says: that revision's catalog
/// names it, and its dictionary carries a DocMDP reference. A later
/// revision can neither take that away nor give it. When the engine can't
/// say what that revision says, the signature's own DocMDP reference
/// decides.
async fn certifies_as_sealed(
    snapshot: &Value,
    signature: &Value,
    analysis: &SealedAnalysis<'_>,
) -> bool {
    let revision = signature.get("revisionIndex");
    let has_doc_mdp = !matches!(signature.get("docMdp"), Some(Value::Null));
    let revisions = snapshot.get("revisions").and_then(Value::as_array).map_or(0, Vec::len) as f64;
    if revision.and_then(Value::as_f64) == Some(revisions - 1.0) {
        return signature.get("catalogCertification").is_some_and(truthy) && has_doc_mdp;
    }
    if !matches!(revision, Some(Value::Null)) {
        // The sealed revision couldn't be read: its signature's dictionary
        // is what is left.
        if let Ok(answer) = analysis.of(signature).await
            && let Some(certifies) = certifies_in(&answer)
        {
            return certifies;
        }
    }
    has_doc_mdp
}

/// Whether an analysis's restrictions hold the signature's own DocMDP
/// reference; `None` where upstream's `restrictions.some(..)` would throw.
fn certifies_in(analysis: &Value) -> Option<bool> {
    for anchor in analysis.get("restrictions")?.as_array()? {
        if anchor.is_null() || epdf_kernel::is_undefined(anchor) {
            return None;
        }
        if anchor.get("source").and_then(Value::as_str) == Some("docmdp")
            && anchor.get("own").is_some_and(truthy)
        {
            return Some(true);
        }
    }
    Some(false)
}

fn whole_revision(reading: &Reading) -> bool {
    reading.signature.get("coverage").and_then(Value::as_str) == Some("whole-revision")
}

async fn read_signature(doc: &Rc<dyn DocumentHandle>, reading: &mut Reading) {
    let field = field_of(&reading.signature);
    let outcome: Result<Rc<Internal>, Option<ParseError>> = async {
        let contents = doc
            .call("signatures.getContents", None, vec![field.clone()])
            .await
            .map_err(|_| None)?;
        let bytes = Bytes::from_json(&contents).map(|b| b.0).unwrap_or_default();
        let internal = Rc::new(parse_cms_internal(&bytes).map_err(Some)?);
        reading.cms = Some(internal.parsed.to_json());
        let digest = doc
            .call(
                "signatures.getDigest",
                None,
                vec![field, json!(internal.parsed.digest_algorithm.name())],
            )
            .await
            .map_err(|_| None)?;
        let digest = Bytes::from_json(&digest).map(|b| b.0).unwrap_or_default();
        let matches = digest == internal.parsed.message_digest;
        reading.integrity = if whole_revision(reading) && matches { "valid" } else { "invalid" };
        Ok(internal)
    }
    .await;
    let internal = match outcome {
        Ok(internal) => internal,
        Err(error) => {
            // A CMS this engine cannot read is not evidence of tampering.
            reading.integrity = match error {
                Some(ParseError::Cms { reason: "unsupported", .. }) => "indeterminate",
                Some(ParseError::Cms { .. }) => "invalid",
                _ => "indeterminate",
            };
            return;
        }
    };
    reading.cryptography = verify_parsed(&internal);
    let signature_value = signature_value_of(&internal.signer_info);
    for token in &internal.timestamp_tokens {
        reading.tokens.push(check_timestamp_token(
            token,
            &Stamped::Bytes(signature_value.clone()),
            &internal.certificates,
        ));
    }
    reading.internal = Some(internal);
}

/// `readDocumentTimestamp`: `integrity` is whether the token stamps the
/// bytes it seals, `cryptography` whether the token itself is sound.
async fn read_document_timestamp(
    doc: &Rc<dyn DocumentHandle>,
    reading: &mut Reading,
) -> Result<(), Error> {
    let field = field_of(&reading.signature);
    let Ok(contents) = doc.call("signatures.getContents", None, vec![field.clone()]).await else {
        return Ok(());
    };
    let contents = Bytes::from_json(&contents).map(|b| b.0).unwrap_or_default();
    let digest_doc = doc.clone();
    let stamped = Stamped::DigestWith(Rc::new(move |algorithm: Digest| {
        let doc = digest_doc.clone();
        let field = field.clone();
        Promise::spawn(async move {
            let digest = doc
                .call("signatures.getDigest", None, vec![field, json!(algorithm.name())])
                .await?;
            Ok(Bytes::from_json(&digest).map(|b| b.0).unwrap_or_default())
        })
    }));
    // The engine couldn't hash the sealed bytes: nothing is known about the token.
    let Ok(check) = check_timestamp_token_async(&contents, &stamped, &[]).await else {
        return Ok(());
    };
    reading.cms = check.token.as_ref().map(|t| t.parsed.to_json());
    if check.problem == Some(TimestampProblem::Unreadable) {
        reading.token = Some(check);
        return Ok(());
    }
    let stamps_these_bytes = check.problem != Some(TimestampProblem::Imprint);
    reading.integrity =
        if whole_revision(reading) && stamps_these_bytes { "valid" } else { "invalid" };
    // A token over other bytes may be sound in itself: judge it against the
    // digest it does stamp.
    reading.cryptography = if stamps_these_bytes {
        check.verdict
    } else {
        let info = check.info.as_ref().expect("an imprint problem has the info");
        check_timestamp_token(
            &contents,
            &Stamped::Digest {
                digest: info.imprint.clone(),
                algorithm: info.imprint_algorithm.name().to_string(),
            },
            &[],
        )
        .verdict
    };
    reading.token = Some(check);
    Ok(())
}

/// `judgeToken`: a checked token, with its authority judged at the earliest
/// independent proof of the token (`covered`), or now.
pub async fn judge_token(
    check: &TimestampCheck,
    trust: Option<Rc<dyn TrustPort>>,
    trust_check: &TrustCheck,
    covered: Option<&ProvenTime>,
    pool: &ValidationPool,
    certificates: &[Certificate],
) -> Result<JudgedToken, Error> {
    let at = &covered.map_or(ValidationTime::Now, |c| timestamp_time(&c.gen_time));
    let gen_time = match &check.info {
        Some(info) => Some(
            crate::der::iso_string(info.gen_time)
                .ok_or_else(|| Error::named("RangeError", "Invalid time value"))?,
        ),
        None => None,
    };
    let authority_certificate = check.token.as_ref().map(|t| t.parsed.signer_certificate.clone());
    let qualifying = trust.clone();
    // A token that can't be read far enough has no authority to judge.
    let authority = if let Some(limit) = &pool.store_limit {
        beyond_limits(limit.clone(), Vec::new())
    } else if let (Some(token), Some(info)) = (&check.token, &check.info) {
        let mut offered = certificates.to_vec();
        offered.extend(pool.certificates());
        validate_timestamp_authority(TimestampAuthorityInput {
            token,
            certificates: &offered,
            trust,
            trust_check: Some(trust_check.clone()),
            at: Some(at.clone()),
            gen_time: info.gen_time,
            checks: Some(pool.checks()),
        })
        .await?
    } else {
        ChainJudgement {
            status: TrustStatus::Unknown,
            reason: check.detail.clone(),
            path: None,
            without_issuer: None,
            problem: Some(TrustProblem::Other),
            trusted_through: None,
            gaps: Vec::new(),
            paths: Vec::new(),
        }
    };
    let status = authority.status;
    let trusted = status == TrustStatus::Trusted;
    let path = authority.path.filter(|_| trusted);
    let held = if trusted { authority.paths } else { Vec::new() };
    let revocation = match &path {
        Some(_) => {
            revocation_of(paths_revocation(pool, &held, at.time(), AnswersFrom::Anywhere)?, at)?
        }
        None => Revocation {
            status: Status::Unknown,
            answered: false,
            reason: Some(pool.store_limit.clone().unwrap_or_else(|| {
                "the authority is not trusted, so there is no issuer to check an answer against"
                    .to_string()
            })),
        },
    };
    let authority_name = match &authority_certificate {
        Some(der) => crate::signers::certificate_common_name(der)?,
        None => None,
    };
    // Proof that the authority's certificate was withdrawn by the time it is
    // judged at.
    let revoked = trusted && revocation.status == Status::Revoked;
    // A valid token can establish a time for trust even when its
    // authority's revocation is unknown. Qualification needs evidence for
    // every timestamp that establishes that time.
    let revocation_checked =
        revocation.status == Status::Good && covered.is_none_or(|c| c.revocation_checked);
    let summary = if check.verdict == Cryptography::Valid
        && !revoked
        && gen_time.is_some()
        && authority_certificate.is_some()
    {
        if trusted { "valid" } else { "valid-untrusted" }
    } else if check.verdict == Cryptography::Invalid || revoked {
        "invalid"
    } else {
        "indeterminate"
    };
    let qualification = authority_qualification(
        qualifying,
        trust_check,
        check,
        at,
        certificates,
        pool,
        summary,
        if revocation_checked { Status::Good } else { Status::Unknown },
    )
    .await?;
    Ok(JudgedToken {
        verdict: TimestampVerdict {
            cryptography: check.verdict,
            trust: status,
            trust_reason: authority.reason,
            trust_problem: authority.problem,
            trusted_through: authority.trusted_through,
            trust_gaps: authority.gaps,
            path: path.clone(),
            validation_time: at.clone(),
            revocation: revocation.status,
            revocation_answered: revocation.answered,
            revocation_reason: revocation.reason,
            authority_name,
            qualification,
            summary,
            stamped_at: gen_time,
            authority_certificate,
        },
        revocation_checked,
        path,
        held,
        without_issuer: authority.without_issuer,
    })
}

/// `authorityQualification`: what the EU's lists make of a token's
/// authority, asked at the time the authority is judged and at the token's
/// own time, with the certificates trust had. `None` without a source that
/// answers, and for a token without an authority's certificate or a time.
#[allow(clippy::too_many_arguments)]
async fn authority_qualification(
    trust: Option<Rc<dyn TrustPort>>,
    trust_check: &TrustCheck,
    check: &TimestampCheck,
    at: &ValidationTime,
    certificates: &[Certificate],
    pool: &ValidationPool,
    summary: &str,
    revocation: Status,
) -> Result<Option<TimestampQualification>, Error> {
    let (Some(trust), Some(token), Some(info)) = (trust, &check.token, &check.info) else {
        return Ok(None);
    };
    if !trust.has_qualification() {
        return Ok(None);
    }
    let authority = &token.parsed.signer_certificate;
    let pooled = pool.certificates();
    let candidates = token
        .certificates
        .iter()
        .chain(certificates)
        .chain(&pooled)
        .map(|certificate| certificate.raw.clone())
        .filter(|der| der != authority)
        .collect();
    let request = QualificationRequest {
        r#use: QualificationUse::Timestamps,
        at: iso(at.time())?,
        at_kind: at.at_kind(),
        check: trust_check.clone(),
        certificate: authority.clone(),
        candidates,
        stamped_at: Some(iso(info.gen_time)?),
    };
    Ok(match qualification_for(&trust, &request).await {
        Some(QualificationAnswer::Timestamps(answer)) => {
            Some(timestamp_qualification_of(&answer, summary, revocation))
        }
        _ => None,
    })
}

/// `toISOString`, which refuses a time that isn't one.
pub(crate) fn iso(ms: f64) -> Result<String, Error> {
    crate::der::iso_string(ms).ok_or_else(|| Error::named("RangeError", "Invalid time value"))
}

/// The members a reading's judgement gives its verdict, in the order of
/// upstream's object literal: from `trust` to `revocationReason`, with
/// `signerName` among them. `trustReason` and `revocationReason` only when
/// present, as the TypeScript leaves them out.
pub fn judgement_members(
    judgement: &Judgement,
    signer_name: Option<String>,
    out: &mut Map<String, Value>,
) {
    out.insert("trust".into(), json!(judgement.trust.name()));
    if let Some(reason) = &judgement.trust_reason {
        out.insert("trustReason".into(), json!(reason));
    }
    out.insert("trustProblem".into(), json!(judgement.trust_problem.map(TrustProblem::name)));
    out.insert("trustedThrough".into(), json!(judgement.trusted_through));
    out.insert("trustGaps".into(), json!(judgement.trust_gaps));
    out.insert("path".into(), path_json(judgement.path.as_deref()));
    out.insert("signerName".into(), json!(signer_name));
    out.insert("validationTime".into(), judgement.validation_time.to_json());
    out.insert("revocation".into(), json!(judgement.revocation.name()));
    out.insert("revocationAnswered".into(), json!(judgement.revocation_answered));
    if let Some(reason) = judgement.revocation_reason.as_ref().filter(|r| !r.is_empty()) {
        out.insert("revocationReason".into(), json!(reason));
    }
}
