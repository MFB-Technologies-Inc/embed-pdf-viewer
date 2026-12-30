//! Upstream `packages/core/signature/test/der-encoding.test.ts` (#1285):
//! the strict reader of DER, and that what this crate writes is DER.
//!
//! Two of upstream's cases have no counterpart. One reads the certificate
//! lists and OCSP answers of `createTestCertificateAuthority`, which this
//! crate doesn't have. The other hands an octet string to a PKI.js
//! constructor; the bytes PKI.js makes of it are read here instead.

use std::cell::RefCell;
use std::rc::Rc;

use base64::Engine as _;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use epdf_kernel::Error;
use epdf_kernel::rt::{self, Promise};
use epdf_signature_core::cert::Certificate;
use epdf_signature_core::cms::{BuildInput, RawAlgorithm};
use epdf_signature_core::der::{self, der_problem};
use epdf_signature_core::parse::{CmsContent, parse_cms_internal, read_cms_parts};
use epdf_signature_core::revocation::source::build_ocsp_request;
use epdf_signature_core::signers::{
    CryptoKey, CryptoKeyPair, WebCrypto, create_test_signer, random_positive_integer,
};
use epdf_signature_core::{
    CmsSignRequest, Digest, Profile, RawSigner, attach_signature_timestamp, build_detached_cms,
    create_test_timestamp_authority,
};
use rsa::pkcs8::DecodePrivateKey as _;
use rsa::traits::PublicKeyParts as _;
use rsa::{Pkcs1v15Sign, PrivateKey};
use serde_json::{Value, json};

fn unhex(text: &str) -> Vec<u8> {
    (0..text.len()).step_by(2).map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap()).collect()
}

/// The problem with the bytes `text` spells in hex.
fn problem_of_hex(text: &str) -> Option<String> {
    der_problem(&unhex(text))
}

/// The problem with `value` as a text of universal type `tag`.
fn text(tag: u8, value: &str) -> Option<String> {
    der_problem(&der::tlv(tag, value.as_bytes()))
}

// ── the strict reader of DER ─────────────────────────────────────────────────

// ts: packages/core/signature/test/der-encoding.test.ts:31
#[test]
fn takes_der() {
    // sequence { integer 1, boolean true, octet string 61,
    //            set { integer 1, integer 2 } }
    assert_eq!(problem_of_hex("30110201010101ff0401613106020101020102"), None);
}

// ts: packages/core/signature/test/der-encoding.test.ts:41
#[test]
fn says_what_is_not_der() {
    for (bytes, problem) in [
        // An octet string made of parts, as PKI.js wraps a CMS's content.
        ("2403040161", "a value of universal type 4 built of parts at byte 0"),
        ("30800201010000", "an indefinite length at byte 0"),
        ("04810161", "a short length in the long form at byte 0"),
        ("010101", "a boolean that is not 00 or ff at byte 0"),
        ("02020001", "an integer with a spare leading byte at byte 0"),
        ("3106020102020101", "the members of a set out of order at byte 0"),
        ("04016100", "1 bytes after the value"),
        ("040261", "content runs past the end at byte 0"),
    ] {
        assert_eq!(problem_of_hex(bytes).as_deref(), Some(problem), "{bytes}");
    }
}

// ts: packages/core/signature/test/der-encoding.test.ts:68
#[test]
fn takes() {
    for (what, bytes) in [
        ("a bit string of no bits", "030100"),
        ("a bit string with 4 unused bits", "030204f0"),
        ("an octet string of any bytes", "0402ff00"),
        ("a null", "0500"),
        ("an object identifier", "06032a8148"),
        ("an enumerated value", "0a0101"),
        ("a UTF-8 text", "0c02c3ab"),
        ("a relative object identifier", "0d028148"),
        ("a BMP text", "1e020041"),
        ("a value under a tag of its own", "800141"),
    ] {
        assert_eq!(problem_of_hex(bytes), None, "{what}");
    }
}

