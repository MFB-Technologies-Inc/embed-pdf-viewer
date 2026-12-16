# iOS form touch Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
>
> **Before starting, read [`docs/conventions/agent-workflow.md`](../../conventions/agent-workflow.md).** Agents without `superpowers:` skills follow its "Executing a plan" section.

**Goal:** Close [#74](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/74): an app with its own `StageReaderView` can keep a form's taps off the page, and we know from a real iPhone that opening a combo box runs its action exactly once.

**Architecture:** `FormLayer.takesTap` already answers the question `StageReaderView.overlayTakesTap` asks, so it becomes public with its signature unchanged. For the combo box, the demo app gains a launch argument that opens a form whose combo box has an action and shows how many actions ran. One XCUITest reads that number on the simulator and on a phone. The dropdown changes only if the count is wrong.

**Tech Stack:** SwiftUI, Swift Testing (`EmbedPDFUITests`), XCUITest (`EmbedPDFDemoUITests`), Python 3 for the fixture.

**Spec:** the two open items in [#74](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/74).

**Based on:** `643a7282f4`. Line numbers are from there; find them again by symbol before editing.

## Decision for the maintainer

Task 1 makes `FormLayer.takesTap` public. We recommend it: without it, an app that builds its own reader has to copy the tap-area geometry (the 44-point minimum, the neighbour gap, the page edge, the turned boxes) and keep it in step with ours. The cost is one more public function whose five parameters we then have to keep. The alternative is to leave it `package` and keep the gap in the release notes. Approving this plan approves the public call; to decline, drop Task 1.

## Global Constraints

- Swift and Xcode run on the Mac host. Node, npm, pnpm and TypeScript tooling run only in the dev container. No task here needs them.
- No behavior change under `packages/**`, and no edit to `platforms/apple/build-xcframework.sh`: it is an input of the engine hash, so a new line in its fixture list makes the pinned engine stale.
- Swift tests never use `@testable import`.
- Minimum iOS is 17.0. No API newer than that without an availability check.
- Commit by explicit path, prefixes `feat(apple):`, `test(apple):`, `fix(apple):`, `docs(apple):`. No AI attribution. No push, merge, issue comment or issue close without the maintainer's approval.
- No changeset: `platforms/apple` has no `package.json`. User-visible changes go in `docs/releases/0.0.0-swift.18.md`, which is not released yet. If it has been by then, use the next file.
- No em dashes in prose. Never commit a team id, a device id or a device name.

### Engine

The pinned engine (`apple-engine-dcc06035414afdc7`) lacks the sync types this tree uses, so the package doesn't build against it. Either start after the next engine is published and pinned, or run `bash platforms/apple/build-xcframework.sh` once with `LIB_ROOT` pointing at the four Apple PDFium slices of the pinned `runtime-src`, and prefix every `xcodebuild` and `tuist` command with `EMBEDPDF_LOCAL_ENGINE=1`.

### Commands

`$SIM` is the id of an available iPhone simulator (`xcrun simctl list devices available`).

Package tests:

```bash
cd platforms/apple/EmbedPDF
xcodebuild test -scheme EmbedPDF-Package -destination "platform=iOS Simulator,id=$SIM" \
  -only-testing:EmbedPDFUITests/FormLayerTests
```

Demo UI tests:

```bash
cd platforms/apple/EmbedPDFDemo
mise exec -- tuist generate --no-open
xcodebuild test -workspace EmbedPDFDemo.xcworkspace -scheme EmbedPDFDemo \
  -destination "platform=iOS Simulator,id=$SIM" -derivedDataPath .build/dd \
  -only-testing:EmbedPDFDemoUITests/ComboBoxActionTests
```

## Review Focus

1. The menu opened by press-and-hold instead of a tap. `TapGesture` can fail on a long touch, so the menu may open with no action run. Expected: one. Pinned in Task 2 (`testHoldingTheBoxRunsTheActionOnce`).
2. Hold, slide to an option, lift. Expected: the option is picked and the action ran once. Pinned in Task 2 (`testSlidingToAnOptionRunsTheActionOnce`).
3. The menu dismissed without a choice and opened again. Expected: two, one per opening. Pinned in Task 2 (`testOpeningTwiceRunsTheActionTwice`).
4. A disabled combo box. Expected: a tap runs the action once and opens no menu. It takes the `tapTarget` path, which Task 3 must leave alone. Pinned in Task 3.
5. `takesTap` called for a page the model hasn't loaded. Expected: `false`, so the page gets the tap. Pinned in Task 1 (`aPageThatIsNotLoadedTakesNoTap`).

---

### Task 1: `FormLayer.takesTap` is public

**Files:**
- Modify: `platforms/apple/EmbedPDF/Sources/EmbedPDFUI/FormLayer.swift:281-290`
- Modify: `platforms/apple/EmbedPDF/Snippets/Reference/ReaderComponents.swift:37-54`
- Modify: `platforms/apple/EmbedPDF/Sources/EmbedPDFUI/StageReaderView.swift` (the `overlayTakesTap` paragraph of `init`'s doc comment)
- Modify: `platforms/apple/EmbedPDF/Sources/EmbedPDFUI/EmbedPDFUI.docc/ReaderView.md` ("Form input")
- Modify: `docs/releases/0.0.0-swift.18.md`
- Test: `platforms/apple/EmbedPDF/Tests/EmbedPDFUITests/FormLayerTests.swift`

**Interfaces:**
- Produces: `public static func takesTap(at point: CGPoint, on visiblePage: StageVisiblePage, info: PageInfo, model: FormLayerModel, passesTouches: Bool) -> Bool`. Same body and parameters as today.

- [ ] **Step 1: Write the edge test** next to `aTapInsideATapAreaIsTheLayers`, with that test's helpers:

```swift
@Test
func aPageThatIsNotLoadedTakesNoTap() async throws {
  let opened = try await opened()
  let page = visiblePage(opened.info, scale: 360 / opened.info.width)
  await opened.model.load(opened.info.page)
  let box = FormLayer.placement(of: try await item("subscribe", in: opened), on: page, info: opened.info)
  func taken() -> Bool {
    FormLayer.takesTap(at: box.center, on: page, info: opened.info, model: opened.model, passesTouches: false)
  }
  #expect(taken())
  opened.model.unload(opened.info.page)
  #expect(!taken())
  try await opened.viewer.destroy()
}
```

It passes already, because tests in this package see `package` symbols. It guards the behavior we are about to promise.

- [ ] **Step 2: Make the snippet fail.** Snippets compile as a separate module, so they prove the access level. In `FormReader`, give `StageReaderView` this argument after `pageOverlay`:

```swift
overlayTakesTap: { page, point in
  guard let info = session.pageInfo(for: page) else { return false }
  return FormLayer.takesTap(
    at: point, on: page, info: info, model: form, passesTouches: session.reader.forwardsDrags)
}
```

Run: `cd platforms/apple/EmbedPDF && swift build --product ReaderComponents`
Expected: FAIL, `'takesTap' is inaccessible due to 'package' protection level`.

- [ ] **Step 3: Change `package` to `public`** on `takesTap`. Rewrite its doc comment for an app author: what `point` is measured from, that the answer follows the model's mode and loaded widgets, that `passesTouches` must be the value the layer was given, and that it belongs in `overlayTakesTap`. Keep the two sentences about disabled boxes and the open editor. Add: "Performance: measures every pair of boxes on the page, once per tap."

- [ ] **Step 4: Run** the snippet build and the package tests. Expected: both pass.

- [ ] **Step 5: Update the prose.** Name `FormLayer.takesTap` in the `overlayTakesTap` paragraph of `StageReaderView`, and say in `ReaderView.md` that a hand-built reader passes it. In `0.0.0-swift.18.md`, add it under "Added" and delete the first paragraph of "Known gaps".

- [ ] **Step 6: Build the docs strictly.** Run: `bash platforms/apple/docs.sh --output "$(mktemp -d)"`. Expected: exit 0.

- [ ] **Step 7: Commit** the six files: `feat(apple): an app with its own reader can ask the form layer which taps it takes`.

---

### Task 2: Count the combo box's action on the simulator

**Files:**
- Create: `platforms/apple/EmbedPDFDemo/scripts/make-combo-action-fixture.py`
- Create: `platforms/apple/EmbedPDFDemo/Fixtures/combo_action.pdf` (its output, committed)
- Create: `platforms/apple/EmbedPDFDemo/EmbedPDFDemoUITests/ComboBoxActionTests.swift`
- Modify: `platforms/apple/EmbedPDFDemo/Project.swift` (resource), `platforms/apple/EmbedPDFDemo/EmbedPDFDemo/DocumentModel.swift`, `platforms/apple/EmbedPDFDemo/EmbedPDFDemo/DocumentView.swift`

**Interfaces:**
- Produces: launch argument `--combo-action`; a static text with the identifier `actionCount` whose label is the count in decimal, starting at `0`.

- [ ] **Step 1: Write the fixture script.** It reads `tooling/engine-conformance/fixtures/form_fields.pdf` and appends an incremental update: object 10 (the `country` combo box) again with `/A << /S /Named /N /FirstPage >>` added, a one-entry `xref` section, and a trailer with `/Size 19 /Root 1 0 R /Prev <the old startxref>`. A named action needs no JavaScript, and the form has one page, so nothing moves. Run it with `python3 -I` and commit the PDF.

- [ ] **Step 2: Add the demo hook.** With `--combo-action` the demo behaves as with `--form-fields` but opens `combo_action`, and `configure` also calls `.actions(.forCurrentTimeZone(openSequence: .off))`. For each session the model iterates `session.viewer.actions(for: session.document).events` and adds one to `actionCount` per `.executed`. Cancel that loop when the session changes. `DocumentView` shows the count only with the argument, with `allowsHitTesting(false)`, where it covers no field. Without the argument the demo installs no actions plugin, so the profiled run is unchanged.

- [ ] **Step 3: Write the tests.** `expectCount(n)` waits up to 10 s for `n`, waits one more second, and checks it is still `n`, so a late second action fails the test.

| Test | Does | Expects |
|---|---|---|
| `testTheCounterCounts` | taps `submit`, which has its own action | 1 |
| `testABoxWithNoActionCountsNothing` | taps `subscribe` | 0 |
| `testTappingTheBoxRunsTheActionOnce` | taps `country`, waits for `Germany`, checks the count, taps `Germany` | 1 before and after the choice, value `Germany` |
| `testHoldingTheBoxRunsTheActionOnce` | `country.press(forDuration: 1)` | menu open, 1 |
| `testSlidingToAnOptionRunsTheActionOnce` | presses `country` for 1 s and drags to where `Germany` was when a first opening showed it | value `Germany`, 2 (one per opening) |
| `testOpeningTwiceRunsTheActionTwice` | opens, dismisses with a tap at the screen's top edge, opens again | 1, then 2 |

- [ ] **Step 4: Run them.** The first two must pass; if they don't, the counter is wrong and the rest mean nothing. Record the other four results as they are. A failure there is a finding, not a reason to change the test.

- [ ] **Step 5: Commit.** If a combo test fails, wrap its failing assertion in `XCTExpectFailure("#74")`; Task 3 removes it. `test(apple): count what opening a combo box runs`.

---

### Task 3: Fix the dropdown, only if a count was wrong

Skip this task if all six tests pass on the simulator (Task 2) and on the phone (Task 4). Do Task 4 first: a fix made for the simulator alone may be a fix for nothing.

**Files:**
- Create: `platforms/apple/EmbedPDF/Sources/EmbedPDFUI/ChoiceMenuButton.swift` (iOS only)
- Modify: `platforms/apple/EmbedPDF/Sources/EmbedPDFUI/FormLayer.swift` (`dropdown(options:selected:)`)
- Test: `ComboBoxActionTests.swift`, `FormLayerTests.swift` in the demo's UI tests

**Interfaces:**
- Produces: `struct ChoiceMenuButton: UIViewRepresentable`, internal, with `options: [FormChoiceOption]`, `selected: [String]`, `onOpen: () -> Void`, `onSelect: (String) -> Void`.

- [ ] **Step 1: Remove the `XCTExpectFailure` calls** and see the tests fail on whichever of the simulator and the phone showed the fault.

- [ ] **Step 2: Replace the SwiftUI `Menu` on iOS.** `ChoiceMenuButton` wraps a clear `UIButton` with `showsMenuAsPrimaryAction = true`, a `UIMenu` with a checkmark state on each selected option, and `onOpen` on `.menuActionTriggered`, which UIKit sends when the menu is triggered, however the touch began. Size it to the box grown by `hitOutset`, so the tap area stays what `takesTap` reports. `onOpen` does what the `TapGesture` does today: clears the focus, then presses the item. macOS keeps `Menu` and its gesture. The cost is a UIKit view per combo box and a second implementation to maintain.

- [ ] **Step 3: Keep the accessibility contract:** `app.buttons["country"]` with the chosen label as its value. `testFillTheForm` already checks it.

- [ ] **Step 4: Cover the disabled box.** Add `--combo-disabled`, which sets the field read-only through `FormCapability` after opening, and `testADisabledBoxRunsTheActionOnceAndOpensNoMenu`: count 1, no `Germany` button after one second.

- [ ] **Step 5: Run** both UI test classes and the package's `FormLayerTests`. Expected: all pass. Repeat Task 4.

- [ ] **Step 6: Commit** with a line in `0.0.0-swift.18.md` under "Changed": `fix(apple): opening a combo box runs its action once`.

---

### Task 4: The same tests on an iPhone

Needs the maintainer: an unlocked iPhone with Developer Mode on, and an Apple development team. `Project.swift` sets no team, so pass it on the command line and don't commit it.

- [ ] **Step 1: Run on the phone.** `xcrun devicectl list devices` gives `$DEVICE`.

```bash
xcodebuild test -workspace EmbedPDFDemo.xcworkspace -scheme EmbedPDFDemo \
  -destination "platform=iOS,id=$DEVICE" -derivedDataPath .build/dd-device \
  -allowProvisioningUpdates DEVELOPMENT_TEAM="$TEAM" CODE_SIGN_STYLE=Automatic \
  CODE_SIGN_IDENTITY="Apple Development" \
  -only-testing:EmbedPDFDemoUITests/ComboBoxActionTests \
  -only-testing:EmbedPDFDemoUITests/FormLayerTests
```

Expected: the same results as on the simulator. If signing rejects `com.embedpdf.demo`, the identifier belongs to another team: use a local, uncommitted `bundleId`.

- [ ] **Step 2: Repeat by hand.** XCUITest sends synthetic touches, and a finger moves and rests differently, which is what decides whether `TapGesture` fires. Start the demo with `--combo-action` from the scheme and read the count after each: ten quick taps (dismissing each menu), five holds of about a second, five hold-and-slide choices. Expected: 20.

- [ ] **Step 3: Check the rest of #74 by hand** while the phone is out: a double tap on a checkbox doesn't zoom, and a tap just beside a small box checks it.

- [ ] **Step 4: Record** the iPhone model, the iOS version, the commit and the counts in the "Validation" section of `0.0.0-swift.18.md`, replacing "Nothing ran on a device". Commit: `docs(apple): the form layer was checked on an iPhone`.

- [ ] **Step 5: Draft the closing comment for #74** with the counts and the commits, and ask the maintainer before posting it or closing the issue.

## Order

Task 1 stands alone and can ship first. Then 2, 4, and 3 only if a count was wrong, followed by 4 again.
