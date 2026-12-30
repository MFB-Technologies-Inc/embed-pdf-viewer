/**
 * `packages/core/signature`, the cryptographic half of digital signatures.
 * Replayed by `crates/plugins/signature-core/tests/conformance.rs`.
 *
 * The package is a library, not a plugin, but most of it is asynchronous
 * (WebCrypto), and function cases must be synchronous. So the parts that
 * return promises run as scenarios through a small workspace plugin,
 * `signature-core`, whose capability is one wrapper per exported function.
 * `parseDetachedCms`, `profileFor` and `certificateCommonName` are
 * synchronous and are function cases.
 *
 * Inputs come from `fixtures/signature/fixtures.json` (keys, certificates,
 * CMS blobs), generated once because key generation and ECDSA / RSA-PSS
 * signatures are random. Two adapter conventions:
 *
 *   - A point in time travels as the ISO 8601 string the API takes and
 *     returns (`signingTime`, `genTime`; 2ce3f7bc5).
 *   - The WebCrypto adapters (`webCryptoSigner`, `generateSigningKeyPair`,
 *     `selfSignedCertificate`, `createTestSigner`, `personalSigner`) run
 *     against a scripted WebCrypto: `generateKey` hands out fixture keys,
 *     `sign` signs RSASSA-PKCS1-v1_5 for real and answers other algorithms
 *     with fixed bytes, `getRandomValues` fills with 0x5a, and each call is
 *     logged as a callback. The Rust port takes WebCrypto as a host trait and
 *     its test host answers the same way.
 */
import { createHash, createPrivateKey, sign as nodeSign, webcrypto } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

import type { AnyPlugin } from '@embedpdf/core';

import {
  attachSignatureTimestamp,
  combineTrust,
  completeSignature,
  addValidationInfo,
  buildDetachedCms,
  certificateCommonName,
  certificateSubject,
  claimedEmailAddress,
  claimedText,
  createTestCertificateAuthority,
  createTestSigner,
  createTestTimestampAuthority,
  documentVerdict,
  ecdsaRawFromDer,
  generateSigningKeyPair,
  httpRevocationSource,
  httpTimestampAuthority,
  memoryKeyStore,
  parseDetachedCms,
  personalSigner,
  profileFor,
  remoteSigner,
  selfSignedCertificate,
  sign,
  trustedCertificates,
  validateCertificatePath,
  validateChain,
  validateSignatures,
  verifyCmsSignature,
  verifyForCompletion,
  verifyTimestampToken,
  webCryptoSigner,
  type PersonalKeyRecord,
  type RawSigner,
  type SignatureVerdict,
  type TrustPort,
  type TrustRequest,
  type ValidationTime,
} from '../../../../packages/core/signature/src/index';
import { validateChainAmong, validateTimestampAuthority, type ChainJudgement } from '../../../../packages/core/signature/src/trust';
import { qualificationFor } from '../../../../packages/core/signature/src/anchors';
import { shownSummaryOf } from '../../../../packages/core/signature/src/document-verdict';
import {
  agreedQualification,
  isQualificationAnswer,
  isQualificationTime,
  signatureQualificationOf,
  timestampQualificationOf,
  type QualificationRequest,
} from '../../../../packages/core/signature/src/qualification';
import { checkTimestampToken } from '../../../../packages/core/signature/src/cms/verify-timestamp';
import { OID } from '../../../../packages/core/signature/src/cms/oids';
import {
  createAuthorityRoot,
  createIdentity,
  createTimestampAuthorityIdentity,
  reissued,
  type TestIdentity,
} from '../../../../packages/core/signature/test/helpers/pki';
import { holderNameOf } from '../../../../packages/core/signature/src/signers/self-signed';
import { buildTestToken } from '../../../../packages/core/signature/test/helpers/tokens';
import { claimsAttribute, detachedCmsSize } from '../../../../packages/core/signature/src/cms/build';
import { certificateFromDer, parseCmsInternal } from '../../../../packages/core/signature/src/cms/parse';
import { timestampTokenAttribute } from '../../../../packages/core/signature/src/cms/attach';
import { addUnsignedAttribute } from '../../../../packages/core/signature/src/cms/splice';
import { signatureValueOf } from '../../../../packages/core/signature/src/cms/verify-timestamp';
import { checkRevocationAnswer, type RevocationAnswerCheck } from '../../../../packages/core/signature/src/revocation/answer';
import {
  buildCrl,
  buildOcspResponse,
  issueCertificate,
  type Issuer,
} from '../../../../packages/core/signature/src/signers/test-authority';
import { buildOcspRequest } from '../../../../packages/core/signature/src/revocation/request';
import { revocationAddresses } from '../../../../packages/core/signature/src/revocation/addresses';

import type { FakeDocumentSpec, ResponseSpec } from '../fake-engine';
import { registerPlugin, type PluginEnv, type ScenarioCase, type Step } from '../scenario';
import type { FunctionCase, Suite } from '../vectors';

/** A point in time as the API spells it, from epoch milliseconds. */
const iso = (ms: number): string => new Date(ms).toISOString();
const genTime = (ms: number) => ({ kind: 'timestamp' as const, genTime: iso(ms), tokenVerified: true as const });

// ── fixtures ─────────────────────────────────────────────────────────────────

interface Fixtures {
  keys: Record<string, { kind: 'rsa' | 'p256' | 'p384' | 'p521'; pkcs8: string; spki: string }>;
  certs: Record<string, string>;
  cms: Record<string, string>;
  signatures: Record<string, string>;
}
const fixtures = JSON.parse(
  readFileSync(join(dirname(fileURLToPath(import.meta.url)), '../../fixtures/signature/fixtures.json'), 'utf8'),
) as Fixtures;

const bytesOf = (b64: string) => new Uint8Array(Buffer.from(b64, 'base64'));
export const b64 = (bytes: Uint8Array) => Buffer.from(bytes).toString('base64');
export const $b = (b64text: string) => ({ $bytes: b64text });
const cmsArg = (name: string) => {
  const value = fixtures.cms[name];
  if (!value) throw new Error(`[signature-core] no CMS fixture "${name}"`);
  return $b(value);
};
const certArg = (name: string) => {
  const value = fixtures.certs[name];
  if (!value) throw new Error(`[signature-core] no certificate fixture "${name}"`);
  return $b(value);
};
const sha256hex = (bytes: Uint8Array) => createHash('sha256').update(bytes).digest('hex');
const digestBytes = (n: number, seed: number) => new Uint8Array(n).map((_, i) => (i * 7 + seed) & 0xff);
const DIGEST_LENGTH = { sha256: 32, sha384: 48, sha512: 64 } as const;

/** The raw signature a fixture key makes over `data`: RSASSA-PKCS1-v1_5 is
 *  deterministic and is computed; RSA-PSS and ECDSA come from the table the
 *  fixture script recorded. */
function rawSignature(key: string, algorithm: RawSigner['algorithm'], hash: RawSigner['hash'], data: Uint8Array): Uint8Array {
  if (algorithm === 'RSA-PKCS1-v1_5') {
    const pk = createPrivateKey({ key: Buffer.from(fixtures.keys[key].pkcs8, 'base64'), format: 'der', type: 'pkcs8' });
    return new Uint8Array(nodeSign(hash, data, pk));
  }
  const recorded = fixtures.signatures[sha256hex(data)];
  if (!recorded) throw new Error(`[signature-core] no recorded ${algorithm} signature for these bytes; rerun fixtures/signature/generate.ts`);
  return bytesOf(recorded);
}

/** What a raw signer must answer for one build: run the build once with a
 *  capturing signer, and sign the bytes it asked for. */
export async function signatureFor(input: {
  key: string;
  chain: string[];
  algorithm: RawSigner['algorithm'];
  hash: RawSigner['hash'];
  profile: 'pkcs7' | 'cades-b';
  digest: Uint8Array;
  signingTime?: number;
  claimedAttributes?: RawSigner['claimedAttributes'];
}): Promise<string> {
  let answer: Uint8Array | null = null;
  await buildDetachedCms({
    digest: input.digest,
    hash: input.hash,
    profile: input.profile,
    signingTime: input.signingTime === undefined ? undefined : iso(input.signingTime),
    signer: {
      kind: 'raw',
      certificateChain: input.chain.map((c) => bytesOf(fixtures.certs[c])),
      algorithm: input.algorithm,
      hash: input.hash,
      ...(input.claimedAttributes ? { claimedAttributes: input.claimedAttributes } : {}),
      sign: async (data) => (answer = rawSignature(input.key, input.algorithm, input.hash, data)),
    },
  });
  return b64(answer!);
}

// ── the scripted WebCrypto ───────────────────────────────────────────────────

type Log = PluginEnv['log'];
type Subtle = Record<string, unknown>;

async function fixtureKeyPair(params: { name: string; hash?: unknown; namedCurve?: string }, extractable: boolean, fixture = 'leaf') {
  const subtle = webcrypto.subtle;
  const hashName = typeof params.hash === 'string' ? params.hash : (params.hash as { name?: string } | undefined)?.name;
  if (params.name === 'ECDSA') {
    const key = { 'P-256': 'p256', 'P-384': 'p384', 'P-521': 'p521' }[params.namedCurve ?? 'P-256'] ?? 'p256';
    const algorithm = { name: 'ECDSA', namedCurve: params.namedCurve ?? 'P-256' };
    return {
      privateKey: await subtle.importKey('pkcs8', bytesOf(fixtures.keys[key].pkcs8), algorithm, extractable, ['sign']),
      publicKey: await subtle.importKey('spki', bytesOf(fixtures.keys[key].spki), algorithm, true, ['verify']),
    };
  }
  const algorithm = { name: params.name, hash: hashName ?? 'SHA-256' };
  return {
    privateKey: await subtle.importKey('pkcs8', bytesOf(fixtures.keys[fixture].pkcs8), algorithm, extractable, ['sign']),
    publicKey: await subtle.importKey('spki', bytesOf(fixtures.keys[fixture].spki), algorithm, true, ['verify']),
  };
}

const describeKey = (key: CryptoKey) => ({
  type: key.type,
  extractable: key.extractable,
  algorithm: key.algorithm,
  usages: key.usages,
});

/** Fixed bytes for a signature WebCrypto would randomise. */
function fakeSignature(key: CryptoKey): Uint8Array {
  const algorithm = key.algorithm as { name: string; namedCurve?: string };
  if (algorithm.name === 'ECDSA') {
    const size = { 'P-256': 64, 'P-384': 96, 'P-521': 132 }[algorithm.namedCurve ?? 'P-256'] ?? 64;
    return new Uint8Array(size).map((_, i) => (i * 3 + 1) & 0xff);
  }
  return new Uint8Array(256).map((_, i) => (i * 5 + 2) & 0xff);
}

async function withWebCrypto<T>(log: Log, run: () => Promise<T>): Promise<T> {
  const subtle = webcrypto.subtle as unknown as Subtle;
  const real = {
    sign: webcrypto.subtle.sign.bind(webcrypto.subtle),
    exportKey: webcrypto.subtle.exportKey.bind(webcrypto.subtle),
  };
  const cryptoObject = globalThis.crypto as unknown as Record<string, unknown>;
  const realRandom = cryptoObject.getRandomValues;
  subtle.generateKey = async (params: { name: string }, extractable: boolean, usages: string[]) => {
    log('webcrypto.generateKey', [params, extractable, usages]);
    return fixtureKeyPair(params, extractable);
  };
  subtle.sign = async (params: { name: string }, key: CryptoKey, data: BufferSource) => {
    const bytes = new Uint8Array(ArrayBuffer.isView(data) ? data.buffer.slice(data.byteOffset, data.byteOffset + data.byteLength) : data);
    log('webcrypto.sign', [params, describeKey(key), bytes]);
    if (params.name === 'RSASSA-PKCS1-v1_5') return real.sign(params, key, bytes);
    return fakeSignature(key).buffer;
  };
  subtle.exportKey = async (format: 'spki', key: CryptoKey) => {
    log('webcrypto.exportKey', [format, describeKey(key)]);
    return real.exportKey(format, key);
  };
  cryptoObject.getRandomValues = <A extends ArrayBufferView>(array: A): A => {
    log('webcrypto.getRandomValues', [array.byteLength]);
    new Uint8Array(array.buffer, array.byteOffset, array.byteLength).fill(0x5a);
    return array;
  };
  try {
    return await run();
  } finally {
    delete subtle.generateKey;
    delete subtle.sign;
    delete subtle.exportKey;
    cryptoObject.getRandomValues = realRandom;
  }
}

/** A private key described by the vector: a fixture key imported with an
 *  algorithm, or (`fake`) an object with only `algorithm`, for algorithms
 *  WebCrypto would not import. */
interface KeySpec {
  readonly fixture?: string;
  readonly algorithm: { name: string; hash?: string; namedCurve?: string };
  readonly fake?: boolean;
}
async function importKeySpec(spec: KeySpec): Promise<CryptoKey> {
  if (spec.fake) return { algorithm: spec.algorithm } as unknown as CryptoKey;
  const fixture = fixtures.keys[spec.fixture ?? 'leaf'];
  return webcrypto.subtle.importKey('pkcs8', bytesOf(fixture.pkcs8), spec.algorithm, false, ['sign']);
}

const describeSigner = (signer: RawSigner) => ({
  kind: signer.kind,
  certificateChain: signer.certificateChain,
  algorithm: signer.algorithm,
  hash: signer.hash,
});

// ── the harness plugin ───────────────────────────────────────────────────────


// ── the D-1 transport, scripted ──────────────────────────────────────────────

/** One reply of a scripted endpoint: an HTTP status and body, or no answer (`fail`). */
type ScriptedReply = { status: number; body?: Uint8Array } | { fail: string };

/**
 * A `fetch` that answers from `replies` in order and records each request as the D-1 transport
 * sees it: the URL, the content type, the other headers in order, and the body's bytes.
 */
function scriptedFetch(replies: ScriptedReply[]) {
  const sent: { url: string; contentType: string | null; headers: { name: string; value: string }[]; body: Uint8Array }[] = [];
  let next = 0;
  const fetch = (async (url: RequestInfo | URL, init?: RequestInit) => {
    let contentType: string | null = null;
    const headers: { name: string; value: string }[] = [];
    for (const [name, value] of Object.entries((init?.headers ?? {}) as Record<string, string>)) {
      if (name === 'content-type') contentType = value;
      else headers.push({ name, value });
    }
    const raw = init?.body;
    const body = typeof raw === 'string' ? new TextEncoder().encode(raw) : new Uint8Array(raw as Uint8Array);
    sent.push({ url: String(url), contentType, headers, body });
    const reply = replies[next++];
    if (!reply) throw new TypeError('no recorded reply is left');
    if ('fail' in reply) throw new TypeError(reply.fail);
    return new Response(reply.body ? new Uint8Array(reply.body) : null, { status: reply.status });
  }) as typeof globalThis.fetch;
  return { fetch, sent };
}

/** A revocation answer check as plain JSON: its times as ISO strings. */
function answerJson(check: RevocationAnswerCheck) {
  if (check.says === 'nothing') return { says: check.says, kind: check.kind, problem: check.problem, detail: check.detail };
  return {
    says: check.says,
    kind: check.kind,
    thisUpdate: check.thisUpdate.toISOString(),
    nextUpdate: check.nextUpdate ? check.nextUpdate.toISOString() : null,
    responder: check.responder,
    ...(check.says === 'revoked' ? { revokedAt: check.revokedAt.toISOString(), reason: check.reason } : {}),
  };
}

/** An error as the probe reports it: its code, message and details. */
function errorOf(error: unknown) {
  const e = error as { code?: unknown; message?: unknown; details?: unknown };
  return { code: e.code ?? null, message: e.message ?? String(error), details: e.details ?? null };
}

/** A judgement as the vectors record it: every member, in the order `trust.ts` declares them. */
const judgementJson = (judged: ChainJudgement) => ({
  status: judged.status,
  ...(judged.reason !== undefined ? { reason: judged.reason } : {}),
  ...(judged.path ? { path: judged.path } : {}),
  ...(judged.withoutIssuer ? { withoutIssuer: judged.withoutIssuer } : {}),
  problem: judged.problem,
  trustedThrough: judged.trustedThrough,
  gaps: judged.gaps,
  paths: judged.paths.map((held) => ({ path: held.path, asked: held.asked, source: held.source })),
});

/**
 * A trust port from a case: `{ $trustedCertificates: entries }`, `{ $combineTrust: ports }`, or
 * scripted members. A scripted `trustAnchors` or `qualification` is told each request with its
 * `check` as an ordinal, 0 for the first check the case makes, since the object itself can't be
 * compared across runners. A `qualification` of `{ $byUse: { signatures, timestamps } }` answers
 * each request with the member its `use` names.
 */
type ScriptedQualification = NonNullable<TrustPort['qualification']>;
type TrustSpec = { $trustedCertificates?: Parameters<typeof trustedCertificates>[0]; $combineTrust?: TrustSpec[] } & Omit<
  Partial<TrustPort>,
  'qualification'
> & { qualification?: ScriptedQualification | { $byUse: Record<string, ScriptedQualification> } };
function trustPorts() {
  const checks = new Map<object, number>();
  const ordinal = (check: object) => {
    if (!checks.has(check)) checks.set(check, checks.size);
    return checks.get(check)!;
  };
  const trustOf = (spec: TrustSpec | null | undefined): TrustPort | null => {
    if (spec === null || spec === undefined) return null;
    if (spec.$trustedCertificates) return trustedCertificates(spec.$trustedCertificates);
    if (spec.$combineTrust) return combineTrust(...spec.$combineTrust.map((part) => trustOf(part)!));
    const scripted = spec;
    return {
      anchors: scripted.anchors!,
      ...(scripted.timestampAnchors ? { timestampAnchors: scripted.timestampAnchors } : {}),
      ...(scripted.trustAnchors
        ? { trustAnchors: (request: TrustRequest) => scripted.trustAnchors!({ ...request, check: ordinal(request.check) as unknown as object }) }
        : {}),
      ...(scripted.qualification
        ? {
            qualification: (request: QualificationRequest) => {
              const member = scripted.qualification!;
              const asked = typeof member === 'function' ? member : member.$byUse[request.use]!;
              return asked({ ...request, check: ordinal(request.check) as unknown as object });
            },
          }
        : {}),
    };
  };
  return trustOf;
}

function signaturePlugin(env: PluginEnv): AnyPlugin {
  return {
    id: 'signature-core',
    token: env.token('signature-core'),
    create: (ctx) => {
      const trustOf = trustPorts();
      return {
      api: {
      verifyCmsSignature: (cms: Uint8Array) => verifyCmsSignature(cms),
      buildDetachedCms: (input: Parameters<typeof buildDetachedCms>[0]) => buildDetachedCms(input),
      verifyForCompletion: (input: Parameters<typeof verifyForCompletion>[0]) => verifyForCompletion(input),
      validateChain: (cms: Uint8Array, trust: TrustSpec | null, at?: Parameters<typeof validateChain>[2]) =>
        validateChain(cms, trustOf(trust), at),
      validateChainAmong: async (cms: Uint8Array, trust: TrustSpec | null, at: ValidationTime, known: Uint8Array[]) =>
        judgementJson(await validateChainAmong(cms, trustOf(trust), at, known.map(certificateFromDer))),
      validateTimestampAuthority: async (input: {
        token: Uint8Array;
        digest: Uint8Array;
        trust: TrustSpec | null;
        at?: ValidationTime;
        genTime: string;
      }) => {
        const check = await checkTimestampToken({ token: input.token, stamped: { kind: 'digest', digest: input.digest, algorithm: 'sha256' } });
        if (!check.token) throw new Error(`[signature-core] the token does not verify: ${check.detail}`);
        return judgementJson(
          await validateTimestampAuthority({
            token: check.token,
            trust: trustOf(input.trust),
            ...(input.at ? { at: input.at } : {}),
            genTime: new Date(input.genTime),
          }),
        );
      },
      askTrust: async (spec: TrustSpec, request?: Omit<TrustRequest, 'check'>) => {
        const port = trustOf(spec)!;
        return {
          anchors: await port.anchors(),
          timestampAnchors: port.timestampAnchors ? await port.timestampAnchors() : null,
          trustAnchors:
            request === undefined || !port.trustAnchors
              ? null
              : await port.trustAnchors({
                  use: request.use,
                  at: request.at,
                  atKind: request.atKind,
                  check: {},
                  certificate: request.certificate,
                  candidates: request.candidates,
                }),
        };
      },
      sign: (documentId: string, input: Parameters<typeof sign>[1]) => sign(ctx.documentHandle(documentId)!, input),
      validateSignatures: (
        documentId: string,
        options?: Parameters<typeof validateSignatures>[1],
      ) =>
        // The port as `trustOf` builds it, so a request's check is logged as its ordinal.
        validateSignatures(
          ctx.documentHandle(documentId)!,
          options?.trust ? { ...options, trust: trustOf(options.trust as TrustSpec)! } : options,
        ),
      documentVerdict: (verdicts: SignatureVerdict[]) => documentVerdict(verdicts),
      shownSummaryOf: (...args: Parameters<typeof shownSummaryOf>) => shownSummaryOf(...args),
      // Upstream's `judged`: the verdict of the whole document, from `validateSignatures`.
      documentVerdictOf: async (documentId: string, options?: Parameters<typeof validateSignatures>[1]) =>
        documentVerdict(
          await validateSignatures(
            ctx.documentHandle(documentId)!,
            options?.trust ? { ...options, trust: trustOf(options.trust as TrustSpec)! } : options,
          ),
        ),
      remoteSign: (port: Parameters<typeof remoteSigner>[0], request: Parameters<ReturnType<typeof remoteSigner>['sign']>[0]) => {
        const signer = remoteSigner(port);
        return signer.sign(request);
      },
      timestampHttp: (
        options: Omit<Parameters<typeof httpTimestampAuthority>[0], 'fetch'>,
        request: Parameters<ReturnType<typeof httpTimestampAuthority>['sign']>[0],
        replies: ScriptedReply[],
      ) =>
        withWebCrypto(env.log, async () => {
          const { fetch, sent } = scriptedFetch(replies);
          try {
            return { sent, token: await httpTimestampAuthority({ ...options, fetch }).sign(request) };
          } catch (error) {
            return { sent, error: errorOf(error) };
          }
        }),
      revocationRoute: (
        options: Omit<Parameters<typeof httpRevocationSource>[0], 'fetch'>,
        request: Parameters<ReturnType<typeof httpRevocationSource>['fetch']>[0],
        replies: ScriptedReply[],
      ) =>
        (async () => {
          const { fetch, sent } = scriptedFetch(replies);
          try {
            return { sent, answer: await httpRevocationSource({ ...options, fetch }).fetch(request) };
          } catch (error) {
            return { sent, error: errorOf(error) };
          }
        })(),
      verifyTimestampToken: (input: Parameters<typeof verifyTimestampToken>[0]) => verifyTimestampToken(input),
      attachSignatureTimestamp: (input: Parameters<typeof attachSignatureTimestamp>[0]) => attachSignatureTimestamp(input),
      completeSignature: (documentId: string, input: Parameters<typeof completeSignature>[1]) =>
        completeSignature(ctx.documentHandle(documentId)!, input),
      checkRevocationAnswer: async (input: { kind: 'ocsp' | 'crl'; der: Uint8Array; certificate: Uint8Array; issuer: Uint8Array }) =>
        answerJson(
          await checkRevocationAnswer({
            answer: { kind: input.kind, der: input.der },
            certificate: certificateFromDer(input.certificate),
            issuer: certificateFromDer(input.issuer),
          }),
        ),
      addValidationInfo: (documentId: string, options: Parameters<typeof addValidationInfo>[1]) =>
        addValidationInfo(
          ctx.documentHandle(documentId)!,
          options.trust ? { ...options, trust: trustOf(options.trust as TrustSpec)! } : options,
        ),
      ecdsaRawFromDer: (der: Uint8Array, curve: Parameters<typeof ecdsaRawFromDer>[1]) => ecdsaRawFromDer(der, curve),
      memoryKeyStore: async (ops: { op: 'load' | 'save' | 'remove'; subject: string; record?: unknown }[]) => {
        const store = memoryKeyStore();
        const results: unknown[] = [];
        for (const step of ops) {
          if (step.op === 'load') results.push(await store.load(step.subject));
          else if (step.op === 'save') results.push(await store.save(step.subject, step.record as PersonalKeyRecord));
          else results.push(await store.remove(step.subject));
        }
        return results;
      },
      webCryptoSigner: (key: KeySpec, certificateChain: Uint8Array[], hash?: RawSigner['hash'], data?: Uint8Array) =>
        withWebCrypto(env.log, async () => {
          const signer = webCryptoSigner({ privateKey: await importKeySpec(key), certificateChain, hash });
          const described = describeSigner(signer);
          return data === undefined ? described : { ...described, signature: await signer.sign(data) };
        }),
      generateSigningKeyPair: (
        algorithm: Parameters<typeof generateSigningKeyPair>[0],
        hash: Parameters<typeof generateSigningKeyPair>[1],
        extractable: boolean,
      ) =>
        withWebCrypto(env.log, async () => {
          const pair = await generateSigningKeyPair(algorithm, hash, extractable);
          return { privateKey: describeKey(pair.privateKey), publicKey: describeKey(pair.publicKey) };
        }),
      selfSignedCertificate: (input: {
        key: KeySpec;
        commonName: string;
        hash: 'sha256' | 'sha384' | 'sha512';
        validityDays?: number;
      }) =>
        withWebCrypto(env.log, async () => {
          const pair = await fixtureKeyPair({ ...input.key.algorithm, hash: input.key.algorithm.hash }, false, input.key.fixture);
          return selfSignedCertificate({
            publicKey: pair.publicKey,
            privateKey: pair.privateKey,
            commonName: input.commonName,
            hash: input.hash,
            validityDays: input.validityDays,
          });
        }),
      createTestSigner: (options?: Parameters<typeof createTestSigner>[0], data?: Uint8Array) =>
        withWebCrypto(env.log, async () => {
          const signer = await createTestSigner(options);
          const described = { ...describeSigner(signer), certificate: signer.certificate, privateKey: describeKey(signer.privateKey) };
          return data === undefined ? described : { ...described, signature: await signer.sign(data) };
        }),
      personalSigner: (
        input: Omit<Parameters<typeof personalSigner>[0], 'store'> & { store?: Parameters<typeof personalSigner>[0]['store'];
          },
        times = 1,
      ) =>
        withWebCrypto(env.log, async () => {
          const store = input.store ?? memoryKeyStore();
          const out: unknown[] = [];
          for (let i = 0; i < times; i += 1) {
            const signer = await personalSigner({ ...input, store });
            out.push({ ...describeSigner(signer), certificate: signer.certificate, subject: signer.subject });
          }
          return out;
        }),
      certificateSubject: (der: Uint8Array) => certificateSubject(der),
      certificateCommonName: (der: Uint8Array) => certificateCommonName(der),
      holderNameOf: (der: Uint8Array) => holderNameOf(der),
      signatureQualificationOf: (...args: Parameters<typeof signatureQualificationOf>) => signatureQualificationOf(...args),
      timestampQualificationOf: (...args: Parameters<typeof timestampQualificationOf>) => timestampQualificationOf(...args),
      agreedQualification: (...args: Parameters<typeof agreedQualification>) => agreedQualification(...args),
      isQualificationAnswer: (...args: Parameters<typeof isQualificationAnswer>) => isQualificationAnswer(...args),
      isQualificationTime: (value: unknown) => isQualificationTime(value),
      qualificationFor: (spec: TrustSpec, request: QualificationRequest) => qualificationFor(trustOf(spec)!, request),
      // The member itself, where `qualificationFor` would read its answer: null when the port has none.
      askQualification: async (spec: TrustSpec, request: QualificationRequest) => {
        const port = trustOf(spec)!;
        return port.qualification ? await port.qualification(request) : null;
      },
      validateCertificatePath: (input: Parameters<typeof validateCertificatePath>[0]) => validateCertificatePath(input),
      createTestTimestampAuthority: (options?: Parameters<typeof createTestTimestampAuthority>[0]) =>
        withWebCrypto(env.log, async () => {
          const authority = await createTestTimestampAuthority(options);
          return { kind: authority.kind, certificate: authority.certificate };
        }),
      },
      };
    },
  };
}

registerPlugin('signature-core', { factory: (_config, env) => signaturePlugin(env) });

// ── function cases ───────────────────────────────────────────────────────────

const parseFns = {
  parseDetachedCms: (cms: Uint8Array) => parseDetachedCms(cms),
  profileFor: (subFilter: 'adbe.pkcs7.detached' | 'ETSI.CAdES.detached') => profileFor(subFilter),
  certificateCommonName: (der: Uint8Array) => certificateCommonName(der),
};

const parseCases: FunctionCase[] = [
  ...Object.keys(fixtures.cms).map((name) => ({
    name: `parse-${name}`,
    fn: 'parseDetachedCms',
    args: [cmsArg(name)],
  })),
  {
    name: 'parse-empty',
    covers: 'An empty CMS is refused before BER parsing.',
    fn: 'parseDetachedCms',
    args: [$b('')],
  },
  {
    name: 'parse-trailing-zeros',
    covers: 'The /Contents padding after the CMS is ignored: BER parsing reads the first element.',
    fn: 'parseDetachedCms',
    args: [$b(b64(new Uint8Array([...bytesOf(fixtures.cms.rsaCades), ...new Uint8Array(64)])))],
  },
  { name: 'profile-pkcs7', fn: 'profileFor', args: ['adbe.pkcs7.detached'] },
  { name: 'profile-cades', fn: 'profileFor', args: ['ETSI.CAdES.detached'] },
  ...[
    'leaf', 'root', 'corpus', 'noCommonName', 'emptyCommonName', 'integerCommonName', 'bmpCommonName', 'leafP256',
    'universalStringCommonName', 'utf8AccentedCommonName', 'rdnSequence', 'attributeAsSet', 'attributeOneMember', 'signatureAsOctets',
  ].map((name) => ({
    name: `common-name-${name}`,
    fn: 'certificateCommonName',
    args: [certArg(name)],
  })),
  {
    name: 'common-name-not-der',
    covers: "A certificate that is not BER throws pkijs's AsnError.",
    fn: 'certificateCommonName',
    args: [$b('AQID')],
  },
  {
    name: 'common-name-not-certificate',
    covers: 'BER that is not a certificate throws.',
    fn: 'certificateCommonName',
    args: [$b(b64(new Uint8Array([0x30, 0x03, 0x02, 0x01, 0x05])))],
  },
];

// ── scenario helpers ─────────────────────────────────────────────────────────

const plugins = [{ factory: 'signature-core' }];
const JAN_2026 = Date.UTC(2026, 0, 15);
const start: Step = { op: 'call', target: 'kernel', method: 'start' };
const toJan2026: Step = { op: 'advance', ms: JAN_2026 };
const openDoc: Step = { op: 'call', target: 'documents', method: 'open', args: [{ kind: 'bytes', id: 'd', bytes: $b('') }] };
export const call = (method: string, ...args: unknown[]): Step => ({ op: 'call', target: { token: 'signature-core' }, method, args });

/** Why these cases record no state; see `ScenarioCase` in `../scenario`. */
const UNSNAPSHOTTED = {
  snapshot: 'none',
  reason:
    'signature-core is a probe plugin with no slice. Each case compares the outcome and settled value of the core function it calls, and any engine reads it makes.',
} as const;

/** One scenario: the plugin, the clock at 2026-01-15, then `steps`. */
export function scenario(name: string, covers: string, steps: Step[], engine?: Record<string, FakeDocumentSpec>): ScenarioCase {
  return {
    name,
    covers,
    plugins,
    ...UNSNAPSHOTTED,
    awaitCalls: true,
    ...(engine ? { engine: { documents: engine } } : {}),
    steps: [start, toJan2026, ...(engine ? [openDoc] : []), ...steps],
  };
}

export const rawSignerArg = (chain: string[], algorithm: RawSigner['algorithm'], hash: RawSigner['hash'], answer: unknown) => ({
  kind: 'raw',
  certificateChain: chain.map(certArg),
  algorithm,
  hash,
  sign: { $fn: 'raw.sign', ...(answer as object) },
});

export const prepared = (over: Record<string, unknown> = {}) => ({
  signingId: 'signing-1',
  digest: $b(b64(digestBytes(32, 3))),
  algorithm: 'sha256',
  byteRange: [0, 100, 8292, 50],
  contentsSizeBytes: 8192,
  subFilter: 'ETSI.CAdES.detached',
  expectedVersion: { baseSha256: 'base', editsVersion: 0 },
  expiresAt: null,
  ...over,
});

// ── verify ───────────────────────────────────────────────────────────────────

const verifyNames = [
  'rsaCades', 'rsaPkcs7', 'rsaSha384', 'rsaSha512', 'psssha256', 'psssha384', 'psssha512', 'rsa8192', 'pss8192',
  'ecP256', 'ecP384', 'ecP521', 'ecP256Sha512', 'pdfCertified', 'pdfApproval', 'pdfCompat', 'skiSid', 'withTimestamp',
  'unknownSignatureAlgorithm', 'sha1Digest', 'rsaCadesTampered', 'ecP256Tampered', 'ecP256GarbageSignature',
  'ecP256NotSequence', 'rsaShortSignature', 'essMismatch', 'essExplicitSha256', 'essSha1', 'essNoHash',
  'contentTypeNotData', 'contentTypeEmpty', 'noSignedAttrs', 'unknownDigest', 'twoSigners', 'noCertificates',
  'notSignedData', 'truncated', 'unknownCurve', 'ecNoParams', 'dsaKey',
  // Keys labelled with algorithms that are not key algorithms, then ECDSA and RSA-PSS encodings.
  'rsaKeyAsSha256WithRsa', 'rsaKeyAsOaep', 'rsaKeyAsEcdh', 'rsaKeyAsAesCbc', 'rsaKeyAsAesGcm', 'rsaKeyAsAesCfb', 'rsaKeyAsAesKw',
  'rsaKeyAsHmac', 'rsaKeyAsDh', 'rsaKeyAsSha1', 'rsaKeyAsPbkdf2', 'ecKeyAsEcdsaSha512', 'ecdsaSAsOctets', 'ecdsaRPadded',
  'ecdsaZeroIntegers', 'ecP521Sha384', 'pssSaltZero', 'pssSalt256', 'pssSha1', 'pssSha1ParamsOverSha256', 'pssUnknownHash',
];
const verifyCases: ScenarioCase[] = verifyNames.map((name) =>
  scenario(`verify-${name}`, `verifyCmsSignature over the ${name} fixture.`, [call('verifyCmsSignature', cmsArg(name))]),
);

// ── build ────────────────────────────────────────────────────────────────────

export const leafChain = ['leaf', 'inter'];
export const buildInput = async (over: {
  key?: string;
  chain?: string[];
  algorithm?: RawSigner['algorithm'];
  hash?: RawSigner['hash'];
  signerHash?: RawSigner['hash'];
  profile?: 'pkcs7' | 'cades-b';
  signingTime?: number;
  digest?: Uint8Array;
  answer?: unknown;
  claimedAttributes?: RawSigner['claimedAttributes'];
}) => {
  const hash = over.hash ?? 'sha256';
  const signerHash = over.signerHash ?? hash;
  const algorithm = over.algorithm ?? 'RSA-PKCS1-v1_5';
  const chain = over.chain ?? leafChain;
  const profile = over.profile ?? 'cades-b';
  const digest = over.digest ?? digestBytes(DIGEST_LENGTH[hash], 3);
  const answer =
    over.answer ??
    ({
      resolves: $b(
        await signatureFor({ key: over.key ?? 'leaf', chain, algorithm, hash, profile, digest, signingTime: over.signingTime, claimedAttributes: over.claimedAttributes }),
      ),
    } as const);
  return {
    digest: $b(b64(digest)),
    hash,
    profile,
    ...(over.signingTime === undefined ? {} : { signingTime: iso(over.signingTime) }),
    signer: {
      ...rawSignerArg(chain, algorithm, signerHash, answer),
      ...(over.claimedAttributes
        ? { claimedAttributes: over.claimedAttributes.map(({ oid, values }) => ({ oid, values: values.map((value) => $b(b64(value))) })) }
        : {}),
    },
  };
};

