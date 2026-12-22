//! `qualification.ts`: qualified status, what EU law makes of a signature, a
//! seal or a timestamp, from the EU's trusted lists (ETSI TS 119 615). A
//! source works out the certificate's answers and the device's; the
//! signature's own answer, and a timestamp's, are added here from the
//! verdict's facts. It is a second answer beside trust, and trust never
//! reads it.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::anchors::{AtKind, GapReason, TrustCheck, TrustSource, TrustSourceGap, TrustUse, wire};
use crate::revocation::status::Status;

/// `QualifiedStatus`: each answer of the procedure.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum QualifiedStatus {
    Qualified,
    NotQualified,
    Unknown,
}

/// `QualificationProblem`: why a signature or a timestamp isn't qualified.
/// A source's answer passes its own text through unchanged, so the answer
/// types hold it as a `String`; this is the set core writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum QualificationProblem {
    NotListed,
    NotGranted,
    NotAQualifiedCertificate,
    DeviceNotQualified,
    SignatureInvalid,
    SignatureNotChecked,
    RevocationNotChecked,
    SourceUnavailable,
    SourceOutOfDate,
    ListInconsistent,
    ProviderNameDiffers,
    ListNotUnderstood,
    CertificateInconsistent,
    KindsConflict,
    TimesDisagree,
    SourcesDisagree,
    Other,
}

/// `QualificationWarning`: what doesn't fit and changes no answer. Held as a
/// `String` in an answer, as [`QualificationProblem`] is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum QualificationWarning {
    ServiceListedTwice,
    SeveralTypes,
    KindUnknown,
    Other,
}

/// `QualifiedFor`: what the lists said about a certificate at one time.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QualifiedFor {
    /// ISO 8601.
    pub at: String,
    pub for_signatures: QualifiedStatus,
    pub for_seals: QualifiedStatus,
    pub for_websites: QualifiedStatus,
}

/// `CertificateQualification`: what the lists make of the certificate that
/// signed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CertificateQualification {
    /// A qualified certificate for electronic signatures, at both times.
    pub for_signatures: QualifiedStatus,
    /// A qualified certificate for electronic seals, at both times.
    pub for_seals: QualifiedStatus,
    /// A qualified certificate for website authentication, at both times.
    pub for_websites: QualifiedStatus,
    /// At the time the signature is judged.
    pub when_judged: QualifiedFor,
    /// On the day the certificate was issued: its `notBefore`.
    pub when_issued: QualifiedFor,
    /// The listed services the certificate's path ends at.
    pub services: Vec<TrustSource>,
}

/// `AuthorityAt`: an authority's answer at one time.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuthorityAt {
    /// ISO 8601.
    pub at: String,
    pub authority: QualifiedStatus,
}

/// `QualificationRequest['use']`: what a source is asked about. A
/// document certification is a signature for qualification purposes, so
/// the trust request's `certification` has no counterpart here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum QualificationUse {
    Signatures,
    Timestamps,
}

impl QualificationUse {
    /// The use as upstream spells it.
    pub fn name(self) -> &'static str {
        match self {
            QualificationUse::Signatures => "signatures",
            QualificationUse::Timestamps => "timestamps",
        }
    }

    /// The trust request's use this one narrows.
    pub fn trust_use(self) -> TrustUse {
        match self {
            QualificationUse::Signatures => TrustUse::Signatures,
            QualificationUse::Timestamps => TrustUse::Timestamps,
        }
    }
}

/// `QualificationRequest`: what a source is asked about one certificate:
/// the trust request, its `use` narrowed to `signatures` or `timestamps`,
/// and a second time. `check` carries nothing to read and stays out of the
/// JSON, as a [`crate::anchors::TrustRequest`]'s does.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QualificationRequest {
    pub r#use: QualificationUse,
    /// The time it is judged at (ISO 8601).
    pub at: String,
    /// How `at` was set.
    pub at_kind: AtKind,
    /// The same value as the trust requests of the same check carry.
    #[serde(skip)]
    pub check: TrustCheck,
    /// The certificate judged (DER).
    #[serde(with = "wire::der")]
    pub certificate: Vec<u8>,
    /// Every other certificate at hand (DER).
    #[serde(with = "wire::ders")]
    pub candidates: Vec<Vec<u8>>,
    /// `stampedAt`: for a timestamp, the time the token states (ISO 8601).
    /// `None` for a signer, whose second time is its certificate's
    /// `notBefore`.
    pub stamped_at: Option<String>,
}

/// `SignerQualificationAnswer`: a source's answer about a signer's
/// certificate.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignerQualificationAnswer {
    pub certificate: CertificateQualification,
    pub device: Option<QualifiedStatus>,
    /// Why the certificate isn't qualified for signatures or seals, or why
    /// that can't be told: a [`QualificationProblem`] text, or the
    /// source's own.
    pub problem: Option<String>,
    /// [`QualificationWarning`] texts, or the source's own.
    pub warnings: Vec<String>,
    pub gaps: Vec<TrustSourceGap>,
}

/// `AuthorityQualificationAnswer`: a source's answer about a timestamp
/// authority's certificate.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthorityQualificationAnswer {
    pub authority: QualifiedStatus,
    pub when_judged: AuthorityAt,
    pub when_stamped: AuthorityAt,
    pub services: Vec<TrustSource>,
    /// A [`QualificationProblem`] text, or the source's own.
    pub problem: Option<String>,
    /// [`QualificationWarning`] texts, or the source's own.
    pub warnings: Vec<String>,
    pub gaps: Vec<TrustSourceGap>,
}

/// `QualificationAnswer`, told apart by its `use`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "use", rename_all = "lowercase")]
pub enum QualificationAnswer {
    Signatures(SignerQualificationAnswer),
    Timestamps(AuthorityQualificationAnswer),
}

/// `SignatureQualification['kind']`: what a signature is, or would be: a
/// person's signature or an organization's seal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum QualificationKind {
    Signature,
    Seal,
}

