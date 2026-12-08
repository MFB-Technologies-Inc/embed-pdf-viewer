/**
 * Review Focus 4 (runtime#140) in the browser Rust viewer: the wasm runtime draws the random
 * bytes a save needs from the host's `crypto.getRandomValues`. With no `globalThis.crypto`, a
 * signing candidate's save fails with an error, and nothing aborts: the same kernel, its engine
 * and the Rust plugins go on working, and once Web Crypto is back the signing goes through.
 * Upstream's check of the runtime itself is `packages/engine/runtime/test/wasm-no-web-crypto.test.mjs`;
 * this is the same rule one level up, over whichever wasm payload the checkout's
 * `packages/engine/runtime/npm/wasm32/lib` holds (the Rust-core wasm32-eh payload in the
 * integration run).
 *
 * The second test takes `crypto` away from everyone, as a host without Web Crypto has it. The
 * Rust kernel names a change it stages with a UUID drawn from Web Crypto, as `generateUuidV7` in
 * `packages/core/main/src/changes.ts` does; with none, the call that stages it fails with
 * TypeScript's error, and the kernel lives on.
 */
import { readFile } from 'node:fs/promises';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { afterEach, beforeAll, expect, test } from 'vitest';
import { createLocalEngine } from '@embedpdf/engine';
import type { Kernel } from '@embedpdf/core';
import { buildDetachedCms, createTestSigner, profileFor } from '@embedpdf/core-signature';
import { SignatureToken } from '@embedpdf/plugin-signature';
import { AnnotationToken } from '@embedpdf/plugin-annotation';

import { WasmKernel, set_host_bytes_source, set_host_release } from '../wasm-node/epdf_web.js';
import {
  annotationPlugin,
  createKernel,
  formPlugin,
  interactionPlugin,
  setWasmKernel,
  signaturePlugin,
  stagePlugin,
} from '../src';
import { hostBytes, releaseHost } from '../src/engine-bridge';

const here = dirname(fileURLToPath(import.meta.url));
const fixtures = resolve(here, '..', '..', 'engine', 'main', 'test', 'fixtures');
const FIELD = { kind: 'fqn', name: 'sig' } as const;

let unsigned: Uint8Array;
let artwork: Uint8Array;
let hello: Uint8Array;
let kernel: Kernel | undefined;

beforeAll(async () => {
  setWasmKernel(WasmKernel);
  set_host_bytes_source(hostBytes);
  set_host_release(releaseHost);
  unsigned = new Uint8Array(await readFile(resolve(fixtures, 'unsigned_sigfield.pdf')));
  artwork = new Uint8Array(await readFile(resolve(fixtures, 'signature_artwork.pdf')));
  hello = new Uint8Array(await readFile(resolve(fixtures, 'hello_world.pdf')));
});
afterEach(async () => {
  await kernel?.destroy();
  kernel = undefined;
});

/** The status `id` settles at: polled, so a failed open shows as its status, not a timeout. */
async function settled(k: Kernel, id: string): Promise<string | undefined> {
  for (let i = 0; i < 200; i++) {
    const doc = k.documents.list().find((d: { id: string }) => d.id === id);
    if (doc && doc.status !== 'loading') return doc.status;
    await new Promise((done) => setTimeout(done, 25));
  }
  return k.documents.list().find((d: { id: string }) => d.id === id)?.status;
}

/** Whether the code asking for `crypto` is the wasm runtime's own glue (its payload's js). */
const RUNTIME_GLUE =
  /npm\/wasm32\/lib\/(embedpdf\.node\.c?js|embedpdf\.browser\.js|wasm-inline\.js)/;
const asked: string[] = [];

/**
 * Run `body` with `globalThis.crypto` gone for the wasm runtime, as a host without Web Crypto has
 * it. Only the runtime loses it: the TS engine names a candidate with `generateUuid` before the
 * runtime saves it, and epdf-web seeds from `getrandom`, so a `crypto` gone for every caller
 * would fail those first and never reach the save runtime#140 is about. The runtime's glue reads
 * the global at each draw, so the getter decides by who is reading.
 */
async function withoutWebCrypto<T>(body: () => Promise<T>): Promise<T> {
  const webCrypto = Object.getOwnPropertyDescriptor(globalThis, 'crypto')!;
  const real = (webCrypto.get ? webCrypto.get.call(globalThis) : webCrypto.value) as Crypto;
  Object.defineProperty(globalThis, 'crypto', {
    configurable: true,
    get() {
      const limit = Error.stackTraceLimit;
      Error.stackTraceLimit = 64;
      const stack = new Error().stack ?? '';
      Error.stackTraceLimit = limit;
      const runtime = RUNTIME_GLUE.test(stack);
      asked.push(runtime ? 'runtime' : 'other');
      return runtime ? undefined : real;
    },
  });
  try {
    return await body();
  } finally {
    Object.defineProperty(globalThis, 'crypto', webCrypto);
  }
}

