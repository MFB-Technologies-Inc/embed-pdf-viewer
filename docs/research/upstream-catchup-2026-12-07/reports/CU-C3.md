# CU-C3: vectors and the work order

The engine vectors and the plugin vectors were each regenerated twice, byte-identical both times
(engine sha list `d7c2479b` twice over 76 files, plugin `9c9b67dd` twice over 129). The plan
expected the signature vectors to differ between runs because of #1212. They don't: no engine
vector records a digest or an `/ID`, and the plugin vectors' digests are fixed test inputs, so there
is nothing to normalise (CU-C3-D1).
Two vector files changed, the two CU-C2 named: `changes/kinds.json` (`apiVersion` `3.5` to `3.6`)
and `core/signature-trust.json` (9 of 96 cases). All 36 engine `:check` scripts and all 4 plugin
checks pass again. `cargo test --workspace` goes from 3,805 passed at the merge to 3,803 passed and
2 failed: one in `epdf-engine` (the API version) and one in `epdf-signature-core` (the 9 trust
cases). No Rust changed.

None of the 53 tests upstream added or changed in the signing, kernel and pointer files has a Rust
test or vector. A probe shows the Rust engine already behaves as `runCandidateDigestTests` asks,
through PDFium `d70edea37`; it has no test that says so. H3's guards are untouched. R7's rebuild is
done: wasm32-eh at `15ef16e5f`, the Rust-core wasm32-eh payload, the `epdf-web` wasm payload, and
`core-wasm` vitest (182 of 182 in 15 files) and `test:gc` (16 of 16) pass. The work order is the
last section. Decisions are in [`../decisions/CU-C3.md`](../decisions/CU-C3.md).

## Commits

All on `research/catchup-2026-12-07-plugins`, made in container worktree `/workspaces/wt/CU-C2`
with the container git identity, after `e0b08a519`.

