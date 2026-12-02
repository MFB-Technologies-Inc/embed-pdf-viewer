# Swift API coverage for the seven unaccounted members Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
>
> **Before starting, read [`docs/conventions/agent-workflow.md`](../../conventions/agent-workflow.md).** It holds the rules every task here assumes: node tooling never runs on the host; Rust, Kotlin and .NET run in the dev container (amd64 for Android); Swift and Xcode run on the host; no `git stash`, explicit-path commits, no push, merge or PR without the maintainer's approval; no AI attribution. Agents without `superpowers:` skills follow its "Executing a plan" section.

**Goal:** `python3 platforms/apple/check-swift-api-coverage.py` and `python3 scripts/check-api-coverage.py --platform kotlin` both pass at the branch tip, every one of the seven members is bound or excluded with a reason, and a real mouse wheel or trackpad scroll over the reader drives `wheelBy` on macOS and Android.

**Architecture:** Five members become exclusions or a mapping to an existing member in `platforms/apple/swift-api-coverage.json`, mirrored in `platforms/android/kotlin-api-coverage.json` (the Kotlin check fails on any Swift row it lacks). `wheel_by` is real exported API with no native facade, so it gets `StageCapability.wheelBy` in Swift and Kotlin, matching the C# `WheelByAsync`. Each reader model then gets a `wheelScrolled` call that runs `wheelBy` in the drag queue, and the UI layer feeds it: an AppKit scroll-wheel monitor in `EmbedPDFUI` on macOS, and a `PointerEventType.Scroll` handler in the Compose `StageReader`.

**Tech Stack:** Python 3 coverage scripts, Swift 6 (SwiftPM, swift-testing, SwiftUI, AppKit), Kotlin (Gradle, JUnit, Robolectric Compose tests, binary-compatibility-validator `.api` dumps), UniFFI bindings already generated.

**Spec:** https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/72, widened by the user on 2026-12-02: Kotlin `wheelBy` in, `settings_revision` mapped to `observeStateRevisions`, real wheel events routed to `wheelBy` in the UI layers.

## Global Constraints

- Swift builds and tests run on the Mac host. Kotlin/Gradle and anything Rust run in the dev container. No node, npm or npx on the host.
- No TypeScript behavior changes under `packages/**`. `packages/framework/web/src/stage-gestures.ts` is read for parity only.
- No Rust changes: the stage ffi already exports `wheel_by` (`crates/plugins/stage/src/ffi.rs:1196`), and the pinned Apple engine and the generated bindings already carry it (`platforms/apple/EmbedPDF/Sources/EmbedPDFBindings/epdf_plugin_stage.swift:2285`, `platforms/android/embedpdf/bindings/src/main/kotlin/uniffi/epdf_plugin_stage/epdf_plugin_stage.kt:4277`).
- Commits: explicit paths in `git add`, no AI attribution, no `Co-Authored-By`.
- Prose (commit bodies, KDoc, doc comments): no em dashes; every line number carries its file path.
- Swift tests never use `@testable import` (standing user rule). Test-only access goes through `@_spi(Testing)` on the declaration and `@_spi(Testing) import` in the test. New tests go in files with plain imports, not in a file that already uses `@testable`.
- Changesets: none. `.changeset` covers the `packages/**` npm packages; platform-only commits such as `1a64de4d9` and `d5a4e55b0` added none.

## Findings at tip 051d6da4c

The check reports exactly the seven members in the issue (it was filed at `c6f1f1ffd`; nothing changed since). `scripts/check-api-coverage.py` is the shared checker; `platforms/apple/check-swift-api-coverage.py` is a thin wrapper. The Kotlin check passes today only because it compares against the Swift manifest. The C# manifest `platforms/dotnet/csharp-api-coverage.json` already accounts for all seven, and its texts and classifications are reused below.

