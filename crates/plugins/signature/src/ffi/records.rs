//! The engine's signature DTOs (`packages/engine/core/src/signature/types.ts`)
//! and `epdf-signature-core`'s verdicts, as typed records. The plugin keeps
//! them as JSON; each record here decodes from that JSON through a private
//! serde twin, and a value that doesn't decode is `invalid-state`.
//!
//! Migrated by hand to the Task 13.25 plugin; compiled and tested since
//! Task 13.33. Refs are written in the engine's current spelling
//! (`objectNumber`).

use epdf_ffi::{AnnotationRef, FormFieldRef, PageRef};
use epdf_kernel::Error;
use epdf_kernel::bytes::Bytes;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

pub(crate) fn invalid_state(what: &str, e: impl std::fmt::Display) -> Error {
    Error::named("InvalidState", format!("[signature] {what} does not decode: {e}"))
        .with("code", "invalid-state")
}

/// `value` as `T`, read in place.
pub(crate) fn decode<T: DeserializeOwned>(what: &str, value: &Value) -> Result<T, Error> {
    T::deserialize(value).map_err(|e| invalid_state(what, e))
}

/// A field ref the engine's way: `{ kind: 'objectNumber', objectNumber }`
/// or `{ kind: 'fqn', name }`.
pub(crate) fn field_json(field: &FormFieldRef) -> Value {
    match field {
        FormFieldRef::ObjectNumber { field_object_number } => {
            json!({ "kind": "objectNumber", "objectNumber": field_object_number })
        }
        FormFieldRef::Fqn { name } => json!({ "kind": "fqn", "name": name }),
    }
}

/// A field ref from the engine's JSON.
pub(crate) fn field_from_json(value: &Value) -> Result<FormFieldRef, Error> {
    match value.get("kind").and_then(Value::as_str) {
        Some("objectNumber") => value
            .get("objectNumber")
            .and_then(Value::as_u64)
            .and_then(|n| u32::try_from(n).ok())
            .map(|field_object_number| FormFieldRef::ObjectNumber { field_object_number })
            .ok_or_else(|| invalid_state("a field ref", value)),
        Some("fqn") => value
            .get("name")
            .and_then(Value::as_str)
            .map(|name| FormFieldRef::Fqn { name: name.to_string() })
            .ok_or_else(|| invalid_state("a field ref", value)),
        _ => Err(invalid_state("a field ref", value)),
    }
}

fn page_from_json(value: &Value) -> Result<Option<PageRef>, Error> {
    if value.is_null() {
        return Ok(None);
    }
    Ok(Some(PageRef::from_json(value)?))
}

fn annotation_from_json(value: &Value) -> Result<Option<AnnotationRef>, Error> {
    if value.is_null() {
        return Ok(None);
    }
    Ok(Some(AnnotationRef::from_json(value)?))
}

// ── enums ────────────────────────────────────────────────────────────────────

/// What kind of signature a field holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, uniffi::Enum)]
#[serde(rename_all = "lowercase")]
pub enum SignatureKind {
    /// An ordinary signature.
    Signature,
    /// A document timestamp (`/DocTimeStamp`).
    Timestamp,
}

/// How a signature's `/ByteRange` relates to the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, uniffi::Enum)]
#[serde(rename_all = "kebab-case")]
pub enum SignatureCoverage {
    /// Exactly one chained revision, the hole being this signature's
    /// `/Contents`.
    WholeRevision,
    /// Well-formed ranges that don't seal a whole revision.
    Partial,
    /// Unusable ranges, or `/Contents` that isn't one DER object with zero padding.
    Malformed,
}

/// The modification level a signed document allows: `none` < `lta`
/// (timestamps) < `fill` (form fill and signing) < `annotate`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, uniffi::Enum)]
#[serde(rename_all = "lowercase")]
pub enum SignatureModificationLevel {
    /// No change at all.
    None,
    /// Nothing but timestamps (DocMDP P = 1). EmbedPDF allows no change at this level.
    Lta,
    /// Form fill, signing and new signature fields (P = 2).
    Fill,
    /// Annotations too, on top of `Fill` (P = 3).
    Annotate,
}

/// Which fields a lock covers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, uniffi::Enum)]
#[serde(rename_all = "lowercase")]
pub enum SignatureFieldLockAction {
    /// Every field.
    All,
    /// Only the fields it names.
    Include,
    /// Every field but those it names.
    Exclude,
}

impl SignatureFieldLockAction {
    fn as_str(self) -> &'static str {
        match self {
            SignatureFieldLockAction::All => "all",
            SignatureFieldLockAction::Include => "include",
            SignatureFieldLockAction::Exclude => "exclude",
        }
    }
}

/// What `placeMark` does with a mark over a field.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum SignatureMode {
    /// Seal the field with the signer.
    Sign,
    /// Draw the mark into the field without sealing.
    Visual,
    /// Draw the mark in without sealing, in a flow that seals with `finish()`.
    Finish,
    /// Neither: `SignRequested` fires and the app decides.
    Ask,
}

impl From<crate::SignatureMode> for SignatureMode {
    fn from(m: crate::SignatureMode) -> Self {
        match m {
            crate::SignatureMode::Sign => SignatureMode::Sign,
            crate::SignatureMode::Visual => SignatureMode::Visual,
            crate::SignatureMode::Finish => SignatureMode::Finish,
            crate::SignatureMode::Ask => SignatureMode::Ask,
        }
    }
}

impl From<SignatureMode> for crate::SignatureMode {
    fn from(m: SignatureMode) -> Self {
        match m {
            SignatureMode::Sign => crate::SignatureMode::Sign,
            SignatureMode::Visual => crate::SignatureMode::Visual,
            SignatureMode::Finish => crate::SignatureMode::Finish,
            SignatureMode::Ask => crate::SignatureMode::Ask,
        }
    }
}

// ── the snapshot ─────────────────────────────────────────────────────────────

/// A FieldMDP transform or a field `/Lock`: which fields it freezes, and an
/// optional DocMDP `/P` (1, 2 or 3) tightening.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, uniffi::Record)]
pub struct SignatureFieldLock {
    /// Which fields it covers.
    pub action: SignatureFieldLockAction,
    /// Fully qualified names; a name covers its descendants. Empty for
    /// `All`.
    pub fields: Vec<String>,
    /// The DocMDP permission (1, 2 or 3) the lock tightens the document to. Absent when it doesn't.
    #[serde(default)]
    #[uniffi(default = None)]
    pub permission: Option<u8>,
}

impl SignatureFieldLock {
    /// `FieldLockSpec` as the engine reads it.
    pub(crate) fn to_json(&self) -> Value {
        let mut out = json!({ "action": self.action.as_str(), "fields": self.fields });
        if let Some(p) = self.permission {
            out["permission"] = json!(p);
        }
        out
    }
}

/// One saved revision: the byte prefix `[0, end)`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct SignatureRevision {
    /// 0 is the original document.
    pub index: u32,
    /// The file offset just past the line ending after `%%EOF`, or just past
    /// `%%EOF` when the file ends there.
    pub end: u64,
    /// The file offset of the revision's cross-reference section.
    pub xref_offset: u64,
    /// The signature that seals exactly this revision.
    pub signature_index: Option<u32>,
}

/// What the signer claimed. None of it is verified.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct SignatureSignerClaims {
    /// The signer's name. Absent when the signature doesn't give one.
    pub name: Option<String>,
    /// Why they signed. Absent when not given.
    pub reason: Option<String>,
    /// Where they signed. Absent when not given.
    pub location: Option<String>,
    /// How to reach them. Absent when not given.
    pub contact_info: Option<String>,
    /// `/M`, when the signer says they signed (`signedAt`, an ISO date
    /// time). A claim, not verified.
    pub signed_at: Option<String>,
}

/// The field's `/SV` seed value.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct SignatureSeedValue {
    /// `/V`: the seed-value parser the signer needs (1 = PDF 1.5, 2 = PDF
    /// 1.7).
    pub parser_version: Option<u32>,
    /// `true` when the parser version is required, not just suggested.
    pub parser_version_required: bool,
    /// `/MDP /P` when present: 0 = approval signature only.
    pub mdp: Option<u8>,
    /// The signature handler to use (`/Filter`). Absent when the seed value doesn't say.
    pub filter: Option<String>,
    /// `true` when `filter` is required.
    pub filter_required: bool,
    /// The `/SubFilter` values allowed, in order of preference. Empty when the seed value doesn't
    /// say.
    pub sub_filters: Vec<String>,
    /// `true` when `subFilters` is required.
    pub sub_filters_required: bool,
    /// The digest algorithms allowed. Empty when the seed value doesn't say.
    pub digest_methods: Vec<String>,
    /// `true` when `digestMethods` is required.
    pub digest_methods_required: bool,
    /// The reasons a signer may give. Empty when the seed value doesn't say.
    pub reasons: Vec<String>,
    /// `true` when the reason must be one of `reasons`.
    pub reasons_required: bool,
    /// A required entry the engine does not implement: signing refuses.
    pub unsupported_required: bool,
}

/// The field's widget.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct SignatureWidget {
    /// `None` when the widget cannot be addressed as an annotation.
    pub annotation: Option<AnnotationRef>,
    /// The widget annotation's object number.
    pub annot_object_number: u32,
    /// `None` when no page lists the widget.
    pub page: Option<PageRef>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SignatureWidgetJson {
    #[serde(rename = "ref", default)]
    reference: Value,
    /// `FormWidget.objectNumber`: the widget annotation's object number.
    #[serde(rename = "objectNumber")]
    annot_object_number: u32,
    #[serde(default)]
    page: Value,
}

/// One signature field, signed or not.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct SignatureInfo {
    /// Position in the snapshot (field order).
    pub index: u32,
    /// The signature field. Always its object number.
    pub field: FormFieldRef,
    /// The field's fully qualified name.
    pub field_name: String,
    /// The field's widget, where the signature shows. Absent when the field has none.
    pub widget: Option<SignatureWidget>,
    /// Whether the field holds a signature.
    pub signed: bool,
    /// A signature or a document timestamp.
    pub kind: SignatureKind,
    /// The raw `/Filter` name. Absent when unsigned.
    pub filter: Option<String>,
    /// The raw `/SubFilter` name. Absent when unsigned.
    pub sub_filter: Option<String>,
    /// Four offsets, `[a, b, c, d]`.
    pub byte_range: Option<Vec<u64>>,
    /// The DER length of `/Contents`. 0 when unsigned or malformed.
    pub contents_size_bytes: u64,
    /// How the signed byte ranges relate to the file. Absent when unsigned.
    pub coverage: Option<SignatureCoverage>,
    /// The revision the signature seals. Absent unless `coverage` is `WholeRevision`.
    pub revision_index: Option<u32>,
    /// What the signer claimed. None of it is verified.
    pub signer: SignatureSignerClaims,
    /// The DocMDP permission (1, 2 or 3) the signature carries, whether or not the document names
    /// it as the certification. Absent when it carries none.
    pub doc_mdp: Option<u8>,
    /// The catalog names this signature as THE certification.
    pub catalog_certification: bool,
    /// The FieldMDP lock this signature carries. Absent when it carries none.
    pub field_mdp: Option<SignatureFieldLock>,
    /// The field's own `/Lock`. Absent when it has none.
    pub lock: Option<SignatureFieldLock>,
    /// The field's seed value: what a signature on it should or must satisfy. Absent when it has
    /// none.
    pub seed_value: Option<SignatureSeedValue>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SignatureInfoJson {
    index: u32,
    field: Value,
    field_name: String,
    widget: Option<SignatureWidgetJson>,
    signed: bool,
    kind: SignatureKind,
    filter: Option<String>,
    sub_filter: Option<String>,
    byte_range: Option<Vec<u64>>,
    contents_size_bytes: u64,
    coverage: Option<SignatureCoverage>,
    revision_index: Option<u32>,
    signer: SignatureSignerClaims,
    doc_mdp: Option<u8>,
    catalog_certification: bool,
    field_mdp: Option<SignatureFieldLock>,
    lock: Option<SignatureFieldLock>,
    seed_value: Option<SignatureSeedValue>,
}

