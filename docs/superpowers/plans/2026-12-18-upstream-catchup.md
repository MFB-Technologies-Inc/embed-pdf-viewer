# Upstream catch-up, 2026-12-18: Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. Read `docs/conventions/agent-workflow.md` before any step.

**Goal:** bring `research/multi-platform-rust-core-impl-plugins` ("plugins") up to upstream `main` at `401af2f8db`, with the runtime fork moved to upstream runtime `2efde111cd`; server-ordered annotation sync, offline sync storage and the viewer-level sync connection ported to Rust and exposed on all four platforms; and upstream's signature trust work (scoped trust anchors, signing purpose, path-search limits, the security-store limit, the document verdict, qualified status, timestamp evidence under policy version 8) ported into `epdf-engine`, `epdf-signature-core` and `epdf-plugin-signature` and exposed on all four platforms.

**Architecture:** the work follows the fork's existing split. The runtime fork merges upstream runtime first, so the viewer merge pins one runtime commit that holds both the fork's static mobile targets and upstream's PDFium roll. Pure record logic goes into `crates/epdf-engine/src/sync/`. The worker half of the engine (transactions, tracker, checkpoints) goes into `crates/epdf-engine/src/features/` and `host.rs`. The main-thread half (open flow, storage binding, deadlines, recovery) goes into `crates/epdf-viewer-host`, which Swift, Kotlin and .NET all wrap through UniFFI. The viewer-level connection goes into `crates/epdf-kernel`. Signature analysis and the security store go into `crates/epdf-engine/src/features/signature/`; trust, path building, verdicts and qualification go into `crates/plugins/signature-core`; the plugin's model, settings and validation lane go into `crates/plugins/signature`, and its UniFFI records and trust ports into `crates/plugins/signature/src/ffi` and `epdf-viewer-host`. The browser runs the Rust kernel and the Rust signature plugin over upstream's TypeScript engine, so upstream's server order, storage and engine-side signature changes reach it by merge, and only the `core-wasm`/`epdf-web` bridge and the signature harness change. `packages/core/trust-lists` stays TypeScript (T-1).

**Tech Stack:** Rust (`epdf-engine`, `epdf-kernel`, `epdf-viewer-host`, `epdf-web`, `epdf-signature-core`, `epdf-plugin-signature`, `pdfium`), the runtime fork's GN and shell scripts, UniFFI (Kotlin, Swift, C# through `uniffi-bindgen-cs`), TypeScript only in the fork-owned `packages/core-wasm` and the conformance generators under `tooling/`, vitest, Swift Testing, JUnit, xUnit.

**Spec:** upstream itself, `git diff 5c27704b47 401af2f8db` for the viewer and `git diff 4e1acb1cf 2efde111cd` for the runtime. The seven port maps beside this file are the file-by-file reading of those diffs, with every signature, constant, error string and test name the tasks below cite:

| Map | Covers | Tasks |
|---|---|---|
| [`map-core.md`](2026-12-18-upstream-catchup/map-core.md) | `packages/engine/core/src/sync/**` into `crates/epdf-engine/src/sync/` | CU-C3 |
| [`map-engine.md`](2026-12-18-upstream-catchup/map-engine.md) | engine services and main, wire protocol, storage design | CU-C4, CU-C5 |
| [`map-kernel.md`](2026-12-18-upstream-catchup/map-kernel.md) | `packages/core/main` into `crates/epdf-kernel`, browser bundle | CU-C6, CU-C7 |
| [`map-wrappers.md`](2026-12-18-upstream-catchup/map-wrappers.md) | viewer-host UniFFI surface, web, Kotlin, .NET, Swift | CU-C5, CU-C7, CU-C9 to CU-C11 |
| [`map-runtime.md`](2026-12-18-upstream-catchup/map-runtime.md) | runtime fork `97f36fbb2` plus upstream runtime `2efde111cd`: conflicts, the Rust-free PNG check, exports, release steps | CU-C1R, CU-C1, CU-C12 |
| [`map-signature-engine.md`](2026-12-18-upstream-catchup/map-signature-engine.md) | `packages/engine/**` signature changes into `crates/epdf-engine` | CU-SE1 to CU-SE6 |
| [`map-signature-plugins.md`](2026-12-18-upstream-catchup/map-signature-plugins.md) | Part A `packages/core/signature` into `epdf-signature-core`; Part B `packages/core/trust-lists`, the server parts and the signers; Part C `packages/plugin/signature`, the viewer, the wrappers | CU-SA1 to CU-SA8, CU-SB1, CU-SC1 to CU-SC7, CU-C8 to CU-C11 |

A step that says "per map-core §2.12" means: the signatures, constants and messages in that section are the requirement, verbatim. "map-sig-engine" is `map-signature-engine.md`; "map-sig A §3.5" is Part A section 3.5 of `map-signature-plugins.md`, and B and C name its other parts. Ref prefixes differ by map. In the four sync maps `U:` is upstream at `57832c36e4`, `O:` upstream at `5c27704b47`, `F:` the fork at `707d4d9c9c`. In the two signature maps `U:` is upstream at `401af2f8db`, `O:` upstream at `57832c36e4`, `F:` the fork at `01b647558e` (the same Rust tree as plugins `b4a7ff6d73`). In the runtime map `W:` is the viewer at `01b647558e`, and a bare `<commit>:<path>` is a runtime path at that commit. Upstream signature files did not change between `57832c36e4` and `401af2f8db` except as the signature maps say, and the sync files did not change after `57832c36e4`, so the sync maps' `U:` refs hold at `401af2f8db`.

## Global Constraints

- Anything that can run in a dev container runs there: Rust, Node, pnpm, vitest, Kotlin and Gradle, .NET, vector and conformance scripts, the bundle build, the runtime's Linux, Android and wasm PDFium builds. The Mac runs only Swift, Xcode, simulators, the Android emulator, the iOS and darwin-static PDFium slices, and the osx `validate.sh` rows. No Node on the Mac, not once.
- Containers. Everything runs in the arm64 container `embed-pdf-catchup1218` (`embedpdf-dev:latest`, volume `embedpdf-catchup1218`), with three exceptions. Each branch has one worktree, and tasks on one branch run one at a time: `/workspaces/embed-pdf-viewer` holds `research/catchup-2026-12-18-plugins`, `/workspaces/wt/signature` holds `research/catchup-2026-12-18-signature`, `/workspaces/runtime` holds `catchup/2026-12-18-runtime`, `/workspaces/wt/dotnet` holds `research/catchup-2026-12-18-dotnet`, `/workspaces/wt/android` in the android container holds `research/catchup-2026-12-18-android`, and a Mac worktree holds `research/catchup-2026-12-18-swift`.
  - Kotlin and Gradle need the Android SDK and NDK, which exist only for x86_64 Linux. CU-C9 runs in a second container `embed-pdf-catchup1218-android` on `embedpdf-dev:amd64` (volume `embedpdf-catchup1218-android`), created when CU-C9 starts and fed by git bundle; its worktree is `/workspaces/wt/android`.
  - The runtime's PDFium slice builds (CU-C1R) need a throwaway container, because `ensure-deps.sh` installs packages. Try `embedpdf-runtime-build-c1218` on `debian:trixie` for linux/arm64 first. Only if Chromium's toolchain fails there (no linux-arm64 host package for clang, gn or ninja, or an exec-format error), remove it and use `embedpdf-runtime-build-c1218-amd64` on `debian:trixie` for linux/amd64. The CU-C1R report records which one built each slice. Both mount `embedpdf-catchup1218` at `/dev-ws`, as `docs/research/upstream-catchup-2026-12-14/scripts/build-c1214.sh:3-5` expects.
  - Apple and Swift steps run on the Mac host: the iOS and darwin-static slices, the Apple engine link, `swift test`, `docs.sh`.
- In the steps, a command block marked `(container)` runs as `docker exec -w <the branch's worktree> embed-pdf-catchup1218 bash -lc '<command>'`; `(android container)` and `(build container)` name the other two; `(Mac)` is the host. Heavy builds go through `heavy-build.sh`. Branches move between containers and the host as git bundles.
- CU-C0 already ran, Step 5 included: the container's branch `research/catchup-2026-12-18-plugins` holds the CU-C0 report commits, and the container holds `401af2f8db`.
- `packages/**` upstream behaviour stays as upstream wrote it, except the approved exceptions in the maintainer's `plugins-ts-exceptions` record. Workers cannot write that record: they record each new divergence in `docs/research/upstream-catchup-2026-12-18/decisions.md`, and the maintainer carries it over. `packages/core-wasm` is fork-owned port code and may change.
- Rust matches upstream TS: names snake_cased with the TS name in the doc comment, error messages byte for byte, `Result<_, EngineError>` built with `EngineError::with_message(..).with_details(json!(..))` (map-core §1.3). Each ported test is a `#[test] fn` named by the snake-cased `it()` text with a `// ts: <path>:<line>` comment, the line at `401af2f8db`. A vector case ported from an `it()` is named `<suite>-<slug>`, the slug being the kebab-cased `it()` text with any `${CONSTANT}` replaced by its value.
- `cargo fmt -p <crate>` only on crates you touched; revert any reorder of lines outside your change. `cargo clippy -p <crate> --all-targets -- -D warnings` clean before each commit.
- No push, merge to a remote, or fast-forward of plugins without the user's approval for that action (D-5). `research/multi-platform-rust-core-impl` is never touched. The runtime fork's `research/multi-platform-rust-core` moves only by a fast-forward push in CU-C12, never a force push.
- Every worker runs on the session's model. Work stops at the 5-hour or 7-day usage limit and resumes after the reset.
- Swift tests use `@_spi(Testing)`, never `@testable import`.
- Public repo: no names of other projects, people or external ids in commits, docs or tests. Upstream's own test names arrive with the merge and stay.
- Commits: conventional prefix with the crate as scope (`feat(epdf-engine): ...`), no attribution lines. Runtime fork commits follow that repo's style (`Merge embedpdf/runtime <sha> into research/multi-platform-rust-core`).
- Any new UniFFI type gets a C# bindings build before the train (a uniffi enum variant named like its field type broke run 48604626342 at release-dotnet).
- Hold all merges to `fork`, Renovate included, from the CU-C12 dispatch until the train finishes.

## Review Focus

1. Mixed engines in server order. A submission the Rust engine queues, answered by a server that also serves a TS client, settles the same way on both: same confirmed rows, same restored annotation for a refused edit, same stack position. Test added in CU-C8 step 4 (extends `packages/core-wasm/test/sync-mixed-peer.test.ts`).
2. Storage commits before the edit resolves. With storage, a `commit` that returns `stale` or `aborted`, or exceeds `storageTimeoutMs`, leaves the PDF unchanged and moves recovery to `retrying`, then `failed`; `retry()` stores the same batch without replaying the edit; a reopen restores the checkpoint before the first read. Tests added in CU-C5b (`crates/epdf-viewer-host/tests/sync_storage.rs`).
3. Trust anchors reach the Rust signature plugin. Today the browser harness reads only `anchors` and `timestampAnchors` off a trust port (`crates/plugins/signature/src/harness.rs:228-245`), so upstream's `trustedCertificates([root])`, whose `anchors()` answers `[]`, would leave every verdict `unknown`; `combineTrust()` of unconfigured ports must read `none-configured`, not `no-path`; and on native, `set_signature_trust` only writes a slot (`crates/epdf-viewer-host/src/lib.rs:701-703`), so a trust change never rechecks. Tests: CU-SC5 (`packages/core-wasm/test/signature-trust.test.ts`, vector `trusted-certificates-reach-the-plugin`), CU-SC7 (`crates/epdf-viewer-host/tests/viewer_host.rs`), one per native platform in CU-C9 to CU-C11.
4. The security store limit. More than 2,000 entries of one kind fails reads and writes with `PayloadTooLarge` and `details { limit, max: 2000, value }` before any entry is decoded; a refused `addValidationInfo` batch writes nothing, across kinds; 2,000 exactly reads whole through the grow path; and `epdf-signature-core` turns that error into a pool whose `store_limit` leaves the signer and both timestamp kinds unchecked rather than failing validation. Tests: CU-SE1 (`crates/epdf-engine/tests/signature_validation_store.rs`), CU-SA4 and CU-SA5 (`core/signature-document.json` case `document-a-store-past-its-limit-leaves-the-signer-and-both-kinds-of-timestamp-unchecked`).
5. Policy version 8 compatibility. `SIGNATURE_POLICY_VERSION` moves 6 to 8; adding revocation data after a document timestamp keeps the earlier signature `permitted`, a later `/Rotate` is still `forbidden`, the 22 `signature_compat_v4` signatures still analyze as expected at a version of at least 6 (T-5), and the regenerated engine vectors change only in `policyVersion`. Tests: CU-SE2, CU-SE3 (`crates/epdf-engine/tests/signature_adversarial.rs`), CU-SE4 (the vector diff check).

The 12-18 sync items that dropped out of this list keep their tests in their tasks: the `sync` option's type change (one `wrong-sync-order` test per platform), close while a send runs (CU-C6c and CU-C9 to CU-C11), and sync-off cost (CU-C8 step 5).

---

## Pinned targets and starting points

