/**
 * What the holder of a signing key states inside a signature (`claimedAttributes` of
 * `@embedpdf/core-signature`), made in JavaScript and signed by the Rust signature plugin: the
 * facts are in the file as upstream's own reader reads them, and one the plugin could not write as
 * it was given is refused before anything is signed.
 */
import { readFile } from 'node:fs/promises';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { afterEach, beforeAll, describe, expect, test } from 'vitest';
import { createLocalEngine } from '@embedpdf/engine';
import type { Kernel } from '@embedpdf/core';
import {
  buildDetachedCms,
  createTestSigner,
  remoteSigner,
  validateSignatures,
  type ClaimedAttribute,
  type RawSigner,
} from '@embedpdf/core-signature';
import { SignatureToken } from '@embedpdf/plugin-signature';

import { claimedBytes, claimedEmailAddress, claimedText } from '../src/redirect/core-signature';
import { bootKernel, ended, type Which } from './support/both-kernels';

const here = dirname(fileURLToPath(import.meta.url));
const fixtures = resolve(here, '../../engine/main/test/fixtures');
const FIELD = { kind: 'fqn', name: 'sig' } as const;
const DEPARTMENT = '2.25.329800735698586629295641978511506172918';
const RECORD = '2.25.268013497524874630210986470583029481552';

let unsigned: Uint8Array;
let appearance: Uint8Array;
let signer: RawSigner;
let kernel: Kernel | undefined;
beforeAll(async () => {
  unsigned = new Uint8Array(await readFile(resolve(fixtures, 'unsigned_sigfield.pdf')));
  appearance = new Uint8Array(await readFile(resolve(fixtures, 'signature_artwork.pdf')));
  signer = await createTestSigner();
});
afterEach(async () => {
  await kernel?.destroy();
  kernel = undefined;
});

const facts = () => [
  claimedEmailAddress('marcus@example.com'),
  claimedText(DEPARTMENT, 'Finance 💶'),
  claimedBytes(RECORD, new Uint8Array(32).fill(7)),
];

/** A raw key as a plain port that counts what it signs. */
function rawKey(claimedAttributes?: readonly ClaimedAttribute[]) {
  const counted = { signed: 0 };
  const { kind, algorithm, hash, certificateChain } = signer;
  const sign: RawSigner['sign'] = (data) => {
    counted.signed += 1;
    return signer.sign(data);
  };
  return { counted, key: { kind, algorithm, hash, certificateChain, sign, claimedAttributes } };
}

async function boot(which: Which, signingKey?: unknown) {
  kernel = await bootKernel(which, createLocalEngine({ runtime: { prefer: 'wasm' } }));
  await kernel.documents.open({ kind: 'bytes', id: 'a', bytes: unsigned.slice() }, {
    scope: ['*'],
  } as never);
  const signature = kernel.capability(SignatureToken, 'a');
  if (signingKey) signature.updateSettings({ signingKey } as never);
  await signature.refresh();
  return { kernel, signature };
}

/** The facts in the file, as upstream reads them. */
async function claimsIn(file: Uint8Array) {
  const engine = createLocalEngine({ runtime: { prefer: 'wasm' } });
  const doc = await engine.open({ kind: 'bytes', id: 'signed', bytes: file });
  const [signature] = await validateSignatures(doc);
  await engine.destroy();
  expect(signature!.cms).not.toBeNull();
  return signature!.cms!.claimedAttributes;
}

describe.each(['ts', 'rust'] satisfies Which[])('claims signed on the %s kernel', (which) => {
  test('are in the file, from the settings’ key and from the call’s', async () => {
    const own = rawKey(facts());
    const session = await boot(which, own.key);
    await session.signature.sign({ field: FIELD, appearance } as never);
    expect(await claimsIn(await session.kernel.documents.download('a'))).toEqual(facts());
    await session.kernel.destroy();

    const given = rawKey(facts().slice(1));
    const again = await boot(which);
    await again.signature.sign({ field: FIELD, appearance, signingKey: given.key } as never);
    expect(await claimsIn(await again.kernel.documents.download('a'))).toEqual(facts().slice(1));
    expect(given.counted.signed).toBeGreaterThan(0);
  });

  test('of a key that builds its own signature are refused, and nothing is signed', async () => {
    let asked = 0;
    const service = remoteSigner({
      sign: ({ digest, algorithm }) => {
        asked += 1;
        return buildDetachedCms({ digest, hash: algorithm, profile: 'cades-b', signer });
      },
    });
    const { signature } = await boot(which);
    const answer = await ended(() =>
      signature.sign({
        field: FIELD,
        appearance,
        signingKey: { ...service, claimedAttributes: facts() },
      } as never),
    );
    expect(answer.ok).toBe(false);
    expect(answer.message).toContain('claimedAttributes');
    expect(asked).toBe(0);
    // With none stated it signs.
    await signature.sign({
      field: FIELD,
      appearance,
      signingKey: { ...service, claimedAttributes: [] },
    } as never);
    expect(asked).toBe(1);
  });
});

test.each([
  ['the first half', '\uD83D'],
  ['the second half', '\uDCB6'],
  ['a half between letters', 'Fin\uD83Dance'],
  ['the halves the wrong way round', '\uDCB6\uD83D'],
])('a text with %s of a surrogate pair is refused before it crosses', (_which, text) => {
  // JSON would carry it to Rust as another text, or not at all.
  expect(() => claimedText(DEPARTMENT, text)).toThrow(
    expect.objectContaining({ code: 'InvalidArg', message: 'the text is not valid Unicode' }),
  );
});