impl SignatureInfo {
    pub(crate) fn from_json(value: &Value) -> Result<Self, Error> {
        let j: SignatureInfoJson = decode("a signature", value)?;
        let widget = match j.widget {
            Some(w) => Some(SignatureWidget {
                annotation: annotation_from_json(&w.reference)?,
                annot_object_number: w.annot_object_number,
                page: page_from_json(&w.page)?,
            }),
            None => None,
        };
        Ok(SignatureInfo {
            index: j.index,
            field: field_from_json(&j.field)?,
            field_name: j.field_name,
            widget,
            signed: j.signed,
            kind: j.kind,
            filter: j.filter,
            sub_filter: j.sub_filter,
            byte_range: j.byte_range,
            contents_size_bytes: j.contents_size_bytes,
            coverage: j.coverage,
            revision_index: j.revision_index,
            signer: j.signer,
            doc_mdp: j.doc_mdp,
            catalog_certification: j.catalog_certification,
            field_mdp: j.field_mdp,
            lock: j.lock,
            seed_value: j.seed_value,
        })
    }

    pub(crate) fn list_from_json(list: &[Value]) -> Result<Vec<Self>, Error> {
        list.iter().map(Self::from_json).collect()
    }
}

/// Where a field lock comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, uniffi::Enum)]
#[serde(rename_all = "lowercase")]
pub enum DocumentFieldLockSource {
    /// The signature's FieldMDP lock.
    Fieldmdp,
    /// The `/Lock` of the field the signature signed.
    Lock,
}

/// A lock an earlier signature established.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct DocumentFieldLock {
    /// The signature whose lock it is: its `index` among the signatures.
    pub signature_index: u32,
    /// Where the lock comes from.
    pub source: DocumentFieldLockSource,
    /// Which fields it locks.
    pub spec: SignatureFieldLock,
}

/// The certification signature and its DocMDP permission.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct DocumentCertification {
    /// The certification signature's `index` among the signatures.
    pub signature_index: u32,
    /// The DocMDP permission it grants: 1, 2 or 3.
    pub permission: u8,
}

/// What the signatures in a document mean for what comes after: what a
/// signer declared (`enforced`, refused) and what a validator holds later
/// changes to (`judged`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct DocumentProtection {
    /// What signers declared and EmbedPDF refuses to break: a certification's or a signed field
    /// lock's level. Absent when nothing declared one (unsigned, or approval signatures only).
    pub enforced: Option<SignatureModificationLevel>,
    /// What a validator holds later changes to: the declared level, or `Annotate` when only
    /// approval signatures exist. Never refused, only judged. Absent when nothing is signed.
    pub judged: Option<SignatureModificationLevel>,
    /// The certification signature. Absent when there is none.
    pub certification: Option<DocumentCertification>,
    /// The field locks signed signatures put on the current bytes.
    pub field_locks: Vec<DocumentFieldLock>,
    /// The version of the policy that derived this.
    pub policy_version: u32,
}

impl DocumentProtection {
    pub(crate) fn from_json(value: &Value) -> Result<Self, Error> {
        decode("a document protection", value)
    }
}

/// The document's signatures, revisions and protection.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct SignatureSnapshot {
    /// False when the cross-reference chain is broken: every byte fact is
    /// then indeterminate.
    pub chain_valid: bool,
    /// The saved revisions, oldest first. Empty when `chainValid` is `false`.
    pub revisions: Vec<SignatureRevision>,
    /// Every signature field, signed or not, in field order.
    pub signatures: Vec<SignatureInfo>,
    /// What the signatures allow from now on.
    pub protection: DocumentProtection,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SignatureSnapshotJson {
    chain_valid: bool,
    revisions: Vec<SignatureRevision>,
    signatures: Vec<Value>,
    protection: DocumentProtection,
}

impl SignatureSnapshot {
    pub(crate) fn from_json(value: &Value) -> Result<Self, Error> {
        let j: SignatureSnapshotJson = decode("a signature snapshot", value)?;
        Ok(SignatureSnapshot {
            chain_valid: j.chain_valid,
            revisions: j.revisions,
            signatures: SignatureInfo::list_from_json(&j.signatures)?,
            protection: j.protection,
        })
    }
}

/// A parked two-phase signing: the document is read-only until it
/// completes or is aborted.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct SignaturePending {
    /// The signing's identifier, as `completeSignature` takes it.
    pub signing_id: String,
    /// The field being signed.
    pub field: FormFieldRef,
}

impl TryFrom<crate::SignaturePending> for SignaturePending {
    type Error = Error;
    fn try_from(p: crate::SignaturePending) -> Result<Self, Error> {
        Ok(SignaturePending { signing_id: p.signing_id, field: field_from_json(&p.field)? })
    }
}

// ── verdicts ─────────────────────────────────────────────────────────────────

/// Do the signed bytes still hash to what the CMS signed?
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, uniffi::Enum)]
#[serde(rename_all = "lowercase")]
pub enum SignatureIntegrity {
    /// The signed bytes are intact: the coverage is a whole revision and the CMS message digest
    /// matches.
    Valid,
    /// The bytes changed, or the digest doesn't match.
    Invalid,
    /// It couldn't be established.
    Indeterminate,
}

/// The CMS signature over its signed attributes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, uniffi::Enum)]
#[serde(rename_all = "lowercase")]
pub enum SignatureCryptography {
    /// The CMS verifies with its own certificate.
    Valid,
    /// The CMS doesn't verify.
    Invalid,
    /// The CMS uses an algorithm EmbedPDF can't check.
    Unsupported,
}

/// The signer's chain against the trust anchors.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, uniffi::Enum)]
#[serde(rename_all = "lowercase")]
pub enum SignatureTrustStatus {
    /// The certificate chains to one of your trust anchors.
    Trusted,
    /// It doesn't.
    Untrusted,
    /// It couldn't be established.
    Unknown,
}

/// When the chain was judged.
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum SignatureValidationTime {
    /// As of now.
    Now,
    /// A verified RFC 3161 token's time, as an ISO 8601 string.
    Timestamp {
        /// The token's time.
        gen_time: String,
    },
}

impl SignatureValidationTime {
    fn from_json(value: &Value) -> Result<Self, Error> {
        match value.get("kind").and_then(Value::as_str) {
            Some("now") => Ok(SignatureValidationTime::Now),
            Some("timestamp") => {
                let gen_time = value
                    .get("genTime")
                    .and_then(Value::as_str)
                    .ok_or_else(|| invalid_state("a validation time", value))?;
                Ok(SignatureValidationTime::Timestamp { gen_time: gen_time.into() })
            }
            _ => Err(invalid_state("a validation time", value)),
        }
    }
}

impl From<SignatureValidationTime> for epdf_signature_core::ValidationTime {
    fn from(t: SignatureValidationTime) -> Self {
        match t {
            SignatureValidationTime::Now => epdf_signature_core::ValidationTime::Now,
            SignatureValidationTime::Timestamp { gen_time } => {
                epdf_signature_core::ValidationTime::Timestamp { stamped_at: gen_time }
            }
        }
    }
}

/// What changed after a signature, judged.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, uniffi::Enum)]
#[serde(rename_all = "lowercase")]
pub enum SignatureModificationsVerdict {
    /// Nothing changed.
    Unchanged,
    /// Only changes the signatures allow.
    Permitted,
    /// A change the signatures forbid.
    Forbidden,
    /// The changes couldn't be judged.
    Indeterminate,
}

/// Which bytes were judged: the saved ones or the unsaved working copy.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, uniffi::Enum)]
#[serde(rename_all = "kebab-case")]
pub enum SignatureModificationsBasis {
    /// The saved bytes, as a file on disk says.
    Persisted,
    /// The saved bytes plus your unsaved edits, as the file a save would write says. A viewer shows
    /// this one.
    WorkingCopy,
}

impl SignatureModificationsBasis {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            SignatureModificationsBasis::Persisted => "persisted",
            SignatureModificationsBasis::WorkingCopy => "working-copy",
        }
    }
}

/// What changed after the signature, and how that is judged.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct SignatureModifications {
    /// The judgement.
    pub verdict: SignatureModificationsVerdict,
    /// Why, when there's something to explain. Absent otherwise.
    #[serde(default)]
    pub detail: Option<String>,
    /// Which bytes were judged.
    pub basis: SignatureModificationsBasis,
    /// How many revisions came after the one this signature sealed. Absent when there are none.
    #[serde(default)]
    pub later_revisions: Option<u32>,
    /// `true` when an object was changed after the signature and holds the signed value again.
    /// Absent when not.
    #[serde(default)]
    pub undone: Option<bool>,
}

/// The one answer a UI shows. Never `Valid` without trust anchors.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, uniffi::Enum)]
#[serde(rename_all = "kebab-case")]
pub enum SignatureSummary {
    /// The signature is intact, verifies and chains to a trust anchor.
    Valid,
    /// The signature is intact and verifies, but its signer isn't trusted.
    ValidUntrusted,
    /// Something is proven wrong, such as changed bytes or a revoked certificate.
    Invalid,
    /// A fact couldn't be established.
    Indeterminate,
}

/// One signature, judged. Of the parsed CMS only what its signer claims is
/// exported: `signature` and `trust_reason` carry the rest a UI shows.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct SignatureVerdict {
    /// The signature field and what it says.
    pub signature: SignatureInfo,
    /// Whether the signed bytes are intact.
    pub integrity: SignatureIntegrity,
    /// Whether the CMS verifies.
    pub cryptography: SignatureCryptography,
    /// Whether the signer chains to a trust anchor.
    pub trust: SignatureTrustStatus,
    /// Why the signer isn't trusted, when it isn't. Absent otherwise.
    pub trust_reason: Option<String>,
    /// Why the signer isn't trusted, as a value to branch on; `trust_reason` says it in words.
    /// Absent when it is trusted.
    pub trust_problem: Option<SignatureTrustProblem>,
    /// The source of the anchor `path` ends at: the first source, in the order you gave them,
    /// whose path holds. Absent unless trusted.
    pub trusted_through: Option<SignatureTrustSource>,
    /// The sources that couldn't answer, also when another one vouched. Empty when every source
    /// answered.
    pub trust_gaps: Vec<SignatureTrustSourceGap>,
    /// The validated certificates (DER), the signer's first, the anchor last. Absent unless
    /// trusted.
    pub path: Option<Vec<Vec<u8>>>,
    /// Who the certificate that signed belongs to: its common name, or its organization when it
    /// has no common name. Absent when it has neither, or when no certificate can be read. For a
    /// document timestamp it is the timestamp authority's.
    ///
    /// It is not `signature.signer.name`, which is what the file states and nobody checks.
    /// `trust` vouches for this name only, and it names who signed only when `summary` is
    /// `Valid`. Until then it is a claim too: a certificate anybody made can carry any name, and
    /// a file changed after signing still holds the certificate it was signed with.
    pub signer_name: Option<String>,
    /// When the signer's certificate was judged.
    pub validation_time: SignatureValidationTime,
    /// What changed after the signature.
    pub modifications: SignatureModifications,
    /// The one answer to show. `Invalid` only on evidence; `Indeterminate` whenever a fact couldn't
    /// be established.
    pub summary: SignatureSummary,
    /// `summary` for the loaded file alone, whatever `until` asked for. The two differ only when
    /// unsaved edits were judged (`modifications.basis` is `WorkingCopy`) and they change the
    /// answer: a signature that holds in the file and that a save would break is `Invalid` in
    /// `summary` and not here.
    pub persisted_summary: SignatureSummary,
    /// A save would invalidate this signature: unsaved edits are the only reason it reads
    /// invalid. `true` when `summary` is `Invalid` and `persisted_summary` isn't.
    pub invalidation_predicted: bool,
    /// The answer to show: the worse of `summary` and `persisted_summary`, so it never reads
    /// better than the loaded file. A signature that holds in the loaded file and that a save
    /// would invalidate keeps the loaded file's answer, and `invalidation_predicted` says the
    /// rest.
    pub shown_summary: SignatureSummary,
    /// The signer's certificates at `validation_time`, from the answers
    /// the file holds and those the `revocation` setting fetched.
    pub revocation: SignatureRevocationStatus,
    /// Whether a revocation answer contributed to this result. `false` when no answer was needed.
    pub revocation_answered: bool,
    /// Which certificate, and why, when `revocation` isn't `Good`. Absent otherwise.
    pub revocation_reason: Option<String>,
    /// The signature's own RFC 3161 timestamp, when it carries one.
    pub timestamp: Option<SignatureTimestampVerdict>,
    /// Whether the file alone lets a reader check it with no network.
    pub long_term: SignatureLongTermVerdict,
    /// Whether it is a qualified electronic signature or seal in EU law, from the EU's trusted
    /// lists. Never read by `trust` or `summary`. Absent when no source of `trust` can answer it,
    /// and for a document timestamp, whose token's is in `timestamp`.
    pub qualification: Option<SignatureQualification>,
    /// What the holder of the key stated inside the signature. Not verified: `Valid` proves that
    /// the key signed these facts, and says nothing about whether they are true. Show them as the
    /// signer's own words. Empty when there are none, or `claimed_attributes_problem` says why
    /// they can't be read.
    pub claimed_attributes: Vec<SignatureClaimedAttribute>,
    /// Why `claimed_attributes` can't be read. It doesn't make the signature invalid. Absent
    /// otherwise.
    pub claimed_attributes_problem: Option<SignatureClaimedAttributesProblem>,
}

