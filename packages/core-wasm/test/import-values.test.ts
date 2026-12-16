/**
 * What an app may hand `form.importValues()`: a value that is `undefined`, a getter that throws, no
 * map at all, a field named as a mark of the wire. Run on both kernels over the TypeScript local
 * engine; the expected answer is always the one upstream's kernel gave. `literal-keys.test.ts` has
 * every name that reads as a mark.
 */
import { afterAll, beforeAll, describe, expect, test } from 'vitest';
import { createLocalEngine } from '@embedpdf/engine';
import { BARE_PAGE_FIXTURE_PDF } from '@embedpdf/engine-core/conformance';
import { FormToken } from '@embedpdf/plugin-form/contract/host';

import { bootKernel, ended, type Which } from './support/both-kernels';

type Values = Record<string, unknown>;
/** The form's capability, loosely typed here. */
type Form = Record<string, (...args: unknown[]) => any>;

const CHECKBOXES = ['$undefined', '$kernel', 'box'];
const TEXTS = ['plain', '10', '2', 'signal'];

let engine: Awaited<ReturnType<typeof createLocalEngine>>;
let bytes: Uint8Array;

beforeAll(async () => {
  engine = await createLocalEngine({ runtime: { prefer: 'wasm' } });
  const author = await engine.open(
    { kind: 'bytes', id: 'author', bytes: BARE_PAGE_FIXTURE_PDF.slice() },
    { scope: ['*'] },
  );
  const page = (await author.pages.list()).pages[0]!.ref;
  const at = { widgets: [{ page, rect: { x: 20, y: 20, width: 20, height: 20 } }] };
  const options = ['a', 'b'].map((value) => ({ label: value, value }));
  for (const field of [
    ...CHECKBOXES.map((name) => ({ kind: 'checkbox', name })),
    ...TEXTS.map((name) => ({ kind: 'text', name })),
    { kind: 'listbox', name: 'list', options, multiSelect: true },
  ]) {
    await author.forms.create({ ...field, ...at } as never);
  }
  bytes = await author.download();
  await author.close();
}, 60_000);
afterAll(async () => {
  await engine.destroy();
});

/** Run `use` on the form of a new kernel, its fields loaded or still to load: what it answered,
 *  and the form's values after it. */
async function onForm<Answer>(
  which: Which,
  use: (form: Form) => Promise<Answer>,
  loaded = true,
): Promise<{ answer: Answer; values: Values }> {
  const kernel = await bootKernel(which, engine);
  try {
    const source = { kind: 'bytes', id: 'form', bytes: bytes.slice() } as const;
    await kernel.documents.open(source, { scope: ['*'] } as never);
    const form = kernel.capability(FormToken, 'form') as unknown as Form;
    if (loaded) await form.refresh!();
    expect(form.getSnapshot!() !== null).toBe(loaded);
    const answer = await use(form);
    return { answer, values: form.exportValues!() as Values };
  } finally {
    await kernel.destroy();
  }
}

/** A map whose getter for `plain` throws. */
const throwing = () =>
  Object.defineProperty({}, 'plain', {
    enumerable: true,
    get: () => {
      throw new Error('boom');
    },
  });

const LOADED = [
  ['the fields loaded', true],
  ['the fields still to load', false],
] as const;

