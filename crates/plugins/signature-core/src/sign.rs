//! `sign.ts`: prepare, sign, gate, complete, in one call.

use std::rc::Rc;

use epdf_kernel::Error;
use epdf_kernel::bytes::Bytes;
use epdf_kernel::engine::DocumentHandle;
use epdf_kernel::rt::Promise;
use serde_json::{Map, Value, json};

use crate::attach::{attach_signature_timestamp, require_trusted_authority};
use crate::claims::ClaimedAttribute;
use crate::cms::Cryptography;
use crate::cms::{BuildInput, Profile, RawSigner, build_cms_stating, claims_attribute};
use crate::gate::{CompletionProfile, Gate, Prepared, verify_for_completion};
use crate::oids::Digest;
use crate::room::room_for;
use crate::trust::TrustPort;
use crate::verify_timestamp::{Stamped, check_timestamp_token};

/// What a `CmsSigner` is asked for.
#[derive(Clone, Debug, PartialEq)]
pub struct CmsSignRequest {
    pub digest: Vec<u8>,
    pub algorithm: String,
    pub sub_filter: String,
}

impl CmsSignRequest {
    pub fn to_json(&self) -> Value {
        json!({ "digest": Bytes(self.digest.clone()).to_json(), "algorithm": self.algorithm, "subFilter": self.sub_filter })
    }
}

/// `CmsSigner`: a service that turns a digest into a finished CMS, a
/// signing service (a detached signature) or a timestamp authority (an RFC
/// 3161 token).
#[derive(Clone)]
pub struct CmsSigner {
    pub sign: Rc<dyn Fn(CmsSignRequest) -> Promise<Vec<u8>>>,
    /// The hash this key prefers: the default digest of `sign()`.
    pub hash: Option<Digest>,
    /// The largest CMS this service returns, in bytes, from 1 to 4 MiB: a
    /// signature with all it carries, or a timestamp token. `sign()`
    /// reserves room for it when the call gives no `contentsSizeBytes`; the
    /// `contentsSizeBytes` of a call always wins. Left out, the room is the
    /// default, and a larger answer is refused once the service has
    /// answered. A JavaScript number, checked when `sign()` reads it.
    pub max_cms_bytes: Option<f64>,
    /// Always empty in a key that can sign: the service returns a finished
    /// signature, and nothing can be added to it. `sign()` refuses a key
    /// that has any with `InvalidArg`, so a host that takes a key's members
    /// from an app passes them on here and doesn't drop them unseen.
    pub claimed_attributes: Vec<ClaimedAttribute>,
}

/// The timestamp options of a `SignInput` and of `completeSignature`.
#[derive(Clone, Default)]
pub struct TimestampOptions {
    /// Timestamp the signature: the authority stamps its signature value.
    pub timestamp_authority: Option<CmsSigner>,
    /// Who may timestamp; for `kind: 'timestamp'` it judges the key.
    pub timestamp_trust: Option<Rc<dyn TrustPort>>,
}

/// `afterPrepare` of a `SignInput`: called with what `signatures.prepare`
/// answered, once the engine has prepared the signing and before the key is
/// asked to sign. From the prepare until the signing completes or is
/// cancelled the engine refuses every change to the document, so what is
/// read here is what the signature will cover: the place for a last check
/// of it. Reject to stop the signing: the candidate is cancelled, the key
/// signs nothing, and the signing rejects with the same error.
pub type AfterPrepare = Rc<dyn Fn(Value) -> Promise<()>>;

/// `SignerPort`: the `key` of a `SignInput`.
#[derive(Clone)]
pub enum SignerPort {
    Cms(CmsSigner),
    Raw(RawSigner),
}

/// `signingRefused`: the gate refused the key's answer. An `EngineError`
/// with code `SignatureRefused` and the gate's reason in `details.reason`.
pub fn signing_refused(reason: &str, detail: &str) -> Error {
    Error::engine("SignatureRefused", format!("signing refused ({reason}): {detail}"))
        .with("details", json!({ "reason": reason }))
}

/// `profileFor`: the CMS shape a `/SubFilter` promises (`timestamp` for an
/// RFC 3161 token); `InvalidArg` for one this package doesn't know.
pub fn profile_for(sub_filter: &str) -> Result<CompletionProfile, Error> {
    match sub_filter {
        "adbe.pkcs7.detached" => Ok(CompletionProfile::Signature(Profile::Pkcs7)),
        "ETSI.CAdES.detached" => Ok(CompletionProfile::Signature(Profile::CadesB)),
        "ETSI.RFC3161" => Ok(CompletionProfile::Timestamp),
        other => Err(Error::engine("InvalidArg", format!("unknown subFilter '{other}'"))
            .with("details", json!({ "field": "subFilter" }))),
    }
}