/// One fact the holder of a key states inside a signature. Stated, not verified.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct SignatureClaimedAttribute {
    /// The kind of fact, as a dotted object identifier.
    pub oid: String,
    /// Its value or values, each one DER element. `claimed_text_of` and `claimed_bytes_of` read
    /// the common ones.
    pub values: Vec<Vec<u8>>,
}

/// Why the facts stated in a signature can't be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, uniffi::Enum)]
#[serde(rename_all = "kebab-case")]
pub enum SignatureClaimedAttributesProblem {
    /// One kind, or the whole list, is there twice, so nobody can tell which one counts.
    Repeated,
    /// They aren't written the way the standard says.
    Unreadable,
}

// ── trust sources and qualification ──────────────────────────────────────────

/// Why a certificate isn't trusted, as a value to branch on (`TrustProblem`). A value this
/// version doesn't know reads as `Other`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, uniffi::Enum)]
#[serde(rename_all = "kebab-case")]
pub enum SignatureTrustProblem {
    /// No trust is set, or it gives no certificate for this. Trust is `Unknown`.
    NoneConfigured,
    /// Nothing vouches, and a source that might have couldn't answer. Trust is `Unknown`.
    SourceUnavailable,
    /// The same, and every source that couldn't answer has run out.
    SourceOutOfDate,
    /// The certificate doesn't lead to an anchor.
    NoPath,
    /// A certificate on the way was outside its dates at the time it is judged.
    OutsideDates,
    /// The path falls outside the uses, signers, policies or periods of its anchor or a listed
    /// key on the way.
    OutsideLimits,
    /// The signer's certificate isn't made for signing documents, whatever the anchors say.
    NotForSigning,
    /// A timestamp authority's certificate isn't made for timestamping and nothing else.
    NotForTimestamping,
    /// Anything else, such as a certificate that can't be read.
    #[serde(other)]
    Other,
}

/// Where an anchor comes from, for a verdict and for a viewer (`TrustSource`). Every kind has a
/// `name` that can be shown without knowing the kind. A kind this version doesn't know, or a
/// known kind without the members it needs, reads as `Other` with the name it gave.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum SignatureTrustSource {
    /// The application's own certificates.
    App {
        /// What to call the source.
        name: String,
    },
    /// A service on the trusted list of a member state of the European Union.
    EuTrustedList {
        /// What to call the source.
        name: String,
        /// The member state, two letters.
        country: String,
        /// The trust service provider.
        provider: String,
        /// The service.
        service: String,
        /// The service's type, a URI.
        service_type: String,
        /// Whether the publisher's signature on the list was checked.
        publisher_checked: bool,
        /// When the list was issued, ISO 8601.
        issued_at: String,
        /// When it was last fetched and found current, ISO 8601.
        refreshed_at: String,
    },
    /// Adobe's Approved Trust List.
    AdobeApproved {
        /// What to call the source.
        name: String,
        /// Whether the publisher's signature on the list was checked.
        publisher_checked: bool,
        /// When the list was issued, ISO 8601.
        issued_at: String,
        /// When it was last fetched and found current, ISO 8601.
        refreshed_at: String,
    },
    /// Adobe's copy of the European Union's lists.
    AdobeEu {
        /// What to call the source.
        name: String,
        /// The member state, when the entry names one.
        country: Option<String>,
        /// Whether the publisher's signature on the list was checked.
        publisher_checked: bool,
        /// When the list was issued, ISO 8601.
        issued_at: String,
        /// When it was last fetched and found current, ISO 8601.
        refreshed_at: String,
    },
    /// A whole list, when what is said is about the list rather than an entry on it, such as a
    /// list that didn't load or has run out.
    TrustList {
        /// What to call the source.
        name: String,
        /// The list's name, as the package that reads it names it (`eu/DE`,
        /// `eu/list-of-lists`).
        list: String,
    },
    /// Any other source.
    Other {
        /// What to call the source.
        name: String,
    },
}

impl From<epdf_signature_core::anchors::TrustSource> for SignatureTrustSource {
    fn from(source: epdf_signature_core::anchors::TrustSource) -> Self {
        use epdf_signature_core::anchors::TrustSource as Core;
        match source {
            Core::App { name } => SignatureTrustSource::App { name },
            Core::EuTrustedList { name, country, provider, service, service_type, from } => {
                SignatureTrustSource::EuTrustedList {
                    name,
                    country,
                    provider,
                    service,
                    service_type,
                    publisher_checked: from.publisher_checked,
                    issued_at: from.issued_at,
                    refreshed_at: from.refreshed_at,
                }
            }
            Core::AdobeApproved { name, from } => SignatureTrustSource::AdobeApproved {
                name,
                publisher_checked: from.publisher_checked,
                issued_at: from.issued_at,
                refreshed_at: from.refreshed_at,
            },
            Core::AdobeEu { name, country, from } => SignatureTrustSource::AdobeEu {
                name,
                country,
                publisher_checked: from.publisher_checked,
                issued_at: from.issued_at,
                refreshed_at: from.refreshed_at,
            },
            Core::TrustList { name, list } => SignatureTrustSource::TrustList { name, list },
            Core::Other { name } => SignatureTrustSource::Other { name },
        }
    }
}

// By hand: `serde(other)` needs a unit variant, and `Other` keeps the name. The core's reading
// decides what is known, so a host and the core read a source the same way.
impl<'de> Deserialize<'de> for SignatureTrustSource {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = Value::deserialize(deserializer)?;
        Ok(epdf_signature_core::anchors::TrustSource::from_json(&value).into())
    }
}

/// Why a source couldn't answer (`TrustSourceGap['reason']`). A reason this version doesn't
/// know reads as `Other`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, uniffi::Enum)]
#[serde(rename_all = "kebab-case")]
pub enum SignatureTrustGapReason {
    /// It didn't load.
    NotLoaded,
    /// It has run out.
    OutOfDate,
    /// It fails the check of who published it.
    NotAuthentic,
    /// It holds an entry with a restriction this version doesn't know.
    NotUnderstood,
    /// Anything else.
    #[serde(other)]
    Other,
}

/// A source that couldn't answer (`TrustSourceGap`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, uniffi::Record)]
pub struct SignatureTrustSourceGap {
    /// The source.
    pub source: SignatureTrustSource,
    /// Why.
    pub reason: SignatureTrustGapReason,
    /// What went wrong, in words, for a log. Absent when nothing was said.
    #[serde(default)]
    pub detail: Option<String>,
}

/// Each answer of the qualification procedure (`QualifiedStatus`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, uniffi::Enum)]
#[serde(rename_all = "kebab-case")]
pub enum SignatureQualifiedStatus {
    /// Qualified.
    Qualified,
    /// Not qualified.
    NotQualified,
    /// It can't be told.
    Unknown,
}

/// What a signature is, or would be (`SignatureQualification['kind']`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, uniffi::Enum)]
#[serde(rename_all = "lowercase")]
pub enum SignatureQualifiedKind {
    /// A person's signature.
    Signature,
    /// An organization's seal.
    Seal,
}

/// Why a signature or a timestamp isn't qualified, as a value to branch on
/// (`QualificationProblem`). A value this version doesn't know reads as `Other`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, uniffi::Enum)]
#[serde(rename_all = "kebab-case")]
pub enum SignatureQualificationProblem {
    /// No service of the kind asked for ends the certificate's path.
    NotListed,
    /// The service was withdrawn at the time, or its record isn't for this kind.
    NotGranted,
    /// The certificate and the list make it qualified for neither signatures nor seals.
    NotAQualifiedCertificate,
    /// A qualified certificate whose key was not in a qualified device.
    DeviceNotQualified,
    /// The signature, or a timestamp's token, is invalid.
    SignatureInvalid,
    /// It is neither invalid nor valid: indeterminate, or not trusted.
    SignatureNotChecked,
    /// Missing evidence for the signer's path or an authority whose timestamp established the
    /// validation time.
    RevocationNotChecked,
    /// A list it needs couldn't be used.
    SourceUnavailable,
    /// The same, and every list that couldn't be used has run out.
    SourceOutOfDate,
    /// The list contradicts itself.
    ListInconsistent,
    /// The organization in the certificate's issuer (a timestamp authority's own) is none of the
    /// provider's names.
    ProviderNameDiffers,
    /// A record or a qualifier this version can't read could decide it.
    ListNotUnderstood,
    /// Qualified, but the certificate states no kind, several, or one this version can't read,
    /// and the list doesn't settle it.
    CertificateInconsistent,
    /// Qualified for two kinds at once.
    KindsConflict,
    /// The answers at the two times differ.
    TimesDisagree,
    /// Two sources answer differently.
    SourcesDisagree,
    /// Anything else.
    #[serde(other)]
    Other,
}

/// What doesn't fit and changes no answer (`QualificationWarning`). A value this version
/// doesn't know reads as `Other`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, uniffi::Enum)]
#[serde(rename_all = "kebab-case")]
pub enum SignatureQualificationWarning {
    /// Two listed services with the same status end the path.
    ServiceListedTwice,
    /// The certificate states more than one kind.
    SeveralTypes,
    /// Qualified for one kind, while the answer for another is `Unknown`.
    KindUnknown,
    /// Anything else.
    #[serde(other)]
    Other,
}

/// What the lists said about a certificate at one time (`QualifiedFor`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct SignatureQualifiedFor {
    /// ISO 8601.
    pub at: String,
    /// A qualified certificate for electronic signatures.
    pub for_signatures: SignatureQualifiedStatus,
    /// A qualified certificate for electronic seals.
    pub for_seals: SignatureQualifiedStatus,
    /// A qualified certificate for website authentication.
    pub for_websites: SignatureQualifiedStatus,
}

