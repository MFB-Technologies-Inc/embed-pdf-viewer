//! `anchors.ts`: whom an application trusts, and for what. An anchor is one
//! statement: a certificate, what it may vouch for, where the statement
//! comes from, and within which limits. A port answers with anchors; a port
//! that knows only bare certificates is read as anchors, and the code that
//! judges a path checks every anchor's use and limits itself, whatever the
//! port filtered.
//!
//! The types carry their JSON as upstream writes it: camelCase members in
//! the TypeScript object-literal order, kebab-case values, and DER as the
//! kernel's `{"$bytes": base64}`. A source kind, gap reason or problem this
//! version doesn't know reads as `other`, as upstream tells its readers to.

use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

use epdf_kernel::Error;
use epdf_kernel::rt::Promise;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::cert::Certificate;
use crate::qualification::{
    QualificationAnswer, QualificationRequest, agreed_qualification, failed_qualification,
    is_qualification_answer,
};
use crate::signers::holder_name_of;
use crate::trust::TrustPort;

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

impl TrustUse {
    /// The use as upstream spells it.
    pub fn name(self) -> &'static str {
        match self {
            TrustUse::Signatures => "signatures",
            TrustUse::Certification => "certification",
            TrustUse::Timestamps => "timestamps",
        }
    }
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
/// `name` that can be shown without knowing the kind, and a kind this
/// version doesn't know reads as `other` ([`TrustSource::from_json`]).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", from = "Value")]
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

    /// A source as a host or a vector writes it. A kind this version
    /// doesn't know, or a known kind without the members it needs, reads as
    /// `other`, with the name it gave.
    pub fn from_json(value: &Value) -> TrustSource {
        let text = |key: &str| value.get(key).and_then(Value::as_str).map(str::to_string);
        let name = text("name").unwrap_or_default();
        let from = || {
            Some(FromAList {
                publisher_checked: value.get("publisherChecked")?.as_bool()?,
                issued_at: text("issuedAt")?,
                refreshed_at: text("refreshedAt")?,
            })
        };
        let known = match value.get("kind").and_then(Value::as_str) {
            Some("app") => Some(TrustSource::App { name: name.clone() }),
            Some("eu-trusted-list") => (|| {
                Some(TrustSource::EuTrustedList {
                    name: name.clone(),
                    country: text("country")?,
                    provider: text("provider")?,
                    service: text("service")?,
                    service_type: text("serviceType")?,
                    from: from()?,
                })
            })(),
            Some("adobe-approved") => {
                from().map(|from| TrustSource::AdobeApproved { name: name.clone(), from })
            }
            Some("adobe-eu") => from().map(|from| TrustSource::AdobeEu {
                name: name.clone(),
                country: text("country"),
                from,
            }),
            Some("trust-list") => {
                text("list").map(|list| TrustSource::TrustList { name: name.clone(), list })
            }
            _ => None,
        };
        known.unwrap_or(TrustSource::Other { name })
    }
}

impl From<Value> for TrustSource {
    fn from(value: Value) -> TrustSource {
        TrustSource::from_json(&value)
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
/// `until` (ISO 8601).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Period {
    pub from: String,
    /// `Some(None)`, upstream's `until: null`, has no end. `None` is a host
    /// answer without the member, which breaks upstream's type:
    /// `Date.parse(undefined)` is `NaN`, so such a period never counts
    /// (`trust.ts:853-857`). It stays absent when written back.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "present")]
    pub until: Option<Option<String>>,
}

/// A member that is there, `null` or not: `Some`, so that only an absent one
/// is `None`. A host's `undefined` is absent.
fn present<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Option<String>>, D::Error> {
    let value = Value::deserialize(deserializer)?;
    if epdf_kernel::is_undefined(&value) {
        return Ok(None);
    }
    Option::<String>::deserialize(value).map(Some).map_err(serde::de::Error::custom)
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

/// `TrustSourceGap['reason']`. A reason this version doesn't know reads as
/// `other`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GapReason {
    NotLoaded,
    OutOfDate,
    NotAuthentic,
    NotUnderstood,
    #[serde(other)]
    Other,
}

impl GapReason {
    /// The reason as upstream spells it.
    pub fn name(self) -> &'static str {
        match self {
            GapReason::NotLoaded => "not-loaded",
            GapReason::OutOfDate => "out-of-date",
            GapReason::NotAuthentic => "not-authentic",
            GapReason::NotUnderstood => "not-understood",
            GapReason::Other => "other",
        }
    }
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
/// A value this version doesn't know reads as `other`.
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
    /// Anything else, such as a certificate that can't be read.
    #[serde(other)]
    Other,
}

