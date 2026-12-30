/**
 * The engine bridge: `@embedpdf/engine`'s `Engine` and `DocumentHandle`, as
 * the one-envelope-per-call contract the Rust kernel's plugins speak
 * (`crates/epdf-kernel/src/engine.rs`). `crates/epdf-web/src/engine.rs` is the
 * other half.
 *
 * This is `tooling/plugin-conformance/src/fake-engine.ts` in reverse. The
 * fake turns a TypeScript member chain into an envelope; the bridge turns an
 * envelope back into the member chain on a real handle:
 *
 *   - `path` is the chain, dot-separated: `pages.list`, `security.unlock`,
 *     `close`. With a `pon`, the chain starts at `page.` and runs on
 *     `doc.page(toPageRef(pon))`: `page.render.image`.
 *   - Arguments arrive as canonical JSON text and results leave as canonical
 *     JSON text, in the encoding of `tooling/plugin-conformance/src/canonical.ts`
 *     (`$undefined`, `$number`, `$bytes`, ...), which is what the kernel reads.
 *   - A rejection is the canonical `{"$error": {name, message, ...members}}`,
 *     so an `EngineError`'s `code` and `details` and a `PermissionDenied`'s
 *     `required` and `context` reach the kernel intact.
 *   - A value JSON cannot carry (a `PageImageHandle` with its `objectUrl()`,
 *     a `Blob`) is kept in a host table and crosses as its data members plus
 *     `$host: n`; `host(n)` returns the original. `release(n)` lets go of a
 *     rendered image once the render plugin's last Rust handle to it drops
 *     (`RenderHost::release_image`), and the module-level [`releaseHost`]
 *     does the same for one the stamp plugin rendered and copied into a
 *     preview; everything else stays for the session.
 *   - A `PageImageHandle`'s `source.bytes` crosses as
 *     `{"$hostBytes": n, "$byteLength": len}`, not the encoded image. `n` is
 *     a second, separate host-table entry for the raw `Uint8Array` itself,
 *     from the one table every bridge this module builds shares (see
 *     `allHosts` below), so `n` is unique across bridges, not just within
 *     one. The module-level [`hostBytes`] resolves it and is the one
 *     function the wasm side installs, once per instance
 *     (`set_host_bytes_source`, called from `browser.ts`), not once per
 *     kernel: two live kernels (two viewers on a page, or a remount) must
 *     not race to overwrite each other's resolver. The render raster store
 *     only ever reads `$byteLength` and never calls `hostBytes`.
 *
 * Every asynchronous method answers a promise with an `abort(reason)` when
 * the engine's promise had one, which the Rust side calls from
 * `rt::Promise::abort`.
 */
import { toPageRef } from '@embedpdf/engine-core';
import { isLocalDocument, isLocalEngine } from '@embedpdf/engine-core/runtime';
import type {
  DocumentHandle,
  DocumentSync,
  Engine,
  ServerDocumentSync,
  SyncChangeHandler,
  SyncRecovery,
} from '@embedpdf/engine-core/runtime';

/** A bridge promise: every one resolves with canonical JSON text. */
export type BridgeCall<T = string> = Promise<T> & { abort?: (reason?: unknown) => void };

