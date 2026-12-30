# CU-M: viewer merge of upstream b220b1d59a

The merge is `a5f17eb91f44061fc764624f9d5a8207c2ebec0f`, "Merge embedpdf/embed-pdf-viewer b220b1d59a
into research/catchup-2026-12-29", with parents `fcb2a6939a` and `b220b1d59a`. It pins `runtime-src`
at `50b3b31dedba443f698248e308c6040ebb5bbc55`. The TypeScript suites match a clean upstream checkout.
Every new red row waits for the Rust ports or for CU-V, or comes from the environment. We found no
merge mistake, and nothing was pushed.

## Merge

`scripts/sync-upstream.sh --from upstream-b220b1d59a --runtime-commit 50b3b31de...` stopped on the
two files the plan names, and moved the submodule by fast-forward.

`packages/plugin/actions/src/lifecycle/document-events.ts` took upstream's side, and
`packages/plugin/actions/test/script-print-policy.test.ts` (three tests) is deleted (D-1).
`packages/plugin/actions` is now identical to upstream's. `crates/` compiled as it was, so no Rust
file changed.

`pnpm-lock.yaml` is upstream's file with `pnpm install --lockfile-only` run on it. Starting from the
fork's file instead moved `svelte` from 5.63.0 to 5.63.1, a version neither side had locked. The
result is upstream's packages plus 12 of the fork's tooling, and `pnpm install --frozen-lockfile`
leaves it unchanged.

`packages/engine/runtime/src/core/pdf-functions.generated.ts` came with upstream's merge. Generating
it again from the `50b3b31de` slices, `linux-arm64` and `wasm32-eh`, gives the same bytes.
`runtime-payload-hash.sh` gives `54163bcda5076788`, and doesn't ask for a change to
`engine-runtime-build.local.json`.

## What the fork still changes under `packages/`

35 files, without `core-wasm` and `rust-viewer-bundle`. Every hunk was in the fork's difference from
`401af2f8db` before the merge; only the `runtime-src` pointer is new. What left the difference:

- the print check and its test (D-1);
- the fork's signature lock and later-changes fixes with their fixtures. Upstream now has them
  byte for byte.

`packages/plugin/annotation/test/gesture-forget.test.ts` is still there. `packages/core/annotation`
is identical to upstream's, which already had the `forget` guards at `401af2f8db`.

`.github/workflows/packages.yml` kept the fork's `fetch-depth: 0` beside upstream's `samples` job and
strict-policy step. `bundler-matrix.yml` had no fork edit, so it is upstream's file. It now fetches
the `wasm32` and `linux-x64` payloads instead of building them, so it needs a release for the payload
hash that holds both.

## Local runtime

The Rust crates, the Node addon and the wasm payload in this checkout all use `50b3b31de`. In a
parallel worktree, after `pnpm install`:

```bash
S=docs/research/upstream-catchup-2026-12-29/scripts
bash $S/native-runtime.sh .
CARGO_TARGET_DIR=/workspaces/target-<track> bash $S/wasm-payload.sh .
pnpm --filter @embedpdf/engine-runtime build   # writes wasm-inline.js from the new payload
```

Two traps are handled in those scripts (CU-M-D1, CU-M-D2). `tar` keeps the archive's file times, so
cargo took the new headers for old and kept bindings without `EPDFForm_CreateMergedField`. The
scripts now touch the headers. Whoever unpacks a slice by hand has to do the same.

## Results

`BASE=CU-C0 rows.sh CU-M` on `a227afd639`, logs in `/workspaces/logs/CU-M`. 46 of 59 rows are green,
no row is missing, and no log says "No projects matched".

