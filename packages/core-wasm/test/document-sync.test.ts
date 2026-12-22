/**
 * `doc.sync` through the Rust kernel (`documentSync`, CU-C8): the checks every wrapper
 * makes. The documents open through `kernel.documents.open` with the engine options `sync` and
 * `scope`, over the TypeScript local engine; the calls cross the kernel's engine contract
 * (`crates/epdf-web/src/exports.rs`, `sync_call` and `sync_on_change`).
 */
import { readFile } from 'node:fs/promises';
import { afterEach, beforeAll, expect, test } from 'vitest';
import { createLocalEngine } from '@embedpdf/engine';
import { parseSyncChange, stringifySyncChange } from '@embedpdf/engine-core';
import type { SyncChange } from '@embedpdf/engine-core';
import type { Kernel } from '@embedpdf/core';
import { AnnotationToken } from '@embedpdf/plugin-annotation';
import { PageEditToken } from '@embedpdf/plugin-page-edit';
import { StageToken } from '@embedpdf/plugin-stage';

import { WasmKernel, set_host_bytes_source, set_host_release } from '../wasm-node/epdf_web.js';
import { hostBytes, releaseHost } from '../src/engine-bridge';
import {
  annotationPlugin,
  createKernel,
  documentSync,
  type KernelClientDocumentSync,
  interactionPlugin,
  kernelCounts,
  pageEditPlugin,
  setWasmKernel,
  stagePlugin,
} from '../src';

const kernels: Kernel[] = [];
let bytes: Uint8Array;
let otherBytes: Uint8Array;

beforeAll(async () => {
  setWasmKernel(WasmKernel);
  set_host_bytes_source(hostBytes);
  set_host_release(releaseHost);
  bytes = new Uint8Array(
    await readFile(new URL('../../engine/main/test/fixtures/hello_world.pdf', import.meta.url)),
  );
  otherBytes = new Uint8Array(
    await readFile(new URL('../../engine/main/test/fixtures/rotated_text.pdf', import.meta.url)),
  );
});

afterEach(async () => {
  for (const kernel of kernels.splice(0)) await kernel.destroy();
});

async function viewer() {
  const kernel = createKernel({
    engine: createLocalEngine({ runtime: { prefer: 'wasm' } }),
    plugins: [stagePlugin(), interactionPlugin(), annotationPlugin(), pageEditPlugin()],
  });
  kernels.push(kernel);
  await kernel.start();
  return kernel;
}

/** Open a copy of the file (or of `file`) as `id`, with or without sync. */
async function open(
  kernel: Kernel,
  id: string,
  sync: boolean,
  { file = bytes, ...options }: { file?: Uint8Array; annotationNamePrefix?: string } = {},
) {
  await kernel.documents.open(
    { kind: 'bytes', id, bytes: file.slice() },
    { scope: ['*'], sync: sync ? 'client' : null, ...options },
  );
  const stage = kernel.capability(StageToken, id);
  stage.setViewportSize({ width: 800, height: 600 });
  return {
    page: stage.listVisiblePages()[0].ref,
    annotation: kernel.capability(AnnotationToken, id),
    sync: documentSync(kernel, id) as KernelClientDocumentSync,
  };
}

/** The change a square drawn on `doc` sends. */
async function squareChange(doc: Awaited<ReturnType<typeof open>>) {
  const changes: SyncChange[] = [];
  const off = doc.sync.onChange((change) => {
    changes.push(change);
  });
  const { annotation } = await doc.annotation.create(doc.page, {
    subtype: 'square',
    rect: { x: 10, y: 10, width: 50, height: 50 },
  });
  off();
  expect(changes).toHaveLength(1);
  return { change: changes[0], ref: annotation.ref };
}

