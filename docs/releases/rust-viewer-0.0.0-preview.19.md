**Pre-release, evaluation only.** The full EmbedPDF viewer on the Rust kernel and plugins (`crates/epdf-web` through `@embedpdf/core-wasm`), packed as one self-contained tarball. Never published to npm.

## What changed since preview.18

This release catches up with upstream `embedpdf/embed-pdf-viewer` `b220b1d59a` ([`a5f17eb91f`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/a5f17eb91f)), so `@embedpdf/viewer` moves from 3.9.0 to 3.11.0 underneath. The kernel and the plugins are Rust ports of upstream's; the viewer's interface and the engine are upstream's TypeScript, so their changes arrive as upstream wrote them.

Nothing in the bundle's own exports breaks. Three things can still surprise an app that already works.

Importing the bundle now starts loading the kernel, and a page that shows no viewer downloads it too: `epdf_web_bg.wasm` is 12,987,556 bytes in our build, before compression. In return, an `<embedpdf-viewer src="/report.pdf">` in the page's HTML works without a call ([`3376d1eac9`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/3376d1eac9)). `initKernel()` also defines the element and resolves once that's done. To hear `epdf:ready` from an element in the HTML, `await initKernel()` and add the listener before you await anything else. If you don't want the download on every page, import the bundle only where you show a viewer:

```js
const { createViewer } = await import('@mfb/embedpdf-rust-viewer');
```

A document's actions work without a UI adapter ([`1908283ff9`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/1908283ff9), [`a2fea56472`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/a2fea56472), [upstream #1317](https://github.com/embedpdf/embed-pdf-viewer/pull/1317), [upstream #1324](https://github.com/embedpdf/embed-pdf-viewer/pull/1324)). The policy's default is `'allow'` where it was `'adapter'`, so a website that a button opens gets a new tab and a script's message shows in the browser's alert when the user did something. A new `alert` rule decides about messages; by default one from a script that runs by itself is only reported. A script the user started can print, and the `print` rule decides that, because the browser has a printer. The document's opening actions and start-up scripts run once its first page shows, so a document can have unsaved changes as it opens. Pass `plugins: { actions: { openSequence: 'off' } }` to `createViewer` to leave them out. A UI adapter of your own still gets every request.

A call for a document that isn't open no longer lands on the active one ([`963885fe34`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/963885fe34), [`1c6c8b6946`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/1c6c8b6946)). It refuses, and the Download and Print commands are enabled only while their document is open.

`createViewer` takes five functions of your app's in place of the browser's way: `openUri`, `alert`, `saveFile`, `pickFile` and `printer` ([`d8369d7dcf`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/d8369d7dcf), [upstream #1307](https://github.com/embedpdf/embed-pdf-viewer/pull/1307), [upstream #1309](https://github.com/embedpdf/embed-pdf-viewer/pull/1309), [upstream #1317](https://github.com/embedpdf/embed-pdf-viewer/pull/1317), [upstream #1329](https://github.com/embedpdf/embed-pdf-viewer/pull/1329)). `null` gives one back to the browser.

```js
const el = await createViewer({
  target: '#viewer',
  src: '/report.pdf',
  openUri: (address, { documentId }) => confirmAndOpen(address),
  // Only kind 'document' is the document itself. Reject with an AbortError when the user cancels.
  saveFile: (file, { kind, documentId }) => upload(file, kind),
});
```

`viewer.documents.save()` hands the document to your `saveFile`, or to the browser as a download, and resolves `{ status: 'saved' }` or `'cancelled'` ([`12a0f6c90b`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/12a0f6c90b)). The changes stay unsaved until the file is stored, so a failed upload loses nothing. Saves of one document take turns. The Download command runs the same save.

You can open a document again under an id whose previous document is still closing ([`26ef000b82`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/26ef000b82), [upstream #1312](https://github.com/embedpdf/embed-pdf-viewer/pull/1312)). It has its tab at once, as `loading`, and opens when the old one has closed. That was refused with `conflict`, which is still the answer for an id that's open. `documents.onIdChanged` says when a document gets its own id in place of a temporary one ([upstream #1326](https://github.com/embedpdf/embed-pdf-viewer/pull/1326)).

Signing can work without a field and state facts about the signer, which a verdict reads back as the signer's own unverified words ([`e87f890951`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/e87f890951), [`2cdbecbb40`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/2cdbecbb40)). Signature policy is version 9 ([`86dd22437f`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/86dd22437f)), and analysis reports `policyVersion` 9.

Fixed: two viewers on one page work, each with its own commands and language ([`4ba1e021c9`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/4ba1e021c9), [`fefb6a906a`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/fefb6a906a)). Commands get the files they're run with ([`8c5a60a3c6`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/8c5a60a3c6)), and a `PluginError` your app throws keeps its code ([`bf32592167`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/bf32592167)). A subscriber can close a document as it becomes ready without ending the kernel ([`25f2ff419c`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/25f2ff419c)). The members upstream's viewer calls and the Rust kernel lacked are there ([`3b022d3661`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/3b022d3661)).

PDFium moves from `fb13be4ab` (2026-12-18) to `093577486` (2026-12-22), through the runtime fork at `50b3b31de` (upstream runtime `66a4f21c7`), up from `e7735d392`. One export is added, `EPDFForm_CreateMergedField`, and the train builds a new payload.

## Install

```sh
npm i https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/releases/download/rust-viewer-0.0.0-preview.19/mfb-embedpdf-rust-viewer-0.0.0-preview.19.tgz
```

Usage is as in preview.7.

## Validation

The same checks as preview.7 (`.github/workflows/release-rust-viewer.yml`), with `package.json` at `0.0.0-preview.19`. At [`9fae5c6e92`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/9fae5c6e92), in the dev container, `packages/core-wasm`'s vitest passed 1,103 tests (1 skipped) and its gc suite 23, and `replay:check` replayed 141 vector files with no difference. In headless Chromium the built bundle passed `test:browser` (9 of 9) and `test:csp` (11 of 11), the viewer's published policy, whose `script-src` needs `'wasm-unsafe-eval'`. CI runs neither of those two. Upstream's viewer tests on the Rust kernel passed 758 of 779, with 8 failures and 13 skipped.

## Known gaps

A typed signature mark uses only the fonts the viewer starts with, from its `plugins.signature.fonts` option. Changing the stamp plugin's `fonts` later with `updateSettings` has no effect.

A `printer` of your own doesn't hear an abort that comes after `preparePrint()` resolved. Call the prepared print's `destroy()`, or give its `print()` a signal.

Otherwise as in preview.17.
