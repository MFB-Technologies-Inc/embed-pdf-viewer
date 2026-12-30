# Upstream catch-up, 2026-12-29: Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. Read `docs/conventions/agent-workflow.md` before any step.

**Goal:** bring the fork's default branch, `research/multi-platform-rust-core-impl-plugins` ("plugins"), up to upstream `main` at `b220b1d59a` (v3.11.0), with the runtime fork moved to upstream runtime `66a4f21c7`, and upstream's behaviour changes in that range ported to Rust and exposed on the browser, Swift, Kotlin and .NET.

**Architecture:** the runtime fork merges first, so the viewer merge pins one runtime commit that holds both the fork's static targets and upstream's new `EPDFForm_CreateMergedField`. The port then follows the existing split: engine work in `crates/epdf-engine`, certificate work in `crates/plugins/signature-core`, document lifecycle and the new platform functions in `crates/epdf-kernel`, plugin behaviour in `crates/plugins/*`, and one UniFFI surface in `crates/epdf-viewer-host` that the three native wrappers wrap. The kernel's platform capability comes before the actions, link, outline, annotation and render ports, because all five call it.

**Tech Stack:** Rust, UniFFI (Kotlin, Swift, C# through `uniffi-bindgen-cs`), the runtime fork's GN and shell scripts, TypeScript only in `packages/core-wasm`, `packages/rust-viewer-bundle` and the generators under `tooling/`, vitest, Swift Testing, JUnit, xUnit.

**Spec:** upstream itself: `git diff 401af2f8db b220b1d59a` for the viewer and `git diff 2efde111cd 66a4f21c7` for the runtime. Every signature, constant and message the tasks name is in those diffs, and the TypeScript is the reference where this plan is silent.

## Global Constraints

- Everything that can run in a dev container runs there. The Mac runs only Swift, Xcode, simulators, the Android emulator, the Apple PDFium slices and the osx `validate.sh` rows. Node tooling never runs on the Mac.
- `(container)` below means `docker exec -w <worktree> embed-pdf-catchup1229 bash -lc '<command>'`. `(Mac)` is the host. Heavy builds go through `heavy-build.sh`.
- Use an arm64 container for all work that can run in one. An amd64 container is a fallback for a single step whose tools exist only for x86_64 Linux, or that was tried on arm64 and failed; the task's report names the step and the reason. Everything around that step stays on arm64.
- Don't touch the containers `docs-android`, `docs-dotnet` and `sig-bugs`: other jobs own them.
- No push, merge to a remote, fast-forward of plugins, pull request or release without the maintainer's approval for that action. Never force-push. Push only to `fork`. `research/multi-platform-rust-core-impl` is frozen and is never touched.
- Behaviour under `packages/**` stays as upstream wrote it. The exceptions are `packages/core-wasm`, `packages/rust-viewer-bundle` and the divergences already approved. A new divergence goes in `docs/research/upstream-catchup-2026-12-29/decisions.md`.
- Rust matches upstream: names snake_cased with the TypeScript name in the doc comment, error messages byte for byte. A ported test is named by the snake-cased `it()` text and carries `// ts: <path>:<line>`, the line at `b220b1d59a`.
- Generated files (vectors, coverage JSON, API dumps, `pnpm-lock.yaml`) are regenerated, never edited by hand.
- `cargo fmt -p <crate>` and `cargo clippy -p <crate> --all-targets -- -D warnings` are clean before each commit. Commit by explicit path. No `git add -A`, no `git stash`.
- Swift tests use `@_spi(Testing)`, never `@testable import`.
- The repository is public: no names of downstream apps, other projects, people or external ids in commits, docs or tests. No attribution lines.
- Workers run on the session's model and stop at the usage limit.

## Review Focus

Upstream's own tests come across with each port. These five cases exist only on the fork's side of the boundary, and no upstream test reaches them.

1. An app's native `saveFile` callback throws, or drops its completion unanswered. `saveDocument` rejects, `hasUnsavedChanges` stays true, and the next save of that document runs instead of waiting forever. Test in CU-H.
2. An app reads the document (`save`, `saveLayer`) from inside its `saveFile` callback. The read returns, because upstream makes it part of the running save. On the Rust kernel a wait inside a wrap has already hung once ([#218](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/218)). Tests in CU-K4 and CU-H.
3. An app's `openUri` or `alert` callback throws. The viewer's kernel thread survives and later calls work ([#140](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/140)). Test in CU-H.
4. A signing is cancelled just after the engine finished preparing it. The next signing on that document starts, where today it could be refused with `SigningPending`. Test in CU-E3.
5. A native app upgrades and installs none of the new functions. Links still reach its `ActionUiHandler`, downloads still reach its `StandardCommandsPlatform`, and with neither installed a URI action reports `no-executor`, though the policy default changed from `adapter` to `allow`. Test in CU-H.

---

## Pinned targets and starting points

| What | Commit |
|---|---|
| Upstream viewer `main` | `b220b1d59aebda0f07307baf4579f3af51a4afbe` ([#1304](https://github.com/embedpdf/embed-pdf-viewer/pull/1304), v3.11.0) |
| Merge base, the last catch-up's target | `401af2f8db` (#1263) |
| Plugins, the starting tip | `5cc1a418187b29f5e5f2daa97cbd22eaed53de48` |
| Upstream runtime pin | `66a4f21c7bc702e9c3272094d6d88c003f760d16`, moved from `2efde111cd` |
| Runtime fork `research/multi-platform-rust-core` | `e7735d39292448b5ab725bf468625a9ec4eeb2da` |

The range is 129 commits, 33 first-parent merges, 1,369 files, +39,931 −8,679. Most of those lines are docs, website and server samples. `fork/main` sits at `7b72013083`. It isn't the default branch and this plan doesn't move it.

If upstream `main` moves before CU-M, keep this target. A later commit is the next catch-up.

### What the merge probes found

`git merge-tree` of the runtime pair is clean. The viewer pair conflicts in three files:

| File | Resolution |
|---|---|
| `packages/engine/runtime/runtime-src` | `scripts/sync-upstream.sh` sets it to the merged runtime commit. |
| `packages/plugin/actions/src/lifecycle/document-events.ts` | Take upstream's side (D-1). |
| `pnpm-lock.yaml` | Regenerate in the container. |

### What the range brings

| PRs | Change | Task |
|---|---|---|
| runtime #143, #164, #165 | Box appearances always carry `/Resources`; `EPDFForm_CreateMergedField`; PDFium rolled to `093577486` | CU-R |
| #1291, #1292 | Sync: a drop names its author; held changes with one revision from two authors are both kept | CU-E1 |
| #1285 (engine) | Any signature can be made without a field; a locked field says which signature locked it | CU-E2 |
| #1315 | An open or a signing aborted after the worker answered is given back | CU-E3 |
| #1285 (signature) | A signer can claim signed attributes, such as an email address | CU-S1 |
| #1312, #1326, #1328 | Reopen an id while it closes; `onIdChanged`; `onActiveChanged` once per change | CU-K1 |
| #1327 | A scope keeps to its document after it closes | CU-K2 |
| #1307, #1309, #1317, #1329, #1333 | Platform functions (`openUri`, `saveFile`, `pickFile`, `alert`, `printer`, `fetch`), `documents.save()`, a closed print dialog | CU-K3, CU-K4 |
| #1302, #1317, #1324 | Actions: the viewer's own UI, start-up scripts, who started an effect, page fields in scripts | CU-P1, CU-P2, CU-P3 |
| #1330, #1331 | `signature.reveal(field)`; commands drop closed documents | CU-P4 |
| #1288, #1290, #1296, #1301, #1303, #1305, #1310, #1311, #1313, #1314, #1316, #1322, #1323, releases #1294 and #1304 | TypeScript, web, server and docs only | CU-M |
| #1284 | Already in the fork (`461c4e767d`, ported in `86dd22437f`, policy version 9) | none |

## Decisions

The maintainer accepted all five recommendations on 2026-12-29, and chose subagent-driven execution.

**D-1. Drop the fork's print-policy check (before CU-M).** The fork checks the print policy row before calling the app's print adapter ([`5462de7d99`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/5462de7d99), [`253bca66b2`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/253bca66b2)). #1324 now applies that row on the kernel printer's path and leaves the deprecated adapter every request on purpose, as its test "leaves the document's handler alone: it gets every request and decides itself" says for alerts and page moves. We recommend taking upstream's side and removing the check, its test and its Rust half. The cost: a native app has no kernel printer, so a script's `print()` reaches its handler even when its policy says `block`, and the handler has to look at `context.origin` itself. If that isn't acceptable, keep the check in Rust only and record the divergence.

**D-2. One platform callback object on native (before CU-K3).** Upstream puts six functions in the viewer settings. The native `ViewerSettings` record holds only strings, and callbacks don't belong in a value that is compared and patched. We recommend one optional foreign trait, `ViewerPlatform`, set on the host the way `StandardCommandsPlatform` is, with `open_uri`, `save_file`, `pick_file` and `alert`. `fetch` is already `DocumentFetcher`. `printer` stays browser-only, since native has no kernel printer. The existing `ActionUiHandler`, `AnnotationFilePicker` and `StandardCommandsPlatform.save_file` keep working and win where they are set, as upstream's deprecated adapters do. The cost is two ways to do one thing until the old ones are removed.

**D-3. The name `save` (before CU-K4).** Upstream's new `documents.save()` hands the file to the app and answers `saved` or `cancelled`. All three wrappers already have a `save` that returns bytes, which is upstream's `download()`. We recommend renaming only inside the Rust kernel (`download`, `download_layer`, and a new `save`), leaving the wrappers' `save` alone, and calling the new one `saveDocument` (`SaveDocumentAsync` in .NET). The cost is that native and TypeScript names stay crossed. Renaming the wrappers' `save` to `download` would fix that and break every app that saves.

**D-4. Expose everything on all three wrappers (before CU-H).** Claimed attributes, signing without a field, `reveal`, `onIdChanged`, `SyncDrop.authorId` and the platform callbacks. This follows the earlier catch-ups. Leaving out claimed attributes would save the least-used piece.

**D-5. Include the held docs branches in this release (before the approval gate).** `docs/apple-next-release-2026-12-28`, `docs/android-next-release-2026-12-28` and `docs/dotnet-next-release-2026-12-28` hold corrections that become true with the next release: 63 files, and no conflicts against `5cc1a41818`. We recommend merging them in CU-I, after checking each correction against the new engine. The cost is that check, about 39 commits of prose.

## Task order

```
CU-C0 → CU-R → CU-M → CU-V ─┬─ CU-E1 → CU-E2 → CU-E3 ───────────────────┐
                            ├─ CU-S1 ───────────────────────────────────┤
                            └─ CU-K1 → CU-K2 → CU-K3 → CU-K4 → CU-P1 →  ├─ CU-H → CU-W → CU-I ─┬─ Kotlin ─┐
                                 CU-P2 → CU-P3 → CU-P4 ─────────────────┘                      ├─ .NET ───┼─ gate → release → cleanup
                                                                                               └─ Swift ──┘
```

The engine, signature-core and kernel tracks touch different crates and run side by side, each in its own worktree. Vectors, coverage JSON and lockfiles are regenerated only on the integration branch. That avoids conflicts, at the cost of each track proving itself on its own crate's tests until CU-I.

---

### Task CU-C0: Setup

**Files:** Create `docs/research/upstream-catchup-2026-12-29/decisions.md`, `reports/CU-C0.md`.

- [ ] **Step 1:** Check the pins. `git ls-remote fork refs/heads/research/multi-platform-rust-core-impl-plugins` answers `5cc1a418187b…`, or a descendant whose extra commits are read and listed in the report. `git cat-file -t b220b1d59a` answers `commit`.
- [ ] **Step 2:** Create the container `embed-pdf-catchup1229` from `embedpdf-dev:latest` with its own volume `embedpdf-catchup1229` and the shared cache volumes. Set the container git identity. Clone into `/workspaces/embed-pdf-viewer` and create `research/catchup-2026-12-29` from the tip.
- [ ] **Step 3:** Record the baseline there: `cargo test --workspace --no-fail-fast`, `vectors:check`, `replay:check`, `coverage:check`, `rust-coverage:check`, the 36 engine-conformance `:check` scripts, and core-wasm `test:wasm`. Every red row goes in the report by name. Expected red: the `tooling/dotnet-parity` gate and two `TS2352` errors in `tooling/engine-conformance/src/generate-change-vectors.ts`.
- [ ] **Step 4:** Commit: `docs(research): CU-C0 baseline for the 2026-12-29 catch-up`.

**Done when:** the report lists pins and every baseline count.

### Task CU-R: Runtime merge

**Files:** the runtime fork: merge commit, `fork-ledger.md`, `docs/embedpdf/syncs/2026-12-29-66a4f21c7.md`.

**Produces:** runtime commit `R1229` on `catchup/2026-12-29-runtime`, with `EPDFForm_CreateMergedField(FPDF_DOCUMENT, int family, FPDF_WIDESTRING full_name, uint32_t widget_objnum, FPDF_BYTESTRING on_state) -> FPDF_BOOL` exported.

- [ ] **Step 1:** From `e7735d3929`, merge `66a4f21c7` with `--no-ff`. Expected: no conflicts, `fork-ledger.md` auto-merged. Read the merged ledger: every fork patch still has its row.
- [ ] **Step 2:** Run `ensure-deps.sh` for the changed `DEPS` (4 lines, #165) and check that every fork patch, `system-lto.patch` included, applies to the rolled tree.
- [ ] **Step 3:** Copy `docs/research/upstream-catchup-2026-12-18/scripts/build-c1218.sh` to `build-c1229.sh` with the new names, and build linux-arm64, wasm32 and wasm32-eh in a throwaway `debian:trixie` container for linux/arm64. Use linux/amd64 only for a slice whose toolchain fails there. Build ios-arm64, ios-sim-arm64 and darwin-static-arm64 on the Mac with `apple-slice-mac.sh`.
- [ ] **Step 4:** Compare exports with `lib-exports.sh` and `public-protos.py`. Expected: exactly one added export, `EPDFForm_CreateMergedField`, and none removed.
- [ ] **Step 5:** Run `runtime-verify.sh`. Write the sync record and commit in that repository's style.

**Done when:** six slices link and the export difference is that one function.

### Task CU-M: Viewer merge

**Files:** Modify the three conflicts above; delete `packages/plugin/actions/test/script-print-policy.test.ts`; Modify `packages/engine/runtime/engine-runtime-build.local.json` if the payload hash script asks for it.

- [ ] **Step 1:** Fetch `R1229` into `packages/engine/runtime/runtime-src` from the CU-R clone. Pin the source with a local branch, `git branch upstream-b220b1d59a b220b1d59a`, because the script's default follows upstream's moving `main`. With `research/catchup-2026-12-29` checked out, run `scripts/sync-upstream.sh --from upstream-b220b1d59a --runtime-commit <R1229>`. `--from` names the side being merged in. Expected: the submodule moves to `R1229`, and the script stops on `document-events.ts` and `pnpm-lock.yaml`. Never pass `--push`.
- [ ] **Step 2:** In `document-events.ts` take upstream's side, and delete the fork's test (D-1).
- [ ] **Step 3:** `pnpm install --lockfile-only`, then `pnpm install --frozen-lockfile` changes nothing (container).
- [ ] **Step 4:** Check the fork's surviving TypeScript exceptions with `git diff b220b1d59a -- packages ':!packages/core-wasm' ':!packages/rust-viewer-bundle'`. Every hunk is on the approved list. The guards in `packages/core/annotation` and `packages/plugin/annotation/test/gesture-forget.test.ts` are still there; nothing remains under `packages/plugin/actions`.
- [ ] **Step 5:** Run typecheck and the vitest suites of every package upstream changed, plus the new `pnpm check:strict-policy`, `tooling/strict-policy` and `tooling/build` tests. Compare with CU-C0.
- [ ] **Step 6:** Check that `.github/workflows/packages.yml` and `bundler-matrix.yml` kept the fork's edits beside upstream's.
- [ ] **Step 7:** Commit the merge as `Merge embedpdf/embed-pdf-viewer b220b1d59a into research/catchup-2026-12-29`, with no local branch name in it. Report every test that differs from the baseline.

**Done when:** the TypeScript suites match upstream's result, except failures the baseline already had.

### Task CU-V: Measure

**Files:** Modify `tooling/plugin-conformance/src/`, `tooling/engine-conformance/src/`, their `vectors/`; Create `docs/research/upstream-catchup-2026-12-29/reports/CU-V.md`.

This turns the plan's reading of the diff into failing vectors.

- [ ] **Step 1:** Teach the harnesses in `tooling/plugin-conformance` and `tooling/engine-conformance` the new members the merged TypeScript needs to run: the platform capability with recorded `openUri`, `saveFile`, `pickFile` and `alert`, `afterSave`, `onIdChanged`, `authorId`.
- [ ] **Step 2:** Add vector cases for each behaviour the tasks below port, one per upstream `it()` that a vector can express. Regenerate with a copy of `cu-c2/regen.sh`.
- [ ] **Step 3:** Replay against the unported Rust. List every failing case in `reports/CU-V.md` under the task that owns it. A failing case no task owns gets a new step in the closest task before work starts.
- [ ] **Step 4:** Check `SIGNATURE_POLICY_VERSION` is 9 on both sides and that the engine signature vectors didn't move because of #1284.
- [ ] **Step 5:** Commit the harness, vectors and report separately.

**Done when:** every red vector has an owner.

---

### Task CU-E1: Sync drops and held changes

**Files:** Modify `crates/epdf-engine/src/sync/plan.rs:912-925` and `:965-985`, `crates/epdf-engine/src/sync/types.rs:480`, `crates/epdf-viewer-host/src/sync.rs:119`. Test: `crates/epdf-engine/tests/sync_author.rs` and the planner tests in `crates/epdf-engine/src/sync/`.

**Produces:** `SyncDrop { record: SyncRecord, reason: SyncDropReason, author_id: Option<String> }`, serialized `authorId` and present as `null` when there is none.

- [ ] **Step 1:** Port the changed cases of upstream's `plan.test.ts`, `waiting.test.ts` and `sync-author.test.ts`. Run them. Expected: they fail on the missing field and on the second author's change being lost.
- [ ] **Step 2:** In `hold_unconfirmed`, a held entry is a repeat only when `compare_sync_revisions` answers equal **and** both authors have the same `identity.userId`. `author_id` is the user id of the apply that first brought the record, not of the one that released it, and `None` for trusted input.
- [ ] **Step 3:** Held changes with equal revisions keep arrival order. `sort_by` is stable, so only the comment at `plan.rs:974` ("the order is total") changes.
- [ ] **Step 4:** Carry `author_id` through the UniFFI record. Tests pass. Commit: `feat(epdf-engine): a sync drop names its author, and two authors' changes with one revision are both held`.

### Task CU-E2: Signing without a field

**Files:** Modify `crates/pdfium-sys` and `crates/pdfium/src/form_write.rs:154` (binding), `crates/epdf-engine/src/features/signature/mutator.rs:520-606` and `:1030-1080`. Test: `crates/epdf-engine/tests/signature_sign.rs`, `signature_protection.rs`.

**Produces:** `pdfium::Document::create_merged_field(&self, family: CreatableFieldFamily, name: &str, widget_object_number: u32, on_state: &str) -> bool`, and `create_signing_field(candidate: &Document, kind: SignatureKind) -> Result<(u32, String), EngineError>` in place of `create_timestamp_field`.

- [ ] **Step 1:** Port upstream's seven new `runSignatureConformance` cases and `signing-field-names.test.ts`. Expected: they fail with ``a signature needs a `field` ``.
- [ ] **Step 2:** Bind the export. Implement `create_signing_field`: prefix `Signature` or `Timestamp`, up to `MAX_NAMES = 1000`, one object that is both field and widget, zero rectangle on the first page, print and locked flags, normal appearance removed.
- [ ] **Step 3:** Remove the refusal at `mutator.rs:535-541`. Without a field, `prepare` needs `doc.sign`, and an appearance is refused with ``a signing with no `field` shows nowhere, so it carries no appearance``. Running out of names says `the engine could not make a field for the ${kind}: the document refused 1000 names for it`.
- [ ] **Step 4:** A locked field is refused as `SignatureRefused` with `the signature in "${locker}" locked the field "${fieldName}", so it can't be signed` and `details.lockedBy`.
- [ ] **Step 5:** Check what the runtime's `/Ff` change does here: a field made under a parent no longer inherits its flags. Run the form create and apply vectors; any that move must match the TypeScript engine on the same runtime.
- [ ] **Step 6:** Tests pass. Commit binding and feature separately.

### Task CU-E3: Give back what an abort leaves behind

**Files:** Modify `crates/epdf-viewer-host/src/native_engine.rs:77` (`tells`), `:638-790` (`arrive`, `settle`, `settle_now`). Test: `crates/epdf-viewer-host/tests/viewer_host.rs`.

Today `settle_now` returns early when the caller has gone and the call has nothing to tell. An open or a `signatures.prepare` that the worker had already finished then stays in the engine.

- [ ] **Step 1:** Write `a_prepare_aborted_after_the_worker_answered_leaves_no_signing_pending`: hold the reply with the `INTERCEPT` hook, cancel, deliver, then prepare again and expect success. Write `an_open_aborted_after_the_worker_answered_closes_its_document`: the same with an open, then open the same id and expect success. Record whether each fails today.
- [ ] **Step 2:** Port upstream's `releaseOf`: an abandoned open sends a close, an abandoned prepare sends a cancel for its signing id. The release goes out in the job's own place in the document's line, before later calls of that document.
- [ ] **Step 3:** Port `signing-aborted.test.ts`, `signing-events.test.ts` and the new cases of `opening.test.ts` that aren't covered yet. Commit: `fix(epdf-viewer-host): an open or a signing aborted after the engine answered is given back`.

### Task CU-S1: Claimed attributes

**Files:** Create `crates/plugins/signature-core/src/claims.rs`. Modify `cms.rs:163` (`RawSigner`), `room.rs:141` (`measured_size`), `sign.rs`, `parse.rs`, `der.rs`, `harness.rs`, `lib.rs`, all in `crates/plugins/signature-core/src/`.

**Produces:** `ClaimedAttribute { oid: String, values: Vec<Vec<u8>> }`, `RawSigner.claimed_attributes: Vec<ClaimedAttribute>`, `ParsedCms.claimed_attributes` and `claimed_attributes_problem: Option<ClaimedAttributesProblem>` (`Repeated`, `Unreadable`), `claimed_email_address(&str) -> Result<ClaimedAttribute, Error>`, `claimed_text`, `claimed_bytes`, `claimed_text_of`, `claimed_bytes_of`, `EMAIL_ADDRESS_OID`.

- [ ] **Step 1:** Port `claims.test.ts`, `cms/claims.test.ts`, `der-encoding.test.ts` and the new cases of `room.test.ts`, with vectors for the signed bytes. Expected: they don't compile, then fail.
- [ ] **Step 2:** Port `claims.ts` with its limits: an identifier up to `LONGEST_IDENTIFIER = 256`, an email address up to 255 characters. Port `derProblem` into `der.rs`.
- [ ] **Step 3:** Claims go into the signed attributes for CAdES only, are read from the signer once at the start of a signing, and are counted in `measured_size`. A signer that builds its own CMS and also has claims is refused with upstream's message.
- [ ] **Step 4:** Parsing reports the claims and the problem without failing verification. A claim is what the signer said, not something verified, and the doc comments say so.
- [ ] **Step 5:** Byte-compare one signature with an email claim against the TypeScript output for the same key and time. Commit.

---

### Task CU-K1: Reopening, changed ids, one active event

**Files:** Modify `crates/epdf-kernel/src/kernel.rs:783-840` (`rekey_session`, `close_session`) and `:2019-2160` (open). Test: `crates/epdf-kernel/tests/`, kernel vectors.

**Produces:** `Documents::on_id_changed() -> EventHookSource<DocumentIdChanged>`, `DocumentIdChanged { document_id, previous_document_id }`.

- [ ] **Step 1:** Port `reopen-closing-id.test.ts` and the changed cases of `documents-events.test.ts`. Expected failure today: opening an id whose close is running answers `document already open: <id>`.
- [ ] **Step 2:** Port `claimId`, `waitsFor`, `waitForClose`, `hasId` and `publishedOf`. A new tab for a closing id is `loading` until that close finishes. Every refusal says `document already open: <id>` with code `conflict`; the text `duplicate document id` goes away.
- [ ] **Step 3:** Fire `on_id_changed` once every method answers to the new id and before any subscriber reads the documents. `on_active_changed` comes once, from the outermost write.
- [ ] **Step 4:** Check the storage binding: a reopen during a close must still wait for the slot's release (`native_engine.rs`, `settle`). Run `crates/epdf-viewer-host/tests/sync_storage.rs`. Commit.

### Task CU-K2: Scopes after close

**Files:** Modify `crates/epdf-kernel/src/kernel.rs:2708-2725`, `:3101`; `crates/plugins/commands/src/document.rs:60` and `:88`.

- [ ] **Step 1:** Port `in-scope.test.ts` and `shared-by-key.test.ts`. A view depends only on its id, is shared while anyone holds it, survives a close and reopen, and an empty string is an id rather than "the active document".
- [ ] **Step 2:** `document:download` and `document:print` are enabled only when `can_download()` and `can_print()` say so. This should fix [#220](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/220): run its reproduction, and note the result in the report.
- [ ] **Step 3:** Commit. Closing the issue waits for the push.

### Task CU-K3: The platform capability

**Files:** Create `crates/epdf-kernel/src/platform.rs`, `crates/epdf-kernel/src/app_functions.rs`. Modify `kernel.rs`, `settings.rs`, `fetch.rs`, `print.rs`, the built-in token list, `lib.rs`.

**Produces** (every later task calls these):

```rust
pub struct AppContext { pub document_id: Option<String> }
pub enum SaveOutcome { Saved, Cancelled }
/// What the host itself can do (`HostPlatform`).
pub trait HostPlatform {
    fn address_of(&self, uri: &str) -> Option<String>;
    fn open_uri(&self, address: &str) -> bool;                 // false: nobody opens it
    fn save_file(&self, file: SavedFile, cx: &SaveFileContext) -> Option<Promise<()>>;
    fn pick_file(&self, request: PickFileRequest) -> Option<Promise<Option<PickedFile>>>;
    fn alert(&self, message: &str, title: Option<&str>) -> bool;
}
/// `PlatformToken`, the built-in capability `platform`.
pub static PLATFORM: Token<PlatformCapability>;
impl PlatformCapability {
    pub fn address_of(&self, uri: &str) -> Option<String>;
    pub fn open_uri(&self, uri: &str) -> bool;
    pub fn save_file(&self, file: SavedFile, kind: SaveFileKind) -> Promise<SaveOutcome>;
    pub fn pick_file(&self, options: PickFileOptions) -> Promise<Option<PickedFile>>;
    pub fn alert(&self, message: &str, title: Option<&str>);
    pub fn is_replaced(&self, name: PlatformFunction) -> bool;
}
```

The Rust `HostPlatform` answers `false` or `None` where upstream leaves a member out, because a native host may have no way at all to open an address.

- [ ] **Step 1:** Port `platform.test.ts` and the platform cases of `settings.test.ts`.
- [ ] **Step 2:** Implement. A function the app gave wins over the host. An `AbortError` from a save is `Cancelled`. A failure in `open_uri` or `alert` goes to the kernel's report and doesn't reach the caller. `open_uri` opens nothing when `address_of` answers `None`. Which addresses those are is the host's answer, so the check in `crates/plugins/actions/src/external_uri.rs` stays where it is and the native host calls it (CU-H).
- [ ] **Step 3:** App functions are read at each call, so a settings change reaches the next one (`createAppFunctionsFollower`). An object that holds a function is replaced whole by a settings patch.
- [ ] **Step 4:** Commit: `feat(epdf-kernel): the platform capability`.

### Task CU-K4: Save, download and a closed print dialog

**Files:** Modify `crates/epdf-kernel/src/kernel.rs:3368-3400`, `print.rs`, the plugin context's `around_download`; callers of `save_with_signal` in `crates/epdf-viewer-host/src/lib.rs:374` and `documents.rs:253`; `crates/plugins/actions/src/lifecycle/document_events.rs`.

**Produces:** `Documents::download`, `download_with_signal`, `download_layer`, `download_layer_with_signal` (renamed from `save*`), `Documents::save(id: Option<&str>, options: SaveOptions) -> Promise<SaveOutcome>`, `PluginContext::after_save`, and `saving: bool` passed to each `around_download` wrap.

- [ ] **Step 1:** Do the rename alone and commit it. No behaviour change, all tests green.
- [ ] **Step 2:** Port `save.test.ts`, the changed `print.test.ts` and the actions plugin's `doc-events` cases. Expected: they fail.
- [ ] **Step 3:** Implement the save. One runs at a time per document id, even across a close and reopen. A read during a save is part of it. Unsaved state clears only after the hand-over worked, and stays when something changed since the file was made. The signal stops a save until the file is handed over, and not after. `after_save` runs last-registered first, and only for a save that worked. With nobody to save files it rejects `unsupported`.
- [ ] **Step 4:** Write `a_download_inside_save_file_returns` with the actions plugin installed: the app's save function awaits `download` of the same document. It resolves (Review Focus 2). Check whether [#218](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/218) still reproduces, and record it. It's a different door, `runDocumentVerb`, so don't assume this fixes it.
- [ ] **Step 5:** `document:download` calls `save`. A printer that rejects with `AbortError` ends the print, with no second try as pictures. Commit.

---

### Task CU-P1: Actions: the viewer's own UI and the policy

**Files:** Create `crates/plugins/actions/src/services/ui.rs`. Modify `services/ports.rs` (the `ui_adapter` slot), `contract.rs:598-720` (policy), `controller.rs`, `ffi/ports.rs`, `ffi/settings.rs`, `lifecycle/document_events.rs`.

**Consumes:** `PLATFORM` from CU-K3.

**Produces:** `ActionUi::{install, turn_off, adapter_with, open_uri, alert, go_to_page}`; `UiEffectOutcome::{Done, Withheld(String), Nobody}`; policy helpers `lets`, `allows`, `permits`, `starts_scripts`; `ActionPolicy.alert`; `register_page_navigator`, `register_submit_announcer`.

- [ ] **Step 1:** Remove the Rust half of the print check: the row check at `crates/plugins/actions/src/lifecycle/document_events.rs:144` and its tests at `:337-355`, and any case for it in `tooling/plugin-conformance/src/suites/actions.ts`. Upstream's `permits('print', …)` on the printer's path replaces it (D-1). `allows_print`, the document's own print permission, stays.
- [ ] **Step 2:** Port `ui-adapter.test.ts` and `public-contract.test.ts`, vectors included.
- [ ] **Step 3:** Port `services/ui.ts`. Adapters stack: the newest that has a handler gets the request. `set_ui_adapter(None)` removes them all and turns the viewer's own way off until its disposer runs, but a function the app gave the viewer still runs.
- [ ] **Step 4:** Defaults change from `adapter` to `allow`. The new `alert` row is `allow` for user and hover and `report` for lifecycle. `adapter` still parses. A refused address gives the action status `blocked`.
- [ ] **Step 5:** Commit.

### Task CU-P2: Actions: opening scripts and who started an effect

**Files:** Create `crates/plugins/actions/src/lifecycle/opening.rs`, `services/shown_page.rs`. Modify the dispatcher and script paths under `crates/plugins/actions/src/`, `crates/plugins/acrojs/src/{input,types}.rs`, `crates/plugins/stage/src/{connect,host_contract,settings}.rs`, `camera/write`, `navigation/`, `view/`.

**Produces:** `StartedBy { origin, source: Option<ActionSource>, event: Option<ActionTriggerEvent>, view: Option<StartedView> }` with `StartedView::{Opening, Stays}`; `DispatchOptions.started_by`; `ScriptFieldInput.pages`; the Stage's `navigate_for`, `reveal_for`, `may_move_view`, `is_in_view`.

- [ ] **Step 1:** Port `triggers.test.ts`, the acrojs page cases, and Stage's `opening-page.integration.test.ts` and `navigation/in-view.test.ts`.
- [ ] **Step 2:** Port the opening order: the opening page, start-up scripts, the rest of `OpenAction`, then the first page's open action. An effect counts once against the budget. `this.pageNum` is the shown page and `field.page` works.
- [ ] **Step 3:** Port the Stage's placement latch (`chosen`, `by_document`, `pending`). A page the app or the user chose is never moved by a document's opening script; that effect is `Withheld` with `the app or the user already chose a page`.
- [ ] **Step 4:** Run the Stage's behaviour tests and the actions differential. Commit the Stage and actions halves separately.

### Task CU-P3: Forms

**Files:** Modify `crates/plugins/form/src/services/{cursor,events,scripting}.rs`, `write/{activation,fill,focus,reset,script_effects,values}.rs`, `connect.rs`, `ffi`.

**Consumes:** `StartedBy`, `reveal_for`, `register_submit_announcer`.

**Produces:** `on_submitted` with `{ entries, url, method, format }`.

- [ ] **Step 1:** Port `script-origin.integration.test.ts`, `submit-form.integration.test.ts`, `focus.test.ts` and `validate-values.integration.test.ts`.
- [ ] **Step 2:** Pass who started it through every script effect, `reset_form_action` and `focus_for_script`; cursor moves carry their cause. `on_submitted` fires after the submission worked.
- [ ] **Step 3:** Commit.

### Task CU-P4: Link, outline, annotation, render, reveal, commands

**Files:** Modify `crates/plugins/link/src/controller.rs`, `crates/plugins/outline/src/controller.rs`, `crates/plugins/annotation/src/services/file_picker.rs`, `crates/plugins/render/src/commands.rs`, `crates/plugins/signature/src/write/place.rs`, `services/siblings.rs`, `ffi/mod.rs`, `crates/plugins/commands/src/controller.rs`.

**Produces:** `SignatureCapability::reveal(field)`.

- [ ] **Step 1:** Links and outline entries open through `PLATFORM.open_uri`; the annotation file prompt and the snapshot save use `pick_file` and `save_file`. A picker or opener the app installed the old way still wins. Port each plugin's changed tests, `click-then-pick.test.ts` included.
- [ ] **Step 2:** `reveal` moves the Stage to the field's box, centred across and 0.35 down, smooth. It does nothing without a Stage or for a field with no size. Port `reveal.integration.test.ts`.
- [ ] **Step 3:** Commands: write a test that closes a document and checks a `Weak` to its plugin is gone. The caches at `crates/plugins/commands/src/controller.rs:276-288` are keyed by id and may not have upstream's leak. If the test passes unchanged, keep it and change nothing.
- [ ] **Step 4:** Commit per plugin.

---

### Task CU-H: The native surface

**Files:** Create `crates/epdf-viewer-host/src/platform.rs`. Modify `lib.rs`, `api.rs`, `documents.rs`, `commands.rs`, `sync.rs`; `crates/plugins/signature/src/ffi/ports.rs:82`. Test: `crates/epdf-viewer-host/tests/`.

**Produces** (what the three wrappers wrap):

```rust
#[uniffi::export(with_foreign)]
pub trait ViewerPlatform: Send + Sync {
    fn support(&self) -> ViewerPlatformSupport;   // open_uri, save_file, pick_file, alert: bool
    fn open_uri(&self, address: String, document_id: Option<String>) -> Result<(), HostError>;
    fn save_file(&self, file: ViewerFile, context: SaveFileContext, completion: Arc<SaveFileCompletion>) -> Result<(), HostError>;
    fn pick_file(&self, request: PickFileRequest, completion: Arc<PickFileCompletion>) -> Result<(), HostError>;
    fn alert(&self, message: String, title: Option<String>, document_id: Option<String>) -> Result<(), HostError>;
}
// SaveFileCompletion: saved(), cancelled(), fail_with(HostFailure)
// PickFileCompletion: picked(ViewerFile), cancelled(), fail_with(HostFailure)
ViewerHost::set_platform(&self, platform: Option<Arc<dyn ViewerPlatform>>)
ViewerHost::save_document(&self, document_id: String, mode: SaveMode, cancel: Arc<CancelToken>) -> Result<SaveOutcome, ViewerError>
DocumentEvent::IdChanged { document_id: String, previous_document_id: String }
```

- [ ] **Step 1:** Write the Review Focus tests: `a_save_callback_that_throws_leaves_the_document_unsaved_and_the_next_save_runs`, the same for a dropped completion, `a_save_callback_can_read_the_document`, `an_open_uri_or_alert_callback_that_throws_leaves_the_kernel_running`, and `without_a_platform_links_and_downloads_go_where_they_went_before`.
- [ ] **Step 2:** Implement the kernel's `HostPlatform` over the slot, with `address_of` from `crates/plugins/actions/src/external_uri.rs`. Every foreign method returns `Result<_, HostError>`, so a foreign exception becomes an error and not a panic. A dropped completion fails its call.
- [ ] **Step 3:** With no `ViewerPlatform`, `document:download` hands its bytes to `StandardCommandsPlatform.save_file` as today and counts as saved.
- [ ] **Step 4:** Add claimed attributes to `SignatureSigner`. A new required method on a foreign trait breaks every app's signer, so it goes in a second optional trait, `SignatureSignerClaims`, passed beside the signer. Expose the claims on the parsed signature with a doc comment that they are unverified.
- [ ] **Step 5:** Make the `field` of a signing optional, add `reveal`, `author_id` and `on_submitted`.
- [ ] **Step 6:** Build the C# bindings now. A UniFFI enum variant named like its field's type has broken a release before (run 48604626342). Commit.

### Task CU-W: The browser bridge

**Files:** Modify `packages/core-wasm/src/{kernel,plugins,proxy,literal-keys,engine-bridge,rehydrate}.ts`, `redirect/*.ts`, `crates/epdf-web/src/`, `packages/rust-viewer-bundle`.

- [ ] **Step 1:** `createKernel` takes `platform`, `printer` and `fetch`, and the app functions in `settings`, as the TypeScript kernel does. Functions cross as pinned refs and are read at each call.
- [ ] **Step 2:** Compare exports: every symbol `packages/framework/{react,vue,svelte,angular,web}` and `packages/viewer/*` import from `@embedpdf/core` and `@embedpdf/plugin-*` resolves through the redirects to the Rust kernel's instance. `PlatformToken` and `DocumentsToken` must be the ones the Rust kernel answers.
- [ ] **Step 3:** Add core-wasm tests for save, a changed id, a stacked adapter, a scope read after close, and a claim made in JavaScript that reaches the Rust signer. Run `test:wasm`, `test:gc` and typecheck.
- [ ] **Step 4:** Check the Rust bundle under upstream's new strict CSP check. WebAssembly needs `'wasm-unsafe-eval'`; record what the check allows. Commit.

### Task CU-I: Integration

- [ ] **Step 1:** Merge the engine and signature-core branches into `research/catchup-2026-12-29`. Merge the docs branches if D-5 is accepted, dropping any correction the new engine contradicts.
- [ ] **Step 2:** Regenerate vectors, coverage files and API dumps. Then run every CU-C0 row again, plus `cargo fmt --all --check`, workspace clippy, clippy on `epdf-web` for wasm32, and `audit:kernel`.
- [ ] **Step 3:** Run upstream's viewer tests against the Rust bundle, and list each failure with its cause.
- [ ] **Step 4:** Time open, scroll and save against plugins-base on the Mac mini, one run at a time. Compare the same build across runs before calling anything a regression.
- [ ] **Step 5:** Re-check fork issues #103, #137, #166, #220, #221 and #233 against the new code, with a result for each in `reports/CU-I.md`. Commit.

**Done when:** every row is green or has a named cause that was there in CU-C0.

### Tasks CU-KT, CU-NET, CU-SW: The three wrappers

They run side by side after CU-I, each in its own worktree: Kotlin in the arm64 container for the Rust build, binding generation, sources, coverage check and any Gradle task that runs there, with a second container on `embedpdf-dev:amd64` (`embed-pdf-catchup1229-android`) only for the steps that need the x86_64 Android SDK or NDK, .NET in the main container with the osx rows on the Mac, Swift on the Mac.

| | Kotlin | .NET | Swift |
|---|---|---|---|
| Sources | `platforms/android/embedpdf/embedpdf/src/main/kotlin/com/embedpdf/` | `platforms/dotnet/EmbedPDF.Viewer/`, `Plugins/` | `platforms/apple/EmbedPDF/Sources/EmbedPDF/`, `Plugins/` |
| New save | `saveDocument(document, mode)` | `SaveDocumentAsync(document, mode, cancellationToken)` | `saveDocument(_:mode:)` |
| Platform | `ViewerPlatform`, a `suspend` `saveFile` and `pickFile` | `IViewerPlatform`, `Task`-returning | `ViewerPlatform` protocol, `async throws` |
| Coverage file | `platforms/android/kotlin-api-coverage.json` | `platforms/dotnet/csharp-api-coverage.json` | `platforms/apple/swift-api-coverage.json` |

Each does the same steps:

- [ ] **Step 1:** Write failing tests for: a save that is stored, cancelled and thrown; a picked file; a link opened through the platform; an alert; signing with no field; an email claim read back; `reveal`; the changed-id event; `authorId` on a drop; and one existing `ActionUiHandler` app that installs nothing new.
- [ ] **Step 2:** Wrap the surface from CU-H. Cancelling the task or token cancels the save until the file is handed over. The platform's `support` is worked out by the wrapper from what the app implements, so an app never fills it in.
- [ ] **Step 3:** Update the guides and API comments for the new members, state the unverified nature of claims, and correct text that says actions need an adapter to open a link.
- [ ] **Step 4:** Run the wrapper's whole suite, its coverage check and its docs build. Android's `docs.sh` is tried on arm64 first and falls back to the amd64 container, and Apple's runs on the Mac. Commit.

### Approval gate

- [ ] A fresh reviewer reads the whole branch against this plan and upstream's diff. Fix what it finds.
- [ ] Write the release notes in `docs/releases/` for swift.23, preview.19, dotnet.13 and android.16. They call out: the policy default `allow` and what that means for scripts' alerts and links; the print rule (D-1); `saveDocument` beside `save`; reopening a closing id; signature policy version 9; redaction apply and annotation export needing their permissions; and `GroupedParts`, which breaks the .NET record constructor and `Deconstruct`.
- [ ] Bump `packages/rust-viewer-bundle/package.json`. Re-pin until `check-dotnet-engine.sh` and `check-android-engine.sh` exit 0, as far as the unpushed runtime allows.
- [ ] Run each platform's docs build once more on the merged tip.
- [ ] Ask the maintainer to approve, one by one: the runtime push, the plugins fast-forward and push, the re-pin push, and the release train.

### Task CU-REL: Push and release (only on approval)

- [ ] Push the runtime branch first, `catchup/2026-12-29-runtime` to `research/multi-platform-rust-core`. The slice builds fetch `runtime-src` at that commit. Expected: a fast-forward from `e7735d3929`.
- [ ] Fast-forward plugins and push to `fork`. Hold every merge, Renovate included, until the train ends.
- [ ] Dispatch `release-train.yml` with `dry_run=false` and review at its `approve` gate. The runtime commit changed, so it rebuilds every slice.
- [ ] Regenerate the website pages from the three guides, push them on approval, and dispatch `pages.yml`. Close the issues CU-I showed fixed, on approval.

### Task CU-CLEAN: Cleanup

- [ ] Remove the two `embed-pdf-catchup1229*` containers, the runtime build container, their volumes after `docker inspect` shows no other user, the worktrees, bundles, and merged `catchup-2026-12-29*` branches. Leave the shared cache volumes and the three containers other jobs own.

## Estimate

The best measure is the last catch-up: 348 commits, planned on 2026-12-18 and released on 2026-12-22, with two large ports. This range is 129 commits and no single part is as large as sync or trust was. We expect two to three days of agent work to the approval gate, usage limits not counted, and then the release train.

The kernel and actions track is the long one: eight tasks in a row, against three for the engine and one for the certificates. CU-P2 is the likeliest to slip, since the opening order spans the actions plugin, the script engine, the Stage and forms at once. The runtime merge is the other risk. It has no conflicts, but a PDFium roll can still break a static slice, and nothing after CU-R starts until the slices link.
