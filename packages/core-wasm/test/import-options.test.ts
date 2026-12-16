/**
 * What an app may hand `annotation.import()` and `form.import()` as their options: a class instance,
 * getters that answer once, inherited members. The engine is given what upstream gives it, and the
 * history undoes the import. Run on both kernels over the TypeScript local engine; the expected
 * answer is always the one upstream's kernel gave.
 */
import { afterAll, beforeAll, describe, expect, test } from 'vitest';
import { createLocalEngine } from '@embedpdf/engine';
import { BARE_PAGE_FIXTURE_PDF } from '@embedpdf/engine-core/conformance';
import { AnnotationToken } from '@embedpdf/plugin-annotation/contract/host';
import { FormToken } from '@embedpdf/plugin-form/contract/host';
import { HistoryToken } from '@embedpdf/plugin-history';

import { bootKernel, ended, type Which } from './support/both-kernels';

type Options = Record<string, unknown>;
type Importer = (bundle: unknown, options: unknown) => Promise<unknown>;
/** A document of the engine's, loosely typed here. */
type Doc = Record<string, any>;

const DOCUMENT = 'imported';
const RECT = { x: 20, y: 20, width: 20, height: 20 };

/** Each import: its plugin, the engine's collection it writes to, and how many that one holds. */
const IMPORTS = {
  annotation: {
    token: AnnotationToken,
    collection: 'annotations',
    count: async (doc: Doc) => (await doc.annotations.list()).annotations.length,
  },
  form: {
    token: FormToken,
    collection: 'forms',
    count: async (doc: Doc) => (await doc.forms.list()).fields.length,
  },
} as const;
type Plugin = keyof typeof IMPORTS;

let engine: Awaited<ReturnType<typeof createLocalEngine>>;
/** A bundle of one square, and one of one text field. */
const bundles = {} as Record<Plugin, unknown>;

const source = (id: string) =>
  ({ kind: 'bytes', id, bytes: BARE_PAGE_FIXTURE_PDF.slice() }) as const;

beforeAll(async () => {
  engine = await createLocalEngine({ runtime: { prefer: 'wasm' } });
  const author = (await engine.open(source('author'), { scope: ['*'] })) as Doc;
  const page = (await author.pages.list()).pages[0].ref;
  await author.page(page).annotations.create({ subtype: 'square', box: RECT });
  bundles.annotation = await author.annotations.export({});
  await author.forms.create({ kind: 'text', name: 'name', widgets: [{ page, rect: RECT }] });
  bundles.form = await author.forms.export({});
  await author.close();
}, 60_000);
afterAll(async () => {
  await engine.destroy();
});

/** `values` as enumerable getters that each answer once, then undefined. */
function once(values: Options): Options {
  const left = new Map(Object.entries(values));
  return Object.defineProperties(
    {},
    Object.fromEntries(
      Object.keys(values).map((name) => [
        name,
        {
          enumerable: true,
          get: () => {
            const value = left.get(name);
            left.delete(name);
            return value;
          },
        },
      ]),
    ),
  );
}

/** `values` as getters on a class's prototype. */
function inherited(values: Options): Options {
  class Holder {}
  for (const [name, value] of Object.entries(values)) {
    Object.defineProperty(Holder.prototype, name, { get: () => value });
  }
  return new Holder() as Options;
}

/** Import into an empty document with `options`, then undo: how the import ended, the options the
 *  engine was given, and how many the document holds before, after and once undone. */
