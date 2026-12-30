//! `packages/core/signature` in Rust: the cryptographic half of digital
//! signatures.
//!
//! - [`parse`]: a detached CMS SignedData with one signer, read as pkijs
//!   reads it, refusals and all.
//! - [`cms`]: verify its signature ([`cms::verify_cms_signature`]) and build
//!   one around a raw signature ([`cms::build_detached_cms`]).
//! - [`claims`]: what the holder of a key states inside a signature, written
//!   and read. A claim is the signer's word, and no verdict checks it.
//! - [`gate`]: the check between a signer's answer and `signatures.complete`,
//!   for a PDF signature's CMS or a document timestamp's RFC 3161 token.
//! - [`timestamp`]: an RFC 3161 token's TSTInfo, read and built.
//! - [`trust`]: certificate chains, validated as pkijs's chain engine does,
//!   with [`policy`] for its certificate-policy and name-constraint half and
//!   [`issuers`] for who issued whom, within fixed limits.
//! - [`anchors`]: whom an application trusts and for what; [`qualification`]:
//!   what the EU's trusted lists make of a certificate.
//! - [`sign`] and [`verdict`]: `sign()` and `validateSignatures()` over a
//!   document handle's `signatures` service; [`document_verdict`]: one
//!   verdict for the whole document, from those.
//! - [`signers`]: the signer ports over a host's WebCrypto.
//! - [`judgement`], [`long_term`] and [`revocation`]: revocation answers
//!   and long-term validation; [`collect`]: `addValidationInfo`.
//! - [`attach`], [`timestamp_http`] and [`transport`]: timestamping a
//!   signature, an authority over HTTP, and the host transport (D-1).
//! - [`holds_value`]: whether a form field holds a value, the rule a
//!   signing with no lock of its own locks by, from a field as a read
//!   answers it.
//!
//! The crate links no PDFium. WebCrypto is the host's ([`signers::WebCrypto`]),
//! as are trust anchors ([`trust::TrustPort`]) and key storage
//! ([`signers::PersonalKeyStore`]).

pub mod anchors;
pub mod asn1js;
pub mod attach;
pub mod cert;
pub mod claims;
pub mod cms;
pub mod collect;
pub mod crypto;
pub mod der;
pub mod document_verdict;
pub mod gate;
pub mod holds_value;
pub mod issuers;
pub mod judgement;
pub mod long_term;
pub mod oids;
pub mod parse;
pub mod policy;
pub mod qualification;
pub mod revocation;
pub mod room;
pub mod sign;
pub mod signers;
pub mod splice;
pub mod timestamp;
pub mod timestamp_http;
pub mod timestamp_protocol;
pub mod transport;
pub mod trust;
pub mod verdict;
pub mod verify_timestamp;

#[cfg(feature = "harness")]
pub mod harness;

pub use anchors::{
    AtKind, FromAList, GapReason, Period, PoliciesOn, TrustAnchor, TrustAnchors, TrustCheck,
    TrustProblem, TrustRequest, TrustRestriction, TrustSource, TrustSourceGap, TrustUse,
    TrustedCertificate, combine_trust, trusted_certificates,
};
pub use attach::attach_signature_timestamp;
pub use claims::{
    ClaimedAttribute, ClaimedAttributesProblem, EMAIL_ADDRESS_OID, claimed_bytes, claimed_bytes_of,
    claimed_email_address, claimed_text, claimed_text_of,
};
pub use cms::{
    BuildInput, Cryptography, Profile, RawAlgorithm, RawSigner, build_detached_cms,
    verify_cms_signature,
};
pub use collect::{AddValidationInfoOptions, add_validation_info};
pub use document_verdict::{document_verdict, shown_summary_of};
pub use gate::{CompletionProfile, Gate, Prepared, verify_for_completion};
pub use holds_value::{FieldValueFacts, field_holds_value, field_value_facts_of};
pub use judgement::Requested;
pub use oids::Digest;
pub use parse::{CmsContent, ParseError, ParsedCms, parse_detached_cms};
pub use qualification::{
    AuthorityAt, AuthorityQualificationAnswer, CertificateQualification, QualificationAnswer,
    QualificationKind, QualificationProblem, QualificationRequest, QualificationUse,
    QualificationWarning, QualifiedFor, QualifiedStatus, SignatureQualification,
    SignerQualificationAnswer, TimestampQualification,
};
pub use revocation::http_source::{HttpRevocationSourceOptions, http_revocation_source};
pub use revocation::source::{RevocationRequest, RevocationSource};
pub use sign::{AfterPrepare, TimestampOptions, complete_signature, sign_after_prepare, sign_with};
pub use sign::{CmsSignRequest, CmsSigner, SignerPort, profile_for, sign, signing_refused};
pub use signers::{
    CertificateSubject, TestTimestampAuthority, certificate_subject,
    create_test_timestamp_authority,
};
pub use timestamp::{TimestampInfo, build_timestamp_token, read_timestamp_info};
pub use timestamp_http::{
    HttpTimestampAuthorityOptions, ecdsa_raw_from_der, http_timestamp_authority,
};
pub use transport::{
    HttpTransport, RecordedTransport, TransportHeader, TransportOutcome, TransportRequest,
};
pub use trust::{
    ChainJudgement, HeldPath, TrustPort, TrustStatus, TrustVerdict, ValidationTime,
    validate_certificate_path, validate_chain,
};
pub use verdict::{
    FindingsCheck, ValidateOptions, validate_signatures, validate_with_pool, verify_timestamp_token,
};

/// A number as JavaScript's `String(n)` prints it.
pub fn number_text(n: f64) -> String {
    epdf_geometry::js::number_to_string(n)
}
