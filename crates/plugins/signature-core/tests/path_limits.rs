//! What a file can make a path search cost: upstream's
//! `packages/core/signature/test/path-limits.test.ts`, the cases that count
//! work through `vi.spyOn`. The outcome cases of that file are vectors
//! (`core/signature-paths.json`). Counts come from the `harness`-gated
//! `issuers::counted`, which stands in for upstream's spies: on
//! `Certificate.prototype.verify` (signature checks made),
//! `CertificateChainValidationEngine.prototype.verify` (what the engine is
//! handed), `IssuerGraph.of` (graphs built) and
//! `RelativeDistinguishedNames.prototype.isEqual` (names compared).
#![cfg(feature = "harness")]

mod common {
    pub mod issuer;
}

use std::cell::Cell;
use std::rc::Rc;

use common::issuer::{Issuer, Spec, block_on};
use epdf_kernel::Error;
use epdf_kernel::bytes::Bytes;
use epdf_kernel::engine::{DocumentHandle, DocumentSecurity, EngineCall};
use epdf_kernel::rt::Promise;
use epdf_kernel::store::Unsubscribe;
use epdf_signature_core::cert::Certificate;
use epdf_signature_core::issuers::{MAX_OFFERED_CERTIFICATES, SignatureChecks, counted};
use epdf_signature_core::trust::{
    ChainJudgement, CmsInput, TrustPort, TrustStatus, TrustVerdict, ValidationTime, validate_chain,
    validate_chain_among,
};
use epdf_signature_core::{
    TrustAnchors, TrustCheck, TrustProblem, TrustRequest, TrustUse, TrustedCertificate,
    trusted_certificates,
};
use epdf_signature_core::{ValidateOptions, validate_signatures};
use serde_json::{Value, json};

/// `trustedCertificates([...])`, counting how often its anchors are asked
/// for, with `candidates` added to every answer when there are any.
struct Trusting {
    port: Rc<dyn TrustPort>,
    candidates: Vec<Vec<u8>>,
    asked: Cell<usize>,
}

impl TrustPort for Trusting {
    fn has_qualification(&self) -> bool {
        false
    }

    fn anchors(&self) -> Promise<Vec<Vec<u8>>> {
        self.port.anchors()
    }

    fn timestamp_anchors(&self) -> Option<Promise<Vec<Vec<u8>>>> {
        self.port.timestamp_anchors()
    }

    fn has_timestamp_anchors(&self) -> bool {
        self.port.has_timestamp_anchors()
    }

    fn trust_anchors(&self, request: &TrustRequest) -> Option<Promise<TrustAnchors>> {
        self.asked.set(self.asked.get() + 1);
        let answer = self.port.trust_anchors(request)?;
        if self.candidates.is_empty() {
            return Some(answer);
        }
        let candidates = self.candidates.clone();
        Some(answer.map(move |mut answer| {
            answer.candidates = Some(candidates);
            Ok(answer)
        }))
    }

    fn has_trust_anchors(&self) -> bool {
        true
    }
}

fn trusting(anchors: &[&[u8]]) -> Rc<Trusting> {
    trusting_with(anchors, Vec::new())
}

fn trusting_with(anchors: &[&[u8]], candidates: Vec<Vec<u8>>) -> Rc<Trusting> {
    let entries = anchors
        .iter()
        .map(|anchor| TrustedCertificate {
            certificate: anchor.to_vec(),
            uses: None,
            signers: None,
            name: None,
        })
        .collect();
    let port = trusted_certificates(entries).expect("the anchors are certificates");
    Rc::new(Trusting { port, candidates, asked: Cell::new(0) })
}

fn chain_of(cms: &[u8], trust: Rc<Trusting>) -> TrustVerdict {
    let cms = CmsInput::Bytes(cms.to_vec());
    block_on(async move { validate_chain(cms, Some(trust), ValidationTime::Now).await })
        .expect("the chain is judged")
}

