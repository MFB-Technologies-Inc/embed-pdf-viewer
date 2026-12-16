# Test and tooling bugs Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
>
> **Before starting, read [`docs/conventions/agent-workflow.md`](../../conventions/agent-workflow.md) and the index, [`2026-12-15-open-bugs.md`](2026-12-15-open-bugs.md).** The index holds the triage evidence and the decisions (D1 to D6) the tasks refer to.

**Goal:** The signature tests, the vector check and `cargo fmt` pass on every machine, the rehearsal open keeps `sync`, and we know why the layout tests fail under load.

The rehearsal part is dropped: see CU-C6-D2 in [`decisions.md`](../../research/upstream-catchup-2026-12-14/decisions.md).

**Architecture:** Five independent tasks, each its own commit. Task 5 gathers evidence before it changes anything.

**Tech Stack:** TypeScript, vitest, Rust, GitHub Actions.

**Spec:** issues #116, #115, #120, #105 and #117.

## Global Constraints

- Branch from `research/multi-platform-rust-core-impl-plugins` at `b187013aa9` or later. Line numbers are from that commit; find each site by its symbol.
- Node, Rust, Kotlin and .NET run in the dev container (amd64 for Kotlin). Only Swift runs on the host.
- The failing test comes first. Run it and see it fail for the stated reason.
- No stress or repeat runs on a laptop. They go through GitHub Actions.
- Commit by explicit path, one commit per task, no AI attribution. No push, merge or pull request without approval.
- One changeset per directly affected package. `platforms/**` changes go in the next release notes instead.
- Tasks 1, 4 and 5 change upstream TypeScript. They need decisions D3 and D4, and nothing else under `packages/**` changes.

## Review Focus

1. A vector whose integer changes by 1 must still be stale. Pinned in Task 2.
2. `pnpm run vectors` on amd64 must not rewrite files that are only a rounding apart. Pinned in Task 2.
3. A rehearsal open with no `sync` sends the same request as today. Pinned in Task 4.
4. A caller's `now` with milliseconds must still give a valid OCSP answer. Pinned in Task 1.
5. A revoked certificate must still read as revoked after the OCSP change. Covered by the existing interop test in Task 1.

### Task 1: OCSP times are whole seconds (#116)

**Files:**
- Modify: `packages/core/signature/src/signers/test-authority.ts:455-470` (the OCSP answer)
- Modify: `packages/core/signature/test/revocation/interop.test.ts:118-130`
- Test: `packages/core/signature/test/revocation/test-authority.test.ts`

- [ ] **Step 1: Write the failing test** `'its OCSP times have no fraction of a second'`: with `now: () => new Date('2026-01-02T03:04:05.678Z')`, the checker reads `thisUpdate` as `2026-01-02T03:04:05.000Z` and `nextUpdate` as `2026-01-02T04:04:05.000Z`.
- [ ] **Step 2: Run** `npx vitest run test/revocation` in `packages/core/signature`. Expected: the new test fails with `.678Z`, and the 2 interop tests fail with `status: "WARNING"`.
- [ ] **Step 3: Truncate `producedAt`, `thisUpdate` and `nextUpdate`** to the second where the answer is built. Leave the authority's `now` alone, since certificates and the CRL use it too. Cite RFC 5280 section 4.1.2.5.2 in the comment.
- [ ] **Step 4: Test what OpenSSL can judge in the stored fixture.** certomancer wrote `signer.ocsp` with fractions, and its signature covers them, so it can't be edited. Expect `verified: true` and match `/^good$/m` in `output`, and drop the `status` check for this answer. The comment gives the reason: OpenSSL refuses its time format, not its age. Cost: OpenSSL no longer vouches for that answer's dates; our own checker still does, in the test above it.
- [ ] **Step 5: Run** the whole package. Expected: 633 of 633. Commit `test(core-signature): OCSP times without fractions, which OpenSSL refuses`.

### Task 2: `vectors:check` compares numbers as the replay does (#115, decision D5)

**Files:**
- Create: `tooling/plugin-conformance/src/same-vector.ts`
- Modify: `tooling/plugin-conformance/src/vectors.ts` (`writeVector`, `syncVector`)
- Test: `tooling/plugin-conformance/test/same-vector.test.ts`

**Interfaces:**
- Produces: `export function sameVector(a: string, b: string): boolean`. True when the texts are equal, or when both parse to values with the same shape, member order, strings and booleans, whose numbers are equal by `numbers_equal` (`crates/plugin-conformance/src/canonical.rs:31`).

