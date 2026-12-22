//! `anchors.ts`: whom an application trusts, and for what. An anchor is one
//! statement: a certificate, what it may vouch for, where the statement
//! comes from, and within which limits. A port answers with anchors; a port
//! that knows only bare certificates is read as anchors, and the code that
//! judges a path checks every anchor's use and limits itself, whatever the
//! port filtered.
//!
//! The types only, with their JSON as upstream writes it: camelCase members
//! in the TypeScript object-literal order, kebab-case values, and DER as the
//! kernel's `{"$bytes": base64}`.

use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};

/// `TrustUse`: what an anchor may vouch for: who signed, who certified a
/// document, or what time it was. A document's certification is judged with
/// `certification` and nothing else.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TrustUse {
    Signatures,
    Certification,
    Timestamps,
}

/// `FromAList`: what a source that is a list says about the list it came
/// from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FromAList {
    /// `publisherChecked`: whether the publisher's signature on the list was
    /// checked.
    pub publisher_checked: bool,
    /// `issuedAt`: when the list was issued (ISO 8601).
    pub issued_at: String,
    /// `refreshedAt`: when it was last fetched and found current (ISO 8601).
    pub refreshed_at: String,
}

/// `TrustSource`: where an anchor comes from, for a verdict and for a
/// viewer. The code that judges a path never reads it. Every kind has a
/// `name` that can be shown without knowing the kind.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum TrustSource {
    /// `app`: the application's own certificates.
    App { name: String },
    /// `eu-trusted-list`: a service on a member state's trusted list.
    #[serde(rename_all = "camelCase")]
    EuTrustedList {
        name: String,
        /// Two letters.
        country: String,
        provider: String,
        service: String,
        /// `serviceType`: a URI.
        service_type: String,
        #[serde(flatten)]
        from: FromAList,
    },
    /// `adobe-approved`: Adobe's Approved Trust List.
    AdobeApproved {
        name: String,
        #[serde(flatten)]
        from: FromAList,
    },
    /// `adobe-eu`: Adobe's copy of the EU's lists, with the `country` when
    /// the entry names one.
    AdobeEu {
        name: String,
        country: Option<String>,
        #[serde(flatten)]
        from: FromAList,
    },
    /// `trust-list`: a whole list, when what is said is about the list
    /// rather than an entry on it. `list` is its name (`eu/DE`,
    /// `eu/list-of-lists`).
    TrustList { name: String, list: String },
    /// `other`: any other source.
    Other { name: String },
}

impl TrustSource {
    /// `source.name`.
    pub fn name(&self) -> &str {
        match self {
            TrustSource::App { name }
            | TrustSource::EuTrustedList { name, .. }
            | TrustSource::AdobeApproved { name, .. }
            | TrustSource::AdobeEu { name, .. }
            | TrustSource::TrustList { name, .. }
            | TrustSource::Other { name } => name,
        }
    }

    /// `source.kind`.
    pub fn kind(&self) -> &'static str {
        match self {
            TrustSource::App { .. } => "app",
            TrustSource::EuTrustedList { .. } => "eu-trusted-list",
            TrustSource::AdobeApproved { .. } => "adobe-approved",
            TrustSource::AdobeEu { .. } => "adobe-eu",
            TrustSource::TrustList { .. } => "trust-list",
            TrustSource::Other { .. } => "other",
        }
    }
}

/// `policiesOn`: which certificates must name one of an anchor's policies.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PoliciesOn {
    /// `'path'`: the signer and every certificate between it and the anchor,
    /// where "any policy" also counts. The default.
    #[default]
    Path,
    /// `'signer'`: the certificate that signed.
    Signer,
}

/// One of an anchor's `periods`: it counts at or after `from` and before
/// `until` (ISO 8601). `until: None` has no end.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Period {
    pub from: String,
    pub until: Option<String>,
}

/// `TrustAnchor`: a certificate trusted to end a path: for what, from where,
/// and within which limits.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrustAnchor {
    /// The certificate (DER).
    #[serde(with = "wire::der")]
    pub certificate: Vec<u8>,
    /// What it may vouch for.
    pub uses: Vec<TrustUse>,
    /// Where it comes from, for the verdict and for a viewer.
    pub source: TrustSource,
    /// Only these certificates may have signed under it (DER, byte for
    /// byte). `None`: any.
    #[serde(default, skip_serializing_if = "Option::is_none", with = "wire::ders_opt")]
    pub signers: Option<Vec<Vec<u8>>>,
    /// Only certificates issued under one of these policies (OIDs) count.
    /// `None`: any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub policies: Option<Vec<String>>,
    /// `policiesOn`: `None` reads as [`PoliciesOn::Path`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub policies_on: Option<PoliciesOn>,
    /// When it counted. `None`: always.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub periods: Option<Vec<Period>>,
}

