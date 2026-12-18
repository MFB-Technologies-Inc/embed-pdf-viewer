**Pre-release, evaluation only.** The full EmbedPDF viewer on the Rust kernel and plugins (`crates/epdf-web` through `@embedpdf/core-wasm`), packed as one self-contained tarball. Never published to npm.

## What changed since preview.15

The annotation plugin has an `ink-eraser` tool, and annotation create, update and delete take `history: false`. Both are Rust-only: the TypeScript viewer has neither. `@embedpdf/viewer` is still 3.6.0 there, and the `createViewer` API and `buildInfo` are unchanged.

The `ink-eraser` tool erases the part of an ink stroke the pointer passes over, highlighter strokes included (#94, [`a022db490`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/a022db490), [`ba94d2241`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/ba94d2241)). While it moves, the touched inks draw their cut and the eraser draws its trail; on release, one change writes every cut, so it's one undo step. A path cut through the middle becomes two paths in the same annotation, and an annotation with nothing left is deleted. The bridge builds the plugin with the eraser on (`INK_ERASER` in `packages/core-wasm/src/plugins.ts`), so tool lists have one entry more than the TypeScript viewer's. The reference toolbar has no button for it, so an app activates it by its id, `ink-eraser`.

`create`, `update` and `delete` read `history` from their options object, as `import` already did (#127, [`453082b91`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/453082b91)). Only `false` keeps the change out of undo. The options types come from the upstream TypeScript, which has no such member, so a TypeScript caller needs a cast.

## Install

```sh
npm i https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/releases/download/rust-viewer-0.0.0-preview.16/mfb-embedpdf-rust-viewer-0.0.0-preview.16.tgz
```

Usage is as in preview.7.

## Validation

The same checks as preview.7 (`.github/workflows/release-rust-viewer.yml`), with `package.json` at `0.0.0-preview.16`. On the eraser branch, `packages/core-wasm`'s `test:wasm` passed 869 tests (2 skipped) and its gc suite 16, `vectors:check` and `replay:check` replayed 16,178 cases in 125 files with no difference, and `rust-coverage:check` is current. In the dev container, `cargo test --all-features` passed for `epdf-annotation-core`, `epdf-plugin-annotation`, `epdf-plugin-redaction`, `epdf-viewer-host` and `plugin-conformance`, and `cargo clippy -D warnings` is clean on the first three and the viewer host. The eraser's new tests and the history tests each failed without their change. Not checked: the eraser by eye in a browser.

## Known gaps

The eraser's width is in page points, so it changes on screen with zoom, and its undo step is labelled as a plain annotation update or change. Otherwise as in preview.15.
