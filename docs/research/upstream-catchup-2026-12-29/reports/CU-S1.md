# CU-S1: claimed attributes

The signature core states and reads claimed attributes as upstream #1285 does. A raw key's claims go
into the signed attributes of a CAdES signature, `sign()` reads them once at the start, and the room
it reserves counts them. A parsed CMS has `claimed_attributes` and `claimed_attributes_problem`. No
verdict depends on either, and the doc comments say a claim is the signer's word.

New: `crates/plugins/signature-core/src/claims.rs`, and `der_problem` in
`crates/plugins/signature-core/src/der.rs`. Native signers state nothing yet: `signer_port` in
`crates/plugins/signature/src/ffi/ports.rs` passes an empty list until CU-H changes that interface.

## Vectors

All 13 `core/signature-*.json` files replay, 946 cases, where 7 of the 13 were red before. In
`plugins/signature.json` the three cases of this task are green. `plugins/signature-reveal.json` stays
red, 3 of 3; [CU-V](CU-V.md) lists it under CU-P4.

## Tests ported

| Upstream file               | Here                                                                                    |
| --------------------------- | --------------------------------------------------------------------------------------- |
| `test/cms/claims.test.ts`   | `crates/plugins/signature-core/tests/claims.rs`, all 21                                 |
| `test/der-encoding.test.ts` | `crates/plugins/signature-core/tests/der_encoding.rs`, all but one                      |
| `test/claims.test.ts`       | `crates/epdf-engine/tests/signature_claims.rs`, 6 of 7, over the real engine            |
| `test/room.test.ts`         | no new case, only a new argument; `crates/plugins/signature-core/tests/room.rs` follows |

`claims.test.ts:152`, that a change to the claims after the signing started has no effect, isn't
ported. A signing here owns its key, so a caller has nothing left to change, and a test of it could
not fail. A signer behind a foreign interface is CU-H's to test.

Five of them check less than upstream's do. "A list of withdrawn certificates" isn't ported, because
the crate has no `createTestCertificateAuthority`. For the same reason the OCSP answer and the issued
certificates are missing from two other `der-encoding` tests. The first test of `claims.test.ts` stores
certificates and no revocation answer, so it checks the verdict and the claims but not
`longTerm.enabled`. The vector case `lt-timestamped-enabled-claims` in `core/signature-long-term.json`
has both in one signature. And no Rust test states half a surrogate pair (CU-S1-D4).

## Against the TypeScript

One CMS with an email claim, built by both sides with the fixture `leaf` key over the same digest, has
the same 1,542 bytes (SHA-256 `0c4594e0be837ecc880043d82803a884092f81bbabdb32e8806574f605b21669`).
CAdES writes no signing time, so there is none to hold fixed.

A temporary probe compared 960,261 answers of `derProblem`, `claimsAttribute`, `claimedTextOf`,
`claimedBytesOf`, `readClaims`, `readElement` and `claimedText` on generated, mutated and random input.
None differed. The probe isn't committed.

Decisions CU-S1-D1 to CU-S1-D5 are in [`decisions-sigcore.md`](../decisions-sigcore.md).
