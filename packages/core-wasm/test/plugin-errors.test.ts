/**
 * A `PluginError` the app throws keeps its code on the Rust kernel, as on upstream's: a document
 * whose source refuses with `conflict` fails with `conflict`, any other error with
 * `operation-failed`.
 */
import { describe, expect, test } from 'vitest';
import { CancelledError, PluginError } from '@embedpdf/core';
import { createLocalEngine } from '@embedpdf/engine';

import { bootKernel } from './support/both-kernels';

/** What opening a document whose source is `source` rejects with, on a kernel of its own. */
async function refusal(which: 'ts' | 'rust', source: () => Promise<never>) {
  const kernel = await bootKernel(which, createLocalEngine({ runtime: { prefer: 'wasm' } }), [
    'render',
  ]);
  try {
    const error = await kernel.documents.open(source as never).catch((e: unknown) => e);
    const { code, capability, message } = error as PluginError;
    return { isPluginError: error instanceof PluginError, code, capability, message };
  } finally {
    await kernel.destroy();
  }
}

describe.each(['ts', 'rust'] as const)('a source refuses (%s)', (which) => {
  const conflict = new PluginError('conflict', 'my-app', 'two documents have one id');
  const kept = {
    isPluginError: true,
    code: 'conflict',
    capability: 'my-app',
    message: 'two documents have one id',
  };

  test('with a PluginError, which keeps its code', async () => {
    expect(await refusal(which, () => Promise.reject(conflict))).toEqual(kept);
    const throws = () => {
      throw conflict;
    };
    expect(await refusal(which, throws)).toEqual(kept);
  });

  test('with a CancelledError, which cancels the open', async () => {
    expect(await refusal(which, () => Promise.reject(new CancelledError('mine')))).toMatchObject({
      isPluginError: true,
      code: 'operation-cancelled',
    });
  });

  test('with an error that only looks like a PluginError, which fails it', async () => {
    const lookalike = Object.assign(new Error('no'), {
      name: 'PluginError',
      code: 'conflict',
      capability: 'my-app',
    });
    expect(await refusal(which, () => Promise.reject(lookalike))).toMatchObject({
      isPluginError: true,
      code: 'operation-failed',
      capability: 'documents',
    });
  });

  test('with any other error, which fails it', async () => {
    expect(await refusal(which, () => Promise.reject(new Error('offline')))).toMatchObject({
      isPluginError: true,
      code: 'operation-failed',
      capability: 'documents',
    });
  });
});
