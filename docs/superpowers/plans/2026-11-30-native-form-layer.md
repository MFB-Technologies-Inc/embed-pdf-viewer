# Native form-field layer Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A layer over each page in the Swift and Compose readers that shows which fields are the user's to fill and takes their input, closing [issue #62](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/62).

**Architecture:** The page image already paints every field. `PageImageView` (Swift `PageImageView.swift:74-77`, Kotlin `PageImageView.kt:82-86`) renders with `includeFormFields` left at `whenPermitted`, which sets the fork's `EPDF_RENDER_WIDGETS` flag (`crates/pdfium/src/page.rs:9-49`). After a write the engine redraws the widget's `/AP`, and the render plugin publishes `invalidated(pages, scope: fields)` (`crates/plugins/render/src/invalidation.rs:88-99`), which bumps the reader's page revision and re-renders. So the native layer adds interaction and the viewer chrome (tint, edge, placeholder) only. It does not port the TS layer's per-widget pictures (`renderAppearances`, `getWidgetPainting`) or its text drafts (`draftText`); none of those exist in Swift or Kotlin. A per-document model (in `EmbedPDFModels` / `models`) owns the widget lists and every write; the view draws boxes and routes gestures to it.

**Tech Stack:** SwiftUI + Observation, Swift Testing (`EmbedPDFModelsTests`, `EmbedPDFUITests`); Jetpack Compose, JUnit4 + Robolectric + compose-ui-test (`models`, `compose`).