const SEPT_2026 = Date.UTC(2026, 8, 11);
const SIGNING_TIMES = [
  Date.UTC(1950, 0, 1, 0, 0, 1), Date.UTC(1970, 0, 1), Date.UTC(1984, 1, 29, 6, 7, 8), Date.UTC(1999, 11, 31, 23, 59, 59, 999),
  Date.UTC(2000, 0, 1), Date.UTC(2000, 1, 29, 13, 45, 27), Date.UTC(2000, 2, 1, 1, 2, 3), Date.UTC(2023, 11, 31, 12),
  Date.UTC(2024, 0, 1), Date.UTC(2024, 1, 28), Date.UTC(2024, 1, 29), Date.UTC(2024, 2, 1), Date.UTC(2049, 11, 31, 23, 59, 59),
  ...Array.from({ length: 12 }, (_, month) => Date.UTC(1988, month, 1, month, month * 5, month * 4)),
  ...Array.from({ length: 12 }, (_, month) => Date.UTC(2037, month, 31 - (month % 3), 23 - month, 59 - month, 1 + month)),
  // Outside 1900 to 2099 asn1js writes a year of more than two characters as nothing, or a negative one.
  Date.UTC(2100, 0, 1, 1, 1, 1), Date.UTC(1899, 11, 31, 22, 58, 57), Date.UTC(1890, 5, 15),
  // Before 1 March of year 0 the day count is negative.
  Date.UTC(-5, 6, 20, 3, 4, 5), Date.UTC(-1, 1, 28, 12),
];
// A PKCS#7 build whose signer answers nothing: only the attributes matter.
const PKCS7_NO_SIGNATURE = await buildInput({ profile: 'pkcs7', answer: { resolves: $b('') } });
const buildCases: ScenarioCase[] = [
  scenario('build-rsa-cades', 'A CAdES-B CMS: content-type, message-digest and ESS signing-certificate-v2, signed over the attribute SET.', [
    call('buildDetachedCms', await buildInput({})),
  ]),
  scenario('build-rsa-pkcs7-time', 'A PKCS#7 CMS carries the signing-time attribute it was given, as UTCTime.', [
    call('buildDetachedCms', await buildInput({ profile: 'pkcs7', signingTime: SEPT_2026 })),
  ]),
  scenario('build-rsa-pkcs7-no-time', 'A PKCS#7 CMS without a signing time has only content-type and message-digest.', [
    call('buildDetachedCms', await buildInput({ profile: 'pkcs7' })),
  ]),
  scenario('build-cades-ignores-time', 'CAdES never carries signing-time, even when one is passed.', [
    call('buildDetachedCms', await buildInput({ signingTime: SEPT_2026 })),
  ]),
  scenario('build-rsa-sha384', 'sha384WithRSAEncryption and a 48-byte digest.', [
    call('buildDetachedCms', await buildInput({ hash: 'sha384' })),
  ]),
  scenario('build-rsa-sha512', 'sha512WithRSAEncryption and a 64-byte digest.', [
    call('buildDetachedCms', await buildInput({ hash: 'sha512' })),
  ]),
  ...(['sha256', 'sha384', 'sha512'] as const).map((hash) =>
    scenario(`build-pss-${hash}`, `RSASSA-PSS parameters for ${hash}: hash, MGF1 over the same hash, salt the hash length.`, []),
  ),
  scenario('build-ecdsa-p256', 'ECDSA: the raw r||s becomes a DER SEQUENCE of two INTEGERs.', []),
  scenario('build-ecdsa-p384', 'ECDSA over P-384 with SHA-384.', []),
  scenario('build-ecdsa-p521', 'ECDSA over P-521 in a PKCS#7 CMS; r and s are 66 bytes each.', []),
  scenario('build-ecdsa-odd-length', 'An ECDSA answer of odd length encodes as an empty signature.', [
    call('buildDetachedCms', await buildInput({ algorithm: 'ECDSA', chain: ['leafP256'], answer: { resolves: $b('AQID') } })),
  ]),
  scenario('build-ecdsa-leading-zeros', 'Leading zero bytes of r and s are stripped, and a high bit gets a zero byte.', [
    call(
      'buildDetachedCms',
      await buildInput({
        algorithm: 'ECDSA',
        chain: ['leafP256'],
        answer: { resolves: $b(b64(new Uint8Array(64).map((_, i) => (i < 3 ? 0 : i === 32 ? 0x80 : i)))) },
      }),
    ),
  ]),
  scenario('build-wrong-digest-length', 'A digest whose length does not fit the hash is refused before anything is signed.', [
    call('buildDetachedCms', await buildInput({ digest: digestBytes(20, 3), answer: { resolves: $b('') } })),
  ]),
  scenario('build-signer-hash-mismatch', 'A signer that hashes with another algorithm than the document was prepared with is refused.', [
    call('buildDetachedCms', await buildInput({ signerHash: 'sha384', answer: { resolves: $b('') } })),
  ]),
  scenario('build-no-certificate', 'A signer without a certificate is refused.', [
    call('buildDetachedCms', await buildInput({ chain: [], answer: { resolves: $b('') } })),
  ]),
  scenario('build-signer-rejects', 'A signer that rejects rejects the build with its error.', [
    call('buildDetachedCms', await buildInput({ answer: { rejects: { name: 'NotAllowedError', message: 'user cancelled' } } })),
  ]),
  scenario('build-signature-128-bytes', 'A 128-byte signature takes a long-form length.', [
    call('buildDetachedCms', await buildInput({ answer: { resolves: $b(b64(new Uint8Array(128).map((_, i) => i))) } })),
  ]),
  scenario(
    'build-signing-times',
    'Signing times across the UTCTime range: leap days, era and month edges, and a time of day.',
    SIGNING_TIMES.map((signingTime) => call('buildDetachedCms', { ...PKCS7_NO_SIGNATURE, signingTime: iso(signingTime) })),
  ),
  scenario('build-bad-certificate',
    "A chain entry that is not a certificate throws pkijs's error.", [
    call('buildDetachedCms', {
      ...(await buildInput({ answer: { resolves: $b('') } })),
      signer: { kind: 'raw', certificateChain: [$b('AQID')], algorithm: 'RSA-PKCS1-v1_5', hash: 'sha256', sign: { $fn: 'raw.sign', resolves: $b('') } },
    }),
  ]),
];
// The PSS and ECDSA builds answer from the recorded signatures, keyed by the bytes signed.
const recorded: Record<string, Parameters<typeof buildInput>[0]> = {
  'build-pss-sha256': { algorithm: 'RSA-PSS', hash: 'sha256' },
  'build-pss-sha384': { algorithm: 'RSA-PSS', hash: 'sha384' },
  'build-pss-sha512': { algorithm: 'RSA-PSS', hash: 'sha512' },
  'build-ecdsa-p256': { algorithm: 'ECDSA', key: 'p256', chain: ['leafP256', 'inter'] },
  'build-ecdsa-p384': { algorithm: 'ECDSA', key: 'p384', chain: ['leafP384', 'inter'], hash: 'sha384' },
  'build-ecdsa-p521': { algorithm: 'ECDSA', key: 'p521', chain: ['leafP521', 'inter'], hash: 'sha512', profile: 'pkcs7' },
};
for (const scenarioCase of buildCases) {
  const over = recorded[scenarioCase.name];
  if (over) (scenarioCase.steps as Step[]).push(call('buildDetachedCms', await buildInput(over)));
}

// ── the completion gate ──────────────────────────────────────────────────────

const gate = (cms: unknown, profile: 'pkcs7' | 'cades-b', over: Record<string, unknown> = {}) =>
  call('verifyForCompletion', { cms, prepared: prepared(over), profile });
const gateCases: ScenarioCase[] = [
  scenario('gate-cades-ok', 'A CAdES CMS over the prepared digest passes.', [gate(cmsArg('rsaCades'), 'cades-b')]),
  scenario('gate-pkcs7-ok', 'A PKCS#7 CMS passes the PKCS#7 profile, signing-time and all.', [gate(cmsArg('rsaPkcs7'), 'pkcs7')]),
  scenario('gate-too-large', 'A CMS bigger than the reserved /Contents is refused first.', [gate(cmsArg('rsaCades'), 'cades-b', { contentsSizeBytes: 100 })]),
  scenario('gate-malformed',
    "A CMS that does not parse is `malformed`, with the parser's message.", [gate(cmsArg('twoSigners'), 'cades-b')]),
  scenario('gate-malformed-type-error', 'A parser failure that is not a CmsError reports its text.', [gate(cmsArg('contentTypeEmpty'), 'cades-b')]),
  scenario('gate-algorithm-mismatch', 'A CMS digesting with another algorithm than prepared.', [gate(cmsArg('rsaSha384'), 'cades-b')]),
  scenario('gate-digest-mismatch', 'A CMS whose message digest is not the prepared digest.', [
    gate(cmsArg('rsaCades'), 'cades-b', { digest: $b(b64(digestBytes(32, 4))) }),
  ]),
  scenario('gate-digest-length-mismatch', 'A prepared digest of another length is a digest mismatch, not an error.', [
    gate(cmsArg('rsaCades'), 'cades-b', { digest: $b(b64(digestBytes(31, 3))) }),
  ]),
  scenario('gate-cades-without-ess', 'CAdES requires signing-certificate-v2.', [gate(cmsArg('rsaPkcs7NoTime'), 'cades-b')]),
  scenario('gate-cades-with-time', 'PAdES forbids signing-time; checked after the ESS attribute.', [gate(cmsArg('cadesWithTime'), 'cades-b')]),
  scenario('gate-pkcs7-with-time', 'The same CMS is refused for its signature, not its profile, under PKCS#7.', [gate(cmsArg('generalizedTime'), 'pkcs7')]),
  scenario('gate-signature-invalid', 'A signature that does not verify.', [gate(cmsArg('rsaCadesTampered'), 'cades-b')]),
  scenario('gate-exact-size', 'A CMS exactly as large as the reserved /Contents fits.', [
    gate(cmsArg('rsaCades'), 'cades-b', { contentsSizeBytes: bytesOf(fixtures.cms.rsaCades).length }),
  ]),
  scenario('gate-fractional-size', 'A reserved size that is not whole prints as JavaScript prints it.', [
    gate(cmsArg('rsaCades'), 'cades-b', { contentsSizeBytes: 100.5 }),
  ]),
  scenario('gate-signature-unsupported', 'An unsupported algorithm is refused with its own detail.', [gate(cmsArg('unknownCurve'), 'cades-b')]),
];

// ── trust ────────────────────────────────────────────────────────────────────

const anchors = (...names: string[]) => ({ anchors: { $fn: 'trust.anchors', resolves: names.map(certArg) } });
const chain = (cms: string, trust: unknown, at?: unknown) =>
  at === undefined ? call('validateChain', cmsArg(cms), trust) : call('validateChain', cmsArg(cms), trust, at);
const trustCases: ScenarioCase[] = [
  scenario('trust-no-port', 'No trust port is `unknown`: nothing was checked.', [chain('rsaCades', null)]),
  scenario('trust-no-anchors', 'A port with no anchors is `unknown` too.', [chain('rsaCades', anchors())]),
  scenario('trust-anchors-reject', 'A port whose anchors() rejects rejects the validation.', [
    chain('rsaCades', { anchors: { $fn: 'trust.anchors', rejects: { message: 'trust list unavailable' } } }),
  ]),
  scenario('trust-bad-anchor', 'An anchor that is not a certificate rejects the validation.', [
    chain('rsaCades', { anchors: { $fn: 'trust.anchors', resolves: [$b('AQID')] } }),
  ]),
  scenario('trust-unparseable-cms',
    "A CMS that does not parse is `untrusted` with the parser's message.", [chain('twoSigners', anchors('root'))]),
  scenario('trust-root', 'The chain engine starts from the LAST certificate the CMS carries (the intermediate here) and reaches the root.', [
    chain('rsaCades', anchors('root')),
  ]),
  scenario('trust-root-with-root-carried', 'A carried copy of the anchor is dropped before the path is built.', [chain('withRoot', anchors('root'))]),
  scenario('trust-intermediate-last', 'Carried order decides the start: [leaf, root, inter] starts from the intermediate.', [
    chain('interFirst', anchors('root')),
  ]),
  scenario('trust-expired-leaf-not-checked', 'An expired signer followed by a valid intermediate is trusted: the signer is never on the path.', [
    chain('leafExpired', anchors('root')),
  ]),
  scenario('trust-leaf-only-root', 'A lone signer whose issuer is neither carried nor trusted has no path.', [chain('leafOnly', anchors('root'))]),
  scenario('trust-leaf-only-intermediate', 'A lone signer trusted through its issuer.', [chain('leafOnly', anchors('inter'))]),
  scenario('trust-intermediate-anchor-carried', 'A carried certificate that is itself an anchor is a path of two copies.', [
    chain('rsaCades', anchors('root', 'inter')),
  ]),
  scenario('trust-self-signed-anchor', 'A self-signed signer trusted directly.', [chain('selfSigned', anchors('selfSigned'))]),
  scenario('trust-self-signed-other', 'A self-signed signer with an unrelated anchor.', [chain('selfSigned', anchors('root'))]),
  scenario('trust-other-root', 'An unrelated root is no path.', [chain('rsaCades', anchors('otherRoot'))]),
  scenario('trust-by-issuer-name', 'A signer without an authority key identifier finds its issuer by name.', [chain('noAkiLeaf', anchors('inter'))]),
  scenario('trust-expired-intermediate', 'An expired certificate on the path.', [chain('interExpired', anchors('root'))]),
  scenario('trust-expired-signer', 'An expired lone signer.', [chain('expiredLeaf', anchors('inter'))]),
  scenario('trust-not-yet-valid', "A validation time before every certificate's notBefore.", [
    chain('rsaCades', anchors('root'), genTime(Date.UTC(2005, 0, 1))),
  ]),
  scenario('trust-at-timestamp', 'A validation time inside the validity window.', [
    chain('rsaCades', anchors('root'), genTime(Date.UTC(2030, 5, 1))),
  ]),
  scenario('trust-at-now', 'An explicit `now` is the clock.', [chain('rsaCades', anchors('root'), { kind: 'now' })]),
  scenario('trust-ca-without-basic-constraints', 'An issuer with keyCertSign but no BasicConstraints.', [
    chain('underNoBasicLeaf', anchors('interNoBasic')),
  ]),
  scenario('trust-ca-without-cert-sign', 'A CA whose key usage lacks keyCertSign.', [chain('underNoCertSignLeaf', anchors('interNoCertSign'))]),
  scenario('trust-ca-unknown-critical', 'A CA with a critical extension pkijs cannot parse.', [chain('underUnknownLeaf', anchors('interUnknownCritical'))]),
  scenario('trust-issuer-not-ca', 'An issuer that says it is not a CA.', [chain('underNotCaLeaf', anchors('interNotCa'))]),
  scenario('trust-wrong-issuer-name', 'Found by key identifier, refused by name chaining.', [chain('wrongIssuerNameLeaf', anchors('inter'))]),
  scenario('trust-pss-certificate', 'A certificate signed with RSASSA-PSS (SHA-384) verifies against its issuer.', [chain('pssCertLeaf', anchors('inter'))]),
  scenario('trust-ec-leaf', 'An EC signer issued by an RSA intermediate.', [chain('ecP256Leaf', anchors('inter'))]),
  scenario('trust-ec-self-signed', 'An EC self-signed signer with an unrelated anchor: its own ECDSA signature is checked first.', [
    chain('ecSelfSigned', anchors('root')),
  ]),
  scenario('trust-ec-self-signed-anchor', 'An EC self-signed signer trusted directly.', [chain('ecSelfSigned', anchors('selfSignedP256'))]),
];

// The chain engine's policy and name-constraint half: each CMS carries
// [signer, CA, sub-CA] under the root, so the path is sub-CA, CA, root.
for (const name of Object.keys(fixtures.cms).filter((n) => n.startsWith('policy-'))) {
  trustCases.push(
    scenario(`trust-${name}`, `Certificate policies and name constraints: the ${name.slice(7)} chain.`, [chain(name, anchors('root'))]),
  );
}

// The chain engine's rules one at a time, and its policy half on paths the loop above does not build.
trustCases.push(
  scenario('trust-at-not-before', 'A validation time exactly at notBefore is inside the window.', [
    chain('rsaCades', anchors('root'), genTime(Date.UTC(2020, 0, 1))),
  ]),
  scenario('trust-at-not-after', 'A validation time exactly at notAfter is inside the window.', [
    chain('rsaCades', anchors('root'), genTime(Date.UTC(2045, 0, 1))),
  ]),
  scenario('trust-tampered-signer', 'A signer whose certificate signature does not verify has no issuer.', [chain('leafTampered', anchors('inter'))]),
  scenario('trust-self-signed-twin', 'A valid self-signature makes the certificate its only issuer, even when an anchor holds its key and name.', [
    chain('selfSigned', anchors('selfSignedTwin')),
  ]),
  scenario('trust-self-named-other-key', 'A certificate named as its own issuer whose self-signature fails is issued by the anchor of that name.', [
    chain('twinCaLeaf', anchors('twinCaAnchor')),
  ]),
  scenario('trust-empty-aki', 'An empty authority key identifier finds the issuer by name.', [chain('leafEmptyAki', anchors('inter'))]),
  scenario('trust-aki-issuer-only', 'An authority key identifier naming only the issuer matches nothing.', [chain('leafAkiIssuerOnly', anchors('inter'))]),
  scenario('trust-ca-critical-not-ber', 'A CA whose critical extension does not parse is not a CA.', [
    chain('underUnknownLeaf', anchors('interCriticalNotBer')),
  ]),
  scenario('trust-sha1-certificate', 'A certificate signed with sha1WithRSAEncryption verifies against its issuer.', [chain('leafSha1Signed', anchors('inter'))]),
  scenario('trust-sha384-certificate', 'A certificate signed with sha384WithRSAEncryption.', [chain('leafSha384Signed', anchors('inter'))]),
  scenario('trust-sha512-certificate', 'A certificate signed with sha512WithRSAEncryption.', [chain('leafSha512Signed', anchors('inter'))]),
  scenario('trust-ec-issuer',
    "An RSA signer issued by an EC CA: the issuer key's curve comes from its parameters.", [
    chain('leafUnderEc', anchors('selfSignedP256')),
  ]),
  scenario('trust-ca-path-length-only', 'BasicConstraints with a path length and no cA is no CA.', [
    chain('underNoBasicLeaf', anchors('interPathLengthOnly')),
  ]),
  scenario('trust-two-anchor-issuers', 'Two anchors issue the signer: the first shortest path wins.', [chain('leafOnly', anchors('inter', 'interTwin'))]),
  scenario('trust-shorter-path', 'An anchor issuer and a carried issuer: the shorter path wins.', [
    chain('leafLastCarried', anchors('root', 'interSelfSigned')),
  ]),
  scenario('trust-policy-two-certificates', 'A two-certificate path still runs the policy checks.', [chain('leafInhibitsOwnMapping', anchors('inter'))]),
  scenario('trust-anchor-constraints-ignored',
    "The anchor's own name constraints are not applied.", [chain('leafOnly', anchors('interExcludingLeaf'))]),
  // Cross-signed and reissued certificates (upstream #1209, trust.test.ts).
  scenario('trust-cross-signed-anchor', 'A signer is trusted through its anchor when the CMS carries a cross-signed copy of it, in either order, and when that copy expired.', [
    chain('crossAnchorCaFirst', anchors('crossAnchor')),
    chain('crossAnchorCopyFirst', anchors('crossAnchor')),
    chain('crossAnchorCopyExpiredCaFirst', anchors('crossAnchor')),
    chain('crossAnchorCopyExpiredFirst', anchors('crossAnchor')),
  ]),
  scenario('trust-cross-signed-intermediate', 'A cross-signed intermediate whose other issuer is not offered validates through the one that is.', [
    chain('crossIntOriginalFirst', anchors('crossIntRoot')),
    chain('crossIntCopyFirst', anchors('crossIntRoot')),
  ]),
  scenario('trust-rolled-over-root', 'A root rolled over to a new key leads to the old root.', [chain('rollover', anchors('rolloverOldRoot'))]),
  scenario('trust-cross-signed-dead-end', 'A dead end at the cross-signed copy is named when no anchor is reached.', [
    chain('crossAnchorCaFirst', anchors('crossUnrelatedRoot')),
  ]),
  scenario('trust-cross-signed-fails-at-anchor', 'A path that reaches the anchor and fails there is not blamed on the copy.', [
    chain('crossAnchorExpired', anchors('crossAnchor')),
  ]),
  scenario('trust-issued-each-other', 'Certificates that issued each other end the search, with a way out and without one.', [
    chain('loopWithWayOut', anchors('loopRoot')),
    chain('loopWithout', anchors('loopRoot')),
  ]),
  scenario('trust-cyclic-issuers', 'Two CAs over one key that issue each other\'s children: the search toward the anchor ends.', [
    chain('cyclicIssuers', anchors('root')),
  ]),
);

// ── sign ─────────────────────────────────────────────────────────────────────

/**
 * A document with no validation data: `validateSignatures` reads the security store before it
 * judges (`readValidationPool`, 67ed292a6). Sticky, so a case that never validates leaves it
 * unasked.
 */
const NO_VALIDATION_INFO: ResponseSpec = {
  path: 'signatures.getValidationInfo',
  value: { certificates: [], ocspResponses: [], crls: [] },
};
export const signDoc = (responses: ResponseSpec[], services = ['signatures']): Record<string, FakeDocumentSpec> => ({
  d: { pages: [], services, responses: services.length
      ? [...responses, NO_VALIDATION_INFO]
      : [
          ...responses,
          ...['prepare', 'list'].map((method) => ({
            path: `signatures.${method}`,
            error: { name: 'EngineError', code: 'Unsupported', message: 'unsupported' },
          })),
        ],
  },
});
export const completed = { status: 'completed', signature: { index: 0, fieldName: 'Sig1' }, version: { sha256: 'new', sizeBytes: 10 } };
const field = { kind: 'fqn', name: 'Sig1' };
const rsaAnswer = async (profile: 'pkcs7' | 'cades-b', signingTime?: number, digest = digestBytes(32, 3), hash: RawSigner['hash'] = 'sha256') => ({
  resolves: $b(await signatureFor({ key: 'leaf', chain: leafChain, algorithm: 'RSA-PKCS1-v1_5', hash, profile, digest, signingTime })),
});
export const signCall = (input: Record<string, unknown>) => {
  const { signer, ...rest } = input;
  return call('sign', 'd', { field, ...rest, key: signer });
};
const cmsSigner = (answer: unknown) => ({ kind: 'cms', sign: { $fn: 'cms.sign', ...(answer as object) } });

const signCases: ScenarioCase[] = [
  scenario('sign-no-service', 'An engine without signatures refuses at once.', [
    signCall({ signer: cmsSigner({ resolves: cmsArg('rsaCades') }) }),
  ], signDoc([], [])),
  scenario('sign-raw-cades',
    "prepare with CAdES and the signer's hash, build, gate, complete.", [
    signCall({ signer: rawSignerArg(leafChain, 'RSA-PKCS1-v1_5', 'sha256', await rsaAnswer('cades-b')) }),
  ], signDoc([
    { path: 'signatures.prepare', value: prepared() },
    { path: 'signatures.complete', value: completed },
  ])),
  scenario('sign-raw-pkcs7', 'The PKCS#7 sub-filter builds with signing-time from the clock.', [
    signCall({
      subFilter: 'adbe.pkcs7.detached',
      signer: rawSignerArg(leafChain, 'RSA-PKCS1-v1_5', 'sha256', await rsaAnswer('pkcs7', JAN_2026)),
    }),
  ], signDoc([
    { path: 'signatures.prepare', value: prepared({ subFilter: 'adbe.pkcs7.detached' }) },
    { path: 'signatures.complete', value: completed },
  ])),
  scenario('sign-raw-sha384',
    "A raw signer's hash is the prepared digest when none is asked for.", [
    signCall({
      signer: rawSignerArg(leafChain, 'RSA-PKCS1-v1_5', 'sha384', await rsaAnswer('cades-b', undefined, digestBytes(48, 3), 'sha384')),
    }),
  ], signDoc([
    { path: 'signatures.prepare', value: prepared({ algorithm: 'sha384', digest: $b(b64(digestBytes(48, 3))) }) },
    { path: 'signatures.complete', value: completed },
  ])),
  scenario('sign-cms-signer', 'A CMS signer gets the digest, algorithm and sub-filter; sha256 unless asked.', [
    signCall({ contentsSizeBytes: 16384, signer: cmsSigner({ resolves: cmsArg('rsaCades') }) }),
  ], signDoc([
    { path: 'signatures.prepare', value: prepared() },
    { path: 'signatures.complete', value: completed },
  ])),
  scenario('sign-explicit-digest', 'An explicit digest is passed to prepare as is.', [
    signCall({ digest: 'sha512', signer: cmsSigner({ resolves: cmsArg('rsaCades') }) }),
  ], signDoc([
    { path: 'signatures.prepare', value: prepared() },
    { path: 'signatures.complete', value: completed },
  ])),
  scenario('sign-gate-refuses', 'A CMS the gate refuses aborts the signing and rejects with SigningError.', [
    signCall({ signer: cmsSigner({ resolves: cmsArg('rsaSha384') }) }),
  ], signDoc([
    { path: 'signatures.prepare', value: prepared() },
    { path: 'signatures.cancel', value: { status: 'aborted' } },
  ])),
  scenario('sign-signer-rejects', 'A signer failure aborts and rethrows.', [
    signCall({ signer: cmsSigner({ rejects: { name: 'NetworkError', message: 'signing service down' } }) }),
  ], signDoc([
    { path: 'signatures.prepare', value: prepared() },
    { path: 'signatures.cancel', value: { status: 'aborted' } },
  ])),
  scenario('sign-complete-rejects', 'A failed complete aborts and rethrows the engine error.', [
    signCall({ signer: cmsSigner({ resolves: cmsArg('rsaCades') }) }),
  ], signDoc([
    { path: 'signatures.prepare', value: prepared() },
    { path: 'signatures.complete', error: { name: 'EngineError', message: 'stale base', code: 'StaleBase' } },
    { path: 'signatures.cancel', value: { status: 'already-completed' } },
  ])),
  scenario('sign-abort-rejects', 'An abort that fails is swallowed; the original error wins.', [
    signCall({ signer: cmsSigner({ resolves: cmsArg('twoSigners') }) }),
  ], signDoc([
    { path: 'signatures.prepare', value: prepared() },
    { path: 'signatures.cancel', error: { message: 'gone' } },
  ])),
  scenario('sign-prepare-rejects', 'A failed prepare rejects without an abort.', [
    signCall({ signer: cmsSigner({ resolves: cmsArg('rsaCades') }) }),
  ], signDoc([{ path: 'signatures.prepare', error: { name: 'EngineError', message: 'field is signed', code: 'Conflict' } }])),
  scenario('sign-raw-sha1-prepared', 'A raw signer over a document prepared with SHA-1 is refused by the build.', [
    signCall({ signer: rawSignerArg(leafChain, 'RSA-PKCS1-v1_5', 'sha256', { resolves: $b('') }) }),
  ], signDoc([
    { path: 'signatures.prepare', value: prepared({ algorithm: 'sha1' }) },
    { path: 'signatures.cancel', value: { status: 'aborted' } },
  ])),
  scenario('sign-build-throws', 'A raw signer whose build throws aborts.', [
    signCall({ signer: rawSignerArg([], 'RSA-PKCS1-v1_5', 'sha256', { resolves: $b('') }) }),
  ], signDoc([
    { path: 'signatures.prepare', value: prepared() },
    { path: 'signatures.cancel', value: { status: 'aborted' } },
  ])),
];

// ── the room sign() reserves (#1208) ─────────────────────────────────────────

/**
 * upstream `room.test.ts` over the scripted document: `prepare` refuses, so each call shows the
 * `contentsSizeBytes` it was asked to prepare with (in the engine trace) or the refusal that
 * came before it, and no key is asked to sign. The fixture chains are `chainOf()`'s
 * (`fixtures/signature/generate.ts`, "The room a signing reserves").
 */
export const roomDoc = () =>
  signDoc([{ path: 'signatures.prepare', error: { name: 'EngineError', code: 'Conflict', message: 'stop after prepare' } }]);
const roomChain = (name: string, length: number) => Array.from({ length }, (_, depth) => `room${name}${depth}`);
export const unasked = { resolves: $b('') };
const roomKey = (name: string, length: number, algorithm: RawSigner['algorithm']) =>
  rawSignerArg(roomChain(name, length), algorithm, 'sha256', unasked);
export const declaring = (fn: string, maxCmsBytes?: number) => ({
  kind: 'cms',
  ...(maxCmsBytes !== undefined ? { maxCmsBytes } : {}),
  sign: { $fn: fn, ...unasked },
});
/** The size `buildDetachedCms` gives `chain`'s key with its longest signature: the boundary. */
export const roomMeasured = (
  chain: string[],
  algorithm: RawSigner['algorithm'],
  signatureLength: number,
  profile: 'pkcs7' | 'cades-b' = 'cades-b',
  claims?: RawSigner['claimedAttributes'],
) =>
  detachedCmsSize({
    hash: 'sha256',
    profile,
    signer: { certificateChain: chain.map((name) => bytesOf(fixtures.certs[name]!)), algorithm },
    signatureLength,
    claims: claimsAttribute(claims, profile),
    signingTime: profile === 'pkcs7' ? new Date(JAN_2026).toISOString() : undefined,
  });
const roomKeys: [string, RawSigner['algorithm'], number][] = [
  ['Rsa2048', 'RSA-PKCS1-v1_5', 256],
  ['Rsa4096', 'RSA-PKCS1-v1_5', 512],
  ['P256', 'ECDSA', 64],
  ['P384', 'ECDSA', 96],
];
const roomCases: ScenarioCase[] = [
  ...roomKeys.map(([name, algorithm, signatureLength]) =>
    scenario(`room-raw-${name.toLowerCase()}`,
      `A ${name} chain of one to four certificates is measured: a room a byte short is refused, the measured one is asked for, and a small chain keeps the defaults (none, or 16384 with an authority).`,
      roomChain(name, 4).flatMap((_, index) => {
        const key = roomKey(name, index + 1, algorithm);
        const longest = roomMeasured(roomChain(name, index + 1), algorithm, signatureLength);
        return [
          signCall({ contentsSizeBytes: longest - 1, signer: key }),
          signCall({ contentsSizeBytes: longest, signer: key }),
          signCall({ signer: key }),
          signCall({ signer: key, timestampAuthority: declaring('tsa.sign') }),
        ];
      }),
      roomDoc()),
  ),
  scenario('room-large-chain', 'A chain larger than the default gets its size rounded up, and a token 10 KB more, or its authority\'s maxCmsBytes.', [
    signCall({ signer: roomKey('Pad2500', 4, 'RSA-PKCS1-v1_5') }),
    signCall({ signer: roomKey('Pad2500', 4, 'RSA-PKCS1-v1_5'), timestampAuthority: declaring('tsa.sign') }),
    signCall({ signer: roomKey('Pad2500', 4, 'RSA-PKCS1-v1_5'), timestampAuthority: declaring('tsa.sign', 3000) }),
  ], roomDoc()),
  scenario('room-pkcs7', 'The PKCS#7 profile carries a signing time, and is measured with it.', (() => {
    const longest = roomMeasured(roomChain('Rsa2048', 1), 'RSA-PKCS1-v1_5', 256, 'pkcs7');
    const key = roomKey('Rsa2048', 1, 'RSA-PKCS1-v1_5');
    return [
      signCall({ subFilter: 'adbe.pkcs7.detached', contentsSizeBytes: longest - 1, signer: key }),
      signCall({ subFilter: 'adbe.pkcs7.detached', contentsSizeBytes: longest, signer: key }),
    ];
  })(), roomDoc()),
  scenario('room-past-16k', 'A raw key whose signature and token need more than 16 KB gets the room they need; 16384 asked for is prepared as asked.', [
    signCall({ signer: roomKey('Pad3000', 4, 'RSA-PKCS1-v1_5'), timestampAuthority: declaring('tsa.sign') }),
    signCall({ signer: roomKey('Pad3000', 4, 'RSA-PKCS1-v1_5'), timestampAuthority: declaring('tsa.sign'), contentsSizeBytes: 16384 }),
  ], roomDoc()),
  scenario('room-refused-before-prepare', 'A room a raw key cannot fit is refused before anything is prepared, with the room to ask for.', [
    signCall({ signer: rawSignerArg(leafChain, 'RSA-PKCS1-v1_5', 'sha256', unasked), contentsSizeBytes: 1024 }),
  ], roomDoc()),
  scenario('room-cms-key', "A CMS key's maxCmsBytes is the room it gets, with an authority's token on top; a size the defaults hold, or none, gets the defaults.", [
    signCall({ signer: declaring('cms.sign', 12_000) }),
    signCall({ signer: declaring('cms.sign', 12_000), timestampAuthority: declaring('tsa.sign') }),
    signCall({ signer: declaring('cms.sign', 12_000), timestampAuthority: declaring('tsa.sign', 3000) }),
    signCall({ signer: declaring('cms.sign', 1000) }),
    signCall({ signer: declaring('cms.sign', 1000), timestampAuthority: declaring('tsa.sign') }),
    signCall({ signer: declaring('cms.sign') }),
    signCall({ signer: declaring('cms.sign'), timestampAuthority: declaring('tsa.sign') }),
  ], roomDoc()),
  scenario('room-call-wins', "The room a call asks for wins over a key's maxCmsBytes.", [
    signCall({ signer: declaring('cms.sign', 12_000), contentsSizeBytes: 4096 }),
  ], roomDoc()),
  scenario('room-document-timestamp', "A document timestamp's room is its authority's maxCmsBytes.", [
    signCall({ kind: 'timestamp', signer: declaring('tsa.sign', 9000) }),
    signCall({ kind: 'timestamp', signer: declaring('tsa.sign') }),
  ], roomDoc()),
  scenario('room-rfc3161-raw-key', "A raw key asked for an ETSI.RFC3161 signature is not measured: it gets the room asked for, or the engine's default.", [
    signCall({ subFilter: 'ETSI.RFC3161', signer: roomKey('Rsa2048', 1, 'RSA-PKCS1-v1_5') }),
    signCall({ subFilter: 'ETSI.RFC3161', signer: roomKey('Rsa2048', 1, 'RSA-PKCS1-v1_5'), contentsSizeBytes: 4096 }),
  ], roomDoc()),
  scenario('room-raw-past-4mib', 'A raw key whose signature passes 4 MiB is refused before anything is prepared, asked for a room or not: no room holds it.', (() => {
    // One padded certificate repeated until the measured CMS passes 4 MiB: no fixture that large.
    const one = roomMeasured(roomChain('Pad3000', 1), 'RSA-PKCS1-v1_5', 256);
    const two = roomMeasured([...roomChain('Pad3000', 1), 'roomPad30000'], 'RSA-PKCS1-v1_5', 256);
    const length = Math.ceil((4 * 1024 * 1024 - one) / (two - one)) + 2;
    const key = rawSignerArg(Array.from({ length }, () => 'roomPad30000'), 'RSA-PKCS1-v1_5', 'sha256', unasked);
    return [
      signCall({ signer: key }),
      signCall({ signer: key, contentsSizeBytes: 4 * 1024 * 1024 }),
    ];
  })(), roomDoc()),
  scenario('room-max-cms-no-size', 'A maxCmsBytes that is no size is refused before anything is prepared, on a key or on an authority.',
    [0, 1.5, 4 * 1024 * 1024 + 1].flatMap((maxCmsBytes) => [
      signCall({ signer: declaring('cms.sign', maxCmsBytes) }),
      signCall({
        signer: rawSignerArg(leafChain, 'RSA-PKCS1-v1_5', 'sha256', unasked),
        timestampAuthority: declaring('tsa.sign', maxCmsBytes),
      }),
    ]),
    roomDoc()),
];

