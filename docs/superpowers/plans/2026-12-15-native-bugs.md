# Native cancel, script boot and search clear Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
>
> **Before starting, read [`docs/conventions/agent-workflow.md`](../../conventions/agent-workflow.md) and the index, [`2026-12-15-open-bugs.md`](2026-12-15-open-bugs.md).** The index holds the triage evidence and the decisions (D1 to D6) the tasks refer to.

**Goal:** A native cancel reaches all the signature calls, a slow script engine no longer fails a harmless script, and clearing a search always empties the model.

**Architecture:** Three independent fixes. The first two are in shared Rust, so all three native platforms get them. The third is the same small change in the Swift, Kotlin and .NET search models.

**Tech Stack:** Rust (UniFFI), Swift, Kotlin, C#.

**Spec:** issues #106, #118 and #100.

## Global Constraints

- Branch from `research/multi-platform-rust-core-impl-plugins` at `b187013aa9` or later. Line numbers are from that commit; find each site by its symbol.
- Node, Rust, Kotlin and .NET run in the dev container (amd64 for Kotlin). Only Swift runs on the host.
- The failing test comes first. Run it and see it fail for the stated reason.
- No stress or repeat runs on a laptop. They go through GitHub Actions.
- Commit by explicit path, one commit per task, no AI attribution. No push, merge or pull request without approval.
- One changeset per directly affected package. `platforms/**` changes go in the next release notes instead.
- Swift tests never use `@testable import`; test-only API is `@_spi(Testing) public`.
- Tasks 1 and 2 change crates in `APPLE_CRATES`, so they move the Apple and Android engine hashes. Land them before the next engine build, not after it.

## Review Focus

1. A cancel arrives after `fill` has staged its change: the edit stays and the caller sees the cancel, as upstream. Pinned in Task 1.
2. `cancelPending` is itself cancelled: the signing must stay parked and usable. Pinned in Task 1.
3. A document's own scripts run too long at boot: that must still hit the 50 ms budget. Pinned in Task 2.
4. A search starts right after a clear: the clear must not wipe the new hits. Pinned in Task 3.
5. A clear that the plugin refuses must leave the hits alone. Pinned in Task 3.

### Task 1: The five signature calls pass their signal (#106)

