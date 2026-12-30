/**
 * What the holder of a key states inside a signature (`cms/claims.ts`, upstream #1285), and the
 * strict reader of DER that checks what is stated (`cms/der.ts`). The function cases are upstream's
 * `cms/claims.test.ts` and the reader's part of `der-encoding.test.ts`; the scenario cases put
 * claims through `buildDetachedCms()` and `sign()`.
 */
import { buildDetachedCms } from '../../../../packages/core/signature/src/cms/build';
import {
  claimedBytes,
  claimedBytesOf,
  claimedEmailAddress,
  claimedText,
  claimedTextOf,
  claimsAttributeDer,
  readClaims,
  type ClaimedAttribute,
} from '../../../../packages/core/signature/src/cms/claims';
import { derProblem } from '../../../../packages/core/signature/src/cms/der';
import { parseDetachedCms } from '../../../../packages/core/signature/src/cms/parse';
import {
  addUnsignedAttribute,
  encodeElement,
} from '../../../../packages/core/signature/src/cms/splice';

import type { ScenarioCase, Step } from '../scenario';
import type { FunctionCase, Suite } from '../vectors';
import {
  $b,
  b64,
  buildInput,
  call,
  completed,
  declaring,
  leafChain,
  prepared,
  rawSignerArg,
  roomDoc,
  roomMeasured,
  scenario,
  signCall,
  signDoc,
  signatureFor,
  unasked,
} from './signature-core';

const UUID_OID = '2.25.329800735698586629295641978511506172918';
const EXAMPLE_OID = '1.3.6.1.4.1.32473.1';
const EMAIL = 'marcus@example.com';
const DIGEST = new Uint8Array(32).map((_, i) => (i * 7 + 3) & 0xff);
const fingerprint = new Uint8Array(32).map((_, i) => i);
const unhex = (hex: string) => new Uint8Array(Buffer.from(hex, 'hex'));
const hexArg = (hex: string) => $b(b64(unhex(hex)));
const claimArg = ({ oid, values }: ClaimedAttribute) => ({
  oid,
  values: values.map((value) => $b(b64(value))),
});
const claimOf = (oid: string, ...values: string[]) => ({ oid, values: values.map(hexArg) });

// ── function cases ───────────────────────────────────────────────────────────

const functions = {
  claimedEmailAddress: (email: string) => claimedEmailAddress(email),
  claimedText: (oid: string, text: string) => claimedText(oid, text),
  claimedBytes: (oid: string, bytes: Uint8Array) => claimedBytes(oid, bytes),
  claimedTextOf: (claim: ClaimedAttribute) => claimedTextOf(claim),
  claimedBytesOf: (claim: ClaimedAttribute) => claimedBytesOf(claim),
  claimsAttributeDer: (claims?: ClaimedAttribute[]) => claimsAttributeDer(claims),
  readClaims: (attributes: Uint8Array[][]) => readClaims(attributes),
  derProblem: (der: Uint8Array) => derProblem(der),
  parseDetachedCms: (cms: Uint8Array) => parseDetachedCms(cms),
};
type Fn = keyof typeof functions;
const fnCase = (name: string, fn: Fn, covers: string, ...args: unknown[]): FunctionCase => ({
  name,
  fn,
  covers,
  args,
});

/** The CMS the fixture key makes over `DIGEST` when it states `claims`. */
const cmsWith = async (claims?: ClaimedAttribute[]) =>
  buildDetachedCms({
    digest: DIGEST,
    hash: 'sha256',
    profile: 'cades-b',
    signer: await rawKey(claims),
  });
async function rawKey(claimedAttributes?: ClaimedAttribute[]) {
  const input = {
    key: 'leaf',
    chain: leafChain,
    algorithm: 'RSA-PKCS1-v1_5',
    hash: 'sha256',
    profile: 'cades-b',
    digest: DIGEST,
  } as const;
  const signature = await signatureFor({ ...input, chain: [...leafChain], claimedAttributes });
  return {
    kind: 'raw' as const,
    certificateChain: rawSignerArg(
      leafChain,
      input.algorithm,
      input.hash,
      unasked,
    ).certificateChain.map(({ $bytes }) => new Uint8Array(Buffer.from($bytes, 'base64'))),
    algorithm: input.algorithm,
    hash: input.hash,
    ...(claimedAttributes ? { claimedAttributes } : {}),
    sign: async () => new Uint8Array(Buffer.from(signature, 'base64')),
  };
}

