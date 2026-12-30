/**
 * Refs JavaScript has dropped are released, and a capability's own
 * (pinned) refs never are. A `FinalizationRegistry` callback runs when the
 * engine chooses, so these force it: this file's vitest project runs with
 * `--expose-gc` (`vitest.gc.config.ts`).
 */
import { readFile } from 'node:fs/promises';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { afterEach, beforeAll, describe, expect, test, vi } from 'vitest';
import { createLocalEngine } from '@embedpdf/engine';
import { DocumentsToken, type Kernel } from '@embedpdf/core';
import { InteractionToken } from '@embedpdf/plugin-interaction';
import { StageToken } from '@embedpdf/plugin-stage';
import { RenderToken } from '@embedpdf/plugin-render/contract/host';

import { WasmKernel, set_host_bytes_source, set_host_release } from '../wasm-node/epdf_web.js';
import { clientSync, serverSync } from '@embedpdf/core';
import {
  createKernel,
  documentSync,
  interactionPlugin,
  kernelCounts,
  renderPlugin,
  setWasmKernel,
  stagePlugin,
} from '../src';
import { Wire, type RustKernel, type RustKernelClass } from '../src/proxy';
import { hostBytes, releaseHost, type EngineBridge } from '../src/engine-bridge';

const here = dirname(fileURLToPath(import.meta.url));
const fixtures = resolve(here, '..', '..', 'engine', 'main', 'test', 'fixtures');

const gc = (globalThis as { gc?: () => void }).gc;

/** Collect until `done()` holds, a turn between tries so the registry's
 *  cleanup callbacks get to run; false if it never does. */
async function collectUntil(done: () => boolean): Promise<boolean> {
  for (let i = 0; i < 20; i++) {
    gc!();
    await new Promise((r) => setTimeout(r, 0));
    if (done()) return true;
  }
  return false;
}

let bytes: Uint8Array;
let kernel: Kernel | undefined;

beforeAll(async () => {
  setWasmKernel(WasmKernel);
  // As `initWasm()` installs them in the browser.
  set_host_bytes_source(hostBytes);
  set_host_release(releaseHost);
  bytes = new Uint8Array(await readFile(resolve(fixtures, 'two_page_sigfield.pdf')));
});
afterEach(async () => {
  vi.restoreAllMocks();
  await kernel?.destroy();
  kernel = undefined;
});

async function openFixture(): Promise<Kernel> {
  const engine = createLocalEngine({ runtime: { prefer: 'wasm' } });
  const k = createKernel({ engine, plugins: [stagePlugin(), interactionPlugin(), renderPlugin()] });
  kernel = k;
  await k.start();
  const ready = new Promise<void>((done) => {
    const off = k.documents.onOpened(() => {
      off();
      done();
    });
  });
  k.documents.openAll([{ source: { kind: 'bytes', id: 'fixture', bytes }, scope: ['*'] }]);
  await ready;
  return k;
}

describe('releasing refs JavaScript has dropped', () => {
  test('the pool exposes gc()', () => {
    expect(typeof gc).toBe('function');
  });

  test('a dropped unsubscribe is released; a pinned capability ref survives', async () => {
    const k = await openFixture();
    const describe = vi.spyOn(WasmKernel.prototype, 'capability');
    const stage = k.capability(StageToken);
    const rust = describe.mock.contexts[0] as WasmKernel;
    const description = JSON.parse(describe.mock.results[0].value as string);
    expect(description.getCamera).toMatchObject({ pinned: true });
    const camera = stage.getCamera();

    // Let whatever the setup left behind go first: `openFixture`'s
    // `onOpened` listener holds its own `off`, which is collected (and its
    // ref released) only once the kernel has released the listener.
    await collectUntil(() => false);
    const before = kernelCounts(k).refs;
    // Dropped as soon as this statement ends: nothing keeps the function.
    stage.onPageChanged(() => {});
    expect(kernelCounts(k).refs).toBe(before + 1);

    expect(await collectUntil(() => kernelCounts(k).refs === before)).toBe(true);

    // The same release, asked for a capability's own member, does nothing:
    // the memoized description hands that id out again.
    rust.release_ref(description.getCamera.$ref);
    await collectUntil(() => false);
    expect(kernelCounts(k).refs).toBe(before);
    expect(stage.getCamera()).toEqual(camera);
  });
});

