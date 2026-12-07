/**
 * The room a signing reserves (#1207, #1208), on the Rust signature plugin over a real engine:
 * upstream `packages/plugin/signature/test/signature.test.ts` "the room reserved for the
 * signature", `finish.integration.test.ts` "the room reserved for the signature is the one the
 * call asks for", and the half of `packages/core/signature/test/room.test.ts` "a raw key whose
 * signature and token need more than 16 KB signs in one go" that needs a live engine and an
 * authority. The assertions are upstream's; the document is `unsigned_sigfield.pdf`.
 */
import { readFile } from 'node:fs/promises';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { afterEach, beforeAll, describe, expect, test } from 'vitest';
import { createLocalEngine } from '@embedpdf/engine';
import { BANDS_PNG } from '@embedpdf/engine-core/conformance';
import type { Kernel } from '@embedpdf/core';
import {
  buildDetachedCms,
  createTestSigner,
  createTestTimestampAuthority,
  profileFor,
  remoteSigner,
  type RawSigner,
} from '@embedpdf/core-signature';
import { SignatureToken } from '@embedpdf/plugin-signature';

import { WasmKernel, set_host_bytes_source, set_host_release } from '../wasm-node/epdf_web.js';
import {
  createKernel,
  formPlugin,
  interactionPlugin,
  setWasmKernel,
  signaturePlugin,
  stagePlugin,
} from '../src';
import { hostBytes, releaseHost } from '../src/engine-bridge';
import { createIdentity, type TestIdentity } from '../../core/signature/test/helpers/pki';

const here = dirname(fileURLToPath(import.meta.url));
const fixtures = resolve(here, '..', '..', 'engine', 'main', 'test', 'fixtures');

let unsigned: Uint8Array;
let artwork: Uint8Array;
let kernel: Kernel | undefined;

beforeAll(async () => {
  setWasmKernel(WasmKernel);
  set_host_bytes_source(hostBytes);
  set_host_release(releaseHost);
  unsigned = new Uint8Array(await readFile(resolve(fixtures, 'unsigned_sigfield.pdf')));
  artwork = new Uint8Array(await readFile(resolve(fixtures, 'signature_artwork.pdf')));
});
afterEach(async () => {
  await kernel?.destroy();
  kernel = undefined;
});

const FIELD = { kind: 'fqn', name: 'sig' } as const;
const STEP = 4096;
const roundedUp = (size: number) => Math.ceil(size / STEP) * STEP;

interface Sealed {
  readonly byteRange: readonly number[] | null;
}
/**
 * The room a sealed signature's `/Contents` holds in the file, in bytes: the gap its byte range
 * leaves, without the two brackets, as hex digits.
 */
const roomOf = (sealed: Sealed): number => {
  const [start, firstLength, secondStart] = sealed.byteRange!;
  return (secondStart! - start! - firstLength! - 2) / 2;
};

interface Prepared {
  readonly signingId: string;
  readonly digest: Uint8Array;
  readonly algorithm: 'sha256' | 'sha384' | 'sha512';
  readonly contentsSizeBytes: number;
}
/** A CAdES signature over what was prepared, as a signing service would return it. */
const cmsFor = (prepared: Prepared, signer: RawSigner) =>
  buildDetachedCms({
    digest: prepared.digest,
    hash: prepared.algorithm,
    profile: profileFor('ETSI.CAdES.detached'),
    signer,
  });

/** A raw key as a plain port: its `CryptoKey` does not cross. */
const plainPort = (signer: RawSigner) => ({
  kind: signer.kind,
  algorithm: signer.algorithm,
  hash: signer.hash,
  certificateChain: signer.certificateChain,
  sign: signer.sign,
});

// The capability as the proxy hands it over: upstream's contract, loosely typed here.
type Capability = Record<string, (...args: unknown[]) => Promise<any> | any>;

async function signatureKernel(signature = signaturePlugin()): Promise<Capability> {
  const engine = createLocalEngine({ runtime: { prefer: 'wasm' } });
  const k = createKernel({
    engine,
    plugins: [stagePlugin(), interactionPlugin(), formPlugin(), signature],
  });
  kernel = k;
  await k.start();
  const ready = new Promise<void>((done) => {
    const off = k.documents.onOpened(() => {
      off();
      done();
    });
  });
  k.documents.openAll([
    { source: { kind: 'bytes', id: 'unsigned', bytes: unsigned }, scope: ['*'] },
  ]);
  await ready;
  const capability = k.capability(SignatureToken, 'unsigned') as unknown as Capability;
  await capability.refresh();
  return capability;
}

