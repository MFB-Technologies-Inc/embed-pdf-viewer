/**
 * What an app may hand `documents.open()` as its options, and `createKernel()` as its settings:
 * any object. The viewer's `scope` and `identity` hold in every document opened without its own,
 * whatever that object is. Run through the real kernel and bridge over the TypeScript local
 * engine; upstream's kernel answers the same.
 */
import { readFile } from 'node:fs/promises';
import { runInNewContext } from 'node:vm';
import { afterEach, beforeAll, describe, expect, test, vi } from 'vitest';
import { createLocalEngine } from '@embedpdf/engine';
import type { InitialDocument, Kernel, OpenDocumentOptions, ViewerSettings } from '@embedpdf/core';
import { AnnotationToken } from '@embedpdf/plugin-annotation';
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

const READ_ONLY = ['doc.open', 'doc.render', 'doc.annotate.read'];
const OWN_ONLY = [...READ_ONLY, 'annotations:create:self', 'annotations:update:self'];
const DANA = { userId: 'dana', displayName: 'Dana', groupId: 'legal' };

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

async function viewer(settings: unknown) {
  return started({ settings });
}

/** `members` beside what every kernel here has, with their property descriptors. */
async function started(members: object) {
  const options = {
    engine: createLocalEngine({ runtime: { prefer: 'wasm' } }),
    plugins: [stagePlugin(), interactionPlugin(), annotationPlugin()],
  };
  Object.defineProperties(options, Object.getOwnPropertyDescriptors(members));
  const kernel = createKernel(options as Parameters<typeof createKernel>[0]);
  kernels.push(kernel);
  await kernel.start();
  return kernel;
}

const source = (id: string) => ({ kind: 'bytes', id, bytes: bytes.slice() }) as const;

