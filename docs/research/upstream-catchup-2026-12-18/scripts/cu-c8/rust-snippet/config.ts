// CU-C8 (2026-12-18): the bundle's own Vite config (packages/rust-viewer-bundle/vite.config.ts),
// building entry.ts as `embedpdf.js` into packages/viewer/main/dist-rust, where the viewer
// tests' fixture paths (`resolve(dist, '../../../engine/main/test/fixtures/...')`) still hold.
import path from 'node:path';
import { defineConfig, mergeConfig } from 'vite';
import base from './vite.config';

export default mergeConfig(
  base,
  defineConfig({
    build: {
      outDir: path.resolve(process.cwd(), '../viewer/main/dist-rust'),
      emptyOutDir: true,
      lib: {
        entry: { embedpdf: 'src/cu-c8-entry.ts' },
        formats: ['es'],
        fileName: (_format: string, entryName: string) => `${entryName}.js`,
      },
    },
  }),
);
