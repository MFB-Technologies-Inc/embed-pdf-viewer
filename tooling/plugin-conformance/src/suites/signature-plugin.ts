/**
 * `packages/plugin/signature`: the act of signing, document-scoped. Reads
 * over the engine's signature snapshot, one-shot and two-phase signing,
 * visual fills, validation of the working copy with its invalidation edge,
 * the live document events, the sign-here target, the destination rule, and
 * the armed mark dropped on a field. Replayed by
 * `crates/plugins/signature/tests/conformance.rs`.
 *
 * Harness shims, each mirrored by `crates/plugins/signature/src/harness.rs`:
 *
 *   - `console.error`. While a signature factory is current, a call whose
 *     message starts `[signature]` logs as the callback `console.error`
 *     (the Rust port takes it as `SignatureHost::console_error`).
 *   - Ports from the vector. `config.signer` is `{kind: 'cms', answer}` or
 *     `{kind: 'raw', certificateChain, algorithm, hash, answer}`, whose
 *     `sign` logs as `signer.sign` and answers with `answer` (an
 *     `AnswerSpec` whose `resolves` may carry `$bytes`); `thunk: true` wraps
 *     it in a function that logs `signer.resolve` and resolves it.
 *     `config.trust` is `{anchors}`, an `AnswerSpec` logged as
 *     `trust.anchors`, and `trustAnchors` when it has one, an `AnswerSpec`
 *     logged as `trust.trustAnchors` with each request's `check` as an
 *     ordinal, 0 for the first check the case makes, since the object itself
 *     can't be compared across runners. `config.timestampAuthority` is
 *     `{answer}`, a CMS key whose `sign` logs as `authority.sign`;
 *     `config.revocation` is `{answer}`, a source whose `fetch` logs as
 *     `revocation.fetch`.
 *     `config.timestampTrust` is `{anchors}` as `trust` is, logged as
 *     `timestampTrust.anchors`; `config.validationRevocation` is
 *     `{answer}`, logged as `validationRevocation.fetch`.
 *     A per-call signer or timestamp authority rides the call's arguments
 *     as a scripted `$fn`, which the runner decodes itself.
 *   - `config.shape: 'controller'` builds the shipping controller and runs its connect.
 *
 * WebCrypto answers from libuv's pool (`suites/signature-core.ts`), so only
 * cases whose call reaches the completion gate or a CMS build set
 * `awaitCalls`, and every validation the plugin starts on its own judges a
 * snapshot whose revision chain is broken, which never reads a CMS.
 */
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

import {
  formWidget as currentFormWidget,
  type FormField,
  type Signature,
  type SignatureCompleteResult,
} from '@embedpdf/engine-core/runtime';

import { definePlugin, type AnyPlugin } from '@embedpdf/core';

import { signaturePlugin } from '../../../../packages/plugin/signature/src/signature.plugin';
import {
  SIGNATURE_DEFAULTS,
  SignatureToken,
} from '../../../../packages/plugin/signature/src/contract';
import type {
  SignatureConfig,
  SignatureCapability,
} from '../../../../packages/plugin/signature/src/contract';
import { createSignatureController } from '../../../../packages/plugin/signature/src/controller';
import * as model from '../../../../packages/plugin/signature/src/model';
import {
  initialSignatureModel as initialSignatureState,
  sameFieldRef,
} from '../../../../packages/plugin/signature/src/model';
import type { SignatureModel as SignatureState } from '../../../../packages/plugin/signature/src/model';
import { markRoleOf } from '../../../../packages/plugin/signature/src/contract';
import { FormToken } from '../../../../packages/plugin/form/src/contract';
import { AnnotationToken } from '../../../../packages/plugin/annotation/src/contract';
import { InteractionToken } from '../../../../packages/plugin/interaction/src/host-contract';
import { StampToken } from '../../../../packages/plugin/stamp/src/contract';

import { stageStep } from './stage-plugin';
import {
  apply,
  fieldAnswer,
  deleteAnswer,
  mutationMeta,
  valuesAnswer,
  LOCAL,
} from './form-live-fixtures';
import { signature as currentSignatureField } from './form-current-fixtures';
import {
  materialize,
  confirmation,
  created as currentCreated,
  updated as currentUpdated,
  deleted as currentDeleted,
  square as currentSquare,
} from './annotation-live-fixtures';
import { canonical } from '../canonical';
import { makeError, type FakeDocumentSpec, type ResponseSpec } from '../fake-engine';
import {
  onCaseEnd,
  registerPlugin,
  type PluginEnv,
  type ScenarioCase,
  type Step,
} from '../scenario';
import type { FunctionCase, Suite } from '../vectors';

const sameRef = sameFieldRef;
import type { AnswerSpec } from './acrojs';
import { hydrate, PAGES, widget, pr, write } from './annotation-live-fixtures';
import {
  list,
  snapshot as formSnapshot,
  ref,
  fqn,
  signature as sigField,
  text,
  pushbutton,
} from './form-current-fixtures';
import { sample } from './annotation-live-inputs';
import './interaction';
import { assetDoc, assetPage, opens, PDF, png, STAMP } from './stamp-current-fixtures';
import { SEED, seedDoc, appendDoc } from './stamp-mutation-fixtures';
import { LONG_TERM } from './signature-core';

/** Why these cases record no state; see `ScenarioCase` in `../scenario`. */
const UNSNAPSHOTTED = {
  snapshot: 'none',
  reason:
    'Pins authority twins, revision reads, placement by mode and the armed-mark handler, through call outcomes, settlements and engine calls. Its dispatched actions are compared; the state they build is not.',
} as const;

// ── fixtures ──────────────────────────────────────────────────────────────────

interface Fixtures {
  certs: Record<string, string>;
  cms: Record<string, string>;
}
const fixtures = JSON.parse(
  readFileSync(
    join(dirname(fileURLToPath(import.meta.url)), '../../fixtures/signature/fixtures.json'),
    'utf8',
  ),
) as Fixtures;
const $b = (b64: string) => ({ $bytes: b64 });
const cmsArg = (name: string) => $b(fixtures.cms[name]);
const certArg = (name: string) => $b(fixtures.certs[name]);
const digestBytes = (n: number, seed: number) =>
  new Uint8Array(n).map((_, i) => (i * 7 + seed) & 0xff);
const GOOD_DIGEST = $b(Buffer.from(digestBytes(32, 3)).toString('base64'));

// ── the harness factory ───────────────────────────────────────────────────────

let signatureLog: PluginEnv['log'] | null = null;
onCaseEnd(() => {
  signatureLog = null;
});
const previousError = console.error;
console.error = (...args: unknown[]) => {
  if (signatureLog && typeof args[0] === 'string' && args[0].startsWith('[signature]')) {
    signatureLog('console.error', args);
    return;
  }
  previousError(...args);
};

/** `{$bytes}` anywhere in a scripted answer, as bytes. */
const decodeBytes = (value: unknown): unknown => {
  if (Array.isArray(value)) return value.map(decodeBytes);
  if (value && typeof value === 'object') {
    if ('$bytes' in value)
      return new Uint8Array(Buffer.from((value as { $bytes: string }).$bytes, 'base64'));
    return Object.fromEntries(Object.entries(value).map(([k, v]) => [k, decodeBytes(v)]));
  }
  return value;
};

function answering(
  name: string,
  spec: AnswerSpec,
  env: PluginEnv,
): (...args: unknown[]) => Promise<unknown> {
  return async (...args: unknown[]) => {
    env.log(name, args);
    if (spec.rejects) throw makeError(spec.rejects);
    return decodeBytes(spec.resolves);
  };
}

interface SignerSpec {
  readonly kind: 'cms' | 'raw';
  readonly answer: AnswerSpec;
  readonly certificateChain?: readonly { $bytes: string }[];
  readonly algorithm?: string;
  readonly hash?: string;
  readonly thunk?: boolean;
  /** A CMS key's `maxCmsBytes` (#1208). */
  readonly maxCmsBytes?: number;
}

interface SignatureSpec {
  readonly mode?: SignatureConfig['mode'];
  readonly allowCertify?: boolean;
  readonly signer?: SignerSpec;
  readonly trust?: { readonly anchors: AnswerSpec; readonly trustAnchors?: AnswerSpec };
  readonly timestampAuthority?: { readonly answer: AnswerSpec; readonly maxCmsBytes?: number };
  readonly revocation?: { readonly answer: AnswerSpec };
  readonly timestampTrust?: { readonly anchors: AnswerSpec };
  readonly validationRevocation?: { readonly answer: AnswerSpec };
  readonly documentTimestamp?: boolean;
  readonly shape?: 'controller';
}

function signerOf(spec: SignerSpec, env: PluginEnv): NonNullable<SignatureConfig['signingKey']> {
  const sign = answering('signer.sign', spec.answer, env);
  const port =
    spec.kind === 'cms'
      ? {
          kind: 'cms' as const,
          sign: sign as never,
          ...(spec.maxCmsBytes !== undefined ? { maxCmsBytes: spec.maxCmsBytes } : {}),
        }
      : {
          kind: 'raw' as const,
          certificateChain: (spec.certificateChain ?? []).map((c) => decodeBytes(c) as Uint8Array),
          algorithm: spec.algorithm as never,
          hash: spec.hash as never,
          sign: sign as never,
        };
  if (!spec.thunk) return port;
  return async () => {
    env.log('signer.resolve', []);
    return port;
  };
}

/** `config.trust`: `anchors`, and `trustAnchors` told each request with its `check` as an
 *  ordinal. */
function trustOf(spec: NonNullable<SignatureSpec['trust']>, env: PluginEnv) {
  const anchors = answering('trust.anchors', spec.anchors, env) as never;
  if (!spec.trustAnchors) return { anchors };
  const asked = answering('trust.trustAnchors', spec.trustAnchors, env);
  const checks = new Map<object, number>();
  const ordinal = (check: object) => {
    if (!checks.has(check)) checks.set(check, checks.size);
    return checks.get(check)!;
  };
  return {
    anchors,
    trustAnchors: ((request: { check: object }) =>
      asked({ ...request, check: ordinal(request.check) })) as never,
  };
}

function configOf(spec: SignatureSpec, env: PluginEnv): SignatureConfig {
  return {
    ...(spec.mode !== undefined ? { mode: spec.mode } : {}),
    ...(spec.allowCertify !== undefined ? { allowCertify: spec.allowCertify } : {}),
    ...(spec.signer ? { signingKey: signerOf(spec.signer, env) } : {}),
    ...(spec.trust ? { trust: trustOf(spec.trust, env) } : {}),
    ...(spec.timestampAuthority
      ? {
          timestampAuthority: {
            kind: 'cms' as const,
            sign: answering('authority.sign', spec.timestampAuthority.answer, env) as never,
            ...(spec.timestampAuthority.maxCmsBytes !== undefined
              ? { maxCmsBytes: spec.timestampAuthority.maxCmsBytes }
              : {}),
          },
        }
      : {}),
    ...(spec.revocation
      ? {
          revocation: {
            fetch: answering('revocation.fetch', spec.revocation.answer, env) as never,
          },
        }
      : {}),
    ...(spec.timestampTrust
      ? {
          timestampTrust: {
            anchors: answering('timestampTrust.anchors', spec.timestampTrust.anchors, env) as never,
          },
        }
      : {}),
    ...(spec.validationRevocation
      ? {
          validationRevocation: {
            fetch: answering(
              'validationRevocation.fetch',
              spec.validationRevocation.answer,
              env,
            ) as never,
          },
        }
      : {}),
    ...(spec.documentTimestamp !== undefined ? { documentTimestamp: spec.documentTimestamp } : {}),
  };
}

registerPlugin('signature', {
  factory: (config, env) => {
    signatureLog = env.log;
    const spec = (config ?? {}) as SignatureSpec;
    if (config === undefined) return signaturePlugin() as AnyPlugin;
    if (spec.shape === undefined) return signaturePlugin(configOf(spec, env)) as AnyPlugin;
    // `signature.plugin.ts`'s definition over the unit-test shapes.
    // A definition's initial state is `state` since 4fc1a32af, and transitions
    // replace `reduce`; settings come from the definition, as in the plugin.
    return definePlugin({
      id: 'signature',
      token: SignatureToken,
      scope: 'document',
      requires: [FormToken],
      optional: [InteractionToken, StampToken, AnnotationToken],
      state: initialSignatureState,
      settings: {
        defaults: SIGNATURE_DEFAULTS,
        whole: [
          'signingKey',
          'timestampAuthority',
          'revocation',
          'validationRevocation',
          'trust',
          'timestampTrust',
        ],
      },
      create: (ctx) => createSignatureController(ctx as never),
    }) as unknown as AnyPlugin;
  },
  tokens: [SignatureToken],
});

registerPlugin('signature-annotation', {
  factory: (_, env) =>
    definePlugin({
      id: 'signature-annotation',
      token: env.token('signature-annotation'),
      scope: 'document',
      requires: [AnnotationToken],
      create: (ctx) => ({
        api: {
          arm: (
            ...args: Parameters<
              import('../../../../packages/plugin/annotation/src/contract').AnnotationCapability['stamps']['arm']
            >
          ) => ctx.get(AnnotationToken).stamps.arm(...args),
          isArmed: () => ctx.get(AnnotationToken).stamps.isArmed(),
        },
      }),
    }),
});

// ── documents ─────────────────────────────────────────────────────────────────

type Dto = Record<string, unknown>;

/** A signature DTO: field `n`, widget `100 + n` on page 1. */
const dto = (index: number, n: number, name: string, over: Partial<Signature> = {}): Signature => ({
  index,
  field: ref(n),
  fieldName: name,
  widget: currentFormWidget(100 + n, { kind: 'objectNumber', objectNumber: 1 }),
  signed: false,
  kind: 'signature',
  filter: null,
  subFilter: null,
  byteRange: null,
  contentsSizeBytes: 0,
  coverage: null,
  revisionIndex: null,
  signer: { name: null, location: null, reason: null, contactInfo: null, signedAt: null },
  docMdp: null,
  catalogCertification: false,
  fieldMdp: null,
  lock: null,
  seedValue: null,
  ...over,
});
const signedDto = (
  index: number,
  n: number,
  name: string,
  over: Partial<Signature> = {},
): Signature =>
  dto(index, n, name, {
    signed: true,
    filter: 'Adobe.PPKLite',
    subFilter: 'ETSI.CAdES.detached',
    byteRange: [0, 100, 8292, 50],
    contentsSizeBytes: 8192,
    coverage: 'whole-revision',
    revisionIndex: 0,
    signer: {
      name: 'Conformance Signer',
      location: null,
      reason: null,
      contactInfo: null,
      signedAt: null,
    },
    ...over,
  });