| Red row | CU-C0 | Cause | Owner |
|---|---|---|---|
| `cargo-test`: 4,859 passed, 1 failed | 4,860 passed | `crates/epdf-engine/tests/signing_flow.rs`: sizes and offsets in `signing-flow.json` are too small, mostly by 28 bytes, because the new runtime writes `/Resources` | CU-V |
| `engine/changes:check` | green | `signing-flow.json` as above; `kinds.json` records API version 3.9, now 3.11 | CU-V |
| `engine/signature-ltv:check` | green | `timestamp-field.json`: a signature with no field is now accepted | CU-V, CU-E2 |
| `vectors:check` | green | 20 vector files and `crates/plugins/acrojs/prelude.js` are stale against the merged TypeScript | CU-V |
| `coverage:check` | green | stops on the same stale vectors | CU-V |
| `replay:check`: 1,148 passed, 1 failed | 1,149 passed | it rewrites `prelude.js`, which then differs from the committed `core/acrojs.json` | CU-V |
| `rust-coverage:check`: 156 passed, 1 failed | red (stale), 3,976 passed | the same `prelude.js` failure; it stops there, so the other tests don't run | CU-V, then CU-I |
| `audit:kernel` | green | `tooling/plugin-conformance/test/kernel-refusals.ts:52` pins `duplicate document id: taken`; upstream says `document already open: taken` | CU-V, CU-K1 |
| `plugin-typecheck` | green | 13 errors in `form-actions.ts`, `form-fill.ts`, `form-scripting.ts` and `signature-core.ts` under `tooling/plugin-conformance/src/suites/`: upstream's functions take `startedBy`, `actionContext` or `claims` as well | CU-V |
| `core-wasm-test`: 893 passed, 2 failed | 895 passed | `packages/core-wasm/test/aborted-signal.test.ts:791`: the inventory counts `actions.dispatch` twice, because upstream declares it again for sibling plugins at `packages/plugin/actions/src/host-contract.ts:262` | CU-W |
| | | `packages/core-wasm/test/aborted-signal.test.ts:799`: the inventory lacks upstream's new `documents.save` | CU-K4, CU-W |
| `packages-test`: 13,889 passed, 1 failed, 34 skipped | 13,170 passed, 1 failed, 23 skipped | `core-fonts` as before (CU-C0-D2), and `strict-csp.test.ts` in `@embedpdf/viewer`, below | environment |
| `engine-typecheck` | red | the two `TS2352` of CU-C0-D4 | none |
| `dotnet-parity` | red | CU-C0-D3 | none |

The `signing_flow` binary passes against the `e7735d392` library and fails against `50b3b31de`, with
nothing else changed. With regenerated engine vectors it passes on `50b3b31de`, and `epdf-engine` then
fails in two other tests: `every_change_kind_has_the_version_it_arrived_in` (`API_VERSION` is still
`"3.9"` at `crates/epdf-engine/src/features/changes/kinds.rs:13`) and
`a_document_timestamp_gets_a_field_of_its_own`. No task's brief names the first one. We put the
committed vectors back.

`replay:check` left the rewritten `prelude.js` in the tree. We restored it before the wasm rows, so
they ran on the committed file.

`strict-csp.test.ts` now starts the full Chromium instead of the headless shell. The shared
`~/.cache/ms-playwright` holds an x86-64 build of it (`chrome-linux64`), so the launch fails and 11
tests are skipped. With an arm64 Chromium in `/workspaces/ms-playwright` all 11 pass:

```
PLAYWRIGHT_BROWSERS_PATH=/workspaces/ms-playwright pnpm exec vitest run test/strict-csp.test.ts
Tests  11 passed (11)
```

The log is `/workspaces/logs/CU-M/viewer-strict-csp-direct.log`.

Turbo doesn't pass that variable on, so `packages-test` stays red here. The shared cache belongs to
other containers too, and we left it alone.

## Against upstream

The same `turbo run test` on a clean `b220b1d59a` in `/workspaces/wt/upstream`, with upstream's own
payloads. All 47 suites have upstream's counts, except these:

| Package | Merge | Upstream | Why |
|---|---|---|---|
| `@embedpdf/core-fonts` | 19 passed, 1 failed | 19 passed, 1 skipped | the font test skips itself without `runtime-src` |
| `@embedpdf/core-signature` | 971 passed | 967 passed, 2 failed | the fork's `test-authority.ts` fix and its 2 tests; upstream's `interop.test.ts` fails with "Status times invalid" |
| `@embedpdf/engine` | 3,061 passed | 3,054 passed | the fork's 7 Rust parity tests |
| `@embedpdf/plugin-annotation` | 412 passed | 410 passed | `gesture-forget.test.ts` |

`@embedpdf/viewer` fails on `strict-csp.test.ts` there too. The only tests that went away are the
three of `script-print-policy.test.ts`.

Also run on the merge:

- `packages-typecheck`: 102 of 102 tasks.
- `check:strict-policy`: 1,391 files, clean. `check:network-literals`: clean.
- `tooling/strict-policy` 4 passed, `tooling/build` 27 passed, `tooling/bundler-matrix` 28 passed.
- `cloudpdf/**`, `tooling/**` and `docs/**`, test and typecheck: 84 of 88 tasks. Two are
  `plugin-typecheck` and `engine-typecheck` again. The other two fail the same way at `105e7b5773`,
  and CU-C0 has no row for them: `@cloudpdf/engine` has two fork-only test files that call
  `createCloudEngine`, which no longer exists, and `tooling/viewer-e2e` has 5 type errors in
  `examples/viewer-react/src/e2e.tsx`.
- `api:check`: 12 entry points differ. The same 12 differ at `105e7b5773`; the snapshots don't have
  the fork's Rust routing options.

Not run: `tooling/docs-samples`, the bundler matrix itself, and the website build.
