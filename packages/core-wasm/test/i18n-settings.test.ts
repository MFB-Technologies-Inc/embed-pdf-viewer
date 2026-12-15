import type { Engine, Kernel } from '@embedpdf/core';
import { CommandsToken } from '@embedpdf/plugin-commands';
import { I18nToken } from '@embedpdf/plugin-i18n';
import { afterEach, beforeAll, expect, test, vi } from 'vitest';

import { commandsPlugin, createKernel, i18nPlugin, kernelCounts, setWasmKernel } from '../src';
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

test('settings preserve wire-shaped application data', () => {
  const settings = build([commandsPlugin()]).settingsOf(CommandsToken);
  const appState = { $set: [1] };
  const heard = vi.fn();
  settings.onSettingsChanged(heard);
  settings.updateSettings({ appState });
  expect(settings.getSettings().appState).toEqual(appState);
  expect(heard).toHaveBeenCalledWith(
    expect.objectContaining({
      settings: expect.objectContaining({ appState }),
    }),
  );
});

test.each(['$i18nSettings', '$i18nLocale'])(
  'Commands callbacks preserve %s as literal i18n-like data',
  async (key) => {
    const appState = { [key]: { loaders: {} }, other: 1 };
    const run = vi.fn();
    const k = build([commandsPlugin({ appState, commands: [{ id: 'inspect-state', run }] })]);
    await k.start();
    await expect(k.capability(CommandsToken).execute('inspect-state')).resolves.toEqual({
      status: 'executed',
    });
    expect(run).toHaveBeenCalledWith(expect.objectContaining({ appState }));
  },
);

test('a nested settings write preserves the outer event snapshot and its loader', async () => {
  const k = build([i18nPlugin()]);
  await k.start();
  const settings = k.settingsOf(I18nToken);
  const i18n = k.capability(I18nToken);
  const first = vi.fn(async () => ({
    code: 'nl',
    name: 'Nederlands',
    translations: { hi: 'hoi' },
  }));
  const next = vi.fn(async () => ({ code: 'nl', name: 'Nederlands', translations: { hi: 'dag' } }));
  settings.onSettingsChanged(({ changedKeys }) => {
    if (changedKeys.length === 1 && changedKeys[0] === 'loaders') {
      i18n.updateSettings({ fallbackLocale: 'de', loaders: { nl: next } });
    }
  });
  const heard = vi.fn<Parameters<typeof settings.onSettingsChanged>[0]>();
  settings.onSettingsChanged(heard);
  settings.updateSettings({ loaders: { nl: first } });

  const [outer] = heard.mock.calls[1];
  expect(outer.changedKeys).toEqual(['loaders']);
  expect(outer.settings.fallbackLocale).toBe('en');
  await expect(outer.settings.loaders.nl()).resolves.toMatchObject({ translations: { hi: 'hoi' } });
  expect(first).toHaveBeenCalledTimes(1);
  expect(settings.getSettings().fallbackLocale).toBe('de');
});

test('reset releases a loader installed through settingsOf before startup', () => {
  const k = build([i18nPlugin()]);
  const settings = k.settingsOf(I18nToken);
  const before = kernelCounts(k).heldFns;
  const nl = async () => ({ code: 'nl', name: 'Nederlands', translations: {} });
  settings.updateSettings({ loaders: { nl } });
  expect(kernelCounts(k).heldFns).toBe(before + 1);
  settings.resetSettings();
  expect(kernelCounts(k).heldFns).toBe(before);
});

test('writing the same loader preserves the settings identity and fires no event', async () => {
  const nl = async () => ({ code: 'nl', name: 'Nederlands', translations: {} });
  const k = build([i18nPlugin({ loaders: { nl } })]);
  const settings = k.settingsOf(I18nToken);
  const first = settings.getSettings();
  const heard = vi.fn();
  settings.onSettingsChanged(heard);
  settings.updateSettings({ loaders: { nl } });
  expect(settings.getSettings()).toBe(first);
  expect(heard).not.toHaveBeenCalled();

  await k.start();
  k.capability(I18nToken).updateSettings({ loaders: { nl } });
  expect(settings.getSettings()).toBe(first);
  expect(heard).not.toHaveBeenCalled();
});

test('writing back settings snapshots preserves the loader and fires no event', async () => {
  const nl = async () => ({ code: 'nl', name: 'Nederlands', translations: {} });
  const k = build([i18nPlugin({ loaders: { nl } })]);
  const settings = k.settingsOf(I18nToken);
  const early = settings.getSettings();
  const heard = vi.fn();
  settings.onSettingsChanged(heard);
  settings.updateSettings(early);
  expect(settings.getSettings()).toBe(early);
  expect(heard).not.toHaveBeenCalled();

  await k.start();
  const i18n = k.capability(I18nToken);
  const started = i18n.getSettings();
  expect(started.loaders.nl).toBe(early.loaders.nl);
  i18n.updateSettings(early);
  settings.updateSettings(started);
  expect(i18n.getSettings()).toBe(started);
  expect(heard).not.toHaveBeenCalled();
});

