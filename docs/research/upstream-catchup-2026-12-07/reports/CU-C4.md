# CU-C4: signing engine and `signature-core`

The four items of CU-C3's work order for this job are in. `API_VERSION` is `"3.6"`. #1209's issuer
search toward the anchors replaces the chain engine's, and the issuer-cycle guard goes with it
(CU-C4-D2). #1208's room sizing is `crates/plugins/signature-core/src/room.rs`, and `sign()` asks
`prepare` for the room it works out. #1212's three `runCandidateDigestTests` are Rust tests. Both
`cargo test` failures CU-C3 left are fixed: `cargo test --workspace` is 3,811 passed, 0 failed,
2 ignored. The 7 trust tests are 6 vectors and a Rust test; the 10 room tests are 12 vectors and
3 Rust tests. Every check the brief names passes. No Rust-only divergence was added, and one was
removed. Decisions are in [`../decisions/CU-C4.md`](../decisions/CU-C4.md).

R11 needed no change. A file with no `/ID` gets one random value in both halves of its new `/ID`
from the TypeScript engine too, and both engines take it from the runtime's save (CU-C4-D4).

## Commits

All on `research/catchup-2026-12-07-plugins`, made in container worktree `/workspaces/wt/CU-C2`
with the container git identity, after `8267c80e0`.

| Commit | Summary |
|---|---|
| `40a959795` | `test(plugin-conformance): cross-signed and reissued trust cases (#1209)` |
| `09d65351a` | `fix(signature-core): search issuers toward the anchors (#1209)` |
| `e66ced068` | `fix(epdf-engine): API version 3.6` |
| `216ac47ee` | `test(plugin-conformance): room cases for sign() (#1208)` |
| `449dd35f4` | `feat(signature-core): work out the room a signing reserves (#1208)` |
| `83b2134b6` | `test(epdf-engine): a candidate's digest is not reproducible (#1212)` |
| `9455eb672` | `fix(signature-core): convert a passed room as JavaScript does (#1208)` |
| `19d77a72d` | `test(plugin-conformance): regenerate coverage.json` |
| the commit that adds this file | CU-C4 report, decisions, ledger, scripts, the CU-C3 record fix |

## #1209: issuers toward the anchors

`ChainEngine::find_issuer` in `crates/plugins/signature-core/src/trust.rs` is now upstream's
`issuersTowardAnchors` (`packages/core/signature/src/trust.ts:289-349`). It builds the issuer graph
once per validation, from the target outward, and answers each certificate with only the issuers
one step closer to an anchor. `first_without_issuer` takes anchors and others apart, looks among
the anchors first, and stops at an anchor (`trust.ts:355-370`). The trusted list goes in as the
anchors (`trust.ts:257-266`). Pool indices stand in for pkijs's object identity, as before.

The 7 tests of "cross-signed and reissued certificates" in
`packages/core/signature/test/trust.test.ts` are 6 `trust-*` cases in `core/signature-trust.json`
plus `crates/plugins/signature-core/tests/cross_signed.rs` (CU-C4-D1). The fixtures follow
`packages/core/signature/test/helpers/pki.ts`: no key identifiers, issuers found by name. A seventh
vector, `trust-cyclic-issuers`, covers the fixture whose deviation CU-C4-D2 removes.

RED, on the Rust before `09d65351a`: `trust_matches_the_typescript` failed 14 cases
(`/workspaces/logs/CU-C4/red-trust-new.log`). Nine are CU-C3's, where the reason changed. Five are
new: `trust-cross-signed-anchor`, `-cross-signed-intermediate` and `-issued-each-other` came out
"untrusted" where TypeScript says "trusted", `-cross-signed-fails-at-anchor` blamed the anchor's
missing issuer, and `-cyclic-issuers` said "Certificate issuers form a cycle" where TypeScript says
"Incorrect name chaining". `trust-rolled-over-root` and `trust-cross-signed-dead-end` already
passed. `cross_signed.rs` failed with "no certificate was found that issued "Cross Anchor""
(`red-trust-tsa.log`).

