/**
 * A `PluginError` the app throws keeps its code on the Rust kernel, as on upstream's: a document
 * whose source refuses with `conflict` fails with `conflict`, any other error with
 * `operation-failed`.
 */
import { expect, test } from 'vitest';
import { PluginError } from '@embedpdf/core';
import { createLocalEngine } from '@embedpdf/engine';

import { bootKernel } from './support/both-kernels';

test.each(['ts', 'rust'] as const)("an app's PluginError keeps its code (%s)", async (which) => {
  const engine = createLocalEngine({ runtime: { prefer: 'wasm' } });
  const kernel = await bootKernel(which, engine, ['render']);
  try {
    const refusal = async (source: () => Promise<never>) => {
      const error = await kernel.documents.open(source as never).catch((e: unknown) => e);
      const { code, capability, message } = error as PluginError;
      return { isPluginError: error instanceof PluginError, code, capability, message };
    };
    const conflict = new PluginError('conflict', 'my-app', 'two documents have one id');
    expect(await refusal(() => Promise.reject(conflict))).toEqual({
      isPluginError: true,
      code: 'conflict',
      capability: 'my-app',
      message: 'two documents have one id',
    });
    expect(
      await refusal(() => {
        throw conflict;
      }),
    ).toMatchObject({ code: 'conflict', capability: 'my-app' });
    expect(await refusal(() => Promise.reject(new Error('offline')))).toMatchObject({
      code: 'operation-failed',
      capability: 'documents',
    });
  } finally {
    await kernel.destroy();
  }
});