export interface EngineBridge {
  /** `engine.open(input, options)`; answers the handle's id. */
  open(inputJson: string, optionsJson?: string | null): BridgeCall;
  /** One asynchronous call on a document, or on its page `pon`. */
  call(docId: string, path: string, pon: number | null | undefined, argsJson: string): BridgeCall;
  /** Whether an optional member exists; `page.*` members are read off page 1. */
  has(docId: string, member: string): boolean;
  /** `doc.capabilities`, as canonical JSON text. */
  capabilities(docId: string): string;
  /** A synchronous `doc.security` read: a getter, or a method called with
   *  `argsJson`. Read live each time: `current` changes after an unlock. */
  security(docId: string, member: string, argsJson: string): string;
  /** `doc.page(toPageRef(pon)).pageIndex`. Throws what `page()` throws. */
  pageIndex(docId: string, pon: number): number;
  /** `doc.events.lastServerSequence()`, as a string. */
  lastServerSequence(docId: string): string | null;
  /** `doc.events.subscribe`, each event as canonical JSON text. */
  subscribe(docId: string, listener: (eventJson: string) => void): () => void;
  /** `doc.sync.onChange`, each change as canonical JSON text (its
   *  resources as `$bytes`). Throws what `onChange` throws: `Conflict`
   *  with reason `sync-disabled` for a document opened without sync. */
  onSyncChange(docId: string, listener: (changeJson: string) => void): () => void;
  /** `doc.sync.order`: `'client'`, `'server'`, or `null` without sync.
   *  Throws for a document the bridge does not hold. */
  syncOrder(docId: string): string | null;
  /** `doc.sync.onPending`. Throws what `onPending` throws: `Conflict` with
   *  reason `sync-disabled` or `wrong-sync-order`. */
  onSyncPending(docId: string, listener: () => void): () => void;
  /** `doc.sync.recovery`'s readable members (`state`, `canRetry`,
   *  `canDownloadCopy`), read now, as canonical JSON text; `null` for none.
   *  Its `retry` and `downloadCopy` are [`call`]s of `sync.recovery.*`. */
  syncRecovery(docId: string): string;
  /** `doc.sync.recovery.onFailure`, each outcome as it is (`'aborted'` or
   *  `'unknown'`). Throws for a document without recovery. */
  onSyncFailure(docId: string, listener: (outcome: string) => void): () => void;
  /** `isLocalEngine(engine)`: whether the engine carries the local brand
   *  (a symbol, which `has` cannot read). */
  isLocal(): boolean;
  /** `engine.canOpenFiles`: false for a cloud engine. */
  canOpenFiles(): boolean;
  /** `isLocalDocument(doc)`. Throws for a document the bridge does not hold. */
  isLocalDocument(docId: string): boolean;
  /** `doc.objectNumbers.held`. */
  heldObjectNumbers(docId: string): number;
  /** `doc.objectNumbers.take()`: synchronous, `null` when none is held. */
  takeObjectNumber(docId: string): number | null;
  /** `doc.objectNumbers.onLost`, each loss (`{numbers, reason}`) as
   *  canonical JSON text. Answers the unsubscriber. */
  onLostObjectNumbers(docId: string, listener: (lostJson: string) => void): () => void;
  /** `doc.with(facts)` then the call: [`call`] on the handle that carries
   *  `factsJson` (`CallFacts`, as JSON text). */
  callWith(
    docId: string,
    factsJson: string,
    path: string,
    pon: number | null | undefined,
    argsJson: string,
  ): BridgeCall;
  /** `engine.destroy()`. */
  destroy(): BridgeCall;
  /** The live value behind a `{"$host": n}` this bridge holds; throws for
   *  an id another bridge holds. */
  host(n: number): unknown;
  /** The live `Uint8Array` behind a `{"$hostBytes": n}` this bridge holds;
   *  throws if `n` is not a bytes entry this bridge holds. The module-level
   *  [`hostBytes`] is what Rust actually calls; this is the same lookup,
   *  scoped to one bridge, for this bridge's own callers. */
  hostBytes(n: number): Uint8Array;
  /** Keep a live value in the host table; answers its `n`. Releasing it releases `nested`, ids
   *  held for it, too. */
  hold(value: unknown, nested?: readonly number[]): number;
  /** Let go of host value `n`, and of every entry its encoding held for its
   *  own members (a rendered image's `$hostBytes` and `transform`): marked
   *  now, deleted on the next macrotask (see the release site for why). Throws for an id this bridge does not hold, and
   *  for one already released. */
  release(n: number): void;
  /** The kernel over this bridge is freed: delete every entry this bridge
   *  still holds from the shared table, and forget its documents. Another
   *  bridge's entries stay. A `release` after this does nothing. */
  dispose(): void;
  /** Entries not yet deleted: this bridge's in the host table (`hosts`),
   *  every bridge's (`allHosts`), and its documents, for the eval build's
   *  memory soak test. */
  counts(): { hosts: number; allHosts: number; documents: number };
}

// ── canonical JSON ────────────────────────────────────────────────────────────
//
// The rules of `tooling/plugin-conformance/src/canonical.ts`, less the
// harness hooks, with `$host` for what JSON cannot carry. Copied rather than
// imported: that module encodes bytes with Node's `Buffer`, and this one runs
// in the browser.

function base64(bytes: Uint8Array): string {
  let text = '';
  for (let i = 0; i < bytes.length; i += 0x8000) {
    text += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  }
  return btoa(text);
}

function unbase64(text: string): Uint8Array {
  const binary = atob(text);
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i++) bytes[i] = binary.charCodeAt(i);
  return bytes;
}

export function isPlain(object: object): boolean {
  const proto = Object.getPrototypeOf(object);
  return proto === Object.prototype || proto === null;
}

/**
 * The keys that mean something to the wire: what `canonical` writes and what
 * reads it back, here (`decode`), in `proxy.ts` (`Wire.hook`, `toError`) and
 * in Rust (`is_undefined`, `Bytes::from_json`, `collect_hosts`, the
 * harnesses' `callback`). `$date`, `$bigint` and `$symbol` are written and
 * never read. The handles a plugin keeps in its settings (`$tool`,
 * `$signatureKey`) are left out: `getSettings()` hands those out, and
 * `updateSettings()` takes them back.
 */
const MARKS = [
  'abortSignal',
  'byteLength',
  'bytes',
  'error',
  'file',
  'fn',
  'function',
  'host',
  'hostBytes',
  'i18nLoaderRef',
  'imageBytes',
  'kernel',
  'map',
  'number',
  'promise',
  'ref',
  'set',
  'signal',
  'snapshot',
  'textLayout',
  'undefined',
].join('|');
const MARK = new RegExp(`^\\$+(?:${MARKS})$`);
const ESCAPED = new RegExp(`^\\$\\$+(?:${MARKS})$`);

/**
 * `key` of a caller's own object as the wire writes it. One that reads as a
 * mark gets another `$`, so nothing between here and `unescapeKey` takes the
 * data for a mark: a `$host` would name a value held for someone else, and
 * an `$undefined` beside a `scope` would drop the scope.
 */
export const escapeKey = (key: string): string =>
  key.charCodeAt(0) === 36 && MARK.test(key) ? `$${key}` : key;

export const unescapeKey = (key: string): string =>
  key.charCodeAt(0) === 36 && ESCAPED.test(key) ? key.slice(1) : key;

