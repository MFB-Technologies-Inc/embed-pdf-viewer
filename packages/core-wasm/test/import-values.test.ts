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
  const options = ['a', 'b', '1', 'true', 'null', '[object Object]'].map((value) => ({
    label: value,
    value,
  }));
  for (const field of [
    ...CHECKBOXES.map((name) => ({ kind: 'checkbox', name })),
    ...TEXTS.map((name) => ({ kind: 'text', name })),
    { kind: 'listbox', name: 'list', options, multiSelect: true },
    { kind: 'listbox', name: 'one', options },
    { kind: 'combobox', name: 'drop', options },
    { kind: 'combobox', name: 'free', options, edit: true },
    { kind: 'pushbutton', name: 'push' },
    { kind: 'signature', name: 'sign' },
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

/** A field of each kind, and a checkbox named as a mark. */
const KINDS = ['$undefined', 'box', 'plain', 'list', 'one', 'drop', 'free', 'push', 'sign'];

const fail = (): never => {
  throw new Error('boom');
};
/** An object whose member `name` throws when it is read. */
const thrower = (name: string) =>
  Object.defineProperty({}, name, { enumerable: true, get: fail }) as object;
/** `value` with itself as a member or an item. */
const cyclic = <Value extends object>(value: Value): Value => Object.assign(value, { 0: value });
class Named {
  constructor(readonly name: string) {}
  toString() {
    return this.name;
  }
}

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

test('a Blob among the values does not delay the import', async () => {
  const call = async (form: Form) => {
    const importing = form.importValues!({ list: new Blob(['x']), plain: 'c' });
    const setting = form.setValue!({ kind: 'fqn', name: 'plain' }, { value: 'd' });
    await Promise.all([importing, setting]);
  };
  const upstream = await onForm('ts', call);
  expect(upstream.values).toMatchObject({ plain: 'd' });
  expect(await onForm('rust', call)).toEqual(upstream);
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
    ['a getter that throws in an object', thrower('x')],
    ['an object that leads back to itself', cyclic({})],
    ['a list that leads back to itself', cyclic([])],
    ['a signal that has aborted', AbortSignal.abort()],
    ['a Blob', new Blob(['x'])],
    ['a Date', new Date(0)],
    ['a String object', new String('a')],
    ['a Number object', new Number(1)],
    ['a symbol', Symbol('a')],
    ['a BigInt', 1n],
    ['a proxy that throws', new Proxy({}, { ownKeys: fail, get: fail })],
  ])('a value that is %s, for a field of each kind', async (_what, value) => {
    const given = { ...Object.fromEntries(KINDS.map((name) => [name, value])), 10: 'v' };
    const call = (form: Form) => ended(() => form.importValues!(given));
    expect(await onForm('rust', call)).toEqual(await onForm('ts', call));
  });

  const item = { x: 1 };
  test.each<[string, unknown[]]>([
    ['an object', [{}]],
    ['two objects', [{}, {}]],
    ['one object twice', [item, item]],
    ['a getter that throws in an object', [thrower('x')]],
    ['an object that leads back to itself', [cyclic({})]],
    ['a list', [['a']]],
    ['an option and a list of it', ['a', ['a']]],
    ['a number', [1]],
    ['a number twice', [1, 1]],
    ['a boolean', [true]],
    ['null', [null]],
    ['NaN', [Number.NaN]],
    ['a BigInt', [1n]],
    ['a BigInt twice', [1n, 1n]],
    ['a symbol', [Symbol('a')]],
    ['a function', [fail]],
    ['a Date', [new Date(0)]],
    ['a String object', [new String('a')]],
    ['a Number object', [new Number(1)]],
    ['an Error', [new Error('a')]],
    ['a Blob', [new Blob(['x'])]],
    ['a signal that has aborted', [AbortSignal.abort()]],
    ['a class whose toString() gives an option', [new Named('a')]],
    ['a toString() that throws', [{ toString: fail }]],
    ['a toString() that throws, after a value that is no option', ['z', { toString: fail }]],
    ['two toString() that throw', [{ toString: fail }, { toString: () => 'no'.at(9)!.length }]],
    ['no toString()', [Object.create(null)]],
  ])('a list with %s, for a field of each kind', async (_what, value) => {
    const given = { ...Object.fromEntries(KINDS.map((name) => [name, value])), 10: 'v' };
    const call = (form: Form) => ended(() => form.importValues!(given));
    const upstream = await onForm('ts', call);
    expect(upstream.values).toMatchObject({ 10: 'v' });
    expect(await onForm('rust', call)).toEqual(upstream);
  });

  test('makes a string of one item at most, once', async () => {
    const call = async (form: Form) => {
      const made: string[] = [];
      const named = (name: string) => ({ toString: () => (made.push(name), name) });
      await form.importValues!({ list: ['a', named('first'), named('second')] });
      return made;
    };
    const upstream = await onForm('ts', call);
    expect(upstream.answer).toEqual(['first']);
    expect(await onForm('rust', call)).toEqual(upstream);
  });

  // Upstream's check lets undefined through, and the write then runs into a TypeError that fails
  // every value of the import. Here the check refuses it, and the rest is written.
  test('a list with a hole fails, here alone', async () => {
    const call = async (form: Form) => {
      const { failed } = await form.importValues!({ list: ['a', , 'b'], 10: 'v' });
      return failed.map(({ ref }: Values) => ref);
    };
    expect(await onForm('ts', call)).toEqual({ answer: ['10', 'list'], values: {} });
    expect(await onForm('rust', call)).toEqual({ answer: ['list'], values: { 10: 'v' } });
  });
});