const NOT_AN_OID = [
  '',
  'abc',
  '1',
  '1.',
  '.1.2',
  '1..2',
  '3.1',
  '1.40.1',
  '0.40',
  '1.02.3',
  '1.2.-3',
  '1.2.3 ',
  '2.5.4.x',
];
const AN_OID = [
  '0.0',
  '0.39',
  '1.39.5',
  '2.5.4.20',
  '2.999.1',
  '2.47',
  '2.48',
  UUID_OID,
  EXAMPLE_OID,
];
const LONGEST_OIDS = [`2.47${'.127'.repeat(255)}`, `2.47.${2n ** 1785n - 1n}`];
const NOT_ONE_ELEMENT: [string, string][] = [
  ['no-bytes', ''],
  ['two-elements', '040101040102'],
  ['a-length-past-the-end', '0402'],
  ['a-length-in-the-long-form', '04810101'],
  ['an-indefinite-length', '30800401010000'],
  ['a-boolean-of-01', '010101'],
  ['an-integer-with-a-spare-byte', '02020001'],
  ['a-set-out-of-order', '3106040102040101'],
  ['a-text-built-of-parts', '2c030c0161'],
  ['a-text-that-is-not-utf-8', '0c01ff'],
  ['such-a-text-inside-a-sequence', '30030c01ff'],
  ['an-object-identifier-of-no-bytes', '0600'],
  ['a-time-that-is-not-one', '170141'],
  ['a-type-nobody-checks', '140141'],
];

const element = (tag: number, ...content: string[]) =>
  Buffer.from(encodeElement(tag, unhex(content.join('')))).toString('hex');
const claim = (oid: string, ...values: string[]) => element(0x30, oid, element(0x31, ...values));
const list = (...claims: string[]) => element(0xa0, element(0x30, ...claims));
const stated = claim('06022a03', '0c0161');
const other = claim('06022a03', '0c0162');
const one = element(0x30, list(stated));
const UNREADABLE: [string, string][] = [
  ['a-value-that-is-no-sequence', '0c0161'],
  ['two-lists', element(0x30, list(stated), list(stated))],
  ['a-list-that-is-no-sequence', element(0x30, element(0xa0, '0c0161'))],
  ['a-claim-that-is-no-sequence', element(0x30, list('0c0161'))],
  ['a-claim-with-no-value', element(0x30, list(claim('06022a03')))],
  [
    'a-claim-with-a-third-member',
    element(0x30, list(element(0x30, '06022a03', '31030c0161', '0500'))),
  ],
  ['a-claim-with-no-kind', element(0x30, list(element(0x30, '0c0161', '31030c0161')))],
  ['an-object-identifier-cut-short', element(0x30, list(claim('06022a83', '0c0161')))],
  ['an-object-identifier-with-a-spare-byte', element(0x30, list(claim('06032a8003', '0c0161')))],
  [
    'an-object-identifier-larger-than-any-real-one',
    element(0x30, list(claim(element(0x06, 'ff'.repeat(500_000), '7f'), '0c0161'))),
  ],
];

const TEXTS: [string, string[]][] = [
  ['a-printable-text', ['13022b31']],
  ['a-bmp-text', ['1e0400480069']],
  ['a-bmp-text-with-an-emoji', ['1e04d83dde00']],
  ['a-utf-8-text-that-is-not-utf-8', ['0c01e9']],
  ['an-ia5-text-beyond-ascii', ['1601e9']],
  ['two-texts', ['0c0161', '0c0162']],
  ['no-value', []],
  ['a-value-cut-short', ['0c05']],
  ['a-date', ['170d3236313232323030303030305a']],
  ['bytes', ['040161']],
];

const text = (type: number, value: string) =>
  Buffer.from([type, value.length, ...Buffer.from(value, 'latin1')]).toString('hex');