test('without Web Crypto a signing candidate fails to save with an error, and nothing aborts', async () => {
  const engine = createLocalEngine({ runtime: { prefer: 'wasm' } });
  const k = createKernel({
    engine,
    plugins: [stagePlugin(), interactionPlugin(), formPlugin(), signaturePlugin()],
  });
  kernel = k;
  await k.start();
  const ready = new Promise<void>((done) => {
    const off = k.documents.onOpened(() => {
      off();
      done();
    });
  });
  k.documents.openAll([
    { source: { kind: 'bytes', id: 'unsigned', bytes: unsigned }, scope: ['*'] },
  ]);
  await ready;
  const signature = k.capability(SignatureToken, 'unsigned') as unknown as Record<
    string,
    (...args: any[]) => any
  >;
  await signature.refresh();

  const failure = await withoutWebCrypto(async () => {
    let error: Error | null = null;
    try {
      await signature.prepareSignature({ field: FIELD, appearance: artwork });
    } catch (thrown) {
      error = thrown as Error;
    }
    // Still without Web Crypto: the module lives on, the document reads and another one opens.
    await signature.refresh();
    k.documents.openAll([{ source: { kind: 'bytes', id: 'hello', bytes: hello }, scope: ['*'] }]);
    expect(await settled(k, 'hello')).toBe('ready');
    return error;
  });
  expect(failure, 'the save of the candidate fails').toBeInstanceOf(Error);
  expect(String(failure)).toMatch(/failed to save the signing candidate/);
  expect(asked, 'the runtime asked for Web Crypto and found none').toContain('runtime');
  expect(signature.getPending()).toBeNull();

  // The same kernel, engine and plugins: a signing now goes through and verifies.
  const signer = await createTestSigner();
  const prepared = await signature.prepareSignature({ field: FIELD, appearance: artwork });
  const cms = await buildDetachedCms({
    digest: prepared.digest,
    hash: prepared.algorithm,
    profile: profileFor('ETSI.CAdES.detached'),
    signer,
  });
  const result = await signature.completeSignature(prepared.signingId, cms);
  expect(result.signature).toMatchObject({ fieldName: 'sig', signed: true });
  const [verdict] = await signature.validate();
  expect(verdict).toMatchObject({ integrity: 'valid' });
}, 30_000);

test('without Web Crypto at all, a change fails to stage with an error, and the kernel lives on', async () => {
  const k = createKernel({
    engine: createLocalEngine({ runtime: { prefer: 'wasm' } }),
    plugins: [stagePlugin(), interactionPlugin(), annotationPlugin()],
  });
  kernel = k;
  await k.start();
  await k.documents.open({ kind: 'bytes', id: 'hello', bytes: hello }, { scope: ['*'] });
  const stage = k.capability({ name: 'stage' } as never, 'hello') as unknown as Record<
    string,
    (...args: any[]) => any
  >;
  stage.setViewportSize({ width: 800, height: 600 });
  const page = stage.listVisiblePages()[0].ref;
  const annotation = k.capability(AnnotationToken, 'hello') as unknown as Record<
    string,
    (...args: any[]) => any
  >;
  const square = { subtype: 'square', rect: { x: 50, y: 50, width: 100, height: 100 } };
  const before = annotation.list().length;

  const webCrypto = Object.getOwnPropertyDescriptor(globalThis, 'crypto')!;
  Object.defineProperty(globalThis, 'crypto', { value: undefined, configurable: true });
  try {
    let failure: unknown = null;
    try {
      await annotation.create(page, square);
    } catch (error) {
      failure = error;
    }
    // TypeScript's `generateUuidV7` reading `globalThis.crypto.getRandomValues`: a TypeError, not
    // a trap of the wasm module (`RuntimeError: unreachable`).
    expect(failure).toBeInstanceOf(Error);
    expect((failure as Error).name).toBe('TypeError');
    expect((failure as Error).message).toBe(
      "Cannot read properties of undefined (reading 'getRandomValues')",
    );
    expect(String(failure)).toMatch(
      /Cannot read properties of undefined \(reading 'getRandomValues'\)/,
    );
    expect(String(failure)).not.toMatch(/unreachable/);
    // A `crypto` with no `getRandomValues`: V8 names the call as TypeScript's source spells it.
    Object.defineProperty(globalThis, 'crypto', { value: {}, configurable: true });
    failure = null;
    try {
      await annotation.create(page, square);
    } catch (error) {
      failure = error;
    }
    expect(failure).toBeInstanceOf(Error);
    expect((failure as Error).name).toBe('TypeError');
    expect((failure as Error).message).toBe('globalThis.crypto.getRandomValues is not a function');
    // Still without Web Crypto: what needs no entropy answers.
    expect(annotation.list().length).toBe(before);
    expect(stage.listVisiblePages()).toHaveLength(1);
  } finally {
    Object.defineProperty(globalThis, 'crypto', webCrypto);
  }
  // Web Crypto back: the same kernel stages the change.
  await annotation.create(page, square);
  expect(annotation.list().length).toBe(before + 1);
}, 30_000);