test('a handler that throws or rejects is reported; the write stands and the others get the change', async () => {
  const kernel = await viewer();
  const doc = await open(kernel, 'failing-handlers', true);
  const uncaught: string[] = [];
  const unhandled: string[] = [];
  const onError = (error: unknown) => uncaught.push((error as Error).message);
  const onRejection = (error: unknown) => unhandled.push((error as Error).message);
  process.on('uncaughtException', onError);
  process.on('unhandledRejection', onRejection);
  try {
    doc.sync.onChange(() => {
      throw new Error('it threw');
    });
    doc.sync.onChange(async () => {
      throw new Error('it rejected');
    });
    // A thenable needs no `catch`.
    const thenable = {
      then: (_: unknown, reject: (error: unknown) => void) => reject(new Error('a thenable')),
    };
    doc.sync.onChange((() => thenable) as unknown as () => Promise<void>);
    const { change, ref } = await squareChange(doc);
    expect(change.records).toHaveLength(1);
    expect(doc.annotation.list().map((each) => each.ref)).toEqual([ref]);
    await new Promise((done) => setTimeout(done, 10));
  } finally {
    process.off('uncaughtException', onError);
    process.off('unhandledRejection', onRejection);
  }
  // The same route for all three, as upstream's `report`.
  expect(uncaught.sort()).toEqual(['a thenable', 'it rejected', 'it threw']);
  expect(unhandled).toEqual([]);
});

test('opt-in off answers sync-disabled', async () => {
  const kernel = await viewer();
  const doc = await open(kernel, 'plain', false);
  expect(doc.sync.order).toBeNull();
  await expect(doc.sync.snapshot()).rejects.toMatchObject({
    code: 'Conflict',
    message: "open with sync: 'client' or 'server' to exchange annotations",
    details: { reason: 'sync-disabled' },
  });
  let thrown: unknown;
  try {
    doc.sync.onChange(() => {});
  } catch (error) {
    thrown = error;
  }
  expect({ ...(thrown as object) }).toMatchObject({
    code: 'Conflict',
    details: { reason: 'sync-disabled' },
  });
}, 20_000);

test('a record from one document applied to a second copy shows the annotation', async () => {
  const kernel = await viewer();
  const first = await open(kernel, 'first', true);
  const second = await open(kernel, 'second', true);
  const { change, ref } = await squareChange(first);
  expect(change.records).toHaveLength(1);
  const key = await first.sync.keyOf(ref);
  expect(change.records[0].key).toEqual(key);
  expect(await second.sync.refOf(key!)).toBeNull();
  // As an app moves it: through the text form.
  const moved = await parseSyncChange(stringifySyncChange(change));
  const result = await second.sync.apply(moved);
  expect(result.applied).toHaveLength(1);
  expect(result.dropped).toEqual([]);
  const shown = await second.sync.refOf(key!);
  expect(shown).not.toBeNull();
  await expect.poll(() => second.annotation.list().map((item) => item.ref)).toEqual([shown]);
  expect((await second.sync.snapshot()).records).toHaveLength(1);
}, 20_000);

test('an author without rights is refused', async () => {
  const kernel = await viewer();
  const first = await open(kernel, 'first', true);
  const second = await open(kernel, 'second', true);
  const { change } = await squareChange(first);
  const result = await second.sync.apply(change, {
    author: { identity: { userId: 'reader' }, scope: ['annotations:update:self'] },
  });
  expect(result.applied).toEqual([]);
  expect(result.dropped.map((drop) => drop.reason)).toEqual(['permission-denied']);
  expect((await second.sync.snapshot()).records).toEqual([]);
}, 20_000);

test('a snapshot applied to a second copy shows the annotation', async () => {
  const kernel = await viewer();
  const first = await open(kernel, 'first', true);
  const second = await open(kernel, 'second', true);
  const { ref } = await squareChange(first);
  const key = await first.sync.keyOf(ref);
  const result = await second.sync.apply(await first.sync.snapshot());
  expect(result.applied.map((record) => record.key)).toEqual([key]);
  expect(result.dropped).toEqual([]);
  const shown = await second.sync.refOf(key!);
  expect(shown).not.toBeNull();
  await expect.poll(() => second.annotation.list().map((item) => item.ref)).toEqual([shown]);
}, 20_000);

test('annotationNamePrefix starts the name of an annotation the document makes', async () => {
  const kernel = await viewer();
  const doc = await open(kernel, 'named', true, { annotationNamePrefix: 'alice:' });
  const { ref } = await squareChange(doc);
  expect(await doc.sync.keyOf(ref)).toMatchObject({
    kind: 'named',
    name: expect.stringMatching(/^alice:./),
  });
}, 20_000);

