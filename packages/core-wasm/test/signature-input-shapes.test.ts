/**
 * What a signing limits and who it names, in `sign()`, `prepareSignature()` and `finish()`,
 * however the input carries it: a signature can't be made again with a limit it lost. Run
 * through the real kernel and bridge over the TypeScript local engine; upstream's kernel
 * answers the same, but for the one case that says so.
 */
import { afterAll, afterEach, beforeAll, describe, expect, test } from 'vitest';
import {
  createTestSigner,
  createTestTimestampAuthority,
  type TestSigner,
} from '@embedpdf/core-signature';
import { createLocalEngine } from '@embedpdf/engine';
import { BANDS_PNG, BARE_PAGE_FIXTURE_PDF } from '@embedpdf/engine-core/conformance';
import type { PageRef } from '@embedpdf/engine-core/runtime';
import { FormToken } from '@embedpdf/plugin-form/contract/host';
import { SignatureToken } from '@embedpdf/plugin-signature';

import { WasmKernel, set_host_bytes_source, set_host_release } from '../wasm-node/epdf_web.js';
import { hostBytes, releaseHost } from '../src/engine-bridge';
import {
  annotationPlugin,
  createKernel,
  formPlugin,
  interactionPlugin,
  setWasmKernel,
  signaturePlugin,
} from '../src';

// The capabilities as the proxy hands them over: upstream's contracts, loosely typed here.
type Capability = Record<string, (...args: any[]) => any>;
type Members = Record<string, unknown>;

const FIELD = { kind: 'fqn', name: 'sig' } as const;
const ALL = { action: 'all', fields: [] } as const;
const MAY_SIGN = [
  'doc.open',
  'doc.render',
  'doc.annotate.read',
  'doc.forms.read',
  'doc.forms.fill',
  'doc.sign',
];

let engine: Awaited<ReturnType<typeof createLocalEngine>>;
let dana: TestSigner;
let form: Uint8Array;
const kernels: { destroy(): Promise<void> }[] = [];

beforeAll(async () => {
  setWasmKernel(WasmKernel);
  set_host_bytes_source(hostBytes);
  set_host_release(releaseHost);
  engine = await createLocalEngine({ runtime: { prefer: 'wasm' } });
  dana = await createTestSigner({ commonName: 'Dana Smith' });
  const author = await engine.open(
    { kind: 'bytes', id: 'author', bytes: BARE_PAGE_FIXTURE_PDF.slice() },
    { scope: ['*'] },
  );
  const page = (await author.pages.list()).pages[0]!.ref;
  const at = (box: PageRef, y: number) => ({
    widgets: [{ page: box, rect: { x: 20, y, width: 150, height: 30 } }],
  });
  for (const field of [
    { kind: 'text', name: 'name', ...at(page, 20) },
    { kind: 'text', name: 'other', ...at(page, 70) },
    { kind: 'signature', name: 'sig', ...at(page, 140) },
  ]) {
    await author.forms.create(field as never);
  }
  form = await author.download();
  await author.close();
}, 60_000);
afterAll(async () => {
  await engine.destroy();
});
afterEach(async () => {
  for (const kernel of kernels.splice(0)) await kernel.destroy();
});

/** A raw key as a plain port: its `CryptoKey` does not cross. */
const key = () => ({
  kind: dana.kind,
  algorithm: dana.algorithm,
  hash: dana.hash,
  certificateChain: dana.certificateChain,
  sign: dana.sign,
});

let opened = 0;
async function boot(scope: readonly string[] = ['*'], config: Members = { signingKey: key() }) {
  /** What the engine was asked to prepare. */
  const prepares: Members[] = [];
  const wrap = <Target extends object>(target: Target, own: (prop: string | symbol) => unknown) =>
    new Proxy(target, {
      get(_, prop) {
        const given = own(prop);
        if (given !== undefined) return given;
        const value = Reflect.get(target, prop, target) as unknown;
        return typeof value === 'function' ? (value as () => unknown).bind(target) : value;
      },
    });
  const handleOf = (handle: Members): Members =>
    wrap(handle, (prop) => {
      if (prop === 'with') {
        return (...args: unknown[]) =>
          handleOf((handle.with as (...args: unknown[]) => Members)(...args));
      }
      if (prop !== 'signatures') return undefined;
      const signatures = handle.signatures as Capability;
      return wrap(signatures, (name) =>
        name !== 'prepare'
          ? undefined
          : (input: Members) => {
              prepares.push(input);
              return signatures.prepare(input);
            },
      );
    });
  const recording = wrap(engine, (prop) =>
    prop !== 'open'
      ? undefined
      : async (...args: Parameters<typeof engine.open>) =>
          handleOf((await engine.open(...args)) as unknown as Members),
  );
  const kernel = createKernel({
    engine: recording,
    plugins: [
      interactionPlugin(),
      annotationPlugin(),
      formPlugin(),
      signaturePlugin(config as never),
    ],
  });
  kernels.push(kernel);
  await kernel.start();
  const id = `shapes-${opened++}`;
  await kernel.documents.open({ kind: 'bytes', id, bytes: form.slice() }, { scope } as never);
  const fields = kernel.capability(FormToken, id) as unknown as Capability;
  const signature = kernel.capability(SignatureToken, id) as unknown as Capability;
  await fields.refresh();
  await signature.refresh();
  return { form: fields, signature, prepares };
}
type Session = Awaited<ReturnType<typeof boot>>;