/** Sig1 signed, Sig2 empty. The chain is broken, so a validation never
 *  reads a CMS (see the header). */
const SIG1 = signedDto(0, 1, 'Sig1');
const SIG2 = dto(1, 2, 'Sig2');
const snap = (signatures: readonly unknown[], over: Dto = {}) => ({
  chainValid: false,
  revisions: [{ index: 0 }],
  signatures,
  protection: {
    enforced: null,
    judged: null,
    certification: null,
    fieldLocks: [],
    policyVersion: 1,
  },
  ...over,
});
const listed = (
  signatures: readonly unknown[],
  over: Dto = {},
  extra: Partial<ResponseSpec> = {},
): ResponseSpec => ({
  path: 'signatures.list',
  value: snap(signatures, over),
  ...extra,
});

const analysis = (
  verdict: string,
  basis = 'working-copy',
  primary: unknown = null,
): ResponseSpec => ({
  path: 'signatures.analyze',
  value: {
    current: { verdict, primary },
    basis: { source: basis },
    later: { revisionCount: 0, undoneObjectNumbers: [] },
  },
});
const PERMITTED = analysis('permitted');

/** Form fields: Sig1 (101), Sig2 (102), a text field (103), and Sig4 (104)
 *  whose value is set although it is not signed. */
const FIELDS = [
  sigField(1, 'Sig1'),
  sigField(2, 'Sig2'),
  text(3, 'Name'),
  sigField(4, 'Sig4', { valueEntry: { kind: 'scalar', value: 'x' } }),
];
/**
 * What `doc.apply` answers for a fill or a clear of a signature field (Sig2 unless another is
 * named), as the `n`th write: since #1187 a mark drawn in (or taken out) is one change, the op
 * `forms.setSignatureAppearance`, not a direct engine call.
 */
const markAnswerValue = (field = FIELDS[1]!, n = 1) => ({
  items: [
    {
      type: 'forms.setSignatureAppearance' as const,
      field,
      widgets: [],
      meta: mutationMeta(n, [field]),
    },
  ],
  meta: mutationMeta(n, [field]),
});
const markAnswerEvents = (field = FIELDS[1]!, n = 1) => [
  {
    type: 'forms.updated' as const,
    field,
    widgets: [],
    meta: mutationMeta(n, [field]),
    origin: {
      ...LOCAL,
      transaction: { id: mutationMeta(n, [field]).opId, index: 0, count: 1 },
    },
  },
];
/** One `doc.apply` answer for one fill or clear of `field`, the `n`th write (CU-C6a). */
const markApply = (field = FIELDS[1]!, n = 1): ResponseSpec => ({
  path: 'apply',
  times: 1,
  value: markAnswerValue(field, n),
  events: markAnswerEvents(field, n),
});
const WIDGETS = FIELDS.map((field, index) =>
  widget(101 + index, field.kind, {
    field: field.ref,
    rect: { x: 100, y: 168 + index * 100, width: 160, height: 24 },
  }),
);

interface DocOptions {
  readonly signatures?: readonly unknown[];
  readonly services?: string[];
  readonly lacks?: string[];
  readonly allows?: string[] | '*';
  /** Tried before the defaults. */
  readonly responses?: ResponseSpec[];
  readonly fields?: FormField[];
}

const docOf = (o: DocOptions = {}): FakeDocumentSpec => ({
  pages: PAGES,
  objectNumbers: Array.from({ length: 20 }, (_, i) => 60 + i),
  services: o.services ?? ['signatures'],
  ...(o.lacks ? { lacks: o.lacks } : {}),
  security: { allows: o.allows ?? '*' },
  responses: [
    ...(o.responses ?? []),
    hydrate(WIDGETS),
    list(formSnapshot(o.fields ?? FIELDS, WIDGETS)),
    { path: 'page.annotations.list', pon: 1, value: { annotations: WIDGETS } },
    listed(o.signatures ?? [SIG1, SIG2]),
    PERMITTED,
    { path: 'apply', value: markAnswerValue(), events: markAnswerEvents() },
    { path: 'signatures.cancel' },
    // No validation data: validation reads the security store first (67ed292a6).
    {
      path: 'signatures.getValidationInfo',
      value: { certificates: [], ocspResponses: [], crls: [] },
    },
  ],
});

/** The one revision the long-term signature seals, whole, with every member a `PdfRevision` has. */
const LT_REVISIONS = { revisions: [{ index: 0, end: 8342, xrefOffset: 8300, signatureIndex: 0 }] };
/** The long-term signature of `signature-core.ts`, listed as Sig1 (by name) or Sig2 (by ref). */
const LT_SIG1 = LONG_TERM.signature;
const LT_SIG2 = { ...LONG_TERM.signature, field: ref(2), fieldName: 'Sig2' };
/**
 * A document whose one signature is the timestamped CAdES signature of `signature-core.ts`, on
 * an intact chain, whose file already holds the answer and the certificates it needs (as
 * `lt-collect-stored`), so the engine stores nothing new. Prepares as the signing cases do.
 */
const LONG_TERM_DOC = (signature: unknown, more: ResponseSpec[] = []): FakeDocumentSpec =>
  docOf({
    signatures: [signature],
    responses: [
      ...more,
      // Only the two reads `addValidationInfo` makes of each call see the chain intact: the
      // load, its validation, and the validation each call starts after it see it broken, so
      // none of them reads a CMS (see the header).
      listed([signature], LT_REVISIONS, { times: 2 }),
      listed([signature], { ...LT_REVISIONS, chainValid: true }, { times: 2 }),
      listed([signature], LT_REVISIONS, { times: 1 }),
      listed([signature], { ...LT_REVISIONS, chainValid: true }, { times: 2 }),
      listed([signature], LT_REVISIONS),
      {
        path: 'signatures.getValidationInfo',
        value: {
          certificates: [LONG_TERM.good, LONG_TERM.root, LONG_TERM.tsa].map($b),
          ocspResponses: [$b(LONG_TERM.ocspGood)],
          crls: [],
        },
      },
      { path: 'signatures.getContents', value: $b(LONG_TERM.cmsStamped) },
      { path: 'signatures.getDigest', value: $b(LONG_TERM.digest) },
      {
        path: 'signatures.addValidationInfo',
        value: { added: { certificates: 0, ocspResponses: 0, crls: 0 } },
      },
      { path: 'signatures.prepare', value: prepared() },
    ],
  });

// ── steps ─────────────────────────────────────────────────────────────────────

const ORIGIN = {
  kind: 'local',
  sessionId: 's1',
  subject: null,
  at: '1970-01-01T00:00:00.000Z',
  serverSequence: null,
} as const;
const start: Step = { op: 'call', target: 'kernel', method: 'start' };
const open = (id = 'a'): Step => ({
  op: 'call',
  target: 'documents',
  method: 'open',
  args: [{ kind: 'bytes', id, bytes: { $bytes: '' } }],
});
const close = (id = 'a'): Step => ({
  op: 'call',
  target: 'documents',
  method: 'close',
  args: [id],
});
const boot = [start, open()];
/** Boot with the clock at 2026-01-15, the long-term authority's day, as `signature-core.ts` runs. */
const LONG_TERM_BOOT: Step[] = [start, { op: 'advance', ms: Date.UTC(2026, 0, 15) }, open()];
const sig = (method: keyof SignatureCapability, ...args: unknown[]): Step => ({
  op: 'call',
  target: { token: 'signature', doc: 'a' },
  method,
  args,
});
const st = (method: string, ...args: unknown[]): Step => ({
  op: 'call',
  target: { token: 'stamp' },
  method,
  args: canonical(args) as unknown[],
});
const ix = (method: string, ...args: unknown[]): Step => ({
  op: 'call',
  target: { token: 'interaction', doc: 'a' },
  method,
  args,
});
const anno = (method: 'arm' | 'isArmed', ...args: unknown[]): Step => ({
  op: 'call',
  target: { token: 'signature-annotation', doc: 'a' },
  method,
  args,
});
const emit = (event: Dto): Step => {
  const field = currentSignatureField(2, 'Sig2');
  let value: unknown = event;
  switch (event.type) {
    case 'forms.created':
      value = fieldAnswer('forms.create', 900, field).events[0];
      break;
    case 'forms.updated':
    case 'forms.valueSet':
      value = { ...fieldAnswer('forms.update', 900, field).events[0], type: event.type };
      break;
    case 'forms.widgetAdded':
      value = fieldAnswer('forms.addWidget', 900, field).events[0];
      break;
    case 'forms.widgetRemoved':
      value = fieldAnswer('forms.removeWidget', 900, field).events[0];
      break;
    case 'forms.deleted':
      value = deleteAnswer(900, field).events[0];
      break;
    case 'forms.repaired':
      value = {
        type: event.type,
        acroformCreated: false,
        fieldsLinked: 0,
        widgetsLinked: 0,
        fieldsUnrepairable: 0,
        appearancesBaked: 0,
        needsAppearancesCleared: false,
        meta: { affectedPages: [], cacheDelta: null, opId: 'repair', undoable: false },
        origin: ORIGIN,
      };
      break;
    case 'annotations.created':
      value = confirmation(900, [{ item: currentCreated(currentSquare(900)) }]).events[0];
      break;
    case 'annotations.updated':
      value = confirmation(900, [{ item: currentUpdated(currentSquare(900)) }]).events[0];
      break;
    case 'annotations.deleted':
      value = confirmation(900, [
        { item: currentDeleted(currentSquare(900).ref), changed: [currentSquare(900).ref] },
      ]).events[0];
      break;
    case 'annotations.reordered':
      value = {
        type: event.type,
        page: currentSquare(900).page,
        order: [currentSquare(900).ref],
        meta: {
          affectedPages: [currentSquare(900).page],
          cacheDelta: null,
          opId: 'reorder',
          undoable: true,
          changedRefs: [currentSquare(900).ref],
        },
        origin: ORIGIN,
      };
      break;
    case 'signatures.prepared':
      value = { ...prepared(), ...event, origin: ORIGIN };
      break;
    case 'signatures.cancelled':
      value = { ...event, origin: ORIGIN };
      break;
    case 'document.versioned':
      value = { ...event, version: { sha256: 'new', sizeBytes: 10 }, origin: ORIGIN };
      break;
  }
  return { op: 'emit', doc: 'a', event: value };
};
const advance = (ms: number): Step => ({ op: 'advance', ms });
const settle = (label: string, value?: unknown): Step =>
  value === undefined ? { op: 'settle', label } : { op: 'settle', label, value };
const drain: Step = { op: 'drain' };
const fn = (name: string, over: Dto = {}) => ({ $fn: name, ...over });
const listen = (hook: keyof SignatureCapability, name = hook.slice(2)) => sig(hook, fn(name));
const HOOKS = [
  'onSigned',
  'onFilled',
  'onCleared',
  'onValidated',
  'onProtectionChanged',
  'onInvalidationPredicted',
  'onTargetChanged',
  'onSignRequested',
  'onInspectionRequested',
] satisfies (keyof SignatureCapability)[];
const listenAll = HOOKS.map((h) => listen(h));

const PNG = canonical(png(100, 50));
const MARK = { source: PNG };
const assetCreationEngine = (target: FakeDocumentSpec) => ({
  documents: {
    a: target,
    seed: seedDoc('stamp-lib-0-0', 'Logo'),
    append: appendDoc(SEED, 'Logo', { raster: true, size: { width: 100, height: 50 } }),
  },
  responses: opens('a', 'seed', 'append'),
});
const FORM_SIG = (config?: SignatureSpec) => [
  { factory: 'interaction' },
  { factory: 'form-current' },
  config === undefined ? { factory: 'signature' } : { factory: 'signature', config },
];
const FULL = (config?: SignatureSpec) =>
  STAMP({ assetEngine: 'instance' }, [
    { factory: 'interaction' },
    { factory: 'annotation-live' },
    { factory: 'signature-annotation' },
    { factory: 'form-current' },
    config === undefined ? { factory: 'signature' } : { factory: 'signature', config },
  ]);

const CMS_SIGNER: SignerSpec = { kind: 'cms', answer: { resolves: cmsArg('rsaCades') } };
const prepared = (over: Dto = {}) => ({
  signingId: 'signing-1',
  digest: GOOD_DIGEST,
  algorithm: 'sha256' as const,
  byteRange: [0, 100, 8292, 50] as [number, number, number, number],
  contentsSizeBytes: 8192,
  subFilter: 'ETSI.CAdES.detached' as const,
  expectedVersion: { baseSha256: 'base', editsVersion: 0 },
  expiresAt: null,
  ...over,
});
const completed = (n = 2, name = 'Sig2'): SignatureCompleteResult => ({
  status: 'completed',
  signature: signedDto(1, n, name),
  version: { sha256: 'new', sizeBytes: 10 },
  previous: { baseSha256: 'base', editsVersion: 0 },
  protection: {
    enforced: null,
    judged: null,
    certification: null,
    fieldLocks: [],
    policyVersion: 1,
  },
  meta: { affectedPages: [], cacheDelta: null, opId: 'signing-1', undoable: false },
});
/** After a signing: Sig2 signed too. */
const BOTH_SIGNED = [SIG1, signedDto(1, 2, 'Sig2')];

// ── reads ─────────────────────────────────────────────────────────────────────

const SIG3_FQN = dto(2, 0, 'Sig3', { field: fqn('Sig3'), widget: null });