/** Canonical JSON this side wrote itself, marks included: it crosses as it
 *  is, where a caller's object has its keys escaped. */
export class Canonical {
  constructor(readonly json: unknown) {}
}

/** A live value the engine reads by itself, such as an open's
 *  `syncStorage`: it crosses whole as one `{"$host": n}`, so its methods
 *  keep their `this` and its numeric members stay with it, and the bridge
 *  hands the engine this same object back. */
export class Held {
  constructor(readonly value: object) {}
}

/** A map whose keys are names the kernel reads by key (`ARGS` in
 *  `literal-keys.ts`): they cross as they are, its values as any other. */
export class LiteralKeys {
  constructor(readonly map: object) {}
}

/** `out[key] = value` for any key: assigning `__proto__` would set the
 *  object's prototype, and a member read off that is not the sender's own. */
export function put(out: Record<string, unknown>, key: string, value: unknown): void {
  if (key !== '__proto__') out[key] = value;
  else {
    const own = { value, enumerable: true, configurable: true, writable: true };
    Object.defineProperty(out, key, own);
  }
}

/** `PageImageSource`'s `{ kind: 'bytes', bytes: Uint8Array }` case: the
 *  shape whose bytes stay on the JS side (see `canonical`'s `live` branch). */
function isByteImageSource(value: unknown): value is { kind: 'bytes'; bytes: Uint8Array } {
  if (value === null || typeof value !== 'object') return false;
  const source = value as { kind?: unknown; bytes?: unknown };
  return source.kind === 'bytes' && source.bytes instanceof Uint8Array;
}

/** `canonicalError`: `name`, `message`, then every own enumerable member.
 *  A member that cannot be encoded (one that leads back to the error, so
 *  `canonical` refuses it as cyclic) is left out: the error it describes
 *  still crosses, rather than the encoder's own error in its place. */
export function errorSpec(error: unknown, encode: (value: unknown) => unknown): unknown {
  const e = error as Record<string, unknown> | null;
  const out: Record<string, unknown> = {
    name: typeof e?.name === 'string' ? e.name : 'Error',
    message: typeof e?.message === 'string' ? e.message : String(error),
  };
  if (e && typeof e === 'object') {
    for (const key of Object.keys(e)) {
      if (key === 'stack' || key === 'name' || key === 'message' || e[key] === undefined) continue;
      try {
        put(out, escapeKey(key), encode(e[key]));
      } catch {
        // Left out (see above).
      }
    }
  }
  return { $error: out };
}

const abortSignalAborted =
  typeof AbortSignal === 'undefined'
    ? undefined
    : Object.getOwnPropertyDescriptor(AbortSignal.prototype, 'aborted')?.get;

/** The native getter checks the signal's internal state across browser realms. */
export function isAbortSignal(value: unknown): value is AbortSignal {
  if (
    !abortSignalAborted ||
    !value ||
    typeof value !== 'object' ||
    Array.isArray(value) ||
    isPlain(value)
  ) {
    return false;
  }
  try {
    abortSignalAborted.call(value);
    return true;
  } catch {
    return false;
  }
}

/** How [`canonical`] encodes what JSON cannot carry. */
export interface EncodeHooks {
  /** Register a live value; answers its host id. */
  hold(value: unknown): number;
  /** A live value held as `host`, whose own members were held as `nested`:
   *  a rendered image's raw bytes, and a live member such as a render's
   *  `transform` (data plus `pageToPixels`/`pixelsToPage`). Releasing the
   *  value releases these with it. */
  held?(host: number, nested: number[]): void;
  /** Encode a function, member functions included. Without it a function is
   *  held, and a member function is dropped and marks its object live. */
  fn?(value: (...args: unknown[]) => unknown): unknown;
  /** Take an `AbortSignal` out of the value: it encodes as `undefined`. */
  signal?(value: AbortSignal): void;
  /** Encode a `Blob`. Without it a `Blob` is held, as any live value is. */
  blob?(value: Blob): unknown;
  /** Encode a `Uint8Array`. Without it the bytes are inlined as base64. */
  bytes?(value: Uint8Array): unknown;
}

/** Canonical form of `value`; `hooks.hold` registers what JSON cannot carry
 *  and answers its host id. */