/// `SignatureQualification`: what EU law makes of a signature, from the
/// EU's trusted lists (ETSI TS 119 615).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignatureQualification {
    /// Whether it is a qualified electronic signature or seal: valid in the
    /// loaded file and in what a save would write, its certificate qualified
    /// for one kind at both times, and its key in a qualified device.
    pub signature: QualifiedStatus,
    /// `None` when neither can be told.
    pub kind: Option<QualificationKind>,
    pub certificate: CertificateQualification,
    /// Whether the key was in a qualified signature creation device at the
    /// time judged. `None` when the certificate is qualified for neither
    /// signatures nor seals.
    pub device: Option<QualifiedStatus>,
    /// Why `signature` isn't `qualified`: a [`QualificationProblem`] text,
    /// or the source's own. `None` when it is.
    pub problem: Option<String>,
    pub warnings: Vec<String>,
    /// The lists that couldn't be used.
    pub gaps: Vec<TrustSourceGap>,
}

/// `TimestampQualification`: what EU law makes of a timestamp, from the
/// EU's trusted lists (ETSI TS 119 615).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimestampQualification {
    /// Whether it is a qualified electronic timestamp: the token is valid
    /// and its authority qualified.
    pub timestamp: QualifiedStatus,
    /// Whether the authority was a granted qualified timestamp service, at
    /// both times.
    pub authority: QualifiedStatus,
    /// At the time the authority is judged.
    pub when_judged: AuthorityAt,
    /// At the time the token states, its `stampedAt`.
    pub when_stamped: AuthorityAt,
    /// The listed services the authority's certificate matches.
    pub services: Vec<TrustSource>,
    /// Why `timestamp` isn't `qualified`. `None` when it is.
    pub problem: Option<String>,
    pub warnings: Vec<String>,
    pub gaps: Vec<TrustSourceGap>,
}

impl QualificationProblem {
    /// The problem as upstream spells it.
    pub fn name(self) -> &'static str {
        match self {
            QualificationProblem::NotListed => "not-listed",
            QualificationProblem::NotGranted => "not-granted",
            QualificationProblem::NotAQualifiedCertificate => "not-a-qualified-certificate",
            QualificationProblem::DeviceNotQualified => "device-not-qualified",
            QualificationProblem::SignatureInvalid => "signature-invalid",
            QualificationProblem::SignatureNotChecked => "signature-not-checked",
            QualificationProblem::RevocationNotChecked => "revocation-not-checked",
            QualificationProblem::SourceUnavailable => "source-unavailable",
            QualificationProblem::SourceOutOfDate => "source-out-of-date",
            QualificationProblem::ListInconsistent => "list-inconsistent",
            QualificationProblem::ProviderNameDiffers => "provider-name-differs",
            QualificationProblem::ListNotUnderstood => "list-not-understood",
            QualificationProblem::CertificateInconsistent => "certificate-inconsistent",
            QualificationProblem::KindsConflict => "kinds-conflict",
            QualificationProblem::TimesDisagree => "times-disagree",
            QualificationProblem::SourcesDisagree => "sources-disagree",
            QualificationProblem::Other => "other",
        }
    }
}

impl QualificationAnswer {
    /// `answer.use`.
    pub fn r#use(&self) -> QualificationUse {
        match self {
            QualificationAnswer::Signatures(_) => QualificationUse::Signatures,
            QualificationAnswer::Timestamps(_) => QualificationUse::Timestamps,
        }
    }

    /// `answer.problem`.
    pub fn problem(&self) -> Option<&str> {
        match self {
            QualificationAnswer::Signatures(answer) => answer.problem.as_deref(),
            QualificationAnswer::Timestamps(answer) => answer.problem.as_deref(),
        }
    }

    /// `answer.warnings`.
    pub fn warnings(&self) -> &[String] {
        match self {
            QualificationAnswer::Signatures(answer) => &answer.warnings,
            QualificationAnswer::Timestamps(answer) => &answer.warnings,
        }
    }

    /// `answer.gaps`.
    pub fn gaps(&self) -> &[TrustSourceGap] {
        match self {
            QualificationAnswer::Signatures(answer) => &answer.gaps,
            QualificationAnswer::Timestamps(answer) => &answer.gaps,
        }
    }
}

/// `SUMMARY_RANK`: what a signature's summary says, from worst to best. A
/// summary that isn't one of the four ranks as none of them does.
fn summary_rank(summary: &str) -> Option<u8> {
    match summary {
        "invalid" => Some(0),
        "indeterminate" => Some(1),
        "valid-untrusted" => Some(2),
        "valid" => Some(3),
        _ => None,
    }
}

