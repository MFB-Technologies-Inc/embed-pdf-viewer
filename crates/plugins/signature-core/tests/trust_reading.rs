//! How the chain engine reads what pkijs and JavaScript read for it: issuer
//! names compared with `localeCompare`, times read with `Date.parse`, an
//! anchor period with no `until`, and the uses a bare anchor gets. None is
//! an upstream test; each pins the TypeScript behaviour its comment names.

mod common {
    pub mod issuer;
}

use std::rc::Rc;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use common::issuer::{Issuer, Spec, block_on};
use epdf_kernel::rt::Promise;
use epdf_signature_core::der::date_from_iso;
use epdf_signature_core::trust::{
    CmsInput, TrustPort, TrustStatus, TrustVerdict, ValidationTime, validate_chain,
};
use epdf_signature_core::{
    AtKind, TrustAnchors, TrustCheck, TrustProblem, TrustRequest, TrustUse, TrustedCertificate,
    combine_trust, trusted_certificates,
};
use serde_json::{Value, json};

fn trusting(anchor: &[u8]) -> Rc<dyn TrustPort> {
    trusted_certificates(vec![TrustedCertificate {
        certificate: anchor.to_vec(),
        uses: None,
        signers: None,
        name: None,
    }])
    .expect("the anchor is a certificate")
}

fn judge(cms: &[u8], trust: Rc<dyn TrustPort>, at: ValidationTime) -> TrustVerdict {
    let cms = CmsInput::Bytes(cms.to_vec());
    block_on(async move { validate_chain(cms, Some(trust), at).await }).expect("a verdict")
}

/// A port with `trustAnchors` that answers `anchors`, a host's JSON.
struct Answering(TrustAnchors);

impl TrustPort for Answering {
    fn anchors(&self) -> Promise<Vec<Vec<u8>>> {
        Promise::resolved(Vec::new())
    }

    fn trust_anchors(&self, _request: &TrustRequest) -> Option<Promise<TrustAnchors>> {
        Some(Promise::resolved(self.0.clone()))
    }

    fn has_trust_anchors(&self) -> bool {
        true
    }

    fn has_qualification(&self) -> bool {
        false
    }
}

/// `anchor` trusted for every use within `periods`, as a host writes it.
fn within_periods(anchor: &[u8], periods: Value) -> Rc<dyn TrustPort> {
    let answer = json!({
        "anchors": [{
            "certificate": { "$bytes": STANDARD.encode(anchor) },
            "uses": ["signatures", "certification", "timestamps"],
            "source": { "kind": "app", "name": "Period anchor" },
            "periods": periods,
        }],
        "missing": [],
    });
    Rc::new(Answering(serde_json::from_value(answer).expect("a trustAnchors answer")))
}

/// A signer under an anchor of key 0, signed with key 1. The runtime's clock
/// starts at 0, 1970-01-01T00:00:00.000Z, inside both certificates' dates.
fn signed(issuer: &Issuer) -> (Vec<u8>, Vec<u8>) {
    let anchor = issuer.anchor_named("Period anchor", 0);
    let signer = issuer.issue(Spec {
        subject: "Period signer",
        issuer: "Period anchor",
        key: 1,
        signed_with: 0,
        authority: None,
    });
    (anchor, issuer.signature_by(&signer, 1, &[]))
}

// The vector `paths-an-issuer-name-with-a-soft-hyphen-chains-to-the-anchor-named-without-it`
// (`core/signature-paths.json`) is this case as the TypeScript judges it: trusted.
// ts: tooling/plugin-conformance/src/suites/signature-core.ts:3162
// ts: node_modules/.pnpm/pkijs@4.0.1_asn1js@4.0.0/node_modules/pkijs/build/index.js:251
#[test]
fn an_issuer_name_with_a_soft_hyphen_chains_to_the_anchor_named_without_it() {
    let issuer = Issuer::new();
    let anchor = issuer.issue_with_key_ids(
        Spec {
            subject: "TestRoot",
            issuer: "TestRoot",
            key: 0,
            signed_with: 0,
            authority: Some(true),
        },
        Some(7),
        None,
    );
    let intermediate = issuer.issue_with_key_ids(
        Spec {
            subject: "Soft hyphen intermediate",
            issuer: "Test\u{AD}Root",
            key: 1,
            signed_with: 0,
            authority: Some(true),
        },
        None,
        Some(7),
    );
    let signer = issuer.issue(Spec {
        subject: "Soft hyphen signer",
        issuer: "Soft hyphen intermediate",
        key: 2,
        signed_with: 1,
        authority: None,
    });
    // Its name reaches the anchor, by which the search finds it.
    let filler = issuer.junk("Soft hyphen intermediate", "TestRoot");
    let cms = issuer.signature_by(&signer, 2, &[intermediate.clone(), filler]);

    let verdict = judge(&cms, trusting(&anchor), ValidationTime::Now);

    assert_eq!(verdict.status, TrustStatus::Trusted, "{:?}", verdict.reason);
    assert_eq!(verdict.path, Some(vec![signer, intermediate, anchor]));
}

