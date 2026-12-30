//! A test issuer for path searches: certificates named and signed as a test
//! asks, over the `rsa` crate and the fixture keys. Upstream's
//! `path-limits.test.ts` issues them with pkijs inside each test; the crate
//! has no `createTestCertificateAuthority` and gets none (decision T-3), so
//! this file is where integration tests get them instead.
//!
//! Every certificate is valid from a day before the runtime's clock to a
//! year after it, so `ValidationTime::Now` falls inside.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use epdf_kernel::rt::{self, Promise};
use epdf_signature_core::cms::{BuildInput, Profile, RawAlgorithm, RawSigner, build_detached_cms};
use epdf_signature_core::{Digest, der};
use rsa::pkcs8::DecodePrivateKey as _;
use rsa::{Pkcs1v15Sign, PrivateKey};

const DAY: f64 = 24.0 * 3600.0 * 1000.0;
const SHA256_WITH_RSA: &str = "1.2.840.113549.1.1.11";
const ECDSA_WITH_SHA256: &str = "1.2.840.10045.4.3.2";

/// The fixture's RSA-2048 keys. A test that needs more keys than this
/// reuses them in turn.
const KEYS: [&str; 10] =
    ["root", "inter", "leaf", "other", "corpus", "tsa", "cross1", "cross2", "cross3", "cross4"];

/// The digest every test signature signs.
pub const DIGEST: [u8; 32] = {
    let mut digest = [0u8; 32];
    let mut i = 0;
    while i < 32 {
        digest[i] = ((i * 7 + 3) & 0xff) as u8;
        i += 1;
    }
    digest
};

struct Key {
    private: Rc<PrivateKey>,
    spki: Vec<u8>,
}

/// What `issue` writes: a certificate named `subject`, saying `issuer`
/// issued it, for key `key`, signed with key `signed_with`. `authority`
/// writes a critical basicConstraints with that `cA`.
pub struct Spec<'a> {
    pub subject: &'a str,
    pub issuer: &'a str,
    pub key: usize,
    pub signed_with: usize,
    pub authority: Option<bool>,
}

pub struct Issuer {
    keys: Vec<Key>,
    serial: Cell<u64>,
}

impl Default for Issuer {
    fn default() -> Self {
        Self::new()
    }
}

