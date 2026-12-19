# Upstream catch-up, 2026-12-18 (plan)

> For agentic workers: use superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans. Read `docs/conventions/agent-workflow.md` first. Each job below is a
> task; its "Done when" line is the gate a reviewer checks.

This plan brings `research/multi-platform-rust-core-impl-plugins` ("plugins") from `707d4d9c9c`
up to upstream `main` at `57832c36e4`. Nearly the whole range is the second half of annotation
sync: server ordering with submissions and answers (#1241), offline recovery through an
app-supplied `SyncStorage` (#1244), a transactional change ledger (#1243), bounded waiting
(#1251), public type fixes (#1253), and the viewer-level connection that wires `doc.sync` to an
app's transport as each document opens and closes (#1254, #1261). Upstream added about 6,200
lines of `packages/**` source and 11,600 lines of tests. The runtime pin does not move.

Upstream stays canonical: the Rust port, the conformance tooling and `platforms/` follow it, and
`packages/**` keeps upstream's behaviour except for the approved exceptions in the
`plugins-ts-exceptions` record.

## Global Constraints

- Every rule in `docs/conventions/agent-workflow.md` holds. Anything that can run in the dev
  container runs there: Node, Rust, Kotlin (linux/amd64 image), .NET, the conformance and vector
  scripts, the bundle build. Only Swift, Xcode, simulators and the Android emulator run on the
  Mac. No Node on the Mac, not even once.
- `packages/**` behaviour untouched. No push, merge or fast-forward without the user's approval
  for that action. `research/multi-platform-rust-core-impl` is never touched.
- Every subagent runs on the session's model. Work stops at the 5-hour or 7-day usage limit and
  resumes after the reset.
- Hold all merges to `fork`, Renovate included, from the CU-C9 dispatch until the release train
  finishes.
- The repository is public: no names of other projects, people or external ids in commits, docs
  or tests. Upstream's own test names come in with the merge and stay as they are.
- Any new FFI type gets a C# bindings build before the train (a uniffi enum variant named like
  its field type broke run 48604626342 at release-dotnet). Server order adds several (`SyncSubmission`,
  `SyncAnswer` variants, `SyncRecovery` state), so this bites here.

## Review Focus

1. Mixed engines in server order. A submission the Rust engine queues, answered by a server that
   also serves a TS client, settles the same way on both: same confirmed rows, same restored
   annotation for a refused edit (`syncOriginal.ts`), same stack position. Owned by CU-C4's
   mixed-peer test, extended from the 12-14 client-order one.
2. Storage commits before the edit resolves. With `syncStorage`, an edit whose `commit` returns
   `stale` or `aborted`, or times out at `storageTimeoutMs`, leaves the PDF as it was and moves
   `recovery.state` to `retrying` then `failed`; `retry()` stores the same batch without
   replaying the edit; a reopen restores the checkpoint before the first read. Owned by CU-C4,
   run through the Rust port of `runSyncStorageConformance` against a file-backed storage.
3. The `sync` option changed type. `sync: true` is gone; `'client'`, `'server'` and `null`
   replace it, and a method of the other order fails with `Conflict` and reason
   `wrong-sync-order`. Every wrapper test that opened with `true` moves to `'client'`, and each
   wrapper has one test for `wrong-sync-order`. Owned by CU-C4 (engine) and CU-C7, CU-C8
   (wrappers).
4. Close while a send is running. The viewer connection waits for outstanding handlers up to the
   close deadline, then aborts, then runs cleanup once, in both close orders upstream tests
   (`a039a003a7`). A native viewer that closes a document mid-send neither hangs nor loses the
   last change. Owned by CU-C5, and by one test per native viewer in CU-C7 and CU-C8.
5. Sync off stays free, and server order with no storage stays close to client order. The 12-14
   `sync_bench` numbers for sync off do not regress, and upstream's `sync-recovery-bench` cases
   run against the Rust engine with the numbers recorded. Owned by CU-C4.

## Pinned targets

| What | Commit |
|---|---|
| Upstream viewer `embedpdf/embed-pdf-viewer` `main` | `57832c36e4` (PR #1261) |
| Upstream runtime `embedpdf/runtime`, pinned by that `main` | `4e1acb1cf`, unchanged since the 12-14 target |

The merge base is `5c27704b47`, the 12-14 target. The range is 100 commits, 14 first-parent
merges: #1243, #1241, #1244, #1234, #1245, #1237 (version packages), #1250 (3.7.0 recovery),
#1251, #1253, #1254, #1257, #1258, #1255 (version packages), #1261. 451 files change; 286 of them
are under `packages/`, 129 under `cloudpdf/` and `api/`.

## Starting points

| Branch | Commit | Runtime pin |
|---|---|---|
| plugins (local, same as `fork`) | `707d4d9c9c` | `97f36fbb2` |
| runtime fork `research/multi-platform-rust-core` | `97f36fbb2` (contains `4e1acb1cf`) | |

Release train run 50393513902 (swift.20, preview.16, dotnet.10, android.13) is running on
`707d4d9c9c` as this plan is written. Its `pin` job may push an Apple pin commit to plugins, so
the catch-up starts from whatever plugins' tip is once that run ends, not from `707d4d9c9c` by
hash. If the train fails and is not rerun, start from `707d4d9c9c`.

Next release versions, assuming run 50393513902 publishes: `0.0.0-swift.21`,
`rust-viewer-0.0.0-preview.17`, `0.0.0-dotnet.11`, `0.0.0-android.14`.

The host has 640 GiB free. The host checkout's `runtime-src` is at `15ef16e5f`, behind its pin;
it does not matter for this plan, since every build runs in a container or a fresh worktree.

## What the probe found

`git -c core.commitGraph=false merge-tree --write-tree 707d4d9c9c 57832c36e4`: one conflicted
file, `packages/engine/services/src/worker-host/WorkerHost.ts`, three hunks. Keep both sides in
each.

| Hunk | Plugins side | Upstream side |
|---|---|---|
| Fields | `rehearsal: RustSessionRehearsal` | `stagedChanges` (the transactional ledger), `restoring` |
| `checkPasswordPermissions` | Rehearsal short-circuit, then the locked-session unlock that keeps `lockedSync` | A rewrite around `SecurityReader` that unlocks a parked session and arms `restoring`. Put the rehearsal check first, then upstream's body unchanged; check upstream's body still reads `lockedSync` |
| Shutdown | Disposes models, closes sessions, destroys the rehearsal | `this.disposeSession(key, session)` per session. Keep upstream's loop, then the two rehearsal lines |

`pnpm-lock.yaml` merges clean. No runtime merge is needed: the fork's `97f36fbb2` already
contains upstream's pin, so `sync-upstream.sh` runs with `--runtime-commit 97f36fbb2`.

## What upstream brought

| PR | What | Rust side |
|---|---|---|
| #1243 | A change's result and undo record are kept only after the PDF transaction commits (`stagedChanges`, `KeptResult`); a retried opId answers from the staged result. | `epdf-engine` `features/changes`, dispatch (CU-C4) |
| #1241 | Server order: `sync: 'client' \| 'server' \| null`, `ServerDocumentSync` with `pending()`, `onPending()`, `answer()`, `SyncSubmission`; reconciliation against trusted server rows (`sync/reconcile.ts`, `answerKeys.ts`); refused edits and deletions restored from the original layer at their original references and stack positions (`syncOriginal.ts`); single-annotation reads for confirmations (`RawAnnotationReader`). | `epdf-engine/src/sync` (CU-C3), `features/sync` (CU-C4) |
| #1244 | Offline recovery: `syncStorage` on open, checkpoints (`sync/checkpoint.ts`, `readCheckpoint.ts`), `SyncRecovery` (`state`, `canRetry`, `canDownloadCopy`, `downloadCopy()`, `onFailure()`, `retry()`), the IndexedDB adapter, `runSyncStorageConformance`, separate storage, worker and retry deadlines. | Checkpoint codec in CU-C3; storage binding, checkpoint writer and recovery in CU-C4; the IndexedDB adapter stays TS (browser only) |
| #1251, #1253 | Bounded waiting (`sync/waiting.ts`), planner bounds that refuse excess revisions together, self-contained snapshot transfers (`splitSyncSnapshot`), snapshot JSON (`parseSyncSnapshot`, `stringifySyncSnapshot`), the public sync types exported from both engines. | CU-C3 |
| #1234, #1245 | Worker queue slots released when a send fails (`not-cloneable`); `unflatten` refuses reserved key segments. | `wire` decode in `epdf-engine` for #1245 (CU-C4); #1234 is the TS worker transport only, nothing to port |
| #1254, #1261 | Viewer-level sync: `clientSync()`, `serverSync()`, `ViewerSync`, the kernel's `sync` and `annotationNamePrefix` settings, open waits for `connect`, close finishes sends then aborts then cleans up; every framework's `<Viewer>` takes `sync` as a prop. | `epdf-kernel` and `epdf-viewer-host` (CU-C5); framework props arrive by merge and are checked in the Rust viewer |
| #1250, #1257, #1258, #1237, #1255 | 3.7.0 recovery notes, cloud server session and JWT work, version bumps. | none |

`api/`, `cloudpdf/**`, the website and docs arrive by the merge alone. Sync remains local-engine
only upstream.

## Decisions (ruled by the user, 2026-12-18: every recommendation taken)

D-1. Server order everywhere. Port `'server'` order (`pending`, `onPending`, `answer`, the
reconciler, refused-edit restore) into the Rust engine and expose it in `epdf-web`, Swift,
Kotlin and .NET, as 12-14 D-1 did for client order. Recommended. Cost: about 3 days in the
engine and 2 more across the wrappers; without it the wrappers can only talk to peers, not to a
server.

D-2. Offline storage. Upstream's `SyncStorage` is an interface the app implements (`acquire`,
then `load`, `commit`, `release` on a session). Three ways to carry it:
(a) The engine's checkpoint writer, recovery state machine and storage binding in Rust, with a
storage callback protocol in every wrapper (a Swift protocol, a uniffi callback interface for
Kotlin, a C# interface through `epdf-capi`, a JS object in `epdf-web` so upstream's
`indexedDBSyncStorage` works unchanged). Each wrapper runs the storage conformance suite
against a file-backed test storage. No native adapter ships. About 4 days.
(b) Rust and `epdf-web` only; native wrappers get server order without storage and keep
pending submissions in memory, as upstream allows ("Without syncStorage, save these before
closing"). About 1.5 days.
(c) None now; `syncStorage` refused on every Rust surface with a clear error, filed as an issue.
Ruled: (a). It keeps the "every wrapper catches up" rule, and the callback protocol is the
hard part, which only gets harder once apps build on (b). Cost: three new callback surfaces that
cross threads (storage calls come from the engine's worker), each with a timeout path to test.

D-3. Viewer-level sync in the native viewers. `packages/core/main` has a Rust crate
(`epdf-kernel`), so by 11-30 D-2 the connection is ported there. The question is the native
viewer surface: a `sync` setting on the Swift `PDFViewer` configuration, the Kotlin and .NET
viewer hosts, taking a connect callback per document. Recommended: port it, with the close
ordering of Review Focus 4. Cost: about 1.5 days, and a callback that must not block the
viewer's open on the main thread.

D-4. The `sync: true` break follows upstream with no shim, as 11-30 D-1 ruled for an earlier
rename (consumers are internal, versions unstable). Taken as the default unless the user says
otherwise. Release notes for all four platforms say it.

D-5. Releases and pushes. CU-C0 to CU-C8 stay local. The plugins fast-forward, the push to
`fork` and the `release-train.yml` dispatch wait for the user's explicit go-ahead. No runtime
push is needed.

## Jobs

Node, Rust, Kotlin and .NET jobs run in a fresh dev container `embed-pdf-catchup1218` (volume
`embedpdf-catchup1218`) on the latest `embedpdf-dev` amd64 image, one worktree per job under
`/workspaces/wt/<job>`, heavy builds through `heavy-build.sh`. Container branches come to the
host as git bundles. Swift runs in a host worktree under `.claude/worktrees/`. Reports go to
`docs/research/upstream-catchup-2026-12-18/reports/CU-C<n>.md`, decisions to `decisions.md`, and
the 12-14 `scripts/` are copied and reused.

| Branch | Jobs | Where |
|---|---|---|
| `research/catchup-2026-12-18-plugins` | CU-C1 to CU-C6 | container |
| `research/catchup-2026-12-18-platforms` | CU-C7, from CU-C6's tip | container, Mac for the emulator |
| `research/catchup-2026-12-18-swift` | CU-C8, from CU-C7's tip | Mac |

CU-C0, setup (about 30 minutes). Wait for run 50393513902 to end and note plugins' tip
(`git fetch fork`). `python3 -I .devcontainer/check-pins.py` in a container on
`embedpdf-dev:latest` against that tip; rebuild the image only if it fails. Create the container
and volume. Confirm the clone has upstream history back to `5c27704b47`. Done when the container
builds the starting tip and `cargo test -p epdf-engine sync` passes there.

CU-C1, merge (about 1 hour). On `research/catchup-2026-12-18-plugins` from the starting tip, run
`scripts/sync-upstream.sh --from <local branch at 57832c36e4> --runtime-commit 97f36fbb2`,
resolve `WorkerHost.ts` as the probe table says, then `pnpm install`. Done when `cargo build
--workspace`, the TS package tests, `test:harness` (the rehearsal path through `WorkerHost.ts`)
and the engine `:check` scripts run, failures recorded.

CU-C2, measurement (about 2 hours). Regenerate engine and plugin vectors twice each. List every
failing `cargo test` by crate and cause; every new conformance case without a Rust pass,
including the eight `packages/engine/core/fixtures/sync/*.json` fixtures and
`runSyncStorageConformance`; and the API each wrapper gains under D-1 to D-3 as ruled. Read open
fork issues #107, #108, #109, #112, #113 and #119 against upstream's changes (#1253 touched
`apply` without `author`, the codec now accepts snapshots) and mark each as fixed by the merge,
changed, or still open. Done when the report is the work order for CU-C3 to CU-C8.

CU-C3, sync core (about 2 days). Into `crates/epdf-engine/src/sync/`, one Rust file per new TS
file: `waiting.rs`, `reconcile.rs`, `answer_keys.rs`, `checkpoint.rs`, `read_checkpoint.rs`,
`record_checks.rs`, `draft.rs`, `storage.rs` (the trait and batch types only), and the changes to
`codec`, `plan`, `ordering`, `answer`, `state`, `local`, `rights`, `types`. The codec gains
`parse_sync_snapshot`, `stringify_sync_snapshot`, `split_sync_snapshot`, public as upstream
exports them from the package root. Port every changed or new case in
`packages/engine/core/test/sync/*.test.ts` (`waiting`, `checkpoint`, `reconcile`, `codec`,
`answer`, `plan`) and the `flatten.test.ts` reserved-segment cases. Run the eight sync fixtures
through a Rust fixture runner. Extend the 12-14 codec round trip to snapshots and checkpoints,
TS-written and Rust-written both ways. Done when every ported case passes, the fixtures pass,
and the round trips are byte-identical.

CU-C4, sync engine (about 3.5 days with D-2 (a), after CU-C3). Into `epdf-engine`
`features/sync`: server order in the tracker (`SyncSubmissions`, `pending`, `on_pending`,
`answer`), `syncOriginal` restore, `SyncCheckpointWriter`, the storage binding with its three
deadlines and the recovery state machine, the `RawAnnotationReader` single read; the
`stagedChanges` ledger in `features/changes`; the new `worker-protocol.ts` messages through
dispatch and `packages/core-wasm`. Port the cases in `packages/engine/main/test/sync-*.test.ts`
that are new or changed (`server`, `server-worker`, `refusal`, `restore`, `storage`, `recovery`,
`reconnect`, `checkpoint`, `capacity`, `remote-reads`, plus the changed `opt-in`, `author`,
`acceptance`, `listener-timing`, `keys-as-opened`, `after-signature`, `layer-file`) and
`write-transactions.test.ts`, as Rust tests or as `core-wasm` vitest, whichever the existing
suite for that area uses. Port `runSyncStorageConformance` and run it against a Rust
file-backed storage modelled on `test/helpers/fileSyncStorage.ts`. Extend the mixed-peer test to
server order (Review Focus 1). Run `sync-bench` and `sync-recovery-bench` against both engines and
record the numbers. Done when the ported cases pass, conformance passes, Review Focus 1, 2, 3 and
5 each have a test, and sync-off shows no regression against the starting tip.

CU-C5, kernel and viewer host (about 1.5 days, after CU-C4). `sync-connection.ts` into
`epdf-kernel`: `ViewerSync`, `client_sync`, `server_sync`, the `sync` and
`annotation_name_prefix` settings with `sync` as a whole setting, open waiting for `connect`,
close finishing sends, aborting, then cleanup once; `kernel.ts`, `changes.ts`, `settle.ts` and
`context.ts` changes. Port `packages/core/main/test/sync-connection.test.ts` and
`viewer-sync-settings.test.ts`. Carry the setting through `epdf-viewer-host`. Done when the
ported cases pass and Review Focus 4 has a test in `epdf-kernel` for each close order.

CU-C6, integration (about 1 day). The 12-14 CU-C7 rows (`cargo test --workspace`, engine
`:check`, `vectors:check`, `coverage:check`, `test:harness`, `typecheck`, `packages/**` tests,
`core-wasm` vitest and `test:gc`, `epdf-web`, `epdf-node`) against the starting tip. Build
`packages/rust-viewer-bundle` and drive `rust-kernel-eval` in a browser: open with
`serverSync()` against a stub server in the page, edit, see `pending()` hold it, answer it, then
refuse one and watch the annotation return; open with IndexedDB storage, reload mid-edit and see
the checkpoint restore. Done when nothing is worse than the start and every new divergence is
listed first in `decisions.md`.

CU-C7, browser, Kotlin and .NET (about 3 days with D-1 to D-3 as recommended). Through
`epdf-web`, `epdf-uniffi` (Kotlin) and `epdf-capi` (.NET): the `sync` order option, the three
`DocumentSync` shapes as each platform models a union, server order's calls, `SyncRecovery`, the
storage callback protocol, snapshot JSON helpers, and the viewer `sync` setting. Each wrapper
gets tests for: `wrong-sync-order`; a submission answered `settled` and one refused (the
annotation returns); a storage `commit` that fails then `retry()` succeeds; the storage
conformance suite against a file-backed storage; closing mid-send. Container: `epdf-web` tests,
AAR build and 16 KB checks, Kotlin `test-command-context.sh`, `dotnet test`, the C# bindings
build, parity, `pack.sh`, `check-dotnet-engine.sh`, `validate.sh` for `linux-arm64` and
`linux-x64`. Mac: Android emulator smoke test, `validate.sh` for `osx-arm64` and `osx-x64`;
`win-x64` reported as not run. Done when each new call on the three platforms has its tests and
results are no worse than the starting tip.

CU-C8, Swift (about 2 days, Mac). Package locally (`EMBEDPDF_PREBUILT_ENGINE=local`,
`EMBEDPDF_NM` set; the slices from the release-fork-slices artifacts, since the runtime did not
move), expose the same surface as CU-C7 in `platforms/apple/EmbedPDF` (`Sync.swift`, the
`PDFViewer` configuration), with the storage protocol `Sendable` and its calls `async`, and the
same tests (`@_spi(Testing)`, never `@testable`). Run `check-swift-api-coverage.py`, then the
Swift tests on the iOS simulator, macOS arm64 and x86_64. Done when coverage has no new gap and
the three runs are no worse than the starting tip.

Approval gate. The ledger is filled in and a whole-branch review runs, reading CU-C3 to CU-C5
against the TS source file by file (the 11-30 and 12-14 reviews both found real port bugs this
way). The user is asked to approve fast-forwarding plugins to
`research/catchup-2026-12-18-swift` and pushing it.

CU-C9, push and release (on go-ahead only). Push plugins to `fork`; then the `release-train-prep`
checklist: notes in `docs/releases/` for the four versions above, with D-4's break called out,
and the per-release section in `docs/releases/dotnet-engine.md`; bump
`packages/rust-viewer-bundle/package.json`; re-pin .NET and Android until
`check-dotnet-engine.sh` and `check-android-engine.sh` exit 0; tell the user to hold all merges,
check the fork tip, dispatch with `dry_run=false`, review at the `approve` gate; dispatch
`pages.yml` by hand after the train.

CU-C10, cleanup (about 30 minutes). Remove `embed-pdf-catchup1218`, its volumes and worktrees,
the host worktrees (this plan's `.claude/worktrees/catchup-1218-plan` included), the bundles, the
`research/catchup-2026-12-18-*` branches once merged, and untagged `embedpdf-dev` images no
container uses. Done when nothing named `1218` is left in `git worktree list`, `git branch` or
`docker ps -a`.

## Estimate

With D-1 to D-3 as recommended: CU-C0 to CU-C2 most of a day, CU-C3 2 days, CU-C4 3.5 days,
CU-C5 1.5 days, CU-C6 a day, the platforms (CU-C7, CU-C8) 5 days, CU-C9 and CU-C10 half a day.
About 14 days. D-2 (b) saves about 2.5 days, (c) about 4. The risks are the storage callbacks
crossing threads on three native platforms, where a deadline that fires while a callback is
still running is the case most likely to leak a reservation (upstream fences late calls after
`release`; each wrapper needs a test for it), and reconciliation, where a restore placed one
stack position off only shows up with replies under the refused annotation.