fn chain_among(cms: &[u8], trust: Rc<Trusting>, known: &[Certificate]) -> ChainJudgement {
    let cms = CmsInput::Bytes(cms.to_vec());
    let known = known.to_vec();
    block_on(async move {
        let checks = SignatureChecks::new();
        validate_chain_among(
            cms,
            Some(trust),
            &ValidationTime::Now,
            &known,
            &checks,
            &TrustCheck::new(),
            TrustUse::Signatures,
        )
        .await
    })
    .expect("the chain is judged")
}

fn certificate(der: &[u8]) -> Certificate {
    Certificate::from_ber(der).expect("a certificate")
}

/// `depth` layers of `width` certificate authorities each, one key per
/// layer, below an authority the anchor issued: every certificate of a
/// layer verifies under every one of the layer above, so `width ** depth`
/// paths lead to the anchor.
struct Layered {
    anchor: Vec<u8>,
    top: Vec<u8>,
    layers: Vec<Vec<Vec<u8>>>,
    signer: Vec<u8>,
    cms: Vec<u8>,
}

fn layered(issuer: &Issuer, depth: usize, width: usize) -> Layered {
    let anchor = issuer.anchor_named("Layered anchor", 0);
    let top = issuer.issue(Spec {
        subject: "Layer 0",
        issuer: "Layered anchor",
        key: 1,
        signed_with: 0,
        authority: Some(true),
    });
    let mut layers = Vec::new();
    let mut above = ("Layer 0".to_string(), 1);
    for layer in 1..=depth {
        let name = format!("Layer {layer}");
        let key = layer + 1;
        let certificates = (0..width)
            .map(|_| {
                issuer.issue(Spec {
                    subject: &name,
                    issuer: &above.0,
                    key,
                    signed_with: above.1,
                    authority: Some(true),
                })
            })
            .collect();
        layers.push(certificates);
        above = (name, key);
    }
    let signer_key = depth + 2;
    let signer = issuer.issue(Spec {
        subject: "Layered signer",
        issuer: &above.0,
        key: signer_key,
        signed_with: above.1,
        authority: None,
    });
    let mut carried = vec![top.clone()];
    carried.extend(layers.iter().flatten().cloned());
    let cms = issuer.signature_by(&signer, signer_key, &carried);
    Layered { anchor, top, layers, signer, cms }
}

// ts: packages/core/signature/test/path-limits.test.ts:247
#[test]
fn pkijs_is_handed_one_path_the_first_issuer_of_each_layer_in_the_order_offered() {
    let issuer = Issuer::new();
    let depth = 6;
    let Layered { anchor, top, layers, signer, cms } = layered(&issuer, depth, 4);
    counted::take();

    let verdict = chain_of(&cms, trusting(&[&anchor]));

    assert_eq!(verdict.status, TrustStatus::Trusted);
    // The signer, each layer, the authority the anchor issued, and the anchor.
    let mut expected = vec![signer];
    expected.extend(layers.iter().rev().map(|layer| layer[0].clone()));
    expected.extend([top, anchor]);
    assert_eq!(verdict.path, Some(expected));
    // The path's certificates below the anchor, the signer last: nothing else.
    assert_eq!(counted::take().handed, vec![depth + 2]);
}

// ts: packages/core/signature/test/path-limits.test.ts:272
#[test]
fn sixteen_million_paths_the_one_that_holds_is_found_without_listing_them() {
    let issuer = Issuer::new();
    let Layered { anchor, cms, .. } = layered(&issuer, 12, 4);

    let verdict = chain_of(&cms, trusting(&[&anchor]));

    assert_eq!(verdict.status, TrustStatus::Trusted);
    assert_eq!(verdict.path.map(|path| path.len()), Some(15));
}

