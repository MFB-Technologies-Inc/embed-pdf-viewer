/**
 * Server-ordered sync, offline storage and the viewer's sync connection through the Rust kernel
 * (CU-C7). The documents open through `kernel.documents.open` over the TypeScript local engine;
 * `doc.sync` crosses the kernel's engine contract (`crates/epdf-web/src/exports.rs`), and a
 * viewer connection is run by the Rust kernel (`crates/epdf-web/src/sync.rs`).
 */
import { readFile } from 'node:fs/promises';
import { afterEach, beforeAll, describe, expect, test } from 'vitest';
import { createLocalEngine } from '@embedpdf/engine';
import { clientSync, serverSync, type Kernel } from '@embedpdf/core';
import type {
  StoredSyncSubmission,
  SyncAnswer,
  SyncCheckpoint,
  SyncCheckpointChanges,
  SyncCheckpointHeader,
  SyncRecord,
  SyncStorage,
  SyncSubmission,
} from '@embedpdf/engine-core/runtime';
import { AnnotationToken } from '@embedpdf/plugin-annotation';
import { StageToken } from '@embedpdf/plugin-stage';

import { WasmKernel, set_host_bytes_source, set_host_release } from '../wasm-node/epdf_web.js';
import { hostBytes, releaseHost } from '../src/engine-bridge';
import {
  annotationPlugin,
  createKernel,
  documentSync,
  interactionPlugin,
  kernelCounts,
  stagePlugin,
  setWasmKernel,
  type KernelClientDocumentSync,
  type KernelServerDocumentSync,
} from '../src';

const kernels: Kernel[] = [];
let bytes: Uint8Array;

beforeAll(async () => {
  setWasmKernel(WasmKernel);
  set_host_bytes_source(hostBytes);
  set_host_release(releaseHost);
  bytes = new Uint8Array(
    await readFile(new URL('../../engine/main/test/fixtures/hello_world.pdf', import.meta.url)),
  );
});

afterEach(async () => {
  for (const kernel of kernels.splice(0)) await kernel.destroy();
});

const ANN = { identity: { userId: 'ann' }, scope: ['*'] };
const turn = () => new Promise<void>((resolve) => setTimeout(resolve, 0));

async function viewer(settings?: unknown) {
  const kernel = createKernel({
    engine: createLocalEngine({ runtime: { prefer: 'wasm' } }),
    plugins: [stagePlugin(), interactionPlugin(), annotationPlugin()],
    settings,
  });
  kernels.push(kernel);
  await kernel.start();
  return kernel;
}

/** Draw a square on the first page of document `id`. */
async function square(kernel: Kernel, id: string) {
  const stage = kernel.capability(StageToken, id);
  stage.setViewportSize({ width: 800, height: 600 });
  const { annotation } = await kernel
    .capability(AnnotationToken, id)
    .create(stage.listVisiblePages()[0].ref, {
      subtype: 'square',
      rect: { x: 10, y: 10, width: 50, height: 50 },
    });
  return annotation;
}

/** The server confirms every record of `entry` as it was sent. */
const accept = ({ change, submissionId }: SyncSubmission): SyncAnswer => ({
  format: 'embedpdf/sync-answer',
  version: 1,
  base: change.base,
  submissionId,
  records: change.records,
  none: [],
  resources: {},
});

/** What `doc.sync` refuses as a `Conflict` with `reason`, thrown or rejected. */
async function refusal(run: () => unknown) {
  try {
    await run();
  } catch (error) {
    return { ...(error as object), message: (error as Error).message };
  }
  return undefined;
}