const DER_TAKES: [string, string][] = [
  ['a-sequence-of-everything', '30110201010101ff0401613106020101020102'],
  ['a-bit-string-of-no-bits', '030100'],
  ['a-bit-string-with-4-unused-bits', '030204f0'],
  ['an-octet-string-of-any-bytes', '0402ff00'],
  ['a-null', '0500'],
  ['an-object-identifier', '06032a8148'],
  ['an-enumerated-value', '0a0101'],
  ['a-utf-8-text', '0c02c3ab'],
  ['a-relative-object-identifier', '0d028148'],
  ['a-bmp-text', '1e020041'],
  ['a-value-under-a-tag-of-its-own', '800141'],
  ['a-numeric-text', text(0x12, '0123 456')],
  ['a-printable-text', text(0x13, "Ada (O'Neil), +1.5/2-3: ok=?")],
  ['a-visible-text', text(0x1a, 'ada@example.com ~')],
  ['an-ia5-text-with-a-tab', text(0x16, 'ada@example.com\t')],
  ...['261222235959Z', '240229000000Z', '500101000000Z'].map((time): [string, string] => [
    `utc-time-${time}`,
    text(0x17, time),
  ]),
  ...['20261222235959Z', '19000228000000Z', '20261222235959.5Z'].map((time): [string, string] => [
    `generalized-time-${time}`,
    text(0x18, time),
  ]),
];
const DER_REFUSES: [string, string][] = [
  ['an-octet-string-made-of-parts', '2403040161'],
  ['an-indefinite-length', '30800201010000'],
  ['a-short-length-in-the-long-form', '04810161'],
  ['a-boolean-of-01', '010101'],
  ['an-integer-with-a-spare-byte', '02020001'],
  ['a-set-out-of-order', '3106020102020101'],
  ['bytes-after-the-value', '04016100'],
  ['a-length-past-the-end', '040261'],
  ['a-bit-string-of-no-bytes', '0300'],
  ['a-bit-string-with-8-unused-bits', '03020800'],
  ['a-bit-string-with-unused-bits-of-nothing', '030101'],
  ['a-bit-string-with-an-unused-bit-that-is-set', '030204ff'],
  ['a-null-with-content', '050100'],
  ['an-integer-of-no-bytes', '0200'],
  ['an-object-identifier-of-no-bytes', '0600'],
  ['an-object-identifier-that-stops-early', '06022a81'],
  ['an-object-identifier-with-a-spare-byte', '06032a8001'],
  ['a-relative-object-identifier-of-no-bytes', '0d00'],
  ['an-enumerated-value-of-no-bytes', '0a00'],
  ['an-enumerated-value-with-a-spare-byte', '0a020001'],
  ['a-text-that-is-not-utf-8', '0c01ff'],
  ['half-of-a-surrogate-pair-in-utf-8', '0c03eda080'],
  ['an-ia5-text-beyond-ascii', '160180'],
  ['a-bmp-text-of-an-odd-number-of-bytes', '1e0141'],
  ['half-of-a-surrogate-pair-in-a-bmp-text', '1e02d800'],
  ['a-bmp-text-with-an-emoji', '1e04d83dde00'],
  ['the-end-of-contents', '0000'],
  ['a-real', '0901ff'],
  ['a-teletex-text', '140141'],
  ['an-external-value-built-of-members', '2803020101'],
  ['a-tag-with-a-spare-byte', '9f802200'],
  ['a-numeric-text-with-a-letter', text(0x12, '12a')],
  ['a-printable-text-with-an-at-sign', text(0x13, 'ada@example.com')],
  ['a-visible-text-with-a-tab', text(0x1a, 'a\tb')],
  ...[
    '',
    'A',
    '2612222359Z',
    '261222235959',
    '261222235959+0100',
    '261322000000Z',
    '260230000000Z',
    '261222240000Z',
    '261222236000Z',
    '261222235960Z',
  ].map((time): [string, string] => [`utc-time-${time || 'empty'}`, text(0x17, time)]),
  ...['19000229000000Z', '20261222235959.50Z', '20261222235959.Z', '261222235959Z'].map(
    (time): [string, string] => [`generalized-time-${time}`, text(0x18, time)],
  ),
];

