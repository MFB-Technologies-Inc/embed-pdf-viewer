/**
 * Every member upstream's kernel gives an app is there on the Rust kernel too: on the kernel, on
 * its documents and on each plugin's capability. One that isn't fails only at the call, and the
 * chrome catches that: `documents.canOpenFiles` was missing, so the viewer never offered Open.
 */
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { afterAll, beforeAll, expect, test } from 'vitest';
import type { Kernel } from '@embedpdf/core';
import { createLocalEngine } from '@embedpdf/engine';
import { ActionsToken } from '@embedpdf/plugin-actions';
import { AnnotationToken } from '@embedpdf/plugin-annotation/contract/host';
import { AttachmentToken } from '@embedpdf/plugin-attachment';
import { CommandsToken } from '@embedpdf/plugin-commands';
import { FormToken } from '@embedpdf/plugin-form/contract/host';
import { HistoryToken } from '@embedpdf/plugin-history';
import { I18nToken } from '@embedpdf/plugin-i18n';
import { InteractionToken } from '@embedpdf/plugin-interaction';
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
import { StageToken } from '@embedpdf/plugin-stage';
import { StampToken } from '@embedpdf/plugin-stamp';

import { bootKernel, type PluginName, type Which } from './support/both-kernels';

const here = dirname(fileURLToPath(import.meta.url));
const TEXT_PDF = resolve(here, '../../engine/main/test/fixtures/hello_world.pdf');

const TOKENS = {
  actions: ActionsToken,
  annotation: AnnotationToken,
  attachment: AttachmentToken,
  commands: CommandsToken,
  form: FormToken,
  history: HistoryToken,
  i18n: I18nToken,
  interaction: InteractionToken,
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
  stage: StageToken,
  stamp: StampToken,
};
const BASE = ['interaction', 'annotation', 'form', 'history', 'metadata', 'signature'];
const MORE = Object.keys(TOKENS).filter((name) => !BASE.includes(name)) as PluginName[];

const kernels = {} as Record<Which, Kernel>;

beforeAll(async () => {
  const bytes = new Uint8Array(readFileSync(TEXT_PDF));
  for (const which of ['ts', 'rust'] as const) {
    const engine = createLocalEngine({ runtime: { prefer: 'wasm' } });
    kernels[which] = await bootKernel(which, engine, MORE);
    await kernels[which].documents.open({ kind: 'bytes', id: 'text', bytes }, { scope: ['*'] });
  }
});
afterAll(async () => {
  await Promise.all(Object.values(kernels).map((kernel) => kernel.destroy()));
});

/** The members of upstream's object that ours lacks, or has as another type. */
function lacking(upstream: object, ours: object): string[] {
  const kind = (of: object, member: string) => typeof (of as Record<string, unknown>)[member];
  return Object.keys(upstream).filter(
    (member) =>
      kind(upstream, member) !== 'undefined' && kind(ours, member) !== kind(upstream, member),
  );
}

test('the kernel has upstream’s members', () => {
  expect(lacking(kernels.ts, kernels.rust)).toEqual([]);
});

/** A grant's visitor identity: only a cloud engine asks for one, and the Rust kernel has no
 *  grants yet (CU-I-D3). */
const NOT_PORTED = ['identify', 'declineIdentity'];

test('documents has upstream’s members', () => {
  expect(lacking(kernels.ts.documents, kernels.rust.documents)).toEqual(NOT_PORTED);
});

test.each(Object.entries(TOKENS))('%s has upstream’s members', (_, token) => {
  const of = (which: Which) => {
    const kernel = kernels[which];
    return (kernel.tryCapability(token as never, 'text') ??
      kernel.capability(token as never)) as object;
  };
  expect(lacking(of('ts'), of('rust'))).toEqual([]);
});

test('a viewer over the local engine can open files', () => {
  expect(kernels.ts.documents.canOpenFiles()).toBe(true);
  expect(kernels.rust.documents.canOpenFiles()).toBe(true);
});

/** A value as JSON has it: a font program's `load` is a function on both kernels, and left out. */
const plain = (value: unknown) => JSON.parse(JSON.stringify(value)) as unknown;

test('a saved text box, its copy and its fonts read as upstream’s', async () => {
  const read = async (which: Which) => {
    const kernel = kernels[which];
    const page = kernel.documents.listPages('text')[0].ref;
    const annotation = kernel.capability(AnnotationToken, 'text');
    const { annotation: created } = await annotation.create(page, {
      subtype: 'free-text',
      rect: { x: 40, y: 40, width: 120, height: 30 },
      contents: 'Saved text',
    } as never);
    const ref = created.ref!;
    const { annotations } = await annotation.duplicate([ref]);
    const item = annotation.getTextItem(ref, { zoom: 2, rotation: 0 });
    const family = item!.programs[0].family;
    return plain({
      item: { ...item, id: null, ref: null },
      copies: annotations.length,
      family: annotation.getFamilyOfCss(family),
      other: annotation.getFamilyOfCss('Papyrus'),
      gone: annotation.getTextItem({ ...ref, objectNumber: 99_999 } as never),
    });
  };
  const upstream = await read('ts');
  expect(upstream).toMatchObject({ item: { contents: 'Saved text' }, copies: 1 });
  expect(await read('rust')).toEqual(upstream);
});

test('a widget’s font reads as upstream’s', async () => {
  const read = async (which: Which) => {
    const kernel = kernels[which];
    const page = kernel.documents.listPages('text')[0].ref;
    const form = kernel.capability(FormToken, 'text');
    await form.ensureLoaded();
    const { field } = await form.create({
      kind: 'text',
      name: 'font',
      widgets: [{ page, rect: { x: 40, y: 90, width: 120, height: 20 } }],
    });
    const { ref } = form.getWidgets(field.ref)[0];
    return plain({
      css: form.getWidgetFontCss(ref!),
      gone: form.getWidgetFontCss({ ...ref, objectNumber: 99_999 } as never),
    });
  };
  const upstream = await read('ts');
  expect(upstream).toMatchObject({ css: { fontWeight: 400 }, gone: null });
  expect(await read('rust')).toEqual(upstream);
});
