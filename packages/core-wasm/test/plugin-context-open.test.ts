/**
 * `isOpen()` and `whileOpen(task)` on the context an init-only JS plugin gets (#1211), as
 * upstream's `PluginContext` has them (`packages/core/main/src/types.ts`) and
 * `packages/core/main/test/{cancellable,plugin-context}.test.ts` pin them: open from init, false
 * from the start of the close (a document plugin's document, a workspace plugin's kernel), also
 * to a store subscriber the close tells; `whileOpen` settles as its task does while open, and a
 * close rejects it `instance-closed` at once and aborts the task; once closed it rejects at once.
 * Its promise carries `abort()`, as `cancellable`'s does: it rejects `operation-cancelled` at once
 * and aborts the task, and a close after it changes nothing.
 */
import { readFile } from 'node:fs/promises';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { afterEach, beforeAll, describe, expect, test } from 'vitest';
import { createLocalEngine } from '@embedpdf/engine';
import { isPluginError, type Engine, type Kernel } from '@embedpdf/core';

import { WasmKernel, set_host_bytes_source, set_host_release } from '../wasm-node/epdf_web.js';
import { commandsPlugin, createKernel, interactionPlugin, setWasmKernel } from '../src';
import { hostBytes, releaseHost } from '../src/engine-bridge';

const here = dirname(fileURLToPath(import.meta.url));
const fixtures = resolve(here, '..', '..', 'engine', 'main', 'test', 'fixtures');

interface OpenContext {
  isOpen(): boolean;
  whileOpen<T>(task: Promise<T>): Promise<T> & { abort(reason?: unknown): void };
}

let bytes: Uint8Array;
let kernel: Kernel | undefined;

beforeAll(async () => {
  setWasmKernel(WasmKernel);
  set_host_bytes_source(hostBytes);
  set_host_release(releaseHost);
  bytes = new Uint8Array(await readFile(resolve(fixtures, 'unsigned_sigfield.pdf')));
});
afterEach(async () => {
  await kernel?.destroy();
  kernel = undefined;
});

/** A task that settles when the test says, and records an `abort()`. */
function task<T>() {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>((done) => (resolve = done)) as Promise<T> & {
    abort(reason?: unknown): void;
    aborted: unknown[];
  };
  promise.aborted = [];
  promise.abort = (reason) => void promise.aborted.push(reason);
  return { promise, resolve };
}

async function rejection(promise: Promise<unknown>): Promise<unknown> {
  try {
    await promise;
  } catch (error) {
    return error;
  }
  throw new Error('expected a rejection');
}

describe('a workspace JS plugin', () => {
  test('is open from init until the kernel is destroyed; whileOpen settles as its task does', async () => {
    let ctx!: OpenContext;
    const k = createKernel({
      engine: {} as Engine,
      plugins: [commandsPlugin(), { id: 'probe', init: (c: OpenContext) => void (ctx = c) }],
    });
    kernel = k;
    await k.start();
    expect(ctx.isOpen()).toBe(true);
    const done = task<number>();
    const kept = ctx.whileOpen(done.promise);
    done.resolve(7);
    await expect(kept).resolves.toBe(7);
    expect(done.promise.aborted).toEqual([]);

    const pending = task<number>();
    const waiting = ctx.whileOpen(pending.promise);
    const destroying = k.destroy();
    expect(ctx.isOpen()).toBe(false);
    const error = await rejection(waiting);
    expect(isPluginError(error, 'instance-closed')).toBe(true);
    expect((error as Error).message).toBe('the instance closed during the call');
    expect(pending.promise.aborted).toHaveLength(1);
    await destroying;
    kernel = undefined;

    // An instance already closed rejects at once.
    const late = task<number>();
    expect(isPluginError(await rejection(ctx.whileOpen(late.promise)), 'instance-closed')).toBe(
      true,
    );
  });
});

describe("whileOpen's abort()", () => {
  test('rejects operation-cancelled at once, aborts the task once, and lets go of the lifetime', async () => {
    let ctx!: OpenContext;
    const k = createKernel({
      engine: {} as Engine,
      plugins: [commandsPlugin(), { id: 'probe', init: (c: OpenContext) => void (ctx = c) }],
    });
    kernel = k;
    await k.start();
    const pending = task<number>();
    const waiting = ctx.whileOpen(pending.promise);
    expect(typeof waiting.abort).toBe('function');
    waiting.abort('enough');
    const error = await rejection(waiting);
    expect(isPluginError(error, 'operation-cancelled')).toBe(true);
    expect((error as Error).message).toBe('operation cancelled');
    expect((error as { cause?: unknown }).cause).toBe('enough');
    expect(pending.promise.aborted).toEqual(['enough']);
    // A second stop, the close here, aborts nothing more.
    waiting.abort('again');
    await k.destroy();
    kernel = undefined;
    expect(pending.promise.aborted).toEqual(['enough']);
  });
});

describe('a document JS plugin', () => {
  test('is closed from the start of its document close, also to the store subscribers it tells', async () => {
    let ctx: OpenContext | undefined;
    const k = createKernel({
      engine: createLocalEngine({ runtime: { prefer: 'wasm' } }),
      plugins: [
        interactionPlugin(),
        { id: 'probe', scope: 'document', init: (c: OpenContext) => void (ctx = c) },
      ],
    });
    kernel = k;
    await k.start();
    k.documents.openAll([{ source: { kind: 'bytes', id: 'a', bytes }, scope: ['*'] }]);
    await expect.poll(() => ctx, { timeout: 15_000 }).toBeDefined();
    expect(ctx!.isOpen()).toBe(true);

    const pending = task<string>();
    const waiting = ctx!.whileOpen(pending.promise);
    const heard: boolean[] = [];
    const off = k.subscribe(() => heard.push(ctx!.isOpen()));
    // At the close's first step: before the plugins' teardown and the close's event.
    const order: string[] = [];
    k.documents.onClosed(() => order.push('closed'));
    void waiting.catch(() => order.push('rejected'));
    const closing = k.documents.close('a');
    const error = await rejection(waiting);
    expect(isPluginError(error, 'instance-closed')).toBe(true);
    expect(pending.promise.aborted).toHaveLength(1);
    await closing;
    expect(order).toEqual(['rejected', 'closed']);
    // The shim tells its store subscribers once a frame (`src/kernel.ts`): wait for that one.
    await expect.poll(() => heard.length, { timeout: 15_000 }).toBeGreaterThan(0);
    off();
    // Every subscriber call from the close's first step on hears it closed.
    expect(heard.every((open) => open === false)).toBe(true);
    expect(ctx!.isOpen()).toBe(false);
    const late = task<string>();
    expect(isPluginError(await rejection(ctx!.whileOpen(late.promise)), 'instance-closed')).toBe(
      true,
    );
  });
});
