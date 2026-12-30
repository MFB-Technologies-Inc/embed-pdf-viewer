//! `room.ts`: the room a signing reserves for its signature. The file holds
//! the room before the key signs, as part of what the signature covers, so
//! it can't grow afterwards: a signature larger than its room is refused,
//! and the key has to sign again. `sign()` works the room out from what is
//! known before the key signs.

use epdf_kernel::Error;
use serde_json::{Value, json};

use crate::cert::Certificate;
use crate::cms::{Profile, RawSigner, detached_cms_size};
use crate::gate::CompletionProfile;
use crate::oids;
use crate::sign::{CmsSigner, SignerPort, signing_refused};

/// What the engine's `prepare()` reserves when it is given no size.
const ENGINE_DEFAULT_ROOM: f64 = 8192.0;
/// The least `sign()` reserves for a signature that will carry a timestamp
/// token.
const TIMESTAMPED_ROOM: f64 = 16384.0;
/// The room a timestamp token gets when its authority declares no
/// `maxCmsBytes`: the largest token measured from public authorities,
/// 7.7 KB, and a third more.
const TOKEN_ALLOWANCE: f64 = 10240.0;
/// What a token adds to a signature besides itself: the attribute that
/// holds it, at most 25 bytes, and the lengths around it that grow, at most
/// 10.
const TOKEN_ATTRIBUTE_BYTES: f64 = 64.0;
/// Rooms are worked out and advised in whole steps of this many bytes.
const ROOM_STEP: f64 = 4096.0;
/// The most room `prepare()` reserves for a signature: 4 MiB.
const LARGEST_ROOM: f64 = 4.0 * 1024.0 * 1024.0;

/// `roomFor`: the `contentsSizeBytes` for `sign()` to prepare with, the
/// call's own (`contents_size_bytes`, as the caller passed it), or one
/// worked out from what is known before the key signs. A raw key's CMS is
/// built around a stand-in signature as long as the key's longest, and
/// measured. A CMS key's is its `maxCmsBytes`. A timestamp token adds its
/// authority's `maxCmsBytes`, or 10 KB. The sum is rounded up to 4096, and
/// is never less than the default: the engine's, or 16384 with a timestamp
/// authority. When the signature's size isn't known, the default stands.
/// `claims` is the attribute the signing states ([`crate::cms::claims_attribute`]),
/// which a raw key's CMS is measured with.
/// `None` is the engine's default.
///
/// A raw key whose signature can't fit the room the call asks for is
/// refused before anything is prepared, as a signature that doesn't fit is
/// refused once it is made: `SignatureRefused` with `details.reason:
/// 'too-large'`. A `maxCmsBytes` is the largest answer, not the answer, so
/// it refuses nothing. One that isn't a whole number of bytes up to 4 MiB is
/// `InvalidArg`.
pub fn room_for(
    key: &SignerPort,
    profile: CompletionProfile,
    timestamp_authority: Option<&CmsSigner>,
    contents_size_bytes: Option<&Value>,
    claims: Option<&[u8]>,
) -> Result<Option<Value>, Error> {
    let signature_size = match (key, profile) {
        (SignerPort::Cms(cms), _) => declared_size(cms)?,
        (SignerPort::Raw(_), CompletionProfile::Timestamp) => None,
        (SignerPort::Raw(raw), CompletionProfile::Signature(profile)) => {
            measured_size(raw, profile, claims)?
        }
    };
    let token_size = match timestamp_authority {
        Some(authority) => declared_size(authority)?,
        None => None,
    };
    let asked = contents_size_bytes.filter(|v| !epdf_kernel::is_undefined(v));
    if let (SignerPort::Raw(_), Some(signature_size)) = (key, signature_size) {
        let advice = reserve_advice(signature_size as usize);
        if let Some(asked) = asked
            && signature_size > to_number(asked)
        {
            return Err(signing_refused(
                "too-large",
                &format!(
                    "the key's signature takes up to {} bytes and {} were asked for: {advice}",
                    crate::number_text(signature_size),
                    js_text(asked)
                ),
            ));
        }
        if signature_size > LARGEST_ROOM {
            return Err(signing_refused(
                "too-large",
                &format!(
                    "the key's signature takes up to {} bytes: {advice}",
                    crate::number_text(signature_size)
                ),
            ));
        }
    }
    if let Some(asked) = asked {
        return Ok(Some(asked.clone()));
    }
    let least = timestamp_authority.map(|_| TIMESTAMPED_ROOM);
    let Some(signature_size) = signature_size else { return Ok(least.map(|n| json!(n))) };
    let needed = if timestamp_authority.is_some() {
        signature_size + token_size.unwrap_or(TOKEN_ALLOWANCE) + TOKEN_ATTRIBUTE_BYTES
    } else {
        signature_size
    };
    let room = LARGEST_ROOM.min(rounded_up(needed));
    Ok(if room > least.unwrap_or(ENGINE_DEFAULT_ROOM) { Some(room) } else { least }
        .map(|n| json!(n)))
}

