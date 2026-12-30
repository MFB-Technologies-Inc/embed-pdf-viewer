//! `cms/oids.ts`: the object identifiers and digest tables.

use serde::{Deserialize, Serialize};

pub const DATA: &str = "1.2.840.113549.1.7.1";
pub const SIGNED_DATA: &str = "1.2.840.113549.1.7.2";
pub const CONTENT_TYPE: &str = "1.2.840.113549.1.9.3";
pub const MESSAGE_DIGEST: &str = "1.2.840.113549.1.9.4";
pub const SIGNING_TIME: &str = "1.2.840.113549.1.9.5";
pub const SIGNING_CERTIFICATE_V2: &str = "1.2.840.113549.1.9.16.2.47";
/// ETSI `signer-attributes-v2`: what the holder of the key states (EN 319 122-1).
pub const SIGNER_ATTRIBUTES_V2: &str = "0.4.0.19122.1.1";
pub const TIMESTAMP_TOKEN: &str = "1.2.840.113549.1.9.16.2.14";
/// id-ct-TSTInfo: the content of an RFC 3161 timestamp token.
pub const TST_INFO: &str = "1.2.840.113549.1.9.16.1.4";
pub const SHA1: &str = "1.3.14.3.2.26";
pub const SHA256: &str = "2.16.840.1.101.3.4.2.1";
pub const SHA384: &str = "2.16.840.1.101.3.4.2.2";
pub const SHA512: &str = "2.16.840.1.101.3.4.2.3";
pub const RSA_ENCRYPTION: &str = "1.2.840.113549.1.1.1";
pub const SHA256_WITH_RSA: &str = "1.2.840.113549.1.1.11";
pub const SHA384_WITH_RSA: &str = "1.2.840.113549.1.1.12";
pub const SHA512_WITH_RSA: &str = "1.2.840.113549.1.1.13";
pub const RSA_PSS: &str = "1.2.840.113549.1.1.10";
pub const MGF1: &str = "1.2.840.113549.1.1.8";
pub const ECDSA_SHA256: &str = "1.2.840.10045.4.3.2";
pub const ECDSA_SHA384: &str = "1.2.840.10045.4.3.3";
pub const ECDSA_SHA512: &str = "1.2.840.10045.4.3.4";
pub const SUBJECT_KEY_IDENTIFIER: &str = "2.5.29.14";
pub const KEY_USAGE: &str = "2.5.29.15";
pub const BASIC_CONSTRAINTS: &str = "2.5.29.19";
pub const AUTHORITY_KEY_IDENTIFIER: &str = "2.5.29.35";
pub const COMMON_NAME: &str = "2.5.4.3";
pub const EC_PUBLIC_KEY: &str = "1.2.840.10045.2.1";
/// ESS signing-certificate: binds the signer's certificate by its SHA-1 hash (RFC 2634).
pub const SIGNING_CERTIFICATE: &str = "1.2.840.113549.1.9.16.2.12";
pub const EXTENDED_KEY_USAGE: &str = "2.5.29.37";
/// id-kp-timeStamping: the purpose a timestamp authority's certificate carries (RFC 3161 2.3).
pub const TIME_STAMPING: &str = "1.3.6.1.5.5.7.3.8";
pub const AUTHORITY_INFO_ACCESS: &str = "1.3.6.1.5.5.7.1.1";
pub const ACCESS_OCSP: &str = "1.3.6.1.5.5.7.48.1";
pub const ACCESS_ISSUERS: &str = "1.3.6.1.5.5.7.48.2";
pub const CRL_DISTRIBUTION_POINTS: &str = "2.5.29.31";
/// id-pkix-ocsp-basic: the one OCSP response type (RFC 6960).
pub const OCSP_BASIC: &str = "1.3.6.1.5.5.7.48.1.1";
/// id-kp-OCSPSigning.
pub const OCSP_SIGNING: &str = "1.3.6.1.5.5.7.3.9";
/// id-pkix-ocsp-nocheck.
pub const OCSP_NO_CHECK: &str = "1.3.6.1.5.5.7.48.1.5";
/// id-ri-ocsp-response: an OCSP response among a CMS's revocation information.
pub const OCSP_RESPONSE_INFO: &str = "1.3.6.1.5.5.7.16.2";
/// adbe-revocationInfoArchival.
pub const REVOCATION_INFO_ARCHIVAL: &str = "1.2.840.113583.1.1.8";
pub const CRL_NUMBER: &str = "2.5.29.20";
pub const CRL_REASON: &str = "2.5.29.21";
pub const DELTA_CRL_INDICATOR: &str = "2.5.29.27";
pub const ISSUING_DISTRIBUTION_POINT: &str = "2.5.29.28";
pub const FRESHEST_CRL: &str = "2.5.29.46";
/// id-ce-noRevAvail (RFC 9608).
pub const NO_REV_AVAIL: &str = "2.5.29.56";
/// id-etsi-ext-valassured-ST-certs (ETSI EN 319 412-1): a short-term certificate.
pub const VALIDITY_ASSURED_SHORT_TERM: &str = "0.4.0.194121.2.1";
/// id-ce-certificatePolicies.
pub const CERTIFICATE_POLICIES: &str = "2.5.29.32";
/// id-kp-documentSigning (RFC 9336).
pub const DOCUMENT_SIGNING: &str = "1.3.6.1.5.5.7.3.36";
/// Adobe Authentic Documents Trust: the purpose Adobe's list gives a signer.
pub const ADOBE_AUTHENTIC_DOCUMENTS: &str = "1.2.840.113583.1.1.5";
/// Microsoft's document-signing purpose.
pub const MICROSOFT_DOCUMENT_SIGNING: &str = "1.3.6.1.4.1.311.10.3.12";
/// id-kp-emailProtection.
pub const EMAIL_PROTECTION: &str = "1.3.6.1.5.5.7.3.4";
/// anyExtendedKeyUsage.
pub const ANY_EXTENDED_KEY_USAGE: &str = "2.5.29.37.0";
/// id-at-serialNumber: the subject attribute, not the certificate's serial.
pub const NAME_SERIAL_NUMBER: &str = "2.5.4.5";
/// id-at-countryName.
pub const COUNTRY_NAME: &str = "2.5.4.6";
/// id-at-localityName.
pub const LOCALITY_NAME: &str = "2.5.4.7";
/// id-at-organizationName.
pub const ORGANIZATION_NAME: &str = "2.5.4.10";
/// id-at-organizationalUnitName.
pub const ORGANIZATIONAL_UNIT_NAME: &str = "2.5.4.11";
/// emailAddress (PKCS #9).
pub const EMAIL_ADDRESS: &str = "1.2.840.113549.1.9.1";