describe('server order through documents.open', () => {
  test("sync: 'server' opens a document whose edits wait for the server's answer", async () => {
    const kernel = await viewer();
    await kernel.documents.open(
      { kind: 'bytes', id: 'served', bytes: bytes.slice() },
      { ...ANN, sync: 'server' },
    );
    const sync = documentSync(kernel, 'served') as KernelServerDocumentSync;
    expect(sync.order).toBe('server');
    expect(sync.recovery).toBeNull();
    const hints: number[] = [];
    sync.onPending(() => void hints.push(hints.length));
    const annotation = await square(kernel, 'served');
    await expect.poll(() => hints.length).toBeGreaterThan(0);
    const pending = await sync.pending();
    expect(pending).toHaveLength(1);
    expect(pending[0].change.records).toHaveLength(1);
    // In server order only confirmed rows are in the snapshot.
    expect((await sync.snapshot()).records).toEqual([]);
    expect(await sync.answer(accept(pending[0]))).toBe('settled');
    expect(await sync.answer(accept(pending[0]))).toBe('ignored');
    expect(await sync.pending()).toEqual([]);
    const key = await sync.keyOf(annotation.ref);
    expect((await sync.snapshot()).records.map((record) => record.key)).toEqual([key]);
  }, 20_000);

  test('onPending hears of work already waiting when it starts to listen', async () => {
    const kernel = await viewer();
    await kernel.documents.open(
      { kind: 'bytes', id: 'served', bytes: bytes.slice() },
      { ...ANN, sync: 'server' },
    );
    await square(kernel, 'served');
    const sync = documentSync(kernel, 'served') as KernelServerDocumentSync;
    let heard = 0;
    const stop = sync.onPending(() => void heard++);
    await expect.poll(() => heard).toBe(1);
    stop();
    stop();
  }, 20_000);

  test('a member of the other order is refused as wrong-sync-order', async () => {
    const kernel = await viewer();
    await kernel.documents.open(
      { kind: 'bytes', id: 'served', bytes: bytes.slice() },
      { ...ANN, sync: 'server' },
    );
    await kernel.documents.open(
      { kind: 'bytes', id: 'peer', bytes: bytes.slice() },
      { ...ANN, sync: 'client' },
    );
    const served = documentSync(kernel, 'served') as unknown as KernelClientDocumentSync;
    const peer = documentSync(kernel, 'peer') as unknown as KernelServerDocumentSync;
    const wrong = (expected: string, actual: string) => ({
      code: 'Conflict',
      details: { reason: 'wrong-sync-order', expected, actual },
    });
    expect(await refusal(() => served.onChange(() => {}))).toMatchObject(wrong('client', 'server'));
    expect(await refusal(() => peer.onPending(() => {}))).toMatchObject(wrong('server', 'client'));
    expect(await refusal(() => peer.pending())).toMatchObject(wrong('server', 'client'));
  }, 20_000);

  test('a document without sync refuses the server members as sync-disabled', async () => {
    const kernel = await viewer();
    await kernel.documents.open({ kind: 'bytes', id: 'plain', bytes: bytes.slice() }, ANN);
    const sync = documentSync(kernel, 'plain') as unknown as KernelServerDocumentSync;
    expect(sync.order).toBeNull();
    const disabled = {
      code: 'Conflict',
      message: "open with sync: 'client' or 'server' to exchange annotations",
      details: { reason: 'sync-disabled' },
    };
    expect(await refusal(() => sync.onPending(() => {}))).toMatchObject(disabled);
    expect(await refusal(() => sync.pending())).toMatchObject(disabled);
  }, 20_000);
});

/** A storage of one process: each slot keeps its header and the changes committed to it. */
function memoryStorage() {
  const slots = new Map<
    string,
    { header: SyncCheckpointHeader; owner: string; log: SyncCheckpointChanges[] }
  >();
  const held = new Set<string>();
  /** While `failing`, every commit is refused as `aborted`. */
  const control = { failing: false };
  const storage: SyncStorage = {
    async acquire({ userId, base }) {
      const key = JSON.stringify([userId, base.sha256, base.sizeBytes, base.layerSha256]);
      if (held.has(key)) return null;
      held.add(key);
      let active = true;
      return {
        async load() {
          const saved = slots.get(key);
          if (!saved) return null;
          const effective = new Map<string, SyncRecord>();
          const keptAside = new Map<string, SyncRecord>();
          const pending = new Map<string, StoredSyncSubmission>();
          const resources: Record<string, Uint8Array> = {};
          const install = <T>(table: Map<string, T>, changes: ReadonlyMap<string, T | null>) => {
            for (const [name, value] of changes) {
              if (value === null) table.delete(name);
              else table.set(name, value);
            }
          };
          for (const changes of saved.log) {
            install(effective, changes.effective);
            install(keptAside, changes.keptAside);
            install(pending, changes.pending);
            Object.assign(resources, changes.resources);
            for (const id of changes.released) delete resources[id];
          }
          return structuredClone({
            ...saved.header,
            effective: [...effective.values()],
            keptAside: [...keptAside.values()],
            pending: [...pending.values()].sort((a, b) => a.position - b.position),
            resources,
          }) as SyncCheckpoint;
        },
        async commit(batch, signal) {
          if (!active || signal.aborted || control.failing) return 'aborted';
          const previous = slots.get(key);
          if (previous && previous.header.version !== batch.version) return 'stale';
          if (batch.changes && previous?.owner !== batch.owner) return 'stale';
          if (previous?.owner === batch.owner && previous.header.generation === batch.generation)
            return 'stored';
          if ((previous?.header.generation ?? null) !== batch.expected) return 'stale';
          const log = previous?.log ?? [];
          if (batch.changes) log.push(structuredClone(batch.changes));
          slots.set(key, {
            header: {
              format: 'embedpdf/sync-checkpoint',
              version: batch.version,
              userId,
              base,
              generation: batch.generation,
            },
            owner: batch.owner,
            log,
          });
          return 'stored';
        },
        release() {
          if (active) {
            active = false;
            held.delete(key);
          }
        },
      };
    },
  };
  return { storage, held, control };
}

