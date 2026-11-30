# CU-C6a: plugin crates that don't wait for the engine

The actions, annotation-core, annotation, commands, stamp, i18n and kernel ports now follow
upstream `2011f746d` for everything that doesn't need CU-C4's form-field members. `cargo test
--workspace` goes from 3,656 passed and 48 failed at `b77432d9a` (CU-C3) to 3,686 passed and 28
failed, and one of those 28 (`epdf-plugin-metadata`'s turn test) is fixed after the run, so 27 are
left: 12 in `epdf-engine` (CU-C4) and 15 in the form, signature and stamp crates (CU-C6b). Every
test CU-C3 attributes to my crates passes. The plugin vectors regenerate byte-identical twice, and
`vectors:check`, `coverage:check`, `test:harness` and `typecheck` pass. No new divergence.
Decisions are in [`../decisions/CU-C6a.md`](../decisions/CU-C6a.md).

## Commits

On `research/catchup-2026-11-30-c6a`, from `b77432d9a`, in container `embed-pdf-catchup1130`,
worktree `/workspaces/wt/CU-C6a`, `CARGO_TARGET_DIR=/workspaces/target-c6a`.

| Commit | Summary |
|---|---|
| `6d6cfeacb` | `createScratchScriptRealm` and `ScratchScriptRealm` (#1181, D-3); generator cases |
| `02f80a4ea` | annotation-core: `actionTreeOf` member order, `blend` set by `placed()` for every item, `RecordAccent.setting`, `RecordPlaceholder`, `RecordOutline`, `LentPaint`, the `layout` widget field (#1171, #1176, #1177) |
| `c6f818e20` | annotation: `ghostIn`, `hoverGhostIn`, the disarm's return to the tool, `annotation:disarm-stamp`, `paintOf` and `toolPaintOf` (#1170, #1171, #1180); generator cases |
| `f632fb4cc` | kernel: the mirror's one-read-at-a-time reads and drawn waiting changes (#1179), `allowsField` with the whole field; 9 ported upstream tests; turn tests |
| `66be976c2` | i18n: the 18 strings in all eight JSON files, `scripts/strings.mts`, and `embedpdfStringsFor` cases as the check |
| `53085b7af` | `vectors/coverage.json` regenerated |
| the commit that adds this file | CU-C6a records and scripts |

## What was ported

The actions crate (`crates/plugins/actions/src/scripting/realm.rs`) keeps the document's realm
target (`own_target` in `environment.rs`) and mints each scratch realm from it, with the
document's policy, environment, identity, name-tree boot programs and budget, over a fresh sandbox.
The `scratch-script-realm` case records what upstream's integration test checks: the scratch realm
boots the name-tree scripts in sandbox build 1, the document's realm (build 0) doesn't boot again,
a second scratch realm is build 2, and a run after `destroy` rejects `script host is disposed`
while the document's realm still runs. The form plugin's `validateValues` is the caller, in CU-C6b.

`epdf-annotation-core` prints a link's action as `actionReadOf` does (`subtype` after the node's
own members), and `placed()` gives every render item the blend of its style after `frame` and
`raster`, drafts and ghosts included (#1176's draft blend). `unmade_item` takes a `LentPaint`. The
outline crate's own `action_tree_of` follows the same order.

`epdf-plugin-annotation` has `ghostIn` in its state, `hover_ghost_in`, `get_image_ghost` reading
the place (`into` and the tool's opacity), and a disarm that goes back to the tool from before the
arm while the stamp tool is active. The `AnnotationLender` trait gains `paint_of` and
`tool_paint_of`; `painter` and `accent_of` become defaults the fallback reads, so the form crate
compiles unchanged. `epdf-viewer-host`'s standard annotation list keeps `annotation:delete` only,
as `standard.ts` does.

`epdf-kernel`'s `mirror.rs` is rewritten to `mirror.ts` at `2011f746d`: `wanted`, `read()`,
`readWanted()`, `loadAll()`, `whenLoaded()`, `waiting`, `drawn` and `foldedSince`. The turns were
measured with tsx on the TypeScript mirror (`scripts/cu-c6a/turns.mts`) and the Rust turn tests
pin them. `crates/epdf-kernel/tests/mirror_page_reads.rs` ports 9 upstream tests from
`mirror.test.ts` and `changes.test.ts`; all 9 passed on their first run. `allows_field` sends the
whole field (CU-C6a-D2).

## Tests

| Check | Before (`b77432d9a`, CU-C3) | Now |
|---|---|---|
| `cargo test --workspace --no-fail-fast` | 3,656 passed, 48 failed, 2 ignored | 3,686 passed, 28 failed, 2 ignored (`cargo-ws.log`); then `epdf-plugin-metadata` passes (`md2.log`) |
| `epdf-annotation-core`, `epdf-plugin-{annotation,actions,attachment,outline,commands,link,measurement,redaction,history,i18n}`, `epdf-kernel` | 21 failing tests among them (CU-C3) | all pass |
| Plugin vectors twice | | identical, 128 files (`regen1/plugregen-run{1,2}.sha`, both `36cf6f5d`) |
| `coverage` twice | | identical (`coverage.json` sha256 `259fe064`) |
| `vectors:check`, `coverage:check`, `test:harness`, `typecheck` | 4 of 4 | 4 of 4 (`regen1/plugconf.all`) |
| `cargo +1.100.0 clippy` on the changed crates | | clean after the test's type aliases (`clippy.log`) |

The 27 left, by owner: `epdf-engine` 12 (CU-C4, as CU-C3 listed them); `epdf-plugin-form` 7
(`designAssignment`, `assignment`, `imageBox`, `hasMark`, and `init-with-annotation`'s form tools);
`epdf-plugin-signature` 6 (`designAssignment`, and the `form-image` tool registration at
`stateChanges[30]`); `epdf-plugin-stamp` 2 (the same tool registration). The engine `:check`
scripts and the evidence tests were not rerun: no engine generator or `packages/**` file changed.
`replay:check` was not run; the cargo replays above cover the same vectors.

`rustfmt` and `clippy` aren't installed for the pinned `1.100.1` toolchain in the container;
`cargo +1.100.0 fmt` and `clippy` ran instead.

## For CU-C6b

CU-C6a-D6 lists it. In short: the form lender's `paint_of` and `tool_paint_of`, the `form-image`
tool (which alone fails the 24 stamp cases), the signature crate's armed mark calling
`hover_ghost_in` with an `ImageGhostPlace` JSON (CU-C6a-D5), `validateValues` over
`create_scratch_script_realm`, `PluginClock::today()`, and the evidence re-pin. The stamp plugin's
`disarm` can take a `Result` once the signature crate moves with it (CU-C6a-D1). For CU-C8:
`epdf-ffi`'s `RecordAccent` lacks `setting`, and its page items lack `placeholder` and `outline`.

## Evidence

Logs in `/workspaces/logs/CU-C6a/` in the container; scripts in
[`../scripts/cu-c6a/`](../scripts/cu-c6a/). Hashes are sha256, first 8.

| Check | Command | Exit | Log | sha256 |
|---|---|---|---|---|
| Workspace | `cargo test --workspace --no-fail-fast` | 101 | `cargo-ws.log` | `fc49747e` |
| Kernel | `cargo test -p epdf-kernel --no-fail-fast` | 0 | `k2.log` | `a40f76bc` |
| Metadata after D3 | `cargo test -p epdf-plugin-metadata` | 0 | `md2.log` | `3e64d9c1` |
| Annotation, commands, actions, i18n | `cargo test -p … --no-fail-fast` | 0 | `p3.log`, `p4.log` | `f7b8220b`, `45f5ef44` |
| Regen x2, coverage x2, checks | `plugregen2x.sh /workspaces/wt/CU-C6a regen1` | 0 | `regen1/determinism.log`, `regen1/plugconf.all` | |
| Mirror turns in TypeScript | `tsx turns.mts /workspaces/wt/CU-C6a` | 0 | printed: `refresh 1 3`, `settled@5`, `settled@8`, reads `[[3]]` then `[[3],[4,5]]` | |

## Known gaps

- `mirror.ts`'s #1179 lines run in no vector: no suite drives a mirror directly. Rust tests cover
  them instead.
- The attachment, outline and metadata turn numbers are the Rust port's over the measured mirror
  (CU-C6a-D3).
- The `packages/core-wasm` vitest suites were not run; `hoverGhostIn` and
  `createScratchScriptRealm` reach `core-wasm` through the harness member lists, which CU-C7
  checks in the browser.