GREEN: `conformance.rs` 8 of 8 and `cross_signed.rs` 1 of 1 (`green-trust.log`,
`green-trust-tsa.log`). `green-trust.log` also shows `tests/chain_cycle.rs` failing once the guard
was gone; that test asserted the deviation and was removed with it.

## API version

`crates/epdf-engine/src/features/changes/kinds.rs:13` is `"3.6"`. RED:
`every_change_kind_has_the_version_it_arrived_in` failed with "the API version moved". GREEN: 18 of
18 in `change_ops.rs` (`api-version.log`).

## #1208: the room a signing reserves

`room.rs` ports `roomFor`, `reserveAdvice`, `declaredSize`, `measuredSize` and `longestSignatureOf`
from `packages/core/signature/src/room.ts`. `reserve_advice` left `gate.rs`, which imports it, as
`gate.ts` does. `cms.rs` gained `detached_cms_size`, which drafts the CMS as `build_detached_cms`
does and measures it with a stand-in signature of the key's longest length. `CmsSigner` and
`HttpTimestampAuthorityOptions` gained `max_cms_bytes: Option<f64>`, and `remote_signer` takes it as
a second argument. `sign_after_prepare` calls `room_for` once the profile is known and puts
`contentsSizeBytes` in the prepare request only when there is one; `TIMESTAMPED_CONTENTS_SIZE` is
gone. The harness's `cms_signer` reads `maxCmsBytes` (a non-number becomes NaN, which `room_for`
refuses as `InvalidArg`), and its `sign` passes the timestamp authority through `sign_with`.

The 10 `room.test.ts` tests are 12 `room-*` cases in `core/signature-document.json` over a document
whose `prepare` refuses, so each trace ends at the room asked for or the refusal before it
(CU-C4-D3). Upstream's `detachedCmsSize` gives the boundary rooms at generation time;
`room-raw-rsa2048`'s three are 1,358, 2,117 and 2,876 bytes
(`/workspaces/logs/CU-C4/room-cases-ts.txt`). `tests/room.rs` checks the measured size against a
real signing and that the two signers carry `max_cms_bytes` only when given.

RED: `tests/room.rs` did not compile, 6 errors, `detached_cms_size` and `max_cms_bytes` missing
(`red-room.log`). The vectors failed 11 of 47 `signature-document` cases; `room-max-cms-no-size`
already passed, since neither engine asks for a room there (`red-room-vectors.log`). GREEN: all
`epdf-signature-core` tests pass (`green-room.log`).

