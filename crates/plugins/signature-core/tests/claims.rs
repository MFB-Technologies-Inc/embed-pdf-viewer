//! Upstream `packages/core/signature/test/cms/claims.test.ts` (#1285): what
//! a key holder states inside a signature, the bytes written, what is
//! refused, and what is read back. The vectors `core/signature-claims.json`
//! and `core/signature-stating.json` hold the TypeScript's own answers for
//! the same calls; these keep upstream's cases next to them, with the ones a
//! vector can't hold. The hostile inputs at the end are this crate's own.

use std::cell::RefCell;
use std::rc::Rc;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use epdf_kernel::Error;
use epdf_kernel::rt::{self, Promise};
use epdf_signature_core::claims::{
    ClaimedAttribute, ClaimedAttributesProblem, EMAIL_ADDRESS_OID, claimed_bytes, claimed_bytes_of,
    claimed_email_address, claimed_text, claimed_text_of, claims_attribute_der, read_claims,
};
use epdf_signature_core::cms::{BuildInput, RawAlgorithm, detached_cms_size};
use epdf_signature_core::der::der_problem;
use epdf_signature_core::parse::parse_cms_internal;
use epdf_signature_core::splice::{
    BerElement, add_unsigned_attribute, children_of, encode_element, read_element,
};
use epdf_signature_core::{
    Cryptography, Digest, Profile, RawSigner, build_detached_cms, parse_detached_cms,
    verify_cms_signature,
};
use rsa::pkcs8::DecodePrivateKey as _;
use rsa::{Pkcs1v15Sign, PrivateKey};
use serde_json::Value;

const UUID_OID: &str = "2.25.329800735698586629295641978511506172918";
/// The example arc of RFC 5612.
const EXAMPLE_OID: &str = "1.3.6.1.4.1.32473.1";
/// The signed attribute that states `marcus@example.com`.
const EMAIL: &str = "303406070400819532010131293027a0253023302106092a864886f70d010901\
                     311416126d6172637573406578616d706c652e636f6d";
/// The one that states the address and a fingerprint.
const EMAIL_AND_FINGERPRINT: &str = "3065060704008195320101315a3058a0563054302106092a864886f70d010901\
     311416126d6172637573406578616d706c652e636f6d302f06092b0601040181\
     fd590131220420000102030405060708090a0b0c0d0e0f101112131415161718\
     191a1b1c1d1e1f";

fn fixture(section: &str, name: &str, part: Option<&str>) -> Vec<u8> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../tooling/plugin-conformance/fixtures/signature/fixtures.json"
    );
    let json: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let value = match part {
        Some(part) => &json[section][name][part],
        None => &json[section][name],
    };
    STANDARD.decode(value.as_str().unwrap()).unwrap()
}

fn unhex(text: &str) -> Vec<u8> {
    (0..text.len()).step_by(2).map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap()).collect()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn block_on<T: 'static>(future: impl std::future::Future<Output = T> + 'static) -> T {
    let out: Rc<RefCell<Option<T>>> = Rc::default();
    let slot = out.clone();
    rt::spawn(async move {
        *slot.borrow_mut() = Some(future.await);
    });
    rt::run_until_stalled();
    out.borrow_mut().take().expect("the future settled")
}

fn digest() -> Vec<u8> {
    (0..32u8).map(|i| i.wrapping_mul(5).wrapping_add(1)).collect()
}

fn fingerprint() -> Vec<u8> {
    (0..32).collect()
}

fn claim(oid: &str, values: &[&[u8]]) -> ClaimedAttribute {
    ClaimedAttribute { oid: oid.into(), values: values.iter().map(|v| v.to_vec()).collect() }
}

