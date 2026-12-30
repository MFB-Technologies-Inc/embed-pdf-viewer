# @mfb/embedpdf-rust-viewer

Evaluation only. The full EmbedPDF viewer running on the Rust kernel and plugins
(`crates/epdf-web`, through `@embedpdf/core-wasm`), as one self-contained folder: the viewer, the
kernel's wasm, PDFium's wasm, the engine's workers and Preact. No peer dependencies, no Rust
toolchain, no Vite plugin on the consumer side.

## Use

```sh
npm i ./vendor/mfb-embedpdf-rust-viewer-0.0.0-preview.6.tgz
```

```ts
import { createViewer, buildInfo } from '@mfb/embedpdf-rust-viewer';

const el = await createViewer({ target: '#viewer', src: '/report.pdf' });
el.addEventListener('epdf:ready', () => {
  const viewer = el.viewer!;
  console.log(viewer.documents.list());
});
console.log('Rust viewer from', buildInfo.commit);
```

Give `#viewer` a height. `createViewer` takes every `EmbedPDF.init` option (`theme`, `disable`,
`readOnly`, `documents`, `onReady`, ...).

An `<embedpdf-viewer src="/report.pdf">` in the page's HTML works too, once the page imports the
bundle. The import starts loading the kernel right away, so a page that shows no viewer still
downloads it. To hear `epdf:ready` from such an element, `await initKernel()` and add the listener before
you await anything else, or the event can be over. If the kernel can't load, the console says why, and the
next `createViewer` fetches its wasm again. When a chunk of the viewer's own is what failed, reload the
page: the browser can keep that failure for as long as the page lives.

Assets resolve relative to the bundle (`new URL(..., import.meta.url)`), so Vite, webpack 5 and
Rspack emit them into the app's build, and a plain `<script type="module">` works when `dist/` is
served as a folder. If a bundler loses them, copy `dist/` to a static path and pass
`engine: { assetsUrl: '/embedpdf/' }`.

Known gaps: signatures are drawn without sealing (no WebCrypto signer host is wired).

## Build (in the devcontainer)

```sh
pnpm --filter @mfb/embedpdf-rust-viewer build:all      # eval bootstrap + Rust wasm + this bundle
pnpm --filter @mfb/embedpdf-rust-viewer pack:tarball   # -> packages/rust-viewer-bundle/*.tgz
```

`pnpm --filter @mfb/embedpdf-rust-viewer test:csp` runs the viewer's strict Content Security Policy
check (`packages/viewer/main/test/strict-csp.test.ts`) on the built bundle, in Chromium. The policy
is the one the viewer publishes, unchanged: `script-src` needs `'wasm-unsafe-eval'` for the kernel's
wasm as it does for PDFium's.

`pnpm --filter @mfb/embedpdf-rust-viewer test:browser` opens the built bundle in Chromium, with an
element in the HTML and with `createViewer`.

`build:all` needs the devcontainer's toolchain (wasm-bindgen-cli 0.2.127, binaryen 133) and
`.devcontainer/setup.sh` to have run. Bump `version` before each tarball you hand out, so installs
don't reuse a cached copy.
