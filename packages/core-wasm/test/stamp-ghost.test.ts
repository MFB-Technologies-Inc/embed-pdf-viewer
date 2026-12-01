/**
 * A stamp ghost's `preview` through the wire (#1189, CU-C6a fix round 3): the
 * same function while the ghost shows the same stamp, and the new stamp's
 * when another is armed, even where every other member of the ghost is the
 * same, as a mark of the same size shown in a field's box through
 * `hoverGhostIn` is.
 */
import { readFile } from 'node:fs/promises';
import { afterEach, beforeAll, expect, test } from 'vitest';
import { createLocalEngine } from '@embedpdf/engine';
import type { Kernel } from '@embedpdf/core';
import { AnnotationToken } from '@embedpdf/plugin-annotation/contract/host';
import { StageToken } from '@embedpdf/plugin-stage';

import { WasmKernel, set_host_bytes_source, set_host_release } from '../wasm-node/epdf_web.js';
import { hostBytes, releaseHost } from '../src/engine-bridge';
import {
  annotationPlugin,
  createKernel,
  interactionPlugin,
  setWasmKernel,
  stagePlugin,
} from '../src';

const kernels: Kernel[] = [];
let bytes: Uint8Array;

/** A PNG header for a 100 by 50 image, then `tail`: two stamps of one size. */
const png = (tail: number) =>
  new Uint8Array([
    0x89,
    0x50,
    0x4e,
    0x47,
    0x0d,
    0x0a,
    0x1a,
    0x0a,
    0,
    0,
    0,
    0x0d,
    0x49,
    0x48,
    0x44,
    0x52,
    0,
    0,
    0,
    100,
    0,
    0,
    0,
    50,
    tail,
  ]);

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

test('a new mark over the same box shows its own preview', async () => {
  const kernel = createKernel({
    engine: createLocalEngine({ runtime: { prefer: 'wasm' } }),
    plugins: [stagePlugin(), interactionPlugin(), annotationPlugin()],
  });
  kernels.push(kernel);
  await kernel.start();
  await kernel.documents.open({ kind: 'bytes', id: 'fixture', bytes }, { scope: ['*'] });
  const stage = kernel.capability(StageToken, 'fixture');
  stage.setViewportSize({ width: 800, height: 600 });
  const page = stage.listVisiblePages()[0].ref;
  const annotation = kernel.capability(AnnotationToken, 'fixture');
  const place = { page, box: { x: 100, y: 100, width: 100, height: 50 }, rot: 0 };
  const previewBytes = async (preview: unknown) =>
    Array.from(
      (
        (await (preview as (w: number) => Promise<{ bytes: Uint8Array }>)(200)).bytes as Uint8Array
      ).slice(-1),
    );

  await annotation.stamps.arm({ source: png(1) });
  annotation.hoverGhostIn(place);
  const first = annotation.getImageGhost(page);
  expect(first?.preview).toBeTypeOf('function');
  annotation.hoverGhostIn({ ...place });
  expect(annotation.getImageGhost(page)?.preview).toBe(first!.preview);
  expect(await previewBytes(first!.preview)).toEqual([1]);

  await annotation.stamps.arm({ source: png(2) });
  annotation.hoverGhostIn({ ...place });
  const second = annotation.getImageGhost(page);
  expect(second?.box).toEqual(first?.box);
  expect(second?.preview).not.toBe(first!.preview);
  expect(await previewBytes(second!.preview)).toEqual([2]);
}, 10000);