/// `signatureQualificationOf`: the signature's answer, from its
/// certificate's and device's and from its summaries: the worse of `summary`
/// and `persistedSummary` counts, as a signature's headline never reads
/// better than the file that was opened. Qualified needs `revocation` to be
/// `good`: a certificate nobody vouched for at the time may have been
/// withdrawn.
pub fn signature_qualification_of(
    answer: &SignerQualificationAnswer,
    summaries: [&str; 2],
    revocation: Status,
) -> SignatureQualification {
    let certificate = &answer.certificate;
    let device = answer.device;
    let worst = if summary_rank(summaries[0]) <= summary_rank(summaries[1]) {
        summaries[0]
    } else {
        summaries[1]
    };
    let kind = if certificate.for_signatures == QualifiedStatus::Qualified {
        Some(QualificationKind::Signature)
    } else if certificate.for_seals == QualifiedStatus::Qualified {
        Some(QualificationKind::Seal)
    } else {
        None
    };
    let result = |signature: QualifiedStatus, problem: Option<String>| SignatureQualification {
        signature,
        kind,
        certificate: certificate.clone(),
        device,
        problem,
        warnings: answer.warnings.clone(),
        gaps: answer.gaps.clone(),
    };
    let named = |problem: QualificationProblem| Some(problem.name().to_string());
    let own_or = |problem: QualificationProblem| {
        Some(answer.problem.clone().unwrap_or_else(|| problem.name().to_string()))
    };
    if worst == "invalid" {
        return result(
            QualifiedStatus::NotQualified,
            named(QualificationProblem::SignatureInvalid),
        );
    }
    if kind.is_none() {
        let undecided = certificate.for_signatures == QualifiedStatus::Unknown
            || certificate.for_seals == QualifiedStatus::Unknown;
        return if undecided {
            result(QualifiedStatus::Unknown, own_or(QualificationProblem::Other))
        } else {
            result(
                QualifiedStatus::NotQualified,
                own_or(QualificationProblem::NotAQualifiedCertificate),
            )
        };
    }
    if device == Some(QualifiedStatus::NotQualified) {
        return result(
            QualifiedStatus::NotQualified,
            named(QualificationProblem::DeviceNotQualified),
        );
    }
    if device != Some(QualifiedStatus::Qualified) {
        return result(QualifiedStatus::Unknown, own_or(QualificationProblem::Other));
    }
    if worst != "valid" {
        return result(QualifiedStatus::Unknown, named(QualificationProblem::SignatureNotChecked));
    }
    if revocation == Status::Good {
        result(QualifiedStatus::Qualified, None)
    } else {
        result(QualifiedStatus::Unknown, named(QualificationProblem::RevocationNotChecked))
    }
}

/// `timestampQualificationOf`: a timestamp's answer, from its authority's
/// and from the token's summary. Qualified needs `revocation`, the
/// authority's path's, to be `good`, as a signature's does.
pub fn timestamp_qualification_of(
    answer: &AuthorityQualificationAnswer,
    summary: &str,
    revocation: Status,
) -> TimestampQualification {
    let authority = answer.authority;
    let named = |problem: QualificationProblem| Some(problem.name().to_string());
    let own_or = |problem: QualificationProblem| {
        Some(answer.problem.clone().unwrap_or_else(|| problem.name().to_string()))
    };
    let (timestamp, problem) = if summary == "invalid" {
        (QualifiedStatus::NotQualified, named(QualificationProblem::SignatureInvalid))
    } else if authority == QualifiedStatus::NotQualified {
        (QualifiedStatus::NotQualified, own_or(QualificationProblem::NotGranted))
    } else if authority == QualifiedStatus::Unknown {
        (QualifiedStatus::Unknown, own_or(QualificationProblem::Other))
    } else if summary != "valid" {
        (QualifiedStatus::Unknown, named(QualificationProblem::SignatureNotChecked))
    } else if revocation == Status::Good {
        (QualifiedStatus::Qualified, None)
    } else {
        (QualifiedStatus::Unknown, named(QualificationProblem::RevocationNotChecked))
    };
    TimestampQualification {
        timestamp,
        authority,
        when_judged: answer.when_judged.clone(),
        when_stamped: answer.when_stamped.clone(),
        services: answer.services.clone(),
        problem,
        warnings: answer.warnings.clone(),
        gaps: answer.gaps.clone(),
    }
}

/// `isQualificationTime`: a calendar date, or a date-time with `Z` or an
/// offset, that names a day that exists. `Date.parse` alone normalizes
/// February 30.
pub fn is_qualification_time(value: &Value) -> bool {
    value.as_str().is_some_and(is_qualification_text)
}

/// [`is_qualification_time`] for a text.
pub(crate) fn is_qualification_text(value: &str) -> bool {
    QualificationTime::read(value)
        .is_some_and(|time| time.day <= days_in_month(time.year, time.month))
}

/// The instant a qualification time names, in epoch milliseconds, as
/// `Date.parse` reads it: `None` for a text [`is_qualification_time`]
/// refuses. A day past its month's end rolls over, as `Date.parse`'s does,
/// but such a text is refused before it is read here.
pub(crate) fn qualification_instant(value: &str) -> Option<f64> {
    is_qualification_text(value).then(|| QualificationTime::read(value)).flatten().map(|t| t.ms)
}

/// A text that matches
/// `^(\d{4}-\d{2}-\d{2})(?:T\d{2}:\d{2}(?::\d{2}(?:\.\d+)?)?(?:Z|[+-]\d{2}:?\d{2}))?$`
/// and that `Date.parse` reads as a finite time, its parts and that time.
struct QualificationTime {
    year: i64,
    month: i64,
    day: i64,
    ms: f64,
}

impl QualificationTime {
    fn read(value: &str) -> Option<QualificationTime> {
        fn digits(s: &str, n: usize) -> Option<(i64, &str)> {
            let head = s.get(..n).filter(|head| head.bytes().all(|b| b.is_ascii_digit()))?;
            Some((head.parse().ok()?, &s[n..]))
        }
        let (year, rest) = digits(value, 4)?;
        let (month, rest) = digits(rest.strip_prefix('-')?, 2)?;
        let (day, rest) = digits(rest.strip_prefix('-')?, 2)?;
        // `Date.parse` takes any day from 1 to 31 in any month.
        if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
            return None;
        }
        let days = days_from_civil(year, month, 1) + day - 1;
        if rest.is_empty() {
            return Some(QualificationTime { year, month, day, ms: days as f64 * DAY_MS });
        }
        let (hours, rest) = digits(rest.strip_prefix('T')?, 2)?;
        let (minutes, mut rest) = digits(rest.strip_prefix(':')?, 2)?;
        let (mut seconds, mut millis, mut fraction) = (0, 0.0, false);
        if let Some(r) = rest.strip_prefix(':') {
            (seconds, rest) = digits(r, 2)?;
            if let Some(r) = rest.strip_prefix('.') {
                let len = r.bytes().take_while(u8::is_ascii_digit).count();
                if len == 0 {
                    return None;
                }
                // Past the milliseconds, digits are dropped, but any of them
                // keeps 24:00 from being the end of a day.
                millis = r[..len.min(3)].parse::<f64>().ok()? * 10f64.powi(3 - len.min(3) as i32);
                fraction = r[..len].bytes().any(|b| b != b'0');
                rest = &r[len..];
            }
        }
        let offset = if rest == "Z" {
            0
        } else {
            let sign = match rest.as_bytes().first()? {
                b'+' => 1,
                b'-' => -1,
                _ => return None,
            };
            let (offset_hours, r) = digits(&rest[1..], 2)?;
            let r = r.strip_prefix(':').unwrap_or(r);
            let (offset_minutes, r) = digits(r, 2)?;
            if !r.is_empty() || offset_hours > 23 || offset_minutes > 59 {
                return None;
            }
            sign * (offset_hours * 60 + offset_minutes)
        };
        // 24:00 is the end of the day, and nothing past it.
        let end_of_day = hours == 24 && minutes == 0 && seconds == 0 && !fraction;
        if (hours > 23 && !end_of_day) || minutes > 59 || seconds > 59 {
            return None;
        }
        let ms = days as f64 * DAY_MS
            + ((hours * 60 + minutes - offset) * 60 + seconds) as f64 * 1000.0
            + millis;
        Some(QualificationTime { year, month, day, ms })
    }
}