/// The fixture leaf's key, stating `claims`; `asked` keeps what it signs.
fn signer(claims: Vec<ClaimedAttribute>, asked: Rc<RefCell<Vec<Vec<u8>>>>) -> RawSigner {
    let key = PrivateKey::from_pkcs8_der(&fixture("keys", "leaf", Some("pkcs8"))).unwrap();
    RawSigner {
        certificate_chain: vec![fixture("certs", "leaf", None)],
        algorithm: RawAlgorithm::RsaPkcs1,
        hash: Digest::Sha256,
        claimed_attributes: claims,
        sign: Rc::new(move |data: Vec<u8>| {
            asked.borrow_mut().push(data.clone());
            let hash = Digest::Sha256.hash(&data);
            Promise::resolved(key.sign(Pkcs1v15Sign::new::<sha2::Sha256>(), &hash).unwrap())
        }),
    }
}

fn build(profile: Profile, claims: Vec<ClaimedAttribute>) -> Result<Vec<u8>, Error> {
    block_on(build_detached_cms(BuildInput {
        digest: digest(),
        hash: Digest::Sha256,
        profile,
        signer: signer(claims, Rc::default()),
        signing_time: None,
    }))
}

fn cms_with(claims: Vec<ClaimedAttribute>) -> Vec<u8> {
    build(Profile::CadesB, claims).expect("the CMS builds")
}

fn signed_set(cms: &[u8]) -> Vec<u8> {
    parse_cms_internal(cms).unwrap().signer_info.signed_attributes_der()
}

/// The signed attributes of `cms`, each as its bytes.
fn signed_attributes(cms: &[u8]) -> Vec<String> {
    let set = signed_set(cms);
    let root = read_element(&set, 0, set.len()).unwrap();
    children_of(&set, &root).unwrap().iter().map(|at| hex(&set[at.start..at.end])).collect()
}

/// The input an `InvalidArg` names.
fn refused_field<T: std::fmt::Debug>(result: Result<T, Error>) -> String {
    let error = result.expect_err("refused");
    assert_eq!(error.code(), Some("InvalidArg"), "{error:?}");
    error.member("details").unwrap()["field"].as_str().unwrap().to_string()
}

// ── the bytes written ────────────────────────────────────────────────────────

// ts: packages/core/signature/test/cms/claims.test.ts:82
#[test]
fn an_email_address_54_bytes() {
    let claims = vec![claimed_email_address("marcus@example.com").unwrap()];
    let der = claims_attribute_der(&claims).unwrap().unwrap();
    assert_eq!((hex(&der).as_str(), der.len()), (EMAIL, 54));
    assert!(signed_attributes(&cms_with(claims)).contains(&EMAIL.to_string()));
}

// ts: packages/core/signature/test/cms/claims.test.ts:88
#[test]
fn an_email_address_and_a_fingerprint_103_bytes() {
    let claims = vec![
        claimed_email_address("marcus@example.com").unwrap(),
        claimed_bytes(EXAMPLE_OID, &fingerprint()).unwrap(),
    ];
    let der = claims_attribute_der(&claims).unwrap().unwrap();
    assert_eq!((hex(&der).as_str(), der.len()), (EMAIL_AND_FINGERPRINT, 103));
    assert!(signed_attributes(&cms_with(claims)).contains(&EMAIL_AND_FINGERPRINT.to_string()));
}

// ts: packages/core/signature/test/cms/claims.test.ts:97
#[test]
fn an_email_address_in_its_place_in_the_set() {
    for length in [6, 18, 110, 122, 200, 255] {
        let email = format!("{}@a.co", "x".repeat(length - 5));
        let claims = vec![claimed_email_address(&email).unwrap()];
        let cms = cms_with(claims.clone());
        let attributes = signed_attributes(&cms);
        assert_eq!(attributes.len(), 4);
        assert!(attributes.contains(&hex(&claims_attribute_der(&claims).unwrap().unwrap())));
        assert_eq!(der_problem(&signed_set(&cms)), None, "{length}");
        assert_eq!(verify_cms_signature(&cms), Cryptography::Valid);
        let parsed = parse_detached_cms(&cms).unwrap();
        assert_eq!(claimed_text_of(&parsed.claimed_attributes[0]), Some(email));
    }
}

