# Kotlin: Cancel the Kernel Token From the Cancellation Handler Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
>
> **Before starting, read [`docs/conventions/agent-workflow.md`](../../conventions/agent-workflow.md).** It holds the rules every task here assumes: node tooling never runs on the host; Rust, Kotlin and .NET run in the dev container (amd64 for Android); Swift and Xcode run on the host; no `git stash`, explicit-path commits, no push, merge or PR without the maintainer's approval; no AI attribution. Agents without `superpowers:` skills follow its "Executing a plan" section.

**Goal:** A cancel of a Kotlin facade call reaches the kernel's `CancelToken` on the thread that cancels the coroutine, so a signer that answers on another thread after the cancel no longer seals.

**Architecture:** `bridgedCancellable` (`platforms/android/embedpdf/embedpdf/src/main/kotlin/com/embedpdf/Bridging.kt:68-130`) waits for the kernel's answer with `answer.await()` and calls `token.cancel()` in its `catch`, which runs only once the caller's dispatcher resumes it (`Bridging.kt:101-109`). The wait becomes a `suspendCancellableCoroutine` whose `invokeOnCancellation` handler calls `token.cancel()`. kotlinx.coroutines runs that handler synchronously inside `Job.cancel()`, before it dispatches the resumption, which is what Swift's `withTaskCancellationHandler { } onCancel: { token.cancel() }` does (`platforms/apple/EmbedPDF/Sources/EmbedPDF/PDFError.swift:171-180`). Everything after the wait (the non-cancellable wait for the answer, `onDiscard`, `keepResolved`, `token.close()`) is unchanged. Every caller goes through `PdfViewer.callCancellable` (`platforms/android/embedpdf/embedpdf/src/main/kotlin/com/embedpdf/PdfViewer.kt:383-390`), so no call site changes.

**Tech Stack:** Kotlin, kotlinx.coroutines 1.11.0 (`platforms/android/embedpdf/gradle/libs.versions.toml:9`), JUnit 4 on the JVM, Gradle in the amd64 dev container. No Rust change: `CancelToken::cancel` is already idempotent and thread-safe (`crates/epdf-ffi/src/cancel.rs:36-48`).

**Spec:** https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/80

## Global Constraints

- Kotlin/Gradle and Rust work run in the dev container (`.devcontainer/README.md`, container `embed-pdf`, amd64 only for the Android SDK). Never run node, npm, npx, pnpm or any node tooling on the host.
- No TypeScript behavior changes under `packages/**`.
- Commits carry no AI attribution: no `Co-Authored-By`, no session URL, no generated-by footer.
- Prose (KDoc, README, commit bodies) has no em dashes.
- Every cited line number carries its file path.
- Changesets: none apply. `platforms/android` has no `package.json`, and `.agents/skills/embedpdf-changesets/SKILL.md` covers publishable npm packages only. Record that reason in the PR.
- Comments follow `docs/conventions/comments.md`: present tense, no issue or plan references, no history ("used to", "now").
- Only `platforms/android/**` and `docs/releases/0.0.0-android.9.md` change. Do not edit `docs/releases/0.0.0-android.8.md:15`; it describes a shipped release (tag `0.0.0-android.8`).

## Review Focus

