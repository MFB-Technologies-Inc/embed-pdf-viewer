# CU-C7: Rust and Node integration, and the Rust viewer's new UI

`research/catchup-2026-11-30-plugins` now holds CU-C4 to CU-C6b (fast-forward to `3cad9f3a5`) and
four commits of this job's. Every Rust and Node row is measured against `4fd07c5f4`, and nothing is
worse than the start. Three rows were worse on the first pass and are fixed: workspace clippy had 3
new warnings from the catch-up's code, two `epdf-web` wasm tests still expected the pre-#1166 field
row, and the Rust viewer threw on every page while a form was designed, because `core-wasm` handed
the renderer a `lentScene` that answered `undefined`. That last gap is older than the catch-up. The
five UI checks pass in headless Chromium on the `rust-kernel-eval` viewer. There is no NEW
DIVERGENCE. Decisions are in [`../decisions/CU-C7.md`](../decisions/CU-C7.md).

## Commits

On `research/catchup-2026-11-30-plugins`, in container `embed-pdf-catchup1130`, worktree
`/workspaces/wt/CU-C2`, `CARGO_TARGET_DIR=/workspaces/target`.

| Commit | Summary |
|---|---|
| `b77432d9a..3cad9f3a5` | Fast-forward to CU-C6b's tip (CU-C7-D1) |
| `ff78b63a7` | The 3 clippy warnings the catch-up added (CU-C7-D4) |
| `11d2ab8fc` | `crates/epdf-web/tests/form_groups.rs` speaks the field assignment (CU-C7-D5) |
| `81ce0a512` | A lent item's `lentScene` reaches JavaScript as its scene, with a test (CU-C7-D6) |
| `4f0ef3ad6` | `tooling/plugin-conformance/vectors/rust-coverage.json` regenerated |
| the commit that adds this file | Report, `decisions/CU-C7.md`, `decisions.md`, `scripts/cu-c7/`, `results/CU-C7-ui/` |

## Checks, start against now

Start is `4fd07c5f4`. Now is `81ce0a512` for every row but TS, which ran at `3cad9f3a5`; no commit
since touches `packages/**`. Start numbers marked CU-C2 or CU-C3 are those jobs' runs in this
container today; the rest were measured here (CU-C7-D2).

| Check | Start (`4fd07c5f4`) | Now |
|---|---|---|
| `cargo test --workspace --no-fail-fast` | 3,704 passed, 0 failed, 2 ignored (CU-C2) | 3,760 passed, 0 failed, 2 ignored |
| `cargo +1.100.0 clippy --workspace --all-targets` (CU-C7-D3) | exit 0, 2 diagnostics: unused dependency `uniffi` in `epdf-uniffi-bindgen-cs` | exit 0, the same 2 (9 at `3cad9f3a5`, CU-C7-D4) |
| engine `:check` scripts | 36 of 36 (CU-C2) | 36 of 36 (`engconf.all` `27a10bbd`, as at the start) |
| plugin `vectors:check`, `coverage:check`, `test:harness`, `typecheck` | 4 of 4 (CU-C2) | 4 of 4 |
| plugin `replay:check` | pass: 124 files, 16,076 cases | pass: 125 files, 16,109 cases |
| plugin evidence tests | 769 of 771 (CU-C3) | 771 of 773, the same 2 failing |
| TS `turbo run test` over `packages/**` | 97 of 98 tasks; 9,369 passed, 2 failed, 15 skipped (CU-C2) | 97 of 98 tasks, `--force`; 10,930 passed, 2 failed, 22 skipped |
| Rust-core `wasm32-eh` payload (emsdk 4.0.0) | built; 1,070 bound functions match | built; 1,070 bound functions match |
| `verify-rust-core.mjs` | ok | ok |
| Rust-core plain `wasm32` payload | does not link: `undefined symbol: __cpp_exception` | does not link: `undefined symbol: __cpp_exception` |
| `core-wasm` vitest | 131 of 131 (13 files) | 131 of 131 (13 files) |
| `core-wasm` `test:gc` | 13 of 13 | 13 of 13 |
| `core-wasm` `typecheck` | pass | pass |
| `epdf-web` wasm tests, 11 integration binaries | 67 passed, 0 failed | 67 passed, 0 failed (2 failed in `form_groups` at `ff78b63a7`, CU-C7-D5) |
| `epdf-node` addon (`addon.mjs`, release build) | 6 checks passed (CU-C7-D10) | 6 checks passed |
| `rust-viewer-bundle` `build:all` | not run | exit 0 |
| `rust-viewer-bundle` `typecheck` | 1 error, `TS7016` at `packages/engine/main/src/index.ts:499` | the same 1 error (CU-C7-D11) |
| `rust-coverage:check` | not run; the record it holds: 67,236 of 117,651 (57.15%), 38,231, 708 files | exit 1, stale, at `81ce0a512`; exit 0 at `4f0ef3ad6`: replay reaches 69,275 of 120,518 lines (57.48%), 38,885 only other tests reach, 717 files |
| Rust viewer UI checks | none | 5 of 5 |

