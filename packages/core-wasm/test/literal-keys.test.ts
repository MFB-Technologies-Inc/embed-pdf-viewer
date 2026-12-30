/**
 * Maps whose keys are a document's or an app's own names (form fields, custom metadata, document
 * and surface ids, reviewers): a name that reads as a mark of the wire is still that name, in a map
 * the kernel reads or builds by key as in one it only passes on. Run through the real kernel and
 * bridge over the TypeScript local engine; upstream's kernel answers the same, but where a test
 * says so.
 */
import { afterAll, afterEach, beforeAll, describe, expect, test } from 'vitest';
import type { Kernel } from '@embedpdf/core';
import { createLocalEngine } from '@embedpdf/engine';
import { BANDS_PNG, BARE_PAGE_FIXTURE_PDF } from '@embedpdf/engine-core/conformance';
import { AnnotationToken } from '@embedpdf/plugin-annotation/contract/host';
import { FormToken } from '@embedpdf/plugin-form/contract/host';
import { MetadataToken } from '@embedpdf/plugin-metadata';
import { ShellToken } from '@embedpdf/plugin-shell';
import { StampToken } from '@embedpdf/plugin-stamp';

import { WasmKernel, set_host_bytes_source, set_host_release } from '../wasm-node/epdf_web.js';
import { hostBytes, releaseHost } from '../src/engine-bridge';
import {
  annotationPlugin,
  createKernel,
  formPlugin,
  interactionPlugin,
  metadataPlugin,
  setWasmKernel,
  shellPlugin,
  stampPlugin,
} from '../src';

// The capabilities as the proxy hands them over: upstream's contracts, loosely typed here.
type Capability = Record<string, (...args: any[]) => any>;
type Members = Record<string, unknown>;

const MARKS = [
  'abortSignal',
  'byteLength',
  'bytes',
  'error',
  'file',
  'fn',
  'function',
  'host',
  'hostBytes',
  'i18nLoaderRef',
  'imageBytes',
  'kernel',
  'map',
  'number',
  'promise',
  'ref',
  'set',
  'signal',
  'snapshot',
  'textLayout',
  'undefined',
];
/** Every mark, and the form the wire writes one a caller owns in, side by side. */
const NAMES = MARKS.flatMap((mark) => [`$${mark}`, `$$${mark}`]);

/** `{ [name]: valueOf(name) }`, each an own member, `__proto__` too. */
const mapOf = <Value>(names: readonly string[], valueOf: (name: string) => Value) =>
  Object.fromEntries(names.map((name) => [name, valueOf(name)])) as Record<string, Value>;

let engine: Awaited<ReturnType<typeof createLocalEngine>>;
/** A text field by every name, each holding `js:0`: the first function a kernel holds. */
let texts: Uint8Array;
/** A ticked checkbox by each of these names, and a text field. */
let boxes: Uint8Array;
const BOXES = ['$undefined', '$kernel', '$$undefined'];
const kernels: Kernel[] = [];

beforeAll(async () => {
  setWasmKernel(WasmKernel);
  set_host_bytes_source(hostBytes);
  set_host_release(releaseHost);
  engine = await createLocalEngine({ runtime: { prefer: 'wasm' } });
  const formOf = async (id: string, fields: Members[]) => {
    const author = await engine.open(
      { kind: 'bytes', id, bytes: BARE_PAGE_FIXTURE_PDF.slice() },
      { scope: ['*'] },
    );
    const page = (await author.pages.list()).pages[0]!.ref;
    const at = { widgets: [{ page, rect: { x: 20, y: 20, width: 20, height: 20 } }] };
    for (const { value, ...field } of fields) {
      const created = await author.forms.create({ ...field, ...at } as never);
      if (value) await author.forms.setValue(created.field.ref, value as never);
    }
    const bytes = await author.download();
    await author.close();
    return bytes;
  };
  texts = await formOf(
    'texts',
    [...NAMES, '__proto__', 'plain'].map((name) => ({
      kind: 'text',
      name,
      value: { value: 'js:0' },
    })),
  );
  boxes = await formOf('boxes', [
    ...BOXES.map((name) => ({ kind: 'checkbox', name })),
    { kind: 'text', name: 'plain' },
  ]);
}, 60_000);
afterAll(async () => {
  await engine.destroy();
});
afterEach(async () => {
  for (const kernel of kernels.splice(0)) await kernel.destroy();
});

