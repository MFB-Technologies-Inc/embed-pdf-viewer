/**
 * Trust ports cross to the Rust signature plugin in the browser build: upstream's
 * `trustedCertificates()` and `combineTrust()`, from `@embedpdf/plugin-signature` and from
 * `@embedpdf/core-signature`, redirected (`src/redirect/core-signature.ts`) to descriptions the Rust plugin builds its own ports from, and an app's own port whose
 * `trustAnchors` and `qualification` the kernel asks across the wire. Every request of one check
 * carries the same `check` object, as upstream's `validateSignatures()` hands one `{}` to all of
 * them (`packages/core/signature/src/anchors.ts`, `TrustRequest.check`), and the next check
 * another.
 */
import { readFile } from 'node:fs/promises';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { afterEach, beforeAll, describe, expect, test } from 'vitest';
import { createLocalEngine } from '@embedpdf/engine';
import type { Kernel } from '@embedpdf/core';
import {
  createTestCertificateAuthority,
  type QualificationRequest,
  type TrustPort,
  type TrustRequest,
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
import { combineTrust, trustedCertificates } from '../src/redirect/plugin-signature';
import * as coreSignature from '../src/redirect/core-signature';
import { hostBytes, releaseHost } from '../src/engine-bridge';

const here = dirname(fileURLToPath(import.meta.url));
const fixtures = resolve(here, '..', '..', 'engine', 'main', 'test', 'fixtures');
const FIELD = { kind: 'fqn', name: 'sig' } as const;
const EVERY_USE = ['signatures', 'certification', 'timestamps'] as const;

let unsigned: Uint8Array;
/** A one-page PDF drawn into the widget: one-step signing needs an appearance. */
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

/** The signature capability over the unsigned fixture, with `trust` registered. */
async function signatureKernel(trust?: TrustPort) {
  const engine = createLocalEngine({ runtime: { prefer: 'wasm' } });
  const k = createKernel({
    engine,
    plugins: [
      stagePlugin(),
      interactionPlugin(),
      formPlugin(),
      signaturePlugin(trust ? ({ trust } as never) : undefined),
    ],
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
  const capability = k.capability(SignatureToken, 'unsigned');
  await capability.refresh();
  return capability;
}

type Signature = Awaited<ReturnType<typeof signatureKernel>>;

/** Sign the field with a signer the returned authority (`ca`, or a new one) issued, and let
 *  the checks the signing starts finish. */
async function signed(
  signature: Signature,
  ca?: Awaited<ReturnType<typeof createTestCertificateAuthority>>,
) {
  ca ??= await createTestCertificateAuthority();
  const issued = await ca.issueSigner({ commonName: 'Ada' });
  await signature.sign({
    field: FIELD,
    signingKey: {
      kind: issued.kind,
      algorithm: issued.algorithm,
      hash: issued.hash,
      certificateChain: issued.certificateChain,
      sign: issued.sign,
    },
    appearance: artwork,
  } as never);
  await quiet();
  return ca;
}

/** Past the plugin's 300 ms pause after an edit, so no check of its own runs. */
const quiet = () => new Promise((done) => setTimeout(done, 500));

/** A signer answer that says the certificate is qualified for nothing, at the request's time. */
function notQualified(request: QualificationRequest) {
  const statuses = {
    forSignatures: 'not-qualified',
    forSeals: 'not-qualified',
    forWebsites: 'not-qualified',
  } as const;
  return {
    use: 'signatures' as const,
    certificate: {
      ...statuses,
      whenJudged: { at: request.at, ...statuses },
      whenIssued: { at: request.at, ...statuses },
      services: [],
    },
    device: null,
    problem: 'not-a-qualified-certificate' as const,
    warnings: [],
    gaps: [],
  };
}

describe('trust ports cross to the Rust signature plugin', () => {
  test('trustedCertificates() vouches through the Rust plugin, named by the app', async () => {
    const signature = await signatureKernel();
    const ca = await signed(signature);

    signature.updateSettings({
      trust: trustedCertificates([{ certificate: ca.certificate, name: 'Example app' }]),
    });
    const verdict = await signature.validateField(FIELD);
    expect(verdict).toMatchObject({
      cryptography: 'valid',
      trust: 'trusted',
      trustProblem: null,
      trustedThrough: { kind: 'app', name: 'Example app' },
    });
  });

  test('combineTrust() with nothing configured reads none-configured, not no-path', async () => {
    const signature = await signatureKernel();
    const ca = await signed(signature);

    signature.updateSettings({ trust: combineTrust({ anchors: async () => [] }) });
    expect(await signature.validateField(FIELD)).toMatchObject({
      cryptography: 'valid',
      trust: 'unknown',
      trustProblem: 'none-configured',
    });

    // Nested, and beside a port that answers: the anchors still vouch.
    signature.updateSettings({
      trust: combineTrust(
        combineTrust({ anchors: async () => [] }),
        trustedCertificates([{ certificate: ca.certificate, name: 'Example app' }]),
      ),
    });
    expect(await signature.validateField(FIELD)).toMatchObject({
      trust: 'trusted',
      trustedThrough: { kind: 'app', name: 'Example app' },
    });
  });

  test('trustedCertificates() registered with the plugin vouches, named by the app', async () => {
    const ca = await createTestCertificateAuthority();
    const signature = await signatureKernel(
      trustedCertificates([{ certificate: ca.certificate, name: 'Example app' }]),
    );
    await signed(signature, ca);
    expect(await signature.validateField(FIELD)).toMatchObject({
      cryptography: 'valid',
      trust: 'trusted',
      trustedThrough: { kind: 'app', name: 'Example app' },
    });
  });

  test("@embedpdf/core-signature's combineTrust() registered with the plugin keeps each port's anchors and qualification", async () => {
    const ca = await createTestCertificateAuthority();
    const asked: string[] = [];
    const signature = await signatureKernel(
      coreSignature.combineTrust(
        coreSignature.trustedCertificates([{ certificate: ca.certificate, name: 'Example app' }]),
        { anchors: async () => [] },
        {
          anchors: async () => [],
          trustAnchors: async () => ({ anchors: [], missing: [] }),
          qualification: async (request) => {
            asked.push(request.use);
            return notQualified(request);
          },
        },
      ),
    );
    await signed(signature, ca);
    asked.length = 0;
    expect(await signature.validateField(FIELD)).toMatchObject({
      trust: 'trusted',
      trustedThrough: { kind: 'app', name: 'Example app' },
      qualification: {
        signature: 'not-qualified',
        certificate: { forSignatures: 'not-qualified' },
      },
    });
    expect(asked).toEqual(['signatures']);

    // Only unconfigured ports: nothing is configured, not no-path.
    signature.updateSettings({
      trust: coreSignature.combineTrust({ anchors: async () => [] }, { anchors: async () => [] }),
    });
    expect(await signature.validateField(FIELD)).toMatchObject({
      trust: 'unknown',
      trustProblem: 'none-configured',
    });
  });

  test("an entry that can't be read is refused where the plugin reads the setting, with upstream's message", async () => {
    const signature = await signatureKernel();
    // Building the description never reads the certificate.
    const unreadable = trustedCertificates([{ certificate: new Uint8Array([1, 2, 3]) }]);
    expect(() => signature.updateSettings({ trust: unreadable })).toThrow(
      /^trustedCertificates\(\): entry 0 holds no certificate that can be read: /,
    );
  });

  test('every request of one check carries the same check object, and the next check another', async () => {
    const seen: { member: string; request: TrustRequest }[] = [];
    let anchor: Uint8Array | undefined;
    const port: TrustPort = {
      anchors: async () => [],
      trustAnchors: async (request) => {
        seen.push({ member: 'trustAnchors', request });
        return {
          anchors: anchor
            ? [{ certificate: anchor, uses: [...EVERY_USE], source: { kind: 'app', name: 'Ours' } }]
            : [],
          missing: [],
        };
      },
      qualification: async (request) => {
        seen.push({ member: 'qualification', request });
        return notQualified(request);
      },
    };
    const signature = await signatureKernel(port);
    anchor = (await signed(signature)).certificate;

    const checkOnce = async () => {
      seen.length = 0;
      const [verdict] = await signature.validate();
      return { verdict, asked: [...seen] };
    };
    const first = await checkOnce();
    const second = await checkOnce();

    for (const { asked } of [first, second]) {
      expect(asked.map((a) => a.member)).toEqual(['trustAnchors', 'qualification']);
      const [{ request }] = asked;
      expect(request).toMatchObject({ use: 'signatures', atKind: 'now' });
      expect(request.certificate).toBeInstanceOf(Uint8Array);
      expect(typeof request.check).toBe('object');
      for (const { request: other } of asked) expect(other.check).toBe(request.check);
    }
    expect(second.asked[0].request.check).not.toBe(first.asked[0].request.check);

    // The host's qualification answer reaches the verdict.
    expect(first.verdict).toMatchObject({
      trust: 'trusted',
      trustedThrough: { kind: 'app', name: 'Ours' },
      qualification: {
        signature: 'not-qualified',
        kind: null,
        certificate: { forSignatures: 'not-qualified', forSeals: 'not-qualified' },
        gaps: [],
      },
    });
  });
});
