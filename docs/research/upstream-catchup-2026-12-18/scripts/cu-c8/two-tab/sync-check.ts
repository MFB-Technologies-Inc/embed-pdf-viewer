// CU-C1R (2026-12-18): copied from ../../upstream-catchup-2026-12-14/scripts/cu-c8/two-tab/sync-check.ts, unchanged but for this line.
/**
 * CU-C8 (2026-12-14), ruling R-2: one tab of the two-tab `sync: true` check. Copied into
 * packages/core-wasm/test by two-tab.sh for the run (that package depends on all it imports), and
 * removed after.
 *
 * The Rust kernel (epdf-web, `createKernel`) over the TypeScript local engine on this page (no
 * `rustSession`, so not the rehearsal open of CU-C6-D2), with the stage, interaction, annotation
 * and history plugins. `hello_world.pdf` opens with `sync: true`; `documentSync` (core-wasm's
 * doc.sync through the kernel) sends each local change as `stringifySyncChange` text on a
 * BroadcastChannel, and applies what the other tab sends. `window.__tab` is what two-tab.mjs
 * drives: create, move, undo, and the list and snapshot it compares.
 */
import { createLocalEngine } from '@embedpdf/engine';
import { parseSyncChange, stringifySyncChange } from '@embedpdf/engine-core';
import { AnnotationToken } from '@embedpdf/plugin-annotation';
import { HistoryToken } from '@embedpdf/plugin-history';
import { StageToken } from '@embedpdf/plugin-stage';
import {
  annotationPlugin,
  createKernel,
  documentSync,
  historyPlugin,
  interactionPlugin,
  stagePlugin,
} from '../src';
import { initWasm } from '../src/browser';
import pdfUrl from '../../engine/main/test/fixtures/hello_world.pdf?url';

const state = document.querySelector('#state')!;
const log: string[] = [];
const note = (line: string) => {
  log.push(line);
  state.textContent = log.join('\n');
};

await initWasm();
const bytes = new Uint8Array(await (await fetch(pdfUrl)).arrayBuffer());
const kernel = createKernel({
  engine: createLocalEngine({ runtime: { prefer: 'wasm' } }),
  plugins: [stagePlugin(), interactionPlugin(), annotationPlugin(), historyPlugin()],
});
await kernel.start();
await kernel.documents.open({ kind: 'bytes', id: 'doc', bytes }, { scope: ['*'], sync: true });
const stage = kernel.capability(StageToken, 'doc');
stage.setViewportSize({ width: 800, height: 600 });
const page = stage.listVisiblePages()[0].ref;
const annotation = kernel.capability(AnnotationToken, 'doc');
const history = kernel.capability(HistoryToken, 'doc');
const sync = documentSync(kernel, 'doc');

const channel = new BroadcastChannel('cu-c8-sync');
let sent = 0;
let applied = 0;
const failures: string[] = [];
sync.onChange((change) => {
  sent += 1;
  note(`sent ${change.records.length} record(s), op ${change.opId}`);
  channel.postMessage(stringifySyncChange(change));
});
channel.onmessage = async (message) => {
  try {
    const result = await sync.apply(await parseSyncChange(message.data as string));
    applied += 1;
    note(`applied: ${result.applied.length} applied, ${result.dropped.length} dropped`);
  } catch (error) {
    failures.push(String(error));
    note(`apply failed: ${String(error)}`);
  }
};

/** The annotations this tab shows, by sync key, with their rects. */
async function shown() {
  const rows = [];
  for (const item of annotation.list()) {
    const key = await sync.keyOf(item.ref);
    rows.push({ key: JSON.stringify(key), subtype: item.subtype, rect: item.rect });
  }
  return rows;
}

Object.assign(window, {
  __tab: {
    async create() {
      const { annotation: made } = await annotation.create(page, {
        subtype: 'square',
        rect: { x: 10, y: 10, width: 50, height: 50 },
      });
      return JSON.stringify(await sync.keyOf(made.ref));
    },
    async move(dx: number) {
      const [first] = annotation.list();
      const rect = { ...first.rect, x: first.rect.x + dx };
      await annotation.update(first.ref, { rect });
      return rect;
    },
    undo: () => history.undo(),
    canUndo: () => history.canUndo(),
    shown,
    snapshot: async () => (await sync.snapshot()).records.length,
    counts: () => ({ sent, applied, failures }),
  },
});
note('ready');
