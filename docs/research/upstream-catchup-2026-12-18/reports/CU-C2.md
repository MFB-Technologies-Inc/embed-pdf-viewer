# CU-C2: what the upstream merge left stale

Measured at `2dc8dbb25` on `research/catchup-2026-12-18-plugins` (merge `439fef15a`, `runtime-src`
at `e7735d392`), in the arm64 container `embed-pdf-catchup1218`, clone `/workspaces/embed-pdf-viewer`.
Nothing built PDFium and nothing was pushed. The vector trees were restored after every
regeneration, and the worktree was clean when this report was committed. Logs are in
`/workspaces/logs/CU-C2/` in the container; hashes are sha256, first 8 hex digits.

The short version: Rust has one real test failure (`wire_contract`, three new wire kinds), the
regenerated vectors are deterministic across two runs, and 34 vector files differ from the tree.
The brief expected nine. The other 25 are explained below, and three of them have no owning task in
the plan.

## Step 1: vectors regenerated twice

`scripts/cu-c2/regen.sh` ran every engine generator (every `tooling/engine-conformance` script
without `:check`, less `operations`, `verify:wasm-bridge` and `typecheck`) and the plugin `vectors`
script, saved a tar of both vector trees, then ran `git checkout --` and `git clean -fq` on the two
vector directories. It ran twice. The two snapshots are byte-identical (`diff -rq` exit 0) and the
two full diffs hash the same, `4fa49ca9`. No generator output depends on the run.

One generator fails in both runs: `wire`, with `generate-wire-vectors: Error: expected 100 request
kinds, the union has 103` (`regen-1/eng.wire.log`). `operations:check` says why: `sync.answer`,
`sync.pending` and `sync.restore` are in `worker-protocol.ts` with no row in `operations.ts`. CU-C4b
adds `sync.pending` and `sync.answer`, CU-C4d adds `sync.restore`; whichever lands last regenerates
the wire vectors and the operations matrix.

34 files differ from `HEAD`, the same 34 in both runs. `scripts/cu-c2/firstdiff.py` names the first
differing case of each and whether anything beyond `policyVersion` 6 to 8 moved
(`firstdiff.log`, `707d537a`).

| File | Cases differing | First differing case and path | Owner |
|---|---|---|---|
| engine `signature/long-term.json` | 22 of 22 | `acrobat-lt` `.steps[3].outcome.resolve.policyVersion` 6 to 8 | CU-SE3 (with CU-SE4) |
| engine `signature/protection.json` | 13 of 13 | `empty` `.protection.policyVersion` 6 to 8 | CU-SE3 |
| engine `signature/timestamp-field.json` | 1 of 7 | `a-document-timestamp-needs-no-field-the-engine-makes-one` `.steps[11].outcome.resolve.policyVersion` | CU-SE3 |
| engine `signature/validation-info.json` | 3 of 10 | `a-signature-made-after-it-seals-it-in-added-after-one-it-is-permitted` `.steps[6].outcome.resolve.policyVersion` | CU-SE3 |
| engine `changes/*.json`, 17 files | all or nearly all | e.g. `copy-one` `.steps[0].exchanges[0].request.authority.protection.policyVersion` 6 to 8 | none needed (see below) |
| engine `forms/field.json`, `forms/write.json`, `pages/mutate.json` | 19/23, 18/18, 24/36 | `.request.authority.protection.policyVersion` 6 to 8 | none needed (see below) |
| engine `changes/kinds.json` | top level | `.apiVersion` `"3.6"` to `"3.9"` | no owner in the plan |
| plugin `core/signature-trust.json.zst` | 103 of 103 | `trust-no-port` `.trace[2].settled[0].resolved.problem` absent to `"none-configured"` | CU-SA3 |
| plugin `core/signature-long-term.json.zst` | 15 of 23 | `fill-issuer-fetched` `.trace[3].settled[0].resolved[0].trustProblem` absent to `null` | CU-SA4 |
| plugin `core/signature-document.json.zst` | 20 of 49 | `validate-valid-untrusted` `.trace[3].settled[0].resolved[0].trustProblem` absent to `"none-configured"` | CU-SA5 |
| plugin `core/signature-timestamp.json.zst` | 1 of 17 | `token-verdicts` `.trace[2].settled[0].resolved.trustProblem` absent to `"none-configured"` | no owner in the plan |
| plugin `core/signature-revocation.json.zst` | 9 of 11 | `ltv-ocsp-good` `.trace[3].settled[0].resolved[0].trustProblem` absent to `null` | no owner in the plan |
| plugin `plugins/signature.json.zst` | 68 of 70 | `reads-over-the-snapshot` `.trace[1].stateChanges[0].previous.documentVerdict` absent to `null` | CU-SC4 |
| plugin `plugins/signature-functions.json.zst` | 7 of 12 | `initial-state` `.outcome.returned.documentVerdict` absent to `null` | CU-SC4 |
| plugin `kernel/turns.json.zst` | 7 of 12 | `a-failed-open-rejects-on-its-turn` `.trace[1].callbacks[12].fn` `"@@settled"` to `"@@turn"` | CU-C6d |
| plugin `kernel/lifecycle.json.zst` | 2 of 95 | `close-during-rollback-reports-the-failure` `.trace[3].settled[0].rejected.$error.message` `"no pages"` to `"operation cancelled"` | CU-C6d |