impl TrustProblem {
    /// The problem as upstream spells it.
    pub fn name(self) -> &'static str {
        match self {
            TrustProblem::NoneConfigured => "none-configured",
            TrustProblem::SourceUnavailable => "source-unavailable",
            TrustProblem::SourceOutOfDate => "source-out-of-date",
            TrustProblem::NoPath => "no-path",
            TrustProblem::OutsideDates => "outside-dates",
            TrustProblem::OutsideLimits => "outside-limits",
            TrustProblem::NotForSigning => "not-for-signing",
            TrustProblem::NotForTimestamping => "not-for-timestamping",
            TrustProblem::Other => "other",
        }
    }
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
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PortAnswer {
    pub answer: TrustAnchors,
    /// Why nothing is configured, when the port is of the older kind and
    /// gave no certificate for this. `None` otherwise.
    pub unconfigured: Option<String>,
}

/// `EVERY_USE`.
const EVERY_USE: [TrustUse; 3] =
    [TrustUse::Signatures, TrustUse::Certification, TrustUse::Timestamps];

/// `UNNAMED`: the name a source of the app's own goes by when nothing names
/// it.
const UNNAMED: &str = "a certificate without a name";

/// `trustedCertificates`: a port of your own certificates, each with what
/// it may vouch for and for which signers. An entry without `uses` vouches
/// for every use; one without `name` is called by the name in its
/// certificate. `InvalidArg` for an entry whose `certificate` can't be
/// read.
///
/// Its `anchors()` and `timestamp_anchors()` return nothing: code that knows
/// only those would read a certificate trusted for one signer as one trusted
/// for every signer under it.
pub fn trusted_certificates(entries: Vec<TrustedCertificate>) -> Result<Rc<dyn TrustPort>, Error> {
    let mut anchors = Vec::with_capacity(entries.len());
    for (index, entry) in entries.into_iter().enumerate() {
        let name = Certificate::from_ber(&entry.certificate).and_then(|_| match entry.name {
            Some(name) => Ok(Some(name)),
            None => holder_name_of(&entry.certificate),
        });
        let name = name.map_err(|error| {
            Error::engine(
                "InvalidArg",
                format!(
                    "trustedCertificates(): entry {index} holds no certificate that can be read: {}",
                    error.message
                ),
            )
            .with("details", json!({ "field": "certificate", "index": index }))
        })?;
        anchors.push(TrustAnchor {
            certificate: entry.certificate,
            uses: entry.uses.unwrap_or_else(|| EVERY_USE.to_vec()),
            source: TrustSource::App { name: name.unwrap_or_else(|| UNNAMED.into()) },
            signers: entry.signers,
            policies: None,
            policies_on: None,
            periods: None,
        });
    }
    Ok(Rc::new(TrustedCertificates(anchors)))
}

/// The port [`trusted_certificates`] makes.
struct TrustedCertificates(Vec<TrustAnchor>);

impl TrustPort for TrustedCertificates {
    fn anchors(&self) -> Promise<Vec<Vec<u8>>> {
        Promise::resolved(Vec::new())
    }

    fn timestamp_anchors(&self) -> Option<Promise<Vec<Vec<u8>>>> {
        Some(Promise::resolved(Vec::new()))
    }

    fn has_timestamp_anchors(&self) -> bool {
        true
    }

    fn trust_anchors(&self, _request: &TrustRequest) -> Option<Promise<TrustAnchors>> {
        Some(Promise::resolved(TrustAnchors::new(self.0.clone(), Vec::new())))
    }

    fn has_trust_anchors(&self) -> bool {
        true
    }

    fn has_qualification(&self) -> bool {
        false
    }
}

