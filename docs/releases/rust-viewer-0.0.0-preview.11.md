**Pre-release, evaluation only.** The full EmbedPDF viewer on the Rust kernel and plugins (`crates/epdf-web` through `@embedpdf/core-wasm`), packed as one self-contained tarball: the viewer, the kernel's WASM, PDFium's WASM, the engine's workers and Preact. No peer dependencies, no Rust toolchain, no Vite plugin needed. Never published to npm.

## What changed since preview.10

This release catches up with upstream `embedpdf/embed-pdf-viewer` `2011f746d`, upstream #1166 to #1185 ([`3c5a595f5`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/3c5a595f5)). `@embedpdf/viewer` is still 3.4.0 there, with these changes waiting as changesets. The `createViewer` API and `buildInfo` are unchanged.

One change breaks code written against preview.10: the form plugin's `forAnyone` is replaced by `assignment`, `{ kind: 'group', groupId }`, `{ kind: 'anyone' }` or `{ kind: 'unassigned' }`, with no shim (upstream #1166, #1171). `groupId` stays. A misspelt assignment is refused. The PDF is written as before (`/GroupID` and `/ForAnyone`), so files saved by preview.10 read the same. The form plugin's state has `designAssignment` in place of `designGroup`.

The Rust plugins port the rest of the range. A field keeps a placeholder, shown before its purpose's label and set from the field settings (upstream #1173, #1174, #1172). A field names the signature that locked it, and the fill and sign checks refuse a locked field (upstream #1168, #1180). A push button can take an image, read and written as Acrobat's import-icon script, and the form and signature plugins fill one with a picture or an armed mark (upstream #1177, #1178, #1169). Fields say what they are for, only the fields the user fills in are tinted, and fields can be placed for anyone (upstream #1167). Forms are designed only with the form's tools, an armed mark can end where it began, and Escape puts a stamp away (upstream #1170, #1180). Signing tools are their own family with `signer-` ids (upstream #1182), and the viewer asks the form plugin whether a form is being designed (upstream #1183). A form check runs in a script realm of its own, and a marked signature field counts as filled (upstream #1181, [`6d6cfeacb`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/6d6cfeacb)). The kernel's mirror keeps what was confirmed while a page reload ran and draws waiting changes in order (upstream #1179, [`f632fb4cc`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/f632fb4cc)). A drawing in progress blends with the page again (upstream #1176), and the form labels are translated in every viewer language ([`66be976c2`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/66be976c2)). Upstream #1175 changes only the Angular services and doesn't reach this bundle.

PDFium is the runtime fork at `571ae44f4` (upstream runtime `a0b1daa34`), up from `9472117ed`, with embedpdf/runtime#134 to #138. Every redrawn form field gets a new appearance stream, so an undo brings a field's drawing back (#135, upstream #1184, #1185); an inline form font becomes an object of its own (#134); a redaction applies at the mark's current position in a layer (#137); and PDFium is synced up to `31e80351ba` (#138). No export changed. The runtime and the crates are payload inputs, so the train builds `runtime-payloads-ec78d60db9f5c2a5` instead of reusing preview.10's `runtime-payloads-b56d4368ce580390`.

The train redeploys the hosted demo, https://embed-pdf-rust-kernel-eval.roan-util-cloudfare.workers.dev, from the same build.

## Install

```sh
npm i https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/releases/download/rust-viewer-0.0.0-preview.11/mfb-embedpdf-rust-viewer-0.0.0-preview.11.tgz
```

Usage is as in preview.7.

## Validation

The same checks as preview.7 (`.github/workflows/release-rust-viewer.yml`), with `package.json` at `0.0.0-preview.11`. Before the merge, the catch-up replayed 16,109 plugin conformance cases in 125 files, recorded from the TypeScript plugins at `2011f746d`, through the Rust plugins, ran 71 `epdf-web` wasm tests including the new `form_assignment.rs`, and passed 5 of 5 viewer UI checks in a browser on the Rust plugins, with the engine's reads on the prepped TypeScript payload rather than the Rust-core one (`docs/research/upstream-catchup-2026-11-30/reports/CU-C9b.md`). The train still doesn't run the bundle in a browser.

## Known gaps

As in preview.7. The bundle's `typecheck` still fails once, `TS7016` at `packages/engine/main/src/index.ts:499`, as in preview.10. The UI checks drove the signature panel without its drawing pad.
