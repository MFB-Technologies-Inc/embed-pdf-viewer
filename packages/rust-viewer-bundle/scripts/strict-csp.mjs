/**
 * The viewer's own strict Content Security Policy check
 * (`packages/viewer/main/test/strict-csp.test.ts`) on this bundle: the file runs unchanged, with
 * this package's `dist/` in the place of the viewer's and an `embedpdf.js` that hands
 * `EmbedPDF.init` to `createViewer`. Build first (`pnpm run build:all`). Needs the Chromium the
 * viewer's check needs.
 */
import { spawnSync } from 'node:child_process';
import { cpSync, existsSync, mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const dist = resolve(here, '../dist');
const viewer = resolve(here, '../../viewer/main');
const place = resolve(viewer, 'dist');
/** Names the copy as this script's, so a run that was interrupted leaves nothing in the way. */
const mark = resolve(place, '.rust-viewer-bundle');

if (!existsSync(resolve(dist, 'index.js'))) {
  throw new Error('no dist/index.js here: run `pnpm run build:all` first');
}
if (existsSync(mark)) rmSync(place, { recursive: true });
if (existsSync(place)) {
  throw new Error(`${place} exists: move the viewer's own build away, this check needs its place`);
}

// Fails when another process made the folder meanwhile, before anything here would delete it.
mkdirSync(place);
let status = 1;
try {
  writeFileSync(mark, '');
  cpSync(dist, place, { recursive: true });
  writeFileSync(
    resolve(place, 'embedpdf.js'),
    "import { createViewer } from './index.js';\nexport default { init: createViewer };\n",
  );
  const run = spawnSync(
    'pnpm',
    ['exec', 'vitest', 'run', 'test/strict-csp.test.ts', ...process.argv.slice(2)],
    { cwd: viewer, stdio: 'inherit' },
  );
  status = run.status ?? 1;
} finally {
  rmSync(place, { recursive: true, force: true });
}
process.exit(status);
