# Upstream catch-up, 2026-11-30 (plan)

This plan brings `research/multi-platform-rust-core-impl-plugins` ("plugins") from `4fd07c5f4` up
to upstream `main` at `2011f746d182701e92b04327a04580b86daf9583`. It follows the shape of the
2026-11-27 run (`2026-11-27-upstream-catchup.md`), not the smaller 27b run: the
runtime pin moved again, so there's a runtime job, and this range is the first since the port began
where the plugin crates carry most of the work.

Upstream stays canonical: the Rust port, the conformance tooling and `platforms/` follow it, and
`packages/**` keeps upstream's behaviour except for the approved exceptions in the
`plugins-ts-exceptions` record.

## Pinned targets

| What | Commit |
|---|---|
| Upstream viewer `embedpdf/embed-pdf-viewer` `main` | `2011f746d` (PR #1181, 2026-11-30) |
| Upstream runtime `embedpdf/runtime`, pinned by that `main` | `a0b1daa34` (pinned in `5cc66fc36`), was `7f399f838` |

The merge base is `cda9e82a4`, the 27b target. The range is 77 commits (20 first-parent merges,
#1166 to #1185), 740 files, 299 of them under `packages/`. The runtime range `7f399f838..a0b1daa34`
is 21 commits (embedpdf/runtime#134 to #138), 46 files.

## Starting points

| Branch | Commit | Runtime pin |
|---|---|---|
| plugins (local and `fork/`) | `4fd07c5f4` | `9472117ed` |
| runtime fork `research/multi-platform-rust-core` (`fork/` in `~/repos/embed-pdf-runtime`) | `9472117ed` | |

No other catch-up is in flight: no `catchup` worktree, branch or container exists on 2026-11-30.

## What the probes found

`git merge-tree` of `4fd07c5f4` with `2011f746d`: one conflict, the `runtime-src` submodule
pointer, which `sync-upstream.sh` resolves by design. `pnpm-lock.yaml` merges cleanly (upstream
added the `@embedpdf/plugin-i18n` link, 3 lines). No `package.json` or `.devcontainer/` change.

`git merge-tree` of `9472117ed` with `a0b1daa34` in the runtime fork: clean (tree `63b370d86`). The
only change under `public/` is the comment in `public/epdf_annot.h` describing #135, so we expect
no export to be added, renamed or removed. The behaviour does change, though: every widget kind now
gets a new appearance stream on redraw, where text fields, combo boxes and list boxes used to write
into the one they had. Upstream's #1184 undo round trips fail on `7f399f838` and pass on
`a0b1daa34`, so those vectors can't pass in Rust until CU-C1's runtime is in.

## What upstream brought

| PR | What | Rust side |
|---|---|---|
| #1166, #1171 | `FieldAssignment` (`group`, `anyone`, `unassigned`) replaces `forAnyone` in the public API; `groupId` stays. Storage is unchanged (`/GroupID`, `/ForAnyone`). A misspelt assignment is refused. | `epdf-engine` forms, changes, transfer, auth scope; every wrapper (D-1) |
| #1173, #1174, #1172 | A field `placeholder`, stored as `/Placeholder` in `/EMBD_Metadata`, 1 to 256 characters, refused by a server older than 3.5. | `epdf-engine` forms; plugin `form` boxes |
| #1168, #1180 | A field names the signature that locked it (`FieldSignatureLock`, `fieldLockRefusing`); fill and sign checks refuse a locked field; `allowsField` takes the assignment. | `epdf-engine` signature and protection; plugins `form`, `signature` |
| #1177, #1185 | Image fields: `takesImage` on a push button, read and written as Acrobat's import-icon script; widget action prediction. | `epdf-engine` forms and annotation; every wrapper |
| #1184 | Undo restores a field's appearance (runtime #135). | vectors only, after CU-C1 |
| #1167, #1169, #1170, #1178, #1182, #1183 | Plugin layer: purpose labels and placeholders on boxes, image fields filled with a picture, armed marks going into fields, signer tools (`signer-` ids), `form.isDesigning()`. | plugins `form`, `signature`, `annotation`, `stamp`, `commands`, `i18n` (D-2) |
| #1181 | Form checks run in a script realm of their own, one form at a time; an unread form is never valid. | plugins `actions` (acrojs), `form` (D-3) |
| #1179 | Core queues events during a mirror's page reload and draws kept changes in order. | the crate that ports `core/main`'s mirror, named in CU-C3 |
| #1175, #1176 | Angular service methods; a draft's blend. | none |

Three new conformance runners (`runFieldLocksConformance`, `runFieldPlaceholderConformance`,
`runImageFieldConformance`, 1,884 lines together) and changes to the anyone-fields, change and
prediction runners become engine vector cases. The `framework/*`, `viewer/chrome` and
`viewer/main` changes have no Rust crate to port into: the merge brings them in unchanged, and the
Rust viewer (`packages/rust-viewer-bundle`, `@embedpdf/viewer` on `core-wasm`) runs them on the
Rust plugins, so CU-C7 checks them there. The `cloudpdf/**`, `api/`, website and docs changes
describe upstream's own products and API and also arrive by the merge alone.

## Rules for this catch-up

The 2026-11-27 rules carry over unchanged: Node, TypeScript, Rust, Kotlin and .NET in the dev
container; Swift and anything Xcode on the Mac (cargo on the host for Apple targets only); nothing
Node on the Mac; `packages/**` keeps upstream behaviour; nothing merges, fast-forwards or pushes
without the user's explicit approval; the frozen impl branch is never touched; every job cleans up
after itself; all work stops, subagents included, when the 5-hour or 7-day usage limit is hit.

Every subagent runs on Opus, the session's model.

## Decisions (ruled by the user 2026-11-30)

D-1. `forAnyone` in the wrappers. Follow upstream: the Rust core and all four wrappers expose
`assignment` as a three-case enum and drop `forAnyone`, keeping `groupId`. The core still reads and
writes `/ForAnyone`, since the file format didn't change. The source break for `forAnyone` users of
`0.0.0-swift.12` and `.13`, `0.0.0-android.4` and `.5`, `rust-viewer-0.0.0-preview.9` and `.10`
doesn't matter: every consumer is internal and none of these versions is a stable release. No
deprecation shim.

D-2. Plugin-layer scope. Port every change in a package that has a Rust crate (`plugin/form`,
`signature`, `annotation`, `actions`, `history`, `commands`, `stamp`, `i18n` and the `core/main`
mirror), held by the plugin vectors. The framework, `viewer-chrome` and docs changes need no port
(see "What upstream brought"); what they need is every plugin method they call, such as
`form.isDesigning()` and the annotation plugin's `hoverGhostIn`, reachable through `core-wasm`.
CU-C6 is the biggest job in the run at 2 to 3 days.

D-3. #1181's script realm. Port it: a form check builds a realm with the document's policy,
environment and name-tree scripts and a sandbox of its own, and the caller destroys it. About a day
inside CU-C6; the risk is the realm's lifetime in the acrojs sandbox.

D-4. Releases and pushes. Approved as written: as in the 2026-11-27 run, CU-C0 to CU-C9 stay local. The runtime fork
push, the plugins fast-forward, the push to `fork` and the `release-train.yml` dispatch happen only
on the user's explicit go-ahead. Cost: until then, `runtime-src` names a commit that exists only in
`~/repos/embed-pdf-runtime`.

## Jobs

Node, Rust, Kotlin and .NET jobs run in a fresh dev container `embed-pdf-catchup1130` (volume
`embedpdf-catchup1130`) on the latest `embedpdf-dev` image, one worktree per job under
`/workspaces/wt/<job>`, heavy builds through `heavy-build.sh`. Container branches come to the host
as git bundles. Swift runs in a host worktree under `.claude/worktrees/`. Reports go to
`docs/research/upstream-catchup-2026-11-30/reports/CU-C<n>.md`, decisions to `decisions.md` and
`decisions/` beside them, scripts to `scripts/`, reusing the 2026-11-27 scripts where they fit.

| Branch | Jobs | Where |
|---|---|---|
| `catchup/2026-11-30-runtime` (runtime repo) | CU-C1 | container |
| `research/catchup-2026-11-30-plugins` | CU-C2, CU-C3, CU-C4, CU-C5, CU-C7 | container |
| `research/catchup-2026-11-30-plugin-crates` | CU-C6, from CU-C4's tip | container |
| `research/catchup-2026-11-30-platforms` | CU-C8, from CU-C7's tip | container, Mac where noted |
| `research/catchup-2026-11-30-swift` | CU-C9, from CU-C8's tip | Mac |

CU-C0, setup (about 30 minutes). Run `python3 .devcontainer/check-pins.py` in a container on
`embedpdf-dev:latest` against `4fd07c5f4`; rebuild with `.devcontainer/build.sh` only if it fails.
Create the container and volume. Confirm the clone has upstream history back to `cda9e82a4`.

CU-C1, runtime (about 1 hour, most of it the `wasm32-eh` build). Merge `a0b1daa34` into
`9472117ed` on `catchup/2026-11-30-runtime`. Diff the built library's export list against
`9472117ed`'s with `lib-exports.sh`: expect no change. Take linux-arm64 PDFium from upstream's
`runtime-a0b1daa34...` release and build `wasm32-eh` with `build-wasm32-eh.sh`. Done when the
export diff is recorded and both libraries load in `pdfium-sys` tests.

CU-C2, merge (about 1 hour). On `research/catchup-2026-11-30-plugins` from `4fd07c5f4`, run
`scripts/sync-upstream.sh --from <local branch at 2011f746d> --runtime-commit <CU-C1 merge>`. Run
`pnpm install`. Done when `cargo build --workspace`, the TS package tests and the engine `:check`
scripts run, failures recorded.

CU-C3, measurement (about 2 hours). Regenerate engine and plugin vectors twice each; both must be
deterministic. Done when the report lists every failing `cargo test` by crate and cause, each new
conformance case without a Rust pass, the crate that ports `core/main`'s mirror, and the new Rust
API surface each wrapper must expose. That list is the work order for CU-C4 to CU-C9.

CU-C4, assignment, placeholder and locks (1.5 to 2 days). #1166, #1171, #1173, #1168 and the
engine half of #1180 in `epdf-engine`: `FieldAssignment` through forms, changes, transfer and auth
scope, `placeholder` with its 3.5 gate, field signature locks and `fieldLockRefusing`. Done when the
anyone-fields, field-placeholder, field-locks, change and transfer vectors pass in Rust.

CU-C5, image fields (about 1 day, after CU-C4 on the same branch). #1177 and #1185: `takesImage`,
the import-icon script read and write, widget action prediction, and the #1184 undo round trips
now that the runtime draws new streams. Done when the image-field, prediction and change vectors
pass in Rust.

CU-C6, plugin crates (2 to 3 days, from CU-C4's tip, beside CU-C5). D-2 and D-3: the plugin-layer
PRs in the table and #1179's mirror reload. Work that needs `takesImage` waits for CU-C5 and
merges its tip first. Done when the plugin vectors pass in Rust.

CU-C7, Rust and Node integration (about 1 day). Merge CU-C6 into the plugins branch and plugins'
current tip. Build the Rust-core `wasm32` payload and run the same rows as the 2026-11-27 CU-C7
(`cargo test --workspace`, engine `:check`, `vectors:check`, `coverage:check`, `test:harness`,
`typecheck`, evidence, `packages/**` tests, `core-wasm` vitest and `test:gc`, `epdf-web`, the
`epdf-node` addon test), against `4fd07c5f4`. Then build `packages/rust-viewer-bundle` with
`build:all` and `typecheck`, and drive the `rust-kernel-eval` viewer in a browser through the new
UI: a placeholder in an empty field, a picture put in an image field, an armed mark going into a
field, a signer tool placing a field, and a form check on a required field. Done when nothing is
worse than the start, the five UI checks pass or each failure is listed, and every new divergence
is listed first in `decisions.md`.

CU-C8, browser, Kotlin and .NET (1 to 1.5 days). Expose `assignment` (D-1), `placeholder`,
`takesImage`, the field's signature lock and the new plugin calls through `epdf-web`, `epdf-uniffi`
and `epdf-capi`. Build the Android and .NET engines against CU-C1's runtime locally. In the
container: `epdf-web` tests, the AAR build and its 16 KB checks, Kotlin `test-command-context.sh`,
`dotnet test`, parity, `pack.sh`, `check-dotnet-engine.sh`, `validate.sh` for `linux-arm64` and
`linux-x64`. On the Mac: the Android emulator smoke test and `validate.sh` for `osx-arm64` and
`osx-x64`; `win-x64` reported as not run. Done when each platform has a test for each new call and
results are no worse than `4fd07c5f4`.

CU-C9, Swift (1 day, Mac). Build the iOS and macOS fork slices for CU-C1's merge, package the
framework locally (`EMBEDPDF_PREBUILT_ENGINE=local`, `EMBEDPDF_NM` set), expose the same surface in
`platforms/apple/EmbedPDF`, run `check-swift-api-coverage.py`, then the Swift tests on the iOS
simulator, macOS arm64 and x86_64. Done when coverage has no new gap and the three runs are no
worse than `4fd07c5f4`.

Approval gate. The ledger's final table is filled in, a whole-branch review runs, and the user is
asked to approve fast-forwarding plugins to `research/catchup-2026-11-30-swift` and pushing it and
the runtime branch.

CU-C10, pushes and release (on go-ahead only). Push `catchup/2026-11-30-runtime` to the runtime
fork's `research/multi-platform-rust-core` and publish `runtime-<sha>`, push plugins to `fork`,
then follow the `release-train-prep` checklist: notes in `docs/releases/` for `0.0.0-swift.14`,
`rust-viewer-0.0.0-preview.11`, `0.0.0-dotnet.5` and `0.0.0-android.6` (each naming D-1's break);
bump `packages/rust-viewer-bundle/package.json`; re-pin the .NET and Android engines until
`check-dotnet-engine.sh` and `check-android-engine.sh` exit 0, since the runtime move changes every
engine hash; dispatch `release-train.yml` with `dry_run=false` and review `summarize`'s publish
plan at the `approve` gate. Nothing pushes to plugins while the train runs.

CU-C11, cleanup (about 30 minutes, after CU-C10 or after the user declines it). Remove
`embed-pdf-catchup1130`, its volumes and worktrees, the host worktrees this run made (this plan's
`.claude/worktrees/catchup-1130-plan` included), the bundles, the `research/catchup-2026-11-30-*`
and `catchup/2026-11-30-runtime` branches once their commits are in plugins and the runtime fork,
and untagged `embedpdf-dev` images no container uses (`docker inspect` first). Done when nothing
named `1130` is left in `git worktree list`, `git branch` or `docker ps -a`.

## Estimate

CU-C0 to CU-C3 take most of a day with the runtime build, the Rust port (CU-C4 to CU-C7) 4.5 to 6
days, the platforms (CU-C8, CU-C9) 2 to 2.5 days, and CU-C10 and CU-C11 half a day: 7.5 to 10 days
in all. The risk is CU-C4's locks and assignment, which change what a signing locks for the second
run in a row and touch the signature vectors 27b settled. CU-C6 is the next risk, since no earlier
run ported this much plugin-layer behaviour.