/// Two groups of `size` certificates that issue each other, one key per
/// group, below no anchor; and one more that names the anchor as its
/// issuer, so the anchor is reached by name and a path is searched.
fn mutual(issuer: &Issuer, size: usize) -> (Vec<u8>, Vec<u8>) {
    let anchor = issuer.anchor_named("Mutual anchor", 0);
    let (x, y, signer_key) = (1, 2, 3);
    let mut carried = Vec::new();
    for _ in 0..size {
        carried.push(issuer.issue(Spec {
            subject: "X",
            issuer: "Y",
            key: x,
            signed_with: y,
            authority: None,
        }));
    }
    for _ in 0..size {
        carried.push(issuer.issue(Spec {
            subject: "Y",
            issuer: "X",
            key: y,
            signed_with: x,
            authority: None,
        }));
    }
    carried.push(issuer.junk("Y", "Mutual anchor"));
    let signer = issuer.issue(Spec {
        subject: "Mutual signer",
        issuer: "X",
        key: signer_key,
        signed_with: x,
        authority: None,
    });
    let cms = issuer.signature_by(&signer, signer_key, &carried);
    (anchor, cms)
}

// ts: packages/core/signature/test/path-limits.test.ts:331
#[test]
fn certificates_that_share_a_key_share_their_checks() {
    let issuer = Issuer::new();
    let size = 40;
    let (anchor, cms) = mutual(&issuer, size);
    counted::take();

    let verdict = chain_of(&cms, trusting(&[&anchor]));

    assert_eq!(verdict.status, TrustStatus::Untrusted);
    assert_eq!(verdict.problem, Some(TrustProblem::NoPath));
    // Each certificate under each key that could have issued it: two keys
    // and the filler one, not each pair of certificates.
    let checks = counted::take().checks;
    assert!(checks <= 3 * (2 * size + 1));
    // Not upstream: the bound is over checks that were made.
    assert!(checks > 0);
}

// ts: packages/core/signature/test/path-limits.test.ts:371
#[test]
fn who_issued_whom_is_found_once_whatever_anchors_a_path_may_end_at() {
    let issuer = Issuer::new();
    let root = issuer.anchor_named("Graph root", 0);
    let intermediate = issuer.issue(Spec {
        subject: "Graph intermediate",
        issuer: "Graph root",
        key: 1,
        signed_with: 0,
        authority: Some(true),
    });
    let other = issuer.anchor_named("Graph other", 2);
    let signer = issuer.issue(Spec {
        subject: "Graph signer",
        issuer: "Graph intermediate",
        key: 3,
        signed_with: 1,
        authority: None,
    });
    // The filler names the other anchor, so it is reached too.
    let carried = [intermediate.clone(), issuer.junk("Graph intermediate", "Graph other")];
    let cms = issuer.signature_by(&signer, 3, &carried);
    counted::take();

    let verdict = chain_of(&cms, trusting(&[&root, &intermediate, &other]));

    assert_eq!(verdict.status, TrustStatus::Trusted);
    assert_eq!(counted::take().graphs, 1);
}

// ts: packages/core/signature/test/path-limits.test.ts:506
#[test]
fn more_than_1000_certificates_unknown_and_the_trust_port_isnt_asked() {
    let issuer = Issuer::new();
    let anchor = issuer.anchor_named("Offered anchor", 0);
    let signer = issuer.issue(Spec {
        subject: "Offered signer",
        issuer: "Offered anchor",
        key: 1,
        signed_with: 0,
        authority: None,
    });
    let cms = issuer.signature_by(&signer, 1, &[]);
    let mut offered: Vec<Certificate> = (0..MAX_OFFERED_CERTIFICATES)
        .map(|i| certificate(&issuer.junk(&format!("Offered filler {i}"), "Nobody")))
        .collect();
    let port = trusting(&[&anchor]);

    let at_the_limit = chain_among(&cms, port.clone(), &offered);
    assert_eq!(at_the_limit.status, TrustStatus::Trusted);

    port.asked.set(0);
    offered.push(certificate(&issuer.junk("One more", "Nobody")));
    let past = chain_among(&cms, port.clone(), &offered);
    assert_eq!(past.status, TrustStatus::Unknown);
    assert_eq!(
        past.reason.as_deref(),
        Some("more than 1000 certificates are offered for its path: too many to check")
    );
    assert_eq!(port.asked.get(), 0);

    // A trust source can supply a missing intermediate, subject to the same
    // limit.
    let extra = issuer.junk("Another issuer", "Nobody");
    let with_candidate = trusting_with(&[&anchor], vec![extra]);
    let combined = chain_among(&cms, with_candidate, &offered[..MAX_OFFERED_CERTIFICATES]);
    assert_eq!(combined.status, TrustStatus::Unknown);
    assert_eq!(combined.reason, past.reason);
}

