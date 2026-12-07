# CU-C3: failing `cargo test` cases at `888971a26`

`cargo test --workspace --no-fail-fast` at `888971a26` (the vectors regenerated for upstream
`00d5eaf190`): 3,803 passed, 2 failed, 2 ignored, in 2 crates. No Rust changed after `30d1e2535`.
Source: `/workspaces/logs/CU-C3/after/cargo-by-crate.tsv` and `replay-cases.tsv` in the container.
A replay reports a case's first difference only. Job is the plan's job that owns the fix.

## `epdf-engine` (1)

| Test (`crates/epdf-engine/tests/`) | First difference | Cause | Upstream | Job |
|---|---|---|---|---|
| `change_ops.rs` `every_change_kind_has_the_version_it_arrived_in` | "the API version moved": `changes/kinds.json` says `3.6`, the crate `3.5` (`crates/epdf-engine/tests/change_ops.rs:463`) | `API_VERSION` is `"3.5"` at `crates/epdf-engine/src/features/changes/kinds.rs:13`; upstream reads it from `@embedpdf/engine-core`'s `package.json` (`packages/engine/core/src/wire/apiVersion.ts:31`), which the release moved to `3.6.0`. No `*_SINCE` constant moved. | #1206 (`0ab6fa729`) | CU-C4 |

## `epdf-signature-core` (1)

| Test (`crates/plugins/signature-core/tests/`) | First difference | Cause | Upstream | Job |
|---|---|---|---|---|
| `conformance.rs` `trust_matches_the_typescript` | 9 of 96 cases in `core/signature-trust.json`, each at step 2 `$.settled[0].resolved.reason`: TS gives the path builder's reason, Rust "no certificate was found that issued …" (and a `withoutIssuer` TS no longer has) | `first_without_issuer` (`crates/plugins/signature-core/src/trust.rs:359`) climbs past an anchor to look for its issuer. Upstream stops at an anchor (`packages/core/signature/src/trust.ts:365`), searches anchors first (`trust.ts:266`), and gives PKI.js a `findIssuer` that only steps toward an anchor (`issuersTowardAnchors`, `trust.ts:262`, `:289-349`), so a path that reaches its anchor and fails there is judged on why it fails | #1209 (`dc26f0b86`) | CU-C4 |

The 9 cases: `trust-expired-signer` ("The certificate is either not yet valid or expired"),
`trust-ca-without-basic-constraints`, `trust-ca-without-cert-sign`, `trust-issuer-not-ca`,
`trust-ca-critical-not-ber`, `trust-ca-path-length-only` ("One of intermediate certificates is not a
CA certificate"), `trust-tampered-signer`, `trust-aki-issuer-only` ("No valid certificate paths
found") and `trust-policy-two-certificates` ("Policy mapping prohibited"). In each the anchor is the
intermediate the old message named, so the old walk went one step past the anchor.

The same 9 cases are the only `replay:check` failures (`plugconf.replay:check.log`: "1 replay
problems: core/signature-trust.json: 9 cases failed in the replay").