export function canonical(
  value: unknown,
  hooks: EncodeHooks | ((value: unknown) => number),
  seen = new Set<object>(),
): unknown {
  const h = typeof hooks === 'function' ? { hold: hooks } : hooks;
  if (h.signal && isAbortSignal(value)) {
    h.signal(value);
    return { $undefined: true };
  }
  if (value === undefined) return { $undefined: true };
  if (value === null) return null;
  switch (typeof value) {
    case 'boolean':
    case 'string':
      return value;
    case 'number':
      if (Number.isNaN(value)) return { $number: 'NaN' };
      if (value === Infinity) return { $number: 'Infinity' };
      if (value === -Infinity) return { $number: '-Infinity' };
      return Object.is(value, -0) ? 0 : value;
    case 'bigint':
      return { $bigint: value.toString() };
    case 'symbol':
      return { $symbol: value.description ?? '' };
    case 'function':
      return h.fn ? h.fn(value as (...args: unknown[]) => unknown) : { $host: h.hold(value) };
  }
  const object = value as object;
  if (object instanceof Canonical) return object.json;
  if (object instanceof Held) return { $host: h.hold(object.value) };
  if (h.blob && typeof Blob !== 'undefined' && object instanceof Blob) return h.blob(object);
  const recur = (v: unknown) => canonical(v, h, seen);
  if (seen.has(object)) throw new TypeError('[engine-bridge] cyclic value');
  if (object instanceof Error) {
    seen.add(object);
    try {
      return errorSpec(object, recur);
    } finally {
      seen.delete(object);
    }
  }
  if (object instanceof Uint8Array) return h.bytes ? h.bytes(object) : { $bytes: base64(object) };
  if (ArrayBuffer.isView(object)) {
    return { $bytes: base64(new Uint8Array(object.buffer, object.byteOffset, object.byteLength)) };
  }
  if (object instanceof ArrayBuffer) return { $bytes: base64(new Uint8Array(object)) };
  if (object instanceof Date) return { $date: object.getTime() };
  if (object instanceof LiteralKeys) {
    const out: Record<string, unknown> = {};
    for (const [key, member] of Object.entries(object.map)) {
      if (member !== undefined) put(out, key, recur(member));
    }
    return out;
  }
  seen.add(object);
  try {
    if (Array.isArray(object)) return object.map(recur);
    if (object instanceof Map)
      return { $map: [...object.entries()].map(([k, v]) => [recur(k), recur(v)]) };
    if (object instanceof Set) return { $set: [...object].map(recur) };
    const members = Object.entries(object);
    const dropsFns = !h.fn;
    const live =
      !isPlain(object) || (dropsFns && members.some(([, member]) => typeof member === 'function'));
    const out: Record<string, unknown> = {};
    for (const [key, member] of members) {
      if (member === undefined || (dropsFns && typeof member === 'function')) continue;
      if (h.signal && isAbortSignal(member)) {
        h.signal(member);
        continue;
      }
      // A rendered image crosses into Rust as a byte count plus a resolvable
      // id, not the bytes themselves: the host table (below) already keeps
      // the live object, bytes and all, for `objectUrl()` and a later
      // `host(n)`; `h.hold(member.bytes)` registers a second entry for the
      // raw `Uint8Array`, which only a caller that actually needs pixels
      // resolves, through `hostBytes(n)`.
      if (live && key === 'source' && isByteImageSource(member)) {
        const bytesId = h.hold(member.bytes);
        out[key] = {
          kind: 'bytes',
          bytes: { $hostBytes: bytesId, $byteLength: member.bytes.byteLength },
        };
        continue;
      }
      put(out, escapeKey(key), recur(member));
    }
    if (live) {
      const nested = h.held ? heldWithin(out) : [];
      out.$host = h.hold(object);
      if (nested.length > 0) h.held?.(out.$host as number, nested);
    }
    return out;
  } finally {
    seen.delete(object);
  }
}

/** The host ids an encoded value holds directly: every `$host` and
 *  `$hostBytes` in it, but not those inside a `$host` value, which that
 *  value holds itself. */
function heldWithin(value: unknown, out: number[] = []): number[] {
  if (Array.isArray(value)) {
    for (const item of value) heldWithin(item, out);
  } else if (value !== null && typeof value === 'object') {
    const object = value as Record<string, unknown>;
    if (typeof object.$host === 'number') out.push(object.$host);
    else if (typeof object.$hostBytes === 'number') out.push(object.$hostBytes);
    else for (const member of Object.values(object)) heldWithin(member, out);
  }
  return out;
}

/** Deep enough for any engine answer; deeper (or cyclic) takes `canonical`. */
const PLAIN_DEPTH = 64;

/** Whether `value` is data `JSON.stringify` writes exactly as `canonical`
 *  would: finite numbers, strings, booleans, `null`, and arrays and plain
 *  objects of them, with no function, live value or `undefined` element.
 *  An `undefined` member is fine: both leave it out. Checking is cheaper
 *  than building the canonical copy, and most engine answers (page geometry,
 *  text, lists) pass. */
function plainJson(value: unknown, depth: number): boolean {
  switch (typeof value) {
    case 'string':
    case 'boolean':
      return true;
    case 'number':
      return Number.isFinite(value);
    case 'object':
      break;
    default:
      return false;
  }
  if (value === null) return true;
  if (depth >= PLAIN_DEPTH) return false;
  if (Array.isArray(value)) {
    for (let i = 0; i < value.length; i++) {
      if (!(i in value) || !plainJson(value[i], depth + 1)) return false;
    }
    return true;
  }
  if (!isPlain(value)) return false;
  for (const key in value) {
    if (!Object.hasOwn(value, key)) continue;
    // `canonical` escapes the key.
    if (key.charCodeAt(0) === 36 && MARK.test(key)) return false;
    const member = (value as Record<string, unknown>)[key];
    if (member !== undefined && !plainJson(member, depth + 1)) return false;
  }
  return true;
}

/** Whether `JSON.stringify(value)` is already `value`'s canonical text,
 *  whatever the hooks: nothing in it reaches one. */
export function isPlainJson(value: unknown): boolean {
  return plainJson(value, 0);
}

/** `args`' JSON text when every one is a string, a finite number, a
 *  boolean or `null`, else `undefined`. For those it is what `canonicalText`
 *  writes, with no walk: most reads pass nothing or a few such values. */
