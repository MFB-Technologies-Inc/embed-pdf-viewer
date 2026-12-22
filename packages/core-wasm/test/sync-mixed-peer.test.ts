/**
 * Review focus 1, mixed peers: the TypeScript local engine and the Rust
 * engine open the same file, edit it, exchange their records both ways and
 * in reverse order, and end with equal snapshots and equal annotations.
 *
 * The Rust engine is `crates/epdf-node`, the Node addon, driven on its wire
 * the way a worker drives it: this side fills in what the Rust client
 * (`crates/epdf-engine/src/features/sync/client.rs`) would, the envelope, the
 * authority and the change a write's `sync` facts make. Build it first:
 *   cargo build -p epdf-node --release
 * The suite is skipped, saying so, when no addon is built. `EPDF_NODE_ADDON`
 * names one elsewhere.
 */
import { copyFileSync, existsSync, mkdtempSync, readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { afterAll, beforeAll, describe, expect, test } from 'vitest';
import { createLocalEngine } from '@embedpdf/engine';
import type {
  SyncAnswer,
  SyncChange,
  SyncRecord,
  SyncSubmission,
} from '@embedpdf/engine-core/runtime';

const here = dirname(fileURLToPath(import.meta.url));
const repoRoot = resolve(here, '..', '..', '..');
const FIXTURE = resolve(repoRoot, 'packages/engine/main/test/fixtures/hello_world.pdf');

/** `SYNC_CHANGE_FORMAT` and `SYNC_CHANGE_VERSION` (`packages/engine/core/src/sync/types.ts:110-111`). */
const FORMAT = 'embedpdf/sync';
const VERSION = 1;

function addonPath(): string | null {
  const targets = [process.env.CARGO_TARGET_DIR, join(repoRoot, 'target')].filter(
    Boolean,
  ) as string[];
  const candidates = [
    process.env.EPDF_NODE_ADDON,
    ...targets.flatMap((target) => [
      join(target, 'release', 'libepdf_node.so'),
      join(target, 'release', 'libepdf_node.dylib'),
      join(target, 'debug', 'libepdf_node.so'),
      join(target, 'debug', 'libepdf_node.dylib'),
    ]),
  ].filter(Boolean) as string[];
  return candidates.find((path) => existsSync(path)) ?? null;
}

interface NativeEngine {
  call(request: string, payloads: Buffer[]): { json: string; payloads: Buffer[] };
  shutdown(): void;
}

type Snapshot = { base: unknown; records: SyncRecord[]; resources: Record<string, Uint8Array> };

const ALL_FLAGS = {
  print: true,
  modifyContents: true,
  copy: true,
  modifyAnnotations: true,
  fillForms: true,
  copyForAccessibility: true,
  assemble: true,
  printHighQuality: true,
};

/** The Rust engine with one document open with sync, as its client drives it. */
class RustPeer {
  private job = 0;
  private op = 0;
  private protection: unknown = null;
  /** The change each of its writes sent, in order. */
  readonly sent: SyncChange[] = [];

  constructor(
    private readonly engine: NativeEngine,
    private readonly docId: string,
    bytes: Uint8Array,
    order: 'client' | 'server' = 'client',
  ) {
    const opened = this.call(
      {
        kind: 'open.fatMem',
        effect: 'open',
        scope: ['*'],
        identity: { user_id: 'rust', display_name: 'Rust' },
        sync: { session: `local:${crypto.randomUUID()}`, order },
      },
      [bytes],
    );
    this.protection = opened.result.protection;
  }

  call(request: Record<string, unknown>, payloads: Uint8Array[] = []) {
    const response = this.engine.call(
      JSON.stringify({ jobId: ++this.job, docId: this.docId, ...request }),
      payloads.map((bytes) => Buffer.from(bytes)),
    );
    const envelope = JSON.parse(response.json);
    if (envelope.error) throw Object.assign(new Error(envelope.error.message), envelope.error);
    return { result: envelope.result, payloads: response.payloads };
  }

  /** The opId of the last write. */
  get lastOpId() {
    return `rust-op-${this.op}`;
  }

  /** A write, as `doc.sync` sends it: its change kept when it sent one. */
  write(request: Record<string, unknown>, payloads: Uint8Array[] = []) {
    const { result, payloads: out } = this.call(
      {
        effect: 'write',
        opId: `rust-op-${++this.op}`,
        authority: {
          identity: { userId: 'rust', displayName: 'Rust', groupId: null },
          grants: { scope: ['*'], permissionFlags: ALL_FLAGS },
          protection: this.protection,
        },
        ...request,
      },
      payloads,
    );
    const facts = result.sync;
    if (facts?.base && facts.records.length > 0) {
      this.sent.push({
        format: FORMAT,
        version: VERSION,
        base: facts.base,
        opId: facts.opId,
        records: facts.records,
        resources: bytesOf(facts.resources ?? {}, out),
      } as SyncChange);
    }
    return result.result;
  }

  apply(change: {
    opId?: string;
    base: unknown;
    records: SyncRecord[];
    resources: Record<string, Uint8Array>;
  }) {
    const named: Record<string, { payload: number }> = {};
    const payloads: Uint8Array[] = [];
    for (const [id, bytes] of Object.entries(change.resources)) {
      named[id] = { payload: payloads.length };
      payloads.push(bytes);
    }
    return this.call(
      {
        kind: 'sync.apply',
        effect: 'write',
        opId: change.opId ?? `rust-apply-${++this.op}`,
        base: change.base,
        records: change.records,
        resources: named,
      },
      payloads,
    ).result;
  }

  /** `pending()`: the submissions waiting for the server, their bytes as arrays. */
  pending(): SyncSubmission[] {
    const { result, payloads } = this.call({ kind: 'sync.pending', effect: 'snapshot' });
    return result.submissions.map(
      ({ submissionId, change }: { submissionId: string; change: SyncChange }) => ({
        submissionId,
        change: {
          ...change,
          resources: bytesOf(
            change.resources as unknown as Record<string, { payload: number }>,
            payloads,
          ),
        },
      }),
    );
  }

  /** `answer(answer)`: the server's answer to one submission; its status. */
  answer(answer: SyncAnswer): string {
    const named: Record<string, { payload: number }> = {};
    const payloads: Uint8Array[] = [];
    for (const [id, bytes] of Object.entries(answer.resources)) {
      named[id] = { payload: payloads.length };
      payloads.push(bytes);
    }
    return this.call(
      {
        kind: 'sync.answer',
        effect: 'write',
        opId: `rust-answer-${++this.op}`,
        answer: { ...answer, resources: named },
      },
      payloads,
    ).result.status;
  }

  snapshot(): Snapshot {
    const { result, payloads } = this.call({ kind: 'sync.snapshot', effect: 'snapshot' });
    return {
      base: result.base,
      records: result.records,
      resources: bytesOf(result.resources, payloads),
    };
  }

  list(page: unknown) {
    return this.call({ kind: 'annotations.list', effect: 'read', pages: [page] }).result
      .annotations;
  }

  refOf(key: unknown) {
    return this.call({
      kind: 'sync.refOf',
      effect: 'read',
      page: (key as { page?: unknown }).page,
      key,
    }).result.ref;
  }
}

function bytesOf(
  named: Record<string, { payload: number }>,
  payloads: Buffer[],
): Record<string, Uint8Array> {
  return Object.fromEntries(
    Object.entries(named).map(([id, { payload }]) => [id, new Uint8Array(payloads[payload]!)]),
  );
}

/** A snapshot in one order, its bytes as arrays: records by key, resources by id. */
function sorted(snapshot: Snapshot) {
  const keyText = (record: SyncRecord) => JSON.stringify(record.key);
  return {
    base: snapshot.base,
    records: [...snapshot.records].sort((a, b) => keyText(a).localeCompare(keyText(b))),
    resources: Object.entries(snapshot.resources)
      .map(([id, bytes]) => [id, Array.from(bytes)] as const)
      .sort(([a], [b]) => a.localeCompare(b)),
  };
}

/** What `answer` returns for a submission the server refused: a refusal settles it too. */
const REFUSED_STATUS = 'settled';

const flush = () => new Promise((done) => setTimeout(done, 0));
const icon = (x: number, y: number) => ({ x, y, width: 20, height: 20 });
/** A 1x1 red PNG (`tinyPng`). */
const PNG = Uint8Array.from(
  Buffer.from(
    'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8DwHwAFBQIAX8jx0gAAAABJRU5ErkJggg==',
    'base64',
  ),
);

/**
 * One server for both peers (`packages/engine/main/test/sync-server.test.ts`'s `Room`): it
 * decides each submission once, confirming its rows with the next revision, or refusing them and
 * answering with the row it has, or none. What it confirms goes to the other peer as rows with
 * the bytes they name.
 */
class Room {
  private readonly rows = new Map<string, SyncRecord>();
  submit({ submissionId, change }: SyncSubmission, accept: boolean) {
    const records: SyncRecord[] = [];
    const none: unknown[] = [];
    for (const row of change.records) {
      const key = JSON.stringify(row.key);
      const previous = this.rows.get(key);
      if (accept) {
        const confirmed = { ...row, rev: { ...row.rev, n: (previous?.rev.n ?? 0) + 1 } };
        this.rows.set(key, confirmed);
        records.push(confirmed);
      } else if (previous) records.push(previous);
      else none.push(row.key);
    }
    const answer = {
      format: 'embedpdf/sync-answer',
      version: 1,
      base: change.base,
      submissionId,
      records,
      none,
      resources: {},
    } as unknown as SyncAnswer;
    const broadcast = accept ? { base: change.base, records, resources: change.resources } : null;
    return { answer, broadcast };
  }
}

const built = addonPath();
if (!built)
  console.warn(
    'sync-mixed-peer: no epdf-node addon built; run `cargo build -p epdf-node --release`',
  );

describe.skipIf(!built)('a TypeScript peer and a Rust peer', () => {
  let native: { Engine: new () => NativeEngine };
  const ts = createLocalEngine({ runtime: { prefer: 'wasm' } });

  beforeAll(() => {
    const staged = join(mkdtempSync(join(tmpdir(), 'epdf-node-')), 'epdf.node');
    copyFileSync(built!, staged);
    native = createRequire(import.meta.url)(staged);
  });
  afterAll(async () => {
    await ts.destroy();
  });

  test('exchange records both ways and in reverse order, and end with equal snapshots', async () => {
    const bytes = new Uint8Array(readFileSync(FIXTURE));
    const engine = new native.Engine();
    const rust = new RustPeer(engine, 'mixed', bytes);
    const doc = await ts.open(
      { kind: 'bytes', id: 'mixed-ts', bytes: bytes.slice() },
      { sync: 'client', scope: ['*'], identity: { userId: 'ts', displayName: 'TS' } },
    );
    try {
      const tsSent: SyncChange[] = [];
      doc.sync.onChange((change) => {
        tsSent.push(change);
      });
      const page = (await doc.pages.list()).pages[0]!.ref;
      const annotations = doc.page(page).annotations;

      // Round one. The TypeScript peer: a note, a reply to it, a stamp with
      // its drawing, and an edit of the note.
      const { annotation: note } = await annotations.create({
        subtype: 'text',
        rect: icon(100, 100),
        contents: 'from ts',
      });
      await annotations.create({
        subtype: 'text',
        rect: icon(100, 140),
        contents: 'reply from ts',
        reply: { to: note.ref },
      });
      await annotations.create(
        { subtype: 'stamp', rect: { x: 200, y: 300, width: 160, height: 80 }, name: 'Approved' },
        { resources: { appearance: PNG } },
      );
      await annotations.update(note.ref, { contents: 'from ts, edited' });
      // The Rust peer: a square, a circle, an edit and a delete.
      const square = rust.write({
        kind: 'annotations.create',
        page,
        draft: {
          subtype: 'square',
          rect: { x: 300, y: 100, width: 40, height: 40 },
          contents: 'from rust',
        },
      }).annotation;
      const circle = rust.write({
        kind: 'annotations.create',
        page,
        draft: { subtype: 'circle', rect: { x: 360, y: 100, width: 40, height: 40 } },
      }).annotation;
      rust.write({
        kind: 'annotations.update',
        ref: square.ref,
        patch: { contents: 'from rust, edited' },
      });
      rust.write({ kind: 'annotations.delete', ref: circle.ref });
      await flush();
      expect(tsSent).toHaveLength(4);
      expect(rust.sent).toHaveLength(4);

      // Each side gets the other's changes last first: the reply before its
      // note, the edit before the create.
      for (const change of [...tsSent].reverse()) rust.apply(change);
      for (const change of [...rust.sent].reverse()) await doc.sync.apply(change);
      expect(sorted(rust.snapshot())).toEqual(sorted(await doc.sync.snapshot()));

      // Round two: both change the same annotations, then exchange in order.
      const tsMark = tsSent.length;
      const rustMark = rust.sent.length;
      const squareOnTs = await doc.sync.refOf(rust.sent[0]!.records[0]!.key);
      expect(squareOnTs).toBeTruthy();
      await annotations.update(squareOnTs!, { contents: 'ts edits the rust square' });
      const noteOnRust = rust.refOf(tsSent[0]!.records[0]!.key);
      expect(noteOnRust).toBeTruthy();
      rust.write({
        kind: 'annotations.update',
        ref: noteOnRust,
        patch: { contents: 'rust edits the ts note' },
      });
      await flush();
      for (const change of tsSent.slice(tsMark)) rust.apply(change);
      for (const change of rust.sent.slice(rustMark)) await doc.sync.apply(change);

      // And each side's whole state, sent as a snapshot, changes nothing.
      rust.apply(await doc.sync.snapshot());
      await doc.sync.apply(rust.snapshot());

      const fromRust = sorted(rust.snapshot());
      const fromTs = sorted(await doc.sync.snapshot());
      expect(fromRust).toEqual(fromTs);
      expect(fromRust.records.length).toBeGreaterThanOrEqual(5);
      expect(fromRust.resources.length).toBe(1);
      // Both show the same annotations, by key.
      const shown = async (
        list: Array<{ ref: unknown; contents?: string | null }>,
        keyOf: (ref: unknown) => Promise<unknown>,
      ) => {
        const rows: Array<[string, string | null]> = [];
        for (const annotation of list) {
          rows.push([JSON.stringify(await keyOf(annotation.ref)), annotation.contents ?? null]);
        }
        return rows.sort(([a], [b]) => a.localeCompare(b));
      };
      const tsShown = await shown((await annotations.list()).annotations, (ref) =>
        doc.sync.keyOf(ref as never),
      );
      const rustShown = await shown(
        rust.list(page),
        async (ref) =>
          rust.call({
            kind: 'sync.keyOf',
            effect: 'read',
            page: (ref as { page: unknown }).page,
            ref,
          }).result.key,
      );
      expect(rustShown).toEqual(tsShown);
    } finally {
      await doc.close();
      engine.shutdown();
    }
  });
});

describe.skipIf(!built)('a TypeScript peer and a Rust peer under one server', () => {
  let native: { Engine: new () => NativeEngine };
  const ts = createLocalEngine({ runtime: { prefer: 'wasm' } });

  beforeAll(() => {
    const staged = join(mkdtempSync(join(tmpdir(), 'epdf-node-')), 'epdf.node');
    copyFileSync(built!, staged);
    native = createRequire(import.meta.url)(staged);
  });
  afterAll(async () => {
    await ts.destroy();
  });

  test('each submits, one server answers both, a refused edit on either side returns, and the snapshots end equal', async () => {
    const bytes = new Uint8Array(readFileSync(FIXTURE));
    const engine = new native.Engine();
    const rust = new RustPeer(engine, 'server', bytes, 'server');
    const doc = await ts.open(
      { kind: 'bytes', id: 'server-ts', bytes: bytes.slice() },
      { sync: 'server', scope: ['*'], identity: { userId: 'ts', displayName: 'TS' } },
    );
    try {
      if (doc.sync.order !== 'server') throw new Error('expected server order');
      const sync = doc.sync;
      const room = new Room();
      const page = (await doc.pages.list()).pages[0]!.ref;
      const annotations = doc.page(page).annotations;

      /** The server takes each peer's waiting submissions, answers them, tells the other peer. */
      const serve = async (refuse: (submission: SyncSubmission) => boolean = () => false) => {
        const statuses: Array<{ peer: 'ts' | 'rust'; refused: boolean; status: string }> = [];
        for (const submission of await sync.pending()) {
          const refused = refuse(submission);
          const { answer, broadcast } = room.submit(submission, !refused);
          statuses.push({ peer: 'ts', refused, status: await sync.answer(answer) });
          if (broadcast) rust.apply(broadcast);
        }
        for (const submission of rust.pending()) {
          const refused = refuse(submission);
          const { answer, broadcast } = room.submit(submission, !refused);
          statuses.push({ peer: 'rust', refused, status: rust.answer(answer) });
          if (broadcast) await sync.apply(broadcast);
        }
        return statuses;
      };
      const touches = (key: unknown) => {
        const text = JSON.stringify(key);
        return ({ change }: SyncSubmission) =>
          change.records.some((record) => JSON.stringify(record.key) === text);
      };
      /** The contents each peer shows for a key: TypeScript's, then Rust's. */
      const bothShow = async (key: unknown) => {
        const ref = rust.refOf(key);
        const onRust = ref
          ? (rust.list(page) as Array<{ ref: unknown; contents?: string | null }>).find(
              (item) => JSON.stringify(item.ref) === JSON.stringify(ref),
            )?.contents
          : undefined;
        return [await contentsOf(key), onRust];
      };
      const contentsOf = async (key: unknown) => {
        const ref = await sync.refOf(key as never);
        if (!ref) return undefined;
        const listed = (await annotations.list()).annotations;
        return listed.find((item) => JSON.stringify(item.ref) === JSON.stringify(ref))?.contents;
      };

      // Round one: the TypeScript peer makes a note and a stamp with its drawing, the Rust peer
      // a square and a circle. The server confirms every one.
      const { annotation: note } = await annotations.create({
        subtype: 'text',
        rect: icon(100, 100),
        contents: 'from ts',
      });
      await annotations.create(
        { subtype: 'stamp', rect: { x: 200, y: 300, width: 160, height: 80 }, name: 'Approved' },
        { resources: { appearance: PNG } },
      );
      rust.write({
        kind: 'annotations.create',
        page,
        draft: {
          subtype: 'square',
          rect: { x: 300, y: 100, width: 40, height: 40 },
          contents: 'from rust',
        },
      });
      rust.write({
        kind: 'annotations.create',
        page,
        draft: { subtype: 'circle', rect: { x: 360, y: 100, width: 40, height: 40 } },
      });
      expect((await sync.pending()).length).toBeGreaterThan(0);
      expect(rust.pending().length).toBeGreaterThan(0);
      const first = await serve();
      expect(first.length).toBeGreaterThanOrEqual(4);
      expect(first.every(({ status }) => status === 'settled')).toBe(true);
      expect(sorted(rust.snapshot())).toEqual(sorted(await sync.snapshot()));

      // Round two: the TypeScript peer edits its note, the server refuses it, and the note goes
      // back to the row the server has. The Rust peer edits the square, which the server takes.
      const noteKey = await sync.keyOf(note.ref);
      const noteEdit = await annotations.update(note.ref, { contents: 'from ts, edited' });
      const squareKey = (rust.snapshot().records as SyncRecord[]).find(
        (record) => (record.data as { subtype?: string } | null)?.subtype === 'square',
      )!.key;
      rust.write({
        kind: 'annotations.update',
        ref: rust.refOf(squareKey),
        patch: { contents: 'from rust, edited' },
      });
      const squareEdit = rust.lastOpId;
      const second = await serve(touches(noteKey));
      expect(second).toEqual([
        { peer: 'ts', refused: true, status: REFUSED_STATUS },
        { peer: 'rust', refused: false, status: 'settled' },
      ]);
      expect(await bothShow(noteKey)).toEqual(['from ts', 'from ts']);
      expect(await bothShow(squareKey)).toEqual(['from rust, edited', 'from rust, edited']);

      // Round two, the other way: the Rust peer edits the square again and the server refuses
      // that edit. The square goes back to the server's row on the Rust peer, and both peers
      // show the same row.
      rust.write({
        kind: 'annotations.update',
        ref: rust.refOf(squareKey),
        patch: { contents: 'from rust, refused' },
      });
      const refusedSquareEdit = rust.lastOpId;
      expect(await bothShow(squareKey)).toEqual(['from rust, edited', 'from rust, refused']);
      const refusedOnRust = await serve(touches(squareKey));
      expect(refusedOnRust).toEqual([{ peer: 'rust', refused: true, status: REFUSED_STATUS }]);
      expect(await bothShow(squareKey)).toEqual(['from rust, edited', 'from rust, edited']);
      expect(sorted(rust.snapshot())).toEqual(sorted(await sync.snapshot()));

      // The undo stack on each refusing side: a refused edit leaves no undo record, so undoing
      // it is skipped, and the edit below it is still the one an undo takes back.
      const tsUndoRefused = await doc.apply({ undoOf: noteEdit.meta.opId });
      expect(tsUndoRefused.items.map((item) => item.type)).toEqual(['skipped']);
      const rustUndoRefused = rust.write({
        kind: 'document.apply',
        change: { undoOf: refusedSquareEdit },
      });
      expect(rustUndoRefused.items.map((item: { type: string }) => item.type)).toEqual(['skipped']);
      expect(await bothShow(squareKey)).toEqual(['from rust, edited', 'from rust, edited']);
      rust.write({ kind: 'document.apply', change: { undoOf: squareEdit } });
      expect(await serve()).toEqual([{ peer: 'rust', refused: false, status: 'settled' }]);
      expect(await bothShow(squareKey)).toEqual(['from rust', 'from rust']);

      // Round three: a create the server refuses is gone again on the peer that made it.
      rust.write({
        kind: 'annotations.create',
        page,
        draft: { subtype: 'square', rect: { x: 420, y: 100, width: 40, height: 40 } },
      });
      const before = rust.list(page).length;
      await serve(() => true);
      expect(rust.list(page).length).toBe(before - 1);

      expect(await sync.pending()).toEqual([]);
      expect(rust.pending()).toEqual([]);
      const fromRust = sorted(rust.snapshot());
      const fromTs = sorted(await sync.snapshot());
      expect(fromRust).toEqual(fromTs);
      expect(fromRust.records.length).toBe(4);
      expect(fromRust.resources.length).toBe(1);
    } finally {
      await doc.close();
      engine.shutdown();
    }
  });
});