const DAY_MS: f64 = 86_400_000.0;

/// Days from 1970-01-01 to `year-month-day` in the proleptic Gregorian
/// calendar.
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let day_of_year = (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

fn days_in_month(year: i64, month: i64) -> i64 {
    days_from_civil(year + month / 12, month % 12 + 1, 1) - days_from_civil(year, month, 1)
}

const STATUSES: [&str; 3] = ["qualified", "not-qualified", "unknown"];

/// `isObject`: an object, which a host's `undefined` is not.
fn object(value: Option<&Value>) -> Option<&serde_json::Map<String, Value>> {
    value.filter(|value| !epdf_kernel::is_undefined(value)).and_then(Value::as_object)
}

fn is_status(value: Option<&Value>) -> bool {
    value.and_then(Value::as_str).is_some_and(|status| STATUSES.contains(&status))
}

fn is_time(value: Option<&Value>) -> bool {
    value.is_some_and(is_qualification_time)
}

fn is_list_of(value: Option<&Value>, each: impl Fn(&Value) -> bool) -> bool {
    value.and_then(Value::as_array).is_some_and(|items| items.iter().all(each))
}

fn is_text(value: Option<&Value>) -> bool {
    value.is_some_and(Value::is_string)
}

fn is_null(value: Option<&Value>) -> bool {
    value.is_some_and(Value::is_null)
}

fn is_source(value: &Value) -> bool {
    object(Some(value))
        .is_some_and(|source| is_text(source.get("kind")) && is_text(source.get("name")))
}

fn is_gap(value: &Value) -> bool {
    object(Some(value)).is_some_and(|gap| {
        gap.get("source").is_some_and(is_source)
            && is_text(gap.get("reason"))
            && (is_null(gap.get("detail")) || is_text(gap.get("detail")))
    })
}

const CERTIFICATE_USES: [&str; 3] = ["forSignatures", "forSeals", "forWebsites"];

fn is_qualified_for(value: Option<&Value>) -> bool {
    object(value).is_some_and(|time| {
        is_time(time.get("at")) && CERTIFICATE_USES.iter().all(|key| is_status(time.get(*key)))
    })
}

fn is_authority_at(value: Option<&Value>) -> bool {
    object(value).is_some_and(|time| is_time(time.get("at")) && is_status(time.get("authority")))
}

/// `hasQualificationShape`: unknown problem and warning codes are allowed
/// for forward compatibility.
fn has_qualification_shape(answer: &Value, r#use: QualificationUse) -> bool {
    let Some(answer) = object(Some(answer)) else { return false };
    if answer.get("use").and_then(Value::as_str) != Some(r#use.name()) {
        return false;
    }
    let common = (is_null(answer.get("problem")) || is_text(answer.get("problem")))
        && is_list_of(answer.get("warnings"), Value::is_string)
        && is_list_of(answer.get("gaps"), is_gap);
    if !common {
        return false;
    }
    if r#use == QualificationUse::Timestamps {
        return is_status(answer.get("authority"))
            && is_authority_at(answer.get("whenJudged"))
            && is_authority_at(answer.get("whenStamped"))
            && is_list_of(answer.get("services"), is_source);
    }
    let Some(certificate) = object(answer.get("certificate")) else { return false };
    CERTIFICATE_USES.iter().all(|key| is_status(certificate.get(*key)))
        && is_qualified_for(certificate.get("whenJudged"))
        && is_qualified_for(certificate.get("whenIssued"))
        && is_list_of(certificate.get("services"), is_source)
        && (is_null(answer.get("device")) || is_status(answer.get("device")))
}

/// `consistent`: a source may decline to decide, but a definite answer must
/// hold at both times.
fn consistent(status: QualifiedStatus, first: QualifiedStatus, second: QualifiedStatus) -> bool {
    status == QualifiedStatus::Unknown || (status == first && status == second)
}

/// The three kinds of a [`QualifiedFor`] or a [`CertificateQualification`],
/// in `CERTIFICATE_USES` order.
fn kinds(
    for_signatures: QualifiedStatus,
    for_seals: QualifiedStatus,
    for_websites: QualifiedStatus,
) -> [QualifiedStatus; 3] {
    [for_signatures, for_seals, for_websites]
}

fn kinds_of_time(time: &QualifiedFor) -> [QualifiedStatus; 3] {
    kinds(time.for_signatures, time.for_seals, time.for_websites)
}

fn kinds_of_certificate(certificate: &CertificateQualification) -> [QualifiedStatus; 3] {
    kinds(certificate.for_signatures, certificate.for_seals, certificate.for_websites)
}

