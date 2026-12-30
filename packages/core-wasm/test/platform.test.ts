/**
 * The viewer's way out of itself on the Rust kernel: the host's `platform` and `printer`, and the
 * app's own `openUri`, `saveFile`, `pickFile`, `alert`, `printer` and `fetch`, which are settings.
 * They are JavaScript functions a Rust kernel holds: each is called with the values upstream calls
 * it with (a `File` is a `File`), reads back from the settings as itself, is read again at every
 * call, and is let go of once nothing names it. Every case runs over upstream's TypeScript kernel
 * too.
 */
import { readFile } from 'node:fs/promises';
import { afterEach, beforeAll, describe, expect, test, vi } from 'vitest';
import { createLocalEngine } from '@embedpdf/engine';
import {
  DocumentsToken,
  PlatformToken,
  type HostPlatform,
  type HostPrinter,
  type Kernel,
  type PickFileRequest,
} from '@embedpdf/core';
import { ActionsToken } from '@embedpdf/plugin-actions';
import { AnnotationToken } from '@embedpdf/plugin-annotation/contract/host';
import { InteractionToken } from '@embedpdf/plugin-interaction/contract/host';
import { MetadataToken } from '@embedpdf/plugin-metadata';

import { kernelCounts } from '../src';
import { createAppFunctionsFollower } from '../src/redirect/core';
import {
  bootKernel,
  ended,
  type KernelOptions,
  type PluginName,
  type Which,
} from './support/both-kernels';

let bytes: Uint8Array;
let png: Uint8Array;
beforeAll(async () => {
  bytes = new Uint8Array(
    await readFile(new URL('../../engine/main/test/fixtures/hello_world.pdf', import.meta.url)),
  );
  // One red pixel.
  png = Uint8Array.from(
    atob(
      'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8DwHwAFBQIAX8jx0gAAAABJRU5ErkJggg==',
    ),
    (c) => c.charCodeAt(0),
  );
});

const CONTRACT = () => new File(['%PDF-1.7 contract'], 'contract.pdf', { type: 'application/pdf' });

/** Past the macrotask that ends a release, and a few more. */
const settle = async () => {
  for (let i = 0; i < 4; i++) await new Promise((resolve) => setTimeout(resolve, 0));
};

/** A host as a browser's, whose user picks `picks`. Each member checks its `this`. */
function hostPlatform(picks: File | null = null) {
  const asked: PickFileRequest[] = [];
  const opened: string[] = [];
  const saved: File[] = [];
  const shown: string[] = [];
  const platform: HostPlatform = {
    addressOf(uri) {
      expect(this).toBe(platform);
      return uri.startsWith('www.') ? `https://${uri}` : uri.startsWith('https:') ? uri : null;
    },
    openUri(address) {
      expect(this).toBe(platform);
      opened.push(address);
    },
    saveFile(file) {
      expect(this).toBe(platform);
      saved.push(file);
    },
    async pickFile(request) {
      expect(this).toBe(platform);
      asked.push(request);
      return picks;
    },
    alert(message) {
      expect(this).toBe(platform);
      shown.push(message);
    },
  };
  return { platform, asked, opened, saved, shown };
}

let kernel: Kernel | undefined;
afterEach(async () => {
  await kernel?.destroy();
  kernel = undefined;
  vi.restoreAllMocks();
});

async function boot(which: Which, options: KernelOptions = {}, more: PluginName[] = []) {
  const engine = createLocalEngine({ runtime: { prefer: 'wasm' } });
  kernel = await bootKernel(which, engine, more, options);
  return kernel;
}

const open = (k: Kernel, id = 'a', name = 'Contract') =>
  k.documents.open({ kind: 'bytes', id, bytes: bytes.slice() }, { scope: ['*'], name } as never);

const textOf = async (file: Blob) => new TextDecoder().decode(await file.arrayBuffer());

/** What the Rust side and the bridge hold; nothing to count on upstream's kernel. */
const held = (which: Which, k: Kernel) => {
  if (which === 'ts') return {};
  const { hosts, fns, heldFns, appFunctions } = kernelCounts(k);
  return { hosts, fns, heldFns, appFunctions };
};