// ts: packages/core/signature/test/der-encoding.test.ts:100
#[test]
fn refuses() {
    for (what, bytes, problem) in [
        ("a bit string of no bytes", "0300", "count of unused bits"),
        ("a bit string with 8 unused bits", "03020800", "count of unused bits"),
        ("a bit string with unused bits of nothing", "030101", "count of unused bits"),
        ("a bit string with an unused bit that is set", "030204ff", "unused bit that is set"),
        ("a null with content", "050100", "null with content"),
        ("an integer of no bytes", "0200", "integer of no bytes"),
        ("an object identifier of no bytes", "0600", "identifier of no bytes"),
        ("an object identifier that stops early", "06022a81", "stops inside a number"),
        ("an object identifier with a spare byte", "06032a8001", "spare leading byte"),
        ("a relative object identifier of no bytes", "0d00", "identifier of no bytes"),
        ("an enumerated value of no bytes", "0a00", "integer of no bytes"),
        ("an enumerated value with a spare byte", "0a020001", "spare leading byte"),
        ("a text that is not UTF-8", "0c01ff", "no text of universal type 12"),
        ("half of a surrogate pair in UTF-8", "0c03eda080", "no text of universal type 12"),
        ("an IA5 text beyond ASCII", "160180", "no text of universal type 22"),
        ("a BMP text of an odd number of bytes", "1e0141", "no text of universal type 30"),
        ("half of a surrogate pair in a BMP text", "1e02d800", "no text of universal type 30"),
        (
            "a BMP text with an emoji, a pair of surrogates",
            "1e04d83dde00",
            "no text of universal type 30",
        ),
        ("the end of contents", "0000", "universal type 0, which has no rule"),
        ("a real", "0901ff", "universal type 9, which has no rule"),
        ("a teletex text", "140141", "universal type 20, which has no rule"),
        ("an external value built of members", "2803020101", "type 8 built of parts"),
        ("a tag with a spare byte", "9f802200", "tag with a spare leading byte"),
    ] {
        let found = problem_of_hex(bytes).unwrap_or_default();
        assert!(found.contains(problem), "{what}: {found:?}");
    }
}

// ts: packages/core/signature/test/der-encoding.test.ts:104
#[test]
fn a_text_holds_the_characters_of_its_type_only() {
    assert_eq!(text(0x12, "0123 456"), None);
    assert!(text(0x12, "12a").unwrap().contains("universal type 18"));
    assert_eq!(text(0x13, "Ada (O'Neil), +1.5/2-3: ok=?"), None);
    assert!(text(0x13, "ada@example.com").unwrap().contains("universal type 19"));
    assert_eq!(text(0x1a, "ada@example.com ~"), None);
    assert!(text(0x1a, "a\tb").unwrap().contains("universal type 26"));
    assert_eq!(text(0x16, "ada@example.com\t"), None);
}

// ts: packages/core/signature/test/der-encoding.test.ts:114
#[test]
fn a_time_is_one_that_exists_to_the_second_and_in_utc() {
    for right in ["261222235959Z", "240229000000Z", "500101000000Z"] {
        assert_eq!(text(0x17, right), None, "{right}");
    }
    for right in ["20261222235959Z", "19000228000000Z", "20261222235959.5Z"] {
        assert_eq!(text(0x18, right), None, "{right}");
    }
    for wrong in [
        "",
        "A",
        "2612222359Z",
        "261222235959",
        "261222235959+0100",
        "261322000000Z",
        "260230000000Z",
        "261222240000Z",
        "261222236000Z",
        "261222235960Z",
    ] {
        assert_eq!(
            text(0x17, wrong).as_deref(),
            Some("a time that is not one at byte 0"),
            "{wrong}"
        );
    }
    for wrong in ["19000229000000Z", "20261222235959.50Z", "20261222235959.Z", "261222235959Z"] {
        assert_eq!(
            text(0x18, wrong).as_deref(),
            Some("a time that is not one at byte 0"),
            "{wrong}"
        );
    }
}

/// The EncapsulatedContentInfo PKI.js 4.0.1 writes for a TSTInfo of `30 00`
/// handed to its constructor.
// ts: packages/core/signature/test/der-encoding.test.ts:137
#[test]
fn refuses_what_pki_js_makes_of_a_content_handed_to_its_constructor() {
    let content = "3015060b2a864886f70d0109100104a006240404023000";
    let found = problem_of_hex(content).unwrap();
    assert!(found.contains("type 4 built of parts"), "{found}");
}

// ── what the crate writes is DER ─────────────────────────────────────────────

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

fn leaf_key() -> PrivateKey {
    PrivateKey::from_pkcs8_der(&fixture("keys", "leaf", Some("pkcs8"))).unwrap()
}