const reads: ScenarioCase[] = [
  {
    name: 'reads-over-the-snapshot',
    covers:
      "The initial read lands the snapshot and, since something is signed, a validation of the working copy. The lists are memoized per snapshot. getSignature finds a field by ref (sameRef, which a mixed pair never matches), by name, by a widget's object number or annotation ref (a widget the snapshot doesn't carry is looked up through the form plugin), and answers null for an unknown address or an address that is neither. getVerdict follows the last validation.",
    plugins: FORM_SIG(),
    engine: {
      documents: {
        a: docOf({ signatures: [SIG1, dto(1, 2, 'Sig2', { widget: null }), SIG3_FQN] }),
      },
    },
    steps: [
      ...boot,
      sig('getSnapshot'),
      sig('getStatus'),
      sig('listSignatures'),
      sig('listSignatures'),
      sig('listUnsignedFields'),
      sig('getSignature', ref(1)),
      sig('getSignature', fqn('Sig2')),
      sig('getSignature', fqn('Nope')),
      sig('getSignature', ref(9)),
      sig('getSignature', { annotObjectNumber: 101 }),
      sig('getSignature', {
        kind: 'objectNumber',
        page: { kind: 'objectNumber', objectNumber: 1 },
        annotObjectNumber: 101,
      }),
      sig('getSignature', { annotObjectNumber: 102 }),
      sig('getSignature', { annotObjectNumber: 999 }),
      sig('getSignature', { kind: 'name', name: 'Sig1' }),
      sig('listVerdicts'),
      sig('getVerdict', ref(1)),
      sig('getVerdict', ref(2)),
      sig('getVerdict', ref(9)),
      sig('getProtection'),
      sig('getPending'),
      sig('isBusy'),
      sig('getMode'),
      sig('getTarget'),
      sig('canSign', ref(2)),
      sig('canFill', ref(2)),
      sig('canCertify'),
    ],
  },
  {
    name: 'signed-by-truthiness',
    covers:
      "The lists split on the truthiness of `signed`, whatever its type: null, 0 and '' are unsigned; 1, 'x', {} and [] are signed.",
    plugins: FORM_SIG(),
    engine: {
      documents: {
        a: docOf({
          signatures: [
            { ...dto(0, 1, 'Null'), signed: null },
            { ...dto(1, 2, 'Zero'), signed: 0 },
            { ...dto(2, 3, 'Empty'), signed: '' },
            { ...dto(3, 4, 'One'), signed: 1 },
            { ...dto(4, 5, 'Text'), signed: 'x' },
            { ...dto(5, 6, 'Object'), signed: {} },
            { ...dto(6, 7, 'Array'), signed: [] },
          ],
        }),
      },
    },
    ...UNSNAPSHOTTED,
    steps: [...boot, sig('listSignatures'), sig('listUnsignedFields')],
  },
  {
    name: 'get-signature-edges',
    covers:
      "A widget the snapshot carries but the form plugin doesn't know is found by the snapshot alone. An objectNumber address with neither a widget nor a field object number is not a field ref, so it answers null even against a signature whose field ref lacks the number too.",
    plugins: FORM_SIG(),
    engine: {
      documents: {
        a: docOf({
          signatures: [
            SIG1,
            dto(1, 2, 'Sig2', {
              widget: currentFormWidget(150, { kind: 'objectNumber', objectNumber: 1 }),
            }),
            { ...dto(2, 0, 'Odd'), field: { kind: 'objectNumber' }, widget: null },
          ],
        }),
      },
    },
    ...UNSNAPSHOTTED,
    steps: [
      ...boot,
      sig('getSignature', { annotObjectNumber: 150 }),
      sig('getSignature', { kind: 'objectNumber' }),
    ],
  },
  {
    name: 'nothing-signed-reads',
    covers:
      'A snapshot with nothing signed lands without a validation, so getVerdict answers null from no verdicts at all.',
    plugins: FORM_SIG(),
    engine: { documents: { a: docOf({ signatures: [SIG2] }) } },
    snapshot: ['signature::a'],
    steps: [
      ...boot,
      sig('getVerdict', ref(2)),
      sig('listVerdicts'),
      sig('listSignatures'),
      sig('listUnsignedFields'),
    ],
  },
  {
    name: 'signature-service-refuses-unsupported',
    covers:
      "Without the engine's signatures service the snapshot is null and stays idle: reads answer empty, refresh and validate answer null and [], analyzeChanges and readRevision refuse unsupported (readRevision synchronously), and every signing verb rejects unsupported. abortPending with nothing parked resolves.",
    plugins: FORM_SIG(),
    engine: {
      documents: {
        a: docOf({
          responses: [
            'list',
            'getContents',
            'getDigest',
            'downloadRevision',
            'analyze',
            'prepare',
            'complete',
            'cancel',
          ].map((method) => ({
            path: `signatures.${method}`,
            error: { name: 'EngineError', code: 'Unsupported', message: 'unsupported' },
          })),
        }),
      },
    },
    snapshot: ['signature::a'],
    steps: [
      ...boot,
      sig('getSnapshot'),
      sig('getStatus'),
      sig('listSignatures'),
      sig('listUnsignedFields'),
      sig('getSignature', ref(1)),
      sig('getProtection'),
      sig('refresh'),
      sig('validate'),
      sig('analyzeChanges', { since: { signatureIndex: 0 }, until: 'persisted' }),
      sig('readRevision', { revisionIndex: 0 }),
      sig('sign', { field: ref(2), mark: MARK }),
      sig('prepareSignature', { field: ref(2) }),
      sig('completeSignature', 'signing-1', $b('')),
      sig('cancelPending'),
    ],
  },
  {
    name: 'authority-twins',
    covers:
      'canSign needs doc.sign and a configured signer; canFill needs doc.forms.fill and an engine that draws into a signature field; canCertify needs allowCertify and doc.sign.certify. The mode defaults to sign with a signer.',
    plugins: FORM_SIG({ signer: CMS_SIGNER, allowCertify: true }),
    engine: {
      documents: {
        a: docOf({ allows: ['doc.sign', 'doc.forms.fill', 'doc.sign.certify'] }),
        b: docOf({ allows: ['doc.forms.fill'], lacks: ['forms.setSignatureAppearance'] }),
      },
    },
    ...UNSNAPSHOTTED,
    steps: [
      ...boot,
      open('b'),
      sig('canSign', ref(2)),
      sig('canFill', ref(2)),
      sig('canCertify'),
      sig('getMode'),
      { op: 'call', target: { token: 'signature', doc: 'b' }, method: 'canSign', args: [ref(2)] },
      { op: 'call', target: { token: 'signature', doc: 'b' }, method: 'canFill', args: [ref(2)] },
      { op: 'call', target: { token: 'signature', doc: 'b' }, method: 'canCertify', args: [] },
    ],
  },
  {
    name: 'certify-needs-the-config',
    covers:
      'canCertify is false without allowCertify, whatever the grant; an explicit mode wins over the signer default.',
    plugins: FORM_SIG({ mode: 'ask' }),
    engine: { documents: { a: docOf() } },
    ...UNSNAPSHOTTED,
    steps: [...boot, sig('canCertify'), sig('canSign', ref(2)), sig('getMode')],
  },
  {
    name: 'validation-info-needs-its-settings',
    covers:
      'canAddValidationInfo needs the revocation and trust settings and doc.sign; addValidationInfo without them rejects invalid-input, and without doc.sign permission-denied (32571b4b7).',
    plugins: FORM_SIG({ revocation: { answer: { resolves: $b('') } } }),
    engine: {
      documents: {
        a: docOf({ allows: ['doc.sign'] }),
        b: docOf({ allows: ['doc.forms.fill'] }),
      },
    },
    ...UNSNAPSHOTTED,
    steps: [
      ...boot,
      open('b'),
      sig('canAddValidationInfo'),
      sig('addValidationInfo'),
      {
        op: 'call',
        target: { token: 'signature', doc: 'b' },
        method: 'canAddValidationInfo',
        args: [],
      },
      {
        op: 'call',
        target: { token: 'signature', doc: 'b' },
        method: 'addValidationInfo',
        args: [],
      },
    ],
  },
  {
    name: 'validation-info-requests',
    covers:
      'With revocation and trust, canAddValidationInfo is true; addValidationInfo of an unsigned or unknown field rejects not-found, a documentTimestamp without a timestampAuthority rejects invalid-input, and a refused engine door rejects as the engine said and re-judges at once (32571b4b7). canFill takes what signing takes (ceeb36bae).',
    plugins: FORM_SIG({
      trust: { anchors: { resolves: [] } },
      revocation: { answer: { resolves: $b('') } },
    }),
    engine: {
      documents: {
        a: docOf({
          allows: ['doc.sign'],
          responses: [
            {
              path: 'signatures.addValidationInfo',
              error: { name: 'EngineError', code: 'Unsupported', message: 'no validation data' },
            },
          ],
        }),
      },
    },
    ...UNSNAPSHOTTED,
    steps: [
      ...boot,
      sig('canAddValidationInfo'),
      sig('canFill', ref(2)),
      sig('addValidationInfo', { kind: 'fqn', name: 'Sig2' }),
      sig('addValidationInfo', { kind: 'fqn', name: 'Nope' }),
      sig('addValidationInfo', { kind: 'fqn', name: 'Sig1' }),
      drain,
      sig('validate', { validationTime: { kind: 'earliest-timestamp' } }),
      sig('validate', { validationTime: { kind: 'now' } }),
    ],
  },
  {
    name: 'validation-info-added',
    covers:
      'addValidationInfo with trust and revocation over a timestamped signature whose answer the file already holds: nothing new is stored, for every signature and for one named field, and no document timestamp is asked for (32571b4b7).',
    plugins: FORM_SIG({
      trust: { anchors: { resolves: [$b(LONG_TERM.root), $b(LONG_TERM.tsa)] } },
      revocation: { answer: { resolves: $b(LONG_TERM.ocspGood) } },
    }),
    engine: { documents: { a: LONG_TERM_DOC(LT_SIG1) } },
    snapshot: ['signature::a'],
    awaitCalls: true,
    steps: [
      ...LONG_TERM_BOOT,
      drain,
      sig('addValidationInfo'),
      drain,
      sig('addValidationInfo', { kind: 'fqn', name: 'Sig1' }),
      drain,
    ],
  },
  {
    name: 'validation-info-and-a-failed-document-timestamp',
    covers:
      'With documentTimestamp: nothing new stored, but the signature has no document timestamp over it, so one is asked for, for a named field (the fqn branch of covered) and for every signature; the authority does not answer and addValidationInfo rejects with its failure (32571b4b7).',
    plugins: FORM_SIG({
      trust: { anchors: { resolves: [$b(LONG_TERM.root), $b(LONG_TERM.tsa)] } },
      revocation: { answer: { resolves: $b(LONG_TERM.ocspGood) } },
      timestampAuthority: {
        answer: { rejects: { name: 'EngineError', code: 'Network', message: 'no authority' } },
      },
      documentTimestamp: true,
    }),
    engine: { documents: { a: LONG_TERM_DOC(LT_SIG1) } },
    snapshot: ['signature::a'],
    awaitCalls: true,
    steps: [
      ...LONG_TERM_BOOT,
      drain,
      sig('addValidationInfo', { kind: 'fqn', name: 'Sig1' }),
      drain,
      sig('addValidationInfo'),
      drain,
    ],
  },
  {
    name: 'validation-info-document-timestamp-needs-an-authority',
    covers:
      'The documentTimestamp setting without a timestampAuthority: addValidationInfo rejects invalid-input before anything is asked (32571b4b7).',
    plugins: FORM_SIG({
      trust: { anchors: { resolves: [] } },
      revocation: { answer: { resolves: $b('') } },
      documentTimestamp: true,
    }),
    engine: { documents: { a: docOf({ allows: ['doc.sign'] }) } },
    ...UNSNAPSHOTTED,
    steps: [...boot, sig('addValidationInfo')],
  },
];

// ── hydration ─────────────────────────────────────────────────────────────────

const hydration: ScenarioCase[] = [
  {
    name: 'the-initial-read-fails',
    covers:
      'A snapshot read that rejects marks the status error and reports the initial read; a refresh rejects again.',
    plugins: FORM_SIG(),
    engine: {
      documents: {
        a: docOf({
          responses: [
            { path: 'signatures.list', error: { name: 'EngineError', message: 'io', code: 'Io' } },
          ],
        }),
      },
    },
    snapshot: ['signature::a'],
    steps: [...boot, sig('getStatus'), sig('refresh')],
  },
  {
    name: 'refresh-status-and-protection',
    covers:
      "The first read is loading until it lands, then ready. A protection that differs from the last snapshot's announces itself, one that is the same doesn't; a listener that throws is reported. A later read keeps the status ready while it runs.",
    plugins: FORM_SIG(),
    engine: {
      documents: {
        a: docOf({
          signatures: [SIG2],
          responses: [
            listed([SIG2], {}, { defer: 'first', times: 1 }),
            listed([SIG2], {}, { times: 1 }),
            listed([SIG2], { protection: { docMdp: 1 } }, { defer: 'third', times: 1 }),
          ],
        }),
      },
    },
    snapshot: ['signature::a'],
    steps: [
      ...boot,
      sig('onProtectionChanged', fn('protectionChanged')),
      sig(
        'onProtectionChanged',
        fn('protectionChanged.bad', { throws: { message: 'listener broke' } }),
      ),
      sig('getStatus'),
      settle('first', snap([SIG2])),
      sig('refresh'),
      sig('refresh'),
      settle('third', snap([SIG2], { protection: { docMdp: 1 } })),
      sig('getProtection'),
    ],
  },
  {
    name: 'validate-and-the-invalidation-edge',
    covers:
      "validate judges the working copy by default and records the verdicts. A verdict that turns invalid because of unsaved edits warns once, on the edge (its detail, or '' without one); staying invalid doesn't warn again. `at` and `until` pass through; a check of the persisted file publishes nothing while a current verdict was judged on the working copy (#1273); validateField answers one field's verdict or rejects not-found.",
    plugins: FORM_SIG({ trust: { anchors: { resolves: [] } } }),
    engine: {
      documents: {
        a: docOf({
          signatures: [SIG1, SIG2],
          responses: [
            { ...PERMITTED, times: 1 },
            { ...analysis('forbidden'), times: 1 },
            { ...analysis('forbidden'), times: 1 },
            { ...analysis('permitted'), times: 1 },
            {
              ...analysis('forbidden', 'working-copy', {
                verdict: 'forbidden',
                objectNumber: 7,
                rule: 'page-content',
                detail: 'replaced',
              }),
              times: 1,
            },
            { ...analysis('forbidden', 'persisted'), times: 1 },
          ],
        }),
      },
    },
    snapshot: ['signature::a'],
    steps: [
      ...boot,
      sig('onValidated', fn('validated')),
      sig('onInvalidationPredicted', fn('invalidating')),
      sig('validate'),
      sig('validate', { validationTime: { kind: 'now' } }),
      sig('validateField', ref(1), { until: 'working-copy' }),
      sig('validate'),
      sig('validate', { until: 'persisted' }),
      sig('validateField', ref(2)),
    ],
  },
  {
    name: 'revisions-and-analysis',
    covers:
      "analyzeChanges asks the engine; readRevision reads a revision by index or a signed field's revision, and rejects not-found for an unsigned field or a signature sealing no whole revision.",
    plugins: FORM_SIG(),
    engine: {
      documents: {
        a: docOf({
          signatures: [SIG1, SIG2, signedDto(2, 4, 'Sig4', { revisionIndex: null })],
          responses: [
            {
              path: 'signatures.analyze',
              args: [{ since: { signatureIndex: 0 }, until: 'persisted' }],
              value: { current: { verdict: 'unchanged', primary: null } },
            },
            { path: 'signatures.downloadRevision', args: [1], value: $b('cmV2MQ==') },
            { path: 'signatures.downloadRevision', args: [0], value: $b('cmV2MA==') },
          ],
        }),
      },
    },
    ...UNSNAPSHOTTED,
    steps: [
      ...boot,
      sig('analyzeChanges', { since: { signatureIndex: 0 }, until: 'persisted' }),
      sig('readRevision', { revisionIndex: 1 }),
      sig('readRevision', ref(1)),
      sig('readRevision', ref(2)),
      sig('readRevision', ref(4)),
      sig('readRevision', ref(9)),
    ],
  },
];