test.each(['capability', 'settingsOf'])('%s ignores undefined loader entries', async (api) => {
  const nl = async () => ({ code: 'nl', name: 'Nederlands', translations: {} });
  const k = build([i18nPlugin({ loaders: { nl } })]);
  await k.start();
  const settings = api === 'capability' ? k.capability(I18nToken) : k.settingsOf(I18nToken);
  const first = settings.getSettings();
  const heard = vi.fn();
  settings.onSettingsChanged(heard);
  settings.updateSettings({ loaders: { nl: undefined, de: undefined } });
  expect(Object.keys(settings.getSettings().loaders)).toEqual(['nl']);
  expect(settings.getSettings()).toBe(first);
  expect(heard).not.toHaveBeenCalled();
});

test('an i18n listener can write its settings snapshot back without another event', async () => {
  const nl = async () => ({ code: 'nl', name: 'Nederlands', translations: {} });
  const k = build([i18nPlugin()]);
  await k.start();
  const i18n = k.capability(I18nToken);
  const listener = vi.fn<Parameters<typeof i18n.onSettingsChanged>[0]>(({ settings }) => {
    // Cap the echo so a regression reports the extra event.
    if (listener.mock.calls.length === 1) i18n.updateSettings(settings);
  });
  i18n.onSettingsChanged(listener);
  i18n.updateSettings({ loaders: { nl } });
  expect(listener).toHaveBeenCalledTimes(1);
});

test.each(['$number', '$bytes'])(
  'i18n settings and loaders preserve translations named %s',
  async (key) => {
    const locale = { code: 'en', name: 'English', translations: { [key]: 'Account number' } };
    const k = build([i18nPlugin({ locales: [locale], loaders: { en: async () => locale } })]);
    await k.start();
    const i18n = k.capability(I18nToken);
    const heard = vi.fn();
    i18n.onSettingsChanged(heard);
    i18n.updateSettings({ fallbackLocale: 'de' });
    expect(i18n.getSettings().locales).toEqual([locale]);
    expect(heard).toHaveBeenCalledWith(
      expect.objectContaining({ settings: expect.objectContaining({ locales: [locale] }) }),
    );
    await expect(i18n.getSettings().loaders.en()).resolves.toEqual(locale);
  },
);

test('i18n state preserves literal translations named like wire markers', async () => {
  const translations = { $number: 'Account number', $bytes: 'Storage size' };
  const k = build([i18nPlugin({ locales: [{ code: 'en', name: 'English', translations }] })]);
  await k.start();
  expect(k.getState().plugins.i18n).toMatchObject({ locales: { en: { translations } } });
});

test.each(['capability', 'settingsOf'])(
  '%s settings events skip already aborted subscriptions',
  async (api) => {
    const k = build([i18nPlugin()]);
    await k.start();
    const settings = api === 'capability' ? k.capability(I18nToken) : k.settingsOf(I18nToken);
    const heard = vi.fn();
    const off = settings.onSettingsChanged(heard, { signal: AbortSignal.abort() });
    settings.updateSettings({ fallbackLocale: 'de' });
    expect(heard).not.toHaveBeenCalled();
    off();
  },
);

test.each(['capability', 'settingsOf'])(
  '%s settings events stop when the subscription signal aborts',
  async (api) => {
    const k = build([i18nPlugin()]);
    await k.start();
    const settings = api === 'capability' ? k.capability(I18nToken) : k.settingsOf(I18nToken);
    const abort = new AbortController();
    const heard = vi.fn();
    const off = settings.onSettingsChanged(heard, { signal: abort.signal });
    settings.updateSettings({ fallbackLocale: 'de' });
    expect(heard).toHaveBeenCalledTimes(1);
    abort.abort();
    settings.updateSettings({ fallbackLocale: 'nl' });
    expect(heard).toHaveBeenCalledTimes(1);
    off();
  },
);

test('translation keys named like wire markers are found, whatever brought them', async () => {
  const locale = (code: string) => ({
    code,
    name: code,
    translations: { $number: `number ${code}`, $host: `host ${code}` },
  });
  const k = build([
    i18nPlugin({ locales: [locale('en')], loaders: { de: async () => locale('de') } }),
  ]);
  await k.start();
  const i18n = k.capability(I18nToken);
  expect(i18n.t('$number')).toBe('number en');
  i18n.registerLocale(locale('nl'));
  i18n.updateSettings({ locales: [locale('en'), locale('fr')] });
  for (const code of ['nl', 'fr', 'de']) {
    await i18n.setLocale(code);
    expect(i18n.t('$host')).toBe(`host ${code}`);
  }
  i18n.addTranslations('de', { $bytes: 'bytes de' });
  expect(i18n.t('$bytes')).toBe('bytes de');
  // Read back and handed in again: the loader is the same one.
  i18n.updateSettings({ ...i18n.getSettings(), fallbackLocale: 'en' });
  await expect(i18n.getSettings().loaders.de()).resolves.toEqual(locale('de'));
});

test('settings read back hold the functions the app gave, and take them again', async () => {
  const run = vi.fn();
  const k = build([commandsPlugin({ commands: [] })]);
  await k.start();
  const settings = k.settingsOf(CommandsToken);
  settings.updateSettings({ appState: { run, $number: 'one' } } as never);
  const read = settings.getSettings().appState as unknown as { run: unknown };
  expect(read).toEqual({ run, $number: 'one' });
  expect(read.run).toBe(run);
  settings.updateSettings({ appState: { ...read, other: 1 } } as never);
  expect(settings.getSettings().appState).toEqual({ run, $number: 'one', other: 1 });
});