fn bytes_member(value: &Value, key: &str) -> Vec<u8> {
    value.get(key).and_then(Bytes::from_json).map(|b| b.0).unwrap_or_default()
}

/// A member as JavaScript reads it: `undefined` when absent.
fn member(value: &Value, key: &str) -> Value {
    value.get(key).cloned().unwrap_or_else(epdf_kernel::undefined)
}

/// `value ?? fallback`: an absent, `undefined` or `null` member is nullish.
fn present<'a>(input: &'a Map<String, Value>, key: &str) -> Option<&'a Value> {
    input.get(key).filter(|v| !v.is_null() && !epdf_kernel::is_undefined(v))
}

/// `String(value)`.
fn js_string(value: &Value) -> String {
    match value {
        v if epdf_kernel::is_undefined(v) => "undefined".into(),
        Value::String(s) => s.clone(),
        Value::Number(n) => crate::number_text(n.as_f64().unwrap_or(0.0)),
        Value::Bool(b) => b.to_string(),
        Value::Null => "null".into(),
        // `Array.prototype.join`: null and undefined members print empty.
        Value::Array(items) => items
            .iter()
            .map(|v| {
                if v.is_null() || epdf_kernel::is_undefined(v) {
                    String::new()
                } else {
                    js_string(v)
                }
            })
            .collect::<Vec<_>>()
            .join(","),
        Value::Object(_) => "[object Object]".into(),
    }
}

/// `sign(doc, { ...prepareInput, key })`: `prepare` on the engine,
/// `afterPrepare` when one is given ([`sign_after_prepare`]), the key turns
/// the digest into a CMS (or a raw signature this package wraps), the gate
/// checks the CMS matches what was prepared, `complete` installs it. Any
/// failure after `prepare` cancels the candidate and rethrows.
///
/// `input` is `SignInput` without its `key`, as the TypeScript spreads it:
/// the `SignaturePrepareInput` members (`field`, `kind`, `subFilter`,
/// `digest`, `contentsSizeBytes`, `signer`, `certify`, `lock`, `appearance`),
/// passed to `signatures.prepare` in the caller's order. For a document
/// timestamp (`kind: 'timestamp'`) the key is a timestamp authority: a CMS
/// key that returns an RFC 3161 token.
///
/// Left out, `contentsSizeBytes` is worked out from what is known before
/// the key signs ([`crate::room::room_for`]). A raw key's signature is
/// measured: its CMS is built around a stand-in as long as the key's
/// longest signature. A CMS key's is its [`CmsSigner::max_cms_bytes`]. A
/// timestamp token adds its authority's `maxCmsBytes`, or 10 KB. The sum is
/// rounded up to 4096 and is never less than 8192, or 16384 with a
/// `timestampAuthority`: a signing that fits those reserves just that. A
/// room given that a raw key's signature can't fit is refused before
/// anything is prepared, with `SignatureRefused` and `details.reason:
/// 'too-large'`.
pub async fn sign(
    doc: Rc<dyn DocumentHandle>,
    input: Map<String, Value>,
    key: SignerPort,
) -> Result<Value, Error> {
    sign_with(doc, input, key, TimestampOptions::default()).await
}

/// `sign` with `timestampAuthority` and `timestampTrust`. A timestamp that
/// was asked for and can't be had fails the signing.
pub async fn sign_with(
    doc: Rc<dyn DocumentHandle>,
    input: Map<String, Value>,
    key: SignerPort,
    options: TimestampOptions,
) -> Result<Value, Error> {
    sign_after_prepare(doc, input, key, options, None).await
}