/// `Date.parse` as Node 26.13.1 reads each text, under `TZ=UTC`.
// ts: packages/core/signature/src/trust.ts:854
#[test]
fn a_time_reads_as_date_parse_reads_it() {
    let cases: [(&str, Option<f64>); 22] = [
        ("2025-01-01T00:00:00+0100", Some(1735686000000.0)),
        ("2025-01-01T00:00:00+01:00", Some(1735686000000.0)),
        ("2025-01-01T00:00+0100", Some(1735686000000.0)),
        ("2025-01-01T00:00:00.123+0100", Some(1735686000123.0)),
        ("2025-01-01T00:00:00-01:30", Some(1735695000000.0)),
        ("2025-01-01T00:00:00-0000", Some(1735689600000.0)),
        ("2025-01-01t00:00:00z", Some(1735689600000.0)),
        ("2025-01-01 00:00:00+0100", Some(1735686000000.0)),
        ("2025-01-01T24:00:00Z", Some(1735776000000.0)),
        ("2025-01-01T24:00:00.000Z", Some(1735776000000.0)),
        ("2025-01-01T24:00:00+0100", Some(1735772400000.0)),
        ("+002025-01T00:00:00+0100", Some(1735686000000.0)),
        ("2025-01-01T24:30:00Z", None),
        ("2025-01-01T24:00:00.001Z", None),
        ("2025-01-01T24:00:00.0001Z", None),
        ("2025-01-01T00:00:00+01", None),
        ("2025-01-01T00:00:00+24:00", None),
        ("2025-01-01T00:00:00+23:60", None),
        ("2025-01-01T00:00:00+010", None),
        ("2025-01-01T00:00:00+0100 ", None),
        ("2025-01-01T00:00:00 Z", None),
        ("-000000-01-01T00:00:00Z", None),
    ];
    for (text, want) in cases {
        let got = date_from_iso(text);
        match want {
            Some(want) => assert_eq!(got, want, "{text}"),
            None => assert!(got.is_nan(), "{text}: {got}"),
        }
    }
}

/// An anchor period whose `from` has an offset without a colon counts from
/// that instant: 1970-01-01T00:30:00+0100 is half an hour before the clock.
// ts: packages/core/signature/src/trust.ts:853
#[test]
fn an_anchor_period_from_a_time_with_an_offset_without_a_colon_counts() {
    let issuer = Issuer::new();
    let (anchor, cms) = signed(&issuer);
    let periods = json!([{ "from": "1970-01-01T00:30:00+0100", "until": null }]);

    let verdict = judge(&cms, within_periods(&anchor, periods), ValidationTime::Now);

    assert_eq!(verdict.status, TrustStatus::Trusted, "{:?}", verdict.reason);
    // Half an hour later, the clock is before it.
    let periods = json!([{ "from": "1970-01-01T01:30:00+0100", "until": null }]);
    let verdict = judge(&cms, within_periods(&anchor, periods), ValidationTime::Now);
    assert_eq!(verdict.problem, Some(TrustProblem::OutsideLimits));
}