/// `isQualificationAnswer`: an answer of the shape `use` asks for, whose
/// definite answers hold at both times and qualify at most one kind.
pub fn is_qualification_answer(answer: &Value, r#use: QualificationUse) -> bool {
    if !has_qualification_shape(answer, r#use) {
        return false;
    }
    let Ok(answer) = serde_json::from_value::<QualificationAnswer>(answer.clone()) else {
        return false;
    };
    match answer {
        QualificationAnswer::Timestamps(answer) => consistent(
            answer.authority,
            answer.when_judged.authority,
            answer.when_stamped.authority,
        ),
        QualificationAnswer::Signatures(answer) => {
            let certificate = &answer.certificate;
            let all = kinds_of_certificate(certificate);
            let judged = kinds_of_time(&certificate.when_judged);
            let issued = kinds_of_time(&certificate.when_issued);
            let single_kind = |kinds: &[QualifiedStatus; 3]| {
                kinds.iter().filter(|status| **status == QualifiedStatus::Qualified).count() <= 1
            };
            [&all, &judged, &issued].into_iter().all(single_kind)
                && (0..3).all(|key| consistent(all[key], judged[key], issued[key]))
        }
    }
}

/// `failedQualification`: what a source that failed answers: nothing known,
/// and a gap named after the member.
pub fn failed_qualification(request: &QualificationRequest, detail: &str) -> QualificationAnswer {
    let gap = TrustSourceGap {
        source: TrustSource::App { name: "qualification()".into() },
        reason: GapReason::NotLoaded,
        detail: Some(detail.to_string()),
    };
    unknown_qualification(request, QualificationProblem::SourceUnavailable, vec![gap], None)
}

/// `unknownQualification`: an answer that decides nothing, for `problem`.
pub fn unknown_qualification(
    request: &QualificationRequest,
    problem: QualificationProblem,
    gaps: Vec<TrustSourceGap>,
    issued_at: Option<&str>,
) -> QualificationAnswer {
    let problem = Some(problem.name().to_string());
    let unknown = QualifiedStatus::Unknown;
    if request.r#use == QualificationUse::Timestamps {
        return QualificationAnswer::Timestamps(AuthorityQualificationAnswer {
            authority: unknown,
            when_judged: AuthorityAt { at: request.at.clone(), authority: unknown },
            when_stamped: AuthorityAt {
                at: request.stamped_at.clone().unwrap_or_else(|| request.at.clone()),
                authority: unknown,
            },
            services: Vec::new(),
            problem,
            warnings: Vec::new(),
            gaps,
        });
    }
    let undecided = |at: &str| QualifiedFor {
        at: at.to_string(),
        for_signatures: unknown,
        for_seals: unknown,
        for_websites: unknown,
    };
    QualificationAnswer::Signatures(SignerQualificationAnswer {
        certificate: CertificateQualification {
            for_signatures: unknown,
            for_seals: unknown,
            for_websites: unknown,
            when_judged: undecided(&request.at),
            when_issued: undecided(issued_at.unwrap_or(&request.at)),
            services: Vec::new(),
        },
        device: None,
        problem,
        warnings: Vec::new(),
        gaps,
    })
}

/// `agreedQualification`: one answer for several sources' answers: those
/// that agree count once, with every service, warning and gap; two that
/// differ decide nothing (`sources-disagree`), so the order of the sources
/// decides nothing.
pub fn agreed_qualification(
    request: &QualificationRequest,
    answers: &[QualificationAnswer],
) -> QualificationAnswer {
    let gaps: Vec<TrustSourceGap> =
        answers.iter().flat_map(|answer| answer.gaps().to_vec()).collect();
    // A source that couldn't decide anything for want of a list leaves the
    // deciding to the others.
    let unavailable = [
        QualificationProblem::SourceUnavailable.name(),
        QualificationProblem::SourceOutOfDate.name(),
    ];
    let deciding: Vec<&QualificationAnswer> = answers
        .iter()
        .filter(|answer| {
            answer.r#use() == request.r#use
                && !answer.problem().is_some_and(|problem| unavailable.contains(&problem))
        })
        .collect();
    let Some(first) = deciding.first() else {
        if let [only] = answers {
            return only.clone();
        }
        let out_of_date =
            !gaps.is_empty() && gaps.iter().all(|gap| gap.reason == GapReason::OutOfDate);
        let problem = if out_of_date {
            QualificationProblem::SourceOutOfDate
        } else {
            QualificationProblem::SourceUnavailable
        };
        return unknown_qualification(request, problem, gaps, None);
    };
    let decision = decision_of(first);
    if deciding.iter().any(|answer| decision_of(answer) != decision) {
        return unknown_qualification(request, QualificationProblem::SourcesDisagree, gaps, None);
    }
    let mut seen = HashSet::new();
    let warnings: Vec<String> = deciding
        .iter()
        .flat_map(|answer| answer.warnings().iter())
        .filter(|warning| seen.insert(warning.as_str()))
        .cloned()
        .collect();
    match (*first).clone() {
        QualificationAnswer::Signatures(mut agreed) => {
            agreed.certificate.services =
                distinct_sources(deciding.iter().flat_map(|answer| match answer {
                    QualificationAnswer::Signatures(answer) => answer.certificate.services.clone(),
                    QualificationAnswer::Timestamps(_) => Vec::new(),
                }));
            agreed.warnings = warnings;
            agreed.gaps = gaps;
            QualificationAnswer::Signatures(agreed)
        }
        QualificationAnswer::Timestamps(mut agreed) => {
            agreed.services = distinct_sources(deciding.iter().flat_map(|answer| match answer {
                QualificationAnswer::Timestamps(answer) => answer.services.clone(),
                QualificationAnswer::Signatures(_) => Vec::new(),
            }));
            agreed.warnings = warnings;
            agreed.gaps = gaps;
            QualificationAnswer::Timestamps(agreed)
        }
    }
}

