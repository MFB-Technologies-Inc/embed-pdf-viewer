//! `cms/claims.ts`: what the holder of a signing key states inside the
//! signature, the claimed attributes of `signer-attributes-v2` (ETSI EN 319
//! 122-1 §5.2.6.1), one of the signed attributes.
//!
//! ```text
//! SignerAttributeV2 ::= SEQUENCE {
//!     claimedAttributes     [0] EXPLICIT SEQUENCE OF Attribute OPTIONAL,
//!     certifiedAttributesV2 [1] EXPLICIT ... OPTIONAL,
//!     signedAssertions      [2] EXPLICIT ... OPTIONAL }
//! Attribute ::= SEQUENCE { type OBJECT IDENTIFIER, values SET OF ANY }
//! ```
//!
//! A claim is the signer's word. The signature proves that the key signed
//! it, and nothing here or in a verdict checks that it is true.
//!
//! A signing server may compare the bytes it is asked to sign with the ones
//! it expects, so the bytes written for the same claims must stay the same:
//! the claims in the order given, and the values of one claim in the order
//! DER gives a set.

use std::collections::HashSet;

use epdf_kernel::Error;
use serde_json::{Value, json};

use crate::cms::der_order;
use crate::der::{decode_text, der_problem, text_encoding};
use crate::oids;
use crate::parse::{ParseError, bytes_json};
use crate::splice::{children_of, encode_element, read_element};

/// `ClaimedAttribute`: one fact the holder of a key states inside a
/// signature: what kind it is, and its value or values. Stated, not
/// verified.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClaimedAttribute {
    /// The kind of fact, as a dotted object identifier.
    pub oid: String,
    /// Its value or values, each one DER element.
    pub values: Vec<Vec<u8>>,
}

impl ClaimedAttribute {
    pub fn to_json(&self) -> Value {
        json!({
            "oid": self.oid,
            "values": self.values.iter().map(|v| bytes_json(v)).collect::<Vec<_>>(),
        })
    }
}

/// `ClaimedAttributesProblem`: why the facts in a signature can't be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClaimedAttributesProblem {
    /// One kind, or the whole list, is there twice, so nobody can tell which
    /// one counts.
    Repeated,
    /// They aren't written the way the standard says.
    Unreadable,
}

impl ClaimedAttributesProblem {
    pub fn name(self) -> &'static str {
        match self {
            ClaimedAttributesProblem::Repeated => "repeated",
            ClaimedAttributesProblem::Unreadable => "unreadable",
        }
    }
}

/// The kind of fact [`claimed_email_address`] states (PKCS #9
/// `emailAddress`).
pub const EMAIL_ADDRESS_OID: &str = oids::EMAIL_ADDRESS;

const OBJECT_IDENTIFIER: u8 = 0x06;
const OCTET_STRING: u8 = 0x04;
const UTF8_STRING: u8 = 0x0c;
const IA5_STRING: u8 = 0x16;
const SEQUENCE: u8 = 0x30;
const SET: u8 = 0x31;
/// `[0]` explicit.
const CLAIMED: u8 = 0xa0;

/// The most octets of an object identifier that are written or read; one
/// made from a UUID has 20. A number of any size is slow to read, and the
/// file with it may come from anyone.
const LONGEST_IDENTIFIER: usize = 256;

/// The longest address the standard's type takes (PKCS #9,
/// `pkcs-9-ub-emailAddress`).
const LONGEST_EMAIL_ADDRESS: usize = 255;

fn invalid(message: impl Into<String>, field: &str) -> Error {
    Error::engine("InvalidArg", message.into()).with("details", json!({ "field": field }))
}

/// `claimedEmailAddress`: an email address, in the type other software knows
/// it by. That type holds ASCII only: state another address with
/// [`claimed_text`]. `InvalidArg` for one it can't hold.
pub fn claimed_email_address(email: &str) -> Result<ClaimedAttribute, Error> {
    if email.is_empty() {
        return Err(invalid("the email address is empty", "email"));
    }
    if !email.bytes().all(|b| (0x20..=0x7e).contains(&b)) {
        return Err(invalid(
            "a claimed email address holds ASCII characters only; state this one with `claimedText()` and an OID of your own",
            "email",
        ));
    }
    if email.len() > LONGEST_EMAIL_ADDRESS {
        return Err(invalid(
            format!("an email address takes up to {LONGEST_EMAIL_ADDRESS} characters"),
            "email",
        ));
    }
    Ok(ClaimedAttribute {
        oid: EMAIL_ADDRESS_OID.into(),
        values: vec![encode_element(IA5_STRING, email.as_bytes())],
    })
}

