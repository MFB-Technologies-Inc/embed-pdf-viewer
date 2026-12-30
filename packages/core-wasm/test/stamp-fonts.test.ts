/**
 * A typed mark written in one of the stamp plugin's `fonts` (`packages/plugin/stamp/src/services/
 * asset-engine.ts`, `registerFont`), as the viewer's signature maker writes one: the font is read
 * and registered on the engine the first time a mark names it, and the mark embeds it.
 */
import { readFile } from 'node:fs/promises';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { afterEach, beforeAll, describe, expect, test, vi } from 'vitest';
import { createKernel as createUpstreamKernel, type Kernel } from '@embedpdf/core';
import { createLocalEngine } from '@embedpdf/engine';
import { annotationPlugin } from '@embedpdf/plugin-annotation';
import { interactionPlugin } from '@embedpdf/plugin-interaction';
import { stampPlugin, StampToken, type StampFont } from '@embedpdf/plugin-stamp';

import * as rust from '../src/index';
import { bootKernel, ended, type Which } from './support/both-kernels';

const here = dirname(fileURLToPath(import.meta.url));
let caveat: Uint8Array;
let kernel: Kernel | undefined;
beforeAll(async () => {
  const file = '../../default-signature-fonts/fonts/Caveat-Regular.ttf';
  caveat = new Uint8Array(await readFile(resolve(here, file)));
  // The Rust kernel's hosts, which `bootKernel` installs.
  await (await bootKernel('rust', localEngine())).destroy();
});
afterEach(async () => {
  await kernel?.destroy();
  kernel = undefined;
});

const localEngine = () => createLocalEngine({ runtime: { prefer: 'wasm' } });

async function boot(which: Which, fonts: StampFont[]) {
  const engine = localEngine();
  kernel =
    which === 'rust'
      ? rust.createKernel({
          engine,
          plugins: [rust.interactionPlugin(), rust.annotationPlugin(), rust.stampPlugin({ fonts })],
        })
      : createUpstreamKernel({
          engine,
          plugins: [interactionPlugin(), annotationPlugin(), stampPlugin({ fonts })],
        });
  await kernel.start();
  const stamp = kernel.capability(StampToken);
  const { library } = await stamp.createLibrary('Bob Singor', { kind: 'signatures' });
  const typed = (name: string, fontFamily: string, signal?: AbortSignal) =>
    stamp.createAsset(
      {
        libraryId: library.id,
        name,
        kind: 'signature',
        mark: { kind: 'text', text: 'Bob', fontFamily, fontSize: 36 },
      },
      { signal },
    );
  const keys = async () => (await engine.fonts.list()).map((font) => font.key);
  const saved = async () => new TextDecoder('latin1').decode(await stamp.exportLibrary(library.id));
  return { stamp, library, typed, keys, saved };
}

describe.each(['ts', 'rust'] satisfies Which[])('a typed mark’s font on the %s kernel', (which) => {
  test('is read and registered once, when a mark names it, and embedded', async () => {
    const load = vi.fn(async () => caveat);
    const other = vi.fn(async () => caveat);
    const { typed, keys, saved } = await boot(which, [
      { key: 'caveat', load },
      { key: 'other', load: other },
    ]);
    expect(await keys()).not.toContain('caveat');
    await Promise.all([typed('one', 'caveat'), typed('two', 'caveat')]);
    await typed('three', 'caveat');
    expect(load).toHaveBeenCalledTimes(1);
    expect(other).not.toHaveBeenCalled();
    expect(await keys()).toContain('caveat');
    expect(await saved()).toMatch(/\/BaseFont\s*\/[A-Z]{6}\+Caveat/);
  });

  test('that is a standard one, or none of the setting’s, reads nothing', async () => {
    const load = vi.fn(async () => caveat);
    const { typed } = await boot(which, [{ key: 'caveat', load }]);
    await typed('one', 'helvetica');
    const unknown = await ended(() => typed('two', 'nobody'));
    expect(unknown).toMatchObject({ ok: false });
    expect(load).not.toHaveBeenCalled();
  });

  test('that failed to load fails the mark, and is read again for the next', async () => {
    const load = vi.fn(async () => caveat).mockRejectedValueOnce(new Error('the font is away'));
    const { typed, stamp, library } = await boot(which, [{ key: 'caveat', load }]);
    const failed = await ended(() => typed('one', 'caveat'));
    expect(failed).toMatchObject({ ok: false, message: 'the font is away' });
    expect(stamp.listAssets(library.id)).toEqual([]);
    await typed('one', 'caveat');
    expect(load).toHaveBeenCalledTimes(2);
  });

  test('that never loads leaves the mark cancellable', async () => {
    const load = vi.fn(() => new Promise<Uint8Array>(() => {}));
    const { typed } = await boot(which, [{ key: 'caveat', load }]);
    const cancel = new AbortController();
    const answer = ended(() => typed('one', 'caveat', cancel.signal));
    await vi.waitFor(() => expect(load).toHaveBeenCalledTimes(1));
    cancel.abort(new Error('stop'));
    expect(await answer).toMatchObject({ ok: false, code: 'operation-cancelled' });
    // One that is cancelled already reads nothing.
    const late = await ended(() => typed('two', 'caveat', cancel.signal));
    expect(late).toMatchObject({ ok: false, code: 'operation-cancelled' });
    expect(load).toHaveBeenCalledTimes(1);
  });
});