/// `TrustRestriction`: a certificate a source lists without trusting it to
/// end a path. Every path through a certificate with the same public key is
/// held to its uses and limits. Its fields are an anchor's, read the same
/// way.
pub type TrustRestriction = TrustAnchor;

/// `request.atKind`: how the time a request is judged at was set.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AtKind {
    /// The present, also when a check that judges at the earliest timestamp
    /// finds none.
    Now,
    /// The time of a timestamp token whose signature checks and whose
    /// authority is trusted, or a validation time of the kind `timestamp`
    /// the app passed.
    Timestamp,
}

/// The process-wide counter behind [`TrustCheck::id`].
static NEXT_CHECK: AtomicU64 = AtomicU64::new(1);

/// `request.check`: the same value for every request of one check (one
/// `validateSignatures()` call, the answers it asks for included), and
/// another for the next. Upstream passes a fresh `{}` and compares by
/// identity; here two checks are equal only when one is a clone of the
/// other. [`TrustCheck::id`] names it for a host that cannot hold the `Rc`.
/// No `Hash`: hash `id()` where one is needed.
#[derive(Clone, Debug)]
pub struct TrustCheck(Rc<u64>);

impl TrustCheck {
    /// A check no other equals.
    pub fn new() -> Self {
        TrustCheck(Rc::new(NEXT_CHECK.fetch_add(1, Ordering::Relaxed)))
    }

    /// A number this check alone carries in this process.
    pub fn id(&self) -> u64 {
        *self.0
    }
}

impl Default for TrustCheck {
    fn default() -> Self {
        Self::new()
    }
}

impl PartialEq for TrustCheck {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for TrustCheck {}

/// `TrustRequest`: what a port is asked, for one signature or one
/// timestamp. `check` carries nothing to read and stays out of the JSON; a
/// request read from JSON gets a check of its own.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrustRequest {
    /// What is being judged.
    pub r#use: TrustUse,
    /// The time it is judged at (ISO 8601).
    pub at: String,
    /// How `at` was set.
    pub at_kind: AtKind,
    #[serde(skip)]
    pub check: TrustCheck,
    /// The certificate that signed (DER).
    #[serde(with = "wire::der")]
    pub certificate: Vec<u8>,
    /// Every other certificate at hand (DER).
    #[serde(with = "wire::ders")]
    pub candidates: Vec<Vec<u8>>,
}

/// `TrustAnchors`: a port's answer: the anchors that could end the path, and
/// the sources that couldn't answer.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrustAnchors {
    pub anchors: Vec<TrustAnchor>,
    pub missing: Vec<TrustSourceGap>,
    /// More certificates a path may pass through (DER), which end none.
    #[serde(default, skip_serializing_if = "Option::is_none", with = "wire::ders_opt")]
    pub candidates: Option<Vec<Vec<u8>>>,
    /// Certificates the source lists with limits, which end no path.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restrictions: Option<Vec<TrustRestriction>>,
    /// Upstream's hidden `[unconfigured]` symbol: why nothing is configured,
    /// when every port `combineTrust` joins said nothing. Never in the JSON.
    // CU-SA3's `combine_trust` and `anchors_for` read it.
    #[allow(dead_code)]
    #[serde(skip)]
    pub(crate) unconfigured: Option<String>,
}

impl TrustAnchors {
    /// An answer with these anchors and gaps, and no candidates or
    /// restrictions.
    pub fn new(anchors: Vec<TrustAnchor>, missing: Vec<TrustSourceGap>) -> Self {
        TrustAnchors { anchors, missing, ..Default::default() }
    }
}

/// `TrustSourceGap['reason']`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GapReason {
    NotLoaded,
    OutOfDate,
    NotAuthentic,
    NotUnderstood,
    Other,
}

/// `TrustSourceGap`: a source that couldn't answer: one that didn't load,
/// has run out, fails the check of who published it, or holds an entry with
/// a restriction this version doesn't know.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrustSourceGap {
    pub source: TrustSource,
    pub reason: GapReason,
    /// What went wrong, in words, for a log.
    pub detail: Option<String>,
}