// ts: packages/core/signature/test/cms/claims.test.ts:112
#[test]
fn claims_keep_their_order_and_the_values_of_one_go_in_the_order_of_a_set() {
    let der = claims_attribute_der(&[
        claim(UUID_OID, &[&[4, 1, 2], &[4, 1, 1]]),
        claimed_text(EXAMPLE_OID, "Finance").unwrap(),
    ])
    .unwrap()
    .unwrap();
    let der = hex(&der);
    assert!(der.contains("3106040101040102"), "{der}");
    assert!(der.find("040101") < der.find(&hex(b"Fin")));
}

// ts: packages/core/signature/test/cms/claims.test.ts:124
#[test]
fn the_key_is_given_bytes_that_hold_the_claims() {
    let asked: Rc<RefCell<Vec<Vec<u8>>>> = Rc::default();
    let claims = vec![claimed_email_address("marcus@example.com").unwrap()];
    block_on(build_detached_cms(BuildInput {
        digest: digest(),
        hash: Digest::Sha256,
        profile: Profile::CadesB,
        signer: signer(claims, asked.clone()),
        signing_time: None,
    }))
    .unwrap();
    assert_eq!(asked.borrow().len(), 1);
    assert!(hex(&asked.borrow()[0]).contains(EMAIL));
}

// ts: packages/core/signature/test/cms/claims.test.ts:136
#[test]
fn no_claims_or_an_empty_list_writes_no_attribute() {
    let internal = parse_cms_internal(&cms_with(Vec::new())).unwrap();
    let kinds: Vec<String> =
        internal.signer_info.signed_attrs.unwrap().into_iter().map(|a| a.oid).collect();
    assert_eq!(
        kinds,
        ["1.2.840.113549.1.9.3", "1.2.840.113549.1.9.4", "1.2.840.113549.1.9.16.2.47"]
    );
    assert_eq!(claims_attribute_der(&[]).unwrap(), None);
}

// ── what is refused ──────────────────────────────────────────────────────────

const VALUE: [u8; 3] = [4, 1, 1];

// ts: packages/core/signature/test/cms/claims.test.ts:162
#[test]
fn is_no_object_identifier() {
    for oid in [
        "", "abc", "1", "1.", ".1.2", "1..2", "3.1", "1.40.1", "0.40", "1.02.3", "1.2.-3",
        "1.2.3 ", "2.5.4.x",
    ] {
        assert_eq!(refused_field(claimed_text(oid, "text")), "oid", "{oid:?}");
        assert_eq!(refused_field(claimed_bytes(oid, &VALUE)), "oid", "{oid:?}");
        let built = build(Profile::CadesB, vec![claim(oid, &[&VALUE])]);
        assert_eq!(refused_field(built), "claimedAttributes[0].oid", "{oid:?}");
    }
}

// ts: packages/core/signature/test/cms/claims.test.ts:180
#[test]
fn is_one_and_is_read_back_as_it_was_given() {
    for oid in
        ["0.0", "0.39", "1.39.5", "2.5.4.20", "2.999.1", "2.47", "2.48", UUID_OID, EXAMPLE_OID]
    {
        let cms = cms_with(vec![claim(oid, &[&VALUE])]);
        assert_eq!(verify_cms_signature(&cms), Cryptography::Valid, "{oid}");
        let parsed = parse_detached_cms(&cms).unwrap();
        assert_eq!(parsed.claimed_attributes_problem, None, "{oid}");
        assert_eq!(parsed.claimed_attributes, [claim(oid, &[&VALUE])]);
    }
}

// ts: packages/core/signature/test/cms/claims.test.ts:188
#[test]
fn an_object_identifier_of_256_bytes_is_the_longest_one() {
    // Four characters for one byte, and one number of 1785 bits. The number
    // is spelled by reading its octets.
    let mut octets = vec![0x7f];
    octets.extend([0xff; 254]);
    octets.push(0x7f);
    let (read, problem) = read_claims(&[vec![stating(&octets)]]);
    assert_eq!(problem, None);
    for oid in [format!("2.47{}", ".127".repeat(255)), read[0].oid.clone()] {
        let parsed = parse_detached_cms(&cms_with(vec![claim(&oid, &[&VALUE])])).unwrap();
        assert_eq!(parsed.claimed_attributes, [claim(&oid, &[&VALUE])]);
        assert_eq!(refused_field(claimed_text(&format!("{oid}.0"), "text")), "oid");
    }
    let huge = format!("2.25.{}", "9".repeat(1_000_000));
    assert_eq!(refused_field(claimed_text(&huge, "text")), "oid");
}