test('a change of another file is refused as other-version', async () => {
  const kernel = await viewer();
  const first = await open(kernel, 'first', true);
  const other = await open(kernel, 'other', true, { file: otherBytes });
  const { change } = await squareChange(first);
  await expect(other.sync.apply(change)).rejects.toMatchObject({
    code: 'Conflict',
    details: { reason: 'other-version' },
  });
}, 20_000);

test('a page edit refuses every exchange as needs-new-base', async () => {
  const kernel = await viewer();
  const first = await open(kernel, 'first', true);
  const second = await open(kernel, 'second', true);
  const { change } = await squareChange(first);
  await kernel.capability(PageEditToken, 'second').rotateBy([second.page], 90);
  for (const refused of [second.sync.apply(change), second.sync.snapshot()]) {
    await expect(refused).rejects.toMatchObject({
      code: 'Conflict',
      details: { reason: 'needs-new-base' },
    });
  }
}, 20_000);

test('the origin of an applied change reaches the event it publishes', async () => {
  const kernel = await viewer();
  const first = await open(kernel, 'first', true);
  const second = await open(kernel, 'second', true);
  const { change } = await squareChange(first);
  const origins: unknown[] = [];
  second.annotation.onCreated((event) => origins.push(event.origin));
  const origin = { sessionId: 'peer-1', at: '2026-12-14T10:00:00.000Z', serverSequence: 7 };
  await second.sync.apply(change, { origin });
  await expect.poll(() => origins.length).toBe(1);
  expect(origins[0]).toMatchObject({ kind: 'remote', ...origin });
}, 20_000);

test('a missing author is refused, never a trusted restore', async () => {
  const kernel = await viewer();
  const first = await open(kernel, 'first', true);
  const second = await open(kernel, 'second', true);
  const { change } = await squareChange(first);
  // A failed lookup: the member is there, with no author in it.
  for (const author of [undefined, null]) {
    await expect(second.sync.apply(change, { author: author as undefined })).rejects.toMatchObject({
      code: 'InvalidArg',
      message: 'missing sync author',
    });
  }
  expect((await second.sync.snapshot()).records).toEqual([]);
  // Left out altogether it is the trusted restore.
  expect((await second.sync.apply(change, {})).applied).toHaveLength(1);
}, 20_000);

/** `members` as accessors of a class instance: inherited, and nothing to enumerate. */
function inherited(members: Record<string, unknown>): Record<string, unknown> {
  class Session {}
  for (const [key, value] of Object.entries(members)) {
    Object.defineProperty(Session.prototype, key, { get: () => value });
  }
  return new Session() as Record<string, unknown>;
}

/** `object` with `members` added, none of them enumerable. */
function hidden(object: object, members: Record<string, unknown>): object {
  for (const [key, value] of Object.entries(members)) {
    Object.defineProperty(object, key, { value, enumerable: false });
  }
  return object;
}

const READER = { identity: { userId: 'reader' }, scope: ['annotations:update:self'] };

/** Options whose author may not create the square, in shapes a copy of the enumerable members
 *  loses something of. */
const UNSEEN_AUTHORS: [string, () => object][] = [
  ['a non-enumerable author', () => hidden({}, { author: READER })],
  ['an inherited author', () => inherited({ author: READER })],
  [
    'an author whose getter answers once',
    () => {
      let asked = 0;
      return {
        get author() {
          return asked++ === 0 ? READER : undefined;
        },
      };
    },
  ],
  ['an author of inherited members', () => ({ author: inherited(READER) })],
  [
    'an identity of inherited members',
    () => ({ author: { ...READER, identity: inherited(READER.identity) } }),
  ],
  [
    'a non-enumerable scope',
    () => ({ author: hidden({ identity: READER.identity }, { scope: READER.scope }) }),
  ],
];

test.each(UNSEEN_AUTHORS)(
  '%s is still the author the records are checked as',
  async (_, options) => {
    const kernel = await viewer();
    const first = await open(kernel, 'first', true);
    const second = await open(kernel, 'second', true);
    const { change } = await squareChange(first);
    const result = await second.sync.apply(change, options());
    expect(result.applied).toEqual([]);
    expect(result.dropped.map((drop) => drop.reason)).toEqual(['permission-denied']);
    expect((await second.sync.snapshot()).records).toEqual([]);
    expect(second.annotation.list()).toEqual([]);
  },
  20_000,
);