/** Draw a square in document `id`. */
async function draw(kernel: Kernel, id: string) {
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

/** A create in document `id` is refused, and nothing is written. */
async function refusesToWrite(kernel: Kernel, id: string) {
  await expect(draw(kernel, id)).rejects.toMatchObject({ code: 'permission-denied' });
  expect(kernel.capability(AnnotationToken, id).list()).toEqual([]);
}

/** `members` as accessors of a class instance: inherited, and nothing to enumerate. */
function inherited(members: Record<string, unknown>): object {
  class Holder {}
  for (const [name, value] of Object.entries(members)) {
    Object.defineProperty(Holder.prototype, name, { get: () => value });
  }
  return new Holder();
}

/** `members` as own members nothing enumerates. */
function hidden(members: Record<string, unknown>): object {
  const out = {};
  for (const [name, value] of Object.entries(members)) Object.defineProperty(out, name, { value });
  return out;
}

/** An object whose member `name` answers `value` once, then undefined. */
function once(name: string, value: unknown): object {
  let given = false;
  return Object.defineProperty({}, name, {
    enumerable: true,
    get: () => {
      if (given) return undefined;
      given = true;
      return value;
    },
  });
}

class Options {
  name = 'Contract';
}

/** Options that name no scope of their own, or name it where only one read finds it. */
const SHAPES: [string, () => object, ViewerSettings['scope']][] = [
  ['a plain object', () => ({ name: 'Contract' }), READ_ONLY],
  ['a class instance', () => new Options(), READ_ONLY],
  ['an object from another realm', () => runInNewContext("({ name: 'Contract' })"), READ_ONLY],
  ['a function with members', () => Object.assign(() => {}, { sync: false }), READ_ONLY],
  ['a getter that answers once', () => once('scope', READ_ONLY), null],
];

describe('options that are not a plain object keep the rights they are opened with', () => {
  for (const [what, options, scope] of SHAPES) {
    test(`open(): ${what}`, async () => {
      const kernel = await viewer({ scope });
      await kernel.documents.open(source('a'), options() as OpenDocumentOptions);
      await refusesToWrite(kernel, 'a');
    });

    test(`openAll(): ${what}`, async () => {
      const kernel = await viewer({ scope });
      const initial = Object.assign(options(), { source: source('a') });
      const opened = vi.fn();
      kernel.documents.onOpened(opened);
      kernel.documents.openAll([initial as InitialDocument]);
      await vi.waitFor(() => expect(opened).toHaveBeenCalled());
      await refusesToWrite(kernel, 'a');
    });
  }

  test('open(): no options, left out or undefined', async () => {
    const kernel = await viewer({ scope: READ_ONLY });
    await kernel.documents.open(source('a'));
    await kernel.documents.open(source('b'), undefined);
    await refusesToWrite(kernel, 'a');
    await refusesToWrite(kernel, 'b');
  });

  // The signal is left out: aborting it cancels no open here, whatever the options are.
  test('the name and activate may be inherited', async () => {
    const kernel = await viewer({});
    const options = inherited({ name: 'Contract', activate: false });
    await kernel.documents.open(source('a'), {});
    const opening = kernel.documents.open(source('b'), options);
    expect(kernel.documents.get('b')?.name).toBe('Contract');
    await opening;
    expect(kernel.documents.getActiveId()).toBe('a');
  });

  // Upstream's kernel copies own enumerable members only: a risk an app should know of
  // (docs/research/upstream-catchup-2026-12-14/decisions.md, ER-D4).
  for (const [what, options] of [
    ['inherited', inherited({ scope: READ_ONLY })],
    ['not enumerable', hidden({ scope: READ_ONLY })],
  ] as const) {
    test(`a document's own scope that is ${what} is no scope, as upstream`, async () => {
      const kernel = await viewer({});
      await kernel.documents.open(source('a'), options);
      await expect(draw(kernel, 'a')).resolves.toMatchObject({ subtype: 'square' });
    });
  }
});

describe('who the user is survives the way in', () => {
  const IDENTITIES: [string, () => object][] = [
    ['a plain object', () => ({ ...DANA })],
    ['members nothing enumerates', () => hidden(DANA)],
    ['inherited members', () => inherited(DANA)],
    ['an object from another realm', () => runInNewContext(`(${JSON.stringify(DANA)})`)],
  ];
  const opens: [string, (identity: object) => Promise<Kernel>][] = [
    [
      'open()',
      async (identity) => {
        const kernel = await viewer({ scope: OWN_ONLY, identity: { userId: 'someone else' } });
        await kernel.documents.open(source('a'), { identity });
        return kernel;
      },
    ],
    [
      'openAll()',
      async (identity) => {
        const kernel = await viewer({ scope: OWN_ONLY, identity: { userId: 'someone else' } });
        const opened = vi.fn();
        kernel.documents.onOpened(opened);
        kernel.documents.openAll([{ source: source('a'), identity }]);
        await vi.waitFor(() => expect(opened).toHaveBeenCalled());
        return kernel;
      },
    ],
    [
      "the viewer's settings",
      async (identity) => {
        const kernel = await viewer({ scope: OWN_ONLY, identity });
        await kernel.documents.open(source('a'), new Options());
        return kernel;
      },
    ],
    [
      'updateSettings()',
      async (identity) => {
        const kernel = await viewer({ scope: OWN_ONLY });
        kernel.updateSettings({ identity });
        await kernel.documents.open(source('a'));
        return kernel;
      },
    ],
  ];
  for (const [where, openAs] of opens) {
    for (const [what, identity] of IDENTITIES) {
      test(`${where}: ${what}`, async () => {
        const kernel = await openAs(identity());
        const drawn = await draw(kernel, 'a');
        expect(drawn).toMatchObject({ author: 'Dana', userId: 'dana', groupId: 'legal' });
      });
    }
  }
});

describe("the viewer's own scope", () => {
  const SETTINGS: [string, () => object][] = [
    ['a class instance', () => Object.assign(new (class Settings {})(), { scope: READ_ONLY })],
    ['a function with members', () => Object.assign(() => {}, { scope: READ_ONLY })],
    ['inherited', () => inherited({ scope: READ_ONLY })],
    [
      'not enumerable, on a class instance',
      () => Object.defineProperty(new (class Settings {})(), 'scope', { value: READ_ONLY }),
    ],
    [
      'an object from another realm',
      () => runInNewContext(`({ scope: ${JSON.stringify(READ_ONLY)} })`),
    ],
    ['a getter that answers once', () => once('scope', READ_ONLY)],
  ];
  for (const [what, settings] of SETTINGS) {
    test(`createKernel(): ${what}`, async () => {
      const kernel = await viewer(settings());
      await kernel.documents.open(source('a'));
      await refusesToWrite(kernel, 'a');
    });

    test(`updateSettings(): ${what}`, async () => {
      const kernel = await viewer({});
      kernel.updateSettings(settings());
      await kernel.documents.open(source('a'));
      await refusesToWrite(kernel, 'a');
    });
  }

  test('createKernel() reads `settings` once', async () => {
    const kernel = await started(once('settings', { scope: READ_ONLY }));
    await kernel.documents.open(source('a'));
    await refusesToWrite(kernel, 'a');
  });
});

describe('what else the options and sources carry arrives', () => {
  const opens: [string, () => unknown][] = [
    ['bytes', () => source('a')],
    // A picked file and a `Blob` are taken here only; upstream's engine wants bytes.
    ['a File', () => ({ kind: 'bytes', id: 'a', bytes: new File([bytes.slice()], 'a.pdf') })],
    ['a Blob', () => ({ kind: 'bytes', id: 'a', bytes: new Blob([bytes.slice()]) })],
    ['a function', () => () => source('a')],
  ];
  for (const [what, given] of opens) {
    test(`${what}, with options that are a class instance`, async () => {
      const kernel = await viewer({ scope: READ_ONLY });
      const options = Object.assign(new Options(), { signal: new AbortController().signal });
      const { document } = await kernel.documents.open(given() as never, options);
      expect(document).toMatchObject({ id: 'a', name: 'Contract', status: 'ready' });
      await refusesToWrite(kernel, 'a');
    });
  }
});