describe.each(LOADED)('importValues(), %s', (_when, loaded) => {
  test('lists a name whose value is undefined in skipped', async () => {
    const call = (form: Form) => form.importValues!({ plain: undefined, nope: 'q' });
    const upstream = await onForm('ts', call, loaded);
    expect(upstream.answer.skipped).toEqual([
      { ref: 'plain', reason: "a text field can't take this value" },
      { ref: 'nope', reason: 'the form has no field with this name' },
    ]);
    expect(await onForm('rust', call, loaded)).toEqual(upstream);
  });

  test.each([
    ['null', null],
    ['undefined', undefined],
  ])('rejects %s with a TypeError', async (_what, given) => {
    const call = async (form: Form) => {
      const importing = form.importValues!(given) as Promise<unknown>;
      return importing.then(
        () => 'resolved',
        (error: Error) => ({ type: error instanceof TypeError, message: error.message }),
      );
    };
    const upstream = await onForm('ts', call, loaded);
    expect(upstream.answer).toMatchObject({ type: true });
    expect(await onForm('rust', call, loaded)).toEqual(upstream);
  });

  test('rejects with what a getter throws, and does not throw it', async () => {
    const call = (form: Form) => ended(() => form.importValues!(throwing()));
    const upstream = await onForm('ts', call, loaded);
    expect(upstream.answer).toEqual({ ok: false, message: 'boom' });
    expect(await onForm('rust', call, loaded)).toEqual(upstream);
  });

  test.each<[string, () => unknown]>([
    ['a getter that throws', throwing],
    ['null', () => null],
  ])('a signal that has already aborted comes before %s', async (_what, given) => {
    const call = (form: Form) =>
      ended(() => form.importValues!(given(), { signal: AbortSignal.abort() }));
    const upstream = await onForm('ts', call, loaded);
    expect(upstream.answer).toMatchObject({ ok: false, code: 'operation-cancelled' });
    expect(await onForm('rust', call, loaded)).toEqual(upstream);
  });

  test.each(['$undefined', '$kernel', 'box'])(
    'a setValue() after an import with a field named %s is the one that stays',
    async (name) => {
      const call = async (form: Form) => {
        const importing = form.importValues!({ [name]: true, plain: 'c' });
        const setting = form.setValue!({ kind: 'fqn', name: 'plain' }, { value: 'd' });
        const { skipped, failed } = await importing;
        await setting;
        return { skipped, failed };
      };
      const upstream = await onForm('ts', call, loaded);
      expect(upstream.values).toMatchObject({ [name]: true, plain: 'd' });
      expect(await onForm('rust', call, loaded)).toEqual(upstream);
    },
  );
});

/** A value for each field in `names`, given by a getter that answers once. */
const once = (names: string[]) => {
  const left = new Set(names);
  return Object.defineProperties(
    {},
    Object.fromEntries(
      names.map((name) => [
        name,
        { enumerable: true, get: () => (left.delete(name) ? 'given' : undefined) },
      ]),
    ),
  );
};
class Holder {
  plain = 'own';
  get signal() {
    return 'inherited';
  }
}

describe('importValues() reads the map as upstream', () => {
  test.each<[string, () => unknown]>([
    ['getters that answer once', () => once(['plain', 'signal', 'list'])],
    ['an own member and an inherited one', () => new Holder()],
    ['a key that is a symbol', () => ({ [Symbol('plain')]: 'x', plain: 'y' })],
    ['a member that is not enumerable', () => Object.defineProperty({}, 'plain', { value: 'x' })],
    ['names that read as integers', () => ({ nope: 1, plain: 'x', 10: false, 2: 'two', 3: 'x' })],
    ['an array', () => ['zero', 'one', 'two']],
    ['an array of pairs', () => [['plain', 'x']]],
    ['a string', () => 'abc'],
    ['a function', () => Object.assign(() => {}, { plain: 'x' })],
    ['a number', () => 7],
    ['a Map', () => new Map([['plain', 'x']])],
  ])('%s', async (_what, given) => {
    const call = (form: Form) => ended(() => form.importValues!(given()));
    expect(await onForm('rust', call)).toEqual(await onForm('ts', call));
  });

  test.each<[string, unknown]>([
    ['undefined', undefined],
    ['null', null],
    ['true', true],
    ['a number', 1],
    ['NaN', Number.NaN],
    ['an object', { value: 'x' }],
    ['an object that reads as a mark', { $undefined: true }],
    ['a class instance', new Holder()],
    ['a function', () => 'x'],
    ['bytes', new Uint8Array([1])],
    ['a list', ['a', 'b']],
  ])('a value that is %s, for a field of each kind', async (_what, value) => {
    const names = ['$undefined', 'box', 'plain', 'list'];
    const given = Object.fromEntries(names.map((name) => [name, value]));
    const call = (form: Form) => ended(() => form.importValues!(given));
    expect(await onForm('rust', call)).toEqual(await onForm('ts', call));
  });

  // Only which field fails is compared: upstream's reason is the TypeError its check runs into.
  test('a list with a hole fails', async () => {
    const call = async (form: Form) => {
      const { applied, skipped, failed } = await form.importValues!({ list: ['a', , 'b'] });
      return { applied, skipped, failed: failed.map(({ ref }: Values) => ref) };
    };
    const upstream = await onForm('ts', call);
    expect(upstream.answer).toEqual({ applied: [], skipped: [], failed: ['list'] });
    expect(await onForm('rust', call)).toEqual(upstream);
  });
});