describe('a loose ref the kernel hands out again', () => {
  // A stamp ghost's `preview` is one ref while the stamp is the same
  // (CU-C6a fix round 2): a layer that dropped it can read the ghost again
  // after its function is collected and before its release has run.
  test.each(['direct', 'nested'] as const)(
    '%s ref gets a new function and cancels its pending release',
    async (shape) => {
      const wire = new Wire({ host: () => undefined, hold: () => 0 } as unknown as EngineBridge);
      const released: number[] = [];
      wire.attach({ release_ref: (id: number) => released.push(id) } as unknown as RustKernel);
      const ref = { $ref: 7, reusable: true };
      const decodeRef = () =>
        shape === 'direct' ? wire.decode(ref) : (wire.decode({ nl: ref }) as { nl: unknown }).nl;
      const first = new WeakRef(decodeRef() as object);
      // A turn later the function is no longer kept for the job that made it.
      await new Promise((r) => setTimeout(r, 0));
      // No `deref()` before the collection: one keeps the target for the job.
      gc!();
      gc!();
      expect(first.deref()).toBeUndefined();
      // Collected, and its release not run yet: that runs in a later task.
      const again = decodeRef();
      expect(typeof again).toBe('function');
      await collectUntil(() => false);
      expect(released).toEqual([]);
      expect(typeof again).toBe('function');
    },
  );

  test('any other loose ref decoded again after it was dropped still throws', async () => {
    const wire = new Wire({ host: () => undefined, hold: () => 0 } as unknown as EngineBridge);
    wire.attach({ release_ref: () => {} } as unknown as RustKernel);
    vi.spyOn(console, 'error').mockImplementation(() => {});
    const first = new WeakRef(wire.decode({ $ref: 8 }) as object);
    await new Promise((r) => setTimeout(r, 0));
    gc!();
    gc!();
    expect(first.deref()).toBeUndefined();
    expect(() => wire.decode({ $ref: 8 })).toThrow(
      '[core-wasm] ref 8 decoded again after it was dropped',
    );
  });
});

describe('releasing JavaScript functions Rust has dropped', () => {
  test('an unregistered handler gives its functions back, however many times', async () => {
    const k = await openFixture();
    const interaction = k.capability(InteractionToken);
    const start = kernelCounts(k).fns;
    for (let i = 0; i < 200; i++) {
      const off = interaction.registerHandler({
        id: `probe-${i}`,
        priority: 1,
        onPointerDown: () => false,
        onPointerMove: () => {},
      });
      if (i === 0) expect(kernelCounts(k).fns).toBe(start + 2);
      off();
    }
    expect(kernelCounts(k).fns).toBe(start);
  });

  test('a function passed twice lives until Rust drops both', async () => {
    const k = await openFixture();
    const interaction = k.capability(InteractionToken);
    const start = kernelCounts(k).fns;
    const onPointerDown = () => false;
    const first = interaction.registerHandler({ id: 'a', priority: 1, onPointerDown });
    const second = interaction.registerHandler({ id: 'b', priority: 1, onPointerDown });
    expect(kernelCounts(k).fns).toBe(start + 1);
    first();
    expect(kernelCounts(k).fns).toBe(start + 1);
    second();
    expect(kernelCounts(k).fns).toBe(start);
  });

  test('a released id called from Rust throws loudly', () => {
    const wire = new Wire({ host: () => undefined, hold: () => 0 } as unknown as EngineBridge);
    const error = vi.spyOn(console, 'error').mockImplementation(() => {});
    const spec = wire.encode(() => 1) as { $fn: string };
    const id = spec.$fn.slice('js:'.length);
    expect(wire.callJs(id, '[]')).toBe(1);
    wire.releaseJs(id);
    expect(() => wire.callJs(id, '[]')).toThrow(`[core-wasm] js function ${id} was released`);
    expect(error).toHaveBeenCalled();
  });

  test('a release while a promise carries the function waits for the next task', async () => {
    const wire = new Wire({ host: () => undefined, hold: () => 0 } as unknown as EngineBridge);
    const f = () => 2;
    const spec = wire.encode(() => Promise.resolve(f)) as { $fn: string };
    const answer = (await wire.callJs(spec.$fn.slice('js:'.length), '[]')) as { $fn: string };
    const id = answer.$fn.slice('js:'.length);

    // The kernel has not read the settled value yet: its release of the
    // same function, from some other call, leaves `f` where it is.
    wire.releaseJs(id);
    expect(wire.callJs(id, '[]')).toBe(2);

    await new Promise((r) => setTimeout(r, 0));
    const error = vi.spyOn(console, 'error').mockImplementation(() => {});
    wire.releaseJs(id);
    expect(() => wire.callJs(id, '[]')).toThrow(`[core-wasm] js function ${id} was released`);
    expect(error).toHaveBeenCalled();
  });

  test('a second release of one id warns', () => {
    const wire = new Wire({ host: () => undefined, hold: () => 0 } as unknown as EngineBridge);
    const warn = vi.spyOn(console, 'warn').mockImplementation(() => {});
    const spec = wire.encode(() => 1) as { $fn: string };
    const id = spec.$fn.slice('js:'.length);
    wire.releaseJs(id);
    expect(warn).not.toHaveBeenCalled();
    wire.releaseJs(id);
    expect(warn).toHaveBeenCalledWith(`[core-wasm] release_js(${id}): already released`);
  });
});

