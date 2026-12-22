**Pre-release, evaluation only.** The full EmbedPDF viewer on the Rust kernel and plugins (`crates/epdf-web` through `@embedpdf/core-wasm`), packed as one self-contained tarball. Never published to npm.

## What changed since preview.17

Nothing that runs. Three Rust doc comments on the native signature trust types changed ([`71a43aa8b`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/71a43aa8b)), and the release train that ships the native packages carries a bundle version with it.

## Install

```sh
npm i https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/releases/download/rust-viewer-0.0.0-preview.18/mfb-embedpdf-rust-viewer-0.0.0-preview.18.tgz
```

Usage is as in preview.7.

## Validation

The same checks as preview.7 (`.github/workflows/release-rust-viewer.yml`), with `package.json` at `0.0.0-preview.18`.

## Known gaps

As in preview.17.