/// `reserveAdvice`: the room to prepare with for a CMS of `size` bytes, as
/// the advice a refusal gives.
pub fn reserve_advice(size: usize) -> String {
    let room = rounded_up(size as f64);
    if room > LARGEST_ROOM {
        "that is more than a signature may reserve".into()
    } else {
        format!("pass `contentsSizeBytes: {}`", crate::number_text(room))
    }
}

fn rounded_up(size: f64) -> f64 {
    (size / ROOM_STEP).ceil() * ROOM_STEP
}

/// `declaredSize`: a CMS key's `maxCmsBytes`, checked.
fn declared_size(signer: &CmsSigner) -> Result<Option<f64>, Error> {
    let Some(size) = signer.max_cms_bytes else { return Ok(None) };
    if size.fract() != 0.0 || !size.is_finite() || size < 1.0 || size > LARGEST_ROOM {
        return Err(Error::engine(
            "InvalidArg",
            format!(
                "maxCmsBytes must be a whole number of bytes from 1 to {}",
                crate::number_text(LARGEST_ROOM)
            ),
        )
        .with("details", json!({ "field": "maxCmsBytes" })));
    }
    Ok(Some(size))
}

/// `measuredSize`: the size of the CMS `key` makes, stating `claims`, with
/// the longest signature it gives: the key itself isn't asked. `None` when its
/// certificate doesn't say how long that is.
fn measured_size(
    key: &RawSigner,
    profile: Profile,
    claims: Option<&[u8]>,
) -> Result<Option<f64>, Error> {
    let Some(signature_length) = longest_signature_of(key)? else { return Ok(None) };
    let signing_time = match profile {
        // `new Date().toISOString()`, which throws past the `Date` range.
        Profile::Pkcs7 => Some(
            crate::der::iso_string(epdf_kernel::rt::now())
                .ok_or_else(|| Error::named("RangeError", "Invalid time value"))?,
        ),
        Profile::CadesB => None,
    };
    let size = detached_cms_size(
        key.hash,
        profile,
        &key.certificate_chain,
        key.algorithm,
        signature_length,
        signing_time.as_deref(),
        claims,
    )?;
    Ok(Some(size as f64))
}

/// `longestSignatureOf`: the longest signature `key` returns, as a raw
/// signer returns it: an RSA key's modulus length, an ECDSA key's two
/// numbers. Read from the signer's certificate, as pkijs's `parsedKey` reads
/// it: an RSA key under `rsaEncryption` or `RSASSA-PSS`, an EC key on a
/// curve pkijs names, as an uncompressed point.
fn longest_signature_of(key: &RawSigner) -> Result<Option<usize>, Error> {
    let Some(certificate) = key.certificate_chain.first() else { return Ok(None) };
    let spki = Certificate::from_ber(certificate)?.spki;
    let algorithm = spki.algorithm.oid.as_str();
    if algorithm == oids::RSA_ENCRYPTION || algorithm == oids::RSA_PSS {
        // `RSAPublicKey`: a SEQUENCE of the modulus and the exponent.
        let modulus = crate::der::from_ber(&spki.key)
            .filter(|n| n.is_sequence() && n.children.len() == 2)
            .and_then(|n| n.children.first().cloned())
            .filter(|m| m.is_universal(2));
        // A DER integer carries a leading zero when its first bit is set.
        return Ok(modulus.map(|m| match m.content.first() {
            Some(0) => m.content.len() - 1,
            _ => m.content.len(),
        }));
    }
    if algorithm == oids::EC_PUBLIC_KEY {
        let curve = spki.algorithm.params.as_ref().and_then(|p| p.oid());
        let size = match curve.as_deref() {
            Some("1.2.840.10045.3.1.7" | "1.3.36.3.3.2.8.1.1.7") => 32,
            Some("1.3.132.0.34" | "1.3.36.3.3.2.8.1.1.11") => 48,
            Some("1.3.132.0.35") => 66,
            Some("1.3.36.3.3.2.8.1.1.13") => 64,
            _ => return Ok(None),
        };
        // Each of the two numbers takes the size of a point's coordinate on
        // the key's curve; pkijs reads only an uncompressed point.
        let point = &spki.key;
        if point.first() != Some(&4) || point.len() != size * 2 + 1 {
            return Ok(None);
        }
        return Ok(Some(size * 2));
    }
    Ok(None)
}

