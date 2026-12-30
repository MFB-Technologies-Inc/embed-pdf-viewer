//! `cms/verify.ts` and `cms/build.ts`.

use std::rc::Rc;

use epdf_kernel::Error;
use epdf_kernel::rt::Promise;
use serde_json::json;

use crate::asn1js;
use crate::cert::Certificate;
use crate::claims::{ClaimedAttribute, claims_attribute_der};
use crate::crypto;
use crate::der;
use crate::oids::{self, Digest};
use crate::parse::{Internal, parse_cms_internal};

/// `CryptographyVerdict`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cryptography {
    Valid,
    Invalid,
    Unsupported,
}

impl Cryptography {
    pub fn name(self) -> &'static str {
        match self {
            Cryptography::Valid => "valid",
            Cryptography::Invalid => "invalid",
            Cryptography::Unsupported => "unsupported",
        }
    }
}

/// `verifyCmsSignature(bytes)`.
pub fn verify_cms_signature(cms: &[u8]) -> Cryptography {
    match parse_cms_internal(cms) {
        Ok(internal) => verify_parsed(&internal),
        Err(e) if e.reason() == Some("unsupported") => Cryptography::Unsupported,
        Err(_) => Cryptography::Invalid,
    }
}

fn mentions_unsupported(message: &str) -> bool {
    let lower = message.to_lowercase();
    ["unsupported", "unknown", "not supported", "not implemented"].iter().any(|w| lower.contains(w))
}

/// `verifyCmsSignature(parsed)`: the certificate bindings, then the
/// signature over the signed attributes.
pub fn verify_parsed(internal: &Internal) -> Cryptography {
    let binding = check_certificate_binding(internal);
    if binding == Binding::Invalid {
        return Cryptography::Invalid;
    }
    let signature = verify_signer_signature(internal);
    if signature != Cryptography::Valid {
        return signature;
    }
    if binding == Binding::Unsupported { Cryptography::Unsupported } else { Cryptography::Valid }
}

/// What `checkCertificateBinding` answers: a cryptography verdict, or
/// `absent` when the CMS carries no binding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Binding {
    Valid,
    Invalid,
    Unsupported,
    Absent,
}

/// `checkCertificateBinding`: every binding whose hash is known must be the
/// hash of the signer's certificate. `Unsupported` when only bindings of an
/// unknown hash are carried.
pub fn check_certificate_binding(internal: &Internal) -> Binding {
    if internal.bindings.is_empty() {
        return Binding::Absent;
    }
    let mut checked = false;
    for binding in &internal.bindings {
        let Some(algorithm) = binding.algorithm else { continue };
        if algorithm.hash(&internal.parsed.signer_certificate) != binding.cert_hash {
            return Binding::Invalid;
        }
        checked = true;
    }
    if checked { Binding::Valid } else { Binding::Unsupported }
}

/// `verifySignerSignature`: the signature over the signed attributes, hashed
/// with the DIGEST algorithm (pkijs is handed that hash, so an RSA or ECDSA
/// signature algorithm's own hash is never read).
pub fn verify_signer_signature(internal: &Internal) -> Cryptography {
    let info = &internal.signer_info;
    match crypto::verify_with_public_key(
        &info.signed_attributes_der(),
        &info.signature,
        &internal.signer_certificate.spki,
        &info.signature_algorithm,
        Some(internal.parsed.digest_algorithm),
    ) {
        Ok(true) => Cryptography::Valid,
        Ok(false) => Cryptography::Invalid,
        Err(message) if mentions_unsupported(&message) => Cryptography::Unsupported,
        Err(_) => Cryptography::Invalid,
    }
}

// ── build ────────────────────────────────────────────────────────────────────

/// `SignatureProfile`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Profile {
    Pkcs7,
    CadesB,
}

impl Profile {
    pub fn from_name(name: &str) -> Option<Profile> {
        match name {
            "pkcs7" => Some(Profile::Pkcs7),
            "cades-b" => Some(Profile::CadesB),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Profile::Pkcs7 => "pkcs7",
            Profile::CadesB => "cades-b",
        }
    }
}

/// `RawSignatureAlgorithm`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RawAlgorithm {
    RsaPkcs1,
    RsaPss,
    Ecdsa,
}