| What | Commit |
|---|---|
| Upstream viewer `main` | `401af2f8db` (#1263, `401af2f8dbf90b36b7b6dcad165cf80ff31fa791`) |
| Previous target of this plan | `57832c36e4` (#1261); the four sync maps were read there |
| Merge base (the 12-14 target) | `5c27704b47` |
| Upstream runtime pin | `2efde111cd`, moved from `4e1acb1cf` by #1272 |
| Runtime fork `research/multi-platform-rust-core` | `97f36fbb2`, which does not contain `2efde111cd`: CU-C1R merges it on `catchup/2026-12-18-runtime` |
| Plugins | `b4a7ff6d73` (train run 50393513902 succeeded; its pin `ecf2bd699a` and one docs commit sit on `707d4d9c9c`), unchanged as the starting tip |

The range is 348 commits, 28 first-parent merges. The first 100 (to `57832c36e4`) are #1243, #1241, #1244, #1234, #1245, #1237, #1250, #1251, #1253, #1254, #1257, #1258, #1255, #1261. The 248 after them:

| PR | What it brings |
|---|---|
| #1270 | Names who signed from the certificate, only when the signature is valid (`signerName`, `certificateSubject`, `holderNameOf`). |
| #1271 | Reads an invalid signature as invalid whatever is unsaved; `onInvalidationPredicted` fires only for `invalidationPredicted`. |
| #1272 | Pins the runtime to `2efde111cd` so a file that ends at `%%EOF` with no line ending signs; two new signing conformance cases. |
| #1273 | Scoped trust anchors and the reason a signer is or isn't trusted; trust changes and edits mark verdicts pending; `timestampTrust`. |
| #1275 | Trusts only a certificate made for signing (`not-for-signing`). |
| #1276 | Trusts a self-signed signer that isn't a certificate authority. |
| #1277 | New `@embedpdf/core-trust-lists`: trust signers through the EU trusted lists. |
| #1278 | The cloud server relays the EU trusted lists to pages by name. |
| #1279 | Trust-lists also reads Adobe's approved and EU lists. |
| #1280 | Bounds what a signed file can make validation cost: path-search limits and 2,000 store entries per kind. |
| #1281 | One verdict for the whole document, shown above the page (`documentVerdict`, the status bar). |
| #1282 | Qualified status under EU law for signatures, seals and timestamps; equivalent objects added with a document timestamp (policy 7, then 8); `validationRevocation`. |
| #1215 | Keeps `uint64_t` bindings 64-bit on Linux in the runtime function generator; one attachment test. |
| #1263 | Version packages. |

757 files change, 464 under `packages/`, 190 under `cloudpdf/` and `api/`. `git merge-tree --write-tree b4a7ff6d73 401af2f8db` finds three conflicts: `packages/engine/runtime/runtime-src` (the gitlink; `scripts/sync-upstream.sh:187` sets it to the runtime merge), `packages/engine/services/src/worker-host/WorkerHost.ts` (unchanged since this plan was first written; same resolution) and `pnpm-lock.yaml` (regenerated). The runtime merge (`map-runtime.md` §1) has nine conflicted files and one silent duplicate.

Next release versions (run 50393513902 published swift.20, preview.16, dotnet.10, android.13): `0.0.0-swift.21`, `rust-viewer-0.0.0-preview.17`, `0.0.0-dotnet.11`, `0.0.0-android.14`.

## Decisions

Ruled by the user on 2026-12-18:

- D-1. Server order in the Rust engine and all four wrappers.
- D-2. Offline storage: (a) a storage callback protocol in every wrapper, the Rust port of the storage binding and checkpoint writer in `epdf-viewer-host`, the storage conformance suite run on every platform against a file-backed test storage. No native adapter ships.
- D-3. The viewer-level `sync` setting with a per-document connect callback in the Swift, Kotlin and .NET viewers.
- D-4. `sync: true` breaks with no shim, called out in all four release notes.
- D-5. Every task before the approval gate stays local (CU-C0 to CU-C11, CU-C1R, and the CU-S tasks); the runtime push, the plugins fast-forward and push, and the train dispatch wait for explicit go-ahead.

Ruled by the user on 2026-12-21:

- D-6. Execution: the plan runs to completion, one fresh worker per task with a review after each, as the skill named in the header describes. It stops at the approval gate, before any push, fast-forward or release (D-5).

Raised by the port maps, with the recommendation each task assumes. Every row below is provisional: taken as recommended on 2026-12-21, and the user may overrule any of them. Rule on a row before the task named to change it.

| Id | Question | Taken | Cost of what is taken | Status | Needed by |
|---|---|---|---|---|---|
| P-1 | Where native identity comes from (storage requires `identity.userId`, native has no identity today, `F:crates/epdf-viewer-host/src/native_engine.rs:1507-1511`) | An `identity` field on `ViewerConfig`, a whole setting fixed at host creation like `scope`, copied into engine options as `kernel.rs:1889-1898` copies scope | One more config field and builder method on three platforms; per-document identity is not possible | provisional: taken as recommended, 2026-12-21 | CU-C5a |
| P-2 | `sync_draft_of` needs a draft check with no open PDF, for reconcile and checkpoint reading (map-core §2.6) | A schema-only variant of `prepare::check_draft` that skips page-box clamping, since upstream's `writableDraftOf` checks no box | A second check path to keep in step with the first | provisional: taken as recommended, 2026-12-21 | CU-C3e |
| P-3 | Waiting limits count the author context's JSON bytes; `SyncAuthorContext` has no serializer (map-core §2.3) | `SyncAuthorContext::to_value()` with the field order the TS engine builds, checked against `U:packages/engine/services` where the context is made | None beyond a test pinning the byte count (`waiting.test.ts:452`) | provisional: taken as recommended, 2026-12-21 | CU-C3d |
| P-4 | Record identity across planning passes (map-core §2.11) | Wrap inputs in `Rc` once before the pass loop, reuse them in every pass, and have `finish()` return the `Rc`s behind `waiting` and `dropped` | `SyncPlan` grows an `outcomes` field the public result does not show | provisional: taken as recommended, 2026-12-21 | CU-C3d |
| P-5 | Wire spelling of the reply envelope's `checkpoint` (map-engine §2.2) | Ordered pairs plus payload indexes as the map proposes, recorded as a kept divergence in `plugins-ts-exceptions` | One more divergence to carry | provisional: taken as recommended, 2026-12-21 | CU-C4d |
| P-6 | How a viewer connection sits in the kernel's JSON settings (map-kernel §2.3) | A handle table, as `$i18nLoader` does | A table plus a release pass per settings update | provisional: taken as recommended, 2026-12-21 | CU-C6a |
| P-7 | Upstream changed the default scope to "follow the file's permission flags"; native defaults to `["*"]` (`F:crates/epdf-engine/src/host.rs:3345`) | Follow upstream on all native platforms | A behaviour change for native apps that relied on the wildcard; release notes say it | provisional: taken as recommended, 2026-12-21 | CU-C4a |
| P-8 | Listener tests that rely on JS function identity (map-engine §5.3 item 5) | Port with `Rc::ptr_eq` on the native listener table | Native listeners must be `Rc`, not boxed closures | provisional: taken as recommended, 2026-12-21 | CU-C5a |
| P-9 | Whether the browser bridge waits for JS handler promises at close (map-kernel §6) | Yes, as upstream | One more promise path through `core-wasm` | provisional: taken as recommended, 2026-12-21 | CU-C7 |
| T-1 | Whether `packages/core/trust-lists` gets a Rust port (map-sig B §2.5) | Option C: TypeScript only, arriving by merge. In the browser an app passes upstream's `euTrustedLists()` or `trustList(snapshot)` as `trust`; native apps supply anchors through `SignatureTrust` or the new trust ports, and a section in each native forms-and-signatures doc says how to get EU or AATL anchors from the app's own server. The merge brings the package in any case, because `cloudpdf/server` now depends on it | Native verdicts never carry `qualification`; a native app gets no EU or AATL trust without its own server. About 1 to 2 days (docs and the browser pass-through in CU-SC5). Option A, a full port (`epdf-trust-lists` with the EU and Adobe readers, qualification, caches and the relay): 24 to 28 days plus a GET transport and a cache port on three wrappers, re-pinning the Official Journal and Adobe certificates each time upstream does, and a live-list job to notice when lists stop verifying. Option B, the reader and checker with the host fetching, no Adobe and no relay: 16.5 to 17.5 days after CU-SA6, giving native EU qualified status and no AATL | provisional: taken as recommended, 2026-12-21 | CU-SC5, CU-SC7, CU-C9 to CU-C11 |
| T-2 | Whether the server parts of `packages/core/signature` (`server/pinned-fetch.ts` new, `public-address.ts`, `revocation-route.ts`) and the trust-list relay (`packages/core/trust-lists/src/server/*`) get a Rust port (map-sig B §2.6, §3.3) | TypeScript only, arriving by merge; they run on the app's server | No Rust check of public addresses for a native host transport; the fork's native tests keep running upstream's TS routes under Node. Porting the routes would take 4 to 6 days and an HTTP server crate with no Rust consumer; porting only the address check, 1 day with no caller | provisional: taken as recommended, 2026-12-21 | none (recorded) |
| T-3 | Which signer changes port (map-sig B §4) | Port `self-signed.ts` (`country`, `certificateSubject`, `holderNameOf`) and the `webcrypto.ts` `country` option (1 day, CU-SB1); `test-authority.ts` stays unported, used only at vector generation, as `crates/plugins/signature-core/README.md:103-105` already records | The new path-limit and qualification fixtures must come from the TS fixture generator or a `#[cfg(test)]` issuer in Rust (CU-SA2), never from a Rust `createTestCertificateAuthority` | provisional: taken as recommended, 2026-12-21 | CU-SB1, CU-SA2 |
| T-4 | Whether Android moves to upstream's shared `libembedpdf.so` with this runtime merge | No. Android stays static in this catch-up; the 2026-12-17 dynamic-linking decision is not implemented on plugins `b4a7ff6d73` (`.github/workflows/release-fork-slices.yml:53-54`, `.github/workflows/release-runtime.yml:88` still take static `android-*` slices) and stays out of scope | Android keeps the static engine and its size; the runtime merge drops upstream's shared `android-*` arm in `package-target.sh` (map-runtime §1) and a later catch-up must bring it back | provisional: taken as recommended, 2026-12-21 | CU-C1R |
| T-5 | How `signature_compat_v4` checks the policy version once it moves to 8 (map-sig-engine §2.6) | At least the expected version, as upstream's corpus test does (`U:packages/core/signature/test/compatibility-corpus.test.ts:247-248`): `analysis["policyVersion"].as_u64() < entry["policyVersion"].as_u64()` is a problem; the expectations file keeps 6 | The compat test no longer notices an unexpected version jump; `crates/epdf-engine/tests/signature_protection.rs:97` still pins the exact constant | provisional: taken as recommended, 2026-12-21 | CU-SE3 |

Settled without a ruling: the fork's rehearsal open path drops `sync` (CU-C6-D2 from 12-14) and now drops `syncStorage` too (map-wrappers §7 item 7). The `core-wasm` bridge TS may change (fork-owned). `viewer/main`, `viewer/chrome`, `framework/angular/signature` and `cloudpdf/**` arrive by merge with no commit of their own (map-sig C §3, §5, §6); the chrome is checked in the Rust viewer in CU-C8. The engine's `ChangeAnalysis.restrictions[].own`, which CU-SA5 needs, already exists (`crates/epdf-engine/src/features/signature/analysis/types.rs:205`). `FPDF_SetEntropySource` gets no Rust wrapper (map-runtime §3).

## Task order

```
CU-C0 setup (done; Step 5 retargets)
  → CU-C1R runtime merge → CU-C1 viewer merge → CU-C2 measure
  → two tracks, side by side:
      sync:       CU-C3a..f → CU-C4a..d → CU-C5a..c → CU-C6c..e (CU-C6a, CU-C6b any time after CU-C2) → CU-C7
      signature:  CU-SE1, CU-SE2 → CU-SE3 (with CU-SE4's regeneration); CU-SE5, CU-SE6 any time
                  CU-SA1 → CU-SB1, CU-SA2 → CU-SA3 → CU-SA4 → CU-SA5 (needs CU-SE1, CU-SB1) → CU-SA6 → CU-SA7
                  → CU-SC1, CU-SC2 → CU-SC6 → CU-SC3 → CU-SC4 → CU-SC5, CU-SC7 → CU-SA8
  → CU-C8 integration (merges the signature branch; runs the Rust viewer check of the chrome)
  → CU-C9 Kotlin, CU-C10 .NET, CU-C11 Swift, side by side, each with its sync and signature surface
  → approval gate → CU-C12 release → CU-C13 cleanup
```

A comma lists tasks with no order between them; on one branch they still run one at a time. CU-C3 is pure logic with no PDF and no threads: the best part to port by hand. The two tracks share a few files, which CU-C8's merge resolves: CU-SC7's `crates/epdf-viewer-host/src/lib.rs` and `session.rs`; CU-SE1's doc comments in `crates/epdf-engine/src/host.rs` and `error.rs`, which CU-C4a, CU-C4b and CU-C4d rewrite; the `pub mod` lines CU-SE3 adds to `crates/epdf-engine/tests/common/mod.rs`; `decisions.md`; and `Cargo.lock` (CU-SA2). CU-SE5 needs the `2efde111cd` library that CU-C1 Step 5 fetches, and the `4e1acb1cf` copy CU-C1 Step 5 keeps at `/workspaces/pdfium/lib-4e1acb1cf`. Every vector task (CU-SE4, CU-SB1, CU-SA3 onward, CU-SC1, CU-SC4) needs the upstream merge in the tree, since the generators import upstream TS.

| Branch | Tasks | Where |
|---|---|---|
| `catchup/2026-12-18-runtime` (runtime fork, from `97f36fbb2`) | CU-C1R (its viewer-side scripts and record go in `/workspaces/embed-pdf-viewer`) | container clone `/workspaces/runtime`; build container for the Linux, Android and wasm slices; Mac (bundle into `$EMBEDPDF_RUNTIME_REPO`) for the Apple slices |
| `research/catchup-2026-12-18-plugins` | CU-C0, CU-C1R's record, CU-C1, CU-C2, CU-C3 to CU-C8 | container, `/workspaces/embed-pdf-viewer` |
| `research/catchup-2026-12-18-signature` (from CU-C2's tip) | CU-SE1 to CU-SE6, CU-SB1, CU-SA1 to CU-SA8, CU-SC1 to CU-SC7 | container, `/workspaces/wt/signature` |
| `research/catchup-2026-12-18-android` (from CU-C8's tip) | CU-C9 | android container, `/workspaces/wt/android`; Mac for the emulator |
| `research/catchup-2026-12-18-dotnet` (from CU-C8's tip) | CU-C10 | container, `/workspaces/wt/dotnet`; Mac for the osx RIDs |
| `research/catchup-2026-12-18-swift` (from CU-C8's tip) | CU-C11 | Mac worktree |

Reports go to `docs/research/upstream-catchup-2026-12-18/reports/CU-C<n>.md` (CU-C1R and each CU-S task get their own), divergences to `docs/research/upstream-catchup-2026-12-18/decisions.md`. The 12-14 scripts in `docs/research/upstream-catchup-2026-12-14/scripts/` are copied to `docs/research/upstream-catchup-2026-12-18/scripts/` by CU-C1R (`cu-c8/` and `cu-c9/` included) and reused from there.

---

### Task CU-C0: Setup (done; Step 5 about 30 minutes)

**Files:** `docs/research/upstream-catchup-2026-12-18/reports/CU-C0.md` (exists on the container branch).

- [x] **Step 1: Wait for release train run 50393513902 to end** (done; the starting tip is in the CU-C0 report).
- [x] **Step 2: Check the image pins** (done).
- [x] **Step 3: Create the container and volume, clone the starting tip into `/workspaces/embed-pdf-viewer`** (done).
- [x] **Step 4: Baseline** (`cargo test -p epdf-engine sync && cargo test -p epdf-viewer-host sync && cargo test -p epdf-kernel`; done, counts in the report).

- [x] **Step 5: Retarget to `401af2f8db`** (done)

```bash
# (container) in /workspaces/embed-pdf-viewer
git fetch https://github.com/embedpdf/embed-pdf-viewer.git main
git cat-file -t 401af2f8dbf90b36b7b6dcad165cf80ff31fa791
git merge-base --is-ancestor 57832c36e4 401af2f8db && echo ancestor
git branch upstream-401af2f8db 401af2f8db
cargo test -p epdf-engine --test 'signature_*' && cargo test -p epdf-signature-core && cargo test -p epdf-plugin-signature
```
Expected: `commit`, `ancestor`; the three signature suites pass at the starting tip. Then clone the runtime fork (the `FORK_RUNTIME` url, `scripts/sync-upstream.sh:16`) into `/workspaces/runtime`, `git -C /workspaces/runtime fetch https://github.com/embedpdf/runtime.git embedpdf/main` (upstream runtime has no `main` branch), and confirm `git -C /workspaces/runtime rev-parse 97f36fbb2 2efde111cd` prints two commits. Append a "Retarget" section with the signature pass counts to the CU-C0 report and commit it: `docs(research): CU-C0 retargets 401af2f8db`.

**Done when:** the container holds `401af2f8db` and the runtime clone, the signature baseline is recorded, and the host has at least 150 GB free.

### Task CU-C1R: Runtime merge (about 1.5 days)

The 12-14 shape (`docs/superpowers/plans/2026-12-14-upstream-catchup.md:166-174`, `:257-263`), with the resolutions of map-runtime §1.

**Files (runtime fork, branch `catchup/2026-12-18-runtime`):**
- Modify (conflicts): `docs/embedpdf/fork-ledger.md`, `patches/embedpdf-runtime/wasm/config-eh.gn`, `scripts/embedpdf-runtime/apply-patches.sh`, `build-target.sh`, `emsdk-version.sh`, `tests/emsdk-version.test.sh`, `package-target.sh`, `target-args.sh`, `unapply-patches.sh`
- Modify: `scripts/embedpdf-runtime/tests/fork-targets.test.sh` (the moved ordering assertion, Step 2)
- Create: `docs/embedpdf/syncs/<YYYY-MM-DD>-2efde111c.md` (the merge date; shape of `2026-12-14-4e1acb1cf.md`)

**Files (viewer, branch `research/catchup-2026-12-18-plugins`):**
- Create: `docs/research/upstream-catchup-2026-12-18/reports/CU-C1R.md`
- Create: `docs/research/upstream-catchup-2026-12-18/scripts/build-c1218.sh` (copy of `build-c1214.sh`, `BRANCH` default `catchup/2026-12-18-runtime`, `TARGETS` default `wasm32-eh wasm32 linux-arm64 android-arm64`, header comment naming the container used), `apple-slice-mac.sh` (copy of `ios-arm64-mac.sh` taking the target as `$1`), and copies of `lib-exports.sh`, `runtime-verify.sh`, `header-proto.py`, `pdfium-sys-check.sh`, `pdfium-sys-wasm32-eh-check.sh`, the `cu-c1-probe` crate, and the `cu-c8/` and `cu-c9/` folders (`cu-c8/kotlin.sh`, `cu-c8/dotnet.sh`, `cu-c8/two-tab/two-tab.sh`, `cu-c9/framework.sh`, `cu-c9/swift-tests.sh` among them), each script with a `# CU-C1R (2026-12-18)` first comment line

**Interfaces:**
- Produces: the runtime merge commit (call it `R1218`) that CU-C1 pins; the four container slices and four Apple slices CU-C11 links against.

- [ ] **Step 1: Branch and merge**

```bash
# (container)
cd /workspaces/runtime
git checkout -b catchup/2026-12-18-runtime 97f36fbb2
git merge --no-ff 2efde111cd
git diff --name-only --diff-filter=U
```
Expected: the nine files under **Files** above, no others.

- [ ] **Step 2: Resolve each conflict as map-runtime §1 says**

| File | Resolution |
|---|---|
| `docs/embedpdf/fork-ledger.md` | Both rules: upstream's `### wasm-exceptions` verbatim first, then the fork's `### mobile-static`, then `release-contents` |
| `patches/embedpdf-runtime/wasm/config-eh.gn` | `git checkout 2efde111cd -- patches/embedpdf-runtime/wasm/config-eh.gn` (Step 8 proves it; its fallback restores the fork's) |
| `scripts/embedpdf-runtime/apply-patches.sh` | Upstream's (adds the comment) |
| `scripts/embedpdf-runtime/build-target.sh` | Upstream's `--check` hunk; keep the fork's `if ! GN_ARGS=...; then exit 1; fi`; delete the fork's `emsdk-version.txt` write (merged `build-target.sh:66-71`) |
| `scripts/embedpdf-runtime/emsdk-version.sh` | `git checkout 2efde111cd -- scripts/embedpdf-runtime/emsdk-version.sh` |
| `scripts/embedpdf-runtime/tests/emsdk-version.test.sh` | `git checkout 2efde111cd -- scripts/embedpdf-runtime/tests/emsdk-version.test.sh`; then move the fork's ordering assertion (fork `tests/emsdk-version.test.sh:72-83`: the emsdk check runs before `ensure-deps.sh`, `apply-patches.sh` and `gn gen`) into `tests/fork-targets.test.sh` |
| `scripts/embedpdf-runtime/package-target.sh` | `linuxmusl-*\|wasm32*)` only; drop upstream's shared `android-*` arm (T-4); delete the fork's silent duplicate `EMSDK_METADATA` block (merged `package-target.sh:72-80`), keep upstream's (merged `:102-107`) and the fork's comment (merged `:82-84`) |
| `scripts/embedpdf-runtime/target-args.sh` | Upstream's comment at merged `:29-34`, the fork's libyuv and emsdk comment after it; the fork's comment at merged `:168-176` |
| `scripts/embedpdf-runtime/unapply-patches.sh` | Upstream's at merged `:49-57` and `:68-74` (`remove_copied_file "$src" "$dst"`) |

Then read by eye the auto-merged `.github/workflows/release-libpdfium.yml` (the fork's `upstream-gate` guard plus upstream's wasm32-eh row), `tests/target-args/wasm32-eh*.gn` and `patches/embedpdf-runtime/mac/build.patch`, and record each in the report.

- [ ] **Step 3: Run the script tests**

```bash
# (container) in /workspaces/runtime
bash scripts/embedpdf-runtime/tests/target-args.test.sh
bash scripts/embedpdf-runtime/tests/fork-targets.test.sh
bash scripts/embedpdf-runtime/tests/emsdk-version.test.sh
python3 scripts/embedpdf-runtime/tests/write-manifest.test.py
python3 scripts/embedpdf-runtime/tests/rerun-lost-jobs.test.py
python3 scripts/embedpdf-runtime/check-fork-tags.py --base 2efde111cd --strict
```
Expected: every command exits 0; `fork-targets.test.sh` counts one more check than its 77 at `84c80b866` (the moved ordering assertion).

- [ ] **Step 4: Write the sync note and commit the merge**

Write `docs/embedpdf/syncs/<YYYY-MM-DD>-2efde111c.md` with the range (#157, #159, #161, #162), the Step 2 table, and the `rust-free-build` call of map-runtime §2. `git add` the nine files, the note and `tests/fork-targets.test.sh` by path; commit `Merge embedpdf/runtime 2efde111cd into research/multi-platform-rust-core`. Record the merge commit as `R1218` in the report.

- [ ] **Step 5: Build the four container slices**

Copy the build scripts (see **Files**) into the plugins worktree `/workspaces/embed-pdf-viewer` (`/dev-ws/embed-pdf-viewer` inside the build container). The runtime clone `/workspaces/runtime` is `/dev-ws/runtime` inside the build container, which is where `build-c1218.sh` clones `$BRANCH` from. Then:

```bash
# (Mac)
docker run -d --name embedpdf-runtime-build-c1218 --platform linux/arm64 \
  -v embedpdf-catchup1218:/dev-ws -v embedpdf-runtime-build-c1218:/work debian:trixie sleep infinity
docker exec embedpdf-runtime-build-c1218 bash /dev-ws/embed-pdf-viewer/docs/research/upstream-catchup-2026-12-18/scripts/build-c1218.sh
```
Expected: `ALL DONE`. If `depot-tools-bootstrap`, `sync` or the first `build-*` step fails for a host-toolchain reason, remove the container and its volume, rerun both commands with `embedpdf-runtime-build-c1218-amd64` and `--platform linux/amd64`, and record the failing step and its log line in the report. Then, in the build container:

```bash
# (build container) in /work/runtime
for t in wasm32-eh wasm32 linux-arm64 android-arm64; do
  gn args out/embedpdf-runtime/$t --list --short | grep -E '^(enable_rust|enable_rust_cxx|pdf_enable_rust_bmp|pdf_enable_rust_jpeg) '
  grep -c libpng_sources out/embedpdf-runtime/$t/.ninja_log
done
llvm-nm --defined-only out/embedpdf-runtime/android-arm64/obj/libembedpdf.a | grep -cE ' _?png_'
llvm-nm out/embedpdf-runtime/android-arm64/obj/libembedpdf.a | grep -E '__rust_|rust_begin_unwind|rust_eh_personality|_ZN3std|_ZN4core'
llvm-nm out/embedpdf-runtime/android-arm64/obj/libembedpdf.a | grep -c '__Cr'
```
Expected: every listed gn arg `= false`; each `.ninja_log` count above 0; the `png_` count above 0 (320 at 12-14); the Rust grep prints nothing; the `__Cr` count is 0.

- [ ] **Step 6: Diff the exports**

```bash
# (container)
bash docs/research/upstream-catchup-2026-12-18/scripts/lib-exports.sh <97f36fbb2 android-arm64 .a> <R1218 android-arm64 .a>
bash docs/research/upstream-catchup-2026-12-18/scripts/lib-exports.sh <97f36fbb2 wasm32-eh .a> <R1218 wasm32-eh .a>
bash docs/research/upstream-catchup-2026-12-18/scripts/runtime-verify.sh
python3 docs/research/upstream-catchup-2026-12-18/scripts/header-proto.py
```
The `97f36fbb2` archives are the `slices-runtime` and `slices-eh` artifacts of run 50393513902 (`gh run download 50393513902 -R MFB-Technologies-Inc/embed-pdf-viewer`, in the container). Expected for both libraries: `EPDF` 605 to 605, `FPDF` 433 to 434, added `FPDF_SetEntropySource`, removed none; one prototype added (`FPDF_SetEntropySource(FPDF_ENTROPY_SOURCE)`), none changed.

- [ ] **Step 7: Load the libraries from `pdfium-sys`**

```bash
# (container) the plugins worktree, still at the starting tip, the new archives extracted under /workspaces/pdfium/lib
bash docs/research/upstream-catchup-2026-12-18/scripts/pdfium-sys-check.sh /workspaces/embed-pdf-viewer docs/research/upstream-catchup-2026-12-18/scripts/cu-c1-probe
bash docs/research/upstream-catchup-2026-12-18/scripts/pdfium-sys-wasm32-eh-check.sh /workspaces/embed-pdf-viewer docs/research/upstream-catchup-2026-12-18/scripts/cu-c1-probe
```
`cu-c1-probe` is the 12-14 probe crate (`docs/research/upstream-catchup-2026-12-14/scripts/cu-c1-probe`), copied with the other scripts. Use linux-arm64 where the 12-14 script says linux-x64. Expected: both builds pass and each probe prints `1 passed`.

- [ ] **Step 8: Prove standard exception handling on the wasm32-eh payload**

Extract the new wasm32-eh archive into `packages/engine/runtime/build/libpdfium/wasm32-eh` of a starting-tip worktree, build the module as `tooling/engine-conformance/README.md:314-325` shows with `PDF_RUNTIME_WASM_OUT_DIR=/tmp/eh-1218`, then:

```bash
# (container)
"$(dirname "$(command -v em++)")/../bin/llvm-objdump" -d --section=CODE /tmp/eh-1218/embedpdf.wasm \
  | grep -oE '\b(try_table|throw_ref|catch_all_ref|try|catch|catch_all|delegate|rethrow)\b' | sort | uniq -c
EH_MODULE_DIR=/tmp/eh-1218 pnpm --filter @embedpdf/tooling-wasm-eh-check run check
```
Expected: `try_table`, `throw_ref` and `catch_all_ref` present; no `try`, `catch`, `catch_all`, `delegate` or `rethrow`; Playwright Chromium and Firefox pass. If a legacy opcode appears: `git checkout 97f36fbb2 -- patches/embedpdf-runtime/wasm/config-eh.gn` on the runtime branch, add a ledger note under `### wasm-exceptions`, commit `Keep the fork's config-eh.gn: upstream's legacy-encoded archive does not translate`, rebuild wasm32-eh (Step 5) and rerun this step.

- [ ] **Step 9: Build the four Apple slices (Mac)**

Bundle the branch into `$EMBEDPDF_RUNTIME_REPO`. Then, with `B` set to a build folder:

```bash
# (Mac)
for t in darwin-static-arm64 ios-arm64 ios-sim-arm64 darwin-static-x64; do
  BRANCH=catchup/2026-12-18-runtime bash docs/research/upstream-catchup-2026-12-18/scripts/apple-slice-mac.sh $t
done
```
The first `apply-patches.sh darwin-static-arm64` run proves `patches/embedpdf-runtime/mac/system-lto.patch` applies on the rolled `build/` (`ea8025d38`). Expected: four archives; the same `gn args` and `nm` checks as Step 5 with the Rust toolchain's `llvm-nm`, same results. A `system-lto.patch` or libc++abi failure stops the task; record it and ask.

- [ ] **Step 10: Link the Apple engine and run the Swift tests (Mac)**

At the starting tip, run CU-C11 Step 1's `docs/research/upstream-catchup-2026-12-18/scripts/cu-c9/framework.sh` with `EMBEDPDF_PREBUILT_ENGINE=local`, `EMBEDPDF_NM` set and `LIB_ROOT` at the Step 9 slices, then `docs/research/upstream-catchup-2026-12-18/scripts/cu-c9/swift-tests.sh` (iOS simulator, macOS arm64, macOS x86_64). Expected: the link reports no duplicate symbol and no libc++abi error; the three Swift runs pass as they did for swift.20.

- [ ] **Step 11: Commit the record**

In the viewer (`/workspaces/embed-pdf-viewer`), `git add` the report and the copied scripts, `cu-c8/` and `cu-c9/` included, by path; commit `docs(research): CU-C1R merges upstream runtime 2efde111cd into the runtime fork`.

**Done when:** `R1218` exists on `catchup/2026-12-18-runtime` in the container clone and on the Mac, the script tests and the strict tag check pass, all eight slices build without Rust, the export diff shows only `FPDF_SetEntropySource`, both probes load, the wasm32-eh payload uses only the standard encoding, and the Apple engine links and tests.

### Task CU-C1: Merge (about 2 hours)

**Files:**
- Modify: `packages/engine/runtime/runtime-src` (gitlink, set to `R1218` by the sync script)
- Modify: `packages/engine/services/src/worker-host/WorkerHost.ts` (conflict, three hunks)
- Modify: `packages/engine/services/src/worker-host/RustSessionRehearsal.ts` (Step 3)
- Modify: `pnpm-lock.yaml` (upstream's, regenerated)
- Modify: `packages/engine/runtime/build/compile.esm.sh:33-36` (comment, separate commit)

- [ ] **Step 1: Run the sync script**

```bash
# (container) in /workspaces/embed-pdf-viewer, on research/catchup-2026-12-18-plugins at CU-C1R's record commit
git -C packages/engine/runtime/runtime-src fetch /workspaces/runtime catchup/2026-12-18-runtime
scripts/sync-upstream.sh --from upstream-401af2f8db --runtime-commit <R1218>
git ls-files -s packages/engine/runtime/runtime-src
```
Expected: the script fast-forwards the submodule's `research/multi-platform-rust-core` to `R1218` and stops with two conflicts, `WorkerHost.ts` and `pnpm-lock.yaml` ("runtime-src and .gitmodules are already resolved"); the gitlink is `R1218`.

- [ ] **Step 2: Resolve `WorkerHost.ts`, keeping both sides**

| Hunk | Resolution |
|---|---|
| Fields (merged file around line 379) | Keep `rehearsal: RustSessionRehearsal \| null` and upstream's `stagedChanges` and `restoring` maps |
| `checkPasswordPermissions` (around 2623) | Plugins' rehearsal short-circuit first (`if (rehearsal?.owns(req.docId)) return wirePack(...)`), then upstream's body unchanged. Confirm upstream's body still restores `lockedSync` on unlock; if it moved into `restoring`, keep upstream's |
| Shutdown (around 2810) | Upstream's `for (const [key, session] of this.sessions) this.disposeSession(key, session);`, then `this.rehearsal?.destroy(); this.rehearsal = null;` |

- [ ] **Step 3: Drop `syncStorage` on the rehearsal open path**

In the rehearsal open (`F:packages/engine/services/src/worker-host/WorkerHost.ts:979-992` and `RustSessionRehearsal.ts:75`), drop `syncStorage` and the order string as 12-14 CU-C6-D2 dropped `sync: true`.

- [ ] **Step 4: Take upstream's lockfile and regenerate it**

```bash
# (container)
git checkout --theirs pnpm-lock.yaml
pnpm install --lockfile-only
grep -cE '^  (examples/rust-kernel-eval|packages/core-wasm|packages/rust-viewer-bundle|tooling/engine-baseline|tooling/engine-conformance|tooling/plugin-conformance|tooling/viewer-e2e|tooling/wasm-eh-check|packages/core/trust-lists|cloudpdf/server):$' pnpm-lock.yaml
pnpm install --frozen-lockfile
```
Expected: `10` (the eight fork-only importers survive, and upstream's `packages/core/trust-lists` and `cloudpdf/server` are present); the frozen install is clean.

- [ ] **Step 5: Fetch the new libraries and build**

First keep the `4e1acb1cf` libraries for CU-SE5 Step 2, since the fetch below overwrites them:

```bash
# (container)
mkdir -p /workspaces/pdfium && cp -a /workspaces/embed-pdf-viewer/packages/engine/runtime/build/libpdfium /workspaces/pdfium/lib-4e1acb1cf
grep -c 2efde111cd packages/engine/runtime/engine-runtime-build.json
bash packages/engine/runtime/scripts/fetch-libpdfium.sh linux-arm64
cargo build --workspace
```
Expected: a non-zero count (upstream's pin file, map-runtime §4: it names upstream's `2efde111cd` archives while the gitlink is `R1218`, as plugins already lived with `4e1acb1cf` against `97f36fbb2`); the fetch verifies its checksum; the build passes (no Rust file changes in the merge; bindgen picks up `FPDF_SetEntropySource` with no Rust change, map-runtime §3). Record any failure.

- [ ] **Step 6: Run the TS rows**

```bash
# (container)
pnpm exec turbo run test --force --continue --concurrency=6 --filter='./packages/**'
pnpm --filter @embedpdf/tooling-plugin-conformance run test:harness
```
Expected: upstream's packages pass as they do upstream, `packages/core/trust-lists` included (its `test/live/real-lists.test.ts` needs the network; record it if it is skipped or fails offline); the harness passes (it exercises the rehearsal path through `WorkerHost.ts`).

- [ ] **Step 7: Commit the merge**

```bash
git add packages/engine/services/src/worker-host/WorkerHost.ts packages/engine/services/src/worker-host/RustSessionRehearsal.ts pnpm-lock.yaml packages/engine/runtime/runtime-src
git commit
```
Message: `merge: upstream 401af2f8db (server-ordered sync, offline sync storage, viewer sync connection, signature trust and document verdicts, runtime 2efde111cd)`.

- [ ] **Step 8: Correct the exception-handling comment**

If CU-C1R Step 8 kept upstream's `config-eh.gn`, replace the sentence "All three flags are the fork's, in patches/embedpdf-runtime/wasm/config-eh.gn; they are repeated here because a static archive carries no link settings with it." at `packages/engine/runtime/build/compile.esm.sh:33-36` with "Two of the three flags are in patches/embedpdf-runtime/wasm/config-eh.gn. The archive's objects are legacy-encoded; -sWASM_LEGACY_EXCEPTIONS=0 at this link translates them. All three are repeated here because a static archive carries no link settings with it." Commit `docs(engine-runtime): config-eh.gn now carries two of the three exception flags`. If CU-C1R kept the fork's file, skip this step and say so in the report.

**Done when:** the merge commit pins `R1218`, `cargo build --workspace` and the TS rows ran, and every failure is in the CU-C1 report.

### Task CU-C2: Measure (about 3 hours)

**Files:**
- Create: `docs/research/upstream-catchup-2026-12-18/reports/CU-C2.md`

- [ ] **Step 1: Regenerate engine and plugin vectors twice each; record any that differ between runs.** Compare the runs, then `git checkout -- tooling/engine-conformance/vectors tooling/plugin-conformance/vectors` so no regenerated vector stays in the tree (it would turn the Rust signature suites red from here on); the tasks that own each file regenerate it.
- [ ] **Step 2: `cargo test --workspace --no-fail-fast`; list each failure by crate and cause.**
- [ ] **Step 3: List each new conformance case with no Rust pass:** the eight `packages/engine/core/fixtures/sync/*.json`, `runSyncStorageConformance`, the `write-transactions` additions, and the two `runSignatureConformance.ts` EOF cases (`U:packages/engine/core/src/conformance/runSignatureConformance.ts:908`, `:944`).
- [ ] **Step 4: Triage open fork issues #107, #108, #109, #112, #113, #119** against the upstream range (#1253 changed `apply` without `author`; the codec gained snapshots). Mark each fixed by the merge, changed, or still open, with the commit that decides it.
- [ ] **Step 5: Check that map line refs still hold.** Spot-check five `F:` refs per map (seven maps) against the merged tree; note drift in the report.
- [ ] **Step 6: List the stale signature vectors.**

```bash
# (container)
pnpm --filter @embedpdf/tooling-plugin-conformance run vectors:check
pnpm --filter @embedpdf/tooling-engine-conformance run signature-ltv:check
pnpm --filter @embedpdf/tooling-engine-conformance run signature-protection:check
```
Expected stale: `core/signature-trust.json`, `core/signature-document.json`, `core/signature-long-term.json` (map-sig A §1 names the three causes), `plugins/signature.json` and `plugins/signature-functions.json` (map-sig C §4); and from the engine checks `long-term.json`, `protection.json`, `validation-info.json` and `timestamp-field.json`, because the generators import upstream TS (`tooling/engine-conformance/package.json:15-16`, `:79-80`), whose `SIGNATURE_POLICY_VERSION` is already 8 after CU-C1, while the Rust constant stays 6 until CU-SE3. These nine are expected, not regressions. Record each stale file and its first differing case.

**Done when:** the report lists every failure and gap, and every later task can be started from it.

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
- Modify: `crates/epdf-engine/src/host.rs:3350-3351` default scope (P-7)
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
- [ ] **Step 3: Port the cases listed for `sync_server_worker.rs` and the non-refusal `sync_server.rs` cases** (map-engine §4.2), including one `wrong-sync-order` case per server-only and client-only call (the `sync` option's type change, kept from the 12-18 Review Focus). Run. Expected: FAIL.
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
- Create: `crates/test-support/src/checkpoint_rows.rs` (port of `helpers/CheckpointRows.ts`, shared with CU-C5b; it works on `serde_json::Value` so `test-support` gains no `epdf-engine` dependency), and its `pub mod` line in `crates/test-support/src/lib.rs`
- Modify: `crates/epdf-engine/tests/common/mod.rs` (a `pub mod` line for any new shared test module; CU-SE3 adds one too, and CU-C8 keeps both)
- Test: create `crates/epdf-engine/tests/sync_checkpoint.rs`, `sync_restore.rs`, `sync_reconnect.rs`; modify `sync_layer_file.rs`, `sync_after_signature.rs`

**Interfaces:**
- Consumes: CU-C3f checkpoint types.
- Produces (wire, for CU-C5b): open option `sync.recovery = { userId, scope }`; open answer `recoveryBase`; message `sync.restore` taking a checkpoint; every committed reply carries `checkpoint` changes. Per map-engine §2.2.

- [ ] **Step 1: Write `crates/test-support/src/checkpoint_rows.rs`** (in-memory replay of batches: `commit(batch)`, `read(header)`), used from `epdf-engine`'s tests through the existing `test-support` dev-dependency.
- [ ] **Step 2: Port the worker-side cases of `sync-checkpoint`, `sync-restore`, `sync-reconnect`, `sync-layer-file`, `sync-after-signature`** (map-engine §4.2, the `E:` rows). They drive the host synchronously; no storage trait. Run. Expected: FAIL.
- [ ] **Step 3: Implement the writer, the tracker hooks and the host arms.** Record the P-5 wire spelling in `docs/research/upstream-catchup-2026-12-18/decisions.md` only; `plugins-ts-exceptions` is the maintainer's record, outside the repository, and the maintainer updates it.
- [ ] **Step 4: Run.** Expected: PASS.
- [ ] **Step 5: Commit** `feat(epdf-engine): checkpoint changes on every committed sync write, and restore`.

**CU-C4 done when:** every `E:` row of map-engine §4.2 passes, the engine has its `wrong-sync-order` tests, and the 12-14 sync suites still pass.

---

## CU-C5: Native main half (about 3 days, `crates/epdf-viewer-host`)

Steps 6 and 7 of map-engine §5.1, and map-wrappers §5.1. Shared test command:

```bash
# (container)
cargo test -p epdf-viewer-host && cargo test -p epdf-kernel
```

### Task CU-C5a: Identity, order, listeners, reasons

**Files:**
- Modify: `crates/epdf-viewer-host/src/api.rs` (`ViewerConfig.identity` per P-1, `OpenDocumentOptions.sync: Option<OpenSync>` with `enum OpenSync { Off, Client, Server }` and `#[uniffi(default = None)]`, `None` meaning inherit the viewer's setting, `annotation_name_prefix`; `:179-181` stops writing `sync: true`), `native_engine.rs` (`:475` reads the order; `:1350-1376` listener table de-duplicates by `Rc::ptr_eq`, P-8; deliver at stop and close; one shared close; `:356-359` sync-disabled text; `:1507-1511` identity), `sync.rs` (`:249-250` reasons list grows by the sixteen reasons of map-wrappers §5.1; `sync_order`, `subscribe_sync_pending`, `sync_pending`, `sync_answer`)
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
- Test: create `crates/epdf-viewer-host/tests/sync_storage.rs`, `sync_recovery.rs`, `sync_storage_conformance.rs`, and `tests/common/memory_storage.rs` (on CU-C4d's `test_support::checkpoint_rows`, not a second port)

**Interfaces:**
- Consumes: CU-C4d wire; CU-C3f types.
- Produces: kernel-thread `trait StorageBackend { acquire(scope, signal) -> Promise<Option<Rc<dyn StorageSession>>>; require_existing(); timeouts() }`, `trait StorageSession { load; commit -> Promise<StorageDecision>; release() }`, `enum StorageDecision { Stored, Stale, Aborted }`. Upstream calls the two traits `SyncStorage` and `SyncStorageSession`; those names go to CU-C5c's foreign traits, which surface in Kotlin, Swift and C#, so the internal pair is renamed and each doc comment names the TS name; defaults `storage_timeout_ms = 30_000`, `worker_timeout_ms = 120_000`, `retry_decision_timeout_ms = 300_000`; `pub fn run_sync_storage_conformance(make: impl Fn(&str, &str) -> Rc<dyn StorageBackend>)` with upstream's two cases (map-engine §2.5).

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
- Produces (UniFFI, consumed by CU-C9 to CU-C11): foreign traits `SyncStorage { acquire(scope, completion) -> Arc<dyn SyncStorageCancellation> }`, `SyncStorageSession { load; commit; release }`, `SyncStorageCancellation { cancel }`; completion objects over `ForeignSettle` (`crates/epdf-ffi/src/foreign.rs:17-44`); records `SyncCheckpointScope`, `SyncStorageOptions`, `SyncCheckpointEntry`, `StoredSyncSubmission`, `SyncCheckpointChanges`, `SyncCheckpoint`, `SyncStorageBatch`, `enum SyncCommitOutcome` (with one `From<SyncCommitOutcome> for StorageDecision`), `SyncRecoveryStatus`, `enum SyncRecoveryState`, `enum SyncFailureOutcome`, `trait SyncFailureListener`. Ordered maps cross as `Vec` entries; rows cross as JSON text. Exact shapes in map-wrappers §5.1. Several records share their names with CU-C3f's engine types (`SyncCheckpoint`, `SyncCheckpointChanges`, `SyncCheckpointScope`, `StoredSyncSubmission`, `SyncStorageBatch`): viewer-host imports the engine's under an alias (`use epdf_engine::sync as engine_sync`), never a glob.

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

- [ ] **Step 1: Port every §3.1 and remaining §3.2 case**, with the exact expected log orders from the map, both close orders included (close while a send runs, kept from the 12-18 Review Focus). Run. Expected: FAIL.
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

---

## CU-S: Signature trust (branch `research/catchup-2026-12-18-signature`, from CU-C2's tip)

Engine tasks CU-SE1 to CU-SE6 port map-sig-engine §5; CU-SB1 ports the signers of map-sig B §4; CU-SA1 to CU-SA8 port map-sig A §5; CU-SC1 to CU-SC7 port map-sig C §8 S1 to S7. Map-sig C §8 S8 to S10 (the three wrappers), S11 (the Rust viewer check) and map-sig B §5 item 3 (the native docs note) are folded into CU-C9 to CU-C11 and CU-C8, so each platform is visited once. Map-sig B §5 item 2 (the browser pass-through) is CU-SC5. Every command runs in the container, in the branch's worktree `/workspaces/wt/signature` (made once from the main clone at CU-C2's tip: `git -C /workspaces/embed-pdf-viewer worktree add -b research/catchup-2026-12-18-signature /workspaces/wt/signature`), one task at a time in the Task order above. Shared commands:

```bash
# (container) signature core and plugin
cargo test -p epdf-signature-core && cargo test -p epdf-plugin-signature
# (container) vectors, after any generator or suite change
pnpm --filter @embedpdf/tooling-plugin-conformance run vectors
pnpm --filter @embedpdf/tooling-plugin-conformance run vectors:check
pnpm --filter @embedpdf/tooling-plugin-conformance run replay:check
```

Vectors in this track. CU-C2 lists `core/signature-trust.json`, `signature-document.json`, `signature-long-term.json`, `plugins/signature.json` and `signature-functions.json` as stale until the task that owns each (CU-SA3, CU-SA5, CU-SA4, CU-SC4). So a task regenerates only its own files, with `vectors -- --only core/<file>` (`--only` is a prefix of the vector path, one per run, `tooling/plugin-conformance/src/cli/generate.ts:32-36`), runs only its own replay tests (`crates/plugins/signature-core/tests/conformance.rs:11-46` has one test per file), and "PASS" for `vectors:check` or `replay:check` means: no stale or failing file other than those a later task owns, each listed in the task's report. The full commands must pass from CU-SA5 on for `core/` and from CU-SC4 on for `plugins/`. Some intermediate commits leave the full conformance suite red; that is expected.

Fixtures: the new certificate kinds (leaves with key-usage and EKU variants, policy chains, self-signed non-CA seals, NFC and NFD issuer names, a country in a timestamp authority) are added by re-running `npx tsx --conditions=development fixtures/signature/generate.ts` in `tooling/plugin-conformance`; it extends `fixtures.json` and keeps every existing key (`tooling/plugin-conformance/fixtures/signature/generate.ts:9-13`). The 1,001-certificate path-limit families are not written to the file: CU-SA2 builds them in Rust.

### Task CU-SE1: The security store limit (about 0.5 day)

**Files:**
- Modify: `crates/pdfium/src/dss.rs` (`dss_data_into` beside `dss_data` at `crates/pdfium/src/dss.rs:37`)
- Modify: `crates/epdf-engine/src/features/signature/validation_info.rs` (`read_validation_store` at `:221-243`, `add` at `:272-310`, `read` at `:265-267`, `ValidationInfoCounts` at `:85-107`)
- Modify (doc comments only): `crates/epdf-engine/src/error.rs:61-64`, `crates/epdf-engine/src/host.rs:1492-1496`, `:1516-1522`
- Create: `crates/epdf-engine/tests/signature_validation_store.rs`

**Interfaces:**
- Produces: `pub const VALIDATION_STORE_MAX_ENTRIES_PER_KIND: u32 = 2000;`, `fn check_store_count(kind: ValidationInfoKind, count: u32) -> Result<(), EngineError>`, `const FIRST_BUFFER_BYTES: usize = 64 * 1024;`, `pub fn read_validation_store(doc: &pdfium::Document) -> Result<(ValidationInfo, ValidationInfoCounts), EngineError>`, `ValidationInfoCounts::get(&self, kind: ValidationInfoKind) -> u32` and `fn set(&mut self, kind: ValidationInfoKind, count: u32)`, `pdfium::Document::dss_data_into(&self, kind: i32, index: i32, buffer: &mut Vec<u8>) -> Result<Option<usize>, PdfiumError>`. Error: `PayloadTooLarge`, message `the document's security store exceeds the limit of 2000 entries for <kind>`, details `{ "limit": <kind>, "max": 2000, "value": <count> }` (map-sig-engine §2.1). Consumed by CU-SA4 (the pool's `store_limit`).

- [ ] **Step 1: Write the three failing tests** in `signature_validation_store.rs`, with a `with_store(entries, key)` builder (port of `U:packages/engine/main/test/signature-validation-info.test.ts:39-71`) and `entry_at(i) = [0x30, 0x04, 0x04, 0x02, (i >> 8) as u8, (i & 0xff) as u8]`:
  - `a_store_past_the_limit_refuses_reads_and_writes` (`// ts: ...signature-validation-info.test.ts:105`): for each of `certificates`, `ocsps`, `crls` with 2,001 entries, both `signatures.validationInfo` and `signatures.addValidationInfo` answer `error.code == "PayloadTooLarge"` and `error.details == json!({"limit": <kind>, "max": 2000, "value": 2001})`.
  - `only_new_entries_count_toward_the_limit_and_a_refused_batch_writes_nothing` (`:126`): with 1,999 CRLs, `{ certificates: [e0], crls: [e1999, e2000] }` is refused with `value: 2001` and the counts stay `{ crls: 1999 }`; `[e1999, e1999, e0]` adds 1, then 0; `[e2000]` is refused; the store then reads 2,000 CRLs, the last equal to `e1999`.
  - `a_store_of_exactly_2000_entries_is_read_whole` (`:152`): the first entry is 100,000 bytes (larger than the 64 KiB first buffer); the read returns all 2,000 and the first equals its bytes.
- [ ] **Step 2: Run** `cargo test -p epdf-engine --test signature_validation_store`. Expected: FAIL; the first test reads 2,001 entries with no error.
- [ ] **Step 3: Add `dss_data_into`**: one `EPDFDss_GetData` call into `buffer`; when the length exceeds the capacity, grow `buffer` to exactly the length and call again, requiring the written length to equal it; `Ok(None)` when the call answers 0. Keep `dss_data` (it has callers, `crates/pdfium/tests/signature.rs:67-79`), reimplemented as a thin wrapper over `dss_data_into` with a fresh `Vec`, so the probe-then-read loop exists once.
- [ ] **Step 4: Rewrite `read_validation_store`**: count every kind with `dss_count(kind).max(0)` and `check_store_count` each before decoding any entry; then read each kind with count above 0 through one reused buffer; keep the per-entry `Unknown` text `failed to read entry <index> of the document's <kind>` (`validation_info.rs:232-237`) unchanged; return the counts beside the entries. `read` returns `.0`.
- [ ] **Step 5: Rewrite `add` in two passes**: first, for every kind and entry, skip one already held (byte for byte, earlier entries of the same call included), else `check_store_count(kind, counts.get(kind) + pending[kind].len() + 1)` and push to `held` and `pending`; `cancel.check()?` before each check. Only after every kind passed, write the pending entries, `cancel.check()?` before each write. `ValidationInfoAddResult` is unchanged.
- [ ] **Step 6: Extend the doc comments** at `error.rs:61-64` with ", or a security store's entries of one kind", and on `read`, `add` and the two host arms with upstream's sentences (map-sig-engine §2.4).
- [ ] **Step 7: Run** `cargo test -p epdf-engine --test signature_validation_store --test signature_ltv && cargo test -p epdf-engine --lib features::signature::validation_info && cargo clippy -p epdf-engine -p pdfium --all-targets -- -D warnings`. Expected: PASS.
- [ ] **Step 8: Commit** `feat(epdf-engine): a security store holds at most 2000 entries of one kind, read in one walk each`.

### Task CU-SE2: Equivalent objects added with a document timestamp (about 1.5 days)

**Files:**
- Modify: `crates/epdf-engine/src/features/signature/analysis/evaluate.rs` (`unwritten_objects_to_read` at `:104-133`, `StepContext` at `:329-341`, `RoleIndex` at `:291-297`, the rules at `:660-663`, `:716-719`, `:756`, `:817-824`, `:1037-1056`)
- Modify: `crates/epdf-engine/src/features/signature/analysis/pdf_value.rs:14-55` (`Entries::without`)
- Modify (callers): `crates/epdf-engine/src/features/signature/analyzer.rs:344`, `:426`; `crates/epdf-engine/src/features/signature/analysis/tests.rs:243`
- Test: `crates/epdf-engine/src/features/signature/analysis/tests.rs`, new section `// ── evaluateStep: document timestamp revisions (#1282) ──` after `:1991`

**Interfaces:**
- Produces: `pub fn evaluate_step(input: StepInput, timestamp_step: Option<StepInput>) -> RevisionAnalysis`; private `struct Prepared { changes: Vec<ObjectChange>, level: ModificationLevel, locks: Vec<DocumentFieldLock> }` with `fn new(input: &StepInput) -> Self`; `fn run_rules(ctx: &StepContext<'_>) -> RevisionAnalysis`; `StepContext` gains `timestamp_fields: HashSet<u32>` and `moved_catalog: bool`, and `StepContext::new(input, changes, level, locks, earlier: Option<&StepContext<'_>>)`; `RoleIndex` gains `pages: HashSet<u32>`; `fn named`, `const TIMESTAMP_WIDGET_KEYS: &[&str] = &["Type", "FT", "Subtype", "P", "V", "Rect", "T", "F", "AP", "DR"]`, `fn is_timestamp_widget`, `fn retained_timestamp`, `fn is_esic_declaration`, `fn added_dictionary`, `fn is_timestamp_catalog_copy`, `fn copied_resources`, with the signatures of map-sig-engine §2.5; `pub fn without(&self, keys: &[&str]) -> Entries`. `SIGNATURE_POLICY_VERSION` stays 6 in this commit (CU-SE3 moves it to 8). Consumed by CU-SE3.

- [ ] **Step 1: Write the test builders and five failing tests.** A `TimestampStepOptions` struct with `Default` and `fn timestamp_step(options) -> (StepInput, StepInput)` (port of `U:packages/engine/core/test/signature/analysis.test.ts:1945-2063`) that calls `super::unwritten_objects_to_read` to choose which of `kept(1, original)`, `kept(40, resources)` to hand over, and `fn step_pair(final_step, stamp) -> RevisionAnalysis` calling `evaluate_step(final_step, Some(stamp))`. Tests, each with its `// ts:` line:
  - `a_later_validation_store_update_preserves_the_timestamp_revision_evidence` (`:2068`)
  - `existing_inline_extension_declarations_remain_permitted` (`:2107`; `ADBE` and `ESIC` inline at `ExtensionLevel 5`)
  - `a_private_indirect_esic_declaration_for_a_document_timestamp` (`:2115`)
  - `a_new_object_with_the_same_page_resources_including_the_same_child_references` (`:2128`; uses `edge_via`, `analysis/tests.rs:65`)
  - `a_replacement_catalog_preserves_its_entries_and_the_order_of_all_existing_fields` (`:2149`)
  
  Each asserts the verdicts, rule names and texts upstream's case asserts.
- [ ] **Step 2: Run** `cargo test -p epdf-engine --lib features::signature::analysis`. Expected: FAIL to compile (`evaluate_step` takes one argument).
- [ ] **Step 3: Split `evaluate_step`.** Add `Prepared` and `run_rules`; `evaluate_step` builds the stamp's input as `StepInput { restrictions: input.restrictions.clone(), level_override: input.level_override, ..stamp }` only when `stamp.older >= input.older && stamp.newer == stamp.older + 1 && stamp.newer < input.newer`, runs it with `earlier: None`, keeps `Some(&stamp_ctx)` only on `StepVerdict::Permitted`, then builds and runs the outer context with that `earlier`. Update the three callers to pass `None`.
- [ ] **Step 4: Add the `StepContext` fields** per map-sig-engine §2.5: build with empty values, then `timestamp_fields` (the seven conditions of `U:...evaluate.ts:369-383`), then `moved_catalog = is_timestamp_catalog_copy(&ctx)`. Add `pages` to `RoleIndex`.
- [ ] **Step 5: Add the seven free functions** with the exact conditions of map-sig-engine §2.5 (`U:...evaluate.ts:590-751`, `:1045-1057`) and `Entries::without`.
- [ ] **Step 6: Change the four rules and `unwritten_objects_to_read`** per the map-sig-engine §2.5 table. Messages stay as they are (`the trailer points at a different catalog`, `/AcroForm /Fields is not append-only`); the new permits read `catalog copied to add timestamp validation data`, `ESIC document timestamp declaration`, `unchanged page resources copied with a timestamp widget`; `ctx.claimAll(c, rule)` is `st.claim_all(c, rule, true)` and `ctx.permitted(c, rule, text)` is `st.permitted(c, rule, Some(text.into()))`.
- [ ] **Step 7: Run** `cargo test -p epdf-engine --lib features::signature::analysis && cargo test -p epdf-engine --test 'signature_*'`. Expected: PASS, the existing signature suites unchanged.
- [ ] **Step 8: Commit** `feat(epdf-engine): recognize equivalent objects added with a document timestamp`.

### Task CU-SE3: Policy version 8: a timestamp's own revision as evidence (about 0.75 day)

**Files:**
- Modify: `crates/epdf-engine/src/features/signature/analyzer.rs:312-354` (the net step)
- Modify: `crates/epdf-engine/src/features/signature/protection.rs:15-24`
- Modify: `crates/epdf-engine/tests/signature_analyze.rs:40`, `signature_read.rs:34` (use `SIGNATURE_POLICY_VERSION`), `signature_compat_v4.rs:77` (T-5)
- Create: `crates/epdf-engine/tests/common/mini_pdf.rs`, `crates/epdf-engine/tests/signature_adversarial.rs`
- Modify: `crates/epdf-engine/tests/common/mod.rs` (`pub mod mini_pdf;`; CU-C4d may add a line there too, and CU-C8 keeps both)
- Modify (regenerated, CU-SE4 folded in): `tooling/engine-conformance/vectors/signature/long-term.json`, `protection.json`, `validation-info.json`, `timestamp-field.json`

**Interfaces:**
- Consumes: CU-SE2's `evaluate_step(input, Some(stamp))`.
- Produces: `SIGNATURE_POLICY_VERSION: u32 = 8`; in `common/mini_pdf.rs`, `pub fn pdf(..)`, `pub fn append(..)` (dense xref sections, free entries for unallocated numbers, `/Prev` chain) and `pub fn append_whole_revision_signature(signed: &[u8], value_num: u32, objects: &[(u32, &str)], kind: WholeRevisionKind) -> Vec<u8>` with `enum WholeRevisionKind { Signature, Timestamp }`; headers `/Type /DocTimeStamp /Filter /Adobe.PPKLite /SubFilter /ETSI.RFC3161` and `/Type /Sig /Filter /Adobe.PPKLite /SubFilter /ETSI.CAdES.detached` (map-sig-engine §2.10).

- [ ] **Step 1: Write `common/mini_pdf.rs` and the failing test** `adding_revocation_data_after_a_document_timestamp_preserves_the_original_signature` (`// ts: packages/engine/main/test/signature-adversarial.test.ts:362`) in `signature_adversarial.rs`, whose module doc says it ports this one case of that file. It needs the `document`, `page`, `acroForm`, `CATALOG` and `SIG_FIELD` builders (`U:...signature-adversarial.test.ts:120-140`), a `sign` helper over `sig_prepare`/`sig_call_with_payload` (`crates/epdf-engine/tests/common/mod.rs:117-128`) with `FAKE_CMS = [0x30, 3, 2, 1, 1]`, one CRL through `signatures.addValidationInfo`, a download, and `signatures.analyze` with `since: { signatureIndex: 0 }`. Asserts: the stamped file is `permitted`; the saved file keeps the stamped bytes as its prefix and analyzes with `since.revisionIndex == 1`, `until.revisionIndex == 3`, `permitted`; adding `/Rotate 90` to page 3 after that is `forbidden`.
- [ ] **Step 2: Run** `cargo test -p epdf-engine --test signature_adversarial`. Expected: FAIL; the saved file reads `forbidden`.
- [ ] **Step 3: Rework the net step** per map-sig-engine §2.7: compute the candidate `at` (the last `after.signatures` entry with `kind == timestamp`, `coverage == whole-revision`, a revision index, and `since < at < until`) before `after` moves into the input; evaluate once with `None`; only when that verdict is `forbidden` and `until - since > 1`, open prefixes `at - 1` and `at` with `open_prefix`, `read_structure` both, `compare(&from, &to, &prior, &stamped)?`, and re-evaluate with `Some(StepInput { older: at - 1, newer: at, changes, unwritten, before: prior, after: stamped, health: Some(health), restrictions: None, level_override: None })`. `undone` stays computed from the first changes; `walk_steps` is unchanged. Change the comment above it to upstream's "A timestamp may need its own pair as evidence for the net state below."
- [ ] **Step 4: Set `SIGNATURE_POLICY_VERSION = 8`** and append to its doc, in the existing style: "Version 7 (9ec9345a80) recognizes equivalent catalog and resource dictionaries and the extension declaration accompanying a document timestamp. Version 8 (06335b1f2d) checks their original revision when a later update adds validation data."
- [ ] **Step 5: Follow the output literals**: `signature_analyze.rs:40` and `signature_read.rs:34` compare with `SIGNATURE_POLICY_VERSION`; in `signature_compat_v4.rs:77` replace `analysis["policyVersion"] != json!(6)` with `analysis["policyVersion"].as_u64() < entry["policyVersion"].as_u64()` (T-5), keeping the expectations-file assertion at `:50` on 6.
- [ ] **Step 6: Regenerate the engine signature vectors under policy 8 and check the diff.** `signature_protection` and `signature_ltv` compare with vectors that still say 6, so they stay red until this step. This is CU-SE4's work, done here:

```bash
# (container) in /workspaces/wt/signature
pnpm --filter @embedpdf/tooling-engine-conformance run signature-ltv
pnpm --filter @embedpdf/tooling-engine-conformance run signature-protection
for f in $(git diff --name-only -- tooling/engine-conformance/vectors/signature/); do
  diff <(git show HEAD:$f | jq -S 'walk(if type=="object" and has("policyVersion") then .policyVersion=8 else . end)') <(jq -S . $f)
done
```
Expected: the four files change; the loop prints nothing (only `policyVersion` moved, 6 to 8; a line diff cannot show this, since each vector case is one line). Any other difference, a moved `verdict` in `long-term.json` above all, is a finding: stop, write it in the CU-SE3 report, and ask. Leave the generator's "policy 5" text (`tooling/engine-conformance/src/generate-signature-ltv-vectors.ts:15`, `:375`) unless the regenerated description changed.
- [ ] **Step 7: Run** `cargo test -p epdf-engine --test signature_adversarial --test signature_analyze --test signature_read --test signature_compat_v4 --test signature_protection --test signature_ltv`. Expected: PASS.
- [ ] **Step 8: Commit** the code and the four regenerated vector files together, `feat(epdf-engine): verify a timestamp's own revision when later validation data follows, with the signature vectors under policy 8`, so no commit has a red engine suite.

### Task CU-SE4: Engine signature vectors under policy 8 (about 0.25 day)

Runs inside CU-SE3, by the same worker, between CU-SE3 Step 5 and Step 7; CU-SE3 Step 8 commits its output. It has no commit of its own.

**Files:** `tooling/engine-conformance/vectors/signature/long-term.json`, `protection.json`, `validation-info.json`, `timestamp-field.json` (regenerated).

- [ ] **Step 1: Regenerate**

```bash
# (container)
pnpm --filter @embedpdf/tooling-engine-conformance run signature-ltv
pnpm --filter @embedpdf/tooling-engine-conformance run signature-protection
for f in $(git diff --name-only -- tooling/engine-conformance/vectors/signature/); do
  diff <(git show HEAD:$f | jq -S 'walk(if type=="object" and has("policyVersion") then .policyVersion=8 else . end)') <(jq -S . $f)
done
```
Each vector case sits on one line, so a line diff cannot tell a `policyVersion` change from a `verdict` change on the same line; this compares the JSON with every old `policyVersion` set to 8. Expected: the four files change; the loop prints nothing. Any other line, a moved `verdict` in `long-term.json` above all, is a finding: stop, write it in the CU-SE4 report, and ask.
- [ ] **Step 2: Run** `cargo test -p epdf-engine --test signature_ltv --test signature_protection`. Expected: PASS. Leave the generator's "policy 5" text (`tooling/engine-conformance/src/generate-signature-ltv-vectors.ts:15`, `:375`) unless the regenerated description changed.
- [ ] **Step 3: No commit here.** CU-SE3 Step 8 commits the four files with the code.

### Task CU-SE5: Signing a file that ends at `%%EOF` (about 0.25 day)

**Files:**
- Modify: `crates/epdf-engine/tests/signature_sign.rs` (two tests beside the fixture opener at `:969-976`)
- Modify: `crates/plugins/signature/src/ffi/records.rs:201` (doc comment, map-runtime §3)

- [ ] **Step 1: Write the two tests** with helpers `fn is_line_ending(byte: u8) -> bool` (`0x0a` or `0x0d`) and `fn without_last_line_ending(bytes: &[u8]) -> Vec<u8>`, which panics with `the fixture must end in "%%EOF" and a line ending` when there was none or the bytes before it are not `%%EOF`. Fixture: `unsigned_sigfield.pdf` (field `sig`, text field `group.total`).
  - `a_file_that_ends_at_eof_with_no_line_ending_is_signed` (`// ts: packages/engine/core/src/conformance/runSignatureConformance.ts:908`): coverage `whole-revision`, `revisionIndex` 1; the download keeps the source as its prefix and the next byte is a line ending; reopened, 2 revisions.
  - `a_saved_edit_of_such_a_file_keeps_its_revisions_and_is_signed_after` (`:944`): `forms.setValue` on `group.total` to `saved`, download, reopen (2 revisions), sign (`revisionIndex` 2).
- [ ] **Step 2: See them fail on the old library.** `PDF_RUNTIME_LIB_DIR=/workspaces/pdfium/lib-4e1acb1cf cargo test -p epdf-engine --test signature_sign -- eof such_a_file`. Expected: FAIL at the revision count (the `4e1acb1cf` library, copied there by CU-C1 Step 5 before its fetch).
- [ ] **Step 3: Run on the pinned library** (CU-C1 Step 5): `cargo test -p epdf-engine --test signature_sign`. Expected: PASS. If it fails, trace `assert_sealed_signature` (`crates/epdf-engine/src/features/signature/mutator.rs:752-753`) for a revision that ends exactly at `%%EOF`.
- [ ] **Step 4: Change the doc comment** at `crates/plugins/signature/src/ffi/records.rs:201` from "just past the revision's `%%EOF` line ending" to "just past the line ending after `%%EOF`, or just past `%%EOF` when the file ends there".
- [ ] **Step 5: Commit** `test(epdf-engine): sign a file that ends at %%EOF with no line ending`.

### Task CU-SE6: A decode budget above 32 bits (about 0.1 day)

**Files:** `crates/epdf-engine/tests/attachment_reader.rs` (beside the budget case at `:247-265`).

- [ ] **Step 1: Write** `a_decode_budget_reads_the_full_64_bit_limit` (`// ts: packages/engine/main/test/attachments.test.ts:118`, buffer half only; the `file` half is a server path, not applicable). Build a 65,536-byte `/FlateDecode` file in the test as a hand-written zlib stream of stored blocks (header `78 01`, two stored blocks, Adler-32 trailer), since `epdf-engine` has no deflate crate. Asserts: a limit of `size - 1` is `PayloadTooLarge` with `details == json!({"limit": size - 1})`; a limit of `size` reads 65,536 bytes; a limit of `2^32 + 1` reads them too.
- [ ] **Step 2: Run** `cargo test -p epdf-engine --test attachment_reader`. Expected: PASS at once: Rust already types the budget as `u64` (map-sig-engine §2.9); the test guards it. If the last assertion fails, the bug is real: stop and report.
- [ ] **Step 3: Commit** `test(epdf-engine): a decode budget above 32 bits is read whole`.

### Task CU-SA1: Anchor types, OIDs and the wider trust port (about 0.75 day)

**Files:**
- Modify: `crates/plugins/signature-core/src/oids.rs`, `trust.rs:27-42`, `lib.rs`
- Create: `crates/plugins/signature-core/src/anchors.rs` (types only in this task), and `qualification.rs` if the §3.4 types go there (types only)

**Interfaces:**
- Produces: the twelve OIDs of map-sig A §3.9 verbatim (`CERTIFICATE_POLICIES = "2.5.29.32"` through `EMAIL_ADDRESS = "1.2.840.113549.1.9.1"`, `COUNTRY_NAME = "2.5.4.6"` among them); in `anchors.rs` the types of map-sig A §3.1 (`TrustUse`, `FromAList`, `TrustSource` with kinds `app`, `eu-trusted-list`, `adobe-approved`, `adobe-eu`, `trust-list`, `other`, `TrustAnchor`, `TrustRestriction`, `TrustRequest`, `TrustAnchors` with a `pub(crate) unconfigured: Option<String>` skipped in JSON, `TrustSourceGap`, `GapReason`, `TrustProblem`, `TrustedCertificate`, `PortAnswer`) and `#[derive(Clone)] pub struct TrustCheck(Rc<u64>)`, the value taken from a static `AtomicU64` in `pub fn new() -> Self`, `PartialEq` by `Rc::ptr_eq`, `pub fn id(&self) -> u64` reading the value, and no derived `Hash` (the map's `#[derive(Hash)]`, `docs/superpowers/plans/2026-12-18-upstream-catchup/map-signature-plugins.md:157`, would hash the value, not the pointer; hash `id()` where a `Hash` is needed); `TrustPort` gains `fn trust_anchors(&self, request: &TrustRequest) -> Option<Promise<TrustAnchors>> { None }` and `fn qualification(&self, request: &QualificationRequest) -> Option<Promise<QualificationAnswer>> { None }` (map-sig A §3.2), with `QualificationRequest` and `QualificationAnswer` declared here with their whole type closure from map-sig A §3.4 (`SignerQualificationAnswer`, `AuthorityQualificationAnswer`, `QualifiedStatus`, `QualificationProblem`, `QualificationWarning`, `QualifiedFor`, `CertificateQualification` and the rest that the two reach), in `anchors.rs` or a types-only `qualification.rs`, so the trait compiles; CU-SA6 adds functions only. Every existing implementor keeps compiling.

- [ ] **Step 1: Write unit tests in `anchors.rs`**: `trust_source_json_keeps_upstreams_member_order` (each kind round-trips through JSON with the TS object-literal order), `trust_problem_and_gap_reason_are_kebab_case` (`none-configured`, `source-out-of-date`, `not-for-timestamping`, `out-of-date`, `not-understood`), `a_trust_check_equals_only_itself` (`TrustCheck::new() != TrustCheck::new()`, a clone equals its source, ids differ). Run `cargo test -p epdf-signature-core anchors`. Expected: FAIL (no module).
- [ ] **Step 2: Add the OIDs, the types with serde, the two trait members and `lib.rs` re-exports.**
- [ ] **Step 3: Run the shared signature command.** Expected: PASS, `epdf-plugin-signature` included (its `ForeignTrust`, `SlotTrust` and test ports compile unchanged).
- [ ] **Step 4: Commit** `feat(epdf-signature-core): trust anchors with uses and sources, and the wider trust port`.

### Task CU-SB1: Signers: country, certificate subject, holder name (about 1 day)

**Files:**
- Modify: `crates/plugins/signature-core/src/signers.rs` (`timestamp_authority_certificate` at `:293-305`, `build_self_signed_certificate` at `:314-326`, `certificate_common_name` at `:383-393`, `create_test_timestamp_authority` at `:446-456`), `der.rs` (a PrintableString writer; none exists), `harness.rs` (arms), `lib.rs`
- Modify: `tooling/plugin-conformance/src/suites/signature-core.ts` (signer cases), `tooling/plugin-conformance/vectors/core/signature-signers.json.zst` (regenerated)

**Interfaces:**
- Consumes: CU-SA1's name OIDs.
- Produces: `pub struct CertificateSubject { pub common_name, pub organization, pub organizational_unit, pub country, pub locality, pub email, pub serial_number: Option<String> }`; `pub fn certificate_subject(der: &[u8]) -> Result<CertificateSubject, Error>` (first attribute of each type, empty text is `None`, an error for bytes that are not a certificate); `pub fn holder_name_of(der: &[u8]) -> Result<Option<String>, Error>` (common name, else organization, else `None`); `certificate_common_name(der)` becomes `certificate_subject(der).map(|s| s.common_name)`; `country: Option<String>` on `timestamp_authority_certificate`, `build_self_signed_certificate` and `create_test_timestamp_authority(.., common_name: Option<String>, country: Option<String>)`, written as `SET { SEQ { OID 2.5.4.6, PrintableString } }` before the UTF8String CN in issuer and subject; `pub(crate) fn printable_string(text: &str) -> Vec<u8>` in `der.rs`. Consumed by CU-SA3 (`trusted_certificates` names) and CU-SA5 (`signerName`).

- [ ] **Step 1: Add the vector cases** to the signer suite: the six `certificateSubject` cases, one `certificateCommonName` and one `holderNameOf` of `U:packages/core/signature/test/signers/self-signed.test.ts` (names in map-sig B §4.2), and `signers-self-signed-country` checking the TBS bytes of a timestamp authority made with `country: 'DE'`. Run `pnpm --filter @embedpdf/tooling-plugin-conformance run vectors -- --only core/signature-signers && cargo test -p epdf-signature-core --test conformance signers_match_the_typescript`. Expected: FAIL; the harness has no `certificateSubject` arm.
- [ ] **Step 2: Add `printable_string`, the `country` parameters, `certificate_subject`, `holder_name_of`, and the harness arms `certificateSubject`, `holderNameOf` and the `country` option of `createTestTimestampAuthority`.** Update the callers of `certificate_common_name` (`crates/plugins/signature/src/write/sign.rs:17`, `:189`; `crates/plugins/signature-core/src/attach.rs:88`; `tests/timestamp.rs:20`, `:396`) only if the signature changed.
- [ ] **Step 3: Run the shared signature command, `cargo test -p epdf-signature-core --test conformance signers_match_the_typescript` and `vectors:check`.** Expected: PASS in the sense of the track header: `core/signature-signers.json` is current, and the only stale files are those CU-C2 listed for later tasks, named in the report.
- [ ] **Step 4: Commit** `feat(epdf-signature-core): a certificate's subject and holder name, and a country in self-signed certificates`.

### Task CU-SA2: The issuer index and path-search limits (about 2.5 days)

**Files:**
- Create: `crates/plugins/signature-core/src/issuers.rs` (replaces the graph at `crates/plugins/signature-core/src/trust.rs:419-575` and its PERF note at `:424-431`)
- Modify: `trust.rs` (`ChainEngine::verify` at `:715` returns the pkijs result code with its message), `Cargo.toml` (`unicode-normalization`, added with `cargo add -p epdf-signature-core unicode-normalization`)
- Create: `crates/plugins/signature-core/tests/path_limits.rs`, and the test issuer over the `rsa` crate (T-3; `rsa` is already a normal dependency in `crates/plugins/signature-core/Cargo.toml`) in `crates/plugins/signature-core/tests/common/issuer.rs`. An integration test links the library built without `cfg(test)` and sees only `pub` items, so the check counter on `SignatureChecks` is a `pub` `#[doc(hidden)]` item behind the existing default-on `harness` feature (same `Cargo.toml`); a host that turns it off with `default-features = false` does not see it

**Interfaces:**
- Produces: `pub const MAX_OFFERED_CERTIFICATES: usize = 1000;`, `MAX_ISSUER_CANDIDATES = 50`, `MAX_SIGNATURE_CHECKS = 1000`; `pub struct SearchLimitReached(pub String)`; `pub struct SignatureChecks` with `pub fn signed_by(&self, certificate: &Certificate, issuer: &Certificate) -> Result<bool, SearchLimitReached>` keyed by DER hex and SPKI hex; `pub struct OfferedCertificates` (`named`, `reached_from`, `could_have_issued`, `named_as_issuer_of`); `pub struct IssuerGraph` with `pub fn of(target, offered, checks) -> Result<IssuerGraph, SearchLimitReached>` and `pub fn path_to(target, anchor) -> HashMap<usize, usize>`; `fn signed_itself`, `fn same_name`, `fn name_key` (JSON of `[type, 'text', NFC(stringPrep(value))]` for the twelve text kinds, else `[type, 'bytes', hex]`), `fn key_identifier_of`, `fn authority_of`, `fn same_tbs`. Texts verbatim: `more than 1000 certificate signatures would have to be checked: too many to check`; `more than 50 certificates could have issued "<name>": too many to check`. Certificates are positions in a `pool: Vec<Certificate>`, as `trust.rs:404-417` already models them. All per map-sig A §3.5.

- [ ] **Step 1: Write the seven counting tests** in `path_limits.rs` with the test issuer (each `// ts: packages/core/signature/test/path-limits.test.ts:<line>`): `pkijs_is_handed_one_path_the_first_issuer_of_each_layer_in_the_order_offered` (`:247`), `sixteen_million_paths_the_one_that_holds_is_found_without_listing_them` (`:272`), `certificates_that_share_a_key_share_their_checks` (`:331`), `who_issued_whom_is_found_once_whatever_anchors_a_path_may_end_at` (`:371`), `more_than_1000_certificates_unknown_and_the_trust_port_isnt_asked` (`:506`), `a_chain_of_names_as_long_as_the_limit_is_followed_by_an_index_not_by_comparing_every_pair` (`:550`), `each_check_is_made_once_for_every_signature_of_the_document` (`:647`). Each asserts the counts upstream's spies assert, reading the `harness`-gated counter. Run `cargo test -p epdf-signature-core --test path_limits`. Expected: FAIL to compile (no `issuers` module).
- [ ] **Step 2: Write `issuers.rs`.**
- [ ] **Step 3: Feed `ChainEngine` from `IssuerGraph::path_to`, one anchor at a time, and return result codes; delete the old graph and its PERF note.**
- [ ] **Step 4: Run** `cargo test -p epdf-signature-core --test path_limits --test conformance`. Expected: `path_limits` PASS; `conformance` unchanged where outcomes are unchanged (the existing `signature-trust.json` cases still replay; CU-SA3 regenerates the file).
- [ ] **Step 5: Commit** `feat(epdf-signature-core): find issuers through an index, within fixed limits`.

### Task CU-SA3: Trust judged per anchor, use and limit (about 4 days)

**Files:**
- Modify: `crates/plugins/signature-core/src/trust.rs` (the top half: `:180-393`), `anchors.rs` (functions), `harness.rs` (`ScriptedTrust` at `:337-360` gains scripted `trustAnchors` and `qualification` members; `trustedCertificates` and `combineTrust` as harness functions; each request's `check` logged as an ordinal per call, `0` for the first check)
- Modify: `tooling/plugin-conformance/src/suites/signature-core.ts` (new suites at `:2028`, the TS adapter around `:713`), `fixtures/signature/fixtures.json` (extended)
- Create (vectors): `tooling/plugin-conformance/vectors/core/signature-anchors.json.zst`, `signature-paths.json.zst`; regenerate `signature-trust.json.zst`
- Modify: `crates/plugins/signature-core/tests/conformance.rs` (`anchors_match_the_typescript`, `path_limits_match_the_typescript`)

**Interfaces:**
- Consumes: CU-SA1 types, CU-SA2 graph, CU-SB1 `holder_name_of`.
- Produces: `TrustVerdict` gains `problem`, `trusted_through`, `gaps`; `pub struct HeldPath { path, asked: Option<Vec<Vec<u8>>>, source: TrustSource }`; `pub struct ChainJudgement { status, reason, path, without_issuer, problem, trusted_through, gaps, paths: Vec<HeldPath> }`; `validate_chain_among(cms, trust, at, known, checks: &SignatureChecks, trust_check: &TrustCheck, use: TrustUse) -> Result<ChainJudgement, Error>`; `validate_timestamp_authority(input: TimestampAuthorityInput) -> ChainJudgement`; `fn signing_purpose_problem(cert) -> Option<&'static str>` with `SIGNING_PURPOSES`; `FAILURE_RANK`; `judge_certificate`, `attempt_path`, `limit_problem`, `passed_limit_problem`, `policy_holds` (`ANY_POLICY = "2.5.29.32.0"`), `problem_of_code`, `name_and_key_of`; `pub async fn validate_certificate_path(certificate: &[u8], anchor: &[u8], intermediates: &[Vec<u8>], at: &str) -> Result<Option<Vec<Vec<u8>>>, Error>`; in `anchors.rs`, `pub fn trusted_certificates(entries: Vec<TrustedCertificate>) -> Result<Rc<dyn TrustPort>, Error>` (InvalidArg `trustedCertificates(): entry <index> holds no certificate that can be read: <message>`, details `{ field: 'certificate', index }`), `pub fn combine_trust(ports: Vec<Rc<dyn TrustPort>>) -> Rc<dyn TrustPort>`, `pub(crate) async fn anchors_for`, `pub(crate) async fn certificate_anchors_for`, `fn failed`. Every text verbatim from map-sig A §3.1 and §3.3.

- [ ] **Step 1: Extend the fixtures and write the vector cases.** Re-run the fixture generator for the new certificate kinds. In `signature-core.ts` add suite `core/signature-anchors.json` (one case per `it()` of map-sig A §4.1 outside `in a signed document`, and the five §4.2 cases) and `core/signature-paths.json` (the outcome cases of §4.3: `:346`, `:357`, `:422`, `:437`, `:461`, `:476`, `:506` outcome half, `:576` NFC and NFD, `:596`). Add the two `conformance.rs` tests. Regenerate only this task's three files, one `--only` per run (regenerating all of `core/` would also rewrite the document and long-term files that CU-SA4 and CU-SA5 own): `for f in core/signature-anchors core/signature-paths core/signature-trust; do pnpm --filter @embedpdf/tooling-plugin-conformance run vectors -- --only $f; done`, then `cargo test -p epdf-signature-core --test conformance -- anchors_match_the_typescript path_limits_match_the_typescript trust_matches_the_typescript`. Expected: FAIL; the new files mismatch, and `signature-trust.json` case `trust-anchors-reject` now reads `unknown` with problem `source-unavailable`.
- [ ] **Step 2: Write the anchor functions in `anchors.rs`.**
- [ ] **Step 3: Rewrite the top half of `trust.rs`**: `judge_certificate` in the order map-sig A §3.3 gives, `attempt_path` replacing the anchor-equals-target shortcut at `trust.rs:252-261`, the limits and restrictions, the purpose refusal, `validate_certificate_path`, `name_and_key_of` (reuse the TBS writer in `signers.rs`; validity 1950-01-01 to 9999-12-31T23:59:59Z, both GeneralizedTime as pkijs `Time({type: 1})` writes them).
- [ ] **Step 4: Grow the harness** with the scripted members and the two functions.
- [ ] **Step 5: Run the shared signature command, `vectors:check` and `replay:check`.** Expected: PASS in the sense of the track header: the anchors, paths and trust files current and replaying; `core/signature-document.json`, `signature-long-term.json` (CU-SA5, CU-SA4) and the two `plugins/` files (CU-SC4) may still be stale, each named in the report.
- [ ] **Step 6: Commit** `feat(epdf-signature-core): judge trust per anchor, use and limit, with sources that could not answer`.

### Task CU-SA4: The pool, long-term findings and filling (about 1.5 days)

**Files:**
- Modify: `crates/plugins/signature-core/src/revocation/pool.rs` (`ValidationPool` at `:42`, `read_validation_pool` at `:147`), `long_term.rs` (`:17-21`, `:90`, `:103`), `revocation/fill.rs`, `collect.rs:54` (the pool purpose only)
- Modify: suite cases; regenerate `signature-long-term.json.zst`

**Interfaces:**
- Consumes: CU-SE1's error (as engine JSON with `code: "PayloadTooLarge"`), CU-SA3 `HeldPath`, `TrustCheck`.
- Produces: `ValidationPool::new(store_limit: Option<String>)`, `pub store_limit: Option<String>`, `pub checks: SignatureChecks`; `read_validation_pool(doc, purpose: PoolPurpose)` with `enum PoolPurpose { Validate, Collect }`, where `Validate` turns a `PayloadTooLarge` read into a pool whose `store_limit` is the error message; `pub trait AskedPath { fn path(&self) -> &[Vec<u8>]; fn asked(&self) -> Option<&[Vec<u8>]>; }`; `pub struct PathsRevocation<'a, P>` and `paths_revocation(pool, paths, at, from)`; `LongTermInput.signer.held` and `ProvenTime { .., revocation_checked: bool, held: Vec<HeldPath> }`; the unasked gap `{ certificate, reason: 'no-answer', der }`; `fill_pool(.., trust_check)` over held paths. Per map-sig A §3.10 to §3.12. `long_term_verdict` stays as a thin wrapper over `long_term_findings`.

- [ ] **Step 1: Add the vector cases** of map-sig A §4.7 for `test/long-term.test.ts` (`describe('its own certificate trusted as it is')`, four cases) and `test/collect.test.ts` (`'a list is asked again with the fetched issuer, and its anchor then holds'`) to `core/signature-long-term.json`. Run `pnpm --filter @embedpdf/tooling-plugin-conformance run vectors -- --only core/signature-long-term` and `cargo test -p epdf-signature-core --test conformance trusted_timestamps_long_term_and_answers_match_the_typescript` (the replay of `core/signature-long-term.json`). Expected: FAIL.
- [ ] **Step 2: Implement the pool, the long-term changes and filling.**
- [ ] **Step 3: Run the shared signature command and `vectors:check`.** Expected: PASS in the sense of the track header: `core/signature-long-term.json` current and replaying; `core/signature-document.json` (CU-SA5, whose cases include the store-limit one of Review Focus 4) and the two `plugins/` files (CU-SC4) may still be stale, each named in the report.
- [ ] **Step 4: Commit** `feat(epdf-signature-core): every held path is asked about withdrawal, and a store past its limit is read as such`.

### Task CU-SA5: Judgements and verdicts (about 3 days)

**Files:**
- Modify: `crates/plugins/signature-core/src/judgement.rs` (`Judgement` at `:106-119`, `judge` at `:157`, `judge_token` at `:482`, `judgement_members` at `:560`), `verdict.rs` (`validate_signatures` at `:76`, `verify_timestamp_token` at `:162`, `modifications_of` at `:180`), `collect.rs` (the proposed-pool check)
- Modify: suite cases; regenerate `signature-document.json.zst`

**Interfaces:**
- Consumes: CU-SA4 pool; CU-SB1 `holder_name_of`; the engine's `restrictions[].own` (exists, `crates/epdf-engine/src/features/signature/analysis/types.rs:205`) and CU-SE1's store limit.
- Produces: `Judgement` gains `trust_problem`, `trusted_through`, `trust_gaps`, `held`, `revocation_answered`, `timestamp_held`; `Reading.certification`; `JudgedToken.{revocation_checked, held}`; `judge(readings, trust, pool, requested, trust_check)` as one newest-first loop; `proves_revision`; `certifies_as_sealed(snapshot, signature, analysis)`; `pub async fn validate_with_pool(doc, options, proposed: Option<ValidationPool>, check: Option<&dyn Fn(&Reading, &LongTermFindings) -> Result<(), Error>>) -> Result<Value, Error>`; verdict JSON members in the TS object-literal order of `U:packages/core/signature/src/verdict.ts:375-410` (`trustProblem`, `trustedThrough`, `trustGaps`, `path`, `signerName`, `revocationAnswered`, `persistedSummary`, `invalidationPredicted`, `shownSummary`, then `qualification` as `null` until CU-SA6, which runs next); `revoked` makes a summary `invalid` whatever the trust. Texts per map-sig A §3.6 and §3.7 (`NO_ISSUER` unchanged; `"<name>" is trusted as it is, and the certificate that issued it isn't at hand, so nobody was asked whether it was withdrawn`).

- [ ] **Step 1: Confirm the analyze reply carries `restrictions[].own`** for an earlier-revision DocMDP signature (`cargo test -p epdf-engine --test signature_analyze -- --nocapture` and read one reply). If it does not, stop and report: CU-SA5 then needs an engine change first.
- [ ] **Step 2: Add the vector cases** to `core/signature-document.json`: the `in a signed document` cases of map-sig A §4.1 (`:912` to `:1768`), the `test/unsaved-edits.test.ts` cases of §4.6, and the `test/verdict.test.ts` cases of §4.7 (`document-a-store-past-its-limit-leaves-the-signer-and-both-kinds-of-timestamp-unchecked`, `...a-later-timestamped-signature-proves-an-earlier-revision-including-its-expired-timestamp`, `...a-covering-timestamp-cannot-prove-a-token-dated-after-it`, the six `who signed` cases); the fake document (`FakeDocumentSpec`, `signature-core.ts:500`) gains an `analyze` answer with `restrictions[].own` and a `readSecurityStore` that can reject with `PayloadTooLarge`. Run `pnpm --filter @embedpdf/tooling-plugin-conformance run vectors -- --only core/signature-document` and `cargo test -p epdf-signature-core --test conformance`. Expected: FAIL.
- [ ] **Step 3: Rework `judgement.rs`.**
- [ ] **Step 4: Rework `verdict.rs`** (`validate_signatures` calls `validate_with_pool(doc, options, None, None)`; filling also requires `pool.store_limit.is_none()`; `persisted` analysis only for a working-copy basis; `invalidationPredicted = summary == invalid && persisted != invalid`).
- [ ] **Step 5: Rework `collect.rs`** to check the proposed pool before writing (`failure_of` texts compared with `U:packages/core/signature/src/collect.ts:194-216`).
- [ ] **Step 6: Run the shared signature command, `vectors:check` and `replay:check`.** Expected: every `core/` file current and replaying (from here on the full `core/` check must pass); only the two `plugins/` files (CU-SC4) may be stale, named in the report.
- [ ] **Step 7: Commit** `feat(epdf-signature-core): verdicts name the signer, the source that vouched and what a save would do`.

### Task CU-SA6: Qualified status (about 2.5 days)

**Files:**
- Create: `crates/plugins/signature-core/src/qualification.rs` (or extend it, if CU-SA1 put the §3.4 types there)
- Modify: `anchors.rs` (`qualification_for`, the qualification arm of `combine_trust`), `judgement.rs` (`authority_qualification`), `verdict.rs` (`signer_qualification`), `harness.rs` (the five function cases below)
- Create (vectors): `core/signature-qualification.json.zst`; `conformance.rs` gains `qualification_matches_the_typescript`

**Interfaces:**
- Consumes: CU-SA1's §3.4 types (`QualificationRequest`, `QualificationAnswer` tagged by `use`, and their closure: `QualifiedStatus`, `QualificationProblem` 17 values, `QualificationWarning` 4 values, `QualifiedFor`, `CertificateQualification`, ...); CU-SA5's verdict members and its reworked `judgement.rs` and `verdict.rs`, which this task hooks into.
- Produces: functions only, plus any §3.4 type CU-SA1 did not need (`SignatureQualification`, `AuthorityAt`, `TimestampQualification` if absent); `problem` and `warnings` in host answers kept as `String` (upstream passes unknown values through; the vectors show it); `signature_qualification_of`, `timestamp_qualification_of`, `pub fn is_qualification_time(value: &Value) -> bool` (a hand-written matcher for `^(\d{4}-\d{2}-\d{2})(?:T\d{2}:\d{2}(?::\d{2}(?:\.\d+)?)?(?:Z|[+-]\d{2}:?\d{2}))?$` plus the round-trip check; the crate has no `regex`), `is_qualification_answer`, `failed_qualification`, `unknown_qualification`, `agreed_qualification`. Texts: `qualification() answered for <use>`, `qualification() returned a malformed or inconsistent answer`.

- [ ] **Step 1: Write the cases** of map-sig A §4.4 into `core/signature-qualification.json`: the fifteen function cases (`:119` to `:349`, exposing the five functions to the harness from `src/qualification`), the port scenarios (`:382`, `:405`, `:462`, `:501`), the `validateCertificatePath()` scenarios (`:514`, `:525`, `:534`, `:572`) and the `in the verdict` scenarios (`:702` to `:1001`, which need CU-SA5's verdict members). Run `pnpm --filter @embedpdf/tooling-plugin-conformance run vectors -- --only core/signature-qualification` and `cargo test -p epdf-signature-core --test conformance qualification_matches_the_typescript`. Expected: FAIL.
- [ ] **Step 2: Write `qualification.rs`.**
- [ ] **Step 3: Hook it into the verdicts** (`signer_qualification` only when the port has `qualification`, the reading is not a document timestamp and parsed; `authority_qualification` with `stampedAt` the token's `genTime` as ISO) and into `combine_trust`.
- [ ] **Step 4: Run the shared signature command and `vectors:check`.** Expected: every `core/` file current and replaying; only the two `plugins/` files (CU-SC4) may be stale, named in the report.
- [ ] **Step 5: Commit** `feat(epdf-signature-core): say whether a signature, seal or timestamp is qualified, when a source answers`.

### Task CU-SA7: The document verdict (about 0.75 day)

Runs after CU-SA6: its document cases (`:321`, `:327`, `:371`) run validation and read `persistedSummary`, `shownSummary` and `invalidationPredicted`, which CU-SA5 adds.

**Files:**
- Create: `crates/plugins/signature-core/src/document_verdict.rs`, `crates/plugins/signature-core/tests/document_verdict.rs`
- Modify: `lib.rs` (root exports), suite function cases

**Interfaces:**
- Consumes: CU-SA5's verdict members.
- Produces: `pub fn shown_summary_of(summary: &str, persisted: &str) -> &'static str` (`WORST_FIRST = [invalid, indeterminate, valid-untrusted, valid]`); `pub fn document_verdict(verdicts: &[Value]) -> Option<Value>` giving `{ summary, persistedSummary, shownSummary, invalidationPredicted, decidedBy, coverage: { last, complete }, certification }` (`LINES_WORST_FIRST = [invalid, indeterminate, invalid-once-saved, valid-untrusted, valid]`; ties go to the one signed earlier; a null revision index is never earlier). Consumed by CU-SC1 and CU-SC3.

- [ ] **Step 1: Write the tests**: the function cases of map-sig A §4.5 (`:122`, `:134`, `:138`, `:182`, `:195`, `:211`, `:225`, `:242`) and the document cases (`:321`, `:327`, `:371`) as vectors, and in `tests/document_verdict.rs` the exhaustive `every_combination_of_one_to_three_signatures_reads_what_its_worst_signature_reads` (`// ts: packages/core/signature/test/document-verdict.test.ts:155`) looping over the same combinations. Run `cargo test -p epdf-signature-core --test document_verdict`. Expected: FAIL to compile.
- [ ] **Step 2: Write `document_verdict.rs` and export it.**
- [ ] **Step 3: Run** `cargo test -p epdf-signature-core --test document_verdict --test conformance` and `vectors:check`. Expected: PASS for every `core/` file; only the two `plugins/` files (CU-SC4) may be stale, named in the report.
- [ ] **Step 4: Commit** `feat(epdf-signature-core): one verdict for the whole document`.

### Task CU-SC1: Document verdict and pending state in the plugin model (about 0.5 day)

**Files:**
- Modify: `crates/plugins/signature/src/model.rs` (`SignatureState` at `:21-28`, `set_verdicts` at `:73`, `newly_invalidated` at `:109`, `from_json` at `:33`, `same()` at `:61`), `read/signatures.rs`, `harness.rs` (arms and the function table at `:791`)
- Modify: `tooling/plugin-conformance/src/suites/signature-plugin.ts` (function cases at `:2563-2591`)

**Interfaces:**
- Consumes: CU-SA7.
- Produces: `SignatureState { verdicts, document_verdict: Option<Rc<Value>>, verdicts_pending: bool, validation_failed: bool, target, busy }`, printed in that order; `pub fn set_verdicts(state, verdicts: Option<Rc<Value>>, document_verdict: Option<Rc<Value>>) -> Rc<SignatureState>` (unchanged only when both are the same objects and neither flag is set; else sets both and clears both flags); `pub fn mark_verdicts_pending(state) -> Rc<SignatureState>`; `pub fn mark_validation_failed(state) -> Rc<SignatureState>`; `newly_invalidated` keeps a verdict only when `invalidationPredicted` is truthy; `get_document_verdict()`, `has_pending_verdicts()`, `has_validation_failed()`; harness arms `getDocumentVerdict`, `hasPendingVerdicts`, `hasValidationFailed` (map-sig C §2.4, §2.5).

- [ ] **Step 1: Write the tests**: unit tests in `model.rs` `newly_invalidated_names_only_the_verdicts_unsaved_edits_turned_invalid` (`// ts: packages/plugin/signature/test/model.test.ts:80`) and `newly_invalidated_leaves_out_a_signature_that_is_invalid_in_the_loaded_file` (`:93`); function cases `set-verdicts` (now `[S0, [], null]`), `mark-verdicts-pending` (from `S0`, from pending, from failed), `mark-validation-failed` (from `S0`, with verdicts and nothing pending, with verdicts and pending), `set-verdicts-clears-flags`, `newly-invalidated-*`. Run `cargo test -p epdf-plugin-signature model`. Expected: FAIL.
- [ ] **Step 2: Implement.**
- [ ] **Step 3: Run** `cargo test -p epdf-plugin-signature model && pnpm --filter @embedpdf/tooling-plugin-conformance run vectors && cargo test -p epdf-plugin-signature --test conformance`. Expected: PASS for the function cases; scenario traces may stay stale until CU-SC4.
- [ ] **Step 4: Commit** `feat(epdf-plugin-signature): document verdict and pending or failed checks in the model`.

### Task CU-SC2: `validationRevocation` and `timestampTrust` settings (about 0.5 day)

**Files:** `crates/plugins/signature/src/contract.rs` (`:106-133`, `:143-151`, `:388-390`), `services/settings.rs` (`encode` `:143-168`, `decode` `:170-186`, `defaults_json` `:188-198`, `named_handles`, `release_unnamed`), `lib.rs:109`, `services/authority.rs:64`, `harness.rs` (`config_of` `:337-373`, `changes_of` `:379-406`).

**Interfaces:**
- Produces: `SignatureSettings.validation_revocation: Option<Rc<dyn RevocationSource>>`, `timestamp_trust: Option<Rc<dyn TrustPort>>`; `SignatureConfig` gains both as `Option<Option<_>>`; `SignatureValidatedEvent { verdicts: Value, document_verdict: Value }`; defaults print `"validationRevocation": null` after `revocation` and `"timestampTrust": null` after `trust`; `whole: ["signingKey", "timestampAuthority", "revocation", "validationRevocation", "trust", "timestampTrust"]`; `timestamp_trust()` returns `timestamp_trust` when set (asking `is_set()` on a slot), else `trust`.

- [ ] **Step 1: Write** `a_complete_settings_object_can_omit_timestamp_trust_and_validation_lookups` (`// ts: packages/plugin/signature/test/sync/validation.test.ts:99`) in `tests/validation.rs` and a `tests/behavior.rs` case `timestamp_trust_falls_back_to_trust`. Run `cargo test -p epdf-plugin-signature --test validation --test behavior`. Expected: FAIL.
- [ ] **Step 2: Implement.**
- [ ] **Step 3: Run** `cargo test -p epdf-plugin-signature`. Expected: PASS.
- [ ] **Step 4: Commit** `feat(epdf-plugin-signature): validationRevocation and timestampTrust settings`.

### Task CU-SC3: Invalidate at once, recheck on a trust change, publish only current checks (about 1.5 days)

**Files:** `crates/plugins/signature/src/sync/validation.rs` (`judge` `:97-128`, `publish` `:131-139`, `validate_raw` `:145-165`, `validate_in_background` `:173-200`, `Validator` `:35`), `sync/signatures.rs` (delete `WORKING_COPY_EDITS` and `VALIDATION_DATA_ADDED` at `:39-50`; the `changed` arm `:280-292`; `connect_signatures` `:345-358`), `controller.rs` (`connect` order), `tests/validation.rs` (fake verdict helper at `:45-56`), `tests/behavior.rs`.

**Interfaces:**
- Consumes: CU-SC1, CU-SC2, CU-SA7, CU-SA5 `ValidateOptions.revocation`.
- Produces: `struct Judgement { verdicts: Rc<Value>, document_verdict: Option<Rc<Value>> }`; on the core, `input_version: Cell<u64>`, `running: Cell<u32>`; `fn judge`, `fn can_publish(&self, until: Option<&str>, judged_under: u64) -> bool`, `fn publish(&self, judgement: &Judgement, judged_under: u64)`, `fn check(&self, options, commit) -> Promise<Rc<Value>>`, `fn invalidate(&self) -> bool`, `pub(crate) fn connect_validation(&self) -> Result<(), Error>`; `struct CheckRevocation { source, trust, signal, cap: Weak<Core> }` implementing `RevocationSource`, failing with `const VALIDATION_SETTINGS_CHANGED: &str = "signature validation settings changed or the check ended"` when the signal aborted, the document closed, or either setting changed by `Rc::ptr_eq`; `REVALIDATE_DELAY_MS = 300` unchanged; the closed-check message `the document closed during validate()` unchanged; background failures log `[signature] validation failed:`. Per map-sig C §2.7 to §2.9. `Validator` passes `ValidateOptions.revocation` through.

- [ ] **Step 1: Port the twenty remaining `validation.test.ts` cases** of the map-sig C §2.9 table (all but `:99`, done in CU-SC2) into `tests/validation.rs`, snake-cased with `// ts:` lines, and `does_not_warn_about_a_signature_that_is_invalid_in_the_loaded_file` (`// ts: packages/plugin/signature/test/signature.test.ts:2113`) into `tests/behavior.rs`. The eleven existing twins (`tests/validation.rs:199-373`) gain `persistedSummary` and `invalidationPredicted` in their fake verdicts. Run `cargo test -p epdf-plugin-signature --test validation --test behavior`. Expected: FAIL.
- [ ] **Step 2: Rewrite `sync/validation.rs`.**
- [ ] **Step 3: Change `sync/signatures.rs` and `controller.rs`** (validate only on load; every document event but `signatures.prepared` and `signatures.cancelled` calls `revalidate_soon` when a field is signed, with upstream's comment; `validation.connect()` before `signatures.connect()`).
- [ ] **Step 4: Run** `cargo test -p epdf-plugin-signature --test validation --test behavior`. Expected: PASS.
- [ ] **Step 5: Commit** `fix(epdf-plugin-signature): invalidate at once, recheck on a trust change, publish only current checks`.

### Task CU-SC4: Plugin vectors (about 1 day)

**Files:** `tooling/plugin-conformance/src/suites/signature-plugin.ts`, `vectors/plugins/signature.json.zst`, `signature-functions.json.zst`, `crates/plugins/signature/tests/validation_engine.rs`.

- [ ] **Step 1: Add the scenarios** `trust-change-marks-pending-and-rejudges`, `validation-revocation-opt-in`, `timestamp-trust-for-a-seal` (`// ts: packages/plugin/signature/test/signature.test.ts:1349`), `document-verdict-on-validated`, `retry-after-a-failed-check`; and in `validation_engine.rs` `checks_a_signed_file_on_open_when_the_app_provides_a_validation_source` (`// ts: packages/plugin/signature/test/signature.test.ts:2240`) and `uses_only_the_opt_in_validation_source_for_a_signed_file_and_leaves_the_file_untouched` (`packages/plugin/signature/test/signature.test.ts:2254`; `revocation` is never asked and nothing is written through `addValidationInfo`). Run `pnpm --filter @embedpdf/tooling-plugin-conformance run vectors && cargo test -p epdf-plugin-signature --test conformance --test validation_engine`. Expected: the new cases pass or fail only where the Rust differs; fix the Rust, never the vectors.
- [ ] **Step 2: Read every changed existing trace** (`validate-and-the-invalidation-edge`, `document-events`, `nothing-signed-is-never-re-judged`, `background-failures-are-reported`, the `getSettings` prints, the `onValidated` payloads) and record in the CU-SC4 report that each change is one map-sig C §4 names.
- [ ] **Step 3: Run** `pnpm --filter @embedpdf/tooling-plugin-conformance run vectors:check && cargo test -p epdf-plugin-signature`. Expected: PASS.
- [ ] **Step 4: Commit** `test(epdf-plugin-signature): vectors for trust changes, opt-in lookups and the document verdict`.

### Task CU-SC5: Trust ports with uses and sources cross to the Rust plugin in the browser (about 1 day)

Fixes the first bug of Review Focus 3: `ScriptedTrust` (`crates/plugins/signature/src/harness.rs:228-245`) reads only `anchors` and `timestampAnchors`.

**Files:**
- Modify: `crates/plugins/signature/src/harness.rs` (`ScriptedTrust`, `config_of`, `changes_of`; a `$trust` description decoder)
- Modify: `packages/core-wasm/src/redirect/plugin-signature.ts` (`trustedCertificates` and `combineTrust` become factories returning `{"$trust": {"kind": "certificates", "entries": [...]}}` and `{"$trust": {"kind": "combine", "ports": [...]}}`, so only leaf ports cross as `$fn`), `packages/core-wasm/src/proxy.ts` (a check id maps to one fresh `{}` kept until that check's promise settles)
- Modify: `tooling/plugin-conformance/src/suites/signature-plugin.ts` (scenario `trusted-certificates-reach-the-plugin`)
- Create: `packages/core-wasm/test/signature-trust.test.ts`

**Interfaces:**
- Consumes: CU-SA1 `TrustRequest`, `TrustCheck::id`; CU-SA3 `trusted_certificates`, `combine_trust`.
- Produces: `ScriptedTrust` gains `trust_anchors: Option<Callback>` and `qualification: Option<Callback>`; a request crosses as `{ use, at, atKind, check: <u64>, certificate: {$bytes}, candidates: [{$bytes}] }`.

- [ ] **Step 1: Write the failing tests.** Vector scenario `trusted-certificates-reach-the-plugin`: a JS port with only `trustAnchors` (its `anchors` answers `[]`) vouches for the fixture root; `validate()` reads `valid` with `trustedThrough.name` the app's name. Vitest in `signature-trust.test.ts`: `trustedCertificates() vouches through the Rust plugin, named by the app`, `combineTrust() with nothing configured reads none-configured, not no-path`, `every request of one check carries the same check object, and the next check another`. Run `pnpm --filter @embedpdf/tooling-plugin-conformance run vectors && cargo test -p epdf-plugin-signature --test conformance`, and `pnpm --filter @embedpdf/core-wasm build:wasm && cd packages/core-wasm && npx vitest run signature-trust`. Expected: FAIL; the verdict reads `unknown`.
- [ ] **Step 2: Grow `ScriptedTrust` and the request encoding; decode `$trust` descriptions into `trusted_certificates` and `combine_trust` ports.**
- [ ] **Step 3: Redirect the two factories and map check ids in `core-wasm`.**
- [ ] **Step 4: Run** the two Step 1 commands, `npx vitest run -c vitest.gc.config.ts`, `pnpm run typecheck`, and `CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER=wasm-bindgen-test-runner cargo test -p epdf-web --target wasm32-unknown-unknown --test '*'`. Expected: PASS.
- [ ] **Step 5: Commit** `feat(epdf-plugin-signature): trust ports with uses and sources cross to the Rust signature plugin` (the change is in `crates/plugins/signature` and `packages/core-wasm`, none in `crates/epdf-web`).

### Task CU-SC6: UniFFI verdict, document verdict and qualification records (about 1.5 days)

Runs after CU-SC1 and CU-SC2: its handle members call CU-SC1's model functions, and its settings, config and `Validated` event map CU-SC2's contract fields and `SignatureValidatedEvent`.

**Files:** `crates/plugins/signature/src/ffi/records.rs` (`SignatureVerdict` at `:644-672`, `SignatureTimestampVerdict` at `:687`, `SignatureEvent::Validated` at `:1204-1207`), `ffi/mod.rs` (`SignatureConfig` at `:102-125`, `SignatureHandle` beside `verdicts()` at `:228`), `ffi/settings.rs:4-48`, `tests/ffi.rs`, `tests/ffi_settings.rs`.

**Interfaces:**
- Consumes: CU-SC1 `get_document_verdict`, `has_pending_verdicts`, `has_validation_failed`; CU-SC2 `validation_revocation`, `timestamp_trust`, `SignatureValidatedEvent.document_verdict`.
- Produces (UniFFI): `SignatureVerdict` gains `signer_name`, `persisted_summary`, `invalidation_predicted`, `shown_summary`, `trust_problem`, `trusted_through`, `trust_gaps`, `path: Option<Vec<Vec<u8>>>`, `revocation_answered`, `qualification`; `SignatureTimestampVerdict` gains the six trust and qualification members; enums `SignatureTrustProblem`, `SignatureTrustGapReason`, `SignatureQualifiedStatus`; `enum SignatureTrustSource` (tag `kind`, with a hand-written `Deserialize` so an unknown kind reads as `Other { name }`, since `serde(other)` needs a unit variant); records `SignatureTrustSourceGap`, `SignatureQualification`, `SignatureTimestampQualification`, `SignatureDocumentCoverage`, `SignatureDocumentVerdict`; `SignatureEvent::Validated { verdicts, document_verdict: Option<SignatureDocumentVerdict> }`; `SignatureHandle::{document_verdict, has_pending_verdicts, has_validation_failed}`; `SignatureSettings.{has_validation_revocation, has_timestamp_trust}`, `SignatureSettingsPatch.{validation_revocation, clear_validation_revocation}`, `SignatureConfig.validation_revocation`. Every new member `#[serde(default)]` or `Option`. Exact shapes in map-sig C §7.1.

- [ ] **Step 1: Write** `tests/ffi.rs` cases `a_verdict_carries_its_trust_source_gaps_and_path`, `an_unknown_trust_source_kind_reads_as_other`, `the_document_verdict_reads_through_the_handle`, `validated_carries_the_document_verdict`, and `tests/ffi_settings.rs` `validation_revocation_sets_and_clears`. Run `cargo test -p epdf-plugin-signature --test ffi --test ffi_settings`. Expected: FAIL.
- [ ] **Step 2: Implement.**
- [ ] **Step 3: Run the two tests, then the C# bindings build** (`cargo rustc -p epdf-viewer-host --release --locked --crate-type cdylib && bash platforms/dotnet/generate-bindings.sh`). Expected: PASS; no UniFFI enum variant is named like its field type.
- [ ] **Step 4: Commit** `feat(epdf-plugin-signature): verdict, document verdict and qualification records for host apps`.

### Task CU-SC7: Native trust sources, timestamp trust, and a recheck when trust is set (about 1.5 days)

Fixes the second bug of Review Focus 3: `ViewerHost::set_signature_trust` only writes the slot (`crates/epdf-viewer-host/src/lib.rs:701-703`), and the plugin's `trust` setting never changes value, so upstream's recheck on a trust change never fires on native.

**Files:** `crates/plugins/signature/src/ffi/ports.rs` (beside `SignatureTrust` at `:114-120`, `SignatureTrustSlot` at `:126`, `ForeignTrust` `:171-180`, `SlotTrust` `:189-204`), `crates/plugins/signature/src/ffi/mod.rs:135`, `crates/epdf-viewer-host/src/lib.rs:701-703`, `session.rs:18-25` (`SignatureSlots` gains `timestamp_trust`), `tests/viewer_host.rs`.

**Interfaces:**
- Produces (UniFFI): `enum SignatureTrustUse { Signatures, Certification, Timestamps }`; records `SignatureTrustRequest { use_, at, at_kind, check: u64, certificate, candidates }`, `SignatureTrustAnchor`, `SignatureTrustPeriod`, `SignatureTrustAnswer`, `SignatureTrustedCertificate`; the foreign trait `SignatureTrustProvider { fn trust_anchors(&self, request: SignatureTrustRequest, completion: Arc<SignatureTrustCompletion>); }` with the completion over `ForeignSettle`; the opaque `SignatureTrustPort` (holds a `Send` description and builds its `Rc<dyn TrustPort>` per registration on the kernel thread); `trusted_certificates(entries) -> Result<Arc<SignatureTrustPort>, ViewerError>` (InvalidArg text of CU-SA3), `combine_trust(ports) -> Arc<SignatureTrustPort>`, `foreign_trust(provider) -> Arc<SignatureTrustPort>`, and a constructor `SignatureTrustPort::from_trust(trust: Arc<dyn SignatureTrust>)` so a wrapper can route the legacy trait through a port. How a port reaches the plugin: `SignatureTrustSlot` holds `Option<TrustSlotValue>` with `enum TrustSlotValue { Legacy(Arc<dyn SignatureTrust>), Port(Arc<SignatureTrustPort>) }`, and `SlotTrust` answers from either arm; `ViewerHost::set_signature_trust` keeps its type (`Option<Arc<dyn SignatureTrust>>`, writing `Legacy`) so no wrapper breaks, and the new `ViewerHost::set_signature_trust_port(port: Option<Arc<SignatureTrustPort>>)` and `ViewerHost::set_signature_timestamp_trust(port: Option<Arc<SignatureTrustPort>>)` write `Port` into the trust slot and the new timestamp slot. Each wrapper gains one setter for ports. The old `SignatureTrust` keeps working as every anchor, every use, `source: app`. Map-sig C §7.2 calls the foreign trait `SignatureTrustSource`, which collides with the CU-SC6 enum of that name; it is `SignatureTrustProvider` here.
- Native verdicts carry `qualification: None` (T-1).

- [ ] **Step 1: Write the failing tests** in `tests/viewer_host.rs`: `setting_signature_trust_marks_verdicts_pending_and_checks_again` (validate a signed fixture with no trust; set trust to the fixture root; `has_pending_verdicts()` is true at once; then a `Validated` event arrives whose verdict is `valid` with `trusted_through` named), `setting_timestamp_trust_checks_again`, `trusted_certificates_names_the_source_that_vouches`, `a_foreign_trust_provider_is_asked_with_the_request`. Run `cargo test -p epdf-viewer-host --test viewer_host trust` (the filter `signature` would match only the first of the four). Expected: FAIL; no `Validated` event follows the trust change.
- [ ] **Step 2: Add the trust port records, trait, constructors, `TrustSlotValue` and the second slot.**
- [ ] **Step 3: Make `set_signature_trust`, `set_signature_trust_port` and `set_signature_timestamp_trust` post to the kernel thread** and call `update_settings(SignatureConfig { trust: Some(Some(Rc::new(SlotTrust(slot)))), .. })` (and `timestamp_trust` likewise) with a fresh `Rc`, so the settings store sees a new value and fires `onSettingsChanged`.
- [ ] **Step 4: Run** `cargo test -p epdf-viewer-host --test viewer_host trust`, `cargo test -p epdf-viewer-host` and the C# bindings build. Expected: PASS.
- [ ] **Step 5: Commit** `feat(epdf-viewer-host): trust sources with uses, timestamp trust, and a recheck when trust is set`.

### Task CU-SA8: Close the signature port (about 1.5 days)

**Files:** `crates/plugins/signature-core/README.md` (what ports now, the pkijs behaviour the vectors pin, the new deviations: `TrustCheck` as an id across the FFI, `problem` and `warnings` kept as strings, the sorted `unwritten_objects_to_read`), `docs/research/upstream-catchup-2026-12-18/decisions.md`, the coverage file `rust-coverage` writes.

- [ ] **Step 1: Mutation pass.** `scripts/mutants.sh -p epdf-signature-core --test-package epdf-signature-core --file src/trust.rs`, then the same for `src/issuers.rs`, `src/anchors.rs`, `src/qualification.rs`, `src/document_verdict.rs`. Expected: every surviving mutant gets a test or a line in the README's mutation section saying why it survives.
- [ ] **Step 2: Coverage.** `pnpm --filter @embedpdf/tooling-plugin-conformance run rust-coverage`, then `run rust-coverage:check`. Expected: PASS.
- [ ] **Step 3: Update the README and `decisions.md`; run `cargo clippy -p epdf-signature-core -p epdf-plugin-signature --all-targets -- -D warnings`.** Expected: clean.
- [ ] **Step 4: Commit** `docs(epdf-signature-core): what the trust catch-up ports, and where it differs`.

**CU-S done when:** every test named above passes, `vectors:check` and `replay:check` pass, the engine vectors changed only in `policyVersion`, and Review Focus 3 to 5 each have their tests.

---

### Task CU-C8: Integration (about 1.5 days)

**Files:**
- Create: `docs/research/upstream-catchup-2026-12-18/reports/CU-C8.md`
- Modify (only on a found fix): `packages/rust-viewer-bundle/src/index.ts`, `types/index.d.ts` (export `trustedCertificates` and `combineTrust`)

- [ ] **Step 1: Merge the signature branch.** On `research/catchup-2026-12-18-plugins` at CU-C7's tip: `git merge --no-ff research/catchup-2026-12-18-signature`. The expected overlaps, each resolved by keeping both sides: `crates/epdf-viewer-host/src/lib.rs` and `session.rs` (sync's identity, order and connector against CU-SC7's trust slots and setters); `crates/epdf-engine/src/host.rs` and `error.rs` (CU-SE1's doc comments against CU-C4a, CU-C4b and CU-C4d); `crates/epdf-engine/tests/common/mod.rs` (CU-SE3's and CU-C4d's `pub mod` lines); `docs/research/upstream-catchup-2026-12-18/decisions.md` (both tracks); `Cargo.lock` (CU-SA2's `unicode-normalization`). Any other conflict is a finding. Then run CU-C1 Step 4's lockfile check again. Commit message: `merge: the 2026-12-18 signature trust port`.
- [ ] **Step 2: Run the 12-14 integration rows** against the starting tip: `cargo test --workspace`, engine `:check`, `vectors:check`, `replay:check`, `coverage:check`, `test:harness`, `typecheck`, `packages/**` tests, `core-wasm` vitest and `test:gc`, `epdf-web`, `epdf-node`. Expected: nothing worse than the start.
- [ ] **Step 3: Build `packages/rust-viewer-bundle` and drive `rust-kernel-eval` in headless Chromium in the container** (`pnpm --filter @mfb/embedpdf-rust-viewer build:all && pnpm --filter @mfb/embedpdf-rust-viewer typecheck`). Sync: open with `serverSync()` against a stub server in the page, edit, see `pending()` hold it, answer it, refuse one and watch the annotation return; open with IndexedDB storage, reload mid-edit, see the checkpoint restore. Extend the copied `docs/research/upstream-catchup-2026-12-18/scripts/cu-c8/two-tab/two-tab.sh`. Signatures (map-sig C §6.4): the status bar is off with `signatures: true` and on with `'signatures.statusBar': true`; an edit hides the bar's verdict until the recheck; a failed check shows "Validation failed" and "Try again" in the bar and the panel; `trustedCertificates([root])` makes a signer "Trusted" with the source named; `combineTrust()` with nothing configured reads "Not checked"; the inspector's "Show certificates" lists the path. Qualified rows: use a `@embedpdf/core-trust-lists` test list if the page can load one, else list them as not checked. Record each result.
- [ ] **Step 4: Extend `packages/core-wasm/test/sync-mixed-peer.test.ts` to server order** (Review Focus 1): a TS engine and the Rust engine (`EPDF_NODE_ADDON` set) each submit, one stub server answers both, and their snapshots end equal, refused edit included.
- [ ] **Step 5: Run `sync_bench` and upstream's `sync-recovery-bench` against both engines;** record the numbers in the CU-C8 report. The 12-14 `sync_bench` sync-off numbers must not regress.
- [ ] **Step 6: Re-pin the .NET parity gate** per `tooling/dotnet-parity/README.md:32-52`: the binding source `packages/engine/runtime/src/core/pdf-functions.generated.ts` gained `FPDF_SetEntropySource`, so its pinned sha256 (`tooling/dotnet-parity/run.mjs:362-366`) no longer matches. Commit the new manifest and records: `test(dotnet-parity): pin the binding source with FPDF_SetEntropySource`.
- [ ] **Step 7: List every new divergence first in `decisions.md`.**

**Done when:** steps 1 to 6 pass or are recorded, and the mixed-peer test passes.

---

The three platform tasks start from CU-C8's tip on their own branches and can run side by side. Each adds its sync surface (map-wrappers) and its signature surface (map-sig C §7.3), plus the native docs note of T-1.

### Task CU-C9: Kotlin (about 2.5 days, android container `embed-pdf-catchup1218-android`; emulator on the Mac)

**Files:**
- Sync, per map-wrappers §5.3: `platforms/android/embedpdf/embedpdf/src/main/kotlin/com/embedpdf/Sync.kt` (sealed `DocumentSync` with `Disabled`, `Client`, `Server`; `pending()`, `answer()`, `pendingFlow`; `SyncRecovery`; a `SyncStorage` interface with `suspend` adapters over the foreign traits, the first suspend adapter in the module), `ViewerConfigBuilder` (`identity`, `sync`, `annotationNamePrefix`).
- Signatures, per map-sig C §7.3: `platforms/android/embedpdf/embedpdf/src/main/kotlin/com/embedpdf/Signature.kt` (`suspend fun documentVerdict()`, `hasPendingVerdicts()`, `hasValidationFailed()` beside `verdicts()` at `platforms/android/embedpdf/embedpdf/src/main/kotlin/com/embedpdf/Signature.kt:669`; `PdfViewer.setTimestampTrust` beside `PdfViewer.setTrust` at `platforms/android/embedpdf/embedpdf/src/main/kotlin/com/embedpdf/Signature.kt:909`, and a `setTrust` overload for a trust port over CU-SC7's `set_signature_trust_port`; typealiases for the new records and enums), `platforms/android/embedpdf/embedpdf/src/main/kotlin/com/embedpdf/TrustAnchors.kt:20` (`uses`, `name`; `trustedCertificates`, `combineTrust`, `foreignTrust`).
- `api/embedpdf.api` (via `apiDump`); `platforms/android/docs/forms-and-signatures.md` (a "Trust from your own server" section: getting EU or AATL anchors from the app's server, for example with upstream's `readEuTrustedLists` or `trustListRoute`, into `trustedCertificates`, and that native verdicts carry no qualified status, T-1).
- **Test:** `src/test/kotlin/com/embedpdf/SyncTest.kt`, `SyncStorageTest.kt`, `ViewerConfigBuilderTest.kt`, `SignatureTest.kt`.

- [ ] **Step 1: Create the android container and feed it.** `docker run` on `embedpdf-dev:amd64` with volume `embedpdf-catchup1218-android`; bundle CU-C8's tip from the arm64 container, `docker cp` it across, fetch it into `/workspaces/wt/android`, and branch `research/catchup-2026-12-18-android` there. Run `PROFILE=dev bash platforms/android/build-aar.sh` once.
- [ ] **Step 2: Write the sync tests:** `wrong-sync-order`; a submission answered `Settled` and one refused (the annotation returns); a storage commit that fails, then `retry()` succeeds; the storage conformance cases over a file-backed test storage; closing mid-send. Run `cd platforms/android/embedpdf && ./gradlew --no-daemon :embedpdf:testDebugUnitTest --tests 'com.embedpdf.Sync*'`. Expected: FAIL.
- [ ] **Step 3: Implement the sync surface.** Run the Step 2 command. Expected: PASS. Commit `feat(android): server-ordered sync, offline storage and viewer sync`.
- [ ] **Step 4: Write the signature tests** in `SignatureTest.kt`: `documentVerdictReadsTheWholeDocument`, `aTrustChangeMarksVerdictsPendingAndChecksAgain` (`hasPendingVerdicts()` true at once after `setTrust`, then a `Validated` event under the new trust), `trustedCertificatesNamesTheSourceThatVouches`, `timestampTrustIsSetApartFromTrust`, `validationRevocationRoundTripsThroughTheConfig`. Run `cd platforms/android/embedpdf && ./gradlew --no-daemon :embedpdf:testDebugUnitTest --tests 'com.embedpdf.Signature*'`. Expected: FAIL.
- [ ] **Step 5: Implement the signature surface and write the docs section.** Run the Step 4 command. Expected: PASS. Commit `feat(android): document verdict, pending checks and trusted certificates`.
- [ ] **Step 6: Run the full Kotlin row** (`docs/research/upstream-catchup-2026-12-18/scripts/cu-c8/kotlin.sh`: unit tests, `apiDump`/`apiCheck`, `test-command-context.sh`, `build-aar.sh` with 16 KB checks), then the emulator smoke on the Mac. Expected: PASS. Bundle the branch back to the arm64 container.

### Task CU-C10: .NET (about 3 days, container; osx RIDs on the Mac)

**Files:**
- Sync, per map-wrappers §5.4: `platforms/dotnet/EmbedPDF.Viewer/Sync.cs` (an abstract `DocumentSync` record with three sealed subtypes; `Task`-returning server calls; `ISyncStorage` with an adapter on the `FetcherAdapter` model, `DocumentFetch.cs:105-175`) in a new `platforms/dotnet/EmbedPDF.Viewer/SyncStorage.cs`; `platforms/dotnet/EmbedPDF.Viewer/PdfViewer.Documents.cs` (`OpenDocumentOptions`); `platforms/dotnet/EmbedPDF.Viewer/PdfViewerOptions.cs` and `PdfViewerOptionsBuilder.cs` (`identity`, `sync`, `annotationNamePrefix`). The full list is map-wrappers §5.4 (`docs/superpowers/plans/2026-12-18-upstream-catchup/map-wrappers.md:712-716`).
- Signatures, per map-sig C §7.3: `platforms/dotnet/EmbedPDF.Viewer/Plugins/Signature.Types.cs` (`SignatureVerdict` at `platforms/dotnet/EmbedPDF.Viewer/Plugins/Signature.Types.cs:386` grows ten members; new hand records for every new enum and record; `SignatureSettings` at `:189`, `SignatureSettingsPatch` at `:192` of the same file), `platforms/dotnet/EmbedPDF.Viewer/Plugins/Signature.Ffi.cs` (`ToPublic` mappings at `platforms/dotnet/EmbedPDF.Viewer/Plugins/Signature.Ffi.cs:14`, `:67`), `platforms/dotnet/EmbedPDF.Viewer/Plugins/Signature.cs` (`GetDocumentVerdictAsync` beside `platforms/dotnet/EmbedPDF.Viewer/Plugins/Signature.cs:62`, `HasPendingVerdictsAsync`, `HasValidationFailedAsync`, `SetTimestampTrust` beside `platforms/dotnet/EmbedPDF.Viewer/Plugins/Signature.cs:317`, and a `SetTrust` overload for a trust port over CU-SC7's `set_signature_trust_port`), `platforms/dotnet/EmbedPDF.Viewer/Plugins/Signature.Ports.cs` (`ISignatureTrust` at `platforms/dotnet/EmbedPDF.Viewer/Plugins/Signature.Ports.cs:60` gains an async `TrustAnchorsAsync`), `platforms/dotnet/EmbedPDF.Viewer/Plugins/TrustAnchors.cs:13`.
- `PublicAPI.Unshipped.txt`; `platforms/dotnet/docs/articles/forms-and-signatures.md` (the same "Trust from your own server" section).
- **Test:** `platforms/dotnet/EmbedPDF.Viewer.Tests/SyncTests.cs`, `SyncStorageTests.cs`, `ViewerConfigBuilderTests.cs`, `SignatureTests.cs`.

- [ ] **Step 1: Branch** `research/catchup-2026-12-18-dotnet` from CU-C8's tip in a new container worktree `/workspaces/wt/dotnet`; every later step runs there.
- [ ] **Step 2: Write the same five sync tests as CU-C9.** Run `dotnet test platforms/dotnet/EmbedPDF.Viewer.Tests/EmbedPDF.Viewer.Tests.csproj -f net10.0 --filter FullyQualifiedName~Sync` and `-f net11.0`. Expected: FAIL.
- [ ] **Step 3: Implement the sync surface.** Run Step 2. Expected: PASS. Commit `feat(dotnet): server-ordered sync, offline storage and viewer sync`.
- [ ] **Step 4: Write the same five signature tests as CU-C9** (`DocumentVerdictReadsTheWholeDocument`, ...). Run with `--filter FullyQualifiedName~Signature` on both frameworks. Expected: FAIL.
- [ ] **Step 5: Implement the signature surface and write the docs section.** Run Step 4. Expected: PASS. Commit `feat(dotnet): document verdict, pending checks and trusted certificates`.
- [ ] **Step 6: Run the full .NET row** (`docs/research/upstream-catchup-2026-12-18/scripts/cu-c8/dotnet.sh`: `EmbedPDF.Tests`, parity self-test, packaging tests, `EmbedPDF.Models.Tests`, `check-api-coverage.py --platform csharp`, `check-dotnet-engine.sh`, `pack.sh`, `validate.sh` for `linux-arm64` and `linux-x64`), then `validate.sh` for `osx-arm64` and `osx-x64` on the Mac; `win-x64` reported as not run. Expected: PASS.

### Task CU-C11: Swift (about 3 days, Mac)

**Files:**
- Sync, per map-wrappers §5.5: `platforms/apple/EmbedPDF/Sources/EmbedPDF/Sync.swift` (an enum `DocumentSync` with `disabled`, `client`, `server` cases; `async throws(PDFError)` server calls; a `Sendable` `SyncStorage` protocol with `async` methods and an adapter on the `ClosureDocumentVerb` model, `Plugins/Actions.swift:303-321`), `PDFViewer` configuration (`identity`, `sync`, `annotationNamePrefix`).
- Signatures, per map-sig C §7.3: `platforms/apple/EmbedPDF/Sources/EmbedPDF/Plugins/Signature.swift` (`func documentVerdict() async throws(PDFError) -> SignatureDocumentVerdict?` beside `verdicts()` at `platforms/apple/EmbedPDF/Sources/EmbedPDF/Plugins/Signature.swift:436`, `hasPendingVerdicts()`, `hasValidationFailed()`, `setTimestampTrust(_:)` beside `setTrust` at `platforms/apple/EmbedPDF/Sources/EmbedPDF/Plugins/Signature.swift:698`, and a `setTrust` overload for a trust port over CU-SC7's `set_signature_trust_port`; typealiases), `platforms/apple/EmbedPDF/Sources/EmbedPDF/Plugins/KeychainSigner.swift:215` (`TrustAnchors` gains `uses:` and `name:`; `TrustedCertificates`, `combineTrust`), `platforms/apple/EmbedPDF/Snippets/FormsAndSignatures/ValidateSignatures.swift`, `platforms/apple/EmbedPDF/Sources/EmbedPDF/EmbedPDF.docc/FormsAndSignatures.md` (the same "Trust from your own server" section).
- **Test:** `platforms/apple/EmbedPDF/Tests/EmbedPDFTests/SyncTests.swift`, `SyncStorageTests.swift`, `ViewerConfigBuilderTests.swift`, `SignatureTests.swift` (`@_spi(Testing)`).

- [ ] **Step 1: Build the engine and package locally** (`docs/research/upstream-catchup-2026-12-18/scripts/cu-c9/framework.sh`; `EMBEDPDF_PREBUILT_ENGINE=local`, `EMBEDPDF_NM` set) on `research/catchup-2026-12-18-swift` from CU-C8's tip, in a Mac worktree, with `LIB_ROOT` at CU-C1R Step 9's four Apple slices (the runtime moved, so the release-fork-slices artifacts of `97f36fbb2` no longer match).
- [ ] **Step 2: Write the same five sync tests as CU-C9.** Run `cd platforms/apple/EmbedPDF && EMBEDPDF_PREBUILT_ENGINE=local swift test --filter Sync`. Expected: FAIL.
- [ ] **Step 3: Implement the sync surface.** Run Step 2. Expected: PASS. Commit `feat(apple): server-ordered sync, offline storage and viewer sync`.
- [ ] **Step 4: Write the same five signature tests as CU-C9** in `SignatureTests.swift`. Run `cd platforms/apple/EmbedPDF && EMBEDPDF_PREBUILT_ENGINE=local swift test --filter Signature`. Expected: FAIL.
- [ ] **Step 5: Implement the signature surface, update the snippet and write the docs section.** Run Step 4. Expected: PASS. Commit `feat(apple): document verdict, pending checks and trusted certificates`.
- [ ] **Step 6: Run `python3 -I platforms/apple/check-swift-api-coverage.py`, `platforms/apple/docs.sh` strict, and the Swift tests on the iOS simulator, macOS arm64 and x86_64** (`docs/research/upstream-catchup-2026-12-18/scripts/cu-c9/swift-tests.sh`). Expected: no new coverage gap; the three runs no worse than the start.

---

### Approval gate

- [ ] Merge `research/catchup-2026-12-18-android`, `-dotnet` and `-swift` into `research/catchup-2026-12-18-plugins` on the host (bundles from the two containers), each `--no-ff`. They touch disjoint `platforms/` trees; any conflict is a finding.
- [ ] Fill the ledger. Run a whole-branch review that reads CU-C3 to CU-C6 and CU-SA2 to CU-SA6 against the TS source file by file (the 11-30 and 12-14 reviews both found real port bugs this way).
- [ ] Make CU-C12's release commits now, locally on `research/catchup-2026-12-18-plugins`: the release notes, the `docs/releases/dotnet-engine.md` section and the `packages/rust-viewer-bundle/package.json` bump (CU-C12 bullet 3), and the .NET and Android re-pins (bullet 4) if they can be made before the runtime is pushed. If a re-pin needs the pushed runtime, leave it for CU-C12 and say so in the ask.
- [ ] Ask the user to approve, in this order: pushing `catchup/2026-12-18-runtime` to the runtime fork's `research/multi-platform-rust-core` (a fast-forward of `97f36fbb2`); fast-forwarding plugins to `research/catchup-2026-12-18-plugins` and pushing it to `fork`; if a re-pin had to wait for the pushed runtime, a second push of plugins to `fork` after CU-C12's re-pin commits; dispatching the train. Stop here until each is approved (D-5, D-6).

### Task CU-C12: Push and release (on go-ahead only)

- [ ] Push the runtime branch first, because `release-fork-slices.yml:139-150` fetches `runtime-src` at the gitlink: `git -C /workspaces/runtime push <runtime fork remote> catchup/2026-12-18-runtime:research/multi-platform-rust-core`. Expected: a fast-forward from `97f36fbb2` to `R1218`. Never force.
- [ ] Push plugins to `fork`. It already holds the release notes, the bump and any re-pin made before the gate.
- [ ] (Made before the gate's ask.) Release notes in `docs/releases/` for the four versions, each calling out D-4's `sync: true` break, P-7's scope default, signature policy version 8, the new verdict members and the document verdict, the store limit (`PayloadTooLarge` past 2,000 entries of one kind), the trust ports with uses and sources, and that native verdicts carry no qualified status (T-1); Android's notes say it stays static (T-4). The per-release section in `docs/releases/dotnet-engine.md`; bump `packages/rust-viewer-bundle/package.json`.
- [ ] Re-pin .NET and Android until `check-dotnet-engine.sh` and `check-android-engine.sh` exit 0 (every engine hash changes with the gitlink). Made before the gate's ask where possible; a re-pin that needed the pushed runtime is committed now and pushed as the second plugins push the gate's ask named, and only if that push was approved.
- [ ] Tell the user to hold all merges; check the fork tip; dispatch `release-train.yml` with `dry_run=false`. The train rebuilds every fork slice, since they are cached per runtime-src commit: `slices-apple` (ios-arm64, ios-sim-arm64, darwin-static-arm64, darwin-static-x64), `slices-eh` (wasm32-eh), `slices-runtime` (linux-arm64, android-arm64, android-x64, wasm32) (`.github/workflows/release-train.yml:323-339`), then the five-target runtime manifest, the wasm payload, the Apple engine, Android and .NET. Review at the `approve` gate; dispatch `pages.yml` by hand after the train.

### Task CU-C13: Cleanup (about 30 minutes)

- [ ] Remove `embed-pdf-catchup1218`, `embed-pdf-catchup1218-android`, `embedpdf-runtime-build-c1218` (and `embedpdf-runtime-build-c1218-amd64` if CU-C1R made it), their volumes and worktrees, after checking with `docker inspect` that no other job mounts the volumes; the host worktrees (this plan's `.claude/worktrees/catchup-1218-plan` included) and the Mac runtime worktree under `$B`; the bundles; the `research/catchup-2026-12-18-*` branches once merged; `catchup/2026-12-18-runtime` in the container clone and in `$EMBEDPDF_RUNTIME_REPO` once pushed; and untagged `embedpdf-dev` images no container uses.

**Done when:** nothing named `1218` is left in `git worktree list`, `git branch` (viewer and runtime) or `docker ps -a`.

## Estimate

| Part | Work | Note |
|---|---|---|
| CU-C0 Step 5, CU-C1, CU-C2 | 0.5 day | CU-C0 Steps 1 to 4 are done |
| CU-C1R runtime merge | 1.5 days | half a day more if `system-lto.patch` fails on the rolled `build/` or a fork static slice fails on the S23 toolchain |
| Sync: CU-C3 to CU-C7 | 11 days | unchanged |
| Engine signature: CU-SE1 to CU-SE6 | 3.5 days | |
| Signature core, signers, plugin: CU-SB1, CU-SA1 to CU-SA8, CU-SC1 to CU-SC7 | 25 days | map-sig's 28.75 less the wrapper, docs and viewer-check parts below |
| CU-C8 integration | 1.5 days | includes the Rust viewer check of the chrome (0.5) |
| CU-C9 Kotlin, CU-C10 .NET, CU-C11 Swift | 8.5 days | 5 for sync, 2.75 for signatures, 0.5 for the docs note, 0.25 for the android container |
| Approval gate, CU-C12, CU-C13 | 1 day | |
| Total work | about 52 days | 18 before the retarget, plus 1.5 runtime, 3.5 engine signature, 28.75 signature plugins |

Elapsed, with the sync and signature tracks side by side after CU-C2 and the three platform tasks side by side after CU-C8: about 2 days to CU-C2; the signature track is the longer one, against about 11 for sync; then CU-C8 at 1.5 days and the platforms at about 3; then the gate and release at 1. The pre-flight order (CU-SA4 → CU-SA5 → CU-SA6 → CU-SA7, and CU-SC6 after CU-SC1 and CU-SC2) adds about 2.5 days to the signature path: about 22.5 days if tasks inside the track could overlap (CU-SE beside CU-SA1 to CU-SA4), about 30 elapsed in all. With one worktree per branch and its tasks one at a time, they cannot overlap, and the signature track is its whole 28.5 days (3.5 engine plus 25), about 36 elapsed in all. Run strictly one task at a time across every branch, it is the 52.

The cost of folding the signature wrappers into CU-C9 to CU-C11: those tasks wait for the whole signature track, so no platform work starts until about day 32 (about day 26 if the signature tasks could overlap). The benefit is one android container, one Swift engine link and one API dump per platform instead of two. The risks are, for sync, the storage callbacks crossing threads on three platforms, where a deadline that fires while a callback still runs is the case most likely to leak a reservation (each platform has a fenced-late-call test), and reconciliation, where a restore placed one stack position off shows up only with replies under the refused annotation; for signatures, CU-SA3, whose one function `judge_certificate` decides every trust outcome and whose vectors are hand-written scenarios, and the pkijs Unicode behaviour behind the NFC and NFD path cases (map-sig A §6), which no one has checked.