/// What the lists make of the certificate that signed (`CertificateQualification`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct SignatureCertificateQualification {
    /// Whether it was a qualified certificate for electronic signatures, at both times.
    pub for_signatures: SignatureQualifiedStatus,
    /// Whether it was a qualified certificate for electronic seals, at both times.
    pub for_seals: SignatureQualifiedStatus,
    /// Whether it was a qualified certificate for website authentication, at both times.
    pub for_websites: SignatureQualifiedStatus,
    /// At the time the signature is judged.
    pub when_judged: SignatureQualifiedFor,
    /// On the day the certificate was issued: its `notBefore`.
    pub when_issued: SignatureQualifiedFor,
    /// The listed services the certificate's path ends at. Empty when none does.
    #[serde(default)]
    pub services: Vec<SignatureTrustSource>,
}

/// What EU law makes of a signature, from the EU's trusted lists (ETSI TS 119 615)
/// (`SignatureQualification`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, uniffi::Record)]
pub struct SignatureQualification {
    /// Whether it is a qualified electronic signature or seal: valid in the loaded file and in
    /// what a save would write, its certificate qualified for one kind at both times, and its key
    /// in a qualified device.
    pub signature: SignatureQualifiedStatus,
    /// What it is, or would be. Absent when neither can be told.
    #[serde(default)]
    pub kind: Option<SignatureQualifiedKind>,
    /// What the lists make of its certificate.
    pub certificate: SignatureCertificateQualification,
    /// Whether the key was in a qualified signature creation device at the time judged. Absent
    /// when the certificate is qualified for neither signatures nor seals.
    #[serde(default)]
    pub device: Option<SignatureQualifiedStatus>,
    /// Why `signature` isn't `Qualified`. Absent when it is.
    #[serde(default)]
    pub problem: Option<SignatureQualificationProblem>,
    /// What doesn't fit and changes no answer.
    #[serde(default)]
    pub warnings: Vec<SignatureQualificationWarning>,
    /// The lists that couldn't be used.
    #[serde(default)]
    pub gaps: Vec<SignatureTrustSourceGap>,
}

/// An authority's answer at one time (`AuthorityAt`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, uniffi::Record)]
pub struct SignatureAuthorityAt {
    /// ISO 8601.
    pub at: String,
    /// Whether the authority was a granted qualified timestamp service then.
    pub authority: SignatureQualifiedStatus,
}

/// What EU law makes of a timestamp, from the EU's trusted lists (ETSI TS 119 615)
/// (`TimestampQualification`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct SignatureTimestampQualification {
    /// Whether it is a qualified electronic timestamp: the token is valid and its authority
    /// qualified.
    pub timestamp: SignatureQualifiedStatus,
    /// Whether the authority was a granted qualified timestamp service, at both times.
    pub authority: SignatureQualifiedStatus,
    /// At the time the authority is judged.
    pub when_judged: SignatureAuthorityAt,
    /// At the time the token states, its `stamped_at`.
    pub when_stamped: SignatureAuthorityAt,
    /// The listed services the authority's certificate matches.
    #[serde(default)]
    pub services: Vec<SignatureTrustSource>,
    /// Why `timestamp` isn't `Qualified`. Absent when it is.
    #[serde(default)]
    pub problem: Option<SignatureQualificationProblem>,
    /// What doesn't fit and changes no answer.
    #[serde(default)]
    pub warnings: Vec<SignatureQualificationWarning>,
    /// The lists that couldn't be used.
    #[serde(default)]
    pub gaps: Vec<SignatureTrustSourceGap>,
}

// ── the document verdict ─────────────────────────────────────────────────────

/// What follows the signature or document timestamp signed last (`DocumentCoverage`).
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct SignatureDocumentCoverage {
    /// The verdict of the signature or document timestamp signed last: the one that seals the
    /// latest revision. When none seals a whole revision, the last in the list.
    pub last: SignatureVerdict,
    /// `true` only when the check confirms that nothing follows the last signature or
    /// timestamp. Includes unsaved edits when checking the working copy. `false` if analysis
    /// failed.
    pub complete: bool,
}