describe.each(['ts', 'rust'] satisfies Which[])('the platform of the %s kernel', (which) => {
  describe('an address', () => {
    test('opens the host’s way, else with the app’s function, told which document', async () => {
      const host = hostPlatform();
      const openUri = vi.fn();
      const k = await boot(which, { platform: host.platform });
      const platform = k.capability(PlatformToken);
      expect(k.getSettings().openUri).toBeNull();
      expect(platform.isReplaced('openUri')).toBe(false);
      expect(platform.addressOf('www.acme.com')).toBe('https://www.acme.com');
      expect(platform.addressOf('javascript:alert(1)')).toBeNull();
      expect(platform.openUri('www.acme.com')).toBe(true);
      expect(host.opened).toEqual(['https://www.acme.com']);

      k.updateSettings({ openUri });
      expect(platform.isReplaced('openUri')).toBe(true);
      expect(platform.openUri('www.acme.com')).toBe(true);
      expect(k.capability(PlatformToken, 'a').openUri('https://a.test')).toBe(true);
      expect(platform.openUri('javascript:alert(1)')).toBe(false);
      expect(openUri.mock.calls).toEqual([
        ['https://www.acme.com', { documentId: null }],
        ['https://a.test', { documentId: 'a' }],
      ]);

      k.updateSettings({ openUri: null });
      platform.openUri('https://b.test');
      expect(openUri).toHaveBeenCalledTimes(2);
      expect(host.opened).toEqual(['https://www.acme.com', 'https://b.test']);
    });

    test('a function that throws or rejects is reported, and the address counts as opened', async () => {
      const errors = vi.spyOn(console, 'error').mockImplementation(() => {});
      const k = await boot(which, { platform: hostPlatform().platform });
      const platform = k.capability(PlatformToken, 'a');
      const failures: Array<() => unknown> = [
        () => {
          throw new Error('no dialog');
        },
        () => Promise.reject(new Error('the dialog failed')),
      ];
      for (const openUri of failures) {
        errors.mockClear();
        k.updateSettings({ openUri: openUri as never });
        expect(platform.openUri('https://a.test')).toBe(true);
        await settle();
        expect(errors).toHaveBeenCalledTimes(1);
        const message = (errors.mock.calls[0]!.at(-1) as Error).message;
        expect(message).toContain('openUri failed');
      }
    });

    test('a kernel without a host opens none, and asks nobody', async () => {
      const openUri = vi.fn();
      const k = await boot(which, { settings: { openUri } });
      expect(k.capability(PlatformToken).openUri('https://a.test')).toBe(false);
      expect(openUri).not.toHaveBeenCalled();
    });
  });

  describe('the app’s functions as settings', () => {
    test('read back as themselves, and giving the same one again is no change', async () => {
      const functions = {
        openUri: () => {},
        saveFile: () => {},
        pickFile: () => null,
        alert: () => {},
        printer: { stage: async () => ({ print: async () => {}, destroy: () => {} }) },
        fetch: (async () => new Response('')) as never,
      };
      const k = await boot(which, { settings: { ...functions } });
      const same = (settings: object) => {
        for (const [name, given] of Object.entries(functions)) {
          expect((settings as Record<string, unknown>)[name], name).toBe(given);
        }
      };
      same(k.getSettings());
      const changes: string[][] = [];
      const seen: unknown[] = [];
      k.onSettingsChanged(({ changedKeys, settings }) => {
        changes.push([...changedKeys]);
        seen.push(settings.openUri);
      });
      k.updateSettings({ ...functions });
      k.updateSettings({ ...k.getSettings() });
      expect(changes).toEqual([]);

      const other = () => {};
      k.updateSettings({ openUri: other, accent: '#ff0000' });
      expect(changes).toEqual([['openUri', 'accent']]);
      expect(seen).toEqual([other]);
      expect(k.getSettings()).toMatchObject({ accent: '#ff0000' });
      expect(k.getSettings().openUri).toBe(other);

      // The registered ones come back, not only null.
      k.resetSettings();
      same(k.getSettings());
      expect(k.getSettings().accent).not.toBe('#ff0000');
      expect(seen).toEqual([other, functions.openUri]);
    });

    test('one function may do for two of them', async () => {
      const both = vi.fn(() => null);
      const host = hostPlatform();
      const k = await boot(which, { platform: host.platform });
      k.updateSettings({ openUri: both as never, alert: both as never });
      const platform = k.capability(PlatformToken, 'a');
      platform.openUri('https://a.test');
      platform.alert('Hello', { title: 'Note' });
      k.updateSettings({ openUri: null });
      platform.openUri('https://b.test');
      platform.alert('Again', { title: null });
      expect(both.mock.calls).toEqual([
        ['https://a.test', { documentId: 'a' }],
        ['Hello', { documentId: 'a', title: 'Note' }],
        ['Again', { documentId: 'a', title: null }],
      ]);
      expect(k.getSettings().alert).toBe(both);
      expect(host.opened).toEqual(['https://b.test']);
    });

    test('are called without a `this`', async () => {
      const receivers: unknown[] = [];
      const plain = function (this: unknown) {
        receivers.push(this);
        return null;
      };
      const k = await boot(which, {
        platform: hostPlatform().platform,
        settings: {
          openUri: plain,
          saveFile: plain,
          pickFile: plain,
          alert: plain,
          fetch: function (this: unknown) {
            receivers.push(this);
            return Promise.reject(new Error('offline'));
          },
        } as never,
      });
      const platform = k.capability(PlatformToken);
      platform.openUri('https://a.test');
      await platform.saveFile(CONTRACT(), { kind: 'pages' });
      await platform.pickFile({ kind: 'document' });
      platform.alert('Hello', { title: null });
      await ended(() => k.documents.open({ kind: 'url', id: 'u', url: 'https://a.test/a.pdf' }));
      expect(receivers).toEqual([undefined, undefined, undefined, undefined, undefined]);
    });

    test('one replaced from inside its own call ends that call, and the next one is the new', async () => {
      const log: string[] = [];
      const k = await boot(which, { platform: hostPlatform().platform });
      const platform = k.capability(PlatformToken, 'a');
      const second = async (file: File) => void log.push(`second ${file.name}`);
      const first = async (file: File) => {
        log.push(`first ${file.name}`);
        k.updateSettings({ saveFile: second, accent: '#00ff00' });
        expect(k.getSettings().saveFile).toBe(second);
        await settle();
        log.push(`first ends ${await textOf(file)}`);
      };
      await settle();
      const before = held(which, k);
      k.updateSettings({ saveFile: first });
      const file = new File(['one'], '1.pdf');
      expect(await platform.saveFile(file, { kind: 'pages' })).toEqual({ status: 'saved' });
      await platform.saveFile(new File(['two'], '2.pdf'), { kind: 'pages' });
      expect(log).toEqual(['first 1.pdf', 'first ends one', 'second 2.pdf']);

      // And back: a function that was let go of can be given again.
      k.updateSettings({ saveFile: first });
      expect(k.getSettings().saveFile).toBe(first);
      await platform.saveFile(new File(['three'], '3.pdf'), { kind: 'pages' });
      expect(log.slice(3)).toEqual(['first 3.pdf', 'first ends three']);

      k.updateSettings({ saveFile: null });
      await settle();
      expect(held(which, k)).toEqual(before);
    });

    test('a hundred functions given one after another leave nothing behind', async () => {
      const k = await boot(which, { platform: hostPlatform().platform });
      await settle();
      const before = held(which, k);
      for (let i = 0; i < 100; i++) {
        k.updateSettings({ openUri: () => void i, printer: { stage: async () => STAGED } });
      }
      k.updateSettings({ openUri: null, printer: null });
      await settle();
      expect(held(which, k)).toEqual(before);
    });

    test('a listener that sets a function while a change is told leaves the last one given', async () => {
      const k = await boot(which, { platform: hostPlatform().platform });
      const [a, b] = [vi.fn(), vi.fn()];
      const seen: unknown[] = [];
      k.onSettingsChanged(() => {
        if (k.getSettings().openUri === a) k.updateSettings({ openUri: b });
      });
      k.onSettingsChanged(({ settings }) => seen.push(settings.openUri));
      k.updateSettings({ openUri: a });
      await settle();
      expect(k.getSettings().openUri).toBe(b);
      expect(seen).toContain(b);
      for (const each of seen) expect([a, b]).toContain(each);
      k.capability(PlatformToken).openUri('https://a.test');
      expect(a).not.toHaveBeenCalled();
      expect(b).toHaveBeenCalledTimes(1);
    });
  });

  describe('a file on its way out', () => {
    test('is the very File, to the host and to the app, told what it is and whose', async () => {
      const host = hostPlatform();
      const k = await boot(which, { platform: host.platform });
      await settle();
      const before = held(which, k);
      const file = CONTRACT();
      const read = vi.spyOn(file, 'arrayBuffer');
      const platform = k.capability(PlatformToken, 'a');
      expect(await platform.saveFile(file, { kind: 'pages' })).toEqual({ status: 'saved' });
      expect(host.saved).toHaveLength(1);
      expect(host.saved[0]).toBe(file);

      const saveFile = vi.fn();
      k.updateSettings({ saveFile });
      await platform.saveFile(file, { kind: 'pages' });
      await platform.saveFile(file, { kind: 'stamp-library' });
      expect(saveFile.mock.calls).toEqual([
        [file, { documentId: 'a', kind: 'pages' }],
        [file, { documentId: null, kind: 'stamp-library' }],
      ]);
      expect(saveFile.mock.calls[0]![0]).toBe(file);
      expect(read).not.toHaveBeenCalled();
      k.updateSettings({ saveFile: null });
      await settle();
      expect(held(which, k)).toEqual(before);
    });

    test('its save ends as the app’s function does: cancelled, failed, or not yet', async () => {
      const k = await boot(which, { platform: hostPlatform().platform });
      const platform = k.capability(PlatformToken);
      await settle();
      const before = held(which, k);
      const save = () => ended(() => platform.saveFile(CONTRACT(), { kind: 'pages' }));
      const abort = () => new DOMException('closed', 'AbortError');

      k.updateSettings({ saveFile: () => Promise.reject(abort()) });
      expect(await save()).toEqual({ ok: true, value: { status: 'cancelled' } });
      k.updateSettings({
        saveFile: () => {
          throw abort();
        },
      });
      expect(await save()).toEqual({ ok: true, value: { status: 'cancelled' } });
      k.updateSettings({ saveFile: () => Promise.reject(new Error('disk full')) });
      expect(await save()).toMatchObject({ ok: false, code: 'operation-failed' });
      k.updateSettings({
        saveFile: () => {
          throw new Error('disk full');
        },
      });
      expect(await save()).toMatchObject({ ok: false, code: 'operation-failed' });

      let finish!: () => void;
      k.updateSettings({ saveFile: () => new Promise<void>((done) => (finish = done)) });
      const waiting = vi.fn();
      const saving = save().then(waiting);
      await settle();
      expect(waiting).not.toHaveBeenCalled();
      k.updateSettings({ saveFile: null });
      expect(await save()).toEqual({ ok: true, value: { status: 'saved' } });
      finish();
      await saving;
      expect(waiting).toHaveBeenCalledWith({ ok: true, value: { status: 'saved' } });
      await settle();
      expect(held(which, k)).toEqual(before);
    });

    test('nobody saves it in a kernel without a host', async () => {
      const k = await boot(which);
      await settle();
      const before = held(which, k);
      const answer = await ended(() =>
        k.capability(PlatformToken).saveFile(CONTRACT(), { kind: 'pages' }),
      );
      expect(answer).toMatchObject({ ok: false, code: 'unsupported' });
      expect(answer.message).toContain('nobody saves files');
      await settle();
      expect(held(which, k)).toEqual(before);
    });
  });

  describe('the document, saved', () => {
    test('is a File named after it with its bytes, and the change is saved', async () => {
      const host = hostPlatform();
      const k = await boot(which, { platform: host.platform });
      await open(k);
      await k.capability(MetadataToken).update({ title: 'new' });
      expect(k.documents.get('a')).toMatchObject({ hasUnsavedChanges: true });
      await settle();
      const before = held(which, k);

      expect(await k.documents.save()).toEqual({ status: 'saved' });
      const [file] = host.saved;
      expect(file).toBeInstanceOf(File);
      expect(file).toMatchObject({ name: 'Contract.pdf', type: 'application/pdf' });
      expect(await textOf(file!)).toMatch(/^%PDF-/);
      expect(file!.size).toBeGreaterThan(bytes.length / 2);
      expect(k.documents.get('a')).toMatchObject({ hasUnsavedChanges: false });
      await settle();
      expect(held(which, k)).toEqual(before);
    });

    test('goes to one save’s own saveFile before the app’s, and stays unsaved when that fails', async () => {
      const app = vi.fn();
      const once = vi.fn();
      const k = await boot(which, { settings: { saveFile: app } });
      await open(k);
      const documents = k.capability(DocumentsToken, 'a');
      await documents.save(undefined, { saveFile: once });
      expect(app).not.toHaveBeenCalled();
      expect(once).toHaveBeenCalledWith(expect.any(File), { documentId: 'a', kind: 'document' });

      await k.capability(MetadataToken).update({ title: 'new' });
      const cancelled = () => Promise.reject(new DOMException('no', 'AbortError'));
      expect(await documents.save(undefined, { saveFile: cancelled })).toEqual({
        status: 'cancelled',
      });
      expect(k.documents.get('a')).toMatchObject({ hasUnsavedChanges: true });
      const failed = () => Promise.reject(new Error('offline'));
      expect(await ended(() => documents.save(undefined, { saveFile: failed }))).toMatchObject({
        ok: false,
        code: 'operation-failed',
      });
      expect(k.documents.get('a')).toMatchObject({ hasUnsavedChanges: true });
      await documents.save();
      expect(app).toHaveBeenCalledTimes(1);
      expect(k.documents.get('a')).toMatchObject({ hasUnsavedChanges: false });
    });

    test('can be read again by the function that saves it', async () => {
      const k = await boot(which);
      await open(k);
      const read: number[] = [];
      const saveFile = async () => void read.push((await k.documents.download('a')).length);
      expect(await k.documents.save('a', { saveFile })).toEqual({ status: 'saved' });
      expect(read[0]).toBeGreaterThan(0);
    });
  });

  describe('a file the user picks', () => {
    test('is the very File, unread, asked for with what it is for', async () => {
      const file = CONTRACT();
      const read = vi.spyOn(file, 'arrayBuffer');
      const host = hostPlatform(file);
      const k = await boot(which, { platform: host.platform });
      const platform = k.capability(PlatformToken, 'a');
      await settle();
      const before = held(which, k);
      expect(await platform.pickFile({ kind: 'pages', accept: '.pdf' })).toBe(file);
      expect(await platform.pickFile({ kind: 'document' })).toBe(file);
      expect(host.asked).toEqual([
        { documentId: 'a', kind: 'pages', accept: '.pdf', tool: null },
        { documentId: null, kind: 'document', accept: null, tool: null },
      ]);
      const pickFile = vi.fn(() => file);
      k.updateSettings({ pickFile });
      expect(await platform.pickFile({ kind: 'attachment' })).toBe(file);
      expect(host.asked).toHaveLength(2);
      expect(read).not.toHaveBeenCalled();
      k.updateSettings({ pickFile: null });
      await settle();
      expect(held(which, k)).toEqual(before);
    });

    test('is none when the user picks none or closes the dialog, and an error when that failed', async () => {
      const k = await boot(which, { platform: hostPlatform().platform });
      const pick = () => ended(() => k.capability(PlatformToken).pickFile({ kind: 'stamp' }));
      expect(await pick()).toEqual({ ok: true, value: null });
      k.updateSettings({ pickFile: (() => undefined) as never });
      expect(await pick()).toEqual({ ok: true, value: null });
      k.updateSettings({ pickFile: () => Promise.reject(new DOMException('no', 'AbortError')) });
      expect(await pick()).toEqual({ ok: true, value: null });
      k.updateSettings({ pickFile: () => Promise.reject(new Error('broken')) });
      expect(await pick()).toMatchObject({ ok: false, code: 'operation-failed' });
    });

    test('a host that asks for none refuses, and shows no message, without an error', async () => {
      const errors = vi.spyOn(console, 'error').mockImplementation(() => {});
      const { pickFile: _pick, alert: _alert, ...platform } = hostPlatform().platform;
      const k = await boot(which, { platform: { ...platform, addressOf: () => null } });
      const capability = k.capability(PlatformToken);
      const answer = await ended(() => capability.pickFile({ kind: 'stamp' }));
      expect(answer).toMatchObject({ ok: false, code: 'unsupported' });
      expect(answer.message).toContain('nobody picks files');
      capability.alert('Hello', { title: null });
      await settle();
      expect(errors).not.toHaveBeenCalled();
    });

    test('for a stamp tool is placed where the user clicked, and let go of', async () => {
      const file = new File([png], 'seal.png', { type: 'image/png' });
      const pickFile = vi.fn(async () => file);
      const k = await boot(which, { platform: hostPlatform().platform }, ['stage']);
      await open(k);
      const page = k.documents.listPages('a')[0]!.ref;
      const before = await clickWith(k, 'stamp', page, async () => {
        await settle();
        const counts = held(which, k);
        k.updateSettings({ pickFile });
        return counts;
      });
      await vi.waitFor(async () => {
        const all = await k.capability(AnnotationToken, 'a').listAll?.();
        const listed = all ?? k.capability(AnnotationToken, 'a').list();
        expect(listed).toMatchObject([{ subtype: 'stamp' }]);
      });
      expect(pickFile).toHaveBeenCalledWith({
        documentId: 'a',
        kind: 'stamp',
        accept: expect.any(String),
        tool: { id: 'stamp', page, point: { x: 100, y: 100 } },
      });
      k.updateSettings({ pickFile: null });
      await settle();
      const { hosts } = held(which, k) as { hosts?: number };
      if (which === 'rust') expect(hosts).toBe((before as { hosts: number }).hosts);
    });

    test('nobody uses is let go of: the user went to another tool, or the document closed', async () => {
      const file = new File([png], 'seal.png', { type: 'image/png' });
      const k = await boot(which, { platform: hostPlatform().platform }, ['stage']);
      await open(k);
      await open(k, 'b');
      const page = k.documents.listPages('a')[0]!.ref;
      // A document that closes lets go of its own bytes too.
      for (const { leave, own } of [
        { leave: () => k.capability(InteractionToken, 'a').activateTool('pointer'), own: 0 },
        { leave: () => k.documents.close('a'), own: 1 },
      ]) {
        let answer!: (file: File) => void;
        k.updateSettings({ pickFile: () => new Promise((done) => (answer = done)) });
        await clickWith(k, 'stamp', page, async () => {});
        await settle();
        const before = held(which, k) as { hosts?: number };
        await leave();
        answer(file);
        await settle();
        await settle();
        const after = held(which, k) as { hosts?: number };
        if (which === 'rust') expect(after.hosts).toBe(before.hosts! - own);
        const open = k.tryCapability(AnnotationToken, 'a');
        if (open) expect(open.list()).toEqual([]);
      }
    });
  });

  describe('a message of the document’s', () => {
    test('shows the host’s way, else with the app’s function, which may fail', async () => {
      const errors = vi.spyOn(console, 'error').mockImplementation(() => {});
      const host = hostPlatform();
      const k = await boot(which, { platform: host.platform });
      const platform = k.capability(PlatformToken, 'a');
      platform.alert('Hello', { title: 'Note' });
      expect(host.shown).toEqual(['Hello']);
      const alert = vi.fn(() => Promise.reject(new Error('no room')));
      k.updateSettings({ alert: alert as never });
      platform.alert('Again', { title: 'Note' });
      expect(alert).toHaveBeenCalledWith('Again', { documentId: 'a', title: 'Note' });
      expect(host.shown).toEqual(['Hello']);
      await settle();
      expect(errors).toHaveBeenCalledTimes(1);
    });
  });

  describe('an action’s handlers', () => {
    const website = {
      root: { type: 'uri', subtype: 'URI', uri: 'https://a.test', isMap: false, next: [] },
      incomplete: false,
      warnings: [],
    };
    const run = (k: Kernel) =>
      k
        .capability(ActionsToken, 'a')
        .execute(
          website as never,
          { origin: 'user', source: { kind: 'api' }, event: { type: 'activate' } } as never,
        );

    test('stack: the newest that has one now, then the one before, then the viewer’s way', async () => {
      const host = hostPlatform();
      const log: string[] = [];
      const k = await boot(which, { platform: host.platform }, ['actions']);
      await open(k);
      const actions = k.capability(ActionsToken, 'a');
      const older = actions.setUiAdapter({ openUri: (uri) => void log.push(`older ${uri}`) });
      // As `latestActionsUiHandlers` of `@embedpdf/web` makes one: read at every call.
      let latest: { openUri?: (uri: string) => void } = {};
      const newer = actions.setUiAdapter({
        get openUri() {
          return latest.openUri;
        },
      } as never);
      await run(k);
      latest = { openUri: (uri) => void log.push(`newer ${uri}`) };
      await run(k);
      latest = {};
      await run(k);
      older();
      await run(k);
      expect(log).toEqual(['older https://a.test', 'newer https://a.test', 'older https://a.test']);
      expect(host.opened).toEqual(['https://a.test']);
      latest = { openUri: (uri) => void log.push(`newer again ${uri}`) };
      await run(k);
      expect(log.at(-1)).toBe('newer again https://a.test');
      newer();
      await run(k);
      expect(host.opened).toHaveLength(2);
    });

    test('keep their object as `this`', async () => {
      class Handlers {
        readonly opened: string[] = [];
        openUri(uri: string) {
          this.opened.push(uri);
        }
      }
      const handlers = new Handlers();
      const k = await boot(which, { platform: hostPlatform().platform }, ['actions']);
      await open(k);
      k.capability(ActionsToken, 'a').setUiAdapter(handlers as never);
      await run(k);
      expect(handlers.opened).toEqual(['https://a.test']);
    });
  });

  describe('a print', () => {
    test('is pictures of the pages for a printer that takes no PDF', async () => {
      const { printer, log } = recordingPrinter();
      const k = await boot(which, { printer });
      await open(k);
      await settle();
      const before = held(which, k);
      expect(k.documents.canPrint()).toBe(true);
      expect(k.documents.getPrintQuality()).toMatchObject({ kind: 'images' });
      const progress = vi.fn();
      const prepared = await k.documents.preparePrint('a', { onProgress: progress });
      expect(prepared).toMatchObject({ pageCount: 1, needsTap: true, quality: { kind: 'images' } });
      expect(progress.mock.calls.map(([each]) => each)).toEqual([
        { pagesRendered: 0, pageCount: 1 },
        { pagesRendered: 1, pageCount: 1 },
      ]);
      const [{ sheets, name }] = log.staged as [{ sheets: Sheet[]; name: string }];
      expect(name).toBe('Contract');
      expect(sheets).toHaveLength(1);
      expect(sheets[0]!.image).toBeInstanceOf(Blob);
      expect(sheets[0]!.image.type).toBe('image/png');
      expect((await textOf(sheets[0]!.image)).slice(1, 4)).toBe('PNG');
      expect(sheets[0]!.widthPt).toBeGreaterThan(0);

      await prepared.print();
      expect(log.printed).toBe(1);
      prepared.destroy();
      prepared.destroy();
      expect(log.destroyed).toBe(1);
      expect(await ended(() => prepared.print())).toMatchObject({ code: 'invalid-input' });
      await settle();
      expect(held(which, k)).toMatchObject('hosts' in before ? { hosts: before.hosts } : {});
    });

    test('is a PDF for one that takes it, and pictures once it turns that down', async () => {
      const { printer, log } = recordingPrinter();
      const pdfs: Uint8Array[] = [];
      const takesPdf: HostPrinter = {
        ...printer,
        needsTap: false,
        stagePdf: async (pdf) => {
          pdfs.push(pdf);
          return {
            print: () => Promise.reject(new Error('no PDF viewer')),
            destroy: () => void (log.destroyed += 1),
          };
        },
      };
      const k = await boot(which, { settings: { printer: takesPdf } });
      await open(k);
      const prepared = await k.documents.preparePrint();
      expect(prepared).toMatchObject({ needsTap: false, quality: { kind: 'pdf' } });
      expect(pdfs[0]).toBeInstanceOf(Uint8Array);
      expect(new TextDecoder().decode(pdfs[0]!.subarray(0, 5))).toBe('%PDF-');
      expect(log.staged).toEqual([]);
      await prepared.print();
      expect(prepared.quality).toMatchObject({ kind: 'images', dpi: 300 });
      expect(log).toMatchObject({ printed: 1, destroyed: 1 });
      expect(log.staged).toHaveLength(1);
    });

    test('that was closed is over, and one that failed says so', async () => {
      const abort = new DOMException('closed', 'AbortError');
      const k = await boot(which);
      await open(k);
      expect(k.documents.canPrint()).toBe(false);
      expect(await ended(() => k.documents.print())).toMatchObject({ code: 'unsupported' });
      const failing = (error: unknown): HostPrinter => ({
        stage: async () => ({ print: () => Promise.reject(error), destroy: () => {} }),
      });
      k.updateSettings({ printer: failing(abort) });
      expect(k.documents.canPrint()).toBe(true);
      expect(await ended(() => k.documents.print())).toMatchObject({ ok: true });
      k.updateSettings({ printer: failing(new Error('out of paper')) });
      expect(await ended(() => k.documents.print())).toMatchObject({ code: 'operation-failed' });
      const wontStage: HostPrinter = {
        stage() {
          expect(this).toBe(wontStage);
          throw new Error('no frame');
        },
      };
      k.updateSettings({ printer: wontStage });
      expect(await ended(() => k.documents.print())).toMatchObject({ code: 'operation-failed' });
    });

    test('that is cancelled tells the printer, and lets go of its pictures', async () => {
      let heard: AbortSignal | undefined;
      const k = await boot(which, {
        printer: {
          stage: (_sheets, { signal }) =>
            new Promise((_, reject) => {
              heard = signal;
              signal!.addEventListener('abort', () => reject(signal!.reason));
            }),
        },
      });
      await open(k);
      await settle();
      const before = held(which, k) as { hosts?: number };
      const controller = new AbortController();
      const printing = ended(() => k.documents.print('a', { signal: controller.signal }));
      await vi.waitFor(() => expect(heard).toBeDefined());
      expect(heard!.aborted).toBe(false);
      controller.abort();
      expect(await printing).toMatchObject({ ok: false });
      expect(heard!.aborted).toBe(true);
      await settle();
      expect((held(which, k) as { hosts?: number }).hosts).toBe(before.hosts);
    });

    test('ends with the error its onProgress throws, before, between and after the pages', async () => {
      const { printer, log } = recordingPrinter();
      const k = await boot(which, { printer });
      await open(k);
      await settle();
      const before = held(which, k) as { hosts?: number };
      const prepare = (failsAt: number, times = Infinity) =>
        ended(() =>
          k.documents.preparePrint('a', {
            onProgress: ({ pagesRendered }) => {
              if (pagesRendered === failsAt && times-- > 0) throw new Error('bad progress');
            },
          }),
        );
      const failed = { ok: false, code: 'operation-failed', message: 'bad progress' };
      expect(await prepare(0)).toMatchObject(failed);
      expect(await prepare(1)).toMatchObject(failed);
      expect(log.staged).toEqual([]);
      await settle();
      expect((held(which, k) as { hosts?: number }).hosts).toBe(before.hosts);

      // Thrown once the printer has the PDF copy, it is a copy turned down: pictures are next.
      const stagePdf = vi.fn(async () => STAGED);
      k.updateSettings({ printer: { ...printer, stagePdf } });
      expect(await prepare(1)).toMatchObject(failed);
      expect(log.staged).toEqual([]);
      const pictures = await prepare(1, 1);
      expect(pictures).toMatchObject({ ok: true, value: { quality: { kind: 'images' } } });
      expect(stagePdf).toHaveBeenCalledTimes(2);
      expect(log.staged).toHaveLength(1);
    });

    test.each(['stage', 'stagePdf'] as const)(
      'tells the printer’s %s why it was cancelled',
      async (member) => {
        const heard: { aborted: boolean; signal: AbortSignal }[] = [];
        const waits = (_what: unknown, { signal }: { signal?: AbortSignal }) => {
          heard.push({ aborted: signal!.aborted, signal: signal! });
          return new Promise<never>((_, reject) => {
            if (signal!.aborted) reject(signal!.reason);
            signal!.addEventListener('abort', () => reject(signal!.reason));
          });
        };
        const k = await boot(which, { printer: { stage: waits, [member]: waits } });
        await open(k);
        const cancelled = async (reason?: unknown) => {
          const controller = new AbortController();
          const count = heard.length;
          const printing = ended(() => k.documents.print('a', { signal: controller.signal }));
          await vi.waitFor(() => expect(heard).toHaveLength(count + 1));
          expect(heard.at(-1)!.aborted).toBe(false);
          controller.abort(reason);
          return { printed: await printing, heard: heard.at(-1)!.signal.reason };
        };
        const mine = await cancelled(new TypeError('mine'));
        expect(mine.printed).toMatchObject({ code: 'operation-failed', message: 'mine' });
        expect(mine.heard).toBeInstanceOf(Error);
        expect(mine.heard).toMatchObject({ name: 'TypeError', message: 'mine' });
        expect((await cancelled('bored')).heard).toBe('bored');
        expect((await cancelled({ why: ['bored'] })).heard).toEqual({ why: ['bored'] });
        const plain = await cancelled();
        expect(plain.printed).toMatchObject({ code: 'operation-cancelled' });
        expect(plain.heard).toMatchObject({ name: 'AbortError' });
      },
    );

    test('cancelled before the printer has it still gives the printer the pages, and why', async () => {
      const reasons: unknown[] = [];
      let refuses = true;
      const k = await boot(which, {
        printer: {
          stage: async (_sheets, { signal }) => {
            reasons.push(signal!.aborted, (signal!.reason as Error).message);
            if (refuses) signal!.throwIfAborted();
            return STAGED;
          },
        },
      });
      await open(k);
      const prepare = () => {
        const controller = new AbortController();
        const { signal } = controller;
        const onProgress = ({ pagesRendered }: { pagesRendered: number }) => {
          if (pagesRendered === 1) controller.abort(new Error('mine'));
        };
        return ended(() => k.documents.preparePrint('a', { signal, onProgress }));
      };
      expect(await prepare()).toMatchObject({ code: 'operation-failed', message: 'mine' });
      refuses = false;
      expect(await prepare()).toMatchObject({ ok: true });
      expect(reasons).toEqual([true, 'mine', true, 'mine']);
    });

    test('that was got ready is over with its kernel, and still says how it would have printed', async () => {
      const { printer, log } = recordingPrinter();
      const k = await boot(which, {
        printer: {
          ...printer,
          stagePdf: async () => ({
            print: () => Promise.reject(new Error('no PDF viewer')),
            destroy: () => {},
          }),
        },
      });
      await open(k);
      const prepared = await k.documents.preparePrint();
      const unread = await k.documents.preparePrint();
      expect(prepared.quality).toEqual({ kind: 'pdf' });
      await prepared.print();
      await k.destroy();
      expect(log.destroyed).toBe(1);
      expect(prepared.quality).toEqual({ kind: 'images', dpi: 300 });
      expect(unread.quality).toEqual({ kind: 'pdf' });
      expect(() => prepared.destroy()).not.toThrow();
      expect(log.destroyed).toBe(1);
      expect(await ended(() => prepared.print())).toEqual({
        ok: false,
        code: 'invalid-input',
        message: 'this print was disposed',
      });
    });

    test('that failed and nobody awaited is an unhandled rejection, one time', async () => {
      const outOfPaper = () => Promise.reject(new Error('out of paper'));
      const k = await boot(which, {
        printer: { stage: async () => ({ print: outOfPaper, destroy: () => {} }) },
      });
      await open(k);
      const prepared = await k.documents.preparePrint();
      const unhandled: string[] = [];
      const listeners = process.listeners('unhandledRejection');
      process.removeAllListeners('unhandledRejection');
      process.on('unhandledRejection', (error) => unhandled.push((error as Error).message));
      try {
        void prepared.print();
        await settle();
        expect(unhandled).toEqual(['out of paper']);
        await ended(() => prepared.print());
        await settle();
        expect(unhandled).toHaveLength(1);
      } finally {
        process.removeAllListeners('unhandledRejection');
        for (const listener of listeners) process.on('unhandledRejection', listener);
      }
    });

    test.each([
      ['stage', 'after the kernel is gone'],
      ['stage', 'while the kernel goes'],
      ['stagePdf', 'after the kernel is gone'],
      ['stagePdf', 'while the kernel goes'],
    ] as const)('whose %s ends %s is got ready, and over', async (member, when) => {
      const errors = vi.spyOn(console, 'error').mockImplementation(() => {});
      const warnings = vi.spyOn(console, 'warn').mockImplementation(() => {});
      const destroy = vi.fn();
      let staged: (() => void) | undefined;
      const stages = () =>
        new Promise<typeof STAGED>((done) => (staged = () => done({ ...STAGED, destroy })));
      const k = await boot(which, { printer: { stage: stages, [member]: stages } });
      await open(k);
      const preparing = k.documents.preparePrint();
      await vi.waitFor(() => expect(staged).toBeDefined());
      const gone = k.destroy();
      if (when === 'after the kernel is gone') await gone;
      staged!();
      const prepared = await preparing;
      await gone;
      await settle();
      expect(prepared.quality).toMatchObject({ kind: member === 'stage' ? 'images' : 'pdf' });
      expect(prepared.pageCount).toBe(1);
      expect(destroy).toHaveBeenCalledTimes(1);
      prepared.destroy();
      expect(destroy).toHaveBeenCalledTimes(1);
      expect(await ended(() => prepared.print())).toMatchObject({ code: 'invalid-input' });
      expect(errors.mock.calls).toEqual([]);
      expect(warnings.mock.calls).toEqual([]);
    });

    test('keeps the printer it started with, behind a prop that got another one', async () => {
      const follow = createAppFunctionsFollower();
      const log: string[] = [];
      const inline = (name: string): HostPrinter => ({
        stage: async () => {
          log.push(`${name} pictures`);
          return STAGED;
        },
        stagePdf: async () => {
          log.push(`${name} pdf`);
          return { ...STAGED, print: () => Promise.reject(new Error('no PDF viewer')) };
        },
      });
      const k = await boot(which, { settings: follow({ printer: inline('first') }) });
      await open(k);
      const changed = vi.fn();
      k.onSettingsChanged(changed);
      const prepared = await k.documents.preparePrint();
      k.updateSettings(follow({ printer: inline('second') }));
      expect(changed).not.toHaveBeenCalled();
      await prepared.print();
      await k.documents.print();
      expect(log).toEqual(['first pdf', 'first pictures', 'second pdf', 'second pictures']);
    });
  });

  describe('a document at a URL', () => {
    const answer = () =>
      ({ ok: true, status: 200, arrayBuffer: async () => bytes.slice().buffer }) as never;

    test('downloads with the app’s fetch now, else the host’s', async () => {
      const host = vi.fn(async () => answer());
      const app = vi.fn(async () => answer());
      const k = await boot(which, { fetch: host as never, settings: { fetch: app as never } });
      const load = (id: string) =>
        k.documents.open({ kind: 'url', id, url: `https://a.test/${id}.pdf` });
      await load('a');
      expect(app).toHaveBeenCalledWith('https://a.test/a.pdf', { signal: expect.any(AbortSignal) });
      expect(host).not.toHaveBeenCalled();
      k.updateSettings({ fetch: null });
      await load('b');
      expect(app).toHaveBeenCalledTimes(1);
      expect(host).toHaveBeenCalledTimes(1);
      expect(k.documents.list().map(({ status }) => status)).toEqual(['ready', 'ready']);
    });

    test('stops when its tab closes, also when the app has another fetch by then', async () => {
      let signal: AbortSignal | undefined;
      const k = await boot(which, {
        settings: {
          fetch: ((_url: string, init: { signal: AbortSignal }) =>
            new Promise(() => (signal = init.signal))) as never,
        },
      });
      const opening = ended(() =>
        k.documents.open({ kind: 'url', id: 'a', url: 'https://a.test/a.pdf' }),
      );
      await vi.waitFor(() => expect(signal).toBeDefined());
      k.updateSettings({ fetch: null });
      await settle();
      expect(signal!.aborted).toBe(false);
      await k.documents.close('a');
      expect(signal!.aborted).toBe(true);
      expect(await opening).toMatchObject({ ok: false });
    });
  });

  test('a document the engine names tells its new id, and its scope goes on under it', async () => {
    const k = await boot(which);
    const heard: unknown[] = [];
    k.documents.onIdChanged((event) => heard.push(event));
    const opened = await k.documents.open(
      { kind: 'bytes', bytes: bytes.slice() } as never,
      {
        scope: ['*'],
      } as never,
    );
    const [tab] = k.documents.list();
    expect(tab).toMatchObject({ id: opened.document.id, status: 'ready' });
    expect(heard).toHaveLength(1);
    const { documentId, previousDocumentId } = heard[0] as Record<string, string>;
    expect(documentId).toBe(tab!.id);
    expect(previousDocumentId).not.toBe(documentId);
    await k.capability(MetadataToken, documentId).update({ title: 'x' });
    expect(k.documents.get(documentId)).toMatchObject({ hasUnsavedChanges: true });
    expect(k.documents.get(previousDocumentId!)).toBeNull();
    expect(k.tryCapability(MetadataToken, previousDocumentId)).toBeNull();
  });

  test('a save that is still going when the kernel goes ends without an error of the bridge’s', async () => {
    const errors = vi.spyOn(console, 'error').mockImplementation(() => {});
    let finish!: () => void;
    let picked!: (file: File) => void;
    const k = await boot(which, {
      settings: {
        saveFile: () => new Promise<void>((done) => (finish = done)),
        pickFile: () => new Promise((done) => (picked = done)),
      },
    });
    const platform = k.capability(PlatformToken);
    void platform.saveFile(CONTRACT(), { kind: 'pages' }).catch(() => {});
    void platform.pickFile({ kind: 'pages' }).catch(() => {});
    await k.destroy();
    kernel = undefined;
    finish();
    picked(CONTRACT());
    await settle();
    expect(errors).not.toHaveBeenCalled();
  });
});