/// `decisionOf`: the decision fields only, in a fixed order and at the same
/// instants, so `2026-01-01T00:00:00Z` and `2026-01-01T01:00:00+01:00`
/// agree.
fn decision_of(answer: &QualificationAnswer) -> String {
    // A time that can't be read is JSON's `null`, as `JSON.stringify(NaN)`.
    let instant =
        |at: &str| qualification_instant(at).map_or(Value::Null, |ms| serde_json::json!(ms));
    let decision = match answer {
        QualificationAnswer::Timestamps(answer) => {
            let at = |time: &AuthorityAt| serde_json::json!([instant(&time.at), time.authority]);
            serde_json::json!([answer.authority, at(&answer.when_judged), at(&answer.when_stamped)])
        }
        QualificationAnswer::Signatures(answer) => {
            let certificate = &answer.certificate;
            let at = |time: &QualifiedFor| {
                let mut out = vec![instant(&time.at)];
                out.extend(kinds_of_time(time).iter().map(|status| serde_json::json!(status)));
                Value::Array(out)
            };
            serde_json::json!([
                kinds_of_certificate(certificate),
                at(&certificate.when_judged),
                at(&certificate.when_issued),
                answer.device,
            ])
        }
    };
    decision.to_string()
}

/// `distinctSources`: each source once, by its JSON.
fn distinct_sources(sources: impl Iterator<Item = TrustSource>) -> Vec<TrustSource> {
    let mut seen = HashSet::new();
    sources
        .filter(|source| seen.insert(serde_json::to_string(source).unwrap_or_default()))
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// What V8's `Date.parse` and the day's round trip make of each text,
    /// read off Node 26: the instant, or `None` where `isQualificationTime`
    /// says no.
    #[test]
    fn a_qualification_time_is_read_as_date_parse_reads_it() {
        let cases: &[(&str, Option<f64>)] = &[
            ("2025-03-01", Some(1740787200000.0)),
            ("2025-03-01T10:00Z", Some(1740823200000.0)),
            ("2025-03-01T10:00:00+0100", Some(1740819600000.0)),
            ("2025-03-01T10:00+01:00", Some(1740819600000.0)),
            ("2025-03-01T10:00:00-0000", Some(1740823200000.0)),
            ("2025-03-01T10:00:00.123456789Z", Some(1740823200123.0)),
            ("2025-03-01T23:59:59Z", Some(1740873599000.0)),
            ("2025-03-01T10:00:00.5Z", Some(1740823200500.0)),
            ("2025-03-01T10:00:00.25Z", Some(1740823200250.0)),
            ("2025-03-01T10:00-01:00", Some(1740826800000.0)),
            ("2025-03-01T10:00:00+23:00", Some(1740740400000.0)),
            ("2025-03-01T10:00:00+00:59", Some(1740819660000.0)),
            ("2025-03-01T10:00:00-23:59", Some(1740909540000.0)),
            ("2025-03-01T24:00:00Z", Some(1740873600000.0)),
            ("2025-03-01T24:00:00.0000Z", Some(1740873600000.0)),
            ("2025-03-01T24:00:00.0001Z", None),
            ("2025-03-01T24:00:00.1+01:00", None),
            ("2024-02-29", Some(1709164800000.0)),
            ("2025-12-31", Some(1767139200000.0)),
            ("0000-01-01", Some(-62167219200000.0)),
            ("2025-02-30T00:00:00Z", None),
            ("2025-02-29", None),
            ("2025-04-31", None),
            ("2025-00-01", None),
            ("2025-13-01", None),
            ("2025-01-00", None),
            ("2025-03-01T24:00:01Z", None),
            ("2025-03-01T24:30:00Z", None),
            ("2025-03-01T25:00:00Z", None),
            ("2025-03-01T10:60:00Z", None),
            ("2025-03-01T10:00:60Z", None),
            ("2025-03-01T10:00:00+24:00", None),
            ("2025-03-01T10:00:00+23:60", None),
            ("2025-03-01T10:00:00", None),
            ("2025-03-01T10Z", None),
            ("soon", None),
            ("", None),
        ];
        for (text, instant) in cases {
            assert_eq!(qualification_instant(text), *instant, "{text}");
            assert_eq!(is_qualification_time(&json!(text)), instant.is_some(), "{text}");
        }
        assert!(!is_qualification_time(&json!(20250301)));
    }

    /// Decision CU-SA6-D1: a host's answer is read through the types, so a
    /// service of a kind this version doesn't know is `other` with its name,
    /// a gap reason it doesn't know is `other`, and members outside the
    /// types are dropped. Upstream passes the object through.
    #[test]
    fn a_service_or_gap_this_version_does_not_know_reads_as_other() {
        let at = |at: &str| json!({ "at": at, "authority": "qualified" });
        let answer = json!({ "use": "timestamps", "authority": "qualified",
            "whenJudged": at("2026-01-01T00:00:00Z"), "whenStamped": at("2025-06-01T00:00:00Z"),
            "services": [{ "kind": "a-newer-list", "name": "TSA", "region": "EU" },
                { "kind": "eu-trusted-list", "name": "half a service" }],
            "problem": null, "warnings": [], "extra": true,
            "gaps": [{ "source": { "kind": "app", "name": "lists" }, "reason": "a-newer-reason", "detail": null }] });
        assert!(is_qualification_answer(&answer, QualificationUse::Timestamps));
        let read: QualificationAnswer = serde_json::from_value(answer).unwrap();
        assert_eq!(
            serde_json::to_value(&read).unwrap(),
            json!({ "use": "timestamps", "authority": "qualified",
                "whenJudged": at("2026-01-01T00:00:00Z"), "whenStamped": at("2025-06-01T00:00:00Z"),
                "services": [{ "kind": "other", "name": "TSA" }, { "kind": "other", "name": "half a service" }],
                "problem": null, "warnings": [],
                "gaps": [{ "source": { "kind": "app", "name": "lists" }, "reason": "other", "detail": null }] })
        );
    }

    /// A check asks `has_qualification` before it builds a request, so a
    /// combination says it has the member only when one of its ports does.
    #[test]
    fn a_combination_has_qualification_only_when_a_port_has_it() {
        use std::rc::Rc;

        use epdf_kernel::rt::Promise;

        use crate::anchors::combine_trust;
        use crate::trust::TrustPort;

        struct Plain;
        impl TrustPort for Plain {
            fn anchors(&self) -> Promise<Vec<Vec<u8>>> {
                Promise::resolved(Vec::new())
            }
            fn has_qualification(&self) -> bool {
                false
            }
        }
        struct Answering;
        impl TrustPort for Answering {
            fn anchors(&self) -> Promise<Vec<Vec<u8>>> {
                Promise::resolved(Vec::new())
            }
            fn qualification(&self, _: &QualificationRequest) -> Option<Promise<Value>> {
                Some(Promise::resolved(Value::Null))
            }
            fn has_qualification(&self) -> bool {
                true
            }
        }
        let plain = || Rc::new(Plain) as Rc<dyn TrustPort>;
        assert!(!combine_trust(vec![plain(), plain()]).has_qualification());
        assert!(combine_trust(vec![plain(), Rc::new(Answering)]).has_qualification());
    }

    /// Upstream's `combineTrust` asks only the ports that have the member
    /// (`packages/core/signature/src/anchors.ts:261`): here, only those whose
    /// `has_qualification` says so.
    #[test]
    fn a_combination_asks_only_the_ports_that_have_qualification() {
        use std::cell::Cell;
        use std::rc::Rc;

        use epdf_kernel::rt::Promise;

        use crate::anchors::{AtKind, TrustCheck, combine_trust};
        use crate::trust::TrustPort;

        /// A port that counts the times it is asked, and says it has the
        /// member when `has` says so.
        struct Counting {
            has: bool,
            asked: Rc<Cell<u32>>,
        }
        impl TrustPort for Counting {
            fn anchors(&self) -> Promise<Vec<Vec<u8>>> {
                Promise::resolved(Vec::new())
            }
            fn qualification(&self, _: &QualificationRequest) -> Option<Promise<Value>> {
                self.asked.set(self.asked.get() + 1);
                Some(Promise::resolved(Value::Null))
            }
            fn has_qualification(&self) -> bool {
                self.has
            }
        }
        let (with, without) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
        let combined = combine_trust(vec![
            Rc::new(Counting { has: true, asked: with.clone() }),
            Rc::new(Counting { has: false, asked: without.clone() }),
        ]);
        let request = QualificationRequest {
            r#use: QualificationUse::Signatures,
            at: "2026-01-15T00:00:00.000Z".into(),
            at_kind: AtKind::Now,
            check: TrustCheck::new(),
            certificate: vec![1],
            candidates: Vec::new(),
            stamped_at: None,
        };
        assert!(combined.qualification(&request).is_some());
        assert_eq!((with.get(), without.get()), (1, 0));
    }

    #[test]
    fn a_qualification_answer_is_told_apart_by_its_use() {
        let at = |at: &str| json!({ "at": at, "authority": "qualified" });
        let authority = json!({ "use": "timestamps", "authority": "qualified",
            "whenJudged": at("2026-01-01T00:00:00Z"), "whenStamped": at("2025-06-01T00:00:00Z"),
            "services": [{ "kind": "other", "name": "TSA" }], "problem": null,
            "warnings": ["a-warning-of-its-own"], "gaps": [] });
        let read: QualificationAnswer = serde_json::from_value(authority.clone()).unwrap();
        assert!(
            matches!(&read, QualificationAnswer::Timestamps(a) if a.warnings == ["a-warning-of-its-own"])
        );
        assert_eq!(serde_json::to_value(&read).unwrap(), authority);

        let judged = |at: &str| {
            json!({ "at": at, "forSignatures": "qualified",
            "forSeals": "not-qualified", "forWebsites": "unknown" })
        };
        let signer = json!({ "use": "signatures", "certificate": { "forSignatures": "qualified",
            "forSeals": "not-qualified", "forWebsites": "unknown",
            "whenJudged": judged("2026-01-01T00:00:00Z"), "whenIssued": judged("2024-01-01T00:00:00Z"),
            "services": [] }, "device": "qualified", "problem": null, "warnings": [], "gaps": [] });
        let read: QualificationAnswer = serde_json::from_value(signer.clone()).unwrap();
        assert!(matches!(read, QualificationAnswer::Signatures(_)));
        assert_eq!(serde_json::to_value(&read).unwrap(), signer);
    }

    /// Not an upstream case: what `hasQualificationShape`
    /// (`qualification.ts:330-359`) refuses, member by member, including
    /// what serde alone would read: an absent `problem` or gap `detail`, a
    /// source without a name, a time that isn't one.
    #[test]
    fn an_answer_of_the_wrong_shape_is_not_an_answer() {
        let source = || json!({ "kind": "app", "name": "a list" });
        let gap = || json!({ "source": source(), "reason": "not-loaded", "detail": null });
        let judged = || {
            json!({ "at": "2026-01-01T00:00:00Z", "forSignatures": "qualified",
            "forSeals": "not-qualified", "forWebsites": "unknown" })
        };
        let signer = json!({ "use": "signatures", "certificate": { "forSignatures": "qualified",
            "forSeals": "not-qualified", "forWebsites": "unknown", "whenJudged": judged(),
            "whenIssued": judged(), "services": [source()] }, "device": "qualified",
            "problem": null, "warnings": ["a-warning"], "gaps": [gap()] });
        let at = || json!({ "at": "2026-01-01T00:00:00Z", "authority": "qualified" });
        let authority = json!({ "use": "timestamps", "authority": "qualified",
            "whenJudged": at(), "whenStamped": at(), "services": [source()],
            "problem": "a-problem-of-its-own", "warnings": [], "gaps": [gap()] });
        assert!(is_qualification_answer(&signer, QualificationUse::Signatures));
        assert!(is_qualification_answer(&authority, QualificationUse::Timestamps));
        let mut with_detail = signer.clone();
        with_detail["gaps"][0]["detail"] = json!("it timed out");
        assert!(is_qualification_answer(&with_detail, QualificationUse::Signatures));

        type Change = fn(&mut Value);
        let common: &[(&str, Change)] = &[
            ("problem absent", |a| {
                a.as_object_mut().unwrap().remove("problem");
            }),
            ("problem a number", |a| a["problem"] = json!(5)),
            ("a warning a number", |a| a["warnings"] = json!([1])),
            ("warnings absent", |a| {
                a.as_object_mut().unwrap().remove("warnings");
            }),
            ("gaps not a list", |a| a["gaps"] = json!("none")),
            ("a gap without its detail", |a| {
                a["gaps"][0].as_object_mut().unwrap().remove("detail");
            }),
            ("a gap's detail a number", |a| a["gaps"][0]["detail"] = json!(1)),
            ("a gap's reason a number", |a| a["gaps"][0]["reason"] = json!(3)),
            ("a gap's source without a name", |a| {
                a["gaps"][0]["source"].as_object_mut().unwrap().remove("name");
            }),
            ("a gap's source without a kind", |a| {
                a["gaps"][0]["source"].as_object_mut().unwrap().remove("kind");
            }),
            ("a gap that is text", |a| a["gaps"] = json!(["not-loaded"])),
        ];
        let signer_only: &[(&str, Change)] = &[
            ("a service without a name", |a| {
                a["certificate"]["services"] = json!([{ "kind": "app" }]);
            }),
            ("a service without a kind", |a| {
                a["certificate"]["services"] = json!([{ "name": "a list" }]);
            }),
            ("services absent", |a| {
                a["certificate"].as_object_mut().unwrap().remove("services");
            }),
            ("a time that isn't one", |a| a["certificate"]["whenJudged"]["at"] = json!("soon")),
            ("a status that isn't one", |a| {
                a["certificate"]["whenIssued"]["forSeals"] = json!("perhaps");
            }),
        ];
        let authority_only: &[(&str, Change)] = &[
            ("a service without a name", |a| a["services"] = json!([{ "kind": "app" }])),
            ("a time that isn't one", |a| a["whenJudged"]["at"] = json!("soon")),
            ("an authority that isn't a status", |a| {
                a["whenStamped"]["authority"] = json!("perhaps");
            }),
            ("a time absent", |a| {
                a["whenStamped"].as_object_mut().unwrap().remove("at");
            }),
            ("services absent", |a| {
                a.as_object_mut().unwrap().remove("services");
            }),
        ];
        for (base, r#use, own) in [
            (&signer, QualificationUse::Signatures, signer_only),
            (&authority, QualificationUse::Timestamps, authority_only),
        ] {
            for (what, change) in common.iter().chain(own) {
                let mut answer = base.clone();
                change(&mut answer);
                assert!(!is_qualification_answer(&answer, r#use), "{}: {what}", r#use.name());
            }
        }
    }

    /// Not an upstream case: `device` is `null` or a status, and an answer
    /// without it is not an answer, though serde alone would read it as
    /// `None`.
    #[test]
    fn a_signer_answer_without_a_device_is_not_an_answer() {
        let judged = |at: &str| {
            json!({ "at": at, "forSignatures": "qualified",
            "forSeals": "not-qualified", "forWebsites": "unknown" })
        };
        let mut signer = json!({ "use": "signatures", "certificate": { "forSignatures": "qualified",
            "forSeals": "not-qualified", "forWebsites": "unknown",
            "whenJudged": judged("2026-01-01T00:00:00Z"), "whenIssued": judged("2024-01-01T00:00:00Z"),
            "services": [] }, "device": null, "problem": null, "warnings": [], "gaps": [] });
        assert!(is_qualification_answer(&signer, QualificationUse::Signatures));
        signer["device"] = json!("qualified");
        assert!(is_qualification_answer(&signer, QualificationUse::Signatures));
        signer["device"] = json!("perhaps");
        assert!(!is_qualification_answer(&signer, QualificationUse::Signatures));
        signer.as_object_mut().unwrap().remove("device");
        assert!(!is_qualification_answer(&signer, QualificationUse::Signatures));
    }

    /// Not an upstream case: `SUMMARY_RANK` (`qualification.ts:202-203`) makes
    /// `invalid` the worse of any two summaries, in either place.
    #[test]
    fn an_invalid_summary_is_the_worse_of_two_whichever_it_is_paired_with() {
        let judged = || QualifiedFor {
            at: "2026-01-01T00:00:00Z".into(),
            for_signatures: QualifiedStatus::Qualified,
            for_seals: QualifiedStatus::NotQualified,
            for_websites: QualifiedStatus::Unknown,
        };
        let answer = SignerQualificationAnswer {
            certificate: CertificateQualification {
                for_signatures: QualifiedStatus::Qualified,
                for_seals: QualifiedStatus::NotQualified,
                for_websites: QualifiedStatus::Unknown,
                when_judged: judged(),
                when_issued: judged(),
                services: Vec::new(),
            },
            device: Some(QualifiedStatus::Qualified),
            problem: None,
            warnings: Vec::new(),
            gaps: Vec::new(),
        };
        for other in ["invalid", "indeterminate", "valid-untrusted", "valid"] {
            for summaries in [["invalid", other], [other, "invalid"]] {
                let read = signature_qualification_of(&answer, summaries, Status::Good);
                assert_eq!(read.signature, QualifiedStatus::NotQualified, "{summaries:?}");
                assert_eq!(read.problem.as_deref(), Some("signature-invalid"), "{summaries:?}");
            }
        }
    }
}