async function boot() {
  const kernel = createKernel({
    engine,
    plugins: [
      interactionPlugin(),
      annotationPlugin({ tools: NAMES.map((id) => tool(id)) } as never),
      formPlugin(),
      metadataPlugin(),
      stampPlugin(),
      shellPlugin(),
    ],
  });
  kernels.push(kernel);
  await kernel.start();
  return kernel;
}
const tool = (id: string) => ({ id, subtype: 'square', defaults: { strokeWidth: 7 } });

async function openForm(bytes: Uint8Array) {
  const kernel = await boot();
  await kernel.documents.open(
    { kind: 'bytes', id: 'form', bytes: bytes.slice() },
    { scope: ['*'] },
  );
  const form = kernel.capability(FormToken, 'form') as unknown as Capability;
  await form.refresh();
  return { kernel, form };
}
/** A plugin's slice of the state, a document's or the workspace's; a mirror's by its suffix. */
const slice = (kernel: Kernel, plugin: string, mirror = ''): any => {
  const plugins = (kernel as any).getState().plugins as Members;
  const id = Object.keys(plugins).find(
    (key) => key === plugin || (key.startsWith(`${plugin}::`) && key.endsWith(mirror)),
  );
  return plugins[id!];
};

describe('form fields', () => {
  test('exportValues(): every field by its own name', async () => {
    const { form } = await openForm(texts);
    const values = form.exportValues() as Members;
    for (const name of [...NAMES, 'plain']) {
      expect([name, Object.hasOwn(values, name), values[name]]).toEqual([name, true, 'js:0']);
    }
  });

  test("exportValues(): a field named __proto__ is in it, which upstream's assignment loses", async () => {
    const { form } = await openForm(texts);
    const values = form.exportValues() as Members;
    expect(Object.getPrototypeOf(values)).toBe(Object.prototype);
    expect(Object.getOwnPropertyDescriptor(values, '__proto__')?.value).toBe('js:0');
  });

  // Upstream's kernel finds no field named __proto__.
  test.each([...NAMES, '__proto__'])(
    'importValues({ %s }) writes that field alone',
    async (name) => {
      const { form } = await openForm(texts);
      const { applied, skipped, failed } = await form.importValues(mapOf([name], () => 'new'));
      expect({ applied: applied.length, skipped, failed }).toEqual({
        applied: 1,
        skipped: [],
        failed: [],
      });
      const written = form.list().filter((field: Members) => field.value === 'new');
      expect(written.map((field: Members) => field.name)).toEqual([name]);
    },
  );

  test('what exportValues() gave goes back in, every name at once', async () => {
    const { form } = await openForm(texts);
    const names = [...NAMES, 'plain'];
    const result = await form.importValues(mapOf(names, (name) => `new ${name}`));
    expect(result).toMatchObject({ skipped: [], failed: [] });
    expect(result.applied).toHaveLength(names.length);
    expect(form.exportValues()).toMatchObject(mapOf(names, (name) => `new ${name}`));
    expect((await form.importValues(form.exportValues())).skipped).toEqual([]);
  });

  test('a ticked checkbox by such a name, and the rest of the map with it', async () => {
    const { form } = await openForm(boxes);
    const result = await form.importValues({ ...mapOf(BOXES, () => true), plain: 'too' });
    expect(result).toMatchObject({ skipped: [], failed: [] });
    expect(form.exportValues()).toEqual({ ...mapOf(BOXES, () => true), plain: 'too' });
    expect(form.list().filter((field: Members) => field.checked)).toHaveLength(BOXES.length);
    await form.importValues({ $undefined: false });
    expect(form.exportValues()).toMatchObject({ $undefined: false, $$undefined: true });
  });

  test('a name the form lacks is reported as it was given', async () => {
    const { form } = await openForm(boxes);
    const { skipped } = await form.importValues({ $host: 'x', $$host: 'y' });
    expect(skipped.map(({ ref }: Members) => ref)).toEqual(['$host', '$$host']);
  });

  describe('an import with $undefined: true is taken at the call', () => {
    const started = async (loaded: boolean) => {
      const kernel = await boot();
      await kernel.documents.open(
        { kind: 'bytes', id: 'form', bytes: boxes.slice() },
        { scope: ['*'] },
      );
      const form = kernel.capability(FormToken, 'form') as unknown as Capability;
      if (loaded) await form.refresh!();
      return { kernel, form };
    };

    test.each([
      ['the fields loaded', true],
      ['the fields still to load', false],
    ])('a change right after it is not written, %s', async (_, loaded) => {
      const { form } = await started(loaded);
      const values: Members = { $undefined: true, $kernel: false, plain: 'given' };
      const call = form.importValues!(values);
      // Upstream reads the map once the fields are there; the bridge reads every map at the call.
      Object.assign(values, { $undefined: false, $kernel: true, plain: 'changed' });
      expect(await call).toMatchObject({ skipped: [], failed: [] });
      expect(form.exportValues!()).toMatchObject({
        $undefined: true,
        $kernel: false,
        plain: 'given',
      });
    });

    test('each value is read once', async () => {
      const { form } = await started(true);
      let reads = 0;
      const values = Object.defineProperty({ plain: 'x' }, '$undefined', {
        enumerable: true,
        get: () => ++reads === 1,
      });
      expect((await form.importValues!(values)).applied).toHaveLength(2);
      expect(form.exportValues!()).toMatchObject({ $undefined: true, plain: 'x' });
    });

    test.each([
      ['with it', { $undefined: true, plain: 'x' }],
      ['without it', { $kernel: true, plain: 'x' }],
    ])('closing the document right after it, %s', async (_, values) => {
      const { kernel, form } = await started(true);
      const call = form.importValues!(values);
      const closed = kernel.documents.close('form');
      expect(await call).toMatchObject({ applied: [{}, {}], skipped: [], failed: [] });
      await closed;
    });
  });

  test('$undefined: true is skipped where no checkbox has the name', async () => {
    const { form } = await openForm(texts);
    const { applied, skipped } = await form.importValues({ $undefined: true, plain: 'x' });
    expect(applied).toHaveLength(1);
    expect(skipped).toEqual([{ ref: '$undefined', reason: "a text field can't take this value" }]);
  });

  test('the state lists every field by its own name', async () => {
    const { kernel, form } = await openForm(texts);
    const { byName } = slice(kernel, 'form', '/mirror/fields').value;
    form.list().forEach(({ name }: { name: string }, position: number) => {
      if (name !== '__proto__') expect([name, byName[name]]).toEqual([name, position]);
    });
  });
});