/** Run `body`, collecting what reached the process as uncaught or unhandled. */
async function reported(body: () => Promise<void>) {
  const uncaught: string[] = [];
  const unhandled: string[] = [];
  const onError = (error: unknown) => uncaught.push((error as Error).message);
  const onRejection = (error: unknown) => unhandled.push((error as Error).message);
  process.on('uncaughtException', onError);
  process.on('unhandledRejection', onRejection);
  try {
    await body();
    await new Promise((done) => setTimeout(done, 10));
  } finally {
    process.off('uncaughtException', onError);
    process.off('unhandledRejection', onRejection);
  }
  return { uncaught: uncaught.sort(), unhandled };
}

describe('offline storage', () => {
  test('an unanswered edit is restored across a kernel restart', async () => {
    const { storage, held } = memoryStorage();
    const options = { ...ANN, sync: 'server' as const, syncStorage: storage };
    const first = await viewer();
    await first.documents.open({ kind: 'bytes', id: 'stored', bytes: bytes.slice() }, options);
    const before = documentSync(first, 'stored') as KernelServerDocumentSync;
    expect(before.recovery).toMatchObject({
      state: 'active',
      canRetry: false,
      canDownloadCopy: false,
    });
    await square(first, 'stored');
    const [submission] = await before.pending();
    expect(held.size).toBe(1);
    await first.destroy();
    // The slot was let go of: the next kernel can take it.
    expect(held.size).toBe(0);

    const second = await viewer();
    await second.documents.open({ kind: 'bytes', id: 'stored', bytes: bytes.slice() }, options);
    const after = documentSync(second, 'stored') as KernelServerDocumentSync;
    expect(after.recovery?.state).toBe('active');
    expect(await after.pending()).toEqual([submission]);
    expect(second.capability(AnnotationToken, 'stored').list()).toHaveLength(1);
    expect(await after.answer(accept(submission))).toBe('settled');
    expect(await after.pending()).toEqual([]);
  }, 30_000);

  test('the storage is held while its tab is open, and let go of when it closes', async () => {
    const { storage, held } = memoryStorage();
    const kernel = await viewer();
    const hosts = () => kernelCounts(kernel).hosts;
    const idle = hosts();
    await kernel.documents.open(
      { kind: 'bytes', id: 'stored', bytes: bytes.slice() },
      { ...ANN, sync: 'server', syncStorage: storage },
    );
    expect(hosts()).toBeGreaterThan(idle);
    await kernel.documents.close('stored');
    expect(held.size).toBe(0);
    // Released on the next macrotask.
    await turn();
    expect(hosts()).toBe(idle);
  }, 20_000);

  test.each(['open', 'openAll'] as const)(
    'options that are a class instance hold no host value past the tab (%s)',
    async (via) => {
      const { storage, held } = memoryStorage();
      class Options {
        identity = ANN.identity;
        scope = ANN.scope;
        sync = 'server' as const;
        syncStorage = storage;
      }
      const kernel = await viewer();
      const hosts = () => kernelCounts(kernel).hosts;
      const idle = hosts();
      const source = { kind: 'bytes' as const, id: 'classy', bytes: bytes.slice() };
      if (via === 'open') {
        await kernel.documents.open(source, new Options());
      } else {
        const opened = new Promise<void>((done) => {
          const off = kernel.documents.onOpened(() => {
            off();
            done();
          });
        });
        kernel.documents.openAll([Object.assign(new Options(), { source })]);
        await opened;
      }
      expect((documentSync(kernel, 'classy') as KernelServerDocumentSync).recovery?.state).toBe(
        'active',
      );
      await kernel.documents.close('classy');
      expect(held.size).toBe(0);
      await turn();
      expect(hosts()).toBe(idle);
    },
    20_000,
  );

  test("recovery reads 'closed' once its document has closed", async () => {
    const { storage } = memoryStorage();
    const kernel = await viewer();
    await kernel.documents.open(
      { kind: 'bytes', id: 'stored', bytes: bytes.slice() },
      { ...ANN, sync: 'server', syncStorage: storage },
    );
    const recovery = (documentSync(kernel, 'stored') as KernelServerDocumentSync).recovery!;
    expect(recovery.state).toBe('active');
    await kernel.documents.close('stored');
    expect(recovery.state).toBe('closed');
    expect(recovery.canRetry).toBe(false);
    expect(recovery.canDownloadCopy).toBe(false);
  }, 20_000);

  test('storage without server order and a user is refused as the engine refuses it', async () => {
    const { storage } = memoryStorage();
    const kernel = await viewer();
    await expect(
      kernel.documents.open(
        { kind: 'bytes', id: 'refused', bytes: bytes.slice() },
        { scope: ['*'], sync: 'client', syncStorage: storage },
      ),
    ).rejects.toMatchObject({
      cause: { message: 'syncStorage requires server order and identity.userId' },
    });
  }, 20_000);
});

