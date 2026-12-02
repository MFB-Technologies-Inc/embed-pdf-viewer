# Native Form Layer: Web Parity Decisions, Docs Cleanup and Assertion Fixes Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
>
> **Before starting, read [`docs/conventions/agent-workflow.md`](../../conventions/agent-workflow.md).** It holds the rules every task here assumes: node tooling never runs on the host; Rust, Kotlin and .NET run in the dev container (amd64 for Android); Swift and Xcode run on the host; no `git stash`, explicit-path commits, no push, merge or PR without the maintainer's approval; no AI attribution. Agents without `superpowers:` skills follow its "Executing a plan" section.

**Goal:** Settle each difference between the native form layer and the web layer (match it or write it down), clear the docs and tidying left from #62, and fix three weak test assertions.

**Architecture:** Native-only work in `platforms/apple` and `platforms/android`. One behavior change (`maxLength` counting on iOS, and a surrogate-safe clamp on Android); everything else is docs, comments, access levels, file moves and tests. The engine is the source of truth for `yours`, `accent` and `placeholder` (`crates/plugins/form/src/read/fill_items.rs:159`, `crates/plugins/form/src/read/fill_items.rs:192-212`); the native chrome trusts it as the web's `widgetBoxStyleOf` does (`packages/framework/web/src/form-styles.ts:110-137`).

**Tech Stack:** SwiftUI, Swift Testing, XCUITest (demo app via Tuist); Kotlin, Jetpack Compose, JUnit 4 + Robolectric, Gradle `apiCheck`.