/// `claimedText`: a text of the kind `oid` names. `InvalidArg` for an empty
/// text, or an `oid` that isn't one. Upstream also refuses half of a
/// surrogate pair (`the text is not valid Unicode`), which a `&str` can't
/// hold: a host whose strings can refuses it before it converts one.
pub fn claimed_text(oid: &str, text: &str) -> Result<ClaimedAttribute, Error> {
    object_identifier(oid, "oid")?;
    if text.is_empty() {
        return Err(invalid("the text is empty", "text"));
    }
    Ok(ClaimedAttribute {
        oid: oid.into(),
        values: vec![encode_element(UTF8_STRING, text.as_bytes())],
    })
}

/// `claimedBytes`: bytes of the kind `oid` names, such as the fingerprint of
/// a record. `InvalidArg` for no bytes, or an `oid` that isn't one.
pub fn claimed_bytes(oid: &str, bytes: &[u8]) -> Result<ClaimedAttribute, Error> {
    object_identifier(oid, "oid")?;
    if bytes.is_empty() {
        return Err(invalid("there are no bytes", "bytes"));
    }
    Ok(ClaimedAttribute { oid: oid.into(), values: vec![encode_element(OCTET_STRING, bytes)] })
}

/// `claimedTextOf`: the text a fact states, or `None` when it doesn't state
/// exactly one text.
pub fn claimed_text_of(attribute: &ClaimedAttribute) -> Option<String> {
    let (tag, content) = only_value_of(attribute)?;
    decode_text(text_encoding(tag)?, content)
}

/// `claimedBytesOf`: the bytes a fact states, or `None` when it doesn't
/// state exactly one value of bytes.
pub fn claimed_bytes_of(attribute: &ClaimedAttribute) -> Option<Vec<u8>> {
    let (tag, content) = only_value_of(attribute)?;
    (tag == OCTET_STRING).then(|| content.to_vec())
}

fn only_value_of(attribute: &ClaimedAttribute) -> Option<(u8, &[u8])> {
    let [value] = &attribute.values[..] else { return None };
    let element = read_element(value, 0, value.len()).ok()?;
    Some((element.tag, &value[element.content_start..element.content_end]))
}

/// `claimsAttributeDer`: the DER of the signed attribute that states
/// `claims`, or `None` when there are none: the standard has no empty one.
/// `InvalidArg` for claims that can't be written.
pub fn claims_attribute_der(claims: &[ClaimedAttribute]) -> Result<Option<Vec<u8>>, Error> {
    if claims.is_empty() {
        return Ok(None);
    }
    let mut seen = HashSet::new();
    let mut attributes = Vec::new();
    for (index, ClaimedAttribute { oid, values }) in claims.iter().enumerate() {
        let at = format!("claimedAttributes[{index}]");
        let mut attribute = object_identifier(oid, &format!("{at}.oid"))?;
        if !seen.insert(oid) {
            return Err(invalid(
                format!("'{oid}' is stated twice: give one claimed attribute all its values"),
                &format!("{at}.oid"),
            ));
        }
        if values.is_empty() {
            return Err(invalid(
                format!("the claimed attribute '{oid}' has no value"),
                &format!("{at}.values"),
            ));
        }
        for (value_index, value) in values.iter().enumerate() {
            if let Some(problem) = der_problem(value) {
                return Err(invalid(
                    format!(
                        "a value of the claimed attribute '{oid}' is not one DER element: {problem}"
                    ),
                    &format!("{at}.values[{value_index}]"),
                ));
            }
        }
        let mut set: Vec<&[u8]> = values.iter().map(Vec::as_slice).collect();
        set.sort_by(|a, b| der_order(a, b));
        attribute.extend(encode_element(SET, &set.concat()));
        attributes.extend(encode_element(SEQUENCE, &attribute));
    }
    let claimed = encode_element(CLAIMED, &encode_element(SEQUENCE, &attributes));
    let mut attribute = object_identifier(oids::SIGNER_ATTRIBUTES_V2, "oid")?;
    attribute.extend(encode_element(SET, &encode_element(SEQUENCE, &claimed)));
    Ok(Some(encode_element(SEQUENCE, &attribute)))
}

