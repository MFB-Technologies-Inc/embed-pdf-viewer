import { realpathSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { defineConfig, type Plugin } from 'vitest/config';

const here = path.dirname(fileURLToPath(import.meta.url));
const react = path.resolve(here, '../framework/react');
/** A package as the React framework resolves it, so a test and the framework share one copy. */
const fromReact = (name: string) => realpathSync(path.join(react, 'node_modules', name));

/**
 * `@embedpdf/core` as the React framework imports it, resolved to the Rust kernel's
 * (`src/redirect/core.ts`), as `packages/rust-viewer-bundle/vite.config.ts` resolves it for the
 * bundle. Every other importer, the redirect itself included, keeps the TypeScript package.
 */
function rustKernelForReact(): Plugin {
  return {
    name: 'rust-kernel-for-react',
    enforce: 'pre',
    resolveId(id, importer) {
      if (id !== '@embedpdf/core' || !importer) return null;
      const from = importer.replace(/^\0/, '').replace(/[?#].*$/, '');
      return path.resolve(from).startsWith(react + path.sep)
        ? path.join(here, 'src/redirect/core.ts')
        : null;
    },
  };
}

// `release.test.ts` needs `--expose-gc`, which only `vitest.gc.config.ts`'s
// pool passes (`test:gc`): vitest 2 reads `poolOptions` from the root config
// alone, so the flag cannot be scoped to one file within one run.
export default defineConfig({
  plugins: [rustKernelForReact()],
  resolve: {
    alias: [
      { find: /^react$/, replacement: fromReact('react') },
      { find: /^@testing-library\/react$/, replacement: fromReact('@testing-library/react') },
    ],
  },
  test: {
    include: ['test/**/*.test.ts'],
    exclude: ['test/release.test.ts'],
    // The DOM test still loads the Node build of the kernel, which reads its wasm from a
    // `file:` URL: transform it as Node code (`import.meta.url` stays a file URL).
    testTransformMode: { ssr: ['**/test/viewer-sync-render.test.ts'] },
  },
});