The 17 `changes/*.json` files are `annotation-copy`, `anyone-fields`, `field-groups`, `field-locks`,
`field-placeholder`, `field-purpose-format`, `form-copy`, `form-prediction`, `form-repeat`,
`image-fields`, `picture-buttons`, `rename`, `scale`, `signature-mark`, `signing-flow`,
`widget-rename`, `widget-rotation`. In all 20 of these engine files, and in the four signature
files, every differing case differs only in `policyVersion` 6 to 8 once that is normalized.
`map-signature-engine.md` §2.6 already rules that the `changes/*`, `forms/*` and `pages/mutate.json`
vectors carry the number only inside request authorities, which the engine does not check, and
need no regeneration. That holds for the Rust replay: `cargo test` passes them today. The cost is
that `changes:check`, `forms:check`, `form-field:check`, `form-write:check` and `pages-mutate:check`
stay red until someone regenerates them. CU-SE4 is the natural place, since its run is the same
policy bump, but its brief names only the four signature files.

`changes/kinds.json` moved because upstream's `@embedpdf/engine-core` is now `3.9.0` and the
generator writes `API_VERSION` from its `package.json`. The Rust side pins it at
`crates/epdf-engine/src/features/changes/kinds.rs:13` (`pub const API_VERSION: &str = "3.6"`), and
`crates/epdf-engine/tests/change_ops.rs:463` asserts the vector equals it. So regenerating
`kinds.json` alone turns `change_ops` red; the constant and the file must move in one commit, after
checking that no change kind arrived in 3.7, 3.8 or 3.9 (the regenerated file differs only in
`apiVersion`, so none did). No task in the plan owns this.

`signature-timestamp.json` and `signature-revocation.json` change for the same reason as
`signature-long-term.json`: verdicts gain `trustProblem`. The plan's track header names owners for
trust, long-term, document and the two plugin files only. CU-SA3, which introduces the trust
problem, or CU-SA4, which regenerates the neighbouring long-term file, should take them.

The `kernel/turns.json` change is the same one-turn shift CU-C1 saw in the harness pin
(`a-failed-open-rejects-on-its-turn`, 1:11 to 1:12): upstream's `kernel.ts` awaits on the open
path for the sync connection. CU-C6d Step 1 regenerates both kernel files.

## Step 2: `cargo test --workspace --no-fail-fast`

The first run died at link time, `collect2: fatal error: ld terminated with signal 9 [Killed]`
while linking `epdf-viewer-host`'s lib test (`cargo-test-oom.log`, `1509cd9a`). I had run the three
`:check` scripts beside it. Rerun alone with `CARGO_BUILD_JOBS=6`, through `heavy-build.sh`
(`cargo-test.log`, `b5441ea0`): 4,186 passed, 1 failed, 2 ignored, exit 101, and 31 more targets
did not start.