describe('a finished print', () => {
  test.each(['stage', 'stagePdf'] as const)(
    'through %s leaves nothing behind once its document closed',
    async (member) => {
      const staged = async () => ({ print: async () => {}, destroy: () => {} });
      const printer = { stage: staged, [member]: staged };
      const engine = createLocalEngine({ runtime: { prefer: 'wasm' } });
      const k = createKernel({ engine, plugins: [], printer });
      kernel = k;
      await k.start();
      await k.documents.open({ kind: 'bytes', id: 'a', bytes: bytes.slice() }, {
        scope: ['*'],
      } as never);
      const counted = () => {
        const { fns, heldFns, refs, hosts } = kernelCounts(k);
        return { fns, heldFns, refs, hosts };
      };
      await collectUntil(() => false);
      const before = counted();
      // In functions of their own, so nothing here outlives them.
      const signalled = async (signal?: AbortSignal) => {
        await k.documents.print('a', { signal });
        const prepared = await k.documents.preparePrint('a', { signal });
        await prepared.print({ signal });
        prepared.destroy();
      };
      const late = new AbortController();
      const printAll = async () => {
        for (let i = 0; i < 5; i++) await signalled();
        for (let i = 0; i < 5; i++) await signalled(late.signal);
      };
      await printAll();
      await k.documents.close('a');
      await collectUntil(() => false);
      // The document's own bytes went with it.
      expect(counted()).toEqual({ ...before, hosts: before.hosts - 1 });
    },
  );
});

describe('a closed document', () => {
  test('gives its images back once its capabilities are collected', async () => {
    const bridges: EngineBridge[] = [];
    setWasmKernel(function (...args: ConstructorParameters<RustKernelClass>) {
      bridges.push(args[1]);
      return new WasmKernel(...args);
    } as unknown as RustKernelClass);
    try {
      const k = await openFixture();
      const [bridge] = bridges;
      const ready = new Promise<void>((done) => {
        const off = k.documents.onOpened((event) => {
          if (event.documentId !== 'second') return;
          off();
          done();
        });
      });
      k.documents.openAll([{ source: { kind: 'bytes', id: 'second', bytes }, scope: ['*'] }]);
      await ready;
      // In a function of its own, so nothing here outlives it.
      const render = async () => {
        const stage = k.capability(StageToken, 'second');
        stage.setViewportSize({ width: 800, height: 600 });
        const page = stage.listVisiblePages()[0].ref;
        await k.capability(RenderToken, 'second').renderPage(page, { width: 100, format: 'bmp' });
      };
      await render();
      await new Promise((r) => setTimeout(r, 0));
      const held = bridge.counts().hosts;
      expect(held).toBeGreaterThan(0);

      const release = vi.spyOn(bridge, 'release');
      await k.documents.close('second');
      expect(await collectUntil(() => release.mock.calls.length > 0)).toBe(true);
      await new Promise((r) => setTimeout(r, 0));
      expect(bridge.counts().hosts).toBeLessThan(held);
    } finally {
      setWasmKernel(WasmKernel);
    }
  });
});