**Spec:** [issue #62](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/62). Behaviour reference: `packages/framework/react/src/form.tsx:843-907` (`FormLayer`), `packages/framework/web/src/form-field.ts`, `packages/framework/web/src/form-styles.ts:91-121`, `packages/plugin/form/src/read/fill-items.ts`.

## Global Constraints

- No TypeScript changes (`packages/**`). This is native-only work on `research/multi-platform-rust-core-impl-plugins`.
- .NET is out of scope. No engine or plugin crate changes.
- Swift and Kotlin get the same model surface. Names below are Swift; Kotlin uses the same names in Kotlin case (`FormLayerModel`, `items(page)`, `press(item)`), `StateFlow` for observed state, and `suspend` for async.
- The widget list is `FormCapability.widgets(on:)` (Swift `Form.swift:318`) / `widgets(page)` (Kotlin `Form.kt:319`). There is no `listWidgets` natively.
- `activate(_:)` runs the widget's action only. It does not toggle a checkbox, whatever the doc comment at `Form.swift:474` says (`crates/plugins/form/src/write/activation.rs:79-110`). A toggle press is `setValue` then `activate`, in that order, as `pressToggle` does (`form-field.ts:580-605`).
- Draw chrome only on `item.yours`. The engine already nulls `accent` and `placeholder` on any box that isn't (`fill-items.ts:351-355`). `item.disabled` boxes are drawn and take no value input.
- Tint: fill = `accent.color` at opacity `accent.strength`, edge = `accent.color`, 1pt inset (`fieldTintOf`, `form-field.ts:139-147`).
- Required edge: `settings.fields.required` replaces the edge when `yours && required && empty` and the setting is non-nil (`requiredEdgeOf`, `form-field.ts:82-88`).
- Default edge: `settings.fields.border` at 1pt on a `yours` box with no accent and no border of its own (`lookJson` `border` is `null`) (`form-styles.ts:91-121`).
- Placeholder: colour `settings.fields.placeholder`, font size from `lookJson` `fontSize` (12pt when absent) capped at 0.7 of the box height, scaled by the view scale, aligned by `placeholderAlign` (`form-field.ts:467-488`).
- Colours are CSS strings. Reuse the internal `cssColor` parsers (Swift `SearchHighlightOverlay.swift:137`, Kotlin `SearchHighlightOverlay.kt:183`).
- Page-to-view mapping uses `StageVisiblePage.localRect(_:info:)` (Swift `StageVisiblePage+Viewport.swift:42`, Kotlin `StageVisiblePageViewport.kt:53`) on `item.bounds`, which is already the turned box.
- `FormLayerMode`: `.fill` takes input, `.show` draws chrome with no input, `.design` draws nothing (`packages/plugin/form/src/host-contract.ts:66-77`).
- New strings: Swift literal `LocalizedStringKey` / `String(localized:)`; Kotlin `res/values/strings.xml` with the `embedpdf_` prefix. Engine-provided `label`, `hint`, `placeholder` are already localized.
- Kotlin `compose` and `models` use `explicitApi()`; run `./gradlew :compose:apiDump :models:apiDump` after public API changes. Update `platforms/apple/swift-api-coverage.json` and `platforms/android/kotlin-api-coverage.json` if their checkers flag the new API.
- Commit prefixes: `feat(apple):`, `feat(android):`, `test(apple):`, `test(android):`, `docs(apple):`, `docs(android):`. No attribution trailers.
- Node tooling never runs on the host. Kotlin JVM tests run in the dev container (`bash platforms/android/build-aar.sh test`, `PROFILE=dev`). Swift tests and the Android emulator run on the host.

## Review Focus

1. A tap on a field while a tool is armed (the armed signature mark, a stamp, an annotation tool). The tap must reach the interaction plugin so `crates/plugins/signature/src/tools/armed_mark.rs` drops the mark into the field. The layer stops hit-testing whenever the reader forwards drags (`reader.forwardsDrags`). Test in Task 3 / Task 7.
2. A text field edited and committed, then the old value still showing in the page image until the re-render lands. The editor stays visible over the box until the page's render revision moves past the one it committed under. Test in Task 3 / Task 7.
3. A page scrolled out and back, or zoomed, while a text field has focus. The draft text must survive or commit, never vanish silently. The model commits a pending draft when the page's layer disappears. Test in Task 1 / Task 5.
4. A `.rejected` `setValue` (validation, a field locked by a signature). The box keeps the old value and the model publishes the rejection for the app. Test in Task 1 / Task 5.
5. A turned page (90/270) or a widget with `rotation` 90. The box lands on the painted field. Covered by the geometry tests in Task 2 / Task 6.

---

## Prerequisite (each platform, not committed)

The generated bindings are gitignored and stale: `FormFillItem` lacks `yours`, `accent`, `placeholder`, `frame`, `rotation`, and `FormFillControl` lacks `.image`. Before Task 1, run `bash platforms/apple/build-xcframework.sh` (Swift) and `bash platforms/android/build-aar.sh` in the dev container (Kotlin), then confirm `grep -c yours` on `platforms/apple/EmbedPDF/Sources/EmbedPDFBindings/epdf_plugin_form.swift` and `platforms/android/embedpdf/bindings/src/main/kotlin/uniffi/epdf_plugin_form/epdf_plugin_form.kt` is non-zero. The xcframework script also refreshes the Swift test `Fixtures/` dirs, which are currently missing `action_buttons_form.pdf`.

---

## Swift

### Task 1: `FormLayerModel`

**Files:**
- Create: `platforms/apple/EmbedPDF/Sources/EmbedPDFModels/FormLayerModel.swift`
- Test: `platforms/apple/EmbedPDF/Tests/EmbedPDFModelsTests/FormLayerModelTests.swift`

**Interfaces:**
- Consumes: `FormCapability` (`Form.swift`), `SignatureCapability?` (`Signature.swift`).
- Produces:
  - `@MainActor @Observable public final class FormLayerModel`
  - `public init(form: FormCapability, signature: SignatureCapability?)`
  - `public private(set) var mode: FormLayerMode`
  - `public private(set) var settings: FormFieldSettings`
  - `public private(set) var focusedWidget: AnnotationRef?`
  - `public private(set) var lastRejection: FormSetValueResult?`
  - `public func items(on page: PageRef) -> [FormFillItem]` (cached; empty until loaded)
  - `public func load(_ page: PageRef) async` (calls `ensureLoaded` then `widgets(on:)`)
  - `public func unload(_ page: PageRef)`
  - `public func press(_ item: FormFillItem) async` (toggle: `setValue` then `activate`; button: `activate`; signature or image: `signature?.setTarget(item.fieldRef)`)
  - `public func commitText(_ text: String, for item: FormFillItem) async` (`.value(value: text.isEmpty ? nil : text)`)
  - `public func select(_ values: [String], for item: FormFillItem) async` (combo: `.value(value: values.first)`; list: `.selectedValues(values:)`)
  - `public func focus(_ item: FormFillItem) async`, `public func focusNext(backward: Bool) async`
  - `public func start() async` (subscribes to `form.events`; reloads loaded pages on `valueChanged`, `fieldCreated`, `fieldUpdated`, `fieldDeleted`, `resynced`, `groupsChanged`; sets `focusedWidget` on `focusChanged`; re-reads `mode` and `settings`)

- [ ] **Step 1: Write the failing tests**

All open `form_fields.pdf` with `ViewerConfig(interaction: true, form: FormConfig(validation: .none))`, then `form.refresh()`.

```swift
@Test func loadsOneItemPerWidgetOnPageZero() async throws {
  let model = try await openFormFields()
  await model.load(page0)
  let names = model.items(on: page0).map(\.label)
  #expect(names.contains("billing.name") && names.contains("subscribe") && names.contains("colour"))
}

@Test func pressingACheckboxTogglesItOnceEachTime() async throws {
  let (model, form) = try await openFormFieldsWithForm()
  await model.load(page0)
  let box = try #require(model.items(on: page0).first { $0.label == "subscribe" })
  await model.press(box)
  #expect(try await form.value(of: box.fieldRef) == .checked(checked: true))
  await model.press(try #require(model.items(on: page0).first { $0.label == "subscribe" }))
  #expect(try await form.value(of: box.fieldRef) == .checked(checked: false))
}

@Test func pressingARadioSelectsItsExportValue() async throws  // colour → "Blue"
@Test func commitTextWritesAndEmptyClears() async throws        // billing.name "ACME" then "" → nil
@Test func selectWritesComboAndList() async throws              // country ["DE"]; languages two values
@Test func showModeIgnoresPress() async throws                  // updateSettings to layer mode show; press subscribe; value unchanged
@Test func rejectedWritePublishesLastRejection() async throws   // Review Focus 4: a value over billing.name's MaxLen 40 under FormConfig(validation: .strict); lastRejection?.status == .rejected
@Test func itemsRefreshAfterAnExternalSetValue() async throws   // form.setValue directly; after start(), items(on:) shows empty == false
```

Check the exact label strings against `widgets(on:)` output before fixing them in the asserts; if `label` is the alternate name, match on `fieldRef` from `form.fields()` instead.

- [ ] **Step 2: Run to verify they fail**

Run: `cd platforms/apple/EmbedPDF && EMBEDPDF_LOCAL_ENGINE=1 xcodebuild test -scheme EmbedPDF-Package -destination 'platform=iOS Simulator,id=<UDID>' -only-testing:EmbedPDFModelsTests/FormLayerModelTests`
Expected: FAIL, `FormLayerModel` not found.

- [ ] **Step 3: Implement `FormLayerModel`** with the interface above. Ignore `.cancelled` `PDFError`s the way `SearchModel` does. A disabled toggle skips `setValue` and still calls `activate` (`pressToggle`). In `.show` and `.design`, every write method returns without calling the capability.

- [ ] **Step 4: Run to verify they pass** (same command). Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add platforms/apple/EmbedPDF/Sources/EmbedPDFModels/FormLayerModel.swift platforms/apple/EmbedPDF/Tests/EmbedPDFModelsTests/FormLayerModelTests.swift
git commit -m "feat(apple): FormLayerModel, the form layer's widget lists and writes"
```

### Task 2: Box chrome and geometry

**Files:**
- Create: `platforms/apple/EmbedPDF/Sources/EmbedPDFUI/FormFieldChrome.swift`
- Test: `platforms/apple/EmbedPDF/Tests/EmbedPDFUITests/FormFieldChromeTests.swift`

**Interfaces:**
- Produces (internal, `nonisolated`):
  - `struct FormFieldChrome: Equatable { var fill: Color?; var edge: Color?; var edgeWidth: CGFloat; var placeholder: String?; var placeholderSize: CGFloat; var placeholderAlign: FormPlaceholderAlign }`
  - `static func of(_ item: FormFillItem, settings: FormFieldSettings, boxHeight: CGFloat, viewScale: CGFloat) -> FormFieldChrome`

- [ ] **Step 1: Write the failing tests**

Build `FormFillItem` values by hand.

```swift
@Test func accentGivesFillAtStrengthAndEdgeInColor() {
  let c = FormFieldChrome.of(item(yours: true, accent: .init(color: "#ff0000", strength: 0.25, setting: nil)), settings: s, boxHeight: 20, viewScale: 1)
  #expect(c.fill == Color(red: 1, green: 0, blue: 0).opacity(0.25))
  #expect(c.edge == Color(red: 1, green: 0, blue: 0))
}
@Test func requiredEmptyYoursTakesRequiredEdge()   // settings.fields.required "#d00" overrides the accent edge
@Test func requiredButFilledKeepsTintEdge()        // empty: false
@Test func notYoursDrawsNothing()                  // fill, edge, placeholder all nil
@Test func defaultEdgeWhenNoAccentAndNoOwnBorder() // lookJson {"border":null} → edge = settings.fields.border
@Test func placeholderSizeCapsAtSeventyPercent()   // fontSize 24, boxHeight 20 → 14
@Test func placeholderSizeFallsBackTo12AndScales() // no fontSize, boxHeight 100, viewScale 2 → 24
@Test(arguments: [0, 90, 180, 270]) func boxLandsOnBoundsOnATurnedPage(turn: Int)  // Review Focus 5: visiblePage.localRect(item.bounds, info:) matches the turned rect, as StageVisiblePageGeometryTests does
```

- [ ] **Step 2: Run to verify they fail** (`-only-testing:EmbedPDFUITests/FormFieldChromeTests`). Expected: FAIL.
- [ ] **Step 3: Implement `FormFieldChrome.of`.** Decode only `border` and `fontSize` from `lookJson` with `JSONDecoder` into a private struct; a decode failure means "no look".
- [ ] **Step 4: Run to verify they pass.** Expected: PASS.
- [ ] **Step 5: Commit** `feat(apple): form field chrome, the tint, edge and placeholder rules`

### Task 3: `FormLayer` view

**Files:**
- Create: `platforms/apple/EmbedPDF/Sources/EmbedPDFUI/FormLayer.swift`
- Test: `platforms/apple/EmbedPDF/Tests/EmbedPDFUITests/FormLayerTests.swift`

**Interfaces:**
- Consumes: Task 1 `FormLayerModel`, Task 2 `FormFieldChrome`.
- Produces: `public struct FormLayer: View` with `public init(model: FormLayerModel, visiblePage: StageVisiblePage, info: PageInfo, revision: UInt64, passesTouches: Bool)`.

Behaviour per `item.control`:
- `.text`: chrome at rest. A tap focuses (`model.focus`) and shows a `TextField` (`SecureField` when `password`, `TextField(axis: .vertical)` when `multiline`) framed to the box, opaque white, font size as the placeholder's. `maxLength` (and `comb`, which always has one) clamps input. Return on single-line, or losing focus, calls `commitText`. Keyboard toolbar: "Previous" / "Next" call `focusNext(backward:)`; "Done" commits and clears focus. Review Focus 2: after commit the editor stays drawn, read-only, until `revision` changes.
- `.toggle`: tap calls `press`. Accessibility trait `.isToggle`, value from `checked`.
- `.choice` without `list`: a `Menu` of `options` over the box; selection calls `select([value])`.
- `.choice` with `list`: a tap opens a popover listing `options`, multi-select when `multi`; "Done" calls `select`.
- `.button`: tap calls `press`.
- `.signature`, `.image`: tap calls `press` (the model sets the signature target; the app answers `SignatureEvent.targetChanged`).
- `item.disabled`: no editor, menu or popover. A tap calls `press` (the model skips the write and runs the action).
- `model.mode == .show`: chrome only, `.allowsHitTesting(false)`. `.design`: `EmptyView`.
- `passesTouches == true`: `.allowsHitTesting(false)` on the whole layer (Review Focus 1).
- `.task(id: visiblePage.page) { await model.load(page) }`; `.onDisappear` commits a focused editor's text and calls `unload` (Review Focus 3).
- Each box: `.accessibilityLabel(item.label)`, `.accessibilityHint(item.hint ?? "")`.

- [ ] **Step 1: Write the failing tests.** Pixel tests with `ImageRenderer`, copying the harness in `SearchHighlightOverlayTests.swift:46-128` (`renderer`, `settledImage`, `bitmap`, `pixel`).

```swift
@Test func drawsTintInsideAYoursBox()        // updateSettings tint 1, tintColor "#00ff00"; the pixel at billing.name's centre is green
@Test func drawsNothingInDesignMode()        // every sampled pixel is clear
@Test func editorStaysUntilRevisionMoves()   // Review Focus 2: render with revision 1 and a committed draft, expect ink at the box; same draft, revision 2, expect no editor ink
```

- [ ] **Step 2: Run to verify they fail** (`-only-testing:EmbedPDFUITests/FormLayerTests`). Expected: FAIL.
- [ ] **Step 3: Implement `FormLayer`.** Lay boxes out in a `ZStack(alignment: .topLeading)` with `.frame` and `.offset` from `visiblePage.localRect(item.bounds, info: info)`, as `TextSelectionOverlay` does. Draw chrome with `Canvas` under the controls.
- [ ] **Step 4: Run to verify they pass.** Expected: PASS.
- [ ] **Step 5: Commit** `feat(apple): FormLayer, a box per widget that takes the user's input`

### Task 4: Mount in `PDFReaderView`, demo check, docs

**Files:**
- Modify: `platforms/apple/EmbedPDF/Sources/EmbedPDFModels/PDFReaderModel.swift:30-61` (new `Features.forms = Features(rawValue: 1 << 4)`; the builder adds `form(FormConfig())` and, when available, signature; `Session.form: FormLayerModel?`)
- Modify: `platforms/apple/EmbedPDF/Sources/EmbedPDFUI/PDFReaderView.swift:121-141` (`ReaderPageOverlay` mounts `FormLayer` after `TextSelectionOverlay`, before the app's overlay, with `passesTouches: session.reader.forwardsDrags`, `revision: session.reader.renderRevision(for:)`)
- Modify: `platforms/apple/EmbedPDFDemo` (open `form_fields.pdf` with `.forms`; add `EmbedPDFDemoUITests/FormLayerTests.swift`)
- Modify: `platforms/apple/README.md` (a "Form fields" section), `platforms/apple/swift-api-coverage.json` if flagged
- Test: `platforms/apple/EmbedPDF/Tests/EmbedPDFModelsTests/PDFReaderModelTests.swift`

- [ ] **Step 1: Write the failing tests**

```swift
@Test func formsFeatureBuildsAFormLayerModel()     // PDFReaderModel(features: [.forms]) opening form_fields.pdf → session.form != nil
@Test func noFormsFeatureMeansNoFormModel()        // default features → session.form == nil
```

Demo XCUITest (`EmbedPDFDemoUITests/FormLayerTests.swift`): tap "subscribe", expect its accessibility value to flip; tap "billing.name", type "ACME", tap "Done", expect the field's value "ACME".

- [ ] **Step 2: Run to verify the unit tests fail.** Expected: FAIL.
- [ ] **Step 3: Implement** the feature flag, session member and mount.
- [ ] **Step 4: Run** the package tests (all targets) and `python3 platforms/apple/check-swift-api-coverage.py`. Expected: PASS. Run the demo UI test on the simulator (`tuist generate` in `platforms/apple/EmbedPDFDemo`, then the `EmbedPDFDemoUITests` scheme). Expected: PASS. CI doesn't run it; record the result in the PR.
- [ ] **Step 5: Commit** `feat(apple): the form layer in PDFReaderView behind Features.forms`

---

## Kotlin

Tasks 5 to 8 mirror Tasks 1 to 4. Each lists only what differs.

### Task 5: `FormLayerModel` (Kotlin)

**Files:**
- Create: `platforms/android/embedpdf/models/src/main/kotlin/com/embedpdf/models/FormLayerModel.kt`
- Test: `platforms/android/embedpdf/models/src/test/kotlin/com/embedpdf/models/FormLayerModelTest.kt`

**Interfaces:**
- Produces: `public class FormLayerModel(form: FormCapability, signature: SignatureCapability?, scope: CoroutineScope)` with `mode: StateFlow<FormLayerMode>`, `settings: StateFlow<FormFieldSettings>`, `focusedWidget: StateFlow<AnnotationRef?>`, `lastRejection: StateFlow<FormSetValueResult?>`, `items(page: PageRef): StateFlow<List<FormFillItem>>`, and `suspend fun load / unload / press / commitText / select / focus / focusNext`. `start()` collects `form.observeEvents()` in `scope`.

- [ ] **Step 1: Write the failing tests:** the eight cases from Task 1, as JUnit4 + Robolectric (`@RunWith(EmbedPdfTestRunner::class)`, `@Config(sdk = [35])`), opening `form_fields.pdf` from `tooling/engine-conformance/fixtures` (already a JVM fixture dir, `compose/build.gradle.kts:103-115`; add it to `models/build.gradle.kts` if missing).
- [ ] **Step 2: Run to verify they fail.** Run in the dev container: `cd platforms/android/embedpdf && ./gradlew :models:testDebugUnitTest --tests '*FormLayerModelTest*'`. Expected: FAIL.
- [ ] **Step 3: Implement.** Swallow `PdfException.Code.OPERATION_CANCELLED` as `TextSelectionOverlay.kt:151-162` does.
- [ ] **Step 4: Run to verify they pass.** Then `./gradlew :models:apiDump` and commit the dump.
- [ ] **Step 5: Commit** `feat(android): FormLayerModel, the form layer's widget lists and writes`

### Task 6: Box chrome and geometry (Kotlin)

**Files:**
- Create: `platforms/android/embedpdf/compose/src/main/kotlin/com/embedpdf/compose/FormFieldChrome.kt`
- Test: `platforms/android/embedpdf/compose/src/test/kotlin/com/embedpdf/compose/FormFieldChromeTest.kt`

**Interfaces:** `internal data class FormFieldChrome(fill: Color?, edge: Color?, edgeWidth: Float, placeholder: String?, placeholderSize: Float, placeholderAlign: FormPlaceholderAlign)` and `internal fun formFieldChromeOf(item: FormFillItem, settings: FormFieldSettings, boxHeight: Float, viewScale: Float): FormFieldChrome`. Box placement uses `localRect(rect, size, geometry)` (`TextSelectionOverlay.kt:302`).

- [ ] **Step 1: Write the failing tests:** the eight cases from Task 2. Decode `lookJson` with `org.json.JSONObject`.
- [ ] **Step 2 to 4:** `./gradlew :compose:testDebugUnitTest --tests '*FormFieldChromeTest*'`, FAIL then PASS.
- [ ] **Step 5: Commit** `feat(android): form field chrome, the tint, edge and placeholder rules`

### Task 7: `FormLayer` composable

**Files:**
- Create: `platforms/android/embedpdf/compose/src/main/kotlin/com/embedpdf/compose/FormLayer.kt`
- Modify: `platforms/android/embedpdf/compose/src/main/res/values/strings.xml` (`embedpdf_form_next`, `embedpdf_form_previous`, `embedpdf_form_done`)
- Test: `platforms/android/embedpdf/compose/src/test/kotlin/com/embedpdf/compose/FormLayerTest.kt`

**Interfaces:** `@Composable public fun FormLayer(model: FormLayerModel, visiblePage: StageVisiblePage, info: PageInfo, revision: Long, passesTouches: Boolean, modifier: Modifier = Modifier)`.

Controls: `BasicTextField` (with `PasswordVisualTransformation` when `password`, `singleLine = !multiline`, `ImeAction.Next` calling `focusNext`), `DropdownMenu` for a combo, a `Dialog` with checkable rows for a list. `passesTouches` means no `pointerInput` and no clickable modifiers at all. Semantics: `contentDescription = item.label`, `Role.Checkbox` / `Role.RadioButton` with `toggleableState` for toggles.

- [ ] **Step 1: Write the failing tests.** Robolectric + `createAndroidComposeRule<ComponentActivity>()` + `@GraphicsMode(NATIVE)`, helpers from `ComposeTestSupport.kt`. Compose test can drive input, so these go further than Task 3:

```kotlin
@Test fun tappingACheckboxChecksIt()            // onNodeWithContentDescription("subscribe").performClick(); value is Checked(true)
@Test fun typingAndImeDoneCommitsText()         // performClick, performTextInput("ACME"), performImeAction(); value is Value("ACME")
@Test fun passesTouchesLeavesTapsToTheStage()   // Review Focus 1: passesTouches = true; performClick on the box; value unchanged
@Test fun leavingThePageCommitsTheDraft()       // Review Focus 3: type, then remove the composable; value is Value(typed text)
@Test fun drawsTintInsideAYoursBox()            // pixel sample, as SearchHighlightOverlayTest
@Test fun editorStaysUntilRevisionMoves()       // Review Focus 2
```

- [ ] **Step 2 to 4:** `./gradlew :compose:testDebugUnitTest --tests '*FormLayerTest*'`, FAIL then PASS. Then `./gradlew :compose:apiDump`.
- [ ] **Step 5: Commit** `feat(android): FormLayer, a box per widget that takes the user's input`

### Task 8: Mount in `PdfReader`, device check, docs

**Files:**
- Modify: `platforms/android/embedpdf/models/src/main/kotlin/com/embedpdf/models/PdfReaderModel.kt:80-92` (`Feature.FORMS`; `builder()` at `:171-179` adds `form(FormConfig())`; `Session.form: FormLayerModel?`, built through `optionalCapability` as `readerExtras` does, `PdfReader.kt:175-194`)
- Modify: `platforms/android/embedpdf/compose/src/main/kotlin/com/embedpdf/compose/PdfReader.kt:373-402` (`ReaderStage` mounts `FormLayer` after `TextSelectionOverlay`, with `passesTouches = reader.forwardsDrags` and `revision = revisions[page.page] ?: 0L` as `StageReader.kt:115,198` reads it)
- Modify: `platforms/android/embedpdf/compose/build.gradle.kts:95-101` (`deviceFixtures` copies `form_fields.pdf`)
- Create: `platforms/android/embedpdf/compose/src/androidTest/kotlin/com/embedpdf/compose/DeviceFormLayerTest.kt`
- Modify: `platforms/android/README.md`, `platforms/android/kotlin-api-coverage.json` if flagged

- [ ] **Step 1: Write the failing tests:** the two feature-flag cases from Task 4 in `PdfReaderModelTest`, and a device test that opens `form_fields.pdf` in `PdfReader` with `FORMS`, taps "subscribe" and checks the captured image changes inside its box after the revision bump.
- [ ] **Step 2: Run the JVM test to verify it fails.** Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `bash platforms/android/build-aar.sh test` in the container, then `python3 scripts/check-api-coverage.py --platform kotlin` and `./gradlew apiCheck`. Expected: PASS. On the macOS host with an emulator: `./gradlew :compose:connectedDebugAndroidTest`. Expected: PASS. CI doesn't run it; record the result in the PR.
- [ ] **Step 5: Commit** `feat(android): the form layer in PdfReader behind Feature.FORMS`

---

---

## Both platforms

### Task 9: Engine focus targets (added during execution, ruling R3)

Tasks 1, 3, 5 and 7 call `focusNext`, but the cursor never moves: the engine moves focus by calling a focus target that a control registered with `attachFocusTarget`, and tells the layer through `focusChanged`. Nothing registers one. The TS layer does it in `bindFieldFocus` (`packages/framework/web/src/field-focus.ts:91-138`).

**Files:**
- Modify: `platforms/apple/EmbedPDF/Sources/EmbedPDFModels/FormLayerModel.swift`, `platforms/apple/EmbedPDF/Sources/EmbedPDFUI/FormLayer.swift`
- Modify: `platforms/android/embedpdf/models/src/main/kotlin/com/embedpdf/models/FormLayerModel.kt`, `platforms/android/embedpdf/compose/src/main/kotlin/com/embedpdf/compose/FormLayer.kt`
- Test: the matching `FormLayerModelTests.swift`, `FormLayerModelTest.kt`, `FormLayerTest.kt` (Compose), and the Swift demo `EmbedPDFDemoUITests/FormLayerTests.swift`

**Interfaces:**
- The model registers one `FormFocusTarget` per loaded widget whose box takes input (fill mode, not `disabled`, control is text, choice or toggle) when its page loads, and drops the `Registration` when the page unloads or the items reload without it. `takesCursor()` is true for those. `focus(select:)` runs on the kernel thread: it hands the widget to the main actor / main dispatcher as the requested focus and returns `true`.
- The model publishes that request (`focusedWidget` set from the target call, as well as from `focusChanged`).
- The view tells the engine when a control gains or loses the cursor: `notifyWidgetEvent(field, widget, .focus / .blur)`, so `focusNext` starts from the right field.

- [ ] **Step 1: Write the failing tests.** Model, both platforms: `focusNextMovesToTheNextFillableField` (load page 0 of `form_fields.pdf`, focus "Your full name", `focusNext(backward: false)`, expect `focusedWidget` to be the next field in the document's order, read from `form.fields()`); `aDisabledFieldRegistersNoTarget`; `unloadDropsTheTargets` (after `unload`, `focusNext` doesn't land on that page's widgets). Compose: IME Next from "Your full name" puts Compose focus in the next text box. Swift demo: tap "Your full name", tap "Next" in the keyboard toolbar, expect the next field's editor to have keyboard focus.
- [ ] **Step 2: Run to verify they fail.**
- [ ] **Step 3: Implement** both platforms.
- [ ] **Step 4: Run to verify they pass**, plus the full Swift package and Kotlin `:models`/`:compose` suites once, and `apiDump`.
- [ ] **Step 5: Commit** one commit per platform: `feat(apple): form fields register engine focus targets`, `feat(android): form fields register engine focus targets`.

## Not in this plan

- Hover preview of an armed mark inside a field (`hoverGhostIn`). Touch has no hover; the drop itself works through the interaction plugin (Review Focus 1).
- Opening the signature inspector on a signed field (`requestInspection`). Swift and Kotlin have no binding for it; a tap on a signed field sets the target like any other.
- Live per-widget pictures. The page image is the picture; Review Focus 2 covers the gap between commit and re-render.
- `StageReaderView` / `StageReader` without `PDFReaderModel`. An app mounts `FormLayer` itself through `pageOverlay`.
