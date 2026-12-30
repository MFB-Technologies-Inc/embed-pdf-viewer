/**
 * A command that takes files gets the ones its caller gave, as upstream's: a PDF dropped on the
 * viewer runs `document:open` with it, and the Attachments panel runs `attachment:add`.
 */
import { afterEach, beforeAll, expect, test } from 'vitest';
import type { Kernel } from '@embedpdf/core';
import { createLocalEngine } from '@embedpdf/engine';
import { CommandsToken } from '@embedpdf/plugin-commands';

import { WasmKernel, set_host_bytes_source, set_host_release } from '../wasm-node/epdf_web.js';
import { commandsPlugin, createKernel, kernelCounts, setWasmKernel } from '../src';
import { hostBytes, releaseHost } from '../src/engine-bridge';

let kernel: Kernel;

beforeAll(() => {
  setWasmKernel(WasmKernel);
  set_host_bytes_source(hostBytes);
  set_host_release(releaseHost);
});
afterEach(() => kernel.destroy());

test('a command gets the very files it is run with', async () => {
  const got: unknown[] = [];
  kernel = createKernel({
    engine: createLocalEngine({ runtime: { prefer: 'wasm' } }),
    plugins: [
      commandsPlugin({
        commands: [
          {
            id: 'take',
            label: 'Take',
            run: async (context) => {
              await Promise.resolve();
              got.push(...(context.args as { files: File[] }).files);
            },
          },
        ],
      }),
    ],
  });
  await kernel.start();
  const before = kernelCounts(kernel).hosts;
  const files = [new File(['%PDF'], 'a.pdf', { type: 'application/pdf' }), new File(['b'], 'b')];
  await kernel.capability(CommandsToken).execute('take', { args: { files } });
  expect(got).toHaveLength(2);
  expect(got[0]).toBe(files[0]);
  expect(got[1]).toBe(files[1]);
  // Released on the next macrotask.
  await new Promise((resolve) => setTimeout(resolve, 0));
  expect(kernelCounts(kernel).hosts).toBe(before);
});