test('a name prefix that is not enumerable still holds its author to it', async () => {
  const kernel = await viewer();
  const first = await open(kernel, 'first', true);
  const { change, ref } = await squareChange(first);
  const key = await first.sync.keyOf(ref);
  const author = { identity: { userId: 'writer' }, scope: ['*'] };
  const shapes = [
    hidden({ ...author }, { namePrefix: 'writer:' }),
    inherited({ ...author, namePrefix: 'writer:' }),
  ];
  for (const [index, held] of shapes.entries()) {
    const copy = await open(kernel, `copy-${index}`, true);
    const result = await copy.sync.apply(change, { author: held as typeof author });
    expect(result.applied).toEqual([]);
    expect(result.waiting).toHaveLength(1);
    expect(await copy.sync.refOf(key!)).toBeNull();
    expect(copy.annotation.list()).toEqual([]);
  }
}, 20_000);

test('an author the wire cannot carry is refused', async () => {
  const kernel = await viewer();
  const first = await open(kernel, 'first', true);
  const second = await open(kernel, 'second', true);
  const { change } = await squareChange(first);
  const author = { identity: { userId: 'writer' }, scope: ['*'] };
  for (const [bad, refusal] of [
    ['writer', { code: 'InvalidArg' }],
    [7, { code: 'InvalidArg' }],
    [() => author, { code: 'InvalidArg' }],
    // The wire's own mark for `undefined` is no prefix left out.
    [{ ...author, namePrefix: { $undefined: true } }, { code: 'InvalidArg' }],
    [{ ...author, namePrefix: () => 'writer:' }, { code: 'InvalidArg' }],
    // As `structuredClone(author)` refuses it upstream.
    [{ ...author, refresh: () => {} }, { name: 'DataCloneError' }],
  ] as const) {
    await expect(
      second.sync.apply(change, { author: bad as unknown as typeof author }),
    ).rejects.toMatchObject(refusal);
  }
  expect((await second.sync.snapshot()).records).toEqual([]);
  expect(second.annotation.list()).toEqual([]);
}, 20_000);

test('an origin of inherited members reaches the event too', async () => {
  const kernel = await viewer();
  const first = await open(kernel, 'first', true);
  const second = await open(kernel, 'second', true);
  const { change } = await squareChange(first);
  const origins: unknown[] = [];
  second.annotation.onCreated((event) => origins.push(event.origin));
  const origin = { sessionId: 'peer-1', at: '2026-12-14T10:00:00.000Z', serverSequence: 7 };
  await second.sync.apply(change, inherited({ origin: inherited(origin) }));
  await expect.poll(() => origins.length).toBe(1);
  expect(origins[0]).toMatchObject({ kind: 'remote', ...origin });
}, 20_000);

test('a document that is still loading is not ready, and an unknown one not found', async () => {
  const kernel = await viewer();
  const opening = kernel.documents.open(
    { kind: 'bytes', id: 'loading', bytes: bytes.slice() },
    { scope: ['*'], sync: 'client' },
  );
  expect(kernel.documents.get('loading')?.status).toBe('loading');
  for (const [id, code] of [
    ['loading', 'not-ready'],
    ['nowhere', 'not-found'],
  ]) {
    const sync = documentSync(kernel, id);
    const refusal = { code, capability: 'documents' };
    await expect(sync.snapshot()).rejects.toMatchObject(refusal);
    let thrown: unknown;
    try {
      sync.onChange(() => {});
    } catch (error) {
      thrown = error;
    }
    expect({ ...(thrown as object) }).toMatchObject(refusal);
  }
  await opening;
  expect((await documentSync(kernel, 'loading').snapshot()).records).toEqual([]);
}, 20_000);