| Member | Arrived | Rust facts | Decision |
|---|---|---|---|
| `commands/src/controller.rs::resolve_command_text` | `c9501fbac` (2026-11-17) | `#[cfg(feature = "harness")]`, no ffi export; JSON text of `resolve_command` for the conformance adapter (`crates/plugins/commands/src/controller.rs:806-814`) | Exclusion, `equivalent-representation`: `Commands.resolve` returns the typed record |
| `redaction/src/read/pending.rs::page_list_calls` | `682f21b32` (2026-11-17) | `harness` + `#[doc(hidden)]`, "For the tests." (`crates/plugins/redaction/src/read/pending.rs:311-317`) | Exclusion, `internal-resource`: test counter |
| `selection/src/controller.rs::load_starts` | `afe3c453c` (2026-11-17) | `harness` + `#[doc(hidden)]`, "For the tests." (`crates/plugins/selection/src/controller.rs:1171-1177`) | Exclusion, `internal-resource`: test counter |
| `stage/src/controller.rs::scene_key_builds` | `16357eeb0` (2026-11-17) | `#[doc(hidden)]`, no export (`crates/plugins/stage/src/controller.rs:277-281`) | Exclusion, `internal-resource`: test counter |
| `stage/src/controller.rs::page_state_reads` | `16357eeb0` (2026-11-17) | `#[doc(hidden)]`, no export (`crates/plugins/stage/src/controller.rs:283-287`) | Exclusion, `internal-resource`: test counter |
| `epdf-kernel/src/kernel.rs::settings_revision` | `76160b466` (2026-11-17) | Settings store revision (`crates/epdf-kernel/src/kernel.rs:2208-2211`); its one caller is the wasm export (`crates/epdf-web/src/exports.rs:530-540`), a TS proxy cache key | Mapping to `PDFViewer.observeStateRevisions` via export `state_revision` (`crates/epdf-viewer-host/src/lib.rs:709`), as the kernel `on_settings_changed` row (`platforms/apple/swift-api-coverage.json:11294`) and the C# row do. No new code |
| `stage/src/camera/wheel.rs::wheel_by` | `861de9764` (2026-11-12) | Capability member with ffi export; `false` when `scroll_chaining` (default `true`, `crates/plugins/stage/src/settings.rs:57`) hands the wheel to the host (`crates/plugins/stage/src/camera/wheel.rs:67-73`) | Binding in Swift and Kotlin, then wired to real wheel events on macOS and Android |

### How the web viewer routes wheels, and what the native layers copy

`packages/framework/web/src/stage-gestures.ts:681-710` treats the wheel as ambient navigation in every tool mode. A ctrl/meta wheel zooms through `zoomAround`; any other wheel calls `wheelBy(-deltaX, -deltaY, event.timeStamp)` (shift swaps the axes) and cancels the event only when `wheelBy` returns `true`, so a refused wheel scrolls the page around the viewer. Trackpad momentum arrives as more wheel events, and the stage reads their speed from the event time.

The native layers copy: every tool mode, independent of `isPanEnabled` and `forwardsDrags` (those gate touches, and a wheel is not a touch); the event's own timestamp in ms; momentum events passed through like any other. They differ in three places:

- `wheelBy` is synchronous in wasm but async over UniFFI, so neither native layer can decide synchronously whether to keep an event. macOS swallows the event, awaits `wheelBy`, and on `false` re-sends it up the responder chain. Compose cannot re-send a pointer event, so Android consumes every scroll over the reader and drops a `false`: no scroll chaining on Android (see Decisions).
- Sign: `NSEvent.scrollingDeltaX/Y` already point the way the content moves, the `panBy` convention, so macOS passes them unchanged. Compose `scrollDelta` points like browser `deltaY`, so Android negates, like the web.
- Units: macOS line-based wheels (`hasPreciseScrollingDeltas == false`) multiply by 40 points per line, WebKit's `Scrollbar::pixelsPerLineStep()`. Android multiplies by `ViewConfiguration.scaledHorizontalScrollFactor` / `scaledVerticalScrollFactor` (px per notch) and divides by density, since the reader model works in dp.

Ctrl/cmd wheel zoom stays out: pinch already zooms on both platforms (`MagnifyGesture` in `platforms/apple/EmbedPDF/Sources/EmbedPDFUI/StageReaderView.swift:107-110`).

## Decisions

- Android wheel wiring is in (user, 2026-12-02). Task 6 routes Compose scroll events to `wheelBy` for parity with macOS and the web. Mouse wheels reach Android through ChromeOS, DeX and desktop mode; touchpad two-finger scrolls already arrive as touches and pan.
- No scroll chaining on Android for now (user, 2026-12-02). The Compose reader consumes every scroll over it, so a `false` from `wheelBy` is dropped. The cost: an app that nests `StageReader` in a scrolling layout gets a wheel that stops at the reader's edges instead of scrolling the parent, unlike macOS and the web. The rejected alternative consumed only when the stage's last-read scroll metrics showed room (`scroll.canScroll`, used for accessibility at `platforms/android/embedpdf/compose/src/main/kotlin/com/embedpdf/compose/StageReader.kt:172-177`), approximating `scroll_chaining` from cached metrics at the risk of disagreeing with `wheel_by`'s stream rule. Task 6 documents the limitation in `platforms/android/README.md`.

## Review Focus