impl RawAlgorithm {
    pub fn from_name(name: &str) -> Option<RawAlgorithm> {
        match name {
            "RSA-PKCS1-v1_5" => Some(RawAlgorithm::RsaPkcs1),
            "RSA-PSS" => Some(RawAlgorithm::RsaPss),
            "ECDSA" => Some(RawAlgorithm::Ecdsa),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            RawAlgorithm::RsaPkcs1 => "RSA-PKCS1-v1_5",
            RawAlgorithm::RsaPss => "RSA-PSS",
            RawAlgorithm::Ecdsa => "ECDSA",
        }
    }
}

/// `RawSigner`: signs the DER of the signed attributes with a key it never
/// hands out. For ECDSA the answer is `r || s`, as WebCrypto produces it.
#[derive(Clone)]
pub struct RawSigner {
    pub certificate_chain: Vec<Vec<u8>>,
    pub algorithm: RawAlgorithm,
    pub hash: Digest,
    /// Facts the holder of the key states, as part of what is signed: for
    /// `ETSI.CAdES.detached` only, and empty for none. A reader learns that
    /// this key signed them, not that they are true. `sign()` reads them
    /// once, when the signing starts.
    pub claimed_attributes: Vec<ClaimedAttribute>,
    pub sign: Rc<dyn Fn(Vec<u8>) -> Promise<Vec<u8>>>,
}

/// `BuildDetachedCmsInput`.
#[derive(Clone)]
pub struct BuildInput {
    pub digest: Vec<u8>,
    pub hash: Digest,
    pub profile: Profile,
    pub signer: RawSigner,
    /// ISO 8601; `pkcs7` only.
    pub signing_time: Option<String>,
}

pub(crate) fn attribute(oid: &str, value: Vec<u8>) -> Vec<u8> {
    der::sequence(&[der::oid(oid), der::set(&[value])])
}

/// `signatureAlgorithmFor`: the SignerInfo signature algorithm of a raw key
/// and hash.
pub fn signature_algorithm_for(algorithm: RawAlgorithm, hash: Digest) -> Vec<u8> {
    match algorithm {
        RawAlgorithm::RsaPkcs1 => {
            let oid = match hash {
                Digest::Sha384 => oids::SHA384_WITH_RSA,
                Digest::Sha512 => oids::SHA512_WITH_RSA,
                _ => oids::SHA256_WITH_RSA,
            };
            der::sequence(&[der::oid(oid), der::null()])
        }
        RawAlgorithm::Ecdsa => {
            let oid = match hash {
                Digest::Sha384 => oids::ECDSA_SHA384,
                Digest::Sha512 => oids::ECDSA_SHA512,
                _ => oids::ECDSA_SHA256,
            };
            der::sequence(&[der::oid(oid)])
        }
        RawAlgorithm::RsaPss => {
            der::sequence(&[der::oid(oids::RSA_PSS), pss_params(hash, hash.size() as u64)])
        }
    }
}

/// `new RSASSAPSSParams({ hashAlgorithm, maskGenAlgorithm, saltLength }).toSchema()`:
/// members at their default are left out.
pub fn pss_params(hash: Digest, salt: u64) -> Vec<u8> {
    let hash_algorithm = der::sequence(&[der::oid(hash.oid()), der::null()]);
    let mut members = Vec::new();
    if hash != Digest::Sha1 {
        members.push(der::context(0, std::slice::from_ref(&hash_algorithm)));
        members.push(der::context(1, &[der::sequence(&[der::oid(oids::MGF1), hash_algorithm])]));
    }
    if salt != 20 {
        members.push(der::context(2, &[der::integer(salt)]));
    }
    der::sequence(&members)
}

/// `createCMSECDSASignature`: `r || s` into a SEQUENCE of two INTEGERs; an
/// odd length is an empty signature.
pub fn cms_ecdsa_signature(raw: &[u8]) -> Vec<u8> {
    if !raw.len().is_multiple_of(2) {
        return Vec::new();
    }
    let (r, s) = raw.split_at(raw.len() / 2);
    der::sequence(&[
        der::integer_bytes(&der::minimal_unsigned_integer(r)),
        der::integer_bytes(&der::minimal_unsigned_integer(s)),
    ])
}

