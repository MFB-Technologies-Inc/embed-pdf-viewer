# CU-C7 decisions

Decisions made while integrating CU-C4 to CU-C6b on `research/catchup-2026-11-30-plugins`,
measuring the Rust and Node rows against `4fd07c5f4` and driving the Rust viewer through upstream's
new UI. None adds a Rust-only divergence.

## CU-C7-D1. The branch fast-forwards to CU-C6b's tip; there is no plugins tip to merge

Decision: `research/catchup-2026-11-30-plugins` moved `b77432d9a..3cad9f3a5` by fast-forward in the
container worktree `/workspaces/wt/CU-C2`. Plugins was confirmed at `4fd07c5f4` on the host before
starting, the catch-up's own base, so nothing from plugins needed merging.
Reason: `3cad9f3a5` already holds CU-C4, CU-C5, CU-C6a and CU-C6b, and `b77432d9a` is its ancestor.
Cost: none. Reverse: reset the branch to `b77432d9a`.

## CU-C7-D2. Start numbers come from the jobs that measured them where they did

Decision: the start's `cargo test`, engine `:check`, the four plugin checks and the `packages/**` TS
row are CU-C2's runs of `4fd07c5f4`, and its evidence row is CU-C3's. Clippy, `replay:check`, the
wasm rows and the Rust viewer's `typecheck` were measured here on `/workspaces/wt/base`.
Reason: CU-C2 and CU-C3 ran the same scripts on the same container today; running them again would
add about an hour and could not change a number.
Cost: the start column mixes three jobs' logs; the report names each one's source.
Reverse: run `table.sh /workspaces/wt/base base suite evidence tsforce`.

## CU-C7-D3. Clippy runs on the 1.100.0 toolchain, in its own target directory