test('an aborted apply still in the queue writes nothing', async () => {
  const kernel = await viewer();
  const first = await open(kernel, 'first', true);
  const second = await open(kernel, 'second', true);
  const { change, ref } = await squareChange(first);
  const key = await first.sync.keyOf(ref);
  // Asked for first, so the apply waits behind it.
  const before = second.sync.snapshot();
  const queued = second.sync.apply(change);
  queued.abort(new Error('changed my mind'));
  await expect(queued).rejects.toMatchObject({ name: 'AbortError' });
  expect((await before).records).toEqual([]);
  expect((await second.sync.snapshot()).records).toEqual([]);
  // Each of the four calls can be aborted.
  const calls = [second.sync.snapshot(), second.sync.keyOf(ref), second.sync.refOf(key!)];
  for (const call of calls) call.abort();
  for (const answer of await Promise.allSettled(calls)) {
    expect(answer).toMatchObject({ status: 'rejected', reason: { name: 'AbortError' } });
  }
  // A call that answered already doesn't mind.
  const answered = second.sync.snapshot();
  await answered;
  answered.abort();
}, 20_000);

test('closing a document drops its sync subscription', async () => {
  const kernel = await viewer();
  const subscriptions = () => kernelCounts(kernel).subscriptions;
  const other = await open(kernel, 'other', true);
  const before = subscriptions();
  const doc = await open(kernel, 'closing', true);
  const stop = doc.sync.onChange(() => {});
  const changes: SyncChange[] = [];
  other.sync.onChange((change) => {
    changes.push(change);
  });
  expect(subscriptions()).toBe(before + 2);
  await kernel.documents.close('closing');
  expect(subscriptions()).toBe(before + 1);
  // Stopping it afterwards is fine, and the other document's goes on.
  stop();
  expect(subscriptions()).toBe(before + 1);
  await other.annotation.create(other.page, {
    subtype: 'square',
    rect: { x: 10, y: 10, width: 50, height: 50 },
  });
  expect(changes).toHaveLength(1);
}, 20_000);

/** What another person's record could hold to be read as one of the wire's own marks. */
const PEER_MARKS: [string, unknown][] = [
  ['$host', 1],
  ['$hostBytes', 1],
  ['$bytes', 'AAAA'],
  ['$number', 'NaN'],
  ['$undefined', true],
  ['$fn', 'js:1'],
  ['$ref', 1],
  ['$promise', 1],
  ['$kernel', 'kernel'],
  ['$set', []],
  ['$map', []],
  ['$signal', { aborted: true }],
  ['$error', { name: 'Error', message: 'no' }],
  ['$$host', 1],
  ['payload', 0],
];

test.each(PEER_MARKS)(
  "a peer's record that holds %s reaches the engine as it was sent",
  async (key, value) => {
    const given: unknown[][] = [];
    const engine = createLocalEngine({ runtime: { prefer: 'wasm' } });
    const openDocument = engine.open.bind(engine);
    engine.open = ((...args: Parameters<typeof openDocument>) => {
      const opening = openDocument(...args);
      void opening.then((handle) => {
        const sync = (handle as unknown as { sync: { apply(...args: unknown[]): unknown } }).sync;
        const apply = sync.apply.bind(sync);
        sync.apply = (...call: unknown[]) => {
          given.push(call);
          return apply(...call);
        };
      });
      return opening;
    }) as typeof engine.open;
    const kernel = createKernel({
      engine,
      plugins: [stagePlugin(), interactionPlugin(), annotationPlugin(), pageEditPlugin()],
    });
    kernels.push(kernel);
    await kernel.start();
    const first = await open(kernel, 'first', true);
    const second = await open(kernel, 'second', true);
    const { change } = await squareChange(first);
    const [record] = change.records;
    const mark = { [key]: value };
    const held = kernelCounts(kernel);
    const changes = [{ ...record, ...mark }, { ...record, note: mark }, mark].map(
      (each) => ({ ...change, records: [each] }) as unknown as SyncChange,
    );
    for (const sent of changes) {
      given.length = 0;
      // The engine's to take or refuse; a reader's record is refused whatever it holds.
      const answer = await second.sync.apply(sent, { author: READER }).catch(() => null);
      expect(answer?.applied ?? []).toEqual([]);
      if (given.length > 0) {
        expect(given[0][0]).toStrictEqual(sent);
        expect(given[0][1]).toStrictEqual({ author: READER });
      }
    }
    expect((await second.sync.snapshot()).records).toEqual([]);
    expect(kernelCounts(kernel)).toEqual(held);
    expect(given.length).toBe(1);
  },
  20_000,
);