/// The verdict of a whole document: the line a PDF app leads with (`DocumentVerdict`). It is
/// made from the signatures' verdicts and adds no fact of its own: each answer is the worst of
/// the same answer of every signature and document timestamp. Lead with `shown_summary`, and say
/// that a save would invalidate it when `invalidation_predicted` is `true` and `shown_summary`
/// is `Valid` or `ValidUntrusted`.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct SignatureDocumentVerdict {
    /// The worst `summary`: what the file a save would write says.
    pub summary: SignatureSummary,
    /// The worst `persisted_summary`: what the loaded file says.
    pub persisted_summary: SignatureSummary,
    /// The worst `shown_summary`: the answer to show. It never reads better than the loaded
    /// file, and is `Invalid` only when some signature's is.
    pub shown_summary: SignatureSummary,
    /// A save would invalidate the document: `summary` is `Invalid` and `persisted_summary`
    /// isn't.
    pub invalidation_predicted: bool,
    /// The verdict whose line the document's line repeats: the worst by the line it shows, where
    /// one a save would invalidate reads worse than any that holds; among equal ones, the one
    /// signed first.
    pub decided_by: SignatureVerdict,
    /// Whether the signature or document timestamp signed last covers the whole file.
    pub coverage: SignatureDocumentCoverage,
    /// The verdict of the certification, or absent without one.
    pub certification: Option<SignatureVerdict>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SignatureDocumentCoverageJson {
    last: Value,
    complete: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SignatureDocumentVerdictJson {
    summary: SignatureSummary,
    persisted_summary: SignatureSummary,
    shown_summary: SignatureSummary,
    invalidation_predicted: bool,
    decided_by: Value,
    coverage: SignatureDocumentCoverageJson,
    #[serde(default)]
    certification: Value,
}

impl SignatureDocumentVerdict {
    /// The document verdict, `None` for `null` (nothing signed).
    pub(crate) fn from_json(value: &Value) -> Result<Option<Self>, Error> {
        if value.is_null() {
            return Ok(None);
        }
        let j: SignatureDocumentVerdictJson = decode("a document verdict", value)?;
        Ok(Some(SignatureDocumentVerdict {
            summary: j.summary,
            persisted_summary: j.persisted_summary,
            shown_summary: j.shown_summary,
            invalidation_predicted: j.invalidation_predicted,
            decided_by: SignatureVerdict::from_json(&j.decided_by)?,
            coverage: SignatureDocumentCoverage {
                last: SignatureVerdict::from_json(&j.coverage.last)?,
                complete: j.coverage.complete,
            },
            certification: match &j.certification {
                Value::Null => None,
                certification => Some(SignatureVerdict::from_json(certification)?),
            },
        }))
    }
}

/// A path of DER certificates from the verdict JSON, `None` for `null`.
fn path_from_json(value: &Value) -> Result<Option<Vec<Vec<u8>>>, Error> {
    if value.is_null() {
        return Ok(None);
    }
    value
        .as_array()
        .ok_or_else(|| invalid_state("a certificate path", value))?
        .iter()
        .map(|der| {
            Bytes::from_json(der)
                .map(|b| b.0)
                .ok_or_else(|| invalid_state("a path certificate", der))
        })
        .collect::<Result<Vec<_>, _>>()
        .map(Some)
}

/// What the revocation answers say about a certificate.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, uniffi::Enum)]
#[serde(rename_all = "lowercase")]
pub enum SignatureRevocationStatus {
    /// Not withdrawn.
    Good,
    /// Withdrawn by the time it was judged.
    Revoked,
    /// No answer speaks for that time, or the certificate isn't trusted.
    Unknown,
}

/// What an RFC 3161 token is worth (`TimestampVerdict`).
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct SignatureTimestampVerdict {
    /// Whether the token verifies and stamps the bytes it belongs to.
    pub cryptography: SignatureCryptography,
    /// Whether the authority chains to one of your timestamp anchors.
    pub trust: SignatureTrustStatus,
    /// Why the authority isn't trusted, when it isn't. Absent otherwise.
    pub trust_reason: Option<String>,
    /// Why the authority isn't trusted, as a value to branch on. Absent when it is.
    pub trust_problem: Option<SignatureTrustProblem>,
    /// The source of the anchor `path` ends at. Absent unless trusted.
    pub trusted_through: Option<SignatureTrustSource>,
    /// The sources that couldn't answer. Empty when every source answered.
    pub trust_gaps: Vec<SignatureTrustSourceGap>,
    /// The validated certificates (DER), the authority's first, the anchor last. Absent unless
    /// trusted. An authority whose certificate is itself a timestamp anchor has a path of that
    /// one certificate.
    pub path: Option<Vec<Vec<u8>>>,
    /// When the authority was judged: now, or at a later document timestamp.
    pub validation_time: SignatureValidationTime,
    /// Whether a certificate between the authority and your anchor was withdrawn.
    pub revocation: SignatureRevocationStatus,
    /// Whether a revocation answer contributed to this result. `false` when no answer was needed.
    pub revocation_answered: bool,
    /// Which certificate, and why, when `revocation` isn't `Good`. Absent otherwise.
    pub revocation_reason: Option<String>,
    /// The common name of the authority's certificate. Absent when it has none or it wasn't found.
    pub authority_name: Option<String>,
    /// Whether it is a qualified electronic timestamp in EU law, from the EU's trusted lists.
    /// Absent when no source of `trust` can answer it.
    pub qualification: Option<SignatureTimestampQualification>,
    /// What the token is worth. `Valid` only when it verifies and you trust its authority.
    pub summary: SignatureSummary,
    /// The token's time, ISO 8601.
    pub stamped_at: Option<String>,
    /// DER of the authority's certificate.
    pub authority_certificate: Option<Vec<u8>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SignatureTimestampVerdictJson {
    cryptography: SignatureCryptography,
    trust: SignatureTrustStatus,
    #[serde(default)]
    trust_reason: Option<String>,
    #[serde(default)]
    trust_problem: Option<SignatureTrustProblem>,
    #[serde(default)]
    trusted_through: Option<SignatureTrustSource>,
    #[serde(default)]
    trust_gaps: Vec<SignatureTrustSourceGap>,
    #[serde(default)]
    path: Value,
    validation_time: Value,
    revocation: SignatureRevocationStatus,
    #[serde(default)]
    revocation_answered: bool,
    #[serde(default)]
    revocation_reason: Option<String>,
    #[serde(default)]
    authority_name: Option<String>,
    #[serde(default)]
    qualification: Option<SignatureTimestampQualification>,
    summary: SignatureSummary,
    #[serde(default)]
    stamped_at: Option<String>,
    #[serde(default)]
    authority_certificate: Value,
}

impl SignatureTimestampVerdict {
    fn from_json(value: &Value) -> Result<Option<Self>, Error> {
        if value.is_null() {
            return Ok(None);
        }
        let j: SignatureTimestampVerdictJson = decode("a timestamp verdict", value)?;
        let authority_certificate = match &j.authority_certificate {
            Value::Null => None,
            other => Some(
                Bytes::from_json(other)
                    .ok_or_else(|| invalid_state("an authority certificate", other))?
                    .0,
            ),
        };
        Ok(Some(SignatureTimestampVerdict {
            cryptography: j.cryptography,
            trust: j.trust,
            trust_reason: j.trust_reason,
            trust_problem: j.trust_problem,
            trusted_through: j.trusted_through,
            trust_gaps: j.trust_gaps,
            path: path_from_json(&j.path)?,
            validation_time: SignatureValidationTime::from_json(&j.validation_time)?,
            revocation: j.revocation,
            revocation_answered: j.revocation_answered,
            revocation_reason: j.revocation_reason,
            authority_name: j.authority_name,
            qualification: j.qualification,
            summary: j.summary,
            stamped_at: j.stamped_at,
            authority_certificate,
        }))
    }
}

/// Why a long-term verdict is not enabled for one certificate.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, uniffi::Enum)]
#[serde(rename_all = "kebab-case")]
pub enum SignatureLongTermGapReason {
    /// No timestamp you trust covers it, so no time is proven to judge it at.
    NoTimestamp,
    /// The certificate doesn't lead to one you trust.
    Untrusted,
    /// The file holds no answer that says the certificate was good at that time.
    NoAnswer,
    /// An answer in the file says the certificate was withdrawn by then.
    Revoked,
}

/// One thing the file lacks (`LongTermGap`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct SignatureLongTermGap {
    /// The certificate's subject, when the gap is about one.
    #[serde(default)]
    pub certificate: Option<String>,
    /// Why.
    pub reason: SignatureLongTermGapReason,
}

/// Whether the file holds everything a reader needs to check the signature
/// with no network ("LTV enabled"), judged at a time a timestamp proves
/// (`LongTermVerdict`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct SignatureLongTermVerdict {
    /// `true` when the file alone lets a reader check the signature: a trusted timestamp covers it,
    /// the signer was trusted then, and the file says every certificate was good.
    pub enabled: bool,
    /// The time the signature is proven to have existed by, ISO 8601: the earliest trusted
    /// timestamp over it. Absent when none covers it.
    #[serde(default)]
    pub proven_at: Option<String>,
    /// When the file's own proof runs out, ISO 8601: the day the certificate of the last trusted
    /// timestamp over it expires. The signature doesn't become invalid then. Absent when `enabled`
    /// is `false`.
    #[serde(default)]
    pub expires_at: Option<String>,
    /// The last trusted document timestamp added after the signature, ISO 8601. Absent when none
    /// covers it.
    #[serde(default)]
    pub document_timestamped_at: Option<String>,
    /// What stands in the way, one entry per certificate. Empty when `enabled` is `true`.
    pub missing: Vec<SignatureLongTermGap>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SignatureVerdictJson {
    signature: Value,
    integrity: SignatureIntegrity,
    cryptography: SignatureCryptography,
    trust: SignatureTrustStatus,
    #[serde(default)]
    trust_reason: Option<String>,
    #[serde(default)]
    trust_problem: Option<SignatureTrustProblem>,
    #[serde(default)]
    trusted_through: Option<SignatureTrustSource>,
    #[serde(default)]
    trust_gaps: Vec<SignatureTrustSourceGap>,
    #[serde(default)]
    path: Value,
    #[serde(default)]
    signer_name: Option<String>,
    validation_time: Value,
    modifications: SignatureModifications,
    summary: SignatureSummary,
    /// Absent reads as `summary`: only the loaded file was judged.
    #[serde(default)]
    persisted_summary: Option<SignatureSummary>,
    #[serde(default)]
    invalidation_predicted: bool,
    /// Absent reads as `summary`, as `persisted_summary` does.
    #[serde(default)]
    shown_summary: Option<SignatureSummary>,
    revocation: SignatureRevocationStatus,
    #[serde(default)]
    revocation_answered: bool,
    #[serde(default)]
    revocation_reason: Option<String>,
    #[serde(default)]
    timestamp: Value,
    long_term: SignatureLongTermVerdict,
    #[serde(default)]
    qualification: Option<SignatureQualification>,
    /// The parsed CMS, `null` when it can't be read.
    #[serde(default)]
    cms: Value,
}

/// `cms.claimedAttributes`: none for a CMS that can't be read.
fn claimed_from_json(cms: &Value) -> Result<Vec<SignatureClaimedAttribute>, Error> {
    let claims = cms.get("claimedAttributes").and_then(Value::as_array);
    claims
        .into_iter()
        .flatten()
        .map(|claim| {
            let unread = || invalid_state("a claimed attribute", claim);
            let values = claim.get("values").and_then(Value::as_array).ok_or_else(unread)?;
            Ok(SignatureClaimedAttribute {
                oid: claim.get("oid").and_then(Value::as_str).ok_or_else(unread)?.into(),
                values: values
                    .iter()
                    .map(|value| Bytes::from_json(value).map(|b| b.0).ok_or_else(unread))
                    .collect::<Result<_, _>>()?,
            })
        })
        .collect()
}

impl SignatureVerdict {
    pub(crate) fn from_json(value: &Value) -> Result<Self, Error> {
        let j: SignatureVerdictJson = decode("a signature verdict", value)?;
        Ok(SignatureVerdict {
            signature: SignatureInfo::from_json(&j.signature)?,
            integrity: j.integrity,
            cryptography: j.cryptography,
            trust: j.trust,
            trust_reason: j.trust_reason,
            trust_problem: j.trust_problem,
            trusted_through: j.trusted_through,
            trust_gaps: j.trust_gaps,
            path: path_from_json(&j.path)?,
            signer_name: j.signer_name,
            validation_time: SignatureValidationTime::from_json(&j.validation_time)?,
            modifications: j.modifications,
            summary: j.summary,
            persisted_summary: j.persisted_summary.unwrap_or(j.summary),
            invalidation_predicted: j.invalidation_predicted,
            shown_summary: j.shown_summary.unwrap_or(j.summary),
            revocation: j.revocation,
            revocation_answered: j.revocation_answered,
            revocation_reason: j.revocation_reason,
            timestamp: SignatureTimestampVerdict::from_json(&j.timestamp)?,
            long_term: j.long_term,
            qualification: j.qualification,
            claimed_attributes: claimed_from_json(&j.cms)?,
            claimed_attributes_problem: match j.cms.get("claimedAttributesProblem") {
                None | Some(Value::Null) => None,
                Some(problem) => Some(decode("a claims problem", problem)?),
            },
        })
    }

    pub(crate) fn list_from_json(value: &Value) -> Result<Vec<Self>, Error> {
        value
            .as_array()
            .ok_or_else(|| invalid_state("a verdict list", value))?
            .iter()
            .map(Self::from_json)
            .collect()
    }
}

/// When `validate` judges the chains: upstream's `ValidationTime |
/// 'earliest-timestamp'`.
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum SignatureRequestedTime {
    /// Each signature at the earliest trusted timestamp over what it
    /// signed, and now when there is none. The default.
    EarliestTimestamp,
    /// Every certificate as of now.
    Now,
    /// An RFC 3161 token's time, as an ISO 8601 string.
    Timestamp {
        /// The time to judge at.
        gen_time: String,
    },
}

impl From<SignatureRequestedTime> for epdf_signature_core::Requested {
    fn from(t: SignatureRequestedTime) -> Self {
        match t {
            SignatureRequestedTime::EarliestTimestamp => epdf_signature_core::Requested::Earliest,
            SignatureRequestedTime::Now => {
                epdf_signature_core::Requested::At(SignatureValidationTime::Now.into())
            }
            SignatureRequestedTime::Timestamp { gen_time } => epdf_signature_core::Requested::At(
                SignatureValidationTime::Timestamp { gen_time }.into(),
            ),
        }
    }
}

/// `validate`'s options. Every member optional.
#[derive(Clone, Debug, Default, PartialEq, uniffi::Record)]
pub struct SignatureValidateRequest {
    /// `None` is `EarliestTimestamp`.
    #[uniffi(default = None)]
    pub validation_time: Option<SignatureRequestedTime>,
    /// `None` is the working copy, the plugin's default.
    #[uniffi(default = None)]
    pub until: Option<SignatureModificationsBasis>,
}

impl SignatureValidateRequest {
    /// `SignatureValidateOptions`, with the call's signal.
    pub(crate) fn into_core(
        self,
        signal: Option<epdf_kernel::signal::AbortSignal>,
    ) -> crate::SignatureValidateOptions {
        crate::SignatureValidateOptions {
            validation_time: self.validation_time.map(Into::into),
            until: self.until.map(|u| u.as_str().to_string()),
            signal,
        }
    }
}

/// What one finding says about a change.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, uniffi::Enum)]
#[serde(rename_all = "lowercase")]
pub enum SignatureFindingVerdict {
    /// The change is allowed.
    Permitted,
    /// The change is forbidden.
    Forbidden,
    /// The evidence wasn't enough to judge it.
    Incomplete,
}

/// The finding that decided an analysis.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct SignatureChangeFinding {
    /// The rule that judged the change.
    pub rule: String,
    /// What the rule decided.
    pub verdict: SignatureFindingVerdict,
    /// The object the change is in. 0 is the trailer.
    pub object_number: u32,
    /// More about the finding. Absent when there's nothing more.
    #[serde(default)]
    pub detail: Option<String>,
}

/// What changed after a signature: the engine's `ChangeAnalysis`, the
/// parts a UI reads.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct SignatureChangeAnalysis {
    /// The judgement.
    pub verdict: SignatureModificationsVerdict,
    /// The finding that decided a forbidden or indeterminate verdict, or the most notable allowed
    /// one. Absent when there's no finding.
    pub primary: Option<SignatureChangeFinding>,
    /// Which bytes were judged.
    pub basis: SignatureModificationsBasis,
    /// Revisions after the signed one.
    pub later_revisions: u32,
    /// Objects rewritten after the signature that hold the signed value
    /// again.
    pub undone_object_numbers: Vec<u32>,
}

impl SignatureChangeAnalysis {
    pub(crate) fn from_json(value: &Value) -> Result<Self, Error> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Current {
            #[serde(default)]
            primary: Option<SignatureChangeFinding>,
        }
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Basis {
            source: SignatureModificationsBasis,
        }
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Later {
            revision_count: u32,
            undone_object_numbers: Vec<u32>,
        }
        #[derive(Deserialize)]
        struct Json {
            verdict: SignatureModificationsVerdict,
            current: Current,
            basis: Basis,
            later: Later,
        }
        let j: Json = decode("a change analysis", value)?;
        Ok(SignatureChangeAnalysis {
            verdict: j.verdict,
            primary: j.current.primary,
            basis: j.basis.source,
            later_revisions: j.later.revision_count,
            undone_object_numbers: j.later.undone_object_numbers,
        })
    }
}

// ── marks and completions ────────────────────────────────────────────────────

/// What goes into a signature field: a stamp-library asset, or artwork.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum SignatureMark {
    /// A stamp-library asset (needs the stamp plugin).
    Asset { asset_id: String },
    /// Artwork bytes: a PDF, PNG or JPEG.
    Source { bytes: Vec<u8> },
}

impl From<SignatureMark> for crate::Mark {
    fn from(m: SignatureMark) -> Self {
        match m {
            SignatureMark::Asset { asset_id } => crate::Mark::Asset { asset_id },
            SignatureMark::Source { bytes } => {
                crate::Mark::Source { source: Bytes(bytes).to_json() }
            }
        }
    }
}

impl TryFrom<&crate::Mark> for SignatureMark {
    type Error = Error;
    fn try_from(m: &crate::Mark) -> Result<Self, Error> {
        match m {
            crate::Mark::Asset { asset_id } => {
                Ok(SignatureMark::Asset { asset_id: asset_id.clone() })
            }
            crate::Mark::Source { source } => Bytes::from_json(source)
                .map(|b| SignatureMark::Source { bytes: b.0 })
                .ok_or_else(|| invalid_state("a mark's bytes", source)),
        }
    }
}

/// How a completion ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, uniffi::Enum)]
#[serde(rename_all = "kebab-case")]
pub enum SignatureCompletionStatus {
    /// The signing completed now.
    Completed,
    /// An idempotent replay with the same CMS.
    AlreadyCompleted,
}

/// The saved version the document is on.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct SignatureBaseVersion {
    /// The SHA-256 of the saved bytes, hex.
    pub sha256: String,
    /// Their size in bytes.
    pub size_bytes: u64,
}

/// What a signing candidate was built on.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct SignatureVersionRef {
    /// The SHA-256 of the saved bytes the candidate extends, hex.
    pub base_sha256: String,
    /// How many edits over those bytes it includes.
    pub edits_version: u64,
}

