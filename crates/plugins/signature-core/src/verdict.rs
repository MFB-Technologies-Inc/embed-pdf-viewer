//! `verdict.ts`: integrity, cryptography, trust, revocation, the
//! timestamp, long-term validation and modifications for every signature
//! of a document.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use epdf_kernel::Error;
use epdf_kernel::engine::DocumentHandle;
use serde_json::{Map, Value, json};

use crate::anchors::{TrustCheck, qualification_for};
use crate::cms::Cryptography;
use crate::judgement::{
    Judgement, Reading, Requested, SealedAnalysis, TimestampVerdict, iso, judge, judge_token,
    judgement_members, long_term_input_of, read,
};
use crate::long_term::{LongTermFindings, long_term_findings};
use crate::oids::Digest;
use crate::qualification::{
    QualificationAnswer, QualificationRequest, QualificationUse, SignatureQualification,
    signature_qualification_of,
};
use crate::revocation::fill::{DEFAULT_MAX_CRL_BYTES, fill_pool};
use crate::revocation::pool::{AnswersFrom, PoolPurpose, ValidationPool, read_validation_pool};
use crate::revocation::source::RevocationSource;
use crate::revocation::status::Status;
use crate::trust::{TrustPort, TrustStatus};
use crate::verify_timestamp::{Stamped, check_timestamp_token};

/// `ValidateSignaturesOptions`.
#[derive(Clone, Default)]
pub struct ValidateOptions {
    pub trust: Option<Rc<dyn TrustPort>>,
    /// `None` and `Some(Requested::Earliest)` both judge at the earliest
    /// trusted timestamp.
    pub validation_time: Option<Requested>,
    /// Where to ask for the answers the file lacks. Needs `trust`.
    pub revocation: Option<Rc<dyn RevocationSource>>,
    /// `persisted` (default) or `working-copy`.
    pub until: Option<String>,
}

/// JavaScript truthiness of a JSON value (`!signature.signed`).
pub(crate) fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|n| n != 0.0 && !n.is_nan()),
        Value::String(s) => !s.is_empty(),
        _ => !epdf_kernel::is_undefined(value),
    }
}

fn text(value: &Value, key: &str) -> Option<String> {
    value.get(key).and_then(Value::as_str).map(str::to_string)
}

/// The engine's analyses of a document's signatures, one for each
/// signature and `until`: what one says of the revision a signature seals
/// is the same either way, and reading the signature asks for it too. A
/// failure is kept as well: each reader handles it itself.
pub struct Analyses {
    doc: Rc<dyn DocumentHandle>,
    asked: RefCell<HashMap<String, Result<Value, Error>>>,
}

impl Analyses {
    fn new(doc: Rc<dyn DocumentHandle>) -> Analyses {
        Analyses { doc, asked: RefCell::new(HashMap::new()) }
    }

    /// `analysisOf`: the analysis of `signature` until `basis`.
    pub async fn of(&self, signature: &Value, basis: &str) -> Result<Value, Error> {
        let index = signature.get("index").cloned().unwrap_or(Value::Null);
        let key = format!("{} {basis}", value_text(&index));
        if let Some(answer) = self.asked.borrow().get(&key) {
            return answer.clone();
        }
        let input = json!({ "since": { "signatureIndex": index }, "until": basis });
        let answer = self.doc.call("signatures.analyze", None, vec![input]).await;
        self.asked.borrow_mut().insert(key, answer.clone());
        answer
    }
}

/// `validateSignatures`: one verdict per signed signature, as JSON.
///
/// `signatures` is a required member of the current `DocumentHandle`
/// (`DocumentHandle.ts:71`), so the TypeScript's `!doc.signatures` guard
/// never fires; an engine without the service refuses `signatures.list`.
pub async fn validate_signatures(
    doc: Rc<dyn DocumentHandle>,
    options: ValidateOptions,
) -> Result<Value, Error> {
    validate_with_pool(doc, options, None, None).await
}