// ── live document events ──────────────────────────────────────────────────────

const LIST_FAILS = {
  path: 'signatures.list',
  error: { name: 'EngineError', message: 'io', code: 'Io' },
} as const;

const events: ScenarioCase[] = [
  {
    name: 'document-events',
    covers:
      'A parked, aborted or completed signing sets and clears the pending signing. Every event but a parked or cancelled signing marks the verdicts pending at once (#1273). A new version or a desync re-reads and re-judges; a change of the field set re-reads and re-judges soon; an edit of the working copy re-judges soon, coalesced into one validation 300 ms after the last edit; any other event, such as a rendered page, re-judges soon too.',
    plugins: FORM_SIG(),
    engine: { documents: { a: docOf() } },
    snapshot: ['signature::a'],
    steps: [
      ...boot,
      sig('onValidated', fn('validated')),
      emit({ type: 'signatures.prepared', signingId: 's-9', field: ref(2) }),
      sig('getPending'),
      emit({ type: 'signatures.cancelled', signingId: 's-9' }),
      emit({ type: 'signatures.prepared', signingId: 's-10', field: ref(2) }),
      emit({ type: 'signatures.completed', signingId: 's-10', ...completed(), origin: ORIGIN }),
      emit({ type: 'document.versioned' }),
      emit({ type: 'stream.desynced' }),
      ...[
        'forms.created',
        'forms.deleted',
        'forms.widgetAdded',
        'forms.widgetRemoved',
        'forms.repaired',
        'forms.repaired',
      ].map((type) => emit({ type })),
      advance(300),
      ...[
        'annotations.created',
        'annotations.updated',
        'annotations.deleted',
        'annotations.reordered',
        'forms.valueSet',
        'forms.updated',
      ].map((type) => emit({ type })),
      advance(299),
      emit({ type: 'forms.updated' }),
      advance(299),
      advance(1),
      emit({ type: 'page.rendered' }),
    ],
  },
  {
    name: 'nothing-signed-is-never-re-judged',
    covers: 'An edit with nothing signed schedules no validation.',
    plugins: FORM_SIG(),
    engine: { documents: { a: docOf({ signatures: [SIG2] }) } },
    ...UNSNAPSHOTTED,
    steps: [...boot, emit({ type: 'annotations.updated' }), advance(400)],
  },
  {
    name: 'background-failures-are-reported',
    covers:
      'A re-read after a new version or a field-set change that fails is reported, as is a scheduled validation that fails; a failed check marks the validation failed and the next edit marks it pending again (#1273).',
    plugins: FORM_SIG(),
    engine: {
      documents: {
        a: docOf({
          responses: [
            listed([SIG1, SIG2], {}, { times: 2 }),
            { ...LIST_FAILS, times: 1 },
            listed([SIG1, SIG2], {}, { times: 1 }),
            LIST_FAILS,
          ],
        }),
      },
    },
    ...UNSNAPSHOTTED,
    steps: [
      ...boot,
      emit({ type: 'document.versioned' }),
      emit({ type: 'forms.created' }),
      emit({ type: 'annotations.updated' }),
      advance(300),
    ],
  },
  {
    name: 'close-drops-the-pending-validation',
    covers:
      'Closing the document with a validation scheduled clears its timer and disposes the hooks.',
    plugins: FORM_SIG(),
    engine: { documents: { a: docOf() } },
    ...UNSNAPSHOTTED,
    steps: [
      ...boot,
      sig('onValidated', fn('validated')),
      emit({ type: 'annotations.updated' }),
      close(),
      advance(400),
    ],
  },
  {
    name: 'close-during-the-plugins-own-judgement',
    covers:
      "A document closed while the plugin's own judgement waits for the engine ends it at once: the judgement publishes nothing, fires no onValidated and logs nothing, also once the engine answers (#1211).",
    plugins: FORM_SIG(),
    engine: {
      documents: { a: docOf({ responses: [{ ...PERMITTED, times: 1, defer: 'judging' }] }) },
    },
    snapshot: ['signature::a'],
    steps: [
      ...boot,
      sig('onValidated', fn('validated')),
      close(),
      settle('judging', PERMITTED.value),
      advance(400),
    ],
  },
  {
    name: 'close-overtakes-validate',
    covers:
      'A validate() the document closes during rejects instance-closed at once, without waiting for the engine, and publishes nothing; the late answer changes nothing (#1211).',
    plugins: FORM_SIG(),
    engine: {
      documents: {
        a: docOf({
          responses: [
            { ...PERMITTED, times: 1 },
            { ...PERMITTED, times: 1, defer: 'judging' },
          ],
        }),
      },
    },
    snapshot: ['signature::a'],
    steps: [
      ...boot,
      sig('onValidated', fn('validated')),
      sig('validate'),
      close(),
      settle('judging', PERMITTED.value),
      advance(400),
    ],
  },
];

// ── the act: fills, the target, signing ───────────────────────────────────────

const fills: ScenarioCase[] = [
  {
    name: 'fill-and-clear',
    covers:
      "fillField draws the mark's bytes into the field, re-reads the form, clears the field as the sign-here target and announces the fill, busy while it runs. clearField draws the blank page. A signed field refuses conflict; an unknown asset mark refuses not-found without the stamp plugin.",
    plugins: FORM_SIG(),
    engine: {
      documents: {
        a: docOf({
          responses: [{ path: 'apply', times: 1, defer: 'draw', events: markAnswerEvents() }],
        }),
      },
    },
    snapshot: ['signature::a'],
    steps: [
      ...boot,
      ...listenAll,
      sig('setTarget', ref(2)),
      sig('fillField', ref(2), MARK),
      sig('isBusy'),
      settle('draw', markAnswerValue()),
      sig('clearField', ref(2)),
      sig('fillField', ref(1), MARK),
      sig('clearField', { kind: 'fqn', name: 'Sig1' }),
      sig('fillField', ref(2), { assetId: 'nope' }),
      sig('fillField', ref(2), { source: $b('JVBERi0xLjc=') }),
    ],
  },
  {
    name: 'fill-without-an-engine-door',
    covers: 'An engine that cannot draw into a signature field refuses unsupported.',
    plugins: FORM_SIG(),
    engine: { documents: { a: docOf({ lacks: ['forms.setSignatureAppearance'] }) } },
    ...UNSNAPSHOTTED,
    steps: [
      ...boot,
      sig('fillField', ref(2), MARK),
      sig('clearField', ref(2)),
      sig('canFill', ref(2)),
    ],
  },
  {
    name: 'the-sign-here-target',
    covers:
      'setTarget announces a new target; the same ref again, or null again, is no change; a name and an object number never match each other, two names match by name. A fill of another field keeps the target. requestInspection announces the field.',
    plugins: FORM_SIG(),
    // The fill of Sig4 is answered about Sig4, the fill of Sig2 after it about Sig2.
    engine: {
      documents: { a: docOf({ responses: [markApply(FIELDS[3]!, 1), markApply(FIELDS[1]!, 2)] }) },
    },
    snapshot: ['signature::a'],
    steps: [
      ...boot,
      listen('onTargetChanged'),
      listen('onInspectionRequested'),
      sig('setTarget', ref(2)),
      sig('getTarget'),
      sig('setTarget', ref(2)),
      sig('setTarget', fqn('Sig2')),
      sig('setTarget', fqn('Sig2')),
      sig('fillField', ref(4), MARK),
      sig('setTarget', null),
      sig('setTarget', null),
      sig('fillField', ref(2), MARK),
      sig('requestInspection', ref(1)),
      sig('getTarget'),
    ],
  },
  {
    name: 'fill-an-asset-mark',
    covers:
      "A mark naming a stamp asset draws the asset's bytes; an asset the stamp plugin doesn't know refuses not-found.",
    plugins: STAMP({ assetEngine: 'instance' }, [
      { factory: 'interaction' },
      { factory: 'form-current' },
      { factory: 'signature' },
    ]),
    engine: assetCreationEngine(docOf()),
    ...UNSNAPSHOTTED,
    awaitCalls: true,
    steps: [
      ...boot,
      st('createAsset', { name: 'Logo', source: PNG }),
      sig('fillField', ref(2), { assetId: 'stamp-lib-0-0:Logo' }),
      sig('fillField', ref(2), { assetId: 'nope' }),
    ],
  },
];

const PREPARE: ResponseSpec = {
  path: 'signatures.prepare',
  value: prepared(),
  events: canonical([
    {
      type: 'signatures.prepared',
      ...prepared(),
      digest: digestBytes(32, 3),
      field: ref(2),
      origin: ORIGIN,
    } satisfies import('@embedpdf/engine-core/runtime').DocumentEvent,
  ]) as ResponseSpec['events'],
};
const COMPLETE: ResponseSpec = {
  path: 'signatures.complete',
  value: completed(),
  events: [
    {
      type: 'signatures.completed',
      signingId: 'signing-1',
      ...completed(),
      origin: ORIGIN,
    } satisfies import('@embedpdf/engine-core/runtime').DocumentEvent,
  ],
};

/** A prepare the engine refuses: a signing case that ends at the room it asked for. */
const PREPARE_STOPS: ResponseSpec = {
  path: 'signatures.prepare',
  error: { name: 'EngineError', code: 'Conflict', message: 'stop after prepare' },
};
/** A signing service that declares the largest CMS it returns (#1208). */
const ROOM_SERVICE = {
  kind: 'cms',
  sign: fn('call.sign', { resolves: cmsArg('rsaCades') }),
  maxCmsBytes: 12_000,
};