test('custom metadata: the snapshot, the answer and the changed keys', async () => {
  const kernel = await boot();
  await kernel.documents.open(
    { kind: 'bytes', id: 'info', bytes: BARE_PAGE_FIXTURE_PDF.slice() },
    { scope: ['*'] },
  );
  const metadata = kernel.capability(MetadataToken, 'info') as any;
  await metadata.ensureLoaded();
  const changes: string[][] = [];
  metadata.custom.onUpdated((event: { changedKeys: string[] }) => changes.push(event.changedKeys));
  const values = mapOf(NAMES, (name) => `js:0 ${name}`);
  expect((await metadata.custom.update(values)).custom).toEqual(values);
  expect(metadata.custom.getSnapshot()).toEqual(values);
  expect(slice(kernel, 'metadata', '/mirror/customMetadata').value).toEqual(values);
  await metadata.custom.update({ $ref: 'new', $$ref: null });
  expect(metadata.custom.getSnapshot().$ref).toBe('new');
  expect(Object.hasOwn(metadata.custom.getSnapshot(), '$$ref')).toBe(false);
  expect(changes.map((keys) => [...keys].sort())).toEqual([[...NAMES].sort(), ['$$ref', '$ref']]);
});

test('settings: the changed keys', async () => {
  const { kernel, form } = await openForm(boxes);
  const changes: string[][] = [];
  const keep = ({ changedKeys }: { changedKeys: string[] }) => changes.push(changedKeys);
  (kernel as any).onSettingsChanged(keep);
  (kernel as any).updateSettings({ $ref: 1, $$ref: 2 });
  form.onSettingsChanged!(keep);
  form.updateSettings!({ $ref: 1, $$ref: 2 });
  expect(changes).toEqual([
    ['$ref', '$$ref'],
    ['$ref', '$$ref'],
  ]);
});

test('document ids: the kernel state', async () => {
  const kernel = await boot();
  for (const id of NAMES) {
    await kernel.documents.open(
      { kind: 'bytes', id, bytes: BARE_PAGE_FIXTURE_PDF.slice() },
      { scope: ['*'] },
    );
  }
  const { documents } = (kernel as any).getState().core;
  expect(Object.keys(documents)).toEqual(NAMES);
  for (const id of NAMES) expect(documents[id].id).toBe(id);
}, 60_000);

