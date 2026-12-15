/**
 * `doc.sync` through the Rust kernel (`documentSync`, CU-C8): the three checks every wrapper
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
import { StageToken } from '@embedpdf/plugin-stage';

import { WasmKernel, set_host_bytes_source, set_host_release } from '../wasm-node/epdf_web.js';
import { hostBytes, releaseHost } from '../src/engine-bridge';
import {
  annotationPlugin,
  createKernel,
  documentSync,
  interactionPlugin,
  setWasmKernel,
  stagePlugin,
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

async function viewer() {
  const kernel = createKernel({
    engine: createLocalEngine({ runtime: { prefer: 'wasm' } }),
    plugins: [stagePlugin(), interactionPlugin(), annotationPlugin()],
  });
  kernels.push(kernel);
  await kernel.start();
  return kernel;
}

/** Open a copy of the file as `id`, with or without sync. */
async function open(kernel: Kernel, id: string, sync: boolean) {
  await kernel.documents.open({ kind: 'bytes', id, bytes: bytes.slice() }, { scope: ['*'], sync });
  const stage = kernel.capability(StageToken, id);
  stage.setViewportSize({ width: 800, height: 600 });
  return {
    page: stage.listVisiblePages()[0].ref,
    annotation: kernel.capability(AnnotationToken, id),
    sync: documentSync(kernel, id),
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

test('opt-in off answers sync-disabled', async () => {
  const kernel = await viewer();
  const doc = await open(kernel, 'plain', false);
  await expect(doc.sync.snapshot()).rejects.toMatchObject({
    code: 'Conflict',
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