/// `readClaims`: the facts a signature states, from the values of each
/// `signer-attributes-v2` among its signed attributes, as they were written.
/// Facts that can't be read never fail the signature that holds them: they
/// are left out, with the reason.
pub fn read_claims(
    attributes: &[Vec<Vec<u8>>],
) -> (Vec<ClaimedAttribute>, Option<ClaimedAttributesProblem>) {
    let none = |problem| (Vec::new(), Some(problem));
    let value = match attributes {
        [] => return (Vec::new(), None),
        [values] => match &values[..] {
            [] => return none(ClaimedAttributesProblem::Unreadable),
            [value] => value,
            _ => return none(ClaimedAttributesProblem::Repeated),
        },
        _ => return none(ClaimedAttributesProblem::Repeated),
    };
    let Ok(claims) = claims_in(value) else {
        return none(ClaimedAttributesProblem::Unreadable);
    };
    let mut kinds = HashSet::new();
    if !claims.iter().all(|claim| kinds.insert(&claim.oid)) {
        return none(ClaimedAttributesProblem::Repeated);
    }
    (claims, None)
}

/// `claimsIn`: the claims in one `SignerAttributeV2`.
fn claims_in(bytes: &[u8]) -> Result<Vec<ClaimedAttribute>, ParseError> {
    let unexpected = |what: &str| ParseError::Cms {
        reason: "malformed",
        message: format!("signer-attributes-v2 has {what}"),
    };
    let root = read_element(bytes, 0, bytes.len())?;
    if root.tag != SEQUENCE {
        return Err(unexpected("no sequence"));
    }
    let members = children_of(bytes, &root)?;
    let claimed: Vec<_> = members.iter().filter(|member| member.tag == CLAIMED).collect();
    let list = match claimed[..] {
        [] => return Ok(Vec::new()),
        [claimed] => match children_of(bytes, claimed)?[..] {
            [list] if list.tag == SEQUENCE => list,
            _ => return Err(unexpected("no list of claims")),
        },
        _ => return Err(unexpected("two lists of claims")),
    };
    let not_a_claim = || unexpected("a claim that is not a type with its values");
    let read = |attribute| {
        let members = children_of(bytes, attribute)?;
        let [kind, set] = members[..] else { return Err(not_a_claim()) };
        if kind.tag != OBJECT_IDENTIFIER || set.tag != SET {
            return Err(not_a_claim());
        }
        let values: Vec<Vec<u8>> =
            children_of(bytes, &set)?.iter().map(|v| bytes[v.start..v.end].to_vec()).collect();
        if values.is_empty() {
            return Err(unexpected("a claim with no value"));
        }
        let oid = dotted_identifier(&bytes[kind.content_start..kind.content_end])?;
        Ok(ClaimedAttribute { oid, values })
    };
    children_of(bytes, &list)?
        .iter()
        .map(
            |attribute| {
                if attribute.tag == SEQUENCE { read(attribute) } else { Err(not_a_claim()) }
            },
        )
        .collect()
}

/// `objectIdentifier`: the DER of a dotted object identifier (X.690, 8.19).
/// A number in it can be larger than an integer type holds: one made from a
/// UUID is 128 bits long. `InvalidArg` for a text that isn't one, or is too
/// long.
fn object_identifier(oid: &str, field: &str) -> Result<Vec<u8>, Error> {
    let too_long =
        || invalid(format!("an object identifier takes up to {LONGEST_IDENTIFIER} bytes"), field);
    // An octet is at most four characters of the text, as in `.127`: a
    // longer text can't fit. Upstream counts UTF-16 units.
    if oid.encode_utf16().nth(LONGEST_IDENTIFIER * 4).is_some() {
        return Err(too_long());
    }
    let mut octets = Vec::new();
    let mut numbers = oid.split('.');
    let root = match numbers.next() {
        Some("0") => Some(0),
        Some("1") => Some(1),
        Some("2") => Some(2),
        _ => None,
    };
    let is_number = |text: &str| {
        text == "0"
            || (!text.starts_with('0')
                && !text.is_empty()
                && text.bytes().all(|b| b.is_ascii_digit()))
    };
    let is_one = match (root, numbers.next()) {
        // Under the roots 0 and 1 the second number goes up to 39: the two
        // share the first octets.
        (Some(root), Some(second))
            if is_number(second)
                && (root == 2 || second.parse::<u8>().is_ok_and(|second| second <= 39)) =>
        {
            octets.extend(base_128(second, root * 40));
            numbers.all(|number| {
                let is_number = is_number(number);
                if is_number {
                    octets.extend(base_128(number, 0));
                }
                is_number
            })
        }
        _ => false,
    };
    if !is_one {
        return Err(invalid(
            format!("'{oid}' is not an object identifier such as '1.2.840.113549.1.9.1'"),
            field,
        ));
    }
    if octets.len() > LONGEST_IDENTIFIER {
        return Err(too_long());
    }
    Ok(encode_element(OBJECT_IDENTIFIER, &octets))
}