const plainCms = await cmsWith();
const functionCases: FunctionCase[] = [
  fnCase(
    'email-address',
    'claimedEmailAddress',
    'An address is one IA5String under PKCS #9 emailAddress.',
    EMAIL,
  ),
  fnCase(
    'email-address-longest',
    'claimedEmailAddress',
    'An address of 255 characters is the longest.',
    'x'.repeat(255),
  ),
  ...(
    [
      ['empty', ''],
      ['beyond-ascii', 'zoë@example.com'],
      ['with-a-zero', 'a@b.co\0c'],
      ['too-long', 'x'.repeat(256)],
    ] as const
  ).map(([name, email]) =>
    fnCase(
      `email-address-refused-${name}`,
      'claimedEmailAddress',
      'An address the type cannot hold is InvalidArg for `email`.',
      email,
    ),
  ),
  fnCase(
    'text',
    'claimedText',
    'A text is one UTF8String of the kind named.',
    UUID_OID,
    'Zoë, 財務 \ufeff🖋',
  ),
  fnCase(
    'text-refused-empty',
    'claimedText',
    'An empty text is InvalidArg for `text`.',
    UUID_OID,
    '',
  ),
  fnCase(
    'bytes',
    'claimedBytes',
    'Bytes are one OCTET STRING of the kind named.',
    EXAMPLE_OID,
    $b(b64(fingerprint)),
  ),
  fnCase(
    'bytes-refused-empty',
    'claimedBytes',
    'No bytes is InvalidArg for `bytes`.',
    UUID_OID,
    $b(''),
  ),
  ...NOT_AN_OID.flatMap((oid, index) => [
    fnCase(
      `oid-refused-${index}-text`,
      'claimedText',
      `${JSON.stringify(oid)} is no object identifier.`,
      oid,
      'text',
    ),
    fnCase(
      `oid-refused-${index}-bytes`,
      'claimedBytes',
      `${JSON.stringify(oid)} is no object identifier.`,
      oid,
      hexArg('040101'),
    ),
    fnCase(
      `oid-refused-${index}-claims`,
      'claimsAttributeDer',
      `${JSON.stringify(oid)} is no object identifier, at its place in the list.`,
      [claimOf(oid, '040101')],
    ),
  ]),
  ...AN_OID.map((oid) =>
    fnCase(
      `oid-${oid}`,
      'claimsAttributeDer',
      'An object identifier is encoded in groups of seven bits, whatever its size.',
      [claimOf(oid, '040101')],
    ),
  ),
  ...LONGEST_OIDS.flatMap((oid, index) => [
    fnCase(
      `oid-longest-${index}`,
      'claimsAttributeDer',
      'An object identifier of 256 bytes is the longest one.',
      [claimOf(oid, '040101')],
    ),
    fnCase(`oid-too-long-${index}`, 'claimedText', 'One byte more is refused.', `${oid}.0`, 'text'),
  ]),
  fnCase(
    'oid-of-a-million-digits',
    'claimedText',
    'A text too long to be one is refused before it is read as a number.',
    `2.25.${'9'.repeat(1_000_000)}`,
    'text',
  ),

  fnCase('claims-email', 'claimsAttributeDer', 'An email address, 54 bytes.', [
    claimArg(claimedEmailAddress(EMAIL)),
  ]),
  fnCase(
    'claims-email-and-fingerprint',
    'claimsAttributeDer',
    'An email address and a fingerprint.',
    [claimArg(claimedEmailAddress(EMAIL)), claimArg(claimedBytes(EXAMPLE_OID, fingerprint))],
  ),
  fnCase(
    'claims-keep-their-order',
    'claimsAttributeDer',
    'Claims keep their order, and the values of one go in the order of a set.',
    [claimOf(UUID_OID, '040102', '040101'), claimArg(claimedText(EXAMPLE_OID, 'Finance'))],
  ),
  fnCase('claims-none', 'claimsAttributeDer', 'No claims is no attribute.', { $undefined: true }),
  fnCase('claims-empty', 'claimsAttributeDer', 'An empty list is no attribute.', []),
  fnCase(
    'claims-one-kind-twice',
    'claimsAttributeDer',
    'One kind stated twice is refused at the second.',
    [claimArg(claimedText(UUID_OID, 'Finance')), claimArg(claimedText(UUID_OID, 'Finance'))],
  ),
  fnCase('claims-a-kind-with-no-value', 'claimsAttributeDer', 'A kind with no value is refused.', [
    claimOf(UUID_OID),
  ]),
  ...NOT_ONE_ELEMENT.map(([name, hex]) =>
    fnCase(
      `claims-refuse-${name}`,
      'claimsAttributeDer',
      'A value that is not one DER element is refused, at its place in the list.',
      [claimOf(UUID_OID, '040101', hex)],
    ),
  ),

  ...TEXTS.flatMap(([name, values]) => [
    fnCase(
      `text-of-${name}`,
      'claimedTextOf',
      'A claim is one text, or null.',
      claimOf(UUID_OID, ...values),
    ),
    fnCase(
      `bytes-of-${name}`,
      'claimedBytesOf',
      'A claim is one value of bytes, or null.',
      claimOf(UUID_OID, ...values),
    ),
  ]),

  fnCase('read-no-attribute', 'readClaims', 'No attribute states nothing.', []),
  fnCase('read-one', 'readClaims', 'One claim is read.', [[hexArg(one)]]),
  fnCase(
    'read-certified-only',
    'readClaims',
    'A signature that states only what an authority certified states no claims.',
    [[hexArg(element(0x30, element(0xa1, '3000')))]],
  ),
  fnCase('read-attribute-twice', 'readClaims', 'The attribute twice is `repeated`.', [
    [hexArg(one)],
    [hexArg(element(0x30, list(other)))],
  ]),
  fnCase('read-value-twice', 'readClaims', 'Two values in the attribute is `repeated`.', [
    [hexArg(one), hexArg(element(0x30, list(other)))],
  ]),
  fnCase('read-kind-twice', 'readClaims', 'One kind twice is `repeated`.', [
    [hexArg(element(0x30, list(stated, other)))],
  ]),
  fnCase(
    'read-attribute-with-no-value',
    'readClaims',
    'An attribute with no value is `unreadable`.',
    [[]],
  ),
  ...UNREADABLE.map(([name, hex]) =>
    fnCase(
      `read-unreadable-${name}`,
      'readClaims',
      'What is not written as the standard says is `unreadable`.',
      [[hexArg(hex)]],
    ),
  ),

  ...DER_TAKES.map(([name, hex]) =>
    fnCase(`der-takes-${name}`, 'derProblem', 'The strict reader takes DER.', hexArg(hex)),
  ),
  ...DER_REFUSES.map(([name, hex]) =>
    fnCase(
      `der-refuses-${name}`,
      'derProblem',
      'The strict reader says what is not DER.',
      hexArg(hex),
    ),
  ),

  fnCase(
    'parse-claims',
    'parseDetachedCms',
    'A parsed CMS gives back a text, bytes, an address and a kind nobody knows.',
    $b(
      b64(
        await cmsWith([
          claimedText(UUID_OID, 'Zoë, 財務 \ufeff🖋'),
          claimedBytes(EXAMPLE_OID, fingerprint),
          claimedEmailAddress(EMAIL),
          { oid: '2.999.7', values: [unhex('30060101ff020105')] },
        ]),
      ),
    ),
  ),
  fnCase(
    'parse-no-claims',
    'parseDetachedCms',
    'A CMS that states nothing has no claims and no problem.',
    $b(b64(plainCms)),
  ),
  fnCase(
    'parse-claims-among-the-unsigned',
    'parseDetachedCms',
    'Claims among the unsigned attributes are not read.',
    $b(
      b64(
        addUnsignedAttribute(
          plainCms,
          claimsAttributeDer([claimedEmailAddress('eve@example.com')])!,
        ),
      ),
    ),
  ),
];

