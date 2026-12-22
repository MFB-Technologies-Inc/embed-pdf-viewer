//! `validateCertificatePath`: upstream's `qualification.test.ts`
//! "validateCertificatePath()" block, over the fixture certificates in place
//! of a test certificate authority (the crate has none). The fixtures are
//! valid from 2020 to 2045.

use std::cell::RefCell;
use std::rc::Rc;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use epdf_kernel::rt;
use epdf_signature_core::validate_certificate_path;

const AT: &str = "2026-01-15T00:00:00.000Z";

fn fixture(name: &str) -> Vec<u8> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../tooling/plugin-conformance/fixtures/signature/fixtures.json"
    );
    let json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    STANDARD.decode(json["certs"][name].as_str().unwrap()).unwrap()
}

fn path(certificate: &[u8], anchor: &[u8], at: &str) -> Option<Vec<Vec<u8>>> {
    let (certificate, anchor, at) = (certificate.to_vec(), anchor.to_vec(), at.to_string());
    let out = Rc::new(RefCell::new(None));
    let slot = out.clone();
    rt::spawn(async move {
        *slot.borrow_mut() = Some(validate_certificate_path(&certificate, &anchor, &[], &at).await);
    });
    rt::run_until_stalled();
    let settled = out.borrow_mut().take();
    settled.expect("the search settled").expect("within the limits")
}

// ts: packages/core/signature/test/qualification.test.ts:514
#[test]
fn a_direct_match_still_requires_a_readable_certificate() {
    let bytes = [1u8, 2, 3];
    assert_eq!(path(&bytes, &bytes, AT), None);
    let root = fixture("root");
    assert_eq!(path(&root, &root, AT), Some(vec![root.clone()]));
}

// ts: packages/core/signature/test/qualification.test.ts:525
#[test]
fn invalid_validation_times_cannot_produce_a_path() {
    let (leaf, inter) = (fixture("leaf"), fixture("inter"));
    for at in ["not-a-date", "2025-02-30T00:00:00Z", ""] {
        assert_eq!(path(&leaf, &inter, at), None, "{at}");
        assert_eq!(path(&leaf, &leaf, at), None, "{at}");
    }
}

// ts: packages/core/signature/test/qualification.test.ts:534
#[test]
fn a_path_from_the_listed_certificate_to_the_one_judged_at_a_time() {
    let (leaf, inter) = (fixture("leaf"), fixture("inter"));
    assert_eq!(path(&leaf, &inter, AT), Some(vec![leaf.clone(), inter.clone()]));
    assert_eq!(path(&leaf, &fixture("otherRoot"), AT), None);
    // Before the certificates were issued, no path holds.
    assert_eq!(path(&leaf, &inter, "2001-01-01T00:00:00Z"), None);
    assert_eq!(path(&[1, 2, 3], &inter, AT), None);
}

// ts: packages/core/signature/test/qualification.test.ts:572
#[test]
fn the_anchor_counts_by_its_name_and_key_its_own_dates_and_whether_it_says_it_is_an_authority_dont()
{
    let leaf = fixture("leaf");
    // The intermediate's name and key, in a certificate that ran out in 2010.
    let expired = fixture("interExpired");
    assert_eq!(path(&leaf, &expired, AT), Some(vec![leaf.clone(), expired.clone()]));
    // An anchor that says it is no authority.
    let (under, not_ca) = (fixture("leafUnderNotCa"), fixture("interNotCa"));
    assert_eq!(path(&under, &not_ca, AT), Some(vec![under.clone(), not_ca.clone()]));
}

/// `validate_certificate_path` with `intermediates`, settled.
fn path_through(
    certificate: &[u8],
    anchor: &[u8],
    intermediates: Vec<Vec<u8>>,
) -> Result<Option<Vec<Vec<u8>>>, String> {
    let (certificate, anchor) = (certificate.to_vec(), anchor.to_vec());
    let out = Rc::new(RefCell::new(None));
    let slot = out.clone();
    rt::spawn(async move {
        let found = validate_certificate_path(&certificate, &anchor, &intermediates, AT).await;
        *slot.borrow_mut() = Some(found.map_err(|error| error.message));
    });
    rt::run_until_stalled();
    let settled = out.borrow_mut().take();
    settled.expect("the search settled")
}

/// Not an upstream case: an intermediate that is the certificate judged or
/// the anchor is passed over (`trust.ts:983`), so the path is the same
/// whether a caller lists them or not.
#[test]
fn the_certificate_and_the_anchor_listed_among_the_intermediates_are_passed_over() {
    let (leaf, inter, root) = (fixture("leaf"), fixture("inter"), fixture("root"));
    let expected = Some(vec![leaf.clone(), inter.clone(), root.clone()]);
    assert_eq!(path_through(&leaf, &root, vec![inter.clone()]), Ok(expected.clone()));
    assert_eq!(
        path_through(&leaf, &root, vec![leaf.clone(), inter.clone(), root.clone()]),
        Ok(expected)
    );
}

/// Not an upstream case: `MAX_OFFERED_CERTIFICATES` intermediates are
/// searched, one more is refused (`trust.ts:989-991`), and a copy of the
/// certificate or the anchor among them is not counted (`trust.ts:983`).
#[test]
fn a_thousand_intermediates_are_searched_and_one_more_is_refused() {
    let (leaf, inter, other) = (fixture("leaf"), fixture("inter"), fixture("otherRoot"));
    let listed = |count: usize| {
        let mut all = vec![other.clone(); count - 1];
        all.push(inter.clone());
        all
    };
    assert_eq!(
        path_through(&leaf, &fixture("root"), listed(1000)),
        Ok(Some(vec![leaf.clone(), inter.clone(), fixture("root")]))
    );
    // The certificate and the anchor are passed over before the count.
    let mut with_copies = listed(1000);
    with_copies.push(leaf.clone());
    with_copies.push(fixture("root"));
    assert_eq!(
        path_through(&leaf, &fixture("root"), with_copies),
        Ok(Some(vec![leaf.clone(), inter.clone(), fixture("root")]))
    );
    assert_eq!(
        path_through(&leaf, &fixture("root"), listed(1001)),
        Err("more than 1000 intermediate certificates".to_string())
    );
}