describe("a document's bytes", () => {
  /** Open `source` on `k` and run `opened` with the host id its bytes were
   *  held under. */
  async function heldId(k: Kernel, bridge: EngineBridge, open: () => void): Promise<number> {
    const hold = vi.spyOn(bridge, 'hold');
    open();
    const call = hold.mock.calls.findIndex(([value]) => value instanceof Uint8Array);
    expect(call).toBeGreaterThanOrEqual(0);
    return hold.mock.results[call]!.value as number;
  }

  test('cross as a host handle, released with the session', async () => {
    const bridges: EngineBridge[] = [];
    setWasmKernel(function (...args: ConstructorParameters<RustKernelClass>) {
      bridges.push(args[1]);
      return new WasmKernel(...args);
    } as unknown as RustKernelClass);
    try {
      const k = await openFixture();
      const ready = new Promise<void>((done) => {
        const off = k.documents.onOpened((event) => {
          if (event.documentId !== 'second') return;
          off();
          done();
        });
      });
      const second = bytes.slice();
      const id = await heldId(k, bridges[0]!, () =>
        k.documents.openAll([
          { source: { kind: 'bytes', id: 'second', bytes: second }, scope: ['*'] },
        ]),
      );
      await ready;
      expect(hostBytes(id)).toBe(second);

      await k.documents.close('second');
      const released = () => {
        try {
          hostBytes(id);
          return false;
        } catch (error) {
          return /released/.test(String(error));
        }
      };
      const quiet = vi.spyOn(console, 'error').mockImplementation(() => {});
      expect(await collectUntil(released)).toBe(true);
      quiet.mockRestore();
    } finally {
      setWasmKernel(WasmKernel);
    }
  });

  test('a source function produces cross as a handle too, released with the session', async () => {
    const bridges: EngineBridge[] = [];
    setWasmKernel(function (...args: ConstructorParameters<RustKernelClass>) {
      bridges.push(args[1]);
      return new WasmKernel(...args);
    } as unknown as RustKernelClass);
    try {
      const k = await openFixture();
      const hold = vi.spyOn(bridges[0]!, 'hold');
      const ready = new Promise<void>((done) => {
        const off = k.documents.onOpened((event) => {
          if (event.documentId !== 'produced') return;
          off();
          done();
        });
      });
      const produced = bytes.slice();
      k.documents.openAll([
        {
          source: async () => ({ kind: 'bytes', id: 'produced', bytes: produced }),
          scope: ['*'],
        },
      ]);
      await ready;
      const call = hold.mock.calls.findIndex(([value]) => value === produced);
      expect(call).toBeGreaterThanOrEqual(0);
      const id = hold.mock.results[call]!.value as number;

      await k.documents.close('produced');
      const released = () => {
        try {
          hostBytes(id);
          return false;
        } catch (error) {
          return /released/.test(String(error));
        }
      };
      const quiet = vi.spyOn(console, 'error').mockImplementation(() => {});
      expect(await collectUntil(released)).toBe(true);
      quiet.mockRestore();
    } finally {
      setWasmKernel(WasmKernel);
    }
  });

  test("outlive a failed open's retry", async () => {
    const bridges: EngineBridge[] = [];
    setWasmKernel(function (...args: ConstructorParameters<RustKernelClass>) {
      bridges.push(args[1]);
      return new WasmKernel(...args);
    } as unknown as RustKernelClass);
    try {
      const k = await openFixture();
      const failed = () =>
        new Promise<void>((done) => {
          const off = k.documents.onOpenFailed((event) => {
            if (event.documentId !== 'broken') return;
            off();
            done();
          });
        });
      const junk = new Uint8Array([1, 2, 3, 4]);
      const first = failed();
      const id = await heldId(k, bridges[0]!, () =>
        k.documents.openAll([
          { source: { kind: 'bytes', id: 'broken', bytes: junk }, scope: ['*'] },
        ]),
      );
      await first;
      const again = failed();
      await k.documents.retry('broken').catch(() => {});
      await again;
      await new Promise((r) => setTimeout(r, 0));
      // The retried session holds the same bytes: not released yet.
      expect(hostBytes(id)).toBe(junk);
    } finally {
      setWasmKernel(WasmKernel);
    }
  });
});

