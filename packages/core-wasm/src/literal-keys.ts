/**
 * The maps whose keys are a document's or an app's own names (a form field's, a
 * surface's, a reviewer's) and that the kernel reads or builds by those keys.
 *
 * The wire escapes a caller's key that reads as one of its marks, and takes the
 * escape off on the way back (`escapeKey` in `engine-bridge.ts`). That is right
 * for data the kernel only passes on. The kernel itself knows nothing of the
 * escape, so a map it looks up by key would miss a field named `$host`, and one
 * it builds from a name would be read as the mark. Those maps are listed here,
 * and their keys cross as they are, both ways. A new one belongs here.
 *
 * What an app's strings are keyed by (i18n's locales) crosses whole as
 * `Canonical` instead, and `t()`'s `params` need nothing: a slot's name is made
 * of letters, digits and `_`.
 */
import { Canonical, LiteralKeys, needsDecode, put, unescapeKey } from './engine-bridge';

/** Where in a value such a map is: itself, or under these members. An array
 *  on the way stands for each of its items. */
type Literal = true | { readonly [member: string]: Literal };

const THREAD: Literal = { review: { byReviewer: true } };

/** In a member's answer. */
const ANSWERS: Partial<Record<string, Literal>> = {
  exportValues: true,
  getSnapshot: { surfaces: true },
  getThread: THREAD,
  listThreads: THREAD,
};

/** In a member's first argument. */
const ARGS: Partial<Record<string, Literal>> = {
  applySnapshot: { surfaces: true },
};

/** In a part of the state: core, or a plugin's slice or mirror whatever its
 *  document (`form::<document>/mirror/fields`). */
const STATE: Partial<Record<string, Literal>> = {
  core: { documents: true, pending: true },
  'plugins.annotation': { session: { defaults: true } },
  'plugins.form/mirror/fields': { value: { byName: true } },
  'plugins.shell': { surfaces: true },
  'plugins.stamp': { libraries: true, assets: true, armed: true },
};

const own = <Value>(table: Partial<Record<string, Value>>, key: string): Value | undefined =>
  Object.hasOwn(table, key) ? table[key] : undefined;

const isObject = (value: unknown): value is object => value !== null && typeof value === 'object';

function decodeAt(value: unknown, at: Literal, decode: (value: unknown) => unknown): unknown {
  if (!isObject(value)) return value;
  if (Array.isArray(value)) return value.map((item) => decodeAt(item, at, decode));
  // A mark of the wire's own in its place, such as `{ $undefined: true }`.
  if (at !== true && !Object.keys(at).some((name) => Object.hasOwn(value, name))) {
    return decode(value);
  }
  const out: Record<string, unknown> = {};
  for (const [key, member] of Object.entries(value)) {
    const inner = at === true ? undefined : own(at, key);
    const live = inner ? decodeAt(member, inner, decode) : decode(member);
    if (live !== undefined) put(out, at === true ? key : unescapeKey(key), live);
  }
  return out;
}

/** `value`, what `member` answered, decoded. */
export function decodeAnswer(
  member: string,
  value: unknown,
  decode: (value: unknown) => unknown,
): unknown {
  const at = own(ANSWERS, member);
  return at ? decodeAt(value, at, decode) : decode(value);
}

/** The text of the state's part `path`, parsed and decoded. */
export function decodeState(
  path: string,
  text: string,
  decode: (value: unknown) => unknown,
): unknown {
  const value: unknown = JSON.parse(text);
  if (!needsDecode(text)) return value;
  const at = own(STATE, path.replace(/::.*?(\/mirror\/[^/]*)?$/s, '$1'));
  return at ? decodeAt(value, at, decode) : decode(value);
}

function literalAt(value: unknown, at: Literal): unknown {
  if (!isObject(value)) return value;
  if (at === true) return new LiteralKeys(value);
  const out: Record<string, unknown> = { ...value };
  for (const [name, inner] of Object.entries(at)) {
    if (name in value) out[name] = literalAt((value as Record<string, unknown>)[name], inner);
  }
  return out;
}

/** `member`'s arguments, ready for `encode`. */
export function literalArgs(member: string, args: unknown[]): unknown[] {
  const at = own(ARGS, member);
  return at ? [literalAt(args[0], at), ...args.slice(1)] : args;
}

/** An event's `changedKeys`: names the kernel took from the keys of a map it
 *  was given (custom metadata, settings), so with the wire's escape on. */
export function plainChangedKeys(event: unknown): unknown {
  if (isObject(event) && 'changedKeys' in event && Array.isArray(event.changedKeys)) {
    event.changedKeys = event.changedKeys.map((key) =>
      typeof key === 'string' ? unescapeKey(key) : key,
    );
  }
  return event;
}

/**
 * The map given to the form's `importValues()` as its entries, `[name, value]`,
 * or `[name, null, true]` for a value that is `undefined`: a field's name is
 * then never a key the wire or the kernel could read as a mark. Each value is
 * read once. What has no entries to read (`null`) throws, as it does upstream.
 *
 * No field takes anything but a string, a number, a boolean, `null` or a list,
 * so any other value crosses as `{}`, which every field refuses: encoding it
 * would read its members, which upstream never does.
 */
export function importEntries(values: unknown): unknown[] {
  return Object.entries(values as object).map(([name, value]: [string, unknown]) => {
    if (value === undefined) return [name, null, true];
    if (Array.isArray(value)) return [name, importList(value)];
    return [name, value === null || PLAIN.has(typeof value) ? value : {}];
  });
}

const PLAIN = new Set(['string', 'number', 'boolean']);

/**
 * A list as the form's check reads it (`choice_of` in
 * `crates/plugins/form/src/engine.rs`). An item that isn't a string is no
 * option's value, whatever it prints as, so it crosses as a list, which the
 * check refuses under the text of its one item. Upstream makes that text for
 * the first such item alone; what making it threw takes its place.
 */
function importList(list: unknown[]): unknown[] {
  const items = [...list];
  // Told here, where one object given twice is still the same one.
  if (new Set(items).size !== items.length) return ['', ''];
  const first = items.findIndex((item) => typeof item !== 'string');
  return items.map((item, index) => {
    if (typeof item === 'string' || item === undefined) return item;
    return index === first ? [textOf(item)] : [];
  });
}

function textOf(item: unknown): unknown {
  try {
    // Not `String(item)`, which takes a symbol.
    return `${item as string}`;
  } catch (error) {
    const { name, message } = error instanceof Error ? error : new Error(String(error));
    return new Canonical({ $error: { name, message } });
  }
}