/// A completed signing.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct SignatureCompletion {
    /// Whether it completed now or was a replay.
    pub status: SignatureCompletionStatus,
    /// The signature now in the document.
    pub signature: SignatureInfo,
    /// The version the sealed bytes became.
    pub version: SignatureBaseVersion,
    /// What they were built on.
    pub previous: SignatureVersionRef,
    /// What the document's signatures allow from now on.
    pub protection: DocumentProtection,
    /// The validation data the `revocation` setting added right after the
    /// seal, or `None` when nothing was asked for (`SignFieldResult`).
    pub validation_info: Option<SignatureValidationInfoAdded>,
    /// Why adding it failed. The signature is sealed either way.
    pub validation_info_error: Option<SignatureFailure>,
}

impl SignatureCompletion {
    pub(crate) fn from_json(value: &Value) -> Result<Self, Error> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Json {
            status: SignatureCompletionStatus,
            signature: Value,
            version: SignatureBaseVersion,
            previous: SignatureVersionRef,
            protection: DocumentProtection,
            #[serde(default)]
            validation_info: Value,
            #[serde(default)]
            validation_info_error: Value,
        }
        let j: Json = decode("a signature completion", value)?;
        Ok(SignatureCompletion {
            status: j.status,
            signature: SignatureInfo::from_json(&j.signature)?,
            version: j.version,
            previous: j.previous,
            protection: j.protection,
            validation_info: match &j.validation_info {
                Value::Null => None,
                v => Some(SignatureValidationInfoAdded::from_json(v)?),
            },
            validation_info_error: SignatureFailure::from_json(&j.validation_info_error),
        })
    }
}

/// How many entries of each kind were stored.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct SignatureValidationInfoCounts {
    /// Certificates stored.
    pub certificates: u32,
    /// OCSP responses stored.
    pub ocsp_responses: u32,
    /// CRLs stored.
    pub crls: u32,
}

/// `ValidationInfoAdded`: what `add_validation_info` stored, and the
/// document timestamp that followed, if any.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct SignatureValidationInfoAdded {
    /// How many new entries of each kind it stored. An entry the file already held isn't stored
    /// again.
    pub added: SignatureValidationInfoCounts,
    /// The new document timestamp's field.
    pub document_timestamp: Option<FormFieldRef>,
}

impl SignatureValidationInfoAdded {
    pub(crate) fn from_json(value: &Value) -> Result<Self, Error> {
        let added = value.get("added").unwrap_or(&Value::Null);
        let document_timestamp = match value.get("documentTimestamp") {
            None | Some(Value::Null) => None,
            Some(v) if epdf_kernel::is_undefined(v) => None,
            Some(v) => Some(field_from_json(v)?),
        };
        Ok(SignatureValidationInfoAdded {
            added: decode("validation data counts", added)?,
            document_timestamp,
        })
    }
}

/// An error a result carries rather than throws, as `ViewerError::Kernel`
/// would carry it.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct SignatureFailure {
    /// The error's name.
    pub name: String,
    /// The error code, such as `operation-failed`. Absent when it has none.
    pub code: Option<String>,
    /// A message for logs, not for display.
    pub detail: String,
}

impl SignatureFailure {
    /// `None` for `null`, else the canonical `{"$error": ...}`.
    fn from_json(value: &Value) -> Option<Self> {
        if value.is_null() || epdf_kernel::is_undefined(value) {
            return None;
        }
        match epdf_ffi::ViewerError::from(Error::from_spec(value)) {
            epdf_ffi::ViewerError::Kernel { name, code, detail } => {
                Some(SignatureFailure { name, code, detail })
            }
            epdf_ffi::ViewerError::Closed => None,
        }
    }
}

// ── events ───────────────────────────────────────────────────────────────────

/// The plugin's nine change hooks, as one stream. Origins are dropped.
// A uniffi enum crosses by value; boxing the completion would change the
// Swift type for no gain on a value built once per event.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum SignatureEvent {
    /// A field was signed, whoever signed it.
    Signed {
        /// The field.
        field: FormFieldRef,
        /// What the signing did.
        result: SignatureCompletion,
    },
    /// A visual mark was drawn into a field.
    Filled {
        /// The field.
        field: FormFieldRef,
    },
    /// A field's visual mark was removed.
    Cleared {
        /// The field.
        field: FormFieldRef,
    },
    /// The signatures were checked.
    Validated {
        /// The verdicts, one per signature.
        verdicts: Vec<SignatureVerdict>,
        /// The whole document's verdict, made from `verdicts`. Absent for a document with
        /// nothing signed.
        document_verdict: Option<SignatureDocumentVerdict>,
    },
    /// What the signatures allow changed.
    ProtectionChanged {
        /// What they allow now.
        protection: DocumentProtection,
    },
    /// An unsaved edit just turned a held signature into one a save would
    /// invalidate. Once per edge.
    InvalidationPredicted {
        /// The field whose signature a save would break.
        field: FormFieldRef,
        /// Why.
        detail: String,
    },
    /// A field became the target for the next mark, or the target was cleared.
    TargetChanged {
        /// The target. Absent when it was cleared.
        field: Option<FormFieldRef>,
    },
    /// Mode `ask` (or a certification to offer): the app decides.
    SignRequested {
        /// The field the mark was dropped on.
        field: FormFieldRef,
        /// The mark.
        mark: SignatureMark,
    },
    /// A signed field was activated.
    InspectionRequested {
        /// The signed field.
        field: FormFieldRef,
    },
}

/// Receives the signature plugin's events for one document. Called on the viewer's thread: return
/// quickly.
#[uniffi::export(with_foreign)]
pub trait SignatureEventListener: Send + Sync {
    /// An event happened.
    fn on_event(&self, event: SignatureEvent);
    /// The stream ended: the document closed.
    fn on_end(&self);
}

/// Register the nine hooks, each decoding into one `SignatureEvent`.
pub(crate) fn register_hooks(
    c: &crate::SignatureCapability,
    listener: std::sync::Arc<dyn SignatureEventListener>,
) -> epdf_kernel::Unsubscribe {
    let l = listener.clone();
    let signed = c.on_signed(move |e| {
        l.on_event(SignatureEvent::Signed {
            field: field_from_json(&e.field)?,
            result: SignatureCompletion::from_json(&e.result)?,
        });
        Ok(())
    });
    let l = listener.clone();
    let filled = c.on_filled(move |e| {
        l.on_event(SignatureEvent::Filled { field: field_from_json(&e.field)? });
        Ok(())
    });
    let l = listener.clone();
    let cleared = c.on_cleared(move |e| {
        l.on_event(SignatureEvent::Cleared { field: field_from_json(&e.field)? });
        Ok(())
    });
    let l = listener.clone();
    let validated = c.on_validated(move |e| {
        l.on_event(SignatureEvent::Validated {
            verdicts: SignatureVerdict::list_from_json(&e.verdicts)?,
            document_verdict: SignatureDocumentVerdict::from_json(&e.document_verdict)?,
        });
        Ok(())
    });
    let l = listener.clone();
    let protection = c.on_protection_changed(move |e| {
        l.on_event(SignatureEvent::ProtectionChanged {
            protection: DocumentProtection::from_json(&e.protection)?,
        });
        Ok(())
    });
    let l = listener.clone();
    let invalidating = c.on_invalidation_predicted(move |e| {
        l.on_event(SignatureEvent::InvalidationPredicted {
            field: field_from_json(&e.field)?,
            detail: e.detail.clone(),
        });
        Ok(())
    });
    let l = listener.clone();
    let target = c.on_target_changed(move |e| {
        let field = if e.field.is_null() { None } else { Some(field_from_json(&e.field)?) };
        l.on_event(SignatureEvent::TargetChanged { field });
        Ok(())
    });
    let l = listener.clone();
    let requested = c.on_sign_requested(move |e| {
        l.on_event(SignatureEvent::SignRequested {
            field: field_from_json(&e.field)?,
            mark: SignatureMark::try_from(&e.mark)?,
        });
        Ok(())
    });
    let l = listener;
    let inspection = c.on_inspection_requested(move |e| {
        l.on_event(SignatureEvent::InspectionRequested { field: field_from_json(&e.field)? });
        Ok(())
    });
    let offs = [
        signed,
        filled,
        cleared,
        validated,
        protection,
        invalidating,
        target,
        requested,
        inspection,
    ];
    epdf_kernel::Unsubscribe::new(move || offs.iter().for_each(epdf_kernel::Unsubscribe::call))
}

// ── signing inputs ───────────────────────────────────────────────────────────

/// What the signature dictionary says about the signer
/// (`SignatureSignerInput`, the input's `signer`). Every member optional;
/// the certificate's common name is the default `name`.
#[derive(Clone, Debug, Default, PartialEq, Eq, uniffi::Record)]
pub struct SignatureSignerInput {
    /// The signer's name. When absent, it uses the certificate's common name.
    #[uniffi(default = None)]
    pub name: Option<String>,
    /// Why they sign. Absent when there's none.
    #[uniffi(default = None)]
    pub reason: Option<String>,
    /// Where they sign. Absent when there's none.
    #[uniffi(default = None)]
    pub location: Option<String>,
    /// How to reach them. Absent when there's none.
    #[uniffi(default = None)]
    pub contact_info: Option<String>,
}

impl SignatureSignerInput {
    /// The members that are set, in the engine's spelling.
    pub(crate) fn to_json(&self) -> Value {
        let mut out = serde_json::Map::new();
        for (key, value) in [
            ("name", &self.name),
            ("reason", &self.reason),
            ("location", &self.location),
            ("contactInfo", &self.contact_info),
        ] {
            if let Some(value) = value {
                out.insert(key.into(), json!(value));
            }
        }
        Value::Object(out)
    }
}

/// `sign`'s input.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct SignatureSignInput {
    /// The signature field to sign. `None` makes a field that shows nowhere, for a signature of
    /// the document itself: it needs `doc.sign`, and takes no `mark`. The result's
    /// `signature.field` names it.
    #[uniffi(default = None)]
    pub field: Option<FormFieldRef>,
    /// The artwork drawn into the field; `None` signs with no appearance.
    #[uniffi(default = None)]
    pub mark: Option<SignatureMark>,
    /// What the signature says about the signer. When absent, it takes the defaults.
    #[uniffi(default = None)]
    pub signer: Option<SignatureSignerInput>,
    /// The DocMDP permission (1, 2 or 3) to certify with. Needs
    /// `allow_certify` and `doc.sign.certify`, and no earlier signature.
    #[uniffi(default = None)]
    pub certify: Option<u8>,
    /// A FieldMDP for this signature, mirrored as the field's `/Lock`.
    #[uniffi(default = None)]
    pub lock: Option<SignatureFieldLock>,
    /// This call's timestamp authority. `None` is the setting.
    #[uniffi(default = None)]
    pub timestamp_authority: Option<SignatureCallAuthority>,
    /// The room the file reserves for the signature, in bytes, from 256 to
    /// 4 MiB. `None` works it out from the key and the authority, as
    /// upstream's `contentsSizeBytes` left out does. A room the key's
    /// signature can't fit is refused before the key signs.
    #[uniffi(default = None)]
    pub contents_size_bytes: Option<u32>,
}

/// A call's timestamp authority, over the `timestampAuthority` setting.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum SignatureCallAuthority {
    /// No timestamp on this one.
    Without,
    /// This authority, through the host's transport.
    Http { authority: super::transport::SignatureTimestampAuthority },
}

impl SignatureCallAuthority {
    /// `Some(None)` for none on this call.
    pub(crate) fn into_core(
        self,
        transport: &std::rc::Rc<dyn epdf_signature_core::transport::HttpTransport>,
    ) -> Option<epdf_signature_core::CmsSigner> {
        match self {
            SignatureCallAuthority::Without => None,
            SignatureCallAuthority::Http { authority } => Some(authority.signer(transport.clone())),
        }
    }
}