fn pkcs1_sha256(data: &[u8]) -> Vec<u8> {
    leaf_key().sign(Pkcs1v15Sign::new::<sha2::Sha256>(), &Digest::Sha256.hash(data)).unwrap()
}

/// A WebCrypto whose every key is the fixture leaf's, and whose random
/// octets are all `.0`.
struct LeafCrypto(u8);

impl WebCrypto for LeafCrypto {
    fn generate_key(
        &self,
        params: Value,
        extractable: bool,
        _: Vec<String>,
    ) -> Promise<CryptoKeyPair> {
        let key = |key_type: &str, usage: &str| CryptoKey {
            key_type: key_type.into(),
            extractable,
            algorithm: json!({ "name": params["name"], "modulusLength": 2048,
                "hash": { "name": "SHA-256" } }),
            usages: vec![usage.into()],
            handle: Rc::new(()),
        };
        Promise::resolved(CryptoKeyPair {
            private_key: key("private", "sign"),
            public_key: key("public", "verify"),
        })
    }

    fn sign(&self, _: Value, _: &CryptoKey, data: Vec<u8>) -> Promise<Vec<u8>> {
        Promise::resolved(pkcs1_sha256(&data))
    }

    fn export_jwk(&self, _: &CryptoKey) -> Promise<Value> {
        let key = leaf_key();
        let b64 = |b: Box<[u8]>| URL_SAFE_NO_PAD.encode(b);
        Promise::resolved(json!({ "kty": "RSA", "n": b64(key.n().to_be_bytes_trimmed_vartime()),
            "e": b64(key.e().to_be_bytes_trimmed_vartime()) }))
    }

