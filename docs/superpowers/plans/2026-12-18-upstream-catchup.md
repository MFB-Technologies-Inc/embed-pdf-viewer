# Upstream catch-up, 2026-12-18: Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. Read `docs/conventions/agent-workflow.md` before any step.

**Goal:** bring `research/multi-platform-rust-core-impl-plugins` ("plugins") up to upstream `main` at `57832c36e4`, with server-ordered annotation sync, offline sync storage and the viewer-level sync connection ported to Rust and exposed on all four platforms.

**Architecture:** the work follows the fork's existing split. Pure record logic goes into `crates/epdf-engine/src/sync/`. The worker half of the engine (transactions, tracker, checkpoints) goes into `crates/epdf-engine/src/features/` and `host.rs`. The main-thread half (open flow, storage binding, deadlines, recovery) goes into `crates/epdf-viewer-host`, which Swift, Kotlin and .NET all wrap through UniFFI. The browser runs the Rust kernel over upstream's TypeScript engine, so upstream's server order and storage reach it by merge, and only the `core-wasm`/`epdf-web` bridge changes. The viewer-level connection goes into `crates/epdf-kernel`.

**Tech Stack:** Rust (`epdf-engine`, `epdf-kernel`, `epdf-viewer-host`, `epdf-web`), UniFFI (Kotlin, Swift, C# through `uniffi-bindgen-cs`), TypeScript only in the fork-owned `packages/core-wasm`, vitest, Swift Testing, JUnit, xUnit.

**Spec:** upstream itself, `git diff 5c27704b47 57832c36e4`. The four port maps beside this file are the file-by-file reading of that diff, with every signature, constant, error string and test name the tasks below cite:

| Map | Covers | Tasks |
|---|---|---|
| [`map-core.md`](2026-12-18-upstream-catchup/map-core.md) | `packages/engine/core/src/sync/**` into `crates/epdf-engine/src/sync/` | CU-C3 |
| [`map-engine.md`](2026-12-18-upstream-catchup/map-engine.md) | engine services and main, wire protocol, storage design | CU-C4, CU-C5 |
| [`map-kernel.md`](2026-12-18-upstream-catchup/map-kernel.md) | `packages/core/main` into `crates/epdf-kernel`, browser bundle | CU-C6, CU-C7 |
| [`map-wrappers.md`](2026-12-18-upstream-catchup/map-wrappers.md) | viewer-host UniFFI surface, web, Kotlin, .NET, Swift | CU-C5, CU-C7, CU-C9 to CU-C11 |

A step that says "per map-core §2.12" means: the signatures, constants and messages in that section are the requirement, verbatim. Map line refs use `U:` for upstream at `57832c36e4`, `O:` for upstream at `5c27704b47`, `F:` for the fork at `707d4d9c9c`.

## Global Constraints

- Anything that can run in the dev container runs there: Rust, Node, pnpm, vitest, Kotlin and Gradle (linux/amd64 image), .NET, vector and conformance scripts, the bundle build. The Mac runs only Swift, Xcode, simulators, the Android emulator and the osx `validate.sh` rows. No Node on the Mac, not once.
- Container: `embed-pdf-catchup1218` (arm64, `embedpdf-dev:latest`), volume `embedpdf-catchup1218`, one worktree per task under `/workspaces/wt/<task>`. Kotlin and Gradle need the Android SDK and NDK, which exist only for x86_64 Linux, so CU-C9 runs in a second container `embed-pdf-catchup1218-android` on `embedpdf-dev:amd64` (volume `embedpdf-catchup1218-android`), created when CU-C9 starts and fed by git bundle. Everything else stays on arm64, where it runs without emulation. In the steps, a command block marked `(container)` runs as `docker exec -w /workspaces/wt/<task> embed-pdf-catchup1218 bash -lc '<command>'`. Heavy builds go through `heavy-build.sh`. Branches move to the host as git bundles.
- `packages/**` upstream behaviour stays as upstream wrote it, except the approved exceptions in the `plugins-ts-exceptions` record. `packages/core-wasm` is fork-owned port code and may change.
- Rust matches upstream TS: names snake_cased with the TS name in the doc comment, error messages byte for byte, `Result<_, EngineError>` built with `EngineError::with_message(..).with_details(json!(..))` (map-core §1.3). Each ported test is a `#[test] fn` named by the snake-cased `it()` text with a `// ts: <path>:<line>` comment at `57832c36e4` lines.
- `cargo fmt -p <crate>` only on crates you touched; revert any reorder of lines outside your change. `cargo clippy -p <crate> --all-targets -- -D warnings` clean before each commit.
- No push, merge or fast-forward without the user's approval for that action. `research/multi-platform-rust-core-impl` is never touched.
- Every subagent runs on the session's model. Work stops at the 5-hour or 7-day usage limit and resumes after the reset.
- Swift tests use `@_spi(Testing)`, never `@testable import`.
- Public repo: no names of other projects, people or external ids in commits, docs or tests. Upstream's own test names arrive with the merge and stay.
- Commits: conventional prefix with the crate as scope (`feat(epdf-engine): ...`), no attribution lines.
- Any new UniFFI type gets a C# bindings build before the train (a uniffi enum variant named like its field type broke run 48604626342 at release-dotnet).
- Hold all merges to `fork`, Renovate included, from the CU-C12 dispatch until the train finishes.

## Review Focus

1. Mixed engines in server order. A submission the Rust engine queues, answered by a server that also serves a TS client, settles the same way on both: same confirmed rows, same restored annotation for a refused edit, same stack position. Test added in CU-C8 step 3 (extends `packages/core-wasm/test/sync-mixed-peer.test.ts`).
2. Storage commits before the edit resolves. With storage, a `commit` that returns `stale` or `aborted`, or exceeds `storageTimeoutMs`, leaves the PDF unchanged and moves recovery to `retrying`, then `failed`; `retry()` stores the same batch without replaying the edit; a reopen restores the checkpoint before the first read. Tests added in CU-C5b (`crates/epdf-viewer-host/tests/sync_storage.rs`).
3. The `sync` option changed type. `true` is gone; `'client'`, `'server'`, `null` replace it; a call for the other order fails with `Conflict` and reason `wrong-sync-order`. One `wrong-sync-order` test per platform: CU-C4b (engine), CU-C7 (web), CU-C9, CU-C10, CU-C11.
4. Close while a send is running. The connection waits for outstanding handlers up to `SYNC_CLOSE_WAIT_MS = 10_000`, then aborts, then runs cleanup once, in both close orders. Tests in CU-C6c (`crates/epdf-kernel/tests/sync_connection.rs`) and one per native platform in CU-C9 to CU-C11.
5. Sync off stays free. The 12-14 `sync_bench` sync-off numbers do not regress; `sync-recovery-bench` runs against the Rust engine with numbers recorded. CU-C8 step 4.

---

## Pinned targets and starting points

| What | Commit |
|---|---|
| Upstream viewer `main` | `57832c36e4` (#1261) |
| Merge base (the 12-14 target) | `5c27704b47` |
| Upstream runtime pin | `4e1acb1cf`, unchanged |
| Runtime fork `research/multi-platform-rust-core` | `97f36fbb2`, already contains `4e1acb1cf`: no runtime job |
| Plugins | `b4a7ff6d73` (train run 50393513902 succeeded; its pin `ecf2bd699a` and one docs commit sit on `707d4d9c9c`) |

The range is 100 commits, 14 first-parent merges: #1243, #1241, #1244, #1234, #1245, #1237, #1250, #1251, #1253, #1254, #1257, #1258, #1255, #1261. 451 files change, 286 under `packages/`, 129 under `cloudpdf/` and `api/`. `merge-tree` finds one conflicted file, `packages/engine/services/src/worker-host/WorkerHost.ts` (CU-C1).

Next release versions (run 50393513902 published swift.20, preview.16, dotnet.10, android.13): `0.0.0-swift.21`, `rust-viewer-0.0.0-preview.17`, `0.0.0-dotnet.11`, `0.0.0-android.14`.

## Decisions

Ruled by the user on 2026-12-18:

- D-1. Server order in the Rust engine and all four wrappers.
- D-2. Offline storage: (a) a storage callback protocol in every wrapper, the Rust port of the storage binding and checkpoint writer in `epdf-viewer-host`, the storage conformance suite run on every platform against a file-backed test storage. No native adapter ships.
- D-3. The viewer-level `sync` setting with a per-document connect callback in the Swift, Kotlin and .NET viewers.
- D-4. `sync: true` breaks with no shim, called out in all four release notes.
- D-5. CU-C0 to CU-C11 stay local; the fast-forward, the push and the train dispatch wait for explicit go-ahead.

Raised by the port maps, with the recommendation each task assumes. Rule on these before the task named:

| Id | Question | Recommended | Cost of the recommendation | Needed by |
|---|---|---|---|---|
| P-1 | Where native identity comes from (storage requires `identity.userId`, native has no identity today, `F:crates/epdf-viewer-host/src/native_engine.rs:1507-1511`) | An `identity` field on `ViewerConfig`, a whole setting fixed at host creation like `scope`, copied into engine options as `kernel.rs:1889-1898` copies scope | One more config field and builder method on three platforms; per-document identity is not possible | CU-C5a |
| P-2 | `sync_draft_of` needs a draft check with no open PDF, for reconcile and checkpoint reading (map-core §2.6) | A schema-only variant of `prepare::check_draft` that skips page-box clamping, since upstream's `writableDraftOf` checks no box | A second check path to keep in step with the first | CU-C3e |
| P-3 | Waiting limits count the author context's JSON bytes; `SyncAuthorContext` has no serializer (map-core §2.3) | `SyncAuthorContext::to_value()` with the field order the TS engine builds, checked against `U:packages/engine/services` where the context is made | None beyond a test pinning the byte count (`waiting.test.ts:452`) | CU-C3d |
| P-4 | Record identity across planning passes (map-core §2.11) | Wrap inputs in `Rc` once before the pass loop, reuse them in every pass, and have `finish()` return the `Rc`s behind `waiting` and `dropped` | `SyncPlan` grows an `outcomes` field the public result does not show | CU-C3d |
| P-5 | Wire spelling of the reply envelope's `checkpoint` (map-engine §2.2) | Ordered pairs plus payload indexes as the map proposes, recorded as a kept divergence in `plugins-ts-exceptions` | One more divergence to carry | CU-C4d |
| P-6 | How a viewer connection sits in the kernel's JSON settings (map-kernel §2.3) | A handle table, as `$i18nLoader` does | A table plus a release pass per settings update | CU-C6a |
| P-7 | Upstream changed the default scope to "follow the file's permission flags"; native defaults to `["*"]` (`F:crates/epdf-engine/src/host.rs:3345`) | Follow upstream on all native platforms | A behaviour change for native apps that relied on the wildcard; release notes say it | CU-C4a |
| P-8 | Listener tests that rely on JS function identity (map-engine §5.3 item 5) | Port with `Rc::ptr_eq` on the native listener table | Native listeners must be `Rc`, not boxed closures | CU-C5a |
| P-9 | Whether the browser bridge waits for JS handler promises at close (map-kernel §6) | Yes, as upstream | One more promise path through `core-wasm` | CU-C7 |

Settled without a ruling: the fork's rehearsal open path drops `sync` (CU-C6-D2 from 12-14) and now drops `syncStorage` too (map-wrappers §7 item 7). The `core-wasm` bridge TS may change (fork-owned).

## Task order

```
CU-C0 setup → CU-C1 merge → CU-C2 measure
  → CU-C3a..f sync core → CU-C4a..d worker half → CU-C5a..c native main half
  → CU-C6c..e kernel connection (needs CU-C5a's handle members; CU-C6a, CU-C6b can start after CU-C1)
  → CU-C7 browser → CU-C8 integration
  → CU-C9 Kotlin, CU-C10 .NET, CU-C11 Swift
  → approval gate → CU-C12 release → CU-C13 cleanup
```

CU-C3 is pure logic with no PDF and no threads: the best part to port by hand. CU-C6a and CU-C6b need nothing from CU-C3 to CU-C5 and can run beside them.

| Branch | Tasks | Where |
|---|---|---|
| `research/catchup-2026-12-18-plugins` | CU-C1 to CU-C8 | container |
| `research/catchup-2026-12-18-platforms` | CU-C9, CU-C10, from CU-C8's tip | CU-C9 in the amd64 container, CU-C10 in the arm64 one; Mac for the emulator and osx RIDs |
| `research/catchup-2026-12-18-swift` | CU-C11, from CU-C10's tip | Mac |

Reports go to `docs/research/upstream-catchup-2026-12-18/reports/CU-C<n>.md`, divergences to `docs/research/upstream-catchup-2026-12-18/decisions.md`. The 12-14 scripts in `docs/research/upstream-catchup-2026-12-14/scripts/` are copied to `.../2026-12-18/scripts/` and reused.

---

### Task CU-C0: Setup (about 30 minutes)

**Files:** none in the repo.

- [ ] **Step 1: Wait for release train run 50393513902 to end**

Run: `gh run view 50393513902 -R MFB-Technologies-Inc/embed-pdf-viewer --json status,conclusion`
Expected: `"status":"completed"`. Then `git fetch fork` and record `git rev-parse fork/research/multi-platform-rust-core-impl-plugins` as the starting tip in the CU-C0 report.

- [ ] **Step 2: Check the image pins**

Run: `python3 -I .devcontainer/check-pins.py` in a throwaway container on `embedpdf-dev:latest` at the starting tip.
Expected: exit 0. Rebuild the image only if it fails.

- [ ] **Step 3: Create the container and volume, clone the starting tip into `/workspaces/wt/base`**

Confirm upstream history reaches `5c27704b47` (`git merge-base --is-ancestor 5c27704b47 57832c36e4`); if the clone is shallow, `git fetch --deepen=500 origin main`.

- [ ] **Step 4: Baseline**

```bash
# (container)
cargo test -p epdf-engine sync && cargo test -p epdf-viewer-host sync && cargo test -p epdf-kernel
```
Expected: all pass. Save the pass counts to the report as the baseline.

**Done when:** the container builds the starting tip, the baseline is recorded, and the host has at least 150 GB free.

### Task CU-C1: Merge (about 1 hour)

**Files:**
- Modify: `packages/engine/services/src/worker-host/WorkerHost.ts` (conflict, three hunks)
- Modify: `pnpm-lock.yaml` (regenerated)

- [ ] **Step 1: Run the sync script**

```bash
# (container) on research/catchup-2026-12-18-plugins from the starting tip
git branch upstream-57832c36e4 57832c36e4
scripts/sync-upstream.sh --from upstream-57832c36e4 --runtime-commit 97f36fbb2
```
Expected: stops with one conflict in `WorkerHost.ts`.

- [ ] **Step 2: Resolve `WorkerHost.ts`, keeping both sides**

| Hunk | Resolution |
|---|---|
| Fields (merged file around line 379) | Keep `rehearsal: RustSessionRehearsal \| null` and upstream's `stagedChanges` and `restoring` maps |
| `checkPasswordPermissions` (around 2623) | Plugins' rehearsal short-circuit first (`if (rehearsal?.owns(req.docId)) return wirePack(...)`), then upstream's body unchanged. Confirm upstream's body still restores `lockedSync` on unlock; if it moved into `restoring`, keep upstream's |
| Shutdown (around 2810) | Upstream's `for (const [key, session] of this.sessions) this.disposeSession(key, session);`, then `this.rehearsal?.destroy(); this.rehearsal = null;` |

- [ ] **Step 3: Drop `syncStorage` on the rehearsal open path**

In the rehearsal open (`F:packages/engine/services/src/worker-host/WorkerHost.ts:979-992` and `RustSessionRehearsal.ts:75`), drop `syncStorage` and the order string as 12-14 CU-C6-D2 dropped `sync: true`.

- [ ] **Step 4: Install and build**

```bash
# (container)
pnpm install && cargo build --workspace
```
Expected: `pnpm install` clean; `cargo build --workspace` passes (no Rust file changes in the merge). Record any failure.

- [ ] **Step 5: Run the TS rows**

```bash
# (container)
pnpm exec turbo run test --force --continue --concurrency=6 --filter='./packages/**'
pnpm --filter @embedpdf/tooling-plugin-conformance run test:harness
```
Expected: upstream's packages pass as they do upstream; the harness passes (it exercises the rehearsal path through `WorkerHost.ts`).

- [ ] **Step 6: Commit the merge**

```bash
git add packages/engine/services/src/worker-host/WorkerHost.ts pnpm-lock.yaml
git commit
```
Message: `merge: upstream 57832c36e4 (server-ordered sync, offline sync storage, viewer sync connection)`.

**Done when:** the merge commit exists, `cargo build --workspace` and the TS rows ran, and every failure is in the CU-C1 report.

### Task CU-C2: Measure (about 2 hours)

**Files:**
- Create: `docs/research/upstream-catchup-2026-12-18/reports/CU-C2.md`

- [ ] **Step 1: Regenerate engine and plugin vectors twice each; record any that differ between runs.**
- [ ] **Step 2: `cargo test --workspace --no-fail-fast`; list each failure by crate and cause.**
- [ ] **Step 3: List each new conformance case with no Rust pass:** the eight `packages/engine/core/fixtures/sync/*.json`, `runSyncStorageConformance`, and the `write-transactions` additions.
- [ ] **Step 4: Triage open fork issues #107, #108, #109, #112, #113, #119** against the upstream range (#1253 changed `apply` without `author`; the codec gained snapshots). Mark each fixed by the merge, changed, or still open, with the commit that decides it.
- [ ] **Step 5: Check that map line refs still hold.** Spot-check five `F:` refs per map against the merged tree; note drift in the report.

**Done when:** the report lists every failure and gap, and CU-C3 to CU-C11 can each be started from it.

---

## CU-C3: Sync core (about 2 days, `crates/epdf-engine/src/sync/`)

Six commits in map-core §4 order. Each leaves `cargo test -p epdf-engine` green in the container. Shared test command:

```bash
# (container)
cargo test -p epdf-engine --lib sync:: && cargo test -p epdf-engine --test 'sync_*'
```

### Task CU-C3a: Types and state renames

**Files:**
- Modify: `crates/epdf-engine/src/sync/types.rs`, `state.rs`, `rights.rs`, `ordering.rs`, `mod.rs`
- Modify (callers): `crates/epdf-engine/src/features/sync/tracker.rs`, `record_store.rs`, `client.rs`, `features/sync/tests/record_store.rs`
- Test: `crates/epdf-engine/src/sync/tests/devices.rs`, `answer.rs`, `plan.rs`, `records.rs`

**Interfaces:**
- Produces: `SYNC_ANSWER_FORMAT = "embedpdf/sync-answer"`, `SYNC_ANSWER_VERSION: u32 = 1`, `pub struct SyncSubmission { submission_id: String, change: SyncChange }`, `SyncAnswer { format, version, base, submission_id, records, none, resources: SyncResources }` (resources no longer optional), `SyncAnswerRows<'a>`, `SyncAnswer::rows()`; `SyncUnansweredWrite.submission_id`; `SyncOrdering::{Client, Server}`; `SyncDocumentView::resource_bytes_of(&self, id: &str) -> Option<u64>` defaulting to `None`; `SYNC_OUTGOING_CAPABILITIES`, `SYNC_INCOMING_CAPABILITIES`. All per map-core §2.1 to §2.3.

- [ ] **Step 1: Change the literals in the tests first** (`tests/answer.rs:36`, `tests/devices.rs:1459` build `SyncAnswer` with the envelope; `Peer` becomes `Client`). Run the shared command. Expected: compile errors naming the missing items.
- [ ] **Step 2: Add the items in `types.rs`, `state.rs`, `rights.rs` per map-core §2.1 to §2.3.** Keep `waiting_count`/`waiting_bytes` for now; CU-C3d removes them.
- [ ] **Step 3: Update `ordering.rs` and the engine callers** for `submission_id` and `Client`.
- [ ] **Step 4: Run the shared command.** Expected: PASS, same count as the CU-C0 baseline.
- [ ] **Step 5: Commit** `refactor(epdf-engine): sync answers carry their envelope and submissions their id`.

### Task CU-C3b: Record checks and answer keys

**Files:**
- Create: `crates/epdf-engine/src/sync/record_checks.rs`, `answer_keys.rs`
- Modify: `plan.rs` (remove `sync_links_of`, `problem_of`, `truthy`, `page_equals`), `answer.rs`, `local.rs`, `ordering.rs`
- Test: `src/sync/tests/answer.rs`, `gate_server.rs`

**Interfaces:**
- Produces: `pub(crate) fn sync_links_of(data: &SyncAnnotation) -> Vec<String>`; `pub(crate) fn problem_of(record: &SyncRecord, came_with_file: &dyn Fn(&str) -> bool) -> Option<SyncDropReason>`; `pub(crate) fn answer_rows_of(records, none, expected: Option<&[SyncKey]>) -> Result<IndexMap<String, Option<Rec>>, EngineError>` with the three `InvalidArg` messages of map-core §2.5; `ServerOrder::answer(key, submission_id, row: Option<Rec>) -> Answered` with `Answered::{Keeps, Original, Shows(Rec)}`; `SyncOrder::submit(key, submission_id: Option<&str>, rev, previous) -> Result<(), EngineError>`.

- [ ] **Step 1: Port the four changed `answer.test.ts` cases and the `gateServer.test.ts` change** listed in map-core §3.1 and §3.6. Run. Expected: FAIL.
- [ ] **Step 2: Move the checks into `record_checks.rs`** (map-core §2.4), a pure move plus the `came_with_file` parameter.
- [ ] **Step 3: Write `answer_keys.rs`** (map-core §2.5). One core over `&[Value]` for both lists, with a typed wrapper for `plan_sync_answer`.
- [ ] **Step 4: Rewrite `plan_sync_answer`** per map-core §2.9: rows first, then problems, then the client-order refusal `A document using client ordering cannot receive a server answer`, then the per-key loop. The file row is read only when nothing confirmed is left.
- [ ] **Step 5: Update `ordering.rs`** per map-core §2.8; `unanswered_write` at `plan.rs:1003` goes.
- [ ] **Step 6: Run the shared command.** Expected: PASS.
- [ ] **Step 7: Commit** `feat(epdf-engine): answers settle a submission's keys exactly once`.

### Task CU-C3c: Codec

**Files:**
- Modify: `crates/epdf-engine/src/sync/codec.rs`, `mod.rs` (root re-exports)
- Modify (callers): `features/sync/client.rs:294`, `:400`
- Test: `src/sync/tests/codec.rs`, `codec_round_trip.rs`, fixtures under `src/sync/tests/fixtures/codec/`
- Create: `docs/research/upstream-catchup-2026-12-18/scripts/codec-round-trip.sh` (copied from the 12-14 `cu-c5` script, extended to snapshots and answers)

**Interfaces:**
- Produces (public, root re-exported): `parse_sync_snapshot(text: &str, options: SyncTransferOptions) -> Result<SyncSnapshot, EngineError>`, `stringify_sync_snapshot(&SyncSnapshot, SyncTransferOptions) -> Result<String, EngineError>`, `split_sync_snapshot(&SyncSnapshot, SyncTransferOptions) -> Result<Vec<SyncSnapshot>, EngineError>`.
- Produces (crate): `enum SyncInputCheck { Manifest, Envelope }`, `assert_sync_input(input: &Value, resources: Option<&SyncResources>, check: SyncInputCheck)`, `assert_sync_answer(&SyncAnswer, &BundleLimits, submitted: Option<&SyncResources>)`, `assert_sync_version(payload: &str, expected: u32, received: Option<&Value>)`, `assert_sync_record_resources(data: Option<&Value>, resources: &Map<String, Value>, payload: &str, place: &str)`.

- [ ] **Step 1: Port every new and changed `codec.test.ts` case** listed in map-core §3.2. Run. Expected: FAIL.
- [ ] **Step 2: Implement the twenty codec items of map-core §2.7**, in its order. `split_sync_snapshot` follows the algorithm there exactly, including the empty-snapshot single part and the lone-oversized-row `PayloadTooLarge`. Messages verbatim; `assert_base` reports the payload it was given.
- [ ] **Step 3: Regenerate the round-trip fixtures** with the TS codec.
```bash
# (container)
bash docs/research/upstream-catchup-2026-12-18/scripts/codec-round-trip.sh write
```
Expected: `answer.json`, `answer-bare.json`, `snapshot.json` rewritten; add a `snapshot-text.json` written by `stringifySyncSnapshot`.
- [ ] **Step 4: Extend `codec_round_trip.rs`** so each fixture parses in Rust and re-stringifies byte-identical, and a Rust-written snapshot parses in TS (`codec-round-trip.sh check`).
- [ ] **Step 5: Run the shared command and `cargo test -p epdf-uniffi --test sync_codec_doubles`.** Expected: PASS.
- [ ] **Step 6: Commit** `feat(epdf-engine): versioned sync answers and snapshots as JSON, and snapshot splitting`.

### Task CU-C3d: Waiting allowance and the planner rewrite

**Files:**
- Create: `crates/epdf-engine/src/sync/waiting.rs`
- Modify: `plan.rs`, `local.rs`, `state.rs` (counters out), `rights.rs` (`SyncAuthorContext::to_value`, P-3)
- Modify (callers): `features/sync/record_store.rs` (journal `unresolved`, `waiting_usage`, `waiting_references`), `tracker.rs:546`, `:585-590` (counter save and restore go), `features/sync/tests/record_store.rs:233-275`
- Test: create `src/sync/tests/waiting.rs`; modify `plan.rs`, `local.rs`, `devices.rs:394-396`, `:687`

**Interfaces:**
- Consumes: CU-C3a state tables, CU-C3b `sync_links_of`.
- Produces: `pub(crate) struct WaitingUsage { items, manifest_bytes, resources, bundle_bytes: i64 }`; `WAITING_LIMITS` = 10_000 items, 16_777_216 manifest bytes, 2_000 resources, 52_428_800 bundle bytes; `pub(crate) struct WaitingChanges { unresolved: IndexMap<String, bool>, usage: IndexMap<String, WaitingUsage>, references: IndexMap<String, i64> }`; `pub(crate) fn account_for_waiting(state, document, plan: SyncPlan, checked: Option<&PtrSet<Rec>>, limits: Option<BundleLimits>) -> Result<(SyncPlan, Vec<Rec>), EngineError>`; `SyncPlan.capacity: Option<WaitingChanges>`, `SyncPlan.outcomes` (P-4); `MAX_PLANNING_PASSES = 8` and the `sync-too-complex` error of map-core §2.11.

- [ ] **Step 1: Port `waiting.test.ts`** (map-core §3.10, every case) into `tests/waiting.rs`, and the `plan.test.ts`/`local.test.ts` changes (§3.3, §3.4). Run. Expected: FAIL.
- [ ] **Step 2: Write `waiting.rs`** per map-core §2.12. `affected` and `resolved` grow while iterated: use `IndexSet` with an index loop, not an iterator.
- [ ] **Step 3: Rewrite `plan.rs`** per map-core §2.11: counters out of the planner, `release(deferred)` public and called per input, revert decided in `show()` and only in server order, `closure_of` iterative with children pushed reversed, the bounded pass loop with `independent_refusals`.
- [ ] **Step 4: Update `local.rs`** per map-core §2.10.
- [ ] **Step 5: Journal the three new tables in `record_store.rs`; delete the counter code in `tracker.rs`.**
- [ ] **Step 6: Run the shared command, then the gate seeds at upstream's default count.** Expected: PASS.
- [ ] **Step 7: Commit** `feat(epdf-engine): per-writer waiting limits and bounded planning passes`.

### Task CU-C3e: Draft and reconcile, with the fixture runner

**Files:**
- Create: `crates/epdf-engine/src/sync/draft.rs`, `reconcile.rs`
- Modify: `features/sync/write_plan.rs:387-419` (`draft_of_record` calls `sync_draft_of`), `features/annotation/write/prepare.rs` (the schema-only check, P-2)
- Test: create `src/sync/tests/reconcile.rs` (cases plus the fixture runner)

**Interfaces:**
- Produces: `pub(crate) fn sync_draft_of(record: &SyncRecord, parent: Option<&AnnotationRef>, check: &mut DraftCheck<'_>) -> Result<Map<String, Value>, EngineError>` (InvalidArg `sync: a deletion has no draft` for deletions); `reconcile_sync_change` and its helpers per map-core §2.15.

- [ ] **Step 1: Port `reconcile.test.ts`** (map-core §3.9) and write the fixture runner of map-core §3.12: it reads each of the eight `packages/engine/core/fixtures/sync/*.json` through `Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/engine/core/fixtures/sync")` (precedent `crates/epdf-engine/src/error.rs:338-340`) and compares JSON through `codec::json_text`. Run. Expected: FAIL.
- [ ] **Step 2: Add the schema-only draft check (P-2) and `draft.rs`** per map-core §2.6.
- [ ] **Step 3: Write `reconcile.rs`** per map-core §2.15.
- [ ] **Step 4: Run the shared command.** Expected: PASS, all eight fixtures included.
- [ ] **Step 5: Commit** `feat(epdf-engine): reconcile submissions against trusted server rows`.

### Task CU-C3f: Checkpoints

**Files:**
- Create: `crates/epdf-engine/src/sync/checkpoint.rs`, `read_checkpoint.rs`, `storage.rs` (batch and scope types only, map-core §2.16)
- Test: create `src/sync/tests/checkpoint.rs`

**Interfaces:**
- Produces: `MAX_SYNC_SUBMISSIONS = 1000`, `SYNC_CHECKPOINT_FORMAT = "embedpdf/sync-checkpoint"`, `SYNC_CHECKPOINT_VERSION = 1`; `SyncCheckpoint`, `SyncCheckpointChanges`, `SyncCheckpointHeader`, `SyncCheckpointScope`, `StoredSyncSubmission`, `SyncStorageBatch`; `stored_sync_submission_of`, `sync_checkpoint_of`, `sync_submission_bytes_of`, `plan_sync_checkpoint`, `read_sync_checkpoint` per map-core §2.13 and §2.14. These are what CU-C4d and CU-C5b consume.

- [ ] **Step 1: Port `checkpoint.test.ts`** (map-core §3.8). Run. Expected: FAIL.
- [ ] **Step 2: Implement `checkpoint.rs`, `storage.rs`, then `read_checkpoint.rs`.** Every `invalid-checkpoint` path carries `details.reason = "invalid-checkpoint"` through `assert_sync_version("checkpoint", ..)`.
- [ ] **Step 3: Run the shared command.** Expected: PASS.
- [ ] **Step 4: Commit** `feat(epdf-engine): sync checkpoints and their validation`.

**CU-C3 done when:** every case listed in map-core §3 passes in Rust, the eight fixtures pass, the round trips are byte-identical both ways, and the `compile_fail` doctests in `sync/mod.rs` still hold the `pub`/`pub(crate)` split.

---

## CU-C4: Engine worker half (about 3 days, `crates/epdf-engine`)

Steps 2 to 5 of map-engine §5.1. Shared test command:

```bash
# (container)
cargo test -p epdf-engine
```

### Task CU-C4a: Staged change results (the transactional ledger)

**Files:**
- Modify: `crates/epdf-engine/src/features/changes/transaction.rs:120-134` (today the result is written before the native commit; that is the bug upstream's `stagedChanges` fixes), `host.rs` (retry by opId answers from the staged result)
- Modify: `host.rs:3345` default scope (P-7)
- Test: `crates/epdf-engine/tests/write_transactions.rs` (create if absent)

**Interfaces:**
- Produces: a change's result and undo record are kept only after the PDF transaction commits; a retried opId with the same fingerprint answers the staged result. Upstream `KeptResult`, `stagedChanges` per map-engine §2.3.

- [ ] **Step 1: Port the new and changed `write-transactions.test.ts` cases** (map-engine §4.2). Run. Expected: FAIL on the commit-order cases.
- [ ] **Step 2: Stage the result and undo record; publish them after commit.**
- [ ] **Step 3: Apply P-7 to the native default scope and port the scope-default test.**
- [ ] **Step 4: Run.** Expected: PASS, and `cargo test -p epdf-engine --test 'sync_*'` unchanged.
- [ ] **Step 5: Commit** `fix(epdf-engine): keep a change's result and undo record only after the PDF commits`.

### Task CU-C4b: Server order in the tracker and host

**Files:**
- Create: `crates/epdf-engine/src/features/sync/submissions.rs`
- Modify: `features/sync/journal.rs` (`changes()`), `record_store.rs`, `tracker.rs`, `host.rs` (`SyncOpenRequest.order`, `sync.pending`, `sync.answer`, signature and flatten guards), `wire` message tables
- Test: create `crates/epdf-engine/tests/sync_server_worker.rs`, `sync_server.rs` (non-refusal cases); modify `sync_opt_in.rs`, `sync_keys_as_opened.rs`, `sync_opening.rs`, and every `sync_*.rs` that opens with `sync: true` (now `"client"`)

**Interfaces:**
- Consumes: CU-C3 planners and codec.
- Produces (wire): open option `sync: "client" | "server" | null`; messages `sync.pending` returning `SyncSubmission[]` in commit order, `sync.answer` returning `"settled" | "ignored"`; errors `Conflict` with reasons `wrong-sync-order`, `pending-submissions`, `mixed-base-change`, `pending-full`, `sync-disabled` (message `open with sync: 'client' or 'server' to exchange annotations`). Exact text per map-engine §2.2 and §2.3.

- [ ] **Step 1: Switch every Rust sync test's open option from `true` to `"client"`.** Run. Expected: FAIL (`true` still accepted; `"client"` refused).
- [ ] **Step 2: Parse the order in `SyncOpenRequest` and plumb it to the tracker.** Run. Expected: the existing suite passes again.
- [ ] **Step 3: Port the cases listed for `sync_server_worker.rs` and the non-refusal `sync_server.rs` cases** (map-engine §4.2), including one `wrong-sync-order` case per server-only and client-only call (Review Focus 3). Run. Expected: FAIL.
- [ ] **Step 4: Implement `submissions.rs`, the tracker's `has_pending`, `assert_no_pending`, `check_base`, `pending_submissions`, `answer`, and the host arms.** Signing and flattening refuse with `pending-submissions` while submissions wait.
- [ ] **Step 5: Run.** Expected: PASS.
- [ ] **Step 6: Commit** `feat(epdf-engine): server-ordered sync with pending submissions and answers`.

### Task CU-C4c: Refused-edit restore

**Files:**
- Create: `crates/epdf-engine/src/features/sync/original.rs`
- Modify: `features/sync/watch.rs` (`changing`), `session_view.rs` (`file_of`, `single_read`, `resource_bytes_of`), `write_plan.rs` (revert, restore before create, `retain_resources`, `retain_originals`), the annotation create/update/revert/delete call sites
- Test: create `crates/epdf-engine/tests/sync_refusal.rs`, `sync_remote_reads.rs`; finish `sync_server.rs`

**Interfaces:**
- Produces: a refused edit or deletion is restored from the original layer at its original reference and stack position (upstream `syncOriginal.ts`); a single annotation read for confirmations (upstream `RawAnnotationReader`). Per map-engine §2.3.

- [ ] **Step 1: Port `sync-refusal.test.ts`, `sync-remote-reads.test.ts` and the rest of `sync-server.test.ts`** (map-engine §4.2). Run. Expected: FAIL.
- [ ] **Step 2: Implement `original.rs` and the watch, view and write-plan changes.** A restored reply keeps its place under its parent (`0c86017335`).
- [ ] **Step 3: Run.** Expected: PASS.
- [ ] **Step 4: Commit** `feat(epdf-engine): restore refused sync edits at their original place`.

### Task CU-C4d: Checkpoints in the worker

**Files:**
- Create: `crates/epdf-engine/src/features/sync/checkpoint_writer.rs`
- Modify: `tracker.rs` (`track_checkpoints`, `checkpoint_changes`, `restore`, `place_recreated`, `storage_bound`), `host.rs` (`recovery` on open and unlock, `restoring`, `sync.restore`, `recoveryBase` in the open answer, `disposeSession`, the reply envelope's `checkpoint` field in the P-5 spelling, the `recovery-required` override)
- Test: create `crates/epdf-engine/tests/common/checkpoint_rows.rs` (port of `helpers/CheckpointRows.ts`), `sync_checkpoint.rs`, `sync_restore.rs`, `sync_reconnect.rs`; modify `sync_layer_file.rs`, `sync_after_signature.rs`

**Interfaces:**
- Consumes: CU-C3f checkpoint types.
- Produces (wire, for CU-C5b): open option `sync.recovery = { userId, scope }`; open answer `recoveryBase`; message `sync.restore` taking a checkpoint; every committed reply carries `checkpoint` changes. Per map-engine §2.2.

- [ ] **Step 1: Write `checkpoint_rows.rs`** (in-memory replay of batches: `commit(batch)`, `read(header)`).
- [ ] **Step 2: Port the worker-side cases of `sync-checkpoint`, `sync-restore`, `sync-reconnect`, `sync-layer-file`, `sync-after-signature`** (map-engine §4.2, the `E:` rows). They drive the host synchronously; no storage trait. Run. Expected: FAIL.
- [ ] **Step 3: Implement the writer, the tracker hooks and the host arms.** Record the P-5 wire spelling in `decisions.md` and `plugins-ts-exceptions`.
- [ ] **Step 4: Run.** Expected: PASS.
- [ ] **Step 5: Commit** `feat(epdf-engine): checkpoint changes on every committed sync write, and restore`.

**CU-C4 done when:** every `E:` row of map-engine §4.2 passes, Review Focus 3 has its engine test, and the 12-14 sync suites still pass.

---

## CU-C5: Native main half (about 3 days, `crates/epdf-viewer-host`)

Steps 6 and 7 of map-engine §5.1, and map-wrappers §5.1. Shared test command:

```bash
# (container)
cargo test -p epdf-viewer-host && cargo test -p epdf-kernel
```

### Task CU-C5a: Identity, order, listeners, reasons

**Files:**
- Modify: `crates/epdf-viewer-host/src/api.rs` (`ViewerConfig.identity` per P-1, `OpenDocumentOptions.sync: Option<OpenSync>` with `enum OpenSync { Inherit, Off, Client, Server }`, `annotation_name_prefix`; `:179-181` stops writing `sync: true`), `native_engine.rs` (`:475` reads the order; `:1350-1376` listener table de-duplicates by `Rc::ptr_eq`, P-8; deliver at stop and close; one shared close; `:356-359` sync-disabled text; `:1507-1511` identity), `sync.rs` (`:249-250` reasons list grows by the sixteen reasons of map-wrappers §5.1; `sync_order`, `subscribe_sync_pending`, `sync_pending`, `sync_answer`)
- Modify: `crates/epdf-kernel/src/engine.rs` (`DocumentHandle::sync_order`, `on_sync_pending`, `sync_recovery` with defaults, map-kernel §0), `guarded.rs:196-197`, `unlock_count.rs:60-61` (forward the three)
- Modify: the page-edit and signing error path through `plugin_code_of` so `pending-submissions` and `mixed-base-change` keep their reason (map-wrappers §1.5)
- Test: `crates/epdf-viewer-host/tests/sync.rs`, `src/sync.rs` tests

**Interfaces:**
- Produces (UniFFI): `enum SyncOrder { Client, Server }`, `SyncSubmission`, `SyncAnswer`, `enum SyncAnswerOutcome { Settled, Ignored }`, `trait SyncPendingListener { on_pending; on_end }`, `ViewerHost::{sync_order, sync_pending, sync_answer, subscribe_sync_pending}`, codec exports `stringify_sync_snapshot`, `parse_sync_snapshot`, `split_sync_snapshot`, `stringify_sync_answer`, `parse_sync_answer`. Exact signatures in map-wrappers §5.1.
- Produces (kernel): the three `DocumentHandle` members CU-C6 consumes.

- [ ] **Step 1: Port the `V:` listener-timing cases** (map-engine §4.2, `sync-listener-timing` NEW rows) and write tests for each new reason reaching `ViewerError`. Run. Expected: FAIL.
- [ ] **Step 2: Add identity, the order option, and the kernel trait members with forwarders.**
- [ ] **Step 3: Rework the listener table and close delivery in `native_engine.rs`.**
- [ ] **Step 4: Add the UniFFI types and calls; extend the reasons list; fix the `plugin_code_of` path.**
- [ ] **Step 5: Run the shared command, then a C# bindings build** (`cargo rustc -p epdf-viewer-host --release --locked --crate-type cdylib && bash platforms/dotnet/generate-bindings.sh`, container). Expected: PASS, bindings compile.
- [ ] **Step 6: Commit** `feat(epdf-viewer-host): sync order, server calls and native identity`.

### Task CU-C5b: Storage binding, checkpoint writer, recovery

**Files:**
- Create: `crates/epdf-viewer-host/src/sync_storage/{mod.rs, binding.rs, checkpoint_writer.rs, timeouts.rs, conformance.rs}` (map-engine §3.3, layer 1)
- Modify: `native_engine.rs` (open recovery flow inside the existing `rt::spawn` at `:512-515`; per-document gate that parks calls while a commit runs; reply timer; recovery copy through `downloadBuffer`; shutdown)
- Test: create `crates/epdf-viewer-host/tests/sync_storage.rs`, `sync_recovery.rs`, `sync_storage_conformance.rs`, and `tests/common/memory_storage.rs` (on a `CheckpointRows` port)

**Interfaces:**
- Consumes: CU-C4d wire; CU-C3f types.
- Produces: kernel-thread `trait SyncStorage { acquire(scope, signal) -> Promise<Option<Rc<dyn SyncStorageSession>>>; require_existing(); timeouts() }`, `trait SyncStorageSession { load; commit -> Promise<StorageDecision>; release() }`, `enum StorageDecision { Stored, Stale, Aborted }`; defaults `storage_timeout_ms = 30_000`, `worker_timeout_ms = 120_000`, `retry_decision_timeout_ms = 300_000`; `pub fn run_sync_storage_conformance(make: impl Fn(&str, &str) -> Rc<dyn SyncStorage>)` with upstream's two cases (map-engine §2.5).

- [ ] **Step 1: Port the `V:` rows of `sync-storage`, `sync-recovery`, `sync-capacity`, `sync-storage-conformance`** (map-engine §4.2) against `MemoryStorage`. Add the Review Focus 2 cases by name: `a stale commit leaves the document as it was and moves recovery to retrying`, `a storage timeout fails the write and retry stores the same batch`, `a reopen restores the checkpoint before the first read`, `a late commit after release is fenced`. Run. Expected: FAIL.
- [ ] **Step 2: Write `timeouts.rs` and `checkpoint_writer.rs`** (deadline races use `rt::sleep`, `crates/epdf-kernel/src/rt.rs:393`).
- [ ] **Step 3: Write `binding.rs`** (acquire, load, claim, retry decision with `rt::set_timeout`, `SyncRecovery` state machine `Opening, Active, Retrying, Failed, Reopen, Closed`).
- [ ] **Step 4: Wire the open flow and the per-document gate into `native_engine.rs`.**
- [ ] **Step 5: Write `conformance.rs` and run it over `MemoryStorage` and a file-backed test storage.**
- [ ] **Step 6: Run the shared command.** Expected: PASS.
- [ ] **Step 7: Commit** `feat(epdf-viewer-host): offline sync storage, checkpoints and recovery`.

### Task CU-C5c: Storage and recovery over UniFFI

**Files:**
- Create: `crates/epdf-viewer-host/src/sync_storage/foreign.rs` (map-engine §3.3 layer 2; map-wrappers §5.1 records)
- Modify: `sync.rs` (`sync_recovery`, `sync_recovery_retry`, `sync_recovery_download_copy`, `subscribe_sync_failures`), `api.rs` (storage handle on open), `host_table.rs` (a `STORAGES` table keyed `{"$storage": n}`)
- Test: `crates/epdf-viewer-host/tests/sync_storage_foreign.rs` (a Rust impl of the foreign traits answering from another thread)

**Interfaces:**
- Produces (UniFFI, consumed by CU-C9 to CU-C11): foreign traits `SyncStorage { acquire(scope, completion) -> Arc<dyn SyncStorageCancellation> }`, `SyncStorageSession { load; commit; release }`, `SyncStorageCancellation { cancel }`; completion objects over `ForeignSettle` (`crates/epdf-ffi/src/foreign.rs:17-44`); records `SyncCheckpointScope`, `SyncStorageOptions`, `SyncCheckpointEntry`, `StoredSyncSubmission`, `SyncCheckpointChanges`, `SyncCheckpoint`, `SyncStorageBatch`, `enum SyncCommitOutcome`, `SyncRecoveryStatus`, `enum SyncRecoveryState`, `enum SyncFailureOutcome`, `trait SyncFailureListener`. Ordered maps cross as `Vec` entries; rows cross as JSON text. Exact shapes in map-wrappers §5.1.

- [ ] **Step 1: Write the foreign-thread test**, including a completion dropped unanswered (rejects) and a cancel racing an answer (first wins). Run. Expected: FAIL.
- [ ] **Step 2: Implement the adapter on the `NativeFetch` model** (`crates/epdf-viewer-host/src/fetch.rs:72-97`).
- [ ] **Step 3: Run the shared command and the C# bindings build.** Expected: PASS. Check no UniFFI enum variant is named like its field type.
- [ ] **Step 4: Commit** `feat(epdf-viewer-host): sync storage and recovery for host apps`.

**CU-C5 done when:** every `V:` row of map-engine §4.2 passes, Review Focus 2 has its four tests, and the C# bindings build.

---

## CU-C6: Kernel (about 2 days, `crates/epdf-kernel`)

Map-kernel §6 order. CU-C6a and CU-C6b can start after CU-C1; CU-C6c needs CU-C5a's handle members (or stubs). Shared test command:

```bash
# (container)
cargo test -p epdf-kernel
```

### Task CU-C6a: Settings

**Files:**
- Modify: `crates/epdf-kernel/src/kernel.rs:2283-2295` (defaults gain `"sync": null`, `"annotationNamePrefix": null`; `whole` gains `"sync"`), `:1889-1898` (engine options take `annotationNamePrefix` and a plain-order `sync`), `:90-111` (`OpenOptions.sync`), the handle table (P-6)
- Test: create `crates/epdf-kernel/tests/viewer_sync_settings.rs` (the order-and-prefix cases at `viewer-sync-settings.test.ts:47, :57, :66, :197, :368, :377, :389`)

- [ ] **Step 1: Port those seven cases.** Run. Expected: FAIL.
- [ ] **Step 2: Implement per map-kernel §2.3 and §2.7.**
- [ ] **Step 3: Run.** Expected: PASS.
- [ ] **Step 4: Commit** `feat(epdf-kernel): sync and annotation name prefix as viewer settings`.

### Task CU-C6b: Change phases, flush counter, settle finish

**Files:**
- Modify: `crates/epdf-kernel/src/changes.rs` (queue phases, `stop_input`, `finish`), `plugin.rs` (running-flush counter), `settle.rs` (`finish` argument)
- Test: unit tests in `changes.rs` and `settle.rs` per map-kernel §2.4 to §2.6

- [ ] **Step 1: Write the phase-rule tests.** Run. Expected: FAIL.
- [ ] **Step 2: Implement.**
- [ ] **Step 3: Run.** Expected: PASS.
- [ ] **Step 4: Commit** `feat(epdf-kernel): finish queued changes before a synced document closes`.

### Task CU-C6c: The sync connection

**Files:**
- Create: `crates/epdf-kernel/src/sync_connection.rs` (map-kernel §2.1)
- Modify: `kernel.rs` (`Session` fields, `SYNC_CLOSE_WAIT_MS = 10_000`, `close_wait_of`, `finish_edits`, `close_session` at `:706` split into a shared closing promise plus `dispose_session`, the connect block in `bring_up` at `:1605`, the four new checkpoints, `destroy`'s finish pass, `sync_of`, `sync_at_open`)
- Test: create `crates/epdf-kernel/tests/sync_connection.rs` (every case of map-kernel §3.1, modelled on `tests/while_open.rs`); finish `viewer_sync_settings.rs` (§3.2)

**Interfaces:**
- Consumes: CU-C5a `DocumentHandle::{sync_order, on_sync_pending, sync_recovery}`.
- Produces: `enum ViewerSync { None, Client, Server, ClientConnection(ClientSyncConnection), ServerConnection(ServerSyncConnection) }`, `client_sync(connect)`, `server_sync(connect)`, `SyncDocument { id, signal, sync }`, `SyncConnect = Rc<dyn Fn(SyncDocument) -> Promise<Option<SyncCleanup>>>`; the error `initial sync of "<id>" failed` and the five report messages verbatim (map-kernel §2.1, §2.2).

- [ ] **Step 1: Port every §3.1 and remaining §3.2 case**, with the exact expected log orders from the map, both close orders included (Review Focus 4). Run. Expected: FAIL.
- [ ] **Step 2: Write `sync_connection.rs`.**
- [ ] **Step 3: Rework open and close in `kernel.rs`.**
- [ ] **Step 4: Run.** Expected: PASS.
- [ ] **Step 5: Commit** `feat(epdf-kernel): connect annotation sync as documents open and close`.

### Task CU-C6d: Kernel vectors

- [ ] **Step 1: Regenerate the kernel vectors** (a close now resolves two turns later; `getSettings()` has two more keys) per map-kernel §3.4.
- [ ] **Step 2: Make the Rust replay match. Run `cargo test -p epdf-kernel` and the vector check.** Expected: PASS.
- [ ] **Step 3: Commit** `test(epdf-kernel): vectors for the sync connection`.

### Task CU-C6e: Viewer-level sync in viewer-host

**Files:**
- Modify: `crates/epdf-viewer-host/src/api.rs` (`ViewerConfig.sync: Option<ViewerSyncConfig>`, `annotation_name_prefix`), `session.rs:214` (settings reach the kernel), new `sync_connector.rs` (foreign `SyncConnector { connect; end }` with completion and signal objects, on the `DocumentFetcher` model)
- Test: `crates/epdf-viewer-host/tests/sync_connector.rs` (connect before plugins; a failing connect fails the open; close mid-send waits, then aborts, then `end` once)

**Interfaces:**
- Produces (UniFFI, consumed by CU-C9 to CU-C11): `ViewerSyncConfig { order: SyncOrder, connector: Option<Arc<dyn SyncConnector>> }`, `trait SyncConnector { connect(document_id, completion, signal); end(document_id, completion) }`. Map-wrappers §5.1 last block; map-kernel §4.

- [ ] **Step 1: Write the connector tests.** Run. Expected: FAIL.
- [ ] **Step 2: Carry settings from `ViewerConfig` into the kernel; add the connector.**
- [ ] **Step 3: Run the shared command and the C# bindings build.** Expected: PASS.
- [ ] **Step 4: Commit** `feat(epdf-viewer-host): viewer-level sync with a per-document connector`.

**CU-C6 done when:** every case in map-kernel §3 that is not marked TS-only passes, vectors match, and the connector tests pass.

---

### Task CU-C7: Browser bridge (about 1 day)

**Files:**
- Modify: `crates/epdf-web/src/exports.rs` (`sync_on_pending` beside `sync_on_change` at `:789-824`, `sync_order`, recovery reads and `onFailure`), `packages/core-wasm/src/sync.ts`, `engine-bridge.ts` (`onSyncPending`; `syncStorage` crosses as one `{"$host": n}` handle through `decodeText` at `:806-808`; `doc.sync.recovery` as getter reads plus calls; the viewer `connect` held in JS and waited for at close, P-9), the inline-prop `$fn` fix of map-kernel §5 (a new `sync` prop object per render must not change the setting)
- Test: create `packages/core-wasm/test/document-sync-server.test.ts`; modify `document-sync.test.ts` (the new `sync-disabled` message)

- [ ] **Step 1: Write the vitest cases:** `sync: 'server'` through `documents.open`; `pending()` and `answer()`; `onPending`; `wrong-sync-order`; `sync-disabled` with `open with sync: 'client' or 'server' to exchange annotations`; one restore across a kernel restart with an in-memory storage; a React `<Viewer sync={...}>` re-render that keeps one connection. Run (container: `pnpm --filter @embedpdf/core-wasm build:wasm && cd packages/core-wasm && npx vitest run`). Expected: FAIL.
- [ ] **Step 2: Implement the exports and bridge members.**
- [ ] **Step 3: Run vitest, `npx vitest run -c vitest.gc.config.ts`, `pnpm run typecheck`, and `CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER=wasm-bindgen-test-runner cargo test -p epdf-web --target wasm32-unknown-unknown --test '*'`.** Expected: PASS.
- [ ] **Step 4: Commit** `feat(epdf-web): server-ordered sync, storage and viewer connections in the browser`.

**Done when:** the vitest cases pass and the GC suite shows no leak from the new handles.

### Task CU-C8: Integration (about 1 day)

- [ ] **Step 1: Run the 12-14 integration rows** against the starting tip: `cargo test --workspace`, engine `:check`, `vectors:check`, `coverage:check`, `test:harness`, `typecheck`, `packages/**` tests, `core-wasm` vitest and `test:gc`, `epdf-web`, `epdf-node`. Expected: nothing worse than the start.
- [ ] **Step 2: Build `packages/rust-viewer-bundle` and drive `rust-kernel-eval` in headless Chromium in the container:** open with `serverSync()` against a stub server in the page, edit, see `pending()` hold it, answer it, refuse one and watch the annotation return; open with IndexedDB storage, reload mid-edit, see the checkpoint restore. Extend the copied `scripts/cu-c8/two-tab/two-tab.sh`.
- [ ] **Step 3: Extend `packages/core-wasm/test/sync-mixed-peer.test.ts` to server order** (Review Focus 1): a TS engine and the Rust engine (`EPDF_NODE_ADDON` set) each submit, one stub server answers both, and their snapshots end equal, refused edit included.
- [ ] **Step 4: Run `sync_bench` and upstream's `sync-recovery-bench` against both engines;** record the numbers in the CU-C8 report (Review Focus 5).
- [ ] **Step 5: List every new divergence first in `decisions.md`.**

**Done when:** steps 1 to 4 pass or are recorded, and the mixed-peer test passes.

---

### Task CU-C9: Kotlin (about 1.5 days, amd64 container `embed-pdf-catchup1218-android`; emulator on the Mac)

**Files:** per map-wrappers §5.3: `platforms/android/embedpdf/embedpdf/src/main/kotlin/com/embedpdf/Sync.kt` (sealed `DocumentSync` with `Disabled`, `Client`, `Server`; `pending()`, `answer()`, `pendingFlow`; `SyncRecovery`; a `SyncStorage` interface with `suspend` adapters over the foreign traits, the first suspend adapter in the module), `ViewerConfigBuilder` (`identity`, `sync`, `annotationNamePrefix`), `api/embedpdf.api` (via `apiDump`).
**Test:** `src/test/kotlin/com/embedpdf/SyncTest.kt`, `SyncStorageTest.kt`, `ViewerConfigBuilderTest.kt`.

- [ ] **Step 1: Write tests:** `wrong-sync-order`; a submission answered `Settled` and one refused (the annotation returns); a storage commit that fails, then `retry()` succeeds; the storage conformance cases over a file-backed test storage; closing mid-send. Run `./gradlew --no-daemon :embedpdf:testDebugUnitTest --tests 'com.embedpdf.Sync*'`. Expected: FAIL.
- [ ] **Step 2: Implement the surface.**
- [ ] **Step 3: Run the full Kotlin row** (`scripts/cu-c8/kotlin.sh`: unit tests, `apiDump`/`apiCheck`, `test-command-context.sh`, `build-aar.sh` with 16 KB checks), then the emulator smoke on the Mac. Expected: PASS.
- [ ] **Step 4: Commit** `feat(android): server-ordered sync, offline storage and viewer sync`.

### Task CU-C10: .NET (about 1.5 days, container; osx RIDs on the Mac)

**Files:** per map-wrappers §5.4: `platforms/dotnet/EmbedPDF.Viewer/Sync.cs` (an abstract `DocumentSync` record with three sealed subtypes; `Task`-returning server calls; `ISyncStorage` with an adapter on the `FetcherAdapter` model, `DocumentFetch.cs:105-175`), `ViewerConfigBuilder.cs`, `PublicAPI.Unshipped.txt`.
**Test:** `platforms/dotnet/EmbedPDF.Viewer.Tests/SyncTests.cs`, `SyncStorageTests.cs`, `ViewerConfigBuilderTests.cs`.

- [ ] **Step 1: Write the same five tests as CU-C9.** Run `dotnet test ... -f net10.0 --filter FullyQualifiedName~Sync` and `-f net11.0`. Expected: FAIL.
- [ ] **Step 2: Implement.**
- [ ] **Step 3: Run the full .NET row** (`scripts/cu-c8/dotnet.sh`: `EmbedPDF.Tests`, parity self-test, packaging tests, `EmbedPDF.Models.Tests`, `check-api-coverage.py --platform csharp`, `check-dotnet-engine.sh`, `pack.sh`, `validate.sh` for `linux-arm64` and `linux-x64`), then `validate.sh` for `osx-arm64` and `osx-x64` on the Mac; `win-x64` reported as not run. Expected: PASS.
- [ ] **Step 4: Commit** `feat(dotnet): server-ordered sync, offline storage and viewer sync`.

### Task CU-C11: Swift (about 2 days, Mac)

**Files:** per map-wrappers §5.5: `platforms/apple/EmbedPDF/Sources/EmbedPDF/Sync.swift` (an enum `DocumentSync` with `disabled`, `client`, `server` cases; `async throws(PDFError)` server calls; a `Sendable` `SyncStorage` protocol with `async` methods and an adapter on the `ClosureDocumentVerb` model, `Plugins/Actions.swift:303-321`), `PDFViewer` configuration (`identity`, `sync`, `annotationNamePrefix`).
**Test:** `platforms/apple/EmbedPDF/Tests/EmbedPDFTests/SyncTests.swift`, `SyncStorageTests.swift`, `ViewerConfigBuilderTests.swift` (`@_spi(Testing)`).

- [ ] **Step 1: Build the slices and package locally** (`scripts/cu-c9/framework.sh`; `EMBEDPDF_PREBUILT_ENGINE=local`, `EMBEDPDF_NM` set; PDFium slices from the release-fork-slices artifacts, since the runtime did not move).
- [ ] **Step 2: Write the same five tests as CU-C9.** Run `EMBEDPDF_PREBUILT_ENGINE=local swift test --filter Sync`. Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run `python3 -I platforms/apple/check-swift-api-coverage.py`, `platforms/apple/docs.sh` strict, and the Swift tests on the iOS simulator, macOS arm64 and x86_64** (`scripts/cu-c9/swift-tests.sh`). Expected: no new coverage gap; the three runs no worse than the start.
- [ ] **Step 5: Commit** `feat(apple): server-ordered sync, offline storage and viewer sync`.

---

### Approval gate

- [ ] Fill the ledger. Run a whole-branch review that reads CU-C3 to CU-C6 against the TS source file by file (the 11-30 and 12-14 reviews both found real port bugs this way).
- [ ] Ask the user to approve fast-forwarding plugins to `research/catchup-2026-12-18-swift` and pushing it to `fork`.

### Task CU-C12: Push and release (on go-ahead only)

- [ ] Push plugins to `fork`.
- [ ] Release notes in `docs/releases/` for the four versions, each calling out D-4's `sync: true` break and P-7's scope default; the per-release section in `docs/releases/dotnet-engine.md`; bump `packages/rust-viewer-bundle/package.json`.
- [ ] Re-pin .NET and Android until `check-dotnet-engine.sh` and `check-android-engine.sh` exit 0.
- [ ] Tell the user to hold all merges; check the fork tip; dispatch `release-train.yml` with `dry_run=false`; review at the `approve` gate; dispatch `pages.yml` by hand after the train.

### Task CU-C13: Cleanup (about 30 minutes)

- [ ] Remove `embed-pdf-catchup1218`, its volumes and worktrees, the host worktrees (this plan's `.claude/worktrees/catchup-1218-plan` included), the bundles, the `research/catchup-2026-12-18-*` branches once merged, and untagged `embedpdf-dev` images no container uses.

**Done when:** nothing named `1218` is left in `git worktree list`, `git branch` or `docker ps -a`.

## Estimate

CU-C0 to CU-C2 most of a day, CU-C3 2 days, CU-C4 3 days, CU-C5 3 days, CU-C6 2 days, CU-C7 and CU-C8 2 days, the native platforms (CU-C9 to CU-C11) 5 days, CU-C12 and CU-C13 half a day: about 18 days. That is four more than the first estimate, for native identity (P-1), the listener rework and the viewer-host connector, none of which the first estimate counted. The risks are the storage callbacks crossing threads on three platforms, where a deadline that fires while a callback still runs is the case most likely to leak a reservation (each platform has a fenced-late-call test), and reconciliation, where a restore placed one stack position off shows up only with replies under the refused annotation.