describe("the viewer's sync connection", () => {
  test('connects each document before its plugins, and its close waits for the sends', async () => {
    const events: string[] = [];
    let finishSend: (() => void) | undefined;
    const connection = clientSync(({ id, signal, sync }) => {
      events.push(`connect ${id} ${sync.order}`);
      signal.addEventListener('abort', () => events.push('abort'));
      sync.onChange((change) => {
        events.push(`change ${change.records.length}`);
        return new Promise<void>((resolve) => {
          finishSend = () => {
            events.push('sent');
            resolve();
          };
        });
      });
      return () => void events.push('cleanup');
    });
    const kernel = await viewer({ ...ANN, sync: connection });
    kernel.documents.onOpened(({ documentId }) => events.push(`opened ${documentId}`));
    await kernel.documents.open({ kind: 'bytes', id: 'a', bytes: bytes.slice() });
    expect(events).toEqual(['connect a client', 'opened a']);
    await square(kernel, 'a');
    await expect.poll(() => events.at(-1)).toBe('change 1');

    let closed = false;
    const closing = kernel.documents.close('a').then(() => (closed = true));
    for (let i = 0; i < 5; i++) await turn();
    expect(closed).toBe(false);
    expect(events).not.toContain('abort');
    finishSend!();
    await closing;
    expect(events.slice(-3)).toEqual(['sent', 'abort', 'cleanup']);
  }, 20_000);

  test('a server connection answers what it is sent', async () => {
    const answers: string[] = [];
    const connection = serverSync(({ sync }) => {
      expect(sync.recovery).toBeNull();
      sync.onPending(async () => {
        for (const entry of await sync.pending()) answers.push(await sync.answer(accept(entry)));
      });
    });
    const kernel = await viewer({ ...ANN, sync: connection });
    await kernel.documents.open({ kind: 'bytes', id: 'a', bytes: bytes.slice() });
    const annotation = await square(kernel, 'a');
    await expect.poll(() => answers).toEqual(['settled']);
    const sync = documentSync(kernel, 'a') as KernelServerDocumentSync;
    expect(await sync.pending()).toEqual([]);
    const key = await sync.keyOf(annotation.ref);
    expect((await sync.snapshot()).records.map((record) => record.key)).toEqual([key]);
  }, 20_000);

  test("a document's own connection replaces the viewer's for that document", async () => {
    const connected: string[] = [];
    const kernel = await viewer({
      ...ANN,
      sync: clientSync(({ id }) => void connected.push(`viewer ${id}`)),
    });
    let cleaned = 0;
    await kernel.documents.open(
      { kind: 'bytes', id: 'own', bytes: bytes.slice() },
      {
        sync: serverSync(({ id, sync }) => {
          connected.push(`own ${id} ${sync.order}`);
          return () => void cleaned++;
        }),
      },
    );
    await kernel.documents.open({ kind: 'bytes', id: 'other', bytes: bytes.slice() });
    await kernel.documents.open(
      { kind: 'bytes', id: 'none', bytes: bytes.slice() },
      { sync: null },
    );
    expect(connected).toEqual(['own own server', 'viewer other']);
    expect(documentSync(kernel, 'own').order).toBe('server');
    expect(documentSync(kernel, 'none').order).toBeNull();
    await kernel.documents.close('own');
    expect(cleaned).toBe(1);
  }, 20_000);

  test("a connection's onFailure handlers that throw or reject are reported", async () => {
    const { storage, control } = memoryStorage();
    const outcomes: string[] = [];
    const connection = serverSync(({ sync }) => {
      sync.recovery!.onFailure(() => {
        throw new Error('failure threw');
      });
      sync.recovery!.onFailure(async () => {
        throw new Error('failure rejected');
      });
      sync.recovery!.onFailure((outcome) => void outcomes.push(outcome));
    });
    const kernel = await viewer({ ...ANN, sync: connection });
    await kernel.documents.open(
      { kind: 'bytes', id: 'a', bytes: bytes.slice() },
      { syncStorage: storage },
    );
    const sync = documentSync(kernel, 'a') as KernelServerDocumentSync;
    const { uncaught, unhandled } = await reported(async () => {
      control.failing = true;
      const drawn = square(kernel, 'a');
      await expect.poll(() => outcomes).toEqual(['aborted']);
      control.failing = false;
      await sync.recovery!.retry();
      await drawn;
    });
    expect(uncaught).toEqual(['failure rejected', 'failure threw']);
    expect(unhandled).toEqual([]);
  }, 20_000);

  test("getSettings().sync is the app's connection, and gives it back as it was", async () => {
    const connected: string[] = [];
    const first = clientSync(({ id }) => void connected.push(`first ${id}`));
    const kernel = await viewer({ ...ANN, sync: first });
    expect(kernel.getSettings().sync).toBe(first);
    const seen: unknown[] = [];
    kernel.onSettingsChanged((event) => seen.push(event.settings.sync));

    // Given back as it reads: no change.
    kernel.updateSettings({ sync: kernel.getSettings().sync });
    expect(seen).toEqual([]);
    expect(kernel.getSettings().sync).toBe(first);

    const second = serverSync(({ id }) => void connected.push(`second ${id}`));
    kernel.updateSettings({ sync: second });
    expect(kernel.getSettings().sync).toBe(second);
    expect(seen).toEqual([second]);

    // As a document's own: that document connects with it.
    await kernel.documents.open(
      { kind: 'bytes', id: 'a', bytes: bytes.slice() },
      { sync: kernel.getSettings().sync },
    );
    expect(documentSync(kernel, 'a').order).toBe('server');
    kernel.resetSettings();
    expect(kernel.getSettings().sync).toBe(first);
    expect(seen).toEqual([second, first]);
    expect(connected).toEqual(['second a']);
  }, 20_000);

  test('a connect that answers something other than a cleanup fails the open', async () => {
    const connection = clientSync((() => 'cleanup') as never);
    const kernel = await viewer({ ...ANN, sync: connection });
    await expect(
      kernel.documents.open({ kind: 'bytes', id: 'a', bytes: bytes.slice() }),
    ).rejects.toMatchObject({
      code: 'operation-failed',
      message: 'initial sync of "a" failed',
      cause: {
        name: 'TypeError',
        message: 'A sync connection must return a cleanup function or nothing',
      },
    });
  }, 20_000);

  test('the same connection given again is no change, and a new one replaces it', async () => {
    const connected: string[] = [];
    const first = clientSync(({ id }) => void connected.push(`first ${id}`));
    const kernel = await viewer({ ...ANN, sync: first });
    const setting = kernel.getSettings().sync;
    const changes: string[][] = [];
    kernel.onSettingsChanged((event) => changes.push([...event.changedKeys]));
    kernel.updateSettings({ sync: first });
    expect(changes).toEqual([]);
    expect(kernel.getSettings().sync).toBe(setting);
    expect(kernelCounts(kernel).syncConnections).toBe(1);

    const second = clientSync(({ id }) => void connected.push(`second ${id}`));
    kernel.updateSettings({ sync: second });
    expect(changes).toEqual([['sync']]);
    await kernel.documents.open({ kind: 'bytes', id: 'a', bytes: bytes.slice() });
    // The registered connection stays for a reset; the replaced one goes.
    expect(kernelCounts(kernel).syncConnections).toBe(2);
    kernel.resetSettings();
    await kernel.documents.open({ kind: 'bytes', id: 'b', bytes: bytes.slice() });
    expect(connected).toEqual(['second a', 'first b']);
  }, 20_000);
});