// ── scenario cases ───────────────────────────────────────────────────────────

const facts = [
  claimedEmailAddress(EMAIL),
  claimedText(UUID_OID, 'Finance'),
  claimedBytes(EXAMPLE_OID, new Uint8Array(32).fill(7)),
];
const stating = async (claims: ClaimedAttribute[], answer?: unknown) => ({
  ...rawSignerArg(
    leafChain,
    'RSA-PKCS1-v1_5',
    'sha256',
    answer ?? {
      resolves: $b(
        await signatureFor({
          key: 'leaf',
          chain: leafChain,
          algorithm: 'RSA-PKCS1-v1_5',
          hash: 'sha256',
          profile: 'cades-b',
          digest: DIGEST,
          claimedAttributes: claims,
        }),
      ),
    },
  ),
  claimedAttributes: claims.map(claimArg),
});
const build = async (claims: ClaimedAttribute[]): Promise<Step> =>
  call('buildDetachedCms', await buildInput({ claimedAttributes: claims }));
/** A key stating `claims` that is never to be asked for its signature. */
const refusedKey = (claims: ClaimedAttribute[]) => stating(claims, unasked);
const RECORD = claimedBytes(EXAMPLE_OID, new Uint8Array(20_000).fill(1));
const finance = claimedText(UUID_OID, 'Finance');
const longest = roomMeasured(leafChain, 'RSA-PKCS1-v1_5', 256, 'cades-b', facts);

