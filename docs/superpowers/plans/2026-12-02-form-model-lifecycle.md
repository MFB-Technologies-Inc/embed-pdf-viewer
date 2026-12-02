# Form layer model lifecycle Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
>
> **Before starting, read [`docs/conventions/agent-workflow.md`](../../conventions/agent-workflow.md).** It holds the rules every task here assumes: node tooling never runs on the host; Rust, Kotlin and .NET run in the dev container (amd64 for Android); Swift and Xcode run on the host; no `git stash`, explicit-path commits, no push, merge or PR without the maintainer's approval; no AI attribution. Agents without `superpowers:` skills follow its "Executing a plan" section.

**Goal:** Close the error-handling and lifecycle gaps in the Swift and Kotlin form layer models and readers that the reviews of #62 left open, and cover the model paths no test reaches.

**Architecture:** Every fix lands in the two `FormLayerModel`s and the two reader models; no view, binding, engine or plugin code changes. Behaviour the platforms share is fixed on both in one task so they stay in step. Android-only gaps (the unguarded `unregister`, `start()` takeover, the strong `BoxTarget`, the reader's dropped commit) get Kotlin-only tasks. The open/close hang (#71) gets a code comment, not a timeout.

**Tech Stack:** Swift 6.2, Observation, Swift Testing (`EmbedPDFModelsTests`); Kotlin coroutines and `StateFlow`, JUnit4 (`:models:testDebugUnitTest`).

**Spec:** [#73](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/73) (all items), [#70](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/70), [#71](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/71) (comment only), [#77](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/77) (the "Models, both platforms" paragraph, Android's `ATOMIC` plus `NonCancellable` unload path, and Swift's 5-second polling only). Context: `docs/superpowers/plans/2026-11-30-native-form-layer.md` and its final fix report.

## Global Constraints

- Swift builds and tests run on the Mac host. Kotlin, Rust and any node tooling run in the dev container; node never runs on the host.
- No TypeScript behaviour changes under `packages/**`.
- No AI attribution in commits: no `Co-Authored-By`, no session line, no footer.
- No em dashes in prose, comments or commit messages.
- Every cited line number carries its file path.
- Commit prefixes: `fix(apple):`, `fix(android):`, `test(apple):`, `test(android):`, `docs(apple):`, `docs(android):`. Commit only the paths a task names.
- Swift tests never use `@testable import`. A test that needs an internal member reaches it through `package` access (as `widgetsRead` and `focusTargets` do) or `@_spi`.
- Changesets: none apply. `platforms/apple` and `platforms/android` have no `package.json`, so `.agents/skills/embedpdf-changesets/SKILL.md` has no package to cover.
- #71 stays open, deferred. Do not add a timeout to `commitDrafts`.
- Out of scope, owned by parallel plans: #69 and #74 and the view tests of #77 (views plan), #75, #78 and the assertion items of #77 (parity/docs plan), #76 (perf plan). The views plan runs after this one and may add a render-revision handshake to `FormLayerModel`; the Interfaces blocks below are what it builds on.

## Status of #73 items against `051d6da4c`

Checked against the current code. Line references in the issue point at `8981b9b5d` and some have moved.

| Item | Status | Task |
|---|---|---|
| Android `syncTargets` unguarded `registration.unregister()` | Present, now `FormLayerModel.kt:522` | 1 |
| `commitText`, `select`, `setTarget` skip `item.disabled` | Present: `FormLayerModel.swift:176-179`, `:316-319`, `:167-168`; `FormLayerModel.kt:260-263`, `:436-440`, `:250` | 2 |
| `commitText` reads the shared `lastRejection` after an `await` | Already fixed: `write` returns its own `Result` (`FormLayerModel.swift:506-523`, `FormLayerModel.kt:664-682`) and `commit` reads it | none |
| A `.rejected` commit drops the typed text | Present: only a failed write restores the draft (`FormLayerModel.swift:196`, `FormLayerModel.kt:297`) | 3 |
| A failed commit after unload resurfaces as a draft | Present | 3 |
| Android `unload` writes drafts from a stale snapshot | Present (`FormLayerModel.kt:215`, `:221`); removed by Task 3's reorder | 3 |
| `error` cleared by a rejected write; never by `activate` or `setTarget` | Present (`FormLayerModel.swift:516`, `:525-532`, `:168`; `FormLayerModel.kt:675`, `:684-687`, `:250`) | 4 |
| `setTarget` swallows its error | Already fixed: `press` calls `fail(error)` (`FormLayerModel.swift:168`) and `attempt` (`FormLayerModel.kt:250`) | none |
| `focus`, `focusNext` swallow errors and ignore the mode | Present (`FormLayerModel.swift:341-355`, `FormLayerModel.kt:462-477`) | 5 |
| `awaitedCursor` goes stale | Present (`FormLayerModel.swift:364-366`, `:443-447`; `FormLayerModel.kt:483`, `:562-566`) | 6 |
| `cursorRequested` publishes after the page unloaded | Present (same lines) | 6 |
| Android second `start()` leaves the first collecting | Present (`FormLayerModel.kt:595-606`). Swift's `start()` runs in the caller's task, so the caller owns that; no Swift change | 7 |
| Android `BoxTarget` holds the model strongly | Present (`FormLayerModel.kt:573`, an `inner class`) | 7 |
| Android `itemFlows` never pruned | Present (`FormLayerModel.kt:138`). Not fixed (recorded decision 5): pruning breaks `items(page)`'s "each call returns the same flow" contract for a view that holds the flow across an unload, and the map is bounded by page count. Task 7 adds a comment | 7 |
| Android `FormWidgetKey` public `data class` with `UInt` fields | Present (`FormLayerModel.kt:790-795`, `platforms/android/embedpdf/models/api/models.api:79-85`). Break taken now (recorded decision 1) | 10 |

Swift `Registration.unregister()` does not throw (`platforms/apple/EmbedPDF/Sources/EmbedPDF/Registration.swift:9-11`), so Task 1 has no Swift half.

## Test environments

Swift, on the host, against the published engine the package pins (`apple-engine-d180c7cfc165e8bc`); these tasks touch no engine code:

```bash
cd platforms/apple/EmbedPDF
xcodebuild test -scheme EmbedPDF-Package \
  -destination 'platform=iOS Simulator,id=5FA32A5D-6186-4C16-BE25-C87829DD1BFA' \
  -only-testing:EmbedPDFModelsTests/FormLayerModelTests
```

The simulator is the iPhone 17 the #62 work used; `xcrun simctl list devices available` finds another. Swap the `-only-testing` target for `EmbedPDFModelsTests/PDFReaderModelTests` where a task says so, and drop it for the full package run in Task 9.

Kotlin, in a dev container. The `embed-pdf-formlayer` container from #62 is gone. The arm64 `embedpdf-dev:latest` has no Android SDK; use the amd64 `embedpdf-dev:20261127-94822b7a9e29` (SDK and NDK r29), as #62 did. Bind-mount the repo at its host path so worktree git works, with a target volume and a gradle volume. Once:

```bash
bash packages/engine/runtime/scripts/fetch-libpdfium.sh linux-x64
PROFILE=dev bash platforms/android/build-aar.sh test   # baseline; touch crates/pdfium-sys/build.rs if the slice swap leaves a stale build script
```

Then per task:

```bash
cd platforms/android/embedpdf
./gradlew --no-daemon :models:testDebugUnitTest --tests '*FormLayerModelTest*'
```

Swap `*FormLayerModelTest*` for `*PdfReaderModelTest*` where a task says so. Remove the container and its two volumes when the work closes.

## Review Focus

1. A draft the form refuses is kept (Task 3), so every later `commitDrafts()` and the page's `unload` write it again, and the unload after a reader close writes it to a closed document. Expected: each retry lands in `lastRejection` again with no loop, and the closed-document write lands in the dead session's `error`, which nothing reads. Test in Task 3.
2. Three reader calls in a row, none started (open, close, open). Expected: the shown form is handed forward twice and its drafts land before the first `closeAll`. Test in Task 8.
3. A disabled toggle or button press. The new disabled guard must not stop `press` from running the widget's action. Expected: the action still runs, no value is written. Test in Task 2.
4. A cursor move whose main-thread hop lands after its page unloaded. Expected: `focusedWidget` keeps its old value. Test in Task 6.
5. Android `start()` called twice, then the second job cancelled. Expected: the first job is already cancelled, every target is released and none comes back. Test in Task 7.

---

### Task 1: Android `syncTargets` survives a document that closes mid-lend

**Files:**
- Modify: `platforms/android/embedpdf/models/src/main/kotlin/com/embedpdf/models/FormLayerModel.kt:503-525` (`syncTargets`)
- Test: `platforms/android/embedpdf/models/src/test/kotlin/com/embedpdf/models/FormLayerModelTest.kt`

**Interfaces:**
- Produces: `internal var targetAttached: (suspend (AnnotationRef) -> Unit)?` on Kotlin `FormLayerModel`, run after each `attachFocusTarget` returns and before the keep-or-release check. Tests close the document here, as `widgetsRead` lets them unload pages.

- [ ] **Step 1: Write the failing test** `aDocumentClosedWhileATargetIsLentDoesNotThrow`: `opened()`, set `model.targetAttached = { model.unload(page0); viewer.destroy() }` (first call only), `model.load(page0)` returns without throwing, then `assertTrue(model.focusTargets.isEmpty())`.
- [ ] **Step 2: Run it.** Expected: FAIL, the exception from `registration.unregister()` escapes `load`. If it passes, the engine's `unregister` does not throw after a destroy; report that and keep the fix anyway, since `release()` at `FormLayerModel.kt:544-550` guards the same call.
- [ ] **Step 3: Implement.** In `syncTargets`, invoke `targetAttached?.invoke(widget)` after the attach, and replace `registration.unregister()` at `FormLayerModel.kt:522` with `release(registration)`.
- [ ] **Step 4: Run `*FormLayerModelTest*`.** Expected: PASS.
- [ ] **Step 5: Commit** `fix(android): a form target lent as the document closes no longer throws` with the two files.

### Task 2: A disabled item takes no value and no target (both platforms)

**Files:**
- Modify: `platforms/apple/EmbedPDF/Sources/EmbedPDFModels/FormLayerModel.swift:156-179, :315-319`
- Modify: `platforms/android/embedpdf/models/src/main/kotlin/com/embedpdf/models/FormLayerModel.kt:239-263, :435-440`
- Test: `platforms/apple/EmbedPDF/Tests/EmbedPDFModelsTests/FormLayerModelTests.swift`, `platforms/android/embedpdf/models/src/test/kotlin/com/embedpdf/models/FormLayerModelTest.kt`

**Interfaces:**
- Produces: `commitText(_:for:)` / `commitText(text, item)` and `select(_:for:)` / `select(values, item)` return without writing when `item.disabled`, as they do outside `.fill`. `press` on a disabled signature or image box sets no target. `press` on a disabled toggle, button, text or choice box still runs the action. `commitDraft`, `commitDrafts` and `unload` stay ungated: they write text typed before.

- [ ] **Step 1: Write the failing tests**, same names on both platforms. Build each disabled item as a copy of the loaded one with `disabled` set, so the field itself takes writes and only the model's gate can refuse:
  - `aDisabledTextBoxTakesNoText`: `commitText("ACME", disabled billing.name)`; value stays `"Ada Lovelace"`, `committedText` nil.
  - `aDisabledChoiceTakesNoSelection`: `select(["DE"], disabled country)`; value unchanged from before.
  - `aDisabledSignatureBoxIsNoTarget`: `signing()`, the item whose `fieldRef == signing.field`, copied disabled; `press` it; `signatures.target()` is nil.
  - Review Focus 3: extend `pressingATextBoxRunsItsActionAndWritesNothing(disabled: true)` (it exists on both) to keep asserting the reset ran, so the guard is shown not to reach `activate`.
- [ ] **Step 2: Run** `FormLayerModelTests` (host) and `*FormLayerModelTest*` (container). Expected: the three new tests FAIL with the value written or the target set.
- [ ] **Step 3: Implement.** Add `!item.disabled` to the guards at `FormLayerModel.swift:177`, `:317` and `FormLayerModel.kt:261`, `:438`, and wrap the signature/image branch (`FormLayerModel.swift:167-168`, `FormLayerModel.kt:250`) in `if !item.disabled`. Update the type docs (`FormLayerModel.swift:14-16`, `FormLayerModel.kt:70-72`) and `press`'s doc to say a disabled box takes no value and becomes no target.
- [ ] **Step 4: Run both suites.** Expected: PASS.
- [ ] **Step 5: Commit** per platform: `fix(apple): a disabled form box takes no value or target`, `fix(android): ...` with the same subject.

### Task 3: A commit that does not land keeps its text only while its page is loaded (both platforms)

**Files:**
- Modify: `FormLayerModel.swift:129-147` (`unload`), `:172-201` (`commitText` doc, `commit`), `:18-25` (type doc)
- Modify: `FormLayerModel.kt:212-228` (`unload`), `:254-299` (`commitText` doc, `commit`), `:74-81` (type doc)
- Test: both `FormLayerModel` test files

**Interfaces:**
- Produces, both platforms: after a commit lands with a refused status or a failed write, its text is the widget's draft again if the widget's page is loaded at that moment; otherwise the draft stays gone and the outcome is only in `lastRejection` or `error`. `unload(page)` drops the page's items, drafts and held texts first, then starts the commits, so an unload's commit never restores a draft. Views that read `draft(for:)` after a refused `commitText` now get the refused text back.

- [ ] **Step 1: Write the failing tests**, both platforms:
  - `aRefusedCommitKeepsTheText`: `opened(validation: .scripts)`, date format on `billing.name` (as `rejectedWritePublishesLastRejection` sets it), `commitText("not a date")`; `draft == "not a date"`, `committedText == nil`, `lastRejection?.status == .rejected`. Then (Review Focus 1) `commitDrafts()` again: `lastRejection?.status == .rejected`, `draft == "not a date"`, `error == nil`.
  - `aFailedCommitAfterUnloadDoesNotComeBack`: load, `form.delete(billing.name)` behind the model's back (as `aFailedDraftWriteSignsNothing` does), `setDraft("ACME")`, `unload(page0)`, `commitDrafts()`; `draft == nil`, `error?.code == .notFound` (Kotlin `NOT_FOUND`).
  - Extend `rejectedWritePublishesLastRejection` with `draft == "not a date"` after the refused write.
- [ ] **Step 2: Run both suites.** Expected: `aRefusedCommitKeepsTheText` FAILS with a nil draft; `aFailedCommitAfterUnloadDoesNotComeBack` FAILS with the draft back.
- [ ] **Step 3: Implement.** In `commit`, restore the draft when `status != .applied && status != .unchanged` (Kotlin: `APPLIED`, `UNCHANGED`, or `null` for a failed or cancelled write), the draft slot is empty and `page(of: key)` / `pageOf(key)` is non-nil at landing. Reorder `unload` on both platforms: gather `(item, text)` pairs from the current drafts, drop the page's `pageReads`, items (Kotlin: and set its flow empty), drafts and held texts, clear `awaitedCursor`, release targets, then call `startCommit` for each pair. Kotlin computes the remaining drafts from `_drafts.value`, not a snapshot. Rewrite the type doc's "A commit that fails puts its text back as the widget's draft" to cover refusal and the loaded-page condition.
- [ ] **Step 4: Run both suites.** Expected: PASS, including `aRefusedDraftSignsNothing` and `commitDraftsWaitsForAnUnloadsCommit`.
- [ ] **Step 5: Commit** per platform: `fix(apple): a refused form commit keeps its text; an unloaded page's does not come back`, `fix(android): ...`.

### Task 4: `error` follows the last outcome (both platforms)

**Files:**
- Modify: `FormLayerModel.swift:53-55` (doc), `:156-170` (`press`), `:506-532` (`write`, `activate`)
- Modify: `FormLayerModel.kt:124-128` (doc), `:239-252`, `:664-687`
- Test: both test files

**Interfaces:**
- Produces: `error` doc: "The latest write that failed, cancellation aside: a value, a widget's action, a signature target or a cursor move. A value the form takes, an action that runs or a target that is set clears it; a value the form refuses leaves it." `write` clears `error` only when the status is not `.rejected`. A successful `activate` and a successful `setTarget` set `error` to nil. Task 5 adds the cursor-move failures.

- [ ] **Step 1: Write the failing tests**, both platforms:
  - `aRefusedWriteLeavesTheError`: `opened(validation: .scripts)`, date format on `billing.name`, delete `notes` behind the model and `commitText` on its stale item so `error` is `.notFound`; `commitText("not a date", billing.name)`; `error?.code` still `.notFound`.
  - `anActionThatRunsClearsTheError(target:)` (Kotlin: two tests, `anActionThatRunsClearsTheError` and `aTargetThatIsSetClearsTheError`): put an error in place the same way (on `signing()` for the target case, deleting `email`), then press `submit` (action) or the signature box (target); `error == nil`.
- [ ] **Step 2: Run both suites.** Expected: all FAIL.
- [ ] **Step 3: Implement** per the Interfaces line. On Swift, clear in `activate` after the call returns and after `setTarget` in `press`; on Kotlin, clear when `attempt` returns `true` in both places.
- [ ] **Step 4: Run both suites.** Expected: PASS.
- [ ] **Step 5: Commit** per platform: `fix(apple): form errors clear on any success and survive a refusal`, `fix(android): ...`.

### Task 5: `focus` and `focusNext` respect the mode and report failures (both platforms)

**Files:**
- Modify: `FormLayerModel.swift:338-355`
- Modify: `FormLayerModel.kt:458-477`
- Test: both test files

**Interfaces:**
- Produces: `focus(_:)` / `focus(item)` and `focusNext(backward:)` return `false` without a bridge call when `mode` is not `.fill`. A failure, cancellation aside, goes through `fail` into `error` and returns `false`. Signatures unchanged.

- [ ] **Step 1: Write the failing tests**, both platforms:
  - `focusOutsideFillTakesNothing`: zoom tool, `started`, `mode == .show`, load; `focus(name)` and `focusNext(backward: false)` return `false`, `focusedWidget == nil`. Then (#77 `takesCursor` outside fill) `form.focus(name.fieldRef)` on the capability returns `false`.
  - `aFailedFocusPublishesTheError`: load, `viewer.destroy()`, `focus(name)` returns `false`, `error?.code == .instanceClosed` (Kotlin `INSTANCE_CLOSED`).
  - `focusPublishesTheFocusedWidget` (#77 `focus` and `focusedWidget`): `focus(name)` returns `true` and `focusedWidget` becomes `name.annotationRef`, via `expectObserved`.
- [ ] **Step 2: Run both suites.** Expected: the first two FAIL; the third may already pass (it pins existing behaviour).
- [ ] **Step 3: Implement** per the Interfaces line. Kotlin replaces `quietly` with `attempt` in both functions. Update both doc comments.
- [ ] **Step 4: Run both suites.** Expected: PASS.
- [ ] **Step 5: Commit** per platform: `fix(apple): form focus moves respect the layer mode and report failures`, `fix(android): ...`.

### Task 6: The awaited cursor and the cursor hop stay current (both platforms)

**Files:**
- Modify: `FormLayerModel.swift:363-366` (`controlBlurred`), `:394-412` (the hop in `syncTargets`), `:442-447` (`cursorRequested`)
- Modify: `FormLayerModel.kt:483` (`controlBlurred`), `:562-566`, `:583-587` (`BoxTarget.focus`)
- Test: both test files

**Interfaces:**
- Produces: Swift `package var cursorHop: (@MainActor (AnnotationRef) async -> Void)?`, Kotlin `internal var cursorHop: (suspend (AnnotationRef) -> Unit)?`, run in the main-thread hop before `cursorRequested`. `controlBlurred(item)` clears `awaitedCursor` when it is `item.annotationRef`, then notifies the form. `cursorRequested(widget)` returns without change when no loaded item has `widget`, and sets `awaitedCursor` only when `focusedWidget != widget`.

- [ ] **Step 1: Write the failing tests**, both platforms, each with `started`:
  - `refocusingTheFocusedBoxStillLetsItBlur`: `focusName`, `focus(name)` again, then `expectObserved({ focusedWidget }, equals: nil) { controlBlurred(name) }`.
  - `aBlurOfTheAwaitedBoxReleasesTheCursor`: `focus(name)` with no `controlFocused` (an editor that never takes focus), then the same `expectObserved` on `controlBlurred(name)`.
  - `aCursorMoveIntoAnUnloadedPageIsNotPublished` (Review Focus 4): `cursorHop = { _ in model.unload(page0) }`, `focus(name)`; `focusedWidget == nil`.
  - `theBoxTheCursorMovesIntoKeepsItWhileTheLeftBoxBlurs` must keep passing: the blurred box there is not the awaited one.
- [ ] **Step 2: Run both suites.** Expected: the three new tests FAIL. If either blur test passes before the fix, the form emits no nil focus change for that path; report it and keep the test as a pin.
- [ ] **Step 3: Implement** per the Interfaces line.
- [ ] **Step 4: Run both suites.** Expected: PASS.
- [ ] **Step 5: Commit** per platform: `fix(apple): the form's awaited cursor clears on blur and skips unloaded pages`, `fix(android): ...`.

### Task 7: Android observation takeover, weak targets, `itemFlows` note

**Files:**
- Modify: `FormLayerModel.kt:138` (comment), `:573-588` (`BoxTarget`), `:590-606` (`start`)
- Test: `FormLayerModelTest.kt`

**Interfaces:**
- Produces: `start()` cancels the job the previous `start()` returned before it launches the next; signature unchanged (`public fun start(): Job`). `BoxTarget` becomes a private top-level or nested (not `inner`) class taking `widget`, the `AtomicReference<Set<AnnotationRef>>` of cursor boxes, a `WeakReference<FormLayerModel>` and the `CoroutineScope`; its `focus` returns `false` once the model is gone.

- [ ] **Step 1: Write the failing tests**:
  - `aSecondStartStopsTheFirst` (Review Focus 5): `first = start()`, `second = start()`, `first.join()` returns and `first.isCancelled`; `second.cancelAndJoin()`; `focusTargets` empty after a `load` lent them.
  - `aLentTargetDoesNotHoldTheModel`: make a model in a helper function that loads page 0 (targets lent) and returns only `WeakReference(model)`; loop up to ten times on `System.gc()` and a short `delay`; the reference clears. The engine keeps the targets registered throughout.
- [ ] **Step 2: Run `*FormLayerModelTest*`.** Expected: both FAIL (`first.join()` hangs until the test timeout: bound it with `withTimeout(5_000)`).
- [ ] **Step 3: Implement** per the Interfaces line; keep a private `observing: Job?`. At `FormLayerModel.kt:138` add: the map grows by one flow per page ever read and is not pruned, since a view may hold a page's flow across an unload.
- [ ] **Step 4: Run `*FormLayerModelTest*`.** Expected: PASS. If the GC test is flaky across five runs, drop it and say so in the commit body.
- [ ] **Step 5: Commit** `fix(android): a second form start takes over, and lent targets hold the model weakly`.

### Task 8: The reader hands uncommitted drafts forward (#70), and the unbounded wait is documented (#71)

**Files:**
- Modify: `platforms/android/embedpdf/models/src/main/kotlin/com/embedpdf/models/PdfReaderModel.kt:240-289`
- Modify: `platforms/apple/EmbedPDF/Sources/EmbedPDFModels/PDFReaderModel.swift:228-235` (comment only)
- Test: `platforms/android/embedpdf/models/src/test/kotlin/com/embedpdf/models/PdfReaderModelTest.kt`, `platforms/apple/EmbedPDF/Tests/EmbedPDFModelsTests/PDFReaderModelTests.swift`

**Interfaces:**
- Produces (Kotlin, private): `private var uncommittedForm: FormLayerModel?`, the form whose drafts the newest queued call writes once it starts. `supersede()` sets it to `shownForm() ?: uncommittedForm` before it cancels `newest`. The work in `close()` and `load()` starts with `commitDrafts(takeUncommittedForm())`, which reads and clears the field. `close()` and `load()` no longer capture `shownForm()` themselves. Public API unchanged on both platforms.

- [ ] **Step 1: Write the failing test** (Kotlin) `theFormsDraftsCommitWhenTheirCallIsSupersededBeforeItStarts(firstCloses: Boolean)` as two `@Test`s over one helper, after `draftsCommitBeforeTheDocumentCloses` (`PdfReaderModelTest.kt:215-230`): open `form_fields`, load page, `setDraft("Drafted")`, `val first = launch { if (firstCloses) model.close() else model.open(Fixture.bytes("report")) }`, then directly `model.open(Fixture.bytes("features"))`, `first.join()`, `form.unload(page)`, `form.commitDrafts()`; `form.error.value == null`, `form.draft(box) == null`. The test dispatcher queues the first call's work behind the second's `onMain`, so the first is cancelled before it starts. Add Review Focus 2 as a third test: `launch { open(report) }`, `launch { close() }`, then `open(features)`; same assertions.
- [ ] **Step 2: Run `*PdfReaderModelTest*`.** Expected: FAIL with `instance-closed` in `form.error`, the failure #70 describes.
- [ ] **Step 3: Implement** per the Interfaces block.
- [ ] **Step 4: Write the Swift pin** `theFormsDraftsCommitWhenTheirCallIsSuperseded(firstCloses:)` in `PDFReaderModelTests.swift`, the same flow with `async let first: Void = ...` then `await model.open(...)`, `await first`. Swift has no gap (its `SerialCalls` runs a cancelled call's work, and `commitDrafts(of:)` runs in a task of its own), so this passes before and after; it keeps the platforms pinned to one behaviour.
- [ ] **Step 5: Document #71.** On the commit helper of each reader (`PdfReaderModel.kt:270-278` and `PDFReaderModel.swift:228-235`), which both `open` and `close` call, add: "Nothing bounds this wait: a form write that never returns holds this open or close, and every call behind it. See #71; no timeout until a hung write has been seen." No code change.
- [ ] **Step 6: Run** `*PdfReaderModelTest*` (container) and `EmbedPDFModelsTests/PDFReaderModelTests` (host). Expected: PASS.
- [ ] **Step 7: Commit** `fix(android): a superseded reader call hands its form's drafts to the next` (Kotlin files) and `docs(apple): note the reader's unbounded draft commit` (Swift files plus the Swift test).

### Task 9: Model test gaps from #77 (both platforms)

**Files:**
- Test: both `FormLayerModel` test files; no source changes. If a test exposes a bug, stop and report it rather than fixing it here.

**Interfaces:**
- Consumes: Task 2 to Task 7 behaviour. Already covered there and not repeated: `focus`, `focusedWidget` (Task 5), `takesCursor` outside fill (Task 5), signature press (Task 2 disabled case; the enabled case below).

- [ ] **Step 1: Write the tests**, same names on both platforms:
  - `showModeIgnoresCommitTextAndSelect`: zoom tool, `started`, `.show`; `commitText("ACME", name)` and `select(["DE"], country)` leave both values unchanged and `committedText` nil.
  - `designModeTakesNoInput`: a viewer with `annotation: ""` (as `resetBox` builds it) on `form_fields`, `activateTool("form-edit")`, assert `form.layerMode() == .design` first, `started`; `press`, `commitText`, `select` change nothing; `form.focus(name.fieldRef)` returns `false`.
  - `pressingASignatureBoxMakesItTheTarget`: `signing()`, press the signature field's item; `signatures.target() == signing.field`, `error == nil`.
  - `stoppingReleasesEveryTarget`: `started`, load, `focusTargets` non-empty; cancel the observation (Swift: `observing.cancel()` then `await observing.value`; Kotlin: `cancelAndJoin()`); `focusTargets` empty.
  - `aReadOnlyReloadDropsTheTarget`: `started`, load, the `notes` box's widget is in `focusTargets`; `form.update(notes, FormFieldPatch(readOnly: true))`; `expectObserved` until it is not.
  - Kotlin only, `unloadCommitsAfterTheScopeIsCancelled`: a model over `CoroutineScope(Job() + Dispatchers.Main.immediate)` instead of `this`; load, `setDraft("Drafted")`, cancel that scope, `unload(page0)`, `commitDrafts()`; value is `"Drafted"`. A second case cancels the scope right after `unload` instead of before.
- [ ] **Step 2: Remove the polling.** Swift `unloadCommitsPendingDraft` (`FormLayerModelTests.swift:178-194`) and the `expectValue` helper (`FormLayerModelTests.swift:210-218`) wait up to 5 seconds because `unload` commits in a detached `Task`; replace each poll with `await opened.model.commitDrafts()` (it waits for an unload's commits) and a direct `#expect` on the value. Do the same for Kotlin `expectValue` (`FormLayerModelTest.kt:107-113`) and its callers. Delete both helpers once unused.
- [ ] **Step 3: Run both suites.** Expected: PASS. A new test that fails is a finding: report it with the failure text.
- [ ] **Step 4: Full runs.** Host: the full `xcodebuild test -scheme EmbedPDF-Package` on the simulator. Container: `./gradlew --no-daemon :models:testDebugUnitTest :models:apiCheck`. Expected: PASS, and `apiCheck` shows no change (every new member is `internal` or `package`).
- [ ] **Step 5: Commit** per platform: `test(apple): cover the form model's modes, targets and signature press`, `test(android): ...`.

### Task 10: `FormWidgetKey` off the binary surface

Decided 2026-12-02: take the binary break now, in one release. The key stops being a data class and its object number becomes a `Long`, so no member has a mangled JVM name. Kotlin is pre-1.0 (`0.0.0-android.8`), but `FormWidgetKey` ships today, so apps compiled against it break; the release notes say so.

The public surface today (`platforms/android/embedpdf/models/api/models.api:79-91`): a synthetic primary constructor `<init>(FormFieldRef, I, DefaultConstructorMarker)`, `<init>(FormFillItem)`, `component1`, `component2-pVg5ArA`, `copy-Qn1smSk` and its `$default`, `getAnnotObjectNumber-pVg5ArA`, `getFieldRef`, `equals`, `hashCode`, `toString`.

Call sites, all through the `FormFillItem` constructor, none reading `annotObjectNumber` off a key: `FormLayerModel.kt:217`, `:220`, `:271`, `:307`, `:327`, `:410`, `:444`, `:448`, `:451`, `:758`; `platforms/android/embedpdf/compose/src/main/kotlin/com/embedpdf/compose/FormLayer.kt:215`, `:230`, `:265`; `FormLayerModelTest.kt:282`, `:299`. They keep compiling unchanged. The one `UInt` to `Long` conversion is in the item constructor. `platforms/android/kotlin-api-coverage.json` has no entry for the type today.

**Files:**
- Modify: `FormLayerModel.kt:785-795`, `platforms/android/embedpdf/models/api/models.api:79-91` (regenerated), `platforms/android/kotlin-api-coverage.json` only if its checker flags the type
- Test: `FormLayerModelTest.kt`
- Create or modify: `docs/releases/0.0.0-android.9.md` (the next Android release; create it if no one has yet, in the shape of `docs/releases/0.0.0-android.8.md`)

**Interfaces:**
- Produces: `public class FormWidgetKey(public val fieldRef: FormFieldRef, public val annotObjectNumber: Long)` with hand-written `equals`, `hashCode` and `toString`, and no `copy` or `componentN`. `public constructor(item: FormFillItem) : this(item.fieldRef, item.annotObjectNumber.toLong())`. The `.api` dump for the type then lists exactly: `<init>(FormFieldRef, J)`, `<init>(FormFillItem)`, `equals`, `getAnnotObjectNumber ()J`, `getFieldRef`, `hashCode`, `toString`.

- [ ] **Step 1: Write the tests** in `FormLayerModelTest.kt`:
  - `aWidgetKeyIsEqualByFieldAndObjectNumber`: two keys from the same item are equal with equal hashes; `FormWidgetKey(item.fieldRef, item.annotObjectNumber.toLong())` equals `FormWidgetKey(item)`; a key with `annotObjectNumber + 1` is not equal.
  - `aWidgetKeyCarriesTheFullObjectNumber`: an item copied with `annotObjectNumber = UInt.MAX_VALUE` gives a key whose `annotObjectNumber == 4_294_967_295L`, so the conversion does not sign-extend.
- [ ] **Step 2: Run `*FormLayerModelTest*`.** Expected: FAIL to compile (no `Long` constructor).
- [ ] **Step 3: Implement** per the Interfaces block, and update the type's KDoc to say the object number is the item's `annotObjectNumber` as a `Long`.
- [ ] **Step 4: Regenerate and check.** `./gradlew --no-daemon :models:apiDump`; the `FormWidgetKey` block in `models.api` matches the Interfaces list, with no `copy-*`, `component*` or `-pVg5ArA` names. Then `:models:apiCheck`, `*FormLayerModelTest*` and `:compose:testDebugUnitTest`, and `python3 scripts/check-api-coverage.py --platform kotlin`. Expected: PASS.
- [ ] **Step 5: Release note.** Under `## Breaking changes from 0.0.0-android.8` in `docs/releases/0.0.0-android.9.md`, one paragraph in the house voice, no em dashes, linking the commit: `FormWidgetKey` in `embedpdf-models` is no longer a data class and its `annotObjectNumber` is a `Long`, not a `UInt`. Its `copy` and `componentN` are gone, its constructor from a field and number takes a `Long`, and the getter is now plain `getAnnotObjectNumber()` with no mangled JVM name, so code compiled against 0.0.0-android.8 that uses any of those must be rebuilt, and code that passes a `UInt` must call `toLong()`. Keys made from a `FormFillItem`, and their equality and hashing, are unchanged.
- [ ] **Step 6: Commit** `fix(android)!: FormWidgetKey is a plain class with a Long object number` with the source, the test, the dump, any coverage change and the release note.

## Recorded decisions

Made by the user on 2026-12-02. Tasks implement them as written; do not reopen them.

1. Task 10 is required: `FormWidgetKey` takes the binary break now. It stops being a data class and its `UInt` object number becomes a `Long` in the same release, which removes the mangled JVM names #73 names. The Android release notes flag the break.
2. Task 3: a draft whose commit fails or is refused after its page unloaded is dropped, its outcome left in `error` or `lastRejection`; it does not reappear when the page loads again. Cost: text typed into a field that then fails to write off screen is gone.
3. Task 3: a refused commit keeps its text as the draft. Cost: every later `commitDrafts()` and unload tries it again.
4. Task 5: a failed `focus` or `focusNext` lands in `error`, so an app that shows `error` shows focus failures too.
5. Task 7: `itemFlows` stays unpruned, with a comment at `FormLayerModel.kt:138` saying why.