test('surface ids: the snapshot, the state, and back', async () => {
  const kernel = await boot();
  await kernel.documents.open(
    { kind: 'bytes', id: 'shell', bytes: BARE_PAGE_FIXTURE_PDF.slice() },
    { scope: ['*'] },
  );
  const shell = kernel.capability(ShellToken) as unknown as Capability;
  const props = { $ref: 1, $$host: 2, $undefined: true };
  for (const id of NAMES) shell.open(id, { props });
  const snapshot = shell.getSnapshot();
  expect(Object.keys(snapshot.surfaces)).toEqual(NAMES);
  for (const id of NAMES) expect(snapshot.surfaces[id]).toMatchObject({ open: true, props });
  expect(Object.keys(slice(kernel, 'shell').surfaces)).toEqual(NAMES);
  shell.closeAll();
  shell.applySnapshot(snapshot);
  expect(shell.listOpenSurfaces().map(({ id }: Members) => id)).toEqual(NAMES);
  for (const id of NAMES) expect(shell.getSurface(id)).toMatchObject({ id, open: true, props });
  expect(shell.getSnapshot()).toEqual(snapshot);
});

test('stamp library ids, and documents a stamp is armed in: the state', async () => {
  const kernel = await boot();
  const stamps = kernel.capability(StampToken) as unknown as Capability;
  for (const id of ['$kernel', '$$kernel', '$signal']) {
    await stamps.createLibrary(id, { id });
  }
  await kernel.documents.open(
    { kind: 'bytes', id: '$$ref', bytes: BARE_PAGE_FIXTURE_PDF.slice() },
    { scope: ['*'] },
  );
  const { asset } = await stamps.createAsset({
    libraryId: '$kernel',
    name: 'bands',
    source: BANDS_PNG.slice(),
  });
  await stamps.armAsset(asset.id, { documentId: '$$ref' });
  const { libraries, armed, assets } = slice(kernel, 'stamp');
  expect(Object.keys(libraries)).toEqual(['$kernel', '$$kernel', '$signal']);
  for (const id of Object.keys(libraries)) expect(libraries[id].id).toBe(id);
  expect(armed).toEqual({ $$ref: asset.id });
  expect(assets[asset.id].id).toBe(asset.id);
});

test("tool ids: the annotation state's defaults", async () => {
  const kernel = await boot();
  await kernel.documents.open(
    { kind: 'bytes', id: 'tools', bytes: BARE_PAGE_FIXTURE_PDF.slice() },
    { scope: ['*'] },
  );
  const { defaults } = slice(kernel, 'annotation').session;
  for (const id of NAMES) expect([id, defaults[id]]).toEqual([id, { strokeWidth: 7 }]);
});

test('reviewers: each status by its own name', async () => {
  const reviewers = ['$kernel', '$signal', '$ref', '$$ref', 'plain'];
  let bytes: Uint8Array = BARE_PAGE_FIXTURE_PDF;
  let root: unknown;
  for (const userId of ['author', ...reviewers]) {
    const session = await engine.open(
      { kind: 'bytes', id: `review ${userId}`, bytes: bytes.slice() },
      { scope: ['*'], identity: { userId } } as never,
    );
    const page = (await session.pages.list()).pages[0]!.ref;
    const { annotation } = await session.page(page).annotations.create({
      subtype: 'text',
      rect: { x: 40, y: 40, width: 20, height: 20 },
      ...(root
        ? { state: 'accepted', stateModel: 'review', reply: { to: root } }
        : { contents: 'look' }),
    } as never);
    root ??= annotation.ref;
    bytes = await session.download();
    await session.close();
  }

  const kernel = await boot();
  await kernel.documents.open(
    { kind: 'bytes', id: 'threads', bytes: bytes.slice() },
    { scope: ['*'] },
  );
  const annotation = kernel.capability(AnnotationToken, 'threads') as any;
  await annotation.refresh();
  const [thread] = annotation.comments.listThreads();
  for (const { review } of [thread, annotation.comments.getThread(thread.root.ref)]) {
    expect(Object.keys(review.byReviewer).sort()).toEqual([...reviewers].sort());
    for (const name of reviewers) expect(review.byReviewer[name]).toMatchObject({ by: name });
  }
});