- [ ] **Step 1: Write failing tests.** True for `{"x":0.5623790762907029}` and `{"x":0.562379076290703}`. False for `1` and `2`, for `1765843200000` and `1765843200001`, for `0.1` and `0.1000001`, for `{"a":1,"b":2}` and `{"b":2,"a":1}`, and for `[1]` and `[1,1]`. Then `syncVector(path, text, 'write')` returns `'current'` and leaves the file's bytes alone when only such a rounding differs.
- [ ] **Step 2: Run** `npx vitest run test/same-vector.test.ts` in `tooling/plugin-conformance`. Expected: FAIL, the module doesn't exist.
- [ ] **Step 3: Implement**, with the Rust rule: safe integers compare exactly, anything else within `1e-12 * max(|a|, |b|, 1)`. Compare the texts first, since nearly every file is identical.
- [ ] **Step 4: Run in an amd64 container:** `pnpm run vectors:check`, `pnpm run vectors`, `git status --short`, `pnpm run coverage:check`. Expected: the check passes, the write changes no file, and the coverage check gets past staleness. Report any coverage gap it then shows; #114 tracks those.
- [ ] **Step 5: Commit** `fix(plugin-conformance): a vector's last float digit may differ by platform`.

### Task 3: `cargo fmt --all --check` passes (#120)

**Files:**
- Modify: `crates/epdf-node/src/lib.rs`, `crates/pdfium/tests/documents.rs`

- [ ] **Step 1: Record the hashes:** `bash platforms/apple/apple-engine-hash.sh` and `bash platforms/android/android-engine-hash.sh`.
- [ ] **Step 2: Run** `cargo fmt -p epdf-node -p pdfium`. Expected: `git diff --stat` names only those two files.
- [ ] **Step 3: Run** `cargo fmt --all --check` (exit 0) and both hash scripts again. Expected: no change, because the Apple hash leaves out `tests/` directories and doesn't list `epdf-node`. The TypeScript payload hash (`packages/engine/runtime/scripts/runtime-payload-hash.sh`) leaves both files out for the same reasons, so this can land at any time.
- [ ] **Step 4: Commit** `style(epdf-node,pdfium): cargo fmt`.

### Task 4: The rehearsal open keeps `sync` and `annotationNamePrefix` (#105, decision D3)

Dropped: see CU-C6-D2 in [`decisions.md`](../../research/upstream-catchup-2026-12-14/decisions.md).

**Files:**
- Modify: `packages/engine/services/src/worker-host/RustSessionRehearsal.ts:75`, `packages/engine/services/src/worker-host/WorkerHost.ts:978-990`
- Test: `packages/engine/main/test/session-rust-rehearsal.test.ts`

**Interfaces:**
- Produces: `openFatMemory(docId: string, bytes: Uint8Array, options: { password?: string; sync?: SyncOpenRequest; annotationNamePrefix?: string }): DocumentSecurityProbeInfo`. An absent option is left out of the request.

- [ ] **Step 1: Write failing tests** on an engine with `rustRouting: { rustSession: true }`. Opened with `sync: true`, `doc.sync.snapshot()` resolves and a created annotation reaches `doc.sync.onChange`. With `annotationNamePrefix: 'p-'`, a created annotation's name starts with `p-`. With neither, the request has neither key.
- [ ] **Step 2: Run** `npx vitest run test/session-rust-rehearsal.test.ts` in `packages/engine/main`. It needs a runtime payload built with the Rust core. Expected: `Conflict` with reason `sync-disabled`, and a name without the prefix.
- [ ] **Step 3: Pass both fields through.** The Rust side already reads them (`SyncOpenRequest::parse`, `crates/epdf-engine/src/host.rs:4267`).
- [ ] **Step 4: Check the event path.** If the first test opens but hears no change, stop and report: the worker then drops the Rust session's sync facts, which is a larger change than this issue describes.
- [ ] **Step 5: Run** the file. Expected: PASS. Add a changeset for `@embedpdf/engine-services`. Commit `fix(engine-services): the rehearsal open keeps sync and the name prefix`.

### Task 5: Find out why the layout tests fail under load (#117)

**Files:**
- Create, then remove: `.github/workflows/tmp-viewer-flakes.yml`
- Modify, by what Step 2 shows: `packages/viewer/react/test/components.test.ts:72`, `packages/viewer/main/test/fullscreen.test.ts`, `packages/viewer/main/test/small-screens.test.ts:320`, `packages/core-wasm/test/kernel.test.ts:317`

- [ ] **Step 1: With approval to push, run the full `packages/**` suite 12 times in CI**, at this branch and at `origin/main`. On a failure, log the page's measured boxes, `document.fullscreenElement` and the frame times, and upload a screenshot.
- [ ] **Step 2: Write what each failure shows on #117.** "Measures the variant React draws" already waits up to 10 s for `short` and then measures the box once, so the likely fault is that second measurement. If `origin/main` fails too, prepare the report for upstream and let the maintainer file it.
- [ ] **Step 3: Fix only what the logs explain.** Wait for the condition the test asserts, with the file's `until(page, ...)`. For `kernel.test.ts:317`, use vitest's fake timers for the frame in place of a real 16 ms one. Don't raise a timeout or add a retry to hide a failure.
- [ ] **Step 4: Rerun the 12.** Expected: 0 failures in the tests changed. Remove the workflow. Commit `test(viewer,core-wasm): wait for the layout the test asserts`.
