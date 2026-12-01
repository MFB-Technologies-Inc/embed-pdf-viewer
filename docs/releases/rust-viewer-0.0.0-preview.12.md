**Pre-release, evaluation only.** The full EmbedPDF viewer on the Rust kernel and plugins (`crates/epdf-web` through `@embedpdf/core-wasm`), packed as one self-contained tarball: the viewer, the kernel's WASM, PDFium's WASM, the engine's workers and Preact. No peer dependencies, no Rust toolchain, no Vite plugin needed. Never published to npm.

## What changed since preview.11

preview.11 with the Rust dependency updates that landed while its train run was going, and it supersedes preview.11, which shipped without them. bindgen 0.73.2, up from 0.72.1, with prettyplease 0.3.0, generates `pdfium-sys`'s bindings (#65, [`f6fba4316`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/f6fba4316)), and anyhow 1.0.105 and libc 0.2.191 come in through `Cargo.lock` (#64, [`67db8ae10`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/67db8ae10)). Nothing else changed: upstream is still `2011f746d`, the runtime fork `571ae44f4`, and the `createViewer` API, `buildInfo` and the form API change from preview.10 are as `docs/releases/rust-viewer-0.0.0-preview.11.md` describes them, including the `forAnyone` break: `assignment` (group, anyone or unassigned) replaces it with no shim. `Cargo.lock` is a payload input, so the train builds `runtime-payloads-e534f7c16c939fed` instead of reusing preview.11's `runtime-payloads-ec78d60db9f5c2a5`.

The train redeploys the hosted demo, https://embed-pdf-rust-kernel-eval.roan-util-cloudfare.workers.dev, from the same build.

## Install

```sh
npm i https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/releases/download/rust-viewer-0.0.0-preview.12/mfb-embedpdf-rust-viewer-0.0.0-preview.12.tgz
```

Usage is as in preview.7.

## Validation

The same checks as preview.7 (`.github/workflows/release-rust-viewer.yml`), with `package.json` at `0.0.0-preview.12`. The catch-up's conformance replay and browser checks listed for preview.11 ran before #64 and #65 and weren't repeated; the train's payload verify checks the bound functions again.

## Known gaps

As in preview.11.