// ts: packages/core/signature/test/cms/claims.test.ts:200
#[test]
fn one_kind_stated_twice_and_a_kind_with_no_value() {
    let finance = claimed_text(UUID_OID, "Finance").unwrap();
    let twice = build(Profile::CadesB, vec![finance.clone(), finance]);
    assert_eq!(refused_field(twice), "claimedAttributes[1].oid");
    let empty = build(Profile::CadesB, vec![claim(UUID_OID, &[])]);
    assert_eq!(refused_field(empty), "claimedAttributes[0].values");
}

// ts: packages/core/signature/test/cms/claims.test.ts:223
#[test]
fn a_value_that_is_not_one_der_element() {
    for (what, bytes) in [
        ("no bytes", ""),
        ("two elements", "040101040102"),
        ("a length past the end", "0402"),
        ("a length in the long form", "04810101"),
        ("an indefinite length", "30800401010000"),
        ("a boolean of 01", "010101"),
        ("an integer with a spare byte", "02020001"),
        ("a set out of order", "3106040102040101"),
        ("a text built of parts", "2c030c0161"),
        ("a text that is not UTF-8", "0c01ff"),
        ("such a text inside a sequence", "30030c01ff"),
        ("an object identifier of no bytes", "0600"),
        ("a time that is not one", "170141"),
        ("a type nobody checks", "140141"),
    ] {
        let built = build(Profile::CadesB, vec![claim(UUID_OID, &[&VALUE, &unhex(bytes)])]);
        assert_eq!(refused_field(built), "claimedAttributes[0].values[1]", "{what}");
    }
}

/// Upstream's case also states half of a surrogate pair, which a `&str`
/// can't hold.
// ts: packages/core/signature/test/cms/claims.test.ts:228
#[test]
fn what_a_helper_cannot_hold() {
    let long = "x".repeat(256);
    for email in ["", "zoë@example.com", "a@b.co\0c", &long] {
        assert_eq!(refused_field(claimed_email_address(email)), "email", "{email:?}");
    }
    assert_eq!(refused_field(claimed_text(UUID_OID, "")), "text");
    assert_eq!(refused_field(claimed_bytes(UUID_OID, &[])), "bytes");
}

// ts: packages/core/signature/test/cms/claims.test.ts:238
#[test]
fn a_signature_that_is_not_cades() {
    let stating = build(Profile::Pkcs7, vec![claimed_text(UUID_OID, "Finance").unwrap()]);
    assert_eq!(refused_field(stating), "claimedAttributes");
    let plain = build(Profile::Pkcs7, Vec::new()).unwrap();
    assert_eq!(verify_cms_signature(&plain), Cryptography::Valid);
}

// ── what is read back ────────────────────────────────────────────────────────

// ts: packages/core/signature/test/cms/claims.test.ts:254
#[test]
fn a_text_bytes_an_email_address_and_a_kind_nobody_knows() {
    let text = "Zoë, 財務 \u{feff}🖋";
    let unknown = claim("2.999.7", &[&unhex("30060101ff020105")]);
    let stated = vec![
        claimed_text(UUID_OID, text).unwrap(),
        claimed_bytes(EXAMPLE_OID, &fingerprint()).unwrap(),
        claimed_email_address("marcus@example.com").unwrap(),
        unknown,
    ];
    let parsed = parse_detached_cms(&cms_with(stated.clone())).unwrap();
    assert_eq!(parsed.claimed_attributes_problem, None);
    assert_eq!(parsed.claimed_attributes, stated);
    assert_eq!(parsed.claimed_attributes[2].oid, EMAIL_ADDRESS_OID);
    let texts: Vec<_> = parsed.claimed_attributes.iter().map(claimed_text_of).collect();
    assert_eq!(texts, [Some(text.into()), None, Some("marcus@example.com".into()), None]);
    let bytes: Vec<_> = parsed.claimed_attributes.iter().map(claimed_bytes_of).collect();
    assert_eq!(bytes, [None, Some(fingerprint()), None, None]);
}