- A Kotlin manifest that lags the Swift one: `member missing from the Kotlin manifest`. Tasks 1 and 3 run both checks.
- An exclusion in one manifest and a mapping in the other: `exclusion differs from the Swift manifest`. Every Kotlin row copies the Swift row's kind.
- macOS: the monitor must ignore wheels outside the reader's bounds or in another window, or a sidebar beside the reader stops scrolling. Task 5 tests the bounds check.
- macOS: wheels that arrive while an earlier `wheelBy` is still out must stay in order, or momentum coasts backwards. Both platforms run `wheelScrolled` through `dragCalls`, which serializes.
- A zero-delta wheel returns `true` without moving (`crates/plugins/stage/src/camera/wheel.rs:79-81`). Pinned in the Task 2 and Task 3 tests.

---

### Task 1: Exclusion and mapping rows for the six non-binding members

**Files:**
- Modify: `platforms/apple/swift-api-coverage.json` (six new members)
- Modify: `platforms/android/kotlin-api-coverage.json` (six new members)

**Interfaces:**
- Produces: six Swift rows and six Kotlin rows keyed `(path, owner, symbol)`. Owners: `CommandsCapability`, `RedactionCapability`, `SelectionCapability`, `StageCapability` (two), `Kernel`.

- [ ] **Step 1: Confirm the failing check**

Run: `python3 platforms/apple/check-swift-api-coverage.py`
Expected: exit 1, the seven `unaccounted Rust member` lines from the issue.

- [ ] **Step 2: Add the five exclusion rows to `platforms/apple/swift-api-coverage.json`**

Each row is `{"crate", "path", "owner", "symbol", "exclusion", "classification"}`. Copy `exclusion` and `classification` verbatim from the same member's row in `platforms/dotnet/csharp-api-coverage.json`:

| symbol | crate | owner | classification |
|---|---|---|---|
| `resolve_command_text` | `commands` | `CommandsCapability` | `equivalent-representation` (in the copied text, replace `ResolveAsync` with `Commands.resolve`) |
| `page_list_calls` | `redaction` | `RedactionCapability` | `internal-resource` |
| `load_starts` | `selection` | `SelectionCapability` | `internal-resource` |
| `scene_key_builds` | `stage` | `StageCapability` | `internal-resource` |
| `page_state_reads` | `stage` | `StageCapability` | `internal-resource` |

Place each row with its crate's other rows (the file is grouped by crate, not sorted; `resolve_command` is at `platforms/apple/swift-api-coverage.json:2560`).

- [ ] **Step 3: Add the `settings_revision` mapping row to `platforms/apple/swift-api-coverage.json`**

```json
{"crate": "epdf-kernel", "path": "crates/epdf-kernel/src/kernel.rs", "owner": "Kernel", "symbol": "settings_revision",
 "export": {"path": "crates/epdf-viewer-host/src/lib.rs", "symbol": "state_revision"},
 "swift": {"path": "platforms/apple/EmbedPDF/Sources/EmbedPDF/PDFViewer.swift", "symbol": "observeStateRevisions"}}
```

Beside the kernel `on_settings_changed` row (`platforms/apple/swift-api-coverage.json:11294`), in the file's two-space, one-key-per-line formatting.

- [ ] **Step 4: Run the Swift check**

Run: `python3 platforms/apple/check-swift-api-coverage.py`
Expected: exit 1 with one line, `unaccounted Rust member: crates/plugins/stage/src/camera/wheel.rs::wheel_by`.

- [ ] **Step 5: Mirror the six rows in `platforms/android/kotlin-api-coverage.json`**