export function primitiveArgsJson(args: readonly unknown[]): string | undefined {
  if (args.length === 0) return '[]';
  for (let i = 0; i < args.length; i++) {
    if (!(i in args)) return undefined;
    const arg = args[i];
    if (arg === null || typeof arg === 'string' || typeof arg === 'boolean') continue;
    if (typeof arg === 'number' && Number.isFinite(arg)) continue;
    return undefined;
  }
  return JSON.stringify(args);
}

/** `value` as canonical JSON text: straight through `JSON.stringify` when
 *  it is plain data, else through `canonical`. */
export function canonicalText(value: unknown, hooks: EncodeHooks): string {
  return JSON.stringify(isPlainJson(value) ? value : canonical(value, hooks));
}

/** A decoder's own markers: `{ value }` when `object` is one, else
 *  `undefined` to fall through to the default rules. `recur` decodes a
 *  nested value with the same hook. */
export type DecodeHook = (
  object: Record<string, unknown>,
  recur: (value: unknown) => unknown,
) => { value: unknown } | undefined;

/** Canonical JSON back to live values: `$bytes` to a `Uint8Array`, `$host`
 *  to the held value, `$undefined` and `$number` to their numbers. `$date`,
 *  `$map`, `$set` and `$bigint` are not reversed: nothing the kernel sends
 *  in produces them. Neither is `$hostBytes`: it only ever flows JS to
 *  Rust (`canonical`'s encoder), never the other way, so `decode` never
 *  sees one. `hook` sees every object first. */
export function decode(value: unknown, host: (n: number) => unknown, hook?: DecodeHook): unknown {
  const recur = (item: unknown) => decode(item, host, hook);
  if (Array.isArray(value)) return value.map(recur);
  if (value === null || typeof value !== 'object') return value;
  const object = value as Record<string, unknown>;
  const special = hook?.(object, recur);
  if (special) return special.value;
  if (object.$undefined === true) return undefined;
  if (typeof object.$bytes === 'string') return unbase64(object.$bytes);
  if (typeof object.$number === 'string') return Number(object.$number);
  if (typeof object.$host === 'number') return host(object.$host);
  const out: Record<string, unknown> = {};
  for (const [key, member] of Object.entries(object)) {
    const live = recur(member);
    if (live !== undefined) put(out, unescapeKey(key), live);
  }
  return out;
}

/** Whether JSON `text` needs `decode` after its parse. Every marker, and
 *  every escaped key, is a `"$`-prefixed key, and neither serde_json nor
 *  `JSON.stringify` escapes a `$`, so text without `"$` holds none; its
 *  parse is then what `decode` answers, minus the copy. A string value that
 *  begins with `$` is a false positive and takes `decode` too. */
export function needsDecode(text: string): boolean {
  return text.includes('"$');
}

/** JSON `text` parsed and decoded: the parse itself when `needsDecode`
 *  finds nothing to decode. */
export function decodeText(text: string, host: (n: number) => unknown, hook?: DecodeHook): unknown {
  const value: unknown = JSON.parse(text);
  return needsDecode(text) ? decode(value, host, hook) : value;
}

/**
 * A host value as canonical JSON text for the kernel, with every `Blob`
 * (and so every `File`) read to `{"$bytes": ...}`: what `documents.open`
 * hands in from a file picker. Anything else JSON cannot carry is refused.
 */
export async function encodeInput(value: unknown): Promise<string> {
  const refuse = (): number => {
    throw new TypeError('[engine-bridge] input is not JSON-serializable');
  };
  return JSON.stringify(canonical(await readBlobs(value), refuse));
}

/** `value` with every `Blob` in it, however deep in plain objects and
 *  arrays, read to a `Uint8Array`. */
export async function readBlobs(value: unknown): Promise<unknown> {
  const read = async (v: unknown): Promise<unknown> => {
    if (typeof Blob !== 'undefined' && v instanceof Blob)
      return new Uint8Array(await v.arrayBuffer());
    if (Array.isArray(v)) return Promise.all(v.map(read));
    if (v !== null && typeof v === 'object' && isPlain(v)) {
      const out: Record<string, unknown> = {};
      for (const [key, member] of Object.entries(v)) out[key] = await read(member);
      return out;
    }
    return v;
  };
  return read(value);
}

// ── the bridge ────────────────────────────────────────────────────────────────

/** The live value behind every `$host`/`$hostBytes` id, for every bridge
 *  this module builds: one table, one counter (`nextHostId`), so an id is
 *  unique across bridges, not just within the bridge that made it. A
 *  bridge still tracks which ids are its own (`createEngineBridge`'s
 *  `ownHosts`), for `counts()` and for a later release/destroy hook to
 *  clear only its entries; this table is what a lookup actually reads. */
const allHosts = new Map<number, unknown>();
let nextHostId = 1;

/** Ids `release` marked, not yet deleted, each with the owning bridge's
 *  `ownHosts` so the deletion clears that too. */
const pendingRelease = new Map<number, Set<number>>();
let releaseScheduled = false;

/** Delete every pending release in one go: `release`'s macrotask. */
function flushReleases(): void {
  releaseScheduled = false;
  for (const [n, owner] of pendingRelease) {
    allHosts.delete(n);
    owner.delete(n);
  }
  pendingRelease.clear();
}

/** Whether `n` was handed out and has since been deleted. Ids are never
 *  reused and nothing but a release deletes, so an id below the counter the
 *  table no longer has is a released one: no tombstones to keep. */
