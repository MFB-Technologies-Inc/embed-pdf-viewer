# CU-C6b decisions

Decisions made while measuring `research/catchup-2026-12-01-plugins` at `8cfaa820b` against
`8981b9b5d` and driving the Rust viewer through upstream's #1186 to #1190. None adds a Rust-only
divergence.

## CU-C6b-D1. No plugins tip to merge; records commit in `/workspaces/wt/CU-C2`

Decision: nothing was merged. `research/multi-platform-rust-core-impl-plugins` was `8981b9b5d` on the
host and on `fork` (`git ls-remote fork`, 2026-12-01), the catch-up's own base. The records commit
is made in `/workspaces/wt/CU-C2`, where the branch is checked out, as CU-C4 to CU-C6a did.
Reason: the brief says merge only if plugins moved.
Cost: none. Reverse: none needed.

## CU-C6b-D2. Start numbers come from the jobs that measured them

Decision: the start's `cargo test`, engine `:check`, the four plugin checks and the `packages/**` TS
row are CU-C2's runs of `8981b9b5d`; its evidence row is CU-C3's. Clippy, `replay:check`, the wasm
rows and the Rust viewer's build and `typecheck` were measured here on `/workspaces/wt/base`, in
`/workspaces/target-base`.
Reason: CU-C2 and CU-C3 ran the same scripts in this container today.
Cost: the start column mixes three jobs' logs, and its TS row ran without `--force` while the head's
ran with it. Reverse: `table.sh /workspaces/wt/base base suite evidence tsforce`.

## CU-C6b-D3. Clippy runs on 1.100.0 in its own target directories

Decision: as 2026-11-30 CU-C7-D3: `cargo +1.100.0 clippy --workspace --all-targets` in
`/workspaces/target-clippy` (head) and `/workspaces/target-clippy-base` (start).
Reason: the pinned 1.100.1 has no clippy component in the image.
Cost: lints one patch release behind the pin, the same on both sides. Reverse: add clippy for 1.100.1.

## CU-C6b-D4. The UI checks run on the prepped payload

Decision: as 2026-11-30 CU-C7-D7, the eval app is built on the `wasm32` payload `prep.sh` placed, the
one `build:all` bundles, not `wasm.sh`'s Rust-core `wasm32-eh` build.
Reason: the eval build's worker comes from the engine runtime's own build; booting the Rust-core
payload needs the engine runtime and workers rebuilt around it, which no run has done.
Cost: the engine's page reads take the TypeScript fallback in the browser. The five checks are
plugin-layer (`core-wasm`), so they are unaffected. Reverse: rebuild the engine runtime on the
Rust-core payload and use `PAYLOAD=… ui.sh … eval`.

## CU-C6b-D5. Check 1 turns form building on through the element's `features`

Decision: check 1 sets `document.querySelector('embedpdf-viewer').features = { 'forms.building':
true }` before `form:design`.
Reason: `forms.building` starts off (`START_OFF_FEATURES`, `packages/viewer/chrome/src/features.ts`),
and the eval app turns it on nowhere, so `form:design` answers `{ status: 'rejected', reason:
'hidden' }` and the chrome has no Form tab. `features` is a live element property, the way an app
turns the designer on.
Cost: none; the eval app is unchanged. Reverse: none needed.

## CU-C6b-D6. Check 2 passes the key per call, because the signature plugin answers no `updateSettings`

Decision: check 2 passes `signingKey` to each `finish()` and leaves the mode `visual`. The missing
`updateSettings` arm in `crates/plugins/signature/src/harness.rs` is reported with a reproduction
(report, "The signature plugin answers no `updateSettings`"), not fixed.
Reason: `viewer.get('signature').updateSettings(…)` throws `[scenario] "updateSettings" is not a
function` at `8cfaa820b` and at `8981b9b5d`: the member is listed (`harness.rs:71`) but the method
match has no arm for it. The brief routes port bugs to the controller. `SignatureFinishOptions`
takes a per-call `signingKey`, and `visual` places a mark without sealing as `finish` does.
Cost: the browser check does not exercise `mode: 'finish'` itself; `getMode()` reads `visual`. An app
on the Rust kernel cannot change signature settings after start until the arm is added.
Reverse: once the arm exists, call `updateSettings({ mode: 'finish', signingKey })` in check 2.

## CU-C6b-D7. The checks use the viewer's handle where the chrome has no button

Decision: `ui-checks.mjs` clicks, drags, types and tabs with Playwright on the viewer's DOM (the
sidebar row, the repeat range and button, the toolbar's Undo, `full_name`, the `sig` box, the
handle, the pointer over the page, Tab into `submit`), and uses the viewer's handle to make a stamp
library and assets, arm them, create the small square, call `finish()` and read results.
Reason: the eval chrome has no button for a stamp from bytes, a signing key or `finish()`; upstream's
tests drive these through the same capabilities.
Cost: the stamp picker's and signature panel's own UI are not exercised. Reverse: script them.

## CU-C6b-D8. The fixtures are made here

Decision: `scripts/cu-c6b/fixtures.mts` writes `repeat.pdf`, `finish.pdf`, `blank.pdf` and
`focus.pdf` with 2026-11-30's `pdfOf`, `solid.png` (BANDS_PNG's 30 by 10 in one colour) and
`signer.json`, a throwaway PKCS #8 key and certificate from upstream's `createTestSigner`.
Reason: no conformance file has a 4-page form with one field, or a second raster of BANDS_PNG's size;
the page builds its raw signer from the key with WebCrypto, as `webCryptoSigner` does.
Cost: four hand-written PDFs and a new key per run. Reverse: none needed.

## CU-C6b-D9. `rust-coverage:check` is not run

Decision: the Rust coverage record is neither checked nor regenerated here.
Reason: the plan's CU-C6 row list (cargo, engine `:check`, the plugin checks, `packages/**`,
`core-wasm`, `epdf-web`, `epdf-node`) leaves it out, and CU-C6a did not run it either.
Cost: `tooling/plugin-conformance/vectors/rust-coverage.json` may be stale against CU-C4 to CU-C6a's
Rust; a run takes about two hours and 7 GB in its own target dir.
Reverse: `rustcov.sh` from 2026-11-30 `scripts/cu-c7/`, check then write.

## CU-C6b-D10. The first UI run's four failures were the script's

Decision: the first run (`head-ui`) failed checks 1 to 4, and each was fixed in `ui-checks.mjs`
before the run in the table (`head-ui2`): check 1 met the hidden `form:design` (D5); check 2 met the
missing `updateSettings` (D6); check 3 passed a `strokeColor` the square draft has no field for; check
4 took a page tile, an image with a `z-index`, for the ghost, so the "reload" it saw was the real
ghost appearing. The ghost is now the image with an inline `opacity`, `z-index` and
`pointer-events: none`, as `ToolGhostImage` draws it (`packages/framework/react/src/annotation.tsx`).
Reason: the record should say what failed first.
Cost: none. Reverse: none needed.