/// A timestamp's `stampedAt` with an offset without a colon is the instant
/// it names, `new Date(stampedAt)`, and the chain is judged then.
// ts: packages/core/signature/src/trust.ts:304
#[test]
fn a_stamped_at_with_an_offset_without_a_colon_is_judged_at_its_instant() {
    let at = ValidationTime::Timestamp { stamped_at: "1970-01-01T01:00:00+0100".into() };
    assert_eq!(at.time(), 0.0);
    let issuer = Issuer::new();
    let (anchor, cms) = signed(&issuer);
    let periods = json!([{ "from": "1970-01-01T00:00:00Z", "until": "1970-01-01T00:00:01Z" }]);

    let verdict = judge(&cms, within_periods(&anchor, periods), at);

    assert_eq!(verdict.status, TrustStatus::Trusted, "{:?}", verdict.reason);
}

/// A period whose `until` is `null` has no end. One with no `until` at all
/// breaks upstream's type, and `Date.parse(undefined)` is `NaN`, so it never
/// counts.
// ts: packages/core/signature/src/trust.ts:855
#[test]
fn an_anchor_period_without_until_never_counts() {
    let issuer = Issuer::new();
    let (anchor, cms) = signed(&issuer);

    let open = json!([{ "from": "1969-12-31T00:00:00Z", "until": null }]);
    let verdict = judge(&cms, within_periods(&anchor, open), ValidationTime::Now);
    assert_eq!(verdict.status, TrustStatus::Trusted, "{:?}", verdict.reason);

    for absent in [
        json!([{ "from": "1969-12-31T00:00:00Z" }]),
        json!([{ "from": "1969-12-31T00:00:00Z", "until": { "$undefined": true } }]),
    ] {
        let verdict = judge(&cms, within_periods(&anchor, absent.clone()), ValidationTime::Now);
        assert_eq!(verdict.problem, Some(TrustProblem::OutsideLimits), "{absent}");
        assert_eq!(
            verdict.reason.as_deref(),
            Some("\"Period anchor\" did not count at 1970-01-01T00:00:00.000Z")
        );
    }
}

/// `{ anchors: async () => [anchor], timestampAnchors: async () => [] }`, or
/// without `timestampAnchors` when `separate` is false.
struct Bare {
    anchor: Vec<u8>,
    separate: bool,
}

impl TrustPort for Bare {
    fn anchors(&self) -> Promise<Vec<Vec<u8>>> {
        Promise::resolved(vec![self.anchor.clone()])
    }

    fn timestamp_anchors(&self) -> Option<Promise<Vec<Vec<u8>>>> {
        self.separate.then(|| Promise::resolved(Vec::new()))
    }

    fn has_timestamp_anchors(&self) -> bool {
        self.separate
    }

    fn has_qualification(&self) -> bool {
        false
    }
}

/// A port with timestamp anchors of its own gives each bare anchor the one
/// use it was asked for; one without gives every use.
// ts: packages/core/signature/src/anchors.ts:364
#[test]
fn a_bare_anchor_has_only_the_use_asked_for_when_its_port_has_timestamp_anchors() {
    let issuer = Issuer::new();
    let anchor = issuer.anchor_named("Bare anchor", 0);
    let uses = |separate: bool, r#use: TrustUse| {
        let port: Rc<dyn TrustPort> = Rc::new(Bare { anchor: anchor.clone(), separate });
        let request = TrustRequest {
            r#use,
            at: "1970-01-01T00:00:00.000Z".into(),
            at_kind: AtKind::Now,
            check: TrustCheck::new(),
            certificate: anchor.clone(),
            candidates: Vec::new(),
        };
        let answer = combine_trust(vec![port]).trust_anchors(&request).expect("it has the member");
        let answer = block_on(async move { answer.await }).expect("an answer");
        answer.anchors.into_iter().map(|anchor| anchor.uses).collect::<Vec<_>>()
    };
    let every = vec![TrustUse::Signatures, TrustUse::Certification, TrustUse::Timestamps];

    assert_eq!(uses(true, TrustUse::Signatures), vec![vec![TrustUse::Signatures]]);
    assert_eq!(uses(true, TrustUse::Certification), vec![vec![TrustUse::Certification]]);
    // Asked for a timestamp, it answers its own list, which is empty.
    assert_eq!(uses(true, TrustUse::Timestamps), Vec::<Vec<TrustUse>>::new());
    assert_eq!(uses(false, TrustUse::Signatures), vec![every.clone()]);
    assert_eq!(uses(false, TrustUse::Timestamps), vec![every]);
}
