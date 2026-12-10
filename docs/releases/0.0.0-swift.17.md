The `EmbedPDF`, `EmbedPDFModels` and `EmbedPDFUI` libraries. `PDFReaderView` now draws an annotation while it is being drawn: an ink stroke follows the finger, a shape grows under the drag, and a tool's placement preview shows where it would land. Until now the stroke appeared only after the page re-rendered. Everything in `docs/releases/0.0.0-swift.16.md` still applies except as below.

SwiftPM: `.package(url: "https://github.com/MFB-Technologies-Inc/embed-pdf-swift.git", exact: "0.0.0-swift.17")`

The engine changes because the annotation plugin's FFI does ([`73ea615bb`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/73ea615bb), [`7d3cb535c`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/7d3cb535c)). The release train pins the engine it builds in the same run, `apple-engine-dcc06035414afdc7` for the tree these notes were written on, replacing `apple-engine-de77bb14a18c30de`, which 0.0.0-swift.16 pinned. The runtime fork commit is still `15ef16e5f` and Rust is still 1.100.1.

## Breaking changes from 0.0.0-swift.16

None. Every new parameter has a default.

## Added

A ready reader with `.tools` draws the annotations being made on each page ([`133e72190`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/133e72190)). `PDFReaderModel.Session.overlay` is an `AnnotationOverlayModel`, `nil` without `.tools`, and `PDFReaderView` runs its `start()` and lays an `AnnotationOverlay` over each page, above the form layer and below the app's page overlay. When a drawing commits, the overlay keeps drawing it until the page's image shows the render that holds the annotation, or for 2 seconds at most, so the stroke doesn't blink out between the lift and the re-render. A cancelled drawing commits nothing and goes at once.

A hand-built reader gets the same pieces. `AnnotationOverlayModel(drafts:revision:)` ([`41efab83a`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/41efab83a)) reads each page an overlay loads with `load(_:view:)`, gives its items with `items(on:)`, and reads the loaded pages again on each change while `start()` runs. `AnnotationOverlay(info:model:visiblePage:)` draws them over one page a `StageReaderView` shows, turned as the stage turns it. Under them are these additions:

- `AnnotationDraftsCapability.overlayItems(on:view:)`, the draft and ghost items to draw over one page, and `overlayChanges`, an `AsyncStream<[PageRef]>` that yields after every change that can move them, with the pages where a drawing just became an annotation. The item types come as typealiases: `AnnotationOverlayItem`, `AnnotationOverlaySource`, `AnnotationSceneNode`, `AnnotationScenePaint`, `AnnotationPathSegment` and `AnnotationViewEnv`.
- `StageReaderModel.presentedRevision(for:)`, the render revision a page's image shows, which moves only when a newer render lands, and `pagePresented(_:revision:)`, which records it. `StageReaderView` calls it for you.
- A `PageImageView` `onPresented` parameter, called with the revision each time a render for it replaces the image shown. It defaults to `nil`.
- `StageVisiblePage.pageToLocal(info:)`, the transform from unrotated page points to the page's overlay at each of the four turns.

Underneath, the Rust annotation plugin exports `AnnotationDraftsHandle::overlay_items`, `AnnotationDraftsHandle::subscribe_overlay` and the `AnnotationOverlayListener` callback. The overlay draws only items whose source is `draft` or `ghost`, so nothing the page image already shows draws twice. A ghost draws at the tool's `ghostOpacity`, or 0.5 when it names none. A highlighter ink's opacity and multiply blend are carried through to the exported paint, and the Rust FFI test `a_highlighter_stroke_carries_its_blend_and_opacity` covers both. Nobody has compared its look before and after the commit by eye.

## Validation

The release train runs the packaged framework's tests on the bytes it publishes, as for 0.0.0-swift.16. Before the merge, on the Mac with the engine built locally from this tree, the full Swift suite passed on macOS at `995094845`: 187 tests in `EmbedPDFModelsTests`, 630 in `EmbedPDFTests` and 126 in `EmbedPDFUITests`. Those include the overlay model's hold and cancel tests and the `pageToLocal` check at all four turns. After the 2-second hold cap it passed again at `310f2b4de`, with 188 tests in `EmbedPDFModelsTests` (the cap's own test is the new one), 630 in `EmbedPDFTests` and 126 in `EmbedPDFUITests`. `check-swift-api-coverage.py` exits 0 over 910 members. The Rust FFI tests passed 51 of 51 in the dev container. On the iOS 26.5 simulator an ink stroke on an upright page showed along the drag after the lift, and still showed after the commit at each of four screenshots up to 4.3 s later. No iOS 17 runtime was on the host, and a turned page, the shape tools and the highlighter were not checked by eye.

## Known gaps

The overlay draws drawings and previews, not edits. Selection handles, and a live move, resize or rotate of an annotation, still show only once the page re-renders, because the overlay draws only drafts and ghosts, and the annotation being moved is neither. Drawing it in the overlay needs a page render that leaves that one annotation out, so it doesn't show twice; that is the next piece of work.

A form-field tool's ghost draws without the field's tint or placeholder, because the exported item carries neither.

A committed drawing stays on the overlay for 2 seconds at most ([`fc766fb4f`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/fc766fb4f)). The cap ends holds that no render would end: a write the store refuses, and a cancel the plugin reports as a commit because another annotation landed on the page during the drawing. Without it, either drawing stayed until the page scrolled away. The cost is a blink: if a page takes longer than 2 seconds to render, the committed stroke goes from the overlay before the new image shows it.

The overlay costs engine reads. Each annotation change, a commit on another page included, reads every page the overlay shows again, and each read rebuilds the page's scene, an ink draft's fitted curves included.

The C# viewer gets no overlay in this release.

Otherwise as in 0.0.0-swift.16.