// ts: packages/core/signature/test/path-limits.test.ts:550
#[test]
fn a_chain_of_names_as_long_as_the_limit_is_followed_by_an_index_not_by_comparing_every_pair() {
    let issuer = Issuer::new();
    let count = MAX_OFFERED_CERTIFICATES;
    let anchor = issuer.anchor_named("Named anchor", 0);
    // Listed from the top down, so a scan finds one more certificate per
    // pass over all of them.
    let offered: Vec<Certificate> = (0..count)
        .map(|i| {
            let n = count - i;
            let above =
                if n == count { "Named anchor".to_string() } else { format!("Named {}", n + 1) };
            certificate(&issuer.junk(&format!("Named {n}"), &above))
        })
        .collect();
    let signer = issuer.issue(Spec {
        subject: "Named signer",
        issuer: "Named 1",
        key: 1,
        signed_with: 1,
        authority: None,
    });
    let cms = issuer.signature_by(&signer, 1, &[]);
    counted::take();

    let verdict = chain_among(&cms, trusting(&[&anchor]), &offered);

    assert_eq!(verdict.status, TrustStatus::Untrusted);
    assert_eq!(verdict.problem, Some(TrustProblem::NoPath));
    assert!(counted::take().names_compared < count);
}

/// A document of `contents.len()` signed signature fields, each in a
/// revision of its own, that answers what `validateSignatures` reads.
struct Signed {
    contents: Vec<Vec<u8>>,
    digests: Vec<Vec<u8>>,
}

impl DocumentHandle for Signed {
    fn id(&self) -> String {
        "signed".into()
    }
    fn capabilities(&self) -> Value {
        json!({})
    }
    fn security(&self) -> Rc<dyn DocumentSecurity> {
        unimplemented!("validation reads no security")
    }
    fn has(&self, _: &str) -> bool {
        true
    }
    fn call(&self, path: &str, _: Option<u32>, args: Vec<Value>) -> EngineCall<Value> {
        let index = || {
            let name = args[0]["name"].as_str().unwrap_or_default();
            name.trim_start_matches("Signature").parse::<usize>().unwrap() - 1
        };
        match path {
            "signatures.list" => {
                let count = self.contents.len();
                let signatures: Vec<Value> = (0..count)
                    .map(|i| {
                        json!({
                            "index": i,
                            "kind": "signature",
                            "signed": true,
                            "field": { "kind": "fqn", "name": format!("Signature{}", i + 1) },
                            "coverage": "whole-revision",
                            "revisionIndex": i + 1,
                        })
                    })
                    .collect();
                let revisions: Vec<Value> = (0..=count).map(|i| json!({ "index": i })).collect();
                Promise::resolved(json!({
                    "chainValid": true,
                    "signatures": signatures,
                    "revisions": revisions,
                }))
            }
            "signatures.getValidationInfo" => {
                Promise::rejected(Error::engine("NotImplemented", "no validation data"))
            }
            "signatures.getContents" => {
                Promise::resolved(Bytes(self.contents[index()].clone()).to_json())
            }
            "signatures.getDigest" => {
                Promise::resolved(Bytes(self.digests[index()].clone()).to_json())
            }
            other => Promise::rejected(Error::new(format!("unexpected {other}"))),
        }
    }
    fn page_index(&self, _: u32) -> Result<u32, Error> {
        Ok(0)
    }
    fn subscribe(&self, _: Rc<dyn Fn(&Value)>) -> Unsubscribe {
        Unsubscribe::new(|| {})
    }
}