/// `check` in [`validate_with_pool`]: told each reading and what the file
/// would hold for it; an error stops the validation.
pub type FindingsCheck<'a> = &'a dyn Fn(&Reading, &LongTermFindings) -> Result<(), Error>;

/// `validateWithPool`: read the persisted signatures against the file's
/// validation data, or against `proposed`, an addition to it.
pub async fn validate_with_pool(
    doc: Rc<dyn DocumentHandle>,
    options: ValidateOptions,
    proposed: Option<ValidationPool>,
    check: Option<FindingsCheck<'_>>,
) -> Result<Value, Error> {
    let snapshot = doc.call("signatures.list", None, vec![]).await?;
    let trust = options.trust.clone();
    let pool = match proposed {
        Some(pool) => pool,
        None => read_validation_pool(&doc, PoolPurpose::Validate).await?,
    };
    let until = options.until.as_deref().unwrap_or("persisted");
    let analyses = Analyses::new(doc.clone());
    let mut readings = Vec::new();
    for signature in
        snapshot.get("signatures").and_then(Value::as_array).cloned().unwrap_or_default()
    {
        if signature.get("signed").is_some_and(truthy) {
            let analysis = SealedAnalysis::Shared(&analyses, until);
            readings.push(read(&doc, &snapshot, &signature, &pool, &analysis).await?);
        }
    }

    // Long-term validation always speaks for the times the timestamps
    // prove, so that judgement is made whatever was asked for. It is the
    // answer too unless another time was asked for.
    let requested = options.validation_time.clone().unwrap_or(Requested::Earliest);
    // Every request this call makes to the port carries this one check.
    let trust_check = TrustCheck::new();
    if let (Some(source), Some(trust), None) = (&options.revocation, &trust, &pool.store_limit) {
        let times = match &requested {
            Requested::Earliest => vec![Requested::Earliest],
            other => vec![Requested::Earliest, other.clone()],
        };
        fill_pool(
            &readings,
            trust.clone(),
            &trust_check,
            &pool,
            source.clone(),
            DEFAULT_MAX_CRL_BYTES,
            &times,
        )
        .await?;
    }
    let at_timestamps =
        judge(&readings, trust.clone(), &pool, &Requested::Earliest, &trust_check).await?;
    let judged = match &requested {
        Requested::Earliest => None,
        other => Some(judge(&readings, trust.clone(), &pool, other, &trust_check).await?),
    };
    let judged = judged.as_ref().unwrap_or(&at_timestamps);

    let mut verdicts = Vec::new();
    for (index, reading) in readings.iter().enumerate() {
        let judgement = &judged.judgements[&index];
        let proof = &at_timestamps.judgements[&index];
        let modifications = modifications_of(&snapshot, &reading.signature, until, &analyses).await;
        // Unsaved edits reach a verdict through `modifications` only: the
        // sealed bytes, the certificate, the trust in it and its revocation
        // are the loaded file's either way. So the loaded file's own summary
        // takes one more analysis, and only when such edits were judged.
        let persisted =
            if modifications.get("basis").and_then(Value::as_str) == Some("working-copy") {
                modifications_of(&snapshot, &reading.signature, "persisted", &analyses).await
            } else {
                modifications.clone()
            };
        let summary_with = |changes: &Value| -> &'static str {
            let changes = changes.get("verdict").and_then(Value::as_str);
            if reading.integrity == "invalid"
                || reading.cryptography == Cryptography::Invalid
                || changes == Some("forbidden")
            {
                return "invalid";
            }
            if reading.integrity == "indeterminate"
                || reading.cryptography == Cryptography::Unsupported
                || changes == Some("indeterminate")
            {
                return "indeterminate";
            }
            // Proof that the certificate was withdrawn by the time it is
            // judged at: an answer along a path that holds, whether or not
            // that path vouches for the signer.
            if judgement.revocation == Status::Revoked {
                return "invalid";
            }
            if judgement.trust == TrustStatus::Trusted { "valid" } else { "valid-untrusted" }
        };
        let summary = summary_with(&modifications);
        let persisted_summary = summary_with(&persisted);
        // What the file holds: an answer that was only asked for is not in it.
        let findings = long_term_findings(&long_term_input_of(
            reading,
            proof,
            &at_timestamps.document_timestamps,
            &pool,
            AnswersFrom::File,
        )?)?;
        if let Some(check) = check {
            check(reading, &findings)?;
        }
        let mut out = Map::new();
        out.insert("signature".into(), reading.signature.clone());
        out.insert("integrity".into(), json!(reading.integrity));
        out.insert("cryptography".into(), json!(reading.cryptography.name()));
        judgement_members(judgement, reading.signer_name()?, &mut out);
        out.insert("modifications".into(), modifications);
        out.insert("summary".into(), json!(summary));
        out.insert("persistedSummary".into(), json!(persisted_summary));
        out.insert(
            "invalidationPredicted".into(),
            json!(summary == "invalid" && persisted_summary != "invalid"),
        );
        out.insert("shownSummary".into(), json!(shown_summary_of(summary, persisted_summary)));
        out.insert("cms".into(), reading.cms.clone().unwrap_or(Value::Null));
        out.insert(
            "timestamp".into(),
            judgement.timestamp.as_ref().map_or(Value::Null, TimestampVerdict::to_json),
        );
        out.insert("longTerm".into(), findings.verdict.to_json());
        let qualification = signer_qualification(
            trust.clone(),
            &trust_check,
            reading,
            judgement,
            &pool,
            [summary, persisted_summary],
        )
        .await?;
        out.insert("qualification".into(), json!(qualification));
        verdicts.push(Value::Object(out));
    }
    Ok(Value::Array(verdicts))
}

