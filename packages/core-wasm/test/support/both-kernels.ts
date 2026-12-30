/**
 * The two kernels over one local engine, for a test that compares an answer with upstream's
 * instead of writing it down.
 */
import { createKernel as createUpstreamKernel, type Engine, type Kernel } from '@embedpdf/core';
import { actionsPlugin } from '@embedpdf/plugin-actions';
import { annotationPlugin } from '@embedpdf/plugin-annotation';
import { attachmentPlugin } from '@embedpdf/plugin-attachment';
import { commandsPlugin } from '@embedpdf/plugin-commands';
import { formPlugin } from '@embedpdf/plugin-form';
import { historyPlugin } from '@embedpdf/plugin-history';
import { i18nPlugin } from '@embedpdf/plugin-i18n';
import { interactionPlugin } from '@embedpdf/plugin-interaction';
import { linkPlugin } from '@embedpdf/plugin-link';
import { measurementPlugin } from '@embedpdf/plugin-measurement';
import { metadataPlugin } from '@embedpdf/plugin-metadata';
import { outlinePlugin } from '@embedpdf/plugin-outline';
import { pageEditPlugin } from '@embedpdf/plugin-page-edit';
import { redactionPlugin } from '@embedpdf/plugin-redaction';
import { renderPlugin } from '@embedpdf/plugin-render';
import { searchPlugin } from '@embedpdf/plugin-search';
import { selectionPlugin } from '@embedpdf/plugin-selection';
import { signaturePlugin } from '@embedpdf/plugin-signature';
import { stagePlugin } from '@embedpdf/plugin-stage';
import { stampPlugin } from '@embedpdf/plugin-stamp';

import { WasmKernel, set_host_bytes_source, set_host_release } from '../../wasm-node/epdf_web.js';
import * as rust from '../../src';
import { hostBytes, releaseHost } from '../../src/engine-bridge';

/** The Rust kernel behind the bridge, or upstream's TypeScript kernel, over one local engine. */
export type Which = 'rust' | 'ts';

type Plugin = NonNullable<Parameters<typeof createUpstreamKernel>[0]['plugins']>[number];

/** A command that does nothing. */
const COMMANDS = { commands: [{ id: 'nothing', label: 'Nothing', run: () => {} }] } as never;
const LOCALES = {
  locale: 'en',
  locales: [
    { code: 'en', name: 'English', translations: {} },
    { code: 'nl', name: 'Nederlands', translations: {} },
  ],
} as never;

/** Each plugin as the kernel named takes it. */
const PLUGINS = {
  interaction: { rust: () => rust.interactionPlugin(), ts: () => interactionPlugin() },
  annotation: { rust: () => rust.annotationPlugin(), ts: () => annotationPlugin() },
  form: { rust: () => rust.formPlugin(), ts: () => formPlugin() },
  history: { rust: () => rust.historyPlugin(), ts: () => historyPlugin() },
  metadata: { rust: () => rust.metadataPlugin(), ts: () => metadataPlugin() },
  signature: { rust: () => rust.signaturePlugin(), ts: () => signaturePlugin() },
  actions: { rust: () => rust.actionsPlugin(), ts: () => actionsPlugin() },
  attachment: { rust: () => rust.attachmentPlugin(), ts: () => attachmentPlugin() },
  commands: { rust: () => rust.commandsPlugin(COMMANDS), ts: () => commandsPlugin(COMMANDS) },
  i18n: { rust: () => rust.i18nPlugin(LOCALES), ts: () => i18nPlugin(LOCALES) },
  link: { rust: () => rust.linkPlugin(), ts: () => linkPlugin() },
  measurement: { rust: () => rust.measurementPlugin(), ts: () => measurementPlugin() },
  outline: { rust: () => rust.outlinePlugin(), ts: () => outlinePlugin() },
  'page-edit': { rust: () => rust.pageEditPlugin(), ts: () => pageEditPlugin() },
  redaction: { rust: () => rust.redactionPlugin(), ts: () => redactionPlugin() },
  render: { rust: () => rust.renderPlugin(), ts: () => renderPlugin() },
  search: { rust: () => rust.searchPlugin(), ts: () => searchPlugin() },
  selection: { rust: () => rust.selectionPlugin(), ts: () => selectionPlugin() },
  stage: { rust: () => rust.stagePlugin(), ts: () => stagePlugin() },
  stamp: { rust: () => rust.stampPlugin(), ts: () => stampPlugin() },
} satisfies Record<string, Record<Which, () => unknown>>;
export type PluginName = keyof typeof PLUGINS;

const BASE: readonly PluginName[] = [
  'interaction',
  'annotation',
  'form',
  'history',
  'metadata',
  'signature',
];

/** What `createKernel` takes beside the engine and the plugins. */
export type KernelOptions = Omit<Parameters<typeof createUpstreamKernel>[0], 'engine' | 'plugins'>;

/** A started kernel with interaction, annotation, form, history, metadata and signature, and
 *  with the plugins in `more`. */
export async function bootKernel(
  which: Which,
  engine: Engine,
  more: readonly PluginName[] = [],
  options: KernelOptions = {},
): Promise<Kernel> {
  if (which === 'rust') {
    rust.setWasmKernel(WasmKernel);
    set_host_bytes_source(hostBytes);
    set_host_release(releaseHost);
  }
  const create = which === 'rust' ? rust.createKernel : createUpstreamKernel;
  const plugins = [...BASE, ...more].map((name) => PLUGINS[name][which]() as unknown as Plugin);
  const kernel = create({ engine, plugins, ...options });
  await kernel.start();
  return kernel;
}

/** How a call ended. `sync: true` when it threw instead of returning a promise. */
export interface Ended {
  ok: boolean;
  code?: string;
  message?: string;
  sync?: boolean;
  value?: unknown;
}

const refused = (error: unknown): Ended => {
  const { code, message } = error as { code?: string; message?: string };
  return { ok: false, code, message };
};

export async function ended(call: () => unknown): Promise<Ended> {
  let answer: unknown;
  try {
    answer = call();
  } catch (error) {
    return { ...refused(error), sync: true };
  }
  try {
    return { ok: true, value: await answer };
  } catch (error) {
    return refused(error);
  }
}
