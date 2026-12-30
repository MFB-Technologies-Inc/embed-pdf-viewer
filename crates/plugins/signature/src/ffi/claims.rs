//! The facts a key's holder states inside a signature, as an app writes and reads them
//! (`epdf_signature_core::claims`). Stated, not verified.

use epdf_ffi::ViewerError;
use epdf_kernel::Error;
use epdf_kernel::error::to_plugin_error;
use epdf_signature_core::{ClaimedAttribute, EMAIL_ADDRESS_OID};

use super::records::SignatureClaimedAttribute;

impl From<SignatureClaimedAttribute> for ClaimedAttribute {
    fn from(claim: SignatureClaimedAttribute) -> Self {
        ClaimedAttribute { oid: claim.oid, values: claim.values }
    }
}

fn made(claim: Result<ClaimedAttribute, Error>) -> Result<SignatureClaimedAttribute, ViewerError> {
    match claim {
        Ok(ClaimedAttribute { oid, values }) => Ok(SignatureClaimedAttribute { oid, values }),
        Err(error) => Err(to_plugin_error("signature", &error).into()),
    }
}

/// States an email address, in the type other software knows it by. That type holds ASCII only:
/// state another address with `claimed_text`. Fails with `invalid-input` for one it can't hold.
#[uniffi::export]
pub fn claimed_email_address(email: String) -> Result<SignatureClaimedAttribute, ViewerError> {
    made(epdf_signature_core::claimed_email_address(&email))
}

/// States a text of the kind `oid` names, a dotted object identifier. Fails with `invalid-input`
/// for an empty text, or an `oid` that isn't one.
#[uniffi::export]
pub fn claimed_text(oid: String, text: String) -> Result<SignatureClaimedAttribute, ViewerError> {
    made(epdf_signature_core::claimed_text(&oid, &text))
}

/// States bytes of the kind `oid` names, such as the fingerprint of a record. Fails with
/// `invalid-input` for no bytes, or an `oid` that isn't one.
#[uniffi::export]
pub fn claimed_bytes(
    oid: String,
    bytes: Vec<u8>,
) -> Result<SignatureClaimedAttribute, ViewerError> {
    made(epdf_signature_core::claimed_bytes(&oid, &bytes))
}

/// The text a fact states. Absent when it doesn't state exactly one text.
#[uniffi::export]
pub fn claimed_text_of(attribute: SignatureClaimedAttribute) -> Option<String> {
    epdf_signature_core::claimed_text_of(&attribute.into())
}

/// The bytes a fact states. Absent when it doesn't state exactly one value of bytes.
#[uniffi::export]
pub fn claimed_bytes_of(attribute: SignatureClaimedAttribute) -> Option<Vec<u8>> {
    epdf_signature_core::claimed_bytes_of(&attribute.into())
}

/// The kind of fact `claimed_email_address` states, as a dotted object identifier.
#[uniffi::export]
pub fn claimed_email_address_oid() -> String {
    EMAIL_ADDRESS_OID.into()
}