async function refusal(promise: Promise<unknown>): Promise<Error & Record<string, any>> {
  try {
    await promise;
  } catch (error) {
    return error as Error & Record<string, any>;
  }
  throw new Error('expected a refusal');
}

describe('the room reserved for the signature, on the Rust signature plugin', () => {
  test('sign() reserves the room the call asks for, and 8192 when it asks for none', async () => {
    const signer = await createTestSigner();
    for (const asked of [undefined, 32768]) {
      const signature = await signatureKernel(signaturePlugin({ signingKey: plainPort(signer) }));
      const result = await signature.sign({
        field: FIELD,
        appearance: artwork,
        ...(asked ? { contentsSizeBytes: asked } : {}),
      });
      expect(roomOf(result.signature), String(asked)).toBe(asked ?? 8192);
      await kernel!.destroy();
      kernel = undefined;
    }
  });

  test("sign() with a signing service in the settings reserves the service's maxCmsBytes", async () => {
    const signer = await createTestSigner();
    const service = remoteSigner({
      sign: ({ digest, algorithm }) =>
        buildDetachedCms({ digest, hash: algorithm, profile: 'cades-b', signer }),
      maxCmsBytes: 12_000,
    });
    const signature = await signatureKernel(signaturePlugin({ signingKey: service } as never));
    // As the viewer's own button signs: the call names no room.
    const result = await signature.sign({ field: FIELD, appearance: artwork });
    expect(roomOf(result.signature)).toBe(12_288);
  });

  test('prepareSignature() reserves the room the call asks for, also with a timestamp authority', async () => {
    const signer = await createTestSigner();
    const timestampAuthority = await createTestTimestampAuthority();
    const signature = await signatureKernel(
      signaturePlugin({
        timestampAuthority: { kind: 'cms', sign: timestampAuthority.sign },
      } as never),
    );
    const prepared = await signature.prepareSignature({
      field: FIELD,
      appearance: artwork,
      contentsSizeBytes: 32768,
    });
    // The call's room, not the 16384 an authority is given when the call names none.
    expect(prepared.contentsSizeBytes).toBe(32768);
    const result = await signature.completeSignature(
      prepared.signingId,
      await cmsFor(prepared, signer),
    );
    expect(roomOf(result.signature)).toBe(32768);
    expect((await signature.validate())[0]!.timestamp).toMatchObject({ cryptography: 'valid' });
  });

  test('a signature larger than the room is refused with the room to ask for, and that room takes it', async () => {
    const signer = await createTestSigner();
    const signature = await signatureKernel();
    const small = await signature.prepareSignature({
      field: FIELD,
      appearance: artwork,
      contentsSizeBytes: 1024,
    });
    const tooLarge = await cmsFor(small, signer);
    expect(tooLarge.byteLength).toBeGreaterThan(1024);
    const refused = await refusal(signature.completeSignature(small.signingId, tooLarge));
    expect(refused).toMatchObject({
      name: 'PluginError',
      code: 'operation-failed',
      details: { reason: 'too-large' },
      cause: { code: 'SignatureRefused' },
    });
    expect(refused.message).toContain('`contentsSizeBytes: 4096`');
    expect(signature.getPending()?.signingId).toBe(small.signingId);

    // The room the refusal names is one the plugin takes.
    await signature.cancelPending();
    const room = await signature.prepareSignature({
      field: FIELD,
      appearance: artwork,
      contentsSizeBytes: 4096,
    });
    const result = await signature.completeSignature(room.signingId, await cmsFor(room, signer));
    expect(roomOf(result.signature)).toBe(4096);
  });

  test('a room outside 256 bytes to 4 MiB is refused, and nothing is prepared', async () => {
    const signature = await signatureKernel();
    for (const contentsSizeBytes of [255, 4 * 1024 * 1024 + 1, 8192.5]) {
      const refused = await refusal(
        signature.prepareSignature({ field: FIELD, appearance: artwork, contentsSizeBytes }),
      );
      expect(refused, String(contentsSizeBytes)).toMatchObject({ name: 'PluginError' });
      expect(refused.message, String(contentsSizeBytes)).toMatch(/256/);
      expect(signature.getPending()).toBeNull();
    }
    // The bounds themselves are rooms.
    for (const contentsSizeBytes of [256, 4 * 1024 * 1024]) {
      const prepared = await signature.prepareSignature({
        field: FIELD,
        appearance: artwork,
        contentsSizeBytes,
      });
      expect(prepared.contentsSizeBytes).toBe(contentsSizeBytes);
      await signature.cancelPending();
    }
  });

  test('sign() refuses a room out of range, or one a raw key cannot fit, before the key signs (Review Focus 2)', async () => {
    const signer = await createTestSigner();
    let signed = 0;
    const key = { ...plainPort(signer), sign: (data: Uint8Array) => (signed++, signer.sign(data)) };
    const signature = await signatureKernel();
    // Out of range and larger than the key's signature: the engine's prepare refuses it.
    const outOfRange = await refusal(
      signature.sign({
        field: FIELD,
        appearance: artwork,
        signingKey: key,
        contentsSizeBytes: 4 * 1024 * 1024 + 1,
      }),
    );
    expect(outOfRange.message).toMatch(/256/);
    // Too small for the key's signature: refused before anything is prepared.
    const tooSmall = await refusal(
      signature.sign({
        field: FIELD,
        appearance: artwork,
        signingKey: key,
        contentsSizeBytes: 255,
      }),
    );
    expect(tooSmall).toMatchObject({ cause: { code: 'SignatureRefused' } });
    expect(tooSmall.message).toContain('and 255 were asked for: pass `contentsSizeBytes: 4096`');
    expect(signed).toBe(0);
    expect(signature.getPending()).toBeNull();
    expect(signature.getSignature(FIELD)?.signed).toBe(false);
  });

  test('finish(): the room reserved for the signature is the one the call asks for', async () => {
    const signer = await createTestSigner();
    const signature = await signatureKernel(
      signaturePlugin({ mode: 'finish', signingKey: plainPort(signer) } as never),
    );
    await signature.fillField(FIELD, { source: BANDS_PNG });
    const finished = await signature.finish({ contentsSizeBytes: 32768 });
    expect(finished.status).toBe('signed');
    expect(roomOf(finished.result.signature)).toBe(32768);
    const [verdict] = await signature.validate();
    expect(verdict).toMatchObject({ integrity: 'valid' });
  });
});