The 56 more cargo tests are CU-C4 to CU-C6b's and the one in `81ce0a512`. The 1,561 more TS tests
are upstream's range, already counted at CU-C2's head (10,929 there, with one timing flake in
`@embedpdf/viewer` that passed here). The one more replay file and the 33 more cases are CU-C5's
and CU-C6b's generator cases; the 2 more evidence tests came with CU-C6a's merge.

The 2 evidence failures are `current-suites.test.ts` (the kept M27 NaN divergence) and the 2 TS
failures `@embedpdf/core-signature` `test/revocation/interop.test.ts`, whose OCSP answers expired
`2026-11-25T00:00:00Z`, at both commits (CU-C2).

### What was worse, and why

Clippy at `3cad9f3a5` had 9 diagnostics: 3 new warnings, each counted twice by its lib and lib-test
targets, beside the start's 2. They were `unnecessary_map_or` at
`crates/plugins/signature/src/tools/armed_mark.rs:134`, `err_expect` at
`crates/plugins/form/src/engine.rs:1786` and `neg_cmp_op_on_partial_ord` at
`crates/plugins/form/src/services/groups.rs:149`. `ff78b63a7` fixes all three without changing what
they do.

`epdf-web`'s `tests/form_groups.rs` failed 2 of 2 at the first head run. Its stub engine sent a field
row without `assignment`, so the form read the field as unassigned and gave it the base tint
(`null`) rather than its group's accent; and the design event now carries `assignment`. Both are
upstream's shapes (`packages/engine/core/src/forms/field.ts:119`,
`packages/plugin/form/src/contract.ts:666-670`), so `11d2ab8fc` changes the test, not the port.

`cargo test` at `81ce0a512`'s first run reported 1,101 failures, every one a path baked into a test
binary of `/workspaces/wt/CU-C5` (for example `workspace root: … No such file or directory` from
`crates/test-support/src/lib.rs:17`): cargo reused binaries built from another checkout into the
shared target at 18:46, before this job. The run with `TOUCH=1` (2026-11-18 CU-C7-D3) is the one in
the table.

## Rust viewer

`pnpm --filter ./packages/rust-viewer-bundle build:all` builds the eval app's bootstrap, the signature
fonts, `core-wasm`'s kernel wasm and the bundle. `typecheck` has the start's one error (CU-C7-D11).
The checks run on `examples/rust-kernel-eval` built with `vite build` and served by `vite preview`
on port 5251, on the payload `build:all` bundles (CU-C7-D7), in Playwright's headless Chromium
1243. `scripts/cu-c7/ui.sh <checkout> <label> checks` repeats them. Each check loads the app afresh
with its fixture served as the app's `/ebook.pdf` (CU-C7-D8, CU-C7-D9); results and screenshots are
in [`../results/CU-C7-ui/`](../results/CU-C7-ui/) (`ui-checks.json`).