/// A decimal number plus `added`, in groups of seven bits, the high bit set
/// on every one but the last.
fn base_128(digits: &str, added: u32) -> Vec<u8> {
    // The groups from the least one up.
    let mut groups = vec![0u8];
    let mut add = |times: u32, mut carry: u32| {
        for group in &mut groups {
            carry += u32::from(*group) * times;
            *group = (carry & 0x7f) as u8;
            carry >>= 7;
        }
        while carry > 0 {
            groups.push((carry & 0x7f) as u8);
            carry >>= 7;
        }
    };
    for digit in digits.bytes() {
        add(10, u32::from(digit - b'0'));
    }
    add(1, added);
    for group in &mut groups[1..] {
        *group |= 0x80;
    }
    groups.reverse();
    groups
}

/// The decimal text of a number in groups of seven bits, the greatest first.
fn decimal(groups: &[u8]) -> String {
    // The digits from the least one up.
    let mut digits = vec![0u8];
    for group in groups {
        let mut carry = u32::from(group & 0x7f);
        for digit in &mut digits {
            carry += u32::from(*digit) * 128;
            *digit = (carry % 10) as u8;
            carry /= 10;
        }
        while carry > 0 {
            digits.push((carry % 10) as u8);
            carry /= 10;
        }
    }
    digits.iter().rev().map(|digit| char::from(b'0' + digit)).collect()
}

/// `dottedIdentifier`: the dotted form of an object identifier's content.
fn dotted_identifier(content: &[u8]) -> Result<String, ParseError> {
    let malformed = || ParseError::Cms {
        reason: "malformed",
        message: "an object identifier is not one".into(),
    };
    // Each number ends at the first octet without the high bit.
    if content.len() > LONGEST_IDENTIFIER || content.last().is_none_or(|last| last & 0x80 != 0) {
        return Err(malformed());
    }
    let numbers: Vec<&[u8]> = content.split_inclusive(|octet| octet & 0x80 == 0).collect();
    // A number that starts with an empty group of bits has a shorter form.
    if numbers.iter().any(|number| number[0] == 0x80) {
        return Err(malformed());
    }
    let mut dotted = match *numbers[0] {
        [first @ 0..80] => format!("{}.{}", first / 40, first % 40),
        [first] => format!("2.{}", first - 80),
        ref long => {
            // 80 less, borrowed from the groups above.
            let mut groups: Vec<u8> = long.iter().map(|octet| octet & 0x7f).collect();
            let mut borrow = 80;
            for group in groups.iter_mut().rev() {
                let short = *group < borrow;
                *group = if short { *group + 128 - borrow } else { *group - borrow };
                borrow = u8::from(short);
            }
            format!("2.{}", decimal(&groups))
        }
    };
    for number in &numbers[1..] {
        dotted.push('.');
        dotted.push_str(&decimal(number));
    }
    Ok(dotted)
}

#[cfg(test)]
mod tests {
    use super::{base_128, decimal, dotted_identifier, object_identifier};

    #[test]
    fn a_number_reads_back_whatever_its_size() {
        let seeds = [0u128, 1, 9, 39, 47, 48, 79, 80, 127, 128, 16_383, 16_384, u128::MAX];
        for number in seeds.into_iter().chain((0..128).map(|bit| 1u128 << bit)) {
            let text = number.to_string();
            assert_eq!(decimal(&base_128(&text, 0)), text);
            if let Some(more) = number.checked_add(80) {
                assert_eq!(decimal(&base_128(&text, 80)), more.to_string());
            }
        }
    }

    #[test]
    fn every_first_number_reads_back() {
        for root in 0..3 {
            for second in 0..if root < 2 { 40 } else { 40_000 } {
                let oid = format!("{root}.{second}.5");
                let der = object_identifier(&oid, "oid").unwrap();
                assert_eq!(dotted_identifier(&der[2..]).unwrap(), oid);
            }
        }
    }
}