// ts: packages/core/signature/test/cms/claims.test.ts:284
#[test]
fn a_value_is_one_text_or_null() {
    let text_of = |values: &[&str]| {
        claimed_text_of(&ClaimedAttribute {
            oid: UUID_OID.into(),
            values: values.iter().map(|v| unhex(v)).collect(),
        })
    };
    assert_eq!(text_of(&["13022b31"]).as_deref(), Some("+1"));
    assert_eq!(text_of(&["1e0400480069"]).as_deref(), Some("Hi"));
    // Not a BMPString, strictly, but other software writes them: read, and
    // never written here.
    assert_eq!(text_of(&["1e04d83dde00"]).as_deref(), Some("😀"));
    let none: [&[&str]; 6] =
        [&["0c01e9"], &["1601e9"], &["0c0161", "0c0162"], &[], &["0c05"], &["1e0141"]];
    for values in none {
        assert_eq!(text_of(values), None, "{values:?}");
    }
    // A date is written as text, and is not a text.
    assert_eq!(text_of(&["170d3236313232323030303030305a"]), None);
}

const TYPE: &str = "060704008195320101";

fn element(tag: u8, content: &[&str]) -> String {
    hex(&encode_element(tag, &unhex(&content.concat())))
}

fn claim_hex(oid: &str, values: &[&str]) -> String {
    element(0x30, &[oid, &element(0x31, values)])
}

fn attribute(values: &[&str]) -> String {
    element(0x30, &[TYPE, &element(0x31, values)])
}

fn list(claims: &[&str]) -> String {
    element(0xa0, &[&element(0x30, claims)])
}

/// A `SignerAttributeV2` that claims one value of the kind whose identifier
/// has `octets`.
fn stating(octets: &[u8]) -> Vec<u8> {
    let kind = hex(&encode_element(0x06, octets));
    unhex(&element(0x30, &[&list(&[&claim_hex(&kind, &["040101"])])]))
}

/// `parent` with `added` at the end of the element its `path` leads to.
fn grown(bytes: &[u8], parent: &BerElement, path: &[usize], added: &[u8]) -> Vec<u8> {
    let content = match path {
        [] => [&bytes[parent.content_start..parent.content_end], added].concat(),
        [first, rest @ ..] => {
            let children = children_of(bytes, parent).unwrap();
            let mut content = Vec::new();
            for (index, child) in children.iter().enumerate() {
                if index == *first {
                    content.extend(grown(bytes, child, rest, added));
                } else {
                    content.extend(&bytes[child.start..child.end]);
                }
            }
            content
        }
    };
    encode_element(parent.tag, &content)
}

/// `cmsSigning`: a CMS whose signed attributes also hold `attributes`, each
/// given as DER.
fn cms_signing(attributes: &[&str]) -> Vec<u8> {
    let cms = cms_with(Vec::new());
    let root = read_element(&cms, 0, cms.len()).unwrap();
    // ContentInfo, its content, the SignedData's signers, the one signer's
    // signed attributes.
    grown(&cms, &root, &[1, 0, 4, 0, 3], &unhex(&attributes.concat()))
}

fn read(attributes: &[&str]) -> (usize, Option<ClaimedAttributesProblem>) {
    let parsed = parse_detached_cms(&cms_signing(attributes)).unwrap();
    (parsed.claimed_attributes.len(), parsed.claimed_attributes_problem)
}

fn stated() -> String {
    claim_hex("06022a03", &["0c0161"])
}

// ts: packages/core/signature/test/cms/claims.test.ts:336
#[test]
fn the_attributes_these_tests_make_by_hand_are_read() {
    assert_eq!(read(&[&attribute(&[&element(0x30, &[&list(&[&stated()])])])]), (1, None));
}

// ts: packages/core/signature/test/cms/claims.test.ts:340
#[test]
fn a_signature_that_states_only_what_an_authority_certified_states_no_claims() {
    let certified = element(0x30, &[&element(0xa1, &["3000"])]);
    assert_eq!(read(&[&attribute(&[&certified])]), (0, None));
}

