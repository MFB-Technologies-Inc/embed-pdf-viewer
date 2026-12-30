//! Upstream #1208 (`room.test.ts`), the parts its vectors can't show. The
//! room cases themselves are vectors (`room-*` in
//! `core/signature-document.json`): the TypeScript measures, this crate
//! must measure the same. Here: that the measured size is the size the key's
//! CMS has once it signs, and that `remoteSigner()` and
//! `httpTimestampAuthority()` carry `maxCmsBytes` only when given.

use std::cell::RefCell;
use std::rc::Rc;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use epdf_kernel::rt::{self, Promise};
use epdf_signature_core::cms::{
    BuildInput, Profile, RawAlgorithm, RawSigner, build_detached_cms, detached_cms_size,
};
use epdf_signature_core::signers::{CryptoKey, CryptoKeyPair, WebCrypto, remote_signer};
use epdf_signature_core::transport::RecordedTransport;
use epdf_signature_core::{Digest, HttpTimestampAuthorityOptions, http_timestamp_authority};
use rsa::pkcs8::DecodePrivateKey as _;
use rsa::{Pkcs1v15Sign, PrivateKey};
use serde_json::Value;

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

fn block_on<T: 'static>(future: impl std::future::Future<Output = T> + 'static) -> T {
    let out: Rc<RefCell<Option<T>>> = Rc::default();
    let slot = out.clone();
    rt::spawn(async move {
        *slot.borrow_mut() = Some(future.await);
    });
    rt::run_until_stalled();
    out.borrow_mut().take().expect("the future settled")
}

/// The fixture leaf's RSA 2048 key, signing for real.
fn leaf_signer(chain: Vec<Vec<u8>>) -> RawSigner {
    RawSigner {
        certificate_chain: chain,
        algorithm: RawAlgorithm::RsaPkcs1,
        hash: Digest::Sha256,
        claimed_attributes: Vec::new(),
        sign: Rc::new(|data: Vec<u8>| {
            let key = PrivateKey::from_pkcs8_der(&fixture("keys", "leaf", Some("pkcs8"))).unwrap();
            let hash = Digest::Sha256.hash(&data);
            Promise::resolved(key.sign(Pkcs1v15Sign::new::<sha2::Sha256>(), &hash).unwrap())
        }),
    }
}

#[test]
fn a_raw_key_is_measured_as_it_signs() {
    let time = "2026-01-15T00:00:00.000Z";
    for chain in [
        vec![fixture("certs", "leaf", None)],
        vec![fixture("certs", "leaf", None), fixture("certs", "inter", None)],
        vec![
            fixture("certs", "leaf", None),
            fixture("certs", "inter", None),
            fixture("certs", "root", None),
        ],
    ] {
        for (profile, signing_time) in [(Profile::CadesB, None), (Profile::Pkcs7, Some(time))] {
            let signer = leaf_signer(chain.clone());
            let cms = block_on(build_detached_cms(BuildInput {
                digest: vec![0; 32],
                hash: Digest::Sha256,
                profile,
                signer: signer.clone(),
                signing_time: signing_time.map(str::to_string),
            }))
            .unwrap();
            let measured = detached_cms_size(
                Digest::Sha256,
                profile,
                &signer.certificate_chain,
                signer.algorithm,
                256,
                signing_time,
                None,
            )
            .unwrap();
            assert_eq!(measured, cms.len(), "{} certificates, {}", chain.len(), profile.name());
        }
    }
}

#[test]
fn remote_signer_carries_max_cms_bytes_only_when_given() {
    let sign = Rc::new(|_| Promise::resolved(Vec::new()));
    assert_eq!(remote_signer(sign.clone(), Some(12_000.0)).max_cms_bytes, Some(12_000.0));
    assert_eq!(remote_signer(sign, None).max_cms_bytes, None);
}

/// A WebCrypto the authority never reaches: nothing is stamped here.
struct NoCrypto;

impl WebCrypto for NoCrypto {
    fn generate_key(&self, _: Value, _: bool, _: Vec<String>) -> Promise<CryptoKeyPair> {
        unreachable!()
    }
    fn sign(&self, _: Value, _: &CryptoKey, _: Vec<u8>) -> Promise<Vec<u8>> {
        unreachable!()
    }
    fn export_jwk(&self, _: &CryptoKey) -> Promise<Value> {
        unreachable!()
    }
    fn get_random_values(&self, _: &mut [u8]) -> Result<(), epdf_kernel::Error> {
        unreachable!()
    }
}

#[test]
fn http_timestamp_authority_carries_max_cms_bytes_only_when_given() {
    let authority = |max_cms_bytes| {
        http_timestamp_authority(
            Rc::new(RecordedTransport::new(vec![])),
            Rc::new(NoCrypto),
            HttpTimestampAuthorityOptions {
                url: "https://tsa.example.com/".into(),
                hash: None,
                policy: None,
                headers: vec![],
                timeout_ms: None,
                retries: None,
                max_cms_bytes,
            },
        )
    };
    assert_eq!(authority(Some(9000.0)).max_cms_bytes, Some(9000.0));
    assert_eq!(authority(None).max_cms_bytes, None);
}

/// `new Date().toISOString()` throws its RangeError when the clock is past
/// the `Date` range, so measuring a PKCS#7 key refuses as the TypeScript
/// does (`room.ts:126`) instead of measuring with an empty signing time.
#[test]
fn a_pkcs7_measurement_past_the_date_range_throws_as_to_iso_string_does() {
    use epdf_signature_core::room::room_for;
    use epdf_signature_core::{CompletionProfile, SignerPort};
    rt::reset();
    rt::advance(8.64e15 + 1.0);
    let key = SignerPort::Raw(leaf_signer(vec![fixture("certs", "leaf", None)]));
    let error = room_for(&key, CompletionProfile::Signature(Profile::Pkcs7), None, None, None)
        .expect_err("the measurement throws");
    assert_eq!((error.name.as_str(), error.message.as_str()), ("RangeError", "Invalid time value"));
    // The CAdES profile carries no signing time and is measured as ever.
    assert!(
        room_for(&key, CompletionProfile::Signature(Profile::CadesB), None, None, None).is_ok()
    );
    rt::reset();
}
