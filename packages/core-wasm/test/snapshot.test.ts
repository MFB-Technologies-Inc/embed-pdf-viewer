/**
 * The snapshot tool on the Rust kernel: one snapshot read twice is one object, as upstream's. A
 * new one at each read kept the page layer rendering until the wasm instance ran out of memory.
 */
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { expect, test } from 'vitest';
import { createLocalEngine } from '@embedpdf/engine';
import { InteractionToken } from '@embedpdf/plugin-interaction/contract/host';
import { RenderToken } from '@embedpdf/plugin-render/contract/host';

import { bootKernel } from './support/both-kernels';

const here = dirname(fileURLToPath(import.meta.url));
const TEXT_PDF = resolve(here, '../../engine/main/test/fixtures/hello_world.pdf');

test.each(['ts', 'rust'] as const)(
  'a snapshot is one object while it is held (%s)',
  async (which) => {
    const engine = createLocalEngine({ runtime: { prefer: 'wasm' } });
    const kernel = await bootKernel(which, engine, ['render']);
    try {
      const bytes = new Uint8Array(readFileSync(TEXT_PDF));
      await kernel.documents.open({ kind: 'bytes', id: 'text', bytes }, { scope: ['*'] });
      const page = kernel.documents.listPages('text')[0].ref;
      const render = kernel.capability(RenderToken, 'text');
      const interaction = kernel.capability(InteractionToken, 'text');
      const click = () => {
        for (const phase of ['down', 'up'] as const) {
          interaction.dispatchPointer({
            phase,
            viewport: { x: 10, y: 10 },
            page: { ref: page, point: { x: 10, y: 10 }, scale: 1, rotation: 0 },
            modifiers: { shift: false, alt: false, ctrl: false, meta: false },
            pointerType: 'mouse',
          } as never);
        }
      };
      const heard: [unknown, unknown][] = [];
      render.onSnapshotChanged(({ snapshot }) => heard.push([snapshot, render.getSnapshot()]));
      interaction.activateTool('snapshot');
      click();
      const first = render.getSnapshot();
      expect(Object.keys(first!).sort()).toEqual(['image', 'page', 'rect']);
      expect(first!.image).toBeInstanceOf(Promise);
      expect(render.getSnapshot()).toBe(first);
      // The same box again is another snapshot, with a picture of its own.
      click();
      const second = render.getSnapshot();
      expect(second).not.toBe(first);
      expect(second!.rect).toEqual(first!.rect);
      render.clearSnapshot();
      expect(render.getSnapshot()).toBe(null);
      // Each event's snapshot is the one `getSnapshot()` answers then, as upstream's is. Keep these
      // lines: nothing else here fails when the two differ. The page layer that rendered without end
      // had another cause, a new object at each `getSnapshot()`, which `toBe(first)` above refuses.
      for (const [snapshot, now] of heard) expect(snapshot).toBe(now);
      const told = heard.map(([snapshot]) => snapshot).filter((snapshot) => snapshot !== null);
      expect(told).toHaveLength(2);
      expect(told[0]).toBe(first);
      expect(told[1]).toBe(second);
      await expect(second!.image).rejects.toMatchObject({ code: 'operation-cancelled' });
    } finally {
      await kernel.destroy();
    }
  },
);