**Files:**
- Modify: `crates/plugins/signature/src/ffi/mod.rs` (`prepare_signature`, `cancel_pending`, `fill_field`, `clear_field`, `place_mark`)
- Modify: `platforms/android/embedpdf/embedpdf/src/main/kotlin/com/embedpdf/Signature.kt`, `platforms/apple/EmbedPDF/Sources/EmbedPDF/Plugins/Signature.swift`, `platforms/dotnet/EmbedPDF.Viewer/Plugins/Signature.cs` (doc comments that say a cancel doesn't stop these)
- Test: `crates/plugins/signature/tests/ffi.rs`

- [ ] **Step 1: Write five failing tests** with the file's `cancelled_right_behind` helper (`crates/plugins/signature/tests/ffi.rs:811`). Each expects the code `operation-cancelled`, plus: `a_prepare_cancelled_right_behind_its_call_parks_nothing` (no pending signing, no `signatures.prepare` in the log), `a_cancel_pending_cancelled_right_behind_its_call_leaves_it_parked`, `a_fill_...stages_nothing`, `a_clear_...stages_nothing` and `a_place_...stages_nothing` (no `apply` in the log).
- [ ] **Step 2: Write** `a_fill_cancelled_after_its_change_is_staged_keeps_the_change`: hold the engine's `apply`, cancel, release, and expect `operation-cancelled` with the appearance written.
- [ ] **Step 3: Run** `cargo test -p epdf-plugin-signature --features uniffi --test ffi`. Expected: the five fail because the work was sent. If one already passes, its call reached no await before the cancel: hold its first engine call instead.
- [ ] **Step 4: Implement** as `sign` does: `epdf_ffi::signalled(|signal| Ok(c.prepare_signature(input, with_signal(signal))))`, and the same for the other four. Delete `none()` in this file if nothing uses it.
- [ ] **Step 5: Handle a call that still writes.** `adfd273901` had to add `rt::host_turn` (`crates/epdf-kernel/src/rt.rs:373`) because `Promise::spawn` polls inline. If a test from Step 1 still fails, wait for `host_turn` at the point where upstream awaits, and nowhere else.
- [ ] **Step 6: Run** the crate's tests and the signature vectors. Expected: PASS. Add one held-call test per wrapper for `fill`, next to the test `adfd273901` added in `SignatureTest.kt`, and in the Swift and .NET signature suites.
- [ ] **Step 7: Commit** `fix(signature): a native cancel reaches prepare, cancelPending, fill, clear and place`.

### Task 2: A slow boot is not the script's fault (#118, decision D6)

**Files:**
- Modify: `crates/plugins/actions/src/ffi/sandbox.rs` (`boot`, `invoke`, `check_script_engine`)
- Test: `crates/plugins/actions/tests/ffi_sandbox.rs`

- [ ] **Step 1: Write failing tests** over a stub `ScriptEngine` that records each `(program, limit)` and answers from a list. `a_boot_without_document_scripts_gets_the_prelude_limit`: the second evaluation's limit is `1000`. `a_boot_with_document_scripts_keeps_the_script_budget`: it is `50`. `a_failed_boot_is_what_the_check_reports`: when boot times out, `check_script_engine` returns `Ok(ScriptCheck { alerts: vec![], error: Some(e), disposed: true })` with `e.kind` `Budget`, and the script is never evaluated.
- [ ] **Step 2: Run** `cargo test -p epdf-plugin-actions --features uniffi --test ffi_sandbox`. Expected: the first sees `50`, and the third gets `Err` with "The script sandbox has been disposed".
- [ ] **Step 3: Implement.** `boot` passes a budget whose `max_execution_ms` is `PRELUDE_LIMIT_MS` when `sources` is empty. `check_script_engine` keeps the boot's output and returns it as the check when it has an `error`.
- [ ] **Step 4: Run** the crate's tests, then the .NET suite once. Expected: PASS. A boot timeout would now make `ADeepRecursionIsABudgetFailure` pass for the wrong reason, so have it also assert that the error's message is not `Script execution exceeded its time budget`.
- [ ] **Step 5: Commit** `fix(actions): starting a script realm doesn't spend the script's budget`.
- [ ] **Step 6: Confirm in CI.** With approval to push, run a temporary workflow that repeats `JintScriptEngineTests` 200 times on linux-x64 for net10.0 and net11.0. Expected: 0 failures (before, 2 of 8 framework runs had one). Remove the workflow.

### Task 3: A clear empties the search model at once (#100)

**Files:**
- Modify: `platforms/apple/EmbedPDF/Sources/EmbedPDFModels/SearchModel.swift` (`clearButtonTapped`, the `failure` closure)
- Modify: `platforms/android/embedpdf/models/src/main/kotlin/com/embedpdf/models/SearchModel.kt` (the same two places)
- Modify: `platforms/dotnet/EmbedPDF.Models/SearchModel.cs` (`ClearAsync`, the failure handler)
- Test: `SearchModelTests.swift`, `SearchModelTest.kt`, `SearchModelTests.cs`

**Interfaces:**
- Produces: a private `emptySession()` on each model (`EmptySession()` in C#). It sets the status to idle, the active index to none, the count to 0, the progress to 0 of 0, the query to none, and the hits and per-page counts to empty. It leaves `highlight` and `error` alone.

- [ ] **Step 1: Write the failing test on each platform**, `aClearLandsWhenTheObservationEndsMeanwhile`. Search for `the`, start the observation, and hold the clear's refresh with the model's `readFinished` hook. Cancel the observation, wait for it to end, release the hook, and await the clear. Expect no hits, a count of 0 and an idle status.
- [ ] **Step 2: Write** `aSearchRightAfterAClearKeepsItsHits` (clear, then submit `the`, both awaited: the hits equal the capability's) and `aRefusedClearKeepsTheHits`.
- [ ] **Step 3: Run them.** Swift, on the host: `swift test --package-path platforms/apple/EmbedPDF --filter SearchModelTests`, after `bash platforms/apple/build-xcframework.sh`. Kotlin: `PROFILE=dev bash platforms/android/build-aar.sh test`. .NET: `dotnet test platforms/dotnet/EmbedPDF.Models.Tests`. Expected: the first test fails with the old hits.
- [ ] **Step 4: Implement.** After a clear succeeds, call `snapshots.invalidate()`, then `emptySession()`, then refresh as now. `invalidate()` comes first so that a read begun before the clear can't put the old hits back. The failure handlers call `emptySession()` too and keep setting `error` and `highlight` themselves.
- [ ] **Step 5: Leave a comment on `SnapshotRefresh.run`** on each platform: a refresh started by an action can still be dropped when an observation ends, so an action whose result must land writes it itself.
- [ ] **Step 6: Run** the three suites. Expected: PASS. Commit `fix(models): clearing a search empties the model whatever its observation does`.