const signing: ScenarioCase[] = [
  {
    name: 'two-phase-signing',
    covers:
      'prepareSignature parks the signing (pending, with the appearance when a mark or appearance is given) and hands out the digest. completeSignature of a signing this session did not prepare rejects not-found; of the parked one it completes against the prepared version, clears the pending signing and the target, re-reads, re-judges and announces the signature.',
    plugins: FORM_SIG(),
    engine: {
      documents: {
        a: docOf({
          responses: [
            listed([SIG1, SIG2], {}, { times: 2 }),
            listed(BOTH_SIGNED),
            PREPARE,
            COMPLETE,
          ],
        }),
      },
    },
    snapshot: ['signature::a'],
    steps: [
      ...boot,
      listen('onSigned'),
      listen('onTargetChanged'),
      sig('setTarget', ref(2)),
      sig('prepareSignature', {
        field: ref(2),
        mark: MARK,
        signer: { reason: 'approve' },
        certify: { permission: 2 },
        lock: { action: 'all' },
        subFilter: 'adbe.pkcs7.detached',
        digest: 'sha384',
      }),
      sig('getPending'),
      sig('completeSignature', 'unknown', $b('AAEC')),
      sig('completeSignature', 'signing-1', $b('AAEC')),
      sig('getPending'),
      sig('prepareSignature', { field: ref(2) }),
      sig('prepareSignature', { field: ref(2), appearance: $b('JVBERi0xLjc='), mark: MARK }),
    ],
  },
  {
    name: 'abort-the-parked-signing',
    covers:
      'abortPending cancels the parked signing and clears it; with nothing parked it does nothing.',
    plugins: FORM_SIG(),
    engine: {
      documents: {
        a: docOf({
          responses: [
            PREPARE,
            {
              path: 'signatures.cancel',
              value: { status: 'cancelled' },
              events: [{ type: 'signatures.cancelled', signingId: 'signing-1', origin: ORIGIN }],
            },
          ],
        }),
      },
    },
    snapshot: ['signature::a'],
    steps: [
      ...boot,
      sig('prepareSignature', { field: ref(2), mark: MARK }),
      sig('cancelPending'),
      sig('cancelPending'),
      sig('completeSignature', 'signing-1', $b('AAEC')),
    ],
  },
  {
    name: 'a-parked-signing-from-elsewhere',
    covers:
      "abortPending cancels a signing the engine announced, which this session can't complete.",
    plugins: FORM_SIG(),
    engine: {
      documents: {
        a: docOf({
          responses: [
            {
              path: 'signatures.cancel',
              value: { status: 'cancelled' },
              events: [{ type: 'signatures.cancelled', signingId: 'signing-1', origin: ORIGIN }],
            },
          ],
        }),
      },
    },
    ...UNSNAPSHOTTED,
    steps: [
      ...boot,
      emit({ type: 'signatures.prepared', signingId: 'remote-1', field: ref(2) }),
      sig('completeSignature', 'remote-1', $b('AAEC')),
      sig('cancelPending'),
      sig('getPending'),
    ],
  },
  {
    name: 'sign-one-shot',
    covers:
      "sign resolves the configured signer, prepares with the mark as the appearance and the caller's attribution, has a CMS signer answer, passes the completion gate and completes; then it clears the target, re-reads, starts a validation and announces the signature.",
    plugins: FORM_SIG({ signer: CMS_SIGNER }),
    engine: {
      documents: {
        a: docOf({
          responses: [
            listed([SIG1, SIG2], {}, { times: 2 }),
            listed(BOTH_SIGNED),
            PREPARE,
            COMPLETE,
          ],
        }),
      },
    },
    snapshot: ['signature::a'],
    awaitCalls: true,
    steps: [
      ...boot,
      listen('onSigned'),
      sig('setTarget', ref(2)),
      drain,
      sig('sign', {
        field: ref(2),
        mark: MARK,
        signer: { reason: 'approve' },
        lock: { action: 'all' },
      }),
      drain,
    ],
  },
  {
    name: 'sign-then-validation-info',
    covers:
      'With the revocation setting, a seal is followed by its validation data; a failure there cannot undo the signature: sign resolves with validationInfo null and the failure in validationInfoError, and re-judges (32571b4b7, b08c0075d).',
    plugins: FORM_SIG({
      signer: CMS_SIGNER,
      trust: { anchors: { resolves: [] } },
      revocation: { answer: { resolves: $b('') } },
    }),
    engine: {
      documents: {
        a: docOf({
          allows: ['doc.sign'],
          responses: [
            listed([SIG1, SIG2], {}, { times: 2 }),
            listed(BOTH_SIGNED),
            PREPARE,
            COMPLETE,
            {
              path: 'signatures.addValidationInfo',
              error: { name: 'EngineError', code: 'Unsupported', message: 'no validation data' },
            },
          ],
        }),
      },
    },
    snapshot: ['signature::a'],
    awaitCalls: true,
    steps: [...boot, listen('onSigned'), drain, sig('sign', { field: ref(2), mark: MARK }), drain],
  },
  {
    name: 'sign-then-validation-info-and-a-failed-document-timestamp',
    covers:
      'With revocation, documentTimestamp and a timestamp authority that does not answer: the seal (no timestamp, per call) is followed by its validation data for the field it signed (the ref branch of covered), already complete, then the document timestamp fails. sign resolves with both validationInfo and validationInfoError (32571b4b7).',
    plugins: FORM_SIG({
      signer: CMS_SIGNER,
      trust: { anchors: { resolves: [$b(LONG_TERM.root), $b(LONG_TERM.tsa)] } },
      revocation: { answer: { resolves: $b(LONG_TERM.ocspGood) } },
      timestampAuthority: {
        answer: { rejects: { name: 'EngineError', code: 'Network', message: 'no authority' } },
      },
      documentTimestamp: true,
    }),
    engine: {
      documents: {
        a: LONG_TERM_DOC(LT_SIG2, [PREPARE, COMPLETE]),
      },
    },
    snapshot: ['signature::a'],
    awaitCalls: true,
    steps: [
      ...LONG_TERM_BOOT,
      drain,
      sig('sign', { field: ref(2), mark: MARK, timestampAuthority: null }),
      drain,
    ],
  },
  {
    name: 'prepare-with-a-timestamp-authority',
    covers:
      "A timestamp authority, the setting or the call's, makes prepareSignature reserve 16384 bytes for the token; a per-call null prepares without one. completeSignature refuses a CMS that is not SignedData before any authority is asked, and the signing stays prepared (3d167f772, b08c0075d).",
    plugins: FORM_SIG({ timestampAuthority: { answer: { resolves: $b('') } } }),
    engine: {
      documents: {
        a: docOf({
          responses: [listed([SIG1, SIG2], {}, { times: 2 }), { ...PREPARE, times: 2 }],
        }),
      },
    },
    snapshot: ['signature::a'],
    steps: [
      ...boot,
      sig('prepareSignature', { field: ref(2) }),
      sig('completeSignature', 'signing-1', $b('AAEC')),
      sig('getPending'),
      sig('prepareSignature', { field: ref(2), timestampAuthority: null }),
    ],
  },
  {
    name: 'sign-reserves-the-room-asked-for',
    covers:
      "sign() prepares with the room the call asks for (#1207); asked for none, the room is core-signature's: none with a CMS key that declares nothing, a signing service's maxCmsBytes rounded up, and that plus its timestamp authority's on top (#1208). The engine refuses the prepare, so each call ends there and no key signs.",
    plugins: FORM_SIG({ signer: CMS_SIGNER }),
    engine: {
      documents: {
        a: docOf({ responses: [listed([SIG1, SIG2], {}, { times: 2 }), PREPARE_STOPS] }),
      },
    },
    ...UNSNAPSHOTTED,
    steps: [
      ...boot,
      drain,
      sig('sign', { field: ref(2), mark: MARK, contentsSizeBytes: 32768 }),
      drain,
      sig('sign', { field: ref(2), mark: MARK }),
      drain,
      sig('sign', { field: ref(2), mark: MARK, signingKey: ROOM_SERVICE }),
      drain,
      sig('sign', {
        field: ref(2),
        mark: MARK,
        signingKey: ROOM_SERVICE,
        timestampAuthority: { kind: 'cms', sign: fn('call.tsa'), maxCmsBytes: 9000 },
      }),
      drain,
      sig('sign', { field: ref(2), mark: MARK, signingKey: ROOM_SERVICE, contentsSizeBytes: 4096 }),
      drain,
    ],
  },
  {
    name: 'sign-reserves-a-configured-services-room',
    covers:
      "A signing service and a timestamp authority in the settings carry their maxCmsBytes to the room sign() asks for when the call names none: 12000 and 9000, with the token's attribute, rounded up to 24576 (#1207, #1208).",
    plugins: FORM_SIG({
      signer: { ...CMS_SIGNER, maxCmsBytes: 12_000 },
      timestampAuthority: { answer: { resolves: $b('') }, maxCmsBytes: 9000 },
    }),
    engine: {
      documents: {
        a: docOf({ responses: [listed([SIG1, SIG2], {}, { times: 2 }), PREPARE_STOPS] }),
      },
    },
    ...UNSNAPSHOTTED,
    steps: [...boot, drain, sig('sign', { field: ref(2), mark: MARK }), drain],
  },
  {
    name: 'prepare-reserves-the-room-asked-for',
    covers:
      "prepareSignature() prepares with the room the call asks for, with or without a timestamp authority; asked for none, 16384 with an authority and the engine's default without one (#1207).",
    plugins: FORM_SIG({ timestampAuthority: { answer: { resolves: $b('') } } }),
    engine: {
      documents: {
        a: docOf({ responses: [listed([SIG1, SIG2], {}, { times: 2 }), PREPARE_STOPS] }),
      },
    },
    ...UNSNAPSHOTTED,
    steps: [
      ...boot,
      drain,
      sig('prepareSignature', { field: ref(2), contentsSizeBytes: 32768 }),
      sig('prepareSignature', { field: ref(2) }),
      sig('prepareSignature', { field: ref(2), timestampAuthority: null, contentsSizeBytes: 1024 }),
      sig('prepareSignature', { field: ref(2), timestampAuthority: null }),
      sig('getPending'),
    ],
  },
  {
    name: 'sign-with-a-per-call-signer',
    covers:
      'A per-call signer wins over the configured one, and a function resolves the signer first. An explicit appearance wins over the mark. A validation after signing that fails is reported.',
    plugins: FORM_SIG({ signer: { ...CMS_SIGNER, answer: { rejects: { message: 'not me' } } } }),
    engine: {
      documents: {
        a: docOf({
          responses: [
            listed([SIG1, SIG2], {}, { times: 3 }),
            { ...LIST_FAILS, times: 1 },
            listed(BOTH_SIGNED),
            PREPARE,
            COMPLETE,
          ],
        }),
      },
    },
    ...UNSNAPSHOTTED,
    awaitCalls: true,
    steps: [
      ...boot,
      drain,
      sig('sign', {
        field: ref(2),
        mark: MARK,
        appearance: $b('JVBERi0xLjc='),
        signingKey: fn('call.resolve', {
          resolves: { kind: 'cms', sign: fn('call.sign', { resolves: cmsArg('rsaCades') }) },
        }),
      }),
      drain,
    ],
  },
  {
    name: 'sign-with-a-raw-signer',
    covers:
      "A raw signer's certificate subject is the default /Name, which the caller's attribution overrides; a signer that fails aborts the signing and rejects. A thunk signer resolves per signing. A raw signer with no certificate names no one.",
    plugins: FORM_SIG({
      signer: {
        kind: 'raw',
        certificateChain: [certArg('leaf'), certArg('inter')],
        algorithm: 'RSA-PKCS1-v1_5',
        hash: 'sha256',
        answer: { rejects: { message: 'token removed' } },
        thunk: true,
      },
    }),
    engine: {
      documents: {
        a: docOf({
          responses: [
            PREPARE,
            {
              path: 'signatures.cancel',
              value: { status: 'cancelled' },
              events: [{ type: 'signatures.cancelled', signingId: 'signing-1', origin: ORIGIN }],
            },
          ],
        }),
      },
    },
    snapshot: ['signature::a'],
    awaitCalls: true,
    steps: [
      ...boot,
      drain,
      sig('sign', { field: ref(2), mark: MARK }),
      sig('sign', {
        field: ref(2),
        mark: MARK,
        signer: { name: 'Someone Else', location: 'Oslo' },
      }),
      sig('sign', {
        field: ref(2),
        mark: MARK,
        signingKey: {
          kind: 'raw',
          certificateChain: [],
          algorithm: 'RSA-PKCS1-v1_5',
          hash: 'sha256',
          sign: fn('raw.sign', { resolves: $b('') }),
        },
      }),
    ],
  },
  {
    name: 'sign-without-a-signer',
    covers:
      "sign with no signer configured or passed rejects invalid-input; a mark the stamp plugin can't resolve rejects not-found.",
    plugins: FORM_SIG(),
    engine: { documents: { a: docOf() } },
    ...UNSNAPSHOTTED,
    steps: [...boot, sig('sign', { field: ref(2), mark: MARK })],
  },
];

// ── trust changes, opt-in lookups, the document verdict ───────────────────────

/** A port `updateSettings` names, whose `anchors` answers `resolves`. */
const trustPort = (name: string, resolves: unknown[] = []) => ({ anchors: fn(name, { resolves }) });
/** The long-term signature on an intact chain for the `validate()` calls alone, in a file that
 *  holds no validation data: its signer's revocation is found only through a source the check
 *  may ask. `lists` are the snapshot reads, in order. */
const LONG_TERM_UNSTORED = (lists: ResponseSpec[]): FakeDocumentSpec =>
  docOf({
    signatures: [LT_SIG1],
    responses: [
      ...lists,
      listed([LT_SIG1], LT_REVISIONS),
      { path: 'signatures.getContents', value: $b(LONG_TERM.cmsStamped) },
      { path: 'signatures.getDigest', value: $b(LONG_TERM.digest) },
    ],
  });
const intact = (times: number) =>
  listed([LT_SIG1], { ...LT_REVISIONS, chainValid: true }, { times });
const broken = (times: number) => listed([LT_SIG1], LT_REVISIONS, { times });
/** The prepared signing over the long-term digest, so its CAdES signature passes the gate. */
const LT_PREPARE: ResponseSpec = {
  ...PREPARE,
  value: prepared({ digest: $b(LONG_TERM.digest) }),
};
const onB = (method: keyof SignatureCapability, ...args: unknown[]): Step => ({
  op: 'call',
  target: { token: 'signature', doc: 'b' },
  method,
  args,
});