| Check | Fixture | What ran | Result |
|---|---|---|---|
| 1. A placeholder shows in an empty field | `FIELD_PLACEHOLDER_PDF` | the page loads; typing `a@b.c` into `email` | pass: 5 placeholders drawn (`iban`, `email`, the Hebrew one, `choice`, `sign_here`), none for `plain` or ` padded `; `email`'s goes once it has text |
| 2. A picture goes into an image field | `IMAGE_FIELD_PDF`, `BANDS_PNG` | a press on `Image10_af_image`'s box, then `form.setButtonImage` | pass: the press makes the field the signature panel's target; the field holds the picture, the box says so (`data-has-image`) and the engine draws it |
| 3. An armed mark goes into a field | `IMAGE_FIELD_PDF`, `BANDS_PNG` | a mark armed from a signatures library, a click on `on_mouse_up`'s box | pass: the field holds the mark, `onFilled` fires once with the field, the mark disarms |
| 4. A signer tool places a field | `IMAGE_FIELD_PDF` | `signer-name` picked, a click in the free column | pass: `text_1`, a required text field whose purpose is `name`, with the purpose's placeholder "Name"; no page error |
| 5. A form check runs on a required field | `required.pdf` (made here) | `validate()`, `validateValues()`, then typing into `full_name` and Tab | pass: `required` is `full_name, city` and `missing` `full_name`; `validateValues()` also names `amount`, "The value entered does not match the format of the field [ amount ]"; after typing, nothing is missing |

Check 4 failed first: under the signer tool the page threw "e.lentScene is not a function or its
return value is not iterable" on every render. `core-wasm` reaches the annotation plugin through its
conformance harness, whose `listPageItems` printed each lent item's `lentScene` as a ref that
answered `undefined` (`crates/plugins/annotation/src/harness/mod.rs`), and the renderer spreads what
it returns (`packages/core/annotation/src/scene.ts:332`). `81ce0a512` keeps each item's scene beside
the cached items and makes the ref answer it (CU-C7-D6). The same ref is at `4fd07c5f4`; designing a
form in the Rust viewer threw there too.

## How the rows ran

`scripts/cu-c7/` holds 2026-11-27b's `cu-c6/table.sh`, `wasm.sh` and `rustcov.sh` with the log root
moved to `CU-C7` and clippy on `CLIPPY_TC` in `CLIPPY_T` (CU-C7-D3), and three new files:
`fixtures.mts`, `ui-checks.mjs` and `ui.sh`. Head: `table.sh /workspaces/wt/CU-C2 head suite clippy
replay evidence tsforce` at `3cad9f3a5`, then at `81ce0a512` `table.sh … final suite clippy replay
evidence`, `TOUCH=1 SUITE_PARTS=cargo table.sh … final-cargo suite`, `wasm.sh … final-wasm
/workspaces/wasm32-eh-pin.json`, `ui.sh … final-ui bundle eval checks`, and `rustcov.sh` with
`T=/workspaces/target-cov`. Start: `T=/workspaces/target-base CLIPPY_T=/workspaces/target-clippy-base
table.sh /workspaces/wt/base base replay clippy` and `T=/workspaces/target-base wasm.sh
/workspaces/wt/base base-wasm /workspaces/wasm32-eh-pin-9472117ed.json`.

## Evidence

Logs in `/workspaces/logs/CU-C7/` in the container. Hashes are sha256, first 8 hex digits.