/// `combineTrust`: one port for several. With no ports or only unconfigured
/// ports, trust is unknown. Every anchor keeps its own source, uses and
/// limits; the same certificate from two ports is two anchors, and a limit
/// on one never loosens the other. The order decides only which source a
/// verdict names when several vouch. A port that fails is a gap, and the
/// others still answer.
///
/// It has `qualification` when one of the ports has it. The answers of
/// those ports that agree count once; two that differ decide nothing, so
/// there too the order decides nothing.
///
/// Its `anchors()` and `timestamp_anchors()` return nothing, as
/// [`trusted_certificates`]'s do.
pub fn combine_trust(ports: Vec<Rc<dyn TrustPort>>) -> Rc<dyn TrustPort> {
    Rc::new(CombinedTrust(ports))
}

/// The port [`combine_trust`] makes.
struct CombinedTrust(Vec<Rc<dyn TrustPort>>);

impl TrustPort for CombinedTrust {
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
        // `Promise.all`: every port is asked before any answer is read.
        let asked: Vec<Promise<PortAnswer>> = self
            .0
            .iter()
            .map(|port| {
                let (port, request) = (port.clone(), request.clone());
                Promise::spawn(async move { Ok(anchors_for(&port, &request).await) })
            })
            .collect();
        Some(Promise::spawn(async move {
            let mut answers = Vec::with_capacity(asked.len());
            for answer in asked {
                answers.push(answer.await?);
            }
            if answers.iter().all(|answer| answer.unconfigured.is_some()) {
                let reason = answers.first().and_then(|answer| answer.unconfigured.clone());
                return Ok(TrustAnchors {
                    unconfigured: Some(reason.unwrap_or_else(|| NO_TRUST_ANCHORS.into())),
                    ..TrustAnchors::default()
                });
            }
            let mut combined = TrustAnchors::default();
            let (mut candidates, mut restrictions) = (Vec::new(), Vec::new());
            for answer in answers {
                let answer = answer.answer;
                combined.anchors.extend(answer.anchors);
                combined.missing.extend(answer.missing);
                candidates.extend(answer.candidates.unwrap_or_default());
                restrictions.extend(answer.restrictions.unwrap_or_default());
            }
            combined.candidates = (!candidates.is_empty()).then_some(candidates);
            combined.restrictions = (!restrictions.is_empty()).then_some(restrictions);
            Ok(combined)
        }))
    }

    fn has_trust_anchors(&self) -> bool {
        true
    }

    fn qualification(&self, request: &QualificationRequest) -> Option<Promise<Value>> {
        // `Promise.all` over the ports that have the member, as upstream's
        // `ports.filter((port) => port.qualification !== undefined)`
        // (`packages/core/signature/src/anchors.ts:261`): each is asked
        // before any answer is read, and a port without it never is.
        let asked: Vec<Promise<Value>> = self
            .0
            .iter()
            .filter(|port| port.has_qualification())
            .filter_map(|port| {
                let asked = port.qualification(request);
                debug_assert!(
                    asked.is_some(),
                    "a port that says has_qualification must answer qualification"
                );
                asked
            })
            .collect();
        if asked.is_empty() {
            return None;
        }
        let request = request.clone();
        Some(Promise::spawn(async move {
            let mut answers = Vec::with_capacity(asked.len());
            for answer in asked {
                answers.push(read_qualification(answer.await, &request));
            }
            serde_json::to_value(agreed_qualification(&request, &answers))
                .map_err(|error| Error::new(error.to_string()))
        }))
    }

    fn has_qualification(&self) -> bool {
        self.0.iter().any(|port| port.has_qualification())
    }
}

/// `qualificationFor`: ask `trust` what the EU's lists make of a
/// certificate. `None` when the port has no `qualification`. A port that
/// rejects, answers for the other use, or answers with something that isn't
/// an answer, decides nothing and is a gap. It never fails.
pub async fn qualification_for(
    trust: &Rc<dyn TrustPort>,
    request: &QualificationRequest,
) -> Option<QualificationAnswer> {
    let asked = trust.qualification(request)?;
    debug_assert!(
        trust.has_qualification(),
        "a port that answers qualification must say so in has_qualification"
    );
    Some(read_qualification(asked.await, request))
}