const trustChanges: ScenarioCase[] = [
  {
    name: 'trust-change-marks-pending-and-rejudges',
    covers:
      'A change of trust marks the verdicts pending at once and judges again in the background, without the 300 ms wait; the new verdicts clear the flag and onValidated carries them with the document verdict, and a check after it asks the new port, which trusts the signer the old one did not. A change of mode, of the signing revocation source or of timestampTrust judges nothing. resetSettings, which puts the registered trust back, judges again (#1273).',
    plugins: FORM_SIG({ trust: { anchors: { resolves: [] } } }),
    engine: {
      documents: {
        a: LONG_TERM_UNSTORED([
          broken(2),
          intact(1),
          { ...broken(1), defer: 'rejudging' },
          intact(1),
        ]),
      },
    },
    snapshot: ['signature::a'],
    awaitCalls: true,
    steps: [
      ...LONG_TERM_BOOT,
      listen('onValidated'),
      drain,
      sig('validate'),
      drain,
      sig('updateSettings', { mode: 'visual' }),
      sig('updateSettings', { revocation: { fetch: fn('signing.fetch') } }),
      sig('updateSettings', { timestampTrust: trustPort('timestampTrust.anchors') }),
      sig('hasPendingVerdicts'),
      sig('updateSettings', {
        trust: trustPort('another.anchors', [$b(LONG_TERM.root), $b(LONG_TERM.tsa)]),
      }),
      sig('hasPendingVerdicts'),
      settle('rejudging', broken(1).value),
      sig('hasPendingVerdicts'),
      sig('validate'),
      drain,
      sig('resetSettings'),
      sig('hasPendingVerdicts'),
    ],
  },
  {
    name: 'validation-revocation-opt-in',
    covers:
      'validationRevocation is the one source a check asks for an answer the file lacks: with only the signing source set the revocation reads unknown and that source is never asked; with validationRevocation the check asks it and reads good, and canAddValidationInfo stays false, so nothing is written to the file; a source that answers the signer withdrawn makes the verdict invalid; set to null the check reads unknown again. Each change of it judges again (#1282).',
    plugins: FORM_SIG({
      trust: { anchors: { resolves: [$b(LONG_TERM.root), $b(LONG_TERM.tsa)] } },
      revocation: { answer: { resolves: $b(LONG_TERM.ocspGood) } },
    }),
    engine: {
      documents: {
        a: LONG_TERM_UNSTORED([
          broken(2),
          intact(1),
          broken(1),
          intact(1),
          broken(1),
          intact(1),
          broken(1),
          intact(1),
        ]),
      },
    },
    snapshot: ['signature::a'],
    awaitCalls: true,
    steps: [
      ...LONG_TERM_BOOT,
      drain,
      sig('validate'),
      drain,
      sig('canAddValidationInfo'),
      sig('updateSettings', {
        validationRevocation: { fetch: fn('reading.fetch', { resolves: $b(LONG_TERM.ocspGood) }) },
        revocation: null,
      }),
      drain,
      sig('canAddValidationInfo'),
      sig('validate'),
      drain,
      sig('updateSettings', {
        validationRevocation: {
          fetch: fn('revoked.fetch', { resolves: $b(LONG_TERM.ocspRevoked) }),
        },
      }),
      drain,
      sig('validate'),
      drain,
      sig('updateSettings', { validationRevocation: null }),
      drain,
      sig('validate'),
      drain,
    ],
  },
  {
    // ts: packages/plugin/signature/test/signature.test.ts:1349
    name: 'timestamp-trust-for-a-seal',
    covers:
      "timestampTrust says which authorities may timestamp a seal, apart from trust: with trust vouching for the authority and timestampTrust not, sign refuses operation-failed with details.trust untrusted and the field stays unsigned; once timestampTrust names the authority the seal goes through, also while trust can't answer (#1273).",
    plugins: FORM_SIG({
      signer: { kind: 'cms', answer: { resolves: $b(LONG_TERM.cms) } },
      timestampAuthority: { answer: { resolves: $b(LONG_TERM.token) } },
      trust: { anchors: { resolves: [$b(LONG_TERM.tsa)] } },
      // An anchor that is not the authority's: no path, so untrusted.
      timestampTrust: { anchors: { resolves: [$b(LONG_TERM.root)] } },
    }),
    engine: {
      documents: {
        a: docOf({
          responses: [
            listed([SIG1, SIG2], {}, { times: 4 }),
            listed(BOTH_SIGNED),
            LT_PREPARE,
            COMPLETE,
          ],
        }),
        b: docOf({
          responses: [
            listed([SIG1, SIG2], {}, { times: 3 }),
            listed(BOTH_SIGNED),
            LT_PREPARE,
            COMPLETE,
          ],
        }),
      },
    },
    snapshot: ['signature::a', 'signature::b'],
    awaitCalls: true,
    steps: [
      // The authority's token is from half past midnight on the long-term day.
      ...LONG_TERM_BOOT,
      advance(3600 * 1000),
      open('b'),
      drain,
      sig('sign', { field: ref(2), mark: MARK }),
      drain,
      sig('getSignature', ref(2)),
      sig('updateSettings', { timestampTrust: trustPort('ours.anchors', [$b(LONG_TERM.tsa)]) }),
      drain,
      sig('sign', { field: ref(2), mark: MARK }),
      drain,
      sig('updateSettings', {
        trust: {
          anchors: fn('down.anchors', {
            rejects: { name: 'Error', message: 'the list did not load' },
          }),
        },
      }),
      drain,
      onB('sign', { field: ref(2), mark: MARK }),
      drain,
    ],
  },
  {
    name: 'trusted-certificates-reach-the-plugin',
    covers:
      'A port with trustAnchors, whose anchors answers nothing, as trustedCertificates() makes one: the check asks trustAnchors, every request of the check carrying the same check, and not anchors, and the signature it vouches for reads valid, trusted through the source the port names (#1273).',
    plugins: FORM_SIG({
      trust: {
        anchors: { resolves: [] },
        trustAnchors: {
          resolves: {
            anchors: [LONG_TERM.root, LONG_TERM.tsa].map((certificate) => ({
              certificate: $b(certificate),
              uses: ['signatures', 'certification', 'timestamps'],
              source: { kind: 'app', name: 'Example app' },
            })),
            missing: [],
          },
        },
      },
    }),
    engine: { documents: { a: LONG_TERM_UNSTORED([broken(2), intact(1)]) } },
    snapshot: ['signature::a'],
    awaitCalls: true,
    steps: [...LONG_TERM_BOOT, drain, sig('validate'), drain],
  },
  {
    name: 'document-verdict-on-validated',
    covers:
      "The whole document's verdict is made from the verdicts, published with them, read back by getDocumentVerdict and sent with onValidated; for a document with nothing signed it is null, in state and in the event (#1281).",
    plugins: FORM_SIG(),
    engine: { documents: { a: docOf(), b: docOf({ signatures: [SIG2] }) } },
    snapshot: ['signature::a', 'signature::b'],
    steps: [
      ...boot,
      open('b'),
      sig('getDocumentVerdict'),
      listen('onValidated'),
      sig('validate'),
      sig('getDocumentVerdict'),
      onB('getDocumentVerdict'),
      onB('onValidated', fn('validatedB')),
      onB('validate'),
      onB('getDocumentVerdict'),
    ],
  },
  {
    name: 'retry-after-a-failed-check',
    covers:
      'A check that fails after a change of trust leaves the old verdicts pending and marks the validation failed, logging the failure; a validate() that succeeds clears both flags and publishes (#1273).',
    plugins: FORM_SIG({ trust: { anchors: { resolves: [] } } }),
    engine: {
      documents: {
        a: docOf({
          responses: [listed([SIG1, SIG2], {}, { times: 2 }), { ...LIST_FAILS, times: 1 }],
        }),
      },
    },
    snapshot: ['signature::a'],
    steps: [
      ...boot,
      listen('onValidated'),
      sig('updateSettings', { trust: trustPort('another.anchors') }),
      sig('hasPendingVerdicts'),
      sig('hasValidationFailed'),
      sig('validate'),
      sig('hasPendingVerdicts'),
      sig('hasValidationFailed'),
    ],
  },
];

// ── finish(): sealing as the last step (#1187, CU-C6a) ──────────────────────────

/** A form plugin call on document a. */
const fm = (method: string, ...args: unknown[]): Step => ({
  op: 'call',
  target: { token: 'form', doc: 'a' },
  method,
  args,
});
const F_NAME = text(3, 'Name', 'Ann');
const F_CITY = text(5, 'City');
const F_CITY_FILLED = text(5, 'City', 'Paris');
const F_WHEN = text(6, 'When', '', { format: { kind: 'date', pattern: 'mm/dd/yyyy' } });
const F_SIGNED_ON = text(7, 'Signed on', '', { purpose: 'date-signed' });
const F_SIGNED_ON_TODAY = text(7, 'Signed on', '1970-01-01', { purpose: 'date-signed' });
const F_BASE = [FIELDS[0]!, FIELDS[1]!, F_NAME, FIELDS[3]!];
/** The form rows: the widgets the annotation list has, Sig2's holding a mark or not. */
const finishRows = (fields: readonly FormField[], marked: boolean) =>
  fields.map((field, index) =>
    widget(101 + index, field.kind, {
      field: field.ref,
      rect: { x: 100, y: 168 + index * 100, width: 160, height: 24 },
      ...(field.kind === 'signature' ? { fieldKind: 'signature' } : {}),
      ...(marked && field.name === 'Sig2' ? { hasMark: true } : {}),
    }),
  );
const finishForm = (fields: FormField[], marked = true) =>
  formSnapshot(fields, finishRows(fields, marked));
/** A document whose form is `forms` in turn, the last of them from then on. */
const finishDoc = (
  forms: FormField[][] | FormField[],
  more: ResponseSpec[] = [],
  o: DocOptions = {},
) => {
  const list_ = (Array.isArray(forms[0]) ? forms : [forms]) as FormField[][];
  return docOf({
    ...o,
    responses: [
      ...more,
      ...list_.map((fields, at) =>
        list(finishForm(fields), at < list_.length - 1 ? { times: 1 } : {}),
      ),
    ],
  });
};
const SIGNED_AFTER = [
  listed([SIG1, SIG2], {}, { times: 2 }),
  listed(BOTH_SIGNED),
  PREPARE,
  COMPLETE,
];
const CANCELLED: ResponseSpec = {
  path: 'signatures.cancel',
  value: { status: 'cancelled' },
  events: [{ type: 'signatures.cancelled', signingId: 'signing-1', origin: ORIGIN }],
};

