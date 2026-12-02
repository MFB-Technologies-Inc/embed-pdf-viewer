# Form layer views Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
>
> **Before starting, read [`docs/conventions/agent-workflow.md`](../../conventions/agent-workflow.md).** It holds the rules every task here assumes: node tooling never runs on the host; Rust, Kotlin and .NET run in the dev container (amd64 for Android); Swift and Xcode run on the host; no `git stash`, explicit-path commits, no push, merge or PR without the maintainer's approval; no AI attribution. Agents without `superpowers:` skills follow its "Executing a plan" section.

**Goal:** The native form layer's views stop flashing the old value after a commit, route touches around small boxes and open editors the same way on iOS and Android, and have view tests for the paths #62's reviews left untested.

**Architecture:** The page image views report the render revision they actually drew; the stage records it in `RenderRevisions`, and `FormLayer` drops its held text when that drawn revision moves instead of when a new image is requested. Touch routing stays in the views: tap areas stop at the page edge on both platforms, the SwiftUI stage asks the form layer whether it took a tap before it treats the tap as its own, and the Compose layer's outside-tap handling, popup configuration, IME-hide path and post-input state are fixed in `FormLayer.kt`. Compose tests gain an internal probe for the model calls the layer makes, so presses can be counted without timing.

**Tech Stack:** SwiftUI + Observation, Swift Testing (`EmbedPDFModelsTests`, `EmbedPDFUITests`), XCUITest (`EmbedPDFDemoUITests`); Jetpack Compose, JUnit4 + Robolectric + compose-ui-test (`models`, `compose`), instrumented `androidTest`.

