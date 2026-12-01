# Decisions: upstream catch-up 2026-11-30

Every decision that resolved an ambiguity in this catch-up, one line each. Manager decisions are
`D-n` (the plan's "Decisions", ruled by the user on 2026-11-30); a job's decisions are `CU-Cn-Dn`,
with the full text (reason, cost, how to reverse) in [`decisions/`](decisions/).

Targets: upstream viewer `2011f746d182701e92b04327a04580b86daf9583`, upstream runtime `a0b1daa34`
(fork merge `571ae44f4`). Starting points: plugins `4fd07c5f4`, runtime pin `9472117ed`.

## NEW DIVERGENCE

None. CU-C1 to CU-C3 changed no Rust and no file under `packages/`; CU-C4, CU-C5, CU-C6a,
CU-C6b and CU-C7 changed Rust and port tooling only, and add none; CU-C8 changed the FFI
records and the wrappers, and adds none; CU-C9 changed the Swift wrapper only, and adds none; CU-C9b's five fixes bring Rust back to the
TypeScript, and add none. Failures at both `4fd07c5f4` and
the merge, upstream-owned and so not divergences: the 2 `current-suites.test.ts` evidence failures
(the kept M27 NaN divergence) and the 2 `@embedpdf/core-signature` OCSP fixtures that expired
`2026-11-25T00:00:00Z`.

## Final results

One row per check, made by [`scripts/final-table.py`](scripts/final-table.py) from the reports'
results tables. The final column is the last job that measured the row. CU-C9b reran every
Rust and Node row at `b5f518b9b`, after the review's fixes, and `rust-coverage:check` with the
record `5783cbc9a` regenerated. One row is from before CU-C8: TS `turbo run test`, at
`3cad9f3a5`, and no file under `packages/` changed after it. The Kotlin, .NET and Swift rows ran
on engines built before CU-C9b's fixes; the FFI did not change (CU-C9b-D8). A Swift cell is
`EmbedPDFTests`, `EmbedPDFModelsTests`, `EmbedPDFUITests`.

| Check | Base `4fd07c5f4` | Final | Measured by | Receipt |
|---|---|---|---|---|
| `cargo test --workspace --no-fail-fast` | 3,704 passed, 0 failed, 2 ignored (CU-C2) | 3,773 passed, 0 failed, 2 ignored | CU-C9b (`b5f518b9b`) | [CU-C2](reports/CU-C2.md), [CU-C7](reports/CU-C7.md), [CU-C9b](reports/CU-C9b.md) |
| `cargo +1.100.0 clippy --workspace --all-targets` | exit 0, 2 diagnostics: unused dependency `uniffi` in `epdf-uniffi-bindgen-cs` | exit 0, 2 diagnostics: unused dependency `uniffi` in `epdf-uniffi-bindgen-cs` | CU-C9b (`b5f518b9b`) | [CU-C7](reports/CU-C7.md), [CU-C9b](reports/CU-C9b.md) |
| `cargo +1.100.0 fmt --all --check` | exit 1, 5 hunks | exit 1, the same 5 hunks in `crates/epdf-node/src/lib.rs` and `crates/pdfium/tests/documents.rs` | CU-C9b (`b5f518b9b`) | [CU-C9b](reports/CU-C9b.md) |
| `fmt --check` and `clippy` on CU-C8's touched crates | not run | exit 0, 0; no warning | CU-C8 | [CU-C8](reports/CU-C8.md) |
| engine `:check` scripts | 36 of 36 (CU-C2) | 36 of 36 | CU-C9b (`b5f518b9b`) | [CU-C2](reports/CU-C2.md), [CU-C7](reports/CU-C7.md), [CU-C9b](reports/CU-C9b.md) |
| plugin `vectors:check`, `coverage:check`, `test:harness`, `typecheck` | 4 of 4 (CU-C2) | 4 of 4 | CU-C9b (`b5f518b9b`) | [CU-C2](reports/CU-C2.md), [CU-C7](reports/CU-C7.md), [CU-C9b](reports/CU-C9b.md) |
| plugin `replay:check` | pass: 124 files, 16,076 cases | pass: 125 files, 16,109 cases | CU-C9b (`b5f518b9b`) | [CU-C7](reports/CU-C7.md), [CU-C9b](reports/CU-C9b.md) |
| plugin evidence tests | 769 of 771 (CU-C3) | 771 of 773, 2 failing in `current-suites.test.ts` | CU-C9b (`b5f518b9b`) | [CU-C3](reports/CU-C3.md), [CU-C7](reports/CU-C7.md), [CU-C9b](reports/CU-C9b.md) |
| TS `turbo run test` over `packages/**`, `--force` | 97 of 98 tasks; 9,369 passed, 2 failed, 15 skipped (CU-C2) | 97 of 98 tasks, `--force`; 10,930 passed, 2 failed, 22 skipped | CU-C7 (`3cad9f3a5`) | [CU-C2](reports/CU-C2.md), [CU-C7](reports/CU-C7.md) |
| Rust-core `wasm32-eh` payload | built; 1,070 bound functions match | built; 1,070 bound functions match | CU-C9b (`b5f518b9b`) | [CU-C7](reports/CU-C7.md), [CU-C9b](reports/CU-C9b.md) |
| `verify-rust-core.mjs` | ok | ok | CU-C9b (`b5f518b9b`) | [CU-C7](reports/CU-C7.md), [CU-C9b](reports/CU-C9b.md) |
| Rust-core plain `wasm32` payload | does not link: `undefined symbol: __cpp_exception` | does not link: `undefined symbol: __cpp_exception` | CU-C9b (`b5f518b9b`) | [CU-C7](reports/CU-C7.md), [CU-C9b](reports/CU-C9b.md) |
| `core-wasm` vitest | 131 of 131 (13 files) | 131 of 131 (13 files) | CU-C9b (`b5f518b9b`) | [CU-C7](reports/CU-C7.md), [CU-C9b](reports/CU-C9b.md) |
| `core-wasm` `test:gc` | 13 of 13 | 13 of 13 | CU-C9b (`b5f518b9b`) | [CU-C7](reports/CU-C7.md), [CU-C9b](reports/CU-C9b.md) |
| `core-wasm` `typecheck` | pass | pass | CU-C9b (`b5f518b9b`) | [CU-C7](reports/CU-C7.md), [CU-C9b](reports/CU-C9b.md) |
| `epdf-web` wasm tests | 67 passed, 0 failed | 71 passed, 0 failed, 12 binaries | CU-C9b (`b5f518b9b`) | [CU-C7](reports/CU-C7.md), [CU-C8](reports/CU-C8.md), [CU-C9b](reports/CU-C9b.md) |
| `epdf-node` addon | 6 checks passed (CU-C7-D10) | 6 checks passed | CU-C9b (`b5f518b9b`) | [CU-C7](reports/CU-C7.md), [CU-C9b](reports/CU-C9b.md) |
| `rust-viewer-bundle` `build:all` | not run | exit 0 | CU-C9b (`b5f518b9b`) | [CU-C7](reports/CU-C7.md), [CU-C9b](reports/CU-C9b.md) |
| `rust-viewer-bundle` `typecheck` | 1 error, `TS7016` at `packages/engine/main/src/index.ts:499` | 1 error, `TS7016` at `packages/engine/main/src/index.ts:499` | CU-C9b (`b5f518b9b`) | [CU-C7](reports/CU-C7.md), [CU-C9b](reports/CU-C9b.md) |
| `rust-coverage:check` | not run; the record it holds: 67,236 of 117,651 (57.15%), 38,231, 708 files | exit 1, stale, at `b5f518b9b`; exit 0 once regenerated: replay reaches 69,318 of 120,562 lines (57.50%), 38,942 only other tests reach, 717 files | CU-C9b (`5783cbc9a`) | [CU-C7](reports/CU-C7.md), [CU-C9b](reports/CU-C9b.md) |
| Rust viewer UI checks | none | 5 of 5 | CU-C9b (`b5f518b9b`) | [CU-C7](reports/CU-C7.md), [CU-C9b](reports/CU-C9b.md) |
| .NET `EmbedPDF.Tests`, linux-arm64 | 36 of 36 each | 36 of 36 each | CU-C8 | [CU-C8](reports/CU-C8.md) |
| .NET `EmbedPDF.Viewer.Tests`, linux-arm64 | 1,165 passed, 4 skipped of 1,169 each | 1,171 passed, 4 skipped of 1,175 each | CU-C8 | [CU-C8](reports/CU-C8.md) |
| .NET `EmbedPDF.Models.Tests`, linux-arm64 | 163 passed, 1 skipped each | 163 passed, 1 skipped each | CU-C8 | [CU-C8](reports/CU-C8.md) |
| .NET parity self-test, linux-arm64 | 16 of 16 | 16 of 16 | CU-C8 | [CU-C8](reports/CU-C8.md) |
| .NET packaging unit tests, linux-arm64 | OK | OK | CU-C8 | [CU-C8](reports/CU-C8.md) |
| C# API coverage | 889 members (748 ported, 141 exclusions) | 903 (758 ported, 145 exclusions) | CU-C8 (`d5a4e55b0`) | [CU-C8](reports/CU-C8.md) |
| .NET `pack.sh`, `validate.sh`, linux-arm64 | PASS | PASS | CU-C8 | [CU-C8](reports/CU-C8.md) |
| .NET `EmbedPDF.Tests`, linux-x64 | not run | `EmbedPDF.Tests` 36 of 36 each | CU-C8 | [CU-C8](reports/CU-C8.md) |
| .NET `EmbedPDF.Viewer.Tests`, linux-x64 | `JintScriptEngineTests` on net10.0: 20 of 21 (`ADeepRecursionIsABudgetFailure`) | `Viewer.Tests` 1,171 passed and 4 skipped of 1,175 on net11.0, 1,170 and 1 failed on net10.0 (`ADeepRecursionIsABudgetFailure`, as at base) | CU-C8 | [CU-C8](reports/CU-C8.md) |
| .NET `EmbedPDF.Models.Tests`, linux-x64 | not run | `Models.Tests` 163 and 1 skipped each | CU-C8 | [CU-C8](reports/CU-C8.md) |
| .NET parity, packaging, `pack.sh`, `validate.sh`, linux-x64 | not run | parity 16 of 16; packaging OK (4 skipped); C# coverage 903; pack and validate PASS | CU-C8 | [CU-C8](reports/CU-C8.md) |
| .NET `pack.sh`, `validate.sh`, osx-arm64 | not run | PASS | CU-C8 | [CU-C8](reports/CU-C8.md) |
| .NET `pack.sh`, `validate.sh`, osx-x64 | not run | PASS | CU-C8 | [CU-C8](reports/CU-C8.md) |
| `check-dotnet-engine.sh` | container exit 0, `current 0.0.0-engine.1524e55c9d8cb1bf` | container exit 69 (`gh` has no token); Mac exit 1 at `d5a4e55b0`: pinned `0.0.0-engine.1524e55c9d8cb1bf`, the tree hashes to `0.0.0-engine.b22fb3ccbd1eac5f`, unpublished (CU-C8-D11) | CU-C8 (`d5a4e55b0`) | [CU-C8](reports/CU-C8.md) |
| .NET win-x64 | not run | not run | none | [CU-C8](reports/CU-C8.md) |
| Kotlin JVM tests, six modules | 965 tests, 0 failures, 1 skipped | 971 tests, 0 failures, 1 skipped (`FormAssignmentTest`'s 6) | CU-C8 | [CU-C8](reports/CU-C8.md) |
| Kotlin `apiCheck` | exit 0 | exit 0 after `apiDump` | CU-C8 | [CU-C8](reports/CU-C8.md) |
| Kotlin API coverage | 882 members (746 ported, 136 exclusions) | 896 (756 ported, 140 exclusions), on the Mac after the last row; the container's final run counted 895 before it | CU-C8 | [CU-C8](reports/CU-C8.md) |
| Android Python unit tests | OK | OK | CU-C8 | [CU-C8](reports/CU-C8.md) |
| `test-command-context.sh` | 1 of 1; the checksum gate rejects the corrupted copy | the same | CU-C8 | [CU-C8](reports/CU-C8.md) |
| `build-aar.sh`, 16 KB checks | exit 0; `LOAD` alignment `0x4000` for both `.so` in both ABIs; test APK 16 KB aligned; `bindings-release.aar` 44,284,633 bytes | the same; `bindings-release.aar` 44,865,606 bytes, sha256 `9d443dc62eaac3154828c54f3b43e6023ad7d449f905519107da839371a3412f` | CU-C8 | [CU-C8](reports/CU-C8.md) |
| Android emulator, `Pixel_4` `ps16k` | 18 tests, 1 failure (`embedpdf` 9, `javascript` 5, `compose` 4) | 19 tests, the same 1 failure (`embedpdf` 10 with the new device test) | CU-C8 | [CU-C8](reports/CU-C8.md) |
| `check-swift-api-coverage.py` | exit 1, 7 errors; 882 members, 746 ported, 136 exclusions | exit 1, the same 7 (log byte-identical); 896 members, 756 ported, 140 exclusions, 0 pending | CU-C9 (`a47b03f3f`) | [CU-C9](reports/CU-C9.md) |
| Swift, iOS simulator | 628, 147, 82 of 82 | 634, 147, 82 of 82 | CU-C9 (`a47b03f3f`) | [CU-C9](reports/CU-C9.md) |
| Swift, macOS arm64 | 628, 147, 81 of 81 | 634, 147, 81 of 81 | CU-C9 (`a47b03f3f`) | [CU-C9](reports/CU-C9.md) |
| Swift, macOS x86_64 | 628, 147, 81 of 81 | 634, 147, 81 of 81 | CU-C9 (`a47b03f3f`) | [CU-C9](reports/CU-C9.md) |

Nothing that passes at `4fd07c5f4` fails at the end. The failures present at both commits are the 2
evidence tests in `current-suites.test.ts` (the kept M27 NaN divergence), the 2
`@embedpdf/core-signature` OCSP fixtures that expired `2026-11-25T00:00:00Z`, the Rust viewer's
`TS7016` `typecheck` error (CU-C7-D11), the 7 Swift coverage members that predate the catch-up,
`ADeepRecursionIsABudgetFailure` on net10.0 linux-x64 under Rosetta, and the emulator's
`DeviceKeyStoreTest` case, which needs a lock screen the AVD lacks. win-x64 was not run: there is
no Windows host. The plain `wasm32` Rust-core payload does not link at either commit
(`__cpp_exception`), so only the `wasm32-eh` payload is tested. The Swift signature route tests,
`EmbedPDFBindingsSmokeTests` and every publish (D-4) were not run either. The cost: the Swift and
.NET finals ran on engines only this machine has built (CU-C8-D11, CU-C9-D4), and neither package
resolves against its pin until CU-C10 publishes.

Engines CU-C10 must publish and pin, at `5783cbc9a` (CU-C9b's report, "Engine hashes"): Apple
`apple-engine-94e28771f5a881c0`, .NET `0.0.0-engine.7643382728463156`, Android
`android-engine-2447aa12b8d05a1f`, on the `571ae44f4` slices (CU-C8-D2). The Apple and .NET
hashes CU-C8 and CU-C9 measured were for trees before CU-C9b's fixes.

## Manager decisions

- D-1. `forAnyone` in the wrappers follows upstream: `assignment` as a three-case enum, `groupId`
  kept, no shim. The core still reads and writes `/ForAnyone`.
- D-2. Port every plugin-layer change in a package with a Rust crate; framework and viewer-chrome
  arrive by the merge and need every plugin member they call reachable through `core-wasm`.
- D-3. Port #1181's script realm.
- D-4. Nothing pushes, fast-forwards or releases without the user's go-ahead.

## CU-C1

- [CU-C1-D1](decisions/CU-C1.md#cu-c1-d1-make-the-runtime-merge-in-the-containers-clone-then-bundle-it-to-the-host).
  The runtime merge `571ae44f4` was made in the container's clone and bundled to the host.
- [CU-C1-D2](decisions/CU-C1.md#cu-c1-d2-no-fork-ledger-or-sync-note-for-this-merge). No fork
  ledger or sync note; cost: the fork's docs don't mention this merge.
- [CU-C1-D3](decisions/CU-C1.md#cu-c1-d3-linux-arm64-pdfium-from-upstreams-release-not-a-fork-build).
  linux-arm64 from upstream's `a0b1daa34` release; cost: not built from the merge.
- [CU-C1-D4](decisions/CU-C1.md#cu-c1-d4-wasm32-eh-build-from-a-merge-only-bundle-cloning-the-fork).
  wasm32-eh built from a merge-only bundle; cost: the build needs network access.
- [CU-C1-D5](decisions/CU-C1.md#cu-c1-d5-the-probe-keeps-2026-11-27s-calls). The probe keeps
  2026-11-27's calls; cost: it doesn't exercise #135.

## CU-C2

- [CU-C2-D1](decisions/CU-C2.md#cu-c2-d1-the-branch-starts-at-the-plan-tip-not-at-plugins). The
  branch starts at the plan tip `85e7e86e5`; cost: it carries the plan's doc commits.
- [CU-C2-D2](decisions/CU-C2.md#cu-c2-d2-the-merge-ran-in-the-container-with-the-runtime-merge-fetched-from-the-bundle-first).
  `sync-upstream.sh` ran in the container after the submodule fetched the merge from the bundle;
  cost: the submodule branch names a commit only this machine has.
- [CU-C2-D3](decisions/CU-C2.md#cu-c2-d3-pnpm-lockyaml-stays-as-merged-no-re-resolve-commit). The
  lockfile stays as merged.
- [CU-C2-D4](decisions/CU-C2.md#cu-c2-d4-the-image-is-reused-the-clang-shim-stays-on-path). No image
  rebuild; the clang shim stays.
- [CU-C2-D5](decisions/CU-C2.md#cu-c2-d5-each-checkout-gets-its-own-wasm32-eh-archive-through-wasm32_eh_pin).
  `prep.sh` takes the wasm32-eh pin from `WASM32_EH_PIN`.
- [CU-C2-D6](decisions/CU-C2.md#cu-c2-d6-the-4fd07c5f4-baseline-is-measured-fresh). The baseline is
  measured fresh; cost: one more suite run.

## CU-C3

- [CU-C3-D1](decisions/CU-C3.md#cu-c3-d1-the-generators-follow-upstream-before-the-regeneration).
  Three generator files follow upstream (`1a8969b9e`); cost: `changes/kinds.json` drops
  `anyoneFieldsSince` before Rust does.
- [CU-C3-D2](decisions/CU-C3.md#cu-c3-d2-the-anyone-fields-change-cases-are-regenerated-as-they-are-and-rewritten-in-cu-c4).
  The `af:*` change cases are regenerated as they are and rewritten in CU-C4; cost: until then 15
  cases record `forAnyone` being ignored.
- [CU-C3-D3](decisions/CU-C3.md#cu-c3-d3-the-five-start-state-change_ops-failures-are-runtime-135-and-the-regeneration-closes-them).
  The five start-state failures are runtime #135; no Rust change.
- [CU-C3-D4](decisions/CU-C3.md#cu-c3-d4-work-is-routed-by-crate-and-pr-with-the-plans-jobs-as-the-frame).
  The work order routes by crate and PR; cost: CU-C4 and CU-C5 share the field row code.
- [CU-C3-D5](decisions/CU-C3.md#cu-c3-d5-the-evidence-archives-are-not-re-pinned-here). The evidence
  archives are re-pinned in CU-C6; cost: 24 extra evidence failures until then.

## CU-C4

- [CU-C4-D1](decisions/CU-C4.md#cu-c4-d1-the-takesimage-read-comes-forward-from-cu-c5). The
  `takesImage` read is done here, its writes stay in CU-C5; cost: CU-C5 builds on a read it didn't
  write.
- [CU-C4-D2](decisions/CU-C4.md#cu-c4-d2-lockedby-reads-the-locks-once-per-document-version-and-every-read-is-handed-them).
  `lockedBy` reads the session's lock cache, passed to every field read; cost: a forgotten argument
  reads no lock silently.
- [CU-C4-D3](decisions/CU-C4.md#cu-c4-d3-the-form-ffi-keeps-for_anyone-until-cu-c8-translated-to-the-assignment).
  The form FFI keeps `for_anyone`, translated, until CU-C8; cost: `false` on a grouped field
  unassigns it meanwhile.
- [CU-C4-D4](decisions/CU-C4.md#cu-c4-d4-the-new-runners-are-vectors-where-one-session-runs-them-rust-tests-where-they-hand-on).
  Runners split between change vectors and Rust tests; cost: `allowsField` after a signing and
  under `permit` untested.
- [CU-C4-D5](decisions/CU-C4.md#cu-c4-d5-a-field-row-read-without-assignment-takes-its-groups-and-a-draft-tells-null-from-absent).
  An older row reads its group's assignment; drafts tell `null` from absent; an import completes its
  bundle; cost: `FormFieldBaseRead` repeats the base.
- [CU-C4-D6](decisions/CU-C4.md#cu-c4-d6-the-engines-own-form_field_after-doesnt-predict-the-assignment).
  The engine's `form_field_after` predicts no assignment; the plugin's does.

## CU-C5

- [CU-C5-D1](decisions/CU-C5.md#cu-c5-d1-form-predictionjson-records-the-prediction-runner-itself).
  `form-prediction.json` records the whole prediction runner, 183 cases, op ids fixed; cost: a
  1.9 MB vector that checks engine answers only.
- [CU-C5-D2](decisions/CU-C5.md#cu-c5-d2-actionreadof-and-widgetactionsafter-live-in-epdf-engine-with-no-engine-caller).
  `actionReadOf` and `widgetActionsAfter` in `epdf-engine` for the plugins to be held to; cost: two
  functions the engine never runs.
- [CU-C5-D3](decisions/CU-C5.md#cu-c5-d3-the-engines-form_field_after-predicts-no-takesimage).
  The engine's `form_field_after` predicts no `takesImage`; the form plugin's will (CU-C6b).
- [CU-C5-D4](decisions/CU-C5.md#cu-c5-d4-the-image-field-runner-is-a-vector-where-one-session-runs-it-rust-tests-where-it-hands-on).
  Image-field runner split into 17 vector cases and 5 Rust tests; cost: the Rust tests check
  against the runner's expectations, not a recorded answer.
- [CU-C5-D5](decisions/CU-C5.md#cu-c5-d5-1184-and-1185-are-rust-round-trips-not-vectors).
  #1184 and #1185 as Rust round trips; cost: they pass on the pre-job code too, and older round
  trips compare no looks.
- [CU-C5-D6](decisions/CU-C5.md#cu-c5-d6-the-import-icon-pattern-names-javascripts-white-space).
  The import-icon pattern takes JavaScript's white space, not U+0085; cost: the form plugin's
  matcher still differs.
- [CU-C5-D7](decisions/CU-C5.md#cu-c5-d7-cu-c4s-unformatted-files-get-a-commit-of-their-own).
  `cargo fmt` of CU-C4's files committed alone (`6d674ca32`).

## CU-C6a

- [CU-C6a-D1](decisions/CU-C6a.md#cu-c6a-d1-the-stamp-plugins-disarm-drops-the-annotation-disarms-error).
  The stamp plugin's `disarm` keeps `()` and drops an error that can't happen; cost: one TS throw
  path unported until CU-C6b.
- [CU-C6a-D2](decisions/CU-C6a.md#cu-c6a-d2-the-kernels-allowsfield-memo-keys-on-the-whole-field).
  `allowsField` sends and memoizes the whole field; cost: one engine crossing per field, not per group.
- [CU-C6a-D3](decisions/CU-C6a.md#cu-c6a-d3-three-plugins-turn-tests-take-the-rust-ports-turns-over-the-measured-mirror).
  Attachment, outline and metadata turn tests take the Rust turns over the tsx-measured mirror;
  cost: not measured again on those TS plugins.
- [CU-C6a-D4](decisions/CU-C6a.md#cu-c6a-d4-generator-cases-for-the-new-plugin-code). New
  generator cases in six suites and harness support; cost: `page_model` reads the model twice, as TS does.
- [CU-C6a-D5](decisions/CU-C6a.md#cu-c6a-d5-the-armed-stamps-place-is-kept-as-the-callers-json).
  `ghostIn` is the caller's JSON; cost: no typed struct for CU-C6b and CU-C8 yet.
- [CU-C6a-D6](decisions/CU-C6a.md#cu-c6a-d6-work-left-for-cu-c6b-and-later-jobs). Form, signature,
  `today()`, FFI and evidence work left for CU-C6b and CU-C8; cost: 27 failures until then.

## CU-C6b

- [CU-C6b-D1](decisions/CU-C6b.md#cu-c6b-d1-the-day-of-signing-reads-the-devices-calendar-as-typescripts-absent-today-does).
  The day of signing reads the device's calendar through `ctx.clock.today()`, as TS's absent `today`; cost: `libc` and `windows-sys` in the kernel, the Windows path unbuilt.
- [CU-C6b-D2](decisions/CU-C6b.md#cu-c6b-d2-the-security-service-answers-fieldrights-in-the-kernel-contract).
  `fieldRights()` joins the kernel's security contract; cost: one more member every host answers.
- [CU-C6b-D3](decisions/CU-C6b.md#cu-c6b-d3-validatevalues-asks-whether-a-scratch-realm-can-be-minted-without-minting-one).
  `validateValues` asks for a scratch realm's presence without minting one; cost: one more actions host member.
- [CU-C6b-D4](decisions/CU-C6b.md#cu-c6b-d4-generator-cases-for-the-new-form-and-signature-code).
  `form-purposes.ts` (16 cases) and an image-field armed-mark case; cost: 17 more cases to regenerate.
- [CU-C6b-D5](decisions/CU-C6b.md#cu-c6b-d5-a-widgets-actions-are-read-in-annotation-core-and-a-submit-form-write-is-kept-as-written).
  Widget actions read in annotation-core; a `submit-form` write is kept as written; cost: its flags are not normalised.
- [CU-C6b-D6](decisions/CU-C6b.md#cu-c6b-d6-the-ffi-keeps-its-released-surface-until-cu-c8).
  The FFI keeps its released surface until CU-C8; cost: no native panel offers assignment or format meanwhile.
- [CU-C6b-D7](decisions/CU-C6b.md#cu-c6b-d7-the-evidence-archives-are-re-pinned-by-the-2026-11-27-sequence-and-the-catch-ups-new-cases-are-recorded).
  Evidence re-pinned by the 2026-11-27 sequence, the catch-up's 33 new cases recorded; cost: seven test files change.
- [CU-C6b-D8](decisions/CU-C6b.md#cu-c6b-d8-the-stamp-plugins-disarm-stays-).
  The stamp plugin's `disarm` stays `()` (CU-C6a-D1); cost: as there.
- [CU-C6b-D9](decisions/CU-C6b.md#cu-c6b-d9-work-left-for-cu-c8).
  Wrapper surface left for CU-C8, listed; cost: Swift, Kotlin and .NET lack the new calls until then.

## CU-C7

- [CU-C7-D1](decisions/CU-C7.md#cu-c7-d1-the-branch-fast-forwards-to-cu-c6bs-tip-there-is-no-plugins-tip-to-merge).
  The branch fast-forwards to `3cad9f3a5`; plugins is still `4fd07c5f4`, nothing to merge.
- [CU-C7-D2](decisions/CU-C7.md#cu-c7-d2-start-numbers-come-from-the-jobs-that-measured-them-where-they-did).
  Start numbers from CU-C2 and CU-C3 where they measured them; cost: the start column mixes three jobs' logs.
- [CU-C7-D3](decisions/CU-C7.md#cu-c7-d3-clippy-runs-on-the-11000-toolchain-in-its-own-target-directory).
  Clippy on 1.100.0 in its own target; cost: lints one patch behind the pin.
- [CU-C7-D4](decisions/CU-C7.md#cu-c7-d4-three-clippy-warnings-from-the-catch-ups-code-are-fixed).
  The catch-up's 3 clippy warnings fixed (`ff78b63a7`); no behaviour change.
- [CU-C7-D5](decisions/CU-C7.md#cu-c7-d5-epdf-webs-form_groups-test-speaks-the-field-assignment).
  `epdf-web`'s `form_groups` stub sends the field assignment (`11d2ab8fc`); test only.
- [CU-C7-D6](decisions/CU-C7.md#cu-c7-d6-a-lent-items-lentscene-reaches-javascript-as-the-scene).
  A lent item's `lentScene` answers its scene through `core-wasm` (`81ce0a512`), a gap older than the catch-up; cost: one closure per lent item in the render cache.
- [CU-C7-D7](decisions/CU-C7.md#cu-c7-d7-the-ui-checks-run-on-the-prepped-payload-not-the-rust-core-one).
  UI checks on the prepped payload, not the Rust-core one; cost: the browser's engine reads take the TypeScript fallback.
- [CU-C7-D8](decisions/CU-C7.md#cu-c7-d8-the-checks-press-and-type-in-the-viewer-and-use-the-viewers-handle-for-what-has-no-button).
  The checks press and type in the viewer and use its handle where the chrome has no button; cost: the signature panel's drawing pad is not exercised.
- [CU-C7-D9](decisions/CU-C7.md#cu-c7-d9-the-form-check-fixture-is-made-here).
  `required.pdf` made here for the form check; cost: one hand-written fixture.
- [CU-C7-D10](decisions/CU-C7.md#cu-c7-d10-the-starts-addon-row-is-rerun-through-a-shadow-root).
  The start's addon row rerun through a shadow root after CU-C8 repointed `/workspaces/wt/base/target`.
- [CU-C7-D11](decisions/CU-C7.md#cu-c7-d11-the-rust-viewers-typecheck-error-stays-as-at-the-start).
  The Rust viewer's `typecheck` error (`TS7016`, `#inline-transport`) stays, as at the start; it is upstream TS.
- [CU-C7-D12](decisions/CU-C7.md#cu-c7-d12-the-rust-coverage-record-is-regenerated).
  `rust-coverage.json` regenerated (`4f0ef3ad6`); cost: a 3,908-line generated diff, start not measured.

## CU-C8

- [CU-C8-D1](decisions/CU-C8.md#cu-c8-d1-a-worktree-a-target-dir-and-an-amd64-container-of-the-jobs-own-edits-come-in-from-a-host-worktree).
  Own worktree, `target-c8` and amd64 container `cu-c8-x64-1130`; edits synced from a host worktree;
  cost: one more target dir and container until CU-C11.
- [CU-C8-D2](decisions/CU-C8.md#cu-c8-d2-the-android-slices-are-built-locally-at-runtime-571ae44f4).
  Android slices built locally at `571ae44f4`; cost: the AAR uses slices only this machine has.
- [CU-C8-D3](decisions/CU-C8.md#cu-c8-d3-ffi-names-for-upstreams-new-members).
  `purposes`, `layer_mode`, `design_assignment`, and `set_field_image` for the plugin's
  `setButtonImage`; cost: a name upstream doesn't use.
- [CU-C8-D4](decisions/CU-C8.md#cu-c8-d4-the-assignment-crosses-as-a-three-case-enum-a-row-without-one-reads-as-unassigned).
  `FormFieldAssignment` replaces `for_anyone` everywhere (D-1), no shim; cost: D-1's source break.
- [CU-C8-D5](decisions/CU-C8.md#cu-c8-d5-the-settings-controls-are-typed-the-tools-setting-crosses-as-json).
  Assignment and format controls typed; `tools` as JSON; cost: `tools` untyped natively.
- [CU-C8-D6](decisions/CU-C8.md#cu-c8-d6-new-optional-members-of-output-records-get-uniffi-defaults).
  `RecordAccent.setting`, `AnnotationRecord.placeholder` and `.outline` default to `None`; cost: C#
  argument order differs from Rust's.
- [CU-C8-D7](decisions/CU-C8.md#cu-c8-d7-epdf-capi-needs-no-code). `epdf-capi` unchanged.
- [CU-C8-D8](decisions/CU-C8.md#cu-c8-d8-ten-form-members-get-coverage-rows-three-plugin-seams-are-excluded).
  Ten form coverage rows (Swift pending CU-C9), three seams and CU-C7's `page_items_with_scenes`
  excluded; cost: the Swift check still fails on the 7 members it fails on at `4fd07c5f4`.
- [CU-C8-D9](decisions/CU-C8.md#cu-c8-d9-three-epdf-web-tests-follow-the-catch-ups-rows).
  Stale `epdf-web` tests follow the catch-up's rows; `form_groups.rs` takes CU-C7's identical fix
  at the merge.
- [CU-C8-D10](decisions/CU-C8.md#cu-c8-d10-fmt-and-clippy-run-on-toolchain-11000). `fmt` and
  `clippy` on 1.100.0; cost: 1.100.0's lints.
- [CU-C8-D11](decisions/CU-C8.md#cu-c8-d11-the-net-engine-hash-moves-the-pin-does-not). The .NET
  engine hash moves, the pin stays for CU-C10.

## CU-C9

- [CU-C9-D1](decisions/CU-C9.md#cu-c9-d1-the-apple-slices-are-built-in-shell-from-a-clone-of-the-9472117ed-fork-tree).
  Apple slices built in shell at `571ae44f4` from a clone of the `9472117ed` fork tree; cost: the
  tested framework uses slices only this machine has.
- [CU-C9-D2](decisions/CU-C9.md#cu-c9-d2-swift-names-for-the-ten-form-calls). CU-C8's names for
  the ten calls, `assign(_:to:)`; cost: a label Kotlin and .NET don't have.
- [CU-C9-D3](decisions/CU-C9.md#cu-c9-d3-toolid-names-form-image-and-the-seven-signer-tools).
  `ToolID` names `form-image` and the seven signer tools; cost: eight more public constants.
- [CU-C9-D4](decisions/CU-C9.md#cu-c9-d4-the-base-runs-on-the-pinned-engine-the-head-on-the-local-framework-the-pin-stays).
  Base on the pinned engine, head on the local framework, the pin unchanged; cost: the package
  doesn't compile against its pin until CU-C10 publishes `apple-engine-ea2965b0e5754566`.
- [CU-C9-D5](decisions/CU-C9.md#cu-c9-d5-a-head-run-is-counted-when-all-three-destinations-pass-in-one-run).
  The head column is the third run, the first two kept; cost: two extra runs.

## CU-C9b

- [CU-C9b-D1](decisions/CU-C9b.md#cu-c9b-d1-a-predicted-submit-reads-as-the-engine-reads-it-checked-against-the-prediction-vector).
  A predicted submit nests its `payload`, ported in JSON and checked against `form-prediction.json`;
  cost: one Rust test, not `replay:check`, holds the plugin to that vector.
- [CU-C9b-D2](decisions/CU-C9b.md#cu-c9b-d2-the-painter-memo-is-keyed-by-the-rows-rc-and-holds-the-row-and-field-weakly).
  `painter_in` memoized by the row's `Rc`, row and field held weakly; cost: dead entries linger
  until the next miss.
- [CU-C9b-D3](decisions/CU-C9b.md#cu-c9b-d3-takes_image_of-uses-the-format-modules-lone_script_of).
  `takes_image_of` uses `engine/format.rs`'s `lone_script_of`; cost: none.
- [CU-C9b-D4](decisions/CU-C9b.md#cu-c9b-d4-finding-4-is-wrong-the-typescript-doesnt-bump-the-cache-sequence-on-open).
  No cache bump on open, as the TypeScript; only the comment changes; cost: none.
- [CU-C9b-D5](decisions/CU-C9b.md#cu-c9b-d5-finding-5-diverged-a-draft-the-ghosts-tool-refuses-now-throws-from-the-page-items).
  A refused ghost draft throws from `list_page_items`; cost: three Rust signatures change, no FFI.
- [CU-C9b-D6](decisions/CU-C9b.md#cu-c9b-d6-the-first-final-run-is-discarded). The first suite and
  clippy run are discarded; cost: a second run.
- [CU-C9b-D7](decisions/CU-C9b.md#cu-c9b-d7-the-worktrees-runtime-src-comes-from-the-containers-runtime-clone).
  `runtime-src` from `/workspaces/runtime`; cost: none.
- [CU-C9b-D8](decisions/CU-C9b.md#cu-c9b-d8-kotlin-net-and-swift-are-not-rerun-on-the-new-engines).
  No platform rerun on the new engines; needs the user: whether CU-C10 reruns them.