/// `cmsSignatureValue`: a raw signature as a SignerInfo carries it (ECDSA
/// `r || s` becomes DER).
pub fn cms_signature_value(algorithm: RawAlgorithm, raw: Vec<u8>) -> Vec<u8> {
    if algorithm == RawAlgorithm::Ecdsa { cms_ecdsa_signature(&raw) } else { raw }
}

/// `derOrder` (`cms/splice.ts`): how DER orders the elements of a set, by
/// their encodings octet by octet.
pub fn der_order(left: &[u8], right: &[u8]) -> std::cmp::Ordering {
    left.cmp(right)
}

/// `signedAttributesOf`: the signed attributes of a new signer in the order
/// DER gives the elements of a set, so the order written is the order
/// signed. The sort is stable, as `Array.prototype.sort` is.
pub fn signed_attributes_of(mut attributes: Vec<Vec<u8>>) -> Vec<Vec<u8>> {
    attributes.sort_by(|a, b| der_order(a, b));
    attributes
}

/// `claimsAttribute`: the signed attribute (its DER) that states `claims`
/// in a signature of `profile`, or `None` when there are none. `InvalidArg`
/// for claims that can't be written, and for any in a signature that isn't
/// CAdES.
pub fn claims_attribute(
    claims: &[ClaimedAttribute],
    profile: Profile,
) -> Result<Option<Vec<u8>>, Error> {
    let Some(der) = claims_attribute_der(claims)? else { return Ok(None) };
    let refused = |message: &str| {
        Error::engine("InvalidArg", message)
            .with("details", json!({ "field": "claimedAttributes" }))
    };
    if profile != Profile::CadesB {
        return Err(refused("`claimedAttributes` need the subFilter 'ETSI.CAdES.detached'"));
    }
    // Upstream reads the attribute with asn1js to write it, and refuses one
    // that comes out different. A strict DER value comes out as it went in,
    // so what is left to refuse is what asn1js doesn't read: a value nested
    // too deep, or of too many elements.
    match asn1js::from_ber(&der) {
        asn1js::Verdict::Accepted => Ok(Some(der)),
        asn1js::Verdict::Refused => {
            Err(refused("a value in `claimedAttributes` has a type that cannot be written"))
        }
        asn1js::Verdict::Throws(error) => Err(error),
    }
}

/// `buildDetachedCms`: a detached CMS over a digest, signed by a raw key,
/// stating what the key's holder claims.
pub async fn build_detached_cms(input: BuildInput) -> Result<Vec<u8>, Error> {
    let claims = claims_attribute(&input.signer.claimed_attributes, input.profile)?;
    build_cms_stating(claims, input).await
}

/// `buildCmsStating`: [`build_detached_cms`] with the claims already read
/// from the key ([`claims_attribute`]). The key's own are not looked at.
pub async fn build_cms_stating(
    claims: Option<Vec<u8>>,
    input: BuildInput,
) -> Result<Vec<u8>, Error> {
    if input.digest.len() != input.hash.size() {
        return Err(Error::new(format!(
            "digest is {} bytes; {} needs {}",
            input.digest.len(),
            input.hash.name(),
            input.hash.size()
        )));
    }
    if input.signer.hash != input.hash {
        return Err(Error::new(format!(
            "the signer hashes with {}, the document was prepared with {}",
            input.signer.hash.name(),
            input.hash.name()
        )));
    }
    let certificate_hash = match input.signer.certificate_chain.first() {
        Some(certificate) if input.profile == Profile::CadesB => {
            Some(Digest::Sha256.hash(certificate))
        }
        _ => None,
    };
    let draft = draft_cms(DraftInput {
        digest: &input.digest,
        hash: input.hash,
        profile: input.profile,
        certificate_chain: &input.signer.certificate_chain,
        algorithm: input.signer.algorithm,
        signing_time: input.signing_time.as_deref(),
        certificate_hash,
        claims: claims.as_deref(),
    })?;
    let raw = (input.signer.sign)(der::set(&draft.attributes)).await?;
    Ok(draft.with_signature(raw))
}