const signed = (session: Session) => session.signature.listSignatures()[0] as Members;

/** A fill of the text field is refused, and the field keeps its value. */
async function refusesFill({ form: fields }: Session) {
  const name = { kind: 'fqn', name: 'name' };
  await expect(fields.setValue(name, { kind: 'text', value: 'late' })).rejects.toBeTruthy();
  expect(fields.list().find((field: Members) => field.name === 'name').lockedBy).not.toBeNull();
}

const own = (members: Members): Members => Object.assign(new (class Input {})(), members);
const inherited = (members: Members): Members => {
  class Input {}
  for (const [name, value] of Object.entries(members)) {
    Object.defineProperty(Input.prototype, name, { get: () => value });
  }
  return new Input() as Members;
};
const hidden = (members: Members): Members => {
  const out = {};
  for (const [name, value] of Object.entries(members)) Object.defineProperty(out, name, { value });
  return out;
};
/** Members whose getters answer once, then undefined. */
const once = (members: Members): Members => {
  const out = {};
  for (const [name, value] of Object.entries(members)) {
    let given = false;
    Object.defineProperty(out, name, {
      enumerable: true,
      get: () => {
        if (given) return undefined;
        given = true;
        return value;
      },
    });
  }
  return out;
};

const SHAPES: [string, (members: Members) => Members][] = [
  ['a plain object', (members) => ({ ...members })],
  ["a class instance's own members", own],
  ['inherited members', inherited],
  ['members nothing enumerates', hidden],
];

const LIMITS = { certify: { permission: 1 }, lock: ALL };

describe.each(SHAPES)('%s', (_, shape) => {
  test('sign(): certified and locked, and a fill is refused', async () => {
    const session = await boot();
    await session.signature.sign(shape({ field: FIELD, ...LIMITS }));
    expect(signed(session)).toMatchObject({
      signed: true,
      docMdp: 1,
      catalogCertification: true,
      fieldMdp: { action: 'all' },
    });
    await refusesFill(session);
  });

  test("sign(): the limits' own members in that shape", async () => {
    const session = await boot();
    const certify = shape({ permission: 2 });
    const lock = shape({ action: 'include', fields: ['name'], permission: 2 });
    await session.signature.sign({ field: FIELD, certify, lock });
    expect(signed(session)).toMatchObject({
      docMdp: 2,
      fieldMdp: { action: 'include', fields: ['name'] },
    });
    await refusesFill(session);
  });

  test('a user who may not certify is refused, and nothing is signed', async () => {
    const session = await boot(MAY_SIGN);
    const input = () => shape({ field: FIELD, certify: { permission: 1 } });
    for (const call of ['sign', 'prepareSignature']) {
      await expect(session.signature[call]!(input())).rejects.toMatchObject({
        code: 'permission-denied',
        permission: 'doc.sign.certify',
      });
    }
    expect(session.prepares).toEqual([]);
    expect(session.signature.listSignatures()).toEqual([]);
    // The same user's ordinary signature is taken.
    await session.signature.sign(shape({ field: FIELD }));
    expect(signed(session)).toMatchObject({ signed: true, docMdp: null });
  });

  test('prepareSignature(): every member reaches the engine', async () => {
    const session = await boot();
    const input = {
      field: FIELD,
      signer: { name: 'Dana', reason: 'Approval' },
      ...LIMITS,
      subFilter: 'adbe.pkcs7.detached',
      digest: 'sha512',
      contentsSizeBytes: 12_288,
    };
    const prepared = await session.signature.prepareSignature(shape(input));
    expect(prepared.algorithm).toBe('sha512');
    expect(session.prepares).toHaveLength(1);
    expect(session.prepares[0]).toMatchObject(input);
    await session.signature.cancelPending();
  });

  test('prepareSignature(): the signer in that shape', async () => {
    const session = await boot();
    const signer = shape({ name: 'Dana', reason: 'Approval' });
    await session.signature.prepareSignature({ field: FIELD, signer });
    const given = session.prepares[0]!.signer as Members;
    expect([given.name, given.reason]).toEqual(['Dana', 'Approval']);
    await session.signature.cancelPending();
  });

  test('sign(): the key, the authority and the mark', async () => {
    const asked: string[] = [];
    const authority = await createTestTimestampAuthority();
    const session = await boot(['*'], {});
    const input = shape({
      field: FIELD,
      signingKey: key(),
      signer: { reason: 'Approval' },
      mark: { source: BANDS_PNG },
      timestampAuthority: {
        kind: 'cms',
        sign: (request: never) => {
          asked.push('authority');
          return authority.sign(request);
        },
      },
    });
    await session.signature.sign(input).catch((error: unknown) => {
      // No trust port is set: the token is asked for, and judged by nobody.
      asked.push(String((error as Error).message));
    });
    expect(asked[0]).toBe('authority');
    expect(session.prepares[0]).toMatchObject({
      field: FIELD,
      signer: { name: 'Dana Smith', reason: 'Approval' },
    });
    expect(session.prepares[0]!.appearance).toBeTruthy();
  });
});