/// [`sign_with`] with `afterPrepare` ([`AfterPrepare`]): `after_prepare`
/// runs between the prepare and the key, and a rejection from it cancels
/// the candidate and is what this rejects with.
pub async fn sign_after_prepare(
    doc: Rc<dyn DocumentHandle>,
    input: Map<String, Value>,
    key: SignerPort,
    options: TimestampOptions,
    after_prepare: Option<AfterPrepare>,
) -> Result<Value, Error> {
    let timestamp = input.get("kind").and_then(Value::as_str) == Some("timestamp");
    if timestamp && !matches!(key, SignerPort::Cms(_)) {
        return Err(Error::engine(
            "InvalidArg",
            "a document timestamp needs a timestamp authority: a CMS key that returns an RFC 3161 token",
        )
        .with("details", json!({ "field": "key" })));
    }
    assert_timestamp_options(timestamp, &options)?;
    let sub_filter = if timestamp {
        Value::from("ETSI.RFC3161")
    } else {
        present(&input, "subFilter").cloned().unwrap_or_else(|| "ETSI.CAdES.detached".into())
    };
    // `profileFor` switches with strict equality: only a string can name a
    // sub-filter, whatever another value prints as.
    let profile = match &sub_filter {
        Value::String(name) => profile_for(name)?,
        other => {
            return Err(Error::engine(
                "InvalidArg",
                format!("unknown subFilter '{}'", js_string(other)),
            )
            .with("details", json!({ "field": "subFilter" })));
        }
    };
    let sub_filter = js_string(&sub_filter);
    // Read once, here: the room, the bytes signed and the CMS hold the same.
    let claims = claims_of(&key, profile)?;
    let contents_size_bytes = room_for(
        &key,
        profile,
        options.timestamp_authority.as_ref(),
        input.get("contentsSizeBytes"),
        claims.as_deref(),
    )?;
    let digest = match present(&input, "digest") {
        Some(d) => d.clone(),
        None => json!(
            match &key {
                SignerPort::Raw(raw) => Some(raw.hash),
                SignerPort::Cms(cms) => cms.hash,
            }
            .unwrap_or(Digest::Sha256)
            .name()
        ),
    };
    let mut request = input;
    if !timestamp {
        request.insert("subFilter".into(), json!(sub_filter));
    }
    request.insert("digest".into(), digest);
    if let Some(contents_size_bytes) = contents_size_bytes {
        request.insert("contentsSizeBytes".into(), contents_size_bytes);
    }
    let prepared = doc.call("signatures.prepare", None, vec![Value::Object(request)]).await?;
    let signing_id = member(&prepared, "signingId");

    let attempt = async {
        if let Some(after_prepare) = &after_prepare {
            after_prepare(prepared.clone()).await?;
        }
        let cms = cms_for(&key, claims, &prepared, &sub_filter, profile).await?;
        complete_prepared(&doc, &prepared, cms, &options).await
    };
    match attempt.await {
        Ok(result) => Ok(result),
        Err(error) => {
            let _ = doc.call("signatures.cancel", None, vec![signing_id.clone()]).await;
            Err(error)
        }
    }
}

/// `claimsOf`: the signed attribute that states what `key` claims, or `None`
/// for no claims. `InvalidArg` for claims that can't be stated.
fn claims_of(key: &SignerPort, profile: CompletionProfile) -> Result<Option<Vec<u8>>, Error> {
    match (key, profile) {
        (SignerPort::Raw(_), CompletionProfile::Timestamp) => Ok(None),
        (SignerPort::Raw(raw), CompletionProfile::Signature(profile)) => {
            claims_attribute(&raw.claimed_attributes, profile)
        }
        (SignerPort::Cms(cms), _) if cms.claimed_attributes.is_empty() => Ok(None),
        (SignerPort::Cms(_), _) => Err(Error::engine(
            "InvalidArg",
            "a CMS key returns a finished signature, so `claimedAttributes` can only be stated where that is built",
        )
        .with("details", json!({ "field": "claimedAttributes" }))),
    }
}

/// `completeSignature`: the second half of `sign` for a signature made in
/// two steps. On failure nothing is written and the signing stays prepared.
pub async fn complete_signature(
    doc: Rc<dyn DocumentHandle>,
    prepared: Value,
    cms: Vec<u8>,
    options: TimestampOptions,
) -> Result<Value, Error> {
    let document_timestamp =
        prepared.get("subFilter").and_then(Value::as_str) == Some("ETSI.RFC3161");
    assert_timestamp_options(document_timestamp, &options)?;
    match complete_prepared(&doc, &prepared, cms, &options).await {
        Err(error) if error.code() == Some("SignatureRefused") => {
            let mut refused = Error::engine(
                "SignatureRefused",
                format!(
                    "{}. The signing stays prepared, and this CMS will be refused again: cancel it and prepare again",
                    error.message
                ),
            );
            if let Some(details) = error.member("details") {
                refused = refused.with("details", details.clone());
            }
            Err(refused)
        }
        other => other,
    }
}