/// `TrustProblem`: why a certificate isn't trusted, as a value to branch on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TrustProblem {
    /// No port, or one written with `anchors` that gives no certificate for
    /// this. Trust is `unknown`.
    NoneConfigured,
    /// Nothing vouches, and a source that might have couldn't answer.
    SourceUnavailable,
    /// The same, and every source that couldn't answer has run out.
    SourceOutOfDate,
    /// The certificate doesn't lead to an anchor.
    NoPath,
    /// A certificate on the way was outside its dates.
    OutsideDates,
    /// The path falls outside the uses, signers, policies or periods of its
    /// anchor or a listed key on the way.
    OutsideLimits,
    /// The signer's certificate isn't made for signing documents.
    NotForSigning,
    /// A timestamp authority's certificate isn't made for timestamping and
    /// nothing else.
    NotForTimestamping,
    Other,
}

/// `TrustedCertificate`: one entry of `trustedCertificates`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrustedCertificate {
    /// The certificate you trust (DER): a root, or one a root issued.
    #[serde(with = "wire::der")]
    pub certificate: Vec<u8>,
    /// What it may vouch for. `None`: all three.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uses: Option<Vec<TrustUse>>,
    /// Only these certificates may have signed under it (DER). `None`: any.
    #[serde(default, skip_serializing_if = "Option::is_none", with = "wire::ders_opt")]
    pub signers: Option<Vec<Vec<u8>>>,
    /// What a verdict calls this source. `None`: the name in the
    /// certificate.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

/// `PortAnswer`: what a port answered for one request, read the same way
/// whatever kind of port it is.
// CU-SA3's `anchors_for` and `certificate_anchors_for` build it.
#[allow(dead_code)]
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PortAnswer {
    pub answer: TrustAnchors,
    /// Why nothing is configured, when the port is of the older kind and
    /// gave no certificate for this. `None` otherwise.
    pub unconfigured: Option<String>,
}

/// DER on the wire as the kernel's `{"$bytes": base64}`.
pub(crate) mod wire {
    use epdf_kernel::bytes::Bytes;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub mod der {
        use super::*;

        pub fn serialize<S: Serializer>(value: &[u8], s: S) -> Result<S::Ok, S::Error> {
            Bytes(value.to_vec()).serialize(s)
        }

        pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<u8>, D::Error> {
            Bytes::deserialize(d).map(|b| b.0)
        }
    }

    pub mod ders {
        use super::*;

        pub fn serialize<S: Serializer>(value: &[Vec<u8>], s: S) -> Result<S::Ok, S::Error> {
            s.collect_seq(value.iter().map(|der| Bytes(der.clone())))
        }

        pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Vec<u8>>, D::Error> {
            Vec::<Bytes>::deserialize(d).map(|all| all.into_iter().map(|b| b.0).collect())
        }
    }

    pub mod ders_opt {
        use super::*;

        pub fn serialize<S: Serializer>(
            value: &Option<Vec<Vec<u8>>>,
            s: S,
        ) -> Result<S::Ok, S::Error> {
            match value {
                Some(all) => super::ders::serialize(all, s),
                None => s.serialize_none(),
            }
        }

