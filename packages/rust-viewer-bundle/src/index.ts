/**
 * The viewer on the Rust kernel, for apps outside this repo.
 *
 * ```ts
 * import { createViewer } from '@mfb/embedpdf-rust-viewer';
 * const el = await createViewer({ target: '#viewer', src: '/report.pdf' });
 * el.addEventListener('epdf:ready', () => el.viewer!.execute('zoom:in'));
 * ```
 *
 * The snippet door (`packages/viewer/main/src/doors/snippet.ts`) with
 * `@embedpdf/core` and `@embedpdf/plugin-*` redirected to the Rust kernel by
 * this package's Vite config.
 *
 * Loading the door defines `<embedpdf-viewer>`, and one that is already in the
 * page's HTML mounts at once. So the kernel's wasm and its hosts come first,
 * and the door after them, in an import of its own; the Vite config makes the
 * door define the element once its engine is registered. Both start as this module
 * loads, so an element in the HTML needs no code. The cost: a page that imports
 * the bundle and shows no viewer has downloaded the kernel.
 */
import { kernelCounts } from '@embedpdf/core-wasm';
import { initWasm } from '@embedpdf/core-wasm/browser';
import type { InitOptions } from '../../viewer/main/src/doors/snippet';
import { installHosts } from './hosts';

declare const __BUILD_INFO__: {
  commit: string;
  branch: string;
  dirty: boolean;
  builtAt: string;
};

/** The commit this bundle was built from. */
export const buildInfo = __BUILD_INFO__;

/** `first`'s promise, shared until it rejects: the next call then tries again. */
function once<T>(first: () => Promise<T>): () => Promise<T> {
  let running: Promise<T> | undefined;
  return () => {
    running ??= first().catch((error: unknown) => {
      running = undefined;
      throw error;
    });
    return running;
  };
}

/** The door, which defines the element: never before the kernel is there to build with. */
const openDoor = once(async () => {
  await initWasm();
  installHosts();
  return (await import('../../viewer/main/src/doors/snippet')).default;
});

/**
 * Load the Rust kernel's wasm, install its hosts and define `<embedpdf-viewer>`. Idempotent;
 * `createViewer` calls it.
 */
export async function initKernel(): Promise<void> {
  await openDoor();
}

/** `EmbedPDF.init` on the Rust kernel: create an <embedpdf-viewer>, configure it, append it to `target`. */
export async function createViewer(options: InitOptions) {
  const EmbedPDF = await openDoor();
  // Page geometry through the Rust engine core linked into the PDFium payload;
  // the engine falls back to TypeScript on a payload built without it.
  return EmbedPDF.init({
    ...options,
    engine: options.engine ?? { rustRouting: { rustReads: true } },
  });
}

// For the elements in the page's HTML. On a server there are none.
if (typeof customElements !== 'undefined') {
  openDoor().catch((error: unknown) => {
    console.error('[embedpdf] the Rust kernel failed to load, so no viewer can start:', error);
  });
}

/** Live sizes of the kernel's tables, for chasing leaks from the console. */
export { kernelCounts };

/**
 * The trust ports the signature options `trust` and `timestampTrust` name, as the viewer exports
 * them. This package's Vite config resolves them to `packages/core-wasm/src/redirect/
 * core-signature.ts`: each returns a description the Rust signature plugin builds its own port
 * from.
 */
export { combineTrust, trustedCertificates } from '../../core-wasm/src/redirect/core-signature';