const scenarioCases: ScenarioCase[] = [
  scenario(
    'build-claims-email',
    'The key is given bytes that hold the claims, and the CMS holds what it signed.',
    [await build([claimedEmailAddress(EMAIL)])],
  ),
  scenario('build-claims-facts', 'An address, a text and bytes in one signature.', [
    await build(facts),
  ]),
  scenario(
    'build-claims-in-their-place',
    'The attribute goes where the order of a set puts it, by its length.',
    await Promise.all(
      [6, 18, 110, 122, 200, 255].map((length) =>
        build([claimedEmailAddress(`${'x'.repeat(length - 5)}@a.co`)]),
      ),
    ),
  ),
  scenario('build-claims-empty', 'An empty list writes no attribute.', [await build([])]),
  scenario(
    'build-claims-pkcs7',
    'A signature that is not CAdES has no place for claims; an empty list is none.',
    [
      call('buildDetachedCms', {
        ...(await buildInput({ profile: 'pkcs7' })),
        signer: await refusedKey([finance]),
      }),
      call('buildDetachedCms', {
        ...(await buildInput({ profile: 'pkcs7' })),
        signer: await refusedKey([]),
      }),
    ],
  ),
  scenario(
    'build-claims-refused',
    'Claims that cannot be written are refused before the key is asked.',
    [
      call('buildDetachedCms', {
        ...(await buildInput({})),
        signer: await refusedKey([finance, finance]),
      }),
    ],
  ),
  scenario(
    'sign-claims',
    'sign() states what the key claims, and the gate takes it.',
    [signCall({ signer: await stating(facts) })],
    signDoc([
      { path: 'signatures.prepare', value: prepared() },
      { path: 'signatures.complete', value: completed },
    ]),
  ),
  scenario(
    'sign-claims-refused-before-prepare',
    'Claims a key cannot state are refused before anything is prepared, and before the key is asked: one twice, the PKCS#7 sub-filter, a CMS key.',
    [
      signCall({ signer: await refusedKey([finance, finance]) }),
      signCall({ subFilter: 'adbe.pkcs7.detached', signer: await refusedKey([finance]) }),
      signCall({ signer: { ...declaring('cms.sign'), claimedAttributes: [claimArg(finance)] } }),
    ],
    roomDoc(),
  ),
  scenario(
    'sign-cms-key-empty-claims',
    'A CMS key with an empty list claims nothing.',
    [signCall({ signer: { ...declaring('cms.sign'), claimedAttributes: [] } })],
    roomDoc(),
  ),
  scenario(
    'sign-claims-rfc3161',
    'A raw key asked for an ETSI.RFC3161 signature has its claims left alone.',
    [signCall({ subFilter: 'ETSI.RFC3161', signer: await refusedKey([finance, finance]) })],
    roomDoc(),
  ),
  scenario(
    'room-claims',
    'Claims are counted in the room reserved: 20,000 bytes of them, and a room a byte short of the measured one.',
    [
      signCall({ signer: await refusedKey([RECORD]) }),
      signCall({ signer: await refusedKey([RECORD]), timestampAuthority: declaring('tsa.sign') }),
      signCall({ signer: await refusedKey(facts), contentsSizeBytes: longest - 1 }),
      signCall({ signer: await refusedKey(facts), contentsSizeBytes: longest }),
    ],
    roomDoc(),
  ),
];

export const suites: Suite[] = [
  {
    kind: 'function',
    file: 'core/signature-claims.json',
    describes:
      'packages/core/signature: what the holder of a key states, written and read back, and the strict reader of DER.',
    functions,
    cases: functionCases,
  },
  {
    kind: 'scenario',
    file: 'core/signature-stating.json',
    describes:
      'packages/core/signature: buildDetachedCms() and sign() with a key that states claims.',
    cases: scenarioCases,
  },
];
