# Native draft overlay Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The Swift and Compose readers draw an annotation while it is being made (an ink stroke under the finger, a shape being dragged out, a polygon's next edge, a markup preview, a tool's ghost) instead of showing nothing until the annotation is committed and the page re-renders.

**Architecture:** On the web, the framework layer draws every `listPageItems` item as SVG (`packages/framework/react/src/annotation.tsx:746-900`). A native reader shows annotations only in the page bitmap (render's `includeAnnotations`), and `listPageItems` was never exported over UniFFI (`docs/superpowers/plans/2026-10-06-swift-plugins/05-annotation.md:41-46`). Rust already turns each item into a painted draw list: `epdf_annotation_core::scene::scene(item)` (`crates/plugins/annotation-core/src/scene.rs:372`) returns `SceneNode`s in page points. This plan exports those draw lists for the items the bitmap can't show, `source` `draft` and `ghost` only, plus a change signal. Each platform then adds a per-document model and a canvas view that paints the nodes over the page. Committed annotations stay in the bitmap. Selection handles and live move/resize stay out of scope.

**Tech Stack:** Rust + UniFFI (`crates/plugins/annotation`); SwiftUI `Canvas` + Observation, Swift Testing; Jetpack Compose `Canvas`, JUnit4 + Robolectric.

**Spec:** This plan. Behaviour reference: `packages/framework/react/src/annotation.tsx:746-900` (`AnnotationLayer`), `packages/framework/web/src/annotation-scene.ts:149-260` (`paintAttributes`, `svgShapesOf`), `crates/plugins/annotation-core/src/view.rs:294-600` (`page_items`, the draft branches).

## Global Constraints

- Follow `docs/conventions/agent-workflow.md`. Rust and Kotlin run in the dev container; Swift runs on the host. Node tooling never runs on the host.
- No TypeScript changes (`packages/**`). No change to `epdf_annotation_core` behaviour. The new Rust code lives in `crates/plugins/annotation/src/ffi/overlay.rs` and reads what `Core::page_items_with_scenes` (`crates/plugins/annotation/src/read/render.rs:132`) already returns.
- Export only items whose `source` is `draft` or `ghost` (`ItemSource`, `crates/plugins/annotation-core/src/types.rs:1585`). `baked` and `vector` items are already in the bitmap or will be after the re-render; drawing them would draw them twice.
- No `serde_json::Value` across the boundary. `Paint.fill`, `Paint.stroke` and `Paint.opacity` are `Value`s in core; export a string colour, and an `f64` opacity that is `1.0` when the value is absent or not a number.
- Path data (`ShapeScene.d`) is parsed in Rust into typed segments. The emitters use `M`, `L`, `Q`, `C` and `Z` only (`crates/plugins/annotation-core/src/icons.rs:35-49`, `ink_curves.rs:240-242`, `scene.rs:79`, `cloudy.rs:61-71`, `shapes/caret.rs:85`). A path with any other command is dropped from the list, and the parser has a test that it does.
- `SceneNode::Glyphs` is not exported. Only lent painters make it, and a draft or ghost has none. `SceneNode::Text` and `SceneNode::TextRun` both become the exported text node.
- Paint rules, from `paintAttributes` (`annotation-scene.ts:149-172`): no fill and no stroke mean none; joins default to miter, miter limit `10` (`MITER_LIMIT`, `crates/plugins/annotation-core/src/shapes/points.rs:30`); `fillRule` `evenodd` is even-odd, anything else nonzero; `hairline` draws a 1-point stroke in view space whatever the zoom; `clip` clips the node to that rect.
- A ghost item draws at `ghostOpacity ?? 0.5` (`annotation.tsx:852`); a draft item at `1.0`.
- Nodes are in unrotated page points. A ghost's frame may be turned (`Frame.rotation`, `crates/plugins/annotation-core/src/frame.rs:9-16`): rotate its nodes by `frame.rotation` degrees about the centre of `frame.box` before mapping to the view.
- Swift and Kotlin get the same surface. Names below are Swift; Kotlin uses the same names in Kotlin case, `StateFlow` for observed state, `suspend` for async.
- Swift tests never use `@testable import`. Test-only API is `@_spi(Testing) public`.
- Kotlin `compose`, `models` and `embedpdf` use `explicitApi()`; run `./gradlew :compose:apiDump :models:apiDump :embedpdf:apiDump` after public API changes. Update `platforms/apple/swift-api-coverage.json` and `platforms/android/kotlin-api-coverage.json` when their checkers flag the new API.
- Commit prefixes: `feat(annotation):` for the Rust crate, `feat(apple):`, `feat(android):`, `docs(apple):`, `docs(android):`. No attribution trailers.
- The public repo names no other projects, people or ticket ids (`agent-workflow.md`, "Commits, pull requests and release notes").

## Review Focus

1. An ink stroke committed, then a frame or more with neither the overlay nor the bitmap showing it, before the re-render lands. The model keeps a committed page's last draft items until that page's render revision moves. Test in Task 3 / Task 6.
2. A drawing cancelled (a pinch interrupts it, or `drafts.cancel()`). Nothing commits, so nothing is held: the stroke goes at once and never lingers. Test in Task 3 / Task 6.
3. A page turned 90 or 270 degrees, or the stage view rotated. The stroke lands under the finger, not mirrored or offset. Test in Task 4 / Task 7, on the transform.
4. A highlighter ink (`opacity` below 1, `blend` `multiply`). The overlay paints it at its opacity and blend once, so it looks the same before and after commit. Test in Task 1 on the exported paint, and by eye on device.
5. A page scrolled out and back in while an ink drawing waits for its next stroke. The draft shows again when the page reappears. Test in Task 3 / Task 6.

---

## Prerequisite (not committed)

Swift: `bash platforms/apple/build-xcframework.sh` once per checkout, and again after Tasks 1 and 2, so `EmbedPDFBindings/epdf_plugin_annotation.swift` gains the new types. Kotlin: `PROFILE=dev bash platforms/android/build-aar.sh` in the amd64 dev container, likewise.

---

## Rust

### Task 1: `overlay_items`

**Files:**
- Create: `crates/plugins/annotation/src/ffi/overlay.rs`
- Modify: `crates/plugins/annotation/src/ffi/mod.rs` (add `mod overlay;`, re-export its types, and list `listPageItems` as partly exported in the module doc's excluded-members list)
- Test: `crates/plugins/annotation/tests/ffi.rs`

**Interfaces:**
- Consumes: `Core::page_items_with_scenes(&Value, Option<ViewEnv>)` (`read/render.rs:132`), `epdf_annotation_core::scene::scene(&RenderItem)`, `page_json` (`ffi/mod.rs:91`), `epdf_ffi::{PageRef, Point, Rect}`.
- Produces, all `uniffi::Record` or `uniffi::Enum` in `epdf_plugin_annotation::ffi`:
  - `AnnotationViewEnv { zoom: f64, rotation: f64 }`
  - `enum AnnotationOverlaySource { Draft, Ghost }`
  - `AnnotationOverlayItem { id: String, source: AnnotationOverlaySource, frame: Rect, frame_rotation: f64, opacity: f64, nodes: Vec<AnnotationSceneNode> }`
  - `enum AnnotationSceneNode { Rect { rect: Rect, paint: AnnotationScenePaint, clip: Option<Rect> }, Ellipse { rect, paint, clip }, Line { a: Point, b: Point, paint, clip }, Poly { points: Vec<Point>, closed: bool, paint, clip }, Path { segments: Vec<AnnotationPathSegment>, paint, clip }, Text { at: Point, text: String, font_size: f64, font_family: Option<String>, rotation: f64, paint, clip } }`
  - `enum AnnotationPathSegment { MoveTo { to: Point }, LineTo { to: Point }, QuadTo { control: Point, to: Point }, CubicTo { control1: Point, control2: Point, to: Point }, Close }`
  - `AnnotationScenePaint { fill: Option<String>, stroke: Option<String>, width: Option<f64>, opacity: f64, dash: Vec<f64>, blend: Option<String>, line_cap: Option<String>, join: Option<String>, even_odd: bool, hairline: bool }`
  - `AnnotationDraftsHandle::overlay_items(&self, page: PageRef, view: AnnotationViewEnv) -> Result<Vec<AnnotationOverlayItem>, ViewerError>` (async, as the handle's other reads are)
  - `pub(crate) fn path_segments(d: &str) -> Option<Vec<AnnotationPathSegment>>`

- [ ] **Step 1: Write the failing tests** in `tests/ffi.rs`, over `handle_over(vec![])` (`tests/ffi.rs:272`).

`an_ink_stroke_being_drawn_is_one_draft_item_with_a_path`: activate `ink` on the interaction capability, send `down` at (100, 100) and `move` to (140, 120) and (180, 160) through `edit_pointer` (as `tests/behavior.rs:128-131` does), then `overlay_items(PageRef { page_object_number: 1 }, AnnotationViewEnv { zoom: 1.0, rotation: 0.0 })`. Assert one item, `source == Draft`, `opacity == 1.0`, every node is `Path` or `Poly`, the first segment of the first path is `MoveTo { to: Point { x: 100.0, y: 100.0 } }`, and the paint's `stroke` is the ink tool's colour.

`a_finished_stroke_leaves_no_overlay_item`: the same stroke, then `up` and `finish_ink_draft()`. Assert `overlay_items` is empty.

`a_drag_preview_is_a_ghost_at_its_opacity`: `preview_placement("free-text", page 1, (100,100), (300,160), None)` (as `tests/ffi.rs:995-1010` does). Assert one item, `source == Ghost`, `opacity == 0.5` unless the item carries `ghostOpacity`.

`a_markup_preview_is_a_draft_item`: `preview_markup("highlight", one page's quads, None)`. Assert one item, `source == Draft`, every node `Poly` with `closed == true`, paint `blend == Some("multiply")`.

`a_page_with_only_committed_annotations_has_no_overlay_items`: `handle_over(vec![square(…)])` (`tests/ffi.rs:32`), `refresh`, assert empty.

`path_segments_reads_each_command_and_refuses_others` (unit test in `overlay.rs`): `"M 1 2 L 3 4 Q 5 6 7 8 C 1 2 3 4 5 6 Z"` gives the five segments in order; `"M 1 2 A 1 1 0 0 1 3 4"` gives `None`; `"M 1,2 L3 4"` (comma and no space after the letter) parses.

- [ ] **Step 2: Run them to see them fail**

Run (container): `cargo test -p epdf-plugin-annotation --test ffi overlay` and `cargo test -p epdf-plugin-annotation --lib overlay`
Expected: compile errors naming `overlay_items` and `path_segments`.

- [ ] **Step 3: Implement**

`overlay_items` calls `page_items_with_scenes(&page_json(page), Some(ViewEnv { zoom, rotation }))`, keeps the items whose `source` is `draft` or `ghost`, deserialises each into `RenderItem`, and calls `scene(&item)`. The JSON loses the lent scene, so for an item whose `lentScene` entry is `{"$function": true}` call the `LentScene` from the second vector at the same index instead of `scene`. `frame` and `frame_rotation` come from `item.frame`; `opacity` is `item.ghost_opacity.unwrap_or(0.5)` for a ghost and `1.0` for a draft. A node whose path won't parse is dropped, not the whole item.

- [ ] **Step 4: Run them to see them pass**, then `cargo clippy -p epdf-plugin-annotation --all-targets -- -D warnings` and `cargo fmt -p epdf-plugin-annotation`.

- [ ] **Step 5: Commit** `crates/plugins/annotation/src/ffi/overlay.rs`, `crates/plugins/annotation/src/ffi/mod.rs`, `crates/plugins/annotation/tests/ffi.rs` with `feat(annotation): export draft and ghost draw lists over the FFI`.

### Task 2: `subscribe_overlay`

**Files:**
- Modify: `crates/plugins/annotation/src/ffi/overlay.rs`
- Test: `crates/plugins/annotation/tests/ffi.rs`

**Interfaces:**
- Consumes: `Core.cx.watch` (`crates/epdf-kernel/src/plugin.rs:951`, used at `crates/plugins/annotation/src/controller.rs:433`), `Subscription::pending` and `fill_until_end` as `AnnotationHandle::subscribe` uses them (`ffi/handle.rs:504-580`).
- Produces:
  - `#[uniffi::export(with_foreign)] pub trait AnnotationOverlayListener: Send + Sync { fn on_changed(&self, committed: Vec<PageRef>); fn on_end(&self); }`
  - `AnnotationDraftsHandle::subscribe_overlay(&self, listener: Arc<dyn AnnotationOverlayListener>) -> Arc<Subscription>`

`on_changed` fires after any store change that moves what `page_items_with_scenes` keys on (`ItemsKey`, `read/render.rs:30-31`): the model's `Rc`, the ghost pointer, the foreign placement. `committed` lists the pages whose create draft (`Draft::is_create()`) ended in this change while the page gained a record: the drawing became an annotation. A cancelled drawing gives `committed: []`.

- [ ] **Step 1: Write the failing tests**

`an_ink_stroke_reports_each_move_and_its_commit`: subscribe a recording listener, draw the Task 1 stroke, `up`, `finish_ink_draft()`. Assert at least three `on_changed` calls, every one before the last with `committed == []`, and the one after the finish with `committed == [PageRef { page_object_number: 1 }]`.

`a_cancelled_stroke_commits_nothing`: draw, then `drafts.cancel()`. Assert the last call has `committed == []`.

`closing_the_document_ends_the_overlay_subscription`: close, assert `on_end` once.

- [ ] **Step 2: Run them to see them fail** (`cargo test -p epdf-plugin-annotation --test ffi overlay`). Expected: `subscribe_overlay` not found.

- [ ] **Step 3: Implement.** Add a performance comment at the watch: the signal fires on every model change, a committed annotation elsewhere included, and the hosts re-read every visible page; a per-page key in the event would let them re-read one.

- [ ] **Step 4: Run them to see them pass**, clippy, fmt.

- [ ] **Step 5: Commit** both files with `feat(annotation): signal draft overlay changes and commits`.

---

## Swift

### Task 3: capability surface and `AnnotationOverlayModel`

**Files:**
- Modify: `platforms/apple/EmbedPDF/Sources/EmbedPDF/Plugins/Annotation.swift` (typealiases beside `AnnotationEvent`, `Annotation.swift:79-85`; members on `AnnotationDraftsCapability`, `Annotation.swift:824`)
- Create: `platforms/apple/EmbedPDF/Sources/EmbedPDFModels/AnnotationOverlayModel.swift`
- Test: `platforms/apple/EmbedPDF/Tests/EmbedPDFModelsTests/AnnotationOverlayModelTests.swift`

**Interfaces:**
- Consumes: Task 1 and 2 bindings; `EventRelay` as `AnnotationCapability.events` uses it (`Annotation.swift:510`, `:1366`); `StageReaderModel.renderRevision(for:)` (`StageReaderModel.swift:336`).
- Produces:
  - `AnnotationDraftsCapability.overlayItems(on page: PageRef, view: AnnotationViewEnv) async throws(PDFError) -> [AnnotationOverlayItem]`
  - `AnnotationDraftsCapability.overlayChanges: AsyncStream<[PageRef]>` (each element is `committed`)
  - `@MainActor @Observable public final class AnnotationOverlayModel`
  - `public init(drafts: AnnotationDraftsCapability, revision: @escaping @MainActor (PageRef) -> UInt64)`
  - `public func items(on page: PageRef) -> [AnnotationOverlayItem]`
  - `public func load(_ page: PageRef, view: AnnotationViewEnv) async`, `public func unload(_ page: PageRef)`
  - `public func start() async` (reads `overlayChanges` until it ends; re-reads every loaded page on each element)

Hold rule: when a re-read empties a page listed in that change's `committed`, keep the page's previous items and the revision `revision(page)` returned at that moment. `items(on:)` returns the held items while `revision(page)` still equals it, and the fresh (empty) list after. An `unload` drops the hold.

- [ ] **Step 1: Write the failing tests.** Open `annotation_kinds` with `ViewerConfig(render: RenderConfig(), interaction: true, stage: StageConfig(), annotation: "")` and drive the ink tool through a `StageReaderModel` as `StagePointerForwarderTests.aForwardedDragUnderTheInkToolCreatesInk` does (`Tests/EmbedPDFModelsTests/StagePointerForwarderTests.swift:59-80`).

`aStrokeBeingDrawnShowsOneDraftItem`: after down and two moves, `items(on: page)` has one item with `source == .draft` (wait with `expectObserved`).

`aCommittedStrokeIsHeldUntilThePageRerenders`: finish the ink draft; `items(on:)` still has the item; after `renderRevision(for:)` moves, it is empty.

`aCancelledStrokeGoesAtOnce`: `drafts.cancel()`; `items(on:)` is empty with no revision change.

`aPageLoadedAgainShowsTheWaitingDrawing`: draw, `up` (the ink waits for its next stroke), `unload`, `load`; one item again.

- [ ] **Step 2: Run them to see them fail** (host: `swift test --filter AnnotationOverlayModelTests` in `platforms/apple/EmbedPDF`). Expected: `AnnotationOverlayModel` not found.

- [ ] **Step 3: Implement.**

- [ ] **Step 4: Run them to see them pass.**

- [ ] **Step 5: Commit** the three files with `feat(apple): read draft overlay items into a per-document model`.

### Task 4: `AnnotationOverlay` view and reader wiring

**Files:**
- Modify: `platforms/apple/EmbedPDF/Sources/EmbedPDFModels/StageVisiblePage+Viewport.swift` (add the transform)
- Create: `platforms/apple/EmbedPDF/Sources/EmbedPDFUI/AnnotationOverlay.swift`
- Modify: `platforms/apple/EmbedPDF/Sources/EmbedPDFModels/PDFReaderModel.swift` (`Session` gains `public let overlay: AnnotationOverlayModel?`, built beside `form` at `PDFReaderModel.swift:376`, with `revision: reader.renderRevision(for:)`; `nil` without the annotation feature)
- Modify: `platforms/apple/EmbedPDF/Sources/EmbedPDFUI/PDFReaderView.swift` (`ReaderPageOverlay`, `PDFReaderView.swift:128-153`: the overlay goes above `FormLayer` and below the app's `overlay`)
- Test: `platforms/apple/EmbedPDF/Tests/EmbedPDFModelsTests/StageVisiblePageViewportTests.swift`, `platforms/apple/EmbedPDF/Tests/EmbedPDFUITests/AnnotationOverlayTests.swift`

**Interfaces:**
- Consumes: Task 3; `cssColor` (`SearchHighlightOverlay.swift:141`).
- Produces:
  - `StageVisiblePage.pageToLocal(info: PageInfo) -> CGAffineTransform`: maps unrotated page points to the overlay, agreeing with `localPoint(_:info:)` (`StageVisiblePage+Viewport.swift:57`).
  - `public struct AnnotationOverlay: View`, `public init(model: AnnotationOverlayModel, visiblePage: StageVisiblePage, info: PageInfo)`; it calls `load` in a `.task(id:)` keyed on the page and `AnnotationViewEnv(zoom: transform.zoom, rotation: transform.rotation)`, and `unload` on disappear. It takes no touches (`allowsHitTesting(false)`): the reader still forwards them to the hub.
  - `@_spi(Testing) public static func path(for node: AnnotationSceneNode) -> Path?` on `AnnotationOverlay`, in page points.

Drawing, per item: `context.opacity = item.opacity`; concatenate `pageToLocal`, then the frame turn about `frame`'s centre. Per node: `path(for:)`; fill, then stroke, per the Global Constraints paint rules; `blend` maps `multiply`, `screen`, `overlay`, `darken`, `lighten`, `color-dodge`, `color-burn`, `hard-light`, `soft-light`, `difference`, `exclusion`, `hue`, `saturation`, `color`, `luminosity` to `GraphicsContext.BlendMode`, anything else to `.normal`; a hairline's width is `1 / scale` where `scale` is `pageToLocal`'s x scale. Text draws with `context.draw(Text(…).font(.system(size: fontSize)))` at `at`, turned by `rotation`.

- [ ] **Step 1: Write the failing tests.** `pageToLocalAgreesWithLocalPointAtEachTurn`: for `transform.rotation` 0, 90, 180, 270, three page points map through `pageToLocal` to the same `CGPoint` as `localPoint(_:info:)` (within 0.001). `aPathNodeBecomesItsSegments`: a `.path` of `MoveTo`, `QuadTo`, `CubicTo`, `Close` gives a `Path` whose `boundingRect` matches the hand-computed one. `anEllipseNodeIsAnEllipseInItsRect`.

- [ ] **Step 2: Run them to see them fail.**

- [ ] **Step 3: Implement.** Add a performance comment where `Canvas` draws: every move re-reads the page's items across the FFI and repaints every node, and a long ink stroke grows by one path per sample; if a long stroke stutters, cache the `Path` per item id and rebuild only the item whose nodes changed.

- [ ] **Step 4: Run them to see them pass,** then run the demo on an iOS 17 simulator and draw with the ink, square, polygon and highlight tools on an upright and a turned page. Each draws under the finger as it moves and the committed annotation takes its place with no blink.

- [ ] **Step 5: Commit** with `feat(apple): draw annotations in progress over each page`.

---

## Kotlin

### Task 5: capability surface

**Files:**
- Modify: `platforms/android/embedpdf/embedpdf/src/main/kotlin/com/embedpdf/Annotation.kt` (members on `AnnotationDraftsCapability`; typealiases where the file's other binding types are aliased)
- Test: `platforms/android/embedpdf/embedpdf/src/test/kotlin/com/embedpdf/AnnotationOverlayTest.kt`

**Interfaces:**
- Produces: `suspend fun overlayItems(page: PageRef, view: AnnotationViewEnv): List<AnnotationOverlayItem>`, `val overlayChanges: Flow<List<PageRef>>` (built on `EventRelay.kt` as the annotation `events` flow is).

- [ ] **Step 1: Failing test** `aStrokeBeingDrawnIsOneDraftItem`, the Kotlin twin of Task 1's first test through the public capability.
- [ ] **Step 2: Run it to see it fail** (container: `bash platforms/android/build-aar.sh test`).
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run it to see it pass;** `./gradlew :embedpdf:apiDump`.
- [ ] **Step 5: Commit** with `feat(android): read draft overlay items from the annotation plugin`.

### Task 6: `AnnotationOverlayModel`

**Files:**
- Create: `platforms/android/embedpdf/models/src/main/kotlin/com/embedpdf/models/AnnotationOverlayModel.kt`
- Test: `platforms/android/embedpdf/models/src/test/kotlin/com/embedpdf/models/AnnotationOverlayModelTest.kt`

**Interfaces:**
- Consumes: Task 5; `StageReaderModel.renderRevision(page)` (`StageReaderModel.kt:396`).
- Produces: `public class AnnotationOverlayModel(drafts: AnnotationDraftsCapability, scope: CoroutineScope, revision: (PageRef) -> Long)` with `fun items(page: PageRef): StateFlow<List<AnnotationOverlayItem>>`, `suspend fun load(page: PageRef, view: AnnotationViewEnv)`, `fun unload(page: PageRef)`. The hold rule is Task 3's. `start` is implicit: the model collects `overlayChanges` in `scope` from construction, as `FormLayerModel` does.

- [ ] **Steps 1-5:** the four tests of Task 3 in Kotlin, red, implement, green, commit with `feat(android): read draft overlay items into a per-document model`.

### Task 7: `AnnotationOverlay` composable and reader wiring

**Files:**
- Modify: `platforms/android/embedpdf/models/src/main/kotlin/com/embedpdf/models/StageVisiblePageViewport.kt` (`pageToLocal(info): Matrix`, Compose `androidx.compose.ui.graphics.Matrix`)
- Create: `platforms/android/embedpdf/compose/src/main/kotlin/com/embedpdf/compose/AnnotationOverlay.kt`
- Modify: `platforms/android/embedpdf/models/src/main/kotlin/com/embedpdf/models/PdfReaderModel.kt` (session `overlay`, built beside `form` at `PdfReaderModel.kt:468`)
- Modify: `platforms/android/embedpdf/compose/src/main/kotlin/com/embedpdf/compose/PdfReader.kt` (above `FormLayer`, `PdfReader.kt:423`)
- Test: `platforms/android/embedpdf/models/src/test/kotlin/com/embedpdf/models/StageVisiblePageViewportTest.kt`, `platforms/android/embedpdf/compose/src/test/kotlin/com/embedpdf/compose/AnnotationOverlayTest.kt`

**Interfaces:** Task 4's, in Compose: `@Composable public fun AnnotationOverlay(model: AnnotationOverlayModel, page: StageVisiblePage, info: PageInfo, modifier: Modifier = Modifier)`, `internal fun pathFor(node: AnnotationSceneNode): Path?`. Colours through the internal `cssColor` (`SearchHighlightOverlay.kt:183`); blends to `androidx.compose.ui.graphics.BlendMode` by the Task 4 list; the overlay consumes no pointer input.

- [ ] **Steps 1-5:** Task 4's tests in Kotlin, red, implement (with the same performance comment), green; then the emulator check of Task 4 Step 4 on the demo in `platforms/android/embedpdf/samples`; `./gradlew :compose:apiDump :models:apiDump`; commit with `feat(android): draw annotations in progress over each page`.

---

## Task 8: docs and release notes

**Files:**
- Modify: `platforms/apple/EmbedPDF/Sources/EmbedPDFUI/EmbedPDFUI.docc/ReaderView.md:106-110` and `platforms/android/docs/compose-reader.md:161-165`, where each names the reader's layers: add the overlay above the form layer and below the app's page overlay.
- Create: `docs/releases/0.0.0-swift.17.md` and `docs/releases/0.0.0-android.11.md` if no later notes exist when this runs; otherwise add to the newest unreleased ones.

The notes say what changed for a reader: annotations show while they are drawn; `AnnotationOverlay` and `AnnotationOverlayModel` exist for a hand-built reader. They name the limit: selection handles and a live move or resize still show only after the re-render.

- [ ] **Step 1:** Write both. **Step 2:** `bash platforms/apple/docs.sh` (host) and `bash platforms/android/docs.sh` (container) build clean. **Step 3:** Commit with `docs(apple): …` and `docs(android): …`, one commit per platform.

---

## Out of scope

Selection outline and handles (`ChromeNode`, `crates/plugins/annotation-core/src/types.rs:1500`) and a live move, resize or rotate. During those gestures core marks the record `vector` (`appearance.rs:104-111`), so the overlay would have to draw it and the bitmap would have to leave it out, which needs render to skip one annotation. That is the next plan. .NET gets no overlay here.
