# Native form layer per-interaction cost Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
>
> **Before starting, read [`docs/conventions/agent-workflow.md`](../../conventions/agent-workflow.md).** It holds the rules every task here assumes: node tooling never runs on the host; Rust, Kotlin and .NET run in the dev container (amd64 for Android); Swift and Xcode run on the host; no `git stash`, explicit-path commits, no push, merge or PR without the maintainer's approval; no AI attribution. Agents without `superpowers:` skills follow its "Executing a plan" section.

**Goal:** Measure, then trim, the work the Swift and Compose form layers do per tap and per keystroke on a page with many fields, closing [issue #76](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/76).

**Architecture:** Measure first. Task 1 adds a many-field fixture and a collector script. Tasks 2 and 3 add test-only counters (bridge calls in each `FormLayerModel`, view evaluations in each `FormLayer`) and record a baseline as `FORMPERF` lines. Each fix task then adds a test that pins a count, makes the fix, and re-runs the baseline scenarios. Counts, not wall-clock, are the pass criteria. This plan takes no timings; real timed measurements are tracked in [issue #82](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/82). Counts stay out of git, in `/private/tmp/form-perf/`; the comparison table goes in the PR body and a comment on #76.

**Tech Stack:** Swift Testing, SwiftUI + Observation (`EmbedPDFModelsTests`, `EmbedPDFUITests`); JUnit4 + Robolectric + compose-ui-test (`models`, `compose`); Node fixture generator (`tooling/engine-conformance/fixtures/generate.mjs`); Python 3 collector.

**Spec:** [issue #76](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/76). Its five items, with today's sites (tip `051d6da4c`):

1. `activate` reloads every loaded page: `FormLayerModel.swift:525-545`, `FormLayerModel.kt:684-706`.
2. Android recomposes and re-measures every box per keystroke: `FormLayer.kt:181` collects the whole `drafts` map at layer level, `FormLayer.kt:277-311` builds a new `BoxActions` per box per recomposition, `FormLayer.kt:271` builds a new chrome per box, `FormLayer.kt:583-620` (`Modifier.chrome`) and `FormLayer.kt:650-660` (`placedAt`) take fresh lambdas. Swift has the same shape: every `FormBox` reads `model.draft(for:)` (`FormLayer.swift:305-308`), and `drafts` is one observed dictionary (`FormLayerModel.swift:57`).
3. Android `drafts` emits a new map per keystroke: `FormLayerModel.kt:443-445`.
4. `hitOutsets` / `formHitOutsets` are O(n²): `FormLayer.swift:209-225` runs on every `FormLayer.body` (`FormLayer.swift:78`); `FormLayer.kt:727-744` is remembered on placements (`FormLayer.kt:257-258`).
5. One bridge call per lent focus target per page load: `FormLayerModel.swift:394-412`, `FormLayerModel.kt:503-528`, each also rescanning every loaded item after each call.

## Execution order and rebase

This plan runs last. The models plan (#70, #71, #73: `FormLayerModel.swift`, `FormLayerModel.kt`, `PDFReaderModel`), the views plan (#69, #74: `FormLayer.swift`, `FormLayer.kt`, stage views) and the parity/docs plan (#75, #78, which may move `FormBoxPlacement`, `formHitOutsets` and `formBoxPlacement` out of `FormLayer.kt` into their own file) land first. Branch `research/form-layer-perf` from `research/multi-platform-rust-core-impl-plugins` after all three merge. Every `file:line` here is from `051d6da4c` and must be rechecked at execution: find the code by the function names given, not by the numbers.

## Global Constraints

- Swift builds and tests run on the Mac host. Kotlin, Rust and Node run in the dev container; never run `node`, `npm`, `npx`, `pnpm` or `corepack` on the host.
- No changes under `packages/**`. No engine or plugin crate changes, except the conditional Task 9 (form plugin crate only).
- Commits: `test(apple):`, `perf(apple):`, `test(android):`, `perf(android):`, `test(engine-conformance):`, `feat(form-ffi):` (Task 9 only). No AI attribution, no `Co-Authored-By`, no session links. Commit explicit paths only.
- Prose (comments, docs, PR text): no em dashes; every line number carries its file path.
- A perf risk found and not fixed gets an inline comment at its site saying the cost, when it bites, and the possible fix.
- No public API changes. Counters and probes are Swift `package` and Kotlin `internal`. The one exception is the conditional Task 9 (`attachFocusTargets` on `FormCapability`); any other step that finds it needs public API stops and asks.
- Changesets: none expected. The native platforms and `crates/plugins/form` have no `package.json`, and `@embedpdf/tooling-engine-conformance` is private (`tooling/engine-conformance/package.json:3`). Re-check with `.agents/skills/embedpdf-changesets/SKILL.md` in Task 10.
- Counts only: no wall-clock runs here (timing is [issue #82](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/82)). Every number in a report comes from `scripts/form-layer-perf/formperf.py`, never from hand arithmetic.
- Count files (`*.log`, `*.xml`, `*.jsonl`) live in `/private/tmp/form-perf/` and are never committed.

## Commands

- Swift (host): `cd platforms/apple/EmbedPDF && swift test --filter <Name>`. Before the first Swift run, `bash platforms/apple/build-xcframework.sh` must have been run once on this checkout (it creates the gitignored `Tests/*/Fixtures/`).
- Kotlin (container): the container holds its own clone at `/workspaces/embed-pdf-viewer` (`.devcontainer/README.md`); the container name below is `embed-pdf`, adjust if yours differs. Move commits between host and container without pushing:
  ```bash
  S=/private/tmp/form-perf; mkdir -p $S
  git bundle create $S/b.bundle research/form-layer-perf
  docker cp $S/b.bundle embed-pdf:/tmp/b.bundle
  docker exec -w /workspaces/embed-pdf-viewer embed-pdf git fetch /tmp/b.bundle research/form-layer-perf:research/form-layer-perf
  ```
  (and the reverse with `docker exec ... git bundle create` + `docker cp embed-pdf:/tmp/b.bundle $S/` + `git fetch`). Run tests with
  `docker exec -w /workspaces/embed-pdf-viewer/platforms/android/embedpdf embed-pdf ./gradlew :models:testDebugUnitTest --tests '*FormLayerPerfTest*'` (or `:compose:testDebugUnitTest`). Kotlin `FORMPERF` lines land in `build/test-results/testDebugUnitTest/TEST-*.xml` under each module; `docker cp` them out for the collector.

## Review Focus

1. A widget action that changes values while `start()` is not running (no event-driven reload): the layer must still show the new values. Test `pressingAResetButtonReloadsEveryLoadedPage` in Task 4.
2. Box B's draft or committed text changing must still redraw box B after drafts become per-widget. Test `aDraftNotifiesItsOwnBox` / `typingInOneBoxStillRedrawsThatBox` in Task 5.
3. A page unloaded mid-edit must not leak per-widget draft storage or lose the draft. Test `unloadDropsTheDraftCellsOfItsWidgets` in Task 5.
4. A zoom or rotation must recompute hit outsets despite the cache. Test `outsetCacheRecomputesWhenAPlacementChanges` in Task 7.
5. A write must still read every loaded page, since a calculated field on another page can change with it. Test `aWriteStillReadsEveryLoadedPage` in Task 4.

---

### Task 1: Many-field fixture and collector

**Files:**
- Modify: `tooling/engine-conformance/fixtures/generate.mjs` (add `formManyFields()` beside `formFields()` at `generate.mjs:1281`; add `['form_many_fields.pdf', formManyFields()]` to `outputs` at `generate.mjs:1619-1629`)
- Create: `tooling/engine-conformance/fixtures/form_many_fields.pdf` (generated)
- Modify: `platforms/apple/build-xcframework.sh:316-324` (append `tooling/engine-conformance/fixtures/form_many_fields.pdf` to `FIXTURES`)
- Modify: `platforms/android/embedpdf/compose/build.gradle.kts:99` (add `form_many_fields.pdf` to the `include` for device runs)
- Create: `scripts/form-layer-perf/formperf.py`

**Interfaces:**
- Produces: fixture `form_many_fields` (two pages). Page 0, 612×792 pt, exactly 100 widgets in a 4-column by 25-row grid; cell (col, row) has `/Rect` from x = 36 + 140·col, y = 736 − 28·row, size 130×20. Column 0 and 1: text fields `text_r{row}_c{col}` (50). Column 2: checkboxes `check_{row}` (25). Column 3: rows 0-4 radios of field `group_a`, rows 5-9 radios of `group_b` (10 widgets), rows 10-21 combos `combo_{row}` with options `One`, `Two`, `Three` (12), rows 22-23 push buttons `plain_{row}` with no action (2), row 24 push button `reset` with `/A << /S /ResetForm >>` (1). Page 1: 20 text fields `page2_text_{i}`, one column, same pitch. No widget has `/AA`, no field is read-only.
- Produces: `FORMPERF` line format, one JSON object per line after the literal prefix `FORMPERF `: `{"platform":"apple"|"android","scenario":str,"metric":str,"value":int}`.
- Produces: `python3 -I scripts/form-layer-perf/formperf.py collect <log-or-junit-xml>... --out <file.jsonl>` (extracts every `FORMPERF` line, sorted by platform, scenario, metric; duplicate keys are an error) and `python3 -I scripts/form-layer-perf/formperf.py compare <base.jsonl> <new.jsonl>` (prints a Markdown table: platform, scenario, metric, base, new, change; a key missing on one side prints `n/a`). Also `formperf.py share <file.jsonl> <scenario> <metric>`: prints, to three decimals, the metric's share of the sum of that scenario's `widgetReads`, `targetsLent`, `activations`, `writes` and `layerReads` for each platform (Task 9's gate).

- [ ] **Step 1: Write `formManyFields()`** with the layout above, reusing `widget(rect, extra)` and the AcroForm shape `formFields()` builds. Generate in the container: `docker cp` `generate.mjs` in, `docker exec -w /workspaces/embed-pdf-viewer embed-pdf node tooling/engine-conformance/fixtures/generate.mjs`, `docker cp` `form_many_fields.pdf` back out.
- [ ] **Step 2: Check the generator changed nothing else.** In the container: `git status --porcelain tooling/engine-conformance/fixtures`. Expected: only `form_many_fields.pdf` new (and `generate.mjs` if it was copied in). Any other changed PDF means the generator is not deterministic: stop and report.
- [ ] **Step 3: Write `formperf.py`** and a self-check: `python3 -I scripts/form-layer-perf/formperf.py collect <(printf 'x\nFORMPERF {"platform":"apple","scenario":"s","metric":"m","value":3}\n') --out /private/tmp/form-perf/t.jsonl && python3 -I scripts/form-layer-perf/formperf.py compare /private/tmp/form-perf/t.jsonl /private/tmp/form-perf/t.jsonl`. Expected: one table row `apple | s | m | 3 | 3 | 0`.
- [ ] **Step 4: Copy the fixture into the Swift test bundles** (gitignored): `for t in EmbedPDFModelsTests EmbedPDFUITests; do cp tooling/engine-conformance/fixtures/form_many_fields.pdf platforms/apple/EmbedPDF/Tests/$t/Fixtures/; done`.
- [ ] **Step 5: Commit** `generate.mjs`, `form_many_fields.pdf`, `build-xcframework.sh`, `compose/build.gradle.kts`, `scripts/form-layer-perf/formperf.py` as `test(engine-conformance): add a many-field form fixture and a perf collector`.

### Task 2: Swift counters and baseline

**Files:**
- Modify: `platforms/apple/EmbedPDF/Sources/EmbedPDFModels/FormLayerModel.swift` (counter increments at `:118`, `:402`, `:493-494`, `:509`, `:527`, `:539`)
- Modify: `platforms/apple/EmbedPDF/Sources/EmbedPDFUI/FormLayer.swift` (probe increments in `FormLayer.body` `:71`, `FormBox.body` `:278`, `hitOutsets` `:209`)
- Create: `platforms/apple/EmbedPDF/Tests/EmbedPDFModelsTests/FormLayerPerfTests.swift`
- Create: `platforms/apple/EmbedPDF/Tests/EmbedPDFUITests/FormLayerPerfTests.swift`

**Interfaces:**
- Produces (EmbedPDFModels):
  ```swift
  /// Bridge calls the model made, by kind. Tests read it; nothing resets it.
  package struct FormLayerBridgeCalls: Equatable, Sendable {
    package var widgetReads = 0   // form.widgets(on:)
    package var targetsLent = 0   // form.attachFocusTarget
    package var activations = 0   // form.activate
    package var writes = 0        // form.setValue
    package var layerReads = 0    // form.layerMode() and form.settings(), one each
  }
  // on FormLayerModel, @ObservationIgnored:
  package private(set) var bridgeCalls: FormLayerBridgeCalls
  ```
- Produces (EmbedPDFUI):
  ```swift
  @MainActor package final class FormLayerCounts {
    package var layerBodies = 0, boxBodies = 0, outsetRuns = 0
  }
  @MainActor package enum FormLayerProbe { package static var counts: FormLayerCounts? }
  ```
  Each site does `FormLayerProbe.counts?.boxBodies += 1`; `nil` in production.
- Produces (tests): a helper `manyFields() async throws -> Opened` (viewer with `ViewerConfig(interaction: true, form: FormConfig())`, `pluginFixture("form_many_fields")`, `form.refresh()`, model, `page0`, `page1`), and `func report(_ scenario: String, _ metric: String, _ value: Int)` printing a `FORMPERF` line with `"platform":"apple"`.

- [ ] **Step 1: Write the fixture-shape test** `manyFieldsFixtureHasOneHundredWidgetsOnPageZero`: after `load(page0)` and `load(page1)`, `#expect(model.items(on: page0).count == 100)` and `#expect(model.items(on: page1).count == 20)`. Run `swift test --filter FormLayerPerfTests`. Expected: PASS (the fixture exists, no counters yet).
- [ ] **Step 2: Write the model baseline test** `recordsBridgeCallsPerInteraction` in `EmbedPDFModelsTests/FormLayerPerfTests.swift`. Load page0 and page1, `start()` not running. For each scenario, snapshot `bridgeCalls`, act, report every field of the difference: `load.page0` (a fresh model's `load(page0)`), `tap.text` (`focus` then `press` of `text_r0_c0`, as the view does at `FormLayer.swift:351-354`), `tap.checkbox` (`press(check_0)`), `tap.reset` (`press(reset)`), `commit.text` (`commitText("x", for: text_r0_c0)`). Also `keystroke`/`otherBoxesNotified`: register `withObservationTracking { _ = model.draft(for: b); _ = model.committedText(for: b) }` for every other text item `b` on page0 with a `@MainActor` counter in `onChange`, call `setDraft("a", for: text_r0_c0)`, yield once, report the count. The test asserts nothing about the counts.
- [ ] **Step 3: Run it to verify it fails to compile**, then add `FormLayerBridgeCalls` and its increments. Run: `swift test --filter FormLayerPerfTests 2>&1 | tee /private/tmp/form-perf/apple-models-baseline.log`. Expected: PASS with `FORMPERF` lines.
- [ ] **Step 4: Write the view baseline test** `recordsViewEvaluationsPerInteraction` in `EmbedPDFUITests/FormLayerPerfTests.swift`, `#if os(macOS)`: host `FormLayer` over page0 (reuse `visiblePage(_:)` from `FormLayerTests.swift:116`) in `NSHostingView` inside an off-screen `NSWindow`, `layoutSubtreeIfNeeded()`, wait until `items(on: page0).count == 100`. Set `FormLayerProbe.counts = FormLayerCounts()`, then `setDraft("a", for: text_r0_c0)`, yield to the main run loop, `layoutSubtreeIfNeeded()`, report `keystroke`/`layerBodies`, `boxBodies`, `outsetRuns`. Repeat for `tap.checkbox` (`press(check_0)`). Reset the probe to `nil` in a `defer`.
- [ ] **Step 5: Add the probe and run.** `swift test --filter FormLayerPerfTests 2>&1 | tee /private/tmp/form-perf/apple-ui-baseline.log`. Expected: PASS. If `boxBodies` reads 0 for the keystroke (SwiftUI did not evaluate bodies off-screen), order the window front with `orderFrontRegardless()` and retry once; if still 0, record that in the log and rely on `otherBoxesNotified` as the Swift keystroke metric.
- [ ] **Step 6: Commit** the four files as `test(apple): count form layer bridge calls and view evaluations`.

### Task 3: Android counters and baseline

**Files:**
- Modify: `platforms/android/embedpdf/models/src/main/kotlin/com/embedpdf/models/FormLayerModel.kt` (increments beside `form.widgets` `:197`, `:694`; `attachFocusTarget` `:509`; `activate` `:686`; `setValue` `:665`; `refreshLayer` `:647`)
- Modify: `platforms/android/embedpdf/compose/src/main/kotlin/com/embedpdf/compose/FormLayer.kt` (probe in `FormLayer` `:169`, `FormBox` `:342`, `placedAt` `:650`, `Modifier.chrome`'s `drawWithCache` block `:586`, `formHitOutsets` `:727`)
- Create: `platforms/android/embedpdf/models/src/test/kotlin/com/embedpdf/models/FormLayerPerfTest.kt`
- Create: `platforms/android/embedpdf/compose/src/test/kotlin/com/embedpdf/compose/FormLayerPerfTest.kt`

**Interfaces:**
- Produces (models): `internal data class FormLayerBridgeCalls(val widgetReads: Int = 0, val targetsLent: Int = 0, val activations: Int = 0, val writes: Int = 0, val layerReads: Int = 0)` with `operator fun minus`, and `internal var bridgeCalls: FormLayerBridgeCalls` (`private set`) on `FormLayerModel`. Same meanings as Task 2.
- Produces (compose): `internal class FormLayerCounts { var layer = 0; var boxes = 0; var measures = 0; var chromeCaches = 0; var outsetRuns = 0 }` and `internal object FormLayerProbe { var counts: FormLayerCounts? = null }`. `layer` and `boxes` count in a `SideEffect` so only applied compositions count; `measures` in the `placedAt` measure block; `chromeCaches` in the `drawWithCache` builder; `outsetRuns` in `formHitOutsets`.
- Produces (tests): the same scenario and metric names as Task 2, with `"platform":"android"`, printed with `println`.

- [ ] **Step 1: Write the model baseline test** `recordsBridgeCallsPerInteraction` in the models `FormLayerPerfTest.kt`, mirroring Task 2 Step 2 (setup as `FormLayerModelTest.kt:83`, `Fixture.bytes("form_many_fields")`, `mainTest`). The `keystroke` scenario reports `draftEmissions` (values a collector of `model.drafts` sees for one `setDraft`) and `draftMapSize` (`model.drafts.value.size` after it). Run in the container: `./gradlew :models:testDebugUnitTest --tests '*FormLayerPerfTest*'`. Expected: compile FAIL.
- [ ] **Step 2: Add `FormLayerBridgeCalls` and increments; run again.** Expected: PASS. Copy `models/build/test-results/testDebugUnitTest/TEST-com.embedpdf.models.FormLayerPerfTest.xml` to `/private/tmp/form-perf/android-models-baseline.xml`.
- [ ] **Step 3: Write the compose baseline test** `recordsCompositionsPerInteraction` in the compose `FormLayerPerfTest.kt`, set up as `FormLayerTest.kt:84-130` with the new fixture and the same `@Config(sdk = [35], qualifiers = "w700dp-h900dp")`. Scenarios: `tap.text` (click the `text_r0_c0` box, `waitForIdle`), then with a fresh `FormLayerCounts`: `keystroke` (`performTextInput("a")` on the focused editor, `waitForIdle`), then `tap.checkbox` (click `check_0`). Report every counter per scenario. Reset the probe in `finally`.
- [ ] **Step 4: Add the probe; run** `./gradlew :compose:testDebugUnitTest --tests '*FormLayerPerfTest*'`. Expected: PASS. Copy the XML to `/private/tmp/form-perf/android-compose-baseline.xml`.
- [ ] **Step 5: Record the baseline (not committed).** On the host: `python3 -I scripts/form-layer-perf/formperf.py collect /private/tmp/form-perf/apple-*-baseline.log /private/tmp/form-perf/android-*-baseline.xml --out /private/tmp/form-perf/baseline.jsonl`. Expected: lines for both platforms and every scenario. Back it up beside the plan's execution notes if `/private/tmp` may be cleared before Task 10; a lost baseline means re-running Tasks 2 and 3 on the pre-fix commit.
- [ ] **Step 6: Commit** the four files as `test(android): count form layer bridge calls and compositions`.

### Task 4: `activate` reloads only when the action may have changed something

**Files:**
- Modify: `FormLayerModel.swift` `activate(_:)` (`:525-532`), `FormLayerModel.kt` `activate` (`:684-687`)
- Test: both `FormLayerPerfTest`/`FormLayerPerfTests` model files

**Interfaces:**
- Consumes: `FormCapability.activate(_:) -> FormActivationResult` (`Form.swift:513`); `.form(result:)` carries `FormCommitResult.status`, `.dispatched` means the action tree ran (`crates/plugins/form/src/write/activation.rs:84-110`).
- Rule: skip `reloadLoadedPages()` when the result is `.form` with status `.unchanged`, `.rejected` or `.failed`; reload on `.form(.applied)` and on `.dispatched`.

- [ ] **Step 1: Write the pinning tests** (both platforms): `aTextTapReadsNoPage` (`tap.text` with page0 and page1 loaded: `widgetReads == 0`, `activations == 1`); `aCheckboxTapReadsEachLoadedPageOnce` (`widgetReads == 2`); `pressingAResetButtonReloadsEveryLoadedPage` (check `check_0` with `setValue`, then `press(reset)`: `widgetReads == 2` and `check_0`'s item reads unchecked, with `start()` not running); `aWriteStillReadsEveryLoadedPage` (`commitText`: `widgetReads == 2`).
- [ ] **Step 2: Run to verify** `aTextTapReadsNoPage` and `aCheckboxTapReadsEachLoadedPageOnce` FAIL (expected baseline 2 and 4) and the other two PASS.
- [ ] **Step 3: Implement the rule** in both `activate` functions. Keep the inline perf comment at `write` (`FormLayerModel.swift:517-520`, `FormLayerModel.kt:676-679`).
- [ ] **Step 4: Run** Swift `swift test --filter FormLayer` and Kotlin `./gradlew :models:testDebugUnitTest --tests '*FormLayer*'`. Expected: PASS, including the existing `FormLayerModelTests`.
- [ ] **Step 5: Commit** per platform: `perf(apple): skip the page reload after an action that changed nothing`, `perf(android): ...` (same text).

### Task 5: A keystroke invalidates only its own box

**Files:**
- Modify: `FormLayerModel.swift` (`drafts`, `committedTexts` at `:57-58` and their readers and writers)
- Modify: `FormLayer.kt` `FormLayer` (`:181-182`, `:272`)
- Test: Swift models `FormLayerPerfTests.swift`; compose `FormLayerPerfTest.kt`

**Interfaces:**
- Swift: replace the two observed dictionaries with `@ObservationIgnored private var texts: [WidgetKey: WidgetText]`, where `@Observable final class WidgetText { var draft: String?; var committed: CommittedText? }`. `draft(for:)` and `committedText(for:)` read through the cell (creating none on read: a missing cell reads `nil`, and the first write creates it, so the reader must also track a per-key "cell created" signal; simplest is to create the cell for every item in `load` and drop it in `unload`). Public signatures unchanged.
- Kotlin: no model change. In `FormLayer`, keep `model.drafts.collectAsState()` and `model.committedTexts.collectAsState()` as `State` objects without reading `.value` at layer level; give each box `shown` through `remember(widget) { derivedStateOf { drafts.value[widget] ?: committed.value[widget] } }` read inside `FormBox`. `FormBox` takes `shown: State<String?>`.

- [ ] **Step 1: Write the pinning tests.** Swift `aKeystrokeNotifiesNoOtherBox` (`otherBoxesNotified == 0`), `aDraftNotifiesItsOwnBox` (tracking `draft(for: text_r0_c0)` fires once on `setDraft`), `unloadDropsTheDraftCellsOfItsWidgets` (after `unload(page0)`, a `package var textCellCount` reads 20, page1's only). Swift UI `aKeystrokeEvaluatesOneBox` (`boxBodies <= 1`, `layerBodies == 0`). Compose `aKeystrokeRecomposesOnlyTheEditedBox` (`layer == 0`, `boxes <= 1`) and `typingInOneBoxStillRedrawsThatBox` (the editor shows the typed text).
- [ ] **Step 2: Run to verify they fail.** Expected baseline: Swift `otherBoxesNotified` 49, compose `layer` 1 and `boxes` 100 (confirm against `/private/tmp/form-perf/baseline.jsonl`).
- [ ] **Step 3: Implement** the Swift cells and the Compose derived state.
- [ ] **Step 4: Run** the full `FormLayer` suites on both platforms (`swift test --filter FormLayer`; `./gradlew :models:testDebugUnitTest :compose:testDebugUnitTest --tests '*FormLayer*'`). Expected: PASS. Compose `boxes` may still exceed 1 until Task 6; if so, mark `aKeystrokeRecomposesOnlyTheEditedBox` as the Task 6 test and pin only `layer == 0` here.
- [ ] **Step 5: Kotlin `drafts` map.** Read `draftMapSize` from the new run. If it is 1 (only the open editor holds a draft), add an inline perf comment at `FormLayerModel.kt:443-445` saying each keystroke copies the draft map, O(open drafts), and that a per-widget `MutableStateFlow` would avoid it; make no change. If it is larger, stop and ask (see decisions).
- [ ] **Step 6: Commit** per platform: `perf(apple): keep each form box's text observation to its own widget`, `perf(android): read each form box's draft through derived state`.

### Task 6: Stable box inputs on Android

**Files:**
- Modify: `FormLayer.kt` `FormLayer` (`:264-313`), `BoxActions` (`:320-338`), `Modifier.chrome` (`:583-620`)
- Test: compose `FormLayerPerfTest.kt`

**Interfaces:**
- `BoxActions` built once per box: `remember(model, page, item) { BoxActions(...) }`, its lambdas reading `editing`/`listing` through the existing `MutableState` delegates at call time. `chrome` built `remember(item, settings, placement) { formBoxChrome(item, settings, placement) }`. Mark `BoxActions` `@Immutable`.
- `Modifier.chrome` keeps `drawWithCache`; its keys (`chrome`, `showsPlaceholder`, `multiline`, `padding`, `fontSize`) are now equal across recompositions, so an unchanged box neither recomposes nor rebuilds the cache.

- [ ] **Step 1: Write the pinning test** `aKeystrokeLeavesOtherBoxesUnmeasuredAndUndrawn`: after a keystroke, `boxes <= 1`, `measures <= 1`, `chromeCaches <= 1`; and `aCheckboxTapRecomposesOnlyThatBox`: `boxes <= 1` after `tap.checkbox` once the reload lands (the reload replaces one item; the other 99 items are equal, and `FormFillItem` equality must keep them skipped).
- [ ] **Step 2: Run to verify they fail** (`./gradlew :compose:testDebugUnitTest --tests '*FormLayerPerfTest*'`).
- [ ] **Step 3: Implement.** If `aCheckboxTapRecomposesOnlyThatBox` still fails because the reload hands new `FormFillItem` instances for unchanged widgets, keep `apply` in `FormLayerModel.kt:708-711` from publishing an equal list (mirroring Swift's `if itemsByPage[page] != items` at `FormLayerModel.swift:542`) and pass items by stable key; if it still fails, record the count and leave an inline perf comment at `FormLayer.kt` `FormBox` naming the unstable parameter.
- [ ] **Step 4: Run** `./gradlew :compose:testDebugUnitTest --tests '*FormLayer*'`. Expected: PASS, including every existing `FormLayerTest`.
- [ ] **Step 5: Commit** `perf(android): keep form boxes skippable across keystrokes and taps`.

### Task 7: Hit outsets computed once per placement change

**Files:**
- Modify: `FormLayer.swift` (`body` `:76-78`, perf comment at `:207-208`); `FormLayer.kt` (perf comment at `:723-725`, or wherever the parity plan moved `formHitOutsets`)
- Test: Swift UI `FormLayerPerfTests.swift`, compose `FormLayerPerfTest.kt`

**Interfaces:**
- Swift: `package final class HitOutsetCache { package private(set) var runs = 0; package func outsets(for placements: [FormLayer.Placement]) -> [CGSize] }`, returning the last result when `placements` equals the last input. `FormLayer` holds `@State private var outsetCache = HitOutsetCache()`.
- Kotlin: no change; `remember(placements)` at `FormLayer.kt:258` already caches.

- [ ] **Step 1: Write the pinning tests.** Swift `outsetCacheReusesEqualPlacements` (two calls with equal input: `runs == 1`), `outsetCacheRecomputesWhenAPlacementChanges` (one placement's `center.x` + 1: `runs == 2`, and the result equals `FormLayer.hitOutsets(of:)` for the new input), and in the hosted test `openingAnEditorRunsNoOutsets` (tap `text_r0_c0`: `outsetRuns == 0`). Compose `openingAnEditorRunsNoOutsets` (`outsetRuns == 0`).
- [ ] **Step 2: Run to verify** the Swift tests fail and the compose test passes.
- [ ] **Step 3: Implement** `HitOutsetCache` and use it in `body`.
- [ ] **Step 4: Update both inline perf comments**: the pairwise cost now runs once per change of the page's widgets or of the layer's size or zoom, so a pinch zoom on a page with hundreds of widgets pays it per frame; a uniform grid would make it near linear.
- [ ] **Step 5: Run** `swift test --filter FormLayer` and `./gradlew :compose:testDebugUnitTest --tests '*FormLayer*'`. Expected: PASS.
- [ ] **Step 6: Commit** `perf(apple): compute form hit outsets once per placement change`.

### Task 8: Focus targets: pin the count, scan once per sync

**Files:**
- Modify: `FormLayerModel.swift` `syncTargets` (`:394-412`); `FormLayerModel.kt` `syncTargets` (`:503-528`)
- Test: both model perf test files

**Interfaces:**
- `syncTargets` computes `wantedTargets` once before the loop and, after each `attachFocusTarget` returns, checks only that the widget's page is still in `itemsByPage` and the widget still lends a target, through a `[AnnotationRef: PageRef]` map built with the wanted set, not a rescan of every loaded item.

- [ ] **Step 1: Write the pinning tests** `loadingAPageLendsOneTargetPerEnabledWidget` (`load.page0`: `targetsLent == 100`), `aReloadLendsNoNewTarget` (`tap.checkbox`: `targetsLent == 0`), and `aPageUnloadedWhileLendingKeepsNoTarget` (unload page0 from the `widgetsRead` hook during a reload; `focusTargets` holds page1's 20 only).
- [ ] **Step 2: Run.** Expected: all PASS before the change (they pin behavior, not a regression).
- [ ] **Step 3: Implement** the single scan.
- [ ] **Step 4: Run** the full model suites. Expected: PASS.
- [ ] **Step 5: Rewrite the inline perf comment** at both `syncTargets`: one bridge call per enabled widget per page load (100 for `form_many_fields` page 0, from `/private/tmp/form-perf/baseline.jsonl`). If Task 9 runs, it replaces this comment; if not, the comment says a batch `attachFocusTargets` in the form plugin's FFI would make it one call and why Task 9 did not add it.
- [ ] **Step 6: Commit** per platform: `perf(apple): scan the wanted focus targets once per sync`, `perf(android): ...`.

### Task 9 (conditional): Batch `attachFocusTargets`

**Gate.** Run this task only if, in `/private/tmp/form-perf/baseline.jsonl`, the `load.page0` scenario on either platform has `targetsLent / (widgetReads + targetsLent + activations + writes + layerReads) >= 0.5` and `targetsLent >= 20`, computed with `python3 -I scripts/form-layer-perf/formperf.py share /private/tmp/form-perf/baseline.jsonl load.page0 targetsLent` (add this subcommand to `formperf.py` in Task 1: it prints the metric's share of the scenario's summed bridge-call metrics, `widgetReads`, `targetsLent`, `activations`, `writes`, `layerReads`). Reason for the threshold: every count here is a crossing onto the kernel thread and back, so with no timings the share of crossings is the cost proxy; when focus targets are at least half the crossings of a page load, they are the largest remaining item on that path, and 20 keeps a small form (where a batch saves a handful of calls) out of it. From the code, `form_many_fields` page 0 should read 100 of 101 and pass the gate. If the gate fails, skip to Task 10 and put the measured share and this reason in the PR text.

**Files:**
- Modify: `crates/plugins/form/src/ffi.rs` (beside `attach_focus_target`, `crates/plugins/form/src/ffi.rs:1788-1801`)
- Test: `crates/plugins/form/tests/ffi.rs` (beside the attach test at `crates/plugins/form/tests/ffi.rs:435`)
- Modify: `platforms/apple/EmbedPDF/Sources/EmbedPDF/Plugins/Form.swift` (beside `:189-191`), `platforms/android/embedpdf/embedpdf/src/main/kotlin/com/embedpdf/Form.kt` (beside `:231-232`)
- Modify: `platforms/apple/swift-api-coverage.json` (`:3329-3336`), `platforms/android/kotlin-api-coverage.json` (`:2370-2373`), Kotlin API dump
- Modify: both `FormLayerModel` `syncTargets` and their perf tests

**Interfaces:**
- Rust (uniffi): `pub struct FormFocusTargetEntry { pub widget: AnnotationRef, pub target: Arc<dyn FormFocusTarget> }` if uniffi accepts a callback interface in a record; otherwise two parallel arguments. `pub async fn attach_focus_targets(&self, entries: Vec<FormFocusTargetEntry>) -> Result<Vec<Arc<RegistrationHandle>>, ViewerError>`: one `self.cap.call`, attaching each in order, returning one handle per entry in the same order; an empty input returns an empty list; one failing entry fails the whole call with no target left attached (unregister the ones already attached before returning the error).
- Swift: `public func attachFocusTargets(_ entries: [(AnnotationRef, any FormFocusTarget)]) async throws(PDFError) -> [Registration]`. Kotlin: `public suspend fun attachFocusTargets(entries: List<Pair<AnnotationRef, FormFocusTarget>>): List<Registration>`.
- `syncTargets` lends every missing wanted target in one call, then keeps each registration only if its widget is still wanted, unregistering the rest, as today.

- [ ] **Step 1: Write the failing Rust tests** in `crates/plugins/form/tests/ffi.rs`: `attach_focus_targets_lends_each_in_one_call` (two widgets, two handles; focusing each reaches its target), `attach_focus_targets_of_nothing_is_empty`, and `attach_focus_targets_rolls_back_on_a_bad_widget` (second widget unknown: error, and focusing the first reaches no target). Run in the container: `docker exec -w /workspaces/embed-pdf-viewer embed-pdf cargo test -p epdf-plugin-form --test ffi attach_focus_targets`. Expected: compile FAIL. (Check the package name in `crates/plugins/form/Cargo.toml`.)
- [ ] **Step 2: Implement** `attach_focus_targets`; run the same command. Expected: PASS. Then `cargo fmt -p <crate>` and `cargo clippy -p <crate> --all-targets`, both clean.
- [ ] **Step 3: Regenerate bindings** (container `bash platforms/android/build-aar.sh`, host `bash platforms/apple/build-xcframework.sh`) and add the Swift and Kotlin wrappers and coverage entries; run `python3 scripts/check-api-coverage.py --platform kotlin` and `--platform swift`, and `./gradlew :embedpdf:apiDump`. The .NET binding gets no wrapper; if its coverage checker flags the new symbol, mark it unbound there as other unbound symbols are.
- [ ] **Step 4: Write the pinning test** in both model perf files: `loadingAPageLendsItsTargetsInOneCall` (`load.page0`: `targetsLent == 1`, with `targetsLent` now counting bridge calls, and `focusTargets.count == 100`). Run to verify it fails (100).
- [ ] **Step 5: Switch both `syncTargets`** to the batch call. Run the full `FormLayer` suites on both platforms. Expected: PASS, including `aPageUnloadedWhileLendingKeepsNoTarget` from Task 8.
- [ ] **Step 6: Replace the perf comment** at both `syncTargets` with one saying a page load lends its targets in one call.
- [ ] **Step 7: Commit** per area with explicit paths: `feat(form-ffi): lend several focus targets in one call`, `perf(apple): lend a page's focus targets in one call`, `perf(android): ...`.

### Task 10: Record results

**Files:**
- None committed. Outputs go to `/private/tmp/form-perf/`.

- [ ] **Step 1: Re-run every perf test** on both platforms (commands in Tasks 2 and 3), saving logs and XML as `/private/tmp/form-perf/*-final.*`.
- [ ] **Step 2: Collect and compare.** `python3 -I scripts/form-layer-perf/formperf.py collect /private/tmp/form-perf/*-final.* --out /private/tmp/form-perf/final.jsonl` then `python3 -I scripts/form-layer-perf/formperf.py compare /private/tmp/form-perf/baseline.jsonl /private/tmp/form-perf/final.jsonl > /private/tmp/form-perf/table.md`.
- [ ] **Step 3: Run the full suites once more**: `swift test` in `platforms/apple/EmbedPDF`; in the container `bash platforms/android/build-aar.sh test`, then `./gradlew apiCheck` (expected: no API change unless Task 9 ran, whose dump is committed); if Task 9 ran, `cargo test -p <form crate>` too.
- [ ] **Step 4: Check changesets** with `.agents/skills/embedpdf-changesets/SKILL.md`. Expected: none needed.
- [ ] **Step 5: Draft the PR body and a comment for #76.** Invoke the `writing-style` skill first. Both carry `table.md` and name what stayed: the write-path reload, the Kotlin draft map copy, and either the batch call (Task 9 ran) or the measured focus-target share and why it stayed under the gate. Both point to [issue #82](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/82) for timings. Do not push or post; hand both drafts to the user.