describe("a sync connection's view", () => {
  test('gives its refs and functions back once the document closes and the app drops them', async () => {
    const k = await openFixture();
    await collectUntil(() => false);
    const settled = () => {
      const { refs, heldFns, subscriptions } = kernelCounts(k);
      return { refs, heldFns, subscriptions };
    };
    const before = settled();
    let cleaned = 0;
    k.updateSettings({
      sync: clientSync(({ sync, signal }) => {
        sync.onChange(() => {});
        signal.addEventListener('abort', () => {});
        return () => void cleaned++;
      }),
    });
    const ready = new Promise<void>((done) => {
      const off = k.documents.onOpened((event) => {
        if (event.documentId !== 'synced') return;
        off();
        done();
      });
    });
    k.documents.openAll([{ source: { kind: 'bytes', id: 'synced', bytes }, scope: ['*'] }]);
    await ready;
    // `doc.sync` of the open document, read and dropped.
    expect(documentSync(k, 'synced').order).toBe('client');
    expect(kernelCounts(k).syncConnections).toBe(1);
    await k.documents.close('synced');
    expect(cleaned).toBe(1);
    k.updateSettings({ sync: null });
    expect(kernelCounts(k).syncConnections).toBe(0);
    expect(await collectUntil(() => JSON.stringify(settled()) === JSON.stringify(before))).toBe(
      true,
    );
  });
});

describe("a server connection's view", () => {
  test('lets go of its handlers when the document closes, and of its refs and storage once dropped', async () => {
    const k = await openFixture();
    await collectUntil(() => false);
    const counted = () => {
      const { refs, heldFns, subscriptions, hosts } = kernelCounts(k);
      return { refs, heldFns, subscriptions, hosts };
    };
    const before = counted();
    const storage = {
      acquire: async () => ({
        load: async () => null,
        commit: async () => 'stored' as const,
        release: () => {},
      }),
    };
    k.updateSettings({
      identity: { userId: 'ann' },
      sync: serverSync(({ sync, signal }) => {
        sync.onPending(() => {});
        sync.recovery!.onFailure(() => {});
        signal.addEventListener('abort', () => {});
      }),
    });
    const ready = new Promise<void>((done) => {
      const off = k.documents.onOpened((event) => {
        if (event.documentId !== 'served') return;
        off();
        done();
      });
    });
    k.documents.openAll([
      { source: { kind: 'bytes', id: 'served', bytes }, scope: ['*'], syncStorage: storage },
    ]);
    await ready;
    expect(documentSync(k, 'served').order).toBe('server');
    const open = kernelCounts(k).heldFns;
    await k.documents.close('served');
    k.updateSettings({ sync: null, identity: null });
    // Before any collection, at close: `onFailure`'s handler, the pin,
    // `connect` and the `onPending` handler are let go of. The close stops
    // the subscription the app never stopped, and a stop lets go of its
    // handler's form (`Forms::release` in
    // `crates/epdf-kernel/src/sync_connection.rs`), so the view's refs no
    // longer keep the handler.
    expect(open).toBeGreaterThan(before.heldFns + 1);
    expect(kernelCounts(k).heldFns).toBe(before.heldFns);
    expect(await collectUntil(() => JSON.stringify(counted()) === JSON.stringify(before))).toBe(
      true,
    );
  });
});