const finishing: ScenarioCase[] = [
  {
    name: 'finish-refuses-before-anything-is-written',
    covers:
      'finish() (#1187) rejects before anything is checked or written: conflict for a signed field, not-found for a field that is no signature field, conflict while a signing prepared in two steps is pending. canFinish says there is a field to sign.',
    plugins: FORM_SIG({ signer: CMS_SIGNER }),
    engine: { documents: { a: docOf({ responses: [PREPARE] }) } },
    ...UNSNAPSHOTTED,
    steps: [
      ...boot,
      sig('canFinish'),
      sig('finish', { field: ref(1) }),
      sig('finish', { field: ref(3) }),
      sig('prepareSignature', { field: ref(2), mark: MARK }),
      sig('finish'),
    ],
  },
  {
    name: 'finish-refuses-a-certification-without-the-permission',
    covers: 'finish() asks for doc.sign.certify to certify, before anything is checked.',
    plugins: FORM_SIG({ signer: CMS_SIGNER }),
    engine: {
      documents: {
        a: docOf({ allows: ['doc.forms.read', 'doc.forms.fill', 'doc.sign', 'doc.sign.read'] }),
      },
    },
    ...UNSNAPSHOTTED,
    steps: [...boot, sig('finish', { certify: { permission: 2 } })],
  },
  {
    name: 'finish-without-a-key',
    covers:
      'With no key set and none passed, finish() rejects invalid-input before anything is checked; canFinish says nothing of the key.',
    plugins: FORM_SIG(),
    engine: { documents: { a: docOf() } },
    ...UNSNAPSHOTTED,
    steps: [...boot, sig('canFinish'), sig('finish')],
  },
  {
    name: 'finish-with-no-field-left',
    covers: 'With every signature field signed, canFinish is false and finish() rejects not-found.',
    plugins: FORM_SIG({ signer: CMS_SIGNER }),
    engine: { documents: { a: docOf({ signatures: BOTH_SIGNED }) } },
    ...UNSNAPSHOTTED,
    steps: [...boot, sig('canFinish'), sig('finish')],
  },
  {
    name: 'finish-says-what-is-missing',
    covers:
      'finish() resolves incomplete, nothing asked of the key, with the required fields that are empty and the signature field while it holds no mark.',
    plugins: FORM_SIG({ signer: CMS_SIGNER }),
    engine: {
      documents: {
        a: finishDoc([FIELDS[0]!, FIELDS[1]!, text(3, 'Name', '', { required: true }), FIELDS[3]!]),
      },
    },
    ...UNSNAPSHOTTED,
    steps: [...boot, sig('isBusy'), sig('finish'), sig('isBusy')],
  },
  {
    name: 'finish-signs-the-signers-part',
    covers:
      "finish() writes the day of signing first (once: the second write finds today's date), checks the form, asks for the key, prepares the signing with the lock of the fields in no group that hold a value, checks the form the engine prepared, and seals: it resolves signed with the field and what sign() resolves.",
    plugins: FORM_SIG({ signer: CMS_SIGNER }),
    engine: {
      documents: {
        a: finishDoc(
          [
            [...F_BASE, F_SIGNED_ON],
            [...F_BASE, F_SIGNED_ON_TODAY],
          ],
          [...SIGNED_AFTER, apply(valuesAnswer(1, [F_SIGNED_ON_TODAY]))],
        ),
      },
    },
    ...UNSNAPSHOTTED,
    awaitCalls: true,
    steps: [...boot, drain, sig('finish', { signer: { reason: 'approve' } }), drain],
  },
  {
    name: 'finish-reserves-the-room-asked-for',
    covers:
      "finish() passes the room the call asks for on to the prepare, as sign() does (#1207).",
    plugins: FORM_SIG({ signer: CMS_SIGNER }),
    engine: {
      documents: {
        a: finishDoc(
          [
            [...F_BASE, F_SIGNED_ON],
            [...F_BASE, F_SIGNED_ON_TODAY],
          ],
          [...SIGNED_AFTER, apply(valuesAnswer(1, [F_SIGNED_ON_TODAY]))],
        ),
      },
    },
    ...UNSNAPSHOTTED,
    awaitCalls: true,
    steps: [...boot, drain, sig('finish', { contentsSizeBytes: 32768 }), drain],
  },
  {
    name: 'finish-prepares-again-when-the-lock-changed',
    covers:
      'A field filled in after the lock was chosen is in the form the engine prepared: the signing is cancelled before the key signs and prepared again with the lock of that form, then sealed.',
    plugins: FORM_SIG({ signer: CMS_SIGNER }),
    engine: {
      documents: {
        a: finishDoc(
          [
            [...F_BASE, F_CITY],
            [...F_BASE, F_CITY_FILLED],
          ],
          [...SIGNED_AFTER, CANCELLED],
        ),
      },
    },
    ...UNSNAPSHOTTED,
    awaitCalls: true,
    steps: [...boot, drain, sig('finish'), drain],
  },
  {
    name: 'finish-gives-up-when-the-form-keeps-changing',
    covers: 'A lock that changes at each of three prepares rejects conflict, with nothing signed.',
    plugins: FORM_SIG({ signer: CMS_SIGNER }),
    engine: {
      documents: {
        a: finishDoc(
          [
            [...F_BASE, F_CITY],
            [...F_BASE, F_CITY_FILLED],
            [...F_BASE, F_CITY],
            [...F_BASE, F_CITY_FILLED],
          ],
          [PREPARE, CANCELLED],
        ),
      },
    },
    ...UNSNAPSHOTTED,
    awaitCalls: true,
    steps: [...boot, drain, sig('finish'), drain],
  },
  {
    name: 'finish-stops-when-the-prepared-form-is-incomplete',
    covers:
      'A mark the form showed and the engine no longer holds once the signing is prepared makes it incomplete: the signing is cancelled and the key signs nothing. A lock of the call is taken as it is.',
    plugins: FORM_SIG({ signer: CMS_SIGNER }),
    engine: {
      documents: {
        a: docOf({
          responses: [
            PREPARE,
            CANCELLED,
            list(finishForm(F_BASE), { times: 1 }),
            list(finishForm(F_BASE, false)),
          ],
        }),
      },
    },
    ...UNSNAPSHOTTED,
    awaitCalls: true,
    steps: [...boot, drain, sig('finish', { lock: { action: 'all' } }), drain],
  },
  {
    name: 'finish-and-sign-with-refused-typing',
    covers:
      "Typed text the form's own rules refuse makes finish() incomplete before the key is asked for, the field invalid with no message; sign() and prepareSignature() reject invalid-input naming the field, with nothing prepared. A key function that rejects rejects finish() with what it rejects with, once the typing is given up.",
    plugins: FORM_SIG({ signer: CMS_SIGNER }),
    engine: { documents: { a: finishDoc([...F_BASE, F_WHEN]) } },
    ...UNSNAPSHOTTED,
    awaitCalls: true,
    steps: [
      ...boot,
      drain,
      fm('draftText', ref(6), '13/45/2020'),
      sig('finish'),
      sig('sign', { field: ref(2), mark: MARK }),
      sig('prepareSignature', { field: ref(2), mark: MARK }),
      fm('discardDraftText', ref(6)),
      sig('finish', {
        signingKey: fn('call.resolve', { rejects: { message: 'no card in the reader' } }),
      }),
      drain,
    ],
  },
  {
    name: 'finish-rejects-when-the-day-cannot-be-written',
    covers:
      'A write of the day of signing the engine refuses rejects finish() with its error and the field in details: nothing is checked or signed.',
    plugins: FORM_SIG({ signer: CMS_SIGNER }),
    engine: {
      documents: {
        a: finishDoc(
          [...F_BASE, F_SIGNED_ON],
          [
            {
              path: 'apply',
              times: 1,
              error: { name: 'EngineError', message: 'no', code: 'Refused' },
            },
          ],
        ),
      },
    },
    ...UNSNAPSHOTTED,
    steps: [...boot, sig('finish')],
  },
  {
    name: 'finish-in-a-group-and-a-key-that-refuses',
    covers:
      "A signature field in a group takes the engine's lock: finish() asks for none. A key that refuses to sign rejects finish() with what it rejects with, the prepared signing cancelled.",
    plugins: FORM_SIG({ signer: CMS_SIGNER }),
    engine: {
      documents: {
        a: finishDoc(
          [FIELDS[0]!, sigField(2, 'Sig2', { groupId: 'buyer' }), F_NAME, FIELDS[3]!],
          [PREPARE, CANCELLED],
        ),
      },
    },
    ...UNSNAPSHOTTED,
    awaitCalls: true,
    steps: [
      ...boot,
      drain,
      sig('finish', {
        signingKey: fn('call.resolve', {
          resolves: {
            kind: 'cms',
            sign: fn('call.sign', { rejects: { message: 'card removed' } }),
          },
        }),
      }),
      drain,
    ],
  },
  {
    name: 'a-second-finish-while-one-runs',
    covers:
      'While a finish() waits for the day of signing to be written, isBusy is true and a second finish() rejects conflict; the first then resolves.',
    plugins: FORM_SIG({ signer: CMS_SIGNER }),
    engine: {
      documents: {
        a: docOf({
          responses: [
            {
              path: 'apply',
              times: 1,
              defer: 'date',
              events: valuesAnswer(1, [F_SIGNED_ON_TODAY]).events,
            },
            list(finishForm([...F_BASE, F_SIGNED_ON], false), { times: 1 }),
            list(finishForm([...F_BASE, F_SIGNED_ON_TODAY], false)),
          ],
        }),
      },
    },
    ...UNSNAPSHOTTED,
    steps: [
      ...boot,
      sig('finish'),
      sig('isBusy'),
      sig('finish'),
      settle('date', valuesAnswer(1, [F_SIGNED_ON_TODAY]).value),
      sig('isBusy'),
    ],
  },
  {
    name: 'finish-mode-fills',
    covers:
      "In 'finish' mode a mark placed in a field is drawn in and seals nothing, as in visual mode, even with a key set.",
    plugins: FORM_SIG({ signer: CMS_SIGNER, mode: 'finish' }),
    engine: { documents: { a: docOf() } },
    ...UNSNAPSHOTTED,
    steps: [...boot, sig('getMode'), sig('placeMark', MARK, { field: ref(2) })],
  },
  {
    name: 'update-settings-mode-and-key',
    covers:
      "updateSettings changes the settings while the app runs: 'finish' set over a registered key makes a mark placed in a field a fill that seals nothing; a null key and a null mode read as visual; a per-call key set later reads as sign again; resetSettings goes back to the registered key and no mode.",
    plugins: FORM_SIG({ signer: CMS_SIGNER }),
    engine: { documents: { a: docOf() } },
    ...UNSNAPSHOTTED,
    steps: [
      ...boot,
      sig('getMode'),
      sig('updateSettings', { mode: 'finish' }),
      sig('getMode'),
      sig('canFinish'),
      sig('placeMark', MARK, { field: ref(2) }),
      drain,
      sig('updateSettings', { signingKey: null, mode: null }),
      sig('getMode'),
      sig('updateSettings', {
        signingKey: fn('call.resolve', {
          resolves: { kind: 'cms', sign: fn('call.sign', { resolves: cmsArg('rsaCades') }) },
        }),
      }),
      sig('getMode'),
      sig('resetSettings'),
      sig('getMode'),
    ],
  },
  {
    name: 'update-settings-announces',
    covers:
      'updateSettings with no key registered: onSettingsChanged hears the settings and the keys that changed, getSettings and the gates read the new values, an empty change and a change to the same value announce nothing, and resetSettings announces the way back.',
    plugins: FORM_SIG(),
    engine: { documents: { a: docOf() } },
    ...UNSNAPSHOTTED,
    steps: [
      ...boot,
      sig('onSettingsChanged', fn('settingsChanged')),
      sig('getSettings'),
      sig('canCertify'),
      sig('updateSettings', { mode: 'ask', allowCertify: true, documentTimestamp: true }),
      sig('getSettings'),
      sig('getMode'),
      sig('canCertify'),
      sig('updateSettings', {}),
      sig('updateSettings', { mode: 'ask' }),
      sig('resetSettings'),
      sig('getSettings'),
      sig('getMode'),
    ],
  },
];

// ── the destination rule ──────────────────────────────────────────────────────

const placementAnswer = (
  n: number,
  box: { x: number; y: number; width: number; height: number },
  name?: string,
  /** Which write of the case it is: by default the first for annotation 60. */
  op = n - 59,
) =>
  write(op, [
    {
      item: currentCreated(
        materialize(n, {
          subtype: 'stamp',
          box,
          fit: 'contain',
          ...(name ? { name, subject: name } : {}),
        }),
      ),
    },
  ]);
const PLACE_DOC = (o: DocOptions = {}) =>
  docOf({
    ...o,
    responses: o.responses ?? [
      placementAnswer(60, { x: 75, y: 87.5, width: 50, height: 25 }, 'Logo'),
      placementAnswer(61, { x: 75, y: 87.5, width: 50, height: 25 }),
    ],
  });
const at = { page: pr(1), center: { x: 100, y: 100 }, targetWidth: 50 };

const placement: ScenarioCase[] = [
  {
    name: 'place-by-mode-visual',
    covers:
      'Mode visual fills the field; a free placement of an asset goes through the stamp plugin and of bytes through the annotation plugin.',
    plugins: FULL(),
    // The fill of Sig2 is the first write: its answer comes before the two placements'.
    engine: assetCreationEngine(
      PLACE_DOC({
        responses: [
          markApply(),
          placementAnswer(60, { x: 75, y: 87.5, width: 50, height: 25 }, 'Logo', 2),
          placementAnswer(61, { x: 75, y: 87.5, width: 50, height: 25 }, undefined, 3),
        ],
      }),
    ),
    ...UNSNAPSHOTTED,
    awaitCalls: true,
    steps: [
      ...boot,
      listen('onFilled'),
      st('createAsset', { name: 'Logo', source: PNG }),
      sig('placeMark', MARK, { field: ref(2) }),
      sig('placeMark', { assetId: 'stamp-lib-0-0:Logo' }, at),
      sig('placeMark', MARK, at),
    ],
  },
  {
    name: 'place-by-mode-ask',
    covers: 'Mode ask hands the field and the mark to the chrome.',
    plugins: FORM_SIG({ mode: 'ask' }),
    engine: { documents: { a: docOf() } },
    ...UNSNAPSHOTTED,
    steps: [
      ...boot,
      listen('onSignRequested'),
      sig('placeMark', { assetId: 'a-1' }, { field: ref(2) }),
    ],
  },
  {
    name: 'place-an-asset-without-the-stamp-plugin',
    covers: 'A free placement of an asset with no stamp plugin refuses unsupported.',
    plugins: [
      { factory: 'interaction' },
      { factory: 'annotation-live' },
      { factory: 'signature-annotation' },
      { factory: 'form-current' },
      { factory: 'signature' },
    ],
    engine: { documents: { a: docOf() } },
    ...UNSNAPSHOTTED,
    steps: [...boot, sig('placeMark', { assetId: 'a-1' }, at)],
  },
  {
    name: 'place-by-mode-sign-offers-certification',
    covers:
      'Mode sign with allowCertify and nothing signed yet asks the chrome (the first signature can certify) instead of sealing.',
    plugins: FORM_SIG({ signer: CMS_SIGNER, allowCertify: true }),
    engine: { documents: { a: docOf({ signatures: [SIG2] }) } },
    ...UNSNAPSHOTTED,
    steps: [...boot, listen('onSignRequested'), sig('placeMark', MARK, { field: ref(2) })],
  },
  {
    name: 'place-by-mode-sign-seals',
    covers: 'Mode sign seals the field, even with allowCertify once something is signed.',
    plugins: FORM_SIG({ signer: CMS_SIGNER, allowCertify: true }),
    engine: {
      documents: {
        a: docOf({
          responses: [
            listed([SIG1, SIG2], {}, { times: 2 }),
            listed(BOTH_SIGNED),
            PREPARE,
            COMPLETE,
          ],
        }),
      },
    },
    ...UNSNAPSHOTTED,
    awaitCalls: true,
    steps: [...boot, drain, sig('placeMark', MARK, { field: ref(2) }), drain],
  },
];

// ── the armed mark ────────────────────────────────────────────────────────────

const LIB = (kind: 'stamps' | 'signatures' = 'signatures') =>
  assetDoc([assetPage(0, 100)], {
    catalogWrites: [{ id: 'stamp-lib-0-1', kind }],
  });
const down = (x: number, y: number, over: Dto = {}) =>
  ix('dispatchPointer', sample('down', x, y, over));
const up = (x: number, y: number) => ix('dispatchPointer', sample('up', x, y));
const importSignatures = st('importLibrary', PDF, { libraryKind: 'signatures' });
const importStamps = st('importLibrary', PDF);
const arm: Step = {
  op: 'call',
  target: { token: 'stamp', doc: 'a' },
  method: 'armAsset',
  args: ['stamp-lib-0-1:Stamp1'],
};

const armed: ScenarioCase[] = [
  {
    name: 'an-armed-mark-over-a-field',
    covers:
      'With the interaction hub and the stamp plugin, an armed asset from a signatures library pressed over an empty signature field disarms and goes into the field by mode. Over a signed field, or a signature field that carries a value, the press is consumed and nothing happens. Over a text field or without a page the handler declines; annotation hit handling retains priority over placement. Over an empty page area the stamp is placed.',
    plugins: FULL({ mode: 'ask' }),
    engine: {
      documents: {
        a: PLACE_DOC({
          responses: [placementAnswer(60, { x: 400, y: 650, width: 200, height: 100 }, 'Stamp1')],
        }),
        lib: LIB(),
      },
      responses: opens('a', 'lib'),
    },
    ...UNSNAPSHOTTED,
    awaitCalls: true,
    steps: [
      ...boot,
      listen('onSignRequested'),
      importSignatures,
      arm,
      down(150, 188),
      up(150, 188),
      down(150, 488),
      up(150, 488),
      down(150, 388),
      up(150, 388),
      arm,
      down(500, 700),
      up(500, 700),
      arm,
      down(10, 10, { page: null }),
      arm,
      down(150, 288),
      up(150, 288),
      ix('getActiveToolId'),
    ],
  },
  {
    name: 'an-armed-stamp-is-not-a-mark',
    covers:
      "An asset from a library of another kind, or a stamp the annotation plugin armed on its own, is not a person's mark: the handler declines. With another tool active the handler is not asked.",
    plugins: FULL({ mode: 'ask' }),
    engine: {
      documents: { a: PLACE_DOC({ responses: [] }), lib: LIB('stamps') },
      responses: opens('a', 'lib'),
    },
    ...UNSNAPSHOTTED,
    awaitCalls: true,
    steps: [
      ...boot,
      listen('onSignRequested'),
      importStamps,
      arm,
      down(150, 288),
      up(150, 288),
      anno('arm', { source: PNG }),
      down(150, 288),
      up(150, 288),
      ix('activateTool', 'pan'),
      down(150, 288),
    ],
  },
  {
    name: 'an-armed-mark-reports-its-handler',
    covers:
      'A press over a signature field starts a stamp-tool gesture on its page and is handled by the signature handler.',
    plugins: FULL({ mode: 'ask' }),
    engine: { documents: { a: PLACE_DOC(), lib: LIB() }, responses: opens('a', 'lib') },
    ...UNSNAPSHOTTED,
    awaitCalls: true,
    steps: [
      ...boot,
      ix('onGestureStarted', fn('started')),
      importSignatures,
      arm,
      down(150, 288),
      up(150, 288),
    ],
  },
  {
    name: 'a-legacy-stamp-tool-keeps-the-arm',
    covers:
      "A tool enabling the legacy annotation-stamp tag keeps the stamp armed, but it is not the armed-stamp tool, so the handler is not asked and the annotation plugin's stamp placement runs over the field.",
    plugins: FULL({ mode: 'ask' }),
    engine: {
      documents: {
        a: PLACE_DOC({
          responses: [placementAnswer(60, { x: 50, y: 238, width: 200, height: 100 }, 'Stamp1')],
        }),
        lib: LIB(),
      },
      responses: opens('a', 'lib'),
    },
    ...UNSNAPSHOTTED,
    awaitCalls: true,
    steps: [
      ...boot,
      listen('onSignRequested'),
      importSignatures,
      arm,
      ix('registerTool', {
        id: 'legacy-stamp',
        cursor: 'copy',
        enables: { $set: ['annotation-stamp'] },
      }),
      ix('activateTool', 'legacy-stamp'),
      anno('isArmed'),
      down(150, 288),
      up(150, 288),
    ],
  },
  {
    name: 'a-mark-that-fails-to-land',
    covers: 'A placement the handler started that rejects is reported.',
    plugins: FULL(),
    engine: {
      documents: { a: PLACE_DOC({ lacks: ['forms.setSignatureAppearance'] }), lib: LIB() },
      responses: opens('a', 'lib'),
    },
    ...UNSNAPSHOTTED,
    awaitCalls: true,
    steps: [...boot, importSignatures, arm, down(150, 288), up(150, 288)],
  },
  {
    name: 'no-handler-without-the-hub-and-the-stamp-plugin',
    covers:
      'Without the stamp plugin no handler is registered, so an armed stamp over a field stays a stamp placement.',
    plugins: [
      { factory: 'interaction' },
      { factory: 'annotation-live' },
      { factory: 'signature-annotation' },
      { factory: 'form-current' },
      { factory: 'signature', config: { mode: 'ask' } },
    ],
    engine: {
      documents: {
        a: PLACE_DOC({
          responses: [placementAnswer(60, { x: 100, y: 263, width: 100, height: 50 })],
        }),
      },
    },
    ...UNSNAPSHOTTED,
    steps: [
      ...boot,
      listen('onSignRequested'),
      anno('arm', { source: PNG }),
      down(150, 288),
      up(150, 288),
    ],
  },
];

