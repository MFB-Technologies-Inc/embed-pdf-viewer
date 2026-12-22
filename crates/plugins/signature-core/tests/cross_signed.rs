//! Upstream #1209, `trust.test.ts` "a timestamp authority is trusted through
//! its anchor when a cross-signed copy is offered". The signer cases of that
//! block are vectors (`trust-cross-signed-*`, `trust-rolled-over-root`,
//! `trust-issued-each-other`); the generator has no call that judges a
//! timestamp authority alone, so this one is checked here, over the
//! `crossTsa` fixture: a CMS whose signer is the authority, read as a token.

use std::cell::RefCell;
use std::rc::Rc;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use epdf_kernel::rt::{self, Promise};
use epdf_signature_core::cert::Certificate;
use epdf_signature_core::parse::parse_cms_internal;
use epdf_signature_core::trust::{
    TimestampAuthorityInput, TrustPort, TrustStatus, ValidationTime, validate_timestamp_authority,
};

fn fixture(section: &str, name: &str) -> Vec<u8> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../tooling/plugin-conformance/fixtures/signature/fixtures.json"
    );
    let json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    STANDARD.decode(json[section][name].as_str().unwrap()).unwrap()
}

/// `{ anchors: async () => [], timestampAnchors: async () => [anchor] }`.
struct TimestampAnchors(Vec<Vec<u8>>);

impl TrustPort for TimestampAnchors {
    fn has_qualification(&self) -> bool {
        false
    }

    fn anchors(&self) -> Promise<Vec<Vec<u8>>> {
        Promise::resolved(Vec::new())
    }
    fn timestamp_anchors(&self) -> Option<Promise<Vec<Vec<u8>>>> {
        Some(Promise::resolved(self.0.clone()))
    }

    fn has_timestamp_anchors(&self) -> bool {
        true
    }
}

#[test]
fn a_timestamp_authority_is_trusted_through_its_anchor_when_a_cross_signed_copy_is_offered() {
    let token = parse_cms_internal(&fixture("cms", "crossTsa")).expect("the token parses");
    let offered: Vec<Certificate> = ["crossCa", "crossAnchorCopy"]
        .iter()
        .map(|name| Certificate::from_ber(&fixture("certs", name)).unwrap())
        .collect();
    let trust: Rc<dyn TrustPort> = Rc::new(TimestampAnchors(vec![fixture("certs", "crossAnchor")]));
    // Inside the fixtures' validity, 2020 to 2045.
    let gen_time = 1_700_000_000_000.0;
    let at = ValidationTime::Timestamp { stamped_at: "2023-11-14T22:13:20.000Z".into() };

    let out = Rc::new(RefCell::new(None));
    let slot = out.clone();
    rt::spawn(async move {
        *slot.borrow_mut() = Some(
            validate_timestamp_authority(TimestampAuthorityInput {
                token: &token,
                certificates: &offered,
                trust: Some(trust),
                trust_check: None,
                at: Some(at),
                gen_time,
                checks: None,
            })
            .await,
        );
    });
    rt::run_until_stalled();
    let verdict = out.borrow_mut().take().expect("validation settled").expect("no error");

    assert_eq!(verdict.status, TrustStatus::Trusted, "{:?}", verdict.reason);
    assert_eq!(
        verdict.path,
        Some(vec![
            fixture("certs", "crossTsa"),
            fixture("certs", "crossCa"),
            fixture("certs", "crossAnchor"),
        ])
    );
}

/// A port that answers `timestampAnchors()` and logs which member was asked.
struct Logging {
    timestamp_anchors: Vec<Vec<u8>>,
    asked: Rc<RefCell<Vec<&'static str>>>,
}

impl TrustPort for Logging {
    fn has_qualification(&self) -> bool {
        false
    }

    fn anchors(&self) -> Promise<Vec<Vec<u8>>> {
        self.asked.borrow_mut().push("anchors");
        Promise::resolved(Vec::new())
    }
    fn timestamp_anchors(&self) -> Option<Promise<Vec<Vec<u8>>>> {
        self.asked.borrow_mut().push("timestampAnchors");
        Some(Promise::resolved(self.timestamp_anchors.clone()))
    }

    fn has_timestamp_anchors(&self) -> bool {
        true
    }
}

/// The port says it has timestamp anchors only by answering
/// `timestamp_anchors()`: the authority is judged against that list alone,
/// and `anchors()` isn't asked.
#[test]
fn a_port_that_answers_timestamp_anchors_is_asked_for_them_and_nothing_else() {
    let token = parse_cms_internal(&fixture("cms", "crossTsa")).expect("the token parses");
    let offered: Vec<Certificate> = ["crossCa", "crossAnchorCopy"]
        .iter()
        .map(|name| Certificate::from_ber(&fixture("certs", name)).unwrap())
        .collect();
    let asked = Rc::new(RefCell::new(Vec::new()));
    let trust: Rc<dyn TrustPort> = Rc::new(Logging {
        timestamp_anchors: vec![fixture("certs", "crossAnchor")],
        asked: asked.clone(),
    });
    let at = ValidationTime::Timestamp { stamped_at: "2023-11-14T22:13:20.000Z".into() };

    let out = Rc::new(RefCell::new(None));
    let slot = out.clone();
    rt::spawn(async move {
        *slot.borrow_mut() = Some(
            validate_timestamp_authority(TimestampAuthorityInput {
                token: &token,
                certificates: &offered,
                trust: Some(trust),
                trust_check: None,
                at: Some(at),
                gen_time: 1_700_000_000_000.0,
                checks: None,
            })
            .await,
        );
    });
    rt::run_until_stalled();
    let verdict = out.borrow_mut().take().expect("validation settled").expect("no error");

    assert_eq!(verdict.status, TrustStatus::Trusted, "{:?}", verdict.reason);
    assert_eq!(*asked.borrow(), vec!["timestampAnchors"]);
}