Decision: `cargo +1.100.0 clippy --workspace --all-targets`, with `CARGO_TARGET_DIR` set to
`/workspaces/target-clippy` (head) and `/workspaces/target-clippy-base` (start).
Reason: the pinned 1.100.1 has no clippy component in the image (CU-C6b's report, "Known gaps"),
and 1.100.0 does. Its own target directory keeps the other toolchain's artifacts out of
`/workspaces/target`.
Cost: lints are 1.100.0's, one patch release behind the pin; both columns use the same toolchain,
so the comparison holds. About 7 GB more disk until the two directories are deleted.
Reverse: add clippy to the image for 1.100.1 and drop `CLIPPY_TC`.

## CU-C7-D4. Three clippy warnings from the catch-up's code are fixed

Decision: `ff78b63a7` fixes the 3 warnings the catch-up added (9 diagnostics against the start's 2):
`is_none_or` in `crates/plugins/signature/src/tools/armed_mark.rs`, `expect_err` in a test in
`crates/plugins/form/src/engine.rs`, and `named_tint`'s test in
`crates/plugins/form/src/services/groups.rs` written with `partial_cmp`, so a NaN tint still reads as
none, as TypeScript's `!(strength > 0)`.
Reason: the start had 2 diagnostics (`epdf-uniffi-bindgen-cs`'s unused `uniffi`), and nothing may be
worse than the start.
Cost: none; behaviour is unchanged.
Reverse: revert `ff78b63a7`.

## CU-C7-D5. `epdf-web`'s `form_groups` test speaks the field assignment

Decision: `11d2ab8fc` gives the test's stub engine the field row the engine sends since #1166,
#1168 and #1173 (`assignment`, `lockedBy`, `placeholder`), and expects the design event's
`assignment` (`packages/plugin/form/src/contract.ts:666-670`).
Reason: the two tests failed on the old row shape, not on a Rust fault: with no `assignment` the
form reads the field as unassigned, so its accent is the base tint (`null`), as `tintOf` in
`packages/plugin/form/src/services/groups.ts:228-233` gives. `cargo test --workspace` never runs
this crate's wasm tests on the host, so CU-C4 to CU-C6b did not see it.
Cost: none.
Reverse: revert `11d2ab8fc`.

## CU-C7-D6. A lent item's `lentScene` reaches JavaScript as the scene

Decision: `81ce0a512` keeps each page item's lent scene beside the cached JSON
(`Core::page_items_with_scenes` in `crates/plugins/annotation/src/read/render.rs`, the ghost and
placing items in `crates/plugins/annotation/src/tools/ghost.rs`), and the harness's
`listPageItems` registers each `lentScene` as a ref that answers that scene
(`crates/plugins/annotation/src/harness/mod.rs`). A test in `crates/plugins/form/tests/sharing.rs`
calls the ref through a harness.
Reason: UI check 4 failed in the browser with "e.lentScene is not a function or its return value is
not iterable" on every page while a form was designed. The ref answered `undefined`, and the
renderer spreads what it returns (`packages/core/annotation/src/scene.ts:332`). The gap is older
than the catch-up: `4fd07c5f4` has the same ref (`crates/plugins/annotation/src/harness/mod.rs:1196`
there), and its form already lent painters; nothing drove a designed form in a browser before. It is
port code, which the brief allows to change (rule 6).
Cost: the render cache holds one closure per lent item beside the JSON, and the harness registers a
ref per lent item on every listing, as before. `replay:check` answers the same, since no vector calls
a `lentScene` ref.
Reverse: revert `81ce0a512`.

## CU-C7-D7. The UI checks run on the prepped payload, not the Rust-core one

Decision: the eval app is built with the `wasm32` payload `prep.sh` put in
`packages/engine/runtime/npm/wasm32/lib`, the one `build:all` bundles, not `wasm.sh`'s Rust-core
`wasm32-eh` build.
Reason: swapping the Rust-core `lib/` in alone fails to boot the engine worker ("Import #6 env
__throw_exception_with_stack_trace: function import requires a callable"): the eval build's worker
and `wasm-inline.js` come from the engine runtime's own build, made from the prepped wasm. Booting
the Rust-core payload in a browser means rebuilding `@embedpdf/engine-runtime` and the engine
workers around it, which no earlier run did either.
Cost: in the browser the engine's page reads take the TypeScript fallback the eval app's
`rustReads` names; the Rust engine core is checked by `verify-rust-core.mjs` alone. The five checks
are plugin-layer (`core-wasm`), so they are unaffected.
Reverse: rebuild the engine runtime and workers on the Rust-core payload, then `PAYLOAD=… ui.sh … eval`.

## CU-C7-D8. The checks press and type in the viewer, and use the viewer's handle for what has no button

Decision: `scripts/cu-c7/ui-checks.mjs` clicks and types with Playwright's mouse and keyboard on the
viewer's own DOM (a field box, an image field's press, the page under a tool), and uses
`document.querySelector('embedpdf-viewer').viewer`, as an app would, to arm a mark (`stamp`), pick
`signer-name` (`interaction.activateTool`), put the picture in (`form.setButtonImage`) and read
`validate()` and `validateValues()`.
Reason: the chrome has no button for a signer tool or for arming a library mark, and no form-check
button; upstream's own tests drive these through the same capabilities.
Cost: check 2's picture goes in through `setButtonImage` after the box's press makes the field the
signature panel's target, not by drawing a new signature in that panel; the panel's drawing pad is
not exercised.
Reverse: script the panel's "New signature" drawing in check 2.

## CU-C7-D9. The form-check fixture is made here

Decision: `required.pdf` (`scripts/cu-c7/fixtures.mts`) has two required text fields, `full_name`
empty and `city` filled, and `amount`, whose keystroke script is `AFNumber_Keystroke(0, 0, 0, 0,
"", true)` and whose stored value `12abc` breaks it. The other checks use upstream's
`FIELD_PLACEHOLDER_PDF`, `IMAGE_FIELD_PDF` and `BANDS_PNG`.
Reason: no conformance PDF has a required field next to one whose value breaks its rule; upstream's
`validate-values.integration.test.ts` builds its forms the same way.
Cost: one hand-written fixture.
Reverse: none needed.

## CU-C7-D10. The start's addon row is rerun through a shadow root

Decision: the start's `epdf-node` addon test was rerun with `node --preserve-symlinks-main` from
`/workspaces/logs/CU-C7/base-addon-root`, a directory of links to `/workspaces/wt/base` whose
`target` links to `/workspaces/target-base`.
Reason: CU-C8, running beside this job, repointed `/workspaces/wt/base/target` to its own
`/workspaces/target-c8-base` at 21:41, while `wasm.sh` was running there, so the first run found no
library ("no epdf-node library built"). Pointing the link back would have broken CU-C8's run.
Cost: the start's payload row may have written part of its build under `/workspaces/target-c8-base`;
its result (1,070 bound functions, link failure for plain `wasm32`) is the 2026-11-27b start's.
Reverse: rerun `wasm.sh` on the start once CU-C8 is done with `/workspaces/wt/base`.

## CU-C7-D11. The Rust viewer's `typecheck` error stays, as at the start

Decision: `pnpm --filter ./packages/rust-viewer-bundle typecheck` reports 1 error at both commits,
`TS7016` at `packages/engine/main/src/index.ts:499`: no declaration file for `#inline-transport`
(`packages/engine/main/workers/inline-transport.node.js`). Not fixed.
Reason: it is the same at `4fd07c5f4`, and the file is upstream's `packages/engine/main`, which rule 6
keeps as upstream has it.
Cost: the row is not green on either side.
Reverse: a `.d.ts` for the worker build, upstream's to add.

## CU-C7-D12. The Rust coverage record is regenerated

Decision: `rust-coverage:check` ran at `81ce0a512` (stale, exit 1), then `rust-coverage` wrote the
record and the check passed at `4f0ef3ad6`'s tree: replay reaches 69,275 of 120,518 lines
(57.48%), 38,885 lines only other tests reach, 717 files, against the record's 67,236 of 117,651
(57.15%), 38,231 and 708 files. The start was not measured.
Reason: the 2026-11-27 runs added this row and regenerated the record after their Rust changes
(2026-11-27 CU-C7-D8, 2026-11-27b CU-C6-D6); CU-C4 to CU-C7 add 2,867 lines, 2,039 of them reached by
replay.
Cost: a 3,908-line diff of a generated file; and the start column holds the record, not a fresh
measurement of `4fd07c5f4`.
Reverse: revert `4f0ef3ad6`.