// ts: packages/core/signature/test/path-limits.test.ts:647
#[test]
fn each_check_is_made_once_for_every_signature_of_the_document() {
    let issuer = Issuer::new();
    let anchor = issuer.anchor_named("Document anchor", 0);
    let intermediate = issuer.issue(Spec {
        subject: "Document intermediate",
        issuer: "Document anchor",
        key: 1,
        signed_with: 0,
        authority: Some(true),
    });
    let signer = issuer.issue(Spec {
        subject: "Document signer",
        issuer: "Document intermediate",
        key: 2,
        signed_with: 1,
        authority: None,
    });
    let signed_times = |count: usize| -> Rc<dyn DocumentHandle> {
        let digests: Vec<Vec<u8>> = (0..count).map(|i| vec![i as u8 + 1; 32]).collect();
        let contents = digests
            .iter()
            .map(|digest| {
                issuer.signature_over(digest, &signer, 2, std::slice::from_ref(&intermediate))
            })
            .collect();
        Rc::new(Signed { contents, digests })
    };
    let checks_of = |doc: Rc<dyn DocumentHandle>| {
        let trust: Rc<dyn TrustPort> = trusting(&[&anchor]);
        counted::take();
        let verdicts = block_on(async move {
            validate_signatures(doc, ValidateOptions { trust: Some(trust), ..Default::default() })
                .await
        })
        .expect("the document validates");
        let trust: Vec<String> = verdicts
            .as_array()
            .unwrap()
            .iter()
            .map(|verdict| verdict["trust"].as_str().unwrap().to_string())
            .collect();
        (trust, counted::take().checks)
    };

    let once = checks_of(signed_times(1));
    let thrice = checks_of(signed_times(3));

    assert_eq!(once.0, ["trusted"]);
    assert_eq!(thrice.0, ["trusted", "trusted", "trusted"]);
    assert_eq!(thrice.1, once.1);
    // Not upstream: the count holds checks, so the equality says something.
    assert!(once.1 > 0, "{once:?}");
}

/// Not an upstream case: when no path holds, the answer is the failure that
/// fits best (`FAILURE_RANK`, `trust.ts:385-395`), whatever anchor came
/// first. A root of the same name under another key gives no path; the real
/// root, listed second, holds but only for another signer, which is outside
/// its limits and ranks higher.
#[test]
fn the_failure_that_fits_best_is_the_answer_whichever_anchor_came_first() {
    let issuer = Issuer::new();
    let root = issuer.anchor_named("Rank root", 0);
    let impostor = issuer.anchor_named("Rank root", 2);
    let signer = issuer.issue(Spec {
        subject: "Rank signer",
        issuer: "Rank root",
        key: 1,
        signed_with: 0,
        authority: None,
    });
    let someone_else = issuer.issue(Spec {
        subject: "Rank other signer",
        issuer: "Rank root",
        key: 3,
        signed_with: 0,
        authority: None,
    });
    let cms = issuer.signature_by(&signer, 1, &[]);
    let entry = |certificate: &[u8], signers: Option<Vec<Vec<u8>>>| TrustedCertificate {
        certificate: certificate.to_vec(),
        uses: None,
        signers,
        name: None,
    };
    let trust =
        trusted_certificates(vec![entry(&impostor, None), entry(&root, Some(vec![someone_else]))])
            .expect("the anchors are certificates");

    let verdict = block_on(async move {
        validate_chain(CmsInput::Bytes(cms), Some(trust), ValidationTime::Now).await
    })
    .expect("the chain is judged");

    assert_eq!(verdict.status, TrustStatus::Untrusted);
    assert_eq!(verdict.problem, Some(TrustProblem::OutsideLimits));
}
