/**
 * Two viewers on one page: two kernels in one wasm instance, each with every plugin the viewer
 * registers. The second one has to start while the first is alive.
 */
import { afterEach, beforeAll, expect, test } from 'vitest';
import { createLocalEngine } from '@embedpdf/engine';
import type { Kernel } from '@embedpdf/core';
import { CommandsToken } from '@embedpdf/plugin-commands';
import { I18nToken } from '@embedpdf/plugin-i18n';
import { StampToken } from '@embedpdf/plugin-stamp';

import { WasmKernel, set_host_bytes_source, set_host_release } from '../wasm-node/epdf_web.js';
import * as shim from '../src';
import { hostBytes, releaseHost } from '../src/engine-bridge';

const { createKernel, setWasmKernel } = shim;

let kernels: Kernel[] = [];

beforeAll(() => {
  setWasmKernel(WasmKernel);
  set_host_bytes_source(hostBytes);
  set_host_release(releaseHost);
});
afterEach(async () => {
  await Promise.all(kernels.map((kernel) => kernel.destroy()));
  kernels = [];
});

/** What the viewer's chrome registers, each with its defaults. */
const everyPlugin = () => [
  shim.stagePlugin(),
  shim.renderPlugin(),
  shim.pageEditPlugin(),
  shim.interactionPlugin(),
  shim.feedbackPlugin(),
  shim.selectionPlugin(),
  shim.annotationPlugin(),
  shim.stampPlugin(),
  shim.actionsPlugin(),
  shim.formPlugin(),
  shim.signaturePlugin(),
  shim.linkPlugin(),
  shim.redactionPlugin(),
  shim.measurementPlugin(),
  shim.searchPlugin(),
  shim.i18nPlugin({ locales: [{ code: 'en', name: 'English', translations: {} }] }),
  shim.commandsPlugin(),
  shim.shellPlugin(),
  shim.metadataPlugin(),
  shim.viewManagerPlugin(),
  shim.historyPlugin(),
  shim.outlinePlugin(),
  shim.attachmentPlugin(),
  shim.fontsPlugin(),
];

async function start(): Promise<Kernel> {
  const engine = createLocalEngine({ runtime: { prefer: 'wasm' } });
  const kernel = createKernel({ engine, plugins: everyPlugin() });
  kernels.push(kernel);
  await kernel.start();
  return kernel;
}

test('a second viewer starts while the first is alive', async () => {
  const [first, second] = [await start(), await start()];
  const { library } = await second.capability(StampToken).createLibrary('Mine');
  expect(
    second
      .capability(StampToken)
      .listLibraries()
      .map((l) => l.id),
  ).toContain(library.id);
  expect(first.capability(StampToken).listLibraries()).toEqual([]);
});

test('a viewer starts again after another one on the page went away', async () => {
  const [first, second] = [await start(), await start()];
  kernels = [second];
  await first.destroy();
  await start();
  expect(second.capability(StampToken).listLibraries()).toEqual([]);
});

test("a viewer's translator stays its own while another one reads its own", async () => {
  const [first, second] = [await start(), await start()];
  const mine = first.capability(I18nToken);
  const translate = mine.getTranslator();
  const theirs = second.capability(I18nToken).getTranslator();
  // A change drops the answers kept for the reads.
  first.capability(CommandsToken).disableCategory('none');
  expect(mine.getTranslator()).toBe(translate);
  expect(second.capability(I18nToken).getTranslator()).toBe(theirs);
  // More answers than the bridge keeps, so the next read is decoded anew.
  for (let i = 0; i < 4200; i++) mine.hasKey(`key-${i}`);
  first.capability(CommandsToken).disableCategory('other');
  const again = mine.getTranslator();
  expect(again).toBe(translate);
  expect(again('none.such', { fallback: 'words' })).toBe('words');
});

test("a viewer's commands print the same after another viewer starts", async () => {
  const first = await start();
  const commands = first.capability(CommandsToken);
  commands.updateSettings({
    commands: [{ id: 'mine', label: 'Mine', labelParams: () => ({}), run: () => {} }],
  });
  const before = commands.getSettings().commands;
  expect(Object.keys(before[0]!)).toContain('labelParams');
  await start();
  commands.disableCategory('none');
  expect(Object.keys(commands.getSettings().commands[0]!)).toEqual(Object.keys(before[0]!));
});