type Sheet = { image: Blob; widthPt: number; heightPt: number };
const STAGED = { print: async () => {}, destroy: () => {} };

/** A printer that needs a tap and logs what it is asked. */
function recordingPrinter() {
  const log = { staged: [] as { sheets: Sheet[]; name: string }[], printed: 0, destroyed: 0 };
  const printer: HostPrinter = {
    needsTap: true,
    stage: async (sheets, { name }) => {
      log.staged.push({ sheets: [...sheets], name });
      return {
        print: async () => void (log.printed += 1),
        destroy: () => void (log.destroyed += 1),
      };
    },
  };
  return { printer, log };
}

/** Click page 1 of document `a` at (100, 100) with `tool`; `first` runs once it is active. */
async function clickWith<T>(k: Kernel, tool: string, page: unknown, first: () => Promise<T>) {
  const hub = k.capability(InteractionToken, 'a');
  hub.activateTool(tool);
  const result = await first();
  const point = { x: 100, y: 100 };
  for (const phase of ['down', 'up'] as const) {
    hub.dispatchPointer({
      phase,
      viewport: point,
      page: { ref: page, point },
      button: 0,
      buttons: phase === 'down' ? 1 : 0,
      modifiers: { shift: false, alt: false, ctrl: false, meta: false },
      pointerType: 'mouse',
      pointerId: 1,
    } as never);
  }
  return result;
}
