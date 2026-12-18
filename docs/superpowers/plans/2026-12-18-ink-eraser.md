# Ink eraser Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
>
> **Before starting, read [`docs/conventions/agent-workflow.md`](../../conventions/agent-workflow.md).** Agents without `superpowers:` skills follow its "Executing a plan" section.

**Goal:** Close [#94](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/94). An `ink-eraser` tool removes the part of an ink stroke the finger passes over, on `ink` and `ink-highlight` annotations alike. One erase gesture is one undo step, and the cut shows while the eraser moves. Swift, Kotlin, .NET and the browser get it from the Rust annotation plugin.

**Architecture:** The geometry is a new pure module in `epdf-annotation-core` (`src/erase.rs`). A new draft, `Draft::Erase`, holds the strokes left of each ink the eraser touched and the eraser's trail. A new message, `Message::ErasePointer`, grows the draft on `down` and `move` and turns it into record changes on `up`. Those changes come out of one `update` call, so `Core::commit_message` stages them as one change (`crates/plugins/annotation/src/services/store.rs:554`), which is one history step. While the gesture runs, each touched ink draws from its cut geometry as a `vector` item and the trail draws as a `draft` item. In the annotation plugin, an `ink-eraser` tool enables a new interaction tag, `annotation-erase`, which a new `EraseHandler` serves. The tool is added by a constructor option that the native host and the browser bridge turn on, not by the ported `default_tools()` table, so no TypeScript conformance vector changes.

**Tech Stack:** Rust (`epdf-annotation-core`, `epdf-plugin-annotation`, `epdf-viewer-host`), UniFFI, Swift Testing, Kotlin JUnit4, xUnit, the browser bridge in `packages/core-wasm`.

**Spec:** [#94](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/94) and the maintainer's decision recorded there: an `.inkEraser` tool in the Rust annotation plugin, so every platform gets it and an erase is one undo step. There is no TypeScript reference: nothing under `packages/plugin` erases.

**Based on:** `25b55dd5fd` on `feat/align-ios-94`. Line numbers are from there; find them again by symbol before editing.

## Decisions

These are recorded here so an executor doesn't reopen them. The ones marked "for the maintainer" are the plan's own choices and change scope if declined.

**Erase against the stored points, not the fitted curves.** A record stores `inkList`, one point list per path (`InkShape`, `crates/plugins/annotation-core/src/types.rs:138-143`). The plugin draws each path as cubics fitted to those points (`ink_curves_of`, `crates/plugins/annotation-core/src/shapes/points.rs:520-522`) at `INK_CURVE_TOLERANCE`, √2 points (`crates/plugins/annotation-core/src/ink_curves.rs:22`), and the fit keeps every point within the tolerance of the curve and the curve within the tolerance of the lines between the points (`crates/plugins/annotation-core/src/ink_curves.rs:1-15`). So the polyline and the drawn curve are never more than 1.42 points apart, well under any usable eraser half-width. The result has to be written back as `inkList` points anyway, and the engine fits it again to draw it, so erasing in point space is the only form that writes back exactly. The cost: a cut piece is fitted again on its own, so its curve near the cut end may bend differently from the old one, within the same 1.42 points.

**A split path stays in the same annotation.** A cut path becomes two paths in the annotation's `inkList`. An ink annotation already holds many paths (the pen joins strokes drawn within 800 ms into one, `crates/plugins/annotation/src/tools/definitions.rs:260-262`), so a split keeps the annotation's ref, author, dates, replies, group and drawing order, and writes one `annotations.update`. Two annotations would need a new object number, would leave the replies on one half, and would turn an erase into creates. The cost: the two halves select and move together afterwards. When every path of an annotation is erased, the annotation is deleted, the way `delete_selection` deletes it (`crates/plugins/annotation-core/src/update/selection_edits.rs:368-388`). An annotation the session may change but not delete (`can_delete` false, `crates/plugins/annotation/src/services/authority.rs:83-85`) is left whole when the cut would empty it.

**Where a path is cut.** A point of a path is erased when its distance to the eraser's swept segment is at most `reach = eraserWidth / 2 + strokeWidth / 2`, where `strokeWidth` is that annotation's own (anchored) width. Ink draws with round caps (`crates/plugins/annotation-core/src/scene.rs:432-445`), so the piece left ends with a cap that reaches exactly to the eraser's edge: the visible ink stops where the eraser was. A piece shorter than `ERASE_MIN_PIECE`, 0.5 points, is dropped, so a cut never leaves a stray dot. A one-point path (a dot) goes when its point is within `reach`.

**Width.** The eraser's diameter is its tool's `strokeWidth` default, in page points: 16 unless an app changes it. An app changes it with the tools' existing `updateDefaults` call on any platform, so no new FFI is needed. The trail draws in the tool's `color` and `opacity` defaults (`#9ca3af`, `0.5`). The cost of page points: at 4x zoom the eraser covers four times the screen distance it does at 1x. An app that wants a constant on-screen size sets the width again when the zoom changes.

**One undo step.** `update` returns every change of one message together: the patches come from `change_between` (`crates/plugins/annotation-core/src/update/mod.rs:45-51`) and the deletes are the transition's own effects. `commit_message` builds every effect into ops and stages them in one `stage` call (`crates/plugins/annotation/src/services/store.rs:479-602`). Nothing is written before `up`. The undo label is the one `label_of` gives the ops (`crates/plugins/annotation/src/services/staging.rs:154-182`): `annotation.update` when the gesture only cut, `annotation.change` when it also deleted. A label of its own (`annotation.erase`) would need a key in every i18n catalogue and is left out.

**Preview.** On the web every page item is drawn by the framework layer, and a `vector` item draws live instead of its baked picture (`packages/framework/react/src/annotation.tsx:830-845`). So a touched ink becomes `vector` while the gesture runs (`source_during_as`, `crates/plugins/annotation-core/src/appearance.rs:96-114`) and draws its cut geometry (`eff_geom_as`, `crates/plugins/annotation-core/src/view.rs:110-131`): the browser shows the real cut. The trail is a `draft` item, drawn as an ink being drawn, in the tool's look.

**For the maintainer: on Swift and Kotlin the preview is the trail, not the cut.** A native reader draws committed annotations in the page bitmap and draws only `draft` and `ghost` items over it (`crates/plugins/annotation/src/ffi/overlay.rs:1-7`). The bitmap can't leave one annotation out (`RenderPageOptions`, `crates/plugins/render/src/ffi.rs:78-100`), so the uncut stroke stays visible under the translucent trail until the commit re-renders the page. The trail covers the erased part of the centerline, and the stroke's own width may show past its edge. Showing the true cut natively needs a render that skips named annotations, plus the vector items of the touched inks in the overlay: an engine and render-plugin change and a page render at each gesture's start. That is a separate plan if wanted. .NET has no draft overlay today, so a .NET reader shows the result only after the commit.

**For the maintainer: the tool is a host built-in, not a `default_tools()` entry.** The TypeScript vectors print the built-in tool table: 11 `buildToolRegistry` function cases in `plugins/annotation-pure.json` and 7 tool lists in `plugins/annotation-api.json`, `plugins/annotation-tools.json` and `plugins/form-design.json` (counted with `zstd -dc` on `25b55dd5fd`). A new entry in `default_tools()` would fail all of them, and each would need a `divergences.json` `valueAt` entry holding both whole tool lists, stale again at every upstream catch-up that adds a tool. Instead `annotation_plugin_with(config, AnnotationPluginOptions { ink_eraser: true })` applies the eraser's definition after the built-ins and before the app's `tools` entries. `epdf-viewer-host` turns it on for Swift, Kotlin and .NET; the browser bridge turns it on through the `annotation-live` adapter. The cost: a Rust host that calls `annotation_plugin` directly has no eraser unless it asks, and the conformance replay never sees the tool, so Rust tests are its only check. The browser also lists one tool the TypeScript viewer doesn't; the reference chrome under `packages/**` gets no eraser button, since that would change the reference.

**Gesture rules.** The eraser acts on the page the gesture starts on. It touches records painted on that page (`painted_records`, `crates/plugins/annotation-core/src/hit.rs:38`) whose subtype is `ink`, whatever their intent, that the session may update (`can_update`, `crates/plugins/annotation/src/services/authority.rs:46-48`), and that no one else has engaged (`engaged_ids_on`, as `edit_pointer` passes them, `crates/plugins/annotation/src/write/pointer.rs:60`). The plugin works out those ids on `down` and passes them in the message; the core never asks about permissions. A record forgotten mid-gesture (deleted elsewhere) ends the whole gesture with nothing written, as a forgotten record ends a move (`forget`, `crates/plugins/annotation-core/src/update/session.rs:68-90`). A record changed elsewhere mid-gesture is left out of the write: the draft keeps the shape each cut started from and `up` skips a record whose shape is no longer that one. A cancel, a pinch taking over, or a tool change drops the cut and writes nothing.

## Global Constraints

- Follow `docs/conventions/agent-workflow.md`. Rust, Kotlin, .NET and every `node`, `pnpm` or `npx` command run in the dev container; Kotlin in the linux/amd64 image. Swift and `xcodebuild` run on the Mac host. Python checks under `scripts/` may run on the host with `python3 -I`.
- No behavior change under `packages/**` except `packages/core-wasm`, which is this port's own bridge. `default_tools()` (`crates/plugins/annotation/src/tools/definitions.rs:223-313`) stays the port of the TypeScript table: its test still counts 24 tools (`crates/plugins/annotation/src/tools/definitions.rs:535-541`).
- Every vector replays unchanged. If `replay:check` reports any case that differs, stop and ask: it means the eraser leaked into a path the TypeScript drives.
- New `Core` methods are `pub(crate)`, so `scripts/check-api-coverage.py`'s Rust inventory (`scripts/check-api-coverage.py:24-48` reads `pub fn` on `Core` and capability impls) doesn't grow. A new public capability method needs an inventory entry in all three manifests; Task 11 checks.
- Format with `cargo fmt -p <crate>`; clippy with `-- -D warnings`. Swift tests never use `@testable import`.
- Comments follow `docs/conventions/comments.md`: present tense, no plan or issue vocabulary, no dates. Leave an inline perf comment where a cost is left unfixed (Tasks 2 and 4 name two).
- Commit by explicit path, one commit per task, prefixes `feat(annotation-core):`, `feat(annotation):`, `feat(viewer-host):`, `feat(core-wasm):`, `feat(apple):`, `feat(android):`, `feat(dotnet):`, `test(...)`, `docs(...)`. No AI attribution. No push, merge or issue comment without the maintainer's approval. Never `git stash`.
- The repository is public: no names of downstream apps, people or external tickets anywhere.
- No release notes in this plan; the coordinator writes them. A changeset is due only for `packages/core-wasm` (Task 6), per `.agents/skills/embedpdf-changesets/SKILL.md`.
- No em dashes in prose. Every line number carries its file path.

### Commands

Rust, in the container:

```bash
cargo test -p epdf-annotation-core
cargo test -p epdf-plugin-annotation
cargo test -p epdf-viewer-host
cargo clippy -p epdf-annotation-core -p epdf-plugin-annotation -p epdf-viewer-host --all-targets -- -D warnings
pnpm --filter @embedpdf/tooling-plugin-conformance run replay:check
pnpm --filter @embedpdf/tooling-plugin-conformance run vectors:check
```

Swift, on the host. The pinned engine has no eraser, so build the engine from this tree once after Task 6 and again after any later Rust change, and prefix `xcodebuild` with `EMBEDPDF_LOCAL_ENGINE=1` as `docs/superpowers/plans/2026-12-16-ios-form-touch.md` ("Engine") describes:

```bash
bash platforms/apple/build-xcframework.sh
cd platforms/apple/EmbedPDF
EMBEDPDF_LOCAL_ENGINE=1 xcodebuild test -scheme EmbedPDF-Package -destination "platform=iOS Simulator,id=$SIM" \
  -only-testing:EmbedPDFTests/WireValueTests -only-testing:EmbedPDFTests/InkEraserTests \
  -only-testing:EmbedPDFModelsTests/AnnotationOverlayModelTests
```

Kotlin, in the amd64 container: `PROFILE=dev bash platforms/android/build-aar.sh` once, then `bash platforms/android/build-aar.sh test`. .NET, in the container: `bash platforms/dotnet/build-viewer-host.sh`, then `dotnet test platforms/dotnet/EmbedPDF.sln`.

## Review Focus

1. A stroke crossed in the middle. Expected: one `annotations.update` whose `inkList` holds the two pieces, the rest of the annotation untouched, and no create. Pinned in Task 2 (`releasing_the_eraser_writes_the_split_path_as_one_patch`) and Task 4 (`one_erase_over_two_inks_is_one_write`).
2. One gesture that splits one ink and empties another. Expected: one staged change with an update and a delete, undone by one `undo`. Pinned in Task 4 and on Swift in Task 8 (`oneEraseIsOneUndoStep`).
3. A turned ink (`rotation` 30). Expected: the pieces left are drawn exactly where they were (within 1e-9 points), though the annotation's bounds and so its turning pivot moved. Pinned in Task 1 (`a_turned_ink_keeps_its_pieces_where_they_are_drawn`).
4. A highlighter (`ink-highlight`, width 14) and an eraser of width 16. Expected: the cut reaches 15 points from the eraser's path, so the highlighter's round end stops at the eraser's edge. Pinned in Task 2.
5. A locked ink, an ink another session has engaged, and an ink the session may change but not delete. Expected: the first two are untouched; the third keeps its last path. Pinned in Task 4.
6. An ink deleted elsewhere mid-gesture, and one changed elsewhere mid-gesture. Expected: the first ends the gesture with nothing written; the second is left out of the write. Pinned in Task 2 and Task 4.
7. An ink waiting for its next stroke when the eraser goes down. Expected: the waiting drawing becomes an annotation first (`drops_waiting_ink`, `crates/plugins/annotation-core/src/update/draw.rs:374-392`), and the eraser can then erase it. Pinned in Task 4.
8. Swift and Kotlin: the trail stays drawn after `up` until the page's bitmap shows the cut. Expected: `on_changed` names the page in `committed`, which keeps the last draft items until the render revision moves. Pinned in Task 5 and Task 8.
9. The conformance replay. Expected: no vector changes and no new ledger observation. Checked in Task 7.

---

## Rust

### Task 1: The cut, in `epdf-annotation-core`

**Files:**
- Create: `crates/plugins/annotation-core/src/erase.rs`
- Modify: `crates/plugins/annotation-core/src/lib.rs` (add `pub mod erase;`)

**Interfaces:**
- Consumes: `Point` (`types.rs`), `InkShape`, `Shape`, `drawn_strokes_of` (`crates/plugins/annotation-core/src/shapes/points.rs:246-255`), `points_middle_of` (`crates/plugins/annotation-core/src/shapes/points.rs:270-272`), `upright_point_of` (`crates/plugins/annotation-core/src/shapes/points.rs:238-243`).
- Produces:
  - `pub const ERASE_MIN_PIECE: f64 = 0.5;`
  - `pub fn erase_path(path: &[Point], from: Point, to: Point, reach: f64) -> Option<Vec<Vec<Point>>>`: `None` when nothing is within `reach` of the segment `from`-`to` (the caller keeps the path as it is, by `Rc`), else the pieces left, possibly none. `reach` that is not a positive finite number erases nothing.
  - `pub fn ink_with_drawn_paths(shape: &InkShape, drawn: Vec<Vec<Point>>) -> InkShape`: the shape whose paths draw at `drawn`, its `rotation` kept.

- [x] **Step 1: Write the failing unit tests** in a `#[cfg(test)] mod tests` at the end of `erase.rs`, with `fn p(x: f64, y: f64) -> Point`. Each asserts the exact pieces.

`the_eraser_missing_a_path_leaves_it`: path `[p(0,0), p(100,0)]`, from `p(50,30)` to `p(60,30)`, reach 10. Expected `None`.

`crossing_the_middle_splits_a_path_in_two`: path `[p(0,0), p(100,0)]`, from `p(50,-20)` to `p(50,20)`, reach 5. Expected `Some([[p(0,0), p(45,0)], [p(55,0), p(100,0)]])`.

`a_cut_keeps_every_point_outside_it`: path `[p(0,0), p(20,0), p(40,0), p(60,0), p(80,0)]`, a vertical sweep at x 40, reach 5. Expected `[[p(0,0), p(20,0), p(35,0)], [p(45,0), p(60,0), p(80,0)]]`.

`erasing_an_end_shortens_the_path`: the same two-point path, a vertical sweep at x 0, reach 5. Expected `[[p(5,0), p(100,0)]]`.

`sweeping_along_a_path_removes_the_length_swept`: from `p(30,0)` to `p(70,0)`, reach 5. Expected `[[p(0,0), p(25,0)], [p(75,0), p(100,0)]]`.

`a_tap_erases_a_disc`: from and to both `p(50,0)`, reach 5. Expected `[[p(0,0), p(45,0)], [p(55,0), p(100,0)]]`.

`a_path_inside_the_eraser_is_gone`: path `[p(0,0), p(4,0)]`, tap at `p(2,0)`, reach 5. Expected `Some([])`.

`a_sliver_left_by_a_cut_is_dropped`: path `[p(0,0), p(10,0)]`, tap at `p(5,0)`, reach 4.8. Both pieces are 0.2 points long. Expected `Some([])`.

`a_dot_under_the_eraser_goes_and_one_beside_it_stays`: path `[p(10,10)]`, a tap at `p(12,10)` with reach 3 gives `Some([])`; at `p(20,10)` gives `None`.

`a_bad_reach_erases_nothing`: reach `0.0`, `-1.0` and `f64::NAN` each give `None` for the crossing of the second test.

`a_turned_ink_keeps_its_pieces_where_they_are_drawn`: an `InkShape` with paths `[[p(0,0), p(100,0), p(100,50)]]` and `rotation: 30.0`. Take `drawn_strokes_of`, erase its first path with a tap at its first drawn point, reach 20, then `ink_with_drawn_paths`. Assert that `drawn_strokes_of` of the result equals the pieces erased, point by point within 1e-9, and that `rotation` is still 30.

- [x] **Step 2: Run them to see them fail.** Run: `cargo test -p epdf-annotation-core --lib erase`. Expected: compile errors naming `erase_path` and `ink_with_drawn_paths`.

- [x] **Step 3: Implement `erase_path`.** For each segment of the path, intersect it with the capsule of radius `reach` around `from`-`to` (exact: the parameter interval inside either end disc, by the quadratic, and inside the rectangle between them, by clipping; the capsule is convex, so the union is one interval). A distance equal to `reach` counts as inside. Walk the path keeping runs outside the capsule; a run starts or ends at the interpolated crossing, and keeps every original point between. Drop runs shorter than `ERASE_MIN_PIECE` or with fewer than two distinct points. Return `None` when no segment and no lone point is inside, so an untouched path is never copied.

- [x] **Step 4: Implement `ink_with_drawn_paths`.** With `rotation` 0 or NaN the drawn paths are the paths. Otherwise turn each drawn point back with the old shape's turn (`upright_point_of`), giving points `q`. The turn's pivot is the centre of the upright bounds (`points_middle_of`), and that centre moves when points go, so translate every `q` by `(R - I)(c' - c)`, where `R` turns by `rotation`, `c` is the old shape's middle and `c'` the middle of the `q`s. Then the pieces draw where they were. Comment the formula in one line.

- [x] **Step 5: Run the tests to see them pass**, then `cargo clippy -p epdf-annotation-core --all-targets -- -D warnings` and `cargo fmt -p epdf-annotation-core`.

- [x] **Step 6: Commit** `crates/plugins/annotation-core/src/erase.rs` and `crates/plugins/annotation-core/src/lib.rs`: `feat(annotation-core): cut an ink path where an eraser sweeps over it`.

---

### Task 2: `Draft::Erase` and `Message::ErasePointer`

**Files:**
- Modify: `crates/plugins/annotation-core/src/types.rs` (the `Draft` enum at `crates/plugins/annotation-core/src/types.rs:697-712`, `Draft::page` at `:731-742`, `Draft::ids` at `:745-755`, `Message` at `:1860`, `Message::read` near `:2001`)
- Create: `crates/plugins/annotation-core/src/update/erase.rs`
- Modify: `crates/plugins/annotation-core/src/update/mod.rs` (`pub mod erase;`, the `transition` arm near `crates/plugins/annotation-core/src/update/mod.rs:133`)
- Modify: `crates/plugins/annotation-core/src/harness.rs` only if its exhaustive matches over `Draft` or `Message` stop compiling (add an arm that refuses, since no vector holds either)
- Test: `crates/plugins/annotation-core/tests/erase.rs` (new; reuse the record and model helpers of `crates/plugins/annotation-core/tests/behavior.rs`, copied, not imported)

**Interfaces:**
- Produces:
  - `js_object! pub struct EraseCut { "base" => pub base: Shape, "paths" => pub paths: Vec<Rc<Vec<Point>>> }`: the shape the cut started from, and its drawn paths left.
  - `js_object! pub struct EraseDraft { "preset" => pub preset: String, "page" => pub page: PageRef, "width" => pub width: f64, "trail" => pub trail: Rc<Vec<Point>>, "targets" => pub targets: Vec<Id>, "deletable" => pub deletable: Vec<Id>, "cuts" => pub cuts: Record<EraseCut>, "view" => pub view: Option<ViewEnv> }`
  - `Draft::Erase(EraseDraft)`, kind `"erase"`. `is_create()` stays false; `page()` returns its page; `ids()` returns the keys of `cuts`.
  - `Message::ErasePointer { phase: Phase, preset: String, width: f64, targets: Vec<Id>, deletable: Vec<Id>, input: PointerInput }`, read from `{"type": "erasePointer", ...}` too, so tests can send it as JSON.
  - `pub fn erase_pointer(model: &Model, message: ...) -> CoreResult<(Model, Vec<Effect>)>` in `update/erase.rs`.
  - `new_records_at_most` (`crates/plugins/annotation-core/src/update/mod.rs:54-63`) answers 0 for it: an erase creates nothing.

- [x] **Step 1: Write the failing tests** in `tests/erase.rs`. Each builds a model with one page, sends JSON messages through `update`, and reads `UpdateResult`.

`an_eraser_down_on_an_ink_holds_its_cut_and_writes_nothing`: an ink with path `[(0,0),(100,0)]`, width 2; `down` at (50,0) with width 16 and the ink in `targets`. Expected: no effects, the draft is `erase`, its cut of the ink holds two paths, and `trail` is `[(50,0)]`.

`releasing_the_eraser_writes_the_split_path_as_one_patch`: `down` at (50,-20), `move` to (50,20), `up`. Expected: one `Patch` effect for the ink whose `inkList` is `[[(0,0),(41,0)], [(59,0),(100,0)]]` (reach 8 + 1), no `Create`, no draft after.

`erasing_every_path_deletes_the_annotation`: an ink with two short paths both under one sweep. Expected: one `Delete` effect, the record gone from the model.

`one_gesture_over_two_inks_returns_both_changes`: one ink split, one emptied, in one sweep. Expected: one `Patch` and one `Delete` from the single `up`.

`a_highlighter_is_cut_at_its_own_half_width`: an `ink-highlight` ink of width 14 crossed by an eraser of width 16. Expected pieces end 15 points from the sweep.

`only_ink_in_the_targets_is_erased`: a square, a polyline and an ink not in `targets` under the sweep. Expected: no effects.

`an_ink_that_may_not_be_deleted_keeps_its_last_path`: an ink in `targets` but not in `deletable`, wholly swept. Expected: no effects, and no cut shown for it in the draft.

`an_ink_changed_mid_gesture_is_left_out`: after `move`, replace the ink's record with one whose path moved by (0,5) (as the remote-update helpers in `tests/behavior.rs` do). `up`. Expected: no effect for it.

`a_forgotten_ink_ends_the_gesture`: after `move`, send `forget` with the ink's id. Expected: no draft; the following `up` writes nothing.

`cancel_drops_the_cut`: `down`, `move`, `cancel`. Expected: no draft, no effects.

`an_ink_on_another_page_is_untouched`: the ink on page 2, the gesture on page 1. Expected: no cut.

- [x] **Step 2: Run them to see them fail.** Run: `cargo test -p epdf-annotation-core --test erase`. Expected: the JSON `erasePointer` is refused by `Message::read`, or the types are missing.

- [x] **Step 3: Implement.** On `down`, start a draft (replacing any other) with `trail` `[point]` and the targets that are ink records painted on the page, and cut them with a tap. On `move`, push the point to `trail` and cut every target's paths with the segment from the last trail point; the first cut of a record stores `base` from `shape_of` and works on its drawn paths, through `anchored_geom` with the draft's `view`, as `commit_view_gesture` does (`crates/plugins/annotation-core/src/update/changes.rs:36-47`). A record not in `deletable` whose cut would be empty keeps no cut. On `up`, for each cut in the model's `order`: skip it when `shape_of(record)` no longer equals `base` (`geom_equal`); delete it, with its link children as `delete_selection` does, when no path is left; otherwise `with_shape` the record with `ink_with_drawn_paths`, unanchored back. Clear the draft. Add the perf comment at the `move` cut: every target's paths are tested against each new segment; a page with thousands of ink points pays that per pointer sample, and a bounding box per path kept in the draft would skip the far ones.

- [x] **Step 4: Run the tests to see them pass**, then `cargo test -p epdf-annotation-core` (the vectors in `tests/conformance.rs` must still pass), clippy and fmt.

- [x] **Step 5: Commit** the files above: `feat(annotation-core): an erase gesture cuts the ink it crosses and writes the cuts on release`.

---

### Task 3: The cut and the trail as page items

**Files:**
- Modify: `crates/plugins/annotation-core/src/view.rs` (`eff_geom_as` at `crates/plugins/annotation-core/src/view.rs:110-131`, the `page_items` record loop at `:294-371`, the in-progress draft match at `:419-470`)
- Modify: `crates/plugins/annotation-core/src/appearance.rs` (`source_during_as` at `crates/plugins/annotation-core/src/appearance.rs:96-114`)
- Test: `crates/plugins/annotation-core/tests/erase.rs`

**Interfaces:**
- Produces: while an `Erase` draft is on the page, a cut ink's item has `source` `vector` and an ink geometry of its cut paths; an ink whose cut is empty has no item; and one item `DRAFT_ID`, subtype `ink`, geometry `InkShape { ink_list: [trail], drawing: Some(true) }`, styled by `tool_annotation(model, "ink", Some(&d.preset))` with `strokeWidth` set to the draft's width, `source` `draft`.

- [x] **Step 1: Write the failing tests.**

`the_erase_draft_draws_the_cut_live`: Task 2's split, before `up`. `page_items` on page 1. Expected: the ink's item has `source` `vector` and two paths in its geometry.

`an_emptied_ink_draws_nothing_while_the_eraser_is_down`: Expected: no item with the emptied ink's id.

`the_trail_is_a_draft_item_in_the_tool_look`: set the preset `ink-eraser` defaults to `{ "strokeWidth": 16, "color": "#9ca3af", "opacity": 0.5 }` with `setDefaults`, then `down` and `move`. Expected: one item with `DRAFT_ID`, `source` `draft`, style width 16 and colour `#9ca3af`, geometry with one path of two points and `drawing` true.

`after_release_nothing_is_vector_or_draft`: after `up`, no item has `source` `draft`, and the ink's source is what it was before the gesture.

- [x] **Step 2: Run them to see them fail** (`cargo test -p epdf-annotation-core --test erase`). Expected: the ink item is `baked` and there is no draft item.

- [x] **Step 3: Implement.** `source_during_as` answers `Vector` for an id in an `Erase` draft's `cuts`. `eff_geom_as` answers the cut's paths, as upright ink (`ink_with_drawn_paths`), for such an id. `page_items` skips an id whose cut is empty. The trail joins the `in_progress` match beside `CreateInk`.

- [x] **Step 4: Run the tests to see them pass**, the whole crate's tests, clippy, fmt.

- [x] **Step 5: Commit**: `feat(annotation-core): an ink under the eraser draws its cut, and the eraser draws its trail`.

---

### Task 4: The `ink-eraser` tool and its handler

**Files:**
- Modify: `crates/plugins/annotation/src/tools/definitions.rs` (add `ink_eraser_tool()` after `default_tools()`; `tool_touch_of` at `crates/plugins/annotation/src/tools/definitions.rs:104-110`)
- Modify: `crates/plugins/annotation/src/lib.rs` (`AnnotationPluginOptions`, `annotation_plugin_with` beside `annotation_plugin` at `crates/plugins/annotation/src/lib.rs:78-93`)
- Modify: `crates/plugins/annotation/src/tools/registry.rs` (`create_tool_registry` at `crates/plugins/annotation/src/tools/registry.rs:72-85`)
- Modify: `crates/plugins/annotation/src/write/pointer.rs` (`Core::erase_pointer` after `create_pointer`, `crates/plugins/annotation/src/write/pointer.rs:113-266`)
- Modify: `crates/plugins/annotation/src/tools/handlers.rs` (`EraseHandler`; `create_handlers` at `crates/plugins/annotation/src/tools/handlers.rs:487-513`)
- Modify: `crates/plugins/annotation/src/host_contract.rs` (`ANNOTATION_ERASE_PRIORITY`, beside `crates/plugins/annotation/src/host_contract.rs:17-21`)
- Modify: `crates/plugins/annotation/src/connect.rs` (tool and handler registration, `crates/plugins/annotation/src/connect.rs:36-57`)
- Modify: `crates/plugins/annotation/src/services/authority.rs` (`can_modify_now` beside `can_create_now`, `crates/plugins/annotation/src/services/authority.rs:27-32`)
- Test: `crates/plugins/annotation/tests/erase.rs` (new; copy the `kernel_over` helper of `crates/plugins/annotation/tests/behavior.rs:81-118`, building with `annotation_plugin_with`)

**Interfaces:**
- Produces:
  - `pub fn ink_eraser_tool() -> Value`: `{ "id": "ink-eraser", "subtype": "ink", "preset": "ink-eraser", "cursor": "crosshair", "enables": ["annotation-erase"], "defaults": { "strokeWidth": 16, "color": "#9ca3af", "opacity": 0.5 } }`. Its doc comment says it is not part of the ported table and why.
  - `#[derive(Clone, Copy, Debug, Default)] pub struct AnnotationPluginOptions { pub ink_eraser: bool }` and `pub fn annotation_plugin_with(config: Option<Value>, options: AnnotationPluginOptions) -> AnyPlugin`. `annotation_plugin(config)` is `annotation_plugin_with(config, Default::default())`.
  - `tool_touch_of` answers `Draw` for `annotation-erase` too.
  - `pub(crate) fn erase_pointer(&self, phase: &str, page: &Value, point: Point, zoom: Option<f64>, rotation: Option<f64>) -> Result<(), Error>`.
  - `ANNOTATION_ERASE_PRIORITY: f64 = 55.0` (the draw handler's; no tool enables both tags).

- [x] **Step 1: Write the failing tests** in `tests/erase.rs`. Drive the eraser through the hub: `activate_tool("ink-eraser")`, then `InteractionCapability::dispatch_pointer` (`crates/plugins/interaction/src/controller.rs:623`) with touch samples on page 1, as `platforms/android/embedpdf/embedpdf/src/test/kotlin/com/embedpdf/AnnotationOverlayTest.kt:12-18` builds them.

`the_eraser_is_a_tool_only_when_the_plugin_is_built_with_it`: with `annotation_plugin(None)`, the hub has no `ink-eraser`; with the option, it has one whose `enables` is `{annotation-erase}` and `touch` is `Draw`, and the annotation tools list it last of the built-ins.

`an_apps_tools_entry_changes_the_eraser`: settings `{"tools": [{"id": "ink-eraser", "defaults": {"strokeWidth": 30}}]}`. Expected: the tool's defaults read width 30.

`one_erase_over_two_inks_is_one_write`: two inks listed, one crossed in the middle, one wholly swept. Expected: after `up` and `rt::run_until_stalled()`, exactly one fake-engine call with `path` `apply` since the gesture began (as `crates/plugins/annotation/tests/behavior.rs:246-252` counts them), and its ops are one `annotations.update` with two paths in `inkList` and one `annotations.delete`.

`moving_the_eraser_writes_nothing`: `down` and two `move`s. Expected: no `apply` call.

`a_locked_ink_is_not_erased` and `an_engaged_ink_is_not_erased`: Expected: no `apply` call.

`an_ink_that_may_not_be_deleted_keeps_its_last_path`: an ink whose `blockers_of` is not empty (`crates/plugins/annotation/src/services/authority.rs:55-80`). Expected: no `apply` call.

`a_session_that_may_not_modify_cannot_use_the_eraser`: security without `doc.annotate.modify`. Expected: the hub reports the tool not usable, and a gesture writes nothing.

`an_ink_deleted_mid_gesture_ends_it`: emit a remote delete between `move` and `up`, as `crates/plugins/annotation/tests/behavior.rs:233-253` does. Expected: no `apply` call.

`a_waiting_pen_drawing_is_kept_and_can_be_erased`: draw with `ink`, lift, switch to `ink-eraser`, erase across the new stroke. Expected: two `apply` calls, the create and then the erase's update.

`changing_tools_mid_gesture_writes_nothing`: `down`, `move`, activate `ink`. Expected: no draft, no `apply` call.

- [x] **Step 2: Run them to see them fail** (`cargo test -p epdf-plugin-annotation --test erase`). Expected: `annotation_plugin_with` not found.

- [x] **Step 3: Implement.** The plugin keeps the options in its state. `create_tool_registry` builds from `ink_eraser_tool()` followed by the settings' `tools` when the option is on, so an app's entry for `ink-eraser` changes it (`apply_tool`, `crates/plugins/annotation/src/tools/definitions.rs:483-515`). In `connect.rs`, a tool that enables `annotation-erase` gets `can_modify_now` (`doc.annotate.modify`, as `create_pointer` asks for a capture tool, `crates/plugins/annotation/src/write/pointer.rs:125-129`) as its `can_use`, and the erase handler registers only when the option is on, so a plugin built without it registers what it does today. `erase_pointer` returns at once without the permission; on `down` it lists the ink records on the page that pass `can_update` and are not in `engaged_ids_on`, and the subset that passes `can_delete`; it reads the width from the tool's `strokeWidth` default (`defaults_for`); then commits `Message::ErasePointer` with `commit_message`. `EraseHandler` follows `DrawHandler` (`crates/plugins/annotation/src/tools/handlers.rs:359-484`): it keeps the gesture's page, sends `down`, `move` and `up` with the sample's zoom and rotation (`view_of`, `crates/plugins/annotation/src/tools/handlers.rs:46-53`), and `core.cancel()` on cancel. Add the perf comment at the `down` scan: `can_delete` walks the page's records for each ink (`blockers_of`), so the scan is quadratic in the page's annotations; it runs once per gesture.

- [x] **Step 4: Run the tests to see them pass**, then `cargo test -p epdf-plugin-annotation` (its `tests/conformance.rs` included), clippy, fmt.

- [x] **Step 5: Commit**: `feat(annotation): an ink-eraser tool, on when the plugin is built with it`.

---

### Task 5: The native overlay keeps the trail until the page redraws

**Files:**
- Modify: `crates/plugins/annotation/src/ffi/overlay.rs` (`Armed`, `create_page`, `committed` at `crates/plugins/annotation/src/ffi/overlay.rs:266-326`; the `on_changed` doc at `:229-233`)
- Test: `crates/plugins/annotation/tests/ffi.rs` (a `handle_over` variant built with `annotation_plugin_with`, beside `crates/plugins/annotation/tests/ffi.rs:272-286`)

**Interfaces:**
- Produces: `on_changed(committed)` also names the page of an `Erase` draft that ended in a change that wrote a record of that page. A cancelled erase names nothing.

- [x] **Step 1: Write the failing tests.**

`an_erase_in_progress_is_one_draft_item`: an ink listed, the eraser down and moved over it. `overlay_items` gives one item, `Draft`, whose nodes are `Poly` or `Path` and whose paint `stroke` is `#9ca3af`. The cut ink is not in the list.

`releasing_the_eraser_names_its_page`: with a recording `AnnotationOverlayListener`, `up`. Expected: the last `on_changed` has `committed == [PageRef { page_object_number: 1 }]`.

`a_cancelled_erase_names_no_page`: `down`, `move`, cancel. Expected: the last call has `committed == []`.

- [x] **Step 2: Run them to see them fail** (`cargo test -p epdf-plugin-annotation --test ffi erase`). Expected: the second test sees `committed == []`.

- [x] **Step 3: Implement.** Arm on an `Erase` draft as on a create draft, keeping the page's records by `Rc`; when the draft ends, the page counts as committed if a record it held is gone or is no longer the same `Rc`. Rewrite the `on_changed` doc to say a finished erase names its page too.

- [x] **Step 4: Run the tests to see them pass**, the crate's tests, clippy, fmt.

- [x] **Step 5: Commit**: `feat(annotation): a native overlay keeps an erase's trail until its page redraws`.

---

### Task 6: The native host and the browser turn the eraser on

**Files:**
- Modify: `crates/epdf-viewer-host/src/session.rs` (`crates/epdf-viewer-host/src/session.rs:118-127`)
- Modify: `crates/plugins/annotation/src/harness/mod.rs` (the `annotation-live` factory at `crates/plugins/annotation/src/harness/mod.rs:682-697`)
- Modify: `packages/core-wasm/src/plugins.ts` (`annotationPlugin` at `packages/core-wasm/src/plugins.ts:136-137`)
- Create: `.changeset/<name>.md` for `@embedpdf/core-wasm`, per `.agents/skills/embedpdf-changesets/SKILL.md`
- Test: `crates/epdf-viewer-host/tests/plugin_parity.rs`; `packages/core-wasm/test/annotation.integration.test.ts`

**Interfaces:**
- Produces: every viewer `epdf-viewer-host` builds with `annotation` set has `ink-eraser`. The `annotation-live` adapter reads a top-level `inkEraser: true` from its config, removes it before the rest becomes the plugin's settings, and builds with `annotation_plugin_with`. `annotationPlugin` in the bridge sends `inkEraser: true`.

- [x] **Step 1: Write the failing tests.** In `plugin_parity.rs`, `the_annotation_plugin_has_the_ink_eraser`: open with `annotation: Some(String::new())` and `interaction: true` (as `opened`, `crates/epdf-viewer-host/tests/plugin_parity.rs:17-24`), and assert the interaction tools include `ink-eraser`. In the core-wasm integration test, after the kernel opens a document, assert the annotation tools include `ink-eraser` and that `settings` holds no `inkEraser` member.

- [x] **Step 2: Run them to see them fail.** `cargo test -p epdf-viewer-host --test plugin_parity eraser`; in the container, rebuild the wasm payload (`pnpm --filter @embedpdf/core-wasm build:wasm`) and run `pnpm --filter @embedpdf/core-wasm test:wasm`. Expected: no `ink-eraser`.

- [x] **Step 3: Implement** the three changes and write the changeset (a minor bump: "The browser bridge's annotation plugin has the `ink-eraser` tool."). Done without the changeset: `@embedpdf/core-wasm` is `"private": true`, and the changesets skill skips private packages.

- [x] **Step 4: Run** both suites again; expected pass. Run the whole `packages/core-wasm` suite: nothing else may change.

- [x] **Step 5: Commit** the five files: `feat(viewer-host,core-wasm): the native host and the browser bridge build the annotation plugin with the ink eraser`.

---

### Task 7: Conformance gates and the records

**Files:**
- Modify: `crates/plugin-conformance/divergences.json` (one entry)
- Modify: `tooling/plugin-conformance/vectors/rust-coverage.json` (regenerated)
- Modify: `crates/plugins/annotation-core/README.md` (a section "Rust-only additions" after "Not ported")
- Modify: `crates/plugins/annotation/README.md` ("Kept divergences", `crates/plugins/annotation/README.md:51-93`)
- Modify: `docs/research/rust-plugins-branch-review.md` (the Status table, as the other Rust-only entries are)

- [x] **Step 1: Run the gates.** In the container: `pnpm --filter @embedpdf/tooling-plugin-conformance run vectors:check` and `run replay:check`. Expected: both pass with no vector change. If a case differs, stop and ask (Global Constraints).

- [x] **Step 2: Add the ledger entry** `ANNOTATION-INK-ERASER`: summary "An ink-eraser tool cuts ink paths and writes the cut as one change; the TypeScript has no eraser.", reason naming `crates/plugins/annotation-core/src/erase.rs` and the constructor option, and that no vector builds the plugin with it, `decided` with today's commit, `pinnedBy` `crates/plugins/annotation/tests/erase.rs::one_erase_over_two_inks_is_one_write`. Run `cargo test -p plugin-conformance`: the ledger check must accept it.

- [x] **Step 3: Regenerate the Rust coverage record.** `pnpm --filter @embedpdf/tooling-plugin-conformance run rust-coverage`, then `run rust-coverage:check`. It costs an instrumented build of every reported crate; check host disk first (agent-workflow.md, "Disk"). Expected: only the new and changed files' lines move, with `erase.rs` as unit-only lines.

- [x] **Step 4: Write the README sections.** In `annotation-core`, what `erase.rs`, `Draft::Erase` and `Message::ErasePointer` do, that no vector reaches them, and the tests that pin them. In `annotation`, the tool, the option, why it isn't in `default_tools()`, and the test. Add the Status row.

- [x] **Step 5: Commit** the five files: `docs(annotation): record the ink eraser as a Rust-only addition`.

---

## Swift (host)

### Task 8: `ToolID.inkEraser`

**Files:**
- Modify: `platforms/apple/EmbedPDF/Sources/EmbedPDF/Plugins/ToolID.swift` (after `inkHighlight`, `platforms/apple/EmbedPDF/Sources/EmbedPDF/Plugins/ToolID.swift:111-113`; `builtIn` at `:147-155`)
- Modify: `platforms/apple/EmbedPDF/Tests/EmbedPDFTests/WireValueTests.swift` (`tools` at `platforms/apple/EmbedPDF/Tests/EmbedPDFTests/WireValueTests.swift:25-38`)
- Create: `platforms/apple/EmbedPDF/Tests/EmbedPDFTests/InkEraserTests.swift`
- Modify: `platforms/apple/EmbedPDF/Tests/EmbedPDFModelsTests/AnnotationOverlayModelTests.swift`
- Modify: `platforms/apple/EmbedPDF/Sources/EmbedPDFUI/EmbedPDFUI.docc/Components.md` (a paragraph after the ink paragraph ending at `platforms/apple/EmbedPDF/Sources/EmbedPDFUI/EmbedPDFUI.docc/Components.md:122`)

**Interfaces:**
- Produces: `public static let inkEraser = ToolID("ink-eraser")`, listed in `builtIn` right after `.inkHighlight`.

- [x] **Step 1: Rebuild the engine from this tree** (`bash platforms/apple/build-xcframework.sh`), so the bindings and the engine have Tasks 1 to 6. Done with `LIB_ROOT` at the four `fork-slice-*` artifacts of release-fork-slices run for `7aa3e8928e` (runtime `97f36fbb2`, the pinned gitlink), since `fetch-libpdfium.sh` has no `darwin-static-*` targets, and `EMBEDPDF_NM` at the Rust 1.100.0 `llvm-nm`, as `.github/actions/setup-rust/action.yml` sets it. Tests ran with `EMBEDPDF_LOCAL_ENGINE=1`.

- [x] **Step 2: Write the failing tests.** Add `(.inkEraser, "ink-eraser")` after the `ink-highlight` pair in `WireValueTests.tools`. `everyBuiltInToolIsANamedCase` (`platforms/apple/EmbedPDF/Tests/EmbedPDFTests/WireValueTests.swift:222-245`) already fails without the constant, since the host registers the tool. In `InkEraserTests`, with `ViewerConfig(interaction: true, annotation: "", history: true)` and the `report` fixture, as `platforms/apple/EmbedPDF/Tests/EmbedPDFTests/AnnotationDuplicateTests.swift:13-22` opens it:

`oneEraseIsOneUndoStep`: create two `InkAnnotationDraft`s, one `[(100,300),(200,300)]` and one `[(300,300),(310,300)]`; activate `.inkEraser`; `dispatchPointer` a touch `down` at (150,280), `move` to (150,320), `move` to (305,320), `move` to (305,280), `up`; wait for the writes. Expected: the first ink has two paths, the second is gone. `history.undo()` once: both read back as they were.

`theEraserWidthIsItsStrokeWidthDefault`: `tools.updateDefaults(.inkEraser, ...)` with `strokeWidth` 40, then a cut across the first ink. Expected: its two paths end 20 points plus half its width from the sweep, within 0.01.

In `AnnotationOverlayModelTests`, `anEraseShowsItsTrailUntilThePageRedraws`: draw and finish an ink, then erase across it. Expected: one draft item while moving; after `up`, the item stays until the page's revision moves, as the existing committed-stroke test checks.

- [x] **Step 3: Run them to see them fail** (Commands above). Expected: `inkEraser` not found.

- [x] **Step 4: Add the constant.** Doc comment: "Erases the part of an ink stroke it passes over, highlighter strokes included. Its width is its `strokeWidth` default, in page points. One gesture is one undo step." Add to `builtIn`.

- [x] **Step 5: Write the Components.md paragraph**: what `inkEraser` erases, that a cut path stays in the same annotation and a fully erased one is deleted, how to change the width, that one gesture is one undo step, and that the reader shows the eraser's trail while it moves and the cut once the page redraws. Leave the existing paragraphs alone, though `platforms/apple/EmbedPDF/Sources/EmbedPDFUI/EmbedPDFUI.docc/Components.md:114-115` says the reader draws no live preview; mention that to the maintainer instead.

- [x] **Step 6: Run** the tests and `bash platforms/apple/docs.sh --output "$(mktemp -d)"`. Expected: pass, exit 0. Done: `swift test` 154, 645 and 353 tests passed; `docs.sh` exit 0.

- [x] **Step 7: Commit** the five files: `feat(apple): ToolID.inkEraser`.

---

## Kotlin (amd64 container)

### Task 9: `ToolId.INK_ERASER`

**Files:**
- Modify: `platforms/android/embedpdf/embedpdf/src/main/kotlin/com/embedpdf/ToolId.kt` (after `INK_HIGHLIGHT`, `platforms/android/embedpdf/embedpdf/src/main/kotlin/com/embedpdf/ToolId.kt:114-118`; `builtIn` at `:159-167`)
- Modify: `platforms/android/embedpdf/embedpdf/src/test/kotlin/com/embedpdf/InteractionTest.kt` (`platforms/android/embedpdf/embedpdf/src/test/kotlin/com/embedpdf/InteractionTest.kt:196-197`)
- Modify: `platforms/android/embedpdf/embedpdf/src/test/kotlin/com/embedpdf/AnnotationOverlayTest.kt`
- Modify: `platforms/android/embedpdf/embedpdf/api/embedpdf.api` (by `apiDump`)
- Modify: `platforms/android/docs/annotations.md`

- [ ] **Step 1: Rebuild the bindings and library** (`PROFILE=dev bash platforms/android/build-aar.sh`).

- [x] **Step 2: Write the failing tests.** Change the count in `InteractionTest.kt:196` from 37 to 38 and assert `ToolId.INK_ERASER.value == "ink-eraser"`. `WireValueTest.kt:338` already fails, since the host registers a tool `ToolId.builtIn` lacks. In `AnnotationOverlayTest`, `anEraseIsOneUndoStepAndShowsItsTrail`: as `aStrokeBeingDrawnIsOneDraftItem` (`platforms/android/embedpdf/embedpdf/src/test/kotlin/com/embedpdf/AnnotationOverlayTest.kt:34-69`), draw and finish an ink, activate `ToolId.INK_ERASER`, dispatch a crossing gesture; while moving, one draft item; after `UP`, `committed` names the page, the ink has two paths, and one history `undo` restores one path. Open with history on.

- [ ] **Step 3: Run them to see them fail** (`bash platforms/android/build-aar.sh test`).

- [x] **Step 4: Add the constant** with the Swift doc text in KDoc, add it to `builtIn` after `INK_HIGHLIGHT`, run `./gradlew :embedpdf:apiDump`, and add a short "Erasing ink" section to `annotations.md` with the same facts as the Swift paragraph. `embedpdf.api` was edited by hand, in `apiDump` order, not regenerated.

- [ ] **Step 5: Run** the full gate again; expected pass. Not run: the dev container is arm64 with no Android SDK, so Steps 1, 3 and 5 are open, and the Kotlin tests have never compiled or run.

- [x] **Step 6: Commit** the five files: `feat(android): ToolId.INK_ERASER`.

---

## .NET (container)

### Task 10: `ToolId.InkEraser`

**Files:**
- Modify: `platforms/dotnet/EmbedPDF.Viewer/Plugins/ToolId.cs` (after `InkHighlight`, `platforms/dotnet/EmbedPDF.Viewer/Plugins/ToolId.cs:73-74`; `BuiltIn` at `:104-112`)
- Modify: `platforms/dotnet/EmbedPDF.Viewer/PublicAPI.Unshipped.txt` (beside `platforms/dotnet/EmbedPDF.Viewer/PublicAPI.Unshipped.txt:14394`)
- Modify: `platforms/dotnet/EmbedPDF.Viewer.Tests/InteractionTests.cs` (`platforms/dotnet/EmbedPDF.Viewer.Tests/InteractionTests.cs:333-341`)
- Create: `platforms/dotnet/EmbedPDF.Viewer.Tests/InkEraserTests.cs`
- Modify: `platforms/dotnet/docs/articles/annotations.md`

- [x] **Step 1: Rebuild the host library** (`bash platforms/dotnet/build-viewer-host.sh`).

- [x] **Step 2: Write the failing tests.** In `ToolIdTests`, the counts become 38 and `Assert.Equal("ink-eraser", ToolId.InkEraser.Value)`. `InkEraserTests.OneEraseIsOneUndoStep`: the Swift test's steps, with `DispatchPointer` (`platforms/dotnet/EmbedPDF.Viewer/Plugins/Interaction.cs:352`) and `UndoAsync`, opened as `platforms/dotnet/EmbedPDF.Viewer.Tests/AnnotationDuplicateTests.cs` opens with history.

- [x] **Step 3: Run them to see them fail** (`dotnet test platforms/dotnet/EmbedPDF.sln --filter "ToolIdTests|InkEraserTests"`).

- [x] **Step 4: Add the property** (`/// <summary><c>ink-eraser</c>: erases the part of an ink stroke it passes over.</summary>`), list it after `InkHighlight` in `BuiltIn`, add `static EmbedPDF.ToolId.InkEraser.get -> EmbedPDF.ToolId` to `PublicAPI.Unshipped.txt`, and add an "Erasing ink" section to `annotations.md`. Say there that a .NET reader shows the result once the page redraws, since it has no draft overlay.

- [x] **Step 5: Run** the whole solution's tests; expected pass. Done: `EmbedPDF.Viewer.Tests` 1,198 passed, 5 skipped, on net10.0 and net11.0, against a debug `epdf-viewer-host` built from this tree (`EpdfViewerNativeDir`). Step 1 used `cargo rustc -p epdf-viewer-host --crate-type cdylib` and `generate-bindings.sh` in place of `build-viewer-host.sh`. `EmbedPDF.Tests` (the engine binding, untouched here) was not run: it needs `EPDF_NATIVE_DIR` set to a separate engine build.

- [x] **Step 6: Commit** the five files: `feat(dotnet): ToolId.InkEraser`.

---

### Task 11: API coverage inventories

**Files:**
- Modify, only if a check flags it: `platforms/apple/swift-api-coverage.json`, `platforms/android/kotlin-api-coverage.json`, `platforms/dotnet/csharp-api-coverage.json`

- [x] **Step 1: Run the three checks.** `python3 -I scripts/check-api-coverage.py --platform swift` and `--platform kotlin` on the host; `--platform csharp` in the container (it builds the assemblies). Expected: all pass with no change, because `erase_pointer` and `can_modify_now` are `pub(crate)` and the tool ids are platform constants, which the manifests don't list.

- [x] **Step 2: If a check names a new member**, add it the way `create_pointer` is listed: in `platforms/apple/swift-api-coverage.json:1696-1702` with the `host-presentation` classification and its exclusion text, in `platforms/android/kotlin-api-coverage.json:1180-1186` pointing at the Swift manifest, and in `platforms/dotnet/csharp-api-coverage.json:2055-2062`. Run `python3 -I scripts/test_check_api_coverage.py` too.

- [x] **Step 3: Commit** any changed manifest: `docs(apple,android,dotnet): account for the ink eraser's API`. With no change, record "no change" in the task's tick and commit nothing. No change: swift, kotlin and csharp each account 913 members (763, 150 exclusions).