// ── validateSignatures ───────────────────────────────────────────────────────

const sigDto = (over: Record<string, unknown> = {}) => ({
  index: 0,
  field,
  fieldName: 'Sig1',
  widget: null,
  signed: true,
  kind: 'signature',
  filter: 'Adobe.PPKLite',
  subFilter: 'ETSI.CAdES.detached',
  byteRange: [0, 100, 8292, 50],
  contentsSizeBytes: 8192,
  coverage: 'whole-revision',
  revisionIndex: 0,
  signer: { name: 'Conformance Signer' },
  docMdp: null,
  catalogCertification: false,
  fieldMdp: null,
  lock: null,
  seedValue: null,
  ...over,
});
const snapshot = (signatures: unknown[], over: Record<string, unknown> = {}) => ({
  chainValid: true,
  revisions: [{ index: 0 }],
  signatures,
  protection: {},
  ...over,
});
const analysis = (current: Record<string, unknown>, over: Record<string, unknown> = {}) => ({
  current,
  basis: { source: 'persisted' },
  later: { revisionCount: 0, undoneObjectNumbers: [] },
  ...over,
});
const goodDigest = $b(b64(digestBytes(32, 3)));
const validate = (options?: unknown) =>
  options === undefined ? call('validateSignatures', 'd') : call('validateSignatures', 'd', options);
const contentsOf = (cms: string): ResponseSpec => ({ path: 'signatures.getContents', value: cmsArg(cms) });
const digestAnswer: ResponseSpec = { path: 'signatures.getDigest', value: goodDigest };

const validateCases: ScenarioCase[] = [
  scenario('validate-no-service', 'An engine without signatures refuses.', [validate()], signDoc([], [])),
  scenario('validate-empty', 'No signatures, no verdicts.', [validate()], signDoc([{ path: 'signatures.list', value: snapshot([]) }])),
  scenario('validate-valid-untrusted', 'Intact, verifying, no trust port, sealing the last revision: `valid-untrusted`, unchanged.', [validate()], signDoc([
    { path: 'signatures.list', value: snapshot([sigDto(), sigDto({ index: 1, signed: false, fieldName: 'Empty' })]) },
    contentsOf('rsaCades'),
    digestAnswer,
  ])),
  scenario('validate-trusted', 'With an anchor that validates: `valid`.', [validate({ trust: anchors('root') })], signDoc([
    { path: 'signatures.list', value: snapshot([sigDto()]) },
    contentsOf('rsaCades'),
    digestAnswer,
  ])),
  scenario('validate-untrusted-reason', 'A chain that fails carries its reason.', [validate({ trust: anchors('otherRoot') })], signDoc([
    { path: 'signatures.list', value: snapshot([sigDto()]) },
    contentsOf('rsaCades'),
    digestAnswer,
  ])),
  scenario('validate-digest-mismatch', 'Bytes that do not hash to the message digest: integrity invalid.', [validate()], signDoc([
    { path: 'signatures.list', value: snapshot([sigDto()]) },
    contentsOf('rsaCades'),
    { path: 'signatures.getDigest', value: $b(b64(digestBytes(32, 9))) },
  ])),
  scenario('validate-partial-coverage', 'Partial coverage is invalid even when the digest matches.', [validate()], signDoc([
    { path: 'signatures.list', value: snapshot([sigDto({ coverage: 'partial' })]) },
    contentsOf('rsaCades'),
    digestAnswer,
  ])),
  scenario('validate-chain-invalid', 'A broken revision chain makes integrity indeterminate without reading the CMS.', [validate()], signDoc([
    { path: 'signatures.list', value: snapshot([sigDto()], { chainValid: false }) },
  ])),
  scenario('validate-signed-by-truthiness', 'Only a truthy `signed` is judged, whatever its type: null, 0 and the empty string are skipped; 1, a string, an object and an array are not.', [validate()], signDoc([
    { path: 'signatures.list', value: snapshot([
      sigDto({ index: 0, signed: null }),
      sigDto({ index: 1, signed: 0 }),
      sigDto({ index: 2, signed: '' }),
      sigDto({ index: 3, signed: 1 }),
      sigDto({ index: 4, signed: 'x' }),
      sigDto({ index: 5, signed: {} }),
      sigDto({ index: 6, signed: [] }),
    ], { chainValid: false }) },
  ])),
  scenario('validate-coverage-malformed', 'Malformed coverage on a valid chain is invalid.', [validate()], signDoc([
    { path: 'signatures.list', value: snapshot([sigDto({ coverage: 'malformed' })]) },
  ])),
  scenario('validate-unsupported-cms', 'A CMS this engine cannot read is indeterminate, not tampering.', [validate()], signDoc([
    { path: 'signatures.list', value: snapshot([sigDto()]) },
    contentsOf('twoSigners'),
  ])),
  scenario('validate-malformed-cms', 'A malformed CMS is invalid.', [validate()], signDoc([
    { path: 'signatures.list', value: snapshot([sigDto()]) },
    contentsOf('noCertificates'),
  ])),
  scenario('validate-contents-rejects', 'An engine failure reading the CMS is indeterminate.', [validate()], signDoc([
    { path: 'signatures.list', value: snapshot([sigDto()]) },
    { path: 'signatures.getContents', error: { name: 'EngineError', message: 'io', code: 'Io' } },
  ])),
  scenario('validate-crypto-invalid', 'A signature that does not verify is invalid.', [validate()], signDoc([
    { path: 'signatures.list', value: snapshot([sigDto()]) },
    contentsOf('rsaCadesTampered'),
    digestAnswer,
  ])),
  scenario('validate-crypto-unsupported', 'An unsupported algorithm is indeterminate.', [validate()], signDoc([
    { path: 'signatures.list', value: snapshot([sigDto()]) },
    contentsOf('unknownCurve'),
    digestAnswer,
  ])),
  scenario('validate-no-revision', 'A signature that seals no whole revision has indeterminate modifications.', [validate()], signDoc([
    { path: 'signatures.list', value: snapshot([sigDto({ revisionIndex: null })]) },
    contentsOf('rsaCades'),
    digestAnswer,
  ])),
  scenario('validate-forbidden', 'A forbidden change after the signature: invalid, with the object and rule.', [validate()], signDoc([
    { path: 'signatures.list', value: snapshot([sigDto()], { revisions: [{ index: 0 }, { index: 1 }] }) },
    contentsOf('rsaCades'),
    digestAnswer,
    {
      path: 'signatures.analyze',
      value: analysis(
        { verdict: 'forbidden', primary: { verdict: 'forbidden', objectNumber: 12, rule: 'page-content', detail: 'content stream replaced' } },
        { later: { revisionCount: 1, undoneObjectNumbers: [] } },
      ),
    },
  ])),
  scenario('validate-forbidden-no-detail', 'A forbidden primary without detail.', [validate()], signDoc([
    { path: 'signatures.list', value: snapshot([sigDto()], { revisions: [{ index: 0 }, { index: 1 }] }) },
    contentsOf('rsaCades'),
    digestAnswer,
    { path: 'signatures.analyze', value: analysis({ verdict: 'forbidden', primary: { verdict: 'forbidden', objectNumber: 3, rule: 'catalog' } }) },
  ])),
  scenario('validate-incomplete', 'An incomplete primary: indeterminate, with its detail.', [validate()], signDoc([
    { path: 'signatures.list', value: snapshot([sigDto()], { revisions: [{ index: 0 }, { index: 1 }] }) },
    contentsOf('rsaCades'),
    digestAnswer,
    { path: 'signatures.analyze', value: analysis({ verdict: 'indeterminate', primary: { verdict: 'incomplete', objectNumber: 7, detail: 'stream too large' } }) },
  ])),
  scenario('validate-incomplete-no-detail', 'An incomplete primary without detail says so.', [validate()], signDoc([
    { path: 'signatures.list', value: snapshot([sigDto()], { revisions: [{ index: 0 }, { index: 1 }] }) },
    contentsOf('rsaCades'),
    digestAnswer,
    { path: 'signatures.analyze', value: analysis({ verdict: 'indeterminate', primary: { verdict: 'incomplete', objectNumber: 7 } }) },
  ])),
  scenario('validate-permitted-undone', 'Permitted later changes, some undone; the working copy was asked for.', [
    validate({ until: 'working-copy', validationTime: genTime(Date.UTC(2030, 5, 1)) }),
  ], signDoc([
    { path: 'signatures.list', value: snapshot([sigDto()]) },
    contentsOf('rsaCades'),
    digestAnswer,
    {
      path: 'signatures.analyze',
      value: analysis(
        { verdict: 'permitted', primary: { verdict: 'permitted', objectNumber: 4 } },
        { basis: { source: 'working-copy' }, later: { revisionCount: 2, undoneObjectNumbers: [4] } },
      ),
    },
  ])),
  scenario('validate-analyze-rejects', 'A failed analysis is indeterminate with its message.', [validate()], signDoc([
    { path: 'signatures.list', value: snapshot([sigDto()], { revisions: [{ index: 0 }, { index: 1 }] }) },
    contentsOf('rsaCades'),
    digestAnswer,
    { path: 'signatures.analyze', error: { message: 'revision 1 unreadable' } },
  ])),
];

// ── signers ──────────────────────────────────────────────────────────────────

const rsaKey = (hash = 'SHA-256', name = 'RSASSA-PKCS1-v1_5'): KeySpec => ({ fixture: 'leaf', algorithm: { name, hash } });
const toSign = $b(b64(new TextEncoder().encode('signed attributes')));
const signerCases: ScenarioCase[] = [
  scenario('remote-signer', 'remoteSigner forwards the request to the port and answers with its CMS.', [
    call('remoteSign', { sign: { $fn: 'remote.sign', resolves: cmsArg('rsaCades') } }, {
      digest: goodDigest, algorithm: 'sha256', subFilter: 'ETSI.CAdES.detached',
    }),
  ]),
  scenario('memory-key-store', 'The memory store loads null, then what was saved, until it is removed.', [
    call('memoryKeyStore', [
      { op: 'load', subject: 'Ada' },
      { op: 'save', subject: 'Ada', record: { certificate: certArg('selfSigned') } },
      { op: 'load', subject: 'Ada' },
      { op: 'load', subject: 'Grace' },
      { op: 'remove', subject: 'Ada' },
      { op: 'load', subject: 'Ada' },
    ]),
  ]),
  ...(['SHA-256', 'SHA-384', 'SHA-512'] as const).map((hash) =>
    scenario(`webcrypto-rsa-${hash}`, `An RSASSA-PKCS1-v1_5 key's own hash (${hash}) decides the signer's hash.`, [
      call('webCryptoSigner', rsaKey(hash), [certArg('leaf')], 'sha512', toSign),
    ]),
  ),
  scenario('webcrypto-pss', 'An RSA-PSS key signs with the salt length of its hash.', [
    call('webCryptoSigner', rsaKey('SHA-384', 'RSA-PSS'), [certArg('leaf')], undefined, toSign),
  ]),
  scenario('webcrypto-ecdsa-default-hash', 'An ECDSA key carries no hash: sha256 unless given.', [
    call('webCryptoSigner', { fixture: 'p256', algorithm: { name: 'ECDSA', namedCurve: 'P-256' } }, [certArg('leafP256')], undefined, toSign),
  ]),
  scenario('webcrypto-ecdsa-hash', 'An ECDSA signer with an explicit hash.', [
    call('webCryptoSigner', { fixture: 'p384', algorithm: { name: 'ECDSA', namedCurve: 'P-384' } }, [certArg('leafP384')], 'sha384', toSign),
  ]),
  scenario('webcrypto-unsupported-algorithm', 'A key WebCrypto signs with but this package does not.', [
    call('webCryptoSigner', { fake: true, algorithm: { name: 'Ed25519' } }, [certArg('leaf')]),
  ]),
  scenario('webcrypto-unsupported-hash', 'An RSA key hashing with SHA-1.', [
    call('webCryptoSigner', { fake: true, algorithm: { name: 'RSASSA-PKCS1-v1_5', hash: { name: 'SHA-1' } } as never }, [certArg('leaf')]),
  ]),
  ...(
    [
      ['RSA-PKCS1-v1_5', 'sha256', true],
      ['RSA-PSS', 'sha384', false],
      ['ECDSA', 'sha512', false],
    ] as const
  ).map(([algorithm, hash, extractable]) =>
    scenario(`generate-${algorithm}`, `generateSigningKeyPair's WebCrypto parameters for ${algorithm}.`, [
      call('generateSigningKeyPair', algorithm, hash, extractable),
    ]),
  ),
  scenario('self-signed-rsa', 'A self-signed certificate over an RSA key: serial from getRandomValues, a day back to a year ahead.', [
    call('selfSignedCertificate', { key: rsaKey(), commonName: 'Ada Lovelace', hash: 'sha256' }),
  ]),
  scenario('self-signed-rsa-sha512-days',
    "The key's own hash wins over the one passed; a custom validity.", [
    call('selfSignedCertificate', { key: rsaKey('SHA-512'), commonName: 'Grace Hopper', hash: 'sha256', validityDays: 30 }),
  ]),
  scenario('self-signed-rsa-sha1', 'An RSA key hashing with SHA-1 signs its certificate with sha1WithRSAEncryption.', [
    call('selfSignedCertificate', { key: rsaKey('SHA-1'), commonName: 'Sha One', hash: 'sha256' }),
  ]),
  scenario('self-signed-validity-past-2100', 'A validity that ends after 2099 writes notAfter without its year, as asn1js does.', [
    call('selfSignedCertificate', { key: rsaKey(), commonName: 'Far Future', hash: 'sha256', validityDays: 30000 }),
  ]),
  scenario('self-signed-rsa-3072', 'A 3072-bit key: its 384-byte modulus survives the power-of-two rounding of the JWK import.', [
    call('selfSignedCertificate', { key: { ...rsaKey(), fixture: 'rsa3072' }, commonName: 'Long Key', hash: 'sha256' }),
  ]),
  ...(['P-384', 'P-521'] as const).map((namedCurve) =>
    scenario(`self-signed-ecdsa-${namedCurve}`, `A self-signed certificate over a ${namedCurve} key.`, [
      call('selfSignedCertificate', { key: { algorithm: { name: 'ECDSA', namedCurve } }, commonName: 'EC Person', hash: 'sha384' }),
    ]),
  ),
  scenario('self-signed-pss', 'A self-signed certificate over an RSA-PSS key.', [
    call('selfSignedCertificate', { key: rsaKey('SHA-384', 'RSA-PSS'), commonName: 'PSS Person', hash: 'sha384' }),
  ]),
  scenario('self-signed-ecdsa', 'A self-signed certificate over an ECDSA key, signed with the hash passed.', [
    call('selfSignedCertificate', { key: { algorithm: { name: 'ECDSA', namedCurve: 'P-256' } }, commonName: 'EC Person', hash: 'sha384' }),
  ]),
  scenario('test-signer-default', 'createTestSigner: an extractable RSA key pair, a self-signed certificate, a signer over it.', [
    call('createTestSigner', undefined, toSign),
  ]),
  scenario('test-signer-ecdsa', 'createTestSigner with ECDSA and a name.', [
    call('createTestSigner', { algorithm: 'ECDSA', hash: 'sha384', commonName: 'EC Tester' }),
  ]),
  scenario('test-signer-pss', 'createTestSigner with RSA-PSS.', [call('createTestSigner', { algorithm: 'RSA-PSS', hash: 'sha512' })]),
  scenario('personal-signer-memory', 'personalSigner creates the identity on first use and reuses it on the second.', [
    call('personalSigner', { subject: 'Ada Lovelace' }, 2),
  ]),
  scenario('personal-signer-store-port', 'personalSigner asks the store, generates a non-extractable key, and saves the record.', [
    call('personalSigner', {
      subject: 'Grace Hopper',
      algorithm: 'ECDSA',
      hash: 'sha384',
      store: {
        load: { $fn: 'store.load', resolves: null },
        save: { $fn: 'store.save', resolves: { $undefined: true } },
        remove: { $fn: 'store.remove', resolves: { $undefined: true } },
      },
    }),
  ]),
  scenario('personal-signer-store-fails', 'A store that cannot save rejects.', [
    call('personalSigner', {
      subject: 'Grace Hopper',
      store: {
        load: { $fn: 'store.load', resolves: null },
        save: { $fn: 'store.save', rejects: { name: 'QuotaExceededError', message: 'full' } },
        remove: { $fn: 'store.remove', resolves: { $undefined: true } },
      },
    }),
  ]),
  // The subject readers of upstream's packages/core/signature/test/signers/self-signed.test.ts
  // (2026-12-18 CU-SB1), one case per test, over the `subject*` fixture certificates its
  // `createIdentity` calls describe.
  scenario('signers-reads-every-part-of-the-subject-by-name-however-its-text-is-encoded',
    'certificateSubject reads each part by its OID, as UTF8String, PrintableString or IA5String (self-signed.test.ts:23).', [
    call('certificateSubject', certArg('subjectEveryPart')),
  ]),
  scenario('signers-a-part-the-subject-does-not-have-is-null',
    'certificateSubject: a subject with only a common name, then one with only an organization (self-signed.test.ts:46).', [
    call('certificateSubject', certArg('subjectCommonNameOnly')),
    call('certificateSubject', certArg('subjectOrganizationOnly')),
  ]),
  scenario('signers-a-part-without-text-is-null-as-one-that-is-not-there',
    'certificateSubject: an empty common name is null (self-signed.test.ts:59).', [
    call('certificateSubject', certArg('subjectEmptyCommonName')),
  ]),
  scenario('signers-a-part-the-subject-gives-twice-is-the-first-one',
    'certificateSubject: of two organizational units, the first (self-signed.test.ts:67).', [
    call('certificateSubject', certArg('subjectUnitTwice')),
  ]),
  scenario('signers-serial-number-is-the-subjects-own-not-the-certificates-serial-number',
    "certificateSubject: the subject's serialNumber attribute, and null for a subject without one (self-signed.test.ts:78).", [
    call('certificateSubject', certArg('subjectSerialNumber')),
    call('certificateSubject', certArg('subjectAcmeOnly')),
  ]),
  scenario('signers-throws-for-bytes-that-are-not-a-certificate',
    'certificateSubject throws for BER that is not a certificate (self-signed.test.ts:90).', [
    call('certificateSubject', $b(b64(new Uint8Array([0x30, 0x03, 0x02, 0x01, 0x05])))),
  ]),
  scenario('signers-is-the-subjects-common-name-or-null-when-it-has-none',
    'certificateCommonName: a person with an organization, then an organization alone (self-signed.test.ts:96).', [
    call('certificateCommonName', certArg('subjectPerson')),
    call('certificateCommonName', certArg('subjectOrganizationOnly')),
  ]),
  scenario('signers-is-the-common-name-the-organization-without-one-and-null-without-either',
    'holderNameOf: a person, a company, and a subject with only a country (self-signed.test.ts:111).', [
    call('holderNameOf', certArg('subjectPerson')),
    call('holderNameOf', certArg('subjectCompany')),
    call('holderNameOf', certArg('subjectNameless')),
  ]),
  scenario('signers-self-signed-country',
    "createTestTimestampAuthority with a country: a PrintableString countryName before the common name, in the certificate's issuer and subject.", [
    call('createTestTimestampAuthority', { country: 'DE' }),
  ]),
];

// ── timestamps over HTTP, the revocation route, token verdicts ──────────────

/** The fixture `leaf` key as a timestamp authority: what the scripted endpoints sign tokens with. */
const leafAuthority: RawSigner = {
  kind: 'raw',
  certificateChain: [bytesOf(fixtures.certs.leaf!)],
  algorithm: 'RSA-PKCS1-v1_5',
  hash: 'sha256',
  sign: async (data) => rawSignature('leaf', 'RSA-PKCS1-v1_5', 'sha256', data),
};
/** The nonce `httpTimestampAuthority` sends under the scripted WebCrypto: eight 0x5a octets. */
const SCRIPTED_NONCE = new Uint8Array(8).fill(0x5a);
const TSA_DIGEST = digestBytes(32, 11);
const TSA_URL = 'https://tsa.example/stamp';
const tsaRequest = (over: Record<string, unknown> = {}) => ({
  digest: $b(b64(TSA_DIGEST)),
  algorithm: 'sha256',
  subFilter: 'ETSI.RFC3161',
  ...over,
});
const der = (tag: number, content: Uint8Array) => {
  const length = content.byteLength < 0x80 ? [content.byteLength] : [0x82, content.byteLength >> 8, content.byteLength & 0xff];
  return new Uint8Array([tag, ...length, ...content]);
};
/** A TimeStampResp that grants, with `token`. */
const grantedReply = (token: Uint8Array) =>
  $b(b64(der(0x30, new Uint8Array([...der(0x30, new Uint8Array([0x02, 0x01, 0x00])), ...token]))));
/** A TimeStampResp that rejects, naming the failure at `bit`, with a status text. */
const rejectedReply = (bit: number) => {
  const bits = new Uint8Array(Math.floor(bit / 8) + 1);
  bits[bit >> 3]! |= 0x80 >> (bit & 7);
  const text = der(0x30, der(0x0c, new TextEncoder().encode('try another hash')));
  const status = der(0x30, new Uint8Array([0x02, 0x01, 0x02, ...text, ...der(0x03, new Uint8Array([0, ...bits]))]));
  return $b(b64(der(0x30, status)));
};
const token = (over: Partial<Parameters<typeof buildTestToken>[0]> = {}) =>
  buildTestToken({
    digest: TSA_DIGEST,
    authority: leafAuthority,
    genTime: new Date(Date.UTC(2026, 0, 15, 12)),
    nonce: SCRIPTED_NONCE,
    ...over,
  });
const reply = (status: number, body?: unknown) => ({ status, ...(body === undefined ? {} : { body }) });
const jsonBody = (value: unknown) => $b(Buffer.from(JSON.stringify(value)).toString('base64'));
const ROUTE = 'https://app.example/revocation';

const longTermCases: ScenarioCase[] = [
  scenario('tsa-granted', 'httpTimestampAuthority: the RFC 3161 query it sends (D-1), and a granted reply with the nonce echoed.', [
    call('timestampHttp', { url: TSA_URL, retries: 0 }, tsaRequest(), [reply(200, grantedReply(await token()))]),
  ]),
  scenario('tsa-policy-headers', 'A policy and headers are sent; a token under another policy is refused.', [
    call(
      'timestampHttp',
      { url: TSA_URL, policy: '1.2.3.4', headers: { authorization: 'Bearer t', 'x-tenant': 'a' }, retries: 0 },
      tsaRequest(),
      [reply(200, grantedReply(await token()))],
    ),
  ]),
  scenario('tsa-policy-kept', 'A token under the policy asked for is the answer.', [
    call('timestampHttp', { url: TSA_URL, policy: '1.2.3.4', retries: 0 }, tsaRequest(), [
      reply(200, grantedReply(await token({ policy: '1.2.3.4' }))),
    ]),
  ]),
  scenario('tsa-sha384', 'A sha384 digest is asked for under sha384; a sha256 token for it is refused.', [
    call('timestampHttp', { url: TSA_URL, hash: 'sha384', retries: 0 }, tsaRequest({ digest: $b(b64(digestBytes(48, 2))), algorithm: 'sha384' }), [
      reply(200, grantedReply(await token())),
    ]),
  ]),
  scenario('tsa-other-digest', 'A token over another digest is refused.', [
    call('timestampHttp', { url: TSA_URL, retries: 0 }, tsaRequest(), [reply(200, grantedReply(await token({ digest: digestBytes(32, 99) })))]),
  ]),
  scenario('tsa-no-nonce', 'A token without the nonce sent does not answer this request.', [
    call('timestampHttp', { url: TSA_URL, retries: 0 }, tsaRequest(), [reply(200, grantedReply(await token({ nonce: undefined })))]),
  ]),
  scenario('tsa-rejected', 'A rejection names its failure and status text.', [
    call('timestampHttp', { url: TSA_URL, retries: 0 }, tsaRequest(), [reply(200, rejectedReply(0)), reply(200, rejectedReply(30))]),
  ]),
  scenario('tsa-rejected-unnamed-failure', 'A failure bit with no name.', [
    call('timestampHttp', { url: TSA_URL, retries: 0 }, tsaRequest(), [reply(200, rejectedReply(30))]),
  ]),
  scenario('tsa-granted-without-token', 'A grant without a token.', [
    call('timestampHttp', { url: TSA_URL, retries: 0 }, tsaRequest(), [reply(200, $b('MAUwAwIBAA=='))]),
  ]),
  scenario('tsa-unreadable', 'A reply that is no timestamp response, and a token that is no token.', [
    call('timestampHttp', { url: TSA_URL, retries: 0 }, tsaRequest(), [reply(200, $b('AQID'))]),
    call('timestampHttp', { url: TSA_URL, retries: 0 }, tsaRequest(), [reply(200, grantedReply(der(0x30, new Uint8Array([0x02, 0x01, 0x05]))))]),
  ]),
  scenario('tsa-http-statuses', 'A 4xx is a refusal; a 5xx, a 429 or a failure is no answer.', [
    call('timestampHttp', { url: TSA_URL, retries: 0 }, tsaRequest(), [reply(403)]),
    call('timestampHttp', { url: TSA_URL, retries: 0 }, tsaRequest(), [reply(503)]),
    call('timestampHttp', { url: TSA_URL, retries: 0 }, tsaRequest(), [reply(429)]),
    call('timestampHttp', { url: TSA_URL, retries: 0 }, tsaRequest(), [{ fail: 'getaddrinfo ENOTFOUND tsa.example' }]),
  ]),
  scenario('tsa-not-a-signer', 'A timestamp authority asked for a document signature.', [
    call('timestampHttp', { url: TSA_URL }, tsaRequest({ subFilter: 'ETSI.CAdES.detached' }), []),
  ]),
  scenario('route-ocsp', 'httpRevocationSource: the route request for an OCSP question (D-2), and the answer passed on.', [
    call('revocationRoute', { url: ROUTE, retries: 0 }, { kind: 'ocsp', url: 'http://ocsp.example', body: $b('MAMCAQE=') }, [reply(200, $b('BAUG'))]),
  ]),
  scenario('route-crl-issuer', 'The route request for a CRL and for an issuer, with headers.', [
    call('revocationRoute', { url: ROUTE, headers: { 'x-session': 's1' }, retries: 0 }, { kind: 'crl', url: 'http://crl.example/a.crl' }, [reply(200, $b('AQ=='))]),
    call('revocationRoute', { url: ROUTE, retries: 0 }, { kind: 'issuer', url: 'http://ca.example/ca.cer' }, [reply(200, $b('Ag=='))]),
  ]),
  scenario('route-refusals', 'A route that refuses, with and without its JSON; a 5xx, a 429 and a failure are no answer.', [
    call('revocationRoute', { url: ROUTE, retries: 0 }, { kind: 'crl', url: 'http://crl.example/a.crl' }, [
      reply(400, jsonBody({ reason: 'address', message: 'that address is not allowed' })),
    ]),
    call('revocationRoute', { url: ROUTE, retries: 0 }, { kind: 'crl', url: 'http://crl.example/a.crl' }, [reply(404, $b('bm8='))]),
    call('revocationRoute', { url: ROUTE, retries: 0 }, { kind: 'crl', url: 'http://crl.example/a.crl' }, [
      reply(502, jsonBody({ message: 'the authority did not answer' })),
    ]),
    call('revocationRoute', { url: ROUTE, retries: 0 }, { kind: 'crl', url: 'http://crl.example/a.crl' }, [reply(429)]),
    call('revocationRoute', { url: ROUTE, retries: 0 }, { kind: 'crl', url: 'http://crl.example/a.crl' }, [{ fail: 'connection refused' }]),
  ]),
  scenario('token-verdicts', 'verifyTimestampToken: without trust, trusting the authority, over another digest, and unreadable.', [
    call('verifyTimestampToken', { token: $b(b64(await token())), digest: $b(b64(TSA_DIGEST)), algorithm: 'sha256' }),
    call('verifyTimestampToken', {
      token: $b(b64(await token())),
      digest: $b(b64(TSA_DIGEST)),
      algorithm: 'sha256',
      trust: anchors('leaf'),
    }),
    call('verifyTimestampToken', { token: $b(b64(await token())), digest: $b(b64(digestBytes(32, 1))), algorithm: 'sha256', trust: anchors('root') }),
    call('verifyTimestampToken', { token: $b(b64(await token())), digest: $b(b64(TSA_DIGEST)), algorithm: 'sha384' }),
    call('verifyTimestampToken', { token: $b('AQID'), digest: $b(b64(TSA_DIGEST)), algorithm: 'sha256' }),
    call('verifyTimestampToken', {
      token: $b(b64(await token({ binding: null }))),
      digest: $b(b64(TSA_DIGEST)),
      algorithm: 'sha256',
    }),
  ]),
  scenario('ecdsa-raw-from-der', 'ecdsaRawFromDer: DER to r || s, and the bytes it refuses.', [
    call('ecdsaRawFromDer', $b(b64(der(0x30, new Uint8Array([...der(0x02, new Uint8Array([0, 0x80, 1])), ...der(0x02, new Uint8Array([5]))])))), 'P-256'),
    call('ecdsaRawFromDer', $b(b64(der(0x31, new Uint8Array([...der(0x02, new Uint8Array([1])), ...der(0x02, new Uint8Array([2]))])))), 'P-256'),
    call('ecdsaRawFromDer', $b(b64(der(0x30, der(0x02, new Uint8Array([1]))))), 'P-384'),
    call('ecdsaRawFromDer', $b(b64(der(0x30, new Uint8Array([...der(0x02, new Uint8Array(33).fill(1)), ...der(0x02, new Uint8Array([2]))])))), 'P-256'),
    call('ecdsaRawFromDer', $b('MAU='), 'P-521'),
  ]),
];

// ── revocation answers, long-term validation, addValidationInfo ─────────────

/**
 * A test certificate authority and what it serves, made once under the scripted WebCrypto with
 * its clock at 2026-01-15 (upstream `8a143eecf`), so every byte is the same each run: a signer
 * it vouches for and one it withdrew a day before, their OCSP answers and its CRL, and a CAdES
 * signature by each.
 */
const authority = await withWebCrypto(() => {}, async () => {
  const at = new Date(JAN_2026);
  const ca = await createTestCertificateAuthority({ now: () => at });
  const good = await ca.issueSigner({ commonName: 'Long-Term Signer' });
  const withdrawn = await ca.issueSigner({ commonName: 'Withdrawn Signer' });
  ca.revoke(withdrawn, { at: new Date(JAN_2026 - 24 * 3600 * 1000), reason: 'key-compromise' });
  const root = certificateFromDer(ca.certificate);
  const ocspFor = async (certificate: Uint8Array) =>
    ca.revocation.fetch({
      kind: 'ocsp',
      url: 'http://test-authority.example/ocsp',
      body: await buildOcspRequest(certificateFromDer(certificate), root),
    });
  const digest = digestBytes(32, 21);
  const cmsBy = (signer: typeof good) => buildDetachedCms({ digest, hash: 'sha256', profile: 'cades-b', signer });
  const made = {
    root: ca.certificate,
    good: good.certificate,
    ocspGood: await ocspFor(good.certificate),
    ocspWithdrawn: await ocspFor(withdrawn.certificate),
    ocspUnknown: await ocspFor(ca.certificate),
    crl: await ca.revocation.fetch({ kind: 'crl', url: 'http://test-authority.example/crl' }),
    issuer: await ca.revocation.fetch({ kind: 'issuer', url: 'http://test-authority.example/issuer' }),
    digest,
    cmsGood: await cmsBy(good),
    cmsWithdrawn: await cmsBy(withdrawn),
  };
  // Made last, so every answer above keeps its bytes: the signer withdrawn a minute before
  // the day, as upstream's `signature.test.ts:2254` revokes it.
  ca.revoke(good, { at: new Date(JAN_2026 - 60_000), reason: 'key-compromise' });
  const ocspRevoked = await ocspFor(good.certificate);
  // The signer once more, stating who it signs for.
  const claimedAttributes = [claimedEmailAddress('marcus@example.com'), claimedText('1.3.6.1.4.1.32473.2', 'Finance')];
  return { ...made, ocspRevoked, cmsClaiming: await cmsBy({ ...good, claimedAttributes }) };
});
const $bytesOf = (b64text: string) => bytesOf(b64text);
const ltvTrust = { anchors: { $fn: 'trust.anchors', resolves: [$b(b64(authority.root))] } };
const stored = (over: { certificates?: Uint8Array[]; ocspResponses?: Uint8Array[]; crls?: Uint8Array[] } = {}) => ({
  certificates: (over.certificates ?? []).map((d) => $b(b64(d))),
  ocspResponses: (over.ocspResponses ?? []).map((d) => $b(b64(d))),
  crls: (over.crls ?? []).map((d) => $b(b64(d))),
});
const ltvSignature = {
  index: 0,
  field: { kind: 'fqn', name: 'Sig1' },
  fieldName: 'Sig1',
  widget: null,
  signed: true,
  kind: 'signature',
  filter: 'Adobe.PPKLite',
  subFilter: 'ETSI.CAdES.detached',
  byteRange: [0, 100, 8292, 50],
  contentsSizeBytes: 8192,
  coverage: 'whole-revision',
  revisionIndex: 0,
  signer: { name: 'Long-Term Signer' },
  docMdp: null,
  catalogCertification: false,
  fieldMdp: null,
  lock: null,
  seedValue: null,
};
/** A document whose one signature is `cms`, with `info` as its validation data. */
const ltvDoc = (cms: Uint8Array, info: ReturnType<typeof stored>, more: ResponseSpec[] = []): Record<string, FakeDocumentSpec> => ({
  d: {
    pages: [],
    services: ['signatures'],
    responses: [
      { path: 'signatures.list', value: { chainValid: true, revisions: [{ index: 0 }], signatures: [ltvSignature], protection: {} } },
      { path: 'signatures.getValidationInfo', value: info },
      { path: 'signatures.getContents', value: $b(b64(cms)) },
      { path: 'signatures.getDigest', value: $b(b64(authority.digest)) },
      ...more,
    ],
  },
});
const stampedAt = { kind: 'timestamp', stampedAt: iso(JAN_2026), tokenVerified: true };
const source = (answer: Uint8Array | null) => ({
  fetch: answer
    ? { $fn: 'revocation.fetch', resolves: $b(b64(answer)) }
    : { $fn: 'revocation.fetch', rejects: { name: 'EngineError', code: 'Network', message: 'no answer', details: { source: 'x' } } },
});
const stores = (added: Record<string, number>): ResponseSpec => ({
  path: 'signatures.addValidationInfo',
  value: { added: { certificates: 0, ocspResponses: 0, crls: 0, ...added } },
});

