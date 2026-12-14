# Upstream catch-up, 2026-12-14 (plan)

> For agentic workers: use superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans. Read `docs/conventions/agent-workflow.md` first. Each job below is a
> task; its "Done when" line is the gate a reviewer checks.

This plan brings `research/multi-platform-rust-core-impl-plugins` ("plugins") from `237155ff0f`
up to upstream `main` at `5c27704b47`. Most of the range is one feature: opt-in annotation sync
(#1216, #1235, #1236, #1239), about 5,000 lines of engine source and 9,000 lines of tests. The
rest is #1227 (signing waits for the mirrors), four website tool PRs, and a runtime move with
one changed export signature and PDFium sync S22.

Upstream stays canonical: the Rust port, the conformance tooling and `platforms/` follow it, and
`packages/**` keeps upstream's behaviour except for the approved exceptions in the
`plugins-ts-exceptions` record.

## Global Constraints

- Every rule in `docs/conventions/agent-workflow.md` holds. Node, Rust, Kotlin (linux/amd64
  image) and .NET run in the dev container; only Swift, Xcode, simulators, the iOS fork slices and
  the Android emulator run on the Mac. No Node on the Mac, not even once.
- `packages/**` behaviour untouched. No push, merge or fast-forward without the user's approval
  for that action. `research/multi-platform-rust-core-impl` is never touched.
- Every subagent runs on the session's model. Work stops at the 5-hour or 7-day usage limit and
  resumes after the reset.
- Hold all merges to `fork`, Renovate included, from the CU-C10 dispatch until the release
  train finishes.
- The repository is public: no names of other projects, people or external ids in commits, docs
  or tests. Upstream's own test names ("Ann", "Bob") come in with the merge and stay as they are.
- Any new FFI type gets a C# bindings build before the train (a uniffi enum variant named like
  its field type broke run 48604626342 at release-dotnet).

## Review Focus

1. Records cross engines. A sync record, snapshot or answer the Rust engine writes decodes in
   upstream's TS codec (`packages/engine/core/src/sync/codec.ts`) and the reverse, resource
   hashes included, and a TS peer and a Rust peer exchanging records converge to the same
   annotations. Owned by CU-C5 (codec round trip) and CU-C6 (mixed-peer test).
