# CU-C6b: Rust and Node integration, and the browser check

Nothing is worse at `8cfaa820b` than at `8981b9b5d`, and the five browser checks pass in headless
Chromium on the `rust-kernel-eval` viewer. This job changed no code: every row ran on CU-C6a's tip,
and the commit that adds this file holds only records. No new Rust-only divergence. One gap older
than the catch-up turned up in the browser and is routed to the controller: the Rust signature
plugin answers no `updateSettings`, so the browser can't switch `finish` mode on (CU-C6b-D6).
Decisions are in [`../decisions/CU-C6b.md`](../decisions/CU-C6b.md).

## Commits

On `research/catchup-2026-12-01-plugins`, container `embed-pdf-catchup1201`, worktree
`/workspaces/wt/CU-C2`, `CARGO_TARGET_DIR=/workspaces/target`.

| Commit | Summary |
|---|---|
| the commit that adds this file | Report, `decisions/CU-C6b.md`, `decisions.md`, `scripts/cu-c6b/`, `results/CU-C6b-ui/` |

Plugins was still at `8981b9b5d` on the host and on `fork` (`git ls-remote`), so nothing was merged
(CU-C6b-D1).

## Checks, start against now

Start is `8981b9b5d` in `/workspaces/wt/base`, now is `8cfaa820b`. Start numbers marked CU-C2 or
CU-C3 are those jobs' runs of `8981b9b5d` in this container today; the rest were measured here
(CU-C6b-D2).