impl SignatureSignInput {
    /// `SignFieldInput`, with a per-call key and the call's authority.
    pub(crate) fn into_core(
        self,
        key: Option<crate::SigningKey>,
        timestamp_authority: Option<Option<epdf_signature_core::CmsSigner>>,
    ) -> crate::SignFieldInput {
        crate::SignFieldInput {
            field: self.field.as_ref().map_or_else(epdf_kernel::undefined, field_json),
            mark: self.mark.map(Into::into),
            signing_key: key,
            signer: self.signer.map(|s| s.to_json()),
            appearance: None,
            certify: self.certify.map(|p| json!({ "permission": p })),
            lock: self.lock.map(|l| l.to_json()),
            timestamp_authority,
            contents_size_bytes: self.contents_size_bytes.map(|n| json!(n)),
        }
    }
}

/// `prepare_signature`'s input: `sign`'s, plus the CMS profile and digest
/// the external signer will use.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct SignaturePrepareInput {
    /// The signature field to sign. `None` makes a field that shows nowhere, as
    /// `SignatureSignInput.field` does. `SignaturePrepared.field` names it.
    #[uniffi(default = None)]
    pub field: Option<FormFieldRef>,
    /// The artwork drawn into the field. When absent, it signs with no appearance.
    #[uniffi(default = None)]
    pub mark: Option<SignatureMark>,
    /// What the signature says about the signer. When absent, it takes the defaults.
    #[uniffi(default = None)]
    pub signer: Option<SignatureSignerInput>,
    /// The DocMDP permission (1, 2 or 3) to certify with. When absent, it doesn't certify.
    #[uniffi(default = None)]
    pub certify: Option<u8>,
    /// A FieldMDP lock for this signature, mirrored as the field's `/Lock`. Absent when there's
    /// none.
    #[uniffi(default = None)]
    pub lock: Option<SignatureFieldLock>,
    /// `adbe.pkcs7.detached` or `ETSI.CAdES.detached` (the default).
    #[uniffi(default = None)]
    pub sub_filter: Option<String>,
    /// The digest the external signer uses. When absent, it lets the engine choose.
    #[uniffi(default = None)]
    pub digest: Option<super::ports::SignatureDigest>,
    /// The authority `complete_signature` will timestamp with; `prepare`
    /// reserves room for its token. `None` is the setting.
    #[uniffi(default = None)]
    pub timestamp_authority: Option<SignatureCallAuthority>,
    /// The room the file reserves for the signature, in bytes, from 256 to
    /// 4 MiB. `None` is the engine's 8192, or 16384 with a timestamp
    /// authority, as upstream's `contentsSizeBytes` left out is.
    #[uniffi(default = None)]
    pub contents_size_bytes: Option<u32>,
}

impl SignaturePrepareInput {
    pub(crate) fn into_core(
        self,
        timestamp_authority: Option<Option<epdf_signature_core::CmsSigner>>,
    ) -> crate::PrepareSignatureInput {
        crate::PrepareSignatureInput {
            field: self.field.as_ref().map_or_else(epdf_kernel::undefined, field_json),
            mark: self.mark.map(Into::into),
            appearance: None,
            signer: self.signer.map(|s| s.to_json()),
            certify: self.certify.map(|p| json!({ "permission": p })),
            lock: self.lock.map(|l| l.to_json()),
            sub_filter: self.sub_filter.map(Value::String),
            digest: self.digest.map(|d| json!(d.name())),
            timestamp_authority,
            contents_size_bytes: self.contents_size_bytes.map(|n| json!(n)),
        }
    }
}

/// What `finish` locks over the signer's part (`lock: FieldLockSpec |
/// null`). Left out of [`SignatureFinishOptions`], it is the signer's part.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum SignatureFinishLock {
    /// `null`: no lock of `finish`'s own; the signing locks what `sign`
    /// locks by itself.
    Without,
    /// This lock.
    Fields { lock: SignatureFieldLock },
}

/// `finish`'s input (`SignatureFinishOptions`): which field to sign, and
/// what `sign` takes about the signature. Everything can be left out.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct SignatureFinishOptions {
    /// The signature field to sign; `None` is the first one in document
    /// order that you may sign and haven't signed.
    #[uniffi(default = None)]
    pub field: Option<FormFieldRef>,
    /// What the signature says about the signer. When absent, it takes the defaults.
    #[uniffi(default = None)]
    pub signer: Option<SignatureSignerInput>,
    /// The DocMDP permission (1, 2 or 3) to certify with.
    #[uniffi(default = None)]
    pub certify: Option<u8>,
    /// `None` locks the signer's part.
    #[uniffi(default = None)]
    pub lock: Option<SignatureFinishLock>,
    /// This call's timestamp authority. `None` is the setting.
    #[uniffi(default = None)]
    pub timestamp_authority: Option<SignatureCallAuthority>,
    /// The room the file reserves for the signature, in bytes, from 256 to
    /// 4 MiB. `None` works it out from the key and the authority, as
    /// upstream's `contentsSizeBytes` left out does. A room the key's
    /// signature can't fit is refused before the key signs.
    #[uniffi(default = None)]
    pub contents_size_bytes: Option<u32>,
}

impl SignatureFinishOptions {
    /// The plugin's `SignatureFinishOptions`, with a per-call key and the
    /// call's authority. `signal` is left for `finish` to set.
    pub(crate) fn into_core(
        self,
        key: Option<crate::SigningKey>,
        timestamp_authority: Option<Option<epdf_signature_core::CmsSigner>>,
    ) -> crate::SignatureFinishOptions {
        crate::SignatureFinishOptions {
            field: self.field.as_ref().map(field_json),
            signing_key: key,
            timestamp_authority,
            signer: self.signer.map(|s| s.to_json()),
            certify: self.certify.map(|p| json!({ "permission": p })),
            lock: self.lock.map(|lock| match lock {
                SignatureFinishLock::Without => None,
                SignatureFinishLock::Fields { lock } => Some(lock.to_json()),
            }),
            contents_size_bytes: self.contents_size_bytes.map(|n| json!(n)),
            signal: None,
        }
    }
}

/// What `finish` resolves (`SignatureFinishResult`). The signed case
/// carries a whole completion, as `SignaturePlaceResult` does; uniffi takes
/// no `Box` here.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum SignatureFinishResult {
    /// The field it signed, and everything `sign` resolves.
    Signed { field: FormFieldRef, result: SignatureCompletion },
    /// Nothing was signed. `missing` and `invalid` are what the form's
    /// `validate_values` lists; `missing` also holds the signature field
    /// while no mark is drawn in it, required or not.
    Incomplete {
        /// The fields still to fill, and the signature field while no mark is drawn in it.
        missing: Vec<epdf_plugin_form::ffi::FormField>,
        /// The values that fail validation.
        invalid: Vec<epdf_plugin_form::ffi::FormInvalidValue>,
    },
}

impl SignatureFinishResult {
    pub(crate) fn from_json(value: &Value) -> Result<Self, Error> {
        use epdf_plugin_form::ffi::{FormField, FormInvalidValue};
        let list =
            |key: &str| value.get(key).and_then(Value::as_array).map_or(&[][..], Vec::as_slice);
        match value.get("status").and_then(Value::as_str) {
            Some("signed") => Ok(SignatureFinishResult::Signed {
                field: field_from_json(value.get("field").unwrap_or(&Value::Null))?,
                result: SignatureCompletion::from_json(
                    value.get("result").unwrap_or(&Value::Null),
                )?,
            }),
            Some("incomplete") => Ok(SignatureFinishResult::Incomplete {
                missing: list("missing")
                    .iter()
                    .map(FormField::from_json)
                    .collect::<Result<_, _>>()?,
                invalid: list("invalid")
                    .iter()
                    .map(|entry| {
                        Ok(FormInvalidValue {
                            field: FormField::from_json(
                                entry.get("field").unwrap_or(&Value::Null),
                            )?,
                            message: entry
                                .get("message")
                                .and_then(Value::as_str)
                                .map(str::to_string),
                        })
                    })
                    .collect::<Result<_, Error>>()?,
            }),
            _ => Err(invalid_state("a finish result", value)),
        }
    }
}

/// Phase one of an external signing: the digest to sign elsewhere.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct SignaturePrepared {
    /// The signing's identifier, as `completeSignature` takes it.
    pub signing_id: String,
    /// The digest to sign.
    pub digest: Vec<u8>,
    /// `sha256`, `sha384` or `sha512`.
    pub algorithm: String,
    /// The four offsets of the signed byte ranges, `[a, b, c, d]`.
    pub byte_range: Vec<u64>,
    /// The room reserved for the CMS, in bytes.
    pub contents_size_bytes: u64,
    /// The `/SubFilter` the CMS must use.
    pub sub_filter: String,
    /// What `complete_signature` must present.
    pub expected_version: SignatureVersionRef,
    /// When the prepared signing is discarded, ISO 8601. Absent when it doesn't expire.
    pub expires_at: Option<String>,
    /// The field made for a signing prepared with no `field`. Absent when you named one.
    pub field: Option<FormFieldRef>,
}

impl SignaturePrepared {
    pub(crate) fn from_json(value: &Value) -> Result<Self, Error> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Json {
            signing_id: String,
            digest: Value,
            algorithm: String,
            byte_range: Vec<u64>,
            contents_size_bytes: u64,
            sub_filter: String,
            expected_version: SignatureVersionRef,
            #[serde(default)]
            expires_at: Option<String>,
            #[serde(default)]
            field: Option<Value>,
        }
        let j: Json = decode("a prepared signing", value)?;
        Ok(SignaturePrepared {
            signing_id: j.signing_id,
            digest: Bytes::from_json(&j.digest)
                .map(|b| b.0)
                .ok_or_else(|| invalid_state("a digest", &j.digest))?,
            algorithm: j.algorithm,
            byte_range: j.byte_range,
            contents_size_bytes: j.contents_size_bytes,
            sub_filter: j.sub_filter,
            expected_version: j.expected_version,
            expires_at: j.expires_at,
            field: j.field.as_ref().map(field_from_json).transpose()?,
        })
    }
}

/// Where `place_mark` puts a mark.
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum SignaturePlaceTarget {
    /// Into a signature field, by `mode`.
    Field { field: FormFieldRef },
    /// Freely on a page, as a stamp. `at` is the centre, in page space.
    Free { page: PageRef, at: epdf_ffi::Point, target_width: Option<f64>, rotation: Option<f64> },
}

impl TryFrom<SignaturePlaceTarget> for crate::PlaceTarget {
    type Error = Error;
    fn try_from(t: SignaturePlaceTarget) -> Result<Self, Error> {
        match t {
            SignaturePlaceTarget::Field { field } => {
                Ok(crate::PlaceTarget::Field(field_json(&field)))
            }
            SignaturePlaceTarget::Free { page, at, target_width, rotation } => {
                // A `StampPlacement`: the page, the centre, and the width
                // and rotation when given.
                let mut placement = json!({
                    "page": { "kind": "objectNumber", "objectNumber": page.page_object_number },
                    "center": { "x": at.x, "y": at.y },
                });
                if let Some(width) = target_width {
                    placement["targetWidth"] = json!(width);
                }
                if let Some(rotation) = rotation {
                    placement["rotation"] = json!(rotation);
                }
                Ok(crate::PlaceTarget::Free(placement))
            }
        }
    }
}

/// What `place_mark` did.
// A uniffi enum crosses by value; boxing the completion would change the
// Swift type for no gain on a value built once per event.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum SignaturePlaceResult {
    /// The field was signed.
    Signed {
        /// The field.
        field: FormFieldRef,
        /// What the signing did.
        result: SignatureCompletion,
    },
    /// The mark was drawn into the field without sealing it.
    Filled {
        /// The field.
        field: FormFieldRef,
    },
    /// `SignRequested` fired: the app decides.
    Requested {
        /// The field.
        field: FormFieldRef,
    },
    /// A free placement became this stamp annotation.
    Placed {
        /// The new stamp annotation.
        annotation: AnnotationRef,
    },
}