**Spec:** [#75](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/75) (all five items), [#78](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/78) (every item), [#77](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/77) (the "Assertions" paragraph only).

## Decisions (user, 2026-12-02)

The user decided every row on 2026-12-02. The tasks implement the decision in each row's Decision column.

### #75: differences from the web layer

| # | Item | Web | Native today | Decision | Cost of the decision | Cost of the option not taken | Task |
|---|---|---|---|---|---|---|---|
| 75.1 | Previous/Next skip every box but text | Stops at every box (`packages/framework/web/src/field-focus.ts:163-170`) | Non-text targets decline (`platforms/apple/EmbedPDF/Sources/EmbedPDFModels/FormLayerModel.swift:614-625`) | Document the difference (as recommended) | An app that walks a form with `focusNext` stops at fewer fields on native, and `focus(checkbox)` returns `false` | Match: every toggle, choice, button, signature and image box needs a focusable control and a focus ring on both platforms, and taking the cursor closes the keyboard with nothing shown | 4 |
| 75.2 | `select` on a focus target ignored | Tab/Next select a text box's text so typing replaces it (`crates/plugins/form/src/write/focus.rs:247-249`, `packages/framework/web/src/field-focus.ts:168`) | Ignored, cursor at end (`platforms/apple/EmbedPDF/Sources/EmbedPDFModels/FormLayerModel.swift:616-619`) | Document the difference (as recommended) | Next into a filled box then typing appends where the web replaces | Match: easy on Compose (`TextFieldValue` selection), but iOS 17 (`platforms/apple/EmbedPDF/Package.swift:15`) SwiftUI `TextField` has no selection API; needs iOS 18 `TextField(text:selection:)` behind `#available` or a UIKit bridge, so iOS 17 would still differ | 4 |
| 75.3 | `maxLength` counts graphemes on iOS | UTF-16 units (`<input maxlength>`, `packages/framework/react/src/form.tsx:404`) | iOS graphemes (`platforms/apple/EmbedPDF/Sources/EmbedPDFUI/FormLayer.swift:429`); Android UTF-16 but `take` can split a surrogate pair (`platforms/android/embedpdf/compose/src/main/kotlin/com/embedpdf/compose/FormLayer.kt:468-469`) | Match the web on both platforms: UTF-16, never splitting a scalar (as recommended) | A character outside the BMP (most emoji) costs two; a combining mark at the limit is cut off its base. Today iOS lets through more scalars than the engine keeps (`crates/plugins/form/src/engine.rs:630-642` counts scalars), so text is cut silently at commit; UTF-16 never exceeds the scalar count, so that stops | Document: keep the silent cut at commit on iOS | 3 |
| 75.4 | Unparseable accent falls through to `fields.border` | Any accent suppresses the border edge (`packages/framework/web/src/form-styles.ts:120-128`); an unreadable color gives no edge at all | Falls through to the border edge (`platforms/apple/EmbedPDF/Sources/EmbedPDFUI/FormFieldChrome.swift:52-57`); Kotlin tested, Swift not | Document the difference and add the Swift test (as recommended) | A group color the native parser can't read (`var(--signer-2)`, `crates/plugins/form/tests/ffi.rs:841`) shows the border color instead of the group's | Match: such a box shows no edge and no fill, so nothing tells the user to fill it in | 1, 4 |
| 75.5 | Tint not gated on `yours` | Not gated either (`packages/framework/web/src/form-styles.ts:120`) | Relies on the engine; Kotlin comment at `platforms/android/embedpdf/compose/src/main/kotlin/com/embedpdf/compose/FormFieldChrome.kt:66`, Swift none | Comment and tests only: the Swift comment, a chrome test and an engine-level test on both platforms (as recommended) | Two small test files | none | 1, 2 |

### Other decisions

| # | Item | Decision | Cost | Task |
|---|---|---|---|---|
| D1 | Kotlin has no named "all" set; `Feature.entries.toSet()` now includes `FORMS` | Yes: add public `PdfReaderModel.Feature.ALL` (SEARCH, SELECTION, TOOLS, LINKS), make it the default, as Swift's `.all` (`platforms/apple/EmbedPDF/Sources/EmbedPDFModels/PDFReaderModel.swift:50`) | New public API in `models.api`; apps that already wrote `entries.toSet()` keep getting `FORMS`. Alternative: no API, document that `entries` includes `FORMS` | 7 |
| D2 | `optionalCapability` duplicated (`platforms/android/embedpdf/models/src/main/kotlin/com/embedpdf/models/PdfReaderModel.kt:445-450`, `platforms/android/embedpdf/compose/src/main/kotlin/com/embedpdf/compose/PdfReader.kt:198-203`) | Keep both copies; no public API. Each KDoc names the other | The two can drift; a fix to one must be made to both | 6 |
| D3 | Swift `FormFieldChrome` is `package`, an access level the package uses nowhere else | Non-public through SPI: `@_spi(Testing) public` on the declarations, `@_spi(Testing) import EmbedPDFUI` in the tests. Never `@testable` (standing user rule for Swift tests). `Testing` is the SPI name the views plan introduces; this plan reuses it | SPI symbols ship in the module's interface: an app that writes `@_spi(Testing) import` can reach them, with no source-stability promise | 5 |
| D4 | `editorStaysUntilRevisionMoves` tests the committed-text box | Yes: rename to `committedTextStaysUntilRevisionMoves` on both platforms and fix its doc | The editor itself stays untested at that point | 5, 6 |

## Global Constraints

- Runs last: after the models plan (#70, #71, #73, model tests) and the views plan (#69, #74, view tests) have landed. Their edits move lines; every line number below is at `051d6da4c`. Find each site by the symbol named, not the number.
- Do not touch the scope of those plans or the perf plan (#76).
- Swift tests never use `@testable import`. A test that needs a non-public symbol reaches it through `@_spi(Testing) public` and `@_spi(Testing) import`. Existing `@testable` imports in files this plan does not otherwise need to rewrite stay as they are (replacing them is out of scope); `SearchHighlightOverlayTests.swift` is one, and Task 5 leaves its `@testable` in place.
- Swift builds and tests run on the Mac host. Kotlin, Rust and any node tooling run in the dev container; never node on the host.
- No TypeScript behavior changes under `packages/**`; read-only there.
- No AI attribution in commits: no `Co-Authored-By`, session URL or generated-by footer.
- Prose (doc comments, KDoc, README) has no em dashes. Every cited line number carries its file path. Comments follow `docs/conventions/comments.md`: present tense, no issue or plan references.
- Changesets: none apply. `platforms/apple` and `platforms/android` have no `package.json`, and `.agents/skills/embedpdf-changesets/SKILL.md` covers publishable npm packages only. Record that reason in the PR.
- Commit prefixes: `fix(apple):`, `fix(android):`, `test(apple):`, `test(android):`, `docs(apple):`, `docs(android):`, `refactor(apple):`, `refactor(android):`, `feat(android):`, `style(android):`.

## Running the tests

Swift, on the host. Pick a simulator id once: `xcrun simctl list devices available | grep iPhone`, then `export UDID=<id>`.

`SWIFT_TEST <id>` means:

```bash
cd platforms/apple/EmbedPDF && xcodebuild test -scheme EmbedPDF-Package \
  -destination "platform=iOS Simulator,id=$UDID" -only-testing:<id>
```

`<id>` is a target, a suite or a test, for example `EmbedPDFUITests/FormFieldChromeTests` or `EmbedPDFUITests/FormFieldChromeTests/notYoursDrawsNothing()`. Expected: `** TEST SUCCEEDED **`.

Demo UI tests, on the host:

```bash
cd platforms/apple/EmbedPDFDemo && tuist generate && xcodebuild test \
  -workspace EmbedPDFDemo.xcworkspace -scheme EmbedPDFDemo \
  -destination "platform=iOS Simulator,id=$UDID" -only-testing:<id>
```

Kotlin, in the dev container `embed-pdf` (use the job worktree path in place of `/workspaces/embed-pdf-viewer` if the container works from one). One-time setup, since the bindings are gitignored:

```bash
docker exec embed-pdf bash -lc 'cd /workspaces/embed-pdf-viewer && PROFILE=dev bash platforms/android/build-aar.sh'
```

`GRADLE_TEST <module> <filter>` means:

```bash
docker exec embed-pdf bash -lc 'cd /workspaces/embed-pdf-viewer/platforms/android/embedpdf && ./gradlew --console=plain :<module>:testDebugUnitTest --tests <filter>'
```

Before each Kotlin commit, the full run: `docker exec embed-pdf bash -lc 'cd /workspaces/embed-pdf-viewer && PROFILE=dev bash platforms/android/build-aar.sh test'`. Expected: `BUILD SUCCESSFUL`, `apiCheck` passes, exit 0.

## Review Focus

1. A box whose field turns read-only or locked mid-session: it must lose its tint and placeholder because the engine stops sending them, not because the chrome checks `yours`. Pinned by the engine-level tests in Task 1 and Task 2.
2. Pasted text longer than `maxLength` whose cut falls inside a surrogate pair or between a base and its combining mark: the clamp must keep whole scalars and the engine must store exactly what the editor showed. Pinned by the clamp tests in Task 3.
3. A tap on a form box with a tap-creating tool armed while `FORMS` and `TOOLS` are both on: the tool gets it, the field's value is unchanged. Pinned in Task 8 on both platforms.
4. The `Session.scope` change: a reader without `FORMS` that later opens a second document must not cancel a scope it never had or leak one. Pinned in Task 6.
5. The geometry split must move code verbatim: a reordered `uprightBounds` or `growth` would shift every tap area. Pinned by the existing `FormLayerTest` geometry tests in Task 9.

---

### Task 1: Swift chrome trusts the engine for `yours` (#75.4, #75.5, #77 `notYoursDrawsNothing`)

**Files:**
- Modify: `platforms/apple/EmbedPDF/Sources/EmbedPDFUI/FormFieldChrome.swift:51-57` (comment only)
- Modify: `platforms/apple/EmbedPDF/Tests/EmbedPDFUITests/FormFieldChromeTests.swift:72-80`
- Create: `platforms/apple/EmbedPDF/Tests/EmbedPDFTests/FormFillItemTests.swift`

**Interfaces:**
- Consumes: `FormFieldChrome.of(_:settings:boxHeight:viewScale:)`, `FormCapability.create(_:)`, `update(_:_:)`, `widgets(on:)`.
- Produces: nothing new in sources.

- [ ] **Step 1: Fix the tautology and add the chrome tests.** In `FormFieldChromeTests`, drop `#expect(c.placeholder == nil)` from `notYoursDrawsNothing` (it passed `placeholder: nil` in). Add:

```swift
/// The chrome draws what the engine sends, `yours` or not: the engine
/// sends no accent and no placeholder for a box that isn't the user's.
@Test func aBoxNotYoursShowsTheAccentAndPlaceholderTheEngineSends() {
  let c = FormFieldChrome.of(
    item(yours: false, accent: .init(color: "#ff0000", strength: 0.25, setting: nil), placeholder: "Name"),
    settings: s, boxHeight: 20, viewScale: 1)
  #expect(c.fill == Color(red: 1, green: 0, blue: 0).opacity(0.25))
  #expect(c.edge == Color(red: 1, green: 0, blue: 0))
  #expect(c.placeholder == "Name")
}

@Test func anUnparseableAccentGivesNoTintAndFallsThroughToTheBorderSetting() {
  let c = FormFieldChrome.of(
    item(yours: true, accent: .init(color: "not a color", strength: 0.25, setting: nil), lookJson: #"{"border":null}"#),
    settings: s, boxHeight: 20, viewScale: 1)
  #expect(c.fill == nil)
  #expect(c.edge == Color(red: 0, green: 0, blue: 1))
}
```

- [ ] **Step 2: Add the engine-level pin.** `FormFillItemTests.swift`: `extension BaseSuite { @Suite struct FormFillItemTests }` with an `opened()` copied from `platforms/apple/EmbedPDF/Tests/EmbedPDFTests/FormAssignmentTests.swift:16-24`, and one test `aBoxThatIsNotTheUsersCarriesNoTintOrPlaceholder`: create a text field with `assignment = .anyone` and `placeholder = "Your initials"`; read its item and assert `yours`, `accent != nil`, `placeholder == "Your initials"`; then `form.update(field.fieldRef, FormFieldPatch(readOnly: true))`, read again and assert `!yours`, `accent == nil`, `placeholder == nil`. Doc comment: Swift and Kotlin only, no .NET counterpart. If `readOnly` leaves `yours` true, stop and report: the engine rule is `crates/plugins/form/src/read/fill_items.rs:159`, and no engine change is in scope.

- [ ] **Step 3: Run.** `SWIFT_TEST EmbedPDFUITests/FormFieldChromeTests`, then `SWIFT_TEST EmbedPDFTests`. Expected: PASS (behavior already holds; these pin it).

- [ ] **Step 4: Comment the trust.** Above `let tint = item.accent.flatMap` in `FormFieldChrome.of`, add: `// Not gated on `yours`, as on the web: the engine leaves `accent` and` / `// `placeholder` nil on a box that isn't the user's.`

- [ ] **Step 5: Commit.** `git add` the three files; `test(apple): pin that the form chrome draws what the engine sends`.

### Task 2: Kotlin chrome trusts the engine for `yours` (#75.5, #77 `notYoursDrawsNothing`)

**Files:**
- Modify: `platforms/android/embedpdf/compose/src/main/kotlin/com/embedpdf/compose/FormFieldChrome.kt:66` (comment only)
- Modify: `platforms/android/embedpdf/compose/src/test/kotlin/com/embedpdf/compose/FormFieldChromeTest.kt:131-138`
- Create: `platforms/android/embedpdf/embedpdf/src/test/kotlin/com/embedpdf/FormFillItemTest.kt`

- [ ] **Step 1:** Same as Task 1 Step 1 in Kotlin: drop `assertNull(c.placeholder)` from `notYoursDrawsNothing`; add `aBoxNotYoursShowsTheAccentAndPlaceholderTheEngineSends` with `item(yours = false, accent = redAccent, placeholder = "Name")`, asserting `fill == red.copy(alpha = 0.25f)`, `edge == red`, `placeholder == "Name"`. (The unparseable-accent test already exists at `FormFieldChromeTest.kt:123`.)
- [ ] **Step 2:** `FormFillItemTest.kt`, using `viewerTest { }` and `started(...)` as `platforms/android/embedpdf/embedpdf/src/test/kotlin/com/embedpdf/FormAssignmentTest.kt:21-33` does: test `aBoxThatIsNotTheUsersCarriesNoTintOrPlaceholder`, the same steps and assertions as Task 1 Step 2 with `FormFieldPatch(readOnly = true)`.
- [ ] **Step 3:** Extend the comment at `FormFieldChrome.kt:66` to: `// Not gated on `yours`, as on the web: the engine leaves `accent` and `placeholder` null on a box that isn't the user's.`
- [ ] **Step 4: Run.** `GRADLE_TEST compose '*FormFieldChromeTest*'` and `GRADLE_TEST embedpdf '*FormFillItemTest*'`. Expected: PASS.
- [ ] **Step 5: Commit.** `test(android): pin that the form chrome draws what the engine sends`.

### Task 3: `maxLength` counts UTF-16 units on both platforms (#75.3)

**Files:**
- Modify: `platforms/apple/EmbedPDF/Sources/EmbedPDFUI/FormLayer.swift:428-430`
- Modify: `platforms/apple/EmbedPDF/Tests/EmbedPDFUITests/FormLayerTests.swift`
- Modify: `platforms/android/embedpdf/compose/src/main/kotlin/com/embedpdf/compose/FormLayer.kt:468-469`
- Modify: `platforms/android/embedpdf/compose/src/test/kotlin/com/embedpdf/compose/FormLayerTest.kt`

**Interfaces:**
- Produces: Swift `@_spi(Testing) public static func clamped(_ text: String, toUTF16 limit: UInt32?) -> String` on `FormLayer` (`package` until Task 5 introduces the SPI, then converted with the other helpers). Kotlin `internal fun clampedToMaxLength(text: String, limit: Int?): String` in `FormLayer.kt`.

- [ ] **Step 1: Failing tests.** Swift `@Test func maxLengthCountsUTF16UnitsAndKeepsWholeScalars()` and Kotlin `maxLengthCountsUtf16UnitsAndKeepsWholeScalars`, each asserting, with `"\u{1F600}"` / `"😀"` for the emoji:
  - `"a😀bc"` at 2 → `"a"`; at 3 → `"a😀"`; at 10 → unchanged
  - `"e\u{301}x"` (e, combining acute, x) at 1 → `"e"`
  - `"abc"` at 0 → `""`; any text at `nil`/`null` → unchanged
- [ ] **Step 2: Run, expect FAIL** (the helpers don't exist). `SWIFT_TEST EmbedPDFUITests/FormLayerTests`, `GRADLE_TEST compose '*FormLayerTest*'`.
- [ ] **Step 3: Implement.** Swift: walk `unicodeScalars`, keeping each while the running `utf16` count stays within `limit`; the editor's `set:` calls it in place of `typed.prefix`. Kotlin: `text.take(limit)`, then drop the last char if it `isHighSurrogate()`; `onValueChange` calls it in place of `take`. Doc both: "The first `limit` UTF-16 units of `text`, as the web's `maxlength` counts, without splitting a character."
- [ ] **Step 4: Run, expect PASS.** Same commands, then the full Kotlin run.
- [ ] **Step 5: Commit, one per platform.** `fix(apple): count a text field's maxLength in UTF-16 units, as the web does`; `fix(android): keep a text field's maxLength cut off a surrogate pair`.

### Task 4: READMEs, tap-area rationale, differences from the web (#75.1, #75.2, #75.3, #75.4, #75.5 docs; #78 tap area and `platforms/apple/README.md:726`)

**Files:**
- Modify: `platforms/apple/EmbedPDF/Sources/EmbedPDFUI/FormLayer.swift:195-198`
- Modify: `platforms/android/embedpdf/compose/src/main/kotlin/com/embedpdf/compose/FormLayer.kt:709-713`
- Modify: `platforms/apple/README.md:716-735` and a new subsection at the end of `## Form fields` (after `platforms/apple/README.md:766-767`)
- Modify: `platforms/android/README.md`, new subsection at the end of `## Form fields` (after `platforms/android/README.md:759-762`)

- [ ] **Step 1: Swift `minimumHitSize` doc.** Replace the three lines with:

```swift
  /// The smallest tap area a box gets, in view points: the 44-point minimum
  /// of Apple's Human Interface Guidelines, so a small box is as easy to hit
  /// as any other control.
```

- [ ] **Step 2: Kotlin `FORM_MINIMUM_HIT_SIZE` KDoc**, which repeats the same stale iOS claim:

```kotlin
/**
 * The smallest tap area a box gets, in dp: the 48 dp minimum of Android's
 * accessibility guidance, so a small box is as easy to hit as any other
 * control.
 */
```

- [ ] **Step 3: Apple README tap-area paragraph.** Replace its first two sentences (`platforms/apple/README.md:730-732`, "A box takes a tap ... under it.") with the following, and leave the rest of the paragraph's words as they are, rewrapped to 78 columns along with the line at `platforms/apple/README.md:726` ("tool mid-edit closes ... the target of the next") and its paragraph:

> A box takes a tap over at least 44 points each way, centred on it, the minimum Apple's Human Interface Guidelines give for a control. It never reaches more than halfway to its neighbour.

- [ ] **Step 4: Apple README subsection**, verbatim:

```markdown
### Where the layer differs from the web

Previous and Next stop only at text boxes. The web layer also stops at a
checkbox, a radio, a dropdown, a list, a button and a signature or image box.
Here each of those lends the form a cursor target that declines the cursor,
so `FormLayerModel.focus(_:)` on one returns `false` and
`focusNext(backward:)` passes over it. A box that took the cursor would close
the keyboard and show nothing where the cursor went. The cost: an app that
walks a form with `focusNext` stops at fewer fields here than on the web.

When Next moves into a text box, the form asks it to select its text
(`crates/plugins/form/src/write/focus.rs:247-249`). The layer doesn't. The
editor opens with its cursor at the end, so typing adds to the value where
the web's editor replaces it. SwiftUI's `TextField` has no selection to set
on iOS 17.

`maxLength` counts UTF-16 code units, as the web's `maxlength` does. A
character outside the Basic Multilingual Plane, which is most emoji, counts
as two. The engine counts Unicode scalars when it writes the value
(`crates/plugins/form/src/engine.rs:630-642`), and a text never has more
scalars than UTF-16 units, so the engine keeps all of what the editor took.

A tint whose color doesn't parse draws no fill, and the box takes the
`fields.border` edge it would have without a tint. On the web such a box
has no edge at all. The layer reads hex, `rgb()`, `rgba()` and the CSS named
colors, so a group color such as `var(--signer-2)` is one it can't read. We
keep the border edge so a box the user must fill in stays marked, at the
cost of showing the border color in place of the group's.

The layer draws whatever tint and placeholder the engine sends, without
checking `yours`, as the web does. The engine sends neither for a box that
isn't the user's (`crates/plugins/form/src/read/fill_items.rs:192-212`).
```

- [ ] **Step 5: Android README subsection**, the same text with these changes: `FormLayerModel.focus(item)` and `focusNext(backward)`; the second paragraph's last sentence becomes "Compose could select it; the layer keeps iOS's behavior so the two platforms agree."; the `maxLength` paragraph says "counts UTF-16 code units (`String.length`), as the web's `maxlength` does, and never cuts a character in two."
- [ ] **Step 6: Check.** `grep -n '—' platforms/apple/README.md platforms/android/README.md` shows no new hits; `awk 'length>78' ` over the edited ranges shows none of the new lines; `SWIFT_TEST EmbedPDFUITests/FormLayerTests` and `GRADLE_TEST compose '*FormLayerTest*'` still pass (doc-only source change).
- [ ] **Step 7: Commit, one per platform.** `docs(apple): form layer tap area and differences from the web`; `docs(android): form layer tap area and differences from the web`.

### Task 5: Swift tidy (#78 Swift items, D3, D4, #77 signature assertion)

**Files:**
- Modify: `platforms/apple/EmbedPDF/Sources/EmbedPDFModels/PDFReaderModel.swift:177-183, :193-199`
- Create: `platforms/apple/EmbedPDF/Sources/EmbedPDFUI/CSSColor.swift`
- Modify: `platforms/apple/EmbedPDF/Sources/EmbedPDFUI/SearchHighlightOverlay.swift:108-110, :134-233`
- Modify: `platforms/apple/EmbedPDF/Sources/EmbedPDFUI/FormFieldChrome.swift`, `platforms/apple/EmbedPDF/Sources/EmbedPDFUI/FormLayer.swift`
- Modify: `platforms/apple/EmbedPDF/Tests/EmbedPDFUITests/SearchHighlightOverlayTests.swift:262-284` (its existing `@testable import EmbedPDFUI` stays: other tests in that file use internals, and replacing it is out of scope), create `platforms/apple/EmbedPDF/Tests/EmbedPDFUITests/CSSColorTests.swift`
- Modify: `platforms/apple/EmbedPDF/Tests/EmbedPDFUITests/FormFieldChromeTests.swift`, `platforms/apple/EmbedPDF/Tests/EmbedPDFUITests/FormLayerTests.swift`
- Modify: `platforms/apple/EmbedPDF/Tests/EmbedPDFModelsTests/FormLayerModelTests.swift`, `platforms/apple/EmbedPDF/Tests/EmbedPDFModelsTests/PDFReaderModelTests.swift:192-201`

**Interfaces:**
- Produces: `@_spi(Testing) public struct CSSColor` (members `red`, `green`, `blue`, `opacity`, `color` and `init(_ rgb:)` also `@_spi(Testing) public`) and `extension CSSColor { @_spi(Testing) public nonisolated static func parse(_ text: String) -> CSSColor? }` in `CSSColor.swift`, taking the body of `SearchHighlightOverlay.cssColor` with `channel`, `hexColor`, `namedColors` and the `CSSColor` struct and its `init(_ rgb:)` moved verbatim.

- [ ] **Step 1: `#77` assertion first.** In `formsWithoutTheSignaturePluginStillOpen`, after `#expect(session.form != nil)`, assert the model has no signature plugin: `await #expect { _ = try await session.form?.finish() } throws: { ($0 as? PDFError)?.code == .unsupported }`. Run `SWIFT_TEST EmbedPDFModelsTests/PDFReaderModelTests`; expected PASS.
- [ ] **Step 2: Doc fixes.** Rewrite the `open(_ url:name:)` doc to:

```swift
  /// Opens the PDF at `url`, a file or a remote address, closing the
  /// document that was open once the text typed into its form fields is
  /// written, as ``open(_:name:password:)`` does. Ends as that call does; a
  /// download that fails ends in ``Phase/failed(_:)``.
```

Rewrap the `close()` doc to 78 columns, words unchanged.
- [ ] **Step 3: Shared color helper.** Move as the Interfaces block says; callers become `CSSColor.parse(...)` (`SearchHighlightOverlay.fill`, `FormLayer.body`'s `textColor`, `FormFieldChrome.css`). Move `cssColoursParse` and `unreadableCSSIsNil` into `CSSColorTests.swift` (`@_spi(Testing) import EmbedPDFUI`, no `@testable`) calling `CSSColor.parse`.
- [ ] **Step 4: Access (D3).** Every `package` in `EmbedPDFUI` becomes `@_spi(Testing) public`: `FormFieldChrome`, its stored members and `of(_:settings:boxHeight:viewScale:)`; `FormLayer.Placement`, its members and init; `minimumHitSize`, `hitOutsets(of:minimum:)`, `chrome(of:settings:placement:)`, `placement(of:on:info:)`; Task 3's `clamped`. Replace the "`package` so the UI tests reach it without `@testable`." line with "Public only through the `Testing` SPI, for the UI tests; not part of the module's API." `FormFieldChromeTests` and `FormLayerTests` change `import EmbedPDFUI` to `@_spi(Testing) import EmbedPDFUI`. `grep -rn '@testable' platforms/apple/EmbedPDF/Tests/EmbedPDFUITests/FormFieldChromeTests.swift platforms/apple/EmbedPDF/Tests/EmbedPDFUITests/FormLayerTests.swift platforms/apple/EmbedPDF/Tests/EmbedPDFUITests/CSSColorTests.swift` prints nothing.
- [ ] **Step 5: Rename (D4).** `editorStaysUntilRevisionMoves` becomes `committedTextStaysUntilRevisionMoves`; its doc: "a committed text stays drawn in its box, the editor closed, until the page image is drawn again, which a new `revision` says."
- [ ] **Step 6: Blank lines.** `awk 'p=="" && $0=="" {print FILENAME":"NR} {p=$0}' platforms/apple/EmbedPDF/Tests/EmbedPDFModelsTests/FormLayerModelTests.swift` lists each doubled blank line (three at `051d6da4c`); delete one of each pair.
- [ ] **Step 7: Run.** `SWIFT_TEST EmbedPDFUITests` and `SWIFT_TEST EmbedPDFModelsTests`, then `python3 scripts/check-api-coverage.py --platform swift`. Expected: PASS. If the checker counts `@_spi` declarations as public API, exclude them in its config rather than listing them as covered, and say so in the PR.
- [ ] **Step 8: Commit, split by concern:** `test(apple): assert a forms reader without the signature plugin has none`, `docs(apple): fix the reader's open and close docs`, `refactor(apple): share the CSS color parser and test the form chrome through SPI`, `test(apple): name the committed-text test for what it checks`.

### Task 6: Kotlin tidy (#78 Kotlin items, D2, D4, #77 signature assertion)

**Files:**
- Modify: `platforms/android/embedpdf/models/src/main/kotlin/com/embedpdf/models/PdfReaderModel.kt:153-155, :239-245, :395-401, :411-450`
- Modify: `platforms/android/embedpdf/compose/src/main/kotlin/com/embedpdf/compose/PdfReader.kt:193-197` (KDoc only)
- Modify: `platforms/android/embedpdf/models/src/test/kotlin/com/embedpdf/models/PdfReaderModelTest.kt`, `platforms/android/embedpdf/models/src/test/kotlin/com/embedpdf/models/FormLayerModelTest.kt`
- Modify: `platforms/android/embedpdf/compose/src/test/kotlin/com/embedpdf/compose/FormLayerTest.kt` (imports, rename)

**Interfaces:**
- Produces: no new API. `Session.scope` becomes `internal val scope: CoroutineScope?`, non-null only with `FORMS`.

- [ ] **Step 1: Failing tests.** In `PdfReaderModelTest`: `formsWithoutTheSignaturePluginStillOpen` also asserts `expectCode(PdfException.Code.UNSUPPORTED) { form.finish() }` and `expectCode(PdfException.Code.UNSUPPORTED) { session.viewer.signatures(session.document) }`; `noFormsFeatureMeansNoFormModel` asserts `assertNull(session.scope)`; `formsFeatureBuildsAFormLayerModel` asserts `assertNotNull(session.scope)`. Run `GRADLE_TEST models '*PdfReaderModelTest*'`; expected FAIL on the `scope` assertion only.
- [ ] **Step 2: Implement `scope`.** Allocate the `CoroutineScope` in `session()` only when `form != null`; `settle` cancels with `session.scope?.cancel()`. KDoc: "Where [form] observes and commits drafts, cancelled when the session goes away; `null` without [Feature.FORMS]."
- [ ] **Step 3: D2, keep both copies.** Add one KDoc sentence to each: on the `models` copy, "The `compose` module keeps its own copy in `PdfReader.kt`, since `internal` does not cross modules; change both together."; on the `compose` copy, "`PdfReaderModel.kt` in `models` keeps the same function privately; change both together." No code moves.
- [ ] **Step 4: Docs and tidying.** Rewrap the `close()` KDoc (`PdfReaderModel.kt:239-245`) to the 78 columns around it, words unchanged. Sort `FormLayerTest.kt`'s imports lexicographically with the `as` aliases last, as `FormLayer.kt:120-122` keeps them. Remove the doubled blank lines in `FormLayerModelTest.kt` (find them with the Task 5 Step 6 `awk`). Rename `editorStaysUntilRevisionMoves` to `committedTextStaysUntilRevisionMoves` with the Task 5 Step 5 doc in KDoc form.
- [ ] **Step 5: Run.** `GRADLE_TEST models '*'`, `GRADLE_TEST compose '*'`, then the full Kotlin run and `python3 scripts/check-api-coverage.py --platform kotlin` in the container. Expected: PASS; `apiCheck` passes with `models.api` unchanged (`Session.scope` is internal).
- [ ] **Step 6: Commit, split by concern:** `fix(android): allocate a session scope only for the form layer`, `docs(android): point each optionalCapability copy at the other`, `test(android): assert a forms reader without the signature plugin has none`, `style(android): import order, blank lines and the close() KDoc`, `test(android): name the committed-text test for what it checks`.

### Task 7: Kotlin `Feature.ALL` (D1)

**Files:**
- Modify: `platforms/android/embedpdf/models/src/main/kotlin/com/embedpdf/models/PdfReaderModel.kt:70-71, :92-111`
- Modify: `platforms/android/embedpdf/models/src/test/kotlin/com/embedpdf/models/PdfReaderModelTest.kt:165`
- Modify: `platforms/android/README.md:694-695`
- Modify: `platforms/android/embedpdf/models/api/models.api`

**Interfaces:**
- Produces: `PdfReaderModel.Feature.ALL: Set<Feature>` = `setOf(SEARCH, SELECTION, TOOLS, LINKS)`, in a `public companion object` of `Feature`, KDoc "Every feature but [FORMS]: the default, as Swift's `.all`."

- [ ] **Step 1: Failing test** `allIsEveryFeatureButFormsAndTheDefault`: `assertEquals(Feature.entries.toSet() - Feature.FORMS, Feature.ALL)` and `assertEquals(Feature.ALL, PdfReaderModel().features)`. `GRADLE_TEST models '*PdfReaderModelTest*'`, expected FAIL (no `ALL`).
- [ ] **Step 2: Implement**; the constructor default becomes `Feature.ALL`, its KDoc "[Feature.ALL] by default". `theSessionsFormTakesATap` uses `Feature.ALL + Feature.FORMS`.
- [ ] **Step 3: README.** Replace the opening sentence's code with `PdfReaderModel(features = PdfReaderModel.Feature.ALL + PdfReaderModel.Feature.FORMS)` and the next sentence with "`Feature.FORMS` is not in `Feature.ALL`, the default features."
- [ ] **Step 4: Run** the test, `:models:apiDump`, the full Kotlin run. Expected: PASS.
- [ ] **Step 5: Commit.** `feat(android): name the default reader features Feature.ALL`.

### Task 8: An armed tool's tap on a form box at the reader level (#77)

**Files:**
- Modify: `platforms/android/embedpdf/compose/src/test/kotlin/com/embedpdf/compose/PdfReaderTest.kt`
- Modify: `platforms/apple/EmbedPDFDemo/EmbedPDFDemo/DocumentView.swift:84-87`
- Modify: `platforms/apple/EmbedPDFDemo/EmbedPDFDemoUITests/FormLayerTests.swift`

**Interfaces:**
- Consumes: Task 7's `Feature.ALL`; the tool picker tags `toolPicker-<id>` (`platforms/apple/EmbedPDF/Sources/EmbedPDFUI/ToolPicker.swift:49`); the demo's `historyUndo` button.

- [ ] **Step 1: Kotlin test** `anArmedToolsTapOnAFormBoxMakesANoteAndLeavesTheValue`: `reader(PdfReaderModel(features = Feature.ALL + Feature.FORMS), tools = listOf(ToolId.POINTER, ToolId.NOTE))`, open `form_fields`, `ready`. Wait for the `"subscribe"` node; take `boundsInRoot.center` of it. With `engine { }` (`platforms/android/embedpdf/compose/src/test/kotlin/com/embedpdf/compose/ComposeTestSupport.kt:38`) read `subscribe`'s value and the count of `AnnotationSubtype.TEXT` annotations (after `refresh()`). Click `toolPicker-note`; `pumpUntil { session.reader.forwardsDrags.value }`. Tap the root at the center, then `pumpUntil` the note count rises; if Robolectric drops the first tap, as `StageReaderTest.kt:177-179` reports for ink, tap again inside the loop. Assert the value is unchanged and `session.form?.error?.value` is null.
- [ ] **Step 2: Run.** `GRADLE_TEST compose '*PdfReaderTest*'`. Expected: PASS. If it fails because the tap reaches the form box, that is a real bug for the views plan's owner: stop and report.
- [ ] **Step 3: Swift demo.** Under `--form-fields` only, the demo's `ToolPicker` offers `[.pointer, .ink, .note]`, the note labelled `Label("Note", systemImage: "note.text")`; other runs keep `[.pointer, .ink]` so the Nutrient comparison app stays identical.
- [ ] **Step 4: Swift UI test** `testAnArmedNoteToolsTapOnABoxMakesANote`: `launched()`, wait for `app.switches["subscribe"]`, read its value; `historyUndo` exists and is disabled; tap `app.buttons["toolPicker-note"]`; tap `subscribe.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5))`; `waitUntil("the note lands") { undo.isEnabled }`; assert the switch's value is unchanged and `app.staticTexts["formError"]` doesn't exist.
- [ ] **Step 5: Run** the demo command with `-only-testing:EmbedPDFDemoUITests/FormLayerTests`. Expected: all `FormLayerTests` PASS.
- [ ] **Step 6: Commit, one per platform.** `test(android): an armed tool's tap on a form box makes a note`; `test(apple): an armed tool's tap on a form box makes a note`.

### Task 9 (last): Move `FormLayer.kt`'s geometry into its own file (#78)

This task conflicts with the views plan, which edits `FormLayer.kt`. Run it after every other task and after the views plan has merged, rebased on that merge.

**Files:**
- Create: `platforms/android/embedpdf/compose/src/main/kotlin/com/embedpdf/compose/FormBoxGeometry.kt`
- Modify: `platforms/android/embedpdf/compose/src/main/kotlin/com/embedpdf/compose/FormLayer.kt:675-767`

**Interfaces:**
- Produces: the same `internal` names, unchanged: `FormBoxPlacement`, `FORM_MINIMUM_HIT_SIZE`, `formHitOutsets`, `formBoxChrome`, `formBoxPlacement`.

- [ ] **Step 1:** Move those five declarations, with their KDoc, verbatim into `FormBoxGeometry.kt` with a file KDoc "Where each form box sits in the layer and how far its tap area reaches: pure geometry, no Compose state." Move the imports only they use (`kotlin.math.*` trig, `LocalRect`, `PageRect`, `geometry`, `localRect` callers); drop the ones `FormLayer.kt` no longer needs.
- [ ] **Step 2: Run.** `GRADLE_TEST compose '*FormLayerTest*'`, `GRADLE_TEST compose '*FormFieldChromeTest*'`, then the full Kotlin run. Expected: PASS, `apiCheck` unchanged, `git diff --stat` shows only the two files.
- [ ] **Step 3: Commit.** `refactor(android): move the form layer's geometry into its own file`.
