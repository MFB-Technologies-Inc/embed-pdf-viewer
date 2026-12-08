**Pre-release, evaluation only.** The full EmbedPDF viewer on the Rust kernel and plugins (`crates/epdf-web` through `@embedpdf/core-wasm`), packed as one self-contained tarball: the viewer, the kernel's WASM, PDFium's WASM, the engine's workers and Preact. No peer dependencies, no Rust toolchain, no Vite plugin needed. Never published to npm.

## What changed since preview.13

This release catches up with upstream `embedpdf/embed-pdf-viewer` `00d5eaf190`, upstream #1204, #1207, #1208, #1209, #1211 and #1212 ([`3abb49188`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/3abb49188)). `@embedpdf/viewer` is 3.6.0 there, upstream's release #1206. The `createViewer` API and `buildInfo` are unchanged, and nothing written against preview.13 breaks.

The signature plugin's `sign()`, `prepareSignature()` and `finish()` take `contentsSizeBytes`, the bytes the file reserves for the signature, 256 to 4 MiB (upstream #1207). A CMS signing key, such as upstream's `remoteSigner()` returns, and a timestamp authority from `httpTimestampAuthority()` carry `maxCmsBytes`, the most bytes their answer takes, and the plugin now reads it. With no `contentsSizeBytes`, `sign()` works the room out from the key and the services, as upstream's `roomFor` does, and a room out of range or one the key's signature can't fit is refused before the key signs (upstream #1208; [`449dd35f4`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/449dd35f4), [`55e83fd3d`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/55e83fd3d)). The plugin also reads a `signingKey` registered in its config, which it ignored before ([`dae1e7dab`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/dae1e7dab)).

A validation that its document's close overtakes publishes nothing, and `validate()` rejects with `instance-closed` (upstream #1211; [`d0e306240`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/d0e306240)). A JS plugin's context now has `isOpen()` and `whileOpen(task)`, as upstream's `PluginContext` does ([`360db51fe`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/360db51fe)). A signer is trusted through its anchor when the CMS carries a cross-signed copy of it, and a failing path reports the path builder's reason (upstream #1209; [`09d65351a`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/09d65351a)). When the pointer leaves a page, the hover ends and an armed tool's ghost goes, and a `PageView` press belongs to the pointer that started it (upstream #1204). That needed no Rust change; `packages/core-wasm/test/pointer-sources.test.ts` plays upstream's table through the Rust interaction and annotation plugins ([`c212cefd7`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/c212cefd7)).

Two behaviours change. Every save now draws the second half of the file's `/ID` from Web Crypto, so two signing candidates of the same inputs have different digests (upstream #1212, embedpdf/runtime#140). Without `crypto.getRandomValues` a save fails: `prepareSignature()` rejects with "failed to save the signing candidate", and the document still reads ([`c7a05f1f9`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/c7a05f1f9)). A Rust id drawn without Web Crypto fails its call with the host's error, where it trapped the kernel's module ([`13c810b1b`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/13c810b1b), [`e4147f910`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/e4147f910)). And the annotation and form plugins' imports take a numeric `opId` as its JavaScript string (`42` is `"42"`), where they dropped it and ran under a fresh id. A `true`, array or object `opId` is refused `invalid-input` before anything is staged, where upstream accepts `true` and arrays ([`074c93a5b`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/074c93a5b), [`c8f920442`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/c8f920442); `docs/research/upstream-catchup-2026-12-07/decisions/CU-FX.md`, CU-FX-D17).

Three browser harness gaps are closed ([`efc80c7ff`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/efc80c7ff)). A `sign()` its caller aborts seals nothing, and an aborted `duplicate()`, `duplicateWidgets()` or `repeat()` rejects cancelled (#79). The i18n plugin's `getSettings` and `onSettingsChanged` hand out locale loaders as functions instead of throwing (#81).

PDFium is the runtime fork at `15ef16e5f` (upstream runtime `d70edea37`), up from `b1b66a3f9`, with embedpdf/runtime#140. No export was added or removed. The runtime and the crates are payload inputs, so the train builds `runtime-payloads-a71ee91ade9cd7ce` instead of reusing preview.13's `runtime-payloads-3e8b3465b67c4a63`.

The train redeploys the hosted demo, https://embed-pdf-rust-kernel-eval.roan-util-cloudfare.workers.dev, from the same build.

## Install

```sh
npm i https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/releases/download/rust-viewer-0.0.0-preview.14/mfb-embedpdf-rust-viewer-0.0.0-preview.14.tgz
```

Usage is as in preview.7.

## Validation

The same checks as preview.7 (`.github/workflows/release-rust-viewer.yml`), with `package.json` at `0.0.0-preview.14`. Before the merge, the catch-up replayed 16,168 plugin conformance cases in 125 vector files through the Rust plugins (`docs/research/upstream-catchup-2026-12-07/reports/CU-C4.md`), and the last fix wave passed 229 `core-wasm` tests, `test:gc` 16 of 16 and 82 `epdf-web` wasm tests (`reports/CU-FX.md`, "Fix wave 9"). In headless Chromium the viewer passed 4 of 4 checks: two candidates with different digests, a 32768-byte room, a close during validation, and a stamp ghost and hover that end when the pointer leaves, with the engine's reads on the prepped TypeScript payload rather than the Rust-core one (`reports/CU-C6.md`, "The browser drive"). The train still doesn't run the bundle in a browser.

## Known gaps

As in preview.11. The i18n gap preview.13 listed is closed (#81).