function wasReleased(n: number): boolean {
  return Number.isInteger(n) && n > 0 && n < nextHostId && !allHosts.has(n);
}

/** A released id that came back: a bug, reported loudly (`console.error`
 *  plus the throw), never a silent `undefined`. */
function releasedError(message: string): Error {
  const error = new Error(message);
  console.error(error);
  return error;
}

/** The live `Uint8Array` behind a `{"$hostBytes": n}`, from whichever
 *  bridge holds it. This is the one function `set_host_bytes_source`
 *  installs into the wasm module: it does not matter which `WasmKernel`
 *  calls it, or how many are live, because every bridge's ids come from
 *  the one shared table above. Throws `[engine-bridge] no host bytes n`
 *  for an id nothing holds, or that is not bytes. */
export function hostBytes(n: number): Uint8Array {
  const value = allHosts.get(n);
  if (!(value instanceof Uint8Array)) {
    if (wasReleased(n)) throw releasedError(`[engine-bridge] host bytes ${n} was released`);
    throw new Error(`[engine-bridge] no host bytes ${n}`);
  }
  return value;
}

/** Every bridge not yet disposed, so [`releaseHost`] can find the one
 *  that owns an id. */
const liveBridges = new Set<{ owns(n: number): boolean; release(n: number): void }>();

type Security = DocumentHandle['security'];

/** The security service's members by the names the Rust engine core still
 *  asks for: the service folded its annotation checks into
 *  `allowsAnnotation`, `current` became `state`, and `effectiveScope`
 *  became `scope`. */
const LEGACY_SECURITY: Record<string, (security: Security, args: unknown[]) => unknown> = {
  allowsAnnotationCreate: (security) => security.allowsAnnotation('create'),
  allowsAnnotationMutation: (security, [action, target]) =>
    security.allowsAnnotation(action as 'update' | 'delete', target as never),
  allowsAnnotationGroupAssignment: (security, [groupId]) =>
    security.allowsAnnotation('set-group', { groupId: groupId as string }),
  current: (security) => security.state,
  effectiveScope: (security) => security.scope,
};

/** `bridge.release(n)` on whichever live bridge holds `n`: both entries of
 *  a rendered image, deleted on the next macrotask. This is the one
 *  function `set_host_release` installs into the wasm module, for a Rust
 *  caller that read an engine result itself (the stamp plugin's previews,
 *  `epdf_kernel::bytes::release_host`) rather than through a bridge it
 *  holds. Throws, loudly, for an id already released; plainly for one
 *  nothing ever held. A disposed bridge's ids count as released: Rust only
 *  releases right after resolving the same image's `$hostBytes`, which a
 *  disposed bridge would already have refused. */
export function releaseHost(n: number): void {
  for (const bridge of liveBridges) {
    if (bridge.owns(n)) return bridge.release(n);
  }
  if (wasReleased(n)) throw releasedError(`[engine-bridge] host value ${n} was already released`);
  throw new Error(`[engine-bridge] no host value ${n}`);
}