/// `signerQualification`: what the EU's lists make of a signature, asked at
/// the time its certificate was judged with the same certificates trust
/// had. `None` without a source that answers, and for a document timestamp.
async fn signer_qualification(
    trust: Option<Rc<dyn TrustPort>>,
    trust_check: &TrustCheck,
    reading: &Reading,
    judgement: &Judgement,
    pool: &ValidationPool,
    summaries: [&str; 2],
) -> Result<Option<SignatureQualification>, Error> {
    let (Some(trust), false, Some(internal)) = (trust, reading.is_timestamp, &reading.internal)
    else {
        return Ok(None);
    };
    if !trust.has_qualification() {
        return Ok(None);
    }
    let signer = &internal.signer_certificate.raw;
    let pooled = pool.certificates();
    let candidates = internal
        .certificates
        .iter()
        .chain(&pooled)
        .map(|certificate| certificate.raw.clone())
        .filter(|der| der != signer)
        .collect();
    let request = QualificationRequest {
        r#use: QualificationUse::Signatures,
        at: iso(judgement.validation_time.time())?,
        at_kind: judgement.validation_time.at_kind(),
        check: trust_check.clone(),
        certificate: signer.clone(),
        candidates,
        stamped_at: None,
    };
    let Some(QualificationAnswer::Signatures(answer)) = qualification_for(&trust, &request).await
    else {
        return Ok(None);
    };
    let revocation = match &judgement.relies_on {
        Some(relied) if !relied.revocation_checked => Status::Unknown,
        _ => judgement.revocation,
    };
    Ok(Some(signature_qualification_of(&answer, summaries, revocation)))
}

/// The summaries from the worst to the best (`document-verdict.ts`).
const WORST_FIRST: [&str; 4] = ["invalid", "indeterminate", "valid-untrusted", "valid"];

/// `shownSummaryOf`: the answer to show for a verdict's two summaries: the
/// worse of the two, so it never reads better than the loaded file, but for
/// a signature that holds in the loaded file and that a save would
/// invalidate, which keeps the loaded file's answer.
pub fn shown_summary_of(summary: &'static str, persisted_summary: &'static str) -> &'static str {
    let holds = |s: &str| s == "valid" || s == "valid-untrusted";
    let invalidation_predicted = summary == "invalid" && persisted_summary != "invalid";
    if invalidation_predicted && holds(persisted_summary) {
        return persisted_summary;
    }
    let rank = |s: &str| WORST_FIRST.iter().position(|w| *w == s);
    if rank(persisted_summary) < rank(summary) { persisted_summary } else { summary }
}

