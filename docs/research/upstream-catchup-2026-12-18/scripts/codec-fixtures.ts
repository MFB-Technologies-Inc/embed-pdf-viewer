/**
 * CU-C3c codec round trip, the TypeScript side, extended from the 12-14
 * catch-up's CU-C5 script to versioned answers and snapshots. Run in the dev
 * container by codec-round-trip.sh, never on the host.
 *
 *   codec-fixtures.ts write <dir>   writes what upstream's codec writes
 *   codec-fixtures.ts check <dir> <rust-dir>
 *                                  reads each text the Rust codec wrote,
 *                                  writes it again with upstream's codec,
 *                                  and compares both with the fixture
 *
 * The fixtures: a change; an answer with resources; an answer that leaves
 * out the bytes its submission holds; an in-memory snapshot as the JSON of
 * its base and records, checked by assertSyncInput; a snapshot as
 * stringifySyncSnapshot writes it, bytes included; a change whose base
 * names its fields out of order; and a change whose
 * data holds 2,000 doubles that each take 17 significant digits, which a
 * JSON reader without correct rounding reads one unit off in the last place
 * (CU-C5 fix round 1).
 */
import { readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import { join } from 'node:path';

import {
  assertSyncInput,
  parseSyncAnswer,
  parseSyncChange,
  parseSyncSnapshot,
  stringifySyncAnswer,
  stringifySyncChange,
  stringifySyncSnapshot,
} from '../../../../packages/engine/core/src/sync/codec';
import { resourceIdOf } from '../../../../packages/engine/core/src/transfer/bundle';
import {
  SYNC_ANSWER_FORMAT,
  SYNC_ANSWER_VERSION,
  SYNC_CHANGE_FORMAT,
  SYNC_CHANGE_VERSION,
  type SyncAnswer,
  type SyncChange,
  type SyncRecord,
  type SyncSnapshot,
} from '../../../../packages/engine/core/src/sync/types';

const page = { kind: 'objectNumber', objectNumber: 3 } as const;
const DRAWING = new Uint8Array([1, 2, 3, 4, 5]);
const STAMP = new Uint8Array(Array.from({ length: 70 }, (_, at) => (at * 37) % 256));
const BASE = {
  sha256: 'a'.repeat(64),
  sizeBytes: 123456,
  layerSha256: 'b'.repeat(64),
};

async function inputs() {
  const drawing = await resourceIdOf(DRAWING);
  const stamp = await resourceIdOf(STAMP);
  const records: SyncRecord[] = [
    {
      type: 'annotation',
      key: { kind: 'named', page, name: 'stamp' },
      rev: { n: 3, session: 's' },
      data: {
        subtype: 'stamp',
        page,
        nm: 'stamp',
        reply: null,
        contents: 'approved',
      } as never,
      resources: { appearance: drawing, file: stamp },
    },
    {
      type: 'annotation',
      key: { kind: 'base', ref: { kind: 'baseIndex', page, baseIndex: 0 } },
      rev: { n: 9007199254740991, session: 'dévice-✓' },
      data: null,
      owner: { author: 'Ann', userId: 'ann', createdBy: 'ann', groupId: null },
      resources: {},
    },
    {
      type: 'annotation',
      key: { kind: 'base', ref: { kind: 'objectNumber', page, objectNumber: 12 } },
      rev: { n: 1, session: 'z' },
      data: {
        subtype: 'square',
        page,
        rect: { x: 0.1, y: 1.5, width: 1e21, height: 1e-7 },
        contents: 'é ✓ 😀 \u0001\t\n"\\ </script>    \u007f',
        numbers: [0, -0, 5e-324, 2 ** 53, 123456789012345680000, -1.25e-10, 1e300, 0.000001],
        nested: { b: [null, true, false, [], {}], a: '' },
        '': 'empty key',
        zeta: 1,
        alpha: 2,
      } as never,
      resources: {},
    },
  ];
  const change: SyncChange = {
    format: SYNC_CHANGE_FORMAT,
    version: SYNC_CHANGE_VERSION,
    base: BASE,
    opId: 'op-1',
    records,
    resources: { [drawing]: DRAWING, [stamp]: STAMP },
  };
  // An answer's row must be one the server can confirm: a stamp takes its
  // appearance and no file.
  const confirmed: SyncRecord = { ...records[0]!, resources: { appearance: drawing } };
  // The order parseSyncAnswer gives, so upstream writes its own text again.
  const envelope = {
    format: SYNC_ANSWER_FORMAT,
    version: SYNC_ANSWER_VERSION,
    base: BASE,
    submissionId: 'submission-1',
  } as const;
  const answer: SyncAnswer = {
    ...envelope,
    records: [confirmed, records[1]!, records[2]!],
    none: [
      { kind: 'named', page, name: 'gone' },
      { kind: 'base', ref: { kind: 'objectNumber', page, objectNumber: 7 } },
    ],
    resources: { [drawing]: DRAWING },
  };
  // The submission holds the stamp's bytes, so the answer leaves them out.
  const bare: SyncAnswer = { ...envelope, records: [confirmed, records[1]!], none: [], resources: {} };
  const snapshot = { base: { sha256: BASE.sha256, sizeBytes: 0 }, records: [records[1]!, records[2]!] };
  const snapshotText: SyncSnapshot = { base: BASE, records, resources: change.resources };
  const reordered: SyncChange = {
    ...change,
    base: { layerSha256: BASE.layerSha256, sizeBytes: BASE.sizeBytes, sha256: BASE.sha256 } as never,
  };
  return { change, answer, bare, snapshot, snapshotText, reordered };
}

/** mulberry32, as the gate's `Random`, so the doubles are the same every run. */
function mulberry32(seed: number): () => number {
  let value = seed >>> 0;
  return () => {
    value = (value + 0x6d2b79f5) >>> 0;
    let mixed = value;
    mixed = Math.imul(mixed ^ (mixed >>> 15), mixed | 1);
    mixed ^= mixed + Math.imul(mixed ^ (mixed >>> 7), mixed | 61);
    return (mixed ^ (mixed >>> 14)) >>> 0;
  };
}

/** `count` doubles whose shortest form has 17 significant digits, across scales. */
function seventeenDigitDoubles(count: number): number[] {
  const next = mulberry32(20261214);
  const scales = [1e-300, 1e-20, 1e-5, 1, 1e3, 1e15, 1e22, 1e100, 1e300];
  const doubles: number[] = [];
  while (doubles.length < count) {
    const unit = (next() * 2 ** 21 + (next() >>> 11)) / 2 ** 53;
    const value = unit * scales[doubles.length % scales.length]! * (next() % 2 ? -1 : 1);
    const digits = String(Math.abs(value))
      .replace(/e.*$/, '')
      .replace('.', '')
      .replace(/^0+/, '');
    if (digits.length === 17 && Number.isFinite(value)) doubles.push(value);
  }
  return doubles;
}

async function fixtures(): Promise<Record<string, string>> {
  const { change, answer, bare, snapshot, snapshotText, reordered } = await inputs();
  assertSyncInput({ ...snapshot, resources: {} });
  return {
    'change.json': stringifySyncChange(change),
    'answer.json': stringifySyncAnswer(answer),
    'answer-bare.json': stringifySyncAnswer(bare),
    'snapshot.json': JSON.stringify(snapshot),
    'snapshot-text.json': stringifySyncSnapshot(snapshotText),
    'change-base-reordered.json': stringifySyncChange(reordered),
    'change-doubles.json': stringifySyncChange({
      ...change,
      records: [
        {
          ...change.records[2]!,
          data: { subtype: 'ink', page, doubles: seventeenDigitDoubles(2000) } as never,
        },
      ],
      resources: {},
    }),
  };
}

/** What upstream writes again for a text: parse, then stringify. */
async function again(name: string, text: string): Promise<string> {
  if (name.startsWith('change')) return stringifySyncChange(await parseSyncChange(text));
  if (name.startsWith('answer')) return stringifySyncAnswer(await parseSyncAnswer(text));
  if (name === 'snapshot-text.json') return stringifySyncSnapshot(await parseSyncSnapshot(text));
  const value = JSON.parse(text);
  assertSyncInput({ ...value, resources: {} });
  return JSON.stringify(value);
}

async function main(): Promise<number> {
  const [mode, dir, rustDir] = process.argv.slice(2);
  if (mode === 'write' && dir) {
    mkdirSync(dir, { recursive: true });
    for (const [name, text] of Object.entries(await fixtures())) {
      writeFileSync(join(dir, name), text);
      // Upstream reads its own text back to the same bytes.
      if ((await again(name, text)) !== text) {
        console.error(`${name}: upstream does not write its own text again`);
        return 1;
      }
      console.log(`wrote ${name} (${text.length} characters)`);
    }
    return 0;
  }
  if (mode === 'check' && dir && rustDir) {
    let failed = 0;
    for (const name of Object.keys(await fixtures())) {
      const fixture = readFileSync(join(dir, name), 'utf8');
      const rust = readFileSync(join(rustDir, name), 'utf8');
      const upstream = await again(name, rust);
      const same = rust === fixture;
      const read = upstream === rust;
      console.log(
        `${name}\trust-equals-upstream=${same}\tupstream-reads-rust-to-same-bytes=${read}`,
      );
      if (!read) failed += 1;
      if (!same && name !== 'change-base-reordered.json') failed += 1;
    }
    return failed === 0 ? 0 : 1;
  }
  console.error('usage: codec-fixtures.ts write <dir> | check <dir> <rust-dir>');
  return 2;
}

main().then(
  (code) => process.exit(code),
  (error) => {
    console.error(error);
    process.exit(1);
  },
);