// ts: packages/core/signature/test/cms/claims.test.ts:344
#[test]
fn stated_twice_the_attribute_its_value_or_one_kind() {
    let repeated = (0, Some(ClaimedAttributesProblem::Repeated));
    let second = claim_hex("06022a03", &["0c0162"]);
    let one = element(0x30, &[&list(&[&stated()])]);
    let other = element(0x30, &[&list(&[&second])]);
    assert_eq!(read(&[&attribute(&[&one]), &attribute(&[&other])]), repeated);
    assert_eq!(read(&[&attribute(&[&one, &other])]), repeated);
    let both = element(0x30, &[&list(&[&stated(), &second])]);
    assert_eq!(read(&[&attribute(&[&both])]), repeated);
}

// ts: packages/core/signature/test/cms/claims.test.ts:354
#[test]
fn an_attribute_with_no_value_never_fails_the_signature_that_holds_it() {
    assert_eq!(read(&[&attribute(&[])]), (0, Some(ClaimedAttributesProblem::Unreadable)));
}

// ts: packages/core/signature/test/cms/claims.test.ts:375
#[test]
fn unreadable() {
    let wrapped = |claims: &[&str]| element(0x30, &[&list(claims)]);
    let slow = element(0x06, &[&"ff".repeat(500_000), "7f"]);
    for (what, value) in [
        ("a value that is no sequence", "0c0161".to_string()),
        ("two lists", element(0x30, &[&list(&[&stated()]), &list(&[&stated()])])),
        ("a list that is no sequence", element(0x30, &[&element(0xa0, &["0c0161"])])),
        ("a claim that is no sequence", wrapped(&["0c0161"])),
        ("a claim with no value", wrapped(&[&claim_hex("06022a03", &[])])),
        (
            "a claim with a third member",
            wrapped(&[&element(0x30, &["06022a03", "31030c0161", "0500"])]),
        ),
        ("a claim with no kind", wrapped(&[&element(0x30, &["0c0161", "31030c0161"])])),
        ("an object identifier cut short", wrapped(&[&claim_hex("06022a83", &["0c0161"])])),
        (
            "an object identifier with a spare byte",
            wrapped(&[&claim_hex("06032a8003", &["0c0161"])]),
        ),
        (
            "an object identifier larger than any real one, which is slow to read",
            wrapped(&[&claim_hex(&slow, &["0c0161"])]),
        ),
    ] {
        assert_eq!(
            read_claims(&[vec![unhex(&value)]]),
            (Vec::new(), Some(ClaimedAttributesProblem::Unreadable)),
            "{what}"
        );
    }
}

// ts: packages/core/signature/test/cms/claims.test.ts:382
#[test]
fn claims_among_the_unsigned_attributes_are_not_read() {
    let eve = [claimed_email_address("eve@example.com").unwrap()];
    let der = claims_attribute_der(&eve).unwrap().unwrap();
    let cms = add_unsigned_attribute(&cms_with(Vec::new()), &der).unwrap();
    let parsed = parse_detached_cms(&cms).unwrap();
    assert_eq!(parsed.claimed_attributes, []);
    assert_eq!(parsed.claimed_attributes_problem, None);
}

// ── hostile input ────────────────────────────────────────────────────────────

/// Claims that can't be read leave the signature's own verdict alone.
#[test]
fn unreadable_claims_leave_the_signature_valid() {
    let cms = cms_signing(&[&attribute(&["0c0161"])]);
    let parsed = parse_detached_cms(&cms).unwrap();
    assert_eq!(parsed.claimed_attributes_problem, Some(ClaimedAttributesProblem::Unreadable));
    // The key signed the attributes without this one, so sign them again.
    let key = PrivateKey::from_pkcs8_der(&fixture("keys", "leaf", Some("pkcs8"))).unwrap();
    let hash = Digest::Sha256.hash(&signed_set(&cms));
    let signature = key.sign(Pkcs1v15Sign::new::<sha2::Sha256>(), &hash).unwrap();
    let at = cms.len() - signature.len();
    let signed = [&cms[..at], &signature].concat();
    assert_eq!(verify_cms_signature(&cms), Cryptography::Invalid);
    assert_eq!(verify_cms_signature(&signed), Cryptography::Valid);
}

