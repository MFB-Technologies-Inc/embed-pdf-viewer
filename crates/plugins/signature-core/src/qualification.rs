//! `qualification.ts`, its types: qualified status, what EU law makes of a
//! signature, a seal or a timestamp, from the EU's trusted lists (ETSI TS
//! 119 615). A source works out the certificate's answers and the device's;
//! trust never reads them. The functions that judge with them come later.

use serde::{Deserialize, Serialize};

use crate::anchors::{TrustRequest, TrustSource, TrustSourceGap, TrustUse};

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

/// `QualificationRequest`: what a source is asked about one certificate:
/// the trust request, whose `use` is `signatures` (a certification counts as
/// one) or `timestamps`, and a second time.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QualificationRequest {
    #[serde(flatten)]
    pub request: TrustRequest,
    /// `stampedAt`: for a timestamp, the time the token states (ISO 8601).
    /// `None` for a signer, whose second time is its certificate's
    /// `notBefore`.
    pub stamped_at: Option<String>,
}

impl QualificationRequest {
    /// `request.use`.
    pub fn r#use(&self) -> TrustUse {
        self.request.r#use
    }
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

/// `isQualificationTime`: an ISO 8601 date, or a date-time with `Z` or an
/// offset, that names a day that exists.
pub(crate) fn is_qualification_time(value: &str) -> bool {
    let Some(date) = qualification_date(value) else { return false };
    if !crate::der::date_from_iso(value).is_finite() {
        return false;
    }
    crate::der::iso_string(crate::der::date_from_iso(date)).is_some_and(|iso| iso[..10] == *date)
}

/// The date of `^(\d{4}-\d{2}-\d{2})(?:T\d{2}:\d{2}(?::\d{2}(?:\.\d+)?)?(?:Z|[+-]\d{2}:?\d{2}))?$`.
fn qualification_date(value: &str) -> Option<&str> {
    fn digits(s: &str, n: usize) -> Option<&str> {
        (s.len() >= n && s.as_bytes()[..n].iter().all(u8::is_ascii_digit)).then(|| &s[n..])
    }
    let date_rest = digits(value, 4)
        .and_then(|r| r.strip_prefix('-'))
        .and_then(|r| digits(r, 2))
        .and_then(|r| r.strip_prefix('-'))
        .and_then(|r| digits(r, 2))?;
    let date = &value[..10];
    if date_rest.is_empty() {
        return Some(date);
    }
    let mut rest = digits(date_rest.strip_prefix('T')?, 2)?;
    rest = digits(rest.strip_prefix(':')?, 2)?;
    if let Some(r) = rest.strip_prefix(':') {
        rest = digits(r, 2)?;
        if let Some(r) = rest.strip_prefix('.') {
            let len = r.bytes().take_while(u8::is_ascii_digit).count();
            if len == 0 {
                return None;
            }
            rest = &r[len..];
        }
    }
    if rest == "Z" {
        return Some(date);
    }
    let r = rest.strip_prefix('+').or_else(|| rest.strip_prefix('-'))?;
    let r = digits(r, 2)?;
    let r = r.strip_prefix(':').unwrap_or(r);
    digits(r, 2)?.is_empty().then_some(date)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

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
}
