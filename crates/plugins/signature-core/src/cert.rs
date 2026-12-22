//! X.509 certificates as `pkijs.Certificate` reads them: enough of the TBS
//! for names, validity, the key, the extensions the chain engine consults,
//! and the signature.

use epdf_kernel::Error;
use unicode_normalization::UnicodeNormalization as _;

use crate::der::{self, Node};
use crate::oids;

/// An `AlgorithmIdentifier`.
#[derive(Clone, Debug, PartialEq)]
pub struct AlgId {
    pub oid: String,
    pub params: Option<Node>,
}

impl AlgId {
    pub fn read(node: &Node) -> Option<AlgId> {
        if !node.is_sequence() {
            return None;
        }
        let oid = node.children.first()?.oid()?;
        Some(AlgId { oid, params: node.children.get(1).cloned() })
    }

    /// pkijs's `AlgorithmIdentifier.toSchema()`: the OID and, when present,
    /// the parameters.
    pub fn encode(&self) -> Vec<u8> {
        let mut members = vec![der::oid(&self.oid)];
        if let Some(params) = &self.params {
            members.push(params.raw.clone());
        }
        der::sequence(&members)
    }
}

/// A distinguished name: its attributes flattened across the RDN SETs, as
/// `RelativeDistinguishedNames.typesAndValues` holds them.
#[derive(Clone, Debug, PartialEq)]
pub struct Name {
    pub raw: Vec<u8>,
    pub attributes: Vec<(String, Node)>,
}

impl Name {
    pub fn read(node: &Node) -> Option<Name> {
        if !node.is_sequence() {
            return None;
        }
        let mut attributes = Vec::new();
        for rdn in &node.children {
            if !rdn.is_set() {
                return None;
            }
            for pair in &rdn.children {
                if !pair.is_sequence() || pair.children.len() < 2 {
                    return None;
                }
                attributes.push((pair.children[0].oid()?, pair.children[1].clone()));
            }
        }
        Some(Name { raw: node.raw.clone(), attributes })
    }

    /// `RelativeDistinguishedNames.isEqual`: pairwise, a string compared after
    /// `stringPrep` (trimmed, inner spaces collapsed, lower-cased), anything
    /// else by its encoding. pkijs compares the prepared strings with
    /// `localeCompare`, which holds a composed and a decomposed spelling
    /// equal and passes over the code points collation ignores, so they are
    /// compared in NFC without those code points ([`COLLATION_IGNORABLE`]).
    pub fn is_equal(&self, other: &Name) -> bool {
        #[cfg(feature = "harness")]
        crate::issuers::counted::bump(|c| c.names_compared += 1);
        self.attributes.len() == other.attributes.len()
            && self.attributes.iter().zip(&other.attributes).all(|((ta, va), (tb, vb))| {
                if ta != tb || va.is_string() != vb.is_string() {
                    return false;
                }
                match (va.text(), vb.text()) {
                    (Some(a), Some(b)) => collated(&a) == collated(&b),
                    _ => va.raw == vb.raw,
                }
            })
    }
}

/// A string as `localeCompare` compares it after `stringPrep`: the code
/// points collation ignores dropped, then NFC.
fn collated(text: &str) -> String {
    string_prep(text).chars().filter(|c| !collation_ignorable(*c)).nfc().collect()
}