**Spec:** issues [#69](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/69), [#74](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/74), and the "Views" paragraph of [#77](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/77). Context: `docs/superpowers/plans/2026-11-30-native-form-layer.md` and the #62 review ledger (`progress.md`, `final-fix-report.md` under `.claude/worktrees/native-form-layer/.superpowers/sdd/2026-11-30-native-form-layer/`).

**Based on:** the models plan (#70, #71, #73 and the model tests of #77) has landed on `research/multi-platform-rust-core-impl-plugins` before this plan starts. Line numbers below are from `051d6da4c`, where the view files are unchanged since `8981b9b5d`; re-find them by symbol if the models plan moved them. This plan changes no `FormLayerModel` or `PDFReaderModel`/`PdfReaderModel` code. Its only model change is two members on `RenderRevisions` per platform (Tasks 1 and 2).

Out of scope, owned by parallel plans: #70, #71, #73 and the model tests and assertion fixes of #77 (models plan); #75, #78 and the stale tap-area rationale in `FormLayer.swift:195-199` and `platforms/apple/README.md:730-738` (parity/docs plan); #76 (perf plan).

## Global Constraints

- Swift and Xcode run on the Mac host. Kotlin, Rust and node run in the dev container. Node never runs on the host.
- No TypeScript behavior changes under `packages/**`.
- No AI attribution in commits (no `Co-Authored-By`, no session URL, no footer).
- No em dashes in prose (docs, doc comments, README). Every cited line number carries its file path.
- Changesets: not applicable. Every change is under `platforms/apple` and `platforms/android`, which have no `package.json`; `.agents/skills/embedpdf-changesets/SKILL.md` covers publishable npm packages only.
- Commit prefixes: `fix(apple):`, `fix(android):`, `feat(models):`, `test(apple):`, `test(android):`, `docs(apple):`, `docs(android):`. Commit explicit paths only (`git add <path>...`), never `git add -A`.
- Kotlin `compose` and `models` use `explicitApi()`. After a public API change run `./gradlew --no-daemon :compose:apiDump :models:apiDump` and commit `platforms/android/embedpdf/compose/api/compose.api` and `platforms/android/embedpdf/models/api/models.api`.
- Swift tests never use `@testable import` (user rule, 2026-12-02). New tests reach `public` and `package` symbols with a plain `import`; test targets in the same SwiftPM package see `package` declarations. Anything that exists only for a test is `@_spi(Testing) public` and the test uses `@_spi(Testing) import`. The package has no SPI name yet, so `Testing` is the one to use. Do not add tests to a file that already has `@testable import` (`RenderRevisionsTests.swift`, `TiledPageImageLifecycleTests.swift`); put them in a new file.
- Do not edit the tap-area paragraph at `platforms/apple/README.md:730-738` or the `minimumHitSize` doc at `FormLayer.swift:195-199`; the parity/docs plan rewrites them. Add new prose in new paragraphs.

### Commands

Swift package tests, host, iOS simulator `iPhone 17` (`5FA32A5D-6186-4C16-BE25-C87829DD1BFA`):

```bash
cd platforms/apple/EmbedPDF
xcodebuild test -scheme EmbedPDF-Package \
  -destination 'platform=iOS Simulator,id=5FA32A5D-6186-4C16-BE25-C87829DD1BFA' \
  -only-testing:EmbedPDFUITests/FormLayerTests
```

The package pins `apple-engine-d180c7cfc165e8bc` (`051d6da4c`), so no local engine is needed. Prefix `EMBEDPDF_LOCAL_ENGINE=1` only after building `EmbedPDFFFI.xcframework` with `bash platforms/apple/build-xcframework.sh`. macOS build check: `xcodebuild build -scheme EmbedPDF-Package -destination 'platform=macOS'`.

Swift demo UI tests, host:

```bash
cd platforms/apple/EmbedPDFDemo
mise exec -- tuist generate --no-open
xcodebuild test -workspace EmbedPDFDemo.xcworkspace -scheme EmbedPDFDemo \
  -destination 'platform=iOS Simulator,id=5FA32A5D-6186-4C16-BE25-C87829DD1BFA' \
  -derivedDataPath .build/dd -only-testing:EmbedPDFDemoUITests/FormLayerTests
```

Kotlin tests, dev container (default name `embed-pdf`; the container has its own clone, so bring the branch into it first, by a push the user approved or a `git bundle`):

```bash
docker exec embed-pdf bash -lc 'cd platforms/android/embedpdf && ./gradlew --no-daemon :compose:testDebugUnitTest --tests "*FormLayerTest*"'
```

Full Kotlin gate: `docker exec embed-pdf bash -lc 'bash platforms/android/build-aar.sh test && cd platforms/android/embedpdf && ./gradlew --no-daemon apiCheck'`. If generated bindings are stale in the container, run `bash platforms/android/build-aar.sh` once first.

The instrumented test (`:compose:connectedDebugAndroidTest`) needs the host emulator and host Gradle. Ask the user before running it; it is listed under Manual verification.

## Review Focus

1. A render that fails or is cancelled after a commit. The held text must stay until an image of that revision or a later one is drawn, never clear on the failure. Pinned in Tasks 1 and 2 (`aCancelledRenderReportsNothing`).
2. A scale change (zoom) that re-renders the same revision. The drawn revision does not move, so the hold stays put; the old flash must not come back through the scale path. Pinned in Tasks 1 and 2 (`aNewScaleReportsTheSameRevision`).
3. A double tap that starts on a box and ends a few points off it, inside its tap area. The stage must not zoom and the box gets both presses. Pinned in Task 4 (`theStageSkipsADoubleTapInsideATapArea`).
4. A pinch or pan that starts outside every box while a Compose editor is open. The editor stays open, its draft stays, and the stage still pans. Pinned in Task 6 (`aDragOutsideTheBoxesKeepsTheEdit`).
5. A box whose tap area would reach past the page edge into the next page or the gap. The area stops at the edge on both platforms. Pinned in Task 3 (`aBoxAtThePageEdgeStopsAtTheEdge`).

---

## Part 1: the old value flash (#69)

### Task 1: Swift, the stage reports the revision it drew

**Files:**
- Modify: `platforms/apple/EmbedPDF/Sources/EmbedPDFModels/RenderRevisions.swift`
- Modify: `platforms/apple/EmbedPDF/Sources/EmbedPDFUI/PageImageView.swift:11-87`
- Modify: `platforms/apple/EmbedPDF/Sources/EmbedPDFUI/StageReaderView.swift:75-80`
- Modify: `platforms/apple/EmbedPDF/Sources/EmbedPDFUI/FormLayer.swift:16-17, 39, 55-69, 98`
- Modify: `platforms/apple/EmbedPDF/Sources/EmbedPDFUI/PDFReaderView.swift:147-151`
- Test: create `platforms/apple/EmbedPDF/Tests/EmbedPDFModelsTests/RenderRevisionsDrawnTests.swift` (plain `import EmbedPDFModels`)
- Test: create `platforms/apple/EmbedPDF/Tests/EmbedPDFUITests/PageImageViewTests.swift`
- Test: `platforms/apple/EmbedPDF/Tests/EmbedPDFUITests/FormLayerTests.swift:283-333`

**Interfaces:**
- Produces, `RenderRevisions` (EmbedPDFModels):
  - `public func pageDrawn(_ page: PageRef, revision: UInt64)`: records that an image of `revision` now shows for `page`. Keeps the highest revision reported; a lower one is ignored.
  - `public func drawnRevision(for page: PageRef) -> UInt64`: `0` for a page never reported. Observed, like `revision(for:)`.
- Produces, `PageImageView`: new trailing init parameter `onDrawn: @escaping @MainActor (UInt64) -> Void = { _ in }`, called with the task's `revision` right after `rendered = image` (`PageImageView.swift:81`), and never for a cancelled or failed render.
- Produces, `FormLayer`: the init parameter `revision: UInt64` becomes `drawnRevision: UInt64` (decision D1). Init order stays alphabetical: `init(drawnRevision:info:model:passesTouches:visiblePage:)`.

- [ ] **Step 1: Write the failing model tests** in `RenderRevisionsDrawnTests.swift`, with its own `opened()` helper copied from `RenderRevisionsTests.swift:9-14`:

```swift
@Test func aDrawnRevisionOnlyRises() async throws {
  let (viewer, _, pages, render) = try await opened()
  let revisions = RenderRevisions(render: render)
  expectNoDifference(revisions.drawnRevision(for: pages[0].page), 0)
  revisions.pageDrawn(pages[0].page, revision: 2)
  revisions.pageDrawn(pages[0].page, revision: 1)
  expectNoDifference(revisions.drawnRevision(for: pages[0].page), 2)
  expectNoDifference(revisions.drawnRevision(for: pages[1].page), 0)
  try await viewer.destroy()
}
```

- [ ] **Step 2: Write the failing view tests** in `PageImageViewTests.swift`, iOS only (`#if canImport(UIKit)`), with plain `import EmbedPDFUI`, hosting the view in a `UIWindow` + `UIHostingController` as `TiledPageImageLifecycleTests.swift:52-57` does, over `Fixtures/report.pdf`, with `revision` and `scale` held in an `@Observable` box and every `onDrawn` value appended to an array:
  - `aRenderReportsItsRevisionOnceDrawn`: wait (10 s, 10 ms polls) until `drawn == [0]`; set `revision = 1`; wait until `drawn.last == 1`.
  - `aNewScaleReportsTheSameRevision`: after `[0]`, change `scale`; wait until `drawn.count == 2`; expect `drawn == [0, 0]`.
  - `aCancelledRenderReportsNothing`: set `revision = 1` and `revision = 2` in the same main-actor turn; wait until `drawn.last == 2`; expect `!drawn.contains(1)`.

- [ ] **Step 3: Rewrite `editorStaysUntilRevisionMoves`** (`FormLayerTests.swift:283-333`) as `committedTextStaysUntilTheDrawnRevisionMoves`: same body with `drawnRevision:` in place of `revision:`. It fails to compile until Step 5.

- [ ] **Step 4: Run to verify they fail.** `-only-testing:EmbedPDFModelsTests/RenderRevisionsDrawnTests -only-testing:EmbedPDFUITests/PageImageViewTests -only-testing:EmbedPDFUITests/FormLayerTests`. Expected: compile failure naming `pageDrawn`, `onDrawn` and `drawnRevision`.

- [ ] **Step 5: Implement.** `RenderRevisions` keeps a second dictionary `drawn: [PageRef: UInt64]` with the same performance comment as `revisions`. `PageImageView` stores `onDrawn` and calls it after `rendered = image`. `StageReaderView` passes `onDrawn: { model.revisions.pageDrawn(page.page, revision: $0) }` to its `PageImageView` (`StageReaderView.swift:75-80`). `FormLayer` renames the stored property and the `.onChange(of: revision)` at `FormLayer.swift:98` to `drawnRevision`, and its docs (`FormLayer.swift:16-17`, `:56-57`) say the value is the revision of the image the stage drew, not the one it asked for. `ReaderPageOverlay` passes `drawnRevision: session.reader.revisions.drawnRevision(for: page.page)` (`PDFReaderView.swift:148-150`).

- [ ] **Step 6: Run to verify they pass.** Same command. Expected: PASS. Then the full package suite on the simulator and the macOS build. Expected: PASS, `** BUILD SUCCEEDED **`.

- [ ] **Step 7: Commit.** `git add` the eight files above; `git commit -m "fix(apple): the form layer keeps committed text until the stage draws the new image"`.

### Task 2: Kotlin, the stage reports the revision it drew

**Files:**
- Modify: `platforms/android/embedpdf/models/src/main/kotlin/com/embedpdf/models/RenderRevisions.kt`
- Modify: `platforms/android/embedpdf/compose/src/main/kotlin/com/embedpdf/compose/PageImageView.kt:62-97`
- Modify: `platforms/android/embedpdf/compose/src/main/kotlin/com/embedpdf/compose/StageReader.kt:193-199`
- Modify: `platforms/android/embedpdf/compose/src/main/kotlin/com/embedpdf/compose/FormLayer.kt:138-139, 163-176, 195-201`
- Modify: `platforms/android/embedpdf/compose/src/main/kotlin/com/embedpdf/compose/PdfReader.kt:387, 419-426`
- Modify: `platforms/android/embedpdf/compose/api/compose.api`, `platforms/android/embedpdf/models/api/models.api`
- Test: `platforms/android/embedpdf/models/src/test/kotlin/com/embedpdf/models/RenderRevisionsTest.kt`
- Test: `platforms/android/embedpdf/compose/src/test/kotlin/com/embedpdf/compose/PageImageViewTest.kt`
- Test: `platforms/android/embedpdf/compose/src/test/kotlin/com/embedpdf/compose/FormLayerTest.kt:758-782`
- Test: `platforms/android/embedpdf/compose/src/test/kotlin/com/embedpdf/compose/PdfReaderTest.kt`

**Interfaces:**
- Produces, `RenderRevisions`:
  - `public fun pageDrawn(page: PageRef, revision: Long)`: keeps the highest revision reported.
  - `public val drawnRevisions: StateFlow<Map<PageRef, Long>>`; a page never reported is absent.
  - `public fun drawnRevision(page: PageRef): Long`: `0` when absent.
- Produces, `PageImageView`: new parameter `onDrawn: (Long) -> Unit = {}`, after `onError`. It is called from a `SideEffect` once the composition that shows a new image has applied, with that image's revision. The effect stores the revision next to `rendered` (a `renderedRevision` state set with `rendered = bitmap`) and calls `onDrawn` when the pair changes, so a cancelled render (`PageImageView.kt:92-94`) never reports.
- Produces, `FormLayer`: parameter `revision: Long` becomes `drawnRevision: Long` (decision D1), same position.

- [ ] **Step 1: Write the failing tests.**
  - `RenderRevisionsTest.aDrawnRevisionOnlyRises`: `pageDrawn(page0, 2)`, `pageDrawn(page0, 1)`; `assertEquals(2L, drawnRevision(page0))`, `assertEquals(0L, drawnRevision(page1))`, `assertEquals(mapOf(page0 to 2L), drawnRevisions.value)`.
  - `PageImageViewTest`: `aRenderReportsItsRevisionOnceDrawn`, `aNewScaleReportsTheSameRevision`, `aCancelledRenderReportsNothing`, with the assertions of Task 1 Step 2, `revision` and `scale` in `mutableStateOf`, and `compose.pumpUntil` for each wait.
  - `FormLayerTest.editorStaysUntilRevisionMoves` (`FormLayerTest.kt:758-782`) becomes `committedTextStaysUntilTheDrawnRevisionMoves`, passing `drawnRevision`.
  - `PdfReaderTest.aCommittedTextHoldsUntilTheStageDrawsTheNewImage`: `PdfReaderModel(features = setOf(FORMS))`, open `form_fields` with `launchMain`, `ready(model)`. Wait until the `billing.name` item is loaded. `onMain { form.commitText("WWWWWWWW", name) }`, read `target = session.reader.revisions.revision(page)` once it has risen. Then pump frame by frame until `committedText(name) == null`, asserting on every frame that `committedText(name) != null || revisions.drawnRevision(page) >= target`.

- [ ] **Step 2: Run to verify they fail.** `:models:testDebugUnitTest --tests "*RenderRevisionsTest*"`, then `:compose:testDebugUnitTest --tests "*PageImageViewTest*" --tests "*FormLayerTest*" --tests "*PdfReaderTest*"`. Expected: compile failure, then (once Step 3 adds stubs if needed) the `PdfReaderTest` invariant failing on the frame where the hold drops early.

- [ ] **Step 3: Implement.** `StageReader` passes `onDrawn = { reader.revisions.pageDrawn(page.page, it) }`. `ReaderStage` collects `session.reader.revisions.drawnRevisions` in place of `revisions` (`PdfReader.kt:387`) and passes `drawnRevision = drawn[page.page] ?: 0L`. `FormLayer` keys its `SideEffect` (`FormLayer.kt:195-201`) on `drawnRevision`, and its KDoc (`FormLayer.kt:138-139`, `:163-164`) says the value is the revision of the image the stage drew.

- [ ] **Step 4: Run to verify they pass**, then `./gradlew --no-daemon :compose:apiDump :models:apiDump`. Expected: PASS; the dumps gain `pageDrawn`, `getDrawnRevisions`, `drawnRevision`, and the new `PageImageView` and `FormLayer` signatures.

- [ ] **Step 5: Commit.** `fix(android): the form layer keeps committed text until the stage draws the new image`.

---

## Part 2: touch routing (#74)

### Task 3: Tap areas stop at the page edge (both platforms)

Decision D3. Touching or overlapping boxes keep a zero outset; the doc comment says so.

**Files:**
- Modify: `platforms/apple/EmbedPDF/Sources/EmbedPDFUI/FormLayer.swift:77-78, 201-225`
- Modify: `platforms/android/embedpdf/compose/src/main/kotlin/com/embedpdf/compose/FormLayer.kt:258, 716-744`
- Test: `platforms/apple/EmbedPDF/Tests/EmbedPDFUITests/FormLayerTests.swift:170-235`
- Test: `platforms/android/embedpdf/compose/src/test/kotlin/com/embedpdf/compose/FormLayerTest.kt:247-310`

**Interfaces:**
- Swift: `package static func hitOutsets(of placements: [Placement], within frame: CGSize, minimum: CGFloat = minimumHitSize) -> [CGSize]`. The body calls it with the layer's size, read with a `GeometryReader` around the `ZStack` (or `onGeometryChange`).
- Kotlin: `internal fun formHitOutsets(placements: List<FormBoxPlacement>, frame: LocalSize, minimum: Float = FORM_MINIMUM_HIT_SIZE): List<LocalSize>`, called with `frame` (`FormLayer.kt:253-258`).
- Rule: besides the half-gap to each neighbour, `room` is capped by the distance from the box's upright bounds to the nearest frame edge, divided by `growth`. A box that touches the edge gets no outset on either axis, the same scalar rule neighbours use.

- [ ] **Step 1: Write the failing tests** on both platforms, with the existing `box(x:y:width:height:angle:)` helpers and a 300 by 300 frame:
  - `aBoxAtThePageEdgeStopsAtTheEdge`: a 10 by 10 box at `x: 2, y: 100` gets outset `(2, 2)`.
  - `aBoxFarFromTheEdgeKeepsTheMinimum`: a 10 by 10 box centred in the frame gets `(17, 17)` on Swift (44 points) and `(19, 19)` on Kotlin (48 dp).
  - `theFixturesTapAreasStayOnThePage`: extend `theFixturesTapAreasNeverOverlap` to assert every `hitRect` lies inside the page frame.
  - Update every existing call to pass `within:`/`frame` large enough to change nothing (10_000).
- [ ] **Step 2: Run to verify they fail** (Swift `-only-testing:EmbedPDFUITests/FormLayerTests`; Kotlin `--tests "*FormLayerTest*"`). Expected: compile failure.
- [ ] **Step 3: Implement**, and extend the `hitOutsets`/`formHitOutsets` doc: "Boxes that touch or overlap get no outset: a tap at the middle of a 12.8-point box still lands (`testTapAbuttingCheckboxesAtTheFittedZoom`). The area also stops at the page's edge, so it never reaches over the next page."
- [ ] **Step 4: Run to verify they pass.** Expected: PASS.
- [ ] **Step 5: Commit** as two commits, one per platform: `fix(apple): form tap areas stop at the page edge`, `fix(android): form tap areas stop at the page edge`.

### Task 4: Swift, the stage skips taps the form layer took

Decision D4. Fixes the link under the outset band, the double tap that zooms over a push button, the `@FocusState` left after a page change, and pins the combo box `Menu` press. Folds in #77's iOS view tests.

**Files:**
- Modify: `platforms/apple/EmbedPDF/Sources/EmbedPDFUI/StageReaderView.swift:17-22, 41-61, 114-123, 191-197`
- Modify: `platforms/apple/EmbedPDF/Sources/EmbedPDFUI/FormLayer.swift:91-94` and a new static
- Modify: `platforms/apple/EmbedPDF/Sources/EmbedPDFUI/PDFReaderView.swift:107-113`
- Test: `platforms/apple/EmbedPDF/Tests/EmbedPDFUITests/FormLayerTests.swift`
- Test: create `platforms/apple/EmbedPDF/Tests/EmbedPDFUITests/StageReaderViewTests.swift`
- Test: `platforms/apple/EmbedPDFDemo/EmbedPDFDemoUITests/FormLayerTests.swift:43-55`

**Interfaces:**
- `StageReaderView.init(model:pageOverlay:overlayTakesTap:onLinkActivation:)`, new parameter `overlayTakesTap: @escaping @MainActor (StageVisiblePage, CGPoint) -> Bool = { _, _ in false }`, the point in the page's own frame (origin top left). The `EmptyView` extension init passes the default.
- `package static func page(at point: CGPoint, in pages: [StageVisiblePage]) -> (page: StageVisiblePage, local: CGPoint)?` on `StageReaderView`: the topmost visible page whose `screenX, screenY, transform.viewWidth, transform.viewHeight` rect holds `point`.
- `FormLayer`: `package static func takesTap(at point: CGPoint, on visiblePage: StageVisiblePage, info: PageInfo, model: FormLayerModel, passesTouches: Bool) -> Bool`. False unless `model.mode == .fill && !passesTouches`. Otherwise true when `point` lies in any box's tap area: the box's unturned `size` grown by its `hitOutsets` value, turned by `angle` about `center`. Uses `placement(of:on:info:)` and `hitOutsets(of:within:)` so it can never disagree with the drawn areas.

- [ ] **Step 1: Write the failing package tests.**
  - `FormLayerTests.aTapInsideATapAreaIsTheLayers`: `subscribe` at the fitted scale (`360 / info.width`), point at its centre plus `size.width / 2 + outset.width - 1` across: `takesTap` is true. One point past the area: false. With `passesTouches: true`: false. After the zoom tool turns the mode to `.show`: false.
  - `FormLayerTests.aTurnedBoxTakesTapsAlongItsOwnSides`: a page turned 90 degrees; a point inside the turned `billing.name` box near its long side is true, the same offset applied unturned is false.
  - `StageReaderViewTests.thePageAtAPointIsTheOneDrawnThere`: two `StageVisiblePage`s stacked vertically with a 16-point gap; a point in the second page maps to it with the local offset; a point in the gap is `nil`.
- [ ] **Step 2: Rewrite and add demo UI tests** in `EmbedPDFDemoUITests/FormLayerTests.swift`:
  - `testTapACheckboxZoomedIn` (`FormLayerTests.swift:43-55`): double tap the page 120 points below `subscribe` (outside every box), wait for `subscribe.frame.width > fitted * 1.5`, read `before` only then, tap, expect the toggled value.
  - `testADoubleTapOnACheckboxDoesNotZoom` (pins D4): read `before` and `frame`; `subscribe.doubleTap()`; wait 1 s of run loop; expect `value == before` (two presses) and `frame.width` within 1 point of the fitted width.
  - `testATapInsideTheTapAreaChecksTheBox` (#77, outset band): tap `subscribe.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5)).withOffset(CGVector(dx: subscribe.frame.width / 2 + 5, dy: 0))`; expect the toggled value.
- [ ] **Step 3: Run to verify they fail.** Package: `-only-testing:EmbedPDFUITests/FormLayerTests -only-testing:EmbedPDFUITests/StageReaderViewTests` (compile failure). Demo: `-only-testing:EmbedPDFDemoUITests/FormLayerTests`. Expected: `testADoubleTapOnACheckboxDoesNotZoom` fails on the frame width.
- [ ] **Step 4: Implement.** The single-tap handler (`StageReaderView.swift:120-123`) calls `model.tapped(at:)` only when `!touchForwarded` and the overlay did not take the point; the double-tap handler (`:114-117`) skips `doubleTapped(at:)` the same way. Rewrite the doc at `StageReaderView.swift:17-22` and `:41-49`: a tap the overlay reports through `overlayTakesTap` reaches neither `tapped(at:)` nor `doubleTapped(at:)`. `PDFReaderView.ready` passes `overlayTakesTap: { page, point in guard let form = session.form, let info = session.pageInfo(for: page) else { return false }; return FormLayer.takesTap(at: point, on: page, info: info, model: form, passesTouches: session.reader.forwardsDrags) }`. In `FormLayer.swift:91-94` the page change also sets `focus = nil` and `listing = nil`; no test, since `StageReaderView` keys each row on its page (`StageReaderView.swift:73`) and only an app's own reuse of a `FormLayer` reaches it.
- [ ] **Step 5: Run to verify they pass.** Package suite and demo `FormLayerTests`. Expected: PASS. Run the demo tests with `-test-iterations 3`; all pass.
- [ ] **Step 6: Commit.** `fix(apple): the stage leaves the form layer's taps alone`; `test(apple): form layer taps in the tap area and under a double tap`.

### Task 5: Kotlin, state and configuration while input is off

**Files:**
- Modify: `platforms/android/embedpdf/compose/src/main/kotlin/com/embedpdf/compose/FormLayer.kt:249-250, 263, 341-428, 535-576`
- Test: `platforms/android/embedpdf/compose/src/test/kotlin/com/embedpdf/compose/FormLayerTest.kt`

**Interfaces:**
- `FormBox` gains `popupConfiguration: ViewConfiguration`, the `LocalViewConfiguration` from outside the layer's override (`FormLayer.kt:249`). `DropdownMenu`'s content and `ChoiceList`'s `Dialog` content each run under `CompositionLocalProvider(LocalViewConfiguration provides popupConfiguration)`.
- `FormBox`'s `menu` state (`FormLayer.kt:361`) resets to `false` whenever `takesInput` is false (`LaunchedEffect(takesInput)`).

`editing` and `listing` already reset when input turns off (`FormLayer.kt:239-245`); the tests pin that so the issue's whole item is covered.

- [ ] **Step 1: Write the failing tests.**
  - `aMenuClosedByInputTurningOffStaysClosed`: open `country`, `assertExists` on "Germany"; `passesTouches = true`, `waitForIdle`; `passesTouches = false`, `waitForIdle`; `onAllNodesWithText("Germany")` count 0.
  - `aListClosedByInputTurningOffStaysClosed`: same with `languages` and "Japanese".
  - `anEditorClosedByInputTurningOffStaysClosed`: `typeIntoNotes("Kept")`, toggle `passesTouches` true then false, expect the value written and `onAllNodes(isFocused())` count 0.
  - `popupsKeepTheMinimumTouchTarget`: open `languages`; the node `hasText("Done") and hasClickAction()` has `touchBoundsInRoot.height >= 48.dp` in px. Open `country`; the "Germany" item's `touchBoundsInRoot.height >= 48.dp`.
- [ ] **Step 2: Run to verify they fail.** Expected: the menu test and the popup test fail; the list and editor tests pass (pins).
- [ ] **Step 3: Implement** per Interfaces.
- [ ] **Step 4: Run to verify they pass.** Expected: PASS.
- [ ] **Step 5: Commit.** `fix(android): form popups keep the touch target, and a menu closed by input turning off stays closed`.

### Task 6: Kotlin, outside taps and taps beside a small editor

Decisions D5 and D6.

**Files:**
- Modify: `platforms/android/embedpdf/compose/src/main/kotlin/com/embedpdf/compose/FormLayer.kt:259-262, 375-385, 622-644`
- Test: `platforms/android/embedpdf/compose/src/test/kotlin/com/embedpdf/compose/FormLayerTest.kt:158-180, 507-528`

**Interfaces:**
- `PressOutsideNode` (`FormLayer.kt:638-644`) becomes a tap detector: it overrides `sharePointerInputWithSiblings() = true`, so a layer under the form layer (the text selection) gets the same press. It calls `pressed()` on an up when the touch had one pointer, moved no more than `touchSlop`, and lasted under `longPressTimeoutMillis`, both read from `currentValueOf(LocalViewConfiguration)` (the node implements `CompositionLocalConsumerModifierNode`). Rename it `TapOutsideNode` / `Modifier.tapOutsideBoxes`.
- While `editing`, the box's outer area (`FormLayer.kt:376`, today `Modifier`) gets a consuming no-op tap: `Modifier.pointerInput(Unit) { detectTapGestures { } }`. The editor inside still takes its own taps.
- `Form.show` in the test gains `under: Boolean = false`: a sibling under the layer with `pointerInput { awaitEachGesture { awaitFirstDown(requireUnconsumed = false); underPresses++ } }`, as `TextSelectionOverlay` sits in `PdfReader.kt:415`.

- [ ] **Step 1: Write the failing tests.**
  - `aPressOutsideTheBoxesReachesTheLayerUnderIt`: `show(under = true)`, `typeIntoNotes("x")`, click far below every box; `waitForIdle`; `underPresses == 1`; the value becomes "x".
  - `aDragOutsideTheBoxesKeepsTheEdit`: `show(stageAround = true)`, `typeIntoNotes("Still")`, `performTouchInput { swipe(start, start + Offset(0f, 200f)) }` far from every box; `waitForIdle`; the `notes` editor `assertIsFocused()`, `draft(notes) == "Still"`.
  - `aLongPressOutsideTheBoxesKeepsTheEdit`: as above with `longClick`.
  - `aTapBesideASmallEditorKeepsTheEdit`: fitted scale (`360 / info.width`), open `billing.name`, tap 1 dp inside its tap area above the box; `waitForIdle`; `stageTaps == 0`, the editor is focused.
  - `aTapOutsideTheEditorCommitsAMultilineDraft` stays as the positive case.
- [ ] **Step 2: Run to verify they fail.** Expected: the first four fail.
- [ ] **Step 3: Implement** per Interfaces; update the comment at `FormLayer.kt:259-261` and the KDoc at `FormLayer.kt:622-626`.
- [ ] **Step 4: Run to verify they pass**, then the whole `:compose:testDebugUnitTest` (the `StageReaderGestureTest` and `TextSelectionOverlayTest` suites must still pass). Expected: PASS.
- [ ] **Step 5: Commit.** `fix(android): a form edit ends on a tap outside, not on a scroll, and shares the press`.

### Task 7: Kotlin, the keyboard hiding (IME flicker and the untested path)

Decision D7.

**Files:**
- Modify: `platforms/android/embedpdf/compose/src/main/kotlin/com/embedpdf/compose/FormLayer.kt:453-464`
- Test: `platforms/android/embedpdf/compose/src/test/kotlin/com/embedpdf/compose/FormLayerTest.kt`

**Interfaces:**
- `internal const val FORM_KEYBOARD_SETTLE_MS: Long = 250`. In `TextEditor`, a hide while focused waits `delay(FORM_KEYBOARD_SETTLE_MS)` inside the `LaunchedEffect(keyboardShows)`, then checks `focused` again before `actions.done()`. A show within the wait restarts the effect and cancels it.
- Test helper `setIme(visible: Boolean)`: before `setContent`, `WindowCompat.setDecorFitsSystemWindows(compose.activity.window, false)`; then `ViewCompat.dispatchApplyWindowInsets(compose.activity.window.decorView, WindowInsetsCompat.Builder().setInsets(WindowInsetsCompat.Type.ime(), if (visible) Insets.of(0, 0, 0, 600) else Insets.NONE).setVisible(WindowInsetsCompat.Type.ime(), visible).build())` inside `runOnIdle`.

- [ ] **Step 1: Write a probe test first**, `theTestCanShowAndHideTheKeyboard`: a composable that records `WindowInsets.isImeVisible`; `setIme(true)` then `waitForIdle`: recorded true; `setIme(false)`: false. If Robolectric does not carry the insets to Compose, stop and report it with the output; do not replace it with a timing test.
- [ ] **Step 2: Write the failing tests.**
  - `theKeyboardHidingEndsTheEdit` (#77 IME-hide path): open `notes`, `setIme(true)`, type "Hidden", `setIme(false)`, `pumpFor(FORM_KEYBOARD_SETTLE_MS + 50)` (looper time, not engine time); expect the value "Hidden" and no focused node.
  - `aKeyboardFlickerKeepsTheEdit`: open `notes`, `setIme(true)`, `setIme(false)`, `pumpFor(100)`, `setIme(true)`, `pumpFor(FORM_KEYBOARD_SETTLE_MS + 50)`; the editor is focused and the draft is still there.
- [ ] **Step 3: Run to verify they fail.** Expected: `aKeyboardFlickerKeepsTheEdit` fails.
- [ ] **Step 4: Implement**, then run. Expected: PASS.
- [ ] **Step 5: Commit.** `fix(android): a keyboard flicker between form editors no longer ends the edit`.

### Task 8: Kotlin, the Compose test gaps and the timed waits (#77)

Decision D9.

**Files:**
- Modify: `platforms/android/embedpdf/compose/src/main/kotlin/com/embedpdf/compose/FormLayer.kt:277-311`
- Test: `platforms/android/embedpdf/compose/src/test/kotlin/com/embedpdf/compose/FormLayerTest.kt`

**Interfaces:**
- `internal enum class FormLayerCall { PRESS, FOCUS }` and `internal val LocalFormLayerCalls = staticCompositionLocalOf<(FormLayerCall, FormFillItem) -> Unit> { { _, _ -> } }`. Each `BoxActions` lambda that calls `model.press` or `model.focus` reports the call synchronously, before it launches. Nothing public.
- `Form.show` provides the local and records `calls: MutableList<Pair<FormLayerCall, String>>` (field name), and takes `rotation: Double = 0.0`.
- The `stageAround` observer also counts `stageFreeTaps`: ups that reach it unconsumed in the Main pass (`waitForUpOrCancellation() != null`).

- [ ] **Step 1: Write the failing tests.**
  - `aDisabledBoxTakesATapAsAPress`: `form.update(subscribe, FormFieldPatch(readOnly = true))` before `show`; click it; `waitForIdle`; `calls == [PRESS to "subscribe"]`; the value is unchanged.
  - `aTextTapFocusesAndPressesOnce`: click `billing.name`; `calls == [FOCUS to "billing.name", PRESS to "billing.name"]`.
  - `aComboOpensWithOnePress`, `aListOpensWithOnePress`: click `country` / `languages`; exactly one `PRESS` for that field, and the menu or dialog shows.
  - `showModeTakesNoClicks`: `model.start()`, the zoom tool, wait for `SHOW`; `onAllNodes(hasClickAction())` count is 1 (the stage); a click on `subscribe` adds no call and `stageTaps == 1`.
  - `aTurnedPageTurnsEachBox`: `show(rotation = 90.0)`; the `billing.name` node's `boundsInRoot` has width within 1 dp of `size.height + 2 * outset.height` and height within 1 dp of `size.width + 2 * outset.width`, centred within 1 dp on `localRect(item.bounds, ...)`'s centre.
- [ ] **Step 2: Replace the timed waits** in `FormLayerTest.kt`. Each `pumpFor(N)` that waits for engine or focus work becomes a wait on the asserted condition or a synchronous check after `waitForIdle()`:
  - `FormLayerTest.kt:355` (`aTapPastTheTapAreaIsNotTheBoxs`): `show(stage = false, stageAround = true)`; after the click, `waitForIdle()`, `stageFreeTaps == 1` and `calls` empty, then the value check.
  - `FormLayerTest.kt:386, :461`: `waitForIdle()`, then `stageTaps` and `calls` empty, then the value.
  - `FormLayerTest.kt:516`: `waitForIdle()`, then `notes` `assertIsFocused()` and the draft.
  - `FormLayerTest.kt:655, :687`: `pumpUntil { focused node is "notes" / "quantity" }`.
  - Every `pumpFor(50)` that precedes an `assertIsFocused` or a node lookup becomes `pumpUntil` on that node. `pumpFor` stays only to advance looper time past a known `delay` (Task 7).
- [ ] **Step 3: Run to verify** the new tests fail and the rewritten ones pass. Then implement the local. Run `--tests "*FormLayerTest*"` three times in a row. Expected: PASS each time.
- [ ] **Step 4: Commit.** `test(android): form layer presses, SHOW mode and turned boxes, without timed waits`.

### Task 9: Docs and manual verification

Decision D2.

**Files:**
- Modify: `platforms/apple/README.md` (new paragraph after `platforms/apple/README.md:738`)
- Modify: `platforms/android/README.md` (Form fields section, `platforms/android/README.md:692` onward, new paragraph after its tap-area paragraph)
- Modify: `platforms/apple/EmbedPDF/Sources/EmbedPDFUI/PDFReaderView.swift:21-28`
- Modify: `platforms/android/embedpdf/compose/src/main/kotlin/com/embedpdf/compose/PdfReader.kt:104` (the reader KDoc's touch paragraph)
- Test: `platforms/android/embedpdf/compose/src/androidTest/kotlin/com/embedpdf/compose/DeviceFormLayerTest.kt`

- [ ] **Step 1: Write the new README paragraph** on both platforms, in the house voice: a long press inside a small box's tap area belongs to the box and starts no text selection; a tap area stops at the page's edge; a double tap on a box presses it twice and does not zoom; on Android a tap outside the boxes ends an edit while a scroll, pinch or long press does not, and a keyboard hide ends it after 250 ms. Add one sentence each to the `PDFReaderView` and `PdfReader` touch docs for the long press.
- [ ] **Step 2: Add `aTapInsideTheTapAreaFlipsACheckbox`** to `DeviceFormLayerTest`: as `aTapOnACheckboxFlipsItAndThePageShowsIt`, but `performTouchInput { click(Offset(width + 4.dp.toPx(), height / 2)) }` on the `subscribe` node's own coordinates, inside its 48 dp area.
- [ ] **Step 3: Commit.** `docs(apple): form touch routing`; `docs(android): form touch routing`; `test(android): a device tap inside a checkbox's tap area`.

## Manual verification

Run after Task 9, on the host, and record results in the PR.

1. iOS combo box (decision D8). On a physical iPhone, run the demo with `--form-fields`. Set a breakpoint in the `simultaneousGesture` closure of `FormBox.dropdown` (`FormLayer.swift:413-417`). Tap `country` once. Expected: the menu opens on the first tap and the breakpoint hits exactly once. If it never hits, move the press into the menu content: `.onAppear { Task { await model.press(item) } }` on the `ForEach`, run the demo test `testFillTheForm`, and repeat this check.
2. iOS link under a tap area. On the simulator, with a document that has a link within 15 points of a small checkbox, tap between them inside the checkbox's area. Expected: the box toggles, no link activates.
3. Android device test, with the user's approval for host Gradle and the emulator: `./gradlew :compose:connectedDebugAndroidTest -Pandroid.testInstrumentationRunnerArguments.class=com.embedpdf.compose.DeviceFormLayerTest`. Expected: 2 tests pass.
4. Android flash check (#69) on the emulator: commit a text field in the demo with `FORMS` and watch the box. Expected: no frame shows the old value. Repeat on iOS in the simulator.

## Decisions

Recorded decisions (user, 2026-12-02). The user accepted D1 through D9 as recommended. Tasks implement them as written; reopening one needs the user.

- D1. Rename `FormLayer`'s `revision` parameter to `drawnRevision` on both platforms, so an app that drives `FormLayer` itself gets a compile error instead of keeping the flash. Cost: a breaking change to a public init in both 0.0.0 previews.
- D2. A long press inside a small box's tap area belongs to the box, not text selection, and the READMEs say so. Cost: text right beside a small box needs a long press a few points further away.
- D3. Touching boxes keep no outset, and tap areas stop at the page edge. Cost: a small box near the edge gets a lopsided, smaller area.
- D4. On iOS the stage skips any tap or double tap the form layer takes. Cost: a double tap on a box never zooms, and a push button runs its action twice, as two clicks do on the web.
- D5. Android ends an edit on a tap outside the boxes, not on any press, and shares the press with the layer under it, matching iOS where a pan keeps the editor. Cost: the keyboard stays up through a scroll.
- D6. On Android a tap beside a small editor, inside its tap area, does nothing and keeps the edit.
- D7. A keyboard hide ends the Android edit only after 250 ms without it coming back. Cost: a Back-to-dismiss commits 250 ms later.
- D8. Keep the iOS `Menu` with `simultaneousGesture` until the device check in Manual verification step 1; fall back to `onAppear` on the menu content if the press never fires.
- D9. An internal `CompositionLocal` reports the layer's press and focus calls to Compose tests; no public API. Cost: two lines of test-only plumbing in production code.
