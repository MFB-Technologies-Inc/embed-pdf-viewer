import type { Engine, Kernel } from '@embedpdf/core';
import { I18nToken } from '@embedpdf/plugin-i18n';
import { afterEach, beforeAll, expect, test, vi } from 'vitest';

import { createKernel, i18nPlugin, setWasmKernel } from '../src';
import { WasmKernel } from '../wasm-node/epdf_web.js';

let kernel: Kernel | undefined;

beforeAll(() => {
  setWasmKernel(WasmKernel);
});

afterEach(async () => {
  await kernel?.destroy();
  kernel = undefined;
});

function build(plugins: Parameters<typeof createKernel>[0]['plugins']) {
  const k = createKernel({ engine: {} as Engine, plugins });
  kernel = k;
  return k;
}

test('getSettings hands out each loader as a function, and onSettingsChanged hears a change', async () => {
  const nl = vi.fn(async () => ({ code: 'nl', name: 'Nederlands', translations: { hi: 'hoi' } }));
  const other = vi.fn(async () => ({
    code: 'nl',
    name: 'Nederlands',
    translations: { hi: 'dag' },
  }));
  const broken = () => {
    throw new Error('no pack');
  };
  const k = build([i18nPlugin({ fallbackLocale: 'en', loaders: { nl, de: broken } })]);
  await k.start();
  const i18n = k.capability(I18nToken);
  const first = i18n.getSettings();
  expect(first).toMatchObject({ locale: null, fallbackLocale: 'en', locales: [] });
  expect(Object.keys(first.loaders)).toEqual(['nl', 'de']);
  expect(i18n.getSettings()).toBe(first);
  await expect(first.loaders.nl()).resolves.toMatchObject({
    code: 'nl',
    translations: { hi: 'hoi' },
  });
  expect(nl).toHaveBeenCalledTimes(1);
  expect(() => first.loaders.de()).toThrow('no pack');

  const heard: unknown[] = [];
  const off = i18n.onSettingsChanged((event) => {
    heard.push(event);
  });
  i18n.updateSettings({ loaders: { nl: other } });
  expect(heard).toHaveLength(1);
  expect(heard[0]).toMatchObject({ changedKeys: ['loaders'] });
  const next = i18n.getSettings();
  expect(next).not.toBe(first);
  await next.loaders.nl();
  expect(other).toHaveBeenCalledTimes(1);
  off();
  i18n.resetSettings();
  expect(heard).toHaveLength(1);
});

test('the default settings have no loaders', async () => {
  const k = build([i18nPlugin()]);
  await k.start();
  expect(k.capability(I18nToken).getSettings()).toEqual({
    locale: null,
    fallbackLocale: 'en',
    locales: [],
    loaders: {},
  });
});

test('settingsOf(I18nToken) reads, writes and hears loaders as functions, before and after start', async () => {
  const nl = vi.fn(async () => ({ code: 'nl', name: 'Nederlands', translations: { hi: 'hoi' } }));
  const other = vi.fn(async () => ({
    code: 'nl',
    name: 'Nederlands',
    translations: { hi: 'dag' },
  }));
  const de = vi.fn(async () => ({ code: 'de', name: 'Deutsch', translations: { hi: 'hallo' } }));
  const k = build([i18nPlugin({ loaders: { nl } })]);
  const settings = k.settingsOf(I18nToken);
  const early = settings.getSettings();
  expect(typeof early.loaders.nl).toBe('function');
  expect(settings.getSettings()).toBe(early);
  await early.loaders.nl();
  expect(nl).toHaveBeenCalledTimes(1);
  settings.updateSettings({ loaders: { nl, de } });
  await k.start();

  await k.capability(I18nToken).getSettings().loaders.de();
  expect(de).toHaveBeenCalledTimes(1);

  const heard: { settings: { loaders: Record<string, unknown> } }[] = [];
  const off = settings.onSettingsChanged((event) => {
    heard.push(event);
  });
  settings.updateSettings({ loaders: { nl: other } });
  expect(typeof heard[0].settings.loaders.nl).toBe('function');
  expect(typeof settings.getSettings().loaders.nl).toBe('function');
  await k.capability(I18nToken).getSettings().loaders.nl();
  expect(other).toHaveBeenCalledTimes(1);
  off();
});