/// The code points `localeCompare` passes over, as inclusive ranges: those
/// for which `("a" + c + "b").localeCompare("ab")` is `0` in Node 26.13.1
/// (ICU 78.3, root collation). Most are `Default_Ignorable_Code_Point`, such
/// as U+00AD SOFT HYPHEN and U+200B ZERO WIDTH SPACE; the rest are controls
/// and marks the root collation gives no weight.
#[rustfmt::skip]
const COLLATION_IGNORABLE: &[(u32, u32)] = &[
    (0x0000, 0x0008), (0x000E, 0x001F), (0x007F, 0x0084), (0x0086, 0x009F), (0x00AD, 0x00AD),
    (0x034F, 0x034F), (0x0488, 0x0489), (0x0591, 0x05AF), (0x05BD, 0x05BD), (0x05C4, 0x05C5),
    (0x0600, 0x0605), (0x0610, 0x061A), (0x061C, 0x061C), (0x0640, 0x0640), (0x06D6, 0x06DD),
    (0x06DF, 0x06E4), (0x06E7, 0x06E8), (0x06EA, 0x06ED), (0x070F, 0x070F), (0x0740, 0x0740),
    (0x0743, 0x0744), (0x0747, 0x074A), (0x07FA, 0x07FA), (0x0890, 0x0891), (0x0898, 0x089D),
    (0x08CA, 0x08E2), (0x08EA, 0x08EF), (0x08F3, 0x08F3), (0x0951, 0x0952), (0x0F18, 0x0F19),
    (0x0F35, 0x0F35), (0x0F37, 0x0F37), (0x0F3E, 0x0F3F), (0x0F86, 0x0F87), (0x0FC6, 0x0FC6),
    (0x17B4, 0x17B5), (0x17D3, 0x17D3), (0x180A, 0x180F), (0x1A7F, 0x1A7F), (0x1B6B, 0x1B73),
    (0x1CD0, 0x1CE8), (0x1CF4, 0x1CF4), (0x1CF7, 0x1CF9), (0x200B, 0x200F), (0x202A, 0x202E),
    (0x2060, 0x2064), (0x2066, 0x206F), (0x2D7F, 0x2D7F), (0xA670, 0xA672), (0xA8E0, 0xA8F1),
    (0xFE00, 0xFE0F), (0xFE21, 0xFE21), (0xFE23, 0xFE26), (0xFE28, 0xFE28), (0xFE2A, 0xFE2D),
    (0xFE2F, 0xFE2F), (0xFE73, 0xFE73), (0xFEFF, 0xFEFF), (0xFFF9, 0xFFFB), (0x102E0, 0x102E0),
    (0x10EFB, 0x10EFB), (0x10EFD, 0x10EFF), (0x110BD, 0x110BD), (0x110CD, 0x110CD),
    (0x11366, 0x1136C), (0x11370, 0x11374), (0x113E1, 0x113E2), (0x13430, 0x13440),
    (0x13447, 0x13455), (0x16FE4, 0x16FE4), (0x1BCA0, 0x1BCA3), (0x1CF00, 0x1CF2D),
    (0x1CF30, 0x1CF46), (0x1D165, 0x1D169), (0x1D16D, 0x1D182), (0x1D185, 0x1D18B),
    (0x1D1AA, 0x1D1AD), (0x1D242, 0x1D244), (0x1DA00, 0x1DA36), (0x1DA3B, 0x1DA6C),
    (0x1DA75, 0x1DA75), (0x1DA84, 0x1DA84), (0x1DA9B, 0x1DA9F), (0x1DAA1, 0x1DAAF),
    (0x1E8D0, 0x1E8D6), (0xE0001, 0xE0001), (0xE0020, 0xE007F), (0xE0100, 0xE01EF),
];

fn collation_ignorable(c: char) -> bool {
    let c = u32::from(c);
    COLLATION_IGNORABLE
        .binary_search_by(|&(first, last)| {
            if last < c {
                std::cmp::Ordering::Less
            } else if first > c {
                std::cmp::Ordering::Greater
            } else {
                std::cmp::Ordering::Equal
            }
        })
        .is_ok()
}

/// pkijs's `stringPrep`.
pub fn string_prep(input: &str) -> String {
    let mut out = String::new();
    let mut space = false;
    for c in input.trim().chars() {
        if c == ' ' {
            space = true;
        } else {
            if space {
                out.push(' ');
                space = false;
            }
            out.push(c);
        }
    }
    out.to_lowercase()
}