/// `assertTimestampOptions`.
fn assert_timestamp_options(
    document_timestamp: bool,
    options: &TimestampOptions,
) -> Result<(), Error> {
    if document_timestamp && options.timestamp_authority.is_some() {
        return Err(Error::engine(
            "InvalidArg",
            "a document timestamp is already a timestamp; leave out `timestampAuthority`",
        )
        .with("details", json!({ "field": "timestampAuthority" })));
    }
    if options.timestamp_trust.is_some()
        && options.timestamp_authority.is_none()
        && !document_timestamp
    {
        return Err(Error::engine(
            "InvalidArg",
            "`timestampTrust` judges a timestamp's authority; pass `timestampAuthority` too",
        )
        .with("details", json!({ "field": "timestampTrust" })));
    }
    Ok(())
}

/// `completePrepared`: the gate, then the timestamp, then the gate again,
/// then `complete`.
async fn complete_prepared(
    doc: &Rc<dyn DocumentHandle>,
    prepared: &Value,
    cms: Vec<u8>,
    options: &TimestampOptions,
) -> Result<Value, Error> {
    let sub_filter = js_string(&member(prepared, "subFilter"));
    let profile = profile_for(&sub_filter)?;
    let gate_input = Prepared {
        digest: bytes_member(prepared, "digest"),
        algorithm: prepared
            .get("algorithm")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        contents_size_bytes: prepared
            .get("contentsSizeBytes")
            .and_then(Value::as_f64)
            .unwrap_or(f64::NAN),
    };
    let check = |cms: &[u8]| match verify_for_completion(cms, &gate_input, profile) {
        Gate::Refused { reason, detail } => Err(signing_refused(reason, &detail)),
        Gate::Ok => Ok(()),
    };
    let mut cms = cms;
    check(&cms)?;
    if profile == CompletionProfile::Timestamp
        && let Some(trust) = &options.timestamp_trust
    {
        // A document timestamp is its token: the authority to judge is the one that made it.
        let token = check_timestamp_token(
            &cms,
            &Stamped::Digest {
                digest: gate_input.digest.clone(),
                algorithm: gate_input.algorithm.clone(),
            },
            &[],
        );
        if token.verdict != Cryptography::Valid {
            return Err(signing_refused("malformed", "the timestamp token"));
        }
        require_trusted_authority(&token, trust.clone(), &[]).await?;
    }
    if let Some(authority) = &options.timestamp_authority {
        cms = attach_signature_timestamp(&cms, authority, options.timestamp_trust.clone()).await?;
        check(&cms)?;
    }
    doc.call(
        "signatures.complete",
        None,
        vec![json!({
            "signingId": member(prepared, "signingId"),
            "cms": Bytes(cms).to_json(),
            "expectedVersion": member(prepared, "expectedVersion"),
        })],
    )
    .await
}

/// `cmsFor`: the key's answer for the prepared digest, a service's CMS, or
/// one built here around a raw signature, stating `claims`.
async fn cms_for(
    key: &SignerPort,
    claims: Option<Vec<u8>>,
    prepared: &Value,
    sub_filter: &str,
    profile: CompletionProfile,
) -> Result<Vec<u8>, Error> {
    let digest = bytes_member(prepared, "digest");
    let algorithm = js_string(&member(prepared, "algorithm"));
    match key {
        SignerPort::Cms(cms) => {
            (cms.sign)(CmsSignRequest { digest, algorithm, sub_filter: sub_filter.to_string() })
                .await
        }
        SignerPort::Raw(raw) => {
            let CompletionProfile::Signature(profile) = profile else {
                return Err(Error::engine("InvalidArg", "a raw key cannot make a timestamp token"));
            };
            let hash = Digest::from_name(&algorithm).ok_or_else(|| {
                Error::new(format!("digest is {} bytes; {algorithm} needs undefined", digest.len()))
            })?;
            // `new Date().toISOString()`, which throws past the `Date` range.
            let signing_time = match profile {
                Profile::Pkcs7 => Some(
                    crate::der::iso_string(epdf_kernel::rt::now())
                        .ok_or_else(|| Error::named("RangeError", "Invalid time value"))?,
                ),
                Profile::CadesB => None,
            };
            build_cms_stating(
                claims,
                BuildInput { digest, hash, profile, signer: raw.clone(), signing_time },
            )
            .await
        }
    }
}
