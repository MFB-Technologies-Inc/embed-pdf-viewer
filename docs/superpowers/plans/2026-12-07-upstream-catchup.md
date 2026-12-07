# Upstream catch-up, 2026-12-07 (plan)

> For agentic workers: use superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans. Read `docs/conventions/agent-workflow.md` first. Each job below is a
> task; its "Done when" line is the gate a reviewer checks.

This plan brings `research/multi-platform-rust-core-impl-plugins` ("plugins") from `30d1e2535` up
to upstream `main` at `00d5eaf190`. It is smaller than the 2026-12-01 run
(`2026-12-01-upstream-catchup.md`): seven feature PRs, almost all of them signing, plus a release
PR, a website PR and a PDFium sync in the runtime. No runtime export is added or removed.

Upstream stays canonical: the Rust port, the conformance tooling and `platforms/` follow it, and
`packages/**` keeps upstream's behaviour except for the approved exceptions in the
`plugins-ts-exceptions` record.

## Global Constraints

- Every rule in `docs/conventions/agent-workflow.md` holds: Node, Rust, Kotlin and .NET in the dev
  container, Swift and Xcode on the Mac, no Node on the Mac, `packages/**` behaviour untouched, no
  push, merge or fast-forward without the user's approval for that action, impl never touched.
- Every subagent runs on the session's model. Work stops at the 5-hour or 7-day usage limit and
  resumes after the reset.
- Hold all merges to `fork`, Renovate included, from the CU-C9 dispatch until the release train
  finishes.
- The repository is public: no names of other projects, people or external ids in commits, docs
  or tests.

## Review Focus