The 31 are every test binary of `epdf-capi`, `epdf-ffi`, `epdf-manual-bridge` and `epdf-web`, each
stopping with `error while loading shared libraries: libembedpdf.so: cannot open shared object
file`. That is the environment, not the merge: the 12-14 `suite.sh` sets `LD_LIBRARY_PATH` to
`packages/engine/runtime/build/libpdfium/linux-<arch>/lib`, and my run did not. With it set,
`cargo test --no-fail-fast -p epdf-capi -p epdf-ffi -p epdf-manual-bridge -p epdf-web` passes 143
of 143, exit 0 (`cargo-test-ldpath.log`, `841eaa9c`). That run links against the `2efde111cd`
library CU-C1 fetched.

The one real failure, by crate:

| Crate | Test | Cause | Owner |
|---|---|---|---|
| `epdf-engine` | `tests/wire_contract.rs` `every_kind_states_the_effect_its_interface_does` | `crates/epdf-engine/tests/wire_contract.rs:380`: `the protocol states an effect for a kind the vector lacks`, left 100, right 97. Upstream's `worker-protocol.ts` gained `sync.pending`, `sync.answer` and `sync.restore`, each with an `effect`. | CU-C4b (`sync.pending`, `sync.answer`), CU-C4d (`sync.restore`) |

Nothing else in the workspace fails. The Rust signature suites pass because the vectors were
restored and `SIGNATURE_POLICY_VERSION` is still 6 in Rust.

`rust-coverage:check` (run for Step 6, `rust-coverage-check.log`) stops on the same
`wire_contract` target. Its `cargo llvm-cov` target directory was 59 GB; I deleted
`target/llvm-cov-target` afterwards.

## Step 3: new conformance cases with no Rust pass

No Rust code reads any of these today (`git grep fixtures/sync -- crates` is empty).

| Upstream case | What is new | Owner |
|---|---|---|
| `packages/engine/core/fixtures/sync/concurrent-edits.json`, `creation.json`, `dependent-keys.json`, `mixed-outcomes.json`, `refused-file-edit.json`, `resource-reuse.json`, `tombstone.json` | `{ input, expected }` fixtures, 188 to 496 lines each | CU-C3e (the fixture runner of map-core §3.12) |
| `packages/engine/core/fixtures/sync/malformed-answers.json` | `{ cases, expected }`, 425 lines | CU-C3e |
| `packages/engine/core/src/conformance/runSyncStorageConformance.ts` (199 lines) | `sync storage: <label>`: `exclusive claim, idempotent retry, stale generation and owner` (`:75`), `updates keep insertion order, removals append on reinsertion and submissions keep their positions` (`:103`) | CU-C5b (`sync_storage_conformance.rs`, `conformance.rs`) |
| `packages/engine/main/test/write-transactions.test.ts` | new: `a direct create can retry the same operation id after rollback`, `a refusal at commit is kept instead of the staged success`, `undo and redo can each retry a rolled back change and replay a committed one`, `a rolled back no-op cannot reserve the operation id of a later edit`; changed: `a failed batch before the first sync call preserves earlier records and can retry` | CU-C4a (map-engine §4.2) |
| `runSignatureConformance.ts:908` `sign: a file that ends at "%%EOF" with no line ending is signed` | runtime #157 and #162 | CU-SE5 |
| `runSignatureConformance.ts:944` `sign: a saved edit of such a file keeps its revisions, and is signed after` | runtime #157 and #162 | CU-SE5 |

The two EOF cases also fail in the TS wasm runtime until a payload built on R1218 replaces
`432e73ec0ae8452c` in `packages/engine/runtime/npm/wasm32/lib` (CU-C1, and `decisions.md`
CU-C2-D1).

## Step 4: open fork issues against `5c27704b47..401af2f8db`