/// What a port's `qualification` settled with, read as [`qualification_for`]
/// reads it.
fn read_qualification(
    settled: Result<Value, Error>,
    request: &QualificationRequest,
) -> QualificationAnswer {
    let answer = match settled {
        Ok(answer) => answer,
        Err(error) => return failed_qualification(request, &error.message),
    };
    let r#use = answer.get("use").filter(|_| !epdf_kernel::is_undefined(&answer));
    if r#use.and_then(Value::as_str) != Some(request.r#use.name()) {
        return failed_qualification(
            request,
            &format!("qualification() answered for {}", js_string(r#use)),
        );
    }
    let malformed = || {
        failed_qualification(request, "qualification() returned a malformed or inconsistent answer")
    };
    if !is_qualification_answer(&answer, request.r#use) {
        return malformed();
    }
    serde_json::from_value(answer).unwrap_or_else(|_| malformed())
}

/// A host's value as JavaScript's `String(value)` prints it; `None` is
/// `undefined`.
fn js_string(value: Option<&Value>) -> String {
    match value {
        None => "undefined".into(),
        Some(value) if epdf_kernel::is_undefined(value) => "undefined".into(),
        Some(Value::Null) => "null".into(),
        Some(Value::Bool(b)) => b.to_string(),
        Some(Value::Number(n)) => crate::number_text(n.as_f64().unwrap_or(f64::NAN)),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(items)) => items
            .iter()
            .map(|item| match item {
                Value::Null => String::new(),
                item if epdf_kernel::is_undefined(item) => String::new(),
                item => js_string(Some(item)),
            })
            .collect::<Vec<_>>()
            .join(","),
        Some(Value::Object(_)) => "[object Object]".into(),
    }
}

const NO_TRUST_ANCHORS: &str = "no trust anchors configured";