        pub fn deserialize<'de, D: Deserializer<'de>>(
            d: D,
        ) -> Result<Option<Vec<Vec<u8>>>, D::Error> {
            Option::<Vec<Bytes>>::deserialize(d)
                .map(|all| all.map(|all| all.into_iter().map(|b| b.0).collect()))
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    fn dated() -> Value {
        json!({ "publisherChecked": true, "issuedAt": "2026-01-01T00:00:00Z",
            "refreshedAt": "2026-01-02T00:00:00Z" })
    }

    fn with_dates(mut source: Value) -> Value {
        for (key, value) in dated().as_object().unwrap() {
            source.as_object_mut().unwrap().insert(key.clone(), value.clone());
        }
        source
    }

    #[test]
    fn trust_source_json_keeps_upstreams_member_order() {
        let sources = [
            json!({ "kind": "app", "name": "Company root" }),
            with_dates(
                json!({ "kind": "eu-trusted-list", "name": "Provider (EU trusted list, EE)",
                "country": "EE", "provider": "Provider", "service": "Service",
                "serviceType": "http://uri.etsi.org/TrstSvc/Svctype/CA/QC" }),
            ),
            with_dates(
                json!({ "kind": "adobe-approved", "name": "Holder (Adobe Approved Trust List)" }),
            ),
            with_dates(json!({ "kind": "adobe-eu", "name": "Holder (Adobe EU)", "country": "DE" })),
            with_dates(json!({ "kind": "adobe-eu", "name": "Holder (Adobe EU)", "country": null })),
            json!({ "kind": "trust-list", "name": "EU trusted list (EE)", "list": "eu/EE" }),
            json!({ "kind": "other", "name": "Somewhere else" }),
        ];
        for source in sources {
            let read: TrustSource = serde_json::from_value(source.clone()).expect("a source");
            let written = serde_json::to_value(&read).unwrap();
            let keys = |v: &Value| v.as_object().unwrap().keys().cloned().collect::<Vec<_>>();
            assert_eq!(keys(&written), keys(&source), "{source}");
            assert_eq!(written, source);
            assert_eq!(read.kind(), source["kind"].as_str().unwrap());
            assert_eq!(read.name(), source["name"].as_str().unwrap());
        }
    }

    #[test]
    fn trust_problem_and_gap_reason_are_kebab_case() {
        let problems = [
            (TrustProblem::NoneConfigured, "none-configured"),
            (TrustProblem::SourceUnavailable, "source-unavailable"),
            (TrustProblem::SourceOutOfDate, "source-out-of-date"),
            (TrustProblem::NoPath, "no-path"),
            (TrustProblem::OutsideDates, "outside-dates"),
            (TrustProblem::OutsideLimits, "outside-limits"),
            (TrustProblem::NotForSigning, "not-for-signing"),
            (TrustProblem::NotForTimestamping, "not-for-timestamping"),
            (TrustProblem::Other, "other"),
        ];
        for (problem, text) in problems {
            assert_eq!(serde_json::to_value(problem).unwrap(), json!(text));
            assert_eq!(serde_json::from_value::<TrustProblem>(json!(text)).unwrap(), problem);
        }
        let reasons = [
            (GapReason::NotLoaded, "not-loaded"),
            (GapReason::OutOfDate, "out-of-date"),
            (GapReason::NotAuthentic, "not-authentic"),
            (GapReason::NotUnderstood, "not-understood"),
            (GapReason::Other, "other"),
        ];
        for (reason, text) in reasons {
            assert_eq!(serde_json::to_value(reason).unwrap(), json!(text));
            assert_eq!(serde_json::from_value::<GapReason>(json!(text)).unwrap(), reason);
        }
        let gap = TrustSourceGap {
            source: TrustSource::TrustList {
                name: "EU trusted list (EE)".into(),
                list: "eu/EE".into(),
            },
            reason: GapReason::OutOfDate,
            detail: None,
        };
        assert_eq!(
            serde_json::to_value(&gap).unwrap(),
            json!({ "source": { "kind": "trust-list", "name": "EU trusted list (EE)", "list": "eu/EE" },
                "reason": "out-of-date", "detail": null })
        );
    }

    #[test]
    fn a_trust_check_equals_only_itself() {
        let first = TrustCheck::new();
        let second = TrustCheck::new();
        assert!(first != second);
        assert_ne!(first.id(), second.id());
        let copy = first.clone();
        assert!(copy == first);
        assert_eq!(copy.id(), first.id());
    }

    #[test]
    fn trust_anchors_leave_the_unconfigured_marker_out_of_json() {
        let mut anchors = TrustAnchors::new(
            vec![TrustAnchor {
                certificate: vec![1, 2, 3],
                uses: vec![TrustUse::Signatures, TrustUse::Timestamps],
                source: TrustSource::App { name: "root".into() },
                signers: None,
                policies: Some(vec!["2.5.29.32.0".into()]),
                policies_on: Some(PoliciesOn::Signer),
                periods: Some(vec![Period { from: "2020-01-01".into(), until: None }]),
            }],
            vec![],
        );
        anchors.unconfigured = Some("no trust anchors configured".into());
        let written = serde_json::to_value(&anchors).unwrap();
        assert_eq!(
            written,
            json!({ "anchors": [{ "certificate": { "$bytes": "AQID" },
                "uses": ["signatures", "timestamps"], "source": { "kind": "app", "name": "root" },
                "policies": ["2.5.29.32.0"], "policiesOn": "signer",
                "periods": [{ "from": "2020-01-01", "until": null }] }],
                "missing": [] })
        );
        let read: TrustAnchors = serde_json::from_value(written).unwrap();
        assert_eq!(read.unconfigured, None);
        assert_eq!(read.anchors, anchors.anchors);
    }
}
