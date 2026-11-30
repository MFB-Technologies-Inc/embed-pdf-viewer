// Measures the TypeScript mirror's turns for the kernel's turn tests.
// usage: tsx turns.mts <repo>
import { pathToFileURL } from 'node:url';

const repo = process.argv[2];
const { createMirror, reload } = await import(
  pathToFileURL(`${repo}/packages/core/main/src/mirror.ts`).href
);

const noChanges = {
  shown: () => [],
  find: () => undefined,
  version: () => 0,
};

function env(listeners: ((e: unknown) => void)[], onCell?: () => void) {
  let value: unknown;
  return {
    doc: {} as never,
    lifetime: new AbortController().signal,
    cell: (_name: string, initial: unknown) => {
      value = initial;
      return {
        live: true,
        read: () => value,
        write: (v: unknown) => {
          value = v;
          onCell?.();
          return true;
        },
        revoke: () => {},
      };
    },
    onDocumentEvent: (l: (e: unknown) => void) => listeners.push(l),
    changes: noChanges,
    pages: {} as never,
    notify: () => {},
    report: (e: unknown) => {
      throw e;
    },
  };
}

function counter(limit: number) {
  const c = { turn: 0 };
  void (async () => {
    for (let i = 0; i < limit; i += 1) {
      await undefined;
      c.turn += 1;
    }
  })();
  return c;
}

const drain = () => new Promise((r) => setTimeout(r, 0));

// (a) refresh
{
  const c = counter(64);
  let stored = -1;
  const m = createMirror(
    {
      name: 'n',
      initial: () => 0,
      load: () => Promise.resolve({ value: 1 }),
      fold: (v: number) => v,
      onChanged: () => (stored = c.turn),
    },
    env([]),
  );
  const r = m.mirror.refresh();
  let reacted = -1;
  void (async () => {
    await r;
    reacted = c.turn;
  })();
  await drain();
  console.log('refresh', stored, reacted);
}

// (b) a page reload, answered at once or on turn 3, and settled()
for (const gated of [false, true]) {
  const listeners: ((e: unknown) => void)[] = [];
  let open: ((merge: (v: number) => number) => void) | null = null;
  const log: string[] = [];
  const box = { c: { turn: 0 } };
  const m = createMirror(
    {
      name: 'n',
      initial: () => 0,
      load: () => Promise.resolve({ value: 1 }),
      fold: (v: number, e: { type: string; page: unknown }) =>
        e.type === 'reload' ? reload({ pages: [e.page as never] }) : v,
      loadPages: () =>
        gated
          ? new Promise((resolve) => (open = resolve))
          : Promise.resolve((v: number) => v + 10),
      onChanged: (ch: { cause: string }) => log.push(`announce:${ch.cause}@${box.c.turn}`),
    },
    env(listeners),
  );
  void m.mirror.refresh();
  await drain();
  log.length = 0;
  box.c = counter(40);
  for (const l of listeners) l({ type: 'reload', page: { kind: 'objectNumber', objectNumber: 3 } });
  const settled = m.mirror.settled();
  void (async () => {
    await settled;
    log.push(`settled@${box.c.turn}`);
  })();
  if (gated) {
    void (async () => {
      for (let i = 0; i < 3; i += 1) await undefined;
      open!((v: number) => v + 10);
      log.push(`opened@${box.c.turn}`);
    })();
  }
  await drain();
  console.log('pages', gated, JSON.stringify(log), m.mirror.get());
  const idle = counter(10);
  const s2 = m.mirror.settled();
  let reacted = -1;
  void (async () => {
    await s2;
    reacted = idle.turn;
  })();
  await drain();
  console.log('idle settled', reacted);
}

// (c) two page reloads: how many reads start, and settled()
{
  const listeners: ((e: unknown) => void)[] = [];
  const gates: ((merge: (v: number) => number) => void)[] = [];
  const asked: unknown[] = [];
  const m = createMirror(
    {
      name: 'n',
      initial: () => 0,
      load: () => Promise.resolve({ value: 1 }),
      fold: (v: number, e: { type: string; page: unknown }) =>
        e.type === 'reload' ? reload({ pages: [e.page as never] }) : v,
      loadPages: (_d: unknown, pages: unknown[]) => {
        asked.push(pages);
        return new Promise((resolve) => gates.push(resolve));
      },
    },
    env(listeners),
  );
  void m.mirror.refresh();
  await drain();
  for (const n of [3, 4, 5]) {
    for (const l of listeners) l({ type: 'reload', page: { kind: 'objectNumber', objectNumber: n } });
  }
  await drain();
  console.log('two: reads started', gates.length, JSON.stringify(asked));
  gates.shift()!((v) => v + 10);
  await drain();
  console.log('two: after first, reads started', gates.length, JSON.stringify(asked));
  const settled = m.mirror.settled();
  let done = false;
  void settled.then(() => (done = true));
  await drain();
  console.log('two: settled before second', done);
  gates.shift()!((v) => v + 10);
  await drain();
  console.log('two: settled after second', done, m.mirror.get());
}