| Check | Tree | Log | Exit | sha256 |
|---|---|---|---|---|
| cargo test | `81ce0a512` | `final-cargo/cargo.log`, `final-cargo/cargo.summary` | 0 | `0368f281`, `65550b6c` |
| cargo test, first run | `3cad9f3a5` | `head/cargo.log` | 0 | `921beaae` |
| clippy, start, first head, final | `4fd07c5f4`, `3cad9f3a5`, `81ce0a512` | `base/clippy.log`, `head/clippy.log`, `final/clippy.log` | 0, 0, 0 | `f6c3542c`, `13716de4`, `e5848b5f` |
| engine `:check`, plugin checks | `81ce0a512` | `final/engconf.all`, `final/plugconf.all` | 0 | `27a10bbd`, `cf0bfd16` |
| `replay:check`, start and now | `4fd07c5f4`, `81ce0a512` | `base/plugconf.replay:check.log`, `final/plugconf.replay:check.log` | 0, 0 | `42e6d1fd`, `47037eaa` |
| evidence | `81ce0a512` | `final/evidence/summary.txt` | 2 failing | `bc2809bc` (as CU-C6b's) |
| TS, `--force` | `3cad9f3a5` | `head/ts-force.log` | 1 (2 OCSP tests) | `c0fb794a` |
| wasm rows, start | `4fd07c5f4` | `base-wasm/wasm.all`, `base-wasm/addon-rerun.log` | payload-wasm32 1, addon 1 then 0 (CU-C7-D10), the rest 0 | `f5e4f646`, `17b0639b` |
| wasm rows, now | `81ce0a512` | `final-wasm/wasm.all`, `payload.log`, `core-wasm-vitest.log`, `core-wasm-gc.log`, `epdf-web.log`, `addon.log` | payload-wasm32 1, the rest 0 | `ba079472`, `24a8c139`, `013c10db`, `037290de`, `d3d7a607`, `17b0639b` |
| `epdf-web` after the test fix | `11d2ab8fc` tree | `head-wasm/epdf-web-fixed.log` | 0 | `56b54412` |
| Rust viewer | `81ce0a512` | `final-ui/ui.all`, `final-ui/bundle-typecheck.log` | build 0, typecheck 2, eval 0, checks 0 | `c4c9b504`, `25546c6f` |
| Rust viewer `typecheck`, start | `4fd07c5f4` | `viewer/bundle-typecheck-base.log` | 2 | `68d4e7de` |
| UI checks | `81ce0a512` | `final-ui/checks/ui-checks.json` (= `results/CU-C7-ui/ui-checks.json`) | 0 | `497797aa` |
| `rust-coverage:check`, then write, then check | `81ce0a512`, then `4f0ef3ad6`'s tree | `rustcov/rust-coverage-check.log`, `rustcov/rust-coverage-write.log`, `rustcov-after/rust-coverage-check.log` | 1, 0, 0 | `479b2230`, `8d08758d`, `044480a8` |

`final-wasm/wasm.all` hashes `ba079472`, the same as both columns of the 2026-11-27b table.

## Known gaps

- The UI checks run on the prepped payload, not the Rust-core one (CU-C7-D7).
- Check 2 puts the picture in through `setButtonImage`, not the signature panel's drawing pad (CU-C7-D8).
- The Rust viewer's `typecheck` error stays, as at the start (CU-C7-D11).
- `rust-coverage:check` was not run at the start; the start column gives the record it holds (CU-C7-D12).
- CU-C8 shares `/workspaces/wt/base` and repointed its `target` link during this job (CU-C7-D10).

## Cleanup

Removed: worktrees `/workspaces/wt/CU-C4`, `CU-C5`, `CU-C6a`, `CU-C6b` (`git worktree remove` by
path) and `/workspaces/target-c6a` (24 GB) once the CU-C2 worktree built; after the runs,
`/workspaces/target-cov` (7.2 GB), `/workspaces/target-base` (4.1 GB), `/workspaces/target-clippy`
and `/workspaces/target-clippy-base` (616 MB each). Kept for CU-C8: `/workspaces/wt/CU-C2` on the
branch with its `target` link, `/workspaces/target`, `/workspaces/wt/base`, and the CU-C7 logs.
Volume use after cleanup: 207 GB of 1.8 TB.