const revocationCases: ScenarioCase[] = [
  scenario('ltv-ocsp-good', "A stored OCSP answer from the authority's responder says the signer was good.", [
    call('validateSignatures', 'd', { trust: ltvTrust, validationTime: stampedAt }),
  ], ltvDoc(authority.cmsGood, stored({ ocspResponses: [authority.ocspGood] }))),
  scenario('ltv-crl-shared-serial', 'Under the scripted WebCrypto every serial is 5a5a5a5a5a5a5a5a, so the CRL that withdraws one signer lists the other: a CRL entry matches by serial number alone.', [
    call('validateSignatures', 'd', { trust: ltvTrust, validationTime: stampedAt }),
  ], ltvDoc(authority.cmsGood, stored({ crls: [authority.crl] }))),
  scenario('ltv-withdrawn', 'The CRL says the signer was withdrawn the day before: revoked, and the verdict is invalid.', [
    call('validateSignatures', 'd', { trust: ltvTrust, validationTime: stampedAt }),
  ], ltvDoc(authority.cmsWithdrawn, stored({ ocspResponses: [authority.ocspWithdrawn], crls: [authority.crl] }))),
  scenario('ltv-answers-about-others', 'Bytes that are no answer say nothing; the authority answers by serial, the same for every certificate here, so its OCSP answers speak for the signer.', [
    call('validateSignatures', 'd', { trust: ltvTrust, validationTime: stampedAt }),
  ], ltvDoc(authority.cmsGood, stored({ ocspResponses: [authority.ocspUnknown, authority.ocspWithdrawn, $bytesOf('AQID')], crls: [$bytesOf('AQID')] }))),
  scenario('ltv-now-without-answers', 'Judged now with nothing stored: no answer speaks for now.', [
    call('validateSignatures', 'd', { trust: ltvTrust, validationTime: { kind: 'now' } }),
    call('validateSignatures', 'd', { trust: ltvTrust }),
  ], ltvDoc(authority.cmsGood, stored())),
  scenario('ltv-asks-the-source', 'validateSignatures with a revocation source asks it for what the file lacks, and uses the answer.', [
    call('validateSignatures', 'd', { trust: ltvTrust, validationTime: stampedAt, revocation: source(authority.ocspGood) }),
  ], ltvDoc(authority.cmsGood, stored())),
  scenario('collect-needs-trust', 'addValidationInfo without trust is refused before anything is asked.', [
    call('addValidationInfo', 'd', {}),
  ], ltvDoc(authority.cmsGood, stored())),
  scenario('collect-no-timestamp', 'All or nothing: a signature with no trusted timestamp is refused, and nothing is stored.', [
    call('addValidationInfo', 'd', { trust: ltvTrust, revocation: source(authority.ocspGood) }),
  ], ltvDoc(authority.cmsGood, stored(), [stores({})])),
  scenario('collect-partial', 'partial: what there is is stored, and the verdicts say what is missing.', [
    call('addValidationInfo', 'd', { trust: ltvTrust, revocation: source(authority.ocspGood), partial: true }),
  ], ltvDoc(authority.cmsGood, stored(), [stores({ certificates: 2 })])),
  scenario('collect-partial-unanswered', 'partial with a source that does not answer, and with known answers.', [
    call('addValidationInfo', 'd', { trust: ltvTrust, revocation: source(null), partial: true }),
    call('addValidationInfo', 'd', {
      trust: ltvTrust,
      known: { certificates: [$b(b64(authority.issuer))], ocspResponses: [$b(b64(authority.ocspGood))], crls: [$b(b64(authority.crl))] },
      partial: true,
      maxCrlBytes: 10,
    }),
  ], ltvDoc(authority.cmsGood, stored(), [stores({ certificates: 2 })])),
  scenario('collect-fields', 'fields picks the signatures to cover; a field with no signature is NotFound.', [
    call('addValidationInfo', 'd', { trust: ltvTrust, fields: [{ kind: 'fqn', name: 'Sig1' }], partial: true }),
    call('addValidationInfo', 'd', { trust: ltvTrust, fields: [{ kind: 'objectNumber', objectNumber: 9 }] }),
  ], ltvDoc(authority.cmsGood, stored(), [stores({ certificates: 2 })])),
];

// ── trusted timestamps, document timestamps, attaching, and answers in detail ─

const HOUR_MS = 3600 * 1000;
const TOKEN_TIME = JAN_2026 + HOUR_MS / 2;
/** The fixture timestamp authority as a raw key: what its tokens are signed with. */
const tsaRaw = (cert = 'tsa'): RawSigner => ({
  kind: 'raw',
  certificateChain: [bytesOf(fixtures.certs[cert]!)],
  algorithm: 'RSA-PKCS1-v1_5',
  hash: 'sha256',
  sign: async (data) => rawSignature('tsa', 'RSA-PKCS1-v1_5', 'sha256', data),
});
const sha256 = (bytes: Uint8Array) => new Uint8Array(createHash('sha256').update(bytes).digest());
const goodSignatureValue = signatureValueOf(parseCmsInternal(authority.cmsGood).signerInfo);
const stamp = (over: Partial<Parameters<typeof buildTestToken>[0]> = {}) =>
  buildTestToken({ digest: sha256(goodSignatureValue), authority: tsaRaw(), genTime: new Date(TOKEN_TIME), ...over });
const sigToken = await stamp();
const cmsStamped = addUnsignedAttribute(authority.cmsGood, timestampTokenAttribute(sigToken));
const cmsClaimingStamped = addUnsignedAttribute(
  authority.cmsClaiming,
  timestampTokenAttribute(await stamp({ digest: sha256(signatureValueOf(parseCmsInternal(authority.cmsClaiming).signerInfo)) })),
);
/**
 * The long-term fixtures `signature-plugin.ts` reuses: the authority's root, its signer and the
 * timestamp authority's certificate (base64), its OCSP answers for the signer (good, and once
 * withdrawn), the signed digest, the CAdES signature over it without and with the authority's
 * timestamp, that token, and the signature it is listed as.
 */
export const LONG_TERM = {
  root: b64(authority.root),
  good: b64(authority.good),
  tsa: fixtures.certs.tsa!,
  ocspGood: b64(authority.ocspGood),
  ocspRevoked: b64(authority.ocspRevoked),
  digest: b64(authority.digest),
  cms: b64(authority.cmsGood),
  token: b64(sigToken),
  cmsStamped: b64(cmsStamped),
  signature: ltvSignature,
};
const cmsWrongStamp = addUnsignedAttribute(authority.cmsGood, timestampTokenAttribute(await stamp({ digest: digestBytes(32, 5) })));
const docToken = await buildTestToken({
  digest: authority.digest,
  authority: tsaRaw(),
  genTime: new Date(TOKEN_TIME + HOUR_MS),
});
const tsTrust = (...extra: string[]) => ({
  anchors: { $fn: 'trust.anchors', resolves: [$b(b64(authority.root)), ...extra.map(certArg)] },
});
const tsaKey = (token: Uint8Array | null, hash?: string) => ({
  kind: 'cms',
  ...(hash ? { hash } : {}),
  sign: token ? { $fn: 'tsa.sign', resolves: $b(b64(token)) } : { $fn: 'tsa.sign', resolves: $b('AQID') },
});
const docTimestampSignature = {
  ...ltvSignature,
  index: 1,
  field: { kind: 'fqn', name: 'TS1' },
  fieldName: 'TS1',
  kind: 'timestamp',
  filter: 'Adobe.PPKLite',
  subFilter: 'ETSI.RFC3161',
  revisionIndex: 1,
  signer: null,
};
/** A signature in revision 0 and a document timestamp in revision 1 over the same bytes. */
const twoRevisionDoc = (info: ReturnType<typeof stored>, token = docToken): Record<string, FakeDocumentSpec> => ({
  d: {
    pages: [],
    services: ['signatures'],
    responses: [
      {
        path: 'signatures.list',
        value: { chainValid: true, revisions: [{ index: 0 }, { index: 1 }], signatures: [ltvSignature, docTimestampSignature], protection: {} },
      },
      { path: 'signatures.getValidationInfo', value: info },
      { path: 'signatures.getContents', args: [{ kind: 'fqn', name: 'Sig1' }], value: $b(b64(authority.cmsGood)) },
      { path: 'signatures.getContents', args: [{ kind: 'fqn', name: 'TS1' }], value: $b(b64(token)) },
      { path: 'signatures.getDigest', value: $b(b64(authority.digest)) },
      {
        path: 'signatures.analyze',
        value: { current: { verdict: 'permitted', primary: null }, basis: { source: 'persisted' }, later: { revisionCount: 1, undoneObjectNumbers: [] } },
      },
    ],
  },
});
const ltPrepared = (over: Record<string, unknown> = {}) =>
  prepared({ digest: $b(b64(authority.digest)), contentsSizeBytes: 16384, ...over });
const completes: ResponseSpec = { path: 'signatures.complete', value: { status: 'completed', signature: { index: 0, fieldName: 'Sig1' } } };

/**
 * Answers built with the test authority's builders under the scripted WebCrypto: a root and a
 * signer of their own, a delegated responder, and answers each branch of `checkRevocationAnswer`
 * takes. `wellFormed` is the issuer's own good answer, from which the malformed ones are cut.
 */
const answers = await withWebCrypto(() => {}, async () => {
  const at = new Date(JAN_2026);
  const keys = await generateSigningKeyPair('RSA-PKCS1-v1_5', 'sha256', true);
  const dates = { notBefore: new Date(JAN_2026 - 24 * HOUR_MS), notAfter: new Date(JAN_2026 + 365 * 24 * HOUR_MS) };
  const root: Issuer = {
    certificate: await issueCertificate({ kind: 'authority', commonName: 'Answers Root', publicKey: keys.publicKey, privateKey: keys.privateKey, ...dates }),
    privateKey: keys.privateKey,
  };
  const other: Issuer = {
    certificate: await issueCertificate({ kind: 'authority', commonName: 'Other Root', publicKey: keys.publicKey, privateKey: keys.privateKey, ...dates }),
    privateKey: keys.privateKey,
  };
  const signer = await issueCertificate({ kind: 'signer', commonName: 'Answers Signer', publicKey: keys.publicKey, issuer: root, ...dates });
  const responder: Issuer = {
    certificate: await issueCertificate({ kind: 'responder', commonName: 'Answers Responder', publicKey: keys.publicKey, issuer: root, ...dates }),
    privateKey: keys.privateKey,
  };
  const notResponder: Issuer = {
    certificate: await issueCertificate({ kind: 'signer', commonName: 'Not A Responder', publicKey: keys.publicKey, issuer: root, ...dates }),
    privateKey: keys.privateKey,
  };
  const expiredResponder: Issuer = {
    certificate: await issueCertificate({
      kind: 'responder', commonName: 'Expired Responder', publicKey: keys.publicKey, issuer: root,
      notBefore: new Date(JAN_2026 - 48 * HOUR_MS), notAfter: new Date(JAN_2026 - 24 * HOUR_MS),
    }),
    privateKey: keys.privateKey,
  };
  const foreignResponder: Issuer = {
    certificate: await issueCertificate({ kind: 'responder', commonName: 'Answers Responder', publicKey: keys.publicKey, issuer: other, ...dates }),
    privateKey: keys.privateKey,
  };
  const ocsp = (over: Partial<Parameters<typeof buildOcspResponse>[0]> = {}) =>
    buildOcspResponse({
      certificate: signer, issuer: root.certificate, signer: root, status: 'good',
      producedAt: at, thisUpdate: at, nextUpdate: new Date(JAN_2026 + HOUR_MS), ...over,
    });
  const crl = (over: Partial<Parameters<typeof buildCrl>[0]> = {}) =>
    buildCrl({ issuer: root, thisUpdate: at, nextUpdate: new Date(JAN_2026 + 7 * 24 * HOUR_MS), revoked: [], ...over });
  // pkijs is the signature package's dependency, not this tool's.
  const pkijs = await import('../../../../packages/core/signature/node_modules/pkijs/build/index.js');
  const make = (extnID: string, value: number[], critical = false) =>
    new pkijs.Extension({ extnID, critical, extnValue: new Uint8Array(value).buffer });
  const der = (cert: { toSchema: (b: boolean) => { toBER: (b: boolean) => ArrayBuffer } }) => new Uint8Array(cert.toSchema(true).toBER(false));
  const good = await ocsp();
  const asn1js = await import('../../../../packages/core/signature/node_modules/asn1js/build/index.js');
  /** The identifier the issuer's own answer would carry, changed by `change`. */
  const askedWith = async (change: (id: InstanceType<typeof pkijs.CertID>) => void) => {
    const id = new pkijs.CertID();
    await id.createForCertificate(signer, { hashAlgorithm: 'SHA-1', issuerCertificate: root.certificate });
    change(id);
    return id;
  };
  const SHA256_RSA = [0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x0b];
  const UNKNOWN_SIG = [0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x7f];
  const swapLast = (bytes: Uint8Array, from: number[], to: number[]) => {
    for (let i = bytes.length - from.length; i >= 0; i--) {
      if (from.every((b, j) => bytes[i + j] === b)) {
        const out = bytes.slice();
        out.set(to, i);
        return out;
      }
    }
    throw new Error('[signature-core] no bytes to swap');
  };
  const flipLast = (bytes: Uint8Array) => {
    const out = bytes.slice();
    out[out.length - 1] ^= 1;
    return out;
  };
  // An issuer whose key usage leaves out cRLSign, and a signer it issued.
  const plainIssuer: Issuer = {
    certificate: await issueCertificate({ kind: 'signer', commonName: 'No CRL Signing', publicKey: keys.publicKey, privateKey: keys.privateKey, ...dates }),
    privateKey: keys.privateKey,
  };
  const underPlain = await issueCertificate({ kind: 'signer', commonName: 'Under No CRL Signing', publicKey: keys.publicKey, issuer: plainIssuer, ...dates });
  void asn1js;
  const swap = (bytes: Uint8Array, from: number[], to: number[]) => {
    for (let i = 0; i + from.length <= bytes.length; i++) {
      if (from.every((b, j) => bytes[i + j] === b)) {
        const out = bytes.slice();
        out.set(to, i);
        return out;
      }
    }
    throw new Error('[signature-core] no bytes to swap');
  };
  return {
    root: der(root.certificate),
    otherRoot: der(other.certificate),
    signer: der(signer),
    ocsp: {
      good,
      byKey: await ocsp({ responderId: 'key' }),
      sha256Id: await ocsp({ idHash: 'SHA-256' }),
      revoked: await ocsp({ status: { revokedAt: new Date(JAN_2026 - HOUR_MS), reason: 'key-compromise' } }),
      revokedNoReason: await ocsp({ status: { revokedAt: new Date(JAN_2026 - HOUR_MS) } }),
      unknown: await ocsp({ status: 'unknown' }),
      openWindow: await ocsp({ nextUpdate: null }),
      delegated: await ocsp({ signer: responder }),
      notDelegated: await ocsp({ signer: notResponder }),
      expiredResponder: await ocsp({ signer: expiredResponder }),
      foreignResponder: await ocsp({ signer: foreignResponder }),
      otherCertificate: await ocsp({ certificate: root.certificate }),
      constructedGood: swap(good, [0x80, 0x00, 0x18, 0x0f], [0xa0, 0x00, 0x18, 0x0f]),
      primitiveRevoked: swap(good, [0x80, 0x00, 0x18, 0x0f], [0x81, 0x00, 0x18, 0x0f]),
      status1: new Uint8Array([0x30, 0x03, 0x0a, 0x01, 0x01]),
      status9: new Uint8Array([0x30, 0x03, 0x0a, 0x01, 0x09]),
      noBytes: new Uint8Array([0x30, 0x03, 0x0a, 0x01, 0x00]),
      otherType: new Uint8Array([0x30, 0x13, 0x0a, 0x01, 0x00, 0xa0, 0x0e, 0x30, 0x0c, 0x06, 0x05, 0x2b, 0x06, 0x01, 0x05, 0x05, 0x04, 0x03, 0x01, 0x02, 0x03]),
      innerGarbage: new Uint8Array([0x30, 0x16, 0x0a, 0x01, 0x00, 0xa0, 0x11, 0x30, 0x0f, 0x06, 0x09, 0x2b, 0x06, 0x01, 0x05, 0x05, 0x07, 0x30, 0x01, 0x01, 0x04, 0x02, 0x01, 0x02]),
      notDer: new Uint8Array([0x30, 0x80]),
      badSignature: (() => { const out = good.slice(); out[out.length - 1] ^= 1; return out; })(),
      unknownIdHash: await ocsp({ asked: await askedWith((id) => { id.hashAlgorithm.algorithmId = '1.2.3.4.5'; }) }),
      otherSerial: await ocsp({ asked: await askedWith((id) => { id.serialNumber = new asn1js.Integer({ value: 7 }); }) }),
      responderNotIncluded: swapLast(good, [...new TextEncoder().encode('Answers Root')], [...new TextEncoder().encode('Answers Rooz')]),
      unknownSignatureAlgorithm: swapLast(good, SHA256_RSA, UNKNOWN_SIG),
    },
    plainIssuer: der(plainIssuer.certificate),
    underPlain: der(underPlain),
    crlByPlainIssuer: await crl({ issuer: plainIssuer }),
    crl: {
      good: await crl(),
      revoked: await crl({ revoked: [{ serialNumber: signer.serialNumber, at: new Date(JAN_2026 - HOUR_MS), reason: 'superseded' }] }),
      revokedNoReason: await crl({ revoked: [{ serialNumber: signer.serialNumber, at: new Date(JAN_2026 - HOUR_MS) }] }),
      otherIssuer: await crl({ issuer: other }),
      delta: await crl({ extensions: [make('2.5.29.27', [0x02, 0x01, 0x01], true)] }),
      indirect: await crl({ extensions: [make('2.5.29.28', [0x30, 0x03, 0x84, 0x01, 0xff], true)] }),
      onlyCa: await crl({ extensions: [make('2.5.29.28', [0x30, 0x03, 0x82, 0x01, 0xff], true)] }),
      onlyUser: await crl({ extensions: [make('2.5.29.28', [0x30, 0x03, 0x81, 0x01, 0xff], true)] }),
      someReasons: await crl({ extensions: [make('2.5.29.28', [0x30, 0x04, 0x83, 0x02, 0x07, 0x80], true)] }),
      badScope: await crl({ extensions: [make('2.5.29.28', [0x04, 0x00], true)] }),
      unknownCritical: await crl({ extensions: [make('1.3.6.1.4.1.99999.2', [0x05, 0x00], true)] }),
      notDer: new Uint8Array([0x30, 0x80]),
      notCrl: new Uint8Array([0x30, 0x03, 0x02, 0x01, 0x01]),
      badSignature: flipLast(await crl()),
      unknownSignatureAlgorithm: swapLast(await crl(), SHA256_RSA, UNKNOWN_SIG),
    },
  };
});
const check = (kind: 'ocsp' | 'crl', der: Uint8Array, certificate = answers.signer, issuer = answers.root) =>
  call('checkRevocationAnswer', { kind, der: $b(b64(der)), certificate: $b(b64(certificate)), issuer: $b(b64(issuer)) });

/**
 * A path with an issuer the CMS leaves out: a root, an intermediate it issued, and a signer the
 * intermediate issued that names where its issuer's certificate is and nothing to ask about
 * itself. The CMS carries the signer alone. Made under the scripted WebCrypto.
 */
const orphan = await withWebCrypto(() => {}, async () => {
  const keys = await generateSigningKeyPair('RSA-PKCS1-v1_5', 'sha256', true);
  const dates = { notBefore: new Date(JAN_2026 - 24 * 3600 * 1000), notAfter: new Date(JAN_2026 + 365 * 24 * 3600 * 1000) };
  const root: Issuer = {
    certificate: await issueCertificate({ kind: 'authority', commonName: 'Orphan Root', publicKey: keys.publicKey, privateKey: keys.privateKey, ...dates }),
    privateKey: keys.privateKey,
  };
  const inter: Issuer = {
    certificate: await issueCertificate({ kind: 'authority', commonName: 'Orphan Intermediate', publicKey: keys.publicKey, issuer: root, ...dates }),
    privateKey: keys.privateKey,
  };
  const leaf = await issueCertificate({
    kind: 'signer', commonName: 'Orphan Signer', publicKey: keys.publicKey, issuer: inter,
    addresses: { issuer: 'http://orphan.example/inter.cer' }, ...dates,
  });
  const der = (c: { toSchema: (b: boolean) => { toBER: (b: boolean) => ArrayBuffer } }) => new Uint8Array(c.toSchema(true).toBER(false));
  const signer = webCryptoSigner({ privateKey: keys.privateKey, certificateChain: [der(leaf)], hash: 'sha256' });
  const pkijs = await import('../../../../packages/core/signature/node_modules/pkijs/build/index.js');
  // A degenerate PKCS #7 SignedData holding the intermediate: what some authorities serve.
  const bundle = new pkijs.ContentInfo({
    contentType: '1.2.840.113549.1.7.2',
    content: new pkijs.SignedData({
      version: 1,
      encapContentInfo: new pkijs.EncapsulatedContentInfo({ eContentType: '1.2.840.113549.1.7.1' }),
      certificates: [inter.certificate],
      signerInfos: [],
    }).toSchema(true),
  });
  return {
    root: der(root.certificate),
    inter: der(inter.certificate),
    bundle: new Uint8Array(bundle.toSchema().toBER(false)),
    cms: await buildDetachedCms({ digest: authority.digest, hash: 'sha256', profile: 'cades-b', signer }),
  };
});
const orphanTrust = { anchors: { $fn: 'trust.anchors', resolves: [$b(b64(orphan.root))] } };
/** A CMS with lengths written as indefinite, outside the SignedData: BER a reader must accept. */
const indefinite = (cms: Uint8Array) => {
  const outer = cms[1]! & 0x7f;
  const body = cms.subarray(2 + (cms[1]! & 0x80 ? outer : 0));
  const oid = body.subarray(0, 2 + body[1]!);
  const wrapped = body.subarray(oid.length);
  const inner = wrapped.subarray(2 + (wrapped[1]! & 0x80 ? wrapped[1]! & 0x7f : 0));
  return new Uint8Array([0x30, 0x80, ...oid, 0xa0, 0x80, ...inner, 0, 0, 0, 0]);
};
/** An unsigned attribute that is no timestamp: `oid` with a NULL value. */
const otherAttribute = (oid: number[]) => new Uint8Array([0x30, 6 + oid.length, 0x06, oid.length, ...oid, 0x31, 0x02, 0x05, 0x00]);
const withOthers = addUnsignedAttribute(
  addUnsignedAttribute(authority.cmsGood, otherAttribute([0x55, 0x04, 0x03])),
  otherAttribute([0x2a, 0x03]),
);

const longTermCases2: ScenarioCase[] = [
  scenario('fill-issuer-fetched', 'An issuer the CMS leaves out is fetched from the address the signer names, and the path is followed.', [
    call('validateSignatures', 'd', { trust: orphanTrust, validationTime: stampedAt, revocation: source(orphan.inter) }),
  ], ltvDoc(orphan.cms, stored())),
  scenario('fill-issuer-bundle', 'The issuer address serves a PKCS #7 bundle; and one that serves nothing readable.', [
    call('validateSignatures', 'd', { trust: orphanTrust, validationTime: stampedAt, revocation: source(orphan.bundle) }),
    call('validateSignatures', 'd', { trust: orphanTrust, validationTime: stampedAt, revocation: source(new Uint8Array([1, 2, 3])) }),
  ], ltvDoc(orphan.cms, stored())),
  scenario('fill-names-no-address', 'A certificate that names no address to ask at, collected all or nothing.', [
    call('addValidationInfo', 'd', { trust: orphanTrust, revocation: source(orphan.inter), partial: true }),
  ], ltvDoc(orphan.cms, stored(), [stores({ certificates: 3 })])),
  scenario('fill-crl-over-limit', 'An answer that says nothing, then a list over maxCrlBytes: both named, nothing stored.', [
    call('addValidationInfo', 'd', { trust: tsTrust('tsa'), revocation: source(new Uint8Array([1, 2, 3])), maxCrlBytes: 2 }),
    call('addValidationInfo', 'd', { trust: tsTrust('tsa'), revocation: source(authority.crl), maxCrlBytes: 10 }),
  ], ltvDoc(cmsStamped, stored(), [stores({})])),
  scenario('fill-source-throws', 'A source that throws something other than an EngineError: a Network error naming the address.', [
    call('addValidationInfo', 'd', { trust: tsTrust('tsa'), revocation: { fetch: { $fn: 'revocation.fetch', rejects: { name: 'TypeError', message: 'socket hang up' } } } }),
  ], ltvDoc(cmsStamped, stored(), [stores({})])),
  scenario('splice-indefinite-and-ordered', 'Attaching to a CMS with indefinite lengths keeps them indefinite; attaching beside other unsigned attributes puts the token where DER orders it.', [
    call('attachSignatureTimestamp', { cms: $b(b64(indefinite(authority.cmsGood))), authority: tsaKey(sigToken) }),
    call('attachSignatureTimestamp', { cms: $b(b64(withOthers)), authority: tsaKey(sigToken) }),
  ]),
  scenario('route-max-reply-bytes', 'A revocation source with its reply limit set: an answer within it is passed on.', [
    call('revocationRoute', { url: ROUTE, retries: 0, maxReplyBytes: 1024 }, { kind: 'crl', url: 'http://crl.example/a.crl' }, [reply(200, $b('AQID'))]),
  ]),
  scenario('tsa-status-text-not-utf8', 'A TimeStampResp whose status text is a PrintableString does not fit the schema.', [
    call('timestampHttp', { url: TSA_URL, retries: 0 }, tsaRequest(), [
      reply(200, $b(b64(der(0x30, der(0x30, new Uint8Array([0x02, 0x01, 0x02, ...der(0x30, der(0x13, new TextEncoder().encode('no')))])))))),
    ]),
  ]),
  scenario('lt-timestamped-enabled', 'A signature with a trusted timestamp and a stored answer good at its time is long-term enabled.', [
    call('validateSignatures', 'd', { trust: tsTrust('tsa') }),
    call('validateSignatures', 'd', { trust: tsTrust('tsa'), validationTime: { kind: 'now' } }),
  ], ltvDoc(cmsStamped, stored({ ocspResponses: [authority.ocspGood] }))),
  scenario('lt-timestamped-enabled-claims', 'A signature that states claims, with a trusted timestamp and a stored answer good at its time: long-term enabled, and the claims come back.', [
    call('validateSignatures', 'd', { trust: tsTrust('tsa') }),
    call('validateSignatures', 'd', { trust: tsTrust('tsa'), validationTime: { kind: 'now' } }),
  ], ltvDoc(cmsClaimingStamped, stored({ ocspResponses: [authority.ocspGood] }))),
  scenario('lt-timestamped-no-answer', 'A trusted timestamp with nothing stored: no answer for the signer at that time.', [
    call('validateSignatures', 'd', { trust: tsTrust('tsa') }),
  ], ltvDoc(cmsStamped, stored())),
  scenario('lt-timestamp-untrusted', "Without the authority's certificate among the anchors, the timestamp proves no time to you.", [
    call('validateSignatures', 'd', { trust: tsTrust() }),
    call('validateSignatures', 'd', {}),
  ], ltvDoc(cmsStamped, stored({ ocspResponses: [authority.ocspGood] }))),
  scenario('lt-timestamp-not-its-own', 'A timestamp over other bytes is invalid; the signature stays valid.', [
    call('validateSignatures', 'd', { trust: tsTrust('tsa') }),
  ], ltvDoc(cmsWrongStamp, stored())),
  scenario('lt-tsa-purposes', 'An authority whose timestamping purpose is not critical, or not its only one, is not trusted to say the time.', [
    call('verifyTimestampToken', { token: $b(b64(await buildTestToken({ digest: TSA_DIGEST, authority: tsaRaw('tsaNotCritical'), genTime: new Date(TOKEN_TIME) }))), digest: $b(b64(TSA_DIGEST)), algorithm: 'sha256', trust: tsTrust('tsaNotCritical') }),
    call('verifyTimestampToken', { token: $b(b64(await buildTestToken({ digest: TSA_DIGEST, authority: tsaRaw('tsaTwoPurposes'), genTime: new Date(TOKEN_TIME) }))), digest: $b(b64(TSA_DIGEST)), algorithm: 'sha256', trust: tsTrust('tsaTwoPurposes') }),
    call('verifyTimestampToken', { token: $b(b64(await buildTestToken({ digest: TSA_DIGEST, authority: tsaRaw(), genTime: new Date(Date.UTC(2050, 0, 1)) }))), digest: $b(b64(TSA_DIGEST)), algorithm: 'sha256', trust: tsTrust('tsa') }),
    call('verifyTimestampToken', { token: $b(b64(await buildTestToken({ digest: TSA_DIGEST, authority: tsaRaw(), genTime: new Date(TOKEN_TIME) }))), digest: $b(b64(TSA_DIGEST)), algorithm: 'sha256', trust: { anchors: { $fn: 'trust.anchors', resolves: [] }, timestampAnchors: { $fn: 'trust.timestampAnchors', resolves: [certArg('tsa')] } } }),
    call('verifyTimestampToken', { token: $b(b64(await buildTestToken({ digest: TSA_DIGEST, authority: tsaRaw(), genTime: new Date(TOKEN_TIME) }))), digest: $b(b64(TSA_DIGEST)), algorithm: 'sha256', trust: { anchors: { $fn: 'trust.anchors', resolves: [certArg('tsa')] }, timestampAnchors: { $fn: 'trust.timestampAnchors', resolves: [] } } }),
  ]),
  scenario('lt-document-timestamp', 'A document timestamp after the signature: it vouches for the signature at its time, and is judged now itself.', [
    call('validateSignatures', 'd', { trust: tsTrust('tsa') }),
    call('validateSignatures', 'd', { trust: tsTrust('tsa'), validationTime: { kind: 'earliest-timestamp' } }),
  ], twoRevisionDoc(stored({ ocspResponses: [authority.ocspGood] }))),
  scenario('lt-document-timestamp-other-bytes', 'A document timestamp over other bytes: integrity invalid, the token judged against what it stamps.', [
    call('validateSignatures', 'd', { trust: tsTrust('tsa') }),
  ], twoRevisionDoc(stored(), await buildTestToken({ digest: digestBytes(32, 77), authority: tsaRaw(), genTime: new Date(TOKEN_TIME) }))),
  scenario('lt-document-timestamp-unreadable', 'A document timestamp whose contents are no token.', [
    call('validateSignatures', 'd', { trust: tsTrust('tsa') }),
  ], twoRevisionDoc(stored(), new Uint8Array([1, 2, 3]))),
  scenario('lt-collect-timestamped', 'addValidationInfo for a timestamped signature asks for the answer and stores it with the paths.', [
    call('addValidationInfo', 'd', { trust: tsTrust('tsa'), revocation: source(authority.ocspGood) }),
    call('addValidationInfo', 'd', { trust: tsTrust('tsa'), revocation: source(authority.ocspGood), partial: true }),
    call('addValidationInfo', 'd', { trust: tsTrust('tsa'), revocation: source(null) }),
    call('addValidationInfo', 'd', { trust: tsTrust('tsa'), revocation: source(authority.ocspWithdrawn) }),
  ], ltvDoc(cmsStamped, stored(), [stores({ certificates: 3, ocspResponses: 1 })])),
  scenario('lt-collect-stored', 'addValidationInfo when the file already holds the answer: nothing new to store.', [
    call('addValidationInfo', 'd', { trust: tsTrust('tsa') }),
  ], ltvDoc(cmsStamped, stored({ ocspResponses: [authority.ocspGood], certificates: [authority.good, authority.root, bytesOf(fixtures.certs.tsa!)] }), [stores({})])),
  scenario('attach-timestamp', "attachSignatureTimestamp: a token over the signature value, spliced in as an unsigned attribute; and what it refuses.", [
    call('attachSignatureTimestamp', { cms: $b(b64(authority.cmsGood)), authority: tsaKey(sigToken) }),
    call('attachSignatureTimestamp', { cms: $b(b64(authority.cmsGood)), authority: tsaKey(sigToken), trust: tsTrust('tsa') }),
    call('attachSignatureTimestamp', { cms: $b(b64(authority.cmsGood)), authority: tsaKey(sigToken), trust: tsTrust() }),
    call('attachSignatureTimestamp', { cms: $b(b64(cmsStamped)), authority: tsaKey(sigToken) }),
    call('attachSignatureTimestamp', { cms: $b(b64(authority.cmsGood)), authority: tsaKey(await stamp({ digest: digestBytes(32, 5) })) }),
    call('attachSignatureTimestamp', { cms: $b(b64(authority.cmsGood)), authority: tsaKey(await stamp({ hash: 'sha384', digest: digestBytes(48, 5) })) }),
    call('attachSignatureTimestamp', { cms: $b(b64(authority.cmsGood)), authority: tsaKey(null) }),
    call('attachSignatureTimestamp', { cms: $b(b64(authority.cmsGood)), authority: tsaKey(sigToken, 'sha384') }),
    call('attachSignatureTimestamp', { cms: $b('AQID'), authority: tsaKey(sigToken) }),
    call('attachSignatureTimestamp', { cms: $b(b64(new Uint8Array([...authority.cmsGood, 0, 0, 0]))), authority: tsaKey(sigToken) }),
    call('attachSignatureTimestamp', { cms: $b(b64(new Uint8Array([...authority.cmsGood, 7]))), authority: tsaKey(sigToken) }),
  ]),
  scenario('complete-signature', 'completeSignature: the gate, the timestamp, the gate again, complete; and its refusals.', [
    call('completeSignature', 'd', { prepared: ltPrepared(), cms: $b(b64(authority.cmsGood)), timestampAuthority: tsaKey(sigToken) }),
    call('completeSignature', 'd', { prepared: ltPrepared(), cms: $b(b64(authority.cmsGood)) }),
    call('completeSignature', 'd', { prepared: ltPrepared(), cms: $b(b64(authority.cmsGood)), timestampTrust: tsTrust('tsa') }),
    call('completeSignature', 'd', { prepared: ltPrepared({ digest: $b(b64(digestBytes(32, 9))) }), cms: $b(b64(authority.cmsGood)) }),
    call('completeSignature', 'd', { prepared: ltPrepared({ subFilter: 'ETSI.RFC3161' }), cms: $b(b64(docToken)), timestampAuthority: tsaKey(sigToken) }),
    call('completeSignature', 'd', { prepared: ltPrepared({ subFilter: 'ETSI.RFC3161' }), cms: $b(b64(docToken)), timestampTrust: tsTrust('tsa') }),
    call('completeSignature', 'd', { prepared: ltPrepared({ subFilter: 'ETSI.RFC3161' }), cms: $b(b64(docToken)), timestampTrust: tsTrust() }),
  ], { d: { pages: [], services: ['signatures'], responses: [completes] } }),
  scenario('gate-signature-timestamps', "The gate refuses a CMS whose timestamp stamps other bytes, and checks a document timestamp's token.", [
    call('verifyForCompletion', { cms: $b(b64(cmsWrongStamp)), prepared: ltPrepared(), profile: 'cades-b' }),
    call('verifyForCompletion', { cms: $b(b64(cmsStamped)), prepared: ltPrepared(), profile: 'cades-b' }),
    call('verifyForCompletion', { cms: $b(b64(await buildTestToken({ digest: authority.digest, authority: tsaRaw(), genTime: new Date(TOKEN_TIME), carriesCertificate: false }))), prepared: ltPrepared(), profile: 'timestamp' }),
    call('verifyForCompletion', { cms: $b(b64(await buildTestToken({ digest: authority.digest, authority: tsaRaw(), genTime: new Date(TOKEN_TIME), binding: null }))), prepared: ltPrepared(), profile: 'timestamp' }),
    call('verifyForCompletion', { cms: $b(b64(await buildTestToken({ digest: authority.digest, authority: tsaRaw(), genTime: new Date(TOKEN_TIME), binding: { version: 2, certHash: digestBytes(32, 1) } }))), prepared: ltPrepared(), profile: 'timestamp' }),
    call('verifyForCompletion', { cms: $b(b64(await buildTestToken({ digest: authority.digest, authority: tsaRaw(), genTime: new Date(TOKEN_TIME), binding: { version: 2, hashOid: '1.2.3.4' } }))), prepared: ltPrepared(), profile: 'timestamp' }),
    call('verifyForCompletion', { cms: $b(b64(await buildTestToken({ digest: authority.digest, authority: tsaRaw(), genTime: new Date(TOKEN_TIME), binding: { version: 1 } }))), prepared: ltPrepared(), profile: 'timestamp' }),
    call('verifyForCompletion', { cms: $b(b64(await buildTestToken({ digest: authority.digest, authority: tsaRaw(), genTime: new Date(TOKEN_TIME), swapsContent: true }))), prepared: ltPrepared(), profile: 'timestamp' }),
    call('verifyForCompletion', { cms: $b(b64(docToken)), prepared: ltPrepared({ algorithm: 'sha384' }), profile: 'timestamp' }),
  ]),
  scenario('answers-ocsp', 'checkRevocationAnswer over OCSP responses: each branch, the well-formed ones and the malformed.', [
    ...Object.values(answers.ocsp).map((der) => check('ocsp', der)),
    check('ocsp', answers.ocsp.good, answers.signer, answers.otherRoot),
  ]),
  scenario('answers-crl', 'checkRevocationAnswer over CRLs: each branch, the well-formed ones and the malformed.', [
    ...Object.values(answers.crl).map((der) => check('crl', der)),
    check('crl', answers.crl.good, answers.root, answers.root),
    check('crl', answers.crlByPlainIssuer, answers.underPlain, answers.plainIssuer),
  ]),
];