/// `ToNumber` of the room a caller passed, for the comparison `roomFor`
/// makes with it.
fn to_number(value: &Value) -> f64 {
    match value {
        Value::Null => 0.0,
        Value::Bool(b) => f64::from(u8::from(*b)),
        Value::Number(n) => n.as_f64().unwrap_or(f64::NAN),
        Value::String(s) => string_to_number(s),
        // `ToPrimitive` of an array is its `join(",")`.
        Value::Array(items) => match items.as_slice() {
            [] => 0.0,
            [item] if !item.is_boolean() => to_number(item),
            _ => f64::NAN,
        },
        Value::Object(_) => f64::NAN,
    }
}

/// `StringToNumber`: a decimal literal, `Infinity`, or a `0x`, `0o` or
/// `0b` integer, trimmed of JavaScript's white space; NaN otherwise.
fn string_to_number(text: &str) -> f64 {
    let text = text.trim_matches(epdf_kernel::mirror::is_js_white_space);
    if text.is_empty() {
        return 0.0;
    }
    for (prefix, radix) in [("0x", 16), ("0X", 16), ("0o", 8), ("0O", 8), ("0b", 2), ("0B", 2)] {
        if let Some(digits) = text.strip_prefix(prefix) {
            if digits.is_empty() || !digits.chars().all(|c| c.is_digit(radix)) {
                return f64::NAN;
            }
            return digits.chars().fold(0.0, |n, c| {
                n * f64::from(radix) + f64::from(c.to_digit(radix).unwrap_or(0))
            });
        }
    }
    let unsigned = text.strip_prefix(['+', '-']).unwrap_or(text);
    if unsigned == "Infinity" {
        return if text.starts_with('-') { f64::NEG_INFINITY } else { f64::INFINITY };
    }
    // Rust's parser also takes `inf` and `NaN`, which JavaScript does not.
    if !unsigned.bytes().all(|b| b.is_ascii_digit() || b".eE+-".contains(&b)) {
        return f64::NAN;
    }
    text.parse().unwrap_or(f64::NAN)
}

/// The room a caller passed, as a template string prints it.
fn js_text(value: &Value) -> String {
    match value {
        Value::Number(n) => crate::number_text(n.as_f64().unwrap_or(f64::NAN)),
        Value::String(s) => s.clone(),
        Value::Null => "null".into(),
        Value::Bool(b) => b.to_string(),
        // `Array.prototype.join`: null members print empty.
        Value::Array(items) => items
            .iter()
            .map(|v| if v.is_null() { String::new() } else { js_text(v) })
            .collect::<Vec<_>>()
            .join(","),
        Value::Object(_) => "[object Object]".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::to_number;
    use serde_json::json;

    #[test]
    fn a_room_passed_as_another_type_compares_as_javascript_converts_it() {
        let cases = [
            (json!(null), 0.0),
            (json!(true), 1.0),
            (json!(" 12\n"), 12.0),
            (json!(""), 0.0),
            (json!("0x10"), 16.0),
            (json!("0b101"), 5.0),
            (json!("1e3"), 1000.0),
            (json!(".5"), 0.5),
            (json!("-Infinity"), f64::NEG_INFINITY),
            (json!([]), 0.0),
            (json!(["7"]), 7.0),
        ];
        for (value, expected) in cases {
            assert_eq!(to_number(&value), expected, "{value}");
        }
        for value in
            [json!("inf"), json!("NaN"), json!("0x"), json!("12px"), json!([1, 2]), json!({})]
        {
            assert!(to_number(&value).is_nan(), "{value}");
        }
    }
}
