/**
 * A call given a signal that has already aborted ends as upstream's, and changes what upstream's
 * changes: every member whose contract takes `OperationOptions`, on both kernels over one engine.
 * The kernel's own `documents` too, whose calls, all but `unlock`, also end as upstream's when the
 * signal aborts while they run.
 * The expected answer is always the one upstream's kernel gave.
 */
import { readFileSync, readdirSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import ts from 'typescript';
import { afterAll, beforeAll, describe, expect, test } from 'vitest';
import type { Kernel, PageRef } from '@embedpdf/core';
import { createLocalEngine } from '@embedpdf/engine';
import { BANDS_PDF, BANDS_PNG } from '@embedpdf/engine-core/conformance';
import { ActionsToken } from '@embedpdf/plugin-actions';
import { AnnotationToken } from '@embedpdf/plugin-annotation/contract/host';
import { AttachmentToken } from '@embedpdf/plugin-attachment';
import { CommandsToken } from '@embedpdf/plugin-commands';
import { FormToken } from '@embedpdf/plugin-form/contract/host';
import { I18nToken } from '@embedpdf/plugin-i18n';
import { LinkToken } from '@embedpdf/plugin-link';
import { MeasurementToken } from '@embedpdf/plugin-measurement';
import { MetadataToken } from '@embedpdf/plugin-metadata';
import { OutlineToken } from '@embedpdf/plugin-outline';
import { PageEditToken } from '@embedpdf/plugin-page-edit';
import { RedactionToken } from '@embedpdf/plugin-redaction';
import { RenderToken } from '@embedpdf/plugin-render/contract/host';
import { SearchToken } from '@embedpdf/plugin-search';
import { SelectionToken } from '@embedpdf/plugin-selection';
import { SignatureToken } from '@embedpdf/plugin-signature';
import { StampToken } from '@embedpdf/plugin-stamp';

import { kernelCounts } from '../src';
import {
  bootKernel,
  ended,
  type Ended,
  type KernelOptions,
  type PluginName,
  type Which,
} from './support/both-kernels';

const here = dirname(fileURLToPath(import.meta.url));
const TEXT_PDF = resolve(here, '../../engine/main/test/fixtures/hello_world.pdf');
const LOCKED_PDF = resolve(here, '../../engine/main/test/fixtures/encrypted.pdf');
const PLUGINS = resolve(here, '../../plugin');
const CORE_TYPES = resolve(here, '../../core/main/src/types.ts');

const TOKENS = {
  actions: ActionsToken,
  annotation: AnnotationToken,
  attachment: AttachmentToken,
  commands: CommandsToken,
  form: FormToken,
  i18n: I18nToken,
  link: LinkToken,
  measurement: MeasurementToken,
  metadata: MetadataToken,
  outline: OutlineToken,
  'page-edit': PageEditToken,
  redaction: RedactionToken,
  render: RenderToken,
  search: SearchToken,
  selection: SelectionToken,
  signature: SignatureToken,
  stamp: StampToken,
};
/** The plugins whose capability is the workspace's. */
const WORKSPACE = ['commands', 'i18n', 'stamp'];
const MORE: readonly PluginName[] = [
  'actions',
  'attachment',
  'commands',
  'i18n',
  'link',
  'measurement',
  'outline',
  'page-edit',
  'redaction',
  'render',
  'search',
  'selection',
  'stage',
  'stamp',
];

/** A capability as either kernel hands it over: upstream's contract, loosely typed here. */
type Capability = Record<string, any>;
/** The document's capabilities, by plugin. */
type Use = (plugin: string) => Capability;
interface Call {
  plugin: string;
  member: string;
  args: (signal: AbortSignal) => unknown[];
  /** What the call needs of the session: a selection, a drawing begun, a prepared signature. */
  before?: (use: Use) => unknown;
}

type Ref = Record<string, unknown>;
/** What the document holds, by name. */
let at: {
  page: PageRef;
  page2: PageRef;
  widget: Ref;
  square: Ref;
  circle: Ref;
  attached: Ref;
  note: Ref;
  text: Ref;
  mark: Ref;
  item: Ref;
  file: Record<string, unknown>;
  annotations: unknown;
  form: unknown;
};
const FIELD = { kind: 'fqn', name: 'name' };
const SIGNATURE = { kind: 'fqn', name: 'signature' };
const BOX = { x: 150, y: 20, width: 30, height: 20 };
const TARGET = { kind: 'uri', uri: 'https://example.com/b' };
const LINE = [
  { x: 10, y: 10 },
  { x: 60, y: 10 },
];
const TREE = { root: null, incomplete: false, warnings: [] };
const CONTEXT = { origin: 'user', source: { kind: 'api' }, event: { type: 'activate' } };
const HELLO = { text: 'Hello' };
const MEASURE = {
  subtype: 'rectilinear',
  ratio: '1 in = 1 ft',
  x: [{ unit: 'ft', conversion: 1 / 72 }],
  distance: [{ unit: 'ft', conversion: 1 }],
  area: [{ unit: 'sq ft', conversion: 1 }],
};
/** The asset each run finds in the library `library`. */
const ASSET = 'library:asset';
const stamp = () => ({ source: BANDS_PNG.slice() });

const select = (name: 'square' | 'text') => (use: Use) =>
  use('annotation').selection.select([at[name]]);
const selectTwo = (use: Use) => use('annotation').selection.select([at.square, at.circle]);
const selectText = async (use: Use) => {
  await use('selection').ensureLoaded(at.page);
  use('selection').selectPage(0);
};
const prepare = (use: Use) => use('signature').prepareSignature({ field: SIGNATURE });

const CALLS: Call[] = [
  ...rows('actions', {
    execute: (signal) => [TREE, CONTEXT, { signal }],
    executeNamed: (signal) => ['NextPage', undefined, { signal }],
    readActionTree: (signal) => [{ kind: 'page', page: at.page }, { signal }],
    dispatch: (signal) => [{ type: 'page', event: 'open', page: at.page }, { signal }],
    runDocumentVerb: (signal) => ['save', () => 'saved', { signal }],
    prepareClose: (signal) => [{ signal }],
  }),
  ...rows('annotation', {
    refresh: (signal) => [{ signal }],
    create: (signal) => [at.page, { subtype: 'square', box: BOX }, undefined, { signal }],
    createFromSelection: [(signal) => ['highlight', { signal }], selectText],
    update: (signal) => [at.square, { strokeWidth: 5 }, undefined, { signal }],
    delete: (signal) => [at.square, { signal }],
    reorder: (signal) => [[at.square], 'end', { signal }],
    export: (signal) => [{ annotations: [at.square] }, { signal }],
    import: (signal) => [at.annotations, { signal }],
    downloadResource: (signal) => [at.attached, 'file', { signal }],
    'selection.update': [(signal) => [{ strokeWidth: 5 }, { signal }], select('square')],
    'selection.updateLink': [(signal) => [TARGET, { signal }], select('square')],
    'selection.delete': [(signal) => [{ signal }], select('square')],
    'selection.rotateBy': [(signal) => [90, { signal }], select('text')],
    'selection.resetRotation': [(signal) => [{ signal }], select('text')],
    'selection.group': [(signal) => [{ signal }], selectTwo],
    'selection.ungroup': [
      (signal) => [{ signal }],
      async (use) => {
        selectTwo(use);
        await use('annotation').selection.group();
      },
    ],
    'selection.duplicate': [(signal) => [{ signal }], select('square')],
    'draft.finish': [
      (signal) => [{ signal }],
      (use) => {
        for (const point of [...LINE, { x: 60, y: 60 }]) {
          use('annotation').createPointer('polyline', 'down', at.page, point);
        }
      },
    ],
    'text.end': [
      (signal) => [{ signal }],
      (use) => {
        use('annotation').text.begin(at.text);
        use('annotation').draftContents(at.text, 'changed');
      },
    ],
    'text.toggleFormat': [(signal) => ['bold', { signal }], select('text')],
    'stamps.arm': (signal) => [stamp(), { signal }],
    'stamps.place': (signal) => [stamp(), { page: at.page, center: { x: 50, y: 50 } }, { signal }],
    'links.set': (signal) => [at.square, TARGET, { signal }],
    'links.clear': [
      (signal) => [at.square, { signal }],
      (use) => use('annotation').links.set(at.square, TARGET),
    ],
    'comments.reply': (signal) => [at.note, 'reply', { signal }],
    'comments.setText': (signal) => [at.note, 'changed', { signal }],
    'comments.setStatus': (signal) => [at.note, 'accepted', { signal }],
    'comments.setMarked': (signal) => [at.note, true, { signal }],
    'comments.delete': (signal) => [at.note, { signal }],
    'comments.deleteThread': (signal) => [at.note, { signal }],
  }),
  ...rows('attachment', {
    ensureLoaded: (signal) => [{ signal }],
    refresh: (signal) => [{ signal }],
    create: (signal) => [[{ data: new Uint8Array([1]), name: 'b.txt' }], { signal }],
    delete: (signal) => [at.file, { signal }],
    download: (signal) => [at.file, { signal }],
  }),
  ...rows('commands', { execute: (signal) => ['nothing', { signal }] }),
  ...rows('form', {
    validateValues: (signal) => [{ signal }],
    setValue: (signal) => [FIELD, { kind: 'text', value: 'new' }, { signal }],
    setButtonImage: (signal) => [{ kind: 'fqn', name: 'button' }, stamp(), { signal }],
    setValues: (signal) => [[{ ref: FIELD, value: { kind: 'text', value: 'new' } }], { signal }],
    importValues: (signal) => [{ name: 'new' }, { signal }],
    prefill: (signal) => [{ signal }],
    reset: (signal) => [undefined, { signal }],
    activateWidget: (signal) => [at.widget, { signal }],
    export: (signal) => [undefined, { signal }],
    import: (signal) => [at.form, { signal }],
    refresh: (signal) => [{ signal }],
    create: (signal) => [
      { kind: 'text', name: 'second', widgets: [{ page: at.page, rect: BOX }] },
      { signal },
    ],
    addWidget: (signal) => [FIELD, { page: at.page, rect: BOX }, { signal }],
    duplicate: (signal) => [[FIELD], { signal }],
    duplicateWidgets: (signal) => [[at.widget], { signal }],
    repeat: (signal) => [FIELD, { pages: 'all', signal }],
    moveToGroup: (signal) => [[FIELD], 'sales', { signal }],
    assign: (signal) => [[FIELD], { kind: 'anyone' }, { signal }],
    update: (signal) => [FIELD, { required: true }, { signal }],
    delete: (signal) => [FIELD, { signal }],
    removeWidget: (signal) => [FIELD, at.widget, { signal }],
    updateWidget: (signal) => [at.widget, { rect: BOX }, { signal }],
    deleteWidget: (signal) => [at.widget, { signal }],
    reorderCalculations: (signal) => [[FIELD], 'start', { signal }],
    repair: (signal) => [{ signal }],
    setSigningDate: (signal) => [{ signal }],
    validateConfirmed: (signal) => [{ signal }],
  }),
  ...rows('i18n', { setLocale: (signal) => ['nl', { signal }] }),
  ...rows('link', {
    readAllLinks: (signal) => [{ signal }],
    ensureLoaded: (signal) => [at.page, { signal }],
  }),
  ...rows('measurement', {
    ensureLoaded: (signal) => [at.page, { signal }],
    setScale: (signal) => [at.page, MEASURE, { signal }],
    calibrate: (signal) => [
      { page: at.page, from: LINE[0], to: LINE[1], distance: { value: 1, unit: 'm' } },
      { signal },
    ],
    setUnit: (signal) => [at.page, 'cm', { signal }],
    setAreaUnit: (signal) => [at.page, 'm²', { signal }],
    setPrecision: (signal) => [at.page, 1, { signal }],
    setPreset: (signal) => [at.page, 'imperial-quarter', { signal }],
    clearScale: (signal) => [at.page, { signal }],
    createMeasurement: (signal) => [{ kind: 'distance', page: at.page, points: LINE }, { signal }],
  }),
  ...rows('metadata', {
    ensureLoaded: (signal) => [{ signal }],
    update: (signal) => [{ title: 'new' }, { signal }],
    refresh: (signal) => [{ signal }],
    'custom.update': (signal) => [{ key: 'new' }, { signal }],
    'custom.refresh': (signal) => [{ signal }],
  }),
  ...rows('outline', {
    ensureLoaded: (signal) => [{ signal }],
    refresh: (signal) => [{ signal }],
    create: (signal) => [{ title: 'Second' }, { signal }],
    update: (signal) => [at.item, { title: 'changed' }, { signal }],
    move: (signal) => [[at.item], null, 'end', { signal }],
    delete: (signal) => [[at.item], { signal }],
  }),
  ...rows('page-edit', {
    rotateBy: (signal) => [[at.page], 90, { signal }],
    setRotation: (signal) => [[at.page], 180, { signal }],
    reorder: (signal) => [[at.page], 'end', { signal }],
    delete: (signal) => [[at.page2], { signal }],
    insertBlank: (signal) => [{ signal }],
    insertFromBytes: (signal) => [BANDS_PDF.slice(), { signal }],
    insertFromDocument: (signal) => [DOCUMENT, [at.page], { signal }],
    duplicate: (signal) => [[at.page], { signal }],
    extract: (signal) => [[at.page], { signal }],
  }),
  ...rows('redaction', {
    markSelection: [(signal) => [{ signal }], selectText],
    markArea: (signal) => [at.page, BOX, { signal }],
    markPage: (signal) => [at.page, { signal }],
    markMatches: (signal) => [HELLO, { signal }],
    unmark: (signal) => [[at.mark], { signal }],
    clearPending: (signal) => [{ signal }],
    updateLabel: (signal) => [at.mark, { overlayText: 'x' }, { signal }],
    apply: (signal) => [[at.mark], { signal }],
    applyAll: (signal) => [{ signal }],
    applyPages: (signal) => [[at.page], { signal }],
  }),
  ...rows('render', {
    renderPage: (signal) => [at.page, { width: 20, signal }],
    renderThumbnail: (signal) => [at.page, { signal }],
    renderPages: (signal) => [[at.page], { width: 20, signal }],
    // Upstream passes the reason on as it is, so one that is no error ends as `operation-failed`.
    renderSource: () => [at.page, { scale: 1, signal: AbortSignal.abort() }],
    renderAppearances: (signal) => [
      at.page,
      { family: 'annotations', scale: 1, items: [{ ref: at.square, version: 0 }], signal },
    ],
  }),
  ...rows('search', {
    search: (signal) => [HELLO, { signal }],
    refresh: [(signal) => [{ signal }], (use) => use('search').search(HELLO)],
    findAll: (signal) => [HELLO, { signal }],
  }),
  ...rows('selection', {
    readText: [(signal) => [{ signal }], selectText],
    readTextInRange: (signal) => [
      { start: { page: at.page, index: 0 }, end: { page: at.page, index: 3 } },
      { signal },
    ],
  }),
  ...rows('signature', {
    sign: (signal) => [{ field: SIGNATURE, signingKey: KEY }, { signal }],
    prepareSignature: (signal) => [{ field: SIGNATURE }, { signal }],
    completeSignature: [(signal) => ['1', new Uint8Array([1]), { signal }], prepare],
    cancelPending: [(signal) => [{ signal }], prepare],
    finish: (signal) => [{ signingKey: KEY, signal }],
    fillField: (signal) => [SIGNATURE, stamp(), { signal }],
    clearField: (signal) => [SIGNATURE, { signal }],
    placeMark: (signal) => [stamp(), { field: SIGNATURE }, { signal }],
    refresh: (signal) => [{ signal }],
    validate: (signal) => [{ signal }],
    validateField: (signal) => [SIGNATURE, { signal }],
    addValidationInfo: (signal) => [undefined, { signal }],
    analyzeChanges: (signal) => [{ since: { revisionIndex: 0 } }, { signal }],
    readRevision: (signal) => [{ revisionIndex: 0 }, { signal }],
  }),
  ...rows('stamp', {
    renderAssetPreview: (signal) => [ASSET, { width: 20, signal }],
    createLibrary: (signal) => ['Second', { signal }],
    updateLibrary: (signal) => ['library', { name: 'changed' }, { signal }],
    deleteLibrary: (signal) => ['library', { signal }],
    importLibrary: (signal) => [BANDS_PDF.slice(), { signal }],
    exportLibrary: (signal) => ['library', { signal }],
    createAsset: (signal) => [{ libraryId: 'library', ...stamp() }, { signal }],
    createAssetFromAnnotations: (signal) => [
      at.page,
      [at.square],
      { libraryId: 'library' },
      { documentId: DOCUMENT, signal },
    ],
    updateAsset: (signal) => [ASSET, { label: 'changed' }, { signal }],
    deleteAsset: (signal) => [ASSET, { signal }],
    moveAsset: (signal) => [ASSET, { libraryId: 'other' }, { signal }],
    duplicateAsset: (signal) => [ASSET, { signal }],
    armAsset: (signal) => [ASSET, { documentId: DOCUMENT, signal }],
    placeAsset: (signal) => [
      ASSET,
      { page: at.page, center: { x: 50, y: 50 } },
      { documentId: DOCUMENT, signal },
    ],
    placeAssetOnPages: (signal) => [
      ASSET,
      'all',
      { center: { x: 50, y: 50 } },
      { documentId: DOCUMENT, signal },
    ],
  }),
];

/** A plugin's calls, by member: the arguments, or those and what comes before the call. */
function rows(
  plugin: string,
  calls: Record<string, Call['args'] | [Call['args'], Call['before']]>,
): Call[] {
  return Object.entries(calls).map(([member, call]) => {
    const [args, before] = typeof call === 'function' ? [call] : call;
    return { plugin, member, args, before };
  });
}

/** A member no row calls, with why. */
const SKIPPED: Record<string, string> = {
  'annotation.duplicate':
    'the Rust capability does not offer it: its list of members leaves it out',
  'fonts.resolve':
    'no Rust plugin serves fonts: `fontsPlugin()` is a stand-in without a capability',
  'fonts.readProgram': 'as fonts.resolve',
};

const DOCUMENT = 'aborted';
const KEY = {
  kind: 'cms',
  sign: () => Promise.reject(new Error('an aborted call asks for no signature')),
};

let engine: Awaited<ReturnType<typeof createLocalEngine>>;
let bytes: Uint8Array;
const kernels = {} as Record<Which, Kernel>;

beforeAll(async () => {
  engine = await createLocalEngine({ runtime: { prefer: 'wasm' } });
  await author();
  for (const which of ['ts', 'rust'] as const) {
    kernels[which] = await bootKernel(which, engine, MORE);
  }
}, 120_000);
afterAll(async () => {
  for (const kernel of Object.values(kernels)) await kernel.destroy();
  await engine.destroy();
});

/** Two pages with some of everything a call can change. */
async function author(): Promise<void> {
  const doc = (await engine.open(
    { kind: 'bytes', id: 'author', bytes: new Uint8Array(readFileSync(TEXT_PDF)) },
    { scope: ['*'] },
  )) as any;
  await doc.pages.insertBlank({ size: { width: 200, height: 200 }, count: 1 });
  const [page, page2] = (await doc.pages.list()).pages.map((entry: { ref: PageRef }) => entry.ref);
  const create = async (draft: object, resources?: object) =>
    (await doc.page(page).annotations.create(draft, { resources })).annotation.ref;
  const rect = (x: number, y: number) => ({ x, y, width: 24, height: 16 });
  const square = await create({ subtype: 'square', box: rect(10, 60) });
  const circle = await create({ subtype: 'circle', box: rect(40, 60) });
  await create({
    subtype: 'link',
    rect: rect(70, 60),
    target: { kind: 'uri', uri: 'https://example.com/a' },
  });
  const attached = await create(
    { subtype: 'file-attachment', rect: rect(10, 120), file: { name: 'c.txt' } },
    { file: new Uint8Array([1, 2, 3]) },
  );
  const note = await create({ subtype: 'text', rect: rect(100, 60), contents: 'note' });
  const text = await create({
    subtype: 'free-text',
    box: rect(130, 60),
    intent: 'free-text',
    fontFamily: 'helvetica',
    fontSize: 12,
    textAlign: 'left',
    contents: 'text',
  });
  const corner = (x: number, y: number) => ({ x, y });
  const mark = await create({
    subtype: 'redact',
    rect: rect(160, 60),
    quadPoints: [
      {
        upperLeft: corner(160, 76),
        upperRight: corner(184, 76),
        lowerLeft: corner(160, 60),
        lowerRight: corner(184, 60),
      },
    ],
  });
  const field = async (kind: string, name: string, x: number, more?: object) =>
    (await doc.forms.create({ kind, name, widgets: [{ page, rect: rect(x, 90) }], ...more })).field;
  const named = await field('text', 'name', 10, {
    actions: { calculate: { type: 'javascript', script: 'event.rc = true;' } },
  });
  await doc.forms.setValue(named.ref, { kind: 'text', value: 'old' });
  await field('pushbutton', 'button', 40, { takesImage: true });
  await field('signature', 'signature', 70);
  await doc.metadata.update({ title: 'old' });
  await doc.metadata.custom.update({ key: 'old' });
  const { item } = await doc.outline.create({ title: 'First' });
  await doc.attachments.create({ data: new Uint8Array([1, 2, 3]), name: 'a.txt' });
  bytes = await doc.download();
  await doc.close();
  const widget = named.widgets[0].ref ?? named.widgets[0];
  at = { page, page2, widget, square, circle, attached, note, text, mark, item: item.ref } as never;

  // What the rows hand back to the plugins, as upstream's kernel gives it.
  const kernel = await bootKernel('ts', engine, MORE);
  await open(kernel);
  const read = use(kernel);
  await read('attachment').ensureLoaded();
  at.file = read('attachment').list()[0];
  at.annotations = await read('annotation').export({ annotations: [square] });
  at.form = await read('form').export();
  await kernel.destroy();
}

const open = (kernel: Kernel, scope: string[] = ['*']) =>
  kernel.documents.open({ kind: 'bytes', id: DOCUMENT, bytes: bytes.slice() }, { scope } as never);
const use =
  (kernel: Kernel): Use =>
  (plugin) =>
    kernel.capability(
      TOKENS[plugin as keyof typeof TOKENS] as never,
      (WORKSPACE.includes(plugin) ? undefined : DOCUMENT) as never,
    ) as Capability;

/** `plugin.member(...args)`, a facet's member by its path. */
function call(kernel: Kernel, { plugin, member, args }: Call, signal: AbortSignal): unknown {
  const path = member.split('.');
  const name = path.pop()!;
  const on = path.reduce((capability, facet) => capability[facet], use(kernel)(plugin));
  return on[name](...args(signal));
}

const UUID = /[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}/gi;
const TIME = /^\d{4}-\d\d-\d\dT\d\d:\d\d/;
/** A read with what differs from run to run made alike: each generated id is numbered by where it
 *  first appears, so what refers to it still does, and a time says only that there is one. */
function comparable(read: unknown): unknown {
  const ids = new Map<string, string>();
  const idOf = (id: string) => {
    if (!ids.has(id)) ids.set(id, `id ${ids.size + 1}`);
    return ids.get(id)!;
  };
  return JSON.parse(
    JSON.stringify(read, (_key, value: unknown) => {
      if (typeof value !== 'string') return value;
      return TIME.test(value) ? 'a time' : value.replace(UUID, idOf);
    }),
  );
}

/** What the document a kernel has open holds, read from the file it downloads. */
async function downloadOf(kernel: Kernel) {
  const file = await kernel.documents.download(DOCUMENT);
  const doc = (await engine.open(
    { kind: 'bytes', id: 'downloaded', bytes: file as Uint8Array },
    { scope: ['*'] },
  )) as any;
  try {
    return {
      pages: comparable(await doc.pages.list()),
      form: comparable(await doc.forms.list()),
      annotations: comparable(await doc.annotations.list()),
      metadata: comparable(await doc.metadata.get()),
      custom: comparable(await doc.metadata.custom.get()),
      outline: comparable(await doc.outline.get()),
      attachments: comparable(await doc.attachments.list()),
    };
  } finally {
    await doc.close();
  }
}
/** What the workspace holds that a call can change. */
const workspaceOf = (kernel: Kernel) => ({
  libraries: use(kernel)('stamp').listLibraries(),
  assets: use(kernel)('stamp').listAssets(),
  locale: use(kernel)('i18n').getLocale(),
});
const stateOf = async (kernel: Kernel) => ({
  ...(await downloadOf(kernel)),
  ...workspaceOf(kernel),
});

/** The workspace as each run starts, and the document's form and annotations read. */
async function settle(use: Use): Promise<void> {
  const stamps = use('stamp');
  for (const { id } of stamps.listLibraries()) await stamps.deleteLibrary(id);
  await stamps.createLibrary('Library', { id: 'library' });
  await stamps.createLibrary('Other', { id: 'other' });
  await stamps.createAsset({ libraryId: 'library', name: 'asset', ...stamp() });
  await use('i18n').setLocale('en');
  await use('form').refresh();
  await use('annotation').refresh();
}

type State = Awaited<ReturnType<typeof stateOf>>;
/** What a call changed, by name: `{}` for one that did nothing. */
const changesOf = (before: State, after: State) =>
  Object.fromEntries(
    (Object.keys(after) as (keyof State)[])
      .filter((key) => JSON.stringify(after[key]) !== JSON.stringify(before[key]))
      .map((key) => [key, after[key]]),
  );

/** How a call ended, with the status an action answers instead of rejecting. */
const outcome = ({ ok, code, sync, value }: Ended) => ({
  ok,
  code,
  sync,
  status: (value as { status?: unknown } | null | undefined)?.status,
});

test.each(CALLS.map((row) => [row.plugin, row.member, row] as const))(
  '%s.%s with a signal that has already aborted ends as upstream',
  async (_plugin, _member, row) => {
    const run = async (which: Which) => {
      const kernel = kernels[which];
      await open(kernel);
      try {
        await settle(use(kernel));
        await row.before?.(use(kernel));
        const before = await stateOf(kernel);
        const answer = await ended(() => call(kernel, row, AbortSignal.abort('why')));
        return { answer, changes: changesOf(before, await stateOf(kernel)) };
      } finally {
        await kernel.documents.close(DOCUMENT);
      }
    };
    const upstream = await run('ts');
    const { answer, changes } = await run('rust');
    expect(outcome(answer)).toEqual(outcome(upstream.answer));
    // Mostly nothing. Upstream rejects some calls (`annotation.create`) and still makes their change.
    expect(changes).toEqual(upstream.changes);
  },
);

type Documents = Kernel['documents'];
interface DocumentsCall {
  call: (documents: Documents, signal: AbortSignal) => unknown;
  /** The tabs the call finds. Without it there are none. */
  before?: (kernel: Kernel) => unknown;
  /** Why the Rust kernel doesn't hear a signal that aborts while the call runs. */
  deaf?: string;
}
const source = () => ({ kind: 'bytes', id: DOCUMENT, bytes: bytes.slice() }) as const;
const PASSWORD = '1234';
const openLocked = (kernel: Kernel) =>
  kernel.documents.open(
    { kind: 'bytes', id: DOCUMENT, bytes: new Uint8Array(readFileSync(LOCKED_PDF)) },
    { scope: ['*'] } as never,
  );
/** A tab whose open failed, and whose source works the next time. */
const openFailed = async (kernel: Kernel) => {
  let works = false;
  const answer = await ended(() =>
    kernel.documents.open(
      () => {
        if (!works) throw new Error('not yet');
        return source();
      },
      { scope: ['*'] } as never,
    ),
  );
  expect(answer.ok).toBe(false);
  works = true;
};
/** A document with a change no download has saved. */
const openChanged = (kind: 'bytes' | 'layerBytes') => async (kernel: Kernel) => {
  const input = kind === 'bytes' ? source() : { kind, id: DOCUMENT, baseBytes: bytes.slice() };
  await kernel.documents.open(input, { scope: ['*'] } as never);
  await use(kernel)('metadata').update({ title: 'new' });
  expect(kernel.documents.get(DOCUMENT)).toMatchObject({ hasUnsavedChanges: true });
};

/** A host that saves a file and prints, each at the next turn. */
const later = () => new Promise<void>((done) => setTimeout(done, 0));
const HOST: KernelOptions = {
  platform: { addressOf: () => null, openUri: () => {}, saveFile: later },
  printer: { stage: () => later().then(() => ({ print: later, destroy: () => {} })) },
};
const openPlain = (kernel: Kernel) => kernel.documents.open(source(), { scope: ['*'] } as never);

const DOCUMENTS_CALLS: Record<string, DocumentsCall> = {
  open: {
    call: (documents, signal) => documents.open(source(), { scope: ['*'], signal } as never),
  },
  retry: {
    call: (documents, signal) => documents.retry(documents.getOrder()[0]!, { signal }),
    before: openFailed,
  },
  unlock: {
    call: (documents, signal) => documents.unlock(DOCUMENT, { password: PASSWORD, signal }),
    before: openLocked,
    deaf:
      'its harness passes on only a signal that had already aborted: with one on every call, ' +
      "the replayed vectors' turns and errors differ",
  },
  download: {
    call: (documents, signal) => documents.download(DOCUMENT, { signal }),
    before: openChanged('bytes'),
  },
  save: {
    call: (documents, signal) => documents.save(DOCUMENT, { signal }),
    before: openChanged('bytes'),
  },
  preparePrint: {
    call: (documents, signal) => documents.preparePrint(DOCUMENT, { signal }),
    before: openPlain,
  },
  print: {
    call: (documents, signal) => documents.print(DOCUMENT, { signal }),
    before: openPlain,
  },
  downloadLayer: {
    call: (documents, signal) => documents.downloadLayer(DOCUMENT, { signal }),
    before: openChanged('layerBytes'),
  },
};
/** Run on a kernel of its own: an aborted `retry` leaves a tab that no close removes. */
async function withKernel<T>(which: Which, run: (kernel: Kernel) => Promise<T>): Promise<T> {
  const kernel = await bootKernel(which, engine, [], HOST);
  try {
    return await run(kernel);
  } finally {
    await kernel.destroy();
  }
}

describe.each(Object.entries(DOCUMENTS_CALLS))(
  'documents.%s',
  (_member, { call, before, deaf }) => {
    /** How the call ended, and the tabs it left. */
    const run = (which: Which, signal: AbortSignal, started?: () => void) =>
      withKernel(which, async (kernel) => {
        await before?.(kernel);
        const answer = ended(() => call(kernel.documents, signal));
        started?.();
        return { answer: outcome(await answer), tabs: comparable(kernel.documents.list()) };
      });

    test('without an abort succeeds', async () => {
      for (const which of ['ts', 'rust'] as const) {
        const { answer } = await run(which, new AbortController().signal);
        expect(answer).toMatchObject({ ok: true });
      }
    });

    test('with a signal that has already aborted ends as upstream', async () => {
      const upstream = await run('ts', AbortSignal.abort('why'));
      expect(upstream.answer).toMatchObject({ ok: false, code: 'operation-cancelled' });
      expect(await run('rust', AbortSignal.abort('why'))).toEqual(upstream);
    });

    test.skipIf(deaf)('with a signal that aborts while it runs ends as upstream', async () => {
      const abortStarted = (which: Which) => {
        const controller = new AbortController();
        return run(which, controller.signal, () => controller.abort('why'));
      };
      const upstream = await abortStarted('ts');
      expect(upstream.answer).toMatchObject({ ok: false, code: 'operation-cancelled' });
      expect(await abortStarted('rust')).toEqual(upstream);
    });
  },
);

describe.each(['ts', 'rust'] as const)('documents on the %s kernel', (which) => {
  test('an aborted open leaves no document', () =>
    withKernel(which, async ({ documents }) => {
      const options = (signal: AbortSignal) => ({ scope: ['*'], signal }) as never;
      const before = await ended(() => documents.open(source(), options(AbortSignal.abort())));
      expect(before.code).toBe('operation-cancelled');
      expect(documents.list()).toEqual([]);

      const controller = new AbortController();
      const during = ended(() => documents.open(source(), options(controller.signal)));
      expect(documents.list()).toMatchObject([{ id: DOCUMENT, status: 'loading' }]);
      controller.abort();
      expect((await during).code).toBe('operation-cancelled');
      expect(documents.list()).toEqual([]);
    }));

  test('a document whose unlock was aborted unlocks the next time', () =>
    withKernel(which, async (kernel) => {
      const { documents } = kernel;
      await openLocked(kernel);
      const signal = AbortSignal.abort();
      const answer = await ended(() => documents.unlock(DOCUMENT, { password: PASSWORD, signal }));
      expect(answer.code).toBe('operation-cancelled');
      expect(documents.get(DOCUMENT)).toMatchObject({ status: 'locked' });
      await documents.unlock(DOCUMENT, { password: PASSWORD });
      expect(documents.get(DOCUMENT)).toMatchObject({ status: 'ready' });
    }));

  // Its contract leaves `signal` out of an entry's options.
  test('openAll opens an entry whatever its signal says', () =>
    withKernel(which, async ({ documents }) => {
      const opened = new Promise<void>((done) => void documents.onOpened(() => done()));
      const entry = { source: source(), scope: ['*'], signal: AbortSignal.abort('why') };
      expect(documents.openAll([entry as never])).toEqual([DOCUMENT]);
      await opened;
      expect(documents.list()).toMatchObject([{ id: DOCUMENT, status: 'ready' }]);
    }));
});

test('an aborted open gives its bytes back', () =>
  withKernel('rust', async (kernel) => {
    const { documents } = kernel;
    const hosts = async () => {
      // The table lets go of what was released on the next macrotask.
      await new Promise((r) => setTimeout(r, 0));
      return kernelCounts(kernel).hosts;
    };
    const before = await hosts();
    const signal = AbortSignal.abort();
    expect(await ended(() => documents.open(source(), { signal }))).toMatchObject({ ok: false });
    expect(await hosts()).toBe(before);

    const controller = new AbortController();
    const during = ended(() => documents.open(source(), { signal: controller.signal }));
    expect(kernelCounts(kernel).hosts).toBe(before + 1);
    controller.abort();
    expect(await during).toMatchObject({ ok: false });
    expect(await hosts()).toBe(before);
  }));

describe('the inventory', () => {
  const listed = CALLS.map(({ plugin, member }) => `${plugin}.${member}`);

  test('every member whose contract takes OperationOptions has a row or a reason', () => {
    // A host contract may declare a member of the app's again, with more in its options
    // (`actions.dispatch`): one function serves both, so one row does.
    const members = new Set(signalledMembers());
    expect([...listed, ...Object.keys(SKIPPED)].sort()).toEqual([...members].sort());
  });

  test('so has every member of documents that takes a signal', () => {
    const interfaces = interfacesOf(CORE_TYPES);
    const takesSignal = signalTaker(interfaces, ['OperationOptions', 'OpenDocumentOptions']);
    const { members } = interfaces.find(({ name }) => name.text === 'DocumentsCapability')!;
    expect(Object.keys(DOCUMENTS_CALLS).sort()).toEqual(
      members
        .filter(takesSignal)
        .map((member) => member.name!.getText())
        .sort(),
    );
  });
});

/** Whether a member is a method that takes one of `options`, alone, in an intersection, or as an
 *  interface that extends it. */
function signalTaker(interfaces: ts.InterfaceDeclaration[], options: string[]) {
  const takes = new Set(options);
  const named = (node: ts.Node): boolean =>
    (ts.isIdentifier(node) && takes.has(node.text)) ||
    (ts.forEachChild(node, (child) => named(child) || undefined) ?? false);
  for (let size = 0; size !== takes.size; ) {
    size = takes.size;
    for (const { name, heritageClauses } of interfaces) {
      if (heritageClauses?.some(named)) takes.add(name.text);
    }
  }
  return (member: ts.TypeElement) => ts.isMethodSignature(member) && member.parameters.some(named);
}

/** `plugin.member` for each method of a plugin's contracts that takes `OperationOptions`. A
 *  facet's member by its path. */
function signalledMembers(): string[] {
  return readdirSync(PLUGINS).flatMap((plugin) => {
    const interfaces = ['contract.ts', 'host-contract.ts'].flatMap((file) =>
      interfacesOf(resolve(PLUGINS, plugin, 'src', file)),
    );
    const takesSignal = signalTaker(interfaces, ['OperationOptions']);
    /** The member that holds each facet, by the facet's interface. */
    const facets = new Map<string, string>();
    for (const member of interfaces.flatMap(({ members }) => [...members])) {
      if (ts.isPropertySignature(member) && member.type && ts.isTypeReferenceNode(member.type)) {
        facets.set(member.type.typeName.getText(), member.name.getText());
      }
    }
    return interfaces.flatMap(({ name, members }) =>
      members
        .filter(takesSignal)
        .map((member) =>
          [plugin, facets.get(name.text), member.name!.getText()].filter(Boolean).join('.'),
        ),
    );
  });
}

function interfacesOf(path: string): ts.InterfaceDeclaration[] {
  let text: string;
  try {
    text = readFileSync(path, 'utf8');
  } catch {
    return [];
  }
  const source = ts.createSourceFile(path, text, ts.ScriptTarget.Latest, true);
  return source.statements.filter(ts.isInterfaceDeclaration);
}

describe('around an aborted call', () => {
  // Members that check the right before they look at the document or the signal.
  test.each([
    ['form', 'create'],
    ['annotation', 'create'],
    ['redaction', 'markArea'],
  ])('a user without the right gets the same refusal: %s.%s', async (plugin, member) => {
    const refusalOf = async (which: Which) => {
      const kernel = kernels[which];
      await open(kernel, ['doc.open', 'doc.render']);
      try {
        return await ended(() => call(kernel, rowOf(plugin, member), AbortSignal.abort('why')));
      } finally {
        await kernel.documents.close(DOCUMENT);
      }
    };
    const upstream = await refusalOf('ts');
    expect(upstream.code).toBe('permission-denied');
    expect(outcome(await refusalOf('rust'))).toEqual(outcome(upstream));
  });

  test('a signal that aborts after the call started ends as before', async () => {
    const kernel = kernels.rust;
    await open(kernel);
    try {
      await use(kernel)('form').refresh();
      const controller = new AbortController();
      const answer = ended(() => call(kernel, rowOf('form', 'duplicate'), controller.signal));
      controller.abort('why');
      expect(await answer).toMatchObject({ ok: false, code: 'operation-cancelled' });
    } finally {
      await kernel.documents.close(DOCUMENT);
    }
  });
});

function rowOf(plugin: string, member: string): Call {
  return CALLS.find((row) => row.plugin === plugin && row.member === member)!;
}
