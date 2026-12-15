/**
 * Upstream `packages/plugin/signature/test/finish.integration.test.ts` (#1227), the cases of
 * "an engine that answers as a worker does, each answer in a task of its own" and "the read of
 * the form that follows a signing", on the Rust signature, form and history plugins over a real
 * engine. A signing resolves once the signature and form reads of the version it made have
 * landed; a close or a cancel after the seal ends that wait and keeps the result; a listener that
 * closes the document as the seal is confirmed gets the confirmed signature. The cases, the
 * engine proxies and the assertions are upstream's. Three things differ, none in what is
 * asserted: a raw key crosses as a plain port (its `CryptoKey` does not), a timestamp authority
 * as `{ kind, sign }`, and the Rust kernel hands what goes wrong to `console.error`, not to
 * `createKernel`'s `report`, so "nothing is reported" reads `console.error`. The host calendar
 * the upstream boot passes is left out: these cases read no date.
 */
import {
  buildDetachedCms,
  createTestCertificateAuthority,
  createTestSigner,
  createTestTimestampAuthority,
  profileFor,
  type TestSigner,
} from '@embedpdf/core-signature';
import { createLocalEngine } from '@embedpdf/engine';
import { BANDS_PNG, BARE_PAGE_FIXTURE_PDF } from '@embedpdf/engine-core/conformance';
import type { FormFieldRef, PageRef } from '@embedpdf/engine-core/runtime';
import { FormToken } from '@embedpdf/plugin-form/contract/host';
import { SignatureToken } from '@embedpdf/plugin-signature';
import { afterAll, afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';

import { WasmKernel, set_host_bytes_source, set_host_release } from '../wasm-node/epdf_web.js';
import {
  annotationPlugin,
  createKernel,
  formPlugin,
  historyPlugin,
  interactionPlugin,
  setWasmKernel,
  signaturePlugin,
} from '../src';
import { hostBytes, releaseHost } from '../src/engine-bridge';

type LocalEngine = Awaited<ReturnType<typeof createLocalEngine>>;
// The capabilities as the proxy hands them over: upstream's contracts, loosely typed here.
type Capability = Record<string, (...args: any[]) => any>;

let engine: LocalEngine;
let dana: TestSigner;
/** One person's form, with no groups. */
let plain: Uint8Array;
/** A form two people sign, with no groups: each has a name and a signature field. */
let pair: Uint8Array;
/** What reached `console.error`: the Rust kernel's report. */
let reports: unknown[][];

const ref = (name: string): FormFieldRef => ({ kind: 'fqn', name });
const DANA = { userId: 'u_381', displayName: 'Dana Smith', email: 'dana@fernquill.example' };

/** A raw key as a plain port: its `CryptoKey` does not cross. */
const plainPort = (signer: TestSigner) => ({
  kind: signer.kind,
  algorithm: signer.algorithm,
  hash: signer.hash,
  certificateChain: signer.certificateChain,
  sign: signer.sign,
});

/** A form on one bare page, built with the engine as its author. */
async function build(
  fields: (page: PageRef) => readonly Record<string, unknown>[],
): Promise<Uint8Array> {
  const author = await engine.open(
    { kind: 'bytes', id: `author-${Math.random()}`, bytes: BARE_PAGE_FIXTURE_PDF.slice() },
    { scope: ['*'] },
  );
  try {
    const page = (await author.pages.list()).pages[0]!.ref;
    for (const field of fields(page)) await author.forms.create(field as never);
    return await author.download();
  } finally {
    await author.close();
  }
}

beforeAll(async () => {
  setWasmKernel(WasmKernel);
  set_host_bytes_source(hostBytes);
  set_host_release(releaseHost);
  engine = await createLocalEngine({ runtime: { prefer: 'wasm' } });
  dana = await createTestSigner({ commonName: 'Dana Smith' });
  const box = (page: PageRef, x: number, y: number, width = 160, height = 22) => ({
    widgets: [{ page, rect: { x, y, width, height } }],
  });
  plain = await build((page) => [
    { kind: 'text', name: 'name', purpose: 'name', required: true, ...box(page, 20, 20) },
    { kind: 'text', name: 'date', purpose: 'date-signed', readOnly: true, ...box(page, 20, 50) },
    // Left empty by the signer.
    { kind: 'text', name: 'notes', ...box(page, 20, 80) },
    { kind: 'checkbox', name: 'agree', ...box(page, 20, 110, 16, 16) },
    // Not required: `finish()` still asks for its mark.
    { kind: 'signature', name: 'sig', ...box(page, 20, 140, 150, 50) },
  ]);
  pair = await build((page) => [
    { kind: 'text', name: 'first.name', required: true, ...box(page, 20, 20) },
    { kind: 'signature', name: 'first.sig', ...box(page, 20, 140, 150, 50) },
    { kind: 'text', name: 'second.name', ...box(page, 220, 20) },
    { kind: 'signature', name: 'second.sig', ...box(page, 220, 140, 150, 50) },
  ]);
}, 60_000);
afterAll(async () => {
  await engine.destroy();
});
beforeEach(() => {
  reports = [];
  vi.spyOn(console, 'error').mockImplementation((...args: unknown[]) => {
    reports.push(args);
  });
});
afterEach(() => {
  vi.restoreAllMocks();
});

interface BootOptions {
  readonly identity?: Record<string, string>;
  readonly config?: Record<string, unknown>;
  /**
   * Whether each answer of the engine arrives in a task of its own, as a worker's does
   * ({@link answeringInTasks}).
   */
  readonly answersInTasks?: boolean;
}

const isThenable = (value: unknown): value is PromiseLike<unknown> =>
  value !== null &&
  (typeof value === 'object' || typeof value === 'function') &&
  typeof (value as { then?: unknown }).then === 'function';

/**
 * The document as an engine in a worker answers it: each answer arrives in a task of its own,
 * in the order the engine gave them. The engine of this suite runs in the test's own thread and
 * answers within a task, so a read that an event starts lands before the call that awaited the
 * event's write has gone on. With a worker that read takes another round trip, and the call
 * goes on first. Events are published as the engine publishes them; `abort()` is kept.
 */
function answeringInTasks<Handle extends object>(handle: Handle): Handle {
  const wrapped = new WeakMap<object, object>();
  const later = <Value>(pending: PromiseLike<Value>): Promise<Value> => {
    const answered = new Promise<Value>((resolve, reject) => {
      pending.then(
        (value) => setTimeout(() => resolve(value), 0),
        (error: unknown) => setTimeout(() => reject(error), 0),
      );
    });
    const { abort } = pending as { abort?: (reason?: unknown) => void };
    if (typeof abort === 'function') {
      Object.defineProperty(answered, 'abort', {
        value: (reason?: unknown) => abort.call(pending, reason),
      });
    }
    return answered;
  };
  const wrap = (value: unknown, owner: object): unknown => {
    if (typeof value === 'function') {
      const call = value as (...args: unknown[]) => unknown;
      return (...args: unknown[]) => {
        const result = call.apply(owner, args);
        return isThenable(result) ? later(result) : wrap(result, owner);
      };
    }
    const service =
      value !== null &&
      typeof value === 'object' &&
      !isThenable(value) &&
      !ArrayBuffer.isView(value) &&
      !(value instanceof ArrayBuffer) &&
      !Array.isArray(value);
    return service ? proxyOf(value) : value;
  };
  const proxyOf = (target: object): object => {
    let proxy = wrapped.get(target);
    if (!proxy) {
      proxy = new Proxy(target, {
        get: (inner, prop) => wrap(Reflect.get(inner, prop, inner), inner),
      });
      wrapped.set(target, proxy);
    }
    return proxy;
  };
  return proxyOf(handle) as Handle;
}

async function boot(bytes: Uint8Array, options: BootOptions = {}) {
  /**
   * Set to hold the answer to every read of the whole form from then on, until it is released:
   * `asked` resolves when the first such read is asked for.
   */
  let failNextRead = false;
  const formReads: { held: { release: Promise<void>; asked(): void } | null } = { held: null };
  /** The document's form service, whose `list()` answers once a hold on it is released. */
  const holding = <Service extends object>(service: Service): Service =>
    new Proxy(service, {
      get(target, prop) {
        const value = Reflect.get(target, prop, target) as unknown;
        if (typeof value !== 'function') return value;
        const call = value as (...args: unknown[]) => unknown;
        if (prop !== 'list') return call.bind(target);
        return (...args: unknown[]) => {
          if (failNextRead) {
            failNextRead = false;
            return Promise.reject(new Error('form unavailable'));
          }
          const { held } = formReads;
          if (!held) return call.apply(target, args);
          held.asked();
          return held.release.then(() => call.apply(target, args));
        };
      },
    });
  /** Every `doc.signatures` call the plugins made, by name. */
  const signatureCalls: string[] = [];
  const recording = <Service extends object>(service: Service): Service =>
    new Proxy(service, {
      get(target, prop) {
        const value = Reflect.get(target, prop, target) as unknown;
        if (typeof value !== 'function') return value;
        return (...args: unknown[]) => {
          signatureCalls.push(String(prop));
          return (value as (...args: unknown[]) => unknown).apply(target, args);
        };
      },
    });
  /** The document as the plugins get it, its form's reads held when the test says so. */
  const flaky = <Handle extends object>(handle: Handle): Handle =>
    new Proxy(handle, {
      get(target, prop) {
        const value = Reflect.get(target, prop, target) as unknown;
        if (prop === 'forms') return holding(value as object);
        if (prop === 'signatures') return recording(value as object);
        if (typeof value !== 'function') return value;
        const call = value as (...args: unknown[]) => unknown;
        // A handle with a call's facts is the same document.
        if (prop === 'with')
          return (...args: unknown[]) => flaky(call.apply(target, args) as object);
        return call.bind(target);
      },
    });
  const capturing = new Proxy(engine, {
    get(target, prop) {
      if (prop === 'open') {
        return async (...args: Parameters<LocalEngine['open']>) => {
          const opened = await target.open(...args);
          return flaky(options.answersInTasks ? answeringInTasks(opened) : opened);
        };
      }
      const value = Reflect.get(target, prop, target) as unknown;
      return typeof value === 'function' ? (value as () => unknown).bind(target) : value;
    },
  });
  const kernel = createKernel({
    engine: capturing,
    plugins: [
      interactionPlugin(),
      annotationPlugin(),
      formPlugin(),
      historyPlugin(),
      signaturePlugin({ mode: 'finish', ...options.config } as never),
    ],
  });
  await kernel.start();
  const id = `finish-${Math.random()}`;
  await kernel.documents.open({ kind: 'bytes', id, bytes: bytes.slice() }, {
    scope: ['*'],
    identity: options.identity ?? {},
  } as never);
  const form = kernel.capability(FormToken, id) as unknown as Capability;
  const signature = kernel.capability(SignatureToken, id) as unknown as Capability;
  await form.refresh();
  await signature.refresh();
  return {
    kernel,
    form,
    signature,
    signatureCalls,
    failNextFormRead: () => {
      failNextRead = true;
    },
    /**
     * Hold the answer to every read of the whole form from now on. Resolves how to wait for the
     * first such read to be asked for, and how to let them all answer.
     */
    holdFormReads: (): { asked: Promise<void>; release(): void } => {
      let release!: () => void;
      let asked!: () => void;
      const reached = new Promise<void>((resolve) => (asked = resolve));
      formReads.held = { release: new Promise<void>((resolve) => (release = resolve)), asked };
      return {
        asked: reached,
        release: () => {
          formReads.held = null;
          release();
        },
      };
    },
    close: () => kernel.documents.close(id),
    /** Close the session, once the judgement a signing started has ended. */
    destroy: async () => {
      if (signature.listSignatures().length > 0) await signature.validate().catch(() => undefined);
      await kernel.destroy();
    },
  };
}

/** Each field's lock, by name: whether a signature locked it. */
const lockedOf = (session: Awaited<ReturnType<typeof boot>>): Record<string, boolean> =>
  Object.fromEntries(
    (session.form.list() as { name: string; lockedBy: unknown }[]).map(
      (field) => [field.name, field.lockedBy !== null] as const,
    ),
  );

/** Let `count` tasks pass: an answer that arrives in a task of its own has arrived by then. */
const tasks = async (count: number): Promise<void> => {
  for (let passed = 0; passed < count; passed += 1) {
    await new Promise((resolve) => setTimeout(resolve, 0));
  }
};

describe('an engine that answers as a worker does, each answer in a task of its own', () => {
  const ALL = { action: 'all' as const, fields: [] };
  const prepared = async () => {
    const session = await boot(plain, {
      identity: DANA,
      config: { signingKey: plainPort(dana) },
      answersInTasks: true,
    });
    await session.form.prefill();
    await session.signature.placeMark({ source: BANDS_PNG }, { field: ref('sig') });
    return { session };
  };

  it('returns the confirmed signature when onSigned closes the document immediately', async () => {
    const { session } = await prepared();
    try {
      let closing: Promise<unknown> | undefined;
      const fields: string[] = [];
      session.signature.onSigned(({ result }: { result: { signature: { fieldName: string } } }) => {
        fields.push(result.signature.fieldName);
        closing = session.close();
      });
      const result = await session.signature.sign({ field: ref('sig') });
      await closing;
      expect(result.signature.signed).toBe(true);
      expect(fields).toEqual(['sig']);
      expect(reports).toEqual([]);
    } finally {
      await session.kernel.destroy();
    }
  });

  it('a close during the second seal can only return that signing’s confirmation', async () => {
    const session = await boot(pair, {
      identity: DANA,
      config: { signingKey: plainPort(dana) },
      answersInTasks: true,
    });
    try {
      const { signature } = session;
      const first = await signature.sign({ field: ref('first.sig') });
      const parked = await signature.prepareSignature({ field: ref('second.sig') });
      const cms = await buildDetachedCms({
        digest: parked.digest,
        hash: parked.algorithm,
        profile: profileFor('ETSI.CAdES.detached'),
        signer: dana,
      });
      let closing: Promise<unknown> | undefined;
      signature.onSigned(() => {
        closing = session.close();
      });
      const second = await signature.completeSignature(parked.signingId, cms);
      expect(closing).toBeDefined();
      await closing;
      expect(second.signature.fieldName).toBe('second.sig');
      expect(second.version).not.toEqual(first.version);
      expect(reports).toEqual([]);
    } finally {
      await session.kernel.destroy();
    }
  });

  it('keeps the seal when the form read fails and recovers on refresh', async () => {
    const { session } = await prepared();
    try {
      const { form, signature } = session;
      let loads = 0;
      form.onResynced(() => loads++);
      signature.onSigned(session.failNextFormRead);
      const result = await signature.sign({ field: ref('sig'), lock: ALL });
      expect(result.signature.signed).toBe(true);
      expect(signature.isBusy()).toBe(false);
      expect(form.getStatus()).toBe('error');
      expect(lockedOf(session).name).toBe(false);
      expect(loads).toBe(0);
      await form.refresh();
      expect(form.getStatus()).toBe('ready');
      expect(lockedOf(session).name).toBe(true);
      expect(loads).toBe(1);
    } finally {
      await session.destroy();
    }
  });

  it('returns the timestamp field when its onSigned listener aborts the call', async () => {
    const authority = await createTestCertificateAuthority();
    const timestampAuthority = await createTestTimestampAuthority();
    const session = await boot(plain, {
      identity: DANA,
      answersInTasks: true,
      config: {
        signingKey: plainPort(await authority.issueSigner({ commonName: 'Dana' })),
        timestampAuthority: { kind: 'cms', sign: timestampAuthority.sign },
        trust: {
          anchors: async () => [authority.certificate],
          timestampAnchors: async () => [timestampAuthority.certificate],
        },
      },
    });
    try {
      const { signature } = session;
      const cancel = new AbortController();
      const kinds: string[] = [];
      signature.onSigned(({ result }: { result: { signature: { kind: string } } }) => {
        kinds.push(result.signature.kind);
        if (result.signature.kind === 'timestamp') cancel.abort();
      });
      await signature.sign({ field: ref('sig') });
      signature.updateSettings({ revocation: authority.revocation, documentTimestamp: true });
      const added = await signature.addValidationInfo(undefined, { signal: cancel.signal });
      expect(kinds).toEqual(['signature', 'timestamp']);
      expect(cancel.signal.aborted).toBe(true);
      await signature.refresh();
      expect(added.documentTimestamp).toEqual(
        (signature.listSignatures() as { kind: string; field: unknown }[]).find(
          (s) => s.kind === 'timestamp',
        )!.field,
      );
    } finally {
      await session.destroy();
    }
  });

  it('finish() resolves once the form shows what the signature locked', async () => {
    const { session } = await prepared();
    try {
      const { form, signature } = session;
      const finished = await signature.finish();
      // Read in the turn the call resolved in: nothing has waited for anything since.
      const locked = lockedOf(session);
      const mayFill = form.canFill(ref('name'));
      expect(finished.status).toBe('signed');
      expect(locked).toEqual({ name: true, date: true, notes: false, agree: false, sig: false });
      expect(mayFill).toBe(false);
    } finally {
      await session.destroy();
    }
  });

  it('sign() resolves once the form shows what the signature locked', async () => {
    const { session } = await prepared();
    try {
      const { signature } = session;
      const result = await signature.sign({ field: ref('sig'), lock: ALL });
      const locked = lockedOf(session);
      expect(result.signature.signed).toBe(true);
      expect(locked).toMatchObject({ name: true, date: true, notes: true, agree: true });
    } finally {
      await session.destroy();
    }
  });

  it('completeSignature() resolves once the form shows what the signature locked', async () => {
    const { session } = await prepared();
    try {
      const { signature } = session;
      const parked = await signature.prepareSignature({ field: ref('sig'), lock: ALL });
      const cms = await buildDetachedCms({
        digest: parked.digest,
        hash: parked.algorithm,
        profile: profileFor('ETSI.CAdES.detached'),
        signer: dana,
      });
      const result = await signature.completeSignature(parked.signingId, cms);
      const locked = lockedOf(session);
      expect(result.signature.signed).toBe(true);
      expect(locked).toMatchObject({ name: true, date: true, notes: true, agree: true });
    } finally {
      await session.destroy();
    }
  });

  it('a document timestamp is listed, as a signature and as a field, once the call that added it resolves', async () => {
    const authority = await createTestCertificateAuthority();
    const signer = await authority.issueSigner({ commonName: 'Dana Smith' });
    const timestampAuthority = await createTestTimestampAuthority();
    const session = await boot(plain, {
      identity: DANA,
      answersInTasks: true,
      config: {
        mode: 'sign',
        signingKey: plainPort(signer),
        timestampAuthority: { kind: 'cms', sign: timestampAuthority.sign },
        revocation: authority.revocation,
        documentTimestamp: true,
        trust: {
          anchors: async () => [authority.certificate],
          timestampAnchors: async () => [timestampAuthority.certificate],
        },
      },
    });
    try {
      const { form, signature } = session;
      const result = await signature.sign({ field: ref('sig') });
      const signatures = (signature.listSignatures() as { fieldName: string; kind: string }[]).map(
        (each) => [each.fieldName, each.kind],
      );
      const fields = (form.list() as { name: string; kind: string }[]).filter(
        (field) => field.kind === 'signature',
      );
      expect(result.validationInfoError).toBeNull();
      expect(result.validationInfo!.documentTimestamp).not.toBeNull();
      expect(signatures).toEqual([
        ['sig', 'signature'],
        ['Timestamp1', 'timestamp'],
      ]);
      expect(fields.map((field) => field.name)).toEqual(['sig', 'Timestamp1']);
    } finally {
      await session.destroy();
    }
  });
});

// Not upstream's: `sync/signatures.ts:82-83`, which no upstream test or vector reaches
// (`results/CU-C3-coverage-gaps.txt`). A completion of a signing that is being completed is
// refused before it reaches the engine; the first one seals.
describe('a second completion of a signing that is being completed', () => {
  it('is refused conflict, and the first one seals', async () => {
    const session = await boot(plain, {
      identity: DANA,
      config: { signingKey: plainPort(dana) },
      answersInTasks: true,
    });
    try {
      const { signature } = session;
      const parked = await signature.prepareSignature({ field: ref('sig') });
      const cms = await buildDetachedCms({
        digest: parked.digest,
        hash: parked.algorithm,
        profile: profileFor('ETSI.CAdES.detached'),
        signer: dana,
      });
      const first = signature.completeSignature(parked.signingId, cms);
      const second = signature.completeSignature(parked.signingId, cms);
      await expect(second).rejects.toMatchObject({
        name: 'PluginError',
        code: 'conflict',
        message: 'this signing is being completed',
      });
      expect((await first).signature.signed).toBe(true);
      expect(reports).toEqual([]);
    } finally {
      await session.destroy();
    }
  });
});

// Not upstream's: `sync/signatures.ts:76-79`, which no upstream test or vector reaches. A caller
// that cancelled before the seal gets operation-cancelled, the signing stays parked, and a second
// completion without the signal seals it.
describe('a completion whose caller already cancelled', () => {
  it('is refused before the seal, and the signing stays parked', async () => {
    const session = await boot(plain, {
      identity: DANA,
      config: { signingKey: plainPort(dana) },
      answersInTasks: true,
    });
    try {
      const { signature } = session;
      const parked = await signature.prepareSignature({ field: ref('sig') });
      const cms = await buildDetachedCms({
        digest: parked.digest,
        hash: parked.algorithm,
        profile: profileFor('ETSI.CAdES.detached'),
        signer: dana,
      });
      const cancel = new AbortController();
      cancel.abort();
      await expect(
        signature.completeSignature(parked.signingId, cms, { signal: cancel.signal }),
      ).rejects.toMatchObject({ name: 'PluginError', code: 'operation-cancelled' });
      expect(signature.getPending()?.signingId).toBe(parked.signingId);
      expect((await signature.completeSignature(parked.signingId, cms)).signature.signed).toBe(
        true,
      );
      expect(reports).toEqual([]);
    } finally {
      await session.destroy();
    }
  });
});

// Not upstream's tests; upstream's behaviour. Each of these waits for `import('@embedpdf/core-signature')`
// before it asks the engine for anything, so a caller that cancels in the turn it made the call in
// is heard there. The Rust plugin has no such import: it gives the turn up for its caller's signal.
describe('a caller that cancels in the turn it made the call in', () => {
  const CANCELLED = { name: 'PluginError', code: 'operation-cancelled' };

  for (const answersInTasks of [true, false]) {
    it(`completeSignature() seals nothing, and the signing stays parked (answersInTasks: ${answersInTasks})`, async () => {
      const session = await boot(plain, {
        identity: DANA,
        config: { signingKey: plainPort(dana) },
        answersInTasks,
      });
      try {
        const { signature, signatureCalls } = session;
        const parked = await signature.prepareSignature({ field: ref('sig') });
        const cms = await buildDetachedCms({
          digest: parked.digest,
          hash: parked.algorithm,
          profile: profileFor('ETSI.CAdES.detached'),
          signer: dana,
        });
        const signed = vi.fn();
        signature.onSigned(signed);
        for (const cancelling of [
          // In the same synchronous run, and from a microtask of it.
          (cancel: AbortController) => cancel.abort(),
          (cancel: AbortController) => void Promise.resolve().then(() => cancel.abort()),
        ]) {
          const cancel = new AbortController();
          const completing = signature.completeSignature(parked.signingId, cms, {
            signal: cancel.signal,
          });
          cancelling(cancel);
          await expect(completing).rejects.toMatchObject(CANCELLED);
          await tasks(3);
          expect(signatureCalls).not.toContain('complete');
          expect(signature.getPending()?.signingId).toBe(parked.signingId);
          expect(signature.isBusy()).toBe(false);
        }
        expect(signed).not.toHaveBeenCalled();
        const signal = new AbortController().signal;
        const sealed = await signature.completeSignature(parked.signingId, cms, { signal });
        expect(sealed.signature.signed).toBe(true);
        expect(signature.getPending()).toBeNull();
        expect(reports).toEqual([]);
      } finally {
        await session.destroy();
      }
    });
  }

  it('sign() writes no typed text and prepares nothing', async () => {
    const session = await boot(plain, {
      identity: DANA,
      config: { mode: 'sign', signingKey: plainPort(dana) },
    });
    try {
      const { form, signature, signatureCalls } = session;
      form.draftText(ref('name'), 'Dana Jones');
      const cancel = new AbortController();
      const signing = signature.sign({ field: ref('sig') }, { signal: cancel.signal });
      cancel.abort();
      await expect(signing).rejects.toMatchObject(CANCELLED);
      await tasks(3);
      expect(signatureCalls).not.toContain('prepare');
      await form.refresh();
      const name = (form.list() as { name: string; valueEntry: { kind: string } }[]).find(
        (field) => field.name === 'name',
      );
      expect(name!.valueEntry.kind).toBe('none');
      expect(reports).toEqual([]);
      const { signature: sealed } = await signature.sign(
        { field: ref('sig') },
        { signal: new AbortController().signal },
      );
      expect(sealed.signed).toBe(true);
    } finally {
      await session.destroy();
    }
  });

  it('addValidationInfo() stores nothing', async () => {
    const authority = await createTestCertificateAuthority();
    const timestampAuthority = await createTestTimestampAuthority();
    const session = await boot(plain, {
      identity: DANA,
      config: {
        signingKey: plainPort(await authority.issueSigner({ commonName: 'Dana' })),
        timestampAuthority: { kind: 'cms', sign: timestampAuthority.sign },
        trust: {
          anchors: async () => [authority.certificate],
          timestampAnchors: async () => [timestampAuthority.certificate],
        },
      },
    });
    try {
      const { signature, signatureCalls } = session;
      await signature.sign({ field: ref('sig') });
      signature.updateSettings({ revocation: authority.revocation });
      const cancel = new AbortController();
      const adding = signature.addValidationInfo(undefined, { signal: cancel.signal });
      cancel.abort();
      await expect(adding).rejects.toMatchObject(CANCELLED);
      await tasks(20);
      expect(signatureCalls).not.toContain('addValidationInfo');
      const { added } = await signature.addValidationInfo(undefined, {
        signal: new AbortController().signal,
      });
      expect(added.certificates).toBeGreaterThan(0);
      expect(reports).toEqual([]);
    } finally {
      await session.destroy();
    }
  });
});

// Not upstream's tests; upstream's behaviour. The document closes while the call has given its
// turn up: the call is told so, not that the engine has no signatures.
describe('a document that closes in the turn a signing was asked for', () => {
  const CLOSED = { name: 'PluginError', code: 'instance-closed' };

  for (const answersInTasks of [true, false]) {
    it(`completeSignature() is refused instance-closed (answersInTasks: ${answersInTasks})`, async () => {
      const session = await boot(plain, {
        identity: DANA,
        config: { signingKey: plainPort(dana) },
        answersInTasks,
      });
      try {
        const { signature } = session;
        const parked = await signature.prepareSignature({ field: ref('sig') });
        const cms = await buildDetachedCms({
          digest: parked.digest,
          hash: parked.algorithm,
          profile: profileFor('ETSI.CAdES.detached'),
          signer: dana,
        });
        const completing = signature.completeSignature(parked.signingId, cms);
        const closing = session.close();
        await expect(completing).rejects.toMatchObject(CLOSED);
        await closing;
        expect(reports).toEqual([]);
      } finally {
        await session.kernel.destroy();
      }
    });

    it(`sign() is refused instance-closed (answersInTasks: ${answersInTasks})`, async () => {
      const session = await boot(plain, {
        identity: DANA,
        config: { mode: 'sign', signingKey: plainPort(dana) },
        answersInTasks,
      });
      try {
        const { signature } = session;
        const signing = signature.sign({ field: ref('sig') });
        const closing = session.close();
        await expect(signing).rejects.toMatchObject(CLOSED);
        await closing;
        expect(reports).toEqual([]);
      } finally {
        await session.kernel.destroy();
      }
    });
  }
});

describe('the read of the form that follows a signing', () => {
  /** A session about to finish, whose form reads are held from the moment the signing is sealed. */
  const sealing = async () => {
    const session = await boot(plain, { identity: DANA, config: { signingKey: plainPort(dana) } });
    await session.form.prefill();
    await session.signature.placeMark({ source: BANDS_PNG }, { field: ref('sig') });
    let held: ReturnType<typeof session.holdFormReads> | null = null;
    const asked = new Promise<void>((resolve) => {
      session.signature.onSigned(() => {
        held = session.holdFormReads();
        void held.asked.then(resolve);
      });
    });
    return {
      session,
      /** The form is being read again, and the signing's answer has reached the plugin. */
      reading: async () => {
        await asked;
        await tasks(3);
      },
      release: () => held?.release(),
    };
  };
  const LOCKED = { name: true, date: true, notes: false, agree: false, sig: false };
  const OPEN = { name: false, date: false, notes: false, agree: false, sig: false };

  it('finish() waits for it, however long it takes', async () => {
    const { session, reading, release } = await sealing();
    try {
      let resolved = false;
      const finishing = session.signature.finish().then((finished: { status: string }) => {
        resolved = true;
        return finished;
      });
      await reading();
      // Sealed, and the form not read yet: the call hasn't resolved to a form that shows no lock.
      expect(session.signature.listSignatures()[0]!.signed).toBe(true);
      expect(lockedOf(session)).toEqual(OPEN);
      expect(resolved).toBe(false);
      expect(session.signature.isBusy()).toBe(true);
      release();
      expect((await finishing).status).toBe('signed');
      expect(lockedOf(session)).toEqual(LOCKED);
      expect(session.signature.isBusy()).toBe(false);
    } finally {
      await session.destroy();
    }
  });

  it('a document that closes meanwhile ends the wait: finish() resolves signed, and nothing is reported', async () => {
    const { session, reading, release } = await sealing();
    try {
      const finishing = session.signature.finish();
      await reading();
      await session.close();
      // The read is still held: only the close ended the wait.
      expect((await finishing).status).toBe('signed');
      expect(reports).toEqual([]);
    } finally {
      release();
      await session.kernel.destroy();
    }
  });

  it('a caller that cancels meanwhile ends the wait: the signing is done, and finish() resolves signed', async () => {
    const { session, reading, release } = await sealing();
    try {
      const cancel = new AbortController();
      const finishing = session.signature.finish({ signal: cancel.signal });
      await reading();
      cancel.abort();
      expect((await finishing).status).toBe('signed');
      // Nothing waited for the read: the form shows the locks once it lands.
      expect(lockedOf(session)).toEqual(OPEN);
      release();
      await session.form.whenSynced();
      expect(lockedOf(session)).toEqual(LOCKED);
      expect(reports).toEqual([]);
    } finally {
      release();
      await session.destroy();
    }
  });
});