/// Nested as deep as the bytes allow, a value is answered, not a stack
/// overflow.
#[test]
fn deep_nesting_is_answered_not_a_stack_overflow() {
    let depth = 200_000;
    let mut indefinite = [0x30, 0x80].repeat(depth);
    indefinite.extend([0, 0].repeat(depth));
    let one = claim(UUID_OID, &[&indefinite]);
    assert_eq!(claimed_text_of(&one), None);
    assert_eq!(claimed_bytes_of(&one), None);
    assert_eq!(read_claims(&[vec![indefinite.clone()]]), (Vec::new(), None));
    assert_eq!(
        read_claims(&[vec![indefinite[..depth].to_vec()]]).1,
        Some(ClaimedAttributesProblem::Unreadable)
    );

    // Definite lengths, each written inside out into the front of a buffer.
    let mut reversed: Vec<u8> = vec![0, 5];
    for _ in 0..50_000 {
        let mut octets = Vec::new();
        let mut length = reversed.len();
        if length < 0x80 {
            octets.push(length as u8);
        } else {
            while length > 0 {
                octets.push((length & 0xff) as u8);
                length >>= 8;
            }
            octets.push(0x80 | octets.len() as u8);
        }
        reversed.extend(octets);
        reversed.push(0x30);
    }
    reversed.reverse();
    assert_eq!(der_problem(&reversed), None);
    // One DER element, and nested past what a CMS reader takes.
    let error = build(Profile::CadesB, vec![claim(UUID_OID, &[&reversed])]).unwrap_err();
    assert_eq!(error.message, "a value in `claimedAttributes` has a type that cannot be written");
    assert_eq!(refused_field::<()>(Err(error)), "claimedAttributes");
}

/// A length of up to 127 octets, past any address, is past the end.
#[test]
fn a_length_no_address_holds_is_refused() {
    for count in 1..=127u8 {
        let mut bytes = vec![0x04, 0x80 | count];
        bytes.extend(vec![0xff; usize::from(count)]);
        if count > 1 {
            assert_eq!(
                der_problem(&bytes).as_deref(),
                Some("content runs past the end at byte 0"),
                "{count}"
            );
        }
        assert_eq!(claimed_bytes_of(&claim(UUID_OID, &[&bytes])), None, "{count}");
    }
}

/// Every cut and every changed octet of a value that states something is
/// read without a panic, and so is the attribute with it.
#[test]
fn any_cut_or_changed_octet_is_answered() {
    let whole = unhex(EMAIL_AND_FINGERPRINT);
    let root = read_element(&whole, 0, whole.len()).unwrap();
    let set = children_of(&whole, &root).unwrap()[1];
    let value = &whole[set.content_start..set.content_end];
    assert_eq!(read_claims(&[vec![value.to_vec()]]).0.len(), 2);
    for at in 0..value.len() {
        let _ = read_claims(&[vec![value[..at].to_vec()]]);
        for octet in 0..=255 {
            let mut changed = value.to_vec();
            changed[at] = octet;
            let _ = der_problem(&changed);
            for claim in read_claims(&[vec![changed]]).0 {
                let _ = (claimed_text_of(&claim), claimed_bytes_of(&claim));
            }
        }
    }
}

/// Two values DER allows whose type has a number past 2^32, the second in
/// nine octets, which asn1js doesn't decode.
const HUGE_TYPES: [&str; 2] = ["9f90808080000141", "9f81ffffffffffffff7f0141"];

/// A CMS that states a value of such a type is read, as asn1js reads it.
#[test]
fn a_value_whose_type_number_passes_32_bits_is_stated_and_read_back() {
    for value in HUGE_TYPES {
        let claims = vec![claim(UUID_OID, &[&unhex(value)])];
        let cms = cms_with(claims.clone());
        let parsed = parse_detached_cms(&cms).unwrap();
        assert_eq!(parsed.claimed_attributes, claims, "{value}");
        assert_eq!(parsed.claimed_attributes_problem, None, "{value}");
        assert_eq!(verify_cms_signature(&cms), Cryptography::Valid, "{value}");
    }
}