impl Issuer {
    pub fn new() -> Issuer {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../tooling/plugin-conformance/fixtures/signature/fixtures.json"
        );
        let json: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let keys = KEYS
            .iter()
            .map(|name| {
                let part = |part: &str| {
                    STANDARD.decode(json["keys"][name][part].as_str().unwrap()).unwrap()
                };
                Key {
                    private: Rc::new(PrivateKey::from_pkcs8_der(&part("pkcs8")).unwrap()),
                    spki: part("spki"),
                }
            })
            .collect();
        Issuer { keys, serial: Cell::new(1) }
    }

    fn key(&self, index: usize) -> &Key {
        &self.keys[index % self.keys.len()]
    }

    fn next_serial(&self) -> u64 {
        let serial = self.serial.get();
        self.serial.set(serial + 1);
        serial
    }

    /// `issue()`.
    pub fn issue(&self, spec: Spec) -> Vec<u8> {
        self.issue_with_key_ids(spec, None, None)
    }

    /// `issue()` with its `ownKeyId` and `issuerKeyId`: a subject key
    /// identifier and an authority key identifier, each twenty bytes of the
    /// one value (`keyIdOf`).
    pub fn issue_with_key_ids(
        &self,
        spec: Spec,
        own_key_id: Option<u8>,
        issuer_key_id: Option<u8>,
    ) -> Vec<u8> {
        let mut extensions = Vec::new();
        if let Some(authority) = spec.authority {
            let members = if authority { vec![der::boolean(true)] } else { Vec::new() };
            extensions.push(der::sequence(&[
                der::oid("2.5.29.19"),
                der::boolean(true),
                der::octet_string(&der::sequence(&members)),
            ]));
        }
        if let Some(fill) = own_key_id {
            extensions.push(der::sequence(&[
                der::oid("2.5.29.14"),
                der::octet_string(&der::octet_string(&[fill; 20])),
            ]));
        }
        if let Some(fill) = issuer_key_id {
            // `keyIdentifier [0] IMPLICIT OCTET STRING`.
            let identifier = der::tlv(0x80, &[fill; 20]);
            extensions.push(der::sequence(&[
                der::oid("2.5.29.35"),
                der::octet_string(&der::sequence(&[identifier])),
            ]));
        }
        let algorithm = der::sequence(&[der::oid(SHA256_WITH_RSA), der::null()]);
        let tbs =
            self.tbs(&algorithm, spec.issuer, spec.subject, &self.key(spec.key).spki, &extensions);
        let hash = Digest::Sha256.hash(&tbs);
        let signature = self
            .key(spec.signed_with)
            .private
            .sign(Pkcs1v15Sign::new::<sha2::Sha256>(), &hash)
            .unwrap();
        der::sequence(&[tbs, algorithm, der::bit_string(0, &signature)])
    }

    /// `anchorNamed()`: a certificate authority that issued itself.
    pub fn anchor_named(&self, name: &str, key: usize) -> Vec<u8> {
        self.issue(Spec {
            subject: name,
            issuer: name,
            key,
            signed_with: key,
            authority: Some(true),
        })
    }

    /// `junk()`: a certificate whose signature and key are filler, so no
    /// check of it holds.
    pub fn junk(&self, subject: &str, issuer: &str) -> Vec<u8> {
        let serial = self.next_serial();
        let mut point = vec![0u8; 65];
        point[0] = 4;
        point[1..5].copy_from_slice(&(serial as u32).to_be_bytes());
        let spki = der::sequence(&[
            der::sequence(&[der::oid("1.2.840.10045.2.1"), der::oid("1.2.840.10045.3.1.7")]),
            der::bit_string(0, &point),
        ]);
        let algorithm = der::sequence(&[der::oid(ECDSA_WITH_SHA256)]);
        let tbs = self.tbs_with_serial(serial, &algorithm, issuer, subject, &spki, &[]);
        der::sequence(&[tbs, algorithm, der::bit_string(0, &[1u8; 70])])
    }

    fn tbs(
        &self,
        algorithm: &[u8],
        issuer: &str,
        subject: &str,
        spki: &[u8],
        extensions: &[Vec<u8>],
    ) -> Vec<u8> {
        let serial = self.next_serial();
        self.tbs_with_serial(serial, algorithm, issuer, subject, spki, extensions)
    }

    fn tbs_with_serial(
        &self,
        serial: u64,
        algorithm: &[u8],
        issuer: &str,
        subject: &str,
        spki: &[u8],
        extensions: &[Vec<u8>],
    ) -> Vec<u8> {
        let now = rt::now();
        let mut members = vec![
            der::context(0, &[der::integer(2)]),
            der::integer(serial),
            algorithm.to_vec(),
            name(issuer),
            der::sequence(&[der::x509_time(now - DAY), der::x509_time(now + 365.0 * DAY)]),
            name(subject),
            spki.to_vec(),
        ];
        if !extensions.is_empty() {
            members.push(der::context(3, &[der::sequence(extensions)]));
        }
        der::sequence(&members)
    }

    /// `signatureBy()`: a CAdES signature by key `key` for `certificate`,
    /// carrying `carried` after it.
    pub fn signature_by(&self, certificate: &[u8], key: usize, carried: &[Vec<u8>]) -> Vec<u8> {
        self.signature_over(&DIGEST, certificate, key, carried)
    }

    /// `signature_by` over another digest.
    pub fn signature_over(
        &self,
        digest: &[u8],
        certificate: &[u8],
        key: usize,
        carried: &[Vec<u8>],
    ) -> Vec<u8> {
        let private = self.key(key).private.clone();
        let mut certificate_chain = vec![certificate.to_vec()];
        certificate_chain.extend(carried.iter().cloned());
        let signer = RawSigner {
            certificate_chain,
            algorithm: RawAlgorithm::RsaPkcs1,
            hash: Digest::Sha256,
            claimed_attributes: Vec::new(),
            sign: Rc::new(move |data: Vec<u8>| {
                let hash = Digest::Sha256.hash(&data);
                Promise::resolved(private.sign(Pkcs1v15Sign::new::<sha2::Sha256>(), &hash).unwrap())
            }),
        };
        block_on(build_detached_cms(BuildInput {
            digest: digest.to_vec(),
            hash: Digest::Sha256,
            profile: Profile::CadesB,
            signer,
            signing_time: None,
        }))
        .expect("the CMS builds")
    }
}

/// A name of one common name, as UTF8String.
fn name(common_name: &str) -> Vec<u8> {
    der::sequence(&[der::set(&[der::sequence(&[
        der::oid("2.5.4.3"),
        der::utf8_string(common_name),
    ])])])
}

/// Run a future on this thread's runtime until it settles.
pub fn block_on<T: 'static>(future: impl std::future::Future<Output = T> + 'static) -> T {
    let out: Rc<RefCell<Option<T>>> = Rc::default();
    let slot = out.clone();
    rt::spawn(async move {
        *slot.borrow_mut() = Some(future.await);
    });
    rt::run_until_stalled();
    out.borrow_mut().take().expect("the future settled")
}