/// `detachedCmsSize`: the size of the CMS [`build_detached_cms`] makes for a
/// signer with `certificate_chain` and `algorithm`, and a raw signature of
/// `signature_length` bytes, stating `claims` ([`claims_attribute`]).
/// Nothing is signed or hashed: the sizes don't depend on the values.
pub fn detached_cms_size(
    hash: Digest,
    profile: Profile,
    certificate_chain: &[Vec<u8>],
    algorithm: RawAlgorithm,
    signature_length: usize,
    signing_time: Option<&str>,
    claims: Option<&[u8]>,
) -> Result<usize, Error> {
    let draft = draft_cms(DraftInput {
        digest: &vec![0; hash.size()],
        hash,
        profile,
        certificate_chain,
        algorithm,
        signing_time,
        certificate_hash: (profile == Profile::CadesB).then(|| vec![0; 32]),
        claims,
    })?;
    // Every bit set: an ECDSA number then takes its longest DER, with a
    // leading zero.
    Ok(draft.with_signature(vec![0xff; signature_length]).len())
}

/// What `draftCms` is given.
struct DraftInput<'a> {
    digest: &'a [u8],
    hash: Digest,
    profile: Profile,
    certificate_chain: &'a [Vec<u8>],
    algorithm: RawAlgorithm,
    signing_time: Option<&'a str>,
    /// The SHA-256 of the signer's certificate, for CAdES-B's
    /// signing-certificate-v2.
    certificate_hash: Option<Vec<u8>>,
    /// The DER of the attribute that states the claims.
    claims: Option<&'a [u8]>,
}

/// `draftCms`: the CMS up to its signature, the signed attributes the key
/// signs and the SignedData around them once the raw signature is in.
struct Draft {
    attributes: Vec<Vec<u8>>,
    hash: Digest,
    algorithm: RawAlgorithm,
    chain: Vec<Certificate>,
}

fn draft_cms(input: DraftInput) -> Result<Draft, Error> {
    if input.certificate_chain.is_empty() {
        return Err(Error::new("the signer carries no certificate"));
    }
    let chain = input
        .certificate_chain
        .iter()
        .map(|der| Certificate::from_ber(der))
        .collect::<Result<Vec<_>, _>>()?;
    let signer_cert = &chain[0];

    let mut attributes = vec![
        attribute(oids::CONTENT_TYPE, der::oid(oids::DATA)),
        attribute(oids::MESSAGE_DIGEST, der::octet_string(input.digest)),
    ];
    if input.profile == Profile::Pkcs7
        && let Some(time) = input.signing_time
    {
        let time = der::date_from_iso(time);
        attributes.push(attribute(oids::SIGNING_TIME, der::cms_time(time)));
    }
    if input.profile == Profile::CadesB
        && let Some(cert_hash) = &input.certificate_hash
    {
        let issuer_serial = der::sequence(&[
            der::sequence(&[der::context(4, std::slice::from_ref(&signer_cert.issuer.raw))]),
            der::integer_bytes(&signer_cert.serial),
        ]);
        let ess_cert_id = der::sequence(&[der::octet_string(cert_hash), issuer_serial]);
        attributes.push(attribute(
            oids::SIGNING_CERTIFICATE_V2,
            der::sequence(&[der::sequence(&[ess_cert_id])]),
        ));
    }
    attributes.extend(input.claims.map(<[u8]>::to_vec));
    Ok(Draft {
        attributes: signed_attributes_of(attributes),
        hash: input.hash,
        algorithm: input.algorithm,
        chain,
    })
}

impl Draft {
    /// The CMS with `raw` as its signature.
    fn with_signature(&self, raw: Vec<u8>) -> Vec<u8> {
        let signer_cert = &self.chain[0];
        let digest_algorithm = der::sequence(&[der::oid(self.hash.oid())]);
        let signature = cms_signature_value(self.algorithm, raw);
        let signer_info = der::sequence(&[
            der::integer(1),
            der::sequence(&[
                signer_cert.issuer.raw.clone(),
                der::integer_bytes(&signer_cert.serial),
            ]),
            digest_algorithm.clone(),
            der::context(0, &self.attributes),
            signature_algorithm_for(self.algorithm, self.hash),
            der::octet_string(&signature),
        ]);
        let signed_data = der::sequence(&[
            der::integer(1),
            der::set(&[digest_algorithm]),
            der::sequence(&[der::oid(oids::DATA)]),
            der::context(0, &self.chain.iter().map(|c| c.raw.clone()).collect::<Vec<_>>()),
            der::set(&[signer_info]),
        ]);
        der::sequence(&[der::oid(oids::SIGNED_DATA), der::context(0, &[signed_data])])
    }
}