// ── image fields (#1178, #1180, #1182) ────────────────────────────────────────

/** Field 3 is an image field (a push button that takes an image); 1, 2 and 4 as `FIELDS`. */
const PHOTO = pushbutton(3, 'Photo', { takesImage: true });
const IMAGE_FIELDS = [FIELDS[0]!, FIELDS[1]!, PHOTO, FIELDS[3]!];
const PHOTO_FILLED = { ...PHOTO, hasImage: true } as FormField;
const imageAnswer: ResponseSpec = {
  path: 'apply',
  times: 1,
  value: {
    items: [
      {
        type: 'forms.setButtonImage',
        field: PHOTO_FILLED,
        widgets: [],
        meta: mutationMeta(1, [PHOTO_FILLED]),
      },
    ],
    meta: mutationMeta(1, [PHOTO_FILLED]),
  },
  events: [
    {
      type: 'forms.updated',
      field: PHOTO_FILLED,
      widgets: [],
      meta: mutationMeta(1, [PHOTO_FILLED]),
      origin: {
        ...LOCAL,
        transaction: { id: mutationMeta(1, [PHOTO_FILLED]).opId, index: 0, count: 1 },
      },
    },
  ],
};
const hover = (x: number, y: number) => ix('dispatchPointer', sample('move', x, y));

const imageFields: ScenarioCase[] = [
  {
    name: 'an-armed-mark-goes-into-an-image-field',
    covers:
      "An armed mark hovered over an image field shows its preview inside the field's border (hoverGhostIn with the box it sits in); over a signed signature field the cursor says no and the preview leaves; pressed over the image field, it disarms and goes in as the picture through the form plugin's setButtonImage, whatever the mode, and fires onFilled; placeMark into a push button that takes no image is invalid-input.",
    plugins: FULL({ mode: 'sign' }),
    engine: {
      documents: {
        a: PLACE_DOC({ fields: IMAGE_FIELDS, responses: [imageAnswer] }),
        lib: LIB(),
      },
      responses: opens('a', 'lib'),
    },
    ...UNSNAPSHOTTED,
    awaitCalls: true,
    steps: [
      ...boot,
      listen('onFilled'),
      importSignatures,
      arm,
      hover(150, 388),
      {
        op: 'call',
        target: { token: 'annotation', doc: 'a' },
        method: 'getImageGhost',
        args: [pr(1)],
      },
      hover(150, 488),
      ix('getCursor'),
      hover(500, 700),
      down(150, 388),
      up(150, 388),
      ix('getActiveToolId'),
      sig('placeMark', { assetId: 'stamp-lib-0-1:Stamp1' }, { field: ref(2) }),
    ],
  },
];

// ── the unit-test shapes ──────────────────────────────────────────────────────

const shapes: ScenarioCase[] = [
  {
    name: 'the-connected-controller-loads-its-mirror',
    covers: 'The current controller loads its mirror on connect and folds engine facts.',
    plugins: FORM_SIG({ shape: 'controller' }),
    engine: { documents: { a: docOf() } },
    snapshot: ['signature::a'],
    steps: [
      ...boot,
      sig('getStatus'),
      emit({ type: 'signatures.prepared', signingId: 's-1', field: ref(2) }),
      sig('getPending'),
      sig('refresh'),
    ],
  },
  {
    name: 'the-controller-shape',
    covers:
      'createSignatureController with no config connects the same way the plugin does, without the armed-mark handler.',
    plugins: STAMP({ assetEngine: 'instance' }, [
      { factory: 'interaction' },
      { factory: 'form-current' },
      { factory: 'signature', config: { shape: 'controller' } },
    ]),
    engine: { documents: { a: docOf({ signatures: [SIG2] }) } },
    snapshot: ['signature::a'],
    steps: [...boot, sig('getStatus'), sig('getMode')],
  },
];

// ── functions ─────────────────────────────────────────────────────────────────

const functions = {
  initialSignatureState: () => initialSignatureState(),
  setVerdicts: model.setVerdicts,
  markVerdictsPending: model.markVerdictsPending,
  markValidationFailed: model.markValidationFailed,
  newlyInvalidated: model.newlyInvalidated,
  setBusy: model.setBusy,
  markRoleOf: (asset: { name: string }) => markRoleOf(asset),
  setTarget: (
    target: Parameters<typeof model.setTarget>[1],
    field: Parameters<typeof model.setTarget>[1],
  ) => {
    const before = { ...initialSignatureState(), target };
    const state = model.setTarget(before, field);
    return { changed: state !== before, state };
  },
  sameRef: (a: never, b: never) => sameRef(a, b),
};

const S0 = initialSignatureState();
/** A verdict as `newlyInvalidated` reads it: the index, the summary and the save prediction. */
const judged = (index: number, summary: string, invalidationPredicted: unknown) => ({
  signature: { index, field: ref(9) },
  summary,
  invalidationPredicted,
});
const VERDICTS = [judged(0, 'valid', false)];
const PENDING = { ...S0, verdictsPending: true };
const FAILED = { ...S0, validationFailed: true };
const functionCases: FunctionCase[] = [
  { name: 'initial-state', fn: 'initialSignatureState', args: [] },
  { name: 'set-verdicts', fn: 'setVerdicts', args: [S0, [], null] },
  {
    name: 'set-verdicts-clears-flags',
    fn: 'setVerdicts',
    args: [
      { ...S0, verdictsPending: true, validationFailed: true },
      VERDICTS,
      { summary: 'valid' },
    ],
  },
  { name: 'set-verdicts-unchanged', fn: 'setVerdicts', args: [S0, null, null] },
  { name: 'mark-verdicts-pending', fn: 'markVerdictsPending', args: [S0] },
  { name: 'mark-verdicts-pending-already-pending', fn: 'markVerdictsPending', args: [PENDING] },
  { name: 'mark-verdicts-pending-after-a-failure', fn: 'markVerdictsPending', args: [FAILED] },
  { name: 'mark-validation-failed', fn: 'markValidationFailed', args: [S0] },
  {
    name: 'mark-validation-failed-with-current-verdicts',
    fn: 'markValidationFailed',
    args: [{ ...S0, verdicts: VERDICTS }],
  },
  {
    name: 'mark-validation-failed-with-pending-verdicts',
    fn: 'markValidationFailed',
    args: [{ ...S0, verdicts: VERDICTS, verdictsPending: true }],
  },
  {
    name: 'newly-invalidated-predicted',
    fn: 'newlyInvalidated',
    args: [null, [judged(0, 'invalid', true), judged(1, 'invalid', false)]],
  },
  {
    name: 'newly-invalidated-once-per-edge',
    fn: 'newlyInvalidated',
    args: [
      [judged(0, 'valid', false), judged(1, 'invalid', true)],
      [judged(0, 'invalid', true), judged(1, 'invalid', true)],
    ],
  },
  {
    name: 'newly-invalidated-truthy-prediction',
    fn: 'newlyInvalidated',
    args: [null, [judged(0, 'invalid', 1), judged(1, 'invalid', 0), judged(2, 'invalid', null)]],
  },
  { name: 'set-target', fn: 'setTarget', args: [null, ref(2)] },
  { name: 'set-busy', fn: 'setBusy', args: [S0, true] },
  { name: 'mark-role-initials', fn: 'markRoleOf', args: [{ name: 'initials' }] },
  { name: 'mark-role-signature', fn: 'markRoleOf', args: [{ name: 'anything' }] },
  { name: 'is-target-none', fn: 'setTarget', args: [null, ref(1)] },
  { name: 'is-target-same', fn: 'setTarget', args: [ref(1), ref(1)] },
  { name: 'is-target-other', fn: 'setTarget', args: [ref(1), ref(2)] },
  { name: 'same-ref-numbers', fn: 'sameRef', args: [ref(1), ref(1)] },
  { name: 'same-ref-names', fn: 'sameRef', args: [fqn('a'), fqn('b')] },
  { name: 'same-ref-mixed', fn: 'sameRef', args: [fqn('a'), ref(1)] },
];

// ── reveal: the stage goes to a signature field's box ─────────────────────────

const REVEAL = 'packages/plugin/signature/test/reveal.integration.test.ts';
/** Sig1's box is on page 2, Sig2's has no size, and Sig4's is on no page. */
const REVEAL_ROWS = [
  { ...WIDGETS[0]!, page: { kind: 'objectNumber' as const, objectNumber: 2 } },
  { ...WIDGETS[1]!, rect: { x: 0, y: 0, width: 0, height: 0 } },
];
const REVEAL_BOX = currentFormWidget(101, { kind: 'objectNumber', objectNumber: 2 });
const STAGE = { factory: 'stage', config: { viewUnitsPerPoint: 1 } };
const revealDoc = docOf({
  signatures: [{ ...SIG1, widget: REVEAL_BOX }, SIG2, { ...dto(2, 4, 'Sig4'), widget: null }],
  responses: [
    list(
      formSnapshot(
        [sigField(1, 'Sig1', { widgets: [REVEAL_BOX] }), sigField(2, 'Sig2'), sigField(4, 'Sig4')],
        REVEAL_ROWS,
      ),
    ),
  ],
});
const camera = stageStep('stage', 'a', 'getCamera', []);
const reveal = (field: unknown): Step => sig('reveal', field);
const goBack: Step[] = [
  stageStep('stage', 'a', 'goToPage', [0, { behavior: 'instant' }]),
  advance(400),
];
const revealing: ScenarioCase[] = [
  {
    name: 'reveal-takes-the-stage-to-the-box',
    covers: `${REVEAL}: 'takes the stage to the field’s box, named by its name, its ref or its box'. It goes there smoothly, the box a third down the view.`,
    plugins: [...FORM_SIG(), STAGE],
    clock: { frames: true },
    engine: { documents: { a: revealDoc } },
    ...UNSNAPSHOTTED,
    steps: [
      ...boot,
      stageStep('stage', 'a', 'setViewportSize', [{ width: 300, height: 200 }]),
      camera,
      ...[fqn('Sig1'), ref(1), REVEAL_BOX].flatMap((field) => [
        reveal(field),
        stageStep('stage', 'a', 'isMoving', []),
        advance(400),
        camera,
        ...goBack,
      ]),
    ],
  },
  {
    name: 'reveal-leaves-the-stage-alone',
    covers: `${REVEAL}: 'leaves the stage alone for a field that shows nowhere, and for none'.`,
    plugins: [...FORM_SIG(), STAGE],
    clock: { frames: true },
    engine: { documents: { a: revealDoc } },
    ...UNSNAPSHOTTED,
    steps: [
      ...boot,
      stageStep('stage', 'a', 'setViewportSize', [{ width: 300, height: 200 }]),
      camera,
      reveal(ref(2)),
      reveal(ref(4)),
      reveal(fqn('no such field')),
      stageStep('stage', 'a', 'isMoving', []),
      advance(400),
      camera,
    ],
  },
  {
    name: 'reveal-without-a-stage',
    covers: `${REVEAL}: 'does nothing without the stage plugin'.`,
    plugins: FORM_SIG(),
    engine: { documents: { a: revealDoc } },
    ...UNSNAPSHOTTED,
    steps: [...boot, reveal(fqn('Sig1'))],
  },
];

export const suites: Suite[] = [
  {
    kind: 'scenario',
    file: 'plugins/signature.json',
    describes:
      'packages/plugin/signature: reads, hydration and validation, document events, fills, the sign-here target, one-shot and two-phase signing, the destination rule and the armed mark.',
    cases: [
      ...reads,
      ...hydration,
      ...events,
      ...trustChanges,
      ...fills,
      ...signing,
      ...finishing,
      ...placement,
      ...armed,
      ...imageFields,
      ...shapes,
    ],
  },
  {
    kind: 'function',
    file: 'plugins/signature-functions.json',
    describes:
      'packages/plugin/signature: session transitions, pending and failed checks, newlyInvalidated, the blank page, markRoleOf, setTarget and sameFieldRef.',
    functions,
    cases: functionCases,
  },
  {
    kind: 'scenario',
    file: 'plugins/signature-reveal.json',
    describes: "packages/plugin/signature: reveal() takes the stage to a signature field's box.",
    cases: revealing,
  },
];