Exclusion rows carry `"exclusion": "Excluded in platforms/apple/swift-api-coverage.json, which gives the reason."` (the file's standard text, as on the `get_hovered` row). The `settings_revision` row carries `"kotlin": {"path": "platforms/android/embedpdf/embedpdf/src/main/kotlin/com/embedpdf/PdfViewer.kt", "symbol": "observeStateRevisions"}`, beside the kernel `on_settings_changed` row (`platforms/android/kotlin-api-coverage.json:8102`).

- [ ] **Step 6: Run both checks and the checker's unit tests**

Run:
```bash
python3 scripts/check-api-coverage.py --platform kotlin
PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s platforms/apple/tests -p test_swift_api_coverage.py
PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s platforms/android/tests -p test_kotlin_api_coverage.py
```
Expected: `Kotlin API accounting: 909 members of the Swift manifest (761 ported, 0 pending, 148 exclusions).`; both unittest runs `OK`.

- [ ] **Step 7: Commit**

```bash
git add platforms/apple/swift-api-coverage.json platforms/android/kotlin-api-coverage.json
git commit -m "chore(coverage): account for the harness counters and settings_revision in the Swift and Kotlin manifests" \
  -m "Five members are test counters or a conformance-harness helper with no export; they take the C# manifest's exclusions. settings_revision maps to observeStateRevisions, as on_settings_changed and the C# row do. Part of #72."
```

### Task 2: Kotlin `Stage.wheelBy`

Kotlin comes before the Swift row because the Kotlin check rejects a Kotlin row the Swift manifest lacks, and Task 3 adds both rows together.

**Files:**
- Modify: `platforms/android/embedpdf/embedpdf/src/main/kotlin/com/embedpdf/Stage.kt` (next to `isMoving`, `Stage.kt:210`)
- Modify: `platforms/android/embedpdf/embedpdf/api/embedpdf.api` (regenerated)
- Test: `platforms/android/embedpdf/embedpdf/src/test/kotlin/com/embedpdf/StageTest.kt`

**Interfaces:**
- Produces: `public suspend fun wheelBy(dx: Double, dy: Double, timeMs: Double): Boolean` on `com.embedpdf.StageCapability`.

- [ ] **Step 1: Write the failing test `aWheelPansTheView` in `StageTest.kt`**, after `aPanGestureMovesTheCamera`

```kotlin
@Test
fun aWheelPansTheView() = viewerTest {
    val (viewer, _, stage) = opened()
    val before = stage.camera()
    // Signed like panBy: a negative dy moves down the document, where there is room.
    assertTrue(stage.wheelBy(0.0, -40.0, 0.0))
    assertTrue(stage.wheelBy(0.0, 0.0, 8.0)) // a wheel that moves nothing is kept
    assertTrue(stage.wheelBy(0.0, -40.0, 16.0))
    while (stage.isMoving()) delay(10)
    assertNotEquals(before.y, stage.camera().y)
    viewer.destroy()
}
```

- [ ] **Step 2: Run it in the dev container and see it fail**

Run: `cd platforms/android/embedpdf && ./gradlew :embedpdf:testDebugUnitTest --tests 'com.embedpdf.StageTest.aWheelPansTheView'`
Expected: compile failure, `Unresolved reference 'wheelBy'`.

- [ ] **Step 3: Add `wheelBy` to `Stage.kt`**

`= viewer.call { handle.wheelBy(dx, dy, timeMs) }`, like `isMoving`. KDoc: pan by a wheel's delta in viewport px, signed like `panBy`; `timeMs` is on a clock that only goes forward; `false` means the `scrollChaining` setting hands this wheel to the surrounding view.

- [ ] **Step 4: Regenerate the API dump, run the tests and the check**

Run (dev container): `cd platforms/android/embedpdf && ./gradlew :embedpdf:apiDump && ./gradlew :embedpdf:testDebugUnitTest --tests 'com.embedpdf.StageTest' :embedpdf:apiCheck`
Expected: `BUILD SUCCESSFUL`; the `embedpdf.api` diff is the one new `wheelBy (DDDLkotlin/coroutines/Continuation;)Ljava/lang/Object;` line.

- [ ] **Step 5: Commit**

```bash
git add platforms/android/embedpdf/embedpdf/src/main/kotlin/com/embedpdf/Stage.kt \
  platforms/android/embedpdf/embedpdf/src/test/kotlin/com/embedpdf/StageTest.kt \
  platforms/android/embedpdf/embedpdf/api/embedpdf.api
git commit -m "feat(android): Stage.wheelBy"
```

### Task 3: Swift `StageCapability.wheelBy` and its coverage rows

**Files:**
- Modify: `platforms/apple/EmbedPDF/Sources/EmbedPDF/Plugins/Stage.swift` (Motion section, after `isMoving`, `Stage.swift:157`)
- Test: `platforms/apple/EmbedPDF/Tests/EmbedPDFTests/StageTests.swift`
- Modify: `platforms/apple/swift-api-coverage.json`, `platforms/android/kotlin-api-coverage.json` (one row each)

**Interfaces:**
- Consumes: Kotlin `wheelBy` from Task 2.
- Produces: `public func wheelBy(dx: Double, dy: Double, timeMs: Double) async throws(PDFError) -> Bool` on `StageCapability`.

- [ ] **Step 1: Write the failing test `aWheelPansTheView` in `StageTests.swift`**, after `aPanGestureMovesTheCamera`

```swift
@Test func aWheelPansTheView() async throws {
  let (_, _, stage) = try await opened()
  let before = try await stage.camera()
  // Signed like panBy: a negative dy moves down the document, where there is room.
  #expect(try await stage.wheelBy(dx: 0, dy: -40, timeMs: 0))
  #expect(try await stage.wheelBy(dx: 0, dy: 0, timeMs: 8)) // a wheel that moves nothing is kept
  #expect(try await stage.wheelBy(dx: 0, dy: -40, timeMs: 16))
  while try await stage.isMoving() { try await Task.sleep(for: .milliseconds(10)) }
  #expect(try await stage.camera().y != before.y)
}
```

- [ ] **Step 2: Run it on the Mac host and see it fail**

Run: `cd platforms/apple/EmbedPDF && swift test --filter StageTests`
Expected: build error, `value of type 'StageCapability' has no member 'wheelBy'`.

- [ ] **Step 3: Add `wheelBy` to `Stage.swift`**

One line through `bridged`, like `isMoving`. Doc comment with the same three facts as the Kotlin KDoc, citing `StageCapability::wheel_by` in `crates/plugins/stage/src/camera/wheel.rs` the way `beginGesture`'s comment cites its Rust source.

- [ ] **Step 4: Run the Swift tests**

Run: `cd platforms/apple/EmbedPDF && swift test --filter StageTests`
Expected: all `StageTests` pass, `aWheelPansTheView` included.

- [ ] **Step 5: Add the `wheel_by` rows**

Swift, beside `pan_by` (`platforms/apple/swift-api-coverage.json:9260`):
```json
{"crate": "stage", "path": "crates/plugins/stage/src/camera/wheel.rs", "owner": "StageCapability", "symbol": "wheel_by",
 "export": {"path": "crates/plugins/stage/src/ffi.rs", "symbol": "wheel_by"},
 "swift": {"path": "platforms/apple/EmbedPDF/Sources/EmbedPDF/Plugins/Stage.swift", "symbol": "wheelBy"}}
```
Kotlin, beside `pan_by` (`platforms/android/kotlin-api-coverage.json:6639`): the same key fields plus `"kotlin": {"path": "platforms/android/embedpdf/embedpdf/src/main/kotlin/com/embedpdf/Stage.kt", "symbol": "wheelBy"}`.

- [ ] **Step 6: Run every check**

Run:
```bash
python3 platforms/apple/check-swift-api-coverage.py
python3 scripts/check-api-coverage.py --platform kotlin
PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s platforms/apple/tests -p test_swift_api_coverage.py
PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s platforms/android/tests -p test_kotlin_api_coverage.py
```
Expected: `Swift API accounting: ... 910 members (762 mapped, 148 exclusions). ...`; `Kotlin API accounting: 910 members of the Swift manifest (762 ported, 0 pending, 148 exclusions).`; both unittest runs `OK`.

- [ ] **Step 7: Commit**

```bash
git add platforms/apple/EmbedPDF/Sources/EmbedPDF/Plugins/Stage.swift \
  platforms/apple/EmbedPDF/Tests/EmbedPDFTests/StageTests.swift \
  platforms/apple/swift-api-coverage.json platforms/android/kotlin-api-coverage.json
git commit -m "feat(apple): StageCapability.wheelBy; wheel_by coverage rows" -m "Closes #72."
```

### Task 4: `StageReaderModel.wheelScrolled` (Swift)

**Files:**
- Modify: `platforms/apple/EmbedPDF/Sources/EmbedPDFModels/StageReaderModel.swift` (`enum Call` at `StageReaderModel.swift:41`; new method after `dragCancelled`, `StageReaderModel.swift:390`)
- Create: `platforms/apple/EmbedPDF/Tests/EmbedPDFUITests/StageReaderWheelTests.swift` (plain `import EmbedPDF`, `import EmbedPDFModels`, `import Foundation`, `import Testing`; not added to `StageReaderModelTests.swift`, which uses `@testable`)

**Interfaces:**
- Consumes: `StageCapability.wheelBy` (Task 3). Everything the tests touch (`wheelScrolled`, `stage`, `isPanEnabled`, `sizeChanged`, `task()`) is public, so no `@_spi` is needed.
- Produces: `public func wheelScrolled(dx: Double, dy: Double, timeMs: Double) async -> Bool` on `StageReaderModel`. Runs through `dragCalls` so wheels stay in order with each other and with drags. Not gated by `isPanEnabled`. A thrown `PDFError` records `failed(.wheel, error)` and returns `true`, so a broken stage does not send wheels to the parent; success calls `succeeded(.wheel)`. New `Call` case `wheel`.

- [ ] **Step 1: Write the failing tests** in a `@MainActor @Suite(.serialized, .timeLimit(.minutes(1))) struct StageReaderWheelTests` with its own `model()` helper copied from `StageReaderModelTests.swift:38-47`

```swift
@Test func aWheelScrollsTheReader() async throws {
  let (model, task) = try await model()
  defer { task.cancel() }
  await model.sizeChanged(CGSize(width: 390, height: 844), displayScale: 3)
  let before = try await model.stage.camera()
  #expect(await model.wheelScrolled(dx: 0, dy: -40, timeMs: 0))
  #expect(await model.wheelScrolled(dx: 0, dy: -40, timeMs: 16))
  while try await model.stage.isMoving() { try await Task.sleep(for: .milliseconds(10)) }
  #expect(try await model.stage.camera().y != before.y)
}

/// scrollChaining is on by default: a wheel that starts at the top edge
/// pushing up is the parent's.
@Test func aWheelPastTheTopIsLeftToTheParent() async throws {
  let (model, task) = try await model()
  defer { task.cancel() }
  await model.sizeChanged(CGSize(width: 390, height: 844), displayScale: 3)
  #expect(await model.wheelScrolled(dx: 0, dy: 40, timeMs: 0) == false)
}

@Test func aWheelScrollsWithPanDisabled() async throws {
  let (model, task) = try await model()
  defer { task.cancel() }
  await model.sizeChanged(CGSize(width: 390, height: 844), displayScale: 3)
  model.isPanEnabled = false
  #expect(await model.wheelScrolled(dx: 0, dy: -40, timeMs: 0))
}
```

- [ ] **Step 2: Run and see them fail**

Run: `cd platforms/apple/EmbedPDF && swift test --filter StageReaderWheelTests`
Expected: build error, `value of type 'StageReaderModel' has no member 'wheelScrolled'`.

- [ ] **Step 3: Implement `wheelScrolled` and the `wheel` call case**

Doc comment: wheel deltas in points, signed like `panBy`; `timeMs` from the event's own clock; `false` means the stage left this wheel to the view around the reader.

- [ ] **Step 4: Run and see them pass**

Run: `cd platforms/apple/EmbedPDF && swift test --filter StageReaderWheelTests`
Expected: all pass. If `aWheelPastTheTopIsLeftToTheParent` returns `true`, read `crates/plugins/stage/src/camera/wheel.rs:73-110` for the edge rule before changing the test, and report it rather than weakening the assertion.

- [ ] **Step 5: Commit**

```bash
git add platforms/apple/EmbedPDF/Sources/EmbedPDFModels/StageReaderModel.swift \
  platforms/apple/EmbedPDF/Tests/EmbedPDFUITests/StageReaderWheelTests.swift
git commit -m "feat(apple): StageReaderModel.wheelScrolled"
```

### Task 5: macOS scroll-wheel routing in `StageReaderView`

A SwiftUI overlay `NSView` that claims scroll events through `hitTest` risks taking clicks from the reader's SwiftUI gestures. A local event monitor installed by a zero-size background view never sits in the hit path, so the plan uses that.

**Files:**
- Create: `platforms/apple/EmbedPDF/Sources/EmbedPDFUI/ScrollWheelRouting.swift` (whole file under `#if os(macOS)`)
- Modify: `platforms/apple/EmbedPDF/Sources/EmbedPDFUI/StageReaderView.swift` (add `.background(ScrollWheelRouting(...))` beside the gestures, `StageReaderView.swift:95-118`, under `#if os(macOS)`)
- Test: `platforms/apple/EmbedPDF/Tests/EmbedPDFUITests/ScrollWheelRoutingTests.swift` (whole file under `#if os(macOS)`; imports `AppKit`, `@_spi(Testing) import EmbedPDFUI`, `Testing`)

**Interfaces:**
- Consumes: `StageReaderModel.wheelScrolled(dx:dy:timeMs:)` (Task 4).
- Produces, in `EmbedPDFUI`. What the tests use (`WheelSample`, `wheelSample(of:)`, `ScrollWheelRoutingView` with `onWheel`, `claims` and `route`) is `@_spi(Testing) public`; `ScrollWheelRouting` and the monitor wiring stay internal. The tests import `@_spi(Testing) import EmbedPDFUI`, never `@testable`:
  - `struct WheelSample: Equatable { var dx: Double; var dy: Double; var timeMs: Double }`
  - `static let pointsPerLine: Double = 40`
  - `func wheelSample(of event: NSEvent) -> WheelSample`: `scrollingDeltaX/Y` unchanged in sign, times `pointsPerLine` when `!event.hasPreciseScrollingDeltas`; `timeMs = event.timestamp * 1000`.
  - `final class ScrollWheelRoutingView: NSView` with `var onWheel: @MainActor (WheelSample) async -> Bool`, `func claims(_ event: NSEvent) -> Bool` (event in this view's window and `bounds.contains(convert(event.locationInWindow, from: nil))`), and `func route(_ event: NSEvent) -> NSEvent?`: returns `nil` and starts a `Task` that awaits `onWheel(wheelSample(of: event))` and, on `false`, calls `nextResponder?.scrollWheel(with: event)`; returns `event` unchanged when not claimed. The monitor (`NSEvent.addLocalMonitorForEvents(matching: .scrollWheel)`) is added in `viewDidMoveToWindow` when the window is non-nil, removed when it becomes nil, and calls `route`.
  - `struct ScrollWheelRouting: NSViewRepresentable` that sizes the view to the reader and sets `onWheel` to `model.wheelScrolled`.
  - Tasks started by `route` must run in event order: chain each on the previous one (keep the last `Task` and await it first), since the model serializes only calls it has received.

- [ ] **Step 1: Write the failing tests in `ScrollWheelRoutingTests.swift`**

Build events with `NSEvent(cgEvent: CGEvent(scrollWheelEvent2Source: nil, units: .pixel | .line, wheelCount: 2, wheel1:, wheel2:, wheel3: 0)!)!`. Host the view in an offscreen `NSWindow` (`contentRect` 400 by 400) at frame 0,0,200,200; set the CGEvent `location` to place it in or out of the view.

- `aPixelWheelKeepsItsDeltas`: pixel event `wheel1: -30, wheel2: 5`; `wheelSample(of:)` equals `WheelSample(dx: event.scrollingDeltaX, dy: event.scrollingDeltaY, timeMs: event.timestamp * 1000)`, and `dy < 0`.
- `aLineWheelScalesByFortyPointsALine`: line event `wheel1: -1`; `#expect(!event.hasPreciseScrollingDeltas)`; sample `dy == event.scrollingDeltaY * 40`.
- `aWheelOutsideTheReaderIsNotClaimed`: event at window point (300, 300); `route` returns the event and `onWheel` is never called.
- `aRefusedWheelGoesToTheNextResponder`: `onWheel` returns `false`; a recording `NSResponder` subclass set as `nextResponder` receives the same event (`expectObserved`-style wait until its list has one element); `route` returned `nil`.
- `aTakenWheelStopsHere`: `onWheel` returns `true`; after the handler runs, the recorder is empty.
- `wheelsArriveInOrder`: three claimed events routed back to back with an `onWheel` that sleeps 10 ms on the first; the recorded `timeMs` values are ascending.

- [ ] **Step 2: Run and see them fail**

Run: `cd platforms/apple/EmbedPDF && swift test --filter ScrollWheelRoutingTests`
Expected: build error, `cannot find 'ScrollWheelRoutingView' in scope`.

- [ ] **Step 3: Implement `ScrollWheelRouting.swift` and attach it in `StageReaderView`**

Add a sentence to the `StageReaderView` type doc (`StageReaderView.swift:4-22`): on macOS a mouse wheel or trackpad scroll over the reader scrolls it in any tool mode, and a wheel the stage leaves (`scrollChaining`) goes to the view around the reader.

- [ ] **Step 4: Run the UI tests**

Run: `cd platforms/apple/EmbedPDF && swift test --filter 'ScrollWheelRoutingTests|StageReaderWheelTests'`
Expected: all pass.

- [ ] **Step 5: Build for iOS so the `#if os(macOS)` fences hold**

Run: `cd platforms/apple/EmbedPDF && xcodebuild build -scheme EmbedPDF-Package -destination 'generic/platform=iOS'`
Expected: `BUILD SUCCEEDED`.

- [ ] **Step 6: Check it by hand in the macOS demo**

Run `platforms/apple/EmbedPDFDemo` on macOS. Expected: a mouse wheel and a two-finger trackpad scroll move the pages, trackpad momentum coasts, a click on a link still activates it, a drag still pans, and scrolling a sidebar beside the reader still scrolls the sidebar.

- [ ] **Step 7: Commit**

```bash
git add platforms/apple/EmbedPDF/Sources/EmbedPDFUI/ScrollWheelRouting.swift \
  platforms/apple/EmbedPDF/Sources/EmbedPDFUI/StageReaderView.swift \
  platforms/apple/EmbedPDF/Tests/EmbedPDFUITests/ScrollWheelRoutingTests.swift
git commit -m "feat(apple): a mouse wheel or trackpad scroll moves the reader on macOS"
```

### Task 6: Android wheel routing in the Compose `StageReader`

In scope, with no scroll chaining (see Decisions).

**Files:**
- Modify: `platforms/android/embedpdf/models/src/main/kotlin/com/embedpdf/models/StageReaderModel.kt` (`enum class Call` at `StageReaderModel.kt:185` gains `WHEEL`; new method after `dragCancelled`, `StageReaderModel.kt:473`)
- Modify: `platforms/android/embedpdf/models/api/models.api` (regenerated)
- Modify: `platforms/android/embedpdf/compose/src/main/kotlin/com/embedpdf/compose/StageReader.kt` (a second `.pointerInput(reader)` after `StageReader.kt:180`, and a private `readerWheel` beside `readerGestures`, `StageReader.kt:247`)
- Modify: `platforms/android/README.md` (the `## Compose` section, `platforms/android/README.md:634-665`, and `## Limitations`, `platforms/android/README.md:1196`)
- Test: `platforms/android/embedpdf/models/src/test/kotlin/com/embedpdf/models/StageReaderModelTest.kt`
- Test: `platforms/android/embedpdf/compose/src/test/kotlin/com/embedpdf/compose/StageReaderGestureTest.kt`

**Interfaces:**
- Consumes: Kotlin `Stage.wheelBy` (Task 2).
- Produces: `public suspend fun wheelScrolled(dx: Float, dy: Float, timeMs: Long): Boolean` on `com.embedpdf.models.StageReaderModel`, in dp, signed like `panBy`, run through `dragCalls.enqueue { ... }.await()`, not gated by `isPanEnabled`; a `PdfException` records `failed(Call.WHEEL, e)` and returns `true`.
- `readerWheel(reader, scope, horizontalFactor: Float, verticalFactor: Float)` loops `awaitPointerEventScope { awaitPointerEvent() }`; on `PointerEventType.Scroll` it consumes every change and sends `reader.wheelScrolled(-scrollDelta.x * horizontalFactor / density, -scrollDelta.y * verticalFactor / density, change.uptimeMillis)` through the same undispatched `send` pattern as `readerGestures` (`StageReader.kt:252-264`). The composable reads the factors from `ViewConfiguration.get(LocalContext.current).scaledHorizontalScrollFactor` / `scaledVerticalScrollFactor`.

- [ ] **Step 1: Write the failing tests**

In `StageReaderModelTest.kt`, mirroring Task 4: `aWheelScrollsTheReader` (two `wheelScrolled(0f, -40f, t)` calls return `true`, camera `y` changes once `stage.isMoving()` is false), `aWheelPastTheTopIsLeftToTheParent` (`wheelScrolled(0f, 40f, 0)` is `false`), `aWheelScrollsWithPanDisabled`.

In `StageReaderGestureTest.kt`:
```kotlin
@OptIn(ExperimentalTestApi::class)
@Test
fun aMouseWheelScrollsTheReader() {
    val r = reader("report")
    try {
        val camera = r.model.camera.value
        compose.onNodeWithTag("reader").performMouseInput { scroll(3f) }
        compose.pumpUntil(message = { "camera ${r.model.camera.value}" }) { r.model.camera.value.y != camera.y }
    } finally {
        r.o.destroy()
    }
}
```

- [ ] **Step 2: Run them in the dev container and see them fail**

Run: `cd platforms/android/embedpdf && ./gradlew :models:testDebugUnitTest --tests '*StageReaderModelTest*' :compose:testDebugUnitTest --tests '*StageReaderGestureTest*'`
Expected: compile failure, `Unresolved reference 'wheelScrolled'`.

- [ ] **Step 3: Implement `wheelScrolled`, `Call.WHEEL`, and `readerWheel`**

KDoc on `wheelScrolled` as in Task 4, plus one sentence: the Compose reader consumes every scroll over it, so a `false` does not reach a scrolling parent.

- [ ] **Step 3b: Document the wheel and its limitation in `platforms/android/README.md`**

In `## Compose`, after the paragraph listing the public pieces: a mouse wheel over `StageReader` scrolls the pages in any tool mode. In `## Limitations`, one sentence with the cost: the reader keeps every wheel over it, so in a scrolling layout the wheel stops at the reader's edges rather than scrolling the parent, as it would on macOS and the web (`scrollChaining` has no effect on Android). Use the `writing-style` skill (maintainer register); no em dashes.

- [ ] **Step 4: Regenerate the dump and run the tests and checks**

Run (dev container): `cd platforms/android/embedpdf && ./gradlew :models:apiDump && ./gradlew :models:testDebugUnitTest :compose:testDebugUnitTest :models:apiCheck :compose:apiCheck`
Expected: `BUILD SUCCESSFUL`; the `models.api` diff is the one new `wheelScrolled` line; `compose.api` unchanged.

- [ ] **Step 5: Commit**

```bash
git add platforms/android/embedpdf/models/src/main/kotlin/com/embedpdf/models/StageReaderModel.kt \
  platforms/android/embedpdf/models/api/models.api \
  platforms/android/embedpdf/compose/src/main/kotlin/com/embedpdf/compose/StageReader.kt \
  platforms/android/embedpdf/models/src/test/kotlin/com/embedpdf/models/StageReaderModelTest.kt \
  platforms/android/embedpdf/compose/src/test/kotlin/com/embedpdf/compose/StageReaderGestureTest.kt \
  platforms/android/README.md
git commit -m "feat(android): a mouse wheel scrolls the Compose reader" \
  -m "The reader keeps every wheel over it: no scroll chaining on Android for now."
```

## Out of scope

- Ctrl/cmd wheel zoom: pinch already zooms on both platforms.
- iPadOS pointer scrolling (`UIPanGestureRecognizer.allowedScrollTypesMask`). Whether an iPad trackpad scroll reaches the reader's `DragGesture` today was not checked; it belongs in its own issue.
