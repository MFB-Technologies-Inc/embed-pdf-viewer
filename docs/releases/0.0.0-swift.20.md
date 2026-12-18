The `EmbedPDF`, `EmbedPDFModels` and `EmbedPDFUI` libraries. An app with its own annotation toolbar and its own markup store gets what it was missing: an ink eraser, a way to stop ink strokes joining and highlighter strokes straightening, the tool picker's toggle for its own buttons, and annotation writes that stay out of undo. Everything in `docs/releases/0.0.0-swift.19.md` still applies except as below.

SwiftPM: `.package(url: "https://github.com/MFB-Technologies-Inc/embed-pdf-swift.git", exact: "0.0.0-swift.20")`

This release needs a new Apple engine: the eraser, tool registration and the history option are Rust changes. The PDFium runtime is unchanged at `97f36fbb2`.

## Breaking changes from 0.0.0-swift.19

None for calls. `AnnotationCapability.create`, `update` and `delete` take a new last parameter, `history`, with a default, so every call written against 0.0.0-swift.19 compiles. A reference to one of them as a function value, such as `annotations.delete` passed where `(AnnotationRef) async throws -> Void` is expected, now has the extra parameter in its type and needs a closure.

## Added

`ToolID.inkEraser` erases the part of an ink stroke the pointer passes over, highlighter strokes included (#94, [`5068814e0`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/5068814e0), [`027ac728a`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/027ac728a), [`a022db490`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/a022db490), [`3abb2dedf`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/3abb2dedf)). A path the eraser cuts through becomes two paths in the same annotation, so its ref, replies and group stay; an annotation with nothing left is deleted. Nothing is written until the pointer lifts, and one gesture is one undo step however many inks it touched. The eraser cuts the stored points, not the curves fitted to them, so a cut piece is fitted again on its own and its end can bend up to 1.42 points differently from before. Its width is its `strokeWidth` default, 16 page points; change it with `updateDefaults(_:for: .inkEraser)`. The plan is `docs/superpowers/plans/2026-12-18-ink-eraser.md`.

`AnnotationToolsCapability.setInkBehavior(_:for:)` sets how an ink tool joins strokes and whether it straightens them, with an `InkToolBehavior(joinWindow:straightens:)` (#95, [`acab2c860`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/acab2c860), [`6b9d15129`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/6b9d15129), [`10ec6e814`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/10ec6e814)). A `joinWindow` of `.zero` makes each stroke its own annotation, committed when the pointer lifts, and `straightens: false` leaves a nearly straight highlighter stroke as drawn. Both `.ink` and `.inkHighlight` join strokes drawn within 800 ms by default, and each is set on its own: `.inkHighlight` started as a copy of `.ink`, so changing one leaves the other alone. The 0.0.0-swift.19 docs said `.inkHighlight` doesn't join strokes; it does. `inkBehavior(for:)` reads the current behavior back. The returned `Registration`'s `unregister()` puts back the behavior from before the call, and calls stack. `register(toolJSON:)` underneath takes any entry of the annotation settings' `tools` list.

`ToolModel.buttonTapped(_:)` is public, so a toolbar with its own buttons gets the same toggle `ToolPicker` uses: the active tool's button returns to the default tool, any other activates its tool (#96, [`25b55dd5f`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/25b55dd5f)).

`AnnotationCapability.create`, `update` and `delete` take `history: false`, which applies and publishes the change as usual but records no undo step, as `import`'s `{"history": false}` already did (#127, [`453082b91`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/453082b91), [`4fe812eca`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/4fe812eca)). It's for annotations an app loads from its own store or receives from its server. An undo step that touches an annotation an unrecorded change has since moved, edited or deleted is skipped and dropped: the `undone` event reports `skipped: 1` and the server's version stays. An unrecorded change doesn't clear the redo stack. The TypeScript viewer has no such option on these three calls; the divergence is recorded in `crates/plugins/annotation/README.md`.

## Validation

On the Mac, with the Apple engine built from this tree (all four slices, runtime `97f36fbb2`), `swift test` passed on macOS in runs of 154, 658 and 353 tests, and `xcodebuild test -scheme EmbedPDF-Package` passed on the iPhone 17 simulator in runs of 159, 658 and 353. In the dev container, `cargo test --all-features` passed for `epdf-annotation-core`, `epdf-plugin-annotation`, `epdf-plugin-redaction`, `epdf-viewer-host` and `plugin-conformance`, and `cargo clippy -D warnings` is clean on the first three and the viewer host. The eraser's new tests and the history tests each failed without their change. `check-swift-api-coverage.py` exits 0 over 915 members. Not checked: the eraser and its trail by eye on a device.

## Known gaps

While the eraser moves, the overlay draws its trail, not the cut. The page image can't leave out one annotation, so the uncut stroke shows under the translucent trail until the page redraws after the pointer lifts. Showing the cut live needs a render that skips named annotations, which is engine work.

The eraser's width is in page points, so it changes on screen with zoom. Its undo step is labelled as a plain annotation update or change, not as an erase.

`setInkBehavior(_:for:)` reads the tool before it registers, to keep straightening options the tool already has, so another registration landing in between can be overwritten.

Otherwise as in 0.0.0-swift.19.
