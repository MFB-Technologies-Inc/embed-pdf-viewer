/**
 * Two viewers on one page: two kernels in one wasm instance, each with every plugin the viewer
 * registers. The second one has to start while the first is alive.
 */
import { afterEach, beforeAll, expect, test } from 'vitest';
import { createLocalEngine } from '@embedpdf/engine';
import type { Kernel } from '@embedpdf/core';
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
