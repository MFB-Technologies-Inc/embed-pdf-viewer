# Upstream catch-up, 2026-12-01 (plan)

This plan brings `research/multi-platform-rust-core-impl-plugins` ("plugins") from `8981b9b5d` up
to upstream `main` at `7b7201308398662b3f0b9fdb47aca99f653b01b5`. It follows the shape of the
2026-11-30 run (`2026-11-30-upstream-catchup.md`) at about half the size: five feature PRs and a
release PR, one new runtime export, two new conformance runners.

Upstream stays canonical: the Rust port, the conformance tooling and `platforms/` follow it, and
`packages/**` keeps upstream's behaviour except for the approved exceptions in the
`plugins-ts-exceptions` record.

## Pinned targets

| What | Commit |
|---|---|
| Upstream viewer `embedpdf/embed-pdf-viewer` `main` | `7b7201308` (PR #1164, release, 2026-12-01) |
| Upstream runtime `embedpdf/runtime`, pinned by that `main` | `42f70f654` (runtime#139, pinned in #1190), was `a0b1daa34` |

The merge base is `2011f746d`, the 2026-11-30 target. The range is 38 commits (6 first-parent
merges: #1186, #1188, #1189, #1187, #1190, #1164), 623 files, 264 of them under `packages/`. The
runtime range `a0b1daa34..42f70f654` is 4 commits (runtime#139), 12 files.

## Starting points

| Branch | Commit | Runtime pin |
|---|---|---|
| plugins (local) | `8981b9b5d` (native form layer, #62, merged on top of the 11-30 release) | `571ae44f4` |
| runtime fork `research/multi-platform-rust-core` (`fork/` in `~/repos/embed-pdf-runtime`) | `571ae44f4` | |

No other catch-up is in flight on 2026-12-01: no `catchup` container, worktree or branch exists
apart from this plan's.

## What the probes found

`git -c core.commitGraph=false merge-tree --write-tree` of `8981b9b5d` with `7b7201308`: one
conflict, the `runtime-src` pointer, which `sync-upstream.sh` resolves by design. `pnpm-lock.yaml`
auto-merges. `packages/core/annotation/src/update/edit.ts` (H3's guards) changes upstream in #1186
and merges without a conflict, but CU-C3 must confirm the guards survive.

`git merge-tree --write-tree` of `571ae44f4` with `42f70f654` in the runtime fork: clean (tree
`84111413e`). `public/epdf_form.h` adds one export, `EPDFForm_HasFieldValuesList(model,
field_index)`, and documents a behaviour change: `EPDFForm_AttachWidget` on a field whose values
come from `/Opt` now keeps each widget's `/Opt` entry. Nothing is removed or renamed.

## What upstream brought

| PR | What | Rust side |
|---|---|---|
| #1190, #1191 | `forms.repeat`: a field shown at the same place on more pages, as boxes or as fields (`FormRepeatAs`), one engine op with exact undo; `FormChangeVerb` gains `copy`, `repeat`, `setButtonImage`; groups whose values `/Opt` names repeat too (runtime#139). New `runFormRepeatConformance` (1,002 lines). | `epdf-engine` forms and changes; `pdfium-sys` for the new export; plugin `form`; every wrapper (D-1) |
| #1187 | Signing finish: a signer's part sealed as the last step (finish mode, `finish()`), drafts written before `sign()` and `prepareSignature()`, field value facts (`fieldHoldsValue`, `readFieldValueFacts`). New `runSigningFlowConformance` (553 lines). | `epdf-engine` signature and forms; plugins `signature`, `signature-core`, `form`; Swift and browser (D-2) |
| #1186 | Small boxes get corner handles outside, a move by the inside; handle hit tests at page edges and over callouts. | `annotation-core` (ports `core/annotation`), plugin `annotation` |
| #1189 | Stamp tool ghost and preview bytes, one request each. | plugin `annotation` (`tools/ghost`, `write/stamps`), plugin `stamp` |
| #1188 | Focus ring on push buttons, image and signature fields; cursor in every box of a pressed control. | none; framework code, checked in the Rust viewer in CU-C6 |
| #1164 | Release: version bumps and changelogs, consumed changesets. | none |

`viewer/chrome` (16 files in #1190, the form designer's repeat sidebar), `framework/*`, `cloudpdf/**`,
`api/`, website and docs arrive by the merge alone, as in the 11-30 run.

## Rules for this catch-up

The 2026-11-30 rules carry over unchanged: Node, TypeScript, Rust, Kotlin and .NET in the dev
container; Swift and anything Xcode on the Mac (cargo on the host for Apple targets only); nothing
Node on the Mac; `packages/**` keeps upstream behaviour; nothing merges, fast-forwards or pushes
without the user's explicit approval; the frozen impl branch is never touched; every job cleans up
after itself; all work stops, subagents included, when the 5-hour or 7-day usage limit is hit.
Every subagent runs on the session's model. Hold all merges to `fork` (Renovate included) from
dispatch until the release train finishes.

## Decisions (for the user to rule)

D-1. `forms.repeat` in the wrappers. Recommended: expose it in the Rust core, `epdf-web`,
`epdf-uniffi` (Swift, Kotlin) and `epdf-capi` (.NET), with `FormRepeatAs` as a two-case enum and
the result's per-page list typed. Cost: about half a day per wrapper in CU-C7 and CU-C8. The
alternative, core and browser only, leaves Swift, Kotlin and .NET a release behind on forms.

D-2. Signing finish on the platforms. Recommended: port `finish()` and the finish mode into the
plugin crates and expose it where signing already exists, the browser and Swift. Android stays
engine-only and .NET has no signing (CU-C8a-D6, CU-C8c-D2), so neither gets it. Cost: Swift's
signing tests grow by the signing-flow cases, about half a day in CU-C8.

D-3. Releases and pushes. As in every run: CU-C0 to CU-C8 stay local. The runtime fork push, the
plugins fast-forward, the push to `fork` and the `release-train.yml` dispatch wait for the user's
explicit go-ahead.

## Jobs

Node, Rust, Kotlin and .NET jobs run in a fresh dev container `embed-pdf-catchup1201` (volume
`embedpdf-catchup1201`) on the latest `embedpdf-dev` image, one worktree per job under
`/workspaces/wt/<job>`, heavy builds through `heavy-build.sh`. Container branches come to the host
as git bundles. Swift runs in a host worktree under `.claude/worktrees/`. Reports go to
`docs/research/upstream-catchup-2026-12-01/reports/CU-C<n>.md`, decisions to `decisions.md`, and
the 11-30 `scripts/` are reused.

| Branch | Jobs | Where |
|---|---|---|
| `catchup/2026-12-01-runtime` (runtime repo) | CU-C1 | container |
| `research/catchup-2026-12-01-plugins` | CU-C2 to CU-C6 | container |
| `research/catchup-2026-12-01-platforms` | CU-C7, from CU-C6's tip | container, Mac where noted |
| `research/catchup-2026-12-01-swift` | CU-C8, from CU-C7's tip | Mac |

CU-C0, setup (about 30 minutes). `python3 .devcontainer/check-pins.py` in a container on
`embedpdf-dev:latest` against `8981b9b5d`; rebuild only if it fails. Create the container and
volume. Confirm the clone has upstream history back to `2011f746d`.

CU-C1, runtime (about 1 hour). Merge `42f70f654` into `571ae44f4` on `catchup/2026-12-01-runtime`.
Diff the export list with `lib-exports.sh`: expect exactly one addition,
`EPDFForm_HasFieldValuesList`. Take linux-arm64 PDFium from upstream's `runtime-42f70f654...`
release and build `wasm32-eh`. Done when the export diff is recorded and both libraries load in
`pdfium-sys` tests.

CU-C2, merge (about 1 hour). On `research/catchup-2026-12-01-plugins` from `8981b9b5d`, run
`scripts/sync-upstream.sh --from <local branch at 7b7201308> --runtime-commit <CU-C1 merge>`, then
`pnpm install`. Add `EPDFForm_HasFieldValuesList` to `pdfium-sys`. Done when `cargo build
--workspace`, the TS package tests and the engine `:check` scripts run, failures recorded.

CU-C3, measurement (about 2 hours). Regenerate engine and plugin vectors twice each; both must be
deterministic. Check H3's guards are still in `edit.ts` and `edit-commit.ts`. Done when the report
lists every failing `cargo test` by crate and cause, each form-repeat and signing-flow case without
a Rust pass, and the new API each wrapper must expose. That list is the work order.

CU-C4, `forms.repeat` (1.5 to 2 days). #1190 and #1191 in `epdf-engine`: the repeat plan and
refusals, both `FormRepeatAs` modes, the `copy`/`repeat`/`setButtonImage` change verbs, exact undo
that keeps reorders made since, and `/Opt` groups through the new export. Done when the
form-repeat and change vectors pass in Rust. This is the run's main risk: undo across pages that
must leave later edits alone.

CU-C5, signing finish (about 1 day, same branch after CU-C4). #1187's engine half: field value
facts and the prepared-form check before the key signs. Done when the signing-flow vectors pass in
Rust and the 27b signature vectors still pass.

CU-C6, plugin crates and integration (1.5 to 2 days). Port #1187's plugin half (`signature`
`finish()`, drafts written before `sign()`, refused typing kept), #1190's `form` sidebar calls,
#1186 into `annotation-core` and `annotation`, #1189 into `annotation` and `stamp`. Then the 11-30
CU-C7 rows (`cargo test --workspace`, engine `:check`, `vectors:check`, `coverage:check`,
`test:harness`, `typecheck`, `packages/**` tests, `core-wasm` vitest and `test:gc`, `epdf-web`,
`epdf-node`) against `8981b9b5d`. Build `packages/rust-viewer-bundle` and drive `rust-kernel-eval`
in a browser: repeat a field onto three pages and undo it, finish a signing, resize a small box by
an outside handle, arm a raster stamp and see its ghost, tab to a push button and see the focus
ring. Done when nothing is worse than the start, the five checks pass or each failure is listed,
and every new divergence is listed first in `decisions.md`.

CU-C7, browser, Kotlin and .NET (about 1 day). D-1's `forms.repeat` through `epdf-web`,
`epdf-uniffi` and `epdf-capi`; D-2's `finish()` through `epdf-web`. Container: `epdf-web` tests,
AAR build and 16 KB checks, Kotlin `test-command-context.sh`, `dotnet test`, parity, `pack.sh`,
`check-dotnet-engine.sh`, `validate.sh` for `linux-arm64` and `linux-x64`. Mac: Android emulator
smoke test, `validate.sh` for `osx-arm64` and `osx-x64`; `win-x64` reported as not run. Done when
each platform has a test per new call and results are no worse than `8981b9b5d`.

CU-C8, Swift (about 1 day, Mac). Build the iOS and macOS fork slices for CU-C1's merge, package
locally (`EMBEDPDF_PREBUILT_ENGINE=local`, `EMBEDPDF_NM` set), expose `forms.repeat` and
`finish()` in `platforms/apple/EmbedPDF`, run `check-swift-api-coverage.py`, then the Swift tests
on the iOS simulator, macOS arm64 and x86_64. Check the native form layer from #62 against
`forms.repeat`: a repeated field must get boxes on every page it lands on. Done when coverage has no
new gap and the three runs are no worse than `8981b9b5d`.

Approval gate. The ledger is filled in and a whole-branch review runs (the 11-30 run found four real
port bugs this way). The user is asked to approve fast-forwarding plugins to
`research/catchup-2026-12-01-swift` and pushing it and the runtime branch.

CU-C9, pushes and release (on go-ahead only). Push `catchup/2026-12-01-runtime` to the runtime
fork's `research/multi-platform-rust-core` and publish `runtime-<sha>`; push plugins to `fork`;
then the `release-train-prep` checklist: notes in `docs/releases/` for `0.0.0-swift.15`,
`rust-viewer-0.0.0-preview.13`, `0.0.0-dotnet.7` and `0.0.0-android.8`; bump
`packages/rust-viewer-bundle/package.json`; re-pin .NET and Android until `check-dotnet-engine.sh`
and `check-android-engine.sh` exit 0 (the runtime move changes every engine hash); tell the user to
hold all merges, check the fork tip, dispatch with `dry_run=false`, review at the `approve` gate.

CU-C10, cleanup (about 30 minutes). Remove `embed-pdf-catchup1201`, its volumes and worktrees, the
host worktrees (this plan's `.claude/worktrees/catchup-1201-plan` included), the bundles, the
`research/catchup-2026-12-01-*` and `catchup/2026-12-01-runtime` branches once merged, and untagged
`embedpdf-dev` images no container uses. Done when nothing named `1201` is left in `git worktree
list`, `git branch` or `docker ps -a`.

## Estimate

CU-C0 to CU-C3 take half a day, the Rust port (CU-C4 to CU-C6) 4 to 5 days, the platforms (CU-C7,
CU-C8) 2 days, CU-C9 and CU-C10 half a day: 7 to 8 days in all. The risk is CU-C4's undo, which
upstream itself fixed three times inside #1190. Next is CU-C5, the third run in a row to change
what signing checks.
