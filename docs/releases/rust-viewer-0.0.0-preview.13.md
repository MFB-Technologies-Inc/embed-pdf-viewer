**Pre-release, evaluation only.** The full EmbedPDF viewer on the Rust kernel and plugins (`crates/epdf-web` through `@embedpdf/core-wasm`), packed as one self-contained tarball: the viewer, the kernel's WASM, PDFium's WASM, the engine's workers and Preact. No peer dependencies, no Rust toolchain, no Vite plugin needed. Never published to npm.

## What changed since preview.12

This release catches up with upstream `embedpdf/embed-pdf-viewer` `7b7201308`, upstream #1186 to #1191 ([`14cb72da6`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/14cb72da6)). `@embedpdf/viewer` is 3.5.0 there, upstream's release #1164. The `createViewer` API and `buildInfo` are unchanged, and nothing written against preview.12 breaks.

The form plugin gains `repeat(ref, { pages, as })` and `canRepeat(ref)`: a field shown at the same place on more pages, as boxes of the same field or as fields of their own, in one change that a single undo takes back (upstream #1190, #1191). The form designer's sidebar offers it. A checkbox or radio row reads `hasValuesList`, and a repeated group whose values come from `/Opt` keeps them. The signature plugin gains `finish(options)` and `canFinish()`, which seal a signer's part as the last step and answer `incomplete` with the empty fields when the part isn't ready (upstream #1187). `sign()` and `prepareSignature()` write the form's typed text before they seal, an `afterPrepare` check runs between the prepare and the key, and a `finish()` its caller aborts seals nothing ([`c842b0598`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/c842b0598)). A small annotation box lays its corner handles out outside and moves by its inside (upstream #1186), a stamp tool's fixed bytes are read once and shown as a ghost with its preview (upstream #1189), and push buttons, image and signature fields get a focus ring (upstream #1188).

Two behaviours change. An unsigned document now opens with the empty protection, `{ enforced: null, judged: null, certification: null, fieldLocks: [] }` and its policy version, where the Rust engine answered `null`, as upstream's `probeProtection` does ([`cc5711625`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/cc5711625)). `null` is left for a document whose signature model can't be built. And the signature plugin now answers `updateSettings`, so the viewer can switch finish mode on, with the settings event carrying `changedKeys` in the signature, stamp, actions, annotation and form plugins ([`674d31d9c`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/674d31d9c), [`805aa986c`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/805aa986c)).

PDFium is the runtime fork at `b1b66a3f9` (upstream runtime `42f70f654`), up from `571ae44f4`, with embedpdf/runtime#139: one new export, `EPDFForm_HasFieldValuesList`, and `EPDFForm_AttachWidget` keeps each widget's `/Opt` entry. The runtime and the crates are payload inputs, so the train builds `runtime-payloads-3e8b3465b67c4a63` instead of reusing preview.12's `runtime-payloads-e534f7c16c939fed`.

The train redeploys the hosted demo, https://embed-pdf-rust-kernel-eval.roan-util-cloudfare.workers.dev, from the same build.

## Install

```sh
npm i https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/releases/download/rust-viewer-0.0.0-preview.13/mfb-embedpdf-rust-viewer-0.0.0-preview.13.tgz
```

Usage is as in preview.7.

## Validation

The same checks as preview.7 (`.github/workflows/release-rust-viewer.yml`), with `package.json` at `0.0.0-preview.13`. Before the merge, the catch-up replayed 16,135 plugin conformance cases in 125 files, recorded from the TypeScript plugins at `7b7201308`, through the Rust plugins, and passed 5 of 5 viewer UI checks in headless Chromium, with the engine's reads on the prepped TypeScript payload rather than the Rust-core one (`docs/research/upstream-catchup-2026-12-01/reports/CU-C6b.md`). The final `epdf-web` run passed 76 wasm tests, among them `form_repeat.rs` (`docs/research/upstream-catchup-2026-12-01/reports/CU-C8.md`). The train still doesn't run the bundle in a browser.

## Known gaps

As in preview.11. The i18n plugin's `getSettings` and `onSettingsChanged` still throw through the harness, by design.
