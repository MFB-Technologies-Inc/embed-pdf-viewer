//! `vectors/core/signature-*.json`, generated from `packages/core/signature`.

use epdf_signature_core::harness::{SignatureHarness, functions};
use plugin_conformance::{Registry, assert_suite};

fn replay(file: &str) {
    assert_suite(file, &Registry::new().with(SignatureHarness), &functions());
}

#[test]
fn parse_matches_the_typescript() {
    replay("core/signature-parse.json");
}

#[test]
fn verify_build_and_gate_match_the_typescript() {
    replay("core/signature-verify.json");
}

#[test]
fn trust_matches_the_typescript() {
    replay("core/signature-trust.json");
}

#[test]
fn anchors_match_the_typescript() {
    replay("core/signature-anchors.json");
}

#[test]
fn qualification_matches_the_typescript() {
    replay("core/signature-qualification.json");
}

#[test]
fn path_limits_match_the_typescript() {
    replay("core/signature-paths.json");
}

#[test]
fn sign_and_validate_match_the_typescript() {
    replay("core/signature-document.json");
}

#[test]
fn signers_match_the_typescript() {
    replay("core/signature-signers.json");
}

#[test]
fn timestamps_over_http_and_the_revocation_route_match_the_typescript() {
    replay("core/signature-timestamp.json");
}

#[test]
fn revocation_long_term_and_collecting_match_the_typescript() {
    replay("core/signature-revocation.json");
}

#[test]
fn trusted_timestamps_long_term_and_answers_match_the_typescript() {
    replay("core/signature-long-term.json");
}

/// What the holder of a key states, and the strict reader of DER (upstream
/// #1285).
#[test]
fn claims_match_the_typescript() {
    replay("core/signature-claims.json");
}

#[test]
fn stating_claims_matches_the_typescript() {
    replay("core/signature-stating.json");
}