#1253 itself (`e418a8740`) only exports the sync types from both engines. The change to `apply`
without `author` is `eb35fbca9`, and the codec's snapshots are `8fe882264`.

| Issue | Verdict | Deciding commit |
|---|---|---|
| #107 annotation events drop the sync `origin` | Still open, wider. Upstream's annotation events did not change (`git diff 5c27704b47 401af2f8db -- packages/plugins/plugin-annotation/src` has no `origin` line). Server order's `apply` also takes `origin`. | `eb35fbca9` |
| #108 `apply` without `author` is a trusted restore | Changed. Client order keeps the contract as written. Server order's `apply` types `author?: never`: server rows are authoritative, so the trusted path is the only path there (`packages/engine/core/src/engine/DocumentSync.ts:120-124` at `401af2f8db`). The question is now client order only, and the native wrappers need the second shape. | `eb35fbca9` |
| #109 the Rust codec refuses input upstream accepts | Still open, wider. Upstream's key checks are unchanged (`key.ts:95` the same at both ends) and nothing limits surrogates, number range or depth. Upstream gained JSON snapshots and answers (`stringifySyncSnapshot`, `parseSyncSnapshot`, `parseSyncAnswer`), all async and versioned; CU-C3c's port inherits the same strictness on two more inputs. | `8fe882264`, `54ed9894a` |
| #112 small API and refusal gaps | Changed in part. The browser stop function after destroy now has an upstream contract: "called again it does nothing" (`DocumentSync.ts` doc of `onChange`). `SyncApplyResult` gained `keptAside`, which the .NET mapping must carry. Refusal order gains a version check first (`40ce74e25`). The `CancelToken`, empty `opId` and .NET unknown drop reason items are unchanged. | `3e3f22e97`, `97c0b199a`, `40ce74e25` |
| #113 CI for `sync-mixed-peer.test.ts` | Still open. The test still skips without the addon (`packages/core-wasm/test/sync-mixed-peer.test.ts:210-216`); upstream's `18d43b46c` adds an IndexedDB Chromium job, not this. | none |
| #119 Rust snapshot slower than TS | Changed. Snapshots are now split into self-contained transfers, and in server order hold only confirmed rows, so the 12-14 numbers measure an algorithm CU-C3c replaces. Re-benchmark after CU-C3c and CU-C4b. | `6cc791707` |

None is fixed by the merge.

## Step 5: map line references

`scripts/cu-c2/refcheck.py` takes five fork refs spread evenly through each map and compares the
cited lines at the map's base (`707d4d9c9c` for map-core, map-kernel, map-wrappers and map-engine;
`01b647558e` for map-runtime and both signature maps) with `HEAD`. `refcheck2.py` fills in where
the first pass found too few refs or a path outside the viewer tree.

| Map | Refs checked | Result |
|---|---|---|
| map-core | `sync/answer.rs:79-90`, `sync/codec.rs:243-248`, `sync/plan.rs:129-131`, `features/sync/write_plan.rs:387-419`, `error.rs:241-246` (all under `crates/epdf-engine/src/`) | all hold |
| map-kernel | `docs/conventions/agent-workflow.md:16-17`, `crates/plugins/i18n/src/settings.rs:1-110`, `platforms/apple/EmbedPDF/Sources/EmbedPDF/PDFViewer.swift:117-141`, `crates/epdf-viewer-host/src/api.rs:27-31`, `packages/core-wasm/src/redirect/core.ts:1-3` | all hold |
| map-wrappers | `crates/epdf-uniffi/tests/sync_codec_doubles.rs:1-26`, `crates/epdf-kernel/src/engine.rs:256-267`, `crates/epdf-web/src/exports.rs:762-826`, `crates/epdf-viewer-host/src/fetch.rs:13-31`, `scripts/cu-c8/wasm.sh:20-33` (12-14 scripts folder) | all hold |
| map-engine | `crates/epdf-viewer-host/src/native_engine.rs:1-15`, `crates/epdf-engine/src/features/changes/annotations.rs:925-940`, `crates/epdf-viewer-host/src/sync.rs:201-208`, `crates/epdf-kernel/src/rt.rs:208`, `crates/epdf-engine/src/session/document.rs:693` | all hold |
| map-runtime | `crates/pdfium-sys/build.rs:33-35`, `tooling/dotnet-parity/fixtures/generate.mjs:153-154`, `crates/plugins/signature/src/ffi/records.rs:201` hold; runtime `scripts/embedpdf-runtime/apply-patches.sh:84-87` now at `:85-88`, `target-args.sh:168-176` now at `:171-179` | drift in the runtime refs only |
| map-signature-engine | `crates/epdf-engine/src/features/signature/protection.rs:15-24`, `crates/epdf-engine/tests/common/sync_network.rs:649`, `crates/plugins/signature/src/write/validation_info.rs:207-216`, `crates/epdf-engine/tests/signature_read.rs:34`, `crates/pdfium-sys/build.rs:4-12` | all hold |
| map-signature-plugins | `tooling/plugin-conformance/README.md:9-20`, `:10-11`, `crates/conformance-function-server/src/main.rs:1-18`, `packages/core-wasm/test/signature-transport.test.ts:421`, `crates/plugins/signature/src/services/settings.rs:188-198` | all hold |