| Check | Start (`8981b9b5d`) | Now (`8cfaa820b`) |
|---|---|---|
| `cargo test --workspace --no-fail-fast` | 3,773 passed, 0 failed, 2 ignored (CU-C2) | 3,798 passed, 0 failed, 2 ignored |
| `cargo +1.100.0 clippy --workspace --all-targets` (CU-C6b-D3) | exit 0, 2 diagnostics: unused `uniffi` in `epdf-uniffi-bindgen-cs` | exit 0, the same 2 |
| engine `:check` scripts | 36 of 36 (CU-C2) | 36 of 36 (`engconf.all` `27a10bbd`, the start's hash) |
| plugin `vectors:check`, `coverage:check`, `test:harness`, `typecheck` | 4 of 4 (CU-C2) | 4 of 4 |
| plugin `replay:check` | pass: 125 files, 16,109 cases | pass: 125 files, 16,135 cases |
| plugin evidence tests | 771 of 773 (CU-C3) | 772 of 774, the same 2 failing |
| TS `turbo run test` over `packages/**` | 96 of 98 tasks; 10,935 passed, 4 failed, 15 skipped (CU-C2) | 97 of 98 tasks, `--force`; 11,244 passed, 2 failed, 22 skipped |
| Rust-core `wasm32-eh` payload (emsdk 4.0.0) | built; 1,070 bound functions match | built; 1,071 bound functions match |
| `verify-rust-core.mjs` | ok | ok |
| Rust-core plain `wasm32` payload | does not link: `undefined symbol: __cpp_exception` | the same |
| `core-wasm` vitest | 131 of 131 (13 files) | 132 of 132 (14 files) |
| `core-wasm` `test:gc` | 13 of 13 | 15 of 15 |
| `core-wasm` `typecheck` | pass | pass |
| `epdf-web` wasm tests | 71 passed, 0 failed | 71 passed, 0 failed |
| `epdf-node` addon (`addon.mjs`, release build) | 6 checks passed | 6 checks passed |
| `rust-viewer-bundle` `build:all` | exit 0 | exit 0 |
| `rust-viewer-bundle` `typecheck` | 1 error, `TS7016` at `packages/engine/main/src/index.ts:499` | the same 1 error |
| Rust viewer UI checks | not run (the features are new) | 5 of 5 |

The known failures are the ones the brief names. The 2 TS failures at the head are
`@embedpdf/core-signature` `test/revocation/interop.test.ts`, whose OCSP answers expired
`2026-11-25T00:00:00Z`; the start's other 2 are CU-C2's `@embedpdf/viewer` `test/fullscreen.test.ts`
flake, which passed in this run. The 2 evidence failures are `current-suites.test.ts`, as at the
start. The 1,071st bound function is runtime#139's `EPDFForm_HasFieldValuesList` (CU-C1). The 26
more replay cases are CU-C6a's generator cases; the one more `core-wasm` file and the 2 more GC tests
are CU-C6a's fix rounds 2 and 3.

## Browser checks

`scripts/cu-c6b/ui.sh <checkout> <label> bundle eval checks` builds `packages/rust-viewer-bundle`
with `build:all`, builds `examples/rust-kernel-eval` with `vite build`, serves it with `vite
preview` on port 5251, writes the fixtures (`fixtures.mts`) and runs `ui-checks.mjs` in Playwright's
headless Chromium, all in the container. The payload is the prepped `wasm32` one `build:all` bundles
(CU-C6b-D4). Each check loads the app afresh with its fixture served as `/ebook.pdf`. Screenshots and
`ui-checks.json` are in [`../results/CU-C6b-ui/`](../results/CU-C6b-ui/).

| Check | Fixture | What ran | Result |
|---|---|---|---|
| 1. Repeat a field onto three pages, then undo (#1190) | `repeat.pdf`: 4 pages, text field `initials` on page 1 | `forms.building` on (CU-C6b-D5), `form:design`, a click on the sidebar's `initials` row, From 2 To 4 in "On more pages", the button; then the toolbar's Undo | pass: the sidebar says "Now on pages 2 to 4", `initials` has 4 widgets, one per page at the same `/Rect`; Undo leaves the one on page 1 |
| 2. Finish a signing (#1187) | `finish.pdf`: required text `full_name`, signature field `sig` | `finish()` with the key per call (CU-C6b-D6); typing the name; a mark armed and a click on `sig`; `finish()` again | pass: the first `finish()` is `incomplete` with `full_name` and `sig` missing; the click fills `sig` (`onFilled` once) and seals nothing; the second is `signed` for `sig`, one signature, `onSigned` once, `canFinish()` false after |
| 3. Resize a small box by an outside corner handle (#1186) | `blank.pdf` | a 12 by 12 pt square created and selected; a drag from the outer quarter of its south-east handle, 40 px each way | pass: on screen the box is 16 px and each 8 px corner handle's center stands 4 px out from its corner; the box grows to 42 by 42 pt and its top-left stays at (200, 200) |
| 4. Raster stamp ghost (#1189, CU-C6a-D4) | `blank.pdf`, `bands.png`, `solid.png` (both 30 by 10) | two image stamps made, the first armed at 160 pt; 20 pointer moves over 2 s; the second armed | pass: the ghost follows the pointer and over the 20 moves `URL.createObjectURL` runs 0 more times, no ghost image loads again and its `src` stays the same; the second arm shows the second picture (middle pixel 200, 30, 30) at the same size |
| 5. Tab to a push button and see the focus ring (#1188) | `focus.pdf`: text `name`, push button `submit` | a click in `name`, Tab | pass: the cursor is in `submit`'s `<button>`, whose box shows `[data-embedpdf-form-focus-ring]` with a 2 px `rgb(59, 130, 246)` outline |

The first run failed 4 of 5, every failure in the script (CU-C6b-D10). The run in the table is
`head-ui2` (`ui-checks.json` `9d7fae30`).

### The signature plugin answers no `updateSettings`

Reproduction, on the eval app at `8cfaa820b` or `8981b9b5d` with any document open:

```js
document.querySelector('embedpdf-viewer').viewer.get('signature').updateSettings({ mode: 'finish' })
// throws: [scenario] "updateSettings" is not a function
```

`crates/plugins/signature/src/harness.rs:71` lists `updateSettings` among the members, but the
method match from `crates/plugins/signature/src/harness.rs:474` has arms for `getSettings` and
`resetSettings` only, so the call reaches the fallback at
`crates/plugins/signature/src/harness.rs:568`. `SignatureCapability::update_settings` exists
(`crates/plugins/signature/src/controller.rs:177`). The form, annotation and stamp harnesses answer
the same call. The gap is the same at `8981b9b5d` (`harness.rs:453-454` there), so it isn't a
catch-up regression, but it means a browser app on the Rust kernel can't set `mode: 'finish'` or a
`signingKey` after start. Check 2 passes the key with each `finish()`, which the contract allows,
and leaves the mode `visual`, which places a mark the same way. Not fixed here; the controller
routes it.

## How the rows ran

`scripts/cu-c6b/` holds 2026-11-30's `cu-c7/table.sh`, `wasm.sh` and `ui.sh` with the log root moved
to `CU-C6b`, and new `fixtures.mts` and `ui-checks.mjs`. Every command went through `heavy-build.sh`.

```
table.sh /workspaces/wt/CU-C2 head suite clippy replay evidence tsforce
T=/workspaces/target-base CLIPPY_T=/workspaces/target-clippy-base table.sh /workspaces/wt/base base clippy replay
wasm.sh /workspaces/wt/CU-C2 head-wasm /workspaces/wasm32-eh-pin.json
T=/workspaces/target-base wasm.sh /workspaces/wt/base base-wasm /workspaces/wasm32-eh-pin-571ae44f4.json
ui.sh /workspaces/wt/CU-C2 head-ui bundle eval checks; ui.sh /workspaces/wt/CU-C2 head-ui2 checks
T=/workspaces/target-base ui.sh /workspaces/wt/base base-ui bundle
```

## Evidence

Logs in `/workspaces/logs/CU-C6b/` in the container. Hashes are sha256, first 8 hex digits.

| Check | Tree | Log | Exit | sha256 |
|---|---|---|---|---|
| cargo test | `8cfaa820b` | `head/cargo.log`, `head/cargo.summary` | 0 | `ffb120c4`, `82a0ecc2` |
| clippy, start and now | `8981b9b5d`, `8cfaa820b` | `base/clippy.log`, `head/clippy.log` | 0, 0 | `98294219`, `11b0165f` |
| engine `:check`, plugin checks | `8cfaa820b` | `head/engconf.all`, `head/plugconf.all` | 0 | `27a10bbd`, `cf0bfd16` |
| `replay:check`, start and now | `8981b9b5d`, `8cfaa820b` | `base/plugconf.replay:check.log`, `head/plugconf.replay:check.log` | 0, 0 | `7a389095`, `c5d5d127` |
| evidence | `8cfaa820b` | `head/evidence/summary.txt` | 2 failing | `ce152b5f` (CU-C6a's) |
| TS, `--force` | `8cfaa820b` | `head/ts-force.log` | 1 (2 OCSP tests) | `d1423249` |
| wasm rows, start and now | `8981b9b5d`, `8cfaa820b` | `base-wasm/wasm.all`, `head-wasm/wasm.all` | payload-wasm32 1, the rest 0 | `ba079472`, `ba079472` |
| `epdf-web`, addon | `8cfaa820b` | `head-wasm/epdf-web.log`, `head-wasm/addon.log` | 0, 0 | `7726ac24`, `17b0639b` |
| Rust viewer, start and now | `8981b9b5d`, `8cfaa820b` | `base-ui/ui.all`, `head-ui/ui.all` | build 0, typecheck 2 | `2cfe68fd`, `2bd198d8` |
| UI checks | `8cfaa820b` | `head-ui2/checks/ui-checks.json` (= `results/CU-C6b-ui/ui-checks.json`) | 0 | `9d7fae30` |

`wasm.all` hashes `ba079472` at both commits, as in 2026-11-30's CU-C7 and both columns of
2026-11-27b.

## Known gaps

- The signature plugin's missing `updateSettings` arm, above (CU-C6b-D6).
- The UI checks run on the prepped payload, not the Rust-core one (CU-C6b-D4).
- Checks 2 to 4 make their stamps, marks and box through the viewer's handle, not a chrome button (CU-C6b-D7).
- `rust-coverage:check` was not run (CU-C6b-D9).
- The Rust viewer's `typecheck` error stays, as at the start.

## Cleanup

Removed after the runs: `/workspaces/target-base` and `/workspaces/target-clippy-base` (the start's
builds), `/workspaces/target-clippy`, the payload copies `wasm.sh` keeps (`prep-lib`,
`rust-core-lib` under `base-wasm/` and `head-wasm/`) and `/workspaces/logs/CU-C6b/probe`. Kept for
CU-C7: `/workspaces/wt/CU-C2` on the branch, `/workspaces/target`, `/workspaces/wt/base` and the
CU-C6b logs.