// ── anchors: whom a check trusts, and for what ───────────────────────────────

/**
 * Upstream's `test/anchors.test.ts`, `trust.test.ts` "a signer's certificate must be made for
 * signing" and the outcome cases of `path-limits.test.ts`, made deterministic: every identity is
 * built with `test/helpers/pki.ts` (or that test file's own `issue`) under {@link withPki}, which
 * hands out the fixture's RSA-2048 keys in turn, numbers serials in order and stops the clock at
 * 2026-01-15, the time each case then judges at.
 */
const PKI_KEYS = [
  'pki0', 'pki1', 'pki2', 'pki3', 'pki4', 'pki5', 'pki6', 'pki7', 'pki8', 'pki9',
  'root', 'inter', 'leaf', 'other', 'tsa', 'cross1', 'cross2', 'cross3', 'cross4',
] as const;
let pkiSerial = 0x1000;

async function withPki<T>(build: () => Promise<T>): Promise<T> {
  const subtle = webcrypto.subtle as unknown as Subtle;
  const cryptoObject = globalThis.crypto as unknown as Record<string, unknown>;
  const realRandom = cryptoObject.getRandomValues;
  const realNow = Date.now;
  let next = 0;
  subtle.generateKey = async (_params: unknown, extractable: boolean) => {
    const fixture = fixtures.keys[PKI_KEYS[next++ % PKI_KEYS.length]!]!;
    const algorithm = { name: 'RSASSA-PKCS1-v1_5', hash: 'SHA-256' };
    return {
      privateKey: await webcrypto.subtle.importKey('pkcs8', bytesOf(fixture.pkcs8), algorithm, extractable, ['sign']),
      publicKey: await webcrypto.subtle.importKey('spki', bytesOf(fixture.spki), algorithm, true, ['verify']),
    };
  };
  cryptoObject.getRandomValues = <A extends ArrayBufferView>(array: A): A => {
    const view = new Uint8Array(array.buffer, array.byteOffset, array.byteLength).fill(0);
    let n = pkiSerial++;
    for (let i = view.length - 1; i >= 0 && n > 0; i--, n = Math.floor(n / 256)) view[i] = n & 0xff;
    return array;
  };
  Date.now = () => JAN_2026;
  try {
    return await build();
  } finally {
    delete subtle.generateKey;
    cryptoObject.getRandomValues = realRandom;
    Date.now = realNow;
  }
}

const DAY_MS = 24 * 3600 * 1000;
const daysAgo = (days: number) => new Date(JAN_2026 - days * DAY_MS);
const anchorsDigest = new Uint8Array(32).map((_, i) => (i * 7 + 3) & 0xff);
const $der = (bytes: Uint8Array) => $b(b64(bytes));
const atTime = (time: Date) => ({ kind: 'timestamp' as const, genTime: time.toISOString(), tokenVerified: true as const });

/** A CAdES signature by `signer`, carrying `carried` after the signer's own certificate. */
function signatureOf(signer: TestIdentity, carried: Uint8Array[] = []): Promise<Uint8Array> {
  const key: RawSigner = { ...signer.signer, certificateChain: [signer.certificate, ...carried] };
  return buildDetachedCms({ digest: anchorsDigest, hash: 'sha256', profile: 'cades-b', signer: key });
}

/** A token by `authority` over `anchorsDigest`, stamped at `genTime`. */
const tokenOf = (authority: TestIdentity, genTime: Date) =>
  buildTestToken({ digest: anchorsDigest, authority: authority.signer, genTime });

// Trust ports as the harness builds them.
type AnchorSpec = {
  certificate: Uint8Array;
  uses: string[];
  signers?: Uint8Array[];
  policies?: string[];
  policiesOn?: 'path' | 'signer';
  periods?: { from: string; until: string | null }[];
};
type Source = { kind: string; name: string };
/** An anchor or a restriction as a port answers it, its members in the order the type lists them. */
const anchorJson = (anchor: AnchorSpec, source: Source) => ({
  certificate: $der(anchor.certificate),
  uses: anchor.uses,
  source,
  ...(anchor.signers ? { signers: anchor.signers.map($der) } : {}),
  ...(anchor.policies ? { policies: anchor.policies } : {}),
  ...(anchor.policiesOn ? { policiesOn: anchor.policiesOn } : {}),
  ...(anchor.periods ? { periods: anchor.periods } : {}),
});
const gapOf = (name: string, reason: string) => ({ source: { kind: 'other', name }, reason, detail: null });
/** `{ anchors: async () => certificates }`. */
const bare = (...certificates: Uint8Array[]) => ({ anchors: { $fn: 'trust.anchors', resolves: certificates.map($der) } });
const failing = (message: string, how: 'throws' | 'rejects' = 'rejects') => ({ $fn: 'trust.anchors', [how]: { message } });
type Entry = { certificate: Uint8Array; uses?: string[]; signers?: Uint8Array[]; name?: string };
/** `trustedCertificates(entries)`. */
const trusted = (...entries: Entry[]) => ({
  $trustedCertificates: entries.map((entry) => ({
    certificate: $der(entry.certificate),
    ...(entry.uses ? { uses: entry.uses } : {}),
    ...(entry.signers ? { signers: entry.signers.map($der) } : {}),
    ...(entry.name ? { name: entry.name } : {}),
  })),
});
/** `combineTrust(...ports)`. */
const combined = (...ports: unknown[]) => ({ $combineTrust: ports });
/** A port that answers each request with `answer`, and nothing from the older members. */
const answering = (answer: Record<string, unknown>, older: 'both' | 'anchors' = 'both') => ({
  anchors: { $fn: 'trust.anchors', resolves: [] },
  ...(older === 'both' ? { timestampAnchors: { $fn: 'trust.timestampAnchors', resolves: [] } } : {}),
  trustAnchors: { $fn: 'trust.trustAnchors', resolves: answer },
});
/** Upstream's `listPort`: a source that isn't the app's own, every anchor of it named `name`. */
const listPort = (name: string, anchors: AnchorSpec[], missing: unknown[] = []) =>
  answering({ anchors: anchors.map((anchor) => anchorJson(anchor, { kind: 'other', name })), missing });
/** Upstream's `naming`: a source that answers with `anchors` and with `candidates`. */
const naming = (anchors: Uint8Array[], candidates: Uint8Array[]) =>
  answering(
    {
      anchors: anchors.map((certificate) => anchorJson({ certificate, uses: ['signatures'] }, { kind: 'other', name: 'a list' })),
      missing: [],
      candidates: candidates.map($der),
    },
    'anchors',
  );

const judge = (cms: Uint8Array, trust: unknown, at?: unknown) =>
  at === undefined ? call('validateChain', $der(cms), trust) : call('validateChain', $der(cms), trust, at);
const judgeAmong = (cms: Uint8Array, trust: unknown, known: Uint8Array[], at: unknown = { kind: 'now' }) =>
  call('validateChainAmong', $der(cms), trust, at, known.map($der));
const judgeAuthority = (token: Uint8Array, trust: unknown, genTime: Date, at?: unknown) =>
  call('validateTimestampAuthority', {
    token: $der(token),
    digest: $der(anchorsDigest),
    trust,
    ...(at === undefined ? {} : { at }),
    genTime: genTime.toISOString(),
  });
const askTrust = (trust: unknown, request?: { use: string; certificate: Uint8Array; candidates?: Uint8Array[] }) =>
  request === undefined
    ? call('askTrust', trust)
    : call('askTrust', trust, {
        use: request.use,
        at: iso(JAN_2026),
        atKind: 'now',
        certificate: $der(request.certificate),
        candidates: (request.candidates ?? []).map($der),
      });