2. The changed canonical export. `EPDFDoc_ExportDictCanonicalToOwnedBuffer` now takes six
   arguments; a caller built against five can crash the new runtime (#1239). Every Rust call site
   passes `skip_metadata_strings`, and no wasm payload, Apple, Android or .NET engine pairs old
   bindings with the new runtime. Owned by CU-C4 and the engine-hash checks in CU-C10.
3. Undo across peers. An undo whose annotation differs only in `modifiedBy` (a peer stamped a
   new last editor) still applies; one whose annotation a peer really edited, or that still has a
   reply under it, is refused as upstream refuses it. Owned by CU-C4.
4. Rollback. A tracked edit whose record collection fails, or a peer apply that hits the
   resource limit, leaves the PDF, the records, the waiting links and the shared resource
   references as they were. Owned by CU-C6.
5. Sync off is free. A document opened without `sync: true` keeps no records, answers `doc.sync`
   calls with `Conflict` and reason `sync-disabled`, and opens, edits and saves no slower than at
   `237155ff0f` (upstream's `sync-bench.test.ts` cases as the measure). Owned by CU-C6.

## Pinned targets

| What | Commit |
|---|---|
| Upstream viewer `embedpdf/embed-pdf-viewer` `main` | `5c27704b47` (PR #1239, 2026-12-13) |
| Upstream runtime `embedpdf/runtime`, pinned by that `main` | `4e1acb1cf` (runtime#155), was `d70edea37` |

The merge base is `00d5eaf190`, the 2026-12-07 target. The range is 64 commits (9 first-parent
merges: #1223, #1229, #1230, #1231, #1227, #1216, #1235, #1236, #1239), 202 files, 103 of them
under `packages/`. The runtime range `d70edea37..4e1acb1cf` is 11 first-parent merges:
runtime#144 to #147 (upstream now compiles, packages and checks iOS and Android itself),
#148 to #152 (release workflow), #154 (the canonical export's new argument) and #155 (PDFium sync
S22 to `5eeb6e4bd`, which makes upstream PDFium require Rust; embedpdf/runtime keeps building
without it, `pdf_enable_rust_png = enable_rust`).

## Starting points

| Branch | Commit | Runtime pin |
|---|---|---|
| plugins (local, same as `fork`) | `237155ff0f` | `15ef16e5f` |
| runtime fork `research/multi-platform-rust-core` (`fork/` in `~/repos/embed-pdf-runtime`) | `15ef16e5f` | |

No other catch-up is in flight. The host checkout's `runtime-src` is checked out at
`b1b66a3f9`, behind the committed pin `15ef16e5f`; it is clean, so `git submodule update
packages/engine/runtime/runtime-src` fixes it. The host has 709 GiB free.

Next release versions: `0.0.0-swift.18`, `rust-viewer-0.0.0-preview.15`, `0.0.0-dotnet.9`,
`0.0.0-android.12`.

## What the probes found

`git -c core.commitGraph=false merge-tree --write-tree` of `237155ff0f` with `5c27704b47`: two
conflicts. The `runtime-src` pointer, which `sync-upstream.sh` resolves by design, and
`packages/engine/services/src/worker-host/WorkerHost.ts`, where plugins added the `rustReads`
and Rust session options and upstream added the sync messages. Keep both sides. `pnpm-lock.yaml`
merges clean.

`merge-tree` of `15ef16e5f` with `4e1acb1cf` in the runtime fork: six conflicts.

| File | Resolution |
|---|---|
| `scripts/embedpdf-runtime/target-args.sh` (add/add) | Upstream's layout and its `IOS_DEPLOYMENT_TARGET`, `ANDROID_API_LEVEL`, `MAC_DEPLOYMENT_TARGET` variables; the fork's arms for `wasm32-eh`, `darwin-static-*`, and the static iOS and Android arms with `use_custom_libcxx=false` and `use_clang_modules=false` and their comments (D-2). |
| `scripts/embedpdf-runtime/tests/target-args.test.sh` (add/add) and its `tests/target-args/*.gn` fixtures | Upstream's harness; fixtures for the fork's arms regenerated from the resolved script and checked by eye against the fork's old output. |
| `scripts/embedpdf-runtime/build-target.sh`, `package-target.sh` | Upstream moved its per-target `case` out, as the fork already had; keep the fork's static packaging for mobile. |
| `skia/BUILD.gn` | As in earlier runs: upstream's nested `!is_debug` block, the fork's `pdf_use_skia` gate on expat, and S22's change to keep SkOpts out of the redaction's Skia library. |
| `core/fxcrt/epdf_secure_random.cpp` | Upstream's code, with the fork's Android `arc4random_buf` branch kept beside it. |

`public/` changes in one place that matters: `epdf_capture.h`, the sixth argument
`FPDF_BYTESTRING skip_metadata_strings` before `out_size`. The only Rust caller is
`crates/pdfium/src/capture.rs:186-196`. `fpdf_edit.h` changes a comment only. No export is
added or removed. Upstream also adds `patches/embedpdf-runtime/exports/c-api.map` and
`check-exports.py` for its shared Android library; the fork's static build doesn't use them.

## What upstream brought

| PR | What | Rust side |
|---|---|---|
| #1216 | Sync records in `engine-core`: `sync/` (types, codec v1, key, owner, revision, rights, records, ordering, plan, answer, state, local), public types and helpers from the package root, the rest from `@embedpdf/engine-core/runtime`. | New Rust sync module (CU-C5); tests from `packages/engine/core/test/sync/*.test.ts` and `test/helpers/syncDevices.ts` |
| #1235 | Opt-in sync in the local engine: `sync: true` and `annotationNamePrefix` on open, `doc.sync` (`onChange`, `apply`, `snapshot`, `keyOf`, `refOf`), `SyncTracker`, `LocalDocumentSync`, worker messages; structural edits pause exchange until save and reopen; finishing a signature starts a fresh base. | `epdf-engine` sync feature, dispatch, session (CU-C6); `packages/engine/main/test/sync-*.test.ts` |
| #1236 | Reconciliation: store the accepted record, separate peer ordering from pending server answers, update only the affected records, links and resource references, roll back with the PDF. | CU-C5 (ordering, state), CU-C6 (store, rollback) |
| #1239, runtime#154 | `apply(change, { author })` checks the writer's rights and the document's restrictions in the same transaction; `annotationNamePrefix` and `author.namePrefix`; undo ignores a `modifiedBy`-only difference (`undoComparison.ts`); popup links restored without rewinding the parent's last editor (`popupLinks.ts`, `restoreAttribution.ts`); the six-argument canonical export. | `pdfium` capture call (CU-C4), `epdf-engine` `features/changes`, `features/annotation` write path (CU-C4), rights in CU-C5 |
| #1227 | `sign()`, `finish()`, `completeSignature()`, `addValidationInfo()` and `form.repair()` resolve after the mirrors read the new version; the form host lens gains `whenSynced()`; no `busy` write after close. | `crates/plugins/form`, `crates/plugins/signature` (CU-C7) |
| #1223, #1229, #1230, #1231 | Website tools (redact, split, organize, annotate) and the header Tools menu. | none |

`api/`, `cloudpdf/**`, the website and docs arrive by the merge alone. Sync is local-engine only
upstream (`OpenInput.ts`: "Local engine only"); the cloud engine gets nothing.

## Decisions (ruled by the user, 2026-12-14)

D-1. Full port of sync. The records, codec, planner, rights and ordering, the tracker, the record
store, the worker messages and `doc.sync` go into the Rust engine, and `sync`,
`annotationNamePrefix` and `doc.sync` (`onChange`, `apply` with `author`, `snapshot`, `keyOf`,
`refOf`) reach all four wrappers: `epdf-web`, Swift, Kotlin and .NET. Cost: about 6 to 8 days on
top of the rest, and a large new surface in every wrapper. Upstream says server transport and
offline persistence are separate work; the port stops where upstream stops.

D-2. Keep the fork's static mobile PDFium. Upstream now builds iOS and Android as shared
libraries; the fork keeps static archives so the Rust engine links PDFium into one binary (the
uniffi `.so`, `EmbedPDFBindings.xcframework`). That's why the fork needs `use_custom_libcxx=false`
(Chromium's `std::__Cr` libc++ is a separate target `complete_static_lib` doesn't absorb) and
`use_clang_modules=false` (its vendored libc++ header modules clash with the SDK's or NDK's).
Upstream's mobile release jobs stay unused. Cost: the target-args conflict returns on future
syncs, and the fork keeps building its own mobile slices.

D-3. Releases and pushes. CU-C0 to CU-C9 stay local. The runtime fork push, the plugins
fast-forward, the push to `fork` and the `release-train.yml` dispatch wait for the user's
explicit go-ahead.

#1227 needs no ruling: the Rust form and signature plugins follow upstream.

## Jobs

Node, Rust, Kotlin and .NET jobs run in a fresh dev container `embed-pdf-catchup1214` (volume
`embedpdf-catchup1214`) on the latest `embedpdf-dev` amd64 image, one worktree per job under
`/workspaces/wt/<job>`, heavy builds through `heavy-build.sh`. Container branches come to the
host as git bundles. Swift runs in a host worktree under `.claude/worktrees/`. Reports go to
`docs/research/upstream-catchup-2026-12-14/reports/CU-C<n>.md`, decisions to `decisions.md`, and
the 12-07 `scripts/` (`docs/research/upstream-catchup-2026-12-07/scripts/`) are copied and
reused.

| Branch | Jobs | Where |
|---|---|---|
| `catchup/2026-12-14-runtime` (runtime repo) | CU-C1 | container, Mac for the iOS slice |
| `research/catchup-2026-12-14-plugins` | CU-C2 to CU-C7 | container |
| `research/catchup-2026-12-14-platforms` | CU-C8, from CU-C7's tip | container, Mac for the emulator |
| `research/catchup-2026-12-14-swift` | CU-C9, from CU-C8's tip | Mac |

CU-C0, setup (about 30 minutes). `python3 -I .devcontainer/check-pins.py` in a container on
`embedpdf-dev:latest` against `237155ff0f`; rebuild only if it fails. Create the container and
volume. Confirm the clone has upstream history back to `00d5eaf190` (`git fetch --deepen=500
origin main` if shallow). Bring the host `runtime-src` checkout to `15ef16e5f`. Done when the
container builds `237155ff0f` and the host has 150 GB free.

CU-C1, runtime (about 3 hours). Merge `4e1acb1cf` into `15ef16e5f` on
`catchup/2026-12-14-runtime`, resolving the six conflicts as the probe table says. Run
`tests/target-args.test.sh`. Diff the export list with `lib-exports.sh`: expect no name change;
confirm the canonical export's six-argument prototype in the built header. Build `wasm32-eh` and
linux-arm64 in the container, `android-arm64` in the container and `ios-arm64` on the Mac as
smoke tests (S22 rolls harfbuzz, freetype and agg and changes the Rust-gated PNG path, which no
fork slice has built yet). Done when the target-args test passes, the export diff shows only the
signature change, all four libraries build, and `pdfium-sys` tests load linux and wasm.

CU-C2, merge (about 1 hour). On `research/catchup-2026-12-14-plugins` from `237155ff0f`, run
`scripts/sync-upstream.sh --from <local branch at 5c27704b47> --runtime-commit <CU-C1 merge>`,
resolve `WorkerHost.ts` keeping both sides, then `pnpm install`. Done when `cargo build
--workspace` (expect `capture.rs` to fail until CU-C4), the TS package tests and the engine
`:check` scripts run, failures recorded.

CU-C3, measurement (about 2 hours). Regenerate engine and plugin vectors twice each. List every
failing `cargo test` by crate and cause; every new conformance case without a Rust pass (the
`runChangeConformance` and `runAnnotationAttributionConformance` additions, the sync suites, the
#1227 integration cases); and the sync API each wrapper must expose. Check H3's guards are still
in `edit.ts` and `edit-commit.ts`. Done when the report is the work order for CU-C4 to CU-C9.

CU-C4, runtime ABI and attribution (about 1.5 days). `capture.rs` passes `skip_metadata_strings`
(an empty list keeps the old behaviour); callers that compare for undo pass the keys
`undoComparison.ts` passes. Port #1239's non-sync engine changes: undo ignores a
`modifiedBy`-only difference, popup links restore without rewinding the parent's last editor, a
new popup that opens or closes a note needs edit rights on the note
(`runAnnotationAttributionConformance`: "a new popup can change the open flag only on an
editable note"), plus `annotationWriteWatch`, `writeAnnotationRelationship`, `writeEmbedMetadata`,
`ChangeRecord` and `objectCaptures` changes into `crates/epdf-engine/src/features/changes` and
`features/annotation/write`. Done when the new change and attribution conformance cases pass in
Rust, Review Focus 3 has a test for each side, and the 12-07 vectors still pass.

CU-C5, sync core (about 2.5 days). A Rust sync module ported from
`packages/engine/core/src/sync/`, one Rust file per TS file, serde types matching
`sync/types.ts` field for field. The public helpers (`checkSyncRecord`, the key, owner and
revision functions, the codec) are public in Rust as upstream exports them from the package root;
the planner and state stay crate-internal as upstream keeps them in `/runtime`. Port every case in
`test/sync/*.test.ts`, the `gate` seeds at upstream's default count, with `SYNC_GATE_SEED`-style
replay of one seed. Add a codec round-trip test against JSON the TS codec wrote (fixtures
generated in the container by a script under `docs/research/upstream-catchup-2026-12-14/scripts/`).
Done when every ported case passes and the round trip is byte-identical both ways.

CU-C6, sync engine (about 2.5 days, after CU-C5). `SyncTracker`, `SyncRecordStore`,
`SyncSessionView`, `pagesWrittenBy`, `readPageKeys`, `writeSyncPlan`, `journaledMap` and
`LocalDocumentSync` into `epdf-engine`; `sync` and `annotationNamePrefix` on open; the new
`worker-protocol.ts` messages through dispatch and `packages/core-wasm`. Port the cases in
`packages/engine/main/test/sync-*.test.ts` (acceptance, after-signature, author, keys-as-opened,
layer-file, listener-timing, opt-in, record-store, save-load, undo, real-engines) as Rust tests or
as `core-wasm` vitest against the Rust payload, whichever the existing suite for that area uses.
Add the mixed-peer test (Review Focus 1): a TS local engine and the Rust engine open the same
file, edit, exchange records both ways and in reverse order, and end with equal snapshots. Run
upstream's `sync-bench.test.ts` against both engines and record the numbers. Done when the ported
cases pass, the mixed-peer test passes, rollback (Review Focus 4) and sync-off (Review Focus 5)
each have a test, and the bench shows no regression on the sync-off path.

CU-C7, plugin integration (about 1 day). #1227 in `crates/plugins/form` (`when_synced()` on the
host lens, `repair()` waits for its read) and `crates/plugins/signature` (the four signing calls
wait for their own and the form's mirror read, never reject on close, no `busy` write after
close); the `history` controller and `signature/sync/signatures.ts`, `write/validation-info.ts`
changes. Port the new cases in `finish.integration.test.ts` and `repair.integration.test.ts`.
Then the 12-07 CU-C6 rows (`cargo test --workspace`, engine `:check`, `vectors:check`,
`coverage:check`, `test:harness`, `typecheck`, `packages/**` tests, `core-wasm` vitest and
`test:gc`, `epdf-web`, `epdf-node`) against `237155ff0f`. Build `packages/rust-viewer-bundle` and
drive `rust-kernel-eval` in a browser: finish a signature and read `lockedBy` on the next line;
open two tabs with `sync: true`, edit in one, apply in the other, undo after the peer moved the
note. Done when nothing is worse than the start and every new divergence is listed first in
`decisions.md`.

CU-C8, browser, Kotlin and .NET (about 2.5 days). D-1's surface through `epdf-web`,
`epdf-uniffi` (Kotlin) and `epdf-capi` (.NET): the open options, `doc.sync` with its five calls,
`SyncChange`, `SyncSnapshot`, `SyncApplyOptions` with `author` and `origin`, and the change
listener as each platform does listeners today. Each wrapper gets three tests: opt-in off answers
`sync-disabled`; a record from one document applied to a second copy shows the annotation; an
`author` without rights is refused. Container: `epdf-web` tests, AAR build and 16 KB checks,
Kotlin `test-command-context.sh`, `dotnet test`, the C# bindings build, parity, `pack.sh`,
`check-dotnet-engine.sh`, `validate.sh` for `linux-arm64` and `linux-x64`. Mac: Android emulator
smoke test, `validate.sh` for `osx-arm64` and `osx-x64`; `win-x64` reported as not run. Done when
each new call on the three platforms has its tests and results are no worse than `237155ff0f`.

CU-C9, Swift (about 1.5 days, Mac). Build the iOS and macOS fork slices for CU-C1's merge,
package locally (`EMBEDPDF_PREBUILT_ENGINE=local`, `EMBEDPDF_NM` set), expose D-1's surface in
`platforms/apple/EmbedPDF` with the same three tests as CU-C8 (`@_spi(Testing)`, never
`@testable`), run `check-swift-api-coverage.py`, then the Swift tests on the iOS simulator,
macOS arm64 and x86_64. Done when coverage has no new gap and the three runs are no worse than
`237155ff0f`.

Approval gate. The ledger is filled in and a whole-branch review runs (the 11-30 run found four
real port bugs this way); with sync's size, the review reads CU-C5 and CU-C6 against the TS
source file by file. The user is asked to approve fast-forwarding plugins to
`research/catchup-2026-12-14-swift` and pushing it and the runtime branch.

CU-C10, pushes and release (on go-ahead only). Push `catchup/2026-12-14-runtime` to the runtime
fork's `research/multi-platform-rust-core`; push plugins to `fork`; then the `release-train-prep`
checklist: notes in `docs/releases/` for `0.0.0-swift.18`, `rust-viewer-0.0.0-preview.15`,
`0.0.0-dotnet.9` and `0.0.0-android.12`, and the per-release section in
`docs/releases/dotnet-engine.md`; bump `packages/rust-viewer-bundle/package.json`; re-pin .NET
and Android until `check-dotnet-engine.sh` and `check-android-engine.sh` exit 0 (the runtime
move changes every engine hash); tell the user to hold all merges, check the fork tip, dispatch
with `dry_run=false`, review at the `approve` gate; dispatch `pages.yml` by hand after the train.

CU-C11, cleanup (about 30 minutes). Remove `embed-pdf-catchup1214`, its volumes and worktrees,
the host worktrees (this plan's `.claude/worktrees/catchup-1214-plan` included), the bundles, the
`research/catchup-2026-12-14-*` and `catchup/2026-12-14-runtime` branches once merged, and
untagged `embedpdf-dev` images no container uses. Done when nothing named `1214` is left in `git
worktree list`, `git branch` or `docker ps -a`.

## Estimate

CU-C0 to CU-C3 take most of a day, CU-C4 1.5 days, the sync port (CU-C5, CU-C6) 5 days, CU-C7 a
day, the platforms (CU-C8, CU-C9) 4 days, CU-C10 and CU-C11 half a day: about 13 days in all,
twice the 12-07 run. The risks are the sync port's size, where a planner rule ported slightly
wrong lets peers diverge only under some delivery orders (the gate seeds and the mixed-peer test
are the guard), and CU-C1's S22 build, which no fork slice has built yet.