/** A signer and its issuers, every certificate with `padding` bytes of filler (room.test.ts). */
async function chainOf(length: number, padding: number): Promise<RawSigner> {
  let issuer: TestIdentity | undefined;
  for (let depth = length - 1; depth >= 1; depth--) {
    issuer = await createIdentity({ commonName: `CA ${depth}`, issuer, ca: true, padding });
  }
  return (await createIdentity({ commonName: 'Signer', issuer, padding })).signer;
}

test('a raw key whose signature and token need more than 16 KB signs in one go (room.test.ts)', async () => {
  // Four certificates the size of qualified ones with long policies: about 15.5 KB of CMS.
  const chain = await chainOf(4, 3000);
  const size = (
    await buildDetachedCms({
      digest: new Uint8Array(32),
      hash: chain.hash,
      profile: 'cades-b',
      signer: chain,
    })
  ).byteLength;
  expect(size).toBeGreaterThan(15_000);
  expect(size).toBeLessThan(16384);
  let signed = 0;
  const key = { ...plainPort(chain), sign: (data: Uint8Array) => (signed++, chain.sign(data)) };
  const tsa = await createTestTimestampAuthority();
  const authority = { kind: 'cms', sign: tsa.sign };

  // The room a timestamped signature had: the key signs, and the result is refused.
  const first = await signatureKernel();
  const refused = await refusal(
    first.sign({
      field: FIELD,
      appearance: artwork,
      signingKey: key,
      timestampAuthority: authority,
      contentsSizeBytes: 16384,
    }),
  );
  expect(refused).toMatchObject({ cause: { code: 'SignatureRefused' } });
  expect(refused.message).toContain('too-large');
  expect(signed).toBe(1);
  await kernel!.destroy();
  kernel = undefined;

  const second = await signatureKernel();
  const result = await second.sign({
    field: FIELD,
    appearance: artwork,
    signingKey: key,
    timestampAuthority: authority,
  });
  expect(result.status).toBe('completed');
  expect(signed).toBe(2);
  expect(roomOf(result.signature)).toBe(roundedUp(size + 10240 + 64));
  const [verdict] = await second.validate();
  expect(verdict).toMatchObject({ integrity: 'valid', cryptography: 'valid' });
  expect(verdict.timestamp).toMatchObject({ cryptography: 'valid' });
}, 60_000);