describe('a destroyed kernel', () => {
  test('ignores the refs JavaScript drops after it is freed', async () => {
    const k = await openFixture();
    const stage = k.capability(StageToken);
    // Refs nothing keeps, still registered with the wire's finalizer.
    for (let i = 0; i < 50; i++) stage.onPageChanged(() => {});
    await k.destroy();
    kernel = undefined;

    const releaseRef = vi.spyOn(WasmKernel.prototype, 'release_ref');
    await collectUntil(() => false);
    expect(releaseRef).not.toHaveBeenCalled();
  });
});

describe("the wire's answer reuse", () => {
  test('releases the fresh refs of an answer it does not decode', () => {
    let next = 10;
    const released: number[] = [];
    const rust = {
      capability: () => '{"getThing":{"$ref":0,"pinned":true}}',
      invoke_ref: () => JSON.stringify({ returned: { size: 1, read: { $ref: next++ } } }),
      release_ref: (id: number) => released.push(id),
      // `capability` drains this first (`Wire.evict`); nothing here closes.
      take_evicted: () => '[]',
      // A started kernel: the wire caches only while one is running.
      status: () => 'started',
      core_revision: () => 0,
      state_revision: () => 0,
    } as unknown as RustKernel;
    const wire = new Wire({ host: () => undefined, hold: () => 0 } as unknown as EngineBridge);
    wire.attach(rust);
    const thing = wire.capability('thing') as { getThing(): { read: () => unknown } };

    const first = thing.getThing();
    wire.bump();
    // Same text but for the ref id: the first answer's object comes back,
    // and ref 11, which nothing decoded, is released on the spot.
    expect(thing.getThing()).toBe(first);
    expect(released).toEqual([11]);
  });
});

/**
 * A workspace capability asked for a document answers a view of it, for any id, open or not:
 * upstream keeps each one for as long as anyone holds it (`sharedByKey`), so ids can come and go
 * without end.
 */
describe('a workspace capability as documents see it', () => {
  test('is freed once nobody holds it, whether or not a document ever had the id', async () => {
    const k = await openFixture();
    k.capability(DocumentsToken, 'fixture');
    await collectUntil(() => false);
    const { described, refs, proxies, wireRefs } = kernelCounts(k);

    const ask = () => {
      for (let i = 0; i < 50; i++) {
        k.capability(DocumentsToken, `tab-${i}`);
        k.tryCapability(DocumentsToken, `tab-${i}`);
      }
    };
    ask();
    expect(kernelCounts(k).described).toBeGreaterThanOrEqual(described);
    await collectUntil(() => kernelCounts(k).refs <= refs);
    const after = kernelCounts(k);
    // The first view, of `fixture`, is nobody's either.
    expect(after.described).toBeLessThanOrEqual(described);
    expect(after.refs).toBeLessThanOrEqual(refs);
    expect(after.proxies).toBeLessThanOrEqual(proxies);
    expect(after.wireRefs).toBeLessThanOrEqual(wireRefs);
  });

  test('stays the same object while somebody holds it', async () => {
    const k = await openFixture();
    const view = k.capability(DocumentsToken, 'a');
    await collectUntil(() => false);
    k.documents.rename('fixture', 'renamed');
    await collectUntil(() => false);
    expect(k.capability(DocumentsToken, 'a')).toBe(view);
    expect(k.tryCapability(DocumentsToken, 'a')).toBe(view);
    expect(view.get()).toBeNull();
  });

  test('a member taken off it still works once the view itself is gone', async () => {
    const k = await openFixture();
    const { get } = k.capability(DocumentsToken, 'fixture');
    await collectUntil(() => false);
    k.documents.rename('fixture', 'renamed');
    expect(get()).toMatchObject({ id: 'fixture', name: 'renamed' });
    // Asked for again, it is a view like the first.
    expect(k.capability(DocumentsToken, 'fixture').get()).toMatchObject({ id: 'fixture' });
    await collectUntil(() => false);
    expect(get()).toMatchObject({ id: 'fixture' });
  });
});