/// `DigestAlgorithm`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Digest {
    Sha1,
    Sha256,
    Sha384,
    Sha512,
}

impl Digest {
    /// `DIGEST_BY_OID`.
    pub fn from_oid(oid: &str) -> Option<Digest> {
        match oid {
            SHA1 => Some(Digest::Sha1),
            SHA256 => Some(Digest::Sha256),
            SHA384 => Some(Digest::Sha384),
            SHA512 => Some(Digest::Sha512),
            _ => None,
        }
    }

    /// `OID_BY_DIGEST`.
    pub fn oid(self) -> &'static str {
        match self {
            Digest::Sha1 => SHA1,
            Digest::Sha256 => SHA256,
            Digest::Sha384 => SHA384,
            Digest::Sha512 => SHA512,
        }
    }

    /// `DIGEST_LENGTH`.
    pub fn size(self) -> usize {
        match self {
            Digest::Sha1 => 20,
            Digest::Sha256 => 32,
            Digest::Sha384 => 48,
            Digest::Sha512 => 64,
        }
    }

    /// `WEBCRYPTO_HASH`.
    pub fn webcrypto(self) -> &'static str {
        match self {
            Digest::Sha1 => "SHA-1",
            Digest::Sha256 => "SHA-256",
            Digest::Sha384 => "SHA-384",
            Digest::Sha512 => "SHA-512",
        }
    }

    pub fn from_webcrypto(name: &str) -> Option<Digest> {
        match name.to_ascii_uppercase().as_str() {
            "SHA-1" => Some(Digest::Sha1),
            "SHA-256" => Some(Digest::Sha256),
            "SHA-384" => Some(Digest::Sha384),
            "SHA-512" => Some(Digest::Sha512),
            _ => None,
        }
    }

    /// `'sha256'` and the rest, as the engine and the TypeScript spell them.
    pub fn from_name(name: &str) -> Option<Digest> {
        match name {
            "sha1" => Some(Digest::Sha1),
            "sha256" => Some(Digest::Sha256),
            "sha384" => Some(Digest::Sha384),
            "sha512" => Some(Digest::Sha512),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Digest::Sha1 => "sha1",
            Digest::Sha256 => "sha256",
            Digest::Sha384 => "sha384",
            Digest::Sha512 => "sha512",
        }
    }

    pub fn hash(self, data: &[u8]) -> Vec<u8> {
        use sha2::Digest as _;
        match self {
            Digest::Sha1 => sha1::Sha1::digest(data).to_vec(),
            Digest::Sha256 => sha2::Sha256::digest(data).to_vec(),
            Digest::Sha384 => sha2::Sha384::digest(data).to_vec(),
            Digest::Sha512 => sha2::Sha512::digest(data).to_vec(),
        }
    }
}