/// `verifyTimestampToken`: an RFC 3161 token over any digest, its authority
/// judged now from the answers it carries itself.
pub async fn verify_timestamp_token(
    token: &[u8],
    digest: &[u8],
    algorithm: Digest,
    trust: Option<Rc<dyn TrustPort>>,
) -> Result<Value, Error> {
    let check = check_timestamp_token(
        token,
        &Stamped::Digest { digest: digest.to_vec(), algorithm: algorithm.name().to_string() },
        &[],
    );
    let pool = ValidationPool::new(None);
    if let Some(token) = &check.token {
        pool.add_carried(&token.certificates, &token.revocation);
    }
    let trust_check = TrustCheck::new();
    let judged = judge_token(&check, trust, &trust_check, None, &pool, &[]).await?;
    Ok(judged.verdict.to_json())
}

/// `modificationsOf`: what changed after the signature, from the engine's
/// revision analysis. A signature that seals the last revision is
/// `unchanged` without analysis.
async fn modifications_of(
    snapshot: &Value,
    signature: &Value,
    until: &str,
    analyses: &Analyses,
) -> Value {
    let revision = signature.get("revisionIndex").and_then(Value::as_f64);
    let Some(revision) = revision else {
        return json!({
            "verdict": "indeterminate",
            "detail": "the signature seals no whole revision",
            "basis": "persisted",
        });
    };
    let revisions = snapshot.get("revisions").and_then(Value::as_array).map_or(0, Vec::len) as f64;
    if until == "persisted" && revision == revisions - 1.0 {
        return json!({ "verdict": "unchanged", "basis": "persisted" });
    }
    match analyses.of(signature, until).await {
        Err(error) => json!({
            "verdict": "indeterminate",
            "detail": format!("analysis failed: {}", error.message),
            "basis": "persisted",
        }),
        Ok(analysis) => {
            let current = analysis.get("current").cloned().unwrap_or(Value::Null);
            let primary = current.get("primary").filter(|p| !p.is_null());
            let object =
                |p: &Value| p.get("objectNumber").map_or_else(|| "undefined".into(), value_text);
            let detail = match primary {
                Some(p) if text(p, "verdict").as_deref() == Some("forbidden") => Some(format!(
                    "object {}, {}{}",
                    object(p),
                    p.get("rule").map_or_else(|| "undefined".into(), value_text),
                    text(p, "detail")
                        .filter(|d| !d.is_empty())
                        .map(|d| format!(": {d}"))
                        .unwrap_or_default()
                )),
                Some(p) if text(p, "verdict").as_deref() == Some("incomplete") => Some(format!(
                    "object {}: {}",
                    object(p),
                    text(p, "detail").unwrap_or_else(|| "incomplete evidence".into())
                )),
                _ => None,
            };
            let mut out = Map::new();
            out.insert("verdict".into(), current.get("verdict").cloned().unwrap_or(Value::Null));
            if let Some(detail) = detail {
                out.insert("detail".into(), json!(detail));
            }
            out.insert(
                "basis".into(),
                analysis.get("basis").and_then(|b| b.get("source")).cloned().unwrap_or(Value::Null),
            );
            let later = analysis.get("later").cloned().unwrap_or(Value::Null);
            let count = later.get("revisionCount").and_then(Value::as_f64).unwrap_or(0.0);
            if count > 0.0 {
                out.insert("laterRevisions".into(), later["revisionCount"].clone());
            }
            if later
                .get("undoneObjectNumbers")
                .and_then(Value::as_array)
                .is_some_and(|a| !a.is_empty())
            {
                out.insert("undone".into(), json!(true));
            }
            Value::Object(out)
        }
    }
}

/// A value as a template literal prints it.
fn value_text(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Number(n) => crate::number_text(n.as_f64().unwrap_or(0.0)),
        Value::Null => "null".into(),
        other => other.to_string(),
    }
}