| Commit | Summary |
|---|---|
| `54847bda7` | `docs(catchup): CU-C2 record fixes` (below) |
| `4ee06839c` | `changes/kinds.json` regenerated: API version `3.6` |
| `71aca9269` | `core/signature-trust.json.zst` regenerated: 9 cases (#1209) |
| `888971a26` | `vectors/coverage.json` regenerated |
| the commit that adds this file | CU-C3 report, decisions, results and scripts |

## Engine vectors

`scripts/cu-c3/regen2x.sh` ran every engine group with a `:check` twice: identical logs, identical
sha256 lists, every group `ok`. This run's copy also keeps each run's `vectors/` so the two can be
compared case by case (`snapdiff.mjs`): 0 files differ between the runs. One file changed against
the merge, `changes/kinds.json`: `apiVersion` `3.5` to `3.6`, nothing else. That is the release
PR #1206 (`0ab6fa729`), which moved `@embedpdf/engine-core` to `3.6.0`; upstream reads the version
from that `package.json` (`packages/engine/core/src/wire/apiVersion.ts:31`). No `*_SINCE` constant
moved, and no vector gained an error string (`errgrep.log`).

The signature vectors (`vectors/signature/{long-term,protection,timestamp-field,validation-info}.json`)
did not change and did not differ between the runs. Their generator records "the fields the
upstream tests assert, no more, so that what the two engines may word or number differently (a
signing id, a digest, a candidate's bytes) is never compared"
(`tooling/engine-conformance/src/generate-signature-ltv-vectors.ts:19-25`). So #1212's random
second half of `/ID` reaches no vector, and nothing hashes over it.

## Plugin vectors

`TZ=UTC pnpm run vectors` twice: identical sha256 lists over 129 files, `prelude.js` included, and
0 files differ between the runs. One file changed, `core/signature-trust.json.zst`: 9 of 96 cases,
each in `trace[].settled[].resolved`, where `withoutIssuer` goes and `reason` changes from "no
certificate was found that issued …" to the path builder's own reason. `pnpm run coverage` twice
gave the same `coverage.json` (`27e2d550`), and `coverage:check` passes.

CU-C2 read the trust change as a failing path now judged on why it fails; the code confirms it. In
each of the 9 cases the anchor is the intermediate the old message named (`anchors('inter')` and its
kin, `tooling/plugin-conformance/src/suites/signature-core.ts:746-758`). Before #1209,
`firstWithoutIssuer` walked past the anchor and blamed the anchor's missing issuer. Now it stops at
an anchor (`packages/core/signature/src/trust.ts:365`), looks among the anchors first
(`trust.ts:266`), and PKI.js gets a `findIssuer` that only steps toward an anchor
(`issuersTowardAnchors`, `trust.ts:262`, `:289-349`), so the engine's reason stands.

## Tests

All in the container, `CARGO_TARGET_DIR=/workspaces/target`, PDFium linux-arm64 `d70edea37`.

| Check | Merge (CU-C2, `3abb49188`) | Now (`888971a26`) |
|---|---|---|
| `cargo test --workspace --no-fail-fast` | 3,805 passed, 0 failed, 2 ignored | 3,803 passed, 2 failed, 2 ignored |
| engine `:check` scripts | 35 of 36 | 36 of 36 (`engconf.all` hashes `27a10bbd`, as at `30d1e2535`) |
| plugin `vectors:check`, `coverage:check`, `test:harness`, `typecheck` | 2 of 4 | 4 of 4 |
| plugin `replay:check` | not run | fails: 9 cases, all in `core/signature-trust.json` |
| `core-wasm` vitest, `test:gc`, `typecheck` | not run | 182 of 182 in 15 files, 16 of 16, clean |
| `epdf-web` wasm tests | not run | 80 passed in 13 binaries |
| `epdf-node` addon | not run | 6 checks passed |
| TS `turbo run test` | CU-C2's numbers | not rerun: no file under `packages/` changed |

The two failures, with cause and job, are in
[`../results/CU-C3-cargo-failures.md`](../results/CU-C3-cargo-failures.md):
`crates/epdf-engine/tests/change_ops.rs` `every_change_kind_has_the_version_it_arrived_in` (CU-C4)
and `crates/plugins/signature-core/tests/conformance.rs` `trust_matches_the_typescript` (CU-C4).
The plain wasm32 payload with the Rust core still fails to link (`__cpp_exception` undefined), as
in every run since 2026-11-27 (CU-C6-D9 there); the wasm32-eh one links and `verify-rust-core.mjs`
reports "all 1071 bound functions match their bindings".

## R7: wasm32-eh at `15ef16e5f` and the wasm payloads

`scripts/build-wasm32-eh.sh` (CU-C1's, unchanged) ran in a fresh `debian:trixie` linux/amd64
container from CU-C1's runtime bundle at `catchup/2026-12-07-runtime` (`15ef16e5f`): sync 77 s,
compile 172 s, first attempt. The archive's `BUILD-METADATA.json` names `15ef16e5f…` and
`emsdkVersion` `4.0.0`.

| What | Where | sha256 |
|---|---|---|
| wasm32-eh archive | host `~/repos/embed-pdf-runtime-builds/c1207-15ef16e5f/` (with `SHA256SUMS`, logs, the script); container `/workspaces/pdfium/archives/libembedpdf-runtime-wasm32-eh-15ef16e5f.tar.gz` | `fdbe3075feddd0ebbf933a44ac3f685bb778321b460fb21acd8f07d2d87b31e9` |
| Its pin | `/workspaces/wasm32-eh-pin-15ef16e5f.json`, now also `/workspaces/wasm32-eh-pin.json` (CU-C3-D4); copy in `scripts/wasm32-eh-pin-15ef16e5f.json` | |
| Library in the checkout | `/workspaces/wt/CU-C2/packages/engine/runtime/build/libpdfium/wasm32-eh` | |
| Rust-core wasm32-eh payload | `/workspaces/logs/CU-C3/wasm/rust-core-lib/` (`embedpdf.wasm` `a52b77be`); the checkout's `npm/wasm32/lib` is back to prep's payload, as `wasm.sh` leaves it | |
| `epdf-web` payload for `core-wasm` | `/workspaces/wt/CU-C2/packages/core-wasm/wasm/` and `wasm-node/` (gitignored) | |

The payload build accepted the `15ef16e5f` archive for the `15ef16e5f` pin, which CU-C2 found the
`756731b45` one would not be.

## New upstream tests without a Rust pass

`scripts/cu-c3/new-tests.py` lists every `it(`/`test(` that `7b7201308..00d5eaf190` added or
changed in the signing, kernel and pointer test files and runners: 53 rows
([`../results/CU-C3-new-tests.tsv`](../results/CU-C3-new-tests.tsv)). A test's body runs to the next
call, so `runSignatureConformance.ts`'s three "changed" tests and `cancellable.test.ts`'s "without a
signal the call is returned as it is" only moved next to new text; their assertions did not change.
`plugin-context.test.ts`'s "a workspace controller cannot touch `doc`" did change (it asks
`isOpen()` around `destroy()`). No Rust test or vector covers any of them. By job:

CU-C4, `runCandidateDigestTests` (#1212), 3 tests in
`packages/engine/core/src/conformance/runSignatureConformance.ts`: two candidates from the same
inputs and signing time differ; two candidates of an encrypted file differ too; a signed revision's
`/ID` gets a new second half and an encrypted file keeps its first. The probe
(`scripts/cu-c3/digest-probe.rs`, copied into `crates/epdf-engine/tests/` for one run and removed)
says the Rust engine already does all three over the wire: signature and timestamp digests differ,
the encrypted file's (`encrypted_hello_world_r3.pdf`, password `âge`) differ, the signed
revisions' second halves are 32 hex digits and differ, and the encrypted file keeps its first half
`9b744068…` with a new second. Not probed: reopening the signed encrypted file with its password.
One thing to look at in CU-C4: for `unsigned_sigfield.pdf`, which has no `/ID`, both halves of the
new `/ID` are the same random value; upstream's test only asks about the second half.

CU-C4, room sizing (#1208, #1207), 15 tests: `packages/core/signature/test/room.test.ts` 10 (a
raw key's chain of one to four certificates measured as it signs; a large chain gets its size
rounded up and a token 10 KB more; the PKCS#7 profile measured with its signing time; a raw key
whose signature and token need more than 16 KB signs in one go; a room a raw key cannot fit is
refused before anything is prepared; a CMS key's `maxCmsBytes` is its room with the token on top;
the call's room wins over `maxCmsBytes`; a document timestamp's room is its authority's
`maxCmsBytes`; a `maxCmsBytes` that is no size is refused; `remoteSigner()` and
`httpTimestampAuthority()` carry `maxCmsBytes` only when given), and the plugin's 5 in
`packages/plugin/signature/test/signature.test.ts` ("the room reserved for the signature": the
call's room or 8192; a signing service's `maxCmsBytes`; `prepareSignature()` with a room and an
authority; a too-large signature refused with the room to ask for; a room outside 256 bytes to 4 MiB
refused with nothing prepared) plus `finish.integration.test.ts`'s "the room reserved for the
signature is the one the call asks for". The plugin's 6 land in CU-C6.

CU-C4, cross-signed anchor (#1209), 7 tests in `packages/core/signature/test/trust.test.ts`
("cross-signed and reissued certificates"): a signer trusted through its anchor when the CMS
carries a cross-signed copy of it; the same for a timestamp authority; a cross-signed intermediate
whose other issuer is not offered; a root rolled over to a new key; a dead end at the copy named
when no anchor is reached; a path that reaches the anchor and fails there not blamed on the copy;
certificates that issued each other end the search. The 9 regenerated trust vectors are the
existing cases this changes.

CU-C5, validation on close (#1211), 21 tests: `packages/core/main/test/cancellable.test.ts` 5
(`ctx.whileOpen` settles as the task does; the close rejects `instance-closed` at once and aborts
the task; an instance already closed rejects at once; nested in `ctx.cancellable`, the caller's
cancel reaches the task and lets go of the close; nested, a cancel and a close in one turn abort
the task once), `plugin-context.test.ts` 2 (`isOpen()` false from the start of the close, also to
the subscribers it tells; the workspace controller's `isOpen()` around `destroy()`),
`packages/plugin/signature/test/sync/validation.test.ts` 10, `validation.integration.test.ts` 4 and
`read/judging.test.ts` 1 (`validateField()` resolves its own check's verdict). The validation
titles are in the TSV.

CU-C6, pointer sources (#1204): `packages/framework/web/test/pointer-sources.test.ts`'s one
table test, "the pointer source of %s > $rule", which D-2's `core-wasm` test runs against the Rust
interaction plugin.

## Coverage gaps

`scripts/cu-c3/gaps.py` (range `7b7201308..00d5eaf190`): 46 uncovered statement lines upstream
added, in 4 files (`coverage-gaps.txt`, `7b7303fb`): `packages/core/main/src/cancellable.ts:52-57,
:59-64` (12, the `whileOpen` stop paths), `packages/core/signature/src/room.ts:59, :66-70, :72-76,
:82, :92, :105-111, :145-149` (25: the raw-key refusals, `declaredSize`, the ECDSA length),
`packages/plugin/signature/src/sync/validation.ts:73-78, :100-101` (8: `validate()` after a close,
the background lane's cancelled and closed exits) and `packages/plugin/signature/src/write/sign.ts:201`
(1: a call's `contentsSizeBytes` passed on). `scripts/cu-c3/capability-gaps.py` finds no new
capability member upstream added that a Rust harness lacks (`capability-gaps.txt`, `ab491b3c`):
#1207 and #1208 add input fields, not members.

## H3

H3's guards are untouched. `packages/core/annotation/src/update/edit.ts` (`9d2047dce`),
`edit-commit.ts` (`81ac85eea`) and `update/session.ts` (`56372a513`) have the same blob at
`7b7201308`, `00d5eaf190`, the merge and `888971a26`; upstream's range changes only
`packages/core/annotation/package.json` in that package. The guards are where 2026-12-01 found
them: `editUp`'s leader branch reads `record && measurementOf(...)` and clears the draft
(`edit-commit.ts:20-22`), the rotate and group commits skip a missing record (`edit-commit.ts:73`,
`:91`), and `forget` ends a gesture whose record left the view (`update/session.ts:78`, `:87`).

## Record fixes

`54847bda7` fixes two points from Task 2's review. `reports/CU-C2.md` cited
`packages/core/signature/test/revocation/interop.test.ts:82`, a CRL `nextUpdate` in another test;
it now cites the failing assertions (`interop.test.ts:126` in the test at `:119`, and `:248` in the
test at `:225`) and the certomancer fixture's OCSP validity, which ended `2026-11-14T21:39:30Z`
(`interop.test.ts:67`). `AGENT-BRIEF.md` named the container git identity by a person's name; it
now gives only `roanutil@users.noreply.github.com`.

## Work order

CU-C4, CU-C5 and CU-C6 run in sequence on `research/catchup-2026-12-07-plugins`; CU-C7 branches from
CU-C6's tip, CU-C8 from CU-C7's. TS sources are upstream's at `00d5eaf190`.

### CU-C4: signing engine and `signature-core` (#1212, #1208, #1209, #1206)

Failing now, to fix: both `cargo test` failures. Done when they pass, the trust vectors replay, and
the 3 digest tests, 10 room tests and 7 trust tests have Rust passes.

1. `API_VERSION` to `"3.6"` at `crates/epdf-engine/src/features/changes/kinds.rs:13`. Fixes
   `every_change_kind_has_the_version_it_arrived_in`.
2. #1212: `runCandidateDigestTests` as Rust tests beside `crates/epdf-engine/tests/signature_sign.rs`,
   with upstream's fixture `packages/engine/main/test/fixtures/encrypted_hello_world_r3.pdf`
   (password `âge`) and the reopen of the signed encrypted file. The probe says the behaviour is
   there; the tests are the work. No vector or generator needs a change for #1212 (CU-C3-D1).
3. #1209 in `crates/plugins/signature-core/src/trust.rs`: `issuersTowardAnchors` and its
   `issuerGraph` (`packages/core/signature/src/trust.ts:289-349`) as the chain engine's issuer
   search (`trust.rs:428` `find_issuer`), and `first_without_issuer` (`trust.rs:359`) taking anchors
   and others apart, anchors first, stopping at an anchor (`trust.ts:355-370`), with the trusted
   list passed as `trustedCerts` (`trust.ts:257-266`). Fixes `trust_matches_the_typescript`. Then
   the 7 `trust.test.ts` cases as plugin-conformance cases or Rust tests; they need the
   cross-signed and rolled-over certificates `packages/core/signature/test/helpers/pki.ts` gained.
4. #1208 in `signature-core`: `room.rs` from `packages/core/signature/src/room.ts` (`roomFor`,
   `reserveAdvice`, `declaredSize`, `measuredSize`, `longestSignatureOf`), with `reserve_advice`
   moved out of `gate.rs` (`gate.rs:165-176`, as `gate.ts` imports it now), `detachedCmsSize`
   in `cms.rs` (`packages/core/signature/src/cms/build.ts`), `max_cms_bytes: Option<f64>` on
   `CmsSigner` (`crates/plugins/signature-core/src/sign.rs:37`) and on `HttpTimestampAuthorityOptions`
   (`crates/plugins/signature-core/src/timestamp_http.rs:24`), and `sign_after_prepare`
   (`sign.rs:162`, the reserve at `:208-217`) taking the room from `room_for` in place of `TIMESTAMPED_CONTENTS_SIZE`. The
   harness's `cms_signer` (`crates/plugins/signature-core/src/harness.rs:281`) reads `maxCmsBytes`.
   Then the 10 `room.test.ts` cases.

### CU-C5: kernel close and signature validation (#1211)

Nothing fails now for this. Done when the 21 tests above have Rust passes and a validation that
settles after its document closed publishes nothing.

1. `epdf-kernel`: `cancellable` (`crates/epdf-kernel/src/cancellable.rs:9`) takes an optional
   lifetime signal, rejects `instance-closed` when it fires, stops at most once, and returns a
   promise with its own `abort` (`packages/core/main/src/cancellable.ts`). `PluginContext`
   (`crates/epdf-kernel/src/plugin.rs:139`) gains `is_open()` (lifetime not aborted, lease live,
   session phase not `closing`) and `while_open(task)`; the session's `Phase::Closing`
   (`crates/epdf-kernel/src/kernel.rs:72-78`, set at `kernel.rs:708`) must be visible to the
   context. The test context gets both, as `packages/core/main/src/testing.ts` does.
2. `epdf-plugin-signature`: `validate_raw` (`crates/plugins/signature/src/sync/validation.rs:31`)
   splits into a judge that publishes nothing and a publish that emits `onValidated` only while
   open; `validate()` throws `instance-closed` when the document closed during it; the background
   judgements run on a `latest("validation")` lane (the kernel has `latest`, `plugin.rs:1029`) and
   swallow `operation-cancelled` and `instance-closed`; every wait goes through
   `cancellable(signal, while_open(task))`. `read/judging.rs`'s `validateField` finds the field's
   verdict in its own call's verdicts (`findVerdict`, `packages/plugin/signature/src/read/signatures.ts:97`).
3. Each host that drives validation (browser through `epdf-web`, Swift, Kotlin, .NET through
   UniFFI) gets a test in CU-C7 or CU-C8 that a validation overtaken by a close reports nothing
   (Review Focus 3).

### CU-C6: plugin contract, integration, D-2 (#1207, #1204)

Done when the plugin's 6 room tests and D-2's table have Rust passes and the 12-01 CU-C6 rows are no
worse than `30d1e2535`.

1. `contents_size_bytes: Option<f64>` on `SignFieldInput` (`crates/plugins/signature/src/contract.rs:188`),
   `PrepareSignatureInput` (`contract.rs:224`) and `SignatureFinishOptions`
   (`crates/plugins/signature/src/write/finish.rs:49`), passed on as `packages/plugin/signature/src/write/sign.ts:200-201` and
   `:232-243` do: `sign()` leaves it to `room_for` when absent, `prepareSignature()` uses the call's
   or 16384 with an authority (`crates/plugins/signature/src/write/sign.rs:143`, `:451`). The
   harness readers `sign_input`, `finish_options` and `prepare_input`
   (`crates/plugins/signature/src/harness.rs:398`, `:414`, `:439`) read `contentsSizeBytes`, and
   `port_from`, `cms_signer`, `timestamp_authority_of` and `call_authority` (`harness.rs:162`,
   `:262`, `:283`, `:311`) and `authority_options_from_json` (`crates/plugins/signature/src/transport.rs:136`)
   read `maxCmsBytes`. The range check (256 bytes to 4 MiB) is the engine's and is already in Rust
   (`crates/epdf-engine/src/features/signature/mutator.rs:45`).
2. Generator cases for the 46 uncovered lines above, then `coverage:check`.
3. D-2. The Rust handlers clear their hover state on a move with no page as their TS handlers do,
   by reading the code; CU-C6's `core-wasm` test proves it at run time. The interaction hub sends a
   page-less move to every eligible handler's `on_hover` (`crates/plugins/interaction/src/controller.rs:644-655`),
   and a tool's own `on_hover` only with a page (`controller.rs:776-780`), as TS does
   (`packages/plugin/interaction/src/controller.ts:285`, `:357-358`).

   | Handler | Rust | TS | On a move with no page |
   |---|---|---|---|
   | annotation edit (hover, cursor) | `crates/plugins/annotation/src/tools/handlers.rs:247-258` | `packages/plugin/annotation/src/tools/handlers.ts:246-266` | both: `claim_cursor("annotation", null, 20)` and `hover_at(None)` |
   | annotation place, also the armed stamp tool (`annotation-stamp`) | `handlers.rs:106-110` through `follow_ghost`, `handlers.rs:56-66` | `handlers.ts:95` through `followGhost`, `handlers.ts:40-56` | both: `clear_ghost()` |
   | annotation draw | `handlers.rs:464-466` | `handlers.ts:503-504` | both: `follow_ghost`, so `clear_ghost()`; the distance and series previews need a point on their page and draw nothing |
   | stamp | none in `crates/plugins/stamp/src` | none in `packages/plugin/stamp/src` | the stamp ghost is the annotation place handler's (row above) |
   | link | `TapHandler` (`crates/plugins/link/src/ffi.rs:323`) has the trait's no-op `on_hover` (`crates/plugins/interaction/src/contract.rs:367`) | `packages/plugin/link/src` has no handler | neither holds hover state |
   | signature armed mark (not asked, checked too) | `crates/plugins/signature/src/tools/armed_mark.rs:193-195` | `packages/plugin/signature/src/tools/armed-mark.ts:112-114` | both: `preview(None, false)` |
   | form place (not asked, checked too) | `crates/plugins/form/src/tools/handlers.rs:292-310` | `packages/plugin/form/src/tools/handlers.ts:234-248` | both: `clear_ghost()` |

### CU-C7 and CU-C8: the new API each wrapper must expose (D-1)

The native wrappers reach signing through the UniFFI records in `crates/plugins/signature/src/ffi/`
(built by `epdf-uniffi`); .NET too, through the `uniffi-bindgen-cs` bindings
(`platforms/dotnet/EmbedPDF.Viewer/Plugins/Signature.Ffi.cs:4`, `using GSg =
uniffi.epdf_plugin_signature`). `epdf-capi` has no signing call, so the plan's "`epdf-capi` (.NET …)"
means these UniFFI records (CU-C3-D5). The native signer port `SignatureSigner`
(`crates/plugins/signature/src/ffi/ports.rs:71`) is a raw key, so the one CMS signer service the
native wrappers have is the timestamp authority, and `maxCmsBytes` goes there (CU-C3-D5, a question
for the user below).

Shared records, CU-C7 (Swift and Kotlin pick them up when their bindings regenerate):

| Record | File | New field |
|---|---|---|
| `SignatureSignInput` | `crates/plugins/signature/src/ffi/records.rs:1369` | `contents_size_bytes: Option<u32>`, `#[uniffi(default = None)]`, passed by `into_core` (`records.rs:1414`) |
| `SignaturePrepareInput` | `records.rs:1435` | the same, through `into_core` (`records.rs:1464`) |
| `SignatureFinishOptions` | `records.rs:1496` | the same, through `into_core` (`records.rs:1518`) |
| `SignatureTimestampAuthority` | `crates/plugins/signature/src/ffi/transport.rs:159` | `max_cms_bytes: Option<u32>`, into `HttpTimestampAuthorityOptions` in `signer()` (`transport.rs:181`) |

| Wrapper | Types and calls that gain the fields | Files |
|---|---|---|
| browser (`epdf-web`, `packages/core-wasm`) | `sign`, `finish` and `prepareSignature` inputs gain `contentsSizeBytes`; a CMS key and an authority (`remoteSigner`'s or `httpTimestampAuthority`'s result) carry `maxCmsBytes`. The TS types are upstream's already; the Rust readers are CU-C6 item 1. `httpTimestampAuthority` (`packages/core-wasm/src/signature-transport.ts:172-187`) spreads its options, so `maxCmsBytes` reaches the adapter with no change there. | tests in `crates/epdf-web/tests/` (`signature_transport.rs` is the pattern) and `packages/core-wasm/test/signature-transport.test.ts` |
| Kotlin | `SignatureSignInput`, `SignaturePrepareInput`, `SignatureFinishOptions`, `SignatureTimestampAuthority` are typealiases of the UniFFI records (`platforms/android/embedpdf/embedpdf/src/main/kotlin/com/embedpdf/Signature.kt:276`, `:283`, `:317`, `:502`); `sign`, `finish`, `prepareSignature` (`Signature.kt:760`, `:784`, `:793`) keep their signatures. Doc comments on the aliases, `platforms/android/kotlin-api-coverage.json` if it lists the fields. | `platforms/android/embedpdf/embedpdf/src/test/kotlin/com/embedpdf/` |
| .NET | hand-written records `SignatureSignInput(FormFieldRef Field)`, `SignaturePrepareInput(FormFieldRef Field)`, `SignatureFinishOptions`, `SignatureTimestampAuthority(string Url)` (`platforms/dotnet/EmbedPDF.Viewer/Plugins/Signature.Types.cs:212`, `:116`, `:231`, `:304`) gain `int? ContentsSizeBytes` and `int? MaxCmsBytes`; their `ToFfi` (`Signature.Ffi.cs:71`, `:57`, `:24`, `:79`) pass them with `WireInteger.ToUInt32`; `SignAsync`, `FinishAsync`, `PrepareSignatureAsync` (`Signature.cs:159`, `:186`, `:197`) keep their signatures. `PublicAPI.Unshipped.txt` gains the `.get`/`.init` lines, `platforms/dotnet/csharp-api-coverage.json` the members. `ISignatureSigner` (`Signature.Ports.cs`) is a raw key and gains nothing. | `platforms/dotnet/` tests |
| Swift (CU-C8) | the same four records, typealiased at `platforms/apple/EmbedPDF/Sources/EmbedPDF/Plugins/Signature.swift:196`, `:202`, `:227`, `:322`; `sign`, `finish`, `prepareSignature` (`Signature.swift:569`, `:592`, `:607`) keep their signatures. `check-swift-api-coverage.py` and `swift-api-coverage.json`. | `platforms/apple/EmbedPDF/Tests/` |

Tests per wrapper, as the plan asks: a 32768 room reaches the file (the prepared
`contentsSizeBytes` is 32768 and the file grows by twice that), and an out-of-range room (255, or 4
MiB plus one) is refused before the signer is called. Add one for `max_cms_bytes` on an authority: a `sign` that names no room, with a raw key and an
authority declaring 20000, prepares the key's measured CMS size plus 20000 plus 64, rounded up to a
multiple of 4096 and never less than 16384 (`packages/core/signature/src/room.ts:79-85`).

## Evidence

Head tested: `888971a26`. Logs in `/workspaces/logs/CU-C3/` in the container; scripts in
[`../scripts/cu-c3/`](../scripts/cu-c3/): 2026-12-01's with a header line added and the ranges of
`gaps.py`, `runner-tests.py` and `capability-gaps.py` moved to `7b7201308..00d5eaf190`;
`regen2x.sh` also keeps each run's vectors; `wasm.sh` is 2026-12-01 `cu-c6b/wasm.sh` with logs under
CU-C3; new are `snapdiff.mjs`, `new-tests.py`, `cov-after.sh`, `wasm-probe.sh` and `digest-probe.rs`.
Hashes are sha256, first 8.

| Check | Command | Exit | Log | sha256 |
|---|---|---|---|---|
| Regen x2 | `heavy-build.sh … regen2x.sh /workspaces/wt/CU-C2 regen1` | 0 | `regen1/determinism.log` | `d86e9672` |
| Engine runs | | | `regen1/engregen-run{1,2}.sha` | `d7c2479b`, `d7c2479b` |
| Plugin runs | | | `regen1/plugregen-run{1,2}.sha` | `9c9b67dd`, `9c9b67dd` |
| Run against run | `snapdiff.mjs regen1/{eng,plug}-snap-run1 …-run2` | 0 | `snapdiff-{engine,plugin}.log` ("0 files differ") | `ce2e70ea`, `ce2e70ea` |
| Vector review | `zcasediff.mjs`, `diffpaths.mjs`, `errgrep.mjs` against `HEAD` | 0 | `casediff.log`, `diffpaths.log`, `errgrep.log` | `81c2a85c`, `f01924e4`, `2d65a6e9` |
| Coverage x2 and check | `cov-after.sh` | 0 | `coverage.all`, `coverage-check.log` | `5f68213b`, `edd67c52` |
| After suite | `after.sh /workspaces/wt/CU-C2 after` | 0 (script) | `after/cargo.log` | `4854d855` |
| Failures by crate and case | `cargo-by-crate.py`, `replay-cases.py` | 0 | `after/cargo-by-crate.tsv`, `after/replay-cases.tsv` | `f44b4e15`, `29ba0913` |
| Engine `:check`, plugin checks | (in `after.sh`) | | `after/engconf.all`, `after/plugconf.all` | `27a10bbd`, `09dd3f6f` |
| `replay:check` | (in `after.sh`) | 1 | `after/plugconf.replay:check.log` | `09bfdc59` |
| New tests | `python3 new-tests.py` | 0 | `new-tests.tsv`, `new-tests.counts` | `4e4cf121`, `d6047bdf` |
| Coverage gaps | `python3 gaps.py` | 0 | `coverage-gaps.txt` | `7b7303fb` |
| Capability gaps | `python3 capability-gaps.py` | 0 | `capability-gaps.txt` | `ab491b3c` |
| wasm32-eh build | `heavy-build.sh CU-C3-wasm32eh -- docker exec … bash /work/in/build.sh` | 0 | host `c1207-15ef16e5f/wasm32-eh-run.out`, `logs/` | |
| wasm rows | `wasm-probe.sh` → `wasm.sh … wasm /workspaces/wasm32-eh-pin-15ef16e5f.json` | 0 | `fetch-wasm32-eh.log`, `wasm/wasm.all` | `5a56ab92`, `ba079472` |
| Rust-core payload, verify | (in `wasm.sh`) | 0, 0 | `wasm/payload.log`, `wasm/verify-rust-core.log` | `16fdf193`, `0fca4c73` |
| `core-wasm` vitest, `test:gc` | (in `wasm.sh`) | 0, 0 | `wasm/core-wasm-vitest.log`, `wasm/core-wasm-gc.log` | `ddc8738c`, `3c52b09a` |
| `epdf-web`, addon | (in `wasm.sh`) | 0, 0 | `wasm/epdf-web.log`, `wasm/addon.log` | `80355fb7`, `17b0639b` |
| Digest probe | (in `wasm-probe.sh`) | 0 | `digest-probe.log` | `b627f898` |

## Container

Additions to [CU-C2's table](CU-C2.md#container):

| Path | Contents |
|---|---|
| `/workspaces/wt/CU-C2` | At `888971a26` plus the records commit. wasm32-eh `15ef16e5f` in `packages/engine/runtime/build/libpdfium`, the `epdf-web` payload in `packages/core-wasm/wasm{,-node}`, `target` a symlink to `/workspaces/target` (made by `wasm.sh`) |
| `/workspaces/pdfium/archives/libembedpdf-runtime-wasm32-eh-15ef16e5f.tar.gz` | R7's archive |
| `/workspaces/wasm32-eh-pin.json` | Now the `15ef16e5f` pin; the `756731b45` one is `/workspaces/wasm32-eh-pin-756731b45.json` (CU-C3-D4) |
| `/workspaces/scripts/cu-c3/` | This job's scripts |
| `/workspaces/logs/CU-C3/` | Logs; `regen1/` keeps both runs' vectors (34 MB), `wasm/rust-core-lib/` the Rust-core payload |

The build container `embedpdf-runtime-build-c3-1207` and its volume were removed after the host
copy passed `shasum -c`.

## Known gaps

The plugin evidence tests (`evrun.sh`) were not run; nothing under `packages/` or the evidence
archives' inputs changed except `core/signature-trust.json`. The TS suites were not rerun. The
`core-wasm`, `epdf-web` and addon rows have no `30d1e2535` column: CU-C2 did not run them.
`rust-coverage:check` was not run, as in earlier runs. The digest probe did not reopen the signed
encrypted file.