1. Signing digests are no longer reproducible (#1212): every Rust vector, snapshot or test that
   compares a signed file's bytes or a candidate's digest across runs must compare what upstream
   compares, not stop passing at random.
2. A `contentsSizeBytes` outside 256 to 4 MiB, or one a raw key's signature can't fit, is refused
   before the key signs, with upstream's error, on every surface that takes it.
3. A signature validation that settles after its document closed publishes nothing and throws
   nothing (#1211), in the plugin crate and in all four hosts that drive it (browser, Swift, Kotlin, .NET).
4. The wasm payload with no `globalThis.crypto` fails the save with an error and keeps the module
   alive (runtime#140); it must not abort.
5. A trust path that reaches an anchor through a cross-signed copy of it is trusted (#1209), and
   one through an expired cross-signed copy is judged as upstream judges it.

## Pinned targets

| What | Commit |
|---|---|
| Upstream viewer `embedpdf/embed-pdf-viewer` `main` | `00d5eaf190` (PR #1220, website, 2026-12-07) |
| Upstream runtime `embedpdf/runtime`, pinned by that `main` | `d70edea37` (runtime#142), was `42f70f654` |

The merge base is `7b7201308`, the 2026-12-01 target. The range is 25 commits (9 first-parent
merges: #1204, #1210, #1209, #1211, #1207, #1208, #1212, #1206, #1220), 262 files, 156 of them
under `packages/`. The runtime range `42f70f654..d70edea37` is 21 commits, 35 files: runtime#140
(secure random `/ID`), runtime#141 (PDFium sync S21 to `2f366eae34`, with a V8, brotli, zlib and
Catapult roll), runtime#142 (GNU dialects in the musl builds).

## Starting points

| Branch | Commit | Runtime pin |
|---|---|---|
| plugins (local, same as `fork`) | `30d1e2535` (Renovate #84 to #86 on top of the 12-01 release `051d6da4c`) | `b1b66a3f9` |
| runtime fork `research/multi-platform-rust-core` (`fork/` in `~/repos/embed-pdf-runtime`) | `b1b66a3f9` | |

No other catch-up is in flight: no `catchup` container, worktree or branch exists apart from this
plan's. The host checkout's `runtime-src` is checked out at `571ae44f4`, behind the committed pin
`b1b66a3f9`; it is clean, so `git submodule update packages/engine/runtime/runtime-src` fixes it.

Unreleased work already on plugins: `docs/releases/0.0.0-android.9.md` exists (the #80 Kotlin
cancel fix). CU-C9 adds to it rather than starting a new file.

## What the probes found

`git -c core.commitGraph=false merge-tree --write-tree` of `30d1e2535` with `00d5eaf190`: one
conflict, the `runtime-src` pointer, which `sync-upstream.sh` resolves by design. Nothing else
conflicts, `pnpm-lock.yaml` included.

`git merge-tree --write-tree` of `b1b66a3f9` with `d70edea37` in the runtime fork: clean (tree
`61dfe800f`). The textual merge hides two build risks. S21 moves brotli's headers under `src/`
and changes `patches/embedpdf-runtime/mac/build.patch` and `musl/build.patch`, which the fork's
Apple and Android builds also apply. And runtime#140 replaces `getentropy()` with an `EM_JS`
function, `EPDF_FillFromHostCrypto`, in `core/fxcrt/epdf_secure_random.cpp`; the fork's own edit
to that file (Android uses `arc4random_buf`) merges beside it. The Rust wasm payload links PDFium
through `emcc` (`scripts/publish-engine-payload.mjs:933-934`), so the `EM_JS` body must survive
that link.

`public/` changes in one place: `epdf_signature.h`, the comment on
`EPDFSig_SaveCandidateToOwnedBuffer`. Every candidate's trailer now gets 16 secure random bytes as
the second half of `/ID`, encrypted files included, and the save fails if the random source
fails. Nothing is added, removed or renamed.

## What upstream brought

| PR | What | Rust side |
|---|---|---|
| #1212, runtime#140 | A candidate's digest tells nothing about the document: random second half of `/ID`, two prepares give two digests. `runSignatureConformance` gains `runCandidateDigestTests` and an `encrypted` fixture (`encrypted_hello_world_r3.pdf`). No Web Crypto in wasm fails the save instead of aborting. | `pdfium` save path (nothing to call, only behaviour), `epdf-engine` signature vectors and tests (`crates/epdf-engine/tests/signature_sign.rs`), the wasm payload |
| #1208 | The signature's room worked out from the key (new `core/signature/src/room.ts`, 150 lines; `reserveAdvice` moves there from `gate.ts`); a CMS signer service declares `maxCmsBytes`; `cms/build.ts`, `sign.ts`, `signers/remote.ts`, `signers/timestamp-http.ts`. | `signature-core`: new `room.rs`, `gate.rs:165-175`, `sign.rs`, `cms.rs`, `signers.rs`, `timestamp_http.rs` |
| #1207 | `contentsSizeBytes` on `SignFieldInput`, `SignatureFinishOptions` and `PrepareSignatureInput` of the signature plugin. | plugin `signature` contract and write path; all four wrappers (D-1) |
| #1211 | `PluginContext.isOpen()` and `whileOpen(task)`, `SessionRef.phase` with `'closing'`; `cancellable.ts` reworked; signature validation publishes nothing once the document closed. | `epdf-kernel` (`cancellable.rs`, the plugin context, `kernel.rs`); plugin `signature` `read/judging.rs`, `read/signatures.rs`, `sync/validation.rs` |
| #1209 | Trust a path through an anchor when a cross-signed copy of it is offered. | `signature-core` `trust.rs` |
| #1204 | Hover ends when the pointer leaves the surface; a `PageView` press stays with its own pointer. Code in `framework/web`; `plugin/interaction` gets a contract comment only. | none in `interaction`; the browser Rust viewer gets it by merge, proved by a test (D-2) |
| #1210, #1206, #1220 | Cloud test versions, the release (version bumps, changelogs), the website header. | none |

`framework/web`, `cloudpdf/**`, `api/`, the website and docs arrive by the merge alone, as in the
12-01 run.

## Decisions (ruled by the user, 2026-12-07)

D-1. The signature's room in every wrapper. Expose `contentsSizeBytes` on sign, finish and
prepare, and `maxCmsBytes` on a CMS signer service, in `epdf-web` (browser), Swift, Kotlin and
.NET. All four sign today: Kotlin's `SignatureCapability` has `sign`, `finish` and `canFinish`,
and .NET's `Signature.cs` has `SignAsync`, `FinishAsync` and `PrepareSignatureAsync`
(`platforms/dotnet/EmbedPDF.Viewer/Plugins/Signature.cs:159, :186, :197`). The 2026-11-18
rulings CU-C8a-D6 and CU-C8c-D2 that kept signing off those two were superseded when the 12-01
run gave `finish()` to all four platforms. Cost: about half a day per wrapper, in CU-C7 and
CU-C8. Without it, a key whose signature outgrows the default room fails after it signed, with no
way to ask for more.

D-2. Parity with #1204 in the browser Rust viewer, added if missing. Checked while writing
this plan: `packages/rust-viewer-bundle` redirects only `@embedpdf/core` and
`@embedpdf/plugin-*` to the Rust kernel (`packages/rust-viewer-bundle/vite.config.ts:36`), so its
pointer sources are upstream's own `attachPagePointer` and `createStageSurface` from
`@embedpdf/web`, reached through `@embedpdf/react` (`packages/framework/react/src/interaction.tsx:49`,
`packages/framework/react/src/stage.tsx:36`). The merge brings #1204's source changes with no
port. The Rust hub already takes what they now send: `PointerSample.page` is optional, `Cancel` is
a phase, and a move with no page reaches every handler's `on_hover`, as in TS
(`crates/plugins/interaction/src/controller.rs:623-653, :776-779` against
`packages/plugin/interaction/src/controller.ts:285, :357-358`). What isn't proved is that the Rust
annotation, stamp and link handlers clear their hover state on that move as the TS ones do, so
CU-C6 adds a `core-wasm` test that drives both sources against the Rust plugins and ports any
handler that doesn't. The native viewers need nothing: Swift (`StageReaderView.swift:165`) and
Android (`StageReader.kt:436`) send moves only during a drag, .NET ships no view, so none has a
hover to end. Native hover itself (macOS mouse, iPad pointer, Android mouse) was missing before
#1204 and stays out of scope.

D-3. Releases and pushes. As in every run: CU-C0 to CU-C8 stay local. The runtime fork push, the
plugins fast-forward, the push to `fork` and the `release-train.yml` dispatch wait for the user's
explicit go-ahead.

## Jobs

Node, Rust, Kotlin and .NET jobs run in a fresh dev container `embed-pdf-catchup1207` (volume
`embedpdf-catchup1207`) on the latest `embedpdf-dev` image, one worktree per job under
`/workspaces/wt/<job>`, heavy builds through `heavy-build.sh`. Container branches come to the host
as git bundles. Swift runs in a host worktree under `.claude/worktrees/`. Reports go to
`docs/research/upstream-catchup-2026-12-07/reports/CU-C<n>.md`, decisions to `decisions.md`, and
the 12-01 `scripts/` (`docs/research/upstream-catchup-2026-12-01/scripts/`) are copied and reused.

| Branch | Jobs | Where |
|---|---|---|
| `catchup/2026-12-07-runtime` (runtime repo) | CU-C1 | container, Mac for the Apple slice |
| `research/catchup-2026-12-07-plugins` | CU-C2 to CU-C6 | container |
| `research/catchup-2026-12-07-platforms` | CU-C7, from CU-C6's tip | container, Mac where noted |
| `research/catchup-2026-12-07-swift` | CU-C8, from CU-C7's tip | Mac |

CU-C0, setup (about 30 minutes). `python3 .devcontainer/check-pins.py` in a container on
`embedpdf-dev:latest` against `30d1e2535`; rebuild only if it fails. Create the container and
volume. Confirm the clone has upstream history back to `7b7201308` (the host clone is shallow:
`git fetch --deepen=500 origin main`). Bring the host `runtime-src` checkout to `b1b66a3f9`. Done
when the container builds `30d1e2535` and the host has 150 GB free.

CU-C1, runtime (about 2 hours). Merge `d70edea37` into `b1b66a3f9` on
`catchup/2026-12-07-runtime`. Diff the export list with `lib-exports.sh`: expect no change. Take
linux-arm64 PDFium from upstream's `runtime-d70edea37...` release and build `wasm32-eh`. Because
S21 moved brotli's headers and changed the mac and musl patches, also build one Apple slice
(`ios-arm64`, Mac) and `android-arm64` as a smoke test, not for release. Run upstream's
`packages/engine/runtime/test/wasm-no-web-crypto.test.mjs` against the `wasm32-eh` build. Done
when the export diff is empty, all four libraries build, both linux and wasm load in `pdfium-sys`
tests, and the no-crypto test passes.

CU-C2, merge (about 1 hour). On `research/catchup-2026-12-07-plugins` from `30d1e2535`, run
`scripts/sync-upstream.sh --from <local branch at 00d5eaf190> --runtime-commit <CU-C1 merge>`,
then `pnpm install`. Done when `cargo build --workspace`, the TS package tests and the engine
`:check` scripts run, failures recorded.

CU-C3, measurement (about 2 hours). Regenerate engine and plugin vectors twice each. The signature
vectors will differ between runs because of #1212; record which fields differ and confirm they are
only the `/ID` second half and what hashes over it. Check H3's guards are still in `edit.ts` and
`edit-commit.ts`. Done when the report lists
every failing `cargo test` by crate and cause, each new signature conformance case
(`runCandidateDigestTests`, room sizing, cross-signed anchor, validation on close) without a Rust
pass, and the new API each wrapper must expose. That list is the work order.

CU-C4, signing engine and core (about 1.5 days). #1212's engine half: Rust signature vectors and
`signature_sign.rs` compare what upstream's `runCandidateDigestTests` compares (two prepares, two
digests; the encrypted fixture keeps the first half of `/ID`), and the vector generator is
deterministic again. #1208 and #1209 in `signature-core`: `room.rs` ported from `room.ts` with
`reserveAdvice` moved out of `gate.rs`, `maxCmsBytes` on the remote and timestamp signers, the
cross-signed anchor path in `trust.rs`, and their `room.test.ts` and `trust.test.ts` cases as Rust
tests. Done when the signature vectors pass in Rust, regenerate identically twice, and the 12-01
signing-flow vectors still pass. This is the run's main risk: a vector check that hashes signed
output will fail one run in two if any comparison was missed.

CU-C5, kernel close (about 1 day, same branch after CU-C4). #1211 in `epdf-kernel`: the session
phase with `closing`, `is_open()` and `while_open(task)` on the plugin context, the
`cancellable.rs` rework, then the signature plugin's validation and judging using them. Port
`cancellable.test.ts`, `plugin-context.test.ts` and `validation.test.ts`'s new cases. Done when
those pass in Rust, the plugin vectors pass, and a validation settling after close publishes
nothing in the harness.

CU-C6, plugin integration (about 1 day). #1207's `contentsSizeBytes` through the signature plugin
contract and write path. Then the 12-01 CU-C6 rows (`cargo test --workspace`, engine `:check`,
`vectors:check`, `coverage:check`, `test:harness`, `typecheck`, `packages/**` tests, `core-wasm`
vitest and `test:gc`, `epdf-web`, `epdf-node`) against `30d1e2535`. Build
`packages/rust-viewer-bundle` and drive `rust-kernel-eval` in a browser: sign a field twice and
see two digests, sign with a `contentsSizeBytes` of 32768 and see the file grow by twice that,
close a document while its signatures validate and see no error, arm a stamp, hover an annotation
and move fast off the viewer and see the ghost and the hover end. D-2's test, in `core-wasm`
vitest, runs upstream's `packages/framework/web/test/pointer-sources.test.ts` table against the
Rust interaction plugin instead of a fake hub: a leave with no press clears `onHoverChanged` and the
stamp ghost, a press that ends outside clears them after its up, a touch leave sends nothing, a
second finger cancels a finger's press. Any Rust handler that keeps hover state through a
page-less move is fixed to match its TS handler. Done when nothing is worse than the start, the checks pass or each failure is
listed, and every new divergence is listed first in `decisions.md`.

CU-C7, browser, Kotlin and .NET (about 1.5 days). D-1's `contentsSizeBytes` and `maxCmsBytes`
through `epdf-web`, `epdf-uniffi` (Kotlin `SignatureSignInput`, the finish options, the prepare
input and the CMS signer service) and `epdf-capi` (.NET `SignatureSignInput`,
`SignatureFinishOptions`, `SignaturePrepareInput`, `ISignatureSigner`), each with a test that a
32768 room reaches the file and an out-of-range one is refused before the signer is called.
Container: `epdf-web` tests, AAR build and 16 KB checks,
Kotlin `test-command-context.sh`, `dotnet test`, parity, `pack.sh`, `check-dotnet-engine.sh`,
`validate.sh` for `linux-arm64` and `linux-x64`. Mac: Android emulator smoke test, `validate.sh`
for `osx-arm64` and `osx-x64`; `win-x64` reported as not run. Done when each new call on the
three platforms has a test and results are no worse than `30d1e2535`.

CU-C8, Swift (about 1 day, Mac). Build the iOS and macOS fork slices for CU-C1's merge, package
locally (`EMBEDPDF_PREBUILT_ENGINE=local`, `EMBEDPDF_NM` set), expose D-1's room options in
`platforms/apple/EmbedPDF` with the same two tests as CU-C7, run
`check-swift-api-coverage.py`, then the Swift tests on the iOS simulator, macOS arm64 and x86_64.
Done when coverage has no new gap and the three runs are no worse than `30d1e2535`.

Approval gate. The ledger is filled in and a whole-branch review runs (the 11-30 run found four
real port bugs this way). The user is asked to approve fast-forwarding plugins to
`research/catchup-2026-12-07-swift` and pushing it and the runtime branch.

CU-C9, pushes and release (on go-ahead only). Push `catchup/2026-12-07-runtime` to the runtime
fork's `research/multi-platform-rust-core`; push plugins to `fork`; then the `release-train-prep`
checklist: notes in `docs/releases/` for `0.0.0-swift.16`, `rust-viewer-0.0.0-preview.14`,
`0.0.0-dotnet.8` and `0.0.0-android.9` (add to the existing file); bump
`packages/rust-viewer-bundle/package.json`; re-pin .NET and Android until
`check-dotnet-engine.sh` and `check-android-engine.sh` exit 0 (the runtime move changes every
engine hash); tell the user to hold all merges, check the fork tip, dispatch with `dry_run=false`,
review at the `approve` gate. The train publishes `runtime-<sha>` itself.

CU-C10, cleanup (about 30 minutes). Remove `embed-pdf-catchup1207`, its volumes and worktrees, the
host worktrees (this plan's `.claude/worktrees/catchup-1207-plan` included), the bundles, the
`research/catchup-2026-12-07-*` and `catchup/2026-12-07-runtime` branches once merged, and
untagged `embedpdf-dev` images no container uses. Done when nothing named `1207` is left in `git
worktree list`, `git branch` or `docker ps -a`.

## Estimate

CU-C0 to CU-C3 take most of a day, the Rust port (CU-C4 to CU-C6) 3 to 3.5 days, the platforms
(CU-C7, CU-C8) 2.5 days, CU-C9 and CU-C10 half a day: about 7 days in all. The risks are CU-C4's
vectors, now that signing output is random by design, and CU-C1's S21 build, which no fork slice
has built yet. This is the fourth run in a row to change what signing does.