impl TryFrom<crate::PlaceMarkResult> for SignaturePlaceResult {
    type Error = Error;
    fn try_from(r: crate::PlaceMarkResult) -> Result<Self, Error> {
        Ok(match r {
            crate::PlaceMarkResult::Signed { field, result } => SignaturePlaceResult::Signed {
                field: field_from_json(&field)?,
                result: SignatureCompletion::from_json(&result)?,
            },
            crate::PlaceMarkResult::Filled { field } => {
                SignaturePlaceResult::Filled { field: field_from_json(&field)? }
            }
            crate::PlaceMarkResult::Requested { field } => {
                SignaturePlaceResult::Requested { field: field_from_json(&field)? }
            }
            crate::PlaceMarkResult::Placed { annotation } => SignaturePlaceResult::Placed {
                annotation: annotation_from_json(&annotation)?
                    .ok_or_else(|| invalid_state("a placed annotation", &annotation))?,
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `finish`'s `incomplete` answer decodes its fields and refused
    /// values; an unknown status is `invalid-state`; the options are
    /// written as the plugin reads them, `Without` as no lock of its own.
    #[test]
    fn a_finish_answer_and_its_options_cross_as_the_plugin_has_them() {
        let row = |name: &str, kind: &str| {
            json!({
                "ref": { "kind": "objectNumber", "objectNumber": 7 }, "name": name,
                "kind": kind, "origin": "acroform", "readOnly": false, "required": true,
                "noExport": false, "value": "",
            })
        };
        let answer = json!({
            "status": "incomplete",
            "missing": [row("Sig1", "signature")],
            "invalid": [{ "field": row("email", "text"), "message": null }],
        });
        match SignatureFinishResult::from_json(&answer).unwrap() {
            SignatureFinishResult::Incomplete { missing, invalid } => {
                assert_eq!(missing.len(), 1);
                assert_eq!(missing[0].name, "Sig1");
                assert_eq!(invalid.len(), 1);
                assert_eq!(invalid[0].field.name, "email");
                assert_eq!(invalid[0].message, None);
            }
            other => panic!("{other:?}"),
        }
        let error = SignatureFinishResult::from_json(&json!({ "status": "done" })).unwrap_err();
        assert_eq!(error.name, "InvalidState");

        let field = FormFieldRef::Fqn { name: "Sig1".into() };
        let core = SignatureFinishOptions {
            field: Some(field),
            signer: None,
            certify: Some(2),
            lock: Some(SignatureFinishLock::Without),
            timestamp_authority: None,
            contents_size_bytes: Some(32768),
        }
        .into_core(None, None);
        assert_eq!(core.field, Some(json!({ "kind": "fqn", "name": "Sig1" })));
        assert_eq!(core.certify, Some(json!({ "permission": 2 })));
        assert_eq!(core.lock, Some(None));
        assert!(core.signing_key.is_none() && core.timestamp_authority.is_none());
        assert_eq!(core.contents_size_bytes, Some(json!(32768)));
        let left_out = SignatureFinishOptions {
            field: None,
            signer: None,
            certify: None,
            lock: None,
            timestamp_authority: None,
            contents_size_bytes: None,
        }
        .into_core(None, None);
        assert_eq!(left_out.lock, None);
        assert_eq!(left_out.contents_size_bytes, None);
        assert_eq!(left_out.field, None);
    }

    /// Read in place, a record decodes as a copy of it did: the same value,
    /// and the same refusal word for word.
    #[test]
    fn decoding_in_place_accepts_and_refuses_as_a_copy_did() {
        let protection = json!({
            "enforced": null, "judged": null, "certification": null,
            "fieldLocks": [], "policyVersion": 1, "extra": [1, 2],
        });
        let with = |key: &str, member: Value| {
            let mut value = protection.clone();
            value[key] = member;
            value
        };
        let mut without = protection.clone();
        without.as_object_mut().unwrap().shift_remove("fieldLocks");
        let values = [
            protection.clone(),
            with("policyVersion", json!(-1)),
            with("policyVersion", json!(1.5)),
            with("policyVersion", json!("1")),
            with("enforced", json!("bogus")),
            with("fieldLocks", json!({})),
            without,
            json!([]),
            Value::Null,
        ];
        for value in &values {
            let in_place = decode::<DocumentProtection>("a document protection", value);
            let copied = serde_json::from_value::<DocumentProtection>(value.clone())
                .map_err(|e| invalid_state("a document protection", e));
            assert_eq!(format!("{in_place:?}"), format!("{copied:?}"), "{value}");
        }
        assert!(DocumentProtection::from_json(&protection).is_ok());
    }

    #[test]
    fn validation_info_and_its_error_decode() {
        let added = SignatureValidationInfoAdded::from_json(&json!({
            "added": { "certificates": 2, "ocspResponses": 1, "crls": 0 },
            "documentTimestamp": { "kind": "objectNumber", "objectNumber": 31 }
        }))
        .unwrap();
        assert_eq!(
            added.added,
            SignatureValidationInfoCounts { certificates: 2, ocsp_responses: 1, crls: 0 }
        );
        assert_eq!(
            added.document_timestamp,
            Some(FormFieldRef::ObjectNumber { field_object_number: 31 })
        );
        let none = SignatureValidationInfoAdded::from_json(&json!({
            "added": { "certificates": 0, "ocspResponses": 0, "crls": 0 },
            "documentTimestamp": null
        }))
        .unwrap();
        assert_eq!(none.document_timestamp, None);
        let failure = SignatureFailure::from_json(&json!({ "$error": {
            "name": "PluginError", "message": "no answer", "code": "network-error"
        } }))
        .unwrap();
        assert_eq!(failure.name, "PluginError");
        assert_eq!(failure.detail, "no answer");
        assert_eq!(SignatureFailure::from_json(&Value::Null), None);
    }

    #[test]
    fn a_requested_time_names_the_earliest_timestamp() {
        assert_eq!(
            epdf_signature_core::Requested::from(SignatureRequestedTime::EarliestTimestamp),
            epdf_signature_core::Requested::Earliest
        );
        assert_eq!(
            epdf_signature_core::Requested::from(SignatureRequestedTime::Timestamp {
                gen_time: "2026-01-01T00:00:00Z".into()
            }),
            epdf_signature_core::Requested::At(epdf_signature_core::ValidationTime::Timestamp {
                stamped_at: "2026-01-01T00:00:00Z".into()
            })
        );
    }

    #[test]
    fn a_timestamp_verdict_decodes() {
        let verdict = SignatureTimestampVerdict::from_json(&json!({
            "cryptography": "valid", "trust": "trusted", "trustReason": null,
            "validationTime": { "kind": "now" }, "revocation": "good", "revocationReason": null,
            "authorityName": "TSA", "summary": "valid", "stampedAt": "2026-01-15T00:00:00.250Z",
            "authorityCertificate": { "$bytes": "MAA=" }
        }))
        .unwrap()
        .unwrap();
        assert_eq!(verdict.revocation, SignatureRevocationStatus::Good);
        assert_eq!(verdict.authority_certificate, Some(vec![0x30, 0]));
        assert_eq!(verdict.summary, SignatureSummary::Valid);
        assert_eq!(SignatureTimestampVerdict::from_json(&Value::Null).unwrap(), None);
    }

    /// A verdict as the core writes it, for signature field `n` sealing
    /// revision `revision`, with `summary` for the working copy and
    /// `persisted` for the loaded file.
    fn verdict_json(n: u32, revision: u32, summary: &str, persisted: &str) -> Value {
        json!({
            "signature": {
                "index": n, "field": { "kind": "objectNumber", "objectNumber": n },
                "fieldName": format!("Sig{n}"), "widget": null, "signed": true,
                "kind": "signature", "filter": "Adobe.PPKLite",
                "subFilter": "ETSI.CAdES.detached", "byteRange": [0, 100, 200, 50],
                "contentsSizeBytes": 8192, "coverage": "whole-revision",
                "revisionIndex": revision,
                "signer": { "name": "Ana", "reason": null, "location": null,
                            "contactInfo": null, "signedAt": null },
                "docMdp": null, "catalogCertification": revision == 0, "fieldMdp": null,
                "lock": null, "seedValue": null
            },
            "integrity": "valid", "cryptography": "valid", "trust": "trusted",
            "trustProblem": null,
            "trustedThrough": { "kind": "app", "name": "The app" },
            "trustGaps": [],
            "path": [{ "$bytes": "MAA=" }, { "$bytes": "MAE=" }],
            "signerName": "Ana", "validationTime": { "kind": "now" },
            "revocation": "good", "revocationAnswered": true,
            "modifications": { "verdict": "unchanged", "basis": "working-copy" },
            "summary": summary, "persistedSummary": persisted,
            "invalidationPredicted": summary == "invalid" && persisted != "invalid",
            "shownSummary": epdf_signature_core::shown_summary_of(summary, persisted),
            "cms": null, "timestamp": null,
            "longTerm": { "enabled": false, "missing": [] },
            "qualification": null
        })
    }

    /// The core's document verdict decodes: the certification, the one a
    /// save would invalidate as `decided_by`, the last signed as
    /// `coverage.last`, and each member of a verdict the core writes.
    #[test]
    fn a_document_verdict_decodes_from_the_cores() {
        let first = verdict_json(12, 0, "valid", "valid");
        let breaks = verdict_json(14, 1, "invalid", "valid");
        let document =
            epdf_signature_core::document_verdict(&[first.clone(), breaks.clone()]).unwrap();
        let decoded = SignatureDocumentVerdict::from_json(&document).unwrap().unwrap();
        let first = SignatureVerdict::from_json(&first).unwrap();
        let breaks = SignatureVerdict::from_json(&breaks).unwrap();
        assert_eq!(decoded.summary, SignatureSummary::Invalid);
        assert_eq!(decoded.persisted_summary, SignatureSummary::Valid);
        assert_eq!(decoded.shown_summary, SignatureSummary::Valid);
        assert!(decoded.invalidation_predicted);
        assert_eq!(decoded.decided_by, breaks);
        assert_eq!(decoded.coverage.last, breaks);
        assert_eq!(decoded.certification, Some(first.clone()));
        assert_eq!(SignatureDocumentVerdict::from_json(&Value::Null).unwrap(), None);

        assert!(breaks.invalidation_predicted);
        assert_eq!(breaks.persisted_summary, SignatureSummary::Valid);
        assert_eq!(
            first.trusted_through,
            Some(SignatureTrustSource::App { name: "The app".into() })
        );
        assert_eq!(first.path, Some(vec![vec![0x30, 0], vec![0x30, 1]]));
        assert!(first.revocation_answered);
        assert_eq!(first.signer_name.as_deref(), Some("Ana"));
    }

    /// A verdict written before these members were added reads them as
    /// absent: both other summaries are `summary`, nothing is predicted.
    #[test]
    fn a_verdict_without_the_new_members_reads_them_as_absent() {
        let mut old = verdict_json(12, 0, "valid-untrusted", "valid-untrusted");
        let members = old.as_object_mut().unwrap();
        for key in [
            "trustProblem",
            "trustedThrough",
            "trustGaps",
            "path",
            "signerName",
            "persistedSummary",
            "invalidationPredicted",
            "shownSummary",
            "revocationAnswered",
            "qualification",
        ] {
            members.remove(key);
        }
        let verdict = SignatureVerdict::from_json(&old).unwrap();
        assert_eq!(verdict.persisted_summary, SignatureSummary::ValidUntrusted);
        assert_eq!(verdict.shown_summary, SignatureSummary::ValidUntrusted);
        assert!(!verdict.invalidation_predicted && !verdict.revocation_answered);
        assert_eq!((verdict.path, verdict.trusted_through), (None, None));
        assert!(verdict.trust_gaps.is_empty());
    }
}
