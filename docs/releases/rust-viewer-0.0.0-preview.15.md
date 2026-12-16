**Pre-release, evaluation only.** The full EmbedPDF viewer on the Rust kernel and plugins (`crates/epdf-web` through `@embedpdf/core-wasm`), packed as one self-contained tarball: the viewer, the kernel's WASM, PDFium's WASM, the engine's workers and Preact. No peer dependencies, no Rust toolchain, no Vite plugin needed. Never published to npm.

## What changed since preview.14

This release catches up with upstream `embedpdf/embed-pdf-viewer` `5c27704b47`, upstream #1216, #1227, #1235, #1236 and #1239 ([`9f7c2479f`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/9f7c2479f)), and fixes how the browser bridge reads what an app passes to it. `@embedpdf/viewer` is still 3.6.0 there. The `createViewer` API and `buildInfo` are unchanged.

Update if you restrict users with `scope`. A document could open with every right when its options object was a class instance, came from an iframe, or held a key the bridge uses itself, such as `$host` ([`32198c138`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/32198c138), [`8f99278f7`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/8f99278f7)). Those documents now keep the viewer's `scope` and `identity`.

Signing keeps its limits. `sign()` and `prepareSignature()` lost a `certify` or `lock` that was inherited or not enumerable, so the signature was neither certified nor locked; they now read both by name ([`a805b7f02`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/a805b7f02)). `finish()` rejects such a call as `invalid-input`, where upstream signs without the limit ([`1ead86084`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/1ead86084)). Signing calls and `repair()` wait until the document's current version has been read, and write nothing after the document closes (upstream #1227; [`928bce250`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/928bce250)).

A call whose `signal` has already aborted now does nothing, as upstream ([`447f3c449`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/447f3c449)). `form.setValue()`, `form.importValues()` and `metadata.update()` used to write anyway. `documents.open()`, `retry()` and `download()` also stop when the signal aborts while they run ([`6219ef57b`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/6219ef57b)). When a retry fails again, the error's name is `PluginError`; check its `code` instead.

`form.importValues()` takes only strings inside a list box's list, and reports the field as failed for a number, a boolean or `null`, where `[1]` used to pick the option `"1"` ([`f8efb2908`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/f8efb2908)). It lists a field whose value is `undefined` in `skipped`, and rejects when the whole argument is `null` ([`62904808b`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/62904808b)). Undoing `annotation.import()` or `form.import()` works when the options were a class instance; it left the import in place ([`923439b52`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/923439b52)).

An undo is no longer refused because another person's write changed only who last edited the annotation, and undoing the creation or deletion of a note's popup no longer overwrites what changed on the note since (upstream #1235, #1239; [`b542731bd`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/b542731bd), [`b55033cfe`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/b55033cfe)).

PDFium moves from `2f366eae3` to `5eeb6e4bd` (2026-12-11), through the runtime fork at `97f36fbb2` (upstream runtime `4e1acb1cf`), up from `15ef16e5f`. One export changes: `EPDFDoc_ExportDictCanonicalToOwnedBuffer` takes a sixth argument, `skip_metadata_strings`. A caller built against five can crash, so don't pair this runtime with older bindings. The train builds a new payload, replacing preview.14's `runtime-payloads-a71ee91ade9cd7ce`.

The train redeploys the hosted demo, https://embed-pdf-rust-kernel-eval.roan-util-cloudfare.workers.dev, from the same build.

## Install

```sh
npm i https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/releases/download/rust-viewer-0.0.0-preview.15/mfb-embedpdf-rust-viewer-0.0.0-preview.15.tgz
```

Usage is as in preview.7.

## Validation

The same checks as preview.7 (`.github/workflows/release-rust-viewer.yml`), with `package.json` at `0.0.0-preview.15`. During the catch-up, 16,178 plugin conformance cases in 125 vector files replayed through the Rust plugins (`docs/research/upstream-catchup-2026-12-14/reports/CU-C9.md`), and at [`05198c243`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/05198c243) the `core-wasm` suite passed 259 of 259 and `test:gc` 16 of 16 (`reports/CU-C8.md`). The bridge fixes came later, with tests of their own that compare upstream's kernel with this one. The train still doesn't run the bundle in a browser.

## Known gaps

Annotation sync can't be used from this bundle. `createViewer` has no `sync` option, and the bundle doesn't export `documentSync` from `@embedpdf/core-wasm`.

A signal that aborts after the call is ignored by 103 of the 150 plugin calls we measured (`docs/research/upstream-catchup-2026-12-14/decisions.md`, ER-D9). Otherwise as in preview.14.