/** A case name's slug: the `it()` text in kebab case, without its apostrophes. */
const slugOf = (text: string) =>
  text
    .toLowerCase()
    .replace(/['’]/g, '')
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-|-$/g, '');
const anchorCases: ScenarioCase[] = [];
/** A case named for the `it()` it ports, `test` being where that is upstream. */
const anchorCase = (text: string, test: string, steps: Step[]) =>
  anchorCases.push(scenario(`anchors-${slugOf(text)}`, `${test}: ${text}.`, steps));

// trustedCertificates() (anchors.test.ts:150)
await withPki(async () => {
  const root = await createAuthorityRoot('Acme root');
  anchorCase('an entry vouches for every use, named after its certificate, unless it says otherwise', 'anchors.test.ts:151', [
      askTrust(trusted({ certificate: root.certificate }, { certificate: root.certificate, uses: ['timestamps'], name: 'Acme time' }), {
        use: 'signatures',
        certificate: root.certificate,
      }),
    ]);
  anchorCase('an entry whose certificate cannot be read fails at once', 'anchors.test.ts:175', [
    askTrust(trusted({ certificate: new Uint8Array([1, 2, 3]) })),
  ]);
  const listed = listPort('a list', [{ certificate: root.certificate, uses: ['signatures'], policies: ['1.3.6.1.4.1.32473.2'] }]);
  anchorCase('a caller that knows only the older members sees nothing', 'anchors.test.ts:186', [
    askTrust(trusted({ certificate: root.certificate, uses: ['timestamps'] })),
    askTrust(combined(listed, bare(root.certificate))),
  ]);
});

// only our seal (anchors.test.ts:208)
await withPki(async () => {
  const issuer = await createAuthorityRoot('Acme issuing authority');
  const seal = await createIdentity({ commonName: 'Acme seal', issuer });
  const other = await createIdentity({ commonName: 'another customer', issuer });
  const renewed = await createIdentity({ commonName: 'Acme seal', issuer });
  const copy = await reissued(seal, issuer);
  const ours = (signers = [seal.certificate]) =>
    trusted({ certificate: issuer.certificate, signers, uses: ['signatures'], name: 'Acme seal' });
  const sealWithIssuer = await signatureOf(seal, [issuer.certificate]);
  const sealAlone = await signatureOf(seal);
  anchorCase('the seal reads trusted, through the name the app gave it', 'anchors.test.ts:223', [
    judge(sealWithIssuer, ours()),
  ]);
  anchorCase('the issuer can be missing from the signature: it is the anchor', 'anchors.test.ts:234', [
    judge(sealAlone, ours()),
  ]);
  anchorCase('listing both an issued signer and its issuer allows the issuer path', 'anchors.test.ts:238', [
    judge(sealAlone, bare(seal.certificate, issuer.certificate)),
    judge(sealAlone, bare(issuer.certificate, seal.certificate)),
  ]);
  anchorCase('another signer under the same issuer is refused', 'anchors.test.ts:250', [
    judge(await signatureOf(other, [issuer.certificate]), ours()),
  ]);
  const renewedAlone = await signatureOf(renewed);
  anchorCase('two pins, while a seal is being replaced', 'anchors.test.ts:259', [
    judge(sealAlone, ours([seal.certificate, renewed.certificate])),
    judge(renewedAlone, ours([seal.certificate, renewed.certificate])),
    judge(renewedAlone, ours()),
  ]);
  const copied = await buildDetachedCms({
    digest: anchorsDigest,
    hash: 'sha256',
    profile: 'cades-b',
    signer: { ...seal.signer, certificateChain: [copy, issuer.certificate] },
  });
  anchorCase('a certificate issued again with the same name and key is another certificate', 'anchors.test.ts:268', [
    judge(copied, ours()),
  ]);
  anchorCase("listing the seal's own certificate says to list its issuer instead", 'anchors.test.ts:282', [
    judge(sealWithIssuer, bare(seal.certificate)),
  ]);
  anchorCase('listing an issued seal alone gives guidance even when its issuer is absent', 'anchors.test.ts:294', [
    judge(sealAlone, bare(seal.certificate)),
  ]);
  const own = await createIdentity({ commonName: 'a seal of its own', ca: true });
  anchorCase('a certificate that signed itself is its own root', 'anchors.test.ts:303', [
    judge(await signatureOf(own), trusted({ certificate: own.certificate })),
  ]);
  const shapes = [
    await createIdentity({ commonName: 'no basic constraints', ca: null }),
    await createIdentity({ commonName: 'not a certificate authority', ca: false }),
    await createIdentity({ commonName: 'version 1', version: 1 }),
  ];
  const shapeSteps: Step[] = [];
  for (const shape of shapes) {
    const cms = await signatureOf(shape);
    shapeSteps.push(judge(cms, trusted({ certificate: shape.certificate })), judge(cms, bare(shape.certificate)));
  }
  anchorCase("a certificate that signed itself needn't be a certificate authority", 'anchors.test.ts:315', shapeSteps);
  const expired = await createIdentity({ commonName: 'an expired seal of its own', ca: null, notBefore: daysAgo(30), notAfter: daysAgo(10) });
  const expiredCms = await signatureOf(expired);
  anchorCase('a certificate that signed itself is trusted only within its own dates', 'anchors.test.ts:337', [
    judge(expiredCms, trusted({ certificate: expired.certificate })),
    judge(expiredCms, trusted({ certificate: expired.certificate }), atTime(daysAgo(20))),
  ]);
});

// paths (anchors.test.ts:354)
await withPki(async () => {
  const root = await createAuthorityRoot('a root');
  const intermediate = await createAuthorityRoot('an intermediate', root);
  const signer = await createIdentity({ commonName: 'the signer', issuer: intermediate });
  anchorCase('an issuing anchor that did not sign itself', 'anchors.test.ts:355', [
    judge(await signatureOf(signer, [intermediate.certificate]), trusted({ certificate: intermediate.certificate })),
  ]);
});
await withPki(async () => {
  const root = await createAuthorityRoot('a root');
  const issuer = await createAuthorityRoot('the issuer', root);
  const signer = await createIdentity({ commonName: 'the signer', issuer });
  const steps: Step[] = [];
  for (const carried of [[], [issuer.certificate]]) {
    const cms = await signatureOf(signer, carried);
    steps.push(judge(cms, bare(root.certificate, issuer.certificate)), judge(cms, bare(issuer.certificate, root.certificate)));
  }
  anchorCase('source order picks the displayed path, with or without a carried issuer', 'anchors.test.ts:367', steps);
});
await withPki(async () => {
  const root = await createAuthorityRoot('a root');
  const issuer = await createAuthorityRoot('the issuer', root);
  const signer = await createIdentity({ commonName: 'the signer', issuer });
  const cms = await signatureOf(signer);
  const limited = trusted({ certificate: issuer.certificate, uses: ['timestamps'] });
  const blocked = trusted({ certificate: root.certificate, signers: [] });
  const allowed = listPort('the root', [{ certificate: root.certificate, uses: ['signatures'] }]);
  anchorCase('an anchor on the way to another never widens its own limits', 'anchors.test.ts:386', [
    judge(cms, combined(limited, blocked)),
    judge(cms, combined(limited, allowed)),
    judge(cms, combined(allowed, limited)),
    judge(cms, allowed),
    judge(await signatureOf(signer, [issuer.certificate]), allowed),
  ]);
});
await withPki(async () => {
  const policy = '1.3.6.1.4.1.32473.2.1';
  const root = await createAuthorityRoot('a root');
  const issuer = await createAuthorityRoot('the issuer', root);
  const seal = await createIdentity({ commonName: 'the seal', issuer, policies: [policy] });
  const other = await createIdentity({ commonName: 'someone else', issuer });
  const rootList = listPort('the root', [{ certificate: root.certificate, uses: ['signatures'] }]);
  const judged = async (signer: TestIdentity, limits: Partial<AnchorSpec>) =>
    judge(
      await signatureOf(signer, [issuer.certificate]),
      combined(rootList, listPort('the issuer', [{ certificate: issuer.certificate, uses: ['signatures'], ...limits }])),
    );
  const ended = new Date(JAN_2026 - DAY_MS).toISOString();
  anchorCase('an anchor on the way holds the path to its signers, policies and periods', 'anchors.test.ts:416', [
    await judged(other, { signers: [seal.certificate] }),
    await judged(other, { policies: [policy] }),
    await judged(seal, { periods: [{ from: daysAgo(30).toISOString(), until: ended }] }),
    await judged(seal, { signers: [seal.certificate] }),
    await judged(seal, { policies: [policy] }),
  ]);
});
await withPki(async () => {
  const root = await createAuthorityRoot('a root');
  const issuer = await createAuthorityRoot('the issuer', root);
  const renamed = await createIdentity({ commonName: 'the issuer, under another name', issuer: root, ca: true, keys: issuer.keys });
  const signer = await createIdentity({ commonName: 'the signer', issuer });
  anchorCase('a listed key holds every certificate for it, whatever its name', 'anchors.test.ts:457', [
    judge(
      await signatureOf(signer, [issuer.certificate]),
      combined(listPort('the root', [{ certificate: root.certificate, uses: ['signatures'] }]), trusted({ certificate: renamed.certificate, uses: ['timestamps'] })),
    ),
  ]);
});
await withPki(async () => {
  const root = await createAuthorityRoot('a root');
  const authority = await createAuthorityRoot('an authority that signs', root);
  anchorCase('the certificate that signed is held to its own listing too', 'anchors.test.ts:480', [
    judge(
      await signatureOf(authority),
      combined(listPort('the root', [{ certificate: root.certificate, uses: ['signatures'] }]), trusted({ certificate: authority.certificate, uses: ['timestamps'] })),
    ),
  ]);
});
await withPki(async () => {
  const root = await createAuthorityRoot('a root');
  const signer = await createIdentity({ commonName: 'the signer', issuer: root });
  const authority = await createTimestampAuthorityIdentity('a clock', root);
  const token = await tokenOf(authority, new Date(JAN_2026));
  const forTime = trusted({ certificate: root.certificate, uses: ['timestamps'], name: 'time only' });
  const forSigners = trusted({ certificate: root.certificate, uses: ['signatures'], name: 'signers only' });
  anchorCase('an anchor trusted for the other use vouches for nothing here', 'anchors.test.ts:494', [
    judge(await signatureOf(signer), forTime),
    judgeAuthority(token, forSigners, new Date(JAN_2026)),
    judgeAuthority(token, forTime, new Date(JAN_2026)),
  ]);
});
await withPki(async () => {
  const policy = '1.3.6.1.4.1.32473.2.1';
  const another = '1.3.6.1.4.1.32473.2.2';
  const root = await createAuthorityRoot('a root with policies');
  const named = await createIdentity({ commonName: 'names it', issuer: root, ca: true, policies: [policy] });
  const any = await createIdentity({ commonName: 'names any policy', issuer: root, ca: true, policies: ['2.5.29.32.0'] });
  const none = await createIdentity({ commonName: 'names none', issuer: root, ca: true });
  const rows: [TestIdentity, string[], 'path' | 'signer' | undefined][] = [
    [named, [policy], 'path'],
    [named, [policy], undefined],
    [any, [policy], 'path'],
    [none, [policy], 'path'],
    [none, [policy], undefined],
    [none, [policy], 'signer'],
    [named, [another], 'path'],
    [named, [another], 'signer'],
    [named, [], 'signer'],
  ];
  const steps: Step[] = [];
  for (const [issuer, signerPolicies, policiesOn] of rows) {
    const signer = await createIdentity({ commonName: 'the signer', issuer, policies: signerPolicies });
    steps.push(
      judge(
        await signatureOf(signer, [issuer.certificate]),
        listPort('a list', [{ certificate: root.certificate, uses: ['signatures'], policies: [policy], ...(policiesOn ? { policiesOn } : {}) }]),
      ),
    );
  }
  anchorCase('a policy on the whole path, and on the signer only', 'anchors.test.ts:516', steps);
});
await withPki(async () => {
  const longValid = { notBefore: daysAgo(60) };
  const root = await createAuthorityRoot('a root', undefined, longValid);
  const signer = await createIdentity({ commonName: 'the signer', issuer: root, ...longValid });
  const cms = await signatureOf(signer);
  const port = (periods: AnchorSpec['periods']) => listPort('a list', [{ certificate: root.certificate, uses: ['signatures'], periods }]);
  const periods = [
    { from: daysAgo(10).toISOString(), until: daysAgo(5).toISOString() },
    { from: daysAgo(3).toISOString(), until: daysAgo(2).toISOString() },
  ];
  anchorCase('a time outside every period', 'anchors.test.ts:572', [
    judge(cms, port(periods)),
    judge(cms, port(periods), atTime(daysAgo(7))),
    judge(cms, port(periods), atTime(daysAgo(2.5))),
    judge(cms, port(periods), atTime(daysAgo(4))),
    judge(cms, port(periods), atTime(new Date(periods[0]!.from))),
    judge(cms, port(periods), atTime(new Date(periods[0]!.until))),
    judge(cms, port([{ from: daysAgo(1).toISOString(), until: null }])),
  ]);
});
await withPki(async () => {
  const root = await createAuthorityRoot('a shared root');
  const seal = await createIdentity({ commonName: 'the seal', issuer: root });
  const other = await createIdentity({ commonName: 'someone else', issuer: root });
  const limited = trusted({ certificate: root.certificate, signers: [seal.certificate], name: 'only the seal' });
  const everyone = listPort('everyone', [{ certificate: root.certificate, uses: ['signatures'] }]);
  const someone = await signatureOf(other);
  const sealed = await signatureOf(seal);
  anchorCase('two sources with the same certificate and different limits', 'anchors.test.ts:600', [
    judge(someone, limited),
    judge(someone, combined(limited, everyone)),
    judge(someone, combined(everyone, limited)),
    judge(sealed, combined(limited, everyone)),
    judge(sealed, combined(everyone, limited)),
  ]);
});
await withPki(async () => {
  const own = await createIdentity({ commonName: 'a seal that signed itself' });
  const cms = await signatureOf(own);
  const limited = trusted({ certificate: own.certificate, uses: ['timestamps'], name: 'time only' });
  const everyone = listPort('everyone', [{ certificate: own.certificate, uses: ['signatures'] }]);
  anchorCase('a certificate that signed itself, from two sources: each vouches within its own limits', 'anchors.test.ts:634', [
    judge(cms, combined(limited, everyone)),
    judge(cms, combined(everyone, limited)),
  ]);
});
await withPki(async () => {
  const root = await createAuthorityRoot('a list root');
  const intermediate = await createAuthorityRoot('our issuer', root);
  const signer = await createIdentity({ commonName: 'the seal', issuer: intermediate });
  const own = trusted({ certificate: intermediate.certificate, signers: [signer.certificate], name: 'our seal' });
  const list = listPort('a list', [{ certificate: root.certificate, uses: ['signatures'] }]);
  const cms = await signatureOf(signer, [intermediate.certificate]);
  anchorCase('the same sources in any order: one answer, and the first that vouches is named', 'anchors.test.ts:649', [
    judge(cms, combined(own, list)),
    judge(cms, combined(list, own)),
  ]);
});
await withPki(async () => {
  const authority = await createTimestampAuthorityIdentity('listed later', undefined, { notBefore: daysAgo(30) });
  const genTime = daysAgo(20);
  const token = await tokenOf(authority, genTime);
  const current: AnchorSpec = { certificate: authority.certificate, uses: ['timestamps'], periods: [{ from: daysAgo(1).toISOString(), until: null }] };
  const past: AnchorSpec = { ...current, periods: [{ from: daysAgo(25).toISOString(), until: daysAgo(10).toISOString() }] };
  const evaluate = (...records: AnchorSpec[]) => judgeAuthority(token, listPort('clock', records), genTime);
  const restricted = answering({
    anchors: [anchorJson(current, { kind: 'other', name: 'clock' })],
    missing: [],
    restrictions: [anchorJson(past, { kind: 'app', name: 'past limits' })],
  });
  anchorCase('a service trusted today cannot vouch for a token issued before its first period', 'anchors.test.ts:669', [
    evaluate(current),
    evaluate(past),
    evaluate(current, { ...past, uses: ['signatures'] }),
    evaluate(current, { ...past, signers: [] }),
    judgeAuthority(token, restricted, genTime),
    evaluate(current, past),
  ]);
});
await withPki(async () => {
  const authority = await createTimestampAuthorityIdentity('our clock');
  anchorCase("a timestamp authority's own certificate as an anchor is a path of one", 'anchors.test.ts:713', [
    judgeAuthority(await tokenOf(authority, new Date(JAN_2026)), trusted({ certificate: authority.certificate, uses: ['timestamps'] }), new Date(JAN_2026)),
  ]);
});
await withPki(async () => {
  const root = await createAuthorityRoot('a root');
  const intermediate = await createAuthorityRoot('an intermediate', root);
  const signer = await createIdentity({ commonName: 'the signer', issuer: intermediate });
  const list = listPort('a list', [{ certificate: root.certificate, uses: ['signatures'] }]);
  anchorCase('a list is asked with the signer, the time and every other certificate at hand', 'anchors.test.ts:726', [
    judge(await signatureOf(signer, [intermediate.certificate]), list, atTime(daysAgo(0.5))),
  ]);
});

// sources that cannot answer (anchors.test.ts:741)
await withPki(async () => {
  const root = await createAuthorityRoot('a root');
  const unrelated = await createAuthorityRoot('an unrelated root');
  const cms = await signatureOf(await createIdentity({ commonName: 'the signer', issuer: root }));
  const unreadable = new Uint8Array([0]);
  anchorCase('a synchronous source failure does not reject a check of an unreadable CMS', 'anchors.test.ts:752', [
    judge(unreadable, { anchors: failing('offline', 'throws') }),
  ]);
  anchorCase('an asynchronous failure also reports the gap for unreadable CMS', 'anchors.test.ts:763', [
    judge(unreadable, { anchors: failing('offline') }),
  ]);
  anchorCase('a malformed certificate in a bare list leaves other anchors usable', 'anchors.test.ts:776', [
    judge(cms, bare(unreadable)),
    judge(cms, bare(unreadable, root.certificate)),
  ]);
  const empty = bare();
  anchorCase('zero trust sources means none configured, even when nested', 'anchors.test.ts:792', [
    judge(cms, combined()),
    judge(cms, combined(empty, combined())),
    judge(cms, combined(combined())),
    judge(cms, combined(combined(), trusted())),
  ]);
  const twice = combined(empty, combined(empty, empty));
  anchorCase('only empty bare lists give no configuration, even when combined again', 'anchors.test.ts:813', [
    judge(cms, twice),
    judge(cms, combined(twice, trusted())),
  ]);
  const authority = await createTimestampAuthorityIdentity('a clock', root);
  const down = failing('the directory is down');
  anchorCase('a port that rejects is a source that could not answer', 'anchors.test.ts:830', [
    judge(cms, { anchors: down }),
    judge(cms, { anchors: { $fn: 'trust.anchors', resolves: [] }, trustAnchors: { ...down, $fn: 'trust.trustAnchors' } }),
    judgeAuthority(
      await tokenOf(authority, new Date(JAN_2026)),
      { anchors: { $fn: 'trust.anchors', resolves: [$der(root.certificate)] }, timestampAnchors: { ...down, $fn: 'trust.timestampAnchors' } },
      new Date(JAN_2026),
    ),
  ]);
  anchorCase('a source that vouches, next to one that did not load: trusted, with the gap listed', 'anchors.test.ts:855', [
    judge(cms, combined(trusted({ certificate: root.certificate }), listPort('a list', [], [gapOf('a list', 'not-loaded')]))),
  ]);
  const own = trusted({ certificate: unrelated.certificate });
  const missing = (...gaps: unknown[]) => judge(cms, combined(own, listPort('a list', [], gaps)));
  anchorCase('nothing that answered vouches, and a source is missing: unknown', 'anchors.test.ts:866', [
    missing(gapOf('a list', 'not-loaded')),
    missing(gapOf('a list', 'out-of-date')),
    missing(gapOf('a list', 'out-of-date'), gapOf('another list', 'not-authentic')),
    judge(cms, combined(trusted({ certificate: root.certificate, signers: [unrelated.certificate] }), listPort('a list', [], [gapOf('a list', 'not-loaded')]))),
  ]);
  anchorCase('a list that says nothing of it could matter has answered: untrusted', 'anchors.test.ts:895', [
    judge(cms, listPort('a list', [])),
    judge(cms, trusted()),
  ]);
  anchorCase('no port, or one of the older kind with no certificates, is none-configured', 'anchors.test.ts:901', [
    judge(cms, null),
    judge(cms, empty),
  ]);
});

// certificates that turn up later (anchors.test.ts:1802)
await withPki(async () => {
  const root = await createAuthorityRoot('a root');
  const intermediate = await createAuthorityRoot('an intermediate', root);
  const signer = await createIdentity({ commonName: 'the signer', issuer: intermediate });
  const list = listPort('a list', [{ certificate: root.certificate, uses: ['signatures'] }]);
  const cms = await signatureOf(signer);
  anchorCase('the list is asked again with them', 'anchors.test.ts:1803', [
    judge(cms, list),
    judgeAmong(cms, list, [intermediate.certificate]),
  ]);
});

// certificates a source names without trusting them (anchors.test.ts:1819)
await withPki(async () => {
  const root = await createAuthorityRoot('a root');
  const intermediate = await createAuthorityRoot('an intermediate', root);
  const signer = await createIdentity({ commonName: 'the signer', issuer: intermediate });
  const cms = await signatureOf(signer);
  anchorCase('one can be on the way to an anchor the signature does not reach alone', 'anchors.test.ts:1834', [
    judge(cms, naming([root.certificate], [])),
    judge(cms, naming([root.certificate], [intermediate.certificate])),
  ]);
  anchorCase('one ends no path, also when it signed itself', 'anchors.test.ts:1853', [
    judge(await signatureOf(signer, [intermediate.certificate]), naming([], [intermediate.certificate, root.certificate])),
  ]);
  const trust = combined(naming([], [new Uint8Array([1, 2, 3]), intermediate.certificate]), naming([root.certificate], []));
  anchorCase('another source can name it, and one that cannot be read is left out', 'anchors.test.ts:1863', [
    judge(cms, trust),
    askTrust(trust, { use: 'signatures', certificate: signer.certificate }),
  ]);
  const restricting = (uses: string[], anchors = [root.certificate]) =>
    answering(
      {
        anchors: anchors.map((certificate) => anchorJson({ certificate, uses: ['signatures'] }, { kind: 'other', name: 'a list' })),
        missing: [],
        candidates: [$der(intermediate.certificate)],
        restrictions: [anchorJson({ certificate: intermediate.certificate, uses }, { kind: 'other', name: 'the intermediate on a list' })],
      },
      'anchors',
    );
  const anchorOnly = naming([root.certificate], [intermediate.certificate]);
  anchorCase('a restriction holds every path through its key, and ends none', 'anchors.test.ts:1887', [
    judge(cms, restricting(['timestamps'])),
    judge(cms, restricting(['signatures'])),
    judge(cms, restricting(['signatures'], [])),
    judge(cms, combined(anchorOnly, restricting(['timestamps'], []))),
    judge(cms, combined(restricting(['timestamps'], []), anchorOnly)),
  ]);
});
await withPki(async () => {
  const root = await createAuthorityRoot('a root');
  const signer = await createIdentity({ commonName: 'the signer', issuer: root });
  anchorCase('a restriction that cannot be read is a gap', 'anchors.test.ts:1936', [
    judge(
      await signatureOf(signer),
      answering(
        {
          anchors: [anchorJson({ certificate: root.certificate, uses: ['signatures'] }, { kind: 'app', name: 'ours' })],
          missing: [],
          restrictions: [anchorJson({ certificate: new Uint8Array([1, 2, 3]), uses: [] }, { kind: 'other', name: 'a list' })],
        },
        'anchors',
      ),
    ),
  ]);
});
await withPki(async () => {
  const root = await createAuthorityRoot('a root');
  const middle = await createAuthorityRoot('a middle authority', root);
  const intermediate = await createAuthorityRoot('an intermediate', middle);
  const signer = await createIdentity({ commonName: 'the signer', issuer: intermediate });
  anchorCase('the issuer of one that is not at hand can be fetched', 'anchors.test.ts:1969', [
    judge(await signatureOf(signer), naming([root.certificate], [intermediate.certificate])),
  ]);
});

// a signer's certificate must be made for signing (trust.test.ts:301)
{
  const serverAuth = '1.3.6.1.5.5.7.3.1';
  const clientAuth = '1.3.6.1.5.5.7.3.2';
  const codeSigning = '1.3.6.1.5.5.7.3.3';
  const webServer = (issuer?: TestIdentity) =>
    createIdentity({
      commonName: 'a web server',
      issuer,
      ca: !issuer,
      usage: issuer ? ['digitalSignature', 'keyEncipherment'] : ['digitalSignature', 'keyEncipherment', 'keyCertSign'],
      purposes: [serverAuth],
      purposesCritical: false,
    });
  await withPki(async () => {
    const root = await createAuthorityRoot('a root');
    const inputs: Parameters<typeof createIdentity>[0][] = [
      { commonName: 'no key usage', usage: null },
      { commonName: 'digitalSignature', usage: ['digitalSignature'] },
      { commonName: 'nonRepudiation', usage: ['nonRepudiation'] },
      { commonName: 'keyEncipherment', usage: ['keyEncipherment'] },
      { commonName: 'a certificate authority', usage: ['keyCertSign', 'cRLSign'] },
      { commonName: 'document signing', purposes: [OID.documentSigning] },
      { commonName: 'Adobe', purposes: [OID.adobeAuthenticDocuments] },
      { commonName: 'Microsoft', purposes: [OID.microsoftDocumentSigning] },
      { commonName: 'email protection', purposes: [OID.emailProtection] },
      { commonName: 'any purpose', purposes: [OID.anyExtendedKeyUsage] },
      { commonName: 'not critical', purposes: [OID.documentSigning], purposesCritical: false },
      { commonName: 'server authentication', purposes: [serverAuth] },
      { commonName: 'client authentication', purposes: [clientAuth] },
      { commonName: 'code signing', purposes: [codeSigning] },
      { commonName: 'timestamping', purposes: [OID.timeStamping] },
      { commonName: 'server and email', purposes: [serverAuth, OID.emailProtection] },
      { commonName: 'key usage fits, extended does not', usage: ['digitalSignature', 'nonRepudiation'], purposes: [serverAuth] },
      { commonName: 'extended fits, key usage does not', usage: ['keyEncipherment'], purposes: [OID.documentSigning] },
    ];
    const steps: Step[] = [];
    for (const input of inputs) {
      const signer = await createIdentity({ ...input, issuer: root });
      steps.push(judge(await signatureOf(signer), bare(root.certificate)));
    }
    anchorCase('key usage and extended key usage, each when present, and both', 'trust.test.ts:328', steps);
  });
  await withPki(async () => {
    const root = await createAuthorityRoot('a root');
    const issued = await webServer(root);
    const own = await webServer();
    const issuedCms = await signatureOf(issued);
    const ownCms = await signatureOf(own);
    const seal = await createIdentity({ commonName: 'our seal', ca: true });
    anchorCase('from every source, a certificate listed as it is included', 'trust.test.ts:381', [
      judge(issuedCms, bare(root.certificate)),
      judge(issuedCms, answering({ anchors: [anchorJson({ certificate: root.certificate, uses: ['signatures'] }, { kind: 'other', name: 'a list' })], missing: [] }, 'anchors')),
      judge(issuedCms, trusted({ certificate: root.certificate })),
      judge(issuedCms, trusted({ certificate: root.certificate, signers: [issued.certificate] })),
      judge(issuedCms, trusted({ certificate: issued.certificate })),
      judge(issuedCms, combined(bare(), trusted({ certificate: root.certificate }))),
      judge(ownCms, bare(own.certificate)),
      judge(ownCms, trusted({ certificate: own.certificate, name: 'our server' })),
      judge(await signatureOf(seal), trusted({ certificate: seal.certificate })),
    ]);
  });
  await withPki(async () => {
    const root = await createAuthorityRoot('a root');
    const signature = await signatureOf(await webServer(root));
    const offline = { anchors: failing('offline') };
    anchorCase('a source that could not answer or be read leaves it untrusted, with its gap', 'trust.test.ts:441', [
      judge(signature, offline),
      judge(signature, combined(offline, trusted({ certificate: root.certificate }))),
      judge(signature, bare(new Uint8Array([0]), root.certificate)),
    ]);
  });
  await withPki(async () => {
    const root = await createAuthorityRoot('a root');
    const signature = await signatureOf(await webServer(root));
    anchorCase('without trust, or with no anchors, it is not checked', 'trust.test.ts:467', [
      judge(signature, null),
      judge(signature, bare()),
    ]);
  });
  await withPki(async () => {
    const authority = await createTimestampAuthorityIdentity('the clock');
    const trust = {
      anchors: { $fn: 'trust.anchors', resolves: [$der(authority.certificate)] },
      timestampAnchors: { $fn: 'trust.timestampAnchors', resolves: [$der(authority.certificate)] },
    };
    anchorCase("a timestamp authority's certificate keeps its own rule", 'trust.test.ts:480', [
      judge(await signatureOf(authority), trust),
      judgeAuthority(await tokenOf(authority, new Date(JAN_2026)), trust, new Date(JAN_2026)),
    ]);
  });
}

// ── paths: what a file can make a path search cost ───────────────────────────

/**
 * Upstream's `path-limits.test.ts` builders, over the fixture's RSA keys (upstream issues with
 * fresh ECDSA keys, whose signatures would differ each run): `issue`, `junk`, `anchorNamed`,
 * `mutual`, and a signature by a certificate's key.
 */
const pkijsModule = await import('../../../../packages/core/signature/node_modules/pkijs/build/index.js');
const asn1jsModule = await import('../../../../packages/core/signature/node_modules/asn1js/build/index.js');
let pathSerial = 1;
const pathKeys = () => generateSigningKeyPair('RSA-PKCS1-v1_5', 'sha256', true) as Promise<CryptoKeyPair>;

function pathName(commonName: string) {
  const name = new pkijsModule.RelativeDistinguishedNames();
  name.typesAndValues.push(
    new pkijsModule.AttributeTypeAndValue({ type: '2.5.4.3', value: new asn1jsModule.Utf8String({ value: commonName }) }),
  );
  return name;
}

const keyIdOf = (fill: number) => new asn1jsModule.OctetString({ valueHex: new Uint8Array(20).fill(fill).buffer });

async function issue(input: {
  subject: string;
  issuer: string;
  publicKey: CryptoKey;
  signingKey: CryptoKey;
  authority?: boolean;
  ownKeyId?: number;
  issuerKeyId?: number;
  issuerAndSerial?: Uint8Array;
}): Promise<Uint8Array> {
  const certificate = new pkijsModule.Certificate();
  certificate.version = 2;
  certificate.serialNumber = new asn1jsModule.Integer({ value: pathSerial++ });
  certificate.subject = pathName(input.subject);
  certificate.issuer = pathName(input.issuer);
  certificate.notBefore.value = new Date(Date.now() - DAY_MS);
  certificate.notAfter.value = new Date(Date.now() + 365 * DAY_MS);
  const extensions: InstanceType<typeof pkijsModule.Extension>[] = [];
  if (input.authority !== undefined) {
    const constraints = new pkijsModule.BasicConstraints({ cA: input.authority });
    extensions.push(new pkijsModule.Extension({ extnID: '2.5.29.19', critical: true, extnValue: constraints.toSchema().toBER(false), parsedValue: constraints }));
  }
  if (input.ownKeyId !== undefined) {
    const identifier = keyIdOf(input.ownKeyId);
    extensions.push(new pkijsModule.Extension({ extnID: '2.5.29.14', extnValue: identifier.toBER(false), parsedValue: identifier }));
  }
  if (input.issuerKeyId !== undefined || input.issuerAndSerial) {
    const issuer = input.issuerAndSerial && certificateFromDer(input.issuerAndSerial);
    const authority = new pkijsModule.AuthorityKeyIdentifier(
      issuer
        ? { authorityCertIssuer: [new pkijsModule.GeneralName({ type: 4, value: issuer.issuer })], authorityCertSerialNumber: issuer.serialNumber }
        : { keyIdentifier: keyIdOf(input.issuerKeyId!) },
    );
    extensions.push(new pkijsModule.Extension({ extnID: '2.5.29.35', extnValue: authority.toSchema().toBER(false), parsedValue: authority }));
  }
  if (extensions.length > 0) certificate.extensions = extensions;
  await certificate.subjectPublicKeyInfo.importKey(input.publicKey);
  await certificate.sign(input.signingKey, 'SHA-256');
  return new Uint8Array(certificate.toSchema(true).toBER(false));
}

/** A certificate whose signature and key are filler: no check of it holds. */
function junk(subject: string, issuer: string): Uint8Array {
  const certificate = new pkijsModule.Certificate();
  certificate.version = 2;
  certificate.serialNumber = new asn1jsModule.Integer({ value: pathSerial++ });
  certificate.subject = pathName(subject);
  certificate.issuer = pathName(issuer);
  certificate.notBefore.value = new Date(Date.now() - DAY_MS);
  certificate.notAfter.value = new Date(Date.now() + 365 * DAY_MS);
  certificate.signature.algorithmId = '1.2.840.10045.4.3.2';
  certificate.signatureAlgorithm.algorithmId = '1.2.840.10045.4.3.2';
  const key = new Uint8Array(65);
  key[0] = 4;
  new DataView(key.buffer).setUint32(1, pathSerial);
  certificate.subjectPublicKeyInfo.algorithm.algorithmId = '1.2.840.10045.2.1';
  certificate.subjectPublicKeyInfo.algorithm.algorithmParams = new asn1jsModule.ObjectIdentifier({ value: '1.2.840.10045.3.1.7' });
  certificate.subjectPublicKeyInfo.subjectPublicKey = new asn1jsModule.BitString({ valueHex: key.buffer });
  certificate.signatureValue = new asn1jsModule.BitString({ valueHex: new Uint8Array(70).fill(1).buffer });
  return new Uint8Array(certificate.toSchema(true).toBER(false));
}

async function anchorNamed(name: string, ownKeyId?: number) {
  const keys = await pathKeys();
  const certificate = await issue({ subject: name, issuer: name, publicKey: keys.publicKey, signingKey: keys.privateKey, authority: true, ownKeyId });
  return { certificate, keys };
}

function signedWith(certificate: Uint8Array, privateKey: CryptoKey, carried: Uint8Array[] = []): Promise<Uint8Array> {
  const signer = webCryptoSigner({ privateKey, certificateChain: [certificate, ...carried], hash: 'sha256' });
  return buildDetachedCms({ digest: anchorsDigest, hash: 'sha256', profile: 'cades-b', signer });
}

/** Two groups that issued each other, X and Y, `size` of each, and a signer under X. */
async function mutual(size: number, fillers = 0) {
  const anchor = await anchorNamed('Mutual anchor');
  const x = await pathKeys();
  const y = await pathKeys();
  const signerKeys = await pathKeys();
  const carried: Uint8Array[] = [];
  for (let i = 0; i < size; i++) carried.push(await issue({ subject: 'X', issuer: 'Y', publicKey: x.publicKey, signingKey: y.privateKey }));
  for (let i = 0; i < size; i++) carried.push(await issue({ subject: 'Y', issuer: 'X', publicKey: y.publicKey, signingKey: x.privateKey }));
  for (let i = 0; i < fillers; i++) carried.push(junk('X', 'Y'));
  for (let i = 1; i < fillers; i++) carried.push(junk('Y', 'X'));
  carried.push(junk('Y', 'Mutual anchor'));
  const signer = await issue({ subject: 'Mutual signer', issuer: 'X', publicKey: signerKeys.publicKey, signingKey: x.privateKey });
  return { anchor, cms: await signedWith(signer, signerKeys.privateKey, carried) };
}

/** `trustedCertificates()` over each anchor. */
const trusting = (...anchors: { certificate: Uint8Array }[]) => trusted(...anchors.map(({ certificate }) => ({ certificate })));

const pathCases: ScenarioCase[] = [];
const pathCase = (text: string, test: string, steps: Step[]) =>
  pathCases.push(scenario(`paths-${slugOf(text)}`, `${test}: ${text}.`, steps));

await withPki(async () => {
  const many = await mutual(50);
  pathCase('more than 50 certificates named as one issuer: unknown, and why', 'path-limits.test.ts:346', [
    judge(many.cms, trusting(many.anchor)),
  ]);
});
await withPki(async () => {
  const checked = await mutual(25, 25);
  pathCase('more than 1000 checks: unknown, and why', 'path-limits.test.ts:357', [judge(checked.cms, trusting(checked.anchor))]);
});
await withPki(async () => {
  const anchor = await anchorNamed('Key anchor', 1);
  const pair = await pathKeys();
  const signer = await issue({ subject: 'Signer', issuer: 'Key anchor', publicKey: pair.publicKey, signingKey: anchor.keys.privateKey, issuerKeyId: 2 });
  pathCase("a key identifier that isn't the issuer's own rules that issuer out, whatever its name", 'path-limits.test.ts:422', [
    judge(await signedWith(signer, pair.privateKey), trusting(anchor)),
  ]);
});
await withPki(async () => {
  const anchor = await anchorNamed('Two of a name root');
  const pair = await pathKeys();
  const intermediate = (ownKeyId: number) =>
    issue({ subject: 'Two of a name', issuer: 'Two of a name root', publicKey: pair.publicKey, signingKey: anchor.keys.privateKey, authority: true, ownKeyId });
  const [first, second] = [await intermediate(5), await intermediate(6)];
  const signerKeys = await pathKeys();
  const signer = await issue({ subject: 'Signer', issuer: 'Two of a name', publicKey: signerKeys.publicKey, signingKey: pair.privateKey, issuerKeyId: 6 });
  pathCase('of two issuers with one name and one key, the one whose key identifier is named', 'path-limits.test.ts:437', [
    judge(await signedWith(signer, signerKeys.privateKey, [first, second]), trusting(anchor)),
  ]);
});
await withPki(async () => {
  const anchor = await anchorNamed('Serial anchor');
  const pair = await pathKeys();
  const signer = await issue({ subject: 'Signer', issuer: 'Serial anchor', publicKey: pair.publicKey, signingKey: anchor.keys.privateKey, issuerAndSerial: anchor.certificate });
  pathCase('a certificate that names its issuer by issuer and serial number alone has none', 'path-limits.test.ts:461', [
    judge(await signedWith(signer, pair.privateKey), trusting(anchor)),
  ]);
});
await withPki(async () => {
  const anchor = await anchorNamed('Self');
  const pair = await pathKeys();
  const own = await issue({ subject: 'Self', issuer: 'Self', publicKey: pair.publicKey, signingKey: pair.privateKey, authority: true });
  const others = Array.from({ length: 20 }, () => junk('Self', 'Self'));
  const signerKeys = await pathKeys();
  const signer = await issue({ subject: 'Signer', issuer: 'Self', publicKey: signerKeys.publicKey, signingKey: pair.privateKey });
  pathCase('a certificate that signed itself is where its search ends', 'path-limits.test.ts:476', [
    judge(await signedWith(signer, signerKeys.privateKey, [own, ...others]), trusting(anchor)),
  ]);
});
await withPki(async () => {
  const anchor = await anchorNamed('Offered anchor');
  const signerKeys = await pathKeys();
  const signer = await issue({ subject: 'Offered signer', issuer: 'Offered anchor', publicKey: signerKeys.publicKey, signingKey: anchor.keys.privateKey });
  const cms = await signedWith(signer, signerKeys.privateKey);
  const offered = Array.from({ length: 1000 }, (_, i) => junk(`Offered filler ${i}`, 'Nobody'));
  const extra = junk('Another issuer', 'Nobody');
  const withCandidate = answering(
    { anchors: [anchorJson({ certificate: anchor.certificate, uses: ['signatures', 'certification', 'timestamps'] }, { kind: 'app', name: 'Offered anchor' })], missing: [], candidates: [$der(extra)] },
  );
  pathCase("more than 1000 certificates: unknown, and the trust port isn't asked", 'path-limits.test.ts:506', [
    judgeAmong(cms, trusting(anchor), offered),
    judgeAmong(cms, trusting(anchor), [...offered, junk('One more', 'Nobody')]),
    judgeAmong(cms, withCandidate, offered),
  ]);
});
for (const form of ['NFC', 'NFD'] as const) {
  await withPki(async () => {
    const name = 'Café';
    const anchor = await anchorNamed(name.normalize(form));
    const signerKeys = await pathKeys();
    const signer = await issue({
      subject: 'A signer',
      issuer: name.normalize(form === 'NFC' ? 'NFD' : 'NFC'),
      publicKey: signerKeys.publicKey,
      signingKey: anchor.keys.privateKey,
    });
    pathCase(`an issuer name in ${form} matches its other Unicode form`, 'path-limits.test.ts:576', [
      judge(await signedWith(signer, signerKeys.privateKey), trusting(anchor)),
    ]);
  });
}
await withPki(async () => {
  const anchor = await anchorNamed('Prepared  Anchor');
  const signerKeys = await pathKeys();
  const signer = await issue({ subject: 'Prepared signer', issuer: ' prepared anchor ', publicKey: signerKeys.publicKey, signingKey: anchor.keys.privateKey });
  pathCase('names are the same after string preparation: case and runs of spaces', 'path-limits.test.ts:596', [
    judge(await signedWith(signer, signerKeys.privateKey), trusting(anchor)),
  ]);
});
// Not an upstream case: pkijs compares prepared names with `localeCompare`, which passes over
// the code points collation ignores, such as U+00AD SOFT HYPHEN. The intermediate names its
// issuer with one and links to the anchor by key identifier; a filler of the same name that
// names the anchor plainly lets the search reach the anchor, which it finds by name.
await withPki(async () => {
  const anchor = await anchorNamed('TestRoot', 7);
  const middle = await pathKeys();
  const intermediate = await issue({
    subject: 'Soft hyphen intermediate',
    issuer: 'Test\u00ADRoot',
    publicKey: middle.publicKey,
    signingKey: anchor.keys.privateKey,
    authority: true,
    issuerKeyId: 7,
  });
  const signerKeys = await pathKeys();
  const signer = await issue({
    subject: 'Soft hyphen signer',
    issuer: 'Soft hyphen intermediate',
    publicKey: signerKeys.publicKey,
    signingKey: middle.privateKey,
  });
  const filler = junk('Soft hyphen intermediate', 'TestRoot');
  pathCase('an issuer name with a soft hyphen chains to the anchor named without it', 'AttributeTypeAndValue.isEqual', [
    judge(await signedWith(signer, signerKeys.privateKey, [intermediate, filler]), trusting(anchor)),
  ]);
});

// ── held paths asked about withdrawal (long-term.test.ts, collect.test.ts) ──

/**
 * Cases of upstream's `test/long-term.test.ts` and `test/collect.test.ts` about the paths that
 * hold, each asked whether a certificate on it was withdrawn. Every identity is built under
 * {@link withPki}, with "now" at 2026-01-15, the time each scenario judges "now" at, and the
 * times upstream takes from the clock set from it as the test does.
 */
const heldCases: ScenarioCase[] = [];
const heldCase = (suite: string, text: string, test: string, steps: Step[], engine: Record<string, FakeDocumentSpec>) =>
  heldCases.push(scenario(`${suite}-${slugOf(text)}`, `${test}: ${text}.`, steps, engine));
/** Open document `id` of the scenario's engine, as `openDoc` opens `d`. */
const openAs = (id: string): Step => ({ op: 'call', target: 'documents', method: 'open', args: [{ kind: 'bytes', id, bytes: $b('') }] });
/** A document whose one signature, by `signer`, is `cms`, with `info` as its validation data. */
const heldDoc = (cms: Uint8Array, signer: string, info: ReturnType<typeof stored>): FakeDocumentSpec => ({
  pages: [],
  services: ['signatures'],
  responses: [
    { path: 'signatures.list', value: { chainValid: true, revisions: [{ index: 0 }], signatures: [{ ...ltvSignature, signer: { name: signer } }], protection: {} } },
    { path: 'signatures.getValidationInfo', value: info },
    { path: 'signatures.getContents', value: $der(cms) },
    { path: 'signatures.getDigest', value: $der(authority.digest) },
  ],
});
/** Upstream's `both`: the signature judged by default, at the earliest timestamp, and now. */
const bothOf = (doc: string, trust: unknown) => [
  call('validateSignatures', doc, { trust }),
  call('validateSignatures', doc, { trust, validationTime: { kind: 'earliest-timestamp' } }),
  call('validateSignatures', doc, { trust, validationTime: { kind: 'now' } }),
];

// long-term.test.ts:430 "a timestamp authority under a root", :521 "its own certificate trusted as it is"
await withPki(async () => {
  const MINUTE = 60 * 1000;
  const HOUR = 60 * MINUTE;
  const DAY = 24 * HOUR;
  const SIGNED = new Date(JAN_2026 - 6 * HOUR);
  const after = (ms: number) => new Date(SIGNED.getTime() + ms);
  let clock = new Date(JAN_2026);
  const ca = await createTestCertificateAuthority({ commonName: 'the certificate authority', now: () => clock });
  const signer = await ca.issueSigner({ commonName: 'Ada' });
  const keys = await generateSigningKeyPair('RSA-PKCS1-v1_5', 'sha256', true);
  const rootCertificate = await issueCertificate({
    kind: 'authority',
    commonName: 'the authority root',
    publicKey: keys.publicKey,
    privateKey: keys.privateKey,
    notBefore: new Date(JAN_2026 - 60 * DAY),
  });
  const rootDer = new Uint8Array(rootCertificate.toSchema(true).toBER(false));
  const root: TestIdentity = {
    certificate: rootDer,
    keys: keys as CryptoKeyPair,
    signer: webCryptoSigner({ privateKey: keys.privateKey, certificateChain: [rootDer] }),
  };
  const under = await createTimestampAuthorityIdentity('the issued authority', root, { notBefore: new Date(JAN_2026 - 60 * DAY) });
  /** The root's list of withdrawn certificates, made an hour after the signing. */
  const list = (withdrawn: Date | null) =>
    buildCrl({
      issuer: { certificate: certificateFromDer(root.certificate), privateKey: root.keys.privateKey },
      thisUpdate: after(HOUR),
      nextUpdate: after(7 * DAY),
      revoked: withdrawn ? [{ serialNumber: certificateFromDer(under.certificate).serialNumber, at: withdrawn }] : [],
    });
  // What the authority answers about Ada when its clock says a minute after the signing.
  clock = after(MINUTE);
  const ada = certificateFromDer(signer.certificate);
  const ocsp = await ca.revocation.fetch({
    kind: 'ocsp',
    url: revocationAddresses(ada).ocsp[0]!,
    body: await buildOcspRequest(ada, certificateFromDer(ca.certificate)),
  });
  // Signed as Ada with a token of the issued authority, which carries its own certificate and
  // not the root's.
  const signed = await buildDetachedCms({ digest: authority.digest, hash: 'sha256', profile: 'cades-b', signer });
  const value = signatureValueOf(parseCmsInternal(signed).signerInfo);
  const token = await buildTestToken({ digest: sha256(value), authority: under.signer, genTime: SIGNED });
  const cms = addUnsignedAttribute(signed, timestampTokenAttribute(token));
  const port = {
    anchors: { $fn: 'trust.anchors', resolves: [$der(ca.certificate)] },
    timestampAnchors: { $fn: 'trust.timestampAnchors', resolves: [$der(under.certificate)] },
  };
  /** `signedAsItIs`: the file holds the answer about Ada, and with `issuerInFile` the root's certificate. */
  const asItIs = (issuerInFile: boolean, more: { certificates?: Uint8Array[]; crls?: Uint8Array[] } = {}) =>
    heldDoc(cms, 'Ada', stored({
      ocspResponses: [ocsp],
      certificates: [...(issuerInFile ? [root.certificate] : []), ...(more.certificates ?? [])],
      crls: more.crls ?? [],
    }));
  const good = await list(null);

  heldCase('long-term', 'with its issuer at hand, the issuer is asked', 'long-term.test.ts:539', [
    ...bothOf('d', port),
    openAs('e'),
    ...bothOf('e', port),
  ], { d: asItIs(true), e: asItIs(true, { crls: [good] }) });
  heldCase('long-term', 'a directly trusted authority can use an issuer supplied only by the app', 'long-term.test.ts:568', [
    ...bothOf('d', { ...port, timestampAnchors: { $fn: 'trust.timestampAnchors', resolves: [$der(under.certificate), $der(root.certificate)] } }),
  ], { d: asItIs(false, { crls: [await list(after(-HOUR))] }) });
  heldCase('long-term', 'a withdrawal its issuer shows reads revoked', 'long-term.test.ts:587', [
    ...bothOf('d', port),
  ], { d: asItIs(true, { crls: [await list(after(2 * HOUR))] }) });
  heldCase('long-term', 'with no issuer at hand, nobody was asked: unknown, never good', 'long-term.test.ts:601', [
    ...bothOf('d', port),
    openAs('e'),
    ...bothOf('e', port),
  ], { d: asItIs(false, { crls: [good] }), e: asItIs(false, { crls: [good], certificates: [root.certificate] }) });
});

// collect.test.ts:509 "a signer under an intermediate the signature leaves out"
await withPki(async () => {
  const HOUR = 3600 * 1000;
  const DAY = 24 * HOUR;
  const URL_BASE = 'http://issuing.invalid';
  const SIGNED = new Date(JAN_2026 - HOUR);
  const authorityOfTime = await createTimestampAuthorityIdentity('the timestamp authority', undefined, {
    notBefore: new Date(JAN_2026 - 60 * DAY),
  });
  const make = async (
    kind: 'authority' | 'signer',
    commonName: string,
    issuer?: Issuer,
    addresses?: { ocsp?: string; crl?: string; issuer?: string },
  ): Promise<Issuer> => {
    const pair = await generateSigningKeyPair('RSA-PKCS1-v1_5', 'sha256', true);
    return {
      certificate: await issueCertificate({
        kind,
        commonName,
        publicKey: pair.publicKey,
        ...(issuer ? { issuer } : { privateKey: pair.privateKey }),
        ...(addresses ? { addresses } : {}),
      }),
      privateKey: pair.privateKey,
    };
  };
  const derOf = (certificate: Issuer['certificate']) => new Uint8Array(certificate.toSchema(true).toBER(false));
  const root = await make('authority', 'the root');
  const intermediate = await make('authority', 'the intermediate', root, { crl: `${URL_BASE}/root.crl` });
  const signing = await make('signer', 'Grace', intermediate, { ocsp: `${URL_BASE}/ocsp`, issuer: `${URL_BASE}/intermediate.cer` });
  const leaf = webCryptoSigner({ privateKey: signing.privateKey, certificateChain: [derOf(signing.certificate)] });
  // What upstream's source serves, in the order a check asks: the issuer, Grace's responder,
  // the root's list.
  const served = [
    derOf(intermediate.certificate),
    await buildOcspResponse({
      certificate: signing.certificate,
      issuer: intermediate.certificate,
      signer: intermediate,
      status: 'good',
      producedAt: new Date(JAN_2026),
      thisUpdate: new Date(JAN_2026),
      nextUpdate: new Date(JAN_2026 + HOUR),
    }),
    await buildCrl({ issuer: root, thisUpdate: new Date(JAN_2026), nextUpdate: new Date(JAN_2026 + DAY), revoked: [] }),
  ];
  const signed = await buildDetachedCms({ digest: authority.digest, hash: 'sha256', profile: 'cades-b', signer: leaf });
  const value = signatureValueOf(parseCmsInternal(signed).signerInfo);
  const token = await buildTestToken({ digest: sha256(value), authority: authorityOfTime.signer, genTime: SIGNED });
  const fromList = { kind: 'other', name: 'a list' };
  const list = answering({
    anchors: [
      anchorJson({ certificate: derOf(root.certificate), uses: ['signatures'] }, fromList),
      anchorJson({ certificate: authorityOfTime.certificate, uses: ['timestamps'] }, fromList),
    ],
    missing: [],
  });
  heldCase('collect', 'a list is asked again with the fetched issuer, and its anchor then holds', 'collect.test.ts:631', [
    call('validateSignatures', 'd', {
      trust: list,
      revocation: { fetch: { $fn: 'revocation.fetch', seq: served.map((der) => ({ resolves: $der(der) })) } },
    }),
  ], { d: heldDoc(addUnsignedAttribute(signed, timestampTokenAttribute(token)), 'Grace', stored()) });
});

// ── signatures in a document: judgements and verdicts ────────────────────────

const documentCases: ScenarioCase[] = [];
/** A case named `<suite>-<slug>` for the `it()` it ports, `test` being where that is upstream. */
const documentCase = (suite: string, text: string, test: string, steps: Step[], engine?: Record<string, FakeDocumentSpec>) =>
  documentCases.push(scenario(`${suite}-${slugOf(text)}`, `${test}: ${text}.`, steps, engine));
/** What the engine hashes the bytes a signature seals to, unless a case says otherwise. */
const SEALED_DIGEST = digestBytes(32, 31);
const OTHER_DIGEST = digestBytes(32, 9);
/** A signed field as the engine lists it. */
type Sealed = {
  name: string;
  cms: Uint8Array;
  /** The revision it seals; its byte range covers every byte before its /Contents. */
  revision: number | null;
  kind?: 'signature' | 'timestamp';
  docMdp?: number | null;
  catalogCertification?: boolean;
  /** The name the file states. */
  signer?: string;
  /** What the engine hashes the bytes it seals to. */
  digest?: Uint8Array;
};
const fieldNamed = (name: string) => ({ kind: 'fqn', name });
/** Revision `r` seals bytes 0 to 10000·r, then its /Contents, then 100 more bytes. */
const byteRangeOf = (revision: number | null) => {
  const r = revision ?? 1;
  return [0, 10000 * r, 10000 * r + 8192, 100];
};
const listedAs = (sealed: Sealed, index: number) => ({
  ...ltvSignature,
  index,
  field: fieldNamed(sealed.name),
  fieldName: sealed.name,
  kind: sealed.kind ?? 'signature',
  subFilter: sealed.kind === 'timestamp' ? 'ETSI.RFC3161' : 'ETSI.CAdES.detached',
  byteRange: byteRangeOf(sealed.revision),
  revisionIndex: sealed.revision,
  signer: sealed.kind === 'timestamp' ? null : { name: sealed.signer ?? sealed.name },
  docMdp: sealed.docMdp ?? null,
  catalogCertification: sealed.catalogCertification ?? false,
});
/**
 * A document of `revisions` revisions holding `sealed`, with an empty security store unless
 * `store` answers. `more` comes first, so it can answer before the defaults.
 */
const docOf = (
  sealed: Sealed[],
  over: { revisions?: number; store?: ResponseSpec[]; more?: ResponseSpec[] } = {},
): FakeDocumentSpec => ({
  pages: [],
  services: ['signatures'],
  responses: [
    ...(over.more ?? []),
    {
      path: 'signatures.list',
      value: {
        chainValid: true,
        revisions: Array.from({ length: over.revisions ?? 2 }, (_, index) => ({ index })),
        signatures: sealed.map(listedAs),
        protection: {},
      },
    },
    ...(over.store ?? [{ path: 'signatures.getValidationInfo', value: stored() }]),
    ...sealed.flatMap((each): ResponseSpec[] => [
      { path: 'signatures.getContents', args: [fieldNamed(each.name)], value: $der(each.cms) },
      { path: 'signatures.getDigest', args: [fieldNamed(each.name), 'sha256'], value: $der(each.digest ?? SEALED_DIGEST) },
    ]),
  ],
});
/** An analysis as the engine answers it, `later` revisions after the one sealed. */
const analysisWith = (
  verdict: string,
  over: { basis?: string; later?: number; undone?: number[]; restrictions?: unknown[]; primary?: unknown } = {},
) => ({
  current: { verdict, primary: over.primary ?? null },
  basis: { source: over.basis ?? 'persisted' },
  later: { revisionCount: over.later ?? 1, undoneObjectNumbers: over.undone ?? [] },
  restrictions: over.restrictions ?? [],
});
/** The engine's answer to `analyze({ since: { signatureIndex: index }, until })`. */
const analyzed = (index: number, until: string | null, value: unknown, times?: number): ResponseSpec => ({
  path: 'signatures.analyze',
  args: [{ since: { signatureIndex: index }, ...(until === null ? {} : { until }) }],
  value,
  ...(times === undefined ? {} : { times }),
});
/** A DocMDP restriction of signature `signatureIndex`, `own` for the signature analyzed. */
const docMdpOf = (signatureIndex: number, revisionIndex: number, own: boolean) => ({
  signatureIndex,
  revisionIndex,
  source: 'docmdp',
  own,
  permission: 2,
});
const ADDS_NOTHING: ResponseSpec = {
  path: 'signatures.addValidationInfo',
  args: [{}],
  value: { added: { certificates: 0, ocspResponses: 0, crls: 0 } },
};
/** A CAdES signature over `SEALED_DIGEST` by `key`, with a token from `stamp` over its value. */
async function sealedBy(key: RawSigner, stamp?: (digest: Uint8Array) => Promise<Uint8Array>): Promise<Uint8Array> {
  const cms = await buildDetachedCms({ digest: SEALED_DIGEST, hash: 'sha256', profile: 'cades-b', signer: key });
  if (!stamp) return cms;
  const value = signatureValueOf(parseCmsInternal(cms).signerInfo);
  return addUnsignedAttribute(cms, timestampTokenAttribute(await stamp(sha256(value))));
}
/** A port of the older kind: `anchors` and, when given, `timestampAnchors`. */
const olderPort = (anchors: Uint8Array[], timestamps?: Uint8Array[]) => ({
  anchors: { $fn: 'trust.anchors', resolves: anchors.map($der) },
  ...(timestamps ? { timestampAnchors: { $fn: 'trust.timestampAnchors', resolves: timestamps.map($der) } } : {}),
});
const validating = (doc: string, options?: Record<string, unknown>) =>
  options === undefined ? call('validateSignatures', doc) : call('validateSignatures', doc, options);
const certificateDer = (certificate: Issuer['certificate']) => new Uint8Array(certificate.toSchema(true).toBER(false));
const issuerOfIdentity = (identity: TestIdentity): Issuer => ({
  certificate: certificateFromDer(identity.certificate),
  privateKey: identity.keys.privateKey,
});

// anchors.test.ts:912 "in a signed document": a seal under an issuing authority, a clock
await withPki(async () => {
  const MINUTE = 60 * 1000;
  const HOUR = 60 * MINUTE;
  const DAY = 24 * HOUR;
  const SIGNED = new Date(Math.floor((JAN_2026 - 6 * HOUR) / 1000) * 1000);
  const after = (ms: number) => new Date(SIGNED.getTime() + ms);
  const clock = await createTimestampAuthorityIdentity('the clock', undefined, { notBefore: daysAgo(60) });
  const issued = async (kind: 'authority' | 'signer', commonName: string, issuer?: Issuer): Promise<Issuer> => {
    const keys = await generateSigningKeyPair('RSA-PKCS1-v1_5', 'sha256', true);
    return {
      certificate: await issueCertificate({
        kind,
        commonName,
        publicKey: keys.publicKey,
        ...(issuer ? { issuer } : { privateKey: keys.privateKey }),
        notBefore: daysAgo(30),
      }),
      privateKey: keys.privateKey,
    };
  };
  const root = await issued('authority', 'a list root');
  const issuing = await issued('authority', 'our issuing authority', root);
  const seal = await issued('signer', 'our seal', issuing);
  const sealKey = webCryptoSigner({ privateKey: seal.privateKey, certificateChain: [certificateDer(seal.certificate), certificateDer(issuing.certificate)] });
  const stamping = (digest: Uint8Array) => buildTestToken({ digest, authority: clock.signer, genTime: SIGNED });
  /** `issuer`'s list of withdrawn certificates, an hour after the signing. */
  const listOf = (issuer: Issuer, withdrawn: { of: Issuer; at: Date }[] = []) =>
    buildCrl({
      issuer,
      thisUpdate: after(HOUR),
      nextUpdate: after(7 * DAY),
      revoked: withdrawn.map((entry) => ({ serialNumber: entry.of.certificate.serialNumber, at: entry.at })),
    });
  const rootDer = certificateDer(root.certificate);
  const issuingDer = certificateDer(issuing.certificate);
  const sealDer = certificateDer(seal.certificate);
  const own = trusted(
    { certificate: issuingDer, signers: [sealDer], name: 'our seal' },
    { certificate: clock.certificate, uses: ['timestamps'], name: 'our clock' },
  );
  const list = listPort('a list', [
    { certificate: rootDer, uses: ['signatures', 'timestamps'] },
    { certificate: clock.certificate, uses: ['timestamps'] },
  ]);
  const certifiers = listPort('a list', [
    { certificate: rootDer, uses: ['certification'] },
    { certificate: clock.certificate, uses: ['timestamps'] },
  ]);
  /** The same two sources as ports of the older kind: one bare list of certificates. */
  const older = (first: Uint8Array, second: Uint8Array) => olderPort([first, second], [clock.certificate]);
  const cms = await sealedBy(sealKey, stamping);
  /** Upstream's `sealed`: the fixture signed as the seal, with a timestamp from the clock. */
  const sealed = (over: Partial<Sealed> = {}, doc: Parameters<typeof docOf>[1] = {}) =>
    docOf([{ name: 'sig', cms, revision: 1, ...over }], doc);
  /** Upstream's `certified`: the same signature, certifying with permission 2. */
  const certified = (doc: Parameters<typeof docOf>[1] = {}) => sealed({ docMdp: 2, catalogCertification: true }, doc);
  const withCrls = (...crls: Uint8Array[]): Parameters<typeof docOf>[1] => ({
    store: [{ path: 'signatures.getValidationInfo', value: stored({ crls }) }],
  });

  documentCase('anchors', 'the verdict says through which source, along which path, and with which gaps', 'anchors.test.ts:1030', [
    validating('d', { trust: combined(own, listPort('a down list', [], [gapOf('a down list', 'not-loaded')])) }),
    validating('d', { trust: trusted({ certificate: clock.certificate, uses: ['timestamps'] }) }),
  ], { d: sealed() });

  // a certification (anchors.test.ts:1068)
  documentCase('anchors', 'is judged for certification, and nothing else vouches for it', 'anchors.test.ts:1084', [
    validating('d', { trust: list }),
    validating('d', { trust: certifiers }),
    // A source of qualified status is asked about signatures and timestamps, never certification.
    validating('d', {
      trust: { ...certifiers, qualification: { $fn: 'trust.qualification', rejects: { message: 'no qualification data' } } },
    }),
    openAs('e'),
    validating('e', { trust: list }),
  ], { d: certified(), e: sealed() });

  const laterRevision = (over: Partial<Sealed>, restrictions: unknown[]) =>
    sealed(over, { revisions: 3, more: [analyzed(0, 'persisted', analysisWith('permitted', { restrictions }))] });
  documentCase('anchors', 'is the one the revision it seals names, whatever a later revision says', 'anchors.test.ts:1122', [
    // A later revision drops the catalog's word.
    validating('d', { trust: list }),
    validating('d', { trust: certifiers }),
    // A later revision drops the signature's own DocMDP reference.
    openAs('e'),
    validating('e', { trust: list }),
    validating('e', { trust: certifiers }),
    // A later revision names an approval signature as the certification.
    openAs('f'),
    validating('f', { trust: certifiers }),
    validating('f', { trust: list }),
  ], {
    d: laterRevision({ docMdp: 2, catalogCertification: false }, [docMdpOf(0, 1, true)]),
    e: laterRevision({ docMdp: null, catalogCertification: true }, [docMdpOf(0, 1, true)]),
    f: laterRevision({ docMdp: null, catalogCertification: true }, []),
  });

  documentCase('anchors', 'is never a later signature, whose revision only inherits it', 'anchors.test.ts:1181', [
    validating('d', { trust: certifiers }),
  ], {
    d: docOf(
      [
        { name: 'sig', cms, revision: 1, docMdp: 2, catalogCertification: true },
        { name: 'second', cms, revision: 2 },
      ],
      {
        revisions: 4,
        more: [
          analyzed(0, 'persisted', analysisWith('permitted', { later: 2, restrictions: [docMdpOf(0, 1, true)] })),
          analyzed(1, 'persisted', analysisWith('permitted', { restrictions: [docMdpOf(0, 1, false)] })),
        ],
      },
    ),
  });

  documentCase('anchors', 'needs a DocMDP reference, also when the catalog of the revision it seals names it', 'anchors.test.ts:1237', [
    validating('d', { trust: certifiers }),
  ], { d: sealed({ catalogCertification: true }) });

  documentCase('anchors', "when the revision it seals can't be read, is the one its own dictionary says", 'anchors.test.ts:1260', [
    validating('d', { trust: list }),
  ], {
    d: sealed(
      { docMdp: null, catalogCertification: true },
      { revisions: 3, more: [{ path: 'signatures.analyze', error: { message: 'the revision cannot be read' } }] },
    ),
  });

  documentCase('anchors', 'an entry without uses, and a port of the older kind, vouch for it', 'anchors.test.ts:1287', [
    validating('d', { trust: trusted({ certificate: rootDer }, { certificate: clock.certificate, uses: ['timestamps'] }) }),
    validating('d', { trust: older(rootDer, issuingDer) }),
    validating('d', { trust: olderPort([rootDer, clock.certificate]) }),
  ], { d: certified() });

  documentCase('anchors', 'a certifier trusted as it is must have signed itself', 'anchors.test.ts:1303', [
    validating('d', { trust: trusted({ certificate: sealDer, uses: ['certification'] }, { certificate: clock.certificate, uses: ['timestamps'] }) }),
  ], { d: certified() });

  documentCase('anchors', 'a port is told how the time it is asked at was set', 'anchors.test.ts:1512', [
    validating('d', { trust: list }),
    validating('d', { trust: listPort('a list', [{ certificate: rootDer, uses: ['signatures'] }]) }),
    validating('d', { trust: list, validationTime: atTime(after(-HOUR)) }),
    validating('d', { trust: list, validationTime: { kind: 'now' } }),
  ], { d: sealed() });

  const offline = { fetch: { $fn: 'revocation.fetch', rejects: { message: 'offline' } } };
  documentCase('anchors', 'every request of one check carries the same object, and the next check another', 'anchors.test.ts:1548', [
    validating('d', { trust: list, validationTime: { kind: 'now' }, revocation: offline }),
    validating('d', { trust: list, validationTime: { kind: 'now' }, revocation: offline }),
  ], { d: sealed() });

  documentCase('anchors', 'a port that rejects: the check resolves, and every other fact stands', 'anchors.test.ts:1572', [
    validating('d', { trust: { anchors: failing('the directory is down') } }),
  ], { d: sealed() });

  const orders = [combined(own, list), combined(list, own), older(issuingDer, rootDer), older(rootDer, issuingDer)];
  documentCase('anchors', 'the same sources in any order give the same answer; only the name differs', 'anchors.test.ts:1593', [
    ...orders.map((trust) => validating('d', { trust })),
  ], { d: sealed({}, withCrls(await listOf(issuing))) });

  // Upstream's `withoutEmbeddedIssuer`: the seal's certificate alone, and the root's list says
  // the issuing authority was withdrawn.
  const alone = await sealedBy(webCryptoSigner({ privateKey: seal.privateKey, certificateChain: [sealDer] }), stamping);
  const issuingWithdrawn = withCrls(await listOf(issuing), await listOf(root, [{ of: issuing, at: after(-HOUR) }]));
  const withoutEmbeddedIssuer = (more: ResponseSpec[] = []) =>
    docOf([{ name: 'sig', cms: alone, revision: 1 }], { ...issuingWithdrawn, more });
  documentCase('anchors', 'an issuer supplied by the app still leads to the root that withdrew it', 'anchors.test.ts:1641', [
    ...orders.map((trust) => validating('d', { trust })),
  ], { d: withoutEmbeddedIssuer() });

  const writes: ResponseSpec[] = [
    ADDS_NOTHING,
    { path: 'signatures.addValidationInfo', value: { added: { certificates: 1, ocspResponses: 0, crls: 0 } } },
  ];
  documentCase('anchors', 'collecting refuses a withdrawn issuer before writing any certificates', 'anchors.test.ts:1661', [
    call('addValidationInfo', 'd', { trust: combined(own, list) }),
  ], { d: withoutEmbeddedIssuer(writes) });

  // A directory that answers with the list's anchors only when the issuing authority is among
  // the candidates, which only the proposed store holds: the requests come in this order, and
  // the ones after the fourth carry it.
  const nothing = { resolves: { anchors: [], missing: [] } };
  const rootList = {
    resolves: {
      anchors: [
        anchorJson({ certificate: rootDer, uses: ['signatures', 'timestamps'] }, { kind: 'other', name: 'a list' }),
        anchorJson({ certificate: clock.certificate, uses: ['timestamps'] }, { kind: 'other', name: 'a list' }),
      ],
      missing: [],
    },
  };
  const directory = {
    anchors: { $fn: 'trust.anchors', resolves: [] },
    trustAnchors: { $fn: 'trust.trustAnchors', seq: [nothing, nothing, nothing, nothing, rootList] },
  };
  documentCase('anchors', 'a list that recognizes only the proposed store can still stop the write', 'anchors.test.ts:1677', [
    call('addValidationInfo', 'd', { trust: combined(own, directory) }),
  ], { d: withoutEmbeddedIssuer(writes) });

  documentCase('anchors', 'a withdrawal one path shows is never hidden by another', 'anchors.test.ts:1699', [
    ...orders.map((trust) => validating('d', { trust })),
  ], { d: sealed({}, issuingWithdrawn) });

  const approval = await issued('signer', 'approver', issuing);
  const approvalKey = webCryptoSigner({ privateKey: approval.privateKey, certificateChain: [certificateDer(approval.certificate), issuingDer] });
  const unstamped = await sealedBy(sealKey);
  const approved = await sealedBy(approvalKey, stamping);
  /** The seal's signature, then an approval timestamped by the clock, with `crls` stored. */
  const approvedDoc = (crls: Uint8Array[] | null) =>
    docOf(
      [
        { name: 'sig', cms: unstamped, revision: 1 },
        { name: 'approval', cms: approved, revision: 2 },
      ],
      {
        revisions: 3,
        more: [analyzed(0, 'persisted', analysisWith('permitted'))],
        ...(crls ? withCrls(...crls) : {}),
      },
    );
  const approvals: Record<string, FakeDocumentSpec> = {};
  const approvalSteps: Step[] = [];
  for (const [index, withdrawn] of [null, approval, seal].entries()) {
    const [unproven, proven] = [`u${index}`, `p${index}`];
    approvals[unproven] = approvedDoc(null);
    approvals[proven] = approvedDoc([await listOf(issuing, withdrawn ? [{ of: withdrawn, at: after(-HOUR) }] : [])]);
    const trust = older(issuingDer, rootDer);
    approvalSteps.push(openAs(unproven), validating(unproven, { trust }), openAs(proven), validating(proven, { trust }));
  }
  documentCase('anchors', 'a timestamped approval can prove an earlier signature only with good revocation evidence', 'anchors.test.ts:1722', [
    ...approvalSteps,
  ], { d: approvedDoc(null), ...approvals });

  documentCase('anchors', 'only our seal: withdrawn before the trusted timestamp, and after it', 'anchors.test.ts:1768', [
    validating('d', { trust: own }),
    validating('d', { trust: own, validationTime: { kind: 'now' } }),
    openAs('e'),
    validating('e', { trust: own }),
  ], {
    d: sealed({}, withCrls(await listOf(issuing, [{ of: seal, at: after(30 * MINUTE) }]))),
    e: sealed({}, withCrls(await listOf(issuing, [{ of: seal, at: after(-HOUR) }]))),
  });
});

// anchors.test.ts:1317, :1341, :1373: signers of other kinds, under the same clock
await withPki(async () => {
  const HOUR = 3600 * 1000;
  const DAY = 24 * HOUR;
  const SIGNED = new Date(Math.floor((JAN_2026 - 6 * HOUR) / 1000) * 1000);
  const after = (ms: number) => new Date(SIGNED.getTime() + ms);
  const clock = await createTimestampAuthorityIdentity('the clock', undefined, { notBefore: daysAgo(60) });
  const stamping = (digest: Uint8Array) => buildTestToken({ digest, authority: clock.signer, genTime: SIGNED });
  const forTimestamps = { certificate: clock.certificate, uses: ['timestamps'] };
  const signedBy = async (signer: RawSigner) => docOf([{ name: 'sig', cms: await sealedBy(signer, stamping), revision: 1 }]);

  const ownSeal = await createIdentity({ commonName: 'a seal of its own', ca: null });
  documentCase('anchors', "a seal that signed itself, and isn't a certificate authority: valid, and nobody to ask", 'anchors.test.ts:1317', [
    validating('d', { trust: trusted({ certificate: ownSeal.certificate, uses: ['signatures'] }, forTimestamps) }),
  ], { d: await signedBy(ownSeal.signer) });

  const authorityRoot = await createAuthorityRoot('a list root');
  const server = await createIdentity({
    commonName: 'a web server',
    issuer: authorityRoot,
    usage: ['digitalSignature', 'keyEncipherment'],
    purposes: ['1.3.6.1.5.5.7.3.1'],
    purposesCritical: false,
  });
  documentCase('anchors', "a signer not made for signing isn't trusted, and its timestamp is", 'anchors.test.ts:1341', [
    validating('d', { trust: trusted({ certificate: authorityRoot.certificate }, forTimestamps) }),
  ], { d: await signedBy(server.signer) });

  const listRoot = await createIdentity({
    commonName: 'a list root',
    ca: true,
    usage: ['digitalSignature', 'keyCertSign', 'cRLSign'],
    notBefore: daysAgo(30),
  });
  const webServer = await createIdentity({
    commonName: 'a web server',
    issuer: listRoot,
    usage: ['digitalSignature', 'keyEncipherment'],
    purposes: ['1.3.6.1.5.5.7.3.1'],
    purposesCritical: false,
  });
  const serverCms = await sealedBy(webServer.signer, stamping);
  const listed = async (withdrawn: boolean) =>
    docOf([{ name: 'sig', cms: serverCms, revision: 1 }], {
      store: [{
        path: 'signatures.getValidationInfo',
        value: stored({
          crls: [await buildCrl({
            issuer: issuerOfIdentity(listRoot),
            thisUpdate: after(HOUR),
            nextUpdate: after(7 * DAY),
            revoked: withdrawn ? [{ serialNumber: certificateFromDer(webServer.certificate).serialNumber, at: after(-HOUR) }] : [],
          })],
        }),
      }],
    });
  const rootTrust = trusted({ certificate: listRoot.certificate }, forTimestamps);
  documentCase('anchors', 'a signer not made for signing is still asked about along its path: withdrawn is invalid', 'anchors.test.ts:1373', [
    validating('d', { trust: rootTrust }),
    openAs('e'),
    validating('e', { trust: rootTrust }),
  ], { d: await listed(false), e: await listed(true) });
});

// anchors.test.ts:1419 "checking a withdrawal through a revocation source"
await withPki(async () => {
  const HOUR = 3600 * 1000;
  const DAY = 24 * HOUR;
  const SIGNED = new Date(Math.floor((JAN_2026 - 6 * HOUR) / 1000) * 1000);
  const after = (ms: number) => new Date(SIGNED.getTime() + ms);
  const clock = await createTimestampAuthorityIdentity('the clock', undefined, { notBefore: daysAgo(60) });
  const stamping = (digest: Uint8Array) => buildTestToken({ digest, authority: clock.signer, genTime: SIGNED });
  const addresses = { issuer: 'https://issuer.example/authority.cer', crl: 'https://issuer.example/withdrawn.crl' };
  const server = { purposes: ['1.3.6.1.5.5.7.3.1'], purposesCritical: false };
  const anchor = await createAuthorityRoot('root', undefined, { notBefore: daysAgo(30) });
  const issuer = await createIdentity({
    commonName: 'issuer',
    issuer: anchor,
    ca: true,
    usage: ['digitalSignature', 'keyCertSign', 'cRLSign'],
    notBefore: daysAgo(20),
  });
  const cases: { name: string; profile: Record<string, unknown>; missingIssuer?: boolean; stored?: boolean }[] = [
    { name: 'a signing certificate', profile: {} },
    { name: 'a server certificate', profile: server },
    { name: 'an encryption certificate', profile: { usage: ['keyEncipherment'] } },
    { name: 'a server with a missing issuer', profile: server, missingIssuer: true },
    { name: 'a server with a stored list and a missing issuer', profile: server, missingIssuer: true, stored: true },
  ];
  for (const { name, profile, missingIssuer, stored: kept } of cases) {
    const signer = await createIdentity({ commonName: name, issuer, addresses, ...profile });
    const key = { ...signer.signer, certificateChain: [signer.certificate] };
    const trust = trusted(
      { certificate: missingIssuer ? anchor.certificate : issuer.certificate },
      { certificate: clock.certificate, uses: ['timestamps'] },
    );
    const list = await buildCrl({
      issuer: issuerOfIdentity(issuer),
      thisUpdate: after(HOUR),
      nextUpdate: after(7 * DAY),
      revoked: [{ serialNumber: certificateFromDer(signer.certificate).serialNumber, at: after(-HOUR) }],
    });
    // What the source serves, in the order upstream expects to be asked: the issuer when it is
    // missing, then the list unless the file holds it.
    const served = [...(missingIssuer ? [issuer.certificate] : []), ...(kept ? [] : [list])];
    const fetch = served.length > 0
      ? { $fn: 'revocation.fetch', seq: served.map((der) => ({ resolves: $der(der) })) }
      : { $fn: 'revocation.fetch', rejects: { message: 'unexpected OCSP request' } };
    documentCase('anchors', `a withdrawal makes ${name} invalid`, 'anchors.test.ts:1439', [
      judge(await signatureOf(signer), trust),
      validating('d', { trust, revocation: { fetch } }),
    ], {
      d: docOf([{ name: 'sig', cms: await sealedBy(key, stamping), revision: 1 }], {
        store: [{ path: 'signatures.getValidationInfo', value: stored({ crls: kept ? [list] : [] }) }],
      }),
    });
  }

  const refused = await createIdentity({ commonName: 'clock', issuer, addresses, ...server });
  const token = await buildTestToken({
    digest: anchorsDigest,
    authority: { ...refused.signer, certificateChain: [refused.certificate] },
    genTime: new Date(JAN_2026),
  });
  documentCase('anchors', 'a certificate refused for timestamping needs no issuer lookup', 'anchors.test.ts:1501', [
    judgeAuthority(token, trusted({ certificate: anchor.certificate }), new Date(JAN_2026)),
  ]);
});

// unsaved-edits.test.ts:34 "unsaved edits and the loaded file"
await withPki(async () => {
  const HOUR = 3600 * 1000;
  const STATED_NAME = 'Ada Lovelace';
  const signer = await createTestSigner({ commonName: 'Unsaved edits' });
  const trust = olderPort([signer.certificate]);
  const cms = await sealedBy(signer);
  const workingCopy = (options: Record<string, unknown> = {}) => ({ ...options, until: 'working-copy' });
  /** Upstream's `signedFile`, with `revisions` revisions in all. */
  const signedFile = (more: ResponseSpec[], over: Partial<Sealed> = {}, revisions = 2, store?: ResponseSpec[]) =>
    docOf([{ name: 'sig', cms, revision: 1, signer: STATED_NAME, ...over }], { revisions, more, ...(store ? { store } : {}) });
  const forbidden = { verdict: 'forbidden', objectNumber: 21, rule: 'form-field', detail: 'a field was added' };

  documentCase('unsaved-edits', 'a failed analysis cannot establish full coverage of the file or working copy', 'unsaved-edits.test.ts:95', [
    validating('d', { trust }),
    validating('d', { trust, until: 'persisted' }),
    validating('d', workingCopy({ trust })),
  ], {
    d: signedFile(
      [analyzed(0, 'persisted', analysisWith('permitted'), 1), { path: 'signatures.analyze', error: { message: 'unavailable' } }],
      {},
      3,
    ),
  });

  documentCase('unsaved-edits', 'an edit the signature permits: valid in both', 'unsaved-edits.test.ts:120', [
    validating('d', workingCopy({ trust })),
  ], { d: signedFile([analyzed(0, 'working-copy', analysisWith('permitted', { basis: 'working-copy' }))]) });

  documentCase('unsaved-edits', 'an edit the signature forbids: invalid once saved, valid in the file', 'unsaved-edits.test.ts:134', [
    validating('d', workingCopy({ trust })),
    validating('d', workingCopy()),
    validating('d', { trust }),
  ], { d: signedFile([analyzed(0, 'working-copy', analysisWith('forbidden', { basis: 'working-copy', primary: forbidden }))]) });

  documentCase('unsaved-edits', 'a changed signed byte: invalid in both, whatever is unsaved', 'unsaved-edits.test.ts:168', [
    validating('d', workingCopy({ trust })),
    validating('d', workingCopy({ trust })),
    validating('d', workingCopy({ trust })),
  ], {
    d: signedFile(
      [
        analyzed(0, 'working-copy', analysisWith('unchanged', { later: 0 }), 1),
        analyzed(0, 'working-copy', analysisWith('permitted', { basis: 'working-copy' }), 1),
        analyzed(0, 'working-copy', analysisWith('forbidden', { basis: 'working-copy', primary: forbidden })),
      ],
      { signer: 'Bda Lovelace', digest: OTHER_DIGEST },
    ),
  });

  documentCase('unsaved-edits', 'a forbidden change saved in the file: invalid in both, whatever is unsaved', 'unsaved-edits.test.ts:201', [
    validating('d', workingCopy({ trust })),
    validating('d', workingCopy({ trust })),
  ], {
    d: signedFile(
      [
        analyzed(0, 'working-copy', analysisWith('forbidden', { primary: forbidden }), 1),
        analyzed(0, 'working-copy', analysisWith('forbidden', { basis: 'working-copy', later: 2, primary: forbidden })),
        analyzed(0, 'persisted', analysisWith('forbidden', { primary: forbidden })),
      ],
      {},
      3,
    ),
  });

  documentCase('unsaved-edits', 'a forbidden change in the file, taken back and not saved: invalid in the file only', 'unsaved-edits.test.ts:228', [
    validating('d', workingCopy({ trust })),
  ], {
    d: signedFile(
      [
        analyzed(0, 'working-copy', analysisWith('permitted', { basis: 'working-copy', later: 2, undone: [21] })),
        analyzed(0, 'persisted', analysisWith('forbidden', { primary: forbidden })),
      ],
      {},
      3,
    ),
  });

  const ca = await createTestCertificateAuthority({ commonName: 'the authority', now: () => new Date(JAN_2026) });
  const ada = await ca.issueSigner({ commonName: 'Ada' });
  ca.revoke(ada, { at: new Date(JAN_2026 - HOUR) });
  const url = revocationAddresses(certificateFromDer(ada.certificate)).crl[0]!;
  const crl = await ca.revocation.fetch({ kind: 'crl', url });
  documentCase('unsaved-edits', 'a withdrawn certificate: invalid in both, whatever is unsaved', 'unsaved-edits.test.ts:249', [
    validating('d', workingCopy({ trust: olderPort([ca.certificate]) })),
    validating('d', workingCopy({ trust: olderPort([ca.certificate]) })),
  ], {
    d: docOf([{ name: 'sig', cms: await sealedBy(ada), revision: 1 }], {
      revisions: 3,
      store: [{ path: 'signatures.getValidationInfo', value: stored({ crls: [crl] }) }],
      more: [
        analyzed(0, 'working-copy', analysisWith('permitted'), 1),
        analyzed(0, 'working-copy', analysisWith('permitted', { basis: 'working-copy', later: 2 })),
        analyzed(0, 'persisted', analysisWith('permitted')),
      ],
    }),
  });

  const twice = (more: ResponseSpec[]) =>
    docOf(
      [
        { name: 'sig', cms, revision: 1, signer: STATED_NAME },
        { name: 'sig2', cms, revision: 2, signer: STATED_NAME },
      ],
      { revisions: 3, more },
    );
  documentCase('unsaved-edits', 'an earlier signature: the file is judged on its own later revisions', 'unsaved-edits.test.ts:286', [
    validating('d', workingCopy({ trust })),
  ], {
    d: twice([
      analyzed(0, 'working-copy', analysisWith('forbidden', { basis: 'working-copy', later: 2, primary: forbidden })),
      analyzed(0, 'persisted', analysisWith('permitted')),
      analyzed(1, 'working-copy', analysisWith('forbidden', { basis: 'working-copy', primary: forbidden })),
    ]),
  });

  documentCase('unsaved-edits', 'the loaded file costs one more analysis, and only where unsaved edits were judged', 'unsaved-edits.test.ts:315', [
    validating('d', workingCopy({ trust })),
    validating('d', workingCopy({ trust })),
  ], {
    d: twice([
      analyzed(0, 'working-copy', analysisWith('permitted'), 1),
      analyzed(1, 'working-copy', analysisWith('unchanged', { later: 0 }), 1),
      analyzed(0, 'working-copy', analysisWith('permitted', { basis: 'working-copy', later: 2 })),
      analyzed(0, 'persisted', analysisWith('permitted')),
      analyzed(1, 'working-copy', analysisWith('permitted', { basis: 'working-copy' })),
    ]),
  });
});

// verdict.test.ts:54 "reading timestamps"
await withPki(async () => {
  const expiredSigner = await createIdentity({
    commonName: 'a signer whose certificate ran out',
    ca: true,
    notBefore: daysAgo(30),
    notAfter: daysAgo(10),
  });
  const clock = await createTimestampAuthorityIdentity('the authority', undefined, { notBefore: daysAgo(60) });
  const trusting = (signer: Uint8Array, ...authorities: Uint8Array[]) => olderPort([signer], authorities);
  const stampedBy = (identity: TestIdentity, genTime: Date) => (digest: Uint8Array) =>
    buildTestToken({ digest, authority: identity.signer, genTime });

  const signer = await createTestSigner();
  // Upstream's test authority stamps the time it is asked at: here, "now".
  const stamper = await createTimestampAuthorityIdentity('the timestamp authority');
  const stamperToken = stampedBy(stamper, new Date(JAN_2026));
  const reason = "the document's security store exceeds the limit of 2000 entries for crls";
  const trust = trusting(signer.certificate, stamper.certificate);
  const fetch = { fetch: { $fn: 'revocation.fetch', resolves: $b('') } };
  documentCase('document', 'a store past its limit leaves the signer and both kinds of timestamp unchecked', 'verdict.test.ts:128', [
    validating('d', { trust }),
    validating('d', { trust, revocation: fetch }),
    call('addValidationInfo', 'd', { trust, partial: true, revocation: fetch }),
  ], {
    d: docOf(
      [
        { name: 'sig', cms: await sealedBy(signer, stamperToken), revision: 1 },
        { name: 'document stamp', cms: await stamperToken(SEALED_DIGEST), revision: 2, kind: 'timestamp' },
      ],
      {
        revisions: 3,
        store: [
          { path: 'signatures.getValidationInfo', times: 1, value: stored() },
          {
            path: 'signatures.getValidationInfo',
            error: { name: 'EngineError', code: 'PayloadTooLarge', message: reason, details: { limit: 'crls', max: 2000, value: 2001 } },
          },
        ],
        more: [analyzed(0, 'persisted', analysisWith('permitted')), ADDS_NOTHING],
      },
    ),
  });

  const lapsed = await createTimestampAuthorityIdentity('old clock', undefined, { notBefore: daysAgo(40), notAfter: daysAgo(15) });
  const original = daysAgo(20);
  const later = daysAgo(18);
  const both = trusting(expiredSigner.certificate, clock.certificate, lapsed.certificate);
  const first = await sealedBy(expiredSigner.signer, stampedBy(lapsed, original));
  const second = await sealedBy(expiredSigner.signer, stampedBy(clock, later));
  const approvedFile = (approvalDigest = SEALED_DIGEST) =>
    docOf(
      [
        { name: 'sig', cms: first, revision: 1 },
        { name: 'approval', cms: second, revision: 2, digest: approvalDigest },
      ],
      { revisions: 3, more: [analyzed(0, 'persisted', analysisWith('permitted'))] },
    );
  documentCase('document', 'a later timestamped signature proves an earlier revision, including its expired timestamp', 'verdict.test.ts:537', [
    validating('d', { trust: both }),
    openAs('e'),
    validating('e', { trust: both }),
    validating('e', { trust: both, validationTime: { kind: 'now' } }),
    validating('e', { trust: trusting(expiredSigner.certificate, lapsed.certificate) }),
    // The timestamp on the approval still verifies, but the approval no longer covers its bytes.
    openAs('f'),
    validating('f', { trust: both }),
  ], {
    d: docOf([{ name: 'sig', cms: first, revision: 1 }]),
    e: approvedFile(),
    f: approvedFile(OTHER_DIGEST),
  });

  documentCase('document', 'a covering timestamp cannot prove a token dated after it', 'verdict.test.ts:606', [
    validating('d', { trust: trusting(expiredSigner.certificate, clock.certificate) }),
  ], {
    d: docOf(
      [
        { name: 'sig', cms: await sealedBy(expiredSigner.signer, stampedBy(clock, daysAgo(18))), revision: 1 },
        { name: 'earlier', cms: await stampedBy(clock, daysAgo(20))(SEALED_DIGEST), revision: 2, kind: 'timestamp' },
      ],
      { revisions: 3, more: [analyzed(0, 'persisted', analysisWith('permitted'))] },
    ),
  });
});

// verdict.test.ts:761 "who signed"
await withPki(async () => {
  const STATED = 'Ada Lovelace';
  const signedAs = (cms: Uint8Array, over: Partial<Sealed> = {}) =>
    docOf([{ name: 'sig', cms, revision: 1, signer: STATED, ...over }]);

  const service = await createIdentity({
    commonName: 'Acme Ltd',
    subject: [{ type: OID.organizationName, value: 'Acme Holdings' }],
    ca: true,
  });
  documentCase('document', "`signerName` is the certificate's common name, whatever name the file states", 'verdict.test.ts:783', [
    validating('d', { trust: olderPort([service.certificate]) }),
    validating('d'),
  ], { d: signedAs(await sealedBy(service.signer)) });

  const acme = await createIdentity({ commonName: 'Acme Ltd', ca: true });
  const acmeCms = await sealedBy(acme.signer);
  documentCase('document', 'a file changed after signing keeps its trusted certificate and its name: only `summary` says it is not valid', 'verdict.test.ts:804', [
    validating('d', { trust: olderPort([acme.certificate]) }),
    openAs('e'),
    validating('e', { trust: olderPort([acme.certificate]) }),
  ], { d: signedAs(acmeCms), e: signedAs(acmeCms, { signer: 'Bda Lovelace', digest: OTHER_DIGEST }) });

  const company = await createIdentity({
    subject: [
      { type: OID.countryName, value: 'GB', encoding: 'printable' },
      { type: OID.organizationName, value: 'Acme Ltd' },
    ],
  });
  documentCase('document', 'a certificate with no common name is named by its organization', 'verdict.test.ts:840', [
    validating('d'),
  ], { d: signedAs(await sealedBy(company.signer)) });

  const nameless = await createIdentity({ subject: [{ type: OID.countryName, value: 'GB', encoding: 'printable' }] });
  documentCase('document', 'a certificate with neither has no name', 'verdict.test.ts:855', [
    validating('d'),
  ], { d: signedAs(await sealedBy(nameless.signer)) });

  documentCase('document', 'a signature whose certificate cannot be read has no name, only what the file states', 'verdict.test.ts:868', [
    validating('d'),
  ], { d: signedAs(new Uint8Array([0x30, 0x03, 0x02, 0x01, 0x05])) });

  const stamper = await createTimestampAuthorityIdentity('Acme Timestamps');
  documentCase('document', "a document timestamp's `signerName` is its authority's name", 'verdict.test.ts:886', [
    validating('d'),
    validating('d', { trust: olderPort([], [stamper.certificate]) }),
  ], { d: docOf([{ name: 'sig', cms: await buildTestToken({ digest: SEALED_DIGEST, authority: stamper.signer, genTime: new Date(JAN_2026) }), revision: 1, kind: 'timestamp' }]) });
});

// ── qualified status (qualification.test.ts) ─────────────────────────────────

const qualificationCases: ScenarioCase[] = [];
/** A case named `qualification-<slug>` for the `it()` it ports, `test` being where that is upstream. */
const qualificationCase = (text: string, test: string, steps: Step[], engine?: Record<string, FakeDocumentSpec>) =>
  qualificationCases.push(scenario(`qualification-${slugOf(text)}`, `${test}: ${text}.`, steps, engine));
const Q_AT = '2025-03-01T10:00:00.000Z';
const Q_ISSUED = '2024-01-01T00:00:00.000Z';
type Status = 'qualified' | 'not-qualified' | 'unknown';
/** Upstream's `service`: a listed service named `name`. */
const qService = (name: string) => ({
  kind: 'eu-trusted-list',
  name,
  country: 'EE',
  provider: 'Test provider',
  service: name,
  serviceType: 'http://uri.etsi.org/TrstSvc/Svctype/CA/QC',
  publisherChecked: true,
  issuedAt: '2025-01-01T00:00:00.000Z',
  refreshedAt: '2025-01-01T00:00:00.000Z',
});
/** Upstream's `signerAnswer`: qualified for signatures, not for the others, its key in a qualified device. */
function signerAnswer(
  overrides: {
    forSignatures?: Status;
    forSeals?: Status;
    forWebsites?: Status;
    device?: Status | null;
    problem?: string;
    services?: unknown[];
    warnings?: string[];
  } = {},
) {
  const forSignatures = overrides.forSignatures ?? 'qualified';
  const forSeals = overrides.forSeals ?? 'not-qualified';
  const forWebsites = overrides.forWebsites ?? 'not-qualified';
  const kinds = { forSignatures, forSeals, forWebsites };
  return {
    use: 'signatures' as const,
    certificate: {
      ...kinds,
      whenJudged: { at: Q_AT, ...kinds },
      whenIssued: { at: Q_ISSUED, ...kinds },
      services: overrides.services ?? [qService('Qualified certificates')],
    },
    device: overrides.device === undefined ? 'qualified' : overrides.device,
    problem: overrides.problem ?? null,
    warnings: overrides.warnings ?? [],
    gaps: [] as unknown[],
  };
}
/** Upstream's `authorityAnswer`. */
const authorityAnswer = (authority: Status, problem: string | null = null) => ({
  use: 'timestamps' as const,
  authority,
  whenJudged: { at: Q_AT, authority },
  whenStamped: { at: Q_AT, authority },
  services: [qService('Qualified timestamps')],
  problem,
  warnings: [] as string[],
  gaps: [] as unknown[],
});
/** Upstream's `signerRequest`, its members in the order the verdict writes a request's. */
const signerRequest = {
  use: 'signatures',
  at: Q_AT,
  atKind: 'now',
  check: {},
  certificate: $b(b64(new Uint8Array([1]))),
  candidates: [],
  stampedAt: null,
};
const ofSigner = (answer: unknown, summaries: [string, string], revocation: string) =>
  call('signatureQualificationOf', answer, summaries, revocation);
const ofTimestamp = (answer: unknown, summary: string, revocation: string) =>
  call('timestampQualificationOf', answer, summary, revocation);
const agreed = (request: unknown, answers: unknown[]) => call('agreedQualification', request, answers);
/** A port with nothing of the older kind and `qualification` scripted as `answer`. */
const qualifying = (answer: Record<string, unknown>) => ({
  anchors: { $fn: 'trust.anchors', resolves: [] },
  qualification: { $fn: 'trust.qualification', ...answer },
});
const saying = (answer: unknown) => qualifying({ resolves: answer });

// "the signature's conclusion" (qualification.test.ts:118)
qualificationCase('qualified: both summaries valid, the certificate qualified for one kind, the device qualified', 'qualification.test.ts:119', [
  ofSigner(signerAnswer(), ['valid', 'valid'], 'good'),
  ofSigner(signerAnswer({ forSignatures: 'not-qualified', forSeals: 'qualified' }), ['valid', 'valid'], 'good'),
]);
qualificationCase("invalid in either summary: not qualified, whatever the certificate's answer", 'qualification.test.ts:133', [
  ...([['invalid', 'valid'], ['valid', 'invalid'], ['invalid', 'invalid']] as [string, string][]).map((summaries) =>
    ofSigner(signerAnswer(), summaries, 'good'),
  ),
  ofSigner(signerAnswer({ forSignatures: 'unknown', problem: 'list-inconsistent' }), ['valid', 'invalid'], 'good'),
]);
qualificationCase('neither summary invalid, not both valid: undecided, for want of the signature', 'qualification.test.ts:152', [
  ...([['valid-untrusted', 'valid'], ['valid', 'indeterminate'], ['valid-untrusted', 'valid-untrusted']] as [string, string][]).map(
    (summaries) => ofSigner(signerAnswer(), summaries, 'good'),
  ),
]);
qualificationCase("qualified for neither signatures nor seals: not qualified, for the certificate's reason", 'qualification.test.ts:165', [
  ofSigner(signerAnswer({ forSignatures: 'not-qualified', device: null, problem: 'not-a-qualified-certificate' }), ['valid', 'valid'], 'good'),
  // Qualified only for websites makes no qualified signature.
  ofSigner(
    signerAnswer({ forSignatures: 'not-qualified', forWebsites: 'qualified', device: null, problem: 'not-a-qualified-certificate' }),
    ['valid', 'valid'],
    'good',
  ),
]);
qualificationCase("undecided for signatures or seals, qualified for neither: undecided, for the certificate's reason", 'qualification.test.ts:190', [
  ofSigner(signerAnswer({ forSignatures: 'unknown', device: null, problem: 'list-not-understood' }), ['valid', 'valid'], 'good'),
  ofSigner(signerAnswer({ forSignatures: 'not-qualified', forSeals: 'unknown', device: null, problem: 'times-disagree' }), ['valid', 'valid'], 'good'),
]);
qualificationCase('a qualified certificate whose key was not in a qualified device: not qualified', 'qualification.test.ts:213', [
  ofSigner(signerAnswer({ device: 'not-qualified' }), ['valid', 'valid'], 'good'),
  ofSigner(signerAnswer({ device: 'unknown', problem: 'list-inconsistent' }), ['valid', 'valid'], 'good'),
]);
qualificationCase("valid, but nobody said its path wasn't withdrawn: undecided", 'qualification.test.ts:227', [
  ofSigner(signerAnswer(), ['valid', 'valid'], 'unknown'),
  // An answer that already says no stays no.
  ofSigner(signerAnswer({ forSignatures: 'not-qualified', problem: 'not-granted' }), ['valid', 'valid'], 'unknown'),
]);

// "a timestamp's conclusion" (qualification.test.ts:242)
qualificationCase('qualified: a valid token from a qualified authority', 'qualification.test.ts:243', [
  ofTimestamp(authorityAnswer('qualified'), 'valid', 'good'),
]);
qualificationCase('an invalid token is not qualified; one not checked is undecided', 'qualification.test.ts:251', [
  ofTimestamp(authorityAnswer('qualified'), 'invalid', 'good'),
  ofTimestamp(authorityAnswer('qualified'), 'indeterminate', 'good'),
]);
qualificationCase("a valid token, but nobody said the authority's path wasn't withdrawn: undecided", 'qualification.test.ts:266', [
  ofTimestamp(authorityAnswer('qualified'), 'valid', 'unknown'),
  ofTimestamp(authorityAnswer('not-qualified', 'not-listed'), 'valid', 'unknown'),
]);
qualificationCase("the authority's answer when it isn't qualified", 'qualification.test.ts:275', [
  ofTimestamp(authorityAnswer('not-qualified', 'not-listed'), 'valid', 'good'),
  ofTimestamp(authorityAnswer('unknown', 'times-disagree'), 'valid', 'good'),
]);

// "several sources" (qualification.test.ts:285)
qualificationCase('answers that agree count once, with every service and warning', 'qualification.test.ts:286', [
  agreed(signerRequest, [
    signerAnswer({ services: [qService('one')], warnings: ['service-listed-twice'] }),
    signerAnswer({ services: [qService('two'), qService('one')], warnings: ['several-types'] }),
  ]),
]);
{
  const signer = signerAnswer();
  const { certificate } = signer;
  const { at, forWebsites, forSeals, forSignatures } = certificate.whenJudged;
  const other = {
    ...signer,
    certificate: {
      ...certificate,
      whenJudged: { forWebsites, forSeals, forSignatures, at },
      whenIssued: { ...certificate.whenIssued, at: '2024-01-01T01:00:00+01:00' },
    },
  };
  const stamp = authorityAnswer('qualified');
  const second = { ...stamp, whenStamped: { authority: stamp.authority, at: Q_AT } };
  const request = { ...signerRequest, use: 'timestamps', stampedAt: Q_AT };
  qualificationCase('equivalent decisions agree across property order and time offsets', 'qualification.test.ts:301', [
    agreed(signerRequest, [signer, other]),
    agreed(request, [stamp, second]),
    agreed(request, [stamp, { ...second, whenStamped: { ...second.whenStamped, at: Q_ISSUED } }]),
  ]);
}
{
  const qualified = signerAnswer();
  const not = signerAnswer({ forSignatures: 'not-qualified', device: null });
  qualificationCase('two that differ decide nothing, in either order', 'qualification.test.ts:329', [
    agreed(signerRequest, [qualified, not]),
    agreed(signerRequest, [not, qualified]),
    // The device decides too.
    agreed(signerRequest, [qualified, signerAnswer({ device: 'not-qualified' })]),
  ]);
}
{
  const gap = { source: { kind: 'app', name: 'lists' }, reason: 'not-loaded', detail: 'offline' };
  const unavailable = {
    ...signerAnswer({ forSignatures: 'unknown', forSeals: 'unknown', forWebsites: 'unknown', device: null, problem: 'source-unavailable' }),
    gaps: [gap],
  };
  const outOfDate = { ...unavailable, problem: 'source-out-of-date', gaps: [{ ...gap, reason: 'out-of-date' }] };
  qualificationCase('a source without its list leaves the deciding to the others, and its gap stays', 'qualification.test.ts:349', [
    agreed(signerRequest, [unavailable, signerAnswer()]),
    agreed(signerRequest, [unavailable, unavailable]),
    agreed(signerRequest, [outOfDate, outOfDate]),
  ]);
}
qualificationCase('a source that fails, or answers the other question, is a gap', 'qualification.test.ts:382', [
  call('qualificationFor', qualifying({ rejects: { message: 'the lists are down' } }), signerRequest),
  call('qualificationFor', saying(authorityAnswer('qualified')), signerRequest),
  call('qualificationFor', { anchors: { $fn: 'trust.anchors', resolves: [] } }, signerRequest),
]);
{
  const good = signerAnswer();
  const malformed: unknown[] = [
    { ...good, certificate: undefined },
    { ...good, certificate: { ...good.certificate, forSignatures: 'yes' } },
    { ...good, certificate: { ...good.certificate, whenJudged: undefined } },
    { ...good, certificate: { ...good.certificate, whenIssued: { at: 'soon' } } },
    { ...good, certificate: { ...good.certificate, whenIssued: { ...good.certificate.whenIssued, at: '2025-02-30T00:00:00Z' } } },
    { ...good, certificate: { ...good.certificate, services: 'all' } },
    { ...good, device: 'maybe' },
    { ...good, problem: 7 },
    { ...good, warnings: [1] },
    { ...good, gaps: [{ reason: 'other' }] },
  ];
  const stamp = authorityAnswer('qualified');
  const timestampRequest = { ...signerRequest, use: 'timestamps' };
  qualificationCase('a source that answers with the wrong shape is a gap, never a rejection', 'qualification.test.ts:405', [
    ...malformed.map((answer) => call('qualificationFor', saying(answer), signerRequest)),
    ...[{ ...stamp, authority: 'yes' }, { ...stamp, whenStamped: null }, { ...stamp, services: undefined }].map((answer) =>
      call('qualificationFor', saying(answer), timestampRequest),
    ),
    // A problem or a warning this version doesn't know still fits.
    call('qualificationFor', saying({ ...good, problem: 'newer-problem', warnings: ['newer-warning'] }), signerRequest),
  ]);
}
{
  const signer = signerAnswer();
  const { certificate } = signer;
  const stamp = authorityAnswer('qualified');
  const conflicting: { use: string; [member: string]: unknown }[] = [
    signerAnswer({ forSeals: 'qualified' }),
    signerAnswer({ forWebsites: 'qualified' }),
    { ...signer, certificate: { ...certificate, whenIssued: { ...certificate.whenIssued, forSignatures: 'not-qualified' } } },
    { ...signer, certificate: { ...certificate, whenJudged: { ...certificate.whenJudged, forSeals: 'qualified' } } },
    { ...stamp, whenStamped: { at: Q_AT, authority: 'unknown' } },
    { ...stamp, whenJudged: { at: Q_AT, authority: 'not-qualified' } },
  ];
  qualificationCase('a source cannot qualify conflicting kinds or override either time', 'qualification.test.ts:462', [
    ...conflicting.map((answer) => call('qualificationFor', saying(answer), { ...signerRequest, use: answer.use })),
  ]);
}
{
  const plain = { anchors: { $fn: 'trust.anchors', resolves: [] } };
  qualificationCase('combineTrust() answers only when one of its sources can', 'qualification.test.ts:501', [
    call('askQualification', combined(plain, plain), signerRequest),
    call('askQualification', combined(plain, saying(signerAnswer())), signerRequest),
  ]);
}

// validateCertificatePath() (qualification.test.ts:513)
/** A test authority's clock: `new Date()` doesn't read the `Date.now` that `withPki` sets. */
const atJan2026 = () => new Date(JAN_2026);
const pathOf = (certificate: Uint8Array, anchor: Uint8Array, at: string) =>
  call('validateCertificatePath', { certificate: $der(certificate), anchor: $der(anchor), at });
await withPki(async () => {
  const bytes = Uint8Array.of(1, 2, 3);
  const { certificate } = await createTestCertificateAuthority({ now: atJan2026 });
  qualificationCase('a direct match still requires a readable certificate', 'qualification.test.ts:514', [
    pathOf(bytes, bytes.slice(), Q_AT),
    pathOf(certificate, certificate.slice(), Q_AT),
  ]);

  const ca = await createTestCertificateAuthority({ now: atJan2026 });
  const issued = await ca.issueSigner();
  qualificationCase('invalid validation times cannot produce a path', 'qualification.test.ts:525', [
    ...['not-a-date', '2025-02-30T00:00:00Z', ''].flatMap((at) => [
      pathOf(issued.certificate, ca.certificate, at),
      pathOf(issued.certificate, issued.certificate, at),
    ]),
  ]);

  const authority = await createTestCertificateAuthority({ commonName: 'listed', now: atJan2026 });
  const signer = await authority.issueSigner({ commonName: 'Ada' });
  const now = new Date(JAN_2026).toISOString();
  const other = await createTestCertificateAuthority({ commonName: 'other', now: atJan2026 });
  qualificationCase('a path from the listed certificate to the one judged, at a time', 'qualification.test.ts:534', [
    pathOf(signer.certificate, authority.certificate, now),
    pathOf(signer.certificate, other.certificate, now),
    // Before the certificates were issued, no path holds.
    pathOf(signer.certificate, authority.certificate, '2001-01-01T00:00:00Z'),
    pathOf(new Uint8Array([1, 2, 3]), authority.certificate, now),
  ]);

  const DAY = 24 * 3600 * 1000;
  const ago = (days: number) => new Date(Date.now() - days * DAY);
  const keys = await generateSigningKeyPair('RSA-PKCS1-v1_5', 'sha256', true);
  const der = (cert: { toSchema(full: boolean): { toBER(): ArrayBuffer } }) => new Uint8Array(cert.toSchema(true).toBER());
  /** A certificate of the one name and key, as `kind`, valid as given. */
  const listed = (kind: 'authority' | 'signer', notBefore: Date, notAfter: Date) =>
    issueCertificate({
      kind,
      commonName: 'Listed authority',
      country: 'EE',
      publicKey: keys.publicKey,
      privateKey: keys.privateKey,
      notBefore,
      notAfter,
    });
  const original = await listed('authority', ago(2000), ago(-2000));
  const signerKeys = await generateSigningKeyPair('ECDSA', 'sha256', true);
  const judged = der(
    await issueCertificate({
      kind: 'signer',
      commonName: 'Ada',
      publicKey: signerKeys.publicKey,
      issuer: { certificate: original, privateKey: keys.privateKey },
      notBefore: ago(100),
      notAfter: ago(-300),
    }),
  );
  const issuedAt = new Date(ago(100).getTime() + 1000).toISOString();
  const anchorsNow = new Date(JAN_2026).toISOString();
  const renewals = [
    // a renewal valid only since after the signer was issued
    await listed('authority', ago(10), ago(-2000)),
    // one that ran out before
    await listed('authority', ago(2000), ago(200)),
    // one that says it is no authority
    await listed('signer', ago(2000), ago(-2000)),
  ];
  qualificationCase(
    "the anchor counts by its name and key: its own dates and whether it says it is an authority don't",
    'qualification.test.ts:572',
    [
      ...renewals.flatMap((anchor) => [issuedAt, anchorsNow].map((at) => pathOf(judged, der(anchor), at))),
      // The certificate judged is still held to its own dates.
      pathOf(judged, der(original), ago(200).toISOString()),
    ],
  );
});

// "in the verdict" (qualification.test.ts:633)
await withPki(async () => {
  const signer = await createTestSigner({ commonName: 'Ada Lovelace' });
  const signedFile = (more: ResponseSpec[] = [], revisions = 2) =>
    docOf([{ name: 'sig', cms: signedCms, revision: 1, signer: 'Ada Lovelace' }], { revisions, more });
  const signedCms = await sealedBy(signer);
  /** Upstream's `trustSaying`: trust in the signer's own certificate, and a source that says it is qualified. */
  const trustSaying = (answer: unknown = signerAnswer()) => ({
    anchors: { $fn: 'trust.anchors', resolves: [] },
    trustAnchors: {
      $fn: 'trust.trustAnchors',
      resolves: { anchors: [anchorJson({ certificate: signer.certificate, uses: ['signatures'] }, { kind: 'app', name: 'Own signer' })], missing: [] },
    },
    qualification: { $fn: 'trust.qualification', resolves: answer },
  });
  /** A `qualification` that answers a signer's request with `signatures` and an authority's with `timestamps`. */
  const byUse = (signatures: unknown, timestamps: unknown) => ({
    $byUse: {
      signatures: { $fn: 'trust.qualification', resolves: signatures },
      timestamps: { $fn: 'trust.qualification', resolves: timestamps },
    },
  });
  const forbidden = { verdict: 'forbidden', objectNumber: 21, rule: 'form-field', detail: 'a field was added' };

  qualificationCase('a qualified signature, asked about its signer, in the same check as trust', 'qualification.test.ts:702', [
    validating('d', { trust: trustSaying() }),
  ], { d: signedFile() });

  const clock = await createTimestampAuthorityIdentity('the clock');
  const stampedSignature = await sealedBy(signer, (digest) =>
    buildTestToken({ digest, authority: clock.signer, genTime: new Date(JAN_2026 - 3600 * 1000) }),
  );
  qualificationCase('a signature with a timestamp: its signer is asked at the time the timestamp proves', 'qualification.test.ts:722', [
    validating('d', {
      trust: {
        anchors: { $fn: 'trust.anchors', resolves: [] },
        trustAnchors: {
          $fn: 'trust.trustAnchors',
          resolves: {
            anchors: [
              anchorJson({ certificate: signer.certificate, uses: ['signatures'] }, { kind: 'app', name: 'Own' }),
              anchorJson({ certificate: clock.certificate, uses: ['timestamps'] }, { kind: 'app', name: 'Own' }),
            ],
            missing: [],
          },
        },
        qualification: byUse(signerAnswer(), authorityAnswer('qualified')),
      },
    }),
  ], { d: docOf([{ name: 'sig', cms: stampedSignature, revision: 1 }]) });

  {
    const ca = await createTestCertificateAuthority({ country: 'EE', organization: 'Test provider', now: atJan2026 });
    const issued = await ca.issueSigner({ qcStatements: { compliance: true, types: ['signatures'], qscd: true } });
    const ocspFor = async () =>
      ca.revocation.fetch({
        kind: 'ocsp',
        url: 'http://test-authority.example/ocsp',
        body: await buildOcspRequest(certificateFromDer(issued.certificate), certificateFromDer(ca.certificate)),
      });
    const good = await ocspFor();
    ca.revoke(issued, { at: new Date(JAN_2026 - 3600_000), reason: 'key-compromise' });
    const revoked = await ocspFor();
    const trust = {
      anchors: { $fn: 'trust.anchors', resolves: [] },
      trustAnchors: {
        $fn: 'trust.trustAnchors',
        resolves: { anchors: [anchorJson({ certificate: ca.certificate, uses: ['signatures'] }, { kind: 'app', name: 'CA' })], missing: [] },
      },
      qualification: { $fn: 'trust.qualification', resolves: signerAnswer() },
    };
    qualificationCase('a signer issued by a listed authority: qualified only with an answer that it was not withdrawn', 'qualification.test.ts:766', [
      validating('d', { trust }),
      validating('d', { trust, revocation: source(good) }),
      validating('d', { trust, revocation: source(revoked) }),
      // Without anyone to ask, the withdrawal isn't seen, and the signature isn't qualified.
      validating('d', { trust }),
    ], { d: docOf([{ name: 'sig', cms: await sealedBy(issued), revision: 1 }]) });
  }

  {
    const root = await createAuthorityRoot('Timestamp root');
    const issuedAuthority = await createTimestampAuthorityIdentity('Issued authority', root);
    const direct = await createTimestampAuthorityIdentity('Test timestamp authority');
    const tokenBy = (identity: TestIdentity, genTime: number) => (digest: Uint8Array) =>
      buildTestToken({ digest, hash: 'sha256', authority: identity.signer, genTime: new Date(genTime) });
    const trust = {
      anchors: { $fn: 'trust.anchors', resolves: [$der(signer.certificate)] },
      timestampAnchors: { $fn: 'trust.timestampAnchors', resolves: [$der(root.certificate), $der(direct.certificate)] },
      qualification: byUse(signerAnswer(), authorityAnswer('qualified')),
    };
    const SIGNED = JAN_2026 - 2 * 3600 * 1000;
    const STAMPED = JAN_2026 - 3600 * 1000;
    for (const mode of ['signature', 'document', 'chain'] as const) {
      const cms = await sealedBy(
        signer,
        mode === 'signature' ? tokenBy(issuedAuthority, SIGNED) : mode === 'chain' ? tokenBy(direct, SIGNED) : undefined,
      );
      const sealed: Sealed[] =
        mode === 'signature'
          ? [{ name: 'sig', cms, revision: 1 }]
          : [
              { name: 'sig', cms, revision: 1 },
              { name: 'stamp', cms: await tokenBy(issuedAuthority, STAMPED)(SEALED_DIGEST), revision: 2, kind: 'timestamp' },
            ];
      qualificationCase(
        `qualification needs revocation evidence for the ${mode} timestamp that proves the time`,
        'qualification.test.ts:821',
        [
          validating('d', { trust }),
          // When judging the signer now, no timestamp establishes the validation time.
          validating('d', { trust, validationTime: { kind: 'now' } }),
        ],
        {
          d: docOf(sealed, mode === 'signature' ? {} : { revisions: 3, more: [analyzed(0, 'persisted', analysisWith('permitted'))] }),
        },
      );
    }

    qualificationCase('a document timestamp from an authority an issuer certified: qualified only with an answer about it', 'qualification.test.ts:870', [
      validating('d', {
        trust: {
          anchors: { $fn: 'trust.anchors', resolves: [] },
          trustAnchors: {
            $fn: 'trust.trustAnchors',
            resolves: { anchors: [anchorJson({ certificate: root.certificate, uses: ['timestamps'] }, { kind: 'app', name: 'Root' })], missing: [] },
          },
          qualification: { $fn: 'trust.qualification', resolves: authorityAnswer('qualified') },
        },
      }),
    ], { d: docOf([{ name: 'sig', cms: await tokenBy(issuedAuthority, STAMPED)(SEALED_DIGEST), revision: 1, kind: 'timestamp' }]) });
  }

  qualificationCase('no source that answers: null', 'qualification.test.ts:912', [
    validating('d', { trust: olderPort([signer.certificate]) }),
  ], { d: signedFile() });

  qualificationCase('a signer nobody vouches for: the certificate is still judged, the signature undecided', 'qualification.test.ts:921', [
    validating('d', { trust: saying(signerAnswer()) }),
  ], { d: signedFile() });

  qualificationCase('a save that would break a qualified signature: not qualified', 'qualification.test.ts:938', [
    validating('d', { trust: trustSaying(), until: 'working-copy' }),
  ], { d: signedFile([analyzed(0, 'working-copy', analysisWith('forbidden', { basis: 'working-copy', primary: forbidden }))]) });

  qualificationCase("an opened file whose signature doesn't hold: not qualified, though a save would mend it", 'qualification.test.ts:951', [
    validating('d', { trust: trustSaying(), until: 'working-copy' }),
  ], {
    d: signedFile(
      [
        analyzed(0, 'working-copy', analysisWith('permitted', { basis: 'working-copy', later: 2, undone: [21] })),
        analyzed(0, 'persisted', analysisWith('forbidden', { primary: forbidden })),
      ],
      3,
    ),
  });

  qualificationCase('a source that answers with the wrong shape leaves the verdict whole', 'qualification.test.ts:969', [
    validating('d', { trust: { ...olderPort([signer.certificate]), qualification: { $fn: 'trust.qualification', resolves: { use: 'signatures' } } } }),
  ], { d: signedFile() });

  qualificationCase('a source that fails leaves the verdict whole', 'qualification.test.ts:984', [
    validating('d', {
      trust: { ...olderPort([signer.certificate]), qualification: { $fn: 'trust.qualification', rejects: { message: 'the lists are down' } } },
    }),
  ], { d: signedFile() });

  const authority = await createTimestampAuthorityIdentity('Own authority');
  qualificationCase("a document timestamp: no signature's answer, the token's from its authority", 'qualification.test.ts:1001', [
    validating('d', {
      trust: {
        anchors: { $fn: 'trust.anchors', resolves: [] },
        trustAnchors: {
          $fn: 'trust.trustAnchors',
          resolves: {
            anchors: [anchorJson({ certificate: authority.certificate, uses: ['timestamps'] }, { kind: 'app', name: 'Own authority' })],
            missing: [],
          },
        },
        qualification: { $fn: 'trust.qualification', resolves: authorityAnswer('qualified') },
      },
    }),
  ], {
    d: docOf([
      {
        name: 'sig',
        cms: await buildTestToken({ digest: SEALED_DIGEST, authority: authority.signer, genTime: new Date(JAN_2026 - 3600 * 1000) }),
        revision: 1,
        kind: 'timestamp',
      },
    ]),
  });
});

// ── the verdict of a whole document (document-verdict.test.ts) ───────────────
// Last, so the certificates it issues move no serial number of an earlier case.

type Summary = SignatureVerdict['summary'];
/**
 * Upstream's `verdict()`: a verdict by what a save would write (`summary`) and what the loaded
 * file says (`persisted`), with the derived answers as `validateSignatures` fills them. `index`
 * is upstream's running count, so no two verdicts of a case are equal.
 */
const handVerdict = (
  index: number,
  summary: Summary,
  persisted: Summary = summary,
  place: { revisionIndex?: number | null; laterRevisions?: number; certification?: boolean } = {},
) => ({
  signature: {
    index,
    fieldName: `sig${index}`,
    revisionIndex: place.revisionIndex === undefined ? index : place.revisionIndex,
    catalogCertification: place.certification ?? false,
  },
  summary,
  persistedSummary: persisted,
  invalidationPredicted: summary === 'invalid' && persisted !== 'invalid',
  shownSummary: shownSummaryOf(summary, persisted),
  modifications: {
    verdict: place.laterRevisions ? 'permitted' : 'unchanged',
    basis: 'persisted',
    ...(place.laterRevisions ? { laterRevisions: place.laterRevisions } : {}),
  },
});
/** Every pair of answers one signature can have (upstream's `REACHABLE`). */
const REACHABLE: [Summary, Summary][] = [];
for (const holding of ['valid', 'valid-untrusted'] as const) {
  for (const summary of ['invalid', 'indeterminate', holding] as const) {
    for (const persisted of ['invalid', 'indeterminate', holding] as const) {
      if (!REACHABLE.some(([s, p]) => s === summary && p === persisted)) REACHABLE.push([summary, persisted]);
    }
  }
}
const judgedWhole = (verdicts: unknown[]) => call('documentVerdict', verdicts);

documentCase('document-verdict', 'it never reads better than the file, and the line warns where it reads better than a save', 'document-verdict.test.ts:122', [
  ...REACHABLE.map(([s, p]) => call('shownSummaryOf', s, p)),
]);
documentCase('document-verdict', 'a document with nothing signed has none', 'document-verdict.test.ts:134', [judgedWhole([])]);
REACHABLE.forEach(([s, p], index) =>
  documentCase('document-verdict', `one signature, ${s} once saved and ${p} in the file: its own answers`, 'document-verdict.test.ts:138', [
    judgedWhole([handVerdict(index, s, p)]),
  ]),
);
{
  const second = handVerdict(0, 'indeterminate', 'indeterminate', { revisionIndex: 2 });
  const first = handVerdict(1, 'indeterminate', 'indeterminate', { revisionIndex: 1 });
  const fine = handVerdict(2, 'valid', 'valid', { revisionIndex: 0 });
  documentCase('document-verdict', 'the worst decides, and among equals the one signed first is named', 'document-verdict.test.ts:182', [
    judgedWhole([fine, second, first]),
    // The list's order doesn't decide; the signing order does.
    judgedWhole([first, second, fine]),
  ]);
}
{
  const untrusted = handVerdict(0, 'valid-untrusted', 'valid-untrusted', { revisionIndex: 0 });
  const breaking = handVerdict(1, 'invalid', 'valid', { revisionIndex: 1 });
  const unknown = handVerdict(2, 'indeterminate', 'indeterminate', { revisionIndex: 2 });
  documentCase('document-verdict', 'one a save would invalidate reads worse than any that holds', 'document-verdict.test.ts:195', [
    judgedWhole([untrusted, breaking]),
    // Indeterminate is worse still.
    judgedWhole([untrusted, breaking, unknown]),
  ]);
}
{
  const loose = handVerdict(0, 'indeterminate', 'indeterminate', { revisionIndex: null });
  const sealed = handVerdict(1, 'indeterminate', 'indeterminate', { revisionIndex: 3 });
  const other = handVerdict(2, 'indeterminate', 'indeterminate', { revisionIndex: null });
  documentCase('document-verdict', 'one that seals no whole revision is never signed first or last before one that does', 'document-verdict.test.ts:211', [
    judgedWhole([loose, sealed]),
    // With no place for any, the list's order decides.
    judgedWhole([loose, other]),
  ]);
}
{
  const early = handVerdict(0, 'valid', 'valid', { revisionIndex: 0, laterRevisions: 2 });
  const late = handVerdict(1, 'valid', 'valid', { revisionIndex: 1 });
  const followed = handVerdict(2, 'valid', 'valid', { revisionIndex: 1, laterRevisions: 1 });
  documentCase('document-verdict', 'coverage: the one signed last, and whether anything follows it', 'document-verdict.test.ts:225', [
    judgedWhole([late, early]),
    judgedWhole([early, followed]),
  ]);
}
{
  const certification = handVerdict(0, 'valid', 'valid', { revisionIndex: 0, certification: true });
  const approval = handVerdict(1, 'valid', 'valid', { revisionIndex: 1 });
  documentCase('document-verdict', 'the certification, when there is one', 'document-verdict.test.ts:242', [
    judgedWhole([certification, approval]),
    judgedWhole([approval]),
  ]);
}

// document-verdict.test.ts:254 "the verdict of a signed document", over a scripted engine: the
// analyses are what upstream's real engine answers for a comment and a new field.
await withPki(async () => {
  const signer = await createTestSigner({ commonName: 'Document verdict' });
  const stamper = await createTimestampAuthorityIdentity('Document stamper');
  const trust = olderPort([signer.certificate], [stamper.certificate]);
  const judging = (doc: string, options: Record<string, unknown>) => call('documentVerdictOf', doc, options);
  const workingCopy = { trust, until: 'working-copy' };
  const cms = await sealedBy(signer);

  documentCase('document-verdict', 'nothing signed: no verdict', 'document-verdict.test.ts:321', [judging('d', { trust })], {
    d: docOf([], { revisions: 1 }),
  });

  const newField = { verdict: 'forbidden', objectNumber: 21, rule: 'form-field', detail: 'a field was added' };
  documentCase('document-verdict', 'an approval signature, then changes it allows and changes it forbids', 'document-verdict.test.ts:327', [
    validating('d', { trust }),
    judging('d', { trust }),
    // A comment follows the signature, and the signature allows it.
    judging('d', workingCopy),
    // The loaded file alone: nothing follows it.
    judging('d', { trust }),
    // A new field: valid in the file, invalid once saved.
    judging('d', workingCopy),
  ], {
    d: docOf([{ name: 'sig', cms, revision: 1 }], {
      more: [
        analyzed(0, 'working-copy', analysisWith('permitted', { basis: 'working-copy' }), 1),
        analyzed(0, 'working-copy', analysisWith('forbidden', { basis: 'working-copy', primary: newField })),
      ],
    }),
  });

  const comment = { verdict: 'forbidden', objectNumber: 22, rule: 'annotation', detail: 'an annotation was added' };
  documentCase('document-verdict', 'a certification and a document timestamp', 'document-verdict.test.ts:371', [
    validating('d', { trust }),
    judging('d', { trust }),
    // A comment the certification forbids: the certification decides, and a save would
    // invalidate the document.
    judging('d', workingCopy),
  ], {
    d: docOf(
      [
        { name: 'sig', cms, revision: 1, docMdp: 2, catalogCertification: true },
        {
          name: 'document stamp',
          cms: await buildTestToken({ digest: SEALED_DIGEST, authority: stamper.signer, genTime: new Date(JAN_2026) }),
          revision: 2,
          kind: 'timestamp',
        },
      ],
      {
        revisions: 3,
        more: [
          analyzed(0, 'persisted', analysisWith('permitted', { restrictions: [docMdpOf(0, 1, true)] })),
          analyzed(0, 'working-copy', analysisWith('forbidden', { basis: 'working-copy', later: 2, primary: comment, restrictions: [docMdpOf(0, 1, true)] })),
          analyzed(1, 'working-copy', analysisWith('permitted', { basis: 'working-copy', restrictions: [docMdpOf(0, 1, false)] })),
        ],
      },
    ),
  });
});

// document-verdict.test.ts:99: every pair of `summary` and `persistedSummary`, after the cases
// above so their serial numbers stay put.
(
  [
    ['valid', 'valid', 'valid'],
    ['valid', 'valid-untrusted', 'valid-untrusted'],
    ['valid', 'indeterminate', 'indeterminate'],
    ['valid', 'invalid', 'invalid'],
    ['valid-untrusted', 'valid', 'valid-untrusted'],
    ['valid-untrusted', 'valid-untrusted', 'valid-untrusted'],
    ['valid-untrusted', 'indeterminate', 'indeterminate'],
    ['valid-untrusted', 'invalid', 'invalid'],
    ['indeterminate', 'valid', 'indeterminate'],
    ['indeterminate', 'valid-untrusted', 'indeterminate'],
    ['indeterminate', 'indeterminate', 'indeterminate'],
    ['indeterminate', 'invalid', 'invalid'],
    // A save would invalidate one that holds in the file: the file's answer, with the warning.
    ['invalid', 'valid', 'valid'],
    ['invalid', 'valid-untrusted', 'valid-untrusted'],
    // One that is indeterminate in the file and that a save would invalidate reads invalid.
    ['invalid', 'indeterminate', 'invalid'],
    ['invalid', 'invalid', 'invalid'],
  ] as [Summary, Summary, Summary][]
).forEach(([s, p, shown]) =>
  documentCase('document-verdict', `${s} once saved, ${p} in the file: ${shown}`, 'document-verdict.test.ts:99', [
    call('shownSummaryOf', s, p),
  ]),
);

export const suites: Suite[] = [
  {
    kind: 'function',
    file: 'core/signature-parse.json',
    describes: 'packages/core/signature: parseDetachedCms over built, altered and third-party CMS; profileFor; certificateCommonName.',
    functions: parseFns,
    cases: parseCases,
  },
  {
    kind: 'scenario',
    file: 'core/signature-verify.json',
    describes: 'packages/core/signature: verifyCmsSignature, buildDetachedCms and the completion gate.',
    cases: [...verifyCases, ...buildCases, ...gateCases],
  },
  {
    kind: 'scenario',
    file: 'core/signature-trust.json',
    describes: "packages/core/signature: validateChain over pkijs's chain engine.",
    cases: trustCases,
  },
  {
    kind: 'scenario',
    file: 'core/signature-anchors.json',
    describes:
      "packages/core/signature: trust judged per anchor, use and limit: trustedCertificates, combineTrust, sources that can't answer, candidates and restrictions, and a signer's purpose.",
    cases: anchorCases,
  },
  {
    kind: 'scenario',
    file: 'core/signature-qualification.json',
    describes:
      "packages/core/signature: qualified status: the signature's and the timestamp's conclusions, several sources, a source that fails, validateCertificatePath(), and qualification in the verdict.",
    cases: qualificationCases,
  },
  {
    kind: 'scenario',
    file: 'core/signature-paths.json',
    describes: 'packages/core/signature: what a file can make a path search cost, and how issuers are named.',
    cases: pathCases,
  },
  {
    kind: 'scenario',
    file: 'core/signature-document.json',
    describes:
      "packages/core/signature: sign() and validateSignatures() over a document handle's signatures service, and documentVerdict().",
    cases: [...signCases, ...roomCases, ...validateCases, ...documentCases],
  },
  {
    kind: 'scenario',
    file: 'core/signature-signers.json',
    describes: 'packages/core/signature: the signer ports and WebCrypto adapters, against a scripted WebCrypto.',
    cases: signerCases,
  },
  {
    kind: 'scenario',
    file: 'core/signature-timestamp.json',
    describes:
      'packages/core/signature: httpTimestampAuthority and httpRevocationSource over a scripted transport (the D-1 request and reply, the D-2 route request), verifyTimestampToken, ecdsaRawFromDer.',
    cases: longTermCases,
  },
  {
    kind: 'scenario',
    file: 'core/signature-revocation.json',
    describes:
      'packages/core/signature: revocation answers from a test certificate authority, long-term validation, and addValidationInfo.',
    cases: revocationCases,
  },
  {
    kind: 'scenario',
    file: 'core/signature-long-term.json',
    describes:
      'packages/core/signature: trusted signature and document timestamps, long-term validation, attachSignatureTimestamp, completeSignature, the gate on tokens, and checkRevocationAnswer branch by branch.',
    cases: [...longTermCases2, ...heldCases],
  },
];