/// `anchorsFor`: ask `trust` for the anchors that could end a path.
/// `trust_anchors()` when the port has it; otherwise `anchors()`, or
/// `timestamp_anchors()` for a timestamp when the port has it, each
/// certificate an anchor of the app's own. A port that rejects is a gap,
/// named after the member that failed. It never fails.
pub(crate) async fn anchors_for(trust: &Rc<dyn TrustPort>, request: &TrustRequest) -> PortAnswer {
    let Some(asked) = trust.trust_anchors(request) else {
        return certificate_anchors_for(trust, request.r#use).await;
    };
    debug_assert!(
        trust.has_trust_anchors(),
        "a port that answers trust_anchors must say so in has_trust_anchors"
    );
    match asked.await {
        Ok(answer) => PortAnswer {
            unconfigured: answer.unconfigured,
            answer: TrustAnchors {
                anchors: answer.anchors,
                missing: answer.missing,
                candidates: answer.candidates.filter(|c| !c.is_empty()),
                restrictions: answer.restrictions.filter(|r| !r.is_empty()),
                unconfigured: None,
            },
        },
        Err(error) => failed("trustAnchors()", &error),
    }
}

/// `certificateAnchorsFor`: a bare list, asked even when there is no
/// readable signer certificate. A port with timestamp anchors of its own
/// keeps its two lists apart: for a timestamp its `timestamp_anchors()` is
/// asked, and `anchors()` only when it has none, and each bare anchor gets
/// the one use asked for. Any other port's anchors get every use.
pub(crate) async fn certificate_anchors_for(
    trust: &Rc<dyn TrustPort>,
    r#use: TrustUse,
) -> PortAnswer {
    let timestamp_anchors =
        if r#use == TrustUse::Timestamps { trust.timestamp_anchors() } else { None };
    if r#use == TrustUse::Timestamps {
        debug_assert_eq!(
            timestamp_anchors.is_some(),
            trust.has_timestamp_anchors(),
            "a port's has_timestamp_anchors must say whether timestamp_anchors answers"
        );
    }
    let separate = timestamp_anchors.is_some();
    let member = if separate { "timestampAnchors()" } else { "anchors()" };
    let uses = if trust.has_timestamp_anchors() { vec![r#use] } else { EVERY_USE.to_vec() };
    let asked = timestamp_anchors.unwrap_or_else(|| trust.anchors());
    let certificates = match asked.await {
        Ok(certificates) => certificates,
        Err(error) => return failed(member, &error),
    };
    if certificates.is_empty() {
        return PortAnswer {
            answer: TrustAnchors::default(),
            unconfigured: Some(
                if separate { "no timestamp anchors configured" } else { NO_TRUST_ANCHORS }.into(),
            ),
        };
    }
    let anchors = certificates
        .into_iter()
        .map(|certificate| TrustAnchor {
            source: TrustSource::App { name: name_or_unnamed(&certificate) },
            certificate,
            uses: uses.clone(),
            signers: None,
            policies: None,
            policies_on: None,
            periods: None,
        })
        .collect();
    PortAnswer { answer: TrustAnchors::new(anchors, Vec::new()), unconfigured: None }
}

/// `failed`: a port member that threw: a gap of the app's own source, named
/// after the member.
fn failed(member: &str, error: &Error) -> PortAnswer {
    PortAnswer {
        answer: TrustAnchors::new(
            Vec::new(),
            vec![TrustSourceGap {
                source: TrustSource::App { name: member.into() },
                reason: GapReason::NotLoaded,
                detail: Some(error.message.clone()),
            }],
        ),
        unconfigured: None,
    }
}

/// `nameOrUnnamed`: the name in a certificate, or words that say it has none
/// or can't be read.
fn name_or_unnamed(certificate: &[u8]) -> String {
    holder_name_of(certificate).ok().flatten().unwrap_or_else(|| UNNAMED.into())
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
                periods: Some(vec![Period { from: "2020-01-01".into(), until: Some(None) }]),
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

    #[test]
    fn a_kind_reason_or_problem_this_version_does_not_know_reads_as_other() {
        let source: TrustSource =
            serde_json::from_value(json!({ "kind": "a-later-kind", "name": "a source" })).unwrap();
        assert_eq!(source, TrustSource::Other { name: "a source".into() });
        // A known kind without the members it needs.
        let source: TrustSource =
            serde_json::from_value(json!({ "kind": "trust-list", "name": "a list" })).unwrap();
        assert_eq!(source, TrustSource::Other { name: "a list".into() });
        let source: TrustSource =
            serde_json::from_value(json!({ "kind": "trust-list", "name": "a list", "list": "L" }))
                .unwrap();
        assert_eq!(source, TrustSource::TrustList { name: "a list".into(), list: "L".into() });
        let reason: GapReason = serde_json::from_value(json!("a-later-reason")).unwrap();
        assert_eq!(reason, GapReason::Other);
        let problem: TrustProblem = serde_json::from_value(json!("a-later-problem")).unwrap();
        assert_eq!(problem, TrustProblem::Other);
    }

    /// A request read from JSON keeps its DER and gets a check of its own.
    #[test]
    fn a_request_read_back_from_json_keeps_its_certificates() {
        let request = TrustRequest {
            r#use: TrustUse::Signatures,
            at: "2026-01-15T00:00:00.000Z".into(),
            at_kind: AtKind::Now,
            check: TrustCheck::new(),
            certificate: vec![1, 2, 3],
            candidates: vec![vec![4], vec![5, 6]],
        };
        let written = serde_json::to_value(&request).unwrap();
        assert_eq!(written["candidates"], json!([{ "$bytes": "BA==" }, { "$bytes": "BQY=" }]));
        let read: TrustRequest = serde_json::from_value(written).unwrap();
        assert_eq!(read.certificate, request.certificate);
        assert_eq!(read.candidates, request.candidates);
        assert_ne!(read.check, request.check);
    }

    /// The gap's detail when a port's `qualification` answers with `answer`
    /// to a request about signatures.
    fn answered_for(answer: Value) -> Option<String> {
        let request = QualificationRequest {
            r#use: crate::qualification::QualificationUse::Signatures,
            at: "2026-01-15T00:00:00.000Z".into(),
            at_kind: AtKind::Now,
            check: TrustCheck::new(),
            certificate: vec![1],
            candidates: Vec::new(),
            stamped_at: None,
        };
        match read_qualification(Ok(answer), &request) {
            QualificationAnswer::Signatures(answer) => answer.gaps[0].detail.clone(),
            QualificationAnswer::Timestamps(_) => None,
        }
    }

    /// Not an upstream case: the gap names the use as `String(answer?.use)`
    /// prints it (`anchors.ts:345`).
    #[test]
    fn an_answer_for_another_use_names_it_as_string_prints_it() {
        let detail = |r#use: Value| answered_for(json!({ "use": r#use }));
        assert_eq!(answered_for(json!({})), Some("qualification() answered for undefined".into()));
        assert_eq!(
            detail(json!({ "$undefined": true })),
            Some("qualification() answered for undefined".into())
        );
        assert_eq!(
            detail(json!(["timestamps", null, { "$undefined": true }, 2, { "a": 1 }])),
            Some("qualification() answered for timestamps,,,2,[object Object]".into())
        );
    }
}
