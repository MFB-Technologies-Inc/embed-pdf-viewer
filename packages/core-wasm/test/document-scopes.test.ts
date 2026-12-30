/**
 * What a document's scope hands out while its document closes and another one opens under the same
 * id: `kernel.capability(token, id)` answers the open document's own capability, one object while
 * it is open, and one kept from the closed document refuses instead of reaching the new one. Each
 * runs over upstream's TypeScript kernel too, which the Rust one has to match.
 */
import { readFile } from 'node:fs/promises';
import { beforeAll, describe, expect, test, vi } from 'vitest';
import { createLocalEngine } from '@embedpdf/engine';
import { DocumentsToken, type Engine, type Kernel } from '@embedpdf/core';
import { AnnotationToken } from '@embedpdf/plugin-annotation';
import { CommandsToken } from '@embedpdf/plugin-commands';
import { MetadataToken } from '@embedpdf/plugin-metadata';

import { bootKernel, ended, type Which } from './support/both-kernels';

let bytes: Uint8Array;
beforeAll(async () => {
  bytes = new Uint8Array(
    await readFile(new URL('../../engine/main/test/fixtures/hello_world.pdf', import.meta.url)),
  );
});

/** The local engine, with every document's `close()` held until `letGo()`. */
function slowToClose(): { engine: Engine; letGo(): void } {
  const engine = createLocalEngine({ runtime: { prefer: 'wasm' } });
  let letGo!: () => void;
  const held = new Promise<void>((resolve) => (letGo = resolve));
  const open = engine.open.bind(engine);
  vi.spyOn(engine, 'open').mockImplementation(((...args: Parameters<Engine['open']>) =>
    open(...args).then((handle) => {
      const close = handle.close.bind(handle);
      handle.close = (() => held.then(() => close())) as typeof handle.close;
      return handle;
    })) as unknown as Engine['open']);
  return { engine, letGo };
}

const openAs = (kernel: Kernel, id: string) =>
  kernel.documents.open({ kind: 'bytes', id, bytes: bytes.slice() }, { scope: ['*'] } as never);

describe.each(['ts', 'rust'] satisfies Which[])(
  'a document id used again, on the %s kernel',
  (which) => {
    test('keeps the new document’s capability when the old one’s close ends', async () => {
      const { engine, letGo } = slowToClose();
      const kernel = await bootKernel(which, engine, ['commands']);
      try {
        await openAs(kernel, 'a');
        const old = kernel.capability(AnnotationToken, 'a');

        const closing = kernel.documents.close('a');
        const opening = openAs(kernel, 'a');
        // The first moment the new document has a capability to give.
        const first = new Promise<unknown>((resolve) => {
          kernel.documents.onOpened(() => resolve(kernel.capability(AnnotationToken, 'a')));
        });
        letGo();
        await Promise.all([closing, opening]);
        const mine = await first;
        expect(mine).not.toBe(old);

        // Past every event of the close, and past a change of the documents.
        await openAs(kernel, 'b');
        expect(kernel.capability(AnnotationToken, 'a')).toBe(mine);
        expect(kernel.tryCapability(AnnotationToken, 'a')).toBe(mine);
        expect(kernel.documents.list().map(({ id }) => id)).toEqual(['a', 'b']);
      } finally {
        await kernel.destroy();
      }
    }, 30_000);

    test('a capability kept from the closed document does not reach the new one', async () => {
      const kernel = await bootKernel(which, createLocalEngine({ runtime: { prefer: 'wasm' } }));
      try {
        await openAs(kernel, 'a');
        const old = kernel.capability(MetadataToken, 'a');
        await kernel.documents.close('a');
        await openAs(kernel, 'a');

        expect(await ended(() => old.update({ title: 'from the closed tab' }))).toMatchObject({
          ok: false,
          code: 'instance-closed',
        });
        expect(kernel.documents.get('a')).toMatchObject({ hasUnsavedChanges: false });
        await kernel.capability(MetadataToken, 'a').update({ title: 'from the open tab' });
        expect(kernel.documents.get('a')).toMatchObject({ hasUnsavedChanges: true });
      } finally {
        await kernel.destroy();
      }
    }, 30_000);

    test('a workspace plugin’s view of the id is one object throughout, and follows the id', async () => {
      const kernel = await bootKernel(which, createLocalEngine({ runtime: { prefer: 'wasm' } }), [
        'commands',
      ]);
      try {
        const commands = kernel.capability(CommandsToken, 'a');
        const documents = kernel.capability(DocumentsToken, 'a');
        expect(documents.get()).toBeNull();

        await openAs(kernel, 'b');
        await openAs(kernel, 'a');
        expect(kernel.capability(CommandsToken, 'a')).toBe(commands);
        expect(kernel.capability(DocumentsToken, 'a')).toBe(documents);
        expect(kernel.capability(DocumentsToken, 'b')).not.toBe(documents);
        expect(documents.get()).toMatchObject({ id: 'a' });

        await kernel.documents.close('a');
        expect(documents.get()).toBeNull();
        expect(kernel.capability(DocumentsToken, 'a')).toBe(documents);

        await openAs(kernel, 'a');
        expect(documents.get()).toMatchObject({ id: 'a' });
        expect(kernel.capability(DocumentsToken, 'a')).toBe(documents);
      } finally {
        await kernel.destroy();
      }
    }, 30_000);
  },
);