#[derive(Clone, Debug, PartialEq)]
pub struct Spki {
    pub raw: Vec<u8>,
    pub algorithm: AlgId,
    pub key: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Extension {
    pub oid: String,
    pub critical: bool,
    pub value: Vec<u8>,
}

impl Extension {
    /// `extension.parsedValue`: null only when the value is not BER.
    pub fn parsed(&self) -> Option<Node> {
        der::from_ber(&self.value)
    }
}

/// `AuthorityKeyIdentifier`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Aki {
    pub key_identifier: Option<Vec<u8>>,
    pub authority_cert_issuer: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Certificate {
    pub raw: Vec<u8>,
    pub tbs: Vec<u8>,
    pub serial: Vec<u8>,
    pub issuer: Name,
    pub subject: Name,
    pub not_before: f64,
    pub not_after: f64,
    pub spki: Spki,
    pub extensions: Option<Vec<Extension>>,
    pub signature_algorithm: AlgId,
    pub signature: Vec<u8>,
}

impl Certificate {
    /// A certificate from its decoded element; `None` where pkijs's schema
    /// check would fail.
    pub fn read(node: &Node) -> Option<Certificate> {
        if !node.is_sequence() || node.children.len() < 3 {
            return None;
        }
        let tbs = &node.children[0];
        let signature_algorithm = AlgId::read(&node.children[1])?;
        let signature_value = &node.children[2];
        if !tbs.is_sequence() || !signature_value.is_universal(der::BIT_STRING) {
            return None;
        }
        let mut members = tbs.children.iter().peekable();
        if members.peek().is_some_and(|m| m.is_context(0)) {
            members.next();
        }
        let serial = members.next().filter(|n| n.is_universal(der::INTEGER))?.content.clone();
        AlgId::read(members.next()?)?;
        let issuer = Name::read(members.next()?)?;
        let validity = members.next().filter(|n| n.is_sequence())?;
        let not_before = validity.children.first()?.time()?;
        let not_after = validity.children.get(1)?.time()?;
        let subject = Name::read(members.next()?)?;
        let spki_node = members.next().filter(|n| n.is_sequence())?;
        let spki = Spki {
            raw: spki_node.raw.clone(),
            algorithm: AlgId::read(spki_node.children.first()?)?,
            key: spki_node.children.get(1).filter(|n| n.is_universal(der::BIT_STRING))?.bits(),
        };
        let mut extensions = None;
        for member in members {
            if member.is_context(3) {
                let list = member.children.first().filter(|n| n.is_sequence())?;
                let mut out = Vec::new();
                for ext in &list.children {
                    let oid = ext.children.first()?.oid()?;
                    let (critical, value) = match ext.children.get(1) {
                        Some(b) if b.is_universal(1) => {
                            (b.content.first().is_some_and(|&v| v != 0), ext.children.get(2)?)
                        }
                        Some(v) => (false, v),
                        None => return None,
                    };
                    // pkijs's schema names a primitive OCTET STRING.
                    if !value.is_octet_string() || value.constructed {
                        return None;
                    }
                    out.push(Extension { oid, critical, value: value.content.clone() });
                }
                extensions = Some(out);
            }
        }
        Some(Certificate {
            raw: node.raw.clone(),
            tbs: tbs.raw.clone(),
            serial,
            issuer,
            subject,
            not_before,
            not_after,
            spki,
            extensions,
            signature_algorithm,
            signature: signature_value.bits(),
        })
    }

    /// `pkijs.Certificate.fromBER(der)`, errors and all.
    pub fn from_ber(bytes: &[u8]) -> Result<Certificate, Error> {
        let not_ber = || {
            Error::named(
                "AsnError",
                "Error during parsing of ASN.1 data. Data is not correct for 'Certificate'.",
            )
        };
        match crate::asn1js::from_ber(bytes) {
            crate::asn1js::Verdict::Accepted => {}
            crate::asn1js::Verdict::Refused => return Err(not_ber()),
            crate::asn1js::Verdict::Throws(error) => return Err(error),
        }
        let node = der::from_ber(bytes).ok_or_else(not_ber)?;
        Certificate::read(&node).ok_or_else(|| {
            Error::named("AsnError", "Cannot create 'Certificate' from ASN.1 object")
        })
    }

    pub fn extension(&self, oid: &str) -> Option<&Extension> {
        self.extensions.as_ref()?.iter().find(|e| e.oid == oid)
    }

    /// The subject key identifier's bytes, when the extension parses.
    pub fn subject_key_identifier(&self) -> Option<Vec<u8>> {
        let node = self.extension(oids::SUBJECT_KEY_IDENTIFIER)?.parsed()?;
        Some(node.octets())
    }

    /// `AuthorityKeyIdentifier`, when the extension parses as one.
    pub fn authority_key_identifier(&self) -> Option<Aki> {
        let node = self.extension(oids::AUTHORITY_KEY_IDENTIFIER)?.parsed()?;
        if !node.is_sequence() {
            return None;
        }
        let mut aki = Aki::default();
        for member in &node.children {
            match (member.class, member.tag) {
                (der::CONTEXT, 0) => aki.key_identifier = Some(member.octets()),
                (der::CONTEXT, 1) => aki.authority_cert_issuer = true,
                _ => {}
            }
        }
        Some(aki)
    }
}