async function imports(which: Which, plugin: Plugin, options?: unknown, started?: () => void) {
  const { token, collection, count } = IMPORTS[plugin];
  let doc: Doc = {};
  const received: Options[] = [];
  // The same engine, with each import's options noted as they reach it.
  const noting = new Proxy(engine, {
    get(target, name) {
      const member = Reflect.get(target, name, target) as unknown;
      if (typeof member !== 'function') return member;
      if (name !== 'open') return member.bind(target) as unknown;
      return (...args: Parameters<typeof engine.open>) => {
        const opening = target.open(...args);
        void opening.then((opened) => {
          doc = opened as Doc;
          const real = doc[collection].import.bind(doc[collection]) as Importer;
          doc[collection].import = (bundle: unknown, given: Options) => {
            received.push({ ...given });
            return real(bundle, given);
          };
        });
        return opening;
      };
    },
  });
  const kernel = await bootKernel(which, noting);
  try {
    await kernel.documents.open(source(DOCUMENT), { scope: ['*'] } as never);
    const history = kernel.capability(HistoryToken, DOCUMENT);
    const capability = kernel.capability(token as never, DOCUMENT) as { import: Importer };
    const counts = [await count(doc)];
    const importing = ended(() => capability.import(bundles[plugin], options));
    started?.();
    const { ok, code } = await importing;
    counts.push(await count(doc));
    if (history.canUndo()) {
      const answered = new Promise<void>((done) => {
        history.onUndone(() => done());
        history.onUndoFailed(() => done());
      });
      history.undo();
      await answered;
    }
    counts.push(await count(doc));
    return { ok, code, received, counts };
  } finally {
    await kernel.destroy();
  }
}

describe.each(['annotation', 'form'] as const)('%s.import()', (plugin) => {
  test.each(['ts', 'rust'] as const)(
    'undo takes back an import whose options are a class instance (%s)',
    async (which) => {
      const options = new (class {
        get z() {
          return 1;
        }
      })();
      const { received, counts } = await imports(which, plugin, options);
      expect(counts).toEqual([0, 1, 0]);
      expect(received).toEqual([{ opId: expect.any(String) }]);
    },
  );

  test.each(['ts', 'rust'] as const)(
    'an attribution getter that answers once is kept (%s)',
    async (which) => {
      const { received, counts } = await imports(which, plugin, once({ attribution: 'stamp' }));
      expect(received).toEqual([{ attribution: 'stamp', opId: expect.any(String) }]);
      expect(counts).toEqual([0, 1, 0]);
    },
  );

  test.each<[string, () => Options]>([
    ['getters that answer once', () => once({ opId: 'own', history: false })],
    ['an inherited history', () => inherited({ history: false })],
    ['an inherited opId and attribution', () => inherited({ opId: 'own', attribution: 'stamp' })],
    ['an inherited aborted signal', () => inherited({ signal: AbortSignal.abort() })],
  ])('with %s ends as upstream', async (_what, options) => {
    // An id the plugin made differs from run to run.
    const run = async (which: Which) => {
      const { received, ...rest } = await imports(which, plugin, options());
      const own = (opId: unknown) => (opId === 'own' ? opId : typeof opId);
      return { ...rest, received: received.map((given) => ({ ...given, opId: own(given.opId) })) };
    };
    expect(await run('rust')).toEqual(await run('ts'));
  });

  test.each(['ts', 'rust'] as const)(
    'without options gives the engine an opId (%s)',
    async (which) => {
      const { received, counts } = await imports(which, plugin);
      expect(counts).toEqual([0, 1, 0]);
      expect(received).toEqual([{ opId: expect.any(String) }]);
    },
  );

  // Only how it ends is compared: upstream's form import reads its signal a second time, finds
  // none, and sends the import it then rejects.
  test('with an aborted signal that a getter answers once is cancelled', async () => {
    for (const which of ['ts', 'rust'] as const) {
      const options = once({ signal: AbortSignal.abort() });
      const { ok, code } = await imports(which, plugin, options);
      expect({ which, ok, code }).toEqual({ which, ok: false, code: 'operation-cancelled' });
    }
  });
});

// The annotation import of the Rust kernel hears only a signal that had already aborted, whatever
// its options are (`aborted_signal` in `crates/plugin-conformance/src/harness.rs`).
test.each<[string, (values: Options) => Options]>([
  ['a getter answers once', once],
  ['is inherited', inherited],
])('form.import() is cancelled by a signal that %s and aborts later', async (_what, shaped) => {
  for (const which of ['ts', 'rust'] as const) {
    const controller = new AbortController();
    const options = shaped({ signal: controller.signal });
    const { ok, code } = await imports(which, 'form', options, () => controller.abort());
    expect({ which, ok, code }).toEqual({ which, ok: false, code: 'operation-cancelled' });
  }
});