    fn get_random_values(&self, buffer: &mut [u8]) -> Result<(), Error> {
        buffer.fill(self.0);
        Ok(())
    }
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

const DIGEST: [u8; 32] = [7; 32];

/// The test authority's certificate, its token and the token's content are
/// DER, with every random octet `octet`.
fn assert_authority_writes_der(octet: u8) {
    let authority =
        block_on(create_test_timestamp_authority(Rc::new(LeafCrypto(octet)), None, None)).unwrap();
    assert_eq!(der_problem(&authority.certificate), None);
    let answer = (authority.signer.sign)(CmsSignRequest {
        digest: DIGEST.to_vec(),
        algorithm: "sha256".into(),
        sub_filter: "ETSI.RFC3161".into(),
    });
    let token = block_on(async move { answer.await }).unwrap();
    assert_eq!(der_problem(&token), None);
    let parts = read_cms_parts(&token, CmsContent::TstInfo, &[]).unwrap();
    assert_eq!(der_problem(&parts.signer_info.signed_attributes_der()), None);
    assert_eq!(der_problem(&parts.e_content.unwrap()), None);
}

fn assert_test_certificate_is_der(octet: u8) {
    let signer =
        block_on(create_test_signer(Rc::new(LeafCrypto(octet)), None, None, None)).unwrap();
    assert_eq!(der_problem(&signer.certificate), None);
}

// ts: packages/core/signature/test/der-encoding.test.ts:149
#[test]
fn the_test_timestamp_authoritys_token_its_content_and_its_certificate() {
    assert_authority_writes_der(0xa5);
}

// ts: packages/core/signature/test/der-encoding.test.ts:159
#[test]
fn a_self_signed_test_certificate() {
    assert_test_certificate_is_der(0xa5);
}

/// The certificate is a self-signed one, since the crate has no test
/// authority to issue it, and the fixtures' name their holder in sets PKI.js
/// doesn't order. The PSS and ECDSA signatures are filler: an ECDSA one of
/// numbers that need a zero in front, and that have some to drop.
// ts: packages/core/signature/test/der-encoding.test.ts:164
#[test]
fn certificates_signatures_with_and_without_a_timestamp_and_ocsp() {
    let filler = |raw: Vec<u8>| move |_: Vec<u8>| Promise::resolved(raw.clone());
    let numbers = [vec![0xff; 32], vec![0; 31], vec![1]].concat();
    type Sign = Rc<dyn Fn(Vec<u8>) -> Promise<Vec<u8>>>;
    let keys: [(RawAlgorithm, Sign); 3] = [
        (RawAlgorithm::RsaPkcs1, Rc::new(|d| Promise::resolved(pkcs1_sha256(&d)))),
        (RawAlgorithm::RsaPss, Rc::new(filler(vec![0x80; 256]))),
        (RawAlgorithm::Ecdsa, Rc::new(filler(numbers))),
    ];
    let authority =
        block_on(create_test_timestamp_authority(Rc::new(LeafCrypto(0xa5)), None, None)).unwrap();
    let certificate = block_on(create_test_signer(Rc::new(LeafCrypto(0xa5)), None, None, None))
        .unwrap()
        .certificate;
    for (algorithm, sign) in keys {
        for profile in [Profile::CadesB, Profile::Pkcs7] {
            let what = format!("{}, {}", algorithm.name(), profile.name());
            let signer = RawSigner {
                certificate_chain: vec![certificate.clone()],
                algorithm,
                hash: Digest::Sha256,
                claimed_attributes: Vec::new(),
                sign: sign.clone(),
            };
            let signing_time = (profile == Profile::Pkcs7).then(|| "2026-11-15T10:00:00Z".into());
            let cms = block_on(build_detached_cms(BuildInput {
                digest: DIGEST.to_vec(),
                hash: Digest::Sha256,
                profile,
                signer,
                signing_time,
            }))
            .unwrap();
            assert_eq!(der_problem(&cms), None, "{what}");
            // The signing time of a PKCS#7 signature sorts before its
            // message digest.
            let signed =
                |cms: &[u8]| parse_cms_internal(cms).unwrap().signer_info.signed_attributes_der();
            assert_eq!(der_problem(&signed(&cms)), None, "{what}: signed attributes");
            let (given, stamper) = (cms.clone(), authority.signer.clone());
            let stamped =
                block_on(async move { attach_signature_timestamp(&given, &stamper, None).await })
                    .unwrap();
            assert_eq!(der_problem(&stamped), None, "{what} with a timestamp");
            assert_eq!(signed(&stamped), signed(&cms));
        }
    }
    let certificate = Certificate::from_ber(&certificate).unwrap();
    assert_eq!(der_problem(&build_ocsp_request(&certificate, &certificate)), None);
}

// ts: packages/core/signature/test/der-encoding.test.ts:222
#[test]
fn the_octets_are_a_positive_der_integer() {
    for octet in [0x00, 0x3f, 0x80, 0xff] {
        let octets = random_positive_integer(&LeafCrypto(octet)).unwrap();
        assert!((0x40..=0x7f).contains(&octets[0]), "from {octet}");
        assert_eq!(der_problem(&der::integer_bytes(&octets)), None, "from {octet}");
    }
}

/// Upstream's case also issues a certificate from its test authority.
// ts: packages/core/signature/test/der-encoding.test.ts:234
#[test]
fn a_self_signed_certificate_and_a_timestamp_token_are_der() {
    assert_test_certificate_is_der(0);
    assert_authority_writes_der(0);
}

// ── this crate's own ─────────────────────────────────────────────────────────

/// The first problem met is the one named: a member's before its parent's
/// order, and at the byte its own element starts.
#[test]
fn the_first_problem_in_reading_order_is_named() {
    for (bytes, problem) in [
        ("", "nothing at byte 0"),
        ("30", "no length at byte 0"),
        ("1f", "a tag runs past the end at byte 0"),
        ("1f1e00", "a tag below 31 in the long form at byte 0"),
        ("0482", "a length runs past the end at byte 0"),
        ("04820001", "a length with a spare leading byte at byte 0"),
        ("1000", "a sequence or set that is not built of members at byte 0"),
        ("5f81", "a tag runs past the end at byte 0"),
        ("5f8100", "no length at byte 0"),
        // Out of order, and its second member is no boolean.
        ("3106020102010101", "a boolean that is not 00 or ff at byte 5"),
        // The inner set is read, and refused, before the outer one's order.
        ("310d020103310602010202010104 00", "the members of a set out of order at byte 5"),
        ("3003300401", "content runs past the end at byte 2"),
        ("1f8f7f00", "a value of universal type 2047, which has no rule here, at byte 0"),
    ] {
        let bytes = bytes.replace(' ', "");
        assert_eq!(problem_of_hex(&bytes).as_deref(), Some(problem), "{bytes}");
    }
    // The same rules under a tag that is not universal, which may be a set.
    assert_eq!(problem_of_hex("a106020102020101"), None);
}