1. Cancel from the main thread (a PIN prompt's Cancel tap): the handler now runs `token.cancel()` and its kernel hook on that thread. It takes one mutex and runs the abort hook, as Swift already does; nothing in it may block or suspend. Pinned by reading `crates/epdf-ffi/src/cancel.rs:36-48` in review, no new test.
2. A cancel racing the kernel's answer: whichever wins the continuation's CAS decides. If the answer wins, the handler never fires and `onDiscard` still runs once. Pinned by `PdfExceptionTest.bridgedCancellableDiscardsAValueTheKernelAnswersAsTheCallerCancels` (`platforms/android/embedpdf/embedpdf/src/test/kotlin/com/embedpdf/PdfExceptionTest.kt:208`) and the new race test in Task 1.
3. The handler touching a closed token: `token.close()` runs in `finally` after the caller resumes, and kotlinx runs the cancel handler before it dispatches that resumption, so the handler never sees a closed token. A violation would surface as a `CompletionHandlerException` to the caller's `CoroutineExceptionHandler`. Pinned by `aCancelRacingTheAnswerReportsNoHandlerError` in Task 1.
4. `withTimeout`: the handler fires on the timeout's thread, and the late value still goes to `onDiscard`. Pinned by `CancelledCallerTest.aValueThatArrivesAfterTheTimeoutIsDiscarded` (`platforms/android/embedpdf/embedpdf/src/test/kotlin/com/embedpdf/CancelledCallerTest.kt:20`) and `anOpenThatFinishesAfterTheTimeoutLeavesNoTab` (`CancelledCallerTest.kt:86`).
5. A caller cancelled before the call: the token is cancelled before the call starts (`Bridging.kt:76`, kept). Pinned by every `*CancelsWhenTheCallerIsCancelled` test, for example `platforms/android/embedpdf/embedpdf/src/test/kotlin/com/embedpdf/SignatureTest.kt:376`.

## Running the tests

One-time setup in the dev container, on this branch's checkout (the generated bindings are gitignored and the JVM tests need the host library):

```bash
docker exec embed-pdf bash -lc 'cd /workspaces/embed-pdf-viewer && PROFILE=dev bash platforms/android/build-aar.sh'
```

Expected: ends with the AAR listing and `is 16 KB page aligned`, exit 0. If the container works from a job worktree (`/workspaces/wt/<job>`), use that path in place of `/workspaces/embed-pdf-viewer` in every command below.

A focused run, used by the steps below as `GRADLE_TEST <filter>`:

```bash
docker exec embed-pdf bash -lc 'cd /workspaces/embed-pdf-viewer/platforms/android/embedpdf && ./gradlew --console=plain :embedpdf:testDebugUnitTest --tests <filter>'
```

The full run, before each commit:

```bash
docker exec embed-pdf bash -lc 'cd /workspaces/embed-pdf-viewer && PROFILE=dev bash platforms/android/build-aar.sh test'
```

Expected: `BUILD SUCCESSFUL` for each Gradle invocation, `apiCheck` passes (this change adds no public API), exit 0.

---

### Task 1: The cancellation handler cancels the token

**Files:**
- Modify: `platforms/android/embedpdf/embedpdf/src/main/kotlin/com/embedpdf/Bridging.kt:31-130`
- Test: `platforms/android/embedpdf/embedpdf/src/test/kotlin/com/embedpdf/CancelledCallerTest.kt`
- Test: `platforms/android/embedpdf/embedpdf/src/test/kotlin/com/embedpdf/SignatureTest.kt:74-106`

**Interfaces:**
- Consumes: `bridgedCancellable(onDiscard, keepResolved, block)` as it is; `HeldSigner` (`platforms/android/embedpdf/embedpdf/src/test/kotlin/com/embedpdf/SignatureTestSupport.kt:60`); `viewerTest` (`platforms/android/embedpdf/embedpdf/src/testShared/kotlin/com/embedpdf/TestSupport.kt:118`, a `runBlocking`).
- Produces: `private suspend fun <T> awaitCancelling(answer: CompletableDeferred<Result<T>>, token: CancelToken): Result<T>` in `Bridging.kt`. The signature of `bridgedCancellable` does not change.

- [ ] **Step 1: Write the failing unit tests in `CancelledCallerTest`**

Both block `runBlocking`'s only thread with `Thread.join()`, so the caller cannot resume while the other thread cancels: the case the issue describes.

```kotlin
@Test
fun aCancelFromAnotherThreadReachesTheTokenWhileTheCallerCannotRun() = viewerTest {
    val started = CompletableDeferred<CancelToken>()
    val calling = async {
        bridgedCancellable { token ->
            started.complete(token)
            while (!token.isCancelled()) delay(5)
            "made"
        }
    }
    val token = started.await()
    var cancelledBeforeTheCallerRan = false
    // runBlocking's thread is blocked in join, so only the cancelling thread can cancel the token.
    thread { calling.cancel(); cancelledBeforeTheCallerRan = token.isCancelled() }.join()
    assertTrue("the token was cancelled on the cancelling thread", cancelledBeforeTheCallerRan)
    calling.join()
    assertTrue(calling.isCancelled)
}

@Test
fun aCancelRacingTheAnswerReportsNoHandlerError() = viewerTest {
    val errors = java.util.concurrent.ConcurrentLinkedQueue<Throwable>()
    val handler = CoroutineExceptionHandler { _, e -> errors.add(e) }
    repeat(200) {
        val answer = CompletableDeferred<Int>()
        val calling = launch(handler) {
            bridgedCancellable(onDiscard = { _: Int -> }) { answer.await() }
        }
        yield()
        thread { answer.complete(it) }
        thread { calling.cancel() }
        calling.join()
    }
    assertEquals(emptyList<Throwable>(), errors.toList())
}
```

Imports to add: `kotlinx.coroutines.async`, `kotlinx.coroutines.yield`, `kotlinx.coroutines.CoroutineExceptionHandler`, `uniffi.epdf_ffi.CancelToken`.

- [ ] **Step 2: Make the held-signer `finish` test prove the same against the kernel**

In `SignatureTest.aFinishCancelledWhileTheSignerIsHeldSealsNothing` (`platforms/android/embedpdf/embedpdf/src/test/kotlin/com/embedpdf/SignatureTest.kt:80`), delete the `yield()` and its two-line comment (`SignatureTest.kt:90-92`) so the signer answers right after `finishing.cancel()` on the same thread, as Swift's test does (`platforms/apple/EmbedPDF/Tests/EmbedPDFTests/SignatureTests.swift:370-371`). Remove the now unused `kotlinx.coroutines.yield` import.

Add, next to it, the background-thread case the issue asks for:

```kotlin
/**
 * A `finish` cancelled from another thread while the signer is held seals
 * nothing, even when that thread answers the signer before the caller's
 * coroutine runs again.
 */
@Test
fun aFinishCancelledFromAnotherThreadSealsNothing() = viewerTest {
    // Setup as in aFinishCancelledWhileTheSignerIsHeldSealsNothing, through
    // `val (message, completion) = withTimeout(10_000) { held.held.receive() }`.
    thread {
        finishing.cancel()
        completion.finish(signer.sign(message))
    }.join()
    // Assertions as in aFinishCancelledWhileTheSignerIsHeldSealsNothing:
    // await throws CancellationException, finishing.isCancelled, after
    // refresh no signature is signed, pending() is null, canFinish() is true.
}
```

Add the `kotlin.concurrent.thread` import. If the setup is copied a second time, extract it into a private `suspend fun heldFinish(): HeldFinish` in `SignatureTest` returning the viewer, signatures, signer, `finishing` and the held pair, and use it in both tests.

- [ ] **Step 3: Run the new tests to verify they fail**

Run: `GRADLE_TEST 'com.embedpdf.CancelledCallerTest'` then `GRADLE_TEST 'com.embedpdf.SignatureTest.aFinish*'`
Expected: FAIL. `aCancelFromAnotherThreadReachesTheTokenWhileTheCallerCannotRun` fails with `the token was cancelled on the cancelling thread`; both `aFinish...SealsNothing` tests fail at the `none { it.signed }` assertion, because the signature was sealed. `aCancelRacingTheAnswerReportsNoHandlerError` passes (it guards the fix, Review Focus 3) and the other `CancelledCallerTest` tests pass. If a `finish` test passes here, stop: the gap is not what the issue says and the plan needs revisiting.

- [ ] **Step 4: Implement `awaitCancelling` and use it in `bridgedCancellable`**

In `Bridging.kt`, replace the `answer.await()` in the `try` at `Bridging.kt:101-109` with `awaitCancelling(answer, token)`, and drop the `token.cancel()` from that `catch`: the handler has already cancelled the token, or the answer had arrived first and a cancel would change nothing. The `catch` keeps its `suspendCoroutine` wait and `answer.await()`, because a cancelled caller still waits for the kernel's answer.

`awaitCancelling` is a `suspendCancellableCoroutine<Unit>` that registers `continuation.invokeOnCancellation { token.cancel() }` first, then `answer.invokeOnCompletion { continuation.resume(Unit) }` (a resume after cancellation is ignored), and returns `answer.await()` once resumed. Its KDoc says the handler runs on the cancelling thread, before the caller resumes, so the kernel sees the cancel even while the caller's dispatcher is blocked.

Update the `bridgedCancellable` KDoc (`Bridging.kt:31-67`): the first paragraph says cancelling the coroutine cancels the token on the thread that cancels it, without waiting for the caller's dispatcher. The "one window" sentence (`Bridging.kt:38-41`) stays: it is about a value dropped without `onDiscard`, which this change does not touch.

- [ ] **Step 5: Run the tests to verify they pass**

Run: `GRADLE_TEST 'com.embedpdf.CancelledCallerTest'`, `GRADLE_TEST 'com.embedpdf.SignatureTest'`, `GRADLE_TEST 'com.embedpdf.PdfExceptionTest'`
Expected: `BUILD SUCCESSFUL` for each, with every existing test in `CancelledCallerTest` still passing.

- [ ] **Step 6: Full run and commit**

Run the full command from "Running the tests". Expected: exit 0.

```bash
git add platforms/android/embedpdf/embedpdf/src/main/kotlin/com/embedpdf/Bridging.kt \
  platforms/android/embedpdf/embedpdf/src/test/kotlin/com/embedpdf/CancelledCallerTest.kt \
  platforms/android/embedpdf/embedpdf/src/test/kotlin/com/embedpdf/SignatureTest.kt
git commit -m "fix(android): cancel the kernel token from the coroutine's cancellation handler"
```

### Task 2: The docs say when a cancel reaches the kernel

**Files:**
- Modify: `platforms/android/embedpdf/embedpdf/src/main/kotlin/com/embedpdf/Signature.kt:318-321`
- Modify: `platforms/android/README.md:549-560`
- Create or modify: `docs/releases/0.0.0-android.9.md`

**Interfaces:**
- Consumes: the behavior Task 1 ships. No code.

- [ ] **Step 1: `finish` KDoc**

Replace "The cancel reaches the call when the caller's coroutine next runs on its dispatcher; from then on nothing is sealed, even when the signer answers after it." (`Signature.kt:318-321`) with a sentence saying the cancel reaches the call on the thread that cancels the caller, and from then on nothing is sealed, even when the signer answers after it. Check `grep -rn "next runs" platforms/android/embedpdf --include='*.kt'` returns nothing outside `build/`.

- [ ] **Step 2: README Cancellation section**

In the first paragraph (`platforms/android/README.md:549-555`), after "Cancelling the coroutine cancels the call's `CancelToken`", say that this happens on the thread that cancels it, before the caller's dispatcher runs the caller again, as Swift's cancellation handler does. Leave `platforms/android/README.md:567-570` ("An edit ... that had started when the cancel arrived still lands") as it is: work the kernel had already committed still lands, and this change does not alter that (see "Decisions" below).

- [ ] **Step 3: Draft the release-note line**

Android notes live in `docs/releases/0.0.0-android.<n>.md`, named for the tag (`docs/releases/README.md:7`). `0.0.0-android.8` is tagged, so the next is `docs/releases/0.0.0-android.9.md`. If it exists, add the line under its `## Fixed` heading (create the heading if missing). If it does not, create the file holding only a `## Fixed` heading and the line; the release author writes the header paragraphs, Gradle line and Validation later, following `docs/releases/0.0.0-android.8.md`. Replace `<sha>` with Task 1's commit once it exists:

```markdown
A cancelled call now cancels its kernel `CancelToken` on the thread that cancels the coroutine, not when the caller's dispatcher next runs it (#80; [`<sha>`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/<sha>)). A `SignatureCapability.finish` cancelled while its signer is held seals nothing, even when the signer answers on another thread right after the cancel; in 0.0.0-android.8 that answer could still seal. An edit the kernel had already applied when the cancel arrived still lands, as `platforms/android/README.md`, "Cancellation", says.
```

- [ ] **Step 4: Verify and commit**

Run: `grep -nP '\x{2014}' platforms/android/README.md docs/releases/0.0.0-android.9.md platforms/android/embedpdf/embedpdf/src/main/kotlin/com/embedpdf/Signature.kt platforms/android/embedpdf/embedpdf/src/main/kotlin/com/embedpdf/Bridging.kt`
Expected: no new matches in the lines this plan touched.
Run the full command from "Running the tests". Expected: exit 0 (KDoc does not change `embedpdf.api`).

```bash
git add platforms/android/embedpdf/embedpdf/src/main/kotlin/com/embedpdf/Signature.kt platforms/android/README.md docs/releases/0.0.0-android.9.md
git commit -m "docs(android): a cancel reaches the kernel on the cancelling thread"
```

## Decisions

Settled by the user on 2026-12-02:

- The README sentence at `platforms/android/README.md:567-570` stays as it is. An edit the kernel had already applied when the token fires still lands; the fix only removes the delay before the token fires.
- The `yield()` at `platforms/android/embedpdf/embedpdf/src/test/kotlin/com/embedpdf/SignatureTest.kt:92` is removed, as proof that a same-thread answer after the cancel no longer seals.
- No changeset applies. Task 2 Step 3 drafts the line for `docs/releases/0.0.0-android.9.md`.