/// In place of the claims themselves, such a value is unreadable claims and
/// not an unreadable CMS.
#[test]
fn a_type_number_past_32_bits_in_place_of_the_claims_is_unreadable_claims() {
    for value in HUGE_TYPES {
        let answer = read(&[&attribute(&[value])]);
        assert_eq!(answer, (0, Some(ClaimedAttributesProblem::Unreadable)), "{value}");
    }
}

/// A last child that reaches past its parent, which `children_of` allows
/// for an indefinite length, is refused when the CMS is edited.
#[test]
fn an_unsigned_attribute_beside_a_child_past_its_parent_is_refused() {
    // The one signer ends with an empty `[1]` of indefinite length, whose
    // end-of-contents octets lie after the signer.
    let signer = "3002a180";
    let signers = element(0x31, &[signer]);
    let content = element(0xa0, &[&element(0x30, &[&signers])]);
    let cms = [element(0x30, &["06012a", &content]), "0000".into()].concat();
    let attribute = unhex(&claim_hex("06022a03", &["0500"]));
    let refused = add_unsigned_attribute(&unhex(&cms), &attribute).unwrap_err().to_error();
    assert_eq!(refused.message, "CMS is not valid BER");
}

// ── the room ─────────────────────────────────────────────────────────────────

/// Claims at the limits of what is written: the longest address, and the
/// longest identifier with a value of 20,000 bytes.
fn claims_at_their_limits() -> Vec<ClaimedAttribute> {
    let email = format!("{}@a.co", "x".repeat(250));
    // 254 arcs of one octet after the first two octets: 256 in all.
    let oid = format!("1.3.6{}", ".1".repeat(254));
    assert!(claimed_bytes(&format!("{oid}.1"), &[1]).is_err());
    assert!(claimed_email_address(&format!("x{email}")).is_err());
    vec![claimed_email_address(&email).unwrap(), claimed_bytes(&oid, &[1; 20_000]).unwrap()]
}

/// `detachedCmsSize` counts the claims it is given, whatever the key.
#[test]
fn the_measured_size_counts_the_claims() {
    let claims = claims_at_their_limits();
    let der = claims_attribute_der(&claims).unwrap().unwrap();
    for (algorithm, certificate, signature_length) in [
        (RawAlgorithm::RsaPkcs1, "leaf", 256),
        (RawAlgorithm::RsaPss, "leaf", 256),
        (RawAlgorithm::Ecdsa, "leafP256", 64),
        (RawAlgorithm::Ecdsa, "leafP384", 96),
        (RawAlgorithm::Ecdsa, "leafP521", 132),
    ] {
        let chain = vec![fixture("certs", certificate, None)];
        let built = |claimed_attributes| {
            let key = RawSigner {
                certificate_chain: chain.clone(),
                algorithm,
                hash: Digest::Sha256,
                claimed_attributes,
                // Every bit set: the longest an ECDSA signature gets.
                sign: Rc::new(move |_| Promise::resolved(vec![0xff; signature_length])),
            };
            let input = BuildInput {
                digest: digest(),
                hash: Digest::Sha256,
                profile: Profile::CadesB,
                signer: key,
                signing_time: None,
            };
            block_on(build_detached_cms(input)).unwrap().len()
        };
        let measured = |claims: Option<&[u8]>| {
            let (hash, profile) = (Digest::Sha256, Profile::CadesB);
            detached_cms_size(hash, profile, &chain, algorithm, signature_length, None, claims)
                .unwrap()
        };
        assert_eq!(measured(Some(&der)), built(claims.clone()), "{algorithm:?} {certificate}");
        assert_eq!(measured(None), built(Vec::new()), "{algorithm:?} {certificate}");
        assert!(measured(None) + der.len() <= measured(Some(&der)));
    }
}