A second pass found that `to_number`, the stand-in for JavaScript's `Number()` on a passed
`contentsSizeBytes` or `maxCmsBytes`, read only plain decimals. `9455eb672` makes it
`StringToNumber` (hex, octal and binary integers, `Infinity`, JavaScript's white space) and
`ToPrimitive` for arrays. RED: the new unit test
`room::tests::a_room_passed_as_another_type_compares_as_javascript_converts_it` failed on `"0x10"`,
NaN for 16 (`red-tonumber.log`). GREEN: 59 of 59 in the crate (`green-tonumber.log`); the signature
plugin's 24 tests pass on top of it (`sig-plugin-tip.log`); clippy with `-D warnings` is clean
(`clippy-tonumber.log`). No vector covers this conversion; upstream's tests pass numbers only.

## #1212: a candidate's digest is not reproducible

`crates/epdf-engine/tests/signature_digest.rs` has the three tests:
`two_candidates_from_the_same_inputs_and_signing_time_differ`,
`two_candidates_of_an_encrypted_file_differ_too`, and
`a_signed_revision_gets_a_new_second_half_of_its_id_and_an_encrypted_file_keeps_its_first`. The
last reopens the stamped `encrypted_hello_world_r3.pdf` with password `âge` and finds its pages and
its one signature, which CU-C3's probe left out.

There is no RED: the behaviour comes from the runtime's save, so the tests passed on their first run
(`digest-tests.log`). To show they can fail, a copy with every `assert_ne!` turned into
`assert_eq!` failed all three (`digest-mutation.log`, CU-C4-D5).

## R11: a file with no `/ID`

`/workspaces/scripts/cu-c4/id-probe.mts` signed `unsigned_sigfield.pdf` twice through the
TypeScript engine on the wasm32 runtime, once with a signature and once with a document timestamp.
Each signed file's `/ID` has two equal halves and a new value each time. The encrypted fixture keeps
its first half `9b744068…` and gets a new second half (`id-probe-ts.log`). The Rust engine does the
same with PDFium `d70edea37`. Both values come from the runtime's save, so nothing changed
(CU-C4-D4). `remote_signer`'s doc comment says what a remote signer sees.

## Tests

All in the container, `CARGO_TARGET_DIR=/workspaces/target`, PDFium linux-arm64 `d70edea37`. The
full run was at `83b2134b6`. `9455eb672` changes only `room.rs`'s number conversion and was
checked with the crate's and the signature plugin's tests.

| Check | CU-C3 (`888971a26`) | Now (`83b2134b6`) |
|---|---|---|
| `cargo test --workspace --no-fail-fast` | 3,803 passed, 2 failed, 2 ignored | 3,811 passed, 0 failed, 2 ignored |
| engine `:check` scripts | 36 of 36 | 36 of 36 |
| engine vectors regenerated twice | identical, `d7c2479b` over 76 files | identical, `d7c2479b` over 76 files |
| plugin vectors regenerated twice | identical, `9c9b67dd` over 129 files | identical, `3167b491` over 129 files |
| `coverage.json` regenerated twice | `27e2d550` | `53dd6ed8` both times |
| plugin `vectors:check`, `coverage:check`, `test:harness`, `typecheck` | 4 of 4 | 4 of 4 |
| plugin `replay:check` | fails: 9 cases | 125 vector files, 16,168 cases, all replayed |

The 12-01 signing-flow vectors are among the engine and plugin vectors above and replay unchanged.
Only the three files this job extends differ from CU-C3: `core/signature-trust.json.zst` (+7 cases),
`core/signature-parse.json.zst` (+9, the new fixtures' parse cases) and
`core/signature-document.json.zst` (+12). `git diff --stat 8267c80e0..19d77a72d` over both
`vectors/` trees lists those three and `coverage.json`, nothing else.

## Not ported, and what is left

Two parts of the `room.test.ts` tests have no Rust pass (CU-C4-D3). The second half of "a raw key
whose signature and token need more than 16 KB signs in one go" needs a live engine and a
timestamp authority; the gate's `too-large` refusal is covered by `gate-too-large`. A raw key whose
signature passes 4 MiB (`packages/core/signature/src/room.ts:71-76`) needs a 4 MiB certificate
chain to reach and is left to CU-C6, which owns `room.ts`'s uncovered lines.

CU-C6 owns the signature plugin's readers of `maxCmsBytes` and `contentsSizeBytes`. Until then
the plugin passes `max_cms_bytes: None` (CU-C4-D6). CU-C7 owns `max_cms_bytes` on the UniFFI
records (CU-C3-D5). CU-C5 is untouched: nothing in `epdf-kernel` or the plugin's read and sync
changed.

## Record fixes

`reports/CU-C3.md:6-7` said no vector records a digest. The plugin vectors do record digests, as
fixed test inputs, so the sentence now says no engine vector records a digest or an `/ID`, and the
plugin vectors' digests are fixed test inputs.

## Container

| Path | Contents |
|---|---|
| `/workspaces/wt/CU-C2` | At the records commit, clean |
| `/workspaces/scripts/cu-c4/` | This job's scripts, copied to [`../scripts/cu-c4/`](../scripts/cu-c4/) |
| `/workspaces/logs/CU-C4/` | Logs; `after/` is the full run, `regen1/` both regeneration runs |

Clippy ran in throwaway target directories that were deleted afterwards.