describe("sign(), the signer's facts beside the certificate's name", () => {
  test.each([
    ['a class instance', own],
    ['a plain object', (members: Members) => ({ ...members })],
  ])('%s', async (_, shape) => {
    const session = await boot();
    const signedAt = new Date('2026-12-03T12:00:00Z');
    await session.signature.sign({ field: FIELD, signer: shape({ reason: 'Approval', signedAt }) });
    const { signer } = signed(session) as { signer: { signedAt: string } };
    expect(signer).toMatchObject({ name: 'Dana Smith', reason: 'Approval' });
    expect(new Date(signer.signedAt).getTime()).toBe(signedAt.getTime());
  });
});

describe.each(['sign', 'prepareSignature'])('%s() rejects what it cannot read', (member) => {
  test.each([
    ['an invalid date', () => ({ signer: { signedAt: new Date(Number.NaN) } })],
    [
      'a getter that throws',
      () =>
        Object.defineProperty({}, 'certify', {
          enumerable: true,
          get: () => {
            throw new RangeError('not now');
          },
        }),
    ],
  ])('%s', async (_, input) => {
    const session = await boot();
    const call = session.signature[member]!(Object.assign(input(), { field: FIELD }));
    await expect(call).rejects.toMatchObject({
      name: 'PluginError',
      code: 'operation-failed',
      capability: 'signature',
      cause: expect.any(Error),
    });
    expect(signed(session)).toBeUndefined();
  });
});

describe('getters that answer once', () => {
  test('sign(): locked, and a fill is refused', async () => {
    const session = await boot();
    const limits = Object.getOwnPropertyDescriptors(once(LIMITS));
    await session.signature.sign(Object.defineProperties({ field: FIELD }, limits));
    // Upstream reads `certify` again after its check, and signs without it. Here it counts.
    await refusesFill(session);
  });

  test('a user who may not certify is refused', async () => {
    const session = await boot(MAY_SIGN);
    const input = once({ field: FIELD, certify: { permission: 1 } });
    await expect(session.signature.sign(input)).rejects.toMatchObject({
      code: 'permission-denied',
    });
    expect(session.signature.listSignatures()).toEqual([]);
  });

  test('finish(): certified and locked', async () => {
    const session = await boot();
    const { signature } = session;
    await signature.fillField(FIELD, { source: BANDS_PNG });
    await signature.finish(once({ field: FIELD, ...LIMITS }));
    expect(signed(session)).toMatchObject({ docMdp: 1, fieldMdp: { action: 'all' } });
    await refusesFill(session);
  });
});

describe('finish()', () => {
  const finished = async (options: Members, config?: Members) => {
    const session = await boot(['*'], config);
    await session.signature.fillField(FIELD, { source: BANDS_PNG });
    expect(await session.signature.finish(options)).toMatchObject({ status: 'signed' });
    return session;
  };

  test.each(SHAPES.slice(0, 2))('%s: certified and locked', async (_, shape) => {
    const session = await finished(shape({ field: FIELD, ...LIMITS }));
    expect(signed(session)).toMatchObject({ docMdp: 1, fieldMdp: { action: 'all' } });
    await refusesFill(session);
  });

  // Upstream copies the own enumerable options, but for the field and the key: a risk an app
  // should know of (docs/research/upstream-catchup-2026-12-14/decisions.md, ER-D5).
  test.each(SHAPES.slice(2))(
    '%s: the field and the key count, the limits do not, as upstream',
    async (_, shape) => {
      const options = shape({ field: FIELD, signingKey: key(), ...LIMITS });
      const session = await finished(options, {});
      expect(signed(session)).toMatchObject({ signed: true, docMdp: null });
    },
  );

  test.each(SHAPES.slice(0, 2))('%s: a user who may not certify is refused', async (_, shape) => {
    const session = await boot(MAY_SIGN);
    await expect(
      session.signature.finish(shape({ field: FIELD, certify: { permission: 1 } })),
    ).rejects.toMatchObject({ code: 'permission-denied' });
    expect(session.signature.listSignatures()).toEqual([]);
  });
});