The two runtime refs are conflict lines in the `fcf645b8a` merge-tree output, which CU-C1R already
resolved, so the drift (compared `97f36fbb2` against `e7735d392`) costs nothing. The merge touched
no fork Rust file, which is why the viewer refs hold.

## Step 6: stale signature vectors

| Command | Exit | Stale |
|---|---|---|
| `pnpm --filter @embedpdf/tooling-plugin-conformance run vectors:check` | 1 | `kernel/turns.json`, `kernel/lifecycle.json`, `core/signature-trust.json`, `core/signature-document.json`, `core/signature-timestamp.json`, `core/signature-revocation.json`, `core/signature-long-term.json`, `plugins/signature.json`, `plugins/signature-functions.json` |
| `pnpm --filter @embedpdf/tooling-engine-conformance run signature-ltv:check` | 1 | `signature/validation-info.json`, `signature/timestamp-field.json`, `signature/long-term.json` |
| `pnpm --filter @embedpdf/tooling-engine-conformance run signature-protection:check` | 1 | `signature/protection.json` |

All nine files the brief expected are stale, with the first differing case of each in the Step 1
table. Four more are stale in the plugin check: `core/signature-timestamp.json` and
`core/signature-revocation.json` (signature trust, no owner) and the two kernel files (CU-C6d).
`coverage:check` stops behind `vectors:check` ("the generators failed under coverage; fix
vectors:check first").

## Known red carried forward

Recorded in `decisions.md` as CU-C2-D1 and CU-C2-D2: the four wasm EOF signature cases until an
R1218 payload exists, and the harness turn pin for `a-failed-open-rejects-on-its-turn`, which
CU-C6c re-baselines.

## Evidence

| Check | Log | sha256 |
|---|---|---|
| `cargo test`, first run (OOM) | `cargo-test-oom.log` | `1509cd9a` |
| `cargo test`, rerun | `cargo-test.log` | `b5441ea0` |
| four crates with `LD_LIBRARY_PATH` | `cargo-test-ldpath.log` | `841eaa9c` |
| plugin `vectors:check` | `plugin-vectors-check.log` | `730dc274` |
| `signature-ltv:check`, `signature-protection:check` | `signature-ltv-check.log`, `signature-protection-check.log` | `8f9a05fb`, `c19d434f` |
| `operations:check` | `operations-check.log` | `be69923f` |
| `coverage:check`, `rust-coverage:check` | `coverage-check.log`, `rust-coverage-check.log` | `5a97bf28`, `88690e07` |
| regeneration runs 1 and 2 | `regen-1/full.diff`, `regen-2/full.diff` | `4fa49ca9`, `4fa49ca9` |
| first differing cases | `firstdiff.log` | `707d537a` |
| map refs | `refcheck.log`, `refcheck2.log` | `ef7802eb`, `eb7ae1dd` |