export function createEngineBridge(engine: Engine): EngineBridge {
  const documents = new Map<string, DocumentHandle>();
  /** This bridge's own ids into `allHosts`, for `counts()` and a later
   *  release/destroy hook. Lookups below still read `allHosts` directly:
   *  membership here only answers "does this bridge own `n`", which a
   *  foreign id fails, the same as a genuinely unknown one. */
  const ownHosts = new Set<number>();
  /** A live value's host id to the ids its encoding held for its own
   *  members (a rendered image's `$hostBytes`, its `transform`), so
   *  releasing the value releases those too. */
  const nestedHosts = new Map<number, readonly number[]>();
  let disposed = false;

  const hold = (value: unknown, nested?: readonly number[]): number => {
    const n = nextHostId++;
    // An in-flight engine call can settle after `dispose()`: the encode
    // that follows still calls `hold` for whatever live values the result
    // carries. Storing them here would leak, since dispose already ran its
    // one sweep and nothing calls it again. Handing out `n` without
    // storing it makes `wasReleased(n)` true for that id from now on, so a
    // later `host`/`release` on it fails the same way a real release would
    // have: loudly, not with a silent `undefined`.
    if (disposed) return n;
    allHosts.set(n, value);
    ownHosts.add(n);
    if (nested) nestedHosts.set(n, nested);
    return n;
  };
  const host = (n: number): unknown => {
    if (!ownHosts.has(n)) {
      if (wasReleased(n)) throw releasedError(`[engine-bridge] host value ${n} was released`);
      throw new Error(`[engine-bridge] no host value ${n}`);
    }
    return allHosts.get(n);
  };
  const release = (n: number): void => {
    // Dispose already swept every id this bridge owned; a release that
    // arrives afterwards (for one of those, or for an id `hold` declined to
    // store post-dispose) has nothing left to do.
    if (disposed) return;
    if (pendingRelease.has(n) || wasReleased(n)) {
      throw releasedError(`[engine-bridge] host value ${n} was already released`);
    }
    if (!ownHosts.has(n)) throw new Error(`[engine-bridge] no host value ${n}`);
    const marking = [n];
    while (marking.length > 0) {
      const id = marking.pop()!;
      pendingRelease.set(id, ownHosts);
      const nested = nestedHosts.get(id);
      if (nested) {
        nestedHosts.delete(id);
        marking.push(...nested);
      }
    }
    // Deleted on the next macrotask, not now. The real invariant is not
    // that the decode is queued before this call: `render_pages` and an
    // already-evicted handle drop their last Rust clone (this call) just
    // before `resolver.settle` resolves the promise that carried the same
    // image (`runtime::to_js`), so there the decode is queued after. What
    // always holds is that the resolve happens in the same synchronous
    // stretch as the drop, or in an earlier one whose decode already ran.
    // Either way, the shim's `.then` decode reaction (a microtask) is
    // queued by the time this stretch ends, and queued microtasks all run
    // before the next macrotask; until then `host(n)` still answers.
    if (!releaseScheduled) {
      releaseScheduled = true;
      setTimeout(flushReleases, 0);
    }
  };
  const bridgeHostBytes = (n: number): Uint8Array => {
    const value = host(n);
    if (!(value instanceof Uint8Array)) {
      throw new Error(`[engine-bridge] host value ${n} is not bytes`);
    }
    return value;
  };
  const registered = { owns: (n: number) => ownHosts.has(n), release };
  liveBridges.add(registered);
  const hooks: EncodeHooks = { hold, held: (n, nested) => nestedHosts.set(n, nested) };
  const encode = (value: unknown) => canonicalText(value, hooks);
  const decodeArgs = (json: string) => decodeText(json, host) as unknown[];
  const reason = (error: unknown) => errorSpec(error, (v) => canonical(v, hold));

  const document = (docId: string): DocumentHandle => {
    const doc = documents.get(docId);
    if (!doc) throw new Error(`[engine-bridge] no document "${docId}"`);
    return doc;
  };

  /** `doc.sync`: every local document has one, whatever its order. */
  const docSync = (docId: string): DocumentSync => {
    const sync = (document(docId) as unknown as { sync?: DocumentSync }).sync;
    if (!sync) throw new TypeError(`[engine-bridge] ${docId} has no doc.sync`);
    return sync;
  };

  /** `doc.sync.recovery`, read now: a server order's with storage, else `null`. */
  const recoveryOf = (docId: string): SyncRecovery | null =>
    (docSync(docId) as Partial<ServerDocumentSync>).recovery ?? null;

  /** Settle through `map`, keeping the engine promise's `abort`. */
  function bridged<T>(run: () => unknown, map: (value: unknown) => T): BridgeCall<T> {
    let pending: unknown;
    try {
      pending = run();
    } catch (error) {
      return Promise.reject(reason(error));
    }
    const fail = (error: unknown): never => {
      throw reason(error);
    };
    const out: BridgeCall<T> = Promise.resolve(pending).then((value) => {
      try {
        return map(value);
      } catch (error) {
        return fail(error);
      }
    }, fail);
    const abort = (pending as { abort?: unknown } | null)?.abort;
    if (typeof abort === 'function') {
      out.abort = (why?: unknown) => (abort as (why?: unknown) => void).call(pending, why);
    }
    return out;
  }

  /** A subscription whose listener hears nothing once its unsubscriber ran. A hub fans an event
   *  out to the listeners it held when the event came, so a listener that closes the document
   *  drops the others while they are still to be called; the unsubscriber frees a Rust
   *  listener's closure, which can't be called after that. */
  function untilOff(
    listener: (json: string) => void,
    subscribe: (live: (json: string) => void) => () => void,
  ): () => void {
    let subscribed = true;
    const off = subscribe((json) => {
      if (subscribed) listener(json);
    });
    return () => {
      subscribed = false;
      off();
    };
  }

  /** The object a member chain starts from, and the chain's segments. */
  function resolve(doc: DocumentHandle, path: string, pon: number | null | undefined) {
    const segments = path.split('.');
    if (pon === null || pon === undefined) return { root: doc as unknown, segments };
    if (segments[0] !== 'page') throw new TypeError(`[engine-bridge] "${path}" is not a page path`);
    return { root: doc.page(toPageRef(pon)) as unknown, segments: segments.slice(1) };
  }

  /** One asynchronous call on the handle `handle()` answers (resolved
   *  inside the bridged call, so a throw rejects it), or on its page `pon`. */
  function invoke(
    handle: () => DocumentHandle,
    path: string,
    pon: number | null | undefined,
    argsJson: string,
  ): BridgeCall {
    return bridged(
      () => {
        const { root, segments } = resolve(handle(), path, pon);
        let target = root as Record<string, unknown>;
        for (const segment of segments.slice(0, -1))
          target = target[segment] as Record<string, unknown>;
        const method = segments[segments.length - 1];
        const fn = target?.[method];
        if (typeof fn !== 'function')
          throw new TypeError(`[engine-bridge] ${path} is not a function`);
        return (fn as (...a: unknown[]) => unknown).apply(target, decodeArgs(argsJson));
      },
      (value) => encode(value),
    );
  }

  return {
    open(inputJson, optionsJson) {
      const input = decodeText(inputJson, host);
      const args = optionsJson == null ? [input] : [input, decodeText(optionsJson, host)];
      return bridged(
        () => (engine.open as (...a: unknown[]) => unknown)(...args),
        (value) => {
          const doc = value as DocumentHandle;
          documents.set(doc.id, doc);
          return encode(doc.id);
        },
      );
    },

    call(docId, path, pon, argsJson) {
      const out = invoke(() => document(docId), path, pon, argsJson);
      // A closed handle leaves the table once its close settles, either way,
      // so it does not live until kernel destroy. Only the handle the close
      // was issued on: a reopen under the same id may have replaced it.
      if (path === 'close' && (pon === null || pon === undefined)) {
        const closing = documents.get(docId);
        const forget = () => {
          if (closing && documents.get(docId) === closing) documents.delete(docId);
        };
        out.then(forget, forget);
      }
      return out;
    },

    callWith(docId, factsJson, path, pon, argsJson) {
      // `doc.with(facts)` returns a handle carrying the facts; the chain
      // runs on that, never on the table's own handle. A throw from `with`
      // (or a bad `factsJson`) rejects like any other call's.
      return invoke(
        () => document(docId).with(JSON.parse(factsJson) as Parameters<DocumentHandle['with']>[0]),
        path,
        pon,
        argsJson,
      );
    },

    canOpenFiles() {
      return engine.canOpenFiles;
    },

    isLocal() {
      return isLocalEngine(engine);
    },

    isLocalDocument(docId) {
      return isLocalDocument(document(docId));
    },

    heldObjectNumbers(docId) {
      return document(docId).objectNumbers.held;
    },

    takeObjectNumber(docId) {
      return document(docId).objectNumbers.take();
    },

    onLostObjectNumbers(docId, listener) {
      return untilOff(listener, (live) =>
        document(docId).objectNumbers.onLost((lost) => live(encode(lost))),
      );
    },

    has(docId, member) {
      const doc = documents.get(docId);
      if (!doc) return false;
      const segments = member.split('.');
      let target: unknown = doc;
      if (segments[0] === 'page') {
        try {
          target = doc.page(toPageRef(1));
        } catch {
          return false;
        }
        segments.shift();
      }
      try {
        for (const segment of segments) {
          if (target === null || target === undefined) return false;
          target = (target as Record<string, unknown>)[segment];
        }
        return target !== undefined;
      } catch {
        return false;
      }
    },

    // The engine dropped `capabilities` (whether annotation edits need weak
    // sessions, and whether page edit sessions exist: both engines have
    // them) and `PageHandle.pageIndex`; the Rust engine core still reads
    // both, so answer what they now always are.
    capabilities() {
      return encode({ weakAnnotationEditSessions: 'not-needed', pageEditSessions: 'supported' });
    },

    security(docId, member, argsJson) {
      const legacy = LEGACY_SECURITY[member];
      if (legacy) return encode(legacy(document(docId).security, decodeArgs(argsJson)));
      const security = document(docId).security as unknown as Record<string, unknown>;
      const read = security[member];
      if (typeof read !== 'function') return encode(read);
      return encode((read as (...a: unknown[]) => unknown).apply(security, decodeArgs(argsJson)));
    },

    pageIndex(docId, pon) {
      document(docId).page(toPageRef(pon));
      return -1;
    },

    lastServerSequence(docId) {
      const sequence = document(docId).events.lastServerSequence();
      return sequence === null || sequence === undefined ? null : String(sequence);
    },

    subscribe(docId, listener) {
      return untilOff(listener, (live) =>
        document(docId).events.subscribe((event) => live(encode(event))),
      );
    },

    onSyncChange(docId, listener) {
      // What `onChange` throws crosses as the canonical error, as a call's
      // rejection does, so its `code` and `details.reason` reach the kernel.
      // Every order's `doc.sync` has the member: the engine refuses the call.
      try {
        const sync = docSync(docId) as { onChange(handler: SyncChangeHandler): () => void };
        return untilOff(listener, (live) => sync.onChange((change) => live(encode(change))));
      } catch (error) {
        throw reason(error);
      }
    },

    syncOrder(docId) {
      return docSync(docId).order;
    },

    onSyncPending(docId, listener) {
      try {
        const sync = docSync(docId) as Pick<ServerDocumentSync, 'onPending'>;
        return untilOff(listener, (live) => sync.onPending(() => live('')));
      } catch (error) {
        throw reason(error);
      }
    },

    syncRecovery(docId) {
      const recovery = recoveryOf(docId);
      if (!recovery) return 'null';
      const { state, canRetry, canDownloadCopy } = recovery;
      return encode({ state, canRetry, canDownloadCopy });
    },

    onSyncFailure(docId, listener) {
      try {
        const recovery = recoveryOf(docId);
        if (!recovery) throw new TypeError(`[engine-bridge] ${docId} has no doc.sync.recovery`);
        return untilOff(listener, (live) => recovery.onFailure((outcome) => live(outcome)));
      } catch (error) {
        throw reason(error);
      }
    },

    destroy() {
      return bridged(
        () => engine.destroy(),
        (value) => {
          documents.clear();
          return encode(value);
        },
      );
    },

    host,
    hostBytes: bridgeHostBytes,
    hold,
    release,
    dispose() {
      disposed = true;
      liveBridges.delete(registered);
      for (const n of ownHosts) {
        allHosts.delete(n);
        pendingRelease.delete(n);
      }
      ownHosts.clear();
      nestedHosts.clear();
      documents.clear();
    },
    counts() {
      return { hosts: ownHosts.size, allHosts: allHosts.size, documents: documents.size };
    },
  };
}
